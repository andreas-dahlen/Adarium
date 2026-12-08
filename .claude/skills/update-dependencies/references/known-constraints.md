# Known compatibility constraints

This notebook keeps the compatibility knowledge that outlives a single run: why a package is held back, which packages must move together, which rule a tool enforces. It exists so the next run starts from what was already learned instead of rediscovering it. Entries are **hints that get re-checked, not facts to trust**. Each one carries the command that re-verifies it, and the skill runs that command before relying on the entry. A stale entry therefore costs one registry query, never a wrong decision.

Constraints specific to one project's code or setup belong in that project's `CLAUDE.md`. An entry here may link there.

## Entry format

| Field | What it holds |
|---|---|
| **Applies to** | Projects and packages concerned. |
| **Constraint** | What can't change, or what must change together. |
| **Evidence** | `verified`: re-checked by running a command and observing the result. `inferred`: reasoned from documentation or tool behaviour, not observed here. `historical`: from old notes, recipes or commit history. |
| **Source** | Where the evidence came from. |
| **Verify with** | A command that re-checks it, preferably read-only. |
| **Last verified** | Date and run ID (or the investigation that established it). |
| **Lifting condition** | What would make the constraint go away. |

## How entries are used

Before relying on an entry, run its *Verify with* command.
- **verified:** may hold an update back, or force a grouping, if the re-check still holds. If the re-check no longer holds, don't rely on the entry; propose updating it.
- **inferred:** can't block anything on its own. It triggers a check, and the plan says the evidence is inferred.
- **historical:** a research prompt only.

## How entries change

Every change to this file needs **its own approval**: adding, updating, re-dating, changing status, or removing an entry. Approving a plan, a group or a rollback doesn't cover it. The end-of-run report proposes each change as an exact diff, and it's written only after the user approves that change.

---

## KC-001: typescript-eslint caps TypeScript below 6.1

- **Applies to:** `lint` (`typescript ^6.0.3`, `typescript-eslint ^8.74.0`). Every other project is on TypeScript 7.
- **Constraint:** `lint` can't move to TypeScript 7 while the newest `typescript-eslint` has peer `typescript >=4.8.4 <6.1.0`.
- **Evidence:** verified.
- **Source:** `pnpm view typescript-eslint@latest version peerDependencies --json` returned `8.74.0` with `"typescript": ">=4.8.4 <6.1.0"` on 2026-12-07.
- **Verify with:** `pnpm view typescript-eslint@latest version peerDependencies --json` and `pnpm view @typescript-eslint/parser@latest peerDependencies --json`.
- **Last verified:** 2026-12-07 (pre-skill investigation).
- **Lifting condition:** a `typescript-eslint` release whose `typescript` peer range includes the target TypeScript version.

## KC-002: stylelint and its configs move together

- **Applies to:** `web-react`, `depend-frontend` (`stylelint`, `stylelint-config-standard`, `stylelint-config-css-modules`).
- **Constraint:** `stylelint-config-standard@41` requires `stylelint ^18.0.0`, so stylelint 17 → 18 and config-standard 40 → 41 are one group. `stylelint-config-css-modules@4.7.0` accepts both 17 and 18.
- **Evidence:** verified.
- **Source:** `pnpm view stylelint-config-standard@41.1.0 peerDependencies --json` returned `{"stylelint":"^18.0.0"}`. `pnpm view stylelint-config-css-modules@4.7.0 peerDependencies --json` returned a range including `^17.0.0 || ^18.0.0`. Both on 2026-12-07.
- **Verify with:** the same two commands, with the target versions.
- **Last verified:** 2026-12-07 (pre-skill investigation).
- **Lifting condition:** the grouping requirement lifts when the relevant config packages' peer ranges (`stylelint-config-standard`, `stylelint-config-css-modules`) no longer require the coupled Stylelint versions, so Stylelint can move without them.

## KC-003: @vitejs/devtools 0.9 adds a required peer

- **Applies to:** `depend-frontend` (`@vitejs/devtools`, `-oxc`, `-rolldown`, `-vite`, `-vitest`, all `^0.8.3`).
- **Constraint:** `@vitejs/devtools@0.9.1` declares peers on its sibling packages `^0.9.1`, **including `@vitejs/devtools-vite-task`, which isn't a dependency today**. The upgrade is one group, and it includes a Tier 3 decision to add that package.
- **Evidence:** verified.
- **Source:** `pnpm view @vitejs/devtools@0.9.1 peerDependencies --json` on 2026-12-07.
- **Verify with:** `pnpm view @vitejs/devtools@<target> peerDependencies --json`.
- **Last verified:** 2026-12-07 (pre-skill investigation).
- **Lifting condition:** re-check for every target version. The peer set may change again.

## KC-004: @types/vscode must not exceed engines.vscode

- **Applies to:** every VS Code extension: `cascade-vscode`, `css-variable-completion`, `depend-vscode`, `match-suggestions`, `project-lint`, `slice-maps`, `unfolder`.
- **Constraint:** `vsce` is understood to refuse to package an extension whose `@types/vscode` is newer than its `engines.vscode`, because the types would allow APIs the declared minimum VS Code lacks. Updating `@types/vscode` past `engines.vscode` therefore needs an `engines` change (Tier 3), or the update is held back.
- **Evidence:** inferred. This is known vsce behaviour, not yet observed here.
- **Current state:** every extension declares `@types/vscode ^1.146.0` with a minimum `engines.vscode` of `^1.134.0` (2026-12-07). That's a declared mismatch of 1.146 vs 1.134. Report it as a baseline condition to investigate. Don't treat the baseline as broken, or say packaging fails, until the disposable-copy `vsce` test confirms the behaviour.
- **Source:** the manifests (read 2026-12-07); vsce's packaging check.
- **Verify with:** a static comparison of the two minimum versions in each extension manifest (read-only). To confirm the vsce behaviour itself, run `pnpm run package` in a disposable copy (stage 2; it writes a `.vsix`).
- **Last verified:** not yet.
- **Lifting condition:** none. It's a permanent rule of vsce. The variable is which `engines.vscode` the user chooses to support.

## KC-005: pnpm-managed skill links follow the installed solid versions

- **Applies to:** `solid-js`, `@solidjs/web`. The links in `.claude/skills/` are `reactivity-diagnostics`, `solid-2.0`, `solid-2.0-cheatsheet` (→ `node_modules/.pnpm/solid-js@2.0.4/...`) and `server-components` (→ `node_modules/.pnpm/@solidjs+web@2.0.4_solid-js@2.0.4/...`).
- **Constraint:** the link targets contain the installed version. An update to either package changes the store path, so the links must be rewritten by pnpm or they break. They're governed by `permissions` and `skills.dirs` in `pnpm-workspace.yaml` and listed in the `# pnpm` block of `.claude/skills/.gitignore`.
- **Evidence:** verified for the current state (`ls -la .claude/skills`, 2026-12-07). Inferred that pnpm rewrites the links on install.
- **Verify with:** the skill-link check in [validation.md](validation.md#post-install-checks) (post-install check 3), run from the workspace root. It confirms that each link listed above exists as a symlink and resolves, and prints its target.
  - It doesn't prove the links point to the currently installed versions of `solid-js` and `@solidjs/web`.
  - It replaced a `find … -print` check on 2026-12-08. That check printed nothing, which counted as a pass, when run outside the workspace root or when a link had been deleted rather than broken.
  - Stage 2 must observe whether pnpm rewrites these links during installation, and record that behaviour along with the expected link targets.
- **Last verified:** 2026-12-07 (pre-skill investigation; current state only).
- **Lifting condition:** none. Re-check after every install that touches either package (stage 2 observes the rewrite behaviour).

## KC-006: the `check-ts-v` recipe tracks the TypeScript cap

- **Applies to:** `lint`; see KC-001.
- **Constraint:** the Justfile's `check-ts-v` recipe (in its "DELETABLES" section) queries the `typescript` peer range of `typescript-eslint` and `@typescript-eslint/parser`. This suggests the user has been watching for KC-001 to lift.
- **Evidence:** historical.
- **Source:** `Justfile`, read 2026-12-07.
- **Verify with:** KC-001's commands.
- **Last verified:** 2026-12-07 (the recipe exists).
- **Lifting condition:** KC-001 lifts, or the recipe is removed.
