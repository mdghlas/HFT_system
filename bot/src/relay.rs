//! The relay client — the `live` feature's ONLY network sender (SPEC §0, §6.6; DECISIONS 53, 59).
//! Written 2026-09-21.  Until this file existed, `live = []` and `mode.shadow = false` was a fatal
//! config error; a shadow run has never linked it and never will (`ShadowSender` is the default).
//!
//! **Shape.** One `LiveSender` holds one *lane* per relay named in the engine's `landing.relays`.
//! `Sender::send` — the hot-path call, made once per copy right after signing — does exactly one
//! thing: a non-blocking `try_send` of the signed bytes into that lane's bounded queue, and returns
//! `Sent` or `Failed`.  It never waits on a socket, never allocates beyond the one copy of the
//! ~1.2 KB wire bytes, and never learns the relay's answer.  A worker task per lane does the
//! network I/O and writes every outcome — accepted / rejected / transport error, with the relay's
//! latency — to `relay_log_<stamp>.jsonl` and to per-lane counters.  Inclusion is the backbone's
//! business (LaserStream), not the relay's.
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
//!   (`u16` status big-endian, `u32` body length big-endian) then UTF-8.  2 TPS by default.  The
//!   connection is reused, never re-established per send; it reconnects with backoff on error.
//!
//! **Secrets.** The node1 UUID comes from the environment (`NODE1_API_KEY`) and appears in no log,
//! no error string and no record — every error is passed through `config::redact` first.  Helius
//! Sender needs no key at the default tier; if a `SENDER_API_KEY` is set it is appended as the
//! documented query parameter and redacted the same way.
//!
//! **What this file does NOT do**, deliberately: retry a rejected copy (the intent's other copies
//! and the on-chain guard are the retry), re-sign anything, read the chain, or block.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::mpsc as amp;

use crate::config::{redact, ApiKey};
use crate::landing::{CopyRecord, Intent, SendOutcome, Sender};

/// How many copies a lane's queue holds before `send` reports `Failed("queue_full")`.  The queue
/// only ever backs up if the worker is slower than the multicast; 64 is a whole minute of intents
/// at the observed act rate, so a full queue is a dead worker, not congestion.
pub const LANE_QUEUE: usize = 64;

/// The relay's answer, or why there was none.  One line per copy in `relay_log_<stamp>.jsonl`.
#[derive(Debug, Clone, Serialize)]
pub struct RelayOutcome {
    pub intent_id: u64,
    pub relay: String,
    /// base58 of the copy's signature — the key that joins this line to the intent line and, once
    /// the backbone sees it, to the chain
    pub sig: String,
    /// the relay took it (HTTP: a JSON-RPC `result`; QUIC: status 200)
    pub accepted: bool,
    /// HTTP status or QUIC status word; 0 when the transport itself failed
    pub status: u16,
    /// the relay's message when it refused, or the transport error, redacted; empty when accepted
    pub error: String,
    /// queue wait + wire round trip, from `send()` to the reply
    pub latency_ms: u32,
    /// unix ns at the moment the copy left the process
    pub sent_unix_ns: u64,
    /// unix ns of the reply (or of the failure)
    pub reply_unix_ns: u64,
}

/// Per-lane counters, read by the status line and written to `run_summary.json`.
#[derive(Debug, Default)]
pub struct LaneStats {
    pub queued: AtomicU64,
    pub queue_full: AtomicU64,
    pub rate_limited: AtomicU64,
    pub accepted: AtomicU64,
    pub rejected: AtomicU64,
    pub transport_errors: AtomicU64,
    pub reconnects: AtomicU64,
    /// sum of latency_ms over accepted+rejected, for the status line's mean
    pub latency_ms_sum: AtomicU64,
    pub last_error: Mutex<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LaneSummary {
    pub relay: String,
    pub queued: u64,
    pub queue_full: u64,
    pub rate_limited: u64,
    pub accepted: u64,
    pub rejected: u64,
    pub transport_errors: u64,
    pub reconnects: u64,
    pub mean_latency_ms: f64,
    pub last_error: String,
}

impl LaneStats {
    fn summary(&self, relay: &str) -> LaneSummary {
        let acc = self.accepted.load(Ordering::Relaxed);
        let rej = self.rejected.load(Ordering::Relaxed);
        let n = acc + rej;
        LaneSummary {
            relay: relay.to_string(),
            queued: self.queued.load(Ordering::Relaxed),
            queue_full: self.queue_full.load(Ordering::Relaxed),
            rate_limited: self.rate_limited.load(Ordering::Relaxed),
            accepted: acc,
            rejected: rej,
            transport_errors: self.transport_errors.load(Ordering::Relaxed),
            reconnects: self.reconnects.load(Ordering::Relaxed),
            mean_latency_ms: if n == 0 { 0.0 } else { self.latency_ms_sum.load(Ordering::Relaxed) as f64 / n as f64 },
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

/// One lane's configuration, built by `main` from `config.relays[name]` (SPEC §9.5).
#[derive(Debug, Clone)]
pub struct LaneCfg {
    pub relay: String,
    pub endpoint: String,
    pub protocol: Protocol,
    /// the provider's published limit; `None` = unlimited from our side
    pub rate_limit_tps: Option<u32>,
    /// node1: the account UUID; Helius Sender: the optional higher-tier key; Jito: none
    pub api_key: Option<ApiKey>,
    /// Jito documents `skipPreflight` nowhere; Helius requires it.  Sent only when true.
    pub skip_preflight: bool,
    /// QUIC lanes: pin the endpoint's leaf certificate to this SHA-256 hex fingerprint; `"print"`
    /// logs the presented fingerprint and refuses; `None` = the public root store
    pub cert_pin_sha256: Option<String>,
}

struct SendJob {
    intent_id: u64,
    sig: [u8; 64],
    bytes: Vec<u8>,
    queued_at: Instant,
    sent_unix_ns: u64,
}

struct Lane {
    tx: mpsc::SyncSender<SendJob>,
    stats: Arc<LaneStats>,
}

/// The live sender.  `Sender::send` is the only hot-path entry.
pub struct LiveSender {
    lanes: BTreeMap<String, Lane>,
    log: Arc<OutcomeLog>,
    refused: Arc<Refused>,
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
    /// Spawns one worker per lane on `rt`.  `out_dir`/`stamp` name the outcome log.
    pub fn spawn(rt: &tokio::runtime::Handle, lanes: Vec<LaneCfg>, out_dir: &std::path::Path, stamp: &str) -> std::io::Result<Self> {
        let log = Arc::new(OutcomeLog::open(&out_dir.join(format!("relay_log_{stamp}.jsonl")))?);
        let refused = Arc::new(Refused::new());
        let mut map = BTreeMap::new();
        for cfg in lanes {
            let (tx, rx) = mpsc::sync_channel::<SendJob>(LANE_QUEUE);
            let stats = Arc::new(LaneStats::default());
            let worker = Worker { cfg: cfg.clone(), stats: stats.clone(), log: log.clone(), refused: refused.clone() };
            rt.spawn(async move { worker.run(rx).await });
            map.insert(cfg.relay.clone(), Lane { tx, stats });
        }
        Ok(Self { lanes: map, log, refused })
    }

    pub fn summary(&self) -> Vec<LaneSummary> {
        self.lanes.iter().map(|(k, l)| l.stats.summary(k)).collect()
    }

    pub fn stats(&self, relay: &str) -> Option<Arc<LaneStats>> {
        self.lanes.get(relay).map(|l| l.stats.clone())
    }

    pub fn outcomes_written(&self) -> u64 {
        self.log.written.load(Ordering::Relaxed)
    }
}

impl Sender for LiveSender {
    fn is_refused(&self, sig: &str) -> bool {
        self.refused.contains(sig)
    }

    fn send(&self, intent: &Intent, copy: &CopyRecord, bytes: &[u8]) -> SendOutcome {
        let Some(lane) = self.lanes.get(&copy.relay) else {
            self.refused.insert(bs58::encode(copy.sig).into_string());
            return SendOutcome::Failed(format!("no lane for relay {}", copy.relay));
        };
        let job = SendJob { intent_id: intent.id, sig: copy.sig, bytes: bytes.to_vec(), queued_at: Instant::now(), sent_unix_ns: now_unix_ns() };
        match lane.tx.try_send(job) {
            Ok(()) => {
                lane.stats.queued.fetch_add(1, Ordering::Relaxed);
                SendOutcome::Sent
            }
            Err(mpsc::TrySendError::Full(_)) => {
                lane.stats.queue_full.fetch_add(1, Ordering::Relaxed);
                self.refused.insert(bs58::encode(copy.sig).into_string());
                SendOutcome::Failed("queue_full".into())
            }
            Err(mpsc::TrySendError::Disconnected(_)) => {
                self.refused.insert(bs58::encode(copy.sig).into_string());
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
                    w.fetch_add(1, Ordering::Relaxed);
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

fn now_unix_ns() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
}

// ------------------------------------------------------------------ the rate limiter

/// A token bucket of `tps` tokens refilled continuously; a copy that finds it empty is DROPPED,
/// never queued (a delayed copy is a stale copy).
struct Bucket {
    tokens: f64,
    tps: f64,
    last: Instant,
}

impl Bucket {
    fn new(tps: Option<u32>) -> Option<Bucket> {
        tps.map(|t| Bucket { tokens: t as f64, tps: t as f64, last: Instant::now() })
    }
    fn take(&mut self) -> bool {
        let now = Instant::now();
        self.tokens = (self.tokens + now.duration_since(self.last).as_secs_f64() * self.tps).min(self.tps);
        self.last = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

// ------------------------------------------------------------------ the workers

struct Worker {
    cfg: LaneCfg,
    stats: Arc<LaneStats>,
    log: Arc<OutcomeLog>,
    refused: Arc<Refused>,
}

impl Worker {
    fn redact(&self, s: &str) -> String {
        redact(s, self.cfg.api_key.as_ref().map(|k| k.expose()))
    }

    async fn run(self, rx: mpsc::Receiver<SendJob>) {
        let mut bucket = Bucket::new(self.cfg.rate_limit_tps);
        let mut transport = match self.cfg.protocol {
            Protocol::HttpJsonRpc => Transport::Http(HttpLane::new(&self.cfg)),
            Protocol::Quic => Transport::Quic(QuicLane::new(&self.cfg)),
        };
        // the std receiver is blocking; hop it onto a blocking-friendly wait so the runtime's
        // workers are never parked on it
        let (atx, mut arx) = amp::channel::<SendJob>(LANE_QUEUE);
        std::thread::Builder::new()
            .name(format!("relay-{}-q", self.cfg.relay))
            .spawn(move || {
                while let Ok(j) = rx.recv() {
                    if atx.blocking_send(j).is_err() {
                        break;
                    }
                }
            })
            .expect("relay queue thread");
        while let Some(job) = arx.recv().await {
            if let Some(b) = bucket.as_mut() {
                if !b.take() {
                    self.stats.rate_limited.fetch_add(1, Ordering::Relaxed);
                    self.refused.insert(bs58::encode(job.sig).into_string());
                    self.log.record(RelayOutcome {
                        intent_id: job.intent_id,
                        relay: self.cfg.relay.clone(),
                        sig: bs58::encode(job.sig).into_string(),
                        accepted: false,
                        status: 0,
                        error: "rate_limited".into(),
                        latency_ms: job.queued_at.elapsed().as_millis() as u32,
                        sent_unix_ns: job.sent_unix_ns,
                        reply_unix_ns: now_unix_ns(),
                    });
                    continue;
                }
            }
            let (accepted, status, err) = match &mut transport {
                Transport::Http(h) => h.send(&job.bytes).await,
                Transport::Quic(q) => q.send(&job.bytes, &self.stats).await,
            };
            let latency_ms = job.queued_at.elapsed().as_millis() as u32;
            let err = self.redact(&err);
            if !accepted {
                self.refused.insert(bs58::encode(job.sig).into_string());
            }
            if accepted {
                self.stats.accepted.fetch_add(1, Ordering::Relaxed);
            } else if status == 0 {
                self.stats.transport_errors.fetch_add(1, Ordering::Relaxed);
            } else {
                self.stats.rejected.fetch_add(1, Ordering::Relaxed);
            }
            if accepted || status != 0 {
                self.stats.latency_ms_sum.fetch_add(latency_ms as u64, Ordering::Relaxed);
            }
            if !err.is_empty() {
                if let Ok(mut l) = self.stats.last_error.lock() {
                    *l = err.clone();
                }
            }
            self.log.record(RelayOutcome {
                intent_id: job.intent_id,
                relay: self.cfg.relay.clone(),
                sig: bs58::encode(job.sig).into_string(),
                accepted,
                status,
                error: err,
                latency_ms,
                sent_unix_ns: job.sent_unix_ns,
                reply_unix_ns: now_unix_ns(),
            });
        }
    }
}

enum Transport {
    Http(HttpLane),
    Quic(QuicLane),
}

// ---- HTTP JSON-RPC (Helius Sender, Jito) ----

struct HttpLane {
    client: reqwest::Client,
    url: String,
    skip_preflight: bool,
    next_id: u64,
}

impl HttpLane {
    fn new(cfg: &LaneCfg) -> Self {
        let mut url = cfg.endpoint.clone();
        if let Some(k) = cfg.api_key.as_ref() {
            // Helius Sender's documented higher-tier form: `?api-key=…` (redacted everywhere else)
            url = format!("{url}{}api-key={}", if url.contains('?') { "&" } else { "?" }, k.expose());
        }
        let client = reqwest::Client::builder()
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_nodelay(true)
            .timeout(Duration::from_secs(5))
            .build()
            .expect("reqwest client");
        Self { client, url, skip_preflight: cfg.skip_preflight, next_id: 1 }
    }

    /// `(accepted, http status, error)`.  Accepted = 2xx AND a JSON-RPC `result`.
    async fn send(&mut self, bytes: &[u8]) -> (bool, u16, String) {
        use base64::Engine as _;
        let tx_b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        let id = self.next_id;
        self.next_id += 1;
        let opts = if self.skip_preflight {
            serde_json::json!({ "encoding": "base64", "skipPreflight": true, "maxRetries": 0 })
        } else {
            serde_json::json!({ "encoding": "base64" })
        };
        let body = serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "sendTransaction", "params": [tx_b64, opts] });
        match self.client.post(&self.url).json(&body).send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let text = resp.text().await.unwrap_or_default();
                let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
                if let Some(e) = v.get("error") {
                    (false, status, format!("rpc: {}", e.get("message").and_then(|m| m.as_str()).unwrap_or("?")))
                } else if v.get("result").is_some() && (200..300).contains(&status) {
                    (true, status, String::new())
                } else {
                    (false, status, format!("http {status}: {}", text.chars().take(160).collect::<String>()))
                }
            }
            Err(e) => (false, 0, format!("transport: {e}")),
        }
    }
}

// ---- QUIC (node1) ----

struct QuicLane {
    endpoint_addr: String,
    server_name: String,
    uuid: Option<[u8; 16]>,
    endpoint: Option<quinn::Endpoint>,
    conn: Option<quinn::Connection>,
    backoff: Duration,
    /// the pinned leaf-certificate fingerprint (hex), `"print"`, or none (public roots)
    cert_pin: Option<String>,
}

/// Certificate PINNING for a QUIC lane (2026-09-22): the endpoint's leaf certificate must hash
/// (SHA-256 of its DER) to the configured fingerprint — that certificate and no other, whoever
/// signed it.  Stricter than the public root store on identity (one certificate, not any
/// certificate any public authority would sign for the name), which is what a relay whose
/// certificate is signed by a private issuer needs.  `Print` logs the presented fingerprint and
/// refuses the handshake, so the operator takes the pin from a real handshake, never from a guess.
#[derive(Debug)]
pub struct PinnedCert {
    pub expect: Option<[u8; 32]>,
    pub relay: String,
}

/// The operator's login probe (`hft-quic-pin <host:port> --auth`): a pinned handshake, then the
/// 16-byte UUID on the first stream (finished), and the server's answer byte — the QUIC login of
/// decision 59(b) exercised on its own, off the hot path.
pub async fn quic_auth_probe(endpoint: &str, pin_hex: &str, uuid: [u8; 16]) -> Result<String, String> {
    let server_name = endpoint.split(':').next().unwrap_or("").to_string();
    let bytes = (0..pin_hex.len()).step_by(2).map(|i| u8::from_str_radix(pin_hex.get(i..i + 2).unwrap_or("zz"), 16)).collect::<Result<Vec<u8>, _>>().map_err(|_| "pin is not hex")?;
    let expect = <[u8; 32]>::try_from(bytes).map_err(|_| "pin is not 32 bytes")?;
    let verifier = Arc::new(PinnedCert { expect: Some(expect), relay: server_name.clone() });
    let tls = rustls::ClientConfig::builder().dangerous().with_custom_certificate_verifier(verifier).with_no_client_auth();
    let qc = quinn::crypto::rustls::QuicClientConfig::try_from(tls).map_err(|e| e.to_string())?;
    let mut ep = quinn::Endpoint::client("0.0.0.0:0".parse().map_err(|e: std::net::AddrParseError| e.to_string())?).map_err(|e| e.to_string())?;
    ep.set_default_client_config(quinn::ClientConfig::new(Arc::new(qc)));
    let addr = tokio::net::lookup_host(endpoint).await.map_err(|e| e.to_string())?.next().ok_or("no address")?;
    let t0 = Instant::now();
    let conn = ep.connect(addr, &server_name).map_err(|e| e.to_string())?.await.map_err(|e| format!("handshake: {e}"))?;
    let t1 = t0.elapsed();
    let (mut s, mut r) = conn.open_bi().await.map_err(|e| e.to_string())?;
    s.write_all(&uuid).await.map_err(|e| e.to_string())?;
    let _ = s.finish();
    let mut ok = [0u8; 1];
    match tokio::time::timeout(Duration::from_secs(5), r.read_exact(&mut ok)).await {
        Ok(Ok(())) => Ok(format!("handshake {:.1} ms; auth answered {} after {:.1} ms ({})", t1.as_secs_f64() * 1e3, ok[0], t0.elapsed().as_secs_f64() * 1e3, if ok[0] == 0 { "OK" } else { "refused" })),
        Ok(Err(e)) => Err(format!("handshake {:.1} ms; auth stream error: {e}", t1.as_secs_f64() * 1e3)),
        Err(_) => Err(format!("handshake {:.1} ms; auth: no answer in 5 s", t1.as_secs_f64() * 1e3)),
    }
}

/// The operator's pin probe (`hft-quic-pin`): one handshake with `Print`, returning what the
/// endpoint presented (the fingerprint is inside the refusal's text).
pub async fn quic_pin_probe(endpoint: &str) -> Result<String, String> {
    let server_name = endpoint.split(':').next().unwrap_or("").to_string();
    let verifier = Arc::new(PinnedCert { expect: None, relay: server_name.clone() });
    let tls = rustls::ClientConfig::builder().dangerous().with_custom_certificate_verifier(verifier).with_no_client_auth();
    let qc = quinn::crypto::rustls::QuicClientConfig::try_from(tls).map_err(|e| e.to_string())?;
    let mut ep = quinn::Endpoint::client("0.0.0.0:0".parse().map_err(|e: std::net::AddrParseError| e.to_string())?).map_err(|e| e.to_string())?;
    ep.set_default_client_config(quinn::ClientConfig::new(Arc::new(qc)));
    let addr = tokio::net::lookup_host(endpoint).await.map_err(|e| e.to_string())?.next().ok_or("no address")?;
    match ep.connect(addr, &server_name).map_err(|e| e.to_string())?.await {
        Ok(_) => Err("the handshake succeeded with no pin — the verifier did not run".into()),
        Err(e) => Ok(e.to_string()),
    }
}

impl rustls::client::danger::ServerCertVerifier for PinnedCert {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        use sha2::Digest as _;
        let got: [u8; 32] = sha2::Sha256::digest(end_entity.as_ref()).into();
        let hex: String = got.iter().map(|b| format!("{b:02x}")).collect();
        match self.expect {
            Some(e) if e == got => Ok(rustls::client::danger::ServerCertVerified::assertion()),
            Some(_) => Err(rustls::Error::General(format!("{}: certificate fingerprint {hex} is not the pinned one", self.relay))),
            None => Err(rustls::Error::General(format!("{}: PIN PRINT — the endpoint presented certificate sha256 {hex}; write it into relays.{}.cert_pin_sha256", self.relay, self.relay))),
        }
    }
    fn verify_tls12_signature(&self, message: &[u8], cert: &rustls::pki_types::CertificateDer<'_>, dss: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &rustls::crypto::ring::default_provider().signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, message: &[u8], cert: &rustls::pki_types::CertificateDer<'_>, dss: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &rustls::crypto::ring::default_provider().signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        rustls::crypto::ring::default_provider().signature_verification_algorithms.supported_schemes()
    }
}

impl QuicLane {
    fn new(cfg: &LaneCfg) -> Self {
        let uuid = cfg.api_key.as_ref().and_then(|k| parse_uuid(k.expose()));
        let server_name = cfg.endpoint.split(':').next().unwrap_or("").to_string();
        Self { endpoint_addr: cfg.endpoint.clone(), server_name, uuid, endpoint: None, conn: None, backoff: Duration::from_secs(1), cert_pin: cfg.cert_pin_sha256.clone() }
    }

    fn client_config(&self) -> Result<quinn::ClientConfig, String> {
        let tls = match self.cert_pin.as_deref() {
            None => {
                let mut roots = rustls::RootCertStore::empty();
                roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
                rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth()
            }
            Some(pin) => {
                let expect = if pin.eq_ignore_ascii_case("print") {
                    None
                } else {
                    let bytes = (0..pin.len()).step_by(2).map(|i| u8::from_str_radix(pin.get(i..i + 2).unwrap_or("zz"), 16)).collect::<Result<Vec<u8>, _>>().map_err(|_| format!("cert_pin_sha256 for {} is not 64 hex characters", self.server_name))?;
                    Some(<[u8; 32]>::try_from(bytes).map_err(|_| format!("cert_pin_sha256 for {} is not 32 bytes", self.server_name))?)
                };
                let verifier = Arc::new(PinnedCert { expect, relay: self.server_name.clone() });
                rustls::ClientConfig::builder().dangerous().with_custom_certificate_verifier(verifier).with_no_client_auth()
            }
        };
        let qc = quinn::crypto::rustls::QuicClientConfig::try_from(tls).map_err(|e| e.to_string())?;
        Ok(quinn::ClientConfig::new(Arc::new(qc)))
    }

    /// Connect and authenticate (DECISIONS 59(b)): first bidi stream carries the raw 16-byte UUID,
    /// the server answers one byte, 0 = ok.
    async fn connect(&mut self, stats: &LaneStats) -> Result<(), String> {
        let Some(uuid) = self.uuid else { return Err("node1: NODE1_API_KEY missing or not a UUID".into()) };
        if self.endpoint.is_none() {
            let mut ep = quinn::Endpoint::client("0.0.0.0:0".parse().map_err(|e: std::net::AddrParseError| e.to_string())?).map_err(|e| e.to_string())?;
            ep.set_default_client_config(self.client_config()?);
            self.endpoint = Some(ep);
        }
        let addr = tokio::net::lookup_host(&self.endpoint_addr).await.map_err(|e| e.to_string())?.next().ok_or("node1: no address")?;
        let ep = self.endpoint.as_ref().expect("endpoint");
        let conn = ep.connect(addr, &self.server_name).map_err(|e| e.to_string())?.await.map_err(|e| e.to_string())?;
        let (mut s, mut r) = conn.open_bi().await.map_err(|e| e.to_string())?;
        s.write_all(&uuid).await.map_err(|e| e.to_string())?;
        // end the auth stream: a server that reads to end-of-stream before answering never
        // answered the un-finished stream (2026-09-22: "auth timeout" on every connect)
        let _ = s.finish();
        let mut ok = [0u8; 1];
        tokio::time::timeout(Duration::from_secs(5), r.read_exact(&mut ok)).await.map_err(|_| "node1: auth timeout")?.map_err(|e| e.to_string())?;
        if ok[0] != 0 {
            return Err(format!("node1: auth refused (status {})", ok[0]));
        }
        self.conn = Some(conn);
        self.backoff = Duration::from_secs(1);
        stats.reconnects.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// `(accepted, status word, error)`.  One bidi stream per transaction, raw bytes, `finish()`,
    /// then the 6-byte header + body.
    async fn send(&mut self, bytes: &[u8], stats: &LaneStats) -> (bool, u16, String) {
        if self.conn.is_none() {
            if let Err(e) = self.connect(stats).await {
                let b = self.backoff;
                self.backoff = (self.backoff * 2).min(Duration::from_secs(30));
                tokio::time::sleep(b).await;
                return (false, 0, e);
            }
        }
        let conn = self.conn.as_ref().expect("connection");
        let r: Result<(u16, Vec<u8>), String> = async {
            let (mut s, mut rcv) = conn.open_bi().await.map_err(|e| e.to_string())?;
            s.write_all(bytes).await.map_err(|e| e.to_string())?;
            s.finish().map_err(|e| e.to_string())?;
            let mut head = [0u8; 6];
            tokio::time::timeout(Duration::from_secs(5), rcv.read_exact(&mut head)).await.map_err(|_| "node1: reply timeout")?.map_err(|e| e.to_string())?;
            let status = u16::from_be_bytes([head[0], head[1]]);
            let len = u32::from_be_bytes([head[2], head[3], head[4], head[5]]) as usize;
            let mut body = vec![0u8; len.min(64 * 1024)];
            if !body.is_empty() {
                let _ = tokio::time::timeout(Duration::from_secs(5), rcv.read_exact(&mut body)).await;
            }
            Ok((status, body))
        }
        .await;
        match r {
            Ok((200, _)) => (true, 200, String::new()),
            Ok((status, body)) => (false, status, format!("node1 {status}: {}", String::from_utf8_lossy(&body).chars().take(160).collect::<String>())),
            Err(e) => {
                // a dead connection: drop it so the next send reconnects
                self.conn = None;
                (false, 0, e)
            }
        }
    }
}

/// `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` (or 32 hex chars) → 16 raw bytes, the wire form node1
/// wants ("the raw 16-byte UUID").
pub fn parse_uuid(s: &str) -> Option<[u8; 16]> {
    let hex: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() != 32 {
        return None;
    }
    let mut out = [0u8; 16];
    for i in 0..16 {
        out[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_parses_canonical_and_bare_forms() {
        let a = parse_uuid("123e4567-e89b-12d3-a456-426614174000").unwrap();
        let b = parse_uuid("123e4567e89b12d3a456426614174000").unwrap();
        assert_eq!(a, b);
        assert_eq!(a[0], 0x12);
        assert_eq!(a[15], 0x00);
        assert!(parse_uuid("not-a-uuid").is_none());
        assert!(parse_uuid("123e4567-e89b-12d3-a456-42661417400").is_none(), "31 hex chars");
    }

    #[test]
    fn bucket_drops_beyond_the_rate_and_refills() {
        let mut b = Bucket::new(Some(2)).unwrap();
        assert!(b.take());
        assert!(b.take());
        assert!(!b.take(), "the third in the same instant is dropped");
        std::thread::sleep(Duration::from_millis(600));
        assert!(b.take(), "~1.2 tokens refilled at 2/s");
        assert!(Bucket::new(None).is_none(), "no limit, no bucket");
    }

    /// The hot-path contract: `send` never blocks and never touches the network — a lane whose
    /// worker is gone reports `lane_dead`, a full queue reports `queue_full`, and both return
    /// immediately.
    #[test]
    fn send_is_non_blocking_and_names_its_failures() {
        let (tx, rx) = mpsc::sync_channel::<SendJob>(1);
        let stats = Arc::new(LaneStats::default());
        let dir = std::env::temp_dir().join(format!("hft-relay-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = Arc::new(OutcomeLog::open(&dir.join("relay_log_t.jsonl")).unwrap());
        let mut lanes = BTreeMap::new();
        lanes.insert("r".to_string(), Lane { tx, stats: stats.clone() });
        let s = LiveSender { lanes, log, refused: Arc::new(Refused::new()) };
        let intent = crate::landing::Intent {
            id: 7,
            template: crate::templates::Template::Buy,
            mint: solana_pubkey::Pubkey::default(),
            built_slot: 1,
            nonce: None,
            record: crate::templates::TemplateRecord {
                intent_id: 7,
                map: crate::templates::IndexMap { template: crate::templates::Template::Buy, envelope: crate::types::EnvelopeKind::Legacy, roles: Vec::new() },
                unsigned_hash: [0u8; 32],
                bytes_len: 3,
                provisional: false,
                accounts: Vec::new(),
                data_by_role: Vec::new(),
            },
            seed: [0u8; 12],
            copies: Vec::new(),
            state: crate::landing::IntentState::Built,
        };
        let copy = CopyRecord { relay: "r".into(), sig: [1u8; 64], tip_account: solana_pubkey::Pubkey::default(), tip_lamports: 0, sent_mono_ns: 0, unsigned_hash: [0u8; 32], bytes_len: 3, tip_account_placeholder: false };
        let t0 = Instant::now();
        assert_eq!(s.send(&intent, &copy, &[1, 2, 3]), SendOutcome::Sent);
        assert_eq!(s.send(&intent, &copy, &[1, 2, 3]), SendOutcome::Failed("queue_full".into()));
        assert!(t0.elapsed() < Duration::from_millis(50));
        assert_eq!(stats.queued.load(Ordering::Relaxed), 1);
        assert_eq!(stats.queue_full.load(Ordering::Relaxed), 1);
        drop(rx);
        assert_eq!(s.send(&intent, &copy, &[1, 2, 3]), SendOutcome::Failed("lane_dead".into()));
        let other = CopyRecord { relay: "nope".into(), sig: [2u8; 64], ..copy };
        assert!(matches!(s.send(&intent, &other, &[]), SendOutcome::Failed(m) if m.contains("no lane")));
        // every failed send is a refused copy: the verdict never waits for it
        assert!(s.is_refused(&bs58::encode([1u8; 64]).into_string()) && s.is_refused(&bs58::encode([2u8; 64]).into_string()));
        assert!(!s.is_refused(&bs58::encode([3u8; 64]).into_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
