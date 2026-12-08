# depend-frontend

`depend-frontend` is the web app that `depend config-server` serves: a single-page app built with Solid 2.0 and Vite. It shows the projects under the server's `--root`. It is planned to show their file trees, imports and diagnostics, and to edit their `depend.json`. Its only connection to the backend is the JSON API under `/api`. Today it lists the projects (`src/AllProjects.tsx`) and shows a project's file tree (`src/Project.tsx`), with clients for `GET /api/projects`, `GET /api/analysis` and `GET /api/config`.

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

**Solid 2.0, not Solid 1.x or React.** Read the `solid-2.0` skill before writing a component, and check unfamiliar names against `node_modules/solid-js/CHEATSHEET.md`. Async data is an async `createMemo` under `<Loading>` and `<Errored>`, as `ProjectList` in `src/AllProjects.tsx` does it.

## Critical reminders

None of these is caught by the type check or a test.

1. **The build goes to `../staging/`** (`outDir`, with `emptyOutDir` so stale assets don't accumulate). Debug builds of `config-server` serve it from there, and `just dist` copies it into the distribution. A change to `outDir` or the asset layout needs matching changes in `config_server/resolve_frontend_dir.rs` and `scripts/assemble-dist.sh`. ([why](../docs/architecture.md#build-and-packaging))
2. **Client-side routes have limits.** With `base: './'`, asset URLs break on a deep link. A route's last segment can't contain a dot, and nothing under `/assets` is ever a route. Read them before adding routing. ([why](../docs/config-server-api.md#known-limitations))
3. **The import aliases are defined twice**, in `vite.config.ts` (`resolve.alias`) and in `tsconfig.paths.json`. Change both together, or the type check and the bundle resolve imports differently.
4. **Never hard-code a host or port for the API.** In production the same server serves the page and `/api`. In development `/api` reaches the backend only through Vite's proxy, which `DEPEND_API_PORT` turns on ([`README.md`](README.md)).

## Verifying a change

From `depend-frontend/`:

- `pnpm run type` type-checks.
- `pnpm run oxlint` and `pnpm run eslint` lint. Their configuration comes from the workspace's `lint` package.
- `pnpm run build` type-checks and builds the production bundle into `../staging/`.
- Not usable yet: `pnpm run lint` also runs Stylelint, which fails because no Stylelint configuration exists. `pnpm run test` has no tests to run.

To see a change against the real API, run `just dev-api` and `just dev-frontend` side by side from `depend/`. To check the production bundle, run `just build-frontend`, then `cargo run -- config-server`. The extension ships the frontend it was packaged with, so rebuild it with `just build-vscode` when it should include the change.

There are no exceptions to the workspace guidance here.
