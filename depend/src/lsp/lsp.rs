mod diagnostics;
mod did_open;
mod did_save;
mod initialize;
mod initialized;
mod publish_diagnostics;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::io::{stdin, stdout};
use tower_lsp_server::{
    Client, LanguageServer, LspService, Server,
    jsonrpc::Result,
    ls_types::{
        DidOpenTextDocumentParams, DidSaveTextDocumentParams, InitializeParams, InitializeResult,
        InitializedParams,
    },
};

use crate::project::ProjectConfig;

struct LoadedProject {
    root: PathBuf,
    /// Roots of nested projects, relative to `root`. They are not part of this project.
    nested_roots: Vec<PathBuf>,
    /// The project's one configuration snapshot, loaded and checked at
    /// initialisation, with its warnings, and used by the startup analysis and
    /// every document analysis until the server restarts. Shared, never copied.
    config: Arc<ProjectConfig>,
}

struct Backend {
    client: Client,
    root: PathBuf,
    projects: tokio::sync::RwLock<Vec<LoadedProject>>,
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
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        self.handle_initialize(params).await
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

pub(super) async fn serve_lsp(root: &Path, exclusions: &[String]) {
    let root = root.to_path_buf();
    let exclusions = exclusions.to_vec();

    let (service, socket) = LspService::new(move |client| Backend::new(client, &root, exclusions));

    Server::new(stdin(), stdout(), socket).serve(service).await;
}
