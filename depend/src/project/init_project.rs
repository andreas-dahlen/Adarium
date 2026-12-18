use std::path::{Path, PathBuf};

use crate::{
    config::{CONFIG_FILE_NAME, write_depend_config},
    dependencies::create_dependency_graph,
    namespaces::generate_file_declarations,
    project::{discover_projects, find_project_root::find_project_root},
};

pub enum InitOutcome {
    Created {
        config_path: PathBuf,
        files: usize,
        rules: usize,
        /// The root of the nearest project above `root`, which the new project
        /// is nested in: found regardless of exclusions, because exclusions
        /// don't change which project a directory is inside. `None` when there
        /// is none, or when the search failed (the failure is logged).
        enclosing_root: Option<PathBuf>,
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
        .projects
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
            enclosing_root: enclosing_root(root),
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

/// The nearest project above `root`. The search starts at the parent, so it
/// never finds the `depend.json` just written. It only adds a note to `init`'s
/// output, so a failure is logged rather than failing `init`.
fn enclosing_root(root: &Path) -> Option<PathBuf> {
    let parent = root.parent()?;

    find_project_root(parent).unwrap_or_else(|error| {
        log::warn!(
            "Could not look for a project enclosing {}: {error}",
            root.display()
        );
        None
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn write_config(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(CONFIG_FILE_NAME), "{}").unwrap();
    }

    /// The temporary directory's real path, which the results are given in.
    fn real_temp_dir() -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let real = temp.path().canonicalize().unwrap();
        (temp, real)
    }

    /// Initialises `root`, which must succeed, and returns its enclosing root.
    fn init_enclosing_root(root: &Path) -> Option<PathBuf> {
        fs::create_dir_all(root).unwrap();
        match init_project(root, &["node_modules".to_string()]).unwrap() {
            InitOutcome::Created { enclosing_root, .. } => enclosing_root,
            InitOutcome::AlreadyExists { .. } => panic!("{} already had a config", root.display()),
        }
    }

    #[test]
    fn names_the_project_it_is_nested_in() {
        let (_temp, ws) = real_temp_dir();
        write_config(&ws);

        let enclosing = init_enclosing_root(&ws.join("packages/a"));

        assert_eq!(enclosing, Some(ws.clone()));
        assert!(ws.join("packages/a").join(CONFIG_FILE_NAME).is_file());
    }

    #[test]
    fn names_the_nearest_enclosing_project() {
        let (_temp, ws) = real_temp_dir();
        write_config(&ws);
        write_config(&ws.join("packages"));

        let enclosing = init_enclosing_root(&ws.join("packages/a"));

        assert_eq!(enclosing, Some(ws.join("packages")));
    }

    /// Exclusions don't change which project a directory is inside.
    #[test]
    fn names_the_enclosing_project_inside_an_excluded_directory() {
        let (_temp, ws) = real_temp_dir();
        write_config(&ws);

        let enclosing = init_enclosing_root(&ws.join("node_modules/pkg"));

        assert_eq!(enclosing, Some(ws));
    }

    /// Normally `None`. If the machine has a `depend.json` above the temporary
    /// directory (say `/tmp/depend.json`), that is the enclosing project, and
    /// the `None` case can't be produced here.
    #[test]
    fn without_a_project_above_names_none() {
        let (_temp, root) = real_temp_dir();
        let above = recurse::recurse_upwards(&root, CONFIG_FILE_NAME).unwrap();

        assert_eq!(init_enclosing_root(&root), above);
    }

    #[test]
    fn an_existing_config_is_left_alone() {
        let (_temp, ws) = real_temp_dir();
        write_config(&ws);
        write_config(&ws.join("packages/a"));

        let outcome = init_project(&ws.join("packages/a"), &[]).unwrap();

        assert!(matches!(outcome, InitOutcome::AlreadyExists { .. }));
        assert_eq!(
            fs::read_to_string(ws.join("packages/a").join(CONFIG_FILE_NAME)).unwrap(),
            "{}"
        );
    }
}
