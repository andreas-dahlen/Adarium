# Roadmaps

A roadmap is a project's index of the unfinished work it intends to implement: what work exists and why, how far each piece has come, the order it should happen in, and what depends on what. Someone can pick the next useful piece of work from it, or take one ticket and find where its context lives. It doesn't hold that context itself. The definitions the work rests on live in the authoritative documents, and a ticket that needs more handover than a few lines has an implementation spec ([implementation-specs.md](implementation-specs.md)). Completed tickets leave the roadmap: Git holds the history, and lasting outcomes live in the authoritative documents.

The `/explore` skill runs the interactive process that takes a ticket from an idea to Ready. This reference defines what that process produces and what every other change to a roadmap must respect.

## What a roadmap owns, and what it doesn't
A roadmap owns which work is planned, why each piece exists, its order, its status and its dependencies, the names of the decisions each ticket still needs, and the links to each ticket's spec.

It doesn't own behaviour, designs, decisions, findings or implementation context. They have homes of their own:

- **An agreed decision with lasting meaning** (behaviour, a contract, architecture) goes to the authoritative document that owns its subject, marked **Planned**, as soon as it is agreed. The ticket links to it.
- **Implementation context:** local decisions, the facts the work relies on, the changes to make, how to verify them. It goes to the ticket's spec.
- **Options and proposals under discussion** go to the spec, or stay in the conversation while the ticket has no spec. The ticket names the open decision, nothing more.

The one exception is a small component with no documentation of its own. Its few requirements can sit in the ticket until it is built. Then what still matters becomes that component's documentation, for example its doc comment.

## Tickets, parents and labels
- **A ticket** is one unit of work in the roadmap. **A feature** is a coherent outcome, such as "reports can be exported"; **its steps** are the smaller pieces of it that can be explored and implemented on their own. A feature with a single step is fine.
- **Implementation tickets and decision tickets.** Most tickets end in implemented code. A decision ticket ends in a decision recorded in an authoritative document; its title says so, starting with *Decide* or *Investigate*. It never becomes Ready (see [*Statuses*](#statuses)).
- **A parent** is a ticket that has been decomposed into children: a feature, or a step that turned out to be too broad (see [*Changing a roadmap*](#changing-a-roadmap)). It stays in the roadmap as a coordination entry: why the work exists and how it is divided. Each child has its own outcome, dependencies and, if it needs one, spec, and is understandable on its own: its entry says how it serves the parent's goal.
- **Labels** such as `2`, `2.b` and `2.b.a` organise the roadmap and show the hierarchy. A feature has one flat table, in which a parent's children follow its row. Labels may change whenever the roadmap is reorganised, so nothing outside the roadmap's own layout relies on them: references and dependencies use permanent ids.
- **Order** is the order of the sections and rows in the document: the recommended sequence of work. Generally the smaller, simpler change comes first, while dependencies are respected: a small prerequisite can come before larger work. Steps of different features can be interleaved. The order is deliberately flexible. Move a ticket when its decisions are premature or hard to settle, or when other work should come first.

## Permanent ids
An id is the ticket's identity, independent of its position, label and wording.

- **Every feature gets an id** when it is created, such as `ab-7m2x`.
- **A step gets a derived id** (`ab-7m2x-b`) when it is independently traceable: explored, depended on or referred to on its own. Small, tightly coupled steps share their feature's id, and a document's subheadings don't create ids.
- **Derived ids show lineage, nothing more.**
  - A derived id is its parent's id plus a letter: the next letter not yet used under that parent, anywhere in the project.
  - `ab-7m2x-c` descends from `ab-7m2x`, as one of its children or as a successor from a split. A child of a child derives from its own parent: `ab-7m2x-c-a`.
  - Its letter doesn't correspond to a label (`2.c`), a position in the roadmap, or the order in which children were added or splits happened.
- **An id is unique across the project.** One namespace covers all of the project's roadmaps, and any idea or decision that needs an id. No two of them share an id, and a retired id, derived ids included, is never given to other work.
- **An id is stable.** It doesn't change when the ticket is reordered, relabelled, reworded or moved to another roadmap, and it remains searchable after the work is done.
- **The id also names the ticket's documents.** A ticket's spec, or a parent's shared context, is `<id>.md` ([implementation-specs.md](implementation-specs.md)). No other identifier is introduced.
- **The format is the project's choice:** a prefix, stated once for the whole project ([*Permanent ids*](../SKILL.md#permanent-ids)), and a short unique code. A few random characters need no coordination between sessions; a number is easier to say but needs a counter. Before assigning any id, derived ones included, check that it is unused: search the project's files and its Git history, for example `git log --all -S'ab-7m2x-c'`.
- **No history index.** Git and the documents that record outcomes are where a finished ticket's id leads.

## Statuses
| Status | Meaning |
|---|---|
| **Not started** | No exploration has happened yet. |
| **Opened** | Exploration has started, and its state is recorded: decisions, a spec or a decomposition. It describes the work, not a session, so it stays Opened when a session ends. |
| **Blocked** | An unresolved dependency, or a named reason, prevents the ticket from moving to its next meaningful status: becoming Ready, or for a decision ticket, recording its decision. It can still be investigated and prepared. |
| **Ready** | Implementation-ready and agreed: every condition in [*When a ticket is Ready*](#when-a-ticket-is-ready) holds. |
| **Needs docs** | The outcome is settled, but the authoritative documents still need updating: an implementation ticket is implemented, or a decision ticket's decision is agreed but not yet recorded. |

How a ticket moves:

| Transition | When |
|---|---|
| Not started → Opened | Exploration starts and records something |
| Opened → Ready | Every condition in [*When a ticket is Ready*](#when-a-ticket-is-ready) holds |
| Not started, Opened or Ready → Blocked | The ticket has an unresolved dependency or a named blocker, including one that appears after it became Ready |
| Blocked → Opened or Not started | The last blocker is resolved: Opened if the ticket has recorded state, otherwise Not started. A ticket that was Ready, or whose handover was agreed while it was Blocked, returns to Opened, and the conditions in [*When a ticket is Ready*](#when-a-ticket-is-ready) are checked again against its starting point as it is now, because the prerequisite may have changed it |
| Ready → Opened | Implementation shows that the direction is wrong or out of date |
| Ready → Needs docs | The implementation is complete. Its dependants' dependencies on it are resolved (see [*Dependencies*](#dependencies)) |
| Opened → Needs docs | A decision ticket's decision is agreed, and recording it is left for later |
| Needs docs → removed | The documents are current: the ticket is completed ([*Completing a ticket*](#completing-a-ticket)) |

Rules:

- **One status at a time.** Blocked takes precedence while it lasts: a Blocked ticket stays Blocked when exploration records more state. It can still be investigated and prepared, its spec written in full and its handover agreed; it just can't move to its next status until it is unblocked.
- **A blocker always has a reason.** Either a dependency in the table or under *Needs*, or a **Blocked by** line in the entry for a reason that isn't another ticket.
- **Ready is approval to implement, not an instruction to start.** The user decides when the work is implemented: in the current context, or later in a fresh one.
- **Needs docs is the normal step after implementation.** The documentation is part of the work: the ticket stays until it is done. A decision ticket is usually recorded in the same session as it is decided, so it reaches Needs docs only when the recording is left unfinished.
- **A decision ticket never becomes Ready.** Its outcome is the decision, recorded as **Planned** in its authoritative document; then it is completed. While it is Blocked, its decision can be prepared and even agreed, but the agreed answer waits in the ticket's own document ([implementation-specs.md](implementation-specs.md)) until it is unblocked, and is then checked again before it is recorded.
- **A parent's status follows its children.** Its row shows Opened while any child hasn't reached Needs docs, and Needs docs once every child has. It stays until every child has left the roadmap and the broader work is documented. A feature that is a section heading shows no status of its own, but follows the same rule wherever its status matters, for example as a dependency.
- **No Done status.** A ticket that is done leaves the roadmap.
- **One place for each status.** A ticket's status and its *Depends on* are written only in its feature's table, so they can't drift apart. *Needs*, which names work in another roadmap, is written in the ticket's entry.

## When a ticket is Ready
An implementation ticket becomes Ready only when all of these hold:

1. **The user agrees** that the direction is right and that the work is sufficiently understood.
2. **Claude agrees** that the investigation, the decisions and the implementation direction are complete enough. Claude says so plainly, or says what is missing.
3. **A fresh context could implement it.** A context with no knowledge of the exploration could read the ticket, its spec if it has one, the authoritative documents they link and the relevant code, then implement and verify the outcome without asking what was meant, guessing what was intended, or making a decision that is the user's. It doesn't need every technical choice made for it: choices within the boundaries the handover sets are the implementation's, and facts it can readily find in the code needn't be written down. Without a spec, this means the ticket and the documents carry the whole direction, which is usually true only of a small change with a single owner.
4. **No intent is left open.** No open decision still affects the intended behaviour, the scope, a contract or significant architecture, such as which component owns what, or a new dependency. Each such decision with lasting meaning, and each contract change the work makes, is recorded in its authoritative document as **Planned**. Implementation-local choices may be left to the implementation, within the boundaries the spec sets: its scope, constraints, changes and what must stay unchanged.
5. **Nothing blocks it:** every dependency is resolved, and no named blocker remains.

Agreement between the user and Claude isn't enough if the handover is incomplete. `/explore` checks the third condition by a simulation, which narrows the gaps but can't prove there are none: whoever explored the work isn't a fresh context.

## Dependencies
A dependency names the prerequisite ticket by its id, under *Depends on* in the same roadmap or *Needs* in another (see [*Several roadmaps*](#several-roadmaps)). There are two kinds:

- **An implementation dependency** is the default: the dependant needs the prerequisite's work to exist. It is resolved when the prerequisite reaches Needs docs, because its implementation is complete; the remaining documentation doesn't block the dependant.
- **A decision dependency** is written with a marker, `ab-7m2x-a (decision)`: the dependant needs only a decision, not its implementation. It is resolved when the decision is recorded as **Planned** in its authoritative document. A decision that is agreed but not yet recorded doesn't resolve it, because a fresh context can't see it.

Rules:

- **A dependency on a decision ticket is always a decision dependency,** and carries the marker. Without it, the default rule would resolve it at Needs docs, which for a decision ticket means "decided but not yet recorded".
- **A dependency on a parent** is resolved when the parent reaches Needs docs: every one of its children is implemented.
- **A resolved dependency is removed** from *Depends on* or *Needs*, and the dependant's status is re-evaluated. So *Depends on* only ever lists what is still unresolved, and it never names a ticket that has left the roadmap.
- **A blocker that isn't a ticket,** such as an external release, is written as **Blocked by** in the entry, with what would resolve it.
- **Use ids, never labels,** in *Depends on*, *Needs*, *Needed by*, Planned notes and other documents. A link to a ticket's heading is optional; its anchor follows the heading text, so check it whenever the label or title changes.

## The format
The top of the roadmap states the project's id prefix, or links to where it is stated. Each feature section has:

- a heading with its label, title and id;
- a short paragraph on the outcome and why it matters, with a link to its shared context if it has one;
- one flat table of its steps, children following their parent;
- a short entry for each ticket in the table.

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
- **Spec:** [implementation-specs/ab-7m2x-b.md](implementation-specs/ab-7m2x-b.md), the context its children share.

### 2.b.b PDF export of tables and charts (ab-7m2x-b-b)
- **Why:** the export itself, for the PDF export of `ab-7m2x-b`.
- **References:** the specification's *Reports* section; the architecture document's *Rendering*.
- **Open decisions:** the page size and margins.
- **Spec:** [implementation-specs/ab-7m2x-b-b.md](implementation-specs/ab-7m2x-b-b.md)
```

An entry can have, in this order:

- **Why:** the need the ticket meets and its intended outcome, in a sentence or two, including how a child serves its parent's goal. A parent's entry also says how its work is divided.
- **Needs:** work in another roadmap that this ticket waits for, by id, with `(decision)` where a decision is enough.
- **References:** links to the sections that define the behaviour, the design or the decisions.
- **Open decisions:** the names of the decisions still needed, one line each. Their options and proposals belong in the spec, not here.
- **Spec:** the link to the ticket's spec, or to a parent's shared context.
- **Blocked by:** a blocker that isn't a ticket, and what would resolve it.
- **Needed by:** work in another roadmap that waits for this ticket, by id.
- **Replaces:** the retired ids this ticket took over, through a split or a merge.

Leave out any field that has nothing to say.

## Working through a ticket
An implementation ticket:

1. Take the ticket you were given, or the first ticket in order that is Not started or Opened.
2. Explore it, usually with `/explore`: investigate, settle its decisions with the user, record each lasting decision as **Planned** as soon as it is agreed, decompose it if it is too broad, and write its spec when it needs one. It is Opened.
3. It becomes Ready when every condition in [*When a ticket is Ready*](#when-a-ticket-is-ready) holds.
4. It is implemented when the user chooses, from its handover. If the implementation shows that the direction is wrong, it returns to Opened.
5. Once implemented, it is in Needs docs until it is completed ([*Completing a ticket*](#completing-a-ticket)).

A decision ticket is explored in the same way. Its decision is recorded as **Planned** in the authoritative document that owns the subject, which resolves its dependants' decision dependencies, and then it is completed.

## Completing a ticket
Completing a ticket means *considering* whether the documentation should change. It doesn't require documenting every implementation (see [*What deserves documenting*](../SKILL.md#what-deserves-documenting)). While the ticket is in Needs docs:

1. **Consider the outcome.** Does it leave lasting knowledge someone maintaining or extending the project needs: behaviour, a contract, a decision and its reasons, a constraint?
2. **If it does, make the documents current.** Its **Planned** notes become current text, and whatever the implementation changed or discovered is recorded in the authoritative document that owns the subject, preferring an existing one. Where it helps, write the ticket's id visibly beside the outcome, so a search for the id leads there.
3. **Update references.** Point the references that still matter at the documented outcome. Remove the ones that only tracked progress, such as a link from a Planned note or a *Needs* in another roadmap.
4. **Remove the ticket** from the roadmap.
5. **Deal with its documents.** Its spec is deleted, unless its parent's broader work still needs it: then it stays, marked as completed ([*Lifecycle*](implementation-specs.md#lifecycle)).
6. **Check the dependants.** Any dependency on it that is still listed is removed, and each dependant's status is re-evaluated.
7. **Check the parent.** When every child of a parent has reached Needs docs, the parent is in Needs docs: its broader outcome is documented. The parent is removed only once every child has left the roadmap, children still in Needs docs included, and the broader outcome is documented. Its shared context and every document still kept under its ids go with it. A feature goes with its last ticket.

A decision ticket is completed once its decision is recorded: steps 3 to 6 apply. Findings that its siblings still need move to the parent's shared context before its document goes.

If nothing deserves documenting, remove the ticket and clean up its references. Don't invent a documentation entry to justify the removal. The id stays searchable in Git.

## Changing a roadmap
- **Add** a ticket with a new id, place it where it belongs in the order, and give it a status, its dependencies and its references. Check first that no other roadmap already tracks the work, and that no idea describes it (if one does, the idea is removed).
- **Decompose** a ticket that is too broad for one unit of work. It stays, as the parent of its children:
  - **Each child gets a derived id,** using the next unused letters under the parent's id, and a label that extends the parent's (`2.b.a`, `2.b.b`). The children's rows follow the parent's row in the table.
  - **Each child gets its own Why, dependencies and references.** The parent's dependencies move to the children that have them, and every reference to the parent that concerns one child is pointed at that child.
  - **The parent's entry becomes a coordination entry:** why the work exists and how it is divided.
  - **Its spec, if it has one, becomes the shared context,** keeping only what several children need; the rest moves to the children's specs ([implementation-specs.md](implementation-specs.md)).
- **Split** a ticket by retiring its id, when nothing would be left to coordinate: its successors don't share a goal worth a parent, or they belong to different features.
  - **Use the next unused letters** under the retired id. Ids already taken under it, by its children or by earlier successors, are skipped. If `ab-7m2x` already has children `ab-7m2x-a` and `ab-7m2x-b`, splitting it gives `ab-7m2x-c` and `ab-7m2x-d`.
  - **Existing children** keep their ids and move to the successor they belong to.
  - **Record the split.** Each successor lists the retired id under *Replaces*, so which ids were retired and which replace them stays clear.
  - **Update the rest.** Move each dependency on the retired id to the successor that has it, update every reference to it, and rename or divide its spec under the successors' ids.
- **Merge** tickets by keeping the id that best represents the merged scope. The absorbed id is retired: the survivor lists it under *Replaces*, and dependencies, references and the absorbed spec's content move to the survivor.
- **Reorder** by moving sections or rows. Labels may be renumbered to match; ids never change.
- **Update** a ticket when a decision is made. Record the decision in its home, as **Planned** if it has lasting meaning, leave a link in the ticket or its spec, and recheck the status of this ticket and of the tickets that depend on it.
- **Move** a ticket to another roadmap with its id unchanged, and its documents to that roadmap's `docs/implementation-specs/`. Update the references that named its old place; leave no pointer behind.
- **Drop** a ticket only by agreement. If it is still a possibility, move it to the ideas document. If the work is still needed in another form, create a replacement ticket. If it is no longer needed, remove the dependencies on it, delete its documents, and record the reasoning where it is useful.
- **Complete** a ticket as described in [*Completing a ticket*](#completing-a-ticket).
- **Keep no history.** No completed tickets, completion pointers or change log: Git holds the history, and the roadmap describes the plan as it is now.

Whenever a ticket is completed, decomposed, split, merged, moved or dropped, search for its id and its derived ids, and update the references as [*Keep it true*](../SKILL.md#keep-it-true) describes.

## Several roadmaps
A project can keep more than one roadmap, for example one for the whole project and one for a frontend that is worked on separately. They share one id namespace and these conventions.

- **Strict scopes.** Each roadmap states its scope at the top, and each ticket lives in exactly one roadmap.
- **Features that cross a boundary are split along it.** Each side keeps its own tickets. The waiting ticket says *Needs* with the other ticket's id, and the other ticket says *Needed by* with the id of the waiting one. A decision belongs to one ticket; the other side links to it rather than restating it.
- **Specs stay with their roadmap.** A ticket's documents are in the `docs/implementation-specs/` folder of the project or package whose roadmap holds it.

## Roadmaps written before these conventions
*Transitional: remove this section once every roadmap has been migrated.*

These conventions replaced an earlier status model, in which **Ready** meant "ready to investigate and plan", not ready to implement, and **Needs decisions** was a status. A roadmap that still describes the earlier model at its top keeps it until a coordinated migration switches its status values, its tickets and its conventions together. Exploring one of its tickets never migrates anything early.

- **Its statuses keep their own meanings, and their values don't change.** Its Ready tickets are not implementation-ready, and nothing in it has been approved for implementation by its status. Exploration doesn't set, translate or update any status value in it, and doesn't ask the user how to represent one.
- **Its tickets and working documents stay as they are.** Their fields aren't converted to the format described here, and content isn't moved out of a ticket or a working document. A ticket's existing proposals, and a working document's section about it, are linked from its spec and reused, never copied or moved.
- **Starting.** The ticket is explored as usual. A spec, when it needs one, is created in `docs/implementation-specs/` and linked from the ticket's entry with a **Spec:** line. That line is the only addition to the entry before readiness.
- **Resuming.** A ticket in this roadmap is resumed from its spec and its **Planned** notes, whatever its status says.
- **Reaching readiness.** When a ticket meets every condition in [*When a ticket is Ready*](#when-a-ticket-is-ready), its status stays as it is, and `implementation-ready, agreed` is added beside its **Spec:** line, or to its entry if it has no spec. The migration turns that marker into Ready. A ticket that is blocked by the new rules gets no marker until it is unblocked and checked again.
- **Decomposing.** New tickets would need status values this roadmap can't give consistently. An agreed division is recorded in the ticket's spec, and adding the children to the roadmap is left to the migration.
- **Recording decisions** as **Planned** when they are agreed, and the `(decision)` marker on a new dependency, work as described here. A ticket is completed by removing it as [*Completing a ticket*](#completing-a-ticket) describes; the Needs docs status itself isn't written.
