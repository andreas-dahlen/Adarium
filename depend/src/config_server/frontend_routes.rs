use std::path::{Path, PathBuf};

use axum::Router;
use axum::extract::{Request, State};
use axum::handler::Handler;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::services::{ServeDir, ServeFile};

/// The body of every frontend response while no frontend is available.
const FRONTEND_UNAVAILABLE: &str = "The depend frontend is not available: no built frontend \
     was found when the server started (the server log lists the directories it checked). \
     Build depend-frontend, or serve it with the Vite dev server.";

/// Routes for the frontend.
///
/// - `Some(dir)`: serves the built frontend in `dir` (`static_frontend_routes`).
/// - `None`: no frontend was found at startup. GET and HEAD get 503 with
///   `FRONTEND_UNAVAILABLE`; other methods get 405 with `Allow: GET,HEAD`, the
///   same as when a frontend is served.
pub(super) fn frontend_routes(frontend_dir: Option<&Path>) -> Router {
    match frontend_dir {
        Some(frontend_dir) => static_frontend_routes(frontend_dir),
        None => Router::new().fallback_service(get(frontend_unavailable)),
    }
}

async fn frontend_unavailable() -> (StatusCode, &'static str) {
    (StatusCode::SERVICE_UNAVAILABLE, FRONTEND_UNAVAILABLE)
}

/// Serves the built frontend in `frontend_dir`.
///
/// Existing files, `/assets/...` included, are served by a single `ServeDir`.
/// Only paths that match no file reach `spa_fallback`, which serves
/// `index.html` for client-side routes and a bare 404 for everything else.
/// Non-GET/HEAD requests get 405 from `ServeDir` and never reach the fallback.
///
/// `redirect_to_trailing_slash(false)`: by default `ServeDir` redirects a
/// directory requested without a trailing slash (`/assets`) to `/assets/`.
/// Disabled, it looks for `<dir>/index.html` instead, and when that doesn't
/// exist the request goes to the fallback, which answers 404 for assets.
fn static_frontend_routes(frontend_dir: &Path) -> Router {
    let index = frontend_dir.join("index.html");

    Router::new().fallback_service(
        ServeDir::new(frontend_dir)
            .redirect_to_trailing_slash(false)
            .fallback(spa_fallback.with_state(index)),
    )
}

/// Called by `ServeDir` only for paths that matched no file, or that it
/// rejected as invalid. The request still carries the original URI.
async fn spa_fallback(State(index): State<PathBuf>, request: Request) -> Response {
    if !is_client_route(request.uri().path()) {
        return StatusCode::NOT_FOUND.into_response();
    }

    let mut index_file = ServeFile::new(&index);

    match index_file.try_call(request).await {
        Ok(response) => response.into_response(),
        Err(error) => {
            log::error!("could not serve {}: {error}", index.display());
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// Percent-decodes a raw URI path once, the way tower-http's `ServeDir`
/// decodes it before looking up a file
/// (`percent_encoding::percent_decode(path).decode_utf8()`).
///
/// - `%` followed by two hex digits (either case) becomes that byte.
/// - Any other `%` is kept literally, including `%` at the end, `%2` and `%zz`.
/// - The result must be valid UTF-8; otherwise `None`.
///
/// The output is never decoded again: `%252E` becomes `%2E`, not `.`.
fn percent_decode_path(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%'
            && let Some(high) = bytes.get(index + 1).and_then(hex_value)
            && let Some(low) = bytes.get(index + 2).and_then(hex_value)
        {
            decoded.push(high << 4 | low);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }

    String::from_utf8(decoded).ok()
}

fn hex_value(byte: &u8) -> Option<u8> {
    char::from(*byte).to_digit(16).map(|digit| digit as u8)
}

/// Decides whether a request path that matched no file is a client-side
/// route (served `index.html`) or a missing file (404).
///
/// `raw_path` is the request path as received, still percent-encoded. It is
/// decoded once, like `ServeDir` does, and split on both `/` and `\` (`\` is a
/// separator for `ServeDir` on Windows; treating it as one everywhere keeps
/// the answer platform-independent). Empty segments are ignored.
///
/// Not a client route:
/// - paths that don't decode to UTF-8, or contain a `.` or `..` segment;
/// - `/assets` and anything below it, matched ignoring ASCII case: on
///   case-insensitive filesystems (commonly Windows) `ServeDir` resolves
///   `/Assets/...` to the same directory;
/// - paths whose last segment has a file extension: a `.` that isn't the
///   segment's first character (so `/.well-known` is still a route).
fn is_client_route(raw_path: &str) -> bool {
    let Some(path) = percent_decode_path(raw_path) else {
        return false;
    };

    let segments: Vec<&str> = path
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty())
        .collect();

    if segments
        .iter()
        .any(|segment| *segment == "." || *segment == "..")
    {
        return false;
    }

    if segments
        .first()
        .is_some_and(|segment| segment.eq_ignore_ascii_case("assets"))
    {
        return false;
    }

    if segments
        .last()
        .is_some_and(|segment| has_extension(segment))
    {
        return false;
    }

    true
}

fn has_extension(segment: &str) -> bool {
    segment.rfind('.').is_some_and(|index| index > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_decodes(raw: &str, expected: Option<&str>) {
        assert_eq!(
            percent_decode_path(raw).as_deref(),
            expected,
            "decoding {raw:?}"
        );
    }

    fn assert_client_routes(paths: &[&str]) {
        for path in paths {
            assert!(is_client_route(path), "{path:?} should be a client route");
        }
    }

    fn assert_not_client_routes(paths: &[&str]) {
        for path in paths {
            assert!(
                !is_client_route(path),
                "{path:?} should not be a client route"
            );
        }
    }

    // percent_decode_path

    #[test]
    fn leaves_unencoded_paths_unchanged() {
        assert_decodes("/", Some("/"));
        assert_decodes("/settings/general", Some("/settings/general"));
        assert_decodes("", Some(""));
    }

    #[test]
    fn decodes_hex_digits_in_either_case() {
        assert_decodes("/favicon%2Eico", Some("/favicon.ico"));
        assert_decodes("/favicon%2eico", Some("/favicon.ico"));
    }

    #[test]
    fn decodes_encoded_separators_without_splitting() {
        assert_decodes("/assets%2Fmissing.js", Some("/assets/missing.js"));
        assert_decodes("/assets%5Cmissing", Some("/assets\\missing"));
    }

    #[test]
    fn decodes_spaces_and_multibyte_characters() {
        assert_decodes("/a%20b", Some("/a b"));
        assert_decodes("/%E4%BD%A0", Some("/你"));
    }

    #[test]
    fn keeps_malformed_sequences_literal() {
        assert_decodes("/100%", Some("/100%"));
        assert_decodes("/a%2", Some("/a%2"));
        assert_decodes("/a%zz", Some("/a%zz"));
        assert_decodes("/a%G1", Some("/a%G1"));
        // The second `%` starts a valid sequence after the first stays literal.
        assert_decodes("/%%41", Some("/%A"));
    }

    #[test]
    fn rejects_invalid_utf8() {
        assert_decodes("/%FF", None);
        assert_decodes("/%E4%BD", None);
        // Overlong encoding of `/`.
        assert_decodes("/a%C0%AFb", None);
    }

    #[test]
    fn decodes_exactly_once() {
        assert_decodes("/favicon%252Eico", Some("/favicon%2Eico"));
        assert_decodes("/assets%252Fx.js", Some("/assets%2Fx.js"));
    }

    // is_client_route

    #[test]
    fn spa_routes_are_client_routes() {
        assert_client_routes(&[
            "/",
            "/settings",
            "/settings/",
            "//settings",
            "/projects/core/rules",
            "/.well-known",
            "/apiary",
            "/assets-dashboard",
            "/my-assets/x",
        ]);
    }

    #[test]
    fn encoded_separators_in_spa_routes_are_client_routes() {
        assert_client_routes(&["/settings%2Fgeneral", "/settings%5Cgeneral"]);
    }

    #[test]
    fn double_encoding_is_decoded_once() {
        // Decodes to `/favicon%2Eico`: no `.`, so ServeDir sees no extension either.
        assert_client_routes(&["/favicon%252Eico"]);
    }

    #[test]
    fn assets_are_never_client_routes() {
        assert_not_client_routes(&[
            "/assets",
            "/assets/",
            "//assets/x",
            "/assets/app.js",
            "/assets/deep/x",
        ]);
    }

    #[test]
    fn assets_match_ignoring_case() {
        assert_not_client_routes(&["/Assets/missing.js", "/ASSETS/missing.js"]);

        // Without an extension, so only the assets rule can reject them.
        assert_not_client_routes(&[
            "/Assets",
            "/ASSETS/",
            "/aSsEtS/deep/x",
            "/%41ssets/x",
            "/Assets%5Cx",
        ]);

        // Only the whole first segment counts.
        assert_client_routes(&["/Assets-dashboard", "/my-Assets/x"]);
    }

    #[test]
    fn paths_with_file_extensions_are_not_client_routes() {
        assert_not_client_routes(&[
            "/favicon.ico",
            "/robots.txt",
            "/x/app.js",
            "/index.html",
            "/.well-known/config.json",
        ]);
    }

    #[test]
    fn encoded_assets_and_files_are_not_client_routes() {
        assert_not_client_routes(&[
            "/favicon%2Eico",
            "/assets%2Fmissing.js",
            "/assets%2F",
            "/%61ssets/x.js",
            "/%61ssets/x",
        ]);
    }

    #[test]
    fn invalid_paths_are_not_client_routes() {
        assert_not_client_routes(&[
            "/%FF",
            "/a%C0%AFb",
            "/../etc/passwd",
            "/a/../b",
            "/a/%2E%2E/b",
            "/a/./b",
            "/a/%2E/b",
        ]);
    }

    #[test]
    fn encoded_backslashes_separate_segments() {
        assert_not_client_routes(&[
            "/assets%5Cmissing",
            "/a%5C..%5Cb",
            "/a%5C.%5Cb",
            "/assets%5C",
            "/x%5Capp.js",
        ]);
    }

    #[test]
    fn literal_backslashes_separate_segments() {
        assert_not_client_routes(&["/assets\\missing", "/a\\..\\b", "/x\\app.js"]);
        assert_client_routes(&["/settings\\general"]);
    }

    #[test]
    fn extension_is_a_dot_after_the_first_character() {
        assert!(has_extension("app.js"));
        assert!(has_extension("archive.tar.gz"));
        assert!(has_extension("trailing."));
        assert!(has_extension(".config.json"));
        assert!(has_extension("你.png"));
        assert!(!has_extension(".well-known"));
        assert!(!has_extension("settings"));
    }

    // static_frontend_routes, over real HTTP

    use crate::config_server::test_http::{TestResponse, request};
    use std::fs;

    const INDEX_HTML: &str = "<!doctype html><title>depend</title>";

    /// A built frontend: `index.html`, a root-level file and one asset.
    fn frontend_fixture() -> tempfile::TempDir {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("index.html"), INDEX_HTML).unwrap();
        fs::write(temp.path().join("favicon.svg"), "<svg/>").unwrap();
        fs::create_dir(temp.path().join("assets")).unwrap();
        fs::write(temp.path().join("assets/app.js"), "console.log(1)").unwrap();
        temp
    }

    async fn get(path: &str) -> TestResponse {
        send("GET", path).await
    }

    async fn send(method: &str, path: &str) -> TestResponse {
        let frontend = frontend_fixture();
        request(static_frontend_routes(frontend.path()), method, path).await
    }

    fn assert_index(response: &TestResponse, path: &str) {
        assert_eq!(response.status, 200, "{path}");
        assert_eq!(response.body, INDEX_HTML, "{path}");
        assert_eq!(response.header("content-type"), Some("text/html"), "{path}");
    }

    fn assert_bare_404(response: &TestResponse, path: &str) {
        assert_eq!(response.status, 404, "{path}");
        assert_eq!(response.body, "", "{path} must not return a body");
        assert_eq!(response.header("content-type"), None, "{path}");
    }

    #[tokio::test]
    async fn root_serves_index() {
        assert_index(&get("/").await, "/");
    }

    #[tokio::test]
    async fn client_routes_serve_index() {
        for path in ["/settings", "/settings/rules", "/settings/", "/.well-known"] {
            assert_index(&get(path).await, path);
        }
    }

    #[tokio::test]
    async fn existing_files_are_served_with_their_mime_type() {
        let favicon = get("/favicon.svg").await;
        assert_eq!(favicon.status, 200);
        assert_eq!(favicon.body, "<svg/>");
        assert_eq!(favicon.header("content-type"), Some("image/svg+xml"));

        let app = get("/assets/app.js").await;
        assert_eq!(app.status, 200);
        assert_eq!(app.body, "console.log(1)");
        assert_eq!(app.header("content-type"), Some("text/javascript"));
    }

    #[tokio::test]
    async fn missing_assets_are_404_never_index() {
        for path in [
            "/assets/missing.js",
            "/assets/",
            "/assets",
            "/Assets/missing",
        ] {
            assert_bare_404(&get(path).await, path);
        }
    }

    #[tokio::test]
    async fn missing_files_with_extensions_are_404() {
        for path in ["/favicon.ico", "/robots.txt", "/settings/app.js"] {
            assert_bare_404(&get(path).await, path);
        }
    }

    #[tokio::test]
    async fn encoded_paths_follow_the_same_rules() {
        for path in [
            "/favicon%2Eico",
            "/assets%2Fmissing.js",
            "/..%2F..%2Fetc%2Fpasswd",
            "/assets%5Cmissing",
            "/a%5C..%5Cb",
            "/a%5C.%5Cb",
        ] {
            assert_bare_404(&get(path).await, path);
        }

        assert_index(&get("/settings%2Fgeneral").await, "/settings%2Fgeneral");

        // ServeDir decodes `%2F` too and finds the file, consistent with the classifier.
        let app = get("/assets%2Fapp.js").await;
        assert_eq!(app.status, 200);
        assert_eq!(app.body, "console.log(1)");
        assert_eq!(app.header("content-type"), Some("text/javascript"));
    }

    #[tokio::test]
    async fn other_methods_are_405_without_reaching_the_fallback() {
        for path in ["/", "/settings", "/assets/app.js", "/assets/missing.js"] {
            let response = send("POST", path).await;
            assert_eq!(response.status, 405, "{path}");
            assert_eq!(response.header("allow"), Some("GET,HEAD"), "{path}");
        }
    }

    #[tokio::test]
    async fn head_requests_have_headers_but_no_body() {
        for path in ["/", "/settings"] {
            let response = send("HEAD", path).await;
            assert_eq!(response.status, 200, "{path}");
            assert_eq!(response.body, "", "{path}");
            assert_eq!(response.header("content-type"), Some("text/html"), "{path}");
            assert_eq!(
                response.header("content-length"),
                Some(INDEX_HTML.len().to_string().as_str()),
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn missing_index_after_startup_is_a_500() {
        let frontend = frontend_fixture();
        let router = static_frontend_routes(frontend.path());
        fs::remove_file(frontend.path().join("index.html")).unwrap();

        assert_eq!(request(router, "GET", "/settings").await.status, 500);
    }

    // frontend_routes

    #[tokio::test]
    async fn with_a_frontend_dir_serves_the_static_frontend() {
        let frontend = frontend_fixture();
        let router = frontend_routes(Some(frontend.path()));

        assert_index(
            &request(router.clone(), "GET", "/settings").await,
            "/settings",
        );
        assert_bare_404(
            &request(router.clone(), "GET", "/assets/missing.js").await,
            "/assets/missing.js",
        );

        let post = request(router, "POST", "/").await;
        assert_eq!(post.status, 405);
        assert_eq!(post.header("allow"), Some("GET,HEAD"));
    }

    #[tokio::test]
    async fn without_a_frontend_get_is_503_with_an_explanation() {
        for path in [
            "/",
            "/settings",
            "/assets/app.js",
            "/favicon.ico",
            "/assets/missing.js",
        ] {
            let response = request(frontend_routes(None), "GET", path).await;

            assert_eq!(response.status, 503, "{path}");
            assert_eq!(response.body, FRONTEND_UNAVAILABLE, "{path}");
            assert_eq!(
                response.header("content-type"),
                Some("text/plain; charset=utf-8"),
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn without_a_frontend_head_is_503_with_an_empty_body() {
        for path in ["/", "/settings"] {
            let response = request(frontend_routes(None), "HEAD", path).await;

            assert_eq!(response.status, 503, "{path}");
            assert_eq!(response.body, "", "{path}");
        }
    }

    #[tokio::test]
    async fn without_a_frontend_other_methods_are_405() {
        for method in ["POST", "PUT", "DELETE", "PATCH"] {
            for path in ["/", "/settings"] {
                let response = request(frontend_routes(None), method, path).await;

                assert_eq!(response.status, 405, "{method} {path}");
                assert_eq!(
                    response.header("allow"),
                    Some("GET,HEAD"),
                    "{method} {path}"
                );
            }
        }
    }
}
