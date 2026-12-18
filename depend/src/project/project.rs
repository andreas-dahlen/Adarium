mod discover_projects;
mod find_project_root;
mod init_project;
mod load_project_config;

pub use discover_projects::{
    DiscoveredProject, DiscoveryProblem, DiscoveryRootUnreadable, discover_projects, excludes_path,
    owning_project, owns_path,
};
pub use find_project_root::find_project_root;
pub use init_project::{InitOutcome, init_project};
pub use load_project_config::{ConfigFailure, ConfigWarning, ProjectConfig, load_project_config};

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

use rayon::prelude::*;

use crate::{
    config::{DependConfig, NamespaceDeclaration},
    dependencies::{
        DependencyGraph, OutOfScopeImport, SourceTreeProblem, create_dependency_graph,
        create_file_graph,
    },
    namespaces::{self, NamespaceMembership, resolve_file_namespaces, resolve_namespaces},
    specifiers::{SpecifierWarning, evaluate_specifier_policy},
    violations::{AllowedPair, Violation, allowed_pairs, find_violations},
};

/// Whether a result is complete, partial or failed: the one backend meaning
/// of an outcome, for every entry point (`docs/doc.architecture.md`, *How a
/// project's results are composed*). Findings never decide it: an analysis
/// with violations can be complete, and one without any can be partial.
/// Configuration warnings don't decide it either, because the configuration
/// is used exactly as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Every part of the result was produced, and nothing was skipped.
    Complete,
    /// A result was produced, but part of the input couldn't be processed,
    /// so it may be incomplete.
    Partial,
    /// The result couldn't be produced.
    Failed,
}

impl Outcome {
    /// The outcome of a project's findings: failed when the configuration,
    /// the source tree or the later stages failed, since the findings need
    /// all three; partial when the source tree has problems; otherwise
    /// complete. `ProjectSnapshot::findings_outcome` applies it; a report on
    /// the same parts must apply the same rule.
    fn of_findings(failed: bool, source_tree_has_problems: bool) -> Outcome {
        if failed {
            Outcome::Failed
        } else if source_tree_has_problems {
            Outcome::Partial
        } else {
            Outcome::Complete
        }
    }
}

/// Everything one analysis reports. Only `violations` are rule violations;
/// the warnings never affect the outcome of a rule check.
#[derive(Default)]
pub struct ProjectAnalysis {
    pub violations: Vec<Violation>,
    pub scope_warnings: Vec<OutOfScopeImport>,
    pub specifier_warnings: Vec<SpecifierWarning>,
}

impl ProjectAnalysis {
    /// Moves everything `other` reports to the end of this analysis, keeping
    /// the order within each list.
    pub fn append(&mut self, other: &mut ProjectAnalysis) {
        self.violations.append(&mut other.violations);
        self.scope_warnings.append(&mut other.scope_warnings);
        self.specifier_warnings
            .append(&mut other.specifier_warnings);
    }

    /// Keeps only what is reported from files at or below the absolute
    /// `directory`, keeping the order within each list. `project_root` is the
    /// root of the project this analysis belongs to: every finding's `source`
    /// is relative to it. Paths are compared by whole components, so `src-old`
    /// is not below `src`.
    ///
    /// The findings kept are unchanged: this only chooses which to report.
    pub fn retain_within(&mut self, project_root: &Path, directory: &Path) {
        let within = |source: &Path| project_root.join(source).starts_with(directory);

        self.violations
            .retain(|violation| within(&violation.source));
        self.scope_warnings
            .retain(|warning| within(&warning.source));
        self.specifier_warnings
            .retain(|warning| within(&warning.source));
    }
}

/// What is reported about one project: its findings, its problems and its
/// failures, each kept apart, without the graph. For callers that report on
/// projects, the CLI and the language server. Built from a
/// `ProjectSnapshot`, or by `analyze_loaded_projects`.
///
/// The configuration's warnings and failures belong to the whole project.
/// Source-tree problems and findings have paths relative to the project's
/// root. The report doesn't name its project: callers pair it with its
/// project by position (see `analyze_projects`).
pub struct ProjectReport {
    /// The configuration's warnings, or why it can't be used.
    pub config: Result<Vec<ConfigWarning>, ConfigFailure>,
    /// What the source tree couldn't process, or why the project root
    /// couldn't be listed.
    pub source_tree: io::Result<Vec<SourceTreeProblem>>,
    /// The findings. `None` when the configuration or the source tree failed,
    /// so they couldn't be produced: never an empty analysis standing in for
    /// one. An error when the later stages themselves failed.
    pub findings: Option<Result<ProjectAnalysis, Box<dyn std::error::Error + Send + Sync>>>,
}

impl ProjectReport {
    /// Every failure, in the order the work runs: the configuration, the
    /// source tree, then the later stages.
    pub fn failures(&self) -> impl Iterator<Item = &(dyn std::error::Error + 'static)> {
        let config = self
            .config
            .as_ref()
            .err()
            .map(|failure| failure as &(dyn std::error::Error + 'static));
        let source_tree = self
            .source_tree
            .as_ref()
            .err()
            .map(|error| error as &(dyn std::error::Error + 'static));
        let later = match &self.findings {
            Some(Err(error)) => Some(error.as_ref() as &(dyn std::error::Error + 'static)),
            _ => None,
        };

        config.into_iter().chain(source_tree).chain(later)
    }

    /// Keeps what belongs to an analysis of the absolute `directory` within
    /// the project at `project_root`:
    /// - findings of files at or below `directory`
    ///   (`ProjectAnalysis::retain_within`);
    /// - source-tree problems that could affect its completeness: those at or
    ///   below it, and those at one of its ancestors, whose listing or
    ///   inspection failed above it. Problems beside it are dropped;
    /// - the configuration's warnings and every failure, which belong to the
    ///   whole project, unchanged.
    ///
    /// Paths are compared by whole components. Both paths must be canonical,
    /// as the CLI's directory and discovered roots are: problem paths are the
    /// walk's, relative to a canonical root.
    pub fn retain_within(&mut self, project_root: &Path, directory: &Path) {
        if let Some(Ok(findings)) = &mut self.findings {
            findings.retain_within(project_root, directory);
        }

        if let Ok(problems) = &mut self.source_tree {
            problems.retain(|problem| {
                let path = project_root.join(&problem.path);
                path.starts_with(directory) || directory.starts_with(&path)
            });
        }
    }
}

impl From<ProjectSnapshot> for ProjectReport {
    /// Keeps what is reported and drops the graph and the configuration.
    fn from(snapshot: ProjectSnapshot) -> Self {
        ProjectReport {
            config: snapshot.config.map(|config| config.warnings),
            source_tree: snapshot.graph.map(|graph| graph.problems),
            findings: snapshot
                .analysis
                .map(|analysis| analysis.map(|analysis| analysis.findings)),
        }
    }
}

/// Analyses the project at `root` and reports on it. `nested_roots` are roots
/// of projects nested inside `root`, relative to it. Each nested project owns
/// its subtree, so it is not analysed here.
pub fn analyze_project(
    root: &Path,
    exclusions: &[String],
    nested_roots: &[PathBuf],
) -> ProjectReport {
    analyze_project_snapshot(root, exclusions, nested_roots).into()
}

/// Analyses each `(root, nested_roots)` project with `analyze_project`, which
/// loads its `depend.json`: one directly, several in parallel. The CLI goes
/// through here; the LSP's startup analysis goes through
/// `analyze_loaded_projects`, which runs the same stages.
///
/// The reports are in input order: the report at index `i` is the project at
/// index `i`'s. Callers attribute reports to projects by this alone, so this
/// function must never filter, sort or deduplicate them.
pub fn analyze_projects(
    projects: &[(PathBuf, Vec<PathBuf>)],
    exclusions: &[String],
) -> Vec<ProjectReport> {
    analyze_in_parallel(projects, |(root, nested_roots)| {
        log::debug!("Analyzing project: {:?}", root);
        analyze_project(root, exclusions, nested_roots)
    })
}

/// Like `analyze_projects`, for `(root, nested_roots, config)` projects whose
/// configuration is already loaded, so `depend.json` is not read again. The
/// LSP's startup analysis goes through here with the configuration it loaded
/// at initialisation, the one its document analyses use. The reports are in
/// input order, as `analyze_projects`'s are.
pub fn analyze_loaded_projects(
    projects: &[(&Path, &[PathBuf], &ProjectConfig)],
    exclusions: &[String],
) -> Vec<ProjectReport> {
    analyze_in_parallel(projects, |&(root, nested_roots, config)| {
        log::debug!("Analyzing project: {:?}", root);
        let graph = create_dependency_graph(root, exclusions, nested_roots);
        let findings = analyze_both(&graph, Some(&config.config))
            .map(|analysis| analysis.map(|analysis| analysis.findings));

        ProjectReport {
            config: Ok(config.warnings.clone()),
            source_tree: graph.map(|graph| graph.problems),
            findings,
        }
    })
}

/// Runs `analyze` on each project: one directly, several in parallel. The
/// reports are in input order (rayon's `collect` into a `Vec` keeps each
/// item at its input index), which is what attributes each to its project.
fn analyze_in_parallel<T: Sync>(
    projects: &[T],
    analyze: impl Fn(&T) -> ProjectReport + Sync + Send,
) -> Vec<ProjectReport> {
    if projects.len() == 1 {
        vec![analyze(&projects[0])]
    } else {
        projects.par_iter().map(analyze).collect()
    }
}

/// Analyses one document from its in-memory `source`, with the same
/// `exclusions` and `nested_roots` as `analyze_project`. An excluded document
/// gets an empty analysis.
pub fn analyze_document(
    root: &Path,
    relative_path: &Path,
    source: &str,
    config: &DependConfig,
    exclusions: &[String],
    nested_roots: &[PathBuf],
) -> Result<ProjectAnalysis, Box<dyn std::error::Error + Send + Sync>> {
    let file_graph = create_file_graph(root, relative_path, source, exclusions, nested_roots)?;

    let namespaces = resolve_file_namespaces(&config.folders, &config.files, &file_graph)?;

    let violations = find_violations(&config.rules, &namespaces.namespace_edges);

    let specifier_warnings = evaluate_specifier_policy(config.specifier_policy, &file_graph.edges);

    Ok(ProjectAnalysis {
        violations,
        scope_warnings: file_graph.out_of_scope,
        specifier_warnings,
    })
}

/// Everything one analysis of a project produced and was computed from: the
/// configuration as loaded and checked, the graph, and what the later stages
/// derived from them. For callers that present the project itself (the
/// config server's tree); callers that only report on it keep a
/// `ProjectReport` instead.
///
/// The configuration and the graph are produced independently, so either
/// survives the other's failure. Everything taken from `depend.json` comes
/// from the one load in `config`, so it all describes one version of the
/// file, and a caller never has to read it again.
pub struct ProjectSnapshot {
    /// The checked configuration and its warnings, or why it can't be used.
    pub config: Result<ProjectConfig, ConfigFailure>,
    /// What the `rules` allow (`violations::allowed_pairs`, the definition
    /// the violations were evaluated with), whether or not any import or file
    /// uses them. `None` exactly when `config` failed.
    pub allowed_pairs: Option<Vec<AllowedPair>>,
    /// The source tree with its problems, or why the project root couldn't
    /// be listed.
    pub graph: io::Result<DependencyGraph>,
    /// The later stages. `None` unless `config` and `graph` both succeeded;
    /// an error when the later stages themselves failed.
    pub analysis: Option<Result<GraphAnalysis, Box<dyn std::error::Error + Send + Sync>>>,
}

impl ProjectSnapshot {
    /// The outcome of this analysis's findings (`Outcome::of_findings`).
    /// It judges the findings, which need every part, not other results
    /// built from fewer of them, such as a tree, which needs only the graph.
    pub fn findings_outcome(&self) -> Outcome {
        let failed =
            self.config.is_err() || self.graph.is_err() || !matches!(self.analysis, Some(Ok(_)));
        let has_problems = self
            .graph
            .as_ref()
            .is_ok_and(|graph| !graph.problems.is_empty());

        Outcome::of_findings(failed, has_problems)
    }
}

/// What the namespace, rule and specifier stages derive from a graph and a
/// configuration.
pub struct GraphAnalysis {
    pub findings: ProjectAnalysis,
    /// Every file that has a namespace. Files without one are absent.
    pub memberships: HashMap<PathBuf, NamespaceMembership>,
}

/// The whole-project analysis behind `analyze_project`, keeping everything
/// it was computed from. The configuration is loaded and checked first, then
/// the source tree is walked whatever the configuration's result, and the
/// later stages run only when both succeeded.
///
/// `root` must be canonical, as the roots discovery and `find_project_root`
/// return are: resolution compares real paths with it, and callers compare
/// the problems' paths below it with canonical directories.
pub fn analyze_project_snapshot(
    root: &Path,
    exclusions: &[String],
    nested_roots: &[PathBuf],
) -> ProjectSnapshot {
    let config = load_project_config(root);
    let graph = create_dependency_graph(root, exclusions, nested_roots);

    let loaded = config.as_ref().ok().map(|loaded| &loaded.config);
    let allowed_pairs = loaded.map(|config| allowed_pairs(&config.rules));
    let analysis = analyze_both(&graph, loaded);

    ProjectSnapshot {
        config,
        allowed_pairs,
        graph,
        analysis,
    }
}

/// The later stages, when both of their prerequisites are available: the one
/// place that decides that nothing is derived from a failed stage.
fn analyze_both(
    graph: &io::Result<DependencyGraph>,
    config: Option<&DependConfig>,
) -> Option<Result<GraphAnalysis, Box<dyn std::error::Error + Send + Sync>>> {
    match (graph, config) {
        (Ok(graph), Some(config)) => Some(analyze_graph(graph, config)),
        _ => None,
    }
}

/// The namespace, rule and specifier stages over a whole project's graph,
/// with the file memberships they were computed from. Every whole-project
/// analysis runs them through here, whoever loaded `config`. With a checked
/// configuration they fail only if a declaration's patterns are too large to
/// compile together.
fn analyze_graph(
    graph: &DependencyGraph,
    config: &DependConfig,
) -> Result<GraphAnalysis, Box<dyn std::error::Error + Send + Sync>> {
    let namespaces = resolve_namespaces(&config.folders, &config.files, graph)?;

    let specifier_warnings = evaluate_specifier_policy(config.specifier_policy, &graph.edges);

    let findings = ProjectAnalysis {
        violations: find_violations(&config.rules, &namespaces.namespace_edges),
        scope_warnings: graph.out_of_scope.clone(),
        specifier_warnings,
    };

    Ok(GraphAnalysis {
        findings,
        memberships: namespaces.memberships,
    })
}

/// The folder namespace of each of `directories` (relative to the project
/// root), from `folder_patterns`: the `folders` of `ProjectSnapshot.config`.
/// Presentation data for callers that show directories: it is not part of
/// any analysis, and a directory's namespace says nothing about its files.
/// Directories without one are absent.
pub fn resolve_folder_memberships(
    folder_patterns: &[NamespaceDeclaration],
    directories: &[&Path],
) -> Result<HashMap<PathBuf, String>, Box<dyn std::error::Error + Send + Sync>> {
    Ok(namespaces::resolve_folder_memberships(
        folder_patterns,
        directories,
    )?)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A project without rules whose `src/<name>.ts` has one import, so it
    /// reports exactly one violation, from that file.
    fn write_project(root: &Path, name: &str) {
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("depend.json"), "{}").unwrap();
        fs::write(
            root.join(format!("src/{name}.ts")),
            "import { t } from './t';\n",
        )
        .unwrap();
        fs::write(root.join("src/t.ts"), "").unwrap();
    }

    /// The findings of a report whose stages all succeeded.
    fn findings(report: &ProjectReport) -> &ProjectAnalysis {
        report.findings.as_ref().unwrap().as_ref().unwrap()
    }

    fn into_findings(report: ProjectReport) -> ProjectAnalysis {
        report.findings.unwrap().unwrap()
    }

    fn violation_sources(analysis: &ProjectAnalysis) -> Vec<PathBuf> {
        analysis
            .violations
            .iter()
            .map(|violation| violation.source.clone())
            .collect()
    }

    #[test]
    fn analyzes_a_single_project() {
        let temp = tempfile::tempdir().unwrap();
        write_project(temp.path(), "only");

        let results = analyze_projects(&[(temp.path().to_path_buf(), Vec::new())], &[]);

        assert_eq!(results.len(), 1);
        assert_eq!(
            violation_sources(findings(&results[0])),
            [PathBuf::from("src/only.ts")]
        );
    }

    /// Projects run in parallel, but each report stays at its project's
    /// index, which is what attributes it to its project, and a failing
    /// project fails only its own slot.
    #[test]
    fn results_are_in_input_order_and_failures_stay_in_their_slot() {
        let temp = tempfile::tempdir().unwrap();
        let roots = ["zero", "one", "two"].map(|name| temp.path().join(name));
        write_project(&roots[0], "zero");
        write_project(&roots[1], "one");
        write_project(&roots[2], "two");
        fs::write(roots[1].join("depend.json"), "not json").unwrap();

        let projects: Vec<_> = roots
            .iter()
            .map(|root| (root.clone(), Vec::new()))
            .collect();
        let results = analyze_projects(&projects, &[]);

        assert_eq!(results.len(), 3);
        assert_eq!(
            violation_sources(findings(&results[0])),
            [PathBuf::from("src/zero.ts")]
        );
        assert!(results[1].config.is_err());
        assert!(results[1].findings.is_none());
        assert_eq!(
            violation_sources(findings(&results[2])),
            [PathBuf::from("src/two.ts")]
        );
    }

    /// A configuration as the language server holds it, without the checks:
    /// so it can be one that only the later stages reject.
    fn parse_config(json: &str) -> ProjectConfig {
        ProjectConfig {
            config: serde_json::from_str(json).unwrap(),
            warnings: Vec::new(),
        }
    }

    /// The configuration passed in is the one used: the project's own
    /// `depend.json` is never read, so an unparseable file doesn't matter.
    #[test]
    fn loaded_projects_use_the_given_config_not_the_file() {
        let temp = tempfile::tempdir().unwrap();
        write_project(temp.path(), "only");
        fs::write(temp.path().join("depend.json"), "not json").unwrap();
        let config = parse_config("{}");

        let results = analyze_loaded_projects(&[(temp.path(), &[], &config)], &[]);

        assert_eq!(results.len(), 1);
        assert_eq!(
            violation_sources(findings(&results[0])),
            [PathBuf::from("src/only.ts")]
        );
    }

    /// As with `analyze_projects`: reports stay at their project's index. An
    /// unchecked configuration with an invalid glob fails the later stages,
    /// and that failure is kept in its own place, in its own slot.
    #[test]
    fn loaded_results_are_in_input_order_and_failures_stay_in_their_slot() {
        let temp = tempfile::tempdir().unwrap();
        let roots = ["zero", "one", "two"].map(|name| temp.path().join(name));
        write_project(&roots[0], "zero");
        write_project(&roots[1], "one");
        write_project(&roots[2], "two");
        let valid = parse_config("{}");
        let invalid =
            parse_config(r#"{ "folders": [{ "namespace": "app", "patterns": ["src/["] }] }"#);

        let projects = [
            (roots[0].as_path(), &[][..], &valid),
            (roots[1].as_path(), &[][..], &invalid),
            (roots[2].as_path(), &[][..], &valid),
        ];
        let results = analyze_loaded_projects(&projects, &[]);

        assert_eq!(results.len(), 3);
        assert_eq!(
            violation_sources(findings(&results[0])),
            [PathBuf::from("src/zero.ts")]
        );
        assert!(results[1].config.is_ok());
        assert!(results[1].source_tree.is_ok());
        assert!(matches!(results[1].findings, Some(Err(_))));
        assert_eq!(results[1].failures().count(), 1);
        assert_eq!(
            violation_sources(findings(&results[2])),
            [PathBuf::from("src/two.ts")]
        );
    }

    #[test]
    fn append_keeps_the_order_within_each_list() {
        let temp = tempfile::tempdir().unwrap();
        let roots = ["a", "b"].map(|name| temp.path().join(name));
        write_project(&roots[0], "a");
        write_project(&roots[1], "b");

        let mut analysis = into_findings(analyze_project(&roots[0], &[], &[]));
        let mut other = into_findings(analyze_project(&roots[1], &[], &[]));
        analysis.append(&mut other);

        assert_eq!(
            violation_sources(&analysis),
            [PathBuf::from("src/a.ts"), PathBuf::from("src/b.ts")]
        );
        assert!(other.violations.is_empty());
    }

    /// Each of `files` reports one violation and one specifier warning (an
    /// inferred extension under the `source` policy), and one scope warning
    /// (an import leaving the project).
    fn analyze_files_with_every_finding(root: &Path, files: &[&str]) -> ProjectAnalysis {
        fs::write(
            root.join("depend.json"),
            r#"{ "specifierPolicy": "source" }"#,
        )
        .unwrap();
        for file in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(
                &path,
                "import { t } from './t';\nimport { o } from '../../../outside';\n",
            )
            .unwrap();
            fs::write(path.with_file_name("t.ts"), "").unwrap();
        }
        into_findings(analyze_project(root, &[], &[]))
    }

    fn sources(analysis: &ProjectAnalysis) -> [Vec<PathBuf>; 3] {
        [
            violation_sources(analysis),
            analysis
                .scope_warnings
                .iter()
                .map(|warning| warning.source.clone())
                .collect(),
            analysis
                .specifier_warnings
                .iter()
                .map(|warning| warning.source.clone())
                .collect(),
        ]
    }

    #[test]
    fn retain_within_keeps_only_findings_below_the_directory_in_order() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut analysis = analyze_files_with_every_finding(
            root,
            &["lib/c.ts", "src/a.ts", "src/z.ts", "src-old/b.ts"],
        );

        analysis.retain_within(root, &root.join("src"));

        let expected = vec![PathBuf::from("src/a.ts"), PathBuf::from("src/z.ts")];
        assert_eq!(
            sources(&analysis),
            [expected.clone(), expected.clone(), expected]
        );
    }

    #[test]
    fn retain_within_the_project_root_keeps_everything() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut analysis = analyze_files_with_every_finding(root, &["lib/c.ts", "src/a.ts"]);
        let before = sources(&analysis);

        analysis.retain_within(root, root);

        assert_eq!(sources(&analysis), before);
        assert_eq!(before[0].len(), 2);
    }

    /// A project nested below the directory has every file below it.
    #[test]
    fn retain_within_keeps_everything_of_a_project_below_the_directory() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("src/feature");
        fs::create_dir_all(&project).unwrap();
        let mut analysis = analyze_files_with_every_finding(&project, &["lib/c.ts", "f.ts"]);
        let before = sources(&analysis);

        analysis.retain_within(&project, &temp.path().join("src"));

        assert_eq!(sources(&analysis), before);
        assert_eq!(before[0].len(), 2);
    }

    #[cfg(unix)]
    fn set_mode(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    /// Makes `root` searchable but not listable, so its `depend.json` can
    /// still be read by name but the walk can't list it. False, with `root`
    /// restored, where permissions don't prevent listing (running as root).
    #[cfg(unix)]
    fn make_unlistable(root: &Path) -> bool {
        set_mode(root, 0o311);
        if fs::read_dir(root).is_ok() {
            set_mode(root, 0o755);
            eprintln!("skipped: permissions don't prevent listing here (running as root?)");
            return false;
        }
        true
    }

    /// Any failure fails the findings; otherwise source-tree problems make
    /// them partial.
    #[test]
    fn the_findings_outcome_rule() {
        assert_eq!(Outcome::of_findings(false, false), Outcome::Complete);
        assert_eq!(Outcome::of_findings(false, true), Outcome::Partial);
        assert_eq!(Outcome::of_findings(true, false), Outcome::Failed);
        assert_eq!(Outcome::of_findings(true, true), Outcome::Failed);
    }

    /// Configuration warnings and violations never decide the outcome; a
    /// source-tree problem makes it partial; a failed stage fails it.
    #[test]
    fn a_snapshot_has_the_outcome_of_its_parts() {
        let outcome = |config: &str, extra_file: Option<&[u8]>| {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path();
            write_project(root, "main");
            fs::write(root.join("depend.json"), config).unwrap();
            if let Some(contents) = extra_file {
                fs::write(root.join("src/extra.ts"), contents).unwrap();
            }
            analyze_project_snapshot(root, &[], &[]).findings_outcome()
        };
        let with_warnings = r#"{ "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }] }"#;

        // `main.ts` imports `t.ts` without namespaces: a violation.
        assert_eq!(outcome("{}", None), Outcome::Complete);
        assert_eq!(outcome(with_warnings, None), Outcome::Complete);
        assert_eq!(outcome("{}", Some(b"\xff")), Outcome::Partial);
        assert_eq!(outcome("not json", None), Outcome::Failed);
        assert_eq!(outcome("not json", Some(b"\xff")), Outcome::Failed);
    }

    #[test]
    fn a_configuration_failure_keeps_the_graph() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_project(root, "main");
        fs::write(root.join("depend.json"), "not json").unwrap();

        let snapshot = analyze_project_snapshot(root, &[], &[]);

        assert!(snapshot.config.is_err());
        let graph = snapshot.graph.as_ref().unwrap();
        assert_eq!(
            graph.nodes,
            [PathBuf::from("src/main.ts"), PathBuf::from("src/t.ts")]
        );
        assert_eq!(graph.edges.len(), 1);
        assert!(snapshot.allowed_pairs.is_none());
        assert!(snapshot.analysis.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_root_failure_keeps_the_configuration() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_project(root, "main");
        // `app` is declared nowhere: two warnings, and one allowed pair.
        fs::write(
            root.join("depend.json"),
            r#"{ "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }] }"#,
        )
        .unwrap();
        if !make_unlistable(root) {
            return;
        }

        let snapshot = analyze_project_snapshot(root, &[], &[]);
        set_mode(root, 0o755);

        assert_eq!(
            snapshot.graph.as_ref().unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        assert_eq!(snapshot.config.as_ref().unwrap().warnings.len(), 2);
        assert_eq!(snapshot.allowed_pairs.as_ref().map(Vec::len), Some(1));
        assert!(snapshot.analysis.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn both_failures_are_kept_configuration_first() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_project(root, "main");
        fs::write(root.join("depend.json"), "not json").unwrap();
        if !make_unlistable(root) {
            return;
        }

        let report = analyze_project(root, &[], &[]);
        set_mode(root, 0o755);

        let failures: Vec<String> = report.failures().map(ToString::to_string).collect();
        assert_eq!(failures.len(), 2, "{failures:?}");
        assert!(
            failures[0].starts_with("depend.json is invalid: "),
            "{failures:?}"
        );
        assert!(failures[1].contains("Permission denied"), "{failures:?}");
        assert!(report.findings.is_none());
    }

    /// Problems travel beside the findings, never inside them.
    #[cfg(unix)]
    #[test]
    fn findings_and_source_tree_problems_are_kept_apart() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_project(root, "main");
        let locked = root.join("src/locked.ts");
        fs::write(&locked, "").unwrap();
        set_mode(&locked, 0o000);
        if fs::read(&locked).is_ok() {
            set_mode(&locked, 0o644);
            eprintln!("skipped: permissions don't prevent reading here (running as root?)");
            return;
        }

        let report = analyze_project(root, &[], &[]);
        set_mode(&locked, 0o644);

        assert!(report.config.as_ref().unwrap().is_empty());
        let problems = report.source_tree.as_ref().unwrap();
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].path, PathBuf::from("src/locked.ts"));
        assert_eq!(
            violation_sources(findings(&report)),
            [PathBuf::from("src/main.ts")]
        );
        assert_eq!(report.failures().count(), 0);
    }

    fn problem(path: &str) -> SourceTreeProblem {
        SourceTreeProblem {
            path: PathBuf::from(path),
            kind: crate::dependencies::SourceTreeProblemKind::MissedByWalk,
        }
    }

    fn problem_paths(report: &ProjectReport) -> Vec<PathBuf> {
        report
            .source_tree
            .as_ref()
            .unwrap()
            .iter()
            .map(|problem| problem.path.clone())
            .collect()
    }

    /// Kept: a problem at the directory, below it, and at each of its
    /// ancestors, the project root (the empty path) included, since an
    /// ancestor's listing or inspection can hide the directory's files.
    /// Dropped: problems beside it, whole components compared.
    #[test]
    fn retain_within_keeps_the_problems_that_could_affect_the_directory() {
        let root = Path::new("/project");
        let mut report = ProjectReport {
            config: Ok(Vec::new()),
            source_tree: Ok(vec![
                problem(""),
                problem("lib"),
                problem("src"),
                problem("src/ui"),
                problem("src/ui/a/b.ts"),
                problem("src/ui-old"),
                problem("src/x.ts"),
            ]),
            findings: None,
        };

        report.retain_within(root, &root.join("src/ui"));

        assert_eq!(
            problem_paths(&report),
            ["", "src", "src/ui", "src/ui/a/b.ts"].map(PathBuf::from)
        );
    }

    /// The configuration's warnings and failures, and every failure, belong
    /// to the whole project.
    #[test]
    fn retain_within_never_filters_what_belongs_to_the_project() {
        let root = Path::new("/project");
        let mut failed = ProjectReport {
            config: Err(ConfigFailure::Load(crate::config::LoadError::ByteOrderMark)),
            source_tree: Err(io::Error::other("unlistable")),
            findings: None,
        };

        failed.retain_within(root, &root.join("src"));

        assert_eq!(failed.failures().count(), 2);
    }

    #[test]
    fn retain_within_filters_findings_to_the_directory() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let analysis = analyze_files_with_every_finding(root, &["lib/c.ts", "src/a.ts"]);
        let mut report = ProjectReport {
            config: Ok(Vec::new()),
            source_tree: Ok(Vec::new()),
            findings: Some(Ok(analysis)),
        };

        report.retain_within(root, &root.join("src"));

        let expected = vec![PathBuf::from("src/a.ts")];
        assert_eq!(
            sources(findings(&report)),
            [expected.clone(), expected.clone(), expected]
        );
    }
}
