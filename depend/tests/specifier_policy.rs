use std::{fs, path::Path, process::Command};

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn analyze(root: &Path) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .args(["analyze-rules", "--root"])
        .arg(root)
        .output()
        .expect("Failed to run depend");

    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// `policy` is the raw JSON property, or empty to leave it out. Every file
/// under `src/` is in `app`, and `app` may import `app`, so the only
/// diagnostics are specifier warnings.
fn write_project(root: &Path, policy: &str) {
    write(
        root,
        "depend.json",
        &format!(
            r#"{{
                {policy}
                "folders": [{{ "namespace": "app", "patterns": ["src/**"] }}],
                "rules": [{{ "namespaces": ["app"], "allowImports": ["app"] }}]
            }}"#
        ),
    );
    write(
        root,
        "src/main.ts",
        concat!(
            "import { a } from \"./a.ts\";\n",
            "import { b } from \"./b.js\";\n",
            "import { c } from \"./c\";\n",
            "import { lib } from \"./lib\";\n",
            "import { gone } from \"./gone.ts\";\n",
        ),
    );
    write(root, "src/a.ts", "export const a = 1;");
    write(root, "src/b.ts", "export const b = 1;");
    write(root, "src/c.ts", "export const c = 1;");
    write(root, "src/lib/index.ts", "export const lib = 1;");
}

const EXACT: &str = "depends(specifier): Import uses an exact extension.";
const SUBSTITUTED: &str = "depends(specifier): Import uses a substituted extension.";
const INFERRED: &str = "depends(specifier): Import uses an inferred extension.";
const DIRECTORY: &str = "depends(specifier): Import uses directory index resolution.";

/// Runs the fixture and returns the specifier warnings, checking that the
/// unresolved `./gone.ts` is the only violation and that warnings never
/// change the outcome.
fn specifier_warnings(policy: &str) -> Vec<&'static str> {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write_project(root, policy);

    let (success, stdout, _) = analyze(root);

    assert!(!success, "the unresolved import is a violation:\n{stdout}");
    assert_eq!(
        stdout
            .matches("depends(undefined-dependency-namespace)")
            .count(),
        1,
        "got:\n{stdout}"
    );

    let warnings: Vec<_> = [EXACT, SUBSTITUTED, INFERRED, DIRECTORY]
        .into_iter()
        .filter(|warning| stdout.contains(warning))
        .collect();

    assert_eq!(
        stdout.matches("depends(specifier)").count(),
        warnings.len(),
        "got:\n{stdout}"
    );

    let summary = if warnings.is_empty() {
        "Found 1 violations.".to_string()
    } else {
        format!("Found 1 violations, {} warnings.", warnings.len())
    };
    assert!(stdout.contains(&summary), "got:\n{stdout}");

    warnings
}

#[test]
fn missing_policy_defaults_to_any() {
    assert!(specifier_warnings("").is_empty());
}

#[test]
fn any_accepts_every_form() {
    assert!(specifier_warnings(r#""specifierPolicy": "any","#).is_empty());
}

#[test]
fn explicit_accepts_exact_and_substituted_forms() {
    assert_eq!(
        specifier_warnings(r#""specifierPolicy": "explicit","#),
        vec![INFERRED, DIRECTORY]
    );
}

#[test]
fn source_accepts_only_exact_forms() {
    assert_eq!(
        specifier_warnings(r#""specifierPolicy": "source","#),
        vec![SUBSTITUTED, INFERRED, DIRECTORY]
    );
}

#[test]
fn specifier_warnings_alone_do_not_fail_the_run() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(
        root,
        "depend.json",
        r#"{
            "specifierPolicy": "source",
            "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
            "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
        }"#,
    );
    write(root, "src/main.ts", r#"import { a } from "./a";"#);
    write(root, "src/a.ts", "export const a = 1;");

    let (success, stdout, _) = analyze(root);

    assert!(success, "warnings must not fail the run:\n{stdout}");
    assert!(stdout.contains(INFERRED), "got:\n{stdout}");
    assert!(
        stdout.contains("Found 0 violations, 1 warnings."),
        "got:\n{stdout}"
    );
}

#[test]
fn violation_and_specifier_warning_coexist_for_one_import() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    // No rules, so the import is also disallowed.
    write(
        root,
        "depend.json",
        r#"{
            "specifierPolicy": "explicit",
            "folders": [{ "namespace": "app", "patterns": ["src/**"] }]
        }"#,
    );
    write(root, "src/main.ts", r#"import { a } from "./a";"#);
    write(root, "src/a.ts", "export const a = 1;");

    let (success, stdout, _) = analyze(root);

    assert!(!success, "the violation still fails the run:\n{stdout}");
    assert!(
        stdout.contains("depends(disallowed-import)"),
        "got:\n{stdout}"
    );
    assert!(stdout.contains(INFERRED), "got:\n{stdout}");
    // Both point at the same import.
    assert_eq!(
        stdout.matches("╭─[src/main.ts:1:19]").count(),
        2,
        "got:\n{stdout}"
    );
    assert!(
        stdout.contains("Found 1 violations, 1 warnings."),
        "got:\n{stdout}"
    );
}

#[test]
fn invalid_policy_fails_the_analysis_like_other_config_errors() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(root, "depend.json", r#"{ "specifierPolicy": "strict" }"#);
    write(root, "src/main.ts", "export const main = 1;");

    let (success, stdout, stderr) = analyze(root);

    assert!(!success, "got:\n{stdout}");
    assert!(
        stderr.contains("Failed to analyze project"),
        "got:\n{stderr}"
    );
    assert!(stderr.contains("strict"), "got:\n{stderr}");
}
