mod gather_paths;

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

use crate::dependencies::{
    process_source::{FileData, is_source_file, process_source},
    project_source::gather_paths::gather_paths,
};

#[derive(Debug)]
pub struct ProjectSourceData {
    pub files: HashMap<PathBuf, FileData>,
    pub folders: Vec<PathBuf>,
}

/// Only supported source files become entries in `files`; other files are
/// neither read nor part of the graph.
///
/// A source file that can't be read (for example because it is not valid
/// UTF-8) is still in scope: it stays an entry, with no imports, and the
/// failure is logged.
pub(super) fn build_project_source_data(
    root: &Path,
    exclusions: &[&str],
    excluded_paths: &[PathBuf],
) -> io::Result<ProjectSourceData> {
    let paths = gather_paths(root, exclusions, excluded_paths)?;

    let mut project_data = ProjectSourceData {
        files: HashMap::new(),
        folders: paths.folders,
    };

    for path in paths.files.into_iter().filter(|path| is_source_file(path)) {
        let data = match process_file(root, &path) {
            Ok(data) => data,
            Err(error) => {
                log::warn!(
                    "Failed to read {}: {error}. It stays in the graph without its imports.",
                    path.display()
                );
                FileData::default()
            }
        };

        project_data.files.insert(path, data);
    }
    Ok(project_data)
}

fn process_file(root: &Path, relative_path: &Path) -> io::Result<FileData> {
    let absolute_path = root.join(relative_path);
    let source = std::fs::read_to_string(absolute_path)?;

    Ok(process_source(&source, relative_path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn includes_only_source_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        fs::create_dir_all(root.join("src")).unwrap();
        for file in [
            "src/a.js",
            "src/b.jsx",
            "src/c.ts",
            "src/d.tsx",
            "src/e.mjs",
            "src/f.cts",
            "src/styles.css",
            "src/data.json",
            "README.md",
        ] {
            fs::write(root.join(file), "").unwrap();
        }

        let project_data = build_project_source_data(root, &[], &[]).unwrap();

        let mut files: Vec<_> = project_data.files.keys().cloned().collect();
        files.sort();

        assert_eq!(
            files,
            [
                "src/a.js",
                "src/b.jsx",
                "src/c.ts",
                "src/d.tsx",
                "src/e.mjs",
                "src/f.cts"
            ]
            .map(PathBuf::from)
        );
        assert_eq!(project_data.folders, vec![PathBuf::from("src")]);
    }

    #[test]
    fn keeps_unreadable_source_files_without_imports() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();

        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/main.ts"), "import { b } from \"./bad\";").unwrap();
        fs::write(
            root.join("src/bad.ts"),
            b"import { x } from \"./x\";\n\xff\xfe",
        )
        .unwrap();

        let project_data = build_project_source_data(root, &[], &[]).unwrap();

        assert_eq!(
            project_data.files.get(Path::new("src/bad.ts")),
            Some(&FileData::default())
        );
        assert_eq!(
            project_data.files[Path::new("src/main.ts")]
                .dependencies
                .len(),
            1
        );
    }
}
