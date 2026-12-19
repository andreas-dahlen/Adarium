# Changing a roadmap

The procedures `/explore` follows when it records decisions and changes a roadmap: starting a roadmap, recording an exploration as it goes, reopening a decision, adding, decomposing, splitting, merging, reordering, updating, moving and deleting tickets, transferring decisions between tickets, and what is left to do once a ticket is implemented. Each change to the roadmap is made only once the user has agreed to it, and a ticket is deleted only when the user explicitly asks.

What a roadmap, its tickets, statuses and dependencies mean, and how a ticket entry is written, is in [`.claude/docs/roadmaps.md`](../../../docs/roadmaps.md). How a decision is written, and what its states mean, is in [`.claude/docs/exploration-documents.md`](../../../docs/exploration-documents.md#decisions). Every procedure here leaves the documents consistent with both. Exceptions stated in the project's `CLAUDE.md` replace what these procedures say.

## Starting a roadmap
A project has a roadmap only because the user decided it should. Once they have:

1. **Agree its scope and its id prefix** ([*Permanent ids*](../../../docs/roadmaps.md#permanent-ids)).
2. **Create `docs/roadmap.md`** in the project, in [the documented format](../../../docs/roadmaps.md#the-format). Its name and place are fixed ([*When a project uses this workflow*](../../../docs/roadmaps.md#when-a-project-uses-this-workflow)).
3. **Add it to the documentation map** if the project has a `CLAUDE.md`. If it has none, don't create one for this.
4. **Add the agreed tickets,** with their normal initial status. When a working document already holds decisions for a ticket, move them to its exploration document; the ticket is then Opened. The working document goes once nothing in it is needed, and the user agrees.

## Recording an exploration as it goes
Each decision is recorded as soon as it's agreed, and before the next is taken, so that an interrupted session loses only what wasn't agreed yet. This holds for every ticket, Blocked ones included: the status withholds a Blocked ticket's decisions from other tickets, so nothing else has to.

**When a decision is agreed:**

1. **Write it in the ticket's exploration document,** `docs/implementation-spec/<id>/<id>.explore.md`, under its own heading, marked **Agreed**, with its reason. If the document doesn't exist yet, create it with its opening lines, marked **Not agreed yet**, and link it from the entry under **Spec:**.
2. **Update the ticket's entry.** The decision leaves *Open decisions*. Set the ticket to Opened, unless it's Blocked.
3. **Check the tickets that refer to this one.** Search for its id with `(decision)`.
   - Where a reference was waiting for this question, link it to the heading.
   - Where the decision is new and matters to a ticket that doesn't name it, propose adding it. Never add it without the user's agreement.
   - Where a reference names no decision at all, settle with the user which ones it needs, as soon as that can be told. Until then its dependency stays.
   - Where a dependant now has every decision it relies on named and available, remove the dependency and re-evaluate its status. The references stay.

**When the exploration pauses before its outcome is agreed,** add what a fresh session needs to resume: the facts with how each is known, the **Proposed** and **Open** decisions with their options and recommendations, and any proposed roadmap change the user hasn't agreed to yet, in the sections [`exploration-documents.md`](../../../docs/exploration-documents.md#its-sections) describes. The entry names the open decisions. Write the current state, not the discussion.

**An idea with no ticket** has no exploration document for its decisions. Ask the user whether it becomes a ticket now. If it doesn't yet, or the project has no roadmap, keep the decisions in a working document for the exploration, each with its state.

## Reopening a decision
1. **Before discussing a new answer,** mark the decision **Open**, and say in its text what had been agreed and why it's reopened. If the document was approved, put **Not agreed yet** back at its top. If the ticket was Ready, or is a decision ticket in Needs docs, return it to Opened.
2. **Withdraw it from the tickets that rely on it,** as [*When a decision stops being available*](#when-a-decision-stops-being-available) describes.
3. **Leave the other decisions alone.** They stay **Agreed**, and the tickets that rely on them aren't affected.

When the user agrees a new answer in one step, for example while resolving a returned item, write it directly: the decision was never left without an answer. Then check whether the tickets that rely on it still hold with the new answer.

## When a decision stops being available
This happens when a decision is reopened, or when the ticket that holds it becomes Blocked. Search for the ticket's id with `(decision)`, in every roadmap of the project and in `docs/implementation-spec/`. The tickets affected are those that name the reopened decision or, when the ticket became Blocked, any of its decisions.

- **Not implemented yet:** restore the dependency, as `<id> (decision)`, and set the ticket to Blocked. Its own decisions are then withheld too, so do the same for the tickets that rely on those.
- **Implemented already:** tell the user. A changed answer may need a new ticket.

## Unblocking a ticket
When the last blocker is resolved, check the ticket's agreed decisions against what resolved it. Reopen any that no longer holds. Change the status last, because that is what lets other tickets rely on the decisions. Then check the tickets that refer to it, as when a decision is agreed.

## Changing a roadmap
- **Add** a ticket with a new id. Place it where it belongs in the order, and give it its dependencies, its references and its initial status, normally Not started ([*Statuses*](../../../docs/roadmaps.md#statuses)). Check first that no other roadmap already tracks the work, and that no idea describes it. If one does, the idea is removed.
- **Add a dependency** on another ticket's decision by naming the decision in the dependant's references ([*Referring to another ticket's decision*](../../../docs/roadmaps.md#referring-to-another-tickets-decision)). Check that the two tickets won't end up waiting for each other: a Blocked ticket gives no decisions, so one that waits for the other's work can't also be the source of its decision. If they would, propose moving the decision to a decision ticket of its own.
- **Decompose** a ticket that is too broad for one unit of work. It stays, as the parent of its children:
  - **Each child gets a derived id,** using the next unused letters under the parent's id, and a label that extends the parent's (`2.b.a`, `2.b.b`). The children's rows follow the parent's row in the table.
  - **Each child gets its own Why, dependencies and references.** The parent's dependencies move to the children that have them, and every reference to the parent that concerns one child is pointed at that child.
  - **The parent's entry becomes a coordination entry:** why the work exists and how it is divided.
  - **Its decisions are divided.** Each moves to the child it concerns, as [*Transferring a decision*](#transferring-a-decision) describes. What several children share stays in the parent's exploration document ([*A parent's exploration document*](../../../docs/exploration-documents.md#a-parents-exploration-document)). If nothing is shared, that document goes; if that would empty the parent's folder, the [rule for deleting a folder](../../../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder) applies. Specs already written move to the child they belong to, and are checked again there.
- **Split** a ticket by retiring its id, when nothing would be left to coordinate: its successors don't share a goal worth a parent, or they belong to different features. Never split a ticket in Needs docs or Done. If it has a folder, check first that the folder has no uncommitted changes ([the rule](../../../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder)).
  - **Use the next unused letters** under the retired id. Ids already taken under it, by its children or by earlier successors, are skipped. If `ab-7m2x` already has children `ab-7m2x-a` and `ab-7m2x-b`, splitting it gives `ab-7m2x-c` and `ab-7m2x-d`.
  - **Existing children** keep their ids and move to the successor they belong to.
  - **Record the split.** Each successor lists the retired id under *Replaces*, so it stays clear which ids were retired and which replace them.
  - **Update the rest.** Move each dependency on the retired id to the successor that has it, transfer its decisions, update every reference to it, and rename or divide its other documents under the successors' ids.
- **Merge** tickets by keeping the id that best represents the merged scope. The absorbed id is retired: the survivor lists it under *Replaces*. Never merge a ticket in Needs docs or Done. If the absorbed ticket has a folder, check first that the folder has no uncommitted changes ([the rule](../../../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder)). The absorbed ticket's decisions are transferred, and its dependencies, references and the rest of its documents' content move to the survivor.
- **Reorder** by moving sections or rows. Labels may be renumbered to match; ids never change.
- **Move** a ticket to another roadmap with its id unchanged, and its folder of documents to that roadmap's `docs/implementation-spec/`. Update the references that named its old place, and leave no pointer behind.
- **Delete** a ticket only as the [roadmaps rule](../../../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder) allows. In this order:
  - Check its status, that the user has explicitly asked for this ticket to be deleted, and that its folder, if it has one, has no uncommitted changes. If any check fails, change nothing and say which.
  - Transfer any of its decisions that another ticket still needs. Then remove the dependencies on it, and record the reasoning where it is useful.
  - If it is still a possibility, move it to the ideas document. If the work is still needed in another form, create a replacement ticket.
  - Check that no unfinished ticket still relies on anything that exists only in its folder. Then delete its row, its entry and its folder.
- **Move a decision ticket to Needs docs** once everything it decided is built, which is when every ticket its document names as a builder has reached Needs docs or Done, or left the roadmap. When nothing in it needs building, move it as soon as its document is approved.
- **Move a parent to Needs docs** once every child has reached Needs docs or Done, or left the roadmap.

Whenever a ticket is decomposed, split, merged, moved or deleted, search for its id and its derived ids, and update the references as `write-doc` describes ([*Keeping references current*](../../write-doc/SKILL.md#keeping-references-current)).

## Transferring a decision
A decision moves when its ticket is decomposed, split, merged or deleted, when a Blocked ticket withholds it from a ticket that needs it, and when its ticket is completed before the decision is built. Propose the new owner, and move it once the user agrees:

| Who still needs the decision | New owner |
|---|---|
| One ticket, which builds it | That ticket |
| Several, and one of them builds it | The builder, unless it is Blocked. Then a decision ticket, because a Blocked owner would withhold it from the others |
| Several, and each builds part of it | Their parent's exploration document if they share a parent, otherwise a decision ticket |
| No ticket builds it yet | A new ticket. If the project no longer commits to it, the ideas document |

Work in this order, so that an interruption leaves a decision written twice rather than lost:

1. **Write it to the new owner's exploration document,** under the same heading and with the same state, with its reason, the facts and constraints it rests on, and the rejected options that still matter. Create the document if the ticket has none. A decision ticket added for the transfer is Opened, and the user's agreement to the transfer approves its document. If part of the decision is built, move only the rest, and link to where the built part is documented.
2. **Point every dependant at the new owner:** references, dependencies, and links in specs and exploration documents. Re-evaluate the status of each ticket whose dependencies change.
3. **Remove it from the old document.** Skip this when the old folder is about to be deleted with its ticket: the edit would itself leave the folder with uncommitted changes, and it couldn't be deleted.

A transfer changes where a decision lives, not what it says. So an **Agreed** decision stays **Agreed**, an approved document stays approved, and a Ready ticket stays Ready. If the substance has to change, reopen the decision instead.

For example, `ab-7m2x-a` (CSV export) is built and documented. Its exploration document also records *Column order*, agreed for every export format, and the PDF and spreadsheet exports, both unfinished, rely on it. The part that concerns CSV is in the specification now. Each of the two builds the rest for its own format, and both are children of `ab-7m2x`, so the unbuilt part moves to that parent's exploration document, and their references become `ab-7m2x (decision)`.

## After a ticket is implemented
`write-doc` completes a ticket in Needs docs: it documents the outcome, deletes the ticket's folder and marks the ticket Done ([*Completing a ticket*](../../../docs/roadmaps.md#completing-a-ticket)). What is left for `/explore` doesn't wait for that, and can be done for several tickets in one go:

1. **Resolve the dependencies on it,** under *Depends on* and, in other roadmaps, *Needs*, and re-evaluate each dependant's status.
2. **If its folder still exists,** look for decisions in it that aren't built, and for tickets that still rely on them: its specs' *On completion* sections name the ones the ticket doesn't build. Transfer the ones that are still needed. Where a reference names no decision, settle with the user which ones it needs. A transfer changes the folder, so tell the user that it has to be committed before `write-doc` can delete it.
3. **Check its parent, and the decision tickets whose decisions it built.** Each may now be due to move to Needs docs.
