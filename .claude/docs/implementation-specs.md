# Implementation specs

*Shared convention. Moved here from the rule `roadmaps-and-specs.md` and the `write-doc` skill; awaiting verification ([migration notes](README.md#migration)).*

A ticket's implementation specs, `<id>.spec-a.md`, `<id>.spec-b.md` and so on, say how its agreed outcome is built. `explore-to-spec` writes them from the approved [exploration document](exploration-documents.md), and the implementer works from them. The folder and its file names are described in [`roadmaps.md`, *A ticket's documents*](roadmaps.md#a-tickets-documents).

## What a spec is
Each spec is the handover for one part of the ticket's work, and once the ticket is Ready, the approved implementation plan for it. It holds what an AI without prior conversation context needs to implement and verify its part that the exploration document, the authoritative documents and the code don't already give it. It describes what to build. It isn't a transcript, an archive of the alternatives considered, or a second home for anything the exploration document, the authoritative documents or the roadmap own.

- **When they exist.** A roadmap entry needs no spec. `explore-to-spec` creates them as part of its workflow, so every implementation ticket has at least one by the time it is Ready, however small. A decision ticket has none, because other tickets build what it decides.
- **How many.** Usually no more than four. A ticket that needs substantially more suggests that its scope should be split into more tickets, which is decided in `/explore`.
- **Order.** Their letters give the order in which they're implemented. The letters are local to the folder and aren't ids.
- **Size.** Roughly 2 to 5 KB is typical. A spec that grows clusters of decisions that don't depend on each other, or parts that could be verified on their own, suggests it should be divided into more specs.
- **No status.** The roadmap holds the ticket's status.

## Its sections
Under the title, the first line links to the ticket, to its exploration document and, if its parent has an exploration document, to that. Then come these sections, in this order. A section with nothing to say is left out.

- **Scope:** what the work includes, and what it deliberately leaves out, with links to the tickets or ideas that cover the rest. For a child, how it serves its parent's goal.
- **Starting point:** the facts the implementation relies on, each with its source. Then the constraints that apply, as links to their homes with a sentence each.
- **Decisions:**
  - the decisions settled during specification, each with its reason;
  - the decisions of the exploration document, or of another ticket's, that this part builds on, only as a link and a sentence;
  - any choice deliberately left to the implementation, with the boundaries it must stay within, and a default only where the choice matters;
  - while the spec is being written, the **Proposed** answers and the **Open** implementation decisions, with their options. A decision of intent is never open here: it belongs to the exploration document.
- **Changes:** for each affected component, what changes and why: types, functions, interfaces and contracts, named concretely where they're known. Concrete enough to implement, not just a direction.
- **Unchanged:** what must stay as it is: behaviour, contracts, callers, other components.
- **Behaviour by case:** for behaviour that has cases, each situation and its expected outcome.
- **Verification:** the tests to add or change, as cases; the checks to run, linked to the project's `CLAUDE.md`; how to tell that the work is complete.
- **On completion:** the authoritative documents and sections to update, and with what; and any decision in the exploration document that the ticket doesn't build. Nothing in the authoritative documents marks the place in advance, so it is named here.

```markdown
# Export a report's tables and charts as PDF

Ticket: [`ab-7m2x-b-b`](../../roadmap.md#…). Exploration: [`ab-7m2x-b-b.explore.md`](ab-7m2x-b-b.explore.md).

## Scope
- In: …
- Out: the export button and its progress display (`ab-5q2w`, frontend roadmap).

## Starting point
- … Fact (code): `render/layout.rs` lays a report out to the screen's width … .
- Constraint: rendering never reads user preferences ([`CLAUDE.md`, *Critical reminders*](…)).

## Decisions
…
```

## What its statements look like
- **Each fact carries its source:** read in the code (with the file), observed by running something, or documented (with a link).
- **A decision of the exploration document appears only as a link** to its heading, and a sentence.
- **Context is linked, not restated.** That goes for the exploration document as much as for facts the implementer can readily find in the code.
- **A rejected alternative gets one line,** "Rejected: X, because Y", beside the decision it concerns, and only when that line stops it being proposed again. If the reason has lasting value beyond this work, it goes to the authoritative document with the decision once the work is built.
- **A spec holds the current state,** never how the discussion got there.

**At Ready, nothing is left undecided by accident.** Decisions that affect intent belong to exploration and are never open in a spec, and no **Proposed** or **Open** decision remains. A spec isn't an exhaustive implementation plan, though: a choice can be left to the implementation, within stated boundaries.

## Lifecycle
1. **Specs are written once the exploration document is approved,** by `explore-to-spec`, while the ticket is Opened.
2. **They are complete when the ticket is Ready.**
3. **If the implementation shows one to be wrong** in a way that changes the direction, the ticket returns to Opened. The exploration document is revised through `/explore`, then the specs through `explore-to-spec`.
4. **They are deleted with the ticket's folder,** once every spec is implemented and the work is documented ([`roadmaps.md`, *Completing a ticket*](roadmaps.md#completing-a-ticket); who may delete it is in the [roadmaps rule](../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder)). None is kept as context for other tickets: what a sibling still needs moves to the [parent's exploration document](exploration-documents.md#a-parents-exploration-document) first.
