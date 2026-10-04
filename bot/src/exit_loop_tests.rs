//! Unit tests for `exit_loop.rs` (bot/SPEC.md §10.7): one per named transition of §7.4,
//! the §8.2 evaluator on every arm spec of §8.3, and the §7.3 nonce close-out's every path.
//! Split out of the module to keep the source file under the 900-line rule.

use super::*;

use crate::classify::{IxError, NotIncludedKind, Outcome};
use crate::engine_json::Base;
use crate::wire::code;

fn spec(base: Base) -> ExitSpecPinned {
    ExitSpecPinned {
        base,
        lead_sell_lam: 500_000_000,
        creator_sell_lam: 500_000_000,
        timeout_k: 90,
        overlay_flow: None,
        overlay_green: None,
        protect: true,
    }
}

fn obs(k: usize) -> SlotObs {
    SlotObs {
        k,
        price_end: 1.0 + k as f64 / 100.0,
        price_live: 1.0 + k as f64 / 100.0,
        buys_all_lam: 1_000_000,
        sells_all_lam: 100_000,
        lead_sold_lam: 0,
        creator_sold_lam: 0,
        vs_end: 30_000_000_000 + k as u64,
        vt_end: 1_073_000_000_000_000,
        n_trades: 3,
        broken: false,
    }
}

fn keys() -> EngineKeysPinned {
    EngineKeysPinned {
        deadline_offset_slots: 8,
        buy_slippage_bps: None,
        loaded_data_limit_buy: None,
        loaded_data_limit_sell: None,
        sell_slippage_bps: Some(200),
        sell_slippage_widen_bps: 100,
        sell_slippage_cap_bps: 500,
        sell_retry_max_attempts: 2,
        sell_retry_slow_interval_slots: 10,
        cu_limit_buy: 105_000,
        cu_limit_sell: 81_000,
        cu_limit_amm_sell: 127_000,
        max_trigger_age_ms: None,
        tips: crate::landing::Tips { buy: 1_100_000, sell: 1_000_000, jito_sell: 110_000 },
        priority_fee: (0, 0),
        provisional: false,
    }
}

// ---------------- the evaluator (§8.2)

#[test]
fn stay_before_tick() {
    let s = spec(Base::Tick(5));
    let mut st = EvalState::new(1_000, 1.0);
    let all: Vec<SlotObs> = (0..5).map(obs).collect();
    for k in 0..5 {
        assert_eq!(evaluate(&s, &all, k, &mut st), Verdict::Stay { overlay: None }, "k {k}");
    }
}

#[test]
fn scheduled_sell_at_tick() {
    let flip = spec(Base::Tick(1));
    let mut st = EvalState::new(1_000, 1.0);
    let all: Vec<SlotObs> = (0..3).map(obs).collect();
    assert_eq!(evaluate(&flip, &all, 0, &mut st), Verdict::Stay { overlay: None });
    assert_eq!(evaluate(&flip, &all, 1, &mut st), Verdict::Sell { tokens: 1_000, reason: Reason::Scheduled });
    let hold5 = spec(Base::Tick(5));
    let mut st = EvalState::new(1_000, 1.0);
    let all: Vec<SlotObs> = (0..6).map(obs).collect();
    assert_eq!(evaluate(&hold5, &all, 4, &mut st), Verdict::Stay { overlay: None });
    assert_eq!(evaluate(&hold5, &all, 5, &mut st), Verdict::Sell { tokens: 1_000, reason: Reason::Scheduled });
}

#[test]
fn lead_sell_interrupt_k0_after_fill_only() {
    let s = spec(Base::Tick(5));
    let mut st = EvalState::new(1_000, 1.0);
    // k = 0 with the lead's sell counted only AFTER our fill's (txi, intra) — the builder of
    // `SlotObs` applies that filter; the evaluator reads the field it is given
    let mut o0 = obs(0);
    o0.lead_sold_lam = 500_000_000;
    assert_eq!(evaluate(&s, &[o0], 0, &mut st), Verdict::Sell { tokens: 1_000, reason: Reason::LeadSell });
    // one lamport below the threshold is not an interrupt
    let mut o0 = obs(0);
    o0.lead_sold_lam = 499_999_999;
    let mut st = EvalState::new(1_000, 1.0);
    assert_eq!(evaluate(&s, &[o0], 0, &mut st), Verdict::Stay { overlay: None });
    // protect off: the same slot does not interrupt
    let mut off = spec(Base::Tick(5));
    off.protect = false;
    let mut o0 = obs(0);
    o0.lead_sold_lam = 5_000_000_000;
    let mut st = EvalState::new(1_000, 1.0);
    assert_eq!(evaluate(&off, &[o0], 0, &mut st), Verdict::Stay { overlay: None });
}

#[test]
fn creator_sell_interrupt() {
    let s = spec(Base::Tick(5));
    let mut st = EvalState::new(1_000, 1.0);
    let mut o = obs(2);
    o.creator_sold_lam = 600_000_000;
    assert_eq!(evaluate(&s, &[o], 2, &mut st), Verdict::Sell { tokens: 1_000, reason: Reason::CreatorSell });
}

#[test]
fn timeout_is_a_sell_not_a_cutoff() {
    // the timeout SELLS at k = 90 ...
    let s = spec(Base::Tick(120));
    let mut st = EvalState::new(1_000, 1.0);
    assert_eq!(evaluate(&s, &[obs(89)], 89, &mut st), Verdict::Stay { overlay: None });
    assert_eq!(evaluate(&s, &[obs(90)], 90, &mut st), Verdict::Sell { tokens: 1_000, reason: Reason::Timeout });
    // ... and on a RUNNING loop it only raises alarm 3: the loop keeps sending past it
    let mut l = SellLoop::start(100);
    l.phase = Phase::Slow;
    l.sends = 40;
    let steps = on_boundary(&mut l, PosState::Selling, 200, &keys(), KILL_NONE, false);
    assert!(steps.iter().any(|s| matches!(s, LoopStep::Send { .. })), "the loop still sends: {steps:?}");
}

#[test]
fn complete_curve_interrupts() {
    let s = spec(Base::Tick(50));
    let mut st = EvalState::new(1_000, 1.0);
    st.complete = true;
    assert_eq!(evaluate(&s, &[obs(3)], 3, &mut st), Verdict::Sell { tokens: 1_000, reason: Reason::Complete });
}

#[test]
fn arm_specs_are_the_live_evaluator() {
    // every §8.3 arm is an `ExitSpecPinned` VALUE through the ONE evaluator
    let all: Vec<SlotObs> = (0..12).map(obs).collect();
    // flip
    let mut st = EvalState::new(100, 1.0);
    assert!(matches!(evaluate(&spec(Base::Tick(1)), &all, 1, &mut st), Verdict::Sell { reason: Reason::Scheduled, .. }));
    // hold6 = ladder_D [(6, 100)]
    let mut st = EvalState::new(100, 1.0);
    let d = spec(Base::Ladder(vec![(6, 100)]));
    assert_eq!(evaluate(&d, &all, 5, &mut st), Verdict::Stay { overlay: None });
    assert_eq!(evaluate(&d, &all, 6, &mut st), Verdict::Sell { tokens: 100, reason: Reason::Scheduled });
    // a real ladder sells its chunks in order and the last chunk sells the rest
    let mut st = EvalState::new(100, 1.0);
    let l = spec(Base::Ladder(vec![(1, 30), (2, 17), (3, 17)]));
    assert_eq!(evaluate(&l, &all, 1, &mut st), Verdict::Sell { tokens: 30, reason: Reason::Scheduled });
    st.remaining -= 30;
    assert_eq!(evaluate(&l, &all, 2, &mut st), Verdict::Sell { tokens: 17, reason: Reason::Scheduled });
    st.remaining -= 17;
    assert_eq!(evaluate(&l, &all, 3, &mut st), Verdict::Sell { tokens: 53, reason: Reason::Scheduled }, "the last chunk sells the rest");
    // flow_all: stays while the flow is positive, k < cap and the price holds the stop
    let mut flow = spec(Base::Tick(1));
    flow.overlay_flow = Some((10, 0.90));
    let mut st = EvalState::new(100, 1.0);
    assert_eq!(evaluate(&flow, &all, 1, &mut st), Verdict::Stay { overlay: Some("flow") });
    // ... and sells at the cap
    let mut st = EvalState::new(100, 1.0);
    assert!(matches!(evaluate(&flow, &all, 10, &mut st), Verdict::Sell { reason: Reason::Scheduled, .. }), "the cap ends the stay");
    // ... and on a negative flow
    let mut o = obs(2);
    o.buys_all_lam = 0;
    o.sells_all_lam = 5_000_000;
    let mut st = EvalState::new(100, 1.0);
    assert!(matches!(evaluate(&flow, &[o], 2, &mut st), Verdict::Sell { .. }));
    // ... and under the 0.90 stop from the peak
    let mut o = obs(2);
    o.price_live = 0.5;
    let mut st = EvalState::new(100, 1.0);
    st.peak = 1.0;
    assert!(matches!(evaluate(&flow, &[o], 2, &mut st), Verdict::Sell { .. }));
    // green1: one deferral only
    let mut green = spec(Base::Tick(6));
    green.overlay_green = Some(1.10);
    let mut up = obs(6);
    up.price_end = 2.0;
    let prev = SlotObs { price_end: 1.0, ..obs(5) };
    let mut st = EvalState::new(100, 1.0);
    assert_eq!(evaluate(&green, &[prev, up], 6, &mut st), Verdict::Stay { overlay: Some("green") });
    assert_eq!(st.deferrals, 1);
    let mut up7 = obs(7);
    up7.price_end = 4.0;
    let prev7 = SlotObs { price_end: 1.0, ..obs(6) };
    assert!(matches!(evaluate(&green, &[prev7, up7], 7, &mut st), Verdict::Sell { .. }), "the deferral is used up");
}

// ---------------- the sell loop (§7.4)

#[test]
fn n6003_widens_allowance_capped() {
    let k = keys();
    let mut l = SellLoop::start(10);
    assert_eq!(l.allowance(&k).bps(), Ok(200));
    for want in [300, 400, 500, 500, 500] {
        on_outcome(&mut l, &BotAction::RePriceWiden, false, 0, 10, 0);
        assert_eq!(l.allowance(&k).bps(), Ok(want), "n6003 = {}", l.n6003);
    }
    // two consecutive 6003 raise alarm 1
    let mut l = SellLoop::start(10);
    let first = on_outcome(&mut l, &BotAction::RePriceWiden, false, 0, 10, 0);
    assert!(!first.iter().any(|s| matches!(s, LoopStep::Alarm { level: 1, .. })));
    let second = on_outcome(&mut l, &BotAction::RePriceWiden, false, 0, 10, 0);
    assert!(second.iter().any(|s| matches!(s, LoopStep::Alarm { level: 1, .. })));
    // a non-inclusion resets the run and does NOT widen
    let n = l.n6003;
    on_outcome(&mut l, &BotAction::NextSend, false, 0, 10, 0);
    assert_eq!(l.n6003, n);
    assert_eq!(l.consecutive_6003, 0);
}

#[test]
fn fast_to_slow_after_max_attempts() {
    let k = keys(); // max_attempts 2, slow interval 10
    let mut l = SellLoop::start(100);
    let s1 = on_boundary(&mut l, PosState::Selling, 100, &k, KILL_NONE, false);
    assert_eq!(s1, vec![LoopStep::Send { template: Template::Sell, slot: 100 }]);
    assert_eq!(l.next_send_slot, 101);
    let s2 = on_boundary(&mut l, PosState::Selling, 101, &k, KILL_NONE, false);
    assert_eq!(s2, vec![LoopStep::Send { template: Template::Sell, slot: 101 }]);
    // sends == 2 == max_attempts → the slow phase, alarm 2
    let s3 = on_boundary(&mut l, PosState::Selling, 102, &k, KILL_NONE, false);
    assert_eq!(l.phase, Phase::Slow);
    assert!(s3.iter().any(|s| matches!(s, LoopStep::Alarm { level: 2, .. })));
    assert!(s3.iter().any(|s| matches!(s, LoopStep::Send { .. })));
    assert_eq!(l.next_send_slot, 112, "one send every 10 slots");
    assert!(on_boundary(&mut l, PosState::Selling, 111, &k, KILL_NONE, false).is_empty());
    assert!(on_boundary(&mut l, PosState::Selling, 112, &k, KILL_NONE, false).iter().any(|s| matches!(s, LoopStep::Send { .. })));
}

#[test]
fn failed_copy_cap_forces_slow() {
    let k = keys();
    let mut l = SellLoop::start(100);
    let s = on_boundary(&mut l, PosState::Selling, 100, &k, KILL_NONE, true);
    assert_eq!(l.phase, Phase::Slow, "the failed-copy budget switches the loop to slow at once");
    assert!(s.iter().any(|st| matches!(st, LoopStep::Alarm { level: 2, .. })));
}

#[test]
fn send3_confirmed_uses_fallback() {
    let mut l = SellLoop::start(100);
    let k = keys();
    on_boundary(&mut l, PosState::Selling, 100, &k, KILL_NONE, false); // send 1
    on_outcome(&mut l, &BotAction::NextSend, true, 0, 100, 0);
    assert_eq!(l.template, Template::Sell, "send 1 is sell_keep");
    on_boundary(&mut l, PosState::Selling, 101, &k, KILL_NONE, false); // send 2
    on_outcome(&mut l, &BotAction::NextSend, true, 0, 101, 0);
    assert_eq!(l.template, Template::Fallback, "send 3 on, with a CONFIRMED amount, is the fallback");
    // while the amount is NOT confirmed, `sell_keep` stays
    let mut l2 = SellLoop::start(100);
    l2.sends = 5;
    on_outcome(&mut l2, &BotAction::NextSend, false, 0, 100, 0);
    assert_eq!(l2.template, Template::Sell);
}

#[test]
fn code_6005_switches_to_amm() {
    let mut l = SellLoop::start(100);
    let steps = on_outcome(&mut l, &BotAction::SwitchToAmm, true, 0, 100, 0);
    assert_eq!(l.template, Template::AmmSell);
    assert!(steps.contains(&LoopStep::SwitchToAmm));
    assert!(steps.iter().any(|s| matches!(s, LoopStep::Alarm { level: 5, .. })));
}

#[test]
fn code_215_pauses_forever() {
    let mut l = SellLoop::start(100);
    let steps = on_outcome(&mut l, &BotAction::PauseFrozen215, true, 1_000_000, 100, 0);
    assert!(steps.contains(&LoopStep::Pause(PauseReason::Frozen215)));
    assert!(!steps.iter().any(|s| matches!(s, LoopStep::Send { .. })), "no further send of any form");
    // and the boundary of a paused position sends nothing
    assert!(on_boundary(&mut l, PosState::Paused { why: PauseReason::Frozen215 }, 101, &keys(), KILL_NONE, false).is_empty());
}

#[test]
fn code_225_pauses_forever() {
    for code_ in [code::BASE_MINT_IS_WSOL, code::QUOTE_MINT_NOT_WSOL, code::WRONG_AMM_PROGRAM, code::TOO_MANY_ACCOUNTS, code::BAD_TOKEN_ACCOUNT, code::WRONG_PUMP_PROGRAM, code::MISSING_SIGNATURE] {
        let mut l = SellLoop::start(100);
        l.template = Template::AmmSell;
        let map = crate::templates::IndexMap {
            template: Template::AmmSell,
            envelope: crate::types::EnvelopeKind::Legacy,
            roles: vec![
                (crate::templates::Role::CuLimit, 0),
                (crate::templates::Role::CuPrice, 1),
                (crate::templates::Role::CreateAta, 2),
                (crate::templates::Role::SellKeepAmm, 3),
                (crate::templates::Role::CloseWsol, 4),
                (crate::templates::Role::Tip, 5),
            ],
        };
        let action = crate::classify::classify(&map, &Outcome::Failed { index: 3, err: IxError::Custom(code_) });
        assert_eq!(action, BotAction::PauseAmmPersistent, "code {code_} at sell_keep_amm");
        let steps = on_outcome(&mut l, &action, true, 1_000_000, 100, 0);
        assert!(steps.contains(&LoopStep::Pause(PauseReason::AmmPersistent)));
        assert!(!steps.iter().any(|s| matches!(s, LoopStep::Send { .. })));
    }
}

#[test]
fn our_codes_at_sell_keep_pause_the_lane() {
    // DECISIONS 43 / SPEC §7.4: 201 / 202 / 203 / 204 / 213 / 221 / 222 at `sell_keep` are a
    // template bug — no further automatic send of ANY form, not even the fallback
    let map = crate::templates::IndexMap {
        template: Template::Sell,
        envelope: crate::types::EnvelopeKind::Legacy,
        roles: vec![
            (crate::templates::Role::CuLimit, 0),
            (crate::templates::Role::CuPrice, 1),
            (crate::templates::Role::SellKeep, 2),
            (crate::templates::Role::Close, 3),
            (crate::templates::Role::Tip, 4),
        ],
    };
    for c in [201u32, 202, 203, 204, 213, 221, 222] {
        let action = crate::classify::classify(&map, &Outcome::Failed { index: 2, err: IxError::Custom(c) });
        assert_eq!(action, BotAction::PauseTemplateBug { code: c, alarm: 4 });
        let mut l = SellLoop::start(100);
        l.sends = 5;
        let steps = on_outcome(&mut l, &action, true, 500_000, 100, 0);
        assert!(steps.contains(&LoopStep::Pause(PauseReason::TemplateBug(c))), "code {c}");
        assert_ne!(l.template, Template::Fallback, "the fallback carries the SAME account list");
    }
}

#[test]
fn amm_6053_pauses_dust() {
    // ≤ 1,000 base units: dust with EVERY recipient → paused, written off
    let mut l = SellLoop::start(100);
    let steps = on_outcome(&mut l, &BotAction::AmmBuybackRejected, true, 1_000, 100, 0);
    assert!(steps.contains(&LoopStep::Pause(PauseReason::Dust6053)));
    // above the dust bound: the recipients moved — refresh, alarm, the position STAYS OPEN
    let mut l = SellLoop::start(100);
    let steps = on_outcome(&mut l, &BotAction::AmmBuybackRejected, true, 1_001, 100, 0);
    assert!(steps.contains(&LoopStep::RefreshAmmConfig));
    assert!(!steps.iter().any(|s| matches!(s, LoopStep::Pause(_))));
}

#[test]
fn code_214_reconcile_a_b_c() {
    let mut l = SellLoop::start(100);
    assert_eq!(on_outcome(&mut l, &BotAction::Reconcile214, true, 0, 100, 0), vec![LoopStep::Reconcile214]);
    // (a) our keep-0 sell is confirmed landed → closed
    let mut l = SellLoop::start(100);
    assert_eq!(on_outcome(&mut l, &BotAction::SellLanded, true, 0, 140, 990_000_000), vec![LoopStep::Close { slot: 140, sol_out: 990_000_000 }]);
    // (b) the buy is unconfirmed → the nonce decides, never this code
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_nonce(NonceNow::Unchanged), CloseStep::SendReclaim);
    // (c) confirmed, no sell landed → the account decides: tokens → reopen, absent → closed
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_seeded(Some(42), 150), CloseStep::Opened { slot: 150 });
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_seeded(None, 150), CloseStep::Dead { why: "seeded account absent" });
}

#[test]
fn code_223_sweeps() {
    let mut l = SellLoop::start(100);
    let steps = on_outcome(&mut l, &BotAction::Sweep223, true, 0, 100, 0);
    assert!(steps.contains(&LoopStep::Sweep));
    assert!(steps.iter().any(|s| matches!(s, LoopStep::Alarm { level: 4, .. })));
}

#[test]
fn close_error_drops_close() {
    let mut l = SellLoop::start(100);
    on_outcome(&mut l, &BotAction::DropClose, true, 0, 100, 0);
    assert!(l.close_dropped, "the next send goes without the CloseAccount; a SWEEP recovers the rent later");
}

#[test]
fn halt_pauses_kill_keeps_selling() {
    let k = keys();
    // KILL: no new intents, but the exits keep going
    let mut l = SellLoop::start(100);
    let s = on_boundary(&mut l, PosState::Selling, 100, &k, KILL_KILL, false);
    assert!(s.iter().any(|st| matches!(st, LoopStep::Send { .. })));
    // HALT: even the sells stop; the position is paused by the operator
    let mut l = SellLoop::start(100);
    let s = on_boundary(&mut l, PosState::Selling, 100, &k, KILL_HALT, false);
    assert_eq!(s, vec![LoopStep::Pause(PauseReason::Operator)]);
}

#[test]
fn gap_over_open_position_sells_unless_balances_hold() {
    assert_eq!(on_gap(Some(10), 10, Some(5), 5), GapVerdict::Resume);
    assert_eq!(on_gap(Some(11), 10, Some(6), 5), GapVerdict::Resume);
    assert_eq!(on_gap(Some(9), 10, Some(5), 5), GapVerdict::SellUnknown);
    assert_eq!(on_gap(None, 10, Some(5), 5), GapVerdict::SellUnknown, "a read we could not make is not evidence");
}

// ---------------- the nonce close-out (§7.3)

#[test]
fn reclaim_state_machine_all_paths() {
    let wait = 8;
    // path A: the nonce never moved → RECLAIM → the RECLAIM landed → dead, nonce free
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_deadline(), CloseStep::ReadNonce);
    assert_eq!(co.on_nonce(NonceNow::Unchanged), CloseStep::SendReclaim);
    assert_eq!(co.on_nonce(NonceNow::ChangedByReclaim), CloseStep::Dead { why: "reclaimed" });
    // path B: nothing changed for `reclaim_wait_slots` → re-send the SAME bytes
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_nonce(NonceNow::Unchanged), CloseStep::SendReclaim);
    for _ in 0..wait - 1 {
        assert_eq!(co.on_slot(wait), CloseStep::Wait);
    }
    assert_eq!(co.on_slot(wait), CloseStep::ResendReclaim);
    // path C: a copy consumed the nonce → statuses → opened
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_nonce(NonceNow::ChangedByCopy), CloseStep::PollStatuses);
    assert_eq!(co.on_statuses(&[CopyStatus::Landed { slot: 111 }], wait), CloseStep::Opened { slot: 111 });
    // path D: the one included copy failed → dead
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_statuses(&[CopyStatus::Failed], wait), CloseStep::Dead { why: "copy failed" });
    // path E: ZERO statuses while the nonce moved → never "dead" on silence: re-poll, then
    // the seeded account decides
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_nonce(NonceNow::ChangedUnknown), CloseStep::PollStatuses);
    for _ in 0..wait - 1 {
        assert_eq!(co.on_statuses(&[], wait), CloseStep::PollStatusesAgain);
    }
    assert_eq!(co.on_statuses(&[], wait), CloseStep::ReadSeeded);
    assert_eq!(co.on_seeded(Some(7), 150), CloseStep::Opened { slot: 150 });
    // review F1 (2026-10-03): an EMPTY seeded account ends the close-out (it used to alarm and wait
    // for ever, holding an open-position slot)
    assert_eq!(CloseOut::new(100).on_seeded(Some(0), 150), CloseStep::Dead { why: "seeded account empty" });
    // path F: a second RECLAIM is never sent while one is outstanding
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_nonce(NonceNow::Unchanged), CloseStep::SendReclaim);
    assert_eq!(co.on_nonce(NonceNow::Unchanged), CloseStep::Wait);
}

#[test]
fn gap_forces_nonce_read() {
    // a gap over [trigger_slot, deadline + 1] runs steps 2 AND 5 before any transition
    let mut co = CloseOut::new(100);
    assert_eq!(co.on_gap(), [CloseStep::ReadNonce, CloseStep::PollStatuses]);
    assert!(!co.reclaim_sent, "the gap itself decides nothing");
}

#[test]
fn not_included_is_never_a_verdict() {
    // the BUY's non-inclusion is the nonce's business, not the classifier's (§7.2)
    let map = crate::templates::IndexMap {
        template: Template::Buy,
        envelope: crate::types::EnvelopeKind::Legacy,
        roles: vec![(crate::templates::Role::AdvanceNonce, 0), (crate::templates::Role::Buy, 6)],
    };
    assert_eq!(
        crate::classify::classify(&map, &Outcome::NotIncluded(NotIncludedKind::BlockhashNotFound)),
        BotAction::VerdictByNonce
    );
}

// ---------------- review batch 9 (2026-10-04): the target's chain (`Base::Chain`)
//
// `docs/review_2026-10-03/fixes/batch9_arms.md`.  The rule is the study's
// (`research/docs/study_final/results/06_tails_exit_replay/tails_replay.py:99-125`): chunks
// chained from the slot the previous chunk landed in, and ONE conditional element — a chunk that
// comes due is held while the price is at least 1.10 × the price at the previous chunk, then
// looked at again one tick later.  A hold, never an early sell.

fn chain(chunks: &[(usize, u8)], cap: Option<u32>, timeout_k: usize) -> ExitSpecPinned {
    let mut s = spec(Base::Chain { chunks: chunks.to_vec(), defer: crate::engine_json::Deferral { num: 11, den: 10, cap } });
    s.protect = false;
    s.timeout_k = timeout_k;
    s
}

/// One closed slot whose market price is `vs / 1_000_000`.
fn priced(k: usize, vs: u64) -> SlotObs {
    SlotObs { vs_end: vs, vt_end: 1_000_000, price_end: vs as f64 / 1e6, ..obs(k) }
}

/// What one walk over a path saw: the sales `(k, tokens, reason)`, the holds `(k, overlay)`, and
/// the deferrals counted.
type Walk = (Vec<(usize, u128, Reason)>, Vec<(usize, &'static str)>, u32);

/// `prices[k]` → the dense observations `k = 0..`.
fn path(prices: &[u64]) -> Vec<SlotObs> {
    prices.iter().enumerate().map(|(k, vs)| priced(k, *vs)).collect()
}

/// His L40 with the uncapped hold, the study's timing (slot `k` is closed when step `k` runs).
/// The first chunk goes at its slot (1.09 × the slot before is not a hold); the second is due
/// SIX slots after the first LANDED.  One unit under 1.10 × the price at the first chunk it is
/// sold there; at exactly 1.10 × (`≥`) it is held, looked at again one tick (6 slots) later, and
/// sold then.
#[test]
fn review_b9_chain_holds_a_due_chunk_while_the_price_is_110_percent_of_the_previous_chunk() {
    let s = chain(&[(1, 40), (7, 60)], None, 90);
    let walk = |at_7: u64| -> Walk {
        //            k: 0      1      2..6 (flat)                         7     8..12                              13
        let prices = [1_000, 1_090, 1_090, 1_090, 1_090, 1_090, 1_090, at_7, 1_300, 1_300, 1_300, 1_300, 1_300, 1_198];
        let all = path(&prices);
        let mut st = EvalState::new(1_000, 1.0);
        let (mut sold, mut holds) = (Vec::new(), Vec::new());
        for k in 1..all.len() {
            st.remaining = 1_000 - sold.iter().map(|(_, t, _): &(usize, u128, Reason)| *t).sum::<u128>();
            match evaluate(&s, &all[..=k], k, &mut st) {
                Verdict::Sell { tokens, reason } => sold.push((k, tokens, reason)),
                Verdict::Stay { overlay: Some(o) } => holds.push((k, o)),
                Verdict::Stay { overlay: None } => {}
            }
        }
        (sold, holds, st.chain.deferrals)
    };
    // 10 × 1_198 = 11_980 < 11 × 1_090 = 11_990: one unit under the line, no hold
    assert_eq!(walk(1_198), (vec![(1, 400, Reason::Scheduled), (7, 600, Reason::Scheduled)], vec![], 0), "40 % at slot 1, the rest six slots after it landed");
    // 10 × 1_199 = 11_990 = 11 × 1_090: at least 1.10 × the previous chunk's price holds the chunk
    assert_eq!(
        walk(1_199),
        (vec![(1, 400, Reason::Scheduled), (13, 600, Reason::Deferred)], vec![(7, "defer")], 1),
        "held at 7, looked at again one tick (6 slots) later: 1_198 is under the line, sold"
    );
}

/// Before any chunk has landed the reference is the slot BEFORE the first chunk first came due,
/// and a deferral does not move it: his D (`[(6, 100)]`) with the price at 1.15 × slot 5 in slot
/// 6 and 1.12 × slot 5 in slot 7 — under 1.10 × slot 6, still over 1.10 × slot 5 — holds twice
/// and sells at 8.  The cap counts deferrals of ONE chunk: capped at one, it sells at 7.
#[test]
fn review_b9_a_first_chunk_is_measured_against_the_slot_before_it_came_due_and_the_cap_is_per_chunk() {
    let prices = [1_000, 1_000, 1_000, 1_000, 1_000, 1_000, 1_150, 1_120, 1_050, 1_050];
    let all = path(&prices);
    let run = |s: &ExitSpecPinned| -> (Vec<(usize, u128, Reason)>, u32) {
        let mut st = EvalState::new(1_000, 1.0);
        let mut log = Vec::new();
        for k in 1..all.len() {
            if let Verdict::Sell { tokens, reason } = evaluate(s, &all[..=k], k, &mut st) {
                log.push((k, tokens, reason));
                break;
            }
        }
        (log, st.chain.deferrals)
    };
    assert_eq!(run(&chain(&[(6, 100)], None, 90)), (vec![(8, 1_000, Reason::Deferred)], 2), "held at 6 and at 7 against slot 5");
    assert_eq!(run(&chain(&[(6, 100)], Some(1), 90)), (vec![(7, 1_000, Reason::Deferred)], 1), "one deferral, one slot");
    assert_eq!(run(&chain(&[(6, 100)], Some(0), 90)), (vec![(6, 1_000, Reason::Scheduled)], 0), "no deferral allowed: the plain hold6");
    // a quiet path: nothing is held, and nothing sells before its slot — a hold, never an early sell
    let flat = path(&[1_000; 10]);
    let mut st = EvalState::new(1_000, 1.0);
    for k in 1..6 {
        assert_eq!(evaluate(&chain(&[(6, 100)], None, 90), &flat[..=k], k, &mut st), Verdict::Stay { overlay: None }, "k {k}");
    }
    assert_eq!(evaluate(&chain(&[(6, 100)], None, 90), &flat[..=6], 6, &mut st), Verdict::Sell { tokens: 1_000, reason: Reason::Scheduled });
}

/// At a live boundary only slot `k − 1` is closed, and the rule reads the END price of the slot
/// a chunk is due in: every decision of the chain is the study's, taken one boundary later — the
/// lag is one slot for every chunk, it does not add up from chunk to chunk.
#[test]
fn review_b9_chain_on_closed_data_decides_one_boundary_after_the_study() {
    let s = chain(&[(1, 40), (7, 60)], None, 90);
    let all = path(&[1_000; 12]);
    let mut st = EvalState::new(1_000, 1.0);
    let mut log = Vec::new();
    for k in 0..all.len() {
        st.remaining = 1_000 - log.iter().map(|(_, t): &(usize, u128)| *t).sum::<u128>();
        // the boundary that opens slot k: slots 0..k-1 are closed
        if let Verdict::Sell { tokens, .. } = evaluate(&s, &all[..k], k, &mut st) {
            log.push((k, tokens));
        }
    }
    assert_eq!(log, vec![(2, 400), (8, 600)], "the study's slots 1 and 7, each decided at the next boundary");
}

/// A chunk that comes due on the horizon sells everything that is left, not its own share
/// (`tails_replay.py:121` `if last or k >= hz`); the horizon is the spec's timeout.
#[test]
fn review_b9_a_chunk_due_on_the_horizon_sells_the_rest() {
    let s = chain(&[(10, 30), (12, 20), (14, 50)], None, 12);
    let all = path(&[1_000; 14]);
    let mut st = EvalState::new(1_000, 1.0);
    assert_eq!(evaluate(&s, &all[..=10], 10, &mut st), Verdict::Sell { tokens: 300, reason: Reason::Scheduled });
    st.remaining = 700;
    assert_eq!(evaluate(&s, &all[..=11], 11, &mut st), Verdict::Stay { overlay: None });
    assert_eq!(evaluate(&s, &all[..=12], 12, &mut st), Verdict::Sell { tokens: 700, reason: Reason::Scheduled }, "the second of three chunks, due on the horizon: everything");
    // and the state of every other base is untouched by all this
    let mut st = EvalState::new(1_000, 1.0);
    let _ = evaluate(&spec(Base::Tick(5)), &all[..=5], 5, &mut st);
    let _ = evaluate(&spec(Base::Ladder(vec![(6, 100)])), &all[..=6], 6, &mut st);
    assert_eq!(st.chain, ChainState::default());
}
