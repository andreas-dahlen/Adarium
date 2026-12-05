# Guide: `GET /api/config`, and the road to editing `depend.json`

This guide walks you through adding the next config-server endpoint, `GET /api/config`, from the Rust handler to the frontend client. It ends with a roadmap for what comes after: the steps between "the frontend can read `depend.json`" and "the frontend can edit it".

It assumes you've read [`config-server-guide.md`](config-server-guide.md) §2 (the files) and §5.0 (the rules for every endpoint). It doesn't repeat them.

> **Verified.** Every code block in Part A was applied to a copy of the current source, compiled and tested: 7 new unit tests, 1 new integration test, all existing tests passing, `clippy` and `fmt` clean. The frontend client was type-checked with the frontend's strict `tsconfig` settings. If something doesn't compile for you, the source has moved on since; the shapes below still apply.

---

## Why this endpoint next

- **Every editing feature starts by reading the config.** The frontend can't show namespaces or rules to edit without it.
- **It's already specified.** [`config-server-api.md`](config-server-api.md) §4.3 defines the response, and §3 has the TypeScript types. The endpoint table lists it as *Planned*.
- **It's read-only**, so it doesn't need the auth that every writing endpoint does (Part B).
- **It's small.** It reuses nearly everything `GET /api/analysis` already does. The only real work is moving those shared pieces somewhere both handlers can use them.

## What you'll have at the end

| File | Change |
|---|---|
| `src/api/api_error.rs` | gains `bad_request`, `not_found`, `internal_error` |
| `src/api/project_failure.rs` | **new**: `ApiProjectFailure`, shared by every per-project endpoint |
| `src/api/project_query.rs` | **new**: the `?project=<id>` parameter and finding its project |
| `src/api/get_analysis/get_analysis.rs` | uses the shared pieces (no behaviour change) |
| `src/api/get_projects.rs` | uses the shared `internal_error` |
| `src/api/get_config.rs` | **new**: the handler and its unit tests |
| `src/api/api.rs`, `src/api/api_router.rs` | declare and register it |
| `tests/config_server.rs` | one integration test |
| `depend-frontend/src/api/getConfig.ts` | **new**: the frontend client |
| `docs/config-server-api.md`, `CLAUDE.md`, `docs/config-server-guide.md` | mark it implemented |

---

# Part A: `GET /api/config`, step by step

## Step 0: Know what you're building

`GET /api/config?project=<id>` returns one project's `depend.json`, exactly as the backend parses it. These are real responses from the finished endpoint:

```text
GET /api/config?project=.                → 200
{"status":"ok","projectId":".","config":{"specifierPolicy":"explicit","folders":[{"namespace":"ui","patterns":["src/ui/**"]}],"files":[],"rules":[{"namespaces":["ui"],"allowImports":["db"]}]}}

GET /api/config?project=packages%2Fcore  → 200   (its depend.json contains "nope")
{"status":"failed","projectId":"packages/core","error":"expected ident at line 1 column 2"}

GET /api/config?project=missing          → 404
{"error":"unknown project"}

GET /api/config                          → 400
{"error":"the `project` query parameter is missing or empty"}
```

Things to notice:

- **An invalid `depend.json` is a `200`, not an error.** It's a *state of the project* (contract §1, *Project failures*), exactly like a failed analysis. The frontend shows it; it doesn't treat it as a broken request.
- **`specifierPolicy` is left out when it's `any`.** You don't write any code for this: `config::DependConfig` already has `skip_serializing_if = "SpecifierPolicy::is_any"`.
- **The config keeps `depend.json`'s own spelling** (`allowImports`, `specifierPolicy`). `DependConfig` already serialises that way, so the handler embeds it directly instead of copying it into an `Api…` type.
  - The trade-off: renaming a serde field on `DependConfig` changes this response as well. That's fine here, because the `depend.json` format is a contract in its own right.

## Step 1: Share what `/api/analysis` already has

`get_config` needs four things that are currently private to `api/get_analysis/get_analysis.rs`:

1. the error helpers (`bad_request`, `not_found`, `internal_error`);
2. `ApiProjectFailure`;
3. parsing the `project` query parameter;
4. "discover the projects, find the one with this id, or 404".

Copying them would create a second copy of each (CLAUDE.md: *exactly one owner per responsibility*). So first you move them out, and `get_analysis` uses the moved versions. **Nothing visible changes in this step**, and the existing tests prove it.

### 1a. Error helpers → `api/api_error.rs`

Add these below `ApiFailure`:

```rust
/// `400`: the request itself is malformed.
pub(super) fn bad_request(message: &str) -> ApiFailure {
    (StatusCode::BAD_REQUEST, Json(ApiError::new(message)))
}

/// `404`: the request names something that doesn't exist.
pub(super) fn not_found(message: &str) -> ApiFailure {
    (StatusCode::NOT_FOUND, Json(ApiError::new(message)))
}

/// `500`: the server failed. Logged, because the client can't fix it.
pub(super) fn internal_error(message: String) -> ApiFailure {
    log::error!("API request failed: {message}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ApiError::new(message)),
    )
}
```

Then delete the `// Error responses.` section at the bottom of `get_analysis.rs`, and the `internal_error` at the bottom of `get_projects.rs`.

> **Why the log line changes:** the old copies logged `GET /api/analysis failed: …` and `GET /api/projects failed: …`. A shared helper doesn't know its endpoint. Log text isn't a contract, so `API request failed: …` is fine. This also removes a duplicate that `docs/audit.md` §5 lists.

### 1b. `ApiProjectFailure` → new `api/project_failure.rs`

```rust
use serde::Serialize;

/// A project whose `depend.json` is invalid, or whose analysis failed. It is
/// a state of the project, not a failed request, so it is sent as `200`
/// (`docs/config-server-api.md` §1, *Project failures*). The `status` tag
/// comes from the result enum that wraps it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiProjectFailure {
    project_id: String,
    error: String,
}

impl ApiProjectFailure {
    pub(super) fn new(project_id: String, error: impl ToString) -> Self {
        Self {
            project_id,
            error: error.to_string(),
        }
    }
}
```

Delete the struct from `get_analysis.rs`.

> **Why `new` and not public fields:** the fields stay private, so the struct can only be built in one way. `error: impl ToString` takes the `Box<dyn Error>` from analysis or config loading as it is, so callers don't write `.to_string()`.

### 1c. The `project` parameter → new `api/project_query.rs`

```rust
//! The `?project=<id>` parameter that every per-project endpoint takes, and
//! finding the project it names.

use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use serde::Deserialize;

use super::api_error::{ApiFailure, bad_request, internal_error, not_found};
use super::api_router::ApiState;
use super::project_id::find_project;
use crate::project::{DiscoveredProject, discover_projects};

/// The query string of a per-project endpoint: `?project=<id>`.
#[derive(Deserialize)]
pub(super) struct ApiProjectQuery {
    project: Option<String>,
}

/// The project id a request names. A missing, empty or malformed query is a
/// JSON `400`. Handlers take the query as `Result<Query<…>, QueryRejection>`
/// so that a malformed one reaches this function instead of producing
/// axum's plain-text `400`.
pub(super) fn project_id_from(
    query: Result<Query<ApiProjectQuery>, QueryRejection>,
) -> Result<String, ApiFailure> {
    match query {
        Ok(Query(ApiProjectQuery { project: Some(id) })) if !id.is_empty() => Ok(id),
        _ => Err(bad_request(
            "the `project` query parameter is missing or empty",
        )),
    }
}

/// The discovered project whose id is exactly `project_id`: `500` if
/// discovery fails, `404` if no project has that id. The id is only compared,
/// never joined onto a path.
///
/// Discovery walks the filesystem: call this inside `spawn_blocking`.
pub(super) fn find_requested_project(
    state: &ApiState,
    project_id: &str,
) -> Result<DiscoveredProject, ApiFailure> {
    let exclusions: Vec<&str> = state.exclusions.iter().map(String::as_str).collect();

    let projects = discover_projects(&state.root, &exclusions)
        .map_err(|error| internal_error(error.to_string()))?;

    find_project(&state.root, &projects, project_id)
        .cloned()
        .ok_or_else(|| not_found("unknown project"))
}
```

`ApiProjectQuery` replaces `get_analysis`'s `ApiAnalysisQuery`; delete that one.

> **Why `Result<Query<…>, QueryRejection>`:** if a handler takes a plain `Query<…>`, axum rejects a malformed query string itself, with a plain-text `400`. The contract says every error is JSON. Taking the `Result` hands the rejection to `project_id_from`, which turns it into the JSON `400`.
>
> **Why `.cloned()`:** `find_project` returns a reference into `projects`, a local `Vec` that is dropped when the function returns. Cloning one `DiscoveredProject` (a few paths) is cheap.

### 1d. Declare the new files in `api/api.rs`

```rust
mod project_failure;
mod project_id;
mod project_query;
```

### 1e. Use them in `get_analysis.rs`

The handler and `analysis_result` get shorter:

```rust
pub(super) async fn get_analysis(
    State(state): State<Arc<ApiState>>,
    query: Result<Query<ApiProjectQuery>, QueryRejection>,
) -> Result<Json<ApiAnalysisResult>, ApiFailure> {
    let project_id = project_id_from(query)?;

    // … spawn_blocking stays exactly as it is …
}

fn analysis_result(state: &ApiState, project_id: String) -> Result<ApiAnalysisResult, ApiFailure> {
    let project = find_requested_project(state, &project_id)?;

    let exclusions: Vec<&str> = state.exclusions.iter().map(String::as_str).collect();

    match analyze_project_report(&project.root, &exclusions, &project.nested_roots) {
        Ok(report) => Ok(ApiAnalysisResult::Ok(build_analysis(
            &project, project_id, &report,
        ))),
        Err(error) => {
            log::warn!("analysis of project {project_id} failed: {error}");
            Ok(ApiAnalysisResult::Failed(ApiProjectFailure::new(
                project_id, error,
            )))
        }
    }
}
```

Note `&project`: `project` is now owned, and `build_analysis` takes a reference.

Fix the imports, and let the compiler tell you what's unused. They end up as:

```rust
use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use serde::Serialize;

use super::api_error::{ApiFailure, internal_error};
use super::api_router::ApiState;
use super::project_failure::ApiProjectFailure;
use super::project_id::{path_to_id, project_name};
use super::project_query::{ApiProjectQuery, find_requested_project, project_id_from};
use crate::project::{DiscoveredProject, ProjectReport, analyze_project_report};
```

In `get_projects.rs`, replace `use crate::api::api_error::{ApiError, ApiFailure};` with `use super::api_error::{ApiFailure, internal_error};`, and drop the now-unused `use axum::http::StatusCode;`.

### 1f. Check

```bash
cargo test
```

All existing tests must pass **without changing any test**. They cover the 400, 404 and failed-project cases of `/api/analysis`, so they prove the move changed nothing.

## Step 2: Write the handler, `api/get_config.rs`

```rust
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use serde::Serialize;

use super::api_error::{ApiFailure, internal_error};
use super::api_router::ApiState;
use super::project_failure::ApiProjectFailure;
use super::project_query::{ApiProjectQuery, find_requested_project, project_id_from};
use crate::config::{DependConfig, load_depend_config};

// Response types: `docs/config-server-api.md` §3 (`ConfigResult`).

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub(super) enum ApiConfigResult {
    Ok(ApiProjectConfig),
    Failed(ApiProjectFailure),
}

/// `config` is `depend.json` exactly as the backend parses it. `DependConfig`
/// already serialises with `depend.json`'s own spelling, so it is embedded
/// as it is: renaming one of its serde fields changes this response too.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiProjectConfig {
    project_id: String,
    config: DependConfig,
}

/// `GET /api/config?project=<id>`: one project's `depend.json`
/// (`docs/config-server-api.md` §4.3).
pub(super) async fn get_config(
    State(state): State<Arc<ApiState>>,
    query: Result<Query<ApiProjectQuery>, QueryRejection>,
) -> Result<Json<ApiConfigResult>, ApiFailure> {
    let project_id = project_id_from(query)?;

    // Discovery walks the filesystem and loading reads a file, so both stay
    // off the async runtime. A panic in the task is a 500.
    let result = tokio::task::spawn_blocking(move || config_result(&state, project_id))
        .await
        .map_err(|error| internal_error(error.to_string()))??;

    Ok(Json(result))
}

/// Discovery failure → 500, unknown id → 404. A `depend.json` that can't be
/// read or parsed is a state of the project: `Ok(Failed)`.
fn config_result(state: &ApiState, project_id: String) -> Result<ApiConfigResult, ApiFailure> {
    let project = find_requested_project(state, &project_id)?;

    match load_depend_config(&project.root) {
        Ok(config) => Ok(ApiConfigResult::Ok(ApiProjectConfig { project_id, config })),
        Err(error) => {
            log::warn!("loading the config of project {project_id} failed: {error}");
            Ok(ApiConfigResult::Failed(ApiProjectFailure::new(
                project_id, error,
            )))
        }
    }
}
```

How it reads, top to bottom:

- **`ApiConfigResult`.** `tag = "status"` makes serde write the variant name into the object as `"status"`: `Ok(…)` becomes `{"status":"ok", …the struct's fields…}`. It's the same trick `ApiAnalysisResult` uses, and it gives the frontend one field to branch on.
- **`project_id_from(query)?`** is the 400. It runs before any filesystem work.
- **`spawn_blocking`** moves discovery and the file read off the async runtime.
- **`??`** unwraps two layers:
  - The first `?` is the task: did `config_result` panic? If so, that's a 500.
  - The second `?` is `config_result`'s own `Result`: a 404 or a discovery 500.
- **`config_result`** is a plain, synchronous function. That keeps the logic testable and the async part to three lines.
- **`load_depend_config(&project.root)`.**
  - `project.root` comes from discovery, never from the client, so nothing the client sends is ever joined onto a path.
  - Its error (invalid JSON, or a missing file in a race with someone deleting it) becomes `Failed`.

## Step 3: Register it

`api/api.rs`:

```rust
mod get_analysis;
mod get_config; // new
mod get_projects;
```

`api/api_router.rs`:

```rust
use super::get_analysis::get_analysis;
use super::get_config::get_config; // new
use super::get_projects::get_projects;

// in api_router():
    Router::new()
        .route("/projects", get(get_projects))
        .route("/analysis", get(get_analysis))
        .route("/config", get(get_config)) // new
        .fallback(api_not_found)
        .with_state(state)
```

- The route is relative to the nest point, so `"/config"` serves `/api/config`.
- axum's `get` also answers `HEAD`, which the contract requires.
- No existing test uses `/api/config` as its example of an *unknown* path, so none needs changing. (That did happen once with `/api/projects`.)

## Step 4: Unit tests, in `get_config.rs`

Add this at the bottom of `get_config.rs`. The helpers work like the ones in `get_analysis.rs`'s tests: each test writes `depend.json` files into a temp directory and sends a real request through `api_router`.

```rust
#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::{Value, json};

    use super::*;
    use crate::api::api_router::api_router;
    use crate::config::CONFIG_FILE_NAME;
    use crate::test_http::{TestResponse, request};

    fn write_config(root: &Path, dir: &str, contents: &str) {
        let dir = root.join(dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(CONFIG_FILE_NAME), contents).unwrap();
    }

    async fn get(root: &Path, query: &str) -> TestResponse {
        let state = Arc::new(ApiState {
            root: root.to_path_buf(),
            exclusions: Vec::new(),
        });

        request(api_router(state), "GET", &format!("/config{query}")).await
    }

    fn json_body(response: &TestResponse, status: u16) -> Value {
        assert_eq!(response.status, status, "{}", response.body);
        assert_eq!(response.header("content-type"), Some("application/json"));
        serde_json::from_str(&response.body).unwrap()
    }

    #[tokio::test]
    async fn returns_the_config_without_a_default_policy() {
        let temp = tempfile::tempdir().unwrap();
        write_config(
            temp.path(),
            ".",
            r#"{
                "folders": [{ "namespace": "ui", "patterns": ["src/ui/**"] }],
                "rules": [{ "namespaces": ["ui"], "allowImports": ["db"] }]
            }"#,
        );

        let body = json_body(&get(temp.path(), "?project=.").await, 200);

        assert_eq!(
            body,
            json!({
                "status": "ok",
                "projectId": ".",
                "config": {
                    "folders": [{ "namespace": "ui", "patterns": ["src/ui/**"] }],
                    "files": [],
                    "rules": [{ "namespaces": ["ui"], "allowImports": ["db"] }]
                }
            })
        );
    }

    #[tokio::test]
    async fn returns_a_non_default_policy() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", r#"{ "specifierPolicy": "explicit" }"#);

        let body = json_body(&get(temp.path(), "?project=.").await, 200);

        assert_eq!(body["config"]["specifierPolicy"], "explicit");
    }

    #[tokio::test]
    async fn returns_the_config_of_a_nested_project() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");
        write_config(
            temp.path(),
            "packages/a",
            r#"{ "specifierPolicy": "source" }"#,
        );

        let body = json_body(&get(temp.path(), "?project=packages%2Fa").await, 200);

        assert_eq!(body["projectId"], "packages/a");
        assert_eq!(body["config"]["specifierPolicy"], "source");
    }

    #[tokio::test]
    async fn an_invalid_config_is_a_failed_project() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "not json");

        let body = json_body(&get(temp.path(), "?project=.").await, 200);

        assert_eq!(body["status"], "failed");
        assert_eq!(body["projectId"], ".");
        assert!(body["error"].is_string());
    }

    #[tokio::test]
    async fn a_missing_or_empty_project_is_a_json_400() {
        let temp = tempfile::tempdir().unwrap();

        for query in ["", "?project=", "?other=1"] {
            let body = json_body(&get(temp.path(), query).await, 400);
            assert!(body["error"].is_string(), "{query}");
        }
    }

    #[tokio::test]
    async fn an_unknown_project_is_a_json_404() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");

        for query in ["?project=nope", "?project=..", "?project=%2Fetc"] {
            let body = json_body(&get(temp.path(), query).await, 404);
            assert_eq!(body, json!({ "error": "unknown project" }), "{query}");
        }
    }

    #[tokio::test]
    async fn other_methods_are_not_allowed() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(ApiState {
            root: temp.path().to_path_buf(),
            exclusions: Vec::new(),
        });

        let response = request(api_router(state), "POST", "/config?project=.").await;

        assert_eq!(response.status, 405);
    }
}
```

What each test pins down:

| Test | Contract point |
|---|---|
| `returns_the_config_without_a_default_policy` | The whole response shape, including `specifierPolicy` being **absent**, not `"any"` and not `null`. |
| `returns_a_non_default_policy` | A non-default policy is included. |
| `returns_the_config_of_a_nested_project` | Ids work for nested projects, URL-encoded (`%2F` is `/`). |
| `an_invalid_config_is_a_failed_project` | An invalid file is `200` + `status: "failed"`, not an error status. |
| `a_missing_or_empty_project_is_a_json_400` | Bad queries are JSON `400`s, not axum's plain text. |
| `an_unknown_project_is_a_json_404` | `..` and `/etc` match nothing: ids are compared, never used as paths. |
| `other_methods_are_not_allowed` | `405` for the wrong method. It's axum's plain-text one; the contract allows that for now. |

## Step 5: An integration test, in `tests/config_server.rs`

Unit tests call the router directly. This test runs the real binary, so it proves that `--root` reaches the endpoint. Put it right after `analyses_a_project_under_the_root`, which it copies:

```rust
/// `--root` reaches the config endpoint, which reads `depend.json` from disk
/// on each request.
#[tokio::test]
async fn returns_the_config_of_a_project_under_the_root() {
    let mut server = ServerProcess::spawn(&[]);
    let address = server.read_address().await;

    let unknown = http(address, "GET", "/api/config?project=.").await;
    assert_eq!(unknown.status, 404);
    assert_eq!(unknown.header("content-type"), Some("application/json"));

    std::fs::write(
        server.root().join("depend.json"),
        r#"{ "specifierPolicy": "explicit" }"#,
    )
    .unwrap();

    let config = http(address, "GET", "/api/config?project=.").await;
    assert_eq!(config.status, 200);
    assert_eq!(config.header("content-type"), Some("application/json"));

    let body: serde_json::Value = serde_json::from_str(&config.body).unwrap();
    assert_eq!(body["status"], "ok");
    assert_eq!(body["projectId"], ".");
    assert_eq!(body["config"]["specifierPolicy"], "explicit");
}
```

The first request is a 404 because the temp root has no `depend.json` yet. Writing the file makes `.` a project on the next request, because projects are discovered on every request.

## Step 6: Mark it implemented in the docs

The endpoint list is part of the `config-server` contract, so three docs change:

- **`docs/config-server-api.md`:** in the table at the top, `GET /api/config`: *Planned* → *Implemented*.
- **`CLAUDE.md`:** under *`depend config-server`* → *Routing* → *Endpoints*, add an entry after `GET /api/analysis`, in the same style:

  ```markdown
    - `GET /api/config?project=<id>` → the project's `depend.json` as the backend parses it (`docs/config-server-api.md` §4.3), via `config::load_depend_config`. `specifierPolicy` is omitted when it is `any`.
      - Same `project` handling as `/api/analysis`: missing or empty → JSON `400`, unknown → JSON `404`, discovery failure → JSON `500`.
      - A missing or invalid `depend.json` is `200` with `{"projectId":…,"status":"failed","error":…}`.
      - Other methods get axum's plain `405`.
  ```

  A few lines further down, the same section says the shared id helpers live in `api/project_id.rs`. Add that `api/project_query.rs` holds the `project` parameter handling, and `api/project_failure.rs` the failed-project response.
- **`docs/config-server-guide.md`:** §1 says there are two endpoints; make it three. In §2's file tree, add `get_config.rs`, `project_failure.rs` and `project_query.rs`.

## Step 7: The frontend client, `depend-frontend/src/api/getConfig.ts`

This mirrors `getProjects.ts`. The types are copied from the contract (§3), with comments:

```ts
/** One namespace declaration: `{ "namespace": "ui", "patterns": ["src/ui/**"] }`. */
export interface NamespacePattern {
  namespace: string
  patterns: string[]
}

/** The namespaces in `namespaces` may import the namespaces in `allowImports`. */
export interface NamespaceRule {
  namespaces: string[]
  allowImports: string[]
}

/** A project's `depend.json`, spelled as the file spells it. */
export interface DependConfig {
  /** Absent means `'any'`. */
  specifierPolicy?: 'any' | 'explicit' | 'source'
  folders: NamespacePattern[]
  files: NamespacePattern[]
  rules: NamespaceRule[]
}

export interface ProjectConfig {
  projectId: string
  status: 'ok'
  config: DependConfig
}

/** The project's `depend.json` can't be read or parsed. A state, not an error. */
export interface ProjectFailure {
  projectId: string
  status: 'failed'
  error: string
}

export type ConfigResult = ProjectConfig | ProjectFailure

/** The JSON body of every API error response. */
interface ApiError {
  error: string
}

/**
`GET /api/config?project=<id>`: the project's `depend.json`.

An invalid `depend.json` resolves to a `ProjectFailure` (check `status`).
Rejects with the server's `{"error": …}` message on a non-2xx status, for
example `404` for an unknown project id.
*/
export async function getConfig(projectId: string): Promise<ConfigResult> {
  const response = await fetch(
    `/api/config?project=${encodeURIComponent(projectId)}`,
    { headers: { Accept: 'application/json' } },
  )

  if (!response.ok) {
    throw new Error(await errorMessage(response))
  }

  return (await response.json()) as ConfigResult
}

async function errorMessage(response: Response): Promise<string> {
  try {
    const body = (await response.json()) as ApiError
    return `GET /api/config failed (${response.status}): ${body.error}`
  } catch {
    // Not JSON: e.g. the Vite dev server answering without an /api proxy.
    return `GET /api/config failed (${response.status} ${response.statusText})`
  }
}
```

Using it: `status` narrows the union, so TypeScript knows `config` exists only on the `ok` branch:

```ts
const result = await getConfig(projectId)
if (result.status === 'failed') {
  // show result.error: the project's depend.json is broken
} else {
  // result.config.specifierPolicy ?? 'any'
}
```

Notes:

- **`encodeURIComponent` is required.** Ids contain `/` (`packages/core`), and the contract sends them encoded (`packages%2Fcore`).
- **`ProjectFailure` resolves, it doesn't reject.** Only real request errors (400, 404, 500, or no server) throw. A broken `depend.json` is something the UI shows, not an exception.
- **`errorMessage` is now in two files**, `getProjects.ts` and `getConfig.ts`. When you write a third client, move it to a shared `src/api/errorMessage.ts` that takes the request label (`'GET /api/config'`) as a parameter.
- The contract (§3) calls these types `DependConfig`, `ConfigResult`, and so on. Keeping the frontend names identical to the contract makes the two easy to compare. The backend's `Api` prefix is a Rust-side naming rule only.

Check it from `depend-frontend/`:

```bash
pnpm run type
```

## Step 8: Try it, and check everything

```bash
cargo test
cargo clippy --all-targets
cargo fmt --check

cargo run -- config-server --root /path/to/a/project --verbose
# in another terminal, with the port from the readiness line:
curl -s 'http://127.0.0.1:<port>/api/projects'
curl -s 'http://127.0.0.1:<port>/api/config?project=.'
curl -s 'http://127.0.0.1:<port>/api/config?project=packages%2Fcore'
```

Then the checklist from `config-server-guide.md` §5.6:

- [ ] The logic lives in `config/` (`load_depend_config`); the handler only adapts it.
- [ ] No client-supplied path reaches the filesystem (the id is only compared).
- [ ] Filesystem work runs in `spawn_blocking`.
- [ ] Errors are `{"error": "..."}` with 400 / 404 / 500.
- [ ] It's read-only.
- [ ] It has unit tests via `test_http::request` and an integration test.
- [ ] Nothing is printed to stdout.
- [ ] `CLAUDE.md`'s *Routing* section lists the endpoint.

---

# Part B: the road to editing `depend.json`

Part A gives the frontend a way to *read* the config. Editing needs four more things, in this order. This part is a map, not a walkthrough: it says what each step is, which decisions it needs before any code is written, and where the code goes.

## B0. How editing works (already decided in the contract)

[`config-server-api.md`](config-server-api.md) §5 already fixes the model:

- **The frontend sends intent; the backend does the work.** A request says "set the specifier policy of project `.` to `explicit`" or "delete namespace `ui`". It does **not** send a rewritten `depend.json`. The backend loads the file, applies the change with its own domain functions, validates the result and writes it.
  - The frontend can still do a lot on its own: decide what to show, preview a change, validate input as the user types. But it doesn't produce the file. If you'd rather have the frontend send whole configs, that's a change to the contract, and worth deciding deliberately: it moves validation to the client and makes concurrent edits harder to detect.
- **Mutations don't return data.** Success is `204 No Content`. The frontend then re-fetches what it shows:
  - `GET /api/config` after any config change;
  - `GET /api/analysis` too, when the change affects analysis (namespaces, patterns, rules, the specifier policy).

  That re-fetch is the reanalysis. The backend analyses on every request anyway, so the result is fresh without extra work.
- **Methods:**
  - `PUT` replaces a value; `PATCH` changes part of one.
  - `DELETE` removes something.
  - `POST` creates something, or is an operation that isn't a change to one resource.
- **Extra error statuses:**
  - `401`/`403` for auth;
  - `409` when the target changed on disk in the meantime;
  - `422` when the request is valid but the result would be an invalid config.

**Decided: operations only, no whole-config save.** Sending the whole parsed config back was considered for the planned form view and not adopted. The reasons are in the contract, §5 *Why operations, not whole files*. In short: the planned tree view's gestures are single operations, their meaning belongs in the backend, and a whole-file save would overwrite edits made elsewhere. A form that saves several changes at once is planned as a batch of the same operations, not as a second write model. The questions the contract lists as open (identity and order, which file paths a request may name, unknown keys) are still open.

## B1. Auth: a per-launch token and a `Host` check

**Nothing may write until this exists.** Any web page you visit can send requests to `127.0.0.1`. Without a secret, a malicious page could rewrite your `depend.json`. The design is in `docs/implementation/config-server.md` §5:

- The server generates a random token at startup.
- The token reaches the frontend in the URL *fragment* (`http://127.0.0.1:<port>/#token=…`). Browsers never send the fragment to a server, and it doesn't end up in logs.
- The frontend sends the token on API requests as `Authorization: Bearer …`.
- A middleware on `api_router` (only, not on the frontend routes) rejects requests without the right token. It also rejects requests whose `Host` header isn't `127.0.0.1:<port>` or `localhost:<port>`, which blocks DNS-rebinding attacks.
- The server sends no CORS headers.

**Decisions to make first:**

| Question | Why it matters |
|---|---|
| How to generate the token: a new `getrandom` dependency, or reading `/dev/urandom`? | A new dependency needs a reason (CLAUDE.md, rule 4). `/dev/urandom` is Unix-only, which is fine while only `linux-x64` is supported. |
| Does the readiness line change to include `#token=…`? | **That line is a contract.** CLAUDE.md fixes its wording, the extension will parse it, and `depend config` opens it in the browser. |
| Do `GET`s need the token too, or only writes? | Read-only endpoints leak your project structure to any page that can guess the port. Checking every `/api` request is simpler and safer. |
| How does the Vite dev server (`just dev-frontend`) get the token? | Its page isn't served by `config-server`, so it never sees the fragment. One option is a `--token` flag or environment variable for development. |

**What changes:**

- `serve_config_server` generates the token, puts it in `ApiState`, and adds it to the URL.
- A new `api/require_token.rs` holds the middleware, using `axum::middleware::from_fn_with_state`. `api_router` adds it with `route_layer`.
- `test_http::request` can only send a method and a path today. It needs headers, at least `Authorization` and `Host`, and a body for B3.
- `depend-frontend` reads the token from `location.hash` once, then sends it on every request.

This is the part with the most ways to go subtly wrong, so it's worth doing with a second pair of eyes, the way the server itself was done.

## B2. An overwrite writer in `config/`

`config::write_depend_config` refuses to overwrite an existing file (`create_new`). That's deliberate: `depend init` must never clobber a config. Editing needs a second writer:

- **`config::replace_depend_config(root, config)`**: serialise first, write to a temporary file next to `depend.json` (for example `depend.json.tmp`), then `std::fs::rename` it over the original.
  - A rename within one directory is atomic, so a crash or a full disk can never leave a half-written `depend.json`.
  - `tempfile` is only a dev-dependency, but nothing beyond `std` is needed.
- Keep `write_depend_config` as it is.

**Decisions to make first:**

- **Formatting.** The file is rewritten from `DependConfig` through serde, so the user's formatting, key order and blank lines are replaced by `serde_json::to_string_pretty`'s. Is that acceptable?
- **Unknown keys are silently dropped.** `DependConfig` doesn't have `#[serde(deny_unknown_fields)]`. A `depend.json` with an extra key (a typo like `"rule"`, or a future property) loads fine, but the first edit deletes that key. Options:
  - reject unknown keys at load time (stricter, and a behaviour change for the CLI too);
  - refuse to edit a config that has unknown keys (`422`);
  - accept the loss.
  - edit the file as a generic `serde_json::Value` instead of `DependConfig`. Unknown keys survive, but key order doesn't: `serde_json` keeps it only with its `preserve_order` feature, which isn't enabled, and enabling it is a dependency change (CLAUDE.md, rule 4).

  This question applies to every write, not only the first mutation. It is still open.
- **Concurrent edits.** If you edit `depend.json` in your editor while the UI writes it, the last write wins. The contract reserves `409` for this. A cheap first version: the frontend sends back something it got from `GET /api/config` (for example a hash of the file), and the backend compares it before writing. This can come later, but decide whether the first mutation needs it.
- **What "valid" means, and who checks it.** Today, loading (`config/`) checks only the JSON shape. Glob patterns are compiled only during analysis (`namespaces/`), so a config with an invalid pattern loads fine and fails only when analysed. A `422` needs both checks without running a whole analysis. `config/` must not analyse and `namespaces/` must not read files, so the combined check would be a `project/` function. Not implemented.

## B3. The first mutation: set the specifier policy

```text
PUT /api/config/specifier-policy?project=<id>
Content-Type: application/json

{ "policy": "explicit" }
```

**Why this one first:** it builds the entire write path with no domain questions. The pieces are auth, a JSON body, finding the project, load → change → atomic write, the status codes, and the frontend's re-fetch. The change itself is one field. Every later mutation reuses the same path and only adds its own domain logic.

**Where the code goes:**

| Piece | Location |
|---|---|
| The change: load → set `specifier_policy` → `replace_depend_config` | `config/set_specifier_policy.rs`, as `config::set_specifier_policy(root, policy)`. The handler only adapts it (architecture rule: handlers are adapters over `project/` and `config/`). |
| The handler | `api/put_specifier_policy.rs`, built like `get_config.rs`: `project_id_from`, `spawn_blocking`, `find_requested_project`. |
| The body | `Result<Json<ApiSpecifierPolicyBody>, JsonRejection>`, for the same reason as the query: a bad body must be a JSON `400`, not axum's plain-text `415`/`422`. `{ "policy": "bogus" }` fails to deserialise into `SpecifierPolicy`, so it's a `400` too. |
| The route | `.route("/config/specifier-policy", put(put_specifier_policy))` |

**Statuses:**

| Status | When |
|---|---|
| `204` | Written. |
| `400` | Missing or empty `project`, or a missing, non-JSON or unknown `policy`. |
| `401`/`403` | Auth (B1). |
| `404` | Unknown project. |
| `422` | The current `depend.json` is invalid, so it can't be loaded and changed. *To confirm:* the contract's wording for `422` is "the resulting config would be invalid", which is close but not the same. |
| `500` | Discovery or the write failed. |

**Tests to write:**

- `204`, and the file now contains `"specifierPolicy": "explicit"`.
- Setting `any` removes the key from the file.
- The rest of the config is unchanged after the write.
- Each `400` case.
- `404` for an unknown project.
- An invalid current file gives the status you decided on, and the file is left untouched.
- No token → `401`.

**Frontend:**

- `putSpecifierPolicy(projectId, policy)` in `src/api/`, sending the token from B1.
- After a `204`, re-fetch `getConfig` and the analysis.

## B4. After that: the mutations you actually want

Each of these reuses B1–B3 and only adds a domain function in `config/` (or in `namespaces/`, if it needs glob logic) plus a thin handler. Every one of them has a **domain question to settle before you write code**. Write the answer into `design.md`, because it becomes part of the config semantics:

| Operation | Likely shape | Decide first |
|---|---|---|
| Delete a namespace | `DELETE /api/namespace?project=…&name=ui` | Delete it from `folders`, `files` or both? What happens to rules that mention it: remove the name from each rule's `namespaces` and `allowImports`? And a rule left with no `namespaces`, or no `allowImports`, is it deleted? |
| Rename a namespace | `POST /api/namespace/rename` `{ "from": "ui", "to": "view" }` | Rename in every rule too. What if `to` already exists: merge, or `409`/`422`? |
| Add or remove a pattern | `POST` / `DELETE /api/namespace/pattern` | Validate the glob (`globset`) and reject an invalid one with `422`. What about a duplicate pattern? |
| Add a rule, or edit `allowImports` | `POST /api/rule`, `PATCH …` | Rules have no id. Is a rule identified by its index (fragile when the file changes), or by its `namespaces` list? Should referencing an undefined namespace be refused? `design.md` says such rules are disallowed, but nothing validates it yet; CLAUDE.md flags this. |

The planned tree view adds gestures that would map onto these operations. All of this is proposed; none of it is specified:

| Gesture | Possible operation | Open points |
|---|---|---|
| Put one file in a namespace | Add a pattern that matches only that file to a `files` declaration. `init` already builds such patterns, with `globset::escape`. | Which declaration, when the namespace has several (identity, below). Which file paths a request may name (contract §5, *Open questions*). |
| Allow an import by drawing a line | Add a namespace to a rule's `allowImports`. | How the rule is identified (identity, below). What happens when the source or the target file has no namespace. |
| Put a folder's contents in a namespace | Add a recursive pattern for the directory to a `folders` declaration. | The pattern's exact form depends on how directory paths should match patterns, which is undecided (CLAUDE.md, *Flagged*; `docs/audit.md` §6.1). |

**Identity and order.** A namespace name can appear in several declarations, and declaration order is part of the configuration's meaning: the last matching declaration wins. Every operation that adds, removes or moves a pattern or a declaration has to say which declaration it means and where a new one goes. This is still open (contract §5, *Open questions*). A form view should show declarations in their order, not merged by name, or it hides that meaning.

**Membership is not dependency participation.** A namespace membership says which namespace a path belongs to. Only files take part in dependencies and rule evaluation. Today only files have memberships. Whether folders should also get them is undecided (`docs/audit.md` §6.1). If they do, a folder's namespace says nothing about its files: each file's namespace comes only from its own path matching a pattern (`design.md`, *Pattern Matching*).

When a question touches the flagged points in CLAUDE.md (undefined namespaces in rules, a namespace appearing twice), settle the flag first. The editor would otherwise write configs whose meaning isn't defined.

## Known limitations

These are current behaviour. They don't block the write path, but anyone building the editor should know about them.

- **The LSP doesn't see configuration changes.** `depend lsp` loads each project's `depend.json` once, when it initialises (`lsp/lsp.rs`, `initialize`), and doesn't watch it. After any edit, from the web editor or by hand, VS Code's diagnostics stay stale until the language server restarts. The fix belongs in the LSP (watching `depend.json`), not in the API. It is not planned yet.
- **Every change means a full re-analysis.** In the planned flow, the frontend re-fetches `GET /api/analysis` after each change, and the backend analyses the whole project on every request. That's acceptable for now; measure it once the tree view exists.
