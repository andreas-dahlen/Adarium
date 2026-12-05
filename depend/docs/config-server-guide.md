# The config server: a guide

This guide covers what lives in `src/config_server/` (the server host) and `src/api/` (the `/api` endpoints it serves), how the pieces fit together, why each one exists, and how to add an API endpoint.

The contract details (exit codes, the stdout line, routing rules) are in `CLAUDE.md` under *`depend config-server`*. The original step-by-step plan and its history are in `docs/implementation/config-server.md`. This guide doesn't replace either one. It's the map you read first.

---

## 1. What it is, in one paragraph

`depend config-server` (and its twin, `depend config`) starts a small local web server on `127.0.0.1`. It does two jobs:

1. It serves the **built frontend** (`depend-frontend`, a Vite app) as static files.
2. It reserves **`/api/...`** for JSON endpoints that the frontend will call to talk to the Rust backend.

There are two endpoints so far, `GET /api/projects` and `GET /api/analysis`. Every other `/api` request gets a JSON 404. Section 5 shows how to add more, using `GET /api/projects` as the worked example.

`config` is the same server, but it also opens your browser. `config-server` never does, which is why background callers such as the VS Code extension must use it.

---

## 2. The files at a glance

```text
src/config_server/           the host: process, sockets, frontend
├── config_server.rs         facade: declares the modules, exports serve_config_server
├── serve_config_server.rs   lifecycle: start → announce → serve → shut down
├── resolve_frontend_dir.rs  where is the built frontend? (decided once, at startup)
├── create_router.rs         glues the API and the frontend together
├── frontend_routes.rs       static files + "is this a client-side route?" logic
└── launch_browser.rs        `depend config` only: runs xdg-open

src/api/                     the /api endpoints: adapters over project/ and config/
├── api.rs                   facade: exports api_router, api_not_found, ApiState
├── api_router.rs            the /api router and ApiState  ← routes are registered here
├── api_error.rs             ApiError ({"error": …}) and the ApiFailure response alias
├── project_id.rs            path ↔ id helpers shared by every handler
├── get_projects.rs          GET /api/projects             ← one file per handler
└── get_analysis/            GET /api/analysis (a folder: the handler has helpers)
    ├── get_analysis.rs      response types, handler, tests
    ├── build_tree.rs        the `nodes` tree
    └── link_to_edges.rs     the `edges`, and linking diagnostics to them

src/test_http.rs             test-only: a tiny raw HTTP client for router tests (used by both)
```

| File | What it does | Why it's a separate file |
|---|---|---|
| `config_server.rs` | The facade. It declares every submodule privately and re-exports only `serve_config_server`. | This is the project-wide module convention (no `mod.rs`). `main.rs` can only see `serve_config_server`. |
| `serve_config_server.rs` | Finds the frontend, binds the port, registers signal handlers, prints the readiness line, optionally opens the browser, then serves until SIGINT/SIGTERM. | It's the only file that deals with the *process*: sockets, stdout and signals. Routing knows nothing about any of that. |
| `resolve_frontend_dir.rs` | Builds a list of candidate directories and picks the first one that contains `index.html`. | Building the list and choosing from it are split, so tests can use temp dirs instead of the real executable's location. |
| `create_router.rs` | `frontend_routes(...)` + `.nest("/api", api_router(state))` + an explicit `/api/` route. | It owns the boundary between API and frontend, and lets tests check the full routing table without starting a real server process. |
| `api/api.rs` | The facade of the API: declares its files and re-exports what `config_server` needs (`api_router`, `api_not_found`, `ApiState`). | The API is its own top-level component, a sibling of `cli/` and `lsp/`: all three are adapters over `project/`. The host only mounts it. |
| `api/api_router.rs` | The `/api` router (the route list), the shared `ApiState` (`--root`, `--exclude`) and the JSON 404 fallback. | Routes, shared state and (later) auth live here, so adding them never touches the frontend or lifecycle code. |
| `api/api_error.rs` | `ApiError`, the `{"error": "..."}` body, and `ApiFailure`, the `(StatusCode, Json<ApiError>)` every handler returns on error. | One error shape for every endpoint. |
| `api/get_projects.rs` | `GET /api/projects`: discovers the projects under `--root` and returns their ids, names and parent ids. | The first endpoint, and the template for new ones. |
| `api/get_analysis/` | `GET /api/analysis`: one project's tree, edges and diagnostics. The tree and the edge linking are in their own files next to the handler. | The largest handler; splitting its helpers keeps the handler file about the request and the response. |
| `frontend_routes.rs` | Serves files with tower-http's `ServeDir`. Missing paths go to `spa_fallback`, which returns `index.html` for client routes and a bare 404 for missing assets. Without a frontend, everything gets 503. | The fiddly path-classification logic (percent-decoding, `..`, `/assets`, file extensions) is pure and heavily unit-tested here. |
| `launch_browser.rs` | Spawns `xdg-open <url>` with no stdin/stdout/stderr, in its own process group, without awaiting it. | Browser failures must never affect the server or pollute stdout. Keeping it isolated makes that easy to guarantee. |
| `test_http.rs` (in `src/`) | `request(router, method, path)` starts the router on a random port, sends one raw HTTP/1.1 request, parses the reply and stops the server. | It avoids adding `tower` as a direct dependency just for tests. Compiled only under `cfg(test)`. |

---

## 3. How a run flows

```text
main.rs
  "config-server" → serve_config_server(port, open_browser = false, root, exclusions)
  "config"        → serve_config_server(port, open_browser = true,  root, exclusions)
        │
        ▼
serve_config_server.rs
  1. frontend_dir_candidates() + find_frontend_dir()     (resolve_frontend_dir.rs)
       → Some(dir): log info │ None: log warning, keep going (API-only mode)
  2. TcpListener::bind(127.0.0.1:port)                   → error = exit 2
  3. listen_for_shutdown()        registers SIGINT/SIGTERM NOW, synchronously
  4. print + flush "depend config-server listening on http://127.0.0.1:<port>"
  5. if open_browser: launch_browser(url)                (launch_browser.rs)
  6. axum::serve(listener, create_router(frontend_dir, Arc<ApiState{root, exclusions}>))
                                                         ← runs until a signal
     .with_graceful_shutdown(...)                        → exit 0
```

The order of steps 3 and 4 matters. A parent process (such as the extension) may send a signal the moment it reads the URL line. If the handlers weren't registered by then, the signal would kill the process outright. That's why `listen_for_shutdown` is a plain `fn` and doesn't use `tokio::signal::ctrl_c()`, which registers lazily. Don't "simplify" this.

### How a single request is routed

```text
                     incoming request
                            │
                 create_router (create_router.rs)
                            │
        ┌───────────────────┼─────────────────────────────┐
   path is /api or     path is exactly /api/          anything else
   /api/...                 │                              │
        │                   │                     frontend_routes
   api_router          api_not_found             (frontend_routes.rs)
   (api/api_router.rs) (JSON 404)                          │
        │                                  ┌───────────────┴─────────────┐
   matches an endpoint?               frontend found?               no frontend
     yes → handler                         │                        → 503 text
     no  → JSON 404                  ServeDir: file exists?         (405 for non-GET)
                                       yes → serve file
                                       no  → spa_fallback:
                                             is_client_route? → index.html
                                             otherwise        → bare 404
```

Why the special `/api/` route? axum's `nest("/api", …)` matches `/api` and `/api/x`, but not `/api/` itself. Without the extra route, `/api/` would fall through to the frontend and return `index.html`.

Why does `api_router` have its own fallback? So an unknown API path gets a JSON 404 rather than inheriting the frontend's fallback (which would send HTML or a 503). The frontend can then always expect JSON from `/api`.

---

## 4. Where the server sits in the architecture

```text
            ┌──────────────── config_server/ ────────────────┐
browser ──▶ │ routing, HTTP, JSON shapes (DTOs), lifecycle   │
            └───────────────┬────────────────────────────────┘
                            │ calls (never reimplements)
               ┌────────────┴────────────┐
           project/                   config/
   discover_projects, analyze_project   load_depend_config, (future) a config writer
```

The rule from `CLAUDE.md`: **`config_server/` holds no analysis or config logic.** An API handler is an adapter. It reads the request, calls `project::` or `config::`, and turns the result into JSON. If you need new behaviour, add it to `project/` or `config/` first and then call it from the handler.

The server also runs as its own process and shares no state with the LSP.

---

## 5. How to write an API endpoint

This section explains the pattern using `GET /api/projects`. For a complete, verified walkthrough of the next endpoint (`GET /api/config`), and a roadmap to editing `depend.json` (auth, an overwrite writer, the first mutation), see [`config-endpoint-guide.md`](config-endpoint-guide.md).

### 5.0 The rules (read these first)

These come from the doc comment at the top of `api/api_router.rs` and from `CLAUDE.md`:

1. **Handlers are thin adapters.** Parse the request → call `project::`/`config::` → map the result to a response type defined in the handler's file in `api/`.
2. **Clients never send filesystem paths.** Projects are addressed by the ids `GET /api/projects` returns, which you look up among the projects `project::discover_projects` found. Never `root.join(whatever_the_client_sent)`.
3. **No write endpoint until there's auth.** Anything that changes files (for example saving `depend.json`) first needs a per-launch token and a `Host` header check. Neither exists yet; see `docs/implementation/config-server.md` §5. Read-only `GET` endpoints are fine without them.
4. **Blocking work goes in `spawn_blocking`.** Project discovery walks the filesystem, and analysis is CPU-bound (rayon). Neither may run directly on the async runtime.
5. **Errors are JSON:** `{"error": "..."}`, using the `ApiError` type that already exists.
6. **Nothing writes to stdout.** stdout carries only the readiness line. Use `log::…` (stderr).

### 5.1 What's already wired

You don't need to touch the plumbing to add an endpoint. It's already in place:

- `main.rs` passes `--root` and `--exclude` to `serve_config_server`, which wraps them in an `ApiState` and passes it, behind an `Arc`, through `create_router` to `api_router`.
- `api_router` ends with `.with_state(state)`, so any handler can take `State(state): State<Arc<ApiState>>` as an argument.
- `ApiError::new("message")` builds the standard `{"error": "..."}` body.
- `crate::api::test_state()` (tests only) gives you a dummy state for router tests that never touch the filesystem.

Adding an endpoint takes three steps: write the handler file, register it, test it.

### 5.2 Step 1: write the handler in `api/`

Read [`src/api/get_projects.rs`](../src/api/get_projects.rs) first. It's short and shows every piece:

```rust
#[derive(Debug, Serialize)]
pub(super) struct ApiProjectList {
    projects: Vec<ApiProjectSummary>,
}

pub(super) async fn get_projects(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<ApiProjectList>, ApiFailure> {
    let root = state.root.clone();

    // Discovery walks the filesystem, so it stays off the async runtime.
    let projects = tokio::task::spawn_blocking(move || {
        let exclusions: Vec<&str> = state.exclusions.iter().map(String::as_str).collect();
        discover_projects(&state.root, &exclusions)
    })
    .await
    .map_err(|error| internal_error(error.to_string()))?  // the task panicked
    .map_err(|error| internal_error(error.to_string()))?; // discovery failed
    // ... map to DTOs, return Ok(Json(...))
}
```

Things to copy from it:

- **The response type (DTO) is defined in the handler's file, and its name starts with `Api`** (`ApiProjectList`, `ApiViolation`). Every type serialised to JSON has the prefix, so it never shadows the domain type it is built from (`violations::Violation`), and searching for `Api` finds the whole contract. The internal types in `project/` don't derive `Serialize` and shouldn't need to. A small struct describes exactly what the frontend gets, so `project/` can change without breaking the API. Wrapping the list in an object (`{"projects": [...]}`) leaves room to add fields later. The one exception is `GET /api/config`, which embeds `config::DependConfig` as it is: `depend.json`'s format is a contract of its own, so renaming one of `DependConfig`'s serde fields changes the API too (contract §4.3).
- **Return type:** `Result<Json<T>, ApiFailure>`, where `ApiFailure` is `(StatusCode, Json<ApiError>)`. Both sides implement axum's `IntoResponse`, so `?` works, and errors are always the standard JSON shape.
- **Blocking work goes in `spawn_blocking`**, with two `map_err`s: one for a panicked task, one for the function's own error.
- **Visibility is `pub(super)`.** Only `api_router.rs`, a sibling in `api/`, uses the handler.
- **Naming clash:** axum's path extractor is `axum::extract::Path`, which clashes with `std::path::Path`. Import it as `axum::extract::Path as UrlPath` in handlers that use both.

#### Project ids

`GET /api/projects` returns each project's root relative to `--root` as its `id`, `/`-separated, with `.` for the root itself. Each entry also has a display `name` (the directory name) and a `parentId`: the id of the closest enclosing project, or `null` at the top level. The list is flat, and a parent always comes before its children, so the frontend can build the tree in one pass:

```json
{"projects":[
  {"id":".","name":"repo","parentId":null},
  {"id":"packages/a","name":"a","parentId":"."},
  {"id":"packages/a/inner","name":"inner","parentId":"packages/a"}
]}
```

`project::discover_projects` works out the parent (`DiscoveredProject.parent`). The handler only turns paths into ids.

A handler that **receives** an id must only **compare** it against the discovered projects and never join it onto a path. Ids are passed in the `project` query parameter, never as path segments (contract §1). The `GET /api/config` handler is the smallest example; [`config-endpoint-guide.md`](config-endpoint-guide.md) walks through it.

The id helpers live in `api/project_id.rs`, shared by every handler: `relative_id` and `path_to_id` turn paths into ids, `join_id` builds a nested id from a parent id, `project_name` gives the display name, and `find_project` looks a project up by exact id. Use them; don't copy them into a handler.

### 5.3 Step 2: register it

Declare the file in the facade, import the handler in the router and add the route:

```rust
// api/api.rs
#[path = "get_config/get_config.rs"]
mod get_config;                                      // new

// api/api_router.rs
use super::get_config::get_config;                   // new

Router::new()
    .route("/projects", get(get_projects))
    .route("/analysis", get(get_analysis))
    .route("/config", get(get_config))               // new
    .fallback(api_not_found)
    .with_state(state)
```

Routes are relative to the nest point, so `"/projects"` serves `/api/projects`. axum 0.8 writes path parameters with braces (`{id}`), though the API passes project ids as a query parameter, not a path parameter (contract §1). A known route called with the wrong method gets axum's plain-text `405`, not JSON. Making that JSON is a listed follow-up (section 6).

### 5.4 Step 3: test it

**Unit tests** go inline in the handler's file and use `test_http::request` against `api_router(state)`, with a `tempfile` directory as the root. See the tests in `get_projects.rs`:

```rust
async fn get(root: &Path, exclusions: &[&str]) -> TestResponse {
    let state = Arc::new(ApiState {
        root: root.to_path_buf(),
        exclusions: exclusions.iter().map(|value| value.to_string()).collect(),
    });

    request(api_router(state), "GET", "/projects").await
}

#[tokio::test]
async fn lists_nested_projects_by_relative_id() {
    let temp = tempfile::tempdir().unwrap();
    write_config(temp.path());
    write_config(&temp.path().join("packages/core"));
    // ...
}
```

Things to know about the helper:

- It only sends a method and a path: **no request body and no custom headers**. When you write your first `POST`/`PUT` endpoint (after auth exists), you'll need to extend it.
- It rejects chunked responses. Normal `Json(...)` responses have a known length, so that's fine.
- If an existing 404 test uses your new path as its example of an *unknown* path, change it to something else (`/api/unknown`). That happened with `/api/projects`.

**Integration tests** in `tests/config_server.rs` run the real binary. `lists_projects_under_the_root` shows the pattern: `server.root()` is the server's `--root` (a temp dir). Projects are discovered on every request, so you can write files there after the server has started.

Then run:

```bash
cargo test
cargo clippy --all-targets
cargo fmt --check
```

### 5.5 Try it by hand

```bash
cargo run -- config-server --root /path/to/a/project --verbose
curl -s http://127.0.0.1:<port>/api/projects
```

### 5.6 Checklist for every new endpoint

- [ ] The logic lives in `project/` or `config/`; the handler only adapts it.
- [ ] No client-supplied path ever reaches the filesystem.
- [ ] Filesystem or CPU-heavy work runs in `spawn_blocking`.
- [ ] Errors are `{"error": "..."}` with a sensible status (400 bad input, 404 unknown id, 500 internal).
- [ ] It's read-only, **or** the token and `Host` checks exist first.
- [ ] It has tests via `test_http::request`.
- [ ] Nothing is printed to stdout.
- [ ] `CLAUDE.md`'s *Routing* bullet lists the new endpoint (it's part of the `config-server` contract).

---

## 6. Things you'll probably want soon (not done yet)

The editing-related rows are worked out in more detail, with the decisions each one needs, in [`config-endpoint-guide.md`](config-endpoint-guide.md) Part B.

| Need | Where it goes |
|---|---|
| The Vite dev server calling `/api` | A `server.proxy` entry for `/api` in `depend-frontend/vite.config.ts`, pointing at a `config-server --port <fixed>`. |
| Saving `depend.json` | A new overwrite writer (preferably atomic) in `config/`. The existing `write_depend_config` is `create_new`-only on purpose (it's the `init` contract). Auth must exist first. |
| Auth for write endpoints | A token generated in `serve_config_server`, delivered in the URL fragment (`#token=…`), checked by middleware on `api_router` only. Plus a `Host` allowlist. Generating the token needs a CSPRNG, which is likely a new direct dependency; discuss that before adding it. |
| JSON 405 for wrong methods on known routes | `Router::method_not_allowed_fallback` inside `api_router`. |

---

## 7. Notes

- `docs/implementation/config-server.md` §1 still describes `config_server/` as an empty file. That's expected: it's a snapshot of the state before the work. The implementation notes in §7–§9 of that document are current.
