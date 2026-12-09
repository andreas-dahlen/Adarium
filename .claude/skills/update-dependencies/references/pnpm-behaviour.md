# pnpm behaviour the skill relies on

The skill only runs pnpm commands whose behaviour has been observed with the pnpm version in use. Help text says what a flag is meant to do; this file records what it actually does: which files it writes, what it prints, which exit code it returns. Every finding names the probe that showed it. The file also covers the tools the skill drives through pnpm, such as Nx (Q23).

**Verified version:** pnpm **12.26.0**, on Linux (WSL2). Probed in rounds: 2026-12-07 (Q1–Q13), 2026-12-08 (Q14–Q24), and for stage 2 of the skill on 2026-12-08 (Q25–Q29) and 2026-12-09 (Q30). The first two rounds are investigations, not the skill's implementation stages.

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

**Second round (2026-12-08, Q14–Q24).** Same binary and the same isolation, with these additions:
- **Making versions "behind" or "immature" on purpose:** `PNPM_CONFIG_REFERENCE_TIME=<time>` moves the point `minimumReleaseAge` counts back from. Installing with a past reference time gives a lockfile that is behind (direct and transitive). Running a command with a reference time just after a release makes that release immature.
- **Workspace copies:** copies of `~/dev`'s dependency file set (root `package.json`, `pnpm-workspace.yaml`, `pnpm-lock.yaml`, every manifest `pnpm ls -r --depth -1 --json` lists, the `file:` target `rust-wasm-js/rust/pkg`, `.claude/skills/.gitignore`; no source, no `node_modules`). These ran with the **real user configuration** (`HOME` and `XDG_CONFIG_HOME` untouched: `~/.npmrc` sets `registry`, `~/.config/pnpm/config.yaml` holds only `globalPackagesConfig`) and an isolated cache, store, state and `PNPM_HOME`.
- **Nx:** Claude's shell sets `NX_WORKSPACE_ROOT_PATH=/home/david/dev`, which makes `./nx` operate on `~/dev` from any directory (Q23). Fixture runs cleared it.

In each answer, **Result** is what was observed. **Not established** says what the probe didn't settle. **Consequence** is the implication for the skill's design, a recommendation rather than an observation.

`~/dev` after the second round: git status unchanged, and every dirty file and `pnpm-workspace.yaml` kept its pre-round mtime. Two things did change. One fixture command, run before the `NX_WORKSPACE_ROOT_PATH` problem was found, rewrote Nx's git-ignored project-graph cache in `~/dev/.nx/workspace-data`. Separately, the `~/dev` directory's own mtime moved (18:07:18Z) with no remaining entry newer than the round's start; the cause isn't known.

**Third round (2026-12-08, Q25–Q29): proving validation isolation (stage 2).**
- **Location:** validation workspaces were built where the design puts them, `~/.local/state/claude-update-dependencies/probe-stage2-20261208/validation/<label>/ws/`, and installed with the skill's store, `~/.cache/claude-update-dependencies/store`. The run directory and the store were left in place.
- **Copy procedure:** as in [validation.md](validation.md#the-validation-workspace).
- **Reduced environment** (every command in a validation workspace):
  - `env -i`, then only `HOME`, `LANG=C.UTF-8` and `TERM=dumb`;
  - `PATH` = a private `bin/` (links to `node` v24.21.0, `npm` and the pnpm 12.26.0 binary) followed by `/usr/bin:/bin`;
  - `PNPM_CONFIG_STORE_DIR`, `PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT=true`, `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`;
  - `NX_WORKSPACE_ROOT_PATH=<workspace>`, `NX_DAEMON=false`, `NX_NO_CLOUD=true`, `NX_SKIP_NX_CACHE=true`;
  - stdin from `/dev/null`.
- **`~/dev` before and after:** identical `git status`, hashes of every dirty and dependency file, every link (project, root, hoisted, store-internal, skill) and the list of `.pnpm` directories; `~/dev/.nx/workspace-data` unchanged. The `~/dev` directory's own mtime moved again (18:49:52Z), with no entry in it newer than 16:42Z; the cause isn't known.

## Observed before the first round (read-only, 2026-12-07)

| Command | What was observed |
|---|---|
| `pnpm --version` | `12.26.0`, from the global install at `~/.local/share/pnpm/bin/pnpm` (a shell shim that runs a fixed native binary). The working tree pins `packageManager: pnpm@12.26.0` (HEAD has `12.23.0`), and the lockfile records `packageManagerDependencies.pnpm` `12.26.0`. |
| `pnpm view <pkg>@<v> peerDependencies --json` | A JSON object of peer ranges. `engines --json` and `version peerDependencies --json` work the same way. `pnpm view '<pkg>@<range>' version` returns the `latest` dist-tag when it satisfies the range, otherwise the newest version in the range, **ignoring `minimumReleaseAge`** (corrected 2026-12-08, Q15; this row originally said "the newest version in that range"). |
| `pnpm permissions list` | Sections `Granted:`, `Denied:` and `Awaiting approval:` (package, kind: `build` or `skills (...)`). Version-keyed grants show as `esbuild [esbuild@0.25.2]`. |
| `pnpm install-scripts ...` | `Command "install-scripts" not found`. The Just recipe `update-status` and `scripts/install-force*.sh` are broken. |

## Answers

### Q1. Do in-range updates rewrite the manifest? Yes.
- **Probe:** `pnpm --filter app update ms` with `^2.1.1` locked at 2.1.1, with and without `--no-save`.
- **Result:**
  - Without a version, the update resolves the newest version in range (2.1.3) **and rewrites the manifest lower bound** (`^2.1.1` → `^2.1.3`), including the lockfile's importer `specifier`.
  - With `--no-save`, the manifest is unchanged. The lockfile's importer `version` moves to 2.1.3 while its `specifier` stays `^2.1.1`. The lockfile stays in sync (Q5).
- **Consequence:** a lockfile-only refresh exists only through `--no-save`. G0 doesn't use it: its preview runs `pnpm update -r`, which rewrites lower bounds as above (Q14). The update already in `~/dev`'s working tree did the same.

### Q2. What do exact-version selectors write? The exact version, keeping the existing operator.
- **Probe:** `pnpm --filter app update <pkg>@<x.y.z>` against `^`, `~` and exact specifiers, plus range selectors.

| Existing | Command | Manifest after | Resolved |
|---|---|---|---|
| `^2.1.1` | `update ms@2.1.2` | `^2.1.2` | 2.1.2 |
| `~4.0.2` | `update picomatch@4.0.5` | `~4.0.5` | 4.0.5 |
| `6.0.0` | `update is-number@7.0.0` | `7.0.0` | 7.0.0 |
| `^2.1.1` | `update 'ms@^2.1.2'` | `^2.1.2` | **2.1.3** (newest in the range) |
| `~4.0.2` | `update 'picomatch@~4.0.5'` | `~4.0.5` | **4.0.7** (newest in the range) |

- **Consequence:** investigated groups are previewed with `pkg@<exact version>`, never a range selector. An exact selector resolves exactly the planned version and keeps the project's operator; a range selector resolves whatever is newest at that moment.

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
- **Consequence:** the semantic diff treats key reordering inside the dependency sections of a manifest pnpm wrote as formatting, not as a change.

### Q5. Is there a non-writing lockfile sync check? Yes: `pnpm install --frozen-lockfile --lockfile-only --offline`.
- **Probe:** three candidates, each run in sync and out of sync, with full content and mtime snapshots.

| Candidate | In sync | Out of sync | Writes |
|---|---|---|---|
| `--frozen-lockfile --lockfile-only` | exit 0 | exit 1, names the mismatch | nothing |
| `--frozen-lockfile --offline` | exit 0 | exit 1 | rewrites `node_modules/.pnpm-workspace-state-v1.json`; touches `.modules.yaml` and `.pnpm/lock.yaml` mtimes |
| **`--frozen-lockfile --lockfile-only --offline`** | **exit 0** | **exit 1**, names it: `- ms (lockfile: ^2.1.1, manifest: ^2.1.2)` | **nothing (content and mtime)** |

- **Consequence:** the third is the verified sync check. It also detects the state a failed update leaves behind (Q7).
- **Exit 1 has more than one cause (2026-12-08):**
  - **Cold metadata cache:** in a workspace copy with an empty cache, the check exits 1 with `ERR_PNPM_NO_OFFLINE_META` ("Lockfile failed supply-chain policy check"), although the lockfile is in sync. With a warm cache it exits 0. Offline, pnpm needs cached registry metadata to verify the lockfile.
  - **`file:` target absent, or its dependencies changed:** exit 1 with `ERR_PNPM_OUTDATED_LOCKFILE`, reason `local dependency "<name>" at "<path>" is outdated` (Q22).
  - A genuine mismatch names the dependency: `- ms (lockfile: ^2.1.1, manifest: ^2.1.2)`.
  - Only the message tells these apart, not the exit code.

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
- **Consequence:** any non-zero exit of a resolving command can leave any combination of manifest, lockfile and `node_modules` changes. The skill therefore resolves only in disposable preview copies, never in `~/dev`; in `~/dev` it runs only frozen installs (Q21). The sync check and `peers check` detect the peer-failure state.

### Q8. Does `vitest` run once in Claude's shell? Yes, outside Nx.
- **Probe:** `pnpm run test` (`"test": "vitest"`) from Claude's non-TTY shell, in a project with tests and one without.
- **Result:**
  - With tests: it runs once and exits 0.
  - With **no tests: exits 1** with `No test files found, exiting with code 1`. With `--passWithNoTests` it exits 0, but prints the same line.
  - `pnpm run test --run` passes `--run` through.
- **Consequence:** detect *no coverage* from the `No test files found` line, not the exit code.
- **Through `./nx run` (2026-12-08, Q23):** tasks started from Claude's shell had no TTY (`process.stdout.isTTY` false) with output styles `static`, `stream` and `tui`. A run from an interactive terminal wasn't probed.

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
  - `--compatible`'s `latest` shows that something newer exists in range. The in-range target itself is what the G0 preview resolves; `pnpm view '<pkg>@<range>' version` can name a different version, because it ignores the release-age gate (Q15). [classification.md](classification.md#target-versions) follows this.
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

### Q14. What does `pnpm update -r` without selectors change? Direct and transitive dependencies, within their ranges.
- **Fixture F1:**
  - `app`: `debug ^4.3.1`, `micromatch 4.0.5` (exact), `lib: workspace:*`.
  - `lib`: `debug ~4.3.1`.
  - Root: `packageManager: pnpm@12.26.0`.
  - Lockfile seeded with `PNPM_CONFIG_REFERENCE_TIME=2023-01-01T00:00:00Z` (debug 4.3.4, ms 2.1.2, braces 3.0.2).
  - Ran `pnpm update -r`, and `pnpm update -r --depth 0` on a copy.
- **Result:**
  - **Direct:** debug became 4.4.3 in `app` (`^4.3.1` → `^4.4.3`) and 4.3.7 in `lib` (`~4.3.1` → `~4.3.7`). Lower bounds were rewritten and dependency sections re-sorted, as in Q1 and Q4.
  - **Transitive:** braces 3.0.2 → 3.0.3, fill-range 7.0.1 → 7.1.1, picomatch 2.3.1 → 2.3.2, ms 2.1.2 → 2.1.3. This included the dependencies of the exact-pinned `micromatch 4.0.5`, which itself stayed.
  - **`--depth 0`:** only direct dependencies moved, plus the ms 2.1.3 that debug 4.4.3 requires. braces, fill-range and picomatch stayed.
  - **Unchanged in both:** `workspace:*`, the exact pin, the root `packageManager`, `pnpm-workspace.yaml`.
- **Documented, not observed here:**
  - `pnpm help update`: `--depth` defaults to unlimited, and `peerDependencies` move only with `--peer`.
  - CHANGELOG 12.17.0: `pnpm update` also inspects and updates `packageManager`, `devEngines.packageManager`, `devEngines.runtime`, `engines.runtime` and `runtime:` dependencies.
  - CHANGELOG: it also updates configuration dependencies, and Cargo and Python dependencies when `cargo.enabled` or `python.enabled` is set.
  - An exact `packageManager` pin didn't move (above). A range pin wasn't probed.
- **Consequence:** `pnpm outdated` lists direct dependencies only, so it doesn't describe what an update changes. The lockfile diff does.

### Q15. Which version does a range resolve to? The `latest` tag if it fits and is old enough; otherwise the newest version old enough.
- **Fixture F2:** one project depending on the `pnpm` package as an ordinary registry dependency, `--lockfile-only`, run 2026-12-08 around 17:00Z.
  - `latest` was 12.26.0.
  - 12.27.0 (2026-12-04) and 12.28.0 (2026-12-07T21:14Z) were untagged as `latest`; 12.28.0 was under a day old.
- **Fixture P1:** `ms` with `PNPM_CONFIG_REFERENCE_TIME=2020-12-08T20:00:00Z`. At that time, 2.1.3 (the `latest` tag) was six hours old and 2.1.2 dated from 2019.
- **Result:**

  | Range | Setting | Resolved |
  |---|---|---|
  | `^12.25.0` (fresh, and update from 12.25.1) | default | 12.26.0, the `latest` tag, although 12.27.0 is in range and over a day old |
  | `^12.25.0` (update) | `--minimum-release-age 0` | 12.26.0 |
  | `^12.27.0` (excludes the `latest` tag) | default | 12.27.0, because 12.28.0 is under a day old |
  | `^12.27.0` | `--minimum-release-age 0` | 12.28.0 |
  | `ms ^2.1.1` at the reference time | default or strict | 2.1.2; the `latest` tag 2.1.3 is immature |

  - **`pnpm outdated` applies the same rules.** For `^12.25.0` at 12.25.1 it reported `latest` 12.26.0. On `~/dev` (2026-12-08, before 17:06Z), `outdated -r --compatible` returned `{}` although vite 8.4.2 and typescript-eslint 8.75.0 were in range and under a day old.
  - **`pnpm view` follows the tag rule but not the age gate.** `pnpm view 'pnpm@^12.25.0' version` gave 12.26.0, and `pnpm view 'pnpm@^12.27.0' version` gave 12.28.0.
  - **The default is built in.** `pnpm config get minimumReleaseAge` prints `undefined`; the CHANGELOG states a built-in, non-strict 1440-minute default.
- **Consequence:** an in-range target is whatever pnpm resolves (the preview), never `pnpm view <pkg>@<range>`.

### Q16. What happens when only an immature version fits, and does `minimumReleaseAgeStrict` prevent the write? By default the version is accepted and the exclusion written silently; in strict mode the command fails and writes nothing.
- **Fixture P1:** each case ran in a fresh one-project workspace with stdin `</dev/null` and no TTY. Strict mode was set in one of two ways:
  - `PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT=true`; `pnpm config get minimumReleaseAgeStrict` read it back as `true`, and prints `undefined` without it.
  - An explicit `PNPM_CONFIG_MINIMUM_RELEASE_AGE=1440`; per the CHANGELOG, an explicit value makes strict the default.

  Both gave the same results.
- **Result:**

  | Case | Default (non-strict) | Strict |
  |---|---|---|
  | Fresh resolve of `ms ^2.1.3` (only the immature 2.1.3 fits) | exit 0, locks 2.1.3, **writes `minimumReleaseAgeExclude: [ms@2.1.3]` to `pnpm-workspace.yaml`** | exit 1, `ERR_PNPM_NO_MATURE_MATCHING_VERSION`, nothing written |
  | Exact selector `--filter app update ms@2.1.3` | exit 0, writes the manifest, the lockfile and the exclusion | exit 1, nothing written, lockfile included |
  | Immature transitive: `debug 4.4.3` (exempted through `minimumReleaseAgeExclude: [debug]`) needs `ms ^2.1.3` | exit 0, appends `ms@2.1.3` | exit 1, nothing written |
  | Mature version available (`update -r`, `ms ^2.1.1`) | exit 0, mature version | the same |
  | Real immature release, F2: `--filter app update pnpm@12.28.0` | exit 0; appends 17 entries (`pnpm@12.28.0` and 16 `@pnpm/exe.*` platform packages) | not run |

  - **Without `</dev/null`** (Claude's shell; stdin isn't a TTY): strict still exits 1 with no prompt and writes nothing. The error's help text says "Run the install interactively to approve these picks", so a TTY would presumably prompt; not probed.
  - **Frozen installs don't apply the age gate.** Given a lockfile containing the immature `ms@2.1.3` with the exclusion removed, `install --frozen-lockfile` and `install --frozen-lockfile --lockfile-only` both exited 0, default and strict, and wrote nothing. The output still said "✓ Lockfile passes supply-chain policies". A strict frozen install of a mature lockfile also exited 0.
- **Not established:** behaviour with a TTY; whether some other setting (such as `trustLockfile`) makes frozen installs apply the age gate.
- **Consequence:**
  - `PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT=true` in the environment of the skill's pnpm commands turns a silent write to `pnpm-workspace.yaml` into a clean failure, without changing the workspace configuration.
  - It acts wherever pnpm resolves: previews and exact-version groups. A frozen apply is unaffected.

### Q17. What does `strictPeerDependencies: true` catch? Conflicting peers, not missing ones.
- **Fixture F3:**
  - `app`: `react ~18.2.0`, `react-dom ^18.2.0` locked at 18.2.0.
  - `other`: `ms ^2.1.1` locked at 2.1.2.
  - Seeded 2023-01-01. react-dom 18.3.1 declares peer `react ^18.3.1`.
- **Fixture F4:** one project with `react-dom ^18.2.0` and no `react`.
- **Result:**
  - **F3:** `pnpm update -r` exited 1 with `ERR_PNPM_PEER_DEP_ISSUES` (`✕ unmet peer react`). It fails the same way with `--lockfile-only`.
  - **F4:** `install --lockfile-only` exited 0 and **installed react 18.3.1 as an auto-installed peer**. The importer entry reads `react-dom: 18.3.1(react@18.3.1)`, react isn't among the project's dependencies, and the manifest is unchanged. `peers check --lockfile-only` reported "No peer dependency issues found". `~/dev`'s lockfile records `autoInstallPeers: true`, pnpm's default, which isn't set in config.
  - `peers check --lockfile-only` and `peers check` report the same issue that strict mode fails on (F3).
- **Consequence:** a passing strict install or peer check means no resolved peer is out of range. It says nothing about peers that were added silently, which have to be found in the lockfile: a peer suffix naming a package the importer doesn't declare.

### Q18. What does a failed `pnpm update -r` leave behind? Lockfile and `node_modules` changes for every project, and no manifest changes.
- **Fixture:** F3 with `node_modules` installed and the baseline committed.
- **Result:** `pnpm update -r` exited 1 (`ERR_PNPM_PEER_DEP_ISSUES`).
  - **Manifests: none written.** Neither `app`, where the conflict is, nor `other`, whose `ms` update was harmless.
  - **Lockfile: written for both projects.** `app` has `react-dom` with specifier `^18.3.1` at version `18.3.1(react@18.2.0)`; `other` has `ms` with specifier `^2.1.3` at 2.1.3.
  - **`node_modules`:** `app/node_modules/react-dom` was relinked to 18.3.1, and new `.pnpm` directories appeared: `react-dom@18.3.1_react@18.2.0` and `scheduler@0.23.2`.
  - **Sync check** (Q5): exit 1, naming only `react-dom (lockfile: ^18.3.1, manifest: ^18.2.0)`, although `other`'s `ms` specifier also differed (`^2.1.3` locked against `^2.1.1` declared).
  - **`peers check`**, both modes: exit 1.
- **Consequence:** after a failure, changes may reach the lockfile entries of projects unrelated to the failing package, and the sync check may not name all of them. Capture compares whole files against the checkpoint.

### Q19. Do restored files plus `pnpm install --frozen-lockfile` restore the installed state? Yes, except for orphaned store directories.
- **Fixtures:**
  - F3 after Q18's failure: the lockfile was restored (no manifest had been written).
  - Workspace copy W1 (Q21) after a frozen apply: `lint/package.json` and the lockfile were restored.
- **Result:**
  - Both exited 0. Manifests, lockfile, every project and root link, the hoisted links in `node_modules/.pnpm/node_modules`, the pnpm-managed skill links and `pnpm permissions list` were identical to the baseline snapshot.
  - **Orphans remain:** directories of versions no longer used stay in `node_modules/.pnpm` (F3: 2; W1: the 12 typescript-eslint 8.75.0 entries). No project links them and nothing is hoisted from them. A frozen apply leaves the replaced versions' directories in the same way (W1: the eleven 8.74.0 directories).
  - **F3 control:** deleting `node_modules` and running `install --frozen-lockfile --offline` gave the same links, hoisting and directories, minus the orphans, with a different `prunedAt` in `.modules.yaml`.
  - **`~/dev` vs a clean frozen install of the same lockfile** (read-only on `~/dev`, 2026-12-08). `~/dev` has more:
    - 143 more `.pnpm` directories (older versions);
    - 26 more hoisted links, pointing to them;
    - a dangling `ad-web-launcher/web-react/node_modules/@adarium/lint -> ../../../../../config/lint` (dated 2026-11-25);
    - a nested virtual store of 169 entries in `cascade-compiler/cascade-vscode/node_modules/.pnpm` (2026-11-27).

    The clean install had nothing that `~/dev` lacked. `~/dev`'s `.modules.yaml` has `prunedAt: Sun, 06 Dec 2026`.
- **Not established:** when pnpm prunes orphans on its own.
- **Incomplete (found in Q27):** this list of `~/dev`'s leftovers only compared links and `.pnpm` directories. It missed more than 1,500 real directories inside projects' own `node_modules`, and that 26 hoisted links are dangling.
- **Consequence:** "installed state restored" means everything reachable through links matches the baseline. `node_modules` isn't byte-identical, and pre-existing leftovers are neither created nor removed by a frozen install.

### Q20. Can packages be left out of `pnpm update -r` with negated selectors? Yes, by name, without freezing their dependencies.
- **Fixture N** (seeded 2023-01-01):
  - `app`: `debug ^4.3.1`, `micromatch 4.0.5` (exact), `react ~18.2.0`, `react-dom ^18.2.0`.
  - `other`: `debug ~4.3.1`, `ms ^2.1.1`.
- **Fixture N2** (seeded 2020-11-25: debug 4.3.1, ms 2.1.2):
  - `app`: `debug ^4.3.1`.
  - `other`: `ms ~2.1.1`.
- All runs used `--lockfile-only`.
- **Result:**

  | Selectors | Exit | Result |
  |---|---|---|
  | none | 1 | the peer conflict (Q17) |
  | `'!react-dom'` | 0 | react-dom stays 18.2.0 in manifest and lockfile. Everything else updates, transitive dependencies included |
  | `'!react*'` | 0 | the same as `'!react-dom'`: globs work |
  | `'!react-dom' '!debug'` | 0 | debug unchanged in both projects' manifests and the lockfile |
  | `'!react-dom' '!braces'` (a transitive-only package) | 0 | braces stays 3.0.2; its dependency fill-range still moves to 7.1.1 |
  | `'!react-dom' '!micromatch'` | 0 | micromatch's dependencies braces and picomatch still move |
  | N2: `'!ms'` | 0 | `other`'s `ms ~2.1.1` stays at 2.1.2, but debug 4.4.3 still brings in ms 2.1.3, so both 2.1.2 and 2.1.3 are locked |

- **Documented, not matching this observation:** the CHANGELOG says that with `--latest` and selectors, "excluded packages and their dependencies keep their locked versions". For in-range updates, dependencies of excluded packages moved.
- **Consequence:** excluding a package keeps its existing resolutions where they are. It doesn't keep a new version of that name out of the graph, and it doesn't freeze the package's dependencies.

### Q21. Is a preview made in a copy faithful, and does a frozen apply reproduce it? Yes, at fixture and full-workspace scale.
- **Fixtures:**
  - **F5** (F1's shape): preview with `pnpm update -r --lockfile-only` in a copy of the dependency files; copy the result into an installed copy of the baseline and run `pnpm install --frozen-lockfile`; compare with an in-place `pnpm update -r` on another installed copy.
  - **W0, W1, W2:** workspace copies of `~/dev` taken 2026-12-08 (see *How the probes were run*). W0 has only `package.json` in the `file:` target; W1 and W2 have the whole directory.
  - **EB:** `esbuild ~0.25.0` locked at 0.25.0, with `allowBuilds: esbuild: true`.
- **Result:**
  - **Parity, W0 against `~/dev`** (read-only on `~/dev`):
    - `pnpm install --lockfile-only` in the copy left the lockfile byte-identical.
    - `outdated -r --long --json`, with and without `--compatible`, and `peers check --lockfile-only` gave identical output once paths were normalised.
    - `config list` was identical except for the key order of `allowBuilds`, which also varies between runs of `pnpm config get allowBuilds --json`.
  - **Preview, W0** (strict, 2026-12-08 around 18:10Z): exit 0.
    - Changed `lint/package.json` (`typescript-eslint ^8.74.0` → `^8.75.0`) and the lockfile, nothing else; `pnpm-workspace.yaml` unchanged.
    - 12 package entries replaced: typescript-eslint, ten `@typescript-eslint/*` packages, and minimatch 11.0.10 → 11.0.11.
    - Direct changes appear in `importers`; transitive ones only in `packages` and `snapshots`.
  - **Baseline install, W1** (`install --frozen-lockfile`): exit 0, 656 packages, and it built `@swc/core@1.16.30` and `esbuild@0.28.2`. It created the four skill links with the same targets as `~/dev`, and `permissions list` matched `~/dev`.
  - **Frozen apply, W1:** with the previewed `lint/package.json` and lockfile copied in, `install --frozen-lockfile` exited 0. Afterwards both files were byte-identical to the preview, and links, skill links and permissions changed only for the typescript-eslint and minimatch entries.
  - **Control, W2** (installed baseline, in-place strict `pnpm update -r`): identical to W1 after its apply in files, `.pnpm` directories, all links, skill links and permissions. F5 gave the same result.
  - **Builds, EB:** the frozen apply of the previewed 0.25.12 exited 0 with `✓ 1 dependency was built: esbuild@0.25.12`. The binary reports 0.25.12, and nothing awaits approval.
  - **Mismatched files:** a frozen apply where the root manifest didn't match the lockfile (a copy error during the probe) exited 1, reporting `1 dependency was added: esbuild@~0.25.12`, and installed nothing new.
- **Not established:**
  - A frozen apply that brings in a new package needing build approval. Q9 covers install and update in general.
  - A G0 that changes `solid-js` or `@solidjs/web`. Q9 saw the skill links rewritten by a frozen install.
- **Consequence:** the files a preview produces can serve as the approved state. A frozen install of them reproduces an in-place update exactly.

### Q22. How do `file:` dependencies behave? Only the target's dependency fields matter, and an absent target fails everything.
- **Fixture FC:** project `front` with `debug ^4.3.1` and `rust-wasm: file:../rust/pkg`; the target has a `package.json` and one `.js` file.
- **In `~/dev`:**
  - The lockfile records `rust-wasm@file:rust-wasm-js/rust/pkg` with `resolution: {directory: rust-wasm-js/rust/pkg, type: directory}` and no dependencies.
  - The target is wasm-pack output, ignored through its own `.gitignore` (`*`).
- **Result:**

  | Target | Command | Result |
  |---|---|---|
  | present | `update -r --lockfile-only` | exit 0 |
  | absent | `update -r --lockfile-only`, `install --lockfile-only` | exit 1 ("Could not install from … as it does not exist"), nothing written |
  | absent | sync check, `install --frozen-lockfile` | exit 1, `ERR_PNPM_OUTDATED_LOCKFILE`, reason `local dependency "rust-wasm" at "rust/pkg" is outdated` |
  | dependency added (`ms`) | sync check | exit 1, same message |
  | dependency added | `update -r --lockfile-only` | exit 0; the lockfile now gives `rust-wasm` the dependency `ms 2.1.3` |
  | version and code changed, dependencies not | sync check | exit 0 |

  - A W0 preview with only the target's `package.json` present worked (`--lockfile-only`).
  - In `~/dev`, the Nx target `rust-wasm-js:build` runs `just build`. That runs `wasm` (`wasm-pack build --target bundler` in `rust-wasm-js/rust`, which regenerates the target), then `pnpm --dir frontend run build`. This was read from `rust-wasm-js/project.json` and `rust-wasm-js/Justfile`, not run.
- **Not established:** whether wasm-pack's generated `package.json` keeps the same dependency fields across builds.
- **Consequence:**
  - The target's `package.json` (existence and dependency fields) belongs to the baseline. An absent target, or dependency drift, blocks preview and apply.
  - An update absorbs a drifted target silently.
  - Validation that rebuilds the target changes a dependency input.

### Q23. Does `./nx run` pass `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN` through? Yes; without it, a task auto-installs.
- **Fixture NX:**
  - Nx 24.0.6: copies of `~/dev/nx`, `nx.json`, `.nx/nxw.js` and `.nx/installation`.
  - `app` has a `probe` script printing the variable, `process.stdout.isTTY` and `npm_config_user_agent`.
  - `cmd/project.json` has command targets `viapnpm` (`pnpm --dir app run probe`) and `direct` (`node -e …`).
  - Runs used `NX_NO_CLOUD=true` and `--skip-nx-cache`, with the daemon off (`NX_DAEMON=false`) and on.
- **Environment trap:** Claude's shell sets `NX_WORKSPACE_ROOT_PATH=/home/david/dev`. With it set, `./nx` run inside the fixture operated on `~/dev`: `show projects` listed `~/dev`'s projects and rewrote its project-graph cache in `.nx/workspace-data`. Every run below cleared it (`env -u NX_WORKSPACE_ROOT_PATH`), and `~/dev`'s graph file kept its mtime.
- **Result:**
  - The inferred `app:probe` target uses the `nx:run-script` executor and runs through pnpm 12.26.0 (`npm_config_user_agent`).
  - The value `error` reached all three targets with output styles `static`, `stream` and `tui`. `isTTY` was false in all of them; the parent shell has no TTY.
  - **Out-of-sync workspace** (`app`'s manifest changed from `ms ^2.1.1` to `^2.1.3`, lockfile at 2.1.2):

    | Target | Without the variable | With `=error` |
    |---|---|---|
    | `app:probe` | exit 0: lockfile rewritten, `ms` relinked to 2.1.3, task ran | exit 1, `ERR_PNPM_VERIFY_DEPS_BEFORE_RUN`, nothing written |
    | `cmd:viapnpm` | the same | the same |

  - With the daemon on, `app:probe` with `=error` in the out-of-sync state also exited 1 and wrote nothing.
- **Not established:**
  - Command targets that never call pnpm (`cargo`, `wasm-pack`) aren't protected by this variable.
  - Whether Nx's `.env` loading could override it. `~/dev` has no root `.env`.
- **Consequence:** validation runs with `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`, and with `NX_WORKSPACE_ROOT_PATH` set to the workspace actually being validated.

### Q24. Which documented commands give structured dependency data without parsing the lockfile? `pnpm list` does; the lockfile doesn't mark packages that need builds.
- **Probes** (2026-12-08):
  - `pnpm list -r --lockfile-only --json --depth Infinity` on F4 and on the workspace copy W0, after W0's strict preview. Neither had `node_modules`.
  - `pnpm sbom --sbom-format cyclonedx --lockfile-only` on F4.
  - `pnpm help ignored-builds`.
  - `grep -c requiresBuild` on `~/dev/pnpm-lock.yaml`.
- **Result:**
  - **`list` works from the lockfile alone, without `node_modules`.**
    - On W0 it printed 667,009 bytes of JSON in 0.08 s (maximum RSS 134 MB).
    - Top-level entries are projects with `path`, `private`, `name`, `version`, `dependencies` and `devDependencies`. The root project and nameless projects have no `name`.
    - Each node has `from`, `version`, `resolved`, `path` and nested `dependencies`. In all, 1,483 nodes; 379 carry `deduped: true` with a `dedupedDependenciesCount` and no children of their own.
    - `path` is the store path and includes the peer resolution: `react-dom@18.3.1_react@18.3.1` in F4, and `typescript-eslint@8.75.0_eslint@10.16.0_…_typescript@6.0.3` in W0.
    - In F4, the auto-installed `react` appears as a child of `react-dom`, with nothing marking it as a peer.
  - **`sbom`** (CycloneDX) has top-level `metadata`, `components` and `dependencies`. Each component has `name`, `version`, a `purl`, and the tarball URL with its SHA-512. `dependencies` is a flat list of `ref` → `dependsOn`. Peers aren't distinguished there either.
  - **`pnpm help ignored-builds`:** "Print the list of packages with blocked build scripts". The command itself wasn't run.
  - **`~/dev`'s lockfile contains no `requiresBuild` field**, so it doesn't say which packages have build scripts.
- **Not established:**
  - `list`'s exit code, which wasn't captured.
  - Whether deduplication can hide a second peer variant of the same version.
  - Whether `ignored-builds` writes anything.
- **Consequence:**
  - **The semantic diff can come from `list` output** (direct vs transitive by tree position, peer resolutions by path), with peer ranges, engines and deprecation from `pnpm view` for the changed packages. No YAML parser is needed, subject to stage 3's tests.
  - **Only an install reveals a build awaiting approval,** which is one reason the rehearsal installs in a validation workspace before `~/dev` changes.

### Q25. Does `verifyDepsBeforeRun` also react to changed settings? Yes. One command run with different settings rewrites the recorded ones.
- **Fixture STRICTSTATE** (isolated environment): one project, `ms ^2.1.1`. pnpm records an install's settings in `node_modules/.pnpm-workspace-state-v1.json` (`settings`: `allowBuilds`, `autoInstallPeers`, `minimumReleaseAge`, `nodeLinker`, … and `minimumReleaseAgeStrict` when set).
- **Result:**

  | Step | Command | Result | Recorded `minimumReleaseAgeStrict` |
  |---|---|---|---|
  | 1 | `install`, strict | exit 0 | `true` |
  | 2 | `run`, strict, `VERIFY_DEPS_BEFORE_RUN=error` | runs | `true` |
  | 3 | `exec` with neither setting (default verify mode `install`) | runs; pnpm silently re-validates the install | **absent** |
  | 4 | `run`, strict, `=error` | exit 1, `ERR_PNPM_VERIFY_DEPS_BEFORE_RUN`: "The value of the minimumReleaseAgeStrict setting has changed" | absent |
  | 5 | `install --frozen-lockfile`, strict | exit 0 | `true` |
  | 6 | `run`, strict, `=error` | runs | `true` |

  - **The same happened in stage 2's workspace 1:** after one `pnpm exec` from Claude's normal shell, all 43 matrix targets refused with that message. That workspace was set aside.
- **Consequence:**
  - Every pnpm command in a validation workspace, Nx tasks included, must use the identical environment.
  - In `~/dev`, a frozen install run with `PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT=true` would record a setting that the user's own commands don't use. The user's next ordinary `pnpm run` would then silently re-validate and rewrite it (step 3).

### Q26. Does a validation workspace reproduce the dependency state of `~/dev`? Yes: a copy of the source plus a frozen install.
- **Procedure:**
  - copy everything `git ls-files -co --exclude-standard` lists (1,149 files, including the dirty ones), `rust-wasm-js/rust/pkg`, `.nx/nxw.js` and `.nx/installation`;
  - then `pnpm install --frozen-lockfile` in the reduced environment.
- **Result:**
  - **Copy:** every source and dependency file is byte-identical to `~/dev` (sha256 over the full list), and the `file:` target is identical. 19 MB, plus 74 MB of `.nx/installation`.
  - **Install:**
    - cold store: 11.6 s, 656 packages downloaded, `@swc/core` and `esbuild` built, store 520 MB;
    - warm store: 1.5–1.6 s, 0 downloaded (`resolved 656, reused 655`), esbuild's build taken from the side-effects cache and `@swc/core` built again. The store stayed at 520 MB.
  - **The `.pnpm` set:** 656 directories. `pnpm list --lockfile-only --json --depth Infinity` names 844. The 188 others are exactly the optional packages pnpm skipped on this platform, as listed under `skipped` in `node_modules/.modules.yaml` (JSON in pnpm 12.26.0), mainly other platforms' binaries. No directory exists beyond the lockfile's set.
  - **`pnpm list` can't make that distinction:** without `--lockfile-only` it also names 844 packages, and it marks nothing as optional or skipped (node keys: `from`, `version`, `resolved`, `path`, `dependencies`, `deduped`, `dedupedDependenciesCount`).
  - **Symlinks:** all 1,889 resolve inside the workspace.
  - **Checks:** the four skill links have the same targets as in `~/dev`; the sync check exits 0; `peers check` finds nothing; `permissions list` is identical to `~/dev`.
  - **Repeatability:** three workspaces built this way had identical `.pnpm` sets.
  - **Disk:** with a warm store, a workspace adds 128 MB beyond the store: 76 MB `.nx`, 22 MB source and build outputs, 28 MB `node_modules`. The store and the workspaces share one filesystem, so package files are hardlinked.
- **Not established:** a documented command that lists the optional packages pnpm skipped.
- **Consequence:** the helper can confirm "no extra package" with documented output alone. Confirming "nothing missing except platform skips" needs either `.modules.yaml` (internal to pnpm), or each missing package's `os`/`cpu`/`libc` from `pnpm view`.

### Q27. Can anything outside the approved graph satisfy an import in a validation workspace? Not with the reduced environment. In `~/dev`, leftovers can.
- **Result, validation workspace:**
  - No `node_modules` in any directory above it. Node's global folders (`~/.node_modules`, `~/.node_libraries`, `<prefix>/lib/node`) don't exist. A process sees only the 11 variables of the reduced environment.
  - **Global binaries:** Claude's normal `PATH` reaches a global `tsc` (`~/.local/share/pnpm/bin/tsc`, TypeScript 7.0.2), `wasm-pack` and `cargo` (`~/.cargo/bin`), Windows Node (`/mnt/c/Program Files/nodejs`), and `/usr/bin/node`. `pnpm exec tsc --version` at the workspace root, which declares no dependencies, printed `Version 7.0.2` from Claude's normal shell, and `Command "tsc" not found` in the reduced environment. The reduced environment reaches `node`, `npm` and `pnpm` from the private `bin/`, plus `/usr/bin` and `/bin`, which include `just`.
  - **Absolute paths in source:** no source file refers to `/home/david/dev`. `web-react`'s token files carry stale `file://wsl.localhost/.../home/david/repos/...` comments, which no tool resolves.
- **Result, `~/dev`'s leftovers (read-only):**
  - All 26 orphan hoisted links are **dangling**.
  - 195 links reach the 143 orphaned `.pnpm` directories, all from inside other orphaned directories. None comes from a project, the root, the hoisted directory or a store directory in use. Nothing from outside links into the nested store in `cascade-compiler/cascade-vscode`.
  - **Eleven projects' own `node_modules` hold more than 1,500 real directories**, where pnpm creates only links. For example: `lint` 223, `css-variable-completion` 160, `cascade-compiler` 47, `rust-wasm-js/frontend` 72. The clean workspace has none.
  - **One of them hides a real defect.** `lint` imports `eslint`, which its manifest doesn't declare. In `~/dev`, that import resolves to `lint/node_modules/eslint/lib/api.js`, a real directory dated 2026-11-25; in the validation workspace it isn't found.
- **Negative control:**
  - **Fixture:** a hardlink clone of a validation workspace, with two of `~/dev`'s orphan hoisted links (`@types/debug`, `character-entities`) recreated with identical link text, and minimal stand-in packages at their targets.
  - A script imports both from inside `ms@2.1.3`, which declares no dependencies.
  - In the fixture, CommonJS `require('@types/debug')` and ESM `import('character-entities')` both load. In the validation workspace they fail with `MODULE_NOT_FOUND` and `ERR_MODULE_NOT_FOUND`. The correspondence check (Q26) flags both injected directories as extra.
- **Not established:** pnpm hoists every package into `.pnpm/node_modules`, so a package in the store can import any package *in the approved graph* without declaring it, in a validation workspace too. Isolation doesn't address that; it's inside the graph by pnpm's design.
- **Consequence:** the baseline's leftover inventory also needs the non-link entries in projects' `node_modules` (Q19 missed them).

### Q28. Do Nx and the input-integrity check behave in a validation workspace? Yes.
- **Nx:**
  - A canary project (only a `project.json`, which Nx discovers and pnpm doesn't) existed only in the workspace.
  - `./nx show projects --json` listed 17 projects, the canary among them, and every project's `root` exists inside the workspace.
  - Nx created `.nx/workspace-data/` in the workspace. `~/dev/.nx/workspace-data` was byte-identical before and after.
  - No daemon was started, and the copied `.nx/installation` was still identical to `~/dev`'s afterwards.
- **Input integrity:**
  - 21 protected inputs were hashed: root `package.json`, lockfile, `pnpm-workspace.yaml`, the `file:` target's `package.json`, 14 workspace manifests and 3 `Cargo.lock` files.
  - A fixture Nx command target added a devDependency to `lint/package.json` and exited 0. The comparison flagged `lint/package.json`, so the result was **invalid**.
  - The next guarded task did refuse, but because of Q25's settings drift, not the changed manifest, so this run doesn't show a refusal on manifest drift. Q23 shows that refusal on its own.
- **Consequence:** pass/fail alone isn't enough; every result needs the hash comparison.

### Q29. What does the baseline matrix give in validation workspaces? Reproducible results; two kinds of difference from `~/dev`.
- **Probe:** 43 targets across 13 named projects, built from package scripts by [validation.md's rules](validation.md#which-targets). Each ran once through `./nx run … --skip-nx-cache --output-style=static`, with input hashes taken around every target, in two fresh workspaces (A and B).
- **Result:**
  - A and B are identical in every cell (outcome and exit code): 22 pass, 20 fail, 1 no coverage, 0 invalid. A took 90 s, B 84 s; the summed target time was 78 s.
  - **Failures that would also occur in `~/dev`.** Each was confirmed by an identical module resolution in both trees, or by identical inputs:
    - `test` in `cascade`, `cascade-vscode`, `css-variable-completion`, `dasx`, `match-suggestions`, `project-lint`, `slice-maps`, `unfolder`: their `vitest.config.ts` imports `../../vitest.coverage-exclude.ts` or `../../../…`, which doesn't exist anywhere; from `~/dev` it resolves to `/home/david/vitest.coverage-exclude.ts`, which is absent.
    - `web-react` `type`, `oxlint`, `eslint`: they import `@adarium/lint`, which isn't found in either tree (in `~/dev` the link is dangling).
    - `web-react` `knip`: an identical report with or without `cascade-compiler/generated`.
    - `rust-wasm-js-frontend:build`: `solid-js/web` isn't exported by solid-js 2 (`ERR_PACKAGE_PATH_NOT_EXPORTED` in both), plus a type error in `App.tsx`.
    - `depend-vscode:type`: TS6059, `vitest.config.ts` lies outside `rootDir`.
    - `lint:test`, the oxlint test: the rule reads `lint/tsconfig.paths.json`, which doesn't exist in either tree.
    - `depend-frontend` `stylelint` (documented as failing) and `knip`; `test` is no coverage (documented).
  - **Failures caused by the leftovers in `~/dev` (the workspace is right):** `lint:type`, and `lint:test`'s ESLint-based test, fail only because `eslint` is undeclared (Q27). With an `eslint` link added, `lint:type` passes.
  - **Failures caused by the copy (a gap):** `web-react` `test` and `build` fail because `cascade-compiler/generated/` is absent. It's git-ignored build output that `web-react` imports through `cascade/generated`. With it copied in from `~/dev`, `test` passes (49 files) and `build` passes.
- **Not established:**
  - The matrix wasn't run in `~/dev`; that would write into it. "Would also occur in `~/dev`" rests on identical resolution and inputs, not on running there.
  - Whether other git-ignored inputs matter. `web-react/.env` and `.env.production` exist and were neither copied nor tested.
- **Consequence:** the copy procedure doesn't reproduce `~/dev` faithfully while git-ignored **inputs** like `cascade-compiler/generated` are missing. How such inputs are identified and supplied is unresolved.

### Q30. How is `cascade-compiler/generated/` produced in a validation workspace, and what does the matrix give then? Two documented commands, writing only inside `cascade-compiler/`.
- **Probe** (2026-12-09): two fresh validation workspaces (`baseline-4`, `baseline-5`), built and installed as in Q26, in the reduced environment. Every file outside `node_modules` and `.nx` was hashed before and after the steps. `~/dev` was snapshotted before and after (git status, dirty and dependency file hashes, `cascade-compiler/generated/` and `dist/`, all links, the `.pnpm` list).
- **What the package declares** (`cascade-compiler/package.json`, `src/cli.ts`, `src/entries/`):
  - `generate` is `pnpm run build && node dist/cli.js build ../..`.
  - `build <dir>` walks *up* from `<dir>` to the first `cascade.config.json`, then writes every output under the compiler package's own `generated/`.
  - From `cascade-compiler/`, `../..` is `/home/david`, above the workspace. No `cascade.config.json` exists there or above it, so **the declared `generate` can't find its project**: the path is left from an earlier layout.
  - The only config is `ad-web-launcher/web-react/cascade.config.json`. `pathPatches` (prepend a comment to token and CSS files) is enabled, but the patch targets are absolute paths joined under `generated/`, so they don't exist and are skipped.
- **Result:**
  - **The step that works:** `pnpm --filter cascade run build`, then `pnpm --filter cascade exec node dist/cli.js build ../ad-web-launcher/web-react`. Both exit 0.
  - **What they write:** only `cascade-compiler/dist/` (the compiler's own build) and `cascade-compiler/generated/` (tokens, presets, metadata, package index). No source file changes; the CSS and JSONC patches report skipped. The protected inputs are unchanged.
  - **Diagnostics,** not failures: two unused carousel CSS variables, an unusable preset selector, a camelCase conversion in `tokens/svg.jsonc`.
  - **Compared with `~/dev`'s `generated/` (dated 2026-11-26):** identical except `metadata/extension.jsonc`, whose `cssPath` values are absolute paths of the generating checkout. The copy's point into the validation workspace; `~/dev`'s point at `/home/david/repos/...`, which no longer exists. Between the two workspaces, that file is identical once the workspace path is normalised.
  - **The baseline matrix, rerun with the step** (43 targets, runs C and D): identical in every cell. 24 pass, 18 fail, 1 no coverage, 0 invalid; 87 s and 81 s.
    - Against Q29, the only changes are `web-react`'s `test` (49 files, 701 tests) and `build`, which now pass.
    - Every remaining failure has the cause Q29 recorded: eight `test` targets can't resolve `vitest.coverage-exclude.ts`; `depend-vscode:type` TS6059; `lint` `type`/`test` (undeclared `eslint`, and the missing `tsconfig.paths.json`); `rust-wasm-js-frontend:build`; `web-react` `type`/`oxlint`/`eslint` (`@adarium/lint`) and `knip`; `depend-frontend` `stylelint` and `knip`.
  - **`~/dev` after both rounds:** identical. The `~/dev` directory's own mtime moved again with no entry in it changed; the cause isn't known.
- **Not established:**
  - Whether any test reads the `cssPath` values in `extension.jsonc`. The suites that could (`css-variable-completion`, `cascade-vscode`) fail earlier, on the missing coverage file.
  - `web-react/.env` and `.env.production` remain unexamined. `web-react`'s `test` and `build` pass without them.
- **Consequence:**
  - The validation workspace's generation step is the working invocation above, run after the install and before the matrix.
  - The package's own `generate` script is broken as declared. Fixing it is a change to `~/dev`, which is the user's decision; the skill doesn't make it.

## Other findings

- **`pnpm run` and `pnpm exec` install automatically when the workspace is out of sync.** The `verifyDepsBeforeRun` setting defaults to installing, and isn't set in `~/dev`. In an out-of-sync fixture, `pnpm run hello` in `app` rewrote the lockfile and `node_modules` before running, re-resolving `lib`'s `ms`.
  - Setting `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error` (or `--config.verify-deps-before-run=error`) makes it refuse with `ERR_PNPM_VERIFY_DEPS_BEFORE_RUN`, exit 1, writing nothing. When in sync, the script runs normally and only pnpm's state file in `node_modules` changes.
  - **Consequence:** validation must run with `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`. `./nx run` passes the variable through, and without it an Nx task auto-installs too (Q23).
- **Skill links (KC-005):** with `permissions`/`skills.dirs` configured as in `~/dev`, pnpm rewrites the links in `.claude/skills/` on update and on the rollback-style frozen install. Their targets are `../../node_modules/.pnpm/solid-js@<installed version>/node_modules/solid-js/skills/<name>`. The `# pnpm` block in `.claude/skills/.gitignore` is maintained unchanged. The links are written outside `node_modules`, so an update changes them in the working tree.
- **`vsce` and `@types/vscode` (KC-004):** `@vscode/vsce` 4.1.1 refuses to package with `ERROR @types/vscode ^1.146.0 greater than engines.vscode ^1.134.0`, exit 1. Raising `engines.vscode` to `^1.146.0`, or using `@types/vscode 1.134.0`, packages successfully.
- **Lockfile layout:** `pnpm-lock.yaml` holds two YAML documents: one for pnpm itself (`packageManagerDependencies`), then the dependency lockfile. Tools must treat it as opaque bytes or parse both documents.
