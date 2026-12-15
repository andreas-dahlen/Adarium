# Roadmaps

A roadmap lets someone pick the next useful piece of work, or take one ticket on its own, and find enough context to investigate it and write a plan. It holds only unfinished work the project intends to implement, and describes the plan as it stands today. It is not a record of what was done: completed tickets leave it, Git holds the history of the implementation, and lasting outcomes live in the authoritative documents.

## What a roadmap owns, and what it doesn't
A roadmap owns which work is planned, the order it should happen in, how ready each piece is, and what depends on what.

It doesn't own behaviour, designs, decisions or findings. They have homes of their own: the authoritative documents, or a working document while a design is still under discussion. A ticket links to them, with a sentence of summary where the reader needs it. When work needs a design that has no home yet, the design goes into the document that will own it, as a **Planned** note or a working document, and the ticket links there.

The one exception is a small component with no documentation of its own. Its few requirements can sit in the ticket until it is built. Then what still matters becomes that component's documentation, for example its doc comment.

## Features, steps and labels
- **A feature** is one coherent outcome, such as "reports can be exported". **Its steps** are the smaller pieces of it that can be discussed and implemented on their own. A feature with a single step is fine. A **ticket** is a feature or a step.
- **Labels** such as `2` and `2.b` organise the roadmap and show the hierarchy. They may change whenever the roadmap is reorganised, so nothing outside the roadmap's own layout relies on them: references and dependencies use permanent ids.
- **Order** is the order of the sections and rows in the document: the recommended sequence of work. Generally the smaller, simpler change comes first, while dependencies are respected: a small prerequisite can come before larger work. Steps of different features can be interleaved. The order is deliberately flexible. Move a ticket when its decisions are premature or hard to settle, or when other work should come first.

## Permanent ids
An id is the ticket's identity, independent of its position, label and wording.

- **Every feature gets an id** when it is created, such as `ab-7m2x`.
- **A step gets a derived id** (`ab-7m2x-b`) when it is independently traceable: planned, depended on or referred to on its own. Small, tightly coupled steps share their feature's id, and a document's subheadings don't create ids.
- **Derived ids show lineage, nothing more.**
  - A derived id is its parent's id plus a letter: the next letter not yet used under that parent, anywhere in the project.
  - `ab-7m2x-c` descends from `ab-7m2x`, as one of its steps or as a successor from a split.
  - Its letter doesn't correspond to a label (`2.c`), a position in the roadmap, or the order in which steps were added or splits happened.
- **An id is unique across the project.** One namespace covers all of the project's roadmaps, and any idea or decision that needs an id. No two of them share an id, and a retired id, derived ids included, is never given to other work.
- **An id is stable.** It doesn't change when the ticket is reordered, relabelled, reworded or moved to another roadmap, and it remains searchable after the work is done.
- **The format is the project's choice:** a prefix, stated once for the whole project ([*Permanent ids*](../SKILL.md#permanent-ids)), and a short unique code. A few random characters need no coordination between sessions; a number is easier to say but needs a counter. Before assigning any id, derived ones included, check that it is unused: search the project's files and its Git history, for example `git log --all -S'ab-7m2x-c'`.
- **No history index.** Git and the documents that record outcomes are where a finished ticket's id leads.

## Statuses
| Status | Meaning |
|---|---|
| **Ready** | Enough information exists to begin a meaningful investigation or discussion and produce a concrete proposal: an implementation plan or, for a ticket whose purpose is a decision, a decision proposal. Open questions that the ticket's own planning can propose answers to don't stop it being Ready. |
| **Needs decisions** | Missing information, or an unresolved prerequisite decision, prevents that. The ticket says what is missing. |
| **Blocked** | Something genuinely prevents progress: an external dependency, or a prerequisite that has to exist before anything useful can be done. The ticket names it. |

Rules:

- **No Done status.** A ticket that is done leaves the roadmap (see [*Completing a ticket*](#completing-a-ticket)).
- **Dependencies don't set a status on their own.** A dependency on another ticket is written under *Depends on*, or under *Needs* when that ticket is in another roadmap. It changes the status only when it really stops the work: an unresolved prerequisite decision makes the ticket Needs decisions, and a prerequisite that has to exist first makes it Blocked.
- **A feature's status** is the status of its first remaining step, in order.
- **Ready is never permission to implement.** Planning a decision isn't approving it, and a Ready ticket is investigated and planned, then implemented only once the plan is approved.
- **One place for each status.** A step's status and its *Depends on* are written only in its feature's table, so they can't drift apart. *Needs*, which names work in another roadmap, is written in the step's entry.

## The format
The top of the roadmap states the project's id prefix, or links to where it is stated. Each feature section has:

- a heading with its label, title and id;
- a short paragraph on the outcome and why it matters;
- a table of its steps;
- a short entry for each step.

```markdown
## 2. Export reports (ab-7m2x)

Users can export a report as CSV or PDF, so they can share results outside the app.

| Label | Step | Id | Status | Depends on |
|---|---|---|---|---|
| 2.a | CSV export | ab-7m2x-a | Ready | none |
| 2.b | PDF export | ab-7m2x-b | Needs decisions | ab-7m2x-a, ab-4q9d |

### 2.b PDF export (ab-7m2x-b)
- **Outcome:** a report downloads as a PDF that matches what the screen shows.
- **References:** the specification's *Reports* section; the architecture document's *Rendering*.
- **Open decisions:** which PDF library; whether charts are rendered as images.
```

A step entry can have, in this order:

- **Outcome:** the purpose and the desired result.
- **Needs:** work in another roadmap that this ticket waits for, by id (see [*Several roadmaps*](#several-roadmaps)).
- **References:** links to the sections that define the behaviour, the design or the decisions.
- **Open decisions** or **To investigate:** what its planning has to settle or find out.
- **Needed by:** work in another roadmap that waits for this ticket, by id.
- **Replaces:** the retired ids this ticket took over, through a split or a merge.

Leave out any field that has nothing to say.

## Working through a ticket
1. Take the ticket you were given, or the first Ready one in order.
2. Read its references and investigate the code.
3. Write a plan, or a decision proposal, for review. Don't implement.
4. Once the plan is approved, implement it, and complete the ticket in the same piece of work.

## Completing a ticket
Completing a ticket means *considering* whether the documentation should change. It doesn't require documenting every implementation (see [*What deserves documenting*](../SKILL.md#what-deserves-documenting)). In the same piece of work as the implementation:

1. **Consider the outcome.** Does it leave lasting knowledge someone maintaining or extending the project needs: behaviour, a contract, a decision and its reasons, a constraint?
2. **If it does, record it** in the authoritative document that owns the subject, preferring an existing one. Its **Planned** notes become current text. Where it helps, write the ticket's id visibly beside the outcome, so a search for the id leads there.
3. **Update references.** Point the references that still matter at the documented outcome. Remove the ones that only tracked progress, such as a link from a Planned note or a *Needs* in another roadmap.
4. **Remove the ticket** from the roadmap, and its feature with its last step.
5. **Update the dependants.** Remove its id from every *Depends on*, in every roadmap, and re-evaluate the status of each ticket that depended on it.

If nothing deserves documenting, remove the ticket and clean up its references. Don't invent a documentation entry to justify the removal. The id stays searchable in Git and in any plan that named it.

## Changing a roadmap
- **Add** a ticket with a new id, place it where it belongs in the order, and give it a status, its dependencies and its references. Check first that no other roadmap already tracks the work, and that no idea describes it (if one does, the idea is removed).
- **Split** a ticket by retiring its id and giving each successor a derived id:
  - **Use the next unused letters** under the retired id. Ids already taken under it, by its steps or by earlier successors, are skipped. If `ab-7m2x` already has steps `ab-7m2x-a` and `ab-7m2x-b`, splitting it gives `ab-7m2x-c` and `ab-7m2x-d`.
  - **A successor split again** derives from its own id in the same way: `ab-7m2x-c-a`, `ab-7m2x-c-b`.
  - **Existing steps** keep their ids and move to the successor they belong to.
  - **Record the split.** Each successor lists the retired id under *Replaces*, so which ids were retired and which replace them stays clear.
  - **Update the rest.** Move each dependency on the retired id to the successor that has it, and update every reference to it.
- **Merge** tickets by keeping the id that best represents the merged scope. The absorbed id is retired: the survivor lists it under *Replaces*, and dependencies and references to it move to the survivor.
- **Reorder** by moving sections or rows. Labels may be renumbered to match; ids never change.
- **Update** a ticket when a decision is made. Record the decision in its home, leave a link in the ticket, and recheck the status of this ticket and of the tickets that depend on it.
- **Move** a ticket to another roadmap with its id unchanged. Update the references that named its old place; leave no pointer behind.
- **Drop** a ticket only by agreement. If it is still a possibility, move it to the ideas document. If the work is still needed in another form, create a replacement ticket. If it is no longer needed, remove the dependencies on it, and record the reasoning where it is useful.
- **Complete** a ticket as described in [*Completing a ticket*](#completing-a-ticket).
- **Keep no history.** No completed tickets, completion pointers or change log: Git holds the history, and the roadmap describes the plan as it is now.

## References and dependencies
- **Use ids.** *Depends on*, *Needs*, *Needed by*, Planned notes and other documents refer to a ticket by its id, not its label. A link to a ticket's heading is optional. Its anchor follows the heading text, so check it whenever the label or title changes.
- **Follow every change.** Whenever a ticket is completed, split, merged, moved or dropped, search for its id and its derived ids, and update the references as [*Keep it true*](../SKILL.md#keep-it-true) describes.
- **Never leave a dangling dependency.** A *Depends on* or *Needs* names only tickets still in a roadmap.

## Several roadmaps
A project can keep more than one roadmap, for example one for the whole project and one for a frontend that is worked on separately. They share one id namespace and these conventions.

- **Strict scopes.** Each roadmap states its scope at the top, and each ticket lives in exactly one roadmap.
- **Features that cross a boundary are split along it.** Each side keeps its own tickets. The waiting ticket says *Needs* with the other ticket's id, and the other ticket says *Needed by* with the id of the waiting one. A decision belongs to one ticket; the other side links to it rather than restating it.
- **No exceptions for older formats.** A roadmap written before these conventions is migrated to them.
