//! Logging and terminal output.
//!
//! * A terminal layer (INFO and above, tables excluded because they are printed directly)
//!   and a non-blocking file layer writing `logs/scorer.log.<UTC date>` through a daily
//!   rolling `tracing-appender` that keeps the last `LOG_KEEP_DAYS` files; `RUST_LOG`
//!   narrows or widens the file layer (default `info`).
//! * The transport crates (`tungstenite`, `tokio-tungstenite`, `rustls`) are never logged
//!   below INFO, whatever `RUST_LOG` says: their records reach tracing through the `log`
//!   bridge, and tungstenite's handshake TRACE prints the request line, which carries the
//!   endpoint URL and therefore the API key. The cap is a fixed filter combined with the
//!   `RUST_LOG` filter, so no directive can widen it.
//! * `stdout_line` / `stderr_line`: the only way the program writes to the terminal
//!   outside tracing. They ignore write errors, so a closed pipe (`| head`, a dead `tee`, a
//!   vanished terminal) can never panic a task or block the shutdown path.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use tracing::{Level, Subscriber};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::{EnvFilter, FilterExt, filter_fn};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, fmt};

use crate::config::LOG_KEEP_DAYS;

/// Log file name prefix; the appender appends `.<YYYY-MM-DD>` (UTC).
pub const LOG_FILE: &str = "scorer.log";

/// Crates whose records are capped at INFO in the file (see the module comment).
const TRANSPORT_TARGETS: [&str; 3] = ["tungstenite", "tokio_tungstenite", "rustls"];

/// True unless `target` belongs to a transport crate and `level` is below INFO.
fn transport_allowed(target: &str, level: &Level) -> bool {
    if *level <= Level::INFO {
        return true;
    }
    !TRANSPORT_TARGETS.iter().any(|t| {
        target.starts_with(t) && (target.len() == t.len() || target[t.len()..].starts_with("::"))
    })
}

/// The file layer: `env` (from `RUST_LOG`) combined with the transport cap.
fn file_layer<S, W>(writer: W, env: EnvFilter) -> impl Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    let cap = filter_fn(|meta| transport_allowed(meta.target(), meta.level()));
    fmt::layer()
        .with_writer(writer)
        .with_ansi(false)
        .with_target(true)
        .with_filter(env.and(cap))
}

/// Installs the global subscriber; keep the returned guard alive until exit so the file
/// layer flushes.
pub fn init(log_dir: &Path) -> Result<WorkerGuard> {
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(LOG_FILE)
        .max_log_files(LOG_KEEP_DAYS)
        .build(log_dir)
        .with_context(|| format!("opening the log file in {}", log_dir.display()))?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let env = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let file_layer = file_layer(writer, env);
    let stdout_layer = fmt::layer()
        .with_writer(std::io::stdout)
        .with_ansi(std::io::stdout().is_terminal())
        .with_target(false)
        .log_internal_errors(false)
        .with_filter(filter_fn(|meta| *meta.level() <= Level::INFO && meta.target() != "table"));
    tracing_subscriber::registry()
        .with(file_layer)
        .with(stdout_layer)
        .try_init()
        .context("installing the tracing subscriber")?;
    Ok(guard)
}

/// The file the appender writes today (`<dir>/scorer.log.<UTC date>`).
pub fn current_log_path(log_dir: &Path) -> PathBuf {
    log_dir.join(format!("{LOG_FILE}.{}", chrono::Utc::now().format("%Y-%m-%d")))
}

/// Writes one line to stdout, ignoring errors (a closed pipe must never panic a task).
pub fn stdout_line(text: &str) {
    let out = std::io::stdout();
    let mut lock = out.lock();
    let _ = writeln!(lock, "{text}");
    let _ = lock.flush();
}

/// Writes one line to stderr, ignoring errors.
pub fn stderr_line(text: &str) {
    let err = std::io::stderr();
    let mut lock = err.lock();
    let _ = writeln!(lock, "{text}");
    let _ = lock.flush();
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A `MakeWriter` that collects everything the layer writes.
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Sink {
        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
        }
    }

    #[test]
    fn transport_cap_is_target_and_level_based() {
        assert!(!transport_allowed("tungstenite::handshake::client", &Level::TRACE));
        assert!(!transport_allowed("tungstenite", &Level::DEBUG));
        assert!(!transport_allowed("tokio_tungstenite", &Level::TRACE));
        assert!(!transport_allowed("rustls::client::hs", &Level::DEBUG));
        assert!(transport_allowed("tungstenite::protocol", &Level::INFO));
        assert!(transport_allowed("tungstenite", &Level::WARN));
        assert!(transport_allowed("pump_scorer::ws", &Level::TRACE));
        assert!(transport_allowed("tungstenite_like_crate", &Level::TRACE), "prefix only counts at a path boundary");
    }

    #[test]
    fn file_layer_never_records_the_handshake_trace() {
        let sink = Sink::default();
        let writer = sink.clone();
        let layer = file_layer(move || writer.clone(), EnvFilter::new("trace,tungstenite::handshake=trace"));
        let subscriber = tracing_subscriber::registry().with(layer);
        tracing::subscriber::with_default(subscriber, || {
            tracing::event!(
                target: "tungstenite::handshake::client",
                Level::TRACE,
                "Request: \"GET /?api-key=SECRET-KEY-VALUE HTTP/1.1\""
            );
            tracing::event!(target: "tokio_tungstenite", Level::DEBUG, "transport debug SECRET-KEY-VALUE");
            tracing::event!(target: "rustls::client", Level::TRACE, "rustls trace SECRET-KEY-VALUE");
            tracing::event!(target: "tungstenite::protocol", Level::WARN, "transport warning kept");
            tracing::event!(target: "pump_scorer::ws", Level::TRACE, "application trace kept");
        });
        let text = sink.text();
        assert!(!text.contains("SECRET-KEY-VALUE"), "{text}");
        assert!(text.contains("transport warning kept"), "{text}");
        assert!(text.contains("application trace kept"), "{text}");
    }

    #[test]
    fn log_path_is_dated() {
        let p = current_log_path(Path::new("logs"));
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert!(name.starts_with("scorer.log."), "{name}");
        assert_eq!(name.len(), "scorer.log.2026-01-01".len(), "{name}");
    }
}
