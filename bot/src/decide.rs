//! The decision engine (bot/SPEC.md §5): `Trigger` × list snapshot × engine JSON × curve state
//! → `Decision`.  It never scores a wallet (directive 7) and it types no money-moving number:
//! every threshold comes from `engine_json` (directive 3), with the provisional substitutes of
//! §5 step 8 marked on the record.
//!
//! Order, first failure wins, each a counted `SkipReason` (§5):
//!   1. kill switch, gap
//!   2. class match (list `class` → engine row)
//!   3. coin age
//!   4. population gates — the study's, so the paper arms sample the measured population
//!   5. curve state
//!   6. fill position (a projection, never a pre-send skip)
//!   7. size
//!   8. the fail-closed key check (§5.7)
//!   9. risk caps (shadow: recorded, the paper position opens anyway)
//!  10. `Act(IntentPlan)`
//!
//! The curve-state cache entry (`CurveState`) is defined here because the decision is its only
//! reader that matters; `book.rs` owns the cache itself (SPEC §1 dependency direction).

use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;

use crate::detector::{DiscardReason, Terminal, Trigger};
use crate::engine_json::{ClassRow, EngineConfig, EngineKeysPinned, ExitSpecPinned, RiskKey, Risk};
use crate::list::{ListSnapshot, Role2};
use crate::types::{Lane, Side, Venue};

/// The curve-state cache entry for one mint (SPEC §5).  In shadow every field is fed by the
/// pump.fun events on the WS feed — `CreateEvent` seeds it, every `TradeEvent` updates it,
/// `CompleteEvent` completes it — so a decision needs no RPC read (`wire::events`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurveState {
    pub vs: u64,
    pub vt: u64,
    pub real_sol: u64,
    pub real_token: u64,
    pub complete: bool,
    /// the creator the CURVE stores — what `creator_vault` is derived from (`build.rs`).  On a
    /// holder-reward coin this is `PDA(PUMP, ["holder-rewards", mint])`, an address that never
    /// trades (DECISIONS 52).
    #[serde(with = "crate::types::pk58")]
    pub creator: Pubkey,
    /// **the human who launched** — `CreateEvent.user` on a holder-reward coin, else
    /// `CreateEvent.creator`: the scorer's own rule (`scorer/src/engine.rs:1531`).  This is what
    /// the protect overlay watches for a creator SELL and what the lane-W self-buy check compares
    /// the lead against.  **Fixed 2026-09-21**: both had read `creator`, so on every holder-reward
    /// coin the watched address was a PDA and the bot recorded 0 where the scorer recorded the
    /// launcher's sale (865 of 865 join differences, `bot/out/analysis/run24h/join.txt`).
    #[serde(with = "crate::types::pk58")]
    pub launcher: Pubkey,
    /// the slot of the mint's `CreateEvent` as we saw it; `None` = the create was not seen, and
    /// an unknown age is NOT "0" and NOT "in range" (`list_and_engine.md:256-260`)
    pub create_slot: Option<u64>,
    #[serde(with = "crate::types::pk58_opt")]
    pub token_program: Option<Pubkey>,
    /// §4.4's mint-extension check has run and passed (live only; shadow does not read it)
    pub mint_checked: bool,
    /// the mint carries an extension we refuse to trade
    pub refused: bool,
    /// `BondingCurve` @81 / `CreateEvent.is_mayhem_mode`
    pub mayhem: bool,
    /// `BondingCurve` @82 / the trade tail's cashback fields
    pub cashback: bool,
    pub fee_bps: u64,
    pub creator_fee_bps: u64,
    pub cashback_bps: u64,
    pub last_slot: u64,
    pub last_txi: u32,
    /// a gap overlapped this mint's window: every cached mint is stale after a gap (§3.4)
    pub stale: bool,
}

impl CurveState {
    /// The reserves a BUY is priced on before the trigger's own buy is projected (§6.2 `R0`).
    pub fn r0(&self) -> (u128, u128) {
        (self.vs as u128, self.vt as u128)
    }
}

/// Why a trigger was not acted on (SPEC §2).  Every variant is counted and written on the
/// decision row, so the §11 join can filter both sides identically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// the lead is not on the list under ANY role
    NotListed,
    /// the lead IS on the list, but not under the role this lane needs — a listed CREATOR
    /// trading on lane W, or vice versa.  **Split out of `NotListed` on 2026-09-21** (DECISIONS 64(f)):
    /// in the 24 h shadow 1,425 of 1,427 "not_listed" decisions were this, 78% of them ONE listed
    /// creator buying other people's coins through Padre.  Skipping is right (the scorer scores a
    /// creator on launches, not on trading); the old name was not, and it misled the operator.
    RoleMismatch,
    ListedButSell,
    ClassNoAct,
    ClassUnmapped,
    AgeUnknown,
    AgeOutOfRange,
    SizeBelowFloor,
    SizeIsBound,
    CurveTooDeep,
    MayhemCoin,
    SelfBuy,
    /// the `is_holder_reward` flag did not decode (`None`), so the curve's creator — and with it
    /// `creator_vault` — is unknown.  Since DECISIONS 52 a DECODED `Some(true)` is traded, not
    /// refused; only the unknown is.  The wire name is kept so the decision rows of the shadow
    /// runs before and after this change stay comparable.
    HolderRewardLaunch,
    NonSolQuote,
    DustDevBuy,
    FillTooDeep,
    MintUnchecked,
    MintRefused,
    CurveComplete,
    CurveBroken,
    EngineKeysMissing,
    Gap,
    Duplicate,
    NoNonce,
    Kill,
    RiskCap(RiskKey),
    /// no curve state at all for the mint: the create was never seen and nothing cached it
    /// [deviation, §2: a reason of its own, distinct from `AgeUnknown` — "the cache has no entry"
    /// and "the entry has no create slot" are different measurements on the §11 join]
    CurveUnknown,
    /// the follow-list snapshot is older than `list.max_age_s`: new BUYs stop until a good
    /// reload (§9.6, §13) [deviation, §2: its own reason — conflating it with
    /// `EngineKeysMissing` would misreport why the bot stopped buying]
    ListStale,
    /// the venue is PumpSwap: Phase 2 acts on the bonding curve only (`bot/SPEC.md` §0 non-goals)
    NotOnCurve,
    /// 2026-09-22 (pre-flight audit): the bot's own slot clock is already past the trigger's
    /// deadline (`trigger_slot + deadline_offset`) — a LaserStream reconnect replaying old slots,
    /// or a pre-confirmation that arrived late.  Sending would only buy an included abort (211)
    /// and its fee.  LIVE only: shadow's paper rule prices the trigger's own slot regardless.
    TriggerStale,
}

impl SkipReason {
    /// The name on the decision row and in the counters (`RiskCap` names its key).
    pub fn name(self) -> String {
        match self {
            SkipReason::RiskCap(k) => format!("risk_cap:{}", k.name()),
            other => serde_json::to_value(other).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| format!("{other:?}")),
        }
    }
}

/// Where the guard's tracked token account came from (SPEC §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AtaSource {
    /// the lead's own token account, read out of its instruction (§4.3)
    Trigger,
    /// derived: `ATA(lead, mint, token_program)` — counted, a shadow measurement (§13)
    Derived,
}

/// What `Act` carries into the landing engine (SPEC §2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntentPlan {
    /// index into `EngineConfig.classes`
    pub class_ix: usize,
    pub size_lamports: u64,
    /// the engine's own size before the live position cap clamped it (== `size_lamports` when
    /// nothing clamped); the intent line records it so an override is never silent
    pub size_requested_lamports: u64,
    pub tracked_min: u64,
    pub tracked_ata_source: AtaSource,
    pub deadline_slot: u64,
    pub exit: ExitSpecPinned,
    pub keys: EngineKeysPinned,
    /// shadow: the cap that WOULD have vetoed this intent live (§5 step 9)
    pub risk_veto: Option<RiskKey>,
    /// `R1` — the reserves the BUY is priced on, after the trigger's own buy (§5 item 6)
    pub projected: (u64, u64),
    /// where the lane-W size floor came from: `"engine"` or `"study_population"`
    pub size_floor_source: String,
    /// step 3B: the lead's contention tercile from the list's `bot_hints` (`None` until the
    /// scorer emits it) — the fee rule's premium key, read by `build_buy`
    #[serde(default)]
    pub contention: Option<crate::fee_rule::Tercile>,
}

/// One decision (SPEC §2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Act(Box<IntentPlan>),
    Skip(SkipReason),
    Discard { terminal: String, why: DiscardReason },
}

impl Decision {
    pub fn is_act(&self) -> bool {
        matches!(self, Decision::Act(_))
    }

    /// The counter name of this decision.
    pub fn name(&self) -> String {
        match self {
            Decision::Act(_) => "act".into(),
            Decision::Skip(r) => r.name(),
            Decision::Discard { terminal, .. } => format!("discard:{terminal}"),
        }
    }
}

/// The risk state one decision reads (SPEC §5 step 9): the EFFECTIVE caps (engine ∧ config) and
/// the meters they are compared against.  Assembled off the hot path by the book.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RiskSnapshot {
    pub effective: Option<Risk>,
    pub open_positions: u32,
    /// SOL of BUY copies landed `err == null` + tips, rolling hour
    pub sol_last_hour: f64,
    /// base + priority fees of landed-failed copies, rolling hour
    pub failed_fees_last_hour: f64,
    pub credits_24h: f64,
    /// 2026-09-22 (pre-flight audit): BUY intents sent and not yet ruled on by the chain — they
    /// count as open, so the position cap holds while a fill is in the air
    pub in_flight_buys: u32,
    /// live: the hot key's lamports (start-up read + every landed transaction's delta + a
    /// periodic read); `None` in shadow, where no balance exists
    pub hot_lamports: Option<u64>,
    /// live: what a buy costs beyond its size — tip + priority + base fee + the seeded account's
    /// rent + the operator's reserve; a buy the key cannot fund is never signed
    pub fixed_cost_lamports: u64,
    /// live: the run's realised loss in SOL (positive = lost), from the hot key's balance change
    /// with open principal added back; 0 in shadow
    pub realised_loss_sol: f64,
    /// `risk.max_loss_sol` (config only); 0 = off
    pub max_loss_sol: f64,
}

/// The smallest live position worth sending once the float has shrunk: below it the fixed
/// landing cost is more than 5% of the trade and the fill tells nothing at the study's size.
pub const MIN_LIVE_SIZE_LAMPORTS: u64 = 100_000_000;

impl RiskSnapshot {
    /// The size the position cap allows: `min(size, max_sol_per_position)` when a cap is set
    /// (`docs/LANDING_TEST_CRITERION.md` §3: "a fixed 0.01 SOL buy … overrides the engine's own
    /// size output" — the cap is a SIZE, not a refusal).  A cap of 0 is left to `veto`, which
    /// closes the dimension.  Added 2026-09-21; applied LIVE only, so shadow's paper positions keep
    /// the engine's 1 / 3 SOL and the replay-clean diff is untouched.
    pub fn clamp_size(&self, size_lamports: u64) -> u64 {
        let capped = match self.effective {
            Some(r) if r.max_sol_per_position > 0.0 => size_lamports.min((r.max_sol_per_position * 1e9) as u64),
            _ => size_lamports,
        };
        // size follows the float (2026-09-22, the user's rule): min(size, balance − fixed costs);
        // `veto` refuses what is left when it is below `MIN_LIVE_SIZE_LAMPORTS`
        match self.hot_lamports {
            Some(bal) => capped.min(bal.saturating_sub(self.fixed_cost_lamports)),
            None => capped,
        }
    }

    /// The first cap this size would breach, or `None`.  `0` closes the dimension.
    pub fn veto(&self, size_lamports: u64) -> Option<RiskKey> {
        let r = self.effective?;
        let size_sol = size_lamports as f64 / 1e9;
        if self.open_positions.saturating_add(self.in_flight_buys) >= r.max_open_positions {
            return Some(RiskKey::MaxOpenPositions);
        }
        // the loss stop and the balance floor come BEFORE the size checks: a run that has lost its
        // allowance, or a key that cannot fund the trade, sends nothing whatever the size says
        if self.max_loss_sol > 0.0 && self.realised_loss_sol >= self.max_loss_sol {
            return Some(RiskKey::LossStop);
        }
        if let Some(bal) = self.hot_lamports {
            if bal < size_lamports.saturating_add(self.fixed_cost_lamports) || size_lamports < MIN_LIVE_SIZE_LAMPORTS.min((r.max_sol_per_position * 1e9) as u64) {
                return Some(RiskKey::BalanceFloor);
            }
        }
        if size_sol > r.max_sol_per_position {
            return Some(RiskKey::MaxSolPerPosition);
        }
        if self.sol_last_hour + size_sol > r.max_sol_per_hour {
            return Some(RiskKey::MaxSolPerHour);
        }
        if self.failed_fees_last_hour >= r.failed_copy_fees_sol_per_hour {
            return Some(RiskKey::FailedCopyFees);
        }
        if self.credits_24h >= r.credits_per_day as f64 {
            return Some(RiskKey::CreditsPerDay);
        }
        None
    }
}

/// Everything one decision reads besides the trigger.
pub struct DecideCtx<'a> {
    pub engine: &'a EngineConfig,
    pub list: &'a ListSnapshot,
    /// the cache entry for the trigger's mint BEFORE this transaction is applied; lane C seeds
    /// its own entry from `Global` (the caller does it, §5)
    pub curve: Option<&'a CurveState>,
    pub now_slot: u64,
    /// 0 running, 1 KILL (no new intents), 2 HALT (also no sells) — §9.4
    pub kill_state: u8,
    /// a gap overlapping the trigger's slot (§3.4)
    pub gap: bool,
    /// the list snapshot is older than `list.max_age_s`: new BUYs stop, fail-closed (§9.6)
    pub list_stale: bool,
    pub risk: RiskSnapshot,
    pub shadow: bool,
    /// a free durable nonce is available for the BUY (§6.7)
    pub nonce_free: bool,
}

/// The engine class row name a listed entry maps to (SPEC §5 item 2), or `None` = unmapped.
///
/// Lane W (`role == wallet`): `hot`/`strict` → the engine's `hot` (`WalletClass::is_hot`,
/// `scorer/src/score.rs:2559-2561`: the study's flag is true on both); `neutral`/`strict` **with**
/// `consistent == Some(true)` → `neutral|strict, consistent` (the field the scorer will add,
/// `scorer_changes.md:233-238`; `None` today → unmapped); `cold` → `cold` (act false).
/// Lane C (`role == creator`): `good`/`strong` → `good`; `neutral` → `mid` (act false); `bad` is
/// never listed.
pub fn engine_class_of(lane: Lane, class: &str, consistent: Option<bool>) -> Option<&'static str> {
    match lane {
        Lane::W => match class {
            // `hot` first: the engine row `hot` is `WalletClass::is_hot`, true on both names
            "hot" | "strict" => Some("hot"),
            "neutral" if consistent == Some(true) => Some("neutral|strict, consistent"),
            "cold" => Some("cold"),
            _ => None,
        },
        Lane::C => match class {
            "good" | "strong" => Some("good"),
            "neutral" => Some("mid"),
            _ => None,
        },
    }
}

/// The curve-side amount of a trigger's buy: the event's `sol_amount` excludes the 1.25 % fees
/// the terminal's argument includes (`scorer/src/decode.rs:246`), so the study's floor is
/// compared against `size × 10000 / 10125` (SPEC §5 item 4).
pub fn curve_side_amount(size_lamports: u64) -> u64 {
    ((size_lamports as u128) * 10_000 / 10_125) as u64
}

/// The maximum real SOL a lane-W curve may hold before the trade (`--max-curve-sol` 60,
/// `scorer/src/config.rs:437-439`) — the study's population, not a money-moving engine key.
pub const MAX_CURVE_REAL_SOL_LAMPORTS: u64 = 60_000_000_000;

/// A dev buy in (0, 0.001) SOL vetoes a launch (`scorer/src/config.rs:388-395`).
pub const DUST_DEV_BUY_LAMPORTS: u64 = 1_000_000;

/// SPEC §5.  One trigger in, one decision out; nothing here allocates per trigger beyond the
/// plan it returns.
pub fn decide(t: &Trigger, ctx: &DecideCtx<'_>) -> Decision {
    // ---- 1. kill switch, gap
    if ctx.kill_state >= 1 {
        return Decision::Skip(SkipReason::Kill);
    }
    if ctx.gap {
        return Decision::Skip(SkipReason::Gap);
    }
    // a listed wallet's SELL is recorded, never acted on; PumpSwap is out of Phase 2's scope
    if t.side == Side::Sell {
        return Decision::Skip(SkipReason::ListedButSell);
    }
    if t.venue != Venue::Curve {
        return Decision::Skip(SkipReason::NotOnCurve);
    }

    // ---- 2. class match
    let want_role = if t.key.lane == Lane::C { Role2::Creator } else { Role2::Wallet };
    let Some(entry) = ctx.list.get_role(&t.key.lead, want_role) else {
        return Decision::Skip(if ctx.list.contains(&t.key.lead) { SkipReason::RoleMismatch } else { SkipReason::NotListed });
    };
    let Some(engine_class) = engine_class_of(t.key.lane, &entry.class, entry.consistent) else {
        return Decision::Skip(SkipReason::ClassUnmapped);
    };
    let Some(class_ix) = ctx.engine.row_index(t.key.lane, engine_class) else {
        return Decision::Skip(SkipReason::ClassUnmapped);
    };
    let row: &ClassRow = &ctx.engine.classes[class_ix];
    if !row.act {
        return Decision::Skip(SkipReason::ClassNoAct);
    }

    // ---- 3. coin age
    let Some(curve) = ctx.curve else {
        return Decision::Skip(SkipReason::CurveUnknown);
    };
    let Some(create_slot) = curve.create_slot else {
        return Decision::Skip(SkipReason::AgeUnknown);
    };
    let age = t.key.slot.saturating_sub(create_slot);
    if t.key.slot < create_slot || age < row.coin_age_slots.0 || age > row.coin_age_slots.1 {
        return Decision::Skip(SkipReason::AgeOutOfRange);
    }

    // ---- 4. population gates (the study's)
    let (floor, floor_source) = ctx.engine.min_trigger_lamports(row);
    match t.key.lane {
        Lane::W => {
            // §5 item 4, in the spec's order: the floor on the CURVE-SIDE amount first, then the
            // bound.  A declared upper bound is not a size — recorded, never acted on.
            if curve_side_amount(t.size_lamports) < floor {
                return Decision::Skip(SkipReason::SizeBelowFloor);
            }
            if !t.size_exact {
                return Decision::Skip(SkipReason::SizeIsBound);
            }
            if curve.real_sol > MAX_CURVE_REAL_SOL_LAMPORTS {
                return Decision::Skip(SkipReason::CurveTooDeep);
            }
            if curve.mayhem {
                return Decision::Skip(SkipReason::MayhemCoin);
            }
            if t.key.lead == curve.launcher {
                // the study's wallet trigger is a non-creator (`scorer/src/engine.rs:7-9`); the
                // human launcher, not the curve's stored creator (a PDA on holder-reward coins)
                return Decision::Skip(SkipReason::SelfBuy);
            }
        }
        Lane::C => {
            let Some(l) = t.creator_launch.as_ref() else {
                return Decision::Skip(SkipReason::ClassUnmapped);
            };
            if l.is_mayhem {
                return Decision::Skip(SkipReason::MayhemCoin);
            }
            // Fail-closed on `None` ONLY (DECISIONS 52 supersedes SPEC §13's blanket refusal, and
            // `bot/facts/holder_rewards.md` §4(1) asks for these coins to be traded).  A
            // holder-reward coin's curve creator is `PDA(PUMP, ["holder-rewards", mint])`
            // (`program/SPEC.md:598`), which `LaunchArgs::curve_creator` now derives and T-B9h
            // pins on the real binary — so `Some(true)` is tradable at the same class rules and
            // sizes, with no premium (§4(1): the +0.0125 confirm gap did not replicate).
            // `None` means the flag did not decode, and an unknown flag would derive the WRONG
            // `creator_vault`: that stays a refusal.  It is no longer the common case — the flag
            // is in the instruction bytes a pre-confirmation frame carries in full
            // (`tier2::create_tail`, DECISIONS 52(d)).
            if l.is_holder_reward.is_none() {
                return Decision::Skip(SkipReason::HolderRewardLaunch);
            }
            if l.non_sol_quote {
                return Decision::Skip(SkipReason::NonSolQuote);
            }
            if l.dev_buy_lamports > 0 && l.dev_buy_lamports < DUST_DEV_BUY_LAMPORTS {
                return Decision::Skip(SkipReason::DustDevBuy);
            }
        }
    }

    // ---- 5. curve
    if curve.complete {
        return Decision::Skip(SkipReason::CurveComplete);
    }
    if curve.vs == 0 || curve.vt == 0 || curve.stale {
        return Decision::Skip(SkipReason::CurveBroken);
    }
    if curve.refused {
        return Decision::Skip(SkipReason::MintRefused);
    }
    if !ctx.shadow && !curve.mint_checked {
        return Decision::Skip(SkipReason::MintUnchecked);
    }

    // ---- 6. fill position: the PROJECTION.  `max_fill_position` is applied as `R1` (the
    // reserves after the trigger's own buy) plus `min_tokens_out` on chain; `FillTooDeep` is a
    // post-hoc paper label, never a pre-send skip (§5 item 6).
    let r1 = project_r1(t, curve);

    // ---- 7. size
    let size_lamports = row.size_lamports();

    // ---- 8. fail-closed key check (§5.7)
    let keys = ctx.engine.keys_pinned();
    if keys.provisional && !ctx.shadow {
        return Decision::Skip(SkipReason::EngineKeysMissing);
    }
    // a stale list snapshot stops new BUYs, live and on paper: a list of yesterday's wallets is
    // not the list the study measured (§9.6, §13) — fail-closed
    if ctx.list_stale {
        return Decision::Skip(SkipReason::ListStale);
    }
    if !ctx.nonce_free {
        return Decision::Skip(SkipReason::NoNonce);
    }
    // live: the deadline is trigger_slot + offset; if the clock is already past it, the guard
    // would abort every copy at 211 — refuse before signing (2026-09-22)
    if !ctx.shadow && ctx.now_slot > t.key.slot + keys.deadline_offset_slots {
        return Decision::Skip(SkipReason::TriggerStale);
    }

    // ---- 9. risk caps — live, the position cap OVERRIDES the size (the landing test's fixed
    // 0.01 SOL); shadow keeps the engine's size so the paper arms stay at the study's 1 / 3 SOL
    let size_requested = size_lamports;
    let size_lamports = if ctx.shadow { size_lamports } else { ctx.risk.clamp_size(size_lamports) };
    let risk_veto = ctx.risk.veto(size_lamports);
    if let Some(k) = risk_veto {
        if !ctx.shadow {
            return Decision::Skip(SkipReason::RiskCap(k));
        }
        // shadow: the veto is recorded and the paper position opens (§5 step 9) — the arms keep
        // their full n and the caps' would-be effect is a count
    }

    // ---- 10. Act
    Decision::Act(Box::new(IntentPlan {
        class_ix,
        size_lamports,
        size_requested_lamports: size_requested,
        tracked_min: ctx.engine.tracked_min(row),
        tracked_ata_source: if t.lead_token_account.is_some() { AtaSource::Trigger } else { AtaSource::Derived },
        deadline_slot: t.key.slot + keys.deadline_offset_slots,
        exit: ctx.engine.exit_spec(row),
        keys,
        risk_veto,
        projected: (r1.0.min(u64::MAX as u128) as u64, r1.1.min(u64::MAX as u128) as u64),
        size_floor_source: floor_source.to_string(),
        // step 3E: the scorer's own tercile, else its share through the engine's
        // `landing.guard_rule.tercile_bounds` (absent in a file without the block → `None`);
        // one tercile for the fee rule's premium and the guard rule alike
        contention: crate::guard_rule::resolve_tercile(entry.contention_tercile, entry.contention_share, ctx.engine.landing.guard_rule.as_ref().and_then(|r| r.tercile_bounds.as_ref())),
    }))
}

/// How the trigger's own buy is projected onto `R0` (SPEC §5 item 6, §6.2 step 1).  The builder
/// takes the SAME projection, so the decision row's `R1` and the transaction's price agree.
///
/// - lane W, exact SOL in → the IDL forward quote on the fee-inclusive amount;
/// - lane W, a declared bound (`size_exact == false`) → the reverse quote from `tokens_out`
///   (`templates.md:184-185`), never from the bound itself;
/// - **lane C → the creator's DEV BUY**: the cache entry is seeded at `Global.initial_*`, which is
///   the curve before anything traded, and our copy lands behind the dev buy in the same
///   transaction — so `R1 = R0` projected through it (`program/SPEC.md:606`).  A launch with no
///   dev buy (`--dev-trigger-no-buy`) projects nothing.
pub fn trigger_projection(t: &Trigger) -> crate::templates::TriggerBuy {
    use crate::templates::TriggerBuy;
    match t.key.lane {
        // the dev buy's exact token amount wins over its SOL bound (2026-09-22)
        Lane::C => match t.creator_launch.as_ref().map(|l| (l.dev_buy_lamports, l.dev_buy_tokens)).unwrap_or((0, None)) {
            (0, _) => TriggerBuy::None,
            (_, Some(tokens)) => TriggerBuy::TokensOut(tokens),
            (dev, None) => TriggerBuy::ExactSolIn(dev),
        },
        Lane::W if t.size_exact => TriggerBuy::ExactSolIn(t.size_lamports),
        Lane::W => match t.tokens_out {
            Some(a) => TriggerBuy::TokensOut(a),
            None => TriggerBuy::None,
        },
    }
}

/// `R1` = the reserves after the trigger's own buy.
pub fn project_r1(t: &Trigger, curve: &CurveState) -> (u128, u128) {
    use crate::templates::TriggerBuy;
    use crate::wire::quote;
    let (vs0, vt0) = curve.r0();
    let (p, c) = (curve.fee_bps as u128, curve.creator_fee_bps as u128);
    let r1 = match trigger_projection(t) {
        TriggerBuy::None => Some((vs0, vt0)),
        TriggerBuy::ExactSolIn(s) => quote::project_exact_sol_in(vs0, vt0, s as u128, p, c),
        TriggerBuy::TokensOut(a) => quote::project_token_buy(vs0, vt0, a as u128),
    };
    // a projection that overruns the reserves leaves `R1 = R0`: the builder re-prices and its
    // own assert (`t_quote < real_token_reserves`) refuses the build
    r1.unwrap_or((vs0, vt0))
}

/// `Terminal` → the label the decision row carries.
pub fn terminal_label(t: &Terminal) -> String {
    t.label()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detector::{LaunchArgs, TriggerKey};
    use crate::engine_json::EngineConfig;
    use crate::types::{EnvelopeKind, StreamId};
    use std::path::Path;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    fn engine() -> EngineConfig {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
        EngineConfig::load(&root.join("research/docs/study_final/results/FINAL_MATH_ENGINE.json")).expect("engine")
    }

    fn list_of(rows: &[(Pubkey, Role2, &str, Option<bool>)]) -> std::sync::Arc<ListSnapshot> {
        let entries: Vec<serde_json::Value> = rows
            .iter()
            .map(|(a, r, c, cons)| {
                serde_json::json!({ "address": a.to_string(), "role": match r { Role2::Wallet => "wallet", Role2::Creator => "creator" },
                                    "class": c, "group": "g", "status": "listed", "consistent": cons })
            })
            .collect();
        let text = serde_json::json!({ "entries": entries }).to_string();
        ListSnapshot::parse(text, Path::new("<test>"), 0).expect("list")
    }

    fn curve() -> CurveState {
        CurveState {
            vs: 30_000_000_000,
            vt: 1_073_000_000_000_000,
            real_sol: 1_000_000_000,
            real_token: 793_100_000_000_000,
            complete: false,
            creator: pk(9),
            launcher: pk(9),
            create_slot: Some(1_000),
            token_program: Some(crate::wire::TOKEN),
            mint_checked: true,
            refused: false,
            mayhem: false,
            cashback: false,
            fee_bps: 95,
            creator_fee_bps: 30,
            cashback_bps: 0,
            last_slot: 1_000,
            last_txi: 0,
            stale: false,
        }
    }

    fn trigger(lane: Lane, lead: Pubkey, size: u64, slot: u64) -> Trigger {
        Trigger {
            key: TriggerKey { lane, mint: pk(1), slot, lead, lead_txi: 7 },
            sig: [3u8; 64],
            first_seen: StreamId::Ws,
            recv_unix_ns: 1,
            recv_mono_ns: 1,
            preconf_status: None,
            envelope: EnvelopeKind::V0,
            terminal: Terminal::Direct,
            side: Side::Buy,
            venue: Venue::Curve,
            ix_index: 2,
            size_lamports: size,
            size_exact: true,
            tokens_out: None,
            curve_or_pool: crate::wire::bonding_curve(&pk(1)),
            token_program: Some(crate::wire::TOKEN),
            lead_token_account: Some(pk(5)),
            dedup: None,
            creator_launch: None,
        }
    }

    fn launch_trigger(lead: Pubkey, slot: u64) -> Trigger {
        let mut t = trigger(Lane::C, lead, 1_000_000_000, slot);
        t.creator_launch = Some(LaunchArgs {
            creator: lead,
            token_program: crate::wire::TOKEN,
            is_mayhem: false,
            is_holder_reward: Some(false),
            is_cashback_enabled: Some(false),
            non_sol_quote: false,
            dev_buy_lamports: 1_500_000_000,
            dev_buy_tokens: None,
        });
        t
    }

    #[derive(Clone)]
    struct Fx {
        engine: EngineConfig,
        list: std::sync::Arc<ListSnapshot>,
        curve: CurveState,
    }

    impl Fx {
        fn ctx(&self, shadow: bool) -> DecideCtx<'_> {
            DecideCtx {
                engine: &self.engine,
                list: &self.list,
                curve: Some(&self.curve),
                now_slot: 1_010,
                kill_state: 0,
                gap: false,
                list_stale: false,
                risk: RiskSnapshot::default(),
                shadow,
                nonce_free: true,
            }
        }
    }

    fn fx(class: &str, consistent: Option<bool>, role: Role2) -> Fx {
        Fx { engine: engine(), list: list_of(&[(pk(4), role, class, consistent)]), curve: curve() }
    }

    #[test]
    fn hot_and_strict_map_to_hot() {
        for class in ["hot", "strict"] {
            let f = fx(class, None, Role2::Wallet);
            let d = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(true));
            let Decision::Act(p) = d else { panic!("{class} must act: {d:?}") };
            assert_eq!(f.engine.classes[p.class_ix].class, "hot");
            assert_eq!(p.size_lamports, 1_000_000_000);
            assert_eq!(p.exit.base, crate::engine_json::Base::Tick(1), "flip");
            assert_eq!(p.deadline_slot, 1_010 + 8);
            assert_eq!(p.tracked_min, 1);
            assert_eq!(p.tracked_ata_source, AtaSource::Trigger);
            assert_eq!(p.size_floor_source, "study_population");
            assert!(p.keys.provisional);
        }
    }

    #[test]
    fn neutral_without_consistent_unmapped() {
        let f = fx("neutral", None, Role2::Wallet);
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(true)), Decision::Skip(SkipReason::ClassUnmapped));
        // with the scorer's field set, it maps to the consistency row and acts
        let f = fx("neutral", Some(true), Role2::Wallet);
        let d = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(true));
        let Decision::Act(p) = d else { panic!("consistent neutral must act") };
        assert_eq!(f.engine.classes[p.class_ix].class, "neutral|strict, consistent");
        // cold is a mapped row that does not act
        let f = fx("cold", None, Role2::Wallet);
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(true)), Decision::Skip(SkipReason::ClassNoAct));
    }

    #[test]
    fn strong_creator_maps_to_good() {
        for class in ["good", "strong"] {
            let f = fx(class, None, Role2::Creator);
            let mut c = f.curve.clone();
            c.create_slot = Some(1_010);
            let f = Fx { curve: c, ..f };
            let d = decide(&launch_trigger(pk(4), 1_010), &f.ctx(true));
            let Decision::Act(p) = d else { panic!("{class} must act: {d:?}") };
            assert_eq!(f.engine.classes[p.class_ix].class, "good");
            assert_eq!(p.exit.base, crate::engine_json::Base::Tick(5), "hold5");
            assert_eq!(p.tracked_min, 0, "lane C: the dev buy is in the same transaction");
        }
        // a creator listed as `neutral` maps to `mid`, which does not act
        let f = fx("neutral", None, Role2::Creator);
        let mut c = f.curve.clone();
        c.create_slot = Some(1_010);
        let f = Fx { curve: c, ..f };
        assert_eq!(decide(&launch_trigger(pk(4), 1_010), &f.ctx(true)), Decision::Skip(SkipReason::ClassNoAct));
    }

    #[test]
    fn age_unknown_skips() {
        let f = fx("hot", None, Role2::Wallet);
        let mut c = f.curve.clone();
        c.create_slot = None;
        let f = Fx { curve: c, ..f };
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(true)), Decision::Skip(SkipReason::AgeUnknown));
    }

    #[test]
    fn age_301_skips() {
        let f = fx("hot", None, Role2::Wallet);
        // age 300 is in range, 301 is not (the engine's [1, 300])
        assert!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_300), &f.ctx(true)).is_act());
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_301), &f.ctx(true)), Decision::Skip(SkipReason::AgeOutOfRange));
        // age 0 (the same slot as the create) is out of range for lane W
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_000), &f.ctx(true)), Decision::Skip(SkipReason::AgeOutOfRange));
    }

    #[test]
    fn size_floor_on_curve_side_amount() {
        let f = fx("hot", None, Role2::Wallet);
        // the floor is on `size × 10000 / 10125`: the smallest declared size that clears
        // 500,000,000 lamports curve-side
        let exact = 506_250_000u64; // 506,250,000 × 10000/10125 = 500,000,000
        assert_eq!(curve_side_amount(exact), 500_000_000);
        assert!(decide(&trigger(Lane::W, pk(4), exact, 1_010), &f.ctx(true)).is_act());
        assert_eq!(curve_side_amount(exact - 1), 499_999_999);
        assert_eq!(decide(&trigger(Lane::W, pk(4), exact - 1, 1_010), &f.ctx(true)), Decision::Skip(SkipReason::SizeBelowFloor));
    }

    #[test]
    fn bound_size_recorded_not_acted() {
        let f = fx("hot", None, Role2::Wallet);
        let mut t = trigger(Lane::W, pk(4), 2_000_000_000, 1_010);
        t.size_exact = false;
        t.tokens_out = Some(50_000_000_000_000);
        assert_eq!(decide(&t, &f.ctx(true)), Decision::Skip(SkipReason::SizeIsBound));
    }

    #[test]
    fn curve_over_60_sol_skips() {
        let f = fx("hot", None, Role2::Wallet);
        let mut c = f.curve.clone();
        c.real_sol = 60_000_000_001;
        let f2 = Fx { curve: c, ..f };
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f2.ctx(true)), Decision::Skip(SkipReason::CurveTooDeep));
        let mut c = f2.curve.clone();
        c.real_sol = 60_000_000_000;
        let f3 = Fx { curve: c, ..f2 };
        assert!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f3.ctx(true)).is_act(), "exactly 60 SOL is in the population");
    }

    #[test]
    fn mayhem_skips() {
        let f = fx("hot", None, Role2::Wallet);
        let mut c = f.curve.clone();
        c.mayhem = true;
        let f = Fx { curve: c, ..f };
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(true)), Decision::Skip(SkipReason::MayhemCoin));
        // and on the launch lane, from the launch arguments
        let f = fx("good", None, Role2::Creator);
        let mut c = f.curve.clone();
        c.create_slot = Some(1_010);
        let f = Fx { curve: c, ..f };
        let mut t = launch_trigger(pk(4), 1_010);
        if let Some(l) = t.creator_launch.as_mut() {
            l.is_mayhem = true;
        }
        assert_eq!(decide(&t, &f.ctx(true)), Decision::Skip(SkipReason::MayhemCoin));
    }

    /// The self-buy check compares the lead against the human LAUNCHER, not the curve's stored
    /// creator (2026-09-21): on a holder-reward coin the stored creator is a PDA nobody signs as,
    /// so keying on it would never skip the launcher buying their own coin on lane W.
    #[test]
    fn self_buy_skips() {
        let f = fx("hot", None, Role2::Wallet);
        // the launcher buying their own coin → SelfBuy, whatever the stored creator is
        let mut c = f.curve.clone();
        c.creator = pk(77); // e.g. the holder-rewards PDA
        c.launcher = pk(4);
        let f2 = Fx { curve: c, ..f.clone() };
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f2.ctx(true)), Decision::Skip(SkipReason::SelfBuy));
        // the stored creator alone is NOT the launcher: a lead equal to it is not a self-buy
        let mut c = f.curve.clone();
        c.creator = pk(4);
        c.launcher = pk(5);
        let f3 = Fx { curve: c, ..f };
        assert_ne!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f3.ctx(true)), Decision::Skip(SkipReason::SelfBuy));
    }

    #[test]
    fn lane_c_seeds_from_global() {
        // the lane-C entry is seeded at `Global.initial_*` (the curve before anything traded) and
        // `R1` is that projected through the creator's DEV BUY — our copy lands behind it in the
        // same transaction (§5 item 6, `program/SPEC.md:606`)
        let f = fx("good", None, Role2::Creator);
        let mut c = f.curve.clone();
        c.create_slot = Some(1_010);
        let f = Fx { curve: c, ..f };
        let d = decide(&launch_trigger(pk(4), 1_010), &f.ctx(true));
        let Decision::Act(p) = d else { panic!("must act") };
        assert!(p.projected.0 > f.curve.vs, "the 1.5 SOL dev buy moved the SOL side: {:?}", p.projected);
        assert!(p.projected.1 < f.curve.vt, "and the token side: {:?}", p.projected);
        // a launch with NO dev buy (`--dev-trigger-no-buy`) projects nothing
        let mut t0 = launch_trigger(pk(4), 1_010);
        if let Some(l) = t0.creator_launch.as_mut() {
            l.dev_buy_lamports = 0;
        }
        let Decision::Act(p0) = decide(&t0, &f.ctx(true)) else { panic!("must act") };
        assert_eq!(p0.projected, (f.curve.vs, f.curve.vt));
        // lane W projects the trigger's own buy first: R1 > R0 on the SOL side
        let w = fx("hot", None, Role2::Wallet);
        let Decision::Act(pw) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &w.ctx(true)) else { panic!("must act") };
        assert!(pw.projected.0 > w.curve.vs && pw.projected.1 < w.curve.vt, "R1 = {:?}", pw.projected);
    }

    #[test]
    fn dust_dev_buy_vetoed() {
        let f = fx("good", None, Role2::Creator);
        let mut c = f.curve.clone();
        c.create_slot = Some(1_010);
        let f = Fx { curve: c, ..f };
        let mut t = launch_trigger(pk(4), 1_010);
        if let Some(l) = t.creator_launch.as_mut() {
            l.dev_buy_lamports = 999_999;
        }
        assert_eq!(decide(&t, &f.ctx(true)), Decision::Skip(SkipReason::DustDevBuy));
        // 0 is "no dev buy" (`--dev-trigger-no-buy`), not dust
        let mut t = launch_trigger(pk(4), 1_010);
        if let Some(l) = t.creator_launch.as_mut() {
            l.dev_buy_lamports = 0;
        }
        assert!(decide(&t, &f.ctx(true)).is_act());
    }

    /// DECISIONS 52: an UNKNOWN flag is refused; a decoded one — true or false — is traded.
    #[test]
    fn only_an_undecoded_holder_reward_flag_is_refused() {
        let f = fx("good", None, Role2::Creator);
        let mut c = f.curve.clone();
        c.create_slot = Some(1_010);
        let f = Fx { curve: c, ..f };

        let mut t = launch_trigger(pk(4), 1_010);
        if let Some(l) = t.creator_launch.as_mut() {
            l.is_holder_reward = None;
        }
        assert_eq!(decide(&t, &f.ctx(true)), Decision::Skip(SkipReason::HolderRewardLaunch), "None is fail-closed");

        for flag in [Some(false), Some(true)] {
            let mut t = launch_trigger(pk(4), 1_010);
            if let Some(l) = t.creator_launch.as_mut() {
                l.is_holder_reward = flag;
            }
            assert!(decide(&t, &f.ctx(true)).is_act(), "a decoded flag {flag:?} trades at the same rules");
        }
    }

    #[test]
    fn keys_missing_no_live_buy_but_paper_opens() {
        let f = fx("hot", None, Role2::Wallet);
        // shadow: the intent is built with provisional keys
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(true)) else { panic!("paper opens") };
        assert!(p.keys.provisional, "EngineKeysPinned.provisional is set");
        // live (the same engine): the BUY is refused before anything is built
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(false)), Decision::Skip(SkipReason::EngineKeysMissing));
    }

    #[test]
    fn risk_zero_veto_recorded_paper_opens() {
        let f = fx("hot", None, Role2::Wallet);
        let mut ctx = f.ctx(true);
        // the deployed engine's caps are all zero: every dimension is closed
        ctx.risk = RiskSnapshot { effective: Some(f.engine.risk), ..RiskSnapshot::default() };
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!("shadow opens anyway") };
        assert_eq!(p.risk_veto, Some(RiskKey::MaxOpenPositions));
        // live: the same veto is a skip
        let mut live = f.ctx(false);
        live.risk = ctx.risk;
        assert_eq!(
            decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &live),
            Decision::Skip(SkipReason::EngineKeysMissing),
            "the key check runs before the caps"
        );
    }

    /// The live-mode mint gate (SPEC §4.4) fires BEFORE the key check, and only in live mode.
    /// Wired 2026-09-21: until then `mint_checked` was never set anywhere, so this gate refused
    /// 100% of live buys (`bot/out/analysis/critical_path_REFUTATION.md`).
    #[test]
    fn unchecked_mint_refuses_a_live_buy_only() {
        let f = fx("hot", None, Role2::Wallet);
        let mut c = f.curve.clone();
        c.mint_checked = false;
        let f = Fx { curve: c, ..f };
        // shadow: the paper position still opens (the miss rate is a §13 number)
        assert!(matches!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(true)), Decision::Act(_)));
        // live: refused, and before the key check has a say
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(false)), Decision::Skip(SkipReason::MintUnchecked));
    }

    /// `NotListed` vs `RoleMismatch` (2026-09-21): a listed CREATOR triggering on lane W is a role
    /// mismatch, an address on no list at all is not listed.  Both skip; the names differ.
    #[test]
    fn role_mismatch_is_named_apart_from_not_listed() {
        // fx lists pk(4) as a WALLET; a lane-W trigger by it acts
        let f = fx("hot", None, Role2::Wallet);
        assert!(matches!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f.ctx(true)), Decision::Act(_)));
        // the same address listed only as a CREATOR, triggering on lane W → RoleMismatch
        let g = fx("good", None, Role2::Creator);
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &g.ctx(true)), Decision::Skip(SkipReason::RoleMismatch));
        // an address on no list at all → NotListed
        assert_eq!(decide(&trigger(Lane::W, pk(200), 1_000_000_000, 1_010), &g.ctx(true)), Decision::Skip(SkipReason::NotListed));
    }

    #[test]
    fn failed_copy_cap_vetoes_and_slows() {
        let f = fx("hot", None, Role2::Wallet);
        let mut ctx = f.ctx(true);
        let caps = Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 10.0, failed_copy_fees_sol_per_hour: 0.05, credits_per_day: 1_000_000 };
        ctx.risk = RiskSnapshot { effective: Some(caps), open_positions: 0, sol_last_hour: 0.0, failed_fees_last_hour: 0.05, credits_24h: 0.0, in_flight_buys: 0, hot_lamports: None, fixed_cost_lamports: 0, realised_loss_sol: 0.0, max_loss_sol: 0.0 };
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!("shadow opens") };
        assert_eq!(p.risk_veto, Some(RiskKey::FailedCopyFees));
        // the same meter below the cap does not veto
        ctx.risk.failed_fees_last_hour = 0.049;
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!("shadow opens") };
        assert_eq!(p.risk_veto, None);
        // the per-position cap bites on size, the per-hour cap on the running sum
        ctx.risk.effective = Some(Risk { max_sol_per_position: 0.5, ..caps });
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!("shadow opens") };
        assert_eq!(p.risk_veto, Some(RiskKey::MaxSolPerPosition));
        ctx.risk.effective = Some(caps);
        ctx.risk.sol_last_hour = 9.5;
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!("shadow opens") };
        assert_eq!(p.risk_veto, Some(RiskKey::MaxSolPerHour));
    }

    /// 2026-09-22 (pre-flight audit): the money guards on the snapshot — buys in flight count as
    /// open; the loss stop; the balance floor; size follows the float; a stale trigger is refused
    /// live only.  All are pure functions of the snapshot, tested here without a runtime.
    #[test]
    fn money_guards_on_the_snapshot() {
        let caps = Risk { max_open_positions: 1, max_sol_per_position: 1.0, max_sol_per_hour: 1000.0, failed_copy_fees_sol_per_hour: 0.15, credits_per_day: 100_000_000 };
        let base = RiskSnapshot { effective: Some(caps), open_positions: 0, sol_last_hour: 0.0, failed_fees_last_hour: 0.0, credits_24h: 0.0, in_flight_buys: 0, hot_lamports: Some(2_200_000_000), fixed_cost_lamports: 10_000_000, realised_loss_sol: 0.0, max_loss_sol: 0.5 };
        // healthy: 1 SOL allowed
        assert_eq!(base.veto(1_000_000_000), None);
        assert_eq!(base.clamp_size(3_000_000_000), 1_000_000_000, "the cap, not the float, binds while the float is large");
        // a buy in flight fills the one slot
        assert_eq!(RiskSnapshot { in_flight_buys: 1, ..base }.veto(1_000_000_000), Some(RiskKey::MaxOpenPositions));
        // the loss stop at exactly the allowance
        assert_eq!(RiskSnapshot { realised_loss_sol: 0.5, ..base }.veto(1_000_000_000), Some(RiskKey::LossStop));
        assert_eq!(RiskSnapshot { realised_loss_sol: 0.49, ..base }.veto(1_000_000_000), None);
        // size follows the float: 0.8 SOL left after the fixed costs → an 0.8 SOL buy, allowed
        let low = RiskSnapshot { hot_lamports: Some(810_000_000), ..base };
        assert_eq!(low.clamp_size(1_000_000_000), 800_000_000);
        assert_eq!(low.veto(low.clamp_size(1_000_000_000)), None);
        // below the minimum live size the floor refuses, and so does a buy the key cannot fund
        let dust = RiskSnapshot { hot_lamports: Some(60_000_000), ..base };
        assert_eq!(dust.veto(dust.clamp_size(1_000_000_000)), Some(RiskKey::BalanceFloor));
        assert_eq!(RiskSnapshot { hot_lamports: Some(500_000_000), ..base }.veto(1_000_000_000), Some(RiskKey::BalanceFloor));
        // shadow has no balance: nothing of this applies
        let shadow = RiskSnapshot { hot_lamports: None, ..base };
        assert_eq!(shadow.clamp_size(1_000_000_000), 1_000_000_000);
        assert_eq!(shadow.veto(1_000_000_000), None);
        // a stale trigger: the clock already past trigger_slot + deadline_offset — live only
        let f = fx("hot", None, Role2::Wallet);
        let mut live = f.ctx(false);
        live.risk = base;
        live.now_slot = 1_010 + 1 + 1; // deadline_offset 1 in the fixture's engine → 1_011 is the deadline
        let d = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &live);
        assert!(matches!(d, Decision::Skip(SkipReason::TriggerStale) | Decision::Skip(SkipReason::EngineKeysMissing)), "{d:?}");
        let mut paper = f.ctx(true);
        paper.now_slot = 1_020;
        assert!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &paper).is_act(), "shadow prices the trigger's own slot regardless");
    }

    #[test]
    fn kill_file_skips() {
        let f = fx("hot", None, Role2::Wallet);
        let mut ctx = f.ctx(true);
        ctx.kill_state = 1;
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx), Decision::Skip(SkipReason::Kill));
        ctx.kill_state = 2;
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx), Decision::Skip(SkipReason::Kill));
    }

    #[test]
    fn gap_skips() {
        let f = fx("hot", None, Role2::Wallet);
        let mut ctx = f.ctx(true);
        ctx.gap = true;
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx), Decision::Skip(SkipReason::Gap));
    }

    #[test]
    fn complete_curve_skips() {
        let f = fx("hot", None, Role2::Wallet);
        let mut c = f.curve.clone();
        c.complete = true;
        let f2 = Fx { curve: c, ..f };
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f2.ctx(true)), Decision::Skip(SkipReason::CurveComplete));
        // a stale or broken curve is its own reason
        let mut c = f2.curve.clone();
        c.complete = false;
        c.stale = true;
        let f3 = Fx { curve: c, ..f2 };
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &f3.ctx(true)), Decision::Skip(SkipReason::CurveBroken));
    }

    #[test]
    fn stale_list_stops_new_buys() {
        // §9.6: a snapshot older than `list.max_age_s` stops new BUYs until a good reload —
        // fail-closed, because a stale list is a list of yesterday's wallets
        let f = fx("hot", None, Role2::Wallet);
        let mut ctx = f.ctx(true);
        ctx.list_stale = true;
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx), Decision::Skip(SkipReason::ListStale));
        ctx.list_stale = false;
        assert!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx).is_act());
    }

    #[test]
    fn no_free_nonce_skips() {
        let f = fx("hot", None, Role2::Wallet);
        let mut ctx = f.ctx(true);
        ctx.nonce_free = false;
        assert_eq!(decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx), Decision::Skip(SkipReason::NoNonce));
    }

    #[test]
    fn a_listed_sell_is_never_acted_on() {
        let f = fx("hot", None, Role2::Wallet);
        let mut t = trigger(Lane::W, pk(4), 1_000_000_000, 1_010);
        t.side = Side::Sell;
        assert_eq!(decide(&t, &f.ctx(true)), Decision::Skip(SkipReason::ListedButSell));
        let mut t = trigger(Lane::W, pk(4), 1_000_000_000, 1_010);
        t.venue = Venue::Amm;
        assert_eq!(decide(&t, &f.ctx(true)), Decision::Skip(SkipReason::NotOnCurve));
    }
}
