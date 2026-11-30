use crate::dependencies::{OutOfScopeReason, SpecifierForm};

// Keep this wording in sync with `lsp/diagnostics.rs`.

pub(super) const SCOPE_CODE: &str = "scope";
pub(super) const SPECIFIER_CODE: &str = "specifier";

/// Analysis callers only exclude nested projects, so an excluded path is
/// described as one.
pub(super) fn describe_scope_warning(reason: &OutOfScopeReason) -> String {
    match reason {
        OutOfScopeReason::OutsideRoot => {
            "Import is outside the project scope: it resolves outside the project root.".to_string()
        }
        OutOfScopeReason::ExcludedPath(path) => format!(
            "Import is outside the project scope: it points into nested project '{}'.",
            path.display()
        ),
    }
}

pub(super) fn describe_specifier_warning(form: SpecifierForm) -> &'static str {
    match form {
        SpecifierForm::Exact => "Import uses an exact extension.",
        SpecifierForm::Substituted => "Import uses a substituted extension.",
        SpecifierForm::Inferred => "Import uses an inferred extension.",
        SpecifierForm::DirectoryIndex => "Import uses directory index resolution.",
    }
}
