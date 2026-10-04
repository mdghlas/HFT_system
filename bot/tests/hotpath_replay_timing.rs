//! Proposed integration test — copy to bot/tests/hotpath_replay_timing.rs (review B, question 6).
//!
//! Replays recorded frames through the SAME `Pipeline` + `Runtime` the live run uses (shadow, the
//! live engine `FINAL_MATH_ENGINE_L1.json`, the live burst table resolved as a shadow plan with
//! `burst_first_batch` = 7 as in bot/config.burst.json) and times, per record, the time the
//! decision thread spends on it: a wrapper `Source` stamps `Instant::now()` when it hands a record
//! out and again when the pipeline asks for the next one; the difference is that record's whole
//! service time on the thread (decode, detect, decide, build+sign both batches, hand-off to the
//! shadow sender, the rows, the periodic work that `maybe_status` runs after it).
//!
//! The records are then classed: ACTED (the decision row says `act` for this signature), a
//! listed-signer frame that did not act, and the rest (not listed / non-trigger), with p50 / p99 /
//! max per class; and the periodic stalls (the 10 s checkpoint) show as the max of the "rest"
//! class.  The per-stage split inside an acted record comes from the unit test in
//! `templates/buy.rs` (`stage_costs_of_the_burst_build`) and from the second number printed here:
//! the trigger-age histogram of the runtime counters.
//!
//! Inputs (env, defaults are the 2026-10-03 laptop smoke run, ~47 MB):
//!   HFT_FRAMES = out_tiers_smoke/run_8/frames  (every *.hftf.gz inside, relative to bot/)
//!   HFT_LIST   = ../scorer/out_v1/follow_list.json
//!   HFT_ENGINE = engine/FINAL_MATH_ENGINE_L1.json
//!   HFT_CONFIG = config.burst.json   (relays, tip lists, executor, placeholder; shadow is forced)
//! Output: a temp dir under the scratch dir (HFT_OUT, default target/hotpath_timing), plus a
//! per-record CSV `service_ns.csv` (kind, sig, class, ns).
//!
//! Run (one job, nothing else compiling; --release or the numbers mean nothing):
//!   cd bot && nice -n 10 cargo test --release --jobs 2 --test hotpath_replay_timing -- --ignored --nocapture
//! Memory: one record of lookahead per file; the pipeline's state is a 25k-record run's.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use hft_bot::config::Config;
use hft_bot::engine_json::EngineConfig;
use hft_bot::frame::{kind, Record, Source};
use hft_bot::ingest::Pipeline;
use hft_bot::list::{ListHandle, ListSnapshot};
use hft_bot::metrics::MetricsTx;
use hft_bot::runtime::{Runtime, RuntimeCfg};
use hft_bot::streams::replay::{Pace, ReplaySource};
use hft_bot::streams::wsframe::{PreprocFrame, WsNotification, WsText};
use hft_bot::streams::LiveClock;
use hft_bot::types::StreamId;

struct Timed<S: Source> {
    inner: S,
    /// (kind, sig, handed-out instant) of the record the pipeline is working on
    open: Option<(u8, String, Instant)>,
    rows: Vec<(u8, String, u64)>,
}

fn sig_of(rec: &Record) -> String {
    match rec.kind {
        kind::WS_TEXT => std::str::from_utf8(&rec.payload)
            .ok()
            .and_then(|t| WsNotification::parse(t).ok())
            .and_then(|w| match w {
                WsText::Notification(n) => Some(n.signature.clone()),
                _ => None,
            })
            .unwrap_or_default(),
        kind::PREPROC => PreprocFrame::parse(&rec.payload).map(|f| bs58::encode(f.signature).into_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

impl<S: Source> Source for Timed<S> {
    fn id(&self) -> StreamId {
        self.inner.id()
    }
    fn next(&mut self) -> Option<Record> {
        let now = Instant::now();
        if let Some((k, s, t)) = self.open.take() {
            self.rows.push((k, s, (now - t).as_nanos() as u64));
        }
        let rec = self.inner.next()?;
        // the signature is read OUTSIDE the timed window
        let sig = sig_of(&rec);
        self.open = Some((rec.kind, sig, Instant::now()));
        Some(rec)
    }
}

fn pct(v: &mut [u64], q: f64) -> u64 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    v[((v.len() as f64 - 1.0) * q).round() as usize]
}

#[test]
#[ignore]
fn per_record_service_time_on_the_decision_thread() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let env = |k: &str, d: &str| std::env::var(k).map(PathBuf::from).unwrap_or_else(|_| root.join(d));
    let frames_dir = env("HFT_FRAMES", "out_tiers_smoke/run_8/frames");
    let list_path = env("HFT_LIST", "../scorer/out_v1/follow_list.json");
    let engine_path = env("HFT_ENGINE", "engine/FINAL_MATH_ENGINE_L1.json");
    let config_path = env("HFT_CONFIG", "config.burst.json");
    let out = env("HFT_OUT", "target/hotpath_timing");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&frames_dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(".hftf.gz")).collect();
    files.sort();
    assert!(!files.is_empty(), "no frames in {}", frames_dir.display());

    // the list is "loaded" at the first record, so `list.max_age_s` does not veto every decision
    let first_unix = {
        let mut s = ReplaySource::open(&files, Pace::parse("fast").unwrap()).unwrap();
        s.next().map(|r| r.recv_unix_ns).unwrap_or(0)
    };
    let list = ListSnapshot::load(&list_path, first_unix).unwrap();
    let cfg = Config::load(&config_path).unwrap();
    let engine = EngineConfig::load(&engine_path).unwrap();
    let table = engine.landing.burst.as_ref().expect("the live engine carries landing.burst");
    let mut plan = hft_bot::burst::BurstPlan::resolve(table, engine.landing.priority_fee.0, &cfg.relays, false).unwrap();
    plan.first_batch = usize::from(cfg.landing.burst_first_batch);
    eprintln!("burst: {} paths, first batch {}", plan.paths.len(), plan.first_batch);

    let mut pipeline = Pipeline::new(&out, "timing", ListHandle::new(list)).unwrap();
    pipeline.set_status_interval_s(cfg.ops.status_interval_s);
    pipeline.set_ops_intervals_s(cfg.ops.book_checkpoint_interval_s, cfg.ops.orphan_sweep_interval_s);
    pipeline.set_outcome_rule(cfg.streams.act_without_outcome, cfg.streams.unconfirmed_suspend_slots);
    let _ = pipeline.set_alt(&cfg.alt);
    pipeline.set_drift(cfg.drift.clone(), &out);
    let rcfg = RuntimeCfg {
        shadow: true,
        out_dir: out.clone(),
        relays: engine.landing.relays.clone(),
        tip_accounts: cfg.relay_tip_accounts(),
        tip_placeholder: cfg.shadow_tip_placeholder().unwrap(),
        executor: cfg.executor_program_id().unwrap(),
        v1_record_every: cfg.landing.v1_record_every,
        // recorded frames against the recorded list: the list's age counts from its `generated_at`
        // since 2026-10-03 (review G1), so a replay days later would skip every trigger as stale
        list_max_age_s: u64::MAX,
        config_risk: cfg.risk.clone(),
        nonce_pool_size: cfg.landing.nonce_pool_size,
        nonce_accounts: Vec::new(),
        service_relay: cfg.landing.service_relay.clone(),
        sell_verdict_slots: cfg.landing.sell_verdict_slots,
        reclaim_grace_slots: cfg.landing.reclaim_grace_slots,
        guard_mode: cfg.landing.guard_rule,
        reclaim_wait_slots: cfg.ops.reclaim_wait_slots,
        cu_limit_sweep: cfg.landing.cu_limit_sweep,
        burst: Some(Arc::new(plan)),
        leader_slot_offset: cfg.landing.leader_slot_offset,
        slot_leaders_refresh_s: cfg.landing.slot_leaders_refresh_s,
        slot_leaders_limit: cfg.landing.slot_leaders_limit,
        buy_envelope: cfg.landing.envelope.kind(),
        sell_envelope: cfg.landing.sell_envelope.kind(),
        fee_estimate_poll_ms: cfg.landing.fee_estimate_poll_ms,
        run_id: ReplaySource::run_id_of(&files).unwrap_or(0),
        live_clock: LiveClock::new(),
        paper: cfg.paper,
    };
    let hot = hft_bot::landing::shadow_keypair(&[7u8; 32]);
    let kill = Arc::new(std::sync::atomic::AtomicU8::new(0));
    let runtime = Runtime::new(&out, "timing", Arc::new(engine), rcfg, hot, MetricsTx::disabled(), kill).unwrap();
    pipeline.set_runtime(runtime);

    let mut src = Timed { inner: ReplaySource::open(&files, Pace::parse("fast").unwrap()).unwrap(), open: None, rows: Vec::with_capacity(1 << 16) };
    let never = AtomicBool::new(false);
    let t0 = Instant::now();
    pipeline.run(&mut src, &never);
    let wall = t0.elapsed();
    if let Some(r) = pipeline.runtime.as_mut() {
        r.finish_writes();
    }

    // which signatures acted / were listed: from the run's own rows
    let read = |name: &str| -> Vec<serde_json::Value> {
        std::fs::read_dir(&out)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(name))
            .flat_map(|p| std::fs::read_to_string(p).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect::<Vec<_>>())
            .collect()
    };
    let acted: HashSet<String> = read("decisions_").iter().filter(|v| v["decision"] == "act").filter_map(|v| v["sig"].as_str().map(String::from)).collect();
    let listed: HashSet<String> = read("triggers_").iter().filter_map(|v| v["sig"].as_str().map(String::from)).collect();

    let mut classes: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    let mut csv = String::from("kind,sig,class,ns\n");
    for (k, s, ns) in &src.rows {
        let class = if !s.is_empty() && acted.contains(s) {
            "acted"
        } else if !s.is_empty() && listed.contains(s) {
            "listed_not_acted"
        } else {
            "rest"
        };
        classes.entry(class).or_default().push(*ns);
        csv.push_str(&format!("{k},{s},{class},{ns}\n"));
    }
    std::fs::write(out.join("service_ns.csv"), csv).unwrap();
    eprintln!("records {} in {:.1} s wall; acted signatures {}", src.rows.len(), wall.as_secs_f64(), acted.len());
    for (c, v) in classes.iter_mut() {
        let n = v.len();
        let sum: u64 = v.iter().sum();
        let (p50, p99, max) = (pct(v, 0.5), pct(v, 0.99), pct(v, 1.0));
        eprintln!("{c:<18} n={n:>7}  p50={:>9.1} us  p99={:>9.1} us  max={:>9.1} us  total={:>8.1} ms", p50 as f64 / 1e3, p99 as f64 / 1e3, max as f64 / 1e3, sum as f64 / 1e6);
    }
    if let Some(r) = pipeline.runtime.as_ref() {
        eprintln!("runtime: acted {} intents {} second batches {} copies {}", r.counters.acted, r.counters.intents_built, r.counters.burst_second_batches, r.counters.copies_recorded);
    }
    // the five slowest "rest" records: the periodic work (checkpoint, hour roll / decode kit)
    let mut slow: Vec<&(u8, String, u64)> = src.rows.iter().collect();
    slow.sort_by_key(|r| std::cmp::Reverse(r.2));
    for r in slow.iter().take(8) {
        eprintln!("slow: kind {} {:.1} us {}", r.0, r.2 as f64 / 1e3, r.1);
    }
}
