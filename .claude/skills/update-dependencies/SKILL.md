---
name: update-dependencies
description: "Update the ~/dev workspace's pnpm dependencies to their latest versions, majors included, under strictPeerDependencies; explain what stays outdated and why; upgrade single packages; check or update pnpm itself. Use for requests such as \"update dependencies\", \"get everything to latest\", \"what's still outdated?\", \"why couldn't X be updated?\", \"upgrade X\", \"update pnpm\" or \"is pnpm outdated?\"."
---

# Updating dependencies

The goal is every direct dependency of every workspace project on its latest version, majors included. Our own ranges in `package.json` are not limits: pnpm rewrites them. Ranges that *other* packages declare, peer ranges above all, are real constraints, and `strictPeerDependencies: true` (in `pnpm-workspace.yaml`) makes pnpm refuse any resolution that breaks one.

pnpm does the dependency management. You run its commands from the workspace root, read their output, investigate what didn't move and report. Don't build lists, graphs or scripts on top of it.

## Rules
- Run every pnpm and Git command in this skill from the workspace root, wherever the session started.
  - **Find the root once:** `git rev-parse --show-toplevel`, and check that the directory it prints contains `pnpm-workspace.yaml`.
  - **Prefix each command with `cd <root> &&`.** A `cd` doesn't carry over between shell calls when the root is above the launch directory.
  - **Why:** Git pathspecs such as `package.json` are relative to the current directory.
- Always pass `'!pnpm'` with `--latest`. Without it, a bulk run also bumps the root `packageManager` pin, and pnpm is updated only on request (see *pnpm itself*).
- Never use `--force` or disable strict peers. pnpm's error hint suggests `strictPeerDependencies: false`: ignore it. Never edit `pnpm-lock.yaml` by hand.
- No Git state changes (add, commit, push, reset, checkout, restore, stash, branch). Read-only Git (`status`, `diff`, `log`, `show`) is fine.
- Don't run tests, builds, lint, type checks or Nx targets unless the user asks.
- Ask first before any of these:
  - adding `overrides` or `peerDependencyRules` (`pnpm audit --fix` adds overrides by default);
  - using `--peer`;
  - editing `engines`;
  - adding or removing a dependency pnpm didn't add itself;
  - changing source code;
  - restoring a manifest or undoing an update;
  - updating pnpm when it wasn't asked for.

## Update everything
1. **Starting state:** `git status --short -- package.json '**/package.json' pnpm-lock.yaml pnpm-workspace.yaml`. Existing changes are normal. Note them so the report credits only this run's changes. If they make it impossible to tell what this run changed, explain and ask.
2. **Try latest:** `pnpm update -r --latest '!pnpm'`. If it succeeds, go to step 4.
3. **If it fails, read the error.**
   - **`ERR_PNPM_PEER_DEP_ISSUES`.** pnpm lists, per project, the peer, the installed version and which packages want which range. The installed version is usually the one `--latest` moved too far. Example: `lint ✕ unmet peer typescript, Installed: 7.0.2, Wanted ">=4.8.4 <6.1.0": typescript-eslint@8.75.0`.
   - **Check the package that wants the range:** `pnpm view <it>@latest version peerDependencies`. If a newer version accepts the moved package, try moving the two together instead of holding back.
   - **What the failure left:** no changes to manifests, lockfile or `pnpm-workspace.yaml`. `node_modules` is left in the failed state, and the next `pnpm update` or `pnpm install` brings it back in line.
   - **Baseline:** run `pnpm update -r` for an in-range update.
   - **Retry:** `pnpm update -r --latest '!pnpm' '!<blocked>' …`. Repeat while each retry makes progress and pnpm names a clear blocker. An exclusion applies to the whole workspace.
   - **Any other error:** report it verbatim and stop. If you stop right after a failed run, run `pnpm install` so `node_modules` matches the lockfile again.
4. **What's left:** `pnpm outdated -r` (exit 1 only means something is outdated). Investigate each remaining package (below). If its new version only needs a partner, try them together: `pnpm update -r --latest '!pnpm' <pkg> <partner>`.
5. **Warnings:** `pnpm audit deprecations` and `pnpm audit`, once. Exit 1 means findings, not failure.
6. **Report.**

## Upgrade one package
`pnpm update -r --latest '!pnpm' <pkg> [<partner> …]`. Globs such as `'@vitejs/devtools*'` work. If it fails, investigate the error rather than falling back to a bulk update.

## What's outdated, and why
Run `pnpm outdated -r` (read-only), then go only as far as needed to establish a reason:
- `pnpm why -r <pkg> --ranges` shows who declares which range on the package.
- `pnpm view <declarer>@latest version peerDependencies` shows whether the blocker is already at its latest, or a newer version lifts the limit.
- `pnpm view <pkg>@latest peerDependencies peerDependenciesMeta` shows what the new version needs. Optional peers don't block.
- `pnpm outdated -r --long` shows deprecation notices.
- `pnpm peers check` checks the installed tree.
- A release younger than pnpm's default 24-hour `minimumReleaseAge` is neither offered nor chosen. That's expected, not a blocker.

State a reason only when command output shows it; otherwise say "reason not established". An outdated entry `pnpm (dev)` whose dependent is the workspace root is the `packageManager` pin: report it under pnpm.

## pnpm itself
Only when asked.
1. **Check:** compare `pnpm --version`, the `latest` tag from `pnpm view pnpm dist-tags`, the root `packageManager` and the lockfile's `packageManagerDependencies`.
2. **Update:** `pnpm self-update` or `pnpm self-update <version>`. Inside the workspace it updates the global pnpm, the root pin and any `engines.pnpm`.
3. **Confirm:** `pnpm --version`, the pin and the lockfile entry agree. If the lockfile lags, run `pnpm install`.
4. **Too new:** if self-update says `latest` is still within the release-age cutoff, report that rather than forcing a version.

## Report
Keep it concise.
- **Updated:** taken from pnpm's own `↑ <pkg> <old> → <new>  in <project>` lines, excluding changes that were already present.
- **Not updated:** package, current → latest, projects, and the established reason or "reason not established".
- **Warnings:**
  - peer issues;
  - deprecations;
  - relevant audit findings, noting when a fix would need an override;
  - unresolved pnpm errors;
  - a `node_modules` left out of line with the lockfile.
- **pnpm:** installed vs latest version.

## pnpm 12.29.0 notes
Verified on pnpm 12.29.0 on 2026-12-14. If `pnpm --version` differs, treat these as unverified.
- `--latest` rewrites our ranges, keeping `^` or `~`. It covers `dependencies`, `devDependencies` and `optionalDependencies`; `peerDependencies` move only with `--peer`.
- A bulk `--latest` run without `'!pnpm'` moves the `packageManager` pin. Runs that name packages leave it alone.
- Negated selectors, named packages and globs combine in one command.
- One unmet peer fails the whole run, but only `node_modules` is changed (`pnpm peers check` fails until `pnpm install` or `pnpm update -r`).
- `pnpm outdated -r` lists direct dependencies only.
- The self-update behaviour comes from pnpm's CHANGELOG and hasn't been exercised here.
