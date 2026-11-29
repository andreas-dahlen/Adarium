mod discover_projects;

pub use discover_projects::{DiscoveredProject, discover_projects, owns_path};

use std::path::{Path, PathBuf};

use crate::{
    config::{DependConfig, load_depend_config},
    dependencies::{create_dependency_graph, create_file_dependency_graph_from_source},
    namespaces::{resolve_namespace_file, resolve_namespaces},
    violations::{Violation, find_violations},
};

/// `nested_roots` are roots of projects nested inside `root`, relative to it.
/// Each nested project owns its subtree, so it is not analysed here.
pub fn analyze_project(
    root: &Path,
    exclusions: &[&str],
    nested_roots: &[PathBuf],
) -> Result<Vec<Violation>, Box<dyn std::error::Error + Send + Sync>> {
    let graph = create_dependency_graph(root, exclusions, nested_roots)?;

    let config = load_depend_config(&root)?;
    let namespaces = resolve_namespaces(&config.folders, &config.files, &graph)?;
    Ok(find_violations(&config.rules, &namespaces.namespace_edges))
}

pub fn analyze_project_file(
    root: &Path,
    relative_path: &Path,
    source: &str,
    config: &DependConfig,
    nested_roots: &[PathBuf],
) -> Result<Vec<Violation>, Box<dyn std::error::Error + Send + Sync>> {
    let file_graph =
        create_file_dependency_graph_from_source(root, relative_path, source, nested_roots)?;

    let namespaces = resolve_namespace_file(&config.folders, &config.files, &file_graph)?;

    let violations = find_violations(&config.rules, &namespaces.namespace_edges);

    Ok(violations)
}
