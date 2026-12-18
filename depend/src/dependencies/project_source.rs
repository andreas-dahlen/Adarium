use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

use crate::dependencies::{
    describe_source_tree_problem::{SourceTreeProblem, SourceTreeProblemKind},
    gather_paths::{ProjectPaths, gather_paths},
    parse_dependencies::{ParsedFile, is_source_file, parse_dependencies},
};

#[derive(Debug)]
pub struct ProjectSources {
    pub files: BTreeMap<PathBuf, ParsedFile>,
    /// The walk's problems, followed by the source files that couldn't be
    /// read.
    pub problems: Vec<SourceTreeProblem>,
}

/// Only supported source files become entries in `files`; other files are
/// neither read nor part of the graph.
pub(super) fn build_project_source_data(
    root: &Path,
    exclusions: &[String],
    excluded_paths: &[PathBuf],
) -> io::Result<ProjectSources> {
    let paths = gather_paths(root, exclusions, excluded_paths)?;

    Ok(read_source_files(root, paths))
}

/// Reads and parses every source file in `paths`. A source file that can't
/// be read (for example because it is not valid UTF-8) is still in scope: it
/// stays an entry, with no imports, and the failure is recorded in
/// `problems`.
pub(super) fn read_source_files(root: &Path, paths: ProjectPaths) -> ProjectSources {
    let ProjectPaths {
        files: walked,
        mut problems,
    } = paths;
    let mut files = BTreeMap::new();

    for path in walked.into_iter().filter(|path| is_source_file(path)) {
        let data = match process_file(root, &path) {
            Ok(data) => data,
            Err(error) => {
                problems.push(SourceTreeProblem {
                    path: path.clone(),
                    kind: read_problem(error),
                });
                ParsedFile::default()
            }
        };

        files.insert(path, data);
    }

    ProjectSources { files, problems }
}

fn read_problem(error: io::Error) -> SourceTreeProblemKind {
    match error.kind() {
        io::ErrorKind::NotFound => SourceTreeProblemKind::FileDisappeared(error),
        io::ErrorKind::InvalidData => SourceTreeProblemKind::FileNotUtf8(error),
        _ => SourceTreeProblemKind::FileNotRead(error),
    }
}

fn process_file(root: &Path, relative_path: &Path) -> io::Result<ParsedFile> {
    let absolute_path = root.join(relative_path);
    let source = std::fs::read_to_string(absolute_path)?;

    Ok(parse_dependencies(&source, relative_path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dependencies::describe_source_tree_problem::summarise;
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
        // Files that aren't source files are left out on purpose.
        assert!(project_data.problems.is_empty());
    }

    /// UTF-8 is the supported encoding: other contents aren't decoded
    /// lossily. The file stays an entry without imports, and the record, not
    /// the empty entry, says it wasn't read.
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
        // A UTF-16 file with its byte-order mark.
        let mut utf16 = vec![0xff, 0xfe];
        for unit in "import { y } from \"./y\";".encode_utf16() {
            utf16.extend(unit.to_le_bytes());
        }
        fs::write(root.join("src/utf16.ts"), utf16).unwrap();

        let project_data = build_project_source_data(root, &[], &[]).unwrap();

        for path in ["src/bad.ts", "src/utf16.ts"] {
            assert_eq!(
                project_data.files.get(Path::new(path)),
                Some(&ParsedFile::default())
            );
        }
        assert_eq!(
            project_data.files[Path::new("src/main.ts")]
                .dependencies
                .len(),
            1
        );
        // In walk order here: `build_graph` sorts the records.
        let mut problems = summarise(&project_data.problems);
        problems.sort();
        assert_eq!(
            problems,
            [
                (
                    "src/bad.ts".to_string(),
                    "FileNotUtf8",
                    Some(io::ErrorKind::InvalidData)
                ),
                (
                    "src/utf16.ts".to_string(),
                    "FileNotUtf8",
                    Some(io::ErrorKind::InvalidData)
                ),
            ]
        );
    }

    /// A walked file that is gone when it is read keeps a reason of its own,
    /// distinct from a file that exists but can't be read.
    #[test]
    fn a_file_gone_before_it_is_read_is_recorded_as_disappeared() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/gone.ts"), "import './a';").unwrap();

        let paths = gather_paths(root, &[], &[]).unwrap();
        fs::remove_file(root.join("src/gone.ts")).unwrap();

        let project_data = read_source_files(root, paths);

        assert_eq!(
            project_data.files.get(Path::new("src/gone.ts")),
            Some(&ParsedFile::default())
        );
        assert_eq!(
            summarise(&project_data.problems),
            [(
                "src/gone.ts".to_string(),
                "FileDisappeared",
                Some(io::ErrorKind::NotFound)
            )]
        );
    }
}
