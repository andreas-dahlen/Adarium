# depend

`depend` is a Rust linter for import dependencies and architectural direction in JS/TS projects. It parses imports, builds a file dependency graph, assigns files to the namespaces declared in `depend.json`, and reports imports the rules don't allow. Results can be shown on the CLI, in Graphviz output, or in VS Code through an LSP server and the `depend-vscode` extension. `depend config-server` serves the `depend-frontend` web app and its `/api` over local HTTP.

The project is deliberately made of small, composable functions, not a framework. Keep it that way.

## How to work on this project

1. **Read before you change.** Read the module you're touching, its facade file, and its callers in `project/` or `main.rs`. Don't infer behaviour from file names, comments or this document. If the code and this file disagree, believe the code and point out the mismatch.
2. **Find the component that owns the change** (see Architecture), and make the change there. If it seems to belong in two places, stop and ask. Don't duplicate it.
3. **Keep changes focused.** Fix the thing you were asked to fix. Don't rename, restructure or "tidy" neighbouring code in the same change. Propose broader refactors separately and wait for agreement.
4. **Don't add a crate, trait, generic layer or framework-style structure** (plugin registries, builders, service objects) unless the task actually needs it. A plain function with explicit inputs and outputs is the default. If you think a new dependency is justified, say why before adding it.
5. **Don't silently change semantics.** Namespace membership, rule evaluation, violation kinds, CLI commands, flags and exit codes, and LSP behaviour are all contracts. If a change alters any of them, say so explicitly and update `design.md` when the namespace or rule semantics change.
6. **When you find an inconsistency** (code vs `design.md`, CLI vs LSP, two copies of the same logic), report it and ask which behaviour is intended. Don't pick one side yourself.
7. **Verify before you finish.** Run the relevant Cargo checks (cargo build, cargo test, cargo clippy) as appropriate. For extension changes, also run pnpm run type and pnpm run build from depend-vscode/, as appropriate. Report failures honestly; don't hide them or work around them without explaining why.

## Architecture

The analysis pipeline passes owned data structs from one stage to the next:

```
dependencies ──DependencyGraph──▶ namespaces ──NamespaceDependencyEdge──▶ violations ──Violation──────────┐
     │                               ▲ config.folders/files                    ▲ config.rules                ├─▶ project::ProjectAnalysis ─▶ cli / lsp
     ├──graph edges (resolved, classified)──▶ specifiers ──SpecifierWarning──────────────────────────────────┤
     │                                          ▲ config.specifier_policy                                    │
     └──DependencyGraph.out_of_scope (OutOfScopeImport, not edges) ──────────────────────────────────────────┘
```

| Component | Owns | Must not |
|---|---|---|
| `dependencies/` | Finding source files, parsing imports (oxc), resolving them to project files, building `DependencyGraph` (paths relative to the project root). Classifying each resolved import's `SpecifierForm` (`classify_specifier`), and collecting imports that leave the project in `out_of_scope`, never as edges. It has a whole-project entry point and a single-file one that works on in-memory text. | Know about `depend.json`, namespaces, rules or the specifier policy. |
| `config/` | CLI argument parsing, and loading and writing `depend.json`. | Analyse anything. |
| `namespaces/` | Mapping paths to namespace memberships (globs), turning graph edges into namespace edges, and generating file declarations from a graph (`generate_file_declarations`, used by `init`). | Read or write files, or evaluate rules. |
| `violations/` | Evaluating rules against namespace edges and describing violations. | Know about the filesystem, the graph or the output format. |
| `specifiers/` | Evaluating the project's `specifierPolicy` against already-resolved, already-classified imports, producing `SpecifierWarning`s. | Resolve or classify imports, or know about namespaces and rules. |
| `project/` | Putting the stages together for one project: the whole project, a single document, or initialising a new `depend.json` (`init_project`). Both analysis entry points return a `ProjectAnalysis` (violations, scope warnings, specifier warnings). `analyze_project_report` runs the whole-project analysis and also keeps its `DependencyGraph`, file memberships and `folders` declarations (`ProjectReport`), for the config server; `analyze_project` delegates to it. `resolve_folder_memberships` passes presentation-only directory matching through from `namespaces/`. | Hold stage logic itself. |
| `cli/`, `graphviz/` | Presentation of violations, warnings and the graph. | Hold analysis logic. |
| `lsp/` | LSP lifecycle, project/config state per workspace, mapping violations and warnings to diagnostics. | Reimplement analysis. Call into `project/`. |
| `config_server/` | The `config-server` HTTP lifecycle (bind, readiness line, graceful shutdown), finding the built frontend, serving it, opening the browser, and mounting `api/` at `/api`. | Hold analysis, config or API logic. |
| `api/` | The `/api` router, its shared state (`ApiState`) and error shape (`ApiError`), and one file (or folder) per handler. Response types are prefixed `Api` (`ApiViolation`) so they never shadow domain types. The one exception is `GET /api/config`, which embeds `config::DependConfig` as it is: `depend.json`'s own format is the contract there, so renaming one of its serde fields changes the API too. | Hold analysis or config logic. Handlers are adapters that call into `project/` and `config/`. |
| `main.rs` | Command dispatch, exit codes, logger setup. Only rule violations and analysis failures decide the `analyze-rules` exit code; warnings never do. | Grow analysis logic. |

### `depend init`

`depend init [--root <dir>] [--exclude <name>]...` writes a starting `depend.json` at the root, generated from the current dependency graph (format: see `design.md`, *Initialisation*).

- If `<root>/depend.json` already exists, it logs an error and exits `1` without touching anything. The write uses `create_new`, so an existing config is never overwritten, even under a race.
- Every `depend.json` under the root is a nested project: its subtree is excluded from the graph and from the generated config.
- On success it prints the path and counts to stdout and exits `0`. Other errors exit `2`, like the other commands.
- The LSP and the extension don't use `init`.

A project is the directory that contains a `depend.json`. Both the CLI and the LSP discover projects through `project::discover_projects`, which uses `recurse` (a local crate at `~/dev/rust-libs/recurse`) to find every `depend.json` under `--root` and records each project's nested project roots. Read `recurse`'s source before you change how discovery works.

### `depend config-server`

`depend config-server [--root <dir>] [--port <0-65535>] [--verbose]` serves `depend-frontend` and the `/api` endpoints over HTTP until it is stopped. Like `lsp`, it is a standalone, long-running mode. It runs as its own process and shares no state with the LSP. `--root` and `--exclude` are passed to the API handlers (`ApiState`), which discover projects under the root. The extension doesn't start it yet.

- It binds `127.0.0.1` only. `--port` defaults to `0`, which lets the OS pick a free port, so several instances never collide. An explicit port is bound exactly.
- **Exit codes:**
  - A port that is taken or not permitted exits `2` with `Application failed: could not bind 127.0.0.1:<port>: …`.
  - An invalid `--port` value exits `2` with `Invalid arguments: …`.
  - A graceful shutdown exits `0`.
- **Readiness:** stdout carries exactly one line, `depend config-server listening on http://127.0.0.1:<port>`, with the actual port. It is flushed explicitly so a parent process reading a pipe gets it immediately. All logging goes to stderr.
- **Shutdown:** Ctrl+C/SIGINT, or SIGTERM on Unix, shuts the server down gracefully.
  - The signal handlers are registered with the OS *before* the readiness line is printed, so a signal sent as soon as the line is read is never lost.
  - Keep that order. `tokio::signal::ctrl_c()` registers lazily and breaks it.
- **Frontend lookup:** the frontend directory is resolved once at startup. It is the first of these that contains `index.html`:
  1. `<executable dir>/frontend/`, the distribution layout that `just dist` assembles (see *Build and packaging*). On Linux a symlinked executable resolves to its real location.
  2. `<CARGO_MANIFEST_DIR>/staging/`, Vite's output directory, in debug builds only.

  The working directory is never searched. Rust never builds the frontend.
- **No frontend:** the server still starts and serves the API. GET/HEAD frontend requests get `503` with an explanation, and a warning lists the directories checked. The warning is shown with `--verbose` or `RUST_LOG`.
- **Routing:** `/api`, `/api/` and `/api/…` belong to `api_router` and never fall through to the frontend. Endpoints:
  - `GET /api/projects` → `{"projects":[{"id":".","name":"repo","parentId":null},{"id":"packages/core","name":"core","parentId":"."},…]}`: every project under `--root`, via `project::discover_projects`, as a flat list in which each parent comes before its children.
    - `id` is the project root relative to `--root` (`/`-separated, `.` for the root itself).
    - `name` is the directory name (for `.`, the name of `--root`). It is for display only and is not unique.
    - `parentId` is the id of the closest enclosing project (`DiscoveredProject.parent`), or `null` at the top level.
    - Other methods get axum's plain `405`.
  - `GET /api/analysis?project=<id>` → one project's tree (`nodes`), dependency `edges`, `violations`, `scopeWarnings` and `specifierWarnings`, analysed like `analyze-rules` does it, via `project::analyze_project_report`. The contract is `docs/config-server-api.md` §4.2.
    - `project` is an id from `/api/projects`, matched exactly against the discovered projects and never joined onto a path. A missing or empty one gets a JSON `400`, an unknown one a JSON `404`, a discovery failure a JSON `500`.
    - A failed analysis (e.g. an invalid `depend.json`) is `200` with `{"projectId":…,"status":"failed","error":…}`.
    - Violations and specifier warnings reference an edge by `edgeId`. The handler links them by (source file, specifier start offset), which relies on one import statement being exactly one edge.
    - Folder nodes carry `namespace`: presentation-only folder memberships (see *Folder namespace memberships* below), computed for exactly the response's folder nodes except the root, whose `namespace` is always `null`.
    - Other methods get axum's plain `405`.

  Shared id helpers (`path_to_id`, `relative_id`, `join_id`, `project_name`, `find_project`) live in `api/project_id.rs`. Any other `/api` path returns a JSON `404` `{"error":"not found"}`, for every method. Handlers live in `api/`, one file per handler (a folder when the handler has helpers, like `api/get_analysis/`). Every other path goes to the frontend:
  - existing files are served;
  - a missing path gets `index.html` only if it looks like a client-side route, otherwise a bare `404`. `frontend_routes::is_client_route` decides; see its tests. Missing `/assets/…`, paths with a file extension, `.`/`..` segments and undecodable paths all get `404`. It percent-decodes once and splits on `/` and `\`, the same way tower-http's `ServeDir` resolves files.
  - non-GET/HEAD requests get `405`.
- **Before adding an endpoint**, read the rules in `api/api_router.rs` and the walkthrough in `docs/config-server-guide.md`. A per-launch token and a `Host` check are required before any endpoint that writes, and they are not implemented yet (see `docs/implementation/config-server.md`, *Future work*).

### `depend config`

`depend config` takes the same flags as `config-server`. It is the interactive variant: both call `serve_config_server(port, open_browser)`, with `false` for `config-server` and `true` for `config`. Binding, readiness line (unchanged wording), signals, shutdown, routing and exit codes are identical. Keep it to that one flag: there is no second startup path.

- After the readiness line is flushed, `config_server::launch_browser` runs `xdg-open <url>`. Its stdin, stdout and stderr are null, so the stdout contract holds, and it runs in its own process group, so Ctrl+C stops only depend. It is never awaited on the serving path.
- A launcher that can't be spawned or exits non-zero is logged at error level as `could not open a browser: …. Open <url> manually.` The server keeps running, and the exit code is unaffected. Non-Linux targets only log this.
- `config-server` never opens a browser. Background callers (e.g. the extension) must use it, not `config`.

### Architectural invariants

- **Graph construction is independent of configuration and rules.** `dependencies/` takes only a root, exclusions and/or source text. Never pass config into it, and never filter the graph by namespace.
- **The stages communicate only through their output structs.** Add a field to the struct rather than reaching into another stage's internals.
- **The CLI and LSP share one analysis path through `project/`.** Anything they both expose (discovery, analysis, violation kinds) must behave the same way. A change on one side requires a matching change, or an explicit justification, on the other.
- **Exactly one owner per responsibility.** If you find logic duplicated across components, flag it; don't add a third copy.

## Namespace and rule semantics

`design.md` is the specification for namespace resolution. Read it before you touch `namespaces/` or `violations/`, and don't restate it elsewhere. The points below are also confirmed in the code:

- Each file has an independent *file* membership and *folder* membership, and both take part in rule evaluation.
- Unclassified sources or dependencies are always violations. Precedence is: both undefined → source undefined → dependency undefined → disallowed import.
- An import is allowed when any source namespace has a rule whose `allowImports` contains any dependency namespace. Imports within the same namespace are **not** allowed implicitly.
- Only relative imports are analysed. Package (bare) imports are ignored. Source imports that leave the project (resolved or lexically, outside the root or into a nested project) become scope warnings in `out_of_scope`, not edges (see `design.md`, *Scope Diagnostics*).
- `.js/.jsx/.mjs/.cjs` specifiers resolve to their TypeScript sources first (oxc `extension_alias`). The alias and extension tables (`EXTENSION_ALIASES`, `EXTENSIONS`) are shared by the resolver and `classify_specifier`; change them in one place.
- A relative import that doesn't resolve is kept as an edge with `resolved: None`. It gets no namespace and is reported as `UndefinedDependencyNamespace`. It is ignored instead if its specifier has a known non-source extension, or reported as a scope warning if it points lexically outside the root or into a nested project (see `design.md`, *Unresolved imports*). Non-source is checked before scope.
- Resolved in-project imports carry `ResolvedTarget { path, form }`. `form` is `None` only when the resolution matches no `SpecifierForm` (e.g. symlinks); such imports are exempt from the specifier policy. The policy produces warnings only, never violations (see `design.md`, *Specifier Policy*).
- `specifierPolicy` is a top-level `depend.json` property: `any` (default, all forms), `explicit` (`exact` + `substituted`) or `source` (`exact` only). It is omitted when writing a config whose policy is `any`, so `init` output is unchanged. An invalid value is an ordinary config load error.
- The graph contains only supported source files: whatever `dependencies::is_source_file` (oxc's `SourceType::from_path`) accepts, currently `.js .mjs .cjs .jsx .ts .mts .cts .tsx`. Other files are not graph nodes, and imports that resolve to them (`.css`, `.json`, `.svg`, …) are ignored. `require()` is not extracted.
- A nested project owns its whole subtree. The enclosing project skips it (via path exclusions passed to `dependencies/`) and reports imports into it as scope warnings. The LSP assigns a document to the one project for which `project::owns_path` holds. `dependencies/` only knows "excluded path" (`OutOfScopeReason::ExcludedPath`); the CLI and LSP word it as "nested project" because every analysis caller passes nested roots as the excluded paths.
- `--exclude` names (and the defaults in `resolve_args.rs`) put a file outside the analysis entirely when any component of its root-relative path matches (`has_excluded_component` in `dependencies/is_excluded.rs`, the one predicate for both the walk and the resolver). Imports that resolve, or lexically point, into an excluded path are ignored: no edge, no warning. An excluded document gets no LSP diagnostics. Order: non-source → outside root → nested project (scope warning) → excluded (ignored). See `design.md`, *Exclusions*.
- A source file that can't be read stays a graph node with no imports (`FileData::default()`, logged). `build_graph` also adds any resolved target the walk missed as a node, so every `ResolvedTarget.path` is in `graph.nodes`. Don't break this invariant: the whole-project and single-document paths only agree because of it.

**Flagged (don't treat as settled):** `design.md` says rules referencing undefined namespaces are disallowed, but the code doesn't validate this. It also says a namespace appears only once per membership; a file can be in the same namespace through both its file and folder membership, so it can appear twice. Ask before you change any of these.

**Folder namespace memberships (decided, see `docs/audit.md` §6.1).**
- **Directories get folder memberships as presentation data only**, for the `/api/analysis` folder nodes. They never reach namespace edges, rule evaluation, violations, `NamespaceMembership` or `ResolvedNamespaces`.
- **Matching (Policy A):** `namespaces::resolve_folder_memberships` matches a directory's plain relative path against the `folders` declarations only.
  - It uses the same compiled globs and the same last-match-wins helper as the folder part of file memberships (`namespaces/resolve_memberships.rs`), so there is one matching policy.
  - So `src/ui/**` matches the directories below `src/ui`, not `src/ui`.
  - Don't add a second policy for directories (trailing separators, other `GlobBuilder` options).
- **The candidate set is the API tree's folder nodes** (`api/get_analysis/build_tree.rs`), not `DependencyGraph.folders`.
  - The root is never passed to the matcher: its `namespace` is always `null`.
  - Project nodes get none.
  - The declarations come from `ProjectReport.folder_patterns`, the snapshot the analysis used. The handler never re-reads `depend.json`.
- **The CLI and LSP don't present directories,** so they have no counterpart. This is the stated exception to the shared-path invariant.
- **A folder's namespace must never be read as its files' namespace.**
- **Changing glob semantics is a separate idea**, exploratory and not approved: see `docs/future-ideas.md`.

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

- **Rust LSP server (`depend lsp`)** owns all analysis, project discovery, config loading, error reporting to the client (`show_message`) and diagnostics. It works on document text that the editor sends, not on disk content.
- **`depend-vscode`** is only a launcher and client. It:
  - finds the bundled binary at `bin/<platform>-<arch>/depend`;
  - resolves the `depend.projectRoot` setting (relative to the first workspace folder);
  - starts `depend lsp --root <projectRoot> --verbose` over stdio for JS/TS documents.

  **Don't add analysis, config parsing or rule logic to the extension.** If the extension needs new behaviour, add it to the server and expose it through LSP.
- The CLI contract (`lsp` command, `--root`, `--verbose`) is shared between `src/config/resolve_args.rs`, `main.rs` and `depend-vscode/src/lsp/languageClient.ts`. Change them together.
- Violation wording lives in `violations/violation_description.rs` (CLI) and `lsp/diagnostics.rs` (LSP). Warning wording lives in `cli/describe_warnings.rs` (CLI) and `lsp/diagnostics.rs` (LSP). Keep each pair in sync when you add or change a kind. Don't unify them without asking.
- All LSP diagnostics have `WARNING` severity. Scope and specifier warnings carry the code `scope` / `specifier`; rule violations carry no code. Don't add codes to violations without asking (it changes the LSP contract).
- The CLI prints violations, then scope warnings, then specifier warnings, all as `⚠ depends(<code>): …` blocks. The summary is `Found N violations.` without warnings and `Found N violations, M warnings.` with them.
- Extension code is ESM TypeScript, bundled by esbuild into one file (`dist/extension.js`, `vscode` external). Because everything is bundled, packaging uses `--no-dependencies`.

## Build and packaging

Use the `Justfile` recipes rather than ad-hoc commands:

| Recipe | Purpose |
|---|---|
| `just build` | Debug `cargo build` of the Rust executable. Nx `depend:build` runs this. |
| `just dev-frontend` | Vite dev server with HMR for `depend-frontend` (`pnpm run dev`). For development only. |
| `just build-frontend` | Production frontend build (`pnpm run build` in `depend-frontend/`). Vite empties `staging/` and writes the build there. |
| `just build-release` | Release `cargo build --release` of the native Rust executable only. |
| `just dist` | `build-frontend` and `build-release`, then `scripts/assemble-dist.sh` → `target/dist/<platform>/{depend, frontend/}`. The complete, editor-neutral distribution. |
| `just build-vscode` | `dist`, then `scripts/package-vscode.sh` copies `target/dist/<platform>/` into `depend-vscode/bin/<platform>/`. Then bundles the extension with `pnpm run build` in `depend-vscode/`. |
| `just package-vscode` | `build-vscode`, then `vsce package` → `depend-vscode/depend-vscode-0.0.1.vsix`. |
| `just install-extension` | `package-vscode`, then installs the `.vsix` into VS Code. Nx `depend:install-extension` runs this. |

Pipeline: `install-extension → package-vscode → build-vscode → dist → build-frontend + build-release`. `build` and `dev-frontend` are standalone.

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
  - Frontend changes: `just dev-frontend` (Vite with HMR). It needs no production build and no Rust. The dev server doesn't proxy `/api` to `config-server` yet; that will be needed once endpoints exist.
  - The production bundle against the server: `just build-frontend`, then `cargo run -- config-server`. Debug builds serve `staging/` directly, so `dist` isn't needed.
  - The real release layout: `just dist`, then `target/dist/linux-x64/depend config-server`.
- The extension ships the binary and frontend it was packaged with. After Rust changes that affect LSP behaviour, or after frontend changes, rebuild with `just build-vscode`, or the extension keeps running the old build.
- `depend-vscode/bin/linux-x64/depend` is tracked in git, so every extension build rewrites it. The staged `bin/*/frontend/` is gitignored.
- There is no Justfile recipe for tests or lints. Run `cargo test`, `cargo clippy` and `cargo fmt` directly. Nx (`project.json`) only wraps `build` and `install-extension`.
- `build-graphviz` needs Graphviz `dot` on `PATH`.
