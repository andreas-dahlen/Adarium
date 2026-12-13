use std::{
    io,
    path::{Path, PathBuf},
};

use crate::config::CONFIG_FILE_NAME;

/// The root of the project that owns `start`: the nearest directory at or
/// above it that holds a `depend.json`, `start` itself included. `Ok(None)`
/// when there is none up to the filesystem root.
///
/// - The nearest `depend.json` wins even when it lies inside a directory an
///   enclosing project excludes: exclusions apply only below a project root,
///   never to the directories above it.
/// - Exclusions don't change who owns `start` either: a `start` inside an
///   excluded directory, such as `dist/`, is owned by the project above it.
/// - As in discovery, a `depend.json` that is a symlink doesn't count.
///
/// The returned root is a real, absolute path. An error keeps the kind of the
/// underlying `io::Error` and names `start`.
pub fn find_project_root(start: &Path) -> io::Result<Option<PathBuf>> {
    recurse::recurse_upwards(start, CONFIG_FILE_NAME).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "could not search for {CONFIG_FILE_NAME} above {}: {error}",
                start.display()
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn write_config(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(CONFIG_FILE_NAME), "{}").unwrap();
    }

    /// The temporary directory's real path, which the results are given in.
    fn real_temp_dir() -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let real = temp.path().canonicalize().unwrap();
        (temp, real)
    }

    fn root_of(start: &Path) -> PathBuf {
        find_project_root(start).unwrap().unwrap()
    }

    /// A project nested below doesn't change that.
    #[test]
    fn a_project_root_owns_itself() {
        let (_temp, root) = real_temp_dir();
        write_config(&root);
        write_config(&root.join("packages/a"));

        assert_eq!(root_of(&root), root);
    }

    #[test]
    fn the_nearest_config_above_owns_a_subdirectory() {
        let (_temp, root) = real_temp_dir();
        write_config(&root);
        write_config(&root.join("app"));
        let start = root.join("app/src/components");
        fs::create_dir_all(&start).unwrap();

        assert_eq!(root_of(&start), root.join("app"));
    }

    #[test]
    fn a_nested_project_owns_its_subtree() {
        let (_temp, root) = real_temp_dir();
        write_config(&root);
        write_config(&root.join("packages/a"));
        let start = root.join("packages/a/src");
        fs::create_dir_all(&start).unwrap();

        assert_eq!(root_of(&start), root.join("packages/a"));
    }

    /// `dist` is excluded by default, but exclusions don't change ownership.
    #[test]
    fn an_excluded_start_is_owned_by_the_project_above() {
        let (_temp, root) = real_temp_dir();
        write_config(&root);
        let start = root.join("dist/sub");
        fs::create_dir_all(&start).unwrap();

        assert_eq!(root_of(&start), root);
    }

    /// Exclusions apply below a project root, never above it: `node_modules`
    /// doesn't hide the `depend.json` inside it from a search upward.
    #[test]
    fn the_nearest_config_wins_inside_an_enclosing_projects_exclusion() {
        let (_temp, root) = real_temp_dir();
        write_config(&root);
        write_config(&root.join("node_modules/pkg"));
        let start = root.join("node_modules/pkg/src");
        fs::create_dir_all(&start).unwrap();

        assert_eq!(root_of(&start), root.join("node_modules/pkg"));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_config_does_not_count() {
        let (_temp, root) = real_temp_dir();
        write_config(&root);
        let start = root.join("app");
        fs::create_dir_all(&start).unwrap();
        std::os::unix::fs::symlink(root.join(CONFIG_FILE_NAME), start.join(CONFIG_FILE_NAME))
            .unwrap();

        assert_eq!(root_of(&start), root);
    }

    /// Nothing in the temporary tree holds a `depend.json`, so the result is
    /// whatever lies above the temporary directory: normally `None`. If the
    /// machine has a `depend.json` above it (say `/tmp/depend.json`), this
    /// test still holds but doesn't exercise the `None` case. `recurse`'s own
    /// `upwards_returns_none_when_no_directory_has_the_file`, which uses a
    /// unique file name, covers that case on every machine.
    #[test]
    fn without_a_config_in_the_tree_only_what_lies_above_is_found() {
        let (_temp, root) = real_temp_dir();
        let above = recurse::recurse_upwards(&root, CONFIG_FILE_NAME).unwrap();
        let start = root.join("a/b");
        fs::create_dir_all(&start).unwrap();

        assert_eq!(find_project_root(&start).unwrap(), above);
    }

    #[test]
    fn an_error_keeps_its_kind_and_names_the_start() {
        let (_temp, root) = real_temp_dir();
        let missing = root.join("missing");

        let error = find_project_root(&missing).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(
            error.to_string().contains(&missing.display().to_string()),
            "{error}"
        );
    }
}
