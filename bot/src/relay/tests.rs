//! Relay tests without a network: a local HTTP stub on 127.0.0.1 for the dispatch, fakes for the
//! QUIC retry rule (`send_with_one_retry` takes its three actions as closures), and the pieces
//! (bucket, gate, uuid) on their own.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::quic::{send_with_one_retry, ConnGate, OnWire, QuicErr, QuicLane};
use super::warm::{Ping, PingMethod, WarmCfg};
use super::*;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("hft-relay-{tag}-{}-{}", std::process::id(), crate::streams::unix_ns_now()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn fake_intent(id: u64) -> Intent {
    Intent {
        id,
        template: crate::templates::Template::Buy,
        mint: solana_pubkey::Pubkey::default(),
        built_slot: 1,
        nonce: None,
        record: crate::templates::TemplateRecord {
            intent_id: id,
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
    }
}

fn copy(relay: &str, sig_byte: u8, sent_mono_ns: u64) -> CopyRecord {
    CopyRecord {
        relay: relay.into(),
        sig: [sig_byte; 64],
        tip_account: solana_pubkey::Pubkey::default(),
        tip_lamports: 0,
        sent_mono_ns,
        trigger_recv_mono_ns: 10,
        unsigned_hash: [0u8; 32],
        bytes_len: 3,
        tip_account_placeholder: false,
        path: relay.into(),
        region: String::new(),
        priority_fee_lamports: 0,
    }
}

fn http_lane(relay: &str, addr: std::net::SocketAddr, in_flight: usize) -> LaneCfg {
    LaneCfg { relay: relay.into(), endpoint: format!("http://{addr}/"), protocol: Protocol::HttpJsonRpc, wire: RpcWire::SendTransaction, rate_limit_tps: None, rate_limit_group: None, rate_limit_per_minute: None, api_key: None, skip_preflight: true, cert_pin_sha256: None, in_flight, warm: WarmCfg::none() }
}

/// A lane that pings the stub's `/ping` (GET) after `after` idle.
fn warm_lane(relay: &str, addr: std::net::SocketAddr, after: Duration) -> LaneCfg {
    let mut warm = WarmCfg::none();
    warm.after = after;
    warm.ping = Some(Ping { method: PingMethod::Get, url: super::warm::ping_url(&format!("http://{addr}/"), "/ping").unwrap() });
    LaneCfg { warm, ..http_lane(relay, addr, LANE_IN_FLIGHT) }
}

/// `warm_lane` keeping `connections` connections warm (`RelayCfg::warm_connections`, DECISIONS 88).
fn warm_lane_n(relay: &str, addr: std::net::SocketAddr, after: Duration, connections: usize) -> LaneCfg {
    let mut lane = warm_lane(relay, addr, after);
    lane.warm.connections = connections;
    lane
}

/// Polls `f` until it holds, at most `max`.
fn wait_for(max: Duration, what: &str, mut f: impl FnMut() -> bool) {
    let t0 = Instant::now();
    while !f() {
        assert!(t0.elapsed() < max, "{what}: not within {max:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The log's lines right now (no waiting).
fn lines_now(dir: &std::path::Path) -> Vec<RelayOutcome> {
    std::fs::read_to_string(dir.join("relay_log_t.jsonl")).unwrap_or_default().lines().map(|l| serde_json::from_str::<RelayOutcome>(l).unwrap()).collect()
}

/// Waits until the log holds `n` lines (at most `max`), then parses them.
fn outcomes(s: &LiveSender, dir: &std::path::Path, n: u64, max: Duration) -> Vec<RelayOutcome> {
    let t0 = Instant::now();
    while s.outcomes_written() < n {
        assert!(t0.elapsed() < max, "only {} of {n} outcomes after {:?}", s.outcomes_written(), max);
        std::thread::sleep(Duration::from_millis(2));
    }
    let text = std::fs::read_to_string(dir.join("relay_log_t.jsonl")).unwrap();
    text.lines().map(|l| serde_json::from_str::<RelayOutcome>(l).unwrap()).collect()
}

/// A JSON-RPC stub on 127.0.0.1: every POST is answered `{"result":"ok"}` after `delay`, every
/// GET / HEAD (a ping) `200 pong` after `ping_delay`; each connection is served until the client
/// closes it, so pooled connections are reused, and `conns` counts the connections accepted.
/// Its own runtime, so it shares nothing with the relay's.
struct Stub {
    addr: std::net::SocketAddr,
    posts: Arc<AtomicU64>,
    pings: Arc<AtomicU64>,
    conns: Arc<AtomicU64>,
    /// every POST body, in arrival order (the bundle-shape test reads the JSON-RPC envelope)
    bodies: Arc<std::sync::Mutex<Vec<String>>>,
    _rt: tokio::runtime::Runtime,
}

impl Stub {
    fn start(delay: Duration) -> Stub {
        Self::start_with(delay, Duration::ZERO)
    }

    fn start_with(delay: Duration, ping_delay: Duration) -> Stub {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let addr = listener.local_addr().unwrap();
        let posts = Arc::new(AtomicU64::new(0));
        let pings = Arc::new(AtomicU64::new(0));
        let conns = Arc::new(AtomicU64::new(0));
        let bodies = Arc::new(std::sync::Mutex::new(Vec::new()));
        let (p, g, c, b) = (posts.clone(), pings.clone(), conns.clone(), bodies.clone());
        rt.spawn(async move {
            loop {
                let Ok((sock, _)) = listener.accept().await else { break };
                c.fetch_add(1, Ordering::Relaxed);
                tokio::spawn(serve(sock, delay, ping_delay, p.clone(), g.clone(), b.clone()));
            }
        });
        Stub { addr, posts, pings, conns, bodies, _rt: rt }
    }
}

async fn serve(mut sock: tokio::net::TcpStream, delay: Duration, ping_delay: Duration, posts: Arc<AtomicU64>, pings: Arc<AtomicU64>, bodies: Arc<std::sync::Mutex<Vec<String>>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let head_end = loop {
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
            let mut tmp = [0u8; 4096];
            match sock.read(&mut tmp).await {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
            }
        };
        let head = String::from_utf8_lossy(&buf[..head_end]).to_ascii_lowercase();
        let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        while buf.len() < head_end + len {
            let mut tmp = [0u8; 4096];
            match sock.read(&mut tmp).await {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
            }
        }
        let body_text = String::from_utf8_lossy(&buf[head_end..head_end + len]).to_string();
        buf.drain(..head_end + len);
        let method = head.split_whitespace().next().unwrap_or("").to_string();
        let resp = if method == "post" {
            posts.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut b) = bodies.lock() {
                b.push(body_text);
            }
            tokio::time::sleep(delay).await;
            let body = r#"{"jsonrpc":"2.0","id":1,"result":"ok"}"#;
            format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}", body.len())
        } else {
            pings.fetch_add(1, Ordering::Relaxed);
            tokio::time::sleep(ping_delay).await;
            // a HEAD answer carries the length and no body
            format!("HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: 4\r\n\r\n{}", if method == "head" { "" } else { "pong" })
        };
        if sock.write_all(resp.as_bytes()).await.is_err() {
            return;
        }
    }
}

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

/// A `SendBundle` lane posts the copy as Jito's one-transaction bundle — `sendBundle`,
/// `params: [[tx_b64], {"encoding": "base64"}]`, no `skipPreflight` — and a `SendTransaction`
/// lane posts `sendTransaction` with Helius's `skipPreflight: true, maxRetries: 0`; both read the
/// stub's `result` as accepted and stamp the copy like any other (step 3A part 3, 2026-09-30).
#[test]
fn bundle_lane_posts_send_bundle_shape() {
    use base64::Engine as _;
    let stub = Stub::start(Duration::ZERO);
    let dir = temp_dir("bundle");
    let clock = LiveClock::new();
    // the bundle lane and the sells' `jito_fra` lane are one relay: ONE bucket of 1 token/s
    // between them (2026-09-30 review: Jito's limit is per IP, not per lane)
    let bundle = LaneCfg { relay: "jito_fra/bundle".into(), wire: RpcWire::SendBundle, skip_preflight: false, rate_limit_tps: Some(1), ..http_lane("jito_fra/bundle", stub.addr, LANE_IN_FLIGHT) };
    let jito_tx = LaneCfg { skip_preflight: false, rate_limit_tps: Some(1), ..http_lane("jito_fra", stub.addr, LANE_IN_FLIGHT) };
    let plain = http_lane("helius_sender_fra", stub.addr, LANE_IN_FLIGHT);
    let s = LiveSender::spawn_dedicated(clock, vec![bundle, jito_tx, plain], &dir, "t").unwrap();
    let intent = fake_intent(5);
    assert_eq!(s.send(&intent, &copy("jito_fra/bundle", 1, 100), &[9, 8, 7]), SendOutcome::Sent);
    let first = outcomes(&s, &dir, 1, Duration::from_secs(5));
    assert!(first[0].accepted && first[0].relay == "jito_fra/bundle", "{first:?}");
    // a sell copy on `jito_fra` inside the same second: the relay's one token is spent — refused
    // as `rate_limited`, never posted; the Sender lane's own bucket is untouched
    assert_eq!(s.send(&intent, &copy("jito_fra", 3, 100), &[9, 8, 7]), SendOutcome::Sent);
    assert_eq!(s.send(&intent, &copy("helius_sender_fra", 2, 100), &[9, 8, 7]), SendOutcome::Sent);
    let lines = outcomes(&s, &dir, 3, Duration::from_secs(5));
    let by = |relay: &str| lines.iter().find(|l| l.relay == relay).unwrap_or_else(|| panic!("{relay}: {lines:?}"));
    assert!(by("jito_fra/bundle").accepted && by("helius_sender_fra").accepted, "{lines:?}");
    assert!(!by("jito_fra").accepted && by("jito_fra").error == "rate_limited" && by("jito_fra").wire_mono_ns == 0, "{:?}", by("jito_fra"));
    assert!(s.is_refused(&bs58::encode([3u8; 64]).into_string()));
    assert_eq!(s.stats("jito_fra").unwrap().rate_limited.load(Ordering::Relaxed), 1);
    assert!(lines.iter().all(|l| l.kind == OutcomeKind::Copy));
    wait_for(Duration::from_secs(2), "two bodies", || stub.bodies.lock().unwrap().len() == 2);
    assert_eq!(stub.posts.load(Ordering::Relaxed), 2, "the refused sell copy never reached the block engine");
    // the shared bucket refills: a second later the sells' lane sends
    std::thread::sleep(Duration::from_millis(1_100));
    assert_eq!(s.send(&intent, &copy("jito_fra", 4, 100), &[9, 8, 7]), SendOutcome::Sent);
    let lines4 = outcomes(&s, &dir, 4, Duration::from_secs(5));
    assert!(lines4.iter().any(|l| l.relay == "jito_fra" && l.accepted), "{lines4:?}");
    let bodies: Vec<serde_json::Value> = stub.bodies.lock().unwrap().iter().map(|b| serde_json::from_str(b).unwrap()).collect();
    let b64 = base64::engine::general_purpose::STANDARD.encode([9u8, 8, 7]);
    let bundle_body = bodies.iter().find(|b| b["method"] == "sendBundle").expect("a sendBundle body");
    assert_eq!(bundle_body["jsonrpc"], "2.0");
    assert_eq!(bundle_body["params"], serde_json::json!([[b64], {"encoding": "base64"}]));
    let tx_body = bodies.iter().find(|b| b["method"] == "sendTransaction").expect("a sendTransaction body");
    assert_eq!(tx_body["params"], serde_json::json!([b64, {"encoding": "base64", "skipPreflight": true, "maxRetries": 0}]));
    assert_eq!(s.stats("jito_fra/bundle").unwrap().accepted.load(Ordering::Relaxed), 1);
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The SWQoS-only lane's URL carries Sender's `?swqos_only=true` and a Sender key joins it with
/// `&` (VENDOR_FACTS 4.3); a plain endpoint gets `?api-key=` as before.
#[test]
fn swqos_lane_url_carries_query() {
    let key = crate::config::ApiKey::test_key("k123");
    let swqos = LaneCfg { endpoint: "http://fra-sender.helius-rpc.com/fast?swqos_only=true".into(), api_key: Some(key.clone()), ..http_lane("helius_sender_fra/swqos", "127.0.0.1:1".parse().unwrap(), 1) };
    let lane = super::http::HttpLane::new(&swqos);
    assert_eq!(lane.url(), "http://fra-sender.helius-rpc.com/fast?swqos_only=true&api-key=k123");
    let max = LaneCfg { endpoint: "http://fra-sender.helius-rpc.com/fast".into(), api_key: Some(key), ..http_lane("helius_sender_fra", "127.0.0.1:1".parse().unwrap(), 1) };
    assert_eq!(super::http::HttpLane::new(&max).url(), "http://fra-sender.helius-rpc.com/fast?api-key=k123");
    assert_eq!(super::http::HttpLane::new(&http_lane("x", "127.0.0.1:1".parse().unwrap(), 1)).url(), "http://127.0.0.1:1/", "no key, no query");
}

#[test]
fn bucket_drops_beyond_the_rate_and_refills() {
    let mut b = Bucket::new(Some(2), None).unwrap();
    assert!(b.take());
    assert!(b.take());
    assert!(!b.take(), "the third in the same instant is dropped");
    std::thread::sleep(Duration::from_millis(600));
    assert!(b.take(), "~1.2 tokens refilled at 2/s");
    assert!(Bucket::new(None, None).is_none(), "no limit, no bucket");
}

/// The fixed-minute budget (2026-10-02, DECISIONS 87; bloXroute's credits): `limit` copies in a
/// calendar minute whatever their spacing, the count reset at the minute boundary, and a
/// per-minute budget takes precedence over a per-second rate on the same relay.
#[test]
fn window_bucket_counts_per_calendar_minute_and_resets_at_the_boundary() {
    let mut b = Bucket::new(Some(5), Some(3)).unwrap();
    assert!(matches!(b, Bucket::Window { limit: 3, .. }), "per-minute wins over per-second");
    assert!(b.take_in_minute(100) && b.take_in_minute(100) && b.take_in_minute(100), "three in one minute, back to back");
    assert!(!b.take_in_minute(100), "the fourth in the same minute is dropped");
    assert!(b.take_in_minute(101), "the next minute starts a fresh count");
    assert!(b.take(), "the live clock's minute is some minute ≥ 101: a fresh count or the same one with room");
}

/// Relays of one `rate_limit_group` share ONE bucket: the second relay's first copy finds the
/// budget the first relay spent (bloXroute: credits per account across all its regions).
#[test]
fn a_rate_limit_group_shares_one_bucket_across_relays() {
    let stub = Stub::start(Duration::ZERO);
    let dir = temp_dir("group");
    let clock = LiveClock::new();
    let a = LaneCfg { rate_limit_group: Some("blxr".into()), rate_limit_per_minute: Some(1), ..http_lane("bloxroute_a", stub.addr, LANE_IN_FLIGHT) };
    let b = LaneCfg { rate_limit_group: Some("blxr".into()), rate_limit_per_minute: Some(1), ..http_lane("bloxroute_b", stub.addr, LANE_IN_FLIGHT) };
    let s = LiveSender::spawn_dedicated(clock, vec![a, b], &dir, "t").unwrap();
    let intent = fake_intent(7);
    assert_eq!(s.send(&intent, &copy("bloxroute_a", 1, 100), &[1]), SendOutcome::Sent);
    assert_eq!(s.send(&intent, &copy("bloxroute_b", 2, 100), &[2]), SendOutcome::Sent);
    let lines = outcomes(&s, &dir, 2, Duration::from_secs(5));
    let refused = lines.iter().filter(|l| l.error == "rate_limited").count();
    assert_eq!(refused, 1, "one of the two copies found the shared minute budget spent: {lines:?}");
    assert_eq!(s.stats("bloxroute_a").unwrap().rate_limited.load(Ordering::Relaxed) + s.stats("bloxroute_b").unwrap().rate_limited.load(Ordering::Relaxed), 1);
}

/// The hot-path contract: `send` never blocks and never touches the network — a lane whose
/// worker is gone reports `lane_dead`, a full queue reports `queue_full`, and both return
/// immediately.  The queue is the lane's tokio channel itself (one hand-off, 2026-09-30).
#[test]
fn send_is_non_blocking_and_names_its_failures() {
    let (tx, rx) = amp::channel::<SendJob>(1);
    let stats = Arc::new(LaneStats::default());
    let dir = temp_dir("nb");
    let log = OutcomeLog::open(&dir.join("relay_log_t.jsonl")).unwrap();
    let mut lanes = BTreeMap::new();
    lanes.insert("r".to_string(), Lane { tx, stats: stats.clone() });
    let shared = Arc::new(Shared { log, refused: Refused::new(), clock: LiveClock::new(), in_flight: AtomicU64::new(0) });
    let s = LiveSender { lanes, shared, dedicated: None };
    let intent = fake_intent(7);
    let c = copy("r", 1, 0);
    let t0 = Instant::now();
    assert_eq!(s.send(&intent, &c, &[1, 2, 3]), SendOutcome::Sent);
    assert_eq!(s.send(&intent, &c, &[1, 2, 3]), SendOutcome::Failed("queue_full".into()));
    assert!(t0.elapsed() < Duration::from_millis(50));
    assert_eq!(stats.queued.load(Ordering::Relaxed), 1);
    assert_eq!(stats.queue_full.load(Ordering::Relaxed), 1);
    drop(rx);
    assert_eq!(s.send(&intent, &c, &[1, 2, 3]), SendOutcome::Failed("lane_dead".into()));
    let other = CopyRecord { relay: "nope".into(), sig: [2u8; 64], ..c };
    assert!(matches!(s.send(&intent, &other, &[]), SendOutcome::Failed(m) if m.contains("no lane")));
    // every failed send is a refused copy: the verdict never waits for it
    assert!(s.is_refused(&bs58::encode([1u8; 64]).into_string()) && s.is_refused(&bs58::encode([2u8; 64]).into_string()));
    assert!(!s.is_refused(&bs58::encode([3u8; 64]).into_string()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two copies on one lane are on the wire together: with a stub that answers after 150 ms, both
/// replies are in well under the 300 ms a serial lane would need, the hot path's two `send`
/// calls return in microseconds, and every line's stamps are ordered `queued ≤ wire ≤ reply`
/// on both clocks with the copy's own stamps carried through (step 3A, 2026-09-30).
#[test]
fn two_copies_on_one_lane_overlap_and_stamps_are_ordered() {
    let delay = Duration::from_millis(150);
    let stub = Stub::start(delay);
    let dir = temp_dir("overlap");
    let clock = LiveClock::new();
    let s = LiveSender::spawn_dedicated(clock, vec![http_lane("r", stub.addr, LANE_IN_FLIGHT), http_lane("other", stub.addr, LANE_IN_FLIGHT)], &dir, "t").unwrap();
    let intent = fake_intent(7);
    let sent_mono = clock.mono_ns();
    let c1 = copy("r", 1, sent_mono);
    let c2 = copy("r", 2, sent_mono);
    let t0 = Instant::now();
    assert_eq!(s.send(&intent, &c1, b"abc"), SendOutcome::Sent);
    assert_eq!(s.send(&intent, &c2, b"abc"), SendOutcome::Sent);
    let handoff = t0.elapsed();
    assert!(handoff < Duration::from_millis(20), "the hot path waited {handoff:?}");
    let out = outcomes(&s, &dir, 2, Duration::from_secs(5));
    let total = t0.elapsed();
    assert!(total < delay * 2 - Duration::from_millis(20), "serial lanes would need ≥ {:?}; took {total:?}", delay * 2);
    assert_eq!(stub.posts.load(Ordering::Relaxed), 2);
    let mut wires = Vec::new();
    for o in &out {
        assert!(o.accepted && o.status == 200 && o.error.is_empty() && o.retries == 0, "{o:?}");
        assert!(o.queued_mono_ns <= o.wire_mono_ns && o.wire_mono_ns <= o.reply_mono_ns, "{o:?}");
        assert!(o.queued_unix_ns <= o.wire_unix_ns && o.wire_unix_ns <= o.reply_unix_ns, "{o:?}");
        assert!(o.rtt_us as u64 >= delay.as_micros() as u64 - 5_000, "the stub's delay is inside rtt: {o:?}");
        assert_eq!((o.trigger_recv_mono_ns, o.sent_mono_ns, o.intent_id, o.relay.as_str()), (10, sent_mono, 7, "r"));
        assert!(o.queued_mono_ns >= sent_mono, "queued after the hot path's hand-off stamp");
        assert_eq!(o.queue_wait_us as u64, (o.wire_mono_ns - o.queued_mono_ns) / 1_000);
        assert_eq!(o.rtt_us as u64, (o.reply_mono_ns - o.wire_mono_ns) / 1_000);
        wires.push(o.wire_mono_ns);
    }
    let apart = wires[0].abs_diff(wires[1]);
    assert!(apart < 50_000_000, "the two copies left {} ms apart", apart / 1_000_000);
    let sigs: std::collections::BTreeSet<String> = out.iter().map(|o| o.sig.clone()).collect();
    assert_eq!(sigs, [bs58::encode([1u8; 64]).into_string(), bs58::encode([2u8; 64]).into_string()].into_iter().collect());
    assert!(!s.is_refused(&bs58::encode([1u8; 64]).into_string()), "an accepted copy is not refused");
    let sum = s.summary();
    let r = sum.iter().find(|l| l.relay == "r").unwrap();
    assert_eq!((r.queued, r.accepted, r.rejected, r.transport_errors, r.in_flight_full), (2, 2, 0, 0, 0));
    assert!(r.mean_rtt_us >= 140_000.0 && r.mean_queue_wait_us < 50_000.0, "{r:?}");
    assert_eq!(sum.iter().find(|l| l.relay == "other").unwrap().queued, 0);
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The in-flight bound: with two copies on the wire (a stub that answers after 300 ms), a third
/// copy on the same lane is dropped at once and named (`in_flight_full`, wire stamp 0, refused),
/// never queued behind them; the first two still complete.
#[test]
fn in_flight_bound_drops_the_extra_copy_at_once() {
    let stub = Stub::start(Duration::from_millis(300));
    let dir = temp_dir("bound");
    let clock = LiveClock::new();
    let s = LiveSender::spawn_dedicated(clock, vec![http_lane("r", stub.addr, 2)], &dir, "t").unwrap();
    let intent = fake_intent(8);
    for b in 1..=3u8 {
        assert_eq!(s.send(&intent, &copy("r", b, 1), b"abc"), SendOutcome::Sent, "the queue took it; the bound is the worker's");
    }
    let out = outcomes(&s, &dir, 3, Duration::from_secs(5));
    let dropped: Vec<&RelayOutcome> = out.iter().filter(|o| o.error == "in_flight_full").collect();
    assert_eq!(dropped.len(), 1, "{out:?}");
    let d = dropped[0];
    assert!(!d.accepted && d.status == 0 && d.wire_mono_ns == 0 && d.wire_unix_ns == 0 && d.rtt_us == 0, "{d:?}");
    assert!(d.reply_mono_ns - d.queued_mono_ns < 100_000_000, "refused at once, not after the others: {d:?}");
    assert_eq!(d.sig, bs58::encode([3u8; 64]).into_string(), "the third copy is the one dropped");
    assert!(s.is_refused(&d.sig));
    assert_eq!(out.iter().filter(|o| o.accepted).count(), 2);
    assert_eq!(stub.posts.load(Ordering::Relaxed), 2);
    let r = s.summary().into_iter().find(|l| l.relay == "r").unwrap();
    assert_eq!((r.queued, r.accepted, r.in_flight_full, r.transport_errors), (3, 2, 1, 0));
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A relay that refuses (a JSON-RPC error) is `rejected`, not a transport error, and the copy is
/// refused; a lane whose endpoint answers nothing (a closed port) is a transport error — both
/// leave a line with the three stamps.
#[test]
fn rejected_and_transport_failures_are_told_apart() {
    // a stub that answers a JSON-RPC error
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let addr = listener.local_addr().unwrap();
    rt.spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        while let Ok((mut sock, _)) = listener.accept().await {
            let mut tmp = [0u8; 8192];
            let _ = sock.read(&mut tmp).await;
            let body = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"Transaction simulation failed"}}"#;
            let _ = sock.write_all(format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes()).await;
        }
    });
    // a port nobody listens on
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let dir = temp_dir("kinds");
    let s = LiveSender::spawn_dedicated(LiveClock::new(), vec![http_lane("rej", addr, 8), http_lane("dead", closed, 8)], &dir, "t").unwrap();
    let intent = fake_intent(9);
    assert_eq!(s.send(&intent, &copy("rej", 1, 1), b"abc"), SendOutcome::Sent);
    assert_eq!(s.send(&intent, &copy("dead", 2, 1), b"abc"), SendOutcome::Sent);
    let out = outcomes(&s, &dir, 2, Duration::from_secs(10));
    let rej = out.iter().find(|o| o.relay == "rej").unwrap();
    assert!(!rej.accepted && rej.status == 200 && rej.error.starts_with("rpc: Transaction simulation failed"), "{rej:?}");
    let dead = out.iter().find(|o| o.relay == "dead").unwrap();
    assert!(!dead.accepted && dead.status == 0 && dead.error.starts_with("transport:"), "{dead:?}");
    for o in &out {
        assert!(o.queued_mono_ns <= o.wire_mono_ns && o.wire_mono_ns <= o.reply_mono_ns, "{o:?}");
        assert!(s.is_refused(&o.sig));
    }
    let sum = s.summary();
    assert_eq!(sum.iter().find(|l| l.relay == "rej").unwrap().rejected, 1);
    assert_eq!(sum.iter().find(|l| l.relay == "dead").unwrap().transport_errors, 1);
    drop(s);
    drop(rt);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- warm lanes (2026-09-30, `warm.rs`) ----

/// A Sender-shaped lane pings at start and again after every idle gap, with no job at all;
/// every ping rides the ONE pooled connection (the pool never drops it), is a `kind: "ping"`
/// line with its round trip, and is counted; a copy sent right after a ping finds that same
/// connection open — no handshake.  An old log line without `kind` still parses as a copy.
#[test]
fn sender_lane_pings_at_start_and_after_idle_on_one_connection() {
    let stub = Stub::start(Duration::ZERO);
    let dir = temp_dir("ping");
    let clock = LiveClock::new();
    let t0 = Instant::now();
    let s = LiveSender::spawn_dedicated(clock, vec![warm_lane("r", stub.addr, Duration::from_millis(50))], &dir, "t").unwrap();
    let stats = s.stats("r").unwrap();
    wait_for(Duration::from_secs(3), "four pings", || stats.pings.load(Ordering::Relaxed) >= 4);
    assert!(t0.elapsed() >= Duration::from_millis(120), "the start ping and three 50 ms idle gaps: {:?}", t0.elapsed());
    assert_eq!(stub.posts.load(Ordering::Relaxed), 0, "no job was sent");
    assert_eq!(stub.conns.load(Ordering::Relaxed), 1, "every ping rode the one pooled connection");
    // send a copy right after a ping completes: it rides the warm connection
    let n = stats.pings.load(Ordering::Relaxed);
    wait_for(Duration::from_secs(1), "the next ping", || stats.pings.load(Ordering::Relaxed) > n);
    let intent = fake_intent(11);
    assert_eq!(s.send(&intent, &copy("r", 1, 1), b"abc"), SendOutcome::Sent);
    wait_for(Duration::from_secs(3), "the copy's line", || lines_now(&dir).iter().any(|o| o.kind == OutcomeKind::Copy));
    let out = lines_now(&dir);
    let c = out.iter().find(|o| o.kind == OutcomeKind::Copy).unwrap();
    assert!(c.accepted && c.status == 200 && c.intent_id == 11, "{c:?}");
    assert_eq!(stub.conns.load(Ordering::Relaxed), 1, "the copy found the warm connection: no second connection, no handshake");
    let pings: Vec<&RelayOutcome> = out.iter().filter(|o| o.kind == OutcomeKind::Ping).collect();
    assert!(pings.len() >= 4, "{}", pings.len());
    for p in &pings {
        assert!(p.accepted && p.status == 200 && p.error.is_empty() && p.intent_id == 0 && p.sig.is_empty() && p.retries == 0, "{p:?}");
        assert!(p.queued_mono_ns <= p.wire_mono_ns && p.wire_mono_ns <= p.reply_mono_ns, "{p:?}");
        assert!(p.rtt_us < 1_000_000 && p.queue_wait_us < 100_000, "{p:?}");
        assert_eq!(p.rtt_us as u64, (p.reply_mono_ns - p.wire_mono_ns) / 1_000);
    }
    let sum = s.summary().into_iter().find(|l| l.relay == "r").unwrap();
    assert!(sum.pings >= 4 && sum.ping_failures == 0, "{sum:?}");
    assert!(sum.mean_ping_rtt_us > 0.0 && sum.mean_ping_rtt_us < 1_000_000.0, "{sum:?}");
    assert_eq!((sum.queued, sum.accepted, stats.timed.load(Ordering::Relaxed)), (1, 1, 1), "the ping is not a copy: the copy counters see one copy");
    assert!(sum.mean_rtt_us > 0.0 && !s.is_refused(&c.sig));
    let old: RelayOutcome = serde_json::from_str(r#"{"intent_id":1,"relay":"r","sig":"x","accepted":true,"status":200,"error":"","retries":0,"queue_wait_us":1,"rtt_us":2,"trigger_recv_mono_ns":0,"sent_mono_ns":0,"queued_mono_ns":0,"wire_mono_ns":0,"reply_mono_ns":0,"queued_unix_ns":0,"wire_unix_ns":0,"reply_unix_ns":0}"#).unwrap();
    assert_eq!(old.kind, OutcomeKind::Copy, "a line from before the field is a copy");
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A ping in flight never delays a job: with the stub holding every ping for 200 ms, a copy
/// queued while the start ping is out is on the wire and answered long before that ping returns.
/// Pings do not pile up either: one at a time, the timer firings during it skipped and counted.
#[test]
fn a_ping_never_delays_a_job_and_pings_do_not_pile_up() {
    let stub = Stub::start_with(Duration::ZERO, Duration::from_millis(200));
    let dir = temp_dir("pingslow");
    let clock = LiveClock::new();
    let s = LiveSender::spawn_dedicated(clock, vec![warm_lane("r", stub.addr, Duration::from_millis(20))], &dir, "t").unwrap();
    let stats = s.stats("r").unwrap();
    wait_for(Duration::from_secs(2), "the start ping reached the stub", || stub.pings.load(Ordering::Relaxed) >= 1);
    // the ping is out for 200 ms now
    let intent = fake_intent(12);
    let t1 = Instant::now();
    assert_eq!(s.send(&intent, &copy("r", 1, 1), b"abc"), SendOutcome::Sent);
    wait_for(Duration::from_secs(2), "the copy's line", || lines_now(&dir).iter().any(|o| o.kind == OutcomeKind::Copy));
    let took = t1.elapsed();
    assert!(took < Duration::from_millis(120), "the copy waited for the ping: {took:?}");
    assert_eq!(stats.pings.load(Ordering::Relaxed), 0, "no ping has finished yet");
    let c = lines_now(&dir).into_iter().find(|o| o.kind == OutcomeKind::Copy).unwrap();
    assert!(c.accepted && c.queue_wait_us < 50_000, "{c:?}");
    std::thread::sleep(Duration::from_millis(300).saturating_sub(t1.elapsed()));
    // 300 ms after the start: the first ping (0–200 ms) and at most one more are all the stub saw
    assert!(stub.pings.load(Ordering::Relaxed) <= 2, "pings piled up: {}", stub.pings.load(Ordering::Relaxed));
    assert!(stats.ping_skipped.load(Ordering::Relaxed) >= 3, "the 20 ms timer fired during the 200 ms ping and was skipped: {}", stats.ping_skipped.load(Ordering::Relaxed));
    assert!(stats.pings.load(Ordering::Relaxed) >= 1);
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A busy lane does not ping: jobs 20 ms apart under a 60 ms idle gap keep the timer from firing;
/// once the jobs stop, the pings resume.
#[test]
fn a_busy_lane_does_not_ping() {
    let stub = Stub::start(Duration::ZERO);
    let dir = temp_dir("busy");
    let clock = LiveClock::new();
    let s = LiveSender::spawn_dedicated(clock, vec![warm_lane("r", stub.addr, Duration::from_millis(60))], &dir, "t").unwrap();
    let stats = s.stats("r").unwrap();
    wait_for(Duration::from_secs(2), "the start ping", || stats.pings.load(Ordering::Relaxed) >= 1);
    let intent = fake_intent(13);
    for b in 1..=8u8 {
        assert_eq!(s.send(&intent, &copy("r", b, 1), b"abc"), SendOutcome::Sent);
        std::thread::sleep(Duration::from_millis(20));
    }
    let during = stub.pings.load(Ordering::Relaxed);
    assert!(during <= 2, "a busy lane pinged {during} times (the start ping, and at most one more on a slow machine)");
    wait_for(Duration::from_secs(2), "the eight copies", || stub.posts.load(Ordering::Relaxed) >= 8);
    std::thread::sleep(Duration::from_millis(220));
    let after = stub.pings.load(Ordering::Relaxed);
    assert!(after >= during + 2, "the pings resumed once the lane was idle: {during} → {after}");
    assert_eq!(s.summary().into_iter().find(|l| l.relay == "r").unwrap().accepted, 8);
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The QUIC lane's warm action: a connect attempt only when the lane has no connection and the
/// gate is open — here the connect fails at once (no UUID), the failure is reported with its
/// wire stamp, no `reconnects` is counted, and the gate it shut makes the next warm action a
/// no-op (`None`) instead of a second attempt.  The client config carries the transport timers.
#[test]
fn quic_warm_connects_only_without_a_connection_and_respects_the_gate() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let cfg = LaneCfg { relay: "node1".into(), endpoint: "127.0.0.1:1".into(), protocol: Protocol::Quic, wire: RpcWire::SendTransaction, rate_limit_tps: Some(2), rate_limit_group: None, rate_limit_per_minute: None, api_key: None, skip_preflight: false, cert_pin_sha256: None, in_flight: 8, warm: WarmCfg::none() };
        let lane = QuicLane::new(&cfg);
        assert!(lane.client_config().is_ok(), "keep-alive 2 s under a 30 s idle timeout builds");
        let stats = LaneStats::default();
        let clock = LiveClock::new();
        let t0 = Instant::now();
        let a = lane.warm(&stats, &clock).await.expect("no connection: a connect is attempted");
        assert!(!a.accepted && a.error.contains("NODE1_API_KEY") && a.wire.is_some() && a.retries == 0, "{a:?}");
        assert_eq!(stats.reconnects.load(Ordering::Relaxed), 0);
        assert!(lane.warm(&stats, &clock).await.is_none(), "the gate is shut for 1 s: nothing touches the network");
        assert!(t0.elapsed() < Duration::from_millis(100), "nothing slept");
        // the pinned form builds too
        let pinned = LaneCfg { cert_pin_sha256: Some("print".into()), ..cfg };
        assert!(QuicLane::new(&pinned).client_config().is_ok());
    });
}

// ---- the QUIC retry rule, on fakes ----

fn stamp(n: u64) -> Option<Stamp> {
    Some(Stamp { unix_ns: n, mono_ns: n })
}

/// The one re-send: the first send finds the connection closed → that connection is discarded,
/// a fresh one is made, the same bytes go once more, and the reply counts.  Two connects, two
/// sends, `retries == 1`, the wire stamp is the send that was answered.
#[test]
fn quic_send_retries_once_on_a_closed_connection() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let connects = &Cell::new(0u32);
        let sends = &Cell::new(0u32);
        let discards = &RefCell::new(Vec::<u32>::new());
        let retries = AtomicU64::new(0);
        let a = send_with_one_retry(
            move || {
                connects.set(connects.get() + 1);
                let id = connects.get();
                async move { Ok::<u32, String>(id) }
            },
            move |conn: u32| {
                sends.set(sends.get() + 1);
                let n = sends.get();
                async move {
                    if n == 1 {
                        OnWire { reply: Err(QuicErr::Closed("node1: connection lost: closed".into())), wire: stamp(100) }
                    } else {
                        OnWire { reply: Ok((200u16, Vec::new())), wire: stamp(200 + conn as u64) }
                    }
                }
            },
            move |conn: u32| {
                discards.borrow_mut().push(conn);
                async {}
            },
            &retries,
        )
        .await;
        assert!(a.accepted && a.status == 200 && a.error.is_empty(), "{a:?}");
        assert_eq!((a.retries, connects.get(), sends.get()), (1, 2, 2));
        assert_eq!(*discards.borrow(), vec![1], "the closed connection is forgotten, the fresh one kept");
        assert_eq!(a.wire, stamp(202), "the wire stamp is the send that got the reply");
        assert_eq!(retries.load(Ordering::Relaxed), 1);
    });
}

/// Bounded: a connection closed twice in a row is not tried a third time; a failed reconnect
/// ends the attempt at once with no sleep; an error that is not a closed connection (a reply
/// timeout) is never retried; a status other than 200 is a rejection, not a retry.
#[test]
fn quic_retry_is_bounded_and_only_for_a_closed_connection() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let retries = AtomicU64::new(0);
        // closed twice → refused after exactly two sends
        let sends = &Cell::new(0u32);
        let a = send_with_one_retry(
            move || async move { Ok::<u32, String>(1) },
            move |_c: u32| {
                sends.set(sends.get() + 1);
                async { OnWire { reply: Err(QuicErr::Closed("lost".into())), wire: stamp(1) } }
            },
            move |_c: u32| async {},
            &retries,
        )
        .await;
        assert!(!a.accepted && a.status == 0 && a.error == "lost" && a.retries == 1, "{a:?}");
        assert_eq!(sends.get(), 2);
        // the reconnect fails → the copy fails at once, no third action, no wait
        let t0 = Instant::now();
        let connects = &Cell::new(0u32);
        let a = send_with_one_retry(
            move || {
                connects.set(connects.get() + 1);
                let n = connects.get();
                async move { if n == 1 { Ok::<u32, String>(1) } else { Err("node1: reconnect backoff, 900 ms left".to_string()) } }
            },
            move |_c: u32| async { OnWire { reply: Err(QuicErr::Closed("lost".into())), wire: stamp(1) } },
            move |_c: u32| async {},
            &retries,
        )
        .await;
        assert!(!a.accepted && a.error.starts_with("node1: reconnect backoff") && a.retries == 1, "{a:?}");
        assert_eq!(connects.get(), 2);
        assert!(t0.elapsed() < Duration::from_millis(50), "nothing slept");
        // a first connect that fails: refused with no send at all
        let a = send_with_one_retry(move || async { Err::<u32, String>("node1: handshake timeout".into()) }, move |_c: u32| async { OnWire { reply: Ok((200u16, Vec::new())), wire: stamp(1) } }, move |_c: u32| async {}, &retries).await;
        assert!(!a.accepted && a.error == "node1: handshake timeout" && a.retries == 0 && a.wire.is_none(), "{a:?}");
        // not a closed connection: one send, discarded, not retried
        let sends = &Cell::new(0u32);
        let discards = &Cell::new(0u32);
        let a = send_with_one_retry(
            move || async move { Ok::<u32, String>(1) },
            move |_c: u32| {
                sends.set(sends.get() + 1);
                async { OnWire { reply: Err(QuicErr::Other("node1: reply timeout".into())), wire: stamp(5) } }
            },
            move |_c: u32| {
                discards.set(discards.get() + 1);
                async {}
            },
            &retries,
        )
        .await;
        assert!(!a.accepted && a.error == "node1: reply timeout" && a.retries == 0 && a.wire == stamp(5), "{a:?}");
        assert_eq!((sends.get(), discards.get()), (1, 1));
        // a status the relay chose (429) is a rejection with the body, never a retry
        let a = send_with_one_retry(move || async move { Ok::<u32, String>(1) }, move |_c: u32| async { OnWire { reply: Ok((429u16, b"quota".to_vec())), wire: stamp(9) } }, move |_c: u32| async {}, &retries).await;
        assert!(!a.accepted && a.status == 429 && a.error == "node1 429: quota" && a.retries == 0, "{a:?}");
        assert_eq!(retries.load(Ordering::Relaxed), 2, "the two closed-connection cases above");
    });
}

/// The gate: shut for 1 s after a failed connect, doubling to 30 s, open again after a success.
/// No sleeping anywhere — a copy reads the gate and fails at once while it is shut.
#[test]
fn conn_gate_backs_off_without_sleeping() {
    let mut g = ConnGate::new();
    let t0 = Instant::now();
    assert!(g.open_at(t0).is_ok());
    g.failed(t0);
    assert_eq!(g.open_at(t0 + Duration::from_millis(500)), Err(Duration::from_millis(500)));
    assert!(g.open_at(t0 + Duration::from_secs(1)).is_ok());
    g.failed(t0 + Duration::from_secs(1));
    assert_eq!(g.open_at(t0 + Duration::from_secs(1)), Err(Duration::from_secs(2)), "the second wait is 2 s");
    let mut t = t0 + Duration::from_secs(3);
    let mut waits = Vec::new();
    for _ in 0..6 {
        assert!(g.open_at(t).is_ok());
        g.failed(t);
        let w = g.open_at(t).unwrap_err();
        waits.push(w.as_secs());
        t += w;
    }
    assert_eq!(waits, vec![4, 8, 16, 30, 30, 30], "doubling, capped at 30 s");
    g.succeeded();
    assert!(g.open_at(t).is_ok());
    g.failed(t);
    assert_eq!(g.open_at(t), Err(ConnGate::FIRST), "a success resets the schedule");
}

/// N warm connections (2026-10-02, DECISIONS 88): a lane configured for two connections opens
/// two at the start tick (two pings in flight at once, one per HTTP/1.1 connection), every later
/// tick refreshes both — never a third — and two copies sent back to back (the stub holds each
/// POST 150 ms, so they are on the wire together) both ride warm connections: no connection is
/// opened inside a send.
#[test]
fn a_lane_warms_two_connections_and_concurrent_copies_find_them() {
    let stub = Stub::start(Duration::from_millis(150));
    let dir = temp_dir("warm2");
    let clock = LiveClock::new();
    let s = LiveSender::spawn_dedicated(clock, vec![warm_lane_n("r", stub.addr, Duration::from_millis(300), 2)], &dir, "t").unwrap();
    let stats = s.stats("r").unwrap();
    wait_for(Duration::from_secs(3), "the start tick's two pings", || stats.pings.load(Ordering::Relaxed) >= 2);
    assert_eq!(stub.conns.load(Ordering::Relaxed), 2, "two pings in flight at once = two pooled connections");
    wait_for(Duration::from_secs(3), "the second tick's two pings", || stats.pings.load(Ordering::Relaxed) >= 4);
    assert_eq!(stub.conns.load(Ordering::Relaxed), 2, "a later tick refreshes the same two connections");
    assert_eq!(stats.ping_skipped.load(Ordering::Relaxed), 0);
    // right after a tick completed: the next is 300 ms away, the copies take 150 ms
    let intent = fake_intent(21);
    assert_eq!(s.send(&intent, &copy("r", 1, 1), b"abc"), SendOutcome::Sent);
    assert_eq!(s.send(&intent, &copy("r", 2, 1), b"abc"), SendOutcome::Sent);
    wait_for(Duration::from_secs(3), "both copies answered", || lines_now(&dir).iter().filter(|o| o.kind == OutcomeKind::Copy).count() == 2);
    let out = lines_now(&dir);
    let copies: Vec<&RelayOutcome> = out.iter().filter(|o| o.kind == OutcomeKind::Copy).collect();
    assert!(copies.iter().all(|c| c.accepted && c.status == 200), "{copies:?}");
    assert_eq!(stub.conns.load(Ordering::Relaxed), 2, "both copies found a warm connection: none was opened inside a send");
    let apart = copies[0].wire_mono_ns.abs_diff(copies[1].wire_mono_ns);
    assert!(apart < 50_000_000, "the copies left {} ms apart: the second waited for the first", apart / 1_000_000);
    assert_eq!(stub.posts.load(Ordering::Relaxed), 2);
    let sum = s.summary().into_iter().find(|l| l.relay == "r").unwrap();
    assert!(sum.pings >= 4 && sum.ping_failures == 0 && sum.accepted == 2, "{sum:?}");
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The relay runtime with two worker threads (`landing.relay_threads`, 2026-10-02, DECISIONS 88)
/// keeps the one-thread contract: a non-blocking hand-off, copies of one lane overlapping on the
/// wire, every outcome logged with ordered stamps, the counters, and the drain at drop.
#[test]
fn a_two_thread_relay_runtime_keeps_the_contract() {
    let delay = Duration::from_millis(150);
    let stub = Stub::start(delay);
    let dir = temp_dir("threads");
    let clock = LiveClock::new();
    let s = LiveSender::spawn_dedicated_threads(2, clock, vec![http_lane("r", stub.addr, LANE_IN_FLIGHT), warm_lane("w", stub.addr, Duration::from_millis(50))], &dir, "t").unwrap();
    let intent = fake_intent(31);
    let t0 = Instant::now();
    for b in 1..=3u8 {
        assert_eq!(s.send(&intent, &copy("r", b, 1), b"abc"), SendOutcome::Sent);
    }
    assert!(t0.elapsed() < Duration::from_millis(20), "the hot path waited {:?}", t0.elapsed());
    wait_for(Duration::from_secs(3), "three copies answered", || lines_now(&dir).iter().filter(|o| o.kind == OutcomeKind::Copy).count() == 3);
    let total = t0.elapsed();
    assert!(total < delay * 2, "serial copies would need ≥ {:?}; took {total:?}", delay * 3);
    let out = lines_now(&dir);
    for o in out.iter().filter(|o| o.kind == OutcomeKind::Copy) {
        assert!(o.accepted && o.status == 200 && o.relay == "r" && o.intent_id == 31, "{o:?}");
        assert!(o.queued_mono_ns <= o.wire_mono_ns && o.wire_mono_ns <= o.reply_mono_ns, "{o:?}");
        assert!(o.rtt_us as u64 >= delay.as_micros() as u64 - 5_000, "{o:?}");
    }
    wait_for(Duration::from_secs(2), "the warm lane pinged", || s.stats("w").unwrap().pings.load(Ordering::Relaxed) >= 2);
    let sum = s.summary();
    let r = sum.iter().find(|l| l.relay == "r").unwrap();
    assert_eq!((r.queued, r.accepted, r.rejected, r.transport_errors), (3, 3, 0, 0), "{r:?}");
    assert!(sum.iter().find(|l| l.relay == "w").unwrap().ping_failures == 0);
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}
