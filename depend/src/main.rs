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

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::cli::print_analysis;

use crate::args::{Command, parse_args};
use crate::project::{
    InitOutcome, ProjectAnalysis, analyze_projects, discover_projects, excludes_path,
    find_project_root, init_project,
};

/// The error of a command that needs a project when no `depend.json` exists
/// at or above its `directory`. One wording for `lint` and the config server.
fn no_project_error(directory: &Path) -> Box<dyn std::error::Error + Send + Sync> {
    format!(
        "no depend.json in {} or any directory above it; run `depend init` to create one",
        directory.display()
    )
    .into()
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().collect();

    // `args/` has already printed an argument error; only its code is left.
    let config = match parse_args(&args) {
        Ok(config) => config,
        Err(exit_code) => return exit_code,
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
                    enclosing_root,
                } => {
                    println!(
                        "Created {} with {files} file namespaces and {rules} rules",
                        config_path.display()
                    );
                    if let Some(enclosing_root) = enclosing_root {
                        println!(
                            "{} is inside an existing project ({}); its files are now checked using this depend.json instead.",
                            root.display(),
                            enclosing_root.display()
                        );
                    }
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
            Command::Lint => {
                // The project that owns the directory.
                let Some(owner_root) = find_project_root(&root)? else {
                    return Err(no_project_error(&root));
                };

                if excludes_path(&owner_root, &root, &exclusions) {
                    return Err(format!(
                        "{} is excluded from the analysis of the project at {}",
                        root.display(),
                        owner_root.display()
                    )
                    .into());
                }

                // Discovery below starts at the owner's root, so a directory it
                // can't read is only a warning. Not being able to read the
                // directory being linted is an error.
                std::fs::read_dir(&root)
                    .map_err(|error| format!("could not read {}: {error}", root.display()))?;

                // One discovery from the owner's root. The owner keeps every
                // nested root, those outside the directory included, so its
                // analysis stops at all of them, as from its root. Of the
                // nested projects, only those at or below the directory are
                // analysed.
                let projects: Vec<(PathBuf, Vec<PathBuf>)> =
                    discover_projects(&owner_root, &exclusions)?
                        .projects
                        .into_iter()
                        .filter(|project| {
                            project.root == owner_root || project.root.starts_with(&root)
                        })
                        .map(|project| (project.root, project.nested_roots))
                        .collect();

                let results = analyze_projects(&projects, &exclusions);

                let mut analysis = ProjectAnalysis::default();
                let mut analysis_failed = false;

                // Reports are in input order, which is what attributes each to
                // its project.
                for ((project_root, _), mut report) in projects.iter().zip(results) {
                    // Only what belongs to the directory is kept: its findings,
                    // the source-tree problems that could affect it, and the
                    // project's configuration problems and failures.
                    report.retain_within(project_root, &root);

                    // Every failure is kept, in the order the work ran.
                    for failure in report.failures() {
                        log::error!("Failed to analyze project {:?}: {failure}", project_root);
                        analysis_failed = true;
                    }

                    if let Some(Ok(mut findings)) = report.findings {
                        analysis.append(&mut findings);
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

                // The server's directory: the nearest `depend.json` at or
                // above the given one. Resolved before anything is bound or
                // printed, so a failure leaves stdout empty.
                let server_root =
                    find_project_root(&root)?.ok_or_else(|| no_project_error(&root))?;
                log::info!("serving the projects under {}", server_root.display());

                config_server::serve_config_server(
                    port,
                    open_browser,
                    server_root,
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
