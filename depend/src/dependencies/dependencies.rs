mod build_graph;
mod classify_specifier;
mod lexical_target;
mod process_source;
#[path = "project_source/project_source.rs"]
mod project_source;
mod resolve_dependencies;

pub use build_graph::{DependencyEdge, DependencyGraph};

pub use classify_specifier::SpecifierForm;
#[cfg(test)]
pub use resolve_dependencies::ResolvedTarget;
pub use resolve_dependencies::{OutOfScopeImport, OutOfScopeReason, ResolvedDependency};

pub use process_source::{Dependency, SourceLocation, SourcePosition};
#[cfg(test)]
pub use process_source::{DependencyKind, SourceExcerpt};

use std::path::{Path, PathBuf};

use process_source::process_source;
use project_source::build_project_source_data;
use resolve_dependencies::resolve_file_dependencies;

use build_graph::build_graph;
use resolve_dependencies::resolve_dependencies;

/// `exclusions` are folder or file names skipped anywhere in the tree.
/// `excluded_paths` are paths relative to `root` whose whole subtree is
/// skipped; imports into them are reported in `out_of_scope`, like imports
/// that leave `root`, and never become edges.
pub fn create_dependency_graph(
    root: &Path,
    exclusions: &[&str],
    excluded_paths: &[PathBuf],
) -> Result<DependencyGraph, Box<dyn std::error::Error + Send + Sync>> {
    let project_data = build_project_source_data(root, exclusions, excluded_paths)?;

    let resolution = resolve_dependencies(root, &project_data, excluded_paths);

    Ok(build_graph(
        &project_data,
        &resolution.dependencies,
        resolution.out_of_scope,
    ))
}

pub struct FileDependencies {
    pub source: PathBuf,
    pub dependencies: Vec<ResolvedDependency>,
    /// Imports that leave the project. They are not in `dependencies`.
    pub out_of_scope: Vec<OutOfScopeImport>,
}

pub fn create_file_dependency_graph_from_source(
    root: &Path,
    relative_path: &Path,
    source: &str,
    excluded_paths: &[PathBuf],
) -> Result<FileDependencies, Box<dyn std::error::Error + Send + Sync>> {
    let file_data = process_source(source, relative_path);

    let resolution =
        resolve_file_dependencies(root, relative_path, &file_data.dependencies, excluded_paths);

    Ok(FileDependencies {
        source: relative_path.to_path_buf(),
        dependencies: resolution.dependencies,
        out_of_scope: resolution.out_of_scope,
    })
}
