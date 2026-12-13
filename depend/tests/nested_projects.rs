use std::{fs, path::Path, process::Command};

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn analyze(root: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lint")
        .arg(root)
        .output()
        .expect("Failed to run depend");

    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

/// The parent's config classifies nothing under `child/`, so any traversal
/// into the nested project, or any import into it, would be reported.
fn write_parent(root: &Path) {
    write(
        root,
        "depend.json",
        r#"{
            "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
            "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
        }"#,
    );
    write(
        root,
        "src/main.ts",
        r#"import { x } from "../child/src/x";"#,
    );
}

#[test]
fn parent_does_not_analyse_nested_project() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_parent(root);
    write(
        root,
        "child/depend.json",
        r#"{
            "folders": [{ "namespace": "core", "patterns": ["src/**"] }],
            "rules": [{ "namespaces": ["core"], "allowImports": ["core"] }]
        }"#,
    );
    write(root, "child/src/x.ts", r#"import { y } from "./y";"#);
    write(root, "child/src/y.ts", "export const y = 1;");

    let (success, stdout) = analyze(root);

    assert!(success, "expected no violations, got:\n{stdout}");
    // The parent's import into the child is reported, but only as a warning.
    assert!(
        stdout.contains("depends(scope): Import is outside the project scope: it points into nested project 'child'."),
        "got:\n{stdout}"
    );
    assert!(
        stdout.contains("Found 0 violations, 1 warnings."),
        "got:\n{stdout}"
    );
}

#[test]
fn nested_project_reports_its_own_violations_once() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_parent(root);
    // No rules: the import within the child's namespace is disallowed.
    write(
        root,
        "child/depend.json",
        r#"{ "folders": [{ "namespace": "core", "patterns": ["src/**"] }] }"#,
    );
    write(root, "child/src/x.ts", r#"import { y } from "./y";"#);
    write(root, "child/src/y.ts", "export const y = 1;");

    let (success, stdout) = analyze(root);

    assert!(!success);
    assert_eq!(
        stdout.matches("depends(disallowed-import)").count(),
        1,
        "expected exactly one violation, got:\n{stdout}"
    );
    assert!(stdout.contains("╭─[src/x.ts:"), "got:\n{stdout}");
    // The parent's import into the child is a scope warning, not a violation.
    assert_eq!(
        stdout.matches("depends(scope)").count(),
        1,
        "got:\n{stdout}"
    );
}

/// `depend lint --verbose <root>`: exit code, stdout and stderr.
fn lint_verbose(root: &Path) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lint")
        .arg(root)
        .arg("--verbose")
        .output()
        .expect("Failed to run depend");

    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// A project with one violation, in `src/a.ts`.
fn write_project_with_a_violation(root: &Path) {
    write(root, "depend.json", "{}");
    write(root, "src/a.ts", "import { b } from './b';\n");
    write(root, "src/b.ts", "export const b = 1;\n");
}

/// Builds `root/chain/…`, a chain of real directories whose path is longer
/// than any platform allows (over 8192 bytes), with a nested project's
/// `depend.json` at the bottom. Each segment is created through a short
/// symlink at `root`, so no path given to the OS is long. The same
/// construction as in `recurse`'s tests, where it is explained.
#[cfg(unix)]
fn build_long_chain(root: &Path) {
    let name = "d".repeat(100);
    let segment: std::path::PathBuf = std::iter::repeat_n(name.as_str(), 6).collect();

    let mut real_end = std::path::PathBuf::from("chain");
    let mut short_end = std::path::PathBuf::from("chain");
    let mut rung = 0;

    while root.join(&real_end).as_os_str().len() <= 8192 {
        fs::create_dir_all(root.join(&short_end).join(&segment)).unwrap();
        real_end.push(&segment);

        rung += 1;
        let link = format!("l{rung}");
        std::os::unix::fs::symlink(short_end.join(&segment), root.join(&link)).unwrap();
        short_end = std::path::PathBuf::from(link);
    }

    fs::write(root.join(&short_end).join("depend.json"), "{}").unwrap();
}

/// A directory discovery can't read is reported as a warning, and changes
/// nothing else: the result is the one for the same project without it. A
/// path too long to inspect fails the same way as root, so this always runs.
#[cfg(unix)]
#[test]
fn reports_what_discovery_cannot_read_without_changing_the_result() {
    let plain = tempfile::tempdir().unwrap();
    write_project_with_a_violation(plain.path());

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    if root.as_os_str().len() > 300 {
        eprintln!("skipped: the temporary directory's path is unusually long");
        return;
    }
    write_project_with_a_violation(root);
    build_long_chain(root);

    let (code, stdout, stderr) = lint_verbose(root);
    let (plain_code, plain_stdout, _) = lint_verbose(plain.path());

    assert!(
        stderr.contains("while discovering projects"),
        "stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("A project inside it would not be found."),
        "stderr:\n{stderr}"
    );
    assert_eq!(code, plain_code, "stderr:\n{stderr}");
    assert_eq!(stdout, plain_stdout);

    temp.close().unwrap();
}

/// From a subdirectory, discovery walks once, from the owning project's root,
/// so a directory it can't read below the subdirectory is reported once.
#[cfg(unix)]
#[test]
fn from_a_subdirectory_reports_what_discovery_cannot_read_once() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    if root.as_os_str().len() > 300 {
        eprintln!("skipped: the temporary directory's path is unusually long");
        return;
    }
    write_project_with_a_violation(root);
    build_long_chain(&root.join("src"));

    let (code, _, stderr) = lint_verbose(&root.join("src"));

    assert_eq!(
        stderr.matches("while discovering projects").count(),
        1,
        "stderr:\n{stderr}"
    );
    assert_eq!(code, Some(1), "the violation in src/a.ts still counts");

    temp.close().unwrap();
}
