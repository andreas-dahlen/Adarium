# Architecture editor: intermediary plan

**Working document: a plan, not a specification.** Written on 2026-12-10 from an investigation of the code and a design discussion held on 2026-12-09 and 2026-12-10. The direction marked *Agreed* below was agreed in that discussion. Revised later on 2026-12-10 after a discussion of the roadmap's step 2, which agreed the direction for workspace state, selection identity and vocabulary (marked *Agreed (step 2 discussion)*). Nothing in this plan beyond [Where things stand today](#where-things-stand-today) is implemented, and no contract has changed. When a step of the [roadmap](architecture-editor-roadmap.md) is done, the findings and decisions that still matter move into their authoritative homes (see [When this plan has served its purpose](#when-this-plan-has-served-its-purpose)).

This plan keeps the vision, the concepts and the design rationale. The order of work is in the [working roadmap](architecture-editor-roadmap.md): which step comes next, what each step depends on, when it can start, and when each open question has to be decided (see [Order of work and open decisions](#order-of-work-and-open-decisions)).

## Why this plan exists

`depend` started as a linter: it reports imports that a project's `depend.json` doesn't allow. The frontend is meant to become the place where a project's architecture is *understood and maintained*: where you can see which files belong to which namespaces, what they actually import, what the configuration permits, and change the configuration with direct, visual operations.

This plan describes what that application should become and how today's implementation can grow toward it without closing doors early. It stays at the level of architecture and design, and deliberately leaves many design questions open. Each section ends with the questions it leaves open, and the options where there are any.

It relies on documents that own their subjects, and summarises them only where needed:

- [`docs/design.md`](../../docs/design.md) owns the configuration semantics: namespaces, the two membership slots, rule evaluation, initialisation.
- [`docs/config-server-api.md`](../../docs/config-server-api.md) owns the HTTP contract the frontend reads today.
- [`docs/config-server-mutation-design.md`](../../docs/config-server-mutation-design.md) owns the design of configuration editing: the agreed intent operations (D1–D4b) and the open decisions (D5–D11) this plan depends on.
- [`docs/future-ideas.md`](../../docs/future-ideas.md), *Editing `depend.json` from the frontend*, collects the proposals for auth and the write path.
- [`../CLAUDE.md`](../CLAUDE.md), *Working rules*, says what the frontend may and may not compute.

Statements are marked by kind where it matters:

- **Fact (code)** or **Fact (docs)**: read in the source or a document.
- **Agreed**: direction agreed in the discussion. Settled as a direction, not as a design or an implementation.
- **Preference**: a direction you lean toward but haven't decided.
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

### Vocabulary

**Agreed (step 2 discussion):**

- The frontend, the backend, the CLI and the LSP use one vocabulary. The frontend introduces no terms of its own that differ from the rest of the application.
- Changing a term is a broader decision that covers every surface it appears on: `design.md`, the CLI's codes and messages, the LSP's messages, the API's `kind` values and the generated types. Violation codes and wording are contracts ([`CLAUDE.md`, *Extension boundary*](../../CLAUDE.md#extension-boundary)).

**Fact (code and docs), 2026-12-10.** The terms in use for imports and the configuration:

| What it describes | `design.md` | CLI | LSP | API | Frontend code |
|---|---|---|---|---|---|
| An import with no violation | "allowed" | not reported | not reported | no violation on the edge | status `allowed` |
| Both sides classified, no rule allows the import | "disallowed", kind `disallowed-import` | code `disallowed-import`: "Source … cannot import dependency …" | "Import violates namespace dependency rules." | `kind: "disallowed-import"` | status `disallowed` |
| A side has no namespace | "unclassified", kinds `undefined-*` | codes `undefined-*`; messages say "has no namespace", and "unassigned source" | "has no namespace defined" | `kind: "undefined-…"` | status `unclassified` |
| Namespace A may import namespace B | a rule, `allowImports` | — | — | `NamespaceRule`, from `/api/config` | — |

What the comparison shows:

- The frontend's statuses already follow `design.md`'s words.
- The backend's surfaces differ among themselves in places:
  - a missing namespace is "unclassified" in `design.md`'s prose, `undefined-*` in the codes, and "unassigned" in one CLI message;
  - `design.md` uses "disallowed" for both kinds ("Dependencies involving unclassified files are disallowed"), while `disallowed-import` is only one of them;
  - the relationship in the configuration is a "rule" in `design.md`, an "allowed pair" in the mutation design ([D4](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations)), and an "allowed relationship" in this plan.
- "Allowed" is used both for an import and for what rules allow. That overload is in `design.md` itself, not only in the frontend.

**Proposal, superseded as a frontend change.** An earlier form of this plan proposed reserving **allowed relationship** for the configuration, and naming import verdicts **permitted**, **forbidden** and **unclassified**. *Permitted* and *forbidden* appear on no other surface, so under the agreed principle they could only be adopted as a change on every surface, not in the frontend alone. This plan and the roadmap still use *permitted*, *forbidden* and *allowed relationship* in their prose, and the roadmap names a capability `permittedBy`. Those words weren't changed in this revision: read *permitted* as "no violation" and *forbidden* as `disallowed-import`. They aren't adopted terms.

**Proposal (Claude's).** Change nothing now: the existing terms cover what the workspace foundation needs, and the frontend already uses them. If a change is wanted later, the inconsistencies above are a better starting point than new words.

**Open:** whether to change any term, and if so, as which piece of work across the surfaces (roadmap, [*2c: Vocabulary across surfaces*](architecture-editor-roadmap.md#2c-vocabulary-across-surfaces)).

## Where things stand today

**Fact (code), 2026-12-10.** The import layer described here was committed on 2026-12-10 (`7902072`).

**The frontend:**

- `pages/Project.tsx` loads `GET /api/analysis` only. Its one piece of view state, `showDependencies` (default on, behind a checkbox), lives per project in `stores/projectWorkspace.ts` (since step 2a, later on 2026-12-10).
- `nodeDisplay/TreeNode.tsx` renders every node, always expanded, as wrapping flex rows. Boxes show the node's name and kind, and carry `data-node-id`. The filesystem connectors are one SVG path under the boxes (`measureGroups`, `routeConnectors`).
- The import layer is a separate SVG above the boxes:
  - `dependencyConnectors.ts` groups resolved edges by source and target, keeps the original edges, and reads each edge's status from its violation;
  - `routeDependencies.ts` computes the curves from measured boxes;
  - `DependencyLayer.tsx` renders them, non-interactive.
- `observeLayout.ts` is the shared redraw trigger.
- Namespace data is in the analysis (each file's `namespaces: { file, folder }`, each folder's `namespace`) but **is not displayed**.
- `api/getConfig.ts` exists but **nothing calls it**, so the frontend never sees the rules.

**The backend**, in summary. The detailed findings, and what follows from them, are in the roadmap's [*What the backend investigation established*](architecture-editor-roadmap.md#what-the-backend-investigation-established).

- Three read endpoints: `GET /api/projects`, `/api/analysis`, `/api/config` (`src/api/api_router.rs`).
- **Nothing can write.** No endpoint may write until a per-launch token and a `Host` check exist.
- `/api/analysis` carries the backend's resolved view of a project, including each file's memberships and each folder's label. `/api/config` returns `depend.json` as parsed, with rules in their grouped form.
- **The analysis already explains each import's verdict.** It gives every file's memberships in both slots, which are exactly what its imports are evaluated with, and a verdict for every import (no violation means permitted).
- **The allowed pairs are missing.** The analysis can't stand in for them, and `/api/config` has them only as grouped rules, from a separate load of the file.
- **Nothing else is computed either:** which relationships permit a particular import (`permittedBy`), per-file provenance, and the namespaces in use.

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

The layer modes, focus and presets above are inputs to the roadmap's [interaction design](architecture-editor-roadmap.md#design-the-workspace-interactions), not decisions. In particular, the import layer's modes and its default presentation stay open until then (*Agreed (step 2 discussion)*).

**State ownership.** The workspace state is frontend presentation state: layer toggles, the selection, expanded folders and, later, drafts. It refers to things only by stable identities (see [How a selection refers to nodes and imports](#how-a-selection-refers-to-nodes-and-imports)), so it survives a refetch of the data.

- **Agreed (step 2 discussion):**
  - It never becomes a second source of truth for backend data. The analysis is refetched when a project is loaded or reloaded, and stays authoritative.
  - It has different scopes. Some belongs to the project being viewed, as selection does. Some may be shared across projects, so that switching projects doesn't reset it; layer toggles are a possible example.
- **Decided and implemented (step 2a):** stores in `src/stores/`, one module per scope. `pageNavigation` is global, and `projectWorkspace` holds each project's state keyed by project id, including the import layer's toggle for now. State survives navigating away and back, and nothing persists across a reload. The rules are in the frontend's [`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules). (An earlier proposal kept all of it in one place per project page; the scopes above replaced that.)

**Open:** the set of presets.

## Allowed relationships in the workspace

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

**Proposal.** The set of allowed pairs comes from the backend, in the analysis, computed from the same load of `depend.json` as the memberships. It is the read-only part of the read model ([mutation design, *Open decisions*, D5](../../docs/config-server-mutation-design.md#5-open-decisions)), and it is built with the relationship layer (roadmap, [step 4](architecture-editor-roadmap.md#step-4-show-namespaces-and-allowed-relationships)).

Grouped rules are a compact notation for a set of pairs: `{ "namespaces": ["ui", "api"], "allowImports": ["shared"] }` means two pairs ([mutation design, *D4*](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations)). The pairs still come from the backend, for three reasons:

- **The analysis can't stand in for them.** A permitted import doesn't say which pair allowed it, and a pair that no import uses leaves no trace.
- **One load.** Pairs expanded from `/api/config` and memberships from `/api/analysis` could describe two different versions of the file.
- **One definition.** The exposed pairs and the rule evaluation (`find_violations`) share one definition of what the rules allow, so they can't drift apart (*Agreed (2026-12-10)*).

**Agreed (2026-12-10).** The read-only workspace needs no backend list of namespaces. Its namespace selector lists the names observed in the analysis: those in file memberships and in the allowed pairs. Whether a name is "in use" in [D4b](../../docs/config-server-mutation-design.md#d4b-namespace-operations)'s sense is judged on the backend's view of the classifications. That matters for editing, not for reading (roadmap, [*The namespace "in use" list*](architecture-editor-roadmap.md#the-namespace-in-use-list)).

How relationships connect to imports in the workspace:

- **First:** a selected relationship can highlight its members, which is a lookup on the analysis's memberships.
- **Later:** showing *which imports a relationship permits* needs information about the permitting relationships (see [Insights](#insights-unused-and-redundant-permissions), and the roadmap's [*`permittedBy` and the consequences of a relationship*](architecture-editor-roadmap.md#permittedby-and-the-consequences-of-a-relationship)). Without it, the frontend would have to evaluate rules.

**Open:**

- the lane's design and whether it is adopted;
- the allowed pairs' field name and how it enters the contract (roadmap, [step 4](architecture-editor-roadmap.md#step-4-show-namespaces-and-allowed-relationships)).

An interim expansion of raw rules in the frontend, before the backend provides the pairs, was considered and dropped. It would combine two loads of the file, and put a second definition of the rules beside `find_violations`. Those are the reasons above (roadmap, [*How this roadmap has changed*](architecture-editor-roadmap.md#how-this-roadmap-has-changed)).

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

**Agreed (2026-12-10).** Folder labels are presentation metadata, not entries in the namespace selector, which lists the names in file memberships and allowed pairs ([*What the frontend needs from the backend*](#what-the-frontend-needs-from-the-backend)). They remain available to the display, for example for how a collapsed folder is shown.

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
- **Imports are evidence, never handles.** An import can be selected and inspected, never dragged or deleted. A forbidden import may *offer* an action such as "Allow ui → domain". The action creates a relationship; the import itself is never the edited object. With several memberships on either side, the action offers each combination explicitly. The combinations come from the two files' memberships. The forbidden verdict already says that none of them is allowed, so offering them evaluates no rules.
- **Typed references.** Every interactive element refers to what it represents: a group of imports, a relationship `(A, B)`, a node. Operations accept only the kind they act on, so the type checker rules out "delete an import".
- **Consequences come from the backend.** After an operation the frontend refetches. Affected imports show as pending until the new analysis arrives. Nothing predicts new verdicts in the frontend.
- **Previews return the same shapes as the reads.** If previews exist, a preview is the analysis and read model as they would be after the operation. The workspace can then show "before and after" with the renderers it already has, and needs no second model of the project.
- **Undo.** It is exact for relationships, because Allow and Disallow are idempotent inverses. It isn't for classifications, where precedence can change.
- **Rewiring** is a Disallow plus an Allow that must apply together, so it needs batches ([mutation design, D9](../../docs/config-server-mutation-design.md#5-open-decisions)).

**Open:**

- **The safety model.** Modeless editing with undo, an explicit edit mode for drag gestures, or staged changes (compose, preview, apply as one batch).
- **Undo for classifications.**
- **Whether namespace drafts exist.** A namespace exists only through classifications or relationships that use it, so a "new, empty namespace" could only be a draft held in the frontend until its first use.

## Insights: unused and redundant permissions

**Agreed.** The aim is eventually to show allowed relationships that no import uses, and possibly redundant or overly broad ones, so the configuration can be tightened over time rather than only checked. Room for backend-provided usage information is kept; implementation is deferred.

**What it needs.** Today the backend decides, for each import, whether some combination of memberships is allowed, stopping at the first rule that allows it, and keeps nothing about permitted imports (Fact, `find_violations`).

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
- the read model: the allowed pairs; for editing, the names in use and provenance;
- analysis and verdicts;
- `permittedBy` and any usage information;
- validation;
- applying operations and writing the file;
- previews.

**The frontend:**

- the queries;
- the workspace state: toggles, selection, expanded folders, drafts;
- derived display data: grouping, lifting, folder totals, member lookups, the namespace selector's names;
- layout and geometry;
- interaction;
- issuing operations and refetching afterwards.

The synchronisation cycle:

```text
depend.json (the only source of truth, on disk)
   │ read: one load per response                ▲ intent operations (batches)
   ▼                                            │
backend: read model + analysis ─────────────────┘ validates, applies, writes
   │                                            ▲
   ▼                                            │
frontend: queries → derived display data → workspace ─ user actions
```

**Proposal: one load, not a version token, for reading.** An earlier form of this plan put a version on every read, so that the data shown together describes one version of the file. The roadmap's investigation found that the read-only workspace doesn't need one if the allowed pairs are computed from the same load as the analysis ([roadmap, step 4](architecture-editor-roadmap.md#step-4-show-namespaces-and-allowed-relationships)). Whether writes need a version guard, to detect a file changed in the meantime, is a separate open question: the mutation design's [D6](../../docs/config-server-mutation-design.md#5-open-decisions).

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

### How a selection refers to nodes and imports

**Agreed (step 2 discussion), as direction.** A node is identified by its node id. A group of imports is identified by a set of source–target node-id pairs, never by edge ids. The reason is that today's connectors and the aggregated connectors of collapsed folders should refer to the same underlying selection.

**Fact (docs).** A node id is the node's path relative to its project, stable while the path doesn't change. An edge id is valid only within one response. Two imports of the same file are two edges ([contract, *Node ids, edge ids and positions*](../../docs/config-server-api.md#node-ids-edge-ids-and-positions) and [*Edges*](../../docs/config-server-api.md#edges)). **Fact (code):** `dependencyConnectors` already groups edges by their pair of node ids and keys each connector by that pair, never by an edge id.

**Proposal: the identity model.** It says what a selection holds, not where it is kept or how it is shown. Where it is kept was decided in step 2a: the project workspace store, since node ids mean something only within their project ([`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules)). How it is shown is the interaction design's (roadmap, [*Design the workspace interactions*](architecture-editor-roadmap.md#design-the-workspace-interactions)).

- **A pair** is an ordered `(sourceId, targetId)` of file node ids. It stands for every import from the source file of the target file, however many edges that is today. A self-import is the pair `(a, a)`.
- **A group of imports** is a set of pairs. Today's connector is one pair. An aggregated connector is the set of pairs below it.
- **What a selection holds** is identities only. Everything else is derived from the current analysis whenever it is read: the edges, their verdicts, counts and the connectors that show the pairs. After a refetch, a selection shows the imports as they are now.
- **Other kinds** keep the identities already agreed: a namespace by its name, an allowed relationship by `(A, B)`, a classification by slot and pattern text ([mutation design, D2, D4 and D4b](../../docs/config-server-mutation-design.md#4-agreed-decisions)). No other kind is selectable yet; they arrive with step 4.
- **Scope.** Deduction: node ids are relative to their project, so a selection is meaningful only within the project it was made in. That matches the agreed scope of selection in [*State ownership*](#the-workspace-one-page-several-layers).

Example. `src/ui/Button.tsx`, `src/ui/Form.tsx` and `src/ui/List.tsx` each import `src/domain/User.ts`; `Button.tsx` imports it twice.

```text
today:            three connectors; Button's shows ×2
select Button's:  { (src/ui/Button.tsx, src/domain/User.ts) }

src/ui collapsed: one connector src/ui → User.ts, ×4
select it:        { (Button, User), (Form, User), (List, User) }
expand src/ui:    the same set: three connectors, all selected

refetch after Form.tsx stops importing User.ts:
                  the set is unchanged; (Form, User) now has no imports
```

**Open details:**

- **One import among several.** A pair stands for all imports between two files. If one of them must be singled out, for example to hover a particular violation at its line, an edge id can't identify it across a refetch. The candidate is the edge's own data (specifier and location), which changes as the file is edited.
- **Unresolved imports** (`targetId: null`) have no target node, so no pair. Today they have no connector either. Whether they can be selected, and by what (the source and the specifier, say), is open.
- **Pairs that no longer exist.** After a refetch, a pair may have no imports, or name a file that was moved or deleted. It could be dropped from the selection, kept and shown as empty, or the selection could be cleared.
- **Partly covered connectors.** When a set holds only some of the pairs below an aggregated connector, for example one file's pair and then its folder is collapsed, the connector covers the selection partly. How the derivation reports that is a question for step 3; how it looks is a question for the interaction design.
- **Single or multiple selection**, and whether a node and a group of imports can be selected together. A question for the interaction design; each selected thing keeps its own identity either way.

## Order of work and open decisions

This plan says what the workspace should be and why. It doesn't say in which order to build it. That is the [working roadmap](architecture-editor-roadmap.md)'s job: it turns this plan into numbered steps, says for each one what it depends on, what it can proceed without and what it delivers, and lists the capabilities (such as `permittedBy`, provenance and previews) that are built only when a feature first needs them.

The roadmap also says when each question this plan leaves open has to be answered ([*Decisions to make later*](architecture-editor-roadmap.md#decisions-to-make-later)). The questions themselves, and their options, stay explained in the sections above.

## When this plan has served its purpose

As the roadmap's steps are completed, what they establish moves to its authoritative home:

- behaviour and API changes to the contract and `design.md`;
- the frontend's structure and working rules to `../CLAUDE.md` and the code's own comments;
- editing decisions to the mutation design, and from there, when it is approved, to the contract and `design.md`.

When nothing in this plan remains that isn't recorded elsewhere, it can be removed, by agreement, together with the roadmap.
