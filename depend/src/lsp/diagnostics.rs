use tower_lsp_server::ls_types::{Diagnostic, DiagnosticSeverity, NumberOrString, Position, Range};

use crate::{
    dependencies::{
        OutOfScopeImport, OutOfScopeReason, SourceLocation, SourcePosition, SpecifierForm,
    },
    specifiers::SpecifierWarning,
    violations::{Violation, ViolationReason},
};

fn to_lsp_position(position: &SourcePosition) -> Position {
    Position {
        line: position.line - 1,
        character: position.column - 1,
    }
}

fn to_lsp_range(location: &SourceLocation) -> Range {
    Range {
        start: to_lsp_position(&location.start),
        end: to_lsp_position(&location.end),
    }
}

pub(super) fn violation_to_diagnostic(violation: &Violation) -> Diagnostic {
    let message = match violation.reason {
        ViolationReason::UndefinedBothNamespaces => {
            "Neither source nor dependency has a namespace defined."
        }
        ViolationReason::UndefinedSourceNamespace => "Source file has no namespace defined.",
        ViolationReason::UndefinedDependencyNamespace => "Dependency has no namespace defined.",
        ViolationReason::DisallowedImport => "Import violates namespace dependency rules.",
    };

    Diagnostic {
        range: to_lsp_range(&violation.dependency.location),
        severity: Some(DiagnosticSeverity::WARNING),
        source: Some("depend".to_string()),
        message: message.to_string(),
        ..Default::default()
    }
}

// Warning wording is kept in sync with `cli/describe_warnings.rs`. Unlike
// violations, warnings carry a diagnostic code.

pub(super) fn scope_warning_to_diagnostic(warning: &OutOfScopeImport) -> Diagnostic {
    // Analysis callers only exclude nested projects.
    let message = match &warning.reason {
        OutOfScopeReason::OutsideRoot => {
            "Import is outside the project scope: it resolves outside the project root.".to_string()
        }
        OutOfScopeReason::ExcludedPath(path) => format!(
            "Import is outside the project scope: it points into nested project '{}'.",
            path.display()
        ),
    };

    warning_diagnostic(&warning.dependency.location, "scope", message)
}

pub(super) fn specifier_warning_to_diagnostic(warning: &SpecifierWarning) -> Diagnostic {
    let message = match warning.form {
        SpecifierForm::Exact => "Import uses an exact extension.",
        SpecifierForm::Substituted => "Import uses a substituted extension.",
        SpecifierForm::Inferred => "Import uses an inferred extension.",
        SpecifierForm::DirectoryIndex => "Import uses directory index resolution.",
    };

    warning_diagnostic(
        &warning.dependency.location,
        "specifier",
        message.to_string(),
    )
}

fn warning_diagnostic(location: &SourceLocation, code: &str, message: String) -> Diagnostic {
    Diagnostic {
        range: to_lsp_range(location),
        severity: Some(DiagnosticSeverity::WARNING),
        code: Some(NumberOrString::String(code.to_string())),
        source: Some("depend".to_string()),
        message,
        ..Default::default()
    }
}
