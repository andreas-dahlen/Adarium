use super::diagnostics::{
    scope_warning_to_diagnostic, specifier_warning_to_diagnostic, violation_to_diagnostic,
};
use crate::project::ProjectAnalysis;

use tower_lsp_server::{
    Client,
    ls_types::{Diagnostic, Uri},
};

pub async fn publish_diagnostics(
    client: &Client,
    document_uri: Uri,
    analysis: &ProjectAnalysis,
    version: Option<i32>,
) {
    let diagnostics: Vec<Diagnostic> = analysis
        .violations
        .iter()
        .map(violation_to_diagnostic)
        .chain(
            analysis
                .scope_warnings
                .iter()
                .map(scope_warning_to_diagnostic),
        )
        .chain(
            analysis
                .specifier_warnings
                .iter()
                .map(specifier_warning_to_diagnostic),
        )
        .collect();

    client
        .publish_diagnostics(document_uri, diagnostics, version)
        .await;
}
