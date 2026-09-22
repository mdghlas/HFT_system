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
            Base::Ladder(cs) => cs.first().map(|(k, _)| *k).unwrap_or(usize::MAX),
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
                "cu_limit_buy": 105000, "cu_limit_sell": 81000, "cu_limit_amm_sell": 127000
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
        let c = crate::config::Risk { max_open_positions: 1, max_sol_per_position: 0.5, max_sol_per_hour: 10.0, failed_copy_fees_sol_per_hour: 0.2, credits_per_day: 500, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0 };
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
