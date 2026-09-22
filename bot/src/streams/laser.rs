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
//!    has delivered, never a wall clock.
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
    pub fn spawn(rt: &tokio::runtime::Handle, cfg: LaserCfg, key: ApiKey, clock: LiveClock, meter: Arc<super::rpc::CreditMeter>) -> Self {
        let (tx, rx) = mpsc::channel(cfg.channel_capacity.max(16));
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(WsStats::default());
        let highest_slot = Arc::new(AtomicU64::new(cfg.from_slot.unwrap_or(0)));
        let task = Task { cfg, key, clock, meter, tx, stop: stop.clone(), stats: stats.clone(), highest_slot: highest_slot.clone() };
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
                Err(e) => {
                    let reason = self.redact(&e);
                    warn!(stream = ?StreamId::Laser, error = %reason, "laserstream session ended");
                    *self.stats.last_error.lock().unwrap_or_else(|p| p.into_inner()) = reason.clone();
                    self.stats.connected.store(false, Ordering::Relaxed);
                    self.stats.reconnects.fetch_add(1, Ordering::Relaxed);
                    self.control(Control::Close { stream: StreamId::Laser, reason });
                    self.control(Control::Gap { feeds: vec![StreamId::Laser] });
                    let d = backoff.next_delay();
                    tokio::time::sleep(d).await;
                }
            }
        }
    }

    async fn session(&self) -> Result<(), String> {
        // the key travels as the `x-token` metadata header and nowhere else
        let mut client = GeyserGrpcBuilder::from_shared(self.cfg.endpoint.clone())
            .map_err(|e| format!("{e}"))?
            .x_token(Some(self.key.expose().to_string()))
            .map_err(|e| format!("{e}"))?
            .tls_config(ClientTlsConfig::new().with_webpki_roots())
            .map_err(|e| format!("{e}"))?
            .connect()
            .await
            .map_err(|e| format!("{e}"))?;

        // `from_slot` = the highest slot this source has delivered, so a reconnect replays the
        // gap instead of skipping it (Helius keeps ~24 h of slots)
        let from = match self.highest_slot.load(Ordering::Relaxed) {
            0 => self.cfg.from_slot,
            s => Some(s),
        };
        let request = self.cfg.request(from);
        self.control(Control::SubscribeSent { stream: StreamId::Laser, request: format!("laserstream transactions {:?} from_slot {from:?}", self.cfg.programs) });
        let (mut sink, mut stream) = client.subscribe_with_request(Some(request.clone())).await.map_err(|e| format!("{e}"))?;
        self.stats.connected.store(true, Ordering::Relaxed);
        self.stats.connections.fetch_add(1, Ordering::Relaxed);
        info!(stream = ?StreamId::Laser, endpoint = %self.cfg.endpoint, "laserstream subscribed");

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
                    return Err(format!("no data for {} s: reconnecting", SILENCE_RECONNECT.as_secs()));
                }
                _ = ping.tick() => {
                    // the ping carries the subscription's own filters: a server that reads a
                    // request as the new filter set must not end up with an empty one
                    ping_id = ping_id.wrapping_add(1);
                    let mut keepalive = request.clone();
                    keepalive.ping = Some(SubscribeRequestPing { id: ping_id });
                    if let Err(e) = sink.send(keepalive).await {
                        return Err(format!("ping: {e}"));
                    }
                }
                item = stream.next() => {
                    last_data = tokio::time::Instant::now();
                    match item {
                        None => return Err("stream closed".into()),
                        Some(Err(e)) => return Err(format!("{e}")),
                        Some(Ok(update)) => self.on_update(update),
                    }
                }
            }
        }
    }

    /// One `SubscribeUpdate` → one kind-3 record (prost bytes as received, `frame.rs:22-23`).
    fn on_update(&self, update: SubscribeUpdate) {
        let slot = match &update.update_oneof {
            Some(UpdateOneof::Transaction(t)) => t.slot,
            Some(UpdateOneof::Slot(s)) => s.slot,
            Some(UpdateOneof::Account(a)) => a.slot,
            Some(UpdateOneof::BlockMeta(b)) => b.slot,
            // a ping / pong is not data: it is not recorded
            Some(UpdateOneof::Ping(_)) | Some(UpdateOneof::Pong(_)) | None => return,
            _ => 0,
        };
        let payload = update.encode_to_vec();
        let (u, m) = self.clock.stamp();
        self.stats.frames.fetch_add(1, Ordering::Relaxed);
        self.stats.bytes.fetch_add(payload.len() as u64, Ordering::Relaxed);
        // 2 credits per 0.1 MB of streamed data (`streams.md:13`, the same meter the WS uses)
        self.meter.laser_bytes(payload.len() as u64, u);
        if slot > self.stats.highest_slot.load(Ordering::Relaxed) {
            self.stats.highest_slot.store(slot, Ordering::Relaxed);
            self.highest_slot.store(slot, Ordering::Relaxed);
        }
        if self.tx.try_send(Record::new(kind::LASER, u, m, slot, payload)).is_err() {
            self.stats.drops.fetch_add(1, Ordering::Relaxed);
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
