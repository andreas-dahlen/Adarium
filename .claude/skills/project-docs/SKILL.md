---
name: project-docs
description: "How to write, restructure and maintain project documentation in ~/dev: CLAUDE.md files, authoritative documents (specifications, design, architecture, API contracts, guides), roadmaps and their tickets, statuses and dependencies, implementation specs and shared context in docs/implementation-specs/, ideas documents, and working documents such as plans, audits and investigations. Use when creating or substantially editing a document, deciding where information belongs, adding, changing, decomposing or completing roadmap tickets, writing or updating an implementation spec, recording a decision as Planned, adding or removing ideas, or wrapping up a plan or investigation."
---

# Writing project documentation

Documentation belongs to each project, and each project decides its own files, names and folders. This skill is the shared method. It builds on the principle in the root `CLAUDE.md`: every durable piece of information has one authoritative home.

## Document roles
Every document plays one of five roles. A project can have several documents in a role, or very few: a small project may have one authoritative document and no roadmap at all.

| Role | What it holds | Lifecycle |
|---|---|---|
| **Project instructions** (`CLAUDE.md`) | What Claude needs across tasks, because it is always loaded: instructions, constraints, invariants, essential context, conventions, verification, and a map of the documentation | Kept current. See [references/claude-md.md](references/claude-md.md) |
| **Authoritative documents** | Lasting knowledge about the project: what it does and promises (specifications, design, API contracts), how it is built and why (architecture), and any other subject that needs a lasting home. Behaviour that is agreed but not built yet is marked **Planned** | Kept true as the code changes. The code and its tests are the evidence of current behaviour |
| **The roadmap** | An index of the unfinished work the project intends to implement: why each piece exists, its status, order and dependencies | A ticket leaves when its work is done and documented. See [references/roadmaps.md](references/roadmaps.md) |
| **The ideas document** | Possibilities nobody has committed to | An idea stays, becomes a ticket, or is removed (see [*Ideas*](#ideas)) |
| **Working documents** | Plans, audits, investigations, reviews and designs under discussion, and implementation specs: the handover for one roadmap ticket | Temporary: what lasts moves to its home, then the document goes (see [*Working documents*](#working-documents) and [*Implementation specs*](#implementation-specs)) |

No role is a history. Git holds the history of the implementation. When the reasoning behind a decision still matters, it lives with the decision in its authoritative document, not in a record of how the work went.

Keeping the roles apart is what stops a reader from taking a plan for a fact. A statement is current behaviour, **Planned** behaviour, intended work, a possibility, or a discussion. Write it where that kind of statement lives, and mark anything that isn't current, or isn't current yet, as such.

## Choosing a home
Before writing, read the project's documentation map, usually in its `CLAUDE.md`. Then ask, in order:

1. **Does whoever changes the project need it on most tasks:** an instruction, a constraint, an invariant, a convention? Put it in `CLAUDE.md`, briefly, with a link to the authoritative explanation.
2. **Is it true of the system, or agreed for it, and will it matter to whoever maintains or extends the project?** Put it in the authoritative document for its subject. If it is agreed but not built, mark it **Planned**, as soon as it is agreed.
3. **Is it work the project intends to do?** Add it to the roadmap.
4. **Does one ticket's implementation need it, and only until that work is done?** Put it in the ticket's implementation spec, or in its parent's shared context if several of the parent's children need it.
5. **Is it a possibility nobody has committed to?** Add it to the ideas document.
6. **Is it under discussion, or the record of one investigation?** Write a working document.
7. **None of these?** It may not need documenting: it is clear from the code, or it only records that work happened.

When a subject already has a suitable home, update that document rather than starting another. Split authoritative documents by domain where a meaningful boundary makes them easier to navigate and maintain: a contract that other teams consume, say, apart from the internal architecture. Avoid both one enormous document and fragments that only make sense read together. If a new durable document seems necessary, explain what it would own before creating it. Projects name these documents as they like; some use a `doc.<subject>.md` pattern, such as `doc.design.md` or `doc.api.md`.

[references/examples.md](references/examples.md) shows these choices on concrete cases.

## How information moves between documents
- **A working document's** lasting findings and decisions go to their authoritative homes, and its unfinished work to the roadmap. Then the document is proposed for removal.
- **An idea** that the project commits to becomes a roadmap ticket, and leaves the ideas document.
- **A decision with lasting meaning** goes to its authoritative document as **Planned** when it is agreed, not when its work is done. A ticket or spec that needs it links to it.
- **A ticket's** outcome goes to an authoritative document when it deserves to, while the ticket is in Needs docs. Then the ticket leaves the roadmap, and its spec is deleted or kept as completed context ([*Completing a ticket*](references/roadmaps.md#completing-a-ticket)).
- **A Planned note** becomes current text when its work is implemented.
- **A dropped ticket** that is still a possibility returns to the ideas document.

Whenever something is moved, split, merged or removed, check what refers to it (see [*Keep it true*](#keep-it-true)).

## Avoiding duplication
- **One home.** If the information already has an authoritative home, update it there.
- **Summarise and link.** When something defined elsewhere is relevant, summarise it in a sentence or two so the reader can follow, and link to the source rather than repeating its details.
- **Reminders are intentional.** A `CLAUDE.md` reminder that states a rule briefly and links to its explanation is not duplication. Copying the explanation would be.
- **Guides defer.** A README or guide summarises the authoritative documents and links to them. Where they differ, the authoritative document wins.
- **Plans link to definitions.** A roadmap ticket links to the behaviour and decisions it rests on rather than holding them. A spec links to its ticket and to the **Planned** notes of its lasting decisions rather than restating them, and a child's spec links to its parent's shared context rather than copying from it.
- **Work is described once.** An idea and a ticket never both describe the same work, and a ticket lives in one roadmap.
- **Working documents don't become second homes.** Once their findings have moved, they go.

## What deserves documenting
Document lasting knowledge that people maintaining or extending the project need: behaviour and contracts, design decisions and the reasons for them, constraints, and the reasoning behind the architecture. Don't document implementation details that are clear from the code, and don't write documentation to record that work happened or to give a ticket somewhere to point. Completing work means *considering* whether the documentation should change, not changing it every time. The aim is documentation that is neither bloated nor missing what matters.

## Permanent ids
Roadmap tickets have permanent ids. So do ideas and decisions that need to be referenced. One project-wide namespace covers all of them, across all of a project's roadmaps.

- An id identifies work, not its place. It survives reordering, relabelling and moves between roadmaps.
- It is unique across the project, and never reassigned to other work.
- It can still be searched after the work is done.

The project states its id prefix once: at the top of its roadmap, the main one if it has several, or in its `CLAUDE.md` if it has no roadmap. The rules for ids are in [*Permanent ids*](references/roadmaps.md#permanent-ids).

## Ideas
The ideas document is deliberately informal.

- **No ids by default.** An idea gets an id only when something elsewhere needs to refer to it.
- **Becoming work.** When the project commits to an idea, create a roadmap ticket with its own id, and remove the idea.
- **Removal.** An idea that is no longer interesting or relevant is simply removed. When the decision against it has lasting value, record the reasoning in the authoritative document it concerns, with an id if it will be referenced, and update what referred to the idea.
- **No graveyard.** The ideas document doesn't keep rejected possibilities or a status system for ideas. Mark it clearly as not approved.

## Working documents
Create one when asked, without a separate design discussion. Say at the top what it is, its date and its status. A working document is temporary:

- lasting findings and decisions move to their authoritative homes, with their reasoning where it still matters, and not as a historical copy;
- unfinished implementation work moves to the roadmap;
- references to the document are updated or removed;
- when it no longer serves a purpose, propose removing it, saying what moved where. Don't delete anything without agreement.

Implementation specs are working documents with rules of their own instead of these: they carry no status, because the roadmap holds their ticket's; they are created when exploration shows the ticket needs one; and they are removed as part of completing the work. See [*Implementation specs*](#implementation-specs).

## Roadmaps
A roadmap is a project's lightweight index of the unfinished work it intends to implement: what work exists and why, its status, its order and what depends on what. It doesn't hold the definitions or the implementation context the work rests on, so a ticket stays short and each decision keeps one home. Completed tickets leave it. There are no completed entries, pointers or change logs. Tickets have permanent ids, while their visible labels (`1`, `1.a`, `1.a.b`) only organise the roadmap and may change.

A ticket is Not started, Opened, Blocked, Ready or Needs docs. **Ready** means implementation-ready and agreed by the user and Claude, with a handover a fresh context could implement from. It is approval to implement, not an instruction to start. Some roadmaps still use an earlier status model until they are migrated: see [*Roadmaps written before these conventions*](references/roadmaps.md#roadmaps-written-before-these-conventions).

A project can keep more than one roadmap when parts of it are worked on separately. Each then has a strict scope, and work that crosses a boundary is linked, never tracked twice. Read [references/roadmaps.md](references/roadmaps.md) before creating, changing or completing anything in a roadmap.

## Implementation specs
An implementation spec, `docs/implementation-specs/<id>.md`, is the handover for one ticket: what a fresh context needs to implement and verify it that the ticket, the authoritative documents and the code don't already say. Not every ticket needs one. A decomposed ticket can keep a document of the same kind for the context its children share. Specs are written progressively while the work is explored, never as transcripts, and are removed once the broader work is documented. Read [references/implementation-specs.md](references/implementation-specs.md) before creating or changing one.

## Write for a person reading in order
- Open with the problem and the purpose: what the document is about, why it exists, and where related information lives. When a section's purpose isn't clear from its heading, say it in a sentence.
- Introduce ideas before relying on them, and explain how the parts relate rather than only listing them.
- Use headings that say what a section explains. Refer to other sections by name, with a link, rather than by number.
- Use examples where an idea is abstract: a sample configuration and what it does, a request and its response, a short scenario.
- Explain concepts and responsibilities rather than inventorying files or functions. When pointing at the implementation, name the concrete file and function instead of pasting code that will go stale.
- Mark clearly anything that is no longer current, or not yet current: superseded behaviour, an idea, a decision not yet implemented.

## Keep it true
- **The code is the evidence** of current behaviour. If documentation and implementation disagree, explain the discrepancy and ask which one is intended; don't silently choose.
- **Specified before implementation, current before deletion.** Work on a roadmap ticket records its lasting decisions and contract changes as **Planned** before it is implemented; that is part of being Ready. Once implemented, the ticket is in Needs docs until its **Planned** notes have become current text and whatever the implementation changed is recorded ([*Completing a ticket*](references/roadmaps.md#completing-a-ticket)). The documents are then never wrong about the change, only briefly not yet current. A change made outside the roadmap updates the documents it affects as part of that change.
- **Check references.** Whenever a ticket, idea, working document, spec or heading is removed, decomposed, split, merged, moved or renamed, search for what refers to it: its id, its name, links to its heading. Point the references that still matter at the right place, and remove the ones that only tracked progress. Never leave a dangling dependency, and don't keep obsolete references for completeness.

## References
- [references/roadmaps.md](references/roadmaps.md): the roadmap model: tickets, parents, labels and permanent ids, statuses and when a ticket is Ready, implementation and decision dependencies, the ticket format, working through and completing tickets, decomposing, splitting, merging, moving and dropping them, several roadmaps side by side, and roadmaps not yet migrated. Read before creating or changing a roadmap.
- [references/implementation-specs.md](references/implementation-specs.md): when a ticket needs a spec, where it lives, what it contains, shared context for a parent's children, and the lifecycle, including completed specs kept as context. Read before creating or changing a spec.
- [references/claude-md.md](references/claude-md.md): what belongs in a project `CLAUDE.md`. Read when creating or editing one.
- [references/examples.md](references/examples.md): before-and-after examples of the principles: writing, choosing a home, completing a ticket, keeping a decision. Read when you want to see a principle applied.
