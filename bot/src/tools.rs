//! The two measurement commands of the shred tier (2026-10-03, DECISIONS 91): `shred-probe`
//! (the raw feed on its own, checked against `getBlock`) and `feed-lead` (which feed shows a
//! transaction first).  Neither reads a follow list, decides, or sends.
//!
//! Since 2026-10-04 also the machine side of `probe-lanes`, the stale-nonce lane probe (`live`
//! builds only; the probe itself is `hft_bot::relay::probe`).
//!
//! And, since the 2026-10-03 review (E-09, J2, HI-8), `check-config`'s lines about the state of
//! THIS machine — the leader map's age, the hot core's isolation, its SMT sibling and its lock —
//! with the two small helpers the start-up path shares with them.

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hft_bot::config::{load_api_key, Config};
use hft_bot::list::{ListHandle, ListSnapshot};
use hft_bot::streams::lead::{LeadMatcher, DEFAULT_CAP};
use hft_bot::streams::merge::TryNextSource;
use hft_bot::streams::rpc::{CreditMeter, RpcClient, RpcError, RpcMethod};
use hft_bot::streams::shred::assemble::{DeshredCfg, Verify};
use hft_bot::streams::shred::encode::Layout;
use hft_bot::streams::shred::leaders::{refresh_once, spawn_refresher, LeaderSchedule, LeaderWindow, RefreshArgs};
use hft_bot::streams::shred::probe::{bench, block_signatures, compare_block, selftest_shreds, BlockCheck, Capture, CaptureReader, Captured, Probe};
use hft_bot::streams::shred::source::{open_socket, sys, FilterCounts, LiveShredSource, ShredReport, ShredSourceCfg};
use hft_bot::streams::ws::{Feed, LiveWsSource, TryNext, WsSourceCfg};
use hft_bot::streams::LiveClock;
use hft_bot::types::StreamId;
use solana_pubkey::Pubkey;
use solana_signer::Signer;

pub struct ProbeArgs {
    pub config: PathBuf,
    pub bind: Option<String>,
    pub seconds: u64,
    pub replay: Option<PathBuf>,
    pub capture: Option<PathBuf>,
    pub capture_mb: u64,
    pub no_verify: bool,
    pub check_blocks: usize,
    pub selftest: bool,
    pub bench: bool,
    pub layout: String,
    pub json: Option<PathBuf>,
    pub dump_sigs: Option<PathBuf>,
}

fn layout_of(name: &str) -> Result<Layout, String> {
    match name {
        "agave43" => Ok(Layout::Agave43),
        "agave44" => Ok(Layout::Agave44),
        "firedancer" => Ok(Layout::Firedancer),
        other => Err(format!("--layout {other}: use agave43, agave44 or firedancer")),
    }
}

fn program_of(name: &str) -> Result<Pubkey, String> {
    match name {
        "pump" => Ok(hft_bot::wire::PUMP),
        "pamm" => Ok(hft_bot::wire::PAMM),
        other => other.parse::<Pubkey>().map_err(|_| format!("--program {other}: use pump, pamm or an address")),
    }
}

/// The report as JSON: the source's counters plus what the probe adds.
fn probe_report(p: &Probe, extra: serde_json::Value) -> serde_json::Value {
    let mut rep = ShredReport::default();
    rep.fill(p.stats(), &FilterCounts::default());
    let mut v = serde_json::to_value(&rep).unwrap_or_default();
    if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        for k in ["listed", "forwarded", "no_program", "bad_tx_signature", "creator_launches", "channel_drops"] {
            o.remove(k); // the probe has no follow list
        }
        o.insert("slots_seen".into(), p.slots.len().into());
        o.insert("slots_read_whole".into(), p.complete_slots().len().into());
        // how many of the transactions read came out with their index in the block
        let indexed: usize = p.slots.values().map(|s| s.sigs.iter().filter(|x| x.0.is_some()).count()).sum();
        o.insert("txs_with_block_index".into(), indexed.into());
        o.insert("unsigned_txs".into(), p.unsigned.into());
        for (k, val) in e {
            o.insert(k.clone(), val.clone());
        }
    }
    v
}

pub fn shred_probe(a: ProbeArgs) -> Result<ExitCode, String> {
    let layout = layout_of(&a.layout)?;
    if a.bench {
        // the deshredder alone: 8 slots of 1,500 transactions, with and without the checks
        for verify in [Verify::Leader, Verify::Off] {
            let r = bench(layout, 8, 1_500, verify);
            println!("{}", serde_json::to_string(&r).unwrap_or_default());
            if !r.all_complete {
                return Err("bench: a slot was not read whole".into());
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cfg = Config::load(&a.config).map_err(|e| e.to_string())?;
    let sc = &cfg.streams.shreds;
    let verify = if a.no_verify || !sc.verifies_leader().map_err(|e| e.to_string())? { Verify::Off } else { Verify::Leader };
    let dcfg = DeshredCfg { verify, max_slots: sc.max_slots.max(64), shred_version: if a.selftest || a.replay.is_some() { 0 } else { sc.shred_version }, recover_after_ns: sc.recover_after_us.saturating_mul(1_000) };
    let mut probe = Probe::new(dcfg);
    let clock = LiveClock::new();
    let meter = Arc::new(CreditMeter::new());
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let mut extra = serde_json::json!({ "verify": if verify == Verify::Leader { "leader" } else { "off" } });
    let mut selftest: Option<Vec<(u64, Vec<[u8; 64]>)>> = None;
    let live = a.replay.is_none();

    if let Some(path) = a.replay.as_ref() {
        let mut r = CaptureReader::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut window = LeaderWindow::default();
        let (mut datagrams, mut windows) = (0u64, 0u64);
        while let Some(rec) = r.next_record().map_err(|e| format!("{}: {e}", path.display()))? {
            match rec {
                Captured::Leaders(w) => {
                    window = w;
                    windows += 1;
                }
                Captured::Datagram { mono_ns, packet } => {
                    datagrams += 1;
                    probe.push(&packet, mono_ns, &|slot| window.leader_of(slot));
                }
            }
        }
        probe.poll(u64::MAX);
        extra["replayed"] = serde_json::json!({ "file": path.display().to_string(), "datagrams": datagrams, "leader_windows": windows });
    } else {
        let bind: SocketAddr = a.bind.clone().unwrap_or_else(|| sc.bind.clone()).parse().map_err(|_| "--bind must be IP:PORT".to_string())?;
        let (sock, granted) = open_socket(bind, sc.rcvbuf_bytes, false).map_err(|e| format!("bind {bind}: {e}"))?;
        let local = sock.local_addr().map_err(|e| e.to_string())?;
        eprintln!("listening on udp://{local} for {} s — receive buffer {granted} bytes granted of {} asked, verify {}", a.seconds, sc.rcvbuf_bytes, if verify == Verify::Leader { "leader" } else { "off" });
        let leaders = Arc::new(LeaderSchedule::new());
        if a.selftest {
            // 8 slots of 600 transactions, signed by a made-up leader, sent over the loopback
            let (leader, made) = selftest_shreds(layout, 1_000, 8, 600, 1);
            leaders.set(LeaderWindow { start_slot: 1_000, leaders: vec![leader.pubkey().to_bytes(); 8] });
            let target = if local.ip().is_unspecified() { SocketAddr::new(Ipv4Addr::LOCALHOST.into(), local.port()) } else { local };
            let shreds: Vec<Vec<u8>> = made.iter().flat_map(|m| m.1.clone()).collect();
            eprintln!("self-test: {} shreds of 8 slots ({:?} layout) → {target}", shreds.len(), layout);
            selftest = Some(made.into_iter().map(|m| (m.0, m.2)).collect());
            std::thread::spawn(move || {
                let Ok(s) = UdpSocket::bind("0.0.0.0:0") else { return };
                std::thread::sleep(Duration::from_millis(200));
                for (i, d) in shreds.iter().enumerate() {
                    let _ = s.send_to(d, target);
                    // an erasure set at a time, a little apart: about 30,000 datagrams a second
                    if i % 64 == 63 {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                }
            });
        } else if verify == Verify::Leader {
            let key = load_api_key()?;
            let client = RpcClient::new(&cfg.streams.backfill.url, key.clone(), None).map_err(|e| e.to_string())?;
            let (start, n) = rt.block_on(refresh_once(&client, &meter, &clock, &leaders)).map_err(|e| format!("the leader window could not be loaded: {e} (use --no-verify only on a link nobody else can send to)"))?;
            eprintln!("leaders of slots {start}..{} loaded", start + n as u64);
            spawn_refresher(rt.handle(), RefreshArgs { url: cfg.streams.backfill.url.clone(), key, meter: meter.clone(), clock, sched: leaders.clone(), stop: stop.clone(), every: Duration::from_secs(sc.leader_refresh_s) });
        }
        let mut capture = match a.capture.as_ref() {
            Some(path) => Some(Capture::create(path, a.capture_mb.saturating_mul(1 << 20)).map_err(|e| format!("{}: {e}", path.display()))?),
            None => None,
        };
        let mut rx = sys::Receiver::new(64, 1_500);
        let deadline = Instant::now() + Duration::from_secs(a.seconds);
        let mut last_print = Instant::now();
        let mut last = (0u64, 0u64, 0u64);
        let (mut bytes, mut window_seen) = (0u64, u64::MAX);
        while Instant::now() < deadline {
            let n = rx.recv(&sock).map_err(|e| format!("socket: {e}"))?;
            let mono = clock.mono_ns();
            let window = leaders.snapshot();
            if let Some(c) = capture.as_mut() {
                let updates = leaders.updates.load(Ordering::Relaxed);
                if updates != window_seen {
                    window_seen = updates;
                    c.leaders(mono, &window).map_err(|e| format!("capture: {e}"))?;
                }
            }
            for i in 0..n {
                let (pkt, _) = rx.packet(i);
                bytes += pkt.len() as u64;
                if let Some(c) = capture.as_mut() {
                    c.datagram(mono, pkt).map_err(|e| format!("capture: {e}"))?;
                }
                probe.push(pkt, mono, &|slot| window.leader_of(slot));
            }
            if n == 0 {
                probe.poll(mono);
            }
            if last_print.elapsed() >= Duration::from_secs(1) {
                last_print = Instant::now();
                let s = probe.stats();
                eprintln!(
                    "shreds {}/s (data {} code {} dup {}) · sets verified {} recovered {} · txs {}/s · slots {} whole {} · slot {} · refused: bad {} no_leader {} sig {} root {} · parse bad {} truncated {} · kernel drops {}",
                    s.packets - last.0,
                    s.data_shreds,
                    s.code_shreds,
                    s.duplicates,
                    s.sets_verified,
                    s.sets_recovered,
                    s.parse.txs - last.1,
                    s.slots,
                    s.slots_complete,
                    s.max_slot,
                    s.bad_total(),
                    s.no_leader,
                    s.sig_fail,
                    s.root_mismatch,
                    s.parse.bad,
                    s.parse.truncated,
                    sys::socket_drops(&sock)
                );
                last = (s.packets, s.parse.txs, s.slots_complete);
                if selftest.as_ref().is_some_and(|exp| exp.iter().all(|(slot, _)| probe.slots.get(slot).is_some_and(|x| x.complete))) {
                    break;
                }
            }
        }
        probe.poll(clock.mono_ns());
        extra["bytes"] = bytes.into();
        extra["rcvbuf_bytes"] = granted.into();
        extra["socket_drops"] = sys::socket_drops(&sock).into();
        if let Some(c) = capture {
            extra["capture_bytes"] = c.bytes.into();
            c.finish().map_err(|e| format!("capture: {e}"))?;
        }
    }
    stop.store(true, Ordering::Relaxed);

    let mut ok = true;
    if let Some(expect) = selftest.as_ref() {
        let pass = expect.iter().all(|(slot, sigs)| probe.slots.get(slot).is_some_and(|x| compare_block(x, sigs) == BlockCheck::Identical { txs: sigs.len() }));
        extra["selftest"] = if pass { "pass".into() } else { "FAIL".into() };
        ok &= pass;
    }
    if a.check_blocks > 0 && selftest.is_none() {
        let key = load_api_key()?;
        let client = RpcClient::new(&cfg.streams.backfill.url, key, None).map_err(|e| e.to_string())?;
        if live {
            // the newest slots are not confirmed yet
            std::thread::sleep(Duration::from_secs(4));
        }
        let whole = probe.complete_slots();
        // evenly spread over the run
        let step = (whole.len() / a.check_blocks.max(1)).max(1);
        let chosen: Vec<u64> = whole.iter().copied().step_by(step).take(a.check_blocks).collect();
        let mut checks = Vec::new();
        let (mut identical, mut different, mut skipped, mut unknown) = (0, 0, 0, 0);
        for slot in chosen {
            let verdict = match rt.block_on(client.call(&RpcMethod::GetBlockSignatures { slot }, &meter, clock.stamp())) {
                Ok(result) => match block_signatures(&result) {
                    Some(theirs) => compare_block(&probe.slots[&slot], &theirs),
                    None => BlockCheck::Unknown { why: "the reply has no signature list".into() },
                },
                // -32007 / -32009: the slot was skipped (or is not in long-term storage)
                Err(RpcError::Rpc { code, .. }) if code == -32007 || code == -32009 => BlockCheck::Skipped,
                Err(e) => BlockCheck::Unknown { why: e.to_string() },
            };
            match &verdict {
                BlockCheck::Identical { .. } | BlockCheck::SameSet { .. } => identical += 1,
                BlockCheck::Different { .. } => different += 1,
                BlockCheck::Skipped => skipped += 1,
                BlockCheck::Unknown { .. } => unknown += 1,
            }
            eprintln!("block {slot}: {}", serde_json::to_string(&verdict).unwrap_or_default());
            checks.push(serde_json::json!({ "slot": slot, "check": verdict }));
        }
        extra["block_checks"] = serde_json::json!({ "identical": identical, "different": different, "skipped_by_the_cluster": skipped, "unknown": unknown, "slots": checks });
        ok &= different == 0;
    }
    extra["credits"] = meter.lifetime_total().into();
    if let Some(path) = a.dump_sigs.as_ref() {
        let dump: serde_json::Map<String, serde_json::Value> = probe
            .slots
            .iter()
            .map(|(slot, s)| {
                let rows: Vec<serde_json::Value> = s.sigs.iter().map(|(i, sig)| serde_json::json!([i, bs58::encode(sig).into_string()])).collect();
                (slot.to_string(), serde_json::json!({ "whole": s.complete, "sigs": rows }))
            })
            .collect();
        std::fs::write(path, serde_json::to_string(&dump).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let report = probe_report(&probe, extra);
    let text = serde_json::to_string_pretty(&report).unwrap_or_default();
    println!("{text}");
    if let Some(path) = a.json.as_ref() {
        std::fs::write(path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(if ok { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

pub fn feed_lead(config: PathBuf, seconds: u64, feeds: Vec<String>, program: String, json: Option<PathBuf>, with_list: bool, dump: Option<PathBuf>) -> Result<ExitCode, String> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cfg = Config::load(&config).map_err(|e| e.to_string())?;
    let key = load_api_key()?;
    let program_key = program_of(&program)?;
    // the list as a run sends it: every address to the decoded feed, and to the pre-confirmation
    // feed by signer or by account as the config says
    // with the list, the trigger feeds take the config's own filters (what a run sends)
    let preproc_required = cfg.streams.preprocessed.programs().map_err(|e| e.to_string())?;
    let preproc_exclude = cfg.streams.preprocessed.excluded().map_err(|e| e.to_string())?;
    let listed: Vec<Pubkey> = if with_list {
        let list = ListSnapshot::load(&cfg.paths.follow_list, 0).map_err(|e| e.to_string())?;
        let a = list.addresses_filtered(None, &[]);
        eprintln!("list: {} addresses of {} go to the trigger feeds' filters", a.len(), cfg.paths.follow_list.display());
        a
    } else {
        Vec::new()
    };
    let mut ids: Vec<StreamId> = Vec::new();
    for f in &feeds {
        let id = match f.trim() {
            "shred" => StreamId::Shred,
            "preconf" => StreamId::Preconf,
            "preproc" => StreamId::Preproc,
            "laser" => StreamId::Laser,
            "ws" => StreamId::Ws,
            other => return Err(format!("--feeds {other}: use shred, preconf, preproc, laser, ws")),
        };
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.len() < 2 {
        return Err("--feeds needs at least two feeds to compare".into());
    }
    let clock = LiveClock::new();
    let meter = Arc::new(CreditMeter::new());
    let capacity = 1 << 16;
    let silence = Duration::from_secs(cfg.streams.silence_reconnect_s);
    // one runtime per feed, as in a run: no feed waits behind another's burst
    let mut runtimes: Vec<tokio::runtime::Runtime> = Vec::new();
    let mut sources: Vec<Box<dyn TryNextSource>> = Vec::new();
    let mut stops: Vec<Arc<AtomicBool>> = Vec::new();
    let mut shred: Option<Arc<std::sync::Mutex<ShredReport>>> = None;
    for id in &ids {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).thread_name(format!("rt-{}", id.label())).enable_all().build().map_err(|e| e.to_string())?;
        let ws = |url: &str, feed: Feed| WsSourceCfg { url: url.to_string(), feed, channel_capacity: capacity, silence_warn: silence, silence_reconnect: silence, dynamic: None, extra_requests: Vec::new() };
        match id {
            StreamId::Ws => {
                let s = LiveWsSource::spawn(rt.handle(), ws(&cfg.streams.ws.url, Feed::Transactions { include: vec![program_key], commitment: "processed".into() }), key.clone(), clock, meter.clone());
                stops.push(s.stop_flag());
                sources.push(Box::new(s));
            }
            StreamId::Preproc => {
                let s = LiveWsSource::spawn(rt.handle(), ws(&cfg.streams.preprocessed.url, Feed::Preprocessed { include: listed.clone(), required: if with_list { preproc_required.clone() } else { vec![program_key] }, exclude: if with_list { preproc_exclude.clone() } else { Vec::new() } }), key.clone(), clock, meter.clone());
                stops.push(s.stop_flag());
                sources.push(Box::new(s));
            }
            StreamId::Preconf => {
                eprintln!("NOTE preconf: every {program} transaction of every covered leader, at 10 credits a message (about 500 credits a second on pump.fun)");
                let feed = if with_list {
                    let (required, any, exclude) = cfg.streams.preconf.preconf_filters().map_err(|e| e.to_string())?;
                    Feed::Preconf { include: listed.clone(), regions: cfg.streams.preconf.regions.clone(), include_bam: cfg.streams.preconf.include_bam, required, by_signer: cfg.streams.preconf.match_signer, any, exclude }
                } else {
                    Feed::Preconf { include: Vec::new(), regions: cfg.streams.preconf.regions.clone(), include_bam: cfg.streams.preconf.include_bam, required: vec![program_key], by_signer: false, any: Vec::new(), exclude: Vec::new() }
                };
                let s = LiveWsSource::spawn(rt.handle(), ws(&cfg.streams.preconf.url, feed), key.clone(), clock, meter.clone());
                stops.push(s.stop_flag());
                sources.push(Box::new(s));
            }
            StreamId::Laser => {
                #[cfg(feature = "laserstream")]
                {
                    use hft_bot::streams::laser::{LaserCfg, LiveLaserSource};
                    use yellowstone_grpc_proto::prelude::CommitmentLevel;
                    let lcfg = LaserCfg { endpoint: cfg.streams.laserstream.url.clone(), programs: vec![program_key], commitment: CommitmentLevel::Processed, channel_capacity: capacity, from_slot: None, own: None, nonce_accounts: Vec::new(), blocks_meta: false, curves: false };
                    let s = LiveLaserSource::spawn(rt.handle(), lcfg, key.clone(), clock, meter.clone());
                    stops.push(s.stop_flag());
                    sources.push(Box::new(s));
                }
                #[cfg(not(feature = "laserstream"))]
                return Err("--feeds laser needs a build with --features laserstream".into());
            }
            StreamId::Shred => {
                let sc = &cfg.streams.shreds;
                let verify = if sc.verifies_leader().map_err(|e| e.to_string())? { Verify::Leader } else { Verify::Off };
                let leaders = Arc::new(LeaderSchedule::new());
                let stop = Arc::new(AtomicBool::new(false));
                if verify == Verify::Leader {
                    let client = RpcClient::new(&cfg.streams.backfill.url, key.clone(), None).map_err(|e| e.to_string())?;
                    rt.block_on(refresh_once(&client, &meter, &clock, &leaders)).map_err(|e| format!("the leader window could not be loaded: {e}"))?;
                    spawn_refresher(rt.handle(), RefreshArgs { url: cfg.streams.backfill.url.clone(), key: key.clone(), meter: meter.clone(), clock, sched: leaders.clone(), stop: stop.clone(), every: Duration::from_secs(sc.leader_refresh_s) });
                }
                let scfg = ShredSourceCfg {
                    bind: sc.bind_addr().map_err(|e| e.to_string())?,
                    allowed_sources: sc.sources().map_err(|e| e.to_string())?,
                    deshred: DeshredCfg { verify, max_slots: sc.max_slots, shred_version: sc.shred_version, recover_after_ns: sc.recover_after_us.saturating_mul(1_000) },
                    verify_tx_signature: false,
                    required_programs: vec![program_key],
                    role: None,
                    classes: Vec::new(),
                    match_all: true,
                    core: sc.core,
                    rcvbuf_bytes: sc.rcvbuf_bytes,
                    busy_spin: sc.busy_spin,
                    channel_capacity: capacity,
                    silence_warn: Duration::from_secs(cfg.streams.silence_warn_s),
                    exclude: Vec::new(),
                    muted: None,
                };
                let empty = ListSnapshot::parse(r#"{"entries":[]}"#.to_string(), std::path::Path::new("<none>"), 0).map_err(|e| e.to_string())?;
                let s = LiveShredSource::spawn(scfg, Arc::new(ListHandle::new(empty)), leaders, clock).map_err(|e| format!("streams.shreds.bind {}: {e}", sc.bind))?;
                eprintln!("shreds: listening on udp://{}", s.local_addr);
                shred = Some(s.report.clone());
                stops.push(s.stop_flag());
                stops.push(stop);
                sources.push(Box::new(s));
            }
            _ => {}
        }
        runtimes.push(rt);
    }
    eprintln!("comparing {:?} on every {program} transaction for {seconds} s (the last feed is the reference)", ids.iter().map(|i| i.label()).collect::<Vec<_>>());
    let mut matcher = LeadMatcher::new(&ids, DEFAULT_CAP);
    let mut dump = match dump.as_ref() {
        Some(p) => Some(std::io::BufWriter::new(std::fs::File::create(p).map_err(|e| format!("{}: {e}", p.display()))?)),
        None => None,
    };
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut last_print = Instant::now();
    let mut records = 0u64;
    while Instant::now() < deadline {
        let mut idle = true;
        for s in sources.iter_mut() {
            // a bounded drain per source, so one busy feed does not delay the stamp check of another
            for _ in 0..256 {
                match s.try_next() {
                    TryNext::Record(r) => {
                        idle = false;
                        if let (Some(w), Some(sig)) = (dump.as_mut(), hft_bot::streams::lead::signature_of(&r)) {
                            use std::io::Write as _;
                            let _ = writeln!(w, "{},{},{}", r.stream().label(), r.recv_unix_ns, bs58::encode(sig).into_string());
                        }
                        if matcher.note_record(&r) {
                            records += 1;
                        }
                    }
                    TryNext::Empty | TryNext::Closed => break,
                }
            }
        }
        if idle {
            std::thread::sleep(Duration::from_micros(200));
        }
        if last_print.elapsed() >= Duration::from_secs(15) {
            last_print = Instant::now();
            eprintln!("{} transactions so far · credits {:.1}", records, meter.lifetime_total());
        }
    }
    for s in &stops {
        s.store(true, Ordering::Relaxed);
    }
    let report = matcher.report();
    print!("{}", report.render());
    let credits: serde_json::Value = ids.iter().map(|i| (i.label().to_string(), serde_json::json!(meter.lifetime(*i)))).collect::<serde_json::Map<_, _>>().into();
    println!("credits by feed: {credits} (rpc {:.1})", meter.lifetime(StreamId::Rpc));
    let shred_report = shred.map(|r| r.lock().map(|g| g.clone()).unwrap_or_else(|p| p.into_inner().clone()));
    if let Some(path) = json.as_ref() {
        let out = serde_json::json!({ "seconds": seconds, "program": program, "with_list": with_list, "feeds": ids.iter().map(|i| i.label()).collect::<Vec<_>>(), "report": report, "credits": credits, "shred": shred_report });
        std::fs::write(path, serde_json::to_string_pretty(&out).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    drop(sources);
    for rt in runtimes {
        rt.shutdown_timeout(Duration::from_secs(2));
    }
    Ok(ExitCode::SUCCESS)
}

// ------------------------------------------------------------------ probe-lanes

/// The flags of `hft-bot probe-lanes` as the command line gave them.
#[cfg(feature = "live")]
pub struct ProbeLanesArgs {
    pub config: PathBuf,
    pub mint: String,
    pub nonce_account: Option<String>,
    pub lanes: Vec<String>,
    pub envelopes: Vec<String>,
    pub out: PathBuf,
    pub yes: bool,
}

/// `hft-bot probe-lanes` (2026-10-04; `hft_bot::relay::probe` holds the probe and its docs): the
/// stale-nonce copy through every send lane of a live config.  This is the part that touches the
/// machine — the config and the engine as a run loads them, the hot key, the relay keys, the
/// Helius RPC for the reads — then `probe::run`.  Returns the exit code: 0 / 1 from the round, 3
/// for anything a safety check refuses (a config a live run would not start on included), 4 for
/// the nonce alarm; an `Err` is a bad flag or an unreadable file (exit 2).  Nothing is sent
/// before every check passed, and nothing at all without `--yes`.  The probe is not a run: it
/// takes no core lock, pins nothing, writes no book, and a KILL or HALT file does not stop it.
#[cfg(feature = "live")]
pub fn probe_lanes(a: ProbeLanesArgs) -> Result<u8, String> {
    use hft_bot::relay::probe::{self, ProbeArgs, ProbeEnvelope, ProbeInputs, RpcReads, EXIT_REFUSED};
    let pubkey = |flag: &str, s: &str| s.parse::<Pubkey>().map_err(|_| format!("{flag} {s}: not a base58 address"));
    let mut envelopes: Vec<ProbeEnvelope> = Vec::new();
    for e in &a.envelopes {
        let env = ProbeEnvelope::parse(e).ok_or_else(|| format!("--envelopes {e}: use legacy, v1"))?;
        if !envelopes.contains(&env) {
            envelopes.push(env);
        }
    }
    if envelopes.is_empty() {
        return Err("--envelopes: name at least one of legacy, v1".into());
    }
    let args = ProbeArgs {
        mint: pubkey("--mint", &a.mint)?,
        nonce_account: a.nonce_account.as_deref().map(|s| pubkey("--nonce-account", s)).transpose()?,
        lanes: a.lanes.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
        envelopes,
        out: a.out.clone(),
        yes: a.yes,
    };
    if hft_bot::config::is_forbidden_output_path(&args.out) {
        return Err(format!("--out {} is inside a read-only tree (research/ or study_archive/)", args.out.display()));
    }
    let cfg = Config::load(&a.config).map_err(|e| e.to_string())?;
    // everything below that a live run of this config would be refused on is a refusal of the
    // probe too: it sends what a live run sends
    let refused = |why: String| -> Result<u8, String> {
        eprintln!("probe-lanes REFUSED, nothing sent: {why}");
        Ok(EXIT_REFUSED)
    };
    if cfg.mode.shadow {
        return refused(format!("{} has mode.shadow = true — the probe exercises the LIVE lanes of a live config (a shadow config opens no relay)", a.config.display()));
    }
    if let Err(e) = cfg.validate() {
        return refused(format!("{}: {e}", a.config.display()));
    }
    let engine = hft_bot::engine_json::EngineConfig::load(&cfg.paths.engine_json).map_err(|e| e.to_string())?;
    let burst_names = engine.landing.burst.as_ref().map(|b| b.relay_names()).unwrap_or_default();
    if let Err(e) = cfg.validate_relays_with(&engine.landing.relays, &burst_names) {
        return refused(e.to_string());
    }
    let burst = if cfg.landing.burst_buys {
        let Some(table) = engine.landing.burst.as_ref() else {
            return refused(format!("landing.burst_buys is set but the engine {} carries no landing.burst table", cfg.paths.engine_json.display()));
        };
        match hft_bot::burst::BurstPlan::resolve(table, engine.landing.priority_fee.0, &cfg.relays, true) {
            Ok(plan) => Some(plan),
            Err(e) => return refused(format!("landing.burst: {e}")),
        }
    } else {
        None
    };
    if let Err(e) = cfg.send_minimums_at_start(&engine.landing) {
        return refused(e);
    }
    let hot = match cfg.hot_keypair() {
        Ok(k) => k,
        Err(e) => return refused(format!("the hot key: {e}")),
    };
    let key = match load_api_key() {
        Ok(k) => k,
        Err(e) => return refused(e),
    };
    let lanes = match probe::lanes_for_probe(&cfg, &engine, burst.as_ref(), &key, &hft_bot::config::load_named_key) {
        Ok(l) => l,
        Err(e) => return refused(e),
    };
    // rustls needs one crypto provider installed before the first TLS handshake (as `record`)
    let _ = rustls::crypto::ring::default_provider().install_default();
    let reads = RpcReads::new(&cfg.streams.backfill.url, &key)?;
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| e.to_string())?;
    let inputs = ProbeInputs {
        config_path: &a.config,
        cfg: &cfg,
        engine: &engine,
        burst: burst.as_ref(),
        hot: &hot,
        lanes,
        helius_key: key.expose(),
        args: &args,
        stamp: hft_bot::streams::stamp_utc(hft_bot::streams::unix_ns_now()),
        settle: Duration::from_secs(3),
    };
    let outcome = rt.block_on(probe::run(&inputs, &reads, &mut |line: &str| println!("{line}")));
    println!("probe-lanes: {} RPC reads (one credit each); exit {}", reads.calls(), outcome.code);
    Ok(outcome.code)
}

// ------------------------------------------------------------------ check-config: this machine

/// A core index the machine has (`-1` = no pinning asked: nothing to check).
pub fn core_is_online(core: i32) -> Result<(), String> {
    let ncpu = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
    if core >= 0 && (ncpu <= 0 || core as i64 >= ncpu) {
        return Err(format!("core {core} is not on this machine ({ncpu} online)"));
    }
    Ok(())
}

/// `generated <stamp> — <n> s old`, or that the age is unknown (review E-09): the start-up line
/// and `check-config`.
pub fn leader_map_age_text(map: &hft_bot::leader_map::LeaderMap, now_unix_ns: u64) -> String {
    match map.age_s(now_unix_ns) {
        Some(age) => format!("generated {} — {age} s old", map.generated_at),
        None => format!("generated_at {:?} does not parse: the age is unknown and counts from the first slot-leader window of the run", map.generated_at),
    }
}

/// Review E-09 (2026-10-03): the leader map's age — past 48 h a run treats it as absent
/// (`Runtime::rebuild_slot_regions`).
pub fn check_leader_map(cfg: &Config) {
    let Some(path) = cfg.landing.leader_map_path.as_ref() else { return };
    match hft_bot::leader_map::LeaderMap::load(path) {
        Ok(map) => {
            let now_ns = hft_bot::streams::unix_ns_now();
            println!("leader map {}: {} identities, {} (treated as absent past {} s)", path.display(), map.len(), leader_map_age_text(&map, now_ns), hft_bot::leader_map::LEADER_MAP_MAX_AGE_S);
            if map.is_stale(now_ns) {
                println!("WARN the leader map is stale: a run started now sends every leader-region copy to its path's own relay until bot/scripts/ops/leader_regions.py rewrites the file (hft-leader-regions.service)");
            }
        }
        Err(e) => println!("WARN {e} — every leader-region copy falls back to its path's own relay until the file appears"),
    }
}

/// Review J2 + HI-8 (2026-10-03): the hot core — whether the kernel isolates it, its SMT sibling
/// and whether that is isolated too, whether another bot holds it, and what a run of this config
/// does about it on THIS machine (`cores::claim_hot_core` is the run's rule; nothing is claimed
/// here — the lock is probed and released at once).
pub fn check_hot_core(cfg: &Config) {
    use hft_bot::cores::{isolation_rule, CoreIsolation, CoreLock, CORE_LOCK_DIR, SYSFS_CPU};
    let Ok(core) = u32::try_from(cfg.ops.hot_core) else {
        println!("hot core: none (ops.hot_core = {}): the hot thread is not pinned and yields when idle", cfg.ops.hot_core);
        return;
    };
    let sysfs = std::path::Path::new(SYSFS_CPU);
    let iso = CoreIsolation::read(sysfs, core);
    let held = CoreLock::holder_in(std::path::Path::new(CORE_LOCK_DIR), core);
    println!(
        "hot core: {}; lock {}",
        iso.summary(),
        match &held {
            Ok(None) => "free".to_string(),
            Ok(Some(h)) => format!("HELD by another hft-bot ({h})"),
            Err(e) => format!("unreadable ({e})"),
        }
    );
    let unpinned = "starts with its hot thread unpinned";
    if let Err(e) = core_is_online(cfg.ops.hot_core) {
        println!("WARN ops.hot_core — {e}: a run of this config {}", if cfg.ops.require_pinning { "REFUSES to start here (ops.require_pinning)" } else { unpinned });
    }
    if let Ok(Some(h)) = &held {
        println!(
            "WARN core {core} is held by another hft-bot ({h}): a run of this config {}",
            if cfg.ops.require_pinning { "REFUSES to start until that bot ends or this config names another core (ops.require_pinning)" } else { unpinned }
        );
    }
    match isolation_rule(&iso, !cfg.mode.shadow, cfg.ops.require_pinning, sysfs) {
        Ok(warnings) => warnings.iter().for_each(|w| println!("WARN {w}")),
        Err(e) => println!("WARN a run of this config REFUSES to start on this machine — {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two helpers the start-up path shares with `check-config`, on no particular machine:
    /// no pinning asked is never an error, core 0 exists everywhere, and a core no machine has
    /// is named; a map's age reads from its own stamp, and an unparseable stamp is said.
    #[test]
    fn the_core_check_and_the_leader_map_age_text() {
        assert_eq!(core_is_online(-1), Ok(()));
        assert_eq!(core_is_online(0), Ok(()));
        let e = core_is_online(i32::MAX).expect_err("no machine has this core");
        assert!(e.contains("is not on this machine"), "{e}");
        let map = hft_bot::leader_map::LeaderMap::from_pairs("2026-10-01T00:00:00Z", &[]);
        let t0 = hft_bot::list::unix_ns_of_rfc3339("2026-10-01T00:00:00Z").expect("a stamp");
        assert_eq!(leader_map_age_text(&map, t0 + 90_000_000_000), "generated 2026-10-01T00:00:00Z — 90 s old");
        let unknown = hft_bot::leader_map::LeaderMap::from_pairs("", &[]);
        assert!(leader_map_age_text(&unknown, t0).contains("does not parse"));
    }

    /// 2026-10-04: `probe-lanes` stops before it reads a key or opens a socket on a config a
    /// live run would not start on — a shadow config, a live config whose nonce pool is not
    /// filled (as the tree ships it) — with exit 3, and a flag that does not parse is an error
    /// (exit 2).  The two configs are scratch copies of the shipped ones with the deciding key
    /// forced, so the test never depends on what a box has filled in.
    #[cfg(feature = "live")]
    #[test]
    fn probe_lanes_refuses_before_any_key_on_a_config_a_live_run_would_not_start_on() {
        let shipped = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let scratch = std::env::temp_dir().join(format!("hft-probe-lanes-cli-{}", std::process::id()));
        std::fs::create_dir_all(&scratch).expect("mkdir");
        let copy = |name: &str, edit: &dyn Fn(&mut serde_json::Value)| -> PathBuf {
            let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(shipped.join(name)).expect("a shipped config")).expect("json");
            edit(&mut v);
            let path = scratch.join(name);
            std::fs::write(&path, v.to_string()).expect("write");
            path
        };
        let shadow = copy("config.shadow_live_tiers.json", &|v| v["mode"]["shadow"] = true.into());
        let unfilled = copy("config.live_tiers.json", &|v| {
            v["mode"]["shadow"] = false.into();
            v["keys"]["nonce_pool"] = serde_json::json!([]);
        });
        let out = scratch.join("out");
        let args = |config: &std::path::Path, mint: &str, envelopes: &[&str], out: &std::path::Path| ProbeLanesArgs {
            config: config.to_path_buf(),
            mint: mint.into(),
            nonce_account: None,
            lanes: Vec::new(),
            envelopes: envelopes.iter().map(|s| s.to_string()).collect(),
            out: out.to_path_buf(),
            yes: true,
        };
        let mint = "DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump";
        assert_eq!(probe_lanes(args(&shadow, mint, &["legacy", "v1"], &out)), Ok(3), "a shadow config opens no relay");
        assert_eq!(probe_lanes(args(&unfilled, mint, &["legacy", "v1"], &out)), Ok(3), "a live config without its nonce pool");
        assert!(!out.exists(), "a refused probe writes nothing");
        // flags: each is an error before the config is even read
        assert!(probe_lanes(args(&unfilled, "not-a-mint", &["legacy"], &out)).unwrap_err().contains("--mint"));
        assert!(probe_lanes(args(&unfilled, mint, &["legacy", "v2"], &out)).unwrap_err().contains("--envelopes v2"));
        assert!(probe_lanes(args(&unfilled, mint, &[], &out)).unwrap_err().contains("--envelopes"));
        assert!(probe_lanes(args(&unfilled, mint, &["v1"], std::path::Path::new("research/probe"))).unwrap_err().contains("read-only"));
        assert!(probe_lanes(args(&scratch.join("absent.json"), mint, &["legacy"], &out)).is_err());
        let mut bad_nonce = args(&unfilled, mint, &["legacy"], &out);
        bad_nonce.nonce_account = Some("xyz".into());
        assert!(probe_lanes(bad_nonce).unwrap_err().contains("--nonce-account"));
        let _ = std::fs::remove_dir_all(&scratch);
    }
}
