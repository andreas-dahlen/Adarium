//! The walks don't follow symlinks (`docs/design.md`, *Project Boundaries*
//! and *Analysed Imports*); imports through a symlink are still resolved to
//! their real target.
#![cfg(unix)]

use std::{fs, os::unix::fs::symlink, path::Path, process::Command};

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn analyze(root: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .args(["analyze-rules", "--root"])
        .arg(root)
        .output()
        .expect("Failed to run depend");

    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

/// A symlink back to the project root used to be walked until the OS gave
/// up: every level was discovered as a nested project, and each one reported
/// the real files' imports as outside its root (40 scope warnings).
#[test]
fn a_symlink_loop_is_neither_a_project_nor_analysed() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(
        root,
        "depend.json",
        r#"{
            "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
            "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
        }"#,
    );
    write(root, "src/real/a.ts", "import { b } from './b';\n");
    write(root, "src/real/b.ts", "export const b = 1;\n");
    symlink("..", root.join("src/loop")).unwrap();

    let (success, stdout) = analyze(root);

    assert!(success, "unexpected output:\n{stdout}");
    assert_eq!(stdout, "", "unexpected output:\n{stdout}");
}

/// A symlinked directory isn't a second copy of its files: the violation in
/// `src/real/a.ts` is reported once, under its real path.
#[test]
fn a_symlinked_directory_does_not_duplicate_files() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    // No rules: every import is a violation.
    write(root, "depend.json", "{}");
    write(root, "src/real/a.ts", "import { b } from './b';\n");
    write(root, "src/real/b.ts", "export const b = 1;\n");
    symlink("real", root.join("src/link")).unwrap();

    let (success, stdout) = analyze(root);

    assert!(!success, "expected a violation, got:\n{stdout}");
    assert_eq!(
        stdout.matches("╭─[").count(),
        1,
        "unexpected output:\n{stdout}"
    );
    assert!(
        stdout.contains("╭─[src/real/a.ts:1:"),
        "unexpected output:\n{stdout}"
    );
}
