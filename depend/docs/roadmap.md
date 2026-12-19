# depend: roadmap

This is depend's backlog of unfinished work that the project intends to implement: what will be built, in what order, how ready each piece is, and what depends on what. You can work through it in order, or take a single ticket and find enough here to investigate it and write a plan.

It covers everything except the frontend's own implementation: Rust, the CLI, the language server and the VS Code extension, the config server's backend and HTTP API, and work that cuts across them. The frontend's implementation work is in the [frontend roadmap](../depend-frontend/docs/roadmap.md). A feature that needs both is split along that boundary: the waiting ticket says *Needs* with the other ticket's id, and the other ticket says *Needed by* with the id of the waiting one. Which side defines what is a working rule ([`CLAUDE.md`, *The frontend states its needs*](../CLAUDE.md#working-rules)).

## How this roadmap works

The conventions are the workspace's, in [`.claude/docs/roadmaps.md`](../../.claude/docs/roadmaps.md), except where [*Exceptions to the shared conventions*](#exceptions-to-the-shared-conventions) says otherwise. In short:

- **Ids are permanent.** Every ticket has an id, such as `dp-ypuyg-b`, which never changes and is never reused. References from anywhere, including *Depends on*, *Needs* and *Needed by*, use ids. The labels (`2`, `2.b`) only organise this document, and may change when it is reorganised.
- **The id format is depend's, for the whole project:** `dp-` followed by five characters from `23456789abcdefghjkmnpqrstuvwxyz` (no `0`, `o`, `1`, `l` or `i`). A step that is traced on its own has its feature's id plus a letter. The same namespace covers this roadmap, the frontend's, and the decisions that need an id. Before assigning an id, check that it is unused: search the repository and `git log --all -S'<id>'`.
- **Ready means "investigate and plan", never "implement".** A ticket is implemented only after its plan has been reviewed and approved ([*What the statuses mean*](#what-the-statuses-mean)).
- **Completed tickets leave.** Their lasting outcomes go to the documents that own them, and their ids are removed from every *Depends on*. `write-doc` marks a completed ticket Done, and `/explore` then deletes it ([*Completing and deleting a ticket*](#completing-and-deleting-a-ticket)).

## Exceptions to the shared conventions

*Transitional: this section goes once both roadmaps have been migrated.*

This roadmap and the [frontend's](../depend-frontend/docs/roadmap.md) were written before the workspace's current conventions, and follow an earlier status model. They keep it until a coordinated migration switches their status values, their tickets and their conventions together. Exploring a ticket never migrates anything early.

Until then, this section replaces the shared conventions wherever the two differ, in the workspace's rules, documents and skills alike. Where it says nothing, they apply. It also overrides a ticket's entry, or another of depend's documents, that still says a new decision will be recorded as **Planned**.

### What the statuses mean

- **Ready:** there is enough information to begin a meaningful investigation and produce a concrete proposal: an implementation plan or, for a ticket whose purpose is a decision, a decision proposal. It is never approval for implementation.
- **Needs decisions:** missing information, or an unresolved prerequisite decision, prevents that. The ticket says what is missing.
- **Blocked:** an external dependency, or a prerequisite that has to exist first, prevents progress. The ticket names it.
- **Done:** the work is implemented and documented, and the ticket can be deleted from the roadmap. This is the only status taken from the shared workflow.

Existing status values aren't translated or updated, whatever happens to the ticket, except that `write-doc` sets Done when it completes one. Don't ask the user how to translate between the two models.

A new ticket gets the status whose meaning above fits it. One that `write-doc` adds for a mismatch between the code and a document is Needs decisions, names what is missing, and is never Ready.

### Tickets and their documents

- **Tickets and working documents stay as they are.** Their fields aren't converted, and content isn't moved out of them. A ticket's existing proposals, and a working document's section about it, are linked from its exploration document and reused, never copied or moved.
- **A ticket's state can be in several places:** its folder, the proposals in its own entry, **Planned** notes (search for its id), or a working document it links. Feature `dp-c2mg5`'s is in [`project-outcomes-investigation.md`](project-outcomes-investigation.md). Resume from what is recorded there, whatever the ticket's status says.
- **A ticket's folder** is created in `docs/implementation-spec/`, as for any ticket, and its documents are linked from the ticket's entry with a **Spec:** line. That line is the only addition to the entry before readiness.
- **An agreed division** is recorded in the ticket's exploration document. Adding the children to the roadmap is left to the migration.

### Decisions

- **New decisions** go to the ticket's exploration document, also when one changes what a **Planned** note says. The note is then changed only to link to that decision. Nothing new is marked **Planned**.
- **Existing Planned notes stay** in the authoritative documents until the migration moves them. One counts as an agreed decision, and is referred to where it stands. It doesn't describe what the code does. For unbuilt content without that label, ask. Don't move or relabel either as a side effect of other work. When its work is implemented, the note becomes current text.
- **A decision is available** to other tickets when it is **Agreed** in an exploration document, or recorded in an existing **Planned** note, and nothing blocks its ticket: no unresolved dependency and no **Blocked by** line. The ticket's status isn't used for this.
- **A decision ticket isn't explored** until the migration, because its status can't show how far the decision has come. Say so, and propose the migration.

### From exploration to implementation

- **Handing over to `explore-to-spec`,** and writing specs, requires an approved exploration document and that nothing blocks the ticket: no unresolved dependency and no **Blocked by** line. The ticket's status isn't used for this. A ticket that already has the marker below needs no more specification.
- **Readiness is a marker.** When a ticket meets every condition in the shared [*When a ticket is Ready*](../../.claude/docs/roadmaps.md#when-a-ticket-is-ready), its status stays as it is, and `implementation-ready, agreed` is added beside its **Spec:** line. The marker, not the status, means what Ready means in the shared conventions:
  - the user and Claude have agreed;
  - the specs are the approved implementation plan, so no other plan is written;
  - it is approval for implementation, not an instruction to start automatically.
- **A ticket that is blocked** gets no marker until it's unblocked and checked again.
- **Reopening a marked ticket's intent** removes the marker, and the status stays as it is.

### Completing and deleting a ticket

**Completing.** The work is implemented once every spec is built, or the outcome in its entry if it has no specs, and the checks pass. No status shows this, so the ticket keeps the status it had, but from then on dependencies on it are resolved. `write-doc` then documents its lasting outcome, deletes its folder, if it has one, with the **Spec:** line, and marks the ticket Done. It doesn't remove the ticket.

**Deleting.** Only `/explore` deletes tickets:

- **Done:** `/explore` deletes it, because completed tickets don't stay on depend's roadmaps. It may propose this itself, and does it once the user agrees. It removes the row, the entry and the ticket's id from every *Depends on* and *Needs*, and re-evaluates the tickets that depended on it. A feature goes with its last ticket.
- **Implemented but not Done:** `/explore` never deletes the ticket or its folder, even when explicitly asked. It explains this and directs the user to `write-doc`.
- **Not implemented, or only partly:** `/explore` deletes it only when the user explicitly asks.

For a ticket that isn't Done, `/explore` checks its specs and the code first. If it can't tell whether the work is implemented, it doesn't delete the ticket. The shared [conditions for deleting a folder](../../.claude/rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder) apply unchanged.

Where the shared guidance decides by whether a ticket is waiting for its documentation, depend decides by whether its work is implemented.

## What this roadmap owns

It owns which work is planned, its order, each ticket's status and its dependencies, and each ticket's open decisions: the options, and any proposal made so far, marked **Proposed**. A proposal isn't a decision: a new decision is recorded in the ticket's exploration document until it's built, and then in the document that owns its subject ([*Decisions*](#decisions)). The roadmap doesn't hold the definitions the work rests on. Tickets link to them:

| What | Where it lives |
|---|---|
| Behaviour: `depend.json`, analysis, commands, including behaviour agreed earlier that isn't built yet, marked **Planned** | [`doc.design.md`](doc.design.md) |
| The HTTP contract of `config-server` | [`doc.config-server-api.md`](doc.config-server-api.md) |
| How the code is organised and why | [`doc.architecture.md`](doc.architecture.md) |
| Ideas nobody has committed to | [`future-ideas.md`](future-ideas.md) |
| Feature `dp-c2mg5`'s implementation plan, each step's agreed decisions, proposals and open questions, and the stage investigations behind them | [`project-outcomes-investigation.md`](project-outcomes-investigation.md), a working document |

## 1. Consistent project outcomes across the CLI, the LSP and the API (dp-c2mg5)

Every interface now checks a project's configuration in the same way ([`doc.design.md`, *Configuration Validity*](doc.design.md#configuration-validity)), and `project/` keeps the configuration's and the source tree's results independently ([`doc.architecture.md`, *How a project's results are composed*](doc.architecture.md#how-a-projects-results-are-composed)). The API reports each result as `ok`, `partial` or `failed`, with typed reasons ([`doc.config-server-api.md`, *Outcomes*](doc.config-server-api.md#outcomes)). But it doesn't yet show what could still be produced when the configuration fails, such as the file tree. In the CLI and the language server, a failure still reaches the user only as a message, and other failures leave no visible trace: a source file that can't be read stays in the graph as a file without imports, and is only logged as a warning, which isn't shown by default. On every surface, imports into a directory that can't be read look unresolved, so they are reported as violations.

This feature gives every entry point one backend meaning for an outcome: a complete result, a partial one where useful results were produced but something couldn't be fully processed, or a failure to produce the required result. A partial result never presents itself as complete, and information that couldn't be produced is never presented as empty. The interfaces may present the same outcome differently, but they share the same domain information. Outcomes are kept apart from the findings of linting: an analysis can succeed with violations, or find none and still be incomplete.

Each stage of the backend was investigated first, and the principles that came out of it are agreed and recorded as **Planned** in [`doc.architecture.md`, *How analysis problems are kept*](doc.architecture.md#how-analysis-problems-are-kept). The steps below build them. Each stage keeps its own problems first, then `project/` composes the stages' results, then the API, the CLI and the language server show them. Resolution comes last, because it turns some of today's violations into unknown results, which must already be visible somewhere when that happens. Each step's purpose, scope, agreed decisions, open questions and completion criteria are in the working document's [*Implementation plan*](project-outcomes-investigation.md#implementation-plan). Parser errors (`dp-8qgpe`) are a feature of their own and not a prerequisite.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 1.f | Return the tree from `/api/analysis` when the configuration can't be used | dp-c2mg5-e | Ready | none |
| 1.g | The CLI and the language server show failures and incomplete results | dp-c2mg5-d | Ready | none |
| 1.h | Decide how resolution tells a missing target from an unknown one | dp-c2mg5-g | Ready | none |
| 1.i | Resolution reports unknown targets | dp-c2mg5-i | Needs decisions | dp-c2mg5-g, dp-c2mg5-d |

### 1.f Return the tree from `/api/analysis` when the configuration can't be used (dp-c2mg5-e)
- **Outcome:** `/api/analysis` returns the project's tree as a `partial` result when its configuration fails: the parts that don't need the configuration, `null` for those that do, and the configuration's failure. The response never implies that there are no violations or that every import is allowed. That the graph never sees the configuration ([`CLAUDE.md`, *Critical reminders*](../CLAUDE.md#critical-reminders)) is what makes it possible.
- **References:** the plan's [*The tree when the configuration can't be used*](project-outcomes-investigation.md#the-tree-when-the-configuration-cant-be-used-dp-c2mg5-e), with what the built outcome semantics already provide; [`doc.config-server-api.md`, *Outcomes*](doc.config-server-api.md#outcomes) and [*`GET /api/analysis`*](doc.config-server-api.md#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics).
- **Open decisions:** exactly which parts are included and which are `null`. **Proposed:** nodes, edges, scope warnings and the source tree's problems included; `fileMemberships`, `folderMemberships`, `violations`, `specifierWarnings` and `allowedPairs` `null`.
- **Needed by:** the frontend's `dp-yc58u-c`.

### 1.g The CLI and the language server show failures and incomplete results (dp-c2mg5-d)
- **Outcome:** `lint` makes failures, problems and warnings visible where they can't be hidden, and fails when the directory it was asked for can't be analysed. The language server reports discovery's problems, each project's limitations and its warnings in its output channel, not as editor diagnostics. The two mean the same thing, presented for their own medium. The language server's report of a configuration failure is already built ([`doc.design.md`, *lsp*](doc.design.md#lsp)).
- **References:** the plan's [*The CLI and the language server show failures and incomplete results*](project-outcomes-investigation.md#the-cli-and-the-language-server-show-failures-and-incomplete-results-dp-c2mg5-d); [`doc.design.md`, *lint*](doc.design.md#lint), [*lsp*](doc.design.md#lsp) and [*Diagnostics Output*](doc.design.md#diagnostics-output); [`CLAUDE.md`, *Extension boundary*](../CLAUDE.md#extension-boundary); discovery's records, in [`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered).
- **Open decisions:** the exit-code policy, recommended after investigating today's behaviour and its practical consequences; which further cases make `lint`'s directory unanalysable rather than partial; where the CLI writes problems; whether the language server's pop-ups stay.

### 1.h Decide how resolution tells a missing target from an unknown one (dp-c2mg5-g)
- **Outcome:** a decision, recorded as **Planned** in [`doc.design.md`](doc.design.md#unresolved-imports): how each resolver outcome is classified as resolved, known missing or unknown; what evidence makes a `NotFound` count as missing; where unknown imports are kept and who owns them; what they keep for debugging and for the frontend; and whether the implementation is staged. It checks what `oxc_resolver` actually exposes against the version in use, building on the investigation rather than repeating it. More kinds of import are separate work (`dp-3mfd8`).
- **References:** the plan's [*Decide how resolution tells missing from unknown*](project-outcomes-investigation.md#decide-how-resolution-tells-missing-from-unknown-dp-c2mg5-g); the investigation's [*Dependency resolution*](project-outcomes-investigation.md#dependency-resolution-dp-c2mg5-g), with its agreed direction, approaches and open questions; [`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports); [`doc.architecture.md`, *Edges and resolution*](doc.architecture.md#edges-and-resolution).
- **Open decisions:** the investigation's open questions 1 to 8. **Proposed:** a dedicated collection for unknown imports, kept apart from the edges as `out_of_scope` is; approach 4 is the candidate for establishing absence.

### 1.i Resolution reports unknown targets (dp-c2mg5-i)
- **Outcome:** an import is reported as an unresolved-import violation only when its target is known to be missing. An import whose target couldn't be established is an unknown result, kept as `dp-c2mg5-g` decides and visible in the API, the CLI and the language server's output channel. It comes after `dp-c2mg5-d`, as after the API's outcomes, which are built ([*Outcomes*](doc.config-server-api.md#outcomes)), because it removes violations that are visible today.
- **References:** the plan's [*Resolution reports unknown targets*](project-outcomes-investigation.md#resolution-reports-unknown-targets-dp-c2mg5-i).
- **Open decisions:** those `dp-c2mg5-g` leaves to the implementation.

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
| 2.d | Validation | dp-ypuyg-d | Needs decisions | dp-ypuyg-a |
| 2.e | The operation request model | dp-ypuyg-e | Needs decisions | dp-ypuyg-a, dp-ypuyg-c, dp-ypuyg-d |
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
  - `dp-e9ryt`, how operations are written into the file: formatting; how Disallow splits a grouped rule; where Classify's edits land among the declarations; whether meaningless mentions (empty or dead declarations, rules with no pairs) are tidied away, including on Rename and Delete; and what happens to a declaration that Classify empties, such as one of `depend init`'s per-file declarations.

    Today, writing a loaded configuration back through `DependConfig` would reformat the file. `write_depend_config` serialises with `serde_json::to_string_pretty`, so the file would get two-space indentation, keys in the struct's order, absent collections as `[]`, and no explicit `"specifierPolicy": "any"`. None of that changes the configuration's meaning. Unknown keys no longer arise: parsing is strict, so a file with one fails to load everywhere and can't be edited ([`doc.design.md`, *Configuration Validity*](doc.design.md#configuration-validity)). So the only open question about what writing does to the file's text is its formatting. The options:
    - **Write `DependConfig` and accept the reformatting:** key order is fixed and formatting normalised. No cost.
    - **Edit as `serde_json::Value`:** key order is kept; formatting is normalised. Operations would navigate JSON by key name, beside the typed struct the rest of the code uses. Key order is kept only because `serde_json`'s `preserve_order` feature is enabled in this build, transitively, by `oxc_resolver` (`cargo tree -e features -i serde_json`). depend doesn't request it, so an `oxc_resolver` update could drop it without any compiler error. Choosing this means deciding whether to declare the feature explicitly.
    - **Format-preserving text edits:** everything is kept. It needs a new dependency or a hand-written JSON span editor: the largest change.
    - **Proposed:** formatting is normalised when the configuration is written. Writing `DependConfig` keeps one typed representation. The normalised formatting is the `to_string_pretty` output that `init` produces. The file's schema doesn't change, but its formatting does on the first write, and an explicit `"specifierPolicy": "any"` is removed.

### 2.d Validation (dp-ypuyg-d)
- **Outcome:** a decided and implemented answer to which operations are refused, and how editing treats a configuration that is already broken.
- **References:**
  - the contract's open question on which files a request may name ([`doc.config-server-api.md`, *Open questions*](doc.config-server-api.md#open-questions)). `project::owns_path` ignores `--exclude` names;
  - the contract's [*Errors*](doc.config-server-api.md#errors): an invalid body is already a `400`.
- **Open decisions:** `dp-u8eqp`, covering the following. Its proposals were first written for operations on positions; those about globs, duplicates and empty names still apply. This ticket decides the behaviour: what is refused, why, and what a refusal names. The status codes in its proposals are provisional: how a refusal is represented over HTTP, its status code included, is `dp-ypuyg-e`'s, following the API's outcome semantics ([`doc.config-server-api.md`, *Outcomes*](doc.config-server-api.md#outcomes)).
  - invalid globs. **Proposed:** the patterns a request introduces or changes must compile with the same `Glob::new` the analysis uses, or the request is a `422` naming the pattern. Patterns elsewhere in the file aren't rechecked, so the API can still repair a file that has a bad pattern somewhere else. The check belongs in `namespaces/`, which owns glob compilation;
  - empty or whitespace names. **Proposed:** an empty namespace name is refused with a `422`: it is almost certainly a mistake, and nothing can usefully refer to it. This is stricter than the loader, so it needs approval;
  - duplicate names, declarations, patterns and rules. **Proposed:** they are allowed. The format allows them, and duplicate names are meaningful;
  - pairs that name namespaces with no classifications. **Proposed,** for operations on positions, so it may not carry over: undefined namespaces in rules are allowed, as in the format, because a misspelt name already shows up as violations;
  - which paths may be subjects;
  - a `depend.json` that is already invalid: what can be edited, what is refused, and whether an edit may leave unrelated problems that were already there. A configuration loads whole or fails: one with an invalid pattern anywhere, or any other failure, has no usable meaning ([`doc.design.md`, *Configuration Validity*](doc.design.md#configuration-validity)). To investigate:
    - whether a refusal caused by the configuration's state is a different kind of refusal from one caused by the request;
    - whether the contract's planned `422`, which reads "the resulting config would be invalid" ([*Future mutations*](doc.config-server-api.md#future-mutations-how-writes-will-work)), describes the editing semantics this ticket arrives at.

### 2.e The operation request model (dp-ypuyg-e)
- **Outcome:** one request model that every operation uses, decided and specified in the contract: the routing style, request and response formats, status codes, how "succeeded without change" is reported, and batches. The test clients can send request bodies. A malformed body is the contract's JSON `400`, not axum's plain-text `415` or `422`, so a handler takes its body as `Result<Json<…>, JsonRejection>`, as queries are taken today. Each operation's own route comes with the ticket that builds it, in this model.
- **References:** [`doc.config-server-api.md`, *Future mutations*](doc.config-server-api.md#future-mutations-how-writes-will-work), and [*Project ids*](doc.config-server-api.md#project-ids): projects are named by `?project=<id>`, never in a path segment; [`doc.architecture.md`, *Adding an API endpoint*](doc.architecture.md#adding-an-api-endpoint): handlers only adapt domain functions; the API's outcome semantics ([`doc.config-server-api.md`, *Outcomes*](doc.config-server-api.md#outcomes)), which the status codes and every other part of a mutation's response follow.
- **Open decisions:**
  - `dp-jc2vb`, the shape of requests and responses: routes, methods, request and response formats, status codes, how "succeeded without change" is reported, and batches, which rewiring (a Disallow and an Allow applied together) and a form row need. The inputs so far:
    - **The routing style** (an open question in the contract, [*Open questions*](doc.config-server-api.md#open-questions)): resources per kind of meaning (for example classifications, pairs and namespaces) keep HTTP methods as a signal of intent. One operations endpoint (`POST` with `{ "op": … }` or a list of them) makes batches trivial and gives one place for any version check, but makes every request look the same in logs and tools, and moves the whole request vocabulary into a tagged JSON union.
    - **The slot in a request:** in the route, as the file shows `folders` and `files` as separate keys, or a field of the body;
  - **Refusals:** how each refusal that `dp-ypuyg-d` decides is represented over HTTP, its status code included, following the API's outcome semantics. Among them are refusals caused by the configuration's state, as distinct from those caused by the request;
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
  - **Partial data:** whether the parser's recovered statements are useful, trustworthy data alongside its errors. If syntax errors are to be recorded, they join the source tree's problems ([`doc.architecture.md`, *The source tree's problems*](doc.architecture.md#the-source-trees-problems)), following the principles in [`doc.architecture.md`, *How analysis problems are kept*](doc.architecture.md#how-analysis-problems-are-kept). This ticket isn't a prerequisite of `dp-c2mg5`.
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
  - **the differences found so far,** as a starting point: a file the walk missed, or couldn't decode as UTF-8, has no findings in the CLI or at the language server's startup, and its own findings once opened; the single-document path never walks, so it has none of the source tree's records of unprocessed paths ([`doc.architecture.md`, *The source tree's problems*](doc.architecture.md#the-source-trees-problems)); both resolve against the disk, so unsaved changes to other files aren't seen; and a document that isn't on disk is still analysed;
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
    - Rust: `NamespaceDeclaration`, the type of `DependConfig.folders` and `files`;
    - the generated TypeScript: `NamespacePattern`, the element type of `DependConfig.folders` and `files`;
    - the documents, the frontend and the editor plan;
    - whether *Terms on each surface* should record the outcome.
  - **What a rename costs:**
    - a renamed generated type changes the contract's TypeScript types but not the JSON, unless serde names change;
    - ts-rs doesn't delete old files;
    - the frontend's imports.
  - **Timing:** whether to settle it before `dp-ypuyg-g` exposes classifications, which are identified by pattern text, through the API.
