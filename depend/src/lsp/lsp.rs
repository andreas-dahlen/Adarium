mod diagnostics;
mod did_open;
mod did_save;
mod initialized;
mod publish;

use std::path::{Path, PathBuf};
use tokio::io::{stdin, stdout};
use tower_lsp_server::{
    Client, LanguageServer, LspService, Server,
    jsonrpc::Result,
    ls_types::{
        DidOpenTextDocumentParams, DidSaveTextDocumentParams, InitializeParams, InitializeResult,
        InitializedParams, MessageType, SaveOptions, ServerCapabilities,
        TextDocumentSyncCapability, TextDocumentSyncOptions, TextDocumentSyncSaveOptions,
    },
};

use crate::{
    config::{DependConfig, load_depend_config},
    project::discover_projects,
};

struct Project {
    root: PathBuf,
    /// Roots of nested projects, relative to `root`. They are not part of this project.
    nested_roots: Vec<PathBuf>,
    config: DependConfig,
}

struct Backend {
    client: Client,
    root: PathBuf,
    projects: tokio::sync::RwLock<Vec<Project>>,
    exclusions: Vec<String>,
}

impl Backend {
    fn new(client: Client, root: &Path, exclusions: Vec<String>) -> Self {
        Self {
            client,
            root: root.to_path_buf(),
            projects: tokio::sync::RwLock::new(Vec::new()),
            exclusions,
        }
    }
}

impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        log::info!("Starting Depend language server");
        let exclusions: Vec<&str> = self.exclusions.iter().map(String::as_str).collect();
        match discover_projects(&self.root, &exclusions) {
            Ok(discovered) => {
                for project in &discovered {
                    log::info!("Discovered project: {:?}", project.root);
                }

                let mut projects = Vec::new();

                for project in discovered {
                    match load_depend_config(&project.root) {
                        Ok(config) => projects.push(Project {
                            root: project.root,
                            nested_roots: project.nested_roots,
                            config,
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

    async fn initialized(&self, params: InitializedParams) {
        self.handle_initialized(params).await;
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        self.handle_did_open(params).await;
    }

    async fn did_save(&self, params: DidSaveTextDocumentParams) {
        self.handle_did_save(params).await;
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }
}

pub(super) async fn lsp_start(root: &Path, exclusions: &[&str]) {
    let root = root.to_path_buf();
    let exclusions = exclusions
        .iter()
        .map(|exclusion| exclusion.to_string())
        .collect();

    let (service, socket) = LspService::new(move |client| Backend::new(client, &root, exclusions));

    Server::new(stdin(), stdout(), socket).serve(service).await;
}

// initialize	Tell the editor what capabilities you support.
// did_open	Analyze a newly opened document.
// did_save	Re-analyze the document when it is saved.
// did_change	Re-analyze when the document changes.
// did_close	Clear diagnostics for the document.
