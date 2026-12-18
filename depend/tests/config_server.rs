//! Process-level tests for `depend config-server`: the readiness line, real
//! HTTP responses, port selection, startup failures and signal shutdown.
//!
//! Every server is started through `ServerProcess::spawn`, an RAII guard that
//! kills the process when dropped, so a failed assertion, panic or timeout
//! never leaves a server running. Every wait has a timeout, so a hung server
//! fails the test instead of stalling it.

use std::net::{Ipv4Addr, SocketAddr};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::process::{Child, ChildStderr, ChildStdout, Command};
use tokio::time::timeout;

const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const EXIT_TIMEOUT: Duration = Duration::from_secs(10);

const READINESS_PREFIX: &str = "depend config-server listening on http://";
const API_NOT_FOUND: &str = r#"{"error":"not found"}"#;

/// A running `depend config-server`. Dropping it kills the process.
///
/// Two independent mechanisms make sure the child dies with the guard,
/// including while a panic unwinds: `kill_on_drop(true)` on the `Command`,
/// and an explicit `start_kill()` in `Drop`. A process that already exited
/// is unaffected.
struct ServerProcess {
    child: Child,
    stdout: BufReader<ChildStdout>,
    stderr: BufReader<ChildStderr>,
    root: tempfile::TempDir,
}

/// Where a server starts within its temporary directory, and whether that
/// directory is a project. The server's directory is the nearest
/// `depend.json` at or above where it starts.
struct Start {
    /// Whether the temporary directory gets a `depend.json` (`{}`).
    root_config: bool,
    /// The directory the server is given, relative to the temporary one.
    directory: &'static str,
}

impl Start {
    /// The usual case: a project at the temporary directory, started there.
    const PROJECT_ROOT: Start = Start {
        root_config: true,
        directory: "",
    };
}

impl ServerProcess {
    /// The temporary directory. With `Start::PROJECT_ROOT`, the server's
    /// directory.
    fn root(&self) -> &std::path::Path {
        self.root.path()
    }

    fn spawn(extra_args: &[&str]) -> Self {
        Self::spawn_command("config-server", extra_args, |_| {})
    }

    /// Starts `depend <subcommand>` at `Start::PROJECT_ROOT`. `configure` can
    /// adjust the command before it is spawned, e.g. to replace `PATH`.
    fn spawn_command(
        subcommand: &str,
        extra_args: &[&str],
        configure: impl FnOnce(&mut Command),
    ) -> Self {
        Self::spawn_at(
            subcommand,
            Start::PROJECT_ROOT,
            |_| {},
            extra_args,
            configure,
        )
    }

    /// Like `spawn_command`, from `start`. `prepare` writes into the
    /// temporary directory before the server starts.
    fn spawn_at(
        subcommand: &str,
        start: Start,
        prepare: impl FnOnce(&std::path::Path),
        extra_args: &[&str],
        configure: impl FnOnce(&mut Command),
    ) -> Self {
        let root = tempfile::tempdir().unwrap();
        if start.root_config {
            std::fs::write(root.path().join("depend.json"), "{}").unwrap();
        }
        prepare(root.path());
        let directory = root.path().join(start.directory);
        std::fs::create_dir_all(&directory).unwrap();

        let mut command = Command::new(env!("CARGO_BIN_EXE_depend"));
        command
            .arg(subcommand)
            .arg(&directory)
            .args(extra_args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        configure(&mut command);

        let mut child = command
            .spawn()
            .unwrap_or_else(|error| panic!("failed to start depend {subcommand}: {error}"));

        let stdout = BufReader::new(child.stdout.take().unwrap());
        let stderr = BufReader::new(child.stderr.take().unwrap());

        Self {
            child,
            stdout,
            stderr,
            root,
        }
    }

    /// Reads the readiness line and returns the address it announces.
    ///
    /// The line must arrive while the server keeps running, which is what
    /// the explicit flush in `serve_config_server` guarantees.
    async fn read_address(&mut self) -> SocketAddr {
        match self.try_read_address().await {
            Ok(address) => address,
            Err(failure) => panic!("{failure}"),
        }
    }

    /// Like `read_address`, but a server that exits without announcing
    /// itself is returned as an error describing its exit status and stderr.
    async fn try_read_address(&mut self) -> Result<SocketAddr, StartupFailure> {
        let mut line = String::new();

        timeout(STARTUP_TIMEOUT, self.stdout.read_line(&mut line))
            .await
            .expect("timed out waiting for the readiness line")
            .expect("failed to read stdout");

        if line.is_empty() {
            // stdout closed: the server exited before announcing itself.
            let status = self.wait_for_exit().await;
            let stderr = self.stderr().await;
            return Err(StartupFailure { status, stderr });
        }

        assert!(line.ends_with('\n'), "incomplete readiness line: {line:?}");

        let address = line
            .trim_end()
            .strip_prefix(READINESS_PREFIX)
            .unwrap_or_else(|| panic!("unexpected readiness line: {line:?}"));

        let address: SocketAddr = address
            .parse()
            .unwrap_or_else(|error| panic!("bad address in {line:?}: {error}"));

        assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
        assert_ne!(address.port(), 0);
        assert!(
            self.is_running(),
            "server exited after announcing {address}"
        );

        Ok(address)
    }

    fn is_running(&mut self) -> bool {
        self.child.try_wait().expect("try_wait failed").is_none()
    }

    #[cfg(unix)]
    fn signal(&self, signal: &str) {
        let pid = self.child.id().expect("server already exited");

        let status = std::process::Command::new("kill")
            .arg(format!("-{signal}"))
            .arg(pid.to_string())
            .status()
            .expect("failed to run kill");

        assert!(status.success(), "kill -{signal} {pid} failed");
    }

    async fn wait_for_exit(&mut self) -> ExitStatus {
        timeout(EXIT_TIMEOUT, self.child.wait())
            .await
            .expect("timed out waiting for the server to exit")
            .expect("failed to wait for the server")
    }

    /// Everything the process wrote to stderr. Call after it exited.
    async fn stderr(&mut self) -> String {
        let mut stderr = String::new();

        timeout(IO_TIMEOUT, self.stderr.read_to_string(&mut stderr))
            .await
            .expect("timed out reading stderr")
            .expect("failed to read stderr");

        stderr
    }

    /// Reads stderr line by line, while the process keeps running, until a
    /// line contains `needle`. Returns that line.
    async fn read_stderr_until(&mut self, needle: &str) -> String {
        let mut seen = String::new();

        loop {
            let mut line = String::new();

            let read = timeout(IO_TIMEOUT, self.stderr.read_line(&mut line))
                .await
                .unwrap_or_else(|_| panic!("timed out waiting for {needle:?}; stderr: {seen}"))
                .expect("failed to read stderr");

            if read == 0 {
                panic!("stderr closed before {needle:?}; stderr: {seen}");
            }

            if line.contains(needle) {
                return line;
            }

            seen.push_str(&line);
        }
    }

    /// Everything the process wrote to stdout that wasn't read yet. Call after it exited.
    async fn remaining_stdout(&mut self) -> String {
        let mut stdout = String::new();

        timeout(IO_TIMEOUT, self.stdout.read_to_string(&mut stdout))
            .await
            .expect("timed out reading stdout")
            .expect("failed to read stdout");

        stdout
    }
}

/// A server that exited before printing its readiness line.
struct StartupFailure {
    status: ExitStatus,
    stderr: String,
}

impl std::fmt::Display for StartupFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "server exited before announcing readiness ({}); stderr: {}",
            self.status, self.stderr
        )
    }
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        // Errors only mean the process has already exited.
        let _ = self.child.start_kill();
    }
}

struct HttpResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl HttpResponse {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// Sends one raw HTTP/1.1 request with `Connection: close` and reads the
/// whole response. `path` goes on the request line unchanged.
async fn http(address: SocketAddr, method: &str, path: &str) -> HttpResponse {
    let exchange = async {
        let mut stream = TcpStream::connect(address).await.expect("connect");

        let request =
            format!("{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.expect("write");

        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.expect("read");
        raw
    };

    let raw = timeout(IO_TIMEOUT, exchange)
        .await
        .unwrap_or_else(|_| panic!("{method} {path} timed out"));

    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("response has no end of headers");

    let head = std::str::from_utf8(&raw[..split]).expect("response head is not UTF-8");
    let mut lines = head.split("\r\n");

    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|code| code.parse().ok())
        .expect("malformed status line");

    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_string(), value.trim().to_string()))
        .collect();

    HttpResponse {
        status,
        headers,
        body: String::from_utf8_lossy(&raw[split + 4..]).into_owned(),
    }
}

fn assert_api_not_found(response: &HttpResponse, label: &str) {
    assert_eq!(response.status, 404, "{label}");
    assert_eq!(
        response.header("content-type"),
        Some("application/json"),
        "{label}"
    );
    assert_eq!(response.body, API_NOT_FOUND, "{label}");
}

/// Polls until nothing accepts connections on `address`.
async fn assert_stops_listening(address: SocketAddr) {
    for _ in 0..200 {
        if TcpStream::connect(address).await.is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("{address} is still accepting connections");
}

/// A port that was free a moment ago.
fn unused_port() -> u16 {
    std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[tokio::test]
async fn announces_a_loopback_address_and_serves_http() {
    let mut server = ServerProcess::spawn(&[]);
    let address = server.read_address().await;

    for path in ["/api", "/api/", "/api/nope", "/api/projects/core/config"] {
        assert_api_not_found(&http(address, "GET", path).await, path);
    }
    assert_api_not_found(&http(address, "DELETE", "/api/nope").await, "DELETE");

    // A known endpoint with a method it doesn't accept: JSON 405.
    let api_post = http(address, "POST", "/api/projects").await;
    assert_eq!(api_post.status, 405);
    assert_eq!(api_post.header("content-type"), Some("application/json"));
    assert_eq!(api_post.header("allow"), Some("GET,HEAD"));
    assert_eq!(api_post.body, r#"{"error":"method not allowed"}"#);

    // Same answer with and without a frontend (debug builds may find staging/).
    let post = http(address, "POST", "/").await;
    assert_eq!(post.status, 405);
    assert_eq!(post.header("allow"), Some("GET,HEAD"));

    let root = http(address, "GET", "/").await;
    assert!(
        root.status == 200 || root.status == 503,
        "GET / should serve the frontend or explain it is missing, got {}",
        root.status
    );

    assert!(server.is_running());
}

/// The server's directory reaches the API: projects are discovered under it on each
/// request, so a project created after startup is listed.
#[tokio::test]
async fn lists_projects_under_the_root() {
    let mut server = ServerProcess::spawn(&[]);
    let address = server.read_address().await;
    let root_name = server.root().file_name().unwrap().to_string_lossy();

    let root_only = http(address, "GET", "/api/projects").await;
    assert_eq!(root_only.status, 200);
    assert_eq!(root_only.header("content-type"), Some("application/json"));
    assert_eq!(
        root_only.body,
        format!(
            r#"{{"status":"ok","projects":[{{"id":".","name":"{root_name}","parentId":null}}],"problems":[]}}"#
        )
    );

    std::fs::create_dir_all(server.root().join("packages/a")).unwrap();
    std::fs::write(server.root().join("packages/a/depend.json"), "{}").unwrap();

    let listed = http(address, "GET", "/api/projects").await;
    assert_eq!(listed.status, 200);
    assert_eq!(
        listed.body,
        format!(
            r#"{{"status":"ok","projects":[{{"id":".","name":"{root_name}","parentId":null}},{{"id":"packages/a","name":"a","parentId":"."}}],"problems":[]}}"#
        )
    );
}

/// The server's directory reaches the analysis endpoint, which reads the project from disk
/// on each request.
#[tokio::test]
async fn analyses_a_project_under_the_root() {
    let mut server = ServerProcess::spawn(&[]);
    let address = server.read_address().await;

    let unknown = http(address, "GET", "/api/analysis?project=packages%2Fa").await;
    assert_eq!(unknown.status, 404);
    assert_eq!(unknown.header("content-type"), Some("application/json"));

    std::fs::create_dir(server.root().join("src")).unwrap();
    std::fs::write(
        server.root().join("src/main.ts"),
        "import { b } from './b';\n",
    )
    .unwrap();
    std::fs::write(server.root().join("src/b.ts"), "").unwrap();

    let analysis = http(address, "GET", "/api/analysis?project=.").await;
    assert_eq!(analysis.status, 200);
    assert_eq!(analysis.header("content-type"), Some("application/json"));

    let body: serde_json::Value = serde_json::from_str(&analysis.body).unwrap();
    assert_eq!(body["status"], "ok");
    assert_eq!(body["projectId"], ".");
    let ids: Vec<_> = body["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [".", "src", "src/b.ts", "src/main.ts"]);
    assert_eq!(body["edges"][0]["targetId"], "src/b.ts");
    assert_eq!(
        body["violations"][0],
        serde_json::json!({ "edgeId": "e1", "kind": "undefined-both-namespaces" })
    );
    assert_eq!(body["allowedPairs"], serde_json::json!([]));

    // A project created after startup is found too.
    std::fs::create_dir_all(server.root().join("packages/a")).unwrap();
    std::fs::write(server.root().join("packages/a/depend.json"), "{}").unwrap();

    let nested = http(address, "GET", "/api/analysis?project=packages%2Fa").await;
    assert_eq!(nested.status, 200);
    let body: serde_json::Value = serde_json::from_str(&nested.body).unwrap();
    assert_eq!(body["status"], "ok");
    assert_eq!(body["projectId"], "packages/a");

    // A source file that isn't UTF-8 makes the analysis partial; the tree
    // and the findings are still there.
    std::fs::write(server.root().join("src/latin.ts"), b"// caf\xe9\n").unwrap();

    let partial = http(address, "GET", "/api/analysis?project=.").await;
    assert_eq!(partial.status, 200);
    let body: serde_json::Value = serde_json::from_str(&partial.body).unwrap();
    assert_eq!(body["status"], "partial");
    assert_eq!(
        body["sourceTree"]["problems"],
        serde_json::json!([{ "path": "src/latin.ts", "kind": "file-not-utf8" }])
    );
    assert_eq!(body["violations"][0]["edgeId"], "e1");

    // A configuration that can't be used fails the analysis, with its typed
    // reason, and the source tree's part is still reported.
    std::fs::write(server.root().join("depend.json"), "{ \"rule\": [] }").unwrap();

    let failed = http(address, "GET", "/api/analysis?project=.").await;
    assert_eq!(failed.status, 200);
    let body: serde_json::Value = serde_json::from_str(&failed.body).unwrap();
    assert_eq!(body["status"], "failed");
    assert_eq!(body["configuration"]["failure"]["kind"], "invalid");
    assert_eq!(body["configuration"]["failure"]["category"], "data");
    assert_eq!(body["sourceTree"]["status"], "ok");
    assert_eq!(body["analysis"], serde_json::Value::Null);
    assert!(body.get("nodes").is_none(), "{body}");
}

/// The server's directory reaches the config endpoint, which discovers projects and reads
/// `depend.json` on each request, so no restart is needed.
#[tokio::test]
async fn reads_the_config_of_a_project_under_the_root() {
    let mut server = ServerProcess::spawn(&[]);
    let address = server.read_address().await;

    let unknown = http(address, "GET", "/api/config?project=packages%2Fa").await;
    assert_eq!(unknown.status, 404);
    assert_eq!(unknown.header("content-type"), Some("application/json"));

    std::fs::write(
        server.root().join("depend.json"),
        r#"{ "specifierPolicy": "explicit" }"#,
    )
    .unwrap();

    let config = http(address, "GET", "/api/config?project=.").await;
    assert_eq!(config.status, 200);
    assert_eq!(config.header("content-type"), Some("application/json"));

    let body: serde_json::Value = serde_json::from_str(&config.body).unwrap();
    assert_eq!(body["status"], "ok");
    assert_eq!(body["projectId"], ".");
    assert_eq!(body["config"]["specifierPolicy"], "explicit");

    std::fs::create_dir_all(server.root().join("packages/a")).unwrap();
    std::fs::write(
        server.root().join("packages/a/depend.json"),
        r#"{ "specifierPolicy": "source" }"#,
    )
    .unwrap();

    let nested = http(address, "GET", "/api/config?project=packages%2Fa").await;
    assert_eq!(nested.status, 200);
    let body: serde_json::Value = serde_json::from_str(&nested.body).unwrap();
    assert_eq!(body["projectId"], "packages/a");
    assert_eq!(body["config"]["specifierPolicy"], "source");
}

/// The projects listed by a server started from `start`, with `packages/a`
/// and `packages/b` nested under the temporary directory.
async fn projects_from(start: Start) -> (ServerProcess, String) {
    let mut server = ServerProcess::spawn_at(
        "config-server",
        start,
        |root| {
            for project in ["packages/a", "packages/b"] {
                std::fs::create_dir_all(root.join(project)).unwrap();
                std::fs::write(root.join(project).join("depend.json"), "{}").unwrap();
            }
        },
        &[],
        |_| {},
    );
    let address = server.read_address().await;
    let projects = http(address, "GET", "/api/projects").await;
    assert_eq!(projects.status, 200);
    (server, projects.body)
}

/// Started in a subdirectory, the server serves the nearest `depend.json`
/// above it, with every project beneath that, not only those under the
/// starting directory.
#[tokio::test]
async fn serves_the_project_that_owns_its_directory() {
    let (server, body) = projects_from(Start {
        root_config: true,
        directory: "src/deep",
    })
    .await;
    let root_name = server.root().file_name().unwrap().to_string_lossy();

    assert_eq!(
        body,
        format!(
            r#"{{"status":"ok","projects":[{{"id":".","name":"{root_name}","parentId":null}},{{"id":"packages/a","name":"a","parentId":"."}},{{"id":"packages/b","name":"b","parentId":"."}}],"problems":[]}}"#
        )
    );
}

/// The nearest `depend.json` wins: started inside a nested project, that
/// project is the server's directory, and the one above isn't listed.
#[tokio::test]
async fn inside_a_nested_project_serves_that_project() {
    let (_server, body) = projects_from(Start {
        root_config: true,
        directory: "packages/a/src",
    })
    .await;

    assert_eq!(
        body,
        r#"{"status":"ok","projects":[{"id":".","name":"a","parentId":null}],"problems":[]}"#
    );
}

/// An excluded starting directory isn't an error for the server: it serves
/// the project above it, as from anywhere else inside it.
#[tokio::test]
async fn from_an_excluded_directory_serves_the_project_above() {
    let (server, body) = projects_from(Start {
        root_config: true,
        directory: "dist",
    })
    .await;
    let root_name = server.root().file_name().unwrap().to_string_lossy();

    assert!(
        body.starts_with(&format!(
            r#"{{"status":"ok","projects":[{{"id":".","name":"{root_name}","parentId":null}}"#
        )),
        "{body}"
    );
}

/// Whether a `depend.json` exists at or above the system's temporary
/// directory, which would make "no project" impossible to produce here.
fn config_above_temp_dir() -> bool {
    let found = recurse::recurse_upwards(&std::env::temp_dir(), "depend.json").unwrap();
    if let Some(found) = &found {
        eprintln!(
            "skipped: {} holds a depend.json above the temporary directory",
            found.display()
        );
    }
    found.is_some()
}

const WITHOUT_A_PROJECT: Start = Start {
    root_config: false,
    directory: "src",
};

/// Checks that `server` failed to start for want of a project: exit 2, no
/// readiness line, and the message.
async fn assert_fails_without_a_project(server: &mut ServerProcess) {
    let status = server.wait_for_exit().await;
    assert_eq!(status.code(), Some(2), "{status}");
    assert_eq!(server.remaining_stdout().await, "", "no readiness line");

    let stderr = server.stderr().await;
    assert!(
        stderr.contains("Application failed: no depend.json in "),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("or any directory above it; run `depend init` to create one"),
        "stderr: {stderr}"
    );
}

#[tokio::test]
async fn without_a_project_fails_to_start() {
    if config_above_temp_dir() {
        return;
    }

    let mut server =
        ServerProcess::spawn_at("config-server", WITHOUT_A_PROJECT, |_| {}, &[], |_| {});

    assert_fails_without_a_project(&mut server).await;
}

#[cfg(unix)]
#[tokio::test]
async fn sigterm_shuts_down_gracefully_with_exit_code_0() {
    let mut server = ServerProcess::spawn(&[]);
    let address = server.read_address().await;
    assert_api_not_found(&http(address, "GET", "/api/x").await, "before SIGTERM");

    server.signal("TERM");

    let status = server.wait_for_exit().await;
    assert_eq!(status.code(), Some(0), "{status}");
    assert_eq!(server.remaining_stdout().await, "", "only one stdout line");
}

#[cfg(unix)]
#[tokio::test]
async fn sigint_shuts_down_gracefully_with_exit_code_0() {
    let mut server = ServerProcess::spawn(&[]);
    let address = server.read_address().await;
    assert_api_not_found(&http(address, "GET", "/api/x").await, "before SIGINT");

    server.signal("INT");

    let status = server.wait_for_exit().await;
    assert_eq!(status.code(), Some(0), "{status}");
}

/// Sends a signal with as little delay as possible after `fire`.
///
/// Starting `kill` as a new process takes around a millisecond, which is
/// longer than the early-signal race window. Instead, a `sh` is started in
/// advance and blocks in `read`; `fire` writes the server's pid to it and
/// the shell's builtin `kill` sends the signal straight away.
#[cfg(unix)]
struct ArmedSignal {
    shell: Child,
    stdin: tokio::process::ChildStdin,
}

#[cfg(unix)]
impl ArmedSignal {
    fn arm(signal: &str) -> Self {
        let mut shell = Command::new("sh")
            .arg("-c")
            .arg(format!("read pid && kill -{signal} \"$pid\""))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .expect("failed to start sh");

        let stdin = shell.stdin.take().unwrap();

        Self { shell, stdin }
    }

    async fn fire(mut self, server: &ServerProcess) {
        let pid = server.child.id().expect("server already exited");

        self.stdin
            .write_all(format!("{pid}\n").as_bytes())
            .await
            .expect("write pid to sh");

        let status = timeout(IO_TIMEOUT, self.shell.wait())
            .await
            .expect("timed out waiting for sh")
            .expect("failed to wait for sh");

        assert!(status.success(), "sh failed to signal {pid}: {status}");
    }
}

/// Regression test for the early-signal race: handlers must be registered
/// before the readiness line is printed, so a signal sent the moment it is
/// read still shuts the server down gracefully.
#[cfg(unix)]
#[tokio::test]
async fn signals_sent_immediately_after_readiness_exit_with_code_0() {
    for signal in ["TERM", "INT"] {
        for attempt in 0..20 {
            // Armed before the server starts, so the shell is already waiting.
            let armed = ArmedSignal::arm(signal);
            let mut server = ServerProcess::spawn(&[]);
            server.read_address().await;

            armed.fire(&server).await;

            let status = server.wait_for_exit().await;
            assert_eq!(
                status.code(),
                Some(0),
                "SIG{signal} attempt {attempt}: {status}"
            );
        }
    }
}

#[tokio::test]
async fn instances_without_a_port_get_different_ports() {
    let mut first = ServerProcess::spawn(&[]);
    let mut second = ServerProcess::spawn(&[]);

    let first_address = first.read_address().await;
    let second_address = second.read_address().await;

    assert_ne!(first_address.port(), second_address.port());
    assert_api_not_found(&http(first_address, "GET", "/api/x").await, "first");
    assert_api_not_found(&http(second_address, "GET", "/api/x").await, "second");
}

#[tokio::test]
async fn explicit_port_is_used() {
    // `unused_port` releases the port before the server binds it, so another
    // process can take it in between (seen with several test binaries running
    // at once). Only that case is retried; any other failure fails the test.
    for _ in 0..5 {
        let port = unused_port();
        let mut server = ServerProcess::spawn(&["--port", &port.to_string()]);

        match server.try_read_address().await {
            Ok(address) => {
                assert_eq!(address.port(), port);
                assert_api_not_found(&http(address, "GET", "/api/x").await, "explicit port");
                return;
            }
            Err(failure)
                if failure.status.code() == Some(2)
                    && failure.stderr.contains("Address already in use") =>
            {
                continue;
            }
            Err(failure) => panic!("{failure}"),
        }
    }

    panic!("every port chosen was taken before the server could bind it");
}

#[tokio::test]
async fn occupied_port_fails_with_exit_code_2() {
    let occupied = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = occupied.local_addr().unwrap().port();

    let mut server = ServerProcess::spawn(&["--port", &port.to_string()]);

    let status = server.wait_for_exit().await;
    assert_eq!(status.code(), Some(2), "{status}");
    assert_eq!(server.remaining_stdout().await, "", "no readiness line");

    let stderr = server.stderr().await;
    assert!(
        stderr.contains(&format!(
            "Application failed: could not bind 127.0.0.1:{port}:"
        )),
        "stderr: {stderr}"
    );

    drop(occupied);
}

#[tokio::test]
async fn invalid_port_fails_with_exit_code_2() {
    let mut server = ServerProcess::spawn(&["--port", "abc"]);

    let status = server.wait_for_exit().await;
    assert_eq!(status.code(), Some(2), "{status}");
    assert_eq!(server.remaining_stdout().await, "", "no readiness line");

    let stderr = server.stderr().await;
    assert!(
        stderr.contains("error: invalid value 'abc' for '--port <port>'"),
        "stderr: {stderr}"
    );
}

#[tokio::test]
async fn dropping_the_guard_kills_the_server() {
    let mut server = ServerProcess::spawn(&[]);
    let address = server.read_address().await;

    drop(server);

    assert_stops_listening(address).await;
}

#[tokio::test]
async fn a_panicking_test_still_kills_the_server() {
    let (address_tx, address_rx) = tokio::sync::oneshot::channel();

    let failed = tokio::spawn(async move {
        let mut server = ServerProcess::spawn(&[]);
        address_tx.send(server.read_address().await).unwrap();
        panic!("simulated assertion failure while the server is running");
    })
    .await;

    assert!(failed.unwrap_err().is_panic());
    assert_stops_listening(address_rx.await.unwrap()).await;
}

/// A directory to use as the server's whole `PATH`, holding a fake
/// `xdg-open`. It records the URL it was given, then writes to stdout and
/// stderr like a chatty browser would and exits with the chosen code. No real
/// browser is ever opened.
///
/// It uses only `sh` builtins, because `PATH` contains nothing else.
#[cfg(target_os = "linux")]
struct FakeBrowser {
    dir: tempfile::TempDir,
    record: std::path::PathBuf,
}

#[cfg(target_os = "linux")]
impl FakeBrowser {
    fn exiting_with(code: u8) -> Self {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let record = dir.path().join("opened-url");
        let script = dir.path().join("xdg-open");

        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\n\
                 printf '%s' \"$1\" > \"$FAKE_BROWSER_RECORD\"\n\
                 echo 'fake browser noise on stdout'\n\
                 echo 'fake browser noise on stderr' >&2\n\
                 exit {code}\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

        Self { dir, record }
    }

    /// Starts `depend <subcommand>` with only this fake on its `PATH`.
    fn spawn(&self, subcommand: &str) -> ServerProcess {
        self.spawn_at(subcommand, Start::PROJECT_ROOT)
    }

    /// Like `spawn`, from `start`.
    fn spawn_at(&self, subcommand: &str, start: Start) -> ServerProcess {
        ServerProcess::spawn_at(
            subcommand,
            start,
            |_| {},
            &[],
            |command| {
                command
                    .env("PATH", self.dir.path())
                    .env("FAKE_BROWSER_RECORD", &self.record);
            },
        )
    }

    /// Waits until the fake was run with `expected` as its argument.
    async fn assert_opened(&self, expected: &str) {
        let mut recorded = None;

        for _ in 0..200 {
            recorded = std::fs::read_to_string(&self.record).ok();

            if recorded.as_deref() == Some(expected) {
                return;
            }

            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        panic!("expected the browser to open {expected:?}, recorded {recorded:?}");
    }

    fn was_run(&self) -> bool {
        self.record.exists()
    }
}

/// Stops a server with SIGTERM and checks that it exits 0 without writing
/// more to stdout. Returns its remaining stderr.
#[cfg(target_os = "linux")]
async fn stop_gracefully(server: &mut ServerProcess) -> String {
    server.signal("TERM");

    let status = server.wait_for_exit().await;
    assert_eq!(status.code(), Some(0), "{status}");
    assert_eq!(server.remaining_stdout().await, "", "only one stdout line");

    server.stderr().await
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn config_opens_the_announced_url_in_the_browser() {
    let browser = FakeBrowser::exiting_with(0);
    let mut server = browser.spawn("config");
    let address = server.read_address().await;

    browser.assert_opened(&format!("http://{address}")).await;
    assert_api_not_found(&http(address, "GET", "/api/x").await, "after opening");

    let stderr = stop_gracefully(&mut server).await;
    assert!(!stderr.contains("fake browser noise"), "stderr: {stderr}");
    assert!(
        !stderr.contains("could not open a browser"),
        "stderr: {stderr}"
    );
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn config_server_never_opens_a_browser() {
    let browser = FakeBrowser::exiting_with(0);
    let mut server = browser.spawn("config-server");
    let address = server.read_address().await;

    // The browser would be launched before serving starts, so once a request
    // has been answered, give a launched fake ample time to record itself.
    assert_api_not_found(&http(address, "GET", "/api/x").await, "config-server");
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert!(!browser.was_run(), "config-server must not open a browser");
    stop_gracefully(&mut server).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn config_keeps_serving_when_the_browser_fails() {
    let browser = FakeBrowser::exiting_with(3);
    let mut server = browser.spawn("config");
    let address = server.read_address().await;

    let error = server
        .read_stderr_until(&format!("Open http://{address} manually."))
        .await;
    assert!(error.contains("xdg-open failed"), "{error}");

    assert!(server.is_running());
    assert_api_not_found(&http(address, "GET", "/api/x").await, "after failure");
    stop_gracefully(&mut server).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn config_keeps_serving_without_a_browser_launcher() {
    let empty = tempfile::tempdir().unwrap();
    let mut server = ServerProcess::spawn_command("config", &[], |command| {
        command.env("PATH", empty.path());
    });
    let address = server.read_address().await;

    let error = server
        .read_stderr_until(&format!("Open http://{address} manually."))
        .await;
    assert!(error.contains("could not run xdg-open"), "{error}");

    assert!(server.is_running());
    assert_api_not_found(&http(address, "GET", "/api/x").await, "without launcher");
    stop_gracefully(&mut server).await;
}

/// `config` fails the same way, and never opens a browser: the server's
/// directory is resolved before anything is announced.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn config_without_a_project_fails_without_opening_a_browser() {
    if config_above_temp_dir() {
        return;
    }

    let browser = FakeBrowser::exiting_with(0);
    let mut server = browser.spawn_at("config", WITHOUT_A_PROJECT);

    assert_fails_without_a_project(&mut server).await;
    assert!(!browser.was_run(), "no browser without a server");
}

/// Discovery fails when the server's directory can no longer be listed. Every
/// endpoint that discovers answers `500` with the cause only: responses never
/// contain an absolute path. The server's log names the directory.
#[cfg(unix)]
#[tokio::test]
async fn a_discovery_failure_is_a_500_without_the_path() {
    use std::os::unix::fs::PermissionsExt;
    let set_mode = |path: &std::path::Path, mode: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };

    let mut server = ServerProcess::spawn(&[]);
    let address = server.read_address().await;
    let root = server.root().canonicalize().unwrap();

    set_mode(&root, 0o311);
    if std::fs::read_dir(&root).is_ok() {
        set_mode(&root, 0o755);
        eprintln!("skipped: permissions don't prevent reading here (running as root?)");
        return;
    }

    let projects = http(address, "GET", "/api/projects").await;
    let config = http(address, "GET", "/api/config?project=.").await;
    let logged = server.read_stderr_until("to discover projects").await;

    set_mode(&root, 0o755);

    let root_text = root.display().to_string();
    for (label, response) in [("projects", &projects), ("config", &config)] {
        assert_eq!(response.status, 500, "{label}: {}", response.body);
        let body: serde_json::Value = serde_json::from_str(&response.body).unwrap();
        let error = body["error"].as_str().unwrap();
        assert!(error.contains("Permission denied"), "{label}: {error}");
        assert!(
            !response.body.contains(&root_text),
            "{label}: {}",
            response.body
        );
    }
    assert!(
        logged.contains(&format!("could not list {root_text} to discover projects")),
        "{logged}"
    );
}
