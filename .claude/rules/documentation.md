---
paths:
  - "**/docs/**/*.md"
  - "**/CLAUDE.md"
  - "**/README.md"
---

# Project documentation

These constraints hold whenever a project's documentation is read or changed, whatever the task.

**Read the conventions before changing a document.** They aren't loaded automatically:

- [`.claude/docs/project-documentation.md`](../docs/project-documentation.md): the roles of documents, the kinds of statement, what belongs where, and how documents are written;
- [`.claude/docs/claude-md.md`](../docs/claude-md.md): what a project's `CLAUDE.md` holds.

How documentation work is carried out, including what to do when something is moved, renamed or removed, is the `write-doc` skill. Roadmaps and the documents of their tickets have constraints of their own in `roadmaps-and-specs.md`, beside this file.

## Authoritative documents describe what exists
Never describe behaviour, a contract or architecture that isn't built in an authoritative document, not even marked as agreed or planned. Until it's built, an agreed decision is recorded in its ticket's exploration document ([`exploration-documents.md`](../docs/exploration-documents.md)) or, in a project without a roadmap, in a working document.

## Don't take a plan for a fact
Don't read an exploration document, a spec, a proposal, an idea, a working document or anything marked as not built as a description of what the code does.

## Change the documents with the work
When a ticket's work is implemented, the documents it affects are updated before the ticket is completed. For any other change, the root [`CLAUDE.md`](../../CLAUDE.md#verifying-changes) says when: as part of the change.

## The code is the evidence
The code and its tests are the evidence of current behaviour, not file names, comments or documentation. When a document and the implementation disagree:

- always report the mismatch, explain it, and ask how to resolve it; never silently choose;
- add a ticket for it only if the project has a roadmap and the mismatch isn't resolved immediately, as `write-doc` describes in [*Recording a mismatch*](../skills/write-doc/SKILL.md#recording-a-mismatch).
