//! The live shred source: a UDP socket, one thread of its own, the deshredder, the follow-list
//! filter, and a bounded channel to the consumer (2026-10-03, DECISIONS 91).
//!
//! Nothing here can hold another feed up, and no other feed can hold this one: the thread reads
//! its socket, decodes on the spot, and hands a record over with `try_send` — a full channel
//! drops the record and counts it.  The consumer reads with `try_next` like every other source
//! (`merge::TryNextSource`).
//!
//! What crosses the channel is ONE record per transaction that (a) a listed address signed, or
//! names a listed creator in a pump `create`, and (b) can touch a required program — the same
//! two tests the pre-confirmation subscription asks Helius to apply (`signerInclude`,
//! `accountRequired`), made here on every transaction of every block.  That is about one in a
//! thousand; the other 999 never leave this thread.

use std::collections::{BTreeMap, HashSet};
use std::io;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use solana_pubkey::Pubkey;
use tokio::sync::mpsc;

use super::assemble::{DeshredCfg, DeshredStats, Deshredder, TxOut};
use super::leaders::LeaderSchedule;
use super::txscan::TxMeta;
use super::wire::ShredError;
use crate::envelope::TxView;
use crate::frame::{kind, ClockMark, Control, Record, Source};
use crate::list::{ListHandle, ListSnapshot, Role2};
use crate::streams::ws::{TryNext, WsStats};
use crate::streams::wsframe::ShredFrame;
use crate::streams::LiveClock;
use crate::types::StreamId;
use crate::wire::PUMP;

/// Datagrams read per system call.
const BATCH: usize = 64;
/// A shred is at most 1,228 bytes (1,232 with a repair nonce); the buffer has room to spare.
const DATAGRAM: usize = 1_500;
/// The socket's read timeout: how long a stop request or a due recovery can wait when the feed
/// is silent.
const READ_TIMEOUT: Duration = Duration::from_millis(5);
const MARK_EVERY: Duration = Duration::from_secs(1);

/// What the source needs.
#[derive(Debug, Clone)]
pub struct ShredSourceCfg {
    /// the address the Helius seat sends to (`IP:PORT` as entered in the dashboard)
    pub bind: SocketAddr,
    /// datagrams from any other source address are dropped before anything is read from them;
    /// empty = any (the leader signature check is the authentication either way)
    pub allowed_sources: Vec<IpAddr>,
    pub deshred: DeshredCfg,
    /// check the listed signer's own signature on a transaction before it is handed over
    pub verify_tx_signature: bool,
    /// a transaction is handed over only when it can touch one of these (empty = any)
    pub required_programs: Vec<Pubkey>,
    /// narrow the list like the pre-confirmation subscription does (`wallets_only`, `classes`)
    pub role: Option<Role2>,
    pub classes: Vec<String>,
    /// hand over EVERY transaction whose static keys name a required program, whoever signed it
    /// (`hft-bot feed-lead` only: the measurement compares feeds on a whole program's traffic)
    pub match_all: bool,
    /// pin the thread (−1 = no pinning)
    pub core: i32,
    pub rcvbuf_bytes: usize,
    /// never sleep in the kernel: poll the socket in a spin loop (an isolated core only)
    pub busy_spin: bool,
    pub channel_capacity: usize,
    /// no datagram for this long is reported once (a seat that is not active, a firewall)
    pub silence_warn: Duration,
    /// 2026-10-03 (DECISIONS 91(r)): a transaction whose static keys name one of these is dropped
    /// here — the programs the detector can never act on.  A program called at the top level is
    /// always a static key, so on a raw shred this test is exact.
    pub exclude: Vec<Pubkey>,
    /// the decision thread's mutes (`ingest::Pipeline::set_mute`): a muted lead's transactions are
    /// dropped here, as the two billed trigger feeds drop them at Helius
    pub muted: Option<Arc<crate::streams::merge::DynamicInclude>>,
}

/// What the filter said about one transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Forward,
    NotListed,
    /// a listed signer, but the transaction cannot touch a required program
    NoProgram,
    /// the listed signer's signature does not verify over the message
    BadSignature,
    /// a static key is an excluded program (`ShredSourceCfg::exclude`)
    Excluded,
    /// the listed lead is muted by the decision thread
    Muted,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FilterCounts {
    pub listed: u64,
    pub forwarded: u64,
    pub no_program: u64,
    pub bad_signature: u64,
    /// forwarded because a pump `create` names a listed creator the signer is not
    pub creator_launches: u64,
    pub excluded: u64,
    pub muted: u64,
}

/// The follow-list test, on a scanned transaction.  Tier 1's own rule (`detector`): a listed
/// SIGNER — an address behind a lookup table can never sign, so the static keys decide it
/// exactly — or a listed creator named by a top-level pump `create`.
pub struct TxFilter {
    required: Vec<[u8; 32]>,
    role: Option<Role2>,
    classes: Vec<String>,
    verify_signature: bool,
    /// the narrowed list's addresses, rebuilt when the snapshot changes
    addrs: HashSet<[u8; 32]>,
    has_creators: bool,
    built_from: usize,
    /// no list: every transaction that names a required program in its static keys
    match_all: bool,
    exclude: Vec<[u8; 32]>,
    /// the shared mutes and the copy this thread reads, refreshed when their version moves
    mutes: Option<Arc<crate::streams::merge::DynamicInclude>>,
    muted: HashSet<[u8; 32]>,
    mutes_version: u64,
    pub counts: FilterCounts,
}

impl TxFilter {
    pub fn new(required: &[Pubkey], role: Option<Role2>, classes: &[String], verify_signature: bool) -> Self {
        Self {
            required: required.iter().map(|k| k.to_bytes()).collect(),
            role,
            classes: classes.to_vec(),
            verify_signature,
            addrs: HashSet::new(),
            has_creators: false,
            built_from: 0,
            match_all: false,
            exclude: Vec::new(),
            mutes: None,
            muted: HashSet::new(),
            mutes_version: u64::MAX,
            counts: FilterCounts::default(),
        }
    }

    /// The programs to drop and the decision thread's mutes (DECISIONS 91(r)).
    pub fn with_exclusions(mut self, exclude: &[Pubkey], mutes: Option<Arc<crate::streams::merge::DynamicInclude>>) -> Self {
        self.exclude = exclude.iter().map(|k| k.to_bytes()).collect();
        self.mutes = mutes;
        self
    }

    /// Re-reads the mutes when the decision thread changed them (one atomic load otherwise).
    pub fn refresh_mutes(&mut self) {
        let Some(d) = self.mutes.as_ref() else { return };
        let v = d.version();
        if v != self.mutes_version {
            self.mutes_version = v;
            self.muted = d.muted().into_iter().map(|k| k.to_bytes()).collect();
        }
    }

    fn excluded(&self, tx: &[u8], m: &TxMeta) -> bool {
        !self.exclude.is_empty() && (0..m.n_keys).any(|i| m.key(tx, i).is_some_and(|k| self.exclude.contains(k)))
    }

    /// The measurement filter: every transaction whose static keys name one of `required`.
    pub fn any_signer(required: &[Pubkey]) -> Self {
        Self { match_all: true, ..Self::new(required, None, &[], false) }
    }

    /// Rebuilds the address set when `list` is not the snapshot it was built from.
    pub fn refresh(&mut self, list: &Arc<ListSnapshot>) {
        let id = Arc::as_ptr(list) as usize;
        if id == self.built_from {
            return;
        }
        self.built_from = id;
        self.addrs = list.addresses_filtered(self.role, &self.classes).into_iter().map(|k| k.to_bytes()).collect();
        self.has_creators = self.role != Some(Role2::Wallet) && list.entries.iter().any(|e| e.role == Role2::Creator && (self.classes.is_empty() || self.classes.contains(&e.class)));
    }

    fn touches_required(&self, tx: &[u8], m: &TxMeta) -> bool {
        // a v0 message with lookup tables may load the program from a table: the detector's
        // table cache decides that, not this thread
        self.required.is_empty() || m.has_lookups || (0..m.n_keys).any(|i| m.key(tx, i).is_some_and(|k| self.required.contains(k)))
    }

    fn signed_by(tx: &[u8], m: &TxMeta, i: usize) -> bool {
        let (Some(sig), Some(key), Some(msg)) = (m.signature_at(tx, i), m.key(tx, i), m.message(tx)) else { return false };
        let Ok(sig) = <[u8; 64]>::try_from(sig) else { return false };
        solana_signature::Signature::from(sig).verify(key, msg)
    }

    pub fn check(&mut self, list: &ListSnapshot, tx: &[u8], m: &TxMeta) -> Verdict {
        if m.n_sigs == 0 {
            return Verdict::NotListed;
        }
        if self.match_all {
            if !self.required.is_empty() && !(0..m.n_keys).any(|i| m.key(tx, i).is_some_and(|k| self.required.contains(k))) {
                return Verdict::NotListed;
            }
            self.counts.forwarded += 1;
            return Verdict::Forward;
        }
        let listed = (0..m.n_signers()).find(|i| m.key(tx, *i).is_some_and(|k| self.addrs.contains(k)));
        if let Some(i) = listed {
            self.counts.listed += 1;
            if m.key(tx, i).is_some_and(|k| self.muted.contains(k)) {
                self.counts.muted += 1;
                return Verdict::Muted;
            }
            if self.excluded(tx, m) {
                self.counts.excluded += 1;
                return Verdict::Excluded;
            }
            if !self.touches_required(tx, m) {
                self.counts.no_program += 1;
                return Verdict::NoProgram;
            }
            if self.verify_signature && !Self::signed_by(tx, m, i) {
                self.counts.bad_signature += 1;
                return Verdict::BadSignature;
            }
            self.counts.forwarded += 1;
            return Verdict::Forward;
        }
        // a launch keyed on a listed creator ARGUMENT whose signer is not listed (the detector's
        // `listed_creator_arg`): the creator sits in instruction data, so no account filter and
        // no signer filter can see it — only a reader of the whole block can
        if self.has_creators && (0..m.n_keys).any(|i| m.key(tx, i).is_some_and(|k| *k == PUMP.to_bytes())) {
            let Ok(view) = TxView::parse(tx) else { return Verdict::NotListed };
            let Some(creator) = crate::detector::tier2::listed_creator_arg(&view, list) else { return Verdict::NotListed };
            if !self.addrs.contains(&creator.to_bytes()) {
                return Verdict::NotListed;
            }
            self.counts.listed += 1;
            if self.muted.contains(&creator.to_bytes()) {
                self.counts.muted += 1;
                return Verdict::Muted;
            }
            if self.excluded(tx, m) {
                self.counts.excluded += 1;
                return Verdict::Excluded;
            }
            // the fee payer vouches for the transaction: its signature is the one checked
            if self.verify_signature && !Self::signed_by(tx, m, 0) {
                self.counts.bad_signature += 1;
                return Verdict::BadSignature;
            }
            self.counts.forwarded += 1;
            self.counts.creator_launches += 1;
            return Verdict::Forward;
        }
        Verdict::NotListed
    }
}

/// The source's numbers, written to `counters.json` (`shred`) and printed by the probe.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ShredReport {
    pub packets: u64,
    pub bytes: u64,
    /// datagrams from an address that is not in `allowed_sources`
    pub foreign_source: u64,
    pub data_shreds: u64,
    pub code_shreds: u64,
    /// refused before anything else, by reason
    pub bad: BTreeMap<&'static str, u64>,
    pub bad_proof: u64,
    pub version_mismatch: u64,
    pub old_slot: u64,
    pub duplicates: u64,
    pub no_leader: u64,
    pub sig_fail: u64,
    pub sets_verified: u64,
    pub root_mismatch: u64,
    pub kind_mismatch: u64,
    pub fec_sets: u64,
    pub sets_recovered: u64,
    pub shreds_recovered: u64,
    pub recover_failed: u64,
    pub slots: u64,
    pub slots_complete: u64,
    pub slots_evicted: u64,
    pub cursors_ahead: u64,
    /// erasure sets whose data shreds all arrived, by the time from the set's first shred to
    /// its last data shred: `"<=100us"`, …, `">100ms"` (`assemble::FILL_EDGES_US`)
    pub set_fill: BTreeMap<String, u64>,
    pub batches: u64,
    pub entries: u64,
    /// every transaction read out of the shreds
    pub txs: u64,
    pub markers: u64,
    /// zero-count batches with nothing (or only zeros) behind the count
    pub empty_batches: u64,
    pub parse_bad: u64,
    pub truncated: u64,
    pub trailing_bytes: u64,
    pub last_parse_error: Option<String>,
    /// transactions with a listed signer (or a listed creator argument)
    pub listed: u64,
    /// … handed to the consumer
    pub forwarded: u64,
    pub no_program: u64,
    pub bad_tx_signature: u64,
    pub creator_launches: u64,
    /// listed transactions dropped for an excluded program, and for a muted lead
    pub excluded: u64,
    pub muted: u64,
    /// records the consumer's channel refused
    pub channel_drops: u64,
    pub max_slot: u64,
    /// the leader window in hand: `[start, end)`
    pub leader_window: (u64, u64),
    pub leader_updates: u64,
    pub leader_failures: u64,
    /// the receive buffer the kernel granted
    pub rcvbuf_bytes: usize,
    /// datagrams the kernel dropped because that buffer was full (`SO_MEMINFO`)
    pub socket_drops: u64,
}

impl ShredReport {
    pub fn fill(&mut self, d: &DeshredStats, f: &FilterCounts) {
        self.packets = d.packets;
        self.data_shreds = d.data_shreds;
        self.code_shreds = d.code_shreds;
        self.bad = ShredError::ALL.iter().zip(d.bad.iter()).filter(|(_, n)| **n > 0).map(|(e, n)| (e.label(), *n)).collect();
        self.bad_proof = d.bad_proof;
        self.version_mismatch = d.version_mismatch;
        self.old_slot = d.old_slot;
        self.duplicates = d.duplicates;
        self.no_leader = d.no_leader;
        self.sig_fail = d.sig_fail;
        self.sets_verified = d.sets_verified;
        self.root_mismatch = d.root_mismatch;
        self.kind_mismatch = d.kind_mismatch;
        self.fec_sets = d.fec_sets;
        self.sets_recovered = d.sets_recovered;
        self.shreds_recovered = d.shreds_recovered;
        self.recover_failed = d.recover_failed;
        self.slots = d.slots;
        self.slots_complete = d.slots_complete;
        self.slots_evicted = d.slots_evicted;
        self.cursors_ahead = d.cursors_ahead;
        self.set_fill = d
            .fill_hist
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .map(|(i, n)| {
                let label = match super::assemble::FILL_EDGES_US.get(i) {
                    Some(us) if *us < 1_000 => format!("<={us}us"),
                    Some(us) => format!("<={}ms", us / 1_000),
                    None => ">100ms".to_string(),
                };
                (label, *n)
            })
            .collect();
        self.batches = d.parse.batches;
        self.entries = d.parse.entries;
        self.txs = d.parse.txs;
        self.markers = d.parse.markers;
        self.empty_batches = d.parse.empty;
        self.parse_bad = d.parse.bad;
        self.truncated = d.parse.truncated;
        self.trailing_bytes = d.parse.trailing_bytes;
        self.last_parse_error = d.parse.last_error.map(|e| format!("{e:?}"));
        self.listed = f.listed;
        self.forwarded = f.forwarded;
        self.no_program = f.no_program;
        self.bad_tx_signature = f.bad_signature;
        self.creator_launches = f.creator_launches;
        self.excluded = f.excluded;
        self.muted = f.muted;
        self.max_slot = d.max_slot;
    }
}

/// The UDP socket, bound and sized.  Separate from the thread so a bind failure is an error at
/// start, not a silent dead feed.
pub fn open_socket(bind: SocketAddr, rcvbuf_bytes: usize, busy_spin: bool) -> io::Result<(UdpSocket, usize)> {
    let sock = UdpSocket::bind(bind)?;
    let granted = sys::set_rcvbuf(&sock, rcvbuf_bytes);
    if busy_spin {
        sock.set_nonblocking(true)?;
    } else {
        sock.set_read_timeout(Some(READ_TIMEOUT))?;
    }
    Ok((sock, granted))
}

/// The live source.
pub struct LiveShredSource {
    rx: mpsc::Receiver<Record>,
    stop: Arc<AtomicBool>,
    pub stats: Arc<WsStats>,
    pub report: Arc<Mutex<ShredReport>>,
    pub local_addr: SocketAddr,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl LiveShredSource {
    /// Binds the socket and starts the thread.  `list` is the follow list the filter reads (the
    /// reloader swaps it); `leaders` is the window the signature check reads.
    pub fn spawn(cfg: ShredSourceCfg, list: Arc<ListHandle>, leaders: Arc<LeaderSchedule>, clock: LiveClock) -> io::Result<Self> {
        let (sock, granted) = open_socket(cfg.bind, cfg.rcvbuf_bytes, cfg.busy_spin)?;
        let local_addr = sock.local_addr()?;
        let (tx, rx) = mpsc::channel(cfg.channel_capacity.max(16));
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(WsStats::default());
        let report = Arc::new(Mutex::new(ShredReport { rcvbuf_bytes: granted, ..ShredReport::default() }));
        let worker = Worker { cfg, sock, list, leaders, clock, tx, stop: stop.clone(), stats: stats.clone(), report: report.clone(), granted };
        let thread = std::thread::Builder::new().name("shred-rx".into()).spawn(move || worker.run())?;
        Ok(Self { rx, stop, stats, report, local_addr, thread: Some(thread) })
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    pub fn try_next(&mut self) -> TryNext {
        match self.rx.try_recv() {
            Ok(r) => TryNext::Record(r),
            Err(mpsc::error::TryRecvError::Empty) => TryNext::Empty,
            Err(mpsc::error::TryRecvError::Disconnected) => TryNext::Closed,
        }
    }

    /// The numbers as of the thread's last one-second mark.
    pub fn report(&self) -> ShredReport {
        self.report.lock().map(|g| g.clone()).unwrap_or_else(|p| p.into_inner().clone())
    }

    /// Stops the thread and waits for it.
    pub fn join(&mut self) {
        self.stop();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Source for LiveShredSource {
    fn id(&self) -> StreamId {
        StreamId::Shred
    }

    fn next(&mut self) -> Option<Record> {
        self.rx.blocking_recv()
    }
}

impl crate::streams::merge::TryNextSource for LiveShredSource {
    fn try_next(&mut self) -> TryNext {
        LiveShredSource::try_next(self)
    }
}

struct Worker {
    cfg: ShredSourceCfg,
    sock: UdpSocket,
    list: Arc<ListHandle>,
    leaders: Arc<LeaderSchedule>,
    clock: LiveClock,
    tx: mpsc::Sender<Record>,
    stop: Arc<AtomicBool>,
    stats: Arc<WsStats>,
    report: Arc<Mutex<ShredReport>>,
    granted: usize,
}

impl Worker {
    fn control(&self, ev: Control) {
        let (u, m) = self.clock.stamp();
        if self.tx.try_send(Record::control(u, m, &ev)).is_err() {
            self.stats.control_drops.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn run(self) {
        if self.cfg.core >= 0 {
            match sys::pin_this_thread(self.cfg.core) {
                Ok(()) => tracing::info!(core = self.cfg.core, "shred receive thread pinned"),
                Err(e) => tracing::warn!(error = %e, "shred receive thread not pinned"),
            }
        }
        let mut d = Deshredder::new(self.cfg.deshred);
        let mut filter = if self.cfg.match_all {
            TxFilter::any_signer(&self.cfg.required_programs)
        } else {
            TxFilter::new(&self.cfg.required_programs, self.cfg.role, &self.cfg.classes, self.cfg.verify_tx_signature).with_exclusions(&self.cfg.exclude, self.cfg.muted.clone())
        };
        let mut rx = sys::Receiver::new(BATCH, DATAGRAM);
        self.control(Control::Connect { stream: StreamId::Shred, endpoint: format!("udp://{}", self.cfg.bind) });
        self.stats.connected.store(true, Ordering::Relaxed);
        self.stats.connections.fetch_add(1, Ordering::Relaxed);
        let mut last_mark = Instant::now();
        let mut last_packet = Instant::now();
        let mut warned = false;
        let (mut bytes, mut foreign, mut channel_drops) = (0u64, 0u64, 0u64);
        while !self.stop.load(Ordering::Relaxed) {
            let n = match rx.recv(&self.sock) {
                Ok(n) => n,
                Err(e) => {
                    if let Ok(mut g) = self.stats.last_error.lock() {
                        *g = format!("shred socket: {e}");
                    }
                    std::thread::sleep(Duration::from_millis(50));
                    0
                }
            };
            let (unix_ns, mono_ns) = self.clock.stamp();
            if n > 0 {
                last_packet = Instant::now();
                warned = false;
                let window = self.leaders.snapshot();
                let list = self.list.snapshot();
                filter.refresh(&list);
                filter.refresh_mutes();
                let leader_of = |slot: u64| window.leader_of(slot);
                let tx = &self.tx;
                let stats = &self.stats;
                let mut on_tx = |t: TxOut<'_>| {
                    if filter.check(&list, t.tx, t.meta) != Verdict::Forward {
                        return;
                    }
                    let payload = ShredFrame::encode(t.slot, t.index, 0, t.tx);
                    match tx.try_send(Record::new(kind::SHRED_TX, unix_ns, mono_ns, t.slot, payload)) {
                        Ok(()) => {
                            stats.frames.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(_) => {
                            channel_drops += 1;
                            stats.drops.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                };
                for i in 0..n {
                    let (pkt, from) = rx.packet(i);
                    if !self.cfg.allowed_sources.is_empty() && !from.is_some_and(|ip| self.cfg.allowed_sources.contains(&ip)) {
                        foreign += 1;
                        continue;
                    }
                    bytes += pkt.len() as u64;
                    d.push(pkt, mono_ns, &leader_of, &mut on_tx);
                }
                d.poll(mono_ns, &mut on_tx);
            } else if d.next_due().is_some_and(|due| due <= mono_ns) {
                // nothing arrived, and a set has waited out its recovery delay
                let list = self.list.snapshot();
                filter.refresh(&list);
                filter.refresh_mutes();
                let tx = &self.tx;
                let stats = &self.stats;
                d.poll(mono_ns, &mut |t: TxOut<'_>| {
                    if filter.check(&list, t.tx, t.meta) != Verdict::Forward {
                        return;
                    }
                    let payload = ShredFrame::encode(t.slot, t.index, 0, t.tx);
                    if tx.try_send(Record::new(kind::SHRED_TX, unix_ns, mono_ns, t.slot, payload)).is_ok() {
                        stats.frames.fetch_add(1, Ordering::Relaxed);
                    } else {
                        channel_drops += 1;
                        stats.drops.fetch_add(1, Ordering::Relaxed);
                    }
                });
            } else if self.cfg.busy_spin {
                std::hint::spin_loop();
            }
            if last_mark.elapsed() >= MARK_EVERY {
                last_mark = Instant::now();
                let silent = last_packet.elapsed();
                self.stats.bytes.store(bytes, Ordering::Relaxed);
                self.stats.silent_ms.store(silent.as_millis() as u64, Ordering::Relaxed);
                self.stats.highest_slot.store(d.stats.max_slot, Ordering::Relaxed);
                self.publish(&d.stats, &filter.counts, bytes, foreign, channel_drops);
                let payload = serde_json::to_vec(&ClockMark { stream: StreamId::Shred, slot: d.stats.max_slot, unix_ns, mono_ns, health: self.stats.health() }).unwrap_or_default();
                if self.tx.try_send(Record::new(kind::CLOCK, unix_ns, mono_ns, 0, payload)).is_err() {
                    self.stats.control_drops.fetch_add(1, Ordering::Relaxed);
                }
                if silent >= self.cfg.silence_warn && !warned {
                    warned = true;
                    tracing::warn!(silent_ms = silent.as_millis() as u64, bind = %self.cfg.bind, "no shreds are arriving");
                    self.control(Control::Silence { stream: StreamId::Shred, silent_ms: silent.as_millis() as u64, warn: true });
                }
                // the completed-slot list is the probe's; the live source only keeps it short
                d.take_completed();
            }
        }
        self.stats.connected.store(false, Ordering::Relaxed);
        self.publish(&d.stats, &filter.counts, bytes, foreign, channel_drops);
        self.control(Control::Close { stream: StreamId::Shred, reason: "stopped".into() });
    }

    /// The numbers, for `report()`: once a second and when the thread ends.
    fn publish(&self, d: &DeshredStats, f: &FilterCounts, bytes: u64, foreign: u64, channel_drops: u64) {
        let window = self.leaders.snapshot();
        if let Ok(mut g) = self.report.lock() {
            g.fill(d, f);
            g.bytes = bytes;
            g.foreign_source = foreign;
            g.channel_drops = channel_drops;
            g.leader_window = (window.start_slot, window.end_slot());
            g.leader_updates = self.leaders.updates.load(Ordering::Relaxed);
            g.leader_failures = self.leaders.failures.load(Ordering::Relaxed);
            g.rcvbuf_bytes = self.granted;
            g.socket_drops = sys::socket_drops(&self.sock);
        }
    }
}

/// The system calls: batch receive, the receive buffer, the drop counter, thread pinning.
pub mod sys {
    use std::io;
    use std::net::{IpAddr, UdpSocket};

    /// Up to `n` datagrams per call.
    pub struct Receiver {
        bufs: Vec<u8>,
        size: usize,
        lens: Vec<usize>,
        from: Vec<Option<IpAddr>>,
        #[cfg(target_os = "linux")]
        linux: linux::Mmsg,
    }

    impl Receiver {
        pub fn new(n: usize, size: usize) -> Self {
            let mut bufs = vec![0u8; n * size];
            #[cfg(target_os = "linux")]
            let linux = linux::Mmsg::new(&mut bufs, n, size);
            Self {
                bufs,
                size,
                lens: vec![0; n],
                from: vec![None; n],
                #[cfg(target_os = "linux")]
                linux,
            }
        }

        /// Reads what is waiting, up to the batch size.  `Ok(0)` on a timeout or an interrupt.
        #[cfg(target_os = "linux")]
        pub fn recv(&mut self, sock: &UdpSocket) -> io::Result<usize> {
            self.linux.recv(sock, &mut self.lens, &mut self.from)
        }

        #[cfg(not(target_os = "linux"))]
        pub fn recv(&mut self, sock: &UdpSocket) -> io::Result<usize> {
            match sock.recv_from(&mut self.bufs[..self.size]) {
                Ok((len, addr)) => {
                    self.lens[0] = len;
                    self.from[0] = Some(addr.ip());
                    Ok(1)
                }
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted) => Ok(0),
                Err(e) => Err(e),
            }
        }

        /// Datagram `i` of the last `recv` and the address it came from.
        pub fn packet(&self, i: usize) -> (&[u8], Option<IpAddr>) {
            let start = i * self.size;
            (&self.bufs[start..start + self.lens[i].min(self.size)], self.from[i])
        }
    }

    #[cfg(target_os = "linux")]
    mod linux {
        use std::io;
        use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};
        use std::os::unix::io::AsRawFd;

        /// `recvmmsg` state.  The headers point into the buffer `Receiver` owns and into the
        /// vectors here; none of them is resized after `new`, so the pointers stay valid for
        /// the life of the value.
        pub struct Mmsg {
            msgs: Vec<libc::mmsghdr>,
            _iovs: Vec<libc::iovec>,
            addrs: Vec<libc::sockaddr_storage>,
        }

        // the raw pointers are to heap memory this value (and its `Receiver`) owns
        unsafe impl Send for Mmsg {}

        impl Mmsg {
            pub fn new(bufs: &mut [u8], n: usize, size: usize) -> Self {
                let mut iovs: Vec<libc::iovec> = (0..n).map(|i| libc::iovec { iov_base: bufs[i * size..].as_mut_ptr().cast(), iov_len: size }).collect();
                let mut addrs: Vec<libc::sockaddr_storage> = vec![unsafe { std::mem::zeroed() }; n];
                let msgs = (0..n)
                    .map(|i| {
                        let mut h: libc::mmsghdr = unsafe { std::mem::zeroed() };
                        h.msg_hdr.msg_iov = &mut iovs[i];
                        h.msg_hdr.msg_iovlen = 1;
                        h.msg_hdr.msg_name = (&mut addrs[i] as *mut libc::sockaddr_storage).cast();
                        h.msg_hdr.msg_namelen = std::mem::size_of::<libc::sockaddr_storage>() as libc::socklen_t;
                        h
                    })
                    .collect();
                Self { msgs, _iovs: iovs, addrs }
            }

            pub fn recv(&mut self, sock: &UdpSocket, lens: &mut [usize], from: &mut [Option<IpAddr>]) -> io::Result<usize> {
                // the kernel writes the name length back: restore it before every call
                for h in self.msgs.iter_mut() {
                    h.msg_hdr.msg_namelen = std::mem::size_of::<libc::sockaddr_storage>() as libc::socklen_t;
                }
                // MSG_WAITFORONE: block (up to the socket's read timeout) for the first datagram,
                // then take whatever else is already queued without waiting
                let n = unsafe { libc::recvmmsg(sock.as_raw_fd(), self.msgs.as_mut_ptr(), self.msgs.len() as libc::c_uint, libc::MSG_WAITFORONE, std::ptr::null_mut()) };
                if n < 0 {
                    let e = io::Error::last_os_error();
                    return match e.kind() {
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted => Ok(0),
                        _ => Err(e),
                    };
                }
                let n = n as usize;
                for i in 0..n {
                    lens[i] = self.msgs[i].msg_len as usize;
                    from[i] = ip_of(&self.addrs[i]);
                }
                Ok(n)
            }
        }

        fn ip_of(a: &libc::sockaddr_storage) -> Option<IpAddr> {
            match a.ss_family as libc::c_int {
                libc::AF_INET => {
                    let v4: &libc::sockaddr_in = unsafe { &*(a as *const libc::sockaddr_storage).cast() };
                    Some(IpAddr::V4(Ipv4Addr::from(u32::from_be(v4.sin_addr.s_addr))))
                }
                libc::AF_INET6 => {
                    let v6: &libc::sockaddr_in6 = unsafe { &*(a as *const libc::sockaddr_storage).cast() };
                    let ip = Ipv6Addr::from(v6.sin6_addr.s6_addr);
                    // a v4 sender seen through a dual-stack socket compares as its v4 address
                    Some(ip.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(IpAddr::V6(ip)))
                }
                _ => None,
            }
        }
    }

    /// Asks for a receive buffer of `bytes` and returns what the kernel granted (it reports
    /// twice the usable size).  A grant below the request means `net.core.rmem_max` is lower:
    /// raise it (`deploy/VPS_RUNBOOK.md` §13), or bursts of a busy slot overflow the buffer.
    pub fn set_rcvbuf(sock: &UdpSocket, bytes: usize) -> usize {
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            let fd = sock.as_raw_fd();
            let want = bytes.min(i32::MAX as usize) as libc::c_int;
            let size = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
            unsafe {
                libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_RCVBUF, (&want as *const libc::c_int).cast(), size);
            }
            let mut got: libc::c_int = 0;
            let mut len = size;
            let rc = unsafe { libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_RCVBUF, (&mut got as *mut libc::c_int).cast(), &mut len) };
            if rc == 0 {
                return got.max(0) as usize;
            }
        }
        let _ = (sock, bytes);
        0
    }

    /// Datagrams the kernel dropped on this socket since it was opened (`SO_MEMINFO`,
    /// `SK_MEMINFO_DROPS`); 0 where the option does not exist.
    pub fn socket_drops(sock: &UdpSocket) -> u64 {
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::io::AsRawFd;
            // include/uapi/linux/sock_diag.h: SK_MEMINFO_VARS = 9, SK_MEMINFO_DROPS = 8
            const SO_MEMINFO: libc::c_int = 55;
            let mut info = [0u32; 9];
            let mut len = std::mem::size_of_val(&info) as libc::socklen_t;
            let rc = unsafe { libc::getsockopt(sock.as_raw_fd(), libc::SOL_SOCKET, SO_MEMINFO, info.as_mut_ptr().cast(), &mut len) };
            if rc == 0 && len as usize >= std::mem::size_of_val(&info) {
                return u64::from(info[8]);
            }
        }
        let _ = sock;
        0
    }

    /// `sched_setaffinity` for the calling thread.
    pub fn pin_this_thread(core: i32) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            let ncpu = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
            if core < 0 || ncpu <= 0 || i64::from(core) >= ncpu {
                return Err(format!("core {core} is not on this machine ({ncpu} online)"));
            }
            let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
            unsafe {
                libc::CPU_ZERO(&mut set);
                libc::CPU_SET(core as usize, &mut set);
            }
            if unsafe { libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set) } != 0 {
                return Err(format!("sched_setaffinity({core}) failed: {}", io::Error::last_os_error()));
            }
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(format!("pinning to core {core} is not supported on this platform"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::assemble::Verify;
    use super::super::encode::{make_batch_as, Layout, SlotParams};
    use super::super::entries::serialize_entries;
    use super::super::fec::reed_solomon;
    use super::super::leaders::LeaderWindow;
    use super::super::txscan::{scan_tx, Scan};
    use super::*;
    use crate::detector::tier2::CREATE_DISC;
    use crate::envelope::test_support::*;
    use solana_keypair::Keypair;
    use solana_message::compiled_instruction::CompiledInstruction;
    use solana_signer::Signer;
    use std::path::Path;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    fn list_of(rows: &[(Pubkey, &str, &str)]) -> Arc<ListSnapshot> {
        let rows: Vec<String> = rows.iter().enumerate().map(|(i, (a, role, class))| format!(r#"{{"rank":{i},"address":"{a}","role":"{role}","group":"g","class":"{class}","status":"active"}}"#)).collect();
        ListSnapshot::parse(format!(r#"{{"entries":[{}]}}"#, rows.join(",")), Path::new("x.json"), 0).expect("list")
    }

    fn meta(tx: &[u8]) -> TxMeta {
        match scan_tx(tx) {
            Scan::Tx(m) => m,
            other => panic!("{other:?}"),
        }
    }

    /// A pump `create` whose `creator` argument is `creator`, signed by `payer`.
    fn create_tx(payer: &Keypair, creator: &Pubkey) -> Vec<u8> {
        let mut data = CREATE_DISC.to_vec();
        for s in ["name", "SYM", "https://x"] {
            data.extend_from_slice(&(s.len() as u32).to_le_bytes());
            data.extend_from_slice(s.as_bytes());
        }
        data.extend_from_slice(creator.as_ref());
        wire(&legacy_tx(payer, &[], &[ix(PUMP, &[(pk(0x10), true, false), (payer.pubkey(), true, true)], data)]))
    }

    /// DECISIONS 91(r): the raw feed drops the programs the detector can never act on and the
    /// leads the decision thread muted, before a record reaches the decision thread.
    #[test]
    fn excluded_programs_and_muted_leads_are_dropped_in_the_receive_thread() {
        use crate::streams::merge::DynamicInclude;
        let (lead, other) = (kp(1), kp(2));
        let list = list_of(&[(lead.pubkey(), "wallet", "hot"), (other.pubkey(), "wallet", "hot")]);
        let bot_program = pk(0xB0);
        let mutes = Arc::new(DynamicInclude::new(vec![lead.pubkey(), other.pubkey()]));
        let mut f = TxFilter::new(&[PUMP], None, &[], true).with_exclusions(&[bot_program], Some(mutes.clone()));
        f.refresh(&list);
        f.refresh_mutes();
        let on_pump = |payer: &Keypair| wire(&legacy_tx(payer, &[], &[ix(PUMP, &[(pk(0x10), true, false), (payer.pubkey(), true, true)], vec![1, 2, 3])]));
        let direct = on_pump(&lead);
        assert_eq!(f.check(&list, &direct, &meta(&direct)), Verdict::Forward);
        // the same wallet through a bot program that names pump: dropped here
        let via_bot = wire(&legacy_tx(&lead, &[], &[ix(bot_program, &[(lead.pubkey(), true, true), (PUMP, false, false)], vec![2])]));
        assert_eq!(f.check(&list, &via_bot, &meta(&via_bot)), Verdict::Excluded);
        // muted by the decision thread: its transactions stop here; the other lead's do not
        assert!(mutes.mute(lead.pubkey()));
        f.refresh_mutes();
        assert_eq!(f.check(&list, &direct, &meta(&direct)), Verdict::Muted);
        let others = on_pump(&other);
        assert_eq!(f.check(&list, &others, &meta(&others)), Verdict::Forward);
        assert!(mutes.unmute(&lead.pubkey()));
        f.refresh_mutes();
        assert_eq!(f.check(&list, &direct, &meta(&direct)), Verdict::Forward);
        assert_eq!((f.counts.excluded, f.counts.muted, f.counts.forwarded), (1, 1, 3));
    }

    #[test]
    fn the_filter_is_tier_ones_test_a_listed_signer_or_a_listed_creator_argument() {
        let (lead, other, creator_kp) = (kp(1), kp(2), kp(3));
        let creator = creator_kp.pubkey();
        let list = list_of(&[(lead.pubkey(), "wallet", "hot"), (creator, "creator", "good")]);
        let mut f = TxFilter::new(&[PUMP], None, &[], true);
        f.refresh(&list);
        let on_pump = |payer: &Keypair| wire(&legacy_tx(payer, &[], &[ix(PUMP, &[(pk(0x10), true, false), (payer.pubkey(), true, true)], vec![1, 2, 3])]));
        // a listed signer on pump: handed over
        let tx = on_pump(&lead);
        assert_eq!(f.check(&list, &tx, &meta(&tx)), Verdict::Forward);
        // the same wallet on another program: dropped here, as `accountRequired: [pump]` drops it there
        let tx = wire(&legacy_tx(&lead, &[], &[ix(pk(0x77), &[(lead.pubkey(), true, true)], vec![9])]));
        assert_eq!(f.check(&list, &tx, &meta(&tx)), Verdict::NoProgram);
        // … unless the message cites a lookup table: pump may be behind it, the detector decides
        let tx = wire(&v0_tx_with_lookup(&lead, vec![pk(0x77)], pk(0x66), 1, 1, vec![CompiledInstruction { program_id_index: 1, accounts: vec![0, 2], data: vec![1] }]));
        assert_eq!(f.check(&list, &tx, &meta(&tx)), Verdict::Forward);
        // a stranger on pump, and a listed address that is only an ACCOUNT of a stranger's trade
        let tx = on_pump(&other);
        assert_eq!(f.check(&list, &tx, &meta(&tx)), Verdict::NotListed);
        let tx = wire(&legacy_tx(&other, &[], &[ix(PUMP, &[(lead.pubkey(), true, false), (other.pubkey(), true, true)], vec![1])]));
        assert_eq!(f.check(&list, &tx, &meta(&tx)), Verdict::NotListed, "referenced is not signed");
        // a listed signer as the SECOND signer counts (tier 1: every listed signer, in order)
        let tx = wire(&legacy_tx(&other, &[&lead], &[ix(PUMP, &[(lead.pubkey(), true, true), (other.pubkey(), true, true)], vec![1])]));
        assert_eq!(f.check(&list, &tx, &meta(&tx)), Verdict::Forward);
        // a v1 transaction by the listed wallet
        let tx = wire(&v1_tx(&lead, &[], &[ix(PUMP, &[(pk(0x10), true, false), (lead.pubkey(), true, true)], vec![5; 40])]));
        assert_eq!(f.check(&list, &tx, &meta(&tx)), Verdict::Forward);
        // a transaction that CLAIMS the listed wallet signed it: the signature bytes are not its
        let mut forged = on_pump(&lead);
        forged[10] ^= 0x55;
        assert_eq!(f.check(&list, &forged, &meta(&forged)), Verdict::BadSignature);
        // a launch by a stranger that names the listed creator in its arguments
        let tx = create_tx(&other, &creator);
        assert_eq!(f.check(&list, &tx, &meta(&tx)), Verdict::Forward);
        // … and one that names nobody listed
        let tx = create_tx(&other, &pk(0x99));
        assert_eq!(f.check(&list, &tx, &meta(&tx)), Verdict::NotListed);
        assert_eq!(f.counts, FilterCounts { listed: 7, forwarded: 5, no_program: 1, bad_signature: 1, creator_launches: 1, excluded: 0, muted: 0 });

        // wallets only: the creator's own launch and the launch that names it are both out
        let mut w = TxFilter::new(&[PUMP], Some(Role2::Wallet), &[], true);
        w.refresh(&list);
        let tx = create_tx(&other, &creator);
        assert_eq!(w.check(&list, &tx, &meta(&tx)), Verdict::NotListed);
        let tx = on_pump(&creator_kp);
        assert_eq!(w.check(&list, &tx, &meta(&tx)), Verdict::NotListed);
        let tx = on_pump(&lead);
        assert_eq!(w.check(&list, &tx, &meta(&tx)), Verdict::Forward);
        // one class only
        let mut c = TxFilter::new(&[PUMP], None, &["good".to_string()], false);
        c.refresh(&list);
        let tx = on_pump(&lead);
        assert_eq!(c.check(&list, &tx, &meta(&tx)), Verdict::NotListed, "the hot wallet is not in the class asked for");
        let tx = on_pump(&creator_kp);
        assert_eq!(c.check(&list, &tx, &meta(&tx)), Verdict::Forward);
        // no program requirement: every listed-signer transaction passes
        let mut any = TxFilter::new(&[], None, &[], true);
        any.refresh(&list);
        let tx = wire(&legacy_tx(&lead, &[], &[ix(pk(0x77), &[(lead.pubkey(), true, true)], vec![9])]));
        assert_eq!(any.check(&list, &tx, &meta(&tx)), Verdict::Forward);
        // the measurement filter: any signer, the program in the static keys, no list at all
        let mut all = TxFilter::any_signer(&[PUMP]);
        all.refresh(&list);
        let tx = on_pump(&other);
        assert_eq!(all.check(&list, &tx, &meta(&tx)), Verdict::Forward);
        let tx = wire(&legacy_tx(&lead, &[], &[ix(pk(0x77), &[(lead.pubkey(), true, true)], vec![9])]));
        assert_eq!(all.check(&list, &tx, &meta(&tx)), Verdict::NotListed, "not a pump transaction");
        // a new list snapshot replaces the address set
        let list2 = list_of(&[(other.pubkey(), "wallet", "hot")]);
        f.refresh(&list2);
        let tx = on_pump(&lead);
        assert_eq!(f.check(&list2, &tx, &meta(&tx)), Verdict::NotListed);
        let tx = on_pump(&other);
        assert_eq!(f.check(&list2, &tx, &meta(&tx)), Verdict::Forward);
    }

    /// The whole source over a real UDP socket on the loopback: shreds in, one record per listed
    /// pump transaction out, in block order, with the slot, the block index and the wire bytes.
    #[test]
    fn shreds_sent_to_the_socket_come_out_as_records_of_listed_transactions_only() {
        let (lead, other) = (kp(11), kp(12));
        let list = list_of(&[(lead.pubkey(), "wallet", "hot")]);
        // a block: strangers' transactions with the lead's three pump transactions among them
        let stranger = |i: u8| wire(&legacy_tx(&other, &[], &[ix(PUMP, &[(pk(0x10), true, false), (other.pubkey(), true, true)], vec![i; 200])]));
        let leads: Vec<Vec<u8>> = (0..3u8).map(|i| wire(&v1_tx(&lead, &[], &[ix(PUMP, &[(pk(0x10), true, false), (lead.pubkey(), true, true)], vec![i; 300])]))).collect();
        let mut txs: Vec<Vec<u8>> = Vec::new();
        let mut lead_positions = Vec::new();
        for i in 0..60u8 {
            if i % 20 == 7 {
                lead_positions.push(txs.len() as u32);
                txs.push(leads[(i / 20) as usize].clone());
            }
            txs.push(stranger(i));
        }
        let leader = Keypair::new_from_array([77; 32]);
        let slot = 452_914_400u64;
        let p = SlotParams { slot, parent_slot: slot - 1, shred_version: 50_093, reference_tick: 0 };
        let data = serialize_entries(&[(1, [1; 32], txs[..30].to_vec()), (1, [2; 32], txs[30..].to_vec())]);
        let batch = make_batch_as(Layout::Agave43, &leader, &reed_solomon(), &p, [0; 32], &data, true, 0);

        let leaders = Arc::new(LeaderSchedule::with(LeaderWindow { start_slot: slot - 2, leaders: vec![leader.pubkey().to_bytes(); 8] }));
        let cfg = ShredSourceCfg {
            bind: "127.0.0.1:0".parse().unwrap(),
            allowed_sources: vec!["127.0.0.1".parse().unwrap()],
            deshred: DeshredCfg { verify: Verify::Leader, max_slots: 8, shred_version: 50_093, recover_after_ns: 0 },
            verify_tx_signature: true,
            required_programs: vec![PUMP],
            role: None,
            classes: Vec::new(),
            match_all: false,
            core: -1,
            rcvbuf_bytes: 4 << 20,
            busy_spin: false,
            channel_capacity: 1024,
            silence_warn: Duration::from_secs(60),
            exclude: Vec::new(),
            muted: None,
        };
        let mut src = LiveShredSource::spawn(cfg, Arc::new(ListHandle::new(list)), leaders, LiveClock::new()).expect("bind");
        let to = src.local_addr;
        let sender = UdpSocket::bind("127.0.0.1:0").expect("sender");
        // the coding shreds first and one data shred never: the set is rebuilt, nothing is lost
        let (code, data_shreds): (Vec<&Vec<u8>>, Vec<&Vec<u8>>) = batch.shreds.iter().partition(|s| s.len() == super::super::wire::CODE_PAYLOAD);
        for s in code.iter().chain(data_shreds.iter().skip(1)) {
            sender.send_to(s, to).expect("send");
            sender.send_to(s, to).expect("send twice");
        }
        sender.send_to(&[0u8; 40], to).expect("a runt");
        let mut got: Vec<Record> = Vec::new();
        let mut controls = 0;
        let deadline = Instant::now() + Duration::from_secs(20);
        while got.len() < 3 && Instant::now() < deadline {
            match src.try_next() {
                TryNext::Record(r) if r.kind == kind::SHRED_TX => got.push(r),
                TryNext::Record(_) => controls += 1,
                TryNext::Empty => std::thread::sleep(Duration::from_millis(2)),
                TryNext::Closed => break,
            }
        }
        assert_eq!(got.len(), 3, "the lead's three transactions and nothing else");
        assert!(controls >= 1, "the connect record");
        for (i, r) in got.iter().enumerate() {
            let f = ShredFrame::parse(&r.payload).expect("frame");
            assert_eq!(r.slot_hint, slot);
            assert_eq!(f.slot, slot);
            assert_eq!(f.tx, &leads[i][..], "the wire bytes, in block order");
            assert_eq!(f.tx_index, u64::from(lead_positions[i]), "the transaction's index in its block");
            assert_eq!(r.stream(), StreamId::Shred);
            assert!(r.recv_unix_ns > 0 && r.recv_mono_ns > 0);
        }
        // the runt was sent last: wait for the once-a-second report that has read it
        while Instant::now() < deadline && !src.report().bad.contains_key("short") {
            std::thread::sleep(Duration::from_millis(20));
        }
        src.join();
        let rep = src.report();
        assert_eq!(rep.forwarded, 3);
        assert_eq!(rep.listed, 3);
        assert_eq!(rep.txs, txs.len() as u64, "every transaction of the block was read");
        assert_eq!(rep.slots_complete, 1);
        assert!(rep.sets_recovered >= 1, "the missing data shred came out of the coding shreds");
        assert_eq!((rep.recover_failed, rep.parse_bad, rep.sig_fail, rep.root_mismatch, rep.channel_drops), (0, 0, 0, 0, 0));
        assert!(rep.duplicates >= 60, "every datagram was sent twice: {}", rep.duplicates);
        assert_eq!(rep.bad.get("short"), Some(&1), "the runt was counted");
        assert!(rep.rcvbuf_bytes > 0);
        assert_eq!(rep.leader_window, (slot - 2, slot + 6));
        // the source's JSON goes into counters.json
        assert!(serde_json::to_string(&rep).expect("json").contains("\"forwarded\":3"));
    }

    #[test]
    fn a_datagram_from_an_address_that_is_not_allowed_is_not_read() {
        let leader = Keypair::new_from_array([78; 32]);
        let slot = 9u64;
        let p = SlotParams { slot, parent_slot: slot - 1, shred_version: 1, reference_tick: 0 };
        let lead = kp(21);
        let tx = wire(&legacy_tx(&lead, &[], &[ix(PUMP, &[(lead.pubkey(), true, true)], vec![1])]));
        let batch = make_batch_as(Layout::Agave44, &leader, &reed_solomon(), &p, [0; 32], &serialize_entries(&[(1, [1; 32], vec![tx])]), true, 0);
        let cfg = ShredSourceCfg {
            bind: "127.0.0.1:0".parse().unwrap(),
            // the loopback sender is not this address
            allowed_sources: vec!["10.255.255.1".parse().unwrap()],
            deshred: DeshredCfg { verify: Verify::Off, max_slots: 4, shred_version: 0, recover_after_ns: 0 },
            verify_tx_signature: true,
            required_programs: vec![],
            role: None,
            classes: Vec::new(),
            match_all: false,
            core: -1,
            rcvbuf_bytes: 1 << 20,
            busy_spin: true,
            channel_capacity: 64,
            silence_warn: Duration::from_secs(60),
            exclude: Vec::new(),
            muted: None,
        };
        let list = list_of(&[(lead.pubkey(), "wallet", "hot")]);
        let mut src = LiveShredSource::spawn(cfg, Arc::new(ListHandle::new(list)), Arc::new(LeaderSchedule::new()), LiveClock::new()).expect("bind");
        let sender = UdpSocket::bind("127.0.0.1:0").expect("sender");
        for s in &batch.shreds {
            sender.send_to(s, src.local_addr).expect("send");
        }
        // the thread publishes its numbers once a second: wait for the one that counts them all
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline && src.report().foreign_source < batch.shreds.len() as u64 {
            std::thread::sleep(Duration::from_millis(20));
            while let TryNext::Record(r) = src.try_next() {
                assert_ne!(r.kind, kind::SHRED_TX, "nothing of a foreign datagram reaches the consumer");
            }
        }
        src.join();
        let rep = src.report();
        assert_eq!(rep.foreign_source, batch.shreds.len() as u64, "every datagram was refused at the door");
        assert_eq!((rep.packets, rep.forwarded, rep.slots), (0, 0, 0));
    }
}
