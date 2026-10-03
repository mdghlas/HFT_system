//! JSON-RPC reads with the credit meter (bot/SPEC.md §0, §3.2, §3.5, §9.7).
//!
//! **Closed method set**: `RpcMethod` is the only thing the client can POST — twelve read methods,
//! no free-form string exists (SPEC §0).  `sendTransaction`, `simulateTransaction` and
//! `sendBundle` are not variants and cannot be added without a code change that the
//! `no_relay_strings` test would catch.  Every transport error passes `redact()` before it is
//! returned, logged or recorded; the client boundary calls `reqwest::Error::without_url()`
//! (the key travels in the URL).  Every call is metered at 1 credit (`streams.md:14`) and
//! recorded as a kind-5 pair (request without the URL, response, latency).
//!
//! **Credit meter** (§3.5) [measured: `runtime_and_safety.md:93-101`, `scorer/src/config.rs:45-50`]:
//! WS `bytes × 20 / 1e6 + 1 per connection`; preconf `messages × 10`; LaserStream `bytes × 20 / 1e6`;
//! RPC `calls × 1`.  Counted in MICROcredits so the byte prices are exact integers (20 µ per byte).

use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use solana_pubkey::Pubkey;

use crate::config::{redact, ApiKey};
use crate::frame::{kind, Record, RpcPair};
use crate::types::StreamId;

// ------------------------------------------------------------------ the closed method set

/// The read methods shadow may call (SPEC §0 / §3.2) — the whole set.  Parameters are typed
/// so a caller cannot smuggle another method or an unrequested encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpcMethod {
    GetAccountInfo { pubkey: Pubkey },
    /// base64, ≤ 100 keys per call (Solana's own cap)
    GetMultipleAccounts { pubkeys: Vec<Pubkey> },
    /// ≤ 256 signatures per call (`streams.md:242`)
    GetSignatureStatuses { signatures: Vec<String> },
    GetSignaturesForAddress { address: Pubkey, limit: u16, before: Option<String>, until: Option<String> },
    /// always `maxSupportedTransactionVersion: 1`, base64 (`streams.md:241`)
    GetTransaction { signature: String },
    /// `filter`: by mint (a coin we hold) or by token program (the orphan sweep, SPEC §5.1c)
    GetTokenAccountsByOwner { owner: Pubkey, filter: TokenAccountFilter },
    GetBalance { pubkey: Pubkey },
    /// the blockhash lane's lifetime (sells, SWEEP) when the LaserStream `blocks_meta` feed is
    /// behind or absent — a read, never a send (live mode, 2026-09-21)
    GetLatestBlockhash,
    /// the identities of the next `limit` slot leaders from `start_slot` (VENDOR_FACTS 6.2; the
    /// RPC's cap is 5,000) — the burst's leader-region path (2026-09-30, `leader_map.rs`)
    GetSlotLeaders { start_slot: u64, limit: u16 },
    /// Helius `getPriorityFeeEstimate` for `account_keys` over the last `lookback_slots` slots,
    /// all six levels (`fee_rule.rs`, step 3B): asked from the ops tick every
    /// `landing.fee_estimate_poll_ms` while the engine's rule is on — never on the trigger path.
    /// A Helius-only method (`helius-priority-fees.md`: `params: [{accountKeys, options:
    /// {includeAllPriorityFeeLevels, lookbackSlots 1..=150}}]`, µlamports per CU).
    GetPriorityFeeEstimate { account_keys: Vec<Pubkey>, lookback_slots: u16 },
    /// the node's current slot at `processed` — where the shred feed's leader window starts
    /// (2026-10-03, `streams/shred/leaders.rs`)
    GetSlot,
    /// the signatures of one block, in block order (`transactionDetails: "signatures"`, version
    /// 1): what `hft-bot shred-probe --check-blocks` compares the deshredder's output with
    GetBlockSignatures { slot: u64 },
}

/// `getTokenAccountsByOwner`'s second parameter: one of the two filters the RPC accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenAccountFilter {
    Mint(Pubkey),
    Program(Pubkey),
}

/// The twelve method names, and nothing else (`rpc_method_enum_is_closed`).
pub const METHOD_NAMES: [&str; 12] = [
    "getAccountInfo",
    "getMultipleAccounts",
    "getSignatureStatuses",
    "getSignaturesForAddress",
    "getTransaction",
    "getTokenAccountsByOwner",
    "getBalance",
    "getLatestBlockhash",
    "getSlotLeaders",
    "getPriorityFeeEstimate",
    "getSlot",
    "getBlock",
];

impl RpcMethod {
    pub fn name(&self) -> &'static str {
        match self {
            RpcMethod::GetAccountInfo { .. } => METHOD_NAMES[0],
            RpcMethod::GetMultipleAccounts { .. } => METHOD_NAMES[1],
            RpcMethod::GetSignatureStatuses { .. } => METHOD_NAMES[2],
            RpcMethod::GetSignaturesForAddress { .. } => METHOD_NAMES[3],
            RpcMethod::GetTransaction { .. } => METHOD_NAMES[4],
            RpcMethod::GetTokenAccountsByOwner { .. } => METHOD_NAMES[5],
            RpcMethod::GetBalance { .. } => METHOD_NAMES[6],
            RpcMethod::GetLatestBlockhash => METHOD_NAMES[7],
            RpcMethod::GetSlotLeaders { .. } => METHOD_NAMES[8],
            RpcMethod::GetPriorityFeeEstimate { .. } => METHOD_NAMES[9],
            RpcMethod::GetSlot => METHOD_NAMES[10],
            RpcMethod::GetBlockSignatures { .. } => METHOD_NAMES[11],
        }
    }

    /// The JSON `params` (Helius shapes, `streams.md:238-243`).  `processed` commitment: the
    /// reads serve the book, which runs at processed (SPEC §3.2).
    pub fn params(&self) -> Value {
        match self {
            RpcMethod::GetAccountInfo { pubkey } => json!([pubkey.to_string(), {"encoding": "base64", "commitment": "processed"}]),
            RpcMethod::GetMultipleAccounts { pubkeys } => {
                let keys: Vec<String> = pubkeys.iter().map(|k| k.to_string()).collect();
                json!([keys, {"encoding": "base64", "commitment": "processed"}])
            }
            RpcMethod::GetSignatureStatuses { signatures } => json!([signatures, {"searchTransactionHistory": true}]),
            RpcMethod::GetSignaturesForAddress { address, limit, before, until } => {
                let mut o = json!({"limit": limit, "commitment": "confirmed"});
                if let Some(b) = before {
                    o["before"] = Value::String(b.clone());
                }
                if let Some(u) = until {
                    o["until"] = Value::String(u.clone());
                }
                json!([address.to_string(), o])
            }
            RpcMethod::GetTransaction { signature } => {
                json!([signature, {"encoding": "base64", "maxSupportedTransactionVersion": 1, "commitment": "confirmed"}])
            }
            RpcMethod::GetTokenAccountsByOwner { owner, filter } => {
                let f = match filter {
                    TokenAccountFilter::Mint(m) => json!({"mint": m.to_string()}),
                    TokenAccountFilter::Program(p) => json!({"programId": p.to_string()}),
                };
                // `jsonParsed`: the sweep reads `tokenAmount.amount` and `mint` off the parsed
                // form (SPEC §5.1c), the same for both token programs
                json!([owner.to_string(), f, {"encoding": "jsonParsed", "commitment": "processed"}])
            }
            RpcMethod::GetBalance { pubkey } => json!([pubkey.to_string(), {"commitment": "processed"}]),
            RpcMethod::GetLatestBlockhash => json!([{"commitment": "processed"}]),
            RpcMethod::GetSlotLeaders { start_slot, limit } => json!([start_slot, limit]),
            RpcMethod::GetPriorityFeeEstimate { account_keys, lookback_slots } => {
                let keys: Vec<String> = account_keys.iter().map(|k| k.to_string()).collect();
                json!([{"accountKeys": keys, "options": {"includeAllPriorityFeeLevels": true, "lookbackSlots": lookback_slots}}])
            }
            RpcMethod::GetSlot => json!([{"commitment": "processed"}]),
            // `confirmed`: a block the cluster voted on, so the comparison is against the block
            // that stayed; version 1 as a JSON integer like every fetch (CLAUDE.md §3.2)
            RpcMethod::GetBlockSignatures { slot } => {
                json!([slot, {"encoding": "base64", "transactionDetails": "signatures", "rewards": false, "maxSupportedTransactionVersion": 1, "commitment": "confirmed"}])
            }
        }
    }

    /// The whole JSON-RPC body.
    pub fn body(&self, id: u64) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": self.name(), "params": self.params()})
    }

    /// Credits per call: 1 for every read (`streams.md:14`; `getTokenAccountsByOwner` /
    /// `getBalance` [open], 1 assumed — SPEC §3.2; `getPriorityFeeEstimate` [open], 1 assumed:
    /// Helius's pricing page could not be fetched on 2026-09-30, re-check before a live run).
    pub const fn credits(&self) -> u64 {
        1
    }
}

// ------------------------------------------------------------------ the credit meter

/// One credit in meter units.
pub const MICRO: u64 = 1_000_000;
/// WS / LaserStream: 2 credits per 0.1 MB = 20 credits per MB = 20 µcredits per byte.
pub const MICRO_PER_STREAMED_BYTE: u64 = 20;
/// 1 credit per WS connection.
pub const MICRO_PER_CONNECTION: u64 = MICRO;
/// 10 credits per pre-confirmation message (`streams.md:12`).
pub const MICRO_PER_PRECONF_MESSAGE: u64 = 10 * MICRO;
/// 0.1 credits per `preprocessedSubscribe` message ("metered at 0.1 credits per message (one
/// message per delivered transaction)", helius.dev/docs/preprocessed-transactions, read 2026-10-03).
/// Raw shreds cost no credits ("Raw shreds do not consume credits": the seat is a flat fee).
pub const MICRO_PER_PREPROC_MESSAGE: u64 = MICRO / 10;
/// One slot per stream of `StreamId::ALL`.
pub const METER_STREAMS: usize = StreamId::ALL.len();
/// 1 credit per RPC call.
pub const MICRO_PER_RPC_CALL: u64 = MICRO;

/// Lifetime totals per stream (carried across restarts through `meter.json`) plus a rolling
/// 24 h ring per stream (24 hourly buckets keyed by the unix hour).  `Default` is `new()`, not
/// the derived one: a derived `Ring` has no buckets and would silently drop the 24 h ring.
#[derive(Debug)]
pub struct CreditMeter {
    lifetime_micro: [AtomicU64; METER_STREAMS],
    ring: Mutex<Ring>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Ring {
    /// `[stream][bucket]` µcredits
    buckets: Vec<Vec<u64>>,
    /// the unix hour each bucket holds
    hours: [u64; 24],
}

impl Ring {
    fn fresh() -> Self {
        Self { buckets: vec![vec![0; 24]; METER_STREAMS], hours: [0; 24] }
    }
}

/// `meter.json` (SPEC §3.5).  `lifetime_micro` and `ring_buckets` hold one entry per stream in
/// `StreamId::ALL` order; a file written before 2026-10-03 holds five and loads with the two
/// newer streams at zero (`from_file`), so the lifetime totals survive the upgrade.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MeterFile {
    pub lifetime_micro: Vec<u64>,
    pub ring_buckets: Vec<Vec<u64>>,
    pub ring_hours: [u64; 24],
}

impl Default for CreditMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl CreditMeter {
    pub fn new() -> Self {
        Self { lifetime_micro: Default::default(), ring: Mutex::new(Ring::fresh()) }
    }

    fn add(&self, stream: StreamId, micro: u64, unix_ns: u64) {
        self.lifetime_micro[stream.index()].fetch_add(micro, Ordering::Relaxed);
        let hour = unix_ns / 3_600_000_000_000;
        let slot = (hour % 24) as usize;
        let mut ring = match self.ring.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if ring.buckets.len() != METER_STREAMS {
            *ring = Ring::fresh();
        }
        if ring.hours[slot] != hour {
            ring.hours[slot] = hour;
            for s in ring.buckets.iter_mut() {
                s[slot] = 0;
            }
        }
        ring.buckets[stream.index()][slot] += micro;
    }

    /// WS: streamed bytes.
    pub fn ws_bytes(&self, bytes: u64, unix_ns: u64) {
        self.add(StreamId::Ws, bytes.saturating_mul(MICRO_PER_STREAMED_BYTE), unix_ns);
    }
    /// WS / preconf: one connection opened.
    pub fn connection(&self, stream: StreamId, unix_ns: u64) {
        self.add(stream, MICRO_PER_CONNECTION, unix_ns);
    }
    /// preconf: one message.
    pub fn preconf_message(&self, unix_ns: u64) {
        self.add(StreamId::Preconf, MICRO_PER_PRECONF_MESSAGE, unix_ns);
    }
    /// `preprocessedSubscribe`: one message.
    pub fn preproc_message(&self, unix_ns: u64) {
        self.add(StreamId::Preproc, MICRO_PER_PREPROC_MESSAGE, unix_ns);
    }
    /// LaserStream: streamed bytes.
    pub fn laser_bytes(&self, bytes: u64, unix_ns: u64) {
        self.add(StreamId::Laser, bytes.saturating_mul(MICRO_PER_STREAMED_BYTE), unix_ns);
    }
    /// RPC: one call.
    pub fn rpc_call(&self, method: &RpcMethod, unix_ns: u64) {
        self.add(StreamId::Rpc, method.credits().saturating_mul(MICRO_PER_RPC_CALL), unix_ns);
    }

    /// Lifetime credits of one stream.
    pub fn lifetime(&self, stream: StreamId) -> f64 {
        self.lifetime_micro[stream.index()].load(Ordering::Relaxed) as f64 / MICRO as f64
    }

    /// Lifetime credits over every stream.
    pub fn lifetime_total(&self) -> f64 {
        self.lifetime_micro.iter().map(|a| a.load(Ordering::Relaxed)).sum::<u64>() as f64 / MICRO as f64
    }

    /// Credits of the last 24 hours (the ring), per stream and total, at `unix_ns`.
    pub fn last_24h(&self, unix_ns: u64) -> ([f64; METER_STREAMS], f64) {
        let hour = unix_ns / 3_600_000_000_000;
        let ring = match self.ring.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        let mut per = [0f64; METER_STREAMS];
        if ring.buckets.len() == METER_STREAMS {
            for (s, buckets) in ring.buckets.iter().enumerate() {
                let sum: u64 = buckets.iter().zip(ring.hours.iter()).filter(|(_, h)| hour.saturating_sub(**h) < 24).map(|(b, _)| *b).sum();
                per[s] = sum as f64 / MICRO as f64;
            }
        }
        let total = per.iter().sum();
        (per, total)
    }

    /// `true` once the lifetime total reaches the config's `credit_budget` (the scorer's stop).
    pub fn over_budget(&self, credit_budget: u64) -> bool {
        credit_budget > 0 && self.lifetime_total() >= credit_budget as f64
    }

    pub fn to_file(&self) -> MeterFile {
        let ring = match self.ring.lock() {
            Ok(g) => g.clone(),
            Err(p) => p.into_inner().clone(),
        };
        let lifetime: Vec<u64> = self.lifetime_micro.iter().map(|a| a.load(Ordering::Relaxed)).collect();
        MeterFile { lifetime_micro: lifetime, ring_buckets: ring.buckets, ring_hours: ring.hours }
    }

    pub fn from_file(f: &MeterFile) -> Self {
        let m = Self::new();
        // a file from before the two newer streams holds five entries: they keep their place
        // (the first five indexes never moved) and the rest start at zero
        for (i, v) in f.lifetime_micro.iter().take(METER_STREAMS).enumerate() {
            m.lifetime_micro[i].store(*v, Ordering::Relaxed);
        }
        if (1..=METER_STREAMS).contains(&f.ring_buckets.len()) && f.ring_buckets.iter().all(|b| b.len() == 24) {
            if let Ok(mut r) = m.ring.lock() {
                for (i, b) in f.ring_buckets.iter().enumerate() {
                    r.buckets[i] = b.clone();
                }
                r.hours = f.ring_hours;
            }
        }
        m
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(&self.to_file()).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }

    pub fn load(path: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        let f: MeterFile = serde_json::from_str(&text).ok()?;
        Some(Self::from_file(&f))
    }
}

// ------------------------------------------------------------------ the client

/// Why a call failed; every message is already redacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpcError {
    Transport(String),
    Http(u16),
    /// the JSON-RPC `error` object
    Rpc { code: i64, message: String },
    Shape(String),
    /// the request exceeds a hard cap (256 signatures, 100 accounts)
    TooMany(usize),
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RpcError::Transport(e) => write!(f, "rpc transport: {e}"),
            RpcError::Http(s) => write!(f, "rpc http {s}"),
            RpcError::Rpc { code, message } => write!(f, "rpc error {code}: {message}"),
            RpcError::Shape(e) => write!(f, "rpc reply shape: {e}"),
            RpcError::TooMany(n) => write!(f, "rpc request too large: {n}"),
        }
    }
}

impl std::error::Error for RpcError {}

/// The JSON-RPC client: reads only, never on the hot path.
pub struct RpcClient {
    http: reqwest::Client,
    /// the endpoint with the key — never printed (`Debug` below), never recorded
    url: String,
    key: ApiKey,
    endpoint_redacted: String,
    next_id: AtomicU64,
    records: Option<std::sync::mpsc::SyncSender<Record>>,
}

impl fmt::Debug for RpcClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RpcClient").field("endpoint", &self.endpoint_redacted).finish()
    }
}

impl RpcClient {
    /// `base` = the endpoint without the key (`config.streams.backfill.url`).
    pub fn new(base: &str, key: ApiKey, records: Option<std::sync::mpsc::SyncSender<Record>>) -> Result<Self, RpcError> {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .map_err(|e| RpcError::Transport(redact(&e.without_url().to_string(), Some(key.expose()))))?;
        let url = super::ws::endpoint_with_key(base, key.expose());
        Ok(Self { http, url, endpoint_redacted: base.to_string(), key, next_id: AtomicU64::new(1), records })
    }

    /// The endpoint with the key stripped (for headers and logs).
    pub fn endpoint(&self) -> &str {
        &self.endpoint_redacted
    }

    fn redact(&self, s: &str) -> String {
        redact(s, Some(self.key.expose()))
    }

    /// One call.  The result is the reply's `result`; the whole pair is recorded (kind 5)
    /// and metered.  `now` = `(unix_ns, mono_ns)` from the live clock.
    pub async fn call(&self, method: &RpcMethod, meter: &CreditMeter, now: (u64, u64)) -> Result<Value, RpcError> {
        match method {
            RpcMethod::GetSignatureStatuses { signatures } if signatures.len() > 256 => return Err(RpcError::TooMany(signatures.len())),
            RpcMethod::GetMultipleAccounts { pubkeys } if pubkeys.len() > 100 => return Err(RpcError::TooMany(pubkeys.len())),
            RpcMethod::GetSlotLeaders { limit, .. } if *limit == 0 || *limit > 5_000 => return Err(RpcError::TooMany(*limit as usize)),
            RpcMethod::GetPriorityFeeEstimate { lookback_slots, .. } if *lookback_slots == 0 || *lookback_slots > 150 => return Err(RpcError::TooMany(*lookback_slots as usize)),
            _ => {}
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let body = method.body(id);
        let started = std::time::Instant::now();
        meter.rpc_call(method, now.0);
        // 2026-09-22 (pre-flight audit): a transport failure used to leave NO record — the runtime
        // never learned that its read died and waited on it.  Every failure is recorded as a pair
        // whose response is `{"error": "<redacted>"}`, so the live handlers see a reply with no
        // result and re-ask.
        let resp = match self.http.post(&self.url).json(&body).send().await {
            Ok(r) => r,
            Err(e) => {
                let msg = self.redact(&e.without_url().to_string());
                self.record(method, serde_json::json!({ "error": msg }), started.elapsed().as_millis() as u64, now);
                return Err(RpcError::Transport(msg));
            }
        };
        let status = resp.status().as_u16();
        let text = match resp.text().await {
            Ok(t) => t,
            Err(e) => {
                let msg = self.redact(&e.without_url().to_string());
                self.record(method, serde_json::json!({ "error": msg }), started.elapsed().as_millis() as u64, now);
                return Err(RpcError::Transport(msg));
            }
        };
        let latency_ms = started.elapsed().as_millis() as u64;
        let reply: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                let msg = self.redact(&format!("{e}: {}", &text[..text.len().min(200)]));
                self.record(method, Value::String(msg.clone()), latency_ms, now);
                return Err(if status >= 400 { RpcError::Http(status) } else { RpcError::Shape(msg) });
            }
        };
        self.record(method, reply.clone(), latency_ms, now);
        if let Some(err) = reply.get("error") {
            let code = err.get("code").and_then(Value::as_i64).unwrap_or(0);
            let message = self.redact(err.get("message").and_then(Value::as_str).unwrap_or(""));
            return Err(RpcError::Rpc { code, message });
        }
        if status >= 400 {
            return Err(RpcError::Http(status));
        }
        reply.get("result").cloned().ok_or_else(|| RpcError::Shape("no result".into()))
    }

    fn record(&self, method: &RpcMethod, response: Value, latency_ms: u64, now: (u64, u64)) {
        let Some(tx) = &self.records else { return };
        let mut response = response;
        redact_value(&mut response, self.key.expose());
        let pair = RpcPair { method: method.name().to_string(), params: method.params(), response, latency_ms };
        let payload = serde_json::to_vec(&pair).unwrap_or_default();
        let _ = tx.try_send(Record::new(kind::RPC, now.0, now.1, 0, payload));
    }
}

fn redact_value(v: &mut Value, key: &str) {
    match v {
        Value::String(s) if s.contains(key) || s.contains("api-key=") => *s = redact(s, Some(key)),
        Value::String(_) => {}
        Value::Array(a) => a.iter_mut().for_each(|x| redact_value(x, key)),
        Value::Object(o) => o.values_mut().for_each(|x| redact_value(x, key)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rpc_method_enum_is_closed() {
        let all = [
            RpcMethod::GetAccountInfo { pubkey: Pubkey::default() },
            RpcMethod::GetMultipleAccounts { pubkeys: vec![] },
            RpcMethod::GetSignatureStatuses { signatures: vec![] },
            RpcMethod::GetSignaturesForAddress { address: Pubkey::default(), limit: 1000, before: None, until: Some("x".into()) },
            RpcMethod::GetTransaction { signature: "s".into() },
            RpcMethod::GetTokenAccountsByOwner { owner: Pubkey::default(), filter: TokenAccountFilter::Program(Pubkey::default()) },
            RpcMethod::GetBalance { pubkey: Pubkey::default() },
            RpcMethod::GetLatestBlockhash,
            RpcMethod::GetSlotLeaders { start_slot: 1_000, limit: 200 },
            RpcMethod::GetPriorityFeeEstimate { account_keys: vec![Pubkey::default()], lookback_slots: 150 },
            RpcMethod::GetSlot,
            RpcMethod::GetBlockSignatures { slot: 452_914_319 },
        ];
        let names: Vec<&str> = all.iter().map(|m| m.name()).collect();
        assert_eq!(names, METHOD_NAMES.to_vec());
        assert_eq!(RpcMethod::GetSlotLeaders { start_slot: 1_000, limit: 200 }.params(), serde_json::json!([1000, 200]));
        // step 3B: the Helius shape, all levels, the lookback the engine asked for
        let fee = all[9].params();
        assert_eq!(fee[0]["accountKeys"][0], Pubkey::default().to_string());
        assert_eq!(fee[0]["options"]["includeAllPriorityFeeLevels"], Value::Bool(true));
        assert_eq!(fee[0]["options"]["lookbackSlots"], Value::Number(150.into()));
        // the sweep's read is parsed and filtered by program; the by-mint form keeps its shape
        assert_eq!(all[5].params()[1]["programId"], Pubkey::default().to_string());
        assert_eq!(all[5].params()[2]["encoding"], "jsonParsed");
        let by_mint = RpcMethod::GetTokenAccountsByOwner { owner: Pubkey::default(), filter: TokenAccountFilter::Mint(Pubkey::default()) };
        assert_eq!(by_mint.params()[1]["mint"], Pubkey::default().to_string());
        assert_eq!(all[7].params()[0]["commitment"], "processed");
        // the shred feed's two reads (2026-10-03)
        assert_eq!(all[10].params()[0]["commitment"], "processed");
        let blk = all[11].params();
        assert_eq!(blk[0], 452_914_319u64);
        assert_eq!(blk[1]["transactionDetails"], "signatures");
        assert_eq!(blk[1]["maxSupportedTransactionVersion"], Value::Number(1.into()));
        assert_eq!(blk[1]["rewards"], Value::Bool(false));
        for n in METHOD_NAMES {
            assert!(n.starts_with("get"), "{n}: reads only");
        }
        // getTransaction always asks for version 1 as a JSON integer
        let p = all[4].params();
        assert_eq!(p[1]["maxSupportedTransactionVersion"], Value::Number(1.into()));
        assert_eq!(p[1]["encoding"], "base64");
        let b = all[4].body(7);
        assert_eq!(b["method"], "getTransaction");
        assert_eq!(b["id"], 7);
        assert_eq!(all[3].params()[1]["until"], "x");
        assert!(all[3].params()[1].get("before").is_none());
    }

    #[test]
    fn credit_meter_prices_per_stream() {
        let m = CreditMeter::new();
        let t = 1_789_581_135_000_000_000u64;
        m.ws_bytes(100_000, t); // 0.1 MB = 2 credits
        m.connection(StreamId::Ws, t); // + 1
        m.preconf_message(t); // 10
        m.preconf_message(t); // 20
        m.laser_bytes(1_000_000, t); // 20
        m.rpc_call(&RpcMethod::GetBalance { pubkey: Pubkey::default() }, t); // 1
        assert_eq!(m.lifetime(StreamId::Ws), 3.0);
        assert_eq!(m.lifetime(StreamId::Preconf), 20.0);
        assert_eq!(m.lifetime(StreamId::Laser), 20.0);
        assert_eq!(m.lifetime(StreamId::Rpc), 1.0);
        assert_eq!(m.lifetime_total(), 44.0);
        let (per, total) = m.last_24h(t);
        assert_eq!(per[StreamId::Ws.index()], 3.0);
        assert_eq!(total, 44.0);
        // 25 hours later the ring has forgotten it
        let (_, later) = m.last_24h(t + 25 * 3_600_000_000_000);
        assert_eq!(later, 0.0);
        assert_eq!(m.lifetime_total(), 44.0, "lifetime never forgets");
        assert!(!m.over_budget(45));
        assert!(m.over_budget(44));
        assert!(!m.over_budget(0), "0 = no budget");
        // a byte is 20 µcredits exactly: a 15 KB frame is 0.3 credits
        let m2 = CreditMeter::new();
        m2.ws_bytes(15_000, t);
        assert_eq!(m2.lifetime(StreamId::Ws), 0.3);
        // persistence round-trip
        let f = m.to_file();
        let back = CreditMeter::from_file(&f);
        assert_eq!(back.lifetime_total(), 44.0);
        assert_eq!(back.to_file(), f);
        // the two feeds of 2026-10-03: a preprocessed message is 0.1 credits, raw shreds are free
        let m3 = CreditMeter::new();
        for _ in 0..25 {
            m3.preproc_message(t);
        }
        assert_eq!(m3.lifetime(StreamId::Preproc), 2.5);
        assert_eq!(m3.lifetime(StreamId::Shred), 0.0);
        assert_eq!(m3.last_24h(t).0[StreamId::Preproc.index()], 2.5);
    }

    #[test]
    fn a_meter_file_from_before_the_shred_feeds_still_loads() {
        // `meter.json` as every run before 2026-10-03 wrote it: five streams.  The lifetime
        // totals are what the credit budget stops on, so they must survive the upgrade.
        let old = r#"{"lifetime_micro":[3000000,20000000,20000000,1000000,0],
                      "ring_buckets":[[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,7],[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
                                      [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
                                      [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]],
                      "ring_hours":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}"#;
        let f: MeterFile = serde_json::from_str(old).expect("the old shape parses");
        let m = CreditMeter::from_file(&f);
        assert_eq!(m.lifetime(StreamId::Ws), 3.0);
        assert_eq!(m.lifetime(StreamId::Preconf), 20.0);
        assert_eq!(m.lifetime_total(), 44.0);
        assert_eq!(m.lifetime(StreamId::Shred), 0.0);
        // the ring keeps the old buckets and has room for the new streams
        let now = m.to_file();
        assert_eq!(now.lifetime_micro.len(), METER_STREAMS);
        assert_eq!(now.ring_buckets.len(), METER_STREAMS);
        assert_eq!(now.ring_buckets[0][23], 7);
        // and what this build writes loads back
        assert_eq!(CreditMeter::from_file(&now).to_file(), now);
    }

    #[test]
    fn client_debug_and_errors_never_carry_the_key() {
        let key = crate::config::ApiKey::test_key("SECRET-KEY-0123456789");
        let c = RpcClient::new("http://127.0.0.1:9", key, None).expect("client");
        let d = format!("{c:?}");
        assert!(!d.contains("SECRET-KEY"));
        assert!(d.contains("127.0.0.1"));
        assert_eq!(c.redact("http://x/?api-key=SECRET-KEY-0123456789&y"), "http://x/?api-key=<redacted>&y");
        let mut v = json!({"a": "see SECRET-KEY-0123456789 here", "b": ["api-key=SECRET-KEY-0123456789"]});
        redact_value(&mut v, "SECRET-KEY-0123456789");
        assert_eq!(v["a"], "see <redacted> here");
        assert_eq!(v["b"][0], "api-key=<redacted>");
    }
}
