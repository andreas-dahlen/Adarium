# Source audit: structure and naming

Status: **pass 1 done** (2026-12-04). This document records what a full read of `src/` found and what the first cleanup pass changed. Everything marked *backlog* is a proposal, not a decision: each item still needs agreement before it is implemented. Items marked *open* need a decision about intended behaviour first (CLAUDE.md, rule 6).

Pass 1 changed no behaviour. The CLI output, exit codes, LSP diagnostics and `/api` JSON are unchanged. The `/api` responses for this repository's three projects were compared byte for byte before and after the pass. The CLI output was compared sorted, because its order is not stable between runs (see §6).

## Contents

1. Structure
2. Struct and field names
3. Name collisions
4. Function and file names
5. Duplicated logic
6. Stale code and doc mismatches
7. Backlog, in suggested order

---

## 1. Structure

The top level is flat, with one folder per component. By role:

| Role | Modules |
|---|---|
| Pipeline stages | `dependencies/`, `namespaces/`, `violations/`, `specifiers/` |
| Orchestration | `project/` |
| Configuration I/O | `config/` |
| Front-ends (adapters over `project/`) | `cli/`, `lsp/`, `api/`, `graphviz/` |
| Host | `config_server/` |

Eleven top-level folders are still easy to scan, so grouping them (for example under `src/pipeline/`) isn't proposed: with the `#[path]` facade convention, each level of nesting adds noise to every `mod` declaration.

| Finding | Status |
|---|---|
| `config_server/` mixed hosting (bind, signals, static frontend, browser) with the API (router, state, errors, handlers). | **Done.** The API is now the top-level `src/api/`, a sibling of `cli/` and `lsp/`. `config_server/` only hosts it. `test_http.rs`, used by both, moved to `src/` (test-only). |
| `get_analysis.rs` was 1000 lines: response types, the handler, tree building, edge linking, error helpers and tests in one file. | **Done.** It's now the folder `api/get_analysis/`, containing `get_analysis.rs` (types, handler, tests), `build_tree.rs` and `link_to_edges.rs`. The tests stay with the handler because they all go through the router. |
| `config/` holds two unrelated things: CLI argument parsing (`resolve_args.rs`, `AppConfig`) and `depend.json` (`load_depend_config`, `write_depend_config`). The name is also easy to confuse with `config_server/` and the `depend config` command. | *Backlog.* Move argument parsing to its own module (e.g. `args/`). CLAUDE.md names `config/` as the owner of CLI parsing, so update it with the move. |
| `dependencies/project_source/` is a subfolder with one child (`gather_paths.rs`), the only nested folder in `dependencies/`. `ProjectPaths` is `pub` inside a private module. | *Backlog, low priority.* Flatten into `dependencies/`. |
| `config_server/` still has two frontend files (`frontend_routes.rs`, `resolve_frontend_dir.rs`) next to the lifecycle files. | *Backlog, optional.* A `config_server/frontend/` subfolder. Six files is fine flat. |
| The LSP's `initialize` (discovery and config loading) is inline in the facade `lsp.rs`, while the other handlers have their own files. | *Backlog, low priority.* Move it to `lsp/initialize.rs` like `initialized.rs`. |

## 2. Struct and field names

### 2.1 The dependency vocabulary (done)

"Dependency" stays the core word: a `Dependency` is *a dependency of a file*, as it is written there. The fields around it are now consistent. Every struct that points at a dependency in a file uses `source` (the file that has the dependency) and `dependency` (the `Dependency`), plus `*_namespaces` where namespaces are involved.

| Struct | Before | After |
|---|---|---|
| `Dependency` | `source` (it was the specifier string) | `specifier` |
| `DependencyEdge` | `{ source, dependency: ResolvedDependency { dependency, resolved } }`. Reading a specifier took `edge.dependency.dependency.source`. | `{ source, dependency, target }`. Now it's `edge.dependency.specifier` and `edge.target`. `ResolvedDependency` is gone. |
| `FileDependencies` | `dependencies: Vec<ResolvedDependency>` | `edges: Vec<DependencyEdge>` |
| `Violation` | `source_file`, `metadata`, `source` (namespaces), `dependency` (namespaces) | `source`, `dependency`, `source_namespaces`, `dependency_namespaces` |
| `SpecifierWarning` | `source_file`, `metadata` | `source`, `dependency` |
| `NamespaceDependencyEdge` | `dependency_metadata` | `dependency` |
| `OutOfScopeImport` | `source`, `dependency` | unchanged (it already had the shape) |

Flattening `DependencyEdge` also removed work:

- The resolver now produces edges directly, so `build_graph` no longer flattens a per-file map.
- `namespaces::resolve_namespace_file` no longer rebuilds edges for the single-file path.
- `evaluate_specifier_policy` takes `&[DependencyEdge]`, so both callers in `project.rs` are one line.

`DependencyEdge` moved from `build_graph.rs` to `resolve_dependencies.rs`, next to `ResolvedTarget`, because the resolver produces it.

### 2.2 API response types (done)

Every type that `api/` serialises to JSON is now prefixed `Api`, like the existing `ApiError` and `ApiState`. Before, `get_analysis.rs` declared `Violation`, `DependencyEdge`, `SpecifierWarning`, `NamespaceMembership`, `SourceLocation` and `SourceExcerpt`, which shadowed the domain types of the same name; the domain types had to be written by module path (`dependencies::DependencyEdge`). Searching for `Api` now finds the whole contract. Serde never serialises type names, so the JSON is unchanged.

### 2.3 Remaining struct names (backlog)

| Current | Proposed | Why |
|---|---|---|
| `config::NamespacePattern` | `NamespaceDeclaration` | It declares a namespace: `{ namespace, patterns }`. The code that reads it already names the variable `declaration`, and `init` calls its output "file declarations". |
| `config::NamespaceRules` | `NamespaceRule` | Each one is a single rule; `rules: Vec<NamespaceRules>` reads as a list of lists. |
| `config::AppConfig` | `CliArgs` | It is the parsed command line, not configuration. Its `command` is a `String` dispatched with string matching in `main.rs`; an enum would let the compiler check the arms. |
| `lsp::Project` | `LoadedProject` | It is a `DiscoveredProject` plus its loaded `DependConfig`. The name is easy to confuse with `DiscoveredProject` and the `project` module. |
| `FileDependencies` | `FileGraph` | It is the single-file counterpart of `DependencyGraph` (`{ source, edges, out_of_scope }`), and `project.rs` already calls the variable `file_graph`. Rename with its constructor (§4). |
| `dependencies::ProjectSourceData` | `ProjectSources` | "Data" adds nothing. It is the parsed source files and the folders found by the walk. |
| `dependencies::FileData` | `ParsedFile` | Its only field is the file's parsed dependencies. |
| `namespaces::NamespaceMemberships` | (remove) | A struct with one field, `files: HashMap<PathBuf, NamespaceMembership>`. Returning the map directly is simpler. |
| `NamespaceDependencyEdge` | `NamespaceEdge` | Shorter, and it's the only edge type in `namespaces/`. |
| `OutOfScopeImport` | (keep, or `ScopeWarning`) | `ProjectAnalysis.scope_warnings`, the CLI, the LSP and the API all call it a scope warning. `dependencies/` doesn't know about warnings, which argues for keeping the name; `specifiers/` does produce `SpecifierWarning`, which argues for renaming. *Open.* |
| `ViolationReason` / `code` / `kind` | — | Three words for one concept: the enum is `ViolationReason`, `describe_violation` returns it as `code`, and the API serialises it as `kind`. The API name is a contract; the internal two could match it. |

## 3. Name collisions

These hurt navigation the most, because go-to-definition and search return the wrong item.

| Collision | Status |
|---|---|
| API response types vs. domain types (`Violation`, `DependencyEdge`, `SpecifierWarning`, `NamespaceMembership`, `SourceLocation`, `SourceExcerpt`) | **Done** (§2.2). |
| `dependencies/resolve_dependencies.rs` and `namespaces/resolve_dependencies.rs`: same file name, each with a `resolve_dependencies` function doing different things. | *Backlog.* Rename the `namespaces/` one to `resolve_namespace_edges.rs` / `resolve_namespace_edges`: it turns graph edges into `NamespaceDependencyEdge`s. |
| `lsp/initialized.rs` defines `type AnalysisResult = Result<ProjectAnalysis, …>`; the API had an `AnalysisResult` enum. | The API side is now `ApiAnalysisResult`. The LSP alias can stay or be inlined. |
| `api`'s `ApiPosition`, `ls_types::Position` (in `lsp/diagnostics.rs`) and `dependencies::SourcePosition` | Resolved by the prefix. No action needed. |

## 4. Function and file names

CLAUDE.md says each file is named after its main function. These files aren't:

| File | Main function | Proposed file |
|---|---|---|
| `graphviz/cluster.rs` | `create_cluster` | `create_cluster.rs` |
| `graphviz/tree.rs` | `create_tree` | `create_tree.rs` |
| `graphviz/folder_cluster.rs` | `write_folder_cluster` | `write_folder_cluster.rs` |
| `config/resolve_args.rs` | `process_args` | `parse_args.rs` with `parse_args` |
| `violations/violation_description.rs` | `describe_violation` | `describe_violation.rs` |
| `lsp/publish.rs` | `publish_violations` | `publish_diagnostics.rs` (see below) |
| `cli/print_violations.rs` | `print_violation`, `print_diagnostic` | `print_diagnostic.rs` |

Function names that don't say what they do:

| Function | Problem | Proposed |
|---|---|---|
| `cli::handle_cli` | Prints an analysis and returns whether it has violations. Returns `Result` but never fails. | `print_analysis`, returning `bool` |
| `lsp::lsp_start` | Inconsistent with `serve_config_server`. | `serve_lsp` |
| `lsp::publish_violations` | Publishes warnings too. | `publish_diagnostics` |
| `create_file_dependency_graph_from_source` | Doesn't return a graph (returns `FileDependencies`). | `create_file_graph` (with `FileGraph`, §2.3) |
| `analyze_project_file` | The LSP calls the same thing a document. | `analyze_document` |
| `namespaces::resolve_namespace_file` | Reads as "the namespace file". | `resolve_file_namespaces` |
| `violations::find_violations` / `resolve_violations` | `find_violations` only logs the result of `resolve_violations`. Two names for one operation. | Keep one, `find_violations`. |
| `dependencies::process_source` | Parses a file's dependencies. | `parse_dependencies` |
| `NamespaceMembership::as_option` | Clones into `Some` unless empty. | `non_empty` |

## 5. Duplicated logic

These are listed, not fixed (CLAUDE.md, rule 6). Each needs a decision about which copy owns the behaviour.

| Logic | Copies | Note |
|---|---|---|
| Analysing several projects: one project directly, more with `par_iter` | `main.rs` (`analyze-rules`), `lsp/initialized.rs` | A `project::analyze_projects` would give the CLI and LSP one path, as the architecture asks. |
| Merging `ProjectAnalysis` values | `main.rs` (three `append`s inline) | A `ProjectAnalysis::append` would be the obvious home, and `lsp/initialized.rs` does the reverse (splitting by file). |
| `internal_error(message)` | `api/get_projects.rs`, `api/get_analysis/get_analysis.rs` | They differ only in the endpoint named in the log line. `api_error.rs` is now the natural home. |
| "Is this path inside a nested project root?" | `dependencies::resolve_dependencies::excluded_reason`, `project::owns_path`, `dependencies::project_source::gather_paths` (`excluded_paths.iter().any(…)`) | `gather_paths` compares for equality (it stops at the root directory itself), the other two use `starts_with`. Same rule, three spellings. |
| Joining path components with `/` | `namespaces::generate_file_declarations::normalize_path`, `api::project_id::path_to_id` | `normalize_path` returns `None` for non-UTF-8 and non-normal components; `path_to_id` is lossy and maps the empty path to `.`. The differences may be intended. *Open.* |
| Walking the project directory | `dependencies::project_source::gather_paths` (hand-rolled, recursive), `project::discover_projects` (the `recurse` crate) | Two walkers with their own exclusion handling. |
| `Vec<String>` → `Vec<&str>` for exclusions | 6 call sites (`main.rs`, `lsp/` ×3, `api/` ×2), and `lsp::lsp_start` converts back to `Vec<String>` | The analysis functions take `&[&str]`, but every long-lived owner stores `Vec<String>`. Taking `&[String]` would remove all of them. |
| `SpecifierForm` → text | `cli/describe_warnings.rs`, `lsp/diagnostics.rs`, `api/get_analysis/link_to_edges.rs` (`form_name`) | The CLI/LSP pair is intentional (CLAUDE.md). The API copy is a contract name (`directory-index`), so this is fine; noted for completeness. |
| `outermost_roots` | `api/get_analysis/build_tree.rs` | Discovery lists *all* nested roots; the API needs the outermost ones. If another caller needs them, it belongs on `DiscoveredProject`. |
| `config` / `config-server` match arms | `main.rs` | Identical except the `open_browser` flag. |

## 6. Stale code and doc mismatches

| Finding | Status |
|---|---|
| `analyze-rules` prints violations in `HashMap` iteration order, so the output order changes from run to run (five runs, five orders). The resolver iterates `ProjectSourceData.files`, a `HashMap`. | *Backlog, first.* Sort edges (or violations) by source path and offset. It's a visible behaviour change (output order), so it needs agreement. |
| The `build-graph` command builds the graph and discards it (`// Export or otherwise output the graph`). It isn't documented in CLAUDE.md. | *Open.* Remove it, or give it output. |
| `gather_paths.rs` has a stale TODO (`//add traversal stop integration and exclusions...`). Exclusions and nested-root stops are implemented. | *Backlog.* Delete the comment. |
| `lsp.rs` ends with a comment table of LSP methods, including `did_change` and `did_close`, which aren't implemented. | *Backlog.* Delete or turn into a "not implemented" note. |
| `docs/config-server-guide.md` said there was one endpoint (`/api/projects`). | **Done.** Updated with the API move. |
| `docs/implementation/config-server.md` uses the old `config_server/api…` paths. | **Done** as a note at the top. The steps are a historical log, so their paths are left as written. |
| CLAUDE.md lists the files `config_server/` owns. | **Done.** There is a new `api/` row, and the `config_server/` row only covers hosting. |
| CLAUDE.md flags (already): rules referencing undefined namespaces aren't validated; a namespace can appear twice in one membership. | Still open, unchanged. |
| `design.md` says a directory can belong to a folder namespace; the code gave memberships only to files. | **Done.** Alternative A with Policy A matching. See §6.1. |

### 6.1 Folder namespace memberships (decided)

**Decision (2026-12-05):** alternative A, with **Policy A** matching. Implemented for `GET /api/analysis` only.

- **Policy A:** a directory is matched by its plain relative path, with the existing globs, options and last-match-wins order. There is no second policy for directories.
- **API:** folder nodes carry `namespace` (contract §3, §4.2).
- **Code:**
  - `namespaces::resolve_folder_memberships` matches them, sharing the compiled globs and last-match helper with file memberships.
  - The candidate set is the API tree's folder nodes, not `DependencyGraph.folders`.
  - The declarations come from `ProjectReport.folder_patterns`.
- **Answers to the open questions below:**
  - Only `folders` declarations apply to directories.
  - The root is never matched: its `namespace` is always `null`.
  - Project nodes get none.
  - Folder nodes use their own field, `namespace: string | null`, not the file nodes' `namespaces` shape, so a folder never looks like it has a file namespace or takes part in rules.
- **The cost:** `X/**` doesn't label `X` itself. Labelling both takes `["X", "X/**"]`.
- **Not part of this decision:** making directory-oriented patterns more intuitive would change glob semantics for every consumer. It is recorded as an exploratory idea in `docs/future-ideas.md`.

The rest of this section is the record the decision was made from, kept as it was.

**Historical.**
- `0a1aa23` (2026-11-28), the first Rust namespace code, computed a separate map of directory memberships: `NamespaceMemberships.folders`, built by `resolve_folder_priority`. It matched the `folders` declarations against directory paths (`DependencyGraph.folders`, or a file's ancestors on the single-file path), with the same last-match-wins order.
- `design.md` was written in the same commit and describes this.
- Nothing ever read the map: rule evaluation used only the file memberships.
- `6cdb2c2` (2026-11-30) removed it as unused. The model wasn't changed deliberately.

**Current.**
- Both `files` and `folders` declarations are matched against file paths only. A file gets at most one namespace from each collection (`namespaces/resolve_memberships.rs`).
- Directories get none.
- `DependencyGraph.folders` still lists every walked directory, and graphviz uses it.
- The `/api/analysis` folder nodes are the ancestors of the graph's files and carry no namespaces (contract §4.2).

**Alternatives.**
- **A. Restore directory memberships as presentation data.** The existing `folders` declarations are evaluated against directory paths, as a separate output that never reaches namespace edges or violations, and the API exposes it on folder nodes.
  - Makes `design.md` true again.
  - It's an additive change to the analysis contract.
  - It needs a stated justification, because only the API would use it (CLAUDE.md: the CLI and LSP share one analysis path).
- **B. The frontend summarises folders from their files' memberships.** No backend change, but it isn't membership: it's empty for folders whose files match nothing, and `design.md` stays inaccurate.
- **C. Change `design.md` to match the code.** The cheapest option. It drops the feature, and reverses the model as originally designed.

The current leaning is A. **Nothing is decided.**

**To investigate before deciding.**
- **How directory paths should match patterns.**
  - With globset's defaults, `a/**` compiles to `^a/.*$` (globset's own tests), so `src/ui/**` doesn't match the directory `src/ui` itself, only paths below it.
  - Options include matching directories plainly, as the original code did, or matching a directory if a pattern matches either `dir` or `dir/`.
  - Neither is decided. Both need checking against existing patterns, including `*` crossing `/` (`literal_separator` isn't set) and path separators on other platforms.
- **Which collections apply to directories.** Presumably only `folders`.
- **The project root (`.`, the empty path) and nested project nodes.**
- **Whether folder nodes reuse the file nodes' `namespaces` shape.**

**Constraints, whatever is chosen.**
- Dependencies, namespace edges and rule evaluation stay file-only and unchanged.
- A folder's namespace never implies anything about its files: each file's namespace comes only from its own path matching a pattern (`design.md`, *Pattern Matching*).

## 7. Backlog, in suggested order

Each item is independent and small enough to review on its own.

1. **Deterministic CLI output order** (§6). It's the only item with a visible effect, and it makes the CLI diffable for checking every later item.
2. **Name collisions**: rename `namespaces/resolve_dependencies.rs` (§3).
3. **File names** to match their main function (§4, first table). Purely mechanical.
4. **Struct renames** from §2.3, starting with `NamespacePattern` / `NamespaceRules` (they appear in `config/`, `namespaces/` and `init` output code, but not in the JSON: serde field names are unchanged).
5. **Function renames** from §4, together with the struct each one belongs to.
6. **Split `config/`** into argument parsing and `depend.json` (§1). Changes the ownership described in CLAUDE.md.
7. **Duplicates** from §5, one at a time, each after deciding which copy owns the behaviour.
8. *Optional:* `config_server/frontend/`, flattening `project_source/`, `lsp/initialize.rs` (§1).
