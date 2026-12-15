use crate::{lsp::publish_diagnostics::publish_diagnostics, project::owns_path};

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

        // A document opened through a symlink is analysed as its real file,
        // like the CLI, whose walk skips symlinks (`docs/doc.design.md`, *Commands
        // › lsp*). Diagnostics still go to `uri`, the document the editor
        // opened. A path that can't be resolved (e.g. no longer on disk) is
        // used as it is.
        let absolute_path = std::fs::canonicalize(&absolute_path).unwrap_or_else(|error| {
            log::debug!(
                "Could not resolve {}: {error}; analysing it as it is.",
                absolute_path.display()
            );
            absolute_path.into_owned()
        });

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

        // The project's analysis of this document's text; this method
        // then publishes it.
        let analysis = match crate::project::analyze_document(
            &project.root,
            relative_path,
            text,
            &project.config,
            &self.exclusions,
            &project.nested_roots,
        ) {
            Ok(analysis) => analysis,
            // Logged only: the cause is the project's startup config (its globs), which
            // `handle_initialized` already reported once; a message per open/save would repeat it.
            Err(error) => {
                log::error!("Failed to analyze document: {error}");
                return;
            }
        };

        publish_diagnostics(&self.client, uri, &analysis, version).await;
    }
}
