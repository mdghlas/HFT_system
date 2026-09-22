//! The engine and reporter tasks.
//!
//! * `engine_task` drains the bounded channel, decodes each frame outside the engine lock,
//!   applies it under a short lock and publishes the counters the status line shows; a gap
//!   marker from the socket task is handed to the engine so overlapping triggers are voided.
//! * `reporter_task` runs four kinds of round on a [`Schedule`]: the top tables (wallets,
//!   creators, the follow list) every `--table-interval`, the report files (and the follow
//!   list when the registry changed) every `--report-interval`, the checkpoint (streamed
//!   from the live maps in short lock chunks) every `--checkpoint-interval`, and the
//!   registry files every `--registry-interval` (the dormant entries go to the archive
//!   first); the blocking file work runs off the async threads. Every snapshot is a
//!   registry round (`report::snapshot_and_update`).
//! * Every file writer holds `report::OutputLock` while it writes. A periodic writer that
//!   finds the shutdown triggered once it holds the lock skips its round, and
//!   `final_reports` (main thread, after shutdown) takes the lock before it writes, so it
//!   waits for an in-flight periodic write instead of racing it on the same files.

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use crate::config::Cli;
use crate::decode::{self, DECODE_BUF_LEN, Event, Parsed};
use crate::engine::{SharedEngine, lock_engine};
use crate::logging::stdout_line;
use crate::metrics::Metrics;
use crate::report::{self, CheckpointArgs, Snapshot};
use crate::score::ScoreParams;
use crate::shutdown::Shutdown;
use crate::ws::Frame;

pub type SharedReceiver = Arc<tokio::sync::Mutex<mpsc::Receiver<Frame>>>;

pub async fn engine_task(rx: SharedReceiver, engine: SharedEngine, metrics: Arc<Metrics>, shutdown: Shutdown) -> Result<()> {
    let mut rx = rx.lock().await;
    let mut buf = vec![0u8; DECODE_BUF_LEN];
    loop {
        let frame = tokio::select! {
            msg = rx.recv() => match msg {
                Some(f) => f,
                None => return Err(anyhow!("notification channel closed")),
            },
            _ = shutdown.wait() => return Ok(()),
        };
        match frame {
            Frame::Text(text) => handle_frame(&text, &mut buf, &engine, &metrics),
            Frame::Gap => {
                let mut eng = lock_engine(&engine);
                eng.note_gap();
                debug!(slot = eng.max_slot, "stream gap opened");
            }
        }
    }
}

fn handle_frame(text: &str, buf: &mut [u8], engine: &SharedEngine, metrics: &Metrics) {
    match decode::parse_message(text, buf) {
        Ok(Parsed::Notification(tx)) => {
            metrics.notifications.fetch_add(1, Relaxed);
            if tx.decode_failures > 0 {
                metrics.decode_failures.fetch_add(u64::from(tx.decode_failures), Relaxed);
                debug!(signature = %tx.signature, failures = tx.decode_failures, "event payload did not decode");
            }
            let mut trades = 0u64;
            let mut creates = 0u64;
            let mut completes = 0u64;
            for e in &tx.events {
                match e {
                    Event::Trade(_) => trades += 1,
                    Event::Create(_) => creates += 1,
                    Event::Complete(_) => completes += 1,
                }
            }
            metrics.trades.fetch_add(trades, Relaxed);
            metrics.creates.fetch_add(creates, Relaxed);
            metrics.completes.fetch_add(completes, Relaxed);
            let mut eng = lock_engine(engine);
            eng.apply(&tx);
            metrics.current_slot.store(eng.max_slot, Relaxed);
            metrics.mints.store(eng.mints_tracked() as u64, Relaxed);
            metrics.wallets.store(eng.wallets.len() as u64, Relaxed);
            metrics.creators.store(eng.creators.len() as u64, Relaxed);
            metrics.gaps.store(eng.stats.gaps, Relaxed);
            metrics.voided.store(eng.stats.voided, Relaxed);
        }
        Ok(Parsed::Failed { signature }) => debug!(%signature, "failed transaction ignored"),
        Ok(Parsed::SubscribeAck(v)) => debug!(result = %v, "late subscription acknowledgement"),
        Ok(Parsed::RpcError(e)) => {
            warn!(error = %e, "rpc error frame");
            metrics.set_last_error(e);
        }
        Ok(Parsed::Ignored) => debug!("ignored frame: {}", snippet(text)),
        Err(e) => {
            metrics.decode_failures.fetch_add(1, Relaxed);
            debug!(error = %e, "frame did not parse: {}", snippet(text));
        }
    }
}

fn snippet(text: &str) -> String {
    text.chars().take(160).collect()
}

/// Scores everything under the lock, runs the registry round and returns the snapshot.
fn take_snapshot(engine: &SharedEngine, cli: &Cli, metrics: &Metrics) -> Snapshot {
    let mut eng = lock_engine(engine);
    let snap = report::snapshot_and_update(&mut eng, ScoreParams::from_cli(cli));
    drop(eng);
    metrics.hot_listed.store(snap.counts.hot as u64, Relaxed);
    metrics.good_listed.store(snap.counts.good as u64, Relaxed);
    metrics.registry_size.store((snap.counts.registry_wallets + snap.counts.registry_creators) as u64, Relaxed);
    metrics.follow_size.store(snap.counts.follow_list as u64, Relaxed);
    metrics.stable_count.store(snap.counts.registry_stable as u64, Relaxed);
    metrics.archive_index.store(snap.counts.registry_archive_index as u64, Relaxed);
    snap
}

/// Prints the three tables to the terminal and logs them under the `table` target.
pub fn print_tables(cli: &Cli, snap: &Snapshot) {
    let w = report::render_wallet_table(snap, cli.top_wallets);
    let c = report::render_creator_table(snap, cli.top_creators);
    let f = report::render_follow_table(snap, cli.top_follow);
    stdout_line(&format!("\n{w}\n{c}\n{f}"));
    info!(target: "table", "\n{w}\n{c}\n{f}");
    debug!(
        wallets_listed = snap.counts.wallets_listed,
        creators_listed = snap.counts.creators_listed,
        hot = snap.counts.hot,
        good = snap.counts.good,
        registry = snap.counts.registry_wallets + snap.counts.registry_creators,
        follow_list = snap.counts.follow_list,
        "tables printed"
    );
}

/// Writes the report files (and the follow list when the registry changed) off the async
/// threads; skipped (the final reports take over) when the shutdown has been triggered by
/// the time the output lock is held.
pub async fn write_reports_async(cli: Arc<Cli>, snap: Snapshot, engine: SharedEngine, metrics: Arc<Metrics>, shutdown: Shutdown) {
    let res = tokio::task::spawn_blocking(move || {
        let lock = report::lock_outputs();
        if shutdown.is_triggered() {
            return Ok(None);
        }
        report::write_reports(&cli, &snap, &engine, &lock, false).map(Some)
    })
    .await;
    match res {
        Ok(Ok(Some(w))) => {
            metrics.reports_written.fetch_add(1, Relaxed);
            info!(
                files = w.paths.len(),
                follow_list = if w.follow_written { "written" } else { "unchanged, skipped" },
                first = %w.paths.first().map(|p| p.display().to_string()).unwrap_or_default(),
                "reports written"
            );
        }
        Ok(Ok(None)) => info!("periodic report write skipped: shutting down, the final reports take over"),
        Ok(Err(e)) => {
            warn!(error = %format!("{e:#}"), "report write failed");
            metrics.set_last_error(format!("report write failed: {e}"));
        }
        Err(e) => warn!(error = %e, "report writer panicked"),
    }
}

/// The registry round off the async threads (archive the dormant entries, rewrite
/// `registry.json` / `registry.csv`); skipped when the shutdown has been triggered by the
/// time the output lock is held (the final reports run the round).
pub async fn write_registry_async(cli: Arc<Cli>, engine: SharedEngine, metrics: Arc<Metrics>, shutdown: Shutdown) {
    let started = Instant::now();
    let res = tokio::task::spawn_blocking(move || {
        let lock = report::lock_outputs();
        if shutdown.is_triggered() {
            return Ok(None);
        }
        report::write_registry_files(&cli, &engine, &lock).map(Some)
    })
    .await;
    match res {
        Ok(Ok(Some(w))) => {
            metrics.archive_index.store(w.index as u64, Relaxed);
            info!(
                entries = w.entries,
                archived = w.archived,
                archive_index = w.index,
                ms = started.elapsed().as_millis() as u64,
                "registry written (dormant entries appended to registry_archive.jsonl and dropped from memory)"
            );
        }
        Ok(Ok(None)) => info!("periodic registry write skipped: shutting down, the final reports take over"),
        Ok(Err(e)) => {
            warn!(error = %format!("{e:#}"), "registry write failed");
            metrics.set_last_error(format!("registry write failed: {e}"));
        }
        Err(e) => warn!(error = %e, "registry writer panicked"),
    }
}

/// The kinds of round the reporter runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    Table,
    Report,
    Checkpoint,
    Registry,
}

const ROUNDS: [Round; 4] = [Round::Table, Round::Report, Round::Checkpoint, Round::Registry];

/// When each kind of round is next due. A round is due once its own interval has passed
/// since it last ran (or since the start): a report round never brings the registry
/// round forward, and a long write delays the following round of the same kind by a full
/// interval instead of bunching missed rounds.
#[derive(Clone, Debug)]
pub struct Schedule {
    intervals: [Duration; 4],
    next: [Instant; 4],
}

impl Schedule {
    /// First rounds one interval after `now` (nothing runs at the start: the banner just
    /// printed and the files were just loaded).
    pub fn new(now: Instant, table: Duration, report: Duration, checkpoint: Duration, registry: Duration) -> Self {
        let intervals = [table, report, checkpoint, registry];
        Self {
            intervals,
            next: intervals.map(|i| now + i),
        }
    }

    /// The next round and when it is due: the earliest deadline, ties in the order table,
    /// report, checkpoint, registry.
    pub fn next_due(&self) -> (Round, Instant) {
        let mut best = 0;
        for i in 1..ROUNDS.len() {
            if self.next[i] < self.next[best] {
                best = i;
            }
        }
        (ROUNDS[best], self.next[best])
    }

    /// Marks `round` as run at `now`; it is next due one interval later.
    pub fn done(&mut self, round: Round, now: Instant) {
        let i = ROUNDS.iter().position(|r| *r == round).unwrap_or(0);
        self.next[i] = now + self.intervals[i];
    }
}

fn checkpoint_path(cli: &Cli) -> std::path::PathBuf {
    report::checkpoint_path(&cli.out_dir)
}

/// Streams the checkpoint from the engine off the async threads; skipped (the final
/// checkpoint takes over) when the shutdown has been triggered by the time the output lock
/// is held.
pub async fn write_checkpoint_async(cli: Arc<Cli>, engine: SharedEngine, metrics: Arc<Metrics>, shutdown: Shutdown) {
    let m = metrics.clone();
    let started = std::time::Instant::now();
    let res = tokio::task::spawn_blocking(move || {
        let lock = report::lock_outputs();
        if shutdown.is_triggered() {
            return Ok(None);
        }
        let args = CheckpointArgs {
            engine: &engine,
            credits_used: m.credits(),
            bytes_streamed: m.bytes_total(),
        };
        let path = checkpoint_path(&cli);
        report::write_checkpoint(&path, &args, &lock).map(|()| Some(path))
    })
    .await;
    match res {
        Ok(Ok(Some(path))) => {
            let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            info!(path = %path.display(), bytes, ms = started.elapsed().as_millis() as u64, "checkpoint written");
        }
        Ok(Ok(None)) => info!("periodic checkpoint skipped: shutting down, the final checkpoint takes over"),
        Ok(Err(e)) => {
            warn!(error = %format!("{e:#}"), "checkpoint write failed");
            metrics.set_last_error(format!("checkpoint write failed: {e}"));
        }
        Err(e) => warn!(error = %e, "checkpoint writer panicked"),
    }
}

pub async fn reporter_task(cli: Arc<Cli>, engine: SharedEngine, metrics: Arc<Metrics>, shutdown: Shutdown) -> Result<()> {
    let floor = Duration::from_secs(5);
    let mut schedule = Schedule::new(
        Instant::now(),
        cli.table_interval.max(floor),
        cli.report_interval.max(floor),
        cli.checkpoint_interval.max(floor),
        cli.registry_interval.max(floor),
    );
    loop {
        let (round, at) = schedule.next_due();
        // Shutdown first: a deadline that passed during a long write must not start
        // another round once the shutdown has been triggered.
        tokio::select! {
            biased;
            _ = shutdown.wait() => return Ok(()),
            _ = tokio::time::sleep_until(tokio::time::Instant::from_std(at)) => {}
        }
        match round {
            Round::Table => {
                let snap = take_snapshot(&engine, &cli, &metrics);
                print_tables(&cli, &snap);
            }
            Round::Report => {
                let snap = take_snapshot(&engine, &cli, &metrics);
                write_reports_async(cli.clone(), snap, engine.clone(), metrics.clone(), shutdown.clone()).await;
            }
            Round::Checkpoint => write_checkpoint_async(cli.clone(), engine.clone(), metrics.clone(), shutdown.clone()).await,
            Round::Registry => write_registry_async(cli.clone(), engine.clone(), metrics.clone(), shutdown.clone()).await,
        }
        schedule.done(round, Instant::now());
    }
}

/// Final reports on shutdown (tables, report files, the follow list whether or not the
/// registry changed, the registry round and the checkpoint), synchronously. Takes the
/// output lock first, so a periodic write still in flight finishes before the final files
/// are written and nothing can rename an older file over them afterwards.
pub fn final_reports(cli: &Cli, engine: &SharedEngine, metrics: &Metrics) -> Result<Vec<std::path::PathBuf>> {
    let waiting = Instant::now();
    let lock = report::lock_outputs();
    let waited = waiting.elapsed();
    if waited >= Duration::from_millis(100) {
        info!(ms = waited.as_millis() as u64, "waited for an in-flight report or checkpoint write before the final reports");
    }
    let snap = take_snapshot(engine, cli, metrics);
    print_tables(cli, &snap);
    let mut w = report::write_reports(cli, &snap, engine, &lock, true)?;
    let r = report::write_registry_files(cli, engine, &lock)?;
    info!(entries = r.entries, archived = r.archived, archive_index = r.index, "final registry written");
    w.paths.extend(r.paths);
    let args = CheckpointArgs {
        engine,
        credits_used: metrics.credits(),
        bytes_streamed: metrics.bytes_total(),
    };
    let path = checkpoint_path(cli);
    report::write_checkpoint(&path, &args, &lock)?;
    w.paths.push(path);
    metrics.reports_written.fetch_add(1, Relaxed);
    Ok(w.paths)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::engine::{Engine, EngineParams};
    use clap::Parser;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;

    /// The shutdown race of the review: a periodic write still in flight (here a thread
    /// holding the output lock) must finish before the final reports write the same files.
    #[test]
    fn final_reports_wait_for_an_in_flight_write() {
        let dir = std::env::temp_dir().join(format!("pump-scorer-final-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cli = Cli::parse_from(["pump-scorer", "--out-dir", dir.to_str().unwrap()]);
        let engine: SharedEngine = Arc::new(Mutex::new(Engine::new(EngineParams::from_cli(&cli))));
        let metrics = Metrics::new();
        let released = Arc::new(AtomicBool::new(false));
        let (locked_tx, locked_rx) = std::sync::mpsc::channel();
        let writer = std::thread::spawn({
            let released = released.clone();
            move || {
                let _lock = report::lock_outputs();
                locked_tx.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(300));
                released.store(true, Relaxed);
            }
        });
        locked_rx.recv().unwrap();
        let paths = final_reports(&cli, &engine, &metrics).unwrap();
        assert!(released.load(Relaxed), "the final reports ran while a write was in flight");
        writer.join().unwrap();
        assert_eq!(paths.len(), 11, "6 report files, the follow list pair, the registry pair, the checkpoint: {paths:?}");
        assert!(dir.join("registry.json").exists() && dir.join("follow_list.json").exists());
        assert!(!dir.join("registry_archive.jsonl").exists(), "nothing was dormant, so nothing was appended");
        assert!(report::load_checkpoint(&dir.join("state.json")).is_ok());
        assert_eq!(metrics.reports_written.load(Relaxed), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The registry write is due on its own interval only: report rounds (and table and
    /// checkpoint rounds) never bring it forward, and a run of the schedule over an hour
    /// yields exactly one registry round, at the hour.
    #[test]
    fn registry_round_is_due_on_its_own_interval_only() {
        let m = Duration::from_secs(60);
        let t0 = Instant::now();
        let mut s = Schedule::new(t0, 5 * m, 15 * m, 10 * m, 60 * m);
        let mut rounds: Vec<(Round, Duration)> = Vec::new();
        loop {
            let (round, at) = s.next_due();
            if at > t0 + 60 * m {
                break;
            }
            rounds.push((round, at - t0));
            s.done(round, at);
        }
        let registry: Vec<Duration> = rounds.iter().filter(|(r, _)| *r == Round::Registry).map(|(_, at)| *at).collect();
        assert_eq!(registry, [60 * m], "one registry round, at the hour: {rounds:?}");
        let reports: Vec<Duration> = rounds.iter().filter(|(r, _)| *r == Round::Report).map(|(_, at)| *at).collect();
        assert_eq!(reports, [15 * m, 30 * m, 45 * m, 60 * m]);
        assert_eq!(rounds.iter().filter(|(r, _)| *r == Round::Table).count(), 12);
        assert_eq!(rounds.iter().filter(|(r, _)| *r == Round::Checkpoint).count(), 6);
        // at the hour every kind is due: the fixed order table, report, checkpoint, registry
        let at_hour: Vec<Round> = rounds.iter().filter(|(_, at)| *at == 60 * m).map(|(r, _)| *r).collect();
        assert_eq!(at_hour, [Round::Table, Round::Report, Round::Checkpoint, Round::Registry]);
        // a slow registry write delays the next one by a full interval (no bunching)
        s.done(Round::Registry, t0 + 62 * m);
        let next_registry = (0..40)
            .find_map(|_| {
                let (r, at) = s.next_due();
                s.done(r, at);
                (r == Round::Registry).then_some(at - t0)
            })
            .unwrap();
        assert_eq!(next_registry, 122 * m);
        // the registry interval alone can be short: a 30 s registry with 15 min reports
        let s = Schedule::new(t0, 5 * m, 15 * m, 10 * m, Duration::from_secs(30));
        let (r, at) = s.next_due();
        assert_eq!((r, at - t0), (Round::Registry, Duration::from_secs(30)));
    }
}
