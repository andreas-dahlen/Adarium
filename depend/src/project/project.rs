mod discover_projects;
mod init_project;

pub use discover_projects::{DiscoveredProject, discover_projects, owns_path};
pub use init_project::{InitOutcome, init_project};

use std::path::{Path, PathBuf};

use crate::{
    config::{DependConfig, load_depend_config},
    dependencies::{
        OutOfScopeImport, create_dependency_graph, create_file_dependency_graph_from_source,
    },
    namespaces::{resolve_namespace_file, resolve_namespaces},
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
    let graph = create_dependency_graph(root, exclusions, nested_roots)?;

    let config = load_depend_config(root)?;
    let namespaces = resolve_namespaces(&config.folders, &config.files, &graph)?;

    let specifier_warnings = evaluate_specifier_policy(
        config.specifier_policy,
        graph
            .edges
            .iter()
            .map(|edge| (edge.source.as_path(), &edge.dependency)),
    );

    Ok(ProjectAnalysis {
        violations: find_violations(&config.rules, &namespaces.namespace_edges),
        scope_warnings: graph.out_of_scope,
        specifier_warnings,
    })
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

    let specifier_warnings = evaluate_specifier_policy(
        config.specifier_policy,
        file_graph
            .dependencies
            .iter()
            .map(|dependency| (file_graph.source.as_path(), dependency)),
    );

    Ok(ProjectAnalysis {
        violations,
        scope_warnings: file_graph.out_of_scope,
        specifier_warnings,
    })
}
