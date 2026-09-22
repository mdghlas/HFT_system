//! `paper.rs` — the named tests of bot/SPEC.md §10.8.
//!
//! The fixtures are copied VERBATIM out of the read-only archive (`study_archive/rows/`, one
//! lane-W `pump_curve` row of `triggers_20260916T162110Z.jsonl.gz` and its tail of
//! `tails_20260916T163028Z.jsonl.gz`, join key `(W, C73Hx…pump, 447568494, 7qjDDv…, 1224)`).
//! Nothing here writes to the archive.

use serde_json::Value;
use solana_pubkey::Pubkey;

use super::*;
use crate::exit_loop::Reason;
use crate::wire::events::{Trade, TradeTail};

const ROW: &str = "tests/fixtures/row_laneW_C73Hx_447568494.json";
const TAIL: &str = "tests/fixtures/tail_laneW_C73Hx_447568494.json";

fn row() -> Value {
    serde_json::from_str(&std::fs::read_to_string(ROW).expect("row fixture")).expect("row json")
}

fn tail() -> Value {
    serde_json::from_str(&std::fs::read_to_string(TAIL).expect("tail fixture")).expect("tail json")
}

fn u64s(v: &Value, key: &str) -> Vec<u64> {
    v[key].as_array().expect(key).iter().map(|x| x.as_u64().unwrap_or(0)).collect()
}

fn i64s(v: &Value, key: &str) -> Vec<i64> {
    v[key].as_array().expect(key).iter().map(|x| x.as_i64().unwrap_or(0)).collect()
}

fn f64s(v: &Value, key: &str) -> Vec<f64> {
    v[key].as_array().expect(key).iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()
}

/// The study's own five-decimal rounding before the comparison (`recorder.rs:1150-1152` `r5`).
fn r5(x: f64) -> f64 {
    (x * 1e5).round() / 1e5
}

/// `SlotObs` k = 0..20 rebuilt from ONE row's serialised vectors.  `flow_all_lam()` is fed from
/// `net_lam_k` **for the parity test only** (SPEC §10.8): the recorded `flow` sim read the
/// non-affiliated `net_lam`, which needs the fill-time affiliation detector the bot does not
/// have (`exits.md:285-289`); the acting arm reads `buys_all − sells_all`.
fn slots_from_row(r: &Value, net_as_flow: bool) -> Vec<SlotObs> {
    let vs = u64s(r, "vs_end_k");
    let vt = u64s(r, "vt_end_k");
    let net = i64s(r, "net_lam_k");
    let buys = f64s(r, "buys_all_k");
    let sells = f64s(r, "sells_all_k");
    let lead = u64s(r, "lead_sell_lam_k");
    let creator = u64s(r, "creator_sell_lam_k");
    (0..vs.len())
        .map(|k| {
            let (b, s) = if net_as_flow {
                (net[k].max(0) as u64, (-net[k]).max(0) as u64)
            } else {
                // `buys_all_k` / `sells_all_k` are SOL on the 1e-6 grid (`facts/streams.md:275`)
                ((buys[k] * 1e9).round() as u64, (sells[k] * 1e9).round() as u64)
            };
            SlotObs {
                k,
                price_end: if vt[k] == 0 { 0.0 } else { vs[k] as f64 / vt[k] as f64 },
                price_live: 0.0,
                buys_all_lam: b,
                sells_all_lam: s,
                lead_sold_lam: lead[k],
                creator_sold_lam: creator[k],
                vs_end: vs[k],
                vt_end: vt[k],
                n_trades: 0,
                broken: false,
            }
        })
        .collect()
}

fn spec(base: Base, protect: bool) -> ExitSpecPinned {
    ExitSpecPinned {
        base,
        lead_sell_lam: 500_000_000,
        creator_sell_lam: 500_000_000,
        timeout_k: HORIZON_K,
        overlay_flow: None,
        overlay_green: None,
        protect,
    }
}

// ------------------------------------------------------------------ §10.8 the parity test

/// **`arms_reproduce_recorded_sims`** — the bot's arms, run through the ONE evaluator on the
/// replay timing, reproduce the row's stored `sim` figures at fill position **0 and 1** and at
/// both paper sizes, to 1e-9 per SOL after the study's own five-decimal rounding.
///
/// Deviation from SPEC §10.8, which names `hold6`: the archive's `sim` block has **no** `hold6`
/// policy (`SHARED_POLICIES` = flip, flow, ladder, trail, hold5, hold10, oracle,
/// `recorder.rs:2436`), so the ladder-family tick is checked as `hold10` — the same `Base::Tick`
/// code path one slot family further out.  The `ladder` sim is `curve::simulate_ladder`, which
/// `exits.md:150-151` states cannot be written as a `BaseExit::Ladder` at all (its quick chunk
/// lands in the fill slot), so it is not an arm and is not compared.
#[test]
fn arms_reproduce_recorded_sims() {
    let r = row();
    assert_eq!(r["lane"], "W");
    assert_eq!(r["venue"], "pump_curve");
    let market = slots_from_row(&r, false);
    let net_flow = slots_from_row(&r, true);
    let mut checked = 0;
    for size_lam in PAPER_SIZES_LAM {
        let size_key = format!("{}", size_lam / 1_000_000_000);
        for pos in ["0", "1"] {
            let p = &r["positions"][pos];
            let (vs, vt) = (p["vs"].as_u64().unwrap(), p["vt"].as_u64().unwrap());
            let f = fill(vs, vt, size_lam).expect("the fixture's fill is possible");
            let stored = &r["sim"][&size_key][pos];
            for (name, base, flow) in [
                ("flip", Base::Tick(1), None),
                ("hold5", Base::Tick(5), None),
                ("hold10", Base::Tick(10), None),
                ("flow", Base::Tick(1), Some((10, 0.90))),
            ] {
                let mut s = spec(base, false);
                s.overlay_flow = flow;
                // the flow arm reads the row's own `net_lam`; every tick arm is flow-blind
                let slots = if flow.is_some() { &net_flow } else { &market };
                let view = live_view(slots, &f);
                let arm = run_arm(&ArmSpec { id: name, protect: false, spec: s }, &f, &view, size_lam, None);
                let want = stored[name].as_f64().unwrap_or_else(|| panic!("no stored sim {name}"));
                let got = r5(arm.per_sol_replay(size_lam));
                assert!(
                    (got - want).abs() <= 1e-9,
                    "size {size_key} position {pos} arm {name}: stored {want}, bot {got} (pnl {})",
                    arm.pnl_replay
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 16, "2 sizes × 2 positions × 4 arms");
}

/// The row's own `sim` block carries every policy at both sizes: the fixture is the one the
/// parity test needs, not a lucky pick (it also carries a lead sell of 8.1 SOL at k = 7, which
/// `protect_interrupt_fires_on_the_lead_sell` uses).
#[test]
fn fixture_is_a_lane_w_hot_row_with_a_lead_sell() {
    let r = row();
    assert_eq!(r["hot"], true);
    let lead = u64s(&r, "lead_sell_lam_k");
    assert!(lead[7] > 500_000_000, "the fixture's lead dumps at k = 7: {}", lead[7]);
    let t = tail();
    assert_eq!(t["m"], r["m"]);
    assert_eq!(t["s"], r["s"]);
    assert_eq!(t["lead_u"], r["lead_u"]);
    assert_eq!(t["lead_txi"], r["lead_txi"]);
    assert_eq!(t["k0"], 21);
    assert_eq!(t["k1"], 90);
}

/// The protect arm sells on the lead's 8.1 SOL dump at k = 7 — one slot later live than in the
/// replay run, which is the whole point of the two timings.
#[test]
fn protect_interrupt_fires_on_the_lead_sell() {
    let r = row();
    let slots = slots_from_row(&r, false);
    let p = &r["positions"]["0"];
    let f = fill(p["vs"].as_u64().unwrap(), p["vt"].as_u64().unwrap(), 1_000_000_000).unwrap();
    let view = live_view(&slots, &f);
    // a hold10 with protect ON: the lead's dump in slot 7 interrupts before the tick
    let arm = run_arm(&ArmSpec { id: "hold10", protect: true, spec: spec(Base::Tick(10), true) }, &f, &view, 1_000_000_000, None);
    assert_eq!(arm.sales.len(), 1);
    assert_eq!(arm.sales[0].reason, Reason::LeadSell);
    assert_eq!(arm.sales[0].k_decided, 7, "the replay run fires in the slot of the dump");
    // the live run only sees slot 7 at the boundary that opens slot 8, so it prices there
    let v8 = value_of(&view, 8, &f, arm.sales[0].tokens);
    assert!((arm.sales[0].sol_live - v8).abs() < 1e-12, "live = end(8), got {}", arm.sales[0].sol_live);
    let v7 = value_of(&view, 7, &f, arm.sales[0].tokens);
    assert!((arm.sales[0].sol_replay - v7).abs() < 1e-12);
    assert!((arm.sales[0].sol_live_first - v7).abs() < 1e-12, "the bracket's early end is end(7)");
}

fn value_of(view: &[SlotObs], k: usize, f: &Fill, tokens: u64) -> f64 {
    let (vs, vt) = live_reserves(view[k].vs_end, view[k].vt_end, f.s_net, 0).expect("priceable");
    sell_sol(vs, vt, u128::from(tokens)) as f64 * (1.0 - 0.0125) / 1e9
}

// ------------------------------------------------------------------ §10.8 the SlotObs builder

/// **`slotobs_from_events_matches_tail_vectors`** — the accumulator the bot builds from trade
/// events reproduces the recorder's own per-slot vectors integer for integer.
///
/// The archive kept no raw frames (`facts/streams.md:290-292`), so the events are rebuilt from
/// the row's and the tail's own vectors: per slot one buy of `buys_all_k`, one sell of
/// `sells_all_k` (the lead's share as a second sell), the last trade carrying `vs_end_k /
/// vt_end_k`.  What is under test is the builder's arithmetic — the slot boundary, the
/// forward-fill of empty slots, the `(txi, intra)` rule at k = 0 and the per-wallet sums —
/// against the schema §11 compares it to.
#[test]
fn slotobs_from_events_matches_tail_vectors() {
    let r = row();
    let t = tail();
    let s = r["s"].as_u64().unwrap();
    let mint = Pubkey::new_unique();
    let lead = Pubkey::new_unique();
    let creator = Pubkey::new_unique();
    // k = 0..20 from the row, 21..90 from the tail (`exits.md:202-206`)
    let mut vs = u64s(&r, "vs_end_k");
    let mut vt = u64s(&r, "vt_end_k");
    let mut buys = f64s(&r, "buys_all_k");
    let mut sells = f64s(&r, "sells_all_k");
    let mut lead_sell = u64s(&r, "lead_sell_lam_k");
    vs.extend(u64s(&t, "vs_end_k"));
    vt.extend(u64s(&t, "vt_end_k"));
    buys.extend(f64s(&t, "buys_all_k"));
    sells.extend(f64s(&t, "sells_all_k"));
    lead_sell.extend(u64s(&t, "lead_sell_lam_k"));
    assert_eq!(vs.len(), 91);

    let mut b = SlotObsBuilder::new(s, 10, lead, creator, vs[0], vt[0], 1.0);
    for k in 1..vs.len() {
        let slot = s + k as u64;
        let bl = (buys[k] * 1e9).round() as u64;
        let sl = (sells[k] * 1e9).round() as u64;
        let ls = lead_sell[k].min(sl);
        let mut txi = 0u32;
        let emit = |b: &mut SlotObsBuilder, is_buy: bool, lam: u64, who: Pubkey, txi: &mut u32| {
            *txi += 1;
            b.on_trade(slot, *txi, &trade(mint, who, is_buy, lam, vs[k], vt[k]));
        };
        if bl > 0 {
            emit(&mut b, true, bl, Pubkey::new_unique(), &mut txi);
        }
        if ls > 0 {
            emit(&mut b, false, ls, lead, &mut txi);
        }
        if sl > ls {
            emit(&mut b, false, sl - ls, Pubkey::new_unique(), &mut txi);
        }
        if bl == 0 && sl == 0 {
            // an empty slot: nothing is emitted, the builder must carry the reserves forward
            assert_eq!(vs[k], vs[k - 1], "an empty slot cannot move the reserves");
        }
    }
    b.close_through(s + vs.len() as u64);
    let got = b.closed();
    assert!(got.len() >= 91, "91 closed slots, got {}", got.len());
    for k in 1..91 {
        assert_eq!(got[k].vs_end, vs[k], "vs_end_k at k = {k}");
        assert_eq!(got[k].vt_end, vt[k], "vt_end_k at k = {k}");
        assert_eq!(got[k].buys_all_lam, (buys[k] * 1e9).round() as u64, "buys_all_k at k = {k}");
        assert_eq!(got[k].sells_all_lam, (sells[k] * 1e9).round() as u64, "sells_all_k at k = {k}");
        assert_eq!(got[k].lead_sold_lam, lead_sell[k].min((sells[k] * 1e9).round() as u64), "lead_sell_lam_k at k = {k}");
        assert_eq!(got[k].creator_sold_lam, 0);
    }
}

fn trade(mint: Pubkey, user: Pubkey, is_buy: bool, sol: u64, vs: u64, vt: u64) -> Trade {
    Trade {
        mint,
        sol_amount: sol,
        token_amount: 1,
        is_buy,
        user,
        timestamp: 0,
        virtual_sol_reserves: vs,
        virtual_token_reserves: vt,
        real_sol_reserves: 0,
        real_token_reserves: 0,
        fee_recipient: Pubkey::default(),
        fee_basis_points: 95,
        fee: 0,
        creator: Pubkey::default(),
        creator_fee_basis_points: 30,
        creator_fee: 0,
        track_volume: false,
        total_unclaimed_tokens: 0,
        total_claimed_tokens: 0,
        current_sol_volume: 0,
        last_update_timestamp: 0,
        tail: TradeTail::default(),
    }
}

// ------------------------------------------------------------------ §10.8 the bracket

/// **`live_timing_uses_next_slot`** — a rule that reads a closed slot fires one slot later live
/// than in the replay run; a time tick fires in the same slot in both (SPEC §8.3's two rows).
#[test]
fn live_timing_uses_next_slot() {
    // a flat curve that steps once, so every valuation is distinguishable
    let mut slots: Vec<SlotObs> = (0..12)
        .map(|k| SlotObs {
            k,
            price_end: 0.0,
            price_live: 0.0,
            buys_all_lam: 1_000_000_000,
            sells_all_lam: 0,
            lead_sold_lam: 0,
            creator_sold_lam: 0,
            vs_end: 50_000_000_000 + k as u64 * 1_000_000_000,
            vt_end: 600_000_000_000_000,
            n_trades: 1,
            broken: false,
        })
        .collect();
    // slot 3's flow is negative: the flow overlay stops there
    slots[3].buys_all_lam = 0;
    slots[3].sells_all_lam = 2_000_000_000;
    let f = fill(slots[0].vs_end, slots[0].vt_end, 1_000_000_000).unwrap();
    let view = live_view(&slots, &f);

    let mut s = spec(Base::Tick(1), false);
    s.overlay_flow = Some((10, 0.90));
    let flow = run_arm(&ArmSpec { id: "flow_all", protect: false, spec: s }, &f, &view, 1_000_000_000, None);
    assert_eq!(flow.sales.len(), 1);
    assert_eq!(flow.sales[0].k_decided, 3, "the replay run sells in the slot whose flow failed");
    let tokens = flow.sales[0].tokens;
    assert!((flow.sales[0].sol_replay - value_of(&view, 3, &f, tokens)).abs() < 1e-12);
    assert!((flow.sales[0].sol_live_first - value_of(&view, 3, &f, tokens)).abs() < 1e-12);
    assert!((flow.sales[0].sol_live - value_of(&view, 4, &f, tokens)).abs() < 1e-12, "live = end(k + 1)");
    assert!(flow.pnl_live != flow.pnl_replay);

    let tick = run_arm(&ArmSpec { id: "hold5", protect: false, spec: spec(Base::Tick(5), false) }, &f, &view, 1_000_000_000, None);
    assert_eq!(tick.sales[0].k_decided, 5);
    let tokens = tick.sales[0].tokens;
    assert!((tick.sales[0].sol_replay - value_of(&view, 5, &f, tokens)).abs() < 1e-12);
    assert!((tick.sales[0].sol_live - value_of(&view, 5, &f, tokens)).abs() < 1e-12, "a tick lands in its own slot");
    assert!((tick.sales[0].sol_live_first - value_of(&view, 4, &f, tokens)).abs() < 1e-12, "the bracket's early end is end(k − 1)");
    assert!((tick.pnl_live - tick.pnl_replay).abs() < 1e-12);
}

/// **`censored_at_90`** — a sale due past the horizon is forced at k = 90 and flagged.
#[test]
fn censored_at_90() {
    let slots: Vec<SlotObs> = (0..=HORIZON_K + 10)
        .map(|k| SlotObs {
            k,
            price_end: 0.0,
            price_live: 0.0,
            buys_all_lam: 1_000_000_000,
            sells_all_lam: 0,
            lead_sold_lam: 0,
            creator_sold_lam: 0,
            vs_end: 50_000_000_000,
            vt_end: 600_000_000_000_000,
            n_trades: 1,
            broken: false,
        })
        .collect();
    let f = fill(slots[0].vs_end, slots[0].vt_end, 1_000_000_000).unwrap();
    let view = live_view(&slots, &f);
    // a tick past the horizon, protect off so the timeout cannot end it either
    let arm = run_arm(&ArmSpec { id: "never", protect: false, spec: spec(Base::Tick(200), false) }, &f, &view, 1_000_000_000, None);
    assert!(arm.censored);
    assert_eq!(arm.sales.len(), 1);
    assert_eq!(arm.sales[0].reason, Reason::Censored);
    assert_eq!(arm.sales[0].k_decided, HORIZON_K, "censored AT 90, never past it");
    // with protect ON the timeout is the rule that ends it, and it is a SELL, not a cutoff
    let armp = run_arm(&ArmSpec { id: "never", protect: true, spec: spec(Base::Tick(200), true) }, &f, &view, 1_000_000_000, None);
    assert_eq!(armp.sales[0].reason, Reason::Timeout);
    assert!(!armp.censored);
}

/// **`broken_slot_voids`** — a `broken` slot voids the position: the line is written for the
/// count, no arm is priced (`exits.md:198-200`).
#[test]
fn broken_slot_voids() {
    let dir = std::env::temp_dir().join(format!("hft-paper-broken-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut book = PaperBook::new(&dir, "test", vec![("B".into(), 0.006426154650383141)]).unwrap();
    let mint = Pubkey::new_unique();
    let lead = Pubkey::new_unique();
    let creator = Pubkey::new_unique();
    let mut obs = SlotObsBuilder::new(1_000, 4, lead, creator, 50_000_000_000, 600_000_000_000_000, 1.0);
    // a trade with tokens for no SOL marks the window broken (`tail.rs:172-176`)
    let mut t = trade(mint, lead, true, 0, 50_000_000_000, 600_000_000_000_000);
    t.token_amount = 5;
    obs.on_trade(1_001, 1, &t);
    obs.close_through(1_100);
    let f = fill(50_000_000_000, 600_000_000_000_000, 1_000_000_000).unwrap();
    let p = PaperPosition {
        key: crate::detector::TriggerKey { lane: Lane::W, mint, slot: 1_000, lead, lead_txi: 4 },
        creator,
        class: "hot".into(),
        engine_class: Some("hot".into()),
        class_ix: 0,
        base_arm: "flip",
        size_lamports: 1_000_000_000,
        fill: f,
        vs_fill: 50_000_000_000,
        vt_fill: 600_000_000_000_000,
        obs,
        specs: arm_specs(500_000_000, 500_000_000, HORIZON_K),
        complete_k: None,
        censored: false,
        late: None,
    };
    let line = book.line_of(&p);
    assert!(line.broken, "the broken trade voids the window");
    assert!(line.arms.is_empty(), "a void position is never priced");
    assert_eq!(book.broken, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// ------------------------------------------------------------------ §10.8 the paired statistics

/// **`paired_cr1_matches_studylib`** — the coin-clustered paired mean against a three-cluster
/// case computed with the reference itself (`research/docs/study_final/results/studylib.py`
/// `paired`, run on 2026-09-19: mean 0.06999999999999999, se 0.03340658617698014, n 5,
/// clusters 3, discordant 4).
#[test]
fn paired_cr1_matches_studylib() {
    let a = [0.10, 0.20, 0.30, -0.10, 0.05];
    let b = [0.0, 0.05, 0.0, 0.10, 0.05];
    let g: Vec<String> = ["A", "A", "B", "B", "C"].iter().map(|s| s.to_string()).collect();
    let p = paired(&a, &b, &g).expect("paired");
    assert!((p.mean - 0.069_999_999_999_999_99).abs() < 1e-15, "mean {}", p.mean);
    assert!((p.se.unwrap() - 0.033_406_586_176_980_14).abs() < 1e-15, "se {:?}", p.se);
    assert_eq!(p.n, 5);
    assert_eq!(p.clusters, 3);
    assert_eq!(p.discordant, 4);
    assert!((p.t().unwrap() - 2.095_395_190_312_373).abs() < 1e-12);
    // one cluster: the reference returns no SE rather than a wrong one (`studylib.py:36-38`)
    let one: Vec<String> = vec!["A".into(), "A".into()];
    assert!(cr1_mean(&[0.1, 0.2], &one).unwrap().se.is_none());
}

/// Every arm of §8.3 is present, in both protect settings, and each is an `ExitSpecPinned`
/// value — `paper.rs` holds no rule of its own (SPEC §8.2).
#[test]
fn arm_specs_are_the_five_of_spec_8_3() {
    let a = arm_specs(500_000_000, 400_000_000, 90);
    assert_eq!(a.len(), 10);
    let ids: Vec<&str> = a.iter().filter(|x| !x.protect).map(|x| x.id).collect();
    assert_eq!(ids, ["flip", "hold5", "hold6", "flow_all", "green1"]);
    for x in &a {
        assert_eq!(x.spec.protect, x.protect);
        assert_eq!(x.spec.timeout_k, 90);
        assert_eq!(x.spec.lead_sell_lam, 500_000_000);
        assert_eq!(x.spec.creator_sell_lam, 400_000_000);
    }
    let flow = a.iter().find(|x| x.id == "flow_all").unwrap();
    assert_eq!(flow.spec.overlay_flow, Some((10, 0.90)));
    let green = a.iter().find(|x| x.id == "green1").unwrap();
    assert_eq!(green.spec.overlay_green, Some(1.10));
    assert_eq!(green.spec.base, Base::Tick(6));
    let hold6 = a.iter().find(|x| x.id == "hold6").unwrap();
    assert_eq!(hold6.spec.base, Base::Ladder(vec![(6, 100)]));
    assert_eq!(base_arm_id(&spec(Base::Tick(1), true)), "flip");
    assert_eq!(base_arm_id(&spec(Base::Tick(5), true)), "hold5");
}

/// The one-green deferral defers once and only once, and never past its own base.
#[test]
fn green1_defers_once() {
    let mut slots: Vec<SlotObs> = (0..12)
        .map(|k| SlotObs {
            k,
            price_end: 1.0,
            price_live: 0.0,
            buys_all_lam: 0,
            sells_all_lam: 0,
            lead_sold_lam: 0,
            creator_sold_lam: 0,
            vs_end: 50_000_000_000,
            vt_end: 600_000_000_000_000,
            n_trades: 1,
            broken: false,
        })
        .collect();
    // every slot from 5 on is 20 % above its predecessor: the deferral may still fire only once
    for (k, o) in slots.iter_mut().enumerate().skip(5) {
        o.price_end = 1.2f64.powi(k as i32 - 4);
        o.vs_end = (50_000_000_000f64 * 1.2f64.powi(k as i32 - 4)) as u64;
    }
    let f = fill(slots[0].vs_end, slots[0].vt_end, 1_000_000_000).unwrap();
    let view = live_view(&slots, &f);
    let a = arm_specs(500_000_000, 500_000_000, HORIZON_K);
    let green = a.iter().find(|x| x.id == "green1" && !x.protect).unwrap();
    let arm = run_arm(green, &f, &view, 1_000_000_000, None);
    assert_eq!(arm.sales.len(), 1);
    // replay run: at k = 6 `price_end_6 ≥ 1.10 × price_end_5` defers once, the sale goes at 7
    assert_eq!(arm.sales[0].k_decided, 7, "one deferral, one slot (`exits.md:118`)");
    // the live run reads slot 6 only at the boundary that opens 7: it defers there and sells at 8
    let tokens = arm.sales[0].tokens;
    assert!((arm.sales[0].sol_replay - value_of(&view, 7, &f, tokens)).abs() < 1e-12, "replay = end(7)");
    assert!((arm.sales[0].sol_live_first - value_of(&view, 7, &f, tokens)).abs() < 1e-12, "live bracket starts at end(7)");
    assert!((arm.sales[0].sol_live - value_of(&view, 8, &f, tokens)).abs() < 1e-12, "live = end(8) — SPEC.md:570-573");
    let hold6 = a.iter().find(|x| x.id == "hold6" && !x.protect).unwrap();
    let base = run_arm(hold6, &f, &view, 1_000_000_000, None);
    assert_eq!(base.sales[0].k_decided, 6, "the baseline sells at its tick");
}

/// **`green1_live_is_the_closed_data_bracket`** — green1 reads slot k's CLOSED data, so its live
/// run cannot decide at the boundary that opens k (SPEC.md:570-573, `exits.md:219`): with no
/// deferral the sale is decided at 6 and priced `end(6) .. end(7)`, not `end(5) .. end(6)`.
#[test]
fn green1_live_is_the_closed_data_bracket() {
    // 5 % a slot: every slot has its own value and the 1.10 ratio never fires, in EITHER run
    let slots: Vec<SlotObs> = (0..12)
        .map(|k| SlotObs {
            k,
            price_end: 1.05f64.powi(k as i32),
            price_live: 0.0,
            buys_all_lam: 0,
            sells_all_lam: 0,
            lead_sold_lam: 0,
            creator_sold_lam: 0,
            vs_end: (50_000_000_000f64 * 1.05f64.powi(k as i32)) as u64,
            vt_end: 600_000_000_000_000,
            n_trades: 1,
            broken: false,
        })
        .collect();
    let f = fill(slots[0].vs_end, slots[0].vt_end, 1_000_000_000).unwrap();
    let view = live_view(&slots, &f);
    let a = arm_specs(500_000_000, 500_000_000, HORIZON_K);
    let green = a.iter().find(|x| x.id == "green1" && !x.protect).unwrap();
    let arm = run_arm(green, &f, &view, 1_000_000_000, None);
    assert_eq!(arm.sales.len(), 1);
    assert_eq!(arm.sales[0].k_decided, 6, "no deferral: the base tick fires");
    let tokens = arm.sales[0].tokens;
    assert!((arm.sales[0].sol_replay - value_of(&view, 6, &f, tokens)).abs() < 1e-12, "replay = end(6)");
    assert!((arm.sales[0].sol_live_first - value_of(&view, 6, &f, tokens)).abs() < 1e-12, "live bracket starts at end(6)");
    assert!((arm.sales[0].sol_live - value_of(&view, 7, &f, tokens)).abs() < 1e-12, "live = end(7)");
    // and the time ticks beside it are unchanged: flip and hold5 land in their own slot
    let flip = run_arm(a.iter().find(|x| x.id == "flip" && !x.protect).unwrap(), &f, &view, 1_000_000_000, None);
    let t = flip.sales[0].tokens;
    assert!((flip.sales[0].sol_live - value_of(&view, 1, &f, t)).abs() < 1e-12, "a tick lands in its own slot");
}

/// (C) DECISIONS 49(b) — the default-size late entry is a PAPER ARM and is marked as one.
///
/// The decision rejected the live fallback: the end-of-slot fill is **−0.0037 ± 0.0017 per SOL at
/// a 0.30 win rate** before landing costs, and an undecodable trigger lands later still because
/// what is missing is the SIDE, not the size.  So the arm must be (a) opened on the END-of-slot
/// reserves and (b) impossible to confuse with an acted §8.3 position downstream.
#[test]
fn the_late_default_arm_is_written_apart_from_acted_positions() {
    let dir = std::env::temp_dir().join(format!("hft_late_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mut book = PaperBook::new(&dir, "t", vec![("A".into(), 0.1225)]).expect("book");
    let mint = Pubkey::new_from_array([7; 32]);
    let lead = Pubkey::new_from_array([8; 32]);
    let creator = Pubkey::new_from_array([9; 32]);
    let spec = ExitSpecPinned {
        base: Base::Tick(1),
        overlay_flow: None,
        overlay_green: None,
        protect: false,
        lead_sell_lam: 500_000_000,
        creator_sell_lam: 500_000_000,
        timeout_k: HORIZON_K,
    };
    // the reserves at the END of the trigger's own slot, which is the fill decision 49 measured
    let opened = book.open_late_default(&mint, &lead, 1_000, 4, creator, "hot", Some("hot"), 0, (50_000_000_000, 600_000_000_000_000), 1_000_000_000, &spec, "padre");
    assert!(opened, "the curve could price the fill");
    assert_eq!(book.open.len(), 1);
    assert_eq!(book.open[0].late.as_deref(), Some("padre"));
    // one position, not one per §8.3 paper size: the arm reports ONE default size
    assert_eq!(book.open[0].size_lamports, 1_000_000_000);
    let p = book.open.remove(0);
    let line = book.line_of(&p);
    assert_eq!(line.ev, "paper_late_default", "never 'paper_position'");
    assert_eq!(line.fill_position, 2, "2 = the end of the trigger's slot, a value §8.3 never writes");
    assert_eq!(line.late_terminal.as_deref(), Some("padre"));
    // valued net of landing costs by the same scenarios as every other arm
    assert_eq!(line.scenarios, vec![("A".to_string(), 0.1225)]);
    // a coin the curve cache never saw cannot be priced and opens nothing
    assert!(!book.open_late_default(&mint, &lead, 1_001, 4, creator, "hot", Some("hot"), 0, (0, 0), 1_000_000_000, &spec, "padre"));
    let _ = std::fs::remove_dir_all(&dir);
}
