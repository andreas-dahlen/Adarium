# Classifying, grouping and planning updates

This reference turns the raw outdated list into a plan the user can approve: what each update is, which updates must move together, how much evidence each needs, and how to present it. It covers phases 2–5 of [SKILL.md](../SKILL.md). Validation is in [validation.md](validation.md), and rollback in [rollback.md](rollback.md).

## Inputs

1. **`pnpm outdated -r --long --json`** (available). One entry per package *name*, with `current`, `wanted`, `latest`, `isDeprecated`, `dependencyType`, `dependentPackages` (name and location of each consuming project), and `latestManifest` (`version`, `deprecated`, `homepage`).
   - Because entries are keyed by name, a single `current` may hide projects that sit on different versions or ranges. Until [pnpm-behaviour.md](pnpm-behaviour.md) Q10 settles this, read each consuming manifest for the exact specifier and dependency type.
2. **The manifests themselves:** the specifier (`^`, `~`, exact, `workspace:`, `file:`), dependency type, `peerDependencies`, `engines`.
3. **Registry metadata for the target version:** `pnpm view <pkg>@<target> peerDependencies engines deprecated --json` (available).
4. **[known-constraints.md](known-constraints.md),** re-verified before use.

Never touch `workspace:`, `file:`, `link:`, git or tag specifiers. Report them, but they aren't registry updates. For example, `rust-wasm` in `rust-wasm-js/frontend` is `file:../rust/pkg`.

### Target version

- **Routine in-range updates** target `wanted`: the newest version the current specifier already allows.
- **Out-of-range upgrades** (majors, 0.x breaking updates, and anything else the current specifier doesn't allow) may target `latest`. They do so only with the classification, research and approval their tier requires.
- **Never pick the newest version silently.** The plan states the proposed target version for every package, and that exact version is what gets approved and applied.

## Categories

Every candidate gets exactly one primary category. It can also carry flags.

| Category | Rule | Default tier |
|---|---|---|
| **Patch/minor** | Target is in the same major, and the major is ≥1 | 1 |
| **Major** | Target major is above the current one | 2 |
| **0.x minor** | Current is `0.y.z` and the target changes `y`. Treat it as breaking, as semver allows for 0.x | 2 |
| **0.0.x patch** | Current is `0.0.z`. Every change is breaking by convention | 2 |
| **Prerelease** | Target has a prerelease tag. Excluded unless the user asks; reported only | none |

Flags that raise the tier or block the update:

- **Peer incompatibility:** the target's `peerDependencies` don't accept the peer version in an affected consumer's dependency context. Blocked as planned: either the group grows to include the peer, or the update is held back.
  - Evaluate peer compatibility **separately for each affected consumer**, against the peer version that consumer actually uses, never against an arbitrary workspace-wide version.
  - If consumers use different peer versions, report the difference per consumer. Then either group the peer change across those consumers, or hold the update back for the consumers where it doesn't fit.
- **New required peer:** the target declares a peer the consumer doesn't have. That means adding a dependency, which is a **Tier 3** decision.
- **Peer-range change:** the target's peer ranges differ from the current version's. At least Tier 2, even for a minor.
- **Deprecated:** `isDeprecated`, a `latestManifest.deprecated` message, or `pnpm view <pkg>@<current> deprecated`. Report it with the message. A replacement package is a Tier 3 decision.
- **Engines:** the target's `engines` (`node`, `vscode`) is narrower than what the project declares or runs on. Changing a project's own `engines` is Tier 3.
- **Known constraint:** a re-verified *verified* entry in [known-constraints.md](known-constraints.md) applies. It holds the update back, or forces a grouping, as the entry says. An *inferred* entry only triggers a check.
- **Toolchain:** `typescript`, `vite`, `vitest`, `eslint`, `oxlint`, `@types/node`, and the root `packageManager` pin. Always at least Tier 2: their effects reach every consumer.

The `packageManager` pin is a configuration change, not a dependency update. If the user wants it moved, it's its own Tier 2 group: edit the field only, never `pnpm self-update`, and do only what [pnpm-behaviour.md](pnpm-behaviour.md) Q6 shows is needed for the lockfile's `packageManagerDependencies` **[stage 2]**. Global pnpm is out of scope; report a mismatch between it and the pin.

## Grouping

A group is the smallest set of changes that must land together to leave the workspace consistent. Groups are approved, applied, validated and rolled back as units, so getting them right matters more than getting them small.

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

**Cross-project groups.** A package used by several projects is one group listing **every consumer**, by default all of them. Grouping shared packages across their consumers by default keeps the workspace consistent and avoids versions diverging unintentionally. Aligned manifest versions don't guarantee a single resolution in the lockfile, though. The user may narrow the consumer list. Projects removed from the list aren't touched, and the plan says the versions will then diverge.

**Internal dependents.** If a changed project is consumed through `workspace:*` (`lint` and `dasx` by `web-react` and `depend-frontend`; `cascade` by `web-react` and `cascade-vscode`), its dependents join the group's *validation* set, not its *change* set.

## Research ladder

Stop at the first rung that answers the question, and record which rung answered it in the plan's evidence column.

1. **Registry metadata already fetched:** outdated JSON and `pnpm view`. This answers most patch and minor questions: peers, engines, deprecation.
2. **[known-constraints.md](known-constraints.md),** after running each relevant entry's verification command.
3. **Local package files:** `CHANGELOG.md` or release notes inside the installed package in `node_modules/.pnpm/`. This covers changes up to the *installed* version only.
4. **Release notes from the repository,** read-only: find the repository with `pnpm view <pkg> repository.url`, then read releases with `gh release list` / `gh release view` / `gh api`. Use this for majors and for any minor whose metadata flags a peer or engines change.
5. **Web search:** only for a major, and only for a specific question rungs 1–4 left open, such as "does X 3.0 drop CommonJS?". Name the question in the plan.

Things that don't need research: in-range patch and minor updates with no flags. Things that always need rung 4 at least: majors, 0.x minors, and toolchain upgrades.

Durable findings, meaning ones that will matter on the next run too, become *proposed* notebook entries in the report. They're written only with separate approval ([known-constraints.md](known-constraints.md#how-entries-change)).

## Plan template

Present the plan in chat in this shape. From stage 3 it's also saved as `plan.md` in the run directory. A preview plan before stage 2 starts with **PREVIEW: cannot be applied** and has no run ID.

```markdown
# Dependency update plan: <run-id or PREVIEW>, <date>

Baseline: working tree as of <time>. Pre-existing changes not owned by this run: <list or count + where listed>.
pnpm: running <v>, pin <v>, verified behaviour <v>. Lockfile in sync: <yes/no/[stage 2]>.
Peers at baseline: <result>. Builds awaiting approval at baseline: <none/list>.

## Tier 1: routine (one approval)
| Group | Packages (from → to) | Consumers | Evidence | Validation set |

## Tier 2: upgrades (approve each)
### G<n>: <name>
- Packages: <pkg from → to, ...>
- Consumers: <projects>; validation also covers dependents: <projects>
- Why Tier 2: <major / 0.x / peers / toolchain / pin>
- Evidence: <rung + source, e.g. "registry: peer typescript <6.1.0">
- Risks: <specific>
- Validation strength: <per project: strong / partial / build-only / none>
- Rolls back to: checkpoint before G<n>

## Tier 3: decisions (proposed only)
- <new dependency / engines / CI / build permission>: <what and why>

## Held back
| Package | Projects | Reason | Lifting condition |

## Findings
- Manifest inventory discrepancies: <...>
- CI drift: <...>
- allowScripts: <...>
- Generated outputs that will be restored after validation: <list>
```

Order the groups the way they'll be applied: the pin first (if approved), then Tier 1, then Tier 2 from smallest to largest blast radius. A group's blast radius is the number of consumers and dependents it touches, with toolchain packages counted as touching every consumer.
