# depend-frontend: roadmap

This is the frontend's backlog of unfinished work that it intends to implement: what will be built, in what order, how ready each piece is, and what depends on what. You can work through it in order, or take a single ticket and find enough here to investigate it and write a plan.

It covers the frontend's own implementation: the workspace, its layers and interactions, and editing in the workspace. Backend, API and cross-cutting work is in depend's [root roadmap](../../docs/roadmap.md), which also states the id format the whole project uses and how the roadmaps work. A feature that needs both is split along that boundary: the waiting ticket says *Needs* with the other ticket's id, and the other ticket says *Needed by* with the id of the waiting one.

Ready means "investigate and plan", never "implement": a ticket is implemented only after its plan has been reviewed and approved.

## What this roadmap owns

It owns which frontend work is planned, its order, each ticket's status and its dependencies. The definitions the work rests on have homes of their own:

| What | Where it lives |
|---|---|
| How the frontend is built and why, including agreed design that isn't built yet, marked **Planned** | [`doc.architecture.md`](doc.architecture.md) |
| The workspace's open design questions and proposals | The [editor plan](architecture-editor-plan.md), a working document |
| The frontend's working rules | [`CLAUDE.md`](../CLAUDE.md) |
| What depend's concepts mean, and what the editing operations do | [`doc.design.md`](../../docs/doc.design.md) |
| The HTTP contract | [`doc.config-server-api.md`](../../docs/doc.config-server-api.md) |
| Ideas nobody has committed to | [`future-ideas.md`](../../docs/future-ideas.md) |

## 1. Remove the self-loop (dp-m3qrz)

The backend never reports a self-import: `doc.design.md` specifies it ([*Analysed Imports*](../../docs/doc.design.md#analysed-imports)), and the contract guarantees that an edge's `targetId` is never its own `sourceId` ([*Invariants*](../../docs/doc.config-server-api.md#invariants)). The workspace still has code and tests for drawing a file's self-import, a case that can't occur.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 1 | Remove the code and tests for drawing a self-import | dp-m3qrz | Ready | none |

### 1 Remove the code and tests for drawing a self-import (dp-m3qrz)
- **Outcome:** no code or test draws a file's self-import:
  - in `src/workspace/imports/routeDependencies.ts`: `selfLoop`, its `LOOP_REACH` and `LOOP_INSET` constants, the `sourceId === targetId` branch in the router, and the self-import line of the header comment;
  - in `src/workspace/imports/dependencyConnectors.ts`: the doc comments that mention a visible file's self-import, on `targetId` and on `dependencyConnectors`;
  - in `src/test/workspace/imports/dependencyConnectors.test.ts`: the tests *keeps a self-import* and *keeps a visible file's self-import and leaves out a hidden one's*.
- **Open decisions:** whether the rule in `dependencyConnectors` becomes simply "a connector whose two visible ends are the same node is left out". Today it leaves out a collapsed folder's internal imports but keeps a file's self-import. Imports within a collapsed folder stay undrawn either way, and a namespace's allowed pair with itself, which a rule can allow, is a different thing.

## 2. Design the workspace interactions (dp-axg95)

The workspace's interactions and visual layers are designed together, rather than each being fixed on its own as it is needed. Selection, the inspector and the import layer's modes are deliberately left unsettled until then, and nothing built so far depends on them. The design is better informed now that the identity model, the hit surface and collapsing exist, but it doesn't have to wait for anything.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 2 | Design the workspace's interactions and layers | dp-axg95 | Ready | none |

### 2 Design the workspace's interactions and layers (dp-axg95)
- **Outcome:** an interaction design, recorded in [`doc.architecture.md`](doc.architecture.md), and its implementation broken into tickets in this roadmap.
- **References:** [`doc.architecture.md`, *How state refers to nodes and imports*](doc.architecture.md#how-state-refers-to-nodes-and-imports), [*Collapsing folders*](doc.architecture.md#collapsing-folders), [*The visibility switches*](doc.architecture.md#the-visibility-switches) and [*Pointing at a connector*](doc.architecture.md#pointing-at-a-connector). Reference projects for readability and defaults: a freshly initialised one and a grouped one at least.
- **Open decisions,** designed together:
  - namespace highlighting, hovering over violations, and displaying dependency information;
  - showing and hiding groups of files, and how that relates to collapsing;
  - selection and the inspector;
  - how the layers interact: the import layer's modes and default presentation, focus and presets;
  - the final look of collapsed folders and their controls;
  - pointing at connectors, and keyboard and screen-reader access to them.

  Each topic's questions and proposals are in the editor plan's [*The workspace's interactions*](architecture-editor-plan.md#the-workspaces-interactions).
- **To investigate:** which of the analysis's diagnostics the workspace shows, compared with what the analysis carries. Today it shows each connector's verdict and nothing else: no scope warnings and no specifier warnings. An unresolved import has no connector, so its violation appears only in a collapsed folder's violation count, and collapsing a folder can show a violation that the expanded tree doesn't. The analysis carries all of them: `scopeWarnings`, `specifierWarnings`, and the violations of edges whose `targetId` is `null` ([contract, *`GET /api/analysis`*](../../docs/doc.config-server-api.md#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics)). The editor plan's [*Layers, focus and presets*](architecture-editor-plan.md#layers-focus-and-presets) proposes a diagnostics layer, as a proposal, not a decision.

## 3. Show namespaces and allowed relationships (dp-spxg3)

The read-only workspace: namespace membership becomes visible, and for any namespace its allowed relationships and the members on each side, each with its own toggle, including relationships that no import uses. The data is already in `/api/analysis`: each file's memberships, each folder's label and `allowedPairs`. What is agreed about it is in [`doc.architecture.md`, *Planned: namespaces and relationships in the workspace*](doc.architecture.md#planned-namespaces-and-relationships-in-the-workspace).

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 3.a | Membership display | dp-spxg3-a | Ready | none |
| 3.b | Relationship layer | dp-spxg3-b | Needs decisions | dp-axg95 |

### 3.a Membership display (dp-spxg3-a)
- **Outcome:** every file's memberships are visible, with both slots distinct, and a folder's own label never reads as its files' namespace. Folders summarise their descendants' memberships, computed from the analysis. The namespace selector lists the names observed in memberships and allowed pairs. A freshly initialised project, with one namespace per file, stays readable: `depend-frontend/depend.json` is such a project, with 31 file namespaces. Colour is derived in the frontend, as presentation. The toggle lives in the project workspace store.
- **References:** the editor plan's [*Showing namespace membership*](architecture-editor-plan.md#showing-namespace-membership).
- **Open decisions:** the visual form of membership, and where colours come from (in the editor plan).

### 3.b Relationship layer (dp-spxg3-b)
- **Outcome:** for a namespace, its allowed targets and sources and their members are shown read-only, reached through the interactions `dp-axg95` chooses. Members are a lookup on memberships, never an evaluation of rules. The layer doesn't include levels, provenance or the names in use, which editing brings in (`dp-ypuyg-g`), or which pair permits an import (`permittedBy`) and arrows coloured by it, which are ideas. With both slots' memberships and the pairs, the permitting pair could be worked out exactly, but only by repeating `find_violations` in the frontend.
- **References:** the editor plan's [*Allowed relationships*](architecture-editor-plan.md#allowed-relationships).
- **Open decisions:** the anchor. The proposed first form is selection-only: select a namespace, from a file's memberships or from the selector; list its allowed targets and sources; highlight its member files, and count them inside collapsed folders.

## 4. Show project outcomes (dp-yc58u)

The workspace shows each project's outcome as the backend defines it, complete, partial or failed, so that the frontend presents the same outcomes as the CLI and the LSP. A project whose configuration can't be used shows why, from what the API reports rather than by parsing a message. Where the API returns a partial result, the workspace shows what it contains and makes clear what is missing, never presenting it as complete.

The frontend states its requirements on its own: what users need to be told about each outcome. Those requirements inform the API's design in the root roadmap's `dp-c2mg5-c` without holding it up. The workspace's presentation is designed once that contract is specified.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 4 | Show each project's outcome | dp-yc58u | Needs decisions | none |

### 4 Show each project's outcome (dp-yc58u)
- **Outcome:** each project's outcome is shown in the workspace, including what a partial result doesn't contain.
- **Needs:** the root roadmap's `dp-c2mg5-c`, the API's outcome semantics, and `dp-c2mg5-e`, the file tree returned when the configuration can't be used.
- **Open decisions:**
  - what users need to be told about each outcome: that a project can't be fully analysed, why, what still works and what is missing. These requirements can be stated now, in parallel with `dp-c2mg5-c`, which takes them into account;
  - how the workspace shows each outcome, once `dp-c2mg5-c` has specified the contract.

## 5. Decide the editing experience (dp-9skgj)

Before editing is built, the decisions that relationship editing and classification editing share: which editors the first version has, and how editing behaves around them. It defines the frontend's requirements for the first version: which editor experiences it needs, which operations users should be able to perform and how they interact with them, and what API capabilities, data and request shapes would support those workflows. The root roadmap's `dp-ypuyg-a` decides which operations the backend supports first and how they are exposed, taking these requirements into account ([`CLAUDE.md`, *The frontend states its needs*](../../CLAUDE.md#working-rules)). The operations themselves are agreed ([`doc.design.md`, *Editing the configuration*](../../docs/doc.design.md#editing-the-configuration)), so the discussion can start now; experience with the read-only workspace would inform it.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 5 | Decide the editors and the safety model | dp-9skgj | Ready | none |

### 5 Decide the editors and the safety model (dp-9skgj)
- **Outcome:** the editor part of the first version's scope (`dp-ekyne`) and the decisions below, recorded in [`doc.architecture.md`](doc.architecture.md), and the requirements those editors place on operations and the API, which `dp-ypuyg-a` takes as input. The operations part of that scope is decided in the root roadmap's `dp-ypuyg-a`. Together they fix the scope of `dp-v5bvm-a` and `dp-v5bvm-b`.
- **References:** the editor plan's [*Editing the configuration*](architecture-editor-plan.md#editing-the-configuration); the root roadmap's [`dp-ypuyg-a`](../../docs/roadmap.md#2a-decide-the-first-versions-operations-and-their-order-dp-ypuyg-a).
- **Open decisions:**
  - where the visual editor (primary) and the form editor (secondary) fit, and whether the form editor is in the first version;
  - the safety model: modeless editing with undo, an explicit edit mode, or staged changes. Staged changes would need previews (`dp-suz5n`): read-only previews of an operation's effect, such as which files would change namespace, and whether changes can be staged and applied as one batch. A Delete is the clearest case: files that were in the namespace fall back, and their imports may start to violate rules. In the backend a preview could run the namespace and rule stages for a hypothetical configuration against the same graph, because graph construction never sees the configuration ([`doc.architecture.md`, *Why the stages are kept apart*](../../docs/doc.architecture.md#why-the-stages-are-kept-apart)). If the safety model needs previews, they join the scope of the root roadmap's `dp-ypuyg-f` and `dp-ypuyg-g`;
  - how external edits are noticed. Refetching when the window gets focus is the simple start;
  - which operations users must be able to perform in the first version, and what API capabilities, data and request shapes the editors need. These requirements are this ticket's; how the backend represents and exposes them is `dp-ypuyg-a`'s and `dp-ypuyg-e`'s.
- **Needed by:** the root roadmap's `dp-ypuyg-a`.

## 6. Edit in the workspace (dp-v5bvm)

The configuration can be changed where it is visible, in the editors `dp-9skgj` chooses, and every result shown comes from the backend: the frontend issues intent operations and refetches ([`doc.architecture.md`, *Planned: editing in the workspace*](doc.architecture.md#planned-editing-in-the-workspace)). Relationship editing and classification editing rest on different backend operations, so each can be built when its operations exist. The order follows the backend capabilities available, from the root roadmap's `dp-ypuyg-a`, and the frontend's requirements, from `dp-9skgj`, inform it.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 6.a | Edit relationships | dp-v5bvm-a | Blocked | dp-axg95, dp-spxg3-b, dp-9skgj |
| 6.b | Edit classifications and namespaces | dp-v5bvm-b | Blocked | dp-axg95, dp-spxg3-a, dp-9skgj |

### 6.a Edit relationships (dp-v5bvm-a)
- **Outcome:** Allow and Disallow, and rewiring as a batch, at the relationship layer's namespace anchors ([`doc.design.md`, *Allowed-pair operations*](../../docs/doc.design.md#allowed-pair-operations-dp-3mdq3)).
- **Needs:** `dp-ypuyg-b`, for the token every write sends, and `dp-ypuyg-f`, the operations. Blocked until they exist.
- **References:** the editor plan's [*Editing the configuration*](architecture-editor-plan.md#editing-the-configuration), whose interaction principles are proposals.
- **Open decisions:**
  - whether "Allow" is offered on a disallowed import, and which of its candidates (where the candidates come from is agreed, in `doc.architecture.md`);
  - whether affected items show as pending until the refetched analysis arrives;
  - whether a Disallow shows its consequences first, which would need `permittedBy` (an idea) or previews (`dp-suz5n`).

### 6.b Edit classifications and namespaces (dp-v5bvm-b)
- **Outcome:** Classify, Unclassify, Replace pattern text and Move level, and Rename and Delete, from file and folder boxes and namespace anchors ([`doc.design.md`, *Classification operations*](../../docs/doc.design.md#classification-operations-dp-2vgaw) and [*Namespace operations*](../../docs/doc.design.md#namespace-operations-dp-dk9hd)).
- **Needs:** `dp-ypuyg-b`, for the token every write sends, and `dp-ypuyg-g`, the operations and the provenance a client needs to offer Unclassify honestly. Blocked until they exist.
- **References:** the editor plan's [*Editing the configuration*](architecture-editor-plan.md#editing-the-configuration).
- **Open decisions:**
  - undo for classifications, which isn't exact, because precedence can change;
  - whether namespace drafts exist, which waits on whether an allowed pair may name a namespace with no classifications (`dp-u8eqp`).
