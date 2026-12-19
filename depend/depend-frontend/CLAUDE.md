# depend-frontend

`depend-frontend` is the web app that `depend config-server` serves: a single-page app built with Solid 2.0 and Vite. Its only connection to the backend is the JSON API under `/api`. Today it lists the projects under the server's directory (`src/pages/AllProjects.tsx`) and shows a project's file tree with its imports drawn over it, each marked by its violation status (`src/pages/Project.tsx`, drawn by `src/workspace/`). Folders collapse, and the imports of a collapsed folder are drawn to the folder. It has clients for `GET /api/projects`, `GET /api/analysis` and `GET /api/config`. It is planned to become a workspace for understanding and editing a project's architecture: see [`docs/doc.architecture.md`](docs/doc.architecture.md).

The frontend is part of depend, so depend's [`CLAUDE.md`](../CLAUDE.md) applies here too, in particular *Contracts are explicit* and *Inconsistencies go to the user*. This file adds what is specific to the frontend.

## Documentation

| Document | Owns | Read it |
|---|---|---|
| [`../docs/doc.config-server-api.md`](../docs/doc.config-server-api.md) | The HTTP contract: endpoints, JSON, ids, status codes, how the generated TypeScript types read ([*The generated TypeScript types*](../docs/doc.config-server-api.md#the-generated-typescript-types)) and the routes outside `/api` ([*Routes outside `/api`*](../docs/doc.config-server-api.md#routes-outside-api-serving-the-frontend)). It wins over every other document | Before writing or changing an API client in `src/api/`, or when using a type from `src/types/api/generated/` |
| [`../README.md`](../README.md) | A guide to the API for frontend work: how to call each endpoint, [the two kinds of failure](../README.md#two-kinds-of-failure), [how the analysis lists relate](../README.md#how-the-lists-relate), and what is planned | When starting a feature that uses the API |
| [`README.md`](README.md) | The package scripts | When a script's behaviour matters |
| [`../docs/doc.architecture.md`, *Build and packaging*](../docs/doc.architecture.md#build-and-packaging) | How the build reaches `config-server`, the distribution and the extension | Before changing the build settings in `vite.config.ts` |
| [`../docs/future-ideas.md`](../docs/future-ideas.md) | Ideas nobody has committed to, such as Vite's `base: '/'` | When a task touches one of them |
| [`docs/doc.architecture.md`](docs/doc.architecture.md) | How the frontend is built and why: the concepts the workspace shows and their identities, the composition and its layers, workspace state, how state refers to nodes and imports, collapsing, the visibility switches and pointing at connectors. Agreed but unbuilt design is marked **Planned** | Before designing or changing a feature of the workspace |
| [`docs/architecture-editor-plan.md`](docs/architecture-editor-plan.md) | Working document: the workspace's open design questions and proposals, grouped by the ticket that will decide them | When working on one of those tickets |
| [`docs/roadmap.md`](docs/roadmap.md) | The frontend's roadmap: its planned implementation work, the order, each ticket's status and dependencies. Backend and API work, and the id format the project uses, are in depend's [root roadmap](../docs/roadmap.md). Its feature `dp-ypuyg` holds the open decisions about editing `depend.json` through the API, among them the proposed auth token the frontend will have to send (`dp-ypuyg-b`). What the operations do is specified, as **Planned**, in [`../docs/doc.design.md`, *Editing the configuration*](../docs/doc.design.md#editing-the-configuration) | When choosing what to work on next, or before investigating a ticket. Its statuses don't have their shared meanings: Ready means only ready to investigate and plan ([depend's exceptions](../CLAUDE.md#exceptions-to-the-workspace-guidance)) |
| [`docs/reference/folderStyle.module.css`](docs/reference/folderStyle.module.css) | Reference only, unused on purpose: an earlier design for showing a project as a conventional indented folder tree. Its header says what it expects and what is missing | When designing an alternative tree view |
| [`react-to-solid.md`](react-to-solid.md) | An orientation for people coming from React: Solid's model, React → Solid translations, and state outside components. The cheatsheet wins where they differ | When new to Solid |
| Skills `solid-2.0`, `solid-2.0-cheatsheet`, `reactivity-diagnostics` | The Solid 2.0 API, which differs from Solid 1.x and React | Before writing or reviewing components; when a diagnostic reports a `[CODE]` |

## Working rules

**The backend owns domain meaning; the frontend owns presentation.**

- **Backend:** configuration semantics, glob matching, classification resolution, rule evaluation, analysis results, and interpretation of mutation intent.
- **Frontend:** presentation, navigation, selection, interaction state, layout, and derived display data, such as building the tree from `parentId` or adding up a folder's descendants' problems.

If the UI needs domain information that the API doesn't expose, extend the API ([*Adding an API endpoint*](../docs/doc.architecture.md#adding-an-api-endpoint), with a contract update). Don't reimplement the domain logic in the frontend. For example, a view that wants to know which declaration placed a file in a namespace has to get that from the API, not by matching `depend.json`'s patterns itself.

**API types are generated; never edit them.** The types in `src/types/api/generated/` are generated from the backend's response types by `cargo test` ([the contract's *TypeScript types*](../docs/doc.config-server-api.md#the-generated-typescript-types)). Never edit them by hand: change the Rust type, run `cargo test` from `depend/` to regenerate them, then `pnpm run type` here. Import them from `generated/` directly, as `@generated/<Type>.ts`. The contract still wins on what the fields mean: if a generated type, the contract and the server's behaviour disagree, report it rather than choosing one.

**One client function per endpoint**, in `src/api/<functionName>.ts`, following `getProjects.ts` and `getConfig.ts`. A client:

- fetches an absolute, same-origin path (`/api/…`), with ids passed through `encodeURIComponent`, because ids contain `/`;
- rejects with the server's `{ "error": … }` message on a non-2xx status;
- otherwise resolves with the response, whose `status` is its outcome: `'ok'`, `'partial'` or `'failed'`, as far as the endpoint's type allows. A broken `depend.json`, an unreadable source file or an incomplete discovery is a state to show the user, not a failed request ([the contract's *Outcomes*](../docs/doc.config-server-api.md#outcomes)).

Treat ids as opaque: compare them and pass them back, and show `name` to the user.

**Aliases mark the boundaries between areas.** Each top-level area of `src/` that another area imports has one alias: `@api`, `@generated` (the generated API types), `@stores` and `@workspace`.

- An import into another area uses that area's alias, never a path like `../../types/…`.
- An import within an area stays relative: the same folder, or a folder reaching down into its own subfolders.
- An alias names an area, never a folder inside one. Don't add aliases for individual folders.
- Aliases are defined in two places (see the critical reminder *The import aliases are defined twice*).
- depend analyses only relative imports, so its analysis of this frontend doesn't see aliased ones ([`doc.design.md`, *Analysed Imports*](../docs/doc.design.md#analysed-imports)).

**The project view is a composition over layers.** It lives in `src/workspace/`:

- `FileTree.tsx` is the composition. It derives each layer's data from the analysis and the stores, renders the tree that every layer draws on, and places the layers on it. It is the only module imported from outside `src/workspace/`.
- Each layer has a folder that keeps its derivation, its filter for the visibility switches, its geometry and its rendering together:
  - `filesystem/` holds the collapse model, the tree's wires and what a collapsed folder shows;
  - `imports/` holds the import connectors.

  A new layer, such as membership, gets a folder of its own beside them.
- The shared modules are `dependencyStatus.ts`, the status vocabulary, and `layout/`, the drawing infrastructure (`observeLayout`, `measureBox`).
- **The dependency rule:**
  - The composition may import any layer and the shared modules.
  - A layer imports only its own folder, the shared modules and generated types, never another layer or the composition.
  - The shared modules import no layer and not the composition.
  - When a second layer needs something a layer has, move it into a shared module rather than importing it across.
  - Tests may combine layers to build their inputs.
- Within `src/workspace/`, imports are relative inside a folder and from `FileTree.tsx` down into its layers. A layer reaches the shared modules through `@workspace/…`.

**Solid 2.0, not Solid 1.x or React.** Read the `solid-2.0` skill before writing a component, and check unfamiliar names against `node_modules/solid-js/CHEATSHEET.md`. Async data is an async `createMemo` under `<Loading>` and `<Errored>`, as `ProjectList` in `src/pages/AllProjects.tsx` does it.

**Workspace state lives in `src/stores/`, not in components.** Presentation state the user controls, such as the current page, layer toggles and later the selection and expanded folders, is a module-level store with one module per scope. Components read it and call its write functions; they don't create it.

- **Global:** `pageNavigation.ts`, the current page. Add a separate global store only when there is global state for it to own.
- **Per project:** `projectWorkspace.ts`, keyed by project id. Node ids are relative to their project, so anything keyed by node id belongs here. It holds the import layer's toggle, `showDependencies`, until there is a reason to share it across projects, the collapsed folders' ids, `collapsedFolders`, and the visibility switches `showDisallowed`, `showUnclassified` and `showAllowed`.
- **A record, not a `Map`.** A Solid store tracks each key of a plain object, but holds a `Map` as an opaque value, so changes to its entries never reach the page.
- **Reading never writes.** A read falls back to the defaults (`workspaces[id] ?? DEFAULTS`), because a write inside a memo or JSX throws; the first write creates the project's entry. Each field gets its own write function, not a generic setter.
- **In memory only.** A project's state survives navigating away and back, and is lost on reload. Nothing is persisted.
- **Never backend data.** Stores hold presentation choices and stable identities, never analysis or configuration data. The analysis is refetched per project and stays the source of truth.
- **Stable identities, never edge ids.** State refers to things by the identities the backend's domain defines: a node by its node id, a namespace by its name, a group of imports by its set of source–target node-id pairs. The frontend composes these and invents no identities of its own; the backend issues none. An edge id is valid only within one analysis response: use it only to join data within that response, never in a store, a key or other state that outlives it. The model and its deferred questions are in `doc.architecture.md`, [*How state refers to nodes and imports*](docs/doc.architecture.md#how-state-refers-to-nodes-and-imports).

## Critical reminders

None of these is caught by the type check or a test.

- **The build goes to `../staging/`** (`outDir`, with `emptyOutDir` so stale assets don't accumulate). Debug builds of `config-server` serve it from there, and `just dist` copies it into the distribution. A change to `outDir` or the asset layout needs matching changes in `config_server/resolve_frontend_dir.rs` and `scripts/assemble-dist.sh`. ([why](../docs/doc.architecture.md#build-and-packaging))
- **Client-side routes have limits.** With `base: './'`, asset URLs break on a deep link. A route's last segment can't contain a dot, and nothing under `/assets` is ever a route. Read them before adding routing. ([why](../docs/doc.config-server-api.md#known-limitations))
- **The import aliases are defined twice**, in `vite.config.ts` (`resolve.alias`) and in `tsconfig.paths.json`. Change both together, or the type check and the bundle resolve imports differently.
- **Never hard-code a host or port for the API.** In production the same server serves the page and `/api`. In development `/api` reaches the backend only through Vite's proxy, which `DEPEND_API_PORT` turns on ([why](../docs/doc.architecture.md#build-and-packaging)).

## Verifying a change

From `depend-frontend/`:

- `pnpm run type` type-checks. **Until `dp-yc58u-a`,** it and `pnpm run build` fail: the generated API types follow the outcome contract, which `src/pages/Project.tsx`, `src/workspace/filesystem/collapsedFolderIndicators.ts` and `src/test/analysisFixture.ts` don't use yet. So `just build-frontend`, `just dist` and `just build-vscode` fail too; `just dev-frontend` doesn't type-check, and still runs ([roadmap](docs/roadmap.md#4a-adopt-the-outcome-contract-dp-yc58u-a)).
- `pnpm run oxlint` and `pnpm run eslint` lint. Their configuration comes from the workspace's `lint` package.
- `pnpm exec vitest run` runs the tests once (`pnpm run test` watches). They run in Vitest's Node environment with the Vite configuration, and need no configuration of their own. When you change a behaviour, add or update its test.
  - **Where tests live.** Tests are in `src/test/`, which mirrors `src/`. For example, the test of `src/workspace/imports/dependencyConnectors.ts` is `src/test/workspace/imports/dependencyConnectors.test.ts`.
  - **How they import.** A test imports what it tests through that area's alias (`@workspace/…`), and its fixtures through `@test/…`, so no import depends on how deep the test sits.
  - **Support files** with no counterpart in `src/` sit at the root of `src/test/`: `analysisFixture.ts` builds small analyses, and `shownStatusesFixture.ts` provides switch settings.
  - **Move a test with its subject.** When a module moves or is renamed, move its test the same way. Nothing fails when the two drift apart, because a test finds its subject by import, not by location.
  - **No configuration needed.** `pnpm run type` type-checks the tests, because `tsconfig.app.json` includes all of `src/`. Vitest finds them through its default include. The shared lint configuration already treats `src/test/` as test code.
- `pnpm run build` type-checks and builds the production bundle into `../staging/`.
- Not usable yet: `pnpm run lint` also runs Stylelint, which fails because no Stylelint configuration exists.

To see a change against the real API, run `just dev-api` and `just dev-frontend` side by side from `depend/`. To check the production bundle, run `just build-frontend`, then `cargo run -- config-server`. The extension ships the frontend it was packaged with, so rebuild it with `just build-vscode` when it should include the change.

The frontend has no exceptions to the workspace guidance of its own. Depend's apply here too, above all to the roadmap ([*Exceptions to the workspace guidance*](../CLAUDE.md#exceptions-to-the-workspace-guidance)).
