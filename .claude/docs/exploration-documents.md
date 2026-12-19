# Exploration documents

*Shared convention. Moved here from the rule `roadmaps-and-specs.md` and the `write-doc` skill; awaiting verification ([migration notes](README.md#migration)).*

A ticket's exploration document, `docs/implementation-spec/<id>/<id>.explore.md`, records what the ticket should achieve and why, so that the intended outcome stands without the conversation. It is the one home of the ticket's agreed decisions until they are built, because the authoritative documents describe only what exists. `/explore` writes it, `explore-to-spec` builds the [implementation specs](implementation-specs.md) on it, the implementer reads it alongside them, and `write-doc` takes from it the reasoning worth keeping. The two types are distinct: this one holds intent, the specs hold the plan for building it. The folder and its file names are described in [`roadmaps.md`, *A ticket's documents*](roadmaps.md#a-tickets-documents).

## What it records
It records the ticket's purpose, scope and behaviour, its decisions, the facts they rest on, the constraints and contracts, and how each open point is treated. Decisions that affect intent belong here, never in a spec. A decision is recorded in full, with its reason, however lasting its meaning: what it changes in a contract or in the architecture is written here until it's built.

It holds the current state, not the discussion: the decisions as they stand, their reasons, and the rejected or replaced options that still matter. It is written in proportion to the work: a small change takes a few lines.

Every ticket that has been explored has one, decision tickets included. It exists from the first agreed decision. It carries no status, because the roadmap holds the ticket's status.

## Decisions
Each decision is a heading under *Decisions*. The line below the heading starts with its state:

- **Agreed:** the user has agreed the answer.
- **Proposed:** there is a recommended answer, which the user hasn't agreed.
- **Open:** there is no answer yet, or an agreed one has been reopened.

```markdown
## Decisions

### Page size
**Agreed.** A4 only, because nobody has asked for Letter and a setting can be added later without breaking exports.

### Chart rendering
**Proposed.** Vector, embedded per page. The alternative is an image per chart, which is simpler but blurs in print.
```

- **A decision is identified by its ticket's id and its heading.** It gets no id of its own. Another document refers to it as `ab-7m2x-b-b (decision)`, with a link to the heading. A decision that already has an id keeps it, in the heading.
- **The heading names the question, not the answer:** "Page size", not "A4 only". It then survives a changed answer. It is unique in the document. When it is renamed, the links to it are updated.
- **The state goes below the heading, never in it.** A link's anchor is made from the heading's text, so a state in the heading would break the links at every change.
- **A decision without a state isn't agreed.** A forgotten marker then withholds a decision instead of releasing it.
- **Other tickets rely only on what is recorded here as a decision.** When one needs something that is only described under *Scope* or *Behaviour*, it is recorded as a decision first. When a decision can be relied on is in [`roadmaps.md`, *When a decision is available*](roadmaps.md#when-a-decision-is-available).
- **A reopened decision** is **Open** again. Its text says what had been agreed and why it was reopened, until a new answer replaces it.
- **A decision that another ticket builds** names that ticket. In a decision ticket, every decision that needs building does.

## Agreed decisions and an approved document
The agreement of one decision and the approval of the whole document are two levels, with different purposes:

| | What it says | What it's for |
|---|---|---|
| A decision is **Agreed** | The user agreed this answer | Other tickets can rely on it |
| The document is approved | The user agreed the whole outcome: purpose, scope, behaviour and every decision | Specification can start |

- **Not agreed yet.** Until the user approves the document, it says so at the top. It can hold **Agreed** decisions all the same, beside the **Proposed** and **Open** ones.
- **Approved.** Once the user approves it, that line goes, and the document is the authoritative record of the ticket's agreed intent. No decision in it is **Proposed** or **Open**. Who may change it from then on is a constraint, in the [roadmaps rule](../rules/roadmaps-and-specs.md#the-exploration-document).
- **Reopening one decision** puts the line back, so the ticket's own specification waits. The other decisions stay **Agreed**, and other tickets can still rely on them.
- **An item waiting in *Returned from specification*** doesn't undo the approval, but nobody relies on a decision the item questions until it's resolved.

Every implementation ticket has an approved exploration document before it is Ready. A decision ticket's is approved once everything it had to decide is agreed.

## Its sections
Under the title, the first line links to the ticket and, if its parent has an exploration document, to that. While the document isn't approved, the next line says so: **Not agreed yet.** This exploration is in progress; each decision below shows its state. Then come these sections, in this order. Leave out any section that has nothing to say.

- **Purpose:** what the work achieves and why, and what tells done from not done.
- **Scope:** what is in; what is out, and where it goes; what must stay unchanged.
- **Behaviour:** what happens in each case the work touches, failures and edge cases included, wherever it isn't obvious.
- **Decisions:** each decision, as [*Decisions*](#decisions) describes: an agreed one with its reason, a proposed or open one with its options and the recommendation made.
- **Facts:** the established facts the work relies on, each with how it's known: read in the code (with the file), observed by running something, or documented (with a link).
- **Constraints and contracts:** the constraints that apply, as links to their homes with a sentence each; the contracts the work changes, each naming the document that holds the contract and linking to the decision that changes it; and the contracts it must keep.
- **Rejected:** one line each, "Rejected: X, because Y", only where that line stops X being proposed again and it doesn't already stand with the decision it belongs to.
- **Unresolved:** each point left open, and its agreed treatment: left to the specs or the implementation, within stated boundaries; deferred to a decision ticket; or moved to another ticket or the ideas document.
- **References:** the sections of the authoritative documents, the related tickets and the places in the code that the work starts from, and the decisions of other tickets that it relies on.
- **Notes for specification:** anything seen during exploration about how the work might divide into specs, without deciding it.
- **Proposed roadmap changes:** any change to the roadmap that was proposed and not yet agreed when the exploration paused. The section goes once each is agreed or dropped.
- **Returned from specification:** the points `explore-to-spec` has handed back because they are outside its responsibilities, one item each. An item says what stopped specification and which specs wait for it, which decision it questions if it questions one, why it isn't specification's to settle, and what needs investigating or resolving. It doesn't prescribe an answer. The section exists only while an item is waiting; who adds and removes items is in the [roadmaps rule](../rules/roadmaps-and-specs.md#the-exploration-document).

```markdown
# PDF export of tables and charts

Ticket: [`ab-7m2x-b-b`](../../roadmap.md#…).

## Purpose
A report downloads as a PDF that matches what the screen shows. Done when …

## Decisions

### Page size
**Agreed.** A4 only, because nobody has asked for Letter and a setting can be added later without breaking exports.

## References
- `ab-7m2x-b-a (decision)`: [*Chart rendering*](../ab-7m2x-b-a/ab-7m2x-b-a.explore.md#chart-rendering).
…
```

## A parent's exploration document
When a ticket is decomposed, each decision moves to the child it concerns. What several children share stays in the parent's exploration document: the decisions, the facts and constraints with their sources, and the open questions that span them. Each child links to it rather than copying from it, and refers to its decisions as `<parent id> (decision)`.

It has the same sections, filled only with what is shared. If nothing is shared, the parent has no exploration document. Some information stays out of it: the order of the work and its dependencies are the roadmap's, and what only one child needs is that child's.

## Lifecycle
1. **Created at the first agreed decision,** or when an exploration pauses with something worth keeping.
2. **Approved** when the user agrees the whole outcome.
3. **Kept while anything needs it:** specification, implementation, documentation, and every unfinished ticket that relies on one of its decisions.
4. **Deleted with the ticket's folder** once the ticket is built and documented. By then the reasoning worth keeping is in the authoritative documents, and any decision that isn't built yet has moved to the ticket that will build it. The conditions are in [`roadmaps.md`, *Completing a ticket*](roadmaps.md#completing-a-ticket), and who may delete the folder is in the [roadmaps rule](../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder). Git holds the history.
