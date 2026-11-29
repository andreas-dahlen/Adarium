use std::path::{Path, PathBuf};

const DEFAULT_EXCLUDED_FOLDERS: &[&str] = &[
    ".git",
    ".vitest",
    ".vite",
    "node_modules",
    "target",
    "dist",
    "build",
    "coverage",
    ".next",
    ".nuxt",
];

pub struct AppConfig {
    pub command: String,
    pub root: PathBuf,
    pub exclusions: Vec<String>,
    pub verbose: bool,
}

pub fn process_args(args: &[String]) -> Result<AppConfig, Box<dyn std::error::Error>> {
    let command = args
        .first()
        .cloned()
        .unwrap_or_else(|| "analyze-rules".to_string());

    let verbose = args.iter().any(|arg| arg == "--verbose");

    let root = match args.iter().position(|arg| arg == "--root") {
        Some(index) => {
            let root = args
                .get(index + 1)
                .filter(|value| !value.starts_with("--"))
                .ok_or("--root requires a directory argument")?;

            Path::new(root).canonicalize()?
        }
        None => Path::new(".").canonicalize()?,
    };

    let mut exclusions: Vec<String> = DEFAULT_EXCLUDED_FOLDERS
        .iter()
        .map(|folder| folder.to_string())
        .collect();

    let mut index = 0;

    while index < args.len() {
        if args[index] == "--exclude" {
            let folder = args
                .get(index + 1)
                .filter(|value| !value.starts_with("--"))
                .ok_or("--exclude requires a folder name")?;

            if !exclusions.contains(folder) {
                exclusions.push(folder.clone());
            }

            index += 1;
        }

        index += 1;
    }

    Ok(AppConfig {
        command,
        root,
        exclusions,
        verbose,
    })
}
