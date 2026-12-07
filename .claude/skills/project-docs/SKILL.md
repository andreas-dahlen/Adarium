---
name: project-docs
description: "How to write, restructure and maintain project documentation in ~/dev: READMEs, design and architecture documents, guides, API contracts, plans, audits, investigations and project CLAUDE.md files. Use when creating or substantially editing a document, deciding where information belongs, or wrapping up a plan or investigation."
---

# Writing project documentation

Documentation belongs to each project, and each project decides its own files and folders. This skill is the shared method. It builds on the principle in the root `CLAUDE.md`: every durable piece of information has one authoritative home.

## Find the home before writing
Read the project's existing documentation first; its `CLAUDE.md` should list it. If the information already has an authoritative home, update it there. When something defined elsewhere is relevant, summarise it in a sentence or two so the reader can follow, and link to the source rather than repeating its details. If a new durable document seems necessary, explain what it would be for and what it would own before creating it.

## Durable documentation and working material
Durable documents describe the system as it is: what it does, how it's organised, how to use or change it. They're kept current as the code changes.

Plans, audits, investigations and reviews are working material. Create them when asked, without a separate design discussion, and say at the top what they are, their date and their status. They don't become permanent documentation by default: when the work is done, move the findings and decisions that still matter into their authoritative homes, then propose removing the working document, saying what moved where. Don't delete anything without agreement.

## Write for a person reading in order
- Open with the problem and the purpose: what the document is about, why it exists, and where related information lives. When a section's purpose isn't clear from its heading, say it in a sentence.
- Introduce ideas before relying on them, and explain how the parts relate rather than only listing them.
- Use headings that say what a section explains. Refer to other sections by name, with a link, rather than by number.
- Use examples where an idea is abstract: a sample configuration and what it does, a request and its response, a short scenario.
- Explain concepts and responsibilities rather than inventorying files or functions. When pointing at the implementation, name the concrete file and function instead of pasting code that will go stale.
- Mark clearly anything that is no longer current, or not yet current: superseded behaviour, an idea, a decision not yet implemented.

## Keep it true
Treat the code and its tests as the evidence of current behaviour. If documentation and implementation disagree, explain the discrepancy and ask which one is intended; don't silently choose. When a change alters documented behaviour, update its authoritative document in the same piece of work, and check that links and references elsewhere still hold.

## References
- [references/examples.md](references/examples.md): before-and-after rewrites from `depend`'s documentation. Read when you want to see a principle applied.
- [references/claude-md.md](references/claude-md.md): what belongs in a project `CLAUDE.md`. Read when creating or editing one.
