//! `pump-scorer`: a long-running scorer of pump.fun wallets and creators fed by the Helius
//! Enhanced WebSocket. This file wires the tasks together: configuration and key, logging,
//! the banner, the supervised socket / engine / reporter / watchdog tasks, the termination
//! signals (Ctrl-C, SIGTERM, and SIGHUP unless it was inherited as ignored, e.g. under
//! `nohup`) and the credit budget, and the final reports on exit.
//!
//! Continuity: an existing `<out-dir>/state.json` is resumed at start without any flag
//! (accumulators, engine counters and the credit meter; an older layout is migrated in
//! memory); `--fresh` moves it aside first, and a checkpoint that cannot be read (a layout
//! too old to migrate, a corrupt file) is a configuration error, so weeks of analysis are
//! never silently discarded. `--import-checkpoint` merges another checkpoint file into the
//! resumed state, once (its identity is recorded in the checkpoint). The registry
//! (`registry.json`, the permanent record of every entry ever listed) is loaded before the
//! checkpoint and merged into the books after the import; `--fresh` keeps it, only
//! `--fresh-registry` moves it aside.
//!
//! Exit codes: 0 after a signal or the credit budget (final reports written), 2 on a
//! configuration error (bad flags, missing key, an unreadable checkpoint, or an endpoint that
//! keeps rejecting the key or the subscription), 130 on a second signal.

#![forbid(unsafe_code)]
#![warn(clippy::unwrap_used, clippy::expect_used)]

mod config;
mod curve;
mod decode;
mod engine;
mod import;
mod logging;
mod metrics;
mod pipeline;
mod registry;
mod report;
mod route;
mod score;
mod shutdown;
mod supervisor;
mod watchdog;
mod ws;

use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use clap::Parser;
use tracing::{error, info, warn};

use crate::config::{Cli, PROBE_CREDITS_PER_HOUR};
use crate::engine::{Engine, EngineParams, ImportMark, SharedEngine};
use crate::logging::{stderr_line, stdout_line};
use crate::metrics::Metrics;
use crate::pipeline::SharedReceiver;
use crate::shutdown::Shutdown;
use crate::supervisor::spawn_supervised;
use crate::watchdog::commas;

/// A second termination signal counts as "abort now" only after this much time.
const SIGNAL_DEBOUNCE: Duration = Duration::from_secs(2);

fn main() {
    let code = match run() {
        Ok(code) => code,
        Err(e) => {
            stderr_line(&format!("pump-scorer: {e:#}"));
            2
        }
    };
    std::process::exit(code);
}

/// Returns the process exit code.
fn run() -> Result<i32> {
    let cli = Cli::parse();
    cli.validate()?;
    if let Some(path) = &cli.decode_file {
        decode_file(path)?;
        return Ok(0);
    }
    let key = config::load_api_key()?;
    config::prepare_dirs(&cli)?;
    let _log_guard = logging::init(&cli.log_dir)?;
    // rustls needs a process-level crypto provider before the first TLS handshake.
    if rustls::crypto::ring::default_provider().install_default().is_err() {
        warn!("a rustls crypto provider was already installed");
    }
    // Read the inherited SIGHUP disposition before anything registers a handler.
    let exit_on_hup = !sighup_ignored();
    // One worker thread per core: the runtime uses every core the machine has.
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .build()
        .context("starting the tokio runtime")?;
    runtime.block_on(async_main(Arc::new(cli), Arc::new(key), exit_on_hup))
}

/// True when SIGHUP was inherited as ignored (`nohup`, `setsid -f` wrappers, a shell with
/// `trap '' HUP`): registering a handler would override that and a closed terminal would
/// end a run the user deliberately detached. Linux reads the mask from `/proc/self/status`;
/// elsewhere the answer is "not ignored" (the handler is installed as before).
fn sighup_ignored() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .is_some_and(|status| sigign_mask(&status) & 1 == 1)
}

/// The `SigIgn` bit mask of a `/proc/<pid>/status` text (bit `n - 1` is signal `n`).
fn sigign_mask(status: &str) -> u64 {
    status
        .lines()
        .find_map(|l| l.strip_prefix("SigIgn:"))
        .and_then(|m| u64::from_str_radix(m.trim(), 16).ok())
        .unwrap_or(0)
}

/// `--decode-file`: the offline cross-check against `recovered/session2/scripts/decode.py`.
fn decode_file(path: &std::path::Path) -> Result<()> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut buf = vec![0u8; decode::DECODE_BUF_LEN];
    match decode::decode_rpc_result(&text, &mut buf)? {
        None => stdout_line(&format!("{}: no result / meta in the file", path.display())),
        Some(tx) => {
            stdout_line(&format!(
                "{}: slot {} transactionIndex {} events {} decode_failures {}",
                path.display(),
                tx.slot,
                tx.transaction_index,
                tx.events.len(),
                tx.decode_failures
            ));
            for (i, ev) in tx.events.iter().enumerate() {
                let route = match ev {
                    decode::Event::Trade(t) => route::label_of(t.route),
                    decode::Event::Create(c) => route::label_of(c.route),
                    decode::Event::Complete(_) => String::from("-"),
                };
                stdout_line(&format!("[{i}] route {route}\n{ev:#?}"));
            }
        }
    }
    Ok(())
}

fn banner(cli: &Cli, exit_on_hup: bool) -> String {
    let hours = cli.credit_budget / PROBE_CREDITS_PER_HOUR;
    format!(
        "\n\
pump-scorer {version}\n\
  endpoint        {ws} (Helius Enhanced WebSocket, transactionSubscribe; Developer plan or higher)\n\
  subscription    accountInclude {pump} (pump.fun bonding curve), accountExclude {mayhem}, vote=false failed=false, commitment {commitment}, encoding base64, transactionDetails full\n\
  mayhem          trades flagged mayhem_mode are skipped by the engine{mayhem_note}\n\
  billing         1 credit per connection + 20 credits per MB streamed (probe: ~12 notifications/slot, ~1.19 GB/h, ~24,000 credits/h)\n\
  credit budget   {budget} credits (about {hours:.0} h of streaming at the probe rate); the program stops when it is reached\n\
  engine          horizon {horizon} slots, wallet trigger >= {trig} SOL on curves <= {curve} SOL real, dev trigger >= {dev} SOL, listing needs {min} outcomes on 2 mints{minfol}{confonly}, maps capped at {mw}/{mc}\n\
  outputs         {out}/wallets_latest.json  {out}/creators_latest.json  {out}/wallets_latest.csv  {out}/creators_latest.csv  {out}/wallets_<utc>.json (top {snap_top}, {snap_keep} kept)  {out}/state.json (resumed automatically at start; --fresh ignores it)\n\
  registry        {out}/registry.json + .csv every {registry}s and on shutdown (bar: {bar}; entries dormant after {dormant} h are appended to {out}/registry_archive.jsonl and dropped from memory; --fresh keeps all of it, --fresh-registry moves it aside)  {out}/follow_list.json + .csv (the bot's ranked list with bot_hints, top {follow_top}, rewritten at report rounds when the registry changed)\n\
  log             {log}/scorer.log.<utc date> (daily rotation, {keep} kept)   status every {status}s, tables every {table}s, reports every {report}s, checkpoint every {checkpoint}s\n\
  stop            {stop}\n",
        version = env!("CARGO_PKG_VERSION"),
        ws = cli.ws_url,
        pump = config::PUMP_PROGRAM,
        mayhem = if cli.exclude_mayhem_program {
            format!("[{}] (Mayhem autotrader)", config::MAYHEM_PROGRAM)
        } else {
            "[] (none)".to_string()
        },
        mayhem_note = if cli.exclude_mayhem_program {
            "; WARNING: --exclude-mayhem-program also drops every create_v2 transaction, so no creator will be scored"
        } else {
            " (the Mayhem program is not excluded at the subscription: creations reference it)"
        },
        commitment = cli.commitment,
        budget = commas(cli.credit_budget as u64),
        horizon = cli.horizon,
        trig = cli.min_trigger_sol,
        curve = cli.max_curve_sol,
        dev = cli.min_dev_buy_sol,
        min = cli.min_samples,
        minfol = if cli.min_followers > 0 {
            format!(" and a median of {} followers", cli.min_followers)
        } else {
            String::new()
        },
        confonly = if cli.confirmed_only { ", ranked lists show confirmed entries only" } else { "" },
        mw = commas(cli.max_wallets as u64),
        mc = commas(cli.max_creators as u64),
        out = cli.out_dir.display(),
        log = cli.log_dir.display(),
        keep = config::LOG_KEEP_DAYS,
        status = cli.status_interval.as_secs(),
        table = cli.table_interval.as_secs(),
        report = cli.report_interval.as_secs(),
        checkpoint = cli.checkpoint_interval.as_secs(),
        registry = cli.registry_interval.as_secs(),
        bar = match cli.registry_bar {
            config::RegistryBar::Confirmed => "confirmed = listed and confirmed, any class",
            config::RegistryBar::Listed => "listed = listed and hot / strict / good / strong, or listed and confirmed",
        },
        dormant = cli.registry_dormant_hours,
        follow_top = if cli.follow_top == 0 { "all".to_string() } else { cli.follow_top.to_string() },
        snap_top = if cli.snapshot_top == 0 { "all".to_string() } else { cli.snapshot_top.to_string() },
        snap_keep = cli.snapshot_keep,
        stop = if exit_on_hup {
            "Ctrl-C, SIGTERM or SIGHUP (closed terminal) writes the final reports and exits 0"
        } else {
            "Ctrl-C or SIGTERM writes the final reports and exits 0; SIGHUP is ignored (inherited, e.g. nohup), so a closed terminal does not end the run"
        },
    )
}

/// Loads `<out-dir>/registry.json` and the archive index of `registry_archive.jsonl`
/// into the engine (before the checkpoint), or moves both files aside under
/// `--fresh-registry`; an unreadable registry is a configuration error naming the flag.
/// The merge into the books happens once the checkpoint is in.
fn load_registry(cli: &Cli, engine: &mut Engine) -> Result<()> {
    let (mut reg, moved) = registry::startup_registry(&cli.out_dir, cli.fresh_registry)?;
    if cli.fresh_registry {
        let text = if moved.is_empty() {
            "--fresh-registry: no previous registry; starting an empty registry".to_string()
        } else {
            let names: Vec<String> = moved.iter().map(|p| p.display().to_string()).collect();
            format!("--fresh-registry: previous registry moved to {}; starting an empty registry", names.join(" and "))
        };
        info!("{text}");
        stdout_line(&text);
    }
    reg.configure(cli.registry_bar, cli.registry_dormant_hours);
    let text = format!(
        "registry: {} wallets, {} creators loaded{}; archive: {} records read, {} indexed, {} corrupt",
        commas(reg.count(registry::Role::Wallet) as u64),
        commas(reg.count(registry::Role::Creator) as u64),
        if reg.is_empty() {
            String::new()
        } else {
            format!(" (saved {} at slot {})", reg.loaded_at, reg.loaded_slot)
        },
        commas(reg.archive_read),
        commas(reg.archive_len() as u64),
        commas(reg.archive_corrupt)
    );
    info!("{text}");
    stdout_line(&text);
    engine.set_registry(reg);
    Ok(())
}

/// Merges the loaded registry into the restored books and logs what happened.
fn merge_registry(engine: &mut Engine) {
    if engine.registry.is_empty() && engine.registry.archive_len() == 0 {
        return;
    }
    let m = engine.merge_registry();
    let text = format!(
        "registry merged: {} accumulators seeded from active or idle registry entries, {} histories refreshed (checkpoint older), {} kept (checkpoint newer), {} dormant entries left for re-attachment on their next trigger, {} histories refreshed from the archive index; {} wallets and {} creators protected from eviction",
        m.seeded,
        m.refreshed,
        m.kept,
        m.skipped_dormant,
        m.refreshed_from_archive,
        engine.wallets.protected_len(),
        engine.creators.protected_len()
    );
    info!("{text}");
    stdout_line(&text);
}

/// Auto-resume: reloads `<out-dir>/state.json` into the engine and the credit meter when it
/// exists (an older layout is migrated in memory), moves it aside under `--fresh`, and
/// fails (exit 2) when it exists but cannot be read, with the message naming `--fresh`.
/// Returns the identity of the resumed file, so an import of that same file is skipped.
fn resume_checkpoint(cli: &Cli, engine: &mut Engine, metrics: &Metrics) -> Result<Option<ImportMark>> {
    let mut resumed = None;
    match report::startup_checkpoint(&cli.out_dir, cli.fresh)? {
        report::Startup::Empty => {
            info!(path = %report::checkpoint_path(&cli.out_dir).display(), "no checkpoint found; starting a new analysis");
            if cli.resume {
                warn!("--resume given but there is no checkpoint yet (the flag is a no-op: state.json is resumed automatically)");
            }
        }
        report::Startup::Fresh { moved_to } => {
            let text = match moved_to {
                Some(bak) => format!("--fresh: previous checkpoint moved to {}; starting a new analysis", bak.display()),
                None => "--fresh: no previous checkpoint; starting a new analysis".to_string(),
            };
            info!("{text}");
            stdout_line(&text);
        }
        report::Startup::Resumed(cp) => {
            let text = format!(
                "resumed checkpoint: wallets {}, creators {}, credits {}, last slot {} (saved {})",
                commas(cp.wallets.len() as u64),
                commas(cp.creators.len() as u64),
                commas(cp.credits_used as u64),
                cp.last_slot,
                cp.saved_at
            );
            metrics.carry(cp.credits_used, cp.bytes_streamed);
            resumed = Some(cp.identity());
            engine.restore(*cp);
            metrics.wallets.store(engine.wallets.len() as u64, Relaxed);
            metrics.creators.store(engine.creators.len() as u64, Relaxed);
            info!("{text}");
            stdout_line(&text);
            if engine.wallets.is_empty() && engine.creators.is_empty() {
                warn!("the checkpoint held no accumulators");
            }
        }
    }
    Ok(resumed)
}

/// `--import-checkpoint`: loads each file through the versioned loader (migrated when
/// older) and merges it into the accumulators and the credit meter (`import::import_into`),
/// skipping a file whose identity is already recorded (or is the checkpoint just resumed).
/// An unreadable file is a configuration error (exit 2): a typo in the path must not pass
/// unnoticed.
fn import_checkpoints(cli: &Cli, engine: &mut Engine, metrics: &Metrics, resumed: Option<&ImportMark>) -> Result<()> {
    for path in &cli.import_checkpoint {
        // The header alone tells whether the file was merged before: a permanent flag
        // must not re-parse a large file at every restart only to skip it.
        let peeked = report::peek_identity(path);
        if peeked.as_ref().is_some_and(|id| engine.imports.contains(id)) {
            let text = import::ImportSummary::skipped(peeked.unwrap_or_default()).describe(path);
            info!("{text}");
            stdout_line(&text);
            continue;
        }
        let cp = report::load_checkpoint(path).with_context(|| format!("cannot import {} (--import-checkpoint)", path.display()))?;
        if resumed == Some(&cp.identity()) {
            let text = format!("import of {} skipped: it is the checkpoint this run resumed", path.display());
            info!("{text}");
            stdout_line(&text);
            continue;
        }
        let summary = import::import_into(engine, cp);
        if !summary.already_applied {
            metrics.carry(summary.credits_added, summary.bytes_added);
            metrics.wallets.store(engine.wallets.len() as u64, Relaxed);
            metrics.creators.store(engine.creators.len() as u64, Relaxed);
        }
        let text = summary.describe(path);
        info!("{text}");
        stdout_line(&text);
        if summary.wallets.dropped + summary.creators.dropped > 0 {
            warn!(
                wallets = summary.wallets.dropped,
                creators = summary.creators.dropped,
                "imported entries dropped: the map caps (--max-wallets / --max-creators) left no room; the newest-seen were kept"
            );
        }
    }
    Ok(())
}

/// Resolves with the name of the first termination signal: Ctrl-C (SIGINT), SIGTERM (`kill`)
/// or, when `exit_on_hup`, SIGHUP (the terminal went away). Every one of them deserves the
/// final reports. SIGHUP is left alone when it was inherited as ignored (`nohup`), so the
/// run survives a closed terminal exactly as the user asked.
async fn termination_signal(exit_on_hup: bool) -> &'static str {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{Signal, SignalKind, signal};
        /// Resolves on the signal; never, if it could not be registered or its stream ended.
        async fn wait(s: &mut Option<Signal>) {
            if let Some(s) = s
                && s.recv().await.is_some()
            {
                return;
            }
            std::future::pending::<()>().await
        }
        let mut term = signal(SignalKind::terminate()).ok();
        let mut hup = if exit_on_hup { signal(SignalKind::hangup()).ok() } else { None };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => "Ctrl-C",
            _ = wait(&mut term) => "SIGTERM",
            _ = wait(&mut hup) => "SIGHUP",
        }
    }
    #[cfg(not(unix))]
    {
        let _ = exit_on_hup;
        let _ = tokio::signal::ctrl_c().await;
        "Ctrl-C"
    }
}

/// Runs the tasks until shutdown and returns the exit code (0, or 2 after a fatal reason).
async fn async_main(cli: Arc<Cli>, key: Arc<String>, exit_on_hup: bool) -> Result<i32> {
    let text = banner(&cli, exit_on_hup);
    stdout_line(&text);
    info!(target: "table", "{text}");
    info!(version = env!("CARGO_PKG_VERSION"), exit_on_hup, "pump-scorer starting");
    let stale = report::remove_stale_temps(&cli.out_dir);
    if stale > 0 {
        info!(files = stale, dir = %cli.out_dir.display(), "removed temp files left by an interrupted write");
    }

    let metrics = Arc::new(Metrics::new());
    let mut engine = Engine::new(EngineParams::from_cli(&cli));
    load_registry(&cli, &mut engine)?;
    let resumed = resume_checkpoint(&cli, &mut engine, &metrics)?;
    import_checkpoints(&cli, &mut engine, &metrics, resumed.as_ref())?;
    merge_registry(&mut engine);
    // The status line carries the registry figures from the first line on; the first
    // report round refreshes them.
    let (follow, _) = registry::follow_list(engine.registry.iter(), score::ScoreParams::from_cli(&cli));
    metrics.registry_size.store(engine.registry.len() as u64, Relaxed);
    metrics.follow_size.store(follow.len() as u64, Relaxed);
    metrics.stable_count.store(engine.registry.counts(follow.len()).stable as u64, Relaxed);
    metrics.wallets.store(engine.wallets.len() as u64, Relaxed);
    metrics.creators.store(engine.creators.len() as u64, Relaxed);
    let engine: SharedEngine = Arc::new(Mutex::new(engine));
    let shutdown = Shutdown::new();
    let (tx, rx) = tokio::sync::mpsc::channel::<ws::Frame>(cli.channel_capacity);
    let rx: SharedReceiver = Arc::new(tokio::sync::Mutex::new(rx));

    let ws_handle = {
        let (cli, key, metrics, shutdown) = (cli.clone(), key.clone(), metrics.clone(), shutdown.clone());
        spawn_supervised("websocket", shutdown.clone(), move || {
            ws::WsTask::new(cli.clone(), key.clone(), metrics.clone(), tx.clone(), shutdown.clone()).run()
        })
    };
    let engine_handle = {
        let (rx, engine, metrics, shutdown) = (rx.clone(), engine.clone(), metrics.clone(), shutdown.clone());
        spawn_supervised("engine", shutdown.clone(), move || {
            pipeline::engine_task(rx.clone(), engine.clone(), metrics.clone(), shutdown.clone())
        })
    };
    let reporter_handle = {
        let (cli, engine, metrics, shutdown) = (cli.clone(), engine.clone(), metrics.clone(), shutdown.clone());
        spawn_supervised("reporter", shutdown.clone(), move || {
            pipeline::reporter_task(cli.clone(), engine.clone(), metrics.clone(), shutdown.clone())
        })
    };
    let watchdog_handle = {
        let (cli, metrics, shutdown) = (cli.clone(), metrics.clone(), shutdown.clone());
        spawn_supervised("watchdog", shutdown.clone(), move || {
            watchdog::run(cli.clone(), metrics.clone(), shutdown.clone())
        })
    };

    // The first signal triggers the graceful shutdown (before anything is printed, so a
    // closed stdout cannot get in the way); a second one, at least SIGNAL_DEBOUNCE later,
    // exits at once. Duplicates inside the debounce (GNU `timeout` signals the pid and then
    // its process group; some supervisors do the same) must not cost the final reports.
    {
        let shutdown = shutdown.clone();
        tokio::spawn(async move {
            let first = termination_signal(exit_on_hup).await;
            let first_at = std::time::Instant::now();
            shutdown.trigger(first);
            info!(signal = first, "termination signal received; writing the final reports");
            stdout_line(&format!("\n{first}: writing the final reports (send it again to abort)..."));
            loop {
                let second = termination_signal(exit_on_hup).await;
                if first_at.elapsed() < SIGNAL_DEBOUNCE {
                    info!(signal = second, "duplicate termination signal ignored");
                    continue;
                }
                stderr_line(&format!("second signal ({second}): exiting without final reports"));
                std::process::exit(130);
            }
        });
    }

    shutdown.wait().await;
    let reason = shutdown.reason().unwrap_or_else(|| "shutdown".to_string());
    let fatal = shutdown.is_fatal();
    info!(%reason, fatal, "shutting down");
    if fatal {
        stdout_line(&format!("\nstopping: {reason}"));
    }
    for (name, h) in [
        ("websocket", ws_handle),
        ("engine", engine_handle),
        ("reporter", reporter_handle),
        ("watchdog", watchdog_handle),
    ] {
        if tokio::time::timeout(Duration::from_secs(10), h).await.is_err() {
            warn!(task = name, "did not stop within 10 s; continuing (a report write still in flight finishes before the final reports)");
        }
    }
    // Waits for any periodic write still in flight (report::OutputLock) before writing.
    match pipeline::final_reports(&cli, &engine, &metrics) {
        Ok(paths) => {
            let mut text = format!("final reports written ({reason}):");
            for p in &paths {
                text.push_str(&format!("\n  {}", p.display()));
            }
            text.push_str(&format!(
                "\ncredits used this run: {} ({} MB streamed, {} connections); log: {}",
                commas(metrics.credits_this_run() as u64),
                metrics.bytes.load(Relaxed) / 1_000_000,
                metrics.connections.load(Relaxed),
                logging::current_log_path(&cli.log_dir).display()
            ));
            stdout_line(&text);
            info!(reason = %reason, files = paths.len(), fatal, "final reports written; exiting");
        }
        Err(e) => {
            error!(error = %format!("{e:#}"), "final report write failed");
            stderr_line(&format!("final report write failed: {e:#}"));
        }
    }
    if fatal {
        stderr_line(&format!("pump-scorer: {reason}"));
        return Ok(2);
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sigign_mask_reads_the_hup_bit() {
        // as printed by /proc/<pid>/status: with nohup SIGHUP (bit 0) is ignored
        assert_eq!(sigign_mask("Name:\tx\nSigIgn:\t0000000000001005\nSigCgt:\t0\n") & 1, 1);
        assert_eq!(sigign_mask("SigIgn:\t0000000000001004\n") & 1, 0);
        assert_eq!(sigign_mask("SigCgt:\t0000000000000001\n"), 0);
        assert_eq!(sigign_mask("SigIgn:\tzz\n"), 0);
    }
}
