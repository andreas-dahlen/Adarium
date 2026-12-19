---
name: explore-to-spec
description: "Turn an Opened ticket's approved exploration document (docs/implementation-spec/<id>/<id>.explore.md) into implementation specs and take the ticket from Opened to Ready. It investigates the implementation and settles what lies within the agreed outcome, divides the work into specs and writes them, returns anything outside its responsibilities to /explore through the exploration document's Returned from specification section, and asks the user to approve the specs. /explore invokes it once the user approves the exploration document. Also use it when the user asks to write or resume the specs for an explored ticket. Not for questions of intent, scope, dependencies or ticket status: those belong in /explore."
argument-hint: "[ticket id …]"
---

# From an agreed exploration to implementation-ready work

This skill takes an Opened ticket whose intended outcome the user has approved in its exploration document, and writes specs from which an AI without prior conversation context could implement it, using the specs, the project's documentation and the code, without asking what was meant. You investigate the implementation yourself and settle what lies within the agreed outcome. What doesn't, you return to `/explore`, rather than deciding it or working around it.

**What you own:**

- the ticket's specs: investigating the implementation, settling its details within the agreed outcome, dividing the work into specs, and writing them;
- the **Spec:** links to them;
- moving the ticket from Opened to Ready, once the user approves the specs.

**What you don't own:**

- **The agreed intent.** The exploration document is its authoritative record. Your only change to it is appending to its *Returned from specification* section (see [*Returning work to `/explore`*](#returning-work-to-explore)).
- **The roadmap:** tickets, scope, dependencies and blockers, and every status change except Opened to Ready. These are `/explore`'s.
- **Decision tickets.** They get no specs, because other tickets build what they decide. They are `/explore`'s.
- **Implementing anything.** Ready is approval for implementation, not an instruction to start automatically, and implementation begins only when the user asks for it.

Don't start subagents; do the investigation yourself.

**Read what you write to** before you start:

- **The project's `CLAUDE.md`.** Where it states exceptions to the shared conventions, for example in what a ticket's statuses mean or how readiness is marked, they replace what this skill says, throughout.
- **The conventions,** which never load by themselves: [`implementation-specs.md`](../../docs/implementation-specs.md) (what a spec is and how it is written), [`roadmaps.md`](../../docs/roadmaps.md) (the ticket's folder, statuses, *When a ticket is Ready*, *When a decision is available*), and [`exploration-documents.md`](../../docs/exploration-documents.md) (decisions and their states).
- **The constraints:** the workspace rules `.claude/rules/roadmaps-and-specs.md` (who changes what, the Ready gate) and `.claude/rules/documentation.md`. They load when a matching file is opened with the Read tool; if they aren't in context, read them first.

## Starting and resuming
Find the ticket in the project's roadmaps, and check that you can work on it. If any of these fails, stop, say which one and why, and direct the user to `/explore <id>`, which owns what is needed next:

- **The project has a roadmap.** Without one there is no ticket to specify.
- **The ticket is Opened.** Not started, Blocked and Ready are `/explore`'s to deal with. Needs docs is `write-doc`'s: point the user there instead. A Done ticket has nothing to specify.
- **It's an implementation ticket,** not a decision ticket.
- **Its exploration document, `docs/implementation-spec/<id>/<id>.explore.md`, is approved:** it exists, it has no not-agreed marker, and no decision in it is **Proposed**, **Open** or without a state.
- **The exploration document's *Returned from specification* section has no items.** `/explore` removes an item once it's resolved, so any item there is still waiting.
- **Every decision it relies on from another ticket is named and available** ([`roadmaps.md`, *When a decision is available*](../../docs/roadmaps.md#when-a-decision-is-available)). One that isn't is a missing dependency, even if the roadmap lists none.

Then read what you build on:

- the exploration document, and what it links: the authoritative documents and the decisions of other tickets;
- the ticket's entry, its parent's entry, and the parent's exploration document if there is one;
- any specs already in the folder.

When `/explore` invoked you, the conversation behind it is also available, but the documents are what you build on, because they are what a later session will have.

**When specs already exist,** an earlier run paused, or `/explore` has since resolved a returned item and changed the exploration document. Don't assume they are complete or current. Check each against the exploration document as it stands now and against the code. Keep what still holds, revise what has changed, and go on from the first step that isn't done. A resolved item settles that item only: every condition for Ready is checked again in full.

Work through the steps below in proportion to the work. A small change with a single owner can pass through all of them in a few lines. Work that spans components needs each step in full.

## 1. Investigate the implementation
Investigate what the implementation involves, in the code: the modules, types, functions, callers and tests that change, the existing patterns to follow, and the project's rules that apply. The project's `CLAUDE.md` names its contracts, its critical reminders and its checks. Check that the facts the exploration document relies on still hold. Look as far as the specs need: a one-file change needs a look, while a change across components needs its boundaries understood.

Two sections of the exploration document are written for you:

- **Unresolved:** what exploration left to the specs or the implementation, and the boundaries each point must stay within. Settle each one within them.
- **Notes for specification:** what exploration noticed about how the work might divide. Use them where they help; they aren't decisions, and you aren't bound by them.

Sort every question you meet:

- **An implementation detail within the agreed outcome** is yours. Settle it by investigation and the project's rules and conventions, or leave it to the implementation within stated boundaries. This includes which component owns each change, where the project's rules settle it, and how the work is verified, from the checks its `CLAUDE.md` names.
- **A question for exploration** isn't yours, however obvious its answer looks. It is any question whose answer would assume intent, or that materially affects the intended behaviour, the scope, what users experience, a contract or significant architecture (such as ownership the project's rules leave open, or a new dependency), or that involves a trade-off the user should weigh. So is a fact the agreed outcome relies on that no longer holds, a missing dependency or blocker, such as a decision of another ticket that the work turns out to rely on but the ticket doesn't name, and a scope that should be split. See [*Returning work to `/explore`*](#returning-work-to-explore).

When you can't tell which kind a question is, treat it as a question for exploration.

## 2. Divide the work into specs
A ticket has at least one spec. Divide the work only where the evidence shows that it divides: parts that can be implemented and verified separately, parts with different owning components or contract surfaces, or a part that has to exist before another can be built. Keep parts together when a documented constraint couples them, or when the project would be left broken between them. Each spec has an outcome of its own within the ticket's, can be implemented and verified once the specs before it are done, and leaves the project building with its checks passing.

Name the specs in the order they're implemented, as [`implementation-specs.md`, *What a spec is*](../../docs/implementation-specs.md#what-a-spec-is) describes. Each spec's *Starting point* says which earlier specs it assumes are done. A dependency between specs that won't fit this order means a boundary is drawn in the wrong place: redraw it.

The division is yours, and the user sees it when approving the specs. It goes back to `/explore` when:

- it would change what users or other components experience between specs, such as an intermediate state that is visible;
- the work needs substantially more specs than that document's guide;
- a part has an outcome of its own that doesn't serve the ticket's;
- a part needs other tickets that the rest doesn't.

The last three suggest that the scope should be split, which is `/explore`'s decision.

## 3. Write the specs
Write each spec as [`implementation-specs.md`](../../docs/implementation-specs.md#its-sections) describes. Its first line links to the ticket, to the exploration document and, if there is one, to the parent's exploration document. Link to the decisions rather than restating them. In *On completion*, name the authoritative documents and sections to update, and any decision in the exploration document that the specs don't build: nothing else tells `write-doc` and `/explore` about them. Never rely on the conversation ("as discussed"): everything a spec needs is in it, or in what it links. Add the specs to the ticket's **Spec:** line, in order.

Each decision's status in a spec's *Decisions* section must be unambiguous:

- **A decision you settled,** with its reason. Until the user approves the specs, it is your proposal for the plan, not an agreed decision. It becomes agreed when the user approves the specs, which is why you name the ones that matter when you ask (see [*Reaching Ready*](#5-reaching-ready)).
- **Left to the implementation:** a choice the implementer makes, with the boundaries it must stay within, and a default only where the choice matters.
- **Proposed** or **Open:** an implementation decision you haven't settled yet. Nobody implements from it, and none remains at Ready.
- **A decision of the exploration document, or of another ticket's:** only a link to its heading and a sentence.

A question for exploration is never written into a spec as **Proposed** or **Open**: it goes back to `/explore`.

## 4. Check the specs
- **Simulate a fresh context.** For each spec, reread only what an implementer would have: the ticket, the exploration document, the spec and the specs before it, the sections of the authoritative documents they link, and the code they point to. Deliberately set aside everything else from this conversation. List every point where an implementer would have to ask, guess what was intended, or take a decision about behaviour, scope, what must stay unchanged, a contract, significant architecture or what counts as done. For each point:
  - write the answer into the spec when the exploration document, the documents it links or the code already settle it;
  - settle it yourself when it's an implementation detail within the agreed outcome;
  - otherwise, return it to `/explore`.

  Facts the implementer can readily find in the code, and choices left to the implementation within stated boundaries, can stay open. You aren't a fresh context: the simulation narrows the gaps, but it doesn't prove there are none.
- **Check coherence:**
  - each decision is in exactly one place, and the specs don't restate the exploration document;
  - every link between the ticket, the exploration document, the specs and other tickets' decisions resolves;
  - nothing in a spec contradicts or extends the agreed intent;
  - every contract change the work makes is covered by a decision in the approved exploration document. A missing one goes back to `/explore`;
  - every decision of another ticket that the specs rely on is named in the ticket's references and still available. One that isn't goes back to `/explore`;
  - no **Proposed** or **Open** decision remains.

## 5. Reaching Ready
The ticket is Ready only when every condition in [`roadmaps.md`, *When a ticket is Ready*](../../docs/roadmaps.md#when-a-ticket-is-ready), holds. Above all, the specs, with the documents they link and the code, must give an implementer everything needed to implement and verify the agreed outcome without asking further questions. The specs are the implementation plan: no other plan is written or approved.

Give your own judgement: say plainly whether each spec is complete, and if not, what is missing. Your agreement is one of the conditions for Ready, so don't give it to be agreeable. Then ask the user to approve the specs as the plan to implement, with:

- each spec, linked, with its outcome and its place in the order;
- the decisions you settled that the user would want to weigh in on, one line each with its reason, such as a choice between viable approaches, or a change to existing code that is broader than the outcome suggests;
- what is left to the implementation, and within which boundaries;
- what the fresh-context check found.

The approval covers what is written and listed, nothing else. If the user questions a decision you settled, discuss it and revise the spec. If the answer would change the intent, return it to `/explore`. Wait for an explicit answer, in Auto Mode too: an answer the user hasn't given isn't approval, and the ticket is never marked Ready on an assumption.

When the user approves, check that the ticket is still Opened and that every condition still holds. Then move it from Opened to Ready. If a condition no longer holds, for example because a dependency has appeared, don't mark it: return the point to `/explore`.

## Returning work to `/explore`
When a question or blocker outside your responsibilities stops specification, return it to `/explore`. This applies to every such blocker, not only to decisions the user must make.

1. **Don't assume an answer or work around it,** and don't narrow the scope to avoid it.
2. **Keep the work done so far.** Write out what is established in the specs it belongs to, and say plainly what is incomplete. Where a part waits for the returned item, say so and point to the item, rather than writing its question into the spec.
3. **Append an item to the exploration document's *Returned from specification* section,** at the end of the document, creating the section if it isn't there. Say:
   - what stopped specification, and which specs or parts wait for it;
   - which decision it questions, by its heading, if it questions one: other tickets don't rely on it until the item is resolved;
   - why it's outside your responsibilities;
   - what needs investigating or resolving.

   Keep it specific, but don't paste your investigation or prescribe an answer: `/explore` investigates for itself. For example:

   > - **What an exported PDF shows for a chart that fails to render** (waits: `ab-7m2x-b-b.spec-b.md`, *Behaviour by case*). The exploration document covers charts that render, but not this case. Leaving a placeholder, omitting the chart and failing the export each give the user a different document, so it's a question of behaviour, not implementation. Needs: which outcome is intended.

4. **Change nothing else.** Don't rewrite, remove or reconcile anything else in the exploration document, and don't mark it as not agreed: it stays approved. Leave the ticket's status as it is. Resolving the item, editing the exploration document, removing the item and any status change are `/explore`'s.
5. **Hand back.**
   - **If `/explore` ran in this conversation,** return to it: the item joins its agenda.
   - **Otherwise,** ask the user to run `/explore <id>`, and name the item. `/explore` runs only when the user types it.

Once `/explore` has resolved the item and the ticket is Opened, resume as [*Starting and resuming*](#starting-and-resuming) describes.

**If the session stops for another reason,** leave the specs written so far in the ticket's folder, with their unsettled decisions marked **Proposed** or **Open**. The ticket keeps its status, and the work resumes with `/explore-to-spec <id>`.

## Ending
End with a handover message:

- what is Ready, with its specs, the approved implementation plan;
- what isn't, and why: anything returned to `/explore`, and where it is recorded;
- what was written where;
- for Ready work, the user's options, since Ready isn't an instruction to start: implement it now in this context, or later in a fresh session that starts from the ticket id, for example "Implement `ab-7m2x-b-b`".
