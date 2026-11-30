use std::{fs, path::Path, process::Command};

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn run(command: &str, root: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .args([command, "--root"])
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

#[test]
fn resolves_javascript_specifiers_to_typescript_sources() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    write(
        root,
        "src/resolveSettings.ts",
        r#"import { getPlatform } from "./getPlatform.js";"#,
    );
    write(root, "src/getPlatform.ts", "export const getPlatform = 1;");

    let (success, stdout) = run("analyze-rules", root);

    assert!(success, "expected no violations, got:\n{stdout}");
}

#[test]
fn reports_unresolved_imports_as_undefined_dependencies() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    write(
        root,
        "src/main.ts",
        r#"import { missing } from "./missing.js";"#,
    );

    let (success, stdout) = run("analyze-rules", root);

    assert!(!success, "expected a violation, got:\n{stdout}");
    assert!(
        stdout.contains("undefined-dependency-namespace"),
        "unexpected output:\n{stdout}"
    );
    assert!(
        stdout.contains("./missing.js"),
        "unexpected output:\n{stdout}"
    );
}

#[test]
fn reports_unresolved_imports_from_unclassified_sources() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    write(root, "main.ts", r#"import { missing } from "./missing";"#);

    let (success, stdout) = run("analyze-rules", root);

    assert!(!success, "expected a violation, got:\n{stdout}");
    assert!(
        stdout.contains("undefined-both-namespaces"),
        "unexpected output:\n{stdout}"
    );
}

#[test]
fn ignores_non_source_and_package_imports_and_warns_about_external_ones() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    write(
        root,
        "src/main.ts",
        r#"
            import "./missing.css";
            import icon from "./missing.svg?react";
            import "vue";
            import { x } from "../../outside/missing.js";
        "#,
    );

    let (success, stdout) = run("analyze-rules", root);

    assert!(success, "expected no violations, got:\n{stdout}");
    // Only the import leaving the project is reported, as a scope warning.
    assert_eq!(stdout.matches("depends(").count(), 1, "got:\n{stdout}");
    assert!(
        stdout.contains("depends(scope): Import is outside the project scope: it resolves outside the project root."),
        "got:\n{stdout}"
    );
}

#[test]
fn warns_about_unresolved_imports_into_nested_projects() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    write(
        root,
        "src/main.ts",
        r#"import { x } from "../child/src/missing.js";"#,
    );
    write(
        root,
        "child/depend.json",
        r#"{
            "folders": [{ "namespace": "core", "patterns": ["src/**"] }],
            "rules": [{ "namespaces": ["core"], "allowImports": ["core"] }]
        }"#,
    );
    write(root, "child/src/x.ts", "export const x = 1;");

    let (success, stdout) = run("analyze-rules", root);

    assert!(success, "expected no violations, got:\n{stdout}");
    assert_eq!(stdout.matches("depends(").count(), 1, "got:\n{stdout}");
    assert!(
        stdout.contains("depends(scope): Import is outside the project scope: it points into nested project 'child'."),
        "got:\n{stdout}"
    );
}

#[test]
fn keeps_unresolved_parent_imports_inside_the_project() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write_config(root);
    write(
        root,
        "src/feature/view.ts",
        r#"import { missing } from "../shared/missing.js";"#,
    );

    let (success, stdout) = run("analyze-rules", root);

    assert!(!success, "expected a violation, got:\n{stdout}");
    assert!(
        stdout.contains("undefined-dependency-namespace"),
        "unexpected output:\n{stdout}"
    );
}

#[test]
fn init_ignores_unresolved_imports() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(
        root,
        "src/main.ts",
        r#"
            import { a } from "./a.js";
            import { missing } from "./missing.js";
        "#,
    );
    write(root, "src/a.ts", "export const a = 1;");
    write(root, "src/lonely.ts", r#"import { gone } from "./gone";"#);

    let (success, stdout) = run("init", root);
    assert!(success, "init failed:\n{stdout}");

    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("depend.json")).unwrap()).unwrap();

    let declared: Vec<&str> = config["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["namespace"].as_str().unwrap())
        .collect();

    assert_eq!(declared, vec!["src/a.ts", "src/main.ts"]);
    assert_eq!(
        config["rules"],
        serde_json::json!([{ "namespaces": ["src/main.ts"], "allowImports": ["src/a.ts"] }])
    );
}
