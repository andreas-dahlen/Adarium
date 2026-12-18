use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use tower_lsp_server::ls_types::{InitializedParams, MessageType, Uri};

use crate::{
    lsp::{Backend, publish_diagnostics::publish_diagnostics},
    project::{ProjectAnalysis, ProjectConfig, analyze_loaded_projects},
};

impl Backend {
    pub(super) async fn handle_initialized(&self, _: InitializedParams) {
        // Take the projects out of the lock so it is not held while analysis
        // runs. Each config is the snapshot loaded at initialisation, shared
        // with the document analyses, never read again.
        let projects: Vec<(PathBuf, Vec<PathBuf>, Arc<ProjectConfig>)> = self
            .projects
            .read()
            .await
            .iter()
            .map(|project| {
                (
                    project.root.clone(),
                    project.nested_roots.clone(),
                    Arc::clone(&project.config),
                )
            })
            .collect();

        let exclusions = self.exclusions.clone();

        // Whole-project analysis is blocking filesystem and CPU work, so it runs
        // off the async runtime (`analyze_loaded_projects` runs projects in parallel).
        let results = tokio::task::spawn_blocking(move || {
            let loaded: Vec<_> = projects
                .iter()
                .map(|(root, nested_roots, config)| {
                    (root.as_path(), nested_roots.as_slice(), config.as_ref())
                })
                .collect();
            let results = analyze_loaded_projects(&loaded, &exclusions);

            // Reports are in input order, which is what attributes each to
            // its project: pair each with its project root.
            projects
                .into_iter()
                .map(|(project_root, _, _)| project_root)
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

        for (project_root, report) in results {
            // Every project here has a configuration that loaded, so a
            // failure is the source tree's or the later stages'. The messages
            // are collected first, so no borrow of the report is held across
            // an await.
            let failures: Vec<String> = report.failures().map(ToString::to_string).collect();
            for failure in failures {
                log::error!("Failed to analyze project {:?}: {failure}", project_root);
                self.client
                    .show_message(
                        MessageType::ERROR,
                        format!(
                            "Depend analysis error in {}: {failure}",
                            project_root.display()
                        ),
                    )
                    .await;
            }

            // Unavailable after a failure: its files get no diagnostics.
            let Some(Ok(analysis)) = report.findings else {
                continue;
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
