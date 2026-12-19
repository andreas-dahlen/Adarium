# depend

`depend` is a Rust linter for import dependencies and architectural direction in JS/TS projects. It parses imports, builds a file dependency graph, assigns files to the namespaces declared in `depend.json`, and reports imports the rules don't allow. Results can be shown on the CLI or in VS Code through an LSP server and the `depend-vscode` extension. `depend config-server` serves the `depend-frontend` web app and its `/api` over local HTTP.

The project is deliberately made of small, composable functions, not a framework. Keep it that way.

The analysis is a pipeline of stages that pass owned structs along: `dependencies/` builds the graph, `namespaces/` classifies its edges, and `violations/` and `specifiers/` judge them. `project/` runs it for the CLI, the LSP and the API alike ([*How the analysis pipeline works*](docs/doc.architecture.md#how-the-analysis-pipeline-works)).

## Documentation

| Document | Owns | Read it |
|---|---|---|
| [`docs/doc.design.md`](docs/doc.design.md) | The specification: `depend.json`, namespaces, rules, analysed imports, resolution, exclusions, scope, the specifier policy, diagnostics output and every command | Before touching `namespaces/`, `violations/`, `specifiers/`, the resolver, or any command's behaviour |
| [`docs/doc.config-server-api.md`](docs/doc.config-server-api.md) | The HTTP contract of `config-server`, which the frontend relies on | Before any change under `api/` or `config_server/`; update it with every endpoint change |
| [`README.md`](README.md) | A guide to the API for frontend work: what each endpoint is for, how to call it, and what is planned. It summarises the contract and links to it; the contract wins | When starting frontend work. Keep it in step when an endpoint changes |
| [`docs/doc.architecture.md`](docs/doc.architecture.md) | How the code is organised and why: the pipeline, who owns what, discovery, the config server, the API, where the specification is implemented, build and packaging | Before any structural change: a new stage, field, command or endpoint ([*Adding an API endpoint*](docs/doc.architecture.md#adding-an-api-endpoint)), or moving work between components |
| [`docs/roadmap.md`](docs/roadmap.md) | Planned implementation work for everything but the frontend's own: Rust, the CLI, the LSP and extension, the API and cross-cutting work. Its features and tickets, their status, dependencies and order, each ticket's open decisions with the proposals made so far (among them those about editing `depend.json` through the API, feature `dp-ypuyg`), and the `dp-` id format the whole project uses. Frontend work is in [`depend-frontend/docs/roadmap.md`](depend-frontend/docs/roadmap.md) | When choosing what to work on next, or before investigating a ticket. Its statuses don't have their shared meanings: see [*Exceptions to the workspace guidance*](#exceptions-to-the-workspace-guidance) |
| [`docs/implementation-spec/`](docs/implementation-spec/) | The documents of each ticket in `docs/roadmap.md`, in a folder named by its id: its exploration document and its implementation specs. Their conventions are the workspace's ([`.claude/docs/`](../.claude/docs/README.md)) | Before exploring, specifying or implementing a ticket that has a folder here |
| [`docs/future-ideas.md`](docs/future-ideas.md) | Ideas and open questions. Nothing in it is approved; an idea becomes work when it becomes a ticket in a roadmap | When a task touches one of its topics |
| [`docs/project-outcomes-investigation.md`](docs/project-outcomes-investigation.md) | Working document: the implementation plan of roadmap feature `dp-c2mg5`, with each step's purpose, scope, agreed decisions, open questions and completion criteria, followed by the stage investigations those steps rely on. The shared principles themselves are **Planned** in `doc.architecture.md` (*How analysis problems are kept*) | Before working on a step of `dp-c2mg5`: read the step's section of the plan first |
| [`depend-frontend/CLAUDE.md`](depend-frontend/CLAUDE.md) | The frontend's working rules, critical reminders and checks | Before working in `depend-frontend/` (loaded automatically there) |
| [`depend-frontend/README.md`](depend-frontend/README.md) | The frontend package and its scripts | When a frontend script's behaviour matters |

## Exceptions to the workspace guidance

**The roadmaps follow an earlier status model** until they are migrated. This goes for `docs/roadmap.md` and the frontend's roadmap. Read [the full exceptions](docs/roadmap.md#exceptions-to-the-shared-conventions) before acting on any ticket; they replace these shared defaults:

- **What the statuses mean** (`.claude/docs/roadmaps.md`). **Ready** means ready to investigate and plan, never approved for implementation. The approval is the marker `implementation-ready, agreed` beside a ticket's **Spec:** line, and it isn't an instruction to start. Existing status values aren't changed, and new tickets don't start as Not started.
- **How a ticket is completed and deleted** (`.claude/rules/roadmaps-and-specs.md`). No status shows that work is implemented, so `/explore` checks before deleting a ticket, and never deletes one that is implemented but not documented. Completed tickets are marked Done by `write-doc`, then deleted by `/explore`.
- **That authoritative documents hold nothing unbuilt** (`.claude/rules/documentation.md`). Existing **Planned** notes stay: they are agreed, not built. New decisions go to the ticket's exploration document, never into a new **Planned** note.

## Working rules

**Change the owner.** Find the component that owns the change ([*Who owns what*](docs/doc.architecture.md#who-owns-what)) and make it there. If it seems to belong in two places, stop and ask; don't duplicate it. If you find logic already duplicated across components, flag it; don't add a third copy.

**No framework structure.** Don't add a crate, trait, generic layer or framework-style structure (plugin registries, builders, service objects) unless the task actually needs it. A plain function with explicit inputs and outputs is the default. If you think a new dependency is justified, say why before adding it.

**Contracts are explicit.** Namespace membership, rule evaluation, violation kinds, CLI commands, flags and exit codes, LSP behaviour and the config-server HTTP API are all contracts. Don't change one silently: if a change alters any of them, say so explicitly and update the specification, `docs/doc.design.md` for behaviour and commands, `docs/doc.config-server-api.md` for HTTP.

**The frontend states its needs; the backend decides how to meet them.** For work that crosses the API, the frontend defines its user-facing requirements: the editor experiences it needs, the operations users should be able to perform and how they interact with them, and the API capabilities, data and request shapes those workflows need. The backend owns how those capabilities are represented, exposed and implemented. It may raise architectural, technical and consistency concerns and propose alternatives, but it doesn't decide on its own what the frontend needs. The frontend's implementation order depends on which capabilities exist, and its requirements inform which are built first.

**One vocabulary across surfaces.** `doc.design.md`, the CLI, the LSP, the API and the frontend share one set of terms for depend's concepts. No surface, the frontend included, introduces terms of its own. Changing a term is one deliberate decision covering every surface and contract it appears in, such as the violation kinds `disallowed-import` and `undefined-*` and the generated API types, never a rename on one surface. The surfaces already differ in a few places (for example *unclassified*, `undefined-*` and *unassigned* for a missing namespace). These are known and left as they are: don't tidy them up as a side effect of other work ([comparison](docs/doc.design.md#terms-on-each-surface)). This governs terms, not phrasing: messages stay worded for their own medium (*Extension boundary*).

**Inconsistencies go to the user.** The code is the evidence of current behaviour, not file names, comments or documentation. When it disagrees with a document (this one included), or the CLI disagrees with the LSP, or two copies of the same logic disagree, report the mismatch and ask which behaviour is intended. Don't pick a side yourself.

## Critical reminders

Each of these can be broken by an ordinary change without a compiler error or a failing test noticing. The explanations are in `docs/doc.architecture.md`.

- **The graph never sees configuration.** Graph construction never sees configuration or rules: `dependencies/` takes only a root, exclusions and/or source text. ([why](docs/doc.architecture.md#why-the-stages-are-kept-apart))
- **Stages talk only through their output structs.** Stages communicate only through their output structs. Add a field rather than reaching into another stage. ([why](docs/doc.architecture.md#why-the-stages-are-kept-apart))
- **One analysis path for the CLI and the LSP.** The CLI and the LSP share one analysis path through `project/`. A change on one side needs a matching change, or an explicit justification, on the other. ([why](docs/doc.architecture.md#why-the-stages-are-kept-apart))
- **Nothing on the LSP path writes to stdout,** because it's the JSON-RPC channel. `config-server` writes only its readiness line. ([why](docs/doc.architecture.md#how-the-config-server-starts))
- **Deterministic output.** Output order is deterministic. Don't iterate a hash map anywhere between the graph and the output. ([why](docs/doc.architecture.md#why-the-stages-are-kept-apart))
- **One loading path for `depend.json`.** Every entry point loads a project's configuration through `project::load_project_config`, never `config::load_depend_config` directly: it is what applies the configuration checks, so a direct call silently skips them. ([why](docs/doc.architecture.md#the-configurations-problems))
- **Every id comes from `path_to_id`.** Every project and node id is built by `path_to_id`. ([why](docs/doc.architecture.md#how-the-api-is-built))
- **No write before auth.** No API endpoint may write until the per-launch token and the `Host` check exist. ([why](docs/doc.architecture.md#adding-an-api-endpoint))
- **Directory memberships are presentation only.** Directory memberships are presentation data for `/api/analysis` only. They never reach namespace edges, rule evaluation or violations. ([why](docs/doc.architecture.md#directory-memberships))

## Rust conventions

- Edition 2024. There are no `mod.rs` files. Each directory has a facade file with the same name (`foo/foo.rs`), declared with `#[path = "foo/foo.rs"] mod foo;`. The facade declares the submodules privately and re-exports the public surface with `pub use`. It may also hold the component's entry functions when they only compose its submodules, as `project/project.rs` does. Follow this layout for new modules.
- Every other file has one responsibility and is named after its main function (`resolve_memberships.rs`). Keep internals `pub(super)` or private.
- Errors:
  - Fallible functions that cross a component boundary return `Result<T, Box<dyn std::error::Error + Send + Sync>>`. The `Send + Sync` is needed by rayon and tokio.
  - The exception: when callers need to branch on why something failed, return a concrete error type that implements `std::error::Error + Send + Sync`, so it still boxes with `?`. `project::load_project_config` returns `ConfigFailure` this way.
  - Inner helpers may return concrete error types and use `?`.
- A problem with one file or one import never aborts the run. A failure to read something (a file, a directory entry) is logged with `log::warn!` and the run continues; a file that can't be read stays in the graph ([*The graph invariant*](docs/doc.architecture.md#the-graph-invariant)). In `dependencies/`, the failure is also recorded in `DependencyGraph.problems`, and the warning is written from that record, once, in `create_dependency_graph`: add a variant rather than a separate `log::warn!` ([*The source tree's problems*](docs/doc.architecture.md#the-source-trees-problems)). Imports that are reported or deliberately ignored, such as an unresolved or a non-source import, are expected outcomes and are logged at `log::debug!`.
- Logging uses `log` + `env_logger` (stderr). `--verbose` sets the level to debug; without it only errors are logged, and `RUST_LOG` overrides both.
- Unit tests go inline in `#[cfg(test)] mod tests` and use `tempfile` for filesystem fixtures. Integration tests in `tests/` drive the compiled binary (`CARGO_BIN_EXE_depend`). Add or update tests next to the behaviour you change.

## Extension boundary

The split of responsibilities between the language server and the extension is strict:

- **The Rust LSP server (`depend lsp`)** owns all analysis, project discovery, config loading, error reporting to the client (`show_message`) and diagnostics. At startup it analyses every project from disk; after that it analyses each opened or saved document from the text the editor sends. It reads each `depend.json` once, at startup, and that snapshot serves the startup analysis and every document analysis, so a change to `depend.json` needs a restart (`docs/doc.design.md`, *Commands › lsp*).
- **`depend-vscode`** is only a launcher and client. It finds the bundled binary at `bin/<platform>-<arch>/depend`, resolves the `depend.projectRoot` setting (relative to the first workspace folder), and starts `depend lsp <projectRoot> --verbose` over stdio. Which documents it sends is described in [*The extension*](docs/doc.architecture.md#the-extension).

**Don't add analysis, config parsing or rule logic to the extension.** If the extension needs new behaviour, add it to the server and expose it through LSP.

- The CLI contract (the `lsp` command, its directory argument, `--verbose`) is shared between `src/args/parse_args.rs`, `main.rs` and `depend-vscode/src/lsp/languageClient.ts`. Change them together.
- Violation wording lives in `violations/describe_violation.rs` (CLI) and `lsp/diagnostics.rs` (LSP); warning wording in `cli/describe_warnings.rs` (CLI) and `lsp/diagnostics.rs` (LSP). The two sides are worded for their own medium, not identically. Change each pair together when you add or change a kind, and don't unify them without asking.
- Diagnostic severity, diagnostic codes, the CLI's output order and its summary line are specified in `docs/doc.design.md`, *Diagnostics Output*. Don't add codes to violations without asking: it changes the LSP contract.

## Verifying a change

depend is verified with Cargo and pnpm directly, not through Nx targets: Nx (`project.json`) only wraps `build` and `install-extension`, and there is no Justfile recipe for tests or lints.

- Rust changes: `cargo build`, `cargo test`, `cargo clippy` and `cargo fmt`, as appropriate.
- `cargo test` also regenerates the frontend's API types in `depend-frontend/src/types/api/generated/` from the response types. After changing a response type, run it, then `pnpm run type` in `depend-frontend/`. ts-rs doesn't delete files, so remove the generated file of a renamed or removed type by hand ([*The frontend's TypeScript types*](docs/doc.architecture.md#the-frontends-typescript-types)).
- Extension changes: also `pnpm run type` and `pnpm run build` in `depend-vscode/`.
- Frontend work runs against the real API with `just dev-frontend` and `just dev-api` side by side. The frontend's own checks are in [`depend-frontend/CLAUDE.md`](depend-frontend/CLAUDE.md#verifying-a-change).
- After Rust changes that affect LSP behaviour, or after frontend changes, rebuild the extension with `just build-vscode`, or it keeps running the old build.
