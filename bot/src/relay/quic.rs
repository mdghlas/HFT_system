//! The node1 QUIC lane (DECISIONS 59(b)) and its certificate pin, plus the operator probes
//! (`hft-quic-pin`).  One connection per lane, shared by every copy in flight (a `quinn::Connection`
//! is a cheap handle; one `open_bi` per copy); a copy that finds it closed makes a fresh one and
//! re-sends once inside its own task (`send_with_one_retry`, `docs/NEXT_SESSION.md` step 3A
//! "reconnect-and-retry inside the send").  No task ever sleeps: a failed connect fails the copy
//! at once and arms `ConnGate`, which later copies read without waiting.  Warm since 2026-09-30
//! (step 3A part 2, `warm.rs`, DECISIONS 78): quinn sends a keep-alive every `WarmCfg::quic_keep_alive`
//! under a `quic_idle_timeout` (both from the config), and `warm` — the worker's background action
//! at start and every idle gap — makes the connection when the lane has none, so the first copy
//! finds an authenticated connection and a lost one is back within the gate's schedule.

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Attempt, LaneCfg, LaneStats, Stamp};
use crate::streams::LiveClock;

/// The handshake, the auth answer and each reply: the values the 2026-09-21 client used (the
/// HTTP lane's client timeout is the same 5 s).  Plan C2 tightens them once the box has measured
/// node1's real round trip; they bound a task, never the lane (each copy is its own task).
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const AUTH_TIMEOUT: Duration = Duration::from_secs(5);
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

/// Why a send on a connection did not get a status: the connection is gone (`Closed` — the one
/// case worth a fresh connection and one re-send) or something else (a stream the peer stopped,
/// a reply that never came: `Other`, not retried — the copy may well have been received).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QuicErr {
    Closed(String),
    Other(String),
}

/// What one send on a connection reports: the relay's `(status, body)` or why not, and the
/// moment the bytes were handed to the stream (`None` when the stream never opened).
pub(crate) struct OnWire<T> {
    pub reply: Result<T, QuicErr>,
    pub wire: Option<Stamp>,
}

/// The reconnect gate: after a failed connect no copy tries again before `not_before`; a copy
/// that arrives earlier fails at once ("reconnect backoff") instead of sleeping in its task.
/// The wait doubles from 1 s to 30 s across failures and resets on a success — the same
/// schedule the 2026-09-21 worker slept through inside its loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConnGate {
    not_before: Option<Instant>,
    backoff: Duration,
}

impl ConnGate {
    pub(crate) const FIRST: Duration = Duration::from_secs(1);
    pub(crate) const MAX: Duration = Duration::from_secs(30);

    pub(crate) fn new() -> Self {
        Self { not_before: None, backoff: Self::FIRST }
    }

    /// `Ok` = a connect may be tried now; `Err(left)` = how long the gate stays shut.
    pub(crate) fn open_at(&self, now: Instant) -> Result<(), Duration> {
        match self.not_before {
            Some(t) if t > now => Err(t - now),
            _ => Ok(()),
        }
    }

    pub(crate) fn failed(&mut self, now: Instant) {
        self.not_before = Some(now + self.backoff);
        self.backoff = (self.backoff * 2).min(Self::MAX);
    }

    pub(crate) fn succeeded(&mut self) {
        self.not_before = None;
        self.backoff = Self::FIRST;
    }
}

/// The retry rule of one copy, written over three actions so it is testable without a network
/// (`tests.rs`): `connect` yields the connection to use (the live one, or a fresh one), `send`
/// puts the bytes on it, `discard` forgets a connection that proved dead.  One send; if the
/// connection turned out closed, one fresh connection and ONE more send, inside the same task;
/// a failed connect ends the attempt at once.  Bounded by construction: at most two connects and
/// two sends per copy.  The wire stamp reported is the last send's (the one the reply answers).
pub(crate) async fn send_with_one_retry<K, C, CF, S, SF, D, DF>(mut connect: C, mut send: S, mut discard: D, retries_counter: &AtomicU64) -> Attempt
where
    K: Clone,
    C: FnMut() -> CF,
    CF: Future<Output = Result<K, String>>,
    S: FnMut(K) -> SF,
    SF: Future<Output = OnWire<(u16, Vec<u8>)>>,
    D: FnMut(K) -> DF,
    DF: Future<Output = ()>,
{
    let mut retries = 0u8;
    let mut wire: Option<Stamp> = None;
    loop {
        let conn = match connect().await {
            Ok(c) => c,
            Err(e) => return Attempt::failed(e, wire, retries),
        };
        let on = send(conn.clone()).await;
        if on.wire.is_some() {
            wire = on.wire;
        }
        match on.reply {
            Ok((200, _)) => return Attempt { accepted: true, status: 200, error: String::new(), wire, retries },
            Ok((status, body)) => {
                let text: String = String::from_utf8_lossy(&body).chars().take(160).collect();
                return Attempt { accepted: false, status, error: format!("node1 {status}: {text}"), wire, retries };
            }
            Err(QuicErr::Closed(e)) => {
                discard(conn).await;
                if retries == 0 {
                    retries = 1;
                    retries_counter.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                return Attempt::failed(e, wire, retries);
            }
            Err(QuicErr::Other(e)) => {
                // the connection may be fine, but the 2026-09-21 rule stays: forget it so the
                // next copy starts clean rather than inherit a stream the peer is unhappy with
                discard(conn).await;
                return Attempt::failed(e, wire, retries);
            }
        }
    }
}

struct ConnState {
    endpoint: Option<quinn::Endpoint>,
    conn: Option<quinn::Connection>,
    gate: ConnGate,
}

pub(crate) struct QuicLane {
    endpoint_addr: String,
    server_name: String,
    uuid: Option<[u8; 16]>,
    /// the pinned leaf-certificate fingerprint (hex), `"print"`, or none (public roots)
    cert_pin: Option<String>,
    /// quinn's keep-alive interval (`None` = off) and max idle timeout (`warm.rs`)
    keep_alive: Option<Duration>,
    idle_timeout: Duration,
    /// one connect at a time: a copy waiting on this lock finds the fresh connection
    state: tokio::sync::Mutex<ConnState>,
}

impl QuicLane {
    pub(crate) fn new(cfg: &LaneCfg) -> Self {
        let uuid = cfg.api_key.as_ref().and_then(|k| parse_uuid(k.expose()));
        let server_name = cfg.endpoint.split(':').next().unwrap_or("").to_string();
        Self {
            endpoint_addr: cfg.endpoint.clone(),
            server_name,
            uuid,
            cert_pin: cfg.cert_pin_sha256.clone(),
            keep_alive: cfg.warm.quic_keep_alive,
            idle_timeout: cfg.warm.quic_idle_timeout,
            state: tokio::sync::Mutex::new(ConnState { endpoint: None, conn: None, gate: ConnGate::new() }),
        }
    }

    /// The TLS side (the pin or the public roots) and the transport timers: a keep-alive well under
    /// the idle timeout (the config refused an inconsistent pair, `config::RelayCfg::validate_warm`),
    /// so an idle but healthy connection is never closed from our side.
    pub(crate) fn client_config(&self) -> Result<quinn::ClientConfig, String> {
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
        let mut cc = quinn::ClientConfig::new(Arc::new(qc));
        let mut transport = quinn::TransportConfig::default();
        transport.keep_alive_interval(self.keep_alive);
        transport.max_idle_timeout(Some(quinn::IdleTimeout::try_from(self.idle_timeout).map_err(|e| format!("quic_idle_timeout_ms: {e}"))?));
        cc.transport_config(Arc::new(transport));
        Ok(cc)
    }

    /// The connection to send on: the live one, or — under the lock, so two copies never open
    /// two — a fresh one made and authenticated now.  A connection the peer or the idle timeout
    /// closed is replaced here before any send is wasted on it.
    async fn connection(&self, stats: &LaneStats) -> Result<quinn::Connection, String> {
        let mut st = self.state.lock().await;
        self.ensure(&mut st, stats).await
    }

    /// The warm action (`warm.rs`, the worker's background task): a connect when the lane has no
    /// live connection — at start, and after a close, a copy's failed send or the peer's idle
    /// timeout left it without one.  `None` when the connection is live (quinn's keep-alive holds
    /// it) or the gate is shut: nothing touched the network.  Otherwise the connect's outcome,
    /// its wire stamp taken before the handshake so `rtt_us` is the connect + auth time.  Under
    /// the lock, so a copy arriving mid-connect waits for it and finds the fresh connection.
    pub(crate) async fn warm(&self, stats: &LaneStats, clock: &LiveClock) -> Option<Attempt> {
        let mut st = self.state.lock().await;
        if st.conn.as_ref().is_some_and(|c| c.close_reason().is_none()) {
            return None;
        }
        st.conn = None;
        if st.gate.open_at(Instant::now()).is_err() {
            return None;
        }
        let wire = Stamp::now(clock);
        Some(match self.ensure(&mut st, stats).await {
            Ok(_) => Attempt { accepted: true, status: 200, error: String::new(), wire: Some(wire), retries: 0 },
            Err(e) => Attempt::failed(e, Some(wire), 0),
        })
    }

    /// How long the reconnect gate keeps a connect from being tried — `None` when the lane has a
    /// live connection or the gate is open.  Read by the stale-nonce probe (`probe.rs`), which
    /// waits the gate out between its copies; a live copy never waits (it fails at once on a shut
    /// gate, by design).
    pub(crate) async fn gate_left(&self) -> Option<Duration> {
        let st = self.state.lock().await;
        if st.conn.as_ref().is_some_and(|c| c.close_reason().is_none()) {
            return None;
        }
        st.gate.open_at(Instant::now()).err()
    }

    /// Under the lock: the live connection, or a fresh one (gate permitting).
    async fn ensure(&self, st: &mut ConnState, stats: &LaneStats) -> Result<quinn::Connection, String> {
        let live = st.conn.as_ref().filter(|c| c.close_reason().is_none()).cloned();
        if let Some(c) = live {
            return Ok(c);
        }
        st.conn = None;
        if let Err(left) = st.gate.open_at(Instant::now()) {
            return Err(format!("node1: reconnect backoff, {} ms left", left.as_millis()));
        }
        match self.connect(st).await {
            Ok(c) => {
                st.gate.succeeded();
                stats.reconnects.fetch_add(1, Ordering::Relaxed);
                st.conn = Some(c.clone());
                Ok(c)
            }
            Err(e) => {
                st.gate.failed(Instant::now());
                Err(e)
            }
        }
    }

    /// Connect and authenticate (DECISIONS 59(b)): first bidi stream carries the raw 16-byte UUID,
    /// the server answers one byte, 0 = ok.
    async fn connect(&self, st: &mut ConnState) -> Result<quinn::Connection, String> {
        let Some(uuid) = self.uuid else { return Err("node1: NODE1_API_KEY missing or not a UUID".into()) };
        if st.endpoint.is_none() {
            let mut ep = quinn::Endpoint::client("0.0.0.0:0".parse().map_err(|e: std::net::AddrParseError| e.to_string())?).map_err(|e| e.to_string())?;
            ep.set_default_client_config(self.client_config()?);
            st.endpoint = Some(ep);
        }
        let addr = tokio::net::lookup_host(&self.endpoint_addr).await.map_err(|e| e.to_string())?.next().ok_or("node1: no address")?;
        let ep = st.endpoint.as_ref().expect("endpoint");
        let connecting = ep.connect(addr, &self.server_name).map_err(|e| e.to_string())?;
        let conn = tokio::time::timeout(HANDSHAKE_TIMEOUT, connecting).await.map_err(|_| "node1: handshake timeout")?.map_err(|e| e.to_string())?;
        let (mut s, mut r) = conn.open_bi().await.map_err(|e| e.to_string())?;
        s.write_all(&uuid).await.map_err(|e| e.to_string())?;
        // end the auth stream: a server that reads to end-of-stream before answering never
        // answered the un-finished stream (2026-09-22: "auth timeout" on every connect)
        let _ = s.finish();
        let mut ok = [0u8; 1];
        tokio::time::timeout(AUTH_TIMEOUT, r.read_exact(&mut ok)).await.map_err(|_| "node1: auth timeout")?.map_err(|e| e.to_string())?;
        if ok[0] != 0 {
            return Err(format!("node1: auth refused (status {})", ok[0]));
        }
        Ok(conn)
    }

    /// Forget `conn` if it is still the lane's connection (another copy may have replaced it).
    async fn discard(&self, conn: quinn::Connection) {
        let mut st = self.state.lock().await;
        if st.conn.as_ref().map(|c| c.stable_id()) == Some(conn.stable_id()) {
            st.conn = None;
        }
    }

    /// One bidi stream, raw bytes, `finish()`, then the 6-byte header + body.  The wire stamp
    /// is taken immediately before `write_all`, once the stream is open.
    async fn send_on(conn: quinn::Connection, bytes: &[u8], clock: &LiveClock) -> OnWire<(u16, Vec<u8>)> {
        let (mut s, mut r) = match conn.open_bi().await {
            Ok(x) => x,
            Err(e) => return OnWire { reply: Err(QuicErr::Closed(format!("node1: open stream: {e}"))), wire: None },
        };
        let wire = Stamp::now(clock);
        let reply = async {
            s.write_all(bytes).await.map_err(classify_write)?;
            s.finish().map_err(|e| QuicErr::Other(format!("node1: finish: {e}")))?;
            let mut head = [0u8; 6];
            tokio::time::timeout(REPLY_TIMEOUT, r.read_exact(&mut head)).await.map_err(|_| QuicErr::Other("node1: reply timeout".into()))?.map_err(classify_read)?;
            let status = u16::from_be_bytes([head[0], head[1]]);
            let len = u32::from_be_bytes([head[2], head[3], head[4], head[5]]) as usize;
            let mut body = vec![0u8; len.min(64 * 1024)];
            if !body.is_empty() {
                let _ = tokio::time::timeout(REPLY_TIMEOUT, r.read_exact(&mut body)).await;
            }
            Ok((status, body))
        }
        .await;
        OnWire { reply, wire: Some(wire) }
    }

    /// `Attempt` for one copy: the shared connection, one send, one re-send on a fresh
    /// connection if that one was closed (`send_with_one_retry`).
    pub(crate) async fn send(&self, bytes: &[u8], stats: &LaneStats, clock: &LiveClock) -> Attempt {
        send_with_one_retry(
            move || self.connection(stats),
            move |conn| Self::send_on(conn, bytes, clock),
            move |conn| self.discard(conn),
            &stats.retries,
        )
        .await
    }

    /// `send`, handing back the body of the last reply the relay gave beside the attempt
    /// (2026-10-04, the stale-nonce probe, `probe.rs`: node1's answer to an accepted copy is on
    /// its rows too).  The same rule as `send` — the shared connection, one re-send on a fresh
    /// one if that one was closed; the live path is untouched.  The body is node1's own text,
    /// unredacted; empty when no reply came.
    pub(crate) async fn send_with_body(&self, bytes: &[u8], stats: &LaneStats, clock: &LiveClock) -> (Attempt, String) {
        let last: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
        let attempt = send_with_one_retry(
            move || self.connection(stats),
            |conn| {
                let last = &last;
                async move {
                    let on = Self::send_on(conn, bytes, clock).await;
                    if let (Ok((_, body)), Ok(mut g)) = (&on.reply, last.lock()) {
                        *g = body.clone();
                    }
                    on
                }
            },
            move |conn| self.discard(conn),
            &stats.retries,
        )
        .await;
        let body = last.into_inner().unwrap_or_default();
        (attempt, String::from_utf8_lossy(&body).into_owned())
    }
}

fn classify_write(e: quinn::WriteError) -> QuicErr {
    match e {
        quinn::WriteError::ConnectionLost(c) => QuicErr::Closed(format!("node1: connection lost: {c}")),
        other => QuicErr::Other(format!("node1: write: {other}")),
    }
}

fn classify_read(e: quinn::ReadExactError) -> QuicErr {
    match e {
        quinn::ReadExactError::ReadError(quinn::ReadError::ConnectionLost(c)) => QuicErr::Closed(format!("node1: connection lost: {c}")),
        other => QuicErr::Other(format!("node1: read: {other}")),
    }
}

// ------------------------------------------------------------------ the certificate pin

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
