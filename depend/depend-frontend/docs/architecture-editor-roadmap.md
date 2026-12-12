# Architecture editor: working roadmap

**Working document: the order of work, not a specification.** Written on 2026-12-10 from the [intermediary plan](architecture-editor-plan.md) and a review of its order held the same day. Reorganised later on 2026-12-10 into an ordered sequence of steps, after two investigations of the backend, carried out in conversation and summarised in [What the backend investigation established](#what-the-backend-investigation-established). Revised again later on 2026-12-10, after a reassessment of what the existing `/api/analysis` contract already provides: step 1 was folded into step 4. Revised once more later on 2026-12-10, after a discussion of step 2: it was split into four independent parts, and the inspector and the wider interactions moved to a design step of their own ([*How this roadmap has changed*](#how-this-roadmap-has-changed)). Decisions taken in the review are marked *Agreed (review)*, decisions taken after the reassessment *Agreed (2026-12-10)*, and decisions taken in the step 2 discussion *Agreed (step 2 discussion)*. Everything else about order and packaging is a proposal. Step 2a was decided and implemented later on 2026-12-10, and steps 2b and 2c were decided the same day with nothing to implement (marked *Decided (step 2b)* and *Decided (step 2c)* where they are recorded). Step 2d's spike was implemented and tried later on 2026-12-10, and the review adopted its hit-surface approach (marked *Decided (step 2d)* in the plan). Step 3's design was decided later on 2026-12-10 (marked *Decided (step 3)*), and implemented the same day. Nothing else here is implemented, and no contract or term has changed. On 2026-12-12 the backend and API steps moved to depend's root [roadmap](../../docs/roadmap.md), and the backend investigation's findings to the backend documentation ([*How this roadmap has changed*](#how-this-roadmap-has-changed)).

## What this roadmap is for

The [plan](architecture-editor-plan.md) describes what the architecture editor should become, the concepts it works with, and the design options for each part. This roadmap answers a narrower question: **what is the next useful thing to do, and why can we do it without deciding everything else first?**

It owns the order of the frontend's implementation work, and says when each of its open questions has to be answered.

Backend, API and cross-cutting work is in depend's root [roadmap](../../docs/roadmap.md#this-roadmap-and-the-frontends). That includes the editor's backend parts: the allowed pairs, configuration states and the editing API.

- **A step here that needs backend work** says *Needs root roadmap* with the ticket's id.
- **The root ticket** names the step under *Needed by*.
- **Neither roadmap repeats the other's tickets or decisions.**

This roadmap doesn't own the content of any decision. When a decision is made, it goes to its authoritative home:

| Outcome | Authoritative home |
|---|---|
| Configuration semantics: namespaces, membership, rule evaluation | [`docs/design.md`](../../docs/design.md) |
| The HTTP contract | [`docs/config-server-api.md`](../../docs/config-server-api.md), with [`README.md`](../../README.md) kept in step |
| Editing design, while it is under discussion | [`docs/config-server-mutation-design.md`](../../docs/config-server-mutation-design.md) (D1–D11) |
| Code organisation and ownership | [`docs/architecture.md`](../../docs/architecture.md) |
| Backend, API and cross-cutting implementation work, and its order | depend's root [roadmap](../../docs/roadmap.md) |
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

**Moved to the backend documentation on 2026-12-12.** The findings of the backend investigation of 2026-12-10 and its reassessment were rechecked against the code, and now live where the backend's documentation keeps them:

- **What the analysis can and can't tell the workspace.** This covers memberships from one load, the verdict per import, the allowed pairs and `permittedBy` that nothing computes, how far the data explains a verdict, and the namespace list and level view. It is in the mutation design's [*What the analysis tells a client today*](../../docs/config-server-mutation-design.md#what-the-analysis-tells-a-client-today). The agreed shape of the relationship data is in its D5, and the requirement that `permittedBy` refers to pairs is in [D4](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations).
- **How the CLI, the LSP and the API classify the same configuration failure differently.** In `design.md`, *Commands* ([*Configuration errors*](../../docs/design.md#commands)).
- **How rule evaluation records verdicts**, and why `/api/analysis` doesn't repeat a violation's memberships. In `architecture.md`, [*Rules and violations*](../../docs/architecture.md#rules-and-violations).
- **What was already documented:**
  - the separate loads of `/api/config` and `/api/analysis`, in the mutation design's [*Who else reads `depend.json`*](../../docs/config-server-mutation-design.md#who-else-reads-dependjson);
  - the validation split, in the contract's [`GET /api/config`](../../docs/config-server-api.md#43-get-apiconfigprojectid);
  - the shared pipeline, in `architecture.md`, [*One analysis, three front ends*](../../docs/architecture.md#one-analysis-three-front-ends);
  - the LSP's double load, since fixed by root roadmap [1.c](../../docs/roadmap.md#1c-the-language-server-keeps-one-configuration-snapshot-per-project): the language server now keeps one snapshot ([`design.md`, *lsp*](../../docs/design.md#lsp)).

The investigation's proposals became backend tickets in the root [roadmap](../../docs/roadmap.md): the allowed pairs (5.a), configuration states (6.a) and the editing API (feature 7).

## The progression

The numbers give the recommended order. Where two steps can run at the same time, the step says so.

```text
1. (folded into 4; its data is root roadmap 5.a)
2. Workspace foundation: four independent parts, in any order
   2a  Workspace state and stores                        done
   2b  Selection identity (decision)                     done
   2c  Vocabulary across surfaces                        done
   2d  Connector hit-surface spike (frontend)            done
3. Collapsible folders (frontend)                        done
   Self-loop removal (frontend cleanup)                  needs nothing; any time
   Workspace interactions (design)                       needs nothing; informed by 2b, 2d, 3
4. Namespaces and allowed relationships
   ├─ membership display (frontend)                      needs 2a
   └─ relationship layer (frontend)                      needs root 5.a (allowed pairs)
                                                         and the interaction design
   ── the read-only workspace is complete ──
5. Presenting configuration states (frontend)            needs root 6.a
6. Where the visual and form editors fit (discussion)    with or after root 7.a
7. (moved: the write path is root 7.b–7.e)
8. Editing in the workspace (frontend)                   needs 4, root 7.b and 7.e,
                                                         and the interaction design

Pulled in by a consumer, not scheduled: the namespace lane and further
views here; permittedBy, provenance and previews in the root roadmap.
```

Steps 1–4, with the interaction design, make the read-only workspace, which is useful on its own. The interaction design has a name rather than a number, so that the other steps keep theirs. Steps 5–8 add editing, on top of the root roadmap's backend work ([features 6 and 7](../../docs/roadmap.md#order-of-work)). The capabilities that come after both are [pulled in by the first feature that needs them](#capabilities-pulled-in-by-a-consumer).

### Step 1: Folded into step 4

Step 1 was a backend read-model slice that had to come first. The reassessment found that the only backend data the read-only workspace lacks is the allowed pairs, and that only the relationship part of step 4 uses them. They are now root roadmap ticket [5.a](../../docs/roadmap.md#5a-the-allowed-pairs-in-apianalysis), which step 4's relationship layer needs. The number is kept so that the other steps' numbers stay stable.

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

#### 2a: Workspace state and stores

**Done (later on 2026-12-10).** Workspace state lives in `src/stores/`: `pageNavigation` is global, and `projectWorkspace` holds each project's state, keyed by project id, in memory until a reload. The import layer's toggle is per project for now, and moves to a global store once there is a reason to share it. The rules are in the frontend's [`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules). Step 3's expanded folders and step 4's membership toggle belong in the project store.

#### 2b: Selection identity

**Done (later on 2026-12-10).** Workspace state refers to things by the identities the backend's domain already defines, and the backend issues no ids of its own. A node is identified by its node id, and a group of imports by a set of source–target node-id pairs. A pair stands for the relationship between two files, so it follows the imports between them across refetches. Edge ids are never stored. Moving a file or renaming a namespace changes its identity; whether state is migrated when that happens is a separate decision. Backend-issued ids were investigated and rejected. The model, the reasons and the deferred questions are in the plan, [*How a selection refers to nodes and imports*](architecture-editor-plan.md#how-a-selection-refers-to-nodes-and-imports). The rule is in the frontend's [`CLAUDE.md`, *Working rules*](../CLAUDE.md#working-rules). There is nothing to implement on its own: the first code that stores a selection implements the model. Its deferred questions went to [step 3](#step-3-make-folders-collapsible) (reporting partly covered connectors) and the [interaction design](#design-the-workspace-interactions).

#### 2c: Vocabulary across surfaces

**Done (later on 2026-12-10), with no term changed.** The frontend's vocabulary is confirmed: its statuses `allowed`, `disallowed` and `unclassified` follow `design.md`, and the frontend introduces no terms of its own. The differences between the backend's surfaces, such as *unclassified*, `undefined-*` and *unassigned* for a missing namespace, are acknowledged and left as they are. A future change of a term is a deliberate decision across every surface and contract it touches, the violation kinds `disallowed-import` and `undefined-*` included, and is work of its own. What was confirmed is the frontend's vocabulary and that principle, not every term the backend uses today. The comparison and the decision are in the plan's [*Vocabulary*](architecture-editor-plan.md#vocabulary), and the principle is a working rule in depend's [`CLAUDE.md`](../../CLAUDE.md#working-rules). It handed step 4 one naming dependency: the allowed pairs' field is named under this principle ([step 4](#step-4-show-namespaces-and-allowed-relationships), *Relationship data*).

#### 2d: Connector hit-surface spike

**Done and adopted (later on 2026-12-10).** The spike added a separate, invisible hit surface to `DependencyLayer.tsx`: one wide stroke per connector, drawn from the same geometry and in the same order as the visible paths, which still take no pointer events. Its only behaviour is temporary hover feedback. In headless Chromium, every success criterion held on `depend-frontend`, the largest project available. Pointing within 5.5px picks out one connector, away from curves the boxes get the pointer, crossings go to the more severe connector, the hit paths follow every redraw, the idle picture is pixel-identical, and there is no noticeable cost. A self-loop could be tested only synthetically, because the backend never reports a self-import. A synthetic project with 1,600 connectors showed what matters at scale: one hover signal compared by every connector fans out to all of them, so hover and selection state has to be keyed by connector. The review adopted the approach: a separate hit group, pointer-inert visible paths, one shared geometry and routing result, and the existing drawing order. The 12px hit width is provisional, and the spike's local hover state is experimental. The decision, the finding, its numbers and its limitations are in the plan, [*Pointing at a connector*](architecture-editor-plan.md#pointing-at-a-connector). It handed the [interaction design](#design-the-workspace-interactions) four questions: who takes the pointer near a box, whether selection or hover is drawn over severity, the final hit tolerance, and keyboard and screen-reader access.

### Step 3: Make folders collapsible

**Done (later on 2026-12-10).** Folders collapse and expand, imports are lifted to the nearest visible node and grouped into one connector per visible source and target, keeping their file pairs, and a collapsed folder shows its violations and its files with no namespace as two separate counts. The design and how it is implemented are in the plan's [*Collapsible folders and scale*](architecture-editor-plan.md#collapsible-folders-and-scale); the visual treatment and the collapse control are provisional, and their final form belongs to the [interaction design](#design-the-workspace-interactions).

### Remove the self-loop

**Track:** frontend cleanup. **Backend:** nothing. **Needs:** nothing, and it can be done at any time.

Root roadmap [1.d](../../docs/roadmap.md#1d-decide-and-specify-how-self-imports-are-treated) decided that self-imports stay dropped. `design.md` specifies it ([*Analysed Imports*](../../docs/design.md#analysed-imports)), and the contract guarantees that an edge's `targetId` is never its own `sourceId` ([*Invariants*](../../docs/config-server-api.md#invariants)). The workspace still has code and tests for drawing a file's self-import, a case the backend never produces. Remove:

- in `src/workspace/imports/routeDependencies.ts`: `selfLoop`, its `LOOP_REACH` and `LOOP_INSET` constants, the `sourceId === targetId` branch in the router, and the self-import line of the header comment;
- in `src/workspace/imports/dependencyConnectors.ts`: the doc comments that mention a visible file's self-import, on `targetId` and on `dependencyConnectors`;
- in `src/test/workspace/imports/dependencyConnectors.test.ts`: the tests *keeps a self-import* and *keeps a visible file's self-import and leaves out a hidden one's*.

To decide while doing it: whether the rule in `dependencyConnectors` becomes simply "a connector whose two visible ends are the same node is left out". Today it leaves out a collapsed folder's internal imports but keeps a file's self-import.

Not affected: imports within a collapsed folder stay undrawn, and the namespace lane's arc for a namespace's pair with itself, which a rule can allow, is a different thing.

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
  - 2d's questions: who takes the pointer where a connector's hit area covers a box, whether a selected or hovered connector should take the pointer and be drawn before a more severe one, the final hit tolerance (12px is provisional), and what replaces the spike's experimental hover state ([plan](architecture-editor-plan.md#pointing-at-a-connector)). Step 3 settled the first question for its collapse control alone, provisionally: the control lies above the connectors, because a hit stroke otherwise took its click ([plan](architecture-editor-plan.md#collapsible-folders-and-scale)).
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

**Track:** frontend. Its relationship data is backend work, root roadmap [5.a](../../docs/roadmap.md#5a-the-allowed-pairs-in-apianalysis). **Design:** ready, through visual exploration. **Implementation:** membership display now, since [2a](#2a-workspace-state-and-stores) gave its toggle a home; the relationship layer after root 5.a and the [interaction design](#design-the-workspace-interactions).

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
    - D4b's "in use" set and dead-copy elimination aren't used here. They belong to the later level-view work, a backend capability in the root roadmap ([*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them)).
  - **Relationship data: Needs root roadmap [5.a](../../docs/roadmap.md#5a-the-allowed-pairs-in-apianalysis)**, the allowed pairs in `/api/analysis`. Its agreed shape, its open decisions and its implementation are owned there. The open decisions are the field's name, chosen under [2c](#2c-vocabulary-across-surfaces)'s principle as a term of the whole application, and how the field enters the contract.
  - **Relationship layer.** Its proposed first form is selection-only ([plan](architecture-editor-plan.md#why-relationships-need-namespace-level-anchors)): select a namespace, from a file's memberships or from the selector; list its allowed targets and sources; highlight its member files, and count them inside collapsed folders. How selecting, highlighting and inspecting work is decided in the [interaction design](#design-the-workspace-interactions), not in this step.
  - **Colour:** derived in the frontend, as presentation.
- **Can proceed because.**
  - Fact (code): memberships and folder labels are already in the analysis, so membership display, and the selector's names from memberships, can start now that 2a has given the membership toggle a home.
  - The relationship layer needs data the analysis doesn't have: a permitted import doesn't say which pair allowed it, and an unused pair leaves no trace ([mutation design, *What the analysis tells a client today*](../../docs/config-server-mutation-design.md#what-the-analysis-tells-a-client-today)). With the pairs, looking up a relationship's members is a lookup on memberships, not evaluation.
- **Blocked by.**
  - Membership display: nothing, now that 2a is done.
  - The relationship layer: root roadmap [5.a](../../docs/roadmap.md#5a-the-allowed-pairs-in-apianalysis), and the interaction design.
- **Deliberately not in this step:**
  - the level view, provenance, `permittedBy`, consequences, a version token, an explicit verdict per import, and changes to failure behaviour;
  - arrows coloured by the relationship that permits them. With both slots' memberships and the pairs, the permitting pair could be worked out exactly, but only by repeating `find_violations` in the frontend. That is what `permittedBy` is for. (Corrected in the reassessment: the earlier reason, that it would be an approximation that misleads through the other slot, was wrong.)
  - the namespace lane, which is investigated after this step.
- **Outcome.** The read-only workspace: memberships visible, and for any namespace its allowed relationships and the members on each side, reached through the interactions the interaction design chose.

### Step 5: Give configuration failures one meaning across the CLI, the LSP and the API

**Moved to the root roadmap on 2026-12-12, apart from its frontend part.**

- **The backend part** is root roadmap ticket [6.a](../../docs/roadmap.md#6a-one-classification-of-configuration-states-for-the-cli-the-lsp-and-the-api): the classification of configuration states, the typed API failure, and the contract changes they need.
- **The language server's single snapshot**, once part of this step, is root ticket [1.c](../../docs/roadmap.md#1c-the-language-server-keeps-one-configuration-snapshot-per-project).

What remains here is the frontend's side:

- **Purpose.** Show a project's configuration state in the workspace, in the states 6.a defines, so that the frontend presents the same states as the CLI and the LSP. Once the API's failure is typed, a failed project can show which pattern is invalid without parsing a message.
- **Needs root roadmap** [6.a](../../docs/roadmap.md#6a-one-classification-of-configuration-states-for-the-cli-the-lsp-and-the-api). 6.a decides the states and what each interface has to convey. How the workspace shows them is decided here, once 6.a is agreed.
- **Outcome.** A project whose configuration is unparseable or invalid shows that state, and, for an invalid pattern, which one.

### Step 6: Decide the editing scope

**Track:** design discussion. **Design:** with or after root roadmap [7.a](../../docs/roadmap.md#7a-decide-the-first-versions-operations). **Implementation:** not applicable.

- **Purpose.** Decide the first version's editor experiences: where the visual editor (primary) and the form editor (secondary) fit (*Agreed (review)*; the editor part of mutation design D11).
- **The operations part of D11 is root roadmap 7.a.** That covers:
  - the first operations;
  - the operation that builds the write path first;
  - the specifier-policy operation;
  - the language server's staleness after an edit;
  - precedence editing or an ordered form;
  - whether classification editing is in scope.
- **Agreed (review):** the specifier-policy operation belongs with the form editor.
- **Needs root roadmap** [7.a](../../docs/roadmap.md#7a-decide-the-first-versions-operations): which editors make sense depends on which operations the first version has. The two can be discussed together.
- **Can proceed because.** D1–D4b are agreed. It is better informed by experience with step 4.
- **Outcome.** D11's editor part recorded in the mutation design, and the scope of step 8.

### Step 7: Build the write path

**Moved to the root roadmap on 2026-12-12.** The write path is backend and contract work, ordered after the first version's operations ([7.a](../../docs/roadmap.md#7a-decide-the-first-versions-operations)):

- auth, root [7.b](../../docs/roadmap.md#7b-auth-a-per-launch-token-and-a-host-check);
- safe writing, [7.c](../../docs/roadmap.md#7c-safe-writing);
- validation, [7.d](../../docs/roadmap.md#7d-validation);
- the operation API, [7.e](../../docs/roadmap.md#7e-the-operation-api-and-the-operations-in-scope).

Step 8 needs them. The number is kept so that the other steps' numbers stay stable.

### Step 8: Edit in the workspace

**Track:** frontend. **Design:** after steps 4 and 6, and the interaction design. **Implementation:** after root roadmap [7.e](../../docs/roadmap.md#7e-the-operation-api-and-the-operations-in-scope), and with it 7.b–7.d.

- **Purpose.** Change the configuration where it is visible: the visual editor first, and the form editor if step 6 puts it in the first version.
- **Work.**
  - Relationship editing at the namespace anchors: Allow, Disallow, and rewiring as a batch ([D4](../../docs/config-server-mutation-design.md#d4-allowed-pair-operations)).
  - "Allow" offered on a forbidden import. Deduction (reassessment): its candidates are the combinations of the source file's and the target file's memberships, at most four. The forbidden verdict already says that none of them is allowed, so listing them takes nothing from the backend beyond the analysis and moves no rule evaluation into the frontend. Which candidates to offer, and how, is a design question for this step.
  - Classification and namespace editing ([D3](../../docs/config-server-mutation-design.md#d3-classification-operations), [D4b](../../docs/config-server-mutation-design.md#d4b-namespace-operations)), if root [7.a](../../docs/roadmap.md#7a-decide-the-first-versions-operations) puts them in scope.
  - The form editor, if step 6 places it in the first version.
  - Affected items show as pending until the refetched analysis arrives.
  - The interaction principles are proposals in the plan ([*Editing the configuration*](architecture-editor-plan.md#editing-the-configuration)): imports are evidence, never handles; references are typed; consequences come from the backend; undo is exact for relationships.
- **Can proceed because.** The operations and their identities are agreed, and the frontend only issues intent and refetches.
- **Needs root roadmap** [7.b](../../docs/roadmap.md#7b-auth-a-per-launch-token-and-a-host-check), for the token every write sends, and [7.e](../../docs/roadmap.md#7e-the-operation-api-and-the-operations-in-scope), for the operations. Through 7.e it also needs 7.c and 7.d. Classification editing also needs provenance, a backend capability ([*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them)).
- **Blocked by.** The root tickets above, step 4 for the anchors, and the [interaction design](#design-the-workspace-interactions) for selection and the inspector.
- **Outcome.** The configuration can be changed in the workspace, and every result shown comes from the backend.

## Current next step

**Step 3 is done. Next: step 4's membership display.**

- **All of step 2 and step 3 are done.** Folders collapse, imports are lifted, and the pure derivations have the frontend's first tests.
- **Step 4's membership display needs nothing from the backend.** It works on today's analysis, including the namespace selector's names from memberships, and needs only 2a. It is designed against a tree that can already collapse, which was the reason step 3 came first.
- **The interaction design comes later, deliberately.** It is needed only by step 4's relationship layer and by editing. It now has step 3's provisional folder indicators and collapse control to work from, besides 2b's and 2d's questions.
- **The backend comes in with the relationship layer.** The allowed pairs are the one backend addition the read-only workspace needs. They are root roadmap [5.a](../../docs/roadmap.md#5a-the-allowed-pairs-in-apianalysis), which has to be ready when step 4's relationship layer starts.

Configuration states (root 6.a, and step 5's presentation), the editing scope (root 7.a and step 6), the level view, provenance and `permittedBy` can all wait.

## Capabilities pulled in by a consumer

These aren't scheduled. Each is designed when the first feature that needs it is being designed, and its API shape is decided then, not before. The backend capabilities are owned by the root roadmap's [*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them); their headings stay here as pointers. The frontend's own are the namespace lane and further views.

### `permittedBy` and the consequences of a relationship

Backend capability, owned by the root roadmap: *`permittedBy` and the consequences of a relationship* under [*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them). The frontend features that bring it in are listed there.

### Provenance

Backend capability, owned by the root roadmap: *Provenance* under [*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them). The frontend features that bring it in are listed there.

### The namespace "in use" list

Backend capability, owned by the root roadmap: *The "in use" namespace list* under [*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them). The frontend features that bring it in are listed there.

### Previews, staged changes and suggestions

Backend capability, owned by the root roadmap: *Previews, staged changes and suggestions* under [*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them). The frontend features that bring it in are listed there.

### The namespace lane

A lane of namespace chips beside the tree, with relationships drawn as arcs ([plan, *Why relationships need namespace-level anchors*](architecture-editor-plan.md#why-relationships-need-namespace-level-anchors)). It is a candidate, not a commitment.

- **Pulled in by:** experience with step 4's selection-first form.
- **What to investigate then:**
  - the coordinate frame;
  - a router for arcs, including a namespace's pair with itself;
  - scaling to many namespaces;
  - readability across the tree.
- **Test against:** a freshly initialised project and a grouped one.

### Ordered classifications in the API

Backend capability, owned by the root roadmap: *Ordered classifications in the API* under [*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them). The frontend features that bring it in are listed there.

### Further views

A namespace map, a relationship matrix or an SVG export ([`future-ideas.md` §3](../../docs/future-ideas.md#3-smaller-ideas)). There is no work until a need is found. Virtualising the tree is reconsidered only if a real project shows the need.

## Decisions to make later

Each question is asked when its step or capability is next. None of them is an immediate task. Backend and API decisions are owned by their tickets in the root [roadmap](../../docs/roadmap.md). This list keeps the frontend's questions, and links to the backend decisions they wait for.

**Step 2 (workspace foundation):** each part lists its own open questions.

- **2b:** decided. Its deferred questions are listed under step 3 and the interaction design below.
- **2c:** decided, with no term changed. A future change of a term would be a cross-surface decision of its own, and none is planned.
- **2d:** decided: the hit surface is adopted. Its remaining questions belong to the interaction design below.

**Step 3 (collapsible folders):** done; see [step 3](#step-3-make-folders-collapsible). Its remaining visual and interaction questions belong to the interaction design.

**The interaction design:** the topics listed in [the step](#design-the-workspace-interactions), including how a namespace is selected without anchors, what the inspector shows for each kind of thing, how members are highlighted, the import layer's modes and default, and which projects serve as references. The step 4 questions about selecting, inspecting and highlighting moved here, and so did 2b's deferred questions about selection.

**Step 4 (namespaces and relationships):**

- waiting on root [5.a](../../docs/roadmap.md#5a-the-allowed-pairs-in-apianalysis): the allowed pairs' field name, chosen under 2c's principle as a term of the whole application, and how the field enters the contract;
- the visual form of membership;
- where colours come from. If user-chosen colours are stored, they would be the first state to persist across a reload, which 2a left out until something needs it.

**Step 5 (configuration states):**

- how the workspace shows each configuration state, once root [6.a](../../docs/roadmap.md#6a-one-classification-of-configuration-states-for-the-cli-the-lsp-and-the-api) is agreed.
- Whether to unify failure semantics, and the contract changes that follow, are decided in 6.a. The language server's snapshot is [1.c](../../docs/roadmap.md#1c-the-language-server-keeps-one-configuration-snapshot-per-project).

**Step 6 (editing scope):** the list in the step itself.

**Step 7 (write path):** moved to root roadmap [7.b–7.e](../../docs/roadmap.md#7-configuration-editing-api), with its decisions:

- the four auth decisions, including whether reads need the token. If they do, every frontend client changes;
- D6–D9;
- whether requests name files by node id or by path;
- whether a mutation's response should ever carry query data.

**Step 8 (editing in the workspace):**

- the safety model: modeless with undo, an explicit edit mode, or staged changes;
- how external edits are noticed (refetching on window focus is the simple start);
- undo for classifications, which waits on root [7.a](../../docs/roadmap.md#7a-decide-the-first-versions-operations)'s scope;
- whether namespace drafts exist. This waits on root [7.d](../../docs/roadmap.md#7d-validation): D8 decides whether a pair may name a namespace with no classifications;
- D3's open detail about a directory whose two patterns already disagree. This is a backend decision in the mutation design, owned by root [7.e](../../docs/roadmap.md#7e-the-operation-api-and-the-operations-in-scope) if classification operations are in scope;
- which of a forbidden import's candidate pairs "Allow" offers, and how. Where the candidates come from is no longer open: see step 8's work;
- whether a Disallow shows its consequences first. That brings in `permittedBy` or previews, which are backend capabilities in the root roadmap ([*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them)).

**With the capability that needs it:**

- whether the lane is adopted;
- presets;
- further views.

These are owned by the root roadmap's [*Built when a feature needs them*](../../docs/roadmap.md#built-when-a-feature-needs-them):

- the shape of `permittedBy`, and whether there is a summary per relationship;
- how consequences are computed;
- the shape of provenance;
- previews (D10);
- whether an import's verdict becomes explicit in the API.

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

**From step 3's implementation** (later on 2026-12-10):

- **Step 3 is done** and reduced to a summary. How it is implemented is in the plan's [*Collapsible folders and scale*](architecture-editor-plan.md#collapsible-folders-and-scale).
- **The frontend has tests.** The pure derivations have colocated Vitest tests, which run with the existing Vite configuration and no configuration of their own. The frontend's `CLAUDE.md` and `README.md` say how to run them.
- **One pointer question was met early.** The connectors' hit strokes covered a collapse control and took its click. The control now lies above the connectors, provisionally and for that control only; the general question stays with the interaction design.
- **The `console.log` housekeeping is done.**
- **The next step is step 4's membership display.**

**From the visibility switches** (2026-12-11):

- **Three status switches were added outside the numbered steps**: *Disallowed imports*, *Unclassified (no namespace)* and *Allowed imports*, with *Enable all* and *Disable all*. They are per-project store state, presentation only, and filter the derived connectors and folder indicators by status. What they do is in the plan's [*The workspace: one page, several layers*](architecture-editor-plan.md#the-workspace-one-page-several-layers).
- **The interaction design still decides** the import layer's modes, presets and final controls. The switches are an input to it, not a decision.
- **The next step is unchanged:** step 4's membership display.

**From the split with depend's root roadmap** (2026-12-12):

- **Two roadmaps.** depend now has a root [roadmap](../../docs/roadmap.md) for backend, API and cross-cutting work, and this roadmap keeps the frontend's implementation work. Each owns its own tickets and decisions. A dependency across the boundary is written *Needs root roadmap* here and *Needed by* there.
- **Moved to the root roadmap:**
  - step 4's relationship data (5.a);
  - step 5's configuration states (6.a), with its LSP snapshot as 1.c;
  - the operations part of step 6's editing scope (7.a);
  - step 7's write path (7.b–7.e);
  - the backend capabilities (`permittedBy`, provenance, the "in use" list, previews and ordered classifications), and the question of explicit verdicts;
  - the backend decisions in *Decisions to make later*;
  - the documentation mismatches, now tickets 1.c, 1.d and 7.e.
- **Kept here:**
  - the frontend parts of steps 4 and 8;
  - step 5's presentation of configuration states, made an explicit part of the step;
  - step 6's editor experiences;
  - the interaction design, the namespace lane and further views.

  Steps 5 and 7 keep their numbers, step 7 as a pointer.
- **The backend investigation's findings** were rechecked against the code and moved to the backend documentation: see [*What the backend investigation established*](#what-the-backend-investigation-established).

## Documentation mismatches found

These were found while writing this roadmap, and in a documentation audit on 2026-12-10, which corrected the rest. The remaining ones are backend matters, now owned by root roadmap tickets:

- **Contract §5 versus node ids.** Contract §5 says a file in a request is a path, while the doc comment of `src/api/api_router.rs` says clients never send filesystem paths. This is root [7.e](../../docs/roadmap.md#7e-the-operation-api-and-the-operations-in-scope)'s open decision on node id or path.

## Keeping this roadmap current

- When a decision is made, record it in its authoritative home ([What this roadmap is for](#what-this-roadmap-is-for)), mark it here, and update the steps it unblocks.
- When a step is done, reduce it to one line that links to where its outcome now lives.
- When a step needs backend or API work, find or add its ticket in the root [roadmap](../../docs/roadmap.md), write *Needs root roadmap <id>* here, and check that the root ticket names the step under *Needed by*. Don't track backend work or its decisions here.
- The roadmap is removed together with the plan, by agreement, once nothing in either remains that isn't recorded elsewhere ([plan, *When this plan has served its purpose*](architecture-editor-plan.md#when-this-plan-has-served-its-purpose)).
