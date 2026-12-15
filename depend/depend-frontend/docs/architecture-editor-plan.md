# Architecture editor: open design questions

*Working document · started 2026-12-10 · under discussion, not approved*

The frontend is to become a workspace in which a project's architecture can be understood and maintained. What is built and what is already decided about it are in [`doc.architecture.md`](doc.architecture.md). This document holds what is still under discussion: proposals, options and open questions, grouped by the frontend ticket that will decide them. The order of work is in the [frontend roadmap](roadmap.md), and backend work in depend's root [roadmap](../../docs/roadmap.md). When a ticket decides one of these questions, the decision goes to `doc.architecture.md` (or, for backend matters, to depend's documents), and its section here goes. When nothing is left, this document is removed.

Statements are marked by kind where it matters:

- **Fact (code)** or **Fact (docs):** read in the source or a document.
- **Preference:** a direction you lean toward but haven't decided.
- **Proposal:** a recommendation. Not decided.
- **Open:** a question still to be decided.

## The workspace's interactions

Inputs to the interaction design, `dp-axg95`, which designs the workspace's interactions and visual layers together rather than fixing each on its own. Until then, the import layer's modes, its default presentation and the inspector's contents are deliberately not settled.

### Layers, focus and presets

**Proposal.** The layers, each with its own control:

| Layer | Possible modes |
|---|---|
| Filesystem | Always shown; folders can be collapsed |
| Membership | Off, chips, colour by file slot, colour by folder slot |
| Actual imports | Off, focus (the selection's), disallowed and unclassified only, all |
| Allowed relationships | Off, focus, all |
| Diagnostics | Off, on: counts on boxes, aggregated on folders |

**Focus** scopes the layers to a selection:

- **a file:** its imports, its memberships and its namespaces' relationships;
- **a folder:** the imports that cross its boundary, and a summary of its descendants' memberships;
- **a namespace:** its members, its incoming and outgoing relationships, and the imports into and out of its members;
- **a relationship:** its members on each side.

**Proposal: steer, don't forbid.** All combinations stay possible. Clutter is managed through defaults, and presets that only set the toggles, such as *Structure*, *Health*, *Architecture*, *Classify* and *Focus*. The likeliest source of noise is every import at once together with colour by namespace on a large project, and presets can steer away from that.

The three visibility switches ([`doc.architecture.md`, *The visibility switches*](doc.architecture.md#the-visibility-switches)) are an input here, not one of these modes.

**To reconsider:**

- showing every import as the default, which is already busy at about 50 connectors;
- the name `DependencyLayer`, before a second, configuration-level layer exists.

**Open:** the set of presets.

### Pointing at connectors

The hit surface is adopted ([`doc.architecture.md`, *Pointing at a connector*](doc.architecture.md#pointing-at-a-connector)). **Open:**

- **Who takes the pointer where a connector's hit area covers a box.** One option is trimming a hit path where it crosses its own ends' boxes.
- **Whether a selected or hovered connector** takes the pointer, and is drawn, before a more severe one.
- **The final hit tolerance.** 12px is provisional.
- **What replaces the spike's local hover state.**
- **Keyboard and screen-reader access** to connectors.
- **Whether each connector's hit path is drawn in its own group** with its visible path, which reads the geometry once per connector, or stays in a separate group, which is easier to reorder or switch off.

### Collapsed folders

**Open:**

- the final look of a collapsed folder, its two counts and its collapse control, which are provisional ([`doc.architecture.md`, *Collapsing folders*](doc.architecture.md#collapsing-folders));
- whether folders expand along the path to a selection, which was proposed earlier as a default.

### Selection and identity

The identity model is decided ([`doc.architecture.md`, *How state refers to nodes and imports*](doc.architecture.md#how-state-refers-to-nodes-and-imports)), and supports each of these answers. **Open:**

- what can be selected, whether selection is single or multiple, and whether kinds can be mixed. The model requires only that each identity be self-contained, and that kinds (a node, a group of imports, later a namespace or a relationship) stay distinguishable;
- what the inspector shows for a file, a group of imports, a namespace and a relationship;
- what the user sees for a selected identity that no longer resolves after a refetch, and whether such identities are ever removed;
- whether state is migrated when the user moves or renames something through the application;
- how a partly covered connector looks and behaves;
- whether a selection includes imports that the visibility switches hide;
- the identity of one import, or of an unresolved one, if a feature needs to store it.

**Inputs:** experience with collapsing and with membership display, and reference projects for readability and defaults: a freshly initialised project and a grouped one at least.

## Showing namespace membership

Inputs to membership display, `dp-spxg3-a`. What is agreed is in [`doc.architecture.md`, *Planned: namespaces and relationships in the workspace*](doc.architecture.md#planned-namespaces-and-relationships-in-the-workspace).

**Fact (docs).** A folder's label and its files' folder slot are matched separately. With `src/ui/**`, the files below `src/ui` and the folders below it are `ui`, but `src/ui` itself has no label ([`doc.design.md`, *Directory Memberships*](../../docs/doc.design.md#directory-memberships)). So a folder's label is a poor guide to its contents in both directions.

**Fact (docs).** Right after `depend init`, every file's namespace is its own path, so chips repeat file names and colour by namespace distinguishes nothing. A project looks like that until its files are grouped, and the design has to expect it. `depend-frontend/depend.json` is such a project, with 31 file namespaces.

**Proposal: options for the design.**

- Two fixed positions on each file box, one per slot, so that position carries meaning. An unclassified file gets a distinct outline.
- Colour by one slot at a time, chosen by the user. Blended or split fills suggest one combined namespace, and stop reading well at a glance.
- The folder's own label as a different visual kind, such as an outlined tag, which never tints descendants.
- What a folder says about its contents as an aggregate of its descendants' own memberships, computed from the analysis, such as "14 files: ui 12, unclassified 2".
- Membership shown only when its layer is on; long names truncated, with the full name in an inspector.

**Open:**

- the visual form of membership;
- **where colours come from:** a deterministic mapping from names, or user choices stored outside `depend.json`, whose format doesn't change. Stored choices would be the first state to persist across a reload;
- **explaining why a file has a namespace,** which needs provenance from the backend (`dp-ypuyg-g`).

## Allowed relationships

Inputs to the relationship layer, `dp-spxg3-b`. Why relationships need namespace-level anchors is in [`doc.architecture.md`](doc.architecture.md#planned-namespaces-and-relationships-in-the-workspace).

**Proposal.** The candidate anchors:

| Anchor | Strength | Weakness |
|---|---|---|
| **None: selection only.** Select a namespace; an inspector lists its allowed targets and sources, and their members are highlighted in the tree | Cheap, unambiguous, needs no geometry. A good first form | No overview. Relationships with no member files show only as text |
| **A namespace lane** docked beside the tree: one chip per namespace, relationships as arcs between chips, self-relationships as loops | Independent of the tree's layout, so it is stable. Every namespace has a place, even unused or without files. Chips could double as a legend and as drop targets for editing | Its scaling with many namespaces (after `init`) is unexplored |
| **Floating hubs** placed among each namespace's member files | Close to the files | Moves whenever the tree re-wraps; scattered members put a hub over unrelated boxes |
| **Folder boxes** whose label matches a namespace | Familiar where namespaces follow folders | Works only when they do, and suggests that a folder's label is inherited, which it isn't |

The selection-only form is a natural first step. The lane is a candidate to investigate after it, not a commitment.

**Proposal:** inside a collapsed folder, highlighted members become counts on the folder. Namespace-level anchors aren't affected by collapsing.

**Open:** how selecting, highlighting and inspecting work, which the interaction design (`dp-axg95`) decides.

## Editing the configuration

Inputs to the editing experience, `dp-9skgj`, and to editing in the workspace, `dp-v5bvm-a` and `dp-v5bvm-b`. The operations themselves are specified in [`doc.design.md`, *Editing the configuration*](../../docs/doc.design.md#editing-the-configuration), and what is agreed about the workspace's side is in [`doc.architecture.md`, *Planned: editing in the workspace*](doc.architecture.md#planned-editing-in-the-workspace).

**Proposal: interaction principles.**

- **Edit each thing where it is visible.** Membership is assigned on file and folder boxes, by selection and a picker, or by dragging a box onto a namespace anchor. Relationships are created, deleted and rewired at their namespace anchors, whether that is an inspector list or a lane.
- **Imports are evidence, never handles.** An import can be selected and inspected, never dragged or deleted. A disallowed import may *offer* an action such as "Allow `ui` → `domain`", which creates a relationship; the import itself is never the edited object. With several memberships on either side, the action offers each combination explicitly.
- **Typed references.** Every interactive element refers to what it represents: a group of imports, a relationship `(A, B)`, a node. Operations accept only the kind they act on, so the type checker rules out "delete an import".
- **Consequences come from the backend.** After an operation the frontend refetches, and affected items show as pending until the new analysis arrives.
- **Previews return the same shapes as the reads.** If previews exist (`dp-suz5n`), a preview is the analysis as it would be after the operation, so the workspace can show "before and after" with the renderers it already has, and needs no second model of the project.
- **Undo** is exact for relationships, because Allow and Disallow are idempotent inverses. It isn't for classifications, where precedence can change.
- **Rewiring** is a Disallow plus an Allow that must apply together, so it needs batches (`dp-jc2vb`).

**Open:**

- **the safety model:** modeless editing with undo, an explicit edit mode for drag gestures, or staged changes (compose, preview, apply as one batch), which would need previews (`dp-suz5n`);
- **how external edits are noticed.** Refetching when the window gets focus is the simple start;
- **undo for classifications;**
- **whether namespace drafts exist.** A namespace exists only through the classifications or allowed pairs that use it, so a new, empty namespace could only be a draft held in the frontend until its first use. Whether an allowed pair may name a namespace with no classifications is decided in `dp-u8eqp`;
- **which "Allow" candidates to offer on a disallowed import, and how;**
- **whether a Disallow shows its consequences first,** which would need `permittedBy` (an idea in [`future-ideas.md`](../../docs/future-ideas.md#smaller-ideas)) or previews (`dp-suz5n`).
