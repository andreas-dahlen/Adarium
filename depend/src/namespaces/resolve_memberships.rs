use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::config::NamespaceDeclaration;

#[derive(Debug, Clone, Default)]
pub struct NamespaceMembership {
    file: Option<String>,
    folder: Option<String>,
}

impl NamespaceMembership {
    /// A membership with the given slots, for tests in other components.
    #[cfg(test)]
    pub(crate) fn new(file: Option<&str>, folder: Option<&str>) -> Self {
        Self {
            file: file.map(str::to_owned),
            folder: folder.map(str::to_owned),
        }
    }

    pub fn is_none(&self) -> bool {
        self.file.is_none() && self.folder.is_none()
    }
    pub fn non_empty(&self) -> Option<Self> {
        if self.is_none() {
            None
        } else {
            Some(self.clone())
        }
    }

    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }

    pub fn folder(&self) -> Option<&str> {
        self.folder.as_deref()
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.file
            .iter()
            .chain(self.folder.iter())
            .map(String::as_str)
    }
}

pub(super) fn resolve_memberships(
    folders: &[NamespaceDeclaration],
    files: &[NamespaceDeclaration],
    file_paths: &[PathBuf],
) -> Result<HashMap<PathBuf, NamespaceMembership>, globset::Error> {
    let prelim_folders = compile_declarations(folders)?;
    let prelim_files = compile_declarations(files)?;

    Ok(resolve_file_priority(
        file_paths,
        &prelim_files,
        &prelim_folders,
    ))
}

/// The folder namespace of each directory in `directories`, from the `folders`
/// declarations only. Presentation data: it never takes part in namespace
/// edges or rule evaluation, and says nothing about the directory's files.
///
/// A directory is matched exactly like the folder part of a file's
/// membership: its own relative path against the same globs, the last
/// matching declaration winning. Directories without one are absent.
pub fn resolve_folder_memberships(
    folders: &[NamespaceDeclaration],
    directories: &[&Path],
) -> Result<HashMap<PathBuf, String>, globset::Error> {
    let prelim_folders = compile_declarations(folders)?;

    Ok(directories
        .iter()
        .filter_map(|&directory| {
            last_match(directory, &prelim_folders)
                .map(|namespace| (directory.to_path_buf(), namespace.clone()))
        })
        .collect())
}

fn resolve_file_priority(
    file_paths: &[PathBuf],
    prelim_files: &[(String, GlobSet)],
    prelim_folders: &[(String, GlobSet)],
) -> HashMap<PathBuf, NamespaceMembership> {
    let mut resolved = HashMap::new();

    for path in file_paths {
        let file_ownership = NamespaceMembership {
            file: last_match(path, prelim_files).cloned(),
            folder: last_match(path, prelim_folders).cloned(),
        };
        if file_ownership.file.is_none() && file_ownership.folder.is_none() {
            continue;
        }
        resolved.insert(path.clone(), file_ownership);
    }

    resolved
}

/// Each declaration's namespace with its patterns compiled, in declaration order.
fn compile_declarations(
    declarations: &[NamespaceDeclaration],
) -> Result<Vec<(String, GlobSet)>, globset::Error> {
    declarations
        .iter()
        .map(|declaration| {
            Ok((
                declaration.namespace.clone(),
                build_glob_set(&declaration.patterns)?,
            ))
        })
        .collect()
}

/// The namespace of the last declaration whose patterns match `path`: the
/// last matching declaration wins (`docs/doc.design.md`, *Pattern Ownership*).
fn last_match<'a>(path: &Path, declarations: &'a [(String, GlobSet)]) -> Option<&'a String> {
    declarations
        .iter()
        .rev()
        .find(|(_, glob_set)| glob_set.is_match(path))
        .map(|(namespace, _)| namespace)
}

fn build_glob_set(patterns: &[String]) -> Result<GlobSet, globset::Error> {
    let mut builder = GlobSetBuilder::new();

    for pattern in patterns {
        builder.add(compile_glob(pattern)?);
    }

    builder.build()
}

/// Compiles one pattern. The one place the glob options are chosen (all
/// defaults), shared by matching and by `check_declarations`, so a pattern the
/// check accepts always compiles here.
pub(super) fn compile_glob(pattern: &str) -> Result<Glob, globset::Error> {
    Glob::new(pattern)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration(namespace: &str, patterns: &[&str]) -> NamespaceDeclaration {
        NamespaceDeclaration {
            namespace: namespace.to_string(),
            patterns: patterns.iter().map(|pattern| pattern.to_string()).collect(),
        }
    }

    /// The folder namespace of each directory, `None` where none matches.
    fn folder_namespaces(
        folders: &[NamespaceDeclaration],
        directories: &[&str],
    ) -> Vec<Option<String>> {
        let paths: Vec<&Path> = directories.iter().map(Path::new).collect();
        let resolved = resolve_folder_memberships(folders, &paths).unwrap();

        paths
            .iter()
            .map(|path| resolved.get(*path).cloned())
            .collect()
    }

    fn some(namespace: &str) -> Option<String> {
        Some(namespace.to_string())
    }

    /// `X/**` matches what is below `X`, never `X` itself.
    #[test]
    fn a_recursive_suffix_does_not_match_its_anchor_directory() {
        let folders = [declaration("ui", &["src/ui/**"])];

        assert_eq!(
            folder_namespaces(&folders, &["src/ui", "src/ui/components", "src/ui/a/b"]),
            [None, some("ui"), some("ui")]
        );
    }

    /// With the default options `*` crosses `/`, so `X/*` behaves like `X/**`.
    #[test]
    fn a_trailing_star_crosses_separators_and_does_not_match_its_anchor() {
        let folders = [declaration("ui", &["src/ui/*"])];
        assert_eq!(
            folder_namespaces(&folders, &["src/ui", "src/ui/a", "src/ui/a/b"]),
            [None, some("ui"), some("ui")]
        );

        let folders = [declaration("src", &["src/*"])];
        assert_eq!(
            folder_namespaces(&folders, &["src", "src/ui", "src/ui/components"]),
            [None, some("src"), some("src")]
        );
    }

    #[test]
    fn a_literal_pattern_matches_only_that_directory() {
        let folders = [declaration("ui", &["src/ui"])];

        assert_eq!(
            folder_namespaces(&folders, &["src/ui", "src", "src/ui/components"]),
            [some("ui"), None, None]
        );
    }

    /// Directories are matched without a trailing separator.
    #[test]
    fn a_pattern_with_a_trailing_separator_matches_no_directory() {
        let folders = [declaration("ui", &["src/ui/"])];

        assert_eq!(folder_namespaces(&folders, &["src/ui"]), [None]);
    }

    /// A trailing separator matches nothing, except in a pattern made only of
    /// `**` components, which matches every path (`globset`'s special case
    /// for `**`). `check_declarations` relies on this exception.
    #[test]
    fn only_recursive_components_match_every_path_despite_a_trailing_separator() {
        let paths = ["src", "src/ui", "a.ts"];

        for pattern in ["**/", "**/**/"] {
            let folders = [declaration("all", &[pattern])];
            assert_eq!(
                folder_namespaces(&folders, &paths),
                [some("all"), some("all"), some("all")],
                "{pattern}"
            );
        }
        for pattern in ["src/**/", "*/**/", "**/*/"] {
            let folders = [declaration("none", &[pattern])];
            assert_eq!(
                folder_namespaces(&folders, &paths),
                [None, None, None],
                "{pattern}"
            );
        }
    }

    #[test]
    fn a_directory_and_its_contents_need_two_patterns() {
        let folders = [declaration("ui", &["src/ui", "src/ui/**"])];

        assert_eq!(
            folder_namespaces(&folders, &["src/ui", "src/ui/components", "src"]),
            [some("ui"), some("ui"), None]
        );
    }

    /// `empty_alternates` stays off, so an empty alternative is dropped and
    /// `src/ui{,/**}` does not match `src/ui`.
    #[test]
    fn an_empty_alternative_does_not_match_the_anchor() {
        let folders = [declaration("ui", &["src/ui{,/**}"])];

        assert_eq!(
            folder_namespaces(&folders, &["src/ui", "src/ui/components"]),
            [None, some("ui")]
        );
    }

    #[test]
    fn a_recursive_prefix_matches_the_name_at_any_depth() {
        let folders = [declaration("ui", &["**/ui"])];

        assert_eq!(
            folder_namespaces(&folders, &["ui", "a/ui", "a/b/ui", "a/uix", "a/ui/b"]),
            [some("ui"), some("ui"), some("ui"), None, None]
        );
    }

    #[test]
    fn the_last_matching_declaration_wins() {
        let folders = [
            declaration("a", &["src/**"]),
            declaration("b", &["src/ui/**"]),
        ];
        assert_eq!(
            folder_namespaces(&folders, &["src/ui/x", "src/db"]),
            [some("b"), some("a")]
        );

        let folders = [
            declaration("b", &["src/ui/**"]),
            declaration("a", &["src/**"]),
        ];
        assert_eq!(
            folder_namespaces(&folders, &["src/ui/x", "src/db"]),
            [some("a"), some("a")]
        );
    }

    #[test]
    fn unmatched_directories_are_absent() {
        let folders = [declaration("ui", &["src/ui/**"])];
        let resolved =
            resolve_folder_memberships(&folders, &[Path::new("src"), Path::new("lib")]).unwrap();

        assert!(resolved.is_empty());
    }

    #[test]
    fn an_invalid_pattern_is_an_error() {
        let folders = [declaration("ui", &["src/[ui"])];

        assert!(resolve_folder_memberships(&folders, &[Path::new("src")]).is_err());
    }

    /// One policy: a directory gets the namespace a file at the same path
    /// gets from the `folders` declarations.
    #[test]
    fn directories_match_like_the_folder_part_of_file_memberships() {
        let folders = [
            declaration("all", &["**"]),
            declaration("src", &["src/*"]),
            declaration("ui", &["src/ui", "src/ui/**"]),
            declaration("named", &["**/db"]),
        ];
        let paths = [
            "src",
            "src/ui",
            "src/ui/a/b",
            "src/db",
            "lib",
            "lib/db",
            "src/uix",
        ];

        let file_paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        let files = resolve_memberships(&folders, &[], &file_paths).unwrap();

        let as_files: Vec<Option<String>> = file_paths
            .iter()
            .map(|path| files.get(path).and_then(|m| m.folder().map(String::from)))
            .collect();

        assert_eq!(folder_namespaces(&folders, &paths), as_files);
    }

    #[test]
    fn file_memberships_combine_the_last_match_of_each_collection() {
        let folders = [
            declaration("app", &["src/**"]),
            declaration("ui", &["src/ui/**"]),
        ];
        let files = [
            declaration("main", &["src/*.ts"]),
            declaration("view", &["src/ui/view.ts"]),
        ];
        let file_paths = [
            "src/main.ts",
            "src/ui/view.ts",
            "src/ui/other.ts",
            "lib/x.ts",
        ]
        .map(PathBuf::from);

        let resolved = resolve_memberships(&folders, &files, &file_paths).unwrap();

        let membership = |path: &str| {
            resolved
                .get(Path::new(path))
                .map(|m| (m.file().map(String::from), m.folder().map(String::from)))
        };

        assert_eq!(membership("src/main.ts"), Some((some("main"), some("app"))));
        // `src/*.ts` also matches it (`*` crosses `/`), but `view` is declared last.
        assert_eq!(
            membership("src/ui/view.ts"),
            Some((some("view"), some("ui")))
        );
        assert_eq!(
            membership("src/ui/other.ts"),
            Some((some("main"), some("ui")))
        );
        assert_eq!(membership("lib/x.ts"), None);
    }
}
