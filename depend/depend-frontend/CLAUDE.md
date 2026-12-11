# depend-frontend

`depend-frontend` is the web app that `depend config-server` serves: a single-page app built with Solid 2.0 and Vite. Its only connection to the backend is the JSON API under `/api`. Today it lists the projects under the server's `--root` (`src/pages/AllProjects.tsx`) and shows a project's file tree with its imports drawn over it, each marked by its violation status (`src/pages/Project.tsx`). Folders collapse, and the imports of a collapsed folder are drawn to the folder. It has clients for `GET /api/projects`, `GET /api/analysis` and `GET /api/config`. It is planned to become a workspace for understanding and editing a project's architecture: see the [plan](docs/architecture-editor-plan.md).

The frontend is part of depend, so depend's [`CLAUDE.md`](../CLAUDE.md) applies here too, in particular *Contracts are explicit* and *Inconsistencies go to the user*. This file adds what is specific to the frontend.

## Documentation

| Document | Owns | Read it |
|---|---|---|
| [`../docs/config-server-api.md`](../docs/config-server-api.md) | The HTTP contract: endpoints, JSON, ids, status codes, how the generated TypeScript types read (§3) and the routes outside `/api` (§6). It wins over every other document | Before writing or changing an API client in `src/api/`, or when using a type from `src/types/api/generated/` |
| [`../README.md`](../README.md) | A guide to the API for frontend work: how to call each endpoint, [the two kinds of failure](../README.md#two-kinds-of-failure), [how the analysis lists relate](../README.md#how-the-lists-relate), and what is planned | When starting a feature that uses the API |
| [`README.md`](README.md) | The package scripts | When a script's behaviour matters |
| [`../docs/architecture.md`, *Build and packaging*](../docs/architecture.md#build-and-packaging) | How the build reaches `config-server`, the distribution and the extension | Before changing the build settings in `vite.config.ts` |
| [`../docs/config-server-mutation-design.md`](../docs/config-server-mutation-design.md) | The design for editing `depend.json`. A working document under discussion, not approved | When working toward editing |
| [`../docs/future-ideas.md`](../docs/future-ideas.md#2-editing-dependjson-from-the-frontend) | Ideas only: the auth token the frontend will have to send, editing, `base: '/'` | When a task touches one of them |
| [`docs/architecture-editor-plan.md`](docs/architecture-editor-plan.md) | Working document: what the architecture editor should become, its concepts and the design options for each part | Before designing a feature of the workspace |
| [`docs/architecture-editor-roadmap.md`](docs/architecture-editor-roadmap.md) | Working document: the order of work for the plan, what each step depends on, and when each open question is decided | When choosing what to work on next, or before starting a step |
| [`react-to-solid.md`](react-to-solid.md) | An orientation for people coming from React: Solid's model, React → Solid translations, and state outside components. The cheatsheet wins where they differ | When new to Solid |
| Skills `solid-2.0`, `solid-2.0-cheatsheet`, `reactivity-diagnostics` | The Solid 2.0 API, which differs from Solid 1.x and React | Before writing or reviewing components; when a diagnostic reports a `[CODE]` |

## Working rules

**The backend owns domain meaning; the frontend owns presentation.**

- **Backend:** configuration semantics, glob matching, classification resolution, rule evaluation, analysis results, and interpretation of mutation intent.
- **Frontend:** presentation, navigation, selection, interaction state, layout, and derived display data, such as building the tree from `parentId` or adding up a folder's descendants' problems.

If the UI needs domain information that the API doesn't expose, extend the API ([*Adding an API endpoint*](../docs/architecture.md#adding-an-api-endpoint), with a contract update). Don't reimplement the domain logic in the frontend. For example, a view that wants to know which declaration placed a file in a namespace has to get that from the API, not by matching `depend.json`'s patterns itself.

**API types are generated; never edit them.** The types in `src/types/api/generated/` are generated from the backend's response types by `cargo test` ([the contract's *TypeScript types*](../docs/config-server-api.md#3-typescript-types)). Never edit them by hand: change the Rust type, run `cargo test` from `depend/` to regenerate them, then `pnpm run type` here. Import them from `generated/` directly. The contract still wins on what the fields mean: if a generated type, the contract and the server's behaviour disagree, report it rather than choosing one.

**One client function per endpoint**, in `src/api/<functionName>.ts`, following `getProjects.ts` and `getConfig.ts`. A client:

- fetches an absolute, same-origin path (`/api/…`), with ids passed through `encodeURIComponent`, because ids contain `/`;
- rejects with the server's `{ "error": … }` message on a non-2xx status;
- for a per-project endpoint, resolves with `status: 'ok' | 'failed'`. A broken `depend.json` is a state of the project to show the user, not a failed request.

Treat ids as opaque: compare them and pass them back, and show `name` to the user.

**Solid 2.0, not Solid 1.x or React.** Read the `solid-2.0` skill before writing a component, and check unfamiliar names against `node_modules/solid-js/CHEATSHEET.md`. Async data is an async `createMemo` under `<Loading>` and `<Errored>`, as `ProjectList` in `src/pages/AllProjects.tsx` does it.

**Workspace state lives in `src/stores/`, not in components.** Presentation state the user controls, such as the current page, layer toggles and later the selection and expanded folders, is a module-level store with one module per scope. Components read it and call its write functions; they don't create it.

- **Global:** `pageNavigation.ts`, the current page. Add a separate global store only when there is global state for it to own.
- **Per project:** `projectWorkspace.ts`, keyed by project id. Node ids are relative to their project, so anything keyed by node id belongs here. It holds the import layer's toggle, `showDependencies`, until there is a reason to share it across projects, the collapsed folders' ids, `collapsedFolders`, and the visibility switches `showDisallowed`, `showUnclassified` and `showAllowed`.
- **A record, not a `Map`.** A Solid store tracks each key of a plain object, but holds a `Map` as an opaque value, so changes to its entries never reach the page.
- **Reading never writes.** A read falls back to the defaults (`workspaces[id] ?? DEFAULTS`), because a write inside a memo or JSX throws; the first write creates the project's entry. Each field gets its own write function, not a generic setter.
- **In memory only.** A project's state survives navigating away and back, and is lost on reload. Nothing is persisted.
- **Never backend data.** Stores hold presentation choices and stable identities, never analysis or configuration data. The analysis is refetched per project and stays the source of truth.
- **Stable identities, never edge ids.** State refers to things by the identities the backend's domain defines: a node by its node id, a namespace by its name, a group of imports by its set of source–target node-id pairs. The frontend composes these and invents no identities of its own; the backend issues none. An edge id is valid only within one analysis response: use it only to join data within that response, never in a store, a key or other state that outlives it. The model and its deferred questions are in the plan's [*How a selection refers to nodes and imports*](docs/architecture-editor-plan.md#how-a-selection-refers-to-nodes-and-imports).

## Critical reminders

None of these is caught by the type check or a test.

1. **The build goes to `../staging/`** (`outDir`, with `emptyOutDir` so stale assets don't accumulate). Debug builds of `config-server` serve it from there, and `just dist` copies it into the distribution. A change to `outDir` or the asset layout needs matching changes in `config_server/resolve_frontend_dir.rs` and `scripts/assemble-dist.sh`. ([why](../docs/architecture.md#build-and-packaging))
2. **Client-side routes have limits.** With `base: './'`, asset URLs break on a deep link. A route's last segment can't contain a dot, and nothing under `/assets` is ever a route. Read them before adding routing. ([why](../docs/config-server-api.md#known-limitations))
3. **The import aliases are defined twice**, in `vite.config.ts` (`resolve.alias`) and in `tsconfig.paths.json`. Change both together, or the type check and the bundle resolve imports differently.
4. **Never hard-code a host or port for the API.** In production the same server serves the page and `/api`. In development `/api` reaches the backend only through Vite's proxy, which `DEPEND_API_PORT` turns on ([why](../docs/architecture.md#build-and-packaging)).

## Verifying a change

From `depend-frontend/`:

- `pnpm run type` type-checks.
- `pnpm run oxlint` and `pnpm run eslint` lint. Their configuration comes from the workspace's `lint` package.
- `pnpm exec vitest run` runs the tests once (`pnpm run test` watches). They run in Vitest's Node environment with the Vite configuration, and need no configuration of their own. Pure derivations, such as those in `src/nodeDisplay/`, have a colocated `*.test.ts`; add or update one next to the behaviour you change. `src/nodeDisplay/analysisFixture.ts` builds small analyses for them.
- `pnpm run build` type-checks and builds the production bundle into `../staging/`.
- Not usable yet: `pnpm run lint` also runs Stylelint, which fails because no Stylelint configuration exists.

To see a change against the real API, run `just dev-api` and `just dev-frontend` side by side from `depend/`. To check the production bundle, run `just build-frontend`, then `cargo run -- config-server`. The extension ships the frontend it was packaged with, so rebuild it with `just build-vscode` when it should include the change.

There are no exceptions to the workspace guidance here.
