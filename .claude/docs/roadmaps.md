# Roadmaps

*Shared convention. Moved here from the rule `roadmaps-and-specs.md` and the `write-doc` skill; awaiting verification ([migration notes](README.md#migration)).*

These conventions define what a roadmap, its tickets, statuses and dependencies mean in every project that uses the workflow, and how a roadmap is written. They hold whenever a roadmap is read or changed, whatever the task.

Related guidance lives elsewhere:

- **The constraints,** such as who may change a status and when a ticket may be marked Ready: the rule [`roadmaps-and-specs.md`](../rules/roadmaps-and-specs.md). A project's `CLAUDE.md` can state exceptions.
- **A ticket's documents:** [`exploration-documents.md`](exploration-documents.md) and [`implementation-specs.md`](implementation-specs.md).
- **The procedures:** `/explore` explores work and changes the roadmap's structure, `explore-to-spec` writes a ticket's specs and takes it to Ready, and `write-doc` documents an implemented ticket and completes it.

## When a project uses this workflow
The roadmap and its tickets are optional. A project opts in by establishing a roadmap, and that is the user's decision: running `/explore` doesn't opt it in. Once a project has a roadmap, all of these conventions apply to it. What a project without one does instead is in [`project-documentation.md`, *In a project without a roadmap*](project-documentation.md#in-a-project-without-a-roadmap).

Some names are fixed, because the roadmaps rule loads by them:

- **the roadmap** is `docs/roadmap.md`, in the project or in the package it belongs to;
- **a further roadmap** beside it is `docs/roadmap-<name>.md`;
- **the tickets' documents** are in `docs/implementation-spec/`.

## What a roadmap owns
A roadmap is a project's concise index of the work it intends to implement, and of the work it has completed. Someone can pick the next useful piece of work from it, or take one ticket and find where its context lives. It owns:

- which work is planned or completed, and why each piece exists;
- its order, its status and its dependencies;
- the names of the decisions each ticket still needs;
- the link to each ticket's exploration document and specs.

It doesn't hold the context itself, which has homes of its own:

- **The ticket's agreed intent** (its purpose, scope, behaviour and decisions, the facts they rest on): its exploration document. This includes decisions with lasting meaning, such as a contract or the architecture, until they are built.
- **What is built,** and the reasons behind it: the authoritative document that owns the subject. The ticket links to it.
- **Implementation context** (implementation details, the changes to make and how to verify them): the ticket's specs.
- **Options and proposals under discussion:** the exploration document, or the conversation. The ticket names the open decision, nothing more.

The one exception is a small component with no documentation of its own. Its few requirements can sit in the ticket until it's built. Then what still matters becomes that component's documentation, for example its doc comment.

Completed tickets stay, with the status Done, as a record of what was finished. The roadmap doesn't describe how the work went, and it isn't a change log: Git holds the history, and lasting outcomes live in the authoritative documents.

## Tickets, parents and labels
- **Tickets, features and steps.** A ticket is one unit of work. A feature is a coherent outcome, such as "reports can be exported". Its steps are the smaller pieces of it that can be explored and implemented on their own. A feature with a single step is fine.
- **Implementation tickets and decision tickets.** Most tickets end in implemented code. A decision ticket ends in decisions, recorded in its exploration document, that other tickets build, and its title starts with *Decide* or *Investigate*.
- **Parents.** A parent is a ticket that has been decomposed into children. It stays in the roadmap as a coordination entry, saying why the work exists and how it's divided. Each child has its own outcome, its own dependencies and its own documents. Each child is understandable on its own: its entry says how it serves the parent's goal.
- **Labels.** Labels such as `2`, `2.b` and `2.b.a` organise the roadmap and show the hierarchy. A feature has one flat table, with each parent's children following its row. Labels may change whenever the roadmap is reorganised, so references and dependencies always use ids.
- **Order.** The order of sections and rows is the recommended sequence of work. Generally the smaller, simpler change comes first, as long as dependencies are respected, and steps of different features may interleave. Move a ticket when its decisions are premature or hard to settle, or when other work should come first.

## Permanent ids
- **The format is the project's.** An id is a prefix plus a short unique code. The prefix is stated once: at the top of the project's main roadmap, or in its `CLAUDE.md` if it has no roadmap. One namespace covers all of a project's roadmaps, and any idea or decision that needs an id.
- **Every feature gets an id. A step gets a derived id when it's traced on its own:** explored, depended on or referred to. The derived id is the parent's id plus a letter (`ab-7m2x-b`). Small, tightly coupled steps share their feature's id. A child of a child derives from its own parent (`ab-7m2x-c-a`).
- **The letter shows lineage, nothing else.** It is the next letter not yet used under that parent anywhere in the project. It doesn't correspond to a label, a position, or the order in which children were added.
- **An id is unique and stable.** It doesn't change when the ticket is reordered, relabelled, reworded or moved, and it stays searchable after the work is done. The [roadmaps rule](../rules/roadmaps-and-specs.md#ids) says what to check before assigning one.
- **The id names the ticket's folder and its documents,** `<id>/<id>.explore.md` and `<id>/<id>.spec-a.md` (see [*A ticket's documents*](#a-tickets-documents)). The letters of specs are local to the folder and aren't ids. No other identifier is introduced.

## A ticket's documents
A ticket's documents live in a folder of its own, `docs/implementation-spec/<id>/`, in the project or package whose roadmap holds the ticket. The folder is created with its first document, and the ticket's entry links to its documents under **Spec:**. None of them has a status: the roadmap holds the ticket's status. Nor does the roadmap repeat what they say, such as whether a decision is agreed. The folder holds two kinds of document:

- **the exploration document, `<id>.explore.md`,** written by `/explore`: the ticket's intended outcome and its decisions ([`exploration-documents.md`](exploration-documents.md));
- **the implementation specs, `<id>.spec-a.md`, `<id>.spec-b.md` and so on,** written by `explore-to-spec`: the approved plan for the work ([`implementation-specs.md`](implementation-specs.md)).

A roadmap entry needs neither in order to exist. `/explore` and `explore-to-spec` create them as the ticket moves towards Ready.

## Statuses
| Status | Meaning |
|---|---|
| **Not started** | The ticket is recorded, but exploration has not begun. |
| **Opened** | Exploration is underway and its state is recorded (decisions, an exploration document, specs or a decomposition), but the outcome is not ready for implementation. It describes the work, not a session, so it stays Opened when a session ends. A decision ticket stays Opened until everything it decided is built; its exploration document shows whether it is still being explored. |
| **Blocked** | An unresolved dependency or external constraint, always named, prevents the ticket from going further. It can still be explored, and its agreed decisions are still recorded, but no other ticket can rely on them while it is Blocked. |
| **Ready** | The outcome is agreed and the specs are sufficiently complete, so the ticket is approved for implementation: every condition in [*When a ticket is Ready*](#when-a-ticket-is-ready) holds. |
| **Needs docs** | The outcome exists, and its documentation can be written now. Either an implementation ticket is implemented, or everything a decision ticket decided is built, or needed no building. |
| **Done** | The documentation is complete and the ticket has been finalized: its folder is gone, and its entry stays as a record. |

| Transition | When |
|---|---|
| Not started → Opened | Exploration records something |
| Opened → Ready | Every condition in *When a ticket is Ready* holds |
| Not started, Opened or Ready → Blocked | An unresolved dependency or a named blocker appears, even after the ticket became Ready |
| Blocked → Opened or Not started | The last blocker is resolved. The agreed decisions are checked first, because the change of status is what lets other tickets rely on them. The ticket is Opened if it has recorded state, otherwise Not started. A ticket that was Ready returns to Opened, and the Ready conditions are checked again against its starting point as it is now |
| Ready → Opened | Implementation, or a new exploration the user asks for, shows that the direction is wrong or out of date |
| Ready → Needs docs | The implementation is complete |
| Opened → Needs docs | Everything a decision ticket decided is built, or its document is approved and nothing in it needs building. Or every child of a parent has reached Needs docs or Done, or left the roadmap |
| Needs docs → Opened | A decision that needed no building is reopened before it is documented |
| Needs docs → Done | The documents are current and the ticket's folder is gone (see [*Completing a ticket*](#completing-a-ticket)) |

- **A new ticket starts as Not started.** It is Blocked instead if it already has an unresolved dependency or named blocker, and Opened if exploration has already recorded decisions for it. It is never created Ready.
- **One status at a time.** Blocked takes precedence while it lasts, even when exploration records more state.
- **A blocker always has an explicit reason:** a dependency wherever a ticket can be named, and a **Blocked by** line in the entry only where none can.
- **Ready doesn't start the work** (see *When a ticket is Ready*). The user decides when the work is implemented: in the current context, or later in a fresh one.
- **Needs docs is the normal step after implementation.** The documentation is part of the work, so the ticket stays until it's done.
- **A decision ticket never becomes Ready.** Other tickets build what it decides, so it stays Opened after its document is approved, and its document names the ticket that builds each decision.
- **A parent's status follows its children.** It is Opened while any child hasn't reached Needs docs, and Needs docs once every child has reached Needs docs or Done, or left the roadmap. It becomes Done only once every child is Done. A feature that is only a section heading shows no status of its own, but follows the same rule wherever its status matters, for example as a dependency.
- **Done is final.** A Done ticket isn't reopened: further work gets a new ticket.
- **Each status has one place.** A ticket's status and its *Depends on* are written only in its feature's table, and *Needs* only in its entry, so they can't drift apart.

## When a ticket is Ready
Ready means that the work is agreed and implementable. The user and Claude have agreed, and the implementation specs contain enough detail for an AI without prior conversation context to implement the work using the specs, the project's documentation and the code. What Ready permits, and what it doesn't, is a constraint, in the [roadmaps rule](../rules/roadmaps-and-specs.md#ready).

An entry in the roadmap needs no spec. `explore-to-spec` creates the specs as part of its workflow, and an implementation ticket is Ready once that has produced finished ones. So by the time it is Ready, every implementation ticket has an approved exploration document and at least one spec, however small it is.

An implementation ticket is Ready only when all of these hold:

1. **The user agrees** that the direction is right and that the work is sufficiently understood: they have approved the exploration document, and the specs as the plan.
2. **Claude agrees** that the investigation, the decisions and the direction are complete enough, and says so plainly, or says what's missing.
3. **An AI without prior conversation context could implement it.** It could read the specs, the exploration document, the documents they link and the relevant code, then implement and verify the outcome. It wouldn't need to ask what was meant, guess what was intended, or take a decision that is the user's. Choices within the boundaries the specs set are the implementation's, and facts readily found in the code needn't be written down.
4. **No intent is left open.** No open decision still affects the behaviour, the scope, a contract or significant architecture, such as which component owns what, or a new dependency. Every decision and every contract change the work makes is in the approved exploration document, and every decision of another ticket that it relies on is named and [available](#when-a-decision-is-available).
5. **Nothing blocks it.** Every dependency is resolved, and no named blocker remains.

Agreement isn't enough if the handover is incomplete. And whoever explored the work isn't a fresh context: their own check narrows the gaps, but can't prove there are none.

## Dependencies
A dependency names the prerequisite ticket by its id: under *Depends on* in the same roadmap, or under *Needs* in another (see [*Several roadmaps*](#several-roadmaps)).

- **An implementation dependency** is the default: the dependant needs the prerequisite's work to exist. It is resolved when the prerequisite reaches Needs docs, because its remaining documentation doesn't block the dependant, and it stays resolved once the prerequisite is Done.
- **A decision dependency,** written with a marker as `ab-7m2x-a (decision)`, needs only decisions. It is resolved when every decision the dependant relies on is named in its entry and [available](#when-a-decision-is-available). A dependency on a decision ticket is always a decision dependency, and carries the marker.
- **An implementation dependency on a parent** is resolved when the parent reaches Needs docs.
- **A resolved dependency is removed,** and the dependant's status is re-evaluated. So dependencies list only what is unresolved, and never name a ticket that is Done or has left the roadmap. The references to the decisions stay.
- **A blocker that isn't a ticket,** such as an external release, is a **Blocked by** line in the entry, saying what would resolve it.
- **Use ids, never labels,** in dependencies and other documents. A link to a ticket's heading is optional. Its anchor follows the heading text, so check it whenever the label or title changes.

### When a decision is available
Another ticket may rely on a decision when **it is marked Agreed in its ticket's exploration document, and that ticket isn't Blocked**. This holds for implementation tickets, decision tickets and parents alike, and whether or not the rest of the document is approved. The document says what is agreed ([`exploration-documents.md`, *Decisions*](exploration-documents.md#decisions)), and the status says whether it can be used.

- **A decision questioned by an item in *Returned from specification*** isn't relied on until the item is resolved.
- **Agreed can still change.** A later decision in the same exploration can reopen an earlier one. Then only the tickets that rely on that decision are affected, not those that rely on others in the same document.
- **Blocked withholds every decision of the ticket,** those the blocker has nothing to do with included. When another ticket needs one of them, or two tickets would wait for each other, the decision can move to a decision ticket of its own.

### Referring to another ticket's decision
A ticket names each decision it relies on under *References*, and the reference stays after the dependency is resolved. Searching for an id then finds every ticket that relies on its decisions, and which ones.

- **The form** is `ab-7m2x-b-a (decision)` with a link to the decision's heading. While that heading doesn't exist yet, the reference gives the question that needs an answer instead.
- **A reference that names no decision is incomplete.** It is allowed while nobody knows yet which decisions matter, but it never resolves the dependency. A ticket that needs everything decided so far lists each decision.
- **A decision added later is never relied on automatically.** It is added to the dependant's references, by agreement, if it matters to it.

For example, `ab-7m2x-b-b` needs to know how charts are rendered. Before `ab-7m2x-b-a` has been explored, its entry says "`ab-7m2x-b-a (decision)`: how charts are rendered", and the dependency is listed under *Depends on*. Once *Chart rendering* is **Agreed**, the reference links to it and the dependency goes. If `ab-7m2x-b-a` later also decides *Font embedding*, nothing changes for `ab-7m2x-b-b` unless that matters to it.

## Completing a ticket
`write-doc` completes a ticket in Needs docs. The authoritative documents become current, links are pointed at the documented outcome, the ticket's whole folder is deleted, exploration document and specs alike, and the ticket becomes Done. It stays on the roadmap as a completed record.

Until then, two things are `/explore`'s: the dependencies on the ticket, which are resolved once it reaches Needs docs, and any decision that has to be transferred because the ticket didn't build it.

These conditions protect what unfinished tickets still need:

- **The folder is deleted only when no unfinished ticket relies on anything that exists only there.** What such a ticket relies on must have reached its lasting home: an authoritative document, or the roadmap itself for a decision about scope or order. A reference that names no decision counts as relying on the whole document.
- **An unbuilt decision is transferred first.** If it's still needed, it moves in full, with its reasoning, to the exploration document of the ticket that will build it.
- **The ticket becomes Done only when its folder is gone** and its outcome is documented where it deserves to be.

Until every condition holds, the ticket stays in Needs docs. A decision ticket rarely needs a transfer, because it stays Opened until everything it decided is built.

Who may delete a ticket or its folder, and when, is a constraint, in the [roadmaps rule](../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder).

## The format
- **The top of the roadmap** states its scope and the project's id prefix, or links to where the prefix is stated.
- **Each feature section** has a heading with its label, title and id; a short paragraph on the outcome and why it matters, linking its exploration document if it has one; one flat table of its steps, with the columns Label, Step, Id, Status and Depends on; and a short entry for each ticket.
- **An entry stays short.** It holds the ticket's Why, its cross-roadmap dependencies, its references, the names of its open decisions, its **Spec:** link, and the ids it replaces. It never holds options, proposals or implementation context.
- **A Done ticket's row and entry stay where they are.** The entry loses its **Spec:** line, and its references point to the documentation.

### Writing a ticket entry
A feature section looks like this:

```markdown
## 2. Export reports (ab-7m2x)

Users can export a report as CSV or PDF, so they can share results outside the app.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 2.a | CSV export | ab-7m2x-a | Ready | none |
| 2.b | PDF export | ab-7m2x-b | Opened | none |
| 2.b.a | Decide how charts are rendered in a PDF | ab-7m2x-b-a | Opened | none |
| 2.b.b | PDF export of tables and charts | ab-7m2x-b-b | Blocked | ab-7m2x-b-a (decision), ab-7m2x-a |

### 2.b PDF export (ab-7m2x-b)
- **Why:** a report downloads as a PDF that matches what the screen shows. Divided because how charts are rendered is a decision of its own, which the export waits for.

### 2.b.b PDF export of tables and charts (ab-7m2x-b-b)
- **Why:** the export itself, for the PDF export of `ab-7m2x-b`.
- **References:** the specification's *Reports* section; the architecture document's *Rendering*; `ab-7m2x-b-a (decision)`: how charts are rendered.
- **Open decisions:** the page size and margins.
- **Spec:** [exploration](implementation-spec/ab-7m2x-b-b/ab-7m2x-b-b.explore.md)
```

An entry can have these fields, in this order. Leave out any field that has nothing to say.

- **Why:** the need the ticket meets and its intended outcome, in a sentence or two, including how a child serves its parent's goal. A parent's entry also says how its work is divided.
- **Needs:** work in another roadmap that this ticket waits for, by id, with `(decision)` where a decision is enough.
- **References:** links to the sections that define the behaviour or the design, and each decision of another ticket that this one relies on ([*Referring to another ticket's decision*](#referring-to-another-tickets-decision)). The ticket's own decisions are reached through **Spec:**.
- **Open decisions:** the name of each decision still needed, one line each. Their options and proposals belong in the exploration document.
- **Spec:** links to the ticket's documents in `docs/implementation-spec/<id>/`: its exploration document, added by `/explore` when it writes one, then its specs in order, added by `explore-to-spec`.
- **Blocked by:** a blocker that isn't a ticket, and what would resolve it.
- **Needed by:** work in another roadmap that waits for this ticket, by id.
- **Replaces:** the retired ids this ticket took over, through a split or a merge.

## Several roadmaps
A project can keep more than one roadmap, for example one for the whole project and one for a frontend that is worked on separately. They share one id namespace and these conventions.

- **Strict scopes.** Each roadmap states its scope at the top, and each ticket lives in exactly one roadmap.
- **Features that cross a boundary are split along it.** Each side keeps its own tickets. The waiting ticket says *Needs* with the other ticket's id, and the other ticket says *Needed by* with the waiting one's id. A decision belongs to one ticket; the other side links to it rather than restating it.
- **A ticket's documents stay with its roadmap,** in the `docs/implementation-spec/` folder of the project or package whose roadmap holds the ticket.
