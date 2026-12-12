# Roadmaps

A roadmap lets someone pick the next useful piece of work, or take one ticket on its own, and find enough context to investigate it and write a plan. It is durable: it describes the plan as it stands today, and changes as work is decided, reordered and finished.

## What a roadmap owns, and what it doesn't
A roadmap owns which work is planned, the order it should happen in, how ready each piece is, and what depends on what.

It doesn't own behaviour, designs, decisions or findings. They have homes of their own: the specification, the API contract, the architecture document, a design document. A ticket links to them, with a sentence of summary where the reader needs it. When work needs a design that has no home yet, the design goes into the document that will own it, as a **Planned** note or a working design document, and the ticket links there.

The one exception is a small component with no documentation of its own. Its few requirements can sit in the ticket until they become that component's documentation, for example its doc comment, when it is built.

## Features and steps
- **A feature** is one coherent outcome, such as "commands work from inside a project". **Its steps** are the smaller pieces of it that can be discussed and implemented on their own. A feature with a single step is fine.
- **Ids** are a feature number and a step letter, such as `4.c`. An id is assigned when the ticket is created and is never renumbered or reused, so links from other documents keep working.
- **Order** is the order of the sections and rows in the document: the recommended sequence of work. Generally the smaller, simpler change comes first, while dependencies are respected: a small prerequisite can come before larger work. Steps of different features can be interleaved. The order is deliberately flexible. Move a ticket when its decisions are premature or hard to settle, or when other work should come first. Moving it changes its position, never its id.

## Statuses
| Status | Meaning |
|---|---|
| **Ready** | Enough information exists to begin a meaningful investigation or discussion and produce a concrete proposal: an implementation plan or, for a ticket whose purpose is a decision, a decision proposal. Open questions that the ticket's own planning can propose answers to don't stop it being Ready. |
| **Needs decisions** | Missing information, or an unresolved prerequisite decision, prevents that. The ticket says what is missing. |
| **Blocked** | Something genuinely prevents progress: an external dependency, or a prerequisite that has to exist before anything useful can be done. The ticket names it. |
| **Done** | Completed, with its outcome recorded in its authoritative homes. |

Rules:

- **Dependencies don't set a status on their own.** A dependency on another ticket is written under *Depends on*. It changes the status only when it really stops the work: an unresolved prerequisite decision makes the ticket Needs decisions, and a prerequisite that has to exist first makes it Blocked.
- **A feature's status** is Done when all its steps are Done. Otherwise it is the status of its first unfinished step, in order.
- **Ready is never permission to implement.** Planning a decision isn't approving it, and a Ready ticket is investigated and planned, then implemented only once the plan is approved.
- **One place for each status.** A step's status and dependencies are written only in its feature's table, so they can't drift apart.

## The format
Each feature section has:

- a heading;
- a short paragraph on the outcome and why it matters;
- a table of its steps;
- a short entry for each step that isn't done.

```markdown
## 4. Project discovery for CLI commands

Commands should work from inside a project or any of its subdirectories, not only from its root.

| Id | Step | Status | Depends on |
|---|---|---|---|
| 4.a | Upward search in `recurse` | Ready | none |
| 4.b | Find the owning project | Ready | 4.a |

### 4.b Find the owning project
- **Outcome:** a function that returns the project owning a directory, and that project's nested projects.
- **References:** `design.md`, *Project Boundaries*; `architecture.md`, *How projects are discovered*.
- **To investigate:** how ownership interacts with excluded directories.
```

A step entry can have:

- **Outcome:** the purpose and the desired result.
- **References:** links to the sections that define the behaviour, the design or the decisions.
- **Open decisions** or **To investigate:** what its planning has to settle or find out.
- **Needed by:** work in another roadmap that waits for this ticket.

Leave out any field that has nothing to say.

## Working through a ticket
1. Take the ticket you were given, or the first Ready one in order.
2. Read its references and investigate the code.
3. Write a plan, or a decision proposal, for review. Don't implement.
4. Once the plan is approved, implement it. In the same piece of work, record the outcome in its homes: **Planned** notes become current text, and decisions go to their documents.
5. Mark the ticket done: reduce its entry to one line saying where its outcome now lives. Then update the tickets it unblocks.

## Changing a roadmap
- **Add** a ticket with the next free id, place it where it belongs in the order, and give it a status, its dependencies and its references. Check first that no other roadmap already tracks the work.
- **Split** a ticket by giving the new parts new ids. Either keep the original id for one of them, or reduce the original to a line naming its successors. Move its dependencies to the part that has them.
- **Reorder** by moving sections or rows. Never renumber.
- **Update** a ticket when a decision is made. Record the decision in its home, leave a link in the ticket, and recheck the status of this ticket and of the tickets that depend on it.
- **Complete** a ticket as described in *Working through a ticket*. When a whole feature is done, reduce it to one line.
- **Drop** a ticket only by agreement. If it is still a possibility, move it to the ideas document.
- **Keep no change log.** Version control holds the history; the roadmap describes the plan as it is now.

## Several roadmaps
A project can keep more than one roadmap, for example one for the whole project and one for a frontend that is worked on separately.

- **Strict scopes.** Each roadmap states its scope at the top, and each ticket lives in exactly one roadmap.
- **Features that cross a boundary are split along it.** Each side keeps its own tickets. The waiting ticket says *Needs* with a link to the other roadmap's ticket, and the other ticket says *Needed by* with a link back. A decision belongs to one ticket; the other side links to it rather than restating it.
- **Moving a ticket to another roadmap.** Leave a short pointer under its old heading, so its id and the links to it keep working. Then update the links that pointed at the old place.
- **Older roadmaps.** A roadmap written before these conventions keeps its own format until it is next restructured. Its cross-references follow these rules all the same.

## Keeping the documents consistent
- **Planned notes.** A specification's **Planned** notes link to their tickets. When the work ships, the note becomes current text in the same change.
- **Ideas.** An idea that is chosen for implementation becomes a ticket. Its entry in the ideas document then goes, or shrinks to a link, so the two never both describe it.
- **Working documents.** A working document that holds a ticket's design is linked from the ticket. When the work is done, what still matters moves into the authoritative homes.
- **Links.** Anchors are derived from heading text, so after renaming or moving a heading, check the links that point to it.
