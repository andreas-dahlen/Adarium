//! `lint` applies the configuration checks every entry point applies
//! (`docs/doc.design.md`, *Configuration Validity*). The checks themselves are
//! unit-tested in `config/`, `namespaces/` and `violations/`; these tests
//! cover how `lint` meets a failure and a warning.

use std::{fs, path::Path, process::Command};

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

/// `(exit code, stdout, stderr)` of `depend lint <root> [args]`.
fn lint(root: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lint")
        .arg(root)
        .args(args)
        .output()
        .expect("Failed to run depend");

    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// A project whose `depend.json` has an unknown key, and one with two
/// invalid patterns, both fail; the valid project above them is still
/// linted.
#[test]
fn a_configuration_that_fails_its_checks_fails_its_project() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    write(&root, "depend.json", "{}");
    write(&root, "src/main.ts", "import { t } from './t';");
    write(&root, "src/t.ts", "");
    write(&root, "packages/keys/depend.json", r#"{ "folder": [] }"#);
    write(
        &root,
        "packages/globs/depend.json",
        r#"{
            "folders": [{ "namespace": "app", "patterns": ["src/["] }],
            "files": [{ "namespace": "x", "patterns": ["x/{"] }]
        }"#,
    );

    let (code, stdout, stderr) = lint(&root, &[]);

    assert_eq!(code, Some(1), "stderr:\n{stderr}");
    assert!(stdout.contains("src/main.ts"), "{stdout}");

    let keys = format!(
        "Failed to analyze project {:?}: depend.json is invalid: unknown field `folder`",
        root.join("packages/keys")
    );
    assert!(stderr.contains(&keys), "{stderr}");

    // Every invalid pattern, each with its collection and namespace.
    let globs = format!(
        "Failed to analyze project {:?}: invalid glob patterns in depend.json: in folders, namespace \"app\": ",
        root.join("packages/globs")
    );
    assert!(stderr.contains(&globs), "{stderr}");
    assert!(
        stderr.contains("'src/['") && stderr.contains("; in files, namespace \"x\": "),
        "{stderr}"
    );
    assert!(stderr.contains("'x/{'"), "{stderr}");
}

/// Warnings are logged at warning level, and the configuration is used as
/// written: they never change the exit code.
#[test]
fn a_configuration_warning_is_logged_and_changes_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write(
        root,
        "depend.json",
        r#"{
            "folders": [
                { "namespace": "app", "patterns": ["src/**"] },
                { "namespace": "old", "patterns": ["./lib/**"] }
            ],
            "rules": [{ "namespaces": ["app"], "allowImports": ["app", "ap"] }]
        }"#,
    );
    write(root, "src/main.ts", "import { t } from './t';");
    write(root, "src/t.ts", "");

    let (quiet_code, quiet_stdout, quiet_stderr) = lint(root, &[]);
    let (code, stdout, stderr) = lint(root, &["--verbose"]);

    assert_eq!((quiet_code, code), (Some(0), Some(0)), "stderr:\n{stderr}");
    assert_eq!(quiet_stdout, stdout);
    assert!(
        !quiet_stderr.contains("Configuration warning"),
        "{quiet_stderr}"
    );

    for warning in [
        "pattern \"./lib/**\" of namespace \"old\" in folders can never match: it has a `.` component",
        "rule 1 names namespace \"ap\" in allowImports, which no declaration has",
    ] {
        assert!(stderr.contains(warning), "{stderr}");
    }
}
