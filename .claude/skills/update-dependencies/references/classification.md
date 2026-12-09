# Classifying, grouping and planning updates

This reference turns the raw evidence into a plan the user can approve:
- what the routine refresh (G0) changes;
- what each remaining update is, and which updates must move together;
- how much evidence each one needs;
- how the plan is presented.

It covers phases 2–5 of [SKILL.md](../SKILL.md#workflow). Validation is in [validation.md](validation.md), and rollback in [rollback.md](rollback.md). How previews and approvals are recorded is in [helper.md](helper.md#previews-and-approvals).

## Inputs

1. **`pnpm outdated -r --long --json`** (available). It shows what is behind, with these limits ([pnpm-behaviour.md](pnpm-behaviour.md) Q10, Q15):
   - It lists **direct dependencies only** and applies the one-day release-age gate. It doesn't show what G0 would change in transitive dependencies.
   - Entries are keyed by name only when a package is used one way. Otherwise they split per installed version and dependency type (`ms@2.1.1`, `ms@2.1.1 (dev)`). Read the package name from `latestManifest.name`, not from the key.
   - `wanted` is the version the lockfile currently has, not the newest version in range.
   - With `--compatible`, `latest` becomes the newest version within the current range.
   - Exit code 1 means something is outdated; it isn't an error.
2. **The manifests:** the specifier (`^`, `~`, exact, `workspace:`, `file:`), dependency type, `peerDependencies`, `engines`.
3. **The G0 preview's semantic diff**: exactly what the routine refresh would change, direct and transitive ([helper.md](helper.md#semantic-diff)).
4. **Registry metadata for an exact version:** `pnpm view <pkg>@<x.y.z> peerDependencies engines deprecated --json` (available). Always ask for an exact version. Given a range, `pnpm view` returns the `latest` dist-tag if it fits, and it ignores the release-age gate, so it can name a version pnpm wouldn't install (Q15).
5. **[known-constraints.md](known-constraints.md),** each entry re-verified before use.

Never touch `workspace:`, `file:`, `link:`, git or tag specifiers. Report them, but they aren't registry updates. For example, `rust-wasm` in `rust-wasm-js/frontend` is `file:../rust/pkg`.

## Target versions

- **Within range:** whatever G0's preview resolved. pnpm takes the `latest` tag if it fits the range and is at least a day old; otherwise the newest version that is at least a day old (Q15). Don't predict the target; read it from the preview.
- **Outside range:** an exact version, at least a day old. In strict mode, pnpm refuses a younger one (Q16). Normally this is the newest such version; when that one isn't viable, the plan names the version proposed instead and says why.
- **Never pick a version silently.** The plan states the target for every package, and the approved preview contains exactly that.

## G0: the routine refresh

G0 is what `pnpm update -r` would do, resolved in a preview copy of the baseline ([pnpm-behaviour.md](pnpm-behaviour.md) Q14):
- every direct dependency moves to its target within its declared range, and its manifest lower bound is rewritten (`^4.3.1` → `^4.4.3`);
- every transitive dependency is re-resolved within its parent's declared range, to unlimited depth;
- exact pins, `workspace:` and `file:` specifiers don't move.

G0 is always the first group, and it's approved once, as its exact preview (Tier 1). It's applied like any other group, with the same checkpoint, validation and rollback.

The user may instead **defer** G0, for example when its changes aren't worth the validation overhead yet. `defer G0 --quote "<their words>"` sets it aside for the rest of the run ([helper.md](helper.md#previews-and-approvals)), and investigated groups then build on the baseline. Deferring isn't excluding: there's no new G0 preview and no approval, and the G0 changes return, re-resolved, in a later run.

### What the plan shows for G0
The diff separates **direct changes**, per project and dependency type, from **transitive changes**. Lines that deserve attention carry flags. Flagged lines are listed individually, never folded into a count:

| Flag | Meaning |
|---|---|
| toolchain | An in-range update of `typescript`, `vite`, `vitest`, `eslint`, `oxlint` or `@types/node`. These stay in G0, flagged: their effects reach every consumer. |
| peer-range change | The new version's peer ranges differ from the current version's. |
| new or removed package | The refresh adds or drops a package from the graph. |
| auto-installed peer | The change newly requires a peer the project doesn't declare, so pnpm will add it silently. Strict peer checking doesn't catch this (Q17). A peer the old version already required isn't flagged again: it's a baseline condition. |
| engines change | The new version's `engines` differs from the current version's. The plan states whether it's narrower than what the project declares or runs on. |
| deprecated | The new version is deprecated; pnpm prints a notice during the preview. |
| excluded name reappears | A package excluded from G0 still enters the graph at a new version, because another update requires it (Q20). |

The user may ask to exclude any line. Each exclusion means a new preview, and a new approval.

### When the preview fails

| Outcome | What to do |
|---|---|
| Peer conflict (`ERR_PNPM_PEER_DEP_ISSUES`) | Exclude the package named in the conflict and preview again. The package becomes a candidate for an investigated group. |
| Immature version (`ERR_PNPM_NO_MATURE_MATCHING_VERSION`) | Exclude the package that needs it and preview again. Report it as waiting for the release-age gate. |
| Configuration write (`pnpm-workspace.yaml` or the root `package.json` changed) | The preview is invalid. Stop and report it; any such change is a Tier 3 decision. |
| Other | Stop and report pnpm's output. |

**What exclusion means.** An exclusion is a negated selector (`'!react-dom'`, `'!react*'`). It matches by name in every project, including transitive-only names. It keeps that name's existing resolutions where they are, but (Q20):
- it doesn't freeze the excluded package's own dependencies;
- it doesn't keep a new version of the excluded name out of the graph, if another update requires one.

Both effects show in the diff.

## Investigated groups: categories

Everything G0 can't reach, because the declared range doesn't allow it, is a candidate for an investigated group. Every candidate gets exactly one primary category; it can also carry flags.

| Category | Rule | Default tier |
|---|---|---|
| **Major** | Target major is above the current one | 2 |
| **0.x minor** | Current is `0.y.z` and the target changes `y`. Treat it as breaking, as semver allows for 0.x | 2 |
| **0.0.x patch** | Current is `0.0.z`. Every change is breaking by convention | 2 |
| **Out-of-range patch or minor** | The same major (≥1), but the specifier doesn't allow it: an exact pin, or a `~` range for a minor | 2 |
| **Prerelease** | Target has a prerelease tag. Excluded unless the user asks; reported only | none |

Flags that raise the tier or block the update:

- **Peer incompatibility:** the target's `peerDependencies` don't accept the peer version in an affected consumer's dependency context. Blocked as planned: either the group grows to include the peer, or the update is held back.
  - Evaluate peer compatibility **separately for each affected consumer**, against the peer version that consumer has in the group's base state (after G0 and any earlier group), never against an arbitrary workspace-wide version.
  - If consumers use different peer versions, report the difference per consumer. Then either group the peer change across those consumers, or hold the update back for the consumers where it doesn't fit.
- **New required peer:** the target declares a peer the consumer doesn't have. That means adding a dependency, which is a **Tier 3** decision. Without it, pnpm would install the peer silently (Q17).
- **Peer-range change:** the target's peer ranges differ from the current version's.
- **Deprecated:** `isDeprecated`, a `latestManifest.deprecated` message, or `pnpm view <pkg>@<current> deprecated`. Report it with the message. A replacement package is a Tier 3 decision.
- **Engines:** the target's `engines` (`node`, `vscode`) is narrower than what the project declares or runs on. Changing a project's own `engines` is Tier 3.
- **Known constraint:** a re-verified *verified* entry in [known-constraints.md](known-constraints.md) applies. It holds the update back, or forces a grouping, as the entry says. An *inferred* entry only triggers a check.
- **Toolchain:** an out-of-range update of `typescript`, `vite`, `vitest`, `eslint`, `oxlint` or `@types/node`.

**The `packageManager` pin** is a configuration change, not a dependency update, and it's planned from stage 8. Changing the pin switches which pnpm runs, and the next pnpm command rewrites the lockfile's `packageManagerDependencies` (Q6). The new version's behaviour must then be re-verified before any further step. Edit the field only, never with `pnpm self-update`. Global pnpm is out of scope; report a mismatch between it and the pin.

## Grouping

A group is the smallest set of changes that must land together to leave the workspace consistent. Groups are previewed, approved, validated, applied and rolled back as units, so getting them right matters more than getting them small.

**G0 is always first and on its own.** An investigated group starts from G0's result, so a family member that G0 already moved within range is already at its new version there. If G0 is deferred, the first investigated group starts from the baseline instead. Its preview must then be checked for changes outside the updated packages' dependency closure, because nothing G0 deferred may enter the group unseen.

**Families: move together whenever any member moves.**
- `vitest`, `@vitest/*`
- `oxlint`, `oxlint-tsgolint`, `eslint-plugin-oxlint`, `@oxlint/plugins`
- `eslint` with the eslint plugins and resolvers whose peer range names it
- `react`, `react-dom`, `@types/react`, `@types/react-dom`
- `solid-js`, `@solidjs/web`, `@solidjs/vite-plugin`, `@solidjs/router`. Also check the pnpm-managed skill links ([known-constraints.md](known-constraints.md) KC-005).
- `stylelint`, `stylelint-config-standard`, `stylelint-config-css-modules` (KC-002)
- `@vitejs/devtools`, `@vitejs/devtools-*` (KC-003)
- `typescript`, with `typescript-eslint` where the project lints with it (KC-001)

**Peer coupling.** If the target of A requires a new range of B, A and B are one group. Find this in the metadata, not by guessing from names.

**Cross-project groups.** A package used by several projects is one group listing **every consumer**, by default all of them. Grouping shared packages across their consumers keeps the workspace consistent and avoids versions diverging unintentionally. Aligned manifest versions don't guarantee a single resolution in the lockfile, though. The user may narrow the consumer list. Projects removed from the list aren't touched, and the plan says the versions will then diverge.

**Internal dependents.** If a changed project is consumed through `workspace:*` (`lint` and `dasx` by `web-react` and `depend-frontend`; `cascade` by `web-react` and `cascade-vscode`), its dependents join the group's *validation* set, not its *change* set.

**Migration groups (stage 9).** When an upgrade needs code or configuration changes, those changes are a separate migration group, placed directly after its dependency group:
- It lists every file it will modify, with each file's current hash and proposed content, and shows the full diff for approval.
- It never includes dependency files.
- The two groups form one validation unit, validated together in their combined state. Approval, apply and rollback stay separate per group, with rollback in reverse application order ([helper.md](helper.md#group-states)).

## Chained previews

Each investigated group is previewed on top of the preceding group's approved result, starting from G0's. The groups' previews therefore form a chain in plan order. Peer compatibility, the semantic diff and the validation set are all evaluated against the group's own base state, the state it will actually be applied to.

If an earlier group is re-previewed (for example after an exclusion), or its approval becomes void, every later group needs a new preview, approval and validation (`needs-replan`). Research done for those groups stays valid.

## Research ladder

Stop at the first rung that answers the question, and record which rung answered it in the plan's evidence column.

1. **Registry metadata already fetched:** the outdated JSON and `pnpm view` for exact versions. This answers most patch and minor questions: peers, engines, deprecation.
2. **[known-constraints.md](known-constraints.md),** after running each relevant entry's verification command.
3. **Local package files:** `CHANGELOG.md` or release notes inside the installed package in `node_modules/.pnpm/`. These cover changes up to the *installed* version only.
4. **Release notes from the repository,** read-only: find the repository with `pnpm view <pkg> repository.url`, then read releases with `gh release list`, `gh release view` or `gh api`. Use this for majors, and for any minor whose metadata flags a peer or engines change.
5. **Web search:** only for a major, and only for a specific question rungs 1–4 left open, such as "does X 3.0 drop CommonJS?". Name the question in the plan.

What doesn't need research: G0's unflagged lines. What always needs rung 4 at least: majors, 0.x minors, and toolchain upgrades outside their range.

Durable findings, meaning ones that will matter on the next run too, become *proposed* notebook entries in the report. They're written only with separate approval ([known-constraints.md](known-constraints.md#how-entries-change)).

## Plan template

Present the plan in chat in this shape, and record it with `plan record`: an immutable, numbered snapshot in the run directory, which approvals then name ([helper.md](helper.md#previews-and-approvals)). A plan made without a run (no previews) starts with **PREVIEW: cannot be applied**, has no run ID, and replaces the G0 section with the outdated list.

```markdown
# Dependency update plan: <run-id or PREVIEW>, <date>

Baseline: working tree as of <time>. Pre-existing changes not owned by this run: <list or count + where listed>.
pnpm: running <v>, pin <v>, verified behaviour <v>. Lockfile in sync: <yes/no + cause>.
Peers at baseline: <result>. Builds awaiting approval at baseline: <none/list>.
node_modules leftovers at baseline: <counts>; never cleaned by this run.

## G0: routine refresh (Tier 1, one approval)
Preview: <hash>, based on the baseline. Exclusions: <none / name: reason>.
### Direct changes
| Project | Package | Type | From → to | Specifier | Flags |
### Transitive changes
<count> packages moved, <n> added, <n> removed. Flagged lines individually:
| Package | From → to | Flags | Why it moved |
Validation set: every workspace project. Validation strength: <per project>.

## Tier 2: investigated groups (approve each)
### G<n>: <name>
- Preview: <hash>, based on: <G0 or G<n-1>> preview <hash>
- Packages: <pkg from → to, ...>
- Consumers: <projects>; validation also covers dependents: <projects>
- Why Tier 2: <major / 0.x / out-of-range / peers / toolchain / pin>
- Evidence: <rung + source, e.g. "registry: peer typescript <6.1.0">
- Risks: <specific>
- Validation strength: <per project: strong / partial / build-only / none>
- Rolls back to: checkpoint before G<n>

## Tier 3: decisions (proposed only)
- <new dependency / engines / pnpm-workspace.yaml write / CI / build permission / node_modules clean-up>: <what and why>

## Held back
| Package | Projects | Reason | Lifting condition |

## Findings
- Manifest inventory discrepancies: <...>
- CI drift: <...>
- allowScripts: <...>
```

Order the groups the way they'll be applied:
- G0 first;
- then the investigated groups, from smallest to largest blast radius. A group's blast radius is the number of consumers and dependents it touches, with toolchain packages counted as touching every consumer;
- a migration group directly after its dependency group.
