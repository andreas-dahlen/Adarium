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
    /// Port for `config-server`. `0` (the default) lets the OS assign one.
    pub port: u16,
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

    let port = match args.iter().position(|arg| arg == "--port") {
        Some(index) => {
            let value = args
                .get(index + 1)
                .filter(|value| !value.starts_with("--"))
                .ok_or("--port requires a port number")?;

            value.parse::<u16>().map_err(|_| {
                format!("--port must be a number between 0 and 65535, got '{value}'")
            })?
        }
        None => 0,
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
        port,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    fn parse(list: &[&str]) -> AppConfig {
        match process_args(&args(list)) {
            Ok(config) => config,
            Err(error) => panic!("expected {list:?} to parse, got: {error}"),
        }
    }

    fn parse_error(list: &[&str]) -> String {
        match process_args(&args(list)) {
            Ok(_) => panic!("expected {list:?} to fail"),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn port_defaults_to_zero() {
        assert_eq!(parse(&["config-server"]).port, 0);
    }

    #[test]
    fn port_accepts_an_explicit_value() {
        assert_eq!(parse(&["config-server", "--port", "4173"]).port, 4173);
    }

    #[test]
    fn port_accepts_zero_explicitly() {
        assert_eq!(parse(&["config-server", "--port", "0"]).port, 0);
    }

    #[test]
    fn port_accepts_the_maximum_value() {
        assert_eq!(parse(&["config-server", "--port", "65535"]).port, 65535);
    }

    #[test]
    fn port_without_a_value_is_an_error() {
        let error = parse_error(&["config-server", "--port"]);

        assert_eq!(error, "--port requires a port number");
    }

    #[test]
    fn port_followed_by_another_flag_is_an_error() {
        let error = parse_error(&["config-server", "--port", "--verbose"]);

        assert_eq!(error, "--port requires a port number");
    }

    #[test]
    fn non_numeric_port_is_an_error() {
        let error = parse_error(&["config-server", "--port", "abc"]);

        assert_eq!(
            error,
            "--port must be a number between 0 and 65535, got 'abc'"
        );
    }

    #[test]
    fn out_of_range_port_is_an_error() {
        let error = parse_error(&["config-server", "--port", "70000"]);

        assert_eq!(
            error,
            "--port must be a number between 0 and 65535, got '70000'"
        );
    }

    #[test]
    fn negative_port_is_an_error() {
        let error = parse_error(&["config-server", "--port", "-1"]);

        assert_eq!(
            error,
            "--port must be a number between 0 and 65535, got '-1'"
        );
    }

    #[test]
    fn existing_flags_still_parse_alongside_port() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_str().unwrap();

        let config = parse(&[
            "config-server",
            "--root",
            root,
            "--exclude",
            "generated",
            "--verbose",
            "--port",
            "4173",
        ]);

        assert_eq!(config.command, "config-server");
        assert_eq!(config.root, temp.path().canonicalize().unwrap());
        assert!(config.exclusions.contains(&"generated".to_string()));
        assert!(config.exclusions.contains(&"node_modules".to_string()));
        assert!(config.verbose);
        assert_eq!(config.port, 4173);
    }

    #[test]
    fn existing_flags_are_unchanged_without_port() {
        let config = parse(&["analyze-rules"]);

        assert_eq!(config.command, "analyze-rules");
        assert_eq!(config.root, Path::new(".").canonicalize().unwrap());
        assert_eq!(config.exclusions.len(), DEFAULT_EXCLUDED_FOLDERS.len());
        assert!(!config.verbose);
        assert_eq!(config.port, 0);
    }
}
