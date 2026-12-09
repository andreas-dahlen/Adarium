---
name: update-dependencies
description: "Keep the ~/dev pnpm workspace on the latest viable npm dependency versions: inventory outdated packages, preview each update group in a disposable copy, get approval for the exact preview, rehearse and validate it in an isolated workspace, apply it to ~/dev with a frozen install, and roll back only the run's own changes. Use when the user asks to update, upgrade or review dependencies, or to roll back or inspect a dependency update run."
disable-model-invocation: true
argument-hint: "[plan [project|package ...] | apply <run-id> | rollback <run-id> [--to <checkpoint|baseline>] | status <run-id>]"
---

# Updating dependencies across the workspace

This skill moves the npm dependencies of the `~/dev` pnpm workspace toward their latest viable versions. A version is viable when it installs, its peers are satisfied and every affected project still passes its own checks. Getting there takes more than `pnpm update`: majors, coupled packages, peer changes and configuration changes all need investigation and their own decisions.

The work comes in two kinds:
- **G0, the routine refresh:** everything `pnpm update -r` would change, meaning direct and transitive dependencies within their declared ranges. It's one group, approved once.
- **Investigated groups:** updates the declared ranges don't allow, such as majors and coupled upgrades. Each is researched, grouped and approved on its own. Code migrations they require become separate migration groups (from stage 9).

Every group takes the same path:
1. **Preview:** pnpm resolves the group in a disposable copy.
2. **Approval:** the user approves that exact result.
3. **Rehearsal and validation:** the result is installed in an isolated copy of the workspace and validated there against the baseline.
4. **Apply:** only then are the approved files written to `~/dev` and installed with `pnpm install --frozen-lockfile`.

So nothing in `~/dev` changes before a group has passed validation, and what lands is byte for byte what was approved.

The run records every change it makes, so it can undo exactly those changes and nothing else. That matters because the working tree usually holds uncommitted work when a run starts. Files can also change during a run, through the editor, another Claude session, a build or a tool. The run can't tell who made a change it didn't make, so it never claims one and never overwrites one.

The workspace's own conventions still apply: the root `CLAUDE.md` (pnpm, Nx through `./nx`, read a recipe before running it), `.claude/rules/javascript.md` (pnpm only), and each project's `CLAUDE.md` for how that project is verified.

## Availability: read this first

The skill is built in stages. Most of the workflow depends on the helper `scripts/depstate.mjs` ([helper.md](references/helper.md)), which doesn't exist yet. It also depends on an isolated validation workspace whose boundary hasn't been proven yet ([validation.md](references/validation.md#proving-the-boundary)).

| Stage | Delivers | Status |
|---|---|---|
| 1 | Documentation of the design and its decisions | done (2026-12-08) |
| 2 | Proof that the validation workspace meets its isolation boundary | done: accepted 2026-12-09, with its [known limits](references/validation.md#known-limits) |
| 3 | Helper: baseline, `status`, `check`, `ack`, semantic diff | done (2026-12-08) |
| 4 | Helper: previews, chained planning, approvals, `ack --rebaseline`; versioned plans (`plan record`) with approvals bound to plan version and preview hash | done (2026-12-09) |
| 5 | Helper: journaled writer, apply, restore, capture of partial states | done (2026-12-09), tested on fixtures only; never used on `~/dev` |
| 6 | Helper: validation workspace and validation runner | done (2026-12-09) |
| 7 | G0 enabled end to end | **7a done** (2026-12-09, run `stage7-20261209`): G0 previewed, recorded as plan v1 (labelled preflight), approved for validation only, validated; the postcheck exercised on real data without applying. **7b done** (2026-12-09): G0 approved as plan v2, applied and postchecked (`complete`). |
| 8 | Investigated groups, and the `packageManager` pin | in progress (2026-12-09, run `20261209-163750`): G0 deferred with the new `defer` command; the first investigated group (`vscode-languageclient` 12) is being planned. |
| 9 | Migration groups | not started |

| Mode | Available | What works until then |
|---|---|---|
| `plan` | **available** (stage 4) | Baseline, G0 and investigated-group previews in copies inside the run directory, approvals bound to exact previews. The plan is presented in chat; saving `plan.md` isn't implemented. Nothing can be applied until stage 7. |
| `status` | **available** (stage 3) | Shows runs and their baseline; groups and operations arrive with stages 4–5. |
| `apply` | from stage 7 (investigated groups from stage 8) | Nothing. |
| `rollback` | from stage 7 | Nothing. |

Markers used throughout this skill:
- **Available:** the command was observed working with pnpm 12.26.0 on this workspace, and is read-only.
- **[stage N]:** unavailable until stage N is complete. Don't run it, and don't approximate it with raw pnpm commands, Just recipes or git.

If the user asks for a mode that isn't available, say which stage it's waiting on and stop.

## Where commands run

The skill works on the whole `~/dev` workspace, whichever project the session started in. Claude Code loads it from `~/dev/.claude/skills/` in any directory inside the repository, so a session started in `~/dev/depend` can run it too.

- **Find the workspace root first.** At the start of preflight, before any other command, run `git rev-parse --show-toplevel`. Check that it prints `/home/david/dev` and that `pnpm-workspace.yaml` exists there. If either check fails (the session is outside the workspace, or in a git worktree of it), stop and ask.
- **Run every command from the root.** Start each shell command with `cd ~/dev &&`, and read files by their absolute path. Don't rely on an earlier `cd`: when the session started in a child project, the shell goes back to that directory after a command that ends outside it.
- **Workspace-relative paths.** Unless listed under skill-relative paths below, every path in this skill and its references is relative to the workspace root: `./nx`, `pnpm-workspace.yaml`, `pnpm-lock.yaml`, the pnpm-managed links in `.claude/skills/`, `.github/workflows/`, the `Justfile`, and the `scripts/` entries under *Tooling not to use* (`~/dev/scripts/`).
- **Skill-relative paths.** `SKILL.md`, `references/…` and the helper `scripts/depstate.mjs` are relative to the skill's own directory, `${CLAUDE_SKILL_DIR}` (`~/dev/.claude/skills/update-dependencies/`). Call the helper by its full path, `${CLAUDE_SKILL_DIR}/scripts/depstate.mjs`.
- **Absolute paths, all outside the repository:**
  - Run state, including previews and validation workspaces: `~/.local/state/claude-update-dependencies/<run-id>/`.
  - The skill's own pnpm store, used only by validation workspaces: `~/.cache/claude-update-dependencies/store`. It persists across runs and is never cleaned automatically.

## Command environment

Each of these settings closes a gap the investigation found ([pnpm-behaviour.md](references/pnpm-behaviour.md)). None of them changes workspace configuration. The helper sets them for the commands it runs; commands Claude runs directly use them too.

**Where they apply.** pnpm records the settings an install used, and its dependency-verification guard refuses, or silently re-validates and rewrites the record, when a later command runs with different settings (Q25). So the settings that change pnpm's behaviour belong to the places where pnpm resolves or validates, never to `~/dev`:
- **Preview copies and validation workspaces:** every pnpm command uses the full environment below, identically, Nx tasks included.
- **`~/dev`:** frozen installs (apply and restore) and read-only commands run with `~/dev`'s own settings: none of the `PNPM_CONFIG_*` settings below, so its recorded install settings don't change. Only stdin from `/dev/null` applies. pnpm never resolves in `~/dev` ([Hard rules](#hard-rules)).

| Setting | Applies to | Why |
|---|---|---|
| `PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT=true` | every pnpm command in preview copies and validation workspaces | When only a version less than a day old fits, pnpm otherwise accepts it and silently writes `minimumReleaseAgeExclude` into `pnpm-workspace.yaml`. In strict mode it fails cleanly and writes nothing (Q16). Frozen installs don't apply the age gate, so `~/dev` doesn't need it. |
| stdin from `/dev/null` | every pnpm command, everywhere | Nothing may wait at an interactive prompt. |
| `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error` | every `pnpm run`, `pnpm exec` and Nx task in validation workspaces | Otherwise pnpm silently re-resolves and reinstalls when manifests, lockfile or recorded settings disagree, including inside Nx tasks (Q23, Q25). |
| `NX_WORKSPACE_ROOT_PATH=<the workspace intended>`, `NX_DAEMON=false`, `NX_NO_CLOUD=true` | every Nx command, against `~/dev` or any copy | Claude's shell inherits `NX_WORKSPACE_ROOT_PATH=/home/david/dev`, which makes `./nx` act on `~/dev` from any directory, copies included (Q23). Set it explicitly every time; never rely on the current directory or the inherited value. |

## Hard rules

These hold in every mode and at every stage. If following the workflow would mean breaking one, stop and ask.

**Git.**
- Read-only inspection is unrestricted: `status`, `diff`, `log`, `show`, `ls-files`, `check-ignore`, `blame`. Prefer `git --no-optional-locks status`, so status doesn't refresh the index.
- Git operations that change repository state or history are prohibited unless the user explicitly authorises that operation: staging, committing, pushing, creating or switching branches, reset, checkout, restore, stash, merge, rebase, cherry-pick. This includes going through Just recipes (`just push`, `done`, `rebase`, `sync-main`, `git-untrack`).
- Applying and rolling back **never** use git. They use the helper's recorded files ([rollback.md](references/rollback.md)).

**Approval.**
- Nothing in the repository changes before the user approves it.
- An approval names one group and the exact preview it approves. If the preview's base or result changes, the approval is void ([helper.md](references/helper.md#previews-and-approvals)).
- The tiers are under [Approval tiers](#approval-tiers).
- Rollbacks, notebook edits, CI changes, build permissions, configuration changes and any clean-up of `node_modules` each need their own approval. None is ever implied by another approval.

**pnpm.**
- **pnpm resolves only in preview copies.** In `~/dev`, the skill runs only `pnpm install --frozen-lockfile` (to apply or restore approved files) and the read-only commands marked available. Never `pnpm update`, `add`, `remove`, `dedupe`, `prune` or a non-frozen `install` in `~/dev`.
- Never use `--force`.
- Never add `overrides`, `patchedDependencies`, `packageExtensions` or pnpmfile hooks, and never change `strictPeerDependencies` or any other setting to make a conflict go away. A peer conflict is a finding to report, not something to suppress.
- Never use `@latest`, `--latest`, `pnpm self-update` or global installs. Investigated groups name exact versions.
- Never set or lower `minimumReleaseAge`, and never add `minimumReleaseAgeExclude` entries. Any pnpm write to `pnpm-workspace.yaml` is a configuration change: it's Tier 3 and never part of a dependency group.

**Build scripts and permissions.**
- Never run `pnpm approve`, `pnpm approve-builds` or `pnpm permissions approve`.
- Never edit `allowBuilds` or `permissions` in `pnpm-workspace.yaml`, or `allowScripts` in manifests.
- Never add `--ignore-scripts` unless the user chooses it.
- If an install reports a build awaiting approval, its state is captured immediately and the group stops. Continuing needs the user's own action ([rollback.md](references/rollback.md#partial-failure)).

**Tooling not to use.** These recipes and scripts are either too blunt or broken (checked 2026-12-07):

| Don't use | Why |
|---|---|
| `just update` | It runs `pnpm update -r` in `~/dev`. The skill runs the same resolution itself, in a preview copy, and applies only the approved result. |
| `just update-everything`, `update-latest`, `update-latest-all` | They update to latest, wholesale. |
| `scripts/install-force*.sh` | They auto-approve builds, install `@latest`, and scan paths that no longer exist. |
| `just update-status` | `pnpm install-scripts` no longer exists. `pnpm permissions list` is the read-only replacement. |
| `just check-deps`, `scripts/run-*.sh`, `scripts/projects.sh` | They scan `tools/` and `packages/`, which no longer exist. |
| `just push` | It runs `git add --all`. |

`just outdated` and `just audit` are read-only and fine. Validation runs in the validation workspace, never in `~/dev` ([validation.md](references/validation.md)).

**Files.**
- Run state lives outside the repository. Never write scratch files into the repo: `just push` would commit them.
- Never overwrite a file whose current content differs from what the run last recorded for it; show the conflict and let the user resolve it.
- Never edit `.github/workflows/*`, any `engines` field, or `references/known-constraints.md` without a separate, specific approval.
- Never clean up `node_modules` leftovers or the skill's store. Leftovers are recorded and reported ([rollback.md](references/rollback.md#the-baseline)).

**Evidence.**
- A successful install proves only that pnpm could install the graph. A successful apply proves only that `~/dev` received the approved state. Neither says the update is compatible.
- A group counts as compatible only when its rehearsal, the post-install checks and validation against the baseline all hold, in a validation workspace that meets the isolation boundary ([validation.md](references/validation.md)).
- Until stage 2 proves that boundary, no group may be reported as validated.

**Unexpected changes.**
- If any file changes that the current step didn't expect (a dependency file, a pre-existing dirty file, a previously clean tracked file), stop and ask. The change came from outside the run, and only the user knows whether it should stay.
- Changes are detected from recorded file contents. Directory timestamps are diagnostic only.

## Modes

- **`plan [project|package ...]`** (default). Phases 1–5 below, optionally narrowed to some projects or packages. It writes only run state outside the repo (from stage 3).
- **`apply <run-id>`** **[stage 7]**. Phases 6–9 for the approved groups of a planned run, one group at a time in plan order. It also continues directly after approval when planning happens in the same session.
- **`rollback <run-id> [--to <checkpoint|baseline>]`** **[stage 7]**. A targeted rollback of applied groups, usable in a later session ([rollback.md](references/rollback.md)).
- **`status <run-id>`** (available). What the run owns, the state of each group, and any interrupted step ([helper.md](references/helper.md#group-states)).

## Workflow

### 1. Preflight and baseline
- Confirm the workspace root ([Where commands run](#where-commands-run)).
- Inspect the working tree with `git --no-optional-locks status --porcelain=v2 --untracked-files=all` and `git diff --stat` (**available**). List the pre-existing dirty and untracked files, and say plainly that the run doesn't own them.
- The working tree as it stands is the **adopted baseline**. Don't ask the user to commit first. Rollback returns to this baseline, never to HEAD.
- Before any pnpm command, compare the root `packageManager` with the lockfile's `packageManagerDependencies` **by reading the files**: a mismatch makes the first pnpm command rewrite the lockfile (Q6). Then compare `pnpm --version` (**available**) with the pin and with the version recorded in [pnpm-behaviour.md](references/pnpm-behaviour.md). A mismatch is reported; while the running version differs from the verified one, the unverified commands stay unavailable.
- `depstate init` (available) records the baseline ([rollback.md](references/rollback.md#the-baseline)). It refuses if:
  - the manifest inventory disagrees;
  - a `file:` target is missing or has drifted (Q22);
  - the lockfile is out of sync with the manifests. The sync check's exit 1 has three possible causes, which only the message distinguishes (Q5).
- Record the baseline output of `pnpm peers check --lockfile-only` and `pnpm permissions list` (both **available**).

### 2. Inventory
- `pnpm outdated -r --long --json` (**available**). It lists direct dependencies only and applies pnpm's one-day release-age gate. Exit code 1 means something is outdated, not an error. Its other gaps are covered in [classification.md](references/classification.md#inputs).
- Read each affected manifest for the exact specifier and dependency type.
- CI drift: `pnpm outdated --include-github-actions` (**available**; report only, Q11). The pnpm version pinned in workflows is read from `.github/workflows/*.yml` directly.

### 3. Preview G0
Preview the routine refresh, handle conflicts by exclusion and re-preview, and produce its semantic diff. See [classification.md](references/classification.md#g0-the-routine-refresh).

### 4. Classify, research and preview the investigated groups
- Classify and group the candidates G0 can't reach ([classification.md](references/classification.md)). Re-verify each constraint from [known-constraints.md](references/known-constraints.md) before relying on it.
- Research only as far as needed: [the research ladder](references/classification.md#research-ladder). Most questions are answered by registry metadata; web research is for majors with a specific open question.
- Preview each group on top of the preceding group's approved result ([classification.md](references/classification.md#chained-previews)).

### 5. Plan and approval
- Present the plan using [the plan template](references/classification.md#plan-template), and record exactly what was shown with `plan record` ([helper.md](references/helper.md#previews-and-approvals)). Each recording is a new, immutable version; it voids approvals bound to older versions.
- Wait for explicit approval, following [Approval tiers](#approval-tiers). An approval binds to the exact preview and the plan version shown.
- Anything not approved isn't touched. That includes other consumers of a shared package that the user removed from a group, and any line the user excluded from G0 (excluding a line means re-previewing and approving again).
- The user may defer a group instead of approving it, G0 included: record their words with `defer`. Later groups then build past it, on the baseline if G0 is deferred ([classification.md](references/classification.md#g0-the-routine-refresh)). A deferral isn't an approval, and nothing of the deferred group is applied in the run.

### 6. Rehearse and validate [stage 7]
- **Validate the baseline first:** once per run, before the first group, in a validation workspace built from the baseline.
- **Then, for each approved group in plan order:**
  - build a validation workspace from the group's approved state;
  - install it with a frozen install (the **rehearsal**);
  - run the [post-install checks](references/validation.md#post-install-checks);
  - validate against the baseline.
- A failure here stops the run and leaves `~/dev` untouched. See [validation.md](references/validation.md).

### 7. Apply [stage 7]
Check that `~/dev` still matches the group's base state, take a checkpoint, write the approved files through the journal, and run `pnpm install --frozen-lockfile`. If the install fails or is interrupted, its state is captured before anything else ([rollback.md](references/rollback.md#partial-failure)). Stop at the first failure.

### 8. Postcheck [stage 7]
Confirm that `~/dev` matches the validated state: the same files and the same installed links as the rehearsal, plus the other [post-install checks](references/validation.md#post-install-checks). Then move on to the next group.

### 9. Roll back when needed [stage 7]
Always as a dry-run plan first, shown to the user and approved, then executed with the approval token. Newest group first. See [rollback.md](references/rollback.md).

### 10. Report
- **Per group:** previewed, approved, its validation verdict, applied, postchecked, rolled back, or the state it stopped in ([helper.md](references/helper.md#group-states)).
- **Ownership:** the exact files and dependency entries the run owns.
- **Validation:** the matrix against the baseline, including N/A targets and how strong each project's validation is.
- **G0:** its diff summary: direct and transitive changes, flags, exclusions.
- **Held back:** updates not made, and why.
- **Installed state:** `node_modules` leftovers and orphaned store directories, reported, never cleaned.
- **Findings:** CI drift and `allowScripts` findings.
- **Notebook:** proposed notebook changes, each as an exact diff for separate approval.
- **Commits:** a suggested commit split, for the user to act on; the skill doesn't commit.

## Approval tiers

| Tier | What's in it | How it's approved |
|---|---|---|
| **1: routine** | G0, the routine refresh: in-range updates, direct and transitive. Toolchain packages (`typescript`, `vite`, `vitest`, `eslint`, `oxlint`, `@types/node`) are included when in range, but flagged. | One approval of the exact G0 preview, after seeing every flagged line |
| **2: upgrade** | Investigated groups: majors; 0.x minors; out-of-range patches and minors; peer-range changes; out-of-range toolchain upgrades; the root `packageManager` pin, as a configuration change (edit the field only, never `pnpm self-update`; stage 8). Migration groups (stage 9) are approved the same way, each separately. | Each group separately, each bound to its exact preview |
| **3: decision** | Adding or removing a dependency (such as a new required peer); changing `engines`; any write to `pnpm-workspace.yaml` (such as `minimumReleaseAgeExclude`); CI workflow changes; anything involving build permissions; cleaning `node_modules` | Proposed only. Each is its own decision. Build permissions and CI are never changed by the skill. |

## References

- [references/helper.md](references/helper.md): the helper's commands, run-state layout and group states. Read before running or reasoning about the helper.
- [references/classification.md](references/classification.md): inputs, G0, categories, grouping, chained previews, research ladder, plan template. Read for phases 2–5.
- [references/validation.md](references/validation.md): the validation workspace, its isolation boundary, targets, baseline verdicts and post-install checks. Read before validating anything.
- [references/rollback.md](references/rollback.md): the baseline, ownership, the journal, partial failures and restores. Read before applying or rolling back.
- [references/known-constraints.md](references/known-constraints.md): the compatibility notebook and its rules. Read during classification.
- [references/pnpm-behaviour.md](references/pnpm-behaviour.md): which pnpm (and Nx) behaviour has been verified. Check it before relying on any of it.
