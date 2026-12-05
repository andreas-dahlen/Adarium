//! The command line (`docs/design.md`, *Commands*): a leading flag means the
//! default command, and unknown flags are errors.

use std::{fs, path::Path, process::Command};

/// A project with one rule violation, so `analyze-rules` visibly runs on it.
fn write_project(root: &Path) {
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("depend.json"), "{}").unwrap();
    fs::write(root.join("src/a.ts"), "import { b } from './b';\n").unwrap();
    fs::write(root.join("src/b.ts"), "export const b = 1;\n").unwrap();
}

/// Exit code, stdout and stderr of `depend <args>`.
fn depend(args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .args(args)
        .output()
        .expect("Failed to run depend");

    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn a_leading_flag_runs_analyze_rules() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_str().unwrap();
    write_project(temp.path());

    let (code, stdout, stderr) = depend(&["--root", root]);

    assert_eq!(code, Some(1), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("Found 1 violations."), "{stdout}");
    assert_eq!(depend(&["analyze-rules", "--root", root]).1, stdout);
}

#[test]
fn an_unknown_flag_fails_with_exit_code_2() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_str().unwrap();
    write_project(temp.path());

    let (code, stdout, stderr) = depend(&["analyze-rules", "--root", root, "--bogus"]);

    assert_eq!(code, Some(2), "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("Invalid arguments: unknown flag '--bogus'"),
        "{stderr}"
    );
}

#[test]
fn a_misspelled_flag_after_a_leading_flag_fails_with_exit_code_2() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_str().unwrap();
    write_project(temp.path());

    let (code, stdout, stderr) = depend(&["--root", root, "--verbos"]);

    assert_eq!(code, Some(2), "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("Invalid arguments: unknown flag '--verbos'"),
        "{stderr}"
    );
}

/// `build-graph` was removed; it is now an unknown command like any other.
#[test]
fn build_graph_is_an_unknown_command() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_str().unwrap();
    write_project(temp.path());

    let (code, stdout, stderr) = depend(&["build-graph", "--root", root]);

    assert_eq!(code, Some(2), "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("Invalid arguments: unknown command 'build-graph'"),
        "{stderr}"
    );
}
