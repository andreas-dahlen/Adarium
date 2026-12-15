# Git

## Safety

- Do not perform Git operations that change repository state unless the user explicitly requests them in the current conversation.
- This includes staging, committing, pushing, resetting, stashing, branching, checking out, merging, rebasing, and deleting or modifying Git references.
- Do not indirectly perform these operations through scripts, Just, Nx, agents, or other tools.

## Inspection

- Read-only Git commands are allowed, including `git status`, `git diff`, `git log`, and `git show`.
- Inspect the working tree before making assumptions about existing changes.
- Never discard, overwrite, or otherwise interfere with the user's existing changes.