use std::{collections::BTreeMap, path::PathBuf};

use rayon::prelude::*;
use tower_lsp_server::ls_types::{InitializedParams, Uri};

use crate::{
    lsp::{Backend, publish::publish_violations},
    project::analyze_project,
    violations::Violation,
};

type AnalysisResult = Result<Vec<Violation>, Box<dyn std::error::Error + Send + Sync>>;

impl Backend {
    pub(super) async fn handle_initialized(&self, _: InitializedParams) {
        // Snapshot the roots so the lock is not held while analysis runs.
        let project_roots: Vec<(PathBuf, Vec<PathBuf>)> = self
            .projects
            .read()
            .await
            .iter()
            .map(|project| (project.root.clone(), project.nested_roots.clone()))
            .collect();

        let exclusions = self.exclusions.clone();

        // Whole-project analysis is blocking filesystem and CPU work, so it runs
        // off the async runtime, with projects analysed in parallel by Rayon.
        let results = tokio::task::spawn_blocking(move || {
            let exclusions: Vec<&str> = exclusions.iter().map(String::as_str).collect();

            let analyze = |(project_root, nested_roots): &(PathBuf, Vec<PathBuf>)| -> (PathBuf, AnalysisResult) {
                log::debug!("Analyzing project: {:?}", project_root);
                (
                    project_root.clone(),
                    analyze_project(project_root, &exclusions, nested_roots),
                )
            };

            if project_roots.len() == 1 {
                vec![analyze(&project_roots[0])]
            } else {
                project_roots.par_iter().map(analyze).collect::<Vec<_>>()
            }
        })
        .await;

        let results = match results {
            Ok(results) => results,
            Err(error) => {
                log::error!("Project analysis task failed: {error}");
                return;
            }
        };

        for (project_root, result) in results {
            let violations = match result {
                Ok(violations) => violations,
                Err(error) => {
                    log::error!("Failed to analyze project {:?}: {error}", project_root);
                    continue;
                }
            };

            // Violation source paths are relative to the project root.
            let mut violations_by_file: BTreeMap<PathBuf, Vec<Violation>> = BTreeMap::new();
            for violation in violations {
                violations_by_file
                    .entry(violation.source_file.clone())
                    .or_default()
                    .push(violation);
            }

            for (relative_path, file_violations) in violations_by_file {
                let absolute_path = project_root.join(&relative_path);

                let Some(uri) = Uri::from_file_path(&absolute_path) else {
                    log::warn!("Could not convert path to URI: {:?}", absolute_path);
                    continue;
                };

                publish_violations(&self.client, uri, &file_violations, None).await;
            }
        }
    }
}
