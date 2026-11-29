mod gather_paths;

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

use crate::dependencies::{
    process_source::{FileData, process_source},
    project_source::gather_paths::gather_paths,
};

#[derive(Debug)]
pub struct ProjectSourceData {
    pub files: HashMap<PathBuf, FileData>,
    pub folders: Vec<PathBuf>,
}

pub(super) fn build_project_source_data(
    root: &Path,
    exclusions: &[&str],
    excluded_paths: &[PathBuf],
) -> io::Result<ProjectSourceData> {
    let paths = gather_paths(root, exclusions, excluded_paths)?;

    let mut project_data = ProjectSourceData {
        files: HashMap::new(),
        folders: paths.folders,
    };

    for path in paths.files {
        match process_file(root, &path) {
            Ok(data) => {
                project_data.files.insert(path, data);
            }
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {}
            Err(error) => {
                log::warn!("Failed to process {}: {error}", path.display());
            }
        }
    }
    Ok(project_data)
}

fn process_file(root: &Path, relative_path: &Path) -> io::Result<FileData> {
    let absolute_path = root.join(relative_path);
    let source = std::fs::read_to_string(absolute_path)?;

    Ok(process_source(&source, relative_path))
}
