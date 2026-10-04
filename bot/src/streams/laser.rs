//! The LaserStream gRPC backbone (bot/SPEC.md §3.2, §12), behind the cargo feature
//! `laserstream`.  Written compile-only in step 4; **wired into run mode on 2026-09-21** (Phase 3):
//! `main` spawns `LiveLaserSource` when `streams.laserstream.enabled`, with its own kind-3
//! recorder, merged by arrival time with the WebSocket sources (`merge::TryNextSource`), and
//! `ingest::on_laser` hands each transaction to the same `detect_and_log` as the WebSocket path.
//! The run-mode helpers at the foot of this file (`failed`, `truth`, `pump_events`,
//! `signature_b58`) are what that handler reads off the meta.  Never connected before the
//! Helius Professional key exists (SPEC §13, the plan is the user's call).
//!
//! What it is (`bot/facts/streams.md:13`, `crate_deps.md` §4.2 [doc: Helius, crates.io]):
//! LaserStream is wire-compatible with Yellowstone gRPC, so the client is
//! `yellowstone-grpc-client 13.5` + `yellowstone-grpc-proto 12.7` + `tonic 0.14` with the **ring**
//! provider and webpki roots (never `aws-lc-rs`, never `native-tls`).  `helius-laserstream` is
//! deliberately NOT used: it would put two `tonic`s, two `prost`s and a third `solana-pubkey` line
//! in the tree for a reconnect loop the bot needs anyway (`crate_deps.md:135-142`).
//!
//! Four things this file is careful about, each from the sheet:
//! 1. **One `SubscribeRequest`**, to the pump.fun and PumpSwap PROGRAM ids as `account_include` on
//!    a `transactions` filter at `processed` (SPEC §3.2: the backbone is the system of record for
//!    positions, exits and the curve state).  `failed: false`, `vote: false`.
//! 2. **`from_slot`** on reconnect, so the gap is replayed rather than skipped — Helius keeps
//!    ~216,000 slots (≈ 24 h) (`crate_deps.md:110-113`).  The slot is the highest one this source
//!    has delivered, never a wall clock.  The replay's TRIGGERS are old, though they arrive with
//!    fresh stamps: the resubscription reads the server's head and its Gap voids every trigger up
//!    to it (review A5, 2026-10-03, `Task::replay_head_gap`).
//! 3. **The `x-token` is the Helius key from the environment**, never from the manifest, never in
//!    a log: every error string goes through `config::redact` before it is recorded (CLAUDE.md §7).
//! 4. **Pings are sent on the open sink, not in the initial request** — and each ping carries the
//!    subscription's own filters, so a server that reads a request as the new filter set cannot
//!    silently unsubscribe us.
//!
//! The update is recorded as kind-3 (`frame::kind::LASER`) prost bytes exactly as the recorder
//! contract says (`frame.rs:22-23`), so a replay of the frames re-drives the same pipeline; the
//! decode into the crate's own `TxView` is `tx_view`, which reads the STRUCTURED proto (the
//! message is already decoded on this feed — there are no wire bytes to parse) and fills the same
//! fields `envelope.rs` fills, including the v1 `TransactionConfig` the proto carries
//! (`solana-storage.proto:35-48`).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use yellowstone_grpc_proto::prost::{DecodeError, Message as _};
use solana_pubkey::Pubkey;
use tokio::sync::mpsc;
use tracing::{info, warn};
use yellowstone_grpc_client::{ClientTlsConfig, GeyserGrpcBuilder};
use yellowstone_grpc_proto::prelude::{
    subscribe_update::UpdateOneof, CommitmentLevel, SubscribeRequest, SubscribeRequestFilterAccounts, SubscribeRequestFilterBlocksMeta,
    SubscribeRequestFilterTransactions, SubscribeRequestPing, SubscribeUpdate, SubscribeUpdateTransactionInfo,
};

use super::ws::{Backoff, WsStats};
use super::LiveClock;
use crate::config::{redact, ApiKey};
use crate::envelope::{CompiledIx, Lookup, TxView, V1Config};
use crate::frame::{kind, Control, Record, Source};
use crate::types::{EnvelopeKind, StreamId};

/// The filter name the request registers (it comes back on every `SubscribeUpdate.filters`).
pub const FILTER_NAME: &str = "pump";
/// Live mode (2026-09-21): OUR transactions — `account_include: [hot]`, **`failed: true`** — so a
/// copy that landed and reverted is seen with its error (the verdict of `program/SPEC.md` §5.1)
/// instead of waiting for the deadline.  A transaction matching both filters comes once, with
/// both names in `filters`.
pub const OWN_FILTER: &str = "own";
/// Live mode: the durable-nonce accounts of `keys.nonce_pool` — `nonce_now` arrives with the
/// signature that changed it (§5.1b step 4), no read needed on the fast path.
pub const NONCE_FILTER: &str = "nonces";
/// Live mode: one `BlockMeta` per slot — the blockhash lane's lifetime for sells and SWEEPs.
pub const META_FILTER: &str = "meta";
/// live: every bonding-curve account update (owner = pump, 151 bytes, the `BondingCurve`
/// discriminator) — the creator and the complete flag of held coins follow the ACCOUNT, not the
/// events (2026-09-22: fee-sharing moves the creator between two trades).  ~50 updates/s,
/// ≈ 20 KB/s ≈ 1.5k credits/h; `on_curve_account` ignores coins nobody holds.
pub const CURVES_FILTER: &str = "curves";

/// Client ping cadence on the open sink [design: the same 30 s the WS sources use
/// (`ws::PING_INTERVAL`), well inside any idle timeout].
pub const PING_INTERVAL: Duration = Duration::from_secs(30);
/// Data silence that ends a LaserStream session (the pump.fun firehose never pauses this long).
pub const SILENCE_RECONNECT: Duration = Duration::from_secs(20);
/// Review A5 (2026-10-03): how long a resubscription that replays waits for the head read
/// (`getSlot`) before it voids a conservative span instead.  The replay waits behind it — the
/// first update is read off the stream only after the Gap is in the channel.
pub const HEAD_READ_TIMEOUT: Duration = Duration::from_secs(2);
/// The conservative span when the head read fails: one slot per `FALLBACK_SLOT_MS` of outage —
/// faster than the cluster's ~400 ms slot, so the count errs high — plus `FALLBACK_MARGIN_SLOTS`
/// (≈ 10 s at 400 ms) for the replay's own catch-up.  Over-voiding skips live triggers for a few
/// seconds; under-voiding sends a copy whose deadline has passed on chain and pays its fee.
pub const FALLBACK_SLOT_MS: u64 = 300;
pub const FALLBACK_MARGIN_SLOTS: u64 = 25;

/// The slot a failed head read voids through: `from` plus every slot `outage_ns` could have held
/// at `FALLBACK_SLOT_MS` a slot (a started slot counted), plus `FALLBACK_MARGIN_SLOTS`.  The
/// outage runs from the last data record this process received; with none it is the process's
/// age (a first connect that replays from `LaserCfg::from_slot`, which no shipped config sets).
pub fn fallback_head(from: u64, outage_ns: u64) -> u64 {
    let ms = outage_ns.div_ceil(1_000_000);
    from.saturating_add(ms.div_ceil(FALLBACK_SLOT_MS)).saturating_add(FALLBACK_MARGIN_SLOTS)
}

/// What the source needs to connect (the key is separate, and never printed).
#[derive(Debug, Clone)]
pub struct LaserCfg {
    /// e.g. `https://laserstream-mainnet-fra.helius-rpc.com` (`streams.md:13`)
    pub endpoint: String,
    /// the programs whose transactions the backbone carries: pump.fun and PumpSwap (§3.2)
    pub programs: Vec<Pubkey>,
    /// `processed` on the backbone (SPEC §3.2)
    pub commitment: CommitmentLevel,
    pub channel_capacity: usize,
    /// replay from this slot on the FIRST connect (a restart); later connects use the highest
    /// slot seen.  `None` = start at the head.
    pub from_slot: Option<u64>,
    /// live mode: the hot key → the `own` transactions filter (failed included)
    pub own: Option<Pubkey>,
    /// live mode: the nonce accounts → the `nonces` accounts filter
    pub nonce_accounts: Vec<Pubkey>,
    /// live mode: the `meta` blocks-meta filter (one small message per slot)
    pub blocks_meta: bool,
    /// live mode: the `curves` accounts filter (every pump bonding-curve account update)
    pub curves: bool,
}

impl LaserCfg {
    /// The one `SubscribeRequest` of §3.2 — no ping in it (item 4 above).  Shadow registers the
    /// `pump` filter alone; live adds `own`, `nonces` and `meta` (2026-09-21).
    pub fn request(&self, from_slot: Option<u64>) -> SubscribeRequest {
        let mut transactions = std::collections::HashMap::new();
        transactions.insert(
            FILTER_NAME.to_string(),
            SubscribeRequestFilterTransactions {
                vote: Some(false),
                failed: Some(false),
                signature: None,
                account_include: self.programs.iter().map(|p| p.to_string()).collect(),
                account_exclude: Vec::new(),
                account_required: Vec::new(),
                ..Default::default()
            },
        );
        if let Some(hot) = self.own {
            // `failed: None` — BOTH outcomes.  The first live run (2026-09-22 01:50Z) proved
            // Yellowstone's semantics: `Some(true)` delivers ONLY failed transactions, so our
            // successful buy and sell were never seen on this filter and the position was re-sold
            // 26 times into an already-closed account.
            transactions.insert(
                OWN_FILTER.to_string(),
                SubscribeRequestFilterTransactions {
                    vote: Some(false),
                    failed: None,
                    signature: None,
                    account_include: vec![hot.to_string()],
                    account_exclude: Vec::new(),
                    account_required: Vec::new(),
                    ..Default::default()
                },
            );
        }
        let mut accounts = std::collections::HashMap::new();
        if !self.nonce_accounts.is_empty() {
            accounts.insert(
                NONCE_FILTER.to_string(),
                SubscribeRequestFilterAccounts {
                    account: self.nonce_accounts.iter().map(|p| p.to_string()).collect(),
                    owner: Vec::new(),
                    filters: Vec::new(),
                    nonempty_txn_signature: None,
                    ..Default::default()
                },
            );
        }
        if self.curves {
            use yellowstone_grpc_proto::prelude::{subscribe_request_filter_accounts_filter::Filter, subscribe_request_filter_accounts_filter_memcmp::Data, SubscribeRequestFilterAccountsFilter, SubscribeRequestFilterAccountsFilterMemcmp};
            accounts.insert(
                CURVES_FILTER.to_string(),
                SubscribeRequestFilterAccounts {
                    account: Vec::new(),
                    owner: vec![crate::wire::PUMP.to_string()],
                    filters: vec![
                        SubscribeRequestFilterAccountsFilter { filter: Some(Filter::Datasize(crate::wire::layout::BondingCurve::LEN as u64)) },
                        SubscribeRequestFilterAccountsFilter { filter: Some(Filter::Memcmp(SubscribeRequestFilterAccountsFilterMemcmp { offset: 0, data: Some(Data::Bytes(crate::wire::BONDING_CURVE_DISC.to_vec())) })) },
                    ],
                    nonempty_txn_signature: None,
                    ..Default::default()
                },
            );
        }
        let mut blocks_meta = std::collections::HashMap::new();
        if self.blocks_meta {
            blocks_meta.insert(META_FILTER.to_string(), SubscribeRequestFilterBlocksMeta {});
        }
        SubscribeRequest {
            transactions,
            accounts,
            blocks_meta,
            commitment: Some(self.commitment as i32),
            from_slot,
            ..Default::default()
        }
    }
}

/// `true` when the update came through the named filter (`SubscribeUpdate.filters`).
pub fn via_filter(update: &SubscribeUpdate, name: &str) -> bool {
    update.filters.iter().any(|f| f == name)
}

/// The live LaserStream source: a tokio task streams into a bounded channel, exactly like the
/// WebSocket sources, and `next()` blocks on it from the consumer thread.
pub struct LiveLaserSource {
    rx: mpsc::Receiver<Record>,
    stop: Arc<AtomicBool>,
    pub stats: Arc<WsStats>,
    /// the highest slot delivered — the `from_slot` of the next connect
    pub highest_slot: Arc<AtomicU64>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl LiveLaserSource {
    /// Without a head read: a resubscription that replays voids the conservative span
    /// (`fallback_head`) — the measurement tools' way (`hft-bot feed-lead` decides nothing).
    pub fn spawn(rt: &tokio::runtime::Handle, cfg: LaserCfg, key: ApiKey, clock: LiveClock, meter: Arc<super::rpc::CreditMeter>) -> Self {
        Self::spawn_with_head(rt, cfg, key, clock, meter, None)
    }

    /// `head_rpc` = the RPC endpoint WITHOUT the key (`streams.backfill.url`): after a reconnect
    /// the server's head is read there (`getSlot` at processed, 1 credit on the meter) and every
    /// trigger the replay re-delivers up to it is voided (review A5, 2026-10-03).
    pub fn spawn_with_head(rt: &tokio::runtime::Handle, cfg: LaserCfg, key: ApiKey, clock: LiveClock, meter: Arc<super::rpc::CreditMeter>, head_rpc: Option<&str>) -> Self {
        let (tx, rx) = mpsc::channel(cfg.channel_capacity.max(16));
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(WsStats::default());
        let highest_slot = Arc::new(AtomicU64::new(cfg.from_slot.unwrap_or(0)));
        let head = head_rpc.and_then(|url| match super::rpc::RpcClient::new(url, key.clone(), None) {
            Ok(c) => Some(c),
            Err(e) => {
                warn!(stream = ?StreamId::Laser, error = %e, "no RPC client for the head read: a replay after a reconnect voids the conservative span");
                None
            }
        });
        let task = Task {
            cfg,
            key,
            clock,
            meter,
            tx,
            stop: stop.clone(),
            stats: stats.clone(),
            highest_slot: highest_slot.clone(),
            gap_pending: AtomicBool::new(false),
            gap_through: AtomicU64::new(0),
            last_data_mono: AtomicU64::new(0),
            head,
        };
        let handle = rt.spawn(async move { task.run().await });
        Self { rx, stop, stats, highest_slot, task: Some(handle) }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    pub fn take_task(&mut self) -> Option<tokio::task::JoinHandle<()>> {
        self.task.take()
    }

    pub fn try_next(&mut self) -> super::ws::TryNext {
        match self.rx.try_recv() {
            Ok(r) => super::ws::TryNext::Record(r),
            Err(mpsc::error::TryRecvError::Empty) => super::ws::TryNext::Empty,
            Err(mpsc::error::TryRecvError::Disconnected) => super::ws::TryNext::Closed,
        }
    }
}

impl Source for LiveLaserSource {
    fn id(&self) -> StreamId {
        StreamId::Laser
    }

    fn next(&mut self) -> Option<Record> {
        self.rx.blocking_recv()
    }
}

struct Task {
    cfg: LaserCfg,
    key: ApiKey,
    clock: LiveClock,
    meter: Arc<super::rpc::CreditMeter>,
    tx: mpsc::Sender<Record>,
    stop: Arc<AtomicBool>,
    stats: Arc<WsStats>,
    highest_slot: Arc<AtomicU64>,
    /// review A3 (2026-10-03): a Gap is owed before the next record — a record, or a session's
    /// own Gap, was lost to a full channel (the WebSocket source's rule, `ws.rs` `gap_pending`)
    gap_pending: AtomicBool,
    /// review A5: the slot the owed Gap voids triggers through (0 = none) — the server's head
    /// after a resubscription that replays
    gap_through: AtomicU64,
    /// the receive stamp of the last data record: where the outage a failed head read estimates
    /// began (0 = none this process)
    last_data_mono: AtomicU64,
    /// review A5: the head read (`getSlot` at processed, metered); `None` = no endpoint, a replay
    /// voids the conservative span
    head: Option<super::rpc::RpcClient>,
}

/// Why a session ended, and how long it streamed data (review A2: a healthy session resets the
/// reconnect delay).
struct SessionEnd {
    reason: String,
    streamed_for: Duration,
}

impl SessionEnd {
    /// `data` = data updates this session delivered; a session that delivered none streamed for 0
    /// (the WebSocket's rule: `ws.rs` `session`, from the ack, only with data frames)
    fn after(reason: String, data: u64, subscribed_at: tokio::time::Instant) -> Self {
        Self { reason, streamed_for: if data > 0 { subscribed_at.elapsed() } else { Duration::ZERO } }
    }

    fn before_data(reason: String) -> Self {
        Self { reason, streamed_for: Duration::ZERO }
    }
}

impl Task {
    fn redact(&self, s: &str) -> String {
        redact(s, Some(self.key.expose()))
    }

    fn control(&self, ev: Control) {
        let (u, m) = self.clock.stamp();
        if self.tx.try_send(Record::control(u, m, &ev)).is_err() {
            self.stats.control_drops.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// connect → subscribe → stream → backoff, until stopped.  Every reconnect emits a `gap`
    /// control record first (SPEC §3.4: a gap is never silent) and resubscribes with `from_slot`.
    async fn run(self) {
        let mut backoff = Backoff::new();
        loop {
            if self.stop.load(Ordering::Relaxed) {
                break;
            }
            self.control(Control::Connect { stream: StreamId::Laser, endpoint: self.cfg.endpoint.clone() });
            match self.session().await {
                Ok(()) => break,
                Err(end) => {
                    let d = self.session_lost(&mut backoff, end.reason, end.streamed_for);
                    tokio::time::sleep(d).await;
                }
            }
        }
    }

    /// One session's end: the stats, the `close` record, the gap, and the delay before the next
    /// connect.
    ///
    /// Review A2 (2026-10-03): the delay goes back to 1 s after a session that streamed data for
    /// `HEALTHY_SESSION` (60 s), as on the WebSocket; it used to double for the life of the
    /// process, so from the sixth reconnect every backbone hole lasted ≥ 30 s.  Review A3: the Gap
    /// is owed until it reaches the channel — a full channel used to drop it, and nothing voided.
    fn session_lost(&self, backoff: &mut Backoff, error: String, streamed_for: Duration) -> Duration {
        backoff.session_ended(streamed_for);
        let reason = self.redact(&error);
        warn!(stream = ?StreamId::Laser, error = %reason, streamed_secs = streamed_for.as_secs(), "laserstream session ended");
        *self.stats.last_error.lock().unwrap_or_else(|p| p.into_inner()) = reason.clone();
        self.stats.connected.store(false, Ordering::Relaxed);
        self.stats.reconnects.fetch_add(1, Ordering::Relaxed);
        self.control(Control::Close { stream: StreamId::Laser, reason });
        self.gap_pending.store(true, Ordering::Relaxed);
        self.flush_gap();
        backoff.next_delay()
    }

    /// Puts the owed Gap in the channel; `false` while the channel is full (it stays owed — the
    /// next record waits behind it).
    fn flush_gap(&self) -> bool {
        if !self.gap_pending.load(Ordering::Relaxed) {
            return true;
        }
        let through = self.gap_through.load(Ordering::Relaxed);
        let (u, m) = self.clock.stamp();
        let gap = Control::Gap { feeds: vec![StreamId::Laser], through_slot: (through > 0).then_some(through) };
        if self.tx.try_send(Record::control(u, m, &gap)).is_err() {
            return false;
        }
        self.gap_pending.store(false, Ordering::Relaxed);
        self.gap_through.store(0, Ordering::Relaxed);
        self.stats.gaps.fetch_add(1, Ordering::Relaxed);
        true
    }

    /// Review A5 (2026-10-03): a resubscription that replays from `from`.  LaserStream re-delivers
    /// every update since, each stamped as it arrives, so a trigger of the outage looks fresh to
    /// the age gate, and on a LaserStream-only run its slot is the clock's — the deadline check
    /// passed too.  `head` is the server's slot read once the subscription is up (`read_head`); the
    /// Gap through it is put in the channel before the first replayed update is read, and the
    /// runtime voids every trigger up to it (`Runtime::on_gap`).  A failed read voids
    /// `fallback_head` instead, counted.  Returns the slot voided through.
    fn replay_head_gap(&self, from: u64, head: Result<u64, String>) -> u64 {
        self.stats.head_reads.fetch_add(1, Ordering::Relaxed);
        let through = match head {
            Ok(h) => h.max(from),
            Err(e) => {
                self.stats.head_read_failures.fetch_add(1, Ordering::Relaxed);
                let outage_ns = self.clock.mono_ns().saturating_sub(self.last_data_mono.load(Ordering::Relaxed));
                let through = fallback_head(from, outage_ns);
                warn!(stream = ?StreamId::Laser, error = %self.redact(&e), from, through, "the head read failed: the replay is voided through a conservative span");
                through
            }
        };
        self.gap_through.fetch_max(through, Ordering::Relaxed);
        self.gap_pending.store(true, Ordering::Relaxed);
        self.flush_gap();
        through
    }

    /// The server's current slot (`getSlot` at processed through the bot's RPC endpoint, one
    /// credit on the meter), within `HEAD_READ_TIMEOUT`.
    async fn read_head(&self) -> Result<u64, String> {
        let Some(client) = self.head.as_ref() else { return Err("no RPC endpoint for the head read".into()) };
        match tokio::time::timeout(HEAD_READ_TIMEOUT, client.call(&super::rpc::RpcMethod::GetSlot, &self.meter, self.clock.stamp())).await {
            Ok(Ok(v)) => v.as_u64().ok_or_else(|| format!("getSlot: not a slot: {v}")),
            Ok(Err(e)) => Err(e.to_string()),
            Err(_) => Err(format!("getSlot: no reply within {} ms", HEAD_READ_TIMEOUT.as_millis())),
        }
    }

    async fn session(&self) -> Result<(), SessionEnd> {
        let lost = |e: &dyn std::fmt::Display| SessionEnd::before_data(format!("{e}"));
        // the key travels as the `x-token` metadata header and nowhere else
        let mut client = GeyserGrpcBuilder::from_shared(self.cfg.endpoint.clone())
            .map_err(|e| lost(&e))?
            .x_token(Some(self.key.expose().to_string()))
            .map_err(|e| lost(&e))?
            .tls_config(ClientTlsConfig::new().with_webpki_roots())
            .map_err(|e| lost(&e))?
            .connect()
            .await
            .map_err(|e| lost(&e))?;

        // `from_slot` = the highest slot this source has delivered, so a reconnect replays the
        // gap instead of skipping it (Helius keeps ~24 h of slots)
        let from = match self.highest_slot.load(Ordering::Relaxed) {
            0 => self.cfg.from_slot,
            s => Some(s),
        };
        let request = self.cfg.request(from);
        self.control(Control::SubscribeSent { stream: StreamId::Laser, request: format!("laserstream transactions {:?} from_slot {from:?}", self.cfg.programs) });
        let (mut sink, mut stream) = client.subscribe_with_request(Some(request.clone())).await.map_err(|e| lost(&e))?;
        self.stats.connected.store(true, Ordering::Relaxed);
        self.stats.connections.fetch_add(1, Ordering::Relaxed);
        info!(stream = ?StreamId::Laser, endpoint = %self.cfg.endpoint, "laserstream subscribed");
        // review A5: a replay's head, read now — after the subscription, so every slot of the
        // outage and of the backoff is covered — and its Gap in the channel before the first
        // replayed update is read off the stream
        if let Some(from) = from {
            let head = self.read_head().await;
            self.replay_head_gap(from, head);
        }

        let subscribed_at = tokio::time::Instant::now();
        let mut data: u64 = 0;
        let mut ping = tokio::time::interval(PING_INTERVAL);
        ping.tick().await; // the first tick is immediate
        let mut ping_id: i32 = 0;
        // 2026-09-22 (pre-flight audit): a half-open gRPC connection stalls silently — the sink
        // still accepts pings, `stream.next()` never returns, and the bot keeps signing sells on
        // a blockhash that ages past its life.  Data silence (no update of any kind, pongs
        // included, for `SILENCE_RECONNECT`) ends the session; the reconnect replays from the
        // highest slot delivered, so nothing is skipped.
        let mut last_data = tokio::time::Instant::now();
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            tokio::select! {
                _ = tokio::time::sleep_until(last_data + SILENCE_RECONNECT) => {
                    return Err(SessionEnd::after(format!("no data for {} s: reconnecting", SILENCE_RECONNECT.as_secs()), data, subscribed_at));
                }
                _ = ping.tick() => {
                    // the ping carries the subscription's own filters: a server that reads a
                    // request as the new filter set must not end up with an empty one
                    ping_id = ping_id.wrapping_add(1);
                    let mut keepalive = request.clone();
                    keepalive.ping = Some(SubscribeRequestPing { id: ping_id });
                    if let Err(e) = sink.send(keepalive).await {
                        return Err(SessionEnd::after(format!("ping: {e}"), data, subscribed_at));
                    }
                }
                item = stream.next() => {
                    last_data = tokio::time::Instant::now();
                    match item {
                        None => return Err(SessionEnd::after("stream closed".into(), data, subscribed_at)),
                        Some(Err(e)) => return Err(SessionEnd::after(format!("{e}"), data, subscribed_at)),
                        Some(Ok(update)) => {
                            if self.on_update(update) {
                                data += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    /// One `SubscribeUpdate` → one kind-3 record (prost bytes as received, `frame.rs:22-23`).
    /// `true` for a data update (a ping / pong is not data and is not recorded).
    fn on_update(&self, update: SubscribeUpdate) -> bool {
        // review B3 (2026-10-03, `B_hotpath/patches/P3_laser_stamp_first.diff`): stamped when the
        // update is in hand, BEFORE the ~10 KB re-encode below, so the trigger's receive → send
        // interval covers the re-encode instead of starting after it
        let (u, m) = self.clock.stamp();
        let slot = match &update.update_oneof {
            Some(UpdateOneof::Transaction(t)) => t.slot,
            Some(UpdateOneof::Slot(s)) => s.slot,
            Some(UpdateOneof::Account(a)) => a.slot,
            Some(UpdateOneof::BlockMeta(b)) => b.slot,
            // a ping / pong is not data: it is not recorded
            Some(UpdateOneof::Ping(_)) | Some(UpdateOneof::Pong(_)) | None => return false,
            _ => 0,
        };
        let payload = update.encode_to_vec();
        self.stats.frames.fetch_add(1, Ordering::Relaxed);
        self.stats.bytes.fetch_add(payload.len() as u64, Ordering::Relaxed);
        // 2 credits per 0.1 MB of streamed data (`streams.md:13`, the same meter the WS uses)
        self.meter.laser_bytes(payload.len() as u64, u);
        if slot > self.stats.highest_slot.load(Ordering::Relaxed) {
            self.stats.highest_slot.store(slot, Ordering::Relaxed);
            self.highest_slot.store(slot, Ordering::Relaxed);
        }
        self.last_data_mono.store(m, Ordering::Relaxed);
        // review A3 (2026-10-03): an owed Gap goes first; while it cannot, this record is lost
        // too (counted) and the gap stays owed — a hole is never silent (SPEC §3.4)
        if !self.flush_gap() {
            self.count_drop();
            return true;
        }
        if self.tx.try_send(Record::new(kind::LASER, u, m, slot, payload)).is_err() {
            self.gap_pending.store(true, Ordering::Relaxed);
            self.count_drop();
        }
        true
    }

    /// A record lost to a full consumer channel (`ws.rs` `count_drop`).
    fn count_drop(&self) {
        let n = self.stats.drops.fetch_add(1, Ordering::Relaxed) + 1;
        if n == 1 || n.is_power_of_two() {
            warn!(stream = ?StreamId::Laser, dropped = n, "consumer channel full; dropping backbone records (a gap is owed: the windows it touches are voided)");
        }
    }
}

// ------------------------------------------------------------------ proto → `TxView`

/// Why a proto transaction did not become a `TxView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaserDecodeError {
    /// the update carried no `transaction.transaction.message`
    NoMessage,
    /// an account key that is not 32 bytes
    BadKey(usize),
}

impl std::fmt::Display for LaserDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LaserDecodeError::NoMessage => f.write_str("no message on the update"),
            LaserDecodeError::BadKey(i) => write!(f, "account key {i} is not 32 bytes"),
        }
    }
}

/// The structured proto → the crate's own `TxView` (SPEC §4.1's type, so the detector and the
/// decision engine cannot tell which stream a trigger came from).
///
/// The envelope kind is read the way the proto expresses it (`solana-storage.proto:28-48`):
/// `config` present = **v1** (SIMD-0385, "set only for V1 transaction messages"), else
/// `versioned` = v0, else legacy.  There is no first byte to look at on this feed — the message
/// is already decoded, which is exactly why this path exists beside `TxView::parse`.
pub fn tx_view(info: &SubscribeUpdateTransactionInfo) -> Result<TxView, LaserDecodeError> {
    let tx = info.transaction.as_ref().ok_or(LaserDecodeError::NoMessage)?;
    let msg = tx.message.as_ref().ok_or(LaserDecodeError::NoMessage)?;
    let mut keys = Vec::with_capacity(msg.account_keys.len());
    for (i, k) in msg.account_keys.iter().enumerate() {
        let arr: [u8; 32] = k.as_slice().try_into().map_err(|_| LaserDecodeError::BadKey(i))?;
        keys.push(Pubkey::new_from_array(arr));
    }
    let header = msg.header.as_ref();
    let n_signers = header.map(|h| h.num_required_signatures as u8).unwrap_or(0);
    let head = [
        n_signers,
        header.map(|h| h.num_readonly_signed_accounts as u8).unwrap_or(0),
        header.map(|h| h.num_readonly_unsigned_accounts as u8).unwrap_or(0),
    ];
    let mut signature = [0u8; 64];
    if let Some(first) = tx.signatures.first() {
        if first.len() == 64 {
            signature.copy_from_slice(first);
        }
    }
    let envelope = if msg.config.is_some() {
        EnvelopeKind::V1
    } else if msg.versioned {
        EnvelopeKind::V0
    } else {
        EnvelopeKind::Legacy
    };
    let mut lookups = Vec::with_capacity(msg.address_table_lookups.len());
    for l in &msg.address_table_lookups {
        let arr: [u8; 32] = l.account_key.as_slice().try_into().map_err(|_| LaserDecodeError::BadKey(usize::MAX))?;
        lookups.push(Lookup { table: Pubkey::new_from_array(arr), writable: l.writable_indexes.clone(), readonly: l.readonly_indexes.clone() });
    }
    Ok(TxView {
        envelope,
        signature,
        n_signatures: tx.signatures.len().min(u8::MAX as usize) as u8,
        keys,
        n_signers,
        header: head,
        lookups,
        // empty, deliberately: DECISIONS 46 refinement (ii).  This feed's `meta` carries
        // `loaded_writable_addresses` / `loaded_readonly_addresses`, but filling `loaded` from it
        // would let shadow resolve what the LIVE pre-confirmation lane — whose payload has no meta
        // at all (`bot/facts/streams.md:12`) — cannot, and the run would overstate its own reach.
        // `AltCache::resolve_into` fills this from the cache alone; the metadata is ground truth
        // for `compare_truth` and nothing else.
        loaded: Vec::new(),
        ixs: msg
            .instructions
            .iter()
            .map(|i| CompiledIx { program: i.program_id_index.min(u8::MAX as u32) as u8, accounts: i.accounts.clone(), data: i.data.clone() })
            .collect(),
        v1_config: msg.config.as_ref().map(|c| V1Config {
            priority_fee: c.priority_fee,
            compute_unit_limit: c.compute_unit_limit,
            loaded_accounts_data_size_limit: c.loaded_accounts_data_size_limit,
            heap_size: c.heap_size,
        }),
    })
}

/// A recorded kind-3 record back into the update (the replay path).
pub fn decode_record(payload: &[u8]) -> Result<SubscribeUpdate, DecodeError> {
    SubscribeUpdate::decode(payload)
}

// ------------------------------------------------------------------ the run-mode wiring (2026-09-21)
//
// Everything below exists so `ingest::on_laser` can hand this feed's transactions to the SAME
// `detect_and_log` the WebSocket path uses.  This feed carries a full `meta` — inner
// instructions, logs, loaded addresses — so it supplies the pump events and the ALT ground truth
// exactly as the WebSocket does; the pre-confirmation lane supplies neither (`streams.md:12`).

/// Whether the transaction failed on chain (`meta.err` set).  A failed transaction is never a
/// trigger — the WebSocket path drops them the same way (`ws_failed_tx`).
pub fn failed(info: &SubscribeUpdateTransactionInfo) -> bool {
    info.meta.as_ref().map(|m| m.err.is_some()).unwrap_or(false)
}

/// The fee payer's lamport delta (`post_balances[0] − pre_balances[0]`): for OUR transactions
/// index 0 is the hot key, so this is what the transaction cost or paid, fee and tip included.
pub fn payer_delta(info: &SubscribeUpdateTransactionInfo) -> i64 {
    let Some(meta) = info.meta.as_ref() else { return 0 };
    let pre = meta.pre_balances.first().copied().unwrap_or(0) as i64;
    let post = meta.post_balances.first().copied().unwrap_or(0) as i64;
    post - pre
}

/// `meta.err` as text.  The proto carries the runtime's `TransactionError` **bincode**-encoded
/// (`solana-storage.proto` `TransactionError { bytes err }`): a u32 LE variant index, then the
/// variant's fields — `InstructionError(u8, InstructionError)` is variant 8, and the inner
/// `Custom(u32)` is variant 25 of `InstructionError`.  Rendered in the JSON-RPC shape
/// (`{"InstructionError":[ix,{"Custom":n}]}`) so one `error_code` reads both feeds.
pub fn error_text(info: &SubscribeUpdateTransactionInfo) -> Option<String> {
    let bytes = &info.meta.as_ref()?.err.as_ref()?.err;
    Some(decode_tx_error(bytes))
}

/// The bincode → text step of `error_text` (own function so it is testable without a proto).
pub fn decode_tx_error(bytes: &[u8]) -> String {
    const TX: [&str; 37] = [
        "AccountInUse", "AccountLoadedTwice", "AccountNotFound", "ProgramAccountNotFound", "InsufficientFundsForFee", "InvalidAccountForFee",
        "AlreadyProcessed", "BlockhashNotFound", "InstructionError", "CallChainTooDeep", "MissingSignatureForFee", "InvalidAccountIndex",
        "SignatureFailure", "InvalidProgramForExecution", "SanitizeFailure", "ClusterMaintenance", "AccountBorrowOutstanding",
        "WouldExceedMaxBlockCostLimit", "UnsupportedVersion", "InvalidWritableAccount", "WouldExceedMaxAccountCostLimit",
        "WouldExceedAccountDataBlockLimit", "TooManyAccountLocks", "AddressLookupTableNotFound", "InvalidAddressLookupTableOwner",
        "InvalidAddressLookupTableData", "InvalidAddressLookupTableIndex", "InvalidRentPayingAccount", "WouldExceedMaxVoteCostLimit",
        "WouldExceedAccountDataTotalLimit", "DuplicateInstruction", "InsufficientFundsForRent", "MaxLoadedAccountsDataSizeExceeded",
        "InvalidLoadedAccountsDataSizeLimit", "ResanitizationNeeded", "ProgramExecutionTemporarilyRestricted", "UnbalancedTransaction",
    ];
    const IX: [&str; 27] = [
        "GenericError", "InvalidArgument", "InvalidInstructionData", "InvalidAccountData", "AccountDataTooSmall", "InsufficientFunds",
        "IncorrectProgramId", "MissingRequiredSignature", "AccountAlreadyInitialized", "UninitializedAccount", "UnbalancedInstruction",
        "ModifiedProgramId", "ExternalAccountLamportSpend", "ExternalAccountDataModified", "ReadonlyLamportChange", "ReadonlyDataModified",
        "DuplicateAccountIndex", "ExecutableModified", "RentEpochModified", "NotEnoughAccountKeys", "AccountDataSizeChanged",
        "AccountNotExecutable", "AccountBorrowFailed", "AccountBorrowOutstanding", "DuplicateAccountOutOfSync", "Custom", "InvalidError",
    ];
    let u32_at = |o: usize| bytes.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let Some(variant) = u32_at(0) else { return format!("err:{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()) };
    if variant == 8 {
        let ix = bytes.get(4).copied().unwrap_or(0);
        let inner = u32_at(5).unwrap_or(u32::MAX);
        if inner == 25 {
            let code = u32_at(9).unwrap_or(0);
            return format!("{{\"InstructionError\":[{ix},{{\"Custom\":{code}}}]}}");
        }
        let name = IX.get(inner as usize).copied().unwrap_or("InstructionError?");
        return format!("{{\"InstructionError\":[{ix},\"{name}\"]}}");
    }
    TX.get(variant as usize).map(|s| s.to_string()).unwrap_or_else(|| format!("TransactionError:{variant}"))
}

/// The addresses the runtime loaded from lookup tables, writable then readonly — the ground
/// truth `compare_truth` checks the cache against (DECISIONS 46 refinement (ii)).  Never used
/// to fill `TxView::loaded`; see `tx_view`.
pub fn truth(info: &SubscribeUpdateTransactionInfo) -> (Vec<Pubkey>, Vec<Pubkey>) {
    let Some(meta) = info.meta.as_ref() else { return (Vec::new(), Vec::new()) };
    let to_pk = |v: &Vec<u8>| <[u8; 32]>::try_from(v.as_slice()).ok().map(Pubkey::new_from_array);
    (meta.loaded_writable_addresses.iter().filter_map(to_pk).collect(), meta.loaded_readonly_addresses.iter().filter_map(to_pk).collect())
}

/// The pump.fun events of the transaction, from the meta's inner instructions, as
/// `(top-level instruction index, event)` — the shape `WsNotification::pump_events` returns, so
/// the tier-2 cross-check and the book read both feeds identically.  The program index is
/// resolved against the FULL key list (static keys, then loaded writable, then loaded
/// readonly — the runtime's own order, `runtime_rules.md:507-514`).  Inner-instruction `data`
/// arrives as raw bytes on this feed, not base58 (that trap belongs to the JSON-RPC path).
pub fn pump_events(info: &SubscribeUpdateTransactionInfo, static_keys: &[Pubkey]) -> Vec<(u32, crate::wire::events::Event)> {
    let Some(meta) = info.meta.as_ref() else { return Vec::new() };
    let (w, r) = truth(info);
    let mut keys: Vec<Pubkey> = Vec::with_capacity(static_keys.len() + w.len() + r.len());
    keys.extend_from_slice(static_keys);
    keys.extend(w);
    keys.extend(r);
    let mut out = Vec::new();
    for group in &meta.inner_instructions {
        for ix in &group.instructions {
            if keys.get(ix.program_id_index as usize) == Some(&crate::wire::PUMP) {
                if let Some(e) = crate::wire::events::decode_event(&ix.data) {
                    out.push((group.index, e));
                }
            }
        }
    }
    out
}

/// The transaction's first signature as base58, for the trigger line and the decode kit.
pub fn signature_b58(info: &SubscribeUpdateTransactionInfo) -> String {
    bs58::encode(&info.signature).into_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> LaserCfg {
        LaserCfg {
            endpoint: "https://laserstream-mainnet-fra.helius-rpc.com".into(),
            programs: vec![crate::wire::PUMP, crate::wire::PAMM],
            commitment: CommitmentLevel::Processed,
            channel_capacity: 4_096,
            from_slot: None,
            own: None,
            nonce_accounts: Vec::new(),
            blocks_meta: false,
            curves: false,
        }
    }

    /// The bincode `TransactionError` the proto carries → the JSON-RPC text `error_code` reads.
    #[test]
    fn transaction_errors_decode_from_their_bincode() {
        // InstructionError(3, Custom(6003)): variant 8, ix 3, inner 25, code 6003
        let mut b = 8u32.to_le_bytes().to_vec();
        b.push(3);
        b.extend_from_slice(&25u32.to_le_bytes());
        b.extend_from_slice(&6003u32.to_le_bytes());
        assert_eq!(decode_tx_error(&b), r#"{"InstructionError":[3,{"Custom":6003}]}"#);
        assert_eq!(crate::runtime::live::error_code(&decode_tx_error(&b)), "6003");
        // InstructionError(1, InvalidAccountData): inner 3
        let mut c = 8u32.to_le_bytes().to_vec();
        c.push(1);
        c.extend_from_slice(&3u32.to_le_bytes());
        assert_eq!(decode_tx_error(&c), r#"{"InstructionError":[1,"InvalidAccountData"]}"#);
        // BlockhashNotFound: variant 7, no fields
        assert_eq!(decode_tx_error(&7u32.to_le_bytes()), "BlockhashNotFound");
        assert_eq!(decode_tx_error(&[1, 2]), "err:0102");
    }

    /// Live mode adds `own` (failed INCLUDED), `nonces` and `meta`; shadow's request is unchanged.
    #[test]
    fn live_filters_are_added_beside_the_pump_filter() {
        let hot = Pubkey::new_from_array([0x33; 32]);
        let n0 = Pubkey::new_from_array([0x44; 32]);
        let mut c = cfg();
        c.own = Some(hot);
        c.nonce_accounts = vec![n0];
        c.blocks_meta = true;
        let r = c.request(None);
        assert_eq!(r.transactions.len(), 2);
        assert_eq!(r.transactions[FILTER_NAME].failed, Some(false), "the market filter still drops failures");
        let own = &r.transactions[OWN_FILTER];
        assert_eq!(own.account_include, vec![hot.to_string()]);
        assert_eq!(own.failed, None, "both outcomes: Some(true) would deliver ONLY failures (measured live 2026-09-22)");
        assert_eq!(r.accounts[NONCE_FILTER].account, vec![n0.to_string()]);
        assert!(r.blocks_meta.contains_key(META_FILTER));
        let bytes = r.encode_to_vec();
        assert_eq!(SubscribeRequest::decode(&bytes[..]).unwrap(), r);
        // shadow: none of the three
        let s = cfg().request(None);
        assert!(s.accounts.is_empty() && s.blocks_meta.is_empty() && s.transactions.len() == 1);
        // the filter names come back on the update
        let u = SubscribeUpdate { filters: vec![FILTER_NAME.into(), OWN_FILTER.into()], ..Default::default() };
        assert!(via_filter(&u, OWN_FILTER) && via_filter(&u, FILTER_NAME) && !via_filter(&u, NONCE_FILTER));
    }

    /// §3.2: ONE request, both programs, `processed`, no ping in it, `from_slot` only when asked.
    #[test]
    fn one_request_two_programs_processed_no_ping() {
        let r = cfg().request(None);
        assert_eq!(r.transactions.len(), 1);
        let f = &r.transactions[FILTER_NAME];
        assert_eq!(f.account_include.len(), 2);
        assert!(f.account_include.contains(&crate::wire::PUMP.to_string()));
        assert_eq!(f.vote, Some(false));
        assert_eq!(f.failed, Some(false));
        assert_eq!(r.commitment, Some(CommitmentLevel::Processed as i32));
        assert!(r.ping.is_none(), "the ping goes on the open sink, never in the request");
        assert!(r.from_slot.is_none());
        assert_eq!(cfg().request(Some(448_000_000)).from_slot, Some(448_000_000));
        // the whole request round-trips through prost, which is what the wire carries
        let bytes = r.encode_to_vec();
        assert_eq!(SubscribeRequest::decode(&bytes[..]).unwrap(), r);
    }

    /// The run-mode helpers (wired 2026-09-21): `failed`, `truth`, `signature_b58`, and
    /// `pump_events` — whose decisive case is an inner instruction whose PROGRAM index points past
    /// the static keys into the loaded addresses.  That is exactly how a lookup-table transaction
    /// arrives on this feed, and it must still resolve to pump.
    #[test]
    fn run_mode_helpers_read_the_meta() {
        use crate::wire::{events::Event, COMPLETE_EVENT_DISC, EVENT_CPI_TAG, PUMP};
        use yellowstone_grpc_proto::prelude::{InnerInstruction, InnerInstructions, Message, MessageHeader, Transaction, TransactionError, TransactionStatusMeta};
        // static keys 0..=1; PUMP arrives as the FIRST loaded writable address = full index 2
        let statics = [Pubkey::new_from_array([1u8; 32]), Pubkey::new_from_array([2u8; 32])];
        let other = Pubkey::new_from_array([9u8; 32]);
        // a Complete event body: user ‖ mint ‖ curve ‖ i64 timestamp
        let mut data = Vec::new();
        data.extend_from_slice(&EVENT_CPI_TAG);
        data.extend_from_slice(&COMPLETE_EVENT_DISC);
        data.extend_from_slice(&[3u8; 32]);
        data.extend_from_slice(&[4u8; 32]);
        data.extend_from_slice(&[5u8; 32]);
        data.extend_from_slice(&1_700_000_000i64.to_le_bytes());
        let meta = |err: Option<TransactionError>| TransactionStatusMeta {
            err,
            inner_instructions: vec![InnerInstructions {
                index: 7,
                instructions: vec![
                    // program index 2 = PUMP via the loaded addresses → an event
                    InnerInstruction { program_id_index: 2, accounts: vec![], data: data.clone(), stack_height: Some(2) },
                    // program index 3 = `other` → ignored even with valid event bytes
                    InnerInstruction { program_id_index: 3, accounts: vec![], data: data.clone(), stack_height: Some(2) },
                ],
            }],
            loaded_writable_addresses: vec![PUMP.to_bytes().to_vec(), other.to_bytes().to_vec()],
            loaded_readonly_addresses: vec![],
            ..Default::default()
        };
        let info = |err| SubscribeUpdateTransactionInfo {
            signature: vec![7u8; 64],
            is_vote: false,
            transaction: Some(Transaction {
                signatures: vec![vec![7u8; 64]],
                message: Some(Message { header: Some(MessageHeader::default()), account_keys: statics.iter().map(|k| k.to_bytes().to_vec()).collect(), recent_blockhash: vec![0u8; 32], instructions: vec![], versioned: true, address_table_lookups: vec![], config: None }),
            }),
            meta: Some(meta(err)),
            index: 3,
        };
        let ok = info(None);
        assert!(!failed(&ok));
        assert!(failed(&info(Some(TransactionError { err: vec![1] }))));
        assert_eq!(truth(&ok), (vec![PUMP, other], vec![]));
        assert_eq!(signature_b58(&ok), bs58::encode(&[7u8; 64]).into_string());
        let ev = pump_events(&ok, &statics);
        assert_eq!(ev.len(), 1, "one pump event; the identical bytes under a non-pump program are ignored");
        assert_eq!(ev[0].0, 7, "keyed by the TOP-LEVEL index, as the WebSocket path is");
        match &ev[0].1 {
            Event::Complete(c) => assert_eq!(c.mint, Pubkey::new_from_array([4u8; 32])),
            other => panic!("expected Complete, got {other:?}"),
        }
        // no meta at all → nothing, never a panic
        let bare = SubscribeUpdateTransactionInfo { meta: None, ..ok };
        assert!(pump_events(&bare, &statics).is_empty());
        assert_eq!(truth(&bare), (vec![], vec![]));
    }

    // ---------------------------------------------------------------- review 2026-10-03 (A2, A3, A5)

    /// A task with no socket: what `run` and `session` do to the channel, driven by hand.
    fn test_task(capacity: usize) -> (Task, mpsc::Receiver<Record>) {
        let (tx, rx) = mpsc::channel(capacity);
        let task = Task {
            cfg: cfg(),
            key: ApiKey::test_key("k"),
            clock: LiveClock::new(),
            meter: Arc::new(super::super::rpc::CreditMeter::new()),
            tx,
            stop: Arc::new(AtomicBool::new(false)),
            stats: Arc::new(WsStats::default()),
            highest_slot: Arc::new(AtomicU64::new(0)),
            gap_pending: AtomicBool::new(false),
            gap_through: AtomicU64::new(0),
            last_data_mono: AtomicU64::new(0),
            head: None,
        };
        (task, rx)
    }

    /// One data update at `slot` (a block meta, the smallest update the backbone carries).
    fn meta_update(slot: u64) -> SubscribeUpdate {
        use yellowstone_grpc_proto::prelude::SubscribeUpdateBlockMeta;
        SubscribeUpdate { filters: vec![META_FILTER.into()], update_oneof: Some(UpdateOneof::BlockMeta(SubscribeUpdateBlockMeta { slot, ..Default::default() })), created_at: None }
    }

    /// What reached the consumer, in order: `laser:<slot>` for a data record, `gap:<through>` for
    /// a Gap (`-` without one), the control's name otherwise.
    fn drained(rx: &mut mpsc::Receiver<Record>) -> Vec<String> {
        let mut out = Vec::new();
        while let Ok(r) = rx.try_recv() {
            out.push(match r.as_control() {
                Some(Control::Gap { through_slot, .. }) => format!("gap:{}", through_slot.map(|s| s.to_string()).unwrap_or_else(|| "-".into())),
                Some(c) => serde_json::to_value(&c).ok().and_then(|v| v["ev"].as_str().map(String::from)).unwrap_or_default(),
                None => format!("laser:{}", r.slot_hint),
            });
        }
        out
    }

    /// Review A2: the backbone's reconnect delay doubled 1 → 30 s and never came back, so from
    /// the sixth reconnect of a process every LaserStream hole lasted ≥ 30 s.  A session that
    /// streamed for `HEALTHY_SESSION` resets it, as on the WebSocket (`ws.rs` `run`).
    #[test]
    fn review_a2_a_healthy_session_resets_the_backbone_reconnect_delay() {
        let (t, _rx) = test_task(64);
        let mut b = Backoff::new();
        let short: Vec<u64> = (0..6).map(|_| t.session_lost(&mut b, "stream closed".into(), Duration::ZERO).as_secs()).collect();
        assert_eq!(short, vec![1, 2, 4, 8, 16, 30], "sessions that never streamed double the delay");
        assert_eq!(t.session_lost(&mut b, "stream closed".into(), Duration::from_secs(59)).as_secs(), 30, "under a minute of data is not a healthy session");
        assert_eq!(t.session_lost(&mut b, "stream closed".into(), Duration::from_secs(3_600)).as_secs(), 1, "an hour of data: the next reconnect waits 1 s, not 30");
        assert_eq!(t.session_lost(&mut b, "stream closed".into(), Duration::ZERO).as_secs(), 2);
        assert_eq!(t.stats.reconnects.load(Ordering::Relaxed), 9);
    }

    /// Review A3: a record lost to a full channel only bumped `drops`, and the session-end Gap
    /// was itself dropped when the channel was full — so no window was voided for the hole.  A
    /// Gap is owed from then on and goes ahead of the next record that fits (`ws.rs` `forward`).
    #[test]
    fn review_a3_a_record_lost_to_a_full_channel_owes_a_gap_before_the_next() {
        let (t, mut rx) = test_task(2);
        t.on_update(meta_update(100));
        t.on_update(meta_update(101));
        t.on_update(meta_update(102)); // the channel is full: lost
        assert_eq!(t.stats.drops.load(Ordering::Relaxed), 1);
        assert_eq!(drained(&mut rx), vec!["laser:100", "laser:101"]);
        t.on_update(meta_update(103));
        assert_eq!(drained(&mut rx), vec!["gap:-", "laser:103"], "the hole is marked before the next record");
        // a session that ends on a full channel: its Gap is owed, never lost
        t.on_update(meta_update(104));
        t.on_update(meta_update(105));
        let _ = t.session_lost(&mut Backoff::new(), "stream closed".into(), Duration::ZERO);
        assert_eq!(drained(&mut rx), vec!["laser:104", "laser:105"], "neither the close nor the gap fitted");
        t.on_update(meta_update(106));
        assert_eq!(drained(&mut rx), vec!["gap:-", "laser:106"], "the session's gap goes out first");
        assert_eq!(t.stats.gaps.load(Ordering::Relaxed), 2);
    }

    /// Review A5: after a reconnect LaserStream replays from the highest slot delivered, each
    /// replayed record stamped on arrival — fresh to the 10 ms age gate, and in a LaserStream-only
    /// run its own slot is the clock's, so the deadline check passed too.  A resubscription that
    /// replays reads the server's head and puts a Gap through it AHEAD of the first replayed
    /// record; a failed read voids a conservative span instead, counted.
    #[test]
    fn review_a5_a_replaying_resubscription_voids_through_the_servers_head() {
        let (t, mut rx) = test_task(64);
        for s in 1_000..=1_002 {
            t.on_update(meta_update(s));
        }
        let _ = t.session_lost(&mut Backoff::new(), "stream closed".into(), Duration::ZERO);
        // the next session subscribed from 1,002 (the highest slot delivered) and read the head
        let through = t.replay_head_gap(1_002, Ok(1_075));
        t.on_update(meta_update(1_002)); // the replay starts AT `from_slot`
        t.on_update(meta_update(1_003));
        assert_eq!(drained(&mut rx), vec!["laser:1000", "laser:1001", "laser:1002", "close", "gap:-", "gap:1075", "laser:1002", "laser:1003"]);
        assert_eq!(through, 1_075);
        assert_eq!(t.stats.head_reads.load(Ordering::Relaxed), 1);
        // the head read failed: the replay is voided through a conservative span, and counted
        let through = t.replay_head_gap(1_003, Err("getSlot: no reply within 2000 ms".into()));
        assert!(through >= 1_003 + FALLBACK_MARGIN_SLOTS, "a failed read still voids a span: {through}");
        assert_eq!(t.stats.head_read_failures.load(Ordering::Relaxed), 1);
        t.on_update(meta_update(1_004));
        assert_eq!(drained(&mut rx), vec![format!("gap:{through}"), "laser:1004".to_string()]);
    }

    /// The conservative span: every slot the outage could have held at 300 ms a slot (faster than
    /// the cluster runs), a started slot counted, plus the margin.
    #[test]
    fn review_a5_the_fallback_span_overestimates_the_outage() {
        // a 30 s outage is ~75 slots at 400 ms; the span covers 100 + the margin
        assert_eq!(fallback_head(1_000, 30_000_000_000), 1_000 + 100 + FALLBACK_MARGIN_SLOTS);
        assert_eq!(fallback_head(1_000, 0), 1_000 + FALLBACK_MARGIN_SLOTS);
        assert_eq!(fallback_head(1_000, 1), 1_000 + 1 + FALLBACK_MARGIN_SLOTS, "a started slot counts");
    }

    /// The proto → `TxView` fills the same fields `envelope.rs` fills, v1 config included.
    #[test]
    fn tx_view_reads_the_structured_proto() {
        use yellowstone_grpc_proto::prelude::{CompiledInstruction, Message, MessageHeader, Transaction, TransactionConfig};
        let key = |b: u8| vec![b; 32];
        let info = SubscribeUpdateTransactionInfo {
            signature: vec![7u8; 64],
            is_vote: false,
            transaction: Some(Transaction {
                signatures: vec![vec![7u8; 64]],
                message: Some(Message {
                    header: Some(MessageHeader { num_required_signatures: 1, num_readonly_signed_accounts: 0, num_readonly_unsigned_accounts: 2 }),
                    account_keys: vec![key(1), key(2), key(3)],
                    recent_blockhash: vec![0u8; 32],
                    instructions: vec![CompiledInstruction { program_id_index: 2, accounts: vec![0, 1], data: vec![0xde, 0xad] }],
                    versioned: true,
                    address_table_lookups: Vec::new(),
                    config: Some(TransactionConfig {
                        priority_fee: Some(1_000),
                        compute_unit_limit: Some(105_000),
                        loaded_accounts_data_size_limit: Some(10_495_955),
                        heap_size: None,
                    }),
                }),
            }),
            meta: None,
            index: 42,
        };
        let v = tx_view(&info).expect("a decodable transaction");
        assert_eq!(v.envelope, EnvelopeKind::V1, "config present = v1 (solana-storage.proto:35)");
        assert_eq!(v.keys.len(), 3);
        assert_eq!(v.n_signers, 1);
        assert_eq!(v.header, [1, 0, 2]);
        assert_eq!(v.signature, [7u8; 64]);
        assert_eq!(v.ixs.len(), 1);
        assert_eq!(v.ixs[0].program, 2);
        assert_eq!(v.ixs[0].data, vec![0xde, 0xad]);
        assert_eq!(v.v1_config.unwrap().compute_unit_limit, Some(105_000));
        // and the same message without a config is v0 because `versioned` is set
        let mut no_cfg = info.clone();
        no_cfg.transaction.as_mut().unwrap().message.as_mut().unwrap().config = None;
        assert_eq!(tx_view(&no_cfg).unwrap().envelope, EnvelopeKind::V0);
    }
}
