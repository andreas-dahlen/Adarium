# Run state, ownership and rollback

The skill must be able to undo exactly what it did, and nothing else, even though the working tree usually holds uncommitted work when a run starts and the user may keep working during it. This reference defines what a run records, what it owns, how a step that fails halfway is recovered, and the rules every restore follows. It covers phases 1, 6 and 8 of [SKILL.md](../SKILL.md).

Everything here depends on the helper `scripts/depstate.mjs` in the skill's own directory (`~/dev/.claude/skills/update-dependencies/scripts/`), which doesn't exist yet. The helper and its commands are **[stage 2]**; rollback as a skill mode is **[stage 4]**. Until then, **don't restore anything by hand, and never with git**. If something needs undoing before stage 4, describe the situation to the user and let them decide.

## Run state

Each run has its own directory outside the repository, so it never appears in `git status` and `just push` (`git add --all`) can't commit it. It also survives across sessions.

```
~/.local/state/claude-update-dependencies/<run-id>/   run-id = YYYYMMDD-HHMMSS
  run.json          baseline record, groups, approvals, hashes, state machine
  plan.md           the approved plan
  baseline/         copies of the dependency file set as adopted
  checkpoints/<n>/  copies taken before group n
  checkpoints/<n>/partial/   copies of what a failed step left behind
  validation/<n>/   outputs snapshot and results for group n
  journal/          one file per restore, updated as each file is restored
```

## The baseline

The working tree at the start of a run is adopted as the baseline as-is. The user doesn't need to commit or clean anything first. Rollback returns to this baseline, never to HEAD.

### Manifest inventory
The helper builds the set of manifests from three sources and compares them:

- **A:** `pnpm ls -r --depth -1 --json`, which is what pnpm considers the workspace (**[stage 2, Q13]**).
- **B:** its own expansion of the `packages:` patterns in `pnpm-workspace.yaml`: literal paths, `*`, `**`, `!` negations. It uses a minimal parser for that one block and **fails loudly** on any structure it doesn't understand, rather than guessing.
- **C:** a filesystem scan for `package.json` outside `node_modules/` and `.git/`.

Every disagreement is reported. What happens to each manifest:

| Where it was found | What happens |
|---|---|
| In both A and B (the workspace) | Fully protected: copy, hash, git state. May be changed by approved groups. |
| In A but not B | **Stop before planning.** pnpm treats it as a workspace project, but the helper's expansion of the patterns doesn't match it. Either pnpm sees the workspace differently, or the helper's pattern handling is wrong. |
| In B but not A | **Stop before planning.** The patterns match it, but pnpm doesn't treat it as a workspace project. |
| Only in C (outside the workspace) | Hashed and reported. A change to one stops the run. The skill never changes it. |

The helper never proceeds while its inventory disagrees with pnpm's workspace inventory. A and B must list the same manifests before any plan is made.

Examples the scan already finds (2026-12-07):

| Manifest | What's unusual |
|---|---|
| `depend/package.json` | Untracked, no `name`, matched by `'*'`. |
| `ad-web-launcher/archive/web/package.json` | Tracked, but outside every pattern. Its `.gitignore` entry points to a stale `/repos/...` path. |
| `rust-wasm-js/rust/pkg/package.json` | Git-ignored wasm-pack output, consumed through `file:`. |
| `.nx/installation/package.json` | Git-ignored; Nx's own install. |

### What the baseline records
- **Dependency file set:** every workspace manifest, `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `.npmrc` (recorded as *absent* when missing), the pnpm-managed links in `.claude/skills/`, and the generated-output list ([validation.md](validation.md#generated-outputs)). For each path:
  - whether it exists;
  - its git state (`tracked-clean`, `tracked-modified`, `tracked-staged`, `untracked`, `ignored`, `absent`);
  - type (file or symlink), mode, sha256, and the symlink target text;
  - a copy under `baseline/`.
- **Watched only (hash, never restore):** `.github/workflows/*`, and the manifests outside the workspace.
- **Pre-existing dirty files, across the whole repo:** every path that is modified, staged or untracked (not ignored) at baseline is **hashed**, whether or not it has anything to do with dependencies. Git status alone can't distinguish "still dirty" from "dirty and edited again"; the hash can. These files are never copied or restored.
- **Whole-repo git status:** `git --no-optional-locks status --porcelain=v2 -z --untracked-files=all`. A path that was clean at baseline and appears in a later status has changed.

## What the run owns

Each recorded path has a chain of states: baseline → post(group 1) → post(group 2) → …. The run owns only the transition from each checkpoint to the post state it recorded after a successful step. Concretely:

- A file that was already dirty at baseline (for example today's `ad-web-launcher/web-react/package.json`) keeps those changes in its baseline copy. Rolling back returns it to *that* content, with the user's changes intact.
- A file the run created (absent at baseline) is deleted on rollback, and only if its hash still matches the run's record.
- Changes to non-dependency files are never owned. If one appears, it's concurrent work: stop and ask. The user may acknowledge a path (such as `depend/src/`) as their own ongoing work for the rest of the run; that acknowledgement is recorded in `run.json`.

## Group state machine

Each group in `run.json` moves through:

- Normal path: `planned` → `approved` → `checkpointed` → `applying` → `recorded` → `validated` (or `validation-failed`).
- Failure path: `applying` → `partial` (via `capture-partial`).
- Rollback path: `rolling-back` while a restore that includes the group is in progress, then `rolled-back` once that restore has completed.

A restore also has its own record in `run.json`, with the restore ID, target, plan token, journal file and status: `restoring` → `files-restored` → `complete`.
- `restoring`: the journal isn't finished.
- `files-restored`: every journal entry is done and verified; the follow-up install hasn't run yet.
- `complete`: the install and post-install checks have run.

Every helper command first looks for two kinds of interruption:
- **A group left in `applying` with no `recorded` entry.** That means pnpm failed, was killed, or the session ended mid-step. Until it's resolved, the helper refuses everything except `status`, `capture-partial`, `restore-plan` and `restore`. An interrupted step can't be skipped.
- **A restore left in `restoring`.** Until that restore is finished, the helper refuses everything except `status` and `restore --resume <restore-id>` for that same restore. That includes new or continued update groups, checkpoints, records, `capture-partial`, new restore plans and the `outputs-*` commands. See [Interrupted restore](#interrupted-restore).

## Helper commands (planned, [stage 2])

| Command | Purpose |
|---|---|
| `init` | Record the baseline described above. |
| `check` | Compare everything recorded with the current state. Exits non-zero and lists differences. |
| `checkpoint <n>` | Copy the dependency file set before group *n*. |
| `record <n> --allow <spec>` | After a successful step: record post hashes, and check the semantic manifest diff against the approved entries plus the formatting effects [pnpm-behaviour.md](pnpm-behaviour.md) documents (Q4). Anything else is refused. |
| `diff <n>` | Semantic manifest diff: entries added, removed and changed, and key-order-only changes. |
| `capture-partial <n>` | Recover from a failed or interrupted step (below). |
| `restore-plan --to <n\|baseline>` | Dry run of a restore. Prints the actions and a plan token. |
| `restore --token <t>` | Execute an approved restore plan. |
| `restore --resume <restore-id>` | Continue a restore that was interrupted partway through its journal ([Interrupted restore](#interrupted-restore)). |
| `outputs-snapshot`, `outputs-check`, `outputs-restore` | Validation side effects ([validation.md](validation.md#side-effects-of-validation)). |
| `status` | Groups, states, owned entries, and any interrupted step. |

The helper uses only Node built-ins and read-only git (`git --no-optional-locks status`, `git ls-files`). It never runs pnpm and never writes through git.

## Partial failure

If pnpm exits non-zero or is interrupted while applying group *n*, it may already have rewritten a manifest, the lockfile, or both. Before anything else:

1. Run `capture-partial <n>`. It diffs the current state against checkpoint *n*, copies every changed file to `checkpoints/<n>/partial/`, and marks the group `partial`. It **never** records the result as a valid post state.
2. Changed paths inside the step's expected scope (the group's manifests, the lockfile) are marked as **candidate** changes, not owned ones. Changed paths outside that scope are marked separately and are never treated as the run's.
3. Show the user the diff. Only after they confirm the candidate changes came from pnpm can a restore plan treat them as the run's own.
4. Then follow the restore steps below, targeting checkpoint *n*.

## Restoring

### Rules
- **Manifests:** restored byte-for-byte to the target checkpoint only if the current hash equals the run's latest recorded (or confirmed candidate) hash. If a manifest has changed since then, **refuse to restore it automatically**: no targeted edits, no merging. Show the conflict (the run's recorded content, the current content, and the restore target) and stop. Once the user has resolved it, recalculate the restore plan from the new state.
- **Lockfile:** restored only if its hash matches the run's latest record **and** every manifest in the plan returns to the same checkpoint. Never regenerate the lockfile as a way to roll back: pnpm keeps locked versions that still satisfy a range, so restoring `^1.2.0` and reinstalling would leave `1.3.0` in place.
- **Last in, first out.** The lockfile is shared, so groups can only be undone newest first. To undo a middle group, roll back to before it and re-apply the later groups, each with fresh approval and validation. Say this up front rather than attempting a selective lockfile edit.
- **Pre-existing dirty files** and other non-dependency files are never restored. They're only compared.
- **Symlinks** are restored by recreating the link with its recorded target text, only for pnpm-managed skill links, never by writing through a link.

### Steps
1. `restore-plan --to <target>` prints, for each path, the action (restore, delete or refuse), its current, expected and target hash, and a short manifest diff, followed by the commands that will run afterwards. It ends with a **plan token**: a hash of the actions together with the current state.
2. Show the whole plan to the user. Any *refuse* line is a conflict for them to resolve first.
3. After approval, `restore --token <t>`. The helper recomputes the plan and refuses if the token no longer matches, meaning something changed since the user approved it. Otherwise it writes the journal and restores file by file.
4. Only once the restore is `files-restored` (every journal entry done and verified): `pnpm install --frozen-lockfile` (**[stage 2, Q9]**: verify what it runs and writes), to bring `node_modules` and the skill links back in line with the restored lockfile. It never runs while a restore is still `restoring`.
5. Post-install checks from [validation.md](validation.md#post-install-checks). Anything new awaiting approval means stop.
6. `check --against <target>` confirms every recorded path matches the target.

### Interrupted restore
A restore writes files one at a time, and each write is atomic, but the restore as a whole isn't. If it's interrupted (the session ends, the process is killed, a write fails), some files are at the target state and others aren't. The restore stays `restoring` and blocks everything else, as described in [Group state machine](#group-state-machine), until it's resumed:

1. `status` shows the restore: which journal entries are done, which are not, and which one was in progress.
2. `restore --resume <restore-id>` first verifies every path. It writes nothing until all of them check out:
   - **Entries marked done** must match their target hash.
   - **Entries not yet done** must match the pre-restore hash in the approved plan. One that already matches its target hash (the rename finished but the journal wasn't updated) is marked done without being rewritten.
   - **The entry in progress at the interruption** must be in one of those two states; atomic writes guarantee it can't be in between. A leftover temporary file from that write (`.<name>.depstate-<pid>.tmp`) is the helper's own and is removed.
   - **Anything else** means the file changed after the interruption. It is **never rewritten blindly**: show the conflict (approved plan, journal entry, current content) and stop. The user resolves it, then resumes again.
3. Only when every path checks out does the resume carry on with the remaining entries, under the same approved plan. No new approval is needed, because nothing has deviated from it.
4. When the last entry is done and verified, the restore becomes `files-restored`. Only then do step 4 onwards of [Steps](#steps) run, starting with the install.

### Scripts that may run during the rollback install
The restore plan lists them explicitly:

- **Dependency build scripts** run only for packages granted in `pnpm-workspace.yaml` `allowBuilds`. Today that's `esbuild` and `@swc/core`; `@vscode/vsce-sign` is denied. Whether a grant covers every version of a package is **[stage 2, Q9]**.
- **Workspace projects' own** `preinstall`, `install`, `postinstall` and `prepare` scripts would run too. **None exist** (checked 2026-12-07). The plan lists any that appear later.
- **Builds awaiting approval:** if the install reports any, stop and report them. The skill never approves or denies (`pnpm approve` is the user's), and doesn't add `--ignore-scripts` on its own: skipping scripts leaves an install the lockfile doesn't describe. The user may choose it explicitly.

## Write safety

- **Atomic writes:** write to a temporary file in the same directory (`.<name>.depstate-<pid>.tmp`), fsync it, then rename it over the target. Mode is preserved, and the temporary file is removed on failure.
- **Atomic symlink restoration:** this applies only to the explicit symlink restoration for pnpm-managed skill links, never to ordinary file writes.
  1. Create a temporary symlink in the same parent directory as the destination (`.<name>.depstate-<pid>.tmp`), using the recorded target text.
  2. Atomically rename the temporary symlink over the destination.
  3. Read the resulting link back and verify its target text matches the recorded one before marking the journal entry complete.
  4. If any step fails, remove the temporary symlink.

  Never fall back to deleting the destination and then creating the link. If atomic replacement is unavailable or unsafe on the platform, refuse the operation and report it.
- **Journal:** a restore of several files records its plan in `journal/` first and updates it after each file. An interrupted restore can then be seen and resumed ([Interrupted restore](#interrupted-restore)). Single files are atomic; a set of files is not.
- **Path safety:** every path is resolved against the real path of the workspace root. The helper rejects:
  - absolute paths;
  - `..` segments;
  - any path that resolves outside the root;
  - in an ordinary write or restore path, **any parent component that is a symlink, even one that resolves inside the workspace**;
  - an ordinary write whose final component is itself a symlink. The helper never writes through a symlink.

  Restoring a symlink is a separate, explicit operation, used only for pnpm-managed skill links: it recreates the link itself from its recorded target text, and its parent components are checked the same way. The state directory gets the same containment checks.
- **Narrow scope:** the helper writes only paths in its recorded set and its own run directory.

## Limitations

- Edits made *during* a single pnpm command to the same files can't be told apart from pnpm's own writes. They show up as unexpected or candidate changes, and the run stops, but it can't separate them automatically.
- `node_modules` and the pnpm store aren't snapshotted. They're rebuilt from the restored lockfile, which needs the store or the network.
- Registry state moves on: re-applying a group after a rollback may resolve different transitive versions.
- Anything the user commits during a run is outside the run's reach by design. The baseline copies remain in the run directory if they want to compare.
