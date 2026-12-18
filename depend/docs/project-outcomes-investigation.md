# Project outcomes: stage investigations

*Working document · started 2026-12-15 · updated 2026-12-17 · the stage investigations are complete and the shared principles are agreed; the implementation plan is under review; resolution's open questions are left to its own point; the source tree's point (`dp-c2mg5-f`), discovery's (`dp-c2mg5-h`), the configuration's (`dp-c2mg5-b`), the project's composition (`dp-c2mg5-a`) and the API's outcomes (`dp-c2mg5-c`) are implemented, the others aren't*

Roadmap feature [`dp-c2mg5`](roadmap.md#1-consistent-project-outcomes-across-the-cli-the-lsp-and-the-api-dp-c2mg5) gives the CLI, the LSP and the API one meaning for the outcome of an analysis: a complete result, a partial one, or a failure. Instead of designing that model up front, each stage of the backend was investigated on its own: its natural failures, what can still be produced, whether recovering is meaningful and trustworthy, and what it should return to its caller. The principles that came out of those investigations are agreed, and recorded as **Planned** in [`doc.architecture.md`, *How analysis problems are kept*](doc.architecture.md#how-analysis-problems-are-kept).

This document holds two things. The [*Implementation plan*](#implementation-plan) comes first: the points the feature is built in, what each one follows and what it still has to settle. After it come the stage investigations whose points aren't all built, with the facts the points rely on. When a point is built, its lasting decisions move to [`doc.design.md`](doc.design.md) (behaviour), [`doc.architecture.md`](doc.architecture.md) (code organisation) or [`doc.config-server-api.md`](doc.config-server-api.md) (the HTTP contract), and its part of this document is removed. The document goes with the last point.

Statements are marked by kind:

- **Fact (code)**, **Fact (ran)** or **Fact (docs):** read in the source, observed by running the debug build or a probe program on a test project, or read in a document.
- **Limitation:** behaviour that is missing, inconsistent or potentially misleading. It describes today's behaviour; it doesn't say what should change.
- **Open question:** a decision this investigation needs and hasn't taken.
- **Agreed:** a behavioural direction that has been agreed. It isn't built, and its representation isn't decided.
- **Proposal:** a recommendation that hasn't been approved.
- **Candidate:** an approach under consideration that looks promising, but hasn't been approved.
- **Deferred:** a question left to another investigation, named by id.
- **Future:** a possible improvement outside the current work. It is recorded in [`future-ideas.md`](future-ideas.md), not here.

## Implementation plan

Each point below is a step of roadmap feature `dp-c2mg5`. The [roadmap](roadmap.md#1-consistent-project-outcomes-across-the-cli-the-lsp-and-the-api-dp-c2mg5) owns their order, status and dependencies. This section gives someone starting a point what they need without the conversations that produced it: the purpose, the scope, the decisions to follow, the questions still open, how to tell when it's done, and where the work probably lies. The facts each point relies on are in the stage investigations further down, which it links to.

To take a point: read its section, the stage investigation it links to, the shared principles in [`doc.architecture.md`, *How analysis problems are kept*](doc.architecture.md#how-analysis-problems-are-kept), and [`CLAUDE.md`](../CLAUDE.md). Write a plan for review, settle the point's open questions in that plan, and implement only once the plan is approved. Then complete the ticket: the decisions move to their authoritative documents, and the point's section here is removed.

### The order, and why

The work goes in five stages:

1. **Each stage keeps its problems.** The source tree, discovery and configuration record what they couldn't do, as data with a reason, instead of only logging it. All three are built ([`doc.architecture.md`, *The source tree's problems*](doc.architecture.md#the-source-trees-problems), [*How projects are discovered*](doc.architecture.md#how-projects-are-discovered) and [*The configuration's problems*](doc.architecture.md#the-configurations-problems)).
2. **The project keeps independent results.** `project/` composes the stages, so that one stage's failure no longer throws away another's result. Built ([`doc.architecture.md`, *How a project's results are composed*](doc.architecture.md#how-a-projects-results-are-composed)).
3. **The API reports `ok`, `partial` or `failed`,** and then returns the tree when the configuration can't be used. The first half is built ([`doc.config-server-api.md`, *Outcomes*](doc.config-server-api.md#outcomes)).
4. **The CLI and the language server make failures and incomplete results visible.**
5. **Resolution tells a missing target from an unknown one.** A decision point comes first, then its implementation.

Resolution comes last for a concrete reason. Today, an import into a directory that can't be searched is reported as a violation, so `lint` exits `1`, even though the reason it gives is wrong. Once such an import becomes an unknown result, it is no longer a violation. Unless the API, the CLI and the language server can already show unknown results by then, the import disappears from every surface, and `lint` exits `0` without a word.

| Point | Ticket | Depends on |
|---|---|---|
| [The tree when the configuration can't be used](#the-tree-when-the-configuration-cant-be-used-dp-c2mg5-e) | `dp-c2mg5-e` | none |
| [The CLI and the language server show failures and incomplete results](#the-cli-and-the-language-server-show-failures-and-incomplete-results-dp-c2mg5-d) | `dp-c2mg5-d` | none |
| [Decide how resolution tells missing from unknown](#decide-how-resolution-tells-missing-from-unknown-dp-c2mg5-g) | `dp-c2mg5-g` | none; can start at any time |
| [Resolution reports unknown targets](#resolution-reports-unknown-targets-dp-c2mg5-i) | `dp-c2mg5-i` | `dp-c2mg5-g`, `dp-c2mg5-d` |

### How the three levels apply to each stage

The shared principles describe three levels: success, warning and error. What they mean depends on the stage, and not every stage uses all three. This table collects what the stage investigations agreed. It keeps the findings of linting out entirely: violations, scope warnings and specifier warnings are what an analysis produces, not problems with it. An import whose target is known to be missing stays a violation.

| Stage | Error: no result | Warning: a result, with something to say | Not a problem at all |
|---|---|---|---|
| Discovery | The starting directory can't be listed | A directory or an entry below it couldn't be read, so a project may be missing from the list | Symlinks, excluded names, entries that are neither files nor directories |
| Source tree | The project root can't be listed | A file couldn't be read, or disappeared before it was read; a directory couldn't be listed; an entry's type couldn't be determined; an imported file was missed by the walk. Each makes the result partial | Symlinks the walk skips, excluded names, nested project roots, non-source files, sockets, FIFOs |
| Configuration | The file can't be read, parsed or accepted, or has an invalid pattern. The whole configuration is unusable; nothing of it is used | Empty namespace names, rules naming undeclared namespaces, dead copies, and patterns that can never match in the verified forms. The configuration is used as written | Declarations without patterns, and valid patterns that match no file |
| Resolution | Never: it handles one import at a time (**Fact (code)**) | A target that couldn't be established. Which failures these are is decided in `dp-c2mg5-g` | Imports that leave the project (scope warnings, which are findings), and the kinds of import depend ignores |
| Namespaces, rules, specifiers | None in practice: the configuration's patterns are checked when it is loaded, and an invalid glob was the only way to fail them (**Fact (code)**) | Only what they inherit from earlier stages | — |

### The tree when the configuration can't be used (`dp-c2mg5-e`)

- **Purpose:** a configuration failure hides the whole project in the workspace, although the tree doesn't depend on the configuration ([*The graph never sees configuration*](../CLAUDE.md#critical-reminders)).
- **Scope:** `/api/analysis` returns `partial` when the configuration fails. The response holds the parts that don't need the configuration, `null` for the parts that do, and the configuration's failure.
- **What it starts from:** the outcome semantics are specified and built ([`doc.config-server-api.md`, *Outcomes*](doc.config-server-api.md#outcomes)), and were shaped so that this point changes no type:
  - the stages' parts are reported whatever the outcome, and a `partial` response can already hold a failed `configuration` part, with `analysis: null`;
  - `PartialAnalysis` already types as `T | null` exactly the fields that come from the configuration: `fileMemberships`, `folderMemberships`, `violations`, `specifierWarnings` and `allowedPairs`. Memberships are lists beside the nodes, not fields on them, so that `null` can mean "unavailable" without colliding with "no namespace";
  - the contract already states the edge verdict only while `violations` is available;
  - `ProjectSnapshot::findings_outcome` judges the findings, which stay failed when the configuration fails. The tree's outcome is a second function beside it, not a new meaning for this one ([`doc.architecture.md`, *How a project's results are composed*](doc.architecture.md#how-a-projects-results-are-composed)). `scopeWarnings` come from the graph's `out_of_scope` today only through the later stages' findings; without a configuration they have to be taken from the graph.
- **Decisions already made (Agreed):**
  - the response never implies that there are no violations, or that every import is allowed;
  - which parts are available and which aren't is explicit.
- **Proposed:**
  - **Included:** nodes, edges, scope warnings, the source tree's problems, and the configuration's failure.
  - **`null`:** `fileMemberships`, `folderMemberships`, `violations`, `specifierWarnings` and `allowedPairs`.
  - **What changes in the contract:** which situations make `/api/analysis` `partial`, and the example. That an edge carries no verdict while violations are `null` is already stated.
- **Open:** the exact contents.
- **Completion criteria:**
  - a handler test covers each kind of configuration failure;
  - the contract is updated;
  - the frontend's `dp-yc58u-c` knows the result is available.
- **Likely files:** `api/get_analysis/get_analysis.rs` and `build_tree.rs`; [`doc.config-server-api.md`](doc.config-server-api.md).

### The CLI and the language server show failures and incomplete results (`dp-c2mg5-d`)

- **Purpose:**
  - **`lint` hides failures:**
    - a project's failure is only an error log line, which `RUST_LOG=off` hides, and its exit code is `1`, the same as for violations;
    - limitations are invisible;
    - `lint` of a directory below a directory it can't read exits `0` without a word.
  - **The language server shows some problems only in a pop-up, and others nowhere:**
    - its discovery failure is shown only in a pop-up;
    - its other problems never reach its output channel.
- **Scope:**
  - **The exit codes are investigated first.** Look at the current codes, how `lint` is used (CI and scripts) and the existing tests, then recommend a policy.
  - **`lint` shows what it hides today.**
    - It writes failures, problems and warnings where they can't be hidden.
    - It fails when its directory can't be analysed.
  - **The language server logs to its output channel:**
    - discovery's failure and problems;
    - each project's problems and warnings.
  - **Messages are worded in pairs** ([`CLAUDE.md`, *Extension boundary*](../CLAUDE.md#extension-boundary)).
  - **What it starts from:** each project's `ProjectReport` gives `lint` and the language server the configuration's warnings or failure, the source tree's problems or failure, and the findings, kept apart; `lint` already logs every failure. The outcome's meaning is decided in `project/` (`Outcome`, `Outcome::of_findings`); a report gets its outcome through the same rule as `ProjectSnapshot::findings_outcome`, and discovery's through `ProjectDiscovery::is_complete`. `owning_project` attributes a discovery problem to its project, as the API does. The terms are in [`doc.design.md`, *Terms on each surface*](doc.design.md#terms-on-each-surface). `retain_within` keeps, for `lint`'s directory, the findings below it, the source-tree problems at, below or above it, and every configuration problem and failure. Its known gap: an import into an unreadable sibling directory is a violation inside the directory, while the record explaining it is dropped; that is resolution's (`dp-c2mg5-i`). The model is in [`doc.architecture.md`, *How a project's results are composed*](doc.architecture.md#how-a-projects-results-are-composed).
  - **What this point doesn't redo:** the language server's report of a configuration failure in its output channel is built ([`doc.design.md`, *lsp*](doc.design.md#lsp)). This point covers the rest:
    - how `lint` presents every project failure, configuration failures included;
    - how both surfaces present the configuration's warnings, the stages' problems and incomplete results.
- **Decisions already made (Agreed):**
  - the CLI and the language server mean the same thing, even where they present it differently;
  - the language server reports problems in its output channel, not as editor diagnostics. That covers discovery's problems, limitations and warnings, and so unresolved or unknown imports never become a flood of editor diagnostics;
  - the CLI adds problems to its output, instead of only logging them;
  - presentation changes stay minimal, and focus on visibility;
  - `lint` fails when the directory it was asked for can't be analysed ([*Project discovery*, *Agreed direction* 2](#agreed-direction-2)). Its exit code follows the policy chosen here; under today's understanding it is `2`;
  - recovering or restarting never loses discovery's reason ([*Agreed direction* 3](#agreed-direction-2)).
- **Open:**
  - **The exit-code policy:** a failed project (`1` today), a partial result, and the agreed failure for an unanalysable directory.
  - **Which further cases make `lint`'s directory unanalysable,** as opposed to a partial result: an unreadable directory *inside* it, or elsewhere in the owner's tree (discovery's [open question 3](#open-questions-1)).
  - **Where the CLI writes problems,** and how they are summarised.
  - **Whether the pop-ups stay.**
- **Completion criteria:**
  - the policy is agreed and specified in [`doc.design.md`](doc.design.md) (*lint*, *Diagnostics Output*);
  - integration tests (`tests/lint_directory.rs`, `tests/diagnostics_output.rs`, `tests/lsp.rs`) cover each failure and limitation;
  - a failure stays visible with `RUST_LOG=off`;
  - the extension is rebuilt with `just build-vscode`.
- **Likely files:** `main.rs`, `cli/`, `lsp/initialize.rs`, `lsp/initialized.rs`, `lsp/did_open.rs` and `lsp/diagnostics.rs`; [`doc.design.md`](doc.design.md).

### Decide how resolution tells missing from unknown (`dp-c2mg5-g`)

- **Purpose:** every failed resolution is a violation today. The agreed direction needs evidence that a target is missing, and how to get that evidence, where unknown results are kept, and how they are classified are still open.
- **Scope:** a short decision point, not a new broad investigation. It builds on [*How `oxc_resolver` reports failure*](#how-oxc_resolver-reports-failure) and checks it against the resolver version in use. It then proposes:
  - how each resolver outcome is classified: resolved, known missing or unknown;
  - the evidence that makes a `NotFound` count as missing;
  - where unknown imports are kept, and which component owns them;
  - what debugging information they keep, and what reaches the CLI, the language server and the API;
  - whether the implementation is staged: resolver errors other than `NotFound` first, the evidence for `NotFound` second.
- **Decisions already made (Agreed),** from [*Dependency resolution*](#agreed-direction-1):
  - a violation needs sufficient evidence that the target is missing;
  - three results are distinguished;
  - an inaccessible or otherwise problematic filesystem never turns into a missing-dependency violation automatically;
  - useful information about unresolved imports is kept, for debugging and for the frontend;
  - other kinds of import (`#` specifiers, `tsconfig.json` aliases, absolute specifiers) are separate work: [`dp-3mfd8`](roadmap.md#5-which-specifiers-are-analysed-as-relative-imports-dp-3mfd8) and future features.
- **Proposed:**
  - a dedicated collection for unknown imports, kept apart from the edges as `out_of_scope` is. It is a promising direction, not a decision;
  - approach 4 of [*Approaches under consideration*](#approaches-under-consideration), still a candidate.
- **Open:** the [*Open questions*](#open-questions) of the resolution investigation, 1 to 8.
- **Completion criteria:**
  - each open question has an agreed answer, recorded as Planned in [`doc.design.md`, *Unresolved imports*](doc.design.md#unresolved-imports) and, where code organisation is concerned, in [`doc.architecture.md`, *Edges and resolution*](doc.architecture.md#edges-and-resolution);
  - the next point's scope is fixed.
- **Likely files:** `dependencies/resolve_dependencies.rs`, read rather than changed; a probe program outside the project if needed.

### Resolution reports unknown targets (`dp-c2mg5-i`)

- **Purpose:** to build what `dp-c2mg5-g` decides, so that an import is reported as a violation only when its target is known to be missing.
- **Scope:**
  - resolution classifies each outcome and keeps unknown imports as decided;
  - `project/` passes them on with the other problems;
  - the API presents them following its conventions, and the CLI and the output channel following theirs, without flooding the editor.
- **Decisions already made:** those of `dp-c2mg5-g`, and the reason this point comes last (see [*The order, and why*](#the-order-and-why)).
- **Open:** whatever `dp-c2mg5-g` leaves to the implementation.
- **Completion criteria:**
  - the cases in [*Missing targets, inaccessible targets and resolver errors*](#missing-targets-inaccessible-targets-and-resolver-errors) are tests on the whole-project and the single-document paths;
  - `./missing` is still a violation;
  - an inaccessible target, or a malformed `package.json`, gives an unknown result that is visible on every surface;
  - the specification and the API contract are updated.
- **Likely files:** `dependencies/resolve_dependencies.rs`, `dependencies/build_graph.rs` and `dependencies.rs`, `project/`, `api/get_analysis/`, `cli/` and `lsp/`.

### Deferred

These are outside the plan. Each is either another ticket or idea, or was judged not essential to a coherent result.

| Item | Why it is deferred |
|---|---|
| Parser errors ([`dp-8qgpe`](roadmap.md#7-parser-errors-and-recovered-syntax-dp-8qgpe)) | Its own investigation, not a prerequisite. If it decides that syntax errors are recorded, they join the source tree's problems |
| Protecting directories whose boundary is uncertain | A proposal of the discovery investigation, not approved. The records from the source-tree and discovery points are the input it would need |
| Richer records from `recurse` | A candidate. It changes a separate project, and depend can keep today's records |
| Finding one project without discovering everything; telling a missed project from an unknown id (discovery, open question 4) | Not needed to report outcomes correctly |
| Turning many limitations into a failure, such as a root `package.json` that makes every import unknown | No counting rule is agreed. Each part keeps its own outcome, so a rule can be added later |
| Grouping one cause across stages, such as an unreadable directory recorded by discovery, the walk and resolution | Presentation. Each stage records only its own consequence |
| Using discovery's records as evidence on the single-document path | An observation only. It belongs to `dp-c2mg5-g` if that point wants it, or to `dp-2rwdz` |
| The language server's lifecycle: rediscovery and restarts | A separate investigation, with no ticket yet |
| `dp-2rwdz`, `dp-tn3wv`, `dp-3mfd8`, and the idea about `oxc_resolver` and `package.json` | Already tickets or ideas of their own |
| Normalising whitespace in names; diagnostics inside `depend.json`; a sturdier `init`; reading files the walk missed | Candidates or future ideas |
| Scope warnings from `lint` when the configuration fails | Possible once the project keeps independent results, but it changes the CLI's output. The API gets them in the tree point |
| The frontend's presentation of outcomes (`dp-yc58u`) | Frontend work, which follows the API point |

## Reading the source tree (`dp-c2mg5-f`)

This stage finds a project's source files and reads them: the walk (`dependencies/gather_paths.rs`) and the reading of each source file (`dependencies/project_source.rs`). Together with resolution it builds the `DependencyGraph`. The investigation covered how files and directories that can't be read are represented, how they differ from files that were read and have no imports, what happens to imports into directories that couldn't be read, and what the graph should expose to later stages. The directions below are agreed and built. What they became, and the decisions that last, are in [`doc.architecture.md`, *The source tree's problems*](doc.architecture.md#the-source-trees-problems). This section stays while the resolution and discovery investigations rely on its facts.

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

1. **An unreadable project root is a failure of this stage.** A source tree can't be built without inspecting its root. It is kept in the project's results beside the configuration's ([`doc.architecture.md`, *How a project's results are composed*](doc.architecture.md#how-a-projects-results-are-composed)).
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
8. **A source file that can't be read stays a node,** so the graph invariant holds and the file is still classified by its path. Its problem is recorded, and the record, not an empty `ParsedFile`, is what marks it.
9. **A source file that disappears between the walk and the read keeps a reason of its own,** distinct from a file that exists but can't be read.
10. **Problems are recorded with explicit categories,** not as free text.
11. **Sockets, FIFOs and other entries that are neither files nor directories are intentional omissions,** like symlinks. They produce no record.
12. **A skipped symlink isn't a symlink problem.** The walk skipping a symlink is an intentional omission. A symlink problem met while resolving an actual import, such as a dangling link or a loop, belongs to resolution (`dp-c2mg5-g`).

### Deferred to other investigations

- **Resolution (`dp-c2mg5-g`):**
  - what an import into a directory that couldn't be inspected becomes, using the information this stage preserves;
  - how a missed target relates to resolution, including the `build_graph` behaviour of adding it as a node;
  - the single-document path, which never walks and so has no record of unreadable directories. Resolution considers it only where it bears on its own question; the path's wider differences are followed up in `dp-2rwdz`;
  - how the walk and resolution share the rules for which files are source files. Resolution recorded the facts, and the question is followed up in `dp-tn3wv`.
- **Parsing (`dp-8qgpe`):** syntax errors. Decoding as UTF-8 belongs to this stage; what the parser does with text that decoded successfully doesn't.
- **The shared principles:** these records are problems that make a result partial ([*How the three levels apply to each stage*](#how-the-three-levels-apply-to-each-stage)). The API presents them ([`doc.config-server-api.md`, *The stages' parts*](doc.config-server-api.md#the-stages-parts)), and the CLI and the language server will in `dp-c2mg5-d`. Giving entries a state of their own beyond this stage isn't part of the plan.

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
- **A target the walk missed** resolves successfully: the resolver reaches it by name, so it isn't a missing or an unknown target. That it wasn't analysed is what the source tree's agreed record of missed targets covers. **Fact (code, ran)** for the resolution; the record (`MissedByWalk`) is built.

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
3. **A genuine `NotFound` stays distinguishable from an unexpected resolver error** (agreed when the step was planned; see [roadmap, `dp-c2mg5-g`](roadmap.md#1h-decide-how-resolution-tells-a-missing-target-from-an-unknown-one-dp-c2mg5-g)). Because the resolver itself reports inaccessible targets as `NotFound` (see *How `oxc_resolver` reports failure*), its error alone can't carry this distinction.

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
- **Coupling:** none to `oxc_resolver`. It depends on the source tree's records, which are built (`DependencyGraph.problems`, [`doc.architecture.md`, *The source tree's problems*](doc.architecture.md#the-source-trees-problems)).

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
   - **One possibility:** keeping unknown imports out of `edges`, in a separate list, as `out_of_scope` already does on `DependencyGraph` and `FileGraph`. That leaves the downstream model unchanged, and `/api/analysis` would return fewer edges. **Proposal:** this dedicated collection is the promising direction, if it proves practical. It isn't decided. Its concern that unknown imports would be presented nowhere is met by the plan's order, which builds resolution only after the API, the CLI and the language server can show problems ([*The order, and why*](#the-order-and-why)).
   - **Another:** a third state on the edge itself, which changes every reader listed above and the contract's promises.

   Not decided: it is settled in `dp-c2mg5-g`, with what the collection keeps for debugging and for the frontend.
8. **Is a resolved path that is no longer a file an unknown result,** a record like the source tree's missed files, or does it stay dropped? **Fact (code):** depend's own check, `Path::is_file()`, returns `false` for any error, so it can't tell a deleted file from one that became inaccessible either.

### Findings followed up elsewhere

These are kept out of this investigation by agreement. Their facts stay in the sections above.

- **The single-document path's differences** from whole-project analysis: roadmap investigation [`dp-2rwdz`](roadmap.md#9-differences-between-whole-project-and-single-document-analysis-dp-2rwdz). Today's behaviour is acceptable for now, and redesigning it isn't committed to. Only its lack of the source tree's records bears on this investigation, through approach 1 and the first open question.
- **`oxc_resolver`'s behaviour around `package.json`,** and alternatives to the library: an idea, [`future-ideas.md`, *Exploring `oxc_resolver`'s behaviour, or alternatives to it*](future-ideas.md#smaller-ideas). It covers why the resolver reads `package.json` at all, including above the project root, and that an unreadable `package.json` silently changes a directory import's target, a case that never surfaces as an error. How a `Json` error is reported stays here (second limitation), and so does whether a `package.json` that can't be read makes a result unknown (fourth open question).
- **The two definitions of a source file** (`is_source_file` and `EXTENSIONS`), and whether discovery and resolution can disagree about a file, including on case-insensitive filesystems, which weren't tested: roadmap investigation [`dp-tn3wv`](roadmap.md#6-how-source-file-eligibility-is-defined-dp-tn3wv).
- **The gate's notion of a relative specifier,** which accepts `.hidden` and `..foo`, and the `#` and absolute specifiers it skips without the specification saying so: roadmap ticket [`dp-3mfd8`](roadmap.md#5-which-specifiers-are-analysed-as-relative-imports-dp-3mfd8).

### Deferred to other investigations

- **The shared principles:** an import with an unknown target is a problem that makes a result partial ([*How the three levels apply to each stage*](#how-the-three-levels-apply-to-each-stage)). Whether a document's analysis follows the same rules as a project's is part of `dp-c2mg5-g`'s decision.
- **Presentation:** how an import with an unknown target is shown in the API, the CLI and the editor is built in `dp-c2mg5-i`, following the API's [*Outcomes*](doc.config-server-api.md#outcomes) and the conventions of `dp-c2mg5-d`, and without a flood of editor diagnostics.
- **Parsing (`dp-8qgpe`):** which statements produce imports, including `import()` and `require()`.

## Project discovery (`dp-c2mg5-h`)

Discovery decides which projects exist below a starting directory and, for each one, the nested project roots that bound it and the project that contains it. It runs before any project is analysed, and every later stage takes its boundaries from it. The investigation covered how projects are found, what discovery leaves out on purpose, what happens when it can't read something, what it returns to the CLI, the language server and the API, and what information about an incomplete walk survives to them.

**Status: investigated; directions agreed on preserving discovery problems, on `lint` when its directory can't be analysed, on the language server finding no projects, and on entries that disappear during the walk. Protecting directories whose boundary is uncertain is a proposal, and the remaining questions are open. Preserving the problems is implemented (`dp-c2mg5-h`, [`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered)); no caller presents them yet.** The facts were established by reading `project/discover_projects.rs`, `project/find_project_root.rs`, the `recurse` library (`~/dev/rust-libs/recurse/src/lib.rs`), `main.rs`, `lsp/initialize.rs`, `lsp/did_open.rs` and `api/`, and by running the debug build on small test trees: `lint`, `init`, `config-server` with `curl`, and the language server driven over stdio by a script that sends `initialize`, `initialized` and `didOpen` and records the messages, diagnostics and log lines. Directories were made unreadable with three modes: `000` (neither listed nor searched), `311` (searched but not listed) and `644` (listed but not searched).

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
- `discover_projects` keeps that list as records in `ProjectDiscovery.problems`, sorted by path, and logs each at `warn` (`Failed to read <path> while discovering projects: <error>. A project inside it would not be found.`). Its callers use only the projects. Since `dp-c2mg5-h`; described in [`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered).
- The project roots are the parents of the `depend.json` files found, sorted and without duplicates. For each, `nested_roots` is every discovered root strictly below it (all depths, relative), and `parent` is the closest discovered root strictly above it. Both are computed from the list alone, so they are exactly as complete as the list.
- The error case is only the starting directory that couldn't be listed: a `DiscoveryRootUnreadable` that names it and keeps the `io::Error` as its source.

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
| The starting directory can't be listed (`311`) | the `io::Error` and the path | Discovery fails. `lint` from a subdirectory: `Application failed: could not list <root> to discover projects: Permission denied (os error 13)`, exit `2`. Language server: a pop-up `Depend discovery error: could not list <directory> to discover projects: …`, nothing logged; the server runs with no projects. API: the server starts (the upward search needs only search permission), then every `/api` request that discovers answers `500 {"error":"Permission denied (os error 13)"}`, without the path by design (the server's log has it), `/api/config` of the root project included, although its `depend.json` is readable |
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
| Starting directory unreadable | Exit `2`, naming the path (its own directory unreadable is checked first) | Pop-up naming the path; server keeps running with nothing; not logged | Server starts; every request that discovers is `500`, without the path, which only the log names |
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
| `discover_projects` | The sorted list, returned as `ProjectDiscovery.problems` | Nothing since `dp-c2mg5-h`, but no caller uses the records yet | Any caller telling a complete discovery from an incomplete one |
| Not computed anywhere | Which discovered project, if any, owns each unreadable path (`owns_path` could tell) | — | Telling which project's boundaries may be wrong, and whether a problem concerns a project or only the run |
| The starting directory's error | A `DiscoveryRootUnreadable`, boxed: the path and the `io::Error`, recoverable by downcasting | Each caller turns it into text: `Application failed: …`, `format!` into the pop-up, and the API's `discovery_failed`, which sends only the cause | Naming what couldn't be read |
| The API's lookup by id | Whether discovery was complete (if it were kept) | A missed project and an unknown id are the same `404` | Telling the client that a project may exist but couldn't be seen |

### Discovery problems and problems of later stages

The same unreadable directory can matter to several stages. What is discovery's own, and what isn't:

- **Discovery's own:** the list of projects, and the boundaries derived from it (`nested_roots`, `parent`). An unreadable directory is a discovery problem because a project inside it may be missing from that list.
- **The source tree's (`dp-c2mg5-f`):** the files inside an unreadable directory that belong to a discovered project. When a directory is inside a project, both walks meet it and both report it, each with its own consequence: missing projects, and missing files. The source tree's record of it is built ([`doc.architecture.md`, *The source tree's problems*](doc.architecture.md#the-source-trees-problems)).
- **Resolution's (`dp-c2mg5-g`):** what an import into an unreadable directory becomes.
- **Configuration's (`dp-c2mg5-b`, built: [`doc.architecture.md`, *The configuration's problems*](doc.architecture.md#the-configurations-problems)):** everything about a `depend.json` once it has been found.

**Where discovery reaches into later stages. Fact (ran).** A missed nested project is not only a missing entry in a list. The enclosing project's boundary is then wrong, and when resolution can still reach the missed project's files (the `311` case), the enclosing project analyses, classifies and reports them with its own configuration, in `lint`, in `/api/analysis`, in the editor and in `init`. When resolution can't reach them (`000`), imports into them become false violations, which is resolution's case.

**"It concerns the run, not one project."** The roadmap's ticket says that what discovery can't read concerns the run, because discovery finds the projects before any is analysed. **Fact (code, ran):** only partly. A path discovery couldn't read lies in at most one discovered project's subtree (by `owns_path`). For that project it can change the analysis, as above. A path outside every project, such as a directory beside the packages of a monorepo whose root has no `depend.json`, concerns only the run.

### Limitations

These describe today's behaviour. The *Agreed direction* below addresses some of them; the rest stay open.

1. **An incomplete discovery looks complete.** No caller can tell: `lint`'s exit code and output, `/api/projects`' `200`, and the language server's startup are the same as for a complete one. The only trace is a warning, hidden by default in the CLI and the API.
2. **A missed nested project changes the enclosing project's results:** files analysed with the wrong configuration, scope warnings turned into violations, and, in the editor, documents judged by the wrong project. `init` writes declarations for them.
3. **`lint` of a directory below an unreadable directory** reports nothing and exits `0`, although nothing in it was analysed. (Its own directory being unreadable is an error.)
4. **A failure of the starting directory doesn't name the path in the API's response.** This is by design, because responses never contain an absolute path; the server's log names it. `lint` and the language server name it since `dp-c2mg5-h`.
5. **The API's per-project endpoints depend on a discovery of the whole server's directory.** One unreadable starting directory makes every endpoint `500`, even for a project whose own files are readable. A missed project is `404 unknown project`.
6. **The language server says nothing when it finds no projects.** And when its starting directory can't be listed, the reason is shown only in a pop-up: it isn't logged, so it never reaches the output channel. **Fact (ran).**
7. **The records and their wording conflate cases:** an entry that couldn't be inspected is described as a directory with "a project inside it", including `depend.json` itself; an entry that vanished during the walk is reported as a failure to read; a listing that failed partway names only the directory.
8. **A directory inside a project is reported by both walks,** in two log lines with different wording.

### Agreed direction

1. **Discovery problems are preserved.** Built in `dp-c2mg5-h`: see [`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered).
2. **`lint` fails when the project it was asked for can't be established or analysed.** Reporting success is then misleading. Under the current understanding of the CLI's exit codes (`0` a successful analysis, `1` violations found, `2` the operation failed), this is exit `2`. Its representation, exit code and wording are `dp-c2mg5-d`'s. Facts that bear on it:
   - **The owner itself is reliable. Fact (code).** The upward search needs only search permission, which the argument parser's `canonicalize` has already shown for every directory above `lint`'s; any other error already fails with exit `2`.
   - **What fails today is analysing the directory. Fact (ran).** In `lint t5/gate/b`, the owner `t5` is established, but its walk can't list `gate`, so nothing in `b` is analysed, and a project nested in `b` can't be found. This is the case that exits `0` today and that the direction covers.
   - **The starting directory of discovery** (the owner's root) and `lint`'s own directory are already exit `2` today.
   - **The specification says otherwise today.** [`doc.design.md`, *lint*](doc.design.md#lint) and [`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered) say a directory `lint` can't read between the owner and its directory is only a warning. Both change when this direction is specified.
   - **A project whose analysis fails exits `1` today** ([`doc.design.md`, *lint*](doc.design.md#lint)), the same as violations, which doesn't fit the exit-code understanding above. That is already deferred to `dp-c2mg5-d` (see *How `depend.json` is loaded and interpreted*, *Deferred*).

   Which further cases count as "can't be analysed", as opposed to a partial result, is an open question (see below).
3. **Finding no projects is a meaningful state for the language server, not necessarily a failure.** The possibility of a running server that recovers when a project is created later is kept open. How it would recover (rediscovery, restarts driven by the extension, its lifecycle in general) belongs to a separate investigation, not to this one (see *Deferred*). **One constraint applies to any such work:** recovering or restarting must not silently lose the original reason discovery gave. The output channel keeps the useful error information.
4. **An entry that disappears during the walk stays a discovery problem.** Built in `dp-c2mg5-h`: the record keeps its `NotFound` ([`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered)).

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

1. **Is an incomplete discovery a problem of the run, of the project that owns the unreadable path, or both?** The facts in *"It concerns the run, not one project"* suggest both, depending on where the path lies. The answer decides to whom a preserved record is attributed. Answered for the API by `dp-c2mg5-c`: both, by where the path lies. `GET /api/projects` names the project that owns each path (`owning_project`), or none when the path concerns only the run, and the per-project responses don't repeat discovery's problems. Still open for `dp-c2mg5-d`.
2. **Should directories whose boundary is uncertain be protected from later analysis,** and if so, how? See the proposal above.
3. **Which cases make `lint`'s requested directory "not analysable",** and so exit `2` under *Agreed direction* 2, rather than a partial result? An unreadable directory between the owner and `lint`'s directory means nothing in it was analysed. Open: an unreadable directory *inside* `lint`'s directory, or elsewhere in the owner's tree, where some of the requested results were produced. Where the line falls between a failure and a partial result is for `dp-c2mg5-d`.
4. **Should the API's per-project lookup depend on discovering the whole server's directory,** and should a lookup during an incomplete discovery be distinguishable from an unknown id? The behaviour is this question. `dp-c2mg5-c` left the HTTP form as it was: a missed project is a `404`, like an unknown id, while `GET /api/projects` reports the incomplete discovery as `partial`.

### Implementation proposals (not approved)

- **Attach the owning project in depend, not in `recurse`,** if open question 1 calls for it. Whether a record falls inside a project is depend's notion (`owns_path`), and `recurse` knows nothing about projects.
- **Log the language server's discovery failure,** so that it reaches the output channel as well as the pop-up, as *Agreed direction* 3's constraint asks. Whether the pop-up stays is `dp-c2mg5-d`'s.

### Deferred to other investigations

- **The plan's later points:**
  - the representation of preserved discovery problems is built ([`doc.architecture.md`, *How projects are discovered*](doc.architecture.md#how-projects-are-discovered)); the first open question is answered for the API and goes to `dp-c2mg5-d` for the CLI and the language server;
  - `lint`'s failure to analyse its directory, and where a failure ends and a partial result begins (the third open question): `dp-c2mg5-d`;
  - how discovery's records combine with the source tree's, for a directory both walks met: each stage keeps only its own consequence. Grouping them is deferred (see [*Deferred*](#deferred)).
- **Resolution (`dp-c2mg5-g`):** whether imports into a directory whose boundary is uncertain are unknown results, if the protection proposal goes ahead.
- **Presentation:** how each surface shows an incomplete discovery. The API's is built (`GET /api/projects` is `partial`, [`doc.config-server-api.md`](doc.config-server-api.md#get-apiprojects-which-projects-exist)); the `404` for a missed project stays deferred (fourth open question). `lint`'s message, the pop-up and the output channel are `dp-c2mg5-d`'s, and so is the exit code `1` for a project whose analysis fails.
- **The language server's lifecycle (a separate investigation; no ticket yet):** rediscovering projects, recovering when a project is created after startup, restarts driven by the extension, and projects created or removed while the server runs, whose list is fixed at startup like the configuration ([`doc.design.md`, *lsp*](doc.design.md#lsp)). *Agreed direction* 3's constraint on keeping the discovery reason applies to it.
- **The single-document path (`dp-2rwdz`):** that the editor shows diagnostics for documents the whole-project path never analysed, such as those under an unreadable directory.
- **Richer `recurse` records:** the candidate above, within the wider `dp-c2mg5` audit.
