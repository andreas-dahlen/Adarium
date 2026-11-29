use std::path::{Path, PathBuf};

const CONFIG_FILE_NAME: &str = "depend.json";

/// A project discovered under the workspace root.
///
/// A directory containing `depend.json` is a project boundary: it owns its
/// entire subtree, so any project nested inside it must be excluded from its
/// analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredProject {
    /// Absolute path to the directory containing `depend.json`.
    pub root: PathBuf,
    /// Roots of projects nested beneath `root`, relative to `root`.
    pub nested_roots: Vec<PathBuf>,
}

pub fn discover_projects(
    root: &Path,
    exclusions: &[&str],
) -> Result<Vec<DiscoveredProject>, Box<dyn std::error::Error + Send + Sync>> {
    let discovery = recurse::discover(root, &[CONFIG_FILE_NAME], &[], exclusions)?;

    let mut project_roots: Vec<PathBuf> = discovery
        .files
        .get(CONFIG_FILE_NAME)
        .into_iter()
        .flatten()
        .filter_map(|config_path| root.join(config_path).parent().map(Path::to_path_buf))
        .collect();

    project_roots.sort();
    project_roots.dedup();

    Ok(project_roots
        .iter()
        .map(|project_root| DiscoveredProject {
            root: project_root.clone(),
            nested_roots: nested_roots(project_root, &project_roots),
        })
        .collect())
}

fn nested_roots(project_root: &Path, all_roots: &[PathBuf]) -> Vec<PathBuf> {
    all_roots
        .iter()
        .filter(|other| *other != project_root)
        .filter_map(|other| other.strip_prefix(project_root).ok())
        .map(Path::to_path_buf)
        .collect()
}

/// Whether the project at `root` owns the absolute `path`: it lies beneath
/// `root` and not beneath any of its nested project roots. At most one
/// discovered project owns any given path.
pub fn owns_path(root: &Path, nested_roots: &[PathBuf], path: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|relative| {
        !nested_roots
            .iter()
            .any(|nested| relative.starts_with(nested))
    })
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
                .all(|project| project.nested_roots.is_empty())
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
}
