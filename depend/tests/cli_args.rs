//! The command line (`docs/doc.design.md`, *Commands*), as a user sees it: the
//! default command, the directory argument, `--verbose` and `--exclude` on
//! either side of the command, and argument errors. The parsing rules
//! themselves are unit-tested in `src/args/parse_args.rs`.

use std::{fs, path::Path, process::Command};

/// A project with one rule violation, so `lint` visibly runs on it.
fn write_project(root: &Path) {
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("depend.json"), "{}").unwrap();
    fs::write(root.join("src/a.ts"), "import { b } from './b';\n").unwrap();
    fs::write(root.join("src/b.ts"), "export const b = 1;\n").unwrap();
}

/// Exit code, stdout and stderr of `depend <args>`, run in `directory`.
fn depend_in(directory: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .current_dir(directory)
        .args(args)
        .output()
        .expect("Failed to run depend");

    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// `depend lint <directory>`, run from somewhere else.
fn lint_stdout(directory: &Path) -> String {
    let elsewhere = tempfile::tempdir().unwrap();
    depend_in(elsewhere.path(), &["lint", directory.to_str().unwrap()]).1
}

/// `depend` on its own runs `lint` on the current directory.
#[test]
fn no_arguments_runs_lint_on_the_current_directory() {
    let temp = tempfile::tempdir().unwrap();
    write_project(temp.path());

    let (code, stdout, stderr) = depend_in(temp.path(), &[]);

    assert_eq!(code, Some(1), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("Found 1 violations."), "{stdout}");
    assert_eq!(lint_stdout(temp.path()), stdout);
}

#[test]
fn shared_flags_without_a_command_run_lint() {
    let temp = tempfile::tempdir().unwrap();
    write_project(temp.path());

    let (code, stdout, stderr) = depend_in(temp.path(), &["--verbose", "--exclude", "dist"]);

    assert_eq!(code, Some(1), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert_eq!(lint_stdout(temp.path()), stdout);
}

/// A flag before the command belongs to that command; it no longer selects
/// the default command.
#[test]
fn a_flag_before_the_command_applies_to_that_command() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(temp.path().join("src/a.ts"), "import { b } from './b';\n").unwrap();
    fs::write(temp.path().join("src/b.ts"), "export const b = 1;\n").unwrap();

    let (code, stdout, stderr) = depend_in(temp.path(), &["--verbose", "init"]);

    assert_eq!(code, Some(0), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.starts_with("Created "), "{stdout}");
    assert!(temp.path().join("depend.json").is_file());
}

/// `--exclude` before and after the command are combined.
#[test]
fn exclude_before_and_after_the_command_both_apply() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("depend.json"), "{}").unwrap();

    for folder in ["first", "second"] {
        fs::create_dir_all(root.join(folder)).unwrap();
        fs::write(root.join(folder).join("a.ts"), "import { b } from './b';\n").unwrap();
        fs::write(root.join(folder).join("b.ts"), "export const b = 1;\n").unwrap();
    }

    let directory = root.to_str().unwrap();

    let (code, stdout, _) = depend_in(root, &["--exclude", "first", "lint", directory]);
    assert_eq!(code, Some(1), "one folder is still linted:\n{stdout}");
    assert!(stdout.contains("Found 1 violations."), "{stdout}");

    let (code, stdout, stderr) = depend_in(
        root,
        &[
            "--exclude",
            "first",
            "lint",
            directory,
            "--exclude",
            "second",
        ],
    );
    assert_eq!(code, Some(0), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert_eq!(stdout, "");
}

/// Each argument error is reported in `clap`'s format on stderr, exits `2`,
/// and runs nothing.
#[test]
fn argument_errors_exit_2_with_an_error_message() {
    let temp = tempfile::tempdir().unwrap();
    write_project(temp.path());
    let directory = temp.path().to_str().unwrap();
    let file = temp.path().join("depend.json");
    let file = file.to_str().unwrap();

    for (args, expected) in [
        (
            vec!["lsp"],
            "the following required arguments were not provided",
        ),
        (vec!["src"], "unrecognized subcommand 'src'"),
        (vec!["lint", directory, directory], "unexpected argument"),
        (vec!["lint", "no-such-directory"], "no such directory"),
        (vec!["init", file], "not a directory"),
        (vec!["lint", "--port", "1"], "unexpected argument '--port'"),
        (
            vec!["--port", "1", "config"],
            "unexpected argument '--port'",
        ),
        (
            vec!["lint", "--root", directory],
            "unexpected argument '--root'",
        ),
        (
            vec!["config", "--port", "1", "--port", "2"],
            "cannot be used multiple times",
        ),
        (vec!["lint", "--bogus"], "unexpected argument '--bogus'"),
        (vec!["--verbos"], "unexpected argument '--verbos'"),
        // An error before `--help` is reached still wins.
        (
            vec!["lint", "--bogus", "--help"],
            "unexpected argument '--bogus'",
        ),
        // The version is on the top level only, and `-v` means nothing.
        (vec!["lint", "--version"], "unexpected argument '--version'"),
        (vec!["-v"], "unexpected argument '-v'"),
    ] {
        let (code, stdout, stderr) = depend_in(temp.path(), &args);

        assert_eq!(code, Some(2), "{args:?}\nstderr:\n{stderr}");
        assert_eq!(stdout, "", "{args:?}");
        assert!(stderr.starts_with("error: "), "{args:?}\n{stderr}");
        assert!(stderr.contains(expected), "{args:?}\n{stderr}");
    }

    assert!(!temp.path().join("src/depend.json").exists());
}

const COMMANDS: [&str; 5] = ["lint", "init", "lsp", "config", "config-server"];

/// Stdout of `depend <args>` when it exits `0` with nothing on stderr.
fn stdout_of_success(directory: &Path, args: &[&str]) -> String {
    let (code, stdout, stderr) = depend_in(directory, args);

    assert_eq!(code, Some(0), "{args:?}\nstderr:\n{stderr}");
    assert_eq!(stderr, "", "{args:?}");
    stdout
}

/// `--help`, `-h` and `depend help` print the same top-level help.
#[test]
fn help_goes_to_stdout_and_exits_0() {
    let temp = tempfile::tempdir().unwrap();

    let help = stdout_of_success(temp.path(), &["--help"]);
    assert_eq!(stdout_of_success(temp.path(), &["-h"]), help);
    assert_eq!(stdout_of_success(temp.path(), &["help"]), help);

    for line in [
        "Usage: depend [OPTIONS] [COMMAND]",
        "Without a command, depend runs `lint` on the current directory.",
        "-h, --help",
        "-V, --version",
        "(started by an editor)",
        "(for editors and tools)",
    ] {
        assert!(help.contains(line), "{line}\n{help}");
    }

    for command in COMMANDS {
        assert!(
            help.contains(&format!("\n  {command} ")),
            "{command}\n{help}"
        );
    }
}

/// `depend <command> --help` and `depend help <command>` print the same
/// help; `lsp` needs no directory for it.
#[test]
fn command_help_goes_to_stdout_and_exits_0() {
    let temp = tempfile::tempdir().unwrap();

    for command in COMMANDS {
        let help = stdout_of_success(temp.path(), &[command, "--help"]);

        assert!(
            help.contains(&format!("Usage: depend {command} ")),
            "{command}\n{help}"
        );
        assert_eq!(stdout_of_success(temp.path(), &["help", command]), help);
    }
}

#[test]
fn version_goes_to_stdout_and_exits_0() {
    let temp = tempfile::tempdir().unwrap();
    let expected = format!("depend {}\n", env!("CARGO_PKG_VERSION"));

    for flag in ["--version", "-V"] {
        assert_eq!(stdout_of_success(temp.path(), &[flag]), expected, "{flag}");
    }
}

/// `--help` before the command is the top-level help: `clap` acts on it
/// before reading the command.
#[test]
fn help_before_a_command_shows_the_top_level_help() {
    let temp = tempfile::tempdir().unwrap();

    let help = stdout_of_success(temp.path(), &["--help", "lint"]);

    assert_eq!(help, stdout_of_success(temp.path(), &["--help"]));
    assert_ne!(help, stdout_of_success(temp.path(), &["lint", "--help"]));
}

#[test]
fn help_runs_nothing() {
    let temp = tempfile::tempdir().unwrap();

    stdout_of_success(temp.path(), &["init", "--help"]);

    assert!(!temp.path().join("depend.json").exists());
}

/// `build-graph` was removed; it is now an unknown command like any other.
#[test]
fn build_graph_is_an_unknown_command() {
    let temp = tempfile::tempdir().unwrap();

    let (code, stdout, stderr) = depend_in(temp.path(), &["build-graph"]);

    assert_eq!(code, Some(2), "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("error: unrecognized subcommand 'build-graph'"),
        "{stderr}"
    );
}

/// `analyze-rules` was renamed to `lint`, with no alias.
#[test]
fn analyze_rules_is_an_unknown_command() {
    let temp = tempfile::tempdir().unwrap();

    let (code, stdout, stderr) = depend_in(temp.path(), &["analyze-rules"]);

    assert_eq!(code, Some(2), "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("error: unrecognized subcommand 'analyze-rules'"),
        "{stderr}"
    );
}
