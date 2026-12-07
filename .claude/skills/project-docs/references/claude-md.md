# Project CLAUDE.md files

A project's `CLAUDE.md` is the entry point and working agreement for that project. It's loaded in every session that touches the project, so everything in it should be needed in most of those sessions.

It usually contains:
- a short introduction: what the project is and what kind of design it aims for;
- a documentation map, saying which document owns what and when to read it;
- the project's working rules, named rather than numbered so other documents can cite them;
- short reminders of critical invariants: constraints an ordinary change could break without a compiler error or failing test noticing, each linking to its explanation;
- the exact commands for verifying a change;
- any explicit exceptions to workspace guidance, naming the default they replace.

Detailed architecture, step-by-step procedures, inventories of files or functions, and temporary state belong in the project's documentation, with a pointer from here.

Length is a signal, not a limit. If the file grows well past about 150 lines, check whether reference material has crept in. Sometimes it has; sometimes the project genuinely needs it.
