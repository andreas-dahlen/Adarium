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

/// Every file under `src/` is in `app`, and `app` may import `app`.
fn write_config(root: &Path) {
    write(
        root,
        "depend.json",
        r#"{
            "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
            "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
        }"#,
    );
}

const OUTSIDE_ROOT: &str =
    "depends(scope): Import is outside the project scope: it resolves outside the project root.";

#[test]
fn resolved_import_outside_the_root_is_a_warning() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");

    write_config(&root);
    write(
        &root,
        "src/main.ts",
        r#"import { shared } from "../../shared/x.ts";"#,
    );
    write(temp.path(), "shared/x.ts", "export const shared = 1;");

    let (success, stdout) = analyze(&root);

    assert!(success, "warnings must not fail the run:\n{stdout}");
    assert!(stdout.contains(OUTSIDE_ROOT), "got:\n{stdout}");
    // The warning names the importing file and shows the specifier.
    assert!(stdout.contains("╭─[src/main.ts:1:"), "got:\n{stdout}");
    assert!(stdout.contains("../../shared/x.ts"), "got:\n{stdout}");
    assert!(
        stdout.contains("Found 0 violations, 1 warnings."),
        "got:\n{stdout}"
    );
}

#[test]
fn unresolved_import_outside_the_root_is_a_warning() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    write(
        root,
        "src/main.ts",
        r#"import { gone } from "../../gone.js";"#,
    );

    let (success, stdout) = analyze(root);

    assert!(success, "warnings must not fail the run:\n{stdout}");
    assert_eq!(stdout.matches("depends(").count(), 1, "got:\n{stdout}");
    assert!(stdout.contains(OUTSIDE_ROOT), "got:\n{stdout}");
}

#[test]
fn unresolved_import_inside_the_project_is_not_a_scope_warning() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    write(
        root,
        "src/feature/view.ts",
        r#"import { missing } from "../missing.js";"#,
    );

    let (success, stdout) = analyze(root);

    assert!(!success, "expected a violation, got:\n{stdout}");
    assert!(
        stdout.contains("depends(undefined-dependency-namespace)"),
        "got:\n{stdout}"
    );
    assert!(!stdout.contains("depends(scope)"), "got:\n{stdout}");
    assert!(stdout.contains("Found 1 violations."), "got:\n{stdout}");
}

#[test]
fn scope_warnings_do_not_change_the_exit_code_for_violations() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    // `main.ts` is outside `src/`, so its in-project import is a violation.
    write(
        root,
        "main.ts",
        concat!(
            "import { a } from \"./src/a.ts\";\n",
            "import { gone } from \"../gone.ts\";\n",
        ),
    );
    write(root, "src/a.ts", "export const a = 1;");

    let (success, stdout) = analyze(root);

    assert!(!success, "the violation must still fail the run:\n{stdout}");
    assert!(
        stdout.contains("depends(undefined-source-namespace)"),
        "got:\n{stdout}"
    );
    assert!(stdout.contains(OUTSIDE_ROOT), "got:\n{stdout}");
    assert!(
        stdout.contains("Found 1 violations, 1 warnings."),
        "got:\n{stdout}"
    );
}

#[test]
fn imports_across_project_boundaries_are_reported_once() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    write(
        root,
        "src/main.ts",
        r#"import { x } from "../child/src/x";"#,
    );
    write(root, "child/depend.json", "{}");
    write(
        root,
        "child/src/x.ts",
        r#"import { main } from "../../src/main";"#,
    );

    let (success, stdout) = analyze(root);

    assert!(success, "got:\n{stdout}");
    // Each import belongs to exactly one project, so each is reported once:
    // the parent's import into the child, and the child's import out of its root.
    assert_eq!(
        stdout.matches("depends(scope)").count(),
        2,
        "got:\n{stdout}"
    );
    assert!(
        stdout.contains("it points into nested project 'child'."),
        "got:\n{stdout}"
    );
    assert!(stdout.contains(OUTSIDE_ROOT), "got:\n{stdout}");
}
