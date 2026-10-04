//! `paper.rs` — the named tests of bot/SPEC.md §10.8.
//!
//! The fixtures are copied VERBATIM out of the read-only archive (`study_archive/rows/`, one
//! lane-W `pump_curve` row of `triggers_20260916T162110Z.jsonl.gz` and its tail of
//! `tails_20260916T163028Z.jsonl.gz`, join key `(W, C73Hx…pump, 447568494, 7qjDDv…, 1224)`).
//! Nothing here writes to the archive.

use serde_json::Value;
use solana_pubkey::Pubkey;

use super::*;
use crate::engine_json::Deferral;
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
        own: None,
        age_out: None,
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

// ================================================================== review batch 9 (2026-10-04): the target's arms
//
// `docs/review_2026-10-03/fixes/batch9_arms.md`.  The reversed target's exit schedules and his one
// conditional hold as paper arms beside the ten of §8.3, each an `ExitSpecPinned` VALUE through
// the one evaluator; the arm set also on our OWN landed fill (`paper_live_fill`).

/// The study's own arithmetic on eight recorded rows: `tails_replay.py` `replay()` — the function
/// `his_rule.py` runs every arm through — imported and run UNCHANGED by
/// `bot/scripts/analysis/target_arms_reference.py` on rows of `00_data_layer/rows_vec.jsonl.gz`
/// joined to their tails (k = 0..90), at 1 and 3 SOL, fill position 1.
const REFERENCE: &str = "tests/fixtures/target_arms_reference.json";

fn reference() -> Value {
    serde_json::from_str(&std::fs::read_to_string(REFERENCE).expect("reference fixture")).expect("reference json")
}

/// `SlotObs` k = 0..90 from a reference row's two reserve vectors (all the target's arms read).
fn slots_of_reference(r: &Value) -> Vec<SlotObs> {
    let vs = u64s(r, "vs_end_k");
    let vt = u64s(r, "vt_end_k");
    (0..vs.len())
        .map(|k| SlotObs {
            k,
            price_end: if vt[k] == 0 { 0.0 } else { vs[k] as f64 / vt[k] as f64 },
            price_live: 0.0,
            buys_all_lam: 0,
            sells_all_lam: 0,
            lead_sold_lam: 0,
            creator_sold_lam: 0,
            vs_end: vs[k],
            vt_end: vt[k],
            n_trades: 0,
            broken: false,
        })
        .collect()
}

fn all_arms() -> Vec<ArmSpec> {
    arms_for(ArmSwitches::default(), 500_000_000, 500_000_000, HORIZON_K)
}

fn arm_of<'a>(arms: &'a [ArmSpec], id: &str) -> &'a ArmSpec {
    arms.iter().find(|a| a.id == id && !a.protect).unwrap_or_else(|| panic!("no arm {id}"))
}

const TARGET_IDS: [&str; 17] = [
    "his_L40",
    "his_L40+cond",
    "his_L40+cond_cap1",
    "his_L35",
    "his_L35+cond",
    "his_L35+cond_cap1",
    "his_L30",
    "his_L30+cond",
    "his_L30+cond_cap1",
    "hold6+cond",
    "late60",
    "40late",
    "quick35_t1",
    "twap",
    "20x5",
    "17x5_15",
    "35_30_30",
];

/// The target's seventeen arms exist, come AFTER the ten in a fixed order, are protect-off
/// `ExitSpecPinned` values — and their schedules are the study's own, read back from the
/// reference file the study's script wrote (`his_rule_result.json` `his_schedules`,
/// `tails_replay.py` `FAMILIES`), not from a second hand-typed copy.
#[test]
fn target_arms_are_seventeen_values_added_after_the_ten() {
    let ten = arm_specs(500_000_000, 400_000_000, 90);
    let all = arms_for(ArmSwitches::default(), 500_000_000, 400_000_000, 90);
    assert_eq!(all.len(), 27, "ten of §8.3 and the target's seventeen");
    assert_eq!(&all[..10], &ten[..], "the ten first, as they were");
    assert_eq!(all[10..].iter().map(|a| a.id).collect::<Vec<_>>(), TARGET_IDS);
    for a in &all[10..] {
        assert!(!a.protect && !a.spec.protect, "{}: his rule has no interrupt", a.id);
        assert_eq!((a.spec.overlay_flow, a.spec.overlay_green), (None, None), "{}", a.id);
        assert_eq!(a.spec.timeout_k, HORIZON_K, "{}: the paper horizon", a.id);
    }
    // the switches
    assert_eq!(arms_for(ArmSwitches { study: true, target: false }, 500_000_000, 400_000_000, 90), ten);
    assert_eq!(arms_for(ArmSwitches { study: false, target: true }, 500_000_000, 400_000_000, 90), all[10..].to_vec());
    assert!(arms_for(ArmSwitches { study: false, target: false }, 500_000_000, 400_000_000, 90).is_empty());
    // the schedules against the study's
    let r = reference();
    assert_eq!(r["condition"], "P1_price_ge_110_prev_chunk");
    let study = |v: &Value| -> Vec<(usize, Option<u8>)> { v.as_array().expect("chunks").iter().map(|c| (c[0].as_u64().unwrap() as usize, c[1].as_u64().map(|p| p as u8))).collect() };
    let check = |id: &str, chunks: &[(usize, u8)], theirs: &Value| {
        let theirs = study(theirs);
        assert_eq!(chunks.len(), theirs.len(), "{id}");
        for (i, ((k, pct), (sk, spct))) in chunks.iter().zip(theirs.iter()).enumerate() {
            assert_eq!(k, sk, "{id} chunk {i}: the slot");
            match spct {
                Some(p) => assert_eq!(pct, p, "{id} chunk {i}: the share"),
                None => assert_eq!(i + 1, chunks.len(), "{id}: the study's \"rest\" is the last chunk"),
            }
        }
    };
    let hold = |cap| Deferral { num: 11, den: 10, cap };
    for (plain, chunks) in [("his_L40", &HIS_L40[..]), ("his_L35", &HIS_L35[..]), ("his_L30", &HIS_L30[..])] {
        check(plain, chunks, &r["his_schedules"][plain]);
        assert_eq!(arm_of(&all, plain).spec.base, Base::Ladder(chunks.to_vec()));
        assert_eq!(arm_of(&all, &format!("{plain}+cond")).spec.base, Base::Chain { chunks: chunks.to_vec(), defer: hold(None) });
        assert_eq!(arm_of(&all, &format!("{plain}+cond_cap1")).spec.base, Base::Chain { chunks: chunks.to_vec(), defer: hold(Some(1)) });
    }
    check("his_D", &[(6, 100)], &r["his_schedules"]["his_D"]);
    assert_eq!(arm_of(&all, "hold6").spec.base, Base::Ladder(vec![(6, 100)]), "his D is the arm hold6");
    assert_eq!(arm_of(&all, "hold6+cond").spec.base, Base::Chain { chunks: vec![(6, 100)], defer: hold(None) });
    for (id, chunks) in LADDER_FAMILIES {
        check(id, chunks, &r["families"][id]);
        assert_eq!(arm_of(&all, id).spec.base, Base::Ladder(chunks.to_vec()));
    }
}

/// **`target_arms_reproduce_the_studys_replay`** — every one of the seventeen, on eight recorded
/// rows with their tails and at both paper sizes, sells in the slots and the amounts the study's
/// own `replay()` sold, for the same P&L, with the same censoring and the same number of
/// deferrals.  The rows were picked to exercise the rule: deferrals on every conditional arm, two
/// and more on one chunk, chains censored at slot 90, a last chunk landing ON slot 90, a first
/// chunk in the fill slot, both lanes.
#[test]
fn target_arms_reproduce_the_studys_replay() {
    let r = reference();
    let arms = all_arms();
    let rows = r["rows"].as_array().expect("rows");
    assert!(rows.len() >= 8, "eight recorded rows");
    let (mut checked, mut deferrals, mut censored) = (0, 0u64, 0);
    let (mut lanes, mut on_90, mut in_fill_slot) = (std::collections::BTreeSet::new(), 0, 0);
    for row in rows {
        lanes.insert(row["lane"].as_str().unwrap().to_string());
        let slots = slots_of_reference(row);
        assert_eq!(slots.len(), 91, "k = 0..90");
        let (vs, vt) = (row["fill"]["vs"].as_u64().unwrap(), row["fill"]["vt"].as_u64().unwrap());
        for size_lam in PAPER_SIZES_LAM {
            let f = fill(vs, vt, size_lam).expect("the fill is possible");
            let view = live_view(&slots, &f);
            let want = &row["expected"][format!("{}", size_lam / 1_000_000_000)];
            for id in TARGET_IDS {
                let a = arm_of(&arms, id);
                let got = run(&a.spec, &f, &view, size_lam, None, Timing::Replay);
                let w = &want[id];
                let tag = format!("{} {} size {} arm {id}", row["lane"], row["m"], size_lam / 1_000_000_000);
                let got_sales: Vec<(u64, u64)> = got.sales.iter().map(|s| (s.k_decided as u64, s.tokens)).collect();
                let want_sales: Vec<(u64, u64)> = w["sales"].as_array().unwrap().iter().map(|s| (s[0].as_u64().unwrap(), s[1].as_u64().unwrap())).collect();
                assert_eq!(got_sales, want_sales, "{tag}: the slots and the amounts");
                // the same operations in the same order: the same f64, bit for bit
                let want_pnl = w["pnl"].as_f64().unwrap();
                assert_eq!(got.pnl.to_bits(), want_pnl.to_bits(), "{tag}: study {want_pnl}, bot {}", got.pnl);
                assert_eq!(got.censored, w["censored"].as_u64().unwrap() == 1, "{tag}: censored");
                assert_eq!(u64::from(got.n_def), w["n_def"].as_u64().unwrap(), "{tag}: deferrals");
                assert_eq!(got.unpriced, 0, "{tag}");
                checked += 1;
                deferrals += u64::from(got.n_def);
                censored += usize::from(got.censored);
                on_90 += usize::from(!got.censored && got.sales.last().is_some_and(|s| s.k_decided == HORIZON_K));
                in_fill_slot += usize::from(got.sales.first().is_some_and(|s| s.k_decided == 0));
            }
        }
    }
    assert_eq!(checked, rows.len() * 2 * 17, "rows × 2 sizes × 17 arms");
    assert_eq!(lanes.len(), 2, "both lanes: {lanes:?}");
    assert!(deferrals > 100 && censored >= 6 && on_90 >= 1 && in_fill_slot >= rows.len() * 2, "the rows exercise the rule: {deferrals} deferrals, {censored} censored, {on_90} landing on slot 90, {in_fill_slot} in the fill slot");
}

/// What `green1` IS, from the code and against the study: **`hold6+cond_cap1`** (= `his_D+cond_cap1`)
/// — the same pair of prices, one deferral of one slot — so that arm is not added a second time;
/// `hold6` is his D; and `flip` / `hold5` are the study's.  The existing arms against the study's
/// own replay on the recorded rows, sale slot and P&L.
#[test]
fn green1_is_the_studys_hold6_cond_cap1_and_hold6_is_his_d() {
    let r = reference();
    let arms = all_arms();
    let mut deferred = 0;
    for row in r["rows"].as_array().unwrap() {
        let slots = slots_of_reference(row);
        let (vs, vt) = (row["fill"]["vs"].as_u64().unwrap(), row["fill"]["vt"].as_u64().unwrap());
        for size_lam in PAPER_SIZES_LAM {
            let f = fill(vs, vt, size_lam).unwrap();
            let view = live_view(&slots, &f);
            let want = &row["expected"][format!("{}", size_lam / 1_000_000_000)];
            for (ours, theirs) in [("green1", "hold6+cond_cap1"), ("hold6", "his_D"), ("hold6", "hold6"), ("flip", "flip"), ("hold5", "hold5")] {
                let got = run(&arm_of(&arms, ours).spec, &f, &view, size_lam, None, Timing::Replay);
                let w = &want[theirs];
                let want_sales: Vec<(u64, u64)> = w["sales"].as_array().unwrap().iter().map(|s| (s[0].as_u64().unwrap(), s[1].as_u64().unwrap())).collect();
                assert_eq!(got.sales.iter().map(|s| (s.k_decided as u64, s.tokens)).collect::<Vec<_>>(), want_sales, "{ours} against the study's {theirs} on {}", row["m"]);
                assert_eq!(got.pnl.to_bits(), w["pnl"].as_f64().unwrap().to_bits(), "{ours} against the study's {theirs} on {}", row["m"]);
                if ours == "green1" {
                    deferred += usize::from(got.sales[0].k_decided == 7);
                    // and the chain form of the same rule gives the same sale, in both timings
                    let chain = ArmSpec { id: "hold6+cond_cap1", protect: false, spec: ExitSpecPinned { base: Base::Chain { chunks: vec![(6, 100)], defer: Deferral { num: 11, den: 10, cap: Some(1) } }, ..arm_of(&arms, "hold6+cond").spec.clone() } };
                    let (g, c) = (run_arm(arm_of(&arms, "green1"), &f, &view, size_lam, None), run_arm(&chain, &f, &view, size_lam, None));
                    assert_eq!(g.sales.len(), 1);
                    assert_eq!((g.sales[0].k_decided, g.sales[0].tokens), (c.sales[0].k_decided, c.sales[0].tokens));
                    assert_eq!((g.sales[0].sol_replay, g.sales[0].sol_live_first, g.sales[0].sol_live), (c.sales[0].sol_replay, c.sales[0].sol_live_first, c.sales[0].sol_live), "the live bracket too: end(k) .. end(k + 1)");
                    assert_eq!((g.pnl_replay, g.pnl_live), (c.pnl_replay, c.pnl_live));
                }
            }
        }
    }
    assert!(deferred >= 2, "the one deferral fires on the fixture's rows: {deferred}");
}

/// One sale of `tokens` on the end reserves of slot `k`, after `out_gross` lamports of earlier
/// chunks left the pool.
fn value_after(view: &[SlotObs], k: usize, f: &Fill, out_gross: u128, tokens: u64) -> (f64, u128) {
    let (vs, vt) = live_reserves(view[k].vs_end, view[k].vt_end, f.s_net, out_gross).expect("priceable");
    let gross = sell_sol(vs, vt, u128::from(tokens));
    (gross as f64 * (1.0 - 0.0125) / 1e9, gross)
}

/// The live bracket of the target's arms (SPEC §8.3's two rows).  A PLAIN schedule is a time
/// tick: decided before its slot opens, it lands in it — `end(k − 1) .. end(k)`.  A schedule
/// with his hold reads the closed price of the slot a chunk is due in, so live every sale lands
/// one slot after the study's — `end(k) .. end(k + 1)` — and the chain keeps the study's clock:
/// the lag is one slot for every chunk, it does not add up.  A chain that may never defer is the
/// ladder.  A first chunk due in the fill slot is priced on the end of the fill slot.
#[test]
fn target_arms_live_bracket_and_the_chain_without_a_deferral_is_the_ladder() {
    // 2 % a slot, so every slot has its own value and 1.10 × the previous chunk is reached
    // five slots on: his L40's second chunk (due at 7, against slot 1) is held once
    let slots: Vec<SlotObs> = (0..=30)
        .map(|k| SlotObs {
            k,
            price_end: 0.0,
            price_live: 0.0,
            buys_all_lam: 0,
            sells_all_lam: 0,
            lead_sold_lam: 0,
            creator_sold_lam: 0,
            vs_end: (50_000_000_000f64 * 1.02f64.powi(k.min(8) as i32)) as u64,
            vt_end: 600_000_000_000_000,
            n_trades: 1,
            broken: false,
        })
        .collect();
    let size = 1_000_000_000;
    let f = fill(slots[0].vs_end, slots[0].vt_end, size).unwrap();
    let view = live_view(&slots, &f);
    let arms = all_arms();
    let unit = f.t_us / 100;

    // plain his L40: 40 % at 1, the rest at 7, each landing in its own slot
    let plain = run_arm(arm_of(&arms, "his_L40"), &f, &view, size, None);
    assert_eq!(plain.sales.iter().map(|s| (s.k_decided, s.tokens, s.reason)).collect::<Vec<_>>(), vec![(1, unit * 40, Reason::Scheduled), (7, f.t_us - unit * 40, Reason::Scheduled)]);
    let (v1, g1) = value_after(&view, 1, &f, 0, unit * 40);
    assert_eq!(plain.sales[0].sol_live, v1, "a time tick lands in its own slot");
    assert_eq!(plain.sales[0].sol_live_first, value_after(&view, 0, &f, 0, unit * 40).0, "the bracket's early end is end(k − 1)");
    assert_eq!(plain.sales[1].sol_live, value_after(&view, 7, &f, g1, f.t_us - unit * 40).0, "the second chunk is priced with the first one's SOL out of the pool");
    assert_eq!(plain.pnl_replay, plain.pnl_live);
    assert_eq!(plain.n_def, 0);

    // his L40 with the hold: slot 7 is 1.02^6 = 1.126 × slot 1 → held, due again at 13; by then
    // the price has stood still since slot 8 (1.02^7 = 1.149 × slot 1) → held for as long as the
    // path lasts, censored at the last slot.  Capped at one deferral: sold at 13.
    let cond = run_arm(arm_of(&arms, "his_L40+cond"), &f, &view, size, None);
    assert_eq!(cond.sales.iter().map(|s| (s.k_decided, s.tokens, s.reason)).collect::<Vec<_>>(), vec![(1, unit * 40, Reason::Scheduled), (30, f.t_us - unit * 40, Reason::Censored)]);
    assert!(cond.censored);
    assert_eq!(cond.n_def, 4, "held at 7, 13, 19 and 25");
    let cap1 = run_arm(arm_of(&arms, "his_L40+cond_cap1"), &f, &view, size, None);
    assert_eq!(cap1.sales.iter().map(|s| (s.k_decided, s.tokens, s.reason)).collect::<Vec<_>>(), vec![(1, unit * 40, Reason::Scheduled), (13, f.t_us - unit * 40, Reason::Deferred)]);
    assert_eq!(cap1.n_def, 1);
    // the study's value at the study's slots ...
    assert_eq!(cap1.sales[0].sol_replay, v1);
    assert_eq!(cap1.sales[1].sol_replay, value_after(&view, 13, &f, g1, f.t_us - unit * 40).0);
    // ... and live one slot after each: end(k) .. end(k + 1), the second chunk NOT two slots late
    let (v2, g2) = value_after(&view, 2, &f, 0, unit * 40);
    assert_eq!((cap1.sales[0].sol_live_first, cap1.sales[0].sol_live), (v1, v2));
    assert_eq!(cap1.sales[1].sol_live_first, value_after(&view, 13, &f, g2, f.t_us - unit * 40).0);
    assert_eq!(cap1.sales[1].sol_live, value_after(&view, 14, &f, g2, f.t_us - unit * 40).0);
    assert!(cap1.pnl_live != cap1.pnl_replay && !cap1.censored);

    // a chain that may never defer is the ladder: the same sales for the same money (the study's
    // timing), on every one of his three schedules
    for (id, chunks) in [("his_L40", &HIS_L40[..]), ("his_L35", &HIS_L35[..]), ("his_L30", &HIS_L30[..])] {
        let ladder = run(&arm_of(&arms, id).spec, &f, &view, size, None, Timing::Replay);
        let never = ExitSpecPinned { base: Base::Chain { chunks: chunks.to_vec(), defer: Deferral { num: 11, den: 10, cap: Some(0) } }, ..arm_of(&arms, id).spec.clone() };
        let chain = run(&never, &f, &view, size, None, Timing::Replay);
        assert_eq!(chain.sales, ladder.sales, "{id}");
        assert_eq!((chain.pnl, chain.censored, chain.n_def), (ladder.pnl, ladder.censored, 0), "{id}");
    }

    // 35_30_30: its first chunk is due IN the fill slot and is priced on the end of it
    let q = run_arm(arm_of(&arms, "35_30_30"), &f, &view, size, None);
    assert_eq!(q.sales.iter().map(|s| (s.k_decided, s.tokens)).collect::<Vec<_>>(), vec![(0, unit * 35), (19, unit * 30), (29, unit * 30), (30, f.t_us - unit * 95)]);
    let (v0, _) = value_after(&view, 0, &f, 0, unit * 35);
    assert_eq!((q.sales[0].sol_replay, q.sales[0].sol_live_first, q.sales[0].sol_live), (v0, v0, v0));
    assert!(q.censored, "the last chunk (due at 39) is past this path's 30 slots");
    // and a schedule that starts in the fill slot has no slot 0 to look at on an empty view
    let none = run(&arm_of(&arms, "35_30_30").spec, &f, &[], size, None, Timing::Replay);
    assert_eq!((none.sales.len(), none.unpriced, none.censored), (1, 1, true), "nothing to price: one censored, unpriced sale, no panic");
}

fn market_trade(mint: Pubkey, user: Pubkey, is_buy: bool, sol: u64, vs: u64, vt: u64) -> Trade {
    let mut t = trade(mint, user, is_buy, sol, vs, vt);
    t.token_amount = 1_000_000;
    t
}

/// The same feed into a book with every switch on, one with the target's arms off and one with
/// both families off: the ten are written as they always were (the same bytes, arm for arm),
/// the seventeen come after them, a late-default copy keeps its ten whatever the switch says,
/// and with both families off no acted trigger opens anything.
#[test]
fn the_ten_are_written_as_before_and_the_switches_choose_the_rest() {
    let dir = std::env::temp_dir().join(format!("hft-paper-b9-switch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (mint, lead, creator) = (Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([4; 32]), Pubkey::new_from_array([9; 32]));
    let spec = spec(Base::Tick(1), true);
    let r1 = (33_000_000_000u64, 1_000_000_000_000_000u64);
    let feed = |tag: &str, arms: ArmSwitches| -> (Vec<String>, u64) {
        let mut book = PaperBook::new(&dir, tag, vec![("A".into(), 0.00211)]).unwrap().with_arms(arms);
        let key = crate::detector::TriggerKey { lane: Lane::W, mint, slot: 1_000, lead, lead_txi: 5 };
        book.open_trigger_key(&key, creator, "hot", Some("hot"), 0, r1, &spec);
        assert!(book.open_late_default(&mint, &lead, 1_000, 6, creator, "hot", Some("hot"), 0, r1, 1_000_000_000, &spec, "padre"));
        for k in 0..=95u64 {
            // 3 % a slot for ten slots, then flat: his hold fires on the way up
            let vs = (33_000_000_000f64 * 1.03f64.powi(k.min(10) as i32)) as u64;
            book.on_trade(&mint, 1_000 + k, 10, &market_trade(mint, Pubkey::new_from_array([7; 32]), true, 100_000_000, vs, 1_000_000_000_000_000 - k * 1_000_000_000));
            book.on_slot_boundary(1_001 + k);
        }
        book.finish();
        let text = std::fs::read_to_string(dir.join(format!("paper_positions_{tag}.jsonl"))).unwrap();
        (text.lines().map(String::from).collect(), book.opened)
    };
    let (on, _) = feed("on", ArmSwitches::default());
    let (study, _) = feed("study", ArmSwitches { study: true, target: false });
    let (off, opened_off) = feed("off", ArmSwitches { study: false, target: false });
    assert_eq!((on.len(), study.len()), (3, 3), "two paper sizes and the late-default copy");
    // a line's three parts, as bytes: up to the arms, the arms, and what follows them
    let parts = |line: &str| -> (String, String, String) {
        let a = line.find("\"arms\":[").expect("arms") + "\"arms\":[".len();
        let z = line.rfind("],\"scenarios\"").expect("scenarios");
        (line[..a].to_string(), line[a..z].to_string(), line[z..].to_string())
    };
    let mut held = 0;
    for (a, b) in on.iter().zip(study.iter()) {
        let (with, without): (PaperLine, PaperLine) = (serde_json::from_str(a).unwrap(), serde_json::from_str(b).unwrap());
        assert_eq!(without.arms.len(), 10);
        assert!(!b.contains("n_def") && !b.contains("position_id") && !b.contains("fill_slot"), "a line without the target's arms carries no new key: {b}");
        if with.ev == "paper_late_default" {
            assert_eq!(a, b, "the late-default copy is the line it always was, whatever paper.arms.target says");
            continue;
        }
        assert_eq!(with.arms.len(), 27);
        assert_eq!(with.arms[10..].iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), TARGET_IDS);
        let ((head_a, arms_a, tail_a), (head_b, arms_b, tail_b)) = (parts(a), parts(b));
        assert_eq!(head_a, head_b, "everything before the arms is identical");
        assert!(arms_a.starts_with(&arms_b) && arms_a[arms_b.len()..].starts_with(",{\"id\":\"his_L40\""), "the ten, byte for byte, then the seventeen");
        assert_eq!(tail_a, tail_b, "and so is everything after the arms");
        held += with.arms.iter().filter(|x| x.n_def > 0).count();
    }
    assert!(held >= 4, "his hold fired on the conditional arms of this path: {held}");
    // both families off: no acted trigger opens a window; the late-default copy is its own switch
    // (the config refuses it without the study arms — `paper.late_default` needs `paper.arms.study`)
    assert_eq!(off.iter().filter(|l| l.contains("\"ev\":\"paper_position\"")).count(), 0);
    assert_eq!(opened_off, 1, "only the late-default copy the test opened by hand");
    let _ = std::fs::remove_dir_all(&dir);
}

/// **The arm set on OUR OWN fill** (live runs): one window at the position's real size and
/// entry, written as `paper_live_fill` with the live position's id.  The chain's reserves after
/// our buy already carry the position, so nothing is added back; our own later sale is not
/// market flow, and the SOL it took out is put back under every later observation — an arm that
/// holds longer than the live exit did is valued on the pool it would have been selling into.
#[test]
fn the_arm_set_opens_on_our_own_fill() {
    let dir = std::env::temp_dir().join(format!("hft-paper-b9-own-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let pkb = |b: u8| Pubkey::new_from_array([b; 32]);
    let (mint, lead, creator, launcher, hot) = (pkb(1), pkb(4), pkb(9), pkb(8), pkb(0x5A));
    let mut book = PaperBook::new(&dir, "own", vec![("A".into(), 0.00211)]).unwrap();
    let spec = spec(Base::Tick(1), true);
    // the trigger at slot 1,010 index 5; our buy landed in 1,011 at index 7: 0.01 SOL spent,
    // 9,876,543 lamports reached the curve for 300,000,000,000 tokens
    let own = OwnFillIn {
        position_id: 41,
        key: crate::detector::TriggerKey { lane: Lane::W, mint, slot: 1_010, lead, lead_txi: 5 },
        creator,
        launcher,
        class: "hot".into(),
        engine_class: Some("hot".into()),
        class_ix: 0,
        hot,
        fill_slot: 1_011,
        fill_txi: 7,
        size_lamports: 10_000_000,
        sol_amount: 9_876_543,
        token_amount: 300_000_000_000,
        vs: 33_000_000_000,
        vt: 1_000_000_000_000_000,
        spec: spec.clone(),
    };
    assert!(book.open_live_fill(own.clone()));
    assert_eq!((book.open.len(), book.opened_own), (1, 1), "one window, at the position's own size — not one per paper size");
    // our own buy's event (the same slot and index) and a trade ahead of it change nothing
    book.on_trade(&mint, 1_011, 7, &market_trade(mint, hot, true, 9_876_543, 33_000_000_000, 1_000_000_000_000_000));
    book.on_trade(&mint, 1_011, 3, &market_trade(mint, pkb(7), true, 5_000_000_000, 32_990_000_000, 1_000_300_000_000_000));
    // k = 0: a stranger buys behind us
    book.on_trade(&mint, 1_011, 9, &market_trade(mint, pkb(7), true, 100_000_000, 33_100_000_000, 997_000_000_000_000));
    book.on_slot_boundary(1_012);
    // k = 1: a stranger buys; then the LIVE exit's sale lands (ours): 9,900,000 lamports out
    book.on_trade(&mint, 1_012, 3, &market_trade(mint, pkb(7), true, 100_000_000, 33_200_000_000, 994_000_000_000_000));
    let our_gross = 9_900_000u64;
    book.on_trade(&mint, 1_012, 5, &market_trade(mint, hot, false, our_gross, 33_190_100_000, 994_296_500_000_000));
    book.on_slot_boundary(1_013);
    // k = 2: a stranger sells on the pool WITHOUT our position (the chain's reserves)
    let (vs_chain, vt_chain) = (33_140_100_000u64, 995_800_000_000_000u64);
    book.on_trade(&mint, 1_013, 2, &market_trade(mint, pkb(6), false, 50_000_000, vs_chain, vt_chain));
    for s in 1_014..=1_011 + 90 {
        book.on_slot_boundary(s);
    }
    assert_eq!(book.open.len(), 1, "the horizon counts from OUR fill slot (1,011), not from the trigger's (1,010)");
    book.on_slot_boundary(1_011 + 91);
    assert!(book.open.is_empty(), "slot 90 of the window closed: valued and written");
    book.finish();
    let text = std::fs::read_to_string(dir.join("paper_positions_own.jsonl")).unwrap();
    assert_eq!(text.lines().count(), 1);
    let line: PaperLine = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!(line.ev, "paper_live_fill");
    assert_eq!((line.position_id, line.fill_slot, line.fill_txi, line.fill_position), (Some(41), Some(1_011), 7, 3));
    assert_eq!((line.slot, line.lead_txi), (1_010, 5), "the trigger's key: the decision row's join key");
    assert_eq!((line.size_lamports, line.s_net, line.t_us), (10_000_000, 9_876_543, 300_000_000_000), "the real size, what reached the curve, the tokens");
    assert_eq!((line.vs_fill, line.vt_fill), (33_000_000_000, 1_000_000_000_000_000), "the reserves our buy left");
    assert_eq!(line.base_arm, "flip");
    assert_eq!(line.last_k, 90);
    assert!(!line.broken && !line.censored);
    // the observations: the pool WITH our position, our own trades in no slot's flow
    assert_eq!((line.vs_end_k[0], line.vt_end_k[0], line.buys_all_k[0], line.n_trades_k[0]), (33_100_000_000, 997_000_000_000_000, 100_000_000, 1));
    assert_eq!((line.vs_end_k[1], line.vt_end_k[1]), (33_200_000_000, 994_000_000_000_000), "our own sale moved nothing here");
    assert_eq!((line.buys_all_k[1], line.sells_all_k[1], line.n_trades_k[1]), (100_000_000, 0, 1), "and is not market flow");
    let vs2 = vs_chain + our_gross;
    let vt2 = (u128::from(vs_chain) * u128::from(vt_chain) / u128::from(vs2)) as u64;
    assert_eq!((line.vs_end_k[2], line.vt_end_k[2]), (vs2, vt2), "after the live sale: the chain's reserves with our 9.9 M lamports put back");
    assert_eq!(line.sells_all_k[2], 50_000_000);
    assert_eq!((line.vs_end_k[90], line.vt_end_k[90]), (vs2, vt2), "carried forward");
    // the arms: the whole set, on the real fill
    assert_eq!(line.arms.len(), 27);
    let t = 300_000_000_000u128;
    let net = |vs: u64, vt: u64| sell_sol(u128::from(vs), u128::from(vt), t) as f64 * (1.0 - 0.0125) / 1e9;
    let costs = 0.01 + 0.0011 + 0.000005 + 0.001005;
    let flip = line.arm("flip", false).unwrap();
    assert_eq!((flip.sales.len(), flip.sales[0].k_decided, flip.sales[0].tokens), (1, 1, 300_000_000_000));
    assert_eq!(flip.sales[0].sol_live, net(33_200_000_000, 994_000_000_000_000), "sold on the observed pool: nothing of ours is added to it a second time");
    assert_eq!(flip.sales[0].sol_live_first, net(33_100_000_000, 997_000_000_000_000));
    assert!((flip.pnl_live - (flip.sales[0].sol_live - costs)).abs() < 1e-15, "the P&L is against what the buy spent (0.01 SOL)");
    let hold5 = line.arm("hold5", false).unwrap();
    assert_eq!(hold5.sales[0].sol_live, net(vs2, vt2), "an arm that outlives the live exit sells into the pool that still holds the position");
    assert!(line.arm("his_L30+cond", false).is_some() && line.arm("35_30_30", false).is_some());
    // off: nothing opens, and a fill without reserves opens nothing
    let mut none = PaperBook::new(&dir, "none", Vec::new()).unwrap().with_arms(ArmSwitches { study: false, target: false });
    assert!(!none.open_live_fill(own.clone()));
    let mut book = PaperBook::new(&dir, "empty", Vec::new()).unwrap();
    assert!(!book.open_live_fill(OwnFillIn { vs: 0, vt: 0, ..own.clone() }));
    // the study arms alone
    let mut ten = PaperBook::new(&dir, "ten", Vec::new()).unwrap().with_arms(ArmSwitches { study: true, target: false });
    assert!(ten.open_live_fill(own));
    assert_eq!(ten.open[0].specs.len(), 10);
    let _ = std::fs::remove_dir_all(&dir);
}
