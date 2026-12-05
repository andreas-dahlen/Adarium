Principle	              Behaviour

Namespace	              Can contain multiple patterns
Pattern ownership	      Last matching declaration wins
Folder patterns	        Independent collection
File patterns	          Independent collection
File vs folder          Independent resolution; memberships are combined 
Specificity	            No automatic specificity ranking
Undefined namespace	    Disallowed
Undefined dependency	  Disallowed

## Namespace Resolution

Namespace resolution determines which architectural namespaces apply to each project path.

A path can belong to multiple namespaces. File and folder namespace definitions are resolved independently, and their memberships are combined where applicable.

### Namespace Definitions

A namespace can be associated with multiple glob patterns.

Folder and file patterns are maintained as independent collections:

- `folders` defines folder namespace membership.
- `files` defines file namespace membership.

A file can belong to both a file namespace and a folder namespace. A directory can belong to a folder namespace.

### Pattern Ownership

When a path matches multiple namespace declarations within the same collection, the last matching declaration wins.

There is no automatic specificity ranking. Declaration order determines ownership.

File and folder namespace resolution are independent. A file may therefore receive both a file namespace and a folder namespace.

### Pattern Matching

Glob patterns determine namespace membership directly.

There is no additional folder inheritance or implicit ancestor-based membership.

A path belongs to a namespace only when its own path matches one of that namespace's configured patterns.

For example, `src/**` can match files and folders beneath `src`. Those paths receive the namespace because they match the glob, not because they inherit it from the `src` directory.

### Combined Membership

A file's resolved namespace memberships consist of:

- Its matching file namespace, if one exists.
- Its matching folder namespace, if one exists.

The memberships are combined rather than allowing one classification to override the other.

A namespace is included only once in the resulting membership collection.

### Undefined Membership

Paths that do not match any namespace remain unclassified.

Unclassified files and dependencies are not implicitly allowed. Dependencies involving undefined namespaces are disallowed.

## Analysed Imports

Only imports between supported source files are analysed: JavaScript and TypeScript, including JSX and TSX (`.js`, `.mjs`, `.cjs`, `.jsx`, `.ts`, `.mts`, `.cts`, `.tsx`). Other files are not part of the dependency graph, and imports that resolve to them, such as stylesheets, JSON or images, are ignored rather than reported as violations.

Only static `import` and `export … from` statements are recognised; CommonJS `require()` calls are not.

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

A directory containing a `depend.json` file is a project. Discovery finds every `depend.json` under the workspace root, including nested ones.

A nested project owns its entire subtree. An enclosing project does not traverse into a nested project's directory, and none of the files beneath it are classified or evaluated with the enclosing project's configuration.

Imports that resolve into a nested project are not analysed by the enclosing project, in the same way as imports that resolve outside the project root. Likewise, imports from a nested project into its enclosing project resolve outside the nested root and are not analysed. Both are reported as scope warnings.

## Scope Diagnostics

A scope warning means that an import leaves the project being analysed. It is not an architectural violation: it says the import is outside the boundary, not that it is forbidden.

A relative source import gets a scope warning when:

- it resolves to a file outside the project root;
- it resolves into a nested project;
- it does not resolve, but its specifier, taken lexically, points outside the project root or into a nested project.

Scope warnings name the importing file and point at the specifier. They are not graph edges, are never classified into namespaces, and do not affect the CLI exit code. Imports of non-source files and package imports never get scope warnings. Unresolved imports that stay inside the project are not scope warnings; they are undefined-dependency violations (see *Unresolved imports*).

Each import belongs to exactly one project, so it is reported at most once, even when several projects are analysed together.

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

## Diagnostics Output

The CLI prints rule violations first, then scope warnings, then specifier warnings. When any warnings were found, the summary reads `Found N violations, M warnings.`; otherwise it is `Found N violations.` as before. Only rule violations and analysis failures set a failing exit code.

In the LSP all diagnostics have warning severity. Scope and specifier warnings carry the diagnostic code `scope` or `specifier`. Rule violations carry no code.

## Initialisation

`depend init` creates a `depend.json` for a directory that does not have one. It never modifies an existing configuration. Nested projects are excluded exactly as described under Project Boundaries.

The generated configuration describes the project's current imports and is meant as a starting point for architectural restrictions:

- Only source files (see Analysed Imports) that import, or are imported by, another source file of the same project are included. Disconnected files are left out.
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