# Validating a group

A successful install says only that pnpm could install the graph. It says nothing about whether the code still type-checks, builds, lints and passes its tests. This reference covers how the skill validates a group before anything changes in `~/dev`:
- the isolated **validation workspace** it uses, and the **isolation boundary** that workspace must meet;
- which projects and targets are run;
- how results are judged against the baseline;
- which checks follow every install.

The helper commands that carry this out, and the group states they lead to, are in [helper.md](helper.md).

**Status: the isolation boundary is proven, accepted by the user on 2026-12-09** on the strength of the six demonstrated conditions and two identical baseline runs ([Proving the boundary](#proving-the-boundary)). Its stated limits stay visible: [Known limits](#known-limits). The validation runner is stage 6 ([helper.md](helper.md)). G0 stays unavailable until stages 6, 5 and 7 are done.

## Why validation is isolated

Validating in `~/dev` itself would be untrustworthy, for two reasons:
- **Leftovers.** `~/dev` holds things a clean install of its lockfile doesn't produce ([pnpm-behaviour.md](pnpm-behaviour.md) Q19, Q27):
  - more than 1,500 real package directories inside eleven projects' own `node_modules`;
  - 143 orphaned store directories;
  - 26 dangling hoisted links;
  - a dangling project link;
  - a nested store.

  The real directories are directly resolvable by project code. `lint` imports `eslint` without declaring it, and that import works in `~/dev` only through `lint/node_modules/eslint`, a leftover. So `lint`'s type check passes in `~/dev` and fails in a clean install of the same lockfile. The leftovers aren't cleaned automatically; that's a separate Tier 3 decision.
- **Side effects.** Validation itself writes files: builds write bundles, and some outputs are tracked (`ad-web-launcher/web-react/dist/index.html`).

A **validation workspace** avoids both. It's a disposable copy of the workspace, installed fresh from exactly the dependency files being validated. Validation never runs in `~/dev`.

Because validation happens in a copy, it comes **before** the apply. A group that fails validation has changed nothing in `~/dev`, so nothing needs rolling back.

## The validation workspace

| Part | Where it comes from |
|---|---|
| Source | The files `git ls-files -co --exclude-standard` lists in `~/dev`: tracked files, plus untracked files that aren't ignored, including every pre-existing dirty change. Their content must match the baseline record; otherwise `check` reports the difference and validation stops. |
| Dependency files | Those of the state under test: the baseline, or a group's approved preview. |
| `file:` targets | Copied from `~/dev` as recorded at baseline, today `rust-wasm-js/rust/pkg`. They're never rebuilt. |
| Nx | `nx`, `nx.json`, `.nx/nxw.js` and `.nx/installation`, copied. |
| `node_modules` | None copied. Installed fresh by `pnpm install --frozen-lockfile` with the skill's store, `~/.cache/claude-update-dependencies/store`. This install is the **rehearsal**. |
| Generated artifacts | Produced after the install by their declared generation steps ([Generation steps](#generation-steps)), never copied from `~/dev`. |

Each workspace lives in `validation/<label>/ws/` in the run directory, and is discarded once its results are recorded; the store is kept. One workspace is built from the baseline, then one for each group's approved state. Where a dependency group and its migration group form a validation unit (stage 9), one workspace holds their combined state.

### Generation steps
Generated artifacts that validation targets import are produced inside the validation workspace, after the install and before the matrix, in the [command environment](../SKILL.md#command-environment). Each step's writes are checked: it may write only its documented outputs, and the protected inputs must be unchanged (Q30).

| Artifact | Steps | Writes |
|---|---|---|
| `cascade-compiler/generated/` (imported by `web-react` as `cascade/generated`) | `pnpm --filter cascade run build`, then `pnpm --filter cascade exec node dist/cli.js build ../ad-web-launcher/web-react` | `cascade-compiler/dist/`, `cascade-compiler/generated/` |

The package's own `generate` script (`node dist/cli.js build ../..`) can't be used: from `cascade-compiler/` it starts above the workspace and finds no `cascade.config.json` (Q30).

### The rehearsal
The frozen install in the validation workspace rehearses the apply before `~/dev` changes. It surfaces problems that only an install reveals:
- **A build awaiting approval.** The lockfile doesn't mark which packages need build scripts (Q24), and the validation workspace has the same `allowBuilds` as `~/dev`.
- **A missing package** in the store or on the network.
- **A lockfile pnpm won't install frozen.**

A failed rehearsal puts the group in `rehearsal-failed`, with the cause from pnpm's output. The skill never approves a build or changes permissions to get past one.

## The isolation boundary

A validation result counts only if every one of these holds for its workspace. Each condition says how it's checked.

1. **It corresponds to the approved state.**
   - The dependency files are byte-identical to the state under test.
   - The frozen install exits 0, and the sync check exits 0.
   - The set of `node_modules/.pnpm` directories is exactly the set implied by `pnpm list -r --lockfile-only --json --depth Infinity`, with no extras and none missing.
   - Every symlink in the workspace resolves inside it.
   - The skill links match the expected names and versions.
2. **Nothing resolves from outside it.**
   - No directory above the workspace contains `node_modules`, and Node's global folders (`~/.node_modules`, `~/.node_libraries`, `<prefix>/lib/node`) don't exist.
   - Every command starts from `env -i`, so `NODE_PATH`, `NODE_OPTIONS`, `npm_config_*`, `NX_*` and the rest aren't inherited. Only `HOME`, `LANG`, `TERM`, `PATH` and the [command environment](../SKILL.md#command-environment) are set.
   - `PATH` is a private `bin/` holding links to `node`, `npm` and the pnpm binary, followed by `/usr/bin:/bin`. A globally installed tool therefore can't stand in for a missing dev dependency. Claude's normal `PATH` reaches a global `tsc`, for example (Q27).
3. **Nx acts on the copy.**
   - Every Nx command runs with `NX_WORKSPACE_ROOT_PATH` set to the workspace, plus `NX_DAEMON=false`, `NX_NO_CLOUD=true` and `--skip-nx-cache` ([SKILL.md](../SKILL.md#command-environment)).
   - `nx show projects --json` reports paths inside the workspace.
4. **Validation didn't change its own inputs.** After every target, the manifests, the lockfile, `pnpm-workspace.yaml`, the `file:` target's dependency fields and any `Cargo.lock` are unchanged. Otherwise that target's result is **invalid**: neither a pass nor a fail. Every pnpm child runs with `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`, so an out-of-sync workspace refuses instead of reinstalling (Q23).
5. **The baseline behaves as documented.** In the baseline's workspace, each project's targets give the results its `CLAUDE.md` and earlier runs lead us to expect, or every difference is explained. For example, `depend-frontend`'s lint is a known failure and its tests have no coverage.
6. **`~/dev` is untouched.** After validation, `git status`, every recorded hash and `~/dev`'s installed-link snapshot are unchanged.

### Rust targets
No package script in the workspace invokes Cargo, wasm-pack, `just` or a shell script (checked 2026-12-08). So the validation matrix, which is built from package scripts, contains no Rust targets. Nx command targets such as `rust-wasm-js:build` are outside the matrix: it runs `wasm-pack`, which rebuilds the `file:` target, and then `pnpm run build` (Q22).

The `file:` target is validated as it was recorded at baseline, not rebuilt. If a Rust target is ever added to the matrix, it runs only inside the validation workspace, and condition 4 covers its `Cargo.lock` and the `file:` target.

## Proving the boundary

Stage 2 tested each condition of [the isolation boundary](#the-isolation-boundary) on copies of `~/dev` built as described above (2026-12-08). The evidence is in [pnpm-behaviour.md](pnpm-behaviour.md) Q25–Q29.

| Condition | Result | Evidence and limits |
|---|---|---|
| 1. Corresponds to the approved state | **demonstrated** | Byte-identical source and dependency files. 656 installed `.pnpm` directories: the lockfile's 844 minus exactly the 188 optional packages pnpm skipped on this platform, with no extras. All 1,889 symlinks inside the workspace; skill links, sync check, peers and permissions as expected. Limit: no documented command lists the skipped packages, so the helper's check of "nothing missing" needs `.modules.yaml` (internal to pnpm) or registry platform metadata (Q26). |
| 2. Nothing resolves from outside | **demonstrated** | No ancestor `node_modules`; Node's global folders absent; `env -i`. A global `tsc` that substitutes in Claude's normal shell is not found in the reduced environment. Negative control: two undeclared imports load in a fixture with leftovers and fail in the workspace (Q27). Limit: `/usr/bin` is on `PATH` and contains `just`; no package script calls it. |
| 3. Nx acts on the copy | **demonstrated** | A canary project exists only in the copy and is listed; every project root lies inside; Nx's state is written inside; `~/dev/.nx` unchanged; no daemon (Q28). |
| 4. Validation didn't change its inputs | **demonstrated** | A target that rewrote `lint/package.json` and exited 0 was flagged as invalid by hashing 21 protected inputs (Q28). The guard's refusal on manifest drift is shown by Q23. |
| 5. The baseline behaves as documented | **demonstrated** | With the generation step, two identical runs (43 targets: 24 pass, 18 fail, 1 no coverage, 0 invalid). Every failure is explained: either a genuine baseline failure `~/dev` shares, or `lint`'s undeclared `eslint`, which only a leftover in `~/dev` hides (Q29, Q30). The generated output matches `~/dev`'s except absolute paths in one metadata file. Limit: `web-react/.env*` weren't examined; `test` and `build` pass without them. |
| 6. `~/dev` untouched | **demonstrated** | Identical git status, file hashes, links and `.pnpm` list before and after; `~/dev/.nx/workspace-data` unchanged (Q27, round description). |

Two findings also bear on how the boundary is run:
- **One environment for every command.** pnpm records the settings an install used, and the guard refuses when a later command's settings differ. A single command with a different environment silently rewrites the record (Q25).
- **What validation exposes, it reports.** `lint` relies on an undeclared `eslint` that only a leftover in `~/dev` provides. The validation workspace is right to fail there.

**How git-ignored files are handled (decided 2026-12-08).** Git-ignored files are never copied wholesale into validation workspaces or run directories. Each is classified by purpose:
- **Generated build artifacts** are produced inside the validation workspace, by an explicit, documented generation step. For example, `cascade-compiler/generated/` comes from `cascade`'s own generation step, not from `~/dev`.
- **Environment files and secrets** are never copied into run directories. If validation needs one, that's a documented prerequisite, supplied through an explicitly controlled environment-input mechanism.
- **Other ignored files** are classified by purpose before any decision about them.

**Checking that nothing is missing (decided 2026-12-08).** The helper reads pnpm's internal `node_modules/.modules.yaml` for the list of skipped optional packages. That's a deliberate dependency on pnpm 12.26.0's format, read fail-closed ([helper.md](helper.md#modulesyaml-reader)).

## Known limits

These were accepted with the boundary (2026-12-09). Every validation report repeats them; none is hidden.

- **Environment-dependent build output is unverified.** `web-react/.env` and `.env.production` are never copied into validation workspaces. `test` and `build` pass without them, so validation doesn't need them, but whether the build *output* depends on their values isn't verified. Which variables the build reads can be investigated separately, without exposing their values.
- **The baseline's known failures.** 18 targets fail at baseline for reasons unrelated to dependencies (Q29, Q30). They're accepted as known limitations, not fixed before G0, and they're never evidence: a known failure is never reported as a pass or as successful validation. The validation runner reports each one as *known failure, unchanged* only when it fails in the same way as at baseline. A failure that changes, or a new one, counts against the group ([Baseline first and verdicts](#baseline-first-and-verdicts)).

  | Targets | Cause at baseline |
  |---|---|
  | `test` of `cascade`, `cascade-vscode`, `css-variable-completion`, `dasx`, `match-suggestions`, `project-lint`, `slice-maps`, `unfolder` | `vitest.config.ts` imports `vitest.coverage-exclude.ts`, which exists nowhere |
  | `depend-vscode:type` | TS6059: `vitest.config.ts` lies outside `rootDir` |
  | `lint:type`, `lint:test` | **`lint` imports `eslint` without declaring it.** In `~/dev` that works only through a leftover real directory, `lint/node_modules/eslint`; a clean install, and the validation workspace, correctly fail (Q27). Separately, the oxlint test expects a `lint/tsconfig.paths.json` that doesn't exist |
  | `rust-wasm-js-frontend:build` | imports `solid-js/web`, which solid-js 2 doesn't export, plus a type error in `App.tsx` |
  | `web-react` `type`, `oxlint`, `eslint` | `@adarium/lint` can't be resolved (a dangling link in `~/dev`) |
  | `web-react:knip`, `depend-frontend:knip` | unused files and dependencies reported |
  | `depend-frontend:stylelint` | no Stylelint configuration (documented) |

  `depend-frontend:test` is *no coverage* (documented). These weaken the validation of the projects concerned; fixing them is a change to `~/dev` and the user's decision.
- **Follow-up issues outside this skill's scope,** reported, not changed:
  - `cascade-compiler`'s `generate` script points above the workspace (`../..`), so it can't run as declared.
  - `~/dev`'s `cascade-compiler/generated/metadata/extension.jsonc` holds stale absolute paths (`/home/david/repos/...`).

## Which projects

A group's validation set is:
- **for G0:** every workspace project, because transitive changes can reach any of them;
- **for other groups:** every project whose manifest the group changes, plus every project that consumes one of those through `workspace:`, directly or transitively. Today a change in `lint` or `dasx` also validates `web-react` and `depend-frontend`, and a change in `cascade` also validates `web-react` and `cascade-vscode`. The dependents come from the manifests, or from `pnpm --filter "...<project>"` (Q13).

Manifests outside the workspace patterns ([rollback.md](rollback.md#the-baseline)) are never validated or changed.

## Which targets

The runner builds the matrix and runs it in **workspace-dependency order**: every project after the workspace projects it depends on through `workspace:` specifiers, ties broken by path. A dependent can import a workspace dependency's git-ignored build output (`web-react` imports `dasx`'s `dist/`). Run in another order, the dependent reads a missing or stale build, and its result depends on order rather than on the dependencies (found 2026-12-09: in alphabetical order, `web-react`'s `test` and `build` failed). Build the target matrix from each project's `scripts`, and from the "Verifying a change" section of its `CLAUDE.md` where one exists (today `depend/CLAUDE.md` and `depend/depend-frontend/CLAUDE.md`). Don't rely on `nx run-many` for this: it silently skips projects that lack a target, so a missing check would look like a pass.

| Run | Scripts | Notes |
|---|---|---|
| Yes | `type` | |
| Yes | `test` | Runs once, not in watch mode: Nx tasks get no TTY from Claude's shell (Q8, Q23). |
| Yes | `oxlint`, `eslint`, `stylelint` | Run individually when they exist, so one known failure can't hide another. If only `lint` exists, run that. |
| Yes | `knip` | Catches dependencies that became unused or missing. |
| Yes | `build` | Writes only inside the validation workspace. |
| No | `dev`, `preview`, `test:ui` | Long-running servers. |
| No | `package` | Writes a `.vsix`. |
| No | `cli`, `generate` | `cascade`'s `generate` writes generated files across the workspace. |
| No | `coverage` | Duplicates `test`. |

**A missing target is N/A, never a pass.** Every cell of the matrix is one of:
- **pass**;
- **fail**;
- **N/A**: the project has no such script;
- **known failure**: fails at baseline, or documented as failing;
- **no coverage**: a test script that runs but finds no tests. Vitest prints `No test files found` and exits 1 (Q8). This is never a pass, and it adds nothing to the project's validation strength;
- **invalid**: the target changed one of its inputs (boundary condition 4).

The plan gives each project a validation strength, so the user can judge the evidence:

| Strength | Meaning | Example (scripts as of 2026-12-07) |
|---|---|---|
| strong | `type`, `test` passing with at least one test, and `build` | `cascade`, `web-react` |
| partial | some of those | `lint` (type, test; no build); `depend-vscode` (type, build; no test); `depend-frontend` (type, build; test is no coverage) |
| build-only | only `build` | `rust-wasm-js-frontend` |
| none | no usable target | the nameless `depend/package.json` |

`depend-frontend` has a `test` script but no tests (its `CLAUDE.md`), so its test result is **no coverage**, never a pass. Its `lint` fails because there's no Stylelint config (same `CLAUDE.md`); treat that as a known failure, not evidence.

The examples reflect which scripts exist, not their results. Measured at baseline on 2026-12-08 (Q29), several of these targets fail for reasons unrelated to dependencies. Examples: eight projects' `test` (a missing coverage-config file), `web-react`'s `type`, `oxlint` and `eslint` (an unresolvable `@adarium/lint`), and `rust-wasm-js-frontend`'s `build`. A target that fails at baseline is a *known failure* and isn't evidence, so a project's effective strength comes from its baseline results.

A group that touches a *build-only* or *none* project needs the user to accept the weaker evidence explicitly when approving.

## Baseline first and verdicts

The order is: approvals, then the baseline, then the groups.

1. **Get every group approval the run needs first** ([SKILL.md](../SKILL.md#approval-tiers)). Groups that aren't approved are excluded from the run and from its validation set.
2. **Validate the baseline** once, in a validation workspace built from the baseline, over the union of the approved groups' validation sets.
3. **Then, for each group in plan order,** validate its approved state in its own workspace, and apply it only if validation holds.

Judge every group against that baseline:

| Baseline | After group | Verdict |
|---|---|---|
| pass | fail | **Regression.** Attributed to the group: `validation-failed`. Offer to hold it back, exclude part of it, or investigate. |
| fail | fail | **Known failure, unchanged** when its failure signature matches the baseline's: the normalised error lines, with paths, timings and colours removed, stack frames inside `node_modules` dropped, and versioned store paths (`.pnpm/<name>@<version>…`) normalised. A tool's own internals change whenever that tool is updated; the failure doesn't (found in the stage 7a preflight: `rolldown` 1.3.4 → 1.4.0 changed only the frames of eight unchanged test failures). Reported, never counted as a pass or as evidence. A **different** failure is a *changed failure* and counts against the group, like a regression. |
| fail | pass | Report it (welcome, but worth knowing). |
| N/A | N/A | Report it as a coverage gap. |
| no coverage | no coverage | Report it as a coverage gap. Not evidence either way. |
| pass | no coverage | **Regression.** Tests stopped being discovered. |
| any | invalid | Not a result. Stop and investigate the target's side effect. |

## How to run

- `depstate validate` runs everything ([helper.md](helper.md#commands)). In the validation workspace's root it runs `./nx run <project>:<target> --skip-nx-cache --output-style=static`, one project and target at a time, so each result is attributable; workspaces without Nx use `pnpm --filter ./<project> run <target>`. Every command uses the reduced environment ([condition 2](#the-isolation-boundary)), with `NX_WORKSPACE_ROOT_PATH` set to the workspace.
- Don't validate while an apply or restore step is running.
- **Nx's two caches:**
  - **The task (computation) cache:** Nx replays an earlier result when a task's input hash matches. A replayed pass is no evidence about the current dependencies, so `--skip-nx-cache` is always used.
  - **The project graph:** which projects exist, and their targets (inferred from package scripts) and dependencies. In a validation workspace Nx builds its own, inside the copy. Compare `./nx show project <p> --json` targets with the scripts you read; if they disagree, stop and report.

## Post-install checks

These run after every install:
- the **rehearsal**, in a validation workspace;
- an **apply**, in `~/dev` (the postcheck);
- a **restore**, in `~/dev`.

Stop at the first failure. In `~/dev`, a failure puts the group in `postcheck-failed`.

1. **Files:** the dependency files are byte-identical to the state just installed. `pnpm-workspace.yaml` and the root `package.json` are unchanged.
2. **Sync:** `pnpm install --frozen-lockfile --lockfile-only --offline` exits 0. On exit 1, the message gives the cause (Q5).
3. **Skill links:** every pnpm-managed link in `.claude/skills/` must exist and resolve (available, read-only). Silence is never a pass: the check prints each link it inspects. It fails when the directory, either marker of the `# pnpm` block in `.claude/skills/.gitignore`, the block's entries, or a listed link is missing.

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

   In a validation workspace, run it from the workspace's root instead of `~/dev`. It passes only if it exits 0 **and** the names it inspected are exactly the links [known-constraints.md](known-constraints.md) KC-005 lists. pnpm writes both the links and the block, so a link removed together with its block entry would otherwise go unnoticed; a missing or extra name means stop. Report any `NOTE` line.
4. **Peers:** `pnpm peers check --lockfile-only` (available) shows no issue the baseline didn't have.
5. **Build permissions:** `pnpm permissions list` (available) and `pnpm ignored-builds` show nothing newly awaiting approval. Never approve, deny or skip it.
6. **Installed links (in `~/dev` only):** every project, root, hoisted and skill link in the rehearsal of the same state exists in `~/dev` with the same target. Links `~/dev` has beyond those must be among the leftovers recorded at baseline ([rollback.md](rollback.md#the-baseline)), or orphans of versions this run replaced. Anything else is unexpected.
7. **Extension types vs engines:** in every VS Code extension, the minimum of `@types/vscode` must not exceed the minimum of `engines.vscode` ([known-constraints.md](known-constraints.md) KC-004, *inferred*). This is a static comparison of the manifests. Note that KC-004 has a declared version mismatch at baseline (`^1.146.0` against `^1.134.0` everywhere). Report it as a baseline condition. If the packaging incompatibility is confirmed, the options are an `engines` decision (Tier 3) or holding `@types/vscode` back.

Auto-installed peers and other compatibility flags are judged at plan time, from the semantic diff ([classification.md](classification.md#g0-the-routine-refresh)). After an install, check 1 confirms that exactly the approved state was installed.
