use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::dependencies::is_excluded::{has_excluded_component, nested_root_containing};

#[derive(Debug)]
pub(super) struct ProjectPaths {
    pub(super) files: Vec<PathBuf>,
}

/// Every file under `root`, relative to it, except excluded ones. Symlinks
/// are not followed: a symlinked file or directory is skipped (imports
/// through a symlink are resolved to their real target by the resolver).
pub(super) fn gather_paths(
    root: &Path,
    exclusions: &[String],
    excluded_paths: &[PathBuf],
) -> io::Result<ProjectPaths> {
    let entries = fs::read_dir(root)?;

    let mut paths = ProjectPaths { files: Vec::new() };

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                log::warn!(
                    "Failed to read directory entry in {}: {error}",
                    root.display()
                );
                continue;
            }
        };
        load_node(&entry.path(), root, &mut paths, exclusions, excluded_paths);
    }

    fn load_node(
        current: &Path,
        root: &Path,
        paths: &mut ProjectPaths,
        exclusions: &[String],
        excluded_paths: &[PathBuf],
    ) {
        if current.strip_prefix(root).is_ok_and(|relative| {
            has_excluded_component(relative, exclusions)
                || nested_root_containing(relative, excluded_paths).is_some()
        }) {
            return;
        }

        // `symlink_metadata` doesn't follow symlinks, so a symlink is seen
        // as one and skipped. Following them could loop or leave the root.
        let file_type = match fs::symlink_metadata(current) {
            Ok(metadata) => metadata.file_type(),
            Err(error) => {
                log::warn!("Failed to read metadata of {}: {error}", current.display());
                return;
            }
        };

        if file_type.is_symlink() {
            return;
        }

        if file_type.is_file() {
            if let Ok(relative) = current.strip_prefix(root) {
                paths.files.push(relative.to_path_buf());
            }
            return;
        }

        if !file_type.is_dir() {
            return;
        }

        let entries = match fs::read_dir(current) {
            Ok(entries) => entries,
            Err(error) => {
                log::warn!(
                    "Failed to read directory entry in {}: {error}",
                    current.display()
                );
                return;
            }
        };

        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    log::warn!(
                        "Failed to read directory entry in {}: {error}",
                        current.display()
                    );
                    continue;
                }
            };

            load_node(&entry.path(), root, paths, exclusions, excluded_paths)
        }
    }

    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gather_sorted(root: &Path) -> io::Result<ProjectPaths> {
        let mut paths = gather_paths(root, &[], &[])?;

        paths.files.sort();

        Ok(paths)
    }

    #[test]
    fn gathers_files_and_folders() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        fs::create_dir_all(root.join("src/components")).unwrap();
        fs::create_dir_all(root.join("utils")).unwrap();

        fs::write(root.join("src/main.rs"), "").unwrap();
        fs::write(root.join("src/components/Button.tsx"), "").unwrap();
        fs::write(root.join("utils/date.ts"), "").unwrap();

        let paths = gather_sorted(root).unwrap();

        assert_eq!(
            paths.files,
            vec![
                PathBuf::from("src/components/Button.tsx"),
                PathBuf::from("src/main.rs"),
                PathBuf::from("utils/date.ts"),
            ]
        );
    }

    #[test]
    fn gathers_empty_directory() {
        let temp = tempfile::tempdir().unwrap();

        let paths = gather_sorted(temp.path()).unwrap();

        assert!(paths.files.is_empty());
    }

    #[test]
    fn excludes_matching_files_and_folders() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        fs::create_dir_all(root.join("src/target")).unwrap();
        fs::write(root.join("src/main.rs"), "").unwrap();
        fs::write(root.join("src/target/generated.rs"), "").unwrap();
        fs::write(root.join("src/target.txt"), "").unwrap();

        let exclusions = ["target"].map(String::from);
        let paths = gather_paths(root, &exclusions, &[]).unwrap();

        assert_eq!(
            paths.files,
            vec![
                PathBuf::from("src/target.txt"),
                PathBuf::from("src/main.rs"),
            ]
        );
    }

    #[test]
    fn excludes_subtrees_by_relative_path() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        fs::create_dir_all(root.join("packages/child/src")).unwrap();
        fs::create_dir_all(root.join("other/child")).unwrap();
        fs::write(root.join("packages/child/src/a.ts"), "").unwrap();
        fs::write(root.join("other/child/b.ts"), "").unwrap();

        let mut paths = gather_paths(root, &[], &[PathBuf::from("packages/child")]).unwrap();
        paths.files.sort();

        assert_eq!(paths.files, vec![PathBuf::from("other/child/b.ts")]);
    }

    #[cfg(unix)]
    #[test]
    fn skips_symlinked_files_and_directories() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let outside = tempfile::tempdir().unwrap();

        fs::create_dir_all(root.join("src/real")).unwrap();
        fs::write(root.join("src/real/a.ts"), "").unwrap();
        fs::write(outside.path().join("o.ts"), "").unwrap();
        std::os::unix::fs::symlink("real/a.ts", root.join("src/link.ts")).unwrap();
        std::os::unix::fs::symlink("real", root.join("src/linkdir")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("src/outside")).unwrap();

        let paths = gather_sorted(root).unwrap();

        assert_eq!(paths.files, vec![PathBuf::from("src/real/a.ts")]);
    }

    /// A symlink back to an ancestor would otherwise be walked until the OS
    /// stops resolving the path.
    #[cfg(unix)]
    #[test]
    fn a_symlink_loop_is_not_walked() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        fs::create_dir_all(root.join("src/real")).unwrap();
        fs::write(root.join("src/real/a.ts"), "").unwrap();
        std::os::unix::fs::symlink("..", root.join("src/loop")).unwrap();

        let paths = gather_sorted(root).unwrap();

        assert_eq!(paths.files, vec![PathBuf::from("src/real/a.ts")]);
    }
}
