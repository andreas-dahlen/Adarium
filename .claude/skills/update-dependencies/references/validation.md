# Validating an update

An install that succeeds says nothing about whether the code still type-checks, builds, lints and passes its tests. This reference covers how the skill decides what to run, how results are judged against a baseline, which checks follow every install, and how files that validation itself writes are handled. It covers phase 7 of [SKILL.md](../SKILL.md). Running validation as part of a run is **[stage 4]**; the rules here are what stage 4 implements.

## Which projects

The validation set for a group is:

1. every project whose manifest the group changes, and
2. every project that consumes one of those through `workspace:*`, directly or transitively.

Today that means a change in `lint` or `dasx` also validates `web-react` and `depend-frontend`, and a change in `cascade` also validates `web-react` and `cascade-vscode`. Read the dependents from the manifests (`workspace:` specifiers). Using pnpm's dependent selector (`--filter "...<project>"`) for this is **[stage 2]**: verify it first.

Projects only in the filesystem scan, outside the workspace patterns (see [rollback.md](rollback.md#the-baseline)), are never validated or changed; they're only watched for changes.

## Which targets

Build the target matrix yourself from each project's `scripts`, and from the "Verifying a change" section of its `CLAUDE.md` where one exists (today `depend/CLAUDE.md` and `depend/depend-frontend/CLAUDE.md`). Don't rely on `nx run-many` for this: it silently skips projects that lack a target, so a missing check would look like a pass.

| Run | Scripts | Notes |
|---|---|---|
| Yes | `type` | |
| Yes | `test` | Must run once, not in watch mode **[stage 2, Q8]** |
| Yes | `oxlint`, `eslint`, `stylelint` | Run individually when they exist, so one known failure can't hide another. If only `lint` exists, run that. |
| Yes | `knip` | Catches dependencies that became unused or missing. |
| Yes | `build` | Has side effects; see below. |
| No | `dev`, `preview`, `test:ui` | Long-running servers. |
| No | `package` | Writes a `.vsix`. |
| No | `cli`, `generate` | `cascade`'s `generate` writes generated files across the workspace. |
| No | `coverage` | Duplicates `test`. |

**Missing targets are N/A, never a pass.** Every cell of the matrix is one of:
- **pass**;
- **fail**;
- **N/A**: the project has no such script;
- **known failure**: fails at baseline, or documented as failing;
- **no coverage**: a test script that runs but discovers zero tests. This is never a pass, and it adds nothing to the project's validation strength.

How a zero-test run shows up (exit code, runner output) is confirmed at the baseline run. Vitest, for example, may exit non-zero when it finds no test files. That case is also recorded as no coverage, not as a fail.

The plan gives each project a validation strength so the user can judge the evidence:

| Strength | Meaning | Example (scripts as of 2026-12-07) |
|---|---|---|
| strong | `type`, `test` passing with at least one test, and `build` | `cascade`, `web-react` |
| partial | some of those | `lint` (type, test; no build); `depend-vscode` (type, build; no test); `depend-frontend` (type, build; test is no coverage) |
| build-only | only `build` | `rust-wasm-js-frontend` |
| none | no usable target | the nameless `depend/package.json` |

`depend-frontend` has a `test` script but no tests (its `CLAUDE.md`), so its test result is **no coverage**, never a pass. Its `lint` fails because there's no Stylelint config (same `CLAUDE.md`); treat that as a known failure, not evidence.

A Tier 2 group that touches a *build-only* or *none* project needs the user to accept the weaker evidence explicitly when approving.

## Baseline first

The order is: approvals, then the baseline, then the first update.

1. **Get every group approval the run needs first** (see the approval tiers in [SKILL.md](../SKILL.md#approval-tiers)). Groups that aren't approved are excluded from the run, and from its validation set.
2. **Run the baseline.** The run's validation set is built from the approved groups only, using the rules in [Which projects](#which-projects). Run the full matrix for it once. Don't run baseline checks for projects that belong only to unapproved groups.
3. **Apply the first group** only after that. The baseline is always captured **before the first dependency update is applied**.

Judge every group against that baseline:

| Baseline | After group | Verdict |
|---|---|---|
| pass | fail | **Regression.** Attributed to the group: stop and offer rollback, investigation, or keeping the group. |
| fail | fail | Pre-existing failure. Report it, but don't attribute it. Compare the output too: a *different* failure is a regression. |
| fail | pass | Report it (welcome, but worth knowing). |
| N/A | N/A | Report it as a coverage gap. |
| no coverage | no coverage | Report it as a coverage gap. Not evidence either way. |
| pass | no coverage | **Regression.** Tests stopped being discovered. |

## How to run

- Use `./nx run <project>:<target> --skip-nx-cache`, one project and target at a time, so each result is attributable. Run from `~/dev`. `./nx` is the workspace launcher; the `nx` shell function may not be loaded.
- Don't validate in parallel with an apply or restore step.
- Running validation is **[stage 4]**, as is ensuring `test` doesn't watch (**[stage 2, Q8]**).

### Nx caching: two different things
- **Task (computation) cache** (`.nx/cache`): Nx replays an earlier result when a task's input hash matches. A replayed pass is not evidence about the current dependencies, so always pass `--skip-nx-cache`, which stops Nx from reading this cache.
- **Project graph** (`.nx/workspace-data`, kept current by the Nx daemon): which projects exist, their targets (inferred from package scripts) and their dependencies. `--skip-nx-cache` doesn't affect it. Updates change dependency fields, not scripts, so targets shouldn't move. Still, compare `./nx show project <p> --json` targets with the scripts you read (**[stage 4]**: not yet exercised). If they disagree, stop and propose `./nx reset`. It clears only ignored state under `.nx/`, but it's a workspace change and needs the user's yes.

## Post-install checks

Run after every group is applied, before validation. If one fails, stop.

1. **Peers:** `pnpm peers check --lockfile-only` (available). Any new issue relative to the baseline means stop.
2. **Build permissions:** `pnpm permissions list` (available). Anything newly awaiting approval means stop and report. Never approve, deny or skip it.
3. **Skill links:** every pnpm-managed link in `.claude/skills/` must exist and resolve (available, read-only). Silence is never a pass: the check prints each link it inspects and fails when the directory, either marker of the `# pnpm` block in `.claude/skills/.gitignore`, the block's entries or a listed link is missing.

   ```bash
   ( cd ~/dev || exit 1
     d=.claude/skills
     [ -d "$d" ] || { echo "FAIL: $PWD/$d is not a directory"; exit 1; }
     [ -f "$d/.gitignore" ] || { echo "FAIL: $d/.gitignore is missing"; exit 1; }
     grep -qx '# pnpm' "$d/.gitignore" || { echo "FAIL: the '# pnpm' marker is missing from $d/.gitignore"; exit 1; }
     grep -qx '# pnpm end' "$d/.gitignore" || { echo "FAIL: the '# pnpm end' marker is missing from $d/.gitignore"; exit 1; }
     names=$(sed -n '/^# pnpm$/,/^# pnpm end$/{s|^/||p}' "$d/.gitignore")
     [ -n "$names" ] || { echo "FAIL: no links listed in the '# pnpm' block of $d/.gitignore"; exit 1; }
     n=0; bad=0
     for name in $names; do
       n=$((n+1)); p="$d/$name"
       if [ ! -L "$p" ]; then echo "FAIL $name: missing, or not a symlink"; bad=1
       elif [ ! -e "$p" ]; then echo "FAIL $name: broken -> $(readlink "$p")"; bad=1
       else echo "ok   $name -> $(readlink "$p")"; fi
     done
     for p in "$d"/*; do [ -L "$p" ] || continue
       case " $(echo $names) " in *" ${p##*/} "*) ;; *) echo "NOTE ${p##*/}: symlink not listed in the '# pnpm' block, not inspected";; esac
     done
     echo "inspected $n link(s)"
     [ "$bad" = 0 ] )
   ```

   It passes only if it exits 0 **and** the names it inspected are exactly the links [known-constraints.md](known-constraints.md) KC-005 lists. pnpm writes both the links and the block, so a link removed together with its block entry would otherwise go unnoticed; a missing or extra name means stop. Report any `NOTE` line.
4. **Extension types vs engines:** in every VS Code extension, the minimum of `@types/vscode` must not exceed the minimum of `engines.vscode` ([known-constraints.md](known-constraints.md) KC-004, *inferred*). This is a static comparison of the manifests. Note that KC-004 has a declared version mismatch at baseline, to investigate (`^1.146.0` vs `^1.134.0` everywhere). Report it as a baseline condition. If the packaging incompatibility is confirmed, the options are an `engines` decision (Tier 3) or holding `@types/vscode` back.

## Side effects of validation

Validation can write files: `build` writes bundles, `tsc -b` writes `.tsbuildinfo`, tools write caches. Most land in git-ignored folders, but not all. The protocol below is implemented by the helper's `outputs-*` commands (**[stage 2]**) and wired in at **[stage 4]**. Until then, nothing in this section is available.

1. **Before validation:** `outputs-snapshot` records `git status` (tracked, untracked, absent) and the hash of every pre-existing dirty file, every untracked file, and every path on the generated-output list.
2. **Right after validation:** `outputs-check` records the **post-validation hash** of every path that changed, and sorts each change:
   - **Ignored by git** (`dist/` where ignored, `staging/`, `coverage/`, `.nx/`, `build/`): not tracked, nothing to do.
   - **On the generated-output list:** eligible for restore, below.
   - **New untracked file that looks generated** (e.g. `*.tsbuildinfo`): reported. The user decides whether to add it to the list or to a `.gitignore`. Never deleted by the skill.
   - **Anything else** (a tracked source file, a pre-existing dirty file whose hash moved, a manifest): **stop and ask**. It may be the user's concurrent work.
3. **Restore:** `outputs-restore` re-hashes each listed output immediately before writing. If the hash differs from its post-validation record (something touched the file after validation), it **refuses** and the run stops. Otherwise it restores the pre-validation content atomically and logs it.

### Generated outputs
The list of tracked files that validation may regenerate, and that the skill restores to their pre-validation content after each validation:

| Path | Written by | Why restore |
|---|---|---|
| `ad-web-launcher/web-react/dist/index.html` | `web-react` `build` | Tracked; a push to `dev` that changes it triggers the dev APK workflow. Rebuilding it is the user's choice, not a side effect of an update. |

Paths are added only with the user's confirmation, usually after a validation reports a new candidate. Approving a plan approves the restores for the paths listed here at that time.
