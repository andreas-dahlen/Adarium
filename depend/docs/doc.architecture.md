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

`project/` collects the violations, the out-of-scope imports (as scope warnings) and the specifier warnings into one `ProjectAnalysis`: the findings, which the CLI and the LSP present. The findings travel beside the stages' own problems and failures, never mixed with them (see [*How a project's results are composed*](#how-a-projects-results-are-composed)).

```
dependencies ──DependencyGraph──▶ namespaces ──NamespaceEdge────────────▶ violations ──Violation──────────┐
     │                               ▲ config.folders/files                    ▲ config.rules                ├─▶ project::ProjectAnalysis ─▶ cli / lsp
     ├──graph edges (resolved, classified)──▶ specifiers ──SpecifierWarning──────────────────────────────────┤
     │                                          ▲ config.specifier_policy                                    │
     └──DependencyGraph.out_of_scope (OutOfScopeImport, not edges) ──────────────────────────────────────────┘
```

There are two entry points through this pipeline, and they differ only in where the graph comes from:

- **A whole project** (`project::analyze_project_snapshot`) loads the configuration, walks the directory, reads every file from disk and builds a `DependencyGraph`. The CLI uses it through `analyze_project` and `analyze_projects`, which keep a `ProjectReport` of each project. The LSP's startup analysis goes through `analyze_loaded_projects`, which takes each project's configuration already loaded instead of reading `depend.json`. Both run the same stages over the whole graph (`analyze_graph`) and differ only in who loads the configuration. The config server uses `analyze_project_snapshot` directly, because to draw a tree it also needs what the CLI throws away: the graph, the file memberships, the configuration the analysis used, and the allowed pairs its rules define. They come back together as a `ProjectSnapshot`. Everything in it that comes from `depend.json` is taken from the one load in its `config`, so it all describes one version of the file. `/api/analysis` promises this, and the handler never reads the configuration itself.
- **A single document** (`project::analyze_document`) is what the LSP runs when a file is opened or saved. It parses the text the editor sent, resolves its imports against the files on disk, and builds a `FileGraph`, which holds that one file's edges and out-of-scope imports. The namespace, rule and specifier stages then run on it exactly as on a whole graph, with the configuration the LSP loaded at initialisation (`lsp/initialize.rs`). That load is the project's only one: `LoadedProject` keeps it, checked and with its warnings, as an `Arc<ProjectConfig>`, and the startup analysis (`lsp/initialized.rs`) passes the same snapshot to `analyze_loaded_projects`, so startup and document diagnostics always come from one configuration ([`doc.design.md`, *Commands › lsp*](doc.design.md#lsp)). `initialize` stores the projects before it responds, so the snapshot exists before any document arrives.

### How a project's results are composed

A whole-project analysis has two prerequisites that don't depend on each other: the configuration and the source tree. `project/` produces both, keeps each one's result or failure, and runs the later stages only when both succeeded (`dp-c2mg5-a`). One stage's failure therefore never discards the other's result, and when both fail, both failures are kept. The principles are in [*How analysis problems are kept*](#how-analysis-problems-are-kept).

- **The order.** `analyze_project_snapshot` loads and checks the configuration first (`load_project_config`), as the language server does at `initialize`, then walks the tree whatever the configuration's result. The walk always runs, so the order costs nothing and decides only the order in which failures are reported: the configuration's, then the source tree's, then the later stages'.
- **One rule for running the later stages.** `analyze_both` runs `analyze_graph` only when the graph and the configuration are both there; otherwise the findings are absent, never an empty analysis standing in for one. The CLI's and the LSP's paths both go through it. With a checked configuration the later stages can fail only if a declaration's patterns are too large to compile together, and that failure is kept apart from the other two.
- **Two results, for two kinds of caller.**
  - `ProjectSnapshot` is everything one analysis produced and was computed from: the configuration as loaded (`Result<ProjectConfig, ConfigFailure>`), the allowed pairs (absent exactly when the configuration failed, since they depend on it alone), the graph (`io::Result<DependencyGraph>`, carrying the source tree's problems), and the later stages' `GraphAnalysis`: the findings and the file memberships. It is for callers that present the project itself, the API's tree.
  - `ProjectReport` is what is reported about a project: the configuration's warnings or failure, the source tree's problems or failure, and the findings, without the graph. It is for callers that report on projects, the CLI and the language server. `ProjectReport::from(snapshot)` drops the graph, so the CLI never holds every project's graph at once. `failures()` lists every failure in the order above.
- **One meaning of an outcome.** Whether a result is complete, partial or failed is decided here, never by a front end (`Outcome`, `dp-c2mg5-c`). The findings need every part, so `ProjectSnapshot::findings_outcome` is failed when the configuration, the source tree or the later stages failed, partial when the source tree has problems, and complete otherwise (`Outcome::of_findings`). Configuration warnings never decide it, because the configuration is used as written, and neither do findings. A report on the same parts must apply the same rule, which is why the rule is one function: `dp-c2mg5-d` gives `ProjectReport` its outcome through it. The function is named for what it judges. A result built from fewer parts, such as a tree, which needs only the graph, has an outcome of its own, so it gets a function of its own rather than a new meaning for this one. Discovery has its own outcome too: it is complete or partial (`ProjectDiscovery::is_complete`), and never failed, because a discovery that can't list its starting directory is an error.
- **Findings, source-tree problems and configuration problems stay apart.** Only findings are merged across projects (`ProjectAnalysis::append`). Problems stay in their project's report, so they never lose their project.
- **Attribution is by position.** A report doesn't name its project. `analyze_projects` and `analyze_loaded_projects` return reports in input order (rayon's `collect` into a `Vec` keeps each item at its input index), and `lint` and the language server pair each report with its project by zipping. Nothing in those functions may filter, sort or deduplicate reports. Within a project, findings and source-tree problems have paths relative to its root; the configuration's warnings and failures belong to the whole project.
- **What belongs to a directory.** `lint` analyses each project whole, then keeps what belongs to its directory: `ProjectReport::retain_within`.
  - Findings are kept for files at or below the directory.
  - A source-tree problem is kept when it is at or below the directory, or at one of its ancestors, because a directory above it that couldn't be listed or inspected can hide its files. The root's interrupted listing has the empty path, the root itself. Problems beside the directory are dropped.
  - The configuration's warnings and every failure belong to the whole project and are never filtered.
  - One gap is known: an import from the directory into a sibling directory that can be neither listed nor searched looks unresolved, so it is a violation inside the directory, while the record that explains it is beside it and dropped. Telling such an import apart is resolution's work (`dp-c2mg5-i`).
- **Canonical paths are a precondition.** `retain_within` compares paths by whole components, which is exact only because both sides are canonical. Nothing in `project/` or `dependencies/` canonicalises: callers pass canonical roots. `args/` resolves every command's directory to its real path, `find_project_root` canonicalises through `recurse_upwards`, and discovery never enters a symlink, so the roots it returns, and the walk's paths below them, have no symlinked component and no `.` or `..`. Resolution strips the same root from the real paths it returns. A root reached through a symlink would make in-project imports look outside the root, and `retain_within` would drop everything.

### Why the stages are kept apart

Four properties of this pipeline are what make it predictable, and an ordinary change can break each of them without a compiler error.

**The graph doesn't know about configuration.** `dependencies/` takes only a root, exclusions and paths or source text. It never sees `depend.json`, and the graph is never filtered by namespace. That's why one graph can be checked against any configuration, and why `init` can generate a configuration from a graph without anything to start from. If configuration leaked into graph building, a change to `depend.json` could change which imports exist, not just which are allowed.

**Stages talk only through their output structs.** When a later stage needs more information, the earlier stage gains a field in its output struct; the later stage doesn't reach into its internals. That keeps each stage testable on its own and keeps the dependencies between components pointing one way, down the pipeline.

**The CLI and the LSP share one path through `project/`.** Discovery, analysis and violation kinds must behave the same in both. A change on one side needs a matching change on the other, or an explicit reason why not. There are two stated exceptions. Directory memberships are presented only by the API (see [Directory memberships](#directory-memberships)). And `lint` works from a starting directory, which the LSP has none of: the editor supplies the LSP's root, and the LSP lints everything below it. `lint` chooses its projects by also searching upward, and restricts what it reports to its directory (`ProjectAnalysis::retain_within`), but each project's analysis goes through the same discovery and the same `analyze_projects` path as before (see [How projects are discovered](#how-projects-are-discovered)).

**The order is deterministic.** `ProjectSources.files` is a `BTreeMap`, so the graph's `edges` and `out_of_scope` come out ordered by source path, then by position in the file. Every later stage keeps that order, and the CLI's output order ([`doc.design.md`, *Diagnostics Output*](doc.design.md#diagnostics-output)) depends on it, so nothing between the graph and the CLI's output may iterate a hash map. `/api/analysis` doesn't use this order: it re-sorts edges into the tree order its contract defines (`link_to_edges::sorted_edges`) and lists violations and warnings in that edge order.

### How analysis problems are kept

**Partly built (`dp-c2mg5`).** The source tree, discovery and the configuration keep their problems as records ([*The source tree's problems*](#the-source-trees-problems), [*How projects are discovered*](#how-projects-are-discovered), [*The configuration's problems*](#the-configurations-problems)), and `project/` composes the stages' results so that independent results survive ([*How a project's results are composed*](#how-a-projects-results-are-composed)). The API presents every record and failure as typed data, with the outcome `project/` decides ([`doc.config-server-api.md`, *Outcomes*](doc.config-server-api.md#outcomes)). Still **Planned:** the CLI and the language server present them only as a message or a log line (`dp-c2mg5-d`), and resolution's problems, such as a resolver error, are only logged. These principles are agreed for how the pipeline keeps problems. The roadmap feature builds them in steps; the plan, and what each step still has to settle, are in the working document [*Project outcomes*, *Implementation plan*](project-outcomes-investigation.md#implementation-plan).

- **Problems aren't findings.**
  - Violations, scope warnings and specifier warnings are what an analysis *found*.
  - A problem says the analysis couldn't do part of its work, or that its input deserves attention.
  - So an analysis can succeed and report violations, or report none and still be incomplete. The two are kept apart and reported apart.
- **Three levels, read in context.**
  - *Success:* nothing went wrong.
  - *Warning:* something went wrong, but useful work continued. A partial result is a kind of warning.
  - *Error:* the operation, or the relevant part of it, couldn't continue as intended.

  What each level means is decided per stage and per surface, and not every stage uses all three.
- **Each stage keeps the problems it meets.** It returns them with its result as data: an explicit category, and the details that explain it, such as an `io::ErrorKind`, a position in `depend.json` or an invalid pattern with its declaration. A log line alone isn't enough.
- **Each stage keeps its own shapes.** There is no universal error type.
- **Intentional omissions aren't problems:** symlinks the walk skips, excluded names, nested project roots, files that aren't source files, and entries that are neither files nor directories.
- **`project/` composes, and independent results survive.**
  - Building the graph and loading the configuration don't depend on each other, so one's failure doesn't discard the other's result. When both fail, both failures are kept.
  - The stages that need both run only when both succeeded.
  - Each problem stays owned by the stage that found it.
- **Unavailable isn't empty.** A result that couldn't be produced is reported as unavailable, never as an empty list. An empty list means the information is available, and there is nothing in it.
- **Stages produce records; consumers present them.** A stage returns structured problem records and doesn't decide how anyone shows them. The CLI, the language server and the API each decide that for their own medium, with the same meaning.

## Who owns what

Each component has one responsibility, and the "must not" column matters as much as the "owns" column: it's what keeps the stages independent and the front ends thin. When a change seems to belong in two places, that's a sign to stop and decide on the owner, not to put half in each. Logic that turns up duplicated across components is a bug to report, not a pattern to extend with a third copy.

| Component | Owns | Must not |
|---|---|---|
| `dependencies/` | Finding source files, parsing imports (oxc), resolving them to project files, and building `DependencyGraph` (paths relative to the project root). Classifying each resolved import's `SpecifierForm` (`classify_specifier`), and collecting imports that leave the project in `out_of_scope`, never as edges. It has a whole-project entry point and a single-file one that works on in-memory text. | Know about `depend.json`, namespaces, rules or the specifier policy. |
| `args/` | Parsing the command line with `clap` (`parse_args`): the command (`Command`), its directory, its flags and the default exclusions, and reporting argument errors. A new command is a variant of the private `CliCommand` plus a `Command` variant; `main.rs` matches on `Command` exhaustively. | Read `depend.json` or analyse anything, or let `clap`'s types leave `args/`. |
| `config/` | Reading, parsing (strictly) and writing `depend.json` (`load_depend_config`, `write_depend_config`). | Parse the command line, check patterns or names, or analyse anything. Entry points never call `load_depend_config` themselves: they go through `project::load_project_config`. |
| `namespaces/` | Mapping paths to namespace memberships (globs), and turning graph edges into namespace edges. Compiling patterns, with the glob options chosen in one place (`compile_glob`), and checking the declarations (`check_declarations`): invalid patterns, and the warnings about declarations and patterns. Generating a starting configuration from a graph for `init` (`generate_file_declarations`: one file declaration per connected file, and one rule per importing file). | Read or write files, or evaluate rules. |
| `violations/` | What the rules allow: expanding them into allowed pairs (`allowed_pairs`), the one definition of what they permit. Checking the names rules use (`check_rules`). Evaluating namespace edges against those pairs (`find_violations`), and describing violations. | Know about the filesystem, the graph or the output format. |
| `specifiers/` | Evaluating the project's `specifierPolicy` against already-resolved, already-classified imports, producing `SpecifierWarning`s. | Resolve or classify imports, or know about namespaces and rules. |
| `project/` | Putting the stages together for one project: the whole project, a single document, or initialising a new `depend.json` (`init_project`). Loading a project's configuration for every entry point (`load_project_config`), which composes `config/`'s loading with the checks of `namespaces/` and `violations/`. Deciding the outcome of a result, the one meaning every front end presents (`Outcome`, `ProjectSnapshot::findings_outcome`, `ProjectDiscovery::is_complete`). Composing the configuration's and the source tree's independent results, and running the later stages only when both succeeded: `analyze_project_snapshot` keeps everything (`ProjectSnapshot`), `analyze_project` keeps what is reported (`ProjectReport`: findings, problems and failures), and a single document's analysis returns its findings (`ProjectAnalysis`). `analyze_projects` analyses several projects in parallel, with results in input order: it is the CLI's multi-project path. The LSP's startup analysis uses `analyze_loaded_projects`, which takes each project's configuration already loaded. Both run the same stages through `analyze_graph`; `ProjectAnalysis::append` merges results. Project discovery (`discover_projects`, `owns_path`, `owning_project`, `excludes_path`), and finding the project that owns a directory (`find_project_root`). `ProjectAnalysis::retain_within` keeps only the findings of files at or below a directory. `resolve_folder_memberships` passes presentation-only directory matching through from `namespaces/`. | Hold stage logic itself. |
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
- Both report what they can't read below their root with `log::warn!` and carry on; failing to read the root itself is an error. The source walk records each failure, and `create_dependency_graph` logs it from the record (see [*The source tree's problems*](#the-source-trees-problems)). `recurse` has no logging policy: `recurse_downwards` returns the failures as data (`Discovery::unreadable`), and `discover_projects` keeps them as records and logs each once, saying a project inside would not be found (see *What discovery couldn't read*, below). One difference in order remains: `recurse` inspects an entry before it can tell that it is a directory with an excluded name, so a failure to inspect such an entry is reported, where the source walk, which checks the name first, says nothing. During `lint`, a directory neither can read is reported by both, each with its own consequence.

**What discovery couldn't read (`dp-c2mg5-h`).** `discover_projects` returns its records with the projects, in `ProjectDiscovery.problems`, following [*How analysis problems are kept*](#how-analysis-problems-are-kept). They are logged as warnings, and `GET /api/projects` returns them, which makes its list `partial` ([`doc.config-server-api.md`, *`GET /api/projects`*](doc.config-server-api.md#get-apiprojects-which-projects-exist)). The CLI and the language server don't present them yet (`dp-c2mg5-d`).

- **A record is a path and its `io::Error`.** The path is relative to the starting directory, as `recurse` gives it. It has no named kind, unlike the source tree's records, because `recurse` doesn't say whether a directory couldn't be listed, an entry couldn't be inspected or a listing stopped partway, and a record names only what is known. An entry that disappeared during the walk stays a record, recognisable by its `NotFound`.
- **Sorted by path,** so the order never depends on the parallel walk's.
- **Not attributed to a project in the record.** A path discovery couldn't read may lie inside a discovered project, whose boundaries it may then make wrong, or outside every project, when it concerns only the run. The record's path is enough to tell which, so attribution is left to the consumers that need it, through `owning_project`: the one discovered project that owns the path (`owns_path`), or none. The API attributes each record this way.
- **The starting directory is the only error.** It is a `DiscoveryRootUnreadable`, which names the directory and keeps the original `io::Error` as its source, so a caller can recover its kind. `lint` and the language server show its message. The API answers `500` with only the cause (`api_returns::discovery_failed`), because its responses never contain an absolute path, and logs the full message.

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

- `api_returns.rs`: `ApiError`, the `ApiFailure` result type, and the error responses (`bad_request`, `not_found`, `internal_error`, and `discovery_failed`, which keeps the path of a failed discovery out of the response). It's named after its contents, a deliberate exception to naming files after their main function.
- `api_problems.rs`: the typed records more than one response shares, and their mapping from the domain's records: the `cause` of a filesystem error, configuration warnings and configuration failures. Named after its contents, like `api_returns.rs`.
- `project_query.rs`: the `?project=<id>` parameter, and finding the project it names.
- `project_id.rs`: `path_to_id`, `relative_id`, `join_id`, `project_name` and `find_project`.

**Ids are compared, never joined.** A client names a project by the id `GET /api/projects` returned. The backend only compares that id with the ids of the projects it discovered; it never joins an id onto a filesystem path. A client therefore can't make the server read outside the projects it found.

**Every project and node id is built by `path_to_id`**, directly or through `relative_id` and `join_id`. It encodes each path component so that distinct paths never share an id (the encoding is specified in [`doc.config-server-api.md`, *Paths in ids*](doc.config-server-api.md#paths-in-ids)). An id built any other way could collide with another. `init` has its own, deliberately stricter path handling (`normalize_path` in `namespaces/generate_file_declarations.rs`), because it writes glob patterns rather than ids. Keep the two separate.

**Outcomes are decided in `project/`, and only mapped here** ([`doc.config-server-api.md`, *Outcomes*](doc.config-server-api.md#outcomes)). A handler takes the outcome from `ProjectSnapshot::findings_outcome` or `ProjectDiscovery::is_complete` and chooses the response's variant from it. `/api/analysis` maps each stage's part from the snapshot whatever the outcome (`get_analysis/stage_parts.rs`), and builds the tree and the findings only when the outcome isn't failed, which guarantees every part succeeded; anything missing then is a `500`. The `ok` and `partial` variants are separate Rust types, so the TypeScript says exactly which fields can be `null` in which. Typing a record means mapping each domain variant to an API variant with an exhaustive `match`, so a new variant in a domain type fails to compile until the API names it.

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

Every `ResolvedTarget.path` is a node in `graph.nodes`. Two choices keep it true. A source file that can't be read stays a node with no imports (`ParsedFile::default()`), and `build_graph` adds any resolved target the walk missed as a node. Neither node is marked by its empty imports, which look like a file that has none: each has a record in `graph.problems` (see [*The source tree's problems*](#the-source-trees-problems)). The whole-project and single-document paths agree only because of this invariant, so don't break it.

### The source tree's problems

What the source-tree stage (`dependencies/`) couldn't process is returned with the graph as `DependencyGraph.problems` (`dp-c2mg5-f`): one list of `SourceTreeProblem` records, each a path relative to the root and one named problem (`describe_source_tree_problem.rs`). It is the first stage to keep its problems as [*How analysis problems are kept*](#how-analysis-problems-are-kept) describes. They are logged as warnings, and `GET /api/analysis` returns them, which makes the analysis `partial` ([`doc.config-server-api.md`, *The stages' parts*](doc.config-server-api.md#the-stages-parts)). The CLI and the language server don't present them yet (`dp-c2mg5-d`).

- **The root is the stage's only error.** A root that can't be listed gives no source tree, so `create_dependency_graph` fails with the root's `io::Error`, kept typed so its kind survives. Its message names no path. Everything below it becomes a record, and the walk goes on: a directory that can't be listed, a listing that stops partway (recorded against the directory; the root's is the empty path), an entry whose type can't be determined, a source file that can't be read, one that no longer exists when it is read, one that isn't valid UTF-8, and a resolved target the walk missed.
- **A record names what happened, not what the path is assumed to be.** An entry whose type couldn't be determined isn't called a file or a directory, and a file that disappeared isn't reported as unreadable. Failures that come from I/O keep their `io::Error`, with its `ErrorKind` and message.
- **Nothing is inferred.** A missed file is recorded only where `build_graph` has evidence of it: an import resolved to it. The contents of a directory that couldn't be listed are unknown, and nothing is recorded for them.
- **Intentional omissions aren't records:** symlinks the walk skips, excluded names and nested project roots (checked before an entry is inspected, so an excluded entry is never inspected), files that aren't source files, and entries that are neither files nor directories.
- **UTF-8 is the supported encoding.** A source file that isn't valid UTF-8 isn't decoded lossily; it is a file whose contents couldn't be read.
- **Sorted, and logged once.** The steps hand their records on in `ProjectPaths` and `ProjectSources`; `build_graph` adds the missed targets and sorts the list by path, with a stable sort, so the order never depends on the filesystem's. `create_dependency_graph` writes one `log::warn!` per record, worded from the record by `describe_source_tree_problem`, and nowhere else logs them.
- **`FileGraph` has none.** The single-document path never walks or reads from disk.

### The configuration's problems

Every entry point loads a project's `depend.json` through `project::load_project_config` (`dp-c2mg5-b`): `lint` and `/api/analysis` through `analyze_project_snapshot`, the language server in `initialize`, and `/api/config` directly. It applies the checks specified in [`doc.design.md`, *Configuration Validity*](doc.design.md#configuration-validity), and they are the only reason the entry points agree on whether a configuration is valid. A new caller of `config::load_depend_config` would silently skip them, which is why it is a critical reminder in `CLAUDE.md`. The shared principles are in [*How analysis problems are kept*](#how-analysis-problems-are-kept).

- **Three steps, three owners.** `config::load_depend_config` reads and parses the file. `namespaces::check_declarations` compiles every pattern and returns either every invalid one or the warnings about declarations and patterns. `violations::check_rules` warns about the names rules use. `load_project_config` only composes them: it returns a `ProjectConfig` (the configuration and its warnings) or a `ConfigFailure`.
- **The failure is a concrete type,** not a `Box<dyn Error>`, so the API can branch on its reason without downcasting. `ConfigFailure` is either `Load(LoadError)` (the file couldn't be read, isn't UTF-8, starts with a byte-order mark, or is invalid, keeping `serde_json::Error` with its category, line and column) or `InvalidPatterns`, every invalid pattern with its collection, declaration index, namespace, pattern and `globset::Error`. It stays typed in `ProjectSnapshot.config` and `ProjectReport.config`, and implements `Error`, so a caller can still box it. Its message never contains a path; callers name the project. The API doesn't send the message: it maps the failure to a typed record, with serde_json's explanation and globset's as its only text ([`doc.config-server-api.md`, *Configuration failures*](doc.config-server-api.md#configuration-failures)).
- **Warnings are records of their owners,** `DeclarationWarning` and `RuleWarning`, wrapped in `ConfigWarning`, in declaration order, then rule order. `load_project_config` logs each once, at warning level, naming the root, and the API returns them as typed records. A configuration that fails has no warnings, because none of it is used.
- **Checked once per load.** The language server loads each project once, at startup, so its document analyses never check again; the CLI checks once per run and the API once per request. The patterns are then compiled a second time wherever they are matched. Analysis still returns an error for an invalid pattern, which can only reach it from a configuration that didn't come through `load_project_config`, such as a test's.
- **One set of glob options.** `check_declarations` and matching compile through the same `compile_glob`, so a pattern the check accepts always compiles for matching.
- **Strict parsing without losing positions.** `serde_json` reads a struct from an array, by position, whatever the struct's attributes. Every declaration, every rule and the file itself are therefore read through a wrapper that accepts only a JSON object (`deserialize_map`), which keeps `serde_json`'s positions and its duplicate-key and unknown-key checks; parsing to a `serde_json::Value` first would lose both. The wrapper lives in a private `DependConfigFields` that `DependConfig`'s `Deserialize` goes through, because `ts-rs` doesn't understand `deserialize_with` and would warn about it on the generated type. The two structs must name the same keys, which a round-trip test checks.
- **Never-matching patterns are judged from their text.** `globset` doesn't expose its parsed form, so a pattern with `{`, `[` or `\` is never judged, and the recognised forms are read from the text of the others.

### The specifier policy

`specifierPolicy` is skipped when serialised if it's `any` (`SpecifierPolicy::is_any`, in `config/load_depend_config.rs`), so `init` output doesn't contain it.

## Directory memberships

A directory can have a folder namespace, but only as presentation data for the folder nodes of `/api/analysis`. The behaviour is specified in [`doc.design.md`, *Directory Memberships*](doc.design.md#directory-memberships). The code keeps it from leaking into the analysis:

- Directory memberships never reach namespace edges, rule evaluation, violations, `NamespaceMembership` or `ResolvedNamespaces`. A folder's namespace must never be read as its files' namespace.
- `namespaces::resolve_folder_memberships` uses the same compiled globs and the same last-match-wins helper as the folder part of file memberships (`namespaces/resolve_memberships.rs`), so there's one matching policy. Don't add a second one for directories (trailing separators, other `GlobBuilder` options).
- The candidates are the API tree's folder nodes (`api/get_analysis/build_tree.rs`). The handler (`get_analysis.rs`) leaves out the root before matching, and project nodes get none.
- The declarations are the `folders` of `ProjectSnapshot.config`, the one load the analysis used. The handler never re-reads `depend.json`, which might have changed since.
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
