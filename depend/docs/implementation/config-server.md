# Implementation plan: `depend config-server`

Status: **implemented.** All five phases (Steps 1.1–5.3) are complete. The plan below is kept as it was approved; where the implementation differs from it, see §7. The server has two entry points, `config-server` and `config`; see §9.

> **Later move:** the API files this plan creates under `src/config_server/` (`api_router.rs`, `api/`) now live in a top-level `src/api/`, and `test_http.rs` is in `src/`. The paths below are kept as they were when the plan was written; see `docs/config-server-guide.md` §2 for the current layout.

This document is the step-by-step plan for adding an HTTP server to `depend`. It serves `depend-frontend` and reserves `/api/*` for future backend endpoints. Every step is meant to be implemented and verified separately.

## 1. Current state (verified in code)

| Area | What the code does today | Relevance |
|---|---|---|
| CLI dispatch | `src/main.rs`: `#[tokio::main]`. It calls `config::process_args`, then sets up `env_logger` (default filter `error`, `debug` with `--verbose`), then runs `match command.as_str()` inside an async block that returns `Result<ExitCode, Box<dyn Error + Send + Sync>>`. Any `Err` prints `Application failed: …` on stderr and exits 2. | `config-server` becomes one more match arm, like `lsp` |
| Arg parsing | `src/config/resolve_args.rs`: the command is the first arg (default `analyze-rules`). It handles `--root` (canonicalized, must exist), `--exclude` and `--verbose`, and returns `AppConfig { command, root, exclusions, verbose }`. Unknown flags are ignored. `AppConfig` is constructed only there, and the file has no tests yet. | `--port` is added here (Step 1.3), because `config/` is the only owner of CLI parsing. `--root`/`--exclude` are parsed but unused until an endpoint needs them |
| `src/config_server/` | Only `config_server.rs`, which is **empty**. Not declared in `main.rs`. | Everything here is new |
| LSP | `lsp::lsp_start` serves JSON-RPC on stdin/stdout until the client disconnects. stdout is reserved. | `config-server` is a separate process. Its stdout is free for the URL line |
| Project discovery | `project::discover_projects(root, exclusions) -> Vec<DiscoveredProject { root (absolute), nested_roots (relative, transitive), parent (absolute, closest enclosing project, `None` at the top level) }>`, via `recurse::discover` | Reused by future `/api` endpoints. **Not** used for finding the frontend: `recurse` walks downward by exact file name and would also match the unbuilt `depend-frontend/index.html` |
| Config | `config::load_depend_config(root)`. `DependConfig` derives `Serialize`/`Deserialize`. `write_depend_config` is `create_new`-only (the `init` contract) | A future "save config" needs a new overwrite writer in `config/`, not in `config_server/` |
| Analysis | `project::analyze_project(root, exclusions, nested_roots) -> ProjectAnalysis`. It is CPU-bound (rayon), and none of its output types derive `Serialize` | Future endpoints: `spawn_blocking` + DTOs in `config_server/` |
| Dependencies | `tokio` (`full`: net, signal, macros), `axum 0.8.9` (default features: `json`, `http1`, `tokio`, …), `tower-http 0.7.1` (`fs`: `ServeDir`, `ServeFile`), `serde`, `serde_json`, `log`. Dev: `tempfile` | Enough for everything in this plan. **No new dependencies** |
| Frontend build | `depend-frontend/vite.config.ts`: `base: './'`, `outDir: '../staging'`. `pnpm run build` (manual; there's no recipe for it) produces `staging/{index.html, favicon.svg, icons.svg, assets/index-<hash>.js, index-<hash>.css, …}` | The debug fallback serves `staging/` directly |
| Extension | `depend-vscode` runs `bin/<platform>-<arch>/depend lsp --root <projectRoot> --verbose` over stdio. Packaging copies only the binary. `.vscodeignore` doesn't exclude `bin/`. The binary is tracked in git | A later packaging task adds `bin/<platform>/frontend/`. Nothing in this plan touches the extension |
| Tests | Inline `#[cfg(test)]` + `tempfile`. `tests/*.rs` drive `CARGO_BIN_EXE_depend` with `tokio::process` (see `tests/lsp.rs`) | Same pattern here |

## 2. Target behaviour

CLI contract:

```text
depend config-server [--root <dir>] [--port <0-65535>] [--verbose]
```

- **Bind address:** always `127.0.0.1`, never configurable.
- **`--port`:** optional, default `0` (the OS assigns a free port, so several instances never collide). An explicit value such as `--port 4173` binds exactly that port.
  - A missing or invalid value (`--port`, `--port abc`, `--port 70000`) is an argument error: `Invalid arguments: …`, exit 2. This is the existing `process_args` path.
  - An explicit port that is occupied or not permitted is a startup error: `Application failed: could not bind 127.0.0.1:<port>: …`, exit 2.
  - `--port` is parsed globally like the other flags, and every other command ignores it.
- **stdout:** exactly one line, `depend config-server listening on http://127.0.0.1:<actual port>`. With `--port 0` it shows the port the OS assigned, from `local_addr()`.
  - The line is written with `std::io::Write` and followed by an explicit `stdout().flush()?`, so a parent process reading a piped stdout (the future VS Code extension) receives it immediately. A write or flush error is a startup error (exit 2), not a panic.
  - Nothing else is written to stdout. Logs go to stderr.
- **Shutdown:** the server runs until Ctrl+C or SIGTERM (SIGTERM on Unix only), shuts down gracefully and exits 0.
- Frontend directory: the first candidate containing `index.html`:
  1. `<current_exe dir>/frontend/`
  2. `<CARGO_MANIFEST_DIR>/staging/`, only with `#[cfg(debug_assertions)]`
- If neither exists, the server **still starts**. The API works, frontend requests get 503 with a helpful message, and a warning names the paths it checked.

Routing contract:

Frontend fallback rules. An existing file is always served as-is. For a **missing** path, the rules apply to the **percent-decoded** path, decoded once, exactly as ServeDir decodes it for its file lookup. So `/favicon%2Eico` behaves like `/favicon.ico`, and `/assets%2Fmissing.js` behaves like `/assets/missing.js`.

Segments are separated by both `/` and `\`, on every platform. ServeDir validates the decoded path with `std::path::Path` components, and on Windows `\` is also a separator. Without this, `/assets%5Cmissing` (decoded `/assets\missing`) would be an assets path to ServeDir on Windows but a client route to the classifier.

0. A path that can't be decoded to valid UTF-8, or that contains a `.` or `..` segment after decoding → **404**. ServeDir treats these as invalid paths, and it still passes them to the fallback.
1. `/assets` and anything under `/assets/` (including `/assets/` itself) → **404**. Never `index.html`.
2. A path whose last segment has a file extension (`/favicon.ico`, `/robots.txt`, `/logo.png`, `/x/app.js`) → **404**. The browser expects an image, script or stylesheet, not a successful HTML response.
3. Anything else is a client-side route (`/`, `/settings`, `/projects/core/rules`) → `index.html` with 200.

A last segment counts as having an extension when it contains a `.` that isn't its first character. That means `/.well-known` is treated as a route. One accepted trade-off: client routes can't end in a dotted segment (`/users/john.doe` → 404).

| Request | Frontend found | No frontend |
|---|---|---|
| `GET /` | 200 `index.html` | 503 text |
| `GET /some/client/route` | 200 `index.html` | 503 |
| `GET /favicon.svg` (exists) | 200, `image/svg+xml` | 503 |
| `GET /favicon.ico` (missing, has extension) | **404**, not HTML | 503 |
| `GET /assets/<existing>` | 200, correct MIME | 503 |
| `GET /assets/<missing>`, `GET /assets/`, `GET /assets` | **404** (never `index.html`) | 503 |
| `POST /` (non-GET/HEAD frontend) | 405, `Allow: GET,HEAD` | 405 |
| `/api`, `/api/`, `/api/<anything>`, any method | **404 JSON** `{"error":"not found"}` | same |
| `/apiary` (not under `/api/`) | frontend rules | frontend rules |

## 3. Module structure

```text
src/config_server/
  config_server.rs          facade: private `mod`s; `pub use serve_config_server::serve_config_server;`
  serve_config_server.rs    lifecycle: resolve frontend → create router → bind → print URL → serve → graceful shutdown
  resolve_frontend_dir.rs   candidate paths + first-with-index.html (pure, testable)
  create_router.rs          composes api_router + frontend_routes; owns the `/api` vs SPA boundary
  api_router.rs             all `/api/*` routes; JSON 404 fallback; ApiError DTO
  frontend_routes.rs        static files (one ServeDir), fallback rules (404 vs index.html), 503 when unavailable
  test_http.rs              #[cfg(test)] only: spawn a Router on 127.0.0.1:0, send raw HTTP/1.1, parse the response
```

Why each module exists, compared with the suggested structure:

- **`resolve_frontend_dir`**: kept. It holds the `cfg(debug_assertions)` logic and the `current_exe` handling, and it's the one place that changes if distribution later moves to embedding. Splitting candidate *construction* from candidate *selection* lets tests use tempdirs instead of the real executable location.
- **`create_router`**: kept, even though it's about five lines. It's the seam that makes the full routing contract testable without binding a real lifecycle, and it owns the subtle `/api/` trailing-slash case (Step 4.2). Folding it into `serve_config_server` would mix lifecycle and routing, which you asked to keep apart.
- **`api_router`**: kept, but thin: one fallback and one DTO. It's where endpoints, state and auth middleware will land, so later changes don't touch the frontend or lifecycle code.
- **`frontend_routes`**: kept.
- **`test_http.rs`** (addition): both `frontend_routes` and `create_router` tests need to send real requests. Without `tower::ServiceExt` (not a direct dependency), the no-new-dependency option is a small raw-HTTP helper over `tokio::net::TcpStream`. It is compiled only under `cfg(test)`.
- **Not created:** a DTO module (one DTO doesn't justify it), a state struct (no endpoint needs it), an auth/middleware module (no auth in this task), and a shutdown module (one small function inside `serve_config_server.rs`).

## 4. Implementation steps

Run the baseline (`cargo build && cargo test && cargo clippy --all-targets`) before Step 1.1 and record any failures that already exist, so they aren't blamed on this work.

Files touched outside `src/config_server/`:
- `src/main.rs`: module declaration and dispatch arm.
- `src/config/resolve_args.rs`: `--port`, Step 1.3.
- `tests/config_server.rs`: Step 5.1.
- `CLAUDE.md`: Step 5.3, done as a separate task.

Execution: one step at a time. After each step, review the diff, run that step's verification, and continue only once the step is approved.

### Phase 1: command wiring and lifecycle

#### Step 1.1: module skeleton and `config-server` command
- **Goal:** `depend config-server` starts an HTTP server on a loopback port, prints and flushes its URL, and stops on Ctrl+C.
- **Files:** create `src/config_server/serve_config_server.rs`; edit `src/config_server/config_server.rs` and `src/main.rs`.
- **Changes:**
  - Facade: `mod serve_config_server; pub use serve_config_server::serve_config_server;`.
  - `pub async fn serve_config_server(port: u16) -> Result<(), Box<dyn Error + Send + Sync>>`. The port is a parameter from the start, so Step 1.3 only changes the caller.
    - `TcpListener::bind((Ipv4Addr::LOCALHOST, port))`. Map any error to `"could not bind 127.0.0.1:{port}: {e}"`.
    - `let addr = listener.local_addr()?`.
    - Announce and flush, using `std::io::Write`:
      ```rust
      let mut stdout = std::io::stdout().lock();
      writeln!(stdout, "depend config-server listening on http://{addr}")?;
      stdout.flush()?;
      ```
      `writeln!` returns an error instead of panicking the way `println!` does if stdout is closed. Release the lock before serving.
    - `axum::serve(listener, Router::new()).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await?`.
  - `main.rs`: `#[path = "config_server/config_server.rs"] mod config_server;` plus the arm `"config-server" => { config_server::serve_config_server(0).await?; Ok(ExitCode::SUCCESS) }`. The literal `0` is replaced by `config.port` in Step 1.3.
  - No root/exclusions parameters until an endpoint needs them.
- **Verification:**
  - `cargo build`, `cargo clippy --all-targets`, `cargo test` (existing tests unchanged).
  - Manual:
    - `cargo run -- config-server` prints the URL with a non-zero port.
    - `curl -i <url>` → 404 (empty router).
    - Ctrl+C → `echo $?` is `0`.
  - The flush (the line reaching a pipe reader while the server keeps running) is checked automatically in Step 5.1 with `tokio::time::timeout`. A shell pipeline such as `| head -n 1` can't show this, because the shell waits for the server process to exit.
  - Two instances running at the same time get different ports.
- **Dependencies:** none.

#### Step 1.2: SIGTERM and shutdown function
- **Goal:** VS Code (or any supervisor) can stop the server gracefully with SIGTERM.
- **Files:** `serve_config_server.rs`.
- **Changes:** a private `async fn shutdown_signal()` that does `tokio::select!` over `ctrl_c()` and, under `#[cfg(unix)]`, `tokio::signal::unix::signal(SignalKind::terminate())`. On non-Unix platforms only `ctrl_c`. If the signal handler fails to install, `log::error!` and wait on the remaining signal; never exit immediately. Log `shutting down` at `info`.
- **Verification:** manual: start, then `kill -TERM <pid>` → process exits 0. Ctrl+C still works. (Automated in Step 5.1.)
- **Dependencies:** 1.1.

#### Step 1.3: optional `--port` argument
- **Goal:** `depend config-server --port 4173` binds exactly that port. Without the flag, the port stays OS-assigned.
- **Files:** `src/config/resolve_args.rs`, `src/main.rs`.
  - `config/` is outside `src/config_server/`, but CLAUDE.md makes `config/` the only owner of CLI parsing. Parsing `--port` in `main.rs` or `config_server/` would create a second parser.
  - This is a CLI contract addition and is called out as such.
- **Changes:**
  - `AppConfig` gains `pub port: u16`.
  - In `process_args`, follow the `--root` pattern:
    - find `--port`;
    - take the next argument unless it is missing or starts with `--`, otherwise return `"--port requires a port number"`;
    - `value.parse::<u16>()`, mapping a parse error to `"--port must be a number between 0 and 65535, got '{value}'"`;
    - default `0` when the flag is absent.
  - `main.rs`: pass `config.port` into `serve_config_server`. Capture it alongside `root`/`command` before `config` is moved.
- **Verification:**
  - New inline `#[cfg(test)] mod tests` in `resolve_args.rs` (the first tests in that file):
    - no flag → `0`;
    - `--port 4173` → `4173`;
    - `--port 0` → `0`;
    - `--port` at the end → error;
    - `--port --verbose` → error;
    - `--port abc` → error;
    - `--port 70000` → error;
    - existing flags are unaffected (`--root`, `--exclude`, `--verbose` parse as before).
  - Manual:
    - `cargo run -- config-server --port 4173` → URL shows `:4173`.
    - A second `--port 4173` instance → `Application failed: could not bind 127.0.0.1:4173: …`, exit 2.
    - `cargo run -- config-server --port abc` → `Invalid arguments: …`, exit 2.
    - `cargo run -- analyze-rules --port 1` still behaves as before (the flag is ignored).
  - `cargo test` for the whole crate.
- **Dependencies:** 1.1.

### Phase 2: frontend directory resolution

#### Step 2.1: `resolve_frontend_dir.rs`
- **Goal:** pure, tested selection of the frontend directory.
- **Files:** create `src/config_server/resolve_frontend_dir.rs`; add `mod resolve_frontend_dir;` to the facade.
- **Changes:**
  - `pub(super) fn frontend_dir_candidates() -> Vec<PathBuf>`:
    - `std::env::current_exe()` → `parent().join("frontend")`. On error, `log::warn!` and skip the candidate.
    - `#[cfg(debug_assertions)]`: push `PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/staging"))`.
  - `pub(super) fn find_frontend_dir(candidates: &[PathBuf]) -> Option<PathBuf>`: the first candidate where `candidate.join("index.html").is_file()`.
- **Verification:** inline tests with `tempfile`:
  - a candidate with `index.html` is selected;
  - a candidate without `index.html` is skipped in favour of a later valid one;
  - the first valid candidate wins when several are valid;
  - an empty list or no valid candidates → `None`;
  - a candidate that is a *file* named `frontend` → skipped;
  - `#[cfg(debug_assertions)]` test: `frontend_dir_candidates()` ends with the manifest `staging` path.
  - Plus `cargo clippy` (the functions are unused until 2.2, so allow `dead_code` only temporarily, or do 2.1 and 2.2 back to back).
- **Dependencies:** none (independent of Phase 1).

#### Step 2.2: use resolution at startup
- **Goal:** the server knows its frontend directory, or knows it has none.
- **Files:** `serve_config_server.rs`.
- **Changes:** before binding:
  - `let candidates = frontend_dir_candidates(); let frontend_dir = find_frontend_dir(&candidates);`
  - `Some(dir)` → `log::info!("serving frontend from {dir}")`.
  - `None` → `log::warn!("no frontend found (looked for index.html in: {list}); serving API only — build depend-frontend or use the Vite dev server")`.
  - Resolution happens **once at startup**. Contents are still read per request, so rebuilding the frontend doesn't need a restart; deleting or creating the directory does.
- **Verification:**
  - `cargo run -- config-server --verbose` with `staging/` present → info line names `staging`.
  - A release binary in an empty temp dir with `--verbose` → warning lists `<tmp>/frontend`.
- **Dependencies:** 1.1, 2.1.

### Phase 3: static frontend serving

#### Step 3.1: test HTTP helper
- **Goal:** let route tests send real requests without new dependencies.
- **Files:** create `src/config_server/test_http.rs`; facade: `#[cfg(test)] mod test_http;`.
- **Changes:**
  - `pub(super) async fn request(router: Router, method: &str, path: &str) -> TestResponse { status: u16, headers: Vec<(String, String)>, body: String }`.
  - It binds `127.0.0.1:0` and spawns `axum::serve` with `tokio::spawn`, **keeping the `JoinHandle`**. Then it writes `"{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"`, `read_to_end`, and splits the status line, headers and body. Responses in this plan are not chunked: files and static bodies have a known length.
  - **The spawned server must be stopped once the response has been read.**
    - Wrap the `JoinHandle` in a small guard whose `Drop` calls `handle.abort()`. The server task is then aborted on the normal path and also when the helper panics or returns early, for example on a failed read.
    - Each call starts and stops its own server, so repeated requests and tests don't leave listening tasks behind. Ending the `#[tokio::test]` runtime would cancel them too, but the helper shouldn't rely on that.
  - Include a header lookup that ignores case.
- **Verification:**
  - Self-test: a `Router` with `route("/", get(|| async { "ok" }))` → 200 `ok`.
  - Cleanup test: after `request(...)` returns, a new `TcpStream::connect` to the same address fails or is refused. The helper exposes the bound address in `TestResponse` for this test only. Note: the abort takes effect at the task's next poll, so the test yields (`tokio::task::yield_now()`, or retries briefly) before it connects.
- **Dependencies:** none.

#### Step 3.2: fallback rule (pure functions)
- **Goal:** one testable place that decides whether a missing path is a client route or a missing file (the rules in §2). It interprets the path exactly as ServeDir does.
- **Files:** `src/config_server/frontend_routes.rs` (create); facade `mod frontend_routes;`.
- **Background (verified in tower-http 0.7.1):**
  - `request.uri().path()` is the raw, still percent-encoded path. ServeDir decodes it once, in `build_and_validate_path` (`serve_dir/mod.rs:617`), with `percent_encoding::percent_decode(path).decode_utf8()`. That function decodes valid `%HH` sequences, leaves malformed ones (`%`, `%2`, `%zz`) as literal text, and fails on invalid UTF-8. ServeDir then walks the decoded path's components and rejects anything that isn't a normal component, such as `..`.
  - When a path is invalid, ServeDir still **calls the fallback**, through `ResponseFuture::invalid_path` (`serve_dir/future.rs:163`). The fallback receives the original, still-encoded URI.
- **Changes:**
  - `fn percent_decode_path(raw: &str) -> Option<String>` (private). A ~15-line hand-written decoder with the same semantics as `percent_decode(..).decode_utf8()`:
    - walk the bytes and turn `%` followed by two hex digits (either case) into that byte;
    - copy every other byte unchanged, including a malformed `%`;
    - finish with `String::from_utf8(bytes).ok()`.
  - `fn is_client_route(raw_path: &str) -> bool` (private):
    1. `percent_decode_path(raw_path)`. `None` (invalid UTF-8) → `false`.
    2. Split the decoded path on **both `/` and `\`** (`split(['/', '\\'])`) and ignore empty segments.
       - Ignoring empty segments matches ServeDir, which trims leading slashes and skips empty components.
       - Treating `\` as a separator matches ServeDir on Windows, where `Path::components()` splits on `\`.
       - It does this on every platform, so behaviour and tests don't depend on the OS. On Unix, a backslash path such as `/assets%5Cmissing` would be looked up by ServeDir as a file literally named `assets\missing`. That file never exists, and the classifier returns 404, which is the intended outcome.
       - Known remaining divergence: on Windows, ServeDir also rejects drive prefixes (`c:`) and reserved DOS names (`con`, `nul`). The classifier doesn't replicate these. Such paths get `index.html`, which is harmless: it's always the fixed `ServeFile`, so no file outside the frontend directory is ever served. Add rules for them only if this becomes a problem.
    3. Any segment equal to `.` or `..` → `false`.
    4. The first segment is `assets` → `false`. This covers `/assets`, `/assets/` and `/assets%2Fmissing.js` → `/assets/missing.js`.
    5. The last segment contains a `.` that is not its first character → `false`.
    6. Otherwise `true`.
  - It has no filesystem access.
- **Dependency choice:**
  - `percent-encoding 2.3.2` is already compiled as a normal dependency of `axum` and `tower-http`, but it isn't a direct dependency of `depend`.
  - Declaring it in `Cargo.toml` would use the exact function ServeDir uses. That's a manifest change, and the decoder is small and fully covered by tests, so the plan hand-writes it and adds no dependency.
  - If you'd rather guarantee identical behaviour through the shared crate, replace the decoder with `percent_encoding::percent_decode(raw.as_bytes()).decode_utf8().ok().map(Cow::into_owned)` and keep the same tests.
- **Verification:** inline unit tests (no HTTP).
  - `percent_decode_path`:
    - `/favicon%2Eico` and `/favicon%2eico` → `/favicon.ico`;
    - `/assets%2Fmissing.js` → `/assets/missing.js`;
    - `/a%20b` → `/a b`;
    - `/%E4%BD%A0` → `/你`;
    - malformed sequences stay literal: `/100%`, `/a%2`, `/a%zz` → unchanged;
    - `/%FF` → `None` (invalid UTF-8);
    - `/favicon%252Eico` → `/favicon%2Eico` (decoded once only, like ServeDir).
  - `is_client_route` returns `true` for:
    - `/`, `/settings`, `/settings/`, `/projects/core/rules`, `/.well-known`, `/apiary`;
    - `/settings%2Fgeneral` (decodes to `/settings/general`);
    - `/favicon%252Eico` (decodes once to `favicon%2Eico`, which has no `.`, the same as ServeDir).
  - `is_client_route` returns `false` for:
    - `/assets`, `/assets/`, `/assets/app.js`, `/assets/deep/x`;
    - `/favicon.ico`, `/robots.txt`, `/x/app.js`;
    - **encoded variants:** `/favicon%2Eico`, `/assets%2Fmissing.js`, `/assets%2F`, `/%61ssets/x.js` (`%61` = `a`);
    - **invalid paths:** `/%FF`, `/../etc/passwd`, `/a/%2E%2E/b`, `/a/./b`;
    - **encoded backslashes**, which behave the same on every platform:
      - `/assets%5Cmissing` → decodes to `/assets\missing`; the first segment is `assets`;
      - `/a%5C..%5Cb` → `/a\..\b`; it has a `..` segment;
      - `/a%5C.%5Cb` → `/a\.\b`; it has a `.` segment;
      - `/assets%5C` → `/assets\`; the first segment is `assets`;
      - `/x%5Capp.js` → `/x\app.js`; the last segment is `app.js`.
  - `percent_decode_path` additionally: `/assets%5Cmissing` → `/assets\missing`. Decoding doesn't touch separators; splitting is the classifier's job.
  - `is_client_route` additionally returns `true` for `/settings%5Cgeneral`: it decodes to `/settings\general`, its segments are `settings` and `general`, there is no extension and it isn't under assets.
- **Dependencies:** none.

#### Step 3.3: `frontend_routes` with a frontend directory
- **Goal:** static serving, with the §2 fallback rules applied to missing paths.
- **Files:** `frontend_routes.rs`.
- **Changes:** `pub(super) fn frontend_routes(frontend_dir: Option<&Path>) -> Router`, `Some(dir)` branch:
  ```rust
  Router::new().fallback_service(
      ServeDir::new(dir).fallback(spa_fallback.with_state(dir.join("index.html"))),
  )
  ```
  - A single `ServeDir` serves every existing file, `/assets/…` included. A separate `/assets` mount isn't needed, which also avoids axum's `nest_service("/assets")` not matching `/assets/`.
  - `spa_fallback(State(index): State<PathBuf>, request: axum::extract::Request) -> Response` is an axum handler that ServeDir calls only for missing paths.
    - If `!is_client_route(request.uri().path())`, it returns a bare **404** with no HTML body.
    - Otherwise it serves `index.html`:
      ```rust
      let mut index_file = ServeFile::new(&index);
      match index_file.try_call(request).await {
          Ok(response) => response.into_response(),
          Err(error) => { log::error!("could not serve {}: {error}", index.display()); StatusCode::INTERNAL_SERVER_ERROR.into_response() }
      }
      ```
  - **API verified in the tower-http 0.7.1 source** (`~/.cargo/registry/src/*/tower-http-0.7.1`):
    - `src/services/fs/serve_file.rs:119` defines the inherent method `pub fn try_call<ReqBody>(&mut self, req: Request<ReqBody>) -> serve_dir::future::ResponseFuture<ReqBody> where ReqBody: Send + 'static`. It takes `&mut self`, hence `let mut`. Because it's an inherent method, neither `tower::ServiceExt` nor the `tower_service::Service` trait needs importing (neither is a direct dependency).
    - The future's output (`serve_dir/future.rs:87`) is `io::Result<Response<ResponseBody>>`. Unlike `call`, `try_call` returns I/O errors such as `NotFound` as `Err` instead of a response (tower-http's own test `try_call_returns_not_found_error`). Here that only happens if `index.html` disappears after startup, so it maps to 500 and is logged.
    - `ResponseBody` (`serve_dir/mod.rs:765`) is an opaque body over `UnsyncBoxBody<Bytes, io::Error>`: `Data = Bytes`, `Send + 'static`, and `io::Error: Into<BoxError>`. That meets axum's `IntoResponse for Response<B>` bounds, so `response.into_response()` compiles without wrapping. Fallback if it doesn't: `response.map(axum::body::Body::new)`.
    - `ServeFile::new` (`serve_file.rs:21`) builds `ServeDir::new_single_file`: it always serves that one file and ignores the request path, with MIME guessed from the file name (`text/html`). Conditional GET and HEAD handling still apply.
  - `Handler::with_state` produces a `Clone` service with `Error = Infallible`. That matches the bound `F: Service<Request<ReqBody>, Response = Response<FResBody>, Error = Infallible> + Clone` on `ServeDir`'s `Service` impl (`serve_dir/mod.rs:521`).
  - The first build of this step confirms that it compiles. If any bound doesn't hold, stop and report before choosing an alternative.
  - ServeDir still handles `/` → `index.html`, MIME types, conditional GET, ranges, path-traversal protection, and 405 with `Allow: GET,HEAD`. The fallback is not called for non-GET/HEAD methods.
- **Verification:** inline tests (tempdir fixture `index.html`, `favicon.svg`, `assets/app.js`) via `test_http::request`:
  - `/` → 200 + index body;
  - `/settings/rules` → 200 + index body, `text/html`;
  - `/favicon.svg` → 200 `image/svg+xml`;
  - `/assets/app.js` → 200 JavaScript MIME;
  - `/assets/missing.js`, `/assets/`, `/assets` → 404 and the body is **not** the index;
  - `/favicon.ico`, `/robots.txt` → 404, not HTML;
  - encoded paths, end to end through ServeDir and the fallback. The raw-HTTP helper sends the path bytes unchanged:
    - `/favicon%2Eico` → 404;
    - `/assets%2Fmissing.js` → 404;
    - `/assets%2Fapp.js` → 200 JavaScript (ServeDir decodes it and finds the file, which is consistent with the classifier);
    - `/settings%2Fgeneral` → 200 index;
    - `/..%2F..%2Fetc%2Fpasswd` → 404;
    - `/assets%5Cmissing`, `/a%5C..%5Cb`, `/a%5C.%5Cb` → 404 on every platform, never `index.html`;
  - `POST /` and `POST /settings` → 405 with `Allow`;
  - `HEAD /` and `HEAD /settings` → 200, empty body.
- **Dependencies:** 3.1, 3.2.

#### Step 3.4: `frontend_routes` without a frontend directory
- **Goal:** API-only mode returns a helpful 503 for frontend requests.
- **Files:** `frontend_routes.rs`.
- **Changes:** `None` branch: `Router::new().fallback_service(get(frontend_unavailable))`.
  - `frontend_unavailable` returns `(StatusCode::SERVICE_UNAVAILABLE, "depend frontend is not available: no built frontend was found next to the executable. Build depend-frontend, or run it with the Vite dev server.")`.
  - Using `get(...)` as a `MethodRouter` gives HEAD support and 405 for other methods, matching the `Some` branch.
- **Verification:** inline tests: `/`, `/x/y` and `/assets/a.js` → 503 + message; `POST /` → 405.
- **Dependencies:** 3.3.

### Phase 4: API routing and composition

#### Step 4.1: `api_router`
- **Goal:** own `/api/*` and guarantee JSON 404s for unknown endpoints.
- **Files:** create `src/config_server/api_router.rs`; facade `mod api_router;`.
- **Changes:**
  - `#[derive(Serialize)] pub(super) struct ApiError { error: String }`: the shared error DTO for future endpoints.
  - `pub(super) async fn api_not_found() -> (StatusCode, Json<ApiError>)` → 404 `{"error":"not found"}`.
  - `pub(super) fn api_router() -> Router { Router::new().fallback(api_not_found) }`.
  - The doc comment states the rules for future endpoints: handlers are thin adapters over `project::`/`config::`; no filesystem paths from clients (projects are addressed by ids derived from `discover_projects`); state and auth are added here when first needed.
- **Verification:** inline tests calling `api_router()` directly: `/anything` and `POST /anything` → 404, `content-type: application/json`, body `{"error":"not found"}`.
- **Dependencies:** 3.1.

#### Step 4.2: `create_router`
- **Goal:** compose API and frontend so the API never falls through to the SPA.
- **Files:** create `src/config_server/create_router.rs`; facade `mod create_router;`.
- **Changes:**
  ```rust
  pub(super) fn create_router(frontend_dir: Option<&Path>) -> Router {
      frontend_routes(frontend_dir)
          .nest("/api", api_router())
          .route("/api/", any(api_not_found))
  }
  ```
  - The `/api/` route is needed because axum's `nest("/api")` matches `/api` and `/api/…` but **not** `/api/`, which would otherwise hit the SPA fallback (documented in `axum` `routing/nest.md`).
  - `api_router` has its own fallback, so it doesn't inherit the frontend fallback.
  - If nesting a router that has only a fallback misbehaves, switch to `.route("/api", any(api_not_found)).route("/api/{*rest}", any(api_not_found))` inside `api_router`, and let the tests decide.
- **Verification:** inline tests, for both `Some(dir)` and `None`:
  - `/api`, `/api/`, `/api/x/y` and `DELETE /api/x` → 404 JSON (never index, never 503);
  - `/apiary` → frontend behaviour (index or 503);
  - spot-check frontend cases from Step 3.3: `/settings` → index, `/assets/missing.js` → 404, `/favicon.ico` → 404.
- **Dependencies:** 3.3, 3.4, 4.1.

#### Step 4.3: serve the composed router
- **Goal:** the running server uses the full routing contract.
- **Files:** `serve_config_server.rs`.
- **Changes:** replace `Router::new()` with `create_router(frontend_dir.as_deref())`.
- **Verification:**
  - `cargo test`, `cargo clippy --all-targets`, `cargo fmt --check`.
  - Manual curl of the routing table in §2 against `cargo run -- config-server` (with `staging/` built).
- **Dependencies:** 1.2, 2.2, 4.2.

### Phase 5: integration and manual verification

#### Step 5.1: binary integration test
- **Goal:** lock in the process contract the VS Code extension will rely on: the URL line, a working server and a graceful SIGTERM.
- **Files:** create `tests/config_server.rs`. This is **outside `src/config_server/`**, but it follows the existing `tests/lsp.rs` convention (agreed, §6).
- **Changes:**
  - **Cleanup protection:** no test may leave a `depend` process running, even if an assertion fails, a read times out or the test panics.
    - Every process is started through one helper, `spawn_server(args) -> ServerProcess`.
    - `ServerProcess` is an RAII guard that owns the `tokio::process::Child`. The child is spawned with `Command::kill_on_drop(true)`, so dropping the guard sends SIGKILL during unwinding. `ServerProcess` also implements `Drop` explicitly and calls `child.start_kill()`, ignoring the error when the process has already exited. That keeps the intent visible and independent of the `Command` setting.
    - Tests that check a graceful exit (SIGTERM → status 0) send the signal and `wait()` within a timeout. If the wait times out, the guard still kills the process when it goes out of scope.
    - Every blocking step (reading the URL line, HTTP requests, waiting for exit) is wrapped in `tokio::time::timeout`, so a hung server fails the test instead of stalling it.
  - Spawn `CARGO_BIN_EXE_depend config-server --root <tempdir>` with piped stdout.
  - Read the first line and parse the URL.
  - Raw-HTTP `GET /api/nope` → 404 JSON. This doesn't depend on frontend presence, which varies in debug builds because of the `staging/` fallback.
  - `#[cfg(unix)]`: `kill -TERM <pid>` via `std::process::Command`, then assert exit status 0 within a timeout.
  - Spawn two instances without `--port` and assert they get different ports.
  - Read the first line with a timeout (e.g. `tokio::time::timeout`). This proves the line arrives over a pipe without waiting for exit, which is what the explicit flush guarantees.
  - `--port` with a free port:
    - get a free port by binding a `std::net::TcpListener` to `127.0.0.1:0` and dropping it;
    - start with `--port <that>`;
    - assert the URL uses exactly that port.
  - `--port` with an occupied port: keep a listener bound, start with `--port <that>`, and assert exit code 2 and that stderr mentions `127.0.0.1:<port>`.
- **Verification:**
  - `cargo test --test config_server`.
  - Then `pgrep -f "depend config-server"` returns nothing, both after a normal run and after a run with a deliberately failing assertion (added temporarily while checking this step, then removed).
- **Dependencies:** 4.3, 1.3.

#### Step 5.2: manual end-to-end checklist
- **Goal:** check the three ways assets can be supplied.
- **Files:** none.
- **Checks:**
  1. **Development:** `cd depend-frontend && pnpm run build`, then `cargo run -- config-server`. Open the URL: the app loads and assets return 200. A deep link like `/x` gets `index.html` back. `/favicon.ico` and `/assets/nope.js` return 404. *Expected limitation:* with `base: './'`, assets on deep links resolve to `/x/assets/…` and 404, until Vite uses `base: '/'` (a follow-up; harmless today because the app has no client routes).
  2. **API-only:** `cargo build --release`, then run `target/release/depend config-server --verbose`. The warning lists `target/release/frontend`; `/` → 503; `/api/x` → 404 JSON.
  3. **Packaged layout:** copy the release binary into `<tmp>/depend` and `staging/` into `<tmp>/frontend/`, then run `<tmp>/depend config-server`. It serves the app.
  4. Lifecycle and port:
     - Ctrl+C → exit 0;
     - `kill -TERM` → exit 0;
     - two instances without `--port` → two ports;
     - `--port 4173` → `:4173`;
     - a second `--port 4173` → exit 2.
     - The stdout flush is checked by the Step 5.1 test, not manually.
- **Dependencies:** 4.3.

#### Step 5.3: document the new contract (separate task, not part of this work)
- **Goal:** CLAUDE.md treats CLI commands as contracts, so record the new one.
- **Files:** `CLAUDE.md` (needs approval; it's outside the agreed scope).
- **Changes:**
  - A `config_server/` row in the architecture table: "HTTP lifecycle, routing, frontend serving, API adapters. Must not hold analysis or config logic; calls `project/`/`config/`."
  - A short `depend config-server` section: `127.0.0.1` binding, `--port` (default `0`), the flushed stdout line, exit codes, frontend lookup.
- **Dependencies:** 5.1.

## 5. Future work this design accounts for (not in this task)

- **Endpoints** go in `api_router.rs`, or in one file per handler once there are several. Handlers are adapters:
  - parse → call `project::discover_projects` / `config::load_depend_config` / `project::analyze_project` (in `spawn_blocking`) → map to DTOs in `config_server/` → JSON;
  - projects are addressed by an id that maps to a discovered project, never a client-supplied path;
  - reads always come from disk, with no cache;
  - a config save needs a new overwrite writer (preferably atomic) in `config/`.
- **State** arrives with the first endpoint. `serve_config_server(root, exclusions)` builds a `ServerContext { root, exclusions }` and passes it through `api_router(ctx)` via `with_state`. The frontend routes stay stateless.
- **Per-launch token** (required before any write endpoint):
  - Generate it once in `serve_config_server`. This needs a CSPRNG: `getrandom` is in `Cargo.lock` only through dev-dependencies, so it would become a direct dependency (or read `/dev/urandom`, Unix only).
  - Deliver it in the printed URL fragment (`…/#token=…`). Fragments are never sent to the server or written to logs.
  - The frontend sends it as `Authorization: Bearer …`. Enforce it with `route_layer(middleware::from_fn_with_state(...))` on **`api_router` only**.
  - Add a `Host` allowlist (`127.0.0.1:<port>`, `localhost:<port>`) against DNS rebinding.
  - Send no CORS headers.
  - Only `api_router`'s signature changes, plus the arguments `create_router` passes through.
- **JSON 405s** for known API routes: `Router::method_not_allowed_fallback` (axum 0.8) inside `api_router`.
- **Follow-up tasks:** Vite `base: '/'`, `emptyOutDir: true`, and a `server.proxy` for `/api`; a frontend build recipe; packaging `staging/` into `bin/<platform>/frontend/`; the extension spawning and killing `config-server` and parsing the URL line; gitignoring `staging/`.

## 6. Decisions

1. **Port:** `0` (OS-assigned) by default; optional `--port <n>`; always `127.0.0.1`.
2. **Missing frontend:** `log::warn!` (project convention). It is visible with `--verbose`/`RUST_LOG`, and the extension passes `--verbose`.
3. **stdout line:** human-readable `depend config-server listening on http://127.0.0.1:<port>`, flushed explicitly.
4. **Integration tests:** `tests/config_server.rs`, following `tests/lsp.rs`.
5. **Fallback rules:**
   - `/assets/*` → 404 when missing;
   - missing paths with a file extension → 404;
   - other paths → `index.html`.
6. **`--root`/`--exclude`:** stay accepted. They are unused until API endpoints need them.
7. **CLAUDE.md:** updated in a separate task (Step 5.3 is not part of this work).

## 7. Implementation notes

The plan above is unchanged. This section records where the implementation differs from it, and what the plan left to be settled during implementation. The resulting behaviour is documented in `CLAUDE.md`, under `depend config-server`.

### Deviations from the plan

- **Signal handlers are registered synchronously, before the readiness line.** This was a follow-up to Step 1.2.
  - The planned `shutdown_signal()` awaited `tokio::signal::ctrl_c()`. That is an `async fn`, so it registers its handler only when first polled, which happened after the URL was printed. A signal sent in that window got its default action: SIGTERM killed the server (exit 143). In the shell-based checks, SIGINT was lost and the server kept running, because a non-interactive shell's background jobs start with SIGINT ignored.
  - `listen_for_shutdown()` is now a plain function. It registers during the call, through `tokio::signal::unix::signal` (SIGINT, SIGTERM) or `tokio::signal::windows::ctrl_c`, and returns the future to await. `serve_config_server` calls it after binding and before printing.
  - The Windows path was checked against tokio's source but not compiled; only the Linux target is installed.
- **`static_frontend_routes(&Path)`, wrapped by `frontend_routes(Option<&Path>)`.** This covers Steps 3.3 and 3.4.
  - Step 3.3 implemented only the directory case, as `static_frontend_routes(&Path)`, so it needed no placeholder for `None`.
  - Step 3.4 added `frontend_routes(Option<&Path>)`, which delegates to it or returns the 503 router.
  - The temporary `#[allow(dead_code)]` attributes stayed until Step 4.3, not 3.3, because nothing outside the tests used the routes before then.
- **`ServeDir::redirect_to_trailing_slash(false)`** (Step 3.3). By default `ServeDir` answers an existing directory requested without a trailing slash (`/assets`) with a 307 redirect to `/assets/`. With the redirect disabled, the request reaches the fallback, which returns the planned 404.
- **The reserved `assets` segment is matched case-insensitively** (Step 3.2). The check uses `eq_ignore_ascii_case("assets")`. On case-insensitive filesystems, commonly Windows, `ServeDir` resolves `/Assets/…` to the assets directory, so a missing `/Assets/x` must not get `index.html`.
- **An explicit `/api/` route next to `nest("/api", …)`** (Step 4.2). This was planned, and implementation confirmed it is needed.
  - axum's `nest("/api")` doesn't match `/api/`. Without the route, `/api/` reached the frontend: 200 `index.html` with a frontend, 503 without one, 405 for `POST`.
  - `create_router` routes `/api/` to `api_not_found` for every method.

### Testing notes

- **`ArmedSignal`** (Step 5.1).
  - The first version of the early-signal regression test sent the signal by running `kill` as a new process. That takes longer than the race window, so the test still passed with the race reintroduced.
  - `ArmedSignal` starts `sh` before the server, blocked in `read`. Writing the server's pid to it makes the shell's built-in `kill` fire immediately.
  - With lazy registration reintroduced, the test now fails on its first attempt.
- **Targeted retry in `explicit_port_is_used`** (Step 5.1).
  - `unused_port()` releases the port before the server binds it, so a concurrent process can take it in between. This happened about once in a hundred runs with eight test binaries running in parallel.
  - The test retries with a new port, up to five times, only when the server exits with code 2 and reports "Address already in use". Any other failure fails the test immediately.

## 8. Follow-up: frontend build and packaging

This was a separate, later task. The plan above and the §1 snapshot are unchanged. The current recipes and rules are in `CLAUDE.md`, under *Build and packaging*.

Status of §5's follow-up tasks:

| Follow-up | Status |
|---|---|
| A frontend build recipe | **Done.** `just build-frontend` (`pnpm run build` → `staging/`). `just dev-frontend` runs the Vite dev server. |
| `emptyOutDir: true` | **Done.** `staging/` is outside the Vite root, so without it old hashed assets built up and were packaged. |
| Packaging `staging/` into `bin/<platform>/frontend/` | **Done**, through an editor-neutral distribution. See below. |
| Gitignoring `staging/` | **Done.** It is listed in `.gitignore`. |
| Vite `base: '/'` | Open. Step 5.2's deep-link asset limitation still applies. |
| `server.proxy` for `/api` in the Vite dev server | Open. Needed once endpoints exist. |
| The extension spawning `config-server` | Open. The extension ships the frontend but doesn't start the server yet. |

Build flow:

```text
just install-extension → package-vscode → build-vscode → dist → build-frontend   (pnpm: depend-frontend → staging/)
                                                             └→ build-release    (cargo build --release)
```

- `just dist` runs `scripts/assemble-dist.sh`, which assembles `target/dist/<platform>/{depend, frontend/}`. That is the layout `resolve_frontend_dir` looks for in release builds (`<executable dir>/frontend/`). It is not specific to VS Code: other distribution channels should consume `target/dist/<platform>/` the same way.
- `just build-vscode` depends on `dist`. `scripts/package-vscode.sh` copies `target/dist/<platform>/` into `depend-vscode/bin/<platform>/`, and the extension bundle and `vsce package` work as before. The extension's binary path is unchanged.
- Neither script runs a build. Both check their inputs first and build their output in a temporary sibling before swapping it in.
- Builds are native only and `linux-x64` is the only supported platform. Both scripts reject any other platform argument before building a path from it, and `assemble-dist.sh` also checks the host.
- This replaces Step 5.2's manual packaged-layout check (3): `just dist`, then run `target/dist/linux-x64/depend config-server --verbose` from a directory outside the repository. The log names `…/target/dist/linux-x64/frontend`. Release builds have no `staging/` fallback, so this confirms the sibling lookup.

## 9. Follow-up: entry points

The server has two commands. They take the same flags (`--root`, `--port`, `--verbose`) and run the same server:

| Command | Behaviour |
|---|---|
| `depend config-server` | Starts the server without opening a browser. |
| `depend config` | Starts the same server and opens its URL in the default browser. |

- **One startup path.** Both commands call `serve_config_server(port, open_browser)`, with `false` for `config-server` and `true` for `config`. Binding and port selection, signal registration, the readiness line, router and frontend lookup, graceful shutdown and exit codes are identical. The flag is the only difference. There is no separate start/wait API and no server handle type.
- **`config-server` is the integration entry point.** It never opens a browser, so background callers such as the VS Code extension must use it. They read the readiness line from stdout and open or embed the URL themselves.
- **`config` is the interactive entry point**, for a person running it in a terminal.
  - Order: bind, register the signal handlers, print and flush the readiness line, open the browser, serve. The readiness line has the same wording for both commands.
  - `config_server/launch_browser.rs` runs `xdg-open <url>` with stdin, stdout and stderr set to null, so browser output can't break the one-line stdout contract.
  - The launcher runs in its own process group, so Ctrl+C stops only `depend`. It is never awaited on the serving path.
  - Only Linux is supported. On other targets `config` logs that it can't open a browser.
- **Browser failures never affect the server.** If the launcher can't be spawned or exits non-zero, the error `could not open a browser: …. Open <url> manually.` is logged at error level, so it is visible without `--verbose`. The server keeps running and exits `0` on a graceful shutdown.
- **Tests** (`tests/config_server.rs`, Linux only) replace `PATH` with a directory holding a fake `xdg-open` that records its argument, so no real browser opens. They cover these cases:
  - `config` opens the announced URL, and stdout still has only the readiness line.
  - `config-server` never runs the launcher.
  - A launcher that exits non-zero, and a missing launcher, both log the manual-open error while the server keeps serving and still exits `0`.
