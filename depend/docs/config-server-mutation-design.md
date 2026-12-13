# Editing `depend.json` through the API: open decisions

*Working document · started 2026-12-06 · under discussion, not approved*

`config-server` can read a project's `depend.json` but can't change it yet. What the editing operations do is already agreed, and specified as **Planned** in [`design.md`, *Editing the configuration*](design.md#editing-the-configuration). This document holds what is still open about building them: how operations are written into the file, what is refused, how requests look, how concurrent edits and previews are handled, and what the first version includes. Each open decision keeps its local label (D5–D11) and has a permanent id, and the roadmap ticket that decides it is named beside it. When a decision is made, its outcome moves to the document named in [*The open decisions*](#the-open-decisions), and its section leaves this one. When none is left, this document is removed.

Statements are marked by kind where it matters:

- **Fact (code):** read in the source or its tests, with the file named.
- **Fact (docs):** stated in a document, not independently confirmed.
- **Deduction:** reasoned from facts, not tested.
- **Recommendation:** a design preference, not a decision.

## What is already settled

- **The conventions for writes** (intent, REST methods, `204` and re-querying, `401`/`403`, `409`, `422`) are in the contract's [*Future mutations*](config-server-api.md#future-mutations-how-writes-will-work).
- **Operations act on meaning, never on positions** (`dp-r8m85`): the contract's [*Why operations, not whole files*](config-server-api.md#why-operations-not-whole-files).
- **What a classification is, and how precedence is stated** (`dp-bgvur`); **the classification operations** (`dp-2vgaw`); **the allowed-pair operations** (`dp-3mdq3`); **the namespace operations** (`dp-dk9hd`): all in [`design.md`, *Editing the configuration*](design.md#editing-the-configuration).
- **What a client reads today:** each file's memberships and the allowed pairs, from one reading of `depend.json`, in the contract's [`GET /api/analysis`](config-server-api.md#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics).
- **No endpoint writes before auth.** A per-launch token and a `Host` check come first ([`CLAUDE.md`, *No write before auth*](../CLAUDE.md#critical-reminders)). The proposal is in [*Auth*](#auth-a-per-launch-token-and-a-host-check).

## The open decisions

They are listed in the order they are planned to be decided. The first version's scope comes first, so that the others need deciding only for what is in scope.

| Label | Id | Decision | Decided in | Its outcome goes to |
|---|---|---|---|---|
| D11 | `dp-ekyne` | [The first version's scope](#d11-the-first-versions-scope) | Operations and their order: `dp-ypuyg-a`. Editor experiences: `dp-9skgj` | The roadmap's order and scope; Planned notes in `design.md` |
| D5 | `dp-hzcam` | [What a client reads in order to edit](#d5-what-a-client-reads-in-order-to-edit) | `dp-ypuyg-g` | The contract |
| D3 (detail) | `dp-2vgaw` | [Directory patterns that already disagree](#d3s-open-detail-directory-patterns-that-already-disagree) | `dp-ypuyg-g`, if classification operations are in scope | `design.md`, *Classification operations* |
| D6 | `dp-9cpfh` | [Staleness and concurrency](#d6-staleness-and-concurrency) | `dp-ypuyg-c` | The contract (`409`, any version header); `architecture.md` (the lock, the writer) |
| D7 | `dp-e9ryt` | [How operations are written into the file](#d7-how-operations-are-written-into-the-file) | `dp-ypuyg-c` | `design.md`; `architecture.md` |
| D8 | `dp-u8eqp` | [Validation](#d8-validation) | `dp-ypuyg-d` | The contract (`422`); `design.md` |
| D9 | `dp-jc2vb` | [The shape of requests and responses](#d9-the-shape-of-requests-and-responses) | `dp-ypuyg-e` | The contract |
| D10 | `dp-suz5n` | [Previews and staged changes](#d10-previews-and-staged-changes) | With the editing safety model, `dp-9skgj` | The contract, if previews are built |

## D11: the first version's scope

Which operations, and which editor experiences (visual and form), belong to the first version, so that D3's open detail and D6–D9 need deciding only as far as that scope needs them. The questions about operations are listed in `dp-ypuyg-a`, and those about editors in `dp-9skgj`.

### A candidate first operation: the specifier policy

**Recommendation.** It would build the entire write path with no domain questions: auth, a JSON body, finding the project, load, change and atomic write, the status codes, and the frontend's refetch. The change itself is one field. Every later operation would reuse the same path and add only its own domain logic. The operations in `design.md` don't define a specifier-policy operation, so choosing this one also means specifying it.

```text
PUT /api/config/specifier-policy?project=<id>
Content-Type: application/json

{ "policy": "explicit" }
```

| Piece | Location |
|---|---|
| The change: load, set `specifier_policy`, replace the file | `config/set_specifier_policy.rs`, as `config::set_specifier_policy(root, policy)`. The handler only adapts it |
| The handler | `api/put_specifier_policy.rs`, built like `get_config.rs`: `project_id_from`, `spawn_blocking`, `find_requested_project` |
| The body | `Result<Json<ApiSpecifierPolicyBody>, JsonRejection>`, for the same reason as the query: a bad body must be a JSON `400`, not axum's plain-text `415` or `422`. `{ "policy": "bogus" }` fails to deserialise into `SpecifierPolicy`, so it is a `400` too |
| The route | `.route("/config/specifier-policy", put(put_specifier_policy))` |

| Status | When |
|---|---|
| `204` | Written |
| `400` | A missing or empty `project`, or a missing, non-JSON or unknown `policy` |
| `401`/`403` | Auth |
| `404` | Unknown project |
| `422` | The current `depend.json` is invalid, so it can't be loaded and changed. The contract's wording for `422`, "the resulting config would be invalid", is close but not the same (D8) |
| `500` | Discovery or the write failed |

The tests it would need:

- `204`, after which the file contains `"specifierPolicy": "explicit"`;
- setting `any` removes the key from the file;
- the rest of the configuration is unchanged after the write;
- each `400` case, and `404` for an unknown project;
- an invalid current file gives the status decided on, and is left untouched;
- no token gives `401`.

In the frontend, `putSpecifierPolicy(projectId, policy)` in `src/api/` would send the token, then refetch the configuration and the analysis after a `204`.

## D5: what a client reads in order to edit

The read-only part is delivered: each file's memberships and the allowed pairs, in `/api/analysis`. What an editing client needs beyond that, decided as far as D11's scope needs it:

- **Each slot's levels,** in order. They are needed only if the first version offers precedence editing, or a form that lists classifications in order.
- **The names in use,** as `design.md` defines them for the namespace operations. They are needed only if the client has to pick an existing namespace from a list.
- **Provenance:** which classification gives each file its namespace, and whether the file has a pattern of its own. A client needs it before it can offer Unclassify honestly, because removing a file's own literal doesn't guarantee that the file loses its namespace.

**Fact (code).** Nothing computes provenance or levels today. `last_match` in `namespaces/resolve_memberships.rs` finds the winning declaration and discards it.

**Deduction: a list of namespaces depends on its definition.**

- A list of the names in use needs part of the levels (dropping dead copies of patterns), and counts classifications that match no current file, which the analysis doesn't show.
- A list of the names observed in the analysis, from memberships and allowed pairs, needs nothing new. The read-only workspace uses that one.

## D3's open detail: directory patterns that already disagree

Classify places a directory's two patterns, `D` and `D/**`, as one unit ([`design.md`, *Classification operations*](design.md#classification-operations-dp-2vgaw)). That defines the intended result, but not what Classify does when the two *already* disagree: for example, `D` in `ui` at one level and `D/**` in `core` at another. It needs deciding only if classification operations are in scope.

## D6: staleness and concurrency

Whether a version guard is still needed now that operations name content, not positions; how writes are serialised in the server; and how a write is made atomic.

### Who else reads and writes `depend.json`

- **Fact (code).** The server is concurrent. axum serves requests on a multi-threaded tokio runtime, and each handler's work runs on the blocking pool. Two mutation requests can run at the same time unless something serialises them. `ApiState` holds only `root` and `exclusions`: there is no lock, cache or other mutable state.
- **Fact (docs).** `GET /api/analysis` and `GET /api/config` each read the file on their own, so their responses can describe different versions of it ([contract, `GET /api/analysis`](config-server-api.md#get-apianalysis-one-project-as-a-tree-its-imports-and-its-diagnostics)).
- **Fact (docs).** The language server reads each `depend.json` once, at startup, so an edit through the API doesn't reach the editor's diagnostics until it restarts ([`design.md`, *lsp*](design.md#lsp)).
- **Fact (code).** Discovery never follows symlinks: `recurse` skips a symlinked `depend.json`, so it never makes a project (`rust-libs/recurse/src/lib.rs`, `load_node`).
- Editors, Git and other `depend` processes change the file without telling the server.

### Version tokens compared

| Option | Detects | Weaknesses |
|---|---|---|
| **A hash of the file's bytes** | Any change, including formatting-only edits | A formatting-only edit causes a conflict that wasn't strictly necessary. Needs a hash function (std's `DefaultHasher` suffices) |
| **A hash of the parsed configuration** | Changes of meaning only | A write replaces the file's text, so a formatting edit made in an editor would be overwritten without a conflict |
| **The modification time** | Most writes | Not content: Git checkouts, `touch` and copy tools change it without changing content, and some filesystems have coarse resolution, possibly including mounted Windows filesystems under WSL2 (an assumption) |
| **A server-side counter** | Only writes made through this server process | Blind to editors and other processes; lost on restart |
| **The full file content,** sent back by the client | Anything | Large requests for no gain over a hash |

### Recommendation: a version token, if one is needed

This was first proposed when operations named positions, which go stale. Operations now name content, so D6 has to decide whether a guard is needed at all. If it is:

- the version is a hash of the raw bytes of `depend.json`, computed whenever the file is read, for `GET /api/config` and for a mutation, and `config/` returns it with the parsed configuration;
- std's `DefaultHasher` is enough, written as 16 hex digits and quoted as an HTTP entity tag. Its output isn't guaranteed across Rust releases, but the token only needs to compare equal for one binary, so after an upgrade the worst case is one spurious `412`. It isn't a security mechanism, so a cryptographic hash and a new dependency aren't needed;
- it travels in HTTP headers, `ETag` on responses and `If-Match` on requests, which work the same for `PUT`, `POST` and a body-less `DELETE`, and are the standard mechanism for preventing lost updates.

### Recommendation: safe writing

1. **Serialise mutations within the server**, with one `Mutex` in `ApiState`, held for the whole sequence of read, check, change, validate and write. Mutations are rare and fast, so one lock for all projects is enough.
2. **Read once.** Read the bytes, check the version if there is one, then parse those same bytes. Never re-read between the check and the change.
3. **Validate before writing.** Nothing touches the disk until the new configuration is complete and valid (D8).
4. **Write atomically with a second writer.** `config::write_depend_config` refuses to overwrite (`create_new`), deliberately, so that `depend init` never replaces a configuration ([`design.md`, *Initialisation*](design.md#initialisation)), and it stays as it is. Editing needs a second function, such as `config::replace_depend_config(root, config)`. It serialises first, writes a uniquely named temporary file in the same directory (opened with `create_new`, so two server processes can't share one), copies the original file's permissions, flushes and calls `sync_all`, then renames the file over `depend.json`. A rename within one directory is atomic, so a crash or a full disk leaves either the old file or the new one, never a partial one. Nothing beyond `std` is needed; `tempfile` is only a dev-dependency.
5. **Preserve the unrelated configuration** by changing only what the operation affects. The file's *meaning* is preserved, but its text isn't (D7).

### What stays unguaranteed

- **Editors and other processes don't take a lock.** Between the server's read and its rename there is a window of milliseconds in which an editor's save would be overwritten. A version check makes the window tiny, but can't close it without the other writer's cooperation.
- **Two `config-server` processes on the same root** don't share the in-process lock. They would see each other's completed writes through a version, but not a write in progress. An advisory file lock (`File::lock`, in std since Rust 1.89; the toolchain's version wasn't checked) could close this, and is deferred.
- **A rename replaces the file's inode,** so a hard link to `depend.json` stops being shared. A symlinked `depend.json` can't be a project, so writing through a symlink doesn't arise, short of the file being replaced by a symlink after discovery.

## D7: how operations are written into the file

Where Classify's edits land among the declarations; how Disallow splits a grouped rule; whether meaningless mentions (empty or dead declarations, rules with no pairs) are tidied away, including on Rename and Delete; what happens to the declaration that Classify empties, for example one of `depend init`'s per-file declarations; unknown keys; and formatting.

### How the configuration is read and written today

**Fact (code).** `config::load_depend_config` deserialises `depend.json` into `DependConfig` with `serde_json::from_str`. No raw text, version or cache is kept. The loader checks nothing beyond the JSON shape: an empty namespace name, an empty `patterns` list, an invalid glob, a rule naming an undefined namespace and duplicate declarations all load. `DependConfig` doesn't use `deny_unknown_fields`, so unknown keys are dropped silently.

**Fact (code).** The only writer is `config::write_depend_config`, used by `depend init`. It serialises with `serde_json::to_string_pretty` and appends a newline. Writing a loaded configuration back through `DependConfig` would therefore:

- reformat the file, with two-space indentation and one array element per line;
- write the keys in the struct's order: `specifierPolicy` (if not `any`), `folders`, `files`, `rules`;
- write absent collections as `[]`;
- drop an explicit `"specifierPolicy": "any"`, which means the same as no key;
- drop unknown keys.

Only the last can change the configuration's meaning, and only if an unknown key was meant to be something, such as a typo (`"rule"`) or a property of a future version.

### The `preserve_order` hazard

**Fact (code).** `cargo tree -e features -i serde_json` shows that `serde_json`'s `preserve_order` feature is enabled in this build, transitively, by `oxc_resolver`. depend doesn't request it. With it, `serde_json::Value` keeps object keys in their original order. That would disappear without any compiler error if an `oxc_resolver` update dropped the feature. It matters only if editing through `Value` (option c below) is chosen, and whether to declare the feature explicitly is then your call.

### Unknown keys and formatting

| Option | Unknown keys | Key order | Formatting | Cost |
|---|---|---|---|---|
| **a. Write `DependConfig` and accept the loss** | Dropped silently | Fixed order | Normalised | None |
| **b. Write `DependConfig`, and refuse files with unknown keys** (a `422` naming them) | Never lost: the write is refused | Fixed order | Normalised | Parsing once more as `serde_json::Value`, to list the top-level and item keys |
| **c. Edit as `serde_json::Value`** | Kept | Kept, today only thanks to `oxc_resolver` | Normalised | Two representations: operations navigate JSON by key name, beside the typed struct the rest of the code uses |
| **d. Format-preserving text edits** | Kept | Kept | Kept | A new dependency or a hand-written JSON span editor; the largest change |
| **e. Reject unknown keys at load time** (`deny_unknown_fields`) | A file with them fails to load everywhere | — | — | Changes the CLI's and the LSP's contract: a project that works today would fail |

**Recommendation, not decided: b, with formatting normalised.** It keeps one typed representation, never destroys anything the user wrote, and turns the silent-typo problem into a visible message at the moment it would cause harm. A file written by `depend init` or by the API never has unknown keys, so the refusal affects only hand-edited files, whose authors can fix them. The normalised formatting is the same `to_string_pretty` output that `init` produces. The file's schema doesn't change, but its formatting does on the first write, and an explicit `"specifierPolicy": "any"` is removed.

### Where the pieces would live

Not a plan, only the ownership the code's structure implies ([`architecture.md`, *Who owns what*](architecture.md#who-owns-what)). It was written for positional edits; where the operations on levels and on allowed pairs live is not decided.

- `config/`: reading the bytes (and their version, if D6 keeps one) and the atomic replace writer;
- `namespaces/`: checking that patterns compile;
- `project/`: the sequence that combines them (read, check, change, validate, write), because it is the only component allowed to call both;
- `api/`: the handlers, the mapping to headers and statuses, and the lock in `ApiState`.

## D8: validation

Which operations are refused: invalid globs; empty or whitespace names; pairs that name a namespace with no classification, which is the only way a namespace can exist before it has files; which paths may be subjects ([contract, *Open questions*](config-server-api.md#open-questions)); and a `depend.json` that is already invalid, with its status. The contract's `422` today reads "the resulting config would be invalid".

**Fact (code).** Glob patterns are compiled only during analysis (`namespaces::resolve_memberships`), which is why `GET /api/config` returns `ok` for a configuration with an invalid pattern while `GET /api/analysis` returns `failed`.

**Recommendation** (first written for positional operations; the parts about bodies, globs, duplicates and empty names still apply):

- **A malformed body** (a missing field, a wrong type, an unknown policy value) is a `400`, as the contract already says.
- **The patterns a request introduces or changes** must compile with the same `Glob::new` the analysis uses, or the request is a `422` naming the pattern. Patterns elsewhere in the file aren't rechecked, so the API can still repair a file that has a bad pattern somewhere else. The check belongs in `namespaces/`, which owns glob compilation.
- **Duplicates are allowed:** duplicate names, declarations, patterns and rules. The format allows them, and duplicate names are meaningful.
- **An empty namespace name is refused** with a `422`: it is almost certainly a mistake, and nothing can usefully refer to it. This is stricter than the loader, so it needs approval.
- **Undefined namespaces in rules are allowed,** as in the format: a misspelt name already shows up as violations.

**Deduction: a typed failure could make a broken configuration repairable.** A failure that names an invalid pattern by slot, namespace and pattern text may be enough to repair it later through Replace pattern text, without partial results. That is an input here, and to the classification of configuration states (`dp-c2mg5`).

## D9: the shape of requests and responses

Routes, methods, request and response formats, status codes, how "succeeded without change" is reported, and batches, which rewiring a relationship (a Disallow and an Allow applied together) and a form row need.

What is already fixed: projects are named by `?project=<id>`, never in a path segment ([contract, *Project ids*](config-server-api.md#project-ids)); mutations follow the conventions in [*Future mutations*](config-server-api.md#future-mutations-how-writes-will-work); handlers only adapt domain functions ([`architecture.md`, *Adding an API endpoint*](architecture.md#adding-an-api-endpoint)).

Inputs:

- **Routing styles,** from the first investigation:
  - **resources per kind of meaning** (for example classifications, pairs and namespaces), which keeps HTTP methods as a signal of intent;
  - **one operations endpoint** (`POST` with `{ "op": … }` or a list of them), which makes batches trivial and gives one place for any version check, but makes every request look the same in logs and tools, and moves the whole request vocabulary into a tagged JSON union.
- **The slot in a request:** visible in the route, as the file shows `folders` and `files` as separate keys, or a field of the body.
- **Node id or path in requests.** The contract says a file in a request is a path relative to its project. The doc comment of `src/api/api_router.rs` says clients never send filesystem paths, and the contract's own conventions say requests use the ids that queries returned.
- **Responses.** The contract says a mutation never returns query data, and the client re-runs its queries. Whether one ever should is open.
- **Fact (code): the test clients can't send bodies or headers.** `test_http::request` (`src/test_http.rs`) and the raw HTTP helper in `tests/config_server.rs` send only a method and a path.
- **The cost of refetching.** After each change the frontend refetches `GET /api/analysis`, and the backend analyses the whole project on every request. That is probably acceptable; measure it on a real project.

## D10: previews and staged changes

Read-only previews of an operation's effect, such as which files would change namespace, and whether changes can be staged and applied as one batch. It is decided with the editing safety model (`dp-9skgj`). If that model needs previews, they become part of the operation tickets' scope.

**Fact (docs).** Graph construction never sees the configuration ([`architecture.md`, *Why the stages are kept apart*](architecture.md#why-the-stages-are-kept-apart)), so the backend can run the namespace and rule stages for a hypothetical configuration against the same graph. That keeps a preview cheap and exact in the backend. A Delete is the clearest case: files that were in the namespace fall back, and their imports may start to violate rules, which the user should see before or after the change.

## Auth: a per-launch token and a `Host` check

The proposal for `dp-ypuyg-b`. Any web page you visit can send requests to `127.0.0.1`, so without a secret a malicious page could rewrite your `depend.json`.

**Recommendation:**

- The server generates a random token at startup, in `serve_config_server`, and keeps it in `ApiState`.
- The token reaches the frontend in the URL *fragment* (`http://127.0.0.1:<port>/#token=…`). Browsers never send the fragment to a server, and it doesn't end up in logs.
- The frontend reads it from `location.hash` once, then sends it on every API request as `Authorization: Bearer …`.
- A middleware on `api_router` only, not on the frontend routes, rejects requests without the right token: `route_layer(middleware::from_fn_with_state(…))`, for example in a new `api/require_token.rs`. Only `api_router`'s signature changes, plus the arguments `create_router` passes through.
- The middleware also rejects requests whose `Host` header isn't `127.0.0.1:<port>` or `localhost:<port>`, which blocks DNS rebinding.
- The server sends no CORS headers.
- The test client needs headers, at least `Authorization` and `Host`.

| Question | Why it matters |
|---|---|
| How is the token generated: a new `getrandom` dependency, or by reading `/dev/urandom`? | It needs a CSPRNG. `getrandom` is in `Cargo.lock` only through dev-dependencies, so it would become a direct dependency, which needs a reason ([`CLAUDE.md`, *No framework structure*](../CLAUDE.md#working-rules)). `/dev/urandom` is Unix-only, which is fine while only `linux-x64` is supported |
| Does the readiness line change to include `#token=…`? | That line is a contract ([`design.md`, *config-server*](design.md#config-server)). An extension will parse it, and `depend config` opens it in the browser |
| Do reads need the token too, or only writes? | Read-only endpoints leak a project's structure to any page that can guess the port. Checking every `/api` request is simpler and safer. If reads need it, every frontend client changes |
| How does the Vite dev server (`just dev-frontend`) get the token? | Its page isn't served by `config-server`, so it never sees the fragment. One option is a `--token` flag or an environment variable for development |

This is the part with the most ways to go subtly wrong, so it is worth doing with a second pair of eyes.
