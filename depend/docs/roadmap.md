# depend: roadmap

This is depend's backlog of planned implementation work: what will be built, in what order, how ready each piece is, and what depends on what. You can work through it in order, or take a single ticket and find enough here to investigate it and write a plan.

It covers everything except the frontend's own implementation: Rust, the CLI, the language server and the VS Code extension, the config server's backend and HTTP API, shared architecture and cross-cutting work. Frontend implementation work is in the frontend's [working roadmap](../depend-frontend/docs/architecture-editor-roadmap.md) (see [*This roadmap and the frontend's*](#this-roadmap-and-the-frontends)).

## What this roadmap owns

It owns which work is planned, its order, each ticket's status and its dependencies. It doesn't hold the definitions the work rests on. Those stay in their homes, and tickets link to them:

| What | Where it lives |
|---|---|
| Behaviour: `depend.json`, analysis, commands, including agreed behaviour that isn't built yet, marked **Planned** | [`design.md`](design.md) |
| The HTTP contract of `config-server` | [`config-server-api.md`](config-server-api.md) |
| How the code is organised and why | [`architecture.md`](architecture.md) |
| The design for editing `depend.json` through the API, and its open decisions D5–D11 | [`config-server-mutation-design.md`](config-server-mutation-design.md) |
| Ideas nobody has chosen to build | [`future-ideas.md`](future-ideas.md) |

An idea becomes work here only when it is chosen for implementation and added as a ticket. When a ticket is done, its outcome is recorded in those documents and the ticket shrinks to one line saying where.

## How to use it

**Ready means "investigate and plan", never "implement".** Working on a ticket means:

1. read its references;
2. investigate the code;
3. write a plan, or for a decision ticket a decision proposal;
4. implement only after the plan has been reviewed and approved.

**Order.** Features and steps are in the recommended order of work, generally smaller and simpler first, within their dependencies. Steps of different features can be interleaved, and tickets move when other work should come first.

**Ids** such as `4.c` are permanent: a ticket that moves keeps its id, and an id is never reused.

**Statuses:**

| Status | Meaning |
|---|---|
| **Ready** | Enough information exists to begin a meaningful investigation or discussion and produce a concrete proposal: an implementation plan or, for a ticket whose purpose is a decision, a decision proposal. Open questions that the ticket's own planning can propose answers to don't stop it being Ready. |
| **Needs decisions** | Missing information, or an unresolved prerequisite decision, prevents that. The ticket says what is missing. |
| **Blocked** | Something genuinely prevents progress: an external dependency, or a prerequisite that has to exist before anything useful can be done. The ticket names it. |
| **Done** | Completed, with its outcome recorded in its authoritative homes. |

Two rules apply to statuses:

- A dependency on another ticket is listed under *Depends on*. It changes the status only when it really stops the work.
- A feature's status is Done when all its steps are Done, and otherwise the status of its first unfinished step.

Each feature has a table of its steps. That table is the only place a step's status and dependencies are written. Below it, each step has a short entry with:

- **Outcome:** the purpose and the desired result;
- **References:** links to the sections the work rests on;
- **Open decisions** or **To investigate:** what its planning has to settle or find out;
- **Needed by:** frontend work that waits for it.

These conventions are the workspace's, in the `project-docs` skill ([`roadmaps.md`](../../.claude/skills/project-docs/references/roadmaps.md)).

## This roadmap and the frontend's

The two roadmaps have strict, separate scopes, and a ticket lives in only one of them:

- **This roadmap** owns backend work: Rust, the CLI, the LSP, the extension, the config server's API and contract, and work that cuts across them.
- **The frontend's [working roadmap](../depend-frontend/docs/architecture-editor-roadmap.md)** owns frontend implementation: the workspace, its layers and interactions, and the editing UI.

A feature that needs both is split along the boundary. The backend ticket is here and the frontend step is there:

- **The frontend step** says what it needs from here, with a link: *Needs root roadmap 5.a*.
- **The ticket here** names it under *Needed by*.
- **A decision** belongs to one ticket, and the other side links to it rather than restating it.

The frontend roadmap is a working document with its own format, written before these conventions. It keeps that format.

## Order of work

| Feature | Status |
|---|---|
| [1. Resolve documented known issues](#1-resolve-documented-known-issues) | Done |
| [2. Development workflow](#2-development-workflow) | Ready |
| [3. CLI argument handling and help](#3-cli-argument-handling-and-help) | Ready |
| [4. Project discovery for CLI commands](#4-project-discovery-for-cli-commands) | Ready |
| [5. Backend support for the read-only workspace](#5-backend-support-for-the-read-only-workspace) | Ready |
| [6. One meaning for configuration failures](#6-one-meaning-for-configuration-failures) | Ready |
| [7. Configuration editing API](#7-configuration-editing-api) | Ready |
| [8. Global installation and distribution](#8-global-installation-and-distribution) | Ready |

Two sections follow the features: backend capabilities that are [built when a feature needs them](#built-when-a-feature-needs-them), and the [frontend work that depends on this roadmap](#frontend-work-that-depends-on-this-roadmap).

## 1. Resolve documented known issues

The documentation already records these problems. Each can be fixed on its own: the steps are independent, and can be done in any order or between the steps of other features.

| Id | Step | Status | Depends on |
|---|---|---|---|
| 1.a | The extension sends `.jsx` and `.tsx` documents | Done | none |
| 1.c | The language server keeps one configuration snapshot per project | Done | none |
| 1.d | Decide and specify how self-imports are treated | Done | none |

### 1.a The extension sends `.jsx` and `.tsx` documents
Done: see [`architecture.md`, *The extension*](architecture.md#the-extension).

### 1.c The language server keeps one configuration snapshot per project
Done: see [`design.md`, *lsp*](design.md#lsp) and [`architecture.md`, *How the analysis pipeline works*](architecture.md#how-the-analysis-pipeline-works).

### 1.d Decide and specify how self-imports are treated
Done: self-imports stay dropped. See [`design.md`, *Analysed Imports*](design.md#analysed-imports) and the contract's [edge invariants](config-server-api.md#invariants).

## 2. Development workflow

Two Justfile recipes, for running the CLI and the Rust checks. Neither changes a command or a contract. The first also makes the subdirectory behaviour of [feature 4](#4-project-discovery-for-cli-commands) easy to try.

| Id | Step | Status | Depends on |
|---|---|---|---|
| 2.a | A recipe that runs the dev build from the current directory | Ready | none |
| 2.b | A recipe that runs the Rust checks | Ready | none |

### 2.a A recipe that runs the dev build from the current directory
- **Outcome:** `just run <args>` runs depend's dev build in the directory `just` was invoked from, not in `depend/`. So the default directory, and a relative one, mean what they will mean for an installed `depend`.
- **References:** [`architecture.md`, *Build and packaging*](architecture.md#build-and-packaging): the recipes and their rules.
- **To investigate:**
  - Just's `[no-cd]` attribute together with `cargo run --manifest-path`;
  - that Cargo doesn't load `depend/.cargo/config.toml` when run from another directory, which matters only for `cargo test`;
  - how to reach the recipe from outside `depend/`.

### 2.b A recipe that runs the Rust checks
- **Outcome:** `just check` runs `cargo fmt --check`, `cargo clippy` and `cargo test`, and `CLAUDE.md` names it under *Verifying a change*.
- **References:**
  - [`CLAUDE.md`, *Verifying a change*](../CLAUDE.md#verifying-a-change), which notes that no such recipe exists;
  - [`architecture.md`, *Build and packaging*](architecture.md#build-and-packaging): the Justfile only orchestrates.
- **To investigate:** whether the frontend's and the extension's checks belong in it, or stay with their own packages.

## 3. CLI argument handling and help

The CLI is hard to discover:

- it has no help and no version output;
- the directory a command works on is given with a `--root` flag, which means something different for each command;
- some arguments are silently ignored.

This feature renames `analyze-rules` to `lint` and specifies a command interface in which the directory is a positional argument. It then builds that interface with predictable parsing, and adds help and version output.

These steps change how arguments are given, not what a command does with its directory. That stays today's behaviour, which [feature 4](#4-project-discovery-for-cli-commands) changes for some commands. Where feature 4 changes a command's behaviour, its step updates that command's help.

| Id | Step | Status | Depends on |
|---|---|---|---|
| 3.d | Rename `analyze-rules` to `lint` | Done | none |
| 3.a | Specify the command interface | Done | 3.d |
| 3.c | Predictable argument parsing | Done | 3.a |
| 3.b | Help and version output | Ready | 3.c |

### 3.d Rename `analyze-rules` to `lint`
Done: see [`design.md`, *Commands*](design.md#commands) and [*lint*](design.md#lint).

### 3.a Specify the command interface
Done: see [`design.md`, *Commands*](design.md#commands).

### 3.c Predictable argument parsing
Done: see [`design.md`, *Commands*](design.md#commands) and [`architecture.md`, *How the command line is parsed*](architecture.md#how-the-command-line-is-parsed). Whether `lint` will accept a file is open: see [`future-ideas.md`](future-ideas.md#3-smaller-ideas).

### 3.b Help and version output
- **Outcome:** `depend` explains itself on the command line.
  - **Help** for the top level (`depend --help`) and for each command (`depend <command> --help`). `clap` generates it from the parser's definitions, so it can't drift from the arguments. The top-level help says what each command is for, and that `depend` without a command runs `lint` on the current directory.
  - **Version output** (`depend --version`).
  - **Both go to stdout and exit `0`.** Argument errors keep going to stderr with exit `2`.

  Help and version describe `depend`; they don't change what any command does. `design.md`'s **Planned** note becomes current behaviour, and tests cover help, version and how they combine with other arguments.
- **Already decided** (by [3.c](#3c-predictable-argument-parsing) and earlier):
  - **The parser:** `clap` with derive, its types private to `args/`. `parse_args` already prints whatever `clap` returns and passes on its exit code, so help and version need no new way of reporting ([`architecture.md`, *How the command line is parsed*](architecture.md#how-the-command-line-is-parsed)).
  - **The command line itself** is settled in [`design.md`, *Commands*](design.md#commands): the commands, the directory argument, which flags each command accepts and where they go. This step describes it; it doesn't change it.
  - **What 3.c switched off:** `disable_help_flag`, `disable_help_subcommand` and no `version`. Until this step, `-h`, `--help`, `-V`, `--version` and `depend help` are argument errors.
- **References:**
  - the **Planned** note in [`design.md`, *Commands*](design.md#commands);
  - [`architecture.md`, *How the command line is parsed*](architecture.md#how-the-command-line-is-parsed), whose note that help is off changes with this step;
  - `src/args/parse_args.rs`: the settings above, and the doc comments on its private `clap` types. With help on, `clap` turns those doc comments into help text, and today they are written for maintainers, for example "Repeating it changes nothing, so it isn't an error.";
  - the tests that check help and version are errors, which this step changes: `help_and_version_are_not_available_yet` in `src/args/parse_args.rs`, and the `--help` and `init -h` cases of `argument_errors_exit_2_with_an_error_message` in `tests/cli_args.rs`.
- **Open questions,** for the investigation and plan. Each one changes the CLI contract ([`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules), *Contracts are explicit*):
  - **Short forms.** `-h` and `-V` beside `--help` and `--version`, which are `clap`'s defaults and what an earlier proposal leaned towards, or the long forms only. Whether `-v` means anything: today it is an error, and `--verbose` has no short form.
  - **`depend help [<command>]`.** Switch on `clap`'s help subcommand, or keep `help` an unknown command.
  - **Short and long help.** Whether `-h` and `--help` show the same text, or `--help` gives more detail (`clap` distinguishes `about` from `long_about`).
  - **The version.** What `--version` prints and where the number comes from. `Cargo.toml` says `0.1.0`, the extension `0.0.1` and the frontend `0.0.0`. How it relates to installation ([feature 8](#8-global-installation-and-distribution)).
  - **Version on a command.** Whether `depend lint --version` works too (`clap`'s `propagate_version`), or only `depend --version`.
  - **Combinations.** How help and version combine with other arguments, for example:
    - `depend --help lint` beside `depend lint --help`;
    - `depend lsp --help`, without the directory `lsp` requires;
    - help together with an argument error, such as `depend lint --bogus --help` or `depend lint no-such-directory --help`: which wins, and whether order matters. The directory is checked as it is parsed;
    - `--help` with `--version`, or with `--verbose` and `--exclude`.
  - **Where help text comes from.** Rewrite the private types' doc comments as user-facing help, or give the help text through attributes and keep the doc comments for maintainers.
  - **How `lsp` and `config-server` appear.** Both are for editors and tools rather than people. Listed and described as such, which an earlier proposal leaned towards, or hidden.
  - **What `design.md` specifies, and what the tests check.** The structure and key content of the help (the commands listed, how the tool-facing commands are described, the default command) or its exact text. Likewise, whether tests check key lines or the whole output.
- **Updates with it:**
  - `design.md`, *Commands*: the **Planned** note becomes current, and help and version leave the list of argument errors;
  - `architecture.md`, *How the command line is parsed*;
  - the tests above.

  The extension is unaffected: it only starts `lsp`.

## 4. Project discovery for CLI commands

Today every command searches *downward* for `depend.json` files from the directory it is given, by default the current directory. Run from a subdirectory of a project, `depend lint` finds nothing and exits `0`.

This feature makes `lint`, `config` and `config-server` find the project that contains the directory they run in, by searching upward. The agreed behaviour is in `design.md` as **Planned** notes, in [*Project Boundaries*](design.md#project-boundaries) and under each command in [*Commands*](design.md#commands). The steps below deliver it.

- **`lsp` is deliberately unchanged:** the editor supplies its root ([*lsp*](design.md#lsp)).
- **`init` already behaves as agreed**, apart from an optional message.

| Id | Step | Status | Depends on |
|---|---|---|---|
| 4.a | An upward search in `recurse` | Ready | none |
| 4.b | Find the project that owns a directory | Ready | 4.a |
| 4.c | `lint` from a subdirectory | Ready | 4.b |
| 4.d | `init` mentions an enclosing project | Ready | 4.a |
| 4.e | `config` and `config-server` find their root upward | Ready | 4.b |
| 4.f | Report directories that discovery can't read | Ready | none |

### 4.a An upward search in `recurse`
- **Outcome:** a new function in `~/dev/rust-libs/recurse`. It is separate from `discover`, which stays as it is. Until they become its doc comment, its requirements are:
  - it starts at the given directory and checks that directory first;
  - it then checks the parents, nearest first;
  - it returns the nearest directory that contains the requested file;
  - it returns nothing if no directory up to the filesystem root does.
- **References:**
  - `recurse`'s source, `rust-libs/recurse/src/lib.rs`, which has no other documentation;
  - [`architecture.md`, *How projects are discovered*](architecture.md#how-projects-are-discovered).
- **To investigate:**
  - Whether a symlinked file should match. `discover` ignores symlinks, so the two directions would then agree on what makes a project.
  - How errors other than "not found" are returned.

  This changes another project in the workspace, as agreed.

### 4.b Find the project that owns a directory
- **Outcome:** a function in `project/` that takes a starting directory and returns the project that owns it, meaning the nearest `depend.json` at or above it, together with that project's nested projects.
- **References:**
  - [`design.md`, *Project Boundaries*](design.md#project-boundaries);
  - [`architecture.md`, *How projects are discovered*](architecture.md#how-projects-are-discovered), which covers `project::discover_projects` and `owns_path`.
- **To investigate:**
  - Discovery downward from the owning project is still needed, because dependency resolution needs all of its nested roots.
  - A starting directory inside a directory the project excludes, such as `dist/`.

### 4.c `lint` from a subdirectory
- **Outcome:** `lint` reports findings only for the files at or below the directory it runs in, and judges each file by the project that owns it:
  - the files of the project that owns the directory, which is the nearest `depend.json` at or above it, with that project's configuration;
  - every project nested below the directory with its own configuration, as today.

  Dependency resolution stays against each owning project, and nested project boundaries are respected. When no `depend.json` exists at or above the directory, it gives a clear error instead of falling back to downward discovery.

  For example, `depend lint` run from `my-project/src`, or `depend lint src` run from `my-project`:
  - analyses `my-project`'s files under `src` with `my-project/depend.json`;
  - analyses each project nested below `src` with its own `depend.json`;
  - reports nothing for files outside `src`.
- **References:**
  - the **Planned** note in [`design.md`, *lint*](design.md#lint);
  - [`architecture.md`, *How the analysis pipeline works*](architecture.md#how-the-analysis-pipeline-works).
- **To investigate:**
  - How to limit the reported findings without breaking dependency resolution against the owning project, and without producing false unresolved-import or scope warnings. The graph's root is its scope boundary, so it has to stay the owning project's root. Filtering after a full analysis is one option, not a decision.
  - The error's message and exit code.
  - How the difference from the LSP, which has no starting directory, is justified ([`CLAUDE.md`, critical reminder 3](../CLAUDE.md#critical-reminders)).

### 4.d `init` mentions an enclosing project
- **Outcome:** `init` may say that the directory it initialises is inside an existing project. Nothing else changes. Checked on 2026-12-11, it already:
  - initialises the directory it is given;
  - never searches upward or downward for another place to write;
  - allows a nested project;
  - refuses to overwrite an existing `depend.json`.
- **References:** [`design.md`, *Initialisation*](design.md#initialisation), and the **Planned** note in [*init*](design.md#init).
- **To investigate:** whether "inside an existing project" should take excluded directories into account. `project::owns_path` doesn't.

### 4.e `config` and `config-server` find their root upward
- **Outcome:** both commands use the directory of the nearest `depend.json` at or above the directory they are given as the root they discover projects from. They keep listing every project beneath it, as today, rather than narrowing the UI to the starting directory, and give a clear error when there is no such `depend.json`.
- **References:**
  - the **Planned** note in [`design.md`, *config-server*](design.md#config-server);
  - [`architecture.md`, *How the config server starts*](architecture.md#how-the-config-server-starts): one startup path for both commands;
  - [`config-server-api.md`, *Project ids*](config-server-api.md#project-ids), whose wording about what project ids are relative to changes with this step.
- **To investigate:**
  - The fixtures in `tests/config_server.rs`, which may not all have a `depend.json` at their root.
  - `just dev-api` runs from `depend/`, which has one.

  Retiring `config-server` isn't part of this: it is an idea, not planned work.

### 4.f Report directories that discovery can't read
- **Outcome:** project discovery reports a directory it can't read, as the source walk does, instead of skipping it silently. Today:
  - `recurse::discover` drops every read error below its root, so a nested project inside an unreadable directory disappears without a message;
  - `dependencies/gather_paths.rs` logs each such failure with `log::warn!`, as `CLAUDE.md` requires.
- **References:**
  - [`architecture.md`, *How projects are discovered*](architecture.md#how-projects-are-discovered), on what the two walkers share;
  - [`CLAUDE.md`, *Rust conventions*](../CLAUDE.md#rust-conventions);
  - `recurse`'s source.
- **Open decisions,** for the plan to propose: whether `recurse` returns the errors, reports them some other way, or stays silent while depend checks separately. This step doesn't depend on [4.a](#4a-an-upward-search-in-recurse).

## 5. Backend support for the read-only workspace

The frontend's read-only workspace draws memberships, imports and diagnostics from today's `/api/analysis`. The one piece of backend data it lacks is the **allowed relationships**: which namespace may import which, including pairs no import uses.

This can't be read off the analysis:

- **A permitted import is ambiguous.** It doesn't say which pair allowed it. For example, an import from a file in `ui` and `forms` to one in `domain` shows only that `ui → domain` *or* `forms → domain` is allowed.
- **An unused pair leaves no trace at all.**

| Id | Step | Status | Depends on |
|---|---|---|---|
| 5.a | The allowed pairs in `/api/analysis` | Ready | none |

### 5.a The allowed pairs in `/api/analysis`
- **Outcome:** `/api/analysis` carries the project's allowed namespace pairs.
  - They come from the same load of `depend.json` as the memberships, so the frontend never combines two versions of the file.
  - They are computed from one definition of what the rules allow, shared with `find_violations`, so the two can't drift apart.
  - The pairs only: no list of namespaces.
- **Proposal:** compute them in `violations/`, which owns rule evaluation, through `project/`. Carry them as a field on `ProjectReport`, as `folder_patterns` already is.
- **References:**
  - the semantics are already specified in [`design.md`, *Rule Evaluation*](design.md#rule-evaluation);
  - the read model is [D5 in the mutation design](config-server-mutation-design.md#5-open-decisions);
  - [`architecture.md`, *Who owns what*](architecture.md#who-owns-what) and [*Adding an API endpoint*](architecture.md#adding-an-api-endpoint);
  - the editor plan's [*Allowed relationships in the workspace*](../depend-frontend/docs/architecture-editor-plan.md#allowed-relationships-in-the-workspace);
  - the facts and deductions behind this ticket, in the mutation design's [*What the analysis tells a client today*](config-server-mutation-design.md#what-the-analysis-tells-a-client-today).
- **Open decisions,** for the plan to propose:
  - **The field's name.** It adds a term to the contract, so it is chosen as a term of the whole application ([`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules), *One vocabulary across surfaces*). Today `design.md` speaks of rules, and the mutation design of allowed pairs.
  - **How the field enters the contract before D5 is approved.** The options:
    - an ordinary addition, described in `design.md`'s terms;
    - a provisional marker;
    - waiting for D5;
    - approving this part of D5 on its own.
  - **Whether the contract promises the single load.** That is, that one response's memberships, pairs and violations come from one load of `depend.json`. The code does this today, but the contract doesn't say so.
- **When done:** record the field in the contract and `README.md`, in `architecture.md`, and against D5 in the mutation design. Regenerate the frontend's types with `cargo test`.
- **Needed by:** the frontend roadmap's [step 4](../depend-frontend/docs/architecture-editor-roadmap.md#step-4-show-namespaces-and-allowed-relationships), whose relationship layer draws the pairs and whose namespace selector adds the names they contain.

## 6. One meaning for configuration failures

Configuration validity is split in two today:

- **Invalid JSON** fails when `depend.json` is parsed.
- **An invalid glob** fails later, during namespace resolution.

So the interfaces classify the same problem differently. The language server calls the first a configuration error and the second an analysis error. The CLI doesn't distinguish them. `/api/config` succeeds where `/api/analysis` fails. Every failure reaches the interfaces as an untyped message.

This feature gives "when is a configuration usable" one backend definition, which each interface presents in its own way. That also makes a broken configuration repairable once editing exists.

| Id | Step | Status | Depends on |
|---|---|---|---|
| 6.a | One classification of configuration states for the CLI, the LSP and the API | Ready | none |

### 6.a One classification of configuration states for the CLI, the LSP and the API
- **Outcome:** one backend function decides each project's configuration state. The CLI, the LSP and the API present the same states, and an API failure is typed, so it can name an invalid pattern by slot, namespace and pattern text.
- **Proposal:** three states:
  - **unparseable:** no configuration exists, and only a text editor can repair it;
  - **parsed but invalid:** today that means invalid patterns, each identified;
  - **valid.**
- **References:**
  - [`design.md`, *lsp*](design.md#lsp) and [*lint*](design.md#lint) for how failures are reported today;
  - [`config-server-api.md`, *Project failures*](config-server-api.md#project-failures);
  - how each interface classifies a failure today, in [`design.md`, *Commands*](design.md#commands) (*Configuration errors*);
  - the deduction that a typed failure could make a configuration repairable, in the mutation design's [*What the analysis tells a client today*](config-server-mutation-design.md#what-the-analysis-tells-a-client-today).
- **Open decisions,** for the plan to propose:
  - whether to unify failure semantics as proposed;
  - how each interface presents each state;
  - accepting the contract changes that follow: the LSP's messages and their timing, the API's failure shape and the CLI's messages ([`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules), *Contracts are explicit*).
- **Related:** [1.c](#1c-the-language-server-keeps-one-configuration-snapshot-per-project), the language server's single snapshot. It used to be part of this work in the frontend roadmap. It doesn't depend on this ticket, and this ticket doesn't depend on it.
- **Needed by:**
  - [7.d](#7d-validation), because writing has to know what a broken configuration is;
  - the frontend roadmap's [step 5](../depend-frontend/docs/architecture-editor-roadmap.md#step-5-give-configuration-failures-one-meaning-across-the-cli-the-lsp-and-the-api), which shows the states in the workspace.

## 7. Configuration editing API

This feature lets the config server change `depend.json` through operations that express intent, never by receiving a rewritten file.

- **Already settled:** the conventions for writes ([`config-server-api.md`, *Future mutations*](config-server-api.md#5-future-mutations)), and the operations' meaning in the mutation design's agreed [D1–D4b](config-server-mutation-design.md#4-agreed-decisions).
- **Still open:** [D5–D11](config-server-mutation-design.md#5-open-decisions). These tickets refer to the D-numbers rather than restating them.

The first-version scope comes first, so that the write-path decisions only have to be made for what is in scope. Auth doesn't depend on the scope.

| Id | Step | Status | Depends on |
|---|---|---|---|
| 7.a | Decide the first version's operations | Ready | none |
| 7.b | Auth: a per-launch token and a `Host` check | Ready | none |
| 7.c | Safe writing | Needs decisions | 7.a |
| 7.d | Validation | Needs decisions | 7.a, 6.a |
| 7.e | The operation API and the operations in scope | Needs decisions | 7.a, 7.b, 7.c, 7.d |

### 7.a Decide the first version's operations
- **Outcome:** the operations part of [D11](config-server-mutation-design.md#5-open-decisions), recorded in the mutation design. It fixes the scope of 7.c–7.e and of the frontend's editing.
- **To decide:**
  - **The first operations:** relationships only (Allow, Disallow), or classifications and namespaces too. The editor plan proposes relationships first, because they are idempotent and exactly undoable, while classification operations involve precedence.
  - **The operation that builds the write path first:** the specifier policy ([`future-ideas.md`, *A first mutation*](future-ideas.md#23-a-first-mutation-set-the-specifier-policy)) or Allow and Disallow.
  - **The specifier-policy operation itself.** D1 implies it, but D3–D4b don't define it, so it needs adding to the mutation design.
  - **LSP staleness:** whether it's acceptable in the first version that the language server keeps a stale configuration after an edit through the API ([`design.md`, *lsp*](design.md#lsp)).
  - **Precedence:** whether the first version offers precedence editing, or a form that lists classifications in order. Either one brings an ordered view of classifications into the API. See *Ordered classifications in the API* under [*Built when a feature needs them*](#built-when-a-feature-needs-them).
  - **Classification editing:** whether it is in scope. If it is, provenance is brought in.
- **References:**
  - the mutation design, [D3](config-server-mutation-design.md#d3-classification-operations), [D4](config-server-mutation-design.md#d4-allowed-pair-operations) and [D4b](config-server-mutation-design.md#d4b-namespace-operations);
  - the editor plan's [*Editing the configuration*](../depend-frontend/docs/architecture-editor-plan.md#editing-the-configuration).
- **Ready because** D1–D4b are agreed. Experience with the read-only workspace would inform the decision, but isn't required for it.
- **Needed by:**
  - [7.c](#7c-safe-writing), [7.d](#7d-validation) and [7.e](#7e-the-operation-api-and-the-operations-in-scope);
  - the frontend roadmap's [step 6](../depend-frontend/docs/architecture-editor-roadmap.md#step-6-decide-the-editing-scope), which decides where the visual and form editors fit (D11's editor part);
  - the frontend roadmap's [step 8](../depend-frontend/docs/architecture-editor-roadmap.md#step-8-edit-in-the-workspace).

### 7.b Auth: a per-launch token and a `Host` check
- **Outcome:** requests to `/api` carry a per-launch token, and requests with a `Host` that isn't `127.0.0.1:<port>` or `localhost:<port>` are rejected. Then write endpoints may exist ([`CLAUDE.md`, critical reminder 7](../CLAUDE.md#critical-reminders); contract statuses `401`/`403` in [*Future mutations*](config-server-api.md#5-future-mutations)).
- **Proposal:** [`future-ideas.md`, *Auth: a per-launch token and a `Host` check*](future-ideas.md#21-auth-a-per-launch-token-and-a-host-check). It also covers the test client, which needs to send headers.
- **Open decisions,** for the plan to propose:
  - **How the token is generated:** a new `getrandom` dependency, or reading `/dev/urandom`.
  - **The readiness line:** whether it includes `#token=…`. That line is a contract ([`design.md`, *config-server*](design.md#config-server)).
  - **Reads:** whether `GET` requests need the token too.
  - **The Vite dev server** (`just dev-frontend`): how it gets the token.
- **Needed by:**
  - [7.e](#7e-the-operation-api-and-the-operations-in-scope);
  - the frontend roadmap's [step 8](../depend-frontend/docs/architecture-editor-roadmap.md#step-8-edit-in-the-workspace), which sends the token;
  - every frontend API client, if reads need the token.

### 7.c Safe writing
- **Outcome:** `depend.json` is written safely: an overwrite writer in `config/` that serialises first, writes a temporary file and renames it over the original, with writes serialised in the server. `write_depend_config` stays as it is, so `init` can never overwrite a configuration.
- **References:**
  - [`future-ideas.md`, *An overwrite writer in `config/`*](future-ideas.md#22-an-overwrite-writer-in-config);
  - the mutation design's [*Safe writing*](config-server-mutation-design.md#safe-writing), [*The version token*](config-server-mutation-design.md#the-version-token) and [*Unknown keys and formatting*](config-server-mutation-design.md#unknown-keys-and-formatting).
- **Open decisions:**
  - D6: whether a version guard is still needed now that operations refer to content;
  - D7, as far as 7.a's scope needs it: unknown keys and formatting, how Disallow splits a grouped rule, where Classify's edits land.
- **Needs decisions because** which D7 questions arise depends on [7.a](#7a-decide-the-first-versions-operations)'s scope.

### 7.d Validation
- **Outcome:** a decided and implemented answer to which operations are refused, and how editing treats a configuration that is already broken.
- **References:**
  - the mutation design's [*Validation*](config-server-mutation-design.md#validation-what-makes-an-operation-refused) (D8);
  - the contract's open question on which file paths a request may name ([`config-server-api.md`, *Open questions*](config-server-api.md#open-questions)). `project::owns_path` ignores `--exclude` names.
- **Open decisions:** D8, covering:
  - invalid globs;
  - empty or whitespace names;
  - pairs that name namespaces with no classifications;
  - which paths may be subjects;
  - a `depend.json` that is already invalid, and its status code. Today the contract's `422` reads "the resulting config would be invalid".
- **Needs decisions because** it needs [7.a](#7a-decide-the-first-versions-operations)'s scope and [6.a](#6a-one-classification-of-configuration-states-for-the-cli-the-lsp-and-the-api)'s configuration states.

### 7.e The operation API and the operations in scope
- **Outcome:** the operations 7.a puts in scope work over HTTP, behind 7.b's auth, and the frontend refetches the authoritative result after each one ([`config-server-api.md`, *Future mutations*](config-server-api.md#5-future-mutations)).
- **Work:**
  - D9: routes, methods, request and response formats, status codes, how "succeeded without change" is reported, and batches;
  - the backend's internal views: the pair set, the "in use" set, and the level view if classification operations are in scope. They stay internal unless 7.a decides otherwise;
  - one way to build a pattern from a path, reusing `init`'s for D3's path subjects rather than copying it;
  - a test client that sends bodies and headers.
- **Open decisions:**
  - **Node id or path in requests.** The contract says a file in a request is a path. The `api_router` doc comment says clients never send filesystem paths, and the contract's own conventions say requests use the ids that queries returned.
  - **Mutation responses:** whether one should ever carry query data. Today the contract says no.
  - **D3's open detail,** if classification operations are in scope: what Classify does with a directory whose two patterns already disagree ([D3](config-server-mutation-design.md#d3-classification-operations)).
- **References:** the mutation design's [D9](config-server-mutation-design.md#5-open-decisions); [`architecture.md`, *Adding an API endpoint*](architecture.md#adding-an-api-endpoint).
- **Needs decisions because** it needs the decisions of 7.a, 7.c and 7.d.
- **Needed by:** the frontend roadmap's [step 8](../depend-frontend/docs/architecture-editor-roadmap.md#step-8-edit-in-the-workspace).

## Built when a feature needs them

These backend capabilities aren't scheduled. Each is designed when the first feature that needs it is being designed, and its API shape is decided then. A capability that a feature needs becomes a ticket of that feature.

- **`permittedBy` and the consequences of a relationship.** These answer which pairs permit an import, and what becomes a violation if a relationship is removed.
  - An answer refers to pairs `(A, B)` plus the slot on each side, never to rules. That is agreed in the mutation design's [D4](config-server-mutation-design.md#d4-allowed-pair-operations).
  - `find_violations` stops at the first permitting rule, so this needs a full enumeration.
  - Changing the output of `violations/` needs the justification of [`CLAUDE.md`, critical reminders 2 and 3](../CLAUDE.md#critical-reminders).
  - Consequences are computed by the backend, either by enumeration or by re-evaluation.
  - *Brought in by:* a relationship inspector listing the imports a relationship permits; the effect of a Disallow (frontend step 8); arrows coloured by their permitting relationship; the plan's [insights](../depend-frontend/docs/architecture-editor-plan.md#insights-unused-and-redundant-permissions).
- **Provenance.** This explains why a file has its namespace, and whether it has a pattern of its own. The UI needs it before it can offer Unclassify honestly ([D3](config-server-mutation-design.md#d3-classification-operations)).
  - Today `last_match` finds the winning declaration and discards it.
  - The proposal is to expose resolved results: the winning slot and pattern text, and whether the pattern is the file's own literal path. The level stays internal.
  - *Brought in by:* classification editing, if [7.a](#7a-decide-the-first-versions-operations) puts it in scope; or a frontend inspector that explains memberships.
- **The "in use" namespace list.** These are the namespaces the configuration uses, as [D4b](config-server-mutation-design.md#d4b-namespace-operations) defines "in use", including names whose classifications match no current file.
  - It needs one part of [the level view](config-server-mutation-design.md#the-level-view), dropping dead copies of patterns, together with the allowed pairs.
  - The read-only workspace doesn't use it: its selector lists the names it observes in the analysis.
  - *Brought in by:* namespace or classification editing, and only if the client needs the list itself, for example to pick an existing namespace.
- **Previews, staged changes and suggestions** ([D10](config-server-mutation-design.md#5-open-decisions); the mutation design's [*Suggestions*](config-server-mutation-design.md#suggestions)).
  - Because the graph never depends on the configuration, the backend can re-run the namespace and rule stages for a hypothetical configuration against the same graph.
  - *Brought in by:* a safety model in frontend step 8 that chooses staged changes, or a Delete that shows its effect first. Either moves it into [7.e](#7e-the-operation-api-and-the-operations-in-scope)'s scope.
- **Explicit verdicts in `/api/analysis`.** Today an import without a violation is allowed ([`architecture.md`, *Rules and violations*](architecture.md#rules-and-violations)), but the contract doesn't say so. The open decision is whether the API gives each import an explicit verdict, or the contract states "no violation means allowed" as a documented invariant.
  - *Brought in by:* the first feature that relies on it, such as `permittedBy` or a frontend that explains permitted imports.
- **Ordered classifications in the API.** Needed only if [7.a](#7a-decide-the-first-versions-operations) puts precedence editing, or a form listing classifications in order, in scope. Until then, the level view stays internal to the backend.

The frontend roadmap keeps its own capabilities: [the namespace lane](../depend-frontend/docs/architecture-editor-roadmap.md#the-namespace-lane) and [further views](../depend-frontend/docs/architecture-editor-roadmap.md#further-views).

## Frontend work that depends on this roadmap

These frontend roadmap steps wait for tickets here. Their status and order are the frontend roadmap's. This section only makes the dependencies visible from this side.

| Frontend roadmap | Needs here |
|---|---|
| [Step 4](../depend-frontend/docs/architecture-editor-roadmap.md#step-4-show-namespaces-and-allowed-relationships): the relationship layer, and the selector's names from pairs | [5.a](#5a-the-allowed-pairs-in-apianalysis) |
| [Step 5](../depend-frontend/docs/architecture-editor-roadmap.md#step-5-give-configuration-failures-one-meaning-across-the-cli-the-lsp-and-the-api): showing configuration states in the workspace | [6.a](#6a-one-classification-of-configuration-states-for-the-cli-the-lsp-and-the-api) |
| [Step 6](../depend-frontend/docs/architecture-editor-roadmap.md#step-6-decide-the-editing-scope): where the visual and form editors fit | [7.a](#7a-decide-the-first-versions-operations) |
| [Step 8](../depend-frontend/docs/architecture-editor-roadmap.md#step-8-edit-in-the-workspace): editing in the workspace | [7.b](#7b-auth-a-per-launch-token-and-a-host-check) and [7.e](#7e-the-operation-api-and-the-operations-in-scope), and through 7.e also [7.c](#7c-safe-writing) and [7.d](#7d-validation) |
| Step 8's decisions: namespace drafts; undo for classifications; whether a Disallow shows its consequences first | Namespace drafts wait on [7.d](#7d-validation) (D8: pairs naming namespaces with no classifications). Undo for classifications waits on [7.a](#7a-decide-the-first-versions-operations)'s scope. Consequences bring in `permittedBy` or previews ([*Built when a feature needs them*](#built-when-a-feature-needs-them)) |
## 8. Global installation and distribution

The goal is a `depend` that can be installed once and run from any project directory, as in `depend init`, `depend lint` and `depend config`, without the depend repository or `cargo run`. Today there is a distribution for VS Code and a local one ([`architecture.md`, *Build and packaging*](architecture.md#build-and-packaging)), but no way to install `depend` on its own.

| Id | Step | Status | Depends on |
|---|---|---|---|
| 8.a | A location-independent path to `recurse` | Ready | none |
| 8.b | How an installed `config` finds its frontend | Ready | none |
| 8.c | How depend is installed | Needs decisions | 8.a, 8.b |

### 8.a A location-independent path to `recurse`
- **Outcome:** `Cargo.toml` refers to `recurse` by a path that doesn't depend on the name of the folder the repository is checked out into. Today the path is `../../dev/rust-libs/recurse`. It resolves only when the repository sits in a folder named `dev`, which a Cargo Git checkout doesn't.
- **References:**
  - `Cargo.toml`;
  - [`architecture.md`, *How projects are discovered*](architecture.md#how-projects-are-discovered): `recurse` is a local crate.

### 8.b How an installed `config` finds its frontend
- **Outcome:** a decided and documented way for an installed `depend config` to serve the frontend. Today a release build looks only for a `frontend/` directory next to the executable:
  - a copied binary, such as the one `cargo install` produces, serves the API without the frontend;
  - a symlink to the distribution's binary still finds it.
- **References:**
  - [`design.md`, *config-server*](design.md#config-server), *Frontend lookup*;
  - [`architecture.md`, *Build and packaging*](architecture.md#build-and-packaging);
  - `src/config_server/resolve_frontend_dir.rs`.
- **Open decisions,** for the plan to propose: an install layout that the lookup knows about, or a frontend bundled into the executable. Bundling would mean:
  - the frontend has to be built before the Rust build;
  - it may need a new dependency;
  - it changes the frontend lookup and the "no frontend" behaviour, specified in `design.md` and in [`config-server-api.md`, *Routes outside `/api`*](config-server-api.md#6-routes-outside-api).

### 8.c How depend is installed
- **Outcome:** a documented installation channel: `cargo install` from a checkout or from Git, or a published crate.
- **References:** [`architecture.md`, *Build and packaging*](architecture.md#build-and-packaging).
- **Open decisions:** which channel. Publishing to crates.io would also need `recurse` published or vendored, package metadata, and an available crate name.
- **Needs decisions because** the answer depends on [8.b](#8b-how-an-installed-config-finds-its-frontend): whether the frontend is bundled decides whether `cargo install` alone can produce a working `config`.
