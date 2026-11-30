use crate::{
    cli::{
        describe_warnings::{
            SCOPE_CODE, SPECIFIER_CODE, describe_scope_warning, describe_specifier_warning,
        },
        print_violations::{print_diagnostic, print_violation},
    },
    project::ProjectAnalysis,
};
mod describe_warnings;
mod print_violations;

/// Prints the analysis and returns whether it contains rule violations.
/// Warnings are printed and counted but never count as violations.
pub fn handle_cli(
    analysis: &ProjectAnalysis,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    for violation in &analysis.violations {
        print_violation(violation);
    }

    for warning in &analysis.scope_warnings {
        print_diagnostic(
            SCOPE_CODE,
            &describe_scope_warning(&warning.reason),
            &warning.source,
            &warning.dependency,
        );
    }

    for warning in &analysis.specifier_warnings {
        print_diagnostic(
            SPECIFIER_CODE,
            describe_specifier_warning(warning.form),
            &warning.source_file,
            &warning.metadata,
        );
    }

    let violations = analysis.violations.len();
    let warnings = analysis.scope_warnings.len() + analysis.specifier_warnings.len();

    if warnings > 0 {
        println!("\nFound {violations} violations, {warnings} warnings.");
    } else if violations > 0 {
        println!("\nFound {violations} violations.");
    }

    Ok(violations > 0)
}
