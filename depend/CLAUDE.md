# depend

`depend` is a Rust linter for import dependencies and architectural direction in JS/TS projects. It parses imports, builds a file dependency graph, assigns files to the namespaces declared in `depend.json`, and reports imports the rules don't allow. Results can be shown on the CLI or in VS Code through an LSP server and the `depend-vscode` extension. `depend config-server` serves the `depend-frontend` web app and its `/api` over local HTTP.

The project is deliberately made of small, composable functions, not a framework. Keep it that way.

## How to work on this project

1. **Read before you change.** Read the module you're touching, its facade file, and its callers in `project/` or `main.rs`. Don't infer behaviour from file names, comments or this document. If the code and this file disagree, believe the code and point out the mismatch.
2. **Find the component that owns the change** (see Architecture), and make the change there. If it seems to belong in two places, stop and ask. Don't duplicate it.
3. **Keep changes focused.** Fix the thing you were asked to fix. Don't rename, restructure or "tidy" neighbouring code in the same change. Propose broader refactors separately and wait for agreement.
4. **Don't add a crate, trait, generic layer or framework-style structure** (plugin registries, builders, service objects) unless the task actually needs it. A plain function with explicit inputs and outputs is the default. If you think a new dependency is justified, say why before adding it.
5. **Don't silently change semantics.** Namespace membership, rule evaluation, violation kinds, CLI commands, flags and exit codes, LSP behaviour and the config-server HTTP API are all contracts. If a change alters any of them, say so explicitly and update the specification: `docs/design.md` for behaviour and commands, `docs/config-server-api.md` for HTTP.
6. **When you find an inconsistency** (code vs `docs/design.md`, CLI vs LSP, two copies of the same logic), report it and ask which behaviour is intended. Don't pick one side yourself.
7. **Verify before you finish.** Run the relevant Cargo checks (cargo build, cargo test, cargo clippy) as appropriate. For extension changes, also run pnpm run type and pnpm run build from depend-vscode/, as appropriate. Report failures honestly; don't hide them or work around them without explaining why.

## Architecture

The analysis pipeline passes owned data structs from one stage to the next:

```
dependencies ──DependencyGraph──▶ namespaces ──NamespaceEdge────────────▶ violations ──Violation──────────┐
     │                               ▲ config.folders/files                    ▲ config.rules                ├─▶ project::ProjectAnalysis ─▶ cli / lsp
     ├──graph edges (resolved, classified)──▶ specifiers ──SpecifierWarning──────────────────────────────────┤
     │                                          ▲ config.specifier_policy                                    │
     └──DependencyGraph.out_of_scope (OutOfScopeImport, not edges) ──────────────────────────────────────────┘
```

| Component | Owns | Must not |
|---|---|---|
| `dependencies/` | Finding source files, parsing imports (oxc), resolving them to project files, building `DependencyGraph` (paths relative to the project root). Classifying each resolved import's `SpecifierForm` (`classify_specifier`), and collecting imports that leave the project in `out_of_scope`, never as edges. It has a whole-project entry point and a single-file one that works on in-memory text. | Know about `depend.json`, namespaces, rules or the specifier policy. |
| `args/` | Parsing the command line (`parse_args`): the command (`Command`), its flags and the default exclusions. A new command is a `Command` variant plus its name in `Command::from_name`; `main.rs` matches on `Command` exhaustively. | Read `depend.json` or analyse anything. |
| `config/` | Loading and writing `depend.json`. | Parse the command line, or analyse anything. |
| `namespaces/` | Mapping paths to namespace memberships (globs), turning graph edges into namespace edges, and generating file declarations from a graph (`generate_file_declarations`, used by `init`). | Read or write files, or evaluate rules. |
| `violations/` | Evaluating rules against namespace edges and describing violations. | Know about the filesystem, the graph or the output format. |
| `specifiers/` | Evaluating the project's `specifierPolicy` against already-resolved, already-classified imports, producing `SpecifierWarning`s. | Resolve or classify imports, or know about namespaces and rules. |
| `project/` | Putting the stages together for one project: the whole project, a single document, or initialising a new `depend.json` (`init_project`). Both analysis entry points return a `ProjectAnalysis` (violations, scope warnings, specifier warnings). `analyze_project_report` runs the whole-project analysis and also keeps its `DependencyGraph`, file memberships and `folders` declarations (`ProjectReport`), for the config server; `analyze_project` delegates to it. `analyze_projects` analyses several projects (in parallel, results in input order) and is the one multi-project path for the CLI and the LSP's startup analysis; `ProjectAnalysis::append` merges results. `resolve_folder_memberships` passes presentation-only directory matching through from `namespaces/`. | Hold stage logic itself. |
| `cli/` | Presentation of violations and warnings. | Hold analysis logic. |
| `lsp/` | LSP lifecycle, project/config state per workspace, mapping violations and warnings to diagnostics. | Reimplement analysis. Call into `project/`. |
| `config_server/` | The `config-server` HTTP lifecycle (bind, readiness line, graceful shutdown), finding the built frontend, serving it, opening the browser, and mounting `api/` at `/api`. Only `serve_config_server.rs` touches sockets, stdout and signals; `create_router.rs` owns the boundary between `/api` and the frontend; `frontend_routes.rs` holds the pure, tested client-route classifier. | Hold analysis, config or API logic. |
| `api/` | The `/api` router, its shared state (`ApiState`) and error shape (`ApiError`), and one file (or folder) per handler. Response types are prefixed `Api` (`ApiViolation`) so they never shadow domain types. The one exception is `GET /api/config`, which embeds `config::DependConfig` as it is: `depend.json`'s own format is the contract there, so renaming one of its serde fields changes the API too. | Hold analysis or config logic. Handlers are adapters that call into `project/` and `config/`. |
| `main.rs` | Command dispatch, exit codes (`docs/design.md`, *Commands*), logger setup. | Grow analysis logic. |

### Projects and commands

A project is the directory that contains a `depend.json`. Both the CLI and the LSP discover projects through `project::discover_projects`, which uses `recurse` (a local crate at `~/dev/rust-libs/recurse`) to find every `depend.json` under `--root` and records each project's nested project roots. Read `recurse`'s source before you change how discovery works. The two walkers are separate on purpose: discovery looks for `depend.json` across the whole tree, while the source walk (`dependencies/gather_paths.rs`) collects one project's files and stops at its nested roots. Neither follows symlinks; keep the two walkers in step.

What each command does (flags, stdout, exit codes, the `config-server` process contract) is specified in `docs/design.md`, *Commands*. Those are contracts (rule 5). The implementation constraints:

- **`init`** never overwrites: `write_depend_config` uses `create_new`. Keep that writer as it is. The LSP and the extension don't use `init`.
- **`config-server` and `config` share one startup path.** Both call `serve_config_server(port, open_browser, root, exclusions)`, with `open_browser` `false` or `true`. Keep it to that one flag: there is no second startup path. `config_server::launch_browser` runs after the readiness line is flushed and is never awaited on the serving path. Background callers, such as the extension, use `config-server`. The extension doesn't start it yet.
- **Signal order.** The shutdown handlers are registered with the OS *before* the readiness line is printed (`listen_for_shutdown`). Keep that order: `tokio::signal::ctrl_c()` registers lazily and breaks it.
- **Frontend lookup** (`config_server/resolve_frontend_dir.rs`) mirrors the layout `just dist` assembles. Change them together (see *Build and packaging*). Rust never builds the frontend.
- **Routing.** `/api`, `/api/` and `/api/…` belong to `api_router` and never fall through to the frontend (`create_router.rs`). `frontend_routes::is_client_route` decides which missing paths get `index.html`; see its tests. The rules are specified in `docs/config-server-api.md` §6.

### API endpoints

The endpoints, their JSON, ids and status codes are specified in `docs/config-server-api.md`, the contract the frontend relies on. Update it with every endpoint change. Implementation facts:

- Handlers live in `api/`, one file per handler, or a folder when the handler has helpers (`api/get_analysis/`). Shared pieces:
  - `api_returns.rs`: the error responses (`bad_request`, `not_found`, `internal_error`) and `ApiProjectFailure`. It is named after its contents, a deliberate exception to the file-naming rule;
  - `project_query.rs`: the `?project=<id>` parameter, and finding the project it names;
  - `project_id.rs`: `path_to_id`, `relative_id`, `join_id`, `project_name`, `find_project`.
- A project id is only compared with the discovered projects, never joined onto a path.
- Every project and node id is built by `path_to_id`, which percent-encodes each component (`docs/config-server-api.md` §1, *Paths in ids*) so distinct paths never share an id. Don't build an id any other way. `init`'s `normalize_path` is deliberately strict instead; keep the two separate.
- `/api/analysis` links violations and specifier warnings to their edge by (source file, specifier start offset), in `link_to_edges.rs`. That relies on one import statement being exactly one edge.

**Adding an endpoint:**

1. Read the rules in the doc comment of `api/api_router.rs`. `api/get_config.rs` is the smallest complete example.
2. Put the logic in `project/` or `config/`. The handler only parses the request, calls it and maps the result.
3. Define the response types in the handler's file, prefixed `Api`. Return `Result<Json<T>, ApiFailure>`, using the helpers in `api_returns.rs`.
4. Take a query as `Result<Query<…>, QueryRejection>`, so a malformed one becomes a JSON `400` (`project_query.rs`), not axum's plain text.
5. Run filesystem or CPU-heavy work in `tokio::task::spawn_blocking`, and map both errors: the panicked task and the function's own.
6. Write nothing to stdout.
7. No endpoint may write until a per-launch token and a `Host` check exist. Neither is implemented; a proposal is in `docs/future-ideas.md` §2.1.
8. Register the route in `api_router.rs`; routes are relative to `/api`. Add it above the `method_not_allowed_fallback` call, which applies only to routes registered before it (a route below it answers a wrong method with axum's empty `405`, not the JSON one). Import axum's `Path` extractor as `UrlPath` if the handler also uses `std::path::Path`.
9. Write unit tests with `test_http::request` against `api_router(state)` and a `tempfile` root. `test_http` sends only a method and a path (no body, no custom headers) and rejects chunked responses. Add an integration test in `tests/config_server.rs`.
10. Add the endpoint to `docs/config-server-api.md`.

### Architectural invariants

- **Graph construction is independent of configuration and rules.** `dependencies/` takes only a root, exclusions and/or source text. Never pass config into it, and never filter the graph by namespace.
- **The stages communicate only through their output structs.** Add a field to the struct rather than reaching into another stage's internals.
- **The CLI and LSP share one analysis path through `project/`.** Anything they both expose (discovery, analysis, violation kinds) must behave the same way. A change on one side requires a matching change, or an explicit justification, on the other.
- **Exactly one owner per responsibility.** If you find logic duplicated across components, flag it; don't add a third copy.

## Namespace and rule semantics

`docs/design.md` is the specification for namespaces, rules, analysed imports, resolution, exclusions, scope and the specifier policy. Read the relevant section before you touch `namespaces/`, `violations/`, `specifiers/` or the resolver, and don't restate it here. Where the code implements it:

- **Rule evaluation** is in `violations/find_violations.rs`. The violation kind codes in `violations/describe_violation.rs` are also the API's `kind` values.
- **Edges.** An unresolved relative import is an edge with `target: None` (`DependencyEdge`). A resolved in-project import carries `ResolvedTarget { path, form }`; `form` is `None` only when the resolution matches no `SpecifierForm` (e.g. symlinks).
- **Resolution tables.** `.js/.jsx/.mjs/.cjs` specifiers resolve to their TypeScript sources through oxc's `extension_alias`. `EXTENSION_ALIASES` and `EXTENSIONS` are shared by the resolver and `classify_specifier`; change them in one place.
- **Source files** are whatever `dependencies::is_source_file` (oxc's `SourceType::from_path`) accepts.
- **Exclusions.** `has_excluded_component` (`dependencies/is_excluded.rs`) is the one predicate for both the walk and the resolver. Next to it, `nested_root_containing` is the one nested-root predicate, for the walk, the resolver (`excluded_reason`) and `project::owns_path`. The defaults are in `args/parse_args.rs`. Exclusions are passed as `&[String]`, the type their owners store (`CliArgs`, the LSP `Backend`, `ApiState`); the one conversion to `&str` is at `recurse::discover`, inside `discover_projects`. The resolver checks in this order: non-source → outside root → nested project (scope warning) → excluded (ignored).
- **Nested projects** reach `dependencies/` only as excluded paths (`OutOfScopeReason::ExcludedPath`). The CLI, LSP and API word it as "nested project" because every analysis caller passes nested roots as the excluded paths. The LSP assigns a document to the one project for which `project::owns_path` holds, using the document's real path (`lsp/did_open.rs` canonicalises it; diagnostics keep the editor's URI).
- **Graph invariant.** A source file that can't be read stays a node with no imports (`ParsedFile::default()`, logged), and `build_graph` adds any resolved target the walk missed as a node, so every `ResolvedTarget.path` is in `graph.nodes`. Don't break this invariant: the whole-project and single-document paths only agree because of it.
- **Graph order.** `ProjectSources.files` is a `BTreeMap`, so `DependencyGraph.edges` and `out_of_scope` are ordered by source path, then by position in the file, and every list built from them keeps that order. The CLI's output order (`docs/design.md`, *Diagnostics Output*) relies on it: don't iterate a hash map anywhere on that path.
- **`specifierPolicy`** is skipped when serialised as `any` (`SpecifierPolicy::is_any`), so `init` output doesn't contain it.

**Directory memberships** (decided; specified in `docs/design.md`, *Directory Memberships*) are presentation data for the `/api/analysis` folder nodes only. The code rules:

- They never reach namespace edges, rule evaluation, violations, `NamespaceMembership` or `ResolvedNamespaces`. A folder's namespace must never be read as its files' namespace.
- `namespaces::resolve_folder_memberships` uses the same compiled globs and the same last-match-wins helper as the folder part of file memberships (`namespaces/resolve_memberships.rs`), so there is one matching policy. Don't add a second policy for directories (trailing separators, other `GlobBuilder` options).
- The candidate set is the API tree's folder nodes (`api/get_analysis/build_tree.rs`). The root is never passed to the matcher, and project nodes get none.
- The declarations come from `ProjectReport.folder_patterns`, the snapshot the analysis used. The handler never re-reads `depend.json`.
- The CLI and LSP don't present directories, so they have no counterpart. This is the stated exception to the shared-path invariant.
- Changing glob semantics is an idea, not approved: `docs/future-ideas.md` §1.

## Rust conventions

- Edition 2024. There are no `mod.rs` files. Each directory has a facade file with the same name (`foo/foo.rs`), declared with `#[path = "foo/foo.rs"] mod foo;`. The facade declares the submodules privately and re-exports the public surface with `pub use`. Follow this layout for new modules.
- Each file has one responsibility and is named after its main function (`resolve_memberships.rs`). Keep internals `pub(super)` or private.
- Errors:
  - Fallible functions that cross a component boundary return `Result<T, Box<dyn std::error::Error + Send + Sync>>`. The `Send + Sync` is needed by rayon and tokio.
  - Inner helpers may return concrete error types and use `?`.
  - Problems with one file or one import are logged with `log::warn!` and skipped. They don't abort the run.
- Logging uses `log` + `env_logger` (stderr). `--verbose` sets the level to debug. **Nothing on the LSP path may write to stdout**, because stdout is the JSON-RPC channel. `config-server` writes only its readiness line to stdout.
- Unit tests go inline in `#[cfg(test)] mod tests` and use `tempfile` for filesystem fixtures. Integration tests in `tests/` drive the compiled binary (`CARGO_BIN_EXE_depend`). Add or update tests next to the behaviour you change.

## LSP and VS Code extension

The split of responsibilities is strict:

- **Rust LSP server (`depend lsp`)** owns all analysis, project discovery, config loading, error reporting to the client (`show_message`) and diagnostics. It works on document text that the editor sends, not on disk content. It loads each `depend.json` once, at startup, so a configuration change needs a restart (`docs/design.md`, *Commands › lsp*).
- **`depend-vscode`** is only a launcher and client. It:
  - finds the bundled binary at `bin/<platform>-<arch>/depend`;
  - resolves the `depend.projectRoot` setting (relative to the first workspace folder);
  - starts `depend lsp --root <projectRoot> --verbose` over stdio for JS/TS documents.

  **Don't add analysis, config parsing or rule logic to the extension.** If the extension needs new behaviour, add it to the server and expose it through LSP.
- The CLI contract (`lsp` command, `--root`, `--verbose`) is shared between `src/args/parse_args.rs`, `main.rs` and `depend-vscode/src/lsp/languageClient.ts`. Change them together.
- Violation wording lives in `violations/describe_violation.rs` (CLI) and `lsp/diagnostics.rs` (LSP). Warning wording lives in `cli/describe_warnings.rs` (CLI) and `lsp/diagnostics.rs` (LSP). Keep each pair in sync when you add or change a kind. Don't unify them without asking.
- Diagnostic severity, diagnostic codes, the CLI's output order and its summary line are specified in `docs/design.md`, *Diagnostics Output*. Don't add codes to violations without asking (it changes the LSP contract).
- Extension code is ESM TypeScript, bundled by esbuild into one file (`dist/extension.js`, `vscode` external). Because everything is bundled, packaging uses `--no-dependencies`.

## Build and packaging

Use the `Justfile` recipes rather than ad-hoc commands:

| Recipe | Purpose |
|---|---|
| `just build` | Debug `cargo build` of the Rust executable. Nx `depend:build` runs this. |
| `just dev-frontend` | Vite dev server with HMR for `depend-frontend` (`pnpm run dev`), proxying `/api` to `dev-api` on the Justfile's `api_port`. For development only. |
| `just dev-api` | Debug `cargo run -- config-server --port <api_port>`, the API behind `dev-frontend`'s proxy. Extra flags pass through (`just dev-api --root example`). For development only. |
| `just build-frontend` | Production frontend build (`pnpm run build` in `depend-frontend/`). Vite empties `staging/` and writes the build there. |
| `just build-release` | Release `cargo build --release` of the native Rust executable only. |
| `just dist` | `build-frontend` and `build-release`, then `scripts/assemble-dist.sh` → `target/dist/<platform>/{depend, frontend/}`. The complete, editor-neutral distribution. |
| `just build-vscode` | `dist`, then `scripts/package-vscode.sh` copies `target/dist/<platform>/` into `depend-vscode/bin/<platform>/`. Then bundles the extension with `pnpm run build` in `depend-vscode/`. |
| `just package-vscode` | `build-vscode`, then `vsce package` → `depend-vscode/depend-vscode-0.0.1.vsix`. |
| `just install-extension` | `package-vscode`, then installs the `.vsix` into VS Code. Nx `depend:install-extension` runs this. |

Pipeline: `install-extension → package-vscode → build-vscode → dist → build-frontend + build-release`. `build`, `dev-frontend` and `dev-api` are standalone.

- **Who owns what:**
  - The frontend's package scripts build the frontend.
  - Cargo builds the Rust executable.
  - `scripts/` only assemble and copy; they never build.
  - The Justfile only orchestrates.

  Both scripts check that their inputs exist before they touch anything, and fail with the recipe to run. They build their output in a temporary sibling directory and then swap it in, so a failure leaves the previous output intact and nothing else is touched. Keep build logic out of the scripts and the Justfile.
- `target/dist/<platform>/` mirrors `config-server`'s release frontend lookup (`<executable dir>/frontend/`). Change `assemble-dist.sh` and `config_server/resolve_frontend_dir.rs` together. `target/dist/` is inside Cargo's ignored `target/`.
- **Native builds only; only `linux-x64` is supported.**
  - The Justfile's `platform := "linux-x64"` names the output directories. It does not cross-compile: `build-release` builds for the host.
  - Both scripts accept only platforms on an explicit allow-list, currently `linux-x64`, and reject anything else with exit `2` before building any path from it.
  - `assemble-dist.sh` also refuses to run on a host that isn't Linux x86_64.
  - Adding a platform needs both allow-lists, a real build for that target, and the extension's binary lookup (`bin/<process.platform>-<process.arch>/depend`).
- **Runtime needs only the executable and its `frontend/` directory.** `config-server` serves pre-built static files. Node, pnpm and Vite are build and development tools only; the extension runs in VS Code's own extension host.
- **Development workflow:**
  - Frontend changes: `just dev-frontend` (Vite with HMR). It needs no production build. Run `just dev-api` alongside it to reach the API: Vite proxies `/api` to `config-server` on the Justfile's `api_port` (`DEPEND_API_PORT`; without it there is no proxy).
  - The production bundle against the server: `just build-frontend`, then `cargo run -- config-server`. Debug builds serve `staging/` directly, so `dist` isn't needed.
  - The real release layout: `just dist`, then `target/dist/linux-x64/depend config-server`.
- The extension ships the binary and frontend it was packaged with. After Rust changes that affect LSP behaviour, or after frontend changes, rebuild with `just build-vscode`, or the extension keeps running the old build.
- `depend-vscode/bin/linux-x64/depend` is tracked in git, so every extension build rewrites it. The staged `bin/*/frontend/` is gitignored.
- There is no Justfile recipe for tests or lints. Run `cargo test`, `cargo clippy` and `cargo fmt` directly. Nx (`project.json`) only wraps `build` and `install-extension`.
