# depend

`depend` is a Rust linter for import dependencies and architectural direction in JS/TS projects. It parses imports, builds a file dependency graph, assigns files to the namespaces declared in `depend.json`, and reports imports the rules don't allow. Results can be shown on the CLI, in Graphviz output, or in VS Code through an LSP server and the `depend-vscode` extension.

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
| `project/` | Putting the stages together for one project: the whole project, a single document, or initialising a new `depend.json` (`init_project`). Both analysis entry points return a `ProjectAnalysis` (violations, scope warnings, specifier warnings). | Hold stage logic itself. |
| `cli/`, `graphviz/` | Presentation of violations, warnings and the graph. | Hold analysis logic. |
| `lsp/` | LSP lifecycle, project/config state per workspace, mapping violations and warnings to diagnostics. | Reimplement analysis. Call into `project/`. |
| `main.rs` | Command dispatch, exit codes, logger setup. Only rule violations and analysis failures decide the `analyze-rules` exit code; warnings never do. | Grow analysis logic. |

### `depend init`

`depend init [--root <dir>] [--exclude <name>]...` writes a starting `depend.json` at the root, generated from the current dependency graph (format: see `design.md`, *Initialisation*).

- If `<root>/depend.json` already exists, it logs an error and exits `1` without touching anything. The write uses `create_new`, so an existing config is never overwritten, even under a race.
- Every `depend.json` under the root is a nested project: its subtree is excluded from the graph and from the generated config.
- On success it prints the path and counts to stdout and exits `0`. Other errors exit `2`, like the other commands.
- The LSP and the extension don't use `init`.

A project is the directory that contains a `depend.json`. Both the CLI and the LSP discover projects through `project::discover_projects`, which uses `recurse` (a local crate at `~/dev/rust-libs/recurse`) to find every `depend.json` under `--root` and records each project's nested project roots. Read `recurse`'s source before you change how discovery works.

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

**Flagged (don't treat as settled):** `design.md` says rules referencing undefined namespaces are disallowed, but the code doesn't validate this. It also says a namespace appears only once per membership; a file can be in the same namespace through both its file and folder membership, so it can appear twice. Ask before you change any of these.

## Rust conventions

- Edition 2024. There are no `mod.rs` files. Each directory has a facade file with the same name (`foo/foo.rs`), declared with `#[path = "foo/foo.rs"] mod foo;`. The facade declares the submodules privately and re-exports the public surface with `pub use`. Follow this layout for new modules.
- Each file has one responsibility and is named after its main function (`resolve_memberships.rs`). Keep internals `pub(super)` or private.
- Errors:
  - Fallible functions that cross a component boundary return `Result<T, Box<dyn std::error::Error + Send + Sync>>`. The `Send + Sync` is needed by rayon and tokio.
  - Inner helpers may return concrete error types and use `?`.
  - Problems with one file or one import are logged with `log::warn!` and skipped. They don't abort the run.
- Logging uses `log` + `env_logger` (stderr). `--verbose` sets the level to debug. **Nothing on the LSP path may write to stdout**, because stdout is the JSON-RPC channel.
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
| `just build` | Debug `cargo build`. |
| `just build-vscode` | Runs `scripts/package-vscode.sh`, which does a release build and copies the binary into `depend-vscode/bin/linux-x64/`. Then bundles the extension with `pnpm run build`. |
| `just package-vscode` | `build-vscode`, then `vsce package` → `depend-vscode/depend-vscode-0.0.1.vsix`. |
| `just install-extension` | `package-vscode`, then installs the `.vsix` into VS Code. |

- There is no Justfile recipe for tests or lints. Run `cargo test`, `cargo clippy` and `cargo fmt` directly. Nx (`project.json`) only wraps `build` and `install-extension`.
- The extension ships the binary it was packaged with. After Rust changes that affect LSP behaviour, rebuild with `just build-vscode` or the extension keeps running the old binary.
- Only `linux-x64` is staged today. If you add a platform, it has to be handled in both `package-vscode.sh` and the extension's binary lookup.
- `build-graphviz` needs Graphviz `dot` on `PATH`.
