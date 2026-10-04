//! The live merge (bot/SPEC.md §3.1, §3.4; `bot/facts/streams.md:326`): several live sources
//! and the follow-list reloader read by ONE consumer thread.  A head record is emitted the
//! moment it exists (2026-09-30, `docs/NEXT_SESSION.md` step 3C: no settle hold — a trigger is
//! acted on when its first copy arrives, from whichever feed); when two heads are present the
//! older `recv_mono_ns` goes first, the key `ReplaySource::pick` uses.  The one wait left is for
//! a record the list reloader has armed (`Injector`), sub-millisecond and once per reload.
//! What the missing hold costs the replay-clean criterion (SPEC §11) is counted, not hidden:
//! `MergeStats::reordered` (`bot/EXIT_CRITERION.md`).
//!
//! `DynamicInclude` lives here too: the pre-confirmation `accountInclude` IS the follow list,
//! so a reload has to reach the subscription as well as the detector.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
///
/// 2026-10-03 (DECISIONS 91(o)): addresses can be MUTED — left out of the subscription while
/// they stay in the list — when the decision thread finds a listed wallet whose transactions keep
/// failing to land (`ingest::Pipeline`, `streams.mute_after_unconfirmed`).  A list reload keeps
/// the mutes; the last address is never muted (an empty `signerInclude` is "every signer").
#[derive(Debug)]
pub struct DynamicInclude {
    addrs: Mutex<Vec<Pubkey>>,
    muted: Mutex<std::collections::HashSet<Pubkey>>,
    version: AtomicU64,
}

impl DynamicInclude {
    pub fn new(addrs: Vec<Pubkey>) -> Self {
        Self { addrs: Mutex::new(addrs), muted: Mutex::new(std::collections::HashSet::new()), version: AtomicU64::new(0) }
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    /// The list as subscribed: every address that is not muted.
    pub fn addrs(&self) -> Vec<Pubkey> {
        let all = self.addrs.lock().map(|g| g.clone()).unwrap_or_else(|p| p.into_inner().clone());
        let muted = self.muted.lock().unwrap_or_else(|p| p.into_inner());
        if muted.is_empty() {
            return all;
        }
        all.into_iter().filter(|a| !muted.contains(a)).collect()
    }

    /// Leaves `addr` out of the subscription (the session ends at its next mark and the next one
    /// subscribes without it).  `false` = already muted, not in the list, or the last address.
    pub fn mute(&self, addr: Pubkey) -> bool {
        let listed = self.addrs.lock().map(|g| g.contains(&addr)).unwrap_or(false);
        let left = self.addrs().len();
        let mut muted = self.muted.lock().unwrap_or_else(|p| p.into_inner());
        if !listed || left <= 1 || !muted.insert(addr) {
            return false;
        }
        drop(muted);
        self.version.fetch_add(1, Ordering::Release);
        true
    }

    /// Puts a muted address back (re-subscribes).  `false` = it was not muted.
    pub fn unmute(&self, addr: &Pubkey) -> bool {
        let removed = self.muted.lock().map(|mut g| g.remove(addr)).unwrap_or(false);
        if removed {
            self.version.fetch_add(1, Ordering::Release);
        }
        removed
    }

    pub fn muted_len(&self) -> usize {
        self.muted.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// The muted addresses, sorted (a feed that matches on any MENTION of an address — the
    /// decoded-shred feed — also excludes them, `Feed::request_dynamic`).
    pub fn muted(&self) -> Vec<Pubkey> {
        let mut v: Vec<Pubkey> = self.muted.lock().map(|g| g.iter().copied().collect()).unwrap_or_default();
        v.sort();
        v
    }

    /// Replaces the list and bumps the version (the running session ends at its next mark) —
    /// only when the address SET changed (review A4, 2026-10-03): the scorer rewrites the file
    /// every report round with a new `generated_at` and new scores, the reloader hands every
    /// rewrite here, and each bump ended both trigger sessions (a ≥ 1 s hole each, ~96 a day).
    ///
    /// Never an empty subscription (review A7 / G2): Helius reads an empty `signerInclude` /
    /// `accountInclude` as no constraint — every signer's pump buys at 10 credits a message, every
    /// pump transaction on the decoded feed — and the scorer writes an empty list when nothing is
    /// active (right after a restart on an old state).  A list that leaves nothing once the mutes
    /// are out is refused and the last non-empty set stays subscribed, the mute's own rule.
    pub fn set(&self, addrs: Vec<Pubkey>) -> ListUpdate {
        {
            let muted = self.muted.lock().unwrap_or_else(|p| p.into_inner());
            if addrs.iter().all(|a| muted.contains(a)) {
                return ListUpdate::RefusedEmpty;
            }
        }
        let mut g = self.addrs.lock().unwrap_or_else(|p| p.into_inner());
        if same_subscription(&g, &addrs) {
            return ListUpdate::Same;
        }
        *g = addrs;
        drop(g);
        self.version.fetch_add(1, Ordering::Release);
        ListUpdate::Changed
    }
}

/// Whether two lists subscribe the same addresses: the same set, in any order and with any
/// repeats (the scorer orders by score).  A list longer than the pre-confirmation filter's cap is
/// compared in order, because the order picks the addresses that go out
/// (`ws::preconf_subscribe_request` takes the first `PRECONF_LIST_CAP`).
fn same_subscription(old: &[Pubkey], new: &[Pubkey]) -> bool {
    if old.len() > super::ws::PRECONF_LIST_CAP || new.len() > super::ws::PRECONF_LIST_CAP {
        return old == new;
    }
    let a: std::collections::HashSet<&Pubkey> = old.iter().collect();
    let b: std::collections::HashSet<&Pubkey> = new.iter().collect();
    a == b
}

/// What `DynamicInclude::set` did with a reloaded list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListUpdate {
    /// a new address set: the session ends at its next mark and re-subscribes
    Changed,
    /// the same addresses: nothing to re-send
    Same,
    /// the list left nothing to subscribe: the last non-empty set is kept
    RefusedEmpty,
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

/// How the consumer waits when no source holds a record [design, 2026-09-30].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleWait {
    /// the hot path on its pinned core (`ops.hot_core`, CLAUDE.md §3.3): spin for `SPIN_FOR`,
    /// then `yield_now` per round, never a sleep — the old 1 ms sleep (median 0.5 ms) was most
    /// of the "1.0 ms in-box path" of `docs/PLACEMENT_LEVERS.md` §4
    Spin,
    /// no pinned core (the laptop, the tests): `yield_now` for `SPIN_FOR`, then `IDLE_SLEEP` per
    /// round, so an idle run does not burn a core it shares
    Yield,
}

/// How long an idle consumer spins (or yields) before it yields (or sleeps): the backbone
/// delivers dozens of records a second, so an idle stretch longer than this is a silent feed.
pub const SPIN_FOR: Duration = Duration::from_micros(200);
/// The sleep per idle round without a pinned core (`IdleWait::Yield`), after `SPIN_FOR`.
pub const IDLE_SLEEP: Duration = Duration::from_micros(100);

/// What the merge counts; the pipeline copies it into `counters.json` (`ingest::Counters`).
#[derive(Debug, Default)]
pub struct MergeStats {
    /// records emitted
    pub emitted: AtomicU64,
    /// a record emitted with a `recv_mono_ns` older than the newest emitted before it: its
    /// source stamped it first but pushed it into its channel later (the stamp and the push are
    /// tens of µs apart inside a task).  Without a hold this is the price of acting at once; the
    /// count and the worst gap say how often the live order differed from the replay's stamp
    /// order (`bot/EXIT_CRITERION.md`, replay-clean tolerance)
    pub reordered: AtomicU64,
    pub reorder_max_ns: AtomicU64,
    /// rounds spent waiting for a record the injector had armed (list reloads)
    pub injector_waits: AtomicU64,
}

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

/// Several live sources read by one consumer thread [design].  The smallest present head is
/// emitted at once: when only one source holds a record, that record — no wait for the others
/// (2026-09-30; before, a head waited `MERGE_SETTLE` = 500 µs for every open source to show a
/// head, and the consumer slept 1 ms whenever none was waiting).  When several heads are
/// present the older `recv_mono_ns` goes first, the key `ReplaySource::pick` uses
/// (`replay.rs`), so live and replay consume in the same order whenever both copies were
/// already in their channels — and `MergeStats::reordered` counts the times they were not
/// (`facts/streams.md:326`: "merge by `recv_mono_ns` … because dedup-by-signature depends on
/// their relative order").
///
/// One record of lookahead per source.  `None` once every live source has closed and no head
/// is left (the injector alone never keeps the run alive).  The record's own `stream()` routes
/// it to its recorder; the merged id is `Replay`-neutral `Ws`.
pub struct MergedLive<'a> {
    sources: Vec<&'a mut dyn TryNextSource>,
    inject: Option<InjectRx>,
    /// one slot per source, the injector last when present
    heads: Vec<Option<Record>>,
    closed: Vec<bool>,
    idle: IdleWait,
    stats: Arc<MergeStats>,
    /// the newest `recv_mono_ns` emitted so far (the reorder reference)
    last_mono: u64,
    /// when the current idle stretch began; `None` while records flow.  Read only to choose
    /// between spinning and yielding — never for a decision (SPEC §3.6)
    idle_since: Option<Instant>,
}

impl<'a> MergedLive<'a> {
    /// No injector, the laptop's idle policy (the tests).
    pub fn new(sources: Vec<&'a mut dyn TryNextSource>) -> Self {
        Self::with_injector(sources, None, IdleWait::Yield)
    }

    /// `idle` is `Spin` only when this thread really is pinned to the hot core (`main.rs`).
    pub fn with_injector(sources: Vec<&'a mut dyn TryNextSource>, inject: Option<InjectRx>, idle: IdleWait) -> Self {
        let n = sources.len() + usize::from(inject.is_some());
        Self {
            sources,
            inject,
            heads: (0..n).map(|_| None).collect(),
            closed: vec![false; n],
            idle,
            stats: Arc::new(MergeStats::default()),
            last_mono: 0,
            idle_since: None,
        }
    }

    /// The counters, shared with the pipeline (`Pipeline::set_merge_stats`).
    pub fn stats(&self) -> Arc<MergeStats> {
        self.stats.clone()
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

    /// `true` while the injector is stamping a record that is not in its channel yet (one per
    /// list reload).  The live sources never hold the consumer: a head is emitted as soon as
    /// it exists.
    fn injector_arming(&self) -> bool {
        let live = self.sources.len();
        match self.inject.as_ref() {
            Some(inj) if !self.closed[live] && self.heads[live].is_none() => inj.armed.load(Ordering::Acquire),
            _ => false,
        }
    }

    /// Every live source closed (the injector is not a live source).
    fn live_done(&self) -> bool {
        (0..self.sources.len()).all(|j| self.closed[j])
    }

    fn note_emitted(&mut self, mono: u64) {
        self.stats.emitted.fetch_add(1, Ordering::Relaxed);
        if mono < self.last_mono {
            self.stats.reordered.fetch_add(1, Ordering::Relaxed);
            self.stats.reorder_max_ns.fetch_max(self.last_mono - mono, Ordering::Relaxed);
        } else {
            self.last_mono = mono;
        }
    }

    /// One idle round under the policy: spin or yield inside `SPIN_FOR`, then yield or sleep.
    fn wait_round(&mut self) {
        let since = *self.idle_since.get_or_insert_with(Instant::now);
        let early = since.elapsed() < SPIN_FOR;
        match (self.idle, early) {
            (IdleWait::Spin, true) => std::hint::spin_loop(),
            (IdleWait::Spin, false) => std::thread::yield_now(),
            (IdleWait::Yield, true) => std::thread::yield_now(),
            (IdleWait::Yield, false) => std::thread::sleep(IDLE_SLEEP),
        }
    }
}

impl Source for MergedLive<'_> {
    fn id(&self) -> StreamId {
        StreamId::Ws
    }

    fn next(&mut self) -> Option<Record> {
        loop {
            // `armed` is read BEFORE the fill: a record the injector is stamping right now may
            // reach its channel between the fill and the check, and it is then a head already
            let arming = self.injector_arming();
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
                Some((i, mono)) if !arming => {
                    let rec = self.heads[i].take();
                    self.note_emitted(mono);
                    self.idle_since = None;
                    return rec;
                }
                Some(_) => {
                    self.stats.injector_waits.fetch_add(1, Ordering::Relaxed);
                    self.wait_round();
                }
                None => {
                    if self.live_done() {
                        return None;
                    }
                    self.wait_round();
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
    use std::collections::VecDeque;

    /// A scripted source that closes when drained.
    struct Canned(VecDeque<Record>);

    impl TryNextSource for Canned {
        fn try_next(&mut self) -> TryNext {
            match self.0.pop_front() {
                Some(r) => TryNext::Record(r),
                None => TryNext::Closed,
            }
        }
    }

    /// A scripted source that stays OPEN when drained (a silent feed, like the pre-confirmation
    /// one between triggers); the test pushes into it between calls and closes it at the end.
    #[derive(Clone)]
    struct Open {
        q: Arc<Mutex<VecDeque<Record>>>,
        closed: Arc<AtomicBool>,
    }

    impl Open {
        fn with(recs: Vec<Record>) -> Self {
            Self { q: Arc::new(Mutex::new(recs.into())), closed: Arc::new(AtomicBool::new(false)) }
        }
        fn push(&self, r: Record) {
            self.q.lock().unwrap().push_back(r);
        }
        fn close(&self) {
            self.closed.store(true, Ordering::Release);
        }
    }

    impl TryNextSource for Open {
        fn try_next(&mut self) -> TryNext {
            match self.q.lock().unwrap().pop_front() {
                Some(r) => TryNext::Record(r),
                None if self.closed.load(Ordering::Acquire) => TryNext::Closed,
                None => TryNext::Empty,
            }
        }
    }

    fn rec(mono: u64, slot: u64) -> Record {
        Record::new(kind::WS_TEXT, mono, mono, slot, Vec::new())
    }

    #[test]
    fn merged_live_emits_in_recv_mono_order() {
        // with both heads present the live consumer orders by `recv_mono_ns`, exactly as
        // `ReplaySource::pick` does: a round-robin consumer would emit 10, 15, 20, 25, … and the
        // replay of the same frames would emit 10, 12, 15, 18, … — the phase-2 replay diff fails
        // on that alone.  The same frames in the other source order give the same answer.
        for swap in [false, true] {
            let mut a = Canned(vec![rec(10, 1), rec(20, 3), rec(30, 5)].into());
            let mut b = Canned(vec![rec(12, 2), rec(25, 4), rec(31, 6)].into());
            let sources: Vec<&mut dyn TryNextSource> = if swap { vec![&mut b, &mut a] } else { vec![&mut a, &mut b] };
            let mut m = MergedLive::new(sources);
            let mut got = Vec::new();
            while let Some(r) = m.next() {
                got.push(r.recv_mono_ns);
            }
            assert_eq!(got, vec![10, 12, 20, 25, 30, 31]);
            let s = m.stats();
            assert_eq!(s.emitted.load(Ordering::Relaxed), 6);
            assert_eq!(s.reordered.load(Ordering::Relaxed), 0, "in-order emission is not a reorder");
        }
    }

    #[test]
    fn merged_live_emits_a_lone_head_without_waiting() {
        // step 3C: source A holds one record, B is open and silent (the pre-confirmation feed
        // between triggers), an injector is attached but not arming.  Before 2026-09-30 the head
        // waited MERGE_SETTLE (500 µs) for B to show one; now it is emitted at once.  The
        // minimum over 20 tries is what a loaded machine cannot inflate: it must sit far below
        // the old hold, under both idle policies.
        for idle in [IdleWait::Yield, IdleWait::Spin] {
            let mut best = Duration::MAX;
            for _ in 0..20 {
                let mut a = Open::with(vec![rec(10, 1)]);
                let mut b = Open::with(Vec::new());
                let (_inj, rx) = inject_channel();
                let sources: Vec<&mut dyn TryNextSource> = vec![&mut a, &mut b];
                let mut m = MergedLive::with_injector(sources, Some(rx), idle);
                let t0 = Instant::now();
                let r = m.next().expect("the lone head");
                best = best.min(t0.elapsed());
                assert_eq!(r.recv_mono_ns, 10);
                assert_eq!(m.stats().injector_waits.load(Ordering::Relaxed), 0, "an unarmed injector never holds a head");
            }
            assert!(best < Duration::from_micros(200), "{idle:?}: a lone head took {best:?} at best; the 500 µs hold is back");
        }
    }

    #[test]
    fn merged_live_counts_a_reordered_head() {
        // A's record (stamp 10) is emitted while B is silent; B then delivers a record stamped 5
        // (stamped earlier, pushed later).  It is emitted — never dropped or held — and counted
        // as a reorder with its gap, the tolerance the replay-clean criterion carries
        let a = Open::with(vec![rec(10, 1)]);
        let b = Open::with(Vec::new());
        let (mut a_src, mut b_src) = (a.clone(), b.clone());
        let sources: Vec<&mut dyn TryNextSource> = vec![&mut a_src, &mut b_src];
        let mut m = MergedLive::new(sources);
        assert_eq!(m.next().map(|r| r.recv_mono_ns), Some(10));
        b.push(rec(5, 1));
        assert_eq!(m.next().map(|r| r.recv_mono_ns), Some(5), "the late-pushed older record is still emitted");
        let s = m.stats();
        assert_eq!(s.reordered.load(Ordering::Relaxed), 1);
        assert_eq!(s.reorder_max_ns.load(Ordering::Relaxed), 5);
        // the newest stamp stays the reference: 20 is in order, a later 7 is another reorder
        a.push(rec(20, 2));
        assert_eq!(m.next().map(|r| r.recv_mono_ns), Some(20));
        b.push(rec(7, 2));
        assert_eq!(m.next().map(|r| r.recv_mono_ns), Some(7));
        assert_eq!(s.reordered.load(Ordering::Relaxed), 2);
        assert_eq!(s.reorder_max_ns.load(Ordering::Relaxed), 13, "20 − 7 is the worst gap now");
        a.close();
        b.close();
        assert!(m.next().is_none());
        assert_eq!(s.emitted.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn merged_live_waits_only_for_an_armed_injector() {
        // the one wait left: a list snapshot the reloader has ARMED (stamped, not yet pushed)
        // sorts before a frame stamped later, so the frame waits for it — and no longer.  The
        // reloader thread signals once it is inside `push_with` (armed and stamped), then holds
        // the push for 2 ms; the consumer's first record must be the snapshot.
        let (inj, rx) = inject_channel();
        let clock = LiveClock::new();
        let mut a = Open::with(vec![rec(u64::MAX - 1, 1)]);
        let sources: Vec<&mut dyn TryNextSource> = vec![&mut a];
        let mut m = MergedLive::with_injector(sources, Some(rx), IdleWait::Yield);
        let (armed_tx, armed_rx) = std::sync::mpsc::channel();
        let reloader = std::thread::spawn(move || {
            inj.push_with(&clock, |u, mono| {
                armed_tx.send(()).expect("the consumer is waiting");
                std::thread::sleep(Duration::from_millis(2));
                Record::new(kind::LIST, u, mono, 0, b"snapshot".to_vec())
            })
        });
        armed_rx.recv().expect("armed");
        let first = m.next().expect("a record");
        assert_eq!(first.kind, kind::LIST, "the frame waited for the armed snapshot");
        assert!(reloader.join().expect("reloader"), "the push succeeded");
        assert!(m.stats().injector_waits.load(Ordering::Relaxed) > 0, "the wait was for the injector");
        let second = m.next().expect("the frame");
        assert_eq!(second.kind, kind::WS_TEXT);
    }

    #[test]
    fn merged_live_injects_list_records_in_order() {
        let (inj, rx) = inject_channel();
        let clock = LiveClock::new();
        // the injected record is stamped with the run's clock, so it sorts with the frames
        assert!(inj.push_with(&clock, |u, m| Record::new(kind::LIST, u, m, 0, b"snapshot".to_vec())));
        let mut a = Canned(vec![rec(u64::MAX, 1)].into());
        let sources: Vec<&mut dyn TryNextSource> = vec![&mut a];
        let mut m = MergedLive::with_injector(sources, Some(rx), IdleWait::Yield);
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

    #[test]
    fn a_muted_address_leaves_the_subscription_and_a_reload_keeps_the_mute() {
        let (a, b, c) = (Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32]), Pubkey::new_from_array([3; 32]));
        let d = DynamicInclude::new(vec![a, b]);
        let v0 = d.version();
        assert!(d.mute(a));
        assert_ne!(d.version(), v0, "a mute ends the session");
        assert_eq!(d.addrs(), vec![b]);
        let v1 = d.version();
        assert!(!d.mute(a), "already muted: no second re-subscribe");
        assert!(!d.mute(c), "not in the list");
        assert!(!d.mute(b), "never the last address: an empty signerInclude is every signer");
        assert_eq!(d.version(), v1);
        d.set(vec![a, b, c]);
        assert_eq!(d.addrs(), vec![b, c], "the reloaded list keeps the mute");
        assert_eq!(d.muted(), vec![a]);
        assert!(d.unmute(&a));
        assert_eq!(d.addrs(), vec![a, b, c]);
        assert!(!d.unmute(&a));
        assert_eq!(d.muted_len(), 0);
    }

    // ---------------------------------------------------------------- review 2026-10-03 (A4, A7 / G2)

    /// Review A4 (the reviewer's test, `A_streams/tests/dynamic_include_same_list.rs`): the
    /// reloader calls `set` whenever the FILE's sha256 changed — `generated_at` and every score
    /// are in it, so every scorer round (900 s) — and a bumped version ends both trigger
    /// sessions: ~96 needless reconnects a day, each ≥ 1 s with no trigger tier.
    #[test]
    fn a_reload_with_the_same_addresses_does_not_end_the_session() {
        let (a, b) = (Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32]));
        let d = DynamicInclude::new(vec![a, b]);
        let v0 = d.version();
        // the scorer rewrote the file (new generated_at, new scores), the addresses are the same
        assert_eq!(d.set(vec![a, b]), ListUpdate::Same);
        assert_eq!(d.version(), v0, "an unchanged address list must not re-subscribe the trigger feeds");
        // a real change still does
        assert_eq!(d.set(vec![a]), ListUpdate::Changed);
        assert_ne!(d.version(), v0);
    }

    /// The same set in another order is the same subscription (the scorer orders by score).
    #[test]
    fn review_a4_a_reordered_list_is_the_same_subscription() {
        let (a, b, c) = (Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32]), Pubkey::new_from_array([3; 32]));
        let d = DynamicInclude::new(vec![a, b, c]);
        let v0 = d.version();
        assert_eq!(d.set(vec![c, a, b]), ListUpdate::Same);
        assert_eq!(d.version(), v0);
        assert_eq!(d.set(vec![a, b, b]), ListUpdate::Changed, "a lost address is a change, whatever the length");
        assert_eq!(d.addrs(), vec![a, b, b]);
    }

    /// Review A7 (the reviewer's test, `A_streams/tests/dynamic_include_empty_list.rs`): Helius
    /// reads an empty `signerInclude` / `accountInclude` as no constraint, and the scorer writes
    /// an empty list when nothing is active (right after a restart on an old state).  The mute
    /// already refused to empty the subscription; the list path did not.
    #[test]
    fn an_empty_reload_never_reaches_a_trigger_subscription() {
        let a = Pubkey::new_from_array([1; 32]);
        let d = DynamicInclude::new(vec![a]);
        let v0 = d.version();
        assert_eq!(d.set(Vec::new()), ListUpdate::RefusedEmpty);
        assert_eq!(d.addrs(), vec![a], "an empty list must keep the last non-empty subscription (or stop the feed), never subscribe to every signer");
        assert_eq!(d.version(), v0);
    }

    /// A reload whose every address is muted would subscribe to nothing as well: refused the same way.
    #[test]
    fn review_a7_a_reload_of_muted_addresses_only_keeps_the_last_list() {
        let (a, b) = (Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32]));
        let d = DynamicInclude::new(vec![a, b]);
        assert!(d.mute(a));
        let v1 = d.version();
        assert_eq!(d.set(vec![a]), ListUpdate::RefusedEmpty, "[a] minus the muted a is empty");
        assert_eq!(d.addrs(), vec![b]);
        assert_eq!(d.version(), v1);
        // a list with one address left after the mutes is taken
        assert_eq!(d.set(vec![a, Pubkey::new_from_array([3; 32])]), ListUpdate::Changed);
        assert_eq!(d.addrs(), vec![Pubkey::new_from_array([3; 32])]);
    }
}
