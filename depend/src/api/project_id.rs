//! Turning paths into the ids the API uses, and finding a project by id.
//! Shared by every handler that names projects or project-relative paths.

use std::ffi::OsStr;
use std::fmt::Write;
use std::path::Path;

use crate::project::DiscoveredProject;

/// A relative path as an id: its components joined with `/` whatever the
/// platform, and `"."` for the empty path. Each component is percent-encoded
/// (`encode_component`), so distinct paths always get distinct ids
/// (`docs/doc.config-server-api.md`, *Paths in ids*).
pub(super) fn path_to_id(relative: &Path) -> String {
    let segments: Vec<String> = relative
        .components()
        .map(|component| encode_component(component.as_os_str()))
        .collect();

    if segments.is_empty() {
        ".".to_string()
    } else {
        segments.join("/")
    }
}

/// A path component as id text. Valid UTF-8 is kept, except `%`, which is
/// written `%25`; each byte that isn't valid UTF-8 is written `%XX` (uppercase
/// hex). Such a byte is never `0x25`, so the encoding is reversible.
fn encode_component(component: &OsStr) -> String {
    let mut encoded = String::new();

    for chunk in component.as_encoded_bytes().utf8_chunks() {
        for character in chunk.valid().chars() {
            if character == '%' {
                encoded.push_str("%25");
            } else {
                encoded.push(character);
            }
        }

        for byte in chunk.invalid() {
            // Writing to a `String` cannot fail.
            let _ = write!(encoded, "%{byte:02X}");
        }
    }

    encoded
}

/// The id of the absolute `path`: relative to `root`. `None` if `path` is not
/// under `root`: an id is never an absolute path.
pub(super) fn relative_id(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    Some(path_to_id(relative))
}

/// The id of `relative`, a path relative to the directory whose id is
/// `base`: `join_id("packages/a", "inner")` is `"packages/a/inner"`. Works on
/// ids only, never on the filesystem.
pub(super) fn join_id(base: &str, relative: &Path) -> String {
    let relative = path_to_id(relative);

    match (base, relative.as_str()) {
        (".", _) => relative,
        (_, ".") => base.to_string(),
        _ => format!("{base}/{relative}"),
    }
}

/// For display: the project directory's name, or `id` if it has none (the
/// filesystem root). Not unique and not an identifier.
pub(super) fn project_name(project: &DiscoveredProject, id: &str) -> String {
    project
        .root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| id.to_string())
}

/// The discovered project whose id (relative to `root`) is exactly `id`.
/// Ids are only compared, never joined onto a path, so an id such as `..` or
/// `/etc` matches nothing.
pub(super) fn find_project<'a>(
    root: &Path,
    projects: &'a [DiscoveredProject],
    id: &str,
) -> Option<&'a DiscoveredProject> {
    projects
        .iter()
        .find(|project| relative_id(root, &project.root).as_deref() == Some(id))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn project(root: &str) -> DiscoveredProject {
        DiscoveredProject {
            root: PathBuf::from(root),
            nested_roots: Vec::new(),
            parent: None,
        }
    }

    #[test]
    fn the_empty_path_is_dot() {
        assert_eq!(path_to_id(Path::new("")), ".");
        assert_eq!(path_to_id(Path::new("src/ui/view.ts")), "src/ui/view.ts");
    }

    #[test]
    fn valid_names_are_kept_except_percent() {
        assert_eq!(path_to_id(Path::new("src/été [1].ts")), "src/été [1].ts");
        assert_eq!(
            path_to_id(Path::new("src/50%/a%b.ts")),
            "src/50%25/a%25b.ts"
        );
    }

    #[cfg(unix)]
    #[test]
    fn invalid_bytes_are_percent_encoded() {
        use std::os::unix::ffi::OsStrExt;

        let path = |bytes: &[u8]| Path::new(OsStr::from_bytes(bytes)).to_path_buf();

        assert_eq!(path_to_id(&path(b"src/bad\xff/x.ts")), "src/bad%FF/x.ts");
        assert_eq!(path_to_id(&path(b"a\xc3\xa9\xfe")), "aé%FE");
    }

    /// The encoding is reversible, so no two of these get the same id: two
    /// invalid bytes, and a valid name spelling one of them.
    #[cfg(unix)]
    #[test]
    fn distinct_paths_get_distinct_ids() {
        use std::os::unix::ffi::OsStrExt;

        let ids: std::collections::BTreeSet<String> = [
            &b"src/bad\xff"[..],
            b"src/bad\xfe",
            b"src/bad%FF",
            b"src/bad%25FF",
        ]
        .into_iter()
        .map(|bytes| path_to_id(Path::new(OsStr::from_bytes(bytes))))
        .collect();

        assert_eq!(ids.len(), 4, "{ids:?}");
    }

    #[test]
    fn relative_id_is_relative_and_slash_separated() {
        let root = PathBuf::from("/work");

        assert_eq!(relative_id(&root, Path::new("/work")).as_deref(), Some("."));
        assert_eq!(
            relative_id(&root, Path::new("/work/a/b")).as_deref(),
            Some("a/b")
        );
    }

    #[test]
    fn relative_id_is_none_outside_the_root() {
        let root = PathBuf::from("/work");

        assert_eq!(relative_id(&root, Path::new("/elsewhere/a")), None);
        assert_eq!(relative_id(&root, Path::new("/workshop")), None);
    }

    #[test]
    fn join_id_appends_to_a_base_id() {
        assert_eq!(join_id(".", Path::new("packages/a")), "packages/a");
        assert_eq!(
            join_id("packages/a", Path::new("inner")),
            "packages/a/inner"
        );
        assert_eq!(join_id("packages/a", Path::new("")), "packages/a");
        assert_eq!(join_id(".", Path::new("")), ".");
    }

    #[test]
    fn find_project_matches_ids_exactly() {
        let root = PathBuf::from("/work");
        let projects = [project("/work"), project("/work/packages/a")];

        assert_eq!(
            find_project(&root, &projects, ".").map(|p| &p.root),
            Some(&PathBuf::from("/work"))
        );
        assert_eq!(
            find_project(&root, &projects, "packages/a").map(|p| &p.root),
            Some(&PathBuf::from("/work/packages/a"))
        );

        for id in [
            "",
            "packages",
            "packages/a/",
            "./packages/a",
            "..",
            "../work",
            "/work",
            "/etc",
        ] {
            assert!(find_project(&root, &projects, id).is_none(), "{id:?}");
        }
    }
}
