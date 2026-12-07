# pnpm behaviour the skill relies on

The skill only runs pnpm commands whose behaviour has been observed with the pnpm version in use. Help text says what a flag is meant to do; this file records what it actually does: which files it writes, what it prints, which exit code it returns. Every finding names the probe that showed it.

**Verified version:** pnpm **12.26.0**, on Linux (WSL2), probed 2026-12-07 (Stage 2).

**Version rule:** if the running pnpm (`pnpm --version`) differs from the verified version, every finding here becomes unverified again for that run, and the skill reports this in preflight. Changing the `packageManager` pin changes which pnpm runs (Q6), so a pin change also requires re-verification before any further pnpm-dependent step.

## How the probes were run

All probes ran in throwaway workspaces under the session scratchpad, never in `~/dev`:
- Each fixture had its own `git init`.
- pnpm was isolated: separate `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, `PNPM_HOME` and `PNPM_CONFIG_STORE_DIR`, using the same 12.26.0 binary. The real registry was used.
- The main fixture (*fixture A*) mirrors `~/dev`'s shape:
  - `app` and `lib` linked with `workspace:*`, both depending on `ms`;
  - `^`, `~` and exact specifiers;
  - a manifest with unsorted keys and no trailing newline, and a tab-indented one;
  - a `'*'` pattern, a nameless manifest, a `file:` dependency, and a manifest outside every pattern;
  - `strictPeerDependencies: true`.

  Older versions were locked under ranges (for example `ms ^2.1.1` locked at 2.1.1) to simulate a lockfile that is behind its ranges.
- Each probe ran on a fresh copy, with a snapshot of every path (content hash and mtime) before and after.

`~/dev` was unchanged afterwards: git status and the hashes of all dirty and untracked files were identical before and after.

## Observed before Stage 2 (read-only, 2026-12-07)

| Command | What was observed |
|---|---|
| `pnpm --version` | `12.26.0`, from the global install at `~/.local/share/pnpm/bin/pnpm` (a shell shim that runs a fixed native binary). The working tree pins `packageManager: pnpm@12.26.0` (HEAD has `12.23.0`), and the lockfile records `packageManagerDependencies.pnpm` `12.26.0`. |
| `pnpm view <pkg>@<v> peerDependencies --json` | A JSON object of peer ranges. `engines --json` and `version peerDependencies --json` work the same way. `pnpm view '<pkg>@<range>' version` returns the newest version in that range. |
| `pnpm permissions list` | Sections `Granted:`, `Denied:` and `Awaiting approval:` (package, kind: `build` or `skills (...)`). Version-keyed grants show as `esbuild [esbuild@0.25.2]`. |
| `pnpm install-scripts ...` | `Command "install-scripts" not found`. The Just recipe `update-status` and `scripts/install-force*.sh` are broken. |

## Answers

### Q1. Do in-range updates rewrite the manifest? Yes.
- **Probe:** `pnpm --filter app update ms` with `^2.1.1` locked at 2.1.1, with and without `--no-save`.
- **Result:**
  - Without a version, the update resolves the newest version in range (2.1.3) **and rewrites the manifest lower bound** (`^2.1.1` → `^2.1.3`), including the lockfile's importer `specifier`.
  - With `--no-save`, the manifest is unchanged. The lockfile's importer `version` moves to 2.1.3 while its `specifier` stays `^2.1.1`. The lockfile stays in sync (Q5).
- **Consequence:** a lockfile-only refresh exists only through `--no-save`. Whether Tier 1 updates use it or rewrite lower bounds (as the in-progress update in `~/dev` did) is a design decision.

### Q2. What do exact-version selectors write? The exact version, keeping the existing operator.
- **Probe:** `pnpm --filter app update <pkg>@<x.y.z>` against `^`, `~` and exact specifiers, plus range selectors.

| Existing | Command | Manifest after | Resolved |
|---|---|---|---|
| `^2.1.1` | `update ms@2.1.2` | `^2.1.2` | 2.1.2 |
| `~4.0.2` | `update picomatch@4.0.5` | `~4.0.5` | 4.0.5 |
| `6.0.0` | `update is-number@7.0.0` | `7.0.0` | 7.0.0 |
| `^2.1.1` | `update 'ms@^2.1.2'` | `^2.1.2` | **2.1.3** (newest in the range) |
| `~4.0.2` | `update 'picomatch@~4.0.5'` | `~4.0.5` | **4.0.7** (newest in the range) |

- **Consequence:** apply with `pkg@<exact version>`, never a range selector. An exact selector installs exactly the approved version and keeps the project's operator; a range selector installs whatever is newest at that moment.

### Q3. Does `--filter` keep changes to the selected project? Yes.
- **Probe:** `ms` is used by `app`, `lib` and `tabbed`; `pnpm --filter app update ms@2.1.2`, and `--filter app --filter lib`.
- **Result:**
  - Only the filtered projects' manifests changed.
  - In the lockfile, only their `importers` entries changed, plus added or removed `packages`/`snapshots` entries. An old version is removed only when nothing else uses it.
  - Nothing outside the manifests, the lockfile and `node_modules` changed.
- **Also:** naming a package the filtered project doesn't depend on (`--filter lib update picomatch@4.0.5`) exits 1 and writes nothing. Its help text suggests adding an `overrides` entry, which the skill must never do.

### Q4. Which formatting side effects does pnpm have?
- **Probe:** updates in manifests with unsorted keys, no trailing newline, and tab indentation.
- **Result:**
  - When pnpm writes a manifest, it **sorts every dependency section alphabetically**, not just the one that changed. Updating only `devDependencies` also re-sorted `dependencies`.
  - Top-level key order, indentation (tabs or two spaces) and the presence or absence of a trailing newline are preserved.
- **Consequence:** `record` must accept key reordering inside the dependency sections of manifests pnpm wrote, and nothing else beyond the approved entries.

### Q5. Is there a non-writing lockfile sync check? Yes: `pnpm install --frozen-lockfile --lockfile-only --offline`.
- **Probe:** three candidates, each run in sync and out of sync, with full content and mtime snapshots.

| Candidate | In sync | Out of sync | Writes |
|---|---|---|---|
| `--frozen-lockfile --lockfile-only` | exit 0 | exit 1, names the mismatch | nothing |
| `--frozen-lockfile --offline` | exit 0 | exit 1 | rewrites `node_modules/.pnpm-workspace-state-v1.json`; touches `.modules.yaml` and `.pnpm/lock.yaml` mtimes |
| **`--frozen-lockfile --lockfile-only --offline`** | **exit 0** | **exit 1**, names it: `- ms (lockfile: ^2.1.1, manifest: ^2.1.2)` | **nothing (content and mtime)** |

- **Consequence:** the third is the verified sync check. It also detects the state a failed update leaves behind (Q7).

### Q6. How is the `packageManager` pin changed without `pnpm self-update`?
- **Probe:** `pnpm pkg set packageManager=pnpm@12.25.1`, then various pnpm commands, with snapshots around each.
- **Result:**
  - `pnpm pkg set packageManager=...` changes only that line, and keeps the missing trailing newline.
  - When the pin differs from the running version, pnpm **downloads the pinned version into `$PNPM_HOME/package-manager-store/` and runs it** for every later command. `pnpm --version` then prints the pinned version. The global install itself isn't changed.
  - **When the pin differs from the lockfile's `packageManagerDependencies`, the first pnpm command of any kind, even `pnpm --version`, rewrites `pnpm-lock.yaml` to match the pin.** Once the two agree, `--version`, `outdated`, `peers check`, `ls`, `permissions list` and the sync check write nothing.
- **Consequences:**
  - Preflight must compare the root `packageManager` with the lockfile's `packageManagerDependencies.pnpm.version` **by reading the files, before running any pnpm command**. If they differ, stop. Today both are 12.26.0.
  - A pin change is `pnpm pkg set packageManager=pnpm@<v>`. The next pnpm command records it in the lockfile and switches pnpm (downloading into `PNPM_HOME`, which is pnpm's own behaviour). Because the running version then changes, the version rule above applies.

### Q7. What does a failed or interrupted update leave behind?
- **Peer conflict under `strictPeerDependencies`:** `pnpm --filter app update react-dom@19.3.1` with react 18 installed exited **1** (`ERR_PNPM_PEER_DEP_ISSUES`).
  - The **manifest was not written**.
  - The **lockfile was** (specifier `^19.3.1`, version 19.3.1), and so was `node_modules` (react-dom 19 installed).
  - The sync check then reports `react-dom (lockfile: ^19.3.1, manifest: ^18.3.1)`, and `pnpm peers check` exits 1.
- **Unapproved build script** (Q9): exit **1**, but manifest, lockfile and `node_modules` were all fully written.
- **Killed mid-run:** 13 attempts with SIGTERM (exit 143) and SIGKILL (exit 137) at times spread across a cold update. Every one either changed nothing or completed fully. Writes happen in a short window at the end (about the last 20 ms of a 530 ms run). A half-written state was **not observed, but can't be ruled out**. SIGINT sent to a background job is ignored by the shell, so it isn't a realistic interruption here.
- **Consequence:** any non-zero exit can leave any combination of manifest, lockfile and `node_modules` changes, so `capture-partial` must handle all of them. The sync check and `peers check` detect the peer-failure state.

### Q8. Does `vitest` run once in Claude's shell? Yes, outside Nx.
- **Probe:** `pnpm run test` (`"test": "vitest"`) from Claude's non-TTY shell, in a project with tests and one without.
- **Result:**
  - With tests: it runs once and exits 0.
  - With **no tests: exits 1** with `No test files found, exiting with code 1`. With `--passWithNoTests` it exits 0, but prints the same line.
  - `pnpm run test --run` passes `--run` through.
- **Consequence:** detect *no coverage* from the `No test files found` line, not the exit code.
- **Still open (Stage 4):** behaviour when run through `./nx run`, which may attach a pseudo-terminal.

### Q9. Build scripts and approvals on install, update and rollback
- **Grant by name** (`allowBuilds: esbuild: true`): updating esbuild 0.25.0 → 0.25.1 built automatically, with no re-approval.
- **Grant by version** (`esbuild@0.25.2: true`): updating to 0.25.3 failed with `ERR_PNPM_IGNORED_BUILDS` (exit 1), and the new version showed as awaiting approval. `~/dev` grants by name.
- **New package with an install script** (core-js): `ERR_PNPM_IGNORED_BUILDS`, exit 1, listed under "Awaiting approval". The package is **still added** to the manifest, the lockfile and `node_modules`.
- **Rollback-style install** (restore the old manifest and lockfile, then `pnpm install --frozen-lockfile`): exit 0, and **only `node_modules` changed**.
  - The esbuild build came from the side-effects cache; otherwise its granted build script would run.
  - The removed package's pending approval disappeared.
  - Skill links are rewritten too (see below).

### Q10. Is the outdated JSON enough to classify updates? Not on its own.
- **Probe:** `pnpm outdated -r --long --json` with one package at different versions across projects, as both a production and a dev dependency, plus `workspace:` and `file:` dependencies.
- **Result:**
  - **Keys aren't always package names.** A package used one way is keyed by name (`picomatch`). Otherwise entries split per installed version and dependency type: `ms@2.1.1`, `ms@2.1.1 (dev)`, `ms@2.1.2`. Each split entry has its own `dependentPackages`.
  - **`wanted` is the version the lockfile currently has** (2.1.1 for `^2.1.1`, even though 2.1.3 satisfies it). It is *not* the newest in-range version.
  - `latest` is the registry's `latest` dist-tag. With `--compatible`, `latest` becomes **the newest version inside the range** (semver `^6.0.0` locked at 6.0.0: 6.3.2 with `--compatible`, 7.8.6 without), and out-of-range-only entries disappear.
  - `latestManifest` (with `name`, `version`, `deprecated`) is present only with `--long`.
  - `workspace:` and `file:` dependencies aren't listed.
  - **Exit code: 1 when anything is outdated** (valid JSON on stdout), 0 when nothing is (`{}`). Read-only.
- **Consequences:**
  - Read the package name from `latestManifest.name` (`--long`), not the key.
  - The in-range target is `--compatible`'s `latest`, cross-checked with `pnpm view '<pkg>@<range>' version`. **[classification.md](classification.md) currently says in-range updates target `wanted`, which is wrong for pnpm.**
  - Exit code 1 isn't an error.

### Q11. Does `--include-github-actions` work, and what does it return? Yes, partly.
- **Probe:** a fixture workflow using `actions/checkout@v4`, `actions/setup-node@v4`, and `pnpm/action-setup@v4` with `version: 12.23.0`.
- **Result:**
  - Read-only.
  - Each action comes back as `{current, latest, wanted, isDeprecated, dependencyType: "githubAction"}`, with `current` resolved from the tag (`v4` → 4.4.0).
  - **No workflow file path, and no `with:` inputs.** The pnpm version pinned in `pnpm/action-setup`'s `version:` isn't reported.
- **Consequence:** report action drift from this output, but find the CI pnpm-pin drift by reading `.github/workflows/*.yml` directly.

### Q12. Does pnpm 12 read manifest `allowScripts`? No.
- **Probe:** the string `allowScripts` appears nowhere in the pnpm 12.26.0 package (binary or CHANGELOG), while `allowBuilds` appears 15 times in the binary. In fixtures, a build allowed only through `allowScripts` (in a project manifest with a version key like `~/dev`'s, or in the root manifest) was ignored (`ERR_PNPM_IGNORED_BUILDS`).
- **Consequence:** the `allowScripts` entries in `~/dev`'s manifests are dead configuration under pnpm 12. Report it; the skill never edits them.

### Q13. Workspace listing and dependent selection
- **Probe:** `pnpm ls -r --depth -1 --json`, and `--filter` selectors, on fixture A.
- **Result:**
  - `pnpm ls -r --depth -1 --json` returns an array of `{name?, version?, path, private}` with absolute paths. It includes the root and nameless projects (without `name`), and excludes manifests outside the patterns and `file:` dependencies.
  - `--filter '...lib'` returns `lib` and its dependents; `--filter '...^lib'` returns only the dependents.
  - All read-only.

## Other findings

- **`pnpm run` and `pnpm exec` install automatically when the workspace is out of sync.** The `verifyDepsBeforeRun` setting defaults to installing, and isn't set in `~/dev`. In an out-of-sync fixture, `pnpm run hello` in `app` rewrote the lockfile and `node_modules` before running, re-resolving `lib`'s `ms`.
  - Setting `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error` (or `--config.verify-deps-before-run=error`) makes it refuse with `ERR_PNPM_VERIFY_DEPS_BEFORE_RUN`, exit 1, writing nothing. When in sync, the script runs normally and only pnpm's state file in `node_modules` changes.
  - **Consequence:** validation must run with `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`. Whether `./nx run` passes that variable through to `pnpm run` is open (Stage 4).
- **Skill links (KC-005):** with `permissions`/`skills.dirs` configured as in `~/dev`, pnpm rewrites the links in `.claude/skills/` on update and on the rollback-style frozen install. Their targets are `../../node_modules/.pnpm/solid-js@<installed version>/node_modules/solid-js/skills/<name>`. The `# pnpm` block in `.claude/skills/.gitignore` is maintained unchanged. The links are written outside `node_modules`, so an update changes them in the working tree.
- **`vsce` and `@types/vscode` (KC-004):** `@vscode/vsce` 4.1.1 refuses to package with `ERROR @types/vscode ^1.146.0 greater than engines.vscode ^1.134.0`, exit 1. Raising `engines.vscode` to `^1.146.0`, or using `@types/vscode 1.134.0`, packages successfully.
- **Lockfile layout:** `pnpm-lock.yaml` holds two YAML documents: one for pnpm itself (`packageManagerDependencies`), then the dependency lockfile. Tools must treat it as opaque bytes or parse both documents.
