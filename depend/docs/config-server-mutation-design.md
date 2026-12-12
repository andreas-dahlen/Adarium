# Config-server mutation API: design under discussion

**Working document. Status: a design under discussion, not an approved implementation specification.** It began on 2026-12-06 as an investigation and was updated the same day with the decisions agreed so far. A decision marked *Agreed* is settled for this design, but the design as a whole is still being worked out, and agreed decisions may be refined as the open ones are made. Nothing here is implemented, and the contract ([`config-server-api.md`](config-server-api.md)) is unchanged. When the design is approved, its content moves into the contract, [`design.md`](design.md) and [`architecture.md`](architecture.md), and this document can be removed.

## Why this document exists

The config server can read a project's `depend.json` (`GET /api/config`) but can't change it. The frontend is meant to edit configuration in two views: a visual editor (primary), where users assign files and folders to namespaces and connect namespaces, and a form editor (secondary) for the same settings. The contract already settles that mutations express intent rather than send a rewritten file ([*Why operations, not whole files*](config-server-api.md#why-operations-not-whole-files)). It leaves open what an operation names, where new configuration goes, and what happens to unknown keys and formatting.

The first version of this document investigated those questions against the code and recommended a structural API: editing declarations and rules by position. The discussion that followed replaced that with operations on the configuration's *meaning* (see [Agreed decisions](#4-agreed-decisions)). The structural recommendation is summarised under [Superseded recommendations](#7-superseded-recommendations), and the questions still to decide are under [Open decisions](#5-open-decisions).

Throughout, statements are marked by kind where it matters:

- **Fact (code)**: read in the source or its tests, with the file named.
- **Fact (docs)**: stated in a document, not independently confirmed.
- **Assumption**: believed but not verified.
- **Deduction**: reasoned from facts in an investigation, not tested.
- **Agreed**: a design decision made in the discussion. Settled for this design; not implemented and not in the contract.
- **Recommendation**: a design preference, not a decision.
- **Superseded**: an earlier recommendation replaced by an agreed decision.

## Status at a glance

| # | Decision | Status | In one line |
|---|---|---|---|
| D1 | [Kind of operations](#d1-one-intent-api-for-both-editors) | Agreed | One intent API over the configuration's meaning, shared by the visual and form editors; no operations on declarations or positions |
| D2 | [Reference and precedence](#d2-what-a-classification-is-and-how-precedence-is-expressed) | Agreed | A classification is slot + exact pattern text; precedence is stated relative to levels, a view of the file, not a required layout |
| D3 | [Classification operations](#d3-classification-operations) | Agreed, one detail open | Classify, Unclassify, Replace pattern text, Move level; succeed without change when the end state holds, refuse when it can't be determined |
| D4 | [Allowed-pair operations](#d4-allowed-pair-operations) | Agreed | Allow and Disallow (A, B) on the set of allowed pairs |
| D4b | [Namespace operations](#d4b-namespace-operations) | Agreed | Rename (refused if the new name is in use) and Delete; no Merge |
| D5 | [Read model](#5-open-decisions) | Open | The read-only part (the allowed pairs) is planned with the workspace's relationship layer; the editing part waits for D11 |
| D11 | [First-version scope](#5-open-decisions) | Open | |
| D6 | [Staleness and concurrency](#5-open-decisions) | Open | |
| D7 | [Encoding into the file](#5-open-decisions) | Open | |
| D8 | [Validation](#5-open-decisions) | Open | |
| D9 | [API shape](#5-open-decisions) | Open | |
| D10 | [Suggestions and previews](#5-open-decisions) | Open | |

## Contents

1. [Current implementation and constraints](#1-current-implementation-and-constraints)
2. [Relevant configuration semantics](#2-relevant-configuration-semantics)
3. [Alternatives considered in the first investigation](#3-alternatives-considered-in-the-first-investigation)
4. [Agreed decisions](#4-agreed-decisions)
5. [Open decisions](#5-open-decisions)
6. [Analysis carried forward to open decisions](#6-analysis-carried-forward-to-open-decisions)
7. [Superseded recommendations](#7-superseded-recommendations)

---

## 1. Current implementation and constraints

### How configuration is read today

**Fact (code).** `config::load_depend_config` (`src/config/load_depend_config.rs`) reads `depend.json` as a string and deserialises it into `DependConfig` with `serde_json::from_str`. There is no other representation of the file: no raw text is kept, no version or timestamp, no cache. Every caller reads from disk when it needs the configuration.

`DependConfig` has four fields:

| Field | Type | Serde behaviour |
|---|---|---|
| `specifier_policy` | `SpecifierPolicy` (`any`, `explicit`, `source`) | `default`; renamed `specifierPolicy`; skipped when serialising if `any` |
| `folders` | `Vec<NamespaceDeclaration>` | `default` (absent → `[]`); always serialised |
| `files` | `Vec<NamespaceDeclaration>` | same |
| `rules` | `Vec<NamespaceRule>` | same |

`NamespaceDeclaration` is `{ namespace: String, patterns: Vec<String> }`; `NamespaceRule` is `{ namespaces: Vec<String>, allowImports: Vec<String> }`. **Neither has an id, and the loader validates nothing beyond the JSON shape**: an empty namespace name, an empty `patterns` list, an invalid glob, a rule naming an undefined namespace and duplicate declarations all load successfully. `DependConfig` does not use `deny_unknown_fields`, so unknown keys are silently dropped.

**Fact (code).** Glob patterns are compiled only during analysis, in `namespaces::resolve_memberships` (`build_glob_set`, `Glob::new`). An invalid pattern makes `GET /api/config` return `ok` and `GET /api/analysis` return `failed`.

### How configuration is written today

**Fact (code).** The only writer is `config::write_depend_config` (`src/config/write_depend_config.rs`), used by `depend init`. It serialises with `serde_json::to_string_pretty`, appends a newline, and opens the file with `create_new`, so it can never overwrite an existing `depend.json`. That property is deliberate and specified (`design.md`, *Initialisation*). An editing writer would be a second function; [`future-ideas.md` §2.2](future-ideas.md#22-an-overwrite-writer-in-config) proposes one (`replace_depend_config`, temp file plus `rename`).

Writing a loaded config back through `DependConfig` therefore:

- reformats the file (two-space indentation, one array element per line);
- writes keys in the struct's order: `specifierPolicy` (if not `any`), `folders`, `files`, `rules`;
- writes absent collections as `[]` (a file with only `rules` gains `"folders": []` and `"files": []`);
- drops an explicit `"specifierPolicy": "any"`, which means the same as no key;
- drops unknown keys.

None of these changes the configuration's meaning except the last, and only if an unknown key was meant to be something (a typo such as `"rule"`, or a property of a future version).

### A finding about `serde_json`'s `preserve_order` feature

**Fact (code).** `cargo tree -e features -i serde_json` shows that `serde_json`'s `preserve_order` feature is enabled in this build, transitively, by `oxc_resolver`. `depend` itself doesn't request it. With that feature, `serde_json::Value` keeps object keys in their original order.

**Open point.** The contract's open question on unknown keys used to say that editing the JSON as a generic value "keeps the keys, but not their order, without enabling a `serde_json` feature". On 2026-12-10 that sentence was replaced by a reference to this document. In the current build `Value` keeps the order, but only because of a dependency's feature, which could disappear with an `oxc_resolver` update without any compiler error. Whether to declare the feature explicitly is the user's call. It matters only if editing through `Value` is chosen (see [Unknown keys and formatting](#unknown-keys-and-formatting)).

### How the API is structured

**Fact (code).** `api/api_router.rs` registers three `GET` routes (`/projects`, `/analysis`, `/config`), a JSON `405` fallback and a JSON `404` fallback. `ApiState` holds only `root` and `exclusions`: there is no per-server mutable state, no lock and no cache. Per-project endpoints take `?project=<id>`, resolved by `find_requested_project`, which re-runs discovery and compares ids exactly (`api/project_query.rs`, `api/project_id.rs`). Handlers run filesystem work in `spawn_blocking`.

Constraints that apply to any mutation endpoint:

- **No write before auth.** No endpoint may write until a per-launch token and a `Host` check exist (`api_router.rs` doc comment; `CLAUDE.md` critical reminder 7). The proposal is [`future-ideas.md` §2.1](future-ideas.md#21-auth-a-per-launch-token-and-a-host-check).
- **Project ids stay in the query string**, never in path segments, because a URL parser collapses `.` (contract §1, *Project ids*). Other path segments, such as collection names or numeric indexes, have no such problem.
- **Handlers are adapters.** The change itself belongs in `config/` (load, write) and, for glob validation, `namespaces/`, combined in `project/`, because `config/` must not analyse and `namespaces/` must not read files (`architecture.md`, *Who owns what*).
- **The test client can't send bodies or headers.** `test_http::request` sends only a method and a path (`src/test_http.rs`). Every mutation needs a body or a header, so it must be extended first. The integration tests in `tests/config_server.rs` use their own raw HTTP helper with the same limitation.
- **The server is concurrent.** axum serves requests on a multi-threaded tokio runtime, and each handler's work runs on the blocking pool. Two mutation requests can run at the same time unless something serialises them.

### Who else reads `depend.json`

**Fact (code/docs).** `GET /api/analysis` loads the config itself, inside `project::analyze_project_report`, independently of `GET /api/config`. Two responses the frontend combines can therefore come from two different versions of the file. The LSP reads each `depend.json` only at startup, twice: at initialisation (`lsp/initialize.rs`) and again in the startup analysis (`design.md`, *Commands › lsp*, which records this as a known inconsistency). Either way, an edit made through the API doesn't reach the editor's diagnostics until the language server restarts. That is an existing limitation, not something the API can fix.

**Fact (code).** Discovery never follows symlinks: `recurse` skips a symlinked `depend.json`, so it never makes a project (`rust-libs/recurse/src/lib.rs`, `load_node`). Every project's `depend.json` was a regular file when it was discovered.

### What the analysis tells a client today

These findings come from an investigation of the backend for the frontend's architecture editor (2026-12-10, reassessed the same day). They were rechecked against the code on 2026-12-12. They are the inputs to [D5](#5-open-decisions) and to the roadmap's [feature 5](roadmap.md#5-backend-support-for-the-read-only-workspace).

**Fact (code): `/api/analysis` carries the backend's resolved view of a project, from one load of `depend.json`.** `api/get_analysis` calls `project::analyze_project_report` once. The response contains:

- each file's memberships in both slots (`FileNode.namespaces`). These are exactly the memberships its imports were evaluated with, because `namespaces::resolve_namespaces` builds the memberships and the namespace edges from one map;
- each folder's own label (`FolderNode.namespace`), which is presentation only;
- the imports (`edges`);
- at most one violation per import, whose `kind` says why. An import without a violation is allowed (`architecture.md`, [*Rules and violations*](architecture.md#rules-and-violations));
- the warnings.

The domain `Violation` also carries both sides' memberships; the API leaves them out because they are the nodes'.

The contract doesn't promise the single load, or that an edge without a violation is allowed. Both hold in the code, and both follow from `design.md`'s *Rule Evaluation*. Whether the contract should state them is open: see roadmap [5.a](roadmap.md#5a-the-allowed-pairs-in-apianalysis) and *Explicit verdicts* under [*Built when a feature needs them*](roadmap.md#built-when-a-feature-needs-them).

**Fact (code): some things nothing computes.**

- **The allowed pairs.** The rules reach the frontend only through `/api/config`, in grouped form and from a separate load. The analysis can't stand in for them. A permitted import from a file in `ui` and `forms` (one per slot) to a file in `domain` shows only that `ui → domain` *or* `forms → domain` is allowed, and a pair that no import uses leaves no trace.
- **Which pairs permit an import (`permittedBy`).** `find_violations` stops at the first permitting combination and records only failures.
- **The level view, provenance and a list of the project's namespaces.** `last_match` finds the winning declaration and discards it (see [How configuration is read today](#how-configuration-is-read-today)).

**Deduction: the relationship data rests on specified semantics only.**

- The allowed pairs follow from `design.md`'s [*Rule Evaluation*](design.md#rule-evaluation). [D4](#d4-allowed-pair-operations) adds operations on them; it doesn't define them.
- A read-only slice containing only the pairs needs no compiled globs, level view, provenance or `permittedBy`.
- If the pairs come from the same load as the analysis, the frontend never combines two versions of the file, so reading needs no version token. D6 decides separately whether writes need one ([The version token](#the-version-token)).

**Deduction: a list of namespaces depends on its definition.**

- A list defined by D4b's "in use" set needs one part of [the level view](#the-level-view), dropping dead copies of patterns, and counts classifications that match no current file, which the analysis doesn't show.
- A list of the names observed in the analysis, from the memberships and later the pairs, needs nothing new. The read-only workspace uses that one (D5).
- Nothing in the read-only workspace needs the level view. It becomes an API question only if editing offers precedence, or a form that lists classifications in order (roadmap [7.a](roadmap.md#7a-decide-the-first-versions-operations)).

**Deduction: how much of a verdict the existing data explains depends on the verdict.** Each side of an import has at most two namespaces, one per slot, so there are at most four combinations of a source namespace and a target namespace.

- **Unclassified:** the violation's `kind` and the missing memberships explain it completely.
- **Forbidden** (`disallowed-import`): none of the combinations is an allowed pair. Listing them restates the backend's verdict and evaluates nothing.
- **Permitted:** at least one combination is allowed.
  - When each side has one namespace, that is the only combination.
  - When either side has two, only `permittedBy` says which one permitted the import without repeating `find_violations` in the frontend.
  - Explaining a permission would change only the output of `violations/`: each import's memberships, with their slots, already reach it.

**Deduction: a typed failure could make a broken configuration repairable.** A failure that names an invalid pattern by slot, namespace and pattern text may be enough to repair it later through [Replace pattern text](#replace-pattern-text-slot-old-new), without partial results. That is an input to [D8](#5-open-decisions) and to roadmap [6.a](roadmap.md#6a-one-classification-of-configuration-states-for-the-cli-the-lsp-and-the-api).

**Fact (docs):** because graph construction never sees the configuration, the backend can evaluate a hypothetical configuration against the same graph (`architecture.md`, [*Why the stages are kept apart*](architecture.md#why-the-stages-are-kept-apart)). That keeps consequences and previews cheap and exact in the backend.

### What the frontend has today

**Fact (code, checked 2026-12-10).** `depend-frontend/src/api/` contains `getProjects.ts`, `getAnalysis.ts` and `getConfig.ts`; nothing calls `getConfig` yet. `pages/AllProjects.tsx` lists the projects as a tree, and `pages/Project.tsx` shows one project's file tree from its analysis, read-only, with the imports drawn over it and marked by their violations. There is no configuration view and no editing UI yet. How the frontend is planned to grow is in [`depend-frontend/docs/architecture-editor-plan.md`](../depend-frontend/docs/architecture-editor-plan.md). The frontend's configuration needs are therefore known only from the planned views described in the contract (a form, and a tree with gestures), not from code. The design below is not constrained by any existing frontend behaviour.

---

## 2. Relevant configuration semantics

The identity question depends on which parts of the configuration are ordered, which can repeat, and which carry meaning. These facts come from `namespaces/resolve_memberships.rs`, `violations/find_violations.rs` and `design.md`.

### Declarations: order matters, duplicates are legal and meaningful

**Fact (code).** `last_match` iterates a collection's compiled declarations in reverse and returns the first match: the last matching declaration wins. `folders` and `files` are resolved independently. A namespace name can appear in several declarations, in one collection or both, and nothing checks for it.

Repetition is a legitimate way to express an exception. With these `folders`:

```json
[
  { "namespace": "ui",     "patterns": ["src/**"] },
  { "namespace": "shared", "patterns": ["src/shared/**"] },
  { "namespace": "ui",     "patterns": ["src/shared/widgets/**"] }
]
```

`src/shared/widgets/a.ts` is `ui`, `src/shared/b.ts` is `shared`, and `src/c.ts` is `ui`. The name `ui` names two declarations, and which one an operation means changes the result.

Even two **identical** declarations are not interchangeable. In `[A, B, A]`, where both `A`s are equal and a path matches `A` and `B`, the path belongs to `A`. Deleting the first `A` leaves `[B, A]`: still `A`. Deleting the second leaves `[A, B]`: now `B`. So neither the namespace name nor the full content identifies a declaration; only its position does.

### Patterns within a declaration: unordered

**Fact (code).** A declaration's patterns are compiled into one `GlobSet`, and `is_match` asks whether any of them matches. Their order and any duplicates make no difference. A pattern has no identity of its own that matters to the analysis.

### Rules: unordered, additive

**Fact (code).** `find_violations` allows an import when any rule whose `namespaces` contains a source namespace has an `allowImports` containing a dependency namespace. Rule order is irrelevant, duplicate rules are redundant, and two rules with the same `namespaces` are equivalent to one rule with the union of their `allowImports`. Rule names aren't validated (`design.md`, *Rule Evaluation*). Rules are effectively a set of allowed `(source namespace, target namespace)` pairs, written in a grouped form.

This has two consequences. Inserting a rule never needs a position. And operations on rules can be expressed by meaning ("allow `ui` to import `db`") without naming any rule at all, which is what [D4](#d4-allowed-pair-operations) does.

### Namespaces are names, not objects

A namespace exists only as a string that appears in declarations and rules. There is no namespace list. Renaming a declaration's `namespace` field doesn't rename it in rules, and deleting a declaration doesn't touch the rules that mention its name. Operations that act on a namespace across the whole configuration (rename, delete) are therefore different in kind from operations on one declaration, and carry their own domain questions. They are decided in [D4b](#d4b-namespace-operations).

### The specifier policy: a singleton with a default

**Fact (code).** One project-level value, defaulting to `any`, and omitted from the file when `any`. Setting it to `any` and removing it are the same thing.

---

## 3. Alternatives considered in the first investigation

> **Superseded in part.** This comparison assumed structural operations on declarations and rules, which [D1](#d1-one-intent-api-for-both-editors) replaced. It is kept because the identity comparison explains why [D2](#d2-what-a-classification-is-and-how-precedence-is-expressed) doesn't use indexes, names or full content, and the version-token comparison is input to [D6](#5-open-decisions).

### Resource model

**A. Collections as resources under `/api/config`** (`/api/config/folders`, `/api/config/files`, `/api/config/rules`, each item addressed by position, plus the singleton `/api/config/specifier-policy`). It mirrors `depend.json`'s own top-level keys, so a reader who knows the file knows the URLs. It keeps `folders` and `files` visibly separate, which matches their independent resolution. It has no natural place for namespace-wide operations, which would need operation routes later.

**B. Namespace-centric resources** (`/api/namespaces/{name}`, with its declarations and rules beneath). It matches how users talk ("the `ui` namespace"), but a name doesn't identify a declaration (see [Declarations](#declarations-order-matters-duplicates-are-legal-and-meaningful)), spans both collections and rules, and has no order. It suits later whole-namespace operations, not item editing.

**C. A single operations endpoint** (`POST /api/config/operations` with `{ "op": "insert-declaration", … }`, or a list of them). It makes batches trivial and gives one place for the version check. It gives up HTTP methods as a signal of intent, makes every request look the same in logs and tools, and moves the whole request vocabulary into a tagged JSON union.

**D. Whole-collection or whole-config replacement** (`PUT /api/config/folders` with the full array, or `PUT /api/config`). Simple, and it solves reordering in one call. But the frontend computes the result, which is exactly what the contract rules out: an edit made in an editor in the meantime is overwritten, and intent is lost.

### Shared or separate shapes for `folders` and `files`

Both collections hold the same type (`NamespaceDeclaration`) with the same ordering semantics; they differ only in which paths they apply to (files only, versus files and, for presentation, directories). Options:

- **Two route families with identical shapes** (`/folders`, `/files`). The collection is visible in the URL, as in the file. Both can share one handler that takes the collection as a fixed enum.
- **One generic route** (`/declarations?collection=folders`). Fewer route strings, but it hides a distinction the user sees in the file, and the query string is otherwise used only for the project.

### Identity of a declaration or rule

| Option | Added before the target | Target removed | Collection reordered | Target changed | Duplicates | Stale frontend state |
|---|---|---|---|---|---|---|
| **Array index** | Index now names the previous item: the wrong one is changed silently | Index names the next item, or is out of range | Index names whatever moved there | Still found; the change is applied to the new content | Fully addressable | Silently wrong without a precondition |
| **Namespace name** | Unaffected | Not found, or matches another declaration with the same name | Unaffected | A rename makes it unfindable | **Ambiguous**: cannot name one of several | Ambiguity, not staleness, is the problem |
| **Pattern contents** | Unaffected | Not found, or matches another declaration with the same pattern | Unaffected | Changing the pattern makes it unfindable | Ambiguous: patterns can repeat across declarations | Patterns are what the user edits, so the key changes during an edit |
| **Full content** (name + patterns) | Unaffected | Not found | Unaffected | Not found | **Ambiguous, and identical duplicates are not interchangeable** (see [Declarations](#declarations-order-matters-duplicates-are-legal-and-meaningful)) | Detects item changes, not context changes |
| **API ids derived from position + content** (a hash) | Id changes, so not found | Not found | Not found | Not found | Distinct by position | Safe for the item, but blind to changes elsewhere that alter the item's meaning (a new declaration inserted after it now overrides it) |
| **API ids held in server memory** | The server must notice external edits and re-map ids by diffing, which is guesswork | same | same | same | Distinct | Lost on restart; each server process has its own ids; two clients of one process share them |
| **Persistent ids in `depend.json`** | Unaffected | Not found | Unaffected | Found | Distinct, if ids are unique | Robust, but see below |

Notes on the last three:

- **Derived ids** are an encoding of "index plus expected content". They give per-item conflict detection, which tolerates unrelated concurrent edits. But declarations are order-dependent: an edit to one declaration is meant in the context of the declarations around it, which a per-item check doesn't protect. They also add an opaque value to every item of every response.
- **In-memory ids** can't stay meaningful across requests without the server tracking the file, and the file changes outside the server (editors, Git, other `depend` instances). They need state the API deliberately doesn't have.
- **Persistent ids** would change the file format, which is ruled out. They would also have to be generated for every hand-written and `init`-written file, survive copy and paste (which duplicates them) and be validated. They are the only option that keeps identity across an external reorder, which is not a goal here.

**The key observation:** every option except persistent ids is either ambiguous or fragile on its own. Position is the only option that is never ambiguous, and its one weakness, staleness, is exactly what a version precondition on the whole file removes. If the file is byte-for-byte what the client read, an index means what the client saw; if not, the request is refused before any index is interpreted.

### Version tokens

| Option | Detects | Weaknesses |
|---|---|---|
| **Hash of the file's bytes** | Any change, including formatting-only edits | Formatting-only edits cause a conflict that wasn't strictly necessary. Needs a hash function (std's `DefaultHasher` suffices; see [The version token](#the-version-token)) |
| **Hash of the parsed config** | Changes of meaning only | Two files that parse identically get the same version, but writing replaces the file's text, so a formatting edit in an editor would be overwritten without a conflict |
| **Modification time** | Most writes | Not content: Git checkouts, `touch` and copy tools change it without changing content, and some filesystems have coarse resolution. The user works under WSL2, where timestamps on mounted Windows filesystems are less reliable (assumption) |
| **Server-side counter** | Only writes made through this server process | Blind to editors and other processes; lost on restart |
| **The full file content** sent back by the client | Anything | Large requests for no gain over a hash |

---

## 4. Agreed decisions

These decisions were made one at a time in the design discussion on 2026-12-06. Each records what was decided, its exact semantics and edge cases, and the reasoning later decisions rely on. They define the API's behaviour, not its routes or request formats, which are [D9](#5-open-decisions).

Constraints settled before the discussion still hold:

- Requests express intent and never carry a rewritten `depend.json` (contract §5).
- No endpoint writes until the per-launch token and `Host` check exist (`CLAUDE.md`, critical reminder 7).
- Projects are named by `?project=<id>` (contract §1).
- The `depend.json` format and its semantics don't change: no ids, no namespace registry.

### D1: one intent API for both editors

**Agreed.** The frontend changes the configuration only through operations that describe changes to its *meaning*. The same operations serve the visual editor and the form editor. There are no operations on declarations or their positions, and no escape hatch to them.

Read for meaning, a `depend.json` says four kinds of thing:

1. **Classifications:** paths matching pattern P belong to namespace N, in the file slot (`files`) or the folder slot (`folders`). The two slots are resolved independently, so the slot is part of the meaning.
2. **Precedence:** which classification wins when classifications in one slot overlap.
3. **Allowed pairs:** namespace A may import namespace B.
4. **The specifier policy.**

Declarations and their order are how the file encodes 1 and 2; rules are how it encodes 3.

**Why.**

- Every editing task in both editors maps onto these. The visual editor's "assign this file" or "assign this folder" is a classification whose pattern the backend builds. Connecting two namespaces is an allowed pair. A form row is a classification or a pair.
- Every task that the effective model (today's per-file memberships) can't show is one of three things. It may be expressible as a classification, for example a pattern for files that don't exist yet, or a cross-cutting one such as `**/*.test.ts`. It may be a matter of precedence, which [D2](#d2-what-a-classification-is-and-how-precedence-is-expressed) expresses in terms of meaning. Or it is impossible in the format anyway: removing one file from a namespace when a glob covers it can't be written, because there is no negation.
- So an escape hatch to declarations would only have bought control over precedence, and D2 provides that without positions.

**Consequences.** Operations name things by content, never by position, so a stale client can't apply an edit to the wrong item (how much staleness still matters is [D6](#5-open-decisions)). The backend decides how meaning is laid out in the file ([D7](#5-open-decisions)). The frontend needs more to read than today's endpoints provide ([D5](#5-open-decisions)).

**Rejected:** structural item operations by index (the first investigation's recommendation, see [Superseded recommendations](#7-superseded-recommendations)); intent operations plus declaration operations as an escape hatch; a structural API for the form editor beside an intent API for the visual editor; a generic JSON Patch on the document.

### D2: what a classification is, and how precedence is expressed

**Agreed.**

- A classification is identified by its **slot and its exact pattern text**. Patterns are compared as text. Equivalent globs, such as `src/*` and `src/**` (which match the same paths today, `design.md`, *Glob Syntax*), are different classifications, and the backend doesn't try to detect equivalence.
- Precedence is expressed **relative to the level containing a referenced pattern**.
- Levels are a **semantic view** of the existing configuration. The file is not required to be rewritten into that shape.

#### The level view

**Fact (code).** These rewrites of a slot never change any path's result. They follow from `last_match` (the last matching declaration wins) and `build_glob_set` (a declaration's patterns are combined into one set), both in `namespaces/resolve_memberships.rs`:

1. Reordering or repeating patterns inside a declaration.
2. Merging adjacent declarations with the same namespace, or splitting one into adjacent pieces.
3. Removing a pattern that appears again later in the same slot. Every path the earlier copy matches is also matched by the later one, so the earlier copy can never win.
4. Removing a declaration with no patterns.

Swapping declarations with *different* namespaces can change meaning when their patterns overlap. That can't be decided reliably for arbitrary globs, so their order is always treated as meaningful.

Applying rewrites 1–4 gives a slot's **level view**:

- an ordered list of levels, lowest precedence first;
- each level has one namespace and a set of patterns;
- adjacent levels have different namespaces;
- each pattern text appears at most once in the slot.

It has exactly the meaning of the file. For example, these `folders`, in file order:

```json
[
  { "namespace": "ui",     "patterns": ["src/**"] },
  { "namespace": "ui",     "patterns": ["lib/**"] },
  { "namespace": "shared", "patterns": ["src/shared/**"] },
  { "namespace": "ui",     "patterns": ["src/shared/widgets/**", "lib/**"] }
]
```

have this level view:

| Level | Namespace | Patterns |
|---|---|---|
| 1 (lowest) | `ui` | `src/**`: the first two declarations merge, and their `lib/**` is dropped because it appears again above |
| 2 | `shared` | `src/shared/**` |
| 3 (highest) | `ui` | `src/shared/widgets/**`, `lib/**` |

What the view leaves out has no meaning to `depend`: how patterns are grouped into declarations, dead copies of patterns, the order of patterns inside a declaration, and declarations without patterns. An empty declaration therefore doesn't make a namespace visible. A namespace appears only through its classifications or the pairs that mention it.

#### Why this unit

- **A whole declaration as the unit** would make references fragile, because any change to its pattern set breaks them. Identical declarations would be ambiguous, and the grouping of patterns, which rewrite 2 shows has no meaning, would become part of the API.
- **Precedence relative to a single pattern** is ambiguous: a level's patterns are unordered, so "directly below Q" doesn't say where Q's level-mates go.
- **Slot + pattern text** is unique in the level view, and the level is exactly the unit that precedence acts on. No ids and no registry are needed: the references are texts the user already sees in the file.

### D3: classification operations

**Agreed**, apart from one detail marked open below. Four operations: Classify, Unclassify, Replace pattern text and Move level.

#### Subjects: a pattern or a path

Classify and Unclassify take either a pattern or a path. The backend turns a path into patterns, so the frontend never builds a glob:

- **A file** becomes its escaped literal (`globset::escape`, as `depend init` writes it in `generate_file_declarations`). A literal matches only that file.
- **A directory** `D` becomes `D` and `D/**` in `folders`: `D` labels the directory node itself and `D/**` everything below it (`design.md`, *Glob Syntax*). In `files` it becomes `D/**` only, because a bare `D` would match a file named `D`.

#### Placement

Wherever an operation places a pattern, the placement is one of:

- **top**;
- **bottom**, for catch-all defaults such as `app: **`;
- **above the level containing Q**;
- **below the level containing Q**,

where Q is a pattern in the same slot. If the level next to that place has the same namespace, the pattern joins it, which is equivalent in meaning. An anchor that doesn't exist is refused, never guessed.

#### Classify (slot, subject, namespace, placement)

Sets the namespace and, optionally, the placement. One operation adds, recolours or moves a classification.

| Pattern | Namespace | Placement | Result |
|---|---|---|---|
| New | — | none | **Top.** If the top level already has that namespace, the pattern joins it |
| Existing | same | none | **Keeps its level.** Nothing changes |
| Existing | different | none | **Leaves its level and forms a new level directly above its former level-mates.** If it was alone in its level, that level changes namespace in place. If the level directly above already has the new namespace, the pattern joins it. Its precedence against every other level is unchanged |
| Any | any | explicit | **The explicit placement applies.** An existing pattern is first taken out of its level, then placed |

Rules that complete the table:

- **Anchors are resolved after the placed pattern has been taken out.** Taking a pattern out can merge two levels: in `[ui{a}, core{P}, ui{b}]`, removing `P` leaves one level `ui{a, b}`, so "above the level containing `a`" means above that merged level. That is the only consistent reading, because `a` and `b` mean the same once nothing separates them.
- **An anchor equal to the placed pattern is refused.**
- **A directory's two patterns are placed as one unit**, following the rules for `D/**`, the pattern that classifies the files. Otherwise the folder and its files could end up at different levels.
- **Classifying an existing pattern moves it**; it never adds a second, dead copy. For example, in a file written by `depend init`, classifying `src/a.ts` as `ui` changes the classification of `{ "namespace": "src/a.ts", "patterns": ["src/a.ts"] }`. What happens to the emptied declaration in the file is [D7](#5-open-decisions).

**Open detail.** It is not yet decided what Classify does when a directory's `D` and `D/**` *already* exist with different namespaces or at different levels, for example `D` in `ui` at one level and `D/**` in `core` at another. "Placed as one unit" defines the intended operation, but not how such an existing conflict is reconciled. It is listed under [Open decisions](#5-open-decisions).

**Why the default for an existing pattern.** Suppose level `ui` holds `{src/**, src/ui/**}`. Recolouring `src/ui/**` to `core` should make the `src/ui` files `core`, so the pattern has to beat `src/**`: it goes directly above its former level-mates. It still loses to every level that was above it and still beats every level below. When that isn't what's wanted, the caller gives a placement. Recolouring `src/**` to `core` "below the level containing `src/ui/**`" keeps `src/ui` in `ui`.

#### Unclassify (slot, subject)

Removes the classification: every copy of the pattern text in the slot.

- Files it classified **fall back** to the next matching classification. That may be a glob in the same namespace or another, so removing a file's own literal doesn't guarantee the file loses its namespace.
- Removing one file from a namespace when a glob covers it can't be expressed in the format, because there is no negation. The read model ([D5](#5-open-decisions)) is where the UI learns whether a file has a pattern of its own.

#### Replace pattern text (slot, old, new)

Changes a pattern's text, keeping its namespace and its level. This is the form editor's "fix a typo in a glob".

| Situation | Result |
|---|---|
| New text is nowhere in the slot | Accepted: the new text takes the old one's place |
| New text is already in the old text's level | Accepted: the requested end state already holds |
| New text is at a different level or has a different namespace | **Refused.** One of the two classifications would have to give way silently |
| Old text isn't in the slot | **Refused.** "The old text's level" is undefined |

#### Move level (the level containing Q, placement)

Moves a whole level, so that a level with several patterns never moves one pattern at a time through intermediate states that reclassify files.

- The moved level is taken out before the anchor is resolved, as with Classify.
- **An anchor that is a pattern of the level being moved is refused.** This follows from the agreed rules: once the level is taken out, the anchor no longer exists, and a missing anchor is refused. It parallels Classify's refusal of a self-anchor.

#### The general rule

This applies to every operation, including those in D4 and D4b:

> An operation **succeeds without change** when its requested end state already holds. It is **refused** when its end state can't be determined from the current configuration.

The refusals so far are: an anchor that doesn't exist (including an anchor inside the moved level), a Replace whose old text is missing or whose new text conflicts, and a Rename to a name in use ([D4b](#d4b-namespace-operations), a deliberate exception made for safety). Every refusal means "your request refers to something that isn't there, or conflicts".

**Unclassify of an absent pattern succeeds without change.** An earlier proposal refused it, to tell the user that a file is covered by a glob. That was dropped for three reasons:

- it would mostly fire on stale clients, which would get an error for exactly the state they wanted;
- it didn't deliver its message reliably, since removing a literal doesn't guarantee a file loses its namespace either;
- the information belongs in the read model, before the gesture.

Whether a response reports "nothing changed" is [D9](#5-open-decisions).

#### Not included

- Unassigning a file covered by a glob: impossible in the format.
- Changing a whole level's namespace in one step: recolour its patterns instead.
- Operations on a namespace across the whole configuration: [D4b](#d4b-namespace-operations).

### D4: allowed-pair operations

**Agreed.** Two operations: **Allow (A, B)** and **Disallow (A, B)**.

- **Rules mean a set of pairs.** An import is allowed when any rule has a source namespace in `namespaces` and a target namespace in `allowImports` (`violations/find_violations.rs`). Order doesn't matter, duplicates add nothing, and grouping is a compact notation: `{ "namespaces": ["ui", "api"], "allowImports": ["shared", "db"] }` means the four pairs `ui → shared`, `ui → db`, `api → shared` and `api → db`.
- **Both succeed without change** when the pair is already in the requested state. Neither refers to anything that could be missing, so neither is ever refused because a client is stale.
- **Disallow removes exactly the named pair and no other.** Disallowing `ui → db` in the example keeps the other three pairs; in the file that means splitting the grouped rule. The splitting is [D7](#5-open-decisions).
- A self-import (`ui → ui`) is an ordinary pair.
- **Several changes at once**, such as a form row, are a matter of batching ([D9](#5-open-decisions)), not a separate operation. A "set A's allowed imports to {…}" replace was rejected: a client that read A's targets before another client added one would remove that pair without knowing.
- Whether a pair may name a namespace that has no classification is [D8](#5-open-decisions).
- **Agreed (2026-12-10, the editor roadmap's review): pairs, not rules, identify a relationship in answers about permission.** A later answer to "which relationships permit this import" (`permittedBy`) refers to pairs `(A, B)` and the slot on each side, never to rules, which have no identity.

### D4b: namespace operations

**Agreed.** Two operations: **Rename (N → M)** and **Delete (N)**. **Merge is not part of the operation set.**

There is no registry: a namespace exists only where its name is used. **"In use" is judged on the semantic view:**

- A name is in use if it is the namespace of a classification in either slot's level view, or the source or target of an allowed pair, whether or not any file currently matches it. So `future/**` → `M`, a pair `M → shared` with no classification of `M`, and a self-pair `M → M` all count.
- Mentions without meaning don't count: a declaration with no patterns, a declaration whose patterns are all dead copies, and a rule with an empty partner list (`{ "namespaces": ["M"], "allowImports": [] }` produces no pairs).
- Names are compared exactly and case-sensitively, as `find_violations` does: `ui` and `UI` are different names.

#### Rename (N → M)

Replaces N with M in every classification of both slots and in every pair: `N → X` becomes `M → X`, and `N → N` becomes `M → M`.

- **Refused if M is in use.** Renaming into a used name would merge two namespaces, and that can't be undone, because nothing records which files or pairs were N's. A typo hitting an existing name would silently fuse them. This is a deliberate exception to the general rule, made for safety.
- **Succeeds without change** if N isn't in use (so repeating a completed rename is harmless), or if N equals M.
- **Precedence is fully preserved.** Because M isn't in use, every level keeps its position and patterns. N's levels stay separated by the same levels of other namespaces, so no level becomes adjacent to another level with the same namespace, and **Rename never merges levels**. Every rule still applies to the same files under the new name.

#### Delete (N)

Removes every classification of N in both slots and every pair with N as source or target, including `N → N`.

- **Succeeds without change** if N isn't in use.
- Removing N's levels may make neighbouring levels with the same namespace adjacent: `[ui, N, ui]` becomes one `ui` level. That is equivalent in meaning, and every other level keeps its relative precedence.
- Files that were N **fall back** to the next matching classification, or to none, so their imports may start violating rules. The user should see this, for example in a preview ([D10](#5-open-decisions)) or in the re-fetched analysis.

Whether the backend also rewrites meaningless mentions of a name (empty or dead declarations, rules with no pairs) on Rename or Delete is [D7](#5-open-decisions).

#### Merge, if it is ever added

Not planned. If it were added, its meaning would be: substitute the name, keep the order of levels, and merge only levels that become adjacent and share a namespace.

---

## 5. Open decisions

**Nothing in this section is decided.** It lists the remaining decisions in the order they are planned to be taken, with what each covers and the inputs already in this document. The first-version scope (D11) comes before the write-path decisions (D6–D9), so that those need deciding only for what is in scope. That order is owned by the root [roadmap](roadmap.md#7-configuration-editing-api): its ticket 7.a decides the operations part of the scope, and tickets 7.b–7.e build the write path. The editor part of D11 is the frontend roadmap's [step 6](../depend-frontend/docs/architecture-editor-roadmap.md#step-6-decide-the-editing-scope).

| # | Decision | Covers | Depends on | Inputs |
|---|---|---|---|---|
| D5 | Read model | What the frontend reads in order to show the configuration and issue the operations, and how this relates to `GET /api/config` and `/api/analysis`. In three parts: **already delivered:** effective memberships (`FileNode.namespaces` in `/api/analysis`); **read-only relationship data:** the allowed pairs, planned in `/api/analysis` from the same load when the workspace's relationship layer is built (*Agreed (2026-12-10):* the pairs only, with no list of namespaces, computed from one definition shared with `find_violations`; the facts and deductions behind it are in [What the analysis tells a client today](#what-the-analysis-tells-a-client-today)) (root roadmap [5.a](roadmap.md#5a-the-allowed-pairs-in-apianalysis)); **editing:** each slot's level view, the names in use (D4b) and which classification gives each file its namespace (provenance), decided as far as D11's scope needs them | D2–D4b; the editing part also D11 | Provenance isn't computed today: `last_match` discards the winning declaration ([How configuration is read today](#how-configuration-is-read-today)). `/api/analysis` loads the configuration separately from `/api/config` ([Who else reads `depend.json`](#who-else-reads-dependjson)). The read-only namespace selector lists the names observed in memberships and allowed pairs, not D4b's "in use" (root roadmap, [*Built when a feature needs them*](roadmap.md#built-when-a-feature-needs-them)) |
| D11 | First-version scope | Which operations and which editor experiences (visual, form) belong to the first version, so that D3's open detail and D6–D9 are decided only as far as that scope needs them | D1–D4b; informed by D5's first slice and by experience with the read-only workspace | The questions listed in root roadmap [7.a](roadmap.md#7a-decide-the-first-versions-operations) (operations) and the frontend roadmap's [step 6](../depend-frontend/docs/architecture-editor-roadmap.md#step-6-decide-the-editing-scope) (editor experiences); [`future-ideas.md` §2](future-ideas.md#2-editing-dependjson-from-the-frontend) for proposals |
| D3 (detail) | Directory patterns that already disagree | What Classify does with a directory subject when `D` and `D/**` already exist with different namespaces or at different levels | D3; only if D11 puts classification operations in scope | [D3: Classify](#classify-slot-subject-namespace-placement) |
| D6 | Staleness and concurrency | Whether a version guard is still needed now that operations reference content; serialising writes in the server; atomic writes | D3–D5, D11 | [Version tokens](#version-tokens), [The version token](#the-version-token), [Safe writing](#safe-writing) |
| D7 | Encoding into the file | Where Classify's edits land among declarations; how Disallow splits grouped rules; whether meaningless mentions (empty or dead declarations, rules with no pairs) are tidied away; unknown keys; formatting | D3–D4b, D11 (only the operations in scope) | [Unknown keys and formatting](#unknown-keys-and-formatting), [the `preserve_order` finding](#a-finding-about-serde_jsons-preserve_order-feature), [How configuration is written today](#how-configuration-is-written-today) |
| D8 | Validation | Invalid globs; empty or whitespace names; pairs naming namespaces without classifications (the only way a namespace can exist before it has files); which paths may be subjects; a `depend.json` that is already invalid | D3–D4b, D11 | [Validation](#validation-what-makes-an-operation-refused); the contract's open question on which file paths a request may name |
| D9 | API shape | Routes, methods, request and response formats, status codes, how "succeeded without change" is reported, batching | all of the above | The contract's mutation conventions (§5); [Superseded recommendations](#7-superseded-recommendations) for the earlier route design |
| D10 | Suggestions and previews | Read-only previews of an operation's effect (which files would change namespace); suggestions as proposed operations | D5. If D11 puts previews in the first version, D10 is decided together with D9 | [Suggestions](#suggestions) |

---

## 6. Analysis carried forward to open decisions

These subsections come from the first investigation, which assumed structural operations addressed by position. They are kept as input for the open decisions. **Their recommendations are unresolved proposals, not decisions.** Each starts with a note saying which open decision it feeds and which parts no longer apply.

### The version token

> **Input to [D6](#5-open-decisions); unresolved.** The original proposal made a whole-file version mandatory because indexes go stale. Operations now reference content ([D2](#d2-what-a-classification-is-and-how-precedence-is-expressed)), so D6 has to decide whether a version guard is needed at all.

**Recommendation.**

- The version is a hash of the raw bytes of `depend.json`, computed whenever the file is read for `GET /api/config` and for a mutation. `config/` returns it alongside the parsed config.
- std's `DefaultHasher` is sufficient, written as 16 hex digits and quoted as an HTTP entity tag. Its output is not guaranteed across Rust releases, but the token only needs to compare equal for one binary; after an upgrade the worst case is one spurious `412`. It isn't a security mechanism (the token in [`future-ideas.md` §2.1](future-ideas.md#21-auth-a-per-launch-token-and-a-host-check) is), so a cryptographic hash and a new dependency aren't needed.
- It travels in HTTP headers, `ETag` on responses and `If-Match` on requests, not in JSON bodies. A header works the same for `PUT`, `POST` and body-less `DELETE`, and it is the standard mechanism for exactly this ("lost update" prevention), so it needs little explanation. `test_http` needs header support for the auth token anyway.
- `If-Match` is required on every mutation, including the specifier policy. For a singleton a lost update is barely a concern, but one rule for all mutations is simpler to document, implement and test. Making it optional for the policy is a reasonable alternative.

### Safe writing

> **Input to [D6](#5-open-decisions); unresolved.** Serialising writes, reading once, validating before writing and writing atomically don't depend on positions. References to `If-Match` and index ranges belong to the superseded design; "the targeted field or item" now means the edits [D7](#5-open-decisions) defines.

**Recommendation for the first implementation:**

1. **Serialise mutations within the server.** A single `Mutex` in `ApiState`, held for the whole read, check, change, validate and write sequence. Without it, two concurrent requests with the same `If-Match` could both pass the check and the second would overwrite the first. Mutations are rare and fast, so one lock for all projects is enough.
2. **Read once.** Read the bytes, hash them, compare with `If-Match`, then parse those same bytes. Never re-read between check and change.
3. **Validate before writing.** Body shape, index range, new patterns, empty names. Nothing touches the disk until the new config is complete and valid.
4. **Write atomically.** Serialise first, write to a uniquely named temporary file in the same directory (opened with `create_new`, so two server processes can't share one), copy the original file's permissions, flush and `sync_all`, then `rename` over `depend.json`. A crash or a full disk leaves either the old file or the new one, never a partial one. This is the writer [`future-ideas.md` §2.2](future-ideas.md#22-an-overwrite-writer-in-config) proposes, plus the unique name and the permissions.
5. **Preserve unrelated configuration** by changing only the targeted field or item in the parsed config. The rest of the file's *meaning* is preserved. Its text is not: see the next section.

**What remains unguaranteed, and why that is acceptable for now:**

- **Editors and other processes don't take a lock.** Between the server's read and its `rename` there is a window of milliseconds in which an editor's save would be overwritten. The version check makes this window tiny but can't close it without cooperation from the other writer.
- **Two `depend config-server` processes on the same root** don't share the in-process lock. They detect each other's completed writes through the version, but not a write in progress. An advisory file lock (`File::lock`, in std since Rust 1.89; the toolchain version wasn't checked) could close this, and is deferred.
- `rename` replaces the file's inode, so a hard link to `depend.json` would stop being shared. A symlinked `depend.json` can't be a project (see [Who else reads `depend.json`](#who-else-reads-dependjson)), so the case of writing through a symlink doesn't arise, short of the file being replaced by a symlink after discovery.

### Unknown keys and formatting

> **Input to [D7](#5-open-decisions); unresolved.** Independent of the operation model, so it applies unchanged.

Every write goes through some representation of the file, and that choice decides what survives.

| Option | Unknown keys | Key order | Formatting | Cost |
|---|---|---|---|---|
| **a. Write `DependConfig`, accept the loss** | Dropped silently | Fixed order | Normalised | None |
| **b. Write `DependConfig`, refuse files with unknown keys** (`422` naming them) | Never lost: the write is refused | Fixed order | Normalised | Parse once more as `serde_json::Value` to list the top-level and item keys |
| **c. Edit as `serde_json::Value`** | Kept | Kept, today only thanks to `oxc_resolver` (see [the finding above](#a-finding-about-serde_jsons-preserve_order-feature)); declare the feature to rely on it | Normalised | Two representations: mutations navigate JSON by key name, beside the typed struct the rest of the code uses |
| **d. Format-preserving text edits** | Kept | Kept | Kept | A new dependency or a hand-written JSON span editor; the largest change |
| **e. Reject unknown keys at load time** (`deny_unknown_fields`) | A file with them fails to load everywhere | — | — | Changes the CLI and LSP contract: a project that works today would fail |

**Recommendation: b, with formatting normalised (accepted).** It keeps one typed representation, never destroys anything the user wrote, and turns the silent-typo problem into a visible message at the moment it would have caused harm. A file written by `depend init` or by the API itself never has unknown keys, so the refusal only affects hand-edited files, whose author can fix them. The normalised formatting is the same `to_string_pretty` output `init` produces.

**Implication for the format:** none. The file's schema doesn't change. Its formatting does on the first write, and an explicit `"specifierPolicy": "any"` is removed.

### Where the pieces would live

> **Input to [D7](#5-open-decisions) and later implementation; unresolved.** Written for item edits. With D3–D4b, the domain functions become the operations on the level view and on pairs, and the version handling depends on D6. The ownership split between `config/`, `namespaces/`, `project/` and `api/` still applies.

Not a plan, only the ownership the code's structure implies (`architecture.md`, *Who owns what*):

- `config/`: reading the bytes and their version together; the atomic replace writer; the pure item edits on `DependConfig` (insert, replace, remove, set policy).
- `namespaces/`: checking that patterns compile.
- `project/`: the sequence that combines them (read, check version, edit, validate, write), because it is the only component allowed to call both.
- `api/`: the handlers, the `If-Match`/`ETag` mapping, the lock in `ApiState`, and status mapping.

### Validation (what makes an operation refused)

> **Input to [D8](#5-open-decisions); unresolved.** Written for the structural operations: "body shape", "declaration" and "rule" refer to that design. The glob check, duplicates and empty names still apply to classifications and pairs; whether a pair may name an unclassified namespace is open.

**Recommendation:**

- **Body shape** (missing field, wrong type, unknown policy value): `400`, as the contract already says for an invalid body.
- **Glob patterns** introduced or changed by the request must compile with the same `Glob::new` the analysis uses; otherwise `422` naming the pattern. Patterns elsewhere in the file are not re-checked, so a user can still use the API to fix a file that already has a bad pattern somewhere else. The check belongs in `namespaces/` (it owns glob compilation); `project/` calls it.
- **Duplicates are allowed**: duplicate namespace names, duplicate declarations, duplicate patterns, duplicate rules. The file format allows them, and duplicate names are meaningful.
- **Empty values.** An empty `patterns` list and empty rule lists are allowed (the format allows them, and a placeholder is a normal step while editing). An empty `namespace` string is refused with `422`: it is almost certainly an input mistake, and nothing can refer to it usefully. This is the one rule stricter than the loader, so it needs approval.
- **Undefined namespaces in rules** are allowed, as in the format: a misspelt name already shows up as violations (`design.md`, *Rule Evaluation*).

### Suggestions

> **Input to [D10](#5-open-decisions); unresolved.** "A route, a body and the version" and "the same `If-Match`" belong to the superseded design; with D1, a suggestion would be a proposed intent operation.

**Recommendation.** Suggestions are never resources and never applied by the server on its own. A suggestion is a *proposed mutation request*: a route, a body and the version of the config it was computed from. It is shown to the user, and applying it is the same mutation request any form would send, with the same `If-Match`. There is no "accept suggestion 7" endpoint, which would need server-side state.

Where a suggestion is computed depends on what it needs:

- **From data the frontend already has**, it can be computed in the frontend. Example: a `disallowed-import` violation on an edge whose ends are in `ui` and `db` suggests "add a rule `ui` → `db`", prefilled in the rule form. The namespaces come from `/api/analysis`; nothing about globs is computed.
- **From depend's semantics** (which declarations a path matches, the escaped literal pattern for one file, what a change would do to violations), it must come from the backend, as a read-only response, because the contract keeps semantics out of the frontend. Such endpoints (for example a preview or dry run of a mutation) are deferred until a concrete UI needs one.

---

## 7. Superseded recommendations

The first version of this document (2026-12-06) recommended a structural API. The agreed decisions replaced it. This summary keeps the reasoning traceable:

| First recommendation | Replaced by |
|---|---|
| `depend.json`'s top-level keys as REST resources (`/api/config/folders`, `/api/config/files`, `/api/config/rules`, each item at `/{index}`, plus `/api/config/specifier-policy`) | [D1](#d1-one-intent-api-for-both-editors): no operations on declarations or positions. Routes are [D9](#5-open-decisions) |
| Identify a declaration or rule by collection and array index, made safe by a mandatory whole-file version (`ETag` / `If-Match`, `412` when stale, `428` when missing) | [D2](#d2-what-a-classification-is-and-how-precedence-is-expressed): slot + pattern text, precedence by level. Whether any version guard remains is [D6](#5-open-decisions) |
| Insert a declaration at an optional position, replace a whole declaration or rule, delete one | [D3](#d3-classification-operations) and [D4](#d4-allowed-pair-operations) |
| Semantic operations (allow an import, assign a path, rename or delete a namespace) deferred until a tree view existed | Now the core of the API: D3, D4 and [D4b](#d4b-namespace-operations) |
| A future `PATCH`, a move operation and pattern sub-resources on the item routes | No longer applicable; Move level and Replace pattern text are part of D3 |

The comparison in [Identity of a declaration or rule](#identity-of-a-declaration-or-rule) still explains why indexes, namespace names and full declaration content were rejected as references.
