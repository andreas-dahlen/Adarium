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
