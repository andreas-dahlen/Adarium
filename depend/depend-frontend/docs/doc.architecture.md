# depend-frontend: architecture

This document explains how the frontend is built and why. It covers the information the workspace shows and how each kind is identified, how the project view is composed, how workspace state refers to things, and the decisions behind collapsing folders, the visibility switches and pointing at connectors. It describes what exists today. Design that was agreed earlier but isn't built yet is marked **Planned**, with the id of the [roadmap](roadmap.md) ticket that will deliver it. Newer agreed decisions are in their tickets' exploration documents until they are built.

Related documents:

- **The frontend's working rules,** which this document explains but doesn't repeat, are in [`CLAUDE.md`](../CLAUDE.md#working-rules).
- **What the API returns** is defined by the contract, [`doc.config-server-api.md`](../../docs/doc.config-server-api.md).
- **What depend's concepts mean** (namespaces, the two membership slots, rule evaluation) is specified in [`doc.design.md`](../../docs/doc.design.md).
- **Design questions still under discussion** are in the [editor plan](architecture-editor-plan.md), a working document.

## What the frontend is for

`depend config-server` serves the frontend, and the frontend reaches the backend only through the JSON API under `/api`.

**Today** it lists the projects under the server's directory, and shows one project as a file tree with its imports drawn over it, each marked with the verdict the backend gave it. Folders can be collapsed, and switches choose which kinds of import are drawn.

**Planned.** The frontend is to become a workspace in which a project's architecture can be understood and maintained, built on the same file tree. It would add, each as a layer the user can show or hide:

- namespace membership (`dp-spxg3-a`);
- the allowed relationships between namespaces, including those no import uses (`dp-spxg3-b`);
- each project's outcome: complete, partial or failed, with what is missing and why, as the API reports it (`dp-yc58u`);
- editing the configuration (`dp-v5bvm-a`, `dp-v5bvm-b`), in a visual editor (primary) and a form editor (secondary), over the same backend operations. Which editors the first version has is decided in `dp-9skgj`.

Only the configuration is ever edited. Source files and imports are never modified, and editing comes after the read-only workspace, not before it.

## The backend owns meaning; the frontend owns presentation

The working rule is in [`CLAUDE.md`](../CLAUDE.md#working-rules): the backend owns configuration semantics, glob matching, classification, rule evaluation and analysis, and the frontend owns presentation, navigation, interaction and derived display data. The rule exists so that there is one implementation of depend's semantics, in the backend, where the CLI and the language server share it. A frontend that worked out a verdict, or which declaration gave a file its namespace, would hold a second copy that could drift from the first.

In practice this means:

- **The frontend reads verdicts, never computes them.** An import's status comes from its violation: the contract promises that an edge with no violation is allowed ([*Invariants*](../../docs/doc.config-server-api.md#invariants)). The mapping is in `src/workspace/dependencyStatus.ts`.
- **The frontend's calculations are about presentation:** building the tree from `parentId`, lifting and grouping imports, geometry, colour, and adding up a folder's descendants.
- **Everything shown together comes from one response.** `/api/analysis` takes the memberships, the allowed pairs and the violations from one reading of `depend.json` ([contract, `GET /api/analysis`](../../docs/doc.config-server-api.md#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics)), so the frontend can combine them without a version check.

The interaction cycle is agreed. Its first two steps exist today, and the rest is **Planned** with editing (`dp-v5bvm-a`, `dp-v5bvm-b`):

```text
depend.json (the only source of truth, on disk)
   │ read: one reading per response             ▲ intent operations
   ▼                                            │
backend: analysis ──────────────────────────────┘ validates, applies, writes
   │                                            ▲
   ▼                                            │
frontend: queries → derived display data → workspace ─ user actions
```

1. The backend provides the architecture.
2. The frontend displays it, and lets the user interact with it.
3. The frontend sends an intended change, such as "allow `ui` to import `domain`".
4. The backend interprets, validates and applies it.
5. The frontend refetches the analysis, which is the authoritative result. Since it never evaluates rules, it doesn't predict the new verdicts.

## Five kinds of information

Five kinds of information meet in the workspace. They have different sources and identities, and only some can be edited. Keeping them apart is what stops the workspace from suggesting things that aren't true, such as that an import can be deleted, or that a folder's label applies to its files.

| Concept | Relates | Identity | Source | Editable |
|---|---|---|---|---|
| **Filesystem** | node → parent folder | Node id (a project-relative path) | Disk, through the analysis | Never |
| **Namespace membership** | file → namespace, in two independent slots | A classification: slot + pattern text | `depend.json`, resolved by the backend | **Planned** (`dp-v5bvm-b`) |
| **Actual import** | file → file | An edge id, valid only within one response; the pair of node ids is stable | Source code, through the analysis | Never |
| **Allowed relationship** | namespace → namespace | The allowed pair `(A, B)` | `depend.json`'s rules | **Planned** (`dp-v5bvm-a`) |
| **Diagnostics** | an import or a file | Through its edge or its source node | The analysis | No: they change when the configuration does |

How they connect:

```text
Button.tsx ──imports──▶ User.ts           actual import (source code)
    │ file slot: ui        │ folder slot: domain
    ▼                      ▼               memberships (configuration)
   ui  ─ ─ ─ allowed? ─ ─▶ domain          allowed pair (configuration)

verdict on the import: allowed, disallowed or unclassified (the backend's)
```

The import is a fact about the code. Whether it is allowed is the backend's verdict, given both files' memberships and the allowed pairs. Removing the pair `ui → domain` wouldn't remove the import; it might make it a violation. Moving `User.ts` to another namespace wouldn't change the import either; it would change which pairs are consulted.

Three facts from `doc.design.md` shape how these are shown:

- A file has a file namespace and a folder namespace, resolved independently. It can have both, either or neither, and both take part in rule evaluation ([*Combined Membership*](../../docs/doc.design.md#combined-membership)).
- A folder's own namespace is presentation only. It is matched against the folder's own path, takes no part in rules, and says nothing about the files inside ([*Directory Memberships*](../../docs/doc.design.md#directory-memberships)).
- `depend init` gives every connected file a namespace of its own ([*Initialisation*](../../docs/doc.design.md#initialisation)), so a freshly initialised project has as many namespaces as files. The workspace has to stay readable in that state.

**Vocabulary.** The frontend uses depend's terms and introduces none of its own ([`CLAUDE.md`, *One vocabulary across surfaces*](../../CLAUDE.md#working-rules)). Its statuses `allowed`, `disallowed` and `unclassified` follow `doc.design.md`. How the terms differ between `doc.design.md`, the CLI, the LSP and the API is recorded in [`doc.design.md`, *Terms on each surface*](../../docs/doc.design.md#terms-on-each-surface).

## How the project view is composed

`src/pages/Project.tsx` loads `GET /api/analysis` and hands it to `src/workspace/FileTree.tsx`, which composes the view. The dependency rule between the composition, its layers and the shared modules is a working rule in [`CLAUDE.md`](../CLAUDE.md#working-rules); this section explains the structure it protects.

- **The tree is the frame every layer draws on.** `FileTree.tsx` renders the nodes as wrapping rows of boxes, each carrying `data-node-id`. The layout is left to CSS, and the drawing code measures where the boxes landed (`layout/measureBox.ts`).
- **Layers share coordinates, not routing.** The filesystem connectors are one SVG path under the boxes (`filesystem/routeConnectors.ts`). The import connectors are a separate SVG above them (`imports/`). Each layer routes its own lines from the same measured boxes, so a new layer can be added without touching the others.
- **Derivation, geometry and rendering are separate.** What to draw is a pure function of the analysis and the workspace state, such as `imports/dependencyConnectors.ts` and `filesystem/collapsedFolderIndicators.ts`. Where to draw it is computed from measured boxes. Components only render the result. The pure functions have Vitest tests, which need no browser.
- **One redraw trigger.** `layout/observeLayout.ts` says when a layer has to remeasure: when its inputs change or the tree resizes. Collapsing a folder doesn't always change the tree's size, so the filesystem layer also redraws when the collapsed set changes.
- **Pictures don't take the pointer.** The visible connectors take no pointer events, and interaction is a separate concern (see [*Pointing at a connector*](#pointing-at-a-connector)).

A connector stands for a group of imports, never a single one. `dependencyConnectors` groups the resolved edges by their visible source and target, and each connector keeps its edges and its file pairs. Its key is built from the two node ids, so it is stable across refetches. An edge id is used only to join a violation to its edge within one response.

## Workspace state

Presentation state the user controls lives in module-level stores in `src/stores/`, one module per scope. The rules for them are in [`CLAUDE.md`](../CLAUDE.md#working-rules). The reasoning behind those rules:

- **It is never a second source of truth.** The analysis is refetched whenever a project is loaded, and stays authoritative. Stores hold choices and identities, never analysis or configuration data.
- **State has scopes.** Some belongs to the project being viewed: node ids mean something only within their project, so anything keyed by node id is per project (`projectWorkspace.ts`, keyed by project id). Some may later be shared across projects, so that switching projects doesn't reset it. The import layer's toggle is per project until there is a reason to share it.
- **It lives in memory.** A project's state survives navigating away and back, and is lost on reload. Nothing is persisted yet. User-chosen colours, if they ever exist, would be the first persisted state.

Today the per-project store holds the import layer's toggle, the collapsed folders and the three visibility switches.

## How state refers to nodes and imports

This is the model for any state that refers to things in the analysis, so that it means the same after a refetch. Collapsed folders already follow it. **Nothing stores a selection yet:** the first code that does implements this model.

### The identities, and who defines them

Backend-owned identity doesn't require backend-generated ids. The backend's domain already defines how things are told apart, and its responses carry those identities. The frontend uses them as they are, and composes them only into pairs and sets.

| Thing | Identity | Defined in |
|---|---|---|
| File or folder | Its node id: its path relative to the project | Contract, [*Node ids, edge ids and positions*](../../docs/doc.config-server-api.md#node-ids-edge-ids-and-positions) |
| Namespace | Its name | [`doc.design.md`, *Namespace Definitions*](../../docs/doc.design.md#namespace-definitions) |
| Allowed relationship | The pair `(A, B)` | [`doc.design.md`, *Rule Evaluation*](../../docs/doc.design.md#rule-evaluation) |
| Classification | Slot + exact pattern text | [`doc.design.md`, *Classifications and precedence*](../../docs/doc.design.md#classifications-and-precedence-dp-bgvur) (**Planned**) |
| Group of imports | A set of source–target node-id pairs | This document |
| One import | None that can be stored: its edge id is valid only within one response | Contract, [*Edges*](../../docs/doc.config-server-api.md#edges) |

Moving a file or renaming a namespace changes its identity. Changing a pattern's text changes its classification's identity; changing its namespace doesn't.

An edge id is the edge's position in the response's sorted list (`edge_id` in `src/api/get_analysis/link_to_edges.rs`). After a refetch in which an earlier import was added or removed, a stored edge id would name a different import without any error. That is why state never stores one.

### Why the backend issues no ids

Ids issued by the backend, for namespaces and groups of imports, were considered and rejected:

- **The API has no state to keep them in.** `ApiState` holds only the root and the exclusions, and queries read the current state from disk. With a registry, the same files would get different ids in each server instance.
- **An issued id can't be more stable than the key behind it.** The backend sees `depend.json` and the sources as a snapshot per request. A namespace renamed in an editor looks exactly like one deleted and another created. The editing operations reached the same conclusion for declarations ([`doc.design.md`, *Classifications and precedence*](../../docs/doc.design.md#classifications-and-precedence-dp-bgvur)).
- **Runtime ids are lost on restart,** which during development (`just dev-api`) happens on every Rust rebuild while the page keeps its state. Paths and names survive restarts.
- **The CLI and the LSP identify things by path and name.** Issued ids would exist only in the config server.

So there is no parallel identity system: no registry, no namespace or connector ids, no server-instance token and no persisted ids, until a concrete domain need appears.

### Imports: pairs and groups

- **A pair** is the ordered `(sourceId, targetId)` of an edge's own ends: file node ids, never the ancestors that collapsing lifts a connector to. Its two ends always differ, because the backend never reports a self-import ([contract, *Invariants*](../../docs/doc.config-server-api.md#invariants)).
- **A pair identifies the relationship between two files, not a set of import statements.** Read against an analysis, it stands for every resolved import, in that analysis, from the source file to the target file. When imports between those files are added or removed, the pair shows the new ones after a refetch.
- **A group of imports** is a set of pairs, with no identity beyond them. A connector, ordinary or aggregated, is one way of drawing a group, and two connectors that show the same pairs refer to the same thing.
- **Which pairs a group holds is fixed when it is made; what each pair contains is read from the current analysis.** Selecting an aggregated connector would select the pairs below it at that moment. Each pair then follows its own imports, but a pair that appears later under the same folders isn't added.
- **State holds identities only.** Edges, verdicts, counts and connectors are derived from the current analysis whenever state is read, so a refetch alone never changes stored state. Reading never prunes it either: an identity stays valid whether or not it resolves.

For example, `src/ui/Button.tsx` imports `src/domain/User.ts` twice, and `src/ui/Form.tsx` and `src/ui/List.tsx` import it once each:

```text
expanded:         three connectors; Button's shows ×2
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

### What the model leaves out

- **Unresolved imports** (`targetId: null`) have no target node, so they have no pair, no connector and nothing to lift. They are reached through their source file. Scope warnings aren't edges, and are outside the model too.
- **One import among several has no identity yet.** One file can import the same target twice with the same specifier (`export * from` is an edge of its own), so a location, a specifier, or a specifier with its ordinal would each be imperfect. Transient presentation, such as hovering a violation at its line, needs no stored identity. The first feature that needs to store one decides it.
- **Grouping edges stays in the frontend** while it is presentation. If it becomes a domain concept, such as a file-to-file view in the CLI or the LSP, it may move to the backend, still keyed by the pair.
- **What happens to state when something is moved or renamed** is a separate question from identity. The model neither requires migrating state nor rules it out.

The questions this model leaves to the interaction design (`dp-axg95`) are listed in the [editor plan](architecture-editor-plan.md#selection-and-identity).

## Collapsing folders

Every added layer makes the tree busier, and collapsing is what keeps a large project readable. The contract allows the frontend to merge imports between the same files into one connector, and to lift a connector's ends to the nearest visible ancestor ([*Edges*](../../docs/doc.config-server-api.md#edges)).

Any folder except the root `"."` can be collapsed. Collapsing hides its descendants and leaves the folder visible, and imports whose ends are hidden are drawn to the folder instead. The pieces:

- **The collapsed state.** All folders are expanded by default. `projectWorkspace` keeps the ids of the collapsed folders, per project (`collapsedFolders`, written by `setFolderCollapsed`), so the state survives a refetch. Collapsing an outer folder leaves the folders inside it as they were. A stored id that no longer names a folder is ignored, and reading never removes it.
- **Which visible node stands for each node.** `filesystem/visibleRepresentatives.ts` maps every node to itself if it is visible, otherwise to its nearest visible ancestor: the outermost collapsed folder above it. It uses only `parentId` and the collapsed ids, and one pass is enough because the contract lists nodes parent first. Nothing in it assumes that only files are drawn, so another view of the graph could reuse it.
- **Lifting and grouping.** `imports/dependencyConnectors.ts` replaces each import's ends with their representatives, and groups imports into one connector per visible source and target. A connector is coloured by the worst status among its imports, keeps counts by status, counts imports (edges), not distinct file pairs, and keeps its edges and its file pairs. Its folder ends are presentation only, and never replace the pairs as what it refers to.
- **Imports within a collapsed folder,** whose two ends lift to the same folder, aren't drawn. Their data is kept, so expanding the folder restores their connectors, and they still count in the folder's indicators.
- **Folder indicators** come from `filesystem/collapsedFolderIndicators.ts`, independent of the connectors. A collapsed folder shows two counts, never added together. **Violations** are those of imports written in its descendant files, including unresolved ones, which have no connector; a violation belongs to the source file of its import, so a violation of an import *into* the folder shows at the importing file instead. **Files with no namespace** are its descendant files whose `namespaces` is `null`. This is membership, not a diagnostic, and is counted separately because such a file can have no violation at all.
- **Geometry and routing don't know about collapsing.** They receive connectors between nodes that have boxes, as before. Geometry works from a map of measured boxes, which would also suit computed positions, if the tree ever needed virtualising.

For example, `src/ui/Button.tsx` imports `src/domain/User.ts` twice, `src/ui/Form.tsx` and `src/ui/List.tsx` once each, and Form's import is disallowed. With `src/ui` collapsed, that is one connector from `src/ui` to `User.ts`, coloured disallowed and counting 4 imports: 3 allowed and 1 disallowed. Its pairs are `(Button, User)`, `(Form, User)` and `(List, User)`. Expanding `src/ui` gives three connectors again.

**Provisional:** a collapsed folder's look, an outline in the worst status of its violations and its two counts (`filesystem/FolderBadges.tsx`), and the collapse control. The control is a disclosure button inside the folder's box, not a click on the box, so that the box stays free for selection. It sits above the dependency layer, because a connector's hit stroke otherwise took its click; that settles pointer priority for this control only. The final treatment belongs to the interaction design (`dp-axg95`).

**Planned:** when selection exists, how much of a connector is selected (none, some or all of its pairs) will be a separate pure calculation over the connector's pairs, not part of the connector derivation. Collapsing and expanding never change a selection.

## The visibility switches

Three independent switches, all on by default, choose which kinds of import and folder indicator are drawn. They are presentation only, per project, and sit beside the import layer's own toggle, which still hides the whole layer. Their final form, and how they relate to the import layer's modes, are still open (**provisional**).

| Switch | Imports drawn | Collapsed-folder indicators |
|---|---|---|
| *Disallowed imports* | status `disallowed` | `disallowed-import` records, in the violation count and outline |
| *Unclassified (no namespace)* | status `unclassified` | `undefined-*` records, in the violation count and outline; the count of files with no namespace |
| *Allowed imports* | status `allowed` | none |

*Enable all* and *Disable all* set the three together; they are an action, not a fourth setting.

The derivations still derive everything, and filtering happens just before drawing, in `imports/shownConnectors.ts` and `filesystem/shownFolderIndicators.ts`. A connector is filtered by its imports, not by its colour. In the example above, with *Allowed imports* off, the `src/ui → User.ts` connector stays, narrowed to Form's disallowed import. With *Disallowed imports* off it stays as 3 allowed imports, and it disappears only when both are off. A narrowed connector keeps its key and is rebuilt from its remaining imports by the same function as a full one (`connectorOf`), so its status, counts and pairs describe what is drawn.

## Pointing at a connector

Curved connectors have to take the pointer without the visible picture taking it, before any interaction is designed on top of them. The structure was tried as a spike and adopted as the basis for that interaction:

- `DependencyLayer.tsx` draws a separate group of invisible hit paths, one per connector, after the visible ones. Only the hit paths take pointer events (`pointer-events: stroke`).
- The hit paths share their visible counterparts' geometry, from the same routing result, so nothing computes connector geometry twice.
- They follow the connectors' drawing order: by status, allowed first, so the more severe connector is on top for the pointer as well as on screen. Within one status the order is that of each connector's first edge: deterministic, but not meaningful.

**Provisional:** the hit width of 12px, and the hover feedback, which is local to the layer and not workspace state.

What the spike established that later work has to respect:

- **Hover and selection state must be keyed by connector.** A first version compared every connector with one hovered key, so each hover change re-ran a binding per connector: 8.8s of script for 300 mouse moves on a synthetic project with 1,600 connectors, in a development build. Keying it by connector (`createProjection`) cut that to 0.15s. The same applies to any later hover or selection state, wherever it is kept, as Solid's `HUGE_FAN_OUT` diagnostic advises.
- **Each connector is read twice.** Its visible path and its hit path both read the geometry, so 1,600 connectors give 3,200 subscribers, past the 2,000 at which Solid's development build warns. Drawing each connector's hit path in the same `<g>` as its visible path would halve that while keeping the stacking, at the cost of making the hit surface harder to reorder or switch off on its own.
- **The hit area covers boxes.** Within about 6px of a curve, a box no longer gets the pointer. Today boxes have no handlers of their own, apart from the collapse control above.
- **Ends are flat.** A hit stroke stops square at the box border, and covers the arrowhead and any count label on the curve.
- **Keyboard and screen-reader access** weren't attempted. The layer is `aria-hidden`.
- **A self-loop could be tested only synthetically,** because the backend never reports a self-import. Code that still draws one is removed in `dp-m3qrz`.

## Planned: namespaces and relationships in the workspace

These decisions are agreed for `dp-spxg3`, and not built. How they are drawn is still open, in the [editor plan](architecture-editor-plan.md).

- **Both membership slots stay visible and distinct.** A file can have both, either or neither, and a folder's own namespace is never shown as its files' namespace (`dp-spxg3-a`).
- **The namespace selector lists the names observed in the analysis:** those in file memberships and in the allowed pairs. That union involves no configuration semantics, so the read-only workspace needs no backend list of namespaces. Whether a name is "in use" in the editing operations' sense is a backend judgement, which matters only for editing (`dp-ypuyg-g`). Folder labels aren't selector entries, but they stay available to the display, for example for how a collapsed folder is shown.
- **Allowed relationships are shown read-only, with their own toggle, including those that no import uses** (`dp-spxg3-b`). The frontend uses `allowedPairs` as they are, and never expands rules itself. The pairs come from the backend for three reasons: a permitted import doesn't say which pair allowed it, and an unused pair leaves no trace, so the analysis can't stand in for them; pairs and memberships from one response describe one version of the file; and the pairs and the verdicts share one definition of what the rules allow ([`doc.architecture.md`, *Rules and violations*](../../docs/doc.architecture.md#rules-and-violations)).
- **Relationships need namespace-level anchors.** A relationship connects two namespaces, not two files. Drawing `ui → domain` between every `ui` file and every `domain` file would turn one pair with 20 and 30 members into 600 lines, suggest file-to-file permissions that don't exist, and give a pair whose namespaces have no files nowhere to appear. Which anchor to use is open.
- **A relationship's members are a lookup on memberships,** not an evaluation: the file nodes whose `fileMemberships` entry contains its name in either slot.

## Planned: editing in the workspace

Agreed for `dp-v5bvm-a` and `dp-v5bvm-b`, and not built:

- **The specifier-policy operation belongs with the form editor,** if there is one; it has no place in the visual editor.
- The workspace issues the backend's intent operations ([`doc.design.md`, *Editing the configuration*](../../docs/doc.design.md#editing-the-configuration)) and refetches; it never sends a rewritten `depend.json` or predicts the result.
- **Where "Allow" candidates for a disallowed import come from.** If the workspace offers to allow a disallowed import, the candidates are the combinations of the source file's and the target file's memberships: at most four. The `disallowed-import` verdict already says that none of them is allowed, so listing them takes nothing from the backend beyond the analysis, and moves no rule evaluation into the frontend. Whether and how the action is offered, and which candidates, is open.

The interaction principles and the safety model are still under discussion in the [editor plan](architecture-editor-plan.md#editing-the-configuration).
