# Implementation specs

An implementation spec is the handover for one roadmap ticket: the context a fresh implementation context needs that the ticket, the authoritative documents and the code don't already give it. It is a working document tied to a ticket's id. It is written progressively while the ticket is explored, used when the ticket is implemented, and removed once the work is documented. A ticket that has been decomposed can keep a document of the same kind for what its children share: its shared context.

A spec describes what to build. It isn't a transcript of the discussion, an archive of the alternatives considered, or a second home for anything the authoritative documents or the roadmap own.

## When a ticket needs one
A ticket needs a spec when the ticket, the authoritative documents it links and the code can't carry the handover on their own. Typical reasons:

- the work has decisions that matter only to its implementation;
- the boundaries of the change aren't obvious from the code: what may change and what must stay;
- it relies on facts that took investigation to establish;
- it changes several components, or behaviour that has several cases;
- its exploration stops with decisions still open whose options and proposals are worth keeping for the next session.

A small change with a single owner usually needs none. "Point `Cargo.toml` at `recurse` by a path that doesn't depend on the checkout's folder name" is fully described by its ticket and the file it names. The test is the fresh-context condition in [*When a ticket is Ready*](roadmaps.md#when-a-ticket-is-ready), not the size of the work.

A decision ticket needs none, because its outcome is recorded in an authoritative document. It gets a document only when its exploration spans sessions, or while it is Blocked with an answer agreed but not yet recordable, to hold its findings and that answer until the decision is recorded. Findings its siblings need go to the parent's shared context instead.

## Where it lives
A ticket's document is `docs/implementation-specs/<id>.md`, in the project or package whose roadmap holds the ticket: `ab-7m2x-b.md`. The name is only the id, so the document keeps its name when the ticket is relabelled or reworded. The folder is created with its first document.

The ticket links to its document under **Spec:**, and the document links back to the ticket in its first line. For a ticket in a roadmap that hasn't been migrated to these conventions, the spec links to the ticket's existing proposals and working material rather than copying them ([*Roadmaps written before these conventions*](roadmaps.md#roadmaps-written-before-these-conventions)).

## One document per id, whose role follows the ticket
A ticket has at most one document, and what it holds follows what the ticket is:

- **While the ticket is a unit of work,** its document is a spec.
- **When the ticket is decomposed,** its document becomes the shared context of its children: it keeps what several children need, and the rest moves to the children's specs, under their own ids.
- **For a decision ticket,** it holds the findings and options while the decision is open, and goes once the decision is recorded.

## What a spec contains
Under its title, the first line links to the ticket and, if there is one, to the parent's shared context. Then these sections, in this order, leaving out any that has nothing to say:

- **Scope:** what the work includes; what it deliberately leaves out, with links to the tickets or ideas that cover the rest.
- **Starting point:** the facts the implementation relies on, each with how it is known: read in the code (with the file), observed by running something, or documented (with a link). Then the constraints that apply, as links to their homes with a sentence each.
- **Decisions:** the agreed decisions that matter only to this work, each with its reason. Decisions with lasting meaning appear only as a link to their **Planned** note and a sentence. Then any choice deliberately left to the implementation, with the boundaries it must stay within, and a default only where the choice matters. While the ticket is being explored, this section also holds the **Proposed** answers and the **Open** decisions, with their options.
- **Changes:** for each affected component, what changes and why: types, functions, interfaces and contracts, named concretely where they are known. Concrete enough to implement, not just a direction.
- **Unchanged:** what must stay as it is: behaviour, contracts, callers, other components.
- **Behaviour by case:** for behaviour that has cases, each situation and its expected outcome.
- **Verification:** the tests to add or change, as cases; the checks to run, linked to the project's `CLAUDE.md`; how to tell that the work is complete.
- **On completion:** which **Planned** notes become current text, and what else the documents need.

When the ticket is Ready, no **Proposed** or **Open** decision is left that affects intent: the behaviour, the scope, a contract or significant architecture. A spec isn't an exhaustive implementation plan. Implementation-local choices can stay open within the boundaries its scope, constraints, changes and *Unchanged* section set, and it doesn't restate facts the implementer can readily find in the code.

```markdown
# Return the tree from `/api/analysis` when the configuration can't be used

Ticket: [`ab-3k9p`](../roadmap.md#...). Shared context: [`ab-3k9n`](ab-3k9n.md).

## Scope
- In: …
- Out: how the frontend presents the tree (`ab-5q2w`, frontend roadmap).

## Starting point
- … Fact (code): `api/get_analysis/build_tree.rs` builds … .
- Constraint: the graph never sees configuration ([`CLAUDE.md`, *Critical reminders*](…)).

## Decisions
…
```

## Statements and alternatives
Four kinds of statement are enough, and each kind has its section rather than a label on every line: **facts**, with how they are known; **agreed** decisions; **proposed** answers; **open** decisions.

An alternative that was considered and rejected gets one line, "Rejected: X, because Y", and only when that line stops the same alternative being proposed again. If the reason has lasting value beyond this work, it belongs with the decision in its authoritative document instead.

A spec holds the current state, never how the discussion got there. It doesn't hold the ticket's status, which the roadmap owns.

## Size
A spec of a few kilobytes, roughly 2 to 5 KB, is typical. A spec that grows clusters of decisions that don't depend on each other, or parts that could be verified on their own, is a sign that the ticket should be decomposed ([*Changing a roadmap*](roadmaps.md#changing-a-roadmap)).

## Shared context
A parent's document holds what its children share. It exists only when that context is worth keeping across sessions:

- the facts and constraints that two or more children rely on;
- the current state of the broader exploration: open questions that span the children, and the provisional direction, but not how the discussion went.

What stays out of it, and where it goes instead:

| Information | Its home |
|---|---|
| A decision with lasting meaning | Its authoritative document, as **Planned** |
| The order of the work, and its dependencies | The roadmap |
| What only one child needs | That child's spec |
| How the discussion went | Nowhere: Git holds the history of the document |

Each child's spec links to the shared context rather than copying from it.

## Lifecycle
1. **Created when exploration shows the ticket needs it,** and updated as each decision is made or each fact is established, never written all at once at the end.
2. **Complete when the ticket is Ready,** as described in [*What a spec contains*](#what-a-spec-contains).
3. **During the implementation,** if the spec turns out to be wrong in a way that changes the direction, the ticket returns to Opened and the spec is corrected through exploration.
4. **When the ticket is completed,** its spec is deleted, unless its parent's broader work still needs it, for example because a sibling relies on its context. A spec that stays gets a **Completed** line in place of its link to the ticket, which no longer exists, so it holds no dangling link:

   > **Completed** (`ab-7m2x-a`): kept as context for `ab-7m2x`. It describes the work as it was planned, not necessarily as it was built. What was built is documented in [`doc.design.md`, *Export*](…).

   A completed spec isn't kept in step with the code, and nobody should read it as current truth: the authoritative documents describe what was built. It may still be corrected where the context it gives the remaining work is wrong or unclear.
5. **The shared context, and every completed spec kept under its ids, stay until the parent's broader work is complete and documented** ([*Completing a ticket*](roadmaps.md#completing-a-ticket)). Then they are deleted with the parent. Any of them can go earlier, once nothing still needs it.

Before deleting a document, check what refers to it ([*Keep it true*](../SKILL.md#keep-it-true)).
