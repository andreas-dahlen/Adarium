use std::sync::Arc;

use tower_lsp_server::{
    jsonrpc::Result,
    ls_types::{
        InitializeParams, InitializeResult, MessageType, SaveOptions, ServerCapabilities,
        TextDocumentSyncCapability, TextDocumentSyncOptions, TextDocumentSyncSaveOptions,
    },
};

use crate::{
    config::load_depend_config,
    lsp::{Backend, LoadedProject},
    project::discover_projects,
};

impl Backend {
    /// Discovers the projects and loads each `depend.json` once; errors are
    /// shown to the user. Returns the server's capabilities.
    pub(super) async fn handle_initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        log::info!("Starting Depend language server");
        match discover_projects(&self.root, &self.exclusions) {
            Ok(discovered) => {
                for project in &discovered {
                    log::info!("Discovered project: {:?}", project.root);
                }

                let mut projects = Vec::new();

                for project in discovered {
                    match load_depend_config(&project.root) {
                        Ok(config) => projects.push(LoadedProject {
                            root: project.root,
                            nested_roots: project.nested_roots,
                            config: Arc::new(config),
                        }),
                        Err(error) => {
                            self.client
                                .show_message(
                                    MessageType::ERROR,
                                    format!("Depend configuration error: {error}"),
                                )
                                .await;
                        }
                    }
                }

                *self.projects.write().await = projects;
            }
            Err(error) => {
                self.client
                    .show_message(
                        MessageType::ERROR,
                        format!("Depend discovery error: {error}"),
                    )
                    .await;
            }
        }

        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Options(
                    TextDocumentSyncOptions {
                        open_close: Some(true),
                        // didChange is not implemented, so changes are not requested.
                        change: None,
                        save: Some(TextDocumentSyncSaveOptions::SaveOptions(SaveOptions {
                            include_text: Some(true),
                        })),
                        ..Default::default()
                    },
                )),
                ..Default::default()
            },
            ..Default::default()
        })
    }
}
