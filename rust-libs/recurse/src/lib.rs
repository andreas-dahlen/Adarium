//! Directory traversal in two directions.
//!
//! [`recurse_downwards`] walks the whole tree beneath a root and collects every
//! file and folder with one of the requested names. [`recurse_upwards`] walks
//! from a directory towards the filesystem root and returns the nearest
//! directory that holds a requested file.
//!
//! Both follow the same rule for symlinks. A file matches only if it is a
//! regular file, so a symlink with a requested name never matches. The
//! directory a traversal starts from may be reached through a symlink, but
//! nothing past it is: going down, symlinked folders are not entered; going up,
//! the start is resolved to its real path first, so every parent is real.
//!
//! Neither logs anything. Going down, whatever can't be read below the root is
//! skipped and reported as data ([`Discovery::unreadable`]); the caller decides
//! what to do with it.

use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Default)]
pub struct Discovery {
    pub files: HashMap<String, Vec<PathBuf>>,
    pub folders: HashMap<String, Vec<PathBuf>>,
    /// Paths that couldn't be read during the walk, relative to the root, each
    /// with its error. The walk skipped them and went on, so nothing beneath
    /// them was found. An empty path is the root itself: an entry of the root
    /// directory couldn't be read. Unordered. A failure to read the root
    /// directory itself is not listed here: `recurse_downwards` returns it.
    pub unreadable: Vec<(PathBuf, io::Error)>,
}

impl Discovery {
    fn merge(&mut self, other: Discovery) {
        for (name, paths) in other.files {
            self.files.entry(name).or_default().extend(paths);
        }

        for (name, paths) in other.folders {
            self.folders.entry(name).or_default().extend(paths);
        }

        self.unreadable.extend(other.unreadable);
    }

    fn merge_parallel(discoveries: impl ParallelIterator<Item = Discovery>) -> Discovery {
        discoveries.reduce(Self::default, |mut left, right| {
            left.merge(right);
            left
        })
    }
}

/// `path` relative to `root`; the empty path for `root` itself. Every path the
/// walk visits starts with `root`, so the fallback is never used.
fn relative_to(root: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

/// The paths of `directory`'s entries. An entry that can't be read is listed
/// in `discovery.unreadable` under `directory`, and the others are kept.
fn entry_paths(
    entries: fs::ReadDir,
    directory: &Path,
    root: &Path,
    discovery: &mut Discovery,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();

    for entry in entries {
        match entry {
            Ok(entry) => paths.push(entry.path()),
            Err(error) => discovery
                .unreadable
                .push((relative_to(root, directory), error)),
        }
    }

    paths
}

fn load_node(
    current: &Path,
    root: &Path,
    file_names: &[&str],
    folder_names: &[&str],
    excluded_folders: &[&str],
) -> Discovery {
    let mut discovery = Discovery::default();

    let Some(name) = current.file_name() else {
        return discovery;
    };

    // `symlink_metadata` doesn't follow symlinks, so a symlink is seen as
    // one and skipped. Following them could loop or leave the root.
    let metadata = match fs::symlink_metadata(current) {
        Ok(metadata) => metadata,
        Err(error) => {
            discovery
                .unreadable
                .push((relative_to(root, current), error));
            return discovery;
        }
    };
    let file_type = metadata.file_type();

    if file_type.is_symlink() {
        return discovery;
    }

    if file_type.is_file() {
        if let Some(name) = name.to_str()
            && file_names.contains(&name)
            && let Ok(relative) = current.strip_prefix(root)
        {
            discovery
                .files
                .entry(name.to_string())
                .or_default()
                .push(relative.to_path_buf());
        }

        return discovery;
    }

    if !file_type.is_dir() {
        return discovery;
    }

    if name
        .to_str()
        .is_some_and(|name| excluded_folders.contains(&name))
    {
        return discovery;
    }

    if let Some(name) = name.to_str()
        && folder_names.contains(&name)
        && let Ok(relative) = current.strip_prefix(root)
    {
        discovery
            .folders
            .entry(name.to_string())
            .or_default()
            .push(relative.to_path_buf());
    }

    let entries = match fs::read_dir(current) {
        Ok(entries) => entries,
        Err(error) => {
            discovery
                .unreadable
                .push((relative_to(root, current), error));
            return discovery;
        }
    };

    let paths = entry_paths(entries, current, root, &mut discovery);

    let children = paths
        .into_par_iter()
        .map(|path| load_node(&path, root, file_names, folder_names, excluded_folders));

    discovery.merge(Discovery::merge_parallel(children));

    discovery
}

/// Finds the files named in `file_names` and the folders named in
/// `folder_names` under `root`, skipping folders named in `excluded_folders`.
///
/// - The search covers `root`'s entries and everything beneath them; `root`
///   itself is never matched.
/// - A file matches only if it is a regular file. A folder matches by name.
///   An excluded folder is neither matched nor searched.
/// - Paths are relative to `root`. Their order within each list is
///   unspecified.
/// - Symlinks below `root` are not followed: a symlinked file or folder is
///   neither matched nor searched. `root` itself is read even if it is a
///   symlink.
///
/// Returns an error only if `root` can't be read. Anything beneath it that
/// can't be read is skipped and listed in [`Discovery::unreadable`].
pub fn recurse_downwards(
    root: &Path,
    file_names: &[&str],
    folder_names: &[&str],
    excluded_folders: &[&str],
) -> io::Result<Discovery> {
    let entries = fs::read_dir(root)?;

    let mut discovery = Discovery::default();
    let paths = entry_paths(entries, root, root, &mut discovery);

    let discoveries = paths
        .into_par_iter()
        .map(|path| load_node(&path, root, file_names, folder_names, excluded_folders));

    discovery.merge(Discovery::merge_parallel(discoveries));

    Ok(discovery)
}

/// Finds the nearest directory at or above `start` that holds a regular file
/// named `file_name`, and returns that directory.
///
/// - `start` is resolved to its real path first, so a relative path, `..` or
///   a symlink is walked by its real parents. The returned directory is a
///   real, absolute path.
/// - `start` itself is checked first, then its parents, nearest first, up to
///   the filesystem root.
/// - Only a regular file matches. A symlink or a directory named `file_name`
///   doesn't, and the search continues above it.
/// - Returns `Ok(None)` if no directory up to the filesystem root holds the
///   file.
///
/// Returns an error if `start` can't be resolved or isn't a directory, or if
/// a directory on the way can't be checked for any reason other than the file
/// being absent. Such a directory is never skipped: a match in it would be
/// nearer than anything found above it.
pub fn recurse_upwards(start: &Path, file_name: &str) -> io::Result<Option<PathBuf>> {
    let start = fs::canonicalize(start)?;

    if !start.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            format!("{} is not a directory", start.display()),
        ));
    }

    for directory in start.ancestors() {
        match fs::symlink_metadata(directory.join(file_name)) {
            Ok(metadata) if metadata.file_type().is_file() => {
                return Ok(Some(directory.to_path_buf()));
            }
            // A symlink or a directory with that name: not a match.
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    /// `recurse_downwards` on a tree that can be read in full: it succeeds
    /// and reports nothing unreadable.
    fn healthy_walk(
        root: &Path,
        file_names: &[&str],
        folder_names: &[&str],
        excluded_folders: &[&str],
    ) -> Discovery {
        let discovery =
            recurse_downwards(root, file_names, folder_names, excluded_folders).unwrap();
        let unreadable: Vec<_> = discovery.unreadable.iter().map(|(path, _)| path).collect();
        assert!(unreadable.is_empty(), "unreadable: {unreadable:?}");
        discovery
    }

    #[test]
    fn discovers_files_and_folders() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        fs::create_dir_all(root.join("src/components")).unwrap();
        fs::create_dir_all(root.join("tests")).unwrap();

        fs::write(root.join("Cargo.toml"), "").unwrap();
        fs::write(root.join("src/main.rs"), "").unwrap();
        fs::write(root.join("src/components/Button.vue"), "").unwrap();
        fs::write(root.join("tests/example.rs"), "").unwrap();

        let discovery = healthy_walk(
            root,
            &["Cargo.toml", "main.rs", "Button.vue"],
            &["src", "components", "tests"],
            &["node_modules"],
        );

        assert_eq!(
            discovery.files["Cargo.toml"],
            vec![PathBuf::from("Cargo.toml")]
        );

        assert_eq!(
            discovery.files["main.rs"],
            vec![PathBuf::from("src/main.rs")]
        );

        assert_eq!(
            discovery.files["Button.vue"],
            vec![PathBuf::from("src/components/Button.vue")]
        );

        assert_eq!(discovery.folders["src"], vec![PathBuf::from("src")]);

        assert_eq!(
            discovery.folders["components"],
            vec![PathBuf::from("src/components")]
        );

        assert_eq!(discovery.folders["tests"], vec![PathBuf::from("tests")]);
    }

    #[test]
    fn ignores_excluded_folders() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        fs::create_dir_all(root.join("node_modules/package")).unwrap();
        fs::create_dir_all(root.join("src")).unwrap();

        fs::write(root.join("node_modules/package/package.json"), "").unwrap();
        fs::write(root.join("src/main.rs"), "").unwrap();

        let discovery = healthy_walk(
            root,
            &["package.json", "main.rs"],
            &["node_modules", "package", "src"],
            &["node_modules"],
        );

        assert!(!discovery.files.contains_key("package.json"));
        assert!(!discovery.folders.contains_key("node_modules"));
        assert!(!discovery.folders.contains_key("package"));

        assert_eq!(
            discovery.files["main.rs"],
            vec![PathBuf::from("src/main.rs")]
        );
    }
    #[test]
    fn collects_multiple_matches() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        fs::create_dir_all(root.join("src/components")).unwrap();
        fs::create_dir_all(root.join("tests")).unwrap();

        fs::write(root.join("src/main.rs"), "").unwrap();
        fs::write(root.join("src/components/mod.rs"), "").unwrap();
        fs::write(root.join("tests/main.rs"), "").unwrap();

        let discovery = healthy_walk(root, &["main.rs", "mod.rs"], &["components"], &[]);

        assert_eq!(discovery.files["main.rs"].len(), 2);

        assert_eq!(
            discovery.files["mod.rs"],
            vec![PathBuf::from("src/components/mod.rs")]
        );

        assert_eq!(
            discovery.folders["components"],
            vec![PathBuf::from("src/components")]
        );
    }
    #[test]
    fn returns_error_when_root_does_not_exist() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("missing");

        let result = recurse_downwards(&root, &["Cargo.toml"], &["src"], &[]);

        assert!(result.is_err());
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_symlinks() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let outside = tempdir().unwrap();

        fs::create_dir_all(root.join("src/real")).unwrap();
        fs::write(root.join("depend.json"), "").unwrap();
        fs::write(root.join("src/real/depend.json"), "").unwrap();
        fs::write(outside.path().join("depend.json"), "").unwrap();
        std::os::unix::fs::symlink("real/depend.json", root.join("src/file-link.json")).unwrap();
        std::os::unix::fs::symlink("real", root.join("src/link")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("src/outside")).unwrap();
        // Back to the root: followed, it would repeat until the OS gives up.
        std::os::unix::fs::symlink("..", root.join("src/loop")).unwrap();

        let discovery = healthy_walk(root, &["depend.json", "file-link.json"], &["real"], &[]);

        let mut found = discovery.files["depend.json"].clone();
        found.sort();
        assert_eq!(
            found,
            vec![
                PathBuf::from("depend.json"),
                PathBuf::from("src/real/depend.json")
            ]
        );
        assert!(!discovery.files.contains_key("file-link.json"));
        assert_eq!(discovery.folders["real"], vec![PathBuf::from("src/real")]);
    }

    /// Only symlinks below the root are skipped: a root that is itself a
    /// symlink is read, and paths stay relative to the root as given.
    #[cfg(unix)]
    #[test]
    fn follows_a_symlinked_root() {
        let temp = tempdir().unwrap();
        fs::create_dir_all(temp.path().join("real/src")).unwrap();
        fs::write(temp.path().join("real/src/depend.json"), "").unwrap();
        let link = temp.path().join("link");
        std::os::unix::fs::symlink("real", &link).unwrap();

        let discovery = healthy_walk(&link, &["depend.json"], &[], &[]);

        assert_eq!(
            discovery.files["depend.json"],
            vec![PathBuf::from("src/depend.json")]
        );
    }

    #[test]
    fn returns_error_when_root_is_a_file() {
        let temp = tempdir().unwrap();
        let file = temp.path().join("file");
        fs::write(&file, "").unwrap();

        assert!(recurse_downwards(&file, &["depend.json"], &[], &[]).is_err());
    }

    // Each upward test uses its own file name, so a file of that name above
    // the temporary directory can't change the result.

    fn real(path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap()
    }

    #[test]
    fn upwards_finds_the_file_in_the_start_directory() {
        let temp = tempdir().unwrap();
        let start = temp.path().join("a/b");
        fs::create_dir_all(&start).unwrap();
        fs::write(start.join("recurse-upwards-start.marker"), "").unwrap();
        fs::write(temp.path().join("recurse-upwards-start.marker"), "").unwrap();

        let found = recurse_upwards(&start, "recurse-upwards-start.marker").unwrap();

        assert_eq!(found, Some(real(&start)));
    }

    #[test]
    fn upwards_returns_the_nearest_parent() {
        let temp = tempdir().unwrap();
        let start = temp.path().join("a/b/c");
        fs::create_dir_all(&start).unwrap();
        fs::write(temp.path().join("recurse-upwards-nearest.marker"), "").unwrap();
        fs::write(temp.path().join("a/recurse-upwards-nearest.marker"), "").unwrap();

        let found = recurse_upwards(&start, "recurse-upwards-nearest.marker").unwrap();

        assert_eq!(found, Some(real(&temp.path().join("a"))));
    }

    #[test]
    fn upwards_returns_none_when_no_directory_has_the_file() {
        let temp = tempdir().unwrap();
        let start = temp.path().join("a/b");
        fs::create_dir_all(&start).unwrap();

        let found = recurse_upwards(&start, "recurse-upwards-none.marker").unwrap();

        assert_eq!(found, None);
    }

    /// `a/b/..` is `a`. Walked lexically, its first parent would be `a/b`.
    #[test]
    fn upwards_resolves_the_start_before_walking() {
        let temp = tempdir().unwrap();
        fs::create_dir_all(temp.path().join("a/b")).unwrap();
        fs::write(temp.path().join("a/b/recurse-upwards-dotdot.marker"), "").unwrap();
        let start = temp.path().join("a/b/..");

        let found = recurse_upwards(&start, "recurse-upwards-dotdot.marker").unwrap();
        assert_eq!(found, None);

        fs::write(temp.path().join("a/recurse-upwards-dotdot.marker"), "").unwrap();

        let found = recurse_upwards(&start, "recurse-upwards-dotdot.marker").unwrap();
        assert_eq!(found, Some(real(&temp.path().join("a"))));
    }

    #[test]
    fn upwards_skips_a_directory_with_the_file_name() {
        let temp = tempdir().unwrap();
        let start = temp.path().join("a");
        fs::create_dir_all(start.join("recurse-upwards-dir.marker")).unwrap();
        fs::write(temp.path().join("recurse-upwards-dir.marker"), "").unwrap();

        let found = recurse_upwards(&start, "recurse-upwards-dir.marker").unwrap();

        assert_eq!(found, Some(real(temp.path())));
    }

    #[cfg(unix)]
    #[test]
    fn upwards_skips_a_symlinked_file() {
        let temp = tempdir().unwrap();
        let start = temp.path().join("a");
        fs::create_dir_all(&start).unwrap();
        fs::write(temp.path().join("recurse-upwards-link.marker"), "").unwrap();
        std::os::unix::fs::symlink(
            "../recurse-upwards-link.marker",
            start.join("recurse-upwards-link.marker"),
        )
        .unwrap();

        let found = recurse_upwards(&start, "recurse-upwards-link.marker").unwrap();

        assert_eq!(found, Some(real(temp.path())));
    }

    /// The start is resolved, so the parents walked are those of the real
    /// directory, not of the symlink.
    #[cfg(unix)]
    #[test]
    fn upwards_walks_the_real_parents_of_a_symlinked_start() {
        let temp = tempdir().unwrap();
        fs::create_dir_all(temp.path().join("real/project/src")).unwrap();
        fs::create_dir_all(temp.path().join("elsewhere")).unwrap();
        fs::write(
            temp.path().join("real/project/recurse-upwards-real.marker"),
            "",
        )
        .unwrap();
        fs::write(
            temp.path().join("elsewhere/recurse-upwards-real.marker"),
            "",
        )
        .unwrap();
        let link = temp.path().join("elsewhere/src");
        std::os::unix::fs::symlink(temp.path().join("real/project/src"), &link).unwrap();

        let found = recurse_upwards(&link, "recurse-upwards-real.marker").unwrap();

        assert_eq!(found, Some(real(&temp.path().join("real/project"))));
    }

    #[test]
    fn upwards_returns_error_for_a_missing_start() {
        let temp = tempdir().unwrap();

        let result = recurse_upwards(&temp.path().join("missing"), "recurse-upwards.marker");

        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn upwards_returns_error_when_start_is_a_file() {
        let temp = tempdir().unwrap();
        let file = temp.path().join("file");
        fs::write(&file, "").unwrap();

        let result = recurse_upwards(&file, "recurse-upwards.marker");

        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotADirectory);
    }

    /// A directory that can't be listed is reported, and the walk goes on.
    #[cfg(unix)]
    #[test]
    fn reports_an_unreadable_directory_and_keeps_walking() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("a")).unwrap();
        fs::write(root.join("a/depend.json"), "").unwrap();
        fs::create_dir_all(root.join("locked")).unwrap();
        fs::write(root.join("locked/depend.json"), "").unwrap();

        // Search allowed, listing not.
        let set_mode = |mode: u32| {
            fs::set_permissions(root.join("locked"), fs::Permissions::from_mode(mode)).unwrap();
        };
        set_mode(0o311);

        // As root, or with `CAP_DAC_OVERRIDE`, permissions don't stop reading.
        if fs::read_dir(root.join("locked")).is_ok() {
            set_mode(0o755);
            eprintln!("skipped: permissions don't prevent reading here (running as root?)");
            return;
        }

        let discovery = recurse_downwards(root, &["depend.json"], &[], &[]);

        // Restored before any assertion, so the tempdir can always be removed.
        set_mode(0o755);

        let discovery = discovery.unwrap();
        assert_eq!(
            discovery.files["depend.json"],
            vec![PathBuf::from("a/depend.json")]
        );
        let unreadable: Vec<_> = discovery
            .unreadable
            .iter()
            .map(|(path, error)| (path.clone(), error.kind()))
            .collect();
        assert_eq!(
            unreadable,
            vec![(PathBuf::from("locked"), io::ErrorKind::PermissionDenied)]
        );
    }

    /// Builds `root/chain/…`, a chain of real directories whose path is longer
    /// than any platform allows (over 8192 bytes; the limit is 4096 on Linux
    /// and 1024 on macOS), with `depend.json` at the bottom, and returns that
    /// file's path relative to `root`.
    ///
    /// No path given to the OS is long. Each segment of about 600 bytes is
    /// created through a short symlink at `root` (`l1`, `l2`, …) that leads to
    /// the end of the chain so far: `l1` is `chain/<segment>`, and each later
    /// one is the previous one plus a segment. About 14 of them, within the
    /// limit on symlinks followed in one lookup (40 on Linux, 32 on macOS).
    #[cfg(unix)]
    fn build_long_chain(root: &Path) -> PathBuf {
        let name = "d".repeat(100);
        let segment: PathBuf = std::iter::repeat_n(name.as_str(), 6).collect();

        let mut real_end = PathBuf::from("chain");
        let mut short_end = PathBuf::from("chain");
        let mut rung = 0;

        while root.join(&real_end).as_os_str().len() <= 8192 {
            fs::create_dir_all(root.join(&short_end).join(&segment)).unwrap();
            real_end.push(&segment);

            rung += 1;
            let link = format!("l{rung}");
            std::os::unix::fs::symlink(short_end.join(&segment), root.join(&link)).unwrap();
            short_end = PathBuf::from(link);
        }

        fs::write(root.join(&short_end).join("depend.json"), "").unwrap();
        real_end.join("depend.json")
    }

    /// An entry whose path is too long to inspect is reported, and the walk
    /// goes on. No permissions are involved, so this runs as root too. Where
    /// the limit falls depends on the platform, so the failing path isn't
    /// fixed: it is somewhere along the chain, above the marker.
    #[cfg(unix)]
    #[test]
    fn reports_an_entry_whose_path_is_too_long() {
        let temp = tempdir().unwrap();
        let root = temp.path().to_path_buf();

        // Each segment is created through a path of about the root plus 610
        // bytes, which must stay under macOS's 1024-byte limit.
        if root.as_os_str().len() > 300 {
            eprintln!("skipped: the temporary directory's path is unusually long");
            return;
        }

        fs::create_dir(root.join("top")).unwrap();
        fs::write(root.join("top/depend.json"), "").unwrap();
        let marker = build_long_chain(&root);

        let discovery = recurse_downwards(&root, &["depend.json"], &[], &[]).unwrap();

        // The symlinks aren't followed, so the marker isn't found through them.
        assert_eq!(
            discovery.files["depend.json"],
            vec![PathBuf::from("top/depend.json")]
        );
        assert_eq!(discovery.unreadable.len(), 1);
        let (path, error) = &discovery.unreadable[0];
        assert!(path.starts_with("chain"), "{}", path.display());
        assert!(
            marker.starts_with(path) && marker != *path,
            "{} is not above the marker",
            path.display()
        );
        assert_eq!(error.kind(), io::ErrorKind::InvalidFilename, "{error}");

        // A failure to remove the deep tree fails the test instead of leaking.
        temp.close().unwrap();
    }
}
