# Project CLAUDE.md files

*Shared convention. Moved here from the `write-doc` skill; awaiting verification ([migration notes](README.md#migration)).*

A project's `CLAUDE.md` is the entry point and working agreement for that project. It is loaded in every session that touches the project, so it holds what Claude needs to know across tasks. It isn't merely an index, but it isn't the home of the project's detailed knowledge either.

It usually contains:

- **a short introduction:** what the project is, what kind of design it aims for, and the essential context that shapes most changes;
- **a documentation map:** which document owns what, and when to read it, including the roadmap's `docs/implementation-spec/` folder once the project has one;
- **working rules and conventions:** how changes are made here, named rather than numbered so other documents can cite them;
- **constraints and critical invariants:** what an ordinary change could break without a compiler error or a failing test noticing, each as a short reminder that links to its explanation;
- **verification:** the exact commands that check a change, and which checks apply to which kind of change;
- **explicit exceptions to workspace guidance,** each naming the default it replaces.

**Reminders, not copies.** A rule stated in a sentence, with a link to the authoritative document that explains it, is intentional: it keeps the rule in front of every session while its explanation has one home. Copying the explanation, or a whole specification or architecture description, would give it two homes that drift apart.

**What goes elsewhere.** Detailed architecture, specifications, step-by-step procedures, inventories of files or functions, and temporary state belong in the project's documentation, with a pointer from here. Planned work belongs in the roadmap, if the project has one, and the record of a finished piece of work belongs nowhere, because Git has it, except for a ticket's Done entry on the roadmap.

**Length is a signal, not a limit.** If the file grows well past about 150 lines, check whether reference material has crept in. Sometimes it has; sometimes the project genuinely needs it.
