use std::path::{Path, PathBuf};

use crate::{
    config::CONFIG_FILE_NAME,
    dependencies::{has_excluded_component, nested_root_containing},
};

/// A project discovered under the workspace root.
///
/// A directory containing `depend.json` is a project boundary: it owns its
/// entire subtree, so any project nested inside it must be excluded from its
/// analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredProject {
    /// Absolute path to the directory containing `depend.json`.
    pub root: PathBuf,
    /// Roots of projects nested beneath `root`, relative to `root`. All of
    /// them, not only the direct children: `packages/a/inner` is listed for
    /// the workspace root as well as for `packages/a`.
    pub nested_roots: Vec<PathBuf>,
    /// Absolute root of the closest discovered project that contains this
    /// one; `None` for a top-level project (one with no `depend.json` above it
    /// under the discovery root).
    pub parent: Option<PathBuf>,
}

pub fn discover_projects(
    root: &Path,
    exclusions: &[String],
) -> Result<Vec<DiscoveredProject>, Box<dyn std::error::Error + Send + Sync>> {
    let project_roots = discover_project_roots(root, exclusions)?;

    Ok(project_roots
        .iter()
        .map(|project_root| DiscoveredProject {
            root: project_root.clone(),
            nested_roots: nested_roots(project_root, &project_roots),
            parent: parent_root(project_root, &project_roots),
        })
        .collect())
}

/// The absolute root of every project at or below `root`, `root` itself
/// included if it holds a `depend.json`: sorted, without duplicates.
///
/// What the walk couldn't read below `root` is logged as a warning, in path
/// order, and skipped, as the source walk does: a project inside it is not
/// found. Failing to read `root` itself is an error.
fn discover_project_roots(
    root: &Path,
    exclusions: &[String],
) -> Result<Vec<PathBuf>, Box<dyn std::error::Error + Send + Sync>> {
    // `recurse` takes `&str` names: the one conversion at that boundary.
    let exclusions: Vec<&str> = exclusions.iter().map(String::as_str).collect();
    let mut discovery = recurse::recurse_downwards(root, &[CONFIG_FILE_NAME], &[], &exclusions)?;

    discovery
        .unreadable
        .sort_by(|(left, _), (right, _)| left.cmp(right));
    for (path, error) in &discovery.unreadable {
        log::warn!(
            "Failed to read {} while discovering projects: {error}. A project inside it would not be found.",
            root.join(path).display()
        );
    }

    let mut project_roots: Vec<PathBuf> = discovery
        .files
        .get(CONFIG_FILE_NAME)
        .into_iter()
        .flatten()
        .filter_map(|config_path| root.join(config_path).parent().map(Path::to_path_buf))
        .collect();

    project_roots.sort();
    project_roots.dedup();

    Ok(project_roots)
}

/// The roots of `all_roots` beneath `project_root`, relative to it.
fn nested_roots(project_root: &Path, all_roots: &[PathBuf]) -> Vec<PathBuf> {
    all_roots
        .iter()
        .filter(|other| *other != project_root)
        .filter_map(|other| other.strip_prefix(project_root).ok())
        .map(Path::to_path_buf)
        .collect()
}

/// The closest of `all_roots` that strictly contains `project_root`.
/// `Path::starts_with` compares whole components, so `app-two` is not inside
/// `app`.
fn parent_root(project_root: &Path, all_roots: &[PathBuf]) -> Option<PathBuf> {
    all_roots
        .iter()
        .filter(|other| *other != project_root && project_root.starts_with(other))
        .max_by_key(|other| other.components().count())
        .cloned()
}

/// Whether the project at `root` owns the absolute `path`: it lies beneath
/// `root` and not beneath any of its nested project roots. At most one
/// discovered project owns any given path.
pub fn owns_path(root: &Path, nested_roots: &[PathBuf], path: &Path) -> bool {
    path.strip_prefix(root)
        .is_ok_and(|relative| nested_root_containing(relative, nested_roots).is_none())
}

/// Whether the absolute `path` lies beneath the project at `root` in a part
/// the project excludes: a component of `path` relative to `root` is one of
/// `exclusions`, so the source walk never enters it. Only `path` itself
/// counts, not what lies below it, and the directories above `root` never do.
pub fn excludes_path(root: &Path, path: &Path, exclusions: &[String]) -> bool {
    path.strip_prefix(root)
        .is_ok_and(|relative| has_excluded_component(relative, exclusions))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_config(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(CONFIG_FILE_NAME), "{}").unwrap();
    }

    fn find<'a>(projects: &'a [DiscoveredProject], root: &Path) -> &'a DiscoveredProject {
        projects
            .iter()
            .find(|project| project.root == root)
            .unwrap()
    }

    #[test]
    fn discovers_root_and_nested_projects() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        write_config(root);
        write_config(&root.join("packages/a"));
        write_config(&root.join("packages/a/inner"));
        write_config(&root.join("packages/b"));

        let projects = discover_projects(root, &[]).unwrap();

        assert_eq!(projects.len(), 4);

        let mut top = find(&projects, root).nested_roots.clone();
        top.sort();
        assert_eq!(
            top,
            vec![
                PathBuf::from("packages/a"),
                PathBuf::from("packages/a/inner"),
                PathBuf::from("packages/b"),
            ]
        );

        assert_eq!(
            find(&projects, &root.join("packages/a")).nested_roots,
            vec![PathBuf::from("inner")]
        );
        assert!(
            find(&projects, &root.join("packages/a/inner"))
                .nested_roots
                .is_empty()
        );
        assert!(
            find(&projects, &root.join("packages/b"))
                .nested_roots
                .is_empty()
        );

        assert_eq!(find(&projects, root).parent, None);
        assert_eq!(
            find(&projects, &root.join("packages/a")).parent,
            Some(root.to_path_buf())
        );
        assert_eq!(
            find(&projects, &root.join("packages/a/inner")).parent,
            Some(root.join("packages/a"))
        );
        assert_eq!(
            find(&projects, &root.join("packages/b")).parent,
            Some(root.to_path_buf())
        );
    }

    #[test]
    fn without_a_root_config_top_level_projects_have_no_parent() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        write_config(&root.join("packages/a"));
        write_config(&root.join("packages/a/inner"));
        write_config(&root.join("packages/b"));

        let projects = discover_projects(root, &[]).unwrap();

        assert_eq!(find(&projects, &root.join("packages/a")).parent, None);
        assert_eq!(find(&projects, &root.join("packages/b")).parent, None);
        assert_eq!(
            find(&projects, &root.join("packages/a/inner")).parent,
            Some(root.join("packages/a"))
        );
    }

    #[test]
    fn sibling_with_shared_name_prefix_is_not_nested() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        write_config(&root.join("app"));
        write_config(&root.join("app-two"));

        let projects = discover_projects(root, &[]).unwrap();

        assert!(
            projects
                .iter()
                .all(|project| project.nested_roots.is_empty() && project.parent.is_none())
        );
    }

    #[test]
    fn nested_project_owns_its_subtree() {
        let parent = Path::new("/ws");
        let parent_nested = [PathBuf::from("packages/a")];
        let child = Path::new("/ws/packages/a");

        let child_file = Path::new("/ws/packages/a/src/x.ts");
        assert!(owns_path(child, &[], child));
        assert!(!owns_path(parent, &parent_nested, child));
        assert!(!owns_path(parent, &parent_nested, child_file));
        assert!(owns_path(child, &[], child_file));

        let parent_file = Path::new("/ws/packages/ab/x.ts");
        assert!(owns_path(parent, &parent_nested, parent_file));
        assert!(!owns_path(child, &[], parent_file));

        assert!(!owns_path(
            parent,
            &parent_nested,
            Path::new("/elsewhere/x.ts")
        ));
    }

    #[test]
    fn excludes_paths_with_an_excluded_component_below_the_root() {
        let root = Path::new("/ws");
        let exclusions = ["dist".to_string(), "node_modules".to_string()];

        assert!(excludes_path(root, Path::new("/ws/dist"), &exclusions));
        assert!(excludes_path(root, Path::new("/ws/dist/sub"), &exclusions));
        assert!(excludes_path(root, Path::new("/ws/src/dist"), &exclusions));

        assert!(!excludes_path(root, root, &exclusions));
        assert!(!excludes_path(root, Path::new("/ws/src"), &exclusions));
        assert!(!excludes_path(root, Path::new("/ws/dist-old"), &exclusions));
        assert!(!excludes_path(
            root,
            Path::new("/elsewhere/dist"),
            &exclusions
        ));

        // Only components below the root count: a project located inside
        // `node_modules` doesn't exclude its own directories.
        let inner = Path::new("/ws/node_modules/pkg");
        assert!(!excludes_path(inner, inner, &exclusions));
        assert!(!excludes_path(
            inner,
            Path::new("/ws/node_modules/pkg/src"),
            &exclusions
        ));
    }
}
