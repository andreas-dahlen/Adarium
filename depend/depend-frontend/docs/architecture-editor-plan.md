# Architecture editor: intermediary plan

**Working document: a plan, not a specification.** Written on 2026-12-10 from an investigation of the code and a design discussion held on 2026-12-09 and 2026-12-10. The direction marked *Agreed* below was agreed in that discussion. Revised later on 2026-12-10 after a discussion of the roadmap's step 2, which agreed the direction for workspace state, selection identity and vocabulary (marked *Agreed (step 2 discussion)*). Revised again later the same day, when step 2b decided the selection identity model (marked *Decided (step 2b)*), and when step 2c confirmed the vocabulary without changing any term (marked *Decided (step 2c)*). Revised once more when step 2d's spike tried a separate hit surface for connectors and recorded its finding, and again when the review adopted that approach (marked *Decided (step 2d)*, in [*Pointing at a connector*](#pointing-at-a-connector)). Revised later on 2026-12-10, when step 3's design review decided how folders collapse and how imports are lifted (marked *Decided (step 3)*, in [*Collapsible folders and scale*](#collapsible-folders-and-scale)). That design was implemented later the same day. Nothing in this plan beyond [Where things stand today](#where-things-stand-today), the step 2d spike, step 3 and the allowed pairs is implemented. The allowed pairs were the plan's one contract change: `allowedPairs` in `/api/analysis`, delivered on 2026-12-13. When a step of the [roadmap](architecture-editor-roadmap.md) is done, the findings and decisions that still matter move into their authoritative homes (see [When this plan has served its purpose](#when-this-plan-has-served-its-purpose)).

This plan keeps the vision, the concepts and the design rationale. The order of frontend work is in the [working roadmap](architecture-editor-roadmap.md), and backend and API work is in depend's root [roadmap](../../docs/roadmap.md). The working roadmap says which step comes next, what each step depends on, when it can start, and when each open question has to be decided (see [Order of work and open decisions](#order-of-work-and-open-decisions)).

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

**Fact (code and docs), 2026-12-10; the last row updated 2026-12-13.** The terms in use for imports and the configuration:

| What it describes | `design.md` | CLI | LSP | API | Frontend code |
|---|---|---|---|---|---|
| An import with no violation | "allowed" | not reported | not reported | no violation on the edge | status `allowed` |
| Both sides classified, no rule allows the import | "disallowed", kind `disallowed-import` | code `disallowed-import`: "Source … cannot import dependency …" | "Import violates namespace dependency rules." | `kind: "disallowed-import"` | status `disallowed` |
| A side has no namespace | "unclassified", kinds `undefined-*` | codes `undefined-*`; messages say "has no namespace", and use "unassigned source" and "unassigned dependency" as fallback labels | "has no namespace defined" | `kind: "undefined-…"` | status `unclassified` |
| Namespace A may import namespace B | a rule, `allowImports`; expanded, an "allowed pair" | — | — | `allowedPairs` (`AllowedPair`), from `/api/analysis`; `NamespaceRule`, from `/api/config` | — |

What the comparison shows:

- The frontend's statuses already follow `design.md`'s words.
- The backend's surfaces differ among themselves in places:
  - a missing namespace is "unclassified" in `design.md`'s prose, `undefined-*` in the codes, and "unassigned" in the CLI's messages, which use "unassigned source" and "unassigned dependency" as fallback labels for a side with no namespace in three of the four violation messages (all but `undefined-both-namespaces`, in `src/violations/describe_violation.rs`);
  - `design.md` uses "disallowed" for both kinds ("Dependencies involving unclassified files are disallowed"), while `disallowed-import` is only one of them;
  - the relationship in the configuration is a "rule" in `design.md`, an "allowed pair" in the mutation design ([D4](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations)), and an "allowed relationship" in this plan. Since 2026-12-13, `design.md` and the API also say "allowed pair" for a rule's expansion (see *What it means for step 4* below).
- "Allowed" is used both for an import and for what rules allow. That overload is in `design.md` itself, not only in the frontend.

**Proposal, superseded as a frontend change.** An earlier form of this plan proposed reserving **allowed relationship** for the configuration, and naming import verdicts **permitted**, **forbidden** and **unclassified**. *Permitted* and *forbidden* appear on no other surface, so under the agreed principle they could only be adopted as a change on every surface, not in the frontend alone. This plan and the roadmap still use *permitted*, *forbidden* and *allowed relationship* in their prose, and the roadmap names a capability `permittedBy`. Those words weren't changed in this revision: read *permitted* as "no violation" and *forbidden* as `disallowed-import`. They aren't adopted terms.

**Decided (step 2c, 2026-12-10).** No term is changed. The decision confirms the frontend's vocabulary and the principle that governs future changes. It doesn't confirm every term the backend uses today:

- **The frontend's vocabulary is confirmed.** Its statuses `allowed`, `disallowed` and `unclassified` follow `design.md`. The frontend introduces no terms of its own that differ from the rest of the application.
- **The differences between the backend's surfaces are acknowledged and left as they are.** The comparison above records them; this decision doesn't make `design.md`, the CLI, the LSP and the API consistent with one another.
- **A future change of a term is a deliberate decision across the surfaces.** It covers every surface the term appears on and every contract it touches: `design.md`, the CLI's codes and messages, the LSP's messages, the API's `kind` values and the generated types, including the violation kinds `disallowed-import` and `undefined-*`. It is a piece of work of its own, not part of a frontend step. None is planned.

The principle is a working rule in depend's [`CLAUDE.md`, *Working rules*](../../CLAUDE.md#working-rules), so that it applies to every surface, not only this plan.

**What it means for step 4.** The allowed pairs' field, which the roadmap's [step 4](architecture-editor-roadmap.md#step-4-show-namespaces-and-allowed-relationships) needs, added a term to the API contract, so its name fell under this principle: it was chosen as a term of the whole application, not of the frontend. This decision didn't choose between the names already in use; the name was decided with the field. The term is **allowed pair**: `allowedPairs` in `/api/analysis` ([contract, *Allowed pairs*](../../docs/config-server-api.md#allowed-pairs)), defined in `design.md`'s [*Rule Evaluation*](../../docs/design.md#rule-evaluation). This plan's "allowed relationship" is prose for the same thing.

## Where things stand today

**Fact (code), 2026-12-10.** The import layer described here was committed on 2026-12-10 (`7902072`).

**The frontend:**

- `pages/Project.tsx` loads `GET /api/analysis` only. Its view state lives per project in `stores/projectWorkspace.ts` (since step 2a, later on 2026-12-10): `showDependencies` (default on, behind a checkbox), since step 3 the collapsed folders' ids, and since 2026-12-11 three visibility switches (see [*The workspace: one page, several layers*](#the-workspace-one-page-several-layers)).
- `workspace/FileTree.tsx` renders the nodes as wrapping flex rows. Boxes show the node's name and kind, and carry `data-node-id`. The filesystem connectors are one SVG path under the boxes: `measureGroups` measures the boxes, and `workspace/filesystem/routeConnectors.ts` routes the path. Since step 3, folders collapse; see [*Collapsible folders and scale*](#collapsible-folders-and-scale) for the pieces.
- The import layer is a separate SVG above the boxes:
  - `workspace/imports/dependencyConnectors.ts` lifts resolved edges to their visible ends (since step 3), groups them by visible source and target, keeps the original edges and their file pairs, and reads each edge's status from its violation;
  - `workspace/imports/routeDependencies.ts` computes the curves from measured boxes;
  - `workspace/imports/DependencyLayer.tsx` renders them. Since step 2d, a separate, invisible hit surface takes the pointer. Its only behaviour is experimental hover feedback ([*Pointing at a connector*](#pointing-at-a-connector)).
- `workspace/layout/observeLayout.ts` is the shared redraw trigger, and `workspace/layout/measureBox.ts` the shared way a box is measured.
- Namespace data is in the analysis (each file's `namespaces: { file, folder }`, each folder's `namespace`) but **is not displayed**.
- `api/getConfig.ts` exists but **nothing calls it**, so the frontend never sees the rules in their grouped form.

**The backend**, in summary. The detailed findings, and what follows from them, are in the mutation design's [*What the analysis tells a client today*](../../docs/config-server-mutation-design.md#what-the-analysis-tells-a-client-today). The roadmap's [*What the backend investigation established*](architecture-editor-roadmap.md#what-the-backend-investigation-established) says where the rest went.

- Three read endpoints: `GET /api/projects`, `/api/analysis`, `/api/config` (`src/api/api_router.rs`).
- **Nothing can write.** No endpoint may write until a per-launch token and a `Host` check exist.
- `/api/analysis` carries the backend's resolved view of a project, including each file's memberships and each folder's label. `/api/config` returns `depend.json` as parsed, with rules in their grouped form.
- **The analysis already explains each import's verdict.** It gives every file's memberships in both slots, which are exactly what its imports are evaluated with, and a verdict for every import (no violation means permitted).
- **The allowed pairs** were missing on 2026-12-10: the analysis can't stand in for them, and `/api/config` has them only as grouped rules, from a separate load of the file. Since 2026-12-13, `/api/analysis` carries them as `allowedPairs`, from the same load as the memberships ([contract, *Allowed pairs*](../../docs/config-server-api.md#allowed-pairs)).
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
- the always-expanded tree. Since done: step 3 made folders collapsible ([*Collapsible folders and scale*](#collapsible-folders-and-scale));
- the `allowed` vocabulary. Since reconsidered: step 2c kept it, because it follows `design.md` ([*Vocabulary*](#vocabulary));
- the name `DependencyLayer`, before a second, configuration-level layer exists.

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

**Implemented (2026-12-11), provisional: visibility switches by status.** Three independent switches, all on by default, choose which kinds of import and folder indicator are drawn. They are presentation only, and they sit beside *Show dependencies*, which still hides the whole connector layer:

| Switch | Imports drawn | Collapsed-folder indicators |
|---|---|---|
| *Disallowed imports* | status `disallowed` | `disallowed-import` records in the violation count and outline |
| *Unclassified (no namespace)* | status `unclassified` | `undefined-*` records in the violation count and outline; the count of files with no namespace, kept separate |
| *Allowed imports* | status `allowed` | none |

*Enable all* and *Disable all* set the three switches together; they are an action, not a fourth setting. The switches live in the project workspace store, like the rest of the per-project state.

The derivations still derive everything: `dependencyConnectors`' output is unchanged, and `collapsedFolderIndicators` only gained counts by status (`violationCounts`). Then `workspace/imports/shownConnectors.ts` and `workspace/filesystem/shownFolderIndicators.ts` filter their results just before drawing. A connector is filtered by its imports, not by its colour. Take the example in [*Collapsible folders and scale*](#collapsible-folders-and-scale): with *Allowed imports* off, the `src/ui → User.ts` connector stays, narrowed to Form's disallowed import; with *Disallowed imports* off, it stays as 3 allowed imports; it disappears only when both are off. A narrowed connector keeps its key and is rebuilt from its remaining imports by the same function as a full one (`connectorOf`), so its status, counts and pairs describe what is drawn. Nothing stores a selection yet; whether a selection should include imports that are hidden is the interaction design's question.

These switches are not the import layer's modes above. Those, the presets and the final controls are still open.

**State ownership.** The workspace state is frontend presentation state: layer toggles, the selection, expanded folders and, later, drafts. It refers to things only by stable identities (see [How a selection refers to nodes and imports](#how-a-selection-refers-to-nodes-and-imports)), so it survives a refetch of the data.

- **Agreed (step 2 discussion):**
  - It never becomes a second source of truth for backend data. The analysis is refetched when a project is loaded or reloaded, and stays authoritative.
  - It has different scopes. Some belongs to the project being viewed, as selection does. Some may be shared across projects, so that switching projects doesn't reset it; layer toggles are a possible example.
- **Decided and implemented (step 2a):** stores in `src/stores/`, one module per scope. `pageNavigation` is global, and `projectWorkspace` holds each project's state keyed by project id, including the import layer's toggle for now. State survives navigating away and back, and nothing persists across a reload. The rules are in the frontend's [`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules). (An earlier proposal kept all of it in one place per project page; the scopes above replaced that.)

**Open:** the set of presets.

### Pointing at a connector

**Decided (step 2d, review, later on 2026-12-10): the separate hit surface is adopted, with adjustments reserved for the interaction design.**

- `DependencyLayer` keeps a separate group of invisible hit paths, one per connector, as the architecture for pointing at connectors.
- The visible paths stay pointer-inert: they render and take no pointer events.
- The hit paths share their visible counterparts' `ConnectorGeometry`, from the same routing result. Nothing computes connector geometry twice.
- The existing drawing order is kept: the hit paths follow the connectors' order, so the more severe connector is on top for the pointer as well as on screen (see *Ordering* below).
- The 12px hit width is provisional. The interaction design can change it.
- The spike's local hover state and its styles are experimental. They are not the implementation of interaction state, which the interaction design decides.

**Left for later**, each recorded where it is decided:

- pointer priority where a hit area covers a box, the visual priority of selection and hover over severity, the final hit tolerance, and keyboard and screen-reader access, all in the roadmap's [interaction design](architecture-editor-roadmap.md#design-the-workspace-interactions);
- self-imports: the backend never reports one ([`design.md`, *Analysed Imports*](../../docs/design.md#analysed-imports)), so the self-loop goes ([roadmap, *Remove the self-loop*](architecture-editor-roadmap.md#remove-the-self-loop)).

The finding that led to the decision follows. Its results and limitations stand as recorded.

**Finding (step 2d spike, later on 2026-12-10).** The spike tested whether curved import connectors can take the pointer without the visible picture taking it, before any interaction is designed on top of them. It recommended adopting the separate hit surface, with the adjustments below.

**What was built.** `DependencyLayer.tsx` draws a second group after the picture: one invisible path per connector, 12px wide, that opts back into pointer events (`pointer-events: stroke`). The visible paths still take none. Both groups read the same `geometry` signal, so there is one routing per redraw and the hit path's `d` is the visible path's `d`. Both groups follow the connectors' order, so the hit paths are stacked in drawing order too. The only behaviour is hover feedback: the connector under the pointer is drawn at full strength and double width. That state lives in the layer and is lost when the pointer leaves; no store, selection or inspector is involved.

**How it was verified.** In headless Chromium, with `document.elementFromPoint` for hit-testing and real mouse moves for the hover wiring. The baseline was the layer as committed (`HEAD`), run side by side on the same API. The projects were `depend-frontend` (48 nodes, 50 connectors, the largest project under `~/dev` with a `depend.json`), a small fixture, and a synthetic project with 1,600 connectors for scale.

| Criterion | Result |
|---|---|
| Hit tolerance | Within 5.5px of a curve the pointer picks out that connector, and from 6.5px it picks out nothing: on `depend-frontend`, all 749 points in range and none of the 642 beyond. A self-loop behaves the same, but could be tested only synthetically (below). |
| Boxes underneath | More than 8px from any curve, every sampled point reaches its box (582 of 582 on `depend-frontend`). Within the hit width of a curve, the curve takes the pointer, also over a box: 95 of 720 sampled box points on `depend-frontend`. |
| Crossings | Where hit strokes overlap, the one drawn last wins, and that is the more severe connector: on `depend-frontend`, all 160 crossings, 72 of them between different statuses. On 1,600 connectors, all 26,410 crossings away from path ends. |
| Geometry | After resizes that re-wrapped the tree and moved every curve, hit and visible paths still have identical path data, and the hit-test lands on the moved curve. |
| No-hover appearance | Never-hovered pages are pixel-identical to the baseline. After a hover, Chrome's partial repaint leaves faint anti-aliasing differences along the curves. The baseline shows the same differences when the same region is repainted, and a full repaint removes them. |
| Performance | No noticeable cost on `depend-frontend` (production builds, two runs each): layer mount 31ms with and without the hit surface, 10 resizes 73–76ms of main-thread time without it and 75–78ms with it, and about 0.2ms more per mouse move. |

**Ordering.** Severity ordering already existed: `dependencyConnectors` sorts connectors by status, allowed first, so the hit surface inherits it and the spike adds no ordering policy. Within one status, the order is the order of the connectors' first edges in the analysis: deterministic, but not meaningful. Whether, say, a selected connector should take the pointer before a more severe one is for the interaction design.

**Limitations.**

- **The hit area covers boxes.** Within 6px of a curve, a box no longer gets the pointer. Today boxes have no handlers, so the only change is the cursor and where text selection can start. Once boxes are interactive, the interaction design has to decide who wins near a box, for example by trimming the hit path where it crosses its own ends' boxes.
- **Ends are flat.** A hit stroke stops at the box border, so its area ends square there; the arrowhead lies on the path and is covered. Count labels sit on the curve and are covered too.
- **Self-loops can't be tested on real data.** The backend never reports a self-import, which `design.md` has since specified ([*Analysed Imports*](../../docs/design.md#analysed-imports)). So a self-loop was added to an analysis response in the test browser. It is hit within 5.5px, and a point on the inside of its tight bend can be near both sides at once, which still picks the same loop.
- **Keyboard and screen-reader access** were not attempted. The layer is still `aria-hidden`, and access is a question for the [interaction design](architecture-editor-roadmap.md#design-the-workspace-interactions).

**Scale.** On the synthetic project with 1,600 connectors, the hit surface costs about 8–18ms more per layer mount (63ms without it) and roughly 5–25ms more main-thread time per resize; hit-testing itself is no slower. Two things showed up only at that size:

- **Hover state must be keyed.** A first version compared every connector against one hovered key, so each hover change re-ran a binding per connector: 8.8s of script for 300 mouse moves in a development build. Keying it by connector (`createProjection`) cut that to 0.15s in the same build. The same applies to any later hover or selection state, wherever it is kept, as the `HUGE_FAN_OUT` diagnostic advises.
- **The geometry signal's subscribers double.** Each connector's visible path and hit path both read `geometry`, so 1,600 connectors give 3,200 subscribers, and Solid's development build warns `HUGE_FAN_OUT` from 2,000. The work is real but small, since a redraw moves every path anyway.

The hover highlight itself costs about 5.5ms per mouse move at that size, because Chrome repaints the large layer; without the highlight rules, a mouse move costs only about 0.3ms more than without the hit surface. That cost belongs to the spike's feedback, not to the hit surface.

**What to keep.** The structure is the basis for the eventual interaction surface: a separate hit group, drawn from the same geometry, in the connectors' order, with pointer events only on the hit paths. The hover signal and its styles are scaffolding, to be replaced when the interaction design decides what hover and selection do. The review adopted both points (above). If many more connectors become likely, one adjustment is worth weighing in the interaction design: drawing each connector's hit path in its own `<g>`, after its visible path, keeps the same stacking and reads the geometry once per connector. A separate group remains easier to reorder or switch off independently.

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

**Delivered (2026-12-13).** The set of allowed pairs comes from the backend, in the analysis (`allowedPairs`, [contract, *Allowed pairs*](../../docs/config-server-api.md#allowed-pairs)), computed from the same load of `depend.json` as the memberships. It is the read-only part of the read model ([mutation design, *Open decisions*, D5](../../docs/config-server-mutation-design.md#5-open-decisions)).

Grouped rules are a compact notation for a set of pairs: `{ "namespaces": ["ui", "api"], "allowImports": ["shared"] }` means two pairs ([mutation design, *D4*](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations)). The pairs still come from the backend, for three reasons:

- **The analysis can't stand in for them.** A permitted import doesn't say which pair allowed it, and a pair that no import uses leaves no trace.
- **One load.** Pairs expanded from `/api/config` and memberships from `/api/analysis` could describe two different versions of the file.
- **One definition.** The exposed pairs and the rule evaluation (`find_violations`) share one definition of what the rules allow, so they can't drift apart (*Agreed (2026-12-10)*).

**Agreed (2026-12-10).** The read-only workspace needs no backend list of namespaces. Its namespace selector lists the names observed in the analysis: those in file memberships and in the allowed pairs. Whether a name is "in use" in [D4b](../../docs/config-server-mutation-design.md#d4b-namespace-operations)'s sense is judged on the backend's view of the classifications. That matters for editing, not for reading (roadmap, [*The namespace "in use" list*](architecture-editor-roadmap.md#the-namespace-in-use-list)).

How relationships connect to imports in the workspace:

- **First:** a selected relationship can highlight its members, which is a lookup on the analysis's memberships.
- **Later:** showing *which imports a relationship permits* needs information about the permitting relationships (see [Insights](#insights-unused-and-redundant-permissions), and `permittedBy` among the root roadmap's [backend capabilities](../../docs/roadmap.md#built-when-a-feature-needs-them)). Without it, the frontend would have to evaluate rules.

**Open:**

- the lane's design and whether it is adopted.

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

**Decided (step 3, design review, later on 2026-12-10), and implemented later the same day.** Any folder except the root can be collapsed. Collapsing hides the folder's descendants and leaves the folder visible, and imports whose ends are hidden are drawn to the folder instead. Expanding restores the tree and the file-level connectors. The pieces, and who owns each:

- **Collapsed state.** All folders are expanded by default. The project workspace store (`projectWorkspace`) keeps the ids of the collapsed folders, per project, so the state survives a refetch. Collapsing an outer folder doesn't change the folders inside it: expanding the outer folder again shows each inner one collapsed or expanded as it was. The root `"."` can't be collapsed. A stored id that no longer names a folder is ignored, and reading never removes it (the store rule "Reading never writes").
- **Which visible node stands for each node.** A pure derivation maps every node in the tree to the node that represents it on screen: the node itself if it is visible, otherwise its nearest visible ancestor. That ancestor is the outermost collapsed folder above it, because a hidden node routes to its parent, and a hidden parent to its own parent, until a visible node is reached. The derivation uses only `parentId` and the collapsed ids. Because the contract lists nodes parent first, one pass over them is enough. Nothing in it assumes that the graph draws only files, or that a node has a box, so another way of drawing the graph could reuse it.
- **Lifting and aggregation** happen in the pure connector derivation (`dependencyConnectors`), which uses that map. Each import's ends are replaced by their representatives, and imports are grouped into one connector per visible source and target. A connector:
  - is coloured by the worst status among its imports;
  - keeps counts by status;
  - counts imports (edges), not distinct pairs of files;
  - keeps its underlying edges and its file-to-file pairs `(sourceId, targetId)`. The visible folder ends are presentation only and never replace the pairs as the connector's identity ([*Imports: pairs and groups*](#imports-pairs-and-groups)).

  Example: `src/ui/Button.tsx` imports `src/domain/User.ts` twice, `src/ui/Form.tsx` and `src/ui/List.tsx` once each, and Form's import is disallowed. With `src/ui` collapsed, that is one connector from `src/ui` to `User.ts`, coloured disallowed, counting 4 imports: 3 allowed and 1 disallowed. Its pairs are `(Button, User)`, `(Form, User)` and `(List, User)`. Expanding `src/ui` gives three connectors again.
- **Imports within a collapsed folder,** whose two ends are represented by the same folder, aren't drawn: no direction and no self-loop. Their data is kept, so expanding the folder restores their connectors, and what they contribute shows in the folder's indicators (next item). A file never has an import of itself to draw: the backend doesn't report self-imports ([`design.md`, *Analysed Imports*](../../docs/design.md#analysed-imports)), and the code that still draws one is removed in [*Remove the self-loop*](architecture-editor-roadmap.md#remove-the-self-loop).
- **Folder indicators** come from a separate pure derivation, independent of the connectors. A collapsed folder shows two counts, kept as distinct concepts and never added together:
  - **Violations:** the violations of imports written in its descendant files, including unresolved imports, which have no connector. A violation belongs to the source file of its import (contract, [*Three separate relationships*](../../docs/config-server-api.md#three-separate-relationships)), so a violation of an import *into* the folder from outside is counted at the importing file, and shows on the lifted connector instead.
  - **Files with no namespace:** its descendant files whose `namespaces` is `null`, which `design.md` calls *unclassified*. This is membership, not a diagnostic. It is counted separately because such a file can have no violation at all, for example when it imports nothing.

  Statuses are read from violations as everywhere else, never evaluated.
- **Visual treatment, provisional.** A collapsed folder gets an outline in the worst status among its violations, and shows the two counts separately. The final treatment belongs to the roadmap's [interaction design](architecture-editor-roadmap.md#design-the-workspace-interactions).

**How it is implemented (step 3, later on 2026-12-10).** Each piece above is its own pure function with Vitest tests (in `src/test/`, which mirrors `src/`), and the components only compose them:

- `stores/projectWorkspace.ts` keeps `collapsedFolders`, a record of node ids, written by `setFolderCollapsed`.
- `workspace/filesystem/visibleRepresentatives.ts` maps each node to the node that stands for it.
- `workspace/imports/dependencyConnectors.ts` lifts through that map. A connector's `sourceId` and `targetId` are its visible ends, which `routeDependencies` draws unchanged; its `pairs` are the distinct file pairs in the order of their first edge, and its `counts` count edges by status.
- `workspace/filesystem/collapsedFolderIndicators.ts` gives each visible collapsed folder its violation records, their worst status, their counts by status (`violationCounts`, since the visibility switches) and its `unclassifiedFiles`. `workspace/filesystem/FolderBadges.tsx` draws the two counts; the outline is the box's own style in `FileTree.module.css`.
- `workspace/FileTree.tsx` leaves a collapsed folder's subtree unrendered, and redraws the filesystem connectors when the collapsed set changes as well as when the tree resizes, because collapsing doesn't always change the tree's size.

Provisional, like the visual treatment: the control is a disclosure button inside the folder's box, not a click on the box, so the box stays free for selection. The button lies above the dependency layer, because a connector's hit stroke passing over it otherwise took its click; that was seen in headless Chromium on `depend-frontend`. It settles pointer priority for that one control only. Who takes the pointer over the rest of a box is still the interaction design's question ([*Pointing at a connector*](#pointing-at-a-connector)).
- **Geometry and routing don't know about collapsing.** They receive connectors between nodes that have boxes, as they do today.
- **No selection in step 3.** Step 3 adds no selection state or behaviour. When selection exists, how much of a connector is selected (`none`, `some` or `all` of its pairs) is a separate pure calculation over the connector's pairs, not part of the connector derivation. Selecting an aggregated connector selects its pairs, so the selection stays meaningful when the folder is expanded ([*Deferred questions*](#deferred-questions)).

**Proposal, still open:**

- **Expanding along the path to the selection.** Proposed earlier as a default, it is left to the interaction design, together with selection.
- **Allowed relationships** anchored to namespaces aren't affected by collapsing. Highlights of members inside a collapsed folder become counts on it. This is decided with step 4.
- **Virtualisation** would mean replacing the CSS layout with computed positions, which is a large change. Collapsing is expected to carry the tree a long way. The geometry code already works from a map of measured boxes, which keeps that option available.

**Open:** whether virtualisation is ever needed.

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

**Proposal: one load, not a version token, for reading.** An earlier form of this plan put a version on every read, so that the data shown together describes one version of the file. The roadmap's investigation found that the read-only workspace doesn't need one if the allowed pairs are computed from the same load as the analysis ([roadmap, step 4](architecture-editor-roadmap.md#step-4-show-namespaces-and-allowed-relationships)). They are, and the contract promises it. Whether writes need a version guard, to detect a file changed in the meantime, is a separate open question: the mutation design's [D6](../../docs/config-server-mutation-design.md#5-open-decisions).

**Identity: *Decided (step 2b)*.** The rows for namespaces, relationships and classifications record decisions of the mutation design.

| Thing | Identity | Stable across refreshes |
|---|---|---|
| Node | Node id | Yes, while the file isn't moved |
| Namespace | Name | Yes, until renamed |
| Classification | Slot + exact pattern text ([D2](../../docs/config-server-mutation-design.md#d2-what-a-classification-is-and-how-precedence-is-expressed)) | Yes, while the pattern text is unchanged |
| Allowed relationship | `(A, B)` | Yes |
| Group of imports | A set of source–target node-id pairs | Yes, while both files keep their paths |
| One import | None stored. Its edge id is valid only within one response | **No** |
| Aggregated connector | A representation of a group: its pairs | Yes |

Selection, expanded folders and drafts store only stable identities. The model is decided in [How a selection refers to nodes and imports](#how-a-selection-refers-to-nodes-and-imports).

### How a selection refers to nodes and imports

**Decided (step 2b, 2026-12-10).** This section says what workspace state holds when it refers to a node or to imports, so that it means the same thing after a refetch, and whether it is shown by today's connectors or by a collapsed folder's aggregated connector. It doesn't say where the state is kept or how it is shown:

- Where it is kept was decided in step 2a: the project workspace store, since node ids mean something only within their project ([`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules)).
- How it is shown belongs to the interaction design (roadmap, [*Design the workspace interactions*](architecture-editor-roadmap.md#design-the-workspace-interactions)).

The rule that follows from it is in [`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules): state stores stable identities, never edge ids.

#### The identities, and who defines them

**Backend-owned identity doesn't require backend-generated ids.** The backend's domain already defines how things are told apart, and sends those identities in its responses. The frontend uses them as they are, and composes them only into pairs and sets. These are decided elsewhere, and 2b only refers to them:

| Thing | Identity | Decided in |
|---|---|---|
| File or folder | Node id: its path relative to the project | Contract, [*Node ids, edge ids and positions*](../../docs/config-server-api.md#node-ids-edge-ids-and-positions) |
| Namespace | Its name | Mutation design, [*Namespaces are names, not objects*](../../docs/config-server-mutation-design.md#namespaces-are-names-not-objects) and [D4b](../../docs/config-server-mutation-design.md#d4b-namespace-operations) |
| Allowed relationship | `(A, B)` | Mutation design, [D4](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations) |
| Classification | Slot + exact pattern text | Mutation design, [D2](../../docs/config-server-mutation-design.md#d2-what-a-classification-is-and-how-precedence-is-expressed) |

Under D2, changing a pattern's text changes the classification's identity (D3's *Replace pattern text* names the old text), and changing its namespace doesn't. Selecting classifications, namespaces and relationships is left until they become selectable, in step 4 and later.

**Fact (docs).** An edge id is valid only within one response, and two imports of the same file are two edges ([contract, *Edges*](../../docs/config-server-api.md#edges)). **Fact (code):** an edge id is the edge's position in the response's sorted list (`edge_id` in `src/api/get_analysis/link_to_edges.rs`), so after a refetch in which an earlier import was added or removed, a stored `e3` would name a different import without any error.

#### Why the backend issues no ids

Before 2b was accepted, an alternative was investigated: the backend assigns ids to namespaces and to groups of imports, and keeps them in a registry for the server's lifetime. It was rejected:

- **The API has no state to keep them in.** Fact (code): `ApiState` holds only the root and the exclusions, and contract §2 says queries have no side effects and read the current state from disk. With a registry, the same files would give different ids in each server instance.
- **An issued id can't be more stable than the key behind it.** The backend sees `depend.json` and the sources only as a snapshot per request. A namespace renamed in an editor looks exactly like one deleted and another created. The mutation design reached the same conclusion for declarations ([*Identity of a declaration or rule*](../../docs/config-server-mutation-design.md#identity-of-a-declaration-or-rule)).
- **Runtime ids are lost on restart**, which during development (`just dev-api`) happens on every Rust rebuild while the page keeps its state. Paths and names survive restarts.
- **The CLI and the LSP identify things by path and name.** Issued ids would exist only in the config server.

So there is no parallel identity system: no registry, no namespace or connector ids, no server-instance token and no persisted ids, until a concrete domain need appears.

#### Imports: pairs and groups

- **A pair** is the ordered `(sourceId, targetId)` of an edge's own ends: file node ids, never ancestors that collapsing lifts a connector to. Its two ends always differ, because the backend never reports a self-import ([contract, *Invariants*](../../docs/config-server-api.md#invariants)).
- **A pair identifies the relationship between two files, not a collection of import statements.** Read against an analysis, it stands for every resolved import, in that analysis, from the source file of the target file. When imports between those two files are added or removed, the pair shows the new ones after a refetch. Imports from other files are never part of it.
- **A group of imports** is a set of pairs, with no identity beyond them. A connector, today's or an aggregated one, is a visual representation of a group. Two connectors that show the same pairs refer to the same thing.
- **Which pairs a group holds is fixed when it is made; what each pair contains is read from the current analysis.** Selecting an aggregated connector selects the pairs below it at that moment. Each of those pairs then follows its own imports, but a pair that appears later under the same folders isn't added.
- **State holds identities only.** The edges, their verdicts, counts and the connectors that show them are derived from the current analysis whenever the state is read. A refetch alone never changes stored state.
- **Edge ids** are used only to join data within one response (violations and specifier warnings to their edges), never stored.
- **Scope.** Node ids are relative to their project, so a selection is meaningful only within the project it was made in, which matches [*State ownership*](#the-workspace-one-page-several-layers).

Example. `src/ui/Button.tsx` imports `src/domain/User.ts` twice, with `import { User } from '../domain/User'` and `export * from '../domain/User'`. `src/ui/Form.tsx` and `src/ui/List.tsx` import it once each.

```text
today:            three connectors; Button's shows ×2
select Button's:  { (Button, User) }                      resolves to 2 imports

each refetch below starts from that selection; the stored set never changes:
  a third import is added to Button.tsx:                  (Button, User) resolves to 3 imports
  one of Button's two imports is removed:                 resolves to 1 import
  src/ui/Card.tsx starts importing User.ts:               (Card, User) is another pair, not selected
  Button.tsx stops importing User.ts:                     resolves to no imports; still stored

src/ui collapsed: one connector src/ui → User.ts, ×4
select it:        { (Button, User), (Form, User), (List, User) }
expand src/ui:    the same set: three connectors, all selected
```

#### Identity versus state migration

Two questions, kept apart:

- **What identifies a thing** is decided: a file by its node id, a namespace by its name. Moving a file or renaming a namespace **changes its identity**. An old identity then resolves to nothing in the new analysis, like any other identity that no longer resolves.
- **What happens to workspace state when something is moved or renamed** is not decided here. Whether the application migrates state when the user performs such a change through it is an interaction or feature decision. The identity model neither requires migration nor rules it out.

#### What the model leaves out

- **Unresolved imports** (`targetId: null`) are outside it. They have no target node, so they have no pair, no connector and nothing to lift. They are reached through their source file. Scope warnings aren't edges, and are outside it too.
- **One import among several has no identity yet.** A pair stands for all imports between two files, and nothing identifies one of them across refetches. Fact (code): one file can import the same target twice with the same specifier (`parse_dependencies` records `export * from` as an edge of its own), so each candidate is imperfect:
  - the location changes with any edit above the import;
  - the specifier isn't unique;
  - the specifier with its ordinal among the pair's edges can shift to the other duplicate when one is removed.

  Transient presentation within the current rendering, such as hovering a violation at its line, needs no stored identity.
- **Grouping edges stays in the frontend** while it is graph presentation. It may move to the backend if it becomes a domain concept, for example a file-to-file view in the CLI or the LSP, and would still be keyed by the pair.

#### Deferred questions

The model supports each answer. These are the questions it deliberately leaves open, and where each is decided:

- **Identities that don't resolve.** An identity stays valid whether or not it resolves. Reading never prunes state, as the store rule "Reading never writes" already requires. What the user sees for a pair with no imports or a missing node, and whether such identities are ever removed, is for the interaction design.
- **State migration** on a move or rename performed through the application is decided per feature, in the interaction design or with the feature.
- **Partly covered connectors.** An aggregated connector relates to a selection as sets: none, some or all of its pairs are selected. Collapsing and expanding never change the selection. *Decided (step 3):* the connector derivation reports each connector's pairs and nothing about the selection, and the coverage is a separate pure calculation over those pairs, added with selection ([*Collapsible folders and scale*](#collapsible-folders-and-scale)). How partial coverage looks and behaves is for the interaction design.
- **Single or multiple selection**, and mixing kinds, is for the interaction design. The model requires only that each identity be self-contained, and that kinds (a node, a group of imports, later a namespace or a relationship) stay distinguishable.
- **Identity of one import**, or of an unresolved one, is decided by the first feature that needs to store it.

## Order of work and open decisions

This plan says what the workspace should be and why. It doesn't say in which order to build it. For the frontend, that is the [working roadmap](architecture-editor-roadmap.md)'s job: it turns this plan into numbered steps, and says for each one what it depends on, what it can proceed without and what it delivers. The backend and API work the steps need, including the capabilities built only when a feature first needs them (such as `permittedBy`, provenance and previews), is in depend's root [roadmap](../../docs/roadmap.md).

The roadmap also says when each question this plan leaves open has to be answered ([*Decisions to make later*](architecture-editor-roadmap.md#decisions-to-make-later)). The questions themselves, and their options, stay explained in the sections above.

## When this plan has served its purpose

As the roadmap's steps are completed, what they establish moves to its authoritative home:

- behaviour and API changes to the contract and `design.md`;
- the frontend's structure and working rules to `../CLAUDE.md` and the code's own comments;
- editing decisions to the mutation design, and from there, when it is approved, to the contract and `design.md`.

When nothing in this plan remains that isn't recorded elsewhere, it can be removed, by agreement, together with the roadmap.
