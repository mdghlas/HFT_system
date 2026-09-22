//! The live merge (bot/SPEC.md §3.1, §3.4; `bot/facts/streams.md:326`): several live sources
//! and the follow-list reloader read by ONE consumer thread, in `recv_mono_ns` order — the key
//! `ReplaySource::pick` uses, so a replay of a run's frames reproduces the run's own
//! consumption order (the phase-2 replay-clean criterion, SPEC §11).
//!
//! `DynamicInclude` lives here too: the pre-confirmation `accountInclude` IS the follow list,
//! so a reload has to reach the subscription as well as the detector.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use solana_pubkey::Pubkey;

use super::ws::{LiveWsSource, TryNext};
use super::LiveClock;
use crate::frame::{Record, Source};
use crate::types::StreamId;

/// The `accountInclude` of the pre-confirmation feed, which is the follow list and therefore
/// changes while the bot runs (SPEC §3.2).  Every connect reads the current list from here and
/// a bumped `version` ends the session, so the next one subscribes with the new list.
///
/// [deviation, SPEC §3.2 "List change = second subscribe, then unsubscribe the old id"]: the
/// re-subscribe is done by **ending the session**, not by a second subscription on the live
/// socket.  Reason: after the ack every text frame on the socket is a data record, so a second
/// reply would have to be re-parsed out of the data path; the reconnect costs one honest
/// `gap` on the preconf stream (≈ 1 s, §3.4 voids the windows it overlaps) and nothing else.
/// The in-session path is owed before the preconf feed carries a live entry (BUILD_LOG.md).
#[derive(Debug)]
pub struct DynamicInclude {
    addrs: Mutex<Vec<Pubkey>>,
    version: AtomicU64,
}

impl DynamicInclude {
    pub fn new(addrs: Vec<Pubkey>) -> Self {
        Self { addrs: Mutex::new(addrs), version: AtomicU64::new(0) }
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    pub fn addrs(&self) -> Vec<Pubkey> {
        self.addrs.lock().map(|g| g.clone()).unwrap_or_else(|p| p.into_inner().clone())
    }

    /// Replaces the list and bumps the version (the running session ends at its next mark).
    pub fn set(&self, addrs: Vec<Pubkey>) {
        match self.addrs.lock() {
            Ok(mut g) => *g = addrs,
            Err(p) => *p.into_inner() = addrs,
        }
        self.version.fetch_add(1, Ordering::Release);
    }
}

/// What `MergedLive` merges: a non-blocking record source.  The trait exists so the merge
/// order can be tested without a socket.
pub trait TryNextSource: Send {
    fn try_next(&mut self) -> TryNext;
}

impl TryNextSource for LiveWsSource {
    fn try_next(&mut self) -> TryNext {
        LiveWsSource::try_next(self)
    }
}

/// LaserStream merges by the same rule as the two WebSocket sources — by `recv_mono_ns` — so a
/// replay of a three-source run is the same interleaving (wired 2026-09-21).
#[cfg(feature = "laserstream")]
impl TryNextSource for super::laser::LiveLaserSource {
    fn try_next(&mut self) -> TryNext {
        super::laser::LiveLaserSource::try_next(self)
    }
}

/// How long a head record waits for a source that has none yet, before it is emitted anyway
/// [design].  Inside a task the stamp and the `try_send` are adjacent (tens of µs), so 500 µs
/// covers the reordering window; the bound is what keeps a silent feed — the pre-confirmation
/// one is not continuous (SPEC §3.2) — from stalling the busy one.
pub const MERGE_SETTLE: Duration = Duration::from_micros(500);

/// A consumer-side record queue merged with the live sources: the follow-list reloader's
/// kind-6 snapshots (SPEC §3.3 "at start and on every reload") enter the pipeline through it,
/// in `recv_mono_ns` order with the frames.  `armed` is raised before the sender stamps its
/// record and lowered after the push, so the merge waits for one only while it is on its way.
#[derive(Debug)]
/// `Clone` so several side threads can inject (the list reloader and the ALT fetcher of
/// DECISIONS 46(f)); `mpsc::Sender` is multi-producer by construction.
#[derive(Clone)]
pub struct Injector {
    tx: std::sync::mpsc::Sender<Record>,
    armed: Arc<AtomicBool>,
}

impl Injector {
    /// Stamps with the run's clock and pushes; `false` when the consumer is gone.
    pub fn push_with(&self, clock: &LiveClock, f: impl FnOnce(u64, u64) -> Record) -> bool {
        self.armed.store(true, Ordering::Release);
        let (u, m) = clock.stamp();
        let ok = self.tx.send(f(u, m)).is_ok();
        self.armed.store(false, Ordering::Release);
        ok
    }
}

/// The receiving half of an `Injector`, held by `MergedLive`.
#[derive(Debug)]
pub struct InjectRx {
    rx: std::sync::mpsc::Receiver<Record>,
    armed: Arc<AtomicBool>,
}

/// One injected-record channel.
pub fn inject_channel() -> (Injector, InjectRx) {
    let (tx, rx) = std::sync::mpsc::channel();
    let armed = Arc::new(AtomicBool::new(false));
    (Injector { tx, armed: armed.clone() }, InjectRx { rx, armed })
}

/// Several live sources read by one consumer thread [design], in **`recv_mono_ns` order** —
/// the key `ReplaySource::pick` uses (`replay.rs:157-170`), so a replay of a run's frames
/// reproduces the run's own consumption order.  That is what the phase-2 replay-clean
/// criterion needs (SPEC §11) and what `facts/streams.md:326` requires ("merge by
/// `recv_mono_ns` … because dedup-by-signature depends on their relative order"); a
/// round-robin consumer would order `ws, preconf, ws, …` instead and every `seq`,
/// `first_seen` and Padre-dedup verdict would differ between the run and its replay.
///
/// One record of lookahead per source: the smallest head is emitted once every other open
/// source holds a head too, else after `MERGE_SETTLE`.  `None` once every live source has
/// closed and no head is left (the injector alone never keeps the run alive).  The record's
/// own `stream()` routes it to its recorder; the merged id is `Replay`-neutral `Ws`.
pub struct MergedLive<'a> {
    sources: Vec<&'a mut dyn TryNextSource>,
    inject: Option<InjectRx>,
    /// one slot per source, the injector last when present
    heads: Vec<Option<Record>>,
    closed: Vec<bool>,
    clock: LiveClock,
}

impl<'a> MergedLive<'a> {
    /// `clock` must be the one the sources stamp with (`LiveClock` carries its own epoch).
    pub fn new(sources: Vec<&'a mut dyn TryNextSource>, clock: LiveClock) -> Self {
        Self::with_injector(sources, clock, None)
    }

    pub fn with_injector(sources: Vec<&'a mut dyn TryNextSource>, clock: LiveClock, inject: Option<InjectRx>) -> Self {
        let n = sources.len() + usize::from(inject.is_some());
        Self { sources, inject, heads: (0..n).map(|_| None).collect(), closed: vec![false; n], clock }
    }

    /// Reads one record into an empty slot, without blocking.
    fn fill(&mut self, i: usize) {
        if self.heads[i].is_some() || self.closed[i] {
            return;
        }
        if i < self.sources.len() {
            match self.sources[i].try_next() {
                TryNext::Record(r) => self.heads[i] = Some(r),
                TryNext::Empty => {}
                TryNext::Closed => self.closed[i] = true,
            }
        } else if let Some(inj) = self.inject.as_ref() {
            match inj.rx.try_recv() {
                Ok(r) => self.heads[i] = Some(r),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.closed[i] = true,
            }
        }
    }

    /// `true` while a source that could still deliver an earlier record holds no head.  The
    /// injector counts only while it is arming a record (one per list reload), so the busy
    /// path never waits on it.
    fn awaiting(&self) -> bool {
        let live = self.sources.len();
        if (0..live).any(|j| !self.closed[j] && self.heads[j].is_none()) {
            return true;
        }
        match self.inject.as_ref() {
            Some(inj) if !self.closed[live] && self.heads[live].is_none() => inj.armed.load(Ordering::Acquire),
            _ => false,
        }
    }

    /// Every live source closed (the injector is not a live source).
    fn live_done(&self) -> bool {
        (0..self.sources.len()).all(|j| self.closed[j])
    }
}

impl Source for MergedLive<'_> {
    fn id(&self) -> StreamId {
        StreamId::Ws
    }

    fn next(&mut self) -> Option<Record> {
        loop {
            for i in 0..self.heads.len() {
                self.fill(i);
            }
            let best = self
                .heads
                .iter()
                .enumerate()
                .filter_map(|(i, h)| h.as_ref().map(|r| (i, r.recv_mono_ns)))
                .min_by_key(|(_, m)| *m);
            match best {
                Some((i, mono)) => {
                    if !self.awaiting() || self.clock.mono_ns().saturating_sub(mono) >= MERGE_SETTLE.as_nanos() as u64 {
                        return self.heads[i].take();
                    }
                    std::thread::sleep(Duration::from_micros(100));
                }
                None => {
                    if self.live_done() {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::kind;
    use crate::wire::{PAMM, PUMP};

    /// A scripted source for the merge tests.
    struct Canned(std::collections::VecDeque<Record>);

    impl TryNextSource for Canned {
        fn try_next(&mut self) -> TryNext {
            match self.0.pop_front() {
                Some(r) => TryNext::Record(r),
                None => TryNext::Closed,
            }
        }
    }

    fn rec(mono: u64, slot: u64) -> Record {
        Record::new(kind::WS_TEXT, mono, mono, slot, Vec::new())
    }

    #[test]
    fn merged_live_emits_in_recv_mono_order() {
        // the live consumer must order by `recv_mono_ns`, exactly as `ReplaySource::pick`
        // does: a round-robin consumer would emit 10, 15, 20, 25, … and the replay of the same
        // frames would emit 10, 12, 15, 18, … — the phase-2 replay diff fails on that alone
        let mut a = Canned(vec![rec(10, 1), rec(20, 3), rec(30, 5)].into());
        let mut b = Canned(vec![rec(12, 2), rec(25, 4), rec(31, 6)].into());
        let sources: Vec<&mut dyn TryNextSource> = vec![&mut a, &mut b];
        let mut m = MergedLive::new(sources, LiveClock::new());
        let mut got = Vec::new();
        while let Some(r) = m.next() {
            got.push(r.recv_mono_ns);
        }
        assert_eq!(got, vec![10, 12, 20, 25, 30, 31]);
    }

    #[test]
    fn merged_live_injects_list_records_in_order() {
        let (inj, rx) = inject_channel();
        let clock = LiveClock::new();
        // the injected record is stamped with the run's clock, so it sorts with the frames
        assert!(inj.push_with(&clock, |u, m| Record::new(kind::LIST, u, m, 0, b"snapshot".to_vec())));
        let mut a = Canned(vec![rec(u64::MAX, 1)].into());
        let sources: Vec<&mut dyn TryNextSource> = vec![&mut a];
        let mut m = MergedLive::with_injector(sources, clock, Some(rx));
        let first = m.next().expect("a record");
        assert_eq!(first.kind, kind::LIST, "the earlier stamp comes first");
        let second = m.next().expect("the frame");
        assert_eq!(second.kind, kind::WS_TEXT);
        // the injector alone does not keep the run alive once every live source has closed
        assert!(m.next().is_none());
    }

    #[test]
    fn dynamic_include_bumps_its_version() {
        let d = DynamicInclude::new(vec![PUMP]);
        let v0 = d.version();
        d.set(vec![PUMP, PAMM]);
        assert_ne!(d.version(), v0, "a list change must end the preconf session");
        assert_eq!(d.addrs(), vec![PUMP, PAMM]);
    }

}
