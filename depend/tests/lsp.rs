use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
};

#[tokio::test]
async fn initialize_lsp() {
    // `lsp` requires its directory: the current one, as before it was required.
    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .arg(".")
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
        .arg("lint")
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

/// Every project's configuration is checked when it is loaded, in
/// `initialize`, invalid patterns included (`docs/doc.design.md`,
/// *Configuration Validity*). A project whose configuration fails is left out
/// and reported, naming the project, both in a message to the user and in
/// the log, which the editor shows in the server's output channel. The other
/// projects are still served.
#[tokio::test]
async fn a_configuration_failure_names_its_project() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    write(&root, "depend.json", "{}");
    write(&root, "src/main.ts", "import { t } from './t';");
    write(&root, "src/t.ts", "");
    write(&root, "packages/keys/depend.json", r#"{ "rule": [] }"#);
    write(
        &root,
        "packages/globs/depend.json",
        r#"{ "folders": [{ "namespace": "app", "patterns": ["src/["] }] }"#,
    );

    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .arg(&root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to start LSP server");

    let mut stdin = server.stdin.take().unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());
    let mut stderr = server.stderr.take().unwrap();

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

    // The messages are sent during `initialize`, before its response.
    let wait = async {
        let mut messages = Vec::new();
        loop {
            let message = receive(&mut stdout).await;
            if message["id"] == 1 {
                return messages;
            }
            if message["method"] == "window/showMessage" {
                messages.push(message["params"].clone());
            }
        }
    };
    let messages = tokio::time::timeout(std::time::Duration::from_secs(10), wait)
        .await
        .expect("timed out waiting for the initialize response");

    // The valid project is still analysed at startup.
    send(
        &mut stdin,
        serde_json::json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
    )
    .await;
    let main_uri = format!("file://{}", root.join("src/main.ts").display());
    let diagnostics = receive_diagnostics(&mut stdout, &main_uri).await;

    server.kill().await.unwrap();
    let mut log = String::new();
    stderr.read_to_string(&mut log).await.unwrap();

    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");

    let mut texts: Vec<&str> = messages
        .iter()
        .map(|params| {
            assert_eq!(params["type"], 1, "MessageType::ERROR");
            params["message"].as_str().unwrap()
        })
        .collect();
    texts.sort();
    assert_eq!(texts.len(), 2, "{texts:?}");
    for (text, project, cause) in [
        (
            texts[0],
            "packages/globs",
            "invalid glob pattern in depend.json",
        ),
        (texts[1], "packages/keys", "unknown field `rule`"),
    ] {
        let project = root.join(project);
        assert!(
            text.starts_with(&format!(
                "Depend configuration error in {}: ",
                project.display()
            )),
            "{text}"
        );
        assert!(text.contains(cause), "{text}");
        assert!(
            log.contains(&format!(
                "The configuration of the project at {} can't be used",
                project.display()
            )),
            "{log}"
        );
    }
}

/// `depend.json` is loaded once, during `initialize`, and that snapshot is
/// used by the startup analysis and by later document analyses alike
/// (`docs/doc.design.md`, *Commands › lsp*). The file is replaced with
/// `replacement` after the `initialize` response, which is sent only once
/// the configuration has been loaded, so the test is free of timing races.
async fn assert_startup_and_documents_use_the_initial_config(replacement: &str) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    // No rule allows `ui` to import `core`.
    write(
        root,
        "depend.json",
        r#"{
            "folders": [
                { "namespace": "ui", "patterns": ["src/ui/**"] },
                { "namespace": "core", "patterns": ["src/core/**"] }
            ]
        }"#,
    );
    let view_text = "import { model } from \"../core/model\";\nexport const view = model;";
    write(root, "src/ui/view.ts", view_text);
    write(root, "src/core/model.ts", "export const model = 1;");

    let uri = format!("file://{}", root.join("src/ui/view.ts").display());

    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .arg(root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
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

    write(root, "depend.json", replacement);

    send(
        &mut stdin,
        serde_json::json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
    )
    .await;

    // The startup analysis must report the violation from the initial
    // configuration, without an error message about the replaced file.
    let wait = async {
        loop {
            let message = receive(&mut stdout).await;

            assert_ne!(
                message["method"], "window/showMessage",
                "unexpected message: {message}"
            );

            if message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == uri
            {
                return message["params"]["diagnostics"].as_array().unwrap().clone();
            }
        }
    };
    let startup = tokio::time::timeout(std::time::Duration::from_secs(10), wait)
        .await
        .expect("timed out waiting for startup diagnostics");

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
                    "text": view_text
                }
            }
        }),
    )
    .await;
    let opened = receive_diagnostics(&mut stdout, &uri).await;

    server.kill().await.unwrap();

    for diagnostics in [&startup, &opened] {
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(
            diagnostics[0]["message"],
            "Import violates namespace dependency rules."
        );
    }
}

#[tokio::test]
async fn startup_analysis_uses_the_initial_config_when_the_file_becomes_unparseable() {
    assert_startup_and_documents_use_the_initial_config("not json").await;
}

#[tokio::test]
async fn startup_analysis_uses_the_initial_config_when_the_rules_change() {
    assert_startup_and_documents_use_the_initial_config(
        r#"{
            "folders": [
                { "namespace": "ui", "patterns": ["src/ui/**"] },
                { "namespace": "core", "patterns": ["src/core/**"] }
            ],
            "rules": [{ "namespaces": ["ui"], "allowImports": ["core"] }]
        }"#,
    )
    .await;
}

/// Every file under `src/` is in `app`, and `app` may import `app`.
/// `src/main.ts` imports files in `src/generated/` (excluded only when asked)
/// and in the default-excluded `src/dist/`, and an unreadable file.
fn write_exclusion_fixture(root: &std::path::Path) {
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
        concat!(
            "import { a } from \"./generated/api\";\n",
            "import { m } from \"./generated/missing\";\n",
            "import { d } from \"./dist/bundle\";\n",
            "import { b } from \"./bad\";\n",
            "import { u } from \"./util\";\n",
            "import { o } from \"../../outside\";\n",
        ),
    );
    write(root, "src/util.ts", "import { gone } from \"./gone\";\n");
    write(
        root,
        "src/generated/api.ts",
        "import { u } from \"../util\";\nimport { z } from \"../../../outside\";\n",
    );
    write(
        root,
        "src/dist/bundle.ts",
        "import { z } from \"./nowhere\";\n",
    );
    std::fs::write(root.join("src/bad.ts"), b"export const b = \"\xff\xfe\";\n").unwrap();
}

/// What one diagnostic is about: its 1-based line and whether it is a rule
/// violation, a scope warning or a specifier warning.
type Finding = (u64, String);

fn category(code: &str) -> String {
    match code {
        "scope" | "specifier" => code.to_string(),
        _ => "violation".to_string(),
    }
}

/// The CLI's findings per file, parsed from its `depends(<code>)` blocks and
/// checked against its summary line.
fn cli_findings(
    root: &std::path::Path,
    args: &[&str],
) -> std::collections::BTreeMap<String, Vec<Finding>> {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lint")
        .arg(root)
        .args(args)
        .output()
        .expect("Failed to run depend");
    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut findings: std::collections::BTreeMap<String, Vec<Finding>> = Default::default();
    let mut code = None;
    let (mut violations, mut warnings) = (0, 0);

    for line in stdout.lines() {
        if let Some(rest) = line.split("depends(").nth(1) {
            code = Some(category(rest.split(')').next().unwrap()));
        } else if let Some(rest) = line.split("╭─[").nth(1) {
            let location = rest.trim_end_matches(']');
            let mut parts = location.rsplitn(3, ':');
            let (_column, line, file) = (parts.next(), parts.next(), parts.next());
            let category = code.take().expect("location without a code");

            if category == "violation" {
                violations += 1;
            } else {
                warnings += 1;
            }
            findings
                .entry(file.unwrap().to_string())
                .or_default()
                .push((line.unwrap().parse().unwrap(), category));
        }
    }

    let expected_summary = match (violations, warnings) {
        (0, 0) => None,
        (violations, 0) => Some(format!("Found {violations} violations.")),
        (violations, warnings) => Some(format!(
            "Found {violations} violations, {warnings} warnings."
        )),
    };
    assert_eq!(
        stdout
            .lines()
            .find(|line| line.starts_with("Found "))
            .map(str::to_string),
        expected_summary,
        "{stdout}"
    );
    assert_eq!(output.status.success(), violations == 0, "{stdout}");

    for file_findings in findings.values_mut() {
        file_findings.sort();
    }
    findings
}

/// Starts `depend lsp` with `args`, opens each of `files` with its on-disk
/// text and returns the findings of the `didOpen` analysis (the single-document
/// path). Startup publications carry no version, so they are never mistaken
/// for the `didOpen` ones, which always publish, even an empty list.
async fn did_open_findings(
    root: &std::path::Path,
    args: &[&str],
    files: &[&str],
) -> std::collections::BTreeMap<String, Vec<Finding>> {
    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .arg(root)
        .args(args)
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

    let mut findings = std::collections::BTreeMap::new();
    let version = 7;

    for file in files {
        let path = root.join(file);
        // An editor sends decoded text, even for a file that isn't UTF-8.
        let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
        let uri = format!("file://{}", path.display());

        send(
            &mut stdin,
            serde_json::json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didOpen",
                "params": {
                    "textDocument": {
                        "uri": uri,
                        "languageId": "typescript",
                        "version": version,
                        "text": text
                    }
                }
            }),
        )
        .await;

        let wait = async {
            loop {
                let message = receive(&mut stdout).await;
                if message["method"] == "textDocument/publishDiagnostics"
                    && message["params"]["uri"] == uri
                    && message["params"]["version"] == version
                {
                    return message["params"]["diagnostics"].as_array().unwrap().clone();
                }
            }
        };
        let diagnostics = tokio::time::timeout(std::time::Duration::from_secs(10), wait)
            .await
            .expect("timed out waiting for didOpen diagnostics");

        let mut file_findings: Vec<Finding> = diagnostics
            .iter()
            .map(|diagnostic| {
                (
                    diagnostic["range"]["start"]["line"].as_u64().unwrap() + 1,
                    category(diagnostic["code"].as_str().unwrap_or("")),
                )
            })
            .collect();
        file_findings.sort();
        findings.insert(file.to_string(), file_findings);
    }

    server.kill().await.unwrap();

    findings
}

/// The whole-project path (the CLI, which is also the LSP's startup analysis)
/// and the single-document path (`didOpen`) report the same findings for
/// every file, under the same flags.
async fn assert_cli_lsp_parity(root: &std::path::Path, args: &[&str], files: &[&str]) {
    let cli = cli_findings(root, args);
    let lsp = did_open_findings(root, args, files).await;

    for file in files {
        assert_eq!(
            cli.get(*file).cloned().unwrap_or_default(),
            lsp[*file],
            "CLI and LSP disagree on {file} with {args:?}"
        );
    }
    let unexpected: Vec<_> = cli
        .keys()
        .filter(|file| !files.contains(&file.as_str()))
        .collect();
    assert!(
        unexpected.is_empty(),
        "CLI reports files not compared: {unexpected:?}"
    );
}

#[tokio::test]
async fn cli_and_lsp_agree_when_a_folder_is_excluded() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write_exclusion_fixture(root);

    let args = ["--exclude", "generated"];
    assert_cli_lsp_parity(root, &args, &["src/main.ts", "src/util.ts", "src/bad.ts"]).await;

    let cli = cli_findings(root, &args);
    assert_eq!(
        cli["src/main.ts"],
        vec![(6, "scope".to_string())],
        "only the import leaving the root remains"
    );
    assert!(cli.keys().all(|file| !file.starts_with("src/generated/")));

    // An excluded document is outside the analysis.
    let excluded = did_open_findings(root, &args, &["src/generated/api.ts"]).await;
    assert!(excluded["src/generated/api.ts"].is_empty());
}

#[tokio::test]
async fn cli_and_lsp_agree_without_the_exclusion() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write_exclusion_fixture(root);

    let files = [
        "src/main.ts",
        "src/util.ts",
        "src/bad.ts",
        "src/generated/api.ts",
    ];
    assert_cli_lsp_parity(root, &[], &files).await;

    let cli = cli_findings(root, &[]);
    assert_eq!(
        cli["src/main.ts"],
        vec![(2, "violation".to_string()), (6, "scope".to_string())]
    );
    assert_eq!(cli["src/generated/api.ts"], vec![(2, "scope".to_string())]);
}

/// A document opened through a symlinked directory is analysed as its real
/// file, like the CLI (whose walk skips symlinks), but its diagnostics are
/// published to the URI the editor opened. `src/real/` is `real`, which may
/// not import `lib`; `src/link/` (the symlink's own path) has no namespace,
/// so analysis by the link path would report an undefined source namespace.
#[cfg(unix)]
#[tokio::test]
async fn a_document_opened_through_a_symlink_is_analysed_by_its_real_path() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    write(
        root,
        "depend.json",
        r#"{
            "folders": [
                { "namespace": "real", "patterns": ["src/real/**"] },
                { "namespace": "lib", "patterns": ["src/lib/**"] }
            ],
            "rules": []
        }"#,
    );
    write(root, "src/real/a.ts", "import { x } from '../lib/x';\n");
    write(root, "src/lib/x.ts", "export const x = 1;\n");
    std::os::unix::fs::symlink("real", root.join("src/link")).unwrap();

    let link_path = root.join("src/link/a.ts");
    let link_uri = format!("file://{}", link_path.display());
    let text = std::fs::read_to_string(&link_path).unwrap();

    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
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

    let version = 3;
    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": link_uri,
                    "languageId": "typescript",
                    "version": version,
                    "text": text
                }
            }
        }),
    )
    .await;

    // Startup publications carry no version and use real paths, so only the
    // `didOpen` publication for the link URI matches.
    let wait = async {
        loop {
            let message = receive(&mut stdout).await;
            if message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == link_uri
                && message["params"]["version"] == version
            {
                return message["params"]["diagnostics"].as_array().unwrap().clone();
            }
        }
    };
    let diagnostics = tokio::time::timeout(std::time::Duration::from_secs(10), wait)
        .await
        .expect("timed out waiting for didOpen diagnostics on the link URI");

    server.kill().await.unwrap();

    let messages: Vec<_> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic["message"].as_str().unwrap())
        .collect();
    assert_eq!(
        messages,
        ["Import violates namespace dependency rules."],
        "{diagnostics:#?}"
    );
}

/// A starting directory that can be searched but not listed: discovery fails,
/// and the error message names the directory.
#[cfg(unix)]
#[tokio::test]
async fn a_discovery_failure_names_the_directory() {
    use std::os::unix::fs::PermissionsExt;
    let set_mode = |path: &std::path::Path, mode: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    write(&root, "depend.json", "{}");
    set_mode(&root, 0o311);
    if std::fs::read_dir(&root).is_ok() {
        set_mode(&root, 0o755);
        eprintln!("skipped: permissions don't prevent reading here (running as root?)");
        return;
    }

    let mut server = Command::new(env!("CARGO_BIN_EXE_depend"))
        .arg("lsp")
        .arg(&root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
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

    // The message is sent during `initialize`, before its response.
    let wait = async {
        loop {
            let message = receive(&mut stdout).await;

            if message["method"] == "window/showMessage" {
                return message["params"].clone();
            }
        }
    };
    let params = tokio::time::timeout(std::time::Duration::from_secs(10), wait).await;

    server.kill().await.unwrap();
    set_mode(&root, 0o755);

    let params = params.expect("timed out waiting for window/showMessage");
    assert_eq!(params["type"], 1, "MessageType::ERROR");
    let message = params["message"].as_str().unwrap();
    assert!(
        message.starts_with(&format!(
            "Depend discovery error: could not list {} to discover projects: ",
            root.display()
        )),
        "{message}"
    );
}
