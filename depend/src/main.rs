#[path = "api/api.rs"]
mod api;
#[path = "cli/cli.rs"]
mod cli;
#[path = "config/config.rs"]
mod config;
#[path = "config_server/config_server.rs"]
mod config_server;
#[path = "dependencies/dependencies.rs"]
mod dependencies;
#[path = "graphviz/graphviz.rs"]
mod graphviz;
#[path = "lsp/lsp.rs"]
mod lsp;
#[path = "namespaces/namespaces.rs"]
mod namespaces;
#[path = "project/project.rs"]
mod project;
#[path = "specifiers/specifiers.rs"]
mod specifiers;
#[cfg(test)]
mod test_http;
#[path = "violations/violations.rs"]
mod violations;

use rayon::prelude::*;
use std::process::ExitCode;

use crate::cli::handle_cli;

use crate::config::process_args;
use crate::dependencies::create_dependency_graph;
use crate::graphviz::build_graphviz;
use crate::project::{
    DiscoveredProject, InitOutcome, ProjectAnalysis, analyze_project, discover_projects,
    init_project,
};

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let config = match process_args(&args) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("Invalid arguments: {error}");
            return ExitCode::from(2);
        }
    };

    let log_level = if config.verbose { "debug" } else { "error" };

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(log_level)).init();

    let exclusions: Vec<&str> = config.exclusions.iter().map(String::as_str).collect();

    let root = config.root;
    let command = config.command;
    let port = config.port;

    let result: Result<ExitCode, Box<dyn std::error::Error + Send + Sync>> = async {
        match command.as_str() {
            "build-graph" => {
                let _graph = create_dependency_graph(&root, &exclusions, &[])?;
                // Export or otherwise output the graph
                Ok(std::process::ExitCode::SUCCESS)
            }
            "build-graphviz" => {
                let graph = create_dependency_graph(&root, &exclusions, &[])?;
                build_graphviz(&root, &graph)?;
                Ok(std::process::ExitCode::SUCCESS)
            }
            "init" => match init_project(&root, &exclusions)? {
                InitOutcome::Created {
                    config_path,
                    files,
                    rules,
                } => {
                    println!(
                        "Created {} with {files} file namespaces and {rules} rules",
                        config_path.display()
                    );
                    Ok(std::process::ExitCode::SUCCESS)
                }
                InitOutcome::AlreadyExists { config_path } => {
                    log::error!(
                        "{} already exists; it was not modified",
                        config_path.display()
                    );
                    Ok(std::process::ExitCode::FAILURE)
                }
            },
            "analyze-rules" => {
                let projects = discover_projects(&root, &exclusions)?;

                let analyze = |project: &DiscoveredProject| {
                    analyze_project(&project.root, &exclusions, &project.nested_roots)
                };

                let results: Vec<_> = if projects.len() == 1 {
                    vec![analyze(&projects[0])]
                } else {
                    projects.par_iter().map(analyze).collect()
                };

                let mut analysis = ProjectAnalysis::default();
                let mut analysis_failed = false;

                for (project, result) in projects.iter().zip(results) {
                    match result {
                        Ok(mut project_analysis) => {
                            analysis.violations.append(&mut project_analysis.violations);
                            analysis
                                .scope_warnings
                                .append(&mut project_analysis.scope_warnings);
                            analysis
                                .specifier_warnings
                                .append(&mut project_analysis.specifier_warnings);
                        }
                        Err(error) => {
                            log::error!("Failed to analyze project {:?}: {error}", project.root);
                            analysis_failed = true;
                        }
                    }
                }

                // Only rule violations decide the exit code; warnings never do.
                let has_violations = handle_cli(&analysis)?;

                if has_violations || analysis_failed {
                    Ok(std::process::ExitCode::FAILURE)
                } else {
                    Ok(std::process::ExitCode::SUCCESS)
                }
            }
            "lsp" => {
                lsp::lsp_start(&root, &exclusions).await;

                Ok(ExitCode::SUCCESS)
            }
            "config-server" => {
                config_server::serve_config_server(
                    port,
                    false,
                    root.clone(),
                    config.exclusions.clone(),
                )
                .await?;

                Ok(ExitCode::SUCCESS)
            }
            "config" => {
                config_server::serve_config_server(
                    port,
                    true,
                    root.clone(),
                    config.exclusions.clone(),
                )
                .await?;

                Ok(ExitCode::SUCCESS)
            }
            _ => Err(format!("Unknown command: {command}").into()),
        }
    }
    .await;

    match result {
        Ok(exit_code) => exit_code,
        Err(error) => {
            eprintln!("Application failed: {error}");
            ExitCode::from(2)
        }
    }
}
