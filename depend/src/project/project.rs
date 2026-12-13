mod discover_projects;
mod find_project_root;
mod init_project;

pub use discover_projects::{DiscoveredProject, discover_projects, excludes_path, owns_path};
pub use find_project_root::find_project_root;
pub use init_project::{InitOutcome, init_project};

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use rayon::prelude::*;

use crate::{
    config::{DependConfig, NamespaceDeclaration, load_depend_config},
    dependencies::{DependencyGraph, OutOfScopeImport, create_dependency_graph, create_file_graph},
    namespaces::{self, NamespaceMembership, resolve_file_namespaces, resolve_namespaces},
    specifiers::{SpecifierWarning, evaluate_specifier_policy},
    violations::{AllowedPair, Violation, allowed_pairs, find_violations},
};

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

/// `nested_roots` are roots of projects nested inside `root`, relative to it.
/// Each nested project owns its subtree, so it is not analysed here.
pub fn analyze_project(
    root: &Path,
    exclusions: &[String],
    nested_roots: &[PathBuf],
) -> Result<ProjectAnalysis, Box<dyn std::error::Error + Send + Sync>> {
    Ok(analyze_project_report(root, exclusions, nested_roots)?.analysis)
}

/// Analyses each `(root, nested_roots)` project with `analyze_project`, which
/// loads its `depend.json`: one directly, several in parallel. The results are
/// in input order, so a failure belongs to the project at the same index. The
/// CLI goes through here; the LSP's startup analysis goes through
/// `analyze_loaded_projects`, which runs the same stages.
pub fn analyze_projects(
    projects: &[(PathBuf, Vec<PathBuf>)],
    exclusions: &[String],
) -> Vec<Result<ProjectAnalysis, Box<dyn std::error::Error + Send + Sync>>> {
    analyze_in_parallel(projects, |(root, nested_roots)| {
        log::debug!("Analyzing project: {:?}", root);
        analyze_project(root, exclusions, nested_roots)
    })
}

/// Like `analyze_projects`, for `(root, nested_roots, config)` projects whose
/// configuration is already loaded, so `depend.json` is not read again. The
/// LSP's startup analysis goes through here with the configuration it loaded
/// at initialisation, the one its document analyses use.
pub fn analyze_loaded_projects(
    projects: &[(&Path, &[PathBuf], &DependConfig)],
    exclusions: &[String],
) -> Vec<Result<ProjectAnalysis, Box<dyn std::error::Error + Send + Sync>>> {
    analyze_in_parallel(projects, |&(root, nested_roots, config)| {
        log::debug!("Analyzing project: {:?}", root);
        let graph = create_dependency_graph(root, exclusions, nested_roots)?;
        Ok(analyze_graph(&graph, config)?.0)
    })
}

/// Runs `analyze` on each project: one directly, several in parallel. The
/// results are in input order.
fn analyze_in_parallel<T: Sync>(
    projects: &[T],
    analyze: impl Fn(&T) -> Result<ProjectAnalysis, Box<dyn std::error::Error + Send + Sync>>
    + Sync
    + Send,
) -> Vec<Result<ProjectAnalysis, Box<dyn std::error::Error + Send + Sync>>> {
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

/// One project's analysis together with the graph and the file memberships
/// it was computed from. For callers that present the whole project (the
/// config server); the CLI and LSP only need `analysis`.
///
/// Everything taken from `depend.json` here comes from the one load that the
/// analysis used, so it all describes one version of the file.
pub struct ProjectReport {
    pub analysis: ProjectAnalysis,
    pub graph: DependencyGraph,
    /// Every file that has a namespace. Files without one are absent.
    pub memberships: HashMap<PathBuf, NamespaceMembership>,
    /// What the `rules` this analysis used allow (`violations::allowed_pairs`,
    /// the definition its violations were evaluated with), whether or not
    /// any import or file uses them.
    pub allowed_pairs: Vec<AllowedPair>,
    /// The `folders` declarations this analysis used, for
    /// `resolve_folder_memberships`. Kept so a caller never has to read
    /// `depend.json` again, which might have changed since.
    pub folder_patterns: Vec<NamespaceDeclaration>,
}

/// The whole-project analysis behind `analyze_project`, keeping the graph and
/// memberships instead of dropping them. Same parameters and semantics.
pub fn analyze_project_report(
    root: &Path,
    exclusions: &[String],
    nested_roots: &[PathBuf],
) -> Result<ProjectReport, Box<dyn std::error::Error + Send + Sync>> {
    let graph = create_dependency_graph(root, exclusions, nested_roots)?;

    let config = load_depend_config(root)?;
    let (analysis, memberships) = analyze_graph(&graph, &config)?;

    Ok(ProjectReport {
        analysis,
        graph,
        memberships,
        allowed_pairs: allowed_pairs(&config.rules),
        folder_patterns: config.folders,
    })
}

/// The namespace, rule and specifier stages over a whole project's graph,
/// with the file memberships they were computed from. Every whole-project
/// analysis runs them through here, whoever loaded `config`.
fn analyze_graph(
    graph: &DependencyGraph,
    config: &DependConfig,
) -> Result<
    (ProjectAnalysis, HashMap<PathBuf, NamespaceMembership>),
    Box<dyn std::error::Error + Send + Sync>,
> {
    let namespaces = resolve_namespaces(&config.folders, &config.files, graph)?;

    let specifier_warnings = evaluate_specifier_policy(config.specifier_policy, &graph.edges);

    let analysis = ProjectAnalysis {
        violations: find_violations(&config.rules, &namespaces.namespace_edges),
        scope_warnings: graph.out_of_scope.clone(),
        specifier_warnings,
    };

    Ok((analysis, namespaces.memberships))
}

/// The folder namespace of each of `directories` (relative to the project
/// root), from `folder_patterns` (`ProjectReport.folder_patterns`).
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
        let analysis = results[0].as_ref().unwrap();
        assert_eq!(violation_sources(analysis), [PathBuf::from("src/only.ts")]);
    }

    /// Projects run in parallel, but each result stays at its project's
    /// index, and a failing project fails only its own slot.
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
            violation_sources(results[0].as_ref().unwrap()),
            [PathBuf::from("src/zero.ts")]
        );
        assert!(results[1].is_err());
        assert_eq!(
            violation_sources(results[2].as_ref().unwrap()),
            [PathBuf::from("src/two.ts")]
        );
    }

    fn parse_config(json: &str) -> DependConfig {
        serde_json::from_str(json).unwrap()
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
        let analysis = results[0].as_ref().unwrap();
        assert_eq!(violation_sources(analysis), [PathBuf::from("src/only.ts")]);
    }

    /// As with `analyze_projects`: results stay at their project's index,
    /// and a configuration that fails (an invalid glob) fails only its slot.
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
            violation_sources(results[0].as_ref().unwrap()),
            [PathBuf::from("src/zero.ts")]
        );
        assert!(results[1].is_err());
        assert_eq!(
            violation_sources(results[2].as_ref().unwrap()),
            [PathBuf::from("src/two.ts")]
        );
    }

    #[test]
    fn append_keeps_the_order_within_each_list() {
        let temp = tempfile::tempdir().unwrap();
        let roots = ["a", "b"].map(|name| temp.path().join(name));
        write_project(&roots[0], "a");
        write_project(&roots[1], "b");

        let mut analysis = analyze_project(&roots[0], &[], &[]).unwrap();
        let mut other = analyze_project(&roots[1], &[], &[]).unwrap();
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
        analyze_project(root, &[], &[]).unwrap()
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
}
