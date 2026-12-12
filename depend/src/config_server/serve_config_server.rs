use std::io::Write;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::net::TcpListener;

use super::create_router::create_router;
use super::launch_browser::launch_browser;
use super::resolve_frontend_dir::{find_frontend_dir, frontend_dir_candidates};
use crate::api::ApiState;

/// Runs the config server on `127.0.0.1:<port>` until SIGINT/Ctrl+C or, on
/// Unix, SIGTERM, then shuts down gracefully.
///
/// `port` 0 lets the OS assign a free port. The actual address is announced
/// as a single flushed line on stdout so a parent process reading a pipe can
/// discover it immediately.
///
/// With `open_browser`, the announced URL is also opened in the default
/// browser, after the readiness line. A browser that can't be opened is
/// logged and never stops the server or changes the result.
///
/// The frontend directory is resolved once, here. A missing frontend is not
/// an error: the server still starts, so the API stays usable.
///
/// `root` and `exclusions` (the directory argument, `--exclude`) are handed to the API
/// handlers, which use them to discover projects.
pub async fn serve_config_server(
    port: u16,
    open_browser: bool,
    root: PathBuf,
    exclusions: Vec<String>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let candidates = frontend_dir_candidates();
    let frontend_dir = find_frontend_dir(&candidates);

    match &frontend_dir {
        Some(dir) => log::info!("found frontend in {}", dir.display()),
        None => log::warn!("{}", missing_frontend_warning(&candidates)),
    }

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .map_err(|error| format!("could not bind 127.0.0.1:{port}: {error}"))?;

    let addr = listener.local_addr()?;

    // Must happen before the URL is printed: once a parent process reads the
    // line it may signal us at any moment, and every handler has to be
    // registered with the OS by then.
    let shutdown = listen_for_shutdown();

    let url = format!("http://{addr}");

    {
        let mut stdout = std::io::stdout().lock();
        writeln!(stdout, "depend config-server listening on {url}")?;
        stdout.flush()?;
    }

    // The listener is already bound, so the browser's first request waits in
    // the accept backlog until `axum::serve` picks it up.
    if open_browser {
        launch_browser(&url);
    }

    let state = Arc::new(ApiState { root, exclusions });

    axum::serve(listener, create_router(frontend_dir.as_deref(), state))
        .with_graceful_shutdown(shutdown)
        .await?;

    Ok(())
}

/// The warning logged when no candidate directory contains a frontend.
fn missing_frontend_warning(candidates: &[PathBuf]) -> String {
    if candidates.is_empty() {
        return "no frontend found: there were no directories to check for index.html; \
                serving API only."
            .to_string();
    }

    let checked = candidates
        .iter()
        .map(|candidate| candidate.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");

    format!(
        "no frontend found (looked for index.html in: {checked}); serving API only. \
         Build depend-frontend, or use the Vite dev server."
    )
}

/// Registers the shutdown signal handlers with the OS **during this call** and
/// returns a future that completes when one of them fires: SIGINT or SIGTERM
/// on Unix, Ctrl+C on Windows.
///
/// This is deliberately a plain function, not an `async fn`, and it doesn't
/// use `tokio::signal::ctrl_c()`: that is an `async fn` that only registers its
/// handler when first awaited, which left a window after the URL was printed
/// in which a signal killed the process. `tokio::signal::unix::signal` and
/// `tokio::signal::windows::ctrl_c` register when called, and a signal that
/// arrives before the returned future is first polled is still delivered to it.
///
/// A handler that can't be registered is logged now and replaced by a future
/// that never completes, so it can't trigger an immediate shutdown.
fn listen_for_shutdown() -> impl Future<Output = ()> + Send + 'static {
    #[cfg(unix)]
    let (first, second) = {
        use tokio::signal::unix::SignalKind;

        (
            listen_unix(SignalKind::interrupt(), "SIGINT"),
            listen_unix(SignalKind::terminate(), "SIGTERM"),
        )
    };

    #[cfg(windows)]
    let (first, second) = (listen_windows_ctrl_c(), std::future::pending::<()>());

    async move {
        tokio::select! {
            () = first => {}
            () = second => {}
        }

        log::info!("shutting down");
    }
}

#[cfg(unix)]
fn listen_unix(
    kind: tokio::signal::unix::SignalKind,
    name: &'static str,
) -> impl Future<Output = ()> + Send + 'static {
    // Registration happens here, synchronously.
    let signal = tokio::signal::unix::signal(kind)
        .inspect_err(|error| log::error!("could not listen for {name}: {error}"))
        .ok();

    async move {
        match signal {
            Some(mut signal) => {
                signal.recv().await;
            }
            None => std::future::pending().await,
        }
    }
}

#[cfg(windows)]
fn listen_windows_ctrl_c() -> impl Future<Output = ()> + Send + 'static {
    // Registration happens here, synchronously.
    let signal = tokio::signal::windows::ctrl_c()
        .inspect_err(|error| log::error!("could not listen for Ctrl+C: {error}"))
        .ok();

    async move {
        match signal {
            Some(mut signal) => {
                signal.recv().await;
            }
            None => std::future::pending().await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_frontend_warning_lists_the_checked_directories() {
        let candidates = [
            PathBuf::from("/opt/depend/frontend"),
            PathBuf::from("/src/staging"),
        ];

        assert_eq!(
            missing_frontend_warning(&candidates),
            "no frontend found (looked for index.html in: /opt/depend/frontend, /src/staging); \
             serving API only. Build depend-frontend, or use the Vite dev server."
        );
    }

    #[test]
    fn missing_frontend_warning_without_candidates_says_nothing_was_checked() {
        assert_eq!(
            missing_frontend_warning(&[]),
            "no frontend found: there were no directories to check for index.html; \
             serving API only."
        );
    }
}
