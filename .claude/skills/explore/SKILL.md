---
name: explore
description: "Explore ideas, roadmap tickets or the backlog with Claude, and manage the roadmap: narrow broad work into tickets of the right size, agree each ticket's intended outcome in its exploration document, then hand over to explore-to-spec, which writes the specs and marks the ticket Ready."
disable-model-invocation: true
argument-hint: "[ticket id … | idea | ideas | backlog]"
---

# Exploring and shaping roadmap work

This skill narrows work, step by step, until each piece has an **agreed intended outcome** and is the right size to specify. A broad idea becomes roadmap tickets; a ticket is investigated, challenged and, where its outcome is still too broad, split again; each decision is recorded in the ticket's **exploration document** as it is agreed; and once a ticket's outcome is sized for implementation and the user approves that document, it is handed to the `explore-to-spec` skill. You investigate, challenge and recommend; the user decides, and agrees every roadmap change before you make it.

## The split with `explore-to-spec`
`/explore` decides *what* the work should achieve and how the roadmap is scoped. `explore-to-spec` decides *how* an agreed outcome becomes implementation specs, and takes the ticket to Ready.

| | `/explore` | `explore-to-spec` |
|---|---|---|
| Decides | Intended outcomes, scope, ticket boundaries and dependencies | How one ticket's agreed outcome divides into specs, and what each spec changes |
| Writes | The roadmap: tickets, entries, dependencies. The ticket's `<id>.explore.md` and the decisions in it, including resolving and removing the items returned from specification. The ideas document | The ticket's `<id>.spec-a.md`, `<id>.spec-b.md`, … and their **Spec:** links. Items appended to the exploration document's *Returned from specification* section |
| Statuses | Opened and Blocked, both ways. Ready back to Opened when intent is reopened. Decision tickets and parents to Needs docs | Opened to Ready |

**What you don't do:**

- implement anything, even once the work is Ready. Ready is approval for implementation, not an instruction to start automatically, and implementation begins only when the user asks for it;
- move an implementation ticket to Ready or Needs docs;
- update the authoritative documents, or complete a ticket: that is `write-doc`'s. Agreed decisions stay in the exploration document until they are built;
- delete a ticket in Needs docs or Done, even when asked. The [roadmaps rule](../../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder) says which tickets you may delete, and when;
- write specs, or plan how the work divides into them;
- change the roadmap without the user's agreement: a split, a new ticket or a dependency is a recommendation first;
- start subagents: do the investigation yourself.

## Finding the work
Identify the project and read its `CLAUDE.md`. Its documentation map says where the roadmaps, the ideas document and the authoritative documents are, and its rules constrain every direction you propose. Where it states exceptions to the shared conventions, for example in what a ticket's statuses mean, they replace what this skill says, throughout. Then read what defines the documents you work with:

- **The conventions,** which never load by themselves: [`roadmaps.md`](../../docs/roadmaps.md) (tickets, ids, statuses, dependencies, when a decision is available, completing a ticket, the ticket's folder of documents), [`exploration-documents.md`](../../docs/exploration-documents.md) (how a decision is recorded, and its states), and [`project-documentation.md`](../../docs/project-documentation.md) (what belongs where, the ideas document).
- **The constraints:** the workspace rules `.claude/rules/roadmaps-and-specs.md` (who changes what, and when a ticket may be deleted) and `.claude/rules/documentation.md`. They load when a matching file is opened with the Read tool. If they aren't in context, read them before going on.

A project without a `CLAUDE.md` can still be explored: work from its README, its documentation and its code.

**If the project has no roadmap,** say so before exploring, and ask the user how to record the work. The roadmap workflow is optional, and running `/explore` doesn't opt the project in. Explain the two choices:

- **Start a roadmap.** The project then uses the whole workflow: tickets and their statuses, exploration documents, specs, and the conventions for them. Create it as [*Starting a roadmap*](references/changing-a-roadmap.md#starting-a-roadmap) describes.
- **Use a working document.** The investigation, the agenda and the decisions work the same way, with each decision marked **Agreed**, **Proposed** or **Open**, but everything is recorded in one temporary document. There are no tickets, no statuses and no handover to `explore-to-spec`, so whatever this skill says about those doesn't apply. Once the user has agreed the outcome, stop: implementation starts only when they ask for it.

Create neither until the user has chosen. A ticket id can't be found in a project without a roadmap: say so, and ask what the user wants to explore.

Then `$ARGUMENTS` says where to start:

- **One or more ticket ids:** find each ticket in the project's roadmaps. Read its entry and its parent's, its folder `docs/implementation-spec/<id>/` if it exists, and what the entry links, the decisions of other tickets among them. Then go by what is recorded:
  - **The exploration document is marked as not agreed, or a decision in it is Proposed or Open:** resume from the recorded state rather than starting over. The **Agreed** decisions stand.
  - **The exploration document is approved, and its *Returned from specification* section has items:** specification handed them back. Resume from them, as [*Resolving returned items*](#resolving-returned-items) describes, rather than handing over again.
  - **The exploration document is approved, nothing is returned, and the ticket is Opened or Blocked:** say so. If it's an Opened implementation ticket, hand over to `explore-to-spec`, unless the user wants to reopen the intent. If it's Blocked, see [*Handing over*](#handing-over) for what has to happen first. If it's a decision ticket, see [*Decision tickets*](#decision-tickets).
  - **The ticket is Ready:** say so, and explore it again only if the user wants to reopen it. Reopening returns it to Opened.
  - **The ticket is in Needs docs:** there is nothing to explore, unless the user wants to reopen a decision that needed no building. Do what is left for you, as [*After a ticket is implemented*](references/changing-a-roadmap.md#after-a-ticket-is-implemented) describes, and direct the user to `write-doc`, which completes it. If the user asks you to delete it, explain that a ticket in Needs docs is never deleted, and direct them to `write-doc`.
  - **The ticket is Done:** there is nothing to explore. Further work gets a new ticket.

  A Blocked ticket can be explored in full, and its decisions are recorded as they are agreed. Its status withholds them from other tickets until it's unblocked. With several tickets, keep one agenda across them and label each decision with its ticket.
- **An idea in words:** first check whether a ticket or an entry in the ideas document already covers it, and continue from that if so.
- **An idea from the ideas document,** by its heading, or **`ideas`** to choose one: read the idea, and with `ideas`, propose which ideas are worth exploring and why. The user chooses. Whether an idea becomes work is part of what you agree. Once it does, it becomes a ticket, and its entry leaves the ideas document.
- **`backlog`, or nothing:** read the roadmap and propose which tickets to explore next and in what order, with a reason for each. Leave out work that is already Ready or Done, and decision tickets whose exploration document is approved, because other tickets build those. Mention any ticket in Needs docs: it waits for `write-doc`. The user chooses.

## Investigating before asking
Establish the facts yourself, from the ticket's references, the authoritative documents and the code, and by running things where reading isn't enough. Never ask the user something you can find out.

- **Verify, don't trust.** Check what the ticket and its documents claim against the code. Where the code, a document or the ticket disagree, report the mismatch and ask which is intended; don't pick a side.
- **Challenge the work itself.** Is the problem real? Is the intended outcome the right one? Does an assumption fail, is part of the work already done, does a constraint rule out the obvious approach? Challenge proposals in the same way, including your own and those already recorded in the ticket.
- **Know how you know.** For every fact, keep track of whether you read it in the code, observed it by running something, or found it in a document, so that it can be recorded with its source.
- **Investigate in proportion,** as far as the decisions and the sizing need. How the work divides into specs, and exactly what each changes, is for `explore-to-spec` to establish. Go into that depth here only when a decision or the sizing depends on it.

## Sizing and splitting
Narrow the work until each ticket's intended outcome is the right size to specify. As a guide, a ticket should need about **one to four implementation specs** ([`implementation-specs.md`, *What a spec is*](../../docs/implementation-specs.md#what-a-spec-is)). Estimate it from the parts that could each be implemented and verified on their own: typically one per owning component or contract surface that changes, or per piece of behaviour with an outcome of its own. If the outcome would need substantially more, recommend splitting it.

This is a guideline, not a limit. Keep work together when its boundaries belong together: two surfaces that must change together, a part that couldn't be verified on its own, or a split that would leave the project broken in between. Don't split only because the work is large, and don't split a ticket into pieces too small to have an outcome of their own.

Two kinds of division are easy to confuse:

- **Splitting the scope** is yours. A ticket, or a broad idea such as "tighten module boundaries", contains several outcomes that can be agreed independently, or that depend on different things. Each becomes a ticket of its own.
- **Dividing the implementation** of one agreed outcome into specs is `explore-to-spec`'s. If you see how it might divide, record it as a note for specification, without deciding it.

To split, recommend the tickets: each one's outcome, how it serves the goal, and its dependencies, including which of them need only a decision. Say which one to explore first. The user decides, and then you change the roadmap (see [*Changing the roadmap*](#changing-the-roadmap)). When the user only wants a broad idea mapped into tickets, that division is the whole result: the tickets are left to be explored later.

## The briefing and the agenda
Open with a short briefing:

- what the work is for, and where it fits;
- what is established, and how you know;
- what doesn't hold: wrong claims, failed assumptions, inconsistencies;
- whether the work looks the right size, or should be split, and how;
- **the agenda:** the decisions that need the user, in the order they should be taken (a decision that others depend on comes first); what you will settle by investigation instead; and what you propose to leave to specification and implementation, and within which boundaries, so the user can object early.

The agenda is a list in the conversation, not a document. It keeps the discussion bounded, because the user can see how much is left. Show it again whenever it changes: when a question is added, dropped, moved to another ticket, deferred, or answered by investigation.

## Working through decisions
Take each decision that carries weight on its own. Give:

- the context the user needs to judge it, in a few sentences, with how each fact is known;
- the options that are genuinely viable;
- what follows from each: what it makes easy, what it rules out, what it costs;
- your recommendation, and why.

End the message with the question, and wait for the answer. For example:

> **Decision 2 of 4: the page size of an exported PDF.** Reports are laid out to the screen's width today (read in `render/layout.rs`), and nothing in the export contract mentions paper.
>
> - **Always A4.** Simplest, and no contract changes. US users print on A4 and get wider margins.
> - **A user setting.** Matches local paper, but adds a field to the preferences contract that the frontend must show.
>
> I recommend A4 for now. Nobody has asked for Letter, and a setting can be added later without breaking existing exports.
>
> A4 only, or a setting now?

Decisions that are small, independent of the rest and have a clear recommendation can go together in one message: a line or two each, with your recommendation, asking the user to accept them or pick out any to discuss. This keeps the exploration from turning into an interrogation. Never group a decision that changes a contract, or that others depend on.

Auto Mode encourages working on without stopping for questions, but this skill depends on them, so don't decide on the user's behalf and don't continue on an assumption. Ask in prose. Use the `AskUserQuestion` tool only for a crisp choice between options that need no explanation.

- **Ask only what is the user's to decide:** what the work should achieve, its scope, its behaviour, its contracts, its trade-offs, and the approach where it matters. Not what investigation can establish, and not what the project's conventions already settle.
- **Keep the kinds of statement apart** in everything you say: what is established and how you know, what you recommend, what is agreed, and what is still open.
- **Record each decision as soon as it's agreed,** with its reason, in the ticket's exploration document and before taking the next one, as [*Recording an exploration as it goes*](references/changing-a-roadmap.md#recording-an-exploration-as-it-goes) describes, which also covers an idea with no ticket yet. The first one creates the document. Tell the user where it was recorded, and quote the wording when it changes a contract.
- **Reopen a decision before discussing a new answer,** as [*Reopening a decision*](references/changing-a-roadmap.md#reopening-a-decision) describes. Otherwise an interrupted session leaves a decision marked **Agreed** that no longer is, and other tickets go on relying on it. Only that decision is withdrawn.
- **When the user takes your recommendations for the rest,** treat them as agreed, record them as above, and say which ones you took. That never authorises deleting a ticket, which needs an explicit request of its own.
- **A question that belongs elsewhere goes elsewhere:** to another ticket, or to the ideas document if nobody is committing to it. Tell the user where it went.
- **A decision that can't be settled yet,** but that the work depends on, can be deferred by agreement to a decision ticket of its own. Propose it, with the decision dependency it creates, and add it once the user agrees.

## Changing the roadmap
You own the roadmap's structure and the exploration statuses. Make each change only once the user has agreed to it, and follow [references/changing-a-roadmap.md](references/changing-a-roadmap.md) for how. How an entry is written is in [`roadmaps.md`, *Writing a ticket entry*](../../docs/roadmaps.md#writing-a-ticket-entry).

- **add** tickets, from a broad idea or an entry in the ideas document;
- **decompose, split, merge, reorder or move** tickets;
- **delete** a ticket, only as the [roadmaps rule](../../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder) allows;
- **rewrite** a ticket's entry as understanding changes: its *Why*, its references and its open decisions;
- **dependencies:** propose each one you find, saying whether it needs the other ticket's work or only a decision, and which decision, and record it once agreed: *Depends on*, *Needs* and *Needed by* across roadmaps, or **Blocked by** for a blocker that isn't a ticket;
- **decisions between tickets:** transfer one to the ticket that will build it, when its own ticket is divided, deleted or completed, or is Blocked while another needs the decision;
- **statuses:** Not started to Opened once the exploration records something; to Blocked when an unresolved dependency or a named blocker appears, always with its reason, and back when it's resolved; Ready to Opened when the user reopens the intent of a Ready ticket; a decision ticket or a parent to Needs docs when it's due.

## Reaching agreement
When a ticket's agenda is empty and its outcome is the right size, take these steps in order.

1. **Complete the exploration document,** `docs/implementation-spec/<id>/<id>.explore.md`, as [`exploration-documents.md`](../../docs/exploration-documents.md#its-sections) describes. The decisions are already there; add the purpose, scope, behaviour, facts and whatever else the work needs. It records the intended outcome so that it stands without the conversation: `explore-to-spec` builds on it, and so does any later session. Write it in proportion: a small change takes a few lines. Keep it marked as not agreed until the user approves it.
2. **Check that it adds up.** The decisions must form one coherent direction, not merely a list of answered questions. Check it against the project's critical reminders and contracts. Then check it as `explore-to-spec` will: could someone tell done from not done, is the behaviour clear in every case the work touches, is every contract change named and covered by a decision, is every decision it relies on from another ticket named and available, and is it clear what stays unchanged? None of its own decisions may still be **Proposed** or **Open**. A question of intent that `explore-to-spec` would have to send back is cheaper to settle now.
3. **Give your own judgement.** Say plainly whether you consider the problem understood, the outcome sound and the ticket the right size, and if not, what is missing. Don't agree to be agreeable.
4. **Ask the user to approve the document as written.** Link it, and summarise it in a few sentences, so that the approval is to its substance. If the user changes it, update the document. A change that reopens a decision goes back on the agenda. Once the user approves it, remove the not-agreed marker. From then on the document is the authoritative record of the ticket's agreed intent, and it changes only through `/explore`, with the user's approval. The exceptions are in the [roadmaps rule](../../rules/roadmaps-and-specs.md#the-exploration-document), the items `explore-to-spec` returns among them (see [*Resolving returned items*](#resolving-returned-items)).

## Handing over
When the user approves the exploration document of an implementation ticket and the ticket is Opened, invoke the `explore-to-spec` skill yourself, straight away, with the Skill tool, passing the ticket ids. Don't wait for the user to ask for it, and don't start writing specs yourself.

If the ticket isn't Opened, don't hand over. Say what has to happen before specification can start. For a Blocked ticket, that is which dependency or blocker it waits for, and what would resolve it. When an `/explore` session later finds the last blocker resolved, it checks the agreed decisions, moves the ticket back to Opened ([*Unblocking a ticket*](references/changing-a-roadmap.md#unblocking-a-ticket)) and hands over then.

`explore-to-spec` runs in this conversation, so the user doesn't need to repeat anything. It works from the approved exploration document. When specification meets something it doesn't own, it appends an item to the document's *Returned from specification* section and returns here, leaving the ticket's status as it is. That might be a question of intent or scope, a fact that no longer holds, a missing dependency or blocker, or a scope that should be split. In a later session, it asks the user to run `/explore <id>` instead. Appending the item is its only change to the document.

### Resolving returned items
Each item in *Returned from specification* joins the agenda. An item says what stopped specification and what needs resolving, not the answer: investigate it yourself, and settle it as you would any other decision. Then:

- agree the change to the document with the user. If it takes more than one step to settle, reopen the decision it concerns first;
- update the exploration document and, where needed, the roadmap, including any status change that a dependency or blocker brings, and check the tickets that rely on a decision that changed;
- remove the item. If the document was marked as not agreed on the way, ask the user to approve it again.

Once no item is left and the ticket is Opened, hand back to `explore-to-spec`. It checks the specs already written against the change before carrying on. If the ticket is now Blocked, say what it waits for, as above.

## Decision tickets
A decision ticket's outcome is its decisions, which other tickets build. No specs and no `explore-to-spec` follow.

- **Before asking for approval,** check that each decision answers what the tickets that refer to it need, and that each one names the ticket that builds it. If no ticket does, propose adding one. Otherwise the decision ticket would stay Opened with nothing to finish it.
- **After approval it stays Opened,** and its decisions stay available, until everything it decided is built. Its document is kept that long, because the tickets that build it work from it.
- **Then it moves to Needs docs.** When nothing in it needs building, that is straight after approval: a decision to leave something as it is, for example, or one about scope or order, which you record in the roadmap itself. `write-doc` documents and completes it, as with any ticket.

## Work that isn't pursued
- **An idea that is kept** goes to, or stays in, the ideas document.
- **Work that isn't wanted:** if it has a ticket, say that it can be deleted, and delete it when the user explicitly asks, as [references/changing-a-roadmap.md](references/changing-a-roadmap.md#changing-a-roadmap) describes. Where the reasoning has lasting value, record it with the decision it concerns.

## Saving the state
The agreed decisions and the agreed roadmap changes are written as the exploration goes. The rest lives in the conversation until it is saved. When the user pauses, stops, or asks to save progress before the outcome is agreed, add what a fresh session needs to resume without repeating the discussion:

- the established facts, with their sources;
- the decisions not agreed yet, marked **Proposed** or **Open**, with their options and your recommendations;
- any proposed roadmap change the user hasn't agreed to yet.

Write them to the ticket's exploration document, which stays marked as not agreed. Write the current state, not the discussion.

Then end with a short message: what is agreed, what is open, what changed in the roadmap, where it is recorded, and how to resume (`/explore <id>`).
