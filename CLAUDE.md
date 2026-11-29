<!-- nx configuration start-->
<!-- Leave the start & end comments to automatically receive updates. -->

## General Guidelines for working with Nx

- For workspace exploration, invoke the `nx-workspace` skill first.
- Use available Nx MCP tools when relevant to workspace exploration and task execution.
- Prefer Nx targets (`nx run`, `nx run-many`, `nx affected`) when an appropriate target exists.
- The `nx` command is available from any directory within the workspace through a shell function that locates the workspace launcher. Invoke `nx` directly; do not prefix it with a package manager command.
- For Nx plugin best practices, check `node_modules/@nx/<plugin>/PLUGIN.md` when applicable.
- Never guess unfamiliar Nx CLI flags. Check `nx_docs` or `nx --help` first.

## Scaffolding & Generators

- For Nx scaffolding tasks, invoke the `nx-generate` skill first.

## When to use nx_docs

- Use for advanced configuration, unfamiliar flags, migration guides, plugin configuration and edge cases.
- Avoid for basic commands and functionality you already understand.

<!-- nx configuration end-->

# Workspace Context

This workspace contains multiple independent projects.

The workspace root provides shared tooling and task orchestration. Individual projects retain ownership of their source code, architecture, dependencies and development conventions.

## General Principles

- Treat projects as independent unless explicitly instructed otherwise.
- Respect each project's existing architecture and conventions.
- Prefer small, focused changes over broad refactoring.
- Inspect existing implementations before proposing or making changes.
- Explain architectural decisions and trade-offs.
- Do not introduce dependencies without a good reason.
- Ask before making broad architectural changes.
- Do not assume conventions or tooling from one project apply to another.

## Workspace Tooling

- The root `Justfile` contains convenience recipes for common workspace-wide operations. Inspect it when relevant rather than assuming recipe names or behavior.
- Nx provides workspace-level project discovery, task orchestration and dependency information.
- Prefer existing project targets and workspace recipes over inventing new commands.
- Use underlying project tooling directly when no suitable Nx target or workspace recipe exists.

## Working Across Projects

- Prefer working from the directory of the project being modified.
- Project-specific instructions belong in that project's `CLAUDE.md`.
- Projects may depend on other projects or shared libraries in this workspace.
- When a change involves a dependency in another project, inspect its implementation and relevant instructions before modifying it.
- Do not assume that a project's directory is the boundary of its dependencies.
- Avoid modifying neighbouring projects unless the task requires it.

## Development Workflow

For non-trivial tasks:

1. Explore the relevant code and existing architecture.
2. Identify affected projects and dependencies.
3. Explain the proposed approach before making significant changes.
4. Implement focused changes.
5. Run relevant checks and tests.
6. Summarize changes and any remaining concerns.