use std::{
    fmt, io,
    path::{Path, PathBuf},
};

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

/// What one discovery found below its starting directory, and what it
/// couldn't read there.
#[derive(Debug)]
pub struct ProjectDiscovery {
    pub projects: Vec<DiscoveredProject>,
    /// What the walk couldn't read, sorted by path. A project inside such a
    /// path may be missing from `projects`. `discover_projects` logs each
    /// record as a warning; `GET /api/projects` returns them.
    pub problems: Vec<DiscoveryProblem>,
}

impl ProjectDiscovery {
    /// Whether the walk read everything below its starting directory. If it
    /// didn't, the discovery is partial: a project inside a path it couldn't
    /// read may be missing. It is never failed: a discovery that couldn't
    /// list its starting directory is an error, `DiscoveryRootUnreadable`.
    pub fn is_complete(&self) -> bool {
        self.problems.is_empty()
    }
}

/// A path the discovery walk couldn't read. `path` is relative to the
/// starting directory; the empty path is the starting directory itself, when
/// its listing stopped partway. `recurse` doesn't say which operation failed:
/// listing a directory, inspecting an entry, or a listing that stopped
/// partway. An entry that disappeared during the walk is a record too, with
/// a `NotFound` error.
#[derive(Debug)]
pub struct DiscoveryProblem {
    pub path: PathBuf,
    pub error: io::Error,
}

/// Discovery's only failure: its starting directory, `root`, couldn't be
/// listed. Keeps the original `io::Error` as its source.
#[derive(Debug)]
pub struct DiscoveryRootUnreadable {
    pub root: PathBuf,
    pub error: io::Error,
}

impl fmt::Display for DiscoveryRootUnreadable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "could not list {} to discover projects: {}",
            self.root.display(),
            self.error
        )
    }
}

impl std::error::Error for DiscoveryRootUnreadable {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Every project at or below `root`, with what the walk couldn't read below
/// it, as `ProjectDiscovery.problems`: a project inside such a path is not
/// found. Failing to list `root` itself is an error,
/// `DiscoveryRootUnreadable`.
pub fn discover_projects(
    root: &Path,
    exclusions: &[String],
) -> Result<ProjectDiscovery, Box<dyn std::error::Error + Send + Sync>> {
    let (project_roots, problems) = discover_project_roots(root, exclusions)?;

    let discovery = ProjectDiscovery {
        projects: project_roots
            .iter()
            .map(|project_root| DiscoveredProject {
                root: project_root.clone(),
                nested_roots: nested_roots(project_root, &project_roots),
                parent: parent_root(project_root, &project_roots),
            })
            .collect(),
        problems,
    };

    for problem in &discovery.problems {
        log::warn!(
            "Failed to read {} while discovering projects: {}. A project inside it would not be found.",
            root.join(&problem.path).display(),
            problem.error
        );
    }

    Ok(discovery)
}

/// The absolute root of every project at or below `root`, `root` itself
/// included if it holds a `depend.json`: sorted, without duplicates. Beside
/// them, what the walk couldn't read below `root`, sorted by path.
fn discover_project_roots(
    root: &Path,
    exclusions: &[String],
) -> Result<(Vec<PathBuf>, Vec<DiscoveryProblem>), DiscoveryRootUnreadable> {
    // `recurse` takes `&str` names: the one conversion at that boundary.
    let exclusions: Vec<&str> = exclusions.iter().map(String::as_str).collect();
    let discovery = recurse::recurse_downwards(root, &[CONFIG_FILE_NAME], &[], &exclusions)
        .map_err(|error| DiscoveryRootUnreadable {
            root: root.to_path_buf(),
            error,
        })?;

    let mut problems: Vec<DiscoveryProblem> = discovery
        .unreadable
        .into_iter()
        .map(|(path, error)| DiscoveryProblem { path, error })
        .collect();
    problems.sort_by(|left, right| left.path.cmp(&right.path));

    let mut project_roots: Vec<PathBuf> = discovery
        .files
        .get(CONFIG_FILE_NAME)
        .into_iter()
        .flatten()
        .filter_map(|config_path| root.join(config_path).parent().map(Path::to_path_buf))
        .collect();

    project_roots.sort();
    project_roots.dedup();

    Ok((project_roots, problems))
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

/// The project among `projects` that owns the absolute `path` (`owns_path`),
/// if any: the innermost discovered project containing it. A discovery
/// problem's owner is the project whose boundaries it may make wrong; a
/// problem outside every project concerns only the run.
pub fn owning_project<'a>(
    projects: &'a [DiscoveredProject],
    path: &Path,
) -> Option<&'a DiscoveredProject> {
    projects
        .iter()
        .find(|project| owns_path(&project.root, &project.nested_roots, path))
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

        let discovery = discover_projects(root, &[]).unwrap();
        assert!(discovery.problems.is_empty(), "{:?}", discovery.problems);
        assert!(discovery.is_complete());
        let projects = discovery.projects;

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

        let projects = discover_projects(root, &[]).unwrap().projects;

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

        let projects = discover_projects(root, &[]).unwrap().projects;

        assert!(
            projects
                .iter()
                .all(|project| project.nested_roots.is_empty() && project.parent.is_none())
        );
    }

    #[cfg(unix)]
    fn set_mode(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    /// Sets `path` to `mode`. `false`, with `restore` set again, where the
    /// restriction doesn't take effect (as root, or with `CAP_DAC_OVERRIDE`):
    /// `blocked` reports whether it did.
    #[cfg(unix)]
    fn restrict(path: &Path, mode: u32, restore: u32, blocked: impl FnOnce() -> bool) -> bool {
        set_mode(path, mode);
        if !blocked() {
            set_mode(path, restore);
            eprintln!("skipped: permissions don't prevent reading here (running as root?)");
            return false;
        }
        true
    }

    /// Each record as `(path, error kind)`: `io::Error` can't be compared,
    /// and its message is the OS's.
    fn summarise(problems: &[DiscoveryProblem]) -> Vec<(String, io::ErrorKind)> {
        problems
            .iter()
            .map(|problem| (problem.path.display().to_string(), problem.error.kind()))
            .collect()
    }

    fn roots(projects: &[DiscoveredProject]) -> Vec<PathBuf> {
        projects
            .iter()
            .map(|project| project.root.clone())
            .collect()
    }

    const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

    /// A directory below the root that can't be listed, whether or not it can
    /// be searched, is recorded, and a project inside it is not found. The
    /// rest of the walk goes on.
    #[cfg(unix)]
    #[test]
    fn an_unlistable_directory_is_recorded_and_hides_its_projects() {
        for mode in [0o000, 0o311] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path();
            write_config(root);
            write_config(&root.join("closed/inner"));
            write_config(&root.join("open"));
            let closed = root.join("closed");
            if !restrict(&closed, mode, 0o755, || fs::read_dir(&closed).is_err()) {
                return;
            }

            let discovery = discover_projects(root, &[]);

            set_mode(&closed, 0o755);
            let discovery = discovery.unwrap();

            assert_eq!(
                roots(&discovery.projects),
                [root.to_path_buf(), root.join("open")],
                "mode {mode:o}"
            );
            assert_eq!(
                summarise(&discovery.problems),
                [("closed".to_string(), DENIED)],
                "mode {mode:o}"
            );
            assert!(!discovery.is_complete(), "mode {mode:o}");
        }
    }

    /// A path belongs to the innermost project containing it, and to none
    /// when no project does.
    #[test]
    fn owning_project_is_the_innermost_project_containing_the_path() {
        let project = |root: &str, nested: &[&str]| DiscoveredProject {
            root: PathBuf::from(root),
            nested_roots: nested.iter().map(PathBuf::from).collect(),
            parent: None,
        };
        let projects = [project("/w", &["a"]), project("/w/a", &[])];
        let owner = |path: &str| {
            owning_project(&projects, Path::new(path)).map(|project| project.root.clone())
        };

        assert_eq!(owner("/w/tools/x"), Some(PathBuf::from("/w")));
        assert_eq!(owner("/w"), Some(PathBuf::from("/w")));
        assert_eq!(owner("/w/a/locked"), Some(PathBuf::from("/w/a")));
        assert_eq!(owner("/elsewhere"), None);
    }

    /// In a project directory that can be listed but not searched, no entry
    /// can be inspected: each is recorded, `depend.json` included, so the
    /// project itself is not found.
    #[cfg(unix)]
    #[test]
    fn entries_that_cannot_be_inspected_are_recorded_one_by_one() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root);
        write_config(&root.join("p"));
        fs::create_dir_all(root.join("p/src")).unwrap();
        fs::write(root.join("p/src/a.ts"), "").unwrap();
        let p = root.join("p");
        if !restrict(&p, 0o644, 0o755, || {
            fs::symlink_metadata(p.join(CONFIG_FILE_NAME)).is_err()
        }) {
            return;
        }

        let discovery = discover_projects(root, &[]);

        set_mode(&p, 0o755);
        let discovery = discovery.unwrap();

        assert_eq!(roots(&discovery.projects), [root.to_path_buf()]);
        assert_eq!(
            summarise(&discovery.problems),
            [
                ("p/depend.json".to_string(), DENIED),
                ("p/src".to_string(), DENIED),
            ]
        );
    }

    /// The walk visits directories in parallel; the records are in path
    /// order all the same.
    #[cfg(unix)]
    #[test]
    fn records_are_in_path_order() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let names = ["z", "m", "a"];
        for name in names {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        let blocked = names.iter().all(|name| {
            restrict(&root.join(name), 0o000, 0o755, || {
                fs::read_dir(root.join(name)).is_err()
            })
        });

        let discovery = discover_projects(root, &[]);

        for name in names {
            set_mode(&root.join(name), 0o755);
        }
        if !blocked {
            return;
        }

        assert_eq!(
            summarise(&discovery.unwrap().problems),
            [
                ("a".to_string(), DENIED),
                ("m".to_string(), DENIED),
                ("z".to_string(), DENIED),
            ]
        );
    }

    /// Without its starting directory there is no discovery: the error names
    /// the directory and keeps the original `io::Error` as its source.
    #[cfg(unix)]
    #[test]
    fn an_unlistable_starting_directory_is_an_error_naming_it() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        write_config(&root);
        if !restrict(&root, 0o311, 0o755, || fs::read_dir(&root).is_err()) {
            return;
        }

        let result = discover_projects(&root, &[]);

        set_mode(&root, 0o755);
        let error = result.unwrap_err();

        let unreadable = error
            .downcast_ref::<DiscoveryRootUnreadable>()
            .expect("a DiscoveryRootUnreadable");
        assert_eq!(unreadable.root, root);
        assert_eq!(unreadable.error.kind(), DENIED);
        assert!(std::error::Error::source(unreadable).is_some());
        assert!(
            error.to_string().starts_with(&format!(
                "could not list {} to discover projects: ",
                root.display()
            )),
            "{error}"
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
