---
name: update-dependencies
description: "Plan, apply, validate and roll back npm dependency updates across the ~/dev pnpm workspace: inventory outdated packages, classify them by risk, present a grouped plan for approval, apply approved groups one at a time, validate with each project's own scripts, and undo only the run's own changes. Use when the user asks to update, upgrade or review dependencies, or to roll back or inspect a dependency update run."
disable-model-invocation: true
argument-hint: "[plan [project|package ...] | apply <run-id> | rollback <run-id> [--to <checkpoint|baseline>] | status <run-id>]"
---

# Updating dependencies across the workspace

This skill keeps the npm dependencies of the `~/dev` pnpm workspace current without putting anyone's work at risk. Updates are planned from evidence (registry metadata first, research only when needed), applied only after explicit approval, one logical group at a time, and validated with each project's own scripts. Every change the run makes is recorded, so it can undo exactly those changes and nothing else, even when the working tree already had uncommitted edits when the run started.

The workspace's own conventions still apply: the root `CLAUDE.md` (pnpm, Nx through `./nx`, read a recipe before running it), `.claude/rules/javascript.md` (pnpm only), and each project's `CLAUDE.md` for how that project is verified.

## Availability: read this first

The skill is being built in stages, and parts of it depend on a helper script (the skill's own `scripts/depstate.mjs`; see [Where commands run](#where-commands-run)) and on pnpm behaviour that hasn't been verified yet. Markers used throughout this skill:

- **Available:** the command was observed working with pnpm 12.26.0 on this workspace (2026-12-07), and is read-only.
- **[stage 2]**, **[stage 4]**: unavailable until that implementation stage is complete. Don't run these commands, and don't approximate them with other commands.

| Mode | Status | What works today |
|---|---|---|
| `plan` | **Preview only** until stage 2; full plan (with a recorded baseline) from stage 3 | Read-only inventory, classification and a plan shown in chat, labelled *PREVIEW: cannot be applied*. No run directory, no baseline, no files written. |
| `status` | **[stage 2]** | Nothing. There are no runs yet. |
| `apply` | **[stage 4]** | Nothing. |
| `rollback` | **[stage 4]** | Nothing. |

If the user asks for a mode that isn't available, say which stage it's waiting on and stop. Don't improvise it with raw pnpm commands, Just recipes or git.

## Where commands run

The skill works on the whole `~/dev` workspace, whichever project the session started in. Claude Code loads it from `~/dev/.claude/skills/` in any directory inside the repository, so a session started in `~/dev/depend` can run it too.

- **Find the workspace root first.** At the start of preflight, before any other command, run `git rev-parse --show-toplevel`. Check that it prints `/home/david/dev` and that `pnpm-workspace.yaml` exists there. If either check fails (the session is outside the workspace, or in a git worktree of it), stop and ask.
- **Run every command from the root.** Start each shell command with `cd ~/dev &&`, and read files by their absolute path. Don't rely on an earlier `cd`: when the session started in a child project, the shell goes back to that directory after a command that ends outside it.
- **Workspace-relative paths.** Unless listed under skill-relative paths below, every path in this skill and its references is relative to the workspace root: `./nx`, `pnpm-workspace.yaml`, `pnpm-lock.yaml`, the pnpm-managed links in `.claude/skills/`, `.github/workflows/`, the `Justfile`, and the `scripts/` entries under *Tooling not to use* (`~/dev/scripts/`).
- **Skill-relative paths.** `SKILL.md`, `references/…` and the helper `scripts/depstate.mjs` are relative to the skill's own directory, `${CLAUDE_SKILL_DIR}` (`~/dev/.claude/skills/update-dependencies/`). Call the helper by its full path, `${CLAUDE_SKILL_DIR}/scripts/depstate.mjs`.
- **Absolute paths.** Run state lives in `~/.local/state/claude-update-dependencies/<run-id>/`, outside the repository.

## Hard rules

These hold in every mode and at every stage. If following the workflow would mean breaking one, stop and ask.

**Git.** Read-only inspection is unrestricted: `status`, `diff`, `log`, `show`, `ls-files`, `check-ignore`, `blame`. Prefer `git --no-optional-locks status` so status doesn't refresh the index. Git operations that change repository state or history are prohibited unless the user explicitly authorises that operation: staging, committing, pushing, creating or switching branches, reset, checkout, restore, stash, merge, rebase, cherry-pick. This includes going through Just recipes (`just push`, `done`, `rebase`, `sync-main`, `git-untrack`). Dependency updates and rollbacks **never** use git. They use the skill's own snapshots ([rollback.md](references/rollback.md)).

**Approval.** Nothing in the repository changes before the user approves it. The scope of an approval is exactly the approved groups in the approved projects. The approval tiers are below. Rollbacks, notebook edits, CI changes and build permissions each need their own approval and are never implied by another one.

**pnpm.**
- Never use `--force`.
- Never add `overrides`, `patchedDependencies`, `packageExtensions` or pnpmfile hooks, and never change `strictPeerDependencies` or any other setting to make a conflict go away. A peer conflict is a finding to report, not something to suppress.
- Never use `@latest`, `--latest`, `pnpm self-update` or global installs. Every change names the exact approved version.

**Build scripts and permissions.** Never run `pnpm approve`, `pnpm approve-builds` or `pnpm permissions approve`. Never edit `allowBuilds` or `permissions` in `pnpm-workspace.yaml`, or `allowScripts` in manifests. Never add `--ignore-scripts` unless the user chooses it. When pnpm reports a build awaiting approval, stop and report it.

**Tooling not to use.** These recipes and scripts are either too blunt or broken (checked 2026-12-07):

| Don't use | Why |
|---|---|
| `just update`, `update-everything`, `update-latest`, `update-latest-all` | They update everything in range, or to latest, at once. |
| `scripts/install-force*.sh` | They auto-approve builds, install `@latest`, and scan paths that no longer exist. |
| `just update-status` | `pnpm install-scripts` no longer exists. `pnpm permissions list` is the read-only replacement. |
| `just check-deps`, `scripts/run-*.sh`, `scripts/projects.sh` | They scan `tools/` and `packages/`, which no longer exist. |
| `just push` | It runs `git add --all`. |

`just outdated` and `just audit` are read-only and fine. Validation goes through `./nx` ([validation.md](references/validation.md)).

**Files.**
- Run state lives outside the repository, in `~/.local/state/claude-update-dependencies/<run-id>/`. Never write scratch files into the repo: `just push` would commit them.
- Never overwrite a file whose current content differs from what the run last recorded for it; show the conflict and let the user resolve it.
- Never edit `.github/workflows/*`, any `engines` field, or `references/known-constraints.md` without a separate, specific approval.

**Evidence.** A successful install proves only that pnpm could resolve the graph. An update counts as compatible only when the peer check, the post-install checks, and validation (compared against the baseline) all hold.

**Unexpected changes.** If any file changes that the current step didn't expect (a dependency file, a pre-existing dirty file, a previously clean tracked file), stop and ask. The user may be working in parallel, and only they can say which changes are theirs.

## Modes

- **`plan [project|package ...]`** (default). Phases 1–5 below, optionally narrowed to some projects or packages. Read-only apart from writing run state outside the repo (from stage 3).
- **`apply <run-id>`** **[stage 4]**. Phases 6–9 for a planned run. It also continues directly after approval when planning happens in the same session.
- **`rollback <run-id> [--to <checkpoint|baseline>]`** **[stage 4]**. Targeted rollback, usable in a later session. See [rollback.md](references/rollback.md).
- **`status <run-id>`** **[stage 2]**. What the run owns, the state of each group, and whether a step was interrupted.

## Workflow

### 1. Preflight and baseline
- Confirm the workspace root ([Where commands run](#where-commands-run)).
- Inspect the working tree with `git --no-optional-locks status --porcelain=v2 --untracked-files=all` and `git diff --stat` (**available**). List the pre-existing dirty and untracked files, and say plainly that the run doesn't own them.
- The working tree as it stands is the **adopted baseline**. Don't ask the user to commit first. Rollback returns to this baseline, never to HEAD.
- **[stage 2]** `depstate init` records the baseline: the manifest inventory, the dependency-file copies and hashes, and hashes of every pre-existing dirty file ([rollback.md](references/rollback.md#the-baseline)).
- Compare `pnpm --version` (**available**) with the root `packageManager` pin and with the version recorded in [pnpm-behaviour.md](references/pnpm-behaviour.md).
  - A mismatch with the pin is reported. The global pnpm install is the user's responsibility.
  - A mismatch with the verified version means the unverified commands stay unavailable until behaviour is re-verified.
- **[stage 2]** Check the lockfile is in sync with the manifests, using the non-writing check verified in stage 2. If it's out of sync, stop: the first update would silently absorb those pending changes.
- Record the baseline output of `pnpm peers check --lockfile-only` and `pnpm permissions list` (both **available**).

### 2. Inventory
- `pnpm outdated -r --long --json` (**available**). Its known fields and gaps are in [pnpm-behaviour.md](references/pnpm-behaviour.md).
- Read each affected manifest for the exact specifier and dependency type, because the outdated JSON is keyed by package name.
- **[stage 2]** CI drift via `pnpm outdated --include-github-actions`, report-only.

### 3. Classify and group
Follow [classification.md](references/classification.md): category, coupling, grouping, and constraints from [known-constraints.md](references/known-constraints.md), each one re-verified before you rely on it.

### 4. Research only as far as needed
Use the research ladder in [classification.md](references/classification.md#research-ladder). Most patch and minor updates need nothing beyond registry metadata. Web research is for majors with a specific open question.

### 5. Plan and approval
- Present the plan using the template in [classification.md](references/classification.md#plan-template). From stage 3, also save it to the run directory.
- Wait for explicit approval, following the tiers below.
- Record exactly what was approved. Anything not approved isn't touched, including other consumers of a shared package that the user removed from a group.

### 6. Apply one group at a time [stage 4]
- Before each group: check for unexpected changes, then take a checkpoint.
- Apply the group with the exact-version command verified in stage 2.
- After it: record the result and check that only the approved entries changed, then run the post-install checks ([validation.md](references/validation.md#post-install-checks)), then validate.
- If pnpm fails or is interrupted mid-step, capture the partial state before doing anything else ([rollback.md](references/rollback.md#partial-failure)).
- Stop at the first failure.

Order: the `packageManager` pin first and on its own (if approved), then Tier 1 groups, then Tier 2 groups, smallest blast radius first.

### 7. Validate [stage 4]
Run the baseline validation once before the first group, then validate each group against that baseline. The details, including the side-effect protocol and projects that lack some targets, are in [validation.md](references/validation.md).

### 8. Roll back when needed [stage 4]
Always as a dry-run plan first, shown to the user and approved, then executed with the approval token. Newest group first. See [rollback.md](references/rollback.md).

### 9. Report
- Per group: applied, rolled back, skipped or failed.
- The exact files and dependency entries the run owns.
- The validation matrix against the baseline, including N/A targets and how strong each project's validation is.
- The side-effect log.
- Held-back updates and their reasons.
- CI drift and `allowScripts` findings.
- Proposed notebook changes, each as an exact diff for separate approval.
- A suggested commit split, for the user to act on; the skill doesn't commit.

## Approval tiers

| Tier | What's in it | How it's approved |
|---|---|---|
| **1: routine** | Patch and minor updates of packages at ≥1.0, with no peer-range change, no new or removed package, and no known-constraint hit | One approval for the whole Tier 1 batch, after seeing it |
| **2: upgrade** | Majors; 0.x minors; peer-range changes; workspace-wide toolchain packages (`typescript`, `vite`, `vitest`, `eslint`, `oxlint`, `@types/node`); the root `packageManager` pin as a configuration change (edit the field only, never `pnpm self-update`) | Each group separately |
| **3: decision** | Adding or removing a dependency (such as a new required peer); changing `engines`; CI workflow changes (`pnpm/action-setup` version, action versions); anything involving build permissions | Proposed only. Each is its own decision; build permissions and CI are never changed by the skill |

Approving the plan also approves restoring the listed generated outputs after validation ([validation.md](references/validation.md#generated-outputs)). Nothing else is implied by a plan approval.

## References

- [references/classification.md](references/classification.md): categories, grouping, research ladder, plan template. Read for phases 2–5.
- [references/validation.md](references/validation.md): choosing targets, the baseline, post-install checks, side effects, Nx caching. Read before validating anything.
- [references/rollback.md](references/rollback.md): run state, ownership, the baseline, the group state machine, partial failures, restore rules and limitations. Read before applying or rolling back.
- [references/known-constraints.md](references/known-constraints.md): the compatibility notebook and its rules. Read during classification.
- [references/pnpm-behaviour.md](references/pnpm-behaviour.md): which pnpm commands have been verified, and what is still open. Check it before relying on any pnpm behaviour.
