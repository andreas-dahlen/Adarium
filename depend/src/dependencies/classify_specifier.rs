use std::path::Path;

use crate::dependencies::{
    lexical_target::lexical_target,
    resolve_dependencies::{EXTENSION_ALIASES, EXTENSIONS},
};

/// How a resolved relative specifier relates to the file it resolved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecifierForm {
    /// `./foo.ts` → `foo.ts`
    Exact,
    /// `./foo.js` → `foo.ts`
    Substituted,
    /// `./foo` → `foo.ts`
    Inferred,
    /// `./foo` → `foo/index.ts` (or the directory's `package.json` entry)
    DirectoryIndex,
}

/// Classifies a resolution by comparing the specifier's lexical target with
/// the resolver's final path. Both are project-relative; `source_directory`
/// is the importing file's directory. Returns `None` when the resolution
/// matches none of the forms, e.g. because the resolver followed a symlink.
pub(super) fn classify_specifier(
    source_directory: &Path,
    specifier: &str,
    resolved_path: &Path,
) -> Option<SpecifierForm> {
    let target = lexical_target(source_directory, specifier)?;

    if resolved_path == target {
        return Some(SpecifierForm::Exact);
    }

    if resolved_path.starts_with(&target) {
        return Some(SpecifierForm::DirectoryIndex);
    }

    if resolved_path.parent() != target.parent() {
        return None;
    }

    let target_name = target.file_name()?.to_str()?;
    let resolved_name = resolved_path.file_name()?.to_str()?;

    if EXTENSIONS
        .iter()
        .any(|extension| resolved_name.strip_suffix(extension) == Some(target_name))
    {
        return Some(SpecifierForm::Inferred);
    }

    let target_extension = format!(".{}", target.extension()?.to_str()?);

    let substituted = EXTENSION_ALIASES
        .iter()
        .filter(|(alias, _)| *alias == target_extension)
        .flat_map(|(_, candidates)| candidates.iter())
        .filter(|candidate| **candidate != target_extension)
        .any(|candidate| resolved_path == target.with_extension(&candidate[1..]));

    substituted.then_some(SpecifierForm::Substituted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classify(specifier: &str, resolved: &str) -> Option<SpecifierForm> {
        classify_specifier(Path::new("src"), specifier, Path::new(resolved))
    }

    #[test]
    fn classifies_exact_specifiers() {
        for extension in EXTENSIONS {
            let file = format!("src/foo{extension}");
            assert_eq!(
                classify(&format!("./foo{extension}"), &file),
                Some(SpecifierForm::Exact),
                "{extension}"
            );
        }
    }

    #[test]
    fn classifies_substituted_extensions() {
        for (specifier, resolved) in [
            ("./foo.js", "src/foo.ts"),
            ("./foo.js", "src/foo.tsx"),
            ("./foo.js", "src/foo.jsx"),
            ("./foo.jsx", "src/foo.tsx"),
            ("./foo.mjs", "src/foo.mts"),
            ("./foo.cjs", "src/foo.cts"),
        ] {
            assert_eq!(
                classify(specifier, resolved),
                Some(SpecifierForm::Substituted),
                "{specifier} → {resolved}"
            );
        }
    }

    #[test]
    fn classifies_inferred_extensions() {
        for extension in EXTENSIONS {
            let file = format!("src/foo{extension}");
            assert_eq!(
                classify("./foo", &file),
                Some(SpecifierForm::Inferred),
                "{extension}"
            );
        }

        assert_eq!(
            classify("./foo.service", "src/foo.service.ts"),
            Some(SpecifierForm::Inferred)
        );
    }

    #[test]
    fn classifies_directory_resolution() {
        assert_eq!(
            classify("./foo", "src/foo/index.ts"),
            Some(SpecifierForm::DirectoryIndex)
        );
        assert_eq!(
            classify("./foo/", "src/foo/index.tsx"),
            Some(SpecifierForm::DirectoryIndex)
        );
        assert_eq!(
            classify(".", "src/index.ts"),
            Some(SpecifierForm::DirectoryIndex)
        );
        // A directory's `package.json` entry point.
        assert_eq!(
            classify("./lib", "src/lib/dist/main.js"),
            Some(SpecifierForm::DirectoryIndex)
        );
    }

    #[test]
    fn leaves_unmatched_resolutions_unclassified() {
        assert_eq!(classify("./foo.ts", "src/other/foo.ts"), None);
        assert_eq!(classify("./foo.ts", "src/bar.ts"), None);
        assert_eq!(classify("./foo.ts", "src/foo.js"), None);
        assert_eq!(classify("../../outside", "src/foo.ts"), None);
    }
}
