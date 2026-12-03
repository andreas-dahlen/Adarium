use std::path::{Component, Path};

/// Whether `relative_path` lies in an excluded part of the tree: any of its
/// components equals one of the `exclusions` names. This is the rule the
/// source walk applies to every directory and file it visits.
///
/// `relative_path` must be relative to the project root. The root's own
/// location never counts, so a root inside a directory named `build` is not
/// excluded.
pub(super) fn has_excluded_component(relative_path: &Path, exclusions: &[&str]) -> bool {
    relative_path.components().any(|component| match component {
        Component::Normal(name) => exclusions
            .iter()
            .any(|pattern| name.to_str() == Some(pattern)),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_any_whole_component() {
        let exclusions = ["generated", "fixture.ts"];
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
        assert!(!has_excluded_component(Path::new(""), &["generated"]));
    }

    #[test]
    fn nothing_is_excluded_without_exclusions() {
        assert!(!has_excluded_component(
            Path::new("src/generated/api.ts"),
            &[]
        ));
    }
}
