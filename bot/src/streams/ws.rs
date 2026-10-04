//! The Enhanced WebSocket source (`transactionSubscribe`, v1) and the `preconfSubscribe` source
//! (same crate, binary frames) — bot/SPEC.md §3.2, §3.4; `bot/facts/streams.md` §1–§2.
//!
//! Connection handling is the scorer's (`scorer/src/ws.rs`, `scorer/src/config.rs:51-70`
//! [measured], constants copied below): connect / ack timeouts 20 s, ≤ 32 frames before the
//! ack, client ping every 30 s, silence warn 20 s / reconnect 60 s, backoff 1 s → 30 s reset
//! only after a session that streamed ≥ 60 s, 3 rejections before the first ack / 20 after →
//! fatal.  A lost session, a dropped record or a forced reconnect emits a kind-4 `gap` before
//! the next data record (`ws.rs:14-19, 777-781`).
//!
//! The task hands records to ONE bounded channel with `try_send` (never blocks the socket);
//! the consumer forwards each record to the recorder.  The API key lives only in the URL
//! string the task connects with; every error is redacted before it is recorded or logged.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use solana_pubkey::Pubkey;
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::{self, Message};
use tracing::{debug, info, warn};

use super::merge::DynamicInclude;
use super::rpc::CreditMeter;
use super::wsframe::{scan_slot, PreconfFrame, WsNotification, WsText};
use super::LiveClock;
use crate::config::{redact, ApiKey};
use crate::frame::{kind, ClockMark, Control, Record, Source, StreamHealth};
use crate::types::StreamId;

// ------------------------------------------------------------------ constants [measured: scorer]

/// `scorer/src/ws.rs:54-56`
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
pub const ACK_TIMEOUT: Duration = Duration::from_secs(20);
/// `ws.rs:59`
pub const MAX_FRAMES_BEFORE_ACK: usize = 32;
/// `config.rs:51-52`: Helius closes idle sockets after 10 min, "ping at least once per minute"
pub const PING_INTERVAL: Duration = Duration::from_secs(30);
/// `config.rs:53-56`
pub const SILENCE_WARN: Duration = Duration::from_secs(20);
pub const SILENCE_RECONNECT: Duration = Duration::from_secs(60);
/// `config.rs:57-62`
pub const BACKOFF_MIN: Duration = Duration::from_secs(1);
pub const BACKOFF_MAX: Duration = Duration::from_secs(30);
pub const HEALTHY_SESSION: Duration = Duration::from_secs(60);
/// `config.rs:63-70`
pub const MAX_REJECTIONS_BEFORE_SUBSCRIBED: u32 = 3;
pub const MAX_REJECTIONS_AFTER_SUBSCRIBED: u32 = 20;
/// the kind-7 clock mark cadence (SPEC §3.1: every second)
pub const CLOCK_MARK_INTERVAL: Duration = Duration::from_secs(1);
/// the request id of the one subscription a session sends (the scorer's pump id, `ws.rs:230`)
pub const SUBSCRIBE_REQUEST_ID: u64 = 1;
/// the pre-confirmation filter's list cap (`streams.md:109-110`): the first 500 addresses go out
pub const PRECONF_LIST_CAP: usize = 500;
/// how often a list feed with nothing to subscribe looks for a reloaded list (review A7 / G2)
pub const LIST_WAIT_POLL: Duration = Duration::from_millis(200);

// ------------------------------------------------------------------ requests

/// Appends the key to an endpoint (`scorer/src/ws.rs:333-339`).
pub fn endpoint_with_key(base: &str, key: &str) -> String {
    if base.contains('?') {
        format!("{base}&api-key={key}")
    } else {
        format!("{}/?api-key={key}", base.trim_end_matches('/'))
    }
}

/// The `transactionSubscribe` request (SPEC §3.2; the scorer's `transaction_subscribe`,
/// `ws.rs:228-250`, with **`maxSupportedTransactionVersion: 1`** as a JSON integer —
/// `streams.md:32-36`): `vote:false`, `failed:false`, base64, `transactionDetails: full`.
pub fn transaction_subscribe_request(id: u64, include: &[Pubkey], commitment: &str) -> String {
    let include: Vec<String> = include.iter().map(|k| k.to_string()).collect();
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "transactionSubscribe",
        "params": [
            { "accountInclude": include, "accountExclude": [], "vote": false, "failed": false },
            { "commitment": commitment, "encoding": "base64", "transactionDetails": "full",
              "showRewards": false, "maxSupportedTransactionVersion": 1 }
        ]
    })
    .to_string()
}

/// The `preconfSubscribe` request (SPEC §3.2; `streams.md:106-126`): `includeBam` and
/// `regionInclude` from the config (2026-09-21: were hard-coded false / fra+ams — an empty region
/// list OMITS the field so every region streams), `failed: false`, and the follow list (≤ 500).
///
/// `by_signer` (2026-10-03, DECISIONS 91): the list goes out as `signerInclude` ("the transaction
/// must be signed by at least one of these accounts", a filter Helius added after the trial)
/// instead of `accountInclude` ("must reference at least one").  The detector acts on a listed
/// SIGNER, so `accountInclude` paid 10 credits for every transaction that merely names a listed
/// address — the reason creators were kept off this feed (`wallets_only`): a creator is named in
/// every trade of its coins.  With `signerInclude` the server applies the detector's own tier-1
/// test; a launch that names a listed creator only in its instruction data is matched by neither
/// filter and arrives on the shred tier and the backbone.
///
/// `any` / `exclude` (2026-10-03, DECISIONS 91(n)): `accountInclude` beside `signerInclude` — the
/// transaction must also reference one of these (pump's buy and launch markers keep a listed
/// signer's buys and launches only) — and `accountExclude`.  Helius ANDs every set field.  `any`
/// needs `by_signer` (without it the list IS `accountInclude`); it is ignored otherwise, and the
/// config refuses that combination.
#[allow(clippy::too_many_arguments)]
pub fn preconf_subscribe_request(id: u64, include: &[Pubkey], regions: &[String], include_bam: bool, required: &[Pubkey], by_signer: bool, any: &[Pubkey], exclude: &[Pubkey]) -> String {
    let keys = |v: &[Pubkey]| -> Vec<String> { v.iter().take(PRECONF_LIST_CAP).map(|k| k.to_string()).collect() };
    let mut params = serde_json::json!({ "includeBam": include_bam, "failed": false, "accountExclude": keys(exclude), "accountRequired": keys(required) });
    // an absent list is "no constraint"; the one that is set is the only list filter
    params[if by_signer { "signerInclude" } else { "accountInclude" }] = serde_json::json!(keys(include));
    if by_signer && !any.is_empty() {
        params["accountInclude"] = serde_json::json!(keys(any));
    }
    if !regions.is_empty() {
        params["regionInclude"] = serde_json::json!(regions);
    }
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "preconfSubscribe", "params": [params] }).to_string()
}

/// The `preprocessedSubscribe` request (helius.dev/docs/preprocessed-transactions, 2026-10-03):
/// `params` is an OBJECT here (the pre-confirmation method takes an array), each list holds up
/// to 5,000 addresses, `accountInclude` and `accountRequired` "must specify at least one account
/// between them", and lookup-table addresses are matched server-side.  There is no signer filter
/// on this method: the follow list goes out as `accountInclude`, the programs as
/// `accountRequired`, and the detector drops what a listed wallet did not sign.
pub fn preprocessed_subscribe_request(id: u64, include: &[Pubkey], required: &[Pubkey], exclude: &[Pubkey]) -> String {
    let keys = |v: &[Pubkey]| -> Vec<String> { v.iter().take(5_000).map(|k| k.to_string()).collect() };
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "preprocessedSubscribe",
                        "params": { "accountInclude": keys(include), "accountExclude": keys(exclude), "accountRequired": keys(required) } })
    .to_string()
}

/// `preconfUnsubscribe` (`streams.md:112`).
pub fn preconf_unsubscribe_request(id: u64, subscription: u64) -> String {
    serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "preconfUnsubscribe", "params": [subscription]}).to_string()
}

// ------------------------------------------------------------------ backoff and watchdog (pure)

/// The reconnect backoff (`scorer/src/ws.rs:419-479`): doubling from 1 s to 30 s, back to 1 s
/// only after a session that streamed ≥ `HEALTHY_SESSION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    current: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}

impl Backoff {
    pub fn new() -> Self {
        Self { current: BACKOFF_MIN }
    }

    /// The delay to sleep now; the next one doubles (capped).
    pub fn next_delay(&mut self) -> Duration {
        let d = self.current;
        self.current = (self.current * 2).min(BACKOFF_MAX);
        d
    }

    /// A session ended after streaming data for `streamed_for`.
    pub fn session_ended(&mut self, streamed_for: Duration) {
        if streamed_for >= HEALTHY_SESSION {
            self.current = BACKOFF_MIN;
        }
    }
}

/// What the silence watchdog says at a given instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silence {
    Ok,
    /// the warn threshold passed (reported once per silence)
    Warn,
    /// the reconnect threshold passed: force the reconnect
    Reconnect,
}

/// The silence watchdog (`scorer/src/watchdog.rs:190-200`), driven by a caller-supplied clock
/// in milliseconds so it is testable without the OS clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilenceWatchdog {
    warn_ms: u64,
    reconnect_ms: u64,
    last_ms: u64,
    warned: bool,
}

impl SilenceWatchdog {
    pub fn new(warn: Duration, reconnect: Duration, now_ms: u64) -> Self {
        Self { warn_ms: warn.as_millis() as u64, reconnect_ms: reconnect.as_millis() as u64, last_ms: now_ms, warned: false }
    }

    /// A liveness signal arrived (a data frame; on the preconf feed a pong, SPEC §3.2).
    pub fn alive(&mut self, now_ms: u64) {
        self.last_ms = now_ms;
        self.warned = false;
    }

    pub fn silent_ms(&self, now_ms: u64) -> u64 {
        now_ms.saturating_sub(self.last_ms)
    }

    pub fn check(&mut self, now_ms: u64) -> Silence {
        let s = self.silent_ms(now_ms);
        if s >= self.reconnect_ms {
            Silence::Reconnect
        } else if s >= self.warn_ms && !self.warned {
            self.warned = true;
            Silence::Warn
        } else {
            Silence::Ok
        }
    }
}

// ------------------------------------------------------------------ the live source

/// Which feed a session subscribes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Feed {
    /// `transactionSubscribe` on the programs (shadow's trigger + backbone)
    Transactions { include: Vec<Pubkey>, commitment: String },
    /// `preconfSubscribe` on the follow list, with the Gatekeeper's region filter (empty = all)
    /// and the BAM switch; `by_signer` sends the list as `signerInclude`; `any` / `exclude` are
    /// `accountInclude` / `accountExclude` (`preconf_subscribe_request`)
    Preconf { include: Vec<Pubkey>, regions: Vec<String>, include_bam: bool, required: Vec<Pubkey>, by_signer: bool, any: Vec<Pubkey>, exclude: Vec<Pubkey> },
    /// `preprocessedSubscribe` on the follow list: Helius-decoded shreds (2026-10-03)
    Preprocessed { include: Vec<Pubkey>, required: Vec<Pubkey>, exclude: Vec<Pubkey> },
}

impl Feed {
    pub fn stream(&self) -> StreamId {
        match self {
            Feed::Transactions { .. } => StreamId::Ws,
            Feed::Preconf { .. } => StreamId::Preconf,
            Feed::Preprocessed { .. } => StreamId::Preproc,
        }
    }

    /// A feed that is silent between listed transactions: only a missing pong means the socket
    /// is dead (SPEC §3.2), and its binary frames are its data.
    pub fn is_sparse(&self) -> bool {
        matches!(self, Feed::Preconf { .. } | Feed::Preprocessed { .. })
    }

    /// The request with `include` in place of the feed's own list (a reloaded follow list).
    pub fn request_with(&self, include: &[Pubkey]) -> String {
        match self {
            Feed::Transactions { commitment, .. } => transaction_subscribe_request(SUBSCRIBE_REQUEST_ID, include, commitment),
            Feed::Preconf { regions, include_bam, required, by_signer, any, exclude, .. } => preconf_subscribe_request(SUBSCRIBE_REQUEST_ID, include, regions, *include_bam, required, *by_signer, any, exclude),
            Feed::Preprocessed { required, exclude, .. } => preprocessed_subscribe_request(SUBSCRIBE_REQUEST_ID, include, required, exclude),
        }
    }

    /// The request for a live list with mutes (`merge::DynamicInclude`): a muted address is left
    /// out of the list; on the decoded-shred feed, which matches any transaction that MENTIONS a
    /// listed address, it is also excluded — a muted wallet's own transactions that name other
    /// listed wallets would match through them (measured 2026-10-03, DECISIONS 91(o)).  The
    /// pre-confirmation feed matches on the signer, so leaving it out is enough there.
    ///
    /// `None` when `include` (the list, mutes out) is empty — review A7 / G2 (2026-10-03): Helius
    /// reads an empty `signerInclude` / `accountInclude` as no constraint, every signer's pump
    /// buys or every pump transaction, so a list feed with nothing to subscribe sends nothing.
    /// The raw builders above still take an empty include: `hft-bot feed-lead` streams a whole
    /// program on purpose (`tools.rs`), and never through a list.
    pub fn request_dynamic(&self, include: &[Pubkey], muted: &[Pubkey]) -> Option<String> {
        if include.is_empty() {
            return None;
        }
        Some(match self {
            Feed::Preprocessed { required, exclude, .. } if !muted.is_empty() => {
                let mut ex = exclude.clone();
                ex.extend(muted.iter().filter(|m| !exclude.contains(m)));
                preprocessed_subscribe_request(SUBSCRIBE_REQUEST_ID, include, required, &ex)
            }
            _ => self.request_with(include),
        })
    }

    pub fn request(&self) -> String {
        match self {
            Feed::Transactions { include, .. } | Feed::Preconf { include, .. } | Feed::Preprocessed { include, .. } => self.request_with(include),
        }
    }
}

/// Per-stream counters the clock marks and the status line read.
#[derive(Debug, Default)]
pub struct WsStats {
    pub connected: AtomicBool,
    pub connections: AtomicU64,
    pub frames: AtomicU64,
    pub bytes: AtomicU64,
    pub drops: AtomicU64,
    /// control (kind 4) and clock-mark (kind 7) records lost to a full consumer channel —
    /// counted, never silent: they carry the gap, silence and health evidence §11 reads
    pub control_drops: AtomicU64,
    pub gaps: AtomicU64,
    pub reconnects: AtomicU64,
    pub silent_ms: AtomicU64,
    pub highest_slot: AtomicU64,
    /// set when the endpoint rejected the key / subscription past the limit (exit 2 material)
    pub fatal: AtomicBool,
    pub last_error: Mutex<String>,
    /// LaserStream only (review A5, 2026-10-03): the head reads (`getSlot`) of resubscriptions
    /// that replay, and the ones that failed — each failure voided a conservative span instead
    pub head_reads: AtomicU64,
    pub head_read_failures: AtomicU64,
}

impl WsStats {
    pub fn health(&self) -> StreamHealth {
        StreamHealth {
            connected: self.connected.load(Ordering::Relaxed),
            frames: self.frames.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
            drops: self.drops.load(Ordering::Relaxed),
            gaps: self.gaps.load(Ordering::Relaxed),
            reconnects: self.reconnects.load(Ordering::Relaxed),
            silent_ms: self.silent_ms.load(Ordering::Relaxed),
        }
    }

    fn set_error(&self, e: String) {
        if let Ok(mut g) = self.last_error.lock() {
            *g = e;
        }
    }

    pub fn last_error(&self) -> String {
        self.last_error.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

/// Configuration of one live session loop.
#[derive(Debug, Clone)]
pub struct WsSourceCfg {
    /// the endpoint WITHOUT the key
    pub url: String,
    pub feed: Feed,
    pub channel_capacity: usize,
    pub silence_warn: Duration,
    pub silence_reconnect: Duration,
    /// pre-confirmation and preprocessed: the live follow list, re-read at every connect
    pub dynamic: Option<Arc<DynamicInclude>>,
    /// extra JSON-RPC subscriptions sent on the same socket right after the ack (2026-09-23:
    /// `slotSubscribe`, one small message per slot — the slot clock the node1 measurement is read
    /// against).  Their notifications are recorded as WS text frames and not parsed by the ingest.
    pub extra_requests: Vec<String>,
}

/// `slotSubscribe`: the RPC node's own slot clock, one notification per slot.
pub fn slot_subscribe_request(id: u64) -> String {
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "slotSubscribe" }).to_string()
}

/// The live source: a tokio task streams into a bounded channel; `next()` blocks on it from
/// the consumer thread.  `None` once the task has ended (stop, or fatal).
pub struct LiveWsSource {
    stream: StreamId,
    rx: mpsc::Receiver<Record>,
    stop: Arc<AtomicBool>,
    pub stats: Arc<WsStats>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl LiveWsSource {
    pub fn spawn(rt: &tokio::runtime::Handle, cfg: WsSourceCfg, key: ApiKey, clock: LiveClock, meter: Arc<CreditMeter>) -> Self {
        let (tx, rx) = mpsc::channel(cfg.channel_capacity.max(16));
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(WsStats::default());
        let task = Task { cfg, key, clock, meter, tx, stop: stop.clone(), stats: stats.clone(), gap_pending: AtomicBool::new(false), streamed: AtomicBool::new(false) };
        let stream = task.cfg.feed.stream();
        let handle = rt.spawn(async move { task.run().await });
        Self { stream, rx, stop, stats, task: Some(handle) }
    }

    /// Asks the task to close the socket and end; `next()` then drains and returns `None`.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// The shared stop flag (a timer thread sets it).
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    /// Non-blocking read (the merged consumer).
    pub fn try_next(&mut self) -> TryNext {
        match self.rx.try_recv() {
            Ok(r) => TryNext::Record(r),
            Err(mpsc::error::TryRecvError::Empty) => TryNext::Empty,
            Err(mpsc::error::TryRecvError::Disconnected) => TryNext::Closed,
        }
    }

    pub fn take_task(&mut self) -> Option<tokio::task::JoinHandle<()>> {
        self.task.take()
    }
}

impl Source for LiveWsSource {
    fn id(&self) -> StreamId {
        self.stream
    }

    fn next(&mut self) -> Option<Record> {
        self.rx.blocking_recv()
    }
}

/// The result of a non-blocking read.
#[derive(Debug)]
pub enum TryNext {
    Record(Record),
    Empty,
    Closed,
}

struct Task {
    cfg: WsSourceCfg,
    key: ApiKey,
    clock: LiveClock,
    meter: Arc<CreditMeter>,
    tx: mpsc::Sender<Record>,
    stop: Arc<AtomicBool>,
    stats: Arc<WsStats>,
    /// a gap marker is owed before the next data record (`ws.rs:14-19`)
    gap_pending: AtomicBool,
    streamed: AtomicBool,
}

enum Exit {
    Shutdown,
    Lost { reason: String, streamed_for: Duration },
}

struct Failure {
    error: String,
    rejected: bool,
}

impl Task {
    fn stream(&self) -> StreamId {
        self.cfg.feed.stream()
    }

    fn redact(&self, s: &str) -> String {
        redact(s, Some(self.key.expose()))
    }

    fn control(&self, ev: Control) {
        let (u, m) = self.clock.stamp();
        if self.tx.try_send(Record::control(u, m, &ev)).is_err() {
            self.stats.control_drops.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The scorer's `run` (`ws.rs:419-479`): connect / stream / backoff until stopped or fatal.
    async fn run(self) {
        let mut backoff = Backoff::new();
        let mut attempt: u64 = 0;
        let mut subscribed: u64 = 0;
        let mut rejections: u32 = 0;
        loop {
            if self.stop.load(Ordering::Relaxed) {
                break;
            }
            // review A7 / G2: a list feed never subscribes an empty list — it waits here,
            // unconnected (no subscription, no connection credit), for a reload with an address
            if !self.wait_for_list().await {
                break;
            }
            attempt += 1;
            let url = endpoint_with_key(&self.cfg.url, self.key.expose());
            self.control(Control::Connect { stream: self.stream(), endpoint: self.cfg.url.clone() });
            info!(stream = ?self.stream(), attempt, endpoint = %self.cfg.url, "connecting");
            let result = self.session(&url).await;
            self.stats.connected.store(false, Ordering::Relaxed);
            match result {
                Ok(Exit::Shutdown) => break,
                Ok(Exit::Lost { reason, streamed_for }) => {
                    subscribed += 1;
                    rejections = 0;
                    backoff.session_ended(streamed_for);
                    warn!(stream = ?self.stream(), reason = %reason, streamed_secs = streamed_for.as_secs(), "connection lost; reconnecting");
                    self.stats.set_error(reason.clone());
                    self.control(Control::Close { stream: self.stream(), reason });
                }
                Err(f) => {
                    self.stats.set_error(f.error.clone());
                    rejections = if f.rejected { rejections + 1 } else { 0 };
                    let limit = if subscribed == 0 { MAX_REJECTIONS_BEFORE_SUBSCRIBED } else { MAX_REJECTIONS_AFTER_SUBSCRIBED };
                    if rejections >= limit {
                        let reason = format!("the endpoint rejected the key or the subscription {rejections} times in a row; last error: {}", f.error);
                        warn!(stream = ?self.stream(), reason = %reason, "stopping the stream (fatal)");
                        self.stats.fatal.store(true, Ordering::Relaxed);
                        self.control(Control::Close { stream: self.stream(), reason });
                        break;
                    }
                    warn!(stream = ?self.stream(), error = %f.error, rejected = f.rejected, rejections, "connection failed; reconnecting");
                    self.control(Control::Close { stream: self.stream(), reason: f.error });
                }
            }
            if self.stop.load(Ordering::Relaxed) {
                break;
            }
            self.mark_gap();
            self.stats.reconnects.fetch_add(1, Ordering::Relaxed);
            let delay = backoff.next_delay();
            self.control(Control::Reconnect { stream: self.stream(), attempt, backoff_ms: delay.as_millis() as u64 });
            let slept = tokio::time::timeout(delay, self.wait_stop()).await;
            if slept.is_ok() {
                break;
            }
        }
        // dropping `tx` closes the channel: the consumer's `next()` returns `None`
    }

    /// A list feed (`dynamic`) whose list leaves nothing to subscribe waits until a reload brings
    /// an address (`true`) or the run stops (`false`); every other feed passes at once.  The list
    /// can only be empty here at start: `DynamicInclude::set` keeps the last non-empty list and the
    /// mute never takes the last address.
    async fn wait_for_list(&self) -> bool {
        let Some(d) = self.cfg.dynamic.as_ref().filter(|_| self.cfg.feed.is_sparse()) else { return true };
        let mut said = false;
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return false;
            }
            if !d.addrs().is_empty() {
                return true;
            }
            if !said {
                said = true;
                warn!(stream = ?self.stream(), "the follow list leaves nothing to subscribe: not connected until a reload brings an address");
            }
            tokio::time::sleep(LIST_WAIT_POLL).await;
        }
    }

    async fn wait_stop(&self) {
        while !self.stop.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    fn mark_gap(&self) {
        if self.streamed.load(Ordering::Relaxed) {
            self.gap_pending.store(true, Ordering::Relaxed);
        }
    }

    /// One connection: subscribe, await the ack, stream (`ws.rs:483-603`).
    async fn session(&self, url: &str) -> Result<Exit, Failure> {
        let connected = tokio::time::timeout(CONNECT_TIMEOUT, connect_async(url))
            .await
            .map_err(|_| Failure { error: "connect timed out".into(), rejected: false })?;
        let (ws, _resp) = match connected {
            Ok(c) => c,
            Err(tungstenite::Error::Http(resp)) => {
                let status = resp.status().as_u16();
                return Err(Failure { error: format!("websocket connect: HTTP {status}"), rejected: (400..500).contains(&status) });
            }
            Err(e) => return Err(Failure { error: self.redact(&format!("websocket connect: {e}")), rejected: false }),
        };
        self.stats.connections.fetch_add(1, Ordering::Relaxed);
        self.meter.connection(self.stream(), self.clock.stamp().0);
        let (mut sink, mut stream) = ws.split();
        // the pre-confirmation `accountInclude` is the follow list: read it now, and remember
        // the version this session subscribed with (`DynamicInclude`)
        let list_version = self.cfg.dynamic.as_ref().map(|d| d.version());
        let request = match &self.cfg.dynamic {
            Some(d) if self.cfg.feed.is_sparse() => match self.cfg.feed.request_dynamic(&d.addrs(), &d.muted()) {
                Some(r) => r,
                // never an empty include (review A7 / G2): `run` waits for a list before it connects,
                // so this is the race of a list emptied in between — no subscription, the loop waits
                None => return Err(Failure { error: "the follow list leaves no address to subscribe".into(), rejected: false }),
            },
            _ => self.cfg.feed.request(),
        };
        sink.send(Message::Text(request.clone())).await.map_err(|e| Failure { error: self.redact(&format!("subscribe send: {e}")), rejected: false })?;
        self.control(Control::SubscribeSent { stream: self.stream(), request });

        // await the ack (`ws.rs:591-603`): replies normally come first; up to 32 frames are
        // tolerated and the notifications among them forwarded in order
        let ack_deadline = Instant::now() + ACK_TIMEOUT;
        let mut early: Vec<(u64, u64, Message)> = Vec::new();
        let mut acked = false;
        while !acked {
            let next = tokio::time::timeout_at(ack_deadline, stream.next()).await;
            let frame = match next {
                Err(_) => return Err(Failure { error: "no subscription reply within 20 s".into(), rejected: false }),
                Ok(None) => return Err(Failure { error: "stream ended before the subscription reply".into(), rejected: false }),
                Ok(Some(Err(e))) => return Err(Failure { error: self.redact(&format!("socket error before the ack: {e}")), rejected: false }),
                Ok(Some(Ok(f))) => f,
            };
            let (u, m) = self.clock.stamp();
            match &frame {
                Message::Text(t) if t.len() < 1024 => match WsNotification::parse(t) {
                    Ok(WsText::Reply(r)) if r.id == Some(SUBSCRIBE_REQUEST_ID) => {
                        if let Some(err) = r.error {
                            return Err(Failure { error: self.redact(&format!("subscription rejected: {err}")), rejected: true });
                        }
                        let sub = r.result.as_ref().and_then(|v| v.as_u64()).unwrap_or(0);
                        self.control(Control::Ack { stream: self.stream(), subscription: sub });
                        acked = true;
                        continue;
                    }
                    _ => early.push((u, m, frame)),
                },
                Message::Ping(p) => {
                    let _ = sink.send(Message::Pong(p.clone())).await;
                }
                Message::Close(f) => return Err(Failure { error: format!("closed before the ack: {f:?}"), rejected: false }),
                _ => early.push((u, m, frame)),
            }
            if early.len() > MAX_FRAMES_BEFORE_ACK {
                return Err(Failure { error: "no subscription reply within 32 frames".into(), rejected: false });
            }
        }
        for r in &self.cfg.extra_requests {
            sink.send(Message::Text(r.clone())).await.map_err(|e| Failure { error: self.redact(&format!("extra subscribe send: {e}")), rejected: false })?;
            self.control(Control::SubscribeSent { stream: self.stream(), request: r.clone() });
        }
        for (u, m, f) in early.drain(..) {
            self.forward(u, m, f);
        }

        let acked_at = Instant::now();
        self.stats.connected.store(true, Ordering::Relaxed);
        let now_ms = self.clock.mono_ns() / 1_000_000;
        // preconf and preprocessed: data silence is expected (a listed wallet trades when it
        // trades, SPEC §3.2); only a missing pong reconnects — the watchdog is fed by pongs, warn
        // = reconnect = 60 s
        let preconf = self.cfg.feed.is_sparse();
        let mut watchdog = if preconf {
            SilenceWatchdog::new(self.cfg.silence_reconnect, self.cfg.silence_reconnect, now_ms)
        } else {
            SilenceWatchdog::new(self.cfg.silence_warn, self.cfg.silence_reconnect, now_ms)
        };
        let mut ping = tokio::time::interval(PING_INTERVAL);
        ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ping.tick().await;
        let mut mark = tokio::time::interval(CLOCK_MARK_INTERVAL);
        mark.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        mark.tick().await;
        let mut data_frames: u64 = 0;
        let lost: Option<String> = loop {
            tokio::select! {
                frame = stream.next() => match frame {
                    Some(Ok(f)) => {
                        let (u, m) = self.clock.stamp();
                        match f {
                            Message::Ping(p) => {
                                self.control(Control::Ping { stream: self.stream() });
                                if let Err(e) = sink.send(Message::Pong(p)).await {
                                    break Some(self.redact(&format!("pong failed: {e}")));
                                }
                            }
                            Message::Pong(_) => {
                                self.control(Control::Pong { stream: self.stream() });
                                if preconf {
                                    watchdog.alive(m / 1_000_000);
                                }
                            }
                            Message::Close(f) => break Some(format!("server closed the socket: {f:?}")),
                            Message::Frame(_) => {}
                            other => {
                                data_frames += 1;
                                if !preconf {
                                    watchdog.alive(m / 1_000_000);
                                }
                                self.forward(u, m, other);
                            }
                        }
                    }
                    Some(Err(e)) => break Some(self.redact(&format!("socket error: {e}"))),
                    None => break Some("stream ended".to_string()),
                },
                _ = ping.tick() => {
                    if let Err(e) = sink.send(Message::Ping(Vec::new())).await {
                        break Some(self.redact(&format!("ping failed: {e}")));
                    }
                    debug!(stream = ?self.stream(), "ping sent");
                }
                _ = mark.tick() => {
                    let (u, m) = self.clock.stamp();
                    let now_ms = m / 1_000_000;
                    let silent = watchdog.silent_ms(now_ms);
                    self.stats.silent_ms.store(silent, Ordering::Relaxed);
                    let health = self.stats.health();
                    let payload = serde_json::to_vec(&ClockMark { stream: self.stream(), slot: self.stats.highest_slot.load(Ordering::Relaxed), unix_ns: u, mono_ns: m, health }).unwrap_or_default();
                    if self.tx.try_send(Record::new(kind::CLOCK, u, m, 0, payload)).is_err() {
                        self.stats.control_drops.fetch_add(1, Ordering::Relaxed);
                    }
                    match watchdog.check(now_ms) {
                        Silence::Ok => {}
                        Silence::Warn => {
                            warn!(stream = ?self.stream(), silent_ms = silent, "no frames");
                            self.control(Control::Silence { stream: self.stream(), silent_ms: silent, warn: true });
                        }
                        Silence::Reconnect => {
                            self.control(Control::Silence { stream: self.stream(), silent_ms: silent, warn: false });
                            break Some(format!("forced by the watchdog (silence {silent} ms)"));
                        }
                    }
                    if self.stop.load(Ordering::Relaxed) {
                        break None;
                    }
                    // the follow list changed: end the session so the next one subscribes with
                    // the new `accountInclude` (SPEC §3.2, see `DynamicInclude`)
                    if let (Some(v0), Some(d)) = (list_version, self.cfg.dynamic.as_ref()) {
                        if d.version() != v0 {
                            break Some("the follow list changed; re-subscribing".to_string());
                        }
                    }
                }
            }
        };
        let _ = sink.close().await;
        Ok(match lost {
            None => Exit::Shutdown,
            Some(reason) => Exit::Lost { reason, streamed_for: if data_frames > 0 { acked_at.elapsed() } else { Duration::ZERO } },
        })
    }

    /// Hands a data frame to the consumer without blocking (`ws.rs:786-827`): a pending gap
    /// marker goes first; a full channel drops the record, counts it and owes a gap.
    fn forward(&self, u: u64, m: u64, frame: Message) {
        let record = match frame {
            Message::Text(t) => {
                let n = t.len() as u64;
                self.stats.bytes.fetch_add(n, Ordering::Relaxed);
                if self.stream() == StreamId::Ws {
                    self.meter.ws_bytes(n, u);
                    let slot = scan_slot(&t);
                    Record::new(kind::WS_TEXT, u, m, slot, t.into_bytes())
                } else if self.stream() == StreamId::Preproc {
                    // the same on the preprocessed socket: kind 12, the PREPROC file
                    Record::new(kind::PREPROC_TEXT, u, m, 0, t.into_bytes())
                } else {
                    // a JSON-RPC reply on the pre-confirmation socket (its data frames are
                    // binary): kind 8, so it lands in the PRECONF file and is never parsed as
                    // a `transactionSubscribe` notification
                    Record::new(kind::PRECONF_TEXT, u, m, 0, t.into_bytes())
                }
            }
            Message::Binary(b) => {
                let n = b.len() as u64;
                self.stats.bytes.fetch_add(n, Ordering::Relaxed);
                match self.stream() {
                    StreamId::Preconf => {
                        self.meter.preconf_message(u);
                        let slot = PreconfFrame::slot_hint(&b);
                        Record::new(kind::PRECONF, u, m, slot, b)
                    }
                    StreamId::Preproc => {
                        // 0.1 credits a message; the slot sits at the same bytes 1..9
                        self.meter.preproc_message(u);
                        let slot = PreconfFrame::slot_hint(&b);
                        Record::new(kind::PREPROC, u, m, slot, b)
                    }
                    _ => {
                        self.meter.ws_bytes(n, u);
                        match String::from_utf8(b) {
                            Ok(t) => {
                                let slot = scan_slot(&t);
                                Record::new(kind::WS_TEXT, u, m, slot, t.into_bytes())
                            }
                            Err(_) => {
                                debug!("dropping a non-UTF-8 binary frame on the text feed");
                                return;
                            }
                        }
                    }
                }
            }
            _ => return,
        };
        self.stats.frames.fetch_add(1, Ordering::Relaxed);
        if record.slot_hint > 0 {
            self.stats.highest_slot.fetch_max(record.slot_hint, Ordering::Relaxed);
        }
        self.streamed.store(true, Ordering::Relaxed);
        if self.gap_pending.load(Ordering::Relaxed) {
            let gap = Record::control(u, m, &Control::Gap { feeds: vec![self.stream()], through_slot: None });
            match self.tx.try_send(gap) {
                Ok(()) => {
                    self.gap_pending.store(false, Ordering::Relaxed);
                    self.stats.gaps.fetch_add(1, Ordering::Relaxed);
                }
                Err(_) => {
                    self.count_drop();
                    return;
                }
            }
        }
        match self.tx.try_send(record) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(_)) => {
                self.gap_pending.store(true, Ordering::Relaxed);
                self.count_drop();
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                self.gap_pending.store(true, Ordering::Relaxed);
                warn!("consumer channel closed; dropping a frame");
            }
        }
    }

    fn count_drop(&self) {
        let n = self.stats.drops.fetch_add(1, Ordering::Relaxed) + 1;
        if n == 1 || n.is_power_of_two() {
            warn!(stream = ?self.stream(), dropped = n, "consumer channel full; dropping frames (the affected slots will be voided)");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{PAMM, PUMP};

    /// DECISIONS 44 / SPEC §3.2: the shadow bot's DEFAULT subscription carries pump.fun alone.
    /// PumpSwap was measured at ~5× pump.fun on this feed (47,875 credits per 10 minutes for the
    /// pair ≈ 6.9 M/day), so it is opt-in per config key and never a default.
    #[test]
    fn default_ws_programs_are_pump_only() {
        let ws = crate::config::WsEndpoint { enabled: true, url: "wss://mainnet.helius-rpc.com".into(), programs: vec!["pump".into()], slot_clock: false };
        let include = ws.include().expect("include");
        assert_eq!(include, vec![PUMP], "pump.fun alone");
        let req = transaction_subscribe_request(1, &include, "processed");
        let v: serde_json::Value = serde_json::from_str(&req).expect("json");
        let acc = v["params"][0]["accountInclude"].as_array().expect("array");
        assert_eq!(acc.len(), 1, "one program in the default request: {acc:?}");
        assert_eq!(acc[0], PUMP.to_string());
        assert!(!req.contains(&PAMM.to_string()), "PumpSwap is not in the default request");
        // it is reachable, but only when the operator adds it
        let both = crate::config::WsEndpoint { enabled: true, url: String::new(), programs: vec!["pump".into(), "pamm".into()], slot_clock: false };
        assert_eq!(both.include().expect("include"), vec![PUMP, PAMM]);
        // and an unknown name is refused, never silently dropped
        let bad = crate::config::WsEndpoint { enabled: true, url: String::new(), programs: vec!["meteora".into()], slot_clock: false };
        assert!(bad.include().is_err());
    }

    #[test]
    fn ws_request_has_v1_integer() {
        let req = transaction_subscribe_request(1, &[PUMP, PAMM], "processed");
        let v: serde_json::Value = serde_json::from_str(&req).expect("json");
        assert_eq!(v["method"], "transactionSubscribe");
        assert_eq!(v["id"], 1);
        assert_eq!(v["params"][1]["maxSupportedTransactionVersion"], serde_json::Value::Number(1.into()));
        assert!(v["params"][1]["maxSupportedTransactionVersion"].is_u64(), "an integer, never a string");
        assert_eq!(v["params"][1]["encoding"], "base64");
        assert_eq!(v["params"][1]["transactionDetails"], "full");
        assert_eq!(v["params"][1]["commitment"], "processed");
        assert_eq!(v["params"][0]["vote"], false);
        assert_eq!(v["params"][0]["failed"], false);
        assert_eq!(v["params"][0]["accountInclude"][0], PUMP.to_string());
        assert_eq!(v["params"][0]["accountInclude"][1], PAMM.to_string());
        assert!(req.contains("\"maxSupportedTransactionVersion\":1"));
        // the preconf request shape (`streams.md:109-110`)
        let keys: Vec<Pubkey> = (0..600u32).map(|i| Pubkey::new_from_array({ let mut a = [0u8; 32]; a[..4].copy_from_slice(&i.to_le_bytes()); a })).collect();
        let p: serde_json::Value = serde_json::from_str(&preconf_subscribe_request(1, &keys, &["fra".into(), "ams".into()], false, &[PUMP], false, &[], &[])).expect("json");
        assert_eq!(p["params"][0]["accountRequired"], serde_json::json!([PUMP.to_string()]), "accountRequired restricts the feed to pump trades");
        assert_eq!(p["method"], "preconfSubscribe");
        assert_eq!(p["params"][0]["includeBam"], false);
        assert_eq!(p["params"][0]["failed"], false);
        assert_eq!(p["params"][0]["regionInclude"], serde_json::json!(["fra", "ams"]));
        assert_eq!(p["params"][0]["accountInclude"].as_array().map(|a| a.len()), Some(500), "capped at 500");
        // an empty region list OMITS the field (every region streams); the BAM switch passes through
        let all: serde_json::Value = serde_json::from_str(&preconf_subscribe_request(1, &keys, &[], true, &[], false, &[], &[])).expect("json");
        assert_eq!(all["params"][0]["accountRequired"], serde_json::json!([]));
        assert!(all["params"][0].get("regionInclude").is_none(), "no regionInclude → all regions");
        assert_eq!(all["params"][0]["includeBam"], true);
        assert_eq!(serde_json::from_str::<serde_json::Value>(&preconf_unsubscribe_request(2, 24040)).unwrap()["params"][0], 24040);
        assert_eq!(endpoint_with_key("wss://mainnet.helius-rpc.com", "K"), "wss://mainnet.helius-rpc.com/?api-key=K");
        assert_eq!(endpoint_with_key("wss://x/?a=1", "K"), "wss://x/?a=1&api-key=K");
    }

    #[test]
    fn the_follow_list_goes_out_as_signers_on_preconf_and_as_accounts_on_preprocessed() {
        let keys: Vec<Pubkey> = (0..600u32).map(|i| Pubkey::new_from_array({ let mut a = [0u8; 32]; a[..4].copy_from_slice(&i.to_le_bytes()); a })).collect();
        // preconf, by signer: `signerInclude` carries the list and `accountInclude` is ABSENT (an
        // empty list would still be "no constraint", an absent one cannot be misread)
        let p: serde_json::Value = serde_json::from_str(&preconf_subscribe_request(1, &keys, &[], true, &[PUMP], true, &[], &[])).expect("json");
        let f = &p["params"][0];
        assert_eq!(f["signerInclude"].as_array().map(|a| a.len()), Some(500), "capped at 500 like every preconf list");
        assert!(f.get("accountInclude").is_none());
        assert_eq!(f["accountRequired"], serde_json::json!([PUMP.to_string()]));
        assert_eq!(f["failed"], false);
        assert_eq!(f["includeBam"], true);
        // by account (the request of every run before 2026-10-03, to the byte of its fields)
        let p: serde_json::Value = serde_json::from_str(&preconf_subscribe_request(1, &keys[..3], &[], false, &[PUMP], false, &[], &[])).expect("json");
        assert_eq!(p["params"][0]["accountInclude"].as_array().map(|a| a.len()), Some(3));
        assert!(p["params"][0].get("signerInclude").is_none());
        // the feed builds the same request, and a reloaded list takes the same shape
        let feed = Feed::Preconf { include: keys[..3].to_vec(), regions: vec![], include_bam: false, required: vec![PUMP], by_signer: true, any: vec![], exclude: vec![] };
        assert_eq!(feed.request(), preconf_subscribe_request(SUBSCRIBE_REQUEST_ID, &keys[..3], &[], false, &[PUMP], true, &[], &[]));
        assert_eq!(feed.request_with(&keys[..2]), preconf_subscribe_request(SUBSCRIBE_REQUEST_ID, &keys[..2], &[], false, &[PUMP], true, &[], &[]));
        assert!(feed.is_sparse());
        assert_eq!(feed.stream(), StreamId::Preconf);

        // preprocessed: `params` is an object, the list is `accountInclude` (≤ 5,000), the
        // programs are `accountRequired`
        let req = preprocessed_subscribe_request(1, &keys, &[PUMP], &[]);
        let v: serde_json::Value = serde_json::from_str(&req).expect("json");
        assert_eq!(v["method"], "preprocessedSubscribe");
        assert!(v["params"].is_object(), "an object, not the pre-confirmation method's array");
        assert_eq!(v["params"]["accountInclude"].as_array().map(|a| a.len()), Some(600));
        assert_eq!(v["params"]["accountRequired"], serde_json::json!([PUMP.to_string()]));
        assert_eq!(v["params"]["accountExclude"], serde_json::json!([]));
        assert!(v["params"].get("signerInclude").is_none() && v["params"].get("failed").is_none(), "this method has neither filter");
        let feed = Feed::Preprocessed { include: keys[..4].to_vec(), required: vec![PUMP], exclude: vec![] };
        assert_eq!(feed.request(), preprocessed_subscribe_request(SUBSCRIBE_REQUEST_ID, &keys[..4], &[PUMP], &[]));
        assert!(feed.is_sparse());
        assert_eq!(feed.stream(), StreamId::Preproc);
        assert!(!Feed::Transactions { include: vec![PUMP], commitment: "processed".into() }.is_sparse());
    }

    /// DECISIONS 91(n): only what the bot acts on — a listed signer, on pump, referencing pump's
    /// buy marker OR its launch marker — and nothing from an excluded program.
    #[test]
    fn the_preconf_request_carries_only_buys_and_launches_of_listed_signers() {
        use crate::wire::{PUMP_GLOBAL_VOLUME_ACCUMULATOR as BUY, PUMP_MINT_AUTHORITY as CREATE};
        let keys: Vec<Pubkey> = (0..3u8).map(|i| Pubkey::new_from_array([i + 1; 32])).collect();
        let router = Pubkey::new_from_array([0xAB; 32]);
        let feed = Feed::Preconf { include: keys.clone(), regions: vec![], include_bam: true, required: vec![PUMP], by_signer: true, any: vec![BUY, CREATE], exclude: vec![router] };
        let v: serde_json::Value = serde_json::from_str(&feed.request()).expect("json");
        let f = &v["params"][0];
        assert_eq!(f["signerInclude"], serde_json::json!(keys.iter().map(|k| k.to_string()).collect::<Vec<_>>()), "signed by a listed address");
        assert_eq!(f["accountRequired"], serde_json::json!([PUMP.to_string()]), "and touches pump");
        assert_eq!(f["accountInclude"], serde_json::json!([BUY.to_string(), CREATE.to_string()]), "and is a buy or a launch");
        assert_eq!(f["accountExclude"], serde_json::json!([router.to_string()]), "and not through an excluded program");
        assert_eq!(f["failed"], false, "and did not fail on the leader");
        // a reloaded list keeps every other filter
        let w: serde_json::Value = serde_json::from_str(&feed.request_with(&keys[..1])).expect("json");
        assert_eq!(w["params"][0]["signerInclude"].as_array().map(|a| a.len()), Some(1));
        assert_eq!(w["params"][0]["accountInclude"], f["accountInclude"]);
        // without the signer filter the list is `accountInclude` and `any` cannot be sent
        let by_account: serde_json::Value = serde_json::from_str(&preconf_subscribe_request(1, &keys, &[], true, &[PUMP], false, &[BUY], &[])).expect("json");
        assert_eq!(by_account["params"][0]["accountInclude"].as_array().map(|a| a.len()), Some(3), "the list, not the markers");
        // the decoded-shred feed takes an exclude list too
        let pre = Feed::Preprocessed { include: keys.clone(), required: vec![PUMP, BUY], exclude: vec![router] };
        let p: serde_json::Value = serde_json::from_str(&pre.request()).expect("json");
        assert_eq!(p["params"]["accountRequired"], serde_json::json!([PUMP.to_string(), BUY.to_string()]));
        assert_eq!(p["params"]["accountExclude"], serde_json::json!([router.to_string()]));
        // a muted wallet: out of the list everywhere, and excluded on the feed that matches mentions
        let p: serde_json::Value = serde_json::from_str(&pre.request_dynamic(&keys[1..], &keys[..1]).expect("a list")).expect("json");
        assert_eq!(p["params"]["accountInclude"].as_array().map(|a| a.len()), Some(2));
        assert_eq!(p["params"]["accountExclude"], serde_json::json!([router.to_string(), keys[0].to_string()]));
        let f: serde_json::Value = serde_json::from_str(&feed.request_dynamic(&keys[1..], &keys[..1]).expect("a list")).expect("json");
        assert_eq!(f["params"][0]["signerInclude"].as_array().map(|a| a.len()), Some(2));
        assert_eq!(f["params"][0]["accountExclude"], serde_json::json!([router.to_string()]), "the signer filter needs no exclusion");
    }

    // ---------------------------------------------------------------- review 2026-10-03 (A7 / G2)

    /// Review A7 (the reviewer's test, `A_streams/tests/dynamic_include_empty_list.rs`, adapted):
    /// Helius reads an empty `signerInclude` as "every signer".  The request of the LIST path is
    /// refused when the list is empty.  The raw builders still take an empty include: `hft-bot
    /// feed-lead` subscribes pump-wide on purpose (`tools.rs`), never through a list.
    #[test]
    fn a_preconf_request_never_goes_out_without_a_signer_list() {
        let feed = Feed::Preconf { include: Vec::new(), regions: Vec::new(), include_bam: true, required: vec![PUMP], by_signer: true, any: Vec::new(), exclude: Vec::new() };
        assert!(feed.request_dynamic(&[], &[]).is_none(), "a pre-confirmation subscription with no signer list streams the whole network");
        let a = Pubkey::new_from_array([1; 32]);
        let v: serde_json::Value = serde_json::from_str(&feed.request_dynamic(&[a], &[]).expect("one signer")).expect("json");
        assert_eq!(v["params"][0]["signerInclude"].as_array().map(|x| x.len()), Some(1), "a list of one is a request");
    }

    /// G2 (`G_scorer/tests/bot_preproc_empty_list.rs`, adapted to the list path): an empty follow
    /// list with `accountRequired [pump]` would stream every pump transaction at 0.1 credits each.
    #[test]
    fn an_empty_follow_list_never_subscribes_the_whole_program() {
        let feed = Feed::Preprocessed { include: Vec::new(), required: vec![PUMP], exclude: Vec::new() };
        assert!(feed.request_dynamic(&[], &[]).is_none(), "an empty accountInclude with accountRequired [pump] streams every pump transaction");
        assert!(feed.request_dynamic(&[], &[Pubkey::new_from_array([1; 32])]).is_none(), "muted addresses are not a list");
    }

    /// Review A7: a list feed whose list is empty at start does not connect — no subscription, no
    /// connection credit — until a reload brings an address; then it subscribes.  The endpoint has
    /// a scheme no client speaks, so an attempt fails before any socket opens: the test watches the
    /// `connect` record the task writes before every attempt.
    #[test]
    fn review_a7_a_list_feed_waits_for_an_address_before_it_connects() {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("runtime");
        let d = Arc::new(DynamicInclude::new(Vec::new()));
        let feed = Feed::Preconf { include: Vec::new(), regions: Vec::new(), include_bam: true, required: vec![PUMP], by_signer: true, any: Vec::new(), exclude: Vec::new() };
        let cfg = WsSourceCfg { url: "notws://no.network".into(), feed, channel_capacity: 64, silence_warn: SILENCE_WARN, silence_reconnect: SILENCE_RECONNECT, dynamic: Some(d.clone()), extra_requests: Vec::new() };
        let mut src = LiveWsSource::spawn(rt.handle(), cfg, ApiKey::test_key("k"), LiveClock::new(), Arc::new(CreditMeter::new()));
        let connects = |src: &mut LiveWsSource| -> usize {
            let mut n = 0;
            while let TryNext::Record(r) = src.try_next() {
                if matches!(r.as_control(), Some(Control::Connect { .. })) {
                    n += 1;
                }
            }
            n
        };
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(connects(&mut src), 0, "an empty list: no connect, no subscription");
        assert_eq!(src.stats.connections.load(Ordering::Relaxed), 0);
        // the scorer's next round lists an address: the feed connects
        assert_eq!(d.set(vec![Pubkey::new_from_array([1; 32])]), super::super::merge::ListUpdate::Changed);
        let t0 = std::time::Instant::now();
        let mut seen = 0;
        while seen == 0 && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(50));
            seen += connects(&mut src);
        }
        assert!(seen > 0, "a list with an address is subscribed");
        src.stop();
    }

    #[test]
    fn silence_watchdog_reconnects_at_60s() {
        let mut w = SilenceWatchdog::new(SILENCE_WARN, SILENCE_RECONNECT, 1_000);
        assert_eq!(w.check(1_000), Silence::Ok);
        assert_eq!(w.check(20_999), Silence::Ok);
        assert_eq!(w.check(21_000), Silence::Warn, "warn at 20 s of silence");
        assert_eq!(w.check(30_000), Silence::Ok, "warned once");
        assert_eq!(w.check(60_999), Silence::Ok);
        assert_eq!(w.check(61_000), Silence::Reconnect, "reconnect at 60 s");
        assert_eq!(w.silent_ms(61_000), 60_000);
        // a frame resets both
        w.alive(61_000);
        assert_eq!(w.check(80_000), Silence::Ok);
        assert_eq!(w.check(81_000), Silence::Warn);
        assert_eq!(w.check(121_000), Silence::Reconnect);
        // backoff: 1, 2, 4, … 30, reset only after a healthy session
        let mut b = Backoff::new();
        assert_eq!(b.next_delay(), Duration::from_secs(1));
        assert_eq!(b.next_delay(), Duration::from_secs(2));
        assert_eq!(b.next_delay(), Duration::from_secs(4));
        for _ in 0..10 {
            b.next_delay();
        }
        assert_eq!(b.next_delay(), BACKOFF_MAX);
        b.session_ended(Duration::from_secs(59));
        assert_eq!(b.next_delay(), BACKOFF_MAX);
        b.session_ended(Duration::from_secs(60));
        assert_eq!(b.next_delay(), BACKOFF_MIN);
    }
}
