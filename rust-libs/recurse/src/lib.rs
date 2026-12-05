use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Default)]
pub struct Discovery {
    pub files: HashMap<String, Vec<PathBuf>>,
    pub folders: HashMap<String, Vec<PathBuf>>,
}

impl Discovery {
    fn merge(&mut self, other: Discovery) {
        for (name, paths) in other.files {
            self.files.entry(name).or_default().extend(paths);
        }

        for (name, paths) in other.folders {
            self.folders.entry(name).or_default().extend(paths);
        }
    }

    fn merge_parallel(discoveries: impl ParallelIterator<Item = Discovery>) -> Discovery {
        discoveries.reduce(Self::default, |mut left, right| {
            left.merge(right);
            left
        })
    }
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
    let Ok(metadata) = fs::symlink_metadata(current) else {
        return discovery;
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

    let Ok(entries) = fs::read_dir(current) else {
        return discovery;
    };

    let paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();

    let children = paths
        .into_par_iter()
        .map(|path| load_node(&path, root, file_names, folder_names, excluded_folders));

    discovery.merge(Discovery::merge_parallel(children));

    discovery
}

/// Finds the files named in `file_names` and the folders named in
/// `folder_names` under `root`, skipping folders named in `excluded_folders`.
/// Paths are relative to `root`. Symlinks are not followed: a symlinked file
/// or folder is neither matched nor searched.
pub fn discover(
    root: &Path,
    file_names: &[&str],
    folder_names: &[&str],
    excluded_folders: &[&str],
) -> io::Result<Discovery> {
    let entries = fs::read_dir(root)?;

    let paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();

    let discoveries = paths
        .into_par_iter()
        .map(|path| load_node(&path, root, file_names, folder_names, excluded_folders));

    Ok(Discovery::merge_parallel(discoveries))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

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

        let discovery = discover(
            root,
            &["Cargo.toml", "main.rs", "Button.vue"],
            &["src", "components", "tests"],
            &["node_modules"],
        )
        .unwrap();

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

        let discovery = discover(
            root,
            &["package.json", "main.rs"],
            &["node_modules", "package", "src"],
            &["node_modules"],
        )
        .unwrap();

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

        let discovery = discover(root, &["main.rs", "mod.rs"], &["components"], &[]).unwrap();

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

        let result = discover(&root, &["Cargo.toml"], &["src"], &[]);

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

        let discovery = discover(root, &["depend.json", "file-link.json"], &["real"], &[]).unwrap();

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
}
