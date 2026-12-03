use crate::{
    lsp::publish::publish_violations,
    project::{analyze_project_file, owns_path},
};

use super::Backend;

use tower_lsp_server::ls_types::{DidOpenTextDocumentParams, Uri};

impl Backend {
    pub(super) async fn handle_did_open(&self, params: DidOpenTextDocumentParams) {
        let document = params.text_document;

        log::debug!("Opened document: {:?}", document.uri);
        log::debug!("Document version: {}", document.version);
        log::debug!("Document length: {}", document.text.len());

        self.analyze_document(document.uri, &document.text, Some(document.version))
            .await;
    }

    /// Analyses the in-memory `text` of the document at `uri` and publishes its diagnostics.
    pub(super) async fn analyze_document(&self, uri: Uri, text: &str, version: Option<i32>) {
        let Some(absolute_path) = uri.to_file_path() else {
            log::warn!("Document URI is not a valid file URI: {:?}", uri);
            return;
        };

        let projects = self.projects.read().await;

        let Some(project) = projects
            .iter()
            .find(|project| owns_path(&project.root, &project.nested_roots, &absolute_path))
        else {
            return;
        };

        let Ok(relative_path) = absolute_path.strip_prefix(&project.root) else {
            return;
        };

        let exclusions: Vec<&str> = self.exclusions.iter().map(String::as_str).collect();

        let analysis = match analyze_project_file(
            &project.root,
            relative_path,
            text,
            &project.config,
            &exclusions,
            &project.nested_roots,
        ) {
            Ok(analysis) => analysis,
            Err(error) => {
                log::error!("Failed to analyze document: {error}");
                return;
            }
        };

        publish_violations(&self.client, uri, &analysis, version).await;
    }
}
