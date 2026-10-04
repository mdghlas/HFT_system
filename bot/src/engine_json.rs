//! `FINAL_MATH_ENGINE.json` → `EngineConfig` (bot/SPEC.md §5.7, §8.1; `bot/facts/list_and_engine.md`
//! §5).  Directive (3): **every rule that moves money comes from this file**, never from a constant
//! typed here.  The file is opened READ-ONLY and lives under `research/` — nothing in this module
//! writes.
//!
//! The loader does three things and nothing else:
//!   1. reads the six class rows, the `landing` block and the `risk` block as they are;
//!   2. runs the **complete-key check** of §5.7 — every key that a real-SOL BUY needs, present and
//!      inside its constraint — and names each failure in `keys_missing`.  `keys_missing` empty is
//!      the only state in which a live BUY may be built (`Config::validate` refuses
//!      `shadow = false` otherwise, §9.5); in shadow the same rows are used with **provisional**
//!      substitutes and every record carries `provisional: true` (§5 step 8);
//!   3. refuses, fatally, what cannot be interpreted at all: an unknown `exit.base`, an absent
//!      `risk` block or cap key, a lane that is neither W nor C, an empty `classes[]`.
//!
//! The mapping engine row → `ExitSpecPinned` is SPEC §8.1 and is implemented here because this is
//! the file the mapping's owner names.  Nothing else in the crate reads the JSON.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::landing::Tips;
use crate::types::Lane;

// ------------------------------------------------------------------ provisional values (shadow only)

/// SPEC §5 item 10 / `program/SPEC.md:795`: his 0x1c deadline is the landing slot + 7/8 in 5,278
/// of 5,505 guarded copies.  Substituted in shadow ONLY; a live BUY asserts `!provisional`.
pub const PROV_DEADLINE_OFFSET_SLOTS: u64 = 8;
/// `program/SPEC.md:796`: 1 for lane W (the tracked wallet must hold what it just bought), 0 for
/// lane C (the creator's dev buy is in the same transaction as the launch).
pub const PROV_TRACKED_MIN_W: u64 = 1;
pub const PROV_TRACKED_MIN_C: u64 = 0;
/// The study population's own floor: `--min-trigger-sol` 0.5 SOL (`scorer/src/config.rs:360-365`),
/// on the CURVE-SIDE amount (SPEC §5 item 4).  Recorded as `size_floor_source =
/// "study_population"` on every decision row that used it.
pub const PROV_MIN_TRIGGER_LAMPORTS: u64 = 500_000_000;
/// `RECOMMENDATIONS.md:90-92`, `scorer/src/curve.rs:139` `FLOWX_LEAD_SELL_LAMPORTS` = 0.5 SOL.
pub const PROV_PROTECT_SELL_LAMPORTS: u64 = 500_000_000;
/// SPEC §6.1: the harness's measured CU (105k / 81k / 127k = SPEC_CORE §6 × 1.33).
pub const PROV_CU_LIMIT_BUY: u32 = 105_000;
pub const PROV_CU_LIMIT_SELL: u32 = 81_000;
pub const PROV_CU_LIMIT_AMM_SELL: u32 = 127_000;
/// `program/SPEC.md:940-948`: sends 1 and 2 are `sell_keep`, so the fast phase is at least two.
pub const PROV_SELL_RETRY_MAX_ATTEMPTS: u32 = 2;
/// The slow cadence, `program/SPEC.md:944-948` (its cost bound is quoted at M = 10).
pub const PROV_SELL_RETRY_SLOW_INTERVAL_SLOTS: u64 = 10;

/// The §5.7 key names, in the order `keys_missing` reports them.  The strings are binding: they
/// appear on the status line, in `run_summary.json` and in the §10.3 test.
pub mod key {
    pub const DEADLINE: &str = "landing.deadline_offset_slots";
    pub const BUY_SLIPPAGE: &str = "landing.buy_slippage_bps";
    pub const SELL_SLIPPAGE: &str = "landing.sell_slippage_bps";
    pub const SELL_WIDEN: &str = "landing.sell_slippage_widen_bps";
    pub const SELL_CAP: &str = "landing.sell_slippage_cap_bps";
    pub const RETRY_MAX: &str = "landing.sell_retry_max_attempts";
    pub const RETRY_SLOW: &str = "landing.sell_retry_slow_interval_slots";
    pub const CU_BUY: &str = "landing.cu_limit_buy";
    pub const CU_SELL: &str = "landing.cu_limit_sell";
    pub const CU_AMM_SELL: &str = "landing.cu_limit_amm_sell";
    pub const TRACKED_MIN: &str = "classes[].tracked_min";
    pub const MIN_TRIGGER: &str = "classes[].min_trigger_lamports";
    pub const LEAD_SELL_LAM: &str = "classes[].exit.protect.lead_sell_lamports";
    pub const CREATOR_SELL_LAM: &str = "classes[].exit.protect.creator_sell_lamports";

    /// Every key of SPEC §5.7, in report order.
    pub const ALL: [&str; 14] = [
        DEADLINE,
        BUY_SLIPPAGE,
        SELL_SLIPPAGE,
        SELL_WIDEN,
        SELL_CAP,
        RETRY_MAX,
        RETRY_SLOW,
        CU_BUY,
        CU_SELL,
        CU_AMM_SELL,
        TRACKED_MIN,
        MIN_TRIGGER,
        LEAD_SELL_LAM,
        CREATOR_SELL_LAM,
    ];
}

// ------------------------------------------------------------------ the exit spec (SPEC §2, §8.1)

/// The scheduled part of an exit (SPEC §2).  `Tick(k)` sells everything at the end of slot
/// `entry + k`; `Ladder` sells a percentage of the original position at each named slot (paper
/// arms only — chunked exits are not acting rules, decision 37).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Base {
    Tick(usize),
    /// `(k, pct_of_original)`, ascending by k; the last chunk sells the rest
    Ladder(Vec<(usize, u8)>),
    /// Review batch 9 (2026-10-04) — the target's clock with his one conditional hold, **paper
    /// arms only** (no engine row parses to it): the same `(k, pct_of_original)` chunks as a
    /// `Ladder`, but each chunk's slot is CHAINED from the slot the previous chunk landed in
    /// (the gaps of the nominal schedule), and a chunk that comes due is held — never sold
    /// early — while `defer` holds, then looked at again one tick later
    /// (`research/docs/study_final/results/06_tails_exit_replay/tails_replay.py:33-39, 64-127`,
    /// the function `10_his_rule_on_our_tails/his_rule.py` runs every arm through).  Without a
    /// deferral the chain IS the ladder, so the plain schedules stay `Ladder` values.
    Chain { chunks: Vec<(usize, u8)>, defer: Deferral },
}

/// The target's one conditional element (`P1_price_ge_110_prev_chunk`, `his_rule.py:99`;
/// `tails_replay.py:25, 90-94`): a chunk that comes due is HELD when the market's end-of-slot
/// price is at least `num / den` × the end-of-slot price of the slot his previous chunk landed
/// in (before any chunk has landed: the slot before the first chunk first came due).  Integer
/// reserves, cross-multiplied — `den·vs_k·vt_ref ≥ num·vs_ref·vt_k` — exactly the study's test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deferral {
    /// 11 / 10 = "at least 1.10 ×" (`SKIP_NUM, SKIP_DEN`)
    pub num: u32,
    pub den: u32,
    /// the most deferrals ONE chunk may take (`+cond_cap1` = 1); `None` = for as long as the
    /// condition holds (`+cond`)
    pub cap: Option<u32>,
}

impl Deferral {
    /// `den·vs_k·vt_ref ≥ num·vs_ref·vt_k` on the two slots' end reserves; false when either
    /// slot has no reserves (`tails_replay.py:94`).
    pub fn holds(&self, vs_k: u64, vt_k: u64, vs_ref: u64, vt_ref: u64) -> bool {
        if vs_ref == 0 || vt_ref == 0 || vt_k == 0 {
            return false;
        }
        u128::from(self.den) * u128::from(vs_k) * u128::from(vt_ref) >= u128::from(self.num) * u128::from(vs_ref) * u128::from(vt_k)
    }
}

/// `tails_replay.py:33-39` `_prep`: the gap that chains chunk `i` to the chunk before it (the
/// first chunk's gap is its own slot).
pub fn chain_gap(chunks: &[(usize, u8)], i: usize) -> usize {
    match i {
        0 => chunks.first().map(|c| c.0).unwrap_or(0),
        _ => chunks[i].0.saturating_sub(chunks[i - 1].0),
    }
}

/// `tails_replay.py:33-39` `_prep`: how far a deferral moves chunk `i` — 1 slot for a single
/// chunk, else the gap to the NEXT chunk (the last chunk: the gap behind it), at least 1.
pub fn chain_tick(chunks: &[(usize, u8)], i: usize) -> usize {
    let n = chunks.len();
    if n <= 1 {
        1
    } else if i + 1 < n {
        chain_gap(chunks, i + 1).max(1)
    } else {
        chain_gap(chunks, i).max(1)
    }
}

impl Base {
    /// The engine's `exit.base` string → the base (SPEC §8.1).  `flip` = the end of `s+1`,
    /// `hold5` = the end of `s+5`; anything else is a fatal load error.
    pub fn parse(s: &str) -> Option<Base> {
        match s {
            "flip" => Some(Base::Tick(1)),
            "hold5" => Some(Base::Tick(5)),
            _ => None,
        }
    }

    /// The first slot at which the base itself would sell (the loop's tick).
    pub fn tick(&self) -> usize {
        match self {
            Base::Tick(k) => *k,
            Base::Ladder(cs) | Base::Chain { chunks: cs, .. } => cs.first().map(|(k, _)| *k).unwrap_or(usize::MAX),
        }
    }
}

/// One position's exit rule, pinned at open and never reloaded (SPEC §2, §5 item 10, §8.1).
/// A paper arm is the SAME type with other values (§8.3) — `paper.rs` holds no rule of its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExitSpecPinned {
    pub base: Base,
    /// lamports the lead must sell in one closed slot to interrupt (§8.1)
    pub lead_sell_lam: u64,
    pub creator_sell_lam: u64,
    /// `protect.timeout_slots` (90) — a SELL trigger, never a retry cutoff (§7.4)
    pub timeout_k: usize,
    /// `(cap_slot, stop_ratio)`; `None` on every engine row in Phase 2
    pub overlay_flow: Option<(usize, f64)>,
    /// `price_ratio` of the one-green deferral; `None` on every engine row in Phase 2
    pub overlay_green: Option<f64>,
    /// interrupts on (lead sell, creator sell, complete, timeout)
    pub protect: bool,
}

/// The landing / retry keys of one position, pinned at open (SPEC §2).  A reload that breaks a
/// key stops NEW buys only: an open position keeps the values it opened with.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EngineKeysPinned {
    pub deadline_offset_slots: u64,
    /// `None` = provisional: the BUY floor is the quote exactly (§5 step 8)
    pub buy_slippage_bps: Option<u32>,
    pub sell_slippage_bps: Option<u32>,
    pub sell_slippage_widen_bps: u32,
    pub sell_slippage_cap_bps: u32,
    pub sell_retry_max_attempts: u32,
    pub sell_retry_slow_interval_slots: u64,
    pub cu_limit_buy: u32,
    pub cu_limit_sell: u32,
    pub cu_limit_amm_sell: u32,
    /// see `Landing::max_trigger_age_ms`; pinned per intent like the rest
    pub max_trigger_age_ms: Option<u64>,
    pub tips: Tips,
    /// absolute lamports (buy, sell) — `CuPrice` converts to µlamports/CU (§6.1)
    pub priority_fee: (u64, u64),
    /// step 3B: the v1 envelope's loaded-data limits per token program, when the file carries
    /// them (a v1 buy without one is refused, never defaulted)
    pub loaded_data_limit_buy: Option<LoadedDataLimits>,
    pub loaded_data_limit_sell: Option<LoadedDataLimits>,
    /// true iff ANY §5.7 key was substituted; a real-SOL BUY asserts `!provisional` (§6.3)
    pub provisional: bool,
}

// ------------------------------------------------------------------ the file

/// One `classes[]` row (SPEC §2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassRow {
    pub lane: Lane,
    pub class: String,
    pub group: String,
    pub act: bool,
    pub size_sol: f64,
    pub max_fill_position: u32,
    pub coin_age_slots: (u64, u64),
    pub exit_base: Base,
    pub overlay_enabled: bool,
    pub protect: ProtectRow,
    /// `classes[].tracked_min` — absent today (§5.7)
    pub tracked_min: Option<u64>,
    /// `classes[].min_trigger_lamports` — absent today (§5.7); lane W only
    pub min_trigger_lamports: Option<u64>,
}

impl ClassRow {
    /// `size_sol × 1e9`, the acting size in lamports.
    pub fn size_lamports(&self) -> u64 {
        (self.size_sol * 1e9).round() as u64
    }
}

/// `classes[].exit.protect` (SPEC §8.1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ProtectRow {
    pub lead_sell: bool,
    pub creator_sell: bool,
    pub timeout_slots: usize,
    /// absent today — the threshold behind `lead_sell: true` (§5.7)
    pub lead_sell_lamports: Option<u64>,
    pub creator_sell_lamports: Option<u64>,
}

/// The `landing` block plus the §5.7 keys it is missing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Landing {
    pub relays: Vec<String>,
    pub tips: Tips,
    /// absolute lamports (buy, sell)
    pub priority_fee: (u64, u64),
    pub failed_copy_budget_sol_per_hour: f64,
    pub deadline_offset_slots: Option<u64>,
    pub buy_slippage_bps: Option<u32>,
    pub sell_slippage_bps: Option<u32>,
    pub sell_slippage_widen_bps: Option<u32>,
    pub sell_slippage_cap_bps: Option<u32>,
    pub sell_retry_max_attempts: Option<u32>,
    pub sell_retry_slow_interval_slots: Option<u64>,
    pub cu_limit_buy: Option<u32>,
    pub cu_limit_sell: Option<u32>,
    pub cu_limit_amm_sell: Option<u32>,
    /// DECISIONS 56(a), wired 2026-09-21: the OFF-CHAIN millisecond budget.  A BUY whose trigger is
    /// older than this at send time is refused before it leaves (`build_buy`, live mode only).
    /// `None` = no gate.  Not one of the 14 §5.7 keys: it is set from the shadow run's own
    /// trigger-age histogram (`RuntimeCounters::trigger_age_ms_hist`), never by assertion, and is
    /// the one number to retune when slots shorten to ~200 ms — no rebuild, no redeploy.
    pub max_trigger_age_ms: Option<u64>,
    /// 2026-09-30 (step 3A part 3, `burst.rs`): the buy burst's per-path fee table
    /// (`landing.burst`) — absent in a file without it (today's one-copy-per-relay buy); a
    /// malformed table is a fatal load error, and a run with `landing.burst_buys` and no table
    /// is refused at start (`main`).
    pub burst: Option<crate::burst::BurstTable>,
    /// 2026-09-30 (step 3B): the v1 envelope's `loaded_accounts_data_size_limit` per token
    /// program, for the BUY and the curve SELL (`landing.loaded_data_limit_buy` / `_sell`,
    /// measured by `bot/scripts/analysis/loaded_data_size.py`).  Absent in a file without them;
    /// a run whose config selects the v1 envelope and finds no key is refused at start (`main`)
    /// and the builder refuses the copy (`Refusal::V1LoadedDataLimitUnset`) — never a default.
    pub loaded_data_limit_buy: Option<LoadedDataLimits>,
    pub loaded_data_limit_sell: Option<LoadedDataLimits>,
    /// 2026-09-30 (step 3B): the buy's priority-fee rule (`landing.priority_fee_rule`,
    /// `fee_rule.rs`), OFF in every shipped file; absent = off.  A malformed block is fatal.
    pub priority_fee_rule: Option<crate::fee_rule::FeeRule>,
    /// 2026-09-30 (step 3E): the per-lead guard reference (`landing.guard_rule`,
    /// `guard_rule.rs`) — read only while the config's `landing.guard_rule` is `per_lead`
    /// (`tight` in every shipped config); absent = today's tight guard.  A malformed block is
    /// fatal; a `per_lead` config on a file without the block is refused at start.
    pub guard_rule: Option<crate::guard_rule::GuardRule>,
}

/// `landing.loaded_data_limit_{buy,sell}`: the bytes of account data a v1 transaction may load,
/// per token program of the coin (Token-2022 loads its own programdata, Token does not).  The
/// cost model charges `ceil(limit / 32 KiB) × 8` CU for it, so the number is sized to the
/// measured load plus a stated margin, never left at the 64 MiB default (plan S3 §1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadedDataLimits {
    /// a coin whose mint is owned by `Tokenkeg…`
    pub token: u32,
    /// a coin whose mint is owned by `TokenzQd…`
    pub token22: u32,
}

impl LoadedDataLimits {
    /// The limit for the coin's token program; `None` for any other owner (the builder refuses
    /// such a mint anyway, `token_program_of`).
    pub fn for_program(&self, token_program: &solana_pubkey::Pubkey) -> Option<u32> {
        if *token_program == crate::wire::TOKEN {
            Some(self.token)
        } else if *token_program == crate::wire::TOKEN22 {
            Some(self.token22)
        } else {
            None
        }
    }

    /// `{"token": N, "token22": N, "derivation": "…"}` — both limits present, 1 B..=64 MiB, and a
    /// derivation that names its source (the script's output).
    pub fn parse(v: &Value, key: &str) -> Result<LoadedDataLimits, String> {
        let o = v.as_object().ok_or_else(|| format!("{key} must be an object {{token, token22, derivation}}"))?;
        let get = |name: &str| -> Result<u32, String> {
            let n = o.get(name).and_then(|n| n.as_u64()).ok_or_else(|| format!("{key}.{name} must be a number of bytes"))?;
            if n == 0 || n > 64 * 1024 * 1024 {
                return Err(format!("{key}.{name} must be 1..=67108864 (64 MiB, the legacy default it replaces), got {n}"));
            }
            Ok(n as u32)
        };
        let token = get("token")?;
        let token22 = get("token22")?;
        let derivation = o.get("derivation").and_then(|s| s.as_str()).unwrap_or("").trim();
        if derivation.is_empty() {
            return Err(format!("{key}.derivation is required (the measurement the numbers come from)"));
        }
        Ok(LoadedDataLimits { token, token22 })
    }
}

/// The engine's `risk` block, plus `landing.failed_copy_budget_sol_per_hour` as the fifth cap
/// (SPEC §2).  No serde defaults: an absent block or cap key is a fatal load error.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Risk {
    pub max_open_positions: u32,
    pub max_sol_per_position: f64,
    pub max_sol_per_hour: f64,
    pub failed_copy_fees_sol_per_hour: f64,
    pub credits_per_day: u64,
}

impl Risk {
    /// The effective cap per key = `min(engine, config)`; `0` closes the dimension (SPEC §5
    /// step 9, `runtime_and_safety.md:53-67`).  The config can only tighten.
    pub fn min_with(&self, c: &crate::config::Risk) -> Risk {
        Risk {
            max_open_positions: self.max_open_positions.min(c.max_open_positions),
            max_sol_per_position: self.max_sol_per_position.min(c.max_sol_per_position),
            max_sol_per_hour: self.max_sol_per_hour.min(c.max_sol_per_hour),
            failed_copy_fees_sol_per_hour: self.failed_copy_fees_sol_per_hour.min(c.failed_copy_fees_sol_per_hour),
            credits_per_day: self.credits_per_day.min(c.credits_per_day),
        }
    }
}

/// Which cap vetoed a decision (SPEC §2 `SkipReason::RiskCap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskKey {
    MaxOpenPositions,
    MaxSolPerPosition,
    MaxSolPerHour,
    FailedCopyFees,
    CreditsPerDay,
    /// 2026-09-22 (pre-flight audit): the hot key cannot fund the buy plus its fees and rent
    BalanceFloor,
    /// 2026-09-22: the run has lost more than `risk.max_loss_sol` since it started — new buys
    /// pause for the operator's review (positions still exit)
    LossStop,
}

impl RiskKey {
    pub fn name(self) -> &'static str {
        match self {
            RiskKey::MaxOpenPositions => "max_open_positions",
            RiskKey::MaxSolPerPosition => "max_sol_per_position",
            RiskKey::MaxSolPerHour => "max_sol_per_hour",
            RiskKey::FailedCopyFees => "failed_copy_fees_sol_per_hour",
            RiskKey::CreditsPerDay => "credits_per_day",
            RiskKey::BalanceFloor => "balance_floor",
            RiskKey::LossStop => "loss_stop",
        }
    }
}

/// The loaded engine (SPEC §2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineConfig {
    pub path: PathBuf,
    /// sha256 of the file's bytes — on the recorder header and every run summary
    pub sha256: String,
    pub generated_at: String,
    pub classes: Vec<ClassRow>,
    pub landing: Landing,
    pub risk: Risk,
    /// empty = a live BUY is allowed (§5.7)
    pub keys_missing: Vec<String>,
    /// `session3_exploratory.landing_cost_scenarios.scenarios_sol_per_position` — A / B / C SOL
    /// per position, the paper arms' landing costs (SPEC §8.3, `exits.md:104`).  Paper only:
    /// absent is not an error.
    #[serde(default)]
    pub scenarios: Vec<(String, f64)>,
}

/// A fatal load error (exit 2).  Everything a *shadow* run can survive is `keys_missing`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    Io { path: PathBuf, why: String },
    Parse { path: PathBuf, why: String },
    /// a class row whose `exit.base` is neither `flip` nor `hold5` (§5.7: a fatal load error)
    UnknownExitBase { class: String, base: String },
    /// `risk` absent, or one of its four caps absent (§2: no serde defaults)
    RiskMissing { key: &'static str },
    /// a structural field the loader cannot interpret
    Missing { what: String },
    /// `landing.burst` is present but malformed (`burst::BurstTable::parse`): a money table that
    /// cannot be read is never guessed around (2026-09-30)
    Burst { why: String },
    /// `landing.loaded_data_limit_{buy,sell}` present but malformed (step 3B)
    LoadedData { why: String },
    /// `landing.priority_fee_rule` present but malformed, or its cap breaks the burst bar (step 3B)
    FeeRule { why: String },
    /// `landing.guard_rule` present but malformed (step 3E)
    GuardRule { why: String },
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::Io { path, why } => write!(f, "engine {}: {why}", path.display()),
            EngineError::Parse { path, why } => write!(f, "engine {}: {why}", path.display()),
            EngineError::UnknownExitBase { class, base } => {
                write!(f, "engine class {class}: exit.base \"{base}\" is not flip or hold5 — the bot cannot guess an exit")
            }
            EngineError::RiskMissing { key } => write!(f, "engine risk.{key} is absent: the caps are the user's, never a default"),
            EngineError::Missing { what } => write!(f, "engine: {what}"),
            EngineError::Burst { why } => write!(f, "engine landing.burst: {why}"),
            EngineError::LoadedData { why } => write!(f, "engine: {why}"),
            EngineError::FeeRule { why } => write!(f, "engine landing.priority_fee_rule: {why}"),
            EngineError::GuardRule { why } => write!(f, "engine landing.guard_rule: {why}"),
        }
    }
}

impl std::error::Error for EngineError {}

fn u64_of(v: Option<&Value>) -> Option<u64> {
    v.and_then(|v| v.as_u64())
}

fn u32_of(v: Option<&Value>) -> Option<u32> {
    u64_of(v).and_then(|n| u32::try_from(n).ok())
}

impl EngineConfig {
    /// Reads the file (READ-ONLY) and runs the checks above.
    pub fn load(path: &Path) -> Result<EngineConfig, EngineError> {
        let text = std::fs::read_to_string(path).map_err(|e| EngineError::Io { path: path.to_path_buf(), why: e.to_string() })?;
        Self::parse(&text, path)
    }

    pub fn parse(text: &str, path: &Path) -> Result<EngineConfig, EngineError> {
        let sha256: String = Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        let root: Value = serde_json::from_str(text).map_err(|e| EngineError::Parse { path: path.to_path_buf(), why: e.to_string() })?;
        let generated_at = root.get("generated_at").and_then(|v| v.as_str()).unwrap_or("").to_string();

        // ---- classes
        let rows = root.get("classes").and_then(|v| v.as_array()).ok_or(EngineError::Missing { what: "classes[] is absent".into() })?;
        if rows.is_empty() {
            return Err(EngineError::Missing { what: "classes[] is empty".into() });
        }
        let mut classes = Vec::with_capacity(rows.len());
        for r in rows {
            let class = r.get("class").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let lane = match r.get("lane").and_then(|v| v.as_str()) {
                Some("W") => Lane::W,
                Some("C") => Lane::C,
                other => {
                    return Err(EngineError::Missing { what: format!("class {class}: lane {other:?} is neither W nor C") });
                }
            };
            let exit = r.get("exit").ok_or_else(|| EngineError::Missing { what: format!("class {class}: exit block absent") })?;
            let base_s = exit.get("base").and_then(|v| v.as_str()).unwrap_or("");
            let exit_base = Base::parse(base_s).ok_or_else(|| EngineError::UnknownExitBase { class: class.clone(), base: base_s.to_string() })?;
            let p = exit.get("protect").ok_or_else(|| EngineError::Missing { what: format!("class {class}: exit.protect absent") })?;
            let age = r.get("coin_age_slots").and_then(|v| v.as_array()).ok_or_else(|| EngineError::Missing { what: format!("class {class}: coin_age_slots absent") })?;
            let (lo, hi) = (age.first().and_then(|v| v.as_u64()), age.get(1).and_then(|v| v.as_u64()));
            let (lo, hi) = match (lo, hi) {
                (Some(a), Some(b)) if a <= b => (a, b),
                _ => return Err(EngineError::Missing { what: format!("class {class}: coin_age_slots is not [min, max]") }),
            };
            classes.push(ClassRow {
                lane,
                class,
                group: r.get("group").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                act: r.get("act").and_then(|v| v.as_bool()).unwrap_or(false),
                size_sol: r.get("size_sol").and_then(|v| v.as_f64()).unwrap_or(0.0),
                max_fill_position: u32_of(r.get("max_fill_position")).unwrap_or(0),
                coin_age_slots: (lo, hi),
                exit_base,
                overlay_enabled: exit.get("overlay_enabled").and_then(|v| v.as_bool()).unwrap_or(false),
                protect: ProtectRow {
                    lead_sell: p.get("lead_sell").and_then(|v| v.as_bool()).unwrap_or(false),
                    creator_sell: p.get("creator_sell").and_then(|v| v.as_bool()).unwrap_or(false),
                    timeout_slots: u64_of(p.get("timeout_slots")).unwrap_or(0) as usize,
                    lead_sell_lamports: u64_of(p.get("lead_sell_lamports")),
                    creator_sell_lamports: u64_of(p.get("creator_sell_lamports")),
                },
                tracked_min: u64_of(r.get("tracked_min")),
                min_trigger_lamports: u64_of(r.get("min_trigger_lamports")),
            });
        }

        // ---- landing
        let l = root.get("landing").ok_or(EngineError::Missing { what: "landing block is absent".into() })?;
        let tips_o = l.get("tips_lamports");
        let tips = Tips {
            buy: tips_o.and_then(|t| u64_of(t.get("buy"))).unwrap_or(0),
            sell: tips_o.and_then(|t| u64_of(t.get("sell"))).unwrap_or(0),
            jito_sell: tips_o.and_then(|t| u64_of(t.get("jito_sell"))).unwrap_or(0),
        };
        let pf = l.get("priority_fee_lamports");
        let landing = Landing {
            relays: l.get("relays").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default(),
            tips,
            priority_fee: (pf.and_then(|p| u64_of(p.get("buy"))).unwrap_or(0), pf.and_then(|p| u64_of(p.get("sell"))).unwrap_or(0)),
            failed_copy_budget_sol_per_hour: l
                .get("failed_copy_budget_sol_per_hour")
                .and_then(|v| v.as_f64())
                .ok_or(EngineError::RiskMissing { key: "landing.failed_copy_budget_sol_per_hour" })?,
            deadline_offset_slots: u64_of(l.get("deadline_offset_slots")),
            buy_slippage_bps: u32_of(l.get("buy_slippage_bps")),
            max_trigger_age_ms: l.get("max_trigger_age_ms").and_then(|v| v.as_u64()),
            sell_slippage_bps: u32_of(l.get("sell_slippage_bps")),
            sell_slippage_widen_bps: u32_of(l.get("sell_slippage_widen_bps")),
            sell_slippage_cap_bps: u32_of(l.get("sell_slippage_cap_bps")),
            sell_retry_max_attempts: u32_of(l.get("sell_retry_max_attempts")),
            sell_retry_slow_interval_slots: u64_of(l.get("sell_retry_slow_interval_slots")),
            cu_limit_buy: u32_of(l.get("cu_limit_buy")),
            cu_limit_sell: u32_of(l.get("cu_limit_sell")),
            cu_limit_amm_sell: u32_of(l.get("cu_limit_amm_sell")),
            burst: match l.get("burst") {
                Some(b) => Some(crate::burst::BurstTable::parse(b).map_err(|why| EngineError::Burst { why })?),
                None => None,
            },
            loaded_data_limit_buy: match l.get("loaded_data_limit_buy") {
                Some(v) => Some(LoadedDataLimits::parse(v, "landing.loaded_data_limit_buy").map_err(|why| EngineError::LoadedData { why })?),
                None => None,
            },
            loaded_data_limit_sell: match l.get("loaded_data_limit_sell") {
                Some(v) => Some(LoadedDataLimits::parse(v, "landing.loaded_data_limit_sell").map_err(|why| EngineError::LoadedData { why })?),
                None => None,
            },
            priority_fee_rule: match l.get("priority_fee_rule") {
                Some(v) => {
                    let rung = pf.and_then(|p| u64_of(p.get("buy"))).unwrap_or(0);
                    let rule = crate::fee_rule::FeeRule::parse(v, rung).map_err(|why| EngineError::FeeRule { why })?;
                    // the cap must keep the burst inside its bar: the rule can only raise the rung
                    if rule.enabled {
                        if let Some(t) = l.get("burst") {
                            let table = crate::burst::BurstTable::parse(t).map_err(|why| EngineError::Burst { why })?;
                            table.check_bar(rule.cap_lamports_buy).map_err(|why| EngineError::FeeRule { why: format!("cap_lamports.buy {} breaks the burst bar: {why}", rule.cap_lamports_buy) })?;
                        }
                    }
                    Some(rule)
                }
                None => None,
            },
            guard_rule: match l.get("guard_rule") {
                Some(v) => Some(crate::guard_rule::GuardRule::parse(v).map_err(|why| EngineError::GuardRule { why })?),
                None => None,
            },
        };

        // ---- risk (no defaults)
        let r = root.get("risk").ok_or(EngineError::RiskMissing { key: "risk" })?;
        let risk = Risk {
            max_open_positions: u32_of(r.get("max_open_positions")).ok_or(EngineError::RiskMissing { key: "max_open_positions" })?,
            max_sol_per_position: r.get("max_sol_per_position").and_then(|v| v.as_f64()).ok_or(EngineError::RiskMissing { key: "max_sol_per_position" })?,
            max_sol_per_hour: r.get("max_sol_per_hour").and_then(|v| v.as_f64()).ok_or(EngineError::RiskMissing { key: "max_sol_per_hour" })?,
            failed_copy_fees_sol_per_hour: landing.failed_copy_budget_sol_per_hour,
            credits_per_day: u64_of(r.get("credits_per_day")).ok_or(EngineError::RiskMissing { key: "credits_per_day" })?,
        };

        // ---- the paper arms' landing-cost scenarios (SPEC §8.3; `exits.md:104`).  They price
        // paper positions only — nothing here can move money — so an engine file without the
        // block loads fine and the paper lines simply carry no scenario.
        let scenarios = root
            .get("session3_exploratory")
            .and_then(|v| v.get("landing_cost_scenarios"))
            .and_then(|v| v.get("scenarios_sol_per_position"))
            .and_then(|v| v.as_object())
            .map(|o| o.iter().filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f))).collect::<Vec<_>>())
            .unwrap_or_default();

        let mut e = EngineConfig { path: path.to_path_buf(), sha256, generated_at, classes, landing, risk, keys_missing: Vec::new(), scenarios };
        e.keys_missing = e.complete_key_check();
        Ok(e)
    }

    /// SPEC §5.7: every key a real-SOL BUY needs, present AND inside its constraint.  A key that
    /// is present but out of range is reported under the same name as an absent one — both refuse
    /// the live BUY, and neither is fatal (shadow is the measurement that fills them).
    fn complete_key_check(&self) -> Vec<String> {
        let l = &self.landing;
        let mut missing: Vec<String> = Vec::new();
        let mut want = |ok: bool, name: &str| {
            if !ok {
                missing.push(name.to_string());
            }
        };
        want(matches!(l.deadline_offset_slots, Some(v) if (1..=64).contains(&v)), key::DEADLINE);
        want(matches!(l.buy_slippage_bps, Some(v) if v > 0 && v < 10_000), key::BUY_SLIPPAGE);
        want(matches!(l.sell_slippage_bps, Some(v) if v > 0 && v < 10_000), key::SELL_SLIPPAGE);
        want(matches!(l.sell_slippage_widen_bps, Some(v) if v > 0), key::SELL_WIDEN);
        // sell ≤ cap < 10,000 (the cap is meaningless without the base allowance)
        want(
            matches!((l.sell_slippage_bps, l.sell_slippage_cap_bps), (Some(s), Some(c)) if s <= c && c < 10_000),
            key::SELL_CAP,
        );
        want(matches!(l.sell_retry_max_attempts, Some(v) if v >= 2), key::RETRY_MAX);
        want(matches!(l.sell_retry_slow_interval_slots, Some(v) if v >= 1), key::RETRY_SLOW);
        want(matches!(l.cu_limit_buy, Some(v) if v > 0), key::CU_BUY);
        want(matches!(l.cu_limit_sell, Some(v) if v > 0), key::CU_SELL);
        want(matches!(l.cu_limit_amm_sell, Some(v) if v > 0), key::CU_AMM_SELL);
        // the class-row keys: reported once, and only about the rows that may act
        let acting = || self.classes.iter().filter(|c| c.act);
        want(acting().all(|c| c.tracked_min.is_some()), key::TRACKED_MIN);
        want(acting().filter(|c| c.lane == Lane::W).all(|c| matches!(c.min_trigger_lamports, Some(v) if v > 0)), key::MIN_TRIGGER);
        want(acting().all(|c| !c.protect.lead_sell || matches!(c.protect.lead_sell_lamports, Some(v) if v > 0)), key::LEAD_SELL_LAM);
        want(
            acting().all(|c| !c.protect.creator_sell || matches!(c.protect.creator_sell_lamports, Some(v) if v > 0)),
            key::CREATOR_SELL_LAM,
        );
        missing
    }

    /// `keys_missing` empty: a real-SOL BUY may be built (§5.7, §9.5).
    pub fn allows_live_buy(&self) -> bool {
        self.keys_missing.is_empty()
    }

    /// Step 3B: a config that selects the v1 envelope needs this file's loaded-data keys —
    /// refused by name at start (`main`, `check-config`), shadow and live alike, so no v1 copy
    /// is ever built without the limit the envelope exists to carry.
    pub fn check_envelopes(&self, buy: crate::types::EnvelopeKind, sell: crate::types::EnvelopeKind) -> Result<(), String> {
        use crate::types::EnvelopeKind as E;
        if buy == E::V0 || sell == E::V0 {
            return Err("landing.envelope: v0 is not built (no template needs a lookup table)".into());
        }
        if buy == E::V1 && self.landing.loaded_data_limit_buy.is_none() {
            return Err(format!(
                "landing.envelope is v1 but the engine {} carries no landing.loaded_data_limit_buy: refused (a v1 copy without the limit fails as MaxLoadedAccountsDataSizeExceeded; run bot/scripts/analysis/loaded_data_size.py and write the key, or set landing.envelope = \"legacy\")",
                self.path.display()
            ));
        }
        if sell == E::V1 && self.landing.loaded_data_limit_sell.is_none() {
            return Err(format!(
                "landing.sell_envelope is v1 but the engine {} carries no landing.loaded_data_limit_sell: refused (see landing.loaded_data_limit_buy; or set landing.sell_envelope = \"legacy\")",
                self.path.display()
            ));
        }
        Ok(())
    }

    /// Step 3E: a config that selects the per-lead guard needs this file's `landing.guard_rule`
    /// block — refused by name at start (`main`, `check-config`, the replay), so `per_lead`
    /// never silently prices as tight because the numbers are typed nowhere.
    pub fn check_guard_mode(&self, mode: crate::guard_rule::GuardMode) -> Result<(), String> {
        if mode == crate::guard_rule::GuardMode::PerLead && self.landing.guard_rule.is_none() {
            return Err(format!(
                "landing.guard_rule is per_lead but the engine {} carries no landing.guard_rule block: refused (the per-lead reference would have no caps or admit counts; write the block with its derivation, or set landing.guard_rule = \"tight\")",
                self.path.display()
            ));
        }
        Ok(())
    }

    /// One phrase for the start-up line: the guard the buys are priced on.
    pub fn guard_rule_summary(&self, mode: crate::guard_rule::GuardMode) -> String {
        match (mode, self.landing.guard_rule.as_ref()) {
            (crate::guard_rule::GuardMode::Tight, _) => "tight (the trigger alone; the engine's landing.guard_rule unread)".into(),
            (crate::guard_rule::GuardMode::PerLead, None) => "per_lead but the engine carries no landing.guard_rule (refused at start)".into(),
            (crate::guard_rule::GuardMode::PerLead, Some(r)) => format!("PER_LEAD: {}", r.summary()),
        }
    }

    /// One phrase for the start-up line: the fee rule's state.
    pub fn fee_rule_summary(&self) -> String {
        match self.landing.priority_fee_rule.as_ref() {
            None => "absent (flat rung)".into(),
            Some(r) if !r.enabled => "off (flat rung)".into(),
            Some(r) => format!("ON: source {:?}, level {}, cap {} lamports, premium {:?}, unknown tercile {}", r.source, r.estimate_level, r.cap_lamports_buy, r.contention_premium, r.unknown_tercile.as_str()),
        }
    }

    /// The row for a (lane, engine class name), or `None` when the class is unmapped.
    pub fn row(&self, lane: Lane, class: &str) -> Option<&ClassRow> {
        self.classes.iter().find(|c| c.lane == lane && c.class == class)
    }

    pub fn row_index(&self, lane: Lane, class: &str) -> Option<usize> {
        self.classes.iter().position(|c| c.lane == lane && c.class == class)
    }

    /// SPEC §8.1: one class row → the pinned exit rule.  Overlays are `None` on every engine row
    /// in Phase 2 (`overlay_enabled: false`, `list_and_engine.md:189`); protect is always on.
    pub fn exit_spec(&self, row: &ClassRow) -> ExitSpecPinned {
        ExitSpecPinned {
            base: row.exit_base.clone(),
            lead_sell_lam: row.protect.lead_sell_lamports.unwrap_or(PROV_PROTECT_SELL_LAMPORTS),
            creator_sell_lam: row.protect.creator_sell_lamports.unwrap_or(PROV_PROTECT_SELL_LAMPORTS),
            timeout_k: row.protect.timeout_slots,
            overlay_flow: None,
            overlay_green: None,
            protect: row.protect.lead_sell || row.protect.creator_sell,
        }
    }

    /// SPEC §5 step 8 / §6.3: the landing keys of one position.  Every absent or out-of-range
    /// §5.7 key is substituted with its provisional value and `provisional` is set, which the
    /// builder assert turns into a refusal outside shadow.
    pub fn keys_pinned(&self) -> EngineKeysPinned {
        let l = &self.landing;
        let ok = |name: &str| !self.keys_missing.iter().any(|k| k == name);
        EngineKeysPinned {
            deadline_offset_slots: if ok(key::DEADLINE) { l.deadline_offset_slots.unwrap_or(PROV_DEADLINE_OFFSET_SLOTS) } else { PROV_DEADLINE_OFFSET_SLOTS },
            buy_slippage_bps: if ok(key::BUY_SLIPPAGE) { l.buy_slippage_bps } else { None },
            sell_slippage_bps: if ok(key::SELL_SLIPPAGE) { l.sell_slippage_bps } else { None },
            sell_slippage_widen_bps: if ok(key::SELL_WIDEN) { l.sell_slippage_widen_bps.unwrap_or(0) } else { 0 },
            sell_slippage_cap_bps: if ok(key::SELL_CAP) { l.sell_slippage_cap_bps.unwrap_or(0) } else { 0 },
            sell_retry_max_attempts: if ok(key::RETRY_MAX) { l.sell_retry_max_attempts.unwrap_or(PROV_SELL_RETRY_MAX_ATTEMPTS) } else { PROV_SELL_RETRY_MAX_ATTEMPTS },
            sell_retry_slow_interval_slots: if ok(key::RETRY_SLOW) {
                l.sell_retry_slow_interval_slots.unwrap_or(PROV_SELL_RETRY_SLOW_INTERVAL_SLOTS)
            } else {
                PROV_SELL_RETRY_SLOW_INTERVAL_SLOTS
            },
            cu_limit_buy: if ok(key::CU_BUY) { l.cu_limit_buy.unwrap_or(PROV_CU_LIMIT_BUY) } else { PROV_CU_LIMIT_BUY },
            cu_limit_sell: if ok(key::CU_SELL) { l.cu_limit_sell.unwrap_or(PROV_CU_LIMIT_SELL) } else { PROV_CU_LIMIT_SELL },
            cu_limit_amm_sell: if ok(key::CU_AMM_SELL) { l.cu_limit_amm_sell.unwrap_or(PROV_CU_LIMIT_AMM_SELL) } else { PROV_CU_LIMIT_AMM_SELL },
            max_trigger_age_ms: l.max_trigger_age_ms,
            tips: l.tips,
            priority_fee: l.priority_fee,
            loaded_data_limit_buy: l.loaded_data_limit_buy,
            loaded_data_limit_sell: l.loaded_data_limit_sell,
            provisional: !self.keys_missing.is_empty(),
        }
    }

    /// `classes[].tracked_min` for a row, provisional by lane while the key is absent (§5 item 10).
    pub fn tracked_min(&self, row: &ClassRow) -> u64 {
        row.tracked_min.unwrap_or(match row.lane {
            Lane::W => PROV_TRACKED_MIN_W,
            Lane::C => PROV_TRACKED_MIN_C,
        })
    }

    /// The lane-W population floor on the CURVE-SIDE amount (§5 item 4); provisional = the
    /// study's own population, recorded as `size_floor_source = "study_population"`.
    pub fn min_trigger_lamports(&self, row: &ClassRow) -> (u64, &'static str) {
        match row.min_trigger_lamports {
            Some(v) => (v, "engine"),
            None => (PROV_MIN_TRIGGER_LAMPORTS, "study_population"),
        }
    }

    /// One line per class for the status line / run summary.
    pub fn class_summary(&self) -> BTreeMap<String, bool> {
        self.classes.iter().map(|c| (format!("{:?}/{}", c.lane, c.class), c.act)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The deployed file, read-only, in the tree.
    fn real_path() -> PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf();
        root.join("research/docs/study_final/results/FINAL_MATH_ENGINE.json")
    }

    #[test]
    fn loads_the_real_file() {
        let e = EngineConfig::load(&real_path()).expect("the engine JSON loads");
        // six rows, in the file's order (§5.1)
        assert_eq!(e.classes.len(), 6);
        let names: Vec<(Lane, &str)> = e.classes.iter().map(|c| (c.lane, c.class.as_str())).collect();
        assert_eq!(
            names,
            vec![
                (Lane::W, "hot"),
                (Lane::W, "cold"),
                (Lane::W, "neutral|strict, consistent"),
                (Lane::C, "good"),
                (Lane::C, "mid"),
                (Lane::C, "bad"),
            ]
        );
        assert_eq!(e.classes.iter().filter(|c| c.act).count(), 3, "W/hot, W/consistent, C/good act");
        assert_eq!(e.row(Lane::W, "hot").map(|c| c.exit_base.clone()), Some(Base::Tick(1)), "flip");
        assert_eq!(e.row(Lane::C, "good").map(|c| c.exit_base.clone()), Some(Base::Tick(5)), "hold5");
        assert_eq!(e.row(Lane::W, "hot").map(|c| c.coin_age_slots), Some((1, 300)));
        assert_eq!(e.row(Lane::C, "good").map(|c| c.coin_age_slots), Some((0, 0)));
        assert_eq!(e.row(Lane::W, "hot").map(|c| c.size_lamports()), Some(1_000_000_000));
        assert!(e.classes.iter().all(|c| !c.overlay_enabled), "no overlay is enabled");
        assert!(e.classes.iter().all(|c| c.protect.timeout_slots == 90));
        assert_eq!(e.landing.relays, vec!["helius_sender_fra", "jito_fra"]);
        assert_eq!(e.landing.tips.buy, 1_100_000);
        assert_eq!(e.risk, Risk { max_open_positions: 0, max_sol_per_position: 0.0, max_sol_per_hour: 0.0, failed_copy_fees_sol_per_hour: 0.0, credits_per_day: 0 });
        // keys_missing names EXACTLY the §5.7 set absent today
        let mut got = e.keys_missing.clone();
        let mut want: Vec<String> = key::ALL.iter().map(|s| s.to_string()).collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "keys_missing is the whole §5.7 set");
        assert!(!e.allows_live_buy());
        // shadow still gets a usable, PROVISIONAL key set
        let k = e.keys_pinned();
        assert!(k.provisional);
        assert_eq!(k.deadline_offset_slots, PROV_DEADLINE_OFFSET_SLOTS);
        assert_eq!(k.buy_slippage_bps, None, "the BUY floor is the quote exactly in shadow");
        assert_eq!((k.cu_limit_buy, k.cu_limit_sell, k.cu_limit_amm_sell), (105_000, 81_000, 127_000));
        let w = e.row(Lane::W, "hot").expect("W/hot");
        assert_eq!(e.tracked_min(w), 1);
        assert_eq!(e.min_trigger_lamports(w), (500_000_000, "study_population"));
        let spec = e.exit_spec(w);
        assert_eq!(spec.base, Base::Tick(1));
        assert_eq!(spec.lead_sell_lam, 500_000_000);
        assert_eq!(spec.timeout_k, 90);
        assert!(spec.protect && spec.overlay_flow.is_none() && spec.overlay_green.is_none());
    }

    /// A file with every §5.7 key present and in range.
    fn complete_json() -> String {
        serde_json::json!({
            "generated_at": "2026-09-19T00:00:00Z",
            "classes": [{
                "lane": "W", "class": "hot", "group": "g", "act": true, "size_sol": 1.0,
                "max_fill_position": 1, "coin_age_slots": [1, 300],
                "tracked_min": 1, "min_trigger_lamports": 500000000,
                "exit": { "base": "flip", "overlay_enabled": false,
                          "protect": { "lead_sell": true, "creator_sell": true, "timeout_slots": 90,
                                       "lead_sell_lamports": 500000000, "creator_sell_lamports": 500000000 } }
            }],
            "landing": {
                "relays": ["helius_sender_fra"], "tips_lamports": {"buy": 1100000, "sell": 1000000, "jito_sell": 110000},
                "priority_fee_lamports": {"buy": 0, "sell": 0}, "failed_copy_budget_sol_per_hour": 0.05,
                "deadline_offset_slots": 8, "buy_slippage_bps": 150, "sell_slippage_bps": 200,
                "sell_slippage_widen_bps": 100, "sell_slippage_cap_bps": 2000,
                "sell_retry_max_attempts": 3, "sell_retry_slow_interval_slots": 10,
                "cu_limit_buy": 105000, "cu_limit_sell": 81000, "cu_limit_amm_sell": 127000,
                "loaded_data_limit_buy": {"token": 11665408, "token22": 12943360, "derivation": "test: loaded_data_size.py 2026-09-30"},
                "loaded_data_limit_sell": {"token": 11665408, "token22": 12943360, "derivation": "test: loaded_data_size.py 2026-09-30"}
            },
            "risk": { "max_open_positions": 2, "max_sol_per_position": 1.0, "max_sol_per_hour": 4.0, "credits_per_day": 1000000 }
        })
        .to_string()
    }

    #[test]
    fn complete_file_allows_buy() {
        let e = EngineConfig::parse(&complete_json(), Path::new("<complete>")).expect("loads");
        assert!(e.keys_missing.is_empty(), "{:?}", e.keys_missing);
        assert!(e.allows_live_buy());
        let k = e.keys_pinned();
        assert!(!k.provisional);
        assert_eq!(k.buy_slippage_bps, Some(150));
        assert_eq!(k.sell_slippage_bps, Some(200));
        assert_eq!(k.sell_slippage_widen_bps, 100);
        assert_eq!(k.sell_retry_max_attempts, 3);
        assert_eq!(e.risk.failed_copy_fees_sol_per_hour, 0.05, "the fifth cap comes from landing");
        let row = e.row(Lane::W, "hot").expect("row");
        assert_eq!(e.tracked_min(row), 1);
        assert_eq!(e.min_trigger_lamports(row), (500_000_000, "engine"));
    }

    #[test]
    fn slippage_out_of_range_refused() {
        // present but out of constraint = missing, by the same name (§5.7)
        for (k, v, name) in [
            ("buy_slippage_bps", 10_000u64, key::BUY_SLIPPAGE),
            ("buy_slippage_bps", 0, key::BUY_SLIPPAGE),
            ("sell_slippage_bps", 12_000, key::SELL_SLIPPAGE),
            ("sell_slippage_widen_bps", 0, key::SELL_WIDEN),
            ("deadline_offset_slots", 65, key::DEADLINE),
            ("deadline_offset_slots", 0, key::DEADLINE),
            ("sell_retry_max_attempts", 1, key::RETRY_MAX),
            ("cu_limit_buy", 0, key::CU_BUY),
        ] {
            let mut root: Value = serde_json::from_str(&complete_json()).expect("json");
            root["landing"][k] = serde_json::json!(v);
            let e = EngineConfig::parse(&root.to_string(), Path::new("<x>")).expect("not fatal");
            assert!(e.keys_missing.iter().any(|m| m == name), "{k} = {v} must refuse the live BUY ({:?})", e.keys_missing);
            assert!(!e.allows_live_buy());
            assert!(e.keys_pinned().provisional);
        }
        // the cap rule is relational: a cap below the base allowance refuses
        let mut root: Value = serde_json::from_str(&complete_json()).expect("json");
        root["landing"]["sell_slippage_cap_bps"] = serde_json::json!(100);
        let e = EngineConfig::parse(&root.to_string(), Path::new("<x>")).expect("not fatal");
        assert_eq!(e.keys_missing, vec![key::SELL_CAP.to_string()]);
    }

    /// The burst table (2026-09-30): a file without it loads as before and marks nothing
    /// missing; every shipped engine file the bot loads carries one that parses, names the same
    /// six paths in the same order, and sits inside its bar at that file's own rung; a
    /// malformed table is fatal.
    #[test]
    fn engine_without_burst_loads_and_the_shipped_tables_hold_their_bar() {
        let e = EngineConfig::parse(&complete_json(), Path::new("<complete>")).expect("loads");
        assert!(e.landing.burst.is_none() && e.keys_missing.is_empty(), "no table: nothing missing, nothing refused");
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf();
        let mut seen = 0;
        for name in ["FINAL_MATH_ENGINE_v2", "FINAL_MATH_ENGINE_L1", "FINAL_MATH_ENGINE_L1_guard", "FINAL_MATH_ENGINE_L1_probe", "FINAL_MATH_ENGINE_L2", "FINAL_MATH_ENGINE_L2_probe"] {
            let e = EngineConfig::load(&root.join(format!("bot/engine/{name}.json"))).unwrap_or_else(|err| panic!("{name}: {err}"));
            let t = e.landing.burst.as_ref().unwrap_or_else(|| panic!("{name}: landing.burst is absent"));
            let paths: Vec<&str> = t.buy.iter().map(|p| p.path.as_str()).collect();
            // 2026-10-01/02 (DECISIONS 83–88): the all-regions burst for the measurement phase, in send order
            assert_eq!(
                paths,
                vec![
                    "node1_quic", "sender_max_leader", "sender_max_fra", "sender_swqos", "jito_bundle", "nozomi_fra", "bloxroute_germany", "sender_max_ams",
                    "sender_max_lon", "sender_max_ewr", "sender_max_slc", "sender_max_sg", "sender_max_tyo", "nozomi_ams", "nozomi_lon", "nozomi_ewr",
                    "bloxroute_global", "bloxroute_amsterdam", "node1_quic_ams", "node1_quic_lon", "node1_quic_ny", "node1_quic_fra2", "nozomi_pit",
                    "nozomi_ash", "nozomi_lax", "nozomi_tyo", "nozomi_sgp", "jito_bundle_ams", "jito_bundle_lon", "jito_bundle_ny", "jito_bundle_slc",
                    "jito_bundle_sg", "jito_bundle_tyo", "jito_bundle_dub", "plain_tipless",
                ],
                "{name}"
            );
            assert!(t.derivation.contains("RESULT_target_copies.md"), "{name}: the derivation names its source");
            t.check_bar(e.landing.priority_fee.0).unwrap_or_else(|err| panic!("{name}: {err}"));
            assert_eq!(t.max_bid_lamports, 10_000_000, "{name}: PLACEMENT_LEVERS §5 row 10, 0.01 SOL");
            // the plan resolves in shadow against the shipped config's relay names (tips only)
            let mut relays = std::collections::BTreeMap::new();
            for r in t.relay_names() {
                relays.insert(r, crate::config::RelayCfg::default());
            }
            assert_eq!(relays.len(), 33, "{name}: the 33 config relays the table names (7 Sender regions, 8 Jito regions, 5 node1 hosts, 9 Nozomi regions, 3 bloXroute regions, helius_rpc)");
            let plan = crate::burst::BurstPlan::resolve(t, e.landing.priority_fee.0, &relays, false).unwrap_or_else(|err| panic!("{name}: {err}"));
            assert_eq!(plan.paths.len(), 35);
            assert_eq!(plan.max_bid(), t.max_bid(e.landing.priority_fee.0).0);
            seen += 1;
        }
        assert_eq!(seen, 6);
        // malformed: fatal, by name
        let mut root: Value = serde_json::from_str(&complete_json()).expect("json");
        root["landing"]["burst"] = serde_json::json!({"buy": [], "max_bid_lamports": 1, "derivation": "x"});
        assert!(matches!(EngineConfig::parse(&root.to_string(), Path::new("<x>")), Err(EngineError::Burst { .. })));
    }

    /// Step 3B: the three CU limits of every shipped engine file sit inside 1.2–1.5× the
    /// harness's measured use (`program/svm-tests/results/cu.md`: BUY 78,342 guarded, SELL
    /// 60,774, MIGRATED SELL 95,173; the spec's rule is 1.33×, `SPEC_CORE.md` §6) and above the
    /// trial's own mainnet maxima (`chain_examples_txcache.json`: buys p99 85,824 / max 85,824
    /// on 77 landed, sells max 71,247 on 76, the one AMM sell 89,172).
    #[test]
    fn cu_limits_are_1_33_of_the_harness_measurement() {
        const MEASURED: [(&str, u32, u32); 3] = [("cu_limit_buy", 78_342, 85_824), ("cu_limit_sell", 60_774, 71_247), ("cu_limit_amm_sell", 95_173, 89_172)];
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf();
        for name in ["FINAL_MATH_ENGINE_v2", "FINAL_MATH_ENGINE_L1", "FINAL_MATH_ENGINE_L1_guard", "FINAL_MATH_ENGINE_L1_probe", "FINAL_MATH_ENGINE_L2", "FINAL_MATH_ENGINE_L2_probe"] {
            let e = EngineConfig::load(&root.join(format!("bot/engine/{name}.json"))).unwrap_or_else(|err| panic!("{name}: {err}"));
            let got = [e.landing.cu_limit_buy, e.landing.cu_limit_sell, e.landing.cu_limit_amm_sell];
            for ((key, measured, trial_max), limit) in MEASURED.iter().zip(got) {
                let limit = limit.unwrap_or_else(|| panic!("{name}: {key} absent"));
                let ratio = limit as f64 / *measured as f64;
                assert!((1.2..=1.5).contains(&ratio), "{name}: {key} = {limit} is {ratio:.3}× the measured {measured}, outside 1.2–1.5×");
                assert!(limit > *trial_max, "{name}: {key} = {limit} is not above the trial's max {trial_max}");
            }
            assert_eq!(got, [Some(105_000), Some(81_000), Some(127_000)], "{name}: the spec's 1.33× rounded up to the next 1,000");
        }
    }

    /// Step 3B: the loaded-data keys and the fee rule — every shipped file carries both, the
    /// limits per token program are the script's numbers, the rule is OFF; a v1 envelope is
    /// refused by name on a file without the key; malformed blocks are fatal.
    #[test]
    fn loaded_data_limits_and_fee_rule_load_and_fail_closed() {
        use crate::types::EnvelopeKind as E;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf();
        for name in ["FINAL_MATH_ENGINE_v2", "FINAL_MATH_ENGINE_L1", "FINAL_MATH_ENGINE_L1_guard", "FINAL_MATH_ENGINE_L1_probe", "FINAL_MATH_ENGINE_L2", "FINAL_MATH_ENGINE_L2_probe"] {
            let e = EngineConfig::load(&root.join(format!("bot/engine/{name}.json"))).unwrap_or_else(|err| panic!("{name}: {err}"));
            let buy = e.landing.loaded_data_limit_buy.unwrap_or_else(|| panic!("{name}: loaded_data_limit_buy absent"));
            let sell = e.landing.loaded_data_limit_sell.unwrap_or_else(|| panic!("{name}: loaded_data_limit_sell absent"));
            // bot/plan_2026-09-30/loaded_data_size.json: Token-2022 measured 12,856,326 B → 12,943,360;
            // legacy Token by the swap 11,582,893 → 11,665,408 (both + 64 KiB, up to the next 32 KiB)
            assert_eq!((buy.token22, buy.token), (12_943_360, 11_665_408), "{name}");
            assert_eq!((sell.token22, sell.token), (12_943_360, 11_665_408), "{name}");
            assert_eq!(buy.for_program(&crate::wire::TOKEN22), Some(12_943_360));
            assert_eq!(buy.for_program(&crate::wire::TOKEN), Some(11_665_408));
            assert_eq!(buy.for_program(&solana_pubkey::Pubkey::default()), None);
            assert!(buy.token22.is_multiple_of(32_768) && buy.token.is_multiple_of(32_768), "{name}: whole 32 KiB cost steps");
            let rule = e.landing.priority_fee_rule.as_ref().unwrap_or_else(|| panic!("{name}: priority_fee_rule absent"));
            assert!(!rule.enabled, "{name}: the rule ships OFF");
            assert!(!rule.polls_estimate());
            assert!(rule.cap_lamports_buy >= e.landing.priority_fee.0);
            assert!(rule.derivation.contains("RESULT_target_copies.md"), "{name}: the premium names its source");
            assert!(e.check_envelopes(E::V1, E::V1).is_ok(), "{name}");
            assert!(e.check_envelopes(E::Legacy, E::Legacy).is_ok());
            let k = e.keys_pinned();
            assert_eq!(k.loaded_data_limit_buy, Some(buy));
        }
        // a file without the keys: v1 refused by name, legacy fine, the rule absent = off
        let e = EngineConfig::parse(&complete_json(), Path::new("<complete>")).expect("loads");
        assert!(e.landing.priority_fee_rule.is_none() && e.fee_rule_summary().contains("absent"));
        let mut root_v: Value = serde_json::from_str(&complete_json()).expect("json");
        root_v["landing"].as_object_mut().unwrap().remove("loaded_data_limit_buy");
        let no_buy = EngineConfig::parse(&root_v.to_string(), Path::new("<x>")).expect("loads without the key");
        assert!(no_buy.landing.loaded_data_limit_buy.is_none() && no_buy.keys_missing.is_empty(), "not a §5.7 key: a legacy run needs none");
        let err = no_buy.check_envelopes(E::V1, E::Legacy).unwrap_err();
        assert!(err.contains("landing.loaded_data_limit_buy"), "{err}");
        assert!(no_buy.check_envelopes(E::Legacy, E::V1).is_ok());
        assert!(no_buy.check_envelopes(E::Legacy, E::Legacy).is_ok());
        assert!(e.check_envelopes(E::V0, E::Legacy).is_err());
        // malformed limits and rules are fatal
        for (why, bad) in [
            ("zero", serde_json::json!({"token": 0, "token22": 12943360, "derivation": "x"})),
            ("over 64 MiB", serde_json::json!({"token": 67108865, "token22": 12943360, "derivation": "x"})),
            ("no derivation", serde_json::json!({"token": 11665408, "token22": 12943360})),
            ("missing program", serde_json::json!({"token22": 12943360, "derivation": "x"})),
        ] {
            let mut r: Value = serde_json::from_str(&complete_json()).expect("json");
            r["landing"]["loaded_data_limit_buy"] = bad;
            assert!(matches!(EngineConfig::parse(&r.to_string(), Path::new("<x>")), Err(EngineError::LoadedData { .. })), "{why}");
        }
        let mut r: Value = serde_json::from_str(&complete_json()).expect("json");
        r["landing"]["priority_fee_rule"] = serde_json::json!({"enabled": true});
        assert!(matches!(EngineConfig::parse(&r.to_string(), Path::new("<x>")), Err(EngineError::FeeRule { .. })));
        // an enabled rule whose cap breaks the burst bar is fatal; inside the bar it loads ON
        let l1 = std::fs::read_to_string(root.join("bot/engine/FINAL_MATH_ENGINE_L1.json")).expect("L1");
        let mut r: Value = serde_json::from_str(&l1).expect("json");
        r["landing"]["priority_fee_rule"]["enabled"] = serde_json::json!(true);
        r["landing"]["priority_fee_rule"]["cap_lamports"]["buy"] = serde_json::json!(9_000_000);
        assert!(matches!(EngineConfig::parse(&r.to_string(), Path::new("<x>")), Err(EngineError::FeeRule { .. })), "1.1M tip + 9M priority > the 10M bar");
        r["landing"]["priority_fee_rule"]["cap_lamports"]["buy"] = serde_json::json!(8_800_000);
        let on = EngineConfig::parse(&r.to_string(), Path::new("<x>")).expect("inside the bar");
        assert!(on.landing.priority_fee_rule.as_ref().unwrap().polls_estimate() && on.fee_rule_summary().starts_with("ON"));
    }

    /// DECISIONS 96 (2026-10-04, reverting 95(c)): every shipped engine keeps the study's three
    /// acting rows — wallets `hot`, consistent-neutral wallets, creators `good`.  The user did not
    /// mean classes under the +0.081 bar to be removed; what acts is selected per LEAD by the
    /// scorer (its own net per send at our arrival), not by switching a class row off.
    #[test]
    fn every_shipped_engine_keeps_the_studys_three_acting_rows() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf();
        for name in ["FINAL_MATH_ENGINE_v2", "FINAL_MATH_ENGINE_L1", "FINAL_MATH_ENGINE_L1_guard", "FINAL_MATH_ENGINE_L1_probe", "FINAL_MATH_ENGINE_L2", "FINAL_MATH_ENGINE_L2_probe"] {
            let e = EngineConfig::load(&root.join(format!("bot/engine/{name}.json"))).unwrap_or_else(|err| panic!("{name}: {err}"));
            let acting: Vec<(Lane, &str)> = e.classes.iter().filter(|c| c.act).map(|c| (c.lane, c.class.as_str())).collect();
            assert_eq!(acting, vec![(Lane::W, "hot"), (Lane::W, "neutral|strict, consistent"), (Lane::C, "good")], "{name}");
        }
    }

    /// Review batch 8 (2026-10-04; `22_edge_only_selection`): a dated note in the derivation of
    /// the per-lead guard and of the fee rule in every shipped engine — their tercile bounds
    /// (0.62 / 0.80) and the stranger admission were derived on `21_placement_levers`, whose
    /// population included creation-slot triggers the bot never acts on; on the bot's own
    /// population the thirds' bounds are 0.70 / 0.88 and a side-inclusive floor gained nothing;
    /// both rules stay OFF until re-derived there.  A note only: no number of either rule moved
    /// (the two tests around this one pin the blocks), and the fee rule is off in every file.
    #[test]
    fn the_guard_and_fee_rule_derivations_carry_the_2026_10_04_population_note() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf();
        for name in ["FINAL_MATH_ENGINE_v2", "FINAL_MATH_ENGINE_L1", "FINAL_MATH_ENGINE_L1_guard", "FINAL_MATH_ENGINE_L1_probe", "FINAL_MATH_ENGINE_L2", "FINAL_MATH_ENGINE_L2_probe"] {
            let e = EngineConfig::load(&root.join(format!("bot/engine/{name}.json"))).unwrap_or_else(|err| panic!("{name}: {err}"));
            let guard = e.landing.guard_rule.as_ref().unwrap_or_else(|| panic!("{name}: guard_rule absent"));
            let fee = e.landing.priority_fee_rule.as_ref().unwrap_or_else(|| panic!("{name}: priority_fee_rule absent"));
            for (what, d) in [("guard_rule", &guard.derivation), ("priority_fee_rule", &fee.derivation)] {
                for needle in ["2026-10-04", "21_placement_levers", "creation-slot triggers", "0.70 / 0.88", "22_edge_only_selection run 3", "side-inclusive floor gained nothing", "stay OFF", "re-derived on the bot's population"] {
                    assert!(d.contains(needle), "{name} landing.{what}.derivation lacks {needle:?}");
                }
                assert_eq!(d.matches("2026-10-04").count(), 1, "{name} landing.{what}: one dated sentence");
            }
            // no rule change: the fee rule is off, the guard's numbers are the ones of 2026-09-30
            assert!(!fee.enabled, "{name}");
            assert_eq!(guard.admit_strangers, [0, 0, 1], "{name}");
            assert_eq!(guard.tercile_bounds.map(|b| (b.mid_min, b.high_min)), Some((0.62, 0.80)), "{name}");
        }
    }

    /// Step 3E: every shipped file carries the per-lead guard block with the study's values
    /// (side volume from the registry capped at 5 SOL, one stranger on the high tercile only,
    /// the tercile bounds 0.62 / 0.80, a derivation naming the study's result files); a file
    /// without the block loads (tight), a `per_lead` config on it is refused by name, and a
    /// malformed block is fatal.
    #[test]
    fn guard_rule_loads_in_every_file_and_absent_is_tight() {
        use crate::guard_rule::{GuardMode, SideReference, StrangerSolSource};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf();
        for name in ["FINAL_MATH_ENGINE_v2", "FINAL_MATH_ENGINE_L1", "FINAL_MATH_ENGINE_L1_guard", "FINAL_MATH_ENGINE_L1_probe", "FINAL_MATH_ENGINE_L2", "FINAL_MATH_ENGINE_L2_probe"] {
            let e = EngineConfig::load(&root.join(format!("bot/engine/{name}.json"))).unwrap_or_else(|err| panic!("{name}: {err}"));
            let r = e.landing.guard_rule.as_ref().unwrap_or_else(|| panic!("{name}: guard_rule absent"));
            assert_eq!((r.side_reference, r.side_cap_lamports), (SideReference::Registry, 5_000_000_000), "{name}");
            assert_eq!(r.admit_strangers, [0, 0, 1], "{name}: one stranger on the most-contested third only");
            assert_eq!((r.stranger_sol_source, r.stranger_cap_lamports), (StrangerSolSource::ExpectedGSolP50, 5_000_000_000), "{name}");
            let b = r.tercile_bounds.unwrap_or_else(|| panic!("{name}: tercile_bounds absent"));
            assert_eq!((b.mid_min, b.high_min), (0.62, 0.80), "{name}: RESULT_heldout_arrival_sight.md first-half ranges");
            assert!(r.derivation.contains("RESULT_arrival_by_tercile.md") && r.derivation.contains("RESULT_heldout_arrival_sight.md"), "{name}: the block names its sources");
            assert!(r.derivation.contains("replay"), "{name}: the block says the archive replay gates it");
            assert!(!r.is_tight());
            assert!(e.check_guard_mode(GuardMode::PerLead).is_ok() && e.check_guard_mode(GuardMode::Tight).is_ok(), "{name}");
            assert!(e.guard_rule_summary(GuardMode::Tight).starts_with("tight"));
            assert!(e.guard_rule_summary(GuardMode::PerLead).starts_with("PER_LEAD"));
            assert!(e.keys_missing.is_empty(), "{name}: not a §5.7 key");
        }
        // a file without the block: loads, tight is fine, per_lead refused by name
        let e = EngineConfig::parse(&complete_json(), Path::new("<complete>")).expect("loads");
        assert!(e.landing.guard_rule.is_none() && e.keys_missing.is_empty());
        assert!(e.check_guard_mode(GuardMode::Tight).is_ok());
        let err = e.check_guard_mode(GuardMode::PerLead).unwrap_err();
        assert!(err.contains("landing.guard_rule") && err.contains("per_lead"), "{err}");
        assert!(e.guard_rule_summary(GuardMode::PerLead).contains("refused"));
        // a bare block is the tight guard; a malformed one is fatal
        let mut r: Value = serde_json::from_str(&complete_json()).expect("json");
        r["landing"]["guard_rule"] = serde_json::json!({"derivation": "test: bare"});
        let bare = EngineConfig::parse(&r.to_string(), Path::new("<x>")).expect("bare block loads");
        assert!(bare.landing.guard_rule.as_ref().unwrap().is_tight());
        for bad in [serde_json::json!({}), serde_json::json!({"side_reference": "registry", "derivation": "x"}), serde_json::json!({"admit_strangers": {"low": 0, "mid": 0, "high": 1}, "stranger_cap_sol": 5.0})] {
            r["landing"]["guard_rule"] = bad.clone();
            assert!(matches!(EngineConfig::parse(&r.to_string(), Path::new("<x>")), Err(EngineError::GuardRule { .. })), "{bad}");
        }
    }

    #[test]
    fn unknown_exit_base_fatal() {
        let mut root: Value = serde_json::from_str(&complete_json()).expect("json");
        root["classes"][0]["exit"]["base"] = serde_json::json!("hold7");
        let e = EngineConfig::parse(&root.to_string(), Path::new("<x>"));
        assert_eq!(e, Err(EngineError::UnknownExitBase { class: "hot".into(), base: "hold7".into() }));
        // ... and the same for a row that does not act: an unreadable exit is never guessed
        let mut root: Value = serde_json::from_str(&complete_json()).expect("json");
        root["classes"][0]["act"] = serde_json::json!(false);
        root["classes"][0]["exit"]["base"] = serde_json::json!("ladder_D");
        assert!(matches!(EngineConfig::parse(&root.to_string(), Path::new("<x>")), Err(EngineError::UnknownExitBase { .. })));
    }

    #[test]
    fn risk_block_absent_is_fatal() {
        let mut root: Value = serde_json::from_str(&complete_json()).expect("json");
        root.as_object_mut().expect("obj").remove("risk");
        assert_eq!(EngineConfig::parse(&root.to_string(), Path::new("<x>")), Err(EngineError::RiskMissing { key: "risk" }));
        let mut root: Value = serde_json::from_str(&complete_json()).expect("json");
        root["risk"].as_object_mut().expect("obj").remove("credits_per_day");
        assert_eq!(EngineConfig::parse(&root.to_string(), Path::new("<x>")), Err(EngineError::RiskMissing { key: "credits_per_day" }));
        let mut root: Value = serde_json::from_str(&complete_json()).expect("json");
        root["landing"].as_object_mut().expect("obj").remove("failed_copy_budget_sol_per_hour");
        assert_eq!(
            EngineConfig::parse(&root.to_string(), Path::new("<x>")),
            Err(EngineError::RiskMissing { key: "landing.failed_copy_budget_sol_per_hour" })
        );
    }

    #[test]
    fn failed_copy_cap_read() {
        let e = EngineConfig::parse(&complete_json(), Path::new("<x>")).expect("loads");
        assert_eq!(e.risk.failed_copy_fees_sol_per_hour, 0.05);
        // the config can only tighten (§5 step 9)
        let c = crate::config::Risk { max_open_positions: 1, max_sol_per_position: 0.5, max_sol_per_hour: 10.0, failed_copy_fees_sol_per_hour: 0.2, credits_per_day: 500, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0, max_positions_per_mint: 1 };
        let eff = e.risk.min_with(&c);
        assert_eq!(eff.max_open_positions, 1);
        assert_eq!(eff.max_sol_per_position, 0.5);
        assert_eq!(eff.max_sol_per_hour, 4.0, "the engine's tighter value wins");
        assert_eq!(eff.failed_copy_fees_sol_per_hour, 0.05);
        assert_eq!(eff.credits_per_day, 500);
    }

    #[test]
    fn pinned_keys_survive_reload_break() {
        // a position pins the keys it opened with; a later reload that breaks a key stops NEW
        // buys only (§5.7, `program/SPEC.md:789-791`)
        let good = EngineConfig::parse(&complete_json(), Path::new("<x>")).expect("loads");
        let pinned = good.keys_pinned();
        assert!(!pinned.provisional && pinned.buy_slippage_bps == Some(150));
        let mut root: Value = serde_json::from_str(&complete_json()).expect("json");
        root["landing"].as_object_mut().expect("obj").remove("buy_slippage_bps");
        let broken = EngineConfig::parse(&root.to_string(), Path::new("<x>")).expect("not fatal");
        assert!(!broken.allows_live_buy(), "new buys stop");
        // the pinned copy is untouched by the reload
        assert_eq!(pinned.buy_slippage_bps, Some(150));
        assert_eq!(pinned.deadline_offset_slots, 8);
    }
}
