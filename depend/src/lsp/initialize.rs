use std::sync::Arc;

use tower_lsp_server::{
    jsonrpc::Result,
    ls_types::{
        InitializeParams, InitializeResult, MessageType, SaveOptions, ServerCapabilities,
        TextDocumentSyncCapability, TextDocumentSyncOptions, TextDocumentSyncSaveOptions,
    },
};

use crate::{
    lsp::{Backend, LoadedProject},
    project::{discover_projects, load_project_config},
};

impl Backend {
    /// Discovers the projects and loads and checks each `depend.json` once.
    /// A project whose configuration fails is left out, and its failure is
    /// logged, which puts it in the output channel, and shown to the user,
    /// each naming the project. Returns the server's capabilities.
    pub(super) async fn handle_initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        log::info!("Starting Depend language server");
        match discover_projects(&self.root, &self.exclusions) {
            Ok(discovered) => {
                for project in &discovered.projects {
                    log::info!("Discovered project: {:?}", project.root);
                }

                let mut projects = Vec::new();

                for project in discovered.projects {
                    match load_project_config(&project.root) {
                        Ok(loaded) => projects.push(LoadedProject {
                            root: project.root,
                            nested_roots: project.nested_roots,
                            config: Arc::new(loaded),
                        }),
                        Err(failure) => {
                            log::error!(
                                "The configuration of the project at {} can't be used, so the project isn't analysed: {failure}",
                                project.root.display()
                            );
                            self.client
                                .show_message(
                                    MessageType::ERROR,
                                    format!(
                                        "Depend configuration error in {}: {failure}",
                                        project.root.display()
                                    ),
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
