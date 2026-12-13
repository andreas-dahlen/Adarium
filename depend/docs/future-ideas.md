# Future ideas

**Status: exploratory.** Nothing in this document is approved, specified or implemented. Ideas here may or may not happen. Current behaviour is defined by `docs/design.md`, the API contract (`docs/config-server-api.md`) and the code. An idea becomes planned work only when the project commits to it: it becomes a ticket in the [root roadmap](roadmap.md) or the [frontend roadmap](../depend-frontend/docs/roadmap.md), and its entry here is removed. An idea nobody wants any more is simply removed; when the reasoning against it is worth keeping, it goes to the document the idea concerns. Ideas have no ids unless something elsewhere needs to refer to one.

Where an idea builds on something already decided, it links to the decision instead of restating it, and labels it as decided.

## Intuitive directory patterns

### The concern

A user who writes `src` reasonably expects it to classify the `src` directory and its contents. Matching only the directory node isn't useful, because namespaces exist mainly to classify files.

Today's globs don't work that way, and the folder namespaces shown on `/api/analysis` folder nodes make the gap visible. With `branch/newBranch/**`, every folder below `branch/newBranch` is labelled, but `branch/newBranch` itself isn't.

### Current behaviour

Specified in `docs/design.md`, *Glob Syntax* (verified against `globset` 0.4.21): `*` crosses `/`, `X/**` never matches `X`, a trailing `/` is a literal character, and labelling a directory and everything under it takes `["X", "X/**"]`.

### Direction to investigate

These are intended behaviours to investigate, **not** a contract:

| Pattern | Intended behaviour to investigate |
|---|---|
| `src` | Match `src` and its direct children |
| `src/` | Match `src` and its direct children |
| `src/*` | Match `src` and its direct children |
| `src/**` | Match `src` and all descendants |

Compared with today, this implies:

- `*` stops crossing `/`, i.e. `literal_separator`-like behaviour.
- A pattern's anchor directory is matched as well as its contents.
- A bare name like `src` gains a directory meaning. That needs a way to tell a directory pattern from a literal file pattern such as `src/main.ts`.
- The table makes `src`, `src/` and `src/*` equivalent. Decide whether that is wanted, or whether the forms should stay distinguishable.

Prior art uses different conventions. In gitignore, `src` matches at any depth, `src/` matches directories only, and `src/**` matches what is inside `src` but not `src` itself. Choosing a convention is part of the decision.

### Consumers to assess

A change to glob semantics affects every glob consumer, not only folder memberships:

- **`files` declarations.** Most file patterns are literal paths or extension patterns. Would `src/main.ts` change meaning? Would `src/*` stop matching deeper files, and so stop classifying them for rule evaluation?
- **`folders` declarations, for files.** These decide the folder part of a file's membership, which takes part in rule evaluation. Any change here changes violations.
- **`folders` declarations, for folder nodes.** These are the presentation-only memberships on `/api/analysis`.
- **`depend init` output.** It writes each file's path as a literal pattern, escaped with `globset::escape` (character classes, e.g. `[[]`). The new semantics must keep these matching exactly one file.
- **LSP single-document analysis.** It uses the same matcher, so CLI and LSP must change together.
- **`GET /api/config` and future config mutations.** They show and edit patterns verbatim, so the frontend would need to explain whichever semantics apply.
- **Exclusions.** `--exclude` names are **not** globs today: they are compared for equality with each path component (`has_excluded_component`). Decide explicitly whether this idea extends to them, and leave them alone if not.

### Compatibility and platform questions

- **Existing configurations.** Configs written for today's semantics would change meaning silently: `src/*` would stop matching deep files, and `X/**` would start matching `X`. Options include:
  - an opt-in setting or versioned pattern syntax in `depend.json`;
  - a migration that rewrites patterns;
  - new syntax that leaves existing patterns alone.
- **Directory intent.** Can it be inferred reliably? Options are a trailing `/`, the collection (`folders` vs `files`), or the filesystem (whether the path is a directory). The filesystem changes over time and differs between the whole-project and single-document paths.
- **Nested paths and the root.** How do anchored, unanchored (`**/ui`) and multi-level patterns behave? The root, which is never matched today, needs its own rule.
- **Platforms.** Separators, backslash escaping and case sensitivity differ. A new layer on top of globset must not make them worse. Only `linux-x64` is supported today, so Windows behaviour can't be tested.

### What an investigation must produce before any change

- A consumer-by-consumer impact table, including the effect on rule evaluation and violations.
- A compatibility strategy for existing `depend.json` files and `init` output.
- A test matrix covering anchors, `*` vs `**`, trailing separators, literal file patterns, overlapping declarations with last-match-wins, the root, and platform path forms.
- The `docs/design.md` and API contract changes it would need.

### Not part of current work

Folder memberships on `/api/analysis` use today's semantics (`docs/design.md`, *Directory Memberships*). Nothing in this idea is a requirement for them.

---

## Smaller ideas

| Idea | Context |
|---|---|
| SVG export of the dependency graph from the frontend | Replaces the removed `build-graphviz` command. The frontend would render the graph from `GET /api/analysis`, so the CLI no longer needs Graphviz's `dot`. |
| Vite `base: '/'` | It would fix deep-link asset URLs, a known limitation of the frontend routes ([`config-server-api.md`, *Known limitations*](config-server-api.md#known-limitations)). Harmless while the frontend has no client-side routes. |
| Retiring or internalising `config-server` | Once the `depend config` workflow is complete, `config-server` might become an internal entry point, or give way to a mode of `config` that doesn't open a browser. Its callers today are `just dev-api` and the integration tests (`tests/config_server.rs`), and an extension that starts the server (next row) would be another. Its readiness line is a contract (`docs/design.md`, *Commands › config-server*). |
| The VS Code extension starting `config-server` | The extension ships the frontend but doesn't start the server. It would spawn `config-server` (never `config`), read the readiness line, open or embed the URL, and stop the process with SIGTERM. |
| Resolving TypeScript path aliases and bundler aliases | Today an aliased specifier such as `@workspace/FileTree.tsx` is treated as a bare specifier and left out of the graph: a known limitation (`docs/design.md`, *Analysed Imports*). The skip happens in `resolve_dependencies_for_file` (`src/dependencies/resolve_dependencies.rs`), which passes on only specifiers that start with `.`. Support would resolve aliased specifiers to project files the way the project's own tooling does, for example from `compilerOptions.paths`. Aliased imports would then become edges, classified, checked and reported like relative ones. Open questions include which configuration to read (several `tsconfig` files, `extends`, project references), what to do with aliases defined only in JavaScript configuration such as `vite.config.ts`, and how aliased imports fit the specifier policy and scope warnings. `depend-frontend` uses aliases, so its own analysis would be a first consumer. |
| Keeping the old output until the new one is in place (packaging scripts) | `assemble-dist.sh` and `package-vscode.sh` end with `rm -rf "$DEST"`, then `mv "$STAGE" "$DEST"` (`docs/architecture.md`, *Build and packaging › The scripts*). An interrupt between the two leaves no output, and an interrupted `rm` leaves a partial one, such as `depend` without `frontend/`. Rerunning the recipe fixes either, so this was dropped from the roadmap as not worth its complexity (investigated 2026-12-12). The simplest portable improvement would replace that ending in both scripts with: move `DEST` aside (`mv -T`), move `STAGE` into place (`mv -T`), then delete the old copy, with the exit trap moving the old copy back if `DEST` is missing. That is two renames, so it isn't atomic, and SIGKILL between them still leaves the output missing. `mv --exchange` would be truly atomic but needs GNU coreutils 9.5 or later and filesystem support, so it wasn't chosen. Two smaller points came up. Today's `mv` without `-T` moves `STAGE` *inside* a `DEST` that a concurrent run has just recreated. And `vsce` packages dot-directories, so a leftover `bin/.<platform>.XXXXXX/` would end up in the `.vsix`. |
| The LSP reloading `depend.json` | Today a configuration change takes effect only after the language server restarts (`docs/design.md`, *Commands › lsp*). Watching `depend.json` would fix that. The fix belongs in the LSP, not the API. |
| File-level linting (`depend lint <file>`) | `lint` would accept a file as well as a directory: find the `depend.json` of the project that owns the file, analyse the project with that configuration, and report only that file's findings. Today a file given to `lint` is an argument error (`not a directory`), deliberately recorded as current behaviour only (`docs/design.md`, *Commands*), so this stays open. `lint` on a directory inside a project ([`design.md`, *Project Boundaries*](design.md#project-boundaries)) already analyses the owning project and keeps only the findings under a path (`ProjectAnalysis::retain_within`), which works for a file's path as well. Only `lint` is open: the other commands keep requiring a directory. |
| Version management across the CLI, the extension and the frontend | An investigation only: no versioning policy has been set. Today `Cargo.toml` says `0.1.0`, the extension `0.0.1` and the frontend `0.0.0`, and `depend --version` prints the crate's version (`docs/design.md`, *Commands*). Open: how the three should relate, for example whether the extension's version follows the binary it bundles, and how installation and distribution (roadmap feature `dp-2u5n7`, [*Global installation and distribution*](roadmap.md#3-global-installation-and-distribution-dp-2u5n7)) affect that. |
| The extension's `pnpm run type` passing again | In `depend-vscode/`, `pnpm run type` (`tsc --noEmit`) fails with TS6059: `vitest.config.ts` is not under `rootDir` (`src/`), because `tsconfig.json` includes it. The failure predates the command-line rework: the code committed before it fails the same way. The task is to investigate how `tsconfig.json` and `tsconfig.src.json` divide the work, and fix `pnpm run type` without weakening the type check of the sources, keeping `pnpm run build` (which checks the sources through `tsconfig.src.json`) passing. Nothing else depends on it. |
| A Justfile recipe that runs the dev build from the current directory | `just run <args>` would run depend's dev build in the directory `just` was invoked from, not in `depend/`, so the default directory and a relative one mean what they will mean for an installed `depend`. It would also make the subdirectory behaviour of `lint` and `config` easy to try (`docs/design.md`, *Project Boundaries*). To investigate: Just's `[no-cd]` attribute together with `cargo run --manifest-path`; that Cargo doesn't load `depend/.cargo/config.toml` when run from another directory, which matters only for `cargo test`; how to reach the recipe from outside `depend/`. The recipes and their rules are in `docs/architecture.md`, *Build and packaging*. |
| A Justfile recipe that runs the Rust checks | `just check` would run `cargo fmt --check`, `cargo clippy` and `cargo test`, and `CLAUDE.md`'s *Verifying a change*, which notes today that no such recipe exists, would name it. The Justfile only orchestrates (`docs/architecture.md`, *Build and packaging*). Open: whether the frontend's and the extension's checks belong in it, or stay with their own packages. |
| Rechecking the API guide against the code, and what the contract should promise | `README.md` is a guide to the API that summarises the contract. It was last checked against the code on 2026-12-06, before later changes such as `allowedPairs` in `GET /api/analysis`: the three endpoints were run against a copy of the contract's example project and against broken configurations, and the responses matched the contract. That check found behaviour that is true of the code but not in the contract: `violations` and `specifierWarnings` are in the order of the edges they point at, and `scopeWarnings` are ordered like edges, by source node, then position; sorting by name compares names byte by byte, so it is case-sensitive (`Zebra.ts` sorts before `apple.ts`); and a repeated `project` parameter (`?project=a&project=b`) is a `400`, but its message says the parameter is "missing or empty". The idea: recheck the guide against the code, then decide point by point whether the contract should promise each of these, since anything the contract adopts becomes a guarantee. |
| Suggestions for configuration changes | The backend or the frontend proposes changes, such as "allow `ui` → `db`" for a `disallowed-import` violation. A suggestion would never be a resource, and the server would never apply one on its own: it is a proposed operation, shown to the user, and applying it sends the same request any form would ([`design.md`, *Editing the configuration*](design.md#editing-the-configuration)). A suggestion computed from data the frontend already has, such as the namespaces of a violation's two files, could be built in the frontend. One that depends on depend's semantics, such as which declarations a path matches or what a change does to violations, would come from the backend as a read-only response. |
| Merging namespaces | The namespace operations deliberately have no Merge, and a Rename into a used name is refused ([`design.md`, *Namespace operations*](design.md#namespace-operations-dp-dk9hd)). If a Merge were ever added, its meaning would be: substitute the name, keep the order of levels, and merge only levels that become adjacent and share a namespace. |
| Which relationships permit an import (`permittedBy`), and the consequences of a change | The backend would report, for each permitted import, which allowed pairs permit it and through which slot on each side, and what would become a violation if a pair were removed. Today `find_violations` stops at the first permitting pair and records only failures ([`architecture.md`, *Rules and violations*](architecture.md#rules-and-violations)), so this needs a full enumeration. Changing what `violations/` outputs needs the justification that `CLAUDE.md`'s critical reminders *Stages talk only through their output structs* and *One analysis path for the CLI and the LSP* ask for, and consequences would be computed in the backend, by enumeration or by re-evaluation. Any answer names pairs and slots, never rules ([`design.md`, *Rule Evaluation*](design.md#rule-evaluation)). Possible consumers, none of them committed: an inspector listing the imports a relationship permits; showing a Disallow's effect before it is applied; arrows coloured by the pair that permits them; and showing unused or redundant relationships (*Insights*, below). |
| Insights: unused and redundant relationships | The workspace would show allowed pairs that no import uses, and possibly redundant or overly broad ones, so that a configuration can be tightened over time rather than only checked. Unused pairs are already visible from the analysis (`allowedPairs` against the imports' memberships), but every finer category needs to know, for each allowed import, which pairs permit it and through which slot: the `permittedBy` idea above. With the pairs `ui → domain`, `forms → domain` and `ui → shared`, and `Form.tsx` (file slot `ui`, folder slot `forms`) importing `User.ts` (folder slot `domain`), the import is permitted by both `ui → domain` and `forms → domain`. The categories would be: **unused** (no import is permitted by it: `ui → shared`); **redundant** (used, but everything it permits is also permitted by another pair: `ui → domain` and `forms → domain`, each relative to the other); **sole support** (some import is permitted by it alone, so removing it creates violations); and **empty** (one side has no member files, which is typical after grouping `init`'s per-file namespaces). Open: whether the backend returns per-import `permittedBy` and the frontend only counts, or the backend also returns a summary per pair, which would keep conclusions such as "removing it creates violations" with the semantics; and how suggestions for narrower rules would be formed (see *Suggestions for configuration changes*). |
| Virtualising the file tree | Rendering only the visible part of a very large tree. It would mean replacing the CSS layout with computed positions, which is a large change. Collapsing folders is expected to carry the tree a long way, and the drawing code already works from a map of measured boxes, which keeps the option open ([`depend-frontend/docs/architecture.md`, *Collapsing folders*](../depend-frontend/docs/architecture.md#collapsing-folders)). Reconsider it only if a real project shows the need. |
| A namespace lane in the workspace | A lane of namespace chips beside the file tree, with allowed pairs drawn as arcs between them and a namespace's pair with itself as a loop. Every namespace would have a place, even one without files, and the chips could double as a legend and as drop targets for editing. It is one of the relationship layer's candidate anchors (the editor plan's [*Allowed relationships*](../depend-frontend/docs/architecture-editor-plan.md#allowed-relationships)), and would be considered after experience with its selection-only first form. To investigate: the coordinate frame; a router for arcs, including a namespace's pair with itself; scaling to many namespaces, as after `depend init`; and readability across the tree. Test it against a freshly initialised project and a grouped one. |
| Further views of a project's architecture | A namespace map or a relationship matrix beside the workspace. There is no work until a need is found. An SVG export is a separate idea above. |
