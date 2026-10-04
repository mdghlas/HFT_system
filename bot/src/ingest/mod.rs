//! The step-2 pipeline [design; SPEC §1 names no file for it]: `Source` → recorder (live) →
//! envelope → detector → `triggers_<stamp>.jsonl` + `counters.json`.  One consumer thread; the
//! same code runs live (`hft-bot record`) and from files (`hft-bot replay`).
//!
//! Determinism (SPEC §3.6): every value on a log line comes from the record (its clocks, its
//! slot, its bytes) or from the list snapshot the records carry (kind 6) — never from the OS
//! clock — so a fast replay and a paced replay write byte-identical logs.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use solana_pubkey::Pubkey;

use crate::clock::SlotClock;
use crate::detector::{cross_check, CrossCheck, Detector, DiscardReason, FrameCtx, Outcome, Terminal};
use crate::envelope::TxView;
use crate::frame::{kind, Control, ListSnapshotRecord, Record, Source};
use crate::list::{ListHandle, ListSnapshot, Role2};
use crate::runtime::Runtime;
use crate::streams::recorder::RecorderHandle;
use crate::streams::wsframe::{PreconfFrame, PreprocFrame, ShredFrame, WsNotification, WsText};
use crate::outcome::{ActWithoutOutcome, OutcomeCell};
use crate::types::{EnvelopeKind, Lane, Side, StreamId};
use crate::wire::events::Event;

pub mod lines;
pub use lines::*;
mod outcome;
pub use outcome::{CONFIRM_SLOTS, UNCONFIRMED_CAP};
use outcome::{Pending, Unconfirmed, Waiting};

/// The pipeline.
pub struct Pipeline {
    pub list: ListHandle,
    pub detector: Detector,
    pub clock: SlotClock,
    pub counters: Counters,
    /// `triggers_<stamp>.jsonl` is written by this writer thread, never by the consumer
    /// (decision) thread — step 3D, `writer.rs` (`LogId::Triggers`)
    writer: crate::writer::Writer,
    pub log_path: PathBuf,
    seq: u64,
    /// one recorder per live stream, indexed by `StreamId::index`; empty on replay
    recorders: Vec<Option<RecorderHandle>>,
    list_path: PathBuf,
    status_every_ns: u64,
    next_status_ns: u64,
    /// `ops.book_checkpoint_interval_s` (§7.6) and `ops.orphan_sweep_interval_s` (§7.5): their
    /// OWN cadences — they were the status interval, so a configured 10 s checkpoint silently
    /// ran at 60 s and `config_effective.json` recorded a value that was not in force
    checkpoint_every_ns: u64,
    next_checkpoint_ns: u64,
    sweep_every_ns: u64,
    next_sweep_ns: u64,
    /// the live sources' stats, for the status line's per-stream silence and last error (§9.2)
    stream_stats: Vec<(StreamId, Arc<crate::streams::ws::WsStats>)>,
    /// the live merge's counters (`streams::merge::MergeStats`), copied into `counters` at every
    /// status tick and at the end; `None` on replay
    merge_stats: Option<Arc<crate::streams::merge::MergeStats>>,
    /// the last transport error already put on the socket as `Event::Error` (§9.1)
    last_error_sent: String,
    /// step 3: the decision engine, the book and the exit loops.  `None` = step 2's
    /// detector-only pipeline (the `record`/`replay` smoke paths and the unit tests).
    pub runtime: Option<Runtime>,
    /// 2026-09-22 (pre-flight audit): one trigger arrives on up to three feeds (pre-confirmation,
    /// WebSocket, LaserStream).  `seen_triggers` makes the DECISION happen once per signature —
    /// on the copy consumed first, whichever feed brought it (step 3C, 2026-09-30) — and remembers
    /// which feed and when, so the later copy's row says how far behind it was; `seen_events`
    /// applies a transaction's pump events to the curve cache and the book once, from the first
    /// feed that carries events (the pre-confirmation carries none).
    seen_triggers: SigMap<Sighting>,
    seen_events: SigRing,
    /// 2026-10-03: triggers decided on a TRIGGER feed (pre-confirmation, shreds) that the
    /// backbone has not shown yet, oldest first.  The backbone carries successful transactions
    /// only, so one it never shows failed or sat in a block that did not stay — the measure of
    /// what acting on a sighting without an outcome costs (`counters.triggers_unconfirmed`).
    unconfirmed: std::collections::VecDeque<Unconfirmed>,
    unconfirmed_sigs: std::collections::HashMap<[u8; 64], Pending>,
    /// Review A1 (2026-10-03): per Padre intent `(fee payer, nonce)`, the signature of its ONE
    /// transaction that waits in `unconfirmed_sigs`.  Padre multicasts 2–3 transactions per
    /// intent: the others are `duplicate` rows, the first copy with an outcome — whichever
    /// transaction it is — decides, and the backbone's copy of any of them confirms the intent.
    /// Bounded by the confirmation window: an entry leaves with its signature.
    padre_waiting: std::collections::HashMap<(Pubkey, u16), [u8; 64]>,
    /// The outcome rule (2026-10-03, DECISIONS 91(m)): whether a copy with no outcome — read from
    /// a shred, or a BAM pre-confirmation; it may have failed — may decide, per source and lane
    /// (`streams.act_without_outcome`, `outcome::ActWithoutOutcome`); per lead, the triggers acted
    /// on that way and not yet confirmed by the backbone; and per lead, the backbone slot until
    /// which its triggers without an outcome are held after one that never confirmed.
    rule: ActWithoutOutcome,
    suspend_slots: u64,
    lead_pending: std::collections::HashMap<Pubkey, u32>,
    lead_suspended_until: std::collections::HashMap<Pubkey, u64>,
    /// The mute (DECISIONS 91(o), made a RATE in 91(s)): per lead, the backbone slots at which its
    /// trigger-feed sightings turned out never to land, inside the last `mute_window` slots; the
    /// leads muted and until which backbone slot; the subscriptions to mute them on (empty on
    /// replay — the rows are written either way, from records alone).
    mute_after: u32,
    mute_window: u64,
    lead_failed_run: std::collections::HashMap<Pubkey, std::collections::VecDeque<u64>>,
    muted_until: std::collections::HashMap<Pubkey, u64>,
    trigger_feeds: Vec<Arc<crate::streams::merge::DynamicInclude>>,
    /// the shred source's own numbers (`streams::shred::ShredReport`), copied into
    /// `counters.shred` at every status tick and at the end; `None` on replay
    shred_report: Option<Arc<std::sync::Mutex<crate::streams::shred::ShredReport>>>,
    started_unix_ns: u64,
    /// the credit meter, so the minute line reports what the run is spending (§3.5, §9.2)
    pub meter: Option<Arc<crate::streams::rpc::CreditMeter>>,
    credit_budget: u64,
    /// the meter's lifetime total when this run started: the rate on the status line is THIS
    /// run's spend over THIS run's uptime, not a lifetime total over an uptime
    credits_at_start: f64,
    /// the drift alarm and its decode kit (DECISIONS 49(a))
    pub drift: crate::drift::DriftWatch,
}

impl Pipeline {
    /// `out_dir/triggers_<stamp>.jsonl` is created.  Live recorders are attached with
    /// `set_recorder` (every record is pushed to its stream's recorder before it is processed).
    pub fn new(out_dir: &Path, stamp: &str, list: ListHandle) -> std::io::Result<Self> {
        std::fs::create_dir_all(out_dir)?;
        let log_path = out_dir.join(format!("triggers_{stamp}.jsonl"));
        let writer = crate::writer::Writer::start();
        writer.attach_log(crate::writer::LogId::Triggers, &log_path)?;
        let list_path = list.snapshot().path.clone();
        Ok(Self {
            list,
            detector: Detector::new(),
            clock: SlotClock::new(),
            counters: Counters::default(),
            writer,
            log_path,
            seq: 0,
            recorders: vec![None; StreamId::ALL.len()],
            list_path,
            status_every_ns: 60_000_000_000,
            next_status_ns: 0,
            checkpoint_every_ns: 60_000_000_000,
            next_checkpoint_ns: 0,
            sweep_every_ns: 60_000_000_000,
            next_sweep_ns: 0,
            stream_stats: Vec::new(),
            merge_stats: None,
            last_error_sent: String::new(),
            runtime: None,
            seen_triggers: SigMap::new(SIG_RING_CAP),
            seen_events: SigRing::new(SIG_RING_CAP),
            unconfirmed: std::collections::VecDeque::new(),
            unconfirmed_sigs: std::collections::HashMap::new(),
            padre_waiting: std::collections::HashMap::new(),
            rule: ActWithoutOutcome::default(),
            suspend_slots: 2_250,
            lead_pending: std::collections::HashMap::new(),
            lead_suspended_until: std::collections::HashMap::new(),
            mute_after: 0,
            mute_window: 225,
            lead_failed_run: std::collections::HashMap::new(),
            muted_until: std::collections::HashMap::new(),
            trigger_feeds: Vec::new(),
            shred_report: None,
            started_unix_ns: 0,
            meter: None,
            credit_budget: 0,
            credits_at_start: 0.0,
            drift: crate::drift::DriftWatch::new(crate::drift::DriftCfg::default(), &out_dir.join("decode_kits")),
        })
    }

    /// The ALT cache's settings (DECISIONS 46) and the drift alarm's (49(a)).  Both are optional:
    /// without them the cache runs enabled-but-empty (every ALT transaction discarded under
    /// `alt_unknown_table` until the fetcher fills it) and the alarm runs on its default
    /// baselines.
    pub fn set_alt(&mut self, cfg: &crate::config::AltCfg) -> std::io::Result<usize> {
        self.detector.alt.enabled = cfg.enabled;
        match &cfg.seed_path {
            Some(p) => self.detector.alt.load_seed(p),
            None => Ok(0),
        }
    }

    pub fn set_drift(&mut self, cfg: crate::drift::DriftCfg, out_dir: &Path) {
        self.drift = crate::drift::DriftWatch::new(cfg, &out_dir.join("decode_kits"));
    }

    /// Attaches the step-3 runtime (engine, book, exit loops).  Without it the pipeline is
    /// step 2's detector only.
    pub fn set_runtime(&mut self, rt: Runtime) {
        self.runtime = Some(rt);
    }

    /// The credit meter the status line reports (`streams.credit_budget` is its lifetime stop).
    pub fn set_meter(&mut self, meter: Arc<crate::streams::rpc::CreditMeter>, budget: u64) {
        self.credits_at_start = meter.lifetime_total();
        self.meter = Some(meter);
        self.credit_budget = budget;
    }

    /// The status interval in seconds (`ops.status_interval_s`).
    pub fn set_status_interval_s(&mut self, s: u64) {
        self.status_every_ns = s.max(1) * 1_000_000_000;
    }

    /// `ops.book_checkpoint_interval_s` (§7.6) and `ops.orphan_sweep_interval_s` (§7.5).
    pub fn set_ops_intervals_s(&mut self, checkpoint_s: u64, sweep_s: u64) {
        self.checkpoint_every_ns = checkpoint_s.max(1) * 1_000_000_000;
        self.sweep_every_ns = sweep_s.max(1) * 1_000_000_000;
    }

    /// One live stream's stats, for the status line's silence clock and last error (§9.2).
    pub fn set_stream_stats(&mut self, stream: StreamId, stats: Arc<crate::streams::ws::WsStats>) {
        self.stream_stats.push((stream, stats));
    }

    pub fn set_recorder(&mut self, stream: StreamId, handle: RecorderHandle) {
        self.recorders[stream.index()] = Some(handle);
    }

    /// The live merge's counters (`MergedLive::stats`), read into `counters` (§9.2, SPEC §11).
    pub fn set_merge_stats(&mut self, stats: Arc<crate::streams::merge::MergeStats>) {
        self.merge_stats = Some(stats);
    }

    /// The shred source's report (`LiveShredSource::report`), written to `counters.json`.
    /// The outcome rule's two settings (`streams.act_without_outcome` — the old bool, or the
    /// cells by name — and `streams.unconfirmed_suspend_slots`).  Without this call no copy
    /// without an outcome ever decides.
    pub fn set_outcome_rule(&mut self, act_without_outcome: impl Into<ActWithoutOutcome>, suspend_slots: u64) {
        self.rule = act_without_outcome.into();
        self.suspend_slots = suspend_slots.max(1);
    }

    /// The mute (`streams.mute_after_unconfirmed` within `streams.mute_window_slots`, 0 = never)
    /// and the live subscriptions it acts on (the trigger feeds' lists; none on replay).
    pub fn set_mute(&mut self, after: u32, window_slots: u64, feeds: Vec<Arc<crate::streams::merge::DynamicInclude>>) {
        self.mute_after = after;
        self.mute_window = window_slots.max(1);
        self.trigger_feeds = feeds;
    }

    pub fn set_shred_report(&mut self, report: Arc<std::sync::Mutex<crate::streams::shred::ShredReport>>) {
        self.shred_report = Some(report);
    }

    fn sync_shred(&mut self) {
        if let Some(r) = self.shred_report.as_ref() {
            self.counters.shred = Some(r.lock().map(|g| g.clone()).unwrap_or_else(|p| p.into_inner().clone()));
        }
    }

    fn sync_merge_stats(&mut self) {
        if let Some(m) = self.merge_stats.as_ref() {
            self.counters.merge_reordered = m.reordered.load(Ordering::Relaxed);
            self.counters.merge_reorder_max_ns = m.reorder_max_ns.load(Ordering::Relaxed);
            self.counters.merge_injector_waits = m.injector_waits.load(Ordering::Relaxed);
        }
    }

    /// Pushes a record to its stream's recorder, or to the first recorder the run has
    /// (`recorder_for`).
    pub fn record(&self, rec: Record) {
        let target = recorder_for(rec.stream(), |s| self.recorders[s.index()].is_some()).and_then(|s| self.recorders[s.index()].as_ref());
        if let Some(r) = target {
            r.push(rec);
        }
    }

    /// Pushes one record to the recorder AND through the handler — the start-up chain reads
    /// (kind 5) take this path so a replay of the frames sees exactly what the live run saw.
    pub fn feed(&mut self, rec: Record, source: StreamId) {
        self.record(rec.clone());
        self.handle(&rec, source);
    }

    fn recorder_dropped(&self) -> u64 {
        self.recorders.iter().flatten().map(|r| r.dropped()).sum()
    }

    /// The kind-6 record of the current list (written by a live run at start).
    pub fn list_record(&self, recv_unix_ns: u64, recv_mono_ns: u64) -> Record {
        list_record_of(&self.list.snapshot(), recv_unix_ns, recv_mono_ns)
    }

    /// Runs until the source closes or `stop` is set.  Returns the counters.
    pub fn run(&mut self, source: &mut dyn Source, stop: &AtomicBool) -> &Counters {
        while let Some(rec) = source.next() {
            if self.recorders.iter().any(|r| r.is_some()) {
                self.record(rec.clone());
            }
            self.handle(&rec, source.id());
            if stop.load(Ordering::Relaxed) {
                break;
            }
        }
        // the last, still-open hour is closed and judged like any other (SPEC §11)
        self.drift.finish();
        self.drain_drift();
        // every queued trigger row is on the disk before the counters are read (the writer
        // thread flushes; this waits for it)
        self.writer.sync();
        self.counters.trigger_log_dropped = self.writer.errors.log_dropped();
        self.sync_alt();
        self.sync_merge_stats();
        self.sync_shred();
        // what the backbone never showed by the end of the run is counted with the rest
        self.counters.triggers_pending_confirm = self.unconfirmed_sigs.len() as u64;
        self.counters.recorder_dropped = self.recorder_dropped();
        self.counters.list_len = self.list.snapshot().len();
        self.counters.list_sha256 = self.list.snapshot().sha256_hex();
        self.counters.finish();
        &self.counters
    }

    /// Releases every recorder handle so the recorders can be closed.
    pub fn drop_recorders(&mut self) {
        for r in self.recorders.iter_mut() {
            *r = None;
        }
    }

    pub fn write_counters(&self, out_dir: &Path) -> std::io::Result<PathBuf> {
        let p = out_dir.join("counters.json");
        std::fs::write(&p, serde_json::to_string_pretty(&self.counters).map_err(std::io::Error::other)?)?;
        Ok(p)
    }

    /// One trigger row: serialised here, written by the writer thread (step 3D).
    fn emit(&mut self, line: &TriggerLine) {
        if let Ok(s) = serde_json::to_string(line) {
            self.writer.log(crate::writer::LogId::Triggers, s);
        }
    }

    fn next_seq(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    fn handle(&mut self, rec: &Record, source_id: StreamId) {
        let c = &mut self.counters;
        c.records += 1;
        *c.records_by_kind.entry(rec.kind).or_insert(0) += 1;
        if c.first_unix_ns == 0 {
            c.first_unix_ns = rec.recv_unix_ns;
        }
        c.last_unix_ns = rec.recv_unix_ns;
        self.clock.tick(rec.recv_unix_ns, rec.recv_mono_ns);
        match rec.kind {
            kind::WS_TEXT => self.on_ws_text(rec),
            kind::PRECONF => self.on_preconf(rec),
            kind::SHRED_TX => self.on_shred_tx(rec),
            kind::PREPROC => self.on_preproc(rec),
            #[cfg(feature = "laserstream")]
            kind::LASER => self.on_laser(rec),
            kind::CONTROL => self.on_control(rec, source_id),
            kind::LIST => self.on_list(rec),
            kind::RPC => {
                // the ALT fetch is a RECORD, so a replay installs the same tables at the same
                // point and the §11 replay-clean criterion still holds (DECISIONS 46(f), 48)
                self.install_alt_from_rpc(&rec.payload);
                if let Some(rt) = self.runtime.as_mut() {
                    rt.on_rpc_record(&rec.payload, rec.recv_unix_ns);
                }
            }
            kind::CLOCK => {
                self.counters.clock_marks += 1;
                if let Some(m) = rec.as_clock() {
                    self.clock.tick(m.unix_ns, m.mono_ns);
                }
            }
            // every other kind is counted in `records_by_kind` and skipped: the retired kind 9
            // (node1's Tx Stream, in the 2026-09-23 recordings' WS files) replays cleanly this way
            _ => {}
        }
        self.maybe_status(rec.recv_unix_ns);
    }

    fn on_control(&mut self, rec: &Record, _source: StreamId) {
        let Some(ev) = rec.as_control() else { return };
        let name = match &ev {
            Control::Connect { .. } => "connect",
            Control::SubscribeSent { .. } => "subscribe_sent",
            Control::Ack { .. } => "ack",
            Control::Close { .. } => "close",
            Control::Gap { .. } => "gap",
            Control::StallTick { .. } => "stall_tick",
            Control::Drop { .. } => "drop",
            Control::Ping { .. } => "ping",
            Control::Pong { .. } => "pong",
            Control::Reconnect { .. } => "reconnect",
            Control::Silence { .. } => "silence",
            Control::LeaderRegions { .. } => "leader_regions",
        };
        Counters::bump(&mut self.counters.controls, name.to_string());
        match &ev {
            // a recorder-channel drop IS a gap (SPEC §3.4: "a lost session, **a channel drop**,
            // or a forced reconnect"): the frames it swallowed are missing from the file, so
            // step 3 must void every window that overlaps it instead of pricing the hole from
            // partial curve state.  `drops_reported` stays the separate count.
            //
            // 2026-10-03 (DECISIONS 91): only a BACKBONE feed's gap voids.  The windows are priced
            // from pump events and curve accounts, which only the backbone carries; a hole in a
            // trigger feed (a pre-confirmation reconnect on every list reload, a silent shred
            // socket) loses early sightings — the backbone still delivers those triggers — and
            // not one byte of state.  Until now it censored every open position.
            Control::Gap { .. } | Control::Drop { .. } => {
                if let Control::Drop { count, .. } = &ev {
                    self.counters.drops_reported += count;
                }
                let voids = match &ev {
                    Control::Gap { feeds, .. } => feeds.is_empty() || feeds.iter().any(|f| !f.is_trigger_only()),
                    _ => !ev.stream().is_trigger_only(),
                };
                // review A5 (2026-10-03): the Gap a LaserStream resubscription puts ahead of its
                // replay carries the server's head — every trigger the replay re-delivers up to it
                // is old, whatever its receive stamp says (`Runtime::on_gap`)
                let through = match &ev {
                    Control::Gap { through_slot, .. } => *through_slot,
                    _ => None,
                };
                if voids {
                    self.counters.gaps += 1;
                    if let Some(rt) = self.runtime.as_mut() {
                        rt.on_gap(self.clock.now_slot(), through);
                    }
                } else {
                    self.counters.trigger_feed_gaps += 1;
                }
                let seq = self.next_seq();
                let mut line = TriggerLine::new(seq, "gap", ev.stream(), rec);
                line.control = Some(ev.clone());
                self.emit(&line);
            }
            // the feed is stalled with exposure open: the boundary runs on the watchdog's clock
            Control::StallTick { .. } => {
                self.counters.stall_ticks += 1;
                if let Some(rt) = self.runtime.as_mut() {
                    rt.tick_boundary(rec.recv_unix_ns);
                }
            }
            // the leader → region map (step 3A part 3): the record is what installs it, live and
            // on replay alike, so the region a copy went to is reproducible from the frames
            Control::LeaderRegions { generated_at, regions } => {
                if let Some(rt) = self.runtime.as_mut() {
                    rt.on_leader_regions(generated_at, regions);
                }
            }
            _ => {}
        }
    }

    fn on_list(&mut self, rec: &Record) {
        let Ok(snap) = serde_json::from_slice::<ListSnapshotRecord>(&rec.payload) else {
            self.counters.list_reload_failures += 1;
            return;
        };
        match self.list.reload_from_text(snap.text, &self.list_path, rec.recv_unix_ns) {
            Ok(()) => self.counters.list_reloads += 1,
            Err(_) => self.counters.list_reload_failures += 1,
        }
    }

    fn on_ws_text(&mut self, rec: &Record) {
        self.counters.frames_ws += 1;
        self.counters.bytes_ws += rec.payload.len() as u64;
        let text = match std::str::from_utf8(&rec.payload) {
            Ok(t) => t,
            Err(_) => {
                self.counters.ws_parse_fail += 1;
                return;
            }
        };
        let n = match WsNotification::parse(text) {
            Ok(WsText::Notification(n)) => n,
            Ok(WsText::Reply(_)) => {
                self.counters.ws_replies += 1;
                return;
            }
            Err(crate::streams::wsframe::FrameError::NoBody) => {
                self.counters.ws_no_body += 1;
                return;
            }
            Err(_) => {
                self.counters.ws_parse_fail += 1;
                return;
            }
        };
        if n.failed {
            self.counters.ws_failed_tx += 1;
            return;
        }
        let ctx = FrameCtx {
            first_seen: StreamId::Ws,
            recv_unix_ns: rec.recv_unix_ns,
            recv_mono_ns: rec.recv_mono_ns,
            slot: n.slot,
            txi: n.transaction_index.map(|i| i.min(u32::MAX as u64) as u32).unwrap_or(u32::MAX),
            preconf_status: None,
        };
        // the boundary FIRST: the slot that just ended is closed and every open position is
        // evaluated for the slot that is opening (SPEC §7.4, §8.2)
        let advance = self.clock.observe(StreamId::Ws, n.slot, rec.recv_unix_ns, rec.recv_mono_ns);
        if let crate::clock::SlotAdvance::Higher { global: true, to, .. } = advance {
            if let Some(rt) = self.runtime.as_mut() {
                rt.on_slot_boundary(to, rec.recv_unix_ns);
            }
            self.sweep_unconfirmed(to, rec);
        }
        self.note_slot(n.slot);
        let mut view = match TxView::parse(&n.tx_bytes) {
            Ok(v) => v,
            Err(_) => {
                self.counters.envelope_fail += 1;
                let seq = self.next_seq();
                let mut line = TriggerLine::new(seq, "discard", StreamId::Ws, rec);
                line.slot = n.slot;
                line.sig = n.signature.clone();
                line.discard = Some(DiscardReason::Envelope);
                self.emit(&line);
                return;
            }
        };
        self.count_envelope(view.envelope);
        // the events are decoded against `static ++ loaded` (`wsframe::all_keys`), which is the
        // frame's own META — the ground truth, never a resolution source (DECISIONS 46(ii))
        let events = n.pump_events(&view.keys);
        let truth = (n.loaded_writable.clone(), n.loaded_readonly.clone());
        let sig_bytes = view.signature;
        self.detect_and_log(&mut view, &ctx, rec, Some(&events), Some(&n.signature), &n.tx_bytes, Some(&truth));
        // and only NOW does the curve cache learn what this transaction did: every decision
        // above was taken on the reserves the trigger's own buy is about to move (SPEC §6.2 `R0`)
        // — once per signature across feeds (the LaserStream copy of the same transaction is
        // then a no-op for the cache, not a double-count of the accumulators)
        if self.seen_events.insert(&sig_bytes) {
            if let Some(rt) = self.runtime.as_mut() {
                rt.apply_events(n.slot, ctx.txi, &events);
            }
        } else {
            self.counters.dup_events_feed += 1;
        }
    }

    fn on_preconf(&mut self, rec: &Record) {
        let stream = StreamId::Preconf;
        self.counters.frames_preconf += 1;
        self.counters.bytes_preconf += rec.payload.len() as u64;
        let f = match PreconfFrame::parse(&rec.payload) {
            Ok(f) => f,
            Err(_) => {
                self.counters.preconf_parse_fail += 1;
                return;
            }
        };
        // 0 failed · 1 success · 2 unknown (a BAM frame, or a Helius frame without a status).
        // "Preconfirmations with unknown status ignore the `failed` status filter and are still
        // delivered" (helius.dev, read 2026-10-03), so with BAM on, status 2 is the BAM share.
        match f.status {
            0 => self.counters.preconf_status_failed += 1,
            1 => self.counters.preconf_status_success += 1,
            _ => self.counters.preconf_status_unknown += 1,
        }
        // 1 = the leader executed it and it succeeded: an outcome.  2 = unknown — every BAM frame
        // by Helius's page of 2026-10-03 ("BAM never reports" 0 or 1) and, with `failed: false`
        // in the request, nothing else: a sighting with no outcome, like a shred copy (DECISIONS
        // 91(q); until 2026-10-03 status 2 was dropped here — the trial's frames all carried
        // status 1, 91(t)).  0 = it failed on the leader: not a trigger.
        if f.status != 1 && f.status != 2 {
            self.counters.preconf_status_unexpected += 1;
            return;
        }
        let ctx = FrameCtx {
            first_seen: stream,
            recv_unix_ns: rec.recv_unix_ns,
            recv_mono_ns: rec.recv_mono_ns,
            slot: f.slot,
            txi: f.tx_index.min(u32::MAX as u64) as u32,
            preconf_status: Some(f.status),
        };
        self.clock.observe(stream, f.slot, rec.recv_unix_ns, rec.recv_mono_ns);
        self.note_slot(f.slot);
        let mut view = match TxView::parse(f.tx) {
            Ok(v) => v,
            Err(_) => {
                self.counters.envelope_fail += 1;
                return;
            }
        };
        self.count_envelope(view.envelope);
        // no truth on this lane, by construction: the pre-confirmation payload is
        // "version ‖ slot ‖ tx_index ‖ status ‖ wire tx — no meta, no logs, no inner instructions"
        // [doc `bot/facts/streams.md:12`].  This is the lane the cache exists for.
        self.detect_and_log(&mut view, &ctx, rec, None, None, f.tx, None);
    }

    /// A transaction our deshredder read out of Helius raw shreds (kind 10, 2026-10-03).  The
    /// source already checked that a listed address signed it (or that it launches for a listed
    /// creator) and that it can touch a required program; from here it takes the
    /// pre-confirmation path exactly — the wire bytes, no meta, the table cache for lookups.
    fn on_shred_tx(&mut self, rec: &Record) {
        self.counters.frames_shred += 1;
        self.counters.bytes_shred += rec.payload.len() as u64;
        let f = match ShredFrame::parse(&rec.payload) {
            Ok(f) => f,
            Err(_) => {
                self.counters.shred_parse_fail += 1;
                return;
            }
        };
        self.on_trigger_frame(StreamId::Shred, rec, f.slot, f.txi(), f.tx);
    }

    /// A `preprocessedSubscribe` frame (kind 11, 2026-10-03): Helius-decoded shreds.  The frame
    /// names the slot "the transaction was observed in" and no index.
    fn on_preproc(&mut self, rec: &Record) {
        self.counters.frames_preproc += 1;
        self.counters.bytes_preproc += rec.payload.len() as u64;
        let f = match PreprocFrame::parse(&rec.payload) {
            Ok(f) => f,
            Err(_) => {
                self.counters.preproc_parse_fail += 1;
                return;
            }
        };
        self.on_trigger_frame(StreamId::Preproc, rec, f.slot, crate::types::TXI_UNKNOWN, f.tx);
    }

    /// The shred tier's common path: a signed transaction, its slot, no outcome.
    fn on_trigger_frame(&mut self, stream: StreamId, rec: &Record, slot: u64, txi: u32, tx: &[u8]) {
        let ctx = FrameCtx { first_seen: stream, recv_unix_ns: rec.recv_unix_ns, recv_mono_ns: rec.recv_mono_ns, slot, txi, preconf_status: None };
        // the clock learns the slot; the boundary stays the backbone's (`SlotClock::observe`)
        self.clock.observe(stream, slot, rec.recv_unix_ns, rec.recv_mono_ns);
        self.note_slot(slot);
        let mut view = match TxView::parse(tx) {
            Ok(v) => v,
            Err(_) => {
                self.counters.envelope_fail += 1;
                return;
            }
        };
        self.count_envelope(view.envelope);
        self.detect_and_log(&mut view, &ctx, rec, None, None, tx, None);
    }

    /// The LaserStream backbone (SPEC §3.2), wired into the pipeline 2026-09-21.  A kind-3
    /// record is one proto `SubscribeUpdate`; only transaction updates reach the detector, and
    /// they take the WebSocket path's shape exactly: the meta supplies the pump events and the
    /// loaded-address truth, `laser::tx_view` supplies the view with `loaded` deliberately empty
    /// (DECISIONS 46(ii)), and `detect_and_log` does the rest.  Failed transactions are counted
    /// and dropped, as on the WebSocket.
    #[cfg(feature = "laserstream")]
    fn on_laser(&mut self, rec: &Record) {
        use crate::streams::laser;
        use yellowstone_grpc_proto::prelude::subscribe_update::UpdateOneof;
        self.counters.frames_laser += 1;
        self.counters.bytes_laser += rec.payload.len() as u64;
        let update = match laser::decode_record(&rec.payload) {
            Ok(u) => u,
            Err(_) => {
                self.counters.laser_parse_fail += 1;
                return;
            }
        };
        // live mode (2026-09-21): the `meta` and `nonces` filters feed the runtime directly
        let own = laser::via_filter(&update, laser::OWN_FILTER);
        let t = match update.update_oneof {
            Some(UpdateOneof::Transaction(t)) => t,
            Some(UpdateOneof::BlockMeta(b)) => {
                self.counters.laser_meta += 1;
                if let Some(rt) = self.runtime.as_mut() {
                    if let Some(h) = bs58::decode(&b.blockhash).into_vec().ok().and_then(|v| <[u8; 32]>::try_from(v).ok()) {
                        rt.on_blockhash(b.slot, h);
                    }
                }
                return;
            }
            Some(UpdateOneof::Account(a)) => {
                self.counters.laser_account += 1;
                if let (Some(rt), Some(acc)) = (self.runtime.as_mut(), a.account.as_ref()) {
                    if let Ok(pk) = <[u8; 32]>::try_from(acc.pubkey.as_slice()) {
                        // by owner: a pump-owned account is a bonding curve (the `curves`
                        // filter); anything else on this stream is a nonce of ours
                        if acc.owner.as_slice() == crate::wire::PUMP.as_ref() {
                            rt.on_curve_account(solana_pubkey::Pubkey::new_from_array(pk), &acc.data, a.slot);
                        } else {
                            let sig = acc.txn_signature.as_ref().map(|s| bs58::encode(s).into_string());
                            rt.on_nonce_account(solana_pubkey::Pubkey::new_from_array(pk), &acc.data, a.slot, sig.as_deref());
                        }
                    }
                }
                return;
            }
            _ => {
                self.counters.laser_non_tx += 1;
                return;
            }
        };
        let Some(info) = t.transaction.as_ref() else {
            self.counters.laser_non_tx += 1;
            return;
        };
        let failed = laser::failed(info);
        if own {
            // one of OUR transactions, failed or not: the chain's verdict on a sent intent —
            // handed to the runtime BEFORE the market path so a landed BUY's position exists when
            // its own TradeEvent is applied to the book (`live.rs` `open_live`)
            self.counters.laser_own_tx += 1;
            if let Some(rt) = self.runtime.as_mut() {
                let sig = laser::signature_b58(info);
                let err = laser::error_text(info);
                let delta = laser::payer_delta(info);
                let events = if failed { Vec::new() } else { laser::tx_view(info).map(|v| laser::pump_events(info, &v.keys)).unwrap_or_default() };
                rt.on_own_tx(&sig, t.slot, info.index.min(u32::MAX as u64) as u32, err.as_deref(), &events, delta);
            }
        }
        if failed {
            self.counters.laser_failed_tx += 1;
            return;
        }
        let slot = t.slot;
        let ctx = FrameCtx {
            first_seen: StreamId::Laser,
            recv_unix_ns: rec.recv_unix_ns,
            recv_mono_ns: rec.recv_mono_ns,
            slot,
            txi: info.index.min(u32::MAX as u64) as u32,
            preconf_status: None,
        };
        let advance = self.clock.observe(StreamId::Laser, slot, rec.recv_unix_ns, rec.recv_mono_ns);
        if let crate::clock::SlotAdvance::Higher { global: true, to, .. } = advance {
            if let Some(rt) = self.runtime.as_mut() {
                rt.on_slot_boundary(to, rec.recv_unix_ns);
            }
            self.sweep_unconfirmed(to, rec);
        }
        self.note_slot(slot);
        let mut view = match laser::tx_view(info) {
            Ok(v) => v,
            Err(_) => {
                self.counters.envelope_fail += 1;
                return;
            }
        };
        self.count_envelope(view.envelope);
        let events = laser::pump_events(info, &view.keys);
        let sig = laser::signature_b58(info);
        let truth = laser::truth(info);
        let sig_bytes = view.signature;
        // the decode kit's "raw bytes" for this feed are the proto record itself: the wire
        // transaction is not on this feed, the decoded message is
        self.detect_and_log(&mut view, &ctx, rec, Some(&events), Some(&sig), &rec.payload, Some(&truth));
        // the backbone feeds the curve cache and the book (this call was MISSING until the
        // 2026-09-22 audit: with the WebSocket off, no coin's age or reserves were ever known and
        // no position could be priced) — once per signature across feeds, after the decision
        if self.seen_events.insert(&sig_bytes) {
            if let Some(rt) = self.runtime.as_mut() {
                rt.apply_events(slot, ctx.txi, &events);
            }
        } else {
            self.counters.dup_events_feed += 1;
        }
    }

    fn count_envelope(&mut self, e: EnvelopeKind) {
        match e {
            EnvelopeKind::Legacy => self.counters.envelope_legacy += 1,
            EnvelopeKind::V0 => self.counters.envelope_v0 += 1,
            EnvelopeKind::V1 => self.counters.envelope_v1 += 1,
        }
    }

    fn note_slot(&mut self, slot: u64) {
        if self.counters.first_slot == 0 {
            self.counters.first_slot = slot;
        }
        self.counters.last_slot = self.counters.last_slot.max(slot);
    }

    #[allow(clippy::too_many_arguments)]
    fn detect_and_log(
        &mut self,
        view: &mut TxView,
        ctx: &FrameCtx,
        rec: &Record,
        events: Option<&[(u32, Event)]>,
        sig: Option<&String>,
        wire_bytes: &[u8],
        truth: Option<&(Vec<Pubkey>, Vec<Pubkey>)>,
    ) {
        let list: Arc<ListSnapshot> = self.list.snapshot();
        let mut outcome = self.detector.detect(view, &list, ctx);
        // `is_holder_reward` is READ FROM THE INSTRUCTION by `tier2::create_tail` (DECISIONS 52(d)),
        // so a pre-confirmation frame carries it.  Where the frame also has events — the confirmed
        // backbone — the `CreateEvent` of the same mint is the ground truth the parse is CHECKED
        // against (`bot/facts/holder_rewards.md` §4(2) item 2): a mismatch means the `create_v2`
        // argument layout moved, and the next lane-C buy off a pre-confirmation frame would derive
        // the wrong `creator_vault`.  The event's value wins for THIS trigger (it is what the chain
        // stored); the mismatch is counted, alarmed and shown on the §9.2 status line.
        if let (Outcome::Trigger(t), Some(evs)) = (&mut outcome, events) {
            let mint = t.key.mint;
            let parsed = t.creator_launch.as_ref().and_then(|l| l.is_holder_reward);
            let from_event = evs.iter().find_map(|(_, e)| match e {
                Event::Create(c) if c.mint == mint => c.is_holder_reward,
                _ => None,
            });
            if let (Some(l), Some(ev)) = (t.creator_launch.as_mut(), from_event) {
                l.is_holder_reward = Some(ev);
                match parsed {
                    Some(p) if p == ev => self.counters.holder_flag_checked += 1,
                    Some(p) => {
                        self.counters.holder_flag_checked += 1;
                        self.counters.holder_flag_mismatch += 1;
                        let text = format!(
                            "create_v2 argument layout moved: parsed is_holder_reward={p} but the CreateEvent of {mint} says {ev} — lane-C buys off the pre-confirmation feed would derive the wrong creator_vault"
                        );
                        if let Some(rt) = self.runtime.as_mut() {
                            let _ = rt.metrics.push(crate::metrics::Event::Alarm {
                                level: 4,
                                code: "holder_flag_mismatch".into(),
                                text,
                                position: None,
                            });
                        }
                    }
                    // the parse itself failed (`None`): the event repairs this one trigger, and
                    // the counter says how often the bytes did not decode
                    None => self.counters.holder_flag_unparsed += 1,
                }
            }
        }
        if matches!(outcome, Outcome::NotListed) {
            self.counters.not_listed += 1;
            return;
        }
        // only listed-signer frames reach the log: the base58 signature is worth computing now
        let sig_text = sig.cloned().unwrap_or_else(|| bs58::encode(view.signature).into_string());
        let hour = crate::streams::stamp_utc(rec.recv_unix_ns)[..11].to_string();
        // the terminal this frame is attributed to, for the ALT truth comparison and the drift
        // alarm's denominator
        let term_label = match &outcome {
            Outcome::Trigger(t) => Some(t.terminal.label()),
            Outcome::Discard { terminal, .. } | Outcome::Ignore { terminal } | Outcome::Duplicate { terminal, .. } => Some(terminal.label()),
            // `no_pump_ix` is the VENUE-BLIND case and must be in the comparison, not out of it:
            // decision 46(c) measured that in 74 of 81 short frames the address the missing table
            // hides is the pump.fun / PumpSwap program itself, so tier 1 never recognises the
            // transaction as a pump trade at all — it lands here, under no terminal.  Leaving it
            // out measured the cache's reach only where the cache had already worked
            // (`lookup_tables.md:96-98`; DECISIONS 46 refinement (iii)).
            Outcome::NoPumpIx => Some("no_pump_ix".to_string()),
            Outcome::NotListed => None,
        };
        // DECISIONS 46 refinement (iii), the free measurement: the WebSocket and LaserStream hand
        // us the true resolution in `meta.loadedAddresses`.  The bot RESOLVED from the cache
        // alone (above); here the two are compared and the difference counted per terminal, which
        // is exactly which triggers a live pre-confirmation bot would have missed.
        if let (Some(t), Some(label)) = (truth, term_label.as_deref()) {
            self.detector.alt.compare_truth(view, &t.0, &t.1, label);
        }
        match outcome {
            Outcome::NotListed => {}
            Outcome::NoPumpIx => {
                self.counters.no_pump_ix += 1;
                // `lookup_tables.md:96-98`: 18/h today with NO alarm, and the only counter that
                // sees a terminal going dark by moving its venue program into a table
                self.drift.note_no_pump_ix(&hour);
                self.drain_drift();
            }
            Outcome::Trigger(t) => {
                let label = t.terminal.label();
                let want = if t.key.lane == Lane::C { Role2::Creator } else { Role2::Wallet };
                let role = list.get_role(&t.key.lead, want).or_else(|| list.get(&t.key.lead)).map(|e| e.role);
                // one DECISION per signature, on the copy consumed first — whichever feed brought
                // it (step 3C, 2026-09-30; `docs/NEXT_SESSION.md`).  A later copy (the
                // LaserStream copy of a pre-confirmation sighting, p50 7–9 ms behind, decision
                // 70) is logged as `duplicate_feed` with how far behind it was, never decided.
                //
                // The outcome rule (2026-10-03, DECISIONS 91(m)): the copy that decides is one
                // whose transaction is known to have succeeded.  A copy read from a shred, or a
                // BAM pre-confirmation, has no outcome; it is a `sighting` — logged, timed against
                // the copy that follows, and decided only when `streams.act_without_outcome`
                // allows it for this copy's CELL (its feed class × the lane) and this lead.
                let lead = t.key.lead;
                let sig = view.signature;
                let own = self.seen_triggers.get(&sig).copied();
                // Review A1 (2026-10-03) — a Padre INTENT is 2–3 transactions under one (fee
                // payer, nonce).  While one of them waits for its outcome, another one is not a
                // second sighting: it is judged as a later copy of that first one.  (Once the
                // intent is decided the detector answers `Duplicate` for the others.)
                let padre_key = if t.terminal == Terminal::Padre { t.dedup } else { None };
                let sibling = match (own, padre_key) {
                    (None, Some(key)) => self.padre_sibling(&key),
                    _ => None,
                };
                let earlier = own.or(sibling.map(|(_, first)| first));
                // `None` = this copy carries an outcome: the backbone, or a pre-confirmation with
                // status 1 (a BAM frame's is unknown)
                let cell = OutcomeCell::of(ctx.first_seen, ctx.preconf_status, t.key.lane);
                let has_outcome = cell.is_none();
                let hold = if has_outcome {
                    None
                } else {
                    match earlier {
                        // decided already; or held for a per-lead reason: it waits for an outcome
                        Some(first) if first.decided || !first.observe_only => Some("held"),
                        // the first copy — or a later one of a sighting that was held only because
                        // ITS cell is off: "per source" is per copy, so this copy's own cell
                        // decides (a shred copy acts although a BAM frame came first, and the
                        // other way round)
                        _ => self.hold_reason(&lead, ctx.first_seen, ctx.preconf_status, t.key.lane),
                    }
                };
                let decides = earlier.is_none_or(|first| !first.decided) && hold.is_none();
                if sibling.is_some() && !decides {
                    // one more transaction of an intent that waits: a `duplicate`, as the ring
                    // made it before the review — never a second sighting, so the copies that do
                    // not land are neither false sightings nor failures counted toward the mute
                    self.drift.note_decoded(&hour, &label);
                    self.counters.duplicates += 1;
                    let seq = self.next_seq();
                    let mut line = TriggerLine::new(seq, "duplicate", ctx.first_seen, rec).with_trigger(&t, role);
                    line.sig = sig_text;
                    line.note = Some("one more transaction of a Padre intent whose first copy waits for its outcome; not decided".into());
                    self.emit(&line);
                    return;
                }
                self.drift.note_trigger(&hour, &label);
                let c = &mut self.counters;
                c.triggers += 1;
                Counters::bump(&mut c.triggers_by_terminal, label.clone());
                match t.side {
                    Side::Buy => Counters::bump(&mut c.buys_by_terminal, label.clone()),
                    Side::Sell => Counters::bump(&mut c.sells_by_terminal, label.clone()),
                }
                if t.creator_launch.is_some() {
                    c.launches += 1;
                }
                if !t.size_exact {
                    c.bound_sizes += 1;
                }
                let xcheck = events.map(|ev| cross_check(&t, ev));
                if let Some(x) = &xcheck {
                    let xc = c.xcheck_by_terminal.entry(label.clone()).or_default();
                    xc.n += 1;
                    match x {
                        CrossCheck::Match => xc.matched += 1,
                        CrossCheck::SideMismatch => {
                            xc.side_mismatch += 1;
                            c.xcheck_mismatches += 1;
                        }
                        CrossCheck::SizeMismatch { .. } => {
                            xc.size_mismatch += 1;
                            c.xcheck_mismatches += 1;
                        }
                        CrossCheck::BoundViolated { .. } => {
                            xc.bound_violated += 1;
                            c.xcheck_mismatches += 1;
                        }
                        CrossCheck::NoEvent => xc.no_event += 1,
                        CrossCheck::LaunchMatch => xc.launch_match += 1,
                        CrossCheck::LaunchMismatch => {
                            xc.launch_mismatch += 1;
                            c.xcheck_mismatches += 1;
                        }
                    }
                }
                let seq = self.next_seq();
                let ev = if decides {
                    if t.side == Side::Sell {
                        "listed_sell"
                    } else {
                        "trigger"
                    }
                } else if earlier.is_some() {
                    "duplicate_feed"
                } else {
                    "sighting"
                };
                let mut line = TriggerLine::new(seq, ev, ctx.first_seen, rec).with_trigger(&t, role);
                line.sig = sig_text;
                line.xcheck = xcheck;
                // the per-cell figures are about what the bot ACTS on — a buy or a launch; a listed
                // sell opens nothing and stays in the totals
                let stat_cell = if t.side == Side::Buy { cell } else { None };
                // the signature this trigger waits for the backbone under
                let mut waiting = sibling.map(|(w, _)| w).unwrap_or(sig);
                if let Some(first) = earlier {
                    // both stamps are the run clock's ns since start: they fit an i64
                    let lead_ns = rec.recv_mono_ns as i64 - first.recv_mono_ns as i64;
                    line.first_seen = Some(first.stream);
                    line.feed_lead_ns = Some(lead_ns);
                    if sibling.is_some() {
                        // two transactions of one intent are not one transaction on two feeds:
                        // the row carries the lead over the intent's first copy, `feed_lead` not
                        line.note = Some("decided on another transaction of the Padre intent than the one first sighted; the lead is over the intent's first copy".into());
                    } else {
                        self.counters.note_feed_lead(first.stream, ctx.first_seen, lead_ns);
                    }
                    if has_outcome {
                        // the first copy with an outcome times the sighting, per cell
                        self.note_outcome_copy(&waiting, rec.recv_mono_ns);
                    }
                    if decides {
                        if has_outcome {
                            // a held sighting, decided now that its outcome is known
                            self.counters.sightings_decided_later += 1;
                        }
                        if let Some(s) = self.seen_triggers.get_mut(&waiting) {
                            s.decided = true;
                        }
                        if sibling.is_some() {
                            // the decision is THIS transaction's: a later copy of it is a
                            // `duplicate_feed`, and it is what waits for the backbone from here on
                            self.seen_triggers.insert_or_get(&sig, Sighting { stream: ctx.first_seen, recv_mono_ns: rec.recv_mono_ns, decided: true, observe_only: false });
                            if !ctx.first_seen.is_backbone() {
                                self.requeue_as(&waiting, sig, &t, ctx.first_seen);
                                waiting = sig;
                            }
                        }
                        if has_outcome {
                            if let Some(w) = self.unconfirmed_sigs.get_mut(&waiting) {
                                w.how = Waiting::Acted;
                            }
                        }
                    } else {
                        self.counters.dup_trigger_feed += 1;
                    }
                    // the backbone's copy is the proof that the transaction landed and succeeded
                    if ctx.first_seen.is_backbone() {
                        self.confirm(&waiting);
                    }
                } else {
                    self.seen_triggers.insert_or_get(&sig, Sighting { stream: ctx.first_seen, recv_mono_ns: rec.recv_mono_ns, decided: decides, observe_only: hold == Some("observe") });
                    if let Some(cell) = stat_cell {
                        // a copy with no outcome that is the trigger's first copy, held or acted on
                        Counters::bump(&mut self.counters.sightings_first_by_cell, cell.key().to_string());
                    }
                    if let Some(why) = hold {
                        line.note = Some(format!("no outcome on this feed; not decided ({why})"));
                        let c = &mut self.counters;
                        c.sightings_held += 1;
                        Counters::bump(&mut c.sightings_held_by_reason, why.to_string());
                        match ctx.first_seen {
                            StreamId::Shred => c.sightings_first_shred += 1,
                            StreamId::Preconf => c.sightings_first_preconf += 1,
                            _ => c.sightings_first_preproc += 1,
                        }
                        self.await_confirmation(sig, &t, ctx.first_seen, Waiting::Held, rec.recv_mono_ns, stat_cell);
                    }
                }
                self.emit(&line);
                if decides {
                    match ctx.first_seen {
                        StreamId::Preconf => self.counters.triggers_first_preconf += 1,
                        StreamId::Shred => self.counters.triggers_first_shred += 1,
                        StreamId::Preproc => self.counters.triggers_first_preproc += 1,
                        StreamId::Laser => self.counters.triggers_first_laser += 1,
                        _ => self.counters.triggers_first_ws += 1,
                    }
                    if !has_outcome {
                        // decided with no outcome: one such trigger per lead until the backbone
                        // has confirmed it (`hold_reason`)
                        self.counters.acted_without_outcome += 1;
                        if let Some(cell) = stat_cell {
                            Counters::bump(&mut self.counters.acted_without_outcome_by_cell, cell.key().to_string());
                        }
                        *self.lead_pending.entry(lead).or_insert(0) += 1;
                        self.await_confirmation(sig, &t, ctx.first_seen, Waiting::ActedBlind, rec.recv_mono_ns, stat_cell);
                        if let Some(w) = self.unconfirmed_sigs.get_mut(&sig) {
                            w.acted_cell = stat_cell;
                        }
                    } else if ctx.first_seen.is_trigger_only() && earlier.is_none() {
                        // a pre-confirmation "success": the leader executed it; the backbone says
                        // whether its block stayed
                        self.await_confirmation(sig, &t, ctx.first_seen, Waiting::Acted, rec.recv_mono_ns, None);
                    }
                    // review A1: the intent is decided — another transaction of it is a
                    // `Duplicate` from here on (this one on a second feed is not)
                    if let Some(key) = padre_key {
                        self.detector.mark_decided(key, &sig);
                    }
                    // step 3: decide, build, open the paper position (SPEC §5, §6, §7.1)
                    let now_slot = self.clock.now_slot();
                    // review G1 / J1 (2026-10-03): the list's age from the scorer's `generated_at`
                    // (`ListSnapshot::age_s`), not from this process's load — against the record's
                    // receive stamp, so a replay reproduces it
                    let list_age_s = list.age_s(rec.recv_unix_ns);
                    if let Some(rt) = self.runtime.as_mut() {
                        rt.on_trigger(&t, &list, now_slot, list_age_s, &line.sig);
                    }
                }
            }
            Outcome::Discard { terminal, why } => {
                let label = terminal.label();
                let reason = serde_json::to_value(why).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| format!("{why:?}"));
                let c = &mut self.counters;
                c.discards += 1;
                *c.discards_by_terminal.entry(label.clone()).or_default().entry(reason.clone()).or_insert(0) += 1;
                *c.discards_by_hour.entry(hour.clone()).or_default().entry(format!("{label}/{reason}")).or_insert(0) += 1;
                let seq = self.next_seq();
                let mut line = TriggerLine::new(seq, "discard", ctx.first_seen, rec);
                line.slot = ctx.slot;
                line.txi = ctx.txi;
                line.sig = sig_text;
                line.envelope = Some(view.envelope);
                line.lead = view.signers().iter().find(|k| list.contains(k)).copied();
                line.role = line.lead.and_then(|l| list.get(&l).map(|e| e.role));
                line.terminal = Some(label.clone());
                line.discard = Some(why);
                self.emit(&line);
                // (B) the drift alarm and its decode kit (DECISIONS 49(a)).  The sample is built
                // now, whether or not the alarm fires, and kept in the watcher's bounded ring —
                // an alarm is about transactions that already happened, so a ring that started
                // only on the alarm would capture the wrong hour.
                let sample = crate::drift::KitSample {
                    sig: line.sig.clone(),
                    slot: ctx.slot,
                    txi: ctx.txi,
                    terminal: label.clone(),
                    reason: reason.clone(),
                    envelope: format!("{:?}", view.envelope),
                    wire_b64: base64_of(wire_bytes),
                    accounts: resolved_accounts(view),
                    tables: view.lookups.iter().map(|l| l.table.to_string()).collect(),
                    events: events.map(events_json).unwrap_or_default(),
                };
                self.drift.note_discard(&hour, &label, &reason, Some(sample));
                self.drain_drift();
                // (C) DECISIONS 49(b): the default-size late entry runs as a PAPER ARM on
                // precisely the discarded triggers — never a live path.  What the backbone says
                // this transaction actually was is the whole point: the missing field is the SIDE,
                // not the size (end-of-slot fill −0.0037 per SOL at a 0.30 win rate).
                if late_default_applies(why) {
                    self.late_default_arm(&list, events, ctx, rec, &label);
                } else {
                    self.counters.late_default_untradable += 1;
                }
            }
            Outcome::Ignore { terminal } => {
                self.drift.note_decoded(&hour, &terminal.label());
                Counters::bump(&mut self.counters.ignores_by_terminal, terminal.label());
                let seq = self.next_seq();
                let mut line = TriggerLine::new(seq, "ignore", ctx.first_seen, rec);
                line.slot = ctx.slot;
                line.txi = ctx.txi;
                line.sig = sig_text;
                line.envelope = Some(view.envelope);
                line.lead = view.signers().iter().find(|k| list.contains(k)).copied();
                line.terminal = Some(terminal.label());
                self.emit(&line);
            }
            Outcome::Duplicate { terminal, dedup } => {
                self.drift.note_decoded(&hour, &terminal.label());
                self.counters.duplicates += 1;
                let seq = self.next_seq();
                let mut line = TriggerLine::new(seq, "duplicate", ctx.first_seen, rec);
                line.slot = ctx.slot;
                line.txi = ctx.txi;
                line.sig = sig_text;
                line.envelope = Some(view.envelope);
                line.lead = Some(dedup.0);
                line.terminal = Some(terminal.label());
                line.dedup_nonce = Some(dedup.1);
                self.emit(&line);
                // Review A1 (2026-10-03): another transaction of a Padre intent that was DECIDED
                // on a copy still waiting for the backbone (acted on with no outcome, or on a
                // pre-confirmation success).  A copy with an outcome times that sighting, and the
                // BACKBONE's copy proves the intent landed — whichever of its transactions did —
                // so it is confirmed: not counted as a trigger that never landed, and the lead is
                // not held back for it.
                if let Some(w) = self.padre_waiting.get(&dedup).copied() {
                    if OutcomeCell::of(ctx.first_seen, ctx.preconf_status, Lane::W).is_none() {
                        self.note_outcome_copy(&w, rec.recv_mono_ns);
                    }
                    if ctx.first_seen.is_backbone() {
                        self.confirm(&w);
                    }
                }
            }
        }
    }

    /// Every drift alarm the watcher raised since the last drain.  Alarms arrive when an HOUR
    /// CLOSES (SPEC §11 names the hourly share, and judging a partial hour would make the alarm
    /// depend on the order the hour arrived in), so this is cheap on every event.
    ///
    /// The FLOOR alarm (review 2026-10-03, `drift.rs`) fires in the middle of the stream: its
    /// decode kit comes back as bytes and is written by the writer thread, never here.
    fn drain_drift(&mut self) {
        for (path, bytes) in self.drift.take_kits() {
            self.writer.file(path, bytes);
        }
        let alarms = self.drift.take_alarms();
        for a in alarms {
            self.raise_drift(a);
        }
    }

    /// A drift alarm reaches the operator: `counters.json`, the trigger log, and an alarm on the
    /// metrics socket (SPEC §9.1) at the alarm's own level — 4 the hourly ones, 3 the floor.  An
    /// hourly kit is already on disk by the time this runs; a floor kit is queued for the writer.
    fn raise_drift(&mut self, a: crate::drift::DriftAlarm) {
        self.counters.drift_alarms += 1;
        if a.code == crate::drift::FLOOR_CODE {
            self.counters.drift_floor_alarms += 1;
        }
        self.counters.decode_kits = self.drift.kits_written;
        let seq = self.next_seq();
        let mut line = TriggerLine::new(seq, "drift_alarm", StreamId::Ws, &Record::new(0, 0, 0, 0, Vec::new()));
        line.terminal = Some(a.terminal.clone());
        line.note = Some(a.text());
        self.emit(&line);
        if let Some(rt) = self.runtime.as_mut() {
            let _ = rt.metrics.push(crate::metrics::Event::Alarm {
                level: a.level,
                code: a.code.clone(),
                text: a.text(),
                position: None,
            });
        }
        eprintln!("ALARM {}: {}", a.level, a.text());
    }

    /// (C) DECISIONS 49(b) — the default-size late entry, as a PAPER ARM on precisely the
    /// discarded triggers.  The caller filters the reasons first (`late_default_applies`).  It is **never a live path**: the measured end-of-slot fill is
    /// −0.0037 ± 0.0017 per SOL at a 0.30 win rate (`results/18_wallet_luck/gated_hot_by_fill.json`),
    /// and an undecodable trigger lands later than that because what is missing is the SIDE.
    ///
    /// The backbone's own event for the same transaction is what says which it was.  A SELL is
    /// counted and nothing is opened — that count IS decision 49's argument, measured on our feed:
    /// a default-size entry would have bought blind into the wallet's exit that often.
    fn late_default_arm(&mut self, list: &Arc<ListSnapshot>, events: Option<&[(u32, Event)]>, ctx: &FrameCtx, rec: &Record, terminal: &str) {
        let Some(evs) = events else {
            self.counters.late_default_unknown += 1;
            return;
        };
        let lead_trade = evs.iter().find_map(|(_, e)| match e {
            Event::Trade(t) if list.contains(&t.user) => Some(t.clone()),
            _ => None,
        });
        let Some(tr) = lead_trade else {
            self.counters.late_default_unknown += 1;
            return;
        };
        if !tr.is_buy {
            self.counters.late_default_wrong_side += 1;
            return;
        }
        self.counters.late_default_buys += 1;
        if let Some(rt) = self.runtime.as_mut() {
            rt.queue_late_default(&tr.mint, &tr.user, ctx.slot, ctx.txi, terminal, rec.recv_unix_ns, list);
        }
    }

    /// Installs the lookup tables a recorded `getMultipleAccounts` carried (DECISIONS 46(f)).
    /// Anything else on kind 5 (the four start-up chain reads of decision 48) is ignored here.
    fn install_alt_from_rpc(&mut self, payload: &[u8]) {
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(payload) else { return };
        if v.get("method").and_then(|m| m.as_str()) != Some("getMultipleAccounts") {
            return;
        }
        let (Some(p), Some(r)) = (v.get("params"), v.get("response")) else { return };
        for (table, addrs) in crate::alt::tables_from_rpc(p, r) {
            self.detector.alt.insert(table, addrs);
        }
    }

    /// Copies the detector's ALT counters into `counters.json`.
    fn sync_alt(&mut self) {
        self.counters.alt = self.detector.alt.stats.clone();
        // written by the fetcher THREAD, so it is folded in here rather than counted on the hot
        // path: a fetcher that cannot reach the RPC must not hide behind a steady
        // `alt_unknown_table` that reads like the benign self-healing case
        self.counters.alt.fetch_failures = self.detector.alt.fetch_failures.load(std::sync::atomic::Ordering::Relaxed);
        self.counters.decode_kits = self.drift.kits_written;
        self.counters.decode_kits_suppressed = self.drift.kits_suppressed;
    }

    /// A status line on stderr once per minute of RECORD time (never on the log).
    fn maybe_status(&mut self, unix_ns: u64) {
        if self.runtime.is_some() {
            self.maybe_checkpoint(unix_ns);
            self.maybe_sweep(unix_ns);
            // the slot-leader window for the burst's leader-region path (step 3A part 3): asked on
            // the record clock every `landing.slot_leaders_refresh_s`, answered as a kind-5 record
            let now_slot = self.clock.now_slot();
            if let Some(rt) = self.runtime.as_mut() {
                rt.maybe_ask_slot_leaders(unix_ns, now_slot);
                // the priority-fee estimate (step 3B): the same cadence rule, its own timer
                rt.maybe_ask_fee_estimate(unix_ns);
            }
        }
        if self.next_status_ns == 0 {
            self.next_status_ns = unix_ns + self.status_every_ns;
            return;
        }
        if unix_ns < self.next_status_ns {
            return;
        }
        self.next_status_ns = unix_ns + self.status_every_ns;
        self.sync_alt();
        self.sync_merge_stats();
        self.sync_shred();
        if self.started_unix_ns == 0 {
            self.started_unix_ns = self.counters.first_unix_ns;
        }
        // with the runtime attached the line is the §9.2 status line, which a `grep status` over
        // the log reconstructs the run from — and the SAME `Status` goes on the socket, so the
        // TUI reads exactly what the line says (§9.1-9.2) instead of a minute line of zeros
        if self.runtime.is_some() {
            let st = self.status(unix_ns);
            let line = st.render();
            let ev = st.to_event();
            // §9.1's `Error` line: nothing else on the socket carries a transport failure
            let err = st.last_error.clone();
            let new_err = if err.is_empty() || err == self.last_error_sent { None } else { Some(err.clone()) };
            if new_err.is_some() {
                self.last_error_sent = err;
            }
            if let Some(rt) = self.runtime.as_mut() {
                if let Some(text) = new_err {
                    let _ = rt.metrics.push(crate::metrics::Event::Error { unix_ns, module: "streams".into(), text });
                }
                // stderr is a file write too: it goes to the writer thread, not the decision
                // thread (`facts/runtime_and_safety.md:81`)
                rt.writer.line(line);
                let _ = rt.metrics.push(ev);
            }
            self.writer.flush();
            self.counters.trigger_log_dropped = self.writer.errors.log_dropped();
            return;
        }
        let c = &self.counters;
        eprintln!(
            "status {} frames ws={} preconf={} bytes={} slot={} triggers={} discards={} dup={} not_listed={} env(l/0/1)={}/{}/{} xmis={} hr={}/{}/{} gaps={} rec_drop={} rss={}kB",
            crate::streams::stamp_utc(unix_ns),
            c.frames_ws,
            c.frames_preconf,
            c.bytes_ws + c.bytes_preconf,
            c.last_slot,
            c.triggers,
            c.discards,
            c.duplicates,
            c.not_listed,
            c.envelope_legacy,
            c.envelope_v0,
            c.envelope_v1,
            c.xcheck_mismatches,
            c.holder_flag_checked,
            c.holder_flag_mismatch,
            c.holder_flag_unparsed,
            c.gaps,
            self.recorder_dropped(),
            max_rss_kb()
        );
    }
}



/// sha256 hex of a file's bytes (the header's follow-list sha).
pub fn sha256_hex_of(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// `Terminal` label helper for callers outside the pipeline.
pub fn terminal_label(t: &Terminal) -> String {
    t.label()
}

/// Which discards the 49(b) paper arm may value — a **decoding outage only**.
///
/// Decision 49(b) exists so the per-class default-size fallback is "adopted or dropped by numbers
/// rather than by argument", and the population those numbers must be measured on is the triggers
/// a *repaired decoder* would have traded.  The rest of the discard reasons are **classifications,
/// not outages**: they name a transaction that could never be entered at any fill, under any
/// decoding, and they are the majority of the rows — SPEC §11's Axiom baseline hour is
/// `non_sol_quote` 203 + `unknown` 10 of 332, and DECISIONS 50(b) measured those non-WSOL-quoted
/// curves as `TradeEvent.sol_amount == 0` on 487/487 with the quote mint never WSOL (0 of 544),
/// **"None is a tradable trigger"**.  Worse than useless: their `virtual_sol_reserves` are
/// denominated in the quote SPL token, so a 1 SOL paper fill priced off the curve cache produces a
/// `p_entry` in the wrong unit and a P&L that means nothing.
///
/// The excluded ones are counted under `late_default_untradable`, so the arm's denominator stays
/// auditable.
pub fn late_default_applies(why: DiscardReason) -> bool {
    use DiscardReason as D;
    match why {
        // the decoder went dark on a trade that a repaired decoder would have traded
        D::Unknown | D::SizeUnknown | D::AltUnknownTable | D::AltIndexOob | D::AltUnresolved | D::NoDedupKey => true,
        // `Envelope` and `ExactOut` are argued the other way and deliberately left OUT: an
        // unparseable envelope is not known to be a pump trade at all, and an exact-out form is a
        // refusal by design (the token amount is not in the bytes, decision 41) — both would be
        // read as "the fallback would have traded these", which is not established
        D::Envelope
        | D::NonWsolQuote
        | D::UsdcQuote
        | D::UsdcSettled
        | D::Inverted
        | D::TwoSided
        | D::NonCanonicalPool
        | D::LayoutDrift
        | D::PercentageSell
        | D::ExactOut
        | D::Router
        | D::SizeZero
        | D::UserNotListed
        | D::AltCoinFromTable => false,
    }
}

/// Reads the trigger log back as JSON values (tests, reports).
pub fn read_trigger_log(path: &Path) -> std::io::Result<Vec<serde_json::Value>> {
    let text = std::fs::read_to_string(path)?;
    Ok(text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
}

mod status;


/// Signatures recently seen, with bounded memory: a set plus an eviction queue.  `insert`
/// returns `true` when the signature was NOT seen before.  Keyed on the 64-byte signature.
pub const SIG_RING_CAP: usize = 65_536;

/// Where and when a signature's first copy was consumed (`Pipeline::seen_triggers`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sighting {
    pub stream: StreamId,
    pub recv_mono_ns: u64,
    /// `false` = a copy with no outcome that was logged and not decided: the first copy WITH an
    /// outcome decides (the outcome rule, 2026-10-03)
    pub decided: bool,
    /// held ONLY because its own cell is off (`hold_reason` "observe"): a later copy of the
    /// transaction in a cell that is on may still decide it; a sighting held for a per-lead
    /// reason waits for a copy with an outcome
    pub observe_only: bool,
}

/// A bounded signature → value map with `SigRing`'s eviction; it keeps the FIRST value stored
/// for a signature (the sighting that was acted on) and hands it back on every later copy.
pub struct SigMap<V> {
    map: std::collections::HashMap<[u8; 64], V>,
    order: std::collections::VecDeque<[u8; 64]>,
    cap: usize,
}

impl<V> SigMap<V> {
    pub fn new(cap: usize) -> Self {
        Self { map: std::collections::HashMap::with_capacity(cap.min(1 << 20)), order: std::collections::VecDeque::with_capacity(cap.min(1 << 20)), cap: cap.max(16) }
    }

    /// `None` = the signature is new and `v` is now stored; `Some(first)` = seen before, `v` is
    /// dropped and the stored value is returned.
    pub fn insert_or_get(&mut self, sig: &[u8; 64], v: V) -> Option<&V> {
        if self.map.contains_key(sig) {
            return self.map.get(sig);
        }
        self.map.insert(*sig, v);
        self.order.push_back(*sig);
        while self.order.len() > self.cap {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        None
    }

    pub fn get(&self, sig: &[u8; 64]) -> Option<&V> {
        self.map.get(sig)
    }

    pub fn get_mut(&mut self, sig: &[u8; 64]) -> Option<&mut V> {
        self.map.get_mut(sig)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

pub struct SigRing {
    set: std::collections::HashSet<[u8; 64]>,
    order: std::collections::VecDeque<[u8; 64]>,
    cap: usize,
}

impl SigRing {
    pub fn new(cap: usize) -> Self {
        Self { set: std::collections::HashSet::with_capacity(cap.min(1 << 20)), order: std::collections::VecDeque::with_capacity(cap.min(1 << 20)), cap: cap.max(16) }
    }

    /// `true` = new (inserted); `false` = already present.
    pub fn insert(&mut self, sig: &[u8; 64]) -> bool {
        if !self.set.insert(*sig) {
            return false;
        }
        self.order.push_back(*sig);
        while self.order.len() > self.cap {
            if let Some(old) = self.order.pop_front() {
                self.set.remove(&old);
            }
        }
        true
    }

    pub fn len(&self) -> usize {
        self.set.len()
    }

    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }
}

/// The recorder a record goes to: its own stream's, else the WebSocket's, LaserStream's or the
/// pre-confirmations', the first the run has.  2026-10-02 (DECISIONS 90): the fallback was the
/// WebSocket recorder only, and a LaserStream-backed run (every live config: `ws.enabled = false`)
/// has none, so the chain reads (kind 5), the follow-list snapshots (kind 6), the start-state
/// record and the leader-map records were dropped without a count and the run could not be
/// replayed (SPEC §11).  The replay merges every file of a run by receive stamp and handles a
/// record by its kind, never by the file it sits in, so a kind-5 record in the LaserStream file
/// replays as it would from its own.
fn recorder_for(own: StreamId, present: impl Fn(StreamId) -> bool) -> Option<StreamId> {
    [own, StreamId::Ws, StreamId::Laser, StreamId::Preconf, StreamId::Preproc, StreamId::Shred].into_iter().find(|s| present(*s))
}

#[cfg(test)]
mod recorder_for_tests {
    use super::recorder_for;
    use crate::types::StreamId;

    #[test]
    fn a_record_without_its_own_recorder_goes_to_the_first_one_the_run_has() {
        // a LaserStream-only live run: the chain reads ride the LaserStream file
        assert_eq!(recorder_for(StreamId::Rpc, |s| s == StreamId::Laser), Some(StreamId::Laser));
        // a run with the WebSocket recorder keeps the 2026-09 behaviour
        assert_eq!(recorder_for(StreamId::Rpc, |s| matches!(s, StreamId::Ws | StreamId::Laser)), Some(StreamId::Ws));
        // a stream with its own recorder keeps it
        assert_eq!(recorder_for(StreamId::Preconf, |s| matches!(s, StreamId::Ws | StreamId::Preconf)), Some(StreamId::Preconf));
        // pre-confirmations only (a probe config without LaserStream)
        assert_eq!(recorder_for(StreamId::Rpc, |s| s == StreamId::Preconf), Some(StreamId::Preconf));
        // a replay records nothing
        assert_eq!(recorder_for(StreamId::Rpc, |_| false), None);
    }
}

#[cfg(test)]
mod sig_ring_tests {
    use super::SigRing;

    #[test]
    fn a_signature_is_new_once_and_the_ring_is_bounded() {
        let mut r = SigRing::new(16);
        let mut s = [0u8; 64];
        assert!(r.insert(&s));
        assert!(!r.insert(&s), "the second feed's copy is not new");
        for i in 1..=40u8 {
            s[0] = i;
            assert!(r.insert(&s));
        }
        assert_eq!(r.len(), 16, "bounded");
        s[0] = 0;
        assert!(r.insert(&s), "evicted long ago → new again (harmless: a trigger is never that old)");
    }

    #[test]
    fn a_sig_map_keeps_the_first_sighting_and_is_bounded() {
        use super::{SigMap, Sighting};
        use crate::types::StreamId;
        let mut m: SigMap<Sighting> = SigMap::new(16);
        let mut s = [0u8; 64];
        let first = Sighting { stream: StreamId::Preconf, recv_mono_ns: 1_000, decided: true, observe_only: false };
        assert_eq!(m.insert_or_get(&s, first), None, "new: stored");
        let later = Sighting { stream: StreamId::Laser, recv_mono_ns: 9_000_000, decided: true, observe_only: false };
        assert_eq!(m.insert_or_get(&s, later), Some(&first), "the second feed's copy gets the FIRST sighting back");
        assert_eq!(m.insert_or_get(&s, later), Some(&first), "and so does a third");
        for i in 1..=40u8 {
            s[0] = i;
            assert_eq!(m.insert_or_get(&s, later), None);
        }
        assert_eq!(m.len(), 16, "bounded");
        s[0] = 0;
        assert_eq!(m.insert_or_get(&s, later), None, "evicted long ago → new again");
    }
}
