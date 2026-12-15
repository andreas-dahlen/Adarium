# Project outcomes: stage investigations

*Working document · started 2026-12-15 · under discussion: directions agreed for the source tree and for resolution's error handling, with resolution's open questions still to decide; configuration investigated and specified as Planned in doc.design.md; directions agreed for discovery, with protecting uncertain boundaries and its remaining questions open; nothing implemented*

Roadmap feature [`dp-c2mg5`](roadmap.md#1-consistent-project-outcomes-across-the-cli-the-lsp-and-the-api-dp-c2mg5) gives the CLI, the LSP and the API one meaning for an outcome: a complete result, a partial one, or a failure. Instead of designing that model up front, each stage of the backend is investigated on its own: its natural failures, what can still be produced, whether recovering is meaningful and trustworthy, and what it should return to its caller. This document holds those investigations while they are under discussion. The shared model is decided from them in `dp-c2mg5-a`. Then each stage's lasting decisions move to [`doc.design.md`](doc.design.md) (behaviour) or [`doc.architecture.md`](doc.architecture.md) (code organisation), and this document is removed.

Statements are marked by kind:

- **Fact (code)**, **Fact (ran)** or **Fact (docs):** read in the source, observed by running the debug build or a probe program on a test project, or read in a document.
- **Limitation:** behaviour that is missing, inconsistent or potentially misleading. It describes today's behaviour; it doesn't say what should change.
- **Open question:** a decision this investigation needs and hasn't taken.
- **Agreed:** a behavioural direction that has been agreed. It isn't built, and its representation isn't decided.
- **Proposal:** a recommendation that hasn't been approved.
- **Candidate:** an approach under consideration that looks promising, but hasn't been approved.
- **Deferred:** a question left to another investigation, named by id.
- **Future:** a possible improvement outside the current work. It is recorded in [`future-ideas.md`](future-ideas.md), not here.

## Reading the source tree (`dp-c2mg5-f`)

This stage finds a project's source files and reads them: the walk (`dependencies/gather_paths.rs`) and the reading of each source file (`dependencies/project_source.rs`). Together with resolution it builds the `DependencyGraph`. The investigation covered how files and directories that can't be read are represented, how they differ from files that were read and have no imports, what happens to imports into directories that couldn't be read, and what the graph should expose to later stages. The directions are agreed. The representation is still a proposal, and nothing is implemented.

### What happens today

| Case | What is known | What happens | Evidence |
|---|---|---|---|
| The project root can't be listed | nothing | `gather_paths` returns an error, so the project's analysis fails | Fact (code) |
| A directory below the root can't be listed or searched (mode `000`) | its path | Its files are missing from the graph. Imports into it fail to resolve and are reported as `undefined-dependency-namespace` violations, which are false findings | Fact (ran) |
| A directory can be searched but not listed (mode `311`) | its path | Files in it that nothing imports are missing, with everything they would report. A file in it that is imported resolves, and `build_graph` adds it as a node without imports, although it was never read | Fact (ran) |
| A source file can't be read: permissions, or not valid UTF-8 | its path | It stays a node with `ParsedFile::default()`, which can't be told apart from a file that was read and has no imports | Fact (ran): a file starting with a UTF-16 byte-order mark lost its import |
| A source file disappears between the walk and the read | its path | The same as a file that can't be read | Fact (code) |
| An entry's type can't be determined (`symlink_metadata` fails) | its path, but not whether it is a file or a directory | Skipped | Fact (code) |
| Listing a directory fails partway through | the directory, but not which entry | That entry is skipped | Fact (code) |

Every case except the first is only logged with `log::warn!`, which is hidden at the default log level. When a whole directory can't be read, the walk's message says "Failed to read directory entry in …", which is misleading. **Fact (code, ran).**

`depend init` builds the same graph and writes a configuration from it. With the test project above, the generated `depend.json` left out the files in the unreadable directory, and its rules left out the imports that were lost. **Fact (ran).**

The walk also leaves things out on purpose. These are established rules, not failures:

- **Symlinks** ([`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports) and *Scope Diagnostics*; **Fact (docs, code)**):
  - The walk doesn't follow symlinks. It inspects each entry with `symlink_metadata` and skips a symlinked file or directory without a trace, even when its target is inside the project.
  - The target is analysed under its real path, so a file reachable through a symlink is analysed once.
  - Imports through a symlink are resolved to their real target and judged by the real path. A target outside the root, or in a nested project, gets a scope warning. A target inside the project gets no specifier form.
  - Discovery follows the same rule, and a `depend.json` that is a symlink never makes a project.
  - The language server analyses a document opened through a symlink as its real file.
- **Excluded names and nested project roots.** They are skipped before the entry is inspected, so an excluded entry that can't be inspected is never reported ([`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered)). **Fact (code, docs).**
- **Files that aren't source files.** The walk gathers them, but they are filtered out by `is_source_file` before reading and never read. **Fact (code).**
- **Entries that are neither files nor directories,** such as sockets and FIFOs. They are skipped without a trace. The specification doesn't mention them. **Fact (code).**

### Agreed direction

1. **An unreadable project root is a failure of this stage.** A source tree can't be built without inspecting its root. How that failure contributes to the project's outcome belongs to `dp-c2mg5-a`.
2. **Paths that couldn't be processed are preserved, separately from the graph's nodes.**
   - The information explains what couldn't be processed and why.
   - It doesn't have to be tied to a graph node. Where a corresponding node exists, that association can be built later, when it is needed.
   - Four cases are distinguished:
     - a file's contents couldn't be read;
     - a directory's contents couldn't be listed;
     - an entry's type couldn't be determined;
     - an imported target was missed by the walk.
3. **Intentional omissions stay distinct from failures.** Symlinks, excluded names, nested project roots and files that aren't source files are not failures, and they don't become records of incomplete processing. The established symlink rules above are kept as they are.
4. **UTF-8 is the supported encoding** for the source files depend analyses. A source file that isn't valid UTF-8 is a file whose contents couldn't be read: the problem is preserved for later reporting, it is neither skipped silently nor decoded with lossy conversion, and it doesn't make the project's analysis fail.
5. **A missed file isn't presented as analysed.** If the walk didn't find or read a file that something later imports, the result must not pretend that the file was analysed. Recovering it, by walking again or by reading missed files, is out of scope (**Future**).
6. **The fact that a directory couldn't be inspected is preserved.** What that means for imports into it is for the resolution investigation.
7. **`init` stays as it is.** It can generate an incomplete configuration when the walk is incomplete, but making it more robust is not part of this feature (**Future**).

### Implementation proposals (not approved)

- **The record.** A list on `DependencyGraph`, sorted by path so that the output stays deterministic (the walk sees entries in the order the filesystem returns them). Each entry holds a path, which of the four cases it is, and a reason. A sketch, nothing more:

  ```rust
  pub struct Unprocessed { path: PathBuf, what: Unread, reason: (io::ErrorKind, String) }
  enum Unread { FileContents, DirectoryListing, EntryType, MissedTarget }
  ```

  The exact representation and the error information are still to be worked out.
- **A file whose contents couldn't be read stays a node,** so the graph invariant holds and the file is still classified by its path. The record, not an empty `ParsedFile`, is what marks it.
- **A source file that disappears between the walk and the read** is recorded as a file whose contents couldn't be read.
- **The `log::warn!` lines stay alongside the record,** and the misleading message about a directory is corrected. `CLAUDE.md`'s rule that a read failure "is logged with `log::warn!` and the run continues" then needs to say that it is recorded too.
- **Sockets, FIFOs and other entries that are neither files nor directories** are intentional omissions, like symlinks.

### Deferred to other investigations

- **Resolution (`dp-c2mg5-g`):**
  - what an import into a directory that couldn't be inspected becomes, using the information this stage preserves;
  - how a missed target relates to resolution, including the `build_graph` behaviour of adding it as a node;
  - the single-document path, which never walks and so has no record of unreadable directories. Resolution considers it only where it bears on its own question; the path's wider differences are followed up in `dp-2rwdz`;
  - how the walk and resolution share the rules for which files are source files. Resolution recorded the facts, and the question is followed up in `dp-tn3wv`.
- **Parsing (`dp-8qgpe`):** syntax errors. Decoding as UTF-8 belongs to this stage; what the parser does with text that decoded successfully doesn't.
- **The shared outcome model (`dp-c2mg5-a`):**
  - whether, and how, these records make a project's analysis partial;
  - whether entries should carry their own state in general, beyond this stage;
  - how the CLI, the LSP and the API present the records.

### Future improvements

In [`future-ideas.md`, *Smaller ideas*](future-ideas.md#smaller-ideas):

- reading the files that the walk missed;
- a more robust `init` when the walk is incomplete.

## Dependency resolution (`dp-c2mg5-g`)

Resolution decides, for each import a file contains, which file it refers to. Its result is an edge with a target, an edge without one (an unresolved import, reported as `undefined-dependency-namespace`), a scope warning, or nothing at all. This investigation is about **how resolution handles failure**: today every failed resolution becomes an unresolved-import violation, whatever the reason, and the aim is to tell a target that is known not to exist from one whose existence couldn't be established. The behavioural direction is agreed (see *Agreed direction*); what information establishes the distinction, and how the result is represented, are open.

The findings were established by reading `dependencies/` and `oxc_resolver` 11.24.3, by running the debug build on small test projects, and by a probe program that drives `oxc_resolver` through its public API (see *How `oxc_resolver` reports failure*). The investigation also turned up findings outside that focus. They are kept below as facts, and followed up elsewhere (see *Findings followed up elsewhere*). The specification of today's behaviour is [`doc.design.md`, *Analysed Imports*](doc.design.md#analysed-imports) and its *Resolution* and *Unresolved imports* subsections; this section doesn't restate it, it tests it.

### How resolution works today

One function resolves the imports of one file, `resolve_dependencies_for_file` (`dependencies/resolve_dependencies.rs`). Both entry points call it: `resolve_dependencies` for every file the walk read, and `resolve_file_dependencies` for a single document. For each import, in order (**Fact (code)**):

1. **The gate.** A specifier that doesn't start with `.` is skipped without a log: package imports, aliases, `#` subpath imports, absolute paths and URLs alike.
2. **The resolver.** `oxc_resolver` resolves the specifier from the importing file's directory. depend sets only the candidate extensions (`EXTENSIONS`) and the TypeScript substitutions (`EXTENSION_ALIASES`). Everything else is the library's default: symlinks are followed to the real path, a directory resolves through its `package.json` `main` field and then its `index` file, and no `tsconfig.json` or alias is read.
3. **A successful resolution** goes through filters, and the first that applies decides: a target that isn't a source file is dropped; a target outside the root, or in a nested project, becomes a scope warning; a target with an excluded name is dropped (debug log); a self-import is dropped (debug log); a path that is no longer a file is dropped (no log). What remains is classified (`classify_specifier`) and becomes an edge with a target.
4. **A failed resolution** goes through the same kinds of filter, applied to the specifier's *lexical* target (`lexical_target`: the path the specifier names, computed without touching the disk): a known non-source extension is dropped; a lexical target outside the root or in a nested project becomes a scope warning; one with an excluded name is dropped. Everything else becomes an edge without a target. **Which error the resolver returned is never looked at.** It only appears in a debug log line, hidden at the default log level.
5. **Building the graph.** `build_graph` adds every resolved target that the walk didn't find as a node without imports (see [*Reading the source tree*](#reading-the-source-tree-dp-c2mg5-f)).

An unresolved edge has no path, so it never gets a namespace and is always reported as `undefined-dependency-namespace`, whatever the rules say. The specifier policy skips it, `/api/analysis` returns it with `targetId: null`, and `init` leaves it out.

### How each form of import is handled

Every row is **Fact (ran)**, on one project whose `tsconfig.json` declares `"paths": { "@/*": ["src/*"] }` and whose `package.json` declares `"imports": { "#internal": "./src/util.ts" }`.

| Specifier, in `src/main.ts` | What happens |
|---|---|
| `./util.ts` | Edge to `src/util.ts`, form `exact` |
| `./util` | Edge to `src/util.ts`, form `inferred`; candidates in `EXTENSIONS` order |
| `./util.js` | Edge to `src/util.ts`, form `substituted` |
| `./legacy.js`, with only `legacy.js` on disk | Edge to `src/legacy.js`, form `exact` |
| `./lib`, `./lib/` | Edge to `src/lib/index.ts`, form `directory_index` |
| `./pkgdir`, whose `package.json` has `"main": "dist/main.js"` | Resolves to `src/pkgdir/dist/main.ts`, which is excluded (`dist` is a default exclusion), so the import is dropped with a debug log. Consistent with the specification, but an in-project import disappears without a visible trace |
| `.`, with no `src/index.*` | Unresolved: a violation |
| `./util.ts?raw` | The query is ignored: edge to `src/util.ts`, form `exact` |
| `./styles.css`, missing | Dropped: known non-source extension |
| `./missing`, `./missing.js`, `./missing.ts` | Unresolved: a violation each. The resolver says `NotFound` for all three |
| `@/util` | Skipped by the gate. `tsconfig.json` isn't read. A documented limitation |
| `#internal` | Skipped by the gate, although it names a project file. The specification doesn't mention `#` specifiers ([`dp-3mfd8`](roadmap.md#5-which-specifiers-are-analysed-as-relative-imports-dp-3mfd8)) |
| `lodash`, `node:fs` | Skipped by the gate |
| `/etc/hosts` | Skipped by the gate. The specification doesn't mention absolute specifiers ([`dp-3mfd8`](roadmap.md#5-which-specifiers-are-analysed-as-relative-imports-dp-3mfd8)) |
| `.hidden`, with `src/.hidden.ts` on disk | The gate counts it as relative because it starts with `.`, but the resolver, like Node and TypeScript, treats it as a package name and fails with `NotFound`. Its lexical target is inside the project, so it becomes a violation ([`dp-3mfd8`](roadmap.md#5-which-specifiers-are-analysed-as-relative-imports-dp-3mfd8)) |

Dynamic `import()` and `require()` are never edges, but that is the parser's choice, not resolution's (`dp-8qgpe`).

### Missing targets, inaccessible targets and resolver errors

| Case | Resolver result | What depend does | Evidence |
|---|---|---|---|
| The target doesn't exist | `NotFound` | Violation | Fact (ran) |
| The target is in a directory that can't be searched (mode `000`), with or without an extension, or as a directory import | `NotFound` | Violation: a false finding, as recorded for the source tree | Fact (ran) |
| The target is in a directory that can be searched but not listed (mode `311`) | Resolves | Edge; the target becomes a node without imports | Fact (ran) |
| A dangling symlink, or a symlink loop | `NotFound` | Violation | Fact (ran) |
| A malformed `package.json` in the target's directory or any directory above it | `Json` error | Violation, even for an import that names an existing file exactly (`./badpkg/index.ts`), and although that file is a node of the graph | Fact (ran) |
| A malformed `package.json` at the project root | `Json` error for every relative import | Every relative import in the project is a violation | Fact (ran): one trailing comma |
| A malformed `package.json` *above* the project root, when the project has none of its own | `Json` error | The same: a file outside the project fails the whole analysis of its imports | Fact (ran) |
| A `package.json` that can't be read (mode `000`) | Treated as absent | A directory import resolves to a different file: `./unreadpkg` went to `index.ts` instead of its `main`, `lib.ts`, without any message | Fact (ran) |
| The real path can't be established (an I/O error while following links) | `IOError` | Violation | Fact (code), not reproduced |
| None of the TypeScript substitutions exist | `ExtensionAlias` | Practically unreachable: each candidate list ends with the original extension, so the file named is always tried | Fact (code) |
| The resolver returns a path that is no longer a file | (success) | Dropped: no edge, no warning, no log. Only possible if the filesystem changes during the run, because the resolver caches what it has already inspected | Fact (code) |

Why an inaccessible target looks missing is explained in *How `oxc_resolver` reports failure*, below.

Why `package.json` matters at all (the resolver's wider behaviour is recorded as an idea, [`future-ideas.md`, *Exploring `oxc_resolver`'s behaviour, or alternatives to it*](future-ideas.md#smaller-ideas)): after every successful resolution the resolver looks for the nearest `package.json` above the result, walking up to the filesystem root, to attach package information to its `Resolution` (`find_package_json_for_a_package`). depend uses nothing from it. A `package.json` that can't be parsed turns the successful resolution into an error. **Fact (code, ran).**

### How `oxc_resolver` reports failure

These facts come from reading `oxc_resolver` 11.24.3 and from a probe program, which isn't part of the project. The probe resolves specifiers with depend's options, using only the library's public API: `resolve_with_context`, and a `FileSystem` wrapper that records every error the resolver receives from the filesystem. Facts it established are marked **Fact (ran, probe)**.

**The errors it returns. Fact (code).** `ResolveError` is a non-exhaustive enum. With depend's options and a relative specifier, four variants can occur:

| Variant | When |
|---|---|
| `NotFound(specifier)` | No candidate was found. Its documentation says only "Cannot find module"; it promises nothing about why |
| `Json` | A `package.json` couldn't be parsed: one a directory import needs, or the nearest one above a successful result |
| `IOError` | The real path of a file that was found couldn't be established (`load_realpath`). This is the only place an I/O error is passed on. Not reproduced |
| `ExtensionAlias` | Practically unreachable, because each of depend's substitution lists ends with the original extension |

The other variants need options or kinds of specifier that depend doesn't use: `tsconfig`, aliases, the browser field, built-in modules, or `exports` and `imports` maps.

**Where filesystem errors are lost. Fact (code).**

- **Inspecting a candidate.** Every strategy decides whether a candidate exists through the cache's `is_file` and `is_dir`: the name as written, appended extensions, TypeScript substitutions, a directory, its `index` files and its `package.json` `main`. Those read metadata with `symlink_metadata(..).ok()` (`CachedPath::link_metadata`), and for a symlink they also follow the link with `canonicalize(..).ok()`, then `metadata(..).ok()` (`Cache::followed_metadata`). Any error becomes "no such path".
- **Reading a `package.json`.** `Cache::find_package_json_impl` treats a failed read, for any reason, as "no `package.json` here" and continues in the parent directory. Only a parse error is reported, as `Json`.
- **Caching.** A resolver inspects each path once and keeps the answer, not the error. depend uses one resolver for a whole project, and a fresh one per document.
- **No listing.** The resolver never lists a directory (there is no `read_dir`): it inspects candidates by name. A directory that can be searched but not listed is no obstacle to it. One that can be listed but not searched hides everything inside it.

**What the filesystem said, and what the resolver reported. Fact (ran, probe).**

| Case | Errors the resolver received | Its result |
|---|---|---|
| `./missing`, which doesn't exist | `NotFound` for each of the 9 candidates | `NotFound` |
| `./locked000/x` and `./locked000/x.ts`, in a directory that can't be searched (mode `000`) | `PermissionDenied` | `NotFound` |
| `./locked000`, a directory import of that directory | `PermissionDenied` for its `package.json` and each `index` candidate | `NotFound` |
| `./nosearch/x`, in a directory that can be listed but not searched (mode `644`) | `PermissionDenied` | `NotFound` |
| `./linkdir/x`, through a symlinked directory that points at a mode-`000` one | `PermissionDenied` | `NotFound` |
| `./tolocked.ts`, a symlink to a file in a mode-`000` directory | `PermissionDenied` while following the link | `NotFound` |
| `./loop.ts`, a symlink loop | `FilesystemLoop` | `NotFound` |
| `./dangling.ts`, a symlink to nothing | `NotFound` while following the link | `NotFound` |
| `./util.ts/x`, through a file | `NotADirectory` | `NotFound` |
| A 300-character name | `InvalidFilename` | `NotFound` |
| `./locked311/nothere`, missing from a directory that can be searched but not listed (mode `311`) | `NotFound` | `NotFound` |
| `./mainlocked`, whose `package.json` `main` points into a mode-`000` directory | `PermissionDenied` for the `main` candidates | `NotFound` |
| `./badpkg/index.ts`, beside a malformed `package.json` | none | `Json` |
| `./unreadpkg`, whose `package.json` (with a `main`) can't be read | `PermissionDenied` reading `package.json` | Success, through `index.ts` instead of `main` |

**What the public API offers. Fact (code).**

- **Public:**
  - `ResolveError`;
  - `ResolverGeneric::new_with_file_system` with the `FileSystem` trait (`read`, `read_to_string`, `metadata`, `symlink_metadata`, `read_link`, `canonicalize`);
  - `resolve_with_context`, which fills a `ResolveContext` with `file_dependencies` and `missing_dependencies`. They are documented only as files "found" and dependencies "not found on file system", the information a build tool uses to decide which paths to watch.
- **Not documented, and so incidental:**
  - which filesystem calls the resolver makes, and in what order;
  - how it interprets their errors;
  - what exactly goes into `missing_dependencies`.

  A change to the trait's signature would show at compile time; a change in these behaviours wouldn't.

**What `missing_dependencies` contains. Fact (ran, probe; code).**

- **Every path the resolver checked and didn't find,** whatever error hid it, and for successful resolutions as well as failed ones. In every case in the table above, each failing candidate was listed.
- **The same list when the answers come from the cache.** Resolving `./missing` a second time made no filesystem calls, but still listed its 9 paths.
- **Entries that aren't missing candidates:**
  - directories that exist but aren't files, such as `src/locked000` itself;
  - `package.json` files that exist but couldn't be read: `src/unreadpkg/package.json`, whose metadata is readable;
  - `package.json` lookups in ancestor directories, which can lie outside the project. The directory lookup searches upward and then keeps only the directory's own file (`get_package_json`), so `src/package.json` is listed for `./locked000`.
- **Not why** a path was missing.

**The recording filesystem. Fact (ran, probe).** The wrapper saw every error kind in the table above, including the `package.json` read errors that metadata alone can't reveal. But a filesystem call isn't tied to the resolution that made it, and because of the cache, only the first resolution to check a path causes a call. Resolving `./missing.js` after `./missing` reused the cached answers for `missing.ts` and its siblings, so the wrapper saw none of their errors the second time.

**What depend can know today. Fact (code).** depend calls `resolve`, so it receives only the result:

- **Success:** the target existed at that moment.
- **`Json` or `IOError`:** no evidence that the target is missing.
- **`NotFound`:** the target is either absent or couldn't be inspected, and depend can't tell which.

So, under the agreed direction, no `NotFound` can count as known missing today.

### What the source tree's records mean here

The source-tree investigation left two questions about its records to this one ([*Reading the source tree*, *Deferred*](#deferred-to-other-investigations)):

- **An import into a directory that couldn't be inspected** is exactly the case where resolution can't tell an absent target from an uninspectable one. The source tree's record of such directories is one possible source of the missing information (see *Approaches under consideration*, approach 1). **Fact (code):** the record would exist only on the whole-project path, and only for directories inside the project.
- **A target the walk missed** resolves successfully: the resolver reaches it by name, so it isn't a missing or an unknown target. That it wasn't analysed is what the source tree's agreed record of missed targets covers. **Fact (code, ran)** for the resolution; the record is the source tree's agreed direction, not built.

### Which files are source files

Followed up separately in [`dp-tn3wv`](roadmap.md#6-how-source-file-eligibility-is-defined-dp-tn3wv), which establishes how eligibility is defined and whether discovery and resolution can disagree.

- **One predicate decides what a source file is:** `is_source_file` (`parse_dependencies.rs`), which asks `oxc_span` whether the file name has one of eight extensions (`.js .mjs .cjs .jsx .ts .mts .cts .tsx`) and is valid UTF-8. The walk uses it to choose which files to read, and resolution uses it to drop resolved targets that aren't source files. **Fact (code).**
- **The resolver's candidate list is separate:** `EXTENSIONS` lists the same eight extensions in priority order, and nothing ties it to `is_source_file`. The two agree today because they were written to. **Fact (code).** **Limitation:** a change to one doesn't change the other.
- **Exclusions and nested projects share their predicates** between the walk and resolution (`has_excluded_component`, `nested_root_containing`). Resolution applies them to the real path of a resolved target, and to the lexical path of an unresolved one. **Fact (code).**
- **Symlinks are treated differently on purpose:** the walk skips them, resolution follows them. This is specified, and it is why the walk's nodes are real paths. **Fact (docs, code).**

**Resolution can reach files that the walk didn't include. Fact (code, ran).** The resolver only asks whether a candidate path exists; it never consults the walk. So it reaches:

- a file in a directory that can be searched but not listed (mode `311`), which `build_graph` then adds as a node without imports;
- a file created after the walk, or one that disappeared after it;
- on the single-document path, every file, because there is no walk at all.

### The whole-project and single-document paths

The differences below are followed up separately in [`dp-2rwdz`](roadmap.md#9-differences-between-whole-project-and-single-document-analysis-dp-2rwdz); today's behaviour is acceptable for now. The one that matters to this investigation is that the single-document path has no record of what the walk couldn't process (see *Approaches under consideration*, approach 1).

**What they share. Fact (code).** The same function, the same resolver options, the same filters in the same order, the same exclusion and nested-root predicates, and the same classification of specifier forms. Every case in the tables above behaves the same on both paths when the files involved are on disk and readable. A malformed `package.json` fails the same imports in both.

**Where they differ:**

- **Which files are analysed. Fact (ran).** The CLI and the LSP's startup diagnostics analyse the files the walk found and read. An opened document is analysed from the text the editor sends, whether or not the walk found or read it. In one test project, three files had no findings in the CLI or at LSP startup, and a violation each once opened in the editor:
  - `z.ts`, in a directory that can be searched but not listed, and imported by nothing: the walk missed it;
  - `y.ts`, in the same directory but imported: added as a node without its imports;
  - `latin.ts`, not valid UTF-8: kept as a node without imports, while the editor decodes it.

  So the same file can have different diagnostics in the same session, depending on whether it has been opened.
- **What is known about the tree. Fact (code).** The single-document path never walks, so it has no record of unreadable directories or missed files, now or under the source tree's agreed directions. It classifies the targets of its edges by their paths (`resolve_file_namespaces`), which gives the same namespaces as the node `build_graph` adds on the whole-project path.
- **What is resolved against. Fact (code, ran).** Both resolve against the disk. A document that isn't on disk is still analysed, and its imports resolve. Unsaved changes to *other* files are invisible to both.
- **The resolver's cache. Fact (code).** One resolver serves a whole project's analysis, a fresh one serves each document. Neither outlives its analysis, so there is no stale state between runs; within one project analysis, the cache is what makes the "no longer a file" case possible.

[`doc.architecture.md`, *The graph invariant*](doc.architecture.md#the-graph-invariant) says the two paths "agree only because of" the invariant that every resolved target is a node. That holds for how targets are classified, not for which files are analysed.

`/api/analysis` and `init` use the whole-project path. A target the walk missed appears in the API's tree as an ordinary file, indistinguishable from one that was read. **Fact (code).**

### Agreed direction

1. **Three results are distinguished:** a target that was resolved; a target that is known not to exist; and a target whose existence couldn't be established, because resolution met an error or a limitation.
2. **Only a target known to be missing is reported as an unresolved-import violation** (`undefined-dependency-namespace`). An unknown result is never presented as a proven missing dependency.
3. **A genuine `NotFound` stays distinguishable from an unexpected resolver error** (agreed when the step was planned; see [roadmap, *1.b*](roadmap.md#1b-dependency-resolution-dp-c2mg5-g)). Because the resolver itself reports inaccessible targets as `NotFound` (see *How `oxc_resolver` reports failure*), its error alone can't carry this distinction.

How the distinction is made, and how an unknown result is represented, are not decided.

### Limitations

These are the limitations within this investigation's focus. The others are listed under *Findings followed up elsewhere*.

1. **An inaccessible target is reported as a broken import.** An import into a directory that can't be searched, or through a symlink loop, is an `undefined-dependency-namespace` violation, the same finding as a typo. The resolver's `NotFound` can't separate them.
2. **A resolver error is reported as a missing target.** A `Json` error from a malformed `package.json`, or an `IOError`, becomes the same violation, even for an import that names an existing file that is a node of the graph. One malformed `package.json`, possibly outside the project, can do this to every relative import in the project.
3. **The resolver's error is discarded.** depend's only distinction among failures is lexical (where the specifier points), never why it failed. The error appears only in a debug log.
4. **A resolved path that is no longer a file disappears without a trace,** against the source tree's agreed direction that paths don't silently disappear. Rare: it needs the filesystem to change during the run.

### Approaches under consideration

None of these is approved. Each is a way to establish that a target is known to be missing, so that every other failure can be treated as unknown. Three were recorded when the investigation began; the fourth came out of studying the resolver. Approach 4 is the most promising so far, but it is a **Candidate**: it isn't agreed, and it isn't a complete solution until its limitations, below, are understood.

**1. The source tree's records.** After a `NotFound`, the import is unknown if its lexical target lies where the walk recorded a failure.

- **Paths:** whole project only. The single-document path never walks, so it would have no evidence either way.
- **What it establishes:** that the named path lies under a directory the walk couldn't list, or beside an entry whose type it couldn't determine. Only inside the project root, outside excluded names, and never through a symlink, which the walk skips.
- **Gaps (Fact (ran) for each example):**
  - It calls a genuine absence unknown in a directory that can be searched but not listed: the resolver can check candidates there, so its `NotFound` is reliable (`./locked311/nothere`).
  - It misses inaccessible paths reached through a symlink (`./linkdir/x`, `./tolocked.ts`), and candidates the specifier doesn't name, such as a `package.json` `main` (`./mainlocked`).
  - A directory that can be listed but not searched produces a record for each entry, not one for the directory, so finding the relevant records means knowing the candidate names.
  - Anything that changed after the walk is invisible to it.
- **Coupling:** none to `oxc_resolver`. It depends on the source tree's records, whose representation isn't decided and which aren't built.

**2. Inspecting the named path after a `NotFound`.** depend checks the lexical target, and the candidates it can derive from the specifier, itself.

- **Paths:** both.
- **What it establishes:** whether the named path, and the candidates depend derives from it, can be inspected, and with which error.
- **Gaps:**
  - It sees only what the specifier names. It would call `./mainlocked` missing, because the `main` candidates aren't visible in the specifier (Fact (ran, probe), from the errors the resolver received there).
  - A candidate symlink to an inaccessible file (`./tolocked` → `tolocked.ts`) is caught only if depend derives every extension candidate.
  - Deriving the candidates repeats part of the resolver's algorithm, and the two can drift apart.
- **Coupling:** none to `oxc_resolver`'s internals, but a copy of part of its algorithm.

**3. A recording filesystem.** depend passes the resolver a `FileSystem` that records every error it returns.

- **Paths:** both.
- **What it establishes:** the exact error for each filesystem call, including a `package.json` that couldn't be read.
- **Gaps:**
  - A call isn't tied to the resolution that made it.
  - Because of the cache, only the first resolution to check a path causes a call (Fact (ran, probe)). Using it therefore needs a lasting map from each path to its error, and each resolution's list of checked paths, which is approach 4; or a fresh resolver for each import, which gives up the cache.
  - It also records errors that don't bear on the target, such as ancestor `package.json` lookups.
- **Coupling:** high. The trait is public, but interpreting its calls means relying on undocumented behaviour: which calls are made, why, and what they mean.

**4. Checking the paths the resolver reports missing. Candidate, not approved.** depend resolves with `resolve_with_context`, possibly only after a `NotFound`: a second call is cheap, because the list is filled from the cache. It then inspects each path in `missing_dependencies` itself, following symlinks. A path that is absent is evidence of absence; any other error makes the import unknown.

- **Paths:** both.
- **What it establishes:** for every path the resolver checked and didn't find, whether it is absent or couldn't be inspected. With the probe's data, it separated every case in the table in *How `oxc_resolver` reports failure*: the `main` candidates of `./mainlocked`, the symlinks, and the genuine absence in a mode-`311` directory included (Fact (ran, probe): the list, and depend-side `metadata` and `symlink_metadata` of each entry).
- **Limitations, not yet understood well enough to call it complete:**
  - **The contents of `missing_dependencies` aren't documented.** The list holds entries that aren't missing candidates: existing directories, `package.json` files that couldn't be read, and ancestor `package.json` lookups, possibly outside the project. Telling which entries bear on the target means relying on how the resolver behaves today, and a later version could list more, fewer or different paths without any compile error. That every candidate is listed was observed in every case the probe tried, and follows from the code (`is_file`, `is_dir` and failed `package.json` reads add to it). It isn't guaranteed.
  - **An unreadable `package.json` looks fine to a metadata check** (Fact (ran, probe): `src/unreadpkg/package.json` has readable metadata, but can't be read). Only trying to read it reveals the problem. It appears in the list after a failed resolution (`./locked000`) and after a successful one that went through `index` instead of `main` (`./unreadpkg`). Whether it makes a result unknown is an open question, and borders on the idea set aside about `oxc_resolver`.
  - **The check happens after resolution.** A path can change in between. This is rare, but the result is no longer the resolver's own observation.
  - **Which filesystem answers count as absent** is an open question.
- **Coupling:** moderate. It uses public API only, but relies on the composition of a list whose contents aren't documented.

**Other possibilities.**

- **Combining 3 and 4:** the recorded errors give the exact cause at the moment of resolution, without a second inspection, and the list ties them to the resolution. It covers the most, with the most coupling.
- **A change upstream,** for example an option for `oxc_resolver` to report errors other than `NotFound` instead of hiding them. It is outside depend's control, and recorded only for completeness.

### Open questions

These need decisions. None of them is settled by the facts above.

1. **Which approach, or combination, establishes that a target is known to be missing?** And must the whole-project and the single-document paths use the same evidence? Approach 1 can't serve the single-document path.
2. **Which filesystem answers count as absent?** `NotFound` and `NotADirectory` say the path can't exist as named. The less clear cases:
   - a dangling symlink, where the link exists but its target doesn't;
   - a symlink loop (`FilesystemLoop`);
   - a name too long for the filesystem (`InvalidFilename`);
   - a directory where a file was a candidate, which says nothing either way.
3. **How much coupling to `oxc_resolver` is acceptable?** The choices are none (approaches 1 and 2), its public but loosely documented list (approach 4), or its internal behaviour (approach 3).
4. **Does a `package.json` that can't be read make a result unknown?** This covers a failed resolution (`./locked000`), and a successful one whose target may be wrong (`./unreadpkg`). The second borders on the idea about `oxc_resolver`.
5. **Which resolver errors are unknown?** Read with the agreed direction, every failure that isn't an established absence is unknown, including `Json` and `IOError`. To confirm: whether `ExtensionAlias`, which is practically unreachable and means the file named doesn't exist, counts as an absence.
6. **Do the current filters apply to unknown results, or are unknown results kept separately before filtering?**
   - **Fact (code):** each filter gives the same outcome whether a target was resolved or not found. A non-source extension is ignored either way, a target outside the root or in a nested project gets a scope warning either way, and an excluded target is ignored either way.
   - **The difference:** for a failure, those filters judge the lexical target, which approximates where the import would have led. A symlink, or a `main` pointing into `dist`, can make the two differ.
   - **The trade-off:** applying the filters treats unknown imports as missing imports are treated today. Keeping unknown results before filtering preserves more, but would report imports that would have been ignored.
7. **What does an import with an unknown target become, and what do later stages see of it?**
   - **Fact (code):** a failed import is an edge without a target today. Every reader of `edge.target` treats that as missing: `build_graph`, the namespace stage (`resolve_namespace_edges`, `resolve_file_namespaces`), the specifier policy, `init` (`generate_file_declarations`) and `/api/analysis`.
   - **Fact (docs):** the API contract promises that "Unresolved imports remain edges, with `targetId: null`", and that an unresolved edge always has a violation.
   - **One possibility:** keeping unknown imports out of `edges`, in a separate list, as `out_of_scope` already does on `DependencyGraph` and `FileGraph`. That leaves the downstream model unchanged, but they would then be presented nowhere until presentation is decided, and `/api/analysis` would return fewer edges.
   - **Another:** a third state on the edge itself, which changes every reader listed above and the contract's promises.

   Not decided. How unknown imports count towards an outcome, and how they are presented, are deferred (see below).
8. **Is a resolved path that is no longer a file an unknown result,** a record like the source tree's missed files, or does it stay dropped? **Fact (code):** depend's own check, `Path::is_file()`, returns `false` for any error, so it can't tell a deleted file from one that became inaccessible either.

### Findings followed up elsewhere

These are kept out of this investigation by agreement. Their facts stay in the sections above.

- **The single-document path's differences** from whole-project analysis: roadmap investigation [`dp-2rwdz`](roadmap.md#9-differences-between-whole-project-and-single-document-analysis-dp-2rwdz). Today's behaviour is acceptable for now, and redesigning it isn't committed to. Only its lack of the source tree's records bears on this investigation, through approach 1 and the first open question.
- **`oxc_resolver`'s behaviour around `package.json`,** and alternatives to the library: an idea, [`future-ideas.md`, *Exploring `oxc_resolver`'s behaviour, or alternatives to it*](future-ideas.md#smaller-ideas). It covers why the resolver reads `package.json` at all, including above the project root, and that an unreadable `package.json` silently changes a directory import's target, a case that never surfaces as an error. How a `Json` error is reported stays here (second limitation), and so does whether a `package.json` that can't be read makes a result unknown (fourth open question).
- **The two definitions of a source file** (`is_source_file` and `EXTENSIONS`), and whether discovery and resolution can disagree about a file, including on case-insensitive filesystems, which weren't tested: roadmap investigation [`dp-tn3wv`](roadmap.md#6-how-source-file-eligibility-is-defined-dp-tn3wv).
- **The gate's notion of a relative specifier,** which accepts `.hidden` and `..foo`, and the `#` and absolute specifiers it skips without the specification saying so: roadmap ticket [`dp-3mfd8`](roadmap.md#5-which-specifiers-are-analysed-as-relative-imports-dp-3mfd8).

### Deferred to other investigations

- **The shared outcome model (`dp-c2mg5-a`):** whether imports with unknown targets make a project's analysis partial, and whether an outcome applies to one document's analysis as it does to a project's.
- **Presentation (`dp-c2mg5-c`, `dp-c2mg5-d`):** how an import with an unknown target is shown in the API, the CLI and the editor.
- **Parsing (`dp-8qgpe`):** which statements produce imports, including `import()` and `require()`.

## How `depend.json` is loaded and interpreted (`dp-c2mg5-b`)

This stage reads a project's `depend.json` and turns it into a configuration the analysis can use: the namespace declarations in `folders` and `files`, the rules, and the specifier policy. The investigation covered what can go wrong between reading the file and using its patterns, what depend does in each case, how the CLI, the language server and the API differ, and what information about a problem survives to the caller.

**Status: investigation complete; nothing implemented.**

- **Specified:** the decided behaviour is specified as **Planned** in [`doc.design.md`, *Configuration Validity*](doc.design.md#configuration-validity), with Planned notes in the specification's other affected sections and in the API contract.
- **Kept here:** the facts the implementation will need, the outcome categories and the principle of preserving details (whose home is `dp-c2mg5-a`), the implementation proposals, and one candidate that isn't approved.
- **Open:** where invalid patterns are detected, which is for the implementation plan, and whether names are normalised.

The facts were established by reading `config/`, `namespaces/`, `project/`, `lsp/` and `api/`, by running the debug build (the CLI, the language server and `config-server`) on one small test project per case, and by a probe program that matches patterns with `globset` 0.4.21, the version depend uses.

### How configuration is loaded today

**One loader, no validation of its own. Fact (code).** `config::load_depend_config` (`config/load_depend_config.rs`) reads `<root>/depend.json` with `fs::read_to_string` and deserialises it with `serde_json::from_str` into `DependConfig`:

- `folders`, `files` and `rules` default to empty, and `specifierPolicy` defaults to `any`;
- a declaration requires `namespace` and `patterns`; a rule requires `namespaces` and `allowImports`;
- unknown keys aren't rejected: no struct has `deny_unknown_fields`.

**Patterns are checked only when they are compiled. Fact (code).** `namespaces/resolve_memberships.rs` compiles each declaration's patterns with `Glob::new`, with every option at its default (`build_glob_set`), and returns at the first error (`?`). Patterns are compiled afresh by every use:

- `resolve_namespaces`, once per whole-project analysis;
- `resolve_file_namespaces`, at every document the language server analyses;
- `resolve_folder_memberships`, for the folder memberships `/api/analysis` shows.

**Rules aren't validated at all. Fact (code, docs).** `violations::allowed_pairs` turns them into pairs; a name no declaration defines forms pairs that match no file. [`doc.design.md`, *Rule Evaluation*](doc.design.md#rule-evaluation) says so: "a misspelt name shows up as violations, never as an allowed import".

**Who loads the file, and when. Fact (code).**

| Caller | When `depend.json` is loaded |
|---|---|
| CLI `lint` | Per project, in `project::analyze_project_report`, after the source tree has been walked, parsed and resolved |
| Language server | Once per project in `initialize` (`lsp/initialize.rs`), calling `config::load_depend_config` directly, before any analysis. That copy serves until the server restarts |
| `GET /api/config` | On each request, calling `config::load_depend_config` directly. Patterns aren't compiled |
| `GET /api/analysis` | On each request, through `analyze_project_report`, like the CLI |

Discovery decides which projects exist, and it accepts only a regular file named `depend.json` (the `recurse` library). It never reads the file. So a `depend.json` that can't be read or parsed still makes a project, and its problem appears when the file is loaded. A file can be "missing" for a discovered project only if it is deleted after discovery, which `fs::read_to_string` reports like any other read error. **Fact (code).**

### What happens in each case

Every row is **Fact (ran)**, on a project whose `src/a.ts` imports `src/b.ts`.

**The file is rejected when it is loaded.** The project isn't analysed:

| Case | Message |
|---|---|
| Can't be read (mode `000`) | `Permission denied (os error 13)` |
| Not valid UTF-8 | `stream did not contain valid UTF-8` |
| Empty | `EOF while parsing a value at line 1 column 0` |
| A UTF-8 byte-order mark before valid JSON | `expected value at line 1 column 1` |
| A comment | `key must be a string at line 1 column 3` |
| A trailing comma | `trailing comma at line 1 column 15` |
| A required field is missing: `patterns`, or `allowImports` written as `allowImport` | `missing field \`patterns\` at line 1 column 31` |
| A value has the wrong type: `"patterns": "src/**"`, `"folders": null` | `invalid type: string "src/**", expected a sequence at line 1 column 50` |
| An unknown `specifierPolicy` (`"strict"`) | `unknown variant \`strict\`, expected one of \`any\`, \`explicit\`, \`source\`` |
| A key written twice | `duplicate field \`rules\` at line 1 column 19` |

**The file loads, but the analysis fails:**

| Case | Message |
|---|---|
| An invalid pattern: `src/[` in `folders` and `x/{` in `files` | `error parsing glob 'src/[': unclosed character class; missing ']'`. Only the first is reported, without its collection or namespace |

**The file is accepted without any message:**

| Case | What happens |
|---|---|
| A top-level array: `[]`, or `["source", [{ "namespace": "app", "patterns": ["src/**"] }]]` | `serde_json` accepts an array where a struct is expected and reads the fields by position (Fact (code): its `deserialize_struct` takes `[` as well as `{`). `[]` loads as an empty configuration; the second loads as `specifierPolicy: "source"` with those `folders` |
| Unknown keys at the top level (`"folder"`, `"rule"`) | Dropped. The project is analysed with no declarations and no rules, so every import is a violation |
| Unknown keys inside a declaration or a rule (`"pattern"`, `"note"`) | Dropped |
| A rule naming a namespace no declaration defines (`"ap"` for `"app"`) | The pair allows nothing: the import is `disallowed-import` |
| An empty namespace name `""`, in a declaration and in a rule | Works as an ordinary namespace: the project passes |
| Patterns that can never match: `./src/**`, `/src/**` | Match nothing: files are unclassified |
| A pattern that matches no file in this tree (`scr/**`) | Matches nothing |

### How the CLI, the language server and the API differ

**Fact (ran)** unless marked.

| | CLI `lint` | Language server | API |
|---|---|---|---|
| Rejected when loaded | `Failed to analyze project "<path>": <message>`, logged at `error` level; exit `1`, the same code as for violations; the other projects are still reported | A pop-up (`window/showMessage`): `Depend configuration error: <message>`, **without the project**. In one run, twelve such messages named none of their projects. The server keeps running, drops the project, and publishes no diagnostics for its documents, even when they are opened. Nothing is logged (Fact (code)) | `/api/config` and `/api/analysis` both return `200`, `{ "status": "failed", "error": "<message>" }` |
| An invalid pattern | The same as a rejected file | The project *is* loaded. The startup analysis fails with a pop-up, `Depend analysis error in <root>: <message>`. Each opened document's analysis fails again and is only logged | `/api/config` returns `ok`; `/api/analysis` returns `failed` |
| Accepted silently | Analysed | Analysed | `/api/config` returns the configuration as parsed, which hides a misspelt key: `{"rule": …}` comes back as an empty configuration |

Two further differences. **Fact (code).**

- **Order.** The CLI and `/api/analysis` walk, parse and resolve the whole project before they load its configuration. The language server loads first. When the project root can't be read and the configuration is invalid, the CLI reports the root and the language server the configuration.
- **Where the language server's output goes.** The extension names an output channel for the client (`outputChannelName: 'Depend Language Server'`, `depend-vscode/src/lsp/languageClient.ts`), and the server's logs, on stderr, are where `log::error!` lines go. Configuration failures are only shown as pop-ups, not logged.

### What information is available, and where it is lost

**Fact (code).** Each stage has more information than reaches the caller. Up to `project/`, a failure is a `Box<dyn Error>`, from which the original type can still be recovered. The information is lost for good where each caller turns it into text: the CLI's `log::error!`, the language server's `format!`, and the API's `ApiProjectFailure::new(error.to_string())`.

| Stage | What is available | Where it is lost | What it is needed for |
|---|---|---|---|
| Reading the file | `io::ErrorKind` (`NotFound`, `PermissionDenied`, `InvalidData` for text that isn't UTF-8) and the OS message. The path is known to the caller, but isn't in the message | The kind becomes text. The language server drops the project | Telling "deleted since discovery" from "no permission" from "not UTF-8"; naming the file |
| Parsing and structure | `serde_json::Error`: a category (syntax, data, end of file, I/O), a line and column, and a message that names the field or type | The category, line and column survive only inside the text | Telling malformed JSON from a wrong structure; pointing at the place in the file |
| Patterns | `globset::Error`: the pattern text and an error kind. The collection, declaration position and namespace are known where patterns are compiled (`compile_declarations`), but aren't attached | Everything after the first invalid pattern; the context of the one reported | Identifying each invalid pattern, as the agreed direction requires |
| Semantic problems | Nothing is produced. The inputs (declarations and rules) are all available when the file is loaded | — | Naming the rule, declaration or names concerned |

Positions in the file are lost for everything checked after parsing. **Fact (code):** `DependConfig` keeps no source positions, so a warning about a rule or a pattern can name it, but can't point at its line without a parse that keeps positions.

### Which patterns can never match

The agreed direction separates patterns that can never match the paths depend supplies from valid patterns that just match nothing today (see *Agreed direction*). Which patterns can never match depends on the exact paths depend matches and on how `globset` compares them.

**The paths depend matches. Fact (code).**
- **Which paths:** project-relative paths of files (the graph's nodes and the targets of edges) and, for `/api/analysis`, of directories. They come from the walk, or from stripping the project root from a resolved real path.
- **How they are spelled:**
  - `/` separators;
  - no leading `/` or `./`, and no trailing `/`;
  - no empty component (`//`), and no `.` or `..` component;
  - never the empty path: the root is never matched.
- **An exception on the single-document path:** a document whose real path can't be established (`lsp/did_open.rs`, when `canonicalize` fails) is used as the editor sent it. A path that isn't in its normal form could arrive that way. Not observed.

**How `globset` matches them. Fact (code).** On Unix, `Candidate::new` takes a path's bytes as they are (`normalize_path` changes nothing), so a pattern is compared with exactly that spelling.

**The probe's results. Fact (ran, probe).**

| Patterns | Result | Why |
|---|---|---|
| `/src/**`, `/**` | Match nothing | A leading `/`: depend's paths are relative |
| `./src/**`, `./**`, `src/./a.ts`, `**/./**`, `src/../src/a.ts`, `src/**/..`, `src//a.ts` | Match nothing | A literal `.`, `..` or empty component, which depend's paths never have |
| `src/`, `src/**/`, `*/` | Match nothing | A trailing `/`: depend's paths never end with one |
| `""`, the empty pattern | Valid; matches nothing | depend never matches the empty path |
| `**/` | **Matches every path** | `globset` parses a leading `**/` as one token, and a glob that is only that token is special-cased to match everything (`Glob::regex`'s special case for `**`). So `**/` behaves like `**` |
| `{/src/**,src/**}` | Matches `src/…` | Only one alternative has the leading `/` |
| `{src/,lib/**}` | Can match `lib/…` | Only one alternative has the trailing `/` |
| `src[/]a.ts`, `src\/a.ts` | Match `src/a.ts` | A character class, or an escaped character, can produce `/` |
| `[.]/src/**` | Matches nothing | A class that can only produce `.` makes a `.` component |

**What follows. Fact (code, ran).**
- **The text of a pattern alone doesn't decide it.** Alternatives, character classes and escapes can each make or break a match.
- **`globset` doesn't expose its parsed form.** Its public `Glob` API offers the pattern text, a compiled matcher, and the regular expression it builds (`Glob::regex`), but not the tokens. A check that is reliable for every pattern would have to reason about the regular expression, or parse the pattern again.
- **Only some forms are established as never matching:** a leading `/`, a literal `.`, `..` or empty component, a trailing `/`, and the empty pattern, each when it occurs outside any alternative, class or escape.

**`**/` is an exception to the trailing-`/` rule. Fact (docs, ran).** [`doc.design.md`, *Glob Syntax*](doc.design.md#glob-syntax) said that any pattern with a trailing `/` matches nothing, which holds for `src/` and `src/**/`, but not for `**/`. It now records `**/` as the exception it is: it matches every path, like `**`. Nothing changes this behaviour.

### Agreed direction

**The configuration checks** are specified as **Planned** in [`doc.design.md`, *Configuration Validity*](doc.design.md#configuration-validity). That section is the authoritative statement; in short:

1. **Strict parsing.** The top-level value must be an object, and unknown keys are rejected at every level, `"$schema"` included. Malformed JSON, wrong types, missing fields, duplicate keys and a byte-order mark are configuration failures. A JSON schema for editors is a possible future improvement (**Future**: [`future-ideas.md`, *A JSON schema for `depend.json`*](future-ideas.md#smaller-ideas)).
2. **Invalid glob syntax is a configuration failure,** detected before analysis by every entry point, with every invalid pattern reported by collection, namespace and pattern. Where the check lives isn't decided (see *Implementation proposals*).
3. **Patterns fall into three groups:**
   - a valid pattern that matches no file today is ignored;
   - one whose form can never match the paths depend supplies produces a warning;
   - invalid syntax is a failure.

   Only the forms verified in *Which patterns can never match* are recognised. Further detection waits for the separate investigation of glob mechanics (**Future**: [`future-ideas.md`, *Intuitive directory patterns*](future-ideas.md#intuitive-directory-patterns)). `**/` keeps its current behaviour.
4. **Last match wins,** as [`doc.design.md`, *Pattern Ownership*](doc.design.md#pattern-ownership) specifies. A dead copy produces a warning; a namespace repeated across declarations doesn't.
5. **Names:**
   - an empty name `""` produces a warning and stays a namespace;
   - a declaration with no patterns is ignored, but counts as declaring its namespace;
   - a rule naming a namespace no declaration has produces a warning, and analysis continues.
6. **Recovery stays out of scope:** partial loading, and more permissive parsing, are separate future considerations ([`future-ideas.md`, *Smaller ideas*](future-ideas.md#smaller-ideas)).
7. **The language server survives a project's configuration failure.** It keeps running, doesn't analyse that project, and reports the failure in its output channel with the project and the problem (Planned in [`doc.design.md`, *lsp*](doc.design.md#lsp)). Consistency means consistent outcomes, not identical behaviour or presentation: the CLI, the API and the language server may react to the same outcome differently.

**For the shared model.** These have no other home until `dp-c2mg5-a` decides the model:

8. **Three conceptual outcome categories:**
   - **success**, where the operation works as intended;
   - **warning**, where something isn't quite right but useful work can continue. Partial results, limitations and recoverable problems are kinds of warning;
   - **failure**, where the operation can't fulfil its purpose.

   A warning doesn't automatically stop useful work. These are categories, not technical states, and not every operation needs all three. The model and its representation are `dp-c2mg5-a`'s, not this stage's.
9. **Meaningful details are preserved,** including the error's type and relevant context, until the caller decides how to present them. Different stages, and different kinds of problem, may keep different details in different shapes: there is no single structure for all of them.

### Candidate: normalising whitespace in names (not approved)

Trimming leading and trailing whitespace from namespace names is a reasonable direction, but changing the core semantics isn't approved. Points to consider:

- `" frontend "` may reasonably mean `"frontend"`, and a name made only of whitespace may then count as empty, and produce the empty-name warning.
- Normalisation would have to apply alike to declarations and to the names rules use. Otherwise a rule could fail to find, or wrongly find, its namespace.
- Two names that differ only in whitespace would become one. How such a collision is reported, and what it means for precedence, needs care.
- Which declaration wins must stay as predictable as it is today.

Until something is decided, names are compared exactly as written. `" "` isn't empty, and doesn't warn.

### Limitations

Today's behaviour measured against the agreed direction:

1. **Structurally wrong files are accepted.** A top-level array is read by position. Unknown keys are dropped, so a misspelt top-level key turns the configuration into an empty one.
2. **An invalid pattern isn't a configuration failure.** It fails analysis instead, only the first is reported, and its collection and namespace aren't named. So the entry points disagree: `/api/config` calls the configuration `ok`, and the language server loads the project, then fails each analysis.
3. **No warnings exist:** not for empty names, dead copies, patterns that can never match, or rules naming undeclared namespaces.
4. **Details are reduced to text** by every caller, and the language server drops the project from its message.
5. **The language server reports configuration failures as pop-ups only,** not in its output channel, and without the project.

### Implementation proposals (not approved)

**Where invalid patterns are detected.** The outcome is agreed: every entry point detects invalid patterns before analysis. The location isn't. The constraints are facts (see *How configuration is loaded today*):

- the compile options exist in one place, `namespaces/resolve_memberships.rs` (`build_glob_set`, `Glob::new` with defaults);
- patterns are compiled afresh by whole-project analysis, by each document the language server analyses, and for the API's folder memberships;
- the language server and `/api/config` call `config::load_depend_config` directly, so a check that lives only in `project/`'s analysis path wouldn't reach them.

The ownership split the options are measured against: `config/` loads and parses the file, `namespaces/` owns how patterns are compiled and matched, and `project/` can coordinate loading and checking for every caller.

- **A. In the loader (`config/`).** `config/` would compile patterns itself:
  - with `globset` directly, the compile options would exist in two places that must agree, the same kind of duplication as `is_source_file` and `EXTENSIONS` ([`dp-tn3wv`](roadmap.md#6-how-source-file-eligibility-is-defined-dp-tn3wv));
  - through `namespaces/`, `config/` would depend on the component that depends on it.
- **B. In `namespaces/`, coordinated by `project/`.** `namespaces/` offers a check that compiles every pattern and returns every failure with its context. `project/` offers one function that loads a project's configuration and runs the check, which the CLI, the language server and `/api/config` all use. The cost: patterns are compiled once to check them and again wherever they are used. That is once more per project analysis, and, if the check runs only at load, nothing more per document.
- **C. Like B, but compiled once.** `namespaces/` returns the compiled patterns and later stages use them. The language server would then also stop recompiling every pattern for each document. It changes what `project/`, `namespaces/` and the entry points pass between them (`analyze_document`, `analyze_graph`, `LoadedProject`). It is a larger change, justified by performance more than by this stage's outcome.

Whichever is chosen, `build_glob_set` collects every error instead of returning at the first. The checks that produce warnings (empty names, dead copies, patterns that can never match, undeclared names in rules) need only the configuration, not the tree. So they can run wherever loading is coordinated, apart from analysis.

**Recognising patterns that can never match.** The agreed scope is the verified forms only, and only outside alternatives, classes and escapes. A simple check is enough for that: skip any pattern containing `{`, `[` or `\`, and look for the forms in the rest. That reads the pattern text, not `globset`'s parsed form, which it doesn't expose. Anything more complete waits for glob mechanics to be settled.

**Strict structural validation. Fact (docs, code)** for the mechanics:
- `#[serde(deny_unknown_fields)]` on `DependConfig`, `NamespaceDeclaration` and `NamespaceRule` rejects unknown keys.
- It doesn't reject a top-level array, because `serde_json` reads a struct from an array whatever the struct's attributes. Requiring an object needs a separate check, for example parsing to a JSON value first, or a custom deserialiser.
- The generated TypeScript types keep their shape.

What strict parsing changes elsewhere:
- **The API contract:** [`doc.config-server-api.md`, *`GET /api/config`*](doc.config-server-api.md#get-apiconfig-a-projects-configuration-as-parsed) says today that unknown keys are dropped, and that "glob patterns are not validated". Both statements change, so the contract changes when this is built.
- **Writing operations:** `dp-e9ryt`'s question about unknown keys when operations write the file mostly disappears, because a file with unknown keys would no longer load.

**Load before walking.** If the CLI and `/api/analysis` loaded and checked the configuration before walking the tree, as the language server does, a configuration failure would be found before the expensive work. Every entry point would also report the same problem when the root can't be read as well. What they would do with a tree they can still build belongs to `dp-c2mg5-e`.

**Configuration checks and observations about the tree are different things.** Every check in *Agreed direction* items 1 to 5 is decided from the configuration alone, so it gives the same answer on every entry point and both analysis paths. Whether a pattern matches a file, or a namespace has any member, depends on the tree. That is why patterns matching no files are ignored here, and why such observations don't belong in configuration outcomes.

**Preserving details.** Keep each stage's error typed until the boundary where `project/` returns its result, and turn it into text only where it is presented:
- `io::Error`, with its kind;
- `serde_json::Error`, with its category, line and column;
- each pattern failure, with its collection, declaration position, namespace and pattern;
- each warning, with the names or patterns it concerns.

Not all of them need the same shape. Positions in `depend.json` are available only from the parser's errors; warnings found after parsing can name what they concern, but can't point at a line without a parse that keeps positions.

**The language server's report.** Log each configuration failure with its project's root, at a level the default output channel shows. Whether a pop-up is also shown is presentation (`dp-c2mg5-d`).

### Open questions

1. **Where invalid patterns are detected:** one of the *Implementation proposals*, settled in the implementation plan of `dp-c2mg5-b`.
2. **Normalising whitespace in names,** the candidate above: adopted, left for later, or dropped. Until something is decided, names are compared exactly as written.

### Deferred to other investigations

- **The shared outcome model (`dp-c2mg5-a`):**
  - how the three categories are represented, and how a configuration's warnings and failures combine with the other stages' into a project's outcome;
  - the shape of the preserved details;
  - **a difference in terms:** the roadmap's `dp-c2mg5-a` names the outcomes "success, partial, failure", while the categories agreed here are "success, warning, failure", with a partial result as one kind of warning. `dp-c2mg5-a` resolves it when it defines the model.
- **Presentation (`dp-c2mg5-c`, `dp-c2mg5-d`):**
  - how the CLI, the language server and the API present configuration failures and warnings;
  - the CLI's exit codes, which today don't tell a failure from violations;
  - whether the language server also shows a pop-up;
  - whether diagnostics are shown inside `depend.json`, which would need positions that `DependConfig` doesn't keep.
- **The tree without a usable configuration (`dp-c2mg5-e`):** what `/api/analysis` returns when the configuration fails.
- **Editing (`dp-ypuyg-d`, `dp-e9ryt`):** which names and patterns operations refuse, for example empty names, and whether they tidy away empty declarations and dead copies.
- **Glob mechanics (Future, [`future-ideas.md`, *Intuitive directory patterns*](future-ideas.md#intuitive-directory-patterns)):** any further detection of patterns that can never match, and how the recognised forms change if glob semantics change.

## Project discovery (`dp-c2mg5-h`)

Discovery decides which projects exist below a starting directory and, for each one, the nested project roots that bound it and the project that contains it. It runs before any project is analysed, and every later stage takes its boundaries from it. The investigation covered how projects are found, what discovery leaves out on purpose, what happens when it can't read something, what it returns to the CLI, the language server and the API, and what information about an incomplete walk survives to them.

**Status: investigated; directions agreed on preserving discovery problems, on `lint` when its directory can't be analysed, on the language server finding no projects, and on entries that disappear during the walk. Protecting directories whose boundary is uncertain is a proposal, and the remaining questions are open. Nothing implemented.** The facts were established by reading `project/discover_projects.rs`, `project/find_project_root.rs`, the `recurse` library (`~/dev/rust-libs/recurse/src/lib.rs`), `main.rs`, `lsp/initialize.rs`, `lsp/did_open.rs` and `api/`, and by running the debug build on small test trees: `lint`, `init`, `config-server` with `curl`, and the language server driven over stdio by a script that sends `initialize`, `initialized` and `didOpen` and records the messages, diagnostics and log lines. Directories were made unreadable with three modes: `000` (neither listed nor searched), `311` (searched but not listed) and `644` (listed but not searched).

### How discovery works today

**Two searches, both in `recurse`. Fact (code).**

- **Downward:** `discover_projects(root, exclusions)` calls `discover_project_roots`, which calls `recurse::recurse_downwards(root, ["depend.json"], [], exclusions)`. For each entry, in parallel (rayon), the walk:
  1. inspects it with `symlink_metadata`; a failure is recorded and the entry skipped;
  2. skips a symlink without a trace;
  3. matches a regular file by name, and goes no further;
  4. skips anything that is neither a file nor a directory;
  5. skips a directory whose own name is excluded;
  6. lists the directory; a failure is recorded and the directory skipped;
  7. records the directory when one of its entries can't be read during the listing, and keeps the others.

  The starting directory is listed directly: a failure there is returned as an error, not recorded. It is never checked against the exclusions.
- **Upward:** `find_project_root(start)` calls `recurse::recurse_upwards`. It resolves `start` to its real path, then checks `<dir>/depend.json` with `symlink_metadata` in `start` and each parent, nearest first. A regular file is a match; any other type, or `NotFound`, moves on; any other error stops the search with an error, because a match in that directory would be nearer than anything above it. `find_project_root` wraps the error as `could not search for depend.json above <start>: …`.

**What makes a project. Fact (code, ran).** A regular file named exactly `depend.json`. Discovery never opens it. A `depend.json` that is a symlink, or a directory named `depend.json`, doesn't make a project, in either direction ([`doc.design.md`, *Project Boundaries*](doc.design.md#project-boundaries)); the downward walk enters such a directory like any other.

**What `discover_projects` returns. Fact (code).**

- `recurse` returns a `Discovery` whose `unreadable` field lists each path it couldn't read, relative to the root, with its `io::Error`.
- `discover_project_roots` sorts that list by path, logs each entry at `warn` (`Failed to read <path> while discovering projects: <error>. A project inside it would not be found.`), and drops it.
- The project roots are the parents of the `depend.json` files found, sorted and without duplicates. For each, `nested_roots` is every discovered root strictly below it (all depths, relative), and `parent` is the closest discovered root strictly above it. Both are computed from the list alone, so they are exactly as complete as the list.
- The result is `Result<Vec<DiscoveredProject>, Box<dyn Error + Send + Sync>>`. The error case is only the starting directory that couldn't be listed, and it carries the bare `io::Error`, without the path.

**Who discovers, from where. Fact (code).**

| Caller | Starting directory | Searches upward first | When discovery runs | What it uses |
|---|---|---|---|---|
| `lint` | The root of the project that owns its directory | Yes, `find_project_root` | Once | The owner and the projects at or below its directory; each one's `nested_roots` as its boundary |
| Language server | Its directory argument (the extension's `depend.projectRoot`) | No | Once, in `initialize` | Every project with its `nested_roots`, for the server's lifetime: the startup analysis, and `owns_path` to choose a document's project |
| `config-server` API | The server's directory, found upward once at startup | At startup only | On every request: `/api/projects`, and every per-project request, to look the id up (`find_requested_project`) | The list, `parent`, and `nested_roots` for the analysis and the tree |
| `init` | Its directory | Only to name an enclosing project | Once | The roots to leave out of the new project |

Every command's directory is resolved to its real path when the arguments are parsed. After that, the upward search's own `canonicalize` has already shown that every parent can be searched, so the remaining ways for it to fail are I/O errors and the directory disappearing in between. **Fact (code); not reproduced.**

### What discovery leaves out on purpose

These are established rules, not failures. **Fact (docs, code).**

- **Symlinks** are never followed, and a symlinked `depend.json` never makes a project (see *Reading the source tree*, which keeps the same rules).
- **Directories with an excluded name** are not entered, at any depth below the starting directory. A project inside one is found only when something starts from it or below it: `lint` in `node_modules/pkg` uses `node_modules/pkg` as its project, while the language server and the API, started above it, never list it ([`doc.design.md`, *Project Boundaries*](doc.design.md#project-boundaries)). In the editor, a document there belongs to the enclosing project, which excludes it, so it gets no diagnostics. **Fact (code)** for the editor case; not run.
- **Entries that are neither files nor directories** are skipped without a trace.

One ordering detail is already documented: `recurse` inspects an entry before it checks the excluded name, so a failure to inspect an entry that would have been excluded is still recorded ([`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered)).

### What happens in each case

Every row is **Fact (ran)** unless marked. *Warning* means a `log::warn!` line: hidden by default in the CLI and the config server, which log only errors without `--verbose`; shown in the language server's output channel, because the extension always starts it with `--verbose`.

| Case | What discovery knows | What happens |
|---|---|---|
| The starting directory can't be listed (`311`) | the `io::Error`, without the path | Discovery fails. `lint` from a subdirectory: `Application failed: Permission denied (os error 13)`, exit `2`, no path. Language server: a pop-up `Depend discovery error: Permission denied (os error 13)`, no path, nothing logged; the server runs with no projects. API: the server starts (the upward search needs only search permission), then every `/api` request that discovers answers `500 {"error":"Permission denied (os error 13)"}`, `/api/config` of the root project included, although its `depend.json` is readable |
| A directory below can be neither listed nor searched (`000`), with a nested project inside | its path and error | A warning. The project inside is missing from `lint`, the language server and `/api/projects` (`200`, only `"."`). A request for its id is `404 {"error":"unknown project"}`. `lint`'s exit code is decided by the other projects |
| A directory below can be searched but not listed (`311`), with a nested project inside that the enclosing project imports | its path and error | The nested project is missed, and so is the boundary. Resolution still reaches its files by name, so the enclosing project analyses them as its own: an import that is a scope warning when the directory is readable (`it points into nested project 'gate/child'`) becomes an `undefined-dependency-namespace` violation, and the file becomes a node of the enclosing project. `/api/analysis` draws `gate/child` as an ordinary folder of the enclosing project, not as a project node. In the language server, a document opened in the missed project is analysed with the enclosing project's configuration (`Source file has no namespace defined` instead of a scope warning). `init` in the enclosing directory writes a file declaration and a rule for the nested project's file |
| A project directory can be listed but not searched (`644`) | each entry's path and error: one record per entry | `…/p/depend.json` and `…/p/src` are each a warning, worded `A project inside it would not be found`; for `depend.json` the project missed is `p` itself. The source walk logs the same two entries again |
| `lint` of a directory below a directory that can't be listed, without a `depend.json` of its own (`lint t5/gate/b`, `gate` mode `311`) | `gate`'s path and error | Nothing under `gate` is analysed, nor is the project nested in `b`. `lint` prints nothing and exits `0`; the reason is only in warnings. `lint` of the nested project's own directory analyses it normally. In the editor, a document in `b` gets diagnostics when opened, from the enclosing project, and a document in the nested project is judged by the enclosing project's configuration |
| No project at or below the language server's directory (`lsp t8/src`, with the `depend.json` in `t8`) | nothing is wrong | No projects, no message, no diagnostics, and no log line beyond startup. (`lint` and the config server search upward first and fail with exit `2` when nothing is found, so this case is the language server's) |
| Listing a directory fails partway through | the directory, not the entry | Recorded under the directory; the other entries are kept. For the starting directory, the record's path is empty. **Fact (code);** not reproduced |
| An entry disappears between the listing and its inspection, or a directory between its inspection and its listing | `NotFound` | Recorded and logged like any failure, as "a project inside it would not be found". **Fact (code);** not reproduced |
| A `depend.json` appears or disappears after discovery | nothing | `lint` runs once. The language server keeps its list until it restarts. The API discovers again on every request, so it follows the disk; a `depend.json` deleted between a request's discovery and its load fails as a configuration that can't be read (see *How `depend.json` is loaded and interpreted*). **Fact (code)** |
| A `depend.json` that can't be read, isn't UTF-8 or is malformed | nothing: discovery never opens it | Still a project; the failure belongs to configuration loading (see *How `depend.json` is loaded and interpreted*). **Fact (code, ran)** in that investigation |
| The upward search fails | the error, wrapped with the start directory | `lint`, `config` and `config-server`: `Application failed: could not search for depend.json above <directory>: …`, exit `2`. `init`: a warning, and no enclosing project is named. **Fact (code, docs);** not reproduced |

### How the CLI, the language server and the API differ

**Fact (ran)** unless marked.

| | `lint` | Language server | API |
|---|---|---|---|
| Starting directory unreadable | Exit `2`, message without the path (its own directory unreadable is checked first, with the path) | Pop-up without the path; server keeps running with nothing; not logged | Server starts; every request that discovers is `500`, without the path |
| A directory below unreadable | Warning, hidden by default; exit code unaffected | Warning in the output channel | Nothing in the response; a warning, hidden by default |
| A project missed | Not analysed; nothing in the output | Not analysed; its documents belong to the enclosing project, if there is one | Not listed; its id is `404 unknown project` |
| No project found | Impossible: the upward search fails first (exit `2`) | Silent | Only if the server's directory lost its `depend.json` after startup |
| How often discovery runs | Once | Once, at startup | On every request, for the whole server's directory, even to look up one project |

The three also start from different directories by design: `lint` from its directory's owner, the language server from the directory it is given without looking upward, and the API from the directory found at startup ([`doc.design.md`, *Commands*](doc.design.md#commands)). So whether a project is found can depend on the entry point, as the rows on `311` directories and excluded directories show. **Fact (code, ran).**

### What information is available, and where it is lost

**Fact (code).**

| Point | What is available | What is lost | What it is needed for |
|---|---|---|---|
| `recurse_downwards` | Each unreadable path, relative to the root, with its `io::Error` (kind and OS message) | Which case it was: a directory that couldn't be listed, an entry whose type couldn't be determined, or a listing that failed partway. The path alone doesn't say, and the partway case names the directory, not the entry. A path that vanished (`NotFound`) is recorded like a failure | Wording a report correctly; telling a failure from a disappearance |
| `discover_project_roots` | The sorted list | Everything: it is logged and dropped. `DiscoveredProject` has no field for it, and the function returns only the projects | Any caller telling a complete discovery from an incomplete one |
| Not computed anywhere | Which discovered project, if any, owns each unreadable path (`owns_path` could tell) | — | Telling which project's boundaries may be wrong, and whether a problem concerns a project or only the run |
| The starting directory's error | The `io::Error`, boxed; its kind can still be recovered by downcasting | The path, from the start. Each caller then turns the error into text: `Application failed: …`, `format!` into the pop-up, `internal_error(error.to_string())` | Naming what couldn't be read |
| The API's lookup by id | Whether discovery was complete (if it were kept) | A missed project and an unknown id are the same `404` | Telling the client that a project may exist but couldn't be seen |

### Discovery problems and problems of later stages

The same unreadable directory can matter to several stages. What is discovery's own, and what isn't:

- **Discovery's own:** the list of projects, and the boundaries derived from it (`nested_roots`, `parent`). An unreadable directory is a discovery problem because a project inside it may be missing from that list.
- **The source tree's (`dp-c2mg5-f`):** the files inside an unreadable directory that belong to a discovered project. When a directory is inside a project, both walks meet it and both report it, each with its own consequence: missing projects, and missing files. The source tree's record of it is agreed (*Reading the source tree*, *Agreed direction*).
- **Resolution's (`dp-c2mg5-g`):** what an import into an unreadable directory becomes.
- **Configuration's (`dp-c2mg5-b`):** everything about a `depend.json` once it has been found.

**Where discovery reaches into later stages. Fact (ran).** A missed nested project is not only a missing entry in a list. The enclosing project's boundary is then wrong, and when resolution can still reach the missed project's files (the `311` case), the enclosing project analyses, classifies and reports them with its own configuration, in `lint`, in `/api/analysis`, in the editor and in `init`. When resolution can't reach them (`000`), imports into them become false violations, which is resolution's case.

**"It concerns the run, not one project."** The roadmap's ticket says that what discovery can't read concerns the run, because discovery finds the projects before any is analysed. **Fact (code, ran):** only partly. A path discovery couldn't read lies in at most one discovered project's subtree (by `owns_path`). For that project it can change the analysis, as above. A path outside every project, such as a directory beside the packages of a monorepo whose root has no `depend.json`, concerns only the run.

### Limitations

These describe today's behaviour. The *Agreed direction* below addresses some of them; the rest stay open.

1. **An incomplete discovery looks complete.** No caller can tell: `lint`'s exit code and output, `/api/projects`' `200`, and the language server's startup are the same as for a complete one. The only trace is a warning, hidden by default in the CLI and the API.
2. **A missed nested project changes the enclosing project's results:** files analysed with the wrong configuration, scope warnings turned into violations, and, in the editor, documents judged by the wrong project. `init` writes declarations for them.
3. **`lint` of a directory below an unreadable directory** reports nothing and exits `0`, although nothing in it was analysed. (Its own directory being unreadable is an error.)
4. **A failure of the starting directory doesn't name the path** in `lint` (when it isn't `lint`'s own directory), the language server or the API.
5. **The API's per-project endpoints depend on a discovery of the whole server's directory.** One unreadable starting directory makes every endpoint `500`, even for a project whose own files are readable. A missed project is `404 unknown project`.
6. **The language server says nothing when it finds no projects.** And when its starting directory can't be listed, the reason is shown only in a pop-up: it isn't logged, so it never reaches the output channel. **Fact (ran).**
7. **The records and their wording conflate cases:** an entry that couldn't be inspected is described as a directory with "a project inside it", including `depend.json` itself; an entry that vanished during the walk is reported as a failure to read; a listing that failed partway names only the directory.
8. **A directory inside a project is reported by both walks,** in two log lines with different wording.

### Agreed direction

1. **Discovery problems are preserved.** `recurse` already returns what it couldn't read as data. depend no longer discards it after logging it: the information stays available for the shared outcome model and for later stages that need to know discovery was incomplete. The representation isn't decided (see *Implementation proposals*).
2. **`lint` fails when the project it was asked for can't be established or analysed.** Reporting success is then misleading. Under the current understanding of the CLI's exit codes (`0` a successful analysis, `1` violations found, `2` the operation failed), this is exit `2`. How the outcome is represented is `dp-c2mg5-a`'s, and the wording is `dp-c2mg5-d`'s. Facts that bear on it:
   - **The owner itself is reliable. Fact (code).** The upward search needs only search permission, which the argument parser's `canonicalize` has already shown for every directory above `lint`'s; any other error already fails with exit `2`.
   - **What fails today is analysing the directory. Fact (ran).** In `lint t5/gate/b`, the owner `t5` is established, but its walk can't list `gate`, so nothing in `b` is analysed, and a project nested in `b` can't be found. This is the case that exits `0` today and that the direction covers.
   - **The starting directory of discovery** (the owner's root) and `lint`'s own directory are already exit `2` today.
   - **The specification says otherwise today.** [`doc.design.md`, *lint*](doc.design.md#lint) and [`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered) say a directory `lint` can't read between the owner and its directory is only a warning. Both change when this direction is specified.
   - **A project whose analysis fails exits `1` today** ([`doc.design.md`, *lint*](doc.design.md#lint)), the same as violations, which doesn't fit the exit-code understanding above. That is already deferred to `dp-c2mg5-d` (see *How `depend.json` is loaded and interpreted*, *Deferred*).

   Which further cases count as "can't be analysed", as opposed to a partial result, is an open question (see below).
3. **Finding no projects is a meaningful state for the language server, not necessarily a failure.** The possibility of a running server that recovers when a project is created later is kept open. How it would recover (rediscovery, restarts driven by the extension, its lifecycle in general) belongs to a separate investigation, not to this one (see *Deferred*). **One constraint applies to any such work:** recovering or restarting must not silently lose the original reason discovery gave. The output channel keeps the useful error information.
4. **An entry that disappears during the walk stays a discovery problem.** If an entry vanishes between being listed and being inspected, the resulting record is preserved like any other, for now. No special recovery is designed for it. The record keeps its `io::Error`, so a `NotFound` stays recognisable if that is ever wanted.

### Proposal: protecting directories whose boundary is uncertain (not approved)

**The concern.** A directory that `recurse` couldn't inspect may contain a nested project. If it does, later stages treat that project's files as the enclosing project's own (see *What happens in each case*, the `311` row). Protecting such directories from later analysis would prevent that. This is a question to understand before anything is decided, not a commitment.

**What bears on it. Fact (code, ran).**

- **Which directories it would cover:** a directory that couldn't be listed (`000`, `311`); the parent of an entry whose type couldn't be determined (`644`), where the entry may be `depend.json` itself, so the uncertain project is that directory; a directory whose listing failed partway, where some entries were read.
- **What the enclosing project gets from such a directory today:**
  - in the `000` case, nothing: the source walk can't enter it either, and imports into it fail to resolve, which is resolution's case (`dp-c2mg5-g`);
  - in the `311` case, the files that something imports: resolution reaches them by name and `build_graph` adds them as nodes without imports. Those files belong either to the enclosing project, or to a project discovery missed, and nothing today can tell which;
  - in the editor, any document opened there, analysed with the enclosing project's configuration.
- **Most such directories contain no project at all.** Protecting them all trades possible false findings under the wrong configuration for missing findings about the enclosing project's own files.
- **The source tree's agreed direction** already says a file the walk missed is never presented as analysed (*Reading the source tree*, *Agreed direction* 5). Protection would go further: it would also stop such files being classified and judged as the enclosing project's.
- **Discovery's records reach the language server.** The server keeps its discovery result for its lifetime, so, unlike the source tree's records, discovery's could also inform the single-document path (`owns_path`).

**Ways it could work, none of them evaluated in full:**

- **Report only:** analysis stays as it is, and the preserved record says the project's boundary may be incomplete.
- **An uncertain boundary:** files below the directory aren't analysed as the enclosing project's own, and imports into it become unknown results, in the sense of resolution's agreed direction.
- **As a nested root:** the existing mechanism, but its consequences claim too much. Imports into the directory would get the scope warning `it points into nested project …`, which asserts a project that may not exist, and the enclosing project's own files there would stop being analysed.

**Questions for discussion:** whether the parent of an entry that couldn't be inspected counts, or only a directory that couldn't be listed; whether a listing that failed partway counts; whether protection applies to the single-document path as well as the whole project; and how it relates to the unknown results of `dp-c2mg5-g`.

### Candidate: richer records from `recurse` (not approved)

`recurse`'s record is one path and one `io::Error`. It doesn't say whether a directory couldn't be listed, an entry couldn't be inspected, or a listing failed partway (and for the last, it names the directory, not the entry). Telling them apart would make reports accurate and would matter to the protection proposal above. It is a candidate improvement within the broader audit of success, warning and failure outcomes (`dp-c2mg5`). It would change `recurse`, a separate project (`~/dev/rust-libs/recurse`), so it isn't approved and needs agreement before any change. It doesn't block this investigation: depend can preserve today's records as they are.

### Open questions

Questions about representation and presentation are left to the steps named in *Deferred*.

1. **Is an incomplete discovery a problem of the run, of the project that owns the unreadable path, or both?** The facts in *"It concerns the run, not one project"* suggest both, depending on where the path lies. The answer decides to whom a preserved record is attributed. For `dp-c2mg5-a`.
2. **Should directories whose boundary is uncertain be protected from later analysis,** and if so, how? See the proposal above.
3. **Which cases make `lint`'s requested directory "not analysable",** and so exit `2` under *Agreed direction* 2, rather than a partial result? An unreadable directory between the owner and `lint`'s directory means nothing in it was analysed. Open: an unreadable directory *inside* `lint`'s directory, or elsewhere in the owner's tree, where some of the requested results were produced. Where the line falls between a failure and a partial result is for `dp-c2mg5-a`.
4. **Should the API's per-project lookup depend on discovering the whole server's directory,** and should a lookup during an incomplete discovery be distinguishable from an unknown id? The behaviour is this question; its HTTP form is `dp-c2mg5-c`'s.

### Implementation proposals (not approved)

- **How discovery problems are preserved** (*Agreed direction* 1). `discover_projects` could return the records beside the projects, sorted by path for deterministic output, and keep the warning lines. Their shape follows `dp-c2mg5-a`.
- **Attach the owning project in depend, not in `recurse`.** Whether a record falls inside a project is depend's notion (`owns_path`), and `recurse` knows nothing about projects.
- **Name the path in the starting directory's error,** as `find_project_root` already does for the upward search.
- **Log the language server's discovery failure,** so that it reaches the output channel as well as the pop-up, as *Agreed direction* 3's constraint asks. Whether the pop-up stays is `dp-c2mg5-d`'s.

### Deferred to other investigations

- **The shared outcome model (`dp-c2mg5-a`):** the representation of preserved discovery problems; the levels an outcome applies to (the run, a project) and the first open question; how discovery's records combine with the source tree's for a directory both walks met; how `lint`'s failure to analyse its directory is represented, and where a failure ends and a partial result begins (third open question).
- **Resolution (`dp-c2mg5-g`):** whether imports into a directory whose boundary is uncertain are unknown results, if the protection proposal goes ahead.
- **Presentation (`dp-c2mg5-c`, `dp-c2mg5-d`):** how each surface shows an incomplete discovery: `lint`'s message, a pop-up or the output channel, and the API's statuses and bodies, including the `404` and the `500` above. Also the exit code `1` for a project whose analysis fails, already deferred by the configuration investigation.
- **The language server's lifecycle (a separate investigation; no ticket yet):** rediscovering projects, recovering when a project is created after startup, restarts driven by the extension, and projects created or removed while the server runs, whose list is fixed at startup like the configuration ([`doc.design.md`, *lsp*](doc.design.md#lsp)). *Agreed direction* 3's constraint on keeping the discovery reason applies to it.
- **The single-document path (`dp-2rwdz`):** that the editor shows diagnostics for documents the whole-project path never analysed, such as those under an unreadable directory.
- **Richer `recurse` records:** the candidate above, within the wider `dp-c2mg5` audit.
