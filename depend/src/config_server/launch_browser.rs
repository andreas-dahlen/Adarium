#[cfg(target_os = "linux")]
use std::process::Stdio;

#[cfg(target_os = "linux")]
use tokio::process::Command;

/// The program that opens a URL in the user's default browser.
#[cfg(target_os = "linux")]
const LAUNCHER: &str = "xdg-open";

/// Asks the desktop to open `url` in the default browser. Never fails and
/// never blocks: the server keeps running whatever happens here.
///
/// - The launcher's stdin, stdout and stderr are all null. It must not write
///   to our stdout, which carries only the readiness line, and browser chatter
///   shouldn't clutter the terminal either.
/// - It runs in its own process group, so Ctrl+C in the terminal stops depend
///   but not a browser that the launcher started in the foreground.
/// - It is never awaited on the serving path: some launchers only return when
///   the browser exits. A background task logs a failure once it exits.
///
/// Every failure is logged as an error that names the URL, so the user can
/// open it manually.
pub(super) fn launch_browser(url: &str) {
    #[cfg(target_os = "linux")]
    spawn_launcher(url);

    #[cfg(not(target_os = "linux"))]
    report_failure(url, "opening a browser is only supported on Linux");
}

#[cfg(target_os = "linux")]
fn spawn_launcher(url: &str) {
    let spawned = Command::new(LAUNCHER)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();

    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            report_failure(url, &format!("could not run {LAUNCHER}: {error}"));
            return;
        }
    };

    let url = url.to_string();

    // Tokio reaps the child, so it never lingers as a zombie, even if the
    // server shuts down first and this task is dropped.
    tokio::spawn(async move {
        match child.wait().await {
            Ok(status) if status.success() => log::debug!("{LAUNCHER} opened {url}"),
            Ok(status) => report_failure(&url, &format!("{LAUNCHER} failed ({status})")),
            Err(error) => report_failure(&url, &format!("could not wait for {LAUNCHER}: {error}")),
        }
    });
}

/// Logged at error level: the default log level is `error`, and the user
/// needs to see this without `--verbose`.
fn report_failure(url: &str, reason: &str) {
    log::error!("could not open a browser: {reason}. Open {url} manually.");
}
