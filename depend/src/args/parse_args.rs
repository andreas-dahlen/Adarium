use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Args, CommandFactory, Parser, Subcommand, error::ErrorKind};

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

/// The commands `depend` runs (`docs/doc.design.md`, *Commands*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Lint,
    Init,
    Lsp,
    ConfigServer,
    Config,
}

pub struct CliArgs {
    pub command: Command,
    /// The command's directory: the one given, or the current directory.
    /// Always an existing directory, resolved to its real path.
    pub root: PathBuf,
    pub exclusions: Vec<String>,
    pub verbose: bool,
    /// Port for `config-server` and `config`. `0` (the default, and the value
    /// for every other command) lets the OS assign one.
    pub port: u16,
}

// The command line as `clap` parses it. These types stay private: the rest
// of depend sees `Command` and `CliArgs`.
//
// `clap` turns `///` doc comments on these types into the help text, so they
// are written for users; notes for maintainers are `//` comments. Every
// command needs a `///` of its own: without one, `clap` describes it with the
// doc comment of a flattened group, such as `SharedFlags`. Help and version
// are `clap`'s own (`-h`/`--help`, `-V`/`--version`, `depend help`); no
// `long_about` or `long_help`, so `-h` and `--help` print the same text, and
// no `propagate_version`, so the version is on the top level only
// (`docs/doc.design.md`, *Commands*).

/// Check imports in JS/TS projects against the rules in their depend.json
#[derive(Parser, Debug)]
#[command(
    name = "depend",
    version,
    after_help = "Without a command, depend runs `lint` on the current directory."
)]
struct Cli {
    // No command means `lint` on the current directory.
    #[command(subcommand)]
    command: Option<CliCommand>,
    #[command(flatten)]
    shared: SharedFlags,
}

// The flags every command accepts, before or after the command. They are
// declared on the top level and on each command, and `parse` combines the
// two. `clap`'s `global = true` would lose values: with it, an `--exclude`
// after the command replaces one given before it.
#[derive(Args, Debug, Default)]
struct SharedFlags {
    // Repeating it changes nothing, so it isn't an error.
    /// Log at debug level to stderr (RUST_LOG overrides it)
    #[arg(long, overrides_with = "verbose")]
    verbose: bool,
    /// Also exclude files and directories with this name, in addition to the
    /// defaults such as node_modules and dist. Repeatable
    #[arg(long, value_name = "name")]
    exclude: Vec<String>,
}

#[derive(Subcommand, Debug)]
enum CliCommand {
    /// Report rule violations in a directory, judged by the project that owns it and by the projects below it
    Lint {
        /// The directory to lint; its project is the nearest depend.json at or above it [default: the current directory]
        #[arg(value_name = "directory", value_parser = parse_directory)]
        directory: Option<PathBuf>,
        #[command(flatten)]
        shared: SharedFlags,
    },
    /// Write a starting depend.json in a directory
    Init {
        /// The directory to write depend.json in [default: the current directory]
        #[arg(value_name = "directory", value_parser = parse_directory)]
        directory: Option<PathBuf>,
        #[command(flatten)]
        shared: SharedFlags,
    },
    /// Run the language server over stdio (started by an editor)
    Lsp {
        // The editor supplies the directory, so it is required.
        /// The directory to discover projects below
        #[arg(value_name = "directory", value_parser = parse_directory)]
        directory: PathBuf,
        #[command(flatten)]
        shared: SharedFlags,
    },
    /// Serve the configuration web app and open it in a browser
    Config(ServerArgs),
    /// Serve the configuration web app and its API without opening a browser
    /// (for editors and tools)
    ConfigServer(ServerArgs),
}

// `config` and `config-server` are one server with the same arguments.
#[derive(Args, Debug)]
struct ServerArgs {
    /// The directory to start from; the API serves the projects under the
    /// nearest depend.json at or above it [default: the current directory]
    #[arg(value_name = "directory", value_parser = parse_directory)]
    directory: Option<PathBuf>,
    /// The port to listen on at 127.0.0.1; 0 lets the operating system choose
    #[arg(long, value_name = "port", default_value_t = 0)]
    port: u16,
    #[command(flatten)]
    shared: SharedFlags,
}

/// Parses `args`, the full command line including the program name. An
/// argument error, help or the version is printed here, in `clap`'s format,
/// and its exit code is returned, so `clap`'s types never leave `args/`.
pub fn parse_args(args: &[String]) -> Result<CliArgs, ExitCode> {
    parse(args).map_err(|error| {
        // `clap` prints help and the version to stdout with exit 0, and
        // argument errors to stderr with exit 2.
        let _ = error.print();
        ExitCode::from(u8::try_from(error.exit_code()).unwrap_or(2))
    })
}

fn parse(args: &[String]) -> Result<CliArgs, clap::Error> {
    let cli = Cli::try_parse_from(args)?;

    let (command, directory, command_flags, port) = match cli.command {
        None => (Command::Lint, None, SharedFlags::default(), 0),
        Some(CliCommand::Lint { directory, shared }) => (Command::Lint, directory, shared, 0),
        Some(CliCommand::Init { directory, shared }) => (Command::Init, directory, shared, 0),
        Some(CliCommand::Lsp { directory, shared }) => (Command::Lsp, Some(directory), shared, 0),
        Some(CliCommand::Config(server)) => (
            Command::Config,
            server.directory,
            server.shared,
            server.port,
        ),
        Some(CliCommand::ConfigServer(server)) => (
            Command::ConfigServer,
            server.directory,
            server.shared,
            server.port,
        ),
    };

    let root = match directory {
        Some(directory) => directory,
        None => parse_directory(".").map_err(|message| {
            Cli::command().error(
                ErrorKind::Io,
                format!("the current directory can't be used: {message}"),
            )
        })?,
    };

    // The defaults, then the names given before the command, then those after.
    let mut exclusions: Vec<String> = DEFAULT_EXCLUDED_FOLDERS
        .iter()
        .map(|folder| folder.to_string())
        .collect();

    for name in cli.shared.exclude.into_iter().chain(command_flags.exclude) {
        if !exclusions.contains(&name) {
            exclusions.push(name);
        }
    }

    Ok(CliArgs {
        command,
        root,
        exclusions,
        verbose: cli.shared.verbose || command_flags.verbose,
        port,
    })
}

/// A command's directory: it must exist and be a directory. It is resolved
/// to its real path. A file is rejected for now; whether `lint` will accept
/// one is undecided (`docs/future-ideas.md`).
fn parse_directory(value: &str) -> Result<PathBuf, String> {
    let path = Path::new(value).canonicalize().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            "no such directory".to_string()
        } else {
            error.to_string()
        }
    })?;

    if !path.is_dir() {
        return Err("not a directory".to_string());
    }

    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        std::iter::once("depend")
            .chain(list.iter().copied())
            .map(str::to_string)
            .collect()
    }

    fn parse_ok(list: &[&str]) -> CliArgs {
        match parse(&args(list)) {
            Ok(config) => config,
            Err(error) => panic!("expected {list:?} to parse, got: {error}"),
        }
    }

    fn parse_error(list: &[&str]) -> clap::Error {
        match parse(&args(list)) {
            Ok(_) => panic!("expected {list:?} to fail"),
            Err(error) => error,
        }
    }

    fn current_directory() -> PathBuf {
        Path::new(".").canonicalize().unwrap()
    }

    // The command and the directory.

    #[test]
    fn no_arguments_means_lint_on_the_current_directory() {
        let config = parse_ok(&[]);

        assert_eq!(config.command, Command::Lint);
        assert_eq!(config.root, current_directory());
        assert_eq!(config.exclusions.len(), DEFAULT_EXCLUDED_FOLDERS.len());
        assert!(!config.verbose);
        assert_eq!(config.port, 0);
    }

    #[test]
    fn every_command_name_parses() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().to_str().unwrap();

        for (list, command) in [
            (vec!["lint"], Command::Lint),
            (vec!["init"], Command::Init),
            (vec!["lsp", directory], Command::Lsp),
            (vec!["config-server"], Command::ConfigServer),
            (vec!["config"], Command::Config),
        ] {
            assert_eq!(parse_ok(&list).command, command, "{list:?}");
        }
    }

    #[test]
    fn an_omitted_directory_is_the_current_directory() {
        for command in ["lint", "init", "config", "config-server"] {
            assert_eq!(parse_ok(&[command]).root, current_directory(), "{command}");
        }
    }

    #[test]
    fn a_directory_is_resolved_to_its_real_path() {
        let temp = tempfile::tempdir().unwrap();
        let real = temp.path().canonicalize().unwrap();
        let directory = temp.path().to_str().unwrap();

        for command in ["lint", "init", "lsp", "config", "config-server"] {
            assert_eq!(parse_ok(&[command, directory]).root, real, "{command}");
        }
    }

    #[test]
    fn lsp_requires_a_directory() {
        assert_eq!(
            parse_error(&["lsp"]).kind(),
            ErrorKind::MissingRequiredArgument
        );
    }

    #[test]
    fn a_directory_that_does_not_exist_is_an_error() {
        let error = parse_error(&["init", "no/such/directory"]);

        assert_eq!(error.kind(), ErrorKind::ValueValidation);
        assert!(error.to_string().contains("no such directory"), "{error}");
    }

    #[test]
    fn a_file_is_not_a_directory() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("depend.json");
        std::fs::write(&file, "{}").unwrap();
        let file = file.to_str().unwrap();

        for command in ["init", "lsp", "config", "config-server"] {
            let error = parse_error(&[command, file]);

            assert_eq!(error.kind(), ErrorKind::ValueValidation, "{command}");
            assert!(error.to_string().contains("not a directory"), "{error}");
        }
    }

    /// Current behaviour only: whether `lint` will accept a file, to lint just
    /// that file, is undecided (`docs/future-ideas.md`). Until then a file is
    /// rejected like any other non-directory.
    #[test]
    fn lint_rejects_a_file_for_now() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("a.ts");
        std::fs::write(&file, "").unwrap();

        let error = parse_error(&["lint", file.to_str().unwrap()]);

        assert_eq!(error.kind(), ErrorKind::ValueValidation);
        assert!(error.to_string().contains("not a directory"), "{error}");
    }

    #[test]
    fn more_than_one_directory_is_an_error() {
        assert_eq!(
            parse_error(&["lint", ".", "."]).kind(),
            ErrorKind::UnknownArgument
        );
    }

    #[test]
    fn depend_without_a_command_takes_no_directory() {
        assert_eq!(parse_error(&["src"]).kind(), ErrorKind::InvalidSubcommand);
    }

    #[test]
    fn a_directory_starting_with_a_dash_goes_after_double_dash() {
        // Taken as the directory, so it is checked like one.
        let error = parse_error(&["lint", "--", "-no-such-directory"]);

        assert_eq!(error.kind(), ErrorKind::ValueValidation);
    }

    #[test]
    fn an_unknown_command_is_an_error() {
        for name in ["bogus", "build-graph", "analyze-rules"] {
            assert_eq!(
                parse_error(&[name]).kind(),
                ErrorKind::InvalidSubcommand,
                "{name}"
            );
        }
    }

    // `--verbose` and `--exclude`, before or after the command.

    #[test]
    fn shared_flags_may_come_before_or_after_the_command() {
        let before = parse_ok(&["--verbose", "--exclude", "generated", "init"]);
        let after = parse_ok(&["init", "--verbose", "--exclude", "generated"]);

        for config in [before, after] {
            assert_eq!(config.command, Command::Init);
            assert!(config.verbose);
            assert!(config.exclusions.contains(&"generated".to_string()));
        }
    }

    #[test]
    fn shared_flags_without_a_command_mean_lint() {
        let config = parse_ok(&["--verbose", "--exclude", "generated"]);

        assert_eq!(config.command, Command::Lint);
        assert!(config.verbose);
        assert!(config.exclusions.contains(&"generated".to_string()));
    }

    #[test]
    fn exclusions_from_both_sides_are_combined() {
        let config = parse_ok(&[
            "--exclude",
            "a",
            "--exclude",
            "node_modules",
            "lint",
            "--exclude",
            "b",
            "--exclude",
            "a",
        ]);

        let added = &config.exclusions[DEFAULT_EXCLUDED_FOLDERS.len()..];
        assert_eq!(added, ["a", "b"]);
    }

    #[test]
    fn verbose_may_be_repeated() {
        for list in [
            vec!["--verbose", "--verbose"],
            vec!["lint", "--verbose", "--verbose"],
            vec!["--verbose", "lint", "--verbose"],
        ] {
            assert!(parse_ok(&list).verbose, "{list:?}");
        }
    }

    #[test]
    fn a_flag_value_may_be_written_with_equals() {
        let config = parse_ok(&["config-server", "--exclude=generated", "--port=4173"]);

        assert!(config.exclusions.contains(&"generated".to_string()));
        assert_eq!(config.port, 4173);
    }

    #[test]
    fn a_value_starting_with_a_dash_needs_equals() {
        assert_eq!(
            parse_error(&["lint", "--exclude", "-weird-"]).kind(),
            ErrorKind::UnknownArgument
        );

        let config = parse_ok(&["lint", "--exclude=-weird-"]);
        assert!(config.exclusions.contains(&"-weird-".to_string()));
    }

    #[test]
    fn exclude_without_a_value_is_an_error() {
        assert_eq!(
            parse_error(&["lint", "--exclude", "--verbose"]).kind(),
            ErrorKind::InvalidValue
        );
    }

    // `--port`.

    #[test]
    fn port_defaults_to_zero() {
        assert_eq!(parse_ok(&["config-server"]).port, 0);
        assert_eq!(parse_ok(&["config"]).port, 0);
    }

    #[test]
    fn port_accepts_an_explicit_value() {
        assert_eq!(parse_ok(&["config-server", "--port", "4173"]).port, 4173);
        assert_eq!(parse_ok(&["config", "--port", "4173"]).port, 4173);
    }

    #[test]
    fn port_accepts_the_bounds() {
        assert_eq!(parse_ok(&["config-server", "--port", "0"]).port, 0);
        assert_eq!(parse_ok(&["config-server", "--port", "65535"]).port, 65535);
    }

    #[test]
    fn port_and_directory_may_come_in_either_order() {
        let temp = tempfile::tempdir().unwrap();
        let real = temp.path().canonicalize().unwrap();
        let directory = temp.path().to_str().unwrap();

        for list in [
            ["config", directory, "--port", "4173"],
            ["config", "--port", "4173", directory],
        ] {
            let config = parse_ok(&list);
            assert_eq!(config.root, real);
            assert_eq!(config.port, 4173);
        }
    }

    #[test]
    fn port_without_a_value_is_an_error() {
        assert_eq!(
            parse_error(&["config-server", "--port"]).kind(),
            ErrorKind::InvalidValue
        );
    }

    #[test]
    fn an_invalid_port_is_an_error() {
        for value in ["abc", "70000", "-1"] {
            let error = parse_error(&["config-server", &format!("--port={value}")]);

            assert_eq!(error.kind(), ErrorKind::ValueValidation, "{value}");
            assert!(error.to_string().contains("for '--port <port>'"), "{error}");
        }
    }

    #[test]
    fn port_is_only_accepted_after_a_server_command() {
        for list in [
            vec!["lint", "--port", "1"],
            vec!["init", "--port", "1"],
            vec!["--port", "1"],
            vec!["--port", "1", "config"],
        ] {
            assert_eq!(
                parse_error(&list).kind(),
                ErrorKind::UnknownArgument,
                "{list:?}"
            );
        }
    }

    #[test]
    fn a_repeated_port_is_an_error() {
        assert_eq!(
            parse_error(&["config", "--port", "1", "--port", "2"]).kind(),
            ErrorKind::ArgumentConflict
        );
    }

    // Unknown arguments.

    #[test]
    fn root_is_no_longer_a_flag() {
        assert_eq!(
            parse_error(&["lint", "--root", "."]).kind(),
            ErrorKind::UnknownArgument
        );
    }

    #[test]
    fn an_unknown_flag_is_an_error() {
        for list in [
            vec!["lint", "--bogus"],
            vec!["lint", "--exlude", "generated"],
            vec!["--bogus"],
        ] {
            assert_eq!(
                parse_error(&list).kind(),
                ErrorKind::UnknownArgument,
                "{list:?}"
            );
        }
    }

    #[test]
    fn a_single_dash_argument_is_an_error() {
        assert_eq!(
            parse_error(&["init", "-x"]).kind(),
            ErrorKind::UnknownArgument
        );
    }

    // Help and version.

    #[test]
    fn the_command_line_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn help_and_version_are_displayed() {
        for list in [
            vec!["--help"],
            vec!["-h"],
            vec!["help"],
            vec!["lint", "--help"],
            vec!["help", "lint"],
            vec!["lsp", "--help"],
        ] {
            assert_eq!(
                parse_error(&list).kind(),
                ErrorKind::DisplayHelp,
                "{list:?}"
            );
        }

        for list in [vec!["--version"], vec!["-V"]] {
            assert_eq!(
                parse_error(&list).kind(),
                ErrorKind::DisplayVersion,
                "{list:?}"
            );
        }
    }

    #[test]
    fn version_is_only_on_the_top_level() {
        for list in [vec!["lint", "--version"], vec!["lint", "-V"]] {
            assert_eq!(
                parse_error(&list).kind(),
                ErrorKind::UnknownArgument,
                "{list:?}"
            );
        }
    }

    #[test]
    fn minus_v_is_an_error() {
        assert_eq!(parse_error(&["-v"]).kind(), ErrorKind::UnknownArgument);
    }

    /// Arguments are read from left to right: those before `--help` or
    /// `--version` must be valid, and those after it are ignored.
    #[test]
    fn help_and_version_act_where_they_are_reached() {
        for (list, kind) in [
            (vec!["lint", "--help", "--bogus"], ErrorKind::DisplayHelp),
            (
                vec!["lint", "--bogus", "--help"],
                ErrorKind::UnknownArgument,
            ),
            (
                vec!["lint", "no/such/directory", "--help"],
                ErrorKind::ValueValidation,
            ),
            (vec!["--help", "--version"], ErrorKind::DisplayHelp),
            (vec!["--version", "--help"], ErrorKind::DisplayVersion),
            (
                vec!["--verbose", "--exclude", "x", "--help"],
                ErrorKind::DisplayHelp,
            ),
        ] {
            assert_eq!(parse_error(&list).kind(), kind, "{list:?}");
        }
    }

    #[test]
    fn help_before_a_command_is_the_top_level_help() {
        let error = parse_error(&["--help", "lint"]);
        let help = error.to_string();

        assert_eq!(error.kind(), ErrorKind::DisplayHelp);
        assert!(help.contains("Usage: depend [OPTIONS] [COMMAND]"), "{help}");
        assert!(help.contains("Commands:"), "{help}");
        assert!(!help.contains("Usage: depend lint"), "{help}");
    }

    #[test]
    fn help_for_an_unknown_command_is_an_error() {
        assert_eq!(
            parse_error(&["help", "bogus"]).kind(),
            ErrorKind::InvalidSubcommand
        );
    }
}
