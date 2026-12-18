---
name: explore
description: "Take an idea, a roadmap ticket or the backlog to implementation-ready work by investigating it and working through its decisions with the user: challenging assumptions, decomposing work that is too broad, keeping implementation specs as it goes, and checking that a fresh context could implement the result."
disable-model-invocation: true
argument-hint: "[ticket id | idea | backlog]"
---

# Exploring work until it is Ready

This skill takes work from an idea or a roadmap ticket to **Ready**: understood, decided, divided into units that can each be implemented and verified on their own, and handed over so that a fresh context could implement it. You investigate and recommend; the user makes the decisions; nothing becomes Ready unless both of you agree and the handover would stand on its own.

**What you own:** the process. What to investigate, what to ask and in what order, when to propose decomposing, when the work is ready, and the conversation throughout.

**What `project-docs` owns:** everything written, and how it is read. Where information goes, the format of tickets and specs, ids, statuses and dependencies, the conditions for Ready, and the lifecycle of tickets and their documents. Load the `project-docs` skill as soon as you know which project the work is in, before you read its roadmap: you need its rules to interpret statuses, dependencies and lifecycles, not only to write. Follow it and the references it points to. Don't work from a remembered version of its rules: when you're unsure what something means, should look like or where it goes, read the reference.

**What you don't do:** implement anything, even once the work is Ready. Ready is approval to implement, not an instruction to start: implementation begins only when the user asks for it. Don't start subagents; do the investigation yourself.

## Finding the work
Identify the project, read its `CLAUDE.md`, and load `project-docs`. The `CLAUDE.md` documentation map says where the roadmap, the specs and the authoritative documents are, and its rules constrain every direction you propose. Then `$ARGUMENTS` says where to start:

- **One or more ticket ids:** find each ticket in the project's roadmaps. Read its entry, its parent's entry if it has one, and its documents in `docs/implementation-specs/` (its own spec and its parent's shared context), if they exist. If the ticket is Opened, or Blocked with recorded state, resume from what is recorded rather than starting over. A Blocked ticket can be investigated and prepared in full; it just can't move to its next status until it is unblocked.
- **An idea in words:** first check whether a ticket or an idea in the ideas document already covers it, and continue from that if so. Otherwise, once the idea is understood, the user decides whether it becomes a ticket, an idea or nothing.
- **`backlog`, or nothing:** read the roadmap and propose which tickets to explore next and in what order, with a reason for each. The user chooses.

If the roadmap still uses the earlier status model, follow `project-docs`, *Roadmaps written before these conventions*: its status values, its tickets and its working documents stay as they are, and readiness is marked there without changing a status. Don't ask the user how to translate between the two models.

## Investigating before asking
Establish the facts yourself, from the ticket's references, the authoritative documents and the code, and by running things where reading isn't enough. Never ask the user something you can find out.

- **Verify, don't trust.** Check what the ticket and its documents claim against the code. Where the code, a document or the ticket disagree, report the mismatch and ask which is intended; don't pick a side.
- **Challenge the work itself:** is the problem real, is the intended outcome the right one, does an assumption fail, is part of it already done, does a constraint rule out the obvious approach?
- **Know how you know.** For every fact, keep track of whether you read it in the code, observed it by running something, or found it in a document, so it can be written down with its source.
- **Investigate in proportion:** as far as the decisions and the handover need. Early, broad questions rarely need the module boundaries in depth; the handover always does, so investigate them once the direction is clear enough to know which ones matter.

## The briefing and the agenda
Open with a short briefing:

- what the work is for, and where it fits;
- what is established, and how you know;
- what doesn't hold: wrong claims, failed assumptions, inconsistencies;
- **the agenda:** the decisions that need the user, in the order they should be taken (a decision that others depend on comes first), and what you will settle by investigation instead.

The agenda is a list in the conversation, not a document. It is what keeps the discussion bounded: the user can see how much is left. Show it again whenever it changes: when a question is added, dropped, moved to another ticket or answered by investigation.

## Working through decisions
Take one decision at a time. For each:

- the context the user needs to judge it, in a few sentences;
- the options that are genuinely viable;
- your recommendation, and why;
- what follows from each option: what it makes easy, what it rules out, what it costs.

End the message with the question, and wait for the answer. Auto Mode encourages working on without stopping for questions; this skill depends on them, so don't decide on the user's behalf and don't continue on an assumption. Ask in prose; use the `AskUserQuestion` tool only for a crisp choice between options that need no explanation.

- **Ask only what is the user's to decide:** what the work should achieve, its scope, behaviour, contracts, trade-offs, and the approach where it matters. Not what investigation can establish, and not what the project's conventions already settle.
- **Keep the kinds of statement apart** in everything you say: what is established and how, what you recommend, what is agreed, and what is still open.
- **When the user takes your recommendations for the rest,** record them as agreed and say which ones you took.
- **A question that belongs elsewhere** goes elsewhere: to another ticket, or to the ideas document if nobody is committing to it. Tell the user where it went.

## Recording as you go
Record each result when it is reached, so the session can stop at any point and a fresh session can resume from what is written. Through `project-docs`:

- **A decision with lasting meaning** (behaviour, a contract, architecture) is recorded in its authoritative document as **Planned** as soon as it is agreed. The exception is the decision of a Blocked decision ticket: its agreed answer waits in the ticket's own document until the ticket is unblocked.
- **Implementation-local decisions, the facts the implementation relies on and the open decisions** go to the ticket's spec, once the ticket needs one; `project-docs` says when it does. Context several children share goes to the parent's shared context.
- **An agreed decomposition** goes to the roadmap straight away.
- **The ticket's status** changes as `project-docs` defines: Opened once its exploration has recorded state, except that a Blocked ticket stays Blocked, and a roadmap not yet migrated keeps its status values.

Write the current state, not the discussion: no transcript, no history, and no rejected alternative unless `project-docs` allows it.

## Decomposing
Propose decomposing when the evidence shows that the work divides:

- its decisions don't depend on each other;
- parts of it can be implemented and verified separately;
- its parts have different owning components;
- its parts depend on different things.

Keep parts together when a documented constraint couples them, for example two surfaces that must change together, or when a part couldn't be verified on its own. Don't decompose only because the work is large. A decision that has to precede the implementation, and that other work depends on, can become a decision ticket of its own.

Present the proposed division: each child's outcome, how it serves the parent's goal, and its dependencies, including which of them need only a decision. The user decides. Then record it as `project-docs` describes for decomposing a ticket.

## Reaching Ready
When the agenda of an implementation ticket is empty, take these steps in order.

1. **Synthesise.** Turn the agreed answers into one implementation direction. Complete the spec, or, if the ticket doesn't need one, confirm that the ticket and the documents it links carry the whole direction. Answering every question isn't enough: the answers must add up to work that can be carried out. Check the direction against the project's critical reminders and contracts.
2. **Simulate a fresh context.** Reread only what the handover consists of: the ticket, its spec, its parent's shared context, the sections of the authoritative documents they link, and the code they point to. Deliberately set aside everything else from this conversation. List every point where an implementing context would have to guess what was intended, or make a decision that is the user's: about the behaviour in a case, the scope, what must stay unchanged, a contract, significant architecture, how the work is verified or what counts as done. Resolve each point: write the answer into the handover, or put it to the user as a question. Technical choices within the boundaries the handover sets, and facts the implementer can readily find in the code, are the implementation's: leave them open. The aim is a handover with no open intent, not an exhaustive plan. Report what you found. Be honest about what this is: you did the exploration, so you aren't a fresh context. The simulation narrows the gaps; it doesn't prove there are none.
3. **Give your own judgement.** Say plainly whether you consider the investigation, the decisions and the direction complete enough, and if not, what is missing. Your agreement is one of the conditions for Ready, so don't give it to be agreeable.
4. **Ask the user to agree.** Summarise the direction in a few sentences, so that the agreement is to its substance, and ask whether it is right and the work sufficiently understood.

When the user agrees, check the other conditions in `project-docs` (*When a ticket is Ready*), then mark the ticket Ready, or, in a roadmap not yet migrated, add the readiness marker `project-docs` describes. If a dependency is still unresolved, the ticket stays Blocked with its handover agreed; say what it is waiting for. When it is unblocked it returns to Opened, and the Ready conditions are checked again against the starting point as it is then.

A decision ticket ends differently: its outcome is the decision, recorded as **Planned** in its authoritative document. It never becomes Ready, and while it is Blocked its decision can be prepared but not recorded. Before closing it, show the user the recorded wording, and check that it answers what each of its dependants needs from it. Then complete the ticket as `project-docs` describes.

## Ending a session
End every session, whether or not anything became Ready, with a handover message:

- what is Ready, and its spec if it has one;
- what is still Opened or Blocked, with what remains open or what blocks it;
- what was recorded where: the **Planned** notes, the specs, the roadmap changes;
- for Ready work, the user's options: implement it now in this context, or later in a fresh session that starts from the ticket id, for example "Implement `dp-c2mg5-e`".

If the session has to stop early, record what has been agreed before you stop.
