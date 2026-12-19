---
paths:
  - "**/roadmap.md"
  - "**/roadmap-*.md"
  - "**/docs/implementation-spec/**"
---

# Roadmaps and implementation specs

These constraints hold whenever a roadmap, or a ticket's exploration document or spec, is read or changed, whatever the task: exploring, specifying, implementing, completing, or a small edit.

**Read the conventions before changing one of these documents, or acting on a ticket's status.** They aren't loaded automatically:

- [`.claude/docs/roadmaps.md`](../docs/roadmaps.md): what a roadmap owns, tickets, ids, statuses and transitions, when a ticket is Ready, dependencies, when a decision is available, completing a ticket, and the format;
- [`.claude/docs/exploration-documents.md`](../docs/exploration-documents.md): a ticket's exploration document, `<id>.explore.md`, its decisions and their states, and a parent's document;
- [`.claude/docs/implementation-specs.md`](../docs/implementation-specs.md): a ticket's specs, `<id>.spec-a.md` and so on.

**A project's `CLAUDE.md` can state exceptions to these conventions,** including what its statuses mean, how completed work is recognised, and whether Done tickets stay on the roadmap. Check it before acting on a ticket. Its exceptions apply in the convention documents and workflow skills too.

The general constraints for documentation are in `documentation.md`, beside this file.

## Ready
- **Never mark a ticket Ready unless every condition holds** in [`roadmaps.md`, *When a ticket is Ready*](../docs/roadmaps.md#when-a-ticket-is-ready), the user's explicit approval of the exploration document and the specs among them. An answer the user hasn't given isn't approval.
- **Ready is approval for implementation, not an instruction to start.** Implementation begins only when the user asks for it.
- **The specs are the approved plan.** No other plan is written or approved before implementing.

## Relying on another ticket's decision
- **Rely on a decision only when it is available:** it is marked **Agreed** in its exploration document, and its ticket isn't Blocked ([`roadmaps.md`, *When a decision is available*](../docs/roadmaps.md#when-a-decision-is-available)). A decision without a state isn't agreed.
- **Name each decision relied on.** A reference that names none never resolves a dependency.

## Who changes a ticket
Each change belongs to one workflow. Any other workflow that finds a change due reports it instead of making it.

| Workflow | Owns |
|---|---|
| `/explore` | Starting a roadmap, with the user's agreement. Managing it: creating, editing, splitting, merging, reordering and moving tickets, their scope, dependencies and blockers, and [deleting eligible tickets](#deleting-a-ticket-or-its-folder). Decisions, and transferring them between tickets. The exploration statuses: to Opened, to and from Blocked, and Ready back to Opened when intent is reopened. Moving decision tickets and parents to Needs docs |
| `explore-to-spec` | A ticket's specs with their **Spec:** links, and Opened → Ready |
| Implementation | Implementing a Ready ticket, and Ready → Needs docs |
| `write-doc` | Updating the documentation and completing tickets: deleting a ticket's folder with its **Spec:** line, then Needs docs → Done. Its only status change is Needs docs → Done. It changes nothing else about the roadmap's structure or dependencies |

`write-doc` also adds the ticket for a mismatch between the code and a document, if the mismatch isn't resolved immediately. It creates no other tickets.

## Completing a ticket
`write-doc` completes a ticket in Needs docs, in this order: it makes the documentation current, deletes the ticket's folder and its **Spec:** line, and changes the status to Done. If the folder can't be deleted yet, the ticket stays in Needs docs.

- **Never mark a ticket Done** while its documentation is incomplete, its folder exists, or it has a child that isn't Done.
- **A Done ticket stays on the roadmap** as a completed record. It isn't deleted, split, merged or reopened; further work gets a new ticket.

How completion works is in [`roadmaps.md`, *Completing a ticket*](../docs/roadmaps.md#completing-a-ticket).

## Deleting a ticket or its folder
**Deleting a ticket** discards unfinished work: its row, its entry and its folder. **Completing a ticket** keeps its row and entry, and deletes only its folder.

| Status | The ticket | Its folder |
|---|---|---|
| Not started, Opened, Ready, Blocked | `/explore` only, when the user explicitly asks to delete it | Deleted with the ticket |
| Needs docs | Never deleted | `write-doc` only, when completing it |
| Done | Never deleted | Already gone |

- **`/explore` refuses to delete a ticket in Needs docs, or its folder, even when explicitly asked.** It explains this and directs the user to `write-doc`. It never changes the status, splits the ticket or merges it away to get around this.
- **An explicit request names the ticket and its deletion.** Accepting recommendations in general isn't one.
- **A parent or feature with a child in Needs docs or Done isn't deleted.** Its other children can be.
- **No workflow deletes a folder that contains uncommitted changes, for any reason.** `git status --porcelain --ignored -- <folder>` must print nothing for the existing folder. Otherwise keep the folder and the ticket as they are, and tell the user what is uncommitted. Never commit it yourself.
- **No folder is deleted while an unfinished ticket relies on anything that exists only there.** Unfinished means any status except Done.

## The exploration document
`/explore` writes it, and records a decision as **Agreed** only when the user has agreed it. Once the user has approved the document, it changes only through `/explore`, with the user's approval. There are two exceptions, and neither changes anything else in the document:

- **`explore-to-spec`** appends an item to the *Returned from specification* section when it meets a question or blocker it doesn't own. `/explore` resolves each item, updates the document and removes the item.
- **`write-doc`** points a link at the new place when what it links to has moved.

## Ids
Never give a ticket's id to other work, even once the id is retired, and never change it. Before assigning an id, check that it's unused: search the project's files and run `git log --all -S'<id>'`.

## Undecided points
A convention document lists what isn't decided yet under *Open points*, if it has any. When the work reaches one of them, ask the user; don't settle it yourself.

## Working from a Ready ticket
This section is implementation's procedure as well as its constraints, because no implementation skill exists yet. It moves there once one does.

- **Implement only when the user asks.** Work from the specs, which are the approved implementation plan, in their order, with the exploration document, the parent's exploration document if there is one, the documents they link and the code. A spec can be implemented in a session of its own once the specs before it are done. Don't write another plan for approval. The conversation that produced the specs isn't needed, and its absence is no reason to explore the ticket again.
- **Check before starting** that the ticket is Ready, that nothing blocks it, that the decisions it relies on from other tickets are still available, and that the spec's starting point still holds. If something has changed that affects intent, stop and report it: the ticket returns to Opened.
- **Make the choices the handover leaves to you,** within its boundaries. A question of intent that the handover doesn't answer is the user's: ask rather than guess.
- **Once every spec is implemented and the checks pass,** implementation moves the ticket to Needs docs. It doesn't delete the specs or the exploration document, because the documentation is written from them (see [*Completing a ticket*](#completing-a-ticket)).
