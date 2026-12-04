//! Turning paths into the ids the API uses, and finding a project by id.
//! Shared by every handler that names projects or project-relative paths.

use std::path::Path;

use crate::project::DiscoveredProject;

/// A relative path as an id: its components joined with `/` whatever the
/// platform, and `"."` for the empty path.
pub(super) fn path_to_id(relative: &Path) -> String {
    let segments: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();

    if segments.is_empty() {
        ".".to_string()
    } else {
        segments.join("/")
    }
}

/// The id of the absolute `path`: relative to `root`. `None` if `path` is not
/// under `root`: an id is never an absolute path.
pub(super) fn relative_id(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    Some(path_to_id(relative))
}

/// The id of `relative`, a path relative to the directory whose id is
/// `base`: `join_id("packages/a", "inner")` is `"packages/a/inner"`. Works on
/// ids only, never on the filesystem.
pub(super) fn join_id(base: &str, relative: &Path) -> String {
    let relative = path_to_id(relative);

    match (base, relative.as_str()) {
        (".", _) => relative,
        (_, ".") => base.to_string(),
        _ => format!("{base}/{relative}"),
    }
}

/// For display: the project directory's name, or `id` if it has none (the
/// filesystem root). Not unique and not an identifier.
pub(super) fn project_name(project: &DiscoveredProject, id: &str) -> String {
    project
        .root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| id.to_string())
}

/// The discovered project whose id (relative to `root`) is exactly `id`.
/// Ids are only compared, never joined onto a path, so an id such as `..` or
/// `/etc` matches nothing.
pub(super) fn find_project<'a>(
    root: &Path,
    projects: &'a [DiscoveredProject],
    id: &str,
) -> Option<&'a DiscoveredProject> {
    projects
        .iter()
        .find(|project| relative_id(root, &project.root).as_deref() == Some(id))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn project(root: &str) -> DiscoveredProject {
        DiscoveredProject {
            root: PathBuf::from(root),
            nested_roots: Vec::new(),
            parent: None,
        }
    }

    #[test]
    fn the_empty_path_is_dot() {
        assert_eq!(path_to_id(Path::new("")), ".");
        assert_eq!(path_to_id(Path::new("src/ui/view.ts")), "src/ui/view.ts");
    }

    #[test]
    fn relative_id_is_relative_and_slash_separated() {
        let root = PathBuf::from("/work");

        assert_eq!(relative_id(&root, Path::new("/work")).as_deref(), Some("."));
        assert_eq!(
            relative_id(&root, Path::new("/work/a/b")).as_deref(),
            Some("a/b")
        );
    }

    #[test]
    fn relative_id_is_none_outside_the_root() {
        let root = PathBuf::from("/work");

        assert_eq!(relative_id(&root, Path::new("/elsewhere/a")), None);
        assert_eq!(relative_id(&root, Path::new("/workshop")), None);
    }

    #[test]
    fn join_id_appends_to_a_base_id() {
        assert_eq!(join_id(".", Path::new("packages/a")), "packages/a");
        assert_eq!(
            join_id("packages/a", Path::new("inner")),
            "packages/a/inner"
        );
        assert_eq!(join_id("packages/a", Path::new("")), "packages/a");
        assert_eq!(join_id(".", Path::new("")), ".");
    }

    #[test]
    fn find_project_matches_ids_exactly() {
        let root = PathBuf::from("/work");
        let projects = [project("/work"), project("/work/packages/a")];

        assert_eq!(
            find_project(&root, &projects, ".").map(|p| &p.root),
            Some(&PathBuf::from("/work"))
        );
        assert_eq!(
            find_project(&root, &projects, "packages/a").map(|p| &p.root),
            Some(&PathBuf::from("/work/packages/a"))
        );

        for id in [
            "",
            "packages",
            "packages/a/",
            "./packages/a",
            "..",
            "../work",
            "/work",
            "/etc",
        ] {
            assert!(find_project(&root, &projects, id).is_none(), "{id:?}");
        }
    }
}
