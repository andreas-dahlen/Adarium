//! The `nodes` of an analysis: the project's source tree.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{ApiNamespaceMembership, ApiTreeNode};
use crate::api::project_id::{join_id, path_to_id};
use crate::namespaces::NamespaceMembership;

/// What a tree node is. Folders and project nodes sort before files among
/// siblings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EntryKind {
    Folder,
    Project,
    File,
}

/// A node's position in the tree order, by its project-relative path.
pub(super) type NodeIndex<'a> = HashMap<&'a Path, usize>;

/// The project's tree in response order: every node before its children,
/// siblings as `children_by_parent` orders them. `files` are the graph's
/// nodes; nested project roots become leaf project nodes.
pub(super) fn build_tree<'a>(
    files: &'a [PathBuf],
    nested_roots: &'a [PathBuf],
) -> Vec<(&'a Path, EntryKind)> {
    let projects = outermost_roots(nested_roots);
    let entries = tree_entries(files, &projects);
    walk_tree(&children_by_parent(&entries))
}

/// The nested project roots that are not inside another nested root.
/// Discovery lists all of them, `packages/a/inner` as well as `packages/a`.
/// Only the API tree needs this; if another caller does, it belongs on
/// `DiscoveredProject`.
fn outermost_roots(nested_roots: &[PathBuf]) -> Vec<&Path> {
    nested_roots
        .iter()
        .filter(|root| {
            !nested_roots
                .iter()
                .any(|other| other != *root && root.starts_with(other))
        })
        .map(PathBuf::as_path)
        .collect()
}

/// Every path that becomes a node: the files, the project roots, the root
/// `""` and every ancestor folder of those. Nothing else on disk is a node.
fn tree_entries<'a>(files: &'a [PathBuf], projects: &[&'a Path]) -> HashMap<&'a Path, EntryKind> {
    let mut entries = HashMap::from([(Path::new(""), EntryKind::Folder)]);

    let leaves = files
        .iter()
        .map(|file| (file.as_path(), EntryKind::File))
        .chain(
            projects
                .iter()
                .map(|&project| (project, EntryKind::Project)),
        );

    for (path, kind) in leaves {
        entries.insert(path, kind);
        for ancestor in path.ancestors().skip(1) {
            entries.entry(ancestor).or_insert(EntryKind::Folder);
        }
    }

    entries
}

/// The entries grouped by parent, each group in sibling order: folders and
/// projects first, then files, each group by name.
fn children_by_parent<'a>(
    entries: &HashMap<&'a Path, EntryKind>,
) -> HashMap<&'a Path, Vec<(&'a Path, EntryKind)>> {
    let mut children: HashMap<&Path, Vec<(&Path, EntryKind)>> = HashMap::new();

    for (&path, &kind) in entries {
        if let Some(parent) = path.parent() {
            children.entry(parent).or_default().push((path, kind));
        }
    }

    let sort_key =
        |&(path, kind): &(&'a Path, EntryKind)| (kind == EntryKind::File, path.file_name());
    for siblings in children.values_mut() {
        siblings.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));
    }

    children
}

/// Depth-first from the root `""`, each node before its children. Project
/// nodes are leaves.
fn walk_tree<'a>(
    children: &HashMap<&'a Path, Vec<(&'a Path, EntryKind)>>,
) -> Vec<(&'a Path, EntryKind)> {
    fn visit<'a>(
        path: &'a Path,
        kind: EntryKind,
        children: &HashMap<&'a Path, Vec<(&'a Path, EntryKind)>>,
        tree: &mut Vec<(&'a Path, EntryKind)>,
    ) {
        tree.push((path, kind));
        if kind == EntryKind::Folder {
            for &(child, child_kind) in children.get(path).into_iter().flatten() {
                visit(child, child_kind, children, tree);
            }
        }
    }

    let mut tree = Vec::new();
    visit(Path::new(""), EntryKind::Folder, children, &mut tree);
    tree
}

pub(super) fn tree_node(
    path: &Path,
    kind: EntryKind,
    root_name: &str,
    project_id: &str,
    memberships: &HashMap<PathBuf, NamespaceMembership>,
    folder_memberships: &HashMap<PathBuf, String>,
) -> ApiTreeNode {
    let id = path_to_id(path);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| root_name.to_string());
    let parent_id = path.parent().map(path_to_id);

    // Only the root has no parent, and the root is always a folder.
    match kind {
        EntryKind::Folder => ApiTreeNode::Folder {
            id,
            name,
            parent_id,
            namespace: folder_memberships.get(path).cloned(),
        },
        EntryKind::File => ApiTreeNode::File {
            id,
            name,
            parent_id: parent_id.unwrap_or_default(),
            namespaces: memberships
                .get(path)
                .map(|membership| ApiNamespaceMembership {
                    file: membership.file().map(String::from),
                    folder: membership.folder().map(String::from),
                }),
        },
        EntryKind::Project => ApiTreeNode::Project {
            id,
            name,
            parent_id: parent_id.unwrap_or_default(),
            project_id: join_id(project_id, path),
        },
    }
}
