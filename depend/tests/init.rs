use std::{fs, path::Path, process::Command};

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn run(command: &str, root: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg(command)
        .arg(root)
        .output()
        .expect("Failed to run depend");

    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr),
    )
}

fn read_config(root: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(root.join("depend.json")).unwrap()).unwrap()
}

fn declared(config: &serde_json::Value) -> Vec<&str> {
    config["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["namespace"].as_str().unwrap())
        .collect()
}

#[test]
fn generates_config_that_lint_accepts() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(
        root,
        "src/main.ts",
        r#"
            import { b } from "./utils/b";
            export { b } from "./utils/b";
            import { page } from "./pages/[slug]";
            import "vue";
            import "./styles.css";
            import data from "./data.json";
        "#,
    );
    write(root, "src/styles.css", "a {}");
    write(root, "src/data.json", "{}");
    write(root, "src/utils/b.ts", r#"import { c } from "./c";"#);
    write(root, "src/utils/c.ts", "export const c = 1;");
    write(
        root,
        "src/pages/[slug].tsx",
        r#"import { c } from "../utils/c";"#,
    );
    write(root, "src/lonely.ts", "export const lonely = 1;");

    let (success, output) = run("init", root);
    assert!(success, "init failed:\n{output}");

    let config = read_config(root);

    assert_eq!(
        config,
        serde_json::json!({
            "folders": [],
            "files": [
                { "namespace": "src/main.ts", "patterns": ["src/main.ts"] },
                { "namespace": "src/pages/[slug].tsx", "patterns": ["src/pages/[[]slug[]].tsx"] },
                { "namespace": "src/utils/b.ts", "patterns": ["src/utils/b.ts"] },
                { "namespace": "src/utils/c.ts", "patterns": ["src/utils/c.ts"] }
            ],
            "rules": [
                { "namespaces": ["src/main.ts"], "allowImports": ["src/pages/[slug].tsx", "src/utils/b.ts"] },
                { "namespaces": ["src/pages/[slug].tsx"], "allowImports": ["src/utils/c.ts"] },
                { "namespaces": ["src/utils/b.ts"], "allowImports": ["src/utils/c.ts"] }
            ]
        })
    );

    let (success, output) = run("lint", root);
    assert!(success, "expected no violations after init, got:\n{output}");
}

#[test]
fn does_not_overwrite_existing_config() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(root, "a.ts", r#"import { b } from "./b";"#);
    write(root, "b.ts", "export const b = 1;");
    write(root, "depend.json", "{ \"files\": [] }");

    let (success, output) = run("init", root);

    assert!(!success, "expected init to fail:\n{output}");
    assert!(output.contains("already exists"), "got:\n{output}");
    assert_eq!(
        fs::read_to_string(root.join("depend.json")).unwrap(),
        "{ \"files\": [] }"
    );
}

#[test]
fn excludes_nested_projects() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let child_config = r#"{
        "folders": [{ "namespace": "core", "patterns": ["src/**"] }],
        "rules": [{ "namespaces": ["core"], "allowImports": ["core"] }]
    }"#;

    write(
        root,
        "src/main.ts",
        r#"
            import { a } from "./a";
            import { x } from "../child/src/x";
        "#,
    );
    write(root, "src/a.ts", "export const a = 1;");
    write(root, "child/depend.json", child_config);
    write(root, "child/src/x.ts", r#"import { y } from "./y";"#);
    write(root, "child/src/y.ts", "export const y = 1;");

    let (success, output) = run("init", root);
    assert!(success, "init failed:\n{output}");

    let config = read_config(root);
    assert_eq!(declared(&config), vec!["src/a.ts", "src/main.ts"]);
    assert_eq!(
        config["rules"],
        serde_json::json!([{ "namespaces": ["src/main.ts"], "allowImports": ["src/a.ts"] }])
    );
    assert_eq!(
        fs::read_to_string(root.join("child/depend.json")).unwrap(),
        child_config
    );

    let (success, output) = run("lint", root);
    assert!(success, "expected no violations after init, got:\n{output}");
}

#[test]
fn does_not_declare_excluded_files() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(
        root,
        "src/main.ts",
        r#"
            import { a } from "./a";
            import { g } from "./generated/api";
            import { d } from "./dist/bundle";
        "#,
    );
    write(root, "src/a.ts", "export const a = 1;");
    write(root, "src/generated/api.ts", r#"import { a } from "../a";"#);
    write(root, "src/dist/bundle.ts", "export const d = 1;");

    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("init")
        .arg(root)
        .args(["--exclude", "generated"])
        .output()
        .expect("Failed to run depend");
    assert!(
        output.status.success(),
        "init failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let config = read_config(root);
    assert_eq!(declared(&config), vec!["src/a.ts", "src/main.ts"]);
    assert_eq!(
        config["rules"],
        serde_json::json!([{ "namespaces": ["src/main.ts"], "allowImports": ["src/a.ts"] }])
    );
}

/// `init`'s exit status and stdout alone, for checking its exact output.
fn init_stdout(root: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("init")
        .arg(root)
        .output()
        .expect("Failed to run depend");

    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

/// Initialising a directory inside a project creates a nested project, and
/// `init` says which project it is nested in.
#[test]
fn mentions_the_enclosing_project() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path().canonicalize().unwrap();
    write(&ws, "depend.json", "{}");
    write(&ws, "packages/a/src/a.ts", "import { b } from './b';\n");
    write(&ws, "packages/a/src/b.ts", "export const b = 1;\n");
    let root = ws.join("packages/a");

    let (success, stdout) = init_stdout(&root);

    assert!(success, "init failed:\n{stdout}");
    assert_eq!(
        stdout,
        format!(
            "Created {}/depend.json with 2 file namespaces and 1 rules\n\
             {} is inside an existing project ({ws}); its files are now checked using this depend.json instead.\n",
            root.display(),
            root.display(),
            ws = ws.display(),
        )
    );
}

/// Normally only the `Created` line. If the machine has a `depend.json` above
/// the temporary directory, the note can't be avoided here, and the test
/// returns early.
#[test]
fn without_an_enclosing_project_prints_only_the_created_line() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    if let Some(found) = recurse::recurse_upwards(&root, "depend.json").unwrap() {
        eprintln!(
            "skipped: {} holds a depend.json above the temporary directory",
            found.display()
        );
        return;
    }
    write(&root, "src/a.ts", "import { b } from './b';\n");
    write(&root, "src/b.ts", "export const b = 1;\n");

    let (success, stdout) = init_stdout(&root);

    assert!(success, "init failed:\n{stdout}");
    assert_eq!(
        stdout,
        format!(
            "Created {}/depend.json with 2 file namespaces and 1 rules\n",
            root.display()
        )
    );
}
