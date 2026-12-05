mod discover_projects;
mod init_project;

pub use discover_projects::{DiscoveredProject, discover_projects, owns_path};
pub use init_project::{InitOutcome, init_project};

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use crate::{
    config::{DependConfig, NamespacePattern, load_depend_config},
    dependencies::{
        DependencyGraph, OutOfScopeImport, create_dependency_graph,
        create_file_dependency_graph_from_source,
    },
    namespaces::{self, NamespaceMembership, resolve_namespace_file, resolve_namespaces},
    specifiers::{SpecifierWarning, evaluate_specifier_policy},
    violations::{Violation, find_violations},
};

/// Everything one analysis reports. Only `violations` are rule violations;
/// the warnings never affect the outcome of a rule check.
#[derive(Default)]
pub struct ProjectAnalysis {
    pub violations: Vec<Violation>,
    pub scope_warnings: Vec<OutOfScopeImport>,
    pub specifier_warnings: Vec<SpecifierWarning>,
}

/// `nested_roots` are roots of projects nested inside `root`, relative to it.
/// Each nested project owns its subtree, so it is not analysed here.
pub fn analyze_project(
    root: &Path,
    exclusions: &[&str],
    nested_roots: &[PathBuf],
) -> Result<ProjectAnalysis, Box<dyn std::error::Error + Send + Sync>> {
    Ok(analyze_project_report(root, exclusions, nested_roots)?.analysis)
}

/// Analyses one document from its in-memory `source`, with the same
/// `exclusions` and `nested_roots` as `analyze_project`. An excluded document
/// gets an empty analysis.
pub fn analyze_project_file(
    root: &Path,
    relative_path: &Path,
    source: &str,
    config: &DependConfig,
    exclusions: &[&str],
    nested_roots: &[PathBuf],
) -> Result<ProjectAnalysis, Box<dyn std::error::Error + Send + Sync>> {
    let file_graph = create_file_dependency_graph_from_source(
        root,
        relative_path,
        source,
        exclusions,
        nested_roots,
    )?;

    let namespaces = resolve_namespace_file(&config.folders, &config.files, &file_graph)?;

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
pub struct ProjectReport {
    pub analysis: ProjectAnalysis,
    pub graph: DependencyGraph,
    /// Every file that has a namespace. Files without one are absent.
    pub memberships: HashMap<PathBuf, NamespaceMembership>,
    /// The `folders` declarations this analysis used, for
    /// `resolve_folder_memberships`. Kept so a caller never has to read
    /// `depend.json` again, which might have changed since.
    pub folder_patterns: Vec<NamespacePattern>,
}

/// The whole-project analysis behind `analyze_project`, keeping the graph and
/// memberships instead of dropping them. Same parameters and semantics.
pub fn analyze_project_report(
    root: &Path,
    exclusions: &[&str],
    nested_roots: &[PathBuf],
) -> Result<ProjectReport, Box<dyn std::error::Error + Send + Sync>> {
    let graph = create_dependency_graph(root, exclusions, nested_roots)?;

    let config = load_depend_config(root)?;
    let namespaces = resolve_namespaces(&config.folders, &config.files, &graph)?;

    let specifier_warnings = evaluate_specifier_policy(config.specifier_policy, &graph.edges);

    let analysis = ProjectAnalysis {
        violations: find_violations(&config.rules, &namespaces.namespace_edges),
        scope_warnings: graph.out_of_scope.clone(),
        specifier_warnings,
    };

    Ok(ProjectReport {
        analysis,
        graph,
        memberships: namespaces.memberships,
        folder_patterns: config.folders,
    })
}

/// The folder namespace of each of `directories` (relative to the project
/// root), from `folder_patterns` (`ProjectReport.folder_patterns`).
/// Presentation data for callers that show directories: it is not part of
/// any analysis, and a directory's namespace says nothing about its files.
/// Directories without one are absent.
pub fn resolve_folder_memberships(
    folder_patterns: &[NamespacePattern],
    directories: &[&Path],
) -> Result<HashMap<PathBuf, String>, Box<dyn std::error::Error + Send + Sync>> {
    Ok(namespaces::resolve_folder_memberships(
        folder_patterns,
        directories,
    )?)
}
