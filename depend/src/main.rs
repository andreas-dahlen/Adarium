#[path = "api/api.rs"]
mod api;
#[path = "args/args.rs"]
mod args;
#[path = "cli/cli.rs"]
mod cli;
#[path = "config/config.rs"]
mod config;
#[path = "config_server/config_server.rs"]
mod config_server;
#[path = "dependencies/dependencies.rs"]
mod dependencies;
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

use std::path::PathBuf;
use std::process::ExitCode;

use crate::cli::print_analysis;

use crate::args::{Command, parse_args};
use crate::project::{
    InitOutcome, ProjectAnalysis, analyze_projects, discover_projects, init_project,
};

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let config = match parse_args(&args) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("Invalid arguments: {error}");
            return ExitCode::from(2);
        }
    };

    let log_level = if config.verbose { "debug" } else { "error" };

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(log_level)).init();

    let exclusions = config.exclusions;

    let root = config.root;
    let command = config.command;
    let port = config.port;

    let result: Result<ExitCode, Box<dyn std::error::Error + Send + Sync>> = async {
        // Exhaustive: every `Command` is handled here.
        match command {
            Command::Init => match init_project(&root, &exclusions)? {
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
            Command::AnalyzeRules => {
                let projects: Vec<(PathBuf, Vec<PathBuf>)> = discover_projects(&root, &exclusions)?
                    .into_iter()
                    .map(|project| (project.root, project.nested_roots))
                    .collect();

                let results = analyze_projects(&projects, &exclusions);

                let mut analysis = ProjectAnalysis::default();
                let mut analysis_failed = false;

                for ((project_root, _), result) in projects.iter().zip(results) {
                    match result {
                        Ok(mut project_analysis) => analysis.append(&mut project_analysis),
                        Err(error) => {
                            log::error!("Failed to analyze project {:?}: {error}", project_root);
                            analysis_failed = true;
                        }
                    }
                }

                // Only rule violations decide the exit code; warnings never do.
                let has_violations = print_analysis(&analysis);

                if has_violations || analysis_failed {
                    Ok(std::process::ExitCode::FAILURE)
                } else {
                    Ok(std::process::ExitCode::SUCCESS)
                }
            }
            Command::Lsp => {
                lsp::serve_lsp(&root, &exclusions).await;

                Ok(ExitCode::SUCCESS)
            }
            // One startup path: `config` is `config-server` that also opens
            // the browser.
            Command::ConfigServer | Command::Config => {
                let open_browser = command == Command::Config;
                config_server::serve_config_server(
                    port,
                    open_browser,
                    root.clone(),
                    exclusions.clone(),
                )
                .await?;

                Ok(ExitCode::SUCCESS)
            }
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
