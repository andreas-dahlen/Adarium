use std::{fs, path::Path, process::Command};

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
