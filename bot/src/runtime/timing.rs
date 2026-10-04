//! The buckets of the send path's histograms (`RuntimeCounters`), split out of `runtime/build.rs`
//! to keep it under the 900-line rule: the trigger's age in milliseconds before the send
//! (DECISIONS 56(a)) and the in-box path in 50 µs steps (review B2, 2026-10-03).

use super::Runtime;

/// The width of an in-box bucket, µs.
const IN_BOX_STEP_US: u64 = 50;
/// The 50 µs steps end here; above it the buckets are coarse (an interval this long is a stall,
/// not the path).
const IN_BOX_FINE_US: u64 = 5_000;

/// The histogram bucket of a trigger age (DECISIONS 56(a)): fine below 100 ms, where the budget
/// will sit, coarse above.  Sorts lexically in `counters.json` by the zero-padded lower edge.
pub(crate) fn age_bucket(ms: u64) -> String {
    let edges: [u64; 12] = [10, 25, 50, 75, 100, 150, 200, 300, 500, 1_000, 2_000, 5_000];
    let mut lo = 0u64;
    for &e in &edges {
        if ms < e {
            return format!("{lo:05}-{e:05}ms");
        }
        lo = e;
    }
    format!("{lo:05}+ms")
}

/// The bucket of an in-box interval of `ns` nanoseconds (review B2): `<lo>-<hi>us` in 50 µs
/// steps under 5 ms — the path is 0.2–1.5 ms, which the millisecond histogram above cannot
/// resolve — then 5–10 ms, 10–50 ms and `050000+us`.  Sorts lexically by the zero-padded lower
/// edge.
pub(crate) fn in_box_bucket(ns: u64) -> String {
    let us = ns / 1_000;
    if us < IN_BOX_FINE_US {
        let lo = us / IN_BOX_STEP_US * IN_BOX_STEP_US;
        return format!("{lo:06}-{:06}us", lo + IN_BOX_STEP_US);
    }
    match us {
        0..=9_999 => "005000-010000us".to_string(),
        10_000..=49_999 => "010000-050000us".to_string(),
        _ => "050000+us".to_string(),
    }
}

impl Runtime {
    /// Review B2 (2026-10-03): one BUY's in-box path into the two histograms — the trigger's
    /// receive stamp to the first hand-off (`first_ns`: the stamp every copy of the first batch
    /// carries, taken as the batch is handed to the sender) and to the last (`last_ns`: read when
    /// the last batch's hand-off returned, so every copy of the intent is with the sender).  All
    /// three stamps are on the live clock.  Called AFTER the last hand-off: no copy waits for it.
    pub(crate) fn note_in_box(&mut self, trigger_recv_mono_ns: u64, first_ns: u64, last_ns: u64) {
        *self.counters.in_box_first_us_hist.entry(in_box_bucket(first_ns.saturating_sub(trigger_recv_mono_ns))).or_insert(0) += 1;
        *self.counters.in_box_last_us_hist.entry(in_box_bucket(last_ns.saturating_sub(trigger_recv_mono_ns))).or_insert(0) += 1;
    }
}
