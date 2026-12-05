# Future ideas

**Status: exploratory.** Nothing in this document is approved, specified or implemented. Current behaviour is defined by `design.md`, the API contract (`docs/config-server-api.md`) and the code. An idea here becomes work only after its investigation is done and a decision is recorded elsewhere.

## Contents

1. Intuitive directory patterns

---

## 1. Intuitive directory patterns

### The concern

A user who writes `src` reasonably expects it to classify the `src` directory and its contents. Matching only the directory node isn't useful, because namespaces exist mainly to classify files.

Today's globs don't work that way, and the folder namespaces shown on `/api/analysis` folder nodes make the gap visible. With `branch/newBranch/**`, every folder below `branch/newBranch` is labelled, but `branch/newBranch` itself isn't.

### Current behaviour

Verified against the locked `globset` 0.4.21 source and its own tests. Patterns are compiled with `Glob::new`, so every option is at its default.

| Pattern | Compiles to | Matches `src` | Matches `src/ui` | Matches `src/ui/App.tsx` |
|---|---|---|---|---|
| `src` | literal `src` | yes | no | no |
| `src/` | literal `src/` | no | no | no |
| `src/*` | `^src/.*$` | no | yes | yes |
| `src/**` | `^src/.*$` | no | yes | yes |

- `*` crosses `/`, because `literal_separator` is off. `src/*` and `src/**` therefore match exactly the same paths.
- `X/**` never matches `X` (upstream test `foo/**` vs `foo`).
- A trailing `/` in a pattern has no directory meaning: it is a literal character. Depend never produces candidate paths with a trailing separator, so such a pattern matches nothing.
- `src{,/**}` does not match `src`: with `empty_alternates` off, the empty alternative is dropped.
- Matching is case-sensitive on every platform.
- `\` is a separator in patterns on Windows and an escape on Unix. Candidate paths are normalised to `/` on Windows only.
- To label a directory and everything under it today, write both patterns: `["src", "src/**"]`.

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
- The `design.md` and API contract changes it would need.

### Not part of current work

Folder memberships on `/api/analysis` use today's semantics (`docs/audit.md` §6.1). Nothing in this idea is a requirement for them.
