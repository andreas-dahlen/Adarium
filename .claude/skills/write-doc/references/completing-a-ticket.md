# Completing a ticket

How `write-doc` completes an implemented ticket: it makes the documentation current, deletes the ticket's folder, and marks the ticket Done. The ticket stays on the roadmap as a completed record. The dependencies on it, its dependants' statuses, transferring its unbuilt decisions, and moving its parent to Needs docs are `/explore`'s ([*After a ticket is implemented*](../../explore/references/changing-a-roadmap.md#after-a-ticket-is-implemented)). Don't assume that `/explore` has done its part: check. The conditions are in [`.claude/docs/roadmaps.md`, *Completing a ticket*](../../../docs/roadmaps.md#completing-a-ticket), and in the rule on [deleting a ticket or its folder](../../../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder).

Completing a ticket means *considering* whether the documentation should change. It doesn't require documenting every implementation (see [*What deserves documenting*](../../../docs/project-documentation.md#what-deserves-documenting)).

The ticket must be in Needs docs. That means its work exists: an implementation ticket is implemented, and what a decision ticket decided is built or needed no building. If it isn't there yet, say so and stop.

## 1. Make the documents current
Work from three sources, each for what it can tell you:

- **The code,** for what is true. Document what was built, not what was agreed.
- **The exploration document,** for the reasons, the constraints, and the rejected approaches that someone would otherwise propose again. A ticket that builds another ticket's decision finds them in that ticket's document.
- **The specs,** for the decisions settled during specification, and for their *On completion* sections, which name the documents to update and any decision the ticket doesn't build.

Then:

1. **Consider the outcome.** Does it leave lasting knowledge someone maintaining or extending the project needs: behaviour, a contract, a decision and its reasons, a constraint?
2. **If it does, write it in the authoritative document that owns the subject,** preferring an existing one, as current behaviour. Where it helps, write the ticket's id visibly beside the outcome, so that a search for the id leads there.
3. **If the code departs from an agreed decision,** report it: what was agreed, what was built, and where. Ask which is intended before documenting either. This is a mismatch like any other ([*Recording a mismatch*](../SKILL.md#recording-a-mismatch)).
4. **Leave out what isn't built.** A decision that the ticket didn't build doesn't go into an authoritative document.

If nothing deserves documenting, go on to the next step. Don't invent a documentation entry to give the ticket somewhere to point.

## 2. Check what still relies on the folder
Search the project's roadmaps and `docs/implementation-spec/` folders for the ticket's id. For each unfinished ticket that refers to this one:

- **What it relies on is documented now,** or is in the roadmap as scope or order: point its link there.
- **What it relies on isn't built:** the decision has to be transferred first, which is `/explore`'s ([*Transferring a decision*](../../explore/references/changing-a-roadmap.md#transferring-a-decision)).
- **It names no decision:** nobody can tell what would be lost. `/explore` has to settle what it needs.

Also look for decisions in the exploration document that aren't built and that no ticket refers to. Report them: they may need a ticket or an idea, which the user decides in `/explore`.

In another ticket's approved exploration document, you may change where a link points, and nothing else.

## 3. Delete the folder
Delete `docs/implementation-spec/<id>/`, exploration document and specs together, and the ticket's **Spec:** line, only when all of these hold:

- every spec is implemented;
- the documentation is complete, and the reasoning worth keeping is in it;
- step 2 left nothing that relies on the folder, and no unbuilt decision that is still undecided;
- the folder has no uncommitted changes, checked as [the rule](../../../rules/roadmaps-and-specs.md#deleting-a-ticket-or-its-folder) says.

Otherwise keep the whole folder, leave the ticket in Needs docs, and say what it waits for. When the folder has uncommitted changes, list them and stop: the user commits them. This can happen right after `/explore` has transferred a decision out of the folder.

## 4. Mark the ticket Done
Once the folder is gone, change the ticket's status from Needs docs to Done. A ticket in Needs docs that has no folder gets the same checks of its documentation first. A parent becomes Done only once every child is Done. Leave the row and the entry where they are, and point the entry's references at the documentation.

Then report what is left for `/explore`, because you change no other status and no dependency: decisions to transfer, dependencies that still list the ticket, and a parent or a decision ticket that may now be due to move to Needs docs.

## Example
Two steps of one feature. `2.b` needs `2.a`'s implementation, and one decision of `ab-4q9d`, a decision ticket about page layout:

> | Label | Step | Id | Status | Depends on |
> |---|---|---|---|---|
> | 2.a | CSV export | ab-7m2x-a | Needs docs | none |
> | 2.b | PDF export | ab-7m2x-b | Blocked | ab-7m2x-a, ab-4q9d (decision) |

CSV export is implemented. Its exploration document holds this decision:

> ### Value formatting
> **Agreed.** Values are exported unformatted, and dates use ISO 8601, so spreadsheets can sort them. Rejected: the formatting shown on screen, because it turns numbers into text.

The outcome deserves documenting, because other people will build on the format. The code does what was agreed, so it goes to the specification with its reason, and with the id beside it:

> **CSV export** (`ab-7m2x-a`). A report can be exported as CSV. Columns follow the order on screen. Values are unformatted, and dates use ISO 8601, so spreadsheets can sort them; the formatting shown on screen would turn numbers into text.

`2.b` waits for this ticket's implementation but relies on none of its decisions, so nothing needs the folder any more. Its contents are committed, so it is deleted, with the **Spec:** line, and `2.a` becomes Done. What is left is reported: `2.b`'s dependency on `ab-7m2x-a` is due to be removed. `2.b` stays Blocked by `ab-4q9d`.

Had the document also held a decision about page headers in every export, which only the PDF export will build, the folder would have stayed, and `2.a` in Needs docs, until `/explore` had moved that decision to `ab-7m2x-b`.

Not every ticket leaves something to document. When "Upgrade the test runner (`ab-3h8n`)" is done and the commands to run the tests haven't changed, its folder is deleted and the ticket becomes Done. Adding a sentence to record that the upgrade happened would only give the id somewhere to point.
