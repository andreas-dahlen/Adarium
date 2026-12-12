---
name: project-docs
description: "How to write, restructure and maintain project documentation in ~/dev: READMEs, design and architecture documents, guides, API contracts, roadmaps and their tickets, plans, audits, investigations and project CLAUDE.md files. Use when creating or substantially editing a document, deciding where information belongs, adding, updating or completing roadmap tickets, or wrapping up a plan or investigation."
---

# Writing project documentation

Documentation belongs to each project, and each project decides its own files and folders. This skill is the shared method. It builds on the principle in the root `CLAUDE.md`: every durable piece of information has one authoritative home.

## Find the home before writing
Read the project's existing documentation first; its `CLAUDE.md` should list it. If the information already has an authoritative home, update it there. When something defined elsewhere is relevant, summarise it in a sentence or two so the reader can follow, and link to the source rather than repeating its details. If a new durable document seems necessary, explain what it would be for and what it would own before creating it.

## Know what kind of statement you're making
Each statement in a project's documentation is one of five kinds, and each kind has its own home. Keeping them apart is what stops a reader from taking a plan for a fact.

- **Current behaviour.** What the system does now, in specifications, API contracts, architecture documents and READMEs. These are kept true as the code changes, and the code and its tests are the evidence.
- **Intended design.** Behaviour that has been agreed but isn't built yet. It goes in the document that will own it once it's built, marked **Planned** with a link to the roadmap ticket that delivers it, so it is never mistaken for current behaviour. A design whose decisions are still open is working material until it is agreed.
- **Planned implementation.** Work that has been committed to: what will be done, in what order, how ready each piece is and what it depends on. It goes in a roadmap (see *Roadmaps*).
- **Uncommitted ideas.** Possibilities nobody has chosen to build. A project keeps them in its ideas document, marked as not approved. An idea becomes planned work when it is added to a roadmap.
- **Working material.** Plans, audits, investigations, reviews and designs under discussion. Create them when asked, without a separate design discussion, and say at the top what they are, their date and their status. They don't become permanent documentation by default: when the work is done, move the findings and decisions that still matter into their authoritative homes, then propose removing the working document, saying what moved where. Don't delete anything without agreement.

## Roadmaps
A roadmap is a project's backlog of planned work. It orders the work, gives each ticket a status and its dependencies, and links to the documents that define the behaviour, the designs and the decisions. It doesn't hold those definitions itself, so a ticket stays short and each decision keeps one home. A ticket that is Ready is ready to be investigated and planned, never an instruction to implement: implementation starts only after its plan has been reviewed and approved.

A project can keep more than one roadmap when parts of it are worked on separately. Each then has a strict scope, and work that crosses a boundary is linked, never tracked twice. Read [references/roadmaps.md](references/roadmaps.md) before creating a roadmap or changing one: it holds the structure, the statuses, and how to add, split, reorder and complete tickets.

## Write for a person reading in order
- Open with the problem and the purpose: what the document is about, why it exists, and where related information lives. When a section's purpose isn't clear from its heading, say it in a sentence.
- Introduce ideas before relying on them, and explain how the parts relate rather than only listing them.
- Use headings that say what a section explains. Refer to other sections by name, with a link, rather than by number.
- Use examples where an idea is abstract: a sample configuration and what it does, a request and its response, a short scenario.
- Explain concepts and responsibilities rather than inventorying files or functions. When pointing at the implementation, name the concrete file and function instead of pasting code that will go stale.
- Mark clearly anything that is no longer current, or not yet current: superseded behaviour, an idea, a decision not yet implemented.

## Keep it true
Treat the code and its tests as the evidence of current behaviour. If documentation and implementation disagree, explain the discrepancy and ask which one is intended; don't silently choose. When a change alters documented behaviour, update its authoritative document in the same piece of work, and check that links and references elsewhere still hold. When planned work ships, its **Planned** notes become current text and its roadmap ticket is marked done in that same piece of work.

## References
- [references/roadmaps.md](references/roadmaps.md): the roadmap model: features and steps, statuses, ticket format, working through tickets, changing the roadmap, and several roadmaps side by side. Read before creating or changing a roadmap.
- [references/examples.md](references/examples.md): before-and-after rewrites from `depend`'s documentation. Read when you want to see a principle applied.
- [references/claude-md.md](references/claude-md.md): what belongs in a project `CLAUDE.md`. Read when creating or editing one.
