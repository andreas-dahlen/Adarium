use super::diagnostics::violation_to_diagnostic;
use crate::violations::Violation;

use tower_lsp_server::{
    Client,
    ls_types::{Diagnostic, Uri},
};

pub async fn publish_violations(
    client: &Client,
    document_uri: Uri,
    violations: &[Violation],
    version: Option<i32>,
) {
    let diagnostics: Vec<Diagnostic> = violations.iter().map(violation_to_diagnostic).collect();

    client
        .publish_diagnostics(document_uri, diagnostics, version)
        .await;
}
