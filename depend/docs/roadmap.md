# depend: roadmap

This is depend's backlog of unfinished work that the project intends to implement: what will be built, in what order, how ready each piece is, and what depends on what. You can work through it in order, or take a single ticket and find enough here to investigate it and write a plan.

It covers everything except the frontend's own implementation: Rust, the CLI, the language server and the VS Code extension, the config server's backend and HTTP API, and work that cuts across them. The frontend's implementation work is in the [frontend roadmap](../depend-frontend/docs/roadmap.md). A feature that needs both is split along that boundary: the waiting ticket says *Needs* with the other ticket's id, and the other ticket says *Needed by* with the id of the waiting one. Which side defines what is a working rule ([`CLAUDE.md`, *The frontend states its needs*](../CLAUDE.md#working-rules)).

## How this roadmap works

The conventions are the workspace's, in the `project-docs` skill ([`roadmaps.md`](../../.claude/skills/project-docs/references/roadmaps.md)). In short:

- **Ids are permanent.** Every ticket has an id, such as `dp-ypuyg-b`, which never changes and is never reused. References from anywhere, including *Depends on*, *Needs* and *Needed by*, use ids. The labels (`2`, `2.b`) only organise this document, and may change when it is reorganised.
- **The id format is depend's, for the whole project:** `dp-` followed by five characters from `23456789abcdefghjkmnpqrstuvwxyz` (no `0`, `o`, `1`, `l` or `i`). A step that is traced on its own has its feature's id plus a letter. The same namespace covers this roadmap, the frontend's, and the decisions that need an id. Before assigning an id, check that it is unused: search the repository and `git log --all -S'<id>'`.
- **Ready means "investigate and plan", never "implement".** A ticket is implemented only after its plan has been reviewed and approved.
- **Completed tickets leave.** Their lasting outcomes go to the documents that own them, and their ids are removed from every *Depends on*.

## What this roadmap owns

It owns which work is planned, its order, each ticket's status and its dependencies, and each ticket's open decisions: the options, and any proposal made so far, marked **Proposed**. A proposal isn't a decision: a decision is recorded in the document that owns its subject, and the ticket links to it. The roadmap doesn't hold the definitions the work rests on. Tickets link to them:

| What | Where it lives |
|---|---|
| Behaviour: `depend.json`, analysis, commands, including agreed behaviour that isn't built yet, marked **Planned** | [`doc.design.md`](doc.design.md) |
| The HTTP contract of `config-server` | [`doc.config-server-api.md`](doc.config-server-api.md) |
| How the code is organised and why | [`doc.architecture.md`](doc.architecture.md) |
| Ideas nobody has committed to | [`future-ideas.md`](future-ideas.md) |
| The stage investigations of feature `dp-c2mg5`: agreed directions, proposals and deferred questions | [`project-outcomes-investigation.md`](project-outcomes-investigation.md), a working document |

## 1. Consistent project outcomes across the CLI, the LSP and the API (dp-c2mg5)

Configuration validity is split in two today. **Invalid JSON** fails when `depend.json` is parsed, and **an invalid glob** fails later, during namespace resolution. So the interfaces classify the same problem differently: the language server calls the first a configuration error and the second an analysis error, the CLI doesn't distinguish them, and `/api/config` succeeds where `/api/analysis` fails. Every failure reaches the interfaces as an untyped message, and any failure discards everything, including what could still be produced reliably, such as the file tree. Other failures are recovered from but leave no trace in the result: a source file that can't be read stays in the graph as a file without imports, and imports into a directory that can't be read look unresolved, so they are reported as violations. Both are only logged as warnings, which aren't shown by default.

This feature gives every entry point one backend meaning for an outcome: a complete result, a partial one where useful results were produced but something couldn't be fully processed, or a failure to produce the required result. A partial result never presents itself as complete. The interfaces may present the same outcome differently, but they share the same domain information.

The shared model isn't designed up front. Each part of the backend is investigated on its own first: its natural failures, what can still be produced, whether recovering is meaningful and trustworthy, and what it returns to its caller. The shared model is then decided from those findings (`dp-c2mg5-a`). Reading the source tree comes first, and resolution builds on its decisions about directories that can't be read. Configuration, discovery and parsing (`dp-8qgpe`, a feature of its own) don't depend on them or on each other. The API and the CLI and LSP then present the outcomes, so those two steps can be investigated in parallel. Returning the file tree when the configuration can't be used is the API's first partial result.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 1.a | Reading the source tree | dp-c2mg5-f | Ready | none |
| 1.b | Dependency resolution | dp-c2mg5-g | Ready | dp-c2mg5-f |
| 1.c | How `depend.json` is loaded and interpreted | dp-c2mg5-b | Ready | none |
| 1.d | Project discovery | dp-c2mg5-h | Ready | none |
| 1.e | Decide the shared outcome model | dp-c2mg5-a | Needs decisions | dp-c2mg5-f, dp-c2mg5-g, dp-c2mg5-b, dp-c2mg5-h, dp-8qgpe |
| 1.f | Define the API's outcome semantics | dp-c2mg5-c | Needs decisions | dp-c2mg5-a, dp-c2mg5-b |
| 1.g | Present outcomes in the CLI and the LSP | dp-c2mg5-d | Needs decisions | dp-c2mg5-a, dp-c2mg5-b |
| 1.h | Return the tree from `/api/analysis` when the configuration can't be used | dp-c2mg5-e | Needs decisions | dp-c2mg5-a, dp-c2mg5-c |

### 1.a Reading the source tree (dp-c2mg5-f)
- **Outcome:** the walk and the reading of source files preserve what they couldn't process, and its reason, instead of only logging it. The direction is agreed and recorded in the working document [*Project outcomes: stage investigations*, *Reading the source tree*](project-outcomes-investigation.md#reading-the-source-tree-dp-c2mg5-f): an unreadable project root fails this stage; other paths that couldn't be processed are preserved apart from the graph's nodes, in four cases; intentional omissions such as symlinks stay distinct from failures; a source file that isn't valid UTF-8 counts as unreadable; and a missed file is never presented as analysed. What remains is an implementation plan, reviewed before anything is built. How this stage contributes to an outcome is decided in `dp-c2mg5-a`, and what its records mean for imports is decided in `dp-c2mg5-g`.
- **References:**
  - [`doc.architecture.md`, *The graph invariant*](doc.architecture.md#the-graph-invariant), and [*How projects are discovered*](doc.architecture.md#how-projects-are-discovered), for the behaviours the source walk shares with discovery;
  - [`CLAUDE.md`, *Rust conventions*](../CLAUDE.md#rust-conventions): a failure to read something is logged with `log::warn!` and the run continues;
  - [`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports) and [*Exclusions*](doc.design.md#exclusions), for the symlink rules and today's handling of a file that can't be read.
- **Open decisions:** the representation of the preserved information and of its reasons, and the other proposals in the working document, none of them approved yet: an unreadable file staying a node, a file that disappears before it is read, the warning logs, and entries that are neither files nor directories. Also, whether this is built before `dp-c2mg5-a` decides the shared model.

### 1.b Dependency resolution (dp-c2mg5-g)
- **Outcome:** resolution's error handling distinguishes a resolved target, a target known not to exist, and a target whose existence couldn't be established, and only the second is reported as an unresolved-import violation. This step decides how that distinction is made and what an import becomes in each case.
- **Why it depends on `dp-c2mg5-f`:** it starts from what the source tree preserves: directories that couldn't be inspected, and targets the walk missed. Interpreting that information for imports was deliberately left to this step ([*Reading the source tree*, *Deferred*](project-outcomes-investigation.md#deferred-to-other-investigations)). When a directory can be neither listed nor searched, an import into it fails to resolve today and is reported as a violation.
- **References:** [`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports), [*Resolution*](doc.design.md#resolution) and [*Unresolved imports*](doc.design.md#unresolved-imports); [`doc.architecture.md`, *Edges and resolution*](doc.architecture.md#edges-and-resolution).
- **Agreed direction:** an unresolved-import violation is reported only when the target is known to be missing; an unknown result is never presented as a proven missing dependency. A genuine `NotFound` stays distinguishable from an unexpected resolver error. Recorded in the working document [*Project outcomes: stage investigations*, *Dependency resolution*](project-outcomes-investigation.md#dependency-resolution-dp-c2mg5-g), with today's behaviour.
- **Open decisions:** detailed in the working document's *Open questions*. The resolver reports some inaccessible targets as `NotFound`, so its error alone can't carry the direction. To decide: what information establishes that a target is known to be missing, on the whole-project and the single-document paths; which failures are unknown, a malformed `package.json` among them; what an import with an unknown target becomes and what later stages see of it; and whether a resolved path that is no longer a file is an unknown result. The investigation's other findings are followed up in `dp-2rwdz`, `dp-tn3wv` and `dp-3mfd8`, and in an idea about `oxc_resolver` ([`future-ideas.md`](future-ideas.md#smaller-ideas)).

### 1.c How `depend.json` is loaded and interpreted (dp-c2mg5-b)
- **Outcome:** decided and recorded in [`doc.design.md`](doc.design.md): which problems with a project's `depend.json` make its loading fail and which are warnings, and how each is identified. Then implemented, in the component that owns each check. How the interfaces present the result is `dp-c2mg5-c`'s and `dp-c2mg5-d`'s. Findings that bear on the shared model go to `dp-c2mg5-a` rather than being decided here.
- **References:**
  - the decided behaviour, **Planned**: [`doc.design.md`, *Configuration Validity*](doc.design.md#configuration-validity). Parsing is strict, rejecting unknown keys and anything but an object. Every invalid glob pattern is a failure, found before analysis. Empty names, rules naming undeclared namespaces, dead copies and patterns that can never match produce warnings;
  - the investigation's facts, and its proposals for the implementation: the working document [*Project outcomes: stage investigations*, *How `depend.json` is loaded and interpreted*](project-outcomes-investigation.md#how-dependjson-is-loaded-and-interpreted-dp-c2mg5-b);
  - how each interface classifies a configuration failure today, in [`doc.design.md`, *Commands*](doc.design.md#commands) (*Configuration errors*);
  - what `/api/config` returns today, in [`doc.config-server-api.md`, *`GET /api/config`*](doc.config-server-api.md#get-apiconfig-a-projects-configuration-as-parsed).
- **Open decisions,** for the implementation plan:
  - where invalid patterns are detected. The working document compares proposals, keeping `config/`, `namespaces/` and `project/` to their roles, and shows what compiling patterns more than once costs;
  - how failures and warnings are carried to the callers. This follows the shared model (`dp-c2mg5-a`), so its shapes aren't decided here.

  Normalising whitespace in names is a candidate in the working document, not part of this ticket unless it is adopted.

### 1.d Project discovery (dp-c2mg5-h)
- **Outcome:** decisions on what discovery reports when it can't read a directory, so that a project inside it may be missed. Discovery finds the projects before any of them is analysed, so what it can't read concerns the run, not one project.
- **References:** [`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered), and `recurse`'s crate documentation, whose `Discovery::unreadable` already returns what it couldn't read as data; [`doc.design.md`, *Project Boundaries*](doc.design.md#project-boundaries).
- **To investigate:**
  - discovery's failure cases: the starting directory, a directory below it, and an entry that can't be inspected;
  - what `discover_projects` returns to its callers, who today get only the projects found, while what couldn't be read is only logged;
  - the upward search (`find_project_root`) and its failures;
  - which callers need to know that a project may have been missed: `lint`, the language server's startup, and `/api/projects`.

### 1.e Decide the shared outcome model (dp-c2mg5-a)
- **Outcome:** the shared outcome model, decided from the findings of the steps before it and recorded as **Planned** in [`doc.architecture.md`](doc.architecture.md) and [`doc.design.md`](doc.design.md). Its three outcomes are agreed as concepts: success, where the operation produced a complete result; partial, where useful results were produced but something couldn't be fully processed; and failure, where the operation couldn't produce the required result. Where they apply, how they are represented and how they combine is what this step decides. This step is a decision only: the first code that uses the model comes with the steps after it. Conflicts and gaps it finds in the existing principles and documentation are identified, but unrelated documentation isn't rewritten.
- **References:**
  - the decisions of `dp-c2mg5-f`, `dp-c2mg5-g`, `dp-c2mg5-b`, `dp-c2mg5-h` and `dp-8qgpe`, and the questions they defer to this step, collected in the working document [*Project outcomes: stage investigations*](project-outcomes-investigation.md);
  - [`CLAUDE.md`, *Rust conventions*](../CLAUDE.md#rust-conventions): the error type that crosses component boundaries, and the rule that a problem with one file or one import never aborts the run;
  - [`doc.design.md`, *Terms on each surface*](doc.design.md#terms-on-each-surface).
- **To investigate:**
  - at which levels an outcome applies: an entry in a list, a file, a stage's output, a project, a run;
  - whether a stage returns useful partial data alongside its errors, as a parser can;
  - how outcomes are combined into a project's outcome, for example whether one file that can't be read makes the project's analysis partial;
  - where classification belongs in the architecture ([`doc.architecture.md`, *Who owns what*](doc.architecture.md#who-owns-what));
  - how the model fits the critical reminders *Stages talk only through their output structs*, *One analysis path for the CLI and the LSP* and *Deterministic output* ([`CLAUDE.md`](../CLAUDE.md#critical-reminders));
  - the vocabulary for outcomes that every surface shares ([`CLAUDE.md`, *One vocabulary across surfaces*](../CLAUDE.md#working-rules)).
  - the names of the outcomes. The categories agreed during `dp-c2mg5-b` are success, warning and failure, with a partial result as one kind of warning, while this ticket's *Outcome* says success, partial and failure ([working document, *Deferred to other investigations*](project-outcomes-investigation.md#how-dependjson-is-loaded-and-interpreted-dp-c2mg5-b)).

### 1.f Define the API's outcome semantics (dp-c2mg5-c)
- **Outcome:** one set of outcome semantics for the whole API, not a convention for the configuration endpoints alone, specified in [`doc.config-server-api.md`](doc.config-server-api.md), with the existing endpoints changed to follow it. Future mutations follow it too, through `dp-ypuyg-e`. The contract makes it impossible to confuse information that is unavailable with an empty result.
- **References:**
  - the contract's [*Errors*](doc.config-server-api.md#errors), [*Project failures*](doc.config-server-api.md#project-failures) and [*Future mutations*](doc.config-server-api.md#future-mutations-how-writes-will-work);
  - the API guide's [*Two kinds of failure*](../README.md#two-kinds-of-failure);
  - the requirements the frontend states in its `dp-yc58u`: what users need to be told about each outcome. This step takes them into account at the contract boundary, but doesn't wait for the frontend's work ([`CLAUDE.md`, *The frontend states its needs*](../CLAUDE.md#working-rules)).
- **To investigate:**
  - how a failed request, a project's outcome and a partial result relate to HTTP status codes, across the existing endpoints and future mutations;
  - whether responses carry explicit outcome states, and how failures are typed;
  - how a partial result says what wasn't evaluated or couldn't be produced;
  - whether `/api/projects` reports each project's outcome;
  - whether a failure that isn't about the configuration, such as a project root that can't be read, is a project outcome or a server error;
  - the principles mutations follow, which `dp-ypuyg-e` applies.
- **Needed by:** the frontend's `dp-yc58u`.

### 1.g Present outcomes in the CLI and the LSP (dp-c2mg5-d)
- **Outcome:** the CLI and the language server consume the shared outcomes and present them in ways that suit how each is used. They are decided together so that their behaviour stays aligned ([`CLAUDE.md`, *One analysis path for the CLI and the LSP*](../CLAUDE.md#critical-reminders)). Partial results in these two entry points, if the outcome model supports them, are part of this step. It also makes a failed `lint` visible: today a project's failure is only an error log line, so `RUST_LOG=off` hides it while the exit code is still `1`.
- **References:** [`doc.design.md`, *lint*](doc.design.md#lint), [*lsp*](doc.design.md#lsp) and [*Diagnostics Output*](doc.design.md#diagnostics-output); [`CLAUDE.md`, *Extension boundary*](../CLAUDE.md#extension-boundary), for the messages that are worded in pairs.
- **To investigate:**
  - how the CLI reports failures and limitations: where they are written, their wording, and its exit codes for each outcome;
  - which outcomes still load a project in the language server, when and how often it tells the user, and whether a document of a degraded project gets diagnostics;
  - which failures permit partial results in the CLI and the LSP;
  - whether diagnostics inside `depend.json` itself are in scope. They would need positions in the JSON, and the extension sends the server only JavaScript and TypeScript documents ([`doc.architecture.md`, *The extension*](doc.architecture.md#the-extension)).

### 1.h Return the tree from `/api/analysis` when the configuration can't be used (dp-c2mg5-e)
- **Outcome:** `/api/analysis` returns the project's file tree when its configuration can't be used, provided the tree can be produced independently and reliably. It is the API's first partial result: it uses the representation `dp-c2mg5-c` defines and says what it doesn't contain. That the graph never sees the configuration ([`CLAUDE.md`, *Critical reminders*](../CLAUDE.md#critical-reminders)) is what makes it possible.
- **References:** [`doc.config-server-api.md`, *`GET /api/analysis`*](doc.config-server-api.md#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics); [`doc.architecture.md`, *Why the stages are kept apart*](doc.architecture.md#why-the-stages-are-kept-apart).
- **To investigate:**
  - what the API can reliably return when the configuration can't be used: which parts of the response are included and which are withheld, and for which configuration states;
  - how the partial result signals its limitations, in `dp-c2mg5-c`'s representation;
  - how `project::analyze_project_report`, which loads the configuration partway through its run, is restructured.
- **Needed by:** the frontend's `dp-yc58u`.

## 2. Configuration editing API (dp-ypuyg)

This feature lets the config server change `depend.json` through operations that express intent, never by receiving a rewritten file.

- **Already settled:** the conventions for writes ([`doc.config-server-api.md`, *Future mutations*](doc.config-server-api.md#future-mutations-how-writes-will-work)), that operations act on meaning (`dp-r8m85`), and what each operation does, specified as **Planned** in [`doc.design.md`, *Editing the configuration*](doc.design.md#editing-the-configuration).
- **Still open:** the decisions named in each ticket below, with their options and the proposals made so far. None of those proposals is a decision.

The first version's scope comes first, so that the write-path decisions only have to be made for what is in scope. Auth doesn't depend on the scope. Safe writing, validation and the request model are foundations that both kinds of operation share. The relationship operations and the classification and namespace operations don't depend on each other: which comes first is decided in `dp-ypuyg-a`.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 2.a | Decide the first version's operations and their order | dp-ypuyg-a | Ready | none |
| 2.b | Auth: a per-launch token and a `Host` check | dp-ypuyg-b | Ready | none |
| 2.c | Safe writing | dp-ypuyg-c | Needs decisions | dp-ypuyg-a |
| 2.d | Validation | dp-ypuyg-d | Needs decisions | dp-ypuyg-a, dp-c2mg5-b |
| 2.e | The operation request model | dp-ypuyg-e | Needs decisions | dp-ypuyg-a, dp-ypuyg-c, dp-ypuyg-d, dp-c2mg5-c |
| 2.f | Relationship operations | dp-ypuyg-f | Needs decisions | dp-ypuyg-b, dp-ypuyg-e |
| 2.g | Classification and namespace operations | dp-ypuyg-g | Needs decisions | dp-ypuyg-b, dp-ypuyg-e |

### 2.a Decide the first version's operations and their order (dp-ypuyg-a)
- **Outcome:** the operations part of the first version's scope (`dp-ekyne`) decided: which operations the first version includes, and whether the relationship operations (`dp-ypuyg-f`) or the classification and namespace operations (`dp-ypuyg-g`) come first. The decision is recorded in this roadmap, as the scope and order of `dp-ypuyg-c` to `dp-ypuyg-g`. An operation it adds that `doc.design.md` doesn't define yet, such as a specifier-policy operation, is specified there as **Planned**. It fixes how much of `dp-ypuyg-c` to `dp-ypuyg-g` has to be decided now. `dp-ekyne` names the first version's scope as a whole: the editor experiences and the user requirements behind them, defined in the frontend's `dp-9skgj`, and the operations the backend supports and their API implications, decided here. This ticket's choice of operations accounts for the workflows `dp-9skgj` defines; the backend may raise technical and consistency concerns about them and propose alternatives.
- **Needs:** the frontend's `dp-9skgj`, for the editor experiences and the workflows the operations have to support. The two can be investigated in parallel.
- **References:**
  - [`doc.design.md`, *Editing the configuration*](doc.design.md#editing-the-configuration);
  - the editor plan's [*Editing the configuration*](../depend-frontend/docs/architecture-editor-plan.md#editing-the-configuration).
- **Open decisions:**
  - **The first operations:** relationships only (Allow, Disallow), or classifications and namespaces too. The editor plan proposes relationships first, because they are idempotent and exactly undoable, while classification operations involve precedence.
  - **The operation that builds the write path first:** the specifier policy or Allow and Disallow.
    - **Proposed:** the specifier policy, for example as `PUT /api/config/specifier-policy?project=<id>` with the body `{ "policy": "explicit" }` (the route and body are `dp-ypuyg-e`'s to decide). The change itself is one field and raises no domain questions, so it would build the whole write path on its own: auth, a JSON body, finding the project, loading, changing and writing the file, the status codes, and the frontend's refetch. Every later operation would reuse that path and add only its own domain logic.
    - **Against it:** `doc.design.md` doesn't define a specifier-policy operation, so choosing it also means specifying one. And the frontend's architecture places that operation only in the form editor ([*Planned: editing in the workspace*](../depend-frontend/docs/doc.architecture.md#planned-editing-in-the-workspace)), so if the first version has no form editor (`dp-9skgj`), the operation would have no user interface at first.
  - **LSP staleness:** whether it's acceptable in the first version that the language server keeps a stale configuration after an edit through the API ([`doc.design.md`, *lsp*](doc.design.md#lsp)). If it isn't, the idea *The LSP reloading `depend.json`* ([`future-ideas.md`](future-ideas.md#smaller-ideas)) becomes work.
  - **Precedence:** whether the first version offers precedence editing, or a form that lists classifications in order. Either one brings levels into the API (`dp-ypuyg-g`).
  - The editor experiences, and the requirements they place on the operations, come from the frontend's `dp-9skgj` (see *Needs*).

### 2.b Auth: a per-launch token and a `Host` check (dp-ypuyg-b)
- **Outcome:** requests to `/api` carry a per-launch token, and requests with a `Host` that isn't `127.0.0.1:<port>` or `localhost:<port>` are rejected. Then write endpoints may exist ([`CLAUDE.md`, *No write before auth*](../CLAUDE.md#critical-reminders); the contract's `401`/`403` in [*Future mutations*](doc.config-server-api.md#future-mutations-how-writes-will-work)). The test clients can send headers. Without auth, any web page the user visits could send requests to `127.0.0.1` and rewrite a `depend.json`.
- **References:** [`doc.architecture.md`, *How the config server starts*](doc.architecture.md#how-the-config-server-starts) and [*Adding an API endpoint*](doc.architecture.md#adding-an-api-endpoint); the frontend's [`doc.architecture.md`, *Why the backend issues no ids*](../depend-frontend/docs/doc.architecture.md#why-the-backend-issues-no-ids), which relies on `ApiState` holding only the root and the exclusions.
- **Open decisions,** for the plan to propose. This is the part of editing with the most ways to go subtly wrong, so the plan is worth reviewing with a second pair of eyes:
  - **The mechanism:** how the token reaches the frontend, how it is sent, and where the token and `Host` are checked.
    - **Proposed:**
      - The server generates a random token at startup, in `serve_config_server`, and keeps it in `ApiState`.
      - The token reaches the frontend in the URL fragment (`http://127.0.0.1:<port>/#token=…`). Browsers never send a fragment to a server, so it doesn't end up in logs.
      - The frontend reads it from `location.hash` once, then sends it on every request that needs it as `Authorization: Bearer …`.
      - A middleware on `api_router` only, not on the frontend routes, rejects requests without the right token: `route_layer(middleware::from_fn_with_state(…))`, for example in a new `api/require_token.rs`. Only `api_router`'s signature changes, and the arguments `create_router` passes to it. A `route_layer` on `api_router` covers every `/api` route, including today's three `GET` endpoints, unless reads are exempted (see *Reads* below).
      - The same middleware rejects a `Host` header other than `127.0.0.1:<port>` or `localhost:<port>`, which blocks DNS rebinding. That check needs no change in the frontend: the browser sends `Host` itself, and under `just dev-frontend` Vite's proxy forwards the API's own (`changeOrigin: true` in `depend-frontend/vite.config.ts`).
      - The server sends no CORS headers.
  - **How the token is generated:** it needs a CSPRNG. `getrandom` is in `Cargo.lock` only through dev-dependencies, so using it would make it a direct dependency, which needs a reason ([`CLAUDE.md`, *No framework structure*](../CLAUDE.md#working-rules)). Reading `/dev/urandom` needs nothing new but is Unix-only, which is fine while only `linux-x64` is supported.
  - **The readiness line:** whether it includes `#token=…`. That line is a contract ([`doc.design.md`, *config-server*](doc.design.md#config-server)): an extension would parse it, and `depend config` opens the URL it announces in the browser.
  - **Reads:** whether `GET` requests need the token too. Without it, the read endpoints show a project's structure to any page that can guess the port, and checking every `/api` request is simpler. If reads need it, the frontend's three API clients in `src/api/`, which today send only an `Accept` header, change, and so does how the frontend gets the token. They must change in the same piece of work as this ticket, or the frontend stops working. No frontend ticket covers that yet, so the plan adds one.
  - **The Vite dev server (`just dev-frontend`):** how it gets the token. Its page isn't served by `config-server`, so it never sees the fragment. One option is a `--token` flag or an environment variable for development.
- **To investigate:** what happens to the token when the page is reloaded. If the frontend removes the fragment from the address bar after reading it, a reload loses the token. If it doesn't, the token stays visible in the URL.
- **Needed by:** the frontend's `dp-v5bvm-a` and `dp-v5bvm-b`, whose writes send the token.

### 2.c Safe writing (dp-ypuyg-c)
- **Outcome:** the server can replace a `depend.json` safely: a write that fails partway never leaves a partial file, and each operation is applied to the file as it is on disk at that moment ([`doc.config-server-api.md`, *Why operations, not whole files*](doc.config-server-api.md#why-operations-not-whole-files)). How that is achieved is decided here. `write_depend_config` stays as it is, so `init` can never overwrite a configuration ([`doc.architecture.md`, *Initialising a project*](doc.architecture.md#initialising-a-project)).
- **References:** the contract's `409` in [*Future mutations*](doc.config-server-api.md#future-mutations-how-writes-will-work), and what `GET /api/config` returns today ([*`GET /api/config`*](doc.config-server-api.md#get-apiconfig-a-projects-configuration-as-parsed)); [`doc.design.md`, *lsp*](doc.design.md#lsp), which reads each `depend.json` only at startup.
- **Open decisions,** as far as `dp-ypuyg-a`'s scope needs them:
  - `dp-9cpfh`, staleness and concurrency: whether a version guard is still needed, now that operations name content rather than positions, which go stale (the guard was first proposed for positions); how writes are serialised in the server; and how a write is made atomic. Editors, Git and other `depend` processes change the file without telling the server.
    - **Proposed:** safe writing in five steps.
      1. **Serialise mutations within the server** with one `Mutex` in `ApiState`, held for the whole sequence of read, check, change, validate and write. Mutations are rare and fast, so one lock for all projects is enough.
      2. **Read once:** read the bytes, check the version if there is one, then parse those same bytes. Never re-read between the check and the change.
      3. **Validate before writing (`dp-ypuyg-d`):** nothing touches the disk until the new configuration is complete and valid.
      4. **Write atomically with a second writer** in `config/`, such as `replace_depend_config(root, config)`. It serialises first, writes a uniquely named temporary file in the same directory (opened with `create_new`, so two server processes can't share one), copies the original file's permissions, flushes and calls `sync_all`, then renames the file over `depend.json`. A rename within one directory is atomic, so a crash or a full disk leaves either the old file or the new one. Nothing beyond `std` is needed; `tempfile` is only a dev-dependency.
      5. **Change only what the operation affects,** so the rest of the configuration keeps its meaning, though not its text (`dp-e9ryt`).
    - **Proposed:** if a guard is kept, a version token that is a hash of the raw bytes of `depend.json`, computed whenever the file is read, for `GET /api/config` and for a mutation, and returned by `config/` with the parsed configuration. std's `DefaultHasher` is enough, written as 16 hex digits: its output isn't guaranteed across Rust releases, but the token only has to compare equal within one binary, so after an upgrade the worst case is one spurious conflict. It isn't a security mechanism, so it needs no cryptographic hash and no new dependency. It travels as `ETag` on responses and `If-Match` on requests, which work the same for `PUT`, `POST` and a body-less `DELETE`. A failed `If-Match` is conventionally a `412`, while the contract's status for a target that no longer matches is `409`, so adopting this means choosing between them. The alternatives, and why the proposal judged them weaker:
      - **a hash of the parsed configuration** detects only changes of meaning, so a formatting edit made in an editor would be overwritten without a conflict;
      - **the modification time** isn't content: checkouts, `touch` and copy tools change it without changing content, and some filesystems have coarse resolution, possibly including mounted Windows filesystems under WSL2 (an assumption);
      - **a server-side counter** is blind to editors and other processes, and is lost on restart;
      - **the full file content,** sent back by the client, makes requests large for no gain over a hash.
    - **What these proposals would leave unguaranteed:**
      - **Editors and other processes don't take a lock.** An editor's save in the milliseconds between the server's read and its rename would be overwritten. A version check narrows that window, but can't close it without the other writer's cooperation.
      - **Two `config-server` processes on the same root** don't share an in-process lock. They would see each other's completed writes through a version, but not a write in progress. An advisory file lock could close this: an idea in [`future-ideas.md`](future-ideas.md#smaller-ideas).
      - **A rename replaces the file's inode,** so a hard link to `depend.json` stops being shared. A symlinked `depend.json` can't be a project, because discovery skips it, so writing through a symlink doesn't arise, short of the file being replaced by a symlink after discovery.
  - `dp-e9ryt`, how operations are written into the file: unknown keys and formatting; how Disallow splits a grouped rule; where Classify's edits land among the declarations; whether meaningless mentions (empty or dead declarations, rules with no pairs) are tidied away, including on Rename and Delete; and what happens to a declaration that Classify empties, such as one of `depend init`'s per-file declarations.

    Today, writing a loaded configuration back through `DependConfig` would reformat the file. `write_depend_config` serialises with `serde_json::to_string_pretty`, so the file would get two-space indentation, keys in the struct's order, absent collections as `[]`, no explicit `"specifierPolicy": "any"`, and no unknown keys. Only the last can change the configuration's meaning, when an unknown key was meant to be something: a typo such as `"rule"`, or a property of a future version. The options for unknown keys and formatting:
    - **a. Write `DependConfig` and accept the loss:** unknown keys are dropped silently; key order is fixed and formatting normalised. No cost.
    - **b. Write `DependConfig`, and refuse files with unknown keys with a `422` naming them:** nothing is lost, because the write is refused; key order is fixed and formatting normalised. It costs one more parse, as `serde_json::Value`, to list the keys.
    - **c. Edit as `serde_json::Value`:** unknown keys and key order are kept; formatting is normalised. Operations would navigate JSON by key name, beside the typed struct the rest of the code uses. Key order is kept only because `serde_json`'s `preserve_order` feature is enabled in this build, transitively, by `oxc_resolver` (`cargo tree -e features -i serde_json`). depend doesn't request it, so an `oxc_resolver` update could drop it without any compiler error. Choosing c means deciding whether to declare the feature explicitly.
    - **d. Format-preserving text edits:** everything is kept. It needs a new dependency or a hand-written JSON span editor: the largest change.
    - **e. Reject unknown keys at load time (`deny_unknown_fields`):** a file with them fails to load everywhere. That changes the CLI's and the LSP's contract: a project that works today would fail.
    - **Proposed:** b, with formatting normalised. It keeps one typed representation, never destroys anything the user wrote, and turns a silent typo into a visible message at the moment it would cause harm. A file written by `depend init` or by the API never has unknown keys, so the refusal affects only hand-edited files, whose authors can fix them. The normalised formatting is the `to_string_pretty` output that `init` produces. The file's schema doesn't change, but its formatting does on the first write, and an explicit `"specifierPolicy": "any"` is removed.

### 2.d Validation (dp-ypuyg-d)
- **Outcome:** a decided and implemented answer to which operations are refused, and how editing treats a configuration that is already broken.
- **References:**
  - the contract's open question on which files a request may name ([`doc.config-server-api.md`, *Open questions*](doc.config-server-api.md#open-questions)). `project::owns_path` ignores `--exclude` names;
  - the contract's [*Errors*](doc.config-server-api.md#errors): an invalid body is already a `400`.
- **Open decisions:** `dp-u8eqp`, covering the following. Its proposals were first written for operations on positions; those about globs, duplicates and empty names still apply. This ticket decides the behaviour: what is refused, why, and what a refusal names. The status codes in its proposals are provisional: how a refusal is represented over HTTP, its status code included, is `dp-ypuyg-e`'s, following the API's outcome semantics (`dp-c2mg5-c`).
  - invalid globs. **Proposed:** the patterns a request introduces or changes must compile with the same `Glob::new` the analysis uses, or the request is a `422` naming the pattern. Patterns elsewhere in the file aren't rechecked, so the API can still repair a file that has a bad pattern somewhere else. The check belongs in `namespaces/`, which owns glob compilation;
  - empty or whitespace names. **Proposed:** an empty namespace name is refused with a `422`: it is almost certainly a mistake, and nothing can usefully refer to it. This is stricter than the loader, so it needs approval;
  - duplicate names, declarations, patterns and rules. **Proposed:** they are allowed. The format allows them, and duplicate names are meaningful;
  - pairs that name namespaces with no classifications. **Proposed,** for operations on positions, so it may not carry over: undefined namespaces in rules are allowed, as in the format, because a misspelt name already shows up as violations;
  - which paths may be subjects;
  - a `depend.json` that is already invalid: what can be edited, what is refused, and whether an edit may leave unrelated problems that were already there. The configuration states, and whether a configuration with invalid patterns keeps enough usable meaning to permit repairs, come from `dp-c2mg5-b`. To investigate:
    - whether a refusal caused by the configuration's state is a different kind of refusal from one caused by the request;
    - whether the contract's planned `422`, which reads "the resulting config would be invalid" ([*Future mutations*](doc.config-server-api.md#future-mutations-how-writes-will-work)), describes the editing semantics this ticket arrives at.

### 2.e The operation request model (dp-ypuyg-e)
- **Outcome:** one request model that every operation uses, decided and specified in the contract: the routing style, request and response formats, status codes, how "succeeded without change" is reported, and batches. The test clients can send request bodies. A malformed body is the contract's JSON `400`, not axum's plain-text `415` or `422`, so a handler takes its body as `Result<Json<…>, JsonRejection>`, as queries are taken today. Each operation's own route comes with the ticket that builds it, in this model.
- **References:** [`doc.config-server-api.md`, *Future mutations*](doc.config-server-api.md#future-mutations-how-writes-will-work), and [*Project ids*](doc.config-server-api.md#project-ids): projects are named by `?project=<id>`, never in a path segment; [`doc.architecture.md`, *Adding an API endpoint*](doc.architecture.md#adding-an-api-endpoint): handlers only adapt domain functions; the API's outcome semantics (`dp-c2mg5-c`), which the status codes and every other part of a mutation's response follow.
- **Open decisions:**
  - `dp-jc2vb`, the shape of requests and responses: routes, methods, request and response formats, status codes, how "succeeded without change" is reported, and batches, which rewiring (a Disallow and an Allow applied together) and a form row need. The inputs so far:
    - **The routing style** (an open question in the contract, [*Open questions*](doc.config-server-api.md#open-questions)): resources per kind of meaning (for example classifications, pairs and namespaces) keep HTTP methods as a signal of intent. One operations endpoint (`POST` with `{ "op": … }` or a list of them) makes batches trivial and gives one place for any version check, but makes every request look the same in logs and tools, and moves the whole request vocabulary into a tagged JSON union.
    - **The slot in a request:** in the route, as the file shows `folders` and `files` as separate keys, or a field of the body;
  - **Refusals:** how each refusal that `dp-ypuyg-d` decides is represented over HTTP, its status code included, following `dp-c2mg5-c`. Among them are refusals caused by the configuration's state, as distinct from those caused by the request;
  - **Node id or path in requests:** the contract leaves it open ([*Open questions*](doc.config-server-api.md#open-questions)). The `api_router` doc comment says clients never send filesystem paths, and the contract's own conventions say requests use the ids that queries returned;
  - **Mutation responses:** whether one should ever carry query data. Today the contract says no.
- **To investigate:** the cost of refetching. After each change the frontend refetches `GET /api/analysis`, and the backend analyses the whole project on every request. That is probably acceptable; measure it on a real project.

### 2.f Relationship operations (dp-ypuyg-f)
- **Outcome:** Allow and Disallow (`dp-3mdq3`) work over HTTP, behind `dp-ypuyg-b`'s auth and in `dp-ypuyg-e`'s request model, with rewiring as a batch. The frontend refetches the authoritative result after each one. The operations act on the allowed pairs through `violations::allowed_pairs`, the one definition of what the rules permit, and are specified in the contract when they are built. If the editing safety model (the frontend's `dp-9skgj`) needs previews (`dp-suz5n`), they are part of this ticket too.
- **References:** [`doc.design.md`, *Allowed-pair operations*](doc.design.md#allowed-pair-operations-dp-3mdq3); [`doc.architecture.md`, *Rules and violations*](doc.architecture.md#rules-and-violations).
- **To investigate:** which component owns the operations' logic ([`doc.architecture.md`, *Who owns what*](doc.architecture.md#who-owns-what)).
- **Needed by:** the frontend's `dp-v5bvm-a`.

### 2.g Classification and namespace operations (dp-ypuyg-g)
- **Outcome:** Classify, Unclassify, Replace pattern text and Move level (`dp-2vgaw`), and Rename and Delete (`dp-dk9hd`), work over HTTP, behind `dp-ypuyg-b`'s auth and in `dp-ypuyg-e`'s request model, together with what a client reads in order to use them. They work on each slot's levels and on the names in use, computed in the backend. A path subject is turned into patterns the way `depend init` writes them, by reusing its function, not copying it. What a client reads is specified in the contract. If the editing safety model (the frontend's `dp-9skgj`) needs previews (`dp-suz5n`), they are part of this ticket too.
- **References:** [`doc.design.md`, *Levels*](doc.design.md#levels), [*Classification operations*](doc.design.md#classification-operations-dp-2vgaw) and [*Namespace operations*](doc.design.md#namespace-operations-dp-dk9hd); what a client already reads, each file's memberships and the allowed pairs, in [`doc.config-server-api.md`, *`GET /api/analysis`*](doc.config-server-api.md#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics).
- **Open decisions:**
  - `dp-hzcam`, what a client reads beyond today's analysis, decided as far as `dp-ypuyg-a`'s scope needs it:
    - **provenance:** which classification gives each file its namespace, and whether the file has a pattern of its own. A client needs it before it can offer Unclassify honestly, because removing a file's own literal doesn't guarantee that the file loses its namespace. Nothing computes it today: `last_match` in `namespaces/resolve_memberships.rs` finds the winning declaration and discards it;
    - **the names in use:** as `doc.design.md` defines them for the namespace operations, exposed only if a client has to pick an existing namespace from a list. That list isn't the list of names observed in the analysis, from memberships and allowed pairs, which the read-only workspace uses and which needs nothing new. The names in use need part of the levels, to drop dead copies of patterns, and include classifications that match no current file, which the analysis doesn't show;
    - **ordered levels:** exposed only if `dp-ypuyg-a` puts precedence editing or an ordered form in scope;
  - `dp-2vgaw`'s open detail, decided only if classification operations are in scope: what Classify does with a directory whose two patterns already disagree. Classify places `D` and `D/**` as one unit ([`doc.design.md`, *Classification operations*](doc.design.md#classification-operations-dp-2vgaw)), which defines the intended result but not what happens when, for example, `D` is in `ui` at one level and `D/**` in `core` at another.
- **To investigate:** which component owns the operations' logic ([`doc.architecture.md`, *Who owns what*](doc.architecture.md#who-owns-what)).
- **Needed by:** the frontend's `dp-v5bvm-b`.

## 3. Global installation and distribution (dp-2u5n7)

The goal is a `depend` that can be installed once and run from any project directory, as in `depend init`, `depend lint` and `depend config`, without the depend repository or `cargo run`. Today there is a distribution for VS Code and a local one ([`doc.architecture.md`, *Build and packaging*](doc.architecture.md#build-and-packaging)), but no way to install `depend` on its own.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 3.a | A location-independent path to `recurse` | dp-2u5n7-a | Ready | none |
| 3.b | How an installed `config` finds its frontend | dp-2u5n7-b | Ready | none |
| 3.c | How depend is installed | dp-2u5n7-c | Needs decisions | dp-2u5n7-a, dp-2u5n7-b |

### 3.a A location-independent path to `recurse` (dp-2u5n7-a)
- **Outcome:** `Cargo.toml` refers to `recurse` by a path that doesn't depend on the name of the folder the repository is checked out into. Today the path is `../../dev/rust-libs/recurse`. It resolves only when the repository sits in a folder named `dev`, which a Cargo Git checkout doesn't.
- **References:**
  - `Cargo.toml`;
  - [`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered): `recurse` is a local crate.

### 3.b How an installed `config` finds its frontend (dp-2u5n7-b)
- **Outcome:** a decided and documented way for an installed `depend config` to serve the frontend. Today a release build looks only for a `frontend/` directory next to the executable:
  - a copied binary, such as the one `cargo install` produces, serves the API without the frontend;
  - a symlink to the distribution's binary still finds it.
- **References:**
  - [`doc.design.md`, *config-server*](doc.design.md#config-server), *Frontend lookup*;
  - [`doc.architecture.md`, *Build and packaging*](doc.architecture.md#build-and-packaging);
  - `src/config_server/resolve_frontend_dir.rs`.
- **Open decisions,** for the plan to propose: an install layout that the lookup knows about, or a frontend bundled into the executable. Bundling would mean:
  - the frontend has to be built before the Rust build;
  - it may need a new dependency;
  - it changes the frontend lookup and the "no frontend" behaviour, specified in `doc.design.md` and in [`doc.config-server-api.md`, *Routes outside `/api`*](doc.config-server-api.md#routes-outside-api-serving-the-frontend).

### 3.c How depend is installed (dp-2u5n7-c)
- **Outcome:** a documented installation channel: `cargo install` from a checkout or from Git, or a published crate.
- **References:** [`doc.architecture.md`, *Build and packaging*](doc.architecture.md#build-and-packaging).
- **Open decisions:** which channel. Publishing to crates.io would also need `recurse` published or vendored, package metadata, and an available crate name. The answer depends on `dp-2u5n7-b`: whether the frontend is bundled decides whether `cargo install` alone can produce a working `config`.

## 4. The extension's type check passes (dp-jhkgy)

`pnpm run type` in `depend-vscode/` fails today, although `CLAUDE.md` names it as a check for every extension change.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 4 | Make the extension's `pnpm run type` pass | dp-jhkgy | Ready | none |

### 4 Make the extension's `pnpm run type` pass (dp-jhkgy)
- **Outcome:** `pnpm run type` (`tsc --noEmit`) in `depend-vscode/` passes. The sources are type-checked at least as strictly as today, and `pnpm run build`, which checks them through `tsconfig.src.json`, keeps passing.
- **References:** [`CLAUDE.md`, *Verifying a change*](../CLAUDE.md#verifying-a-change); `depend-vscode/tsconfig.json` and `depend-vscode/tsconfig.src.json`.
- **To investigate:**
  - the failure: TS6059, because `vitest.config.ts` is not under `rootDir` (`src/`), and `tsconfig.json` includes it. It predates the command-line rework: the code committed before it fails the same way;
  - how the two configurations divide the work, and which files each should check, the tests and `vitest.config.ts` included. The fix follows from that; none is prescribed here.

## 5. Which specifiers are analysed as relative imports (dp-3mfd8)

depend analyses a specifier as a relative import when it starts with `.`. That also accepts specifiers such as `.hidden` and `..foo`, which aren't relative imports: Node, TypeScript and `oxc_resolver` read them as package names. The resolver then finds no package, and because the specifier names a path inside the project, the import is reported as an `undefined-dependency-namespace` violation, even when a file `.hidden.ts` exists. Found in `dp-c2mg5-g` ([working document, *How each form of import is handled*](project-outcomes-investigation.md#how-each-form-of-import-is-handled)).

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 5 | Correct which specifiers are analysed as relative imports | dp-3mfd8 | Ready | none |

### 5 Correct which specifiers are analysed as relative imports (dp-3mfd8)
- **Outcome:** depend analyses as relative imports only the specifiers that are relative imports, and [`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports), which says today "those starting with `.`", states which they are. Which imports become edges is a contract ([`CLAUDE.md`, *Contracts are explicit*](../CLAUDE.md#working-rules)), so the specification changes with the code.
- **References:** the gate at the start of `resolve_dependencies_for_file` (`src/dependencies/resolve_dependencies.rs`); [`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports).
- **To investigate:**
  - which specifiers Node and TypeScript treat as relative (`.`, `..`, and those starting with `./` or `../`), and whether depend follows them exactly;
  - what a specifier such as `.hidden` becomes when it isn't relative, for example skipped like a package import;
  - the other specifiers the gate skips without the specification naming them: `#` subpath imports, which can name project files through `package.json` `imports`, and absolute paths. Whether the specification should name them is part of this ticket; resolving `#` imports would belong with the idea *Resolving TypeScript path aliases and bundler aliases* ([`future-ideas.md`](future-ideas.md#smaller-ideas)).

## 6. How source-file eligibility is defined (dp-tn3wv)

Which files count as source files is decided in more than one place. The walk and resolution share `is_source_file`, but the resolver tries candidate extensions from a separate list, `EXTENSIONS`, which agrees with it only because it was written to. Found in `dp-c2mg5-g` ([working document, *Which files are source files*](project-outcomes-investigation.md#which-files-are-source-files)). This investigation establishes how eligibility is defined and whether discovery and resolution can disagree.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 6 | Investigate how source-file eligibility is defined | dp-tn3wv | Ready | none |

### 6 Investigate how source-file eligibility is defined (dp-tn3wv)
- **Outcome:** how source-file eligibility is defined today, which component owns each part and why, whether discovery and resolution can disagree about a file, and what a disagreement would cause. A change is proposed only if the investigation finds a reason for one; no shared definition is assumed in advance.
- **References:** [`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports) (the supported extensions) and [*Resolution*](doc.design.md#resolution) (the order candidates are tried in); [`doc.architecture.md`, *Edges and resolution*](doc.architecture.md#edges-and-resolution), which explains why `EXTENSIONS` is shared with `classify_specifier`.
- **To investigate:**
  - the definitions and the role of each: `is_source_file` (`src/dependencies/parse_dependencies.rs`, from `oxc_span`'s `SourceType::from_path`), which the walk uses to choose the files it reads and resolution uses to drop targets that aren't source files; `EXTENSIONS` and `EXTENSION_ALIASES`, the resolver's candidates; and `KNOWN_NON_SOURCE_EXTENSIONS`, which decides which unresolved imports are ignored;
  - what happens when one of them changes and the others don't, for example when an `oxc_span` upgrade changes the extensions it accepts;
  - other ways discovery and resolution can disagree about a file: file names that aren't valid UTF-8, and a path spelled differently on a case-insensitive filesystem, where a resolved target might not match the walk's node. Case-insensitive filesystems weren't tested in `dp-c2mg5-g`, and only `linux-x64` is supported today.

## 7. Parser errors and recovered syntax (dp-8qgpe)

A file with syntax errors is analysed from what the parser recovered, and the errors are neither reported nor logged ([`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports)). This investigation establishes what that means today and what behaviour is appropriate.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 7 | Investigate how parser errors should be handled | dp-8qgpe | Ready | none |

### 7 Investigate how parser errors should be handled (dp-8qgpe)
- **Outcome:** what syntax errors do to the analysis today, what each alternative would mean, and a decision on what behaviour is appropriate. That may differ between consumers, and may be today's behaviour. Nothing is implemented ahead of that decision.
- **References:**
  - [`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports);
  - [`CLAUDE.md`, *Rust conventions*](../CLAUDE.md#rust-conventions): how the project treats a problem with one file;
  - [`doc.architecture.md`, *The graph invariant*](doc.architecture.md#the-graph-invariant): how a file that can't be read is kept in the graph.
- **To investigate:**
  - **Current behaviour:** what oxc's `ParserReturn` reports (`errors`, `panicked`), and what program it yields for recoverable and for fatal errors; how `parse_dependencies` uses the recovered statements, which it does without reading `errors`; and what that means for the edges, verdicts and warnings of a file with syntax errors.
  - **Intent:** whether the silence is deliberate, and what it protects. For example, the LSP analyses saved documents, which may be mid-edit.
  - **Possibilities to compare, none preferred:** remaining silent, logging, a warning or diagnostic, treating the file like one that can't be read, and any other the investigation finds.
  - **Partial data:** whether the parser's recovered statements are useful, trustworthy data alongside its errors. The shared outcome model (`dp-c2mg5-a`) builds on the answer.
  - **What belongs to depend:** which diagnostics are depend's and which TypeScript already reports. In the editor, TypeScript reports syntax errors itself, and the LSP shouldn't duplicate them unnecessarily.
  - **Consequences of each for each consumer:** the CLI's output and exit codes, the LSP's diagnostics while editing, and the API, where a new field or kind would be a contract change. The consumers need not report parser errors at all, nor handle them the same way.

## 8. LSP diagnostics when files are created, renamed or deleted (dp-qyrpv)

The language server analyses only the document that is opened or saved ([`doc.design.md`, *lsp*](doc.design.md#lsp)), so a change to one file can leave other files' diagnostics out of date. This investigation establishes the current behaviour and what would be appropriate.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 8 | Investigate how diagnostics respond to file changes | dp-qyrpv | Ready | none |

### 8 Investigate how diagnostics respond to file changes (dp-qyrpv)
- **Outcome:** the current behaviour established; a decision on whether it is intended; and, if it isn't, what refresh behaviour is appropriate, broken into work. No strategy is chosen in advance.
- **References:**
  - [`doc.design.md`, *lsp*](doc.design.md#lsp): only opened or saved documents are analysed, and `depend.json` is read once, at startup;
  - [`doc.architecture.md`, *How the analysis pipeline works*](doc.architecture.md#how-the-analysis-pipeline-works): the single-document path;
  - [`CLAUDE.md`, *Extension boundary*](../CLAUDE.md#extension-boundary).
- **To investigate:**
  - **The cases,** starting from what the code suggests: diagnostics are published only for the document that was opened or saved, so after `missing.ts` is created, the `undefined-dependency-namespace` violation on `./missing` in `b.ts` stays until `b.ts` is opened or saved. Deleting and renaming a file are the other cases. The server handles no `didClose`.
  - what the client and the server would need to exchange, and what that means for the extension boundary;
  - how this relates to the idea *The LSP reloading `depend.json`* ([`future-ideas.md`](future-ideas.md#smaller-ideas)), which concerns a different trigger.

## 9. Differences between whole-project and single-document analysis (dp-2rwdz)

The CLI and the language server's startup analyse a whole project's graph. When a document is opened or saved, the language server analyses that document alone. The two share one resolution path, but they don't always analyse the same files: `dp-c2mg5-g` found files that have no findings in the CLI and do once opened in the editor ([working document, *The whole-project and single-document paths*](project-outcomes-investigation.md#the-whole-project-and-single-document-paths)). Today's behaviour is acceptable for now, and this investigation doesn't commit to changing it.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 9 | Investigate the differences between whole-project and single-document analysis | dp-2rwdz | Ready | none |

### 9 Investigate the differences between whole-project and single-document analysis (dp-2rwdz)
- **Outcome:** what differences exist between the two paths, why each exists, and whether each is acceptable. A difference found unacceptable becomes work of its own; nothing is redesigned in this ticket.
- **References:**
  - [`doc.architecture.md`, *How the analysis pipeline works*](doc.architecture.md#how-the-analysis-pipeline-works) and [*The graph invariant*](doc.architecture.md#the-graph-invariant);
  - [`CLAUDE.md`, *One analysis path for the CLI and the LSP*](../CLAUDE.md#critical-reminders);
  - [`doc.design.md`, *lsp*](doc.design.md#lsp).
- **To investigate:**
  - **the differences found so far,** as a starting point: a file the walk missed, or couldn't decode as UTF-8, has no findings in the CLI or at the language server's startup, and its own findings once opened; the single-document path never walks, so it has none of the records of unprocessed paths that `dp-c2mg5-f` agreed to keep; both resolve against the disk, so unsaved changes to other files aren't seen; and a document that isn't on disk is still analysed;
  - whether there are others, and why each exists;
  - whether `doc.architecture.md`'s statement that the two paths "agree only because of" the graph invariant describes how far they agree: it holds for how targets are classified, not for which files are analysed;
  - how this relates to `dp-qyrpv`, which concerns when diagnostics are refreshed, and to `dp-c2mg5-d`, which decides how the language server presents outcomes.

## 10. One set of terms for declarations and patterns (dp-5ptvp)

The configuration's `{ "namespace": …, "patterns": […] }` entry is a *declaration* in `doc.design.md` and in Rust (`NamespaceDeclaration`), but its generated TypeScript type is `NamespacePattern`. In the planned editing vocabulary a *pattern* is one glob text, the unit of a classification (`dp-bgvur`). This investigation proposes one set of terms across every surface.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 10 | Investigate one set of terms for declarations and patterns | dp-5ptvp | Ready | none |

### 10 Investigate one set of terms for declarations and patterns (dp-5ptvp)
- **Outcome:** a proposal for the terms for a declaration and for one glob pattern, across Rust, the generated API types, the documents and the frontend, with the consequences of each change. Nothing is renamed in this ticket. A rename it recommends becomes work of its own, decided for every surface at once ([`CLAUDE.md`, *One vocabulary across surfaces*](../CLAUDE.md#working-rules)).
- **References:** [`doc.design.md`, *Terms on each surface*](doc.design.md#terms-on-each-surface) and [*Classifications and precedence*](doc.design.md#classifications-and-precedence-dp-bgvur); [`doc.config-server-api.md`, *The generated TypeScript types*](doc.config-server-api.md#the-generated-typescript-types).
- **To investigate:**
  - **Where the terms differ:**
    - Rust: `NamespaceDeclaration`, and `ProjectReport.folder_patterns`, which holds declarations;
    - the generated TypeScript: `NamespacePattern`, the element type of `DependConfig.folders` and `files`;
    - the documents, the frontend and the editor plan;
    - whether *Terms on each surface* should record the outcome.
  - **What a rename costs:**
    - a renamed generated type changes the contract's TypeScript types but not the JSON, unless serde names change;
    - ts-rs doesn't delete old files;
    - the frontend's imports.
  - **Timing:** whether to settle it before `dp-ypuyg-g` exposes classifications, which are identified by pattern text, through the API.
