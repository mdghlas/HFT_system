//! Watchdog task: the periodic status line (never silent), silence detection on the
//! stream (warning after 20 s, forced reconnect after 60 s; measured on data frames only,
//! with a monotonic clock) and the credit budget guard.

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use anyhow::Result;
use tracing::{info, warn};

use crate::config::{Cli, SILENCE_RECONNECT, SILENCE_WARN};
use crate::metrics::Metrics;
use crate::shutdown::Shutdown;

/// Formats an integer with thousands separators.
pub fn commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `1h02m03s` style uptime.
pub fn fmt_uptime(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}h{:02}m{:02}s", s / 3600, (s % 3600) / 60, s % 60)
}

/// Counters at the start of the current status interval (for rates).
pub struct Window {
    pub at: Instant,
    pub notifications: u64,
    pub slot: u64,
}

/// Builds the one-line status from the shared counters.
pub fn status_line(cli: &Cli, m: &Metrics, w: &Window) -> String {
    let now = Instant::now();
    let dt = now.duration_since(w.at).as_secs_f64().max(1e-3);
    let notifs = m.notifications.load(Relaxed);
    let slot = m.current_slot.load(Relaxed);
    let d_notif = notifs.saturating_sub(w.notifications);
    let d_slot = slot.saturating_sub(w.slot);
    let per_slot = if w.slot > 0 && d_slot > 0 {
        format!("{:.1}", d_notif as f64 / d_slot as f64)
    } else {
        "-".to_string()
    };
    let credits = m.credits();
    let per_hour = m.credits_per_hour();
    let left = if per_hour > 0.0 {
        format!("{:.0}h left", (cli.credit_budget - credits).max(0.0) / per_hour)
    } else {
        "-".to_string()
    };
    let conn = if m.connected.load(Relaxed) { "" } else { " RECONNECTING" };
    format!(
        "status{conn} | up {} | slot {} age {:.1}s | {:.1} notif/s {}/slot | {:.2} MB | credits {} ({}/h, {}) | mints {} | wallets {} (hot {}) | creators {} (good {}) | registry {} (follow {}, stable {}, archived {}) | reconnects {} | dropped {} | gaps {} voided {} | decode fail {} | backlog {} | last error: {}",
        fmt_uptime(m.started.elapsed()),
        slot,
        m.silence_ms() as f64 / 1000.0,
        d_notif as f64 / dt,
        per_slot,
        m.bytes.load(Relaxed) as f64 / 1e6,
        commas(credits as u64),
        commas(per_hour as u64),
        left,
        commas(m.mints.load(Relaxed)),
        commas(m.wallets.load(Relaxed)),
        commas(m.hot_listed.load(Relaxed)),
        commas(m.creators.load(Relaxed)),
        commas(m.good_listed.load(Relaxed)),
        commas(m.registry_size.load(Relaxed)),
        commas(m.follow_size.load(Relaxed)),
        commas(m.stable_count.load(Relaxed)),
        commas(m.archive_index.load(Relaxed)),
        m.reconnects.load(Relaxed),
        m.dropped.load(Relaxed),
        m.gaps.load(Relaxed),
        m.voided.load(Relaxed),
        m.decode_failures.load(Relaxed),
        m.backlog.load(Relaxed),
        m.last_error(),
    )
}

pub async fn run(cli: Arc<Cli>, metrics: Arc<Metrics>, shutdown: Shutdown) -> Result<()> {
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut window = Window {
        at: Instant::now(),
        notifications: metrics.notifications.load(Relaxed),
        slot: metrics.current_slot.load(Relaxed),
    };
    let mut last_status = Instant::now();
    let mut warned = false;
    let mut forced = false;
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            _ = shutdown.wait() => return Ok(()),
        }
        let silence = Duration::from_millis(metrics.silence_ms());
        if metrics.connected.load(Relaxed) {
            if silence >= SILENCE_RECONNECT && !forced {
                warn!(silence_secs = silence.as_secs(), "stream silent for over 60 s; forcing a reconnect");
                metrics.set_last_error(format!("silence {}s, forced reconnect", silence.as_secs()));
                metrics.force_reconnect.notify_one();
                forced = true;
            } else if silence >= SILENCE_WARN && !warned {
                warn!(silence_secs = silence.as_secs(), "no message from the stream for 20 s");
                warned = true;
            }
        }
        if silence < SILENCE_WARN {
            warned = false;
            forced = false;
        }
        let credits = metrics.credits();
        if credits >= cli.credit_budget {
            warn!(credits = credits as u64, budget = cli.credit_budget as u64, "credit budget reached; stopping");
            shutdown.trigger(format!(
                "credit budget reached ({} of {} credits)",
                commas(credits as u64),
                commas(cli.credit_budget as u64)
            ));
            return Ok(());
        }
        if last_status.elapsed() >= cli.status_interval {
            let line = status_line(&cli, &metrics, &window);
            info!("{line}");
            window = Window {
                at: Instant::now(),
                notifications: metrics.notifications.load(Relaxed),
                slot: metrics.current_slot.load(Relaxed),
            };
            last_status = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting_helpers() {
        assert_eq!(commas(0), "0");
        assert_eq!(commas(999), "999");
        assert_eq!(commas(1000), "1,000");
        assert_eq!(commas(8_500_000), "8,500,000");
        assert_eq!(fmt_uptime(Duration::from_secs(3723)), "1h02m03s");
    }
}
