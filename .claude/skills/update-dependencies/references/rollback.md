# Ownership, the journal and rollback

A run has to be able to undo exactly what it did and nothing else. This matters because the working tree usually holds uncommitted work when a run starts, and files can change during a run from outside it. This reference covers four things:
- what the baseline records;
- what the run owns;
- how files are written to `~/dev` (the journal, shared by apply and restore);
- how a failed apply is captured and how a restore behaves.

The helper's commands, run-state layout and group states are in [helper.md](helper.md).

**Status:** the machinery is implemented and tested on disposable fixtures (stage 5, 2026-12-09); it hasn't been used on `~/dev`, and apply and rollback stay unavailable until stage 7 ([SKILL.md](../SKILL.md#availability-read-this-first)). **Never restore anything by hand, and never with git.**

## The baseline

The working tree at the start of a run is adopted as the baseline, as it is. The user doesn't need to commit or clean anything first. Rollback returns to this baseline, never to HEAD.

### Manifest inventory
The helper builds the set of manifests from three sources and compares them:

- **A:** `pnpm ls -r --depth -1 --json`, which is what pnpm considers the workspace ([pnpm-behaviour.md](pnpm-behaviour.md) Q13).
- **B:** its own expansion of the `packages:` patterns in `pnpm-workspace.yaml`: literal paths, `*`, `**`, `!` negations. It uses a minimal reader for that one list and **fails loudly** on any structure it doesn't understand, rather than guessing.
- **C:** a filesystem scan for `package.json` outside `node_modules/` and `.git/`.

Every disagreement is reported. What happens to each manifest:

| Where it was found | What happens |
|---|---|
| In both A and B (the workspace) | Fully protected: copy, hash, git state. May be changed by approved groups. |
| In A but not B | **Stop before planning.** pnpm treats it as a workspace project, but the helper's expansion of the patterns doesn't match it. Either pnpm sees the workspace differently, or the helper's pattern handling is wrong. |
| In B but not A | **Stop before planning.** The patterns match it, but pnpm doesn't treat it as a workspace project. |
| Only in C (outside the workspace) | Hashed and reported. A change to one stops the run. The skill never changes it. |

Examples the scan already finds (2026-12-07):

| Manifest | What's unusual |
|---|---|
| `depend/package.json` | Untracked, no `name`, matched by `'*'`. |
| `ad-web-launcher/archive/web/package.json` | Tracked, but outside every pattern. Its `.gitignore` entry points to a stale `/repos/...` path. |
| `rust-wasm-js/rust/pkg/package.json` | Git-ignored wasm-pack output, consumed through `file:` (see below). |
| `.nx/installation/package.json` | Git-ignored; Nx's own install. |

### What the baseline records
- **The dependency file set.** For each path below, the baseline records whether it exists, its git state (`tracked-clean`, `tracked-modified`, `tracked-staged`, `untracked`, `ignored`, `absent`), its type (file or symlink), mode, sha256 and symlink target text, and keeps a copy:
  - every workspace manifest;
  - `pnpm-lock.yaml` and `pnpm-workspace.yaml`;
  - `.npmrc`, recorded as *absent* when missing;
  - the pnpm-managed links in `.claude/skills/`;
  - the `package.json` of every `file:` dependency target, today `rust-wasm-js/rust/pkg/package.json`. Its dependency fields are also recorded separately, because they're what pnpm checks against the lockfile ([pnpm-behaviour.md](pnpm-behaviour.md) Q22).
- **The installed state, for reference only.** This is never restored by copying; it's rebuilt by a frozen install.
  - **Links:** every project, root, hoisted and skill link with its target, plus the list of `node_modules/.pnpm` directories.
  - **Known leftovers:** what `~/dev` holds beyond a clean install of its lockfile ([pnpm-behaviour.md](pnpm-behaviour.md) Q19, Q27). As of 2026-12-08:
    - **More than 1,500 real package directories inside eleven projects' own `node_modules`,** where pnpm creates only links. Project code resolves these directly, so they can hide an undeclared dependency: `lint`'s `eslint` is one confirmed case. They matter most.
    - 143 orphaned store directories, reachable only from one another.
    - 26 hoisted links, all dangling.
    - A dangling `ad-web-launcher/web-react/node_modules/@adarium/lint` link.
    - A nested store in `cascade-compiler/cascade-vscode/node_modules/.pnpm`.

  Leftovers are recorded so they're never attributed to the run. The skill never removes them; cleaning them is a separate Tier 3 decision.
- **Watched only (hashed, never restored):** `.github/workflows/*`, and the manifests outside the workspace.
- **Pre-existing dirty files, across the whole repo:** every path that is modified, staged or untracked (not ignored) at baseline is **hashed**, whether or not it has anything to do with dependencies. Git status alone can't distinguish "still dirty" from "dirty and edited again"; the hash can. These files are never copied or restored.
- **Whole-repo git status:** `git --no-optional-locks status --porcelain=v2 -z --untracked-files=all`. A path that was clean at baseline and appears in a later status has changed.

Comparisons use content hashes and link target text. Directory modification times are kept only as diagnostics: on 2026-12-08 the `~/dev` directory's mtime moved with no file changing, and no cause is known ([pnpm-behaviour.md](pnpm-behaviour.md#how-the-probes-were-run)).

## What the run owns

Each recorded path has a chain of states: baseline, then the state after group 1, after group 2, and so on. The run owns only the transitions it made itself:

- **A dependency group** owns the change from its checkpoint to its approved preview's files, which are exactly the files the helper wrote.
- **A migration group** (stage 9) owns only the files on its approved ownership list. For each, it records a pre-change hash and the approved post-change content. Dependency files may not be on such a list.
- **A file that was already dirty at baseline** (today, for example, `ad-web-launcher/web-react/package.json`) keeps those changes in its baseline copy. Rolling back returns it to *that* content, with the user's changes intact.
- **A file the run created** (absent at baseline) is deleted on rollback, and only if its hash still matches the run's record.
- **Any other change** isn't the run's: a file the run didn't write, or a recorded file whose content no longer matches. Stop and ask. The user may acknowledge a path (such as `depend/src/`) as their own ongoing work for the rest of the run (`ack`). For a dependency file they may adopt the new content into the baseline (`ack --rebaseline`), which voids the previews built on the old content ([helper.md](helper.md#previews-and-approvals)).
- **`node_modules`** isn't owned file by file. It's brought in line with the dependency files by `pnpm install --frozen-lockfile` after every apply and restore.

## The owned state and checkpoints

The run *owns* one state at a time: the dependency files and installed snapshot after the last `complete` group, or the baseline if none. `check` compares with it by default; every precondition (preview, approve, validate, apply) requires `~/dev` to match it exactly, acknowledged paths aside.

Each apply takes a checkpoint in `checkpoints/<op-id>/`: the dependency files as they were, and the installed snapshot. A restore to `checkpoint:<g>` returns to that.

After a restore, store directories of the versions undone stay in `node_modules/.pnpm` (Q19). The run records them as `knownOrphans`, and `check` doesn't report them.

## How files are written: the journal

Apply and restore use the same writer. Each first computes a plan: for every path, an action (write, delete or refuse), the hash it must currently have, and the target content.
- For an **apply**, the current state is the checkpoint and the target is the group's approved preview.
- For a **restore**, the target is a checkpoint or the baseline.

The writer then:
1. Records the plan in `journal/<op-id>.json`.
2. Writes the files one at a time, atomically ([Write safety](#write-safety)), updating the journal after each one. A path whose current hash doesn't match the plan is never written: the operation stops with a conflict.
3. Runs `pnpm install --frozen-lockfile` in `~/dev`, only once every journal entry is done and verified. A frozen install leaves the manifests and lockfile byte-identical ([pnpm-behaviour.md](pnpm-behaviour.md) Q21).
4. Runs the [post-install checks](validation.md#post-install-checks).

## Partial failure

An apply can fail at two points.

**During the write.** The process is killed, or a write fails. The journal shows which entries are done; see [Interrupted writes](#interrupted-writes).

**During the frozen install.** pnpm exits non-zero or is interrupted. By then the files are the approved ones (each was verified as written), but `node_modules` may be partly changed:
- A build awaiting approval fails the install (`ERR_PNPM_IGNORED_BUILDS`) only after `node_modules` has been fully written (Q9).
- Kills were observed to leave either nothing or a complete write, but a half-written state can't be ruled out (Q7).

The helper captures the state before it returns, in the same process (`capture-partial`, into `partial/<g>/`):
- the hashes of the dependency file set, confirming that `pnpm-workspace.yaml` is unchanged;
- the installed-link snapshot;
- the output of `pnpm ignored-builds` and `pnpm permissions list`;
- pnpm's own output.

The group becomes `partial`, recording the cause pnpm reported. Nothing may run `pnpm run`, `pnpm exec` or an Nx task in between: in an out-of-sync workspace they would reinstall on their own unless guarded ([SKILL.md](../SKILL.md#command-environment)).

Recovery is the user's choice:
- **Restore** to the group's checkpoint ([Restoring](#restoring)).
- **Act, then `apply --retry-install`.** The skill never approves builds or edits permissions. If the user does so themselves, `pnpm-workspace.yaml` changes. That's a change made outside the run: it needs `ack --rebaseline`, which voids this group's preview and every later one, so they're previewed, approved and validated again.

## Restoring

### Rules
- **Manifests** are restored byte for byte to the target, but only if their current hash equals the run's latest record. If a manifest has changed since then, **refuse to restore it automatically**: no targeted edits, no merging. Show the conflict (the run's recorded content, the current content, and the restore target) and stop. Once the user has resolved it, recalculate the restore plan from the new state.
- **The lockfile** is restored only if its hash matches the run's latest record **and** every manifest in the plan returns to the same checkpoint. Never regenerate the lockfile as a way to roll back: pnpm keeps locked versions that still satisfy a range, so restoring `^1.2.0` and reinstalling would leave `1.3.0` in place.
- **Last in, first out.** The lockfile is shared, so groups can only be undone newest first. To undo a middle group, roll back to before it and re-apply the later groups, each with fresh previews, approvals and validation. Say this up front rather than attempting a selective lockfile edit. A dependency group's migration group is rolled back before the dependency group itself.
- **Migration files** (stage 9) are restored only if they're on the group's ownership list and their current hash equals the approved post-change hash.
- **Pre-existing dirty files** and other files the run doesn't own are never restored. They're only compared.
- **Symlinks** are restored by recreating the link with its recorded target text, only for pnpm-managed skill links, never by writing through a link.

### Steps
1. `restore-plan --to <target>` prints, for each path, the action (restore, delete or refuse), its current, expected and target hash, and a short manifest diff, followed by the commands that will run afterwards. It ends with a **plan token**: a hash of the actions together with the current state.
2. Show the whole plan to the user. Any *refuse* line is a conflict for them to resolve first.
3. After approval, `restore --token <t>`. The helper recomputes the plan and refuses if the token no longer matches, meaning something changed since the user approved it. Otherwise it runs the [journal](#how-files-are-written-the-journal): files, then `pnpm install --frozen-lockfile`, then the post-install checks.
4. `check` confirms that every recorded path matches the target.

**After an interrupted apply,** the restore plan accepts, for each file of the interrupted operation, either its checkpoint content or its target. That's exactly what the journal allows it to hold. Anything else is a conflict.

**`ack --rebaseline`** is refused while any group is applied: restore first, then adopt the change.

A restore has its own record in `run.json`: `restoring`, then `files-restored` (every journal entry done and verified, install not yet run), then `complete` (install and post-install checks done).

### The installed state after a restore
Observed on a fixture and on a full copy of the workspace ([pnpm-behaviour.md](pnpm-behaviour.md) Q19):
- **Restored exactly:** after the files are restored, a frozen install gives back every project, root, hoisted and skill link, and the same `permissions list`.
- **Not restored:** directories of the versions being undone stay in `node_modules/.pnpm` as orphans. Nothing links to them. Recorded leftovers are neither created nor removed.

The report lists the new orphans.

### Interrupted writes
An apply or a restore writes files one at a time. Each write is atomic, but the operation as a whole isn't. If it's interrupted (the session ends, the process is killed, a write fails), some files are at the target and others aren't. The operation stays unfinished and blocks everything else ([helper.md](helper.md#interruptions)) until it's resumed:

1. `status` shows which journal entries are done, which are not, and which one was in progress.
2. `apply --resume` or `restore --resume` first verifies every path, and writes nothing until all of them check out:
   - **Entries marked done** must match their target hash.
   - **Entries not yet done** must match the pre-operation hash in the plan. One that already matches its target hash (the rename finished but the journal wasn't updated) is marked done without being rewritten.
   - **The entry in progress at the interruption** must be in one of those two states; atomic writes guarantee it can't be in between. A leftover temporary file from that write (`.<name>.depstate-<pid>.tmp`) is the helper's own and is removed.
   - **Anything else** means the file changed after the interruption. It is **never rewritten blindly**: show the conflict (approved plan, journal entry, current content) and stop. The user resolves it, then resumes again.
3. Only when every path checks out does the operation carry on with the remaining entries, under the same approved plan. No new approval is needed, because nothing has deviated from it.
4. When the last entry is done and verified, the install and the post-install checks run.

### Scripts that may run during an install
The restore plan, and the apply step, list them explicitly:

- **Dependency build scripts** run only for packages granted in `pnpm-workspace.yaml` `allowBuilds`. Today that's `esbuild` and `@swc/core`; `@vscode/vsce-sign` is denied. A grant by name covers every version (Q9).
- **Workspace projects' own** `preinstall`, `install`, `postinstall` and `prepare` scripts would run too. **None exist** (checked 2026-12-07). The plan lists any that appear later.
- **Builds awaiting approval** fail the install after `node_modules` is written; see [Partial failure](#partial-failure). The skill never adds `--ignore-scripts` on its own, because skipping scripts leaves an install the lockfile doesn't describe. The user may choose it explicitly.

## Write safety

- **Atomic writes:** write to a temporary file in the same directory (`.<name>.depstate-<pid>.tmp`), fsync it, then rename it over the target. Mode is preserved, and the temporary file is removed on failure.
- **Atomic symlink restoration:** this applies only to the explicit symlink restoration for pnpm-managed skill links, never to ordinary file writes.
  1. Create a temporary symlink in the same parent directory as the destination (`.<name>.depstate-<pid>.tmp`), using the recorded target text.
  2. Atomically rename the temporary symlink over the destination.
  3. Read the resulting link back and verify its target text matches the recorded one before marking the journal entry complete.
  4. If any step fails, remove the temporary symlink.

  Never fall back to deleting the destination and then creating the link. If atomic replacement is unavailable or unsafe on the platform, refuse the operation and report it.
- **Path safety:** every path is resolved against the real path of the workspace root. The helper rejects:
  - absolute paths;
  - `..` segments;
  - any path that resolves outside the root;
  - in an ordinary write or restore path, **any parent component that is a symlink, even one that resolves inside the workspace**;
  - an ordinary write whose final component is itself a symlink. The helper never writes through a symlink.

  Restoring a symlink is a separate, explicit operation, used only for pnpm-managed skill links: it recreates the link itself from its recorded target text, and its parent components are checked the same way. The state directory gets the same containment checks.
- **Narrow scope:** in `~/dev`, the helper writes only paths in its recorded set (and, for a migration group, its ownership list).

## Limitations

- Edits made *during* a pnpm install to the same files can't be told apart from pnpm's own writes. They show up as unexpected changes and the run stops, but it can't separate them automatically.
- `node_modules` and the pnpm store aren't snapshotted. A restore rebuilds `node_modules` from the restored lockfile, which needs the old versions in `~/dev`'s store or the network. Orphans and leftovers remain.
- Anything the user commits during a run is outside the run's reach by design. The baseline copies remain in the run directory if they want to compare.
