use std::path::{Component, Path, PathBuf};

/// The project-relative path a relative `specifier` names, taken lexically
/// from `source_directory` (project-relative) without touching the disk.
/// A query string or fragment is ignored. Returns `None` when the specifier
/// leaves the project root.
pub(super) fn lexical_target(source_directory: &Path, specifier: &str) -> Option<PathBuf> {
    let specifier = specifier.split(['?', '#']).next().unwrap_or_default();

    let mut target = PathBuf::new();

    for component in source_directory.join(specifier).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !target.pop() {
                    return None;
                }
            }
            Component::Normal(part) => target.push(part),
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }

    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_relative_specifiers() {
        let target = |directory: &str, specifier: &str| {
            lexical_target(Path::new(directory), specifier).map(|path| path.display().to_string())
        };

        assert_eq!(target("src/a", "./b.ts").as_deref(), Some("src/a/b.ts"));
        assert_eq!(target("src/a", "../b").as_deref(), Some("src/b"));
        assert_eq!(target("src/a", "./../a/./c/").as_deref(), Some("src/a/c"));
        assert_eq!(
            target("src", "./icon.svg?react").as_deref(),
            Some("src/icon.svg")
        );
        assert_eq!(target("src", "..").as_deref(), Some(""));
        assert_eq!(target("src", "../.."), None);
        assert_eq!(target("", "../x"), None);
    }
}
