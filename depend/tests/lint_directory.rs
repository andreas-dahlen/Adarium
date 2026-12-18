//! `lint` from a directory inside a project (`docs/doc.design.md`, *lint*): the
//! project that owns the directory is analysed whole, with its own
//! configuration, and only findings in files at or below the directory are
//! reported.

use std::{fs, path::Path, process::Command};

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

/// Exit code, stdout and stderr of `depend <args>`, run in `directory`.
fn depend_in(directory: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_depend"))
        .current_dir(directory)
        .args(args)
        .output()
        .expect("Failed to run depend");

    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// `depend lint <directory>`, run from somewhere else.
fn lint(directory: &Path) -> (Option<i32>, String, String) {
    let elsewhere = tempfile::tempdir().unwrap();
    depend_in(elsewhere.path(), &["lint", directory.to_str().unwrap()])
}

/// ```text
/// ws/depend.json              app = src/**, lib = lib/**; app may import app
/// ws/src/a.ts                 imports lib (disallowed), ui/c (allowed),
///                             nested P and F (scope warnings)
/// ws/src/ui/c.ts
/// ws/lib/b.ts                 imports src/ui/c: lib has no rule (disallowed)
/// ws/src/feature/             nested project F, no rules: f.ts → g.ts is disallowed
/// ws/packages/p/              nested project P, no rules: p-only.ts → q.ts is disallowed
/// ```
fn write_workspace(ws: &Path) {
    write(
        ws,
        "depend.json",
        r#"{
            "folders": [
                { "namespace": "app", "patterns": ["src/**"] },
                { "namespace": "lib", "patterns": ["lib/**"] }
            ],
            "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
        }"#,
    );
    write(
        ws,
        "src/a.ts",
        concat!(
            "import { b } from '../lib/b';\n",
            "import { c } from './ui/c';\n",
            "import { x } from '../packages/p/p-only';\n",
            "import { f } from './feature/f';\n",
        ),
    );
    write(ws, "src/ui/c.ts", "export const c = 1;\n");
    write(ws, "lib/b.ts", "import { c } from '../src/ui/c';\n");

    write(
        ws,
        "src/feature/depend.json",
        r#"{ "folders": [{ "namespace": "core", "patterns": ["**"] }] }"#,
    );
    write(ws, "src/feature/f.ts", "import { g } from './g';\n");
    write(ws, "src/feature/g.ts", "export const g = 1;\n");

    write(
        ws,
        "packages/p/depend.json",
        r#"{ "folders": [{ "namespace": "p", "patterns": ["**"] }] }"#,
    );
    write(ws, "packages/p/p-only.ts", "import { q } from './q';\n");
    write(ws, "packages/p/q.ts", "export const q = 1;\n");
}

/// The printed diagnostic blocks, each with the `path` of its `╭─[path:l:c]`
/// line, in output order. The summary line is not a block.
fn blocks(stdout: &str) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut current: Vec<&str> = Vec::new();

    for line in stdout.lines() {
        if line.starts_with("  ⚠ depends(") {
            current = vec![line];
        } else if !current.is_empty() {
            current.push(line);
            if line.trim() == "╰────" {
                let site = current
                    .iter()
                    .find_map(|line| line.trim().strip_prefix("╭─[")?.strip_suffix(']'))
                    .unwrap();
                let path = site.rsplitn(3, ':').last().unwrap().to_string();
                blocks.push((path, current.join("\n")));
                current = Vec::new();
            }
        }
    }

    blocks
}

fn paths(blocks: &[(String, String)]) -> Vec<&str> {
    blocks.iter().map(|(path, _)| path.as_str()).collect()
}

/// `lint <dir>` prints exactly what `lint <owner root>` prints for the files
/// at or below `<dir>`, in the same order.
#[test]
fn reports_what_a_run_from_the_root_reports_below_the_directory() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    write_workspace(ws);

    let (_, from_root, _) = lint(ws);
    let (code, from_src, stderr) = lint(&ws.join("src"));

    // From the root: `lib/b.ts` and P's file are reported too.
    let root_blocks = blocks(&from_root);
    assert!(paths(&root_blocks).contains(&"lib/b.ts"), "{from_root}");
    assert!(paths(&root_blocks).contains(&"p-only.ts"), "{from_root}");

    let expected: Vec<_> = root_blocks
        .into_iter()
        .filter(|(path, _)| path != "lib/b.ts" && path != "p-only.ts")
        .collect();
    assert_eq!(blocks(&from_src), expected, "from src:\n{from_src}");
    assert_eq!(
        paths(&expected),
        ["src/a.ts", "f.ts", "src/a.ts", "src/a.ts"],
        "a violation each from ws and F, then ws's two scope warnings"
    );

    assert_eq!(code, Some(1), "stderr:\n{stderr}");
    assert!(
        from_src.contains("Found 2 violations, 2 warnings."),
        "{from_src}"
    );
}

#[test]
fn the_current_directory_and_a_directory_argument_agree() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    write_workspace(ws);

    let (code, from_cwd, stderr) = depend_in(&ws.join("src"), &[]);

    assert_eq!(code, Some(1), "stderr:\n{stderr}");
    assert_eq!(from_cwd, lint(&ws.join("src")).1);
}

/// The owner's patterns are relative to its root, not to the directory: from
/// `src/`, `src/a.ts` is still in `app`, so its import of `lib` is a
/// disallowed import, and its import of `ui/c` is allowed.
#[test]
fn files_are_judged_by_the_owning_projects_configuration() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    write_workspace(ws);

    let (_, stdout, _) = lint(&ws.join("src"));

    assert_eq!(
        stdout.matches("depends(disallowed-import)").count(),
        2,
        "{stdout}"
    );
    assert!(!stdout.contains("depends(undefined"), "{stdout}");
    // Line 2 of `src/a.ts` imports `./ui/c`: no diagnostic points at it.
    assert!(!stdout.contains("╭─[src/a.ts:2:"), "{stdout}");
}

/// Started inside a nested project, only that project is analysed, with its
/// own configuration.
#[test]
fn inside_a_nested_project_only_its_findings_are_reported() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    write_workspace(ws);

    let (code, stdout, stderr) = lint(&ws.join("src/feature"));

    assert_eq!(code, Some(1), "stderr:\n{stderr}");
    assert_eq!(paths(&blocks(&stdout)), ["f.ts"], "{stdout}");
    assert!(stdout.contains("Found 1 violations."), "{stdout}");
}

/// Violations outside the directory, including imports into it from
/// outside, neither print nor fail the run.
#[test]
fn findings_outside_the_directory_do_not_affect_the_exit_code() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    write_workspace(ws);

    let (code, stdout, stderr) = lint(&ws.join("src/ui"));

    assert_eq!(code, Some(0), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert_eq!(lint(ws).0, Some(1));
}

#[test]
fn an_excluded_directory_is_an_error() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    write_workspace(ws);
    write(ws, "dist/sub/bundle.ts", "import { b } from './nowhere';\n");

    for directory in ["dist", "dist/sub"] {
        let (code, stdout, stderr) = lint(&ws.join(directory));

        assert_eq!(code, Some(2), "{directory}: stdout:\n{stdout}");
        assert_eq!(stdout, "", "{directory}");
        assert!(
            stderr.contains("is excluded from the analysis of the project at"),
            "{directory}: {stderr}"
        );
    }

    // A directory that only contains an excluded one is linted as usual.
    let (code, stdout, _) = lint(ws);
    assert_eq!(code, Some(1));
    assert!(!stdout.contains("bundle.ts"), "{stdout}");
}

/// Whether some directory above `directory` holds a `depend.json`, which
/// would make the "no project" cases impossible to produce here.
fn config_above(directory: &Path) -> bool {
    let found = recurse::recurse_upwards(directory, "depend.json").unwrap();
    if let Some(found) = &found {
        eprintln!(
            "skipped: {} holds a depend.json above the temporary directory",
            found.display()
        );
    }
    found.is_some()
}

#[test]
fn without_a_config_at_or_above_it_is_an_error() {
    let temp = tempfile::tempdir().unwrap();
    if config_above(temp.path()) {
        return;
    }
    write(temp.path(), "src/a.ts", "import { b } from './b';\n");

    let (code, stdout, stderr) = lint(&temp.path().join("src"));

    assert_eq!(code, Some(2), "stdout:\n{stdout}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("no depend.json in"), "{stderr}");
    assert!(
        stderr.contains("run `depend init` to create one"),
        "{stderr}"
    );
}

/// A directory holding projects but no `depend.json` of its own, such as a
/// monorepo root, can no longer be linted in one run.
#[test]
fn a_directory_with_projects_only_below_it_is_an_error() {
    let temp = tempfile::tempdir().unwrap();
    if config_above(temp.path()) {
        return;
    }
    write(temp.path(), "packages/a/depend.json", "{}");
    write(
        temp.path(),
        "packages/a/src/a.ts",
        "import { b } from './b';\n",
    );

    let (code, stdout, stderr) = lint(temp.path());

    assert_eq!(code, Some(2), "stdout:\n{stdout}");
    assert!(stderr.contains("no depend.json in"), "{stderr}");
}

/// A nested project outside the directory isn't analysed: an invalid
/// `depend.json` there doesn't change the run, which it would from the root.
#[test]
fn a_nested_project_outside_the_directory_is_not_analysed() {
    let valid = tempfile::tempdir().unwrap();
    write_workspace(valid.path());
    let broken = tempfile::tempdir().unwrap();
    write_workspace(broken.path());
    write(broken.path(), "packages/p/depend.json", "not json");

    let (broken_code, broken_stdout, broken_stderr) = lint(&broken.path().join("src"));
    let (valid_code, valid_stdout, _) = lint(&valid.path().join("src"));

    assert_eq!(broken_code, valid_code, "stderr:\n{broken_stderr}");
    assert_eq!(broken_stdout, valid_stdout);
    assert!(
        !broken_stderr.contains("Failed to analyze project"),
        "{broken_stderr}"
    );

    // From the root, the broken project is analysed and fails.
    let (_, _, root_stderr) = lint(broken.path());
    assert!(
        root_stderr.contains("Failed to analyze project"),
        "{root_stderr}"
    );
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Makes `directory` searchable but not listable. `false`, with the mode
/// restored, where permissions don't stop reading (as root, or with
/// `CAP_DAC_OVERRIDE`): the case can't be produced there.
#[cfg(unix)]
fn lock(directory: &Path) -> bool {
    set_mode(directory, 0o311);
    if fs::read_dir(directory).is_ok() {
        set_mode(directory, 0o755);
        eprintln!("skipped: permissions don't prevent reading here (running as root?)");
        return false;
    }
    true
}

/// Not being able to read the directory being linted is an error, though
/// discovery, which starts at the owning project's root, only warns about it.
#[cfg(unix)]
#[test]
fn an_unreadable_directory_is_an_error() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    write_workspace(ws);
    let ui = ws.join("src/ui");
    if !lock(&ui) {
        return;
    }

    let result = lint(&ui);

    // Restored before any assertion, so the tempdir can always be removed.
    set_mode(&ui, 0o755);

    let (code, stdout, stderr) = result;
    assert_eq!(code, Some(2), "stdout:\n{stdout}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains(&format!(
            "Application failed: could not read {}",
            ui.canonicalize().unwrap().display()
        )),
        "{stderr}"
    );
}

/// A directory between the owning project and the one being linted can't be
/// listed: discovery from the owner's root can't see the project nested
/// below it, exactly as a run from the root can't, so nothing is reported for
/// it, and the warning is printed once.
#[cfg(unix)]
#[test]
fn an_unreadable_directory_above_gives_what_the_root_gives() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    write(ws, "depend.json", "{}");
    // No rules: its import is a violation, if it is ever analysed.
    write(ws, "a/b/nested/depend.json", "{}");
    write(ws, "a/b/nested/x.ts", "import { y } from './y';\n");
    write(ws, "a/b/nested/y.ts", "export const y = 1;\n");
    let a = ws.join("a");
    if !lock(&a) {
        return;
    }

    let from_b = depend_in(ws, &["lint", "a/b", "--verbose"]);
    let from_root = lint(ws);

    set_mode(&a, 0o755);

    let (code, stdout, stderr) = from_b;
    assert_eq!(code, Some(0), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert_eq!(
        stderr.matches("while discovering projects").count(),
        1,
        "stderr:\n{stderr}"
    );
    assert!(!from_root.1.contains("x.ts"), "{}", from_root.1);
}

/// The owning project's root can't be listed, though it can be searched, so
/// the owner is found and the directory can be read: discovery from the root
/// fails, and the error names the root.
#[cfg(unix)]
#[test]
fn an_unlistable_owner_root_is_an_error_naming_it() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path().canonicalize().unwrap();
    write(&ws, "depend.json", "{}");
    write(&ws, "sub/a.ts", "export const a = 1;\n");
    if !lock(&ws) {
        return;
    }

    let result = lint(&ws.join("sub"));

    set_mode(&ws, 0o755);

    let (code, stdout, stderr) = result;
    assert_eq!(code, Some(2), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains(&format!(
            "Application failed: could not list {} to discover projects: ",
            ws.display()
        )),
        "{stderr}"
    );
}
