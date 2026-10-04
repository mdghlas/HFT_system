//! Review batch 10 (2026-10-04; `docs/review_2026-10-03/fixes/batch10_age_out.md`): `decide` was
//! split into `admit` (steps 1–5, the gates) and its own tail so that the paper family
//! `paper.age_out` reads the SAME gates with the age passed (`age_out`).  Two things are pinned
//! here:
//!
//! 1. **`decide` returns exactly what it returned before the split, for every input.**  The
//!    function as it stood on 2026-10-04 is kept below, VERBATIM (`decide_as_of_2026_10_04`:
//!    lines 402–589 of the file before this batch, only the name changed), and compared with
//!    `decide` on a seeded sample of the whole input space — every lane, list role and class,
//!    coin age, population gate, curve state, kill / gap / list age / nonce / clock, both
//!    engines, shadow and live, every risk cap — the full `Decision` (the `IntentPlan` of an
//!    `Act` field for field).  The sample is checked to REACH every skip `decide` can return.
//! 2. **`age_out` opens exactly where `decide` itself would act were the coin inside the window
//!    and our own state neutral** — one source of truth, checked against `decide` as the oracle
//!    on the same sample, and by hand-built cases.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use super::*;
use crate::detector::{LaunchArgs, TriggerKey};
use crate::engine_json::EngineConfig;
use crate::types::{EnvelopeKind, StreamId};

// ------------------------------------------------------------------ `decide` as it stood
//
// VERBATIM — do not edit.  This is the reference `decide` is compared against.

fn decide_as_of_2026_10_04(t: &Trigger, ctx: &DecideCtx<'_>) -> Decision {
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
        projected: (r1.0.min(u64::MAX as u128) as u64, r1.1.min(u64::MAX as u128) as u64),
        size_floor_source: floor_source.to_string(),
        // step 3E: the scorer's own tercile, else its share through the engine's
        // `landing.guard_rule.tercile_bounds` (absent in a file without the block → `None`);
        // one tercile for the fee rule's premium and the guard rule alike
        contention: crate::guard_rule::resolve_tercile(entry.contention_tercile, entry.contention_share, ctx.engine.landing.guard_rule.as_ref().and_then(|r| r.tercile_bounds.as_ref())),
    }))
}

// ------------------------------------------------------------------ fixtures

fn pk(b: u8) -> Pubkey {
    Pubkey::new_from_array([b; 32])
}

const LEAD: u8 = 4;
const STRANGER: u8 = 200;
const SLOT: u64 = 10_000;

/// The research engine (provisional keys, every cap zero) and the landing test's (pinned keys,
/// a floor of its own, `deadline_offset_slots` 1, a guard rule).
fn engines() -> [EngineConfig; 2] {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    [
        EngineConfig::load(&root.join("research/docs/study_final/results/FINAL_MATH_ENGINE.json")).expect("engine"),
        EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2"),
    ]
}

fn list_of(rows: &[(u8, Role2, &str, Option<bool>)]) -> Arc<ListSnapshot> {
    let entries: Vec<serde_json::Value> = rows
        .iter()
        .map(|(a, r, c, cons)| {
            serde_json::json!({ "address": pk(*a).to_string(), "role": match r { Role2::Wallet => "wallet", Role2::Creator => "creator" },
                                "class": c, "group": "g", "status": "listed", "consistent": cons })
        })
        .collect();
    ListSnapshot::parse(serde_json::json!({ "entries": entries }).to_string(), Path::new("<test>"), 0).expect("list")
}

/// Every way the lead can stand on the list: each wallet class, each creator class, the
/// consistency flag either way, the other role only, both roles, not listed at all.
fn lists() -> Vec<Arc<ListSnapshot>> {
    vec![
        list_of(&[(LEAD, Role2::Wallet, "hot", None)]),
        list_of(&[(LEAD, Role2::Wallet, "strict", Some(false))]),
        list_of(&[(LEAD, Role2::Wallet, "neutral", Some(true))]),
        list_of(&[(LEAD, Role2::Wallet, "neutral", None)]),
        list_of(&[(LEAD, Role2::Wallet, "cold", None)]),
        list_of(&[(LEAD, Role2::Creator, "good", None)]),
        list_of(&[(LEAD, Role2::Creator, "strong", Some(true))]),
        list_of(&[(LEAD, Role2::Creator, "good", Some(false))]),
        list_of(&[(LEAD, Role2::Creator, "neutral", None)]),
        list_of(&[(LEAD, Role2::Creator, "good", None), (LEAD, Role2::Wallet, "hot", None)]),
        list_of(&[(STRANGER, Role2::Wallet, "hot", None)]),
    ]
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
        create_slot: Some(SLOT - 10),
        token_program: Some(crate::wire::TOKEN),
        mint_checked: true,
        refused: false,
        mayhem: false,
        cashback: false,
        fee_bps: 95,
        creator_fee_bps: 30,
        cashback_bps: 0,
        last_slot: SLOT - 1,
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

fn launch(lead: Pubkey) -> LaunchArgs {
    LaunchArgs {
        creator: lead,
        token_program: crate::wire::TOKEN,
        is_mayhem: false,
        is_holder_reward: Some(false),
        is_cashback_enabled: Some(false),
        non_sol_quote: false,
        dev_buy_lamports: 1_500_000_000,
        dev_buy_tokens: None,
    }
}

// ------------------------------------------------------------------ the seeded sample

/// xorshift64*: a fixed seed, so the sample is the same on every run and machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// true one time in `k`
    fn rare(&mut self, k: u64) -> bool {
        self.below(k) == 0
    }
}

/// One input of `decide`: everything `DecideCtx` borrows, owned.
struct Sample {
    engine: usize,
    list: usize,
    curve: Option<CurveState>,
    t: Trigger,
    now_slot: u64,
    kill_state: u8,
    gap: bool,
    list_stale: bool,
    nonce_free: bool,
    shadow: bool,
    risk: RiskSnapshot,
}

impl Sample {
    fn ctx<'a>(&'a self, engines: &'a [EngineConfig; 2], lists: &'a [Arc<ListSnapshot>]) -> DecideCtx<'a> {
        DecideCtx {
            engine: &engines[self.engine],
            list: &lists[self.list],
            curve: self.curve.as_ref(),
            now_slot: self.now_slot,
            kill_state: self.kill_state,
            gap: self.gap,
            list_stale: self.list_stale,
            risk: self.risk,
            shadow: self.shadow,
            nonce_free: self.nonce_free,
        }
    }
}

const GENEROUS: Risk = Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000 };

/// One draw.  Every dimension leans to the value that lets the trigger through, so the deep
/// steps are reached often; every refusing value is drawn too, alone and in combination (the
/// order of the gates is part of what is compared).
fn sample(r: &mut Rng, engines: &[EngineConfig; 2], n_lists: usize) -> Sample {
    let lane = if r.rare(3) { Lane::C } else { Lane::W };
    let engine = r.below(2) as usize;
    let list = match lane {
        // mostly an entry that maps to an acting row of the lane; else any standing at all
        Lane::W if !r.rare(4) => [0, 1, 2, 9][r.below(4) as usize],
        Lane::C if !r.rare(4) => [5, 6, 9][r.below(3) as usize],
        _ => r.below(n_lists as u64) as usize,
    };
    let lead = if r.rare(12) { pk(STRANGER) } else { pk(LEAD) };
    let slot = SLOT;
    // ---- the coin
    let mut c = curve();
    c.create_slot = if !r.rare(3) {
        // inside the lane's window
        match lane {
            Lane::W => Some(slot - [1, 150, 300][r.below(3) as usize]),
            Lane::C => Some(slot),
        }
    } else {
        // unknown; the creation slot itself; one past the window; far past it; a trigger slot
        // BEFORE the creation slot; the edges again
        [None, Some(slot), Some(slot - 1), Some(slot - 300), Some(slot - 301), Some(slot - 3_001), Some(slot + 1), Some(0)][r.below(8) as usize]
    };
    c.real_sol = if r.rare(10) { MAX_CURVE_REAL_SOL_LAMPORTS + 1 } else if r.rare(5) { MAX_CURVE_REAL_SOL_LAMPORTS } else { 1_000_000_000 };
    c.mayhem = r.rare(12);
    if r.rare(12) {
        c.launcher = lead; // the launcher buying their own coin
    }
    if r.rare(12) {
        c.creator = lead; // the STORED creator alone is not a self-buy
    }
    c.complete = r.rare(12);
    if r.rare(16) {
        c.vs = 0;
    }
    if r.rare(16) {
        c.vt = 0;
    }
    c.stale = r.rare(12);
    c.refused = r.rare(12);
    c.mint_checked = !r.rare(5);
    if r.rare(6) {
        // a cache entry built from a create alone carries no fee tier
        c.fee_bps = 0;
        c.creator_fee_bps = 0;
    }
    if r.rare(8) {
        c.token_program = None;
    }
    let curve = if r.rare(14) { None } else { Some(c) };
    // ---- the trigger
    let size = [506_249_999, 506_250_000, 1_000_000_000, 3_000_000_000, 49_500_000, 80_000_000_000, 1_000_000_000, 1_000_000_000][r.below(8) as usize];
    let mut t = trigger(lane, lead, size, slot);
    if r.rare(14) {
        t.side = Side::Sell;
    }
    if r.rare(14) {
        t.venue = Venue::Amm;
    }
    if r.rare(8) {
        t.size_exact = false;
        t.tokens_out = if r.rare(3) { None } else { Some(34_000_000_000_000) };
    }
    if r.rare(4) {
        t.lead_token_account = None;
    }
    // a launch carries its arguments (lane C needs them; on lane W they are never read)
    if (lane == Lane::C && !r.rare(12)) || (lane == Lane::W && r.rare(20)) {
        let mut l = launch(lead);
        l.is_mayhem = r.rare(12);
        l.is_holder_reward = if r.rare(10) { None } else { Some(r.rare(3)) };
        l.non_sol_quote = r.rare(12);
        l.dev_buy_lamports = [1_500_000_000, 1_500_000_000, 0, DUST_DEV_BUY_LAMPORTS - 1, DUST_DEV_BUY_LAMPORTS, 1][r.below(6) as usize];
        l.dev_buy_tokens = if r.rare(3) { Some(34_000_000_000_000) } else { None };
        t.creator_launch = Some(l);
    }
    // ---- our own state
    let caps = engines[engine].risk;
    let risk = match r.below(20) {
        0 => RiskSnapshot { effective: Some(caps), ..RiskSnapshot::default() },
        1 => RiskSnapshot { effective: Some(GENEROUS), open_positions: 10, ..RiskSnapshot::default() },
        2 => RiskSnapshot { effective: Some(GENEROUS), open_positions: 6, in_flight_buys: 4, ..RiskSnapshot::default() },
        3 => RiskSnapshot { effective: Some(GENEROUS), mint_positions: 1, max_positions_per_mint: 1, ..RiskSnapshot::default() },
        4 => RiskSnapshot { effective: Some(GENEROUS), mint_positions: 1, max_positions_per_mint: 2, ..RiskSnapshot::default() },
        5 => RiskSnapshot { effective: Some(GENEROUS), realised_loss_sol: 0.25, max_loss_sol: 0.25, ..RiskSnapshot::default() },
        6 => RiskSnapshot { effective: Some(GENEROUS), hot_lamports: Some(60_000_000), fixed_cost_lamports: 12_000_000, ..RiskSnapshot::default() },
        7 => RiskSnapshot { effective: Some(GENEROUS), hot_lamports: Some(4_000_000_000), fixed_cost_lamports: 12_000_000, in_flight_buys: 1, in_flight_committed_lamports: 1_012_000_000, ..RiskSnapshot::default() },
        8 => RiskSnapshot { effective: Some(GENEROUS), hot_lamports: Some(810_000_000), fixed_cost_lamports: 10_000_000, ..RiskSnapshot::default() },
        9 => RiskSnapshot { effective: Some(GENEROUS), sol_last_hour: 99.5, ..RiskSnapshot::default() },
        10 => RiskSnapshot { effective: Some(GENEROUS), failed_fees_last_hour: 1.0, ..RiskSnapshot::default() },
        11 => RiskSnapshot { effective: Some(GENEROUS), credits_24h: 1_000_000.0, ..RiskSnapshot::default() },
        12 => RiskSnapshot { effective: Some(Risk { max_sol_per_position: 0.0, ..GENEROUS }), ..RiskSnapshot::default() },
        13 => RiskSnapshot { effective: Some(Risk { max_open_positions: 3, max_sol_per_position: 0.05, max_sol_per_hour: 8.0, failed_copy_fees_sol_per_hour: 0.15, credits_per_day: 2_000_000 }), hot_lamports: Some(1_000_000_000), fixed_cost_lamports: 17_000_000, ..RiskSnapshot::default() },
        14 | 15 => RiskSnapshot::default(),
        _ => RiskSnapshot { effective: Some(GENEROUS), max_positions_per_mint: 1, ..RiskSnapshot::default() },
    };
    Sample {
        engine,
        list,
        curve,
        t,
        // the clock at the trigger's slot, behind it, at the v2 engine's deadline (offset 1), at
        // and past the research engine's provisional one
        now_slot: [slot, slot, slot, slot - 1, slot + 1, slot + 7, slot + 8, slot + 9][r.below(8) as usize],
        kill_state: if r.rare(20) { 1 + r.below(2) as u8 } else { 0 },
        gap: r.rare(20),
        list_stale: r.rare(12),
        nonce_free: !r.rare(12),
        shadow: r.below(2) == 0,
        risk,
    }
}

const SEED: u64 = 0x2026_1004_B10A_6E00;
const DRAWS: usize = 600_000;

// ------------------------------------------------------------------ 1. `decide` is what it was

/// Every skip `decide` can return — the sample must reach each one, or the comparison below
/// would say nothing about it.
const EVERY_OUTCOME: [&str; 36] = [
    "act",
    "kill",
    "gap",
    "listed_but_sell",
    "not_on_curve",
    "not_listed",
    "role_mismatch",
    "class_unmapped",
    "class_no_act",
    "curve_unknown",
    "age_unknown",
    "age_out_of_range",
    "size_below_floor",
    "size_is_bound",
    "curve_too_deep",
    "mayhem_coin",
    "self_buy",
    "holder_reward_launch",
    "non_sol_quote",
    "dust_dev_buy",
    "curve_complete",
    "curve_broken",
    "mint_refused",
    "mint_unchecked",
    "engine_keys_missing",
    "list_stale",
    "no_nonce",
    "trigger_stale",
    "mint_held",
    "risk_cap:max_open_positions",
    "risk_cap:loss_stop",
    "risk_cap:balance_floor",
    "risk_cap:max_sol_per_position",
    "risk_cap:max_sol_per_hour",
    "risk_cap:failed_copy_fees_sol_per_hour",
    "risk_cap:credits_per_day",
];

/// `decide` returns, for every input, exactly what it returned before `admit` was split out of
/// it: the reference above, on 600,000 seeded draws — the whole `Decision`, an `Act`'s plan
/// field for field.  The draws reach every outcome on both lanes' rows, both engines, shadow
/// and live; an `Act` with a recorded veto; the same reason through different gates.
#[test]
fn review_b10_decide_returns_what_it_returned_before_the_split() {
    let (engines, lists) = (engines(), lists());
    let mut r = Rng(SEED);
    let mut seen: BTreeMap<String, [u64; 2]> = BTreeMap::new();
    let (mut acts_with_veto, mut acts_live, mut lane_c_acts) = (0u64, 0u64, 0u64);
    for i in 0..DRAWS {
        let s = sample(&mut r, &engines, lists.len());
        let ctx = s.ctx(&engines, &lists);
        let (now, then) = (decide(&s.t, &ctx), decide_as_of_2026_10_04(&s.t, &ctx));
        assert_eq!(now, then, "draw {i}: lane {:?}, list {}, engine {}, shadow {}, curve {:?}, trigger {:?}", s.t.key.lane, s.list, s.engine, s.shadow, s.curve, s.t);
        seen.entry(now.name()).or_insert([0, 0])[usize::from(s.shadow)] += 1;
        if let Decision::Act(p) = &now {
            acts_with_veto += u64::from(p.risk_veto.is_some());
            acts_live += u64::from(!s.shadow);
            lane_c_acts += u64::from(s.t.key.lane == Lane::C);
        }
    }
    for name in EVERY_OUTCOME {
        let n = seen.get(name).copied().unwrap_or([0, 0]);
        // the three a shadow decision never returns, and the rest in both modes
        let live_only = matches!(name, "mint_unchecked" | "engine_keys_missing" | "trigger_stale") || name.starts_with("risk_cap:");
        assert!(n[0] >= 20, "the sample reaches `{name}` live only {} times: {seen:?}", n[0]);
        assert!(live_only || n[1] >= 20, "the sample reaches `{name}` in shadow only {} times: {seen:?}", n[1]);
        assert!(!live_only || n[1] == 0, "`{name}` is never a shadow decision");
    }
    assert_eq!(seen.len(), EVERY_OUTCOME.len(), "an outcome the list above does not name: {seen:?}");
    assert!(acts_with_veto >= 100 && acts_live >= 100 && lane_c_acts >= 100, "acts: {acts_with_veto} with a recorded veto, {acts_live} live, {lane_c_acts} on lane C");
}

// ------------------------------------------------------------------ 2. `age_out`

/// The paper copy opens exactly where `decide` ITSELF would act were the coin inside the window
/// and our own state neutral.  For every draw: `age_out` is `Some` iff the trigger is on lane
/// W, `decide` skipped it for age (unknown, or OLDER than the row's window), and `decide` acts
/// on its twin — the same trigger, list, engine and coin with the age set inside the window, in
/// shadow, with a fresh list, a free nonce and no risk state.  The copy then opens on what the
/// twin's plan carries (`class_ix`, `R1`, the exit).  So no gate exists twice, and none of our
/// own state — the caps, the nonce pool, the list's age, `mint_held`, the live key and mint
/// checks, the trigger's deadline — keeps a copy out.
#[test]
fn review_b10_age_out_opens_where_decide_would_act_inside_the_window() {
    let (engines, lists) = (engines(), lists());
    for e in &engines {
        assert!(e.classes.iter().filter(|c| c.lane == Lane::W).all(|c| c.coin_age_slots == (1, 300)), "setup: the lane-W rows act on age 1..=300");
    }
    let mut r = Rng(SEED);
    let mut opened: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut note = |k: &'static str, yes: bool| *opened.entry(k).or_insert(0) += u64::from(yes);
    for i in 0..DRAWS {
        let s = sample(&mut r, &engines, lists.len());
        let ctx = s.ctx(&engines, &lists);
        let d = decide(&s.t, &ctx);
        let got = age_out(&s.t, &ctx);
        // the twin: the coin one slot old, our own state neutral, on paper
        let twin_curve = s.curve.clone().map(|c| CurveState { create_slot: Some(s.t.key.slot - 1), ..c });
        let twin = DecideCtx { curve: twin_curve.as_ref(), now_slot: s.t.key.slot, list_stale: false, risk: RiskSnapshot::default(), shadow: true, nonce_free: true, ..s.ctx(&engines, &lists) };
        let twin_d = decide(&s.t, &twin);
        let age = s.curve.as_ref().map(|c| c.create_slot);
        let older_or_unknown = match age {
            Some(None) => true,
            Some(Some(cs)) => s.t.key.slot >= cs && s.t.key.slot - cs > 300,
            None => false,
        };
        let age_skip = matches!(d, Decision::Skip(SkipReason::AgeUnknown | SkipReason::AgeOutOfRange));
        let want = s.t.key.lane == Lane::W && age_skip && older_or_unknown && twin_d.is_act();
        assert_eq!(got.is_some(), want, "draw {i}: decide {d:?}, the twin {twin_d:?}, age_out {got:?}, curve {:?}, trigger {:?}", s.curve, s.t);
        let Some(a) = got else { continue };
        let Decision::Act(plan) = twin_d else { unreachable!() };
        let c = s.curve.as_ref().expect("a copy has a curve");
        assert_eq!(d, Decision::Skip(a.skip.reason()), "draw {i}: the row's `skip` is the decision's");
        assert_eq!((a.class_ix, a.projected, &a.exit, a.creator), (plan.class_ix, plan.projected, &plan.exit, c.creator), "draw {i}: the copy opens on what an acted decision hands `open_trigger`");
        assert_eq!(a.age_slots, c.create_slot.map(|cs| s.t.key.slot - cs), "draw {i}");
        assert_eq!(a.skip == AgeSkip::AgeUnknown, c.create_slot.is_none(), "draw {i}");
        note("unknown", a.skip == AgeSkip::AgeUnknown);
        note("older", a.skip == AgeSkip::AgeOutOfRange);
        note("age 301", a.age_slots == Some(301));
        note("over 3000", a.age_slots.is_some_and(|x| x > 3_000));
        note("live", !s.shadow);
        note("live, the mint unchecked", !s.shadow && !c.mint_checked);
        note("live, provisional keys", !s.shadow && engines[s.engine].keys_pinned().provisional);
        note("live, past the deadline", !s.shadow && s.now_slot > s.t.key.slot);
        note("a stale list", s.list_stale);
        note("no free nonce", !s.nonce_free);
        note("the coin held", s.risk.mint_held());
        note("a cap would veto", s.risk.veto(s.risk.clamp_size(1_000_000_000)).is_some());
        note("a neutral, consistent wallet", a.class_ix != plan.class_ix || engines[s.engine].classes[a.class_ix].class != "hot");
    }
    // every kind was drawn, and none of our own state kept a copy out
    for k in ["unknown", "older", "age 301", "over 3000", "live", "live, the mint unchecked", "live, provisional keys", "live, past the deadline", "a stale list", "no free nonce", "the coin held", "a cap would veto", "a neutral, consistent wallet"] {
        assert!(opened.get(k).copied().unwrap_or(0) >= 20, "copies opened with `{k}`: {opened:?}");
    }
}

fn hot_list() -> Arc<ListSnapshot> {
    list_of(&[(LEAD, Role2::Wallet, "hot", None)])
}

fn ctx_of<'a>(engine: &'a EngineConfig, list: &'a ListSnapshot, curve: Option<&'a CurveState>, shadow: bool) -> DecideCtx<'a> {
    DecideCtx { engine, list, curve, now_slot: SLOT, kill_state: 0, gap: false, list_stale: false, risk: RiskSnapshot::default(), shadow, nonce_free: true }
}

/// WHEN it opens, by hand: a lane-W trigger whose decision is `Skip(AgeUnknown)`, or
/// `Skip(AgeOutOfRange)` with the coin OLDER than the row's maximum — never inside the window,
/// never age 0, never a trigger slot before the creation slot, never lane C, never without a
/// cached curve.  The copy carries the engine row, `R1` and the exit an acted decision's plan
/// carries, the age and the skip.
#[test]
fn review_b10_age_out_is_the_older_and_the_unknown_coins_of_lane_w() {
    let [engine, _] = engines();
    let list = hot_list();
    let t = trigger(Lane::W, pk(LEAD), 1_000_000_000, SLOT);
    let with_create = |cs: Option<u64>| CurveState { create_slot: cs, ..curve() };
    // inside the window: `decide` acts, no copy
    let inside = with_create(Some(SLOT - 300));
    let Decision::Act(plan) = decide(&t, &ctx_of(&engine, &list, Some(&inside), true)) else { panic!("age 300 acts") };
    assert_eq!(age_out(&t, &ctx_of(&engine, &list, Some(&inside), true)), None, "age 300 is the window's last slot");
    // one slot older: the skip, and the copy an acted decision would have opened
    let older = with_create(Some(SLOT - 301));
    assert_eq!(decide(&t, &ctx_of(&engine, &list, Some(&older), true)), Decision::Skip(SkipReason::AgeOutOfRange));
    let a = age_out(&t, &ctx_of(&engine, &list, Some(&older), true)).expect("age 301: skipped for age alone");
    assert_eq!((a.age_slots, a.skip, a.skip.reason()), (Some(301), AgeSkip::AgeOutOfRange, SkipReason::AgeOutOfRange));
    assert_eq!((a.class_ix, a.projected, &a.exit, a.creator), (plan.class_ix, plan.projected, &plan.exit, pk(9)), "the acted plan's row, R1 and exit");
    assert_eq!(a.exit.base, crate::engine_json::Base::Tick(1), "lane W: the flip");
    assert_eq!(serde_json::to_string(&a.skip).unwrap(), "\"age_out_of_range\"");
    // far older: the same family (the report buckets it apart)
    assert_eq!(age_out(&t, &ctx_of(&engine, &list, Some(&with_create(Some(SLOT - 5_000))), true)).map(|a| a.age_slots), Some(Some(5_000)));
    // the creation never seen
    let unknown = with_create(None);
    assert_eq!(decide(&t, &ctx_of(&engine, &list, Some(&unknown), true)), Decision::Skip(SkipReason::AgeUnknown));
    let a = age_out(&t, &ctx_of(&engine, &list, Some(&unknown), true)).expect("age unknown: skipped for age alone");
    assert_eq!((a.age_slots, a.skip, a.projected), (None, AgeSkip::AgeUnknown, plan.projected));
    assert_eq!(serde_json::to_string(&a.skip).unwrap(), "\"age_unknown\"");
    // never age 0, never a trigger slot before the creation slot — both `AgeOutOfRange` too
    for cs in [SLOT, SLOT + 1] {
        let c = with_create(Some(cs));
        assert_eq!(decide(&t, &ctx_of(&engine, &list, Some(&c), true)), Decision::Skip(SkipReason::AgeOutOfRange), "create slot {cs}");
        assert_eq!(age_out(&t, &ctx_of(&engine, &list, Some(&c), true)), None, "create slot {cs}: younger than the window is not this family");
    }
    // never without a cached curve: there are no reserves to price
    assert_eq!(decide(&t, &ctx_of(&engine, &list, None, true)), Decision::Skip(SkipReason::CurveUnknown));
    assert_eq!(age_out(&t, &ctx_of(&engine, &list, None, true)), None);
    // never lane C: a launch that is not in its creation slot is skipped, and opens nothing
    let creators = list_of(&[(LEAD, Role2::Creator, "good", None)]);
    let mut launch_t = trigger(Lane::C, pk(LEAD), 1_000_000_000, SLOT);
    launch_t.creator_launch = Some(launch(pk(LEAD)));
    for c in [older.clone(), unknown.clone()] {
        assert!(matches!(decide(&launch_t, &ctx_of(&engine, &creators, Some(&c), true)), Decision::Skip(SkipReason::AgeOutOfRange | SkipReason::AgeUnknown)));
        assert_eq!(age_out(&launch_t, &ctx_of(&engine, &creators, Some(&c), true)), None, "lane C");
    }
}

/// WHAT keeps a copy out: every population gate of step 4 and every curve check of step 5 —
/// and the class match before them — exactly as they keep a decision out.
#[test]
fn review_b10_age_out_applies_the_population_gates_and_the_curve_checks() {
    let [engine, _] = engines();
    let list = hot_list();
    let old = || CurveState { create_slot: Some(SLOT - 1_000), ..curve() };
    let t = || trigger(Lane::W, pk(LEAD), 1_000_000_000, SLOT);
    let opens = |t: &Trigger, c: &CurveState, list: &ListSnapshot| age_out(t, &ctx_of(&engine, list, Some(c), true)).is_some();
    assert!(opens(&t(), &old(), &list), "setup: the plain old coin opens a copy");
    // step 4: the trigger floor on the curve-side amount, the exact size, the curve's depth,
    // mayhem, the launcher's own buy
    assert!(opens(&trigger(Lane::W, pk(LEAD), 506_250_000, SLOT), &old(), &list), "exactly at the floor");
    assert!(!opens(&trigger(Lane::W, pk(LEAD), 506_249_999, SLOT), &old(), &list), "one lamport under the floor");
    let mut bound = t();
    bound.size_exact = false;
    bound.tokens_out = Some(34_000_000_000_000);
    assert!(!opens(&bound, &old(), &list), "a declared bound is not a size");
    assert!(opens(&t(), &CurveState { real_sol: MAX_CURVE_REAL_SOL_LAMPORTS, ..old() }, &list), "exactly 60 SOL is in the population");
    assert!(!opens(&t(), &CurveState { real_sol: MAX_CURVE_REAL_SOL_LAMPORTS + 1, ..old() }, &list), "a curve past 60 SOL");
    assert!(!opens(&t(), &CurveState { mayhem: true, ..old() }, &list), "a mayhem coin");
    assert!(!opens(&t(), &CurveState { launcher: pk(LEAD), ..old() }, &list), "the launcher buying their own coin");
    // step 5: complete, broken (no reserves, or a gap made it stale), a refused mint
    assert!(!opens(&t(), &CurveState { complete: true, ..old() }, &list), "a completed curve");
    assert!(!opens(&t(), &CurveState { vs: 0, ..old() }, &list), "no SOL reserve");
    assert!(!opens(&t(), &CurveState { vt: 0, ..old() }, &list), "no token reserve");
    assert!(!opens(&t(), &CurveState { stale: true, ..old() }, &list), "a curve a gap made stale");
    assert!(!opens(&t(), &CurveState { refused: true, ..old() }, &list), "a mint the cache says we refuse");
    // steps 1–2 came first: a sell, another venue, a lead the list does not carry as a wallet,
    // a class that does not act
    let mut sell = t();
    sell.side = Side::Sell;
    assert!(!opens(&sell, &old(), &list));
    let mut amm = t();
    amm.venue = Venue::Amm;
    assert!(!opens(&amm, &old(), &list));
    assert!(!opens(&trigger(Lane::W, pk(STRANGER), 1_000_000_000, SLOT), &old(), &list), "not listed");
    assert!(!opens(&t(), &old(), &list_of(&[(LEAD, Role2::Creator, "good", None)])), "listed as a creator only");
    assert!(!opens(&t(), &old(), &list_of(&[(LEAD, Role2::Wallet, "cold", None)])), "a class that does not act");
    assert!(!opens(&t(), &old(), &list_of(&[(LEAD, Role2::Wallet, "neutral", None)])), "a class no row maps");
    assert!(opens(&t(), &old(), &list_of(&[(LEAD, Role2::Wallet, "neutral", Some(true))])), "a consistent neutral wallet acts, so its copy opens");
}

/// WHAT does not: nothing of our own state.  The risk caps, the coin already held, the nonce
/// pool, the list's age, the engine's provisional keys, the trigger's deadline and the live
/// mint check keep a BUY out — a paper copy is opened all the same.  KILL / HALT and a gap are
/// `decide`'s own first skips: the trigger is then not an age skip at all, and nothing opens.
#[test]
fn review_b10_age_out_reads_none_of_our_own_state() {
    let [research, v2] = engines();
    let list = hot_list();
    let t = trigger(Lane::W, pk(LEAD), 1_000_000_000, SLOT);
    for (name, c) in [("older", CurveState { create_slot: Some(SLOT - 2_000), ..curve() }), ("unknown", CurveState { create_slot: None, mint_checked: false, token_program: None, ..curve() })] {
        let plain = age_out(&t, &ctx_of(&v2, &list, Some(&c), true)).unwrap_or_else(|| panic!("{name}: setup"));
        for shadow in [true, false] {
            for engine in [&research, &v2] {
                let mut ctx = ctx_of(engine, &list, Some(&c), shadow);
                ctx.list_stale = true;
                ctx.nonce_free = false;
                ctx.now_slot = SLOT + 50;
                ctx.risk = RiskSnapshot {
                    effective: Some(Risk { max_open_positions: 0, max_sol_per_position: 0.0, max_sol_per_hour: 0.0, failed_copy_fees_sol_per_hour: 0.0, credits_per_day: 0 }),
                    open_positions: 3,
                    in_flight_buys: 2,
                    hot_lamports: Some(0),
                    realised_loss_sol: 9.0,
                    max_loss_sol: 0.25,
                    mint_positions: 1,
                    max_positions_per_mint: 1,
                    ..RiskSnapshot::default()
                };
                let a = age_out(&t, &ctx).unwrap_or_else(|| panic!("{name}, shadow {shadow}: our own state must not keep a paper copy out"));
                assert_eq!((a.class_ix, a.projected, a.age_slots, a.skip), (plain.class_ix, plain.projected, plain.age_slots, plain.skip), "{name}, shadow {shadow}: and it is the same copy");
                // the decision itself is the age skip, whatever our state
                assert_eq!(decide(&t, &ctx), Decision::Skip(a.skip.reason()));
            }
        }
        // KILL / HALT and a gap: not an age skip, no copy
        for (kill_state, gap) in [(1, false), (2, false), (0, true)] {
            let mut ctx = ctx_of(&v2, &list, Some(&c), true);
            ctx.kill_state = kill_state;
            ctx.gap = gap;
            assert!(matches!(decide(&t, &ctx), Decision::Skip(SkipReason::Kill | SkipReason::Gap)));
            assert_eq!(age_out(&t, &ctx), None, "{name}: kill {kill_state}, gap {gap}");
        }
    }
}
