//! Process-wide counters shared by the socket, engine, watchdog and reporter tasks:
//! bytes and credits, message and decode counts, the current slot, silence tracking,
//! and the one-shot signal the watchdog uses to force a reconnect.
//!
//! The silence clock is monotonic (milliseconds since `started`, an `Instant`), so wall-clock
//! steps (NTP, host sleep under WSL2) can neither fake a stall nor hide one, and only data
//! frames (notifications) refresh it: ping / pong traffic proves the socket is alive, not
//! that the subscription still delivers.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use tokio::sync::Notify;

use crate::config::{CREDITS_PER_CONNECTION, CREDITS_PER_MB};

/// Fixed-point scale for credits carried over from a checkpoint.
const MICRO: f64 = 1e6;

pub struct Metrics {
    pub started: Instant,
    pub bytes: AtomicU64,
    pub connections: AtomicU64,
    pub reconnects: AtomicU64,
    /// Data frames (text / binary) received.
    pub messages: AtomicU64,
    pub notifications: AtomicU64,
    pub dropped: AtomicU64,
    pub backlog: AtomicU64,
    pub decode_failures: AtomicU64,
    pub trades: AtomicU64,
    pub creates: AtomicU64,
    pub completes: AtomicU64,
    pub current_slot: AtomicU64,
    /// Uptime in milliseconds at the last data frame (or connection / subscription event).
    last_data_ms: AtomicU64,
    pub connected: AtomicBool,
    pub mints: AtomicU64,
    pub wallets: AtomicU64,
    pub creators: AtomicU64,
    pub hot_listed: AtomicU64,
    pub good_listed: AtomicU64,
    /// Registry entries, follow-list entries, stable registry entries and archive index
    /// records at the last round.
    pub registry_size: AtomicU64,
    pub follow_size: AtomicU64,
    pub stable_count: AtomicU64,
    pub archive_index: AtomicU64,
    pub reports_written: AtomicU64,
    /// Stream gaps the engine recorded (reconnects and channel drops) and triggers voided
    /// because their outcome window overlapped one.
    pub gaps: AtomicU64,
    pub voided: AtomicU64,
    /// Credits already spent by earlier runs (from the resumed checkpoint and every
    /// imported one), in micro-credits.
    pub credits_carried_micro: AtomicU64,
    /// Bytes streamed by those earlier runs, so the checkpoint's `bytes_streamed` is the
    /// lifetime figure like `credits_used`.
    pub bytes_carried: AtomicU64,
    last_error: Mutex<String>,
    /// Signalled by the watchdog when the stream has been silent for too long.
    pub force_reconnect: Notify,
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

impl Metrics {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            bytes: AtomicU64::new(0),
            connections: AtomicU64::new(0),
            reconnects: AtomicU64::new(0),
            messages: AtomicU64::new(0),
            notifications: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            backlog: AtomicU64::new(0),
            decode_failures: AtomicU64::new(0),
            trades: AtomicU64::new(0),
            creates: AtomicU64::new(0),
            completes: AtomicU64::new(0),
            current_slot: AtomicU64::new(0),
            last_data_ms: AtomicU64::new(0),
            connected: AtomicBool::new(false),
            mints: AtomicU64::new(0),
            wallets: AtomicU64::new(0),
            creators: AtomicU64::new(0),
            hot_listed: AtomicU64::new(0),
            good_listed: AtomicU64::new(0),
            registry_size: AtomicU64::new(0),
            follow_size: AtomicU64::new(0),
            stable_count: AtomicU64::new(0),
            archive_index: AtomicU64::new(0),
            reports_written: AtomicU64::new(0),
            gaps: AtomicU64::new(0),
            voided: AtomicU64::new(0),
            credits_carried_micro: AtomicU64::new(0),
            bytes_carried: AtomicU64::new(0),
            last_error: Mutex::new(String::from("-")),
            force_reconnect: Notify::new(),
        }
    }

    /// Monotonic milliseconds since the process started.
    fn uptime_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Records a received data frame of `n` bytes and refreshes the silence clock.
    pub fn note_frame(&self, n: usize) {
        self.bytes.fetch_add(n as u64, Relaxed);
        self.messages.fetch_add(1, Relaxed);
        self.touch();
    }

    /// Records a control frame (ping / pong) of `n` bytes: billed, but not a sign of data.
    pub fn note_control_frame(&self, n: usize) {
        self.bytes.fetch_add(n as u64, Relaxed);
    }

    /// Refreshes the silence clock (data frame, or a fresh connection / subscription).
    pub fn touch(&self) {
        self.last_data_ms.store(self.uptime_ms(), Relaxed);
    }

    /// Milliseconds since the last data frame (monotonic).
    pub fn silence_ms(&self) -> u64 {
        self.uptime_ms().saturating_sub(self.last_data_ms.load(Relaxed))
    }

    /// Credits consumed by this run: bytes × 20 / 1e6 plus one per connection.
    pub fn credits_this_run(&self) -> f64 {
        self.bytes.load(Relaxed) as f64 * CREDITS_PER_MB / 1e6
            + self.connections.load(Relaxed) as f64 * CREDITS_PER_CONNECTION
    }

    /// Credits consumed including those carried over from a resumed checkpoint.
    pub fn credits(&self) -> f64 {
        self.credits_this_run() + self.credits_carried_micro.load(Relaxed) as f64 / MICRO
    }

    /// Adds what an earlier run spent (the resumed checkpoint, then each imported one).
    pub fn carry(&self, credits: f64, bytes: u64) {
        self.credits_carried_micro
            .fetch_add((credits.max(0.0) * MICRO) as u64, Relaxed);
        self.bytes_carried.fetch_add(bytes, Relaxed);
    }

    /// Bytes streamed by this run plus those carried from earlier runs.
    pub fn bytes_total(&self) -> u64 {
        self.bytes.load(Relaxed).saturating_add(self.bytes_carried.load(Relaxed))
    }

    /// Credits per hour measured over this run's uptime.
    pub fn credits_per_hour(&self) -> f64 {
        let hours = self.started.elapsed().as_secs_f64() / 3600.0;
        if hours < 1e-6 {
            0.0
        } else {
            self.credits_this_run() / hours
        }
    }

    pub fn set_last_error(&self, msg: impl Into<String>) {
        let msg: String = msg.into();
        let mut short: String = msg.chars().take(160).collect();
        if short.is_empty() {
            short.push('-');
        }
        if let Ok(mut g) = self.last_error.lock() {
            *g = short;
        }
    }

    pub fn last_error(&self) -> String {
        self.last_error
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_data_frames_refresh_the_silence_clock() {
        let m = Metrics::new();
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(m.silence_ms() >= 25);
        m.note_control_frame(4);
        assert!(m.silence_ms() >= 25, "a pong must not hide a stalled subscription");
        assert_eq!(m.bytes.load(Relaxed), 4);
        m.note_frame(10);
        assert!(m.silence_ms() < 25);
        assert_eq!(m.bytes.load(Relaxed), 14);
        assert_eq!(m.messages.load(Relaxed), 1);
    }
}
