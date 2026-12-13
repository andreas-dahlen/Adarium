# Future ideas

**Status: exploratory.** Nothing in this document is approved, specified or implemented. Ideas here may or may not happen. Current behaviour is defined by `docs/design.md`, the API contract (`docs/config-server-api.md`) and the code. An idea here becomes planned work only when it is chosen for implementation and added to the [roadmap](roadmap.md) as a ticket; its entry here then goes, or links to the ticket.

Where an idea builds on something already decided, it links to the decision instead of restating it, and labels it as decided.

## Contents

1. Intuitive directory patterns
2. Editing `depend.json` from the frontend
3. Smaller ideas

---

## 1. Intuitive directory patterns

### The concern

A user who writes `src` reasonably expects it to classify the `src` directory and its contents. Matching only the directory node isn't useful, because namespaces exist mainly to classify files.

Today's globs don't work that way, and the folder namespaces shown on `/api/analysis` folder nodes make the gap visible. With `branch/newBranch/**`, every folder below `branch/newBranch` is labelled, but `branch/newBranch` itself isn't.

### Current behaviour

Specified in `docs/design.md`, *Glob Syntax* (verified against `globset` 0.4.21): `*` crosses `/`, `X/**` never matches `X`, a trailing `/` is a literal character, and labelling a directory and everything under it takes `["X", "X/**"]`.

### Direction to investigate

These are intended behaviours to investigate, **not** a contract:

| Pattern | Intended behaviour to investigate |
|---|---|
| `src` | Match `src` and its direct children |
| `src/` | Match `src` and its direct children |
| `src/*` | Match `src` and its direct children |
| `src/**` | Match `src` and all descendants |

Compared with today, this implies:

- `*` stops crossing `/`, i.e. `literal_separator`-like behaviour.
- A pattern's anchor directory is matched as well as its contents.
- A bare name like `src` gains a directory meaning. That needs a way to tell a directory pattern from a literal file pattern such as `src/main.ts`.
- The table makes `src`, `src/` and `src/*` equivalent. Decide whether that is wanted, or whether the forms should stay distinguishable.

Prior art uses different conventions. In gitignore, `src` matches at any depth, `src/` matches directories only, and `src/**` matches what is inside `src` but not `src` itself. Choosing a convention is part of the decision.

### Consumers to assess

A change to glob semantics affects every glob consumer, not only folder memberships:

- **`files` declarations.** Most file patterns are literal paths or extension patterns. Would `src/main.ts` change meaning? Would `src/*` stop matching deeper files, and so stop classifying them for rule evaluation?
- **`folders` declarations, for files.** These decide the folder part of a file's membership, which takes part in rule evaluation. Any change here changes violations.
- **`folders` declarations, for folder nodes.** These are the presentation-only memberships on `/api/analysis`.
- **`depend init` output.** It writes each file's path as a literal pattern, escaped with `globset::escape` (character classes, e.g. `[[]`). The new semantics must keep these matching exactly one file.
- **LSP single-document analysis.** It uses the same matcher, so CLI and LSP must change together.
- **`GET /api/config` and future config mutations.** They show and edit patterns verbatim, so the frontend would need to explain whichever semantics apply.
- **Exclusions.** `--exclude` names are **not** globs today: they are compared for equality with each path component (`has_excluded_component`). Decide explicitly whether this idea extends to them, and leave them alone if not.

### Compatibility and platform questions

- **Existing configurations.** Configs written for today's semantics would change meaning silently: `src/*` would stop matching deep files, and `X/**` would start matching `X`. Options include:
  - an opt-in setting or versioned pattern syntax in `depend.json`;
  - a migration that rewrites patterns;
  - new syntax that leaves existing patterns alone.
- **Directory intent.** Can it be inferred reliably? Options are a trailing `/`, the collection (`folders` vs `files`), or the filesystem (whether the path is a directory). The filesystem changes over time and differs between the whole-project and single-document paths.
- **Nested paths and the root.** How do anchored, unanchored (`**/ui`) and multi-level patterns behave? The root, which is never matched today, needs its own rule.
- **Platforms.** Separators, backslash escaping and case sensitivity differ. A new layer on top of globset must not make them worse. Only `linux-x64` is supported today, so Windows behaviour can't be tested.

### What an investigation must produce before any change

- A consumer-by-consumer impact table, including the effect on rule evaluation and violations.
- A compatibility strategy for existing `depend.json` files and `init` output.
- A test matrix covering anchors, `*` vs `**`, trailing separators, literal file patterns, overlapping declarations with last-match-wins, the root, and platform path forms.
- The `docs/design.md` and API contract changes it would need.

### Not part of current work

Folder memberships on `/api/analysis` use today's semantics (`docs/design.md`, *Directory Memberships*). Nothing in this idea is a requirement for them.

---

## 2. Editing `depend.json` from the frontend

Today the frontend can only read a project's configuration (`GET /api/config`). Editing is planned work: the backend's write path is the [roadmap](roadmap.md#2-configuration-editing-api)'s feature 2, and editing in the workspace is step 8 of the frontend's [working roadmap](../depend-frontend/docs/architecture-editor-roadmap.md). This section keeps proposals for building it. They are not decided, and the roadmap's tickets link to the ones they would use.

**Already decided, and not repeated here** (`docs/config-server-api.md` §5):
- mutations are operations that express intent, not rewritten files ("Why operations, not whole files");
- their REST methods, `204` responses and re-querying, and the extra statuses (`401`/`403`, `409`, `422`);
- the open questions the contract lists: the identity and order of declarations and rules, which file paths a request may name, unknown keys and formatting.

**Also decided:** no endpoint may write until a per-launch token and a `Host` check exist (`src/api/api_router.rs`, contract §5). How they are built is proposed in §2.1.

**Owned elsewhere:** the design of the operations, and the open questions about unknown keys, formatting, concurrency and validity, are in [`config-server-mutation-design.md`](config-server-mutation-design.md), a design under discussion. Which operations the first version includes is its decision D11. The order of work is in the [roadmap](roadmap.md#2-configuration-editing-api) for the backend, and in the frontend's [working roadmap](../depend-frontend/docs/architecture-editor-roadmap.md) for the editing UI. This section keeps only the proposals.

**Cost to keep in mind:** in this flow the frontend re-fetches `GET /api/analysis` after each change, and the backend analyses the whole project on every request. That is probably acceptable; measure it once a tree view exists.

### 2.1 Auth: a per-launch token and a `Host` check

Any web page you visit can send requests to `127.0.0.1`. Without a secret, a malicious page could rewrite your `depend.json`. The proposed design:

- The server generates a random token at startup, in `serve_config_server`, and puts it in `ApiState`.
- The token reaches the frontend in the URL *fragment* (`http://127.0.0.1:<port>/#token=…`). Browsers never send the fragment to a server, and it doesn't end up in logs.
- The frontend reads it from `location.hash` once, then sends it on every API request as `Authorization: Bearer …`.
- A middleware on `api_router` only, not on the frontend routes, rejects requests without the right token: `route_layer(middleware::from_fn_with_state(…))`, for example in a new `api/require_token.rs`. Only `api_router`'s signature changes, plus the arguments `create_router` passes through.
- The middleware also rejects requests whose `Host` header isn't `127.0.0.1:<port>` or `localhost:<port>`, which blocks DNS-rebinding attacks.
- The server sends no CORS headers.
- `test_http::request` can only send a method and a path today. It would need headers, at least `Authorization` and `Host`, and a body for §2.3.

Decisions to make first:

| Question | Why it matters |
|---|---|
| How to generate the token: a new `getrandom` dependency, or reading `/dev/urandom`? | It needs a CSPRNG. `getrandom` is in `Cargo.lock` only through dev-dependencies, so it would become a direct dependency, which needs a reason (`CLAUDE.md`, *No framework structure*). `/dev/urandom` is Unix-only, which is fine while only `linux-x64` is supported. |
| Does the readiness line change to include `#token=…`? | **That line is a contract** (`docs/design.md`, *Commands › config-server*). An extension will parse it, and `depend config` opens it in the browser. |
| Do `GET`s need the token too, or only writes? | Read-only endpoints leak your project structure to any page that can guess the port. Checking every `/api` request is simpler and safer. |
| How does the Vite dev server (`just dev-frontend`) get the token? | Its page isn't served by `config-server`, so it never sees the fragment. One option is a `--token` flag or environment variable for development. |

This is the part with the most ways to go subtly wrong, so it is worth doing with a second pair of eyes.

### 2.2 An overwrite writer in `config/`

`config::write_depend_config` refuses to overwrite an existing file (`create_new`). That is deliberate: `depend init` must never clobber a config. Editing would need a second writer:

- **`config::replace_depend_config(root, config)`**: serialise first, write to a temporary file next to `depend.json` (for example `depend.json.tmp`), then `std::fs::rename` it over the original.
  - A rename within one directory is atomic, so a crash or a full disk can never leave a half-written `depend.json`.
  - `tempfile` is only a dev-dependency, but nothing beyond `std` is needed.
- `write_depend_config` stays as it is.

The decisions this writer depends on are design questions of the [mutation design](config-server-mutation-design.md#5-open-decisions): formatting and unknown keys (D7, with the options compared under [*Unknown keys and formatting*](config-server-mutation-design.md#unknown-keys-and-formatting)), concurrent edits (D6), and what makes a configuration valid and which component checks it (D8).

### 2.3 A first mutation: set the specifier policy

```text
PUT /api/config/specifier-policy?project=<id>
Content-Type: application/json

{ "policy": "explicit" }
```

**Why this one first:** it would build the entire write path with no domain questions: auth, a JSON body, finding the project, load → change → atomic write, the status codes, and the frontend's re-fetch. The change itself is one field. Every later mutation would reuse the same path and only add its own domain logic.

Where the code would go:

| Piece | Location |
|---|---|
| The change: load → set `specifier_policy` → `replace_depend_config` | `config/set_specifier_policy.rs`, as `config::set_specifier_policy(root, policy)`. The handler only adapts it. |
| The handler | `api/put_specifier_policy.rs`, built like `get_config.rs`: `project_id_from`, `spawn_blocking`, `find_requested_project`. |
| The body | `Result<Json<ApiSpecifierPolicyBody>, JsonRejection>`, for the same reason as the query: a bad body must be a JSON `400`, not axum's plain-text `415`/`422`. `{ "policy": "bogus" }` fails to deserialise into `SpecifierPolicy`, so it is a `400` too. |
| The route | `.route("/config/specifier-policy", put(put_specifier_policy))` |

Statuses:

| Status | When |
|---|---|
| `204` | Written. |
| `400` | Missing or empty `project`, or a missing, non-JSON or unknown `policy`. |
| `401`/`403` | Auth (§2.1). |
| `404` | Unknown project. |
| `422` | The current `depend.json` is invalid, so it can't be loaded and changed. *To confirm:* the contract's wording for `422` is "the resulting config would be invalid", which is close but not the same. |
| `500` | Discovery or the write failed. |

Tests it would need:

- `204`, and the file then contains `"specifierPolicy": "explicit"`.
- Setting `any` removes the key from the file.
- The rest of the config is unchanged after the write.
- Each `400` case.
- `404` for an unknown project.
- An invalid current file gives the status decided on, and the file is left untouched.
- No token → `401`.

Frontend: `putSpecifierPolicy(projectId, policy)` in `src/api/`, sending the token from §2.1, then re-fetching the config and the analysis after a `204`.

### 2.4 The operations people actually want

Superseded by [`config-server-mutation-design.md`](config-server-mutation-design.md), which designs editing as operations on the configuration's meaning instead of the namespace and rule routes once proposed here. The questions this section listed (what deleting or renaming a namespace does to rules, how a rule or declaration is identified, how a file or folder is put in a namespace) are taken up there, in D1–D4b and its open decisions. That design is under discussion and not approved.

---

## 3. Smaller ideas

| Idea | Context |
|---|---|
| SVG export of the dependency graph from the frontend | Replaces the removed `build-graphviz` command. The frontend would render the graph from `GET /api/analysis`, so the CLI no longer needs Graphviz's `dot`. |
| Vite `base: '/'` | It would fix deep-link asset URLs, a known limitation of the frontend routes (`docs/config-server-api.md` §6). Harmless while the frontend has no client-side routes. |
| Retiring or internalising `config-server` | Once the `depend config` workflow is complete, `config-server` might become an internal entry point, or give way to a mode of `config` that doesn't open a browser. Its callers today are `just dev-api` and the integration tests (`tests/config_server.rs`), and an extension that starts the server (next row) would be another. Its readiness line is a contract (`docs/design.md`, *Commands › config-server*). |
| The VS Code extension starting `config-server` | The extension ships the frontend but doesn't start the server. It would spawn `config-server` (never `config`), read the readiness line, open or embed the URL, and stop the process with SIGTERM. |
| Resolving TypeScript path aliases and bundler aliases | Today an aliased specifier such as `@workspace/FileTree.tsx` is treated as a bare specifier and left out of the graph: a known limitation (`docs/design.md`, *Analysed Imports*). The skip happens in `resolve_dependencies_for_file` (`src/dependencies/resolve_dependencies.rs`), which passes on only specifiers that start with `.`. Support would resolve aliased specifiers to project files the way the project's own tooling does, for example from `compilerOptions.paths`. Aliased imports would then become edges, classified, checked and reported like relative ones. Open questions include which configuration to read (several `tsconfig` files, `extends`, project references), what to do with aliases defined only in JavaScript configuration such as `vite.config.ts`, and how aliased imports fit the specifier policy and scope warnings. `depend-frontend` uses aliases, so its own analysis would be a first consumer. |
| Keeping the old output until the new one is in place (packaging scripts) | `assemble-dist.sh` and `package-vscode.sh` end with `rm -rf "$DEST"`, then `mv "$STAGE" "$DEST"` (`docs/architecture.md`, *Build and packaging › The scripts*). An interrupt between the two leaves no output, and an interrupted `rm` leaves a partial one, such as `depend` without `frontend/`. Rerunning the recipe fixes either, so this was dropped from the roadmap as not worth its complexity (investigated 2026-12-12). The simplest portable improvement would replace that ending in both scripts with: move `DEST` aside (`mv -T`), move `STAGE` into place (`mv -T`), then delete the old copy, with the exit trap moving the old copy back if `DEST` is missing. That is two renames, so it isn't atomic, and SIGKILL between them still leaves the output missing. `mv --exchange` would be truly atomic but needs GNU coreutils 9.5 or later and filesystem support, so it wasn't chosen. Two smaller points came up. Today's `mv` without `-T` moves `STAGE` *inside* a `DEST` that a concurrent run has just recreated. And `vsce` packages dot-directories, so a leftover `bin/.<platform>.XXXXXX/` would end up in the `.vsix`. |
| The LSP reloading `depend.json` | Today a configuration change takes effect only after the language server restarts (`docs/design.md`, *Commands › lsp*). Watching `depend.json` would fix that. The fix belongs in the LSP, not the API. |
| File-level linting (`depend lint <file>`) | `lint` would accept a file as well as a directory: find the `depend.json` of the project that owns the file, analyse the project with that configuration, and report only that file's findings. Today a file given to `lint` is an argument error (`not a directory`), deliberately recorded as current behaviour only (`docs/design.md`, *Commands*), so this stays open. `lint` on a directory inside a project (roadmap 4.c) already analyses the owning project and keeps only the findings under a path (`ProjectAnalysis::retain_within`), which works for a file's path as well. Only `lint` is open: the other commands keep requiring a directory. |
| Version management across the CLI, the extension and the frontend | An investigation only: no versioning policy has been set. Today `Cargo.toml` says `0.1.0`, the extension `0.0.1` and the frontend `0.0.0`, and `depend --version` prints the crate's version (`docs/design.md`, *Commands*). Open: how the three should relate, for example whether the extension's version follows the binary it bundles, and how installation and distribution ([roadmap, feature 3](roadmap.md#3-global-installation-and-distribution)) affect that. |
| The extension's `pnpm run type` passing again | In `depend-vscode/`, `pnpm run type` (`tsc --noEmit`) fails with TS6059: `vitest.config.ts` is not under `rootDir` (`src/`), because `tsconfig.json` includes it. The failure predates the command-line rework: the code committed before it fails the same way. The task is to investigate how `tsconfig.json` and `tsconfig.src.json` divide the work, and fix `pnpm run type` without weakening the type check of the sources, keeping `pnpm run build` (which checks the sources through `tsconfig.src.json`) passing. Nothing else depends on it. |
| A Justfile recipe that runs the dev build from the current directory | `just run <args>` would run depend's dev build in the directory `just` was invoked from, not in `depend/`, so the default directory and a relative one mean what they will mean for an installed `depend`. It would also make the subdirectory behaviour of `lint` and `config` easy to try (`docs/design.md`, *Project Boundaries*). To investigate: Just's `[no-cd]` attribute together with `cargo run --manifest-path`; that Cargo doesn't load `depend/.cargo/config.toml` when run from another directory, which matters only for `cargo test`; how to reach the recipe from outside `depend/`. The recipes and their rules are in `docs/architecture.md`, *Build and packaging*. |
| A Justfile recipe that runs the Rust checks | `just check` would run `cargo fmt --check`, `cargo clippy` and `cargo test`, and `CLAUDE.md`'s *Verifying a change*, which notes today that no such recipe exists, would name it. The Justfile only orchestrates (`docs/architecture.md`, *Build and packaging*). Open: whether the frontend's and the extension's checks belong in it, or stay with their own packages. |
| Rechecking the API guide against the code | `README.md`'s *How this guide was checked against the code* records a check of 2026-12-06, which predates later changes to the API, such as `allowedPairs` in `GET /api/analysis`. The same section lists behaviour that is true of the code but not in the contract: the order of `violations` and `specifierWarnings`, case-sensitive byte-order sorting by name, and the message of the `400` for a repeated `project` parameter. The idea: recheck the guide against the code, then decide point by point whether the contract should promise it, since anything the contract adopts becomes a guarantee. Afterwards, re-date the check section or remove it. |
