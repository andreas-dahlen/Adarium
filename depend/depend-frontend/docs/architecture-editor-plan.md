# Architecture editor: intermediary plan

**Working document: a plan, not a specification.** Written on 2026-12-10 from an investigation of the code and a design discussion held on 2026-12-09 and 2026-12-10. The direction marked *Agreed* below was agreed in that discussion. Nothing in this plan beyond [Where things stand today](#where-things-stand-today) is implemented, and no contract has changed. When a stage is done, the findings and decisions that still matter move into their authoritative homes (see [When this plan has served its purpose](#when-this-plan-has-served-its-purpose)).

## Why this plan exists

`depend` started as a linter: it reports imports that a project's `depend.json` doesn't allow. The frontend is meant to become the place where a project's architecture is *understood and maintained*: where you can see which files belong to which namespaces, what they actually import, what the configuration permits, and change the configuration with direct, visual operations.

This plan describes what that application should become and how today's implementation can grow toward it without closing doors early. It stays at the level of architecture and order of work. It deliberately leaves many design questions open; those are collected in [Decisions deliberately left open](#decisions-deliberately-left-open).

It relies on documents that own their subjects, and summarises them only where needed:

- [`docs/design.md`](../../docs/design.md) owns the configuration semantics: namespaces, the two membership slots, rule evaluation, initialisation.
- [`docs/config-server-api.md`](../../docs/config-server-api.md) owns the HTTP contract the frontend reads today.
- [`docs/config-server-mutation-design.md`](../../docs/config-server-mutation-design.md) owns the design of configuration editing: the agreed intent operations (D1–D4b) and the open decisions (D5–D11) this plan depends on.
- [`docs/future-ideas.md`](../../docs/future-ideas.md), *Editing `depend.json` from the frontend*, collects the proposals for auth and the write path.
- [`../CLAUDE.md`](../CLAUDE.md), *Working rules*, says what the frontend may and may not compute.

Statements are marked by kind where it matters:

- **Fact (code)** or **Fact (docs)**: read in the source or a document.
- **Agreed**: direction agreed in the discussion. Settled as a direction, not as a design or an implementation.
- **Proposal**: a recommendation from the investigation. Not decided.
- **Open**: a question that is deliberately left open.

## What the application should become

**Agreed.** One cohesive workspace, built on the existing FileTree, in which the user can understand and maintain a project's architecture. The same filesystem nodes give context to everything else:

- the filesystem hierarchy;
- namespace membership;
- actual imports between files;
- allowed relationships between namespaces;
- violations and other diagnostics.

Independent visibility controls let the user show what a task needs and hide the rest. Other views, such as a namespace map, may be added later, but the primary experience doesn't depend on them.

Only the configuration is editable. Source files and imports are never modified. Editing comes after the read-only visualisation, not before it.

The aim is not the largest feature list. It is a workspace where maintaining an architecture is pleasant: you see the structure, you change the configuration directly, and you see the consequences, as reported by the backend.

## The concepts and who owns them

Five kinds of information meet in the workspace. They have different sources, identities and editability, and keeping them apart is what keeps the editor honest.

| Concept | Relates | Identity | Source | Editable |
|---|---|---|---|---|
| **Filesystem** | node → parent folder | Node id (a project-relative path) | Disk, via the analysis | Never |
| **Namespace membership** | file → namespace, in two independent slots | Classification: slot + pattern text | `depend.json`, resolved by the backend | Yes, later |
| **Actual import** | file → file | Edge id, valid only within one response; the pair of node ids is stable | Source code, via the analysis | **Never** |
| **Allowed relationship** | namespace → namespace | The pair of names `(A, B)` | `depend.json` rules | Yes, later |
| **Diagnostics** | an import or a file | Through its edge or source node | The analysis | No; they change when the configuration does |

How they connect, with an example:

```text
Button.tsx ──imports──▶ User.ts           actual import (source code)
    │ file slot: ui        │ folder slot: domain
    ▼                      ▼               memberships (configuration)
   ui  ─ ─ ─ allowed? ─ ─▶ domain          allowed relationship (configuration)

verdict on the import: permitted, forbidden or unclassified (the backend's)
```

The import is a fact about the code. Whether it is permitted is the backend's verdict, given the memberships of both files and the allowed relationships. Deleting `ui → domain` doesn't delete the import; it may make it a violation. Moving `User.ts` to another namespace doesn't change the import either; it changes which relationships are consulted.

**Fact (docs).** The semantics that matter most here, defined in `design.md`:

- A file has a **file namespace** (from `files`) and a **folder namespace** (from `folders`), each resolved independently. It can have both, either or neither, and both take part in rule evaluation (*Combined Membership*).
- An import is allowed when **any** namespace of the source has a rule allowing **any** namespace of the target. Imports within one namespace are **not** implicitly allowed: `ui → ui` is an ordinary relationship (*Rule Evaluation*).
- A **folder node's own namespace** is presentation only. It matches the folder's own path, takes no part in rules, and says nothing about the files inside (*Directory Memberships*).
- `depend init` gives every connected file **its own namespace** and allows exactly today's imports (*Initialisation*). A freshly initialised project therefore has as many namespaces as files, and its real architecture work starts with grouping them.

**Proposal: vocabulary.** "Allowed" is overloaded today: the import layer calls an import without a violation `allowed`, and the configuration has allowed relationships. Reserve **allowed relationship** for the configuration, and name import verdicts **permitted**, **forbidden** and **unclassified**.

## Where things stand today

**Fact (code), 2026-12-10.** The import layer described here is in the working tree and not yet committed.

**The frontend:**

- `pages/Project.tsx` loads `GET /api/analysis` only, and owns one piece of view state: a `showDependencies` signal (default on) behind a checkbox.
- `nodeDisplay/TreeNode.tsx` renders every node, always expanded, as wrapping flex rows. Boxes show the node's name and kind, and carry `data-node-id`. The filesystem connectors are one SVG path under the boxes (`measureGroups`, `routeConnectors`).
- The import layer is a separate SVG above the boxes:
  - `dependencyConnectors.ts` groups resolved edges by source and target, keeps the original edges, and reads each edge's status from its violation;
  - `routeDependencies.ts` computes the curves from measured boxes;
  - `DependencyLayer.tsx` renders them, non-interactive.
- `observeLayout.ts` is the shared redraw trigger.
- Namespace data is in the analysis (each file's `namespaces: { file, folder }`, each folder's `namespace`) but **is not displayed**.
- `api/getConfig.ts` exists but **nothing calls it**, so the frontend never sees the rules.

**The backend:**

- Three read endpoints: `GET /api/projects`, `/api/analysis`, `/api/config` (`src/api/api_router.rs`).
- **Nothing can write.** No endpoint may write until a per-launch token and a `Host` check exist.
- `/api/config` returns rules in their grouped form. **There is no read model** of allowed pairs, namespaces in use or per-file provenance.
- `/api/analysis` and `/api/config` read `depend.json` independently, with **no version**, so two responses may describe different versions of the file.
- `find_violations` (`src/violations/find_violations.rs`) records only failures. Which relationship permitted a permitted import is computed and discarded.

**Worth keeping:**

- separate layers that share coordinates but not routing;
- the split between pure derivation, pure geometry and rendering;
- stable keys built from node ids, never edge ids;
- statuses read from violations, never evaluated;
- grouped connectors that keep their underlying edges;
- a visual layer without pointer events, with interaction kept separate;
- one redraw trigger.

**To reconsider:**

- "show all imports" as the default, which is already busy at about 50 edges;
- the always-expanded tree;
- the `allowed` vocabulary;
- the name `DependencyLayer`, before a second, configuration-level layer exists;
- a leftover `console.log` per node in `NodeTree`.

## The workspace: one page, several layers

**Agreed.** One workspace with independently toggled layers.

**Proposal.** The layers, each with its own control:

| Layer | Possible modes |
|---|---|
| Filesystem | Always shown; folders can be collapsed (see [Collapsible folders and scale](#collapsible-folders-and-scale)) |
| Membership | off, chips, colour by file slot, colour by folder slot |
| Actual imports | off, focus (the selection's), forbidden and unclassified only, all |
| Allowed relationships | off, focus, all |
| Diagnostics | off, on: counts on boxes, aggregated on folders |

**Focus** scopes the layers to a selection:

- **A file:** its imports, its memberships and its namespaces' relationships.
- **A folder:** the imports that cross its boundary, and a summary of its descendants' memberships.
- **A namespace:** its members, its incoming and outgoing relationships, and the imports into and out of its members.
- **A relationship:** its source-side and target-side members, and (once the backend provides it) the imports it permits.

**Proposal: steer, don't forbid.** All combinations stay possible. Clutter is managed through defaults and presets that only set the toggles, for example *Structure*, *Health*, *Architecture*, *Classify* and *Focus*. The likeliest source of noise is every import at once together with colour by namespace on a large project, and presets can steer away from that.

**Proposal: state ownership.** The workspace state is frontend presentation state, kept in one place per project page: layer toggles, the selection, expanded folders and, later, drafts. It refers to things only by stable identities (see [Who does what](#who-does-what)), so it survives a refresh of the data.

**Open:**

- the set of presets;
- whether toggles and expanded folders persist between visits.

## Allowed relationships in the workspace

This is the next major feature.

**Agreed:**

- Show allowed namespace-to-namespace directions, read-only at first.
- The layer has its own visibility toggle.
- A relationship is visible **even when no import uses it**.
- The frontend doesn't evaluate rules.
- The namespace lane is to be investigated, not committed to.

### Why relationships need namespace-level anchors

A relationship connects two namespaces, not two files. Drawing `ui → domain` between every `ui` file and every `domain` file would turn one rule with 20 and 30 members into 600 lines. It would also suggest file-to-file permissions that don't exist. And a relationship whose namespaces have no files, or no imports, would have nowhere to appear at all. So relationships need anchors that are namespaces.

**Proposal.** The candidate anchors:

| Anchor | Strength | Weakness |
|---|---|---|
| **None: selection only.** Select a namespace; an inspector lists its allowed targets and sources, and their members are highlighted in the tree | Cheap, unambiguous, needs no geometry. A good first form | No overview. Relationships with no member files show only as text |
| **A namespace lane** docked beside the tree: one chip per namespace, relationships as arcs between chips, self-relationships as loops | Independent of the tree's layout, so it is stable. Every namespace has a place, even unused or without files. Chips can double as a legend and, later, as drop targets for editing | A compact namespace view inside the workspace. Its scaling with many namespaces (after `init`) is unexplored |
| **Floating hubs** placed among each namespace's member files | Close to the files | Moves whenever the tree re-wraps; scattered members put a hub over unrelated boxes |
| **Folder boxes** whose label matches a namespace | Familiar where namespaces follow folders | Works only when they do, and implies that a folder's label is inherited, which it isn't |

The selection-only form is a natural first step, with the lane explored next. Neither is a commitment.

### What the frontend needs from the backend

**Proposal.** The set of allowed pairs and the namespace names in use come from the backend, as part of the read model ([mutation design, *Open decisions*, D5](../../docs/config-server-mutation-design.md#5-open-decisions)).

Expanding `rules` in the frontend would interpret configuration semantics, which the frontend's working rules leave to the backend. Two reasons make that concrete:

- **Grouped rules mean sets of pairs.** `{ "namespaces": ["ui", "api"], "allowImports": ["shared"] }` means two pairs ([mutation design, *D4*](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations)).
- **Whether a name is "in use" is judged on the backend's view of the classifications**, which the frontend doesn't have ([*D4b*](../../docs/config-server-mutation-design.md#d4b-namespace-operations)).

How relationships connect to imports in the workspace:

- **Today:** a selected relationship can highlight its members, which is a lookup on the analysis's memberships.
- **Later:** showing *which imports a relationship permits* needs per-import information about the permitting relationships (see [Missing capabilities and prerequisites](#missing-capabilities-and-prerequisites)). Without it, the frontend would have to evaluate rules.

**Open:**

- the lane's design and whether it is adopted;
- the read model's shape and whether it extends an existing endpoint;
- whether an interim frontend expansion of raw rules is acceptable before the read model exists (the investigation recommends not).

## Showing namespace membership

**Agreed:**

- The file slot and the folder slot stay distinct.
- A file can have both, either or neither.
- A folder's own namespace is not inherited by its descendants.
- How membership is drawn (chips, colours or otherwise) remains a design choice.

**Fact (docs).** The folder label and the files' folder slot are matched separately. With `folders: [{ "namespace": "ui", "patterns": ["src/ui/**"] }]`:

| Node | What it gets |
|---|---|
| Every file below `src/ui` | Folder slot `ui` |
| The folder `src/ui/widgets` | Label `ui` |
| The folder `src/ui` itself | **No label**, because `src/ui/**` matches only below it |

So a folder's label is a poor guide to its contents in both directions.

**Proposal: options for the design.**

- Two fixed positions on each file box, one per slot, so position carries meaning. An unclassified file gets a distinct outline.
- Colour by one slot at a time, chosen by the user. Blended or split fills suggest one combined namespace and stop reading well at a glance.
- The folder's own label as a different visual kind (an outlined tag, say), which never tints descendants.
- What a folder says about its contents is an aggregate of its descendants' own memberships, computed in the frontend from the analysis (for example "14 files: ui 12, unclassified 2").
- Membership shown only when its layer is on; long names truncated, with the full name in an inspector.

**Fact (docs).** Right after `init`, every file's namespace is its own path, so chips repeat file names and colour by namespace distinguishes nothing. This is how such a project looks until its files are grouped, and the design should expect it.

**Open:**

- **Where colours come from.** A deterministic mapping from names, or user choices stored outside `depend.json`, whose format doesn't change.
- **Explaining why a file has a namespace.** This needs provenance from the backend (D5).

## Collapsible folders and scale

**Agreed.** Collapsible folders are an important capability, worth doing early because every added layer makes the tree busier.

**Fact (docs).** The contract already allows the frontend to merge imports between the same files into one connector, and to lift a connector's ends to the nearest visible ancestor when a folder is collapsed ([`config-server-api.md`, *Edges*](../../docs/config-server-api.md#edges)). A folder's diagnostics are its descendants', added up by the frontend.

**Proposal.**

- **Lifting.** Each end of an import is mapped to its nearest visible ancestor, and imports are grouped by that visible pair. A group keeps its underlying edges, as `dependencyConnectors` already does for repeated imports.

  Example: with `src/ui` collapsed, three files below it import `src/domain/User.ts`, and one of those imports is forbidden. That shows as one connector from `src/ui` to `User.ts`, with a count of 3, one forbidden.
- **Imports within a collapsed folder** draw no line. They become a count on the folder.
- **Selection.** Selecting an aggregated connector selects the set of underlying file pairs, by node ids. Expanding the folder keeps the selection meaningful. Edge ids are never stored.
- **Expanded state** is keyed by node id, so it survives a refresh. Reasonable defaults: expand to a depth, and expand along the path to the selection.
- **Allowed relationships** anchored to namespaces aren't affected by collapsing. Highlights of members inside a collapsed folder become counts on it.
- **Virtualisation** would mean replacing the CSS layout with computed positions, which is a large change. Collapsing is expected to carry the tree a long way. The geometry code already works from a map of measured boxes, which keeps that option available.

**Open:**

- one aggregated connector with a breakdown by status, or one connector per status;
- the default expansion;
- whether virtualisation is ever needed.

## Editing the configuration

This comes later.

**Agreed:**

- Only the configuration is edited.
- Editing follows the read-only visualisation.
- Eventually: assigning namespaces, creating and deleting allowed relationships, and rewiring them.
- Identity, state ownership and synchronisation between configuration and analysis must stay clear.

**Fact (docs).** The operations are already designed, and this plan doesn't restate them:

- Classify, Unclassify, Replace pattern text and Move level for classifications ([*D3*](../../docs/config-server-mutation-design.md#d3-classification-operations));
- Allow and Disallow for relationships ([*D4*](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations));
- Rename and Delete for namespaces ([*D4b*](../../docs/config-server-mutation-design.md#d4b-namespace-operations)).

They express intent on the configuration's meaning, and the backend decides how it is written ([*D1*](../../docs/config-server-mutation-design.md#d1-one-intent-api-for-both-editors)).

**Proposal: interaction principles.**

- **Edit each thing where it is visible.**
  - Membership is assigned on file and folder boxes, by selection and a picker, or by dragging a box onto a namespace anchor.
  - Relationships are created, deleted and rewired at their namespace anchors, whether that is an inspector list or the lane.
- **Imports are evidence, never handles.** An import can be selected and inspected, never dragged or deleted. A forbidden import may *offer* an action such as "Allow ui → domain". The action creates a relationship; the import itself is never the edited object. With several memberships on either side, the action offers each combination explicitly.
- **Typed references.** Every interactive element refers to what it represents: a group of imports, a relationship `(A, B)`, a node. Operations accept only the kind they act on, so the type checker rules out "delete an import".
- **Consequences come from the backend.** After an operation the frontend refetches. Affected imports show as pending until the new analysis arrives. Nothing predicts new verdicts in the frontend.
- **Undo.** It is exact for relationships, because Allow and Disallow are idempotent inverses. It isn't for classifications, where precedence can change.
- **Rewiring** is a Disallow plus an Allow that must apply together, so it needs batches ([mutation design, D9](../../docs/config-server-mutation-design.md#5-open-decisions)).

**Open:**

- **The safety model.** Modeless editing with undo, an explicit edit mode for drag gestures, or staged changes (compose, preview, apply as one batch).
- **Undo for classifications.**
- **Whether namespace drafts exist.** A namespace exists only through classifications or relationships that use it, so a "new, empty namespace" could only be a draft held in the frontend until its first use.

## Insights: unused and redundant permissions

This is a future capability.

**Agreed.** The aim is eventually to show allowed relationships that no import uses, and possibly redundant or overly broad ones, so the configuration can be tightened over time rather than only checked. Room for backend-provided usage information is kept; implementation is deferred.

**What it needs.** Today the backend computes, for each import, whether some combination of memberships is allowed, then discards the details (Fact, `find_violations`).

Every usage question needs one more fact per permitted import: **which relationships permit it, and through which slot on each side**. Call it `permittedBy` here; the name and shape are open.

**Proposal: categories built on that fact.** With

```text
rules:  ui → domain,  forms → domain,  ui → shared
files:  Form.tsx   file slot: ui,   folder slot: forms
        User.ts    folder slot: domain
import: Form.tsx → User.ts           permittedBy: ui → domain, forms → domain
```

| Category | Meaning | In the example |
|---|---|---|
| Unused | No import is permitted by it | `ui → shared` |
| Redundant | Used, but everything it permits is also permitted by another relationship | `ui → domain` and `forms → domain`, each relative to the other |
| Sole support | Some import is permitted by it alone; removing it creates violations | None |
| Empty | One side has no member files | Typical after grouping `init`'s per-file namespaces |

Multiple memberships are exactly why the fact has to come from the backend: an import can be permitted by several relationships at once, through either slot, and only rule evaluation knows which.

Covered files ("which files does `ui → domain` concern?") are a lookup on memberships. The frontend can show them without evaluation.

**Open:**

- Whether the backend returns per-import `permittedBy` and the frontend only counts, or the backend also returns a usage summary per relationship. The investigation leans toward a backend summary, so that conclusions such as "removing it creates violations" stay with the semantics.
- How suggestions for narrower rules are formed. The mutation design treats suggestions as proposed operations ([*Suggestions*](../../docs/config-server-mutation-design.md#suggestions)).

## Who does what

**Fact (docs).** The backend owns domain meaning and the frontend owns presentation ([`../CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules)).

**Proposal.** For this application, that divides as follows.

**The backend:**

- configuration semantics;
- the read model: allowed pairs, names in use, provenance;
- analysis and verdicts;
- `permittedBy` and any usage information;
- validation;
- applying operations and writing the file;
- previews.

**The frontend:**

- the queries;
- the workspace state: toggles, selection, expanded folders, drafts;
- derived display data: grouping, lifting, folder totals, member lookups;
- layout and geometry;
- interaction;
- issuing operations and refetching afterwards.

The synchronisation cycle:

```text
depend.json (the only source of truth, on disk)
   │ read with a version                        ▲ intent operations (batches)
   ▼                                            │
backend: read model + analysis ─────────────────┘ validates, applies, writes
   │                                            ▲
   ▼                                            │
frontend: queries → derived display data → workspace ─ user actions
```

**Proposal: identity.**

| Thing | Identity | Stable across refreshes |
|---|---|---|
| Node | Node id | Yes, while the file isn't moved |
| Namespace | Name | Yes, until renamed |
| Classification | Slot + pattern text | Yes |
| Allowed relationship | `(A, B)` | Yes |
| Import | Edge id | **No**, only within one response; use the pair of node ids and the edge's own data |
| Aggregated connector | The underlying node-id pairs | Yes |

Selection, expanded folders and drafts store only stable identities.

## Missing capabilities and prerequisites

**Fact (code).** None of the following exists today.

| Capability | What it enables | Needed by | Where it is decided |
|---|---|---|---|
| **A version on every read.** For example, a hash of `depend.json` on the config, read model and analysis | Knowing that the data shown describes one version of the file; detecting staleness | Allowed relationships (shown beside memberships); all editing | [Mutation design, D5 and D6](../../docs/config-server-mutation-design.md#5-open-decisions) |
| **Read model:** allowed pairs, names in use | Drawing relationships without evaluating rules | Allowed relationships | D5 |
| **Read model:** per-file provenance, level views | Explaining memberships; classification editing | Membership explanations; classification editing | D5 |
| **`permittedBy` per permitted import**, with slots | Imports a relationship permits; impact of removing it; usage insights | Inspecting relationships; editing; insights | Not yet listed in D5: a proposed addition |
| **Auth:** per-launch token and `Host` check | Any write | Editing | [`future-ideas.md` §2.1](../../docs/future-ideas.md#21-auth-a-per-launch-token-and-a-host-check) |
| **Writer and encoding** | Writing operations safely | Editing | D7 |
| **Atomic batches** | Rewiring; staged changes | Editing | D9 |
| **Validation** | Refusing invalid operations | Editing | D8 |
| **Preview / dry run** | Consequences before committing | Staged changes; insights | D10 |
| **Usage summary per relationship** | Unused and redundant permissions | Insights | Open (see [Insights](#insights-unused-and-redundant-permissions)) |
| **Noticing external edits** | Refreshing when `depend.json` changes elsewhere | Editing | Open; refetching on window focus is the simple start |

**Proposal: settle these early, before the features that use them.**

- **Versions.** Cheap, and they make every later step safer.
- **The identity rules** in [Who does what](#who-does-what), so workspace state is built on them from the start.
- **The read model's boundary.** Which configuration facts the frontend gets ready-made, so that no stage is tempted to compute them itself.
- **Previews return the same shapes as the reads.** For example, the analysis and read model as they would be. The workspace can then show "before and after" with the renderers it already has.

Collapsing and aggregation need no API. Separately, the language server loads `depend.json` once at startup, so edits made through the API don't reach VS Code diagnostics until it restarts (Fact, `design.md`, *Commands › lsp*).

## Roadmap

**Agreed** as a suggested order, not a rigid specification. Each stage should be useful on its own.

| Stage | Delivers | Needs | Can run alongside |
|---|---|---|---|
| 1. Workspace foundation | One workspace state (toggles, selection, expanded set, by stable identities); independent layer controls; an inspector for the selection; vocabulary and naming clean-up | Nothing from the backend | — |
| 2. Allowed relationships, read-only | A relationship layer with its own toggle, visible when unused. First as selection plus inspector lists, then the lane if it proves itself. Selecting a relationship highlights its members | The read model's allowed pairs and names in use; versions on the reads it combines (a contract change). Stage 1's selection | Stage 3, which needs no backend |
| 3. Collapsible folders | Collapse and expand; imports lifted and aggregated; counts on folders | Stage 1's state | Stage 2's backend work |
| 4. Membership visualisation | Both slots shown; folder labels distinct from contents; folder aggregates; colour modes | Analysis data only; provenance (D5) for explanations | — |
| 5. Configuration editing | Relationships first (Allow, Disallow, rewire, undo), then classifications | Auth, writer, D6–D9; provenance for classifications; stages 2 and 4 | — |
| 6. Insights and beyond | Unused and redundant permissions; previews and staged changes; optional additional views such as a namespace map | `permittedBy` or a usage summary; D10 | — |

**Proposal: adjustments, with reasons.**

- **A minimal piece of stage 4 inside stage 2.** A relationship can only be understood together with the files it concerns. Stage 2 should include the selection-scoped membership highlight ("these are `ui`'s files"). Chips, colours and folder aggregates stay in stage 4.
- **Stage 3 in parallel with stage 2.** Stage 2's first step is backend and contract work; stage 3 is frontend only. Collapsing early also keeps every later layer readable.
- **Decide `permittedBy` with the read model.** Even if it is built later, deciding its shape alongside D5 avoids a second contract change to the analysis.
- **Relationships before classifications within stage 5.** Relationship operations are idempotent and exactly undoable. Classification operations involve precedence and need provenance.

## Decisions deliberately left open

| Area | Question |
|---|---|
| Allowed relationships | Whether the namespace lane is adopted, and its design; how it behaves with many namespaces |
| Allowed relationships | Whether a temporary frontend expansion of rules is acceptable before the read model exists |
| Read model | Its shape, and whether it is a new endpoint or part of an existing one (D5) |
| Usage | `permittedBy` alone, or a backend usage summary too; its name and shape |
| Membership | Chips, colours or another form; where colours come from; how provenance is shown |
| Layers | The set of presets; whether toggles and expanded folders persist |
| Collapsing | One aggregated connector or one per status; default expansion; whether virtualisation is ever needed |
| Editing | The safety model (modeless with undo, edit mode, staged changes); undo for classifications; namespace drafts |
| Editing | Everything the mutation design still lists as open: D6–D11 |
| Further views | Whether a namespace map, a relationship matrix or other views are added, and when |

## When this plan has served its purpose

As stages are completed, what they establish moves to its authoritative home:

- behaviour and API changes to the contract and `design.md`;
- the frontend's structure and working rules to `../CLAUDE.md` and the code's own comments;
- editing decisions to the mutation design, and from there, when it is approved, to the contract and `design.md`.

When nothing in this plan remains that isn't recorded elsewhere, it can be removed, by agreement.
