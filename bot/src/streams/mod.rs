//! The streams (bot/SPEC.md §3): the Enhanced WebSocket and `preconfSubscribe` sources (`ws`),
//! the notification / frame decoders (`wsframe`), JSON-RPC reads with the credit meter (`rpc`),
//! the `.hftf` recorder (`recorder`) and the replay source (`replay`).  LaserStream (`laser`)
//! is behind the cargo feature `laserstream`: written and compiled in step 4, wired into `main`
//! in Phase 3 (SPEC §13 — the plan that carries it is the user's call).
//!
//! node1's Tx Stream (`udp`, 2026-09-23) was removed on 2026-09-30: streams are Helius-only
//! (DECISIONS 73a); node1 stays a relay in `relay.rs`.  Its stream byte 5 and record kind 9 are
//! reserved (`types::RETIRED_STREAM_BYTES`, `frame::kind::RETIRED_NODE1`).
//!
//! Live sources stamp every record with two clocks (SPEC §3.6): `recv_unix_ns` (`SystemTime`,
//! for humans and files) and `recv_mono_ns` (a process-start `Instant`, for pacing).  Neither
//! is ever read for a decision; the decision path reads the record.

#[cfg(feature = "laserstream")]
pub mod laser;
/// which feed shows a transaction first (`hft-bot feed-lead`, 2026-10-03)
pub mod lead;
pub mod merge;
pub mod recorder;
pub mod replay;
pub mod rpc;
/// Helius Shred Delivery: raw shreds over UDP, deshredded here (2026-10-03, DECISIONS 91)
pub mod shred;
pub mod ws;
pub mod wsframe;

use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The live stamp clock: one per process, shared by every live source.
#[derive(Debug, Clone, Copy)]
pub struct LiveClock {
    start: Instant,
}

impl Default for LiveClock {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveClock {
    pub fn new() -> Self {
        Self { start: Instant::now() }
    }

    /// `(recv_unix_ns, recv_mono_ns)` now.
    pub fn stamp(&self) -> (u64, u64) {
        (unix_ns_now(), self.mono_ns())
    }

    pub fn mono_ns(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }
}

/// Wall-clock unix ns (0 when the clock is before the epoch).
pub fn unix_ns_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)).unwrap_or(0)
}

/// `YYYYmmddTHHMMSSZ` of a unix time in ns (the file stamps of SPEC §3.3), no chrono crate.
pub fn stamp_utc(unix_ns: u64) -> String {
    let secs = unix_ns / 1_000_000_000;
    let (y, m, d, hh, mm, ss) = civil_from_unix(secs);
    format!("{y:04}{m:02}{d:02}T{hh:02}{mm:02}{ss:02}Z")
}

/// Days-from-civil inverse (Howard Hinnant's algorithm), UTC.
pub fn civil_from_unix(secs: u64) -> (u64, u64, u64, u64, u64, u64) {
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (hh, mm, ss) = (rem / 3_600, (rem % 3_600) / 60, rem % 60);
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as u64, m as u64, d as u64, hh, mm, ss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_are_utc_iso_basic() {
        assert_eq!(stamp_utc(0), "19700101T000000Z");
        // 2026-09-16 17:52:15 UTC = 1789581135
        assert_eq!(stamp_utc(1_789_581_135 * 1_000_000_000), "20260916T175215Z");
        assert_eq!(civil_from_unix(951_782_400), (2000, 2, 29, 0, 0, 0));
        let c = LiveClock::new();
        let (u, m) = c.stamp();
        assert!(u > 1_700_000_000_000_000_000);
        assert!(c.mono_ns() >= m);
    }
}
