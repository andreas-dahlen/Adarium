use std::{
    io,
    path::{Path, PathBuf},
};

/// Something the source-tree stage couldn't process. `path` is relative to
/// the project root, like the graph's nodes; the root itself is the empty
/// path.
#[derive(Debug)]
pub struct SourceTreeProblem {
    pub path: PathBuf,
    pub kind: SourceTreeProblemKind,
}

/// What actually happened, not what the path is assumed to be: an entry
/// whose type couldn't be determined isn't called a file or a directory.
#[derive(Debug)]
pub enum SourceTreeProblemKind {
    /// A directory below the root couldn't be listed. Nothing is inferred
    /// about its contents.
    DirectoryNotListed(io::Error),
    /// Listing a directory failed after it had started, so some of its
    /// entries may be missing. The path is the directory's.
    ListingInterrupted(io::Error),
    /// An entry's type couldn't be determined, so it was skipped.
    EntryNotInspected(io::Error),
    /// A source file couldn't be read. It stays a node without imports.
    FileNotRead(io::Error),
    /// A source file found by the walk no longer existed when it was read
    /// (`NotFound`). It stays a node without imports.
    FileDisappeared(io::Error),
    /// A source file isn't valid UTF-8 (`InvalidData`). It isn't decoded
    /// lossily; it stays a node without imports.
    FileNotUtf8(io::Error),
    /// A resolved import target that the walk didn't find. It is added as a
    /// node without imports, though it was never read.
    MissedByWalk,
}

/// The warning line for `problem`, naming its path under `root`.
pub(super) fn describe_source_tree_problem(root: &Path, problem: &SourceTreeProblem) -> String {
    let path = if problem.path.as_os_str().is_empty() {
        root.to_path_buf()
    } else {
        root.join(&problem.path)
    };
    let path = path.display();

    match &problem.kind {
        SourceTreeProblemKind::DirectoryNotListed(error) => {
            format!(
                "Could not list directory {path}: {error}. The files below it are not analysed."
            )
        }
        SourceTreeProblemKind::ListingInterrupted(error) => format!(
            "Listing directory {path} stopped partway: {error}. Some files below it may not be analysed."
        ),
        SourceTreeProblemKind::EntryNotInspected(error) => {
            format!("Could not determine the type of {path}: {error}. It is skipped.")
        }
        SourceTreeProblemKind::FileNotRead(error) => {
            format!("Could not read {path}: {error}. It stays in the graph without its imports.")
        }
        SourceTreeProblemKind::FileDisappeared(error) => format!(
            "{path} no longer existed when it was read: {error}. It stays in the graph without its imports."
        ),
        SourceTreeProblemKind::FileNotUtf8(error) => format!(
            "Could not read {path} as UTF-8: {error}. It stays in the graph without its imports."
        ),
        SourceTreeProblemKind::MissedByWalk => format!(
            "{path} was not found by the source walk but is imported; it is added to the graph without its imports."
        ),
    }
}

/// Each record as `(path, variant, error kind)`, for assertions: `io::Error`
/// can't be compared, and its message is the OS's.
#[cfg(test)]
pub(super) fn summarise(
    problems: &[SourceTreeProblem],
) -> Vec<(String, &'static str, Option<io::ErrorKind>)> {
    problems
        .iter()
        .map(|problem| {
            let (variant, error) = match &problem.kind {
                SourceTreeProblemKind::DirectoryNotListed(error) => {
                    ("DirectoryNotListed", Some(error))
                }
                SourceTreeProblemKind::ListingInterrupted(error) => {
                    ("ListingInterrupted", Some(error))
                }
                SourceTreeProblemKind::EntryNotInspected(error) => {
                    ("EntryNotInspected", Some(error))
                }
                SourceTreeProblemKind::FileNotRead(error) => ("FileNotRead", Some(error)),
                SourceTreeProblemKind::FileDisappeared(error) => ("FileDisappeared", Some(error)),
                SourceTreeProblemKind::FileNotUtf8(error) => ("FileNotUtf8", Some(error)),
                SourceTreeProblemKind::MissedByWalk => ("MissedByWalk", None),
            };
            (
                problem.path.display().to_string(),
                variant,
                error.map(io::Error::kind),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error() -> io::Error {
        io::Error::other("the cause")
    }

    #[test]
    fn each_problem_is_one_line_naming_its_path_and_cause() {
        let root = Path::new("/project");
        let kinds = [
            SourceTreeProblemKind::DirectoryNotListed(error()),
            SourceTreeProblemKind::ListingInterrupted(error()),
            SourceTreeProblemKind::EntryNotInspected(error()),
            SourceTreeProblemKind::FileNotRead(error()),
            SourceTreeProblemKind::FileDisappeared(error()),
            SourceTreeProblemKind::FileNotUtf8(error()),
            SourceTreeProblemKind::MissedByWalk,
        ];

        let mut messages = Vec::new();
        for kind in kinds {
            let has_error = !matches!(kind, SourceTreeProblemKind::MissedByWalk);
            let problem = SourceTreeProblem {
                path: PathBuf::from("src/a"),
                kind,
            };
            let message = describe_source_tree_problem(root, &problem);

            assert!(!message.contains('\n'), "{message}");
            assert!(message.contains("/project/src/a"), "{message}");
            assert!(!message.contains("directory entry"), "{message}");
            if has_error {
                assert!(message.contains("the cause"), "{message}");
            }
            messages.push(message);
        }

        // A listing that never started and one that stopped partway say
        // different things.
        assert_ne!(messages[0], messages[1]);
    }

    #[test]
    fn the_root_is_named_by_its_own_path() {
        let problem = SourceTreeProblem {
            path: PathBuf::new(),
            kind: SourceTreeProblemKind::ListingInterrupted(error()),
        };

        let message = describe_source_tree_problem(Path::new("/project"), &problem);

        assert!(
            message.starts_with("Listing directory /project stopped partway"),
            "{message}"
        );
    }
}
