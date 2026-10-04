//! `hft-bot` — step 2: `check-config`, `record` (live WS / preconf → frames + triggers) and
//! `replay` (frames → triggers).  The run mode (engine, book, exit loops, metrics) arrives
//! with step 3 (bot/SPEC.md §12).
//!
//! Exit codes (SPEC §9.4): 0 ok, 2 fatal config / argument error, 3 a stream ended fatally.
//! The API key is read once (`load_api_key`) and handed to the stream task; it is never
//! printed, and every URL that carries it is redacted before it reaches a log or a record.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use hft_bot::config::{load_api_key, read_engine_relays, Cli, Cmd, Config};
use hft_bot::engine_json::EngineConfig;
use hft_bot::metrics::{Event as MetricsEvent, KillSwitch, MetricsTx, SocketWriter, EVENT_SCHEMA};
use hft_bot::runtime::{startup_reads, Runtime, RuntimeCfg};
use hft_bot::frame::{Control, Header, Record, HFTF_FORMAT, HFTF_MAGIC};
use hft_bot::ingest::{sha256_hex_of, Pipeline};
use hft_bot::list::{ListHandle, ListSnapshot};
use hft_bot::streams::recorder::Recorder;
use hft_bot::streams::replay::{Pace, ReplaySource};
use hft_bot::streams::rpc::CreditMeter;
use hft_bot::streams::merge::{inject_channel, DynamicInclude, IdleWait, Injector, ListUpdate, MergedLive, TryNextSource};
use solana_pubkey::Pubkey;
use hft_bot::streams::shred::{DeshredCfg, LeaderSchedule, LiveShredSource, ShredSourceCfg, Verify};
use hft_bot::streams::ws::{Feed, LiveWsSource, WsSourceCfg};
use hft_bot::streams::{stamp_utc, LiveClock};
use hft_bot::types::StreamId;

mod tools;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let config_path = cli.config.clone();
    match cli.cmd {
        Some(Cmd::CheckConfig { file }) => check_config(&file),
        Some(Cmd::Record { duration_s, out, list, ws_url, preconf_url, preconf, channel_capacity, record_keep }) => {
            init_logging();
            let args = RecordArgs {
                config: config_path,
                duration_s,
                out,
                list,
                ws_url,
                preconf_url,
                preconf,
                channel_capacity,
                record_keep,
                run_mode: false,
            };
            match record(args) {
                Ok(code) => code,
                Err(e) => {
                    eprintln!("FATAL {e}");
                    ExitCode::from(2)
                }
            }
        }
        Some(Cmd::Run { duration_s, out, list, ws_url, channel_capacity, record_keep }) => {
            init_logging();
            let args = RecordArgs {
                config: config_path,
                duration_s,
                out,
                list,
                ws_url,
                preconf_url: None,
                preconf: false,
                channel_capacity,
                record_keep,
                run_mode: true,
            };
            match record(args) {
                Ok(code) => code,
                Err(e) => {
                    eprintln!("FATAL {e}");
                    ExitCode::from(2)
                }
            }
        }
        Some(Cmd::Replay { pace, out, list, files }) => {
            init_logging();
            match replay(&config_path, &pace, &out, list.as_deref(), &files) {
                Ok(code) => code,
                Err(e) => {
                    eprintln!("FATAL {e}");
                    ExitCode::from(2)
                }
            }
        }
        Some(Cmd::ShredProbe { bind, seconds, replay, capture, capture_mb, no_verify, check_blocks, selftest, bench, layout, json, dump_sigs }) => {
            init_logging();
            match tools::shred_probe(tools::ProbeArgs { config: config_path, bind, seconds, replay, capture, capture_mb, no_verify, check_blocks, selftest, bench, layout, json, dump_sigs }) {
                Ok(code) => code,
                Err(e) => {
                    eprintln!("FATAL {e}");
                    ExitCode::from(2)
                }
            }
        }
        Some(Cmd::FeedLead { seconds, feeds, program, json, with_list, dump }) => {
            init_logging();
            match tools::feed_lead(config_path, seconds, feeds, program, json, with_list, dump) {
                Ok(code) => code,
                Err(e) => {
                    eprintln!("FATAL {e}");
                    ExitCode::from(2)
                }
            }
        }
        // the stale-nonce lane probe (2026-10-04, `relay/probe.rs`): exit 0 / 1 from the round, 3 a
        // safety check refused and nothing was sent, 4 the nonce alarm; 2 a bad flag or file
        #[cfg(feature = "live")]
        Some(Cmd::ProbeLanes { mint, nonce_account, lanes, envelopes, out, yes }) => {
            init_logging();
            match tools::probe_lanes(tools::ProbeLanesArgs { config: config_path, mint, nonce_account, lanes, envelopes, out, yes }) {
                Ok(code) => ExitCode::from(code),
                Err(e) => {
                    eprintln!("FATAL {e}");
                    ExitCode::from(2)
                }
            }
        }
        // without the `live` feature no relay client is compiled: the first safety check, refused
        #[cfg(not(feature = "live"))]
        Some(Cmd::ProbeLanes { .. }) => {
            eprintln!("probe-lanes REFUSED, nothing sent: this binary was built without --features live (the probe sends through the live lanes)");
            ExitCode::from(3)
        }
        None => {
            eprintln!(
                "hft-bot {} (build {}): use `check-config <file>`, `run --duration-s N --out DIR`, `record --duration-s N --out DIR`, `replay --pace fast|slot FILES… --out DIR`, `shred-probe`, `feed-lead`, `probe-lanes --mint MINT [--yes]` or `--version`",
                hft_bot::BOT_VERSION,
                hft_bot::BUILD_UNIX
            );
            ExitCode::from(2)
        }
    }
}

/// `tracing` to stderr at INFO, plus the NON-BLOCKING daily file layer of SPEC §9.7 when a log
/// directory is given (`<log_dir>/hft-bot.log.<UTC date>`).  The transport crates are capped at
/// INFO whatever `RUST_LOG` says, because tungstenite's handshake TRACE prints the request line —
/// which carries the API key (`scorer/src/logging.rs:7-11` [measured]).
fn init_logging_with(log_dir: Option<&Path>) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::EnvFilter;
    let cap = |f: EnvFilter| {
        f.add_directive("tungstenite=info".parse().unwrap_or_default())
            .add_directive("tokio_tungstenite=info".parse().unwrap_or_default())
            .add_directive("rustls=info".parse().unwrap_or_default())
            .add_directive("tonic=info".parse().unwrap_or_default())
            .add_directive("hyper=info".parse().unwrap_or_default())
            .add_directive("h2=info".parse().unwrap_or_default())
    };
    let term = tracing_subscriber::fmt::layer().with_writer(std::io::stderr).with_target(false).with_filter(cap(EnvFilter::new("info")));
    use tracing_subscriber::Layer;
    match log_dir {
        None => {
            let _ = tracing_subscriber::registry().with(term).try_init();
            None
        }
        Some(dir) => {
            let _ = std::fs::create_dir_all(dir);
            let appender = tracing_appender::rolling::daily(dir, "hft-bot.log");
            let (writer, guard) = tracing_appender::non_blocking(appender);
            // `RUST_LOG` narrows or widens the FILE layer only (the scorer's rule)
            let file_filter = cap(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")));
            let file = tracing_subscriber::fmt::layer().with_writer(writer).with_ansi(false).with_target(true).with_filter(file_filter);
            let _ = tracing_subscriber::registry().with(term).with(file).try_init();
            Some(guard)
        }
    }
}

fn init_logging() {
    init_logging_with(None);
}

fn host_name() -> String {
    std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "unknown".into())
}

fn header(stream: StreamId, run_id: u64, endpoint: &str, request: &str, list: &ListSnapshot) -> Header {
    Header {
        magic: HFTF_MAGIC.into(),
        format: HFTF_FORMAT,
        stream,
        run_id,
        bot_version: hft_bot::BOT_VERSION.into(),
        build_unix: hft_bot::BUILD_UNIX,
        host: host_name(),
        endpoint: endpoint.into(),
        plan_tier: "unknown".into(),
        subscribe_request: request.into(),
        max_supported_transaction_version: 1,
        open_unix_ns: 0,
        follow_list_path: list.path.display().to_string(),
        follow_list_size: list.size,
        follow_list_sha256: sha256_hex_of(&list.text),
        slot_at_open: 0,
        shadow: true,
        shadow_pubkey: String::new(),
    }
}

/// What `hft-bot record` was asked for: the config file plus the CLI overrides (SPEC §9.5 —
/// the config is the source of these values; a flag is an explicit override and passes the
/// same guards).
struct RecordArgs {
    config: PathBuf,
    duration_s: u64,
    out: PathBuf,
    list: Option<PathBuf>,
    ws_url: Option<String>,
    preconf_url: Option<String>,
    preconf: bool,
    channel_capacity: Option<usize>,
    record_keep: Option<u32>,
    /// `run`: attach the step-3 runtime (engine, decisions, intents, book, exit loops, metrics
    /// socket, kill switch).  `record` is step 2's detector-only path.
    run_mode: bool,
}


/// What the run mode owns beside the pipeline: the kill-switch poller and the metrics socket.
struct RunOps {
    stop: Arc<AtomicBool>,
    kill: std::thread::JoinHandle<()>,
    writer: std::thread::JoinHandle<()>,
    sock: PathBuf,
    /// the metrics ring's producer, for the side threads' alarms (the list reloader, the stall
    /// watchdog): lossy and non-blocking like every other event (review batch 3a, 2026-10-03)
    metrics: MetricsTx,
}

/// SPEC §9.6, the start-up order, for the parts the detector-only path does not have:
/// (2) the engine JSON with its complete-key check, (4) `book.json` / `nonces.json` re-read,
/// (5) the kill files, (6) the chain reads the BUY builder needs — recorded as kind-5 so a
/// replay of the frames is self-contained — then the runtime is attached and the loops arm.
#[allow(clippy::too_many_arguments)]
fn start_run_mode(
    cfg: &Config,
    out: &Path,
    stamp: &str,
    run_id: u64,
    pipeline: &mut Pipeline,
    rt: &tokio::runtime::Runtime,
    meter: &Arc<CreditMeter>,
    key: &hft_bot::config::ApiKey,
    unix0: u64,
    mono0: u64,
    clock: LiveClock,
) -> Result<RunOps, String> {
    // (2) the engine JSON — READ-ONLY, and its relay list is the one the config may name
    let engine = EngineConfig::load(&cfg.paths.engine_json).map_err(|e| e.to_string())?;
    let burst_names = engine.landing.burst.as_ref().map(|b| b.relay_names()).unwrap_or_default();
    cfg.validate_relays_with(&engine.landing.relays, &burst_names).map_err(|e| e.to_string())?;
    // step 3A part 3 (2026-09-30, `burst.rs`): the buy burst — the engine's paths resolved
    // against the config's relays and their published minimums, fail closed: no table, no run
    let burst: Option<Arc<hft_bot::burst::BurstPlan>> = if cfg.landing.burst_buys {
        let table = engine.landing.burst.as_ref().ok_or_else(|| {
            format!("landing.burst_buys is set but the engine {} carries no landing.burst table: refused (a burst without its fee table would send copies whose fees are typed nowhere)", cfg.paths.engine_json.display())
        })?;
        let mut plan = hft_bot::burst::BurstPlan::resolve(table, engine.landing.priority_fee.0, &cfg.relays, !cfg.mode.shadow).map_err(|e| format!("landing.burst: {e}"))?;
        // 2026-10-02 (DECISIONS 88): the first batch is an operational knob of the config, not a
        // rule of the engine's table
        plan.first_batch = usize::from(cfg.landing.burst_first_batch);
        eprintln!("burst: {} (first batch: {})", plan.summary(), if plan.first_batch == 0 { "all".to_string() } else { plan.first_batch.to_string() });
        Some(Arc::new(plan))
    } else {
        None
    };
    // review E-03 (2026-10-03): EVERY send kind against the published minimums of the relay it
    // goes through — the sells, a buy without the burst and the service sends were never compared
    // (`burst::check_send_minimums`).  A run that sends is refused, naming the kind and the relay;
    // a shadow run is told (the shadow configs on engine v2 carry a zero priority by design)
    for u in cfg.send_minimums_at_start(&engine.landing)? {
        eprintln!("WARN send minimums (shadow: nothing is sent): {u}");
    }
    // step 3B (2026-09-30): a v1 envelope needs the engine's loaded-data keys — refused at start,
    // by name, rather than sent at the 64 MiB default the key exists to replace
    engine.check_envelopes(cfg.landing.envelope.kind(), cfg.landing.sell_envelope.kind())?;
    // step 3E (2026-09-30): a per-lead guard needs the engine's `landing.guard_rule` block —
    // refused at start, by name, rather than priced as tight with the numbers typed nowhere
    engine.check_guard_mode(cfg.landing.guard_rule)?;
    eprintln!(
        "envelope: buy {} sell {}; fee rule {}; guard {}",
        cfg.landing.envelope.as_str(),
        cfg.landing.sell_envelope.as_str(),
        engine.fee_rule_summary(),
        engine.guard_rule_summary(cfg.landing.guard_rule)
    );
    #[cfg_attr(not(feature = "live"), allow(unused_variables))]
    let engine_relays = engine.landing.relays.clone();
    eprintln!(
        "engine {} sha256 {} generated {} — {} classes, keys_missing {} ({})",
        cfg.paths.engine_json.display(),
        &engine.sha256[..16],
        engine.generated_at,
        engine.classes.len(),
        engine.keys_missing.len(),
        if engine.allows_live_buy() { "a live BUY would be allowed" } else { "shadow only, every intent provisional" }
    );
    if !cfg.mode.shadow && !engine.allows_live_buy() {
        return Err(format!("engine keys missing, a live run is refused: {:?}", engine.keys_missing));
    }
    use solana_signer::Signer;
    // the shadow key: derived from `keys.shadow_seed`, logged once, NEVER funded.  Live
    // (2026-09-21): the hot key from `keys.hot_keypair_path` (mode 0600, read once, never
    // logged) — `config::live_rules` has already required the path and 2..=8 nonce accounts
    let hot = if cfg.mode.shadow {
        let seed = cfg.shadow_seed().map_err(|e| e.to_string())?;
        let hot = hft_bot::landing::shadow_keypair(&seed);
        eprintln!("{} {}", hft_bot::landing::NEVER_FUND_BANNER, hot.pubkey());
        hot
    } else {
        cfg.live_rules().map_err(|e| e.to_string())?;
        let hot = cfg.hot_keypair().map_err(|e| e.to_string())?;
        eprintln!("LIVE: hot key {} (from keys.hot_keypair_path), {} nonce accounts, executor {}", hot.pubkey(), cfg.keys.nonce_pool.len(), cfg.keys.executor_program_id);
        hot
    };
    // (5) the kill files, polled into an AtomicU8 every 100 ms
    let ks = KillSwitch::new(&cfg.paths.out_dir);
    ks.poll_once();
    let stop = Arc::new(AtomicBool::new(false));
    let kill_handle = ks.spawn(stop.clone());
    // the metrics socket: bounded ring + one writer thread, both lossy by construction
    let (tx, rx) = hft_bot::metrics::ring(cfg.ops.metrics_ring);
    let alarm_tx = tx.clone();
    let sock = cfg.paths.out_dir.join(hft_bot::config::METRICS_SOCKET_FILE);
    let hello = MetricsEvent::Hello {
        schema: EVENT_SCHEMA,
        bot_version: hft_bot::BOT_VERSION.into(),
        build_unix: hft_bot::BUILD_UNIX,
        started_unix_ns: unix0,
        shadow: cfg.mode.shadow,
        host: host_name(),
        out_dir: out.display().to_string(),
    };
    let writer = SocketWriter::bind(&sock, hello).map_err(|e| format!("{}: {e}", sock.display()))?;
    let writer_handle = hft_bot::metrics::run_socket_writer(writer, rx, stop.clone());
    // the runtime itself (it re-reads `book.json` / `nonces.json` — step 4 of §9.6)
    let rcfg = RuntimeCfg {
        shadow: cfg.mode.shadow,
        out_dir: cfg.paths.out_dir.clone(),
        relays: engine.landing.relays.clone(),
        tip_accounts: cfg.relay_tip_accounts(),
        tip_placeholder: cfg.shadow_tip_placeholder().map_err(|e| e.to_string())?,
        executor: cfg.executor_program_id().map_err(|e| e.to_string())?,
        v1_record_every: cfg.landing.v1_record_every,
        list_max_age_s: cfg.list.max_age_s,
        config_risk: cfg.risk.clone(),
        nonce_pool_size: cfg.landing.nonce_pool_size,
        nonce_accounts: if cfg.mode.shadow { Vec::new() } else { cfg.nonce_pool_pubkeys().map_err(|e| e.to_string())? },
        service_relay: cfg.landing.service_relay.clone(),
        sell_verdict_slots: cfg.landing.sell_verdict_slots,
        reclaim_grace_slots: cfg.landing.reclaim_grace_slots,
        guard_mode: cfg.landing.guard_rule,
        reclaim_wait_slots: cfg.ops.reclaim_wait_slots,
        cu_limit_sweep: cfg.landing.cu_limit_sweep,
        burst: burst.clone(),
        leader_slot_offset: cfg.landing.leader_slot_offset,
        slot_leaders_refresh_s: cfg.landing.slot_leaders_refresh_s,
        slot_leaders_limit: cfg.landing.slot_leaders_limit,
        buy_envelope: cfg.landing.envelope.kind(),
        sell_envelope: cfg.landing.sell_envelope.kind(),
        fee_estimate_poll_ms: cfg.landing.fee_estimate_poll_ms,
        run_id,
        live_clock: clock,
        paper: cfg.paper,
    };
    #[allow(unused_mut)]
    let mut runtime = Runtime::new(out, stamp, Arc::new(engine), rcfg, hot, tx, ks.state.clone()).map_err(|e| e.to_string())?;
    // review C5 / A6 / HI-5 (2026-10-03): `risk.credits_per_day` reads the run's own meter (the
    // status line's; `meter.json` carries it across restarts) — live and shadow; a replay has none
    runtime.set_credit_meter(meter.clone(), unix0);
    // the relay client (2026-09-21): only the `live` feature links it, only a non-shadow run
    // installs it, and it needs every relay the engine names to carry an endpoint + protocol
    #[cfg(feature = "live")]
    if !cfg.mode.shadow {
        use hft_bot::relay::LiveSender;
        // the lanes (`relay/wire.rs`, step 3A part 3): one per engine relay, the burst's own
        // (SWQoS, bundle, the regional Sender lanes) and the service lane, each with its key
        let lanes = hft_bot::relay::wire::lanes_from_config(cfg, &engine_relays, burst.as_deref(), key)?;
        // step 3A (2026-09-30): the relay has its own runtime thread (`relay-rt`), so a send never
        // queues behind LaserStream's decode tasks on the shared runtime; the stamps in its log
        // are on `clock`, the triggers' base
        let threads = usize::from(cfg.landing.relay_threads);
        let sender = LiveSender::spawn_dedicated_threads(threads, clock, lanes, out, stamp).map_err(|e| e.to_string())?;
        eprintln!("relay client: {} lanes live on their own runtime ({threads} worker thread{}) → relay_log_{stamp}.jsonl", sender.summary().len(), if threads == 1 { "" } else { "s" });
        runtime.live_sender = Some(Box::new(sender));
    }
    #[cfg(not(feature = "live"))]
    if !cfg.mode.shadow {
        return Err("mode.shadow = false but this binary was built without --features live (SPEC §0, §9.5)".into());
    }
    eprintln!("decisions → {}", runtime.decisions_path.display());
    eprintln!("intents   → {}", runtime.intents_path.display());
    pipeline.set_runtime(runtime);
    // the bot's own starting state, recorded FIRST so a replay begins where the run began
    if let Some(rt) = pipeline.runtime.as_ref() {
        let rec = rt.start_state_record(unix0, mono0);
        pipeline.feed(rec, StreamId::Rpc);
    }
    // (6) the two chain constants the BUY builder needs, read once, RECORDED as kind-5 records
    let (rec_tx, rec_rx) = std::sync::mpsc::sync_channel(8);
    let client = hft_bot::streams::rpc::RpcClient::new(&cfg.streams.backfill.url, key.clone(), Some(rec_tx)).map_err(|e| format!("{e}"))?;
    let shadow_pubkey = pipeline.runtime.as_ref().map(|r| r.hot.pubkey()).unwrap_or_default();
    for method in startup_reads(shadow_pubkey) {
        let r = rt.block_on(async { client.call(&method, meter, (unix0, mono0)).await });
        if let Err(e) = r {
            return Err(format!("start-up chain read {} failed: {e}", method.name()));
        }
    }
    drop(client);
    let mut fed = 0;
    while let Ok(rec) = rec_rx.try_recv() {
        pipeline.feed(rec, StreamId::Rpc);
        fed += 1;
    }
    let ready = pipeline.runtime.as_ref().map(|r| r.global.is_some() && r.rent.is_some() && r.fee_config.is_some()).unwrap_or(false);
    if !ready {
        return Err(format!("the start-up chain reads did not produce Global + Rent + FeeConfig ({fed} records)"));
    }
    // live (2026-09-21): the real nonce pool (values from chain) and a first blockhash, read
    // the same way and fed as records; a pool below two — or below the positions the cap allows
    // (review batch 8b) — is fatal before anything is sent
    if !cfg.mode.shadow {
        let (rec_tx, rec_rx) = std::sync::mpsc::sync_channel(8);
        let client = hft_bot::streams::rpc::RpcClient::new(&cfg.streams.backfill.url, key.clone(), Some(rec_tx)).map_err(|e| format!("{e}"))?;
        let nonces = cfg.nonce_pool_pubkeys().map_err(|e| e.to_string())?;
        for method in [hft_bot::streams::rpc::RpcMethod::GetMultipleAccounts { pubkeys: nonces }, hft_bot::streams::rpc::RpcMethod::GetLatestBlockhash] {
            let r = rt.block_on(async { client.call(&method, meter, (unix0, mono0)).await });
            if let Err(e) = r {
                return Err(format!("live start-up read {} failed: {e}", method.name()));
            }
        }
        drop(client);
        while let Ok(rec) = rec_rx.try_recv() {
            pipeline.feed(rec, StreamId::Rpc);
        }
        let r = pipeline.runtime.as_ref().expect("runtime");
        if !r.nonces_ready() {
            // review batch 8b (2026-10-04): two at least, and one for every position the cap allows
            let (installed, needed) = r.live_nonces();
            return Err(format!(
                "live: {installed} initialised nonce accounts with the hot key as authority, {needed} needed (two at least, and one for each position the effective risk.max_open_positions allows: a buy in flight holds one until its verdict) — run deploy/scripts/create_nonces.sh"
            ));
        }
        if r.live_blockhash().is_none() {
            return Err("live: getLatestBlockhash gave no blockhash".into());
        }
        eprintln!("live: {} nonce accounts installed, blockhash at slot {}", r.landing.nonces.slots.len(), r.live.blockhash.map(|(s, _)| s).unwrap_or(0));
    }
    if pipeline.runtime.as_ref().map(|r| r.shadow_key_funded).unwrap_or(false) {
        eprintln!("ALARM 4: the throw-away key holds lamports — NEVER FUND it; the run continues (SPEC §6.5)");
    }
    eprintln!("chain reads: pump Global + rent sysvar + FeeConfig + the shadow key's balance ({fed} kind-5 records, 4 credits)");
    Ok(RunOps { stop, kill: kill_handle, writer: writer_handle, sock, metrics: alarm_tx })
}

/// An advisory exclusive lock on `<dir>/.hft-bot.lock`, held by the returned `File` for as long as
/// the run lives (the kernel drops it when the process exits, however it exits).
/// `sched_setaffinity(0, {core})` for the calling thread.  `-1` → `Ok(None)` (no pinning); a
/// core outside the machine or a refused call → `Err`.  Linux only, like the out_dir lock.
fn pin_this_thread(core: i32) -> Result<Option<i32>, String> {
    if core < 0 {
        return Ok(None);
    }
    tools::core_is_online(core)?;
    let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::CPU_ZERO(&mut set);
        libc::CPU_SET(core as usize, &mut set);
    }
    let rc = unsafe { libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set) };
    if rc != 0 {
        return Err(format!("sched_setaffinity({core}) failed: {}", std::io::Error::last_os_error()));
    }
    Ok(Some(core))
}

fn lock_out_dir(dir: &Path) -> Result<std::fs::File, String> {
    use std::os::unix::io::AsRawFd;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(hft_bot::config::OUT_DIR_LOCK_FILE);
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    // LOCK_EX | LOCK_NB: fail immediately rather than queue behind the other run
    let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        return Err(format!("another hft-bot already holds {} — one process per out_dir (book.json, meter.json and the intent ids are shared state)", path.display()));
    }
    Ok(f)
}

fn record(args: RecordArgs) -> Result<ExitCode, String> {
    // rustls needs one crypto provider installed before the first TLS handshake (the scorer's
    // pattern, `scorer/Cargo.toml:16-17`)
    let _ = rustls::crypto::ring::default_provider().install_default();
    // the one JSON config, validated, before anything is created (SPEC §9.5, §9.6): it carries
    // the endpoints, the channel capacity, the silence thresholds, the credit budget, the file
    // retention and the read-only-tree guard on every output path
    let cfg = Config::load(&args.config).map_err(|e| e.to_string())?;
    cfg.validate().map_err(|e| e.to_string())?;
    cfg.prepare_dirs().map_err(|e| e.to_string())?;
    // the daily file layer, kept alive for the whole run (§9.7)
    let _log_guard = init_logging_with(Some(&cfg.paths.log_dir));
    let out = args.out.as_path();
    // the run directory is a CLI path: it passes the config's own guard (CLAUDE.md §0 —
    // `research/` and `study_archive/` are read-only)
    if hft_bot::config::is_forbidden_output_path(out) {
        return Err(format!("--out {} is inside a read-only tree (research/ or study_archive/)", out.display()));
    }
    // review J5 (2026-10-03): the brake files.  A drain leaves `<paths.out_dir>/KILL` behind, and
    // so do the bot's own stops (`seeded_in_use`, `guard_template_bug`, the stall watchdog);
    // nothing removed it, so the next LIVE run passed every check and bought nothing.  A live run
    // refuses to start while KILL or HALT is there, naming the file and its reason; a shadow run
    // starts, loudly — its would-be buys are skipped as `kill`
    if args.run_mode {
        for b in hft_bot::metrics::brakes_at_start(&cfg.paths.out_dir, cfg.mode.shadow)? {
            eprintln!(
                "WARNING: brake file {} is present ({}) — this SHADOW run starts {}: remove it to see the run's decisions act",
                b.path.display(),
                if b.reason.is_empty() { "no reason written" } else { b.reason.as_str() },
                if b.name == "HALT" { "HALTed (no buys, no sells)" } else { "KILLed (no new buys)" }
            );
        }
    }
    // Two `hft-bot run` processes must not share `paths.out_dir`: they allocate intent ids from
    // the same starting value, both write `book.json` / `meter.json`, and the meter counts both
    // subscriptions (`bot/BUILD_LOG.md`, 2026-09-19 — it happened).  An advisory `flock` on
    // `<out_dir>/.hft-bot.lock`, held for the whole run, makes the second process refuse.
    let _out_lock = lock_out_dir(&cfg.paths.out_dir)?;
    // review J4 (2026-10-03): which binary this is — the commit it was built from and its features
    eprintln!("hft-bot {} (build {})", hft_bot::BOT_VERSION, hft_bot::BUILD_UNIX);
    // review J2 + HI-8 (2026-10-03): the hot core is claimed here, before anything is created
    // (`cores::claim_hot_core`).  Its lock keeps a second bot — a companion shadow run beside the
    // live one — from pinning its spinning hot thread onto this bot's core: every pinned config
    // names the same `ops.hot_core`, and the out_dir lock above is per folder.  And the kernel's
    // isolated set is read: a LIVE run with `ops.require_pinning` refuses a core that is not
    // isolated; any other run is warned.  The guard lives until this function returns; the thread
    // itself pins further down, once every other thread has been spawned.  A core the machine
    // does not have is refused here too when the pin is required (it used to be found at the pin,
    // after the streams were up).
    if cfg.ops.require_pinning {
        tools::core_is_online(cfg.ops.hot_core).map_err(|e| format!("ops.require_pinning: ops.hot_core — {e}"))?;
    }
    let hot_core = hft_bot::cores::claim_hot_core(&hft_bot::cores::HotCoreArgs {
        core: cfg.ops.hot_core,
        require_pinning: cfg.ops.require_pinning,
        live: args.run_mode && !cfg.mode.shadow,
        out_dir: &cfg.paths.out_dir,
        lock_dir: Path::new(hft_bot::cores::CORE_LOCK_DIR),
        sysfs_cpu: Path::new(hft_bot::cores::SYSFS_CPU),
    })?;
    if let Some(iso) = hot_core.isolation.as_ref() {
        eprintln!("hot core: {}", iso.summary());
    }
    for w in &hot_core.warnings {
        eprintln!("WARNING: {w}");
    }
    // the raw shred feed's receive thread pins too (`streams.shreds.core`): the same lock, so it
    // never lands on a core another bot's pinned thread holds
    let _shred_core_lock = match u32::try_from(cfg.streams.shreds.core) {
        Ok(core) if cfg.streams.shreds.enabled => match hft_bot::cores::CoreLock::acquire(core, &cfg.paths.out_dir) {
            Ok(l) => Some(l),
            Err(e @ hft_bot::cores::CoreLockError::Held { .. }) => return Err(format!("streams.shreds.core — {e}")),
            Err(e) => {
                eprintln!("WARNING: streams.shreds.core — {e}; the receive thread pins without it");
                None
            }
        },
        _ => None,
    };
    let list_path = args.list.clone().unwrap_or_else(|| cfg.paths.follow_list.clone());
    let ws_url = args.ws_url.clone().unwrap_or_else(|| cfg.streams.ws.url.clone());
    let preconf_url = args.preconf_url.clone().unwrap_or_else(|| cfg.streams.preconf.url.clone());
    let channel_capacity = args.channel_capacity.unwrap_or(cfg.streams.channel_capacity);
    let record_keep = args.record_keep.unwrap_or(cfg.streams.record_keep);
    let preconf = args.preconf || cfg.streams.preconf.enabled;
    let duration_s = args.duration_s;

    let key = load_api_key()?;
    // live: the hot key's pubkey is needed by the LaserStream `own` filter before the runtime
    // exists; the keypair itself is read again (once) in `start_run_mode`
    #[cfg_attr(not(feature = "laserstream"), allow(unused_variables))]
    let hot_pubkey = if cfg.mode.shadow {
        solana_signer::Signer::pubkey(&hft_bot::landing::shadow_keypair(&cfg.shadow_seed().map_err(|e| e.to_string())?))
    } else {
        solana_signer::Signer::pubkey(&cfg.hot_keypair().map_err(|e| e.to_string())?)
    };
    // §9.5: the effective config, with the key and the shadow seed redacted, before anything runs
    match cfg.write_effective(Some(key.expose())) {
        Ok(p) => eprintln!("config → {}", p.display()),
        Err(e) => return Err(e.to_string()),
    }
    let clock = LiveClock::new();
    let (unix0, mono0) = clock.stamp();
    let stamp = stamp_utc(unix0);
    let run_id = unix0 / 1_000_000_000;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let list = ListSnapshot::load(&list_path, unix0).map_err(|e| e.to_string())?;
    eprintln!("list {} entries ({} wallets, {} creators) sha256 {}", list.len(), list.n_wallets(), list.n_creators(), list.sha256_hex());
    // review batch 8 (2026-10-04): what the list carries of the scorer's arrival hints — the
    // third the rows and the landing report split by (resolved as the rows resolve it: through
    // the engine's bounds when the list sends a share alone), the arrival score, the side
    // wallets by identity.  A list written before the scorer carried them says so plainly
    let hint_bounds = EngineConfig::load(&cfg.paths.engine_json).ok().and_then(|e| e.landing.guard_rule.and_then(|r| r.tercile_bounds));
    eprintln!("list hints: {}", list.hint_counts(hint_bounds.as_ref()).summary());
    // review batch 9 (2026-10-04): which paper arms this run values beside the bot's own exit
    eprintln!("paper arms: {}", cfg.paper.summary());
    // review G1 / J1 (2026-10-03): the list's age counts from the scorer's own `generated_at`
    // (`ListSnapshot::age_s`), not from this load — shown at start, and a list already past
    // `list.max_age_s` is called out: every new BUY is refused (`list_stale`) until a rewrite
    let list_age_s = list.age_s(unix0);
    eprintln!(
        "list generated_at {} — {list_age_s} s old at start (list.max_age_s {}){}",
        if list.generated_at.is_empty() { "-" } else { list.generated_at.as_str() },
        cfg.list.max_age_s,
        if list.generated_unix_ns.is_none() { "; no parseable generated_at: the age counts from this load" } else { "" }
    );
    if args.run_mode && list_age_s > cfg.list.max_age_s {
        eprintln!("WARNING: the follow list {} is {list_age_s} s old, past list.max_age_s {}: every new BUY is refused (list_stale) until the scorer rewrites it", list_path.display(), cfg.list.max_age_s);
    }
    let pre_role = if cfg.streams.preconf.wallets_only { Some(hft_bot::list::Role2::Wallet) } else { None };
    let pre_classes = cfg.streams.preconf.classes.clone();
    let addresses = list.addresses_filtered(pre_role, &pre_classes);
    if pre_role.is_some() || !pre_classes.is_empty() {
        eprintln!("preconf: {} of {} addresses (wallets_only {}, classes {:?})", addresses.len(), list.len(), cfg.streams.preconf.wallets_only, pre_classes);
    }
    let handle = ListHandle::new(list.clone());

    // DECISIONS 44: the program list is a config key, pump.fun alone by default — PumpSwap was
    // ~5× pump.fun on this feed and would put the run at ~6.9 M credits a day
    let ws_include = cfg.streams.ws.include().map_err(|e| e.to_string())?;
    eprintln!("ws programs: {}", cfg.streams.ws.programs.join(", "));
    let ws_feed = Feed::Transactions { include: ws_include.clone(), commitment: "processed".into() };
    let ws_request = ws_feed.request();
    let frames_dir = out.join("frames");
    // 2026-09-22 (pre-flight audit): `streams.ws.enabled` was parsed and never honoured — the
    // WebSocket firehose always ran, a second copy of the backbone's bytes at ~47k credits/h.
    // In run mode with LaserStream on it is optional; `record` mode (no runtime) keeps it, since
    // the recorder-only path has no other source of truth.
    let ws_enabled = cfg.streams.ws.enabled || !args.run_mode || !cfg.streams.laserstream.enabled;
    if !ws_enabled {
        eprintln!("websocket: OFF (streams.ws.enabled = false; LaserStream is the backbone)");
    }
    let ws_rec = if ws_enabled {
        Some(Recorder::spawn(&frames_dir, StreamId::Ws, header(StreamId::Ws, run_id, &ws_url, &ws_request, &list), channel_capacity, record_keep).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let ws_handle = ws_rec.as_ref().map(|r| r.handle());

    // the credit meter carries its lifetime totals across restarts (SPEC §3.5): one file in the
    // config's out_dir, not in the run directory
    let meter_path = cfg.paths.out_dir.join("meter.json");
    let meter = Arc::new(CreditMeter::load(&meter_path).unwrap_or_default());
    let carried = meter.lifetime_total();
    if carried > 0.0 {
        eprintln!("credit meter: {carried:.1} credits carried over from {}", meter_path.display());
    }
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| e.to_string())?;
    // 2026-10-03 (DECISIONS 91): each trigger feed reads its socket on a runtime of its own — one
    // worker thread — so a backbone burst (a LaserStream catch-up after a reconnect is thousands
    // of updates at once) never sits in front of a pre-confirmation frame on a shared worker.
    // The runtimes live until this function returns.
    let trigger_rt = |name: &str| tokio::runtime::Builder::new_multi_thread().worker_threads(1).thread_name(name).enable_all().build().map_err(|e| format!("{name} runtime: {e}"));
    let rt_preconf = if preconf { Some(trigger_rt("rt-preconf")?) } else { None };
    let rt_preproc = if cfg.streams.preprocessed.enabled { Some(trigger_rt("rt-preproc")?) } else { None };
    let silence_warn = Duration::from_secs(cfg.streams.silence_warn_s);
    let silence_reconnect = Duration::from_secs(cfg.streams.silence_reconnect_s);
    let extra = if cfg.streams.ws.slot_clock { vec![hft_bot::streams::ws::slot_subscribe_request(2)] } else { Vec::new() };
    let ws_cfg = WsSourceCfg { url: ws_url.clone(), feed: ws_feed, channel_capacity, silence_warn, silence_reconnect, dynamic: None, extra_requests: extra };
    let mut source: Option<LiveWsSource> = if ws_enabled { Some(LiveWsSource::spawn(rt.handle(), ws_cfg, key.clone(), clock, meter.clone())) } else { None };

    // the optional pre-confirmation feed: its own recorder and source, merged by arrival time.
    // Its `accountInclude` is the follow list, so it is re-read at every connect from a shared
    // `DynamicInclude` and a list change ends the session (§3.2, and the deviation below).
    let mut preconf_src: Option<(LiveWsSource, Recorder)> = None;
    let mut dynamic: Option<Arc<DynamicInclude>> = None;
    if preconf {
        // review A7 / G2 (2026-10-03): Helius reads an empty `signerInclude` / `accountInclude`
        // as no constraint — every signer's pump buys at 10 credits a message.  An empty list is
        // never subscribed: the source starts and waits, unconnected, for the first reload with
        // an address (the scorer writes an empty list right after a restart on an old state; its
        // next round fills it).  The run itself starts: the backbone, the book and the exits need
        // no list, and a list with no address has no trigger to act on anyway.
        if addresses.is_empty() {
            eprintln!(
                "WARNING preconf: the follow list ({} entries; wallets_only {}, classes {:?}) leaves no address to subscribe — the feed stays UNSUBSCRIBED until a reload brings one",
                list.len(),
                cfg.streams.preconf.wallets_only,
                pre_classes
            );
        }
        let d = Arc::new(DynamicInclude::new(addresses.clone()));
        // every name checked (`config::programs_of`): an unknown one used to be dropped silently
        let (required, any, exclude) = cfg.streams.preconf.preconf_filters().map_err(|e| e.to_string())?;
        if !required.is_empty() {
            eprintln!("preconf: accountRequired {:?}", cfg.streams.preconf.require_programs);
        }
        if cfg.streams.preconf.match_signer {
            eprintln!("preconf: the list goes out as signerInclude (only transactions a listed address signed)");
        }
        if !any.is_empty() {
            eprintln!("preconf: accountInclude {:?} (and only these: a buy or a launch)", cfg.streams.preconf.require_any);
        }
        if !exclude.is_empty() {
            eprintln!("preconf: accountExclude {:?}", cfg.streams.preconf.exclude);
        }
        let feed = Feed::Preconf { include: addresses.clone(), regions: cfg.streams.preconf.regions.clone(), include_bam: cfg.streams.preconf.include_bam, required, by_signer: cfg.streams.preconf.match_signer, any, exclude };
        let req = feed.request_dynamic(&addresses, &[]).unwrap_or_else(|| "(not subscribed: the follow list leaves no address)".into());
        let rec = Recorder::spawn(&frames_dir, StreamId::Preconf, header(StreamId::Preconf, run_id, &preconf_url, &req, &list), channel_capacity, record_keep).map_err(|e| e.to_string())?;
        // the preconf feed is not continuous: only a missing pong reconnects (SPEC §3.2)
        let cfg_pre = WsSourceCfg { url: preconf_url.clone(), feed, channel_capacity, silence_warn: silence_reconnect, silence_reconnect, dynamic: Some(d.clone()), extra_requests: Vec::new() };
        let handle = rt_preconf.as_ref().map(|r| r.handle()).unwrap_or(rt.handle());
        let src = LiveWsSource::spawn(handle, cfg_pre, key.clone(), clock, meter.clone());
        preconf_src = Some((src, rec));
        dynamic = Some(d);
    }

    // the shred tier, decoded by Helius (2026-10-03, DECISIONS 91): `preprocessedSubscribe` on
    // the follow list — every leader's slot, no outcome, 0.1 credits a message.  Its list is its
    // own `DynamicInclude` (it may be narrowed differently from the pre-confirmation one).
    let mut preproc_src: Option<(LiveWsSource, Recorder)> = None;
    let mut preproc_dynamic: Option<Arc<DynamicInclude>> = None;
    let preproc_role = if cfg.streams.preprocessed.wallets_only { Some(hft_bot::list::Role2::Wallet) } else { None };
    if let Some(rt_p) = rt_preproc.as_ref() {
        let pc = &cfg.streams.preprocessed;
        let include = list.addresses_filtered(preproc_role, &pc.classes);
        let required = pc.programs().map_err(|e| e.to_string())?;
        let exclude = pc.excluded().map_err(|e| e.to_string())?;
        // review A7 / G2 (2026-10-03): an empty `accountInclude` beside `accountRequired [pump]`
        // is every pump transaction at 0.1 credits each.  An empty list is never subscribed: the
        // source waits, unconnected, for a reload with an address (the rule that used to refuse
        // only a list AND a program list both empty is this one now)
        if include.is_empty() {
            eprintln!(
                "WARNING preprocessed: the follow list ({} entries; wallets_only {}, classes {:?}) leaves no address to subscribe — the feed stays UNSUBSCRIBED until a reload brings one",
                list.len(),
                pc.wallets_only,
                pc.classes
            );
        }
        eprintln!("preprocessed: {} of {} addresses as accountInclude, accountRequired {:?}, accountExclude {:?} → {}", include.len(), list.len(), pc.require_programs, pc.exclude, pc.url);
        let d = Arc::new(DynamicInclude::new(include.clone()));
        let feed = Feed::Preprocessed { include: include.clone(), required, exclude };
        let req = feed.request_dynamic(&include, &[]).unwrap_or_else(|| "(not subscribed: the follow list leaves no address)".into());
        let rec = Recorder::spawn(&frames_dir, StreamId::Preproc, header(StreamId::Preproc, run_id, &pc.url, &req, &list), channel_capacity, record_keep).map_err(|e| e.to_string())?;
        let cfg_p = WsSourceCfg { url: pc.url.clone(), feed, channel_capacity, silence_warn: silence_reconnect, silence_reconnect, dynamic: Some(d.clone()), extra_requests: Vec::new() };
        let src = LiveWsSource::spawn(rt_p.handle(), cfg_p, key.clone(), clock, meter.clone());
        preproc_src = Some((src, rec));
        preproc_dynamic = Some(d);
    }

    // the shred tier, raw (2026-10-03, DECISIONS 91): Helius Shred Delivery over UDP, deshredded
    // on a thread of its own (`streams/shred`).  The follow list reaches its filter through a
    // handle the reloader swaps; the leaders for the signature check come from the RPC.
    let mut shred_src: Option<(LiveShredSource, Recorder)> = None;
    let mut shred_list: Option<Arc<ListHandle>> = None;
    // the raw feed's copy of the decision thread's mutes (it has no subscription to change)
    let mut shred_mutes: Option<Arc<DynamicInclude>> = None;
    let mut shred_refresher: Option<tokio::task::JoinHandle<()>> = None;
    if cfg.streams.shreds.enabled {
        let sc = &cfg.streams.shreds;
        let bind = sc.bind_addr().map_err(|e| e.to_string())?;
        let verify = if sc.verifies_leader().map_err(|e| e.to_string())? { Verify::Leader } else { Verify::Off };
        let leaders = Arc::new(LeaderSchedule::new());
        if verify == Verify::Leader {
            // the first window before the first datagram: without one every shred is dropped
            let client = hft_bot::streams::rpc::RpcClient::new(&cfg.streams.backfill.url, key.clone(), None).map_err(|e| e.to_string())?;
            match rt.block_on(hft_bot::streams::shred::leaders::refresh_once(&client, &meter, &clock, &leaders)) {
                Ok((start, n)) => eprintln!("shreds: leaders of slots {start}..{} loaded", start + n as u64),
                Err(e) => eprintln!("WARN shreds: the leader window could not be loaded ({e}); shreds are dropped until a refresh succeeds"),
            }
        } else {
            eprintln!("WARN shreds: verify = off — datagrams are taken without the leader's signature (a private link or a capture only)");
        }
        let lh = Arc::new(ListHandle::new(list.clone()));
        let shred_role = if sc.wallets_only { Some(hft_bot::list::Role2::Wallet) } else { None };
        let mutes = Arc::new(DynamicInclude::new(list.addresses_filtered(shred_role, &sc.classes)));
        let scfg = ShredSourceCfg {
            bind,
            allowed_sources: sc.sources().map_err(|e| e.to_string())?,
            deshred: DeshredCfg { verify, max_slots: sc.max_slots, shred_version: sc.shred_version, recover_after_ns: sc.recover_after_us.saturating_mul(1_000) },
            verify_tx_signature: sc.verify_tx_signature,
            required_programs: sc.programs().map_err(|e| e.to_string())?,
            role: shred_role,
            classes: sc.classes.clone(),
            match_all: false,
            core: sc.core,
            rcvbuf_bytes: sc.rcvbuf_bytes,
            busy_spin: sc.busy_spin,
            channel_capacity,
            silence_warn,
            exclude: sc.excluded().map_err(|e| e.to_string())?,
            muted: Some(mutes.clone()),
        };
        let about = format!("shred delivery: verify {} · tx signature {} · require {:?} · exclude {:?} · wallets_only {} · classes {:?} · allowed_sources {:?}", sc.verify, sc.verify_tx_signature, sc.require_programs, sc.exclude, sc.wallets_only, sc.classes, sc.allowed_sources);
        let rec = Recorder::spawn(&frames_dir, StreamId::Shred, header(StreamId::Shred, run_id, &format!("udp://{bind}"), &about, &list), channel_capacity, record_keep).map_err(|e| e.to_string())?;
        let src = LiveShredSource::spawn(scfg, lh.clone(), leaders.clone(), clock).map_err(|e| format!("streams.shreds.bind {bind}: {e}"))?;
        let granted = src.report().rcvbuf_bytes;
        eprintln!("shreds: listening on udp://{} — receive buffer {granted} bytes granted, {} asked{}", src.local_addr, sc.rcvbuf_bytes, if granted < sc.rcvbuf_bytes { " (raise net.core.rmem_max: deploy/VPS_RUNBOOK.md §13)" } else { "" });
        if verify == Verify::Leader {
            shred_refresher = Some(hft_bot::streams::shred::leaders::spawn_refresher(
                rt.handle(),
                hft_bot::streams::shred::leaders::RefreshArgs { url: cfg.streams.backfill.url.clone(), key: key.clone(), meter: meter.clone(), clock, sched: leaders, stop: src.stop_flag(), every: Duration::from_secs(sc.leader_refresh_s) },
            ));
        }
        shred_src = Some((src, rec));
        shred_list = Some(lh);
        shred_mutes = Some(mutes);
    }
    if cfg.streams.shreds.enabled || cfg.streams.preprocessed.enabled {
        let cells_on = cfg.streams.act_without_outcome.cells_on();
        if !cells_on.is_empty() {
            let cells: Vec<&str> = cells_on.iter().map(|c| c.key()).collect();
            eprintln!("shred tier: a copy with no outcome DECIDES in {} (streams.act_without_outcome) — one unconfirmed trigger per lead; a lead is held back {} slots after one the backbone never confirmed", cells.join(", "), cfg.streams.unconfirmed_suspend_slots);
        } else {
            eprintln!("shred tier: measured only — a shred copy carries no outcome, so the decision waits for the first copy that does (streams.act_without_outcome = false)");
        }
    }

    // the LaserStream backbone (SPEC §3.2), wired 2026-09-21: its own recorder and source, merged
    // by arrival time like the other two.  `from_slot` is None on a cold start (head of the
    // stream); a reconnect inside the run replays from the highest slot seen (`laser.rs`).
    #[cfg(feature = "laserstream")]
    let mut laser_src: Option<(hft_bot::streams::laser::LiveLaserSource, Recorder)> = None;
    #[cfg(feature = "laserstream")]
    if cfg.streams.laserstream.enabled {
        use hft_bot::streams::laser::{LaserCfg, LiveLaserSource};
        use yellowstone_grpc_proto::prelude::CommitmentLevel;
        let lcfg = LaserCfg {
            endpoint: cfg.streams.laserstream.url.clone(),
            // 2026-09-22 00:25Z: the SAME program list the WebSocket used (`streams.ws.programs`,
            // pump.fun only by default) — PumpSwap was hard-coded in beside it and is ~5× pump's
            // volume (DECISIONS 44): the first Professional minutes metered 180k credits/h on the
            // backbone alone.  Nothing live reads PumpSwap transactions (the AMM exit is not built;
            // our own transactions arrive on the `own` filter whatever program they touch).
            programs: ws_include.clone(),
            commitment: CommitmentLevel::Processed,
            channel_capacity,
            from_slot: None,
            // live mode (2026-09-21): our own transactions (failed included), the nonce
            // accounts and the per-slot block meta ride the same connection
            own: if cfg.mode.shadow { None } else { Some(hot_pubkey) },
            nonce_accounts: if cfg.mode.shadow { Vec::new() } else { cfg.nonce_pool_pubkeys().map_err(|e| e.to_string())? },
            blocks_meta: !cfg.mode.shadow,
            curves: !cfg.mode.shadow,
        };
        let req = format!("{:?}", lcfg.request(None));
        let rec = Recorder::spawn(&frames_dir, StreamId::Laser, header(StreamId::Laser, run_id, &lcfg.endpoint, &req, &list), channel_capacity, record_keep).map_err(|e| e.to_string())?;
        // review A5 (2026-10-03): after a reconnect the replay's triggers are voided through the
        // server's head, read once per reconnect on the backfill endpoint (`getSlot`, 1 credit)
        let src = LiveLaserSource::spawn_with_head(rt.handle(), lcfg, key.clone(), clock, meter.clone(), Some(&cfg.streams.backfill.url));
        laser_src = Some((src, rec));
        eprintln!("laserstream: enabled → {}", cfg.streams.laserstream.url);
    }
    #[cfg(not(feature = "laserstream"))]
    if cfg.streams.laserstream.enabled {
        eprintln!("WARN streams.laserstream.enabled is true but this binary was built without --features laserstream; the backbone is OFF");
    }

    let mut pipeline = Pipeline::new(out, &stamp, handle).map_err(|e| e.to_string())?;
    if let Some(h) = ws_handle {
        pipeline.set_recorder(StreamId::Ws, h);
    }
    pipeline.set_status_interval_s(cfg.ops.status_interval_s);
    // §7.6 / §7.5: their OWN cadences, not the status interval
    pipeline.set_ops_intervals_s(cfg.ops.book_checkpoint_interval_s, cfg.ops.orphan_sweep_interval_s);
    pipeline.set_outcome_rule(cfg.streams.act_without_outcome, cfg.streams.unconfirmed_suspend_slots);
    // the mute acts on the two billed trigger subscriptions; the raw shred feed is flat-rate
    pipeline.set_mute(cfg.streams.mute_after_unconfirmed, cfg.streams.mute_window_slots, dynamic.iter().chain(preproc_dynamic.iter()).chain(shred_mutes.iter()).cloned().collect());
    pipeline.set_meter(meter.clone(), cfg.streams.credit_budget);
    // the lookup-table cache (DECISIONS 46) and the drift alarm (49(a), 50(e))
    match pipeline.set_alt(&cfg.alt) {
        Ok(n) if n > 0 => eprintln!("alt cache: {n} tables seeded from {:?}", cfg.alt.seed_path),
        Ok(_) => {}
        Err(e) => return Err(format!("alt.seed_path could not be read: {e}")),
    }
    pipeline.set_drift(cfg.drift.clone(), out);
    if let Some(src) = source.as_ref() {
        pipeline.set_stream_stats(StreamId::Ws, src.stats.clone());
    }
    if let Some((s, rec)) = preconf_src.as_ref() {
        pipeline.set_recorder(StreamId::Preconf, rec.handle());
        pipeline.set_stream_stats(StreamId::Preconf, s.stats.clone());
    }
    #[cfg(feature = "laserstream")]
    if let Some((s, rec)) = laser_src.as_ref() {
        pipeline.set_recorder(StreamId::Laser, rec.handle());
        pipeline.set_stream_stats(StreamId::Laser, s.stats.clone());
    }
    if let Some((s, rec)) = preproc_src.as_ref() {
        pipeline.set_recorder(StreamId::Preproc, rec.handle());
        pipeline.set_stream_stats(StreamId::Preproc, s.stats.clone());
    }
    if let Some((s, rec)) = shred_src.as_ref() {
        pipeline.set_recorder(StreamId::Shred, rec.handle());
        pipeline.set_stream_stats(StreamId::Shred, s.stats.clone());
        pipeline.set_shred_report(s.report.clone());
    }
    // the list snapshot record first (SPEC §3.3: at start and on every reload)
    pipeline.record(pipeline.list_record(unix0, mono0));

    // ---- the run mode's own start-up order (SPEC §9.6, steps 2, 4, 5, 6)
    let mut ops: Option<RunOps> = None;
    if args.run_mode {
        let o = start_run_mode(&cfg, out, &stamp, run_id, &mut pipeline, &rt, &meter, &key, unix0, mono0, clock)?;
        ops = Some(o);
    }

    #[allow(unused_mut)]
    let mut stops: Vec<Arc<AtomicBool>> = source.as_ref().map(|s| s.stop_flag()).into_iter().chain(preconf_src.as_ref().map(|(s, _)| s.stop_flag())).collect();
    #[cfg(feature = "laserstream")]
    if let Some((s, _)) = laser_src.as_ref() {
        stops.push(s.stop_flag());
    }
    if let Some((s, _)) = preproc_src.as_ref() {
        stops.push(s.stop_flag());
    }
    if let Some((s, _)) = shred_src.as_ref() {
        stops.push(s.stop_flag());
    }
    let signalled = Arc::new(AtomicBool::new(false));
    let credit_stop = Arc::new(AtomicBool::new(false));
    let exposure = pipeline.runtime.as_ref().map(|r| r.live_exposure.clone()).unwrap_or_default();
    let drain = Drain { out_dir: cfg.paths.out_dir.clone(), exposure, drain_s: if cfg.mode.shadow { 0 } else { cfg.ops.drain_s } };
    spawn_signal_handler(&rt, stops.clone(), signalled.clone(), drain.clone());
    let watchdog = spawn_watchdog(WatchdogArgs {
        duration_s,
        budget: cfg.streams.credit_budget,
        meter: meter.clone(),
        meter_path: meter_path.clone(),
        stops: stops.clone(),
        credit_stop: credit_stop.clone(),
        drain,
    });
    // the follow-list reloader (SPEC §3.3, §9.6): the scorer rewrites the file every report
    // round.  A CHANGED list enters the pipeline as a kind-6 record and it is the record that
    // swaps the snapshot (`ingest::on_list`), so the live run and its replay swap at the same
    // point in the stream.
    let (injector, inject_rx) = inject_channel();
    let reload_failures = Arc::new(AtomicU64::new(0));
    let list_empty_refusals = Arc::new(AtomicU64::new(0));
    let reloader = spawn_list_reloader(ReloadArgs {
        wallets_only: cfg.streams.preconf.wallets_only,
        classes: cfg.streams.preconf.classes.clone(),
        path: list_path.clone(),
        poll: Duration::from_secs(cfg.list.reload_poll_s.max(1)),
        sha0: list.sha256_hex(),
        clock,
        injector: injector.clone(),
        dynamic: dynamic.clone(),
        preproc: preproc_dynamic.clone().map(|d| (d, cfg.streams.preprocessed.wallets_only, cfg.streams.preprocessed.classes.clone())),
        shred_list: shred_list.clone(),
        shred_mutes: shred_mutes.clone().map(|d| (d, cfg.streams.shreds.wallets_only, cfg.streams.shreds.classes.clone())),
        stops: stops.clone(),
        failures: reload_failures.clone(),
        empty_refusals: list_empty_refusals.clone(),
        alarms: ops.as_ref().map(|o| o.metrics.clone()),
    });
    // the leader → region map (step 3A part 3, `leader_map.rs`): read once here and fed as a
    // kind-4 record — the record is what installs it, live and on replay — then re-read by its
    // own poller whenever the file changes (`bot/scripts/ops/leader_regions.py` rewrites it daily)
    let leader_reloader = match (args.run_mode && cfg.landing.burst_buys, cfg.landing.leader_map_path.as_ref()) {
        (true, Some(path)) => {
            match hft_bot::leader_map::LeaderMap::load(path) {
                Ok(map) => {
                    eprintln!("leader map: {} identities placed from {} ({}, {} skipped)", map.len(), path.display(), tools::leader_map_age_text(&map, unix0), map.skipped);
                    // review E-09 (2026-10-03): past 48 h the runtime treats the map as absent
                    // (`Runtime::rebuild_slot_regions`, on the record clock); the record is fed
                    // all the same — it is the runtime that judges, live and on replay
                    if map.is_stale(unix0) {
                        eprintln!(
                            "WARNING: the leader map {} is older than {} h: it is treated as ABSENT — every leader-region copy falls back to its path's own relay until bot/scripts/ops/leader_regions.py rewrites it (hft-leader-regions.service)",
                            path.display(),
                            hft_bot::leader_map::LEADER_MAP_MAX_AGE_S / 3_600
                        );
                    }
                    pipeline.feed(Record::control(unix0, mono0, &map.to_control()), StreamId::Rpc);
                }
                Err(e) => eprintln!("WARN leader map not loaded ({e}); every leader-region copy falls back to its relay until the file appears"),
            }
            let inj = injector.clone();
            Some(hft_bot::leader_map::spawn_reloader(path.clone(), Duration::from_secs(cfg.list.reload_poll_s.max(1)), stops.clone(), move |m| {
                inj.push_with(&clock, |u, mn| Record::control(u, mn, &m.to_control()))
            }))
        }
        _ => None,
    };
    // the lookup-table fetcher (DECISIONS 46(f)), off the hot path and only in run mode (a bare
    // `record` run has no chain reads and its replay must stay self-contained)
    let alt_fetcher = if args.run_mode && cfg.alt.enabled {
        let (want_tx, want_rx) = std::sync::mpsc::sync_channel(256);
        pipeline.detector.alt.set_want_sender(want_tx);
        Some(spawn_alt_fetcher(AltFetchArgs {
            want: want_rx,
            handle: rt.handle().clone(),
            url: cfg.streams.backfill.url.clone(),
            key: key.clone(),
            meter: meter.clone(),
            clock,
            injector: injector.clone(),
            interval: Duration::from_secs(cfg.alt.refresh_s.max(1)),
            batch: cfg.alt.batch.clamp(1, 100),
            stops: stops.clone(),
            fetch_failures: pipeline.detector.alt.fetch_failures.clone(),
        }))
    } else {
        None
    };
    // the live chain reader (2026-09-21, `runtime/live.rs`): the runtime's reads leave on a
    // channel, the thread performs them, every request/response pair returns as a kind-5
    // record through the injector — recorded, replayable, off the hot path
    let stall_watchdog = if args.run_mode && !cfg.mode.shadow {
        // 2026-10-03 (DECISIONS 91): the BACKBONE feeds only.  The watchdog exists to keep the
        // slot boundary — the exit loop — running when the feed that drives it goes silent; a
        // pre-confirmation frame or a shred record is not a boundary, so counting it as life
        // would hide exactly the stall the watchdog is for.
        let mut srcs: Vec<Arc<hft_bot::streams::ws::WsStats>> = Vec::new();
        if let Some(src) = source.as_ref() {
            srcs.push(src.stats.clone());
        }
        #[cfg(feature = "laserstream")]
        if let Some((l, _)) = laser_src.as_ref() {
            srcs.push(l.stats.clone());
        }
        Some(spawn_stall_watchdog(StallArgs {
            sources: srcs,
            exposure: pipeline.runtime.as_ref().map(|r| r.live_exposure.clone()).unwrap_or_default(),
            injector: injector.clone(),
            clock,
            out_dir: cfg.paths.out_dir.clone(),
            stall_s: cfg.ops.stall_s,
            stops: stops.clone(),
            alarms: ops.as_ref().map(|o| o.metrics.clone()),
        }))
    } else {
        None
    };
    // a shadow burst run that follows the leader needs the reader too: its one read is the
    // slot-leader window (`getSlotLeaders`, 1 credit every `landing.slot_leaders_refresh_s`)
    let burst_follows_leader = pipeline.runtime.as_ref().and_then(|r| r.cfg.burst.as_ref()).map(|b| b.has_leader_path()).unwrap_or(false);
    // ... and a run whose engine fee rule polls the estimate (step 3B): `getPriorityFeeEstimate`
    // every `landing.fee_estimate_poll_ms`, 1 credit a call
    let fee_rule_polls = pipeline.runtime.as_ref().and_then(|r| r.engine.landing.priority_fee_rule.as_ref()).map(|f| f.polls_estimate()).unwrap_or(false);
    let chain_reader = if args.run_mode && (!cfg.mode.shadow || burst_follows_leader || fee_rule_polls) {
        let (jobs_tx, jobs_rx) = std::sync::mpsc::sync_channel(256);
        if let Some(rt_) = pipeline.runtime.as_mut() {
            rt_.chain_reads = Some(jobs_tx);
        }
        Some(spawn_chain_reader(ChainReaderArgs {
            jobs: jobs_rx,
            handle: rt.handle().clone(),
            url: cfg.streams.backfill.url.clone(),
            key: key.clone(),
            meter: meter.clone(),
            clock,
            injector: injector.clone(),
            stops: stops.clone(),
            failures: Arc::new(AtomicU64::new(0)),
        }))
    } else {
        None
    };
    eprintln!("recording {duration_s} s → {} (frames in {}); triggers in {}", out.display(), frames_dir.display(), pipeline.log_path.display());

    let never = AtomicBool::new(false);
    // the hot path (decode → decide → sign → send) is THIS thread: pin it to `ops.hot_core` when
    // the box has one (CLAUDE.md §3.3 "a pinned core"; -1 = no pinning, the laptop).  The
    // sources, the recorder, the writer and the chain reader stay on the other cores.
    // `hot_core.pin` is false when no core is named or when another bot holds the core and
    // `ops.require_pinning` is off (said at start): this run then yields instead of spinning
    let pin = if hot_core.pin { pin_this_thread(cfg.ops.hot_core) } else { Ok(None) };
    let pinned = match pin {
        Ok(Some(core)) => {
            eprintln!("hot path pinned to core {core}");
            true
        }
        Ok(None) => false,
        Err(e) if cfg.ops.require_pinning => return Err(format!("ops.require_pinning: {e}")),
        Err(e) => {
            eprintln!("WARN hot path not pinned: {e}");
            false
        }
    };
    {
        // one consumer, every source read as it arrives (step 3C, 2026-09-30: no settle hold);
        // two present heads go out in `recv_mono_ns` order — the replay's own key
        let mut live: Vec<&mut dyn TryNextSource> = Vec::new();
        if let Some(src) = source.as_mut() {
            live.push(src);
        }
        if let Some((pre, _)) = preconf_src.as_mut() {
            live.push(pre);
        }
        #[cfg(feature = "laserstream")]
        if let Some((las, _)) = laser_src.as_mut() {
            live.push(las);
        }
        if let Some((pp, _)) = preproc_src.as_mut() {
            live.push(pp);
        }
        if let Some((sh, _)) = shred_src.as_mut() {
            live.push(sh);
        }
        // spinning is for the isolated core only: an unpinned consumer yields, then sleeps
        let idle = if pinned { IdleWait::Spin } else { IdleWait::Yield };
        let mut merged = MergedLive::with_injector(live, Some(inject_rx), idle);
        pipeline.set_merge_stats(merged.stats());
        eprintln!("merge: no hold; idle policy {idle:?}");
        pipeline.run(&mut merged, &never);
    }
    let fatal = source.as_ref().map(|s| s.stats.fatal.load(Ordering::Relaxed)).unwrap_or(false);
    pipeline.drop_recorders();
    let ws_summary = ws_rec.map(|r| r.close());
    let pre_summary = preconf_src.map(|(s, r)| {
        let f = s.stats.fatal.load(Ordering::Relaxed);
        (r.close(), f)
    });
    #[cfg(feature = "laserstream")]
    let laser_summary = laser_src.map(|(s, r)| {
        let f = s.stats.fatal.load(Ordering::Relaxed);
        let highest = s.highest_slot.load(Ordering::Relaxed);
        let heads = (s.stats.head_reads.load(Ordering::Relaxed), s.stats.head_read_failures.load(Ordering::Relaxed));
        (r.close(), f, highest, s.stats.health(), heads)
    });
    // the default build's stand-in for the tuple above, named so the annotation stays inside
    // clippy's `type_complexity` (the head-read pair of review A5 took it past the limit; the
    // default build's clippy was first run in batch 3b)
    #[cfg(not(feature = "laserstream"))]
    type LaserSummary = (serde_json::Value, bool, u64, serde_json::Value, (u64, u64));
    #[cfg(not(feature = "laserstream"))]
    let laser_summary: Option<LaserSummary> = None;
    let preproc_summary = preproc_src.map(|(s, r)| {
        let f = s.stats.fatal.load(Ordering::Relaxed);
        (r.close(), f, s.stats.health())
    });
    let shred_summary = shred_src.map(|(mut s, r)| {
        s.join();
        (r.close(), s.report())
    });
    if let Some(h) = shred_refresher {
        h.abort();
    }
    if let Some(t) = source.as_mut().and_then(|s| s.take_task()) {
        rt.block_on(async { let _ = tokio::time::timeout(Duration::from_secs(5), t).await; });
    }
    // the book, the nonces and both logs hit the disk FIRST — before the helper threads are
    // joined.  The follow-list reloader sleeps up to `list.reload_poll_s` (60 s by default)
    // between stop checks, and nothing about the run's state may wait on it.
    let runtime_summary = match pipeline.runtime.as_mut() {
        Some(r) => {
            // the last checkpoint AND the writer thread drained and joined, so every byte is on
            // the disk before the counters and the summary are written (§7.6)
            r.finish_writes();
            Some(serde_json::to_value(&r.counters).unwrap_or_default())
        }
        None => None,
    };
    let _ = watchdog.join();
    let _ = reloader.join();
    if let Some(h) = leader_reloader {
        let _ = h.join();
    }
    if let Some(h) = alt_fetcher {
        let _ = h.join();
    }
    if let Some(h) = chain_reader {
        let _ = h.join();
    }
    if let Some(h) = stall_watchdog {
        let _ = h.join();
    }
    let mut socket_path = String::new();
    if let Some(o) = ops.take() {
        // the poller and the socket writer stop with the run; neither may outlive it
        o.stop.store(true, Ordering::Relaxed);
        socket_path = o.sock.display().to_string();
        let _ = o.kill.join();
        let _ = o.writer.join();
    }
    let counters_path = pipeline.write_counters(out).map_err(|e| e.to_string())?;
    // the lifetime meter first (it is the one that must survive), then the run's own copy
    if let Err(e) = meter.save(&meter_path) {
        eprintln!("WARN meter {}: {e}", meter_path.display());
    }
    let _ = meter.save(&out.join("meter.json"));
    let credit_stopped = credit_stop.load(Ordering::Relaxed);
    if credit_stopped {
        eprintln!("CREDIT STOP: lifetime {:.1} credits reached the budget of {}", meter.lifetime_total(), cfg.streams.credit_budget);
    }
    let summary = serde_json::json!({
        "stamp": stamp,
        "run_id": run_id,
        "duration_s": duration_s,
        "config": args.config.display().to_string(),
        "ws": source.as_ref().map(|src| serde_json::json!({ "recorder": ws_summary, "stats": src.stats.health(), "connections": src.stats.connections.load(Ordering::Relaxed), "control_drops": src.stats.control_drops.load(Ordering::Relaxed), "last_error": src.stats.last_error(), "fatal": fatal })),
        "preconf": pre_summary.as_ref().map(|(r, f)| serde_json::json!({"recorder": r, "fatal": f})),
        "laserstream": laser_summary.as_ref().map(|(r, f, hi, h, heads)| serde_json::json!({"recorder": r, "fatal": f, "highest_slot": hi, "stats": h, "head_reads": heads.0, "head_read_failures": heads.1})),
        "preprocessed": preproc_summary.as_ref().map(|(r, f, h)| serde_json::json!({"recorder": r, "fatal": f, "stats": h})),
        "shreds": shred_summary.as_ref().map(|(r, rep)| serde_json::json!({"recorder": r, "report": rep})),
        "credits": { "lifetime_total": meter.lifetime_total(), "carried_in": carried, "budget": cfg.streams.credit_budget, "stopped": credit_stopped, "ws": meter.lifetime(StreamId::Ws), "preconf": meter.lifetime(StreamId::Preconf), "preproc": meter.lifetime(StreamId::Preproc), "laser": meter.lifetime(StreamId::Laser), "rpc": meter.lifetime(StreamId::Rpc) },
        "list": { "path": list_path.display().to_string(), "reload_failures": reload_failures.load(Ordering::Relaxed), "empty_refusals": list_empty_refusals.load(Ordering::Relaxed) },
        "ws_programs": cfg.streams.ws.programs,
        "metrics_socket": socket_path,
        "runtime": runtime_summary,
        "engine": pipeline.runtime.as_ref().map(|r| serde_json::json!({
            "path": r.engine.path.display().to_string(),
            "sha256": r.engine.sha256,
            "generated_at": r.engine.generated_at,
            "keys_missing": r.engine.keys_missing,
            "classes": r.engine.class_summary(),
        })),
        "decisions_log": pipeline.runtime.as_ref().map(|r| r.decisions_path.display().to_string()),
        "intents_log": pipeline.runtime.as_ref().map(|r| r.intents_path.display().to_string()),
        "status_line": pipeline.status_line(pipeline.counters.last_unix_ns.max(unix0)),
        "signalled": signalled.load(Ordering::Relaxed),
        "max_rss_kb": hft_bot::ingest::max_rss_kb(),
    });
    let _ = std::fs::write(out.join("run_summary.json"), serde_json::to_string_pretty(&summary).unwrap_or_default());
    let c = &pipeline.counters;
    println!(
        "done: {} records, {} ws frames ({:.1}/s, {:.0} B/s), envelope legacy/v0/v1 = {}/{}/{}, triggers {} (by terminal {:?}), discards {}, dup {}, xcheck mismatches {}, gaps {}, recorder dropped {}, gz {} → {} bytes, credits {:.1}, counters {}",
        c.records, c.frames_ws, c.frames_per_s, c.bytes_per_s, c.envelope_legacy, c.envelope_v0, c.envelope_v1, c.triggers, c.triggers_by_terminal, c.discards, c.duplicates, c.xcheck_mismatches, c.gaps, ws_summary.as_ref().map(|w| w.dropped).unwrap_or(0), ws_summary.as_ref().map(|w| w.bytes_plain).unwrap_or(0), ws_summary.as_ref().map(|w| w.bytes_gz).unwrap_or(0), meter.lifetime_total(), counters_path.display()
    );
    Ok(if fatal { ExitCode::from(3) } else { ExitCode::SUCCESS })
}

/// `SIGINT` / `SIGTERM` → orderly shutdown (SPEC §9.4 item 4): the sources are asked to close,
/// the consumer drains, and the normal path still writes the trigger log, the counters, the
/// summary and the meter.
fn spawn_signal_handler(rt: &tokio::runtime::Runtime, stops: Vec<Arc<AtomicBool>>, signalled: Arc<AtomicBool>, drain: Drain) {
    // §9.4: "`SIGHUP` ignored when inherited ignored".  A run started under `nohup` / `setsid`
    // inherits `SIG_IGN` and must KEEP ignoring it (the 24 h run is started that way); anything
    // else must shut down orderly instead of dying with the book unwritten.  Reading the
    // inherited disposition is the only way to tell, and `tokio`'s `signal()` overwrites it, so
    // it is read first.
    let hup_inherited_ignored = unsafe {
        let prev = libc::signal(libc::SIGHUP, libc::SIG_DFL);
        if prev == libc::SIG_IGN {
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
            true
        } else {
            libc::signal(libc::SIGHUP, prev);
            false
        }
    };
    rt.spawn(async move {
        use tokio::signal::unix::{signal, SignalKind};
        let (mut int, mut term) = match (signal(SignalKind::interrupt()), signal(SignalKind::terminate())) {
            (Ok(i), Ok(t)) => (i, t),
            _ => return,
        };
        let mut hup = if hup_inherited_ignored { None } else { signal(SignalKind::hangup()).ok() };
        tokio::select! {
            _ = int.recv() => {}
            _ = term.recv() => {}
            _ = async { match hup.as_mut() { Some(h) => { h.recv().await; }, None => std::future::pending::<()>().await } } => {}
        }
        signalled.store(true, Ordering::Relaxed);
        eprintln!("signal received: draining, then closing the streams and writing the run out");
        // the drain blocks, so it runs on a blocking thread, not on the tokio worker
        let stops2 = stops.clone();
        let _ = tokio::task::spawn_blocking(move || {
            drain.run("signal");
            for s in stops2 {
                s.store(true, Ordering::Relaxed);
            }
        })
        .await;
    });
}

struct WatchdogArgs {
    duration_s: u64,
    budget: u64,
    meter: Arc<CreditMeter>,
    meter_path: PathBuf,
    stops: Vec<Arc<AtomicBool>>,
    credit_stop: Arc<AtomicBool>,
    drain: Drain,
}

/// 2026-09-22 (pre-flight audit): every way a live run ends — the credit budget, `--duration-s`,
/// SIGINT/SIGTERM — used to cut the streams at once, leaving whatever position was open with its
/// tokens in the seeded account (and a restart paused it).  Now the run DRAINS first: the KILL
/// file goes down (no new buys; the file, not an in-memory flag, so the 100 ms poller cannot
/// undo it), the exits keep running until the runtime reports no live exposure — open positions,
/// buys in flight — or `drain_s` passes, and only then do the stops fall.  Shadow has no exposure
/// and drains instantly.
#[derive(Clone)]
struct Drain {
    out_dir: PathBuf,
    /// open live positions + buys in flight, published by the runtime at every boundary
    exposure: Arc<AtomicU64>,
    drain_s: u64,
}

impl Drain {
    fn run(&self, why: &str) {
        if self.drain_s == 0 {
            return; // shadow: nothing is ever open, and no KILL file must be left for the next run
        }
        let _ = std::fs::write(self.out_dir.join("KILL"), format!("drain: {why}\n"));
        eprintln!("{why}: KILL placed, draining live exposure (up to {} s)", self.drain_s);
        let t0 = std::time::Instant::now();
        while self.exposure.load(Ordering::Relaxed) > 0 && t0.elapsed().as_secs() < self.drain_s {
            std::thread::sleep(Duration::from_millis(250));
        }
        let left = self.exposure.load(Ordering::Relaxed);
        if left > 0 {
            eprintln!("DRAIN TIMEOUT: {left} live position(s)/buy(s) still open after {} s — they will be re-armed to sell at the next start", self.drain_s);
        }
    }
}

/// The run's clock and its credit brake (SPEC §3.5, the scorer's `watchdog.rs`): one tick a
/// second — stop at `duration_s`, stop when the LIFETIME total reaches `credit_budget`, and
/// persist the meter every minute so a killed run does not lose its spend.
fn spawn_watchdog(a: WatchdogArgs) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut elapsed: u64 = 0;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            elapsed += 1;
            if a.stops.iter().all(|s| s.load(Ordering::Relaxed)) {
                break;
            }
            if a.meter.over_budget(a.budget) {
                a.credit_stop.store(true, Ordering::Relaxed);
                a.drain.run("credit budget reached");
                for s in &a.stops {
                    s.store(true, Ordering::Relaxed);
                }
                let _ = a.meter.save(&a.meter_path);
                break;
            }
            // 0 = until SIGINT / SIGTERM, as the CLI help says (2026-10-02: it stopped the run
            // after one second)
            if a.duration_s > 0 && elapsed >= a.duration_s {
                a.drain.run("duration reached");
                for s in &a.stops {
                    s.store(true, Ordering::Relaxed);
                }
                break;
            }
            if elapsed.is_multiple_of(60) {
                let _ = a.meter.save(&a.meter_path);
            }
        }
    })
}

/// The OFF-HOT-PATH lookup-table fetcher (DECISIONS 46(f)).
struct AltFetchArgs {
    /// table keys the detector could not resolve, as they are discovered (the key is in the wire
    /// bytes of every frame, so discovery costs no RPC)
    want: std::sync::mpsc::Receiver<Pubkey>,
    handle: tokio::runtime::Handle,
    url: String,
    key: hft_bot::config::ApiKey,
    meter: Arc<hft_bot::streams::rpc::CreditMeter>,
    clock: LiveClock,
    injector: Injector,
    interval: Duration,
    /// ≤ 100 per `getMultipleAccounts` (the RPC's own cap); one call is ~1 credit, so a 30 s
    /// cadence is 2,880 credits/day = 0.3% of the shadow budget (`lookup_tables.md:124-127`)
    batch: usize,
    stops: Vec<Arc<AtomicBool>>,
    /// shared with `AltCache::fetch_failures`, so `counters.json` shows a fetcher that cannot
    /// reach the RPC instead of only a steady `alt_unknown_table`
    fetch_failures: Arc<AtomicU64>,
}

/// Fetches the tables the detector asked for and INJECTS the reply as a kind-5 record.
///
/// Never on the hot path: a miss discards immediately and the next trigger on that table resolves
/// (decision 46(a) — a miss is never a blocking fetch and never a guess).  The reply enters the
/// pipeline as a record, not as a side channel, so a replay of the run's frames installs the same
/// tables at the same point and SPEC §11's replay-clean criterion still holds.
fn spawn_alt_fetcher(a: AltFetchArgs) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let (rec_tx, rec_rx) = std::sync::mpsc::sync_channel(64);
        let client = match hft_bot::streams::rpc::RpcClient::new(&a.url, a.key, Some(rec_tx)) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("WARN the ALT fetcher could not start ({e}); every ALT frame stays a discard");
                return;
            }
        };
        let mut queue: Vec<Pubkey> = Vec::new();
        loop {
            if a.stops.iter().all(|s| s.load(Ordering::Relaxed)) {
                break;
            }
            // collect what arrived during the interval; a wanted key is asked for once
            let deadline = std::time::Instant::now() + a.interval;
            while let Ok(k) = a.want.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())) {
                if !queue.contains(&k) {
                    queue.push(k);
                }
                if queue.len() >= a.batch {
                    break;
                }
            }
            if queue.is_empty() {
                continue;
            }
            let pubkeys: Vec<Pubkey> = queue.drain(..queue.len().min(a.batch)).collect();
            let method = hft_bot::streams::rpc::RpcMethod::GetMultipleAccounts { pubkeys: pubkeys.clone() };
            let now = a.clock.stamp();
            let r = a.handle.block_on(async { client.call(&method, &a.meter, now).await });
            if let Err(e) = r {
                // the keys were DRAINED before the call, and the cache has already marked them
                // wanted — so dropping them here would blind the bot to those tables for the rest
                // of the run.  They go back on the queue and the counter makes a stuck fetcher
                // visible in `counters.json` beside `alt_unknown_table` (DECISIONS 46(f)).
                a.fetch_failures.fetch_add(1, Ordering::Relaxed);
                eprintln!("WARN getMultipleAccounts for lookup tables failed: {e}");
                for k in pubkeys {
                    if !queue.contains(&k) {
                        queue.push(k);
                    }
                }
            }
            // the request/response pair the client recorded becomes a kind-5 record in the stream
            while let Ok(rec) = rec_rx.try_recv() {
                a.injector.push_with(&a.clock, |u, m| {
                    let mut r = rec.clone();
                    r.recv_unix_ns = u;
                    r.recv_mono_ns = m;
                    r
                });
            }
        }
    })
}

/// 2026-09-22 (pre-flight audit): with the feed dead (a Helius incident, a blocked key), no frame
/// means no slot boundary means no exit — an open 1 SOL position would sit blind while the relays
/// would still take a sell.  Every 500 ms: if no live source delivered a frame for `stall_s` and
/// the runtime reports live exposure, (1) the KILL file goes down once (no new buys, with the
/// reason), (2) a `StallTick` is injected so the runtime's boundary runs on this clock and the
/// exit loop keeps deciding.  Shadow never reports exposure, so this never fires there.
///
/// Review 2026-10-03: that KILL was never removed, so one backbone hiccup ended new buys for the
/// rest of the run.  The watchdog's KILL now starts with `STALL_MARKER`, and after
/// `STALL_RESUME_MS` of backbone frames the watchdog removes it — only if the file still carries
/// that first line (`StallWatch`); the third stall KILL of a run stays.
struct StallArgs {
    sources: Vec<Arc<hft_bot::streams::ws::WsStats>>,
    exposure: Arc<AtomicU64>,
    injector: Injector,
    clock: LiveClock,
    out_dir: PathBuf,
    stall_s: u64,
    stops: Vec<Arc<AtomicBool>>,
    /// the run's alarm channel: the stall and the resumption reach the console
    alarms: Option<MetricsTx>,
}

fn spawn_stall_watchdog(a: StallArgs) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        let mut watch = StallWatch::new(a.stall_s, 0);
        let alarm = |level: u8, code: &str, text: String| {
            if let Some(m) = a.alarms.as_ref() {
                m.push(MetricsEvent::Alarm { level, code: code.into(), text, position: None });
            }
        };
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if a.stops.iter().all(|s| s.load(Ordering::Relaxed)) {
                break;
            }
            let frames: u64 = a.sources.iter().map(|s| s.frames.load(Ordering::Relaxed)).sum();
            let now_ms = t0.elapsed().as_millis() as u64;
            let step = watch.step(now_ms, frames, a.exposure.load(Ordering::Relaxed), &a.out_dir);
            let silent_s = step.tick_ms.unwrap_or(0) / 1_000;
            if let Some((nth, stays)) = step.placed {
                let text = if stays {
                    format!("every backbone feed silent for {silent_s} s with a live position open — stall KILL {nth} of this run: it STAYS until the operator removes it")
                } else {
                    format!("every backbone feed silent for {silent_s} s with a live position open — stall KILL {nth} of this run, lifted after {} s of backbone frames", STALL_RESUME_MS / 1_000)
                };
                eprintln!("ALARM 4: {text}; boundaries on the watchdog clock");
                alarm(4, "stall_kill", text);
            }
            if step.foreign_kill {
                let text = format!("every backbone feed silent for {silent_s} s with a live position open — a KILL the watchdog did not write is already down: left as it is");
                eprintln!("ALARM 4: {text}; boundaries on the watchdog clock");
                alarm(4, "stall_kill", text);
            }
            if step.lifted {
                let text = format!("buys resumed: the backbone delivered frames for {} s; the stall watchdog removed its KILL", STALL_RESUME_MS / 1_000);
                eprintln!("ALARM 3: {text}");
                alarm(3, "buys_resumed", text);
            }
            if step.kept_not_ours {
                let text = format!("the backbone delivered frames for {} s, but {} no longer carries the stall watchdog's first line: left for the operator", STALL_RESUME_MS / 1_000, a.out_dir.join("KILL").display());
                eprintln!("ALARM 3: {text}");
                alarm(3, "stall_kill_kept", text);
            }
            if let Some(e) = step.error.as_ref() {
                eprintln!("ALARM 4: the stall watchdog's KILL file: {e}");
                alarm(4, "stall_kill_file", e.clone());
            }
            if let Some(silent_ms) = step.tick_ms {
                a.injector.push_with(&a.clock, |u, m| Record::control(u, m, &Control::StallTick { silent_ms }));
            }
        }
    })
}

/// The first words of the stall watchdog's own KILL: the only KILL it ever removes.
const STALL_MARKER: &str = "stall-watchdog:";
/// Backbone frames, unbroken, for this long lift the watchdog's KILL.
const STALL_RESUME_MS: u64 = 30_000;
/// "Unbroken": no stretch longer than this without a new frame (two missed 500 ms ticks restart
/// the count; the live backbone carries one block meta per slot, ~2.5 records a second at least).
const STALL_FRAME_GAP_MS: u64 = 1_000;
/// The stall KILL with this ordinal in a run is never lifted: a backbone that keeps stalling
/// stays stopped until the operator has looked.
const STALL_KILLS_KEPT: u32 = 3;

/// The stall watchdog's state, on a caller's clock in ms so a test drives it with a fake one.
struct StallWatch {
    stall_ms: u64,
    last_frames: u64,
    last_change_ms: u64,
    /// when the current unbroken stretch of frames began
    healthy_since_ms: Option<u64>,
    /// inside a stall: silent ≥ `stall_ms` with exposure (one KILL per stall)
    stalled: bool,
    /// the watchdog's own KILL is down
    owned: bool,
    /// stall KILLs placed in this run
    placed: u32,
}

/// What one tick of the stall watchdog did (the thread logs it, alarms and injects).
#[derive(Debug, Default, PartialEq, Eq)]
struct StallStep {
    /// a `StallTick` to inject: the silence so far, in ms
    tick_ms: Option<u64>,
    /// a KILL placed now: its ordinal in this run and whether it stays
    placed: Option<(u32, bool)>,
    /// a stall began over a KILL the watchdog did not write: left as it is
    foreign_kill: bool,
    /// the watchdog lifted its own KILL: buys resume
    lifted: bool,
    /// the KILL to lift no longer carried the watchdog's first line: left for the operator
    kept_not_ours: bool,
    /// the KILL file could not be written or removed
    error: Option<String>,
}

impl StallWatch {
    fn new(stall_s: u64, now_ms: u64) -> Self {
        Self { stall_ms: stall_s.saturating_mul(1_000), last_frames: 0, last_change_ms: now_ms, healthy_since_ms: None, stalled: false, owned: false, placed: 0 }
    }

    /// One tick: `frames` = the backbone sources' frame count, `exposure` = open positions and
    /// buys in flight, `out_dir` = where the KILL file lives.
    fn step(&mut self, now_ms: u64, frames: u64, exposure: u64, out_dir: &Path) -> StallStep {
        let mut s = StallStep::default();
        if frames != self.last_frames {
            // a frame since the last tick: the stretch goes on, or starts again after a hole
            if self.healthy_since_ms.is_none() || now_ms.saturating_sub(self.last_change_ms) > STALL_FRAME_GAP_MS {
                self.healthy_since_ms = Some(now_ms);
            }
            self.last_frames = frames;
            self.last_change_ms = now_ms;
            self.stalled = false;
            let healthy_for = self.healthy_since_ms.map(|h| now_ms.saturating_sub(h)).unwrap_or(0);
            if self.owned && self.placed < STALL_KILLS_KEPT && healthy_for >= STALL_RESUME_MS {
                self.owned = false;
                match KillSwitch::lift_kill_if_marked(out_dir, STALL_MARKER) {
                    Ok(hft_bot::metrics::KillLift::Lifted) => s.lifted = true,
                    Ok(hft_bot::metrics::KillLift::NotOurs) => s.kept_not_ours = true,
                    Ok(hft_bot::metrics::KillLift::Absent) => {}
                    Err(e) => s.error = Some(format!("removing {}: {e}", out_dir.join("KILL").display())),
                }
            }
            return s;
        }
        let silent = now_ms.saturating_sub(self.last_change_ms);
        if silent < self.stall_ms || exposure == 0 {
            return s;
        }
        if !self.stalled {
            self.stalled = true;
            // a stall while the watchdog's KILL is still down needs no second one
            if !self.owned {
                let nth = self.placed + 1;
                let stays = nth >= STALL_KILLS_KEPT;
                match KillSwitch::place_kill_if_absent(out_dir, &stall_kill_text(silent, nth, stays)) {
                    Ok(true) => {
                        self.owned = true;
                        self.placed = nth;
                        s.placed = Some((nth, stays));
                    }
                    Ok(false) => s.foreign_kill = true,
                    Err(e) => s.error = Some(format!("writing {}: {e}", out_dir.join("KILL").display())),
                }
            }
        }
        s.tick_ms = Some(silent);
        s
    }
}

/// The watchdog's KILL: its first line starts with `STALL_MARKER` (what it recognises as its own),
/// and says whether the bot lifts it.
fn stall_kill_text(silent_ms: u64, nth: u32, stays: bool) -> String {
    let what = if stays {
        format!("stall KILL {nth} of this run: it STAYS — a backbone that keeps stalling stays stopped; remove this file once the feed is sound")
    } else {
        format!("stall KILL {nth} of this run: the bot removes it after {} s of backbone frames", STALL_RESUME_MS / 1_000)
    };
    format!("{STALL_MARKER} every backbone feed silent for {} s with live exposure — {what}\n", silent_ms / 1_000)
}

struct ChainReaderArgs {
    jobs: std::sync::mpsc::Receiver<hft_bot::streams::rpc::RpcMethod>,
    handle: tokio::runtime::Handle,
    url: String,
    key: hft_bot::config::ApiKey,
    meter: Arc<hft_bot::streams::rpc::CreditMeter>,
    clock: LiveClock,
    injector: Injector,
    stops: Vec<Arc<AtomicBool>>,
    failures: Arc<AtomicU64>,
}

/// One read at a time, in order, each answered as a kind-5 record into the stream (the same
/// path the ALT fetcher uses).  A failed call is counted and its record still carries the
/// error text (redacted), so the runtime's pending count moves and a replay sees the failure.
fn spawn_chain_reader(a: ChainReaderArgs) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let (rec_tx, rec_rx) = std::sync::mpsc::sync_channel(64);
        let client = match hft_bot::streams::rpc::RpcClient::new(&a.url, a.key, Some(rec_tx)) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("FATAL the chain reader could not start ({e}); live verdicts need it");
                return;
            }
        };
        loop {
            if a.stops.iter().all(|s| s.load(Ordering::Relaxed)) {
                break;
            }
            let job = match a.jobs.recv_timeout(Duration::from_millis(200)) {
                Ok(j) => j,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            };
            let now = a.clock.stamp();
            if let Err(e) = a.handle.block_on(async { client.call(&job, &a.meter, now).await }) {
                a.failures.fetch_add(1, Ordering::Relaxed);
                eprintln!("WARN chain read {} failed: {e}", job.name());
            }
            while let Ok(rec) = rec_rx.try_recv() {
                a.injector.push_with(&a.clock, |u, m| {
                    let mut r = rec.clone();
                    r.recv_unix_ns = u;
                    r.recv_mono_ns = m;
                    r
                });
            }
        }
    })
}

struct ReloadArgs {
    wallets_only: bool,
    classes: Vec<String>,
    path: PathBuf,
    poll: Duration,
    sha0: String,
    clock: LiveClock,
    injector: Injector,
    dynamic: Option<Arc<DynamicInclude>>,
    /// the preprocessed feed's list and how it is narrowed (`wallets_only`, `classes`)
    preproc: Option<(Arc<DynamicInclude>, bool, Vec<String>)>,
    /// the shred source's filter list
    shred_list: Option<Arc<ListHandle>>,
    /// the shred source's mute holder, which must know the list to accept a mute
    shred_mutes: Option<(Arc<DynamicInclude>, bool, Vec<String>)>,
    stops: Vec<Arc<AtomicBool>>,
    failures: Arc<AtomicU64>,
    /// reloads that left a trigger feed nothing to subscribe (review A7 / G2)
    empty_refusals: Arc<AtomicU64>,
    /// the run's alarm channel (run mode); `None` for a bare `record`
    alarms: Option<MetricsTx>,
}

/// A reloaded list into the trigger feeds' subscriptions (`DynamicInclude::set`, one per feed):
/// a new address set re-subscribes; the same set does nothing (review A4: the scorer rewrites the
/// file every round); a list that leaves a feed nothing to subscribe keeps that feed's last
/// non-empty set (review A7 / G2: an empty include is the whole network) — counted once per
/// reload, a loud line and one level-3 alarm naming the feeds.  Returns the feeds that kept theirs.
fn apply_list_to_feeds(feeds: Vec<(&'static str, &DynamicInclude, Vec<Pubkey>)>, entries: usize, refusals: &AtomicU64, alarms: Option<&MetricsTx>) -> Vec<&'static str> {
    let mut kept = Vec::new();
    for (name, d, addrs) in feeds {
        if d.set(addrs) == ListUpdate::RefusedEmpty {
            kept.push(name);
        }
    }
    if !kept.is_empty() {
        refusals.fetch_add(1, Ordering::Relaxed);
        let text = format!(
            "the reloaded follow list ({entries} entries) leaves nothing to subscribe on {}: each keeps its last list — an empty include would stream the whole network",
            kept.join(", ")
        );
        eprintln!("ALARM 3: {text}");
        if let Some(m) = alarms {
            m.push(MetricsEvent::Alarm { level: 3, code: "follow_list_empty".into(), text, position: None });
        }
    }
    kept
}

/// Polls the follow list and pushes a kind-6 record when its sha256 changed (SPEC §3.3, §9.6).
/// A read or parse failure keeps the last good snapshot and is counted (alarm 4).  With a
/// trigger feed on, the new addresses are handed to its `DynamicInclude`, which ends that session
/// when the address set changed, so the next one subscribes with the new list
/// (`apply_list_to_feeds`).
fn spawn_list_reloader(a: ReloadArgs) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut sha = a.sha0;
        let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let mut last_mtime = mtime(&a.path);
        loop {
            std::thread::sleep(a.poll);
            if a.stops.iter().all(|s| s.load(Ordering::Relaxed)) {
                break;
            }
            // the file is ~1.5 MB: only parse it when its mtime moved
            let now_mtime = mtime(&a.path);
            if now_mtime.is_some() && now_mtime == last_mtime {
                continue;
            }
            last_mtime = now_mtime;
            match ListSnapshot::load(&a.path, hft_bot::streams::unix_ns_now()) {
                Err(e) => {
                    a.failures.fetch_add(1, Ordering::Relaxed);
                    eprintln!("WARN follow-list reload kept the last good snapshot: {e}");
                }
                Ok(new) => {
                    let new_sha = new.sha256_hex();
                    // 2026-09-22 (pre-flight audit): a rewrite with the SAME content used to be
                    // skipped, so the snapshot's age kept counting from the last CHANGE and a
                    // quiet scorer (it rewrites only when the registry changed) let
                    // `list.max_age_s` stop every buy after two hours.  The scorer is alive and
                    // the list is current whenever the file is rewritten: the snapshot is
                    // refreshed (new `loaded_unix_ns`) on every rewrite.  The sha differs on
                    // EVERY rewrite (`generated_at` and the scores are in the file), so the trigger
                    // subscriptions are handed every rewrite, and `DynamicInclude::set` re-sends
                    // one only when its ADDRESS SET changed (review A4, 2026-10-03: until then each
                    // round ended both trigger sessions, ~96 needless reconnects a day).
                    let changed = new_sha != sha;
                    sha = new_sha;
                    if changed {
                        let mut feeds: Vec<(&'static str, &DynamicInclude, Vec<Pubkey>)> = Vec::new();
                        if let Some(d) = a.dynamic.as_ref() {
                            feeds.push(("preconf", d, new.addresses_filtered(if a.wallets_only { Some(hft_bot::list::Role2::Wallet) } else { None }, &a.classes)));
                        }
                        // the shred tier follows the same list: the preprocessed subscription is
                        // re-sent, the raw feed's filter swaps its address set on the spot
                        if let Some((d, wallets_only, classes)) = a.preproc.as_ref() {
                            feeds.push(("preprocessed", d, new.addresses_filtered(if *wallets_only { Some(hft_bot::list::Role2::Wallet) } else { None }, classes)));
                        }
                        apply_list_to_feeds(feeds, new.len(), &a.empty_refusals, a.alarms.as_ref());
                        if let Some((d, wallets_only, classes)) = a.shred_mutes.as_ref() {
                            d.set(new.addresses_filtered(if *wallets_only { Some(hft_bot::list::Role2::Wallet) } else { None }, classes));
                        }
                        if let Some(h) = a.shred_list.as_ref() {
                            h.swap(new.clone());
                        }
                    }
                    if !a.injector.push_with(&a.clock, |u, m| hft_bot::ingest::list_record_of(&new, u, m)) {
                        break;
                    }
                }
            }
        }
    })
}

fn replay(config_path: &Path, pace: &str, out: &Path, list: Option<&Path>, files: &[PathBuf]) -> Result<ExitCode, String> {
    let pace = Pace::parse(pace)?;
    eprintln!("hft-bot {} (build {})", hft_bot::BOT_VERSION, hft_bot::BUILD_UNIX);
    // the same guard as a live run: a replay writes a trigger log and counters (SPEC §9.5)
    let cfg = Config::load(config_path).map_err(|e| e.to_string())?;
    cfg.validate().map_err(|e| e.to_string())?;
    if hft_bot::config::is_forbidden_output_path(out) {
        return Err(format!("--out {} is inside a read-only tree (research/ or study_archive/)", out.display()));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut src = ReplaySource::open(files, pace).map_err(|e| e.to_string())?;
    // the list comes from the kind-6 record in the files; `--list` seeds it when absent
    let seed = match list {
        Some(p) => ListSnapshot::load(p, 0).map_err(|e| e.to_string())?,
        None => ListSnapshot::parse(r#"{"entries":[]}"#.to_string(), Path::new("<none>"), 0).map_err(|e| e.to_string())?,
    };
    let handle = ListHandle::new(seed);
    let stamp = format!("replay_{}", pace.name().replace('=', "_"));
    let mut pipeline = Pipeline::new(out, &stamp, handle).map_err(|e| e.to_string())?;
    pipeline.set_status_interval_s(cfg.ops.status_interval_s);
    pipeline.set_ops_intervals_s(cfg.ops.book_checkpoint_interval_s, cfg.ops.orphan_sweep_interval_s);
    pipeline.set_outcome_rule(cfg.streams.act_without_outcome, cfg.streams.unconfirmed_suspend_slots);
    pipeline.set_mute(cfg.streams.mute_after_unconfirmed, cfg.streams.mute_window_slots, Vec::new());
    // the same ALT cache and the same drift baselines as the live run (DECISIONS 46, 49(a)), or
    // the replay would judge the run's frames by different rules.  The cache fills from the run's
    // OWN recorded `getMultipleAccounts` records (kind 5), never from a fetch of its own — which
    // is what makes the §11 replay-clean comparison meaningful.
    match pipeline.set_alt(&cfg.alt) {
        Ok(n) if n > 0 => eprintln!("alt cache: {n} tables seeded"),
        Ok(_) => {}
        Err(e) => return Err(format!("alt.seed_path could not be read: {e}")),
    }
    pipeline.set_drift(cfg.drift.clone(), out);
    // the replay drives the SAME pipeline as the live run: the engine, the decisions, the
    // intents and the book.  Everything it needs comes from the frames — the kind-5 chain reads
    // included — so `decisions_*.jsonl` and `intents_*.jsonl` must come back line for line
    // (SPEC §11, replay-clean).
    let engine = EngineConfig::load(&cfg.paths.engine_json).map_err(|e| e.to_string())?;
    let seed32 = cfg.shadow_seed().map_err(|e| e.to_string())?;
    let hot = hft_bot::landing::shadow_keypair(&seed32);
    let run_id = ReplaySource::run_id_of(files).unwrap_or(0);
    // step 3B: the replay builds the same envelope as the run, under the same rule
    engine.check_envelopes(cfg.landing.envelope.kind(), cfg.landing.sell_envelope.kind())?;
    // step 3E: the replay prices the same guard reference as the run
    engine.check_guard_mode(cfg.landing.guard_rule)?;
    // the burst plan of the run being replayed (`burst.rs`): resolved as a shadow plan — the
    // replay builds the same copies and sends nothing; the leader map comes from the frames
    let burst: Option<Arc<hft_bot::burst::BurstPlan>> = if cfg.landing.burst_buys {
        let table = engine.landing.burst.as_ref().ok_or_else(|| format!("landing.burst_buys is set but the engine {} carries no landing.burst table", cfg.paths.engine_json.display()))?;
        let mut plan = hft_bot::burst::BurstPlan::resolve(table, engine.landing.priority_fee.0, &cfg.relays, false).map_err(|e| format!("landing.burst: {e}"))?;
        plan.first_batch = usize::from(cfg.landing.burst_first_batch);
        Some(Arc::new(plan))
    } else {
        None
    };
    let rcfg = RuntimeCfg {
        shadow: cfg.mode.shadow,
        out_dir: out.to_path_buf(),
        relays: engine.landing.relays.clone(),
        tip_accounts: cfg.relay_tip_accounts(),
        tip_placeholder: cfg.shadow_tip_placeholder().map_err(|e| e.to_string())?,
        executor: cfg.executor_program_id().map_err(|e| e.to_string())?,
        v1_record_every: cfg.landing.v1_record_every,
        list_max_age_s: cfg.list.max_age_s,
        config_risk: cfg.risk.clone(),
        nonce_pool_size: cfg.landing.nonce_pool_size,
        nonce_accounts: cfg.nonce_pool_pubkeys().map_err(|e| e.to_string())?,
        service_relay: cfg.landing.service_relay.clone(),
        sell_verdict_slots: cfg.landing.sell_verdict_slots,
        reclaim_grace_slots: cfg.landing.reclaim_grace_slots,
        guard_mode: cfg.landing.guard_rule,
        reclaim_wait_slots: cfg.ops.reclaim_wait_slots,
        cu_limit_sweep: cfg.landing.cu_limit_sweep,
        burst,
        leader_slot_offset: cfg.landing.leader_slot_offset,
        slot_leaders_refresh_s: cfg.landing.slot_leaders_refresh_s,
        slot_leaders_limit: cfg.landing.slot_leaders_limit,
        buy_envelope: cfg.landing.envelope.kind(),
        sell_envelope: cfg.landing.sell_envelope.kind(),
        fee_estimate_poll_ms: cfg.landing.fee_estimate_poll_ms,
        run_id,
        // replay has no live feed: a fresh clock, whose readings the runtime documents as
        // meaningless here (the age histogram is not part of the replay-clean diff)
        live_clock: LiveClock::new(),
        paper: cfg.paper,
    };
    let kill = Arc::new(std::sync::atomic::AtomicU8::new(0));
    let runtime = Runtime::new(out, &stamp, Arc::new(engine), rcfg, hot, MetricsTx::disabled(), kill).map_err(|e| e.to_string())?;
    pipeline.set_runtime(runtime);
    let never = AtomicBool::new(false);
    pipeline.run(&mut src, &never);
    if let Some(r) = pipeline.runtime.as_mut() {
        r.finish_writes();
    }
    let counters_path = pipeline.write_counters(out).map_err(|e| e.to_string())?;
    let c = &pipeline.counters;
    if let Some(r) = pipeline.runtime.as_ref() {
        let summary = serde_json::json!({ "runtime": r.counters, "decisions_log": r.decisions_path.display().to_string(), "intents_log": r.intents_path.display().to_string() });
        let _ = std::fs::write(out.join("run_summary.json"), serde_json::to_string_pretty(&summary).unwrap_or_default());
        println!(
            "decisions {} (acted {}, skipped {}), intents {}, positions {} opened / {} closed, paper pnl {:+.4} SOL — {}",
            r.counters.decisions, r.counters.acted, r.counters.skipped, r.counters.intents_built, r.counters.positions_opened, r.counters.positions_closed, r.counters.pnl_paper_sol, r.decisions_path.display()
        );
    }
    println!(
        "replayed ({}): {} records from {:?} ({} retired-stream files skipped), ws frames {}, envelope legacy/v0/v1 = {}/{}/{}, triggers {} (by terminal {:?}), discards {}, dup {}, xcheck mismatches {}, gaps {}, list {} entries, log {}, counters {}",
        pace.name(), c.records, src.stats(), src.files_skipped(), c.frames_ws, c.envelope_legacy, c.envelope_v0, c.envelope_v1, c.triggers, c.triggers_by_terminal, c.discards, c.duplicates, c.xcheck_mismatches, c.gaps, c.list_len, pipeline.log_path.display(), counters_path.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn check_config(file: &std::path::Path) -> ExitCode {
    let cfg = match Config::load(file) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("FATAL {e}");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = cfg.validate() {
        eprintln!("FATAL {e}");
        return ExitCode::from(2);
    }
    match read_engine_relays(&cfg.paths.engine_json) {
        Some(relays) => {
            let burst_names = hft_bot::config::read_engine_burst_relays(&cfg.paths.engine_json);
            if let Err(e) = cfg.validate_relays_with(&relays, &burst_names) {
                eprintln!("FATAL {e}");
                return ExitCode::from(2);
            }
            println!("relays: {} ⊆ engine {:?} + burst {:?}", cfg.relays.len(), relays, burst_names);
        }
        None => println!("engine JSON not readable at {} — the relay check runs at start", cfg.paths.engine_json.display()),
    }
    // the burst (step 3A part 3): resolved exactly as the run would, so a missing table, relay,
    // endpoint or minimum is named here and not at the first send
    if cfg.landing.burst_buys {
        match EngineConfig::load(&cfg.paths.engine_json) {
            Ok(engine) => match engine.landing.burst.as_ref() {
                Some(table) => match hft_bot::burst::BurstPlan::resolve(table, engine.landing.priority_fee.0, &cfg.relays, !cfg.mode.shadow) {
                    Ok(plan) => println!("burst: {}", plan.summary()),
                    Err(e) => {
                        eprintln!("FATAL landing.burst: {e}");
                        return ExitCode::from(2);
                    }
                },
                None => {
                    eprintln!("FATAL landing.burst_buys is set but the engine carries no landing.burst table");
                    return ExitCode::from(2);
                }
            },
            Err(e) => {
                eprintln!("FATAL {e}");
                return ExitCode::from(2);
            }
        }
    }
    // the envelope (step 3B): a v1 choice is checked against the engine's loaded-data keys here,
    // exactly as the run would refuse it
    match EngineConfig::load(&cfg.paths.engine_json) {
        Ok(engine) => {
            if let Err(e) = engine.check_envelopes(cfg.landing.envelope.kind(), cfg.landing.sell_envelope.kind()) {
                eprintln!("FATAL {e}");
                return ExitCode::from(2);
            }
            // step 3E: a per-lead guard on an engine without the block is refused here too
            if let Err(e) = engine.check_guard_mode(cfg.landing.guard_rule) {
                eprintln!("FATAL {e}");
                return ExitCode::from(2);
            }
            println!(
                "envelope: buy {} sell {}; fee rule {}; guard {}",
                cfg.landing.envelope.as_str(),
                cfg.landing.sell_envelope.as_str(),
                engine.fee_rule_summary(),
                engine.guard_rule_summary(cfg.landing.guard_rule)
            );
            // review E-03 (2026-10-03): every send kind against its relay's published minimums,
            // exactly as a run reads them — a config that sends is refused on the first, a shadow
            // config is told (nothing of it is sent)
            let under = cfg.send_minimum_violations(&engine.landing);
            if under.is_empty() {
                println!(
                    "send minimums: no send kind is under a published minimum the config declares (BUY {}, SELL on {:?}, the tipless RECLAIM / SWEEP on {})",
                    if cfg.landing.burst_buys { "as the burst's paths" } else { "on the engine relays" },
                    engine.landing.relays,
                    cfg.landing.service_relay
                );
            } else if cfg.mode.shadow {
                for u in &under {
                    println!("WARN send minimums (a shadow config: nothing of it is sent; a config that sends is refused on this): {u}");
                }
            } else {
                for u in &under {
                    eprintln!("FATAL send minimums: {u}");
                }
                return ExitCode::from(2);
            }
        }
        Err(_) => println!("envelope: buy {} sell {}; guard {} (engine not readable — checked at start)", cfg.landing.envelope.as_str(), cfg.landing.sell_envelope.as_str(), cfg.landing.guard_rule.as_str()),
    }
    // review E-09, J2 + HI-8 (2026-10-03): the leader map's age, and the hot core — whether the
    // kernel isolates it, its SMT sibling, whether another bot holds it (`tools.rs`)
    tools::check_leader_map(&cfg);
    tools::check_hot_core(&cfg);
    // review J5 (2026-10-03): the brake files a run would start over — a live run refuses to
    // start while one is there (`metrics::brakes_at_start`)
    for b in KillSwitch::brake_files(&cfg.paths.out_dir) {
        println!(
            "WARN brake file {} ({}): {}",
            b.path.display(),
            if b.reason.is_empty() { "no reason written" } else { b.reason.as_str() },
            if cfg.mode.shadow { "a shadow run starts KILLed / HALTed" } else { "a LIVE run refuses to start until it is removed" }
        );
    }
    // review G1 / J1: the follow list's age, counted from its own `generated_at` as the run counts it
    let now_ns = hft_bot::streams::unix_ns_now();
    match ListSnapshot::load(&cfg.paths.follow_list, now_ns) {
        Ok(list) => {
            let age = list.age_s(now_ns);
            println!(
                "list {}: {} entries, generated_at {} — {age} s old (list.max_age_s {}){}",
                cfg.paths.follow_list.display(),
                list.len(),
                if list.generated_at.is_empty() { "-" } else { list.generated_at.as_str() },
                cfg.list.max_age_s,
                if list.generated_unix_ns.is_none() { "; no parseable generated_at: a run counts the age from its load" } else { "" }
            );
            if age > cfg.list.max_age_s {
                println!("WARN the follow list is already stale: a run started now refuses every new BUY (list_stale) until the scorer rewrites it");
            }
            // review batch 8 (2026-10-04): the scorer's arrival hints the list carries, as the
            // start line prints them
            let hint_bounds = EngineConfig::load(&cfg.paths.engine_json).ok().and_then(|e| e.landing.guard_rule.and_then(|r| r.tercile_bounds));
            println!("list hints: {}", list.hint_counts(hint_bounds.as_ref()).summary());
        }
        Err(e) => println!("list {}: {e} — read at start", cfg.paths.follow_list.display()),
    }
    // review batch 9 (2026-10-04): the paper arms' switches, as the start line prints them
    println!("paper arms: {}", cfg.paper.summary());
    let api_key = load_api_key().ok();
    match cfg.effective_json(api_key.as_ref().map(|k| k.expose())) {
        Ok(j) => println!("{j}"),
        Err(e) => {
            eprintln!("FATAL {e}");
            return ExitCode::from(2);
        }
    }
    println!(
        "OK {} (shadow={}, live_feature={}, bot {} build {})",
        file.display(),
        cfg.mode.shadow,
        hft_bot::live_feature(),
        hft_bot::BOT_VERSION,
        hft_bot::BUILD_UNIX
    );
    ExitCode::SUCCESS
}

#[cfg(test)]
mod review_batch3a_tests {
    //! Fix batch 3a (`docs/review_2026-10-03/fixes/batch3a_streams.md`): the stall watchdog's KILL
    //! on a fake clock, and a reloaded list into the trigger feeds' subscriptions (A4, A7 / G2).

    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hft-main-3a-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("mkdir");
        d
    }

    fn kill_text(dir: &Path) -> Option<String> {
        std::fs::read_to_string(dir.join("KILL")).ok()
    }

    /// Drives the watch every 500 ms from `from` to `to` (exclusive), frames flowing when `flow`,
    /// a position open; returns every step that did something.
    fn run(w: &mut StallWatch, frames: &mut u64, from: u64, to: u64, flow: bool, dir: &Path) -> Vec<(u64, StallStep)> {
        let mut out = Vec::new();
        let mut t = from;
        while t < to {
            if flow {
                *frames += 10;
            }
            let s = w.step(t, *frames, 1, dir);
            if s != StallStep::default() {
                out.push((t, s));
            }
            t += 500;
        }
        out
    }

    /// The stall KILL (review 2026-10-03): the watchdog wrote KILL after `stall_s` with exposure
    /// open and never removed it, so one backbone hiccup ended new buys for the rest of the run.
    /// Its KILL now carries a first line of its own, and it lifts that KILL — only that one —
    /// after 30 s of backbone frames.
    #[test]
    fn review_stall_the_watchdog_lifts_its_own_kill_after_30_s_of_frames() {
        let dir = scratch("lift");
        let mut w = StallWatch::new(5, 0);
        let mut frames = 0;
        assert!(run(&mut w, &mut frames, 0, 1_500, true, &dir).is_empty(), "frames flowing: nothing");
        // silent from 1.0 s on: the stall is called at 6.0 s (5 s of silence)
        let steps = run(&mut w, &mut frames, 1_500, 7_000, false, &dir);
        assert_eq!(steps[0].0, 6_000, "{steps:?}");
        assert_eq!(steps[0].1.placed, Some((1, false)));
        assert_eq!(steps[0].1.tick_ms, Some(5_000));
        assert!(steps[1..].iter().all(|(_, s)| s.placed.is_none() && s.tick_ms.is_some()), "one KILL a stall, a tick every 500 ms: {steps:?}");
        let text = kill_text(&dir).expect("the KILL is down");
        assert!(text.starts_with(STALL_MARKER), "a first line the watchdog recognises as its own: {text:?}");
        // frames again from 7.0 s: buys stay stopped for 30 s of them
        let steps = run(&mut w, &mut frames, 7_000, 36_999, true, &dir);
        assert!(steps.is_empty(), "{steps:?}");
        assert!(kill_text(&dir).is_some(), "not lifted before 30 s of frames");
        let steps = run(&mut w, &mut frames, 37_000, 37_500, true, &dir);
        assert_eq!(steps, vec![(37_000, StallStep { lifted: true, ..Default::default() })]);
        assert!(kill_text(&dir).is_none(), "lifted: buys resume");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A KILL the watchdog did not write — the operator's, the guard's, a drain's — is never
    /// overwritten and never lifted, including one written over the watchdog's own.
    #[test]
    fn review_stall_an_operators_kill_is_never_touched() {
        let dir = scratch("foreign");
        std::fs::write(dir.join("KILL"), "operator: hands off\n").expect("write");
        let mut w = StallWatch::new(5, 0);
        let mut frames = 0;
        run(&mut w, &mut frames, 0, 1_500, true, &dir);
        let steps = run(&mut w, &mut frames, 1_500, 7_000, false, &dir);
        assert_eq!(steps[0].1, StallStep { tick_ms: Some(5_000), foreign_kill: true, ..Default::default() }, "{steps:?}");
        assert_eq!(kill_text(&dir).as_deref(), Some("operator: hands off\n"), "not overwritten");
        let steps = run(&mut w, &mut frames, 7_000, 60_000, true, &dir);
        assert!(steps.is_empty(), "nothing of its own to lift: {steps:?}");
        assert_eq!(kill_text(&dir).as_deref(), Some("operator: hands off\n"), "never lifted");
        // the watchdog's KILL, replaced by the operator's while it waits: kept
        let dir2 = scratch("replaced");
        let mut w = StallWatch::new(5, 0);
        let mut frames = 0;
        run(&mut w, &mut frames, 0, 1_500, true, &dir2);
        assert_eq!(run(&mut w, &mut frames, 1_500, 6_500, false, &dir2)[0].1.placed, Some((1, false)));
        std::fs::write(dir2.join("KILL"), "operator: keep it stopped\n").expect("write");
        let steps = run(&mut w, &mut frames, 7_000, 40_000, true, &dir2);
        assert_eq!(steps, vec![(37_000, StallStep { kept_not_ours: true, ..Default::default() })]);
        assert_eq!(kill_text(&dir2).as_deref(), Some("operator: keep it stopped\n"));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    /// A backbone that keeps stalling stays stopped: the third stall KILL of a run is left in
    /// place (it says so).  A stall while the watchdog's KILL is still down places no second one,
    /// and the 30 s count restarts when frames stop for more than a second.
    #[test]
    fn review_stall_the_third_stall_kill_of_a_run_stays() {
        let dir = scratch("third");
        let mut w = StallWatch::new(5, 0);
        let mut frames = 0;
        let mut t = 0;
        run(&mut w, &mut frames, t, t + 1_500, true, &dir);
        t += 1_500;
        for nth in 1..=2u32 {
            let s = run(&mut w, &mut frames, t, t + 5_500, false, &dir);
            assert_eq!(s[0].1.placed, Some((nth, false)), "stall {nth}: {s:?}");
            t += 5_500;
            // flapping: 10 s of frames, a 1.5 s hole, then 31 s of frames — the hole restarts the count
            assert!(run(&mut w, &mut frames, t, t + 10_000, true, &dir).is_empty());
            t += 10_000;
            assert!(run(&mut w, &mut frames, t, t + 1_500, false, &dir).is_empty(), "under 5 s: not a stall");
            t += 1_500;
            let s = run(&mut w, &mut frames, t, t + 31_000, true, &dir);
            assert_eq!(s.len(), 1, "{s:?}");
            assert_eq!(s[0], (t + 30_000, StallStep { lifted: true, ..Default::default() }), "30 s after the hole, not after the stall");
            t += 31_000;
            assert!(kill_text(&dir).is_none());
        }
        let s = run(&mut w, &mut frames, t, t + 5_500, false, &dir);
        assert_eq!(s[0].1.placed, Some((3, true)), "{s:?}");
        t += 5_500;
        assert!(run(&mut w, &mut frames, t, t + 120_000, true, &dir).is_empty(), "never lifted");
        let text = kill_text(&dir).expect("the third stays");
        assert!(text.starts_with(STALL_MARKER) && text.contains("STAYS"), "{text:?}");
        // a stall during a KILL still down places no second one
        let dir2 = scratch("still-down");
        let mut w = StallWatch::new(5, 0);
        let mut frames = 0;
        run(&mut w, &mut frames, 0, 1_500, true, &dir2);
        assert_eq!(run(&mut w, &mut frames, 1_500, 6_500, false, &dir2)[0].1.placed, Some((1, false)));
        run(&mut w, &mut frames, 6_500, 16_500, true, &dir2);
        let s = run(&mut w, &mut frames, 16_500, 22_000, false, &dir2);
        assert!(s.iter().all(|(_, x)| x.placed.is_none() && x.tick_ms.is_some()) && !s.is_empty(), "{s:?}");
        let s = run(&mut w, &mut frames, 22_000, 53_000, true, &dir2);
        assert_eq!(s, vec![(52_000, StallStep { lifted: true, ..Default::default() })]);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    /// Review A4 + A7 / G2 on the reload path: an empty list (the scorer restarted on an old
    /// state) keeps each trigger feed's last non-empty subscription — counted, one level-3 alarm
    /// naming the feeds — and a rewrite with the same addresses re-subscribes nothing.
    #[test]
    fn review_a7_an_empty_reload_keeps_each_feeds_last_list_and_alarms_once() {
        let (a, b) = (Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32]));
        let pre = DynamicInclude::new(vec![a]);
        let proc_ = DynamicInclude::new(vec![a]);
        let (v_pre, v_proc) = (pre.version(), proc_.version());
        let (tx, rx) = hft_bot::metrics::ring(16);
        let refusals = AtomicU64::new(0);
        // the preconf feed's filter leaves nothing, the preprocessed feed's keeps one address
        let kept = apply_list_to_feeds(vec![("preconf", &pre, Vec::new()), ("preprocessed", &proc_, vec![b])], 1, &refusals, Some(&tx));
        assert_eq!(kept, vec!["preconf"]);
        assert_eq!((pre.addrs(), pre.version()), (vec![a], v_pre), "the last non-empty list stays subscribed");
        assert_eq!(proc_.addrs(), vec![b]);
        assert_ne!(proc_.version(), v_proc, "a changed list re-subscribes");
        assert_eq!(refusals.load(Ordering::Relaxed), 1);
        let mut alarms = Vec::new();
        while let Some(ev) = rx.recv_timeout(Duration::from_millis(20)) {
            alarms.push(ev);
        }
        assert_eq!(alarms.len(), 1, "{alarms:?}");
        match &alarms[0] {
            MetricsEvent::Alarm { level, code, text, .. } => {
                assert_eq!((*level, code.as_str()), (3, "follow_list_empty"));
                assert!(text.contains("preconf") && !text.contains("preprocessed"), "{text}");
            }
            other => panic!("an alarm: {other:?}"),
        }
        // the scorer's next round, same addresses: nothing re-subscribed, nothing raised
        let v = proc_.version();
        assert!(apply_list_to_feeds(vec![("preprocessed", &proc_, vec![b])], 1, &refusals, Some(&tx)).is_empty());
        assert_eq!(proc_.version(), v);
        assert_eq!(refusals.load(Ordering::Relaxed), 1);
        assert!(rx.recv_timeout(Duration::from_millis(20)).is_none());
    }
}
