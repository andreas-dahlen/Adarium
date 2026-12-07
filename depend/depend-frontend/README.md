# depend-frontend

The web frontend of `depend config-server` (Solid, Vite). It talks to the backend only through the JSON API under `/api`, specified in [`../docs/config-server-api.md`](../docs/config-server-api.md).

Use pnpm. From this directory:

| Script | What it does |
|---|---|
| `pnpm run dev` | Vite dev server with HMR. When `DEPEND_API_PORT` is set, it proxies `/api` to `http://127.0.0.1:$DEPEND_API_PORT`; otherwise the API isn't reachable from it. `just dev-frontend` sets it, and `just dev-api` starts the server on that port. |
| `pnpm run build` | Type-checks, then builds into `../staging/`, which debug builds of `depend config-server` serve directly. |
| `pnpm run type` | Type-checks only. |
| `pnpm run test` | Vitest. |
| `pnpm run lint` | oxlint, ESLint and Stylelint. |

The usual entry points are the Justfile recipes (`just dev-frontend`, `just build-frontend`, `just dist`), described with the packaging rules in [`../docs/architecture.md`](../docs/architecture.md#build-and-packaging), *Build and packaging*.
