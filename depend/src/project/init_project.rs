use std::path::{Path, PathBuf};

use crate::{
    config::{CONFIG_FILE_NAME, write_depend_config},
    dependencies::create_dependency_graph,
    namespaces::generate_file_declarations,
    project::discover_projects,
};

pub enum InitOutcome {
    Created {
        config_path: PathBuf,
        files: usize,
        rules: usize,
    },
    /// A `depend.json` already exists at the root; nothing was written.
    AlreadyExists { config_path: PathBuf },
}

/// Generates `depend.json` at `root` from the project's current dependency
/// graph. Projects nested under `root` are skipped. An existing config is
/// never overwritten.
pub fn init_project(
    root: &Path,
    exclusions: &[String],
) -> Result<InitOutcome, Box<dyn std::error::Error + Send + Sync>> {
    let config_path = root.join(CONFIG_FILE_NAME);

    if config_path.exists() {
        return Ok(InitOutcome::AlreadyExists { config_path });
    }

    // `root` has no config yet, so every discovered project is nested in it.
    let nested_roots: Vec<PathBuf> = discover_projects(root, exclusions)?
        .into_iter()
        .filter_map(|project| project.root.strip_prefix(root).ok().map(Path::to_path_buf))
        .collect();

    let graph = create_dependency_graph(root, exclusions, &nested_roots)?;
    let config = generate_file_declarations(&graph);

    match write_depend_config(root, &config) {
        Ok(()) => Ok(InitOutcome::Created {
            config_path,
            files: config.files.len(),
            rules: config.rules.len(),
        }),
        // Created by someone else since the check above.
        Err(error)
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|error| error.kind() == std::io::ErrorKind::AlreadyExists) =>
        {
            Ok(InitOutcome::AlreadyExists { config_path })
        }
        Err(error) => Err(error),
    }
}
