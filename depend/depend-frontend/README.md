# depend-frontend

The web frontend of `depend config-server` (Solid, Vite). It talks to the backend only through the JSON API under `/api`, specified in [`../docs/doc.config-server-api.md`](../docs/doc.config-server-api.md).

Use pnpm. From this directory:

| Script | What it does |
|---|---|
| `pnpm run dev` | Vite dev server with HMR. To reach the API, start it through `just dev-frontend`, alongside `just dev-api` ([how](../docs/doc.architecture.md#build-and-packaging)). |
| `pnpm run build` | Type-checks, then builds into `../staging/`, which debug builds of `depend config-server` serve directly. |
| `pnpm run type` | Type-checks only. |
| `pnpm run test` | Vitest in watch mode. `pnpm exec vitest run` runs the tests once. The tests are `*.test.ts` files in `src/test/`, which mirrors `src/`. |
| `pnpm run lint` | oxlint, ESLint and Stylelint. It fails today, because no Stylelint configuration exists; `pnpm run oxlint` and `pnpm run eslint` work on their own. |

The usual entry points are the Justfile recipes (`just dev-frontend`, `just build-frontend`, `just dist`), described with the packaging rules in [`../docs/doc.architecture.md`](../docs/doc.architecture.md#build-and-packaging), *Build and packaging*.
