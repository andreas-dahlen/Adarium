# Future ideas

**Status: exploratory.** Nothing in this document is approved, specified or implemented. Ideas here may or may not happen. Current behaviour is defined by `docs/design.md`, the API contract (`docs/config-server-api.md`) and the code. An idea here becomes work only after its investigation is done and a decision is recorded elsewhere.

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

Today the frontend can only read a project's configuration (`GET /api/config`). This section collects how editing could be built. It is a map of proposals and the decisions each needs, not a plan.

**Already decided, and not repeated here** (`docs/config-server-api.md` §5):
- mutations are operations that express intent, not rewritten files ("Why operations, not whole files");
- their REST methods, `204` responses and re-querying, and the extra statuses (`401`/`403`, `409`, `422`);
- the open questions the contract lists: the identity and order of declarations and rules, which file paths a request may name, unknown keys and formatting.

**Also decided:** no endpoint may write until a per-launch token and a `Host` check exist (`src/api/api_router.rs`, contract §5). How they are built is proposed in §2.1.

A proposed order: auth (§2.1), an overwrite writer (§2.2), one small mutation that builds the whole write path (§2.3), then the operations people actually want (§2.4).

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

Decisions to make first:

- **Formatting.** The file would be rewritten from `DependConfig` through serde, so the user's formatting, key order and blank lines would be replaced by `serde_json::to_string_pretty`'s. Is that acceptable?
- **Unknown keys.** `DependConfig` doesn't deny unknown fields, so a `depend.json` with an extra key (a typo like `"rule"`, or a future property) loads fine, and the first edit would delete that key. The options are listed in the contract (§5, *Open questions*). The question applies to every write, not only the first mutation.
- **Concurrent edits.** If you edit `depend.json` in your editor while the UI writes it, the last write wins. The contract reserves `409` for this. A cheap first version: the frontend sends back something it got from `GET /api/config` (for example a hash of the file), and the backend compares it before writing. Decide whether the first mutation needs it.
- **What "valid" means, and who checks it.** Loading (`config/`) checks only the JSON shape. Glob patterns are compiled only during analysis (`namespaces/`), so a config with an invalid pattern loads fine and fails only when analysed. A `422` needs both checks without running a whole analysis. `config/` must not analyse and `namespaces/` must not read files, so the combined check would be a `project/` function.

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

Each would reuse §2.1–§2.3 and add only a domain function in `config/` (or in `namespaces/`, if it needs glob logic) plus a thin handler. Each has a **domain question to settle before any code is written**. The answer becomes part of the configuration semantics, so it goes into `docs/design.md`.

| Operation | Possible shape | Decide first |
|---|---|---|
| Delete a namespace | `DELETE /api/namespace?project=…&name=ui` | Delete it from `folders`, `files` or both? What happens to rules that mention it: remove the name from each rule's `namespaces` and `allowImports`? And is a rule left with no `namespaces`, or no `allowImports`, deleted? |
| Rename a namespace | `POST /api/namespace/rename` `{ "from": "ui", "to": "view" }` | Rename in every rule too. What if `to` already exists: merge, or `409`/`422`? |
| Add or remove a pattern | `POST` / `DELETE /api/namespace/pattern` | Validate the glob (`globset`) and reject an invalid one with `422`. What about a duplicate pattern? |
| Add a rule, or edit `allowImports` | `POST /api/rule`, `PATCH …` | Rules have no id: is a rule identified by its index (fragile when the file changes), or by its `namespaces` list? Should a rule that references an undefined namespace be refused? Today rule names aren't validated: a name no declaration defines matches no file, so it allows nothing (`docs/design.md`, *Rule Evaluation*). |

A planned tree view could map gestures onto these operations. None of this is specified:

| Gesture | Possible operation | Open points |
|---|---|---|
| Put one file in a namespace | Add a pattern that matches only that file to a `files` declaration. `init` already builds such patterns, with `globset::escape`. | Which declaration, when the namespace has several (identity, contract §5). Which file paths a request may name (contract §5). |
| Allow an import by drawing a line | Add a namespace to a rule's `allowImports`. | How the rule is identified (contract §5). What happens when the source or the target file has no namespace. |
| Put a folder's contents in a namespace | Add a recursive pattern for the directory to a `folders` declaration. | With today's globs, `X/**` covers everything below `X`, and the folder node `X` itself needs `X` as well (`docs/design.md`, *Glob Syntax*). The form would change if §1 were adopted. |

**Identity and order** of declarations is an open question of the contract (§5). One consequence for any form view: it should show declarations in their order, not merged by name, or it hides that order decides ownership.

---

## 3. Smaller ideas

| Idea | Context |
|---|---|
| SVG export of the dependency graph from the frontend | Replaces the removed `build-graphviz` command. The frontend would render the graph from `GET /api/analysis`, so the CLI no longer needs Graphviz's `dot`. |
| Vite `base: '/'` | It would fix deep-link asset URLs, a known limitation of the frontend routes (`docs/config-server-api.md` §6). Harmless while the frontend has no client-side routes. |
| The VS Code extension starting `config-server` | The extension ships the frontend but doesn't start the server. It would spawn `config-server` (never `config`), read the readiness line, open or embed the URL, and stop the process with SIGTERM. |
| The LSP reloading `depend.json` | Today a configuration change takes effect only after the language server restarts (`docs/design.md`, *Commands › lsp*). Watching `depend.json` would fix that. The fix belongs in the LSP, not the API. |
