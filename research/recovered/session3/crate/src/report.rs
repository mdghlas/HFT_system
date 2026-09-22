//! Reports: ranked snapshots of the accumulators, aligned terminal tables (wallets, creators
//! and the follow list), JSON and CSV files written atomically (temp file then rename),
//! compact timestamped snapshots of the top of the ranking with retention, the registry and
//! follow-list files (`registry.rs`), and the state checkpoint that a restart resumes from.
//!
//! A report round is [`snapshot_and_update`]: score every accumulator under the engine lock,
//! feed the registry (add newly qualifying entries, update registered ones), age it, hand the
//! books their eviction-protected keys, and attach the follow list to the snapshot that the
//! writers then use off the lock. [`write_reports`] writes the report files and, when the
//! registry changed since the last time (or on shutdown), the follow list. The registry
//! files have their own round, [`write_registry_files`] (every `--registry-interval` and
//! on shutdown): the dormant entries are appended to `registry_archive.jsonl` and dropped
//! from memory first, chunk by chunk under short engine locks, then `registry.json` and
//! `registry.csv` are streamed from what is left.
//!
//! The checkpoint is streamed from the live maps straight into the file, never cloned or
//! held as one JSON string, and the engine lock is taken for `CHECKPOINT_CHUNK` entries at
//! a time (a few milliseconds), so a 300 MB checkpoint at the accumulator caps never stalls
//! the engine task for the second its serialisation takes. At start,
//! [`startup_checkpoint`] reloads `<out-dir>/state.json` when it exists (no flag needed),
//! moves it aside under `--fresh`, migrates an older layout in memory (`import.rs`) and
//! refuses only one older than `MIN_CHECKPOINT_VERSION`, with a message that names the
//! flag, so a restart continues the same analysis and the same credit meter.
//!
//! Two writers can never corrupt an output file: every temp file has a unique name (process
//! id and a sequence number) and is renamed only after a complete flush, and every writer
//! of the output directory (the periodic report and checkpoint writers on blocking threads,
//! the final reports on shutdown) holds [`OutputLock`], so the final reports wait for an
//! in-flight write instead of racing it and no periodic write can rename an older file over
//! the final one. Temp files left behind by a killed process are removed at start.

use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

use anyhow::{Context, Result, bail};
use serde::Serialize;
use tracing::info;

use crate::config::{CREATOR_POSITIONS, Cli};
use crate::decode::Pubkey;
use crate::engine::{CHECKPOINT_VERSION, Checkpoint, Engine, EngineStats, ImportMark, MIN_CHECKPOINT_VERSION, lock_engine};
use crate::import;
use crate::registry::{self, EntrySink, FollowCounts, FollowEntry, Now, RegistryCounts, Role};
use crate::score::{self, AllTime, CreatorAcc, CreatorScore, ScoreParams, WalletAcc, WalletScore};

/// Candidates (unlisted entries) kept in the JSON files.
const MAX_CANDIDATES: usize = 50;
/// Candidates shown under the terminal tables.
const TABLE_CANDIDATES: usize = 5;
/// Accumulators serialised per engine-lock acquisition while writing the checkpoint, and
/// registry entries looked up per acquisition while writing the registry files.
const CHECKPOINT_CHUNK: usize = 500;
/// Temp file suffix; `remove_stale_temps` recognises leftovers by it.
const TMP_SUFFIX: &str = ".tmp";

/// Serialises every writer of the output directory (see the module comment).
static OUTPUT_LOCK: Mutex<()> = Mutex::new(());
/// Makes every temp file name unique inside the process.
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Proof that the holder is the only writer of the output directory; `write_reports` and
/// `write_checkpoint` require one. Take it with [`lock_outputs`] and drop it after the
/// round; a periodic writer that finds the shutdown triggered once it holds the lock should
/// skip its round, the final reports take over.
pub struct OutputLock {
    _guard: MutexGuard<'static, ()>,
}

/// Blocks until no other writer holds the output lock (poisoning is ignored: the lock only
/// serialises, it protects no data).
pub fn lock_outputs() -> OutputLock {
    OutputLock {
        _guard: OUTPUT_LOCK.lock().unwrap_or_else(|e| e.into_inner()),
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Counts {
    pub mints_tracked: usize,
    pub pending_triggers: usize,
    pub wallets_tracked: usize,
    pub creators_tracked: usize,
    pub wallets_listed: usize,
    pub creators_listed: usize,
    /// Confirmed entries among those meeting the listing rule.
    pub wallets_confirmed: usize,
    pub creators_confirmed: usize,
    /// Entries meeting the listing rule but left out of the ranked list by `--confirmed-only`.
    pub wallets_hidden_provisional: usize,
    pub creators_hidden_provisional: usize,
    pub hot: usize,
    pub strict: usize,
    pub cold: usize,
    pub good: usize,
    pub strong: usize,
    pub bad: usize,
    pub wallets_evicted: u64,
    pub creators_evicted: u64,
    /// Listed entries that are stable.
    pub wallets_stable: usize,
    pub creators_stable: usize,
    /// Registry and follow list sizes (see `registry.rs`).
    pub registry_wallets: usize,
    pub registry_creators: usize,
    pub registry_stable: usize,
    pub registry_active: usize,
    pub registry_idle: usize,
    pub registry_dormant: usize,
    /// Archive index records in memory, entries archived and reactivated this run.
    pub registry_archive_index: usize,
    pub registry_archived: u64,
    pub registry_reactivated: u64,
    pub follow_list: usize,
    /// Accumulators shielded from eviction, and evictions that had to fall back to plain LRU.
    pub wallets_protected: usize,
    pub creators_protected: usize,
    pub protected_fallbacks: u64,
    pub engine: EngineStats,
}

/// A ranked, self-contained view of the engine at one instant.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub generated_at: String,
    pub slot: u64,
    pub now: Now,
    pub wallets: Vec<WalletScore>,
    pub wallet_candidates: Vec<WalletScore>,
    pub creators: Vec<CreatorScore>,
    pub creator_candidates: Vec<CreatorScore>,
    pub counts: Counts,
    /// Scores of the accumulators the registry must see this round (newly qualifying or
    /// already registered); taken by `snapshot_and_update`.
    pub registry_wallets: Vec<WalletScore>,
    pub registry_creators: Vec<CreatorScore>,
    /// The registry counts of the round and the follow list.
    pub registry_counts: RegistryCounts,
    pub follow_list: Vec<FollowEntry>,
    pub follow_counts: FollowCounts,
    /// The registry's change counter the follow list was built at, and whether the
    /// registry changed since the last follow-list write (the list is written only then).
    pub registry_change_seq: u64,
    pub follow_dirty: bool,
}

/// Scores every wallet and creator and ranks them (sharpe, then edge). Under
/// `--confirmed-only` a listed but provisional entry is counted and left out (it is not a
/// candidate either: candidates are the entries below the listing rule). Accumulators
/// without outcomes (seeded from the registry) are skipped. The registry is not touched:
/// see [`snapshot_and_update`].
pub fn build_snapshot(engine: &Engine, p: ScoreParams) -> Snapshot {
    let now = engine.max_slot;
    let mut counts = Counts {
        mints_tracked: engine.mints_tracked(),
        pending_triggers: engine.pending_triggers(),
        wallets_tracked: engine.wallets.len(),
        creators_tracked: engine.creators.len(),
        wallets_evicted: engine.wallets.evicted,
        creators_evicted: engine.creators.evicted,
        wallets_protected: engine.wallets.protected_len(),
        creators_protected: engine.creators.protected_len(),
        protected_fallbacks: engine.wallets.protected_fallbacks + engine.creators.protected_fallbacks,
        engine: engine.stats.clone(),
        ..Counts::default()
    };
    let mut wallets = Vec::new();
    let mut wallet_candidates = Vec::new();
    let mut registry_wallets = Vec::new();
    for (k, acc) in &engine.wallets.map {
        if acc.outcomes.is_empty() {
            continue;
        }
        let s = score::score_wallet(*k, acc, now, p);
        if s.class.is_hot() {
            counts.hot += 1;
        }
        match s.class {
            score::WalletClass::Strict => counts.strict += 1,
            score::WalletClass::Cold => counts.cold += 1,
            score::WalletClass::Hot | score::WalletClass::Neutral => {}
        }
        if engine.registry.wallet_qualifies(&s) || engine.registry.tracks(k, Role::Wallet) {
            registry_wallets.push(s.clone());
        }
        if !s.listed {
            wallet_candidates.push(s);
        } else {
            if s.stable {
                counts.wallets_stable += 1;
            }
            if s.conf.is_confirmed() {
                counts.wallets_confirmed += 1;
                wallets.push(s);
            } else if p.confirmed_only {
                counts.wallets_hidden_provisional += 1;
            } else {
                wallets.push(s);
            }
        }
    }
    let mut creators = Vec::new();
    let mut creator_candidates = Vec::new();
    let mut registry_creators = Vec::new();
    for (k, acc) in &engine.creators.map {
        if acc.outcomes.is_empty() {
            continue;
        }
        let s = score::score_creator(*k, acc, now, p);
        if s.class.is_good() {
            counts.good += 1;
        }
        match s.class {
            score::CreatorClass::Strong => counts.strong += 1,
            score::CreatorClass::Bad => counts.bad += 1,
            score::CreatorClass::Good | score::CreatorClass::Neutral => {}
        }
        if engine.registry.creator_qualifies(&s) || engine.registry.tracks(k, Role::Creator) {
            registry_creators.push(s.clone());
        }
        if !s.listed {
            creator_candidates.push(s);
        } else {
            if s.stable {
                counts.creators_stable += 1;
            }
            if s.conf.is_confirmed() {
                counts.creators_confirmed += 1;
                creators.push(s);
            } else if p.confirmed_only {
                counts.creators_hidden_provisional += 1;
            } else {
                creators.push(s);
            }
        }
    }
    wallets.sort_by(|a, b| score::rank_order(a.sharpe, a.edge_pos1, &a.wallet, b.sharpe, b.edge_pos1, &b.wallet));
    creators.sort_by(|a, b| score::rank_order(a.sharpe, a.edge_pos1, &a.creator, b.sharpe, b.edge_pos1, &b.creator));
    // Candidates have too few samples for a sharpe; order them by edge, then sample count.
    wallet_candidates.sort_by(|a, b| {
        b.edge_pos1
            .total_cmp(&a.edge_pos1)
            .then_with(|| b.n.cmp(&a.n))
            .then_with(|| a.wallet.cmp(&b.wallet))
    });
    wallet_candidates.truncate(MAX_CANDIDATES);
    creator_candidates.sort_by(|a, b| {
        b.edge_pos1
            .total_cmp(&a.edge_pos1)
            .then_with(|| b.launches.cmp(&a.launches))
            .then_with(|| a.creator.cmp(&b.creator))
    });
    creator_candidates.truncate(MAX_CANDIDATES);
    counts.wallets_listed = wallets.len();
    counts.creators_listed = creators.len();
    let at = engine.now();
    Snapshot {
        generated_at: at.stamp(),
        slot: now,
        now: at,
        wallets,
        wallet_candidates,
        creators,
        creator_candidates,
        counts,
        registry_wallets,
        registry_creators,
        registry_counts: RegistryCounts::default(),
        follow_list: Vec::new(),
        follow_counts: FollowCounts::default(),
        registry_change_seq: 0,
        follow_dirty: false,
    }
}

/// One report round: scores everything, feeds and ages the registry, refreshes the books'
/// eviction protection and attaches the follow list (built by reference: the round clones
/// no registry entry).
pub fn snapshot_and_update(eng: &mut Engine, p: ScoreParams) -> Snapshot {
    let mut snap = build_snapshot(eng, p);
    let now = snap.now;
    eng.registry.start_round();
    for s in std::mem::take(&mut snap.registry_wallets) {
        eng.registry.observe_wallet(&s, &now);
    }
    for s in std::mem::take(&mut snap.registry_creators) {
        eng.registry.observe_creator(&s, &now);
    }
    eng.refresh_protection();
    snap.counts.wallets_protected = eng.wallets.protected_len();
    snap.counts.creators_protected = eng.creators.protected_len();
    let (list, follow_counts) = registry::follow_list(eng.registry.iter(), p);
    snap.follow_list = list;
    snap.follow_counts = follow_counts;
    eng.registry.set_last_follow_total(snap.follow_counts.total);
    snap.registry_counts = eng.registry.counts(snap.follow_counts.total);
    snap.registry_change_seq = eng.registry.change_seq();
    snap.follow_dirty = eng.registry.follow_dirty();
    let c = &snap.registry_counts;
    snap.counts.registry_wallets = c.wallets;
    snap.counts.registry_creators = c.creators;
    snap.counts.registry_stable = c.stable;
    snap.counts.registry_active = c.active;
    snap.counts.registry_idle = c.idle;
    snap.counts.registry_dormant = c.dormant;
    snap.counts.registry_archive_index = c.archive_index;
    snap.counts.registry_archived = c.archived;
    snap.counts.registry_reactivated = c.reactivated;
    snap.counts.follow_list = c.follow_list;
    snap
}

// ---------------------------------------------------------------------------------------
// terminal tables
// ---------------------------------------------------------------------------------------

/// `label share%` for the route column.
fn route_cell(label: &str, share: f64) -> String {
    if share <= 0.0 {
        "-".to_string()
    } else {
        format!("{label} {:.0}%", share * 100.0)
    }
}

/// `yes` / `-` for the boolean columns.
fn yn(b: bool) -> &'static str {
    if b { "yes" } else { "-" }
}

fn wallet_row(rank: usize, s: &WalletScore) -> String {
    format!(
        "{:>3}  {:<13} {:<6} {:<4} {:<3} {:<3} {:>5.2} {:>4} {:>5} {:>+8.3} {:>7.2} {:>6.1} {:>5.2} {:>7.2} {:>7.2} {:>7.2} {:>5.1} {:>5.2} {:>+7.3} {:>6.1} {:>5.2} {:>5.2} {:>4} {:>5.1} {:<18} {:>8.1}",
        rank,
        s.wallet.short(),
        s.class.label(),
        s.conf.label(),
        yn(s.stable),
        yn(s.motion),
        s.follow_score,
        s.n,
        s.mints,
        s.edge_pos1,
        s.sharpe,
        s.t_stat,
        s.win,
        s.p_g_ge1,
        s.f5_median,
        s.f5_others_median,
        s.followers_5,
        s.hit,
        s.flow,
        s.curve_sol,
        s.size_sol,
        s.creator_sold,
        s.all_time.days_active,
        s.all_time.triggers_per_active_day,
        route_cell(&s.route, s.route_share),
        s.hours_since_seen,
    )
}

/// Top wallets by sharpe, with the position-1 edge, `P(G >= 1)`, the study statistics, the
/// noise filters (`F5oth`, `fol`, `conf`, `t`), the stability / motion flags, the follow
/// score, the day counts and the dominant route.
pub fn render_wallet_table(snap: &Snapshot, top: usize) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "WALLETS TO FOLLOW  (slot {}, {} listed of {} tracked, {} confirmed, {} stable{}; hot {} / strict {} / cold {}; edge measured at fill position 1 = right behind the trigger, SOL per 1 SOL)\n",
        snap.slot,
        snap.counts.wallets_listed,
        snap.counts.wallets_tracked,
        snap.counts.wallets_confirmed,
        snap.counts.wallets_stable,
        hidden_note(snap.counts.wallets_hidden_provisional),
        snap.counts.hot,
        snap.counts.strict,
        snap.counts.cold
    ));
    out.push_str(&format!(
        "{:>3}  {:<13} {:<6} {:<4} {:<3} {:<3} {:>5} {:>4} {:>5} {:>8} {:>7} {:>6} {:>5} {:>7} {:>7} {:>7} {:>5} {:>5} {:>7} {:>6} {:>5} {:>5} {:>4} {:>5} {:<18} {:>8}\n",
        "#", "wallet", "class", "conf", "stb", "mot", "score", "n", "mints", "edge@1", "sharpe", "t", "win", "P(G>=1)", "F5med", "F5oth", "fol", "hit", "flow", "curve", "size", "csold", "days", "act/d", "route", "since(h)"
    ));
    if snap.wallets.is_empty() {
        out.push_str("  (no wallet has reached the listing rule yet: min samples on 2 distinct mints)\n");
    }
    for (i, s) in snap.wallets.iter().take(top).enumerate() {
        out.push_str(&wallet_row(i + 1, s));
        out.push('\n');
    }
    if !snap.wallet_candidates.is_empty() {
        out.push_str(&format!("  candidates (below the listing rule), top {} by edge:\n", TABLE_CANDIDATES));
        for (i, s) in snap.wallet_candidates.iter().take(TABLE_CANDIDATES).enumerate() {
            out.push_str("  c");
            out.push_str(&wallet_row(i + 1, s)[3..]);
            out.push('\n');
        }
    }
    out
}

/// `, N provisional hidden (--confirmed-only)` when the flag left entries out.
fn hidden_note(hidden: usize) -> String {
    if hidden == 0 {
        String::new()
    } else {
        format!(", {hidden} provisional hidden by --confirmed-only")
    }
}

fn creator_row(rank: usize, s: &CreatorScore) -> String {
    let e = &s.edge_by_position;
    format!(
        "{:>3}  {:<13} {:<6} {:<4} {:<3} {:<3} {:>5.2} {:>4} {:>+8.3} {:>+8.3} {:>+8.3} {:>+8.3} {:>7.2} {:>6.1} {:>5.2} {:>7.2} {:>7.2} {:>7.2} {:>5.1} {:>6.1} {:>5.2} {:>5.1} {:>4} {:>5.1} {:<18} {:>8.1}",
        rank,
        s.creator.short(),
        s.class.label(),
        s.conf.label(),
        yn(s.stable),
        yn(s.motion),
        s.follow_score,
        s.launches,
        e[0],
        e[1],
        e[2],
        e[4],
        s.sharpe,
        s.t_stat,
        s.win_by_position[0],
        s.p_g_ge1,
        s.f5_median,
        s.f5_others_median,
        s.followers_5,
        s.reach_sol,
        s.rug_rate,
        s.dev_buy_sol,
        s.all_time.days_active,
        s.all_time.triggers_per_active_day,
        route_cell(&s.launch_route, s.launch_route_share),
        s.hours_since_seen,
    )
}

/// Top creators by sharpe with the position decay (positions 1, 2, 3 and 5), the noise
/// filters, the stability / motion flags, the follow score and the dominant launch route.
pub fn render_creator_table(snap: &Snapshot, top: usize) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "CREATORS TO FOLLOW  (slot {}, {} listed of {} tracked, {} confirmed, {} stable{}; good {} / strong {} / bad {}; pos k = k-1 buys landed between the dev buy and our fill)\n",
        snap.slot,
        snap.counts.creators_listed,
        snap.counts.creators_tracked,
        snap.counts.creators_confirmed,
        snap.counts.creators_stable,
        hidden_note(snap.counts.creators_hidden_provisional),
        snap.counts.good,
        snap.counts.strong,
        snap.counts.bad
    ));
    out.push_str(&format!(
        "{:>3}  {:<13} {:<6} {:<4} {:<3} {:<3} {:>5} {:>4} {:>8} {:>8} {:>8} {:>8} {:>7} {:>6} {:>5} {:>7} {:>7} {:>7} {:>5} {:>6} {:>5} {:>5} {:>4} {:>5} {:<18} {:>8}\n",
        "#", "creator", "class", "conf", "stb", "mot", "score", "n", "pos1", "pos2", "pos3", "pos5", "sharpe", "t", "win@1", "P(G>=1)", "F5med", "F5oth", "fol", "reach", "rug", "dev", "days", "act/d", "route", "since(h)"
    ));
    if snap.creators.is_empty() {
        out.push_str("  (no creator has reached the listing rule yet: min samples launches)\n");
    }
    for (i, s) in snap.creators.iter().take(top).enumerate() {
        out.push_str(&creator_row(i + 1, s));
        out.push('\n');
    }
    if !snap.creator_candidates.is_empty() {
        out.push_str(&format!("  candidates (below the listing rule), top {} by edge:\n", TABLE_CANDIDATES));
        for (i, s) in snap.creator_candidates.iter().take(TABLE_CANDIDATES).enumerate() {
            out.push_str("  c");
            out.push_str(&creator_row(i + 1, s)[3..]);
            out.push('\n');
        }
    }
    out
}

/// Table label of a registry class name (`HOT`, `STRICT`, ..., `-` for neutral).
fn class_label(name: &str) -> String {
    if name == "neutral" { "-".to_string() } else { name.to_uppercase() }
}

/// The top of the follow list: what the bot loads, ranked by group and follow score.
pub fn render_follow_table(snap: &Snapshot, top: usize) -> String {
    let mut out = String::new();
    let c = &snap.follow_counts;
    let r = &snap.registry_counts;
    out.push_str(&format!(
        "FOLLOW LIST (registry)  (slot {}, {} entries: {} stable / {} confirmed / {} provisional; left out: {} dormant, {} cold or bad, {} by flags; registry {} wallets / {} creators, {} active / {} idle / {} dormant; ranked by follow_score inside the groups)\n",
        snap.slot,
        c.total,
        c.stable,
        c.confirmed,
        c.provisional,
        c.excluded_dormant,
        c.excluded_negative_class,
        c.excluded_by_flags,
        r.wallets,
        r.creators,
        r.active,
        r.idle,
        r.dormant
    ));
    out.push_str(&format!(
        "{:>3}  {:<13} {:<7} {:<6} {:<4} {:<3} {:<3} {:>5} {:>8} {:>3} {:>8} {:>4} {:>5} {:>6} {:>5} {:<7}\n",
        "#", "address", "role", "class", "conf", "stb", "mot", "score", "edge@k", "pos", "since(h)", "days", "act/d", "G_p50", "size", "status"
    ));
    if snap.follow_list.is_empty() {
        out.push_str("  (empty: no registry entry is active or idle with a non-negative class yet)\n");
    }
    for f in snap.follow_list.iter().take(top) {
        out.push_str(&format!(
            "{:>3}  {:<13} {:<7} {:<6} {:<4} {:<3} {:<3} {:>5.2} {:>+8.3} {:>3} {:>8.1} {:>4} {:>5.1} {:>6.2} {:>5.2} {:<7}\n",
            f.rank,
            f.address.short(),
            f.role.name(),
            class_label(&f.class),
            f.conf.label(),
            yn(f.stable),
            yn(f.motion),
            f.follow_score,
            f.edge,
            f.bot_hints.land_at_position,
            f.hours_since_seen,
            f.days_active,
            f.triggers_per_active_day,
            f.bot_hints.expected_g_sol_p50,
            f.bot_hints.size_hint_sol,
            f.status.name(),
        ));
    }
    out
}

// ---------------------------------------------------------------------------------------
// files
// ---------------------------------------------------------------------------------------

#[derive(Serialize)]
struct WalletReport<'a> {
    generated_at: &'a str,
    slot: u64,
    ranking: &'static str,
    position_definition: &'static str,
    confidence_definition: &'static str,
    stable_definition: &'static str,
    motion_definition: &'static str,
    follow_score_definition: &'static str,
    route_definition: &'static str,
    units: &'static str,
    counts: &'a Counts,
    listed: &'a [WalletScore],
    candidates: &'a [WalletScore],
}

#[derive(Serialize)]
struct CreatorReport<'a> {
    generated_at: &'a str,
    slot: u64,
    ranking: &'static str,
    position_definition: &'static str,
    confidence_definition: &'static str,
    stable_definition: &'static str,
    motion_definition: &'static str,
    follow_score_definition: &'static str,
    route_definition: &'static str,
    units: &'static str,
    counts: &'a Counts,
    listed: &'a [CreatorScore],
    candidates: &'a [CreatorScore],
}

const RANKING: &str = "sharpe = mean(T1 at position 1) / max(std, 0.02), descending; ties by edge_pos1";
const POSITION_DEF: &str = "position k: our 1 SOL copy fills as the k-th trade after the trigger (k-1 buys landed between); the study's T1_pos{N} is position N+1 here";
const CONFIDENCE_DEF: &str = "t_stat = sharpe * sqrt(n retained outcomes); confirmed when n >= 5, t_stat >= 2.0, f5_others_median >= 1.0 SOL and the median followers_5 >= 2 (inflow from several other wallets, not the wallet's own follow-up buys or a single follower); otherwise provisional";
const ROUTE_DEF: &str = "route: top-level program of the instruction that emitted the trigger (direct = pump.fun itself; axiom, padre, dflow, pump-mobile, jupiter, mayhem, target-router, gmgn, photon, okx; other programs by their first 8 base58 characters, one bucket labelled by its most frequent id; unknown = truncated log); route_share = share of triggers on the dominant route; routes = counts per label";
const UNITS: &str = "edge, flow: SOL of profit per 1 SOL of position, net of 1.25% pump fees per side and 0.00211 SOL of tips and base fees; F5, G, f5_others, g_others, curve, size, reach: SOL; followers, uniq_before: distinct wallets";

/// Files produced by one report round.
pub struct Written {
    pub paths: Vec<PathBuf>,
    /// Whether the follow list was written (the registry had changed, or it was forced).
    pub follow_written: bool,
}

/// The listed entries a timestamped snapshot keeps (`--snapshot-top`, 0 = all).
fn snapshot_slice<T>(listed: &[T], top: usize) -> &[T] {
    if top == 0 { listed } else { &listed[..listed.len().min(top)] }
}

/// Writes `wallets_latest.json`, `creators_latest.json` (pretty, complete), the CSVs, the
/// compact timestamped snapshots of the top `--snapshot-top` listed entries (keeping the
/// newest `--snapshot-keep` of each kind), then `follow_list.json` / `follow_list.csv`
/// when the registry changed since the last follow-list write (`snap.follow_dirty`) or
/// `force_follow` (shutdown). Every file is written to a temp name and renamed into
/// place. The registry files ([`write_registry_files`]) and the checkpoint have their own
/// writers and intervals.
pub fn write_reports(cli: &Cli, snap: &Snapshot, engine: &Mutex<Engine>, _lock: &OutputLock, force_follow: bool) -> Result<Written> {
    let dir = &cli.out_dir;
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut paths = Vec::new();
    let wallets = WalletReport {
        generated_at: &snap.generated_at,
        slot: snap.slot,
        ranking: RANKING,
        position_definition: POSITION_DEF,
        confidence_definition: CONFIDENCE_DEF,
        stable_definition: score::STABLE_DEF,
        motion_definition: score::MOTION_DEF,
        follow_score_definition: score::FOLLOW_SCORE_DEF,
        route_definition: ROUTE_DEF,
        units: UNITS,
        counts: &snap.counts,
        listed: &snap.wallets,
        candidates: &snap.wallet_candidates,
    };
    let creators = CreatorReport {
        generated_at: &snap.generated_at,
        slot: snap.slot,
        ranking: RANKING,
        position_definition: POSITION_DEF,
        confidence_definition: CONFIDENCE_DEF,
        stable_definition: score::STABLE_DEF,
        motion_definition: score::MOTION_DEF,
        follow_score_definition: score::FOLLOW_SCORE_DEF,
        route_definition: ROUTE_DEF,
        units: UNITS,
        counts: &snap.counts,
        listed: &snap.creators,
        candidates: &snap.creator_candidates,
    };
    for (name, bytes) in [
        ("wallets_latest.json", serde_json::to_vec_pretty(&wallets)?),
        ("creators_latest.json", serde_json::to_vec_pretty(&creators)?),
    ] {
        let p = dir.join(name);
        write_atomic(&p, &bytes)?;
        paths.push(p);
    }
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let top = cli.snapshot_top;
    let wallets_top = WalletReport {
        listed: snapshot_slice(&snap.wallets, top),
        ..wallets
    };
    let creators_top = CreatorReport {
        listed: snapshot_slice(&snap.creators, top),
        ..creators
    };
    for (prefix, bytes) in [
        ("wallets", serde_json::to_vec(&wallets_top)?),
        ("creators", serde_json::to_vec(&creators_top)?),
    ] {
        let p = dir.join(format!("{prefix}_{stamp}.json"));
        write_atomic(&p, &bytes)?;
        paths.push(p);
        prune_snapshots(dir, prefix, cli.snapshot_keep);
    }
    let csv = dir.join("wallets_latest.csv");
    write_atomic(&csv, wallets_csv(snap).as_bytes())?;
    paths.push(csv);
    let csv = dir.join("creators_latest.csv");
    write_atomic(&csv, creators_csv(snap).as_bytes())?;
    paths.push(csv);
    let follow_written = force_follow || snap.follow_dirty;
    if follow_written {
        let p = dir.join("follow_list.json");
        registry::write_follow_list(&p, &snap.follow_list, &snap.follow_counts, &snap.now)?;
        paths.push(p);
        let p = dir.join("follow_list.csv");
        write_atomic(&p, registry::follow_csv(&snap.follow_list).as_bytes())?;
        paths.push(p);
        lock_engine(engine).registry.follow_written(snap.registry_change_seq);
    }
    Ok(Written { paths, follow_written })
}

/// What a registry round produced.
pub struct RegistryWritten {
    pub paths: Vec<PathBuf>,
    /// Entries in `registry.json`, entries appended to the archive this round, and the
    /// size of the archive index afterwards.
    pub entries: usize,
    pub archived: usize,
    pub index: usize,
}

/// The registry round: ages the registry, appends every dormant entry to
/// `registry_archive.jsonl` and drops it from memory ([`archive_dormant`]), then writes
/// `registry.json` / `registry.csv` streamed from the live registry in the order the
/// round fixed (`CHECKPOINT_CHUNK` entries per engine-lock acquisition).
pub fn write_registry_files(cli: &Cli, engine: &Mutex<Engine>, _lock: &OutputLock) -> Result<RegistryWritten> {
    let dir = &cli.out_dir;
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let archive = registry::archive_path(dir);
    let archived = archive_dormant(engine, &archive)?;
    let (order, counts, head, now, index) = {
        let eng = lock_engine(engine);
        let r = &eng.registry;
        (r.order(), r.counts(r.last_follow_total()), registry::HeadParams::of(r), eng.now(), r.archive_len())
    };
    let mut paths = Vec::new();
    if archived > 0 {
        paths.push(archive);
    }
    let mut source = registry_source(engine, &order);
    let p = registry::registry_path(dir);
    registry::write_registry(&p, head, &counts, &now, &mut source)?;
    paths.push(p);
    let p = dir.join("registry.csv");
    registry::write_registry_csv(&p, &mut source)?;
    paths.push(p);
    Ok(RegistryWritten {
        paths,
        entries: order.len(),
        archived,
        index,
    })
}

/// Moves the dormant entries to the archive, `CHECKPOINT_CHUNK` at a time: each chunk is
/// serialised under one short engine lock, appended and flushed with the lock released,
/// then (only once it is on disk) removed from the map under a second short lock. A
/// crash between the append and the removal leaves the entry in both files, which the
/// next start resolves by the newer of `archived_slot` / `updated_slot`. Returns how
/// many entries moved.
fn archive_dormant(engine: &Mutex<Engine>, path: &Path) -> Result<usize> {
    let (keys, now) = {
        let mut eng = lock_engine(engine);
        eng.refresh_protection();
        (eng.registry.dormant_keys(), eng.now())
    };
    if keys.is_empty() {
        return Ok(0);
    }
    let mut file = registry::open_archive(path)?;
    let mut buf = Vec::with_capacity(1 << 20);
    let mut moved = 0;
    for chunk in keys.chunks(CHECKPOINT_CHUNK) {
        buf.clear();
        {
            let eng = lock_engine(engine);
            for key in chunk {
                eng.registry.write_archive_line(key, &now, &mut buf)?;
            }
        }
        registry::append_archive(&mut file, &buf)?;
        moved += lock_engine(engine).registry.finish_archive(chunk, now.slot);
        std::thread::yield_now();
    }
    file.sync_all().with_context(|| format!("syncing {}", path.display()))?;
    Ok(moved)
}

/// A registry entry source over `order`: each chunk of keys is looked up under one short
/// engine lock and handed to the sink by reference (an entry removed meanwhile is skipped;
/// one updated meanwhile is written in its newer state), the lock released between chunks.
fn registry_source<'a>(engine: &'a Mutex<Engine>, order: &'a [(Pubkey, Role)]) -> impl FnMut(&mut EntrySink<'_>) -> Result<()> + 'a {
    move |sink| {
        for chunk in order.chunks(CHECKPOINT_CHUNK) {
            {
                let eng = lock_engine(engine);
                for (key, role) in chunk {
                    if let Some(e) = eng.registry.get(key, *role) {
                        sink(e)?;
                    }
                }
            }
            std::thread::yield_now();
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------
// checkpoint
// ---------------------------------------------------------------------------------------

/// What the checkpoint needs besides the engine itself.
pub struct CheckpointArgs<'a> {
    pub engine: &'a Mutex<Engine>,
    pub credits_used: f64,
    pub bytes_streamed: u64,
}

/// Streams the checkpoint into a temp file next to `path`, then renames it over `path`.
pub fn write_checkpoint(path: &Path, args: &CheckpointArgs<'_>, _lock: &OutputLock) -> Result<()> {
    write_atomic_with(path, |w| write_checkpoint_to(w, args))
}

/// Writes the checkpoint JSON: the header under one short lock, then each book streamed
/// `CHECKPOINT_CHUNK` accumulators per lock acquisition (the key list is taken up front; a
/// key evicted meanwhile is skipped, one updated meanwhile is written in its newer state).
pub fn write_checkpoint_to<W: Write>(w: &mut W, args: &CheckpointArgs<'_>) -> Result<()> {
    let (head, wallet_keys, creator_keys) = {
        let eng = lock_engine(args.engine);
        (
            eng.checkpoint_head(args.credits_used, args.bytes_streamed),
            eng.wallets.map.keys().copied().collect::<Vec<Pubkey>>(),
            eng.creators.map.keys().copied().collect::<Vec<Pubkey>>(),
        )
    };
    let mut head = serde_json::to_vec(&head).context("serialising the checkpoint header")?;
    // Leave the header object open: the two books are streamed into it.
    head.pop();
    w.write_all(&head)?;
    w.write_all(b",\"wallets\":")?;
    write_book(w, args.engine, &wallet_keys, wallet_map)?;
    w.write_all(b",\"creators\":")?;
    write_book(w, args.engine, &creator_keys, creator_map)?;
    w.write_all(b"}")?;
    Ok(())
}

fn wallet_map(e: &Engine) -> &HashMap<Pubkey, WalletAcc> {
    &e.wallets.map
}

fn creator_map(e: &Engine) -> &HashMap<Pubkey, CreatorAcc> {
    &e.creators.map
}

/// Streams `[[key, accumulator], ...]` for `keys`, chunk by chunk under the engine lock,
/// yielding the thread between chunks so the engine task can take the lock in between.
fn write_book<W: Write, T: Serialize>(
    w: &mut W,
    engine: &Mutex<Engine>,
    keys: &[Pubkey],
    book: fn(&Engine) -> &HashMap<Pubkey, T>,
) -> Result<()> {
    w.write_all(b"[")?;
    let mut first = true;
    for chunk in keys.chunks(CHECKPOINT_CHUNK) {
        {
            let eng = lock_engine(engine);
            let map = book(&eng);
            for key in chunk {
                let Some(acc) = map.get(key) else {
                    continue;
                };
                if !first {
                    w.write_all(b",")?;
                }
                first = false;
                serde_json::to_writer(&mut *w, &(key, acc)).context("serialising a checkpoint entry")?;
            }
        }
        std::thread::yield_now();
    }
    w.write_all(b"]")?;
    Ok(())
}

/// The version of a checkpoint file from its first bytes (`{"version":N,`), so an
/// incompatible layout is reported as such instead of as a parse error deep in the file.
fn checkpoint_version(prefix: &[u8]) -> Option<u32> {
    let text = std::str::from_utf8(prefix).ok()?;
    let rest = text.strip_prefix("{\"version\":")?;
    let end = rest.find(|c: char| !c.is_ascii_digit())?;
    rest[..end].parse().ok()
}

/// The identity of a checkpoint file from its header alone (`saved_at` and `last_slot`
/// follow `version` in the first bytes), so `--import-checkpoint` can skip a file already
/// merged without parsing the whole of it; `None` when the header is not there.
pub fn peek_identity(path: &Path) -> Option<ImportMark> {
    let mut file = fs::File::open(path).ok()?;
    let mut prefix = [0u8; 256];
    let n = file.read(&mut prefix).ok()?;
    let text = std::str::from_utf8(&prefix[..n]).unwrap_or_default();
    let saved_at = text.split("\"saved_at\":\"").nth(1)?.split('"').next()?;
    let last_slot = text.split("\"last_slot\":").nth(1)?;
    let end = last_slot.find(|c: char| !c.is_ascii_digit())?;
    Some(ImportMark {
        saved_at: saved_at.to_string(),
        last_slot: last_slot[..end].parse().ok()?,
    })
}

/// Loads a checkpoint file, streaming it through a buffered reader (the file is never held
/// in memory as a whole: about 300 MB at the accumulator caps). A file of an older layout
/// from [`MIN_CHECKPOINT_VERSION`] up is migrated in memory (`import::migrate`, logged);
/// one older than that is refused with a message naming `--fresh`.
pub fn load_checkpoint(path: &Path) -> Result<Checkpoint> {
    let mut file = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut prefix = [0u8; 32];
    let n = file.read(&mut prefix).with_context(|| format!("reading {}", path.display()))?;
    match checkpoint_version(&prefix[..n]) {
        Some(v) if (MIN_CHECKPOINT_VERSION..=CHECKPOINT_VERSION).contains(&v) => {}
        Some(v) => bail!(
            "{} is checkpoint version {v}; this build reads versions {MIN_CHECKPOINT_VERSION} to {CHECKPOINT_VERSION}: start with --fresh (it moves the file to state.json.bak and begins a new analysis)",
            path.display()
        ),
        None => bail!("{} does not start with a checkpoint header", path.display()),
    }
    file.seek(SeekFrom::Start(0)).with_context(|| format!("rewinding {}", path.display()))?;
    let reader = BufReader::with_capacity(1 << 16, file);
    let mut cp: Checkpoint = serde_json::from_reader(reader).with_context(|| format!("parsing {}", path.display()))?;
    if let Some(m) = import::migrate(&mut cp) {
        let text = m.describe(path);
        info!("{text}");
        crate::logging::stdout_line(&text);
    }
    Ok(cp)
}

/// The checkpoint file of an output directory.
pub fn checkpoint_path(out_dir: &Path) -> PathBuf {
    out_dir.join("state.json")
}

/// What was found in the output directory at start.
pub enum Startup {
    /// No checkpoint: the analysis starts empty.
    Empty,
    /// `--fresh`: the old checkpoint, if any, was moved aside (see [`backup_path`]).
    Fresh { moved_to: Option<PathBuf> },
    /// The checkpoint was loaded and the run continues it.
    Resumed(Box<Checkpoint>),
}

/// Where `--fresh` moves the old checkpoint (`--fresh-registry` the registry): `<name>.bak`,
/// or, when that already holds an earlier backup, `<name>.<utc>.bak` (with a counter when
/// even that exists), so a second `--fresh` never destroys the backup the first one made.
pub fn backup_path(out_dir: &Path, name: &str) -> PathBuf {
    let plain = out_dir.join(format!("{name}.bak"));
    if !plain.exists() {
        return plain;
    }
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    (0u32..1000)
        .map(|n| match n {
            0 => out_dir.join(format!("{name}.{stamp}.bak")),
            n => out_dir.join(format!("{name}.{stamp}.{n}.bak")),
        })
        .find(|p| !p.exists())
        .unwrap_or(plain)
}

/// Auto-resume: loads `<out-dir>/state.json` when it exists (no flag needed; an older
/// layout is migrated); under `--fresh` moves it aside instead (to [`backup_path`], never
/// over an earlier backup). A checkpoint that exists but cannot be read (a layout older
/// than `MIN_CHECKPOINT_VERSION`, a corrupt file) is an error naming `--fresh`: silently
/// starting empty would throw away the analysis and reset the credit meter.
pub fn startup_checkpoint(out_dir: &Path, fresh: bool) -> Result<Startup> {
    let path = checkpoint_path(out_dir);
    if fresh {
        if !path.exists() {
            return Ok(Startup::Fresh { moved_to: None });
        }
        let bak = backup_path(out_dir, "state.json");
        fs::rename(&path, &bak).with_context(|| format!("moving {} to {}", path.display(), bak.display()))?;
        return Ok(Startup::Fresh { moved_to: Some(bak) });
    }
    if !path.exists() {
        return Ok(Startup::Empty);
    }
    match load_checkpoint(&path) {
        Ok(cp) => Ok(Startup::Resumed(Box::new(cp))),
        Err(e) => Err(e.context(format!(
            "cannot resume from {}; start with --fresh to move it to state.json.bak and begin a new analysis",
            path.display()
        ))),
    }
}

/// Header of the columns shared by both CSVs' tails (stability, score, all-time record).
const TAIL_HEADER: &str = ",stable,motion,follow_score,hours_since_seen,last_seen_utc,first_seen_slot,n_total,wins_total,win_all,mean_all,std_all,sharpe_all,t_all,p_g_ge1_all,p_f5_others_ge1_all,p_followers_ge2_all,g_others_mean_all,days_active,days_positive,triggers_per_active_day,days_active_total";

/// The tail columns of one entry.
fn tail_csv(stable: bool, motion: bool, follow_score: f64, hours_since_seen: f64, last_seen_utc: Option<&str>, a: &AllTime) -> String {
    format!(
        ",{},{},{:.4},{:.2},{},{},{},{},{:.4},{:.6},{:.6},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{},{},{:.3},{}",
        stable,
        motion,
        follow_score,
        hours_since_seen,
        last_seen_utc.unwrap_or(""),
        a.first_seen_slot,
        a.n_total,
        a.wins_total,
        a.win_all,
        a.mean_all,
        a.std_all,
        a.sharpe_all,
        a.t_all,
        a.p_g_ge1_all,
        a.p_f5_others_ge1_all,
        a.p_followers_ge2_all,
        a.g_others_mean_all,
        a.days_active,
        a.days_positive,
        a.triggers_per_active_day,
        a.days_active_total
    )
}

/// One line per listed wallet with every statistic.
pub fn wallets_csv(snap: &Snapshot) -> String {
    let mut s = String::from(
        "rank,wallet,class,conf,n,mints,edge_pos1,std_pos1,sharpe,t_stat,win,p_g_ge1,f5_median,hit_px5_1_10,flow,curve_sol,size_sol,size_median,curve_p90,creator_sold,dead,followers_5,followers_5_median,p_followers_ge2,f5_others_median,g_others_median,p_f5_others_ge1,uniq_before,route,route_share,last_seen_slot,slots_since_seen",
    );
    s.push_str(TAIL_HEADER);
    s.push('\n');
    for (i, w) in snap.wallets.iter().enumerate() {
        s.push_str(&format!(
            "{},{},{},{},{},{},{:.6},{:.6},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.6},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.3},{:.1},{:.4},{:.4},{:.4},{:.4},{:.3},{},{:.4},{},{}",
            i + 1,
            w.wallet,
            w.class.label(),
            w.conf.name(),
            w.n,
            w.mints,
            w.edge_pos1,
            w.std_pos1,
            w.sharpe,
            w.t_stat,
            w.win,
            w.p_g_ge1,
            w.f5_median,
            w.hit,
            w.flow,
            w.curve_sol,
            w.size_sol,
            w.size_median,
            w.curve_p90,
            w.creator_sold,
            w.dead,
            w.followers_5,
            w.followers_5_median,
            w.p_followers_ge2,
            w.f5_others_median,
            w.g_others_median,
            w.p_f5_others_ge1,
            w.uniq_before,
            w.route,
            w.route_share,
            w.last_seen,
            w.slots_since_seen
        ));
        s.push_str(&tail_csv(w.stable, w.motion, w.follow_score, w.hours_since_seen, w.last_seen_utc.as_deref(), &w.all_time));
        s.push('\n');
    }
    s
}

/// One line per listed creator with the edge and win rate at every simulated position.
pub fn creators_csv(snap: &Snapshot) -> String {
    let mut s = String::from("rank,creator,class,conf,launches,mints");
    for k in 1..=CREATOR_POSITIONS {
        s.push_str(&format!(",edge_pos{k}"));
    }
    for k in 1..=CREATOR_POSITIONS {
        s.push_str(&format!(",win_pos{k}"));
    }
    s.push_str(",std_pos1,sharpe,t_stat,p_g_ge1,f5_median,hit_px5_1_10,reach_sol,rug_rate,dev_buy_sol,dev_buy_median,flow,creator_sold_sol,followers_g,followers_5,followers_5_median,f5_others_median,g_others_median,p_f5_others_ge1,land_at_position,launch_route,launch_route_share,last_launch_slot,slots_since_launch");
    s.push_str(TAIL_HEADER);
    s.push('\n');
    for (i, c) in snap.creators.iter().enumerate() {
        s.push_str(&format!("{},{},{},{},{},{}", i + 1, c.creator, c.class.label(), c.conf.name(), c.launches, c.mints));
        for e in c.edge_by_position {
            s.push_str(&format!(",{e:.6}"));
        }
        for w in c.win_by_position {
            s.push_str(&format!(",{w:.4}"));
        }
        s.push_str(&format!(
            ",{:.6},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.6},{:.4},{:.3},{:.3},{:.1},{:.4},{:.4},{:.4},{},{},{:.4},{},{}",
            c.std_pos1,
            c.sharpe,
            c.t_stat,
            c.p_g_ge1,
            c.f5_median,
            c.hit,
            c.reach_sol,
            c.rug_rate,
            c.dev_buy_sol,
            c.dev_buy_median,
            c.flow,
            c.creator_sold_sol,
            c.followers_g,
            c.followers_5,
            c.followers_5_median,
            c.f5_others_median,
            c.g_others_median,
            c.p_f5_others_ge1,
            registry::land_at_position(&c.edge_by_position),
            c.launch_route,
            c.launch_route_share,
            c.last_launch,
            c.slots_since_launch
        ));
        s.push_str(&tail_csv(c.stable, c.motion, c.follow_score, c.hours_since_seen, c.last_seen_utc.as_deref(), &c.all_time));
        s.push('\n');
    }
    s
}

/// Writes to a uniquely named temp file in the same directory, then renames over the target.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    write_atomic_with(path, |w| w.write_all(bytes).map_err(Into::into))
}

/// The temp name for `name`: `.<name>.<pid>.<seq>.tmp`, unique per writer, so two writers
/// of the same target (an in-flight periodic write and the final reports, or two processes
/// sharing an output directory) can never interleave bytes in one file.
fn temp_name(name: &str) -> String {
    let seq = TMP_SEQ.fetch_add(1, Relaxed);
    format!(".{name}.{}.{seq}{TMP_SUFFIX}", std::process::id())
}

/// Lets `fill` stream into a temp file through a buffered writer, then renames over the
/// target once everything is flushed; the temp file is removed if `fill` fails.
pub fn write_atomic_with(path: &Path, fill: impl FnOnce(&mut BufWriter<fs::File>) -> Result<()>) -> Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("report");
    let tmp = dir.join(temp_name(name));
    let file = fs::File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
    let mut w = BufWriter::with_capacity(1 << 16, file);
    let result = fill(&mut w).and_then(|()| w.flush().context("flushing"));
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e).with_context(|| format!("writing {}", tmp.display()));
    }
    drop(w);
    fs::rename(&tmp, path).with_context(|| format!("renaming {} to {}", tmp.display(), path.display()))?;
    Ok(())
}

/// A temp file name as `temp_name` makes them (`.<name>.<pid>.<seq>.tmp`).
fn is_temp_name(name: &str) -> bool {
    name.starts_with('.') && name.ends_with(TMP_SUFFIX) && name.len() > TMP_SUFFIX.len() + 1
}

/// Removes temp files left in `dir` by a process that was killed mid-write; returns how many.
/// Called once at start, before any writer runs.
pub fn remove_stale_temps(dir: &Path) -> usize {
    let Ok(rd) = fs::read_dir(dir) else {
        return 0;
    };
    rd.flatten()
        .filter(|e| e.file_name().to_str().is_some_and(is_temp_name))
        .filter(|e| fs::remove_file(e.path()).is_ok())
        .count()
}

/// Keeps the newest `keep` files named `<prefix>_<stamp>.json`.
fn prune_snapshots(dir: &Path, prefix: &str, keep: usize) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let head = format!("{prefix}_");
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with(&head) && n.ends_with(".json") && !n.contains("latest"))
        .collect();
    if names.len() <= keep {
        return;
    }
    names.sort();
    let excess = names.len() - keep;
    for n in names.into_iter().take(excess) {
        let _ = fs::remove_file(dir.join(n));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::engine::EngineParams;
    use clap::Parser;

    fn no_temp_files(dir: &Path) -> bool {
        !fs::read_dir(dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_str().is_some_and(is_temp_name))
    }

    #[test]
    fn temp_names_are_unique_and_recognised() {
        let a = temp_name("state.json");
        let b = temp_name("state.json");
        assert_ne!(a, b);
        assert!(a.starts_with(".state.json.") && a.ends_with(".tmp"), "{a}");
        assert!(is_temp_name(&a) && is_temp_name(".wallets_latest.json.tmp"));
        assert!(!is_temp_name("state.json") && !is_temp_name(".tmp") && !is_temp_name(".hidden"));
    }

    #[test]
    fn concurrent_writers_of_one_target_never_interleave() {
        let dir = std::env::temp_dir().join(format!("pump-scorer-race-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("state.json");
        const LEN: usize = 256 * 1024;
        let threads: Vec<_> = (0..4u8)
            .map(|i| {
                let target = target.clone();
                std::thread::spawn(move || {
                    let payload = vec![b'a' + i; LEN];
                    for _ in 0..16 {
                        write_atomic(&target, &payload).unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let bytes = fs::read(&target).unwrap();
        assert_eq!(bytes.len(), LEN);
        assert!(bytes.iter().all(|b| *b == bytes[0]), "the surviving file is one complete payload");
        assert!(no_temp_files(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stale_temp_files_are_removed_at_start() {
        let dir = std::env::temp_dir().join(format!("pump-scorer-stale-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(".state.json.4242.7.tmp"), b"partial").unwrap();
        fs::write(dir.join(".wallets_latest.json.tmp"), b"partial").unwrap();
        fs::write(dir.join("state.json"), b"{}").unwrap();
        fs::write(dir.join("wallets_latest.json"), b"{}").unwrap();
        assert_eq!(remove_stale_temps(&dir), 2);
        let mut left: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        left.sort();
        assert_eq!(left, ["state.json", "wallets_latest.json"]);
        assert_eq!(remove_stale_temps(&dir), 0);
        assert_eq!(remove_stale_temps(&dir.join("missing")), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn atomic_write_and_snapshot_retention() {
        let dir = std::env::temp_dir().join(format!("pump-scorer-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("wallets_latest.json");
        write_atomic(&p, b"{}").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"{}");
        assert!(no_temp_files(&dir));
        for i in 0..5 {
            write_atomic(&dir.join(format!("wallets_2026010{i}T000000Z.json")), b"{}").unwrap();
        }
        prune_snapshots(&dir, "wallets", 2);
        let mut left: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        left.sort();
        assert_eq!(left, ["wallets_20260103T000000Z.json", "wallets_20260104T000000Z.json", "wallets_latest.json"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    fn params() -> EngineParams {
        EngineParams {
            horizon: 20,
            rug_window: 30,
            retain_slots: 40,
            min_trigger_sol: 0.5,
            min_dev_buy_sol: 0.3,
            max_curve_sol: 60.0,
            max_wallets: 1000,
            max_creators: 1000,
            max_wallet_outcomes: 100_000,
            max_creator_outcomes: 100_000,
        }
    }

    #[test]
    fn empty_engine_renders_and_serialises() {
        let engine = Engine::new(params());
        let snap = build_snapshot(&engine, ScoreParams::new(3));
        let t = render_wallet_table(&snap, 20);
        assert!(t.contains("WALLETS TO FOLLOW"));
        assert!(t.contains(" conf ") && t.contains(" fol ") && t.contains(" F5oth ") && t.contains(" route "));
        let c = render_creator_table(&snap, 10);
        assert!(c.contains("CREATORS TO FOLLOW") && c.contains(" fol ") && c.contains(" conf "));
        let csv = wallets_csv(&snap);
        assert!(csv.starts_with("rank,wallet,class,conf,"));
        assert!(csv.contains(",t_stat,") && csv.contains(",followers_5,") && csv.contains(",f5_others_median,") && csv.contains(",route,route_share,"));
        let csv = creators_csv(&snap);
        assert!(csv.contains("edge_pos6") && csv.contains(",launch_route,launch_route_share,") && csv.contains(",followers_g,"));
    }

    /// The scenario's wallets promoted to the ranked list: the new columns are populated
    /// and `--confirmed-only` hides the provisional entries without touching candidates.
    #[test]
    fn tables_show_routes_followers_and_confidence() {
        let engine = crate::engine::tests::scenario_engine();
        let snap = build_snapshot(&engine, ScoreParams::new(1));
        assert!(snap.wallets.is_empty(), "one mint: nobody meets the listing rule");
        let w = snap.wallet_candidates.iter().find(|s| s.wallet == Pubkey([b'W'; 32])).unwrap();
        assert_eq!(w.route, "axiom");
        assert!((w.route_share - 1.0).abs() < 1e-9);
        assert!((w.followers_5 - 3.0).abs() < 1e-9);
        assert_eq!(w.conf, score::Confidence::Provisional);
        let mut promoted = snap.clone();
        promoted.wallets = snap.wallet_candidates.clone();
        promoted.wallets.iter_mut().for_each(|s| s.listed = true);
        let table = render_wallet_table(&promoted, 20);
        assert!(table.contains("axiom 100%"), "{table}");
        assert!(table.contains("prov"), "{table}");
        let csv = wallets_csv(&promoted);
        assert!(csv.contains(",provisional,") && csv.contains(",axiom,1.0000,"), "{csv}");
        let json = serde_json::to_value(&promoted.wallets[0]).unwrap();
        assert!(json["routes"].is_object() && json["route_share"].is_number() && json["t_stat"].is_number());
        let c = &snap.creator_candidates[0];
        assert_eq!(c.launch_route, "direct");
        assert!((c.followers_5 - 4.0).abs() < 1e-9);
        let table = render_creator_table(&promoted, 10);
        assert!(table.contains("direct 100%"), "{table}");
        // --confirmed-only: the (all provisional) listed entries are hidden and counted;
        // candidates are untouched
        let e2 = crate::engine::tests::scenario_engine();
        let only = build_snapshot(&e2, ScoreParams { confirmed_only: true, ..ScoreParams::new(1) });
        assert_eq!(only.wallet_candidates.len(), snap.wallet_candidates.len());
        assert_eq!(only.counts.wallets_hidden_provisional, 0, "nothing was listed to hide");
    }

    #[test]
    fn startup_resumes_moves_aside_or_refuses() {
        let dir = std::env::temp_dir().join(format!("pump-scorer-startup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // nothing there: empty start, and --fresh has nothing to move
        assert!(matches!(startup_checkpoint(&dir, false).unwrap(), Startup::Empty));
        assert!(matches!(startup_checkpoint(&dir, true).unwrap(), Startup::Fresh { moved_to: None }));
        // a checkpoint written by this build is resumed without any flag
        let engine = Mutex::new(crate::engine::tests::scenario_engine());
        let args = CheckpointArgs {
            engine: &engine,
            credits_used: 777.0,
            bytes_streamed: 1,
        };
        write_checkpoint(&checkpoint_path(&dir), &args, &lock_outputs()).unwrap();
        match startup_checkpoint(&dir, false).unwrap() {
            Startup::Resumed(cp) => {
                assert_eq!(cp.wallets.len(), lock_engine(&engine).wallets.len());
                assert!((cp.credits_used - 777.0).abs() < 1e-9);
                assert_eq!(cp.last_slot, 240);
            }
            _ => panic!("expected a resume"),
        }
        // --fresh moves it to state.json.bak and the next start is empty; the registry in
        // the same directory is not its business and stays where it is
        fs::write(dir.join("registry.json"), b"{\"version\":1,\"entries\":[]}").unwrap();
        match startup_checkpoint(&dir, true).unwrap() {
            Startup::Fresh { moved_to: Some(bak) } => {
                assert_eq!(bak, dir.join("state.json.bak"));
                assert!(bak.exists());
                assert!(!checkpoint_path(&dir).exists());
            }
            _ => panic!("expected a fresh start"),
        }
        assert!(matches!(startup_checkpoint(&dir, false).unwrap(), Startup::Empty));
        assert_eq!(fs::read(dir.join("registry.json")).unwrap(), b"{\"version\":1,\"entries\":[]}", "--fresh keeps the registry");
        // an older version is refused with the flag named, never silently ignored
        fs::write(
            checkpoint_path(&dir),
            br#"{"version":2,"saved_at":"","last_slot":0,"credits_used":0.0,"bytes_streamed":0,"wallets":[],"creators":[]}"#,
        )
        .unwrap();
        let err = match startup_checkpoint(&dir, false) {
            Ok(_) => String::from("loaded"),
            Err(e) => format!("{e:#}"),
        };
        assert!(err.contains("checkpoint version 2") && err.contains("--fresh"), "{err}");
        // a version-3 file (no all-time history block) is migrated in memory instead:
        // resumed as the current version, its histories derived from the outcomes
        fs::write(
            checkpoint_path(&dir),
            br#"{"version":3,"saved_at":"2026-09-08T11:05:51Z","last_slot":1000,"credits_used":5.0,"bytes_streamed":0,"wallets":[["11111111111111111111111111111111",{"n":1,"l":900,"o":[[900,7,1.0,1.0,1.1,0.2,0.1,5.0,1.0,false,false,1.0,1.0,1,2,0]]}]],"creators":[]}"#,
        )
        .unwrap();
        match startup_checkpoint(&dir, false).unwrap() {
            Startup::Resumed(cp) => {
                assert_eq!(cp.version, CHECKPOINT_VERSION);
                assert_eq!(cp.wallets[0].1.history.n_total, 1);
                assert_eq!(cp.wallets[0].1.history.first_seen, 900);
                assert!((cp.credits_used - 5.0).abs() < 1e-9);
            }
            _ => panic!("expected a migrated resume"),
        }
        // a corrupt file is refused the same way
        fs::write(checkpoint_path(&dir), b"{\"version\":4,\"saved_at\":").unwrap();
        let err = match startup_checkpoint(&dir, false) {
            Ok(_) => String::from("loaded"),
            Err(e) => format!("{e:#}"),
        };
        assert!(err.contains("--fresh"), "{err}");
        // --fresh gets past it, and never over the earlier backup: state.json.bak still
        // holds the first checkpoint, the corrupt file went to a timestamped name
        let first_bak = fs::read(dir.join("state.json.bak")).unwrap();
        match startup_checkpoint(&dir, true).unwrap() {
            Startup::Fresh { moved_to: Some(second) } => {
                let name = second.file_name().unwrap().to_str().unwrap().to_string();
                assert_ne!(second, dir.join("state.json.bak"));
                assert!(name.starts_with("state.json.") && name.ends_with(".bak"), "{name}");
                assert_eq!(fs::read(&second).unwrap(), b"{\"version\":4,\"saved_at\":");
            }
            _ => panic!("expected a fresh start"),
        }
        assert_eq!(fs::read(dir.join("state.json.bak")).unwrap(), first_bak);
        // a third one in the same second gets the counter suffix, still clobbering nothing
        fs::write(checkpoint_path(&dir), b"third").unwrap();
        match startup_checkpoint(&dir, true).unwrap() {
            Startup::Fresh { moved_to: Some(third) } => assert_eq!(fs::read(&third).unwrap(), b"third"),
            _ => panic!("expected a fresh start"),
        }
        assert_eq!(fs::read(dir.join("state.json.bak")).unwrap(), first_bak);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn checkpoint_is_streamed_to_disk_and_loads_back() {
        let dir = std::env::temp_dir().join(format!("pump-scorer-cp-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let engine = Mutex::new(Engine::new(params()));
        let p = dir.join("state.json");
        let args = CheckpointArgs {
            engine: &engine,
            credits_used: 42.0,
            bytes_streamed: 4_200,
        };
        write_checkpoint(&p, &args, &lock_outputs()).unwrap();
        assert!(no_temp_files(&dir));
        let cp = load_checkpoint(&p).unwrap();
        assert_eq!(cp.version, CHECKPOINT_VERSION);
        assert_eq!(cp.bytes_streamed, 4_200);
        assert!(cp.wallets.is_empty() && cp.creators.is_empty());
        // an older layout is refused by its version, not by a parse error
        fs::write(&p, br#"{"version":1,"saved_at":"","last_slot":0,"credits_used":0.0,"bytes_streamed":0,"wallets":[],"creators":[]}"#).unwrap();
        let err = match load_checkpoint(&p) {
            Ok(_) => String::from("loaded"),
            Err(e) => format!("{e:#}"),
        };
        assert!(err.contains("checkpoint version 1") && err.contains("--fresh"), "{err}");
        assert_eq!(peek_identity(&p), Some(ImportMark { saved_at: String::new(), last_slot: 0 }), "the header peek reads any version");
        fs::write(&p, b"garbage").unwrap();
        assert!(load_checkpoint(&p).is_err());
        assert_eq!(peek_identity(&p), None);
        // the identity peeked from the header is the one the full load reports
        write_checkpoint(&p, &args, &lock_outputs()).unwrap();
        let cp = load_checkpoint(&p).unwrap();
        assert_eq!(peek_identity(&p), Some(cp.identity()));
        assert_eq!(peek_identity(&dir.join("missing")), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn chunked_checkpoint_round_trips_through_the_engine() {
        let engine = Mutex::new(crate::engine::tests::scenario_engine());
        let args = CheckpointArgs {
            engine: &engine,
            credits_used: 123.5,
            bytes_streamed: 10_000,
        };
        let mut bytes = Vec::new();
        write_checkpoint_to(&mut bytes, &args).unwrap();
        assert_eq!(checkpoint_version(&bytes[..32]), Some(CHECKPOINT_VERSION));
        let cp: Checkpoint = serde_json::from_slice(&bytes).unwrap();
        let eng = lock_engine(&engine);
        assert_eq!(cp.wallets.len(), eng.wallets.len());
        assert_eq!(cp.creators.len(), 1);
        assert_eq!(cp.last_slot, eng.max_slot);
        assert_eq!(cp.stats.evaluated_wallet, eng.stats.evaluated_wallet);
        assert!((cp.credits_used - 123.5).abs() < 1e-9);
        let total: usize = cp.wallets.iter().map(|(_, a)| a.outcomes.len()).sum();
        assert_eq!(total, eng.wallets.retained);
        drop(eng);
        // more keys than one chunk: every entry is written exactly once, in valid JSON
        let mut e = Engine::new(EngineParams {
            max_wallets: 10_000,
            ..params()
        });
        for i in 0..(CHECKPOINT_CHUNK as u64 * 2 + 7) {
            let mut key = [0u8; 32];
            key[..8].copy_from_slice(&i.to_le_bytes());
            e.wallets.update(Pubkey(key), |a| a.last_seen = i);
        }
        let engine = Mutex::new(e);
        let args = CheckpointArgs {
            engine: &engine,
            credits_used: 0.0,
            bytes_streamed: 0,
        };
        let mut bytes = Vec::new();
        write_checkpoint_to(&mut bytes, &args).unwrap();
        let cp: Checkpoint = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(cp.wallets.len(), CHECKPOINT_CHUNK * 2 + 7);
        assert_eq!(cp.wallets.len(), lock_engine(&engine).wallets.len());
    }

    #[test]
    fn snapshots_are_compact_and_capped() {
        let dir = std::env::temp_dir().join(format!("pump-scorer-snap-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let cli = Cli::parse_from([
            "pump-scorer",
            "--out-dir",
            dir.to_str().unwrap(),
            "--snapshot-top",
            "2",
            "--snapshot-keep",
            "1",
        ]);
        let engine = crate::engine::tests::scenario_engine();
        let mut snap = build_snapshot(&engine, ScoreParams::new(1));
        let engine = Mutex::new(engine);
        // the scenario lists nobody (one mint); promote the candidates to exercise the cap
        snap.wallets = snap.wallet_candidates.clone();
        snap.wallets.iter_mut().for_each(|w| w.listed = true);
        assert!(snap.wallets.len() >= 3, "{}", snap.wallets.len());
        let w = write_reports(&cli, &snap, &engine, &lock_outputs(), true).unwrap();
        assert_eq!(w.paths.len(), 8, "six report files and the forced follow-list pair");
        assert!(w.follow_written);
        assert!(no_temp_files(&dir));
        // a round whose registry did not change skips the follow list
        assert!(!snap.follow_dirty);
        let w2 = write_reports(&cli, &snap, &engine, &lock_outputs(), false).unwrap();
        assert_eq!(w2.paths.len(), 6);
        assert!(!w2.follow_written);
        assert!(w2.paths.iter().all(|p| !p.to_str().unwrap().contains("follow_list")));
        // the registry round writes its pair (nothing dormant: no archive file)
        let r = write_registry_files(&cli, &engine, &lock_outputs()).unwrap();
        assert_eq!(r.paths.len(), 2);
        assert_eq!((r.entries, r.archived, r.index), (0, 0, 0));
        assert!(!dir.join("registry_archive.jsonl").exists());
        let latest: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("wallets_latest.json")).unwrap()).unwrap();
        assert_eq!(latest["listed"].as_array().unwrap().len(), snap.wallets.len());
        let snapshot = w.paths.iter().find(|p| p.file_name().unwrap().to_str().unwrap().starts_with("wallets_2")).unwrap();
        let text = fs::read_to_string(snapshot).unwrap();
        assert!(!text.contains('\n'), "snapshots are compact JSON");
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["listed"].as_array().unwrap().len(), 2);
        assert!(snapshot_slice(&snap.wallets, 0).len() == snap.wallets.len());
        // the registry and follow-list files of the round (empty here: nobody qualified)
        let reg: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("registry.json")).unwrap()).unwrap();
        assert_eq!(reg["version"], registry::REGISTRY_VERSION);
        assert_eq!(reg["entries"].as_array().unwrap().len(), 0);
        assert!(reg["follow_score_definition"].is_string() && reg["counts"]["wallets"].is_number());
        let fl: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("follow_list.json")).unwrap()).unwrap();
        assert!(fl["entries"].as_array().unwrap().is_empty() && fl["bot_hints_definition"].is_string());
        assert!(fs::read_to_string(dir.join("registry.csv")).unwrap().starts_with("rank,address,role,status,"));
        assert!(fs::read_to_string(dir.join("follow_list.csv")).unwrap().starts_with("rank,address,role,group,"));
        let wcsv = fs::read_to_string(dir.join("wallets_latest.csv")).unwrap();
        assert!(wcsv.lines().next().unwrap().ends_with(",days_active,days_positive,triggers_per_active_day,days_active_total"), "{wcsv}");
        assert!(wcsv.contains(",stable,motion,follow_score,") && wcsv.contains(",size_median,curve_p90,"));
        let ccsv = fs::read_to_string(dir.join("creators_latest.csv")).unwrap();
        assert!(ccsv.contains(",land_at_position,launch_route,") && ccsv.contains(",sharpe_all,t_all,"));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A report round with qualifying accumulators: the registry takes them, the books are
    /// told which keys to protect, the follow list and its table show them, and the JSON
    /// report carries the new columns.
    #[test]
    fn a_round_feeds_the_registry_and_renders_the_follow_table() {
        let mut e = Engine::new(params());
        let stable_key = Pubkey([b'S'; 32]);
        let fresh_key = Pubkey([b'F'; 32]);
        e.wallets.update(stable_key, |a| *a = crate::registry::tests::wallet_acc(6, 3));
        e.wallets.update(fresh_key, |a| *a = crate::registry::tests::wallet_acc(6, 1));
        e.wallets.update(Pubkey([b'N'; 32]), |a| *a = crate::registry::tests::wallet_acc(1, 1));
        e.max_slot = 1060;
        let p = ScoreParams::new(3);
        assert!(e.registry.is_empty());
        let snap = snapshot_and_update(&mut e, p);
        assert_eq!(snap.counts.wallets_listed, 2);
        assert_eq!(snap.counts.wallets_stable, 1);
        assert_eq!(snap.counts.registry_wallets, 2);
        assert_eq!(snap.counts.registry_creators, 0);
        assert_eq!(snap.counts.registry_stable, 1);
        assert_eq!(snap.counts.registry_active, 2);
        assert_eq!(snap.counts.follow_list, 2);
        assert_eq!(snap.counts.wallets_protected, 2);
        assert!(snap.registry_wallets.is_empty(), "taken by the round");
        assert_eq!(e.registry.len(), 2);
        assert_eq!(e.wallets.protected_len(), 2);
        assert!(snap.follow_dirty, "two entries were added this round");
        assert_eq!(snap.registry_change_seq, e.registry.change_seq());
        assert_eq!(snap.counts.registry_archive_index, 0);
        let order = e.registry.order();
        assert_eq!(order.len(), 2);
        let scores: Vec<f64> = order.iter().map(|(k, r)| e.registry.get(k, *r).unwrap().follow_score).collect();
        assert!(scores[0] >= scores[1]);
        assert!(e.registry.iter().all(|entry| entry.live), "both were backed by live accumulators this round");
        assert_eq!(snap.follow_list[0].address, stable_key, "the stable group comes first");
        assert_eq!(snap.follow_list[0].group, registry::Group::Stable);
        assert_eq!(snap.follow_list[1].address, fresh_key);
        assert_eq!(snap.follow_list[1].group, registry::Group::Confirmed);
        let table = render_follow_table(&snap, 10);
        assert!(table.starts_with("FOLLOW LIST (registry)"), "{table}");
        assert!(table.contains(" stb ") && table.contains(" score ") && table.contains(" edge@k ") && table.contains(" pos ") && table.contains(" since(h) "), "{table}");
        assert!(table.contains(&stable_key.short()) && table.contains("wallet ") && table.contains("active"), "{table}");
        assert!(table.contains("2 entries: 1 stable / 1 confirmed / 0 provisional"), "{table}");
        let wt = render_wallet_table(&snap, 20);
        assert!(wt.contains(" stb ") && wt.contains(" mot ") && wt.contains(" score ") && wt.contains(" days ") && wt.contains(" act/d ") && wt.contains(" since(h)"), "{wt}");
        assert!(wt.contains("yes yes"), "the stable wallet shows both flags: {wt}");
        let ct = render_creator_table(&snap, 10);
        assert!(ct.contains(" stb ") && ct.contains(" act/d ") && ct.contains(" since(h)"), "{ct}");
        let json = serde_json::to_value(&snap.wallets[0]).unwrap();
        assert!(json["stable"].is_boolean() && json["motion"].is_boolean() && json["follow_score"].is_number());
        assert!(json["all_time"]["days"].is_array() && json["all_time"]["sharpe_all"].is_number() && json["hours_since_seen"].is_number());
        assert!(json.get("history").is_none(), "the raw sums stay out of the wallet report");
        // a second round updates the entries rather than adding them; the follow list is
        // still dirty (never written), clean once a write covered the change, and a
        // round that changes nothing keeps it clean
        let again = snapshot_and_update(&mut e, p);
        assert_eq!(again.counts.registry_wallets, 2);
        assert!(again.follow_dirty);
        e.registry.follow_written(again.registry_change_seq);
        let third = snapshot_and_update(&mut e, p);
        assert!(!third.follow_dirty, "nothing changed since the write");
        // the empty top-of-table line reads sensibly when nothing qualifies
        let empty = build_snapshot(&Engine::new(params()), p);
        assert!(render_follow_table(&empty, 10).contains("(empty:"));
    }

    /// The registry round on a live engine: dormant entries go to the archive (one line
    /// each), leave `registry.json` and stay counted in the index.
    #[test]
    fn registry_round_archives_dormant_entries_and_rewrites_the_registry() {
        let dir = std::env::temp_dir().join(format!("pump-scorer-reground-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cli = Cli::parse_from(["pump-scorer", "--out-dir", dir.to_str().unwrap(), "--registry-dormant-hours", "48"]);
        let mut e = Engine::new(params());
        e.registry.configure(cli.registry_bar, cli.registry_dormant_hours);
        let old_key = Pubkey([b'O'; 32]);
        let new_key = Pubkey([b'N'; 32]);
        e.wallets.update(old_key, |a| *a = crate::registry::tests::wallet_acc(6, 3));
        e.max_slot = 1060;
        let p = ScoreParams::new(3);
        let snap = snapshot_and_update(&mut e, p);
        assert_eq!(snap.counts.registry_wallets, 1);
        // 100 hours later a second wallet registers; the first is dormant (48 h bound)
        let late = 1060 + 9_000 * 100;
        e.wallets.update(new_key, |a| *a = crate::registry::tests::wallet_acc_at(late - 100, 6, 3));
        e.max_slot = late;
        e.streaming = true;
        let snap = snapshot_and_update(&mut e, p);
        assert_eq!((snap.counts.registry_wallets, snap.counts.registry_dormant, snap.counts.registry_active), (2, 1, 1));
        let engine = Mutex::new(e);
        let r = write_registry_files(&cli, &engine, &lock_outputs()).unwrap();
        assert_eq!((r.entries, r.archived, r.index), (1, 1, 1));
        assert_eq!(r.paths.len(), 3, "the archive, then the registry pair: {:?}", r.paths);
        assert_eq!(r.paths[0], dir.join("registry_archive.jsonl"));
        let archive = fs::read_to_string(dir.join("registry_archive.jsonl")).unwrap();
        assert_eq!(archive.lines().count(), 1);
        let line: serde_json::Value = serde_json::from_str(archive.lines().next().unwrap()).unwrap();
        assert_eq!(line["address"], old_key.to_string());
        assert_eq!(line["archived_slot"], late);
        assert!(line["archived_utc"].as_str().unwrap().ends_with('Z'));
        let reg: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("registry.json")).unwrap()).unwrap();
        let entries = reg["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["address"], new_key.to_string());
        assert_eq!(reg["counts"]["archive_index"], 1);
        assert_eq!(reg["counts"]["archived"], 1);
        assert_eq!(reg["dormant_hours"], 48.0);
        assert_eq!(fs::read_to_string(dir.join("registry.csv")).unwrap().lines().count(), 2);
        {
            let eng = lock_engine(&engine);
            assert_eq!(eng.registry.len(), 1);
            assert!(eng.registry.archived(&old_key, Role::Wallet).is_some());
            assert!(!eng.registry.contains(&old_key, Role::Wallet));
            assert_eq!(eng.wallets.protected_len(), 1, "the archived key is no longer shielded");
        }
        // a second round with nothing dormant appends nothing and lists no archive path
        let r = write_registry_files(&cli, &engine, &lock_outputs()).unwrap();
        assert_eq!((r.entries, r.archived, r.index, r.paths.len()), (1, 0, 1, 2));
        assert_eq!(fs::read_to_string(dir.join("registry_archive.jsonl").as_path()).unwrap(), archive);
        // the next start reads both files back: the archived key is indexed, the live one loaded
        let (back, _) = registry::startup_registry(&dir, false).unwrap();
        assert_eq!((back.len(), back.archive_len(), back.archive_read, back.archive_corrupt), (1, 1, 1, 0));
        assert!(back.contains(&new_key, Role::Wallet) && back.archived(&old_key, Role::Wallet).is_some());
        fs::remove_dir_all(&dir).unwrap();
    }
}
