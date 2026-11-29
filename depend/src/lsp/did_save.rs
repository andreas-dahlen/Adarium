use super::Backend;

use tower_lsp_server::ls_types::DidSaveTextDocumentParams;

impl Backend {
    pub(super) async fn handle_did_save(&self, params: DidSaveTextDocumentParams) {
        let uri = params.text_document.uri;

        // The server advertises `includeText`, so the client sends the saved text.
        let Some(text) = params.text else {
            log::warn!("Saved document has no text: {:?}", uri);
            return;
        };

        log::debug!("Saved document: {:?}", uri);

        self.analyze_document(uri, &text, None).await;
    }
}
