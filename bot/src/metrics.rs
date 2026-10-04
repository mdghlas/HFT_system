//! Metrics, the status line, the credit surface and the kill switch (bot/SPEC.md §9;
//! `bot/facts/runtime_and_safety.md` §4, §5).
//!
//! The contract, in one sentence: **nothing here may ever slow the thing it measures**.  Every
//! stage `try_push`es a fixed-size `Event` into a bounded MPSC ring; one thread drains it,
//! serialises and writes newline JSON to a NON-BLOCKING Unix socket; a full ring or an `EAGAIN`
//! drops the event and bumps a counter that the next `Status` reports.  The hot thread never
//! serialises, never logs and never blocks (`CLAUDE.md` §3.3 item 7).

use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::types::StreamId;

/// The socket schema (`runtime_and_safety.md:140`); the TUI refuses a newer major.
pub const EVENT_SCHEMA: u16 = 1;

// ------------------------------------------------------------------ the event enum (§9.1)

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamStat {
    pub stream: StreamId,
    pub messages: u64,
    pub bytes: u64,
    pub per_s: f64,
    pub gaps: u64,
    pub reconnects: u64,
    pub silent_ms: u64,
    pub slot: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListStat {
    pub entries: u32,
    pub wallets: u32,
    pub creators: u32,
    pub reloaded_s_ago: u64,
    pub stale: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TriggerStat {
    pub seen: u64,
    pub acted: u64,
    pub skipped: u64,
    pub discarded: u64,
    /// skip reason → count (the §11 join reads these names)
    pub by_reason: std::collections::BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CreditStat {
    pub total: f64,
    pub last_24h: f64,
    pub per_hour: f64,
    pub budget: u64,
    pub stopped: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CostStat {
    pub fees_sol: f64,
    pub tips_sol: f64,
    pub failed_copy_fees_sol: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PnlStat {
    pub hour_sol: f64,
    pub day_sol: f64,
    pub all_sol: f64,
}

/// One line on the socket (`runtime_and_safety.md:140-161`).  `paper` on `Position` and `shadow`
/// on `Hello`/`Status` are what let one TUI serve Phase 2 and Phase 4.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Event {
    Hello {
        schema: u16,
        bot_version: String,
        build_unix: u64,
        started_unix_ns: u64,
        shadow: bool,
        host: String,
        out_dir: String,
    },
    Status {
        uptime_s: u64,
        slot: u64,
        slot_age_ms: u64,
        kill_state: u8,
        shadow: bool,
        streams: Vec<StreamStat>,
        list: ListStat,
        triggers: TriggerStat,
        positions_open: u32,
        positions_paper: u32,
        intents_built: u64,
        credits: CreditStat,
        costs: CostStat,
        pnl: PnlStat,
        events_dropped: u64,
        last_error: String,
    },
    Trigger {
        lane: String,
        mint: String,
        slot: u64,
        lead: String,
        lead_txi: u32,
        first_seen: StreamId,
        recv_unix_ns: u64,
        terminal: String,
        side: String,
        size_lamports: u64,
        class: String,
        decision: String,
        intent_id: Option<u64>,
        risk_veto: Option<String>,
    },
    Intent {
        intent_id: u64,
        mint: String,
        template: String,
        copies: u8,
        unsigned_hash: String,
        deadline_slot: u64,
        nonce: Option<String>,
    },
    Position {
        id: u64,
        mint: String,
        state: String,
        slot: u64,
        tokens: u64,
        sol_in: u64,
        chunks_done: u8,
        paper: bool,
    },
    Alarm {
        level: u8,
        code: String,
        text: String,
        position: Option<u64>,
    },
    Error {
        unix_ns: u64,
        module: String,
        text: String,
    },
    Dropped {
        since_last: u64,
    },
}

// ------------------------------------------------------------------ the bounded ring

/// The producer half.  `push` NEVER blocks: a full ring drops the event and counts it.
#[derive(Debug, Clone)]
pub struct MetricsTx {
    tx: Option<SyncSender<Event>>,
    dropped: Arc<AtomicU64>,
    pushed: Arc<AtomicU64>,
}

impl MetricsTx {
    /// A sink that goes nowhere (replay, tests): still counts, never allocates a thread.
    pub fn disabled() -> MetricsTx {
        MetricsTx { tx: None, dropped: Arc::new(AtomicU64::new(0)), pushed: Arc::new(AtomicU64::new(0)) }
    }

    /// `try_push` — the only way an event leaves a stage.
    pub fn push(&self, ev: Event) -> bool {
        let Some(tx) = &self.tx else {
            self.pushed.fetch_add(1, Ordering::Relaxed);
            return true;
        };
        match tx.try_send(ev) {
            Ok(()) => {
                self.pushed.fetch_add(1, Ordering::Relaxed);
                true
            }
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn pushed(&self) -> u64 {
        self.pushed.load(Ordering::Relaxed)
    }
}

/// The consumer half, handed to the writer thread.
pub struct MetricsRx {
    rx: Receiver<Event>,
    dropped: Arc<AtomicU64>,
}

impl MetricsRx {
    pub fn recv_timeout(&self, d: std::time::Duration) -> Option<Event> {
        self.rx.recv_timeout(d).ok()
    }
}

/// A bounded ring of `capacity` events (`ops.metrics_ring`, default 8,192).
pub fn ring(capacity: usize) -> (MetricsTx, MetricsRx) {
    let (tx, rx) = sync_channel(capacity.max(1));
    let dropped = Arc::new(AtomicU64::new(0));
    (
        MetricsTx { tx: Some(tx), dropped: dropped.clone(), pushed: Arc::new(AtomicU64::new(0)) },
        MetricsRx { rx, dropped },
    )
}

// ------------------------------------------------------------------ the Unix-socket writer

/// The socket writer thread (SPEC §9.1): one client at a time, a second connection replaces the
/// first; `Hello` is the first line on every connection; a write that would block drops the
/// event and counts it.  If nothing is connected the events are discarded — "if the TUI
/// disconnects, the bot notices nothing" (`docs/ARCHITECTURE.md:121-122`).
pub struct SocketWriter {
    pub path: PathBuf,
    listener: UnixListener,
    client: Option<UnixStream>,
    hello: Event,
    pub written: u64,
    /// events dropped because the client could not take them — reported in `Dropped` and in
    /// `Status.events_dropped` (§9.1), never silently zero
    pub eagain: u64,
    /// the tail of a line the kernel only partly took; finished before the next event so the
    /// client only ever reads whole JSON lines
    partial: Vec<u8>,
}

impl SocketWriter {
    pub fn bind(path: &Path, hello: Event) -> std::io::Result<SocketWriter> {
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let listener = UnixListener::bind(path)?;
        listener.set_nonblocking(true)?;
        Ok(SocketWriter { path: path.to_path_buf(), listener, client: None, hello, written: 0, eagain: 0, partial: Vec::new() })
    }

    /// Accepts a pending connection, if any, and sends it `Hello`.
    pub fn poll_accept(&mut self) {
        while let Ok((stream, _)) = self.listener.accept() {
            let _ = stream.set_nonblocking(true);
            self.client = Some(stream);
            // a new client starts at a line boundary: the old one's owed tail is not its business
            self.partial.clear();
            let hello = self.hello.clone();
            self.write(&hello);
        }
    }

    /// Writes one event; a would-block or a broken pipe never blocks and never panics.
    ///
    /// The transport is newline JSON, **one `Event` per line** (§9.1), so the client must never
    /// see half a line.  `write_all` cannot give that: on a non-blocking socket it returns
    /// `WouldBlock` *after* the bytes the kernel already took are in the stream, and the next
    /// event's text then continues a truncated object — the client's framing is broken for the
    /// rest of the connection, not just for the dropped event.  So: finish the remainder of the
    /// previous line first, and never START a line that cannot be finished.
    pub fn write(&mut self, ev: &Event) -> bool {
        let Some(c) = self.client.as_mut() else { return false };
        // 1. drain what is left of an interrupted line before anything new is offered
        if !self.partial.is_empty() {
            let mut off = 0usize;
            let mut gone = false;
            while off < self.partial.len() {
                match c.write(&self.partial[off..]) {
                    Ok(0) => break,
                    Ok(n) => off += n,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => {
                        gone = true;
                        break;
                    }
                }
            }
            if gone {
                self.client = None;
                self.partial.clear();
                return false;
            }
            self.partial.drain(..off);
            if !self.partial.is_empty() {
                // still behind: drop this event whole (counted), never interleave it
                self.eagain += 1;
                return false;
            }
        }
        let Some(c) = self.client.as_mut() else { return false };
        let Ok(mut line) = serde_json::to_vec(ev) else { return false };
        line.push(b'\n');
        let mut off = 0usize;
        loop {
            if off == line.len() {
                self.written += 1;
                return true;
            }
            match c.write(&line[off..]) {
                Ok(0) => {
                    self.client = None;
                    return false;
                }
                Ok(n) => off += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    self.eagain += 1;
                    if off > 0 {
                        // the kernel took a prefix: the REST is owed, or the client sees a
                        // truncated object.  It is finished on the next call.
                        self.partial.extend_from_slice(&line[off..]);
                    }
                    return false;
                }
                Err(_) => {
                    // the client went away: forget it and keep running
                    self.client = None;
                    self.partial.clear();
                    return false;
                }
            }
        }
    }

    pub fn has_client(&self) -> bool {
        self.client.is_some()
    }
}

impl Drop for SocketWriter {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Runs the writer until `stop`.  Drains the ring, reports its own losses as `Dropped`.
pub fn run_socket_writer(mut w: SocketWriter, rx: MetricsRx, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut last_dropped = 0u64;
        while !stop.load(Ordering::Relaxed) {
            w.poll_accept();
            if let Some(ev) = rx.recv_timeout(std::time::Duration::from_millis(100)) {
                w.write(&ev);
            }
            // §9.1: the drops the ring lost AND the ones the socket itself could not take
            let d = rx.dropped.load(Ordering::Relaxed) + w.eagain;
            if d != last_dropped && w.has_client() {
                let since = d.saturating_sub(last_dropped);
                last_dropped = d;
                w.write(&Event::Dropped { since_last: since });
            }
        }
    })
}

// ------------------------------------------------------------------ the kill switch (§9.4)

pub const KILL_NONE: u8 = 0;
pub const KILL_KILL: u8 = 1;
pub const KILL_HALT: u8 = 2;

/// `<out_dir>/KILL` (no new intents; exits continue) and `<out_dir>/HALT` (also no sells).  A
/// side thread polls every 100 ms into an `AtomicU8`; the hot thread does ONE relaxed load per
/// decision — no syscall on the hot path.
#[derive(Debug)]
pub struct KillSwitch {
    pub state: Arc<AtomicU8>,
    pub out_dir: PathBuf,
}

impl KillSwitch {
    pub fn new(out_dir: &Path) -> KillSwitch {
        KillSwitch { state: Arc::new(AtomicU8::new(KILL_NONE)), out_dir: out_dir.to_path_buf() }
    }

    /// One poll (also used by the tests, so nothing sleeps in them).
    pub fn poll_once(&self) -> u8 {
        let v = if self.out_dir.join("HALT").exists() {
            KILL_HALT
        } else if self.out_dir.join("KILL").exists() {
            KILL_KILL
        } else {
            KILL_NONE
        };
        self.state.store(v, Ordering::Relaxed);
        v
    }

    pub fn get(&self) -> u8 {
        self.state.load(Ordering::Relaxed)
    }

    /// The brake files present in `out_dir`, HALT first (the stronger brake), each with the
    /// reason its writer put in it — what the start-up rule and `check-config` read (review J5,
    /// 2026-10-03).  A file that cannot be read as text is still a brake: its reason reads empty.
    pub fn brake_files(out_dir: &Path) -> Vec<BrakeFile> {
        ["HALT", "KILL"]
            .into_iter()
            .filter_map(|name| {
                let path = out_dir.join(name);
                path.exists().then(|| BrakeFile { name, reason: std::fs::read_to_string(&path).map(|s| s.trim().to_string()).unwrap_or_default(), path })
            })
            .collect()
    }

    /// Writes `<out_dir>/KILL` with `text` only where no KILL is (created exclusively): an
    /// operator's, the guard's or a drain's KILL is never overwritten.  `Ok(true)` = this call
    /// wrote it.  The stall watchdog's way in (review 2026-10-03); the poller sees the file at once.
    pub fn place_kill_if_absent(out_dir: &Path, text: &str) -> std::io::Result<bool> {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(out_dir.join("KILL")) {
            Ok(mut f) => {
                f.write_all(text.as_bytes())?;
                let _ = f.sync_all();
                Ok(true)
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Removes `<out_dir>/KILL` only while its first line starts with `marker` — the KILL its
    /// writer placed.  Any other KILL stays: the operator's, the guard's, a drain's, one written
    /// over the writer's own, one that is not text.  (A KILL written between the read and the
    /// removal is the one case this cannot see: a window of microseconds.)
    pub fn lift_kill_if_marked(out_dir: &Path, marker: &str) -> std::io::Result<KillLift> {
        let path = out_dir.join("KILL");
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(KillLift::Absent),
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => return Ok(KillLift::NotOurs),
            Err(e) => return Err(e),
        };
        if !text.lines().next().is_some_and(|l| l.starts_with(marker)) {
            return Ok(KillLift::NotOurs);
        }
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(KillLift::Lifted),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(KillLift::Absent),
            Err(e) => Err(e),
        }
    }

    /// The poller thread (100 ms, `runtime_and_safety.md:41`).
    pub fn spawn(&self, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
        let state = self.state.clone();
        let dir = self.out_dir.clone();
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let v = if dir.join("HALT").exists() {
                    KILL_HALT
                } else if dir.join("KILL").exists() {
                    KILL_KILL
                } else {
                    KILL_NONE
                };
                state.store(v, Ordering::Relaxed);
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        })
    }
}

/// What `KillSwitch::lift_kill_if_marked` found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillLift {
    /// the writer's own KILL, removed
    Lifted,
    /// a KILL somebody else wrote (or wrote over the writer's own): left in place
    NotOurs,
    /// no KILL (removed by hand)
    Absent,
}

/// One brake file found in the kill-switch folder (review J5, 2026-10-03).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrakeFile {
    /// `"HALT"` or `"KILL"`
    pub name: &'static str,
    pub path: PathBuf,
    /// the file's content, trimmed: the reason its writer gave (empty for a bare `touch`)
    pub reason: String,
}

/// The start-up rule for the brake files (review J5, 2026-10-03).  Every drain writes
/// `<paths.out_dir>/KILL` ("drain: …") and nothing removed it, so the next LIVE run passed every
/// check and then bought nothing; the bot's own stops (`seeded_in_use`, `guard_template_bug`, the
/// stall watchdog) leave one too.  LIVE (`shadow == false`): refused while KILL or HALT is there,
/// the error naming each file and its reason — the operator reads why, settles it, removes the
/// file.  Shadow: the files are returned for the caller's loud warning and the run starts KILLed
/// or HALTed.
pub fn brakes_at_start(out_dir: &Path, shadow: bool) -> Result<Vec<BrakeFile>, String> {
    let found = KillSwitch::brake_files(out_dir);
    if shadow || found.is_empty() {
        return Ok(found);
    }
    let named: Vec<String> = found.iter().map(|b| format!("{} ({})", b.path.display(), if b.reason.is_empty() { "no reason written" } else { b.reason.as_str() })).collect();
    Err(format!("a live run refuses to start over a brake file: {} — read why it was written, settle it, then remove the file", named.join("; ")))
}

// ------------------------------------------------------------------ the status line (§9.2)

/// Everything the once-a-minute line prints (`runtime_and_safety.md:184-191`).  A `grep status`
/// over the log reconstructs the run, so the SHAPE is part of the contract.
#[derive(Debug, Clone, Default)]
pub struct Status {
    pub shadow: bool,
    pub kill_state: u8,
    pub credit_stop: bool,
    pub uptime_s: u64,
    pub slot: u64,
    pub slot_age_ms: u64,
    pub streams: Vec<StreamStat>,
    pub list: Option<ListStat>,
    pub triggers: TriggerStat,
    pub positions_open: u32,
    pub positions_paper: u32,
    pub intents_built: u64,
    pub credits: CreditStat,
    pub costs: CostStat,
    pub pnl: PnlStat,
    pub events_dropped: u64,
    pub last_error: String,
    /// `-` on the WS-only plan (the hit rate needs the backbone as ground truth)
    pub preconf_hit: Option<f64>,
    /// §9.2's "discards per terminal": §11's gated `detector discards` row needs the HOURLY
    /// signal, so it must be on the minute line and not only in the end-of-run counters file —
    /// a layout break mid-run is otherwise invisible until the run ends
    pub discards_by_terminal: BTreeMap<String, u64>,
    /// §9.2's "tier-2 mismatches" (§4.5's cross-check)
    pub xcheck_mismatches: u64,
    /// `(checked, mismatched, unparsed)` for the `is_holder_reward` parse against the mint's own
    /// `CreateEvent` (`bot/facts/holder_rewards.md` §4(2) item 2; DECISIONS 52).  A non-zero
    /// middle figure means the `create_v2` argument layout moved and a lane-C buy off the
    /// pre-confirmation feed would derive the wrong `creator_vault`.
    pub holder_flag: (u64, u64, u64),
}

fn hms(s: u64) -> String {
    format!("{}h{:02}m{:02}s", s / 3600, (s % 3600) / 60, s % 60)
}

impl Status {
    /// The line.  Field order and separators are binding (§9.2).
    pub fn render(&self) -> String {
        let mut s = String::with_capacity(512);
        s.push_str("status");
        s.push_str(if self.shadow { " SHADOW" } else { " LIVE" });
        match self.kill_state {
            KILL_KILL => s.push_str(" KILL"),
            KILL_HALT => s.push_str(" HALT"),
            _ => {}
        }
        if self.credit_stop {
            s.push_str(" CREDIT STOP");
        }
        s.push_str(&format!(" | up {} | slot {} age {:.1}s", hms(self.uptime_s), self.slot, self.slot_age_ms as f64 / 1000.0));
        for st in &self.streams {
            // §9.2: "per-stream rates/**gaps/reconnects/silence**"
            s.push_str(&format!(" | {} {:.1} msg/s gaps {} reconn {} silent {:.1}s", st.stream.label(), st.per_s, st.gaps, st.reconnects, st.silent_ms as f64 / 1000.0));
        }
        match self.preconf_hit {
            Some(h) => s.push_str(&format!(" | hit {h:.2}")),
            None => s.push_str(" | hit -"),
        }
        match &self.list {
            Some(l) => s.push_str(&format!(
                " | list {} (w {} c {}) reloaded {}s ago{}",
                l.entries,
                l.wallets,
                l.creators,
                l.reloaded_s_ago,
                if l.stale { " STALE" } else { "" }
            )),
            None => s.push_str(" | list -"),
        }
        let by: Vec<String> = self.triggers.by_reason.iter().map(|(k, v)| format!("{k} {v}")).collect();
        s.push_str(&format!(
            " | triggers seen {} acted {} skipped {} ({})",
            self.triggers.seen,
            self.triggers.acted,
            self.triggers.skipped,
            by.join(" ")
        ));
        // §9.2: "discards per terminal, tier-2 mismatches" — §11's gated detector-discards row
        // reads them per hour off this line
        let dis: Vec<String> = self.discards_by_terminal.iter().map(|(k, v)| format!("{k} {v}")).collect();
        s.push_str(&format!(" | discards {} ({}) | xmis {}", self.triggers.discarded, dis.join(" "), self.xcheck_mismatches));
        // `hr <checked>/<mismatch>/<unparsed>` — the holder-reward parse check
        s.push_str(&format!(" | hr {}/{}/{}", self.holder_flag.0, self.holder_flag.1, self.holder_flag.2));
        s.push_str(&format!(" | positions open {} paper {} | intents built {}", self.positions_open, self.positions_paper, self.intents_built));
        s.push_str(&format!(
            " | fees {:.4} tips {:.4} failed {:.4} SOL",
            self.costs.fees_sol, self.costs.tips_sol, self.costs.failed_copy_fees_sol
        ));
        s.push_str(&format!(
            " | credits {:.0} (24h {:.0}, {:.0}/h)",
            self.credits.total, self.credits.last_24h, self.credits.per_hour
        ));
        s.push_str(&format!(" | pnl 1h {:+.3} 24h {:+.3} all {:+.3} SOL", self.pnl.hour_sol, self.pnl.day_sol, self.pnl.all_sol));
        s.push_str(&format!(" | events dropped {}", self.events_dropped));
        s.push_str(&format!(" | last error: {}", if self.last_error.is_empty() { "-" } else { &self.last_error }));
        s
    }

    /// The same content as a socket `Status` event.
    pub fn to_event(&self) -> Event {
        Event::Status {
            uptime_s: self.uptime_s,
            slot: self.slot,
            slot_age_ms: self.slot_age_ms,
            kill_state: self.kill_state,
            shadow: self.shadow,
            streams: self.streams.clone(),
            list: self.list.clone().unwrap_or(ListStat { entries: 0, wallets: 0, creators: 0, reloaded_s_ago: 0, stale: false }),
            triggers: self.triggers.clone(),
            positions_open: self.positions_open,
            positions_paper: self.positions_paper,
            intents_built: self.intents_built,
            credits: self.credits.clone(),
            costs: self.costs.clone(),
            pnl: self.pnl.clone(),
            events_dropped: self.events_dropped,
            last_error: self.last_error.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hft-metrics-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("mkdir");
        d
    }

    fn an_event(i: u64) -> Event {
        Event::Alarm { level: 1, code: format!("c{i}"), text: "t".into(), position: None }
    }

    #[test]
    fn ring_full_drops_and_counts() {
        let (tx, rx) = ring(4);
        for i in 0..4 {
            assert!(tx.push(an_event(i)), "the first {i} fit");
        }
        // the ring is full: every further push is dropped and counted, and NOTHING blocks
        let t0 = std::time::Instant::now();
        for i in 4..1_000 {
            assert!(!tx.push(an_event(i)));
        }
        assert!(t0.elapsed() < std::time::Duration::from_secs(1), "push never blocks");
        assert_eq!(tx.dropped(), 996);
        assert_eq!(tx.pushed(), 4);
        // draining makes room again
        assert!(rx.recv_timeout(std::time::Duration::from_millis(10)).is_some());
        assert!(tx.push(an_event(9_999)));
    }

    #[test]
    fn socket_eagain_never_blocks() {
        let dir = tmp_dir("sock");
        let sock = dir.join("hft-bot.sock");
        let hello = Event::Hello {
            schema: EVENT_SCHEMA,
            bot_version: "test".into(),
            build_unix: 0,
            started_unix_ns: 0,
            shadow: true,
            host: "h".into(),
            out_dir: dir.display().to_string(),
        };
        let mut w = SocketWriter::bind(&sock, hello).expect("bind");
        // with no client, a write is a no-op — it never blocks and never errors
        assert!(!w.write(&an_event(0)));
        let client = UnixStream::connect(&sock).expect("connect");
        w.poll_accept();
        assert!(w.has_client());
        // the first line on the connection is Hello
        let mut r = BufReader::new(client.try_clone().expect("clone"));
        let mut line = String::new();
        r.read_line(&mut line).expect("hello");
        assert!(line.contains("\"ev\":\"hello\""), "{line}");
        assert!(line.contains(&format!("\"schema\":{EVENT_SCHEMA}")));
        // a client that never reads fills the socket buffer: the writer drops, counts, and the
        // whole loop stays under a second for thousands of events
        drop(r);
        let t0 = std::time::Instant::now();
        for i in 0..20_000 {
            w.write(&an_event(i));
        }
        assert!(t0.elapsed() < std::time::Duration::from_secs(2), "the writer never blocked: {:?}", t0.elapsed());
        assert!(w.eagain > 0 || w.written == 20_000, "either it all fit, or the overflow was counted (eagain {})", w.eagain);
        // §9.1: the client only ever reads WHOLE JSON lines.  `write_all` used to leave the bytes
        // the kernel had already taken in the stream on `WouldBlock`, so the next event continued
        // a truncated object and the client's framing was broken for the rest of the connection.
        let c2 = client.try_clone().expect("clone");
        // a short read timeout: the writer is still connected, so the stream never reaches EOF —
        // the test reads what the kernel buffered and stops
        c2.set_read_timeout(Some(std::time::Duration::from_millis(200))).expect("timeout");
        let mut r = BufReader::new(c2);
        let mut lines = 0usize;
        let mut buf = String::new();
        while let Ok(n) = r.read_line(&mut buf) {
            if n == 0 || !buf.ends_with('\n') {
                break;
            }
            serde_json::from_str::<Event>(buf.trim_end()).unwrap_or_else(|e| panic!("line {lines} is not whole JSON: {e}: {buf}"));
            lines += 1;
            buf.clear();
        }
        assert!(lines > 0, "the client read at least one whole event");
        drop(r);
        drop(client);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kill_file_seen_within_100ms() {
        let dir = tmp_dir("kill");
        let ks = KillSwitch::new(&dir);
        let stop = Arc::new(AtomicBool::new(false));
        let h = ks.spawn(stop.clone());
        assert_eq!(ks.get(), KILL_NONE);
        std::fs::write(dir.join("KILL"), b"").expect("touch");
        let t0 = std::time::Instant::now();
        while ks.get() != KILL_KILL && t0.elapsed() < std::time::Duration::from_millis(1_000) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(ks.get(), KILL_KILL, "the KILL file was seen");
        assert!(t0.elapsed() < std::time::Duration::from_millis(400), "within a poll interval: {:?}", t0.elapsed());
        // HALT wins over KILL
        std::fs::write(dir.join("HALT"), b"").expect("touch");
        let t0 = std::time::Instant::now();
        while ks.get() != KILL_HALT && t0.elapsed() < std::time::Duration::from_millis(1_000) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(ks.get(), KILL_HALT);
        // and removing both clears it
        std::fs::remove_file(dir.join("HALT")).expect("rm");
        std::fs::remove_file(dir.join("KILL")).expect("rm");
        assert_eq!(ks.poll_once(), KILL_NONE);
        stop.store(true, Ordering::Relaxed);
        let _ = h.join();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review J5 (2026-10-03): every drain writes `<paths.out_dir>/KILL` ("drain: …"), and so do
    /// the bot's own stops; nothing removed it, so the next LIVE run passed every check and then
    /// bought nothing.  A live start refuses while KILL or HALT is there, naming the file and its
    /// reason; a shadow start goes on, the files listed for its warning; check-config lists them.
    #[test]
    fn a_live_start_refuses_over_a_brake_file() {
        let dir = tmp_dir("brakes");
        assert_eq!(brakes_at_start(&dir, false), Ok(Vec::new()), "no brake file: a live run starts");
        std::fs::write(dir.join("KILL"), "drain: credit budget reached\n").expect("write");
        let e = brakes_at_start(&dir, false).expect_err("a live run refuses over a KILL file");
        assert!(e.contains(&dir.join("KILL").display().to_string()) && e.contains("drain: credit budget reached"), "the path and the reason: {e}");
        let found = brakes_at_start(&dir, true).expect("a shadow run starts");
        assert_eq!(found, vec![BrakeFile { name: "KILL", path: dir.join("KILL"), reason: "drain: credit budget reached".into() }], "listed for the warning");
        // a bare `touch HALT` refuses too, and is listed first
        std::fs::write(dir.join("HALT"), b"").expect("touch");
        let e = brakes_at_start(&dir, false).expect_err("HALT refuses");
        assert!(e.contains(&dir.join("HALT").display().to_string()), "{e}");
        let names: Vec<&str> = KillSwitch::brake_files(&dir).iter().map(|b| b.name).collect();
        assert_eq!(names, vec!["HALT", "KILL"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The stall watchdog's KILL protocol (review 2026-10-03): placed only where no KILL is,
    /// lifted only while its first line is still the writer's own.
    #[test]
    fn a_kill_is_placed_only_where_none_is_and_lifted_only_by_its_writer() {
        let dir = tmp_dir("owned-kill");
        assert_eq!(KillSwitch::lift_kill_if_marked(&dir, "w:").expect("lift"), KillLift::Absent);
        assert!(KillSwitch::place_kill_if_absent(&dir, "w: stalled\nmore\n").expect("place"));
        assert_eq!(KillSwitch::new(&dir).poll_once(), KILL_KILL, "the poller sees it");
        assert!(!KillSwitch::place_kill_if_absent(&dir, "w: again\n").expect("place"), "one KILL at a time");
        assert_eq!(std::fs::read_to_string(dir.join("KILL")).expect("read"), "w: stalled\nmore\n");
        assert_eq!(KillSwitch::lift_kill_if_marked(&dir, "w:").expect("lift"), KillLift::Lifted);
        assert!(!dir.join("KILL").exists());
        // somebody else's: never overwritten, never lifted (the marker on a later line is not the writer's)
        std::fs::write(dir.join("KILL"), "operator: stop\nw: quoted\n").expect("write");
        assert!(!KillSwitch::place_kill_if_absent(&dir, "w: stalled\n").expect("place"));
        assert_eq!(KillSwitch::lift_kill_if_marked(&dir, "w:").expect("lift"), KillLift::NotOurs);
        assert_eq!(std::fs::read_to_string(dir.join("KILL")).expect("read"), "operator: stop\nw: quoted\n");
        // an empty KILL (a bare `touch`) is the operator's too
        std::fs::write(dir.join("KILL"), b"").expect("touch");
        assert_eq!(KillSwitch::lift_kill_if_marked(&dir, "w:").expect("lift"), KillLift::NotOurs);
        assert!(dir.join("KILL").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_line_grep_shape() {
        let mut s = Status {
            shadow: true,
            uptime_s: 3_723,
            slot: 447_583_873,
            slot_age_ms: 300,
            positions_open: 2,
            positions_paper: 2,
            intents_built: 37,
            ..Status::default()
        };
        s.streams.push(StreamStat { stream: StreamId::Ws, messages: 100, bytes: 10_000, per_s: 63.6, gaps: 0, reconnects: 0, silent_ms: 1_500, slot: 1 });
        s.list = Some(ListStat { entries: 500, wallets: 412, creators: 88, reloaded_s_ago: 840, stale: false });
        s.triggers.discarded = 716;
        s.discards_by_terminal.insert("axiom".into(), 119);
        s.xcheck_mismatches = 0;
        s.pnl.hour_sol = 0.25;
        s.pnl.day_sol = 1.5;
        s.triggers.seen = 8_412;
        s.triggers.acted = 37;
        s.triggers.skipped = 8_375;
        s.triggers.by_reason.insert("class_no_act".into(), 6_100);
        let line = s.render();
        // the shape a `grep status` depends on
        assert!(line.starts_with("status SHADOW | up 1h02m03s | slot 447583873 age 0.3s"), "{line}");
        assert!(line.contains("| ws 63.6 msg/s gaps 0 reconn 0 silent 1.5s"), "{line}");
        assert!(line.contains("| hit -"), "the hit rate prints - on the WS-only plan");
        assert!(line.contains("| list 500 (w 412 c 88) reloaded 840s ago"), "{line}");
        assert!(line.contains("| triggers seen 8412 acted 37 skipped 8375 (class_no_act 6100)"), "{line}");
        // §9.2's discards-per-terminal and tier-2 mismatches, which §11's gated row reads hourly
        assert!(line.contains("| discards 716 (axiom 119) | xmis 0"), "{line}");
        assert!(line.contains("| positions open 2 paper 2 | intents built 37"), "{line}");
        assert!(line.contains("| pnl 1h +0.250 24h +1.500"), "{line}");
        assert!(line.contains("| credits "), "{line}");
        assert!(line.contains("| events dropped 0"), "{line}");
        assert!(line.ends_with("| last error: -"), "{line}");
        // the flags
        s.kill_state = KILL_HALT;
        s.credit_stop = true;
        assert!(s.render().starts_with("status SHADOW HALT CREDIT STOP |"));
        // and the same content round-trips as a socket event
        let json = serde_json::to_string(&s.to_event()).expect("json");
        assert!(json.contains("\"ev\":\"status\""));
        let back: Event = serde_json::from_str(&json).expect("round trip");
        assert!(matches!(back, Event::Status { .. }));
    }

    /// SPEC §10.10: a failing request against a URL that CARRIES the fixture key, then a grep of
    /// every output the run makes — the error string, the kind-5 record, the socket line and the
    /// status line — for the key.
    #[test]
    fn api_key_never_in_logs_or_records() {
        use crate::config::{redact_err, ApiKey};
        use crate::streams::rpc::{CreditMeter, RpcClient, RpcMethod};
        const FIXTURE_KEY: &str = "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0";
        let dir = tmp_dir("leak");
        // a refused local port: the request cannot succeed, and its error carries the URL
        let (rec_tx, rec_rx) = sync_channel(16);
        let client = RpcClient::new("http://127.0.0.1:1", ApiKey::test_key(FIXTURE_KEY), Some(rec_tx)).expect("client");
        let meter = CreditMeter::new();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("rt");
        let err = rt.block_on(async { client.call(&RpcMethod::GetBalance { pubkey: crate::wire::PUMP }, &meter, (1, 1)).await });
        let err_text = match err {
            Err(e) => e.to_string(),
            Ok(v) => panic!("the refused port must fail, got {v}"),
        };
        assert!(!err_text.contains(FIXTURE_KEY), "the transport error leaked the key: {err_text}");
        assert!(!format!("{client:?}").contains(FIXTURE_KEY), "Debug leaked the key");
        assert!(!redact_err(&err_text, Some(FIXTURE_KEY)).contains(FIXTURE_KEY));
        // every recorded kind-5 pair
        let mut records = String::new();
        while let Ok(r) = rec_rx.try_recv() {
            records.push_str(&String::from_utf8_lossy(&r.payload));
        }
        assert!(!records.contains(FIXTURE_KEY), "a kind-5 record leaked the key");
        // every socket line and the status line
        let sock = dir.join("s.sock");
        let hello = Event::Hello {
            schema: EVENT_SCHEMA,
            bot_version: "test".into(),
            build_unix: 0,
            started_unix_ns: 0,
            shadow: true,
            host: "h".into(),
            out_dir: dir.display().to_string(),
        };
        let mut w = SocketWriter::bind(&sock, hello).expect("bind");
        let client_sock = UnixStream::connect(&sock).expect("connect");
        w.poll_accept();
        w.write(&Event::Error { unix_ns: 1, module: "rpc".into(), text: redact_err(&err_text, Some(FIXTURE_KEY)) });
        drop(w);
        let mut got = String::new();
        let mut r = BufReader::new(client_sock);
        for _ in 0..2 {
            let mut l = String::new();
            if r.read_line(&mut l).unwrap_or(0) == 0 {
                break;
            }
            got.push_str(&l);
        }
        assert!(!got.is_empty(), "the socket carried something");
        assert!(!got.contains(FIXTURE_KEY), "the socket leaked the key: {got}");
        let mut s = Status { shadow: true, last_error: redact_err(&err_text, Some(FIXTURE_KEY)), ..Status::default() };
        s.list = Some(ListStat { entries: 0, wallets: 0, creators: 0, reloaded_s_ago: 0, stale: false });
        assert!(!s.render().contains(FIXTURE_KEY), "the status line leaked the key");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
