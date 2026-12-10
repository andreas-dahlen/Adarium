# Architecture editor: working roadmap

**Working document: the order of work, not a specification.** Written on 2026-12-10 from the [intermediary plan](architecture-editor-plan.md) and a review of its order held the same day. Reorganised later on 2026-12-10 into an ordered sequence of steps, after two investigations of the backend, carried out in conversation and summarised in [What the backend investigation established](#what-the-backend-investigation-established). Revised again later on 2026-12-10, after a reassessment of what the existing `/api/analysis` contract already provides: step 1 was folded into step 4. Revised once more later on 2026-12-10, after a discussion of step 2: it was split into four independent parts, and the inspector and the wider interactions moved to a design step of their own ([*How this roadmap has changed*](#how-this-roadmap-has-changed)). Decisions taken in the review are marked *Agreed (review)*, decisions taken after the reassessment *Agreed (2026-12-10)*, and decisions taken in the step 2 discussion *Agreed (step 2 discussion)*. Everything else about order and packaging is a proposal. Step 2a was decided and implemented later on 2026-12-10, and steps 2b and 2c were decided the same day with nothing to implement (marked *Decided (step 2b)* and *Decided (step 2c)* where they are recorded). Step 2d's spike was implemented and tried later on 2026-12-10, and the review adopted its hit-surface approach (marked *Decided (step 2d)* in the plan). Step 3's design was decided later on 2026-12-10 (marked *Decided (step 3)*), and isn't implemented yet. Nothing else here is implemented, and no contract or term has changed.

## What this roadmap is for

The [plan](architecture-editor-plan.md) describes what the architecture editor should become, the concepts it works with, and the design options for each part. This roadmap answers a narrower question: **what is the next useful thing to do, and why can we do it without deciding everything else first?**

It owns the order of work and says when each open question has to be answered. It doesn't own the content of any decision. When a decision is made, it goes to its authoritative home:

| Outcome | Authoritative home |
|---|---|
| Configuration semantics: namespaces, membership, rule evaluation | [`docs/design.md`](../../docs/design.md) |
| The HTTP contract | [`docs/config-server-api.md`](../../docs/config-server-api.md), with [`README.md`](../../README.md) kept in step |
| Editing design, while it is under discussion | [`docs/config-server-mutation-design.md`](../../docs/config-server-mutation-design.md) (D1–D11) |
| Code organisation and ownership | [`docs/architecture.md`](../../docs/architecture.md) |
| Frontend working rules | [`depend-frontend/CLAUDE.md`](../CLAUDE.md) |
| Ideas that aren't approved | [`docs/future-ideas.md`](../../docs/future-ideas.md) |
| Options for the editor's experience (layers, anchors, interaction) | The [plan](architecture-editor-plan.md), until the step that builds it is done |

Statements are marked by kind:

- **Fact (code)** or **Fact (docs)**: read in the source or a document.
- **Agreed**: direction agreed in a design discussion. Settled as a direction, not as a design or an implementation.
- **Preference**: a direction you lean toward but haven't decided.
- **Deduction**: reasoned from facts in an investigation, not tested.
- **Proposal**: a recommendation. Not decided.
- **Open**: a question still to be decided.

## What we are building

**Agreed** (plan, [*What the application should become*](architecture-editor-plan.md#what-the-application-should-become)). One workspace, built on the existing FileTree, where a project's architecture can be understood and maintained. It shows the filesystem, namespace membership, actual imports, allowed relationships and diagnostics, each as a layer the user can show or hide. The read-only visualisation comes first. Editing changes only the configuration, in a visual editor (primary) and a form editor (secondary) over the same backend operations (*Agreed (review)*).

**Agreed** ([plan, *Who does what*](architecture-editor-plan.md#who-does-what); frontend [working rules](../CLAUDE.md#working-rules)). The backend is the authority on configuration semantics and analysis. The frontend presents that information and expresses the user's intent; it never evaluates rules, reproduces configuration semantics or becomes a second source of truth. Its own calculations are about presentation: layout, geometry, colour, grouping, lifting and totals. The interaction cycle is:

1. the backend provides the architecture;
2. the frontend displays it and lets the user interact with it;
3. the frontend sends an intended change, such as "allow `ui` to import `domain`";
4. the backend interprets, validates and applies it;
5. the frontend refetches the analysis, which is the authoritative result (contract [§5](../../docs/config-server-api.md#5-future-mutations)).

## What the backend investigation established

The 2.1 investigation of the previous version of this roadmap ran in two passes on 2026-12-10: first the read model, then the backend as a whole. Its reports exist only in conversation, so the points this roadmap's order relies on are summarised here. A reassessment later the same day checked them against what the frontend already receives from `/api/analysis`, and corrected or added the points marked as such below. None of them is a decision.

**Facts (code):**

- The CLI, the LSP and the config server are interfaces over the same pipeline in `project/`. None of them evaluates rules itself.
- `/api/config` returns `depend.json` as parsed: its encoding (grouped rules, declarations in order), not its resolved meaning. It loads the file separately from `/api/analysis`.
- Configuration validity is split in two. Parsing (serde) fails in `config::load_depend_config`; an invalid glob fails later, during namespace resolution. The interfaces therefore classify the same problem differently:
  - The LSP reports invalid JSON as a "configuration error" at startup and an invalid glob as an "analysis error" after it.
  - The CLI doesn't distinguish the two.
  - For an invalid glob, `/api/config` succeeds while `/api/analysis` fails.
- Every failure reaches the interfaces as an untyped message string.
- The LSP loads each `depend.json` twice: at `initialize`, where it keeps the config for document analyses, and again inside the startup analysis. The two can be different snapshots.

**Facts (code), from the reassessment: what the backend can tell the workspace.** It falls into three kinds, and only the first exists today:

- **The analysis data that already exists.** `/api/analysis` carries the backend's resolved view of a project from a single load of `depend.json`:
  - each file's memberships in both slots (`FileNode.namespaces`), which are exactly what its imports are evaluated with;
  - each folder's own label (`FolderNode.namespace`), which is presentation only;
  - the imports (`edges`), with node ids at both ends;
  - a verdict for every import: an import without a violation is permitted, and one with a violation has exactly one `kind` saying why;
  - the warnings.

  The namespaces an import was evaluated with are the memberships of its `sourceId` and `targetId` nodes (none when `targetId` is `null`), because one map feeds both (`namespaces::resolve_namespaces`). The domain `Violation` also carries both sides' namespaces; the API leaves them out because they repeat the nodes'.
- **The allowed pairs.** Nothing computes them, and the analysis can't stand in for them. A permitted import from a file in `ui` and `forms` (one per slot) to a file in `domain` shows only that `ui → domain` *or* `forms → domain` is allowed, and a pair that no import uses leaves no trace at all. The rules reach the frontend only through `/api/config`, in grouped form and from a separate load.
- **`permittedBy`**, the pairs that permit a particular import. Nothing computes it: `find_violations` stops at the first rule that permits an import and records only failures.

Nothing computes the level view, provenance or a list of the project's namespaces either.

**Deductions:**

- The allowed pairs follow from `design.md`'s [*Rule Evaluation*](../../docs/design.md#rule-evaluation), which is already specified. [D4](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations) adds operations on them; it doesn't define them. A slice that contains only pairs therefore rests on no unapproved semantics.
- The pairs need no compiled globs, level view, provenance or `permittedBy`.
- A list of namespaces depends on its definition (corrected in the reassessment; the earlier version said that no list needs the level view):
  - A list defined by D4b's "in use" set does need one part of the [level view](../../docs/config-server-mutation-design.md#the-level-view): dropping dead copies of patterns. It also counts classifications that match no current file, which the analysis doesn't show.
  - A list of the names observed in the analysis (file memberships, and the pairs once they exist) needs nothing new. The read-only workspace uses that one (step 4).
- Nothing in the read-only workspace needs the level view. It becomes an API question only if editing offers precedence ("put this above that") or a form that lists classifications in order.
- If the allowed pairs come from the same load as the analysis, the frontend never combines two versions of the file, and the read-only workspace needs no version token.
- How much of a verdict the existing data explains depends on the verdict (reassessment). Each side of an import has at most two namespaces, one per slot, so there are at most four combinations of a source namespace and a target namespace:
  - **Unclassified:** the violation's `kind` and the missing memberships explain it completely.
  - **Forbidden** (`disallowed-import`): none of the combinations is an allowed pair. Listing them restates the backend's verdict; it evaluates nothing.
  - **Permitted:** at least one combination is allowed. When each side has one namespace, that is the only combination. When either side has two, the data doesn't say which one permitted the import, and only `permittedBy` answers that without repeating `find_violations` in the frontend.
- To explain a permission, only the output of `violations/` has to change: each import's memberships, with their slots, already reach it.
- Because graph construction never sees the configuration, the backend can re-evaluate a hypothetical configuration against the same graph. That makes consequences and previews cheap and exact to compute in the backend.
- A typed failure that names an invalid pattern (slot, namespace, pattern text) may be enough to repair it later through Replace pattern text, without partial results.

**Proposals from the investigation**, with what the reassessment did with each:

- `/api/analysis` as the home of the resolved read model. Still the proposal, now for the allowed pairs in step 4.
- `/api/config` kept as the raw view of the file. Unchanged.
- A backend-defined namespace list next to the pairs. Not part of the read-only workspace (*Agreed (2026-12-10)*): its selector lists the names observed in the analysis (step 4). A list defined by D4b's "in use" is [pulled in by editing](#the-namespace-in-use-list), if the client needs it at all.
- The read model built as a named structure in `project/`. Not needed for one field: a field on `ProjectReport`, as `folder_patterns` already is, is enough (proposal). Reconsider if the read model grows to provenance or the level view.
- The level view kept internal. Unchanged.
- One shared classification of configuration states for the CLI, the LSP and the API. Unchanged, in step 5.

Each open one is a decision in the step that needs it.

## The progression

The numbers give the recommended order. Where two steps can run at the same time, the step says so.

```text
1. (folded into 4)
2. Workspace foundation: four independent parts, in any order
   2a  Workspace state and stores                        done
   2b  Selection identity (decision)                     done
   2c  Vocabulary across surfaces                        done
   2d  Connector hit-surface spike (frontend)            done
3. Collapsible folders (frontend)                        design decided
   Workspace interactions (design)                       needs nothing; informed by 2b, 2d, 3
4. Namespaces and allowed relationships
   ├─ membership display (frontend)                      needs 2a
   └─ relationships: allowed pairs (backend, contract),  names follow 2c
      then the layer (frontend)                          needs the interaction design
   ── the read-only workspace is complete ──
5. One meaning for configuration failures (backend)      any time before 7
6. Editing scope (discussion)
7. Write path (backend, contract)                        needs 5 and 6
8. Editing in the workspace (frontend)                   needs 4, 7 and the interaction design

Pulled in by a consumer, not scheduled: permittedBy and consequences,
provenance, previews, the namespace lane, further views.
```

Steps 1–4, with the interaction design, make the read-only workspace, which is useful on its own. The interaction design has a name rather than a number, so that the other steps keep theirs. Steps 5–8 add editing. The capabilities that come after both are [pulled in by the first feature that needs them](#capabilities-pulled-in-by-a-consumer).

### Step 1: Folded into step 4

Step 1 was a backend read-model slice that had to come first. The reassessment found that the only backend data the read-only workspace lacks is the allowed pairs, and that only the relationship part of step 4 uses them. They are now built there: see [*Relationship data*](#step-4-show-namespaces-and-allowed-relationships) in step 4. The number is kept so that the other steps' numbers stay stable.

### Step 2: Lay the workspace foundation

**Track:** frontend, with one discussion. **Shape:** four parts, independent of each other. **Backend:** nothing.

The foundation gives the workspace a home for its state, a rule for how that state refers to things, one vocabulary, and evidence that curved connectors can take the pointer. Each part can be investigated, decided and, where there is something to build, implemented on its own. None of them waits for another, and none needs the inspector or the wider interaction design, which moved to [a step of its own](#design-the-workspace-interactions) (*Agreed (step 2 discussion)*).

| Part | Kind of work | Agreed so far | Still open |
|---|---|---|---|
| [2a: Workspace state and stores](#2a-workspace-state-and-stores) | Done: decided, and today's toggle moved into a store | Everything; the rules are in the frontend's `CLAUDE.md` | Nothing |
| [2b: Selection identity](#2b-selection-identity) | Done: decided, nothing to implement on its own | Everything; the model is in the plan and the rule in the frontend's `CLAUDE.md` | Nothing; its deferred questions belong to step 3 and the interaction design |
| [2c: Vocabulary across surfaces](#2c-vocabulary-across-surfaces) | Done: decided, with no term changed | Everything; the decision is in the plan and the principle in depend's `CLAUDE.md` | Nothing; a future change of a term is a cross-surface decision of its own |
| [2d: Connector hit-surface spike](#2d-connector-hit-surface-spike) | Done: spike built and tried, approach adopted | Everything; the decision and the finding are in the plan | Nothing; its open questions belong to the interaction design |

The parts share context, not dependencies. 2b says what a selection holds and 2a where it is kept; 2d shows whether a connector can be pointed at, and 2b names what it points at. Each can be finished without the others' decisions.

Housekeeping, whenever convenient: remove the debugging `console.log` calls in `src/nodeDisplay/TreeNode.tsx`.

#### 2a: Workspace state and stores

**Done (later on 2026-12-10).** Workspace state lives in `src/stores/`: `pageNavigation` is global, and `projectWorkspace` holds each project's state, keyed by project id, in memory until a reload. The import layer's toggle is per project for now, and moves to a global store once there is a reason to share it. The rules are in the frontend's [`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules). Step 3's expanded folders and step 4's membership toggle belong in the project store.

#### 2b: Selection identity

**Done (later on 2026-12-10).** Workspace state refers to things by the identities the backend's domain already defines, and the backend issues no ids of its own. A node is identified by its node id, and a group of imports by a set of source–target node-id pairs. A pair stands for the relationship between two files, so it follows the imports between them across refetches. Edge ids are never stored. Moving a file or renaming a namespace changes its identity; whether state is migrated when that happens is a separate decision. Backend-issued ids were investigated and rejected. The model, the reasons and the deferred questions are in the plan, [*How a selection refers to nodes and imports*](architecture-editor-plan.md#how-a-selection-refers-to-nodes-and-imports). The rule is in the frontend's [`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules). There is nothing to implement on its own: the first code that stores a selection implements the model. Its deferred questions went to [step 3](#step-3-make-folders-collapsible) (reporting partly covered connectors) and the [interaction design](#design-the-workspace-interactions).

#### 2c: Vocabulary across surfaces

**Done (later on 2026-12-10), with no term changed.** The frontend's vocabulary is confirmed: its statuses `allowed`, `disallowed` and `unclassified` follow `design.md`, and the frontend introduces no terms of its own. The differences between the backend's surfaces, such as *unclassified*, `undefined-*` and *unassigned* for a missing namespace, are acknowledged and left as they are. A future change of a term is a deliberate decision across every surface and contract it touches, the violation kinds `disallowed-import` and `undefined-*` included, and is work of its own. What was confirmed is the frontend's vocabulary and that principle, not every term the backend uses today. The comparison and the decision are in the plan's [*Vocabulary*](architecture-editor-plan.md#vocabulary), and the principle is a working rule in depend's [`CLAUDE.md`](../../CLAUDE.md#working-rules). It handed step 4 one naming dependency: the allowed pairs' field is named under this principle ([step 4](#step-4-show-namespaces-and-allowed-relationships), *Relationship data*).

#### 2d: Connector hit-surface spike

**Done and adopted (later on 2026-12-10).** The spike added a separate, invisible hit surface to `DependencyLayer.tsx`: one wide stroke per connector, drawn from the same geometry and in the same order as the visible paths, which still take no pointer events. Its only behaviour is temporary hover feedback. In headless Chromium, every success criterion held on `depend-frontend`, the largest project available. Pointing within 5.5px picks out one connector, away from curves the boxes get the pointer, crossings go to the more severe connector, the hit paths follow every redraw, the idle picture is pixel-identical, and there is no noticeable cost. A self-loop could be tested only synthetically, because the backend never reports a self-import. A synthetic project with 1,600 connectors showed what matters at scale: one hover signal compared by every connector fans out to all of them, so hover and selection state has to be keyed by connector. The review adopted the approach: a separate hit group, pointer-inert visible paths, one shared geometry and routing result, and the existing drawing order. The 12px hit width is provisional, and the spike's local hover state is experimental. The decision, the finding, its numbers and its limitations are in the plan, [*Pointing at a connector*](architecture-editor-plan.md#pointing-at-a-connector). It handed the [interaction design](#design-the-workspace-interactions) four questions: who takes the pointer near a box, whether selection or hover is drawn over severity, the final hit tolerance, and keyboard and screen-reader access.

### Step 3: Make folders collapsible

**Track:** frontend. **Design:** decided (later on 2026-12-10). **Implementation:** next.

- **Purpose.** Keep the tree readable as layers are added. Agreed to be worth doing early ([plan, *Collapsible folders and scale*](architecture-editor-plan.md#collapsible-folders-and-scale)).
- **Agreed (review).** Lifting belongs in the pure connector derivation (`dependencyConnectors`), not in geometry or rendering. Collapsing and lifting ship together, because collapsing alone would make the imports of a collapsed folder silently disappear. Fact (code): a connector whose end has no rendered box is dropped today.
- **Decided (step 3).** The design is recorded in the plan, [*Collapsible folders and scale*](architecture-editor-plan.md#collapsible-folders-and-scale). In brief:
  - Collapsed folder ids live in the project workspace store. All folders are expanded by default, the root can't be collapsed, and the folders inside a collapsed one keep their own state.
  - A pure derivation maps each node to its nearest visible ancestor, using only the tree. It doesn't assume that the graph draws only files.
  - `dependencyConnectors` lifts imports through that map: one connector per visible source and target, coloured by its worst status, with counts of imports by status, keeping its file-to-file pairs.
  - Imports within a collapsed folder aren't drawn.
  - A separate pure derivation gives each collapsed folder two distinct counts: the violations of its descendants' imports, unresolved ones included, and its descendant files with no namespace.
  - The visual treatment is provisional: a worst-status outline and the two counts.
  - Geometry and routing don't change. No selection is added; coverage of a connector's pairs is calculated separately once selection exists, which answers the question 2b handed this step.
- **Tests (*Decided (step 3)*).** Fact (code): Vitest is already a dev dependency of the frontend (`vitest`, `@vitest/ui` and `@vitest/coverage-v8`, with the `test`, `test:ui` and `coverage` scripts), but has no configuration and no tests. The pure derivations get colocated `*.test.ts` files that run in Vitest's Node environment. No dependency is added. An earlier version of this step said a runner would be a new dependency; that was wrong. The frontend's `CLAUDE.md` and `README.md`, which say there are no tests, are updated when the first test lands.
- **Can proceed because.**
  - Fact (docs): the contract allows the frontend to merge connectors and lift their ends to the nearest visible ancestor ([*Edges*](../../docs/config-server-api.md#edges)).
  - Collapsed folders, keyed by node id, have a home: the project workspace store from [2a](#2a-workspace-state-and-stores).
  - Aggregated connectors keep their underlying node-id pairs, as [2b](#2b-selection-identity) decided. It doesn't need 2c, 2d or the interaction design.
- **Blocked by.** Nothing.
- **Left for the [interaction design](#design-the-workspace-interactions):** the final visual treatment of collapsed folders and their counts, how a partly covered connector looks and behaves, expanding along the path to a selection, and how showing and hiding groups of files relates to collapsing.
- **Outcome.** Folders that collapse and expand, imports lifted and counted, and collapsed folders that show their violations and their files with no namespace. Aggregated connectors keep their node-id pairs, so a selection stays meaningful across expanding once selection exists.

It comes before step 4 so that the namespace layers are designed against a tree that can already collapse. Neither step needs the other's results, so the two can swap if there is a reason to.

### Design the workspace interactions

**Track:** design discussion. **Design:** later, deliberately. **Implementation:** broken into steps once the design exists.

- **Purpose.** Design how the workspace's interactions and visual layers work together, rather than fixing each one on its own. It was moved out of step 2 so that the foundation doesn't wait for it, and so that it isn't settled piecemeal (*Agreed (step 2 discussion)*).
- **Topics, designed together:**
  - namespace highlighting;
  - hovering over violations;
  - displaying dependency information;
  - showing and hiding groups of files. How this relates to step 3's collapsing is open;
  - step 3's provisional folder indicators: the final visual treatment of a collapsed folder, its violations and its files with no namespace, and whether folders expand along the path to a selection;
  - selection and the inspector: what can be selected, single or multiple selection, and what the inspector shows for a file, a group of imports, a namespace and a relationship;
  - 2b's deferred questions: what the user sees for selected identities that no longer resolve after a refetch, and whether they are removed; whether state is migrated when the user renames or moves something through the application; how a partly covered connector looks and behaves; and storing an individual or unresolved import, if a feature needs it ([plan](architecture-editor-plan.md#deferred-questions));
  - how the visual layers interact: the import layer's modes and its default presentation (the plan notes that showing every import is busy at about 50 edges), focus and presets;
  - keyboard and screen-reader access to connectors;
  - 2d's questions: who takes the pointer where a connector's hit area covers a box, whether a selected or hovered connector should take the pointer and be drawn before a more severe one, the final hit tolerance (12px is provisional), and what replaces the spike's experimental hover state ([plan](architecture-editor-plan.md#pointing-at-a-connector)).
- **Not settled before this step (*Agreed (step 2 discussion)*):** the import layer's modes, its default presentation, and the inspector's contents.
- **Inputs, not decisions:**
  - the plan's proposals for [layers, focus and presets](architecture-editor-plan.md#the-workspace-one-page-several-layers) and for a [selection-only first form](architecture-editor-plan.md#why-relationships-need-namespace-level-anchors) of the relationship layer;
  - [2b](#2b-selection-identity)'s identities and [2d](#2d-connector-hit-surface-spike)'s finding ([plan](architecture-editor-plan.md#pointing-at-a-connector));
  - experience with step 3 and step 4's membership display;
  - reference projects for readability and defaults: a freshly initialised one and a grouped one at least.
- **Can proceed because.** Nothing built so far depends on these decisions.
- **Blocked by.** Nothing. It is better informed after 2b, 2d and step 3, but doesn't have to wait for them.
- **Needed by.** Step 4's relationship layer, which is reached through selection, and step 8, which edits through selection and the inspector.
- **Outcome.** An interaction design recorded in the plan, and its implementation broken into steps in this roadmap.

### Step 4: Show namespaces and allowed relationships

**Track:** frontend; the relationship part also backend and contract. **Design:** ready, through visual exploration. **Implementation:** membership display now, since [2a](#2a-workspace-state-and-stores) gave its toggle a home; the relationship layer after its relationship data and the [interaction design](#design-the-workspace-interactions).

- **Purpose.** Make namespace membership visible, and show allowed relationships read-only, each with its own toggle, including relationships that no import uses (Agreed, plan [*Allowed relationships*](architecture-editor-plan.md#allowed-relationships-in-the-workspace) and [*Showing namespace membership*](architecture-editor-plan.md#showing-namespace-membership)).
- **Work.**
  - **Membership display:**
    - both slots visible and distinct;
    - a folder's own label drawn so it never reads as its files' namespace;
    - folder summaries computed from the analysis;
    - a freshly initialised project, with one namespace per file, still readable. Fact (code): `depend-frontend/depend.json` is such a project, with 31 file namespaces.
  - **The namespace selector** (*Agreed (2026-12-10)*):
    - It lists the names observed in the analysis: the names in file memberships and, once they exist, in the allowed pairs. This is a union of names the backend sent, so it involves no configuration semantics.
    - Folder labels are presentation metadata, not selector entries. They stay available to the display, for example for how a collapsed folder is shown.
    - D4b's "in use" set and dead-copy elimination aren't used here. They belong to the later level-view work ([pulled in by editing](#the-namespace-in-use-list)).
  - **Relationship data (backend, contract), done when the relationship part starts.** This is what remains of the former step 1:
    - **Contents:** the allowed pairs only, with no namespace list (*Agreed (2026-12-10)*).
    - **One definition:** the exposed pairs and `find_violations` share one definition of what the rules allow, so the two can't drift apart (*Agreed (2026-12-10)*).
    - **Proposal:** the pairs go in `/api/analysis`, from the same load as the memberships. They are computed in `violations/`, which owns rule evaluation, through `project/`, and carried as a field on `ProjectReport` ([*Who owns what*](../../docs/architecture.md#who-owns-what)).
    - **Open:** the field's name, and how the field enters the contract. The name follows [2c](#2c-vocabulary-across-surfaces)'s boundary: it adds a term to the contract, so it is chosen as a term of the whole application, not of the frontend (today `design.md` speaks of rules, and the mutation design of allowed pairs). That is a dependency of the field alone, decided with it; it blocks nothing else in this step. How the field enters the contract before the mutation design's D5 is approved. The options are an ordinary addition described in `design.md`'s terms (*Rule Evaluation* already specifies what rules allow), a provisional marker, waiting for D5, or approving this part of D5 on its own.
    - **Then:** record the outcome in its homes (the contract and README, `architecture.md`, and D5 in the mutation design, noting what is implemented). Implement it following [*Adding an API endpoint*](../../docs/architecture.md#adding-an-api-endpoint): deterministic order, and regenerated types from `cargo test`.
  - **Relationship layer.** Its proposed first form is selection-only ([plan](architecture-editor-plan.md#why-relationships-need-namespace-level-anchors)): select a namespace, from a file's memberships or from the selector; list its allowed targets and sources; highlight its member files, and count them inside collapsed folders. How selecting, highlighting and inspecting work is decided in the [interaction design](#design-the-workspace-interactions), not in this step.
  - **Colour:** derived in the frontend, as presentation.
- **Can proceed because.**
  - Fact (code): memberships and folder labels are already in the analysis, so membership display, and the selector's names from memberships, can start now that 2a has given the membership toggle a home.
  - The relationship layer needs data the analysis doesn't have: a permitted import doesn't say which pair allowed it, and an unused pair leaves no trace ([the facts above](#what-the-backend-investigation-established)). With the pairs, looking up a relationship's members is a lookup on memberships, not evaluation.
  - The pairs rest on specified semantics, and need nothing that doesn't exist yet. Fact (code): `ProjectReport` already keeps the `folders` declarations "so a caller never has to read `depend.json` again", a precedent for keeping more of the same load.
- **Blocked by.**
  - Membership display: nothing, now that 2a is done.
  - The relationship part: the relationship data's open decisions and its implementation, and the interaction design.
- **Deliberately not in this step:**
  - the level view, provenance, `permittedBy`, consequences, a version token, an explicit verdict per import, and changes to failure behaviour;
  - arrows coloured by the relationship that permits them. With both slots' memberships and the pairs, the permitting pair could be worked out exactly, but only by repeating `find_violations` in the frontend. That is what `permittedBy` is for. (Corrected in the reassessment: the earlier reason, that it would be an approximation that misleads through the other slot, was wrong.)
  - the namespace lane, which is investigated after this step.
- **Outcome.** The read-only workspace: memberships visible, and for any namespace its allowed relationships and the members on each side, reached through the interactions the interaction design chose.

### Step 5: Give configuration failures one meaning across the CLI, the LSP and the API

**Track:** backend, contract. **Design:** needs a short investigation and a design. **Implementation:** after agreement. Any time before step 7.

- **Purpose.** One backend definition of when a configuration is usable, so that the CLI, the LSP and the frontend present the same states instead of interpreting failures by where they happen to be raised. It also makes a broken configuration repairable once editing exists.
- **Work.**
  - Design a shared classification of configuration states, decided in one place in the backend and presented by each interface in its own way. The investigation's proposal has three states:
    - **unparseable:** no configuration exists; only a text editor can repair it;
    - **parsed but invalid:** today that means invalid patterns, each identified by slot, namespace and pattern text;
    - **valid.**
  - Decide how each interface presents each state, and give the API's failure a type, so that a frontend can show which pattern is invalid without parsing a message.
  - Decide how the LSP keeps one snapshot per project, so that its startup and document analyses use the same configuration.
- **Can proceed because.** The failure pipeline has been mapped (see [the facts above](#what-the-backend-investigation-established)), and the step depends on nothing in steps 2–4.
- **Blocked by.** Nothing for the design. Implementation changes contracts and needs explicit agreement:
  - the LSP's messages and their timing (`design.md`, [*lsp*](../../docs/design.md#lsp));
  - the API's failure shape (contract §1);
  - the CLI's messages.
- **Outcome.** One backend function decides a project's configuration state; the three interfaces present the same states; an API failure names the invalid pattern.

It sits after the read-only workspace because nothing there needs it, and before the write path because writing has to know what a broken configuration is.

### Step 6: Decide the editing scope

**Track:** design discussion. **Design:** ready. **Implementation:** not applicable.

- **Purpose.** Decide which operations and which editor experiences belong to the first version, before the write path is designed in detail, so that only what is in scope has to be decided (*Agreed (review)*; mutation design D11).
- **Work.** Decide:
  - the first operations: relationships only (Allow, Disallow), or classifications and namespaces too. The plan proposes relationships first: they are idempotent and exactly undoable, while classification operations involve precedence;
  - the place of the visual and form editors;
  - the operation that builds the write path first: the specifier policy ([`future-ideas.md` §2.3](../../docs/future-ideas.md#23-a-first-mutation-set-the-specifier-policy)) or Allow and Disallow;
  - the specifier-policy operation, which D1 implies but D3–D4b don't define. It belongs with the form editor (*Agreed (review)*) and needs adding to the mutation design;
  - whether the language server's stale configuration after an API edit is acceptable in the first version ([`design.md`, *lsp*](../../docs/design.md#lsp));
  - whether the first version offers **precedence editing** (Classify or Move level with a placement) or **a form listing classifications in order**. Either one would bring an ordered view of classifications into the API; without them, the level view stays internal;
  - whether classification editing is in scope. If it is, provenance is pulled in (see [Provenance](#provenance)).
- **Can proceed because.** D1–D4b are agreed. The step depends on nothing, but it is better informed by experience with step 4, which is why it comes here.
- **Blocked by.** Nothing.
- **Outcome.** D11 recorded in the mutation design, and the scope of steps 7 and 8.

### Step 7: Build the write path

**Track:** backend, contract. **Design:** after step 6. **Implementation:** after its decisions.

- **Purpose.** Write `depend.json` safely through intent operations, for the operations step 6 puts in scope.
- **Work.**
  - **Auth.** No endpoint may write until a per-launch token and a `Host` check exist ([`CLAUDE.md`, critical reminder 7](../../CLAUDE.md#critical-reminders)). The proposal and its four open decisions are in [`future-ideas.md` §2.1](../../docs/future-ideas.md#21-auth-a-per-launch-token-and-a-host-check).
  - **Safe writing (D6):** serialised, atomic writes, and whether a version guard is still needed now that operations reference content.
  - **Encoding (D7), only the parts in scope:** unknown keys and formatting; how Disallow splits a grouped rule; where Classify's edits land.
  - **Validation (D8).**
  - **The overwrite writer** ([`future-ideas.md` §2.2](../../docs/future-ideas.md#22-an-overwrite-writer-in-config)), and a test client that can send bodies and headers.
  - **The operation API (D9):** routes, request and response formats, how "succeeded without change" is reported, and batches (needed for rewiring and for a form that saves several changes).
  - **Internal views in the backend:** the pair set, the in-use set, and, if classification operations are in scope, the level view. They stay internal unless step 6 decided otherwise.
  - **One way to build a pattern from a path:** reuse `init`'s path-to-pattern logic for D3's path subjects instead of copying it.
- **Can proceed because.**
  - D1–D4b are agreed, and the contract's conventions for mutations are set (§5).
  - Deduction: the operations fit the existing boundaries: pure functions on `DependConfig`, glob validation in `namespaces/`, the read–validate–apply–write sequence in `project/`, status mapping in `api/`.
  - After a mutation, the frontend refetches the analysis (contract §5). That stays the direction unless a concrete reason to change it appears.
- **Blocked by.** Step 6's scope, step 5's configuration states, and this step's own decisions (auth, D6–D9).
- **Outcome.** The operations in scope work over HTTP, behind auth, and are followed by an authoritative refetch.

### Step 8: Edit in the workspace

**Track:** frontend. **Design:** after steps 4 and 6, and the interaction design. **Implementation:** after step 7.

- **Purpose.** Change the configuration where it is visible: the visual editor first, and the form editor if step 6 puts it in the first version.
- **Work.**
  - Relationship editing at the namespace anchors: Allow, Disallow, and rewiring as a batch ([D4](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations)).
  - "Allow" offered on a forbidden import. Deduction (reassessment): its candidates are the combinations of the source file's and the target file's memberships, at most four. The forbidden verdict already says that none of them is allowed, so listing them takes nothing from the backend beyond the analysis and moves no rule evaluation into the frontend. Which candidates to offer, and how, is a design question for this step.
  - Classification and namespace editing ([D3](../../docs/config-server-mutation-design.md#d3-classification-operations), [D4b](../../docs/config-server-mutation-design.md#d4b-namespace-operations)), if in scope.
  - The form editor, if in scope.
  - Affected items show as pending until the refetched analysis arrives.
  - The interaction principles are proposals in the plan ([*Editing the configuration*](architecture-editor-plan.md#editing-the-configuration)): imports are evidence, never handles; references are typed; consequences come from the backend; undo is exact for relationships.
- **Can proceed because.** The operations and their identities are agreed, and the frontend only issues intent and refetches.
- **Blocked by.** Step 7, step 4 for the anchors, and the [interaction design](#design-the-workspace-interactions) for selection and the inspector. Classification editing also needs [provenance](#provenance).
- **Outcome.** The configuration can be changed in the workspace, and every result shown comes from the backend.

## Current next step

**Step 3's design is decided. Next: implement step 3, or step 4's membership display.**

- **All four parts of step 2 are done.** 2a, 2b and 2c were decided; 2d's spike was tried and its hit surface adopted.
- **Step 3 is ready to implement.** Its decisions are recorded ([step 3](#step-3-make-folders-collapsible)), and its tests use the Vitest already installed.
- **Step 3 and step 4's membership display need nothing from the backend.** Both work on today's analysis, including the namespace selector's names from memberships, and both need only 2a.
- **The interaction design comes later, deliberately.** It is needed only by step 4's relationship layer and by editing, and is better informed by 2b, 2d and step 3. 2d handed it questions about who takes the pointer.
- **The backend comes in with the relationship layer.** The allowed pairs are the one addition the read-only workspace needs, and they are decided and built when the relationship part of step 4 starts. Their remaining decisions are small: the field's name and how it enters the contract.

Failure semantics (step 5), editing scope (step 6), the level view, provenance and `permittedBy` can all wait.

## Capabilities pulled in by a consumer

These aren't scheduled. Each is designed when the first feature that needs it is being designed, and its API shape is decided then, not before.

### `permittedBy` and the consequences of a relationship

- **Requirement to record (*Agreed (review)*).** A later answer to "which relationships permit this import" must refer to the identities the allowed pairs use: relationships as `(A, B)` name pairs, plus the slot on each side. Rules have no identity, so the answer refers to pairs, never to rules.
- **What it takes.**
  - Fact (code): `find_violations` (`src/violations/find_violations.rs`) short-circuits, so this needs a full enumeration, not just keeping data that is already computed.
  - Deduction: nothing upstream of `violations/` changes. One import can be permitted by several pairs, and one pair can permit it through up to four slot combinations.
  - Changing `violations/`'s output needs the justification required by critical reminders 2 and 3, because the CLI and the LSP don't use it.
- **Consequences** ("what becomes a violation if this relationship is removed?") are rule evaluation applied to a hypothetical configuration, so the backend computes them. The two candidate routes are an enumeration with a summary, or re-evaluation (see [Previews](#previews-staged-changes-and-suggestions)).
- **Candidate first consumers:**
  - the relationship inspector showing the imports a relationship permits (an extension of step 4);
  - the effect of a Disallow (step 8);
  - arrows coloured by the relationship that permits them;
  - insights such as unused, redundant and sole-support relationships ([plan, *Insights*](architecture-editor-plan.md#insights-unused-and-redundant-permissions)).

### Provenance

- **Purpose.** Explain why a file has its namespace, and whether it has a pattern of its own, which the UI needs before it can offer Unclassify honestly ([D3, *Unclassify*](../../docs/config-server-mutation-design.md#unclassify-slot-subject)).
- **What it takes.** Fact (code): `last_match` finds the winning declaration and discards it. The investigation's proposal is to expose resolved results: the winning slot and pattern text, and whether the pattern is the file's own literal. The level stays internal.
- **Pulled in by:** classification editing, if step 6 puts it in scope, or an inspector that explains memberships.

### The namespace "in use" list

- **Purpose.** The namespaces the configuration uses, as [D4b](../../docs/config-server-mutation-design.md#d4b-namespace-operations) defines "in use". That includes a name whose classifications match no current file, which the analysis doesn't show. The read-only workspace doesn't use it: its selector lists the names observed in the analysis (step 4, *Agreed (2026-12-10)*).
- **What it takes.** Deduction: one part of the [level view](../../docs/config-server-mutation-design.md#the-level-view), dropping dead copies of patterns, together with the allowed pairs.
- **Pulled in by:** namespace or classification editing, and only if the client needs the list itself, for example for a picker of existing namespaces. Rename and Delete apply "in use" in the backend when they refuse or succeed without change, so they may not need the list on the client.

### Previews, staged changes and suggestions

- **Purpose.** Show what an operation would do before it is applied (D10), and offer suggestions as proposed operations ([mutation design, *Suggestions*](../../docs/config-server-mutation-design.md#suggestions)).
- **What it takes.** Deduction: the graph doesn't depend on the configuration, so the backend can re-run the namespace and rule stages for a hypothetical configuration against the same graph. That one mechanism could also answer `permittedBy`'s consequences.
- **Pulled in by:** a safety model in step 8 that chooses staged changes, or a Delete that should show its effect first. Either would move this into step 7.

### The namespace lane

A lane of namespace chips beside the tree, with relationships drawn as arcs ([plan, *Why relationships need namespace-level anchors*](architecture-editor-plan.md#why-relationships-need-namespace-level-anchors)). It is a candidate, not a commitment.

- **Pulled in by:** experience with step 4's selection-first form.
- **What to investigate then:**
  - the coordinate frame;
  - a router for arcs and self-loops;
  - scaling to many namespaces;
  - readability across the tree.
- **Test against:** a freshly initialised project and a grouped one.

### Ordered classifications in the API

Only if step 6 puts precedence editing or an ordered classification form in scope. Until then, the level view stays internal to the backend.

### Further views

A namespace map, a relationship matrix or an SVG export ([`future-ideas.md` §3](../../docs/future-ideas.md#3-smaller-ideas)). There is no work until a need is found. Virtualising the tree is reconsidered only if a real project shows the need.

## Decisions to make later

Each question is asked when its step or capability is next. None of them is an immediate task. The allowed pairs' decisions are in [Step 4](#step-4-show-namespaces-and-allowed-relationships), under *Relationship data*.

**Step 2 (workspace foundation):** each part lists its own open questions.

- **2b:** decided. Its deferred questions are listed under step 3 and the interaction design below.
- **2c:** decided, with no term changed. A future change of a term would be a cross-surface decision of its own, and none is planned.
- **2d:** decided: the hit surface is adopted. Its remaining questions belong to the interaction design below.

**Step 3 (collapsible folders):** decided; see [step 3](#step-3-make-folders-collapsible). Its remaining visual and interaction questions belong to the interaction design. The test-runner question rested on a mistake: Vitest was already a dev dependency, so no dependency is added.

**The interaction design:** the topics listed in [the step](#design-the-workspace-interactions), including how a namespace is selected without anchors, what the inspector shows for each kind of thing, how members are highlighted, the import layer's modes and default, and which projects serve as references. The step 4 questions about selecting, inspecting and highlighting moved here, and so did 2b's deferred questions about selection.

**Step 4 (namespaces and relationships):**

- the allowed pairs' field name, chosen under 2c's principle as a term of the whole application, and how the field enters the contract;
- the visual form of membership;
- where colours come from. If user-chosen colours are stored, they would be the first state to persist across a reload, which 2a left out until something needs it.

**Step 5 (configuration states):**

- whether to unify failure semantics as proposed;
- accepting the contract changes that follow;
- how the LSP keeps one snapshot.

**Step 6 (editing scope):** the list in the step itself.

**Step 7 (write path):**

- the four auth decisions, including whether reads need the token. If they do, every existing client changes;
- D6: whether writes need a version guard;
- D7 and D8, as far as the scope needs them;
- D9;
- whether requests name files by node id or by path. Contract §5 says "a file in a request is a path", while its other conventions say requests use the ids that queries returned. Node ids are percent-encoded, and the backend compares ids rather than joining them;
- whether a mutation's response should ever carry query data. Today it doesn't (contract §5).

**Step 8 (editing in the workspace):**

- the safety model: modeless with undo, an explicit edit mode, or staged changes;
- how external edits are noticed (refetching on window focus is the simple start);
- undo for classifications;
- whether namespace drafts exist;
- D3's open detail about a directory whose two patterns already disagree;
- which of a forbidden import's candidate pairs "Allow" offers, and how. Where the candidates come from is no longer open: see step 8's work;
- whether a Disallow shows its consequences first. That pulls in `permittedBy` or previews.

**With the capability that needs it:**

- the shape of `permittedBy`, and whether there is a summary per relationship;
- how consequences are computed;
- the shape of provenance;
- previews (D10);
- whether the lane is adopted;
- presets;
- further views;
- whether an import's verdict becomes explicit in the API, or "no violation means permitted" stays a documented invariant.

## How this roadmap has changed

**From the plan's order** (the review, 2026-12-10):

- Editing starts with its scope, which narrows the write path's decisions (*Agreed (review)*).
- `permittedBy` waits for its first consumer: adding a field later is additive, so only the requirement and the identities are fixed now (*Agreed (review)*).
- The form editor has an explicit place (*Agreed (review)*).
- Collapsing and membership display need only the workspace foundation.

**From the backend investigation** (later the same day):

- **Steps in place of stages and packages.** The six stages and their packages became eight ordered steps, plus capabilities pulled in by a consumer:
  - the old 1.1 and 1.2 became step 2;
  - the old 2.2 and 4.1 became step 4;
  - the old 5.1–5.3 became step 7, and 5.4–5.6 became step 8;
  - the old 2.3, 4.2 and 6.1–6.3 became capabilities pulled in by a consumer.
- **The read-model investigation is done.** Step 1 is now a design discussion with a short list of decisions, and the earlier comparison of a new endpoint with extensions of `/api/config` and `/api/analysis` has been narrowed. `/api/analysis` is the proposed home, and `/api/config` is the raw encoding. (Since the reassessment: step 1 was folded into step 4.)
- **The contract question is smaller.** Pairs rest on `design.md`, not on D4.
- **The level view left stage 2.** No read-only capability needs it. It is now an internal backend concern, built with the operations that need it. It would reach the API only through a concrete editing capability.
- **Analysis failure moved.** Whether the configuration can be repaired after a failed analysis no longer depends on where the read model lives. It belongs to the configuration states of step 5, and the inconsistency between interfaces is part of the same problem.
- **No version for the read-only workspace,** if step 1 keeps one load. D6 decides on its own whether writes need one. (Since the reassessment: if the allowed pairs in step 4 come from the same load.)
- **The namespace list.** The first pass suggested deriving it in the frontend; the second proposed a backend list, because "which namespaces exist" is a semantic judgment. It is a decision in step 1. (Decided after the reassessment: see below.)
- **Dropped:** the question of a temporary frontend expansion of rules. It contradicts the agreed division of work, and the backend slice is small. Reopen it only if step 1 stalls. (Since the reassessment: the slice is step 4's relationship data.)

**From the reassessment of the analysis contract** (later on 2026-12-10). The earlier investigation was checked against what `/api/analysis` already provides:

- **What the backend investigation established** now separates the analysis data that exists, the allowed pairs and `permittedBy`. It also records that an import's evaluated namespaces are its nodes' memberships, and how far the existing data explains each verdict.
- **The namespace-list contradiction is resolved.** The deductions had said that no list of namespaces needs the level view, while step 1 named D4b's "in use", which does need part of it, as the candidate definition. The two kinds of list are now told apart.
- **Step 1 was folded into step 4.** The allowed pairs are the only backend data the read-only workspace lacks, and only the relationship layer uses them. Steps 2, 3 and step 4's membership display need nothing from the backend. Step 2 is now the next step.
- **The relationship data is narrower.**
  - Agreed (2026-12-10): the allowed pairs only, with no backend namespace list, sharing one definition with `find_violations`.
  - Not needed for one field: a named read-model structure (proposal).
  - Still open: the field's name and its route into the contract.
- **The namespace selector** lists the names observed in memberships and pairs (*Agreed (2026-12-10)*). Folder labels stay presentation metadata, not selector entries. D4b's "in use" list became a [capability pulled in by editing](#the-namespace-in-use-list).
- **The reason arrows aren't coloured by their permitting relationship was corrected.** It wouldn't be an approximation: it would repeat `find_violations`.
- **Where "Allow" candidates come from is settled.** They are the combinations of the two files' memberships, given a forbidden verdict.

**From the step 2 discussion** (later on 2026-12-10):

- **Step 2 became four independent parts**, so that each can be investigated, decided and implemented without designing the whole workspace first: 2a workspace state, 2b selection identity, 2c vocabulary and 2d the hit-surface spike.
- **The inspector and the wider interactions moved out** into [*Design the workspace interactions*](#design-the-workspace-interactions), designed together later. The import layer's modes, its default presentation and the inspector's contents are no longer step 2 decisions. Step 4's questions about selecting, inspecting and highlighting moved there too, and step 4's relationship layer and step 8 now wait for it.
- **Workspace state** (*Agreed (step 2 discussion)*): never a second source of truth; some state belongs to the project being viewed and some may be shared. Keeping state in stores outside components, in a shared module, is your preference. The earlier proposal of one place per project page was replaced. Structure, scope, navigation and persistence are open.
- **Selection identity:** the direction is agreed, and the plan now holds the proposed model and its open details.
- **Vocabulary:** one vocabulary on every surface, with changes decided across all of them (*Agreed (step 2 discussion)*). The plan's *permitted* and *forbidden* proposal was frontend-only, so it now stands only as a possible cross-surface change. No term was changed.
- **The hit-surface spike** keeps its *Agreed (review)* approach and now has a purpose and success criteria of its own.
- **Dependencies narrowed.** Step 3 needs only 2a, and step 4's membership display needs only 2a. Previously both waited for the whole of step 2.

**From step 2a** (later on 2026-12-10):

- **2a is done** and reduced to a summary. Its decisions are rules in the frontend's [`CLAUDE.md`](../CLAUDE.md#working-rules):
  - stores in `src/stores/`, with `pageNavigation` global and `projectWorkspace` keyed by project id;
  - the import layer's toggle is per project for now;
  - state survives navigation in memory, and nothing persists across a reload.
- **Step 3 and step 4's membership display are unblocked**, and the proposed next part of step 2 is 2d.

**From step 2b** (later on 2026-12-10):

- **2b is done** and reduced to a summary. The model is in the plan's [*How a selection refers to nodes and imports*](architecture-editor-plan.md#how-a-selection-refers-to-nodes-and-imports), and the rule "stable identities, never edge ids" in the frontend's [`CLAUDE.md`](../CLAUDE.md#working-rules).
- **Backend-issued ids were investigated before 2b was accepted, and rejected.** The domain's natural keys (paths, names, `(A, B)`, slot and pattern text) already are backend-owned identities. A registry would need state the API doesn't have, could be no more stable than the keys behind it, and would be lost on restart. The reasons are recorded with the model.
- **Classification identity wasn't decided again.** 2b refers to D2, which already decides it.
- **Deferred questions moved** to step 3 (reporting partly covered connectors) and to the interaction design (identities that no longer resolve, state migration on a rename or move, single or multiple selection, individual imports).

**From step 2c** (later on 2026-12-10):

- **2c is done** and reduced to a summary, with no term changed. The decision is in the plan's [*Vocabulary*](architecture-editor-plan.md#vocabulary), with the comparison of surfaces kept as it was, and the principle is a working rule in depend's [`CLAUDE.md`](../../CLAUDE.md#working-rules).
- **Claude's proposal to change nothing now was accepted.** The frontend's `allowed`, `disallowed` and `unclassified` stay. The backend's inconsistencies are recorded, not scheduled.
- **Step 4's field name is a dependency, not a blocker.** It follows 2c's boundary and is decided with the field.
- **The next part of step 2 is 2d**, the only one left.

**From step 2d** (later on 2026-12-10):

- **2d is done** and reduced to a summary. The spike's code is in `DependencyLayer.tsx`; its finding is in the plan's [*Pointing at a connector*](architecture-editor-plan.md#pointing-at-a-connector).
- **The review adopted the hit surface** (*Decided (step 2d)*), with adjustments reserved for the interaction design: the spike's structure is the basis, the 12px width is provisional, and its local hover state is experimental.
- **Severity ordering already existed** in `dependencyConnectors`, so the spike added no ordering policy.
- **New questions went to the interaction design:** who takes the pointer near a box, whether a selected or hovered connector should be on top, and the final hit tolerance.
- **Step 2 is complete**, and the next step is step 3 or step 4's membership display.

**From the step 3 design review** (later on 2026-12-10):

- **Step 3's design is decided** (*Decided (step 3)*), not yet implemented. The design is in the plan's [*Collapsible folders and scale*](architecture-editor-plan.md#collapsible-folders-and-scale); [step 3](#step-3-make-folders-collapsible) summarises it.
  - One connector per visible source and target, coloured by its worst status, with counts of imports by status.
  - Imports within a collapsed folder aren't drawn.
  - Collapsed folders count their descendants' violations and their files with no namespace, as two distinct counts.
  - All folders are expanded by default, the collapsed ids are kept in the project workspace store, nested state is kept, and the root can't be collapsed.
  - The visual treatment is provisional.
  - Connectors keep their file-to-file pairs.
- **The question 2b handed on is answered:** the derivation reports pairs, and a connector's coverage by a selection is a separate calculation, added with selection.
- **The test runner was corrected.** The roadmap said a runner would be a new dependency, but Vitest was already one. Step 3's pure derivations will have colocated tests in Vitest's Node environment.
- **Handed to the interaction design:** the final visual treatment of collapsed folders and their counts, and expanding along the path to a selection, besides 2b's question of how a partly covered connector looks.

## Documentation mismatches found

Found while writing this roadmap, and in a documentation audit on 2026-12-10, which corrected the rest. These remain, each for you to decide:

- Contract §5 says a file in a request is a path, which may conflict with node ids (see step 7's decisions). The doc comment of `src/api/api_router.rs` says clients never send filesystem paths. Left for step 7.
- **Self-imports.** Found in step 2d. The backend drops an import that resolves to its own file (`src/dependencies/resolve_dependencies.rs`, tested by `ignores_self_imports`), but `design.md` doesn't say so. Meanwhile the frontend draws a self-loop (`selfLoop` in `routeDependencies.ts`) and the plan's selection model defines a self-import's pair `(a, a)`, though neither can occur with today's backend. Which is intended is for you to decide.
- The doc comment of `handle_initialize` (`src/lsp/initialize.rs`) says each `depend.json` is loaded once. The documents now record the second load in the startup analysis as a known inconsistency (`design.md`, [*lsp*](../../docs/design.md#lsp)); the comment is code and wasn't changed. Step 5 covers one snapshot per project.

## Keeping this roadmap current

- When a decision is made, record it in its authoritative home ([What this roadmap is for](#what-this-roadmap-is-for)), mark it here, and update the steps it unblocks.
- When a step is done, reduce it to one line that links to where its outcome now lives.
- The roadmap is removed together with the plan, by agreement, once nothing in either remains that isn't recorded elsewhere ([plan, *When this plan has served its purpose*](architecture-editor-plan.md#when-this-plan-has-served-its-purpose)).
