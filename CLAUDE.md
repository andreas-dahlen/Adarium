# ~/dev workspace

`~/dev` is a monorepo of independent projects that share tooling: pnpm workspaces, Nx for project discovery and tasks, and a root `Justfile`. Most projects stand alone; some use another project or a shared library (`depend` uses `rust-libs/recurse`, for example). Each project owns its code, conventions and documentation. This file covers only how to work across the workspace.

## Where guidance lives
- **This file:** workspace conventions and the defaults that apply to every project.
- **`~/.claude/rules/` (global):** the Git boundary (`git.md`) and how Claude explains things (`communication.md`). They apply in every project, including this one.
- **`.claude/rules/`:** workspace tooling rules that load with matching files, such as `javascript.md`.
- **`.claude/skills/`:** guidance loaded only when it's relevant, such as `project-docs` for writing documentation.
- **`<project>/CLAUDE.md`:** the project's working rules, critical constraints, verification commands and documentation map. It's loaded when you first work with the project's files; read it before changing the project.
- **Project documentation** (`README.md`, `docs/`): the project's knowledge, written for people as much as for Claude.

## One home for each piece of information
Every durable fact, rule and decision has one authoritative home: the narrowest place that covers everywhere it applies. Elsewhere, summarise it briefly if the reader needs it and link to that home. Keep workspace guidance out of projects and project knowledge out of the workspace.

## When instructions differ
Project instructions refine the workspace defaults. Where a project's `CLAUDE.md` explicitly makes an exception to a default here, the exception applies in that project. Where instructions conflict without an explicit exception, or it's genuinely unclear which applies, say so and ask rather than guessing.

## Working across projects
- Treat projects as independent unless the task says otherwise, and don't carry one project's conventions into another.
- Before changing another project that the task depends on, read its code and its `CLAUDE.md`, and change it only when the task requires it.
- Ask before broad architectural changes, new dependencies, or changes that cross project boundaries.

## Tooling
- **Nx:** run the workspace launcher as `~/dev/nx` (`./nx` from the root). The `nx` shell function in `~/.bashrc` may not be loaded in Claude's shell. Check `--help` or the `nx_docs` tool rather than guessing flags.
- **Workspace settings** (`.claude/settings.json`: the Nx plugin, its skills and MCP tools) load only when Claude starts in `~/dev`. If a task needs them in a session started inside a project, say so.
- **pnpm** for JavaScript packages: see `.claude/rules/javascript.md`.
- **Justfile:** read a recipe before running it; some refer to paths that no longer exist.

## Verifying changes
Use the checks the project's `CLAUDE.md` names. If it names none, look at what the project actually defines (Nx targets via `~/dev/nx show project <name>`, Justfile recipes, package scripts or Cargo) rather than assuming any of them exist. Report which checks ran and which couldn't.
