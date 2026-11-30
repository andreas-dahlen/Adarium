use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
};

#[tokio::test]
async fn initialize_lsp() {
    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .expect("Failed to start LSP server");

    let mut stdin = server.stdin.take().unwrap();
    let stdout = server.stdout.take().unwrap();

    let request = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "processId": null,
            "capabilities": {},
            "rootUri": null
        }
    });

    let body = serde_json::to_vec(&request).unwrap();

    let message = format!("Content-Length: {}\r\n\r\n", body.len());

    stdin.write_all(message.as_bytes()).await.unwrap();
    stdin.write_all(&body).await.unwrap();
    stdin.flush().await.unwrap();

    let mut stdout = BufReader::new(stdout);

    let mut content_length = 0;

    loop {
        let mut line = String::new();
        stdout.read_line(&mut line).await.unwrap();

        if line == "\r\n" {
            break;
        }

        if let Some(value) = line.strip_prefix("Content-Length: ") {
            content_length = value.trim().parse().unwrap();
        }
    }

    let mut response = vec![0; content_length];
    stdout.read_exact(&mut response).await.unwrap();

    let response: serde_json::Value = serde_json::from_slice(&response).unwrap();

    println!("{}", serde_json::to_string_pretty(&response).unwrap());

    server.kill().await.unwrap();
}

fn write(root: &std::path::Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

async fn send(stdin: &mut tokio::process::ChildStdin, message: serde_json::Value) {
    let body = serde_json::to_vec(&message).unwrap();
    let header = format!("Content-Length: {}\r\n\r\n", body.len());

    stdin.write_all(header.as_bytes()).await.unwrap();
    stdin.write_all(&body).await.unwrap();
    stdin.flush().await.unwrap();
}

async fn receive(stdout: &mut BufReader<tokio::process::ChildStdout>) -> serde_json::Value {
    let mut content_length = 0;

    loop {
        let mut line = String::new();
        stdout.read_line(&mut line).await.unwrap();

        if line == "\r\n" {
            break;
        }

        if let Some(value) = line.strip_prefix("Content-Length: ") {
            content_length = value.trim().parse().unwrap();
        }
    }

    let mut body = vec![0; content_length];
    stdout.read_exact(&mut body).await.unwrap();

    serde_json::from_slice(&body).unwrap()
}

/// Reads messages until diagnostics for `uri` are published, skipping anything else.
async fn receive_diagnostics(
    stdout: &mut BufReader<tokio::process::ChildStdout>,
    uri: &str,
) -> Vec<serde_json::Value> {
    let wait = async {
        loop {
            let message = receive(stdout).await;

            if message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == uri
            {
                return message["params"]["diagnostics"].as_array().unwrap().clone();
            }
        }
    };

    tokio::time::timeout(std::time::Duration::from_secs(10), wait)
        .await
        .expect("timed out waiting for diagnostics")
}

#[tokio::test]
async fn did_save_reanalyses_saved_text() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    // `ui` may import `core`, but not the other way round.
    write(
        root,
        "depend.json",
        r#"{
            "folders": [
                { "namespace": "ui", "patterns": ["src/ui/**"] },
                { "namespace": "core", "patterns": ["src/core/**"] }
            ],
            "rules": [{ "namespaces": ["ui"], "allowImports": ["core"] }]
        }"#,
    );
    write(root, "src/ui/view.ts", "export const view = 1;");
    let clean_text = "export const model = 1;";
    write(root, "src/core/model.ts", clean_text);

    let uri = format!("file://{}", root.join("src/core/model.ts").display());

    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .arg("--root")
        .arg(root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .expect("Failed to start LSP server");

    let mut stdin = server.stdin.take().unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());

    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "processId": null, "capabilities": {}, "rootUri": null }
        }),
    )
    .await;

    let response = receive(&mut stdout).await;
    let sync = &response["result"]["capabilities"]["textDocumentSync"];
    assert_eq!(sync["openClose"], true);
    assert_eq!(sync["save"]["includeText"], true);
    assert!(
        sync.get("change").is_none(),
        "change should not be advertised: {sync}"
    );

    send(
        &mut stdin,
        serde_json::json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
    )
    .await;

    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": uri,
                    "languageId": "typescript",
                    "version": 1,
                    "text": clean_text
                }
            }
        }),
    )
    .await;
    assert!(receive_diagnostics(&mut stdout, &uri).await.is_empty());

    // The file on disk stays clean, so a diagnostic can only come from the saved text.
    let save = |text: &str| {
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": { "textDocument": { "uri": uri }, "text": text }
        })
    };

    send(
        &mut stdin,
        save("import { view } from \"../ui/view\";\nexport const model = 1;"),
    )
    .await;
    let diagnostics = receive_diagnostics(&mut stdout, &uri).await;
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0]["message"],
        "Import violates namespace dependency rules."
    );
    assert_eq!(diagnostics[0]["range"]["start"]["line"], 0);

    send(&mut stdin, save(clean_text)).await;
    assert!(receive_diagnostics(&mut stdout, &uri).await.is_empty());

    server.kill().await.unwrap();
}

#[tokio::test]
async fn unresolved_import_produces_undefined_dependency_diagnostic() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    // Everything under `src/` is in `app`, so only the unresolved import can
    // produce a diagnostic, even though `src/**` would match its specifier.
    write(
        root,
        "depend.json",
        r#"{
            "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
            "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
        }"#,
    );
    write(root, "src/getPlatform.ts", "export const getPlatform = 1;");

    let text = concat!(
        "import { getPlatform } from \"./getPlatform.js\";\n",
        "import { missing } from \"./missing.js\";\n",
        "import \"./styles.css\";\n",
    );
    write(root, "src/resolveSettings.ts", text);

    let uri = format!("file://{}", root.join("src/resolveSettings.ts").display());

    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .arg("--root")
        .arg(root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .expect("Failed to start LSP server");

    let mut stdin = server.stdin.take().unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());

    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "processId": null, "capabilities": {}, "rootUri": null }
        }),
    )
    .await;
    receive(&mut stdout).await;

    send(
        &mut stdin,
        serde_json::json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
    )
    .await;

    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": uri,
                    "languageId": "typescript",
                    "version": 1,
                    "text": text
                }
            }
        }),
    )
    .await;

    let diagnostics = receive_diagnostics(&mut stdout, &uri).await;

    // The LSP identifies the violation kind by message; it sends no code.
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0]["message"],
        "Dependency has no namespace defined."
    );
    assert_eq!(diagnostics[0]["source"], "depend");

    // The range covers the quoted specifier on the second line.
    let start = "import { missing } from ".len();
    let end = start + "\"./missing.js\"".len();
    assert_eq!(
        diagnostics[0]["range"],
        serde_json::json!({
            "start": { "line": 1, "character": start },
            "end": { "line": 1, "character": end }
        })
    );

    server.kill().await.unwrap();
}

/// Starts the server on `root`, opens `relative` with its on-disk text and
/// returns the published diagnostics.
async fn diagnostics_for_opened_file(
    root: &std::path::Path,
    relative: &str,
) -> Vec<serde_json::Value> {
    let path = root.join(relative);
    let text = std::fs::read_to_string(&path).unwrap();
    let uri = format!("file://{}", path.display());

    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .arg("--root")
        .arg(root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .expect("Failed to start LSP server");

    let mut stdin = server.stdin.take().unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());

    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "processId": null, "capabilities": {}, "rootUri": null }
        }),
    )
    .await;
    receive(&mut stdout).await;

    send(
        &mut stdin,
        serde_json::json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
    )
    .await;

    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": uri,
                    "languageId": "typescript",
                    "version": 1,
                    "text": text
                }
            }
        }),
    )
    .await;

    // The text matches the disk, so whole-project analysis on `initialized`
    // and document analysis on `didOpen` publish the same diagnostics;
    // whichever arrives first is checked.
    let diagnostics = receive_diagnostics(&mut stdout, &uri).await;

    server.kill().await.unwrap();

    diagnostics
}

/// A project without rules, so every in-project import is also a violation.
fn write_warning_fixture(root: &std::path::Path, policy: &str) {
    write(
        root,
        "depend.json",
        &format!(
            r#"{{
                "specifierPolicy": "{policy}",
                "folders": [{{ "namespace": "app", "patterns": ["src/**"] }}]
            }}"#
        ),
    );
    write(root, "src/a.ts", "export const a = 1;");
    write(root, "src/b.ts", "export const b = 1;");
    write(
        root,
        "src/main.ts",
        concat!(
            "import { a } from \"./a\";\n",
            "import { b } from \"./b.js\";\n",
            "import { gone } from \"../../gone.js\";\n",
        ),
    );
}

fn summarize(diagnostics: &[serde_json::Value]) -> Vec<(u64, String, String)> {
    let mut summary: Vec<_> = diagnostics
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic["severity"], 2, "{diagnostic}");
            assert_eq!(diagnostic["source"], "depend", "{diagnostic}");
            (
                diagnostic["range"]["start"]["line"].as_u64().unwrap(),
                diagnostic["code"].as_str().unwrap_or("").to_string(),
                diagnostic["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    summary.sort();
    summary
}

fn cli_summary_line(root: &std::path::Path) -> String {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_depend"))
        .args(["analyze-rules", "--root"])
        .arg(root)
        .output()
        .expect("Failed to run depend");

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find(|line| line.starts_with("Found "))
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn publishes_scope_and_specifier_warnings_with_codes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write_warning_fixture(root, "explicit");

    let diagnostics = diagnostics_for_opened_file(root, "src/main.ts").await;

    let violation = "Import violates namespace dependency rules.".to_string();
    assert_eq!(
        summarize(&diagnostics),
        vec![
            // Violation and specifier warning on the same import.
            (0, String::new(), violation.clone()),
            (
                0,
                "specifier".to_string(),
                "Import uses an inferred extension.".to_string()
            ),
            // Substitution is accepted by `explicit`.
            (1, String::new(), violation),
            (
                2,
                "scope".to_string(),
                "Import is outside the project scope: it resolves outside the project root."
                    .to_string()
            ),
        ]
    );

    // Both diagnostics on the first import cover the same specifier.
    let first_line: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["range"]["start"]["line"] == 0)
        .map(|diagnostic| diagnostic["range"].clone())
        .collect();
    assert_eq!(first_line.len(), 2);
    assert_eq!(first_line[0], first_line[1]);
    assert_eq!(
        first_line[0],
        serde_json::json!({
            "start": { "line": 0, "character": 18 },
            "end": { "line": 0, "character": 23 }
        })
    );

    // The CLI reports the same: two violations, two warnings.
    assert_eq!(cli_summary_line(root), "Found 2 violations, 2 warnings.");
}

#[tokio::test]
async fn any_policy_publishes_no_specifier_warnings() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write_warning_fixture(root, "any");

    let diagnostics = diagnostics_for_opened_file(root, "src/main.ts").await;
    let summary = summarize(&diagnostics);

    assert_eq!(summary.len(), 3, "{summary:?}");
    assert!(
        summary.iter().all(|(_, code, _)| code != "specifier"),
        "{summary:?}"
    );
    assert_eq!(
        summary
            .iter()
            .filter(|(_, code, _)| code == "scope")
            .count(),
        1
    );
    assert_eq!(cli_summary_line(root), "Found 2 violations, 1 warnings.");
}

#[tokio::test]
async fn startup_analysis_publishes_warnings_without_opening_documents() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write_warning_fixture(root, "explicit");

    let uri = format!("file://{}", root.join("src/main.ts").display());

    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .arg("--root")
        .arg(root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .expect("Failed to start LSP server");

    let mut stdin = server.stdin.take().unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());

    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "processId": null, "capabilities": {}, "rootUri": null }
        }),
    )
    .await;
    receive(&mut stdout).await;

    // No `didOpen`: only whole-project analysis on `initialized` publishes.
    send(
        &mut stdin,
        serde_json::json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
    )
    .await;

    let diagnostics = receive_diagnostics(&mut stdout, &uri).await;

    server.kill().await.unwrap();

    // The same result `didOpen` produces for this fixture.
    let violation = "Import violates namespace dependency rules.".to_string();
    assert_eq!(
        summarize(&diagnostics),
        vec![
            (0, String::new(), violation.clone()),
            (
                0,
                "specifier".to_string(),
                "Import uses an inferred extension.".to_string()
            ),
            (1, String::new(), violation),
            (
                2,
                "scope".to_string(),
                "Import is outside the project scope: it resolves outside the project root."
                    .to_string()
            ),
        ]
    );
}
