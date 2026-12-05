use std::{fs, path::Path, process::Command};

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn analyze(root: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .args(["analyze-rules", "--root"])
        .arg(root)
        .output()
        .expect("Failed to run depend");

    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// `path:line` of every printed diagnostic, in output order.
fn printed_sites(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| line.trim().strip_prefix("╭─[")?.strip_suffix(']'))
        .map(|site| site.rsplit_once(':').unwrap().0.to_string())
        .collect()
}

/// Diagnostics are ordered by project, then file path, then position
/// (`docs/design.md`, *Diagnostics Output*). Projects aren't merged by path:
/// the root project's `src/v.ts`…`src/z.ts` come before the nested
/// project's `src/a.ts`. Five files, so a hash order passes only by chance
/// (1 in 120).
#[test]
fn diagnostics_are_ordered_by_project_then_file_then_position() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let root_files = ["v", "w", "x", "y", "z"];

    // No rules: every import is a violation.
    let imports = "import './t';\nimport './u';\n";
    write(root, "depend.json", "{}");
    for name in root_files.iter().rev() {
        write(root, &format!("src/{name}.ts"), imports);
    }
    write(root, "packages/p/depend.json", "{}");
    write(root, "packages/p/src/a.ts", imports);
    for project in [root, &root.join("packages/p")] {
        write(project, "src/t.ts", "");
        write(project, "src/u.ts", "");
    }

    let stdout = analyze(root);

    let expected: Vec<String> = root_files
        .iter()
        .chain(&["a"])
        .flat_map(|name| [format!("src/{name}.ts:1"), format!("src/{name}.ts:2")])
        .collect();
    assert_eq!(
        printed_sites(&stdout),
        expected,
        "unexpected output:\n{stdout}"
    );
}
