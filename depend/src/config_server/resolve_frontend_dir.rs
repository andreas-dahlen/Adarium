use std::path::PathBuf;

/// The file that marks a directory as a built frontend.
const FRONTEND_ENTRY_FILE: &str = "index.html";

/// Directories that may hold the built frontend, in order of precedence.
///
/// 1. `<executable directory>/frontend`, the distribution layout.
/// 2. `<CARGO_MANIFEST_DIR>/staging`, the Vite output in this repository.
///    Debug builds only, so a release binary never looks at a path from the
///    machine it was built on.
pub(super) fn frontend_dir_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    match std::env::current_exe() {
        Ok(executable) => {
            if let Some(executable_dir) = executable.parent() {
                candidates.push(executable_dir.join("frontend"));
            }
        }
        Err(error) => {
            log::warn!("could not locate the depend executable: {error}");
        }
    }

    #[cfg(debug_assertions)]
    candidates.push(PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/staging"
    )));

    candidates
}

/// Returns the first candidate that contains `index.html` as a file.
pub(super) fn find_frontend_dir(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates
        .iter()
        .find(|candidate| candidate.join(FRONTEND_ENTRY_FILE).is_file())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn frontend_dir(parent: &Path, name: &str) -> PathBuf {
        let dir = parent.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FRONTEND_ENTRY_FILE), "<!doctype html>").unwrap();
        dir
    }

    fn empty_dir(parent: &Path, name: &str) -> PathBuf {
        let dir = parent.join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn selects_a_candidate_containing_index_html() {
        let temp = tempfile::tempdir().unwrap();
        let frontend = frontend_dir(temp.path(), "frontend");

        assert_eq!(
            find_frontend_dir(std::slice::from_ref(&frontend)),
            Some(frontend)
        );
    }

    #[test]
    fn skips_a_candidate_without_index_html() {
        let temp = tempfile::tempdir().unwrap();
        let empty = empty_dir(temp.path(), "frontend");
        let staging = frontend_dir(temp.path(), "staging");

        assert_eq!(find_frontend_dir(&[empty, staging.clone()]), Some(staging));
    }

    #[test]
    fn first_valid_candidate_wins() {
        let temp = tempfile::tempdir().unwrap();
        let frontend = frontend_dir(temp.path(), "frontend");
        let staging = frontend_dir(temp.path(), "staging");

        assert_eq!(
            find_frontend_dir(&[frontend.clone(), staging]),
            Some(frontend)
        );
    }

    #[test]
    fn skips_a_missing_candidate() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("does-not-exist");
        let staging = frontend_dir(temp.path(), "staging");

        assert_eq!(
            find_frontend_dir(&[missing, staging.clone()]),
            Some(staging)
        );
    }

    #[test]
    fn returns_none_without_candidates() {
        assert_eq!(find_frontend_dir(&[]), None);
    }

    #[test]
    fn returns_none_when_no_candidate_has_index_html() {
        let temp = tempfile::tempdir().unwrap();
        let empty = empty_dir(temp.path(), "frontend");
        let missing = temp.path().join("staging");

        assert_eq!(find_frontend_dir(&[empty, missing]), None);
    }

    #[test]
    fn skips_a_candidate_that_is_a_file() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("frontend");
        fs::write(&file, "not a directory").unwrap();

        assert_eq!(find_frontend_dir(&[file]), None);
    }

    #[test]
    fn skips_a_candidate_whose_index_html_is_a_directory() {
        let temp = tempfile::tempdir().unwrap();
        let frontend = empty_dir(temp.path(), "frontend");
        fs::create_dir(frontend.join(FRONTEND_ENTRY_FILE)).unwrap();

        assert_eq!(find_frontend_dir(&[frontend]), None);
    }

    #[test]
    fn executable_directory_is_the_first_candidate() {
        let executable_dir = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();

        let candidates = frontend_dir_candidates();

        assert_eq!(candidates.first(), Some(&executable_dir.join("frontend")));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn debug_builds_fall_back_to_staging() {
        let staging = Path::new(env!("CARGO_MANIFEST_DIR")).join("staging");

        let candidates = frontend_dir_candidates();

        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates.last(), Some(&staging));
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn release_builds_only_check_the_executable_directory() {
        assert_eq!(frontend_dir_candidates().len(), 1);
    }
}
