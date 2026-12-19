# Project documentation

*Shared convention. Moved here from the `write-doc` skill and the rule `documentation.md`; awaiting verification ([migration notes](README.md#migration)).*

These conventions apply to all of a project's documentation, whatever its type. They say which roles documents play, which kind of statement belongs where, and how documents are written. They build on the principle in the root `CLAUDE.md`: every durable piece of information has one authoritative home. Documentation belongs to each project, and each project decides its own files, names and folders. The exception is a roadmap and its tickets' documents, whose names are fixed ([`roadmaps.md`, *When a project uses this workflow*](roadmaps.md#when-a-project-uses-this-workflow)).

Two things live elsewhere. The hard constraints, such as what to do when the code and a document disagree, are in the rule [`documentation.md`](../rules/documentation.md). How Claude carries out documentation work is in the [`write-doc`](../skills/write-doc/SKILL.md) skill.

## Document roles
Every document plays one of six roles, the last of which is described below the table. A project can have several documents in a role, or very few: a small project may have one authoritative document and no roadmap at all.

| Role | What it holds | Lifecycle |
|---|---|---|
| **Project instructions** (`CLAUDE.md`) | What Claude needs across tasks, because it is always loaded: instructions, constraints, invariants, essential context, conventions, verification, and a map of the documentation | Kept current. See [`claude-md.md`](claude-md.md) |
| **Authoritative documents** | Lasting knowledge about the project: what it does and promises (specifications, design, API contracts), how it is built and why (architecture), and any other subject that needs a lasting home. They describe only what exists: what is agreed but not built yet is in its ticket's exploration document | Kept true as the code changes |
| **The roadmap** | An index of the work the project intends to implement, and of what it has completed: why each piece exists, its status, its order and its dependencies | A ticket becomes Done when its work is implemented and documented, and stays as a record. See [`roadmaps.md`](roadmaps.md) |
| **The ideas document** | Possibilities nobody has committed to | An idea stays, becomes a ticket, or is removed (see [*Ideas*](#ideas)) |
| **Working documents** | Plans, audits, investigations, reviews and designs under discussion | Temporary: what lasts moves to its home, then the document goes (see [*Working documents*](#working-documents)) |

A roadmap ticket's own documents are a role of their own, with two types: its [exploration document](exploration-documents.md), which holds the agreed intent, and its [implementation specs](implementation-specs.md), which hold the plan for building it. Unlike a working document, they are approved, and work is done from them. They go once the ticket is built and documented.

Keeping the roles apart is what stops a reader from taking a plan for a fact.

## Every statement is one kind
A statement in a project's documentation is current behaviour, agreed intent, intended work, a possibility, or a discussion. Each kind has its own kind of document:

- current behaviour: the authoritative documents (specifications, design, architecture, API contracts);
- agreed intent, what has been decided but isn't built yet: the exploration document of the ticket that owns the decision or, without a roadmap, a working document ([*In a project without a roadmap*](#in-a-project-without-a-roadmap));
- intended work: the roadmap, if the project has one;
- a possibility nobody has committed to: the ideas document;
- a discussion or one investigation: a working document.

A statement is written where its kind lives. An authoritative document never describes behaviour, a contract or architecture that isn't built, not even marked as such: a reader can then take everything in it as fact. That is a constraint, in the [documentation rule](../rules/documentation.md#authoritative-documents-describe-what-exists).

### In a project without a roadmap
The roadmap and its tickets are optional ([`roadmaps.md`, *When a project uses this workflow*](roadmaps.md#when-a-project-uses-this-workflow)). A project without them keeps agreed decisions that aren't built yet, and the work it plans, in a working document. The rest of these conventions apply unchanged: the authoritative documents still describe only what exists, and once a decision is built, it moves to the one that owns its subject.

## Choosing a home
To find where a piece of information belongs, ask in order:

1. **Does whoever changes the project need it on most tasks:** an instruction, a constraint, an invariant, a convention? It belongs in `CLAUDE.md`, briefly, with a link to the authoritative explanation.
2. **Is it true of the system, and will it matter to whoever maintains or extends the project?** It belongs in the authoritative document for its subject.
3. **Is it work the project intends to do?** It belongs in the roadmap or, without one, in a working document.
4. **Is it agreed but not built, or does only a ticket's work need it?** It belongs in the ticket's documents: its exploration document for the agreed decisions and intent, however lasting, and its specs for the implementation. What several children of one parent share belongs in the parent's exploration document. Without a roadmap, it belongs in a working document.
5. **Is it a possibility nobody has committed to?** It belongs in the ideas document.
6. **Is it under discussion, or the record of one investigation?** It belongs in a working document.
7. **None of these?** It may not need documenting: it is clear from the code, or it only records that work happened.

A subject that already has a suitable home stays there rather than getting another document. Authoritative documents are split by domain where a meaningful boundary makes them easier to navigate and maintain, for example a contract that other teams consume, kept apart from the internal architecture. Avoid both one enormous document and fragments that only make sense read together. Projects name these documents as they like; some use a `doc.<subject>.md` pattern, such as `doc.design.md` or `doc.api.md`.

Each piece of information goes where the question it answers is asked. Some concrete cases, for a fictional project whose id prefix is `ab`:

| Information | Home | Why |
|---|---|---|
| Retries against the payment provider stop after three attempts, because it starts rate-limiting after that | The authoritative document that describes retries, beside the retry behaviour | A decision and its reason that a maintainer needs. It isn't needed on most tasks, so it doesn't belong in `CLAUDE.md`, and the documents of the ticket that introduced it will be deleted |
| Nothing on the language server's path may write to stdout, because stdout is its protocol channel | A one-line reminder in `CLAUDE.md`, linking to the explanation in the architecture document | An ordinary change can break it without any test noticing, so every session needs the reminder. The explanation still has one home |
| The export endpoint answers `202` with a job id, and the client polls for the file | The API contract | A promise to clients |
| Exported PDFs will always be A4: agreed, not built | The exploration document of the ticket that owns the decision | It isn't true yet. Once it's built, the decision and its reason go to the document that describes exports |
| The project could support single sign-on one day | The ideas document | Nobody has committed to it |
| Profiling shows that parsing is quadratic on deeply nested input | The working document that investigates it; the fix becomes a roadmap ticket | Under investigation. If a lasting limit remains after the fix, it ends up as a sentence in the architecture document |
| An internal helper was renamed | Nowhere | It is clear from the code, and Git records the change |
| Ticket `ab-3h8n` is finished | The roadmap, as the ticket's status: Done | The entry is the only record that the work happened. Whatever lasting knowledge it produced has gone to its home |

## How information moves between documents
- **A working document's** lasting findings and decisions go to their authoritative homes, and its unfinished work goes to the roadmap. Then the document goes.
- **An idea** that the project commits to becomes a roadmap ticket, and leaves the ideas document.
- **A decision** is recorded in its ticket's exploration document or, without a roadmap, in a working document, as soon as it is agreed. A ticket or spec that needs it links to it there. Once it's built, the decision and the reasoning that still matters go to the authoritative document that owns the subject, and the links follow.
- **A ticket's** outcome goes to an authoritative document when it deserves to, while the ticket is in Needs docs. Then its folder is deleted and the ticket becomes Done ([`roadmaps.md`, *Completing a ticket*](roadmaps.md#completing-a-ticket)).
- **A decision that isn't built when its ticket is completed** moves to the ticket that will build it.
- **A deleted ticket** that is still a possibility returns to the ideas document.

## Avoiding duplication
- **One home.** Information that already has an authoritative home is updated there.
- **Summarise and link.** When something defined elsewhere is relevant, summarise it in a sentence or two so the reader can follow, and link to the source rather than repeating its details.
- **Reminders are intentional.** A `CLAUDE.md` reminder that states a rule briefly and links to its explanation is not duplication. Copying the explanation would be.
- **Guides defer.** A README or guide summarises the authoritative documents and links to them. Where they differ, the authoritative document wins.
- **Plans link to definitions.**
  - A roadmap ticket links to the behaviour and decisions it rests on, rather than holding them.
  - A spec links to its ticket and to the decisions in the exploration document, rather than restating them.
  - A child's documents link to its parent's exploration document, rather than copying from it.
- **Work is described once.** An idea and a ticket never both describe the same work, and a ticket lives in one roadmap.
- **Working documents don't become second homes.** Once their findings have moved, they go.

## What deserves documenting
Document the lasting knowledge that people maintaining or extending the project need: behaviour and contracts, design decisions and the reasons for them, constraints, and the reasoning behind the architecture. Don't document implementation details that are clear from the code. Don't write documentation to record that work happened, or to give a ticket somewhere to point. Completing work means *considering* whether the documentation should change, not changing it every time. The aim is documentation that is neither bloated nor missing what matters.

**Historical context** is welcome where it explains why a decision was made. Reasoning that still matters lives with the decision, in its authoritative document. Git holds the record of how the work went.

## Ideas
The ideas document is deliberately informal.

- **No ids by default.** An idea gets an id only when something elsewhere needs to refer to it. The id comes from the project's one namespace ([`roadmaps.md`, *Permanent ids*](roadmaps.md#permanent-ids)), as does the id of a decision that needs to be referenced.
- **Becoming work.** When the project commits to an idea, it becomes a roadmap ticket with its own id, and leaves the ideas document.
- **Removal.** An idea that is no longer interesting or relevant is simply removed. When the decision against it has lasting value, the reasoning is recorded in the authoritative document it concerns, with an id if it will be referenced, and what referred to the idea is updated.
- **No graveyard.** The ideas document doesn't keep rejected possibilities or a status system for ideas. It is clearly marked as not approved.

### Example: keeping a decision, not a graveyard
The ideas document has an entry:

> | Caching analysis results on disk | Repeated runs could skip files that haven't changed. |

An investigation finds that a cached result would depend on every file it read and on the configuration, and that a missed change would produce stale diagnostics without any warning. The project decides against it. Without the reasoning, someone would propose the same idea again, so it goes to the authoritative document that describes analysis. It gets an id, because a performance ticket in the roadmap, `ab-5t2w`, refers to the decision:

> **Results aren't cached between runs** (`ab-9c2r`). A cached result depends on every file it read and on the configuration, and a missed change would produce stale diagnostics silently. A full run is fast enough that the risk isn't worth taking. Revisit this if runs become slow.

The entry leaves the ideas document, and the working document is proposed for removal once nothing else in it is needed. An idea dropped only because nobody wants it any more is simply removed: nothing about it is worth keeping.

## Working documents
A working document says at the top what it is, its date and its status. It is temporary:

- its lasting findings and decisions move to their authoritative homes, with their reasoning where it still matters, and not as a historical copy;
- its unfinished implementation work moves to the roadmap;
- references to it are updated or removed;
- it goes once it no longer serves a purpose.

A ticket's exploration document and implementation specs follow their own conventions instead of these. Neither carries a status.

## Write for a person reading in order
- **Open with the problem and the purpose:** what the document is about, why it exists, and where related information lives. When a section's purpose isn't clear from its heading, say it in a sentence.
- **Introduce ideas before relying on them,** and explain how the parts relate rather than only listing them.
- **Use headings that say what a section explains.** Refer to other sections by name, with a link, rather than by number.
- **Use examples where an idea is abstract:** a sample configuration and what it does, a request and its response, a short scenario.
- **Explain concepts and responsibilities** rather than inventorying files or functions. When pointing at the implementation, name the concrete file and function instead of pasting code that will go stale.
- **Mark clearly anything that isn't current:** superseded behaviour, an idea, a proposal.

## Open points
Not decided yet. Until they are, ask the user when one of them affects the work.

- **References.** How far a reference has to resolve to something that still exists, and how a reference to something historical, such as a removed document or a completed ticket, is treated.
