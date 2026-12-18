use std::{collections::HashMap, path::PathBuf};

use crate::{
    config::NamespaceDeclaration,
    dependencies::{DependencyGraph, FileGraph},
    namespaces::{
        resolve_memberships::resolve_memberships, resolve_namespace_edges::resolve_namespace_edges,
    },
};

pub use resolve_memberships::{NamespaceMembership, resolve_folder_memberships};

pub use resolve_namespace_edges::NamespaceEdge;

pub use generate_file_declarations::generate_file_declarations;

pub use check_declarations::{
    Collection, DeclarationWarning, InvalidPattern, UnmatchableForm, check_declarations,
};

mod check_declarations;
mod generate_file_declarations;
mod resolve_memberships;
mod resolve_namespace_edges;

pub struct ResolvedNamespaces {
    pub namespace_edges: Vec<NamespaceEdge>,
    /// Every file that has a namespace. Files without one are absent.
    pub memberships: HashMap<PathBuf, NamespaceMembership>,
}

pub(super) fn resolve_namespaces(
    folders: &[NamespaceDeclaration],
    files: &[NamespaceDeclaration],
    graph: &DependencyGraph,
) -> Result<ResolvedNamespaces, Box<dyn std::error::Error + Send + Sync>> {
    let memberships = resolve_memberships(folders, files, &graph.nodes)?;

    let namespace_edges = resolve_namespace_edges(&graph.edges, &memberships);

    Ok(ResolvedNamespaces {
        namespace_edges,
        memberships,
    })
}

pub(super) fn resolve_file_namespaces(
    folders: &[NamespaceDeclaration],
    files: &[NamespaceDeclaration],
    file_dependencies: &FileGraph,
) -> Result<ResolvedNamespaces, Box<dyn std::error::Error + Send + Sync>> {
    let mut file_paths = vec![file_dependencies.source.clone()];

    file_paths.extend(
        file_dependencies
            .edges
            .iter()
            .filter_map(|edge| edge.target.as_ref().map(|target| target.path.clone())),
    );

    let memberships = resolve_memberships(folders, files, &file_paths)?;

    let namespace_edges = resolve_namespace_edges(&file_dependencies.edges, &memberships);

    Ok(ResolvedNamespaces {
        namespace_edges,
        memberships,
    })
}
