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
//!   9. one position per coin (`mint_held`, live and shadow alike — review batch 8b), then the
//!      risk caps (shadow: recorded, the paper position opens anyway)
//!  10. `Act(IntentPlan)`
//!
//! Steps 1–5 are one function, `admit` (review batch 10, 2026-10-04): `decide` runs it with the
//! row's age window enforced and goes on to 6–10; `age_out` — PAPER ONLY, `paper.age_out` — runs
//! the same gates with the age passed, to say whether a lane-W trigger was skipped for the
//! coin's age alone.  `decide` reads nothing of `age_out`.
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
    /// 2026-09-22 (pre-flight audit): the bot's own slot clock has already reached the trigger's
    /// deadline (`trigger_slot + deadline_offset`; review L3, 2026-10-03: "reached", the slot the
    /// build refuses) — a LaserStream reconnect replaying old slots, or a pre-confirmation that
    /// arrived late.  Sending would only buy an included abort (211) and its fee.  LIVE only:
    /// shadow's paper rule prices the trigger's own slot regardless.
    TriggerStale,
    /// Review batch 8b (2026-10-04): the coin already carries `risk.max_positions_per_mint`
    /// (default 1) positions of ours — open, selling, or a BUY in flight.  With one position
    /// allowed the cap itself kept a second buy of a held coin out; with three nothing did.  The
    /// study valued each trigger alone, and two of our positions in one coin would land behind
    /// each other and sell into each other.  Live and shadow alike (a skip, not a recorded veto).
    MintHeld,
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
    /// SOL charged by the BUYs of the rolling hour: each intent's size plus its costliest single
    /// copy — one nonce, one landing (`runtime/build.rs` `hour_charge_lamports`, review L2)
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
    /// with the principal the balance was debited for added back — the open positions' and that
    /// of a landed BUY whose fill is still being fetched; a BUY that has not landed has taken
    /// nothing from the balance and adds nothing back (review batch 8b, `Runtime::risk_snapshot`);
    /// 0 in shadow
    pub realised_loss_sol: f64,
    /// `risk.max_loss_sol` (config only); 0 = off
    pub max_loss_sol: f64,
    /// live (review batch 8b, 2026-10-04): what the BUYs in flight have committed and the balance
    /// does not show yet — each one's size plus a buy's cost beyond its size (the floor's own cost
    /// term without the reserve).  The balance moves only when a transaction of ours lands, so
    /// with more than one position allowed several buys are approved against the same lamports
    /// unless this is taken off first (`spendable_lamports`)
    pub in_flight_committed_lamports: u64,
    /// positions of ours on the trigger's coin: open, selling, or a BUY in flight
    pub mint_positions: u32,
    /// `risk.max_positions_per_mint` (config only, default 1); 0 = a snapshot built without the
    /// rule (the unit tests' default), which then refuses nothing
    pub max_positions_per_mint: u32,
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
        // `veto` refuses what is left when it is below `MIN_LIVE_SIZE_LAMPORTS`.  Review batch 8b
        // (2026-10-04): the balance is what the buys in flight have left of it
        match self.spendable_lamports() {
            Some(bal) => capped.min(bal.saturating_sub(self.fixed_cost_lamports)),
            None => capped,
        }
    }

    /// Live: the lamports a NEW buy may count on — the hot key's balance less what the BUYs in
    /// flight have committed (`in_flight_committed_lamports`).  Review batch 8b (2026-10-04): the
    /// balance moves only when a transaction of ours lands, so `clamp_size` and `veto` compared
    /// every buy of a slot with the same lamports; with three positions allowed the third was
    /// approved against money two buys in flight were about to take, failed on chain and burned
    /// its fee.  The reserve inside `fixed_cost_lamports` is then held once, for the sum of what
    /// is out.  `None` in shadow.
    pub fn spendable_lamports(&self) -> Option<u64> {
        self.hot_lamports.map(|bal| bal.saturating_sub(self.in_flight_committed_lamports))
    }

    /// Review batch 8b (2026-10-04): the trigger's coin already carries
    /// `risk.max_positions_per_mint` positions of ours (open, selling, or a BUY in flight).
    pub fn mint_held(&self) -> bool {
        self.max_positions_per_mint > 0 && self.mint_positions >= self.max_positions_per_mint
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
        if let Some(bal) = self.spendable_lamports() {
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
/// never listed.  Review G5 (2026-10-03): a `good`/`strong` creator whose entry says
/// `consistent == Some(false)` is NOT the engine's `good` row — the row's edge is the consistent
/// creators' (+0.0617 per SOL held out against −0.0164 for the inconsistent,
/// `FINAL_MATH_ENGINE.json` `list.consistency`) — and maps to nothing (`ClassUnmapped`, as a
/// `neutral` wallet without the flag does).  `None` (a list written before the scorer carried the
/// flag for creators) keeps the mapping; the scorer no longer lists such a creator at all
/// (`pump_scorer` `registry.rs` `follow_list`), so this is the bot's own backstop.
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
            // a creator the consistency gate failed is not the engine's `good` row
            "good" | "strong" if consistent != Some(false) => Some("good"),
            "good" | "strong" => None,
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

/// How step 3 reads the coin's age (review batch 10, 2026-10-04).  Private: `decide` always
/// enforces the window; `age_out` is the one caller that does not, and it is paper only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AgeRule {
    /// the engine row's `coin_age_slots` window — every decision, live and shadow
    Enforce,
    /// PAPER ONLY (`age_out`, `paper.age_out`): step 3 keeps `CurveUnknown` (no reserves, nothing
    /// to price) and passes every age; the live-only mint check of step 5 is not asked for (a
    /// paper row needs no fetch — the cached refusal is still read)
    Ignore,
}

/// What steps 1–5 settle about a trigger: its list entry, its engine row and the coin's state.
struct Admitted<'a> {
    entry: &'a crate::list::FollowEntry,
    class_ix: usize,
    row: &'a ClassRow,
    curve: &'a CurveState,
    floor_source: &'static str,
}

/// Steps 1–5 of SPEC §5 — the kill switch and the gap, the class match, the coin's age, the
/// study's population gates and the curve state — in that order, first failure wins.
///
/// **The one copy of these gates** (review batch 10): `decide` runs them with the age window
/// enforced and goes on to steps 6–10; `age_out` runs the same code with the age passed, to say
/// whether a trigger was skipped for the coin's age ALONE.  Nothing here allocates.
fn admit<'a>(t: &Trigger, ctx: &DecideCtx<'a>, age_rule: AgeRule) -> Result<Admitted<'a>, SkipReason> {
    // ---- 1. kill switch, gap
    if ctx.kill_state >= 1 {
        return Err(SkipReason::Kill);
    }
    if ctx.gap {
        return Err(SkipReason::Gap);
    }
    // a listed wallet's SELL is recorded, never acted on; PumpSwap is out of Phase 2's scope
    if t.side == Side::Sell {
        return Err(SkipReason::ListedButSell);
    }
    if t.venue != Venue::Curve {
        return Err(SkipReason::NotOnCurve);
    }

    // ---- 2. class match
    let want_role = if t.key.lane == Lane::C { Role2::Creator } else { Role2::Wallet };
    let Some(entry) = ctx.list.get_role(&t.key.lead, want_role) else {
        return Err(if ctx.list.contains(&t.key.lead) { SkipReason::RoleMismatch } else { SkipReason::NotListed });
    };
    let Some(engine_class) = engine_class_of(t.key.lane, &entry.class, entry.consistent) else {
        return Err(SkipReason::ClassUnmapped);
    };
    let Some(class_ix) = ctx.engine.row_index(t.key.lane, engine_class) else {
        return Err(SkipReason::ClassUnmapped);
    };
    let row: &ClassRow = &ctx.engine.classes[class_ix];
    if !row.act {
        return Err(SkipReason::ClassNoAct);
    }

    // ---- 3. coin age
    let Some(curve) = ctx.curve else {
        return Err(SkipReason::CurveUnknown);
    };
    if age_rule == AgeRule::Enforce {
        let Some(create_slot) = curve.create_slot else {
            return Err(SkipReason::AgeUnknown);
        };
        let age = t.key.slot.saturating_sub(create_slot);
        if t.key.slot < create_slot || age < row.coin_age_slots.0 || age > row.coin_age_slots.1 {
            return Err(SkipReason::AgeOutOfRange);
        }
    }

    // ---- 4. population gates (the study's)
    let (floor, floor_source) = ctx.engine.min_trigger_lamports(row);
    match t.key.lane {
        Lane::W => {
            // §5 item 4, in the spec's order: the floor on the CURVE-SIDE amount first, then the
            // bound.  A declared upper bound is not a size — recorded, never acted on.
            if curve_side_amount(t.size_lamports) < floor {
                return Err(SkipReason::SizeBelowFloor);
            }
            if !t.size_exact {
                return Err(SkipReason::SizeIsBound);
            }
            if curve.real_sol > MAX_CURVE_REAL_SOL_LAMPORTS {
                return Err(SkipReason::CurveTooDeep);
            }
            if curve.mayhem {
                return Err(SkipReason::MayhemCoin);
            }
            if t.key.lead == curve.launcher {
                // the study's wallet trigger is a non-creator (`scorer/src/engine.rs:7-9`); the
                // human launcher, not the curve's stored creator (a PDA on holder-reward coins)
                return Err(SkipReason::SelfBuy);
            }
        }
        Lane::C => {
            let Some(l) = t.creator_launch.as_ref() else {
                return Err(SkipReason::ClassUnmapped);
            };
            if l.is_mayhem {
                return Err(SkipReason::MayhemCoin);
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
                return Err(SkipReason::HolderRewardLaunch);
            }
            if l.non_sol_quote {
                return Err(SkipReason::NonSolQuote);
            }
            if l.dev_buy_lamports > 0 && l.dev_buy_lamports < DUST_DEV_BUY_LAMPORTS {
                return Err(SkipReason::DustDevBuy);
            }
        }
    }

    // ---- 5. curve
    if curve.complete {
        return Err(SkipReason::CurveComplete);
    }
    if curve.vs == 0 || curve.vt == 0 || curve.stale {
        return Err(SkipReason::CurveBroken);
    }
    if curve.refused {
        return Err(SkipReason::MintRefused);
    }
    // live only, and only for a decision that may send: a paper evaluation — shadow, or the
    // age-out copy — reads the cached refusal above and never needs the check to have run
    if !ctx.shadow && age_rule == AgeRule::Enforce && !curve.mint_checked {
        return Err(SkipReason::MintUnchecked);
    }
    Ok(Admitted { entry, class_ix, row, curve, floor_source })
}

/// `R1` as the plan and the rows carry it: `project_r1`, saturated to `u64`.
fn projected_u64(t: &Trigger, curve: &CurveState) -> (u64, u64) {
    let r1 = project_r1(t, curve);
    (r1.0.min(u64::MAX as u128) as u64, r1.1.min(u64::MAX as u128) as u64)
}

/// SPEC §5.  One trigger in, one decision out; nothing here allocates per trigger beyond the
/// plan it returns.
pub fn decide(t: &Trigger, ctx: &DecideCtx<'_>) -> Decision {
    // ---- 1–5 (`admit`): kill switch and gap, class match, coin age (the engine row's window,
    // enforced), population gates, curve state — the first failure is the skip
    let Admitted { entry, class_ix, row, curve, floor_source } = match admit(t, ctx, AgeRule::Enforce) {
        Ok(a) => a,
        Err(reason) => return Decision::Skip(reason),
    };

    // ---- 6. fill position: the PROJECTION.  `max_fill_position` is applied as `R1` (the
    // reserves after the trigger's own buy) plus `min_tokens_out` on chain; `FillTooDeep` is a
    // post-hoc paper label, never a pre-send skip (§5 item 6).
    let projected = projected_u64(t, curve);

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
    // live: the deadline is trigger_slot + offset; once the clock reads it, the guard would abort
    // every copy at 211 — refuse before signing (2026-09-22).  Review L3 (2026-10-03): AT the
    // deadline slot, as the build refuses it (`templates::check_deadline`: `deadline ≤ bot_slot`,
    // bot_slot = max(now, trigger slot)); the skip was one slot later, so the deadline slot reached
    // the builder after a nonce was leased and came back as a build refusal.  Nothing sent changes
    if !ctx.shadow && ctx.now_slot >= t.key.slot.saturating_add(keys.deadline_offset_slots) {
        return Decision::Skip(SkipReason::TriggerStale);
    }

    // ---- 9a. one position per coin (review batch 8b, 2026-10-04): with one position allowed the
    // cap itself kept a second buy of a held coin out; with three, two listed leads buying one
    // coin — or one lead buying it twice — gave two positions on it, the second landing behind
    // our first and each sale moving the other's price.  The study valued each trigger alone.
    // `risk.max_positions_per_mint` (default 1) counts open and selling positions and BUYs in
    // flight; a skip in shadow too, so the twin's rows say what the live run does
    if ctx.risk.mint_held() {
        return Decision::Skip(SkipReason::MintHeld);
    }

    // ---- 9b. risk caps — live, the position cap OVERRIDES the size (the landing test's fixed
    // 0.01 SOL); shadow keeps the engine's size so the paper arms stay at the study's 1 / 3 SOL
    let size_requested = size_lamports;
    let live_size = ctx.risk.clamp_size(size_lamports);
    let size_lamports = if ctx.shadow { size_lamports } else { live_size };
    // review C4 (2026-10-03): the veto is the one LIVE applies — on the clamped size — in shadow
    // too, where it is only recorded.  Vetoing the unclamped paper size (1 SOL against a 0.01 cap)
    // marked every shadow act `max_sol_per_position` (44 of 44 in `bot/out_tiers_smoke`) and hid
    // every other cap's would-be effect
    let risk_veto = ctx.risk.veto(live_size);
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
        projected,
        size_floor_source: floor_source.to_string(),
        // step 3E: the scorer's own tercile, else its share through the engine's
        // `landing.guard_rule.tercile_bounds` (absent in a file without the block → `None`);
        // one tercile for the fee rule's premium and the guard rule alike
        contention: crate::guard_rule::resolve_tercile(entry.contention_tercile, entry.contention_share, ctx.engine.landing.guard_rule.as_ref().and_then(|r| r.tercile_bounds.as_ref())),
    }))
}

// ------------------------------------------------------------------ the age-out paper copy
//
// Review batch 10 (2026-10-04; `docs/review_2026-10-03/fixes/batch10_age_out.md`; study 22
// addendum I, DECISIONS 97(a)).  PAPER ONLY: nothing below is read by `decide`, by a build or by
// a send.  The engine's window stays the row's `coin_age_slots`.

/// Which of the two age skips a `paper_age_out` row was opened on — the row's `skip` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgeSkip {
    /// the coin's creation was never seen (`create_slot == None`): a coin older than the run, or
    /// one the curve cache had evicted
    AgeUnknown,
    /// the coin is OLDER than the row's maximum age (never younger: age 0 is not this family)
    AgeOutOfRange,
}

impl AgeSkip {
    /// The skip `decide` returns for the same trigger.
    pub fn reason(self) -> SkipReason {
        match self {
            AgeSkip::AgeUnknown => SkipReason::AgeUnknown,
            AgeSkip::AgeOutOfRange => SkipReason::AgeOutOfRange,
        }
    }
}

/// What the paper copy of a trigger skipped ONLY for the coin's age opens on: exactly what an
/// acted decision hands `open_trigger` — the engine row, `R1` (right behind the lead's buy) and
/// the row's exit — with the age the decision row carries.  No heap: `exit` is an engine row's
/// (`Base::Tick`).
#[derive(Debug, Clone, PartialEq)]
pub struct AgeOut {
    /// index into `EngineConfig.classes` (`IntentPlan::class_ix`)
    pub class_ix: usize,
    /// the curve's stored creator (what `open_trigger` is given on an acted decision)
    pub creator: Pubkey,
    /// `R1` (`IntentPlan::projected`)
    pub projected: (u64, u64),
    /// the row's exit (`IntentPlan::exit`)
    pub exit: ExitSpecPinned,
    /// the coin's age at the trigger, in slots; `None` = unknown
    pub age_slots: Option<u64>,
    pub skip: AgeSkip,
}

/// `paper.age_out`: is this a lane-W trigger `decide` skips for the coin's age ALONE — age
/// unknown, or the coin older than the row's window — and what would its paper copy open on?
///
/// `Some` iff, with the age passed, the trigger clears every check of `decide` that does not
/// depend on our own state: steps 1–2 (which it cleared already when `decide` returned an age
/// skip), the population gates of step 4 and the curve checks of step 5 — the same code
/// (`admit`).  **Not applied** (it is paper): the key check, the list-age stop, the nonce pool,
/// the trigger's deadline, `mint_held`, the risk caps, and the live-only mint check (the cached
/// refusal is read; no fetch is ever started for a paper row).  **Never**: lane C, age 0 (a
/// coin YOUNGER than the window), a trigger slot before the creation slot, a coin with no cached
/// curve (`CurveUnknown`: nothing to price).
///
/// The runtime calls it only after `decide` returned `Skip(AgeUnknown)` or
/// `Skip(AgeOutOfRange)`; called on anything else it returns `None` or the same answer, never a
/// row for a trigger `decide` acted on or refused for another reason.  It allocates nothing.
pub fn age_out(t: &Trigger, ctx: &DecideCtx<'_>) -> Option<AgeOut> {
    if t.key.lane != Lane::W {
        return None;
    }
    let a = admit(t, ctx, AgeRule::Ignore).ok()?;
    let (age_slots, skip) = match a.curve.create_slot {
        None => (None, AgeSkip::AgeUnknown),
        Some(create_slot) if t.key.slot >= create_slot && t.key.slot - create_slot > a.row.coin_age_slots.1 => (Some(t.key.slot - create_slot), AgeSkip::AgeOutOfRange),
        // inside the window (`decide` acted, or refused for another reason), younger than it
        // (age 0), or a trigger slot before the creation slot
        Some(_) => return None,
    };
    Some(AgeOut { class_ix: a.class_ix, creator: a.curve.creator, projected: projected_u64(t, a.curve), exit: ctx.engine.exit_spec(a.row), age_slots, skip })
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

    /// Review G5 (2026-10-03, the bot side; the reviewer's test): lane C ignored the list entry's
    /// `consistent` flag, so a creator the consistency gate FAILED still mapped to the engine's
    /// `good` row and acted.  Held out, inconsistent creators earn −0.0164 per SOL against +0.0617
    /// (`FINAL_MATH_ENGINE.json` `list.consistency`).  `Some(false)` maps to no acting class;
    /// `Some(true)` and `None` (a list written before the flag) keep the mapping.
    #[test]
    fn an_inconsistent_creator_does_not_act() {
        let launch = |class: &str, consistent: Option<bool>| {
            let f = fx(class, consistent, Role2::Creator);
            let mut c = f.curve.clone();
            c.create_slot = Some(1_010);
            let f = Fx { curve: c, ..f };
            decide(&launch_trigger(pk(4), 1_010), &f.ctx(true))
        };
        for class in ["good", "strong"] {
            let d = launch(class, Some(false));
            assert_eq!(d, Decision::Skip(SkipReason::ClassUnmapped), "{class}: a creator the consistency gate failed must not act: {d:?}");
            assert_eq!(engine_class_of(Lane::C, class, Some(false)), None, "{class}");
            assert!(matches!(launch(class, Some(true)), Decision::Act(_)), "{class}: a consistent creator acts");
            assert!(matches!(launch(class, None), Decision::Act(_)), "{class}: an older list without the flag keeps today's mapping");
            assert_eq!(engine_class_of(Lane::C, class, None), Some("good"));
        }
        // the row that does not act is untouched by the flag
        assert_eq!(engine_class_of(Lane::C, "neutral", Some(false)), Some("mid"));
        assert_eq!(launch("neutral", Some(false)), Decision::Skip(SkipReason::ClassNoAct));
        // lane W is unchanged: `hot` acts whatever the flag (the wallet gate is the scorer's)
        assert_eq!(engine_class_of(Lane::W, "hot", Some(false)), Some("hot"));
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
        ctx.risk = RiskSnapshot { effective: Some(caps), open_positions: 0, sol_last_hour: 0.0, failed_fees_last_hour: 0.05, credits_24h: 0.0, in_flight_buys: 0, hot_lamports: None, fixed_cost_lamports: 0, realised_loss_sol: 0.0, max_loss_sol: 0.0, ..RiskSnapshot::default() };
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!("shadow opens") };
        assert_eq!(p.risk_veto, Some(RiskKey::FailedCopyFees));
        // the same meter below the cap does not veto
        ctx.risk.failed_fees_last_hour = 0.049;
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!("shadow opens") };
        assert_eq!(p.risk_veto, None);
        // the per-position cap CLAMPS the size (live sends 0.5 of the engine's 1 SOL) — review C4
        // (2026-10-03): shadow's would-be veto is live's, on the clamped size, so a cap above 0
        // vetoes nothing (this asserted `MaxSolPerPosition` on the unclamped paper size, the
        // defect); a cap of 0 closes the dimension.  The paper size stays the engine's
        ctx.risk.effective = Some(Risk { max_sol_per_position: 0.5, ..caps });
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!("shadow opens") };
        assert_eq!((p.risk_veto, p.size_lamports), (None, 1_000_000_000));
        ctx.risk.effective = Some(Risk { max_sol_per_position: 0.0, ..caps });
        let Decision::Act(p) = decide(&trigger(Lane::W, pk(4), 1_000_000_000, 1_010), &ctx) else { panic!("shadow opens") };
        assert_eq!(p.risk_veto, Some(RiskKey::MaxSolPerPosition));
        // the per-hour cap bites on the running sum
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
        let base = RiskSnapshot { effective: Some(caps), open_positions: 0, sol_last_hour: 0.0, failed_fees_last_hour: 0.0, credits_24h: 0.0, in_flight_buys: 0, hot_lamports: Some(2_200_000_000), fixed_cost_lamports: 10_000_000, realised_loss_sol: 0.0, max_loss_sol: 0.5, ..RiskSnapshot::default() };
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

    /// The live engine of the landing test (pinned keys, `deadline_offset_slots` 1), for the
    /// rules that only bite on a decision that may send.
    fn engine_v2() -> EngineConfig {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
        EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2")
    }

    /// Review C4 (2026-10-03): shadow records the veto LIVE would apply.  Live clamps the engine's
    /// size to `max_sol_per_position` and vetoes the CLAMPED size; shadow vetoed the unclamped
    /// paper size (1 SOL) against the 0.01 cap of the tiers / shadow configs, so 44 of 44 shadow
    /// acts in `bot/out_tiers_smoke` read `max_sol_per_position` and every other cap's would-be
    /// effect was hidden.  The paper position keeps the engine's size.
    #[test]
    fn review_c4_the_shadow_veto_is_the_live_veto_on_the_clamped_size() {
        let f = fx("hot", None, Role2::Wallet);
        let caps = Risk { max_open_positions: 4, max_sol_per_position: 0.01, max_sol_per_hour: 0.4, failed_copy_fees_sol_per_hour: 0.15, credits_per_day: 1_500_000 };
        let mut ctx = f.ctx(true);
        ctx.risk = RiskSnapshot { effective: Some(caps), ..RiskSnapshot::default() };
        let t = trigger(Lane::W, pk(4), 1_000_000_000, 1_010);
        let Decision::Act(p) = decide(&t, &ctx) else { panic!("shadow opens") };
        assert_eq!(p.size_lamports, 1_000_000_000, "the paper position keeps the engine's size");
        assert_eq!(p.risk_veto, None, "live clamps 1 SOL to the 0.01 cap and sends: nothing would veto it");
        // the hour cap's would-be effect shows again: 0.395 + the clamped 0.01 > 0.4
        ctx.risk.sol_last_hour = 0.395;
        let Decision::Act(p) = decide(&t, &ctx) else { panic!("shadow opens") };
        assert_eq!(p.risk_veto, Some(RiskKey::MaxSolPerHour), "the would-be veto names the cap live would hit");
        // the same snapshot on a live engine: the same key, as a skip
        let live_fx = Fx { engine: engine_v2(), list: f.list.clone(), curve: f.curve.clone() };
        let mut live = live_fx.ctx(false);
        live.risk = ctx.risk;
        assert_eq!(decide(&t, &live), Decision::Skip(SkipReason::RiskCap(RiskKey::MaxSolPerHour)));
    }

    /// Review batch 8b (2026-10-04), item 1: the balance a new buy is sized and vetoed against is
    /// the chain balance LESS what the buys in flight have committed (each one's size plus a buy's
    /// cost).  The chain balance moves only when a transaction of ours lands, so with three
    /// positions allowed three buys were approved against the same lamports and the last failed
    /// on chain for lack of them, its fee burned.  The reserve is held once, for the sum.
    #[test]
    fn review_b8b_the_floor_and_the_clamp_take_the_buys_in_flight_off_the_balance() {
        let caps = Risk { max_open_positions: 3, max_sol_per_position: 0.05, max_sol_per_hour: 8.0, failed_copy_fees_sol_per_hour: 0.15, credits_per_day: 2_000_000 };
        let (size, cost, reserve) = (50_000_000u64, 12_000_000u64, 5_000_000u64);
        // the key funds two buys and the reserve, and nothing of a third
        let base = RiskSnapshot { effective: Some(caps), hot_lamports: Some(2 * (size + cost) + reserve), fixed_cost_lamports: cost + reserve, ..RiskSnapshot::default() };
        assert_eq!(base.spendable_lamports(), Some(2 * (size + cost) + reserve));
        assert_eq!((base.clamp_size(1_000_000_000), base.veto(size)), (size, None), "nothing in flight: the first buy is funded");
        // one buy in flight: the chain balance has not moved, the second buy still fits — exactly
        let one = RiskSnapshot { in_flight_buys: 1, in_flight_committed_lamports: size + cost, ..base };
        assert_eq!(one.spendable_lamports(), Some(size + cost + reserve));
        assert_eq!((one.clamp_size(1_000_000_000), one.veto(size)), (size, None), "the second buy is funded");
        // two in flight: what is left is the reserve — the third is not sized, and is refused
        let two = RiskSnapshot { in_flight_buys: 2, in_flight_committed_lamports: 2 * (size + cost), ..base };
        assert_eq!(two.spendable_lamports(), Some(reserve), "two buys are out: the reserve is all that is left");
        assert_eq!(two.clamp_size(1_000_000_000), 0, "the size follows what is left after the buys in flight");
        assert_eq!(two.veto(two.clamp_size(1_000_000_000)), Some(RiskKey::BalanceFloor));
        assert_eq!(two.veto(size), Some(RiskKey::BalanceFloor), "the full size against the same lamports a third time is refused");
        // a key that funds three: the reserve is held ONCE for the sum, not once per buy in flight
        let three = RiskSnapshot { hot_lamports: Some(3 * (size + cost) + reserve), ..two };
        assert_eq!((three.clamp_size(1_000_000_000), three.veto(size)), (size, None));
        assert_eq!(RiskSnapshot { hot_lamports: Some(3 * (size + cost) + reserve - 1), ..two }.veto(size), Some(RiskKey::BalanceFloor), "one lamport short");
        // more committed than the key holds (a balance read after a loss) never underflows
        let over = RiskSnapshot { hot_lamports: Some(size), ..two };
        assert_eq!((over.spendable_lamports(), over.clamp_size(1_000_000_000), over.veto(size)), (Some(0), 0, Some(RiskKey::BalanceFloor)));
        // shadow has no balance: nothing of this applies
        let shadow = RiskSnapshot { hot_lamports: None, ..two };
        assert_eq!((shadow.spendable_lamports(), shadow.clamp_size(1_000_000_000), shadow.veto(size)), (None, size, None));
    }

    /// Review batch 8b (2026-10-04), item 3: at most `risk.max_positions_per_mint` positions of
    /// ours on one coin (open, selling, or a BUY in flight) — a trigger on such a coin is the
    /// named skip `mint_held`, live and shadow alike, ahead of the caps; the population gates
    /// still come first; a snapshot built without the rule (0) refuses nothing.
    #[test]
    fn review_b8b_a_held_coin_is_a_named_skip_live_and_shadow() {
        let f = fx("hot", None, Role2::Wallet);
        let t = trigger(Lane::W, pk(4), 1_000_000_000, 1_010);
        assert_eq!(SkipReason::MintHeld.name(), "mint_held");
        // shadow: a skip, not a recorded veto — the paper position does not open
        let mut ctx = f.ctx(true);
        ctx.risk = RiskSnapshot { mint_positions: 1, max_positions_per_mint: 1, ..RiskSnapshot::default() };
        assert_eq!(decide(&t, &ctx), Decision::Skip(SkipReason::MintHeld));
        ctx.risk.mint_positions = 0;
        assert!(decide(&t, &ctx).is_act(), "a coin we do not hold is bought");
        // the rule is the number: with 2 a second position is taken, a third is not
        ctx.risk = RiskSnapshot { mint_positions: 1, max_positions_per_mint: 2, ..RiskSnapshot::default() };
        assert!(decide(&t, &ctx).is_act());
        ctx.risk.mint_positions = 2;
        assert_eq!(decide(&t, &ctx), Decision::Skip(SkipReason::MintHeld));
        // a snapshot without the rule refuses nothing
        ctx.risk = RiskSnapshot { mint_positions: 3, max_positions_per_mint: 0, ..RiskSnapshot::default() };
        assert!(decide(&t, &ctx).is_act());
        // the population gates come first: an unlisted lead on a held coin is `not_listed`
        ctx.risk = RiskSnapshot { mint_positions: 1, max_positions_per_mint: 1, ..RiskSnapshot::default() };
        assert_eq!(decide(&trigger(Lane::W, pk(200), 1_000_000_000, 1_010), &ctx), Decision::Skip(SkipReason::NotListed));
        // live (an engine a live decision may send on): the same skip, and it is named ahead of
        // the position cap when both hold — the reason says which coin rule refused it
        let live_fx = Fx { engine: engine_v2(), list: f.list.clone(), curve: f.curve.clone() };
        let caps = Risk { max_open_positions: 3, max_sol_per_position: 0.05, max_sol_per_hour: 8.0, failed_copy_fees_sol_per_hour: 0.15, credits_per_day: 2_000_000 };
        let mut live = live_fx.ctx(false);
        live.risk = RiskSnapshot { effective: Some(caps), open_positions: 1, mint_positions: 1, max_positions_per_mint: 1, ..RiskSnapshot::default() };
        assert_eq!(decide(&t, &live), Decision::Skip(SkipReason::MintHeld));
        live.risk.open_positions = 3;
        assert_eq!(decide(&t, &live), Decision::Skip(SkipReason::MintHeld), "held and full: the coin rule is named");
        live.risk.mint_positions = 0;
        assert_eq!(decide(&t, &live), Decision::Skip(SkipReason::RiskCap(RiskKey::MaxOpenPositions)), "full, on a coin we do not hold");
        live.risk.open_positions = 1;
        assert!(decide(&t, &live).is_act(), "one slot taken by another coin: this one is bought");
    }

    /// Review L3 (2026-10-03): the build's deadline assert (`templates::check_deadline` with
    /// `bot_slot = max(now, trigger slot)`) refuses `deadline ≤ bot_slot` — already at
    /// `now = trigger + deadline_offset_slots` — while decide let that slot through, so the
    /// refusal came from the builder after a nonce was leased.  Decide agrees with the build: the
    /// deadline slot is a named `TriggerStale` skip; shadow still prices the trigger's own slot.
    #[test]
    fn review_l3_a_live_trigger_at_its_deadline_slot_is_stale() {
        let engine = engine_v2();
        let offset = engine.keys_pinned().deadline_offset_slots;
        assert!(!engine.keys_pinned().provisional, "setup: an engine a live decision may send on");
        let f = Fx { engine, list: list_of(&[(pk(4), Role2::Wallet, "hot", None)]), curve: curve() };
        let t = trigger(Lane::W, pk(4), 1_000_000_000, 1_010);
        let mut live = f.ctx(false);
        live.now_slot = 1_010 + offset - 1;
        assert!(crate::templates::check_deadline(live.now_slot.max(1_010), 1_010 + offset).is_ok());
        assert!(decide(&t, &live).is_act(), "one slot before the deadline the build accepts it");
        live.now_slot = 1_010 + offset;
        assert!(crate::templates::check_deadline(live.now_slot.max(1_010), 1_010 + offset).is_err(), "the build refuses the deadline slot");
        assert_eq!(decide(&t, &live), Decision::Skip(SkipReason::TriggerStale), "decide must refuse what the build refuses");
        let mut paper = f.ctx(true);
        paper.now_slot = 1_010 + offset;
        assert!(decide(&t, &paper).is_act(), "shadow prices the trigger's own slot regardless");
    }
}

// review batch 10: `decide` against itself before the split, and `age_out` against `decide`
#[cfg(test)]
#[path = "decide_age_out_tests.rs"]
mod age_out_tests;
