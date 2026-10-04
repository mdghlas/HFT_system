//! The run-mode stage [design; bot/SPEC.md §1 names no file for it — `ingest.rs` owns the frame
//! pipeline and would pass 900 lines with this in it].
//!
//! It is the part of the pipeline that turns a detected `Trigger` into a decision, an intent and a
//! paper position, and that drives every open position's exit loop at the slot boundary.  The same
//! code runs live (`hft-bot run`) and on a replay of the recorded frames — every input comes from
//! the record (its clocks, its slot, its bytes, its kind-5 chain reads), so a replay reproduces the
//! run's `decisions_*.jsonl` and `intents_*.jsonl` line for line (SPEC §11, replay-clean).
//!
//! Order inside one transaction, which is what makes the decision honest (SPEC §5, §6.2): the
//! trigger is decided on the curve state **before** its own buy, and the frame's events are applied
//! to the cache afterwards.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use serde::Serialize;
use sha2::{Digest, Sha256};
use solana_keypair::Keypair;
use solana_pubkey::Pubkey;
use solana_signer::Signer;

use crate::book::{Book, CurveCache};
use crate::coin_addrs::HotAddrs;
use crate::decide::{decide, Decision, DecideCtx, RiskSnapshot, SkipReason};
use crate::detector::Trigger;
use crate::engine_json::EngineConfig;
use crate::exit_loop::{PosState, Reason, SlotObs};
use crate::landing::{Landing, NoncePool, ShadowSender, Tips};
use crate::list::ListSnapshot;
use crate::metrics::{Event as MetricsEvent, MetricsTx};
use crate::types::{Lane, Side};
use crate::wire::layout::{FeeConfig, Global};
use crate::wire::{self, events::Event as PumpEvent};
use crate::writer::LogId;

// ------------------------------------------------------------------ chain constants read once

/// `SysvarRent111111111111111111111111111111111` — the LIVE rent, never a constant (SPEC §6.1).
pub const SYSVAR_RENT: Pubkey = wire::pk("SysvarRent111111111111111111111111111111111");

/// The loaded-data limit of the every-Nth v1 RECORD (`landing.v1_record_every`, built only when
/// the sent envelope is legacy) when the engine carries no `landing.loaded_data_limit_buy`: the
/// 64 MiB the harness used (`cu.md:114`).  It is written to a record that is never sent and
/// prices nothing; a SENT v1 copy always takes the engine's key and is refused without one
/// (step 3B, 2026-09-30 — the old `PUMP_PROGRAMDATA_BYTES + 10,240` guess is gone).
pub const V1_RECORD_LOADED_DATA_FALLBACK: u32 = 64 * 1024 * 1024;

/// Solana's own per-account storage overhead, added to the data length before the rent is
/// computed (`solana_rent::ACCOUNT_STORAGE_OVERHEAD`).
pub const ACCOUNT_STORAGE_OVERHEAD: u64 = 128;

/// The rent sysvar's 17 bytes: `lamports_per_byte_year` u64, `exemption_threshold` f64,
/// `burn_percent` u8.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rent {
    pub lamports_per_byte_year: u64,
    pub exemption_threshold: f64,
}

impl Rent {
    pub fn decode(d: &[u8]) -> Option<Rent> {
        if d.len() < 17 {
            return None;
        }
        let mut a = [0u8; 8];
        a.copy_from_slice(&d[0..8]);
        let lamports_per_byte_year = u64::from_le_bytes(a);
        a.copy_from_slice(&d[8..16]);
        let exemption_threshold = f64::from_le_bytes(a);
        if lamports_per_byte_year == 0 || !(exemption_threshold.is_finite() && exemption_threshold > 0.0) {
            return None;
        }
        Some(Rent { lamports_per_byte_year, exemption_threshold })
    }

    pub fn exempt_minimum(&self, space: u64) -> u64 {
        (((ACCOUNT_STORAGE_OVERHEAD + space) * self.lamports_per_byte_year) as f64 * self.exemption_threshold) as u64
    }
}

// ------------------------------------------------------------------ the run configuration

/// What the runtime needs from `config.json` and the engine, resolved once at start.
#[derive(Debug, Clone)]
pub struct RuntimeCfg {
    pub shadow: bool,
    pub out_dir: PathBuf,
    pub relays: Vec<String>,
    pub tip_accounts: BTreeMap<String, Vec<Pubkey>>,
    pub tip_placeholder: Pubkey,
    pub executor: Pubkey,
    pub v1_record_every: u64,
    pub list_max_age_s: u64,
    pub config_risk: crate::config::Risk,
    pub nonce_pool_size: u32,
    pub run_id: u64,
    /// live mode (2026-09-21, `runtime/live.rs`): the real nonce accounts, the service lane for
    /// tipless RECLAIM / SWEEP sends, and the three cadences of `config.landing`
    pub nonce_accounts: Vec<Pubkey>,
    pub service_relay: String,
    pub sell_verdict_slots: u64,
    pub reclaim_grace_slots: u64,
    /// step 3E (2026-09-30, `guard_rule.rs`): the reference price the buy's floor is set on —
    /// `Tight` (today's, the trigger alone) or `PerLead` (the engine's `landing.guard_rule`:
    /// the lead's side wallets from the registry, one stranger on the most-contested third);
    /// `landing.guard_rule` of the config, `tight` in every shipped file
    pub guard_mode: crate::guard_rule::GuardMode,
    pub reclaim_wait_slots: u64,
    pub cu_limit_sweep: u32,
    /// 2026-09-30 (step 3A part 3, `burst.rs`): the engine's buy paths resolved against the
    /// config at start (`landing.burst_buys`); `None` = one copy per engine relay, as before
    pub burst: Option<Arc<crate::burst::BurstPlan>>,
    /// the slot whose leader picks the Sender region: the trigger's slot + this
    /// (`landing.leader_slot_offset`, default 1)
    pub leader_slot_offset: u64,
    /// how often `getSlotLeaders` is asked and for how many slots (`landing.slot_leaders_*`)
    pub slot_leaders_refresh_s: u64,
    pub slot_leaders_limit: u16,
    /// step 3B (2026-09-30): the envelope of every BUY copy and of every curve SELL copy
    /// (`landing.envelope`, `landing.sell_envelope`); a v1 choice needs the engine's
    /// loaded-data key for the coin's token program, else the build refuses
    pub buy_envelope: crate::types::EnvelopeKind,
    pub sell_envelope: crate::types::EnvelopeKind,
    /// how often `getPriorityFeeEstimate` is asked while the fee rule polls (`landing.fee_estimate_poll_ms`)
    pub fee_estimate_poll_ms: u64,
    /// the process's live stamp clock — the ONLY wall-time read on the send path, and the same
    /// base `Trigger.recv_mono_ns` was stamped on, so `stamp().1 - recv_mono_ns` is the trigger's
    /// age in ns at send time (DECISIONS 56(a)).  Never read on the decision path: replay must
    /// stay deterministic, so the age goes into a counters histogram (not diffed), not a line.
    pub live_clock: crate::streams::LiveClock,
    /// review batch 9 (2026-10-04): which paper arms run (`paper.arms.study`, `paper.arms.target`,
    /// `paper.late_default` of the config; all on by default) — and, review batch 10,
    /// `paper.age_out`: the paper copies of triggers skipped only for the coin's age
    pub paper: crate::config::PaperCfg,
}

/// What the run reports (the status line, `run_summary.json`, BUILD_LOG).
#[derive(Debug, Clone, Default, Serialize)]
pub struct RuntimeCounters {
    pub decisions: u64,
    pub acted: u64,
    pub skipped: u64,
    pub by_reason: BTreeMap<String, u64>,
    pub intents_built: u64,
    pub intents_by_template: BTreeMap<String, u64>,
    pub copies_recorded: u64,
    pub build_refusals: BTreeMap<String, u64>,
    pub positions_opened: u64,
    pub positions_closed: u64,
    pub positions_paused: u64,
    pub sales_by_reason: BTreeMap<String, u64>,
    pub loop_transitions: BTreeMap<String, u64>,
    pub risk_vetoes: BTreeMap<String, u64>,
    pub curve_cache_len: u64,
    pub curve_cache_evictions: u64,
    pub pnl_paper_sol: f64,
    /// live: realised (net sale − size) over closed LIVE positions, from the fills
    pub pnl_live_sol: f64,
    /// live: the lifecycle counters of `runtime/live.rs`
    pub live: LiveCounters,
    pub chain_reads: u64,
    /// §7.5 sweeps run (shadow: recorded, never sent)
    pub orphan_sweeps: u64,
    /// sales the paper book could not price because the curve had completed (§8.3 `unpriced`)
    pub sales_unpriced: u64,
    /// v1 second records built for the step-4 sync test (§6.1, every `v1_record_every`th intent)
    pub v1_records: u64,
    /// how often `book.json`'s finished-history bound pruned it
    pub book_pruned: u64,
    /// nonces returned to the pool by a paper landing (§6.7)
    pub nonces_advanced: u64,
    /// DECISIONS 56(a): trigger age just before the first hand-off — read after the first batch
    /// is signed (live clock − `recv_mono_ns`; the µs figures are the `in_box_*` histograms), bucketed
    /// `"<10ms"`, `"10-25"`, … — the distribution the millisecond budget is set from.  Filled in
    /// shadow and live alike; meaningless in replay (replay's "now" is unrelated), which is why
    /// it lives here and not on the intent line.
    pub trigger_age_ms_hist: BTreeMap<String, u64>,
    /// review B2 (2026-10-03): the in-box path of every BUY at microsecond resolution, on the live
    /// clock — the trigger's receive stamp to the FIRST hand-off (the stamp every copy of the
    /// first batch carries) and to the LAST (every copy of the intent is with the sender), in
    /// 50 µs buckets (`timing::in_box_bucket`).  The millisecond histogram above cannot resolve
    /// the 0.2–1.5 ms this path is, and a shadow run writes a per-copy stamp nowhere else.  Shadow
    /// and live alike; on no line, so a replay's rows stay byte-identical (and, as above,
    /// meaningless in a replay).
    pub in_box_first_us_hist: BTreeMap<String, u64>,
    pub in_box_last_us_hist: BTreeMap<String, u64>,
    /// BUYs refused live because the trigger was older than `landing.max_trigger_age_ms`
    pub trigger_too_old: u64,
    /// positions an earlier run left open, paused at start-up (§7.6)
    pub positions_carried_paused: u64,
    /// positions a stream gap voided (§3.4): never priced into `pnl_paper_sol`
    pub positions_censored: u64,
    /// what the censored positions WOULD have made, kept apart from the run's P&L
    pub pnl_censored_sol: f64,
    /// positions the operator's HALT file paused (§9.4)
    pub positions_halted: u64,
    /// checkpoints the writer thread could not complete (§7.6: never a discarded `Result`)
    pub checkpoint_failures: u64,
    /// step 3D (2026-09-30): the journal lines queued before a send (`runtime/journal.rs`)
    pub journal_appends: u64,
    /// intents recovered from the journal at start (sent after the last run's checkpoint)
    pub journal_folded_at_start: u64,
    /// the burst's leader-region path (step 3A part 3): intents whose leader copy went to the
    /// leader's own regional lane, fell back to its relay, or was dropped as a duplicate of a
    /// fixed-region copy; the slot-leader windows and leader maps installed
    pub leader_region_used: u64,
    /// 2026-10-02 (DECISIONS 88): intents whose copies went in two batches (`landing.burst_first_batch`)
    pub burst_second_batches: u64,
    pub leader_region_fallback: u64,
    pub leader_region_dropped: u64,
    pub slot_leaders_updates: u64,
    pub leader_map_updates: u64,
    /// review E-09 (2026-10-03): slot-leader windows left unjoined because the leader map was
    /// older than `leader_map::LEADER_MAP_MAX_AGE_S` (48 h) — the map is treated as absent and
    /// every leader copy of the window falls back (`leader_region_fallback` counts those)
    pub leader_map_stale: u64,
    /// step 3B: `getPriorityFeeEstimate` replies installed; buys priced by the fee rule (on);
    /// buys built as v1 copies; v1 builds refused for a missing loaded-data key
    pub fee_estimate_updates: u64,
    pub fee_rule_applied: u64,
    pub buys_v1: u64,
    /// 1 when the journal's last line was torn at start (tolerated, the rest folded)
    pub journal_torn_tail: u64,
    /// whole-book snapshots queued (`queue_book_write`): the checkpoints and the live chain
    /// verdicts — never the trigger path any more (`no_snapshot_on_the_trigger_path`)
    pub book_snapshots: u64,
    /// log lines the writer's queue refused (dropped, never state); a run with a non-zero
    /// count is not replay-comparable (`bot/EXIT_CRITERION.md`)
    pub log_lines_dropped: u64,
    /// money-state jobs that found the writer's queue full and waited for a slot
    pub writer_waits: u64,
    /// journal truncations the writer skipped because the `book.json` write before them failed
    /// on the disk, and checkpoints that never queued one because the book could not be
    /// serialised or handed to the writer (2026-09-30 review: the journal is then the only
    /// durable copy of the intents it holds, SPEC §7.6)
    pub journal_truncate_skipped: u64,
    pub journal_truncate_not_queued: u64,
    /// paper messages the paper thread's queue refused (the open windows were censored)
    pub paper_dropped: u64,
    /// §8.3 paper positions written to `paper_positions_<stamp>.jsonl` (2 per acted trigger:
    /// one per paper size)
    pub paper_positions: u64,
    /// paper positions a broken slot voided (`exits.md:198-200`)
    pub paper_broken: u64,
    /// paper positions a stream gap touched (§3.4)
    pub paper_censored: u64,
    /// arms that could not price a sale (the pool could not hold the position)
    pub paper_unpriced_arms: u64,
    /// (C) DECISIONS 49(b): late-default paper entries opened on discarded triggers
    pub late_default_opened: u64,
    /// …discarded buys whose coin the curve cache had never seen, so no fill could be priced
    pub late_default_uncached: u64,
    /// …dropped because the queue was full (never allowed to grow)
    pub late_default_dropped: u64,
    /// review batch 9: arm sets opened on our own landed buys (`paper_live_fill` rows; live runs
    /// only — not written while 0, so a shadow run's counters are the ones it always wrote)
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub paper_live_fills: u64,
    /// …landed buys booked WITHOUT their own frame (a fetched fill, the seeded balance): the
    /// trades between the fill and the booking were never seen, so no arm set is opened on them
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub paper_live_fills_unframed: u64,
    /// review batch 10 (`paper.age_out`): lane-W triggers skipped ONLY for the coin's age whose
    /// paper copy was handed to the paper thread (`paper_age_out` rows, one per paper size) —
    /// not written while 0, so a run with the family off writes the counters it always wrote
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub paper_age_out_opened: u64,
    /// …whose copy the paper thread's queue refused (full): dropped and counted, never waited for
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub paper_age_out_dropped: u64,
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

/// A paper sale decided at the boundary that OPENED slot `slot`: it lands inside that slot and is
/// priced on its end reserves (SPEC §7.1, the same convention as `sol_live` for a time tick).
#[derive(Debug, Clone, Copy)]
struct PendingSale {
    position_id: u64,
    slot: u64,
    k: usize,
    tokens: u128,
    reason: Reason,
    intent_id: u64,
}

/// The run-mode stage.
pub struct Runtime {
    pub engine: Arc<EngineConfig>,
    pub cfg: RuntimeCfg,
    pub book: Book,
    pub cache: CurveCache,
    pub landing: Landing,
    pub hot: Keypair,
    pub global: Option<Global>,
    pub rent: Option<Rent>,
    /// the live pump `FeeConfig`: a lane-C seed reads its tier at `R1`'s market cap — the fee
    /// basis points are NEVER constants (SPEC §5, §6.2)
    pub fee_config: Option<FeeConfig>,
    /// a non-zero `getBalance` on the throw-away key (SPEC §6.5): alarm 4 on every status line,
    /// **not fatal** — the default build cannot spend it, and a stranger's dust must not stop
    /// the bot
    pub shadow_key_funded: bool,
    pub sender: ShadowSender,
    /// the `live` feature's relay client, installed by `main` when `mode.shadow` is false; `None`
    /// in shadow and in every replay, where `sender` records instead (2026-09-21)
    pub live_sender: Option<Box<dyn crate::landing::Sender>>,
    /// the paper arms of §8.3: one book of its own, fed by the same backbone events — on its
    /// own thread since step 3D (`paper_thread.rs`)
    pub paper: crate::paper_thread::PaperHandle,
    /// our own derived addresses, once per run (`coin_addrs.rs`, step 3D)
    pub hot_addrs: HotAddrs,
    /// `pubkey -> (owner, lamports, data)` of the accounts this run READ from chain (§10.11):
    /// `Global`, `FeeConfig` and the rent sysvar, kept verbatim for the sync test
    pub raw_accounts: BTreeMap<String, (String, u64, Vec<u8>)>,
    pub metrics: MetricsTx,
    pub kill: Arc<AtomicU8>,
    pub counters: RuntimeCounters,
    /// `decisions_<stamp>.jsonl` / `intents_<stamp>.jsonl` / `live_<stamp>.jsonl` — written by
    /// the writer thread (`LogId`), never by this thread (step 3D)
    pub decisions_path: PathBuf,
    pub intents_path: PathBuf,
    /// live mode: what was sent and not yet ruled on, the blockhash, the pending reads
    pub live: LiveState,
    /// live mode: the reader thread's inbox for chain reads (`main::spawn_chain_reader`)
    pub chain_reads: Option<std::sync::mpsc::SyncSender<crate::streams::rpc::RpcMethod>>,
    /// live mode: mints of positions re-armed at start (and orphans booked by the sweep) whose
    /// bonding-curve account must be read so the sell can be priced; drained by `ask_rearm_reads`
    pub rearm_reads: Vec<(Pubkey, Pubkey)>,
    /// live mode: open live positions + buys in flight, for `main`'s drain (2026-09-22)
    pub live_exposure: Arc<std::sync::atomic::AtomicU64>,
    pub live_path: PathBuf,
    /// the leader → region map (a kind-4 `Control::LeaderRegions` record), the last
    /// `getSlotLeaders` window (a kind-5 record) and their join, slot → region — the burst's
    /// leader-region path reads `slot_regions` per intent (`burst.rs`, `leader_map.rs`)
    pub leader_map: Option<Arc<crate::leader_map::LeaderMap>>,
    pub slot_leaders: Option<crate::leader_map::SlotLeaders>,
    pub slot_regions: crate::leader_map::SlotRegions,
    /// the record clock at which the next `getSlotLeaders` is due (0 = at once)
    next_slot_leaders_ask_unix_ns: u64,
    /// review E-09 (2026-10-03): the record clock of the last `getSlotLeaders` reply — the clock
    /// the leader map's age is judged on, refreshed with every window (0 = no window yet)
    leader_clock_unix_ns: u64,
    /// that clock when the map in hand was first joined with a window: the base of its age when
    /// its own `generated_at` does not parse (0 = not joined yet)
    leader_map_joined_unix_ns: u64,
    /// the one `leader_map_stale` alarm of the map in hand was raised
    leader_map_stale_alarmed: bool,
    /// step 3B: the last `getPriorityFeeEstimate` reply (a kind-5 record, live or replayed) at
    /// the rule's level, and when the next ask is due
    pub fee_estimate: Option<crate::fee_rule::FeeEstimate>,
    next_fee_estimate_ask_unix_ns: u64,
    seq: u64,
    /// the journal line counter of this run (`runtime/journal.rs`)
    journal_seq: u64,
    pending: Vec<PendingSale>,
    /// (unix ns, SOL) of every BUY sent (live) or opened (paper) in the last hour — the
    /// `max_sol_per_hour` meter (§5 step 9).  Review L2 (2026-10-03): each intent charges its size
    /// plus its costliest SINGLE copy, never every copy's tip — one nonce, one landing
    /// (`build.rs` `hour_charge_lamports`); the paper charge is the size live would have sent
    /// (review C4: shadow's would-be veto reads what live would)
    sol_hour: std::collections::VecDeque<(u64, f64)>,
    /// live (2026-09-22): base + priority fees paid by landed-but-failed copies of ours, rolling
    /// hour — the fifth cap's meter, from the chain's own balance deltas
    failed_fees_hour: std::collections::VecDeque<(u64, u64)>,
    /// live: the hot key's lamports as last known (start-up read + every landed delta + the
    /// periodic read), and the value at the run's start for the loss stop
    pub hot_lamports: Option<u64>,
    pub hot_lamports_start: Option<u64>,
    /// live (review batch 8b, 2026-10-04): the principal that was ALREADY out when the start
    /// balance was read — the live positions carried over a restart (re-armed in `new`, before
    /// any read).  The start balance never held it, so the loss stop's starting point is
    /// `hot_lamports_start` plus this; without it the size of a carried position was added back
    /// to a start it was never part of, and its sale's proceeds read as a gain for the run
    pub hot_start_principal: u64,
    /// slots whose decisions are voided by a gap (§3.4): the gap's own slot and the next — and,
    /// after a LaserStream resubscription that replays, every slot up to the server's head and the
    /// next (review A5, `on_gap`)
    gap_through_slot: u64,
    last_boundary_slot: u64,
    /// the side thread that does every file write and the status line (§9 item 1;
    /// `facts/runtime_and_safety.md:81-83`: "checkpoints … never on the [decision] thread")
    pub writer: crate::writer::Writer,
    /// HALT (`<out_dir>/HALT`, §9.4) is latched: the positions are paused once, not once a slot
    halted: bool,
    /// what HALT paused, so removing the file resumes exactly those positions — never the ones an
    /// earlier run left `Paused{Operator}` at start-up, which stay for the operator (§7.6)
    halted_ids: Vec<(u64, PosState)>,
    /// `(recv_unix_ns of the closing frame, pnl SOL)` of every closed paper position in the last
    /// 24 h — the status line's "P&L paper per hour/day" (§9.2).  The clock is the RECORD's, never
    /// the OS's, so a replay reproduces the same line (§3.6).
    pnl_hist: std::collections::VecDeque<(u64, f64)>,
    /// (C) DECISIONS 49(b): discarded triggers whose backbone event said BUY, waiting for their
    /// slot to CLOSE so the paper arm can be priced at the end-of-slot fill — which is the fill an
    /// undecodable trigger could ever have reached, and it is already −0.0037 ± 0.0017 per SOL at
    /// a 0.30 win rate before landing costs (`results/18_wallet_luck/gated_hot_by_fill.json`).
    /// Bounded; never a live path.
    late_pending: Vec<LateDefault>,
    /// review C5 / A6 / HI-5 (2026-10-03): the run's credit meter (`main` installs it in live and
    /// shadow runs; a replay has none) and its last-24-hour total as last read — the figure the
    /// risk snapshot carries, so the meter's lock is never taken on the trigger path
    pub credit_meter: Option<Arc<crate::streams::rpc::CreditMeter>>,
    credits_24h: f64,
}

/// One queued late-default paper entry (DECISIONS 49(b)).
#[derive(Debug, Clone)]
struct LateDefault {
    mint: Pubkey,
    lead: Pubkey,
    slot: u64,
    txi: u32,
    terminal: String,
    class: String,
    engine_class: Option<String>,
    class_ix: usize,
}

/// How many late-default entries wait for their slot to close.  A slot is 350 ms and the queue
/// drains on the next boundary, so this is many times the working set; the excess is dropped and
/// counted rather than allowed to grow.
const LATE_PENDING_CAP: usize = 4_096;

/// The size a "per-class default size" fallback would have used, in lamports.  **This is not a
/// money-moving constant**: nothing live ever reads it (DECISIONS 49 rejected the live fallback
/// outright), it exists only so the paper arm has a size to report, and it is the study's own
/// reporting size — 1 SOL, the unit every edge figure in `FINAL_MATH_ENGINE.json` is quoted per.
const LATE_DEFAULT_SIZE_LAM: u64 = 1_000_000_000;

/// The rent of a seeded token account (Token-2022 with the extension, the larger of the two),
/// paid on the buy and refunded on the close — the cost lines subtract it (2026-09-22).
pub const SEEDED_RENT_LAMPORTS: u64 = 1_600_000;

/// The base fee per signature, charged whenever a transaction is included, success or failure
/// (`program/SPEC_CORE.md` §8).
pub const LAMPORTS_PER_SIGNATURE: u64 = 5_000;

impl Runtime {
    /// The sender in force: the relay client when one is installed (live), else the recorder.
    pub(crate) fn active_sender(&self) -> &dyn crate::landing::Sender {
        match self.live_sender.as_deref() {
            Some(s) => s,
            None => &self.sender,
        }
    }

    pub fn new(
        out_dir: &Path,
        stamp: &str,
        engine: Arc<EngineConfig>,
        cfg: RuntimeCfg,
        hot: Keypair,
        metrics: MetricsTx,
        kill: Arc<AtomicU8>,
    ) -> std::io::Result<Runtime> {
        std::fs::create_dir_all(out_dir)?;
        // the writer thread owns the three logs and the journal (step 3D): the files are
        // created here, at start-up, and every later write is a queued job
        let writer = crate::writer::Writer::start();
        let decisions_path = out_dir.join(format!("decisions_{stamp}.jsonl"));
        let intents_path = out_dir.join(format!("intents_{stamp}.jsonl"));
        let live_path = out_dir.join(format!("live_{stamp}.jsonl"));
        writer.attach_log(LogId::Decisions, &decisions_path)?;
        writer.attach_log(LogId::Intents, &intents_path)?;
        writer.attach_log(LogId::Live, &live_path)?;
        let signer = hot.pubkey();
        // §8.3: the paper arms' landing-cost scenarios come from the engine file, never from a
        // constant in the bot
        let engine_scenarios = engine.scenarios.clone();
        // review batch 9: which arm families the paper book runs (`paper.arms.*`)
        let paper_arms = cfg.paper.arm_switches();
        let mut book = Book::load_checked(&cfg.out_dir)?.unwrap_or_else(|| Book::new(cfg.run_id));
        // SPEC §7.6: the intents sent after the last checkpoint sit in the journal — folded onto
        // the snapshot before anything else reads the book (a damaged journal refuses the start,
        // like a `book.json` that will not parse)
        let fold = journal::fold(&cfg.out_dir, &mut book)?;
        writer.attach_journal(&cfg.out_dir.join(journal::JOURNAL_FILE))?;
        // SPEC §7.6 / §9.6 step 7: "a restart never assumes continuity".  A live bot resumes each
        // exit loop from the slot clock and backfills the window; the PAPER book cannot — its
        // `SlotObs` accumulators are not persisted and there is no backfill to rebuild them from —
        // so a position carried over from an earlier run is PAUSED for the operator instead of
        // being silently forgotten [design].  It stays in the book and the orphan sweep keeps
        // seeing it (§7.5).
        // 2026-09-22 (pre-flight audit): a LIVE position carried across a restart is NOT paused —
        // its tokens are real and sit in its seeded account; it is re-armed like an orphan: Open,
        // exit Tick(0) (sell at the next boundary), protect off, a fresh observation base, and its
        // curve is read from chain (`rearm_reads`) so the sell can be priced before any market
        // trade arrives.  Paper positions keep the pause (their accumulators cannot be rebuilt).
        let mut rearmed: Vec<(Pubkey, Pubkey, u64)> = Vec::new();
        let carried = book
            .positions
            .iter_mut()
            .filter(|p| matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm))
            .map(|p| {
                if cfg.shadow || p.paper {
                    p.state = PosState::Paused { why: crate::exit_loop::PauseReason::Operator };
                } else {
                    p.state = PosState::Open;
                    p.exit = crate::engine_json::ExitSpecPinned { base: crate::engine_json::Base::Tick(0), lead_sell_lam: u64::MAX, creator_sell_lam: u64::MAX, timeout_k: 0, overlay_flow: None, overlay_green: None, protect: false };
                    p.sell = crate::exit_loop::SellLoop::start(p.entry_slot);
                    rearmed.push((p.mint, p.token_program, p.id));
                }
                p.id
            })
            .count();
        for (mint, _, id) in &rearmed {
            let entry_price = book.positions.iter().find(|p| p.id == *id).map(|p| p.entry_price).unwrap_or(0.0);
            let tokens = book.positions.iter().find(|p| p.id == *id).map(|p| p.tokens).unwrap_or(0);
            let (lead, launcher, slot) = book.positions.iter().find(|p| p.id == *id).map(|p| (p.lead, p.creator, p.entry_slot)).unwrap_or_default();
            book.obs.insert(*id, crate::book::SlotObsBuilder::new(slot, 0, lead, launcher, 0, 0, entry_price));
            book.eval.insert(*id, crate::exit_loop::EvalState::new(tokens as u128, entry_price));
            let _ = mint;
        }
        book.run_id = cfg.run_id;
        let pool = NoncePool::synthetic(&signer, cfg.nonce_pool_size, cfg.run_id).map_err(|e| std::io::Error::other(format!("{e:?}")))?;
        let landing = Landing::new(signer, cfg.run_id, book.next_intent_id, book.seeds_used.clone(), pool);
        let mut rt = Runtime {
            engine,
            cfg,
            book,
            cache: CurveCache::new(),
            landing,
            hot,
            global: None,
            rent: None,
            fee_config: None,
            shadow_key_funded: false,
            sender: ShadowSender::new(),
            live_sender: None,
            paper: crate::paper_thread::PaperHandle::spawn(crate::paper::PaperBook::new(out_dir, stamp, engine_scenarios)?.with_arms(paper_arms)),
            hot_addrs: HotAddrs::derive(&signer),
            raw_accounts: BTreeMap::new(),
            metrics,
            kill,
            counters: RuntimeCounters::default(),
            decisions_path,
            intents_path,
            live: LiveState::default(),
            chain_reads: None,
            rearm_reads: Vec::new(),
            live_exposure: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            live_path,
            leader_map: None,
            slot_leaders: None,
            slot_regions: crate::leader_map::SlotRegions::default(),
            next_slot_leaders_ask_unix_ns: 0,
            leader_clock_unix_ns: 0,
            leader_map_joined_unix_ns: 0,
            leader_map_stale_alarmed: false,
            fee_estimate: None,
            next_fee_estimate_ask_unix_ns: 0,
            seq: 0,
            journal_seq: 0,
            pending: Vec::new(),
            sol_hour: std::collections::VecDeque::new(),
            failed_fees_hour: std::collections::VecDeque::new(),
            hot_lamports: None,
            hot_lamports_start: None,
            hot_start_principal: 0,
            gap_through_slot: 0,
            last_boundary_slot: 0,
            writer,
            halted: false,
            halted_ids: Vec::new(),
            pnl_hist: std::collections::VecDeque::new(),
            late_pending: Vec::new(),
            credit_meter: None,
            credits_24h: 0.0,
        };
        rt.counters.positions_carried_paused = carried as u64;
        rt.counters.journal_folded_at_start = fold.folded as u64;
        rt.counters.journal_torn_tail = u64::from(fold.torn_tail);
        if fold.folded > 0 || fold.torn_tail {
            let _ = rt.metrics.push(MetricsEvent::Alarm {
                level: 4,
                code: "journal_folded".into(),
                text: format!(
                    "{} intents recovered from the journal (sent after the last run's checkpoint){}; their seeds are used and §7.3 decides their nonces",
                    fold.folded,
                    if fold.torn_tail { ", its last line torn" } else { "" }
                ),
                position: None,
            });
        }
        if carried > 0 {
            let _ = rt.metrics.push(MetricsEvent::Alarm {
                level: 4,
                code: "restart_carried_positions".into(),
                text: format!("{carried} positions from an earlier run were carried: {} live ones re-armed to sell at the next boundary, the paper ones paused (a restart never assumes continuity)", rearmed.len()),
                position: None,
            });
        }
        rt.rearm_reads = rearmed.into_iter().map(|(mint, tp, _)| (mint, tp)).collect();
        Ok(rt)
    }

    /// A kind-5 RPC record (live or replayed): the two chain constants the BUY builder needs.
    /// Nothing else is read from RPC in shadow, so a replay of the frames is self-contained.
    /// The bot's own starting state, written into the frame stream at start-up so a replay begins
    /// where the run began (SPEC §11, replay-clean) [design: the intent id is bot state, not frame
    /// state — it comes from `book.json`, which a replay does not share, and the BUY's seed is
    /// `sha256(signer ‖ id ‖ run_id)`, so a different id changes the signed bytes.  It rides on
    /// the kind-5 record, whose reader already runs in both paths, under a `bot.` method name that
    /// no `RpcMethod` can produce].
    pub const START_STATE_METHOD: &'static str = "bot.runtime_state";

    /// The record `main` feeds at start-up (and a replay reads back).
    pub fn start_state_record(&self, unix_ns: u64, mono_ns: u64) -> crate::frame::Record {
        let pair = serde_json::json!({
            "method": Self::START_STATE_METHOD,
            "params": [],
            "response": { "next_intent_id": self.landing.next_intent_id, "run_id": self.cfg.run_id },
            "latency_ms": 0,
            "shadow_simulated": true,
        });
        crate::frame::Record::new(crate::frame::kind::RPC, unix_ns, mono_ns, 0, serde_json::to_vec(&pair).unwrap_or_default())
    }

    /// A kind-5 record (a chain read's request and reply), live or replayed.  `unix_ns` is the
    /// record's receive stamp (the record clock), which dates the fee estimate.
    pub fn on_rpc_record(&mut self, payload: &[u8], unix_ns: u64) {
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(payload) else { return };
        let method = v.get("method").and_then(|m| m.as_str()).unwrap_or("");
        if method == Self::START_STATE_METHOD {
            let next = v.get("response").and_then(|r| r.get("next_intent_id")).and_then(|x| x.as_u64()).unwrap_or(0);
            // never move the counter BACKWARDS: a live run that re-reads its own record keeps its
            // book's value, and a seed is never reused
            if next > self.landing.next_intent_id {
                self.landing.next_intent_id = next;
                self.book.next_intent_id = next;
            }
            return;
        }
        // the slot-leader window (step 3A part 3, `leader_map.rs`): asked by `maybe_ask_slot_leaders`
        // in shadow and live alike, joined with the map into `slot_regions`
        if method == "getSlotLeaders" {
            let params = v.get("params").cloned().unwrap_or(serde_json::Value::Null);
            let response = v.get("response").cloned().unwrap_or(serde_json::Value::Null);
            self.on_slot_leaders(&params, &response, unix_ns);
            return;
        }
        // the fee estimate (step 3B, `fee_rule.rs`): asked by `maybe_ask_fee_estimate`, read at
        // the rule's level; a reply without it (an error) leaves the last estimate standing,
        // whose age then rules it out
        if method == "getPriorityFeeEstimate" {
            let response = v.get("response").cloned().unwrap_or(serde_json::Value::Null);
            self.on_fee_estimate(&response, unix_ns);
            return;
        }
        // live mode (2026-09-21): the nonce pool is installed from the start-up
        // `getMultipleAccounts` over `cfg.nonce_accounts` (live or replayed), and every other
        // reply the live module asked for goes to it — before the shadow-era handlers below
        if !self.cfg.shadow {
            let params = v.get("params").cloned().unwrap_or(serde_json::Value::Null);
            let response = v.get("response").cloned().unwrap_or(serde_json::Value::Null);
            if method == "getMultipleAccounts" && !self.cfg.nonce_accounts.is_empty() {
                let keys: Vec<Pubkey> = params.get(0).and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|k| k.as_str().and_then(|k| k.parse().ok())).collect()).unwrap_or_default();
                if !keys.is_empty() && keys.iter().all(|k| self.cfg.nonce_accounts.contains(k)) {
                    self.install_live_nonces(&keys, &response);
                    return;
                }
            }
            if matches!(method, "getLatestBlockhash" | "getSignatureStatuses" | "getTransaction" | "getTokenAccountsByOwner") {
                self.on_live_rpc_reply(method, &params, &response);
                return;
            }
            if method == "getAccountInfo" {
                let who = params.get(0).and_then(|p| p.as_str()).and_then(|p| p.parse::<Pubkey>().ok());
                let ours = who
                    .map(|w| {
                        self.landing.nonces.slot_of(&w).is_some()
                            || self.live.sent.iter().any(|s| matches!(&s.kind, SentKind::Buy(b) if b.seeded == w))
                            || self.live.curve_reads.contains_key(&w)
                            || self.book.positions.iter().any(|p| !p.paper && wire::bonding_curve(&p.mint) == w)
                    })
                    .unwrap_or(false);
                if ours {
                    self.on_live_rpc_reply(method, &params, &response);
                    return;
                }
            }
        }
        if method == "getBalance" {
            // SPEC §6.5: the shadow key must hold nothing.  A balance raises alarm 4 for the
            // life of the run and changes nothing else.
            self.counters.chain_reads += 1;
            let value = v.get("response").and_then(|r| r.get("result")).and_then(|r| r.get("value")).and_then(|x| x.as_u64());
            // live (2026-09-22): the read is the hot key's own balance — the floor and the loss
            // stop read it; the first one is the run's starting point
            if !self.cfg.shadow {
                if let Some(n) = self.live.reads_pending.get_mut("getBalance") {
                    *n = n.saturating_sub(1);
                }
                // C2 (review 2026-10-03): a reply without `result.value` is a FAILED read — counted,
                // and the last good balance stands.  Booked as 0 lamports, it made the floor and
                // the loss stop refuse every buy until the next good read (the start-up read is
                // checked by `main`, so this was the 60 s sweep's and the 214 re-read's)
                let Some(lamports) = value else {
                    self.counters.live.reads_failed += 1;
                    return;
                };
                self.hot_lamports = Some(lamports);
                if self.hot_lamports_start.is_none() {
                    self.hot_lamports_start = Some(lamports);
                    // review batch 8b: what is already out of this balance belongs to the start
                    self.hot_start_principal = self.principal_out();
                    let _ = self.metrics.push(MetricsEvent::Alarm { level: 0, code: "hot_balance".into(), text: format!("hot key holds {:.4} SOL at start", lamports as f64 / 1e9), position: None });
                }
                return;
            }
            let lamports = value.unwrap_or(0);
            if lamports > 0 {
                self.shadow_key_funded = true;
                let _ = self.metrics.push(MetricsEvent::Alarm {
                    level: 4,
                    code: "shadow_key_funded".into(),
                    text: format!("the throw-away key holds {lamports} lamports — NEVER FUND it; the run continues"),
                    position: None,
                });
            }
            return;
        }
        if method != "getAccountInfo" {
            return;
        }
        let who = v.get("params").and_then(|p| p.get(0)).and_then(|p| p.as_str()).unwrap_or("");
        // the recorded `response` is the WHOLE JSON-RPC reply (`streams/rpc.rs` `record`), so the
        // account sits at `result.value.data[0]`; a bare `value` is accepted too
        let resp = v.get("response");
        let value = resp.and_then(|r| r.get("result")).and_then(|r| r.get("value")).or_else(|| resp.and_then(|r| r.get("value")));
        let data = value.and_then(|r| r.get("data")).and_then(|d| d.get(0)).and_then(|d| d.as_str()).unwrap_or("");
        use base64::Engine as _;
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) else { return };
        self.counters.chain_reads += 1;
        // SPEC §10.11: the sync test seeds these three verbatim, so the bytes are kept as read
        // (a few hundred of them; never a per-trigger read, §4.4)
        let lamports = value.and_then(|v| v.get("lamports")).and_then(|x| x.as_u64()).unwrap_or(0);
        let owner = value.and_then(|v| v.get("owner")).and_then(|x| x.as_str()).unwrap_or("").to_string();
        if who == wire::PUMP_GLOBAL.to_string() {
            if let Ok(g) = Global::decode(&bytes) {
                self.global = Some(g);
            }
            self.raw_accounts.insert(who.to_string(), (owner, lamports, bytes.clone()));
        } else if who == SYSVAR_RENT.to_string() {
            self.rent = Rent::decode(&bytes).or(self.rent);
            self.raw_accounts.insert(who.to_string(), (owner, lamports, bytes.clone()));
        } else if who == wire::PUMP_FEE_CONFIG.to_string() {
            if let Ok(f) = FeeConfig::decode(&bytes) {
                self.fee_config = Some(f);
            }
            self.raw_accounts.insert(who.to_string(), (owner, lamports, bytes.clone()));
        }
    }

    /// Live mode: the pool of real nonce accounts from the start-up `getMultipleAccounts` reply
    /// (`result.value[i]` in the keys' order).  An account that is not an initialised nonce is
    /// left out and alarmed; a pool below two — or below the positions the cap allows (review
    /// batch 8b) — is fatal for the run (`config::live_rules`) and `nonces_ready()` says so.
    pub fn install_live_nonces(&mut self, keys: &[Pubkey], response: &serde_json::Value) {
        use base64::Engine as _;
        let values = response.get("result").and_then(|r| r.get("value")).or_else(|| response.get("value")).and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let mut pool = Vec::new();
        for (k, v) in keys.iter().zip(values.iter()) {
            let data = v.get("data").and_then(|d| d.get(0)).and_then(|d| d.as_str()).and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok());
            match data.as_deref().and_then(crate::landing::nonce_value_from_account) {
                Some(value) => {
                    let authority = data.as_deref().and_then(crate::landing::nonce_authority_from_account);
                    if authority != Some(self.hot.pubkey()) {
                        let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "nonce_authority".into(), text: format!("{k}: authority is not the hot key — left out of the pool"), position: None });
                        continue;
                    }
                    pool.push((*k, value));
                }
                None => {
                    let _ = self.metrics.push(MetricsEvent::Alarm { level: 4, code: "nonce_state".into(), text: format!("{k}: not an initialised nonce account — left out of the pool"), position: None });
                }
            }
        }
        self.counters.chain_reads += 1;
        self.landing.nonces = NoncePool::live(pool, self.cfg.run_id);
    }

    // ---- the leader → region map and the slot-leader window (step 3A part 3, 2026-09-30)

    /// A `Control::LeaderRegions` record (the map file, pushed by `main` at start and on change):
    /// installs the map and re-joins it with the current window — on the clock of the last
    /// window (`leader_clock_unix_ns`), which is where its age is judged (review E-09).
    pub fn on_leader_regions(&mut self, generated_at: &str, regions: &[(String, String)]) {
        let map = crate::leader_map::LeaderMap::from_pairs(generated_at, regions);
        if map.skipped > 0 {
            let _ = self.metrics.push(MetricsEvent::Alarm { level: 1, code: "leader_map".into(), text: format!("leader map {generated_at}: {} entries skipped (not a pubkey or not a region)", map.skipped), position: None });
        }
        self.leader_map = Some(Arc::new(map));
        self.counters.leader_map_updates += 1;
        self.leader_map_joined_unix_ns = 0;
        self.leader_map_stale_alarmed = false;
        self.rebuild_slot_regions();
    }

    /// A `getSlotLeaders` reply (kind-5, live or replayed) received at `unix_ns` on the record
    /// clock: the new window, joined with the map.  The stamp is also the clock the map's age is
    /// read on — a reply every `landing.slot_leaders_refresh_s`, in a run and in its replay alike.
    pub fn on_slot_leaders(&mut self, params: &serde_json::Value, response: &serde_json::Value, unix_ns: u64) {
        self.counters.chain_reads += 1;
        if let Some(n) = self.live.reads_pending.get_mut("getSlotLeaders") {
            *n = n.saturating_sub(1);
        }
        self.leader_clock_unix_ns = self.leader_clock_unix_ns.max(unix_ns);
        match crate::leader_map::SlotLeaders::from_rpc(params, response) {
            Some(w) => {
                self.slot_leaders = Some(w);
                self.counters.slot_leaders_updates += 1;
                self.rebuild_slot_regions();
            }
            // a failed read is no window: the last one stands until it runs out
            None => self.counters.live.reads_failed += 1,
        }
    }

    /// The slot → region join of the window and the map in hand.  Review E-09 (2026-10-03): the
    /// map's `generated_at` was parsed and never compared with now, so a map whose daily builder
    /// had stopped (`hft-leader-regions.service`) chose the leader copy's region for ever.  A map
    /// older than `leader_map::LEADER_MAP_MAX_AGE_S` (48 h) on the window's own record clock is
    /// treated as ABSENT: no slot has a region, so every leader copy falls back to its path's own
    /// relay exactly as for a leader the map does not place (`burst::burst_targets`, counted
    /// `leader_region_fallback`).  Each window left unjoined is counted (`leader_map_stale`) and
    /// one level-3 alarm is raised per map.  A map whose stamp does not parse ages from the first
    /// window it was joined with (the follow list's rule for a list without a stamp, review G1).
    fn rebuild_slot_regions(&mut self) {
        let (Some(map), Some(w)) = (self.leader_map.as_ref(), self.slot_leaders.as_ref()) else { return };
        let now = self.leader_clock_unix_ns;
        if self.leader_map_joined_unix_ns == 0 {
            self.leader_map_joined_unix_ns = now;
        }
        let age_s = map.age_s(now).unwrap_or_else(|| now.saturating_sub(self.leader_map_joined_unix_ns) / 1_000_000_000);
        if age_s <= crate::leader_map::LEADER_MAP_MAX_AGE_S {
            self.slot_regions = crate::leader_map::SlotRegions::build(w, map);
            return;
        }
        self.slot_regions = crate::leader_map::SlotRegions::default();
        self.counters.leader_map_stale += 1;
        if !self.leader_map_stale_alarmed {
            self.leader_map_stale_alarmed = true;
            let text = format!(
                "the leader map (generated {}) is {} h old, past {} h: treated as absent — every leader-region copy falls back to its path's own relay until bot/scripts/ops/leader_regions.py rewrites it (hft-leader-regions.service)",
                if map.generated_at.is_empty() { "at an unknown time" } else { map.generated_at.as_str() },
                age_s / 3_600,
                crate::leader_map::LEADER_MAP_MAX_AGE_S / 3_600
            );
            let _ = self.metrics.push(MetricsEvent::Alarm { level: 3, code: "leader_map_stale".into(), text, position: None });
        }
    }

    /// The Sender region of the leader of `trigger_slot + leader_slot_offset`, when the map and
    /// the window place it — the hot path's one read (`burst::burst_targets` falls back otherwise).
    pub fn leader_region_for(&self, trigger_slot: u64) -> Option<crate::leader_map::Region> {
        self.slot_regions.region_for(trigger_slot.saturating_add(self.cfg.leader_slot_offset))
    }

    /// Asks `getSlotLeaders` for the next `slot_leaders_limit` slots every
    /// `slot_leaders_refresh_s` of record time — only when a burst path follows the leader and
    /// a chain reader is installed (`main` spawns one for a burst run, shadow included: 1
    /// credit a call).  Never on the hot path: `ingest::maybe_status` calls it on the ops tick.
    pub fn maybe_ask_slot_leaders(&mut self, unix_ns: u64, now_slot: u64) {
        let follows_leader = self.cfg.burst.as_ref().map(|b| b.has_leader_path()).unwrap_or(false);
        if !follows_leader || self.chain_reads.is_none() || now_slot == 0 || unix_ns < self.next_slot_leaders_ask_unix_ns {
            return;
        }
        self.next_slot_leaders_ask_unix_ns = unix_ns.saturating_add(self.cfg.slot_leaders_refresh_s.max(1) * 1_000_000_000);
        self.ask_chain(crate::streams::rpc::RpcMethod::GetSlotLeaders { start_slot: now_slot, limit: self.cfg.slot_leaders_limit.clamp(1, 5_000) });
    }

    /// Step 3B: asks `getPriorityFeeEstimate` every `fee_estimate_poll_ms` of record time while
    /// the engine's rule is on with the estimate source and a chain reader is installed
    /// (`main` spawns one for such a run, shadow included: 1 credit a call).  Never on the hot
    /// path: `ingest::maybe_status` calls it on the ops tick, like the slot leaders.
    pub fn maybe_ask_fee_estimate(&mut self, unix_ns: u64) {
        let Some(rule) = self.engine.landing.priority_fee_rule.as_ref() else { return };
        if !rule.polls_estimate() || self.chain_reads.is_none() || unix_ns < self.next_fee_estimate_ask_unix_ns {
            return;
        }
        self.next_fee_estimate_ask_unix_ns = unix_ns.saturating_add(self.cfg.fee_estimate_poll_ms.max(1) * 1_000_000);
        let method = crate::streams::rpc::RpcMethod::GetPriorityFeeEstimate { account_keys: rule.estimate_accounts.clone(), lookback_slots: rule.estimate_lookback_slots.clamp(1, 150) };
        self.ask_chain(method);
    }

    /// A `getPriorityFeeEstimate` reply (kind-5, live or replayed) at the rule's level.
    pub fn on_fee_estimate(&mut self, response: &serde_json::Value, unix_ns: u64) {
        self.counters.chain_reads += 1;
        if let Some(n) = self.live.reads_pending.get_mut("getPriorityFeeEstimate") {
            *n = n.saturating_sub(1);
        }
        let level = self.engine.landing.priority_fee_rule.as_ref().map(|r| r.estimate_level.as_str()).unwrap_or("high");
        match crate::fee_rule::FeeEstimate::from_rpc(response, level, unix_ns) {
            Some(e) => {
                self.fee_estimate = Some(e);
                self.counters.fee_estimate_updates += 1;
            }
            None => self.counters.live.reads_failed += 1,
        }
    }

    /// Live: what one buy costs beyond its size, at the engine's tip and priority — with the
    /// burst, the costliest single path (one nonce, one landing: the max over paths, never the
    /// sum) — plus the seeded token account's rent (refunded at close), the volume-accumulator
    /// PDA (once) and the operator's reserve (`risk.min_balance_reserve_sol`, default 0.005 SOL).
    pub fn fixed_cost_lamports(&self) -> u64 {
        self.buy_cost_lamports() + self.reserve_lamports()
    }

    /// The operator's reserve (`risk.min_balance_reserve_sol`; 0 = the default 0.005 SOL): what
    /// must stay on the hot key after everything that is out — counted ONCE, never per buy.
    pub fn reserve_lamports(&self) -> u64 {
        if self.cfg.config_risk.min_balance_reserve_sol > 0.0 {
            (self.cfg.config_risk.min_balance_reserve_sol * 1e9) as u64
        } else {
            5_000_000
        }
    }

    /// Live: what ONE buy takes from the hot key beyond its size — `fixed_cost_lamports` without
    /// the reserve.  Review batch 8b (2026-10-04): the term each BUY in flight commits, beside its
    /// size, off the balance the next buy is sized and vetoed against (`risk_snapshot`).
    pub fn buy_cost_lamports(&self) -> u64 {
        let l = &self.engine.landing;
        // step 3B: with the fee rule on, a buy may bid up to the rule's cap — the reserve
        // check counts that, not the rung
        let rung = match l.priority_fee_rule.as_ref() {
            Some(r) if r.enabled => r.cap_lamports_buy.max(l.priority_fee.0),
            _ => l.priority_fee.0,
        };
        let bid = match self.cfg.burst.as_ref() {
            Some(b) if rung == l.priority_fee.0 => b.max_bid(),
            Some(b) => b.max_bid_at(rung),
            None => l.tips.buy + rung,
        };
        bid + LAMPORTS_PER_SIGNATURE + SEEDED_RENT_LAMPORTS + 1_400_000
    }

    /// Review C5 / A6 / HI-5 (2026-10-03): `risk.credits_per_day` compared a constant 0 and never
    /// acted.  The run's own credit meter — the one the status line and the lifetime
    /// `streams.credit_budget` read, `meter.json` carried across restarts — now feeds it: read here
    /// at `unix_ns` (the run's start) and at every checkpoint (`refresh_credits`,
    /// `ops.book_checkpoint_interval_s`).  The decision reads the cached total, never the meter's
    /// lock; a 24-hour cap read a checkpoint late overruns by seconds of spend.  The meter counts
    /// wall-clock spend, not the record, so it cannot be replay-deterministic: a replay installs
    /// none and keeps 0 — a shadow row the cap marked `credits_per_day` replays without it.
    pub fn set_credit_meter(&mut self, meter: Arc<crate::streams::rpc::CreditMeter>, unix_ns: u64) {
        self.credits_24h = meter.last_24h(unix_ns).1;
        self.credit_meter = Some(meter);
    }

    /// The meter's last-24-hour total, read again (the checkpoint calls it, off the trigger path).
    fn refresh_credits(&mut self) {
        if let Some(m) = self.credit_meter.as_ref() {
            self.credits_24h = m.last_24h(self.cfg.live_clock.stamp().0).1;
        }
    }

    /// Live: a landed-but-failed copy's fee, for the rolling-hour fifth cap.
    pub fn note_failed_fee(&mut self, unix_ns: u64, lamports: u64) {
        self.failed_fees_hour.push_back((unix_ns, lamports));
    }

    /// Live mode: the pool the start-up read installed covers the run — at least two real nonces
    /// with values from chain, and (review batch 8b, 2026-10-04) one for every position the
    /// effective cap allows: each BUY in flight holds one until the chain rules on it.
    pub fn nonces_ready(&self) -> bool {
        let (installed, needed) = self.live_nonces();
        self.cfg.shadow || installed >= needed
    }

    /// `(installed, needed)`: the real nonce accounts in the pool — an account that is not an
    /// initialised nonce of the hot key was left out by `install_live_nonces` — and how many the
    /// run needs: two, or the effective `max_open_positions` (engine ∧ config) when it is more.
    pub fn live_nonces(&self) -> (usize, usize) {
        let installed = self.landing.nonces.slots.iter().filter(|s| !s.synthetic).count();
        let cap = self.engine.risk.min_with(&self.cfg.config_risk).max_open_positions as usize;
        (installed, cap.max(2))
    }

    /// A gap voids the windows it overlaps (§3.4, §5 item 1): every cached mint is stale, a
    /// decision in the gap's slot is `Skip(Gap)`, **and every position whose window
    /// `[entry_slot, now]` the gap overlaps is voided** — `SlotObs.broken` on the gap slot and on
    /// every slot carried forward until the mint's next backbone event, the position flagged
    /// `censored` and never priced into the run's paper P&L (SPEC.md:194-196; §11's "gap-touched
    /// windows voided on both sides").
    ///
    /// Live (`live` feature, Phase 4) runs §7.4's `GapUnknown` transition here instead: the lead's
    /// and the creator's token balances are re-read and the position either resumes or sells with
    /// `Reason::GapUnknown` (`exit_loop::on_gap`).  In shadow there is nothing to read back and
    /// nothing of ours on chain, so the window is deleted, which is what the study's own tail rule
    /// does (`facts/exits.md:196-200`).
    ///
    /// `through` (review A5, 2026-10-03): the server's head carried by the Gap a LaserStream
    /// resubscription puts ahead of its replay.  Every update since the last slot delivered is
    /// re-delivered with a fresh receive stamp, and on a LaserStream-only run the replayed slot is
    /// the clock's own — so the age gate and the deadline check both passed a trigger tens of
    /// seconds old, and its copies failed the guard's deadline on chain.  Triggers up to the head,
    /// and the slot after it as for any gap, are voided; `None` on every other gap.
    pub fn on_gap(&mut self, slot: u64, through: Option<u64>) {
        self.cache.mark_all_stale();
        // §8.3 / §3.4: the same verdict on the paper arms — the window is voided on both sides
        self.paper.on_gap();
        let last = slot.max(self.last_boundary_slot).max(through.unwrap_or(0));
        self.gap_through_slot = self.gap_through_slot.max(last + 1);
        let open: Vec<u64> = self
            .book
            .positions
            .iter()
            .filter(|p| matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm) && !p.censored)
            .map(|p| p.id)
            .collect();
        for id in open {
            if let Some(b) = self.book.obs.get_mut(&id) {
                b.mark_gap_broken();
            }
            if let Some(p) = self.book.position_mut(id) {
                p.censored = true;
            }
            self.counters.positions_censored += 1;
            let _ = self.metrics.push(MetricsEvent::Alarm {
                level: 3,
                code: "position_censored_by_gap".into(),
                text: format!("gap at slot {slot}: position {id}'s window is voided, never priced (§3.4)"),
                position: Some(id),
            });
        }
    }

    /// The frame's events, applied AFTER the decision (the order is the whole point).
    pub fn apply_events(&mut self, slot: u64, txi: u32, events: &[(u32, PumpEvent)]) {
        for (_, ev) in events {
            self.cache.apply(slot, txi, ev);
            match ev {
                PumpEvent::Trade(t) => {
                    self.book.on_trade(&t.mint, slot, txi, t);
                    self.paper.on_trade(&t.mint, slot, txi, t);
                }
                PumpEvent::Complete(c) => {
                    self.book.mark_complete(&c.mint);
                    self.paper.on_complete(&c.mint, slot);
                }
                PumpEvent::Create(_) => {}
            }
        }
    }

    /// (C) DECISIONS 49(b) — queue a discarded trigger the backbone showed to be a BUY, so the
    /// late-default PAPER arm can be opened when its slot closes.  **Never a live path**: nothing
    /// here builds, signs or sends anything, and no live decision reads `late_pending`.
    #[allow(clippy::too_many_arguments)]
    pub fn queue_late_default(&mut self, mint: &Pubkey, lead: &Pubkey, slot: u64, txi: u32, terminal: &str, _unix_ns: u64, list: &ListSnapshot) {
        // review batch 9: `paper.late_default = false` switches this paper family off
        if !self.cfg.paper.late_default {
            return;
        }
        if self.late_pending.len() >= LATE_PENDING_CAP {
            self.counters.late_default_dropped += 1;
            return;
        }
        // the lane is W: a discarded trigger is a wallet copy on an existing coin; a launch is
        // never "undecodable" in this sense (its `create` is pump's own instruction)
        let entry = list.get_role(lead, crate::list::Role2::Wallet);
        let class = entry.map(|e| e.class.clone()).unwrap_or_default();
        let engine_class = entry.and_then(|e| crate::decide::engine_class_of(Lane::W, &e.class, e.consistent)).map(String::from);
        let class_ix = engine_class.as_deref().and_then(|c| self.engine.row_index(Lane::W, c)).unwrap_or(0);
        self.late_pending.push(LateDefault {
            mint: *mint,
            lead: *lead,
            slot,
            txi,
            terminal: terminal.to_string(),
            class,
            engine_class,
            class_ix,
        });
    }

    /// Opens every queued late-default paper entry whose slot has now CLOSED (called from the slot
    /// boundary).  The fill is the curve's state at the end of the trigger's own slot — the latest
    /// fill decision 49 measured, and the best an undecodable trigger could ever have reached.
    fn open_late_defaults(&mut self, slot: u64) {
        if self.late_pending.is_empty() {
            return;
        }
        let ready: Vec<LateDefault> = self.late_pending.iter().filter(|p| p.slot < slot).cloned().collect();
        self.late_pending.retain(|p| p.slot >= slot);
        for p in ready {
            let Some(curve) = self.cache.get(&p.mint).cloned() else {
                self.counters.late_default_uncached += 1;
                continue;
            };
            let row = self.engine.classes.get(p.class_ix);
            let Some(spec) = row.map(|r| self.engine.exit_spec(r)) else {
                self.counters.late_default_uncached += 1;
                continue;
            };
            if self.paper.open_late_default(
                &p.mint,
                &p.lead,
                p.slot,
                p.txi,
                curve.creator,
                &p.class,
                p.engine_class.as_deref(),
                p.class_ix,
                (curve.vs, curve.vt),
                LATE_DEFAULT_SIZE_LAM,
                &spec,
                &p.terminal,
            ) {
                self.counters.late_default_opened += 1;
            } else {
                self.counters.late_default_uncached += 1;
            }
        }
    }

    /// Live: the principal the hot key's balance has been debited for and that is still out — the
    /// sizes of the live positions that are open or selling, and of a landed BUY whose fill is
    /// still being fetched (`SentBuy::debited`).  Read once, when the run's start balance arrives
    /// (`hot_start_principal`); `risk_snapshot` counts the same two terms in its own pass.
    fn principal_out(&self) -> u64 {
        let positions: u64 = self.book.positions.iter().filter(|p| !p.paper && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm)).map(|p| p.sol_in).sum();
        let landed: u64 = self.live.sent.iter().filter_map(|s| match &s.kind { SentKind::Buy(b) if b.debited => Some(b.size_lamports), _ => None }).sum();
        positions.saturating_add(landed)
    }

    /// The risk state one decision reads (SPEC §5 step 9), for a trigger on `mint`: the effective
    /// caps and the meters as they stand (`on_trigger` prunes the two rolling hours first).
    ///
    /// Review batch 8b (2026-10-04) — what assumed a single open position:
    ///
    /// * **The balance the next buy may use.**  `hot_lamports` moves only when a transaction of
    ///   ours lands (its own frame's delta, `on_own_tx`) or a `getBalance` reply arrives, so every
    ///   BUY of a slot was sized and vetoed against the same lamports.  Each BUY in flight that
    ///   the balance has not been debited for commits its size plus one buy's cost
    ///   (`buy_cost_lamports`) — `in_flight_committed_lamports`, taken off the balance by
    ///   `RiskSnapshot::spendable_lamports`; the reserve stays in the new buy's own
    ///   `fixed_cost_lamports`, held once.
    /// * **The loss stop.**  `realised_loss = start − (balance + open principal + the sizes of the
    ///   BUYs in flight the balance HAS been debited for)`.  It used to add back the size of
    ///   every BUY in flight.  The balance is debited at the landing, in the same call that takes
    ///   a BUY with a fill out of `live.sent` and books its position — so a BUY still in flight
    ///   has left the balance untouched, and adding its size back made the loss read that much
    ///   LOWER (three 0.05 SOL buys: 0.15 SOL low against a 0.25 SOL stop).  The one BUY that is
    ///   listed AND debited is one that landed without a readable TradeEvent of ours and waits
    ///   for its fill (`SentBuy::debited`): its size is added back, as a booked position's is.
    ///   `start` is the first balance read PLUS the principal already out at that moment
    ///   (`hot_start_principal`: positions carried over a restart).
    /// * **One position per coin.**  `mint_positions` = the open and selling positions on `mint`
    ///   plus the BUYs in flight for it, against `risk.max_positions_per_mint`.
    pub(crate) fn risk_snapshot(&self, mint: &Pubkey) -> RiskSnapshot {
        let buy_cost = self.buy_cost_lamports();
        let (mut in_flight_buys, mut on_mint) = (0u32, 0u32);
        let (mut committed, mut debited_principal) = (0u64, 0u64);
        for s in &self.live.sent {
            let SentKind::Buy(b) = &s.kind else { continue };
            in_flight_buys += 1;
            on_mint += u32::from(b.mint == *mint);
            if b.debited {
                debited_principal = debited_principal.saturating_add(b.size_lamports);
            } else {
                committed = committed.saturating_add(b.size_lamports).saturating_add(buy_cost);
            }
        }
        // one pass over the book (it keeps up to `BOOK_HISTORY` closed positions): the positions
        // that hold a slot (`Book::open_positions`), those of them on this coin, and the live
        // principal that is out
        let (mut open_positions, mut open_on_mint, mut open_principal) = (0u32, 0u32, 0u64);
        for p in &self.book.positions {
            if !matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm) {
                continue;
            }
            open_positions += 1;
            open_on_mint += u32::from(p.mint == *mint);
            if !p.paper {
                open_principal = open_principal.saturating_add(p.sol_in);
            }
        }
        let realised_loss_sol = match (self.hot_lamports, self.hot_lamports_start) {
            // the change since the start of (balance + principal out): the principal the balance
            // was debited for is added back on both sides (it comes home at the sell)
            (Some(now), Some(start)) => (start as f64 + self.hot_start_principal as f64 - (now as f64 + open_principal as f64 + debited_principal as f64)) / 1e9,
            _ => 0.0,
        };
        RiskSnapshot {
            effective: Some(self.engine.risk.min_with(&self.cfg.config_risk)),
            open_positions,
            sol_last_hour: self.sol_hour.iter().map(|(_, s)| *s).sum(),
            failed_fees_last_hour: self.failed_fees_hour.iter().map(|(_, l)| *l as f64 / 1e9).sum(),
            credits_24h: self.credits_24h,
            in_flight_buys,
            hot_lamports: if self.cfg.shadow { None } else { self.hot_lamports },
            fixed_cost_lamports: buy_cost + self.reserve_lamports(),
            realised_loss_sol: realised_loss_sol.max(0.0),
            max_loss_sol: self.cfg.config_risk.max_loss_sol,
            in_flight_committed_lamports: committed,
            mint_positions: open_on_mint + on_mint,
            max_positions_per_mint: self.cfg.config_risk.max_positions_per_mint,
        }
    }

    /// One trigger: decide, log, and (on `Act`) build the BUY and open the paper position.
    #[allow(clippy::too_many_arguments)]
    pub fn on_trigger(&mut self, t: &Trigger, list: &ListSnapshot, now_slot: u64, list_age_s: u64, sig: &str) -> Decision {
        // SPEC §5, `program/SPEC.md:605-608`: a launch has no cache entry yet — the lane-C entry
        // is SEEDED from the cached `Global` (`vs`/`vt`/`real_token` = `initial_*`), the creator
        // and token program from `LaunchArgs`, `create_slot` = this slot, and the fee basis
        // points from the live `FeeConfig` tier at the coin's market cap.
        let curve = match self.cache.get(&t.key.mint).cloned() {
            // A cache entry the feed built from a `CreateEvent` ALONE carries NO fee tier
            // (`book.rs:99-101` seeds `fee_bps = creator_fee_bps = 0`; the create does not report
            // one), so a coin whose first ever buyer is a listed wallet — a launch with no dev buy,
            // or one whose dev-buy `TradeEvent` we never saw — would otherwise be PRICED AT ZERO
            // FEES: `min_tokens_out` ~125 bps above what pump delivers, and `R1` mis-projected by
            // the same amount.  The tier is filled here, at the ONE place the state enters the
            // decision, so `decide::project_r1`, the decision row's `r1` and `build_buy`'s price
            // all read the same pair (SPEC §5 item 6 requires they agree; SPEC §6.2: the fee bps
            // are the last `TradeEvent`'s, else the live `FeeConfig` tier — never constants).
            // [bot/facts/holder_rewards.md §4(3), where this was flagged open; DECISIONS 52(e)]
            Some(c) => Some(self.with_fee_tier(c)),
            None => self.seed_lane_c(t),
        };
        let entry = list.get_role(&t.key.lead, if t.key.lane == Lane::C { crate::list::Role2::Creator } else { crate::list::Role2::Wallet });
        let class = entry.map(|e| e.class.clone()).unwrap_or_default();
        let engine_class = entry.and_then(|e| crate::decide::engine_class_of(t.key.lane, &e.class, e.consistent)).map(String::from);
        // review batch 8 (2026-10-04): what the rows say about the lead — its third, the scorer's
        // arrival score, its side wallets — read off the entry here, once; no decision reads it
        let tags = LeadTags::of(entry, self.engine.landing.guard_rule.as_ref().and_then(|r| r.tercile_bounds.as_ref()));
        // the rolling hour of BUY spend (§5 step 9); the failed-copy meter is 0 in shadow by
        // construction — nothing is sent, so no copy can land failed.  The credits of the last
        // 24 h come from the run's meter (review C5: `set_credit_meter`, read at the checkpoint;
        // 0 in a replay), beside the lifetime budget the watchdog enforces (§3.5)
        let hour_ago = t.recv_unix_ns.saturating_sub(3_600_000_000_000);
        while self.sol_hour.front().is_some_and(|(ts, _)| *ts < hour_ago) {
            self.sol_hour.pop_front();
        }
        while self.failed_fees_hour.front().is_some_and(|(ts, _)| *ts < hour_ago) {
            self.failed_fees_hour.pop_front();
        }
        let risk = self.risk_snapshot(&t.key.mint);
        let ctx = DecideCtx {
            engine: &self.engine,
            list,
            curve: curve.as_ref(),
            now_slot,
            kill_state: self.kill.load(Ordering::Relaxed),
            gap: t.key.slot <= self.gap_through_slot,
            list_stale: list_age_s > self.cfg.list_max_age_s,
            risk,
            shadow: self.cfg.shadow,
            nonce_free: self.landing.nonces.free_count() > 0,
        };
        let d = decide(t, &ctx);
        // review batch 10 (`paper.age_out`) — PAPER ONLY, and only on the two age skips: was this
        // lane-W trigger skipped for the coin's age ALONE?  The second evaluation is `decide`'s
        // own gates with the age passed (`decide::age_out`): no allocation, nothing of ours read
        // (no cap, no nonce, no list age, no `mint_held`), no fetch.  `d` is already made; no
        // decision, build or send reads `age_out`
        let age_out = match &d {
            Decision::Skip(SkipReason::AgeUnknown | SkipReason::AgeOutOfRange) if self.cfg.paper.age_out && self.cfg.paper.arm_switches().any() => crate::decide::age_out(t, &ctx),
            _ => None,
        };
        // the reviewers' cross note (2026-10-03): a trigger refused because the open-position cap
        // is full asks how long each holder has kept its slot (`recovery.rs`; nothing is allocated
        // unless it alarms) — a stuck book state used to end trading for the run without a word.
        // Review batch 8b: the same look runs at every live boundary, refusal or not
        if !self.cfg.shadow && matches!(&d, Decision::Skip(SkipReason::RiskCap(crate::engine_json::RiskKey::MaxOpenPositions))) {
            self.note_stuck_holders(now_slot);
        }
        self.seq += 1;
        let mut line = DecisionLine {
            seq: self.seq,
            ev: "decision",
            lane: t.key.lane,
            mint: t.key.mint,
            slot: t.key.slot,
            lead: t.key.lead,
            // the SCORER's spelling of the key (`types::join_txi`), so a frame with no
            // `transactionIndex` still joins in §11 instead of vanishing from every row
            lead_txi: crate::types::join_txi(t.key.lead_txi),
            sig: sig.to_string(),
            first_seen: t.first_seen,
            terminal: t.terminal.label(),
            side: t.side,
            size_lamports: t.size_lamports,
            size_exact: t.size_exact,
            class,
            engine_class,
            decision: d.name(),
            reason: None,
            intent_id: None,
            risk_veto: None,
            age_slots: curve.as_ref().and_then(|c| c.create_slot).map(|cs| t.key.slot.saturating_sub(cs)),
            curve_real_sol: curve.as_ref().map(|c| c.real_sol),
            mayhem: curve.as_ref().map(|c| c.mayhem).or(t.creator_launch.as_ref().map(|l| l.is_mayhem)),
            self_buy: curve.as_ref().map(|c| c.creator == t.key.lead),
            curve_side_lamports: if t.side == Side::Buy { Some(crate::decide::curve_side_amount(t.size_lamports)) } else { None },
            r1: None,
            size_floor_source: None,
            side_sol_lamports: None,
            provisional: None,
            txi_known: t.key.lead_txi != crate::types::TXI_UNKNOWN,
            strangers_sol_lamports: None,
            strangers_admitted: None,
            guard_tercile: None,
            contention_tercile: tags.tercile.map(|x| x.as_str()),
            ev_arrival: tags.ev_arrival,
        };
        self.counters.decisions += 1;
        match &d {
            Decision::Skip(r) => {
                self.counters.skipped += 1;
                let name = r.name();
                *self.counters.by_reason.entry(name.clone()).or_insert(0) += 1;
                if let SkipReason::RiskCap(k) = r {
                    line.risk_veto = Some(k.name().to_string());
                }
                line.reason = Some(name);
                self.emit_decision(&line);
                // review batch 10: the paper copy of a trigger skipped only for the coin's age —
                // what `open_trigger` gets on an acted decision, in one non-blocking push to the
                // paper thread; a full queue drops it and counts, it never waits
                if let Some(a) = age_out {
                    let tag = crate::paper::AgeOutTag { age_slots: a.age_slots, skip: a.skip };
                    if self.paper.open_age_out(t, a.creator, &line.class, line.engine_class.as_deref(), a.class_ix, a.projected, &a.exit, tag) {
                        self.counters.paper_age_out_opened += 1;
                    } else {
                        self.counters.paper_age_out_dropped += 1;
                    }
                }
            }
            Decision::Discard { terminal, why } => {
                let name = format!("discard:{terminal}");
                *self.counters.by_reason.entry(name).or_insert(0) += 1;
                line.reason = Some(format!("{why:?}"));
                self.emit_decision(&line);
            }
            Decision::Act(plan) => {
                self.counters.acted += 1;
                *self.counters.by_reason.entry("act".into()).or_insert(0) += 1;
                line.r1 = Some(plan.projected);
                line.size_floor_source = Some(plan.size_floor_source.clone());
                line.provisional = Some(plan.keys.provisional);
                if let Some(k) = plan.risk_veto {
                    line.risk_veto = Some(k.name().to_string());
                    *self.counters.risk_vetoes.entry(k.name().to_string()).or_insert(0) += 1;
                }
                // the curve entry exists: `decide` refused without one
                let curve = curve.expect("Act implies a cached curve");
                // step 3E: the reference the floor is set on — nothing under `tight` (today);
                // under `per_lead` the engine's rule on this lead's hints (the entry `decide`
                // matched by role, the registry's side volume).  An engine without the block
                // prices as tight (main refuses that pairing at start).
                let reference = match (self.cfg.guard_mode, self.engine.landing.guard_rule.as_ref()) {
                    (crate::guard_rule::GuardMode::PerLead, Some(rule)) => {
                        let want_role = if t.key.lane == Lane::C { crate::list::Role2::Creator } else { crate::list::Role2::Wallet };
                        let entry = list.get_role(&t.key.lead, want_role);
                        rule.reference(&crate::guard_rule::LeadHints {
                            side_sol_registry: list.side_sol_lamports.get(&t.key.lead).copied(),
                            contention_tercile: entry.and_then(|e| e.contention_tercile),
                            contention_share: entry.and_then(|e| e.contention_share),
                            expected_g_sol_lamports: entry.and_then(|e| e.expected_g_sol_lamports),
                        })
                    }
                    _ => crate::guard_rule::GuardReference::TIGHT,
                };
                let side_sol = reference.side_sol_lamports;
                // one third for the fee rule's premium, the guard rule and the rows
                debug_assert_eq!(plan.contention, tags.tercile);
                let intent_id = self.build_buy(t, &curve, plan, now_slot, reference, tags);
                // §8.3: the paper arms open on the SAME fill the live paper book takes (`R1`,
                // position 0) and on the same slot, one position per paper size.  They open on the
                // DECISION, not on the build: a refused build (no `Global` yet, a seed clash) is a
                // landing question, and the arms must sample the population the study measured
                // (§5: "keys missing → no live BUY, the paper position opens").  Since step 3D the
                // message goes AFTER the send (it reads only the trigger, the curve and the plan,
                // so the position is the same) and onto the paper thread's queue.
                // (review batch 9: nothing is pushed when both arm families are switched off)
                if self.cfg.paper.arm_switches().any() {
                    self.paper.open_trigger(t, curve.creator, &line.class, line.engine_class.as_deref(), plan.class_ix, plan.projected, &plan.exit);
                }
                line.side_sol_lamports = Some(side_sol);
                if self.cfg.guard_mode == crate::guard_rule::GuardMode::PerLead {
                    line.strangers_sol_lamports = Some(reference.strangers_sol_lamports);
                    line.strangers_admitted = Some(reference.strangers_admitted);
                    line.guard_tercile = Some(reference.tercile.map(|x| x.as_str()).unwrap_or("unknown").to_string());
                }
                line.intent_id = intent_id;
                self.emit_decision(&line);
            }
        }
        let _ = self.metrics.push(MetricsEvent::Trigger {
            lane: format!("{:?}", t.key.lane),
            mint: t.key.mint.to_string(),
            slot: t.key.slot,
            lead: t.key.lead.to_string(),
            lead_txi: t.key.lead_txi,
            first_seen: t.first_seen,
            recv_unix_ns: t.recv_unix_ns,
            terminal: t.terminal.label(),
            side: format!("{:?}", t.side),
            size_lamports: t.size_lamports,
            class: line.class.clone(),
            decision: line.decision.clone(),
            intent_id: line.intent_id,
            risk_veto: line.risk_veto.clone(),
        });
        d
    }


    /// One decision row: serialised here (a `String`, microseconds), written by the writer
    /// thread (step 3D; `facts/runtime_and_safety.md:81`: no file write on the decision thread).
    fn emit_decision(&mut self, line: &DecisionLine) {
        if let Ok(s) = serde_json::to_string(line) {
            self.writer.log(LogId::Decisions, s);
        }
    }

    fn emit_intent(&mut self, line: &IntentLine) {
        if let Ok(s) = serde_json::to_string(line) {
            self.writer.log(LogId::Intents, s);
        }
    }

    fn note_refusal(&mut self, what: &str) {
        *self.counters.build_refusals.entry(what.to_string()).or_insert(0) += 1;
    }

    /// The orphan sweep (SPEC §7.5, `program/SPEC.md:886-900`): at start-up and every
    /// `ops.orphan_sweep_interval_s`, `getTokenAccountsByOwner(hot, {programId})` for BOTH token
    /// programs lists every token account the hot key owns; an account unknown to the book with a
    /// balance is booked retroactively and exited with the FALLBACK, an empty one is SWEPT, and
    /// every book position's seeded account must exist.
    ///
    /// **In shadow nothing is sent**: the two calls that WOULD be made are returned as kind-5
    /// records with `shadow_simulated: true` (the same rule as §7.3's close-out), and the sweep
    /// checks the paper book instead.  The shadow key owns nothing, so anything found would be an
    /// alarm-4 event exactly like a funded shadow key (§6.5).
    pub fn orphan_sweep(&mut self, unix_ns: u64, mono_ns: u64) -> Vec<crate::frame::Record> {
        use solana_signer::Signer;
        let hot = self.hot.pubkey();
        let mut out = Vec::with_capacity(2);
        for program in [wire::TOKEN, wire::TOKEN22] {
            let pair = serde_json::json!({
                "method": "getTokenAccountsByOwner",
                "params": [hot.to_string(), {"programId": program.to_string()}, {"encoding": "base64", "commitment": "processed"}],
                "response": serde_json::Value::Null,
                "latency_ms": 0,
                "shadow_simulated": true,
            });
            out.push(crate::frame::Record::new(crate::frame::kind::RPC, unix_ns, mono_ns, 0, serde_json::to_vec(&pair).unwrap_or_default()));
        }
        // the reverse check runs on the paper book: every open position must still have its
        // accumulator and its seeded address
        let missing = self
            .book
            .positions
            .iter()
            .filter(|p| matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm))
            .filter(|p| p.seeded == Pubkey::default())
            .count();
        if missing > 0 {
            let _ = self.metrics.push(MetricsEvent::Alarm {
                level: 4,
                code: "orphan_sweep".into(),
                text: format!("{missing} open positions have no seeded account"),
                position: None,
            });
        }
        self.counters.orphan_sweeps += 1;
        out
    }

    /// How many finished positions / intents `book.json` keeps [design]: the working state is
    /// what a restart must reconcile, and the EVIDENCE is `decisions_*.jsonl` /
    /// `intents_*.jsonl`, which are never pruned.  Without a bound a 24-hour run's book grows
    /// without limit.
    pub const BOOK_HISTORY: usize = 2_000;

    /// Flushes the logs and writes the book; called on shutdown and on every checkpoint.  The
    /// journal is truncated AFTER the snapshot in the writer's FIFO (`runtime/journal.rs`).
    pub fn checkpoint(&mut self) {
        // review C5: the daily credit cap's figure, on the checkpoint's cadence
        self.refresh_credits();
        self.writer.flush();
        // prune finished positions and intents beyond the history bound, oldest first
        let closed: Vec<u64> = self.book.positions.iter().filter(|p| matches!(p.state, PosState::Closed { .. })).map(|p| p.id).collect();
        if closed.len() > Self::BOOK_HISTORY {
            let drop_to = closed[closed.len() - Self::BOOK_HISTORY];
            self.book.positions.retain(|p| !matches!(p.state, PosState::Closed { .. }) || p.id >= drop_to);
            self.counters.book_pruned += 1;
        }
        if self.book.intents.len() > Self::BOOK_HISTORY {
            let cut = self.book.intents.len() - Self::BOOK_HISTORY;
            self.book.intents.drain(..cut);
            self.counters.book_pruned += 1;
        }
        self.counters.curve_cache_len = self.cache.len() as u64;
        self.counters.curve_cache_evictions = self.cache.evictions;
        self.counters.positions_paused = self.book.positions.iter().filter(|p| matches!(p.state, PosState::Paused { .. })).count() as u64;
        // FIFO: the snapshot lands first, so every journaled intent is on the disk twice before
        // it is on the disk once — and the truncation is queued ONLY when the snapshot was
        // queued (serialised and accepted by the writer); the writer itself skips it when that
        // write fails on the disk (`writer.rs` `snapshot_ok`).  Either way the journal keeps
        // its lines until a snapshot holds them (2026-09-30 review, SPEC §7.6).
        if self.queue_book_write() {
            self.writer.truncate_journal();
        } else {
            self.counters.journal_truncate_not_queued += 1;
        }
        self.counters.paper_dropped = self.paper.dropped();
    }

    /// Serialises the book and the nonces here (memory, microseconds) and hands the BYTES to the
    /// writer thread, which does the temp-file + `fsync` + rename (§7.6; the two fsyncs must not
    /// run on the decision thread, `facts/runtime_and_safety.md:81-83`).  A failed write is
    /// counted and alarmed, never discarded.  Returns whether `book.json` was queued — the
    /// checkpoint truncates the journal only then.
    pub fn queue_book_write(&mut self) -> bool {
        self.counters.book_snapshots += 1;
        let book_queued = match serde_json::to_vec_pretty(&self.book.to_file()) {
            Ok(b) => self.writer.file(self.cfg.out_dir.join("book.json"), b),
            Err(e) => {
                self.note_write_failure(&format!("serialise book.json: {e}"));
                false
            }
        };
        match serde_json::to_vec_pretty(&crate::book::NonceFile { slots: self.landing.nonces.slots.clone() }) {
            Ok(b) => {
                self.writer.file(self.cfg.out_dir.join("nonces.json"), b);
            }
            Err(e) => self.note_write_failure(&format!("serialise nonces.json: {e}")),
        }
        self.sync_writer_failures();
        book_queued
    }

    /// The writer thread's own failures (full disk, read-only `out_dir`, a closed queue) and
    /// its two queue counters, folded into the counters; a new failure is alarmed.
    fn sync_writer_failures(&mut self) {
        let failed = self.writer.errors.count();
        if failed > self.counters.checkpoint_failures {
            self.counters.checkpoint_failures = failed;
            let text = self.writer.errors.last_message();
            self.note_write_failure(&text);
        }
        self.counters.log_lines_dropped = self.writer.errors.log_dropped();
        self.counters.writer_waits = self.writer.errors.waits();
        self.counters.journal_truncate_skipped = self.writer.errors.truncate_skipped();
    }

    fn note_write_failure(&mut self, what: &str) {
        let _ = self.metrics.push(MetricsEvent::Alarm {
            level: 4,
            code: "checkpoint_failed".into(),
            text: format!("the book could not be written: {what}"),
            position: None,
        });
    }

    /// Shutdown: the last checkpoint, then the writer thread is drained and joined so every byte
    /// is on the disk before the run writes its counters and its summary.
    pub fn finish_writes(&mut self) {
        // §8.4: every paper position still open is finalised on what it observed (its arms are
        // censored) and written before the run's counters are — the paper thread drains its
        // queue, finalises and hands the book back
        if let Some(book) = self.paper.finish() {
            self.counters.paper_positions = book.written;
            self.counters.paper_broken = book.broken;
            self.counters.paper_censored = book.censored;
            self.counters.paper_unpriced_arms = book.unpriced;
        }
        self.counters.paper_dropped = self.paper.dropped();
        self.checkpoint();
        self.writer.finish();
        self.counters.checkpoint_failures = self.writer.errors.count();
        self.counters.log_lines_dropped = self.writer.errors.log_dropped();
        self.counters.writer_waits = self.writer.errors.waits();
        self.counters.journal_truncate_skipped = self.writer.errors.truncate_skipped();
    }
}

/// The associated token account of `(owner, mint)` — the guard's fallback when the trigger's own
/// instruction did not name one (§4.3, `AtaSource::Derived`).
pub fn ata(owner: &Pubkey, mint: &Pubkey, token_program: &Pubkey) -> Pubkey {
    wire::ata(owner, token_program, mint)
}

/// Shadow's deterministic stand-in for a recent blockhash [design]: nothing is sent, and a
/// replay must reproduce the same signed bytes, so the value is `sha256("shadow-blockhash" ‖
/// run_id ‖ slot ‖ intent_id)` rather than a live hash.
pub fn shadow_blockhash(run_id: u64, slot: u64, intent_id: u64) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"shadow-blockhash");
    h.update(run_id.to_le_bytes());
    h.update(slot.to_le_bytes());
    h.update(intent_id.to_le_bytes());
    h.finalize().into()
}

fn hex32(b: &[u8; 32]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The reserves a sale of ours faces, from the MARKET's observed reserves (SPEC §8.3, SPEC.md:550;
/// `scorer/src/curve.rs:1644-1653`): `vs_live = vs_end_k + s_net − out_gross`,
/// `vt_live = k_prod / vs_live` with `k_prod = vs_end_k · vt_end_k`.
///
/// In shadow nothing of ours is on chain, so the `TradeEvent`s carry reserves that do NOT contain
/// our fill (`facts/exits.md:196`); this puts it back.  At k = 0 with no trade yet the observation
/// is `R1` and the transform reconstructs `R2` — which is what `templates::price_sell`'s
/// "reserves = last processed else `R2`" asks for.
pub fn live_reserves(vs_end: u128, vt_end: u128, s_net: u64, out_gross: u64) -> (u128, u128) {
    let k_prod = vs_end.saturating_mul(vt_end);
    let vs = vs_end.saturating_add(s_net as u128).saturating_sub(out_gross as u128);
    (vs, k_prod.checked_div(vs).unwrap_or(0))
}

fn reason_name(r: Reason) -> &'static str {
    match r {
        Reason::Scheduled => "scheduled",
        Reason::Deferred => "deferred",
        Reason::LeadSell => "lead_sell",
        Reason::CreatorSell => "creator_sell",
        Reason::Timeout => "timeout",
        Reason::FlowStop => "flow_stop",
        Reason::Complete => "complete",
        Reason::Censored => "censored",
        Reason::GapUnknown => "gap_unknown",
    }
}

/// The two chain reads the BUY builder needs, as the `RpcMethod`s shadow may make (SPEC §0).
pub fn startup_reads(shadow_pubkey: Pubkey) -> [crate::streams::rpc::RpcMethod; 4] {
    [
        crate::streams::rpc::RpcMethod::GetAccountInfo { pubkey: wire::PUMP_GLOBAL },
        crate::streams::rpc::RpcMethod::GetAccountInfo { pubkey: SYSVAR_RENT },
        crate::streams::rpc::RpcMethod::GetAccountInfo { pubkey: wire::PUMP_FEE_CONFIG },
        // SPEC §6.5 / §9.6: the ONLY chain call shadow makes on its own key, and it must be 0
        crate::streams::rpc::RpcMethod::GetBalance { pubkey: shadow_pubkey },
    ]
}

/// `Tips` from the engine, for callers that build a runtime without one.
pub fn zero_tips() -> Tips {
    Tips { buy: 0, sell: 0, jito_sell: 0 }
}

/// A `SlotObs` vector's last entry, or `None` — used by the status line.
pub fn last_obs(v: &[SlotObs]) -> Option<&SlotObs> {
    v.last()
}

mod boundary;
mod build;
mod fees;
/// the intent journal (step 3D, 2026-09-30)
pub mod journal;
mod lines;
/// the send path's two histograms' buckets (review B2, 2026-10-03)
mod timing;

pub use lines::{AccountAtSlot, CopyLine, DecisionLine, IntentLine, LeadTags};
pub mod live;
/// recovery reads and the stuck-cap alarm (review F, 2026-10-03)
pub mod recovery;
/// the verdicts on our landed-and-failed copies, read through `classify.rs` (review D, 2026-10-03)
mod verdicts;
pub use live::{Fill, LiveCounters, LiveState, SentBuy, SentIntent, SentKind};

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
