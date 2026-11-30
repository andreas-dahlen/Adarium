use crate::{
    config::NamespacePattern,
    dependencies::{DependencyEdge, DependencyGraph, FileDependencies},
    namespaces::{
        resolve_dependencies::resolve_dependencies, resolve_memberships::resolve_memberships,
    },
};

pub use resolve_memberships::NamespaceMembership;

pub use resolve_dependencies::NamespaceDependencyEdge;

pub use generate_file_declarations::generate_file_declarations;

mod generate_file_declarations;
mod resolve_dependencies;
mod resolve_memberships;

pub struct ResolvedNamespaces {
    pub namespace_edges: Vec<NamespaceDependencyEdge>,
}

pub(super) fn resolve_namespaces(
    folders: &[NamespacePattern],
    files: &[NamespacePattern],
    graph: &DependencyGraph,
) -> Result<ResolvedNamespaces, Box<dyn std::error::Error + Send + Sync>> {
    let namespaces = resolve_memberships(folders, files, &graph.nodes)?;

    let namespace_edges = resolve_dependencies(&graph.edges, &namespaces.files);

    Ok(ResolvedNamespaces { namespace_edges })
}

pub(super) fn resolve_namespace_file(
    folders: &[NamespacePattern],
    files: &[NamespacePattern],
    file_dependencies: &FileDependencies,
) -> Result<ResolvedNamespaces, Box<dyn std::error::Error + Send + Sync>> {
    let mut file_paths = vec![file_dependencies.source.clone()];

    file_paths.extend(
        file_dependencies
            .dependencies
            .iter()
            .filter_map(|dependency| {
                dependency
                    .resolved
                    .as_ref()
                    .map(|target| target.path.clone())
            }),
    );

    let namespaces = resolve_memberships(folders, files, &file_paths)?;

    let edges: Vec<DependencyEdge> = file_dependencies
        .dependencies
        .iter()
        .map(|dependency| DependencyEdge {
            source: file_dependencies.source.clone(),
            dependency: dependency.clone(),
        })
        .collect();

    let namespace_edges = resolve_dependencies(&edges, &namespaces.files);

    Ok(ResolvedNamespaces { namespace_edges })
}
