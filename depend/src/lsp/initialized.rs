use std::{collections::BTreeMap, path::PathBuf};

use tower_lsp_server::ls_types::{InitializedParams, MessageType, Uri};

use crate::{
    lsp::{Backend, publish_diagnostics::publish_diagnostics},
    project::{ProjectAnalysis, analyze_projects},
};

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
        // off the async runtime (`analyze_projects` runs projects in parallel).
        let results = tokio::task::spawn_blocking(move || {
            let results = analyze_projects(&project_roots, &exclusions);

            // Results are in input order: pair each with its project root.
            project_roots
                .into_iter()
                .map(|(project_root, _)| project_root)
                .zip(results)
                .collect::<Vec<_>>()
        })
        .await;

        let results = match results {
            Ok(results) => results,
            Err(error) => {
                log::error!("Project analysis task failed: {error}");
                self.client
                    .show_message(
                        MessageType::ERROR,
                        format!("Depend analysis error: {error}"),
                    )
                    .await;
                return;
            }
        };

        for (project_root, result) in results {
            let analysis = match result {
                Ok(analysis) => analysis,
                Err(error) => {
                    log::error!("Failed to analyze project {:?}: {error}", project_root);
                    self.client
                        .show_message(
                            MessageType::ERROR,
                            format!(
                                "Depend analysis error in {}: {error}",
                                project_root.display()
                            ),
                        )
                        .await;
                    continue;
                }
            };

            // Source paths are relative to the project root.
            let mut analysis_by_file: BTreeMap<PathBuf, ProjectAnalysis> = BTreeMap::new();
            for violation in analysis.violations {
                analysis_by_file
                    .entry(violation.source.clone())
                    .or_default()
                    .violations
                    .push(violation);
            }
            for warning in analysis.scope_warnings {
                analysis_by_file
                    .entry(warning.source.clone())
                    .or_default()
                    .scope_warnings
                    .push(warning);
            }
            for warning in analysis.specifier_warnings {
                analysis_by_file
                    .entry(warning.source.clone())
                    .or_default()
                    .specifier_warnings
                    .push(warning);
            }

            for (relative_path, file_analysis) in analysis_by_file {
                let absolute_path = project_root.join(&relative_path);

                let Some(uri) = Uri::from_file_path(&absolute_path) else {
                    log::warn!("Could not convert path to URI: {:?}", absolute_path);
                    continue;
                };

                publish_diagnostics(&self.client, uri, &file_analysis, None).await;
            }
        }
    }
}
