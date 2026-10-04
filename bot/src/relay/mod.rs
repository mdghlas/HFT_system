//! The relay client — the `live` feature's ONLY network sender (SPEC §0, §6.6; DECISIONS 53, 59,
//! 77).  Written 2026-09-21; the dispatch rebuilt 2026-09-30 (`docs/NEXT_SESSION.md` step 3A,
//! `bot/plan_2026-09-30/S2_send_path.md` C3).  Until this module existed, `live = []` and
//! `mode.shadow = false` was a fatal config error; a shadow run has never linked it and never will
//! (`ShadowSender` is the default).
//!
//! **Shape.** One `LiveSender` holds one *lane* per relay named in the engine's `landing.relays`.
//! `Sender::send` — the hot-path call, made once per copy right after signing — does exactly one
//! thing: a non-blocking `try_send` of the signed bytes into that lane's bounded tokio queue, and
//! returns `Sent` or `Failed`.  It never waits on a socket, never allocates beyond the one copy of
//! the ~1.2 KB wire bytes, and never learns the relay's answer.  That is the ONE hand-off: the
//! lane's worker task takes the job off the queue and spawns **one task per copy** (bounded by
//! `LaneCfg::in_flight`), so two copies on one lane are on the wire together instead of the second
//! waiting for the first copy's reply (the trial's lanes waited 4–42 ms per copy, `S2_send_path.md`
//! §0).  Every outcome — accepted / rejected / transport error, with the three moments of the copy
//! — goes to `relay_log_<stamp>.jsonl` and to per-lane counters.  Inclusion is the backbone's
//! business (LaserStream), not the relay's.
//!
//! **Stamps** (`RelayOutcome`; step 2 item 1 of `docs/NEXT_SESSION.md`): `queued` when `send()`
//! pushed the copy, `wire` when the bytes were handed to the transport (QUIC: immediately before
//! `write_all` on the stream; HTTP: immediately before the POST — reqwest exposes no socket-write
//! hook, so a cold connection's TCP/TLS handshake sits inside `rtt_us`; keeping the lanes warm
//! between intents is `warm.rs`), `reply` when the relay answered or the attempt failed.  All three on the
//! process's monotonic clock (`streams::LiveClock`, the base the trigger's `recv_mono_ns` is on,
//! so receive→queued→wire→reply is a chain of subtractions) and in unix ns for the vendor.
//!
//! **Warm lanes** (2026-09-30, step 3A part 2, `warm.rs`, DECISIONS 78): between jobs the worker
//! keeps its transport warm — Helius Sender's `GET /ping` once at start and whenever the lane has
//! been idle for 5 s (its own guidance), the pooled HTTP connections never dropped from our side,
//! quinn's keep-alive on node1 with a background connect at start and whenever the connection is
//! missing.  A warm action is its own task, never awaited in the loop and never on the hot thread;
//! each one that touched the network is a `kind: "ping"` line in the same log, so a lane's cold-start
//! cost and its warm round trip are both on record.  Since 2026-10-02 (DECISIONS 88) an HTTP lane
//! warms `WarmCfg::connections` connections a tick (that many pings at once), so a copy sent while
//! another copy of the lane is still on the wire finds a warm connection too; and the runtime may
//! have several worker threads (`spawn_dedicated_threads`, `landing.relay_threads`).
//!
//! **Why fire-and-forget is correct here** (SPEC §6.6, `SPEC_CORE.md:252`): every BUY copy of an
//! intent carries the same durable nonce, so the first copy any relay lands advances it and every
//! other copy is dropped at validation for free.  There is nothing to do with a relay's reply
//! except record it — and record it we must, because the landing test is judged **per relay**
//! (`docs/LANDING_TEST_CRITERION.md` §4: "Ĉ and fₖ are also reported per landing relay").
//!
//! **Three transports, from the providers' own pages, re-read at wiring time (rule 53(d)):**
//! * Helius Sender — `POST http://fra-sender.helius-rpc.com/fast`, JSON-RPC `sendTransaction`,
//!   base64, `skipPreflight: true`, `maxRetries: 0`; a tip transfer AND a priority fee are both
//!   mandatory and both are already in the transaction; no key at the default 50 TPS.
//! * Jito — `POST https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/transactions`,
//!   JSON-RPC `sendTransaction`, `params: [tx_b64, {"encoding": "base64"}]`; **1 request per second
//!   per IP** — a multicast is a burst, so a lane that would exceed its limit DROPS the copy
//!   (`rate_limited`) rather than queue a copy that will be stale by the time it may go.
//! * node1 — QUIC to `fra.node1.me:16666` (DECISIONS 59(b)): one connection, authenticated once
//!   with the raw 16-byte account UUID on the first bidirectional stream (server answers one byte,
//!   `0` = ok, five-second timeout), then one bidirectional stream per transaction carrying the raw
//!   bincode bytes with no length prefix, terminated by `finish()`; the reply is a 6-byte header
//!   (`u16` status big-endian, `u32` body length big-endian) then UTF-8.  5 TPS for our account since 2026-10-01 (2 at the free default).  The
//!   connection is shared by every copy in flight; a copy that finds it closed reconnects and
//!   re-sends once inside its own task (`quic.rs`).
//!
//! **Secrets.** The node1 UUID comes from the environment (`NODE1_API_KEY`) and appears in no log,
//! no error string and no record — every error is passed through `config::redact` first.  Helius
//! Sender needs no key at the default tier; if a `SENDER_API_KEY` is set it is appended as the
//! documented query parameter and redacted the same way.
//!
//! **What this module does NOT do**, deliberately: retry a rejected copy (the intent's other
//! copies and the on-chain guard are the retry — the one QUIC re-send is for a copy the relay
//! never received), re-sign anything, read the chain, or block.  Layout: this file holds the
//! sender, the lanes, the worker and the log; `http.rs` the JSON-RPC lane; `quic.rs` the node1
//! lane with its certificate pin and the operator probes; `warm.rs` the warm-up and its config;
//! `tests.rs` the tests; `probe.rs` the stale-nonce lane probe, which sends through the same
//! `http.rs` / `quic.rs` lanes outside the sender (its own pacing, no queue, no bucket).

mod http;
/// the stale-nonce lane probe (`hft-bot probe-lanes`, review 2026-10-03, built 2026-10-04): a BUY
/// copy that can never land, through every lane of a live config — no SOL
pub mod probe;
mod quic;
#[cfg(test)]
mod tests;
mod warm;
/// lane construction from the config and the burst plan (step 3A part 3, 2026-09-30)
pub mod wire;

pub use quic::{parse_uuid, quic_auth_probe, quic_pin_probe, PinnedCert};
pub use warm::{ping_url, Ping, PingMethod, WarmCfg};

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::mpsc as amp;

use crate::config::{redact, ApiKey};
use crate::landing::{CopyRecord, Intent, SendOutcome, Sender};
use crate::streams::LiveClock;

/// How many copies a lane's queue holds before `send` reports `Failed("queue_full")`.  The queue
/// only ever backs up if the worker is slower than the multicast; 64 is a whole minute of intents
/// at the observed act rate, so a full queue is a dead worker, not congestion.
pub const LANE_QUEUE: usize = 64;

/// How many copies one lane has on the wire at once (`LaneCfg::in_flight`'s default).  A copy
/// that finds the bound full is DROPPED and counted (`in_flight_full`), like a rate-limited one:
/// eight copies stuck behind a relay that stopped answering (5 s timeouts) mean the relay is
/// dead, and a ninth copy queued behind them would be stale by the time it went.
pub const LANE_IN_FLIGHT: usize = 8;

/// How long the dedicated relay thread lets in-flight copies finish after the sender is dropped.
const DRAIN_AT_SHUTDOWN: Duration = Duration::from_secs(2);

/// One moment on both clocks: unix ns (UTC, for the vendor) and the process's monotonic clock
/// (`streams::LiveClock`, the base every trigger's `recv_mono_ns` is on).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stamp {
    pub unix_ns: u64,
    pub mono_ns: u64,
}

impl Stamp {
    pub fn now(clock: &LiveClock) -> Stamp {
        let (unix_ns, mono_ns) = clock.stamp();
        Stamp { unix_ns, mono_ns }
    }
}

/// What a relay-log line is about: a copy of an intent, or a warm action (`warm.rs`: an HTTP
/// ping, or a background QUIC connect) — those carry `intent_id` 0 and an empty `sig`.  Absent
/// from lines written before 2026-09-30, which are copies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutcomeKind {
    #[default]
    Copy,
    Ping,
}

/// The relay's answer, or why there was none.  One line per copy — and per warm action that
/// touched the network — in `relay_log_<stamp>.jsonl`.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct RelayOutcome {
    pub intent_id: u64,
    pub relay: String,
    /// `copy` (default) or `ping` (a warm action, `warm.rs`)
    #[serde(default)]
    pub kind: OutcomeKind,
    /// base58 of the copy's signature — the key that joins this line to the intent line and, once
    /// the backbone sees it, to the chain
    pub sig: String,
    /// the relay took it (HTTP: a JSON-RPC `result`; QUIC: status 200)
    pub accepted: bool,
    /// HTTP status or QUIC status word; 0 when the transport itself failed or the copy never
    /// reached it (`rate_limited`, `in_flight_full`, no connection)
    pub status: u16,
    /// the relay's message when it refused, or the transport error, redacted; empty when accepted
    pub error: String,
    /// QUIC: 1 when the copy was re-sent on a fresh connection after finding a closed one
    /// (`quic.rs`); 0 otherwise
    pub retries: u8,
    /// from `send()` (queued) to the hand-off to the transport — the in-process part of the send;
    /// when the copy never reached a transport, the whole time to the refusal
    pub queue_wait_us: u32,
    /// from the hand-off to the relay's reply (or the failure); 0 when never on the wire
    pub rtt_us: u32,
    /// the trigger's receive stamp (0 for a sell / RECLAIM / SWEEP) and the hot path's hand-off
    /// stamp, copied from the `CopyRecord` (`landing::SendStamps`), monotonic ns
    pub trigger_recv_mono_ns: u64,
    pub sent_mono_ns: u64,
    /// this copy's three moments on the monotonic clock: pushed by `send()`, handed to the
    /// transport (0 = never), replied or failed
    pub queued_mono_ns: u64,
    pub wire_mono_ns: u64,
    pub reply_mono_ns: u64,
    /// the same three moments in unix ns (UTC) — the form the Helius letter asks for
    pub queued_unix_ns: u64,
    pub wire_unix_ns: u64,
    pub reply_unix_ns: u64,
}

/// Per-lane counters, read by the status line and written to `run_summary.json`.
#[derive(Debug, Default)]
pub struct LaneStats {
    pub queued: AtomicU64,
    pub queue_full: AtomicU64,
    pub rate_limited: AtomicU64,
    /// copies dropped because `in_flight` copies were already on the wire
    pub in_flight_full: AtomicU64,
    pub accepted: AtomicU64,
    pub rejected: AtomicU64,
    pub transport_errors: AtomicU64,
    pub reconnects: AtomicU64,
    /// QUIC re-sends on a fresh connection (one per copy at most)
    pub retries: AtomicU64,
    /// copies that reached a transport, and their summed waits, for the status line's means
    pub timed: AtomicU64,
    pub queue_wait_us_sum: AtomicU64,
    pub rtt_us_sum: AtomicU64,
    /// warm actions that touched the network (`warm.rs`: HTTP pings; QUIC connects made in the
    /// background), the failed ones, the ones skipped because the previous was still in flight,
    /// and the round trips of the successful ones (summed, and the latest) for the summary
    pub pings: AtomicU64,
    pub ping_failures: AtomicU64,
    pub ping_skipped: AtomicU64,
    pub ping_rtt_us_sum: AtomicU64,
    pub ping_rtt_us_last: AtomicU64,
    pub last_error: Mutex<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LaneSummary {
    pub relay: String,
    pub queued: u64,
    pub queue_full: u64,
    pub rate_limited: u64,
    pub in_flight_full: u64,
    pub accepted: u64,
    pub rejected: u64,
    pub transport_errors: u64,
    pub reconnects: u64,
    pub retries: u64,
    pub mean_queue_wait_us: f64,
    pub mean_rtt_us: f64,
    pub pings: u64,
    pub ping_failures: u64,
    pub ping_skipped: u64,
    /// over the successful warm actions: the path's round trip once the lane is warm
    pub mean_ping_rtt_us: f64,
    pub last_ping_rtt_us: u64,
    pub last_error: String,
}

impl LaneStats {
    fn summary(&self, relay: &str) -> LaneSummary {
        let n = self.timed.load(Ordering::Relaxed);
        let mean = |sum: &AtomicU64| if n == 0 { 0.0 } else { sum.load(Ordering::Relaxed) as f64 / n as f64 };
        LaneSummary {
            relay: relay.to_string(),
            queued: self.queued.load(Ordering::Relaxed),
            queue_full: self.queue_full.load(Ordering::Relaxed),
            rate_limited: self.rate_limited.load(Ordering::Relaxed),
            in_flight_full: self.in_flight_full.load(Ordering::Relaxed),
            accepted: self.accepted.load(Ordering::Relaxed),
            rejected: self.rejected.load(Ordering::Relaxed),
            transport_errors: self.transport_errors.load(Ordering::Relaxed),
            reconnects: self.reconnects.load(Ordering::Relaxed),
            retries: self.retries.load(Ordering::Relaxed),
            mean_queue_wait_us: mean(&self.queue_wait_us_sum),
            mean_rtt_us: mean(&self.rtt_us_sum),
            pings: self.pings.load(Ordering::Relaxed),
            ping_failures: self.ping_failures.load(Ordering::Relaxed),
            ping_skipped: self.ping_skipped.load(Ordering::Relaxed),
            mean_ping_rtt_us: {
                let ok = self.pings.load(Ordering::Relaxed).saturating_sub(self.ping_failures.load(Ordering::Relaxed));
                if ok == 0 { 0.0 } else { self.ping_rtt_us_sum.load(Ordering::Relaxed) as f64 / ok as f64 }
            },
            last_ping_rtt_us: self.ping_rtt_us_last.load(Ordering::Relaxed),
            last_error: self.last_error.lock().map(|s| s.clone()).unwrap_or_default(),
        }
    }
}

/// Which client a lane runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Protocol {
    /// JSON-RPC `sendTransaction` over HTTP(S): Helius Sender, Jito
    HttpJsonRpc,
    /// node1's QUIC framing (DECISIONS 59(b))
    Quic,
}

impl Protocol {
    pub fn parse(s: &str) -> Option<Protocol> {
        match s {
            "http_jsonrpc" => Some(Protocol::HttpJsonRpc),
            "quic" => Some(Protocol::Quic),
            _ => None,
        }
    }
}

/// The JSON-RPC method an HTTP lane posts (2026-09-30, step 3A part 3, `burst.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RpcWire {
    /// `sendTransaction` — Helius Sender, Jito's transactions endpoint, the plain RPC lane
    SendTransaction,
    /// Jito's `sendBundle` with the copy as a one-transaction bundle:
    /// `params: [[tx_b64], {"encoding": "base64"}]`; the copy's own tip transfer (to a Jito
    /// tip account) is the bundle's tip; `accepted` = a `result` (the bundle id)
    SendBundle,
    /// Nozomi's API v2 (`use.temporal.xyz/nozomi/transaction-submission-api-v2`, read
    /// 2026-10-02): `POST <host>/api/sendTransaction2?c=<key>`, body = the base64 transaction as
    /// `text/plain`, `200` with an empty body on success and no signature returned — the lowest
    /// overhead form they offer (no JSON on either side).  Nozomi retries against a recent
    /// blockhash itself; a nonce copy that lost its nonce is simply dropped.  `accepted` = a 2xx.
    NozomiV2,
    /// bloXroute's Trader API plain-text submit (`docs.bloxroute.com/solana/trader-api`, read
    /// 2026-10-02): `POST <host>/api/v2/submit-plain-text?skipPreFlight=true&frontRunningProtection=false&useStakedRPCs=true&submitProtection=low`
    /// (with the curl sample's spellings `skipPreflight` / `useStakedRpcs` sent beside the table's, `wire.rs`),
    /// body = the base64 transaction as `text/plain`, the account's authorization string in the
    /// `Authorization` header (never a query parameter), `{"signature": …}` on success.
    /// `accepted` = a 2xx with a `signature`.
    BloxrouteText,
}

/// One lane's configuration, built by `relay::wire::lanes_from_config` from `config.relays[name]`
/// (SPEC §9.5).  `relay` is the LANE name (the key `LiveSender` looks copies up by): the relay's
/// own name, or `<relay>/swqos` and `<relay>/bundle` for a burst variant beside it (`burst.rs`).
#[derive(Debug, Clone)]
pub struct LaneCfg {
    pub relay: String,
    pub endpoint: String,
    pub protocol: Protocol,
    /// HTTP lanes: which JSON-RPC method the copy goes out as
    pub wire: RpcWire,
    /// the provider's published limit; `None` = unlimited from our side
    pub rate_limit_tps: Option<u32>,
    /// relays sharing one provider budget share one bucket under this name (`config::RelayCfg`)
    pub rate_limit_group: Option<String>,
    /// a fixed clock-minute budget (bloXroute's credits); replaces the per-second bucket when set
    pub rate_limit_per_minute: Option<u32>,
    /// node1: the account UUID; Helius Sender: the optional higher-tier key; Jito: none
    pub api_key: Option<ApiKey>,
    /// Jito documents `skipPreflight` nowhere; Helius requires it.  Sent only when true.
    pub skip_preflight: bool,
    /// QUIC lanes: pin the endpoint's leaf certificate to this SHA-256 hex fingerprint; `"print"`
    /// logs the presented fingerprint and refuses; `None` = the public root store
    pub cert_pin_sha256: Option<String>,
    /// copies on the wire at once (`LANE_IN_FLIGHT`); a copy beyond it is dropped, never queued
    pub in_flight: usize,
    /// the warm-up (`warm.rs`): the ping of an HTTP lane, the keep-alives, the idle gap
    pub warm: WarmCfg,
}

/// What one transport attempt reports back to the worker (`http.rs`, `quic.rs`).
#[derive(Debug, Clone)]
pub(crate) struct Attempt {
    pub accepted: bool,
    pub status: u16,
    pub error: String,
    /// the hand-off moment; `None` when the bytes never reached the transport
    pub wire: Option<Stamp>,
    pub retries: u8,
}

impl Attempt {
    pub(crate) fn failed(error: String, wire: Option<Stamp>, retries: u8) -> Attempt {
        Attempt { accepted: false, status: 0, error, wire, retries }
    }
}

struct SendJob {
    intent_id: u64,
    sig: [u8; 64],
    bytes: Vec<u8>,
    trigger_recv_mono_ns: u64,
    sent_mono_ns: u64,
    queued: Stamp,
}

/// Whose line a `finish` writes: a copy (from its job) or a warm action.
struct Who {
    kind: OutcomeKind,
    intent_id: u64,
    sig: String,
    trigger_recv_mono_ns: u64,
    sent_mono_ns: u64,
    queued: Stamp,
}

impl SendJob {
    fn who(&self) -> Who {
        Who { kind: OutcomeKind::Copy, intent_id: self.intent_id, sig: bs58::encode(self.sig).into_string(), trigger_recv_mono_ns: self.trigger_recv_mono_ns, sent_mono_ns: self.sent_mono_ns, queued: self.queued }
    }
}

struct Lane {
    tx: amp::Sender<SendJob>,
    stats: Arc<LaneStats>,
}

/// What every worker shares: the log, the refused set, the clock and the in-flight count.
struct Shared {
    log: OutcomeLog,
    refused: Refused,
    clock: LiveClock,
    /// copies inside a send task right now, over every lane (the shutdown drain waits on it)
    in_flight: AtomicU64,
}

/// The live sender.  `Sender::send` is the only hot-path entry.
pub struct LiveSender {
    lanes: BTreeMap<String, Lane>,
    shared: Arc<Shared>,
    /// the relay's own runtime thread when `spawn_dedicated` made one; dropped LAST (field
    /// order), after the lane queues closed, so the workers wind down before the drain
    dedicated: Option<Dedicated>,
}

/// The dedicated relay thread: a `current_thread` runtime on `relay-rt`.  Dropping it signals the
/// thread, which lets in-flight copies finish (up to `DRAIN_AT_SHUTDOWN`) and then ends the runtime.
struct Dedicated {
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Dedicated {
    fn drop(&mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The base58 signatures of copies no relay took — bounded, oldest forgotten (`landing::Sender::is_refused`).
pub struct Refused {
    inner: std::sync::Mutex<(std::collections::HashSet<String>, std::collections::VecDeque<String>)>,
}

impl Refused {
    const CAP: usize = 16_384;
    fn new() -> Self {
        Self { inner: std::sync::Mutex::new((std::collections::HashSet::new(), std::collections::VecDeque::new())) }
    }
    fn insert(&self, sig: String) {
        if let Ok(mut g) = self.inner.lock() {
            if g.0.insert(sig.clone()) {
                g.1.push_back(sig);
                while g.1.len() > Self::CAP {
                    if let Some(old) = g.1.pop_front() {
                        g.0.remove(&old);
                    }
                }
            }
        }
    }
    pub fn contains(&self, sig: &str) -> bool {
        self.inner.lock().map(|g| g.0.contains(sig)).unwrap_or(false)
    }
}

impl crate::landing::sealed::Sealed for LiveSender {}

impl LiveSender {
    /// Spawns one worker per lane on `rt`.  `out_dir`/`stamp` name the outcome log; `clock` is
    /// the process's live clock, so every stamp in the log is on the triggers' base.
    pub fn spawn(rt: &tokio::runtime::Handle, clock: LiveClock, lanes: Vec<LaneCfg>, out_dir: &std::path::Path, stamp: &str) -> std::io::Result<Self> {
        let log = OutcomeLog::open(&out_dir.join(format!("relay_log_{stamp}.jsonl")))?;
        let shared = Arc::new(Shared { log, refused: Refused::new(), clock, in_flight: AtomicU64::new(0) });
        let mut map = BTreeMap::new();
        // one rate bucket per config RELAY, shared by every lane of it (2026-09-30 review): Jito's
        // documented limit is 1 request/s per IP, and `jito_fra` (sells) and `jito_fra/bundle`
        // (buys) are one IP to the block engine.  Relays share a bucket only through
        // `rate_limit_group` (bloXroute's account budget; node1's two Frankfurt hosts): each of the
        // seven regional Sender relays has its own 50/s bucket, and only `helius_sender_fra` and
        // its SWQoS lane share one (review 2026-10-03, E-10: Sender's page states no scope today).
        // The bucket is the first lane's `rate_limit_tps` (lanes of one relay carry the relay's
        // value).
        let mut buckets: BTreeMap<String, Arc<std::sync::Mutex<Option<Bucket>>>> = BTreeMap::new();
        for cfg in lanes {
            let (tx, rx) = amp::channel::<SendJob>(LANE_QUEUE);
            let stats = Arc::new(LaneStats::default());
            // the bucket's key: the relay's group when it names one (a provider budget shared across
            // regions, DECISIONS 87), else the config relay
            let bucket_key = cfg.rate_limit_group.clone().unwrap_or_else(|| relay_of_lane(&cfg.relay).to_string());
            let bucket = buckets.entry(bucket_key).or_insert_with(|| Arc::new(std::sync::Mutex::new(Bucket::new(cfg.rate_limit_tps, cfg.rate_limit_per_minute)))).clone();
            let worker = Arc::new(Worker { cfg: cfg.clone(), stats: stats.clone(), shared: shared.clone(), bucket });
            rt.spawn(async move { worker.run(rx).await });
            map.insert(cfg.relay.clone(), Lane { tx, stats });
        }
        Ok(Self { lanes: map, shared, dedicated: None })
    }

    /// The relay on its own thread and runtime (`relay-rt`, one thread, `current_thread`): the
    /// sends never queue behind LaserStream's decode tasks on the process's shared two-worker
    /// runtime (plan C3's risk note).  The workers are spawned onto the runtime before its thread
    /// enters `block_on`; they start the moment it does.
    pub fn spawn_dedicated(clock: LiveClock, lanes: Vec<LaneCfg>, out_dir: &std::path::Path, stamp: &str) -> std::io::Result<Self> {
        Self::spawn_dedicated_threads(1, clock, lanes, out_dir, stamp)
    }

    /// `spawn_dedicated` with `threads` worker threads (`landing.relay_threads`, 2026-10-02,
    /// DECISIONS 88): 1 = the `current_thread` runtime above; more = a multi-thread runtime whose
    /// workers (`relay-rt-w`) put the burst's copies on the wire from several cores at once — the
    /// per-copy work (base64, the body, TLS, the socket write) is a few tens of microseconds, so
    /// on one thread the last of 35 copies leaves about a millisecond after the first.  The
    /// `relay-rt` thread still owns the runtime and the drain at shutdown.
    pub fn spawn_dedicated_threads(threads: usize, clock: LiveClock, lanes: Vec<LaneCfg>, out_dir: &std::path::Path, stamp: &str) -> std::io::Result<Self> {
        let rt = if threads <= 1 {
            tokio::runtime::Builder::new_current_thread().enable_all().build()?
        } else {
            tokio::runtime::Builder::new_multi_thread().worker_threads(threads).thread_name("relay-rt-w").enable_all().build()?
        };
        let mut sender = Self::spawn(rt.handle(), clock, lanes, out_dir, stamp)?;
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
        let shared = sender.shared.clone();
        let thread = std::thread::Builder::new().name("relay-rt".into()).spawn(move || {
            rt.block_on(async move {
                let _ = stop_rx.await;
                let t0 = Instant::now();
                while shared.in_flight.load(Ordering::Acquire) > 0 && t0.elapsed() < DRAIN_AT_SHUTDOWN {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            });
            // the runtime drops here: a copy still in flight after the drain is cancelled
        })?;
        sender.dedicated = Some(Dedicated { stop: Some(stop_tx), thread: Some(thread) });
        Ok(sender)
    }

    pub fn summary(&self) -> Vec<LaneSummary> {
        self.lanes.iter().map(|(k, l)| l.stats.summary(k)).collect()
    }

    pub fn stats(&self, relay: &str) -> Option<Arc<LaneStats>> {
        self.lanes.get(relay).map(|l| l.stats.clone())
    }

    pub fn outcomes_written(&self) -> u64 {
        self.shared.log.written.load(Ordering::Relaxed)
    }
}

impl Sender for LiveSender {
    fn is_refused(&self, sig: &str) -> bool {
        self.shared.refused.contains(sig)
    }

    /// The one hand-off: a non-blocking push into the lane's queue.  Callable from the pinned
    /// hot thread (no runtime context needed); the worker task does everything else.
    fn send(&self, intent: &Intent, copy: &CopyRecord, bytes: &[u8]) -> SendOutcome {
        let Some(lane) = self.lanes.get(&copy.relay) else {
            self.shared.refused.insert(bs58::encode(copy.sig).into_string());
            return SendOutcome::Failed(format!("no lane for relay {}", copy.relay));
        };
        let job = SendJob {
            intent_id: intent.id,
            sig: copy.sig,
            bytes: bytes.to_vec(),
            trigger_recv_mono_ns: copy.trigger_recv_mono_ns,
            sent_mono_ns: copy.sent_mono_ns,
            queued: Stamp::now(&self.shared.clock),
        };
        match lane.tx.try_send(job) {
            Ok(()) => {
                lane.stats.queued.fetch_add(1, Ordering::Relaxed);
                SendOutcome::Sent
            }
            Err(amp::error::TrySendError::Full(_)) => {
                lane.stats.queue_full.fetch_add(1, Ordering::Relaxed);
                self.shared.refused.insert(bs58::encode(copy.sig).into_string());
                SendOutcome::Failed("queue_full".into())
            }
            Err(amp::error::TrySendError::Closed(_)) => {
                self.shared.refused.insert(bs58::encode(copy.sig).into_string());
                SendOutcome::Failed("lane_dead".into())
            }
        }
    }
}

// ------------------------------------------------------------------ the outcome log

struct OutcomeLog {
    tx: amp::UnboundedSender<RelayOutcome>,
    written: Arc<AtomicU64>,
}

impl OutcomeLog {
    fn open(path: &std::path::Path) -> std::io::Result<Self> {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        let (tx, mut rx) = amp::unbounded_channel::<RelayOutcome>();
        let written = Arc::new(AtomicU64::new(0));
        let w = written.clone();
        // a plain thread: the log must not depend on the tokio runtime staying alive at shutdown
        std::thread::Builder::new().name("relay-log".into()).spawn(move || {
            while let Some(o) = rx.blocking_recv() {
                if let Ok(line) = serde_json::to_string(&o) {
                    let _ = writeln!(f, "{line}");
                    w.fetch_add(1, Ordering::Release);
                }
            }
            let _ = f.flush();
        })?;
        Ok(Self { tx, written })
    }

    fn record(&self, o: RelayOutcome) {
        let _ = self.tx.send(o);
    }
}

// ------------------------------------------------------------------ the rate limiter

/// The config relay a lane belongs to: the lane name up to `/` (`jito_fra/bundle` → `jito_fra`,
/// `burst::lane_name`).
fn relay_of_lane(lane: &str) -> &str {
    lane.split('/').next().unwrap_or(lane)
}

/// The rate limiter of one provider budget; a copy that finds it exhausted is DROPPED, never
/// queued (a delayed copy is a stale copy).  One per config relay, shared by its lanes — or one
/// per `rate_limit_group` when relays share a provider's budget (2026-10-02, DECISIONS 87).
/// * `Rate`: a token bucket of `tps` tokens refilled continuously (Jito's 1/s per region, node1's
///   per-host share, Nozomi's 5/s per region).
/// * `Window`: a fixed clock-minute budget — bloXroute's credits: `limit` copies per calendar
///   minute, the count reset when the minute changes (their docs: a request at 00:01:23 counts
///   towards the 00:01:00 minute; at 00:02:00 the count resets).
enum Bucket {
    Rate { tokens: f64, tps: f64, last: Instant },
    Window { limit: u32, count: u32, minute: u64 },
}

/// The current Unix minute (the window's clock: the provider's minute boundaries are wall time).
fn unix_minute() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 60).unwrap_or(0)
}

impl Bucket {
    fn new(tps: Option<u32>, per_minute: Option<u32>) -> Option<Bucket> {
        match (per_minute, tps) {
            (Some(limit), _) => Some(Bucket::Window { limit, count: 0, minute: unix_minute() }),
            (None, Some(t)) => Some(Bucket::Rate { tokens: t as f64, tps: t as f64, last: Instant::now() }),
            (None, None) => None,
        }
    }
    fn take(&mut self) -> bool {
        match self {
            Bucket::Rate { tokens, tps, last } => {
                let now = Instant::now();
                *tokens = (*tokens + now.duration_since(*last).as_secs_f64() * *tps).min(*tps);
                *last = now;
                if *tokens >= 1.0 {
                    *tokens -= 1.0;
                    true
                } else {
                    false
                }
            }
            Bucket::Window { .. } => {
                let m = unix_minute();
                self.take_in_minute(m)
            }
        }
    }
    /// The window's take at a given minute (the test's clock).
    fn take_in_minute(&mut self, m: u64) -> bool {
        match self {
            Bucket::Window { limit, count, minute } => {
                if *minute != m {
                    *minute = m;
                    *count = 0;
                }
                if *count < *limit {
                    *count += 1;
                    true
                } else {
                    false
                }
            }
            Bucket::Rate { .. } => self.take(),
        }
    }
}

// ------------------------------------------------------------------ the workers

struct Worker {
    cfg: LaneCfg,
    stats: Arc<LaneStats>,
    shared: Arc<Shared>,
    /// the relay's rate bucket, shared with the relay's other lanes (`None` = no limit)
    bucket: Arc<std::sync::Mutex<Option<Bucket>>>,
}

/// One per lane, behind an `Arc` shared by that lane's tasks (the QUIC lane is boxed only to
/// keep the two variants the same size).
enum Transport {
    Http(http::HttpLane),
    Quic(Box<quic::QuicLane>),
}

impl Transport {
    /// Whether the lane has a warm action at all: an HTTP lane with a ping configured; every
    /// QUIC lane (the background connect).
    fn warms(&self) -> bool {
        match self {
            Transport::Http(h) => h.has_ping(),
            Transport::Quic(_) => true,
        }
    }
}

fn micros(from_ns: u64, to_ns: u64) -> u32 {
    u32::try_from(to_ns.saturating_sub(from_ns) / 1_000).unwrap_or(u32::MAX)
}

impl Worker {
    fn redact(&self, s: &str) -> String {
        redact(s, self.cfg.api_key.as_ref().map(|k| k.expose()))
    }

    /// The lane's loop: take a job, spend a rate token and an in-flight permit, and hand the
    /// copy to its own task.  Nothing here awaits a socket, so the next copy of the same intent
    /// is on the wire microseconds behind this one (2026-09-30).  Between jobs the loop keeps the
    /// lane warm (`warm.rs`): a warm action is due at once at start — the connection is open before
    /// the first intent — and again whenever the lane has been idle for `warm.after`; it runs as
    /// its own task, never awaited here, at most one in flight (one due while the previous is
    /// still out is skipped and counted).  The `select!` is biased to the queue, so a job arriving
    /// mid-ping is dispatched at once.
    async fn run(self: Arc<Self>, mut rx: amp::Receiver<SendJob>) {
        let transport = Arc::new(match self.cfg.protocol {
            Protocol::HttpJsonRpc => Transport::Http(http::HttpLane::new(&self.cfg)),
            Protocol::Quic => Transport::Quic(Box::new(quic::QuicLane::new(&self.cfg))),
        });
        let permits = Arc::new(tokio::sync::Semaphore::new(self.cfg.in_flight.max(1)));
        let warms = transport.warms();
        // how many warm actions one tick fires (2026-10-02, DECISIONS 88): an HTTP lane's
        // `warm.connections` — one HTTP/1.1 connection carries one request at a time, so that
        // many pings in flight together hold that many connections and leave them idle in the
        // pool, one for each copy the lane may have on the wire at once; a QUIC lane has one
        let fan = match &*transport {
            Transport::Http(_) => self.cfg.warm.connections.max(1),
            Transport::Quic(_) => 1,
        };
        let warming = Arc::new(tokio::sync::Semaphore::new(fan));
        let after = self.cfg.warm.after;
        let mut warm_due = tokio::time::Instant::now();
        loop {
            tokio::select! {
                biased;
                job = rx.recv() => {
                    let Some(job) = job else { break };
                    self.dispatch(job, &permits, &transport);
                    // a send is as warming as a ping: the idle clock restarts
                    warm_due = tokio::time::Instant::now() + after;
                }
                _ = tokio::time::sleep_until(warm_due), if warms => {
                    warm_due = tokio::time::Instant::now() + after;
                    // one task per free permit, all spawned before any of them runs, so they are
                    // on the wire together; a tick that finds every permit taken (the previous
                    // tick's pings still out) is skipped and counted
                    let mut fired = 0;
                    for _ in 0..fan {
                        let Ok(permit) = warming.clone().try_acquire_owned() else { break };
                        fired += 1;
                        let worker = self.clone();
                        let transport = transport.clone();
                        tokio::spawn(async move {
                            worker.warm_one(&transport).await;
                            drop(permit);
                        });
                    }
                    if fired == 0 {
                        self.stats.ping_skipped.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }
    }

    /// One job off the queue: a rate token (the relay's bucket, shared by its lanes), an
    /// in-flight permit, and the copy's own task.
    fn dispatch(self: &Arc<Self>, job: SendJob, permits: &Arc<tokio::sync::Semaphore>, transport: &Arc<Transport>) {
        // the lock is held for the arithmetic of `take` only, never across an await
        let token = match self.bucket.lock() {
            Ok(mut g) => g.as_mut().map(|b| b.take()).unwrap_or(true),
            Err(_) => true,
        };
        if !token {
            self.refuse(job, "rate_limited", &self.stats.rate_limited);
            return;
        }
        let permit = match permits.clone().try_acquire_owned() {
            Ok(p) => p,
            Err(_) => {
                self.refuse(job, "in_flight_full", &self.stats.in_flight_full);
                return;
            }
        };
        let worker = self.clone();
        let transport = transport.clone();
        self.shared.in_flight.fetch_add(1, Ordering::AcqRel);
        tokio::spawn(async move {
            worker.send_one(&transport, job).await;
            drop(permit);
            worker.shared.in_flight.fetch_sub(1, Ordering::AcqRel);
        });
    }

    /// A copy that never reaches a transport: counted, refused, logged with `wire = 0`.
    fn refuse(&self, job: SendJob, why: &str, counter: &AtomicU64) {
        counter.fetch_add(1, Ordering::Relaxed);
        self.shared.refused.insert(bs58::encode(job.sig).into_string());
        self.finish(job.who(), Attempt::failed(why.to_string(), None, 0));
    }

    /// One copy, one task: the transport attempt, then the counters and the log line.
    async fn send_one(&self, transport: &Transport, job: SendJob) {
        let attempt = match transport {
            Transport::Http(h) => h.send(&job.bytes, &self.shared.clock).await,
            Transport::Quic(q) => q.send(&job.bytes, &self.stats, &self.shared.clock).await,
        };
        if !attempt.accepted {
            self.shared.refused.insert(bs58::encode(job.sig).into_string());
        }
        if attempt.accepted {
            self.stats.accepted.fetch_add(1, Ordering::Relaxed);
        } else if attempt.status == 0 {
            self.stats.transport_errors.fetch_add(1, Ordering::Relaxed);
        } else {
            self.stats.rejected.fetch_add(1, Ordering::Relaxed);
        }
        self.finish(job.who(), attempt);
    }

    /// One warm action (`warm.rs`) on its own task: the HTTP ping, or the QUIC connect when the
    /// connection is missing.  Counted and logged (`kind: "ping"`) only when it touched the network.
    async fn warm_one(&self, transport: &Transport) {
        let queued = Stamp::now(&self.shared.clock);
        let attempt = match transport {
            Transport::Http(h) => h.ping(&self.shared.clock).await,
            Transport::Quic(q) => match q.warm(&self.stats, &self.shared.clock).await {
                Some(a) => a,
                // the connection is live (quinn's keep-alive holds it) or the gate is shut
                None => return,
            },
        };
        self.finish(Who { kind: OutcomeKind::Ping, intent_id: 0, sig: String::new(), trigger_recv_mono_ns: 0, sent_mono_ns: 0, queued }, attempt);
    }

    /// The counters and the log line of one attempt, copy or warm action.
    fn finish(&self, who: Who, attempt: Attempt) {
        let reply = Stamp::now(&self.shared.clock);
        let error = self.redact(&attempt.error);
        let (queue_wait_us, rtt_us) = match attempt.wire {
            Some(w) => (micros(who.queued.mono_ns, w.mono_ns), micros(w.mono_ns, reply.mono_ns)),
            None => (micros(who.queued.mono_ns, reply.mono_ns), 0),
        };
        match who.kind {
            OutcomeKind::Copy => {
                if attempt.wire.is_some() {
                    self.stats.timed.fetch_add(1, Ordering::Relaxed);
                    self.stats.queue_wait_us_sum.fetch_add(queue_wait_us as u64, Ordering::Relaxed);
                    self.stats.rtt_us_sum.fetch_add(rtt_us as u64, Ordering::Relaxed);
                }
            }
            OutcomeKind::Ping => {
                self.stats.pings.fetch_add(1, Ordering::Relaxed);
                if attempt.accepted {
                    self.stats.ping_rtt_us_sum.fetch_add(rtt_us as u64, Ordering::Relaxed);
                    self.stats.ping_rtt_us_last.store(rtt_us as u64, Ordering::Relaxed);
                } else {
                    self.stats.ping_failures.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        if !error.is_empty() {
            if let Ok(mut l) = self.stats.last_error.lock() {
                *l = error.clone();
            }
        }
        let wire = attempt.wire.unwrap_or_default();
        self.shared.log.record(RelayOutcome {
            intent_id: who.intent_id,
            relay: self.cfg.relay.clone(),
            kind: who.kind,
            sig: who.sig,
            accepted: attempt.accepted,
            status: attempt.status,
            error,
            retries: attempt.retries,
            queue_wait_us,
            rtt_us,
            trigger_recv_mono_ns: who.trigger_recv_mono_ns,
            sent_mono_ns: who.sent_mono_ns,
            queued_mono_ns: who.queued.mono_ns,
            wire_mono_ns: wire.mono_ns,
            reply_mono_ns: reply.mono_ns,
            queued_unix_ns: who.queued.unix_ns,
            wire_unix_ns: wire.unix_ns,
            reply_unix_ns: reply.unix_ns,
        });
    }
}
