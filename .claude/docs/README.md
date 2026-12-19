# Shared docs

These documents hold the concepts, definitions, conventions and ways of working that projects in `~/dev` share, and explain them. Today they cover documentation: the types of document a project keeps, what each is for, what it owns, how it is structured, and what belongs where. A project's own documentation lives in that project, usually under its `docs/`. What is here describes how things work across projects, not any one project's content.

## Where a piece of guidance belongs
Shared guidance has four parts:

- **The root [`CLAUDE.md`](../../CLAUDE.md)** gives orientation, precedence and the defaults every session needs. It is always loaded.
- **Rules,** in `.claude/rules/`, are the constraints: what Claude may, must or must never do, whichever task is running. A rule without `paths` is always loaded. One with `paths` loads once a matching file is read or written.
- **Docs,** here, say what things are and mean. Nothing loads them automatically: rules, skills and `CLAUDE.md` files point to them where they apply.
- **Skills,** in `.claude/skills/`, are the procedures: how Claude carries out a piece of work, such as writing documentation (`write-doc`), exploring work (`/explore`) or specifying it (`explore-to-spec`).

To place a piece of guidance, ask in order:

1. **Is it true of only one project?** It belongs in that project's own guidance.
2. **Is it the steps of a task, or a limit that matters only during that task?** It belongs in the skill.
3. **Is it a definition, a convention or an explanation?** It belongs in a document here.
4. **Must it hold whichever task is running?** It is a rule. Write it so that it can be followed safely from its own text, even when the documents it links to haven't been read.
5. **Could that rule be broken before a matching file is opened?** Then it must always be loaded: put it in the root `CLAUDE.md`, or in a rule without `paths`.

For example, what Ready means is a definition, in `roadmaps.md`. That a ticket is never marked Ready early is a rule. How a ticket gets to Ready is a procedure, in `explore-to-spec`.

## The documents
The last three apply only to projects that use the optional roadmap and ticket workflow ([`roadmaps.md`, *When a project uses this workflow*](roadmaps.md#when-a-project-uses-this-workflow)).

| Document | Owns |
|---|---|
| [`project-documentation.md`](project-documentation.md) | The roles of a project's documents, the kinds of statement and where each belongs, choosing a home, avoiding duplication, what deserves documenting, authoritative, ideas and working documents, and how documents are written |
| [`claude-md.md`](claude-md.md) | What a project's `CLAUDE.md` holds and what goes elsewhere |
| [`roadmaps.md`](roadmaps.md) | When a project uses the workflow, what a roadmap owns, tickets and parents, permanent ids, a ticket's folder of documents, statuses, when a ticket is Ready, dependencies, when a decision is available and how tickets refer to it, completing a ticket, the roadmap's format and its entries, and several roadmaps |
| [`exploration-documents.md`](exploration-documents.md) | A ticket's exploration document, `<id>.explore.md`: what it records, how each decision is identified and its state shown, its sections, a parent's document, and its lifecycle |
| [`implementation-specs.md`](implementation-specs.md) | A ticket's implementation specs: what they hold, their sections and their lifecycle |

A ticket's documents live in its own folder in the project's `docs/implementation-spec/<id>/`.

## Migration
*Transitional: remove this section, and the note at the top of each document, once the migration is verified.*

Every convention has moved here, and each document is now the authoritative home of its topic. What is left to verify is that a fresh session reads these documents when its work needs them.

| Document | Its content came from |
|---|---|
| `project-documentation.md` | The `write-doc` skill; the kinds of statement from the rule `documentation.md`; two examples from `write-doc`'s `examples.md` |
| `claude-md.md` | `write-doc`'s reference `claude-md.md`, now removed |
| `roadmaps.md` | The rule `roadmaps-and-specs.md`; *Writing a ticket entry* from `write-doc`'s reference `roadmaps.md` |
| `exploration-documents.md`, `implementation-specs.md` | The rule `roadmaps-and-specs.md`; `write-doc`'s reference `implementation-specs.md`, now removed |

The hard constraints stayed in the two rules. The procedures for changing a roadmap moved from `write-doc` to `/explore`. Agreed decisions that aren't built yet were recorded as **Planned** notes in the authoritative documents before; they now belong in exploration documents. What isn't decided yet is listed under *Open points* in the documents that have any.
