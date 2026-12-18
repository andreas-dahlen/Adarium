# depend

`depend` is a Rust linter for import dependencies and architectural direction in JavaScript and TypeScript projects. It reads each project's `depend.json`, sorts files into namespaces, and reports imports that the rules don't allow. It runs on the command line, in VS Code through a language server, and as a local web app served by `depend config-server`.

This README is a guide to that web app's API, for working on the frontend (`depend-frontend/`): what exists today, how to call it, and what is planned. The authoritative definition of every field, status and edge case is the API contract, [`docs/doc.config-server-api.md`](docs/doc.config-server-api.md). When this guide and the contract disagree, the contract wins. The rest of the documentation is listed in [`CLAUDE.md`](CLAUDE.md#documentation).

## The API at a glance

| Endpoint | What it returns | Status |
|---|---|---|
| [`GET /api/projects`](#get-apiprojects) | Every project under the server's directory | Implemented |
| [`GET /api/analysis?project=<id>`](#get-apianalysisprojectid) | One project's file tree, imports and diagnostics | Implemented |
| [`GET /api/config?project=<id>`](#get-apiconfigprojectid) | One project's `depend.json`, as the backend reads it | Implemented |
| [Changing `depend.json`](#not-yet-implemented-changing-dependjson) | Writes, such as setting a policy or deleting a namespace | Not yet implemented |

All three implemented endpoints are read-only, accept `GET` and `HEAD`, and read the current state from disk on every request, so a change to a `depend.json` shows up on the next request without restarting the server.

A typical frontend flow uses them in order: list the projects, let the user pick one, then load its analysis (to draw the tree) and its config (to show the declarations and rules).

## Running the API while developing

Run `just dev-api` and `just dev-frontend` side by side from the `depend` directory; how they fit together is described in [`docs/doc.architecture.md`, *Build and packaging*](docs/doc.architecture.md#build-and-packaging).

The frontend always calls relative paths such as `/api/projects`. In development Vite forwards them to the API; in production the same server serves both the frontend and the API, so the paths work unchanged.

## Things every call has in common

### Projects are named by id

A **project** is a directory that contains a `depend.json`. Its **id** is its path relative to the server's directory, with `/` separators. The server's directory is the nearest directory holding a `depend.json` at or above the one the server is started with: `depend config-server /work/repo/src` serves `/work/repo` if that has the nearest `depend.json`. Its own project, the root, is `"."`; every other project is nested in it.

```text
/work/repo                →  "."
/work/repo/packages/core  →  "packages/core"
```

You get ids from `GET /api/projects`, and you pass them back in the `project` query parameter, URL-encoded because ids contain `/`:

```ts
fetch(`/api/analysis?project=${encodeURIComponent(projectId)}`)   // ?project=packages%2Fcore
```

Treat ids as opaque strings that you compare and pass back, never as filesystem paths. The server only matches them exactly against the projects it finds, so an id it doesn't know is a `404`.

Ids are percent-encoded: a `%` in a name is written `%25`, and bytes that aren't valid UTF-8 are written `%XX`, so two different paths never share an id. You don't need to decode an id to compare it. To show something to the user, use its `name` field instead. Details: contract, [*Paths in ids*](docs/doc.config-server-api.md#paths-in-ids).

### Two kinds of failure

A request can fail in two different ways, and the frontend should treat them differently.

**The request failed:** a non-`2xx` status with a JSON body `{ "error": "…" }`. Branch on the status, and show `error` if you show anything.

| Status | When |
|---|---|
| `400` | The `project` parameter is missing, empty or malformed. |
| `404` | No project has that id, or no such `/api` endpoint. |
| `405` | A known endpoint called with another method than `GET`/`HEAD`. The `Allow` header says `GET,HEAD`. |
| `500` | The server itself failed, for example while looking for projects. |

**The request worked, and the result says how complete it is:** `200`, with a `status`. It is a state of the project, or of the list of projects, worth showing to the user, not an error to retry:

- `"ok"`: the result is complete;
- `"partial"`: a result was produced, but something couldn't be processed, such as a source file that couldn't be read. The response says what and why, and never presents the result as complete;
- `"failed"`: the result couldn't be produced, for example because `depend.json` is invalid. The response says why, as typed data.

```json
{
  "status": "failed",
  "projectId": "packages/core",
  "failure": { "kind": "invalid", "category": "syntax", "line": 1, "column": 2, "message": "expected ident" }
}
```

Which endpoint can return which outcome:

| Endpoint | `ok` | `partial` | `failed` |
|---|---|---|---|
| `GET /api/projects` | yes | discovery couldn't read some directories, so a project may be missing | no: that's a `500` |
| `GET /api/analysis` | yes | some source files or directories couldn't be read | the configuration can't be used, or the analysis couldn't run |
| `GET /api/config` | yes | no | the configuration can't be used |

A few rules hold everywhere:

- **Violations and warnings don't decide the outcome.** An analysis with violations can be `ok`. A configuration with warnings is `ok` too: its warnings come with it.
- **Unavailable is `null`, never `[]`.** `[]` always means "available, and empty".
- **Reasons are data, not sentences.** Each problem, warning and failure has a `kind` and the fields that kind needs; you word them yourself. Only three details come as a `message`, because they have no structured form: serde_json's explanation of invalid JSON, globset's explanation of an invalid pattern, and `analysis-error`.

Contract: [*Outcomes*](docs/doc.config-server-api.md#outcomes), with every kind of warning and failure.

So a client function rejects for request failures and resolves with the outcome otherwise, narrowing on `status`:

```ts
const response = await fetch(`/api/config?project=${encodeURIComponent(projectId)}`, {
  headers: { Accept: 'application/json' },
})
if (!response.ok) throw new Error(await errorMessage(response))   // 400, 404, 500
const result = (await response.json()) as ConfigResult             // ok | failed
if (result.status === 'failed') { /* show result.failure for this project */ }
```

### JSON conventions

Keys are `camelCase` and enumerated values are `kebab-case` (`"disallowed-import"`). A missing value is `null`, never an absent key, with one exception: `specifierPolicy` in a config is left out when it is `"any"`. Contract: [*JSON*](docs/doc.config-server-api.md#json).

## `GET /api/projects`

Lists every project under the server's directory, without analysing any of them. Use it to fill a project picker.

```json
{
  "status": "ok",
  "projects": [
    { "id": ".", "name": "repo", "parentId": null },
    { "id": "packages/a", "name": "a", "parentId": "." },
    { "id": "packages/a/inner", "name": "inner", "parentId": "packages/a" }
  ],
  "problems": []
}
```

- `parentId` is the id of the closest project that contains this one, or `null` at the top level. A parent always comes before its children, so you can build a nested list in one pass.
- `name` is the directory name, for display. It is not unique: use `id` as the key.
- The list is empty when there are no projects. The only error is `500`.
- **`partial` means a project may be missing.** When discovery couldn't read a directory, each such path is in `problems`, with a `cause` (`permission-denied`, `not-found` or `other`) and the `projectId` of the project it lies in, or `null` when it lies in none. That project's nested projects may be incomplete.

```json
{ "path": "packages/a/locked", "projectId": "packages/a", "cause": "permission-denied" }
```

Frontend client: `getProjects()` in `src/api/getProjects.ts`.

## `GET /api/analysis?project=<id>`

Analyses one project, exactly as `depend lint` does, and returns everything needed to draw it: a file tree, the imports between files, the problems found, and what the configuration permits. This is the main endpoint for a tree or graph view.

An `ok` or `partial` response has these lists:

| Field | What it holds |
|---|---|
| `nodes` | The file tree: folders, source files, and nested projects (shown collapsed) |
| `edges` | One entry per relative import statement: which file imports which |
| `scopeWarnings` | Imports that leave the project (outside its root, or into a nested project). These are not edges. |
| `fileMemberships` | Which namespaces each file is in, by `nodeId`. A file with no entry is in no namespace |
| `folderMemberships` | The namespace of each folder's own path, by `nodeId`. A label only: it says nothing about the files inside |
| `violations` | Imports the project's rules don't allow, each pointing at an edge |
| `specifierWarnings` | Imports written in a form the project's `specifierPolicy` rejects, each pointing at an edge |
| `allowedPairs` | What the project's rules permit: which namespace may import which, whether or not any import does |

The last five come from `depend.json`. In a `partial` response they may be `null`, meaning they couldn't be produced, never that there are none; today they are always present.

Every response, `failed` included, also reports each stage on its own:

| Field | `status: "ok"` | `status: "failed"` |
|---|---|---|
| `configuration` | `warnings`, such as a rule naming a namespace nothing declares | `failure`: why `depend.json` can't be used |
| `sourceTree` | `problems`: what couldn't be read, `[]` when nothing | `failure`: the project root couldn't be listed |
| `analysis` (`null` when it didn't run) | the rules were evaluated | `failure`: `analysis-error`, with a message |

A `partial` analysis has `sourceTree.problems`. Each has a `path` and a `kind`; `file-not-read`, `file-disappeared`, `file-not-utf8` and `missed-by-walk` name a file node that is in the tree without its imports, so show it as not analysed, not as a file that imports nothing. `directory-not-listed`, `listing-interrupted` and `entry-not-inspected` mean files below that path may be missing from the tree altogether. Contract: [*The stages' parts*](docs/doc.config-server-api.md#the-stages-parts).

### How the lists relate

The three relationships are kept apart, and that is the key to rendering the response:

- **The tree** is only `parentId` on each node. The root `"."` has `parentId: null`.
- **The imports** are only `edges`: `sourceId` → `targetId`. Both are node ids. `targetId` is `null` when the import didn't resolve, so there is nothing to draw a line to. It is never the same as `sourceId`: a file that imports itself has no edge for it.
- **The diagnostics** point at edges by `edgeId`. A `scopeWarning` carries its own `sourceId` and `targetId` instead, because it isn't an edge.
- **The memberships** are `fileMemberships` and `folderMemberships`, which point at nodes by `nodeId`.
- **The permissions** are `allowedPairs`: `{ "source": "app", "target": "ui" }` means files in `app` may import files in `ui`. They relate namespaces, not nodes, so they never point at nodes or edges. A namespace's files are the file nodes whose `fileMemberships` entry has that name in either slot.

So to show the problems on a file, collect the violations and specifier warnings whose edge has that file as `sourceId`, plus the scope warnings with that `sourceId`. A folder's problems are its descendants' problems; the frontend adds them up. One edge can have both a violation and a specifier warning.

Node ids are paths relative to the analysed project's root and stay the same across requests while the file isn't moved, so they work as keys for selection, expanded state and layout. Edge ids (`"e1"`, `"e2"`, …) are only valid within one response: don't store them.

### A small example

Take a project whose `depend.json` puts `src/main.ts` in the namespace `app` and the files below `src/ui` in `ui`, with one rule that lets `app` import `ui`. Its `src/main.ts` imports `./ui/view`, which is allowed, and `./missing`, which doesn't resolve. The response is:

```json
{
  "status": "ok",
  "projectId": ".",
  "configuration": { "status": "ok", "warnings": [] },
  "sourceTree": { "status": "ok", "problems": [] },
  "analysis": { "status": "ok" },
  "nodes": [
    { "kind": "folder", "id": ".", "name": "repo", "parentId": null },
    { "kind": "folder", "id": "src", "name": "src", "parentId": "." },
    { "kind": "folder", "id": "src/ui", "name": "ui", "parentId": "src" },
    { "kind": "file", "id": "src/ui/view.ts", "name": "view.ts", "parentId": "src/ui" },
    { "kind": "file", "id": "src/main.ts", "name": "main.ts", "parentId": "src" }
  ],
  "edges": [
    { "id": "e1", "sourceId": "src/main.ts", "targetId": "src/ui/view.ts", "specifier": "./ui/view",
      "location": { "start": { "line": 1, "column": 22 }, "end": { "line": 1, "column": 33 } },
      "excerpt": { "before": null, "line": "import { view } from './ui/view'", "after": "import { x } from './missing'" } },
    { "id": "e2", "sourceId": "src/main.ts", "targetId": null, "specifier": "./missing",
      "location": { "start": { "line": 2, "column": 19 }, "end": { "line": 2, "column": 30 } },
      "excerpt": { "before": "import { view } from './ui/view'", "line": "import { x } from './missing'", "after": null } }
  ],
  "scopeWarnings": [],
  "fileMemberships": [
    { "nodeId": "src/ui/view.ts", "file": null, "folder": "ui" },
    { "nodeId": "src/main.ts", "file": "app", "folder": null }
  ],
  "folderMemberships": [],
  "violations": [{ "edgeId": "e2", "kind": "undefined-dependency-namespace" }],
  "specifierWarnings": [],
  "allowedPairs": [{ "source": "app", "target": "ui" }]
}
```

`e1` is drawn as a line from `src/main.ts` to `src/ui/view.ts`. `e2` has no target, so it has no line, and its violation is shown on `src/main.ts`: the import points at nothing, so its target has no namespace. The one rule appears as the one allowed pair, `app → ui`.

The full example in the contract, with a nested project, a scope warning and specifier warnings, is [*Example*](docs/doc.config-server-api.md#example).

### Details you'll need when rendering

- **Node kinds.** `kind` is `"folder"`, `"file"` or `"project"`. A `project` node is a nested project: its contents are never listed, and its `projectId` is the id to request if the user opens it.
- **Which files appear.** Only what depend analyses: source files (`.js`, `.ts`, `.jsx`, `.tsx` and their variants) and the folders above them. Empty folders, other files, `--exclude`d paths and the inside of nested projects are left out.
- **Order.** Nodes come depth-first, each before its children. Within a folder, folders and projects come first, then files, each group by name. You can build the tree in one pass.
- **Namespaces.** A file's `fileMemberships` entry says which namespace its own path is in, from the `files` declarations and from the `folders` declarations; a file without an entry is in neither. A folder's `folderMemberships` entry is only a label for the folder's own path. It says nothing about the files inside, and rules never use it.
- **Allowed pairs.** They are the rules expanded, each pair once and sorted, so use them as they are. Never expand `rules` from `GET /api/config` yourself: that response comes from a separate reading of `depend.json`. The pairs include pairs no import uses, a namespace's pair with itself, and pairs naming a namespace that no file has, for example a misspelt name in a rule. Which pair permits a particular import isn't in the response.
- **Positions.** `location` covers the specifier's string literal, quotes included. Lines and columns are 1-based, and columns count UTF-16 code units, the same as JavaScript string indices, so you can use them directly. `end` is exclusive.
- **Excerpt.** `before`, `line` and `after` are the source lines around the import, for showing it in context. `before` or `after` is `null` at the start or end of the file; `""` is an existing empty line.
- **No message text.** Responses carry codes, not sentences. The frontend writes its own wording for each `kind`, `form` and `reason`:
  - violation `kind`: `undefined-both-namespaces`, `undefined-source-namespace`, `undefined-dependency-namespace`, `disallowed-import`;
  - specifier warning `form`: `exact`, `substituted`, `inferred`, `directory-index`;
  - scope warning `reason`: `outside-root` (`targetId: null`) or `nested-project` (`targetId` is a project node).
- **Outcome.** A project with an unreadable source file is `partial`: show its tree, and what couldn't be read. If the project can't be analysed, for example because a glob in its `depend.json` is invalid, the response is `200` with `status: "failed"` and only the stages' parts, which say why. Request errors: `400`, `404`, `500`.

Field-by-field definitions: contract, [*`GET /api/analysis`*](docs/doc.config-server-api.md#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics).

Frontend client: `getAnalysis(projectId)` in `src/api/getAnalysis.ts`. Its types are generated from the backend; the contract's [*TypeScript types*](docs/doc.config-server-api.md#the-generated-typescript-types) explains how they read.

## `GET /api/config?project=<id>`

Returns the project's `depend.json` as the backend reads it. Use it to show the declarations and rules, for example in a settings or form view.

```json
{
  "status": "ok",
  "projectId": "packages/core",
  "config": {
    "specifierPolicy": "explicit",
    "folders": [{ "namespace": "ui", "patterns": ["src/ui/**"] }],
    "files": [],
    "rules": [{ "namespaces": ["ui"], "allowImports": ["db"] }]
  }
}
```

What to expect from `config`:

- `folders`, `files` and `rules` are always present, as `[]` when the file leaves them out, and keep the file's order. Order matters: when several declarations match a path, the last one wins, so a view shouldn't merge declarations by name.
- `specifierPolicy` is left out when it is `"any"`.
- It is the parsed content, not the file's text: formatting is lost.
- It is checked exactly as every entry point checks it, so `config` and `analysis` always agree on whether a project's configuration fails. An unknown key (`"$schema"` included) or an invalid glob pattern makes it fail.
- An unreadable or invalid `depend.json` gives `200` with `status: "failed"` and a typed `failure`, such as `{ "kind": "invalid-patterns", "patterns": [...] }` with each invalid pattern's declaration. It is never `partial`. Request errors: `400`, `404`, `500`.
- Configuration warnings, such as a rule naming a namespace no declaration has, come in `warnings` beside an `"ok"` configuration, returned as written. Each names its declaration or rule by index, with its namespace and pattern.

Frontend client: `getConfig(projectId)` in `src/api/getConfig.ts`.

## Not yet implemented: changing `depend.json`

Nothing in the API can write yet. What exists is a set of agreed conventions for when it can, and some proposals.

**Agreed** (contract, [*Future mutations*](docs/doc.config-server-api.md#future-mutations-how-writes-will-work)):

- A write expresses an intent, such as "delete namespace `ui` in project `packages/core`". The frontend never sends a rewritten `depend.json`; the backend applies the change to the file as it is on disk.
- The project is still the `project` query parameter, and bodies are JSON. Still open: whether routes are resources with standard methods (`DELETE` removes, `PUT` replaces, `PATCH` changes part, `POST` creates or performs an operation) or one operations endpoint, and whether a request names a file by its path or by its node id.
- Success is `204 No Content`, or `200` with a small result. Writes don't return the new data: the frontend re-fetches the config and the analysis.
- Extra errors: `401`/`403` (missing token or untrusted `Host`), `409` (the file changed in the meantime: re-fetch), `422` (refused, for example because the result would be invalid).
- No write endpoint will exist until each request carries a per-launch token and the server checks the `Host` header. Whether read requests will need the token as well is still open; if they do, every client function will have to send it.

**Agreed, not built.** What each operation does is specified, as **Planned**, in [`docs/doc.design.md`, *Editing the configuration*](docs/doc.design.md#editing-the-configuration): writes act on the configuration's meaning (which namespace a path belongs to, which namespace may import which, renaming or deleting a namespace), never on declarations or rules by position. Routes and request formats aren't designed yet, so no endpoint shape should be assumed. They are open decisions, together with the proposals for auth and for writing the file, in the tickets of roadmap feature `dp-ypuyg` ([roadmap](docs/roadmap.md#2-configuration-editing-api-dp-ypuyg)), which also plans building the write path. None of the proposals is part of the contract.
