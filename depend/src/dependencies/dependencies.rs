mod build_graph;
mod process_source;
#[path = "project_source/project_source.rs"]
mod project_source;
mod resolve_dependencies;

pub use build_graph::{DependencyEdge, DependencyGraph};

pub use resolve_dependencies::ResolvedDependency;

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
/// skipped; imports that resolve into them are ignored like imports that
/// resolve outside `root`.
pub fn create_dependency_graph(
    root: &Path,
    exclusions: &[&str],
    excluded_paths: &[PathBuf],
) -> Result<DependencyGraph, Box<dyn std::error::Error + Send + Sync>> {
    let project_data = build_project_source_data(root, exclusions, excluded_paths)?;

    let dependencies = resolve_dependencies(root, &project_data, excluded_paths);

    Ok(build_graph(&project_data, &dependencies))
}

pub struct FileDependencies {
    pub source: PathBuf,
    pub dependencies: Vec<ResolvedDependency>,
}

pub fn create_file_dependency_graph_from_source(
    root: &Path,
    relative_path: &Path,
    source: &str,
    excluded_paths: &[PathBuf],
) -> Result<FileDependencies, Box<dyn std::error::Error + Send + Sync>> {
    let file_data = process_source(source, relative_path);

    let dependencies =
        resolve_file_dependencies(root, relative_path, &file_data.dependencies, excluded_paths);

    Ok(FileDependencies {
        source: relative_path.to_path_buf(),
        dependencies,
    })
}
