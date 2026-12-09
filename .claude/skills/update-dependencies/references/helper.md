# The depstate helper

`scripts/depstate.mjs` is the part of the skill that keeps state. It:
- records the baseline;
- builds previews and validation workspaces;
- writes approved files into `~/dev` and restores them;
- tracks each group's state across sessions.

Claude runs it; the user approves what it does.

This reference owns the helper's command interface, its run-state layout and the group state transitions. What the run owns, and how the journal and restores behave, is in [rollback.md](rollback.md). What validation must establish is in [validation.md](validation.md).

**Status: stages 3 to 6 implemented (2026-12-08 to 2026-12-09):** every command below except `migration-plan` (stage 9). Stage 5's apply and restore machinery is tested on disposable fixtures only; it has not been used on `~/dev`, and G0 stays unavailable until stage 7 enables it.

## Principles

- **State, not resolution.** pnpm resolves and installs; the helper decides when, where and with which inputs, and records the result. It runs only the pnpm commands listed under [pnpm commands it runs](#pnpm-commands-it-runs), always with the [command environment](../SKILL.md#command-environment).
- **Node built-ins only, and no YAML parser.**
  - Lockfile semantics come from `pnpm list -r --lockfile-only --json --depth Infinity` ([pnpm-behaviour.md](pnpm-behaviour.md) Q24), package metadata from `pnpm view`, and identity from byte hashes.
  - A declared parser dependency is a fallback, to be proposed only if stage 3's tests show that `pnpm list` misses something the semantic diff needs. Even then, the helper must not depend on the workspace's own `node_modules`, which it may be in the middle of restoring.
- **Content, not timestamps.** Every comparison uses the sha256 of a file's content, or a symlink's target text. Modification times are reported as diagnostics, never used as evidence.
- **Narrow writes.** The helper writes into its run directory and its preview and validation workspaces. In `~/dev`, it writes only the files of an approved group, or of a restore target, through the journal ([rollback.md](rollback.md#write-safety)).
- **One writer per run.** A lock file in the run directory records the holder's process ID. While it exists, every command except `status` refuses. A lock whose process is no longer running means a command was interrupted. The helper reports it as stale and never removes it itself: inspect the run with `status`, then remove the lock by hand.
- **Fail closed.** An unexpected error, an unrecognised file format or damaged run state ends the command with exit 3, and nothing it produced is trusted.

## pnpm commands it runs

| Where | Commands |
|---|---|
| Preview workspace | `update -r --lockfile-only ['!<name>' …]` (G0); `--filter <project> update <pkg>@<x.y.z> --lockfile-only` (investigated groups); `list -r --lockfile-only --json --depth Infinity` |
| Validation workspace | `install --frozen-lockfile`, with the store at `~/.cache/claude-update-dependencies/store`; validation targets through `./nx` ([validation.md](validation.md#how-to-run)) |
| `~/dev`, changing it | `install --frozen-lockfile`, after an apply or restore has written the approved files. It uses the store `~/dev` is already installed with, never the skill's store. |
| `~/dev`, read-only | `--version`; the sync check `install --frozen-lockfile --lockfile-only --offline`, repeated without `--offline` when the metadata cache is cold (Q5); `list -r --lockfile-only --json --depth Infinity`; `ls -r --depth -1 --json`; `peers check --lockfile-only`; `permissions list`; `view`. From stage 5 also `ignored-builds`, whose read-only behaviour stage 5 must confirm first. |

In `~/dev`, pnpm runs with the workspace's own settings: the helper removes the skill's `PNPM_CONFIG_*` settings from the environment and closes stdin ([SKILL.md](../SKILL.md#command-environment)). Before any pnpm command, `init` and `diff workspace` compare the root `packageManager` pin with the lockfile's by reading the files ([Reading the lockfile's pnpm pin](#reading-the-lockfiles-pnpm-pin)). The fixture tests show, by hashing the whole fixture tree before and after, that these commands write nothing in the workspace.

The helper refuses to run a resolving command (`update`, `add`, a non-frozen `install`) whose working directory is inside `~/dev`. It also refuses an Nx command whose `NX_WORKSPACE_ROOT_PATH` doesn't name the workspace it's acting on.

## Run state

Each run has its own directory outside the repository, so it never appears in `git status`, `just push` can't commit it, and it survives across sessions.

```
~/.local/state/claude-update-dependencies/<run-id>/   run-id = YYYYMMDD-HHMMSS
  run.json                 groups, states, approvals, hashes, operations
  lock                     current writer (process ID, command, start time)
  plans/v<N>.md            each recorded plan version, read-only, never overwritten
  baseline/files/          copies of the dependency file set as adopted
  baseline/record.json     inventory, git state, hashes, file: targets, installed links, leftovers
  baseline/list.json       pnpm list --lockfile-only output at baseline (for the semantic diff)
  baseline/rebased/<k>/    a file adopted with `ack --rebaseline`, and a fresh list.json when it's a manifest or the lockfile
  previews/<g>/<n>/        attempt n of group g; attempts are numbered and never overwritten
    ws/                    preview workspace: dependency files only
    preview.json           base, spec, commands, exit, classified outcome, result hashes, preview hash
    pnpm.log               pnpm's output
    base-list.json, list.json  pnpm list output before and after, in the copy
    diff.json              semantic diff against the base
  checkpoints/<op-id>/     the dependency files (and installed snapshot) before one apply
  partial/<g>/<op-id>/     what a failed or interrupted install left behind: pnpm.log, state.json
  bin/                     private node, npm and pnpm links: the reduced environment's PATH
  validation/<label>/ws/   validation workspace (kept until `vws discard`; never discarded automatically)
  validation/<label>/vws.json  state, state id, Nx mode, what was copied
  validation/<label>/results.json  rehearsal, generation, boundary conditions, matrix, comparison, limits
  validation/<label>/logs/ rehearsal, generation and one log per target
  journal/<op-id>.json     per-file actions and stage of one apply or restore
```

The baseline's contents are defined in [rollback.md](rollback.md#the-baseline).

**Integrity.** `init` writes in an order an interruption can be detected from:
1. It creates the run directory exclusively; an existing run is never overwritten.
2. It takes the lock.
3. It writes `run.json` with status `initialising`.
4. It writes the baseline copies, then `list.json` and `record.json`.
5. It checks that no dependency file changed during the capture.
6. Only then does it write `run.json` with status `ready` and the sha256 of `record.json` and `list.json`.

Every other command refuses a run that isn't `ready`, whose record or list doesn't match its recorded hash, or whose baseline copies don't match the record. `DEPSTATE_STATE_DIR` overrides the state directory, which must lie outside the workspace; the tests use this.

## Commands

Run it as `node ${CLAUDE_SKILL_DIR}/scripts/depstate.mjs <command> [options]`. Every command takes `--run <id>` (except `init`) and `--json`. `init` also takes `--root <path>` (default: git's top level for the current directory) and `--run-id <id>` (default: the current time). `DEPSTATE_PNPM` names the pnpm binary (default: `pnpm` on `PATH`).

| Exit code | Meaning |
|---|---|
| 0 | done |
| 1 | a check found differences, or a failed outcome was recorded |
| 2 | usage error |
| 3 | refused by the state machine or the run lock |
| 4 | conflict that needs the user |

| Command | What it does | Stage |
|---|---|---|
| `init` | Creates the run and records the baseline. All read-only checks run first, so a refusal leaves no run behind. **Exit 3** on: a workspace root without `pnpm-workspace.yaml`; a pin that disagrees with the lockfile's (checked before pnpm runs); a pnpm version other than 12.26.0; an unrecognised `.modules.yaml`; a sync check that can't decide. **Exit 4** on: a manifest inventory disagreement; a missing `file:` target; a lockfile out of sync with the manifests or a drifted `file:` target (the cause is reported, Q5); a dependency file that changed during the capture (the run stays `initialising`). | 3, done |
| `status` | Without `--run`: every run in the state directory and its status. With `--run`: status, lock holder, integrity of the run state, a baseline summary (dependency files, pre-existing dirty files, `file:` targets, leftovers), acknowledgements, groups and operations. Exit 1 if the run is incomplete, damaged or locked. | 3, done |
| `check [--against baseline\|checkpoint:<g>\|state:<g>]` | Compares the live workspace with the baseline: dependency files, `file:` targets' dependency fields, watched files, the manifest scan, pre-existing dirty files, new changes in `git status`, and the installed links, store directories and nested stores. Exit 1 lists every difference by kind; acknowledged paths are listed separately. `--against` other than `baseline` waits for stage 5. | 3, done for `baseline` |
| `ack <path> --reason <text> [--rebaseline]` | Records the user's acknowledgement of changes under a path made outside the run; `check` then reports them as acknowledged. Refuses a path that is, or contains, a dependency file. `--rebaseline` adopts the current content of one dependency file into the effective baseline (for example, after the user approved a build themselves). It's stored as a numbered overlay in `baseline/rebased/<k>/`, and the recorded baseline is never rewritten. A manifest or lockfile is adopted only if the sync check passes. Every group becomes `needs-replan`. | 3, 4, done |
| `diff <state> [--against <state>]` | The semantic diff between two dependency states, described in [Semantic diff](#semantic-diff). States: `baseline` (the effective baseline), `workspace` (the live workspace, read-only), `state:<g>` (group g's current successful preview). `--against` defaults to `baseline`. `--no-metadata` skips the registry queries; the flags that need them are then listed as unevaluated. | 3, done |
| `preview <g> --spec <file> [--base <baseline\|g'>] [--no-metadata]` | Refuses unless `~/dev`'s dependency files still match the effective baseline. Copies the base state into a new attempt directory, runs pnpm there with the preview environment, classifies the outcome, and records the diff and the preview hash. Exit 0 when the outcome is ok, 1 for any other outcome (the group becomes `preview-failed`). Re-previewing a group voids its approval and puts every later group in `needs-replan`. | 4, done |
| `approve <g> --preview <hash> --quote <text>` | Records an approval; `--quote` holds the user's own words. Exit 4 if the hash isn't the group's current preview, or if `~/dev`'s dependency files changed. Exit 3 unless the group is `previewed`, its chain is intact, and its preview files still match their recorded hashes. | 4, done |
| `defer <g> --quote <text>` | Records the user's decision to leave a group out of this run, with their words and the preview it set aside. Only for a `planned`, `previewed`, `preview-failed` or `needs-replan` group with no later group. A deferred group is never previewed, approved or applied again in this run; later groups build past it, on the last group that isn't deferred or on the baseline. Changes nothing in `~/dev`. Added 2026-12-09, so investigated groups needn't wait for a routine refresh the user chose not to validate. | 4+, done |
| `vws create <label> --state <baseline\|state:<g>>` | Builds a validation workspace for a state: copies the source (refused unless `~/dev` matches the effective baseline, acknowledged paths aside), writes the state's dependency files, copies `file:` targets and Nx's launcher state, then runs the rehearsal install and the [generation steps](validation.md#generation-steps). A label is never reused. | 6, done |
| `vws verify <label>`, `vws run <label> <project:target>`, `vws discard <label>` | Re-checks the [boundary conditions](validation.md#the-isolation-boundary) on an existing workspace; runs one matrix target; deletes only the workspace copy, keeping `results.json`, `vws.json` and the logs. | 6, done |
| `validate <label> --state <baseline\|state:<g>> [--against <baseline-label>]` | All of `vws create`, then the boundary conditions, the matrix in [dependency order](validation.md#which-targets) with an input check around every target, and a final check that `~/dev` is untouched. Writes `results.json`. A group needs `--against`, a validation of the current baseline, and must be approved; its state becomes `validated`, `validation-failed` or `rehearsal-failed`. Exit 0 when the baseline run met the boundary or the group is validated, 1 otherwise. | 6, done |
| `compare <baseline-label> <label>` | The verdict for each cell against the baseline ([validation.md](validation.md#baseline-first-and-verdicts)), and the overall verdict: `validated`, `validation-failed` or `invalid`. Unchanged known failures are listed separately and never counted as passes. | 6, done |
| `plan record --file <plan.md>`, `plan list` | Records the plan as shown to the user as the next immutable version, binding the plan text (sha256) to every group's current preview hash. Approvals bound to an older version become void; those groups go back to `previewed` (their previews stand). | 4+, done |
| `apply <g> [--resume <op-id>\|--retry-install]` | Applies a `validated` group whose approval names the current preview and the current plan version, after every earlier group is `complete`. `~/dev` must match the run's owned state exactly; the validation workspace must still exist (the postcheck compares with it). Then: checkpoint, journaled writes, `pnpm install --frozen-lockfile`, immediate capture on failure (`partial`), then the post-install checks (`complete` or `postcheck-failed`). `--resume` continues an interrupted apply; `--retry-install` re-runs the install of a `partial` group after the user's own action, if no file changed since. | 5, done |
| `capture-partial <g>` | For an apply interrupted *during* the install (the process ended before it could capture): records the state and marks the group `partial`. | 5, done |
| `restore-plan --to <baseline\|checkpoint:<g>>`, `restore --to … --token <t>`, `restore --resume <op-id>` | A restore as a dry-run plan (per file: restore, delete, none or refuse) with a token, its execution, and its resumption ([rollback.md](rollback.md#restoring)). | 5, done |
| `migration-plan <g> --files <list>` | A migration group's ownership list: for each file, the pre-change hash, the proposed content and the diff. Dependency files may not appear. | 9 |

A *state* is `baseline` or the approved result of a group, written `state:<g>`.

## Version-specific readers

Two inputs have no documented pnpm interface, so the helper reads them directly. Both readers accept exactly what pnpm 12.26.0 writes and **fail closed** on anything else. A change of pnpm version therefore stops the helper, rather than letting it misread. Re-verifying a new pnpm version ([pnpm-behaviour.md](pnpm-behaviour.md)) includes these readers and their fixtures.

### `.modules.yaml` reader
`node_modules/.modules.yaml` is pnpm's internal record of an install. In pnpm 12.26.0 it's JSON despite its name. Its `skipped` list holds the optional packages pnpm didn't install on this platform. No documented command lists them (Q26), and the installed package set can only be checked against the lockfile with them.

Using this file was decided on 2026-12-08 as a deliberate, version-specific implementation detail. It isn't a claim that the file is a public API. The reader is `scripts/lib/modules-yaml.mjs`. It requires:
- JSON with `packageManager` exactly `pnpm@12.26.0`;
- `layoutVersion` 5, `nodeLinker` `isolated` and `virtualStoreDir` `.pnpm`;
- `skipped`: an array of `name@version` strings.

Any other format refuses with exit 3 and names the mismatch; it's never read as an empty or successful result. `init` reads the file before pnpm does, so the refusal is precise. The committed fixture `scripts/test/fixtures/modules-yaml-pnpm-12.26.0.json` is a real file from that version, with its store path replaced and three `skipped` entries of the observed form.

### Reading the lockfile's pnpm pin
Q6 shows that, if the root `packageManager` and the lockfile's `packageManagerDependencies.pnpm` disagree, the first pnpm command of any kind rewrites `pnpm-lock.yaml`. So the pins are compared before pnpm runs. `scripts/lib/pnpm.mjs` (`readLockfilePnpmPin`) reads only the fixed four-line block pnpm 12.26.0 writes in the lockfile's first YAML document, by pattern. It's not a YAML parser. If the block isn't there exactly once, the pin can't be confirmed and `init` refuses.

## Previews and approvals

A preview is pnpm's resolution of one group, made in a copy of its **base**: the baseline for the first group, otherwise the preceding group's approved result. Previews therefore form a chain in plan order.

**Specs.**
- **G0:** `{"kind": "refresh", "exclude": ["<name>", …]}`, run as `pnpm update -r --lockfile-only` with a `'!<name>'` selector for each exclusion.
- **Investigated group:** `{"kind": "set", "changes": [{"project": "<name>", "package": "<pkg>", "version": "<x.y.z>"}, …]}`, run as one filtered exact-version update per project.

**Outcomes.** `preview` classifies the result as one of:
- **ok;**
- **peer conflict** (`ERR_PNPM_PEER_DEP_ISSUES`, naming the package);
- **immature version** (`ERR_PNPM_NO_MATURE_MATCHING_VERSION`);
- **configuration write:** `pnpm-workspace.yaml` or the root `package.json` changed. That invalidates the preview, whatever the exit code;
- **other.**

What to do with each is in [classification.md](classification.md#g0-the-routine-refresh).

**Preview hash.** The sha256 of the base identifier (the baseline record's hash, or the base preview's hash), the spec, and each result file's path and content hash. Identical inputs and results give the same hash.

**Approval.** `approve <g> --preview <hash> --plan <version> --quote <text>` records the group, the preview hash, the plan version, the user's words and the time. The plan version must be the current one and must show this group with this preview; the group's base must itself be approved (or further on). An approval is **void** when:
- a new plan version is recorded;
- the preview is regenerated;
- any preview earlier in the chain changes;
- the base state changes in `~/dev`, which `check` detects. A rebaseline with `ack --rebaseline` counts as a change.

A void approval puts the group in `needs-replan`.

**Deferral.** A group the user sets aside with `defer` leaves the chain: the next group's base is the last group that isn't deferred, or the baseline. So a deferred G0 lets an investigated group be previewed, approved and applied against the exact baseline, and none of G0's changes are in it. Deferral is final for the run, because reinstating a group in front of approved or applied groups would change their base.

## Semantic diff

`diff` compares the `pnpm list` output of two states and adds registry metadata (`pnpm view <pkg>@<version> peerDependencies peerDependenciesMeta engines deprecated --json`) for the packages that changed. A query that fails leaves its flags unevaluated, never clear. The implementation is `scripts/lib/listdiff.mjs`. It reports:
- **direct changes** per project and dependency type, taken from the top level of each project's tree, with the manifest specifier change. A *peer-resolution* change (same version and specifier, only the resolved peer moved) is listed separately and carries no version flags;
- **transitive changes:** packages added, removed or moved that aren't direct dependencies of any project;
- **peer resolutions:** a store path suffix such as `react-dom@18.3.1_react@18.3.1` shows which peer a package resolved to. An **auto-installed peer** is a non-optional peer that the changed version *newly* requires (the old version didn't) and the importing project doesn't declare (Q17). A peer that was already required and undeclared at the base is a baseline condition and isn't flagged again.
- **flags:** toolchain package; peer-range change; new or removed package; auto-installed peer; engines change (the flag says the new version's `engines` differs; the plan states whether that narrows what the project supports); deprecation; an excluded name appearing at a new version (Q20).

## Group states

Dependency groups and, from stage 9, migration groups use the same states. Each group records its state in `run.json`, with the time and the command that set it.

| State | Reached by | `~/dev` changed? | What can happen next |
|---|---|---|---|
| `planned` | the plan lists the group | no | `preview` |
| `previewed` | `preview` outcome *ok* | no | `approve`; re-preview with other exclusions |
| `preview-failed` | any other preview outcome | no | exclude and re-preview, or hold back (a finding, not a failure of the run) |
| `deferred` | `defer`, on the user's words | no | nothing in this run: it stays deferred through rebaselines, re-previews and rollbacks of other groups. Apply's plan-order check treats it as satisfied. Its changes come back, re-resolved, in a later run. |
| `approved` | `approve` | no | rehearsal |
| `rehearsal-failed` | the validation workspace's frozen install failed, for example on a build awaiting approval | no | report; the user's action; re-preview if the action changed a recorded file |
| `validation-failed` | a regression against the baseline, or a boundary condition that doesn't hold | no | hold back, exclude, investigate. Nothing to roll back. |
| `validated` | validation found no regression and the boundary held | no | `apply` |
| `checkpointed` | `apply` took the checkpoint | no | the write |
| `applying` | the journaled write and the frozen install are running | being written | finishes as `applied` or `partial`; if interrupted, see [Interruptions](#interruptions) |
| `partial` | a write failed, or the frozen install exited non-zero or was interrupted; the state is captured | yes | `restore` to the checkpoint, or `apply --retry-install` after the user's own action |
| `applied` | the files equal the validated state and the install exited 0 | yes | `postcheck` (run automatically) |
| `postcheck-failed` | a post-install check failed in `~/dev` | yes | `restore`, or investigate |
| `complete` | the postcheck passed | yes | the next group |
| `needs-replan` | an earlier group in the chain was re-previewed, rolled back or left incomplete, or the group's approval became void | depends | re-preview, approve again, validate again. Research results are kept. |
| `rolling-back` | a restore that includes the group is running | being written | `rolled-back`, or resume the restore |
| `rolled-back` | that restore completed | restored | later groups become `needs-replan` |

A **migration group** (stage 9) also records its ownership list. A dependency group and its migration group form one **validation unit**: they're validated together, in their combined state, while approval, apply and rollback stay per group, and rollback runs in reverse application order.

## Write boundaries

What each kind of command may write:
- **In `~/dev`, only `apply` and `restore`, and only:**
  - the files of the recorded dependency set (workspace manifests, `pnpm-lock.yaml`; a group never changes `pnpm-workspace.yaml`, the root `package.json` or `.npmrc`, and `apply` refuses a preview that would);
  - one atomic write per file (temporary file in the same directory, fsync, rename, the file's mode kept), each only if the file still has the hash the journal expects; never through a symlink or a symlinked parent;
  - `node_modules` and the pnpm-managed skill links, through `pnpm install --frozen-lockfile` with `~/dev`'s own settings.
- **Never in `~/dev`:** pre-existing changes outside the dependency set; any file outside it; git state. A pre-existing change *inside* a dependency file is part of its baseline copy, so it survives an apply (the preview was built from it) and a restore (the baseline copy is restored).
- **Everything else** writes only inside the run directory.

## Interruptions

Every command first looks for an operation left unfinished, or a group part-way through an apply (`applying`, `partial`, `postcheck-failed`, `rolling-back`). Until it's recovered, only `status`, `check`, `diff`, `apply --resume`, `apply --retry-install`, `capture-partial`, `restore-plan` and `restore` run:
- **An `init` left in `initialising`** (stage 3). The run can't be used: every command except `status` refuses it. Start a new run; the helper never deletes the old one.
- **An apply left in `applying`.** Only `status`, `capture-partial`, `apply --resume`, `restore-plan` and `restore` are allowed. An interrupted step can't be skipped.
- **A restore left in `restoring`.** Only `status` and `restore --resume` for that restore are allowed.

Resumption verifies every journal entry before writing anything ([rollback.md](rollback.md#interrupted-writes)).

## Testing the helper

- Tests run with `node --test 'scripts/test/*.test.mjs'` from the skill's directory. Set `DEPSTATE_PNPM` to a pnpm 12.26.0 binary if `pnpm` on `PATH` isn't that version; the integration tests skip when none is available.
- `scripts/test/unit.test.mjs` needs no pnpm and no network. `scripts/test/cli.test.mjs` runs the helper as a subprocess against fixtures.
- Fixtures are generated at test time by `scripts/test/fixtures.mjs`. They're built in a temporary directory, with an isolated pnpm store, cache and state, and never touch `~/dev` or its `node_modules`.
  - The base fixture: two projects linked by `workspace:*`, a git-ignored `file:` target, and a lockfile resolved "as of" 2023-01-01 with `referenceTime`.
  - It's built once (which needs the network) and cached in `$TMPDIR/depstate-test-cache-v1`.
  - No fixture `package.json` is committed under `~/dev`: the inventory's filesystem scan would find it.
- `DEPSTATE_STORE_DIR` sets the validation workspaces' pnpm store (default `~/.cache/claude-update-dependencies/store`). The following are test-only:
  - `DEPSTATE_TEST_PASSTHROUGH` names variables, such as the isolated pnpm cache, let through the reduced environment;
  - `DEPSTATE_TEST_GENERATION` replaces the built-in generation steps;
  - `DEPSTATE_TARGET_TIMEOUT_MS` caps each target (default 15 minutes).
- `DEPSTATE_FAULT=<point>` (test-only) makes `init` fail at a named point (`init:after-copies`, `init:after-record`), to leave the state an interruption there would.
- Each stage adds failure-injection tests for what it builds:
  - **stage 3 (26 tests):**
    - clean capture;
    - existing run state not overwritten;
    - pre-existing dirty files;
    - missing and changed files;
    - a missing, drifted or changed `file:` target;
    - changed installed links;
    - leftovers (real directories, dangling links, orphans, nested stores);
    - a malformed or foreign `.modules.yaml`;
    - interrupted `init`, a stale lock, tampered record and copies;
    - a pin mismatch, refused before pnpm runs;
    - `ack`;
    - `diff` against an updated workspace;
    - later-stage commands refused;
    - plus unit tests: the readers, pattern expansion, inventory disagreement, sync-check causes, path safety, the semantic diff (direct vs transitive, peer resolution, every flag, unevaluated flags, reordering).

  - **stage 4 (17 tests):**
    - on the named fixtures `peer-conflict`, `excluded-name` and `auto-installed-peer` (`scripts/test/fixtures.mjs`): a peer conflict with its suggested exclusion, then a successful re-preview; an excluded name reappearing, and flagged; an auto-installed peer flagged only when newly required (real registry metadata); an immature exact version failing cleanly with no configuration write;
    - an approval bound to the exact hash and voided by a re-preview; identical inputs giving the identical hash; the chain (G1 on approved G0, re-previewing G0 puts G1 in `needs-replan`, a second refresh refused);
    - a changed workspace blocking previews and approvals until `ack --rebaseline`;
    - a preview changed after the fact refused;
    - unit tests: spec validation, commands, outcome classification (including configuration writes and unexpected files, which have no natural fixture), the working-directory guard, the chain rules;
  - **stage 5:** a kill at each journal entry; a failed write; a stale base; an unexpected change between steps; `ERR_PNPM_IGNORED_BUILDS` during the frozen install (captured, nothing approved, `pnpm-workspace.yaml` byte-identical); an offline install with a cold store; an interrupted restore; symlink restoration;
  - **stage 5 (11 tests, on the installed `apply` fixture with a pre-existing change in a dependency file and in another file):**
    - a complete apply: files byte-identical to the preview, nothing else changed (`.git` included), the pre-existing changes kept, `check` clean against the new owned state;
    - restore to the baseline: the exact baseline files and links back, the replaced version an orphan, `check` clean;
    - refusals that write nothing: not validated, a stale approval (superseded plan), an unexpected change;
    - an interruption after a write (resume, and a changed file stopping the resume) and after a rename before the journal update;
    - restore instead of resume;
    - a failed install (an injected `ERR_PNPM_IGNORED_BUILDS`): captured, permissions untouched, then retried or restored;
    - an interruption during the install (`capture-partial`, retry);
    - an interrupted restore resumed;
    - a failed postcheck;
    - a restore plan refusing a changed file.

    Plans: immutable versions, approval bound to the current one, voiding, a damaged plan refused;
  - **stage 6 (19 tests):** on the `validation` fixture (scripts with known outcomes) and the `build-approval` fixture:
    - a baseline run with the expected matrix;
    - a group validated with two unchanged known failures listed;
    - a changed failure, with both signatures;
    - a regression in a later group;
    - a target that rewrites a protected input (`invalid`);
    - the guards: group state, missing `--against`, a changed workspace, a reused label;
    - the boundary check catching an extra store directory, an escaping link and `node_modules` above the workspace;
    - a rehearsal needing a build approval, approving nothing;
    - generation-step write checks;
    - `vws run` and `vws discard`;
    - unit tests: every cell verdict, the overall verdict, failure signatures, dependency order.

    The phantom-import negative control was demonstrated in stage 2 (Q27). On the real workspace (2026-12-09), two runner baseline runs reproduced the stage 2 matrix exactly, and compared with each other as `validated`, with all 18 known failures unchanged.
- **Acceptance for every stage:** a hash of the whole fixture tree, taken before and after, shows no write outside the recorded set. Run against `~/dev`, a read-only command leaves `git status` and every recorded hash unchanged.
