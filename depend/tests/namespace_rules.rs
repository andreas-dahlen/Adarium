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

/// Rule names aren't validated: `ap` (a typo for `app`) matches no file, so
/// the rule allows nothing and the import is a violation (`docs/design.md`,
/// *Rule Evaluation*).
#[test]
fn unknown_rule_names_allow_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(
        root,
        "depend.json",
        r#"{
            "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
            "rules": [{ "namespaces": ["app"], "allowImports": ["ap"] }]
        }"#,
    );
    write(root, "src/main.ts", r#"import { b } from "./b";"#);
    write(root, "src/b.ts", "export const b = 1;");

    let (success, stdout) = run("analyze-rules", root);

    assert!(!success, "expected a violation, got:\n{stdout}");
    assert!(
        stdout.contains("disallowed-import"),
        "unexpected output:\n{stdout}"
    );
}

/// `src/ui/view.ts` is `ui` through both its file and its folder slot. The
/// duplicate changes nothing: the `ui → ui` rule allows its import
/// (`docs/design.md`, *Combined Membership*).
#[test]
fn a_namespace_in_both_slots_is_evaluated_once() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(
        root,
        "depend.json",
        r#"{
            "files": [{ "namespace": "ui", "patterns": ["src/ui/view.ts"] }],
            "folders": [{ "namespace": "ui", "patterns": ["src/ui/**"] }],
            "rules": [{ "namespaces": ["ui"], "allowImports": ["ui"] }]
        }"#,
    );
    write(
        root,
        "src/ui/view.ts",
        r#"import { other } from "./other";"#,
    );
    write(root, "src/ui/other.ts", "export const other = 1;");

    let (success, stdout) = run("analyze-rules", root);

    assert!(success, "expected no violations, got:\n{stdout}");
}
