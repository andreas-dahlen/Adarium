//! Test-only HTTP client for exercising routers over a real socket.
//!
//! Each request starts its own server on `127.0.0.1:0`, sends one raw
//! HTTP/1.1 request with `Connection: close`, reads the whole response and
//! stops the server again. This needs no dependencies beyond axum and tokio.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use axum::Router;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

/// Upper bound for connecting, writing and reading one response, so a broken
/// router fails the test instead of hanging it.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) struct TestResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// The address the server listened on. It is no longer listening once
    /// `request` returns.
    pub addr: SocketAddr,
}

impl TestResponse {
    /// Looks up a header by name, ignoring ASCII case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// A server running in a spawned task. Dropping it aborts the task, so the
/// server stops on every path out of `request`, including panics.
struct ServerTask {
    addr: SocketAddr,
    handle: JoinHandle<()>,
}

impl ServerTask {
    async fn start(router: Router) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("bind test server");
        let addr = listener.local_addr().expect("test server address");

        let handle = tokio::spawn(async move {
            axum::serve(listener, router).await.expect("test server");
        });

        Self { addr, handle }
    }
}

impl Drop for ServerTask {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

/// Serves `router`, sends `method path` to it and returns the parsed response.
///
/// `path` is written to the request line byte for byte, so percent-encoded
/// paths reach the router exactly as given.
pub(super) async fn request(router: Router, method: &str, path: &str) -> TestResponse {
    let server = ServerTask::start(router).await;

    let raw = tokio::time::timeout(REQUEST_TIMEOUT, send(server.addr, method, path))
        .await
        .unwrap_or_else(|_| panic!("{method} {path} timed out"));

    let addr = server.addr;
    drop(server);

    parse_response(&raw, addr)
}

async fn send(addr: SocketAddr, method: &str, path: &str) -> Vec<u8> {
    let mut stream = TcpStream::connect(addr)
        .await
        .expect("connect to test server");

    let request =
        format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .await
        .expect("write request");

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.expect("read response");
    raw
}

fn parse_response(raw: &[u8], addr: SocketAddr) -> TestResponse {
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("response has no end of headers");

    let head = std::str::from_utf8(&raw[..split]).expect("response head is not UTF-8");
    let body = String::from_utf8_lossy(&raw[split + 4..]).into_owned();

    let mut lines = head.split("\r\n");
    let status_line = lines.next().expect("response has no status line");
    let status = status_line
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_else(|| panic!("malformed status line: {status_line}"));

    let headers = lines
        .map(|line| {
            let (name, value) = line
                .split_once(':')
                .unwrap_or_else(|| panic!("malformed header line: {line}"));
            (name.trim().to_string(), value.trim().to_string())
        })
        .collect();

    let response = TestResponse {
        status,
        headers,
        body,
        addr,
    };

    // Bodies are read verbatim; chunked framing would end up in `body`.
    assert!(
        response
            .header("transfer-encoding")
            .is_none_or(|value| !value.eq_ignore_ascii_case("chunked")),
        "chunked responses are not supported by this helper"
    );

    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::get;

    /// Polls until nothing accepts connections on `addr`. An aborted task is
    /// only dropped (closing its listener) when the runtime next runs it.
    async fn assert_stops_listening(addr: SocketAddr) {
        for _ in 0..100 {
            if TcpStream::connect(addr).await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{addr} is still accepting connections");
    }

    #[tokio::test]
    async fn returns_status_headers_and_body() {
        let router = Router::new().route("/", get(|| async { "ok" }));

        let response = request(router, "GET", "/").await;

        assert_eq!(response.status, 200);
        assert_eq!(response.body, "ok");
        assert_eq!(
            response.header("Content-Type"),
            Some("text/plain; charset=utf-8")
        );
        assert_eq!(response.header("content-length"), Some("2"));
    }

    #[tokio::test]
    async fn reports_error_statuses() {
        let router = Router::new().route("/", get(|| async { "ok" }));

        assert_eq!(request(router.clone(), "GET", "/missing").await.status, 404);
        assert_eq!(request(router, "POST", "/").await.status, 405);
    }

    #[tokio::test]
    async fn head_responses_have_no_body() {
        let router = Router::new().route("/", get(|| async { "ok" }));

        let response = request(router, "HEAD", "/").await;

        assert_eq!(response.status, 200);
        assert_eq!(response.body, "");
    }

    #[tokio::test]
    async fn sends_the_path_unchanged() {
        let router = Router::new().fallback(|uri: axum::http::Uri| async move { uri.to_string() });

        let response = request(router, "GET", "/a%2Fb%5Cc%2E").await;

        assert_eq!(response.body, "/a%2Fb%5Cc%2E");
    }

    #[tokio::test]
    async fn server_stops_after_the_response() {
        let router = Router::new().route("/", get(|| async { "ok" }));

        let response = request(router, "GET", "/").await;

        assert_stops_listening(response.addr).await;
    }

    #[tokio::test]
    async fn server_stops_when_the_caller_panics() {
        let router = Router::new().route("/", get(|| async { "ok" }));
        let (addr_tx, addr_rx) = tokio::sync::oneshot::channel();

        let panicked = tokio::spawn(async move {
            let server = ServerTask::start(router).await;
            addr_tx.send(server.addr).unwrap();
            panic!("simulated failure while the server is running");
        })
        .await;

        assert!(panicked.unwrap_err().is_panic());
        assert_stops_listening(addr_rx.await.unwrap()).await;
    }
}
