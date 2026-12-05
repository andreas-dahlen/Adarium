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

/// The commands `depend` runs (`docs/design.md`, *Commands*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    AnalyzeRules,
    Init,
    Lsp,
    ConfigServer,
    Config,
}

impl Command {
    /// The command named `name` on the command line, if there is one.
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "analyze-rules" => Some(Self::AnalyzeRules),
            "init" => Some(Self::Init),
            "lsp" => Some(Self::Lsp),
            "config-server" => Some(Self::ConfigServer),
            "config" => Some(Self::Config),
            _ => None,
        }
    }
}

pub struct CliArgs {
    pub command: Command,
    pub root: PathBuf,
    pub exclusions: Vec<String>,
    pub verbose: bool,
    /// Port for `config-server`. `0` (the default) lets the OS assign one.
    pub port: u16,
}

/// Flags followed by a value, and flags that stand alone. Every other
/// argument that starts with `--` is an error.
const VALUE_FLAGS: &[&str] = &["--root", "--exclude", "--port"];
const SWITCHES: &[&str] = &["--verbose"];

pub fn parse_args(args: &[String]) -> Result<CliArgs, Box<dyn std::error::Error>> {
    // The command is the first argument unless that is a flag: with no
    // arguments, or a leading flag (`depend --root x`), it is the default.
    let (command_name, args) = match args.split_first() {
        Some((first, rest)) if !first.starts_with("--") => (Some(first), rest),
        _ => (None, args),
    };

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

    // Last, so a known flag's own error (e.g. a missing value) comes first.
    reject_unknown_flags(args)?;

    // After the flags, so a flag error is reported before an unknown command,
    // as it was when `main` rejected unknown commands.
    let command = match command_name {
        Some(name) => {
            Command::from_name(name).ok_or_else(|| format!("unknown command '{name}'"))?
        }
        None => Command::AnalyzeRules,
    };

    Ok(CliArgs {
        command,
        root,
        exclusions,
        verbose,
        port,
    })
}

/// Fails on the first argument that starts with `--` and is not a known
/// flag. A value-taking flag's value is skipped, so `--exclude foo` never
/// reports `foo`.
fn reject_unknown_flags(args: &[String]) -> Result<(), String> {
    let mut index = 0;

    while index < args.len() {
        let arg = args[index].as_str();

        if VALUE_FLAGS.contains(&arg) {
            if args
                .get(index + 1)
                .is_some_and(|value| !value.starts_with("--"))
            {
                index += 1;
            }
        } else if arg.starts_with("--") && !SWITCHES.contains(&arg) {
            return Err(format!(
                "unknown flag '{arg}' (expected --root, --exclude, --port or --verbose)"
            ));
        }

        index += 1;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    fn parse(list: &[&str]) -> CliArgs {
        match parse_args(&args(list)) {
            Ok(config) => config,
            Err(error) => panic!("expected {list:?} to parse, got: {error}"),
        }
    }

    fn parse_error(list: &[&str]) -> String {
        match parse_args(&args(list)) {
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

        assert_eq!(config.command, Command::ConfigServer);
        assert_eq!(config.root, temp.path().canonicalize().unwrap());
        assert!(config.exclusions.contains(&"generated".to_string()));
        assert!(config.exclusions.contains(&"node_modules".to_string()));
        assert!(config.verbose);
        assert_eq!(config.port, 4173);
    }

    #[test]
    fn existing_flags_are_unchanged_without_port() {
        let config = parse(&["analyze-rules"]);

        assert_eq!(config.command, Command::AnalyzeRules);
        assert_eq!(config.root, Path::new(".").canonicalize().unwrap());
        assert_eq!(config.exclusions.len(), DEFAULT_EXCLUDED_FOLDERS.len());
        assert!(!config.verbose);
        assert_eq!(config.port, 0);
    }

    #[test]
    fn a_leading_flag_means_the_default_command() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_str().unwrap();

        let config = parse(&["--root", root, "--verbose"]);

        assert_eq!(config.command, Command::AnalyzeRules);
        assert_eq!(config.root, temp.path().canonicalize().unwrap());
        assert!(config.verbose);
    }

    #[test]
    fn a_leading_switch_means_the_default_command() {
        let config = parse(&["--verbose"]);

        assert_eq!(config.command, Command::AnalyzeRules);
        assert!(config.verbose);
    }

    #[test]
    fn every_command_name_parses() {
        for (name, command) in [
            ("analyze-rules", Command::AnalyzeRules),
            ("init", Command::Init),
            ("lsp", Command::Lsp),
            ("config-server", Command::ConfigServer),
            ("config", Command::Config),
        ] {
            assert_eq!(parse(&[name, "--verbose"]).command, command, "{name}");
        }
    }

    #[test]
    fn an_unknown_command_is_an_error() {
        assert_eq!(parse_error(&["bogus"]), "unknown command 'bogus'");
        assert_eq!(
            parse_error(&["build-graph"]),
            "unknown command 'build-graph'"
        );
    }

    /// As before the enum: flag errors win over an unknown command.
    #[test]
    fn flag_errors_are_reported_before_an_unknown_command() {
        assert!(
            parse_error(&["bogus", "--bad"]).starts_with("unknown flag '--bad'"),
            "unknown flag first"
        );
        assert_eq!(
            parse_error(&["bogus", "--port"]),
            "--port requires a port number"
        );
    }

    #[test]
    fn an_unknown_flag_is_an_error() {
        let error = parse_error(&["analyze-rules", "--bogus"]);

        assert_eq!(
            error,
            "unknown flag '--bogus' (expected --root, --exclude, --port or --verbose)"
        );
    }

    #[test]
    fn a_misspelled_flag_is_an_error() {
        let error = parse_error(&["analyze-rules", "--exlude", "generated"]);

        assert!(error.starts_with("unknown flag '--exlude'"), "{error}");
    }

    #[test]
    fn an_unknown_leading_flag_is_an_error() {
        let error = parse_error(&["--bogus"]);

        assert!(error.starts_with("unknown flag '--bogus'"), "{error}");
    }

    /// `--root=x` isn't supported; it used to be ignored silently, which
    /// analysed the current directory instead.
    #[test]
    fn an_inline_flag_value_is_an_error() {
        let error = parse_error(&["analyze-rules", "--root=src"]);

        assert!(error.starts_with("unknown flag '--root=src'"), "{error}");
    }

    #[test]
    fn flag_values_are_not_taken_for_flags() {
        let config = parse(&["analyze-rules", "--exclude", "-weird-", "--verbose"]);

        assert!(config.exclusions.contains(&"-weird-".to_string()));
    }

    #[test]
    fn a_missing_value_is_reported_before_an_unknown_flag() {
        let error = parse_error(&["analyze-rules", "--exclude", "--bogus"]);

        assert_eq!(error, "--exclude requires a folder name");
    }
}
