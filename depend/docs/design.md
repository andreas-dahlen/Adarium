# depend: design specification

This document specifies what `depend` does: the meaning of `depend.json`, how namespaces and rules are evaluated, which imports are analysed, and how each command behaves. The HTTP contract of `depend config-server` is in `docs/config-server-api.md`. How the code is organised is in `docs/architecture.md`.

Behaviour that has been agreed but isn't built yet is marked **Planned**, with a link to the ticket in the [roadmap](roadmap.md) that delivers it. Everything else describes what `depend` does today.

## Principles

| Principle | Behaviour |
|---|---|
| Namespace | Can contain multiple patterns |
| Pattern ownership | Last matching declaration wins |
| Folder patterns | Independent collection |
| File patterns | Independent collection |
| File vs folder | Independent resolution; memberships are combined |
| Specificity | No automatic specificity ranking |
| Source without a namespace | Disallowed |
| Dependency without a namespace | Disallowed |

## Namespace Resolution

Namespace resolution determines which architectural namespaces apply to each project path.

A path can belong to multiple namespaces. File and folder namespace definitions are resolved independently, and their memberships are combined where applicable.

### Namespace Definitions

A namespace can be associated with multiple glob patterns.

Folder and file patterns are maintained as independent collections:

- `folders` defines folder namespace membership.
- `files` defines file namespace membership.

A file can belong to both a file namespace and a folder namespace. A directory can belong to a folder namespace, as presentation data only (see *Directory Memberships*).

### Pattern Ownership

When a path matches multiple namespace declarations within the same collection, the last matching declaration wins.

There is no automatic specificity ranking. Declaration order determines ownership.

File and folder namespace resolution are independent. A file may therefore receive both a file namespace and a folder namespace.

### Pattern Matching

Glob patterns determine namespace membership directly.

There is no additional folder inheritance or implicit ancestor-based membership.

A path belongs to a namespace only when its own path matches one of that namespace's configured patterns.

For example, `src/**` can match files and folders beneath `src`. Those paths receive the namespace because they match the glob, not because they inherit it from the `src` directory.

### Glob Syntax

Patterns are compiled with `globset`'s `Glob::new`, so every option is at its default. A path is matched by its project-relative form, with `/` separators. This is how patterns behave today (verified against `globset` 0.4.21 and its tests):

| Pattern | Compiles to | Matches `src` | Matches `src/ui` | Matches `src/ui/App.tsx` |
|---|---|---|---|---|
| `src` | literal `src` | yes | no | no |
| `src/` | literal `src/` | no | no | no |
| `src/*` | `^src/.*$` | no | yes | yes |
| `src/**` | `^src/.*$` | no | yes | yes |

- `*` crosses `/`, because `literal_separator` is off. `src/*` and `src/**` therefore match exactly the same paths.
- `X/**` never matches `X` itself.
- A trailing `/` in a pattern has no directory meaning: it is a literal character. Paths are never matched with a trailing separator, so such a pattern matches nothing.
- `src{,/**}` does not match `src`: with `empty_alternates` off, the empty alternative is dropped.
- Matching is case-sensitive on every platform.
- `\` is a separator in patterns on Windows and an escape on Unix. Paths are normalised to `/` on Windows only.
- To label a directory and everything under it, write both patterns: `["src", "src/**"]`.

Making directory patterns behave more intuitively is an idea, not a plan: see `docs/future-ideas.md` §1.

### Combined Membership

A file's resolved namespace memberships consist of:

- Its matching file namespace, if one exists.
- Its matching folder namespace, if one exists.

The memberships are combined rather than allowing one classification to override the other.

A membership has one file slot and one folder slot, and the same namespace can fill both. Rule evaluation asks only whether any of the file's namespaces matches, so this changes no result. The CLI and the API show both, labelled `file` and `folder`.

### Directory Memberships

A directory can have a folder namespace. It is **presentation data only**: it is shown on the folder nodes of `GET /api/analysis` (`docs/config-server-api.md` §4.2), and nothing else uses it. The CLI and the LSP don't present directories.

- A directory is matched by its own project-relative path, against the `folders` declarations only, with the same globs and the same last-match-wins order as a file's folder namespace. There is no separate matching policy for directories.
  - `src/ui/**` matches the directories below `src/ui`, not `src/ui` itself (see *Glob Syntax*).
  - `src/ui` matches only `src/ui`. Labelling a directory and the directories below it takes both: `["src/ui", "src/ui/**"]`.
- `files` declarations never apply to directories.
- The project root is never matched: it has no namespace, even with catch-all patterns.
- The root of a nested project has none either: it belongs to another project's configuration.
- A directory's namespace takes no part in namespace edges, rule evaluation or violations.
- **A directory's namespace says nothing about its files.** Each file's memberships come only from its own path (see *Pattern Matching*). A file can be unclassified inside a labelled directory, and the other way round.

### Undefined Membership

Paths that do not match any namespace remain unclassified.

Unclassified files and dependencies are not implicitly allowed. Dependencies involving unclassified files are disallowed.

## Rule Evaluation

A rule, `{ "namespaces": [...], "allowImports": [...] }`, lets the namespaces in `namespaces` import the namespaces in `allowImports`. Each analysed import is evaluated with the memberships of the importing file and of its target. A file's file membership and folder membership both take part.

Together, the rules define a set of **allowed pairs**: a pair (source, target) means namespace `source` may import namespace `target`. Each rule contributes every name in its `namespaces` paired with every name in its `allowImports`. So `{ "namespaces": ["ui", "api"], "allowImports": ["shared", "db"] }` defines four pairs: `ui → shared`, `ui → db`, `api → shared` and `api → db`. The order of rules, duplicates and how pairs are grouped into rules make no difference. A rule with an empty `namespaces` or `allowImports` defines no pair. `config-server` shows a project's allowed pairs in `GET /api/analysis` ([`config-server-api.md`, *Allowed pairs*](config-server-api.md#allowed-pairs)).

- An import is allowed when any namespace of the source and any namespace of the dependency form an allowed pair.
- Imports within the same namespace are **not** allowed implicitly. A namespace that may import itself needs a rule that says so.
- Rule names aren't validated. A name in `namespaces` or `allowImports` that no declaration defines still forms allowed pairs, but it matches no file, so they allow nothing: a misspelt name shows up as violations, never as an allowed import.
- An unclassified source or dependency is always a violation, whatever the rules say. An unresolved import has no target to classify, so it is an undefined dependency (see *Unresolved imports*).

Each import that isn't allowed is one violation, of exactly one kind. The first matching kind applies:

| Kind | When |
|---|---|
| `undefined-both-namespaces` | Neither the source nor the dependency has a namespace. |
| `undefined-source-namespace` | The source has no namespace. |
| `undefined-dependency-namespace` | The dependency has no namespace. |
| `disallowed-import` | Both have namespaces, and no rule allows the import. |

## Analysed Imports

Only imports between supported source files are analysed: JavaScript and TypeScript, including JSX and TSX (`.js`, `.mjs`, `.cjs`, `.jsx`, `.ts`, `.mts`, `.cts`, `.tsx`). Other files are not part of the dependency graph, and imports that resolve to them, such as stylesheets, JSON or images, are ignored rather than reported as violations.

A project's source files are found by walking its directory. The walk does not follow symlinks: a symlinked file or directory is not part of the project's files, even when its target is inside the project. The target is analysed under its real path, so a file reachable through a symlink is analysed once. Imports through a symlink are still resolved to their real target (see *Scope Diagnostics*).

An import that resolves to the importing file itself, a self-import, is not analysed. It is not an edge, and it produces no violation, scope warning or specifier warning, because it crosses no boundary between namespaces. Whether a self-import is a mistake is a question for other tools, such as a general linter. The comparison is made after resolution, by real path, so every way of naming the file counts. For example, these are all self-imports:

- `./main`, `./main.ts` and `../src/main.js` in `src/main.ts`;
- `.` and `./index` in `src/lib/index.ts`;
- `./alias.ts` in `src/main.ts`, when `src/alias.ts` is a symlink to `src/main.ts`.

Only static `import` and `export … from` statements are recognised; CommonJS `require()` calls are not.

Only relative specifiers (those starting with `.`) are analysed. Package (bare) imports are ignored: they are not edges, and they produce no violation or warning.

**Known limitation: path aliases.** depend doesn't read TypeScript path aliases (`compilerOptions.paths` in `tsconfig.json`) or a bundler's aliases (such as Vite's `resolve.alias`). Because an aliased specifier doesn't start with `.`, it is treated as a bare specifier and ignored like a package import. That happens even when it names a file inside the project. Such an import is not an edge: it is never classified into namespaces, and it produces no violation, scope warning or specifier warning. For example, in `src/pages/Project.tsx`:

- `import { FileTree } from '@workspace/FileTree.tsx'` is ignored.
- `import { FileTree } from '../workspace/FileTree.tsx'`, the same import written relatively, is an edge and is checked against the rules.

This is a gap in the analysis, not a statement that aliased imports are external dependencies. A project that uses aliases is analysed only through its relative imports, so a rule that an aliased import breaks isn't reported. Supporting aliases is an idea, not planned work ([`future-ideas.md`, *Smaller ideas*](future-ideas.md#3-smaller-ideas)).

### Resolution

Relative specifiers resolve to source files in these ways:

- Exactly, when the specifier names the file: `./utils.ts`.
- By appending an extension: `./utils` → `utils.ts`, trying `.ts .tsx .js .jsx .mts .cts .mjs .cjs` in that order.
- To a directory index: `./utils` → `utils/index.ts`.
- By TypeScript-style substitution, where a specifier naming the emitted JavaScript file resolves to its source. Candidates are tried in order:

| Specifier | Candidates |
|---|---|
| `.js` | `.ts`, `.tsx`, `.js`, `.jsx` |
| `.jsx` | `.tsx`, `.jsx` |
| `.mjs` | `.mts`, `.mjs` |
| `.cjs` | `.cts`, `.cjs` |

### Unresolved imports

A relative import that cannot be resolved to any file stays in the dependency graph without a target. It has no path and is never matched against namespace patterns, so it has no namespace and is reported as an undefined dependency. It is reported as undefined on both sides if the source is also unclassified.

An unresolved import is not reported as a violation in three cases:

- Its specifier has a known non-source extension, such as a stylesheet, data file, image, font or media file. Query strings and fragments are ignored when the extension is read. Such an import is ignored.
- Its specifier, taken lexically from the importing file's directory, points outside the project root or into a nested project. Such an import gets a scope warning instead (see *Scope Diagnostics*).
- Its specifier, taken lexically, points into an excluded path. Such an import is ignored (see *Exclusions*).

Unresolved imports are not drawn in graph output and are not part of a generated configuration.

### Specifier forms

Each import that resolves to a source file inside the project is classified by how its specifier names that file. The classification compares the specifier, normalised against the importing file's directory, with the resolver's final path.

| Form | Example | Meaning |
|---|---|---|
| `exact` | `./foo.ts` → `foo.ts` | The specifier names the resolved file. |
| `substituted` | `./foo.js` → `foo.ts` | A TypeScript-style extension substitution resolved the specifier (see *Resolution*). |
| `inferred` | `./foo` → `foo.ts` | An extension was appended. |
| `directory_index` | `./foo` → `foo/index.ts` | The specifier names a directory, resolved through its index file or its `package.json` entry point. |

A plain JavaScript file named exactly (`./foo.js` → `foo.js`) is `exact`. Unresolved imports have no form. A resolution that matches none of the forms, for example because the resolver followed a symlink, is left unclassified. It is exempt from the specifier policy.

### Exclusions

Excluded names (`--exclude`, plus the defaults such as `node_modules`, `dist` and `build`) are matched against each component of a path relative to the project root. A path is excluded when any of its components equals an excluded name. The directories above the project root never count.

An excluded file is outside the analysis entirely:

- It is not part of the dependency graph, and its own imports are not analysed.
- An import that resolves to it is ignored: it is not an edge, gets no namespace, and produces no violation, scope warning or specifier warning. An unresolved import whose specifier, taken lexically, points into an excluded path is ignored in the same way.
- An editor document that is itself excluded gets no diagnostics.
- A generated configuration does not declare it.

Resolved imports are judged by their resolved path, after symlinks are followed. Non-source imports are ignored first. Imports that leave the project root or point into a nested project get a scope warning before exclusions are considered.

A source file that cannot be read, for example because it is not valid UTF-8, is not excluded. It stays in the dependency graph and is classified by its path like any other file, but it has no imports of its own. The failure is logged. Likewise, a resolved import target that the source walk did not find (for example in a directory that could not be listed) is added to the graph without its imports. Every resolved import therefore points at a file in the graph.

## Project Boundaries

A directory containing a `depend.json` file is a project. Discovery finds every `depend.json` under the workspace root, including nested ones. Like the source walk, discovery does not follow symlinks: a `depend.json` reached only through a symlinked file or directory does not make a project. A directory discovery can't read is logged as a warning and skipped, so a project inside it is not found; failing to read the starting directory itself is an error.

A nested project owns its entire subtree. An enclosing project does not traverse into a nested project's directory, and none of the files beneath it are classified or evaluated with the enclosing project's configuration.

Imports that resolve into a nested project are not analysed by the enclosing project, in the same way as imports that resolve outside the project root. Likewise, imports from a nested project into its enclosing project resolve outside the nested root and are not analysed. Both are reported as scope warnings.

**The project that owns a directory.** `lint` also searches upward. It works from the project that owns its directory: the nearest directory at or above it that contains a `depend.json`, the directory itself included. It still discovers the projects nested below the directory (see *lint*). As in discovery, a `depend.json` that is a symlink doesn't count. Exclusions don't change which `depend.json` is nearest, because they apply only below a project root: from `node_modules/pkg/src`, the project is `node_modules/pkg` if it has a `depend.json`, even when an enclosing project excludes `node_modules`. Nor do they change who owns a directory: a directory inside an excluded one, such as `dist/`, belongs to the project above it. The boundaries described above don't change. `init` searches upward only to name an enclosing project (see *Initialisation*); `lsp` doesn't search upward.

`config` and `config-server` also search upward: they serve from the project that owns their directory, found in the same way, and fail to start when no directory up to the filesystem root contains a `depend.json` (see *config-server*).

## Scope Diagnostics

A scope warning means that an import leaves the project being analysed. It is not an architectural violation: it says the import is outside the boundary, not that it is forbidden.

A relative source import gets a scope warning when:

- it resolves to a file outside the project root;
- it resolves into a nested project;
- it does not resolve, but its specifier, taken lexically, points outside the project root or into a nested project.

Scope warnings name the importing file and point at the specifier. They are not graph edges, are never classified into namespaces, and do not affect the CLI exit code. Imports of non-source files and package imports never get scope warnings. Unresolved imports that stay inside the project are not scope warnings; they are undefined-dependency violations (see *Unresolved imports*).

Each import belongs to exactly one project, so it is reported at most once, even when several projects are analysed together.

A path is inside a nested project when it is the nested project's root or lies beneath it, compared by whole path components: `packages/child-2` is not inside `packages/child`. When nested projects are themselves nested, a warning names the outermost nested project that contains the target: from the root, an import into `packages/child/deep/inner` points into nested project `packages/child`.

Resolved paths are compared after symlinks are followed. The project root is canonicalised as well, so a root reached through a symlink does not produce scope warnings. A symlink inside the project is judged by its real target: if the target is outside the project root or in a nested project, the import gets a scope warning; otherwise the import is analysed normally and its specifier form is left unclassified (see *Specifier forms*).

```text
⚠ depends(scope): Import is outside the project scope: it resolves outside the project root.
⚠ depends(scope): Import is outside the project scope: it points into nested project 'child'.
```

## Specifier Policy

`specifierPolicy` is a project-wide setting in `depend.json` that controls which specifier forms (see *Specifier forms*) are accepted. It is independent of resolution: every form still resolves to the same file, and the policy only decides whether the way the import is written is acceptable. It is not part of namespace rules.

| Value | Accepted forms |
|---|---|
| `any` (default) | all forms |
| `explicit` | `exact`, `substituted` |
| `source` | `exact` |

An import written in a rejected form gets a specifier warning. Specifier warnings are not rule violations and do not affect the CLI exit code. They are evaluated independently of namespace rules, so one import can have both a violation and a specifier warning. With `any`, or without the property, no specifier warnings are produced. Unresolved, unclassified, out-of-scope and non-source imports are not subject to the policy.

```json
{
  "specifierPolicy": "explicit",
  "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
  "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
}
```

With `explicit`, `./foo.ts` and `./foo.js` (resolving to `foo.ts`) are accepted, while `./foo` and `./lib` (resolving to `lib/index.ts`) get warnings:

```text
⚠ depends(specifier): Import uses an inferred extension.
⚠ depends(specifier): Import uses directory index resolution.
```

With `source`, `./foo.js` → `foo.ts` is also reported (`Import uses a substituted extension.`).

An invalid value, such as `"strict"`, is a configuration error like any other: the project fails to load.

When `depend` writes a configuration (`depend init`), `specifierPolicy` is omitted if it is `any`.

## Diagnostics Output

The CLI prints rule violations first, then scope warnings, then specifier warnings. Within each group, diagnostics are ordered by project (projects in path order), then by source file path, then by position in the file, so the output is the same on every run. Each one is a `⚠ depends(<code>): …` block naming the file and position, with an excerpt of the source around the import. `<code>` is the violation kind (see *Rule Evaluation*), or `scope` or `specifier` for a warning.

The summary line:

- When any warnings were found, it reads `Found N violations, M warnings.`
- Otherwise, when there are violations, it reads `Found N violations.`
- With neither, no summary is printed.

Only rule violations and analysis failures set a failing exit code (see *Commands*).

In the LSP all diagnostics have warning severity. Scope and specifier warnings carry the diagnostic code `scope` or `specifier`. Rule violations carry no code.

## Initialisation

`depend init` creates a `depend.json` for a directory that does not have one. It never modifies an existing configuration. Nested projects are excluded exactly as described under Project Boundaries: every `depend.json` under the root marks one, and its subtree is left out of the graph and of the generated configuration.

- If `<root>/depend.json` already exists, `init` logs an error and exits `1` without touching anything. The file is only ever created, never opened for writing if it exists, so an existing configuration is not overwritten even when another process creates one at the same moment.
- On success it prints the path and the counts to stdout (`Created <path> with N file namespaces and M rules`) and exits `0`.
- When the directory is inside an existing project, a second stdout line names the nearest one: `<directory> is inside an existing project (<root>); its files are now checked using this depend.json instead.`. The new project is nested in that one (see *Project Boundaries*). Exclusions don't matter here: a directory inside an excluded one, such as `node_modules/pkg`, is still inside the project above it. If the search for an enclosing project fails, the failure is logged as a warning, the line is left out, and `init` still succeeds.
- Other errors exit `2`, as for the other commands.

The generated configuration describes the project's current imports and is meant as a starting point for architectural restrictions:

- Only source files (see Analysed Imports) that import, or are imported by, another source file of the same project are included. Disconnected files are left out.
- A file whose project-relative path is not valid UTF-8 is left out together with its imports, and a warning is logged: a namespace written from such a path would not match the file.
- Each included file gets its own file namespace. The namespace name is the project-relative path with `/` separators; its single pattern is the same path with glob meta-characters escaped, so it matches only that file.
- Each file that imports other files gets one rule allowing exactly the namespaces of the files it imports. Files without imports get no rule.
- No folder namespaces are generated.
- Declarations, rules and `allowImports` are sorted by path and contain no duplicates.

Initialisation adds no namespace or rule semantics; the generated file is an ordinary configuration.

```json
{
  "folders": [],
  "files": [
    { "namespace": "src/main.ts", "patterns": ["src/main.ts"] },
    { "namespace": "src/pages/[slug].tsx", "patterns": ["src/pages/[[]slug[]].tsx"] },
    { "namespace": "src/utils/date.ts", "patterns": ["src/utils/date.ts"] }
  ],
  "rules": [
    { "namespaces": ["src/main.ts"], "allowImports": ["src/pages/[slug].tsx", "src/utils/date.ts"] },
    { "namespaces": ["src/pages/[slug].tsx"], "allowImports": ["src/utils/date.ts"] }
  ]
}
```

## Commands

`depend` has five commands: `lint`, `init`, `lsp`, `config-server` and `config`. Each one works on one directory and takes flags. This section describes the command line, what each command does with its directory, and the flags and errors every command shares. Each command's behaviour follows in its own section.

**The command line.**

```text
depend [--verbose] [--exclude <name>]...                          same as depend lint
depend lint          [<directory>] [--verbose] [--exclude <name>]...
depend init          [<directory>] [--verbose] [--exclude <name>]...
depend lsp            <directory>  [--verbose] [--exclude <name>]...
depend config        [<directory>] [--verbose] [--exclude <name>]... [--port <0-65535>]
depend config-server [<directory>] [--verbose] [--exclude <name>]... [--port <0-65535>]

depend --help | -h | help                                         the commands and shared flags
depend <command> --help | -h,  depend help <command>              one command's arguments and flags
depend --version | -V                                             the version
```

- **The command.** `depend` without a command runs `lint` on the current directory. It takes no directory: `depend src` is an unknown command, so a directory named like a command is never ambiguous.
- **The directory.** It is at most one positional argument. Omitted, it is the current directory; `lsp` requires one, because the editor supplies it. A directory whose name starts with `-` is given after `--`: `depend lint -- -dir`.
- **Which flags each command accepts.** Every command, and `depend` on its own, accepts `--verbose` and `--exclude`. Only `config-server` and `config` accept `--port`. Help and version are described below. Any other flag, a single-dash one included, is an argument error: `-v`, for example, means neither `--verbose` nor `--version`.
- **Where flags go.** `--verbose` and `--exclude` may come before or after the command, and both places count: `depend --verbose init` runs `init` with debug logging, and `depend --exclude a lint --exclude b` excludes both names. `--port` comes after its command: `depend --port 4173 config` is an argument error.
- **Repeated flags.** `--exclude` adds a name each time. `--verbose` may be repeated, which changes nothing. `--port` given twice is an argument error.
- **Flag values.** A value may follow its flag or be joined to it with `=`: `--port 4173` or `--port=4173`. A value that starts with `-` must use `=`: `--exclude=-weird-`.

**Help and version.** `depend` describes itself without running anything. Both print to stdout and exit `0`; argument errors still go to stderr with exit `2`. `clap` generates both from the parser's definitions, so they can't disagree with the arguments.

- **Help.** `depend --help`, `depend -h` and `depend help` print the same top-level help: a one-line description of `depend`, its usage, every command with its purpose, the shared flags, and that `depend` without a command runs `lint` on the current directory. `lsp` and `config-server` are listed with the others, and their descriptions say they are started by an editor or by tools. `depend <command> --help`, `-h` and `depend help <command>` print that command's help: its usage, what its directory means, and the flags it accepts. `lsp --help` needs no directory. `-h` and `--help` always print the same text. `depend help <unknown>` is an argument error.
- **Version.** `depend --version` and `depend -V` print `depend <version>`, for example `depend 0.1.0`. The version is the package version in `Cargo.toml`. It is accepted only before a command: `depend lint --version` is an argument error.
- **Order.** Arguments are read from left to right, and `--help` or `--version` takes effect where it is reached. Everything before it must be valid; everything after it is ignored.
  - `depend lint --help --bogus` displays `lint`'s help.
  - `depend lint --bogus --help` is an argument error (exit `2`), because `--bogus` comes first. So is `depend lint no-such-directory --help`, because the directory is checked as it is read.
  - `depend --help lint` displays the top-level help, because `--help` comes before the command. A command's help is `depend lint --help` or `depend help lint`.
  - Of `--help` and `--version`, whichever comes first wins. `--verbose` and `--exclude` before either are accepted and change nothing.

**The directory.** Every command works on one directory, by default the current directory. A directory given on the command line must exist and be a directory, for every command; `init` creates `depend.json`, never the directory itself. It is resolved to its real path when the arguments are parsed. What a command does with its directory:

| Command | Its directory |
|---|---|
| `lint` | The directory to lint. It is judged by the project that owns it (see *Project Boundaries*), and every project nested below it is linted too; only findings in files at or below it are reported (see *lint*). |
| `init` | The directory to write `depend.json` in. Projects below it are nested and left out (see *Initialisation*). |
| `lsp` | The root to discover projects below, as for `lint`. |
| `config-server`, `config` | Where to start: the server's directory is the nearest directory at or above it that contains a `depend.json`, and the API discovers every project below that. Project ids are relative to the server's directory ([`config-server-api.md`, *Project ids*](config-server-api.md#project-ids)). |

A file given as the directory is an argument error (`not a directory`). For `lint` this is current behaviour only: whether `lint` will accept a file, to lint just that file, is undecided ([future ideas](future-ideas.md#3-smaller-ideas)).


**Flags.**

| Flag | Meaning |
|---|---|
| `--exclude <name>` | A name to exclude (see *Exclusions*). Repeatable. It is added to the defaults: `.git`, `.vitest`, `.vite`, `node_modules`, `target`, `dist`, `build`, `coverage`, `.next`, `.nuxt`. |
| `--verbose` | Log at debug level. Logging goes to stderr. Without it only errors are logged; `RUST_LOG` overrides both. |
| `--port <0-65535>` | `config-server` and `config` only (see below). |

Errors common to every command:

| Situation | Output on stderr | Exit code |
|---|---|---|
| An argument error: an unknown command or flag, a flag the command doesn't accept or in the wrong place, a missing or invalid value, a repeated `--port`, more than one directory, or a directory that doesn't exist or isn't a directory | `error: …`, with a `Usage:` line for most errors | `2` |
| Any other failure that stops the command | `Application failed: …` | `2` |

An argument error stops `depend` before the command runs. The message names the argument, for example `error: invalid value 'src/a.ts' for '[directory]': not a directory`; when standard error is a terminal, it is coloured.

**Configuration errors.** A project's `depend.json` can fail at two different moments:

- **When the file is loaded:** invalid JSON, a missing required field, or an unknown `specifierPolicy`.
- **During analysis:** an invalid glob pattern, which fails only when the patterns are compiled.

Each interface reports a failure where it meets it, so the same problem is classified differently:

| Failure | `lint` | `lsp` | `config-server` API |
|---|---|---|---|
| When loading | The project's analysis fails: `Failed to analyze project …` is logged as an error, exit `1` | `Depend configuration error: …` at startup; the project then gets no diagnostics | `GET /api/config` and `GET /api/analysis` both report the project as `failed` |
| During analysis | The same as when loading | `Depend analysis error in <root>: …` after the startup analysis | `GET /api/config` succeeds; `GET /api/analysis` reports `failed` |

Every failure reaches the user as a message only. No interface tells the two kinds apart in a structured way. Giving them one meaning across the interfaces is [roadmap ticket 1.a](roadmap.md#1a-one-classification-of-configuration-states-for-the-cli-the-lsp-and-the-api).

### `lint`

Lints its directory (see *The directory*) and prints the diagnostics (see *Diagnostics Output*).

- It finds the project that owns the directory (see *Project Boundaries*) and analyses that project as a whole, with its configuration: imports are resolved and judged against the whole project, and nested projects keep their boundaries. Every project nested below the directory is analysed too, each with its own configuration.
- It reports only the findings of files at or below the directory, each with its path relative to its own project's root. Linting `src` therefore reports exactly what linting the project's root reports for the files under `src`, in the same order, and from a project's root it reports everything, its nested projects included. A finding belongs to the file that contains the import, so an import into the directory from a file outside it is not reported.
- Exit `1` when a reported finding is a rule violation, or when the analysis of any analysed project failed (for example because its `depend.json` is invalid; the failure is logged as an error).
- Exit `0` otherwise. Warnings never affect the exit code, and neither do violations outside the directory.
- Exit `2` when no directory at or above it contains a `depend.json`: ``Application failed: no depend.json in <directory> or any directory above it; run `depend init` to create one``. A directory that holds several projects but no `depend.json` of its own, such as a monorepo root, can't be linted in one run; lint each project instead.
- Exit `2` when the directory itself can't be read: `Application failed: could not read <directory>: …`. A directory it can't read *below* the project's root, such as one between the project's root and the directory, is only logged as a warning, as for discovery (see *Project Boundaries*): projects beneath it are not found, exactly as when linting from the project's root.
- Exit `2` when the directory is excluded, meaning a component of its path below its project's root is an excluded name (see *Exclusions*), as in `dist` or `dist/sub`: `Application failed: <directory> is excluded from the analysis of the project at <root>`. A directory that merely contains excluded directories is linted as usual.

### `init`

Writes a starting `depend.json` in its directory: see *Initialisation*, including its exit codes and the line naming an enclosing project. It initialises exactly the directory it is given, nested inside an existing project if that is where it is, and never overwrites a `depend.json`. The LSP and the editor extension don't use it.

### `lsp`

Runs the language server over stdio, for an editor. stdout carries only the JSON-RPC protocol.

- At startup it discovers the projects under its directory and loads each `depend.json` once. That snapshot is the project's configuration until the server restarts: the startup analysis and every later document analysis use it. Discovery and configuration errors are shown to the user as messages, and a project whose configuration can't be loaded isn't analysed.
- It then analyses every project and publishes diagnostics for each file that has any. A project whose analysis fails (for example because a glob pattern in its `depend.json` is invalid; patterns are compiled only during analysis) is shown to the user as an error message, and its files get no diagnostics.
- When a document is opened or saved, it analyses that document's text as the editor sends it, not the file on disk. A document opened through a symlink is analysed as its real file, the one the CLI analyses (see *Analysed Imports*): its real path decides its project, its namespaces and how its imports resolve, and its diagnostics are published to the document the editor opened. A path that cannot be resolved, for example because the file is no longer on disk, is used as it is. A document belongs to the one project that owns its path (see *Project Boundaries*). An excluded document gets no diagnostics. If a document's analysis fails, it gets no new diagnostics and the failure is only logged: the cause is its project's configuration, which was already reported at startup.
- Diagnostics are described under *Diagnostics Output*.
- **Known limitation:** each `depend.json` is read only at startup. A changed configuration takes effect only after the language server restarts.

### `config-server`

Serves the web frontend (`depend-frontend`) and its JSON API over HTTP until it is stopped. It is a long-running process of its own and shares no state with the language server. Its directory and `--exclude` define which projects the API discovers. The HTTP routes are specified in `docs/config-server-api.md`: `/api` in §1–§5, everything else in §6.

- **The server's directory:** the directory of the nearest `depend.json` at or above its directory (by default the current directory), so that `config` works from any subdirectory of a project. It is resolved once, at startup. Every project beneath it is listed, not only those under the starting directory, and project ids are relative to it ([`config-server-api.md`, *Project ids*](config-server-api.md#project-ids)). Started inside a nested project, the nested project is the server's directory, and the projects above it aren't listed. An excluded starting directory, such as `dist`, is not an error: the server serves the project above it. Which directory was chosen is logged at info level (`--verbose`).
- **Address:** it binds `127.0.0.1` only; this is not configurable.
- **Port:** `--port` defaults to `0`, which lets the operating system pick a free port, so several instances never collide. An explicit port is bound exactly.
- **Readiness:** stdout carries exactly one line, `depend config-server listening on http://127.0.0.1:<port>`, with the actual port. It is flushed immediately, so a parent process reading a pipe receives it while the server keeps running. Nothing else is written to stdout.
- **Shutdown:** Ctrl+C/SIGINT, or SIGTERM on Unix, stops the server gracefully. The signal handlers are in place before the readiness line is printed, so a signal sent as soon as the line has been read is never lost.
- **Exit codes:**
  - `0` after a graceful shutdown;
  - `2` if no directory at or above its directory contains a `depend.json`, with ``Application failed: no depend.json in <directory> or any directory above it; run `depend init` to create one``, or if that search fails, with `Application failed: could not search for depend.json above <directory>: …`. Both happen before the port is bound, so no readiness line is printed and `config` opens no browser;
  - `2` if the port is taken or not permitted, with `Application failed: could not bind 127.0.0.1:<port>: …`;
  - `2` for an invalid `--port` value, with `error: invalid value …` (see *Commands*).
- **Frontend lookup:** the frontend directory is chosen once, at startup. It is the first of these that contains `index.html`:
  1. `<executable directory>/frontend/`, the distribution layout. On Linux a symlinked executable resolves to its real location.
  2. `staging/` in the crate directory (`CARGO_MANIFEST_DIR`), the Vite output directory, in debug builds only.

  The working directory is never searched. The files themselves are read on each request, so a rebuilt frontend is served without a restart.
- **No frontend:** the server still starts and serves the API. Frontend requests get `503` with an explanation (§6 of the API contract). A warning lists the directories checked; it is shown with `--verbose` or `RUST_LOG`.

### `config`

The interactive variant of `config-server`: the same server, with the same flags, readiness line, signals, shutdown, routes and exit codes. In addition, once the readiness line has been printed, it opens the announced URL in the default browser (`xdg-open`).

- The launcher's own input and output are discarded, so stdout still carries only the readiness line. It runs in its own process group, so Ctrl+C stops only `depend`. The server never waits for it.
- If the launcher can't be started or exits with an error, `could not open a browser: …. Open <url> manually.` is logged at error level. The server keeps running, and the exit code is unaffected.
- Only Linux is supported. On other platforms `config` only logs that it can't open a browser.
- `config-server` never opens a browser. Background callers, such as an editor extension, must use `config-server` and open or embed the URL themselves.
