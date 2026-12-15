# depend: architecture

This document explains how `depend`'s code is organised and why: how an analysis flows from source files to diagnostics, which component owns each part of that work, and how the three ways of running `depend` (the CLI, the language server and the config server) share it. Read it before a structural change: a new stage, field, command or API endpoint, or anything that moves work between components.

It doesn't repeat what `depend` promises from the outside. The behaviour of `depend.json`, namespaces, rules and commands is specified in [`doc.design.md`](doc.design.md), and the HTTP contract of the config server is in [`doc.config-server-api.md`](doc.config-server-api.md). This document links to those and explains where in the code each promise is kept. The working rules and the short list of constraints to keep in mind on every change are in [`../CLAUDE.md`](../CLAUDE.md).

## One analysis, three front ends

`depend` is one binary with three ways in. `lint` prints diagnostics on the command line, `lsp` publishes them to an editor, and `config-server` (or `config`, which also opens a browser) serves a web frontend and a JSON API that show a project as a tree. `main.rs` parses the command and hands it to `cli/`, `lsp/` or `config_server/`.

None of the three front ends analyses anything itself. They all call the same functions in `project/`, which run the same stages in the same order. That's the central design decision: a file gets the same violations whether you look at it in the terminal, in VS Code or in the browser, because there is only one piece of code that decides. The cost is a discipline. A change that one front end needs has to be made in `project/` or below, where the others see it too, or be justified as specific to that front end.

```
main.rs ──▶ cli/            (lint)            ─┐
        ──▶ lsp/            (lsp)              ├─▶ project/ ──▶ dependencies/ → namespaces/ → violations/, specifiers/
        ──▶ config_server/  (config-server)    │
               └─ api/      (/api handlers)   ─┘
```

## How the analysis pipeline works

An analysis is a short pipeline. Each stage takes the previous stage's output struct by value, adds one kind of knowledge, and produces its own struct:

1. `dependencies/` finds the project's source files, parses their imports and resolves each one to a file. Its output is a `DependencyGraph`: the files as nodes, each resolved or unresolved relative import as an edge, and the imports that leave the project in a separate `out_of_scope` list.
2. `namespaces/` reads the `folders` and `files` declarations of `depend.json`, works out which namespaces each file belongs to, and turns every graph edge into a `NamespaceEdge` between the memberships of its two ends.
3. `violations/` evaluates the `rules` against those namespace edges and produces a `Violation` for each import that no rule allows.
4. `specifiers/` runs beside the namespace stages. It reads the graph's edges, which already carry how each specifier was written, and checks them against the project's `specifierPolicy`, producing `SpecifierWarning`s.

`project/` collects the violations, the out-of-scope imports (as scope warnings) and the specifier warnings into one `ProjectAnalysis`, which the CLI and the LSP present.

```
dependencies ──DependencyGraph──▶ namespaces ──NamespaceEdge────────────▶ violations ──Violation──────────┐
     │                               ▲ config.folders/files                    ▲ config.rules                ├─▶ project::ProjectAnalysis ─▶ cli / lsp
     ├──graph edges (resolved, classified)──▶ specifiers ──SpecifierWarning──────────────────────────────────┤
     │                                          ▲ config.specifier_policy                                    │
     └──DependencyGraph.out_of_scope (OutOfScopeImport, not edges) ──────────────────────────────────────────┘
```

There are two entry points through this pipeline, and they differ only in where the graph comes from:

- **A whole project** (`project::analyze_project_report`) walks the directory, reads every file from disk and builds a `DependencyGraph`. The CLI uses it through `analyze_project` and `analyze_projects`. The LSP's startup analysis goes through `analyze_loaded_projects`, which takes each project's configuration already loaded instead of reading `depend.json`. Both run the same stages over the whole graph (`analyze_graph`) and differ only in who loads the configuration. The config server uses `analyze_project_report` directly, because to draw a tree it also needs what the CLI throws away: the graph, the file memberships, the `folders` declarations the analysis used, and the allowed pairs its rules define. They come back together as a `ProjectReport`. Everything in it that comes from `depend.json` is taken from the one `config` that `analyze_project_report` loads, so it all describes one version of the file. `/api/analysis` promises this, and the handler never reads the configuration itself.
- **A single document** (`project::analyze_document`) is what the LSP runs when a file is opened or saved. It parses the text the editor sent, resolves its imports against the files on disk, and builds a `FileGraph`, which holds that one file's edges and out-of-scope imports. The namespace, rule and specifier stages then run on it exactly as on a whole graph, with the configuration the LSP loaded at initialisation (`lsp/initialize.rs`). That load is the project's only one: `LoadedProject` keeps it as an `Arc<DependConfig>`, and the startup analysis (`lsp/initialized.rs`) passes the same snapshot to `analyze_loaded_projects`, so startup and document diagnostics always come from one configuration ([`doc.design.md`, *Commands › lsp*](doc.design.md#lsp)). `initialize` stores the projects before it responds, so the snapshot exists before any document arrives.

### Why the stages are kept apart

Four properties of this pipeline are what make it predictable, and an ordinary change can break each of them without a compiler error.

**The graph doesn't know about configuration.** `dependencies/` takes only a root, exclusions and paths or source text. It never sees `depend.json`, and the graph is never filtered by namespace. That's why one graph can be checked against any configuration, and why `init` can generate a configuration from a graph without anything to start from. If configuration leaked into graph building, a change to `depend.json` could change which imports exist, not just which are allowed.

**Stages talk only through their output structs.** When a later stage needs more information, the earlier stage gains a field in its output struct; the later stage doesn't reach into its internals. That keeps each stage testable on its own and keeps the dependencies between components pointing one way, down the pipeline.

**The CLI and the LSP share one path through `project/`.** Discovery, analysis and violation kinds must behave the same in both. A change on one side needs a matching change on the other, or an explicit reason why not. There are two stated exceptions. Directory memberships are presented only by the API (see [Directory memberships](#directory-memberships)). And `lint` works from a starting directory, which the LSP has none of: the editor supplies the LSP's root, and the LSP lints everything below it. `lint` chooses its projects by also searching upward, and restricts what it reports to its directory (`ProjectAnalysis::retain_within`), but each project's analysis goes through the same discovery and the same `analyze_projects` path as before (see [How projects are discovered](#how-projects-are-discovered)).

**The order is deterministic.** `ProjectSources.files` is a `BTreeMap`, so the graph's `edges` and `out_of_scope` come out ordered by source path, then by position in the file. Every later stage keeps that order, and the CLI's output order ([`doc.design.md`, *Diagnostics Output*](doc.design.md#diagnostics-output)) depends on it, so nothing between the graph and the CLI's output may iterate a hash map. `/api/analysis` doesn't use this order: it re-sorts edges into the tree order its contract defines (`link_to_edges::sorted_edges`) and lists violations and warnings in that edge order.

## Who owns what

Each component has one responsibility, and the "must not" column matters as much as the "owns" column: it's what keeps the stages independent and the front ends thin. When a change seems to belong in two places, that's a sign to stop and decide on the owner, not to put half in each. Logic that turns up duplicated across components is a bug to report, not a pattern to extend with a third copy.

| Component | Owns | Must not |
|---|---|---|
| `dependencies/` | Finding source files, parsing imports (oxc), resolving them to project files, and building `DependencyGraph` (paths relative to the project root). Classifying each resolved import's `SpecifierForm` (`classify_specifier`), and collecting imports that leave the project in `out_of_scope`, never as edges. It has a whole-project entry point and a single-file one that works on in-memory text. | Know about `depend.json`, namespaces, rules or the specifier policy. |
| `args/` | Parsing the command line with `clap` (`parse_args`): the command (`Command`), its directory, its flags and the default exclusions, and reporting argument errors. A new command is a variant of the private `CliCommand` plus a `Command` variant; `main.rs` matches on `Command` exhaustively. | Read `depend.json` or analyse anything, or let `clap`'s types leave `args/`. |
| `config/` | Loading and writing `depend.json`. | Parse the command line, or analyse anything. |
| `namespaces/` | Mapping paths to namespace memberships (globs), and turning graph edges into namespace edges. Generating a starting configuration from a graph for `init` (`generate_file_declarations`: one file declaration per connected file, and one rule per importing file). | Read or write files, or evaluate rules. |
| `violations/` | What the rules allow: expanding them into allowed pairs (`allowed_pairs`), the one definition of what they permit. Evaluating namespace edges against those pairs (`find_violations`), and describing violations. | Know about the filesystem, the graph or the output format. |
| `specifiers/` | Evaluating the project's `specifierPolicy` against already-resolved, already-classified imports, producing `SpecifierWarning`s. | Resolve or classify imports, or know about namespaces and rules. |
| `project/` | Putting the stages together for one project: the whole project, a single document, or initialising a new `depend.json` (`init_project`). Both analysis entry points return a `ProjectAnalysis`; `analyze_project_report` also keeps the graph, file memberships, `folders` declarations and allowed pairs (`ProjectReport`). `analyze_projects` analyses several projects in parallel, with results in input order: it is the CLI's multi-project path. The LSP's startup analysis uses `analyze_loaded_projects`, which takes each project's configuration already loaded. Both run the same stages through `analyze_graph`; `ProjectAnalysis::append` merges results. Project discovery (`discover_projects`, `owns_path`, `excludes_path`), and finding the project that owns a directory (`find_project_root`). `ProjectAnalysis::retain_within` keeps only the findings of files at or below a directory. `resolve_folder_memberships` passes presentation-only directory matching through from `namespaces/`. | Hold stage logic itself. |
| `cli/` | Presenting violations and warnings on the terminal. | Hold analysis logic. |
| `lsp/` | The LSP lifecycle, project and configuration state per workspace, and mapping violations and warnings to diagnostics. | Reimplement analysis. It calls into `project/`. |
| `config_server/` | The `config-server` HTTP lifecycle (bind, readiness line, graceful shutdown), finding and serving the built frontend, opening the browser, and mounting `api/` at `/api`. | Hold analysis, config or API logic. |
| `api/` | The `/api` router, its shared state (`ApiState`) and error shape (`ApiError`), and one file, or folder, per handler. Response types are prefixed `Api` (`ApiViolation`) so they never shadow domain types. The one exception is `GET /api/config`, which embeds `config::DependConfig` as it is: `depend.json`'s own format is the contract there, so renaming one of its serde fields changes the API too. In test builds, the response types and `DependConfig` also generate the frontend's TypeScript types ([*The frontend's TypeScript types*](#the-frontends-typescript-types)). | Hold analysis or config logic. Handlers are adapters: they call `project/` and `config/` to do the work, and use domain types only to map the results into responses. |
| `main.rs` | Command dispatch, exit codes ([`doc.design.md`, *Commands*](doc.design.md#commands)), logger setup. | Grow analysis logic. |

## How the command line is parsed

`args/parse_args.rs` describes the command line as private `clap` derive types and converts what `clap` parses into `CliArgs`, the plain struct `main.rs` uses. The command line is specified in [`doc.design.md`, *Commands*](doc.design.md#commands).

- **Why `clap`.** The command line has an optional command (none means `lint`), a directory that is optional for most commands and required for `lsp`, flags every command accepts and one that only the server commands accept. `clap` expresses each of these directly, and it generates the help and the version output from the same definitions, so they can't drift from the arguments. Help and version are `clap`'s defaults; the only settings are `version` on the top level, with no `propagate_version`, and an `after_help` that names the default command ([`doc.design.md`, *Commands*](doc.design.md#commands), *Help and version*).
- **Flags on both sides of the command.** `--verbose` and `--exclude` are a group (`SharedFlags`) declared on the top level and again on each command; `parse` combines the two. `clap`'s `global = true` would be shorter but loses values: an `--exclude` after the command replaces one given before it.
- **Doc comments are help text.** `clap` turns the `///` doc comments on the private types into the help, so they are written for users, and notes for maintainers are `//` comments. Every command variant has a `///` of its own: a command without one is described by the doc comment of a group it flattens, so `lint` would be described by the comment on `SharedFlags`. No `long_about` or `long_help` is set, which keeps `-h` and `--help` identical. A doc comment of more than one paragraph would set `long_help` too.
- **Argument errors stay in `args/`.** Help and the version reach the user the same way an argument error does: `clap` returns them as an error, which `print` writes to stdout with exit code `0`, where a real error goes to stderr with `2`. `parse_args` prints `clap`'s error itself and returns its exit code, so `main.rs` only returns that code. It returns an `ExitCode` rather than a boxed error because nothing outside `args/` could do anything with it, and so `clap`'s types never leave the component.
- **The directory.** `parse_directory` checks that a given directory exists and is a directory, and resolves it to its real path, so every command receives one canonical directory. An omitted directory is the current one, checked the same way.

## How projects are discovered

A project is a directory that contains a `depend.json`, and one command's directory can hold many, nested inside each other. The CLI, the LSP and the API all find them through `project::discover_projects`. It uses `recurse::recurse_downwards`, from a local crate at `~/dev/rust-libs/recurse`, to collect every `depend.json` under the root, and records each project's nested project roots. `recurse`'s crate documentation describes its two traversals, downwards and upwards, and the symlink rule they share. Read `recurse`'s source before changing how discovery works.

`recurse` also provides the upward search, `recurse_upwards`: the nearest directory at or above a starting directory that holds a given file. It follows the same rule as discovery for what makes a project: a `depend.json` that is a symlink never counts, in either direction. `project/find_project_root.rs` builds on it: `find_project_root` returns the root of the project that owns a directory, the nearest `depend.json` at or above it, whatever the exclusions (see [`doc.design.md`, *Project Boundaries*](doc.design.md#project-boundaries)). It's cheap, because it looks only upward.

`init` uses `find_project_root` only to name an enclosing project (see [Initialising a project](#initialising-a-project)), and `config` and `config-server` use it to find the server's directory (see [How the config server starts](#how-the-config-server-starts)). `lint` uses it to find the owning project of its directory ([`doc.design.md`, *lint*](doc.design.md#lint)), then discovers downward once, with `discover_projects` from the owner's root. From that one result it keeps the owner, with every nested root, including those outside the directory, so that the owner's graph stops at all of its nested projects, as from its root. Of the nested projects, it keeps only those at or below the directory, each with its own nested roots. Because the walk starts at the owner's root, a directory it can't read, even one between the owner and the directory, is only a warning, and projects beneath it are missed exactly as from the root. Not being able to read the directory being linted is an error, which `lint` checks itself. Each project is analysed as from its root, and `retain_within` then drops the findings of files outside the directory. It never alters a finding, so the graph root, nested boundaries, scope warnings and unresolved imports are exactly those of a run from the root.

There are two directory walkers, and they're separate on purpose because they answer different questions. Discovery asks "where are the projects?" and walks the whole root. The source walk (`dependencies/gather_paths.rs`) asks "which files belong to this one project?". It stops at the project's nested roots, because a nested project owns its subtree ([`doc.design.md`, *Project Boundaries*](doc.design.md#project-boundaries)). They share behaviour, not implementation: `recurse` is a reusable library and the source walk is depend's own, and their traversals stay separate. Three behaviours must stay in step:

- Neither follows symlinks.
- Neither enters a directory whose name is excluded. Discovery skips directories with an excluded name, so a `depend.json` under `node_modules` doesn't make a project. The source walk skips any path with an excluded component, through the same predicate the resolver uses (see [Exclusions and nested projects](#exclusions-and-nested-projects)).
- Both report what they can't read below their root with `log::warn!` and carry on; failing to read the root itself is an error. The source walk logs each failure itself. `recurse` has no logging policy: `recurse_downwards` returns the failures as data (`Discovery::unreadable`), and `discover_project_roots` sorts them by path and logs them, saying a project inside would not be found. One difference in order remains: `recurse` inspects an entry before it can tell that it is a directory with an excluded name, so a failure to inspect such an entry is reported, where the source walk, which checks the name first, says nothing. During `lint`, a directory neither can read is reported by both, each with its own consequence.

Exclusions are passed as `&[String]` throughout, the type their owners store (`CliArgs`, the LSP `Backend`, `ApiState`). The one conversion to `&str` happens at the call to `recurse::recurse_downwards`, inside `discover_projects`.

## How the config server starts

`depend config-server` and `depend config` are the same server. Before starting it, `main.rs` resolves the server's directory, the nearest `depend.json` at or above the command's directory, with `project::find_project_root`, and fails with `no_project_error`, the message `lint` uses too, when there is none. That happens before anything is bound or printed, so a failure leaves stdout empty and `config` opens no browser. Every request then discovers projects below that directory, and project ids are relative to it. Both commands call `serve_config_server(port, open_browser, root, exclusions)` with that directory as `root`, with `open_browser` `false` or `true`, and that flag is the only difference. There's no second startup path, so anything that changes how the server starts changes both commands. `config` opens the browser through `config_server::launch_browser`, which runs only after the readiness line has been flushed and is never awaited on the serving path. Background callers, such as an editor extension, use `config-server`. The extension doesn't start it yet.

The process contract (address, port, the readiness line, signals, exit codes) is in [`doc.design.md`, *Commands › config-server*](doc.design.md#config-server). Two parts of the code exist mainly to keep it:

- **Signal order.** `listen_for_shutdown` registers the shutdown handlers with the OS *before* the readiness line is printed. A parent process that sends a signal as soon as it reads the line can then never lose it. `tokio::signal::ctrl_c()` registers lazily, so using it would quietly break this order.
- **Frontend lookup.** `config_server/resolve_frontend_dir.rs` looks for the built frontend in `<executable dir>/frontend/`, the layout `just dist` assembles, and in debug builds then in `staging/`, where Vite writes. The lookup and the build layout have to change together (see [Build and packaging](#build-and-packaging)). Rust never builds the frontend.

Only `serve_config_server.rs` touches sockets, stdout and signals.

**Routing.** `create_router.rs` splits requests between the API and the frontend. `/api` and everything under it is mounted as `api_router`; `/api/`, which axum's `nest` doesn't match, is routed straight to the API's JSON `404`. Every other path goes to the frontend routes in `frontend_routes.rs`, which serve the built files, fall back to `index.html` for client-side routes, and answer `503` when no frontend was found. The pure `is_client_route` function decides which missing paths are client-side routes. Its tests are the executable form of the routing rules in [`doc.config-server-api.md`, *Routes outside `/api`*](doc.config-server-api.md#routes-outside-api-serving-the-frontend), so change the two together.

## Initialising a project

`depend init` runs the pipeline only as far as the graph. `project::init_project` builds the graph, asks `namespaces::generate_file_declarations` for a configuration that describes it, and writes it with `config::write_depend_config`. After writing, it looks for an enclosing project with `find_project_root`, started from the parent directory so that it can't find the file it just wrote, and returns it in `InitOutcome::Created` for `main.rs` to mention. That search changes nothing else, and a failure in it is only logged. That writer opens the file with `create_new`, so `init` can never overwrite an existing `depend.json`, even if another process creates one at the same moment. Keep that writer as it is. The LSP and the extension don't use `init`.

## How the API is built

The API is a thin layer: every handler parses a request, calls a function in `project/` or `config/`, and maps the result into response types. The endpoints, their JSON, ids and status codes are specified in [`doc.config-server-api.md`](doc.config-server-api.md), which the frontend relies on. Update it with every endpoint change. The rules every handler follows are in the doc comment of `api/api_router.rs`.

Handlers live in `api/`, one file per handler, or a folder when the handler has helpers (`api/get_analysis/`). The shared pieces are:

- `api_returns.rs`: `ApiError`, the `ApiFailure` result type, the error responses (`bad_request`, `not_found`, `internal_error`) and `ApiProjectFailure`. It's named after its contents, a deliberate exception to naming files after their main function.
- `project_query.rs`: the `?project=<id>` parameter, and finding the project it names.
- `project_id.rs`: `path_to_id`, `relative_id`, `join_id`, `project_name` and `find_project`.

**Ids are compared, never joined.** A client names a project by the id `GET /api/projects` returned. The backend only compares that id with the ids of the projects it discovered; it never joins an id onto a filesystem path. A client therefore can't make the server read outside the projects it found.

**Every project and node id is built by `path_to_id`**, directly or through `relative_id` and `join_id`. It encodes each path component so that distinct paths never share an id (the encoding is specified in [`doc.config-server-api.md`, *Paths in ids*](doc.config-server-api.md#paths-in-ids)). An id built any other way could collide with another. `init` has its own, deliberately stricter path handling (`normalize_path` in `namespaces/generate_file_declarations.rs`), because it writes glob patterns rather than ids. Keep the two separate.

**Linking diagnostics to edges.** `/api/analysis` returns violations and specifier warnings as references to edges. `link_to_edges.rs` matches them by (source file, specifier start offset). That works only because one import statement is exactly one edge, so a change that splits or merges edges has to change this key too.

### The frontend's TypeScript types

The frontend's API types are generated from the response types, so the TypeScript can't drift from the JSON. [`doc.config-server-api.md`, *TypeScript types*](doc.config-server-api.md#the-generated-typescript-types) describes the result for the frontend; this section is how it is produced.

- **ts-rs, in tests only.** `ts-rs` is a dev-dependency. Each response type carries `#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "…"))]`, so the derive exists only in test builds and the shipped binary doesn't contain it. The rename gives the TypeScript type the contract's name: `ApiAnalysis` becomes `Analysis`.
- **What is exported.** Each endpoint's top-level response type (`ApiProjectList`, `ApiAnalysisResult`, `ApiConfigResult`) and `ApiError` also carry `export`. ts-rs exports the types they use along with them, including `config::DependConfig` and its parts, which are annotated the same way.
- **Where it goes.** `.cargo/config.toml` sets `TS_RS_EXPORT_DIR` to `depend-frontend/src/types/api/generated/`. Every `cargo test` rewrites the files there, one per type. ts-rs never deletes a file: when a type is renamed or removed, delete its old file by hand.
- **Serde is the shared source.** ts-rs reads the same `#[serde]` attributes that shape the JSON (renames, tags, `flatten`, `skip_serializing_if`), so a serde change changes the JSON and the TypeScript together. To give a field a precise TypeScript type, give it a precise Rust type: `form` is the enum `ApiSpecifierForm`, and a scope warning's `reason` and `targetId` are the flattened enum `ApiScopeTarget`.
- **One hand-written type.** `ApiViolation.kind` stays the `&'static str` that `violations::describe_violation` returns, so the codes keep one source. Its TypeScript type is written in a `#[ts(type = …)]` attribute, and the test `violation_kind_type_lists_every_violation_code` (`api/get_analysis/get_analysis.rs`) fails if that union and the codes `describe_violation` returns for every `ViolationKind` aren't the same set.

### Adding an API endpoint

1. Read the rules in the doc comment of `api/api_router.rs`. `api/get_config.rs` is the smallest complete example.
2. Put the logic in `project/` or `config/`. The handler only parses the request, calls it and maps the result.
3. Define the response types in the handler's file, prefixed `Api`. Return `Result<Json<T>, ApiFailure>`, using the helpers in `api_returns.rs`. Give each response type the test-only `TS` derive with the contract's name, and `export` on the top-level one ([*The frontend's TypeScript types*](#the-frontends-typescript-types)); `cargo test` then writes its TypeScript types.
4. Take a query as `Result<Query<…>, QueryRejection>`, so a malformed one becomes a JSON `400` (`project_query.rs`), not axum's plain text.
5. Run filesystem or CPU-heavy work in `tokio::task::spawn_blocking`, and map both errors: the panicked task and the function's own.
6. Write nothing to stdout.
7. No endpoint may write until a per-launch token and a `Host` check exist. Neither is implemented. They are roadmap ticket [`dp-ypuyg-b`](roadmap.md#2b-auth-a-per-launch-token-and-a-host-check-dp-ypuyg-b), which holds the proposal made so far.
8. Register the route in `api_router.rs`; routes are relative to `/api`. Add it above the `method_not_allowed_fallback` call, which applies only to routes registered before it (a route below it answers a wrong method with axum's empty `405`, not the JSON one). Import axum's `Path` extractor as `UrlPath` if the handler also uses `std::path::Path`.
9. Write unit tests with `test_http::request` against `api_router(state)` and a `tempfile` root. `test_http` sends only a method and a path (no body, no custom headers) and rejects chunked responses. Add an integration test in `tests/config_server.rs`.
10. Add the endpoint to `docs/doc.config-server-api.md`.

## Where the specification is implemented

[`doc.design.md`](doc.design.md) is the specification for namespaces, rules, analysed imports, resolution, exclusions, scope and the specifier policy. Read the relevant section before changing `namespaces/`, `violations/`, `specifiers/` or the resolver. This section doesn't restate it; it says where each part lives in the code, and which implementation choices keep the code in line with it.

### Rules and violations

Rule evaluation is in `violations/find_violations.rs` ([`doc.design.md`, *Rule Evaluation*](doc.design.md#rule-evaluation)). The violation kind codes in `violations/describe_violation.rs` are also the API's `kind` values, so renaming one changes the API.

The rules' meaning has one definition, `violations/allowed_pairs.rs`. `allowed_pairs` expands the grouped rules into a sorted, unique list of `AllowedPair`s, and `find_violations` evaluates every import against that list (`is_allowed_pair`). The pairs `/api/analysis` shows (`ProjectReport.allowed_pairs`) come from the same function, so what the API presents as permitted and what the verdicts permit can't drift apart. The verdicts are shared by the CLI, the LSP and the API. Only the API presents the pairs, because only it shows a project's configuration.

`find_violations` decides each import's verdict and keeps only the failures. For an allowed import it stops at the first combination of a source namespace and a target namespace that is an allowed pair. So:

- an import without a violation is allowed;
- nothing records which pair allowed it, or whether a pair permits any import at all (an idea: [`future-ideas.md`, *Smaller ideas*](future-ideas.md#smaller-ideas), *Which relationships permit an import*).

A `Violation` carries both sides' memberships. `/api/analysis` doesn't repeat them, because they are the memberships of the edge's source and target nodes. `namespaces::resolve_namespaces` builds the memberships and the namespace edges from one map, and `/api/analysis` takes both from the same `ProjectReport`.

### Edges and resolution

A relative import that resolves inside the project becomes an edge carrying `ResolvedTarget { path, form }`, unless it resolves to the importing file itself: a self-import is dropped, with a debug log, because it crosses no boundary ([`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports)). The comparison is between real paths, so a self-import through a symlink is dropped too. `form` is `None` only when the resolution matches no `SpecifierForm`, for example because the resolver followed a symlink. A relative import that doesn't resolve becomes an edge with `target: None` (`DependencyEdge`), unless it's filtered out first: unresolved imports with a non-source extension are dropped, those that point lexically outside the root or into a nested project become scope warnings, and those that point into an excluded path are dropped (`dependencies/resolve_dependencies.rs`).

The resolver maps `.js/.jsx/.mjs/.cjs` specifiers to their TypeScript sources through oxc's `extension_alias` ([`doc.design.md`, *Resolution*](doc.design.md#resolution)). The tables it uses, `EXTENSION_ALIASES` and `EXTENSIONS`, are shared with `classify_specifier`, so the resolver and the specifier forms can't disagree. Change them in one place.

What counts as a source file is whatever `is_source_file` (`dependencies/parse_dependencies.rs`, using oxc's `SourceType::from_path`) accepts.

### Exclusions and nested projects

`has_excluded_component` (`dependencies/is_excluded.rs`) is the one exclusion predicate, used by both the source walk and the resolver. Next to it, `nested_root_containing` is the one nested-root predicate, used by the walk, by the resolver (`excluded_reason`) and by `project::owns_path`. Having one of each is what keeps the whole-project and single-document paths from drawing the project's boundary in different places. The default exclusions are in `args/parse_args.rs`. The resolver checks an import in this order: non-source → outside the root → nested project (scope warning) → excluded (ignored). [`doc.design.md`, *Exclusions*](doc.design.md#exclusions) gives the behaviour this order produces.

Nested projects reach `dependencies/` only as excluded paths, which come out as `OutOfScopeReason::ExcludedPath`. The CLI, the LSP and the API word that as "nested project" because every analysis caller passes nested roots as the excluded paths; `--exclude` names never produce it.

The LSP assigns an opened document to the one project for which `project::owns_path` holds, using the document's real path: `lsp/did_open.rs` canonicalises it, and the diagnostics keep the editor's URI.

### The graph invariant

Every `ResolvedTarget.path` is a node in `graph.nodes`. Two choices keep it true. A source file that can't be read stays a node with no imports (`ParsedFile::default()`, with a logged warning), and `build_graph` adds any resolved target the walk missed as a node. The whole-project and single-document paths agree only because of this invariant, so don't break it.

### The specifier policy

`specifierPolicy` is skipped when serialised if it's `any` (`SpecifierPolicy::is_any`, in `config/load_depend_config.rs`), so `init` output doesn't contain it.

## Directory memberships

A directory can have a folder namespace, but only as presentation data for the folder nodes of `/api/analysis`. The behaviour is specified in [`doc.design.md`, *Directory Memberships*](doc.design.md#directory-memberships). The code keeps it from leaking into the analysis:

- Directory memberships never reach namespace edges, rule evaluation, violations, `NamespaceMembership` or `ResolvedNamespaces`. A folder's namespace must never be read as its files' namespace.
- `namespaces::resolve_folder_memberships` uses the same compiled globs and the same last-match-wins helper as the folder part of file memberships (`namespaces/resolve_memberships.rs`), so there's one matching policy. Don't add a second one for directories (trailing separators, other `GlobBuilder` options).
- The candidates are the API tree's folder nodes (`api/get_analysis/build_tree.rs`). The handler (`get_analysis.rs`) leaves out the root before matching, and project nodes get none.
- The declarations come from `ProjectReport.folder_patterns`, the snapshot the analysis used. The handler never re-reads `depend.json`, which might have changed since.
- The CLI and the LSP don't present directories, so they have no counterpart. This is the stated exception to the shared CLI and LSP path.
- Changing glob semantics is an idea, not approved: [`future-ideas.md`, *Intuitive directory patterns*](future-ideas.md#intuitive-directory-patterns).

## The extension

`depend-vscode` is ESM TypeScript, bundled by esbuild into one file (`dist/extension.js`, with `vscode` external). Because everything is bundled, packaging uses `--no-dependencies`. The split of work between the extension and the language server is a working rule in [`../CLAUDE.md`](../CLAUDE.md#extension-boundary).

**Which documents the extension sends.** VS Code sends the server only the documents that match the client's `documentSelector` (`depend-vscode/src/lsp/languageClient.ts`). The selector matches `file` documents by VS Code language id: `javascript`, `typescript`, `javascriptreact` and `typescriptreact`. Between them, these ids cover every source extension in [`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports). VS Code gives `.js`, `.mjs` and `.cjs` the id `javascript`, `.ts`, `.mts` and `.cts` the id `typescript`, `.jsx` the id `javascriptreact` and `.tsx` the id `typescriptreact`. The server analyses every document it receives ([*Commands › lsp*](doc.design.md#lsp)), so a document missing from the selector keeps the diagnostics from the startup analysis, which don't update as you edit and save. If the list of source extensions changes, check that the selector still covers it.

## Build and packaging

The build is split by who owns each step:

- The frontend's package scripts build the frontend.
- Cargo builds the Rust executable.
- `scripts/` only assemble and copy; they never build.
- The Justfile only orchestrates.

Keep build logic out of the scripts and the Justfile. Use the recipes rather than ad-hoc commands:

| Recipe | Purpose |
|---|---|
| `just build` | Debug `cargo build` of the Rust executable. Nx `depend:build` runs this. |
| `just dev-frontend` | Vite dev server with HMR for `depend-frontend` (`pnpm run dev`), proxying `/api` to `dev-api` on the Justfile's `api_port`. It passes the port as `DEPEND_API_PORT`; without that variable, `pnpm run dev` has no proxy and `/api` is unreachable. For development only. |
| `just dev-api` | Debug `cargo run -- config-server --port <api_port>`, the API behind `dev-frontend`'s proxy. Extra arguments pass through (`just dev-api example`). For development only. |
| `just build-frontend` | Production frontend build (`pnpm run build` in `depend-frontend/`). Vite empties `staging/` and writes the build there. |
| `just build-release` | Release `cargo build --release` of the native Rust executable only. |
| `just dist` | `build-frontend` and `build-release`, then `scripts/assemble-dist.sh` → `target/dist/<platform>/{depend, frontend/}`. The complete, editor-neutral distribution. |
| `just build-vscode` | `dist`, then `scripts/package-vscode.sh` copies `target/dist/<platform>/` into `depend-vscode/bin/<platform>/`. Then bundles the extension with `pnpm run build` in `depend-vscode/`. |
| `just package-vscode` | `build-vscode`, then `vsce package` → `depend-vscode/depend-vscode-0.0.1.vsix`. |
| `just install-extension` | `package-vscode`, then installs the `.vsix` into VS Code. Nx `depend:install-extension` runs this. |

The pipeline is `install-extension → package-vscode → build-vscode → dist → build-frontend + build-release`. `build`, `dev-frontend` and `dev-api` are standalone.

**The scripts.** Both scripts check that their inputs exist before they touch anything, and fail with the recipe to run. They assemble their output in a temporary sibling directory and only then replace the previous output, so a failure while assembling leaves the previous output intact and touches nothing else. The final replacement isn't atomic: it removes the old directory, then moves the new one into place (`rm -rf`, then `mv`, at the end of each script). A run interrupted at that moment, or two runs at once, can leave the output missing or incomplete. Both outputs are built entirely from the release build and `staging/`, so rerunning the recipe recreates them. Making the replacement safer is an idea, not planned work ([`future-ideas.md`, *Smaller ideas*](future-ideas.md#smaller-ideas)).

**The distribution layout is the server's lookup.** `target/dist/<platform>/` mirrors `config-server`'s release frontend lookup (`<executable dir>/frontend/`). Change `assemble-dist.sh` and `config_server/resolve_frontend_dir.rs` together. `target/dist/` is inside Cargo's ignored `target/`.

**Native builds only; only `linux-x64` is supported.**

- The Justfile's `platform := "linux-x64"` names the output directories. It doesn't cross-compile: `build-release` builds for the host.
- Both scripts accept only platforms on an explicit allow-list, currently `linux-x64`, and reject anything else with exit `2` before building any path from it.
- `assemble-dist.sh` also refuses to run on a host that isn't Linux x86_64.
- Adding a platform needs both allow-lists, a real build for that target, and the extension's binary lookup (`bin/<process.platform>-<process.arch>/depend`, `depend.exe` on Windows, in `depend-vscode/src/config/resolveSettings.ts`).

**At runtime only the executable and its `frontend/` directory are needed.** `config-server` serves pre-built static files. Node, pnpm and Vite are build and development tools only; the extension runs in VS Code's own extension host.

**Development workflows:**

- Frontend changes: `just dev-frontend` and `just dev-api` side by side, from `depend/`. No production build is needed. Extra arguments pass through to the server, for example `just dev-api example`.
- The production bundle against the server: `just build-frontend`, then `cargo run -- config-server`. A debug build finds the bundle in `staging/`, so `dist` isn't needed.
- The real release layout: `just dist`, then `target/dist/linux-x64/depend config-server`.

**The extension ships what it was packaged with.** After Rust changes that affect LSP behaviour, or after frontend changes, rebuild with `just build-vscode`, or the extension keeps running the old build. `depend-vscode/bin/` is generated distribution output and isn't kept in Git (it's gitignored): `just build-vscode` recreates `bin/<platform>/`, the executable and `frontend/`, from the release build and the frontend build. A fresh checkout has no `bin/`, so run `just build-vscode` before launching the extension with F5 or packaging it.
