---
name: write-doc
description: "How Claude does documentation work in ~/dev projects: writing, updating, adding, restructuring and maintaining project documentation (CLAUDE.md files, authoritative documents such as specifications, design, architecture, API contracts and guides, ideas documents, and working documents such as plans, audits and investigations), and completing an implemented ticket: documenting it, deleting its folder of exploration document and specs, and marking it Done. Use when creating or substantially editing a document, deciding where information belongs, adding or removing ideas, wrapping up a plan or investigation, documenting implemented work, recording a mismatch between the code and a document, or completing a ticket in Needs docs. Not for exploring work, changing a roadmap's structure, deleting a ticket or any other change of status: those belong to /explore, explore-to-spec and implementation."
---

# Documentation work

This skill is how Claude carries out documentation work in a project: writing, updating, adding, restructuring and maintaining its documents, and completing a ticket once it's implemented: documenting its work, deleting the ticket's own documents when nothing needs them any more, and marking it Done.

## What this skill owns
- Writing, updating and restructuring project documentation: `CLAUDE.md` files, authoritative documents, ideas documents and working documents.
- Documenting a ticket's outcome once it's implemented, and moving the reasoning worth keeping to the authoritative documents.
- Completing a ticket in Needs docs: deleting its folder, exploration document and specs together, once its documentation is complete, then changing its status to Done. The roadmaps rule says when a folder may be deleted ([*Deleting a ticket or its folder*](../../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder)).
- Reporting a mismatch between the code and a document and, if the project has a roadmap and it isn't resolved immediately, adding a ticket for it.

It doesn't own exploration, a roadmap's structure (adding, decomposing, splitting, merging, reordering, moving or deleting tickets, and their dependencies), transferring a decision to another ticket, or any change of status except Needs docs to Done. Those belong to `/explore`, `explore-to-spec` and implementation. The one ticket this skill adds is the one for a mismatch that isn't resolved immediately. When its work makes another change due, tell the user which one.

## Read the conventions first
The shared conventions in `.claude/docs/` say what the documents are and what belongs in them. They never load by themselves, so read the ones the work touches before changing anything:

- **[`project-documentation.md`](../../docs/project-documentation.md),** always: the document roles, choosing a home, how information moves, avoiding duplication, what deserves documenting, ideas, working documents, and writing for a person reading in order.
- **[`claude-md.md`](../../docs/claude-md.md),** when creating or editing a project's `CLAUDE.md`.
- **[`roadmaps.md`](../../docs/roadmaps.md),** when completing a ticket or recording a mismatch.
- **[`exploration-documents.md`](../../docs/exploration-documents.md) and [`implementation-specs.md`](../../docs/implementation-specs.md),** when dealing with a ticket's documents.

The hard constraints are the rules `documentation.md` and `roadmaps-and-specs.md` in `.claude/rules/`. They load with the files they cover; read them first if they haven't loaded yet.

Read the project's `CLAUDE.md` too. Where it states exceptions to the shared conventions, for example in what a ticket's statuses mean, they replace what this skill says, throughout.

## Writing or updating a document
1. **Read the project's documentation map,** usually in its `CLAUDE.md`.
2. **Choose the home** with the questions in [*Choosing a home*](../../docs/project-documentation.md#choosing-a-home). When a subject already has a suitable home, update that document rather than starting another.
3. **Before creating a new durable document,** explain what it would own.
4. **Write it** for a person reading in order, as [the conventions](../../docs/project-documentation.md#write-for-a-person-reading-in-order) describe. [references/examples.md](references/examples.md) shows them on real passages.
5. **Update what refers to it,** when something moved, was renamed or went.

## Working documents
- **Create one when asked,** without a separate design discussion.
- **Wrap it up** by moving its findings, decisions and unfinished work to their homes ([*Working documents*](../../docs/project-documentation.md#working-documents)). Work that becomes a ticket is added through `/explore`.
- **When it no longer serves a purpose, propose removing it,** saying what moved where. Don't delete anything without agreement.

## Keeping references current
Whenever a ticket, idea, working document, spec or heading is removed, decomposed, split, merged, moved or renamed, search for what refers to it: its id, its name, links to its heading. Point the references that still matter at the right place, and remove the ones that only tracked progress. How far a reference has to resolve, and how a historical one is treated, is an [open point](../../docs/project-documentation.md#open-points).

## Completing a ticket
Follow [references/completing-a-ticket.md](references/completing-a-ticket.md) when a ticket is in Needs docs. It covers what to document and from which sources, checking what still relies on the ticket's documents, deleting its folder, and marking the ticket Done. The ticket stays on the roadmap as a completed record.

## Recording a mismatch
The code is the evidence of current behaviour. When a document and the implementation disagree:

1. **Report it** to the user, always: what the document says, what the code does, and where each is. Ask how to resolve it, and which of the two is intended. Don't pick a side, and don't quietly correct either one.
2. **If it's resolved now,** make the correction the user agreed to. No ticket is added.
3. **If it isn't, and the project has a roadmap,** check whether an unfinished ticket already covers it, in any of the project's roadmaps. If none does, add one at the top of the roadmap whose scope covers it, with a new id and the status Not started, never Ready. Write the entry as [*Writing a ticket entry*](../../docs/roadmaps.md#writing-a-ticket-entry) describes: the mismatch under *Why*, the document and the code under *References*, and, while the user hasn't answered, which one is intended under *Open decisions*.
4. **If it isn't, and the project has no roadmap,** the report is the outcome. Record nothing else unless the user asks.

## References
- **[references/completing-a-ticket.md](references/completing-a-ticket.md):** documenting an implemented ticket, deleting its folder and marking it Done, with an example.
- **[references/examples.md](references/examples.md):** before-and-after examples of the writing conventions.
