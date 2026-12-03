use std::{fs, path::Path, process::Command};

fn write(root: &Path, relative: &str, contents: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn analyze(root: &Path, args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .args(["analyze-rules", "--root"])
        .arg(root)
        .args(args)
        .output()
        .expect("Failed to run depend");

    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

/// Every file under `src/` is in `app`, and `app` may import `app`.
/// `src/main.ts` imports a file and a missing file in `src/generated/`, a file
/// in the default-excluded `src/dist/`, an unreadable file and a plain one.
fn write_fixture(root: &Path) {
    write(
        root,
        "depend.json",
        br#"{
            "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
            "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
        }"#,
    );
    write(
        root,
        "src/main.ts",
        concat!(
            "import { a } from \"./generated/api\";\n",
            "import { m } from \"./generated/missing\";\n",
            "import { d } from \"./dist/bundle\";\n",
            "import { b } from \"./bad\";\n",
            "import { u } from \"./util\";\n",
        )
        .as_bytes(),
    );
    write(root, "src/util.ts", b"export const u = 1;");
    write(
        root,
        "src/generated/api.ts",
        b"import { u } from \"../util\";\nimport { z } from \"../../../outside\";\n",
    );
    write(
        root,
        "src/dist/bundle.ts",
        b"import { z } from \"./nowhere\";",
    );
    write(root, "src/bad.ts", b"export const b = \"\xff\xfe\";\n");
}

#[test]
fn imports_of_excluded_files_are_ignored() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write_fixture(root);

    let (success, stdout) = analyze(root, &["--exclude", "generated"]);

    // No violation for the excluded or unreadable targets, and nothing from
    // the excluded files' own imports.
    assert!(success, "expected no violations, got:\n{stdout}");
    assert!(
        stdout.trim().is_empty(),
        "expected no output, got:\n{stdout}"
    );
}

#[test]
fn without_the_exclusion_only_the_missing_import_is_reported() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write_fixture(root);

    let (success, stdout) = analyze(root, &[]);

    assert!(!success);
    // `generated/` is analysed again: its existing file is allowed, the missing
    // one is undefined, and its own import leaving the root is a scope warning.
    // `dist/` stays excluded by default.
    assert!(stdout.contains("[src/main.ts:2:19]"), "{stdout}");
    assert!(stdout.contains("[src/generated/api.ts:2:19]"), "{stdout}");
    assert!(!stdout.contains("[src/main.ts:1:"), "{stdout}");
    assert!(!stdout.contains("[src/main.ts:3:"), "{stdout}");
    assert!(!stdout.contains("[src/main.ts:4:"), "{stdout}");
    assert!(!stdout.contains("src/dist/"), "{stdout}");
    assert!(
        stdout.contains("Found 1 violations, 1 warnings."),
        "{stdout}"
    );
}

#[test]
fn unreadable_files_keep_their_namespace() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write(
        root,
        "depend.json",
        br#"{
            "folders": [
                { "namespace": "app", "patterns": ["src/**"] },
                { "namespace": "lib", "patterns": ["src/lib/**"] }
            ],
            "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
        }"#,
    );
    write(
        root,
        "src/main.ts",
        b"import { b } from \"./bad\";\nimport { l } from \"./lib/bad\";\n",
    );
    write(root, "src/bad.ts", b"export const b = \"\xff\";\n");
    write(root, "src/lib/bad.ts", b"export const l = \"\xff\";\n");

    let (success, stdout) = analyze(root, &[]);

    // `./bad` is in `app` and allowed; `./lib/bad` is in `lib` and is not:
    // both are classified by path although neither could be read.
    assert!(!success);
    assert!(stdout.contains("[src/main.ts:2:19]"), "{stdout}");
    assert!(!stdout.contains("[src/main.ts:1:"), "{stdout}");
    assert!(stdout.contains("Found 1 violations."), "{stdout}");
}
