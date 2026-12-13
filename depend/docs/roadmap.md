# depend: roadmap

This is depend's backlog of unfinished work that the project intends to implement: what will be built, in what order, how ready each piece is, and what depends on what. You can work through it in order, or take a single ticket and find enough here to investigate it and write a plan.

It covers everything except the frontend's own implementation: Rust, the CLI, the language server and the VS Code extension, the config server's backend and HTTP API, and work that cuts across them. The frontend's implementation work is in the [frontend roadmap](../depend-frontend/docs/roadmap.md). A feature that needs both is split along that boundary: the frontend ticket says *Needs* with the id of the ticket here, and the ticket here says *Needed by* with the frontend ticket's id.

## How this roadmap works

The conventions are the workspace's, in the `project-docs` skill ([`roadmaps.md`](../../.claude/skills/project-docs/references/roadmaps.md)). In short:

- **Ids are permanent.** Every ticket has an id, such as `dp-ypuyg-b`, which never changes and is never reused. References from anywhere, including *Depends on*, *Needs* and *Needed by*, use ids. The labels (`2`, `2.b`) only organise this document, and may change when it is reorganised.
- **The id format is depend's, for the whole project:** `dp-` followed by five characters from `23456789abcdefghjkmnpqrstuvwxyz` (no `0`, `o`, `1`, `l` or `i`). A step that is traced on its own has its feature's id plus a letter. The same namespace covers this roadmap, the frontend's, and the decisions that need an id. Before assigning an id, check that it is unused: search the repository and `git log --all -S'<id>'`.
- **Ready means "investigate and plan", never "implement".** A ticket is implemented only after its plan has been reviewed and approved.
- **Completed tickets leave.** Their lasting outcomes go to the documents that own them, and their ids are removed from every *Depends on*.

## What this roadmap owns

It owns which work is planned, its order, each ticket's status and its dependencies. It doesn't hold the definitions the work rests on. Tickets link to them:

| What | Where it lives |
|---|---|
| Behaviour: `depend.json`, analysis, commands, including agreed behaviour that isn't built yet, marked **Planned** | [`design.md`](design.md) |
| The HTTP contract of `config-server` | [`config-server-api.md`](config-server-api.md) |
| How the code is organised and why | [`architecture.md`](architecture.md) |
| The open decisions about editing `depend.json` through the API | [`config-server-mutation-design.md`](config-server-mutation-design.md), a working document |
| Ideas nobody has committed to | [`future-ideas.md`](future-ideas.md) |

## 1. One meaning for configuration failures (dp-c2mg5)

Configuration validity is split in two today. **Invalid JSON** fails when `depend.json` is parsed, and **an invalid glob** fails later, during namespace resolution. So the interfaces classify the same problem differently: the language server calls the first a configuration error and the second an analysis error, the CLI doesn't distinguish them, and `/api/config` succeeds where `/api/analysis` fails. Every failure reaches the interfaces as an untyped message.

This feature gives "when is a configuration usable" one backend definition, which each interface presents in its own way. That also makes a broken configuration repairable once editing exists.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 1.a | One classification of configuration states for the CLI, the LSP and the API | dp-c2mg5 | Ready | none |

### 1.a One classification of configuration states for the CLI, the LSP and the API (dp-c2mg5)
- **Outcome:** one backend function decides each project's configuration state. The CLI, the LSP and the API present the same states, and an API failure is typed, so it can name an invalid pattern by slot, namespace and pattern text.
- **References:**
  - [`design.md`, *lsp*](design.md#lsp) and [*lint*](design.md#lint) for how failures are reported today;
  - [`config-server-api.md`, *Project failures*](config-server-api.md#project-failures);
  - how each interface classifies a failure today, in [`design.md`, *Commands*](design.md#commands) (*Configuration errors*);
  - the deduction that a typed failure could make a configuration repairable, in the mutation design's [*Validation*](config-server-mutation-design.md#d8-validation).
- **Open decisions,** for the plan to propose:
  - whether to unify failure semantics in three proposed states: **unparseable** (no configuration exists, and only a text editor can repair it), **parsed but invalid** (today that means invalid patterns, each identified) and **valid**;
  - how each interface presents each state;
  - accepting the contract changes that follow: the LSP's messages and their timing, the API's failure shape and the CLI's messages ([`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules), *Contracts are explicit*).
- **Needed by:** the frontend's `dp-yc58u`, which shows the states in the workspace.

## 2. Configuration editing API (dp-ypuyg)

This feature lets the config server change `depend.json` through operations that express intent, never by receiving a rewritten file.

- **Already settled:** the conventions for writes ([`config-server-api.md`, *Future mutations*](config-server-api.md#future-mutations-how-writes-will-work)), that operations act on meaning (`dp-r8m85`), and what each operation does, specified as **Planned** in [`design.md`, *Editing the configuration*](design.md#editing-the-configuration).
- **Still open:** the decisions in the [mutation design](config-server-mutation-design.md#the-open-decisions), each named by id in the ticket that decides it.

The first version's scope comes first, so that the write-path decisions only have to be made for what is in scope. Auth doesn't depend on the scope. Safe writing, validation and the request model are foundations that both kinds of operation share. The relationship operations and the classification and namespace operations don't depend on each other: which comes first is decided in `dp-ypuyg-a`.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 2.a | Decide the first version's operations and their order | dp-ypuyg-a | Ready | none |
| 2.b | Auth: a per-launch token and a `Host` check | dp-ypuyg-b | Ready | none |
| 2.c | Safe writing | dp-ypuyg-c | Needs decisions | dp-ypuyg-a |
| 2.d | Validation | dp-ypuyg-d | Needs decisions | dp-ypuyg-a, dp-c2mg5 |
| 2.e | The operation request model | dp-ypuyg-e | Needs decisions | dp-ypuyg-a, dp-ypuyg-c, dp-ypuyg-d |
| 2.f | Relationship operations | dp-ypuyg-f | Needs decisions | dp-ypuyg-b, dp-ypuyg-e |
| 2.g | Classification and namespace operations | dp-ypuyg-g | Needs decisions | dp-ypuyg-b, dp-ypuyg-e |

### 2.a Decide the first version's operations and their order (dp-ypuyg-a)
- **Outcome:** the operations part of the first version's scope (`dp-ekyne`) decided and recorded in the mutation design: which operations the first version includes, and whether the relationship operations (`dp-ypuyg-f`) or the classification and namespace operations (`dp-ypuyg-g`) come first. It fixes how much of `dp-ypuyg-c` to `dp-ypuyg-g` has to be decided now.
- **Open decisions:**
  - **The first operations:** relationships only (Allow, Disallow), or classifications and namespaces too. The editor plan proposes relationships first, because they are idempotent and exactly undoable, while classification operations involve precedence.
  - **The operation that builds the write path first:** the specifier policy ([mutation design, *A candidate first operation*](config-server-mutation-design.md#a-candidate-first-operation-the-specifier-policy)) or Allow and Disallow. `design.md` doesn't define a specifier-policy operation, so choosing it also means specifying one.
  - **LSP staleness:** whether it's acceptable in the first version that the language server keeps a stale configuration after an edit through the API ([`design.md`, *lsp*](design.md#lsp)).
  - **Precedence:** whether the first version offers precedence editing, or a form that lists classifications in order. Either one brings levels into the API (`dp-ypuyg-g`).
  - Which editors the first version has is decided with it, in the frontend's `dp-9skgj`.
- **References:**
  - [`design.md`, *Editing the configuration*](design.md#editing-the-configuration);
  - the mutation design's [*The first version's scope*](config-server-mutation-design.md#d11-the-first-versions-scope);
  - the editor plan's [*Editing the configuration*](../depend-frontend/docs/architecture-editor-plan.md#editing-the-configuration).

### 2.b Auth: a per-launch token and a `Host` check (dp-ypuyg-b)
- **Outcome:** requests to `/api` carry a per-launch token, and requests with a `Host` that isn't `127.0.0.1:<port>` or `localhost:<port>` are rejected. Then write endpoints may exist ([`CLAUDE.md`, *No write before auth*](../CLAUDE.md#critical-reminders); the contract's `401`/`403` in [*Future mutations*](config-server-api.md#future-mutations-how-writes-will-work)). The test clients can send headers.
- **References:** the proposal in the mutation design's [*Auth*](config-server-mutation-design.md#auth-a-per-launch-token-and-a-host-check).
- **Open decisions,** for the plan to propose:
  - **How the token is generated:** a new `getrandom` dependency, or reading `/dev/urandom`.
  - **The readiness line:** whether it includes `#token=…`. That line is a contract ([`design.md`, *config-server*](design.md#config-server)).
  - **Reads:** whether `GET` requests need the token too. If they do, every frontend API client changes.
  - **The Vite dev server** (`just dev-frontend`): how it gets the token.
- **Needed by:** the frontend's `dp-v5bvm-a` and `dp-v5bvm-b`, whose writes send the token.

### 2.c Safe writing (dp-ypuyg-c)
- **Outcome:** `depend.json` is written safely: an overwrite writer in `config/` that serialises first, writes a temporary file and renames it over the original, with writes serialised in the server. `write_depend_config` stays as it is, so `init` can never overwrite a configuration.
- **References:** the mutation design's [*Staleness and concurrency*](config-server-mutation-design.md#d6-staleness-and-concurrency) and [*How operations are written into the file*](config-server-mutation-design.md#d7-how-operations-are-written-into-the-file).
- **Open decisions,** as far as `dp-ypuyg-a`'s scope needs them:
  - `dp-9cpfh`: whether a version guard is still needed now that operations name content;
  - `dp-e9ryt`: unknown keys and formatting, how Disallow splits a grouped rule, where Classify's edits land, and whether meaningless mentions are tidied away.

### 2.d Validation (dp-ypuyg-d)
- **Outcome:** a decided and implemented answer to which operations are refused, and how editing treats a configuration that is already broken.
- **References:**
  - the mutation design's [*Validation*](config-server-mutation-design.md#d8-validation);
  - the contract's open question on which file paths a request may name ([`config-server-api.md`, *Open questions*](config-server-api.md#open-questions)). `project::owns_path` ignores `--exclude` names.
- **Open decisions:** `dp-u8eqp`, covering:
  - invalid globs;
  - empty or whitespace names;
  - pairs that name namespaces with no classifications;
  - which paths may be subjects;
  - a `depend.json` that is already invalid, and its status code. Today the contract's `422` reads "the resulting config would be invalid". The configuration states come from `dp-c2mg5`.

### 2.e The operation request model (dp-ypuyg-e)
- **Outcome:** one request model that every operation uses, decided and specified in the contract: the routing style, request and response formats, status codes, how "succeeded without change" is reported, and batches. The test clients can send request bodies. Each operation's own route comes with the ticket that builds it, in this model.
- **References:** the mutation design's [*The shape of requests and responses*](config-server-mutation-design.md#d9-the-shape-of-requests-and-responses); [`config-server-api.md`, *Future mutations*](config-server-api.md#future-mutations-how-writes-will-work); [`architecture.md`, *Adding an API endpoint*](architecture.md#adding-an-api-endpoint).
- **Open decisions:**
  - `dp-jc2vb`;
  - **Node id or path in requests.** The contract says a file in a request is a path. The `api_router` doc comment says clients never send filesystem paths, and the contract's own conventions say requests use the ids that queries returned;
  - **Mutation responses:** whether one should ever carry query data. Today the contract says no.

### 2.f Relationship operations (dp-ypuyg-f)
- **Outcome:** Allow and Disallow (`dp-3mdq3`) work over HTTP, behind `dp-ypuyg-b`'s auth and in `dp-ypuyg-e`'s request model, with rewiring as a batch. The frontend refetches the authoritative result after each one. The operations act on the allowed pairs through `violations::allowed_pairs`, the one definition of what the rules permit, and are specified in the contract when they are built.
- **References:** [`design.md`, *Allowed-pair operations*](design.md#allowed-pair-operations-dp-3mdq3); [`architecture.md`, *Rules and violations*](architecture.md#rules-and-violations).
- **Needed by:** the frontend's `dp-v5bvm-a`.

### 2.g Classification and namespace operations (dp-ypuyg-g)
- **Outcome:** Classify, Unclassify, Replace pattern text and Move level (`dp-2vgaw`), and Rename and Delete (`dp-dk9hd`), work over HTTP, behind `dp-ypuyg-b`'s auth and in `dp-ypuyg-e`'s request model, together with what a client reads in order to use them. They work on each slot's levels and on the names in use, computed in the backend. A path subject is turned into patterns the way `depend init` writes them, by reusing its function, not copying it.
- **References:** [`design.md`, *Levels*](design.md#levels), [*Classification operations*](design.md#classification-operations-dp-2vgaw) and [*Namespace operations*](design.md#namespace-operations-dp-dk9hd); the mutation design's [*What a client reads in order to edit*](config-server-mutation-design.md#d5-what-a-client-reads-in-order-to-edit) and [*Directory patterns that already disagree*](config-server-mutation-design.md#d3s-open-detail-directory-patterns-that-already-disagree).
- **Open decisions:**
  - `dp-hzcam`, what a client reads:
    - **provenance**, which a client needs before it can offer Unclassify honestly. Today `last_match` finds the winning declaration and discards it;
    - **the names in use**, exposed only if a client has to pick an existing namespace from a list;
    - **ordered levels**, exposed only if `dp-ypuyg-a` puts precedence editing or an ordered form in scope;
  - `dp-2vgaw`'s open detail: what Classify does with a directory whose `D` and `D/**` already disagree.
- **Needed by:** the frontend's `dp-v5bvm-b`.

## 3. Global installation and distribution (dp-2u5n7)

The goal is a `depend` that can be installed once and run from any project directory, as in `depend init`, `depend lint` and `depend config`, without the depend repository or `cargo run`. Today there is a distribution for VS Code and a local one ([`architecture.md`, *Build and packaging*](architecture.md#build-and-packaging)), but no way to install `depend` on its own.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 3.a | A location-independent path to `recurse` | dp-2u5n7-a | Ready | none |
| 3.b | How an installed `config` finds its frontend | dp-2u5n7-b | Ready | none |
| 3.c | How depend is installed | dp-2u5n7-c | Needs decisions | dp-2u5n7-a, dp-2u5n7-b |

### 3.a A location-independent path to `recurse` (dp-2u5n7-a)
- **Outcome:** `Cargo.toml` refers to `recurse` by a path that doesn't depend on the name of the folder the repository is checked out into. Today the path is `../../dev/rust-libs/recurse`. It resolves only when the repository sits in a folder named `dev`, which a Cargo Git checkout doesn't.
- **References:**
  - `Cargo.toml`;
  - [`architecture.md`, *How projects are discovered*](architecture.md#how-projects-are-discovered): `recurse` is a local crate.

### 3.b How an installed `config` finds its frontend (dp-2u5n7-b)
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
  - it changes the frontend lookup and the "no frontend" behaviour, specified in `design.md` and in [`config-server-api.md`, *Routes outside `/api`*](config-server-api.md#routes-outside-api-serving-the-frontend).

### 3.c How depend is installed (dp-2u5n7-c)
- **Outcome:** a documented installation channel: `cargo install` from a checkout or from Git, or a published crate.
- **References:** [`architecture.md`, *Build and packaging*](architecture.md#build-and-packaging).
- **Open decisions:** which channel. Publishing to crates.io would also need `recurse` published or vendored, package metadata, and an available crate name. The answer depends on `dp-2u5n7-b`: whether the frontend is bundled decides whether `cargo install` alone can produce a working `config`.
