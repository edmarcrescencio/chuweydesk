//! Application logging.
//!
//! Logs go to stdout (dev) and to a daily-rotated file in the app's log directory
//! (`%LOCALAPPDATA%\com.chuweydesk.app\logs` on Windows). The level is controlled with
//! the `CHUWEYDESK_LOG` env var using `tracing` filter syntax, e.g.
//! `CHUWEYDESK_LOG=chuweydesk_lib=debug`.
//!
//! Rule: never log screen contents, keystrokes, tokens or other secrets.

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

const DEFAULT_FILTER: &str = "info,chuweydesk_lib=debug";

/// Initializes global logging. The returned guard must be kept alive for the
/// lifetime of the process, otherwise buffered file logs are lost.
pub fn init(log_dir: &Path) -> std::io::Result<WorkerGuard> {
    std::fs::create_dir_all(log_dir)?;
    let file_appender = tracing_appender::rolling::daily(log_dir, "chuweydesk.log");
    let (file_writer, guard) = tracing_appender::non_blocking(file_appender);

    let filter = EnvFilter::try_from_env("CHUWEYDESK_LOG")
        .unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));

    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_target(true))
        .with(fmt::layer().with_ansi(false).with_writer(file_writer))
        .try_init()
        .map_err(|e| std::io::Error::other(e.to_string()))?;

    Ok(guard)
}
