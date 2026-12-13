use std::path::{Component, Path, PathBuf};

/// Whether `relative_path` lies in an excluded part of the tree: any of its
/// components equals one of the `exclusions` names. This is the rule the
/// source walk applies to every directory and file it visits.
///
/// `relative_path` must be relative to the project root. The root's own
/// location never counts, so a root inside a directory named `build` is not
/// excluded.
///
/// The one exclusion rule for the source walk, the resolver and
/// `project::excludes_path`.
pub fn has_excluded_component(relative_path: &Path, exclusions: &[String]) -> bool {
    relative_path.components().any(|component| match component {
        Component::Normal(name) => exclusions
            .iter()
            .any(|pattern| name.to_str() == Some(pattern.as_str())),
        _ => false,
    })
}

/// The first of `nested_roots` that contains `relative_path`: the root
/// itself or anything beneath it, compared by whole components, so
/// `packages/child-2` is not inside `packages/child`. Both paths are relative
/// to the same project root. Slice order decides between roots that nest, so
/// a caller passing sorted roots gets the outermost one.
///
/// The one nested-root rule for the source walk, the resolver and
/// `project::owns_path`.
pub fn nested_root_containing<'a>(
    relative_path: &Path,
    nested_roots: &'a [PathBuf],
) -> Option<&'a PathBuf> {
    nested_roots
        .iter()
        .find(|root| relative_path.starts_with(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_any_whole_component() {
        let exclusions = ["generated", "fixture.ts"].map(String::from);
        let excluded = |path: &str| has_excluded_component(Path::new(path), &exclusions);

        assert!(excluded("generated"));
        assert!(excluded("src/generated"));
        assert!(excluded("src/generated/api.ts"));
        assert!(excluded("src/fixture.ts"));

        assert!(!excluded("src/generated-old/api.ts"));
        assert!(!excluded("src/my-generated/api.ts"));
        assert!(!excluded("src/fixture.tsx"));
        assert!(!excluded("src/main.ts"));
    }

    #[test]
    fn an_empty_path_is_not_excluded() {
        assert!(!has_excluded_component(
            Path::new(""),
            &["generated".to_string()]
        ));
    }

    #[test]
    fn nothing_is_excluded_without_exclusions() {
        assert!(!has_excluded_component(
            Path::new("src/generated/api.ts"),
            &[]
        ));
    }

    #[test]
    fn a_nested_root_contains_itself_and_everything_beneath_it() {
        let roots = [PathBuf::from("packages/child")];
        let containing = |path: &str| nested_root_containing(Path::new(path), &roots);

        assert_eq!(containing("packages/child"), Some(&roots[0]));
        assert_eq!(containing("packages/child/src/a.ts"), Some(&roots[0]));

        assert_eq!(containing("packages/child-2/src/a.ts"), None);
        assert_eq!(containing("packages"), None);
        assert_eq!(containing("src/a.ts"), None);
    }

    #[test]
    fn the_first_matching_nested_root_wins() {
        let roots = [PathBuf::from("packages"), PathBuf::from("packages/a")];

        assert_eq!(
            nested_root_containing(Path::new("packages/a/src/x.ts"), &roots),
            Some(&roots[0])
        );
    }

    #[test]
    fn nothing_is_nested_without_nested_roots() {
        assert_eq!(nested_root_containing(Path::new("packages/a"), &[]), None);
    }
}
