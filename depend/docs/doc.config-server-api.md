# Config server API contract

This document defines the HTTP contract of `depend config-server`: the JSON API under `/api` between `depend-frontend` and the backend, from [*Conventions*](#conventions-shared-by-every-endpoint) to [*Future mutations*](#future-mutations-how-writes-will-work), and the routes outside `/api` that serve the frontend ([*Routes outside `/api`*](#routes-outside-api-serving-the-frontend)). The server's process behaviour (address, port, readiness line, signals, exit codes, frontend lookup) is specified in `docs/doc.design.md`, *Commands*.

| Endpoint | Status |
|---|---|
| `GET /api/projects` | Implemented |
| `GET /api/analysis` | Implemented |
| `GET /api/config` | Implemented |
| Mutations | Future; conventions only ([*Future mutations*](#future-mutations-how-writes-will-work)) |

## Conventions shared by every endpoint

### Project ids

- **The server's directory** is the directory of the nearest `depend.json` at or above the directory the server was started with (`depend config-server <directory>`, by default the current directory). The server fails to start when there is none. Started in `repo/src`, or in `repo` itself, with `repo/depend.json` present, the server's directory is `repo`. It is resolved once, at startup.
- A project's id is its root relative to the server's directory, `/`-separated. The id of that directory itself is `"."`: the root project, which every other project is nested in. It is listed as long as its `depend.json` exists, which it does at startup. Examples: `"."`, `"packages/core"`, `"packages/a/inner"`.
- **Every project reference in every response is an id in this form.** That includes references to other projects, such as `ProjectSummary.parentId` and a project node's `projectId` ([`GET /api/analysis`](#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics)). Responses never contain a path relative to another project, and never an absolute path.
- **Requests pass an id in the `project` query parameter**, URL-encoded: `?project=packages%2Fcore`. Ids are never path segments, because a URL parser collapses a `.` segment.
- **The backend resolves an id only by exact comparison** with the ids of the projects it discovers under the server's directory (`project::discover_projects`). An id that matches nothing is a `404`. An id is never joined onto a filesystem path.

### Paths in ids

Project ids and node ids are paths written as text. Each path component is percent-encoded, so distinct paths always have distinct ids:

- Valid UTF-8 is kept as it is, except `%`, which is written `%25`: `50%/a.ts` is `50%25/a.ts`.
- Each byte that is not valid UTF-8 is written `%XX`, in uppercase hexadecimal: a directory named `bad` followed by the byte `0xFF` is `bad%FF`.
- The encoding is reversible: `%XX` always stands for one byte, and such a byte is never `%` itself. A client that only compares ids never needs to decode them. To show a node, use its `name`, which is for display and is not encoded.

### Node ids, edge ids and positions

- A **node id** is the node's path relative to the root of the project named by the response's `projectId`, `/`-separated. The project root itself is `"."`. A node id is never a project id: in the analysis of `packages/a`, the node `"src/index.ts"` is the file `packages/a/src/index.ts`.
- **Node ids are stable across requests** as long as the node's path stays the same, so the frontend may use them as keys (for selection, expanded state, layout). Renaming or moving a file or directory changes its id.
- An **edge id** is opaque and unique only within one response. The frontend must not parse it or rely on it staying the same across requests. It only links diagnostics to edges in the same response.
- `line` and `column` are 1-based. A column counts UTF-16 code units, the same as JavaScript string indices, not the UTF-8 byte offsets the Rust parser works in.
  - The backend already converts to this unit: `SourcePosition` columns are computed in `dependencies::parse_dependencies` (`get_source_position`, `encode_utf16`).
  - The API passes them through unchanged.

### JSON

- Keys are `camelCase`.
- Enumerated values are `kebab-case`, for example `"disallowed-import"`.
- `depend.json` content keeps its own spelling.
- Optional values are `null`, not missing. The one exception is `specifierPolicy` in a config ([`GET /api/config`](#get-apiconfig-a-projects-configuration-as-parsed)).
- Which fields a response has depends on its `status`: a `failed` response has none of the result fields of an `ok` one ([*Outcomes*](#outcomes)). Within one status, every field is always present.

### Errors

Every error response is a `4xx` or `5xx` status with this body:

```json
{ "error": "human-readable message" }
```

The frontend branches on the status and only displays `error`.

| Status | When |
|---|---|
| `400` | The request is malformed: a missing or empty `project` parameter, or an invalid body. |
| `404` | Unknown project id, or no such `/api` endpoint (`{"error":"not found"}`). |
| `405` | Known endpoint, wrong method (`{"error":"method not allowed"}`). The `Allow` header lists the methods the endpoint accepts, today `GET,HEAD`. |
| `500` | The server failed, for example project discovery failed. |

### Outcomes

Every response that reports on a project, or on the list of projects, says in `status` whether its result is complete, partial or failed (`dp-c2mg5-c`). An outcome is a state of the project, not a failed request, so it is always a `200`. The request failures are the [*Errors*](#errors) above.

- `ok`: the result is complete.
- `partial`: a result was produced, but part of the input couldn't be processed, so it may be incomplete. The response says what couldn't be processed, and why.
- `failed`: the result couldn't be produced. The response says why.

| Endpoint | `ok` | `partial` | `failed` |
|---|---|---|---|
| [`GET /api/projects`](#get-apiprojects-which-projects-exist) | discovery read everything below the server's directory | discovery couldn't read some paths, so a project may be missing | never: a discovery that can't list the server's directory is a `500` |
| [`GET /api/analysis`](#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics) | every stage succeeded, and the source tree has no problems | the source tree has problems | the configuration, the source tree or the later stages failed |
| [`GET /api/config`](#get-apiconfig-a-projects-configuration-as-parsed) | the configuration can be used | never: a configuration is used whole or not at all | the configuration can't be used |

The rules every outcome follows:

- **Findings never decide the outcome.** Violations, scope warnings and specifier warnings are what an analysis found. An analysis with violations can be `ok`, and one without any can be `partial`.
- **Configuration warnings don't make a result partial.** The configuration is used exactly as written, so a result computed from it is complete. Its warnings come with the result, whatever the outcome ([*Configuration warnings*](#configuration-warnings)).
- **Unavailable is `null`, never empty.** A field that couldn't be produced is `null`; `[]` means the information is available and has no entries. A `failed` response has no result fields at all, only the reasons.
- **Every reason is typed:** a `kind`, and the data that kind needs. A `message` is sent only where the detail has no structured form: serde_json's explanation of an invalid `depend.json`, globset's explanation of an invalid pattern, and a failure of the later stages. The frontend words everything else itself.
- **Every failure is reported,** not only the first: each stage keeps its own part ([*The stages' parts*](#the-stages-parts)).
- **The backend decides the outcome,** in `project/`, so the CLI, the language server and the API mean the same thing by it ([`doc.architecture.md`, *How a project's results are composed*](doc.architecture.md#how-a-projects-results-are-composed)).

Every per-project response echoes `projectId`. The principles behind these rules are in [`doc.architecture.md`, *How analysis problems are kept*](doc.architecture.md#how-analysis-problems-are-kept).

#### Causes

A problem or failure that comes from the filesystem has a `cause`, a small closed set of names for the operating system's error:

| `cause` | Meaning |
|---|---|
| `permission-denied` | The path couldn't be read or listed for lack of permission |
| `not-found` | The path disappeared while it was being read |
| `other` | Any other error |

#### Configuration warnings

A configuration warning ([`doc.design.md`, *Configuration Validity*](doc.design.md#configuration-validity)) says that something in the configuration deserves attention, though it is used exactly as written. `GET /api/config` and `GET /api/analysis` both return them, in declaration order, then rule order:

| `kind` | Fields | Meaning |
|---|---|---|
| `empty-declaration-namespace` | `collection`, `declaration` | A declaration's namespace is `""` |
| `dead-copy` | `collection`, `declaration`, `namespace`, `pattern`, `laterDeclaration`, `laterNamespace` | `pattern` appears again in a later declaration of the same collection, so this copy never decides a path |
| `never-matches` | `collection`, `declaration`, `namespace`, `pattern`, `form` | `pattern` can never match: `form` is `empty`, `leading-slash`, `dot-component`, `dot-dot-component`, `empty-component` or `trailing-slash` |
| `empty-rule-namespace` | `rule`, `field` | A rule names the namespace `""` |
| `undeclared-namespace` | `rule`, `field`, `namespace` | A rule names a namespace that no declaration has, so it allows nothing for that name |

- `collection` is `"folders"` or `"files"`, and `field` is `"namespaces"` or `"allowImports"`: the keys of `depend.json`, spelt as in the file.
- `declaration` and `rule` are 0-based indices into `folders`, `files` or `rules` of the reading that produced the warning. A warning in `GET /api/analysis` comes from a separate reading from `GET /api/config`'s, so the namespace and the pattern text are given as well.

```json
{ "kind": "undeclared-namespace", "rule": 0, "field": "allowImports", "namespace": "dbb" }
```

#### Configuration failures

Why a configuration can't be used. Nothing of it is used:

| `kind` | Fields | Meaning |
|---|---|---|
| `unreadable` | `cause` | `depend.json` couldn't be read |
| `not-utf8` | — | It isn't valid UTF-8 |
| `byte-order-mark` | — | It starts with a UTF-8 byte-order mark |
| `invalid` | `category`, `line`, `column`, `message` | It isn't valid JSON (`category: "syntax"`), ends too early (`"eof"`), or doesn't have the shape of a configuration (`"data"`): an unknown key such as `"$schema"`, a missing field, a value of the wrong type, a duplicate key. `line` and `column` are 1-based; `message` is serde_json's explanation without the position, such as ``unknown field `rule`, expected one of …`` |
| `invalid-patterns` | `patterns` | Every pattern that isn't valid glob syntax, in declaration order, `folders` first: each with its `collection`, `declaration`, `namespace`, `pattern` and globset's `message` |

```json
{ "kind": "invalid", "category": "data", "line": 2, "column": 8, "message": "unknown field `rule`, expected one of `specifierPolicy`, `folders`, `files`, `rules`" }
```

## The endpoints at a glance

| Method | Path | Parameters | Response | Backed by |
|---|---|---|---|---|
| `GET` | `/api/projects` | — | `ProjectList` | `project::discover_projects` |
| `GET` | `/api/analysis` | `project` (id) | `AnalysisResult` | `project::analyze_project_snapshot` (the CLI's per-project analysis, plus its graph, memberships, configuration and allowed pairs) |
| `GET` | `/api/config` | `project` (id) | `ConfigResult` | `project::load_project_config` (the loading and checks every entry point uses) |

Queries have no side effects and always read the current state from disk. `HEAD` is accepted wherever `GET` is.

## The generated TypeScript types

The TypeScript types of every response are generated from the Rust types that serialise it, so they can't drift from the JSON. The sources are the `Api`-prefixed response types in `src/api/` and, for `GET /api/config`, `config::DependConfig`, which is `depend.json`'s own format. `cargo test` writes one file per type into [`depend-frontend/src/types/api/generated/`](../depend-frontend/src/types/api/generated/). Never edit those files: change the Rust type and run `cargo test`. How the generation is set up is described in [`doc.architecture.md`, *The frontend's TypeScript types*](doc.architecture.md#the-frontends-typescript-types).

Each endpoint's response type is the one named in [*Endpoints*](#the-endpoints-at-a-glance): `ProjectList`, `AnalysisResult` and `ConfigResult`. Error bodies are `ApiError`. The other generated types are the parts of these. The types use this document's names, with these differences in how they are put together:

- **The outcome is only in the union.** Narrow on `status` first. The named types for each outcome don't contain `status`:
  - `ProjectList` is `{ "status": "ok" } & ProjectDiscovery | { "status": "partial" } & ProjectDiscovery`;
  - `AnalysisResult` is `{ "status": "ok" } & Analysis | { "status": "partial" } & PartialAnalysis | { "status": "failed" } & FailedAnalysis`. `PartialAnalysis` has `Analysis`'s fields, but those that come from the configuration are `T | null`;
  - `ConfigResult` is `{ "status": "ok" } & ProjectConfig | { "status": "failed" } & FailedConfig`.
- **The stages' parts are unions on their own `status`.** `ConfigurationPart`, `SourceTreePart` and `AnalysisPart` are each `{ "status": "ok", … } | { "status": "failed", failure }`.
- **Records are unions on `kind`.** `ConfigWarning`, `ConfigFailure`, `SourceTreeProblem`, `SourceTreeFailure` and `AnalysisFailure` each list their kinds with the fields each needs; `Cause` is the union of the [causes](#causes).
- **Tree nodes are one union.** `TreeNode` is a union on `kind` (`"folder"`, `"file"`, `"project"`); there are no separate named types for its members. Use `Extract<TreeNode, { kind: "file" }>` for one kind. This document still writes `ProjectNode.projectId` for a field of one kind of node.
- **Import-site fields are written out.** `DependencyEdge` and `ScopeWarning` each contain `sourceId`, `specifier`, `location` and `excerpt` directly; there is no named type for them.
- **Violation kinds have no named type.** `Violation["kind"]` is the union of the four codes. It is written by hand in `ApiViolation`, because the codes come from the CLI's `describe_violation`, and a test (`violation_kind_type_lists_every_violation_code`) checks that the union and the codes are the same set.
- **Ids are `string`.** Project, node and edge ids have no type of their own; [*Conventions*](#conventions-shared-by-every-endpoint) defines them.
- **Optional values are `T | null`**, as in [*JSON*](#json). `DependConfig.specifierPolicy` is the one field that can be absent (`specifierPolicy?:`).

## The endpoints in detail

### `GET /api/projects`: which projects exist

The response lists every project (a directory with a `depend.json`) under the server's directory, and what discovery couldn't read. Listing projects doesn't analyse them.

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

- The list is empty only when there are no projects, which can happen only if the server's directory lost its `depend.json` after startup.
- The list is sorted by project path, so a parent always comes before its children.
- `parentId` is the id of the closest project that contains this one, and `null` for a project with none.
- `name` is the project directory's name; for `"."` it is the name of the server's directory. It is for display only and is not unique.
- Errors: `500`, including a discovery that can't list the server's directory.

**An incomplete discovery is `partial`.** When discovery can't read a directory, or an entry, below the server's directory, a project inside it may be missing from `projects`, and the list is `partial`. Each such path is a problem, sorted by path; `problems` is `[]` exactly when the list is `ok`:

```json
{
  "status": "partial",
  "projects": [
    { "id": ".", "name": "repo", "parentId": null },
    { "id": "packages/a", "name": "a", "parentId": "." }
  ],
  "problems": [
    { "path": "packages/a/locked", "projectId": "packages/a", "cause": "permission-denied" },
    { "path": "tools/cache", "projectId": ".", "cause": "permission-denied" }
  ]
}
```

- `path` is relative to the server's directory, in the encoding of [*Paths in ids*](#paths-in-ids); `"."` is the server's directory itself, when its listing stopped partway. It may not name a project or anything else the API lists.
- `projectId` is the project that owns the path: the innermost listed project containing it, whose nested projects may be incomplete. It is `null` when no listed project contains the path, so the problem concerns only the run, as in a monorepo whose root has no `depend.json`.
- `cause` is one of the [causes](#causes). A problem has no `kind`: discovery doesn't know whether a directory couldn't be listed or an entry couldn't be inspected.
- A project that discovery missed isn't listed, and a request for its id is a `404`, like any unknown id.

### `GET /api/analysis`: one project as a tree, its imports and its diagnostics

The project is analysed the way `depend lint` analyses it: with the server's `--exclude`, and without the projects nested inside it. One response carries everything the frontend needs to render the project as a file tree with dependency connectors and diagnostics, and what its configuration permits.

**One reading of `depend.json`.** Everything in one response that comes from the configuration was taken from a single reading of the file: the configuration's warnings, `fileMemberships`, `folderMemberships`, `violations`, `specifierWarnings` and `allowedPairs`. They always describe the same version of it, so they can be combined. A response from `GET /api/config` is a separate reading and may describe another version.

#### The outcome

The response's `status` is the outcome of the project's findings, which need every stage ([*Outcomes*](#outcomes)):

- **`ok`:** every stage succeeded and the source tree has no problems. Every field is available.
- **`partial`:** every stage succeeded, but the source tree has problems: some paths couldn't be read, so files may be missing from the tree, or be in it without their imports. The fields that come from the configuration (`fileMemberships`, `folderMemberships`, `violations`, `specifierWarnings` and `allowedPairs`) are `null` when they couldn't be produced; today they are always available, because a `partial` analysis has a usable configuration. `nodes`, `edges` and `scopeWarnings` never are `null`.
- **`failed`:** the configuration, the source tree or the later stages failed. The response holds only `projectId` and the stages' parts, which say why: none of the tree, the edges or the findings.

A configuration warning never makes the result `partial`, and violations never make it `failed`.

#### The stages' parts

Whatever the outcome, the response reports each stage's own result, as `project/` keeps them ([`doc.architecture.md`, *How a project's results are composed*](doc.architecture.md#how-a-projects-results-are-composed)). One stage's failure never hides another's result, so when both the configuration and the source tree fail, both failures are there.

| Field | `status: "ok"` | `status: "failed"` |
|---|---|---|
| `configuration` | `warnings`: the [configuration warnings](#configuration-warnings), `[]` when there are none | `failure`: a [configuration failure](#configuration-failures) |
| `sourceTree` | `problems`: what the source tree couldn't process, `[]` exactly when it is complete | `failure`: `{ "kind": "root-not-listed", "cause": … }`, the project root couldn't be listed |
| `analysis` | the namespace, rule and specifier stages succeeded | `failure`: `{ "kind": "analysis-error", "message": … }`. With a checked configuration, this happens only when a declaration's patterns are too large to compile together |

`analysis` is `null` when the later stages didn't run, because the configuration or the source tree failed.

A source-tree problem has a `path` and a `kind`, and a `cause` where the kind comes from a filesystem error ([*Causes*](#causes)). `path` is relative to the project, in the node-id encoding; `"."` is the project root.

| `kind` | `cause` | Meaning |
|---|---|---|
| `directory-not-listed` | yes | A directory couldn't be listed. The files below it aren't nodes |
| `listing-interrupted` | yes | A directory's listing stopped partway. Some files below it may be missing |
| `entry-not-inspected` | yes | An entry's type couldn't be determined, so it was skipped |
| `file-not-read` | yes | A source file couldn't be read. It is a node without its imports |
| `file-disappeared` | — | A source file no longer existed when it was read. It is a node without its imports |
| `file-not-utf8` | — | A source file isn't valid UTF-8 ([`doc.design.md`, *Exclusions*](doc.design.md#exclusions)). It is a node without its imports |
| `missed-by-walk` | — | An import resolved to a file the walk didn't find. It is a node, but it was never read |

The `path` of a file's problem (`file-*` and `missed-by-walk`) names a file node, which is how a file that wasn't read is told apart from a file without imports. A directory's or an entry's path may not name a node: the tree has no node for a folder none of whose files was found.

#### Three separate relationships

| Relationship | Expressed by | Never expressed by |
|---|---|---|
| **Tree** (filesystem hierarchy) | `nodes[].parentId` | `edges` |
| **Dependencies** (imports) | `edges[]`: `sourceId` → `targetId`; `nested-project` scope warnings: `sourceId` → project node | `parentId` |
| **Diagnostics** | `violations` and `specifierWarnings` reference an `edgeId`; `scopeWarnings` carry `sourceId` / `targetId` themselves, because they aren't edges | — |

- A violation or specifier warning belongs to the source node of its edge and references that edge. A resolved edge can also be drawn as a connector; an unresolved edge has no connector.
- A scope warning belongs to its source node. A `nested-project` scope warning can also be drawn as a connector to its project node; an `outside-root` one has no target.
- A folder's diagnostics are the ones on its descendants, found through `parentId`. The frontend aggregates them.

What the configuration says about nodes is separate from the nodes: `fileMemberships` and `folderMemberships` name nodes by `nodeId` ([*Memberships*](#memberships)). What it permits is separate again: `allowedPairs` relate namespaces to namespaces, not nodes to nodes. They reach the nodes only through namespace names, in `fileMemberships`, never through `edges` or `parentId` (see [*Allowed pairs*](#allowed-pairs)).

#### Nodes

The tree contains what `depend` analyses, not the whole disk:

- a `file` node for every source file in the project's dependency graph, including files without imports;
- a `project` node for every nested project that isn't inside another nested project (the outermost ones). Its contents are never listed;
- a `folder` node for the project root `"."` and for every ancestor folder of those files and project nodes.

Empty folders, folders with only non-source files, non-source files, `--exclude`d entries and the contents of nested projects are not nodes.

`name` is the last path segment; for `"."` it is the name of the project directory. `ProjectNode.projectId` is the nested project's id relative to the server's directory: in the analysis of `packages/a`, the nested project `packages/a/inner` is the node `"inner"` with `projectId: "packages/a/inner"`.

Nodes carry only the source tree. What the configuration says about them is in the membership lists, which name them by id ([*Memberships*](#memberships)).

**Order:** depth-first, each node before its children. Within a folder, folders and project nodes come first, then files, each group sorted by name. The tree can be built in one pass.

#### Memberships

The namespaces of the nodes, from the project's `folders` and `files` declarations, are two lists beside the nodes, each entry naming its node by `nodeId`. A node without a namespace has no entry. Both lists are in node order, with at most one entry per node.

- **`fileMemberships`:** `{ "nodeId", "file", "folder" }` for each file node in a namespace. `file` and `folder` are the namespaces its `files` and `folders` declarations give its own path, each `null` when none matches, never both. A file node with no entry belongs to no namespace: it is unclassified ([`doc.design.md`, *Undefined Membership*](doc.design.md#undefined-membership)).
- **`folderMemberships`:** `{ "nodeId", "namespace" }` for each folder node whose own path a `folders` declaration matches. It is presentation metadata, so the tree can show how `folders` declarations classify folders. How a folder is matched is specified in [`doc.design.md`, *Directory Memberships*](doc.design.md#directory-memberships): the same globs and the same last-match-wins order as for a file's folder namespace, so `src/ui/**` labels the folders below `src/ui` but not `src/ui` itself.
  - **The root `"."`** never has an entry.
  - **Project nodes** never have one: they belong to another project's configuration.
  - **It is not a membership in the analysis sense.** It takes no part in rules, edges or violations, and it says nothing about the folder's files: each file's membership comes only from its own path. A file can be unclassified inside a labelled folder, and the other way round.

The lists are separate from the nodes so that what is unavailable can be told from what is absent: when a list is `null`, the memberships couldn't be produced, and nothing follows about any node.

#### Edges

`edges` are the relative import statements recorded in the project's dependency graph, one per statement.

- Resolved imports point to files within the analysed project.
- Unresolved imports remain edges, with `targetId: null`.
- Imports classified as out of scope (outside the root, or into a nested project) are not edges. They are reported separately as scope warnings.
- Package (bare) imports, `require()` calls, imports of non-source files and imports of `--exclude`d files (resolved, or pointing lexically into an excluded path) are not recorded, so they are neither edges nor warnings (`docs/doc.design.md`, *Exclusions*).
- Self-imports, which resolve to the importing file itself, are not recorded either (`docs/doc.design.md`, *Analysed Imports*).
- Two imports of the same file are two edges. The frontend may merge them into one connector, and may lift a connector's ends to the nearest visible ancestor when a folder is collapsed.
- While `violations` is available, every edge carries the rules' verdict on its import: it is allowed exactly when no violation references it ([`doc.design.md`, *Rule Evaluation*](doc.design.md#rule-evaluation)). An unresolved edge always has a violation, because its target has no namespace. When `violations` is `null`, an edge carries no verdict.

Edges are ordered by source node (in node order), then by position.

Edges and scope warnings say where their import is written. `sourceId` is the file node it is written in, and `specifier` the specifier as written. `location` covers the specifier's string literal, quotes included, and its `end` is exclusive. `excerpt` holds the import's `line` and the lines `before` and `after` it. `before` or `after` is `null` when there is no such line, at the start or end of the file; `""` is an existing empty line.

#### Allowed pairs

`allowedPairs` is what the project's `rules` permit, expanded from their grouped form into pairs: `{ "source": "ui", "target": "domain" }` means namespace `ui` may import namespace `domain`. The expansion is defined in [`doc.design.md`, *Rule Evaluation*](doc.design.md#rule-evaluation), and `violations` are evaluated with the same pairs. The frontend uses the pairs as they are; it never expands `rules` itself.

- **The complete configured set.** It includes pairs that no import uses, a namespace's pair with itself (`ui → ui`), and pairs naming a namespace that no file node has, such as a misspelt name in a rule. Such a pair allows no import, because no file matches it.
- **Only pairs.** A rule with an empty `namespaces` or `allowImports` contributes nothing, and there is no separate list of namespaces.
- **Names, not ids.** `source` and `target` are namespace names, compared exactly and case-sensitively, as in `fileMemberships`.
- **Order.** Each pair appears once, sorted by `source`, then by `target`, by Unicode code point.
- **What the pairs don't say.** Which pair permits a particular import, and whether a pair is used by any import, aren't part of the response.

A namespace's members on each side of a pair are the file nodes whose `fileMemberships` entry contains its name in either slot.

#### Invariants

- Every `parentId` (other than the root's `null`) names a folder node.
- Every `sourceId` names a file node.
- A resolved edge's `targetId` names a file node; an unresolved edge's is `null`.
- An edge's `targetId` is never its own `sourceId`. An import of the importing file itself isn't recorded (`docs/doc.design.md`, *Analysed Imports*).
- A `nested-project` scope warning's `targetId` names a project node. Its target is the outermost nested project containing the import's target: when the root imports from `packages/a/inner`, the target is `packages/a`, the node visible in the root's tree.
- An `outside-root` scope warning's `targetId` is `null`.
- Every `edgeId` names an edge in the same response. One edge can have both a violation and a specifier warning.
- An edge has at most one violation. While `violations` is available, an edge with no violation is allowed: the response never leaves an import's verdict implicit in any other way.
- Every `fileMemberships` `nodeId` names a file node, and every `folderMemberships` `nodeId` names a folder node other than the root. Each node has at most one entry, and the entries are in node order.
- The `path` of a source-tree problem of a file (`file-*`, `missed-by-walk`) names a file node.
- An `ok` response has no `null` field, and its `sourceTree.problems` is `[]`.
- `allowedPairs` has no duplicates, and is sorted by `source`, then `target`.

#### Example

`GET /api/analysis?project=.` on a root that contains the nested project `packages/a`. The project's `depend.json` puts `src/main.ts` in the file namespace `app`, `src/ui/**` in the folder namespace `ui` and `src/db/**` in `db`. Its only rule lets `app` import `ui`, and its `specifierPolicy` is `explicit`.

`src/main.ts`:

```ts
import { a } from '../packages/a/src/index'
import { view } from './ui/view'
import { x } from './missing'

```

```json
{
  "projectId": ".",
  "status": "ok",
  "configuration": { "status": "ok", "warnings": [] },
  "sourceTree": { "status": "ok", "problems": [] },
  "analysis": { "status": "ok" },
  "nodes": [
    { "id": ".", "kind": "folder", "name": "repo", "parentId": null },
    { "id": "packages", "kind": "folder", "name": "packages", "parentId": "." },
    { "id": "packages/a", "kind": "project", "name": "a", "parentId": "packages", "projectId": "packages/a" },
    { "id": "src", "kind": "folder", "name": "src", "parentId": "." },
    { "id": "src/db", "kind": "folder", "name": "db", "parentId": "src" },
    { "id": "src/db/client.ts", "kind": "file", "name": "client.ts", "parentId": "src/db" },
    { "id": "src/ui", "kind": "folder", "name": "ui", "parentId": "src" },
    { "id": "src/ui/view.ts", "kind": "file", "name": "view.ts", "parentId": "src/ui" },
    { "id": "src/main.ts", "kind": "file", "name": "main.ts", "parentId": "src" }
  ],
  "edges": [
    {
      "id": "e1",
      "sourceId": "src/ui/view.ts",
      "targetId": "src/db/client.ts",
      "specifier": "../db/client",
      "location": { "start": { "line": 3, "column": 20 }, "end": { "line": 3, "column": 34 } },
      "excerpt": { "before": "", "line": "import { db } from '../db/client'", "after": null }
    },
    {
      "id": "e2",
      "sourceId": "src/main.ts",
      "targetId": "src/ui/view.ts",
      "specifier": "./ui/view",
      "location": { "start": { "line": 2, "column": 22 }, "end": { "line": 2, "column": 33 } },
      "excerpt": {
        "before": "import { a } from '../packages/a/src/index'",
        "line": "import { view } from './ui/view'",
        "after": "import { x } from './missing'"
      }
    },
    {
      "id": "e3",
      "sourceId": "src/main.ts",
      "targetId": null,
      "specifier": "./missing",
      "location": { "start": { "line": 3, "column": 19 }, "end": { "line": 3, "column": 30 } },
      "excerpt": { "before": "import { view } from './ui/view'", "line": "import { x } from './missing'", "after": "" }
    }
  ],
  "violations": [
    { "edgeId": "e1", "kind": "disallowed-import" },
    { "edgeId": "e3", "kind": "undefined-dependency-namespace" }
  ],
  "scopeWarnings": [
    {
      "sourceId": "src/main.ts",
      "targetId": "packages/a",
      "specifier": "../packages/a/src/index",
      "location": { "start": { "line": 1, "column": 19 }, "end": { "line": 1, "column": 44 } },
      "excerpt": { "before": null, "line": "import { a } from '../packages/a/src/index'", "after": "import { view } from './ui/view'" },
      "reason": "nested-project"
    }
  ],
  "fileMemberships": [
    { "nodeId": "src/db/client.ts", "file": null, "folder": "db" },
    { "nodeId": "src/ui/view.ts", "file": null, "folder": "ui" },
    { "nodeId": "src/main.ts", "file": "app", "folder": null }
  ],
  "folderMemberships": [],
  "specifierWarnings": [
    { "edgeId": "e1", "form": "inferred" },
    { "edgeId": "e2", "form": "inferred" }
  ],
  "allowedPairs": [
    { "source": "app", "target": "ui" }
  ]
}
```

Reading the example:

- `e1` is drawn from `src/ui/view.ts` to `src/db/client.ts` and carries a `disallowed-import` violation, because no rule lets `ui` import `db`. `../db/client` is also written in the `inferred` form, so `e1` has a specifier warning as well: one edge can have both.
- `e2` is allowed (`app` may import `ui`), but `./ui/view` is written in the `inferred` form, which `explicit` rejects.
- `e3` didn't resolve: it has no connector, and its violation is shown on `src/main.ts`.
- The scope warning is drawn from `src/main.ts` to the project node `packages/a`. Nothing inside `packages/a` is listed.
- `folderMemberships` is empty: `src/ui/**` and `src/db/**` match the folders below `src/ui` and `src/db` (there are none here), not the folders themselves. Their files are still in `ui` and `db`.
- The one rule gives one allowed pair, `app → ui`. It is what permits `e2`. `db` has files, but nothing may import it, which is why `e1` is a violation.
- The response is `ok` though it has violations: they are findings, not problems with the analysis.

If `src/db/client.ts` couldn't be read, the same request would be `partial`. The tree, the edges and the findings are all still there, and the source tree's part names the file, which is a node without its imports. Only the stages' parts are shown here; the other fields are as above, except that `src/ui/view.ts`'s import of the file is still an edge while the file's own imports are gone:

```json
{
  "projectId": ".",
  "status": "partial",
  "configuration": { "status": "ok", "warnings": [] },
  "sourceTree": {
    "status": "ok",
    "problems": [{ "path": "src/db/client.ts", "kind": "file-not-read", "cause": "permission-denied" }]
  },
  "analysis": { "status": "ok" }
}
```

If `depend.json` were invalid, it would be `failed`, with every stage's part and nothing else:

```json
{
  "projectId": ".",
  "status": "failed",
  "configuration": {
    "status": "failed",
    "failure": { "kind": "invalid", "category": "syntax", "line": 4, "column": 3, "message": "trailing comma" }
  },
  "sourceTree": { "status": "ok", "problems": [] },
  "analysis": null
}
```

#### Backing data

The response is a view of the existing analysis output; it introduces no graph model of its own.

| Field | Source |
|---|---|
| `nodes` (files) | `DependencyGraph.nodes` |
| `nodes` (projects) | the outermost of `DiscoveredProject.nested_roots` |
| `nodes` (folders) | the ancestors of the above |
| `status` | `ProjectSnapshot::findings_outcome` |
| `configuration` | `ProjectSnapshot.config`: its `warnings`, or its `ConfigFailure` |
| `sourceTree` | `ProjectSnapshot.graph`: `DependencyGraph.problems` (`SourceTreeProblem`), or the root's `io::Error` |
| `analysis` | `ProjectSnapshot.analysis` |
| `fileMemberships` | the file memberships from `namespaces::resolve_memberships` (`GraphAnalysis.memberships`) |
| `folderMemberships` | `project::resolve_folder_memberships` over the folder nodes except the root, with the `folders` of `ProjectSnapshot.config` (the declarations the analysis used) |
| `edges` | `DependencyGraph.edges`; `targetId` is `ResolvedTarget.path` |
| `violations` | `violations::Violation` |
| `allowedPairs` | `ProjectSnapshot.allowed_pairs`: `violations::allowed_pairs` over the `rules` the analysis used |
| `specifierWarnings` | `specifiers::SpecifierWarning` |
| `scopeWarnings` | `DependencyGraph.out_of_scope` (`OutOfScopeImport`); `OutsideRoot` → `outside-root`, `ExcludedPath(path)` → `nested-project` with `targetId: path` |

`ExcludedPath` always names a nested project root, because analysis callers pass only nested project roots as excluded paths; `--exclude` names never produce it.

#### Other rules

- `kind` values are the violation codes the CLI prints (`violations::describe_violation`).
- A specifier warning's `form` is the form the project's `specifierPolicy` rejects.
- Responses contain no message text, except the three messages [*Outcomes*](#outcomes) names. The frontend words violations, warnings, problems and failures itself.
- Outcomes: `200` with `status` `ok`, `partial` or `failed`. Errors: `400`, `404`, `500`.

### `GET /api/config`: a project's configuration as parsed

The response contains the project's `depend.json` exactly as the backend parses it.

```json
{
  "projectId": "packages/core",
  "status": "ok",
  "config": {
    "specifierPolicy": "explicit",
    "folders": [{ "namespace": "ui", "patterns": ["src/ui/**"] }],
    "files": [],
    "rules": [{ "namespaces": ["ui"], "allowImports": ["db"] }]
  },
  "warnings": [
    { "kind": "undeclared-namespace", "rule": 0, "field": "allowImports", "namespace": "db" }
  ]
}
```

- `specifierPolicy` is omitted when it is `any`.
- `warnings` are the [configuration warnings](#configuration-warnings), `[]` when there are none. A configuration with warnings is still `ok`: it is used exactly as written.
- A configuration that can't be used is `failed`, with its [configuration failure](#configuration-failures) and nothing of the configuration. It is never `partial`.

```json
{ "projectId": "packages/core", "status": "failed", "failure": { "kind": "unreadable", "cause": "permission-denied" } }
```

- Errors: `400`, `404`, `500`.

What "as the backend parses it" means **today** (the current behaviour of `project::load_project_config`; it describes the implementation, not a guarantee, and [*Future mutations*](#future-mutations-how-writes-will-work) lists what is still open):

- **Order is kept.** `folders`, `files` and `rules` keep the order of the file. Order is part of the configuration's meaning: when a path matches declarations in one collection, the last matching declaration wins (`docs/doc.design.md`, *Pattern Ownership*).
- **Absent collections are sent as `[]`.** The response always contains `folders`, `files` and `rules`.
- **It is not the file's text.** Formatting, whitespace and key order are not preserved.
- **It is checked like every entry point checks it** ([`doc.design.md`, *Configuration Validity*](doc.design.md#configuration-validity)), so `GET /api/config` and `GET /api/analysis` always agree on whether a project's configuration fails. A key the format doesn't define (a typo such as `"rule"`, or `"$schema"`), a value that isn't an object where a declaration or rule is expected, and an invalid glob pattern all make the project `failed`.
- **Warnings come with the configuration.** A configuration with warnings, such as a rule naming a namespace no declaration has, is returned with `status: "ok"`, exactly as written, and its warnings beside it.
- **`failed`** covers every configuration failure: a file that can't be read (permissions, removed after discovery), isn't UTF-8 or starts with a byte-order mark, isn't valid JSON, doesn't have the format's shape, or has an invalid glob pattern, each listed with its collection and namespace ([*Configuration failures*](#configuration-failures)). A project is only discovered while its `depend.json` exists, so a request for a project whose file is gone is normally a `404`.

## Future mutations: how writes will work

Mutations, such as deleting a namespace or rule or rewiring a dependency, aren't defined yet. When they are, they follow these conventions.

- **The frontend expresses intent; the backend performs the operation.** A request names the operation and its targets, using ids and names the queries returned.
  - Example: "delete namespace `ui` in project `packages/core`".
  - The frontend doesn't compute the result itself. It doesn't send a rewritten `depend.json`, and it doesn't fetch extra data to work the change out.
  - The backend validates the request against the current state on disk, applies the change through its domain functions, and writes the files.
  - The frontend may show pending edits before they are sent and check the input's shape as the user types (for example, a required field is empty). Anything that depends on depend's semantics, such as whether a glob is valid, which files it matches, or what a change does to violations, comes from the backend. Frontend checks are a convenience; the backend's validation (`422`) is the one that counts.
- **`GET` never changes anything.**
- **Routes:** how they are organised is open (see [*Open questions*](#open-questions)). If they are resources, they keep ordinary REST semantics:
  - `DELETE` removes a resource.
  - `PUT` replaces one, and `PATCH` changes part of one.
  - `POST` creates a resource, or performs an operation that isn't a change to a single resource (a rewire, for example).
- **Project scoping is unchanged.** The target project is still the `project` query parameter. Request bodies are JSON (`Content-Type: application/json`). How a request names a file, by its path relative to that project or by its node id, is open (see [*Open questions*](#open-questions)). Either way, the backend rejects a file the project doesn't own.
- **Responses:**
  - Success is `204 No Content`, or `200` with a small JSON result when the operation has one to report.
  - Mutations don't return query data. The frontend re-runs the queries it displays.
  - What a response reports follows [*Outcomes*](#outcomes): typed reasons with a `kind`, a message only where a detail has no structured form, and `null` for what is unavailable. How each refusal is represented, its status code included, is decided in roadmap ticket `dp-ypuyg-e`.
- **Errors**, in addition to those in [*Errors*](#errors):

  | Status | When |
  |---|---|
  | `401` / `403` | Missing or invalid per-launch token, or a `Host` that isn't allowed. No mutation endpoint exists before these checks do. |
  | `409` | A target no longer matches the state on disk (for example, it was changed or removed in the meantime). The frontend re-queries. |
  | `422` | The request is valid, but the operation is refused, for example because the resulting config would be invalid. |

### Why operations, not whole files

*Decided; the operations themselves are not specified yet.*

The frontend is planned to edit a project's configuration in two views, both built from `GET /api/config` and `GET /api/analysis`: a form (the namespace declarations, their patterns and the rules) and a tree of the project's nodes, where changes such as allowing an import or adding a file to a namespace are made directly. Both views write through operations; neither sends a rewritten `depend.json`:

- Each form field and each tree gesture maps to one operation, so both views share one write model.
- What an operation means (for example, what deleting or renaming a namespace does to the rules that mention it, or how a file path becomes a glob pattern) is implemented once, in the backend, where it can be tested. The frontend doesn't reproduce glob matching.
- An operation is applied to the file as it is on disk at that moment, so it combines with edits made elsewhere, for example in an editor. Replacing the whole file would overwrite them.

A form that saves several changes at once is planned as a batch of the same operations, applied together. The batch is not specified yet.

**Planned: operations act on meaning, never on positions** (`dp-r8m85`). An operation names what the configuration *means*: a classification, the precedence between classifications, an allowed pair, or the specifier policy. It never names a declaration or a rule, or a position in `folders`, `files` or `rules`, and there is no escape hatch to such operations. The same operations serve the form and the tree. What each one does is specified in [`doc.design.md`, *Editing the configuration*](doc.design.md#editing-the-configuration).

Why there is no escape hatch:

- **Every editing task maps onto meaning.** Assigning a file or folder is a classification, whose pattern the backend builds. Connecting two namespaces is an allowed pair. A form row is a classification or a pair.
- **Some tasks can't be shown as per-file memberships,** and these are classifications too: a pattern for files that don't exist yet, or a cross-cutting one such as `**/*.test.ts`. The one thing positions could add is control over precedence, and levels already express it.
- **Some tasks can't be written in the format at all,** such as removing one file from a namespace while a glob covers it, because there is no negation. A positional operation wouldn't help with those either.
- **Names and contents survive concurrent edits better than positions do.** An operation that names content can't be applied to the wrong item by a client whose view is out of date.

Also rejected: a structural API for the form beside an intent API for the tree, and a generic JSON Patch on the document.

### Open questions

Each of these must be decided before the operations that depend on it are implemented. Answers that concern configuration semantics go into `docs/doc.design.md`. They are open decisions in the tickets of [roadmap feature `dp-ypuyg`](roadmap.md#2-configuration-editing-api-dp-ypuyg), with the options and the proposals made so far, none of which is part of this contract. They stay open here until a decision is specified in this document.

- **Which files a request may name.** "A file the project doesn't own" (above) is not yet precise. Today `project::owns_path` checks only the project root and nested projects. It doesn't consider `--exclude` names, or whether the file is a source file. This is part of validation (`dp-u8eqp`).
- **Formatting.** Writing through `DependConfig` would reformat the file. It can't drop unknown keys, because a file with one doesn't load (see [`GET /api/config`](#get-apiconfig-a-projects-configuration-as-parsed)). The options are compared in the roadmap ticket that decides how operations are written into the file (`dp-e9ryt`, in [`dp-ypuyg-c`](roadmap.md#2c-safe-writing-dp-ypuyg-c)).
- **The shape of requests and responses**: routes, request bodies, status codes, how "nothing changed" is reported, and batches (`dp-jc2vb`, in [`dp-ypuyg-e`](roadmap.md#2e-the-operation-request-model-dp-ypuyg-e)). Two parts of it bear on the conventions above:
  - **How a request names a file:** by its path relative to the project, or by the node id `GET /api/analysis` returned. The conventions above say that requests use the ids and names the queries returned, while the `api_router` doc comment says that clients never send filesystem paths.
  - **The routing style:** resources per kind of meaning (for example classifications, pairs and namespaces), using the methods above, or one operations endpoint that takes a tagged operation or a list of them.

Building the operations is roadmap feature `dp-ypuyg`. None of them is part of the contract until it is specified here.

## Routes outside `/api`: serving the frontend

`/api`, `/api/` and every path under `/api/` belong to the API, for every method. They never fall through to the frontend: an unknown one gets the JSON `404` described in [*Errors*](#errors). Every other path belongs to the frontend, `/apiary` included.

### With a frontend

- **An existing file** is served as it is, with its MIME type. `HEAD` and conditional requests are supported.
- **A missing path** gets `index.html` (`200`) if it looks like a client-side route, and otherwise a bare `404` with no HTML body. The path is percent-decoded once, the same way the file lookup decodes it, then split on both `/` and `\`. Empty segments are ignored. A path is **not** a client-side route when:
  1. it doesn't decode to valid UTF-8, or it has a `.` or `..` segment;
  2. its first segment is `assets`, matched ignoring ASCII case. This covers `/assets`, `/assets/` and everything below them, encoded forms such as `/assets%2Fmissing.js` included;
  3. its last segment has a file extension: a `.` that isn't the segment's first character (`/favicon.ico`, `/x/app.js`). So `/.well-known` is still a route.

  Everything else is a client-side route: `/`, `/settings`, `/projects/core/rules`.
- **Methods other than `GET` and `HEAD`** get `405` with `Allow: GET,HEAD`.

### Without a frontend

When no built frontend was found at startup (`docs/doc.design.md`, *Commands › config-server*), `GET` and `HEAD` get `503` with a plain-text explanation. Other methods get `405` with `Allow: GET,HEAD`.

### Summary

| Request | Frontend found | No frontend |
|---|---|---|
| `GET /` | `200` `index.html` | `503` |
| `GET /some/client/route` | `200` `index.html` | `503` |
| `GET /favicon.svg` (exists) | `200`, `image/svg+xml` | `503` |
| `GET /favicon.ico` (missing, has an extension) | `404`, not HTML | `503` |
| `GET /assets/<existing>` | `200`, its MIME type | `503` |
| `GET /assets/<missing>`, `GET /assets/`, `GET /assets` | `404`, never `index.html` | `503` |
| `POST /` (any method other than `GET`/`HEAD`) | `405`, `Allow: GET,HEAD` | `405` |
| `/api`, `/api/`, an unknown `/api/…` path, any method | `404` JSON `{"error":"not found"}` | the same |
| `/apiary` (not under `/api/`) | the frontend rules above | the frontend rules above |

### Known limitations

- A client-side route can't end in a dotted segment: `/users/john.doe` gets `404`.
- The frontend is built with `base: './'`, so on a deep link such as `/x` its assets resolve to `/x/assets/…` and get `404`. This is harmless while the frontend has no client-side routes.
- On Windows, the file lookup also rejects drive prefixes (`c:`) and reserved DOS names (`con`, `nul`), but the client-route check doesn't, so such paths get `index.html`. That never serves a file outside the frontend directory. Only Linux is supported.
