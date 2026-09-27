//! `SlotClock` (bot/SPEC.md §1, §3.6): the highest slot seen per stream, `now_slot()` and a
//! monotonic nanosecond clock that is FED from frames — in replay every value comes from the
//! records (kind-7 marks and frame slots); `Instant::now()` is never read for a decision
//! [design: determinism].  Lock-free: every field is an atomic, one relaxed load per read.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::types::StreamId;

/// One clock for every decision (SPEC §1: "every decision reads one clock").
#[derive(Debug, Default)]
pub struct SlotClock {
    /// highest slot carried by any data frame of that stream, indexed by `StreamId::index`
    per_stream: [AtomicU64; 6],
    /// the highest slot over all streams
    highest: AtomicU64,
    /// the latest monotonic ns fed by a frame or clock mark (live: the ingest thread's
    /// `Instant`-derived value; replay: the record's `recv_mono_ns`)
    mono_ns: AtomicU64,
    /// the latest unix ns fed the same way (status lines, decision rows)
    unix_ns: AtomicU64,
}

/// What `observe` reports about a frame's slot relative to the clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotAdvance {
    /// the frame's slot is at or below what this stream had already seen
    Same,
    /// this stream moved to a higher slot (`from` → `to`); `global` = the whole clock moved too —
    /// the exit engine's slot boundary on the backbone (SPEC §3.6)
    Higher { from: u64, to: u64, global: bool },
}

impl SlotClock {
    pub const fn new() -> Self {
        Self {
            per_stream: [
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
            ],
            highest: AtomicU64::new(0),
            mono_ns: AtomicU64::new(0),
            unix_ns: AtomicU64::new(0),
        }
    }

    /// Feeds one frame: its stream, slot and the receive clocks.  Slots never go backwards on
    /// a stream (a late frame of a lower slot is `Same`).
    pub fn observe(&self, stream: StreamId, slot: u64, recv_unix_ns: u64, recv_mono_ns: u64) -> SlotAdvance {
        self.tick(recv_unix_ns, recv_mono_ns);
        let cell = &self.per_stream[stream.index()];
        let before = cell.fetch_max(slot, Ordering::AcqRel);
        if slot <= before {
            return SlotAdvance::Same;
        }
        let global_before = self.highest.fetch_max(slot, Ordering::AcqRel);
        SlotAdvance::Higher { from: before, to: slot, global: slot > global_before }
    }

    /// A clock mark without a slot (kind-7 record, ping, pong): only the time moves.
    pub fn tick(&self, recv_unix_ns: u64, recv_mono_ns: u64) {
        self.mono_ns.fetch_max(recv_mono_ns, Ordering::AcqRel);
        self.unix_ns.fetch_max(recv_unix_ns, Ordering::AcqRel);
    }

    /// The highest slot carried by any data frame (SPEC §3.6).
    pub fn now_slot(&self) -> u64 {
        self.highest.load(Ordering::Relaxed)
    }

    pub fn slot_of(&self, stream: StreamId) -> u64 {
        self.per_stream[stream.index()].load(Ordering::Relaxed)
    }

    /// Monotonic ns as last fed — never `Instant::now()`.
    pub fn now_mono_ns(&self) -> u64 {
        self.mono_ns.load(Ordering::Relaxed)
    }

    pub fn now_unix_ns(&self) -> u64 {
        self.unix_ns.load(Ordering::Relaxed)
    }

    /// How many slots behind the clock a stream is (0 when it is the leader).
    pub fn lag_of(&self, stream: StreamId) -> u64 {
        self.now_slot().saturating_sub(self.slot_of(stream))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highest_slot_wins_and_never_goes_back() {
        let c = SlotClock::new();
        assert_eq!(c.observe(StreamId::Ws, 100, 1, 10), SlotAdvance::Higher { from: 0, to: 100, global: true });
        assert_eq!(c.observe(StreamId::Ws, 99, 2, 11), SlotAdvance::Same);
        assert_eq!(c.observe(StreamId::Laser, 101, 3, 12), SlotAdvance::Higher { from: 0, to: 101, global: true });
        // Ws catching up to 101 is a per-stream advance but not a global one
        assert_eq!(c.observe(StreamId::Ws, 101, 4, 13), SlotAdvance::Higher { from: 100, to: 101, global: false });
        assert_eq!(c.now_slot(), 101);
        assert_eq!(c.slot_of(StreamId::Ws), 101);
        assert_eq!(c.slot_of(StreamId::Preconf), 0);
        assert_eq!(c.lag_of(StreamId::Preconf), 101);
        assert_eq!(c.now_mono_ns(), 13);
        assert_eq!(c.now_unix_ns(), 4);
        // time is fed, never read from the OS: a lower mark does not move it back
        c.tick(1, 5);
        assert_eq!(c.now_mono_ns(), 13);
    }
}
