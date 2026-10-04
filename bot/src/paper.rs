//! The paper arms of bot/SPEC.md §8.3 and the paper position book (§8.4's `paper_positions_*.jsonl`).
//!
//! **This file holds no exit rule.**  Every arm is an `ExitSpecPinned` VALUE fed into the one
//! evaluator of §8.2 (`exit_loop::evaluate`); what lives here is the study's fill and sale
//! arithmetic (`scorer/src/curve.rs:1612-1695` via `bot/facts/exits.md:93-99`), the two timings
//! of §8.3's bracket, and the book that accumulates one `SlotObs` vector per paper position.
//!
//! ## The two timings, and why one code path gives both (SPEC §8.3, `exits.md:213-232`)
//!
//! The evaluator is called once per slot boundary with the slots it may look at.  A sale it
//! returns at step `k` is priced on the END reserves of slot `k` in both runs — what differs is
//! *which observations the rule was allowed to read*:
//!
//! | run | the evaluator sees | a sale at step `k` is | the study's name |
//! |---|---|---|---|
//! | **replay** | `obs[0..=k]` (slot `k` already closed) | priced on `end(k)` | `sol_replay` — the study's own convention (`exit_engine.rs:77-79`), comparable with every recorded figure |
//! | **live** | `obs[0..k]` (only slot `k-1` is closed at the boundary that opens `k`) | priced on `end(k)`, with `end(k-1)` recorded as the optimistic end of the bracket | `sol_live` / `sol_live_first` |
//!
//! For a time tick the two runs fire at the same `k` (`k < t` needs no observation), so
//! `sol_live == sol_replay` and the bracket is `end(k-1) .. end(k)`.  For a rule that reads a
//! closed slot (`flow_all`, `green1`, and the protect interrupts) the live run fires one slot
//! later than the replay run, so `sol_live = end(k_decided + 1)` and `sol_live_first =
//! end(k_decided)` — exactly the two rows of SPEC §8.3.  §7.1 and §11 adopt on `sol_live`.
//!
//! Every figure here is the STUDY's arithmetic, not the program's: the float 1.25 % fee and
//! `vs - vs*vt/(vt+t)` of `curve.rs`, never `templates::price_sell`'s integer ceils — a paper
//! figure that is not bit-comparable with the recorded sims is worthless (`exits.md:88-90`).

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;

use crate::book::SlotObsBuilder;
use crate::detector::{Trigger, TriggerKey};
use crate::engine_json::{Base, ExitSpecPinned};
use crate::exit_loop::{evaluate, EvalState, Reason, SlotObs, Verdict};
use crate::types::Lane;

// review batch 9 (2026-10-04): the target's arm values and the window on our own fill live in
// modules of their own (the ~900-line rule) and are re-exported here, where their callers and
// the tests look for them
pub use crate::paper_arms::{arms_for, target_arm_specs, ArmSwitches, HIS_HOLD_DEN, HIS_HOLD_NUM, HIS_L30, HIS_L35, HIS_L40, LADDER_FAMILIES};
pub use crate::paper_own::{OwnFill, OwnFillIn};
// review batch 10 (2026-10-04): the copies of triggers skipped only for the coin's age
pub use crate::paper_age_out::AgeOutTag;

// ------------------------------------------------------------------ the study's constants

/// The horizon of every paper figure: `k = 0..90` (`exits.md:102`, rows 0..20 + tails 21..90).
/// A sale due past it is `Censored` at 90.
pub const HORIZON_K: usize = 90;

/// The two paper sizes of SPEC §8.3 [design: paper only — nothing is sent, and the acting size
/// is the engine JSON's `classes[].size_sol`.  1 SOL is the size every recorded figure was
/// measured at (`recorder_meta.json` `sim_sizes`), 3 SOL is decision 32's shadow size
/// (`docs/DECISIONS.md:125-128`)].
pub const PAPER_SIZES_LAM: [u64; 2] = [1_000_000_000, 3_000_000_000];

/// pump's fee on each side as the study books it: the float factor of `scorer/src/curve.rs:85`
/// (`FEE = 0.0125`).  The live program's two integer `ceil`s differ by lamports and are in
/// `templates::price_sell`; a paper figure must use this one to reproduce the stored sims.
const FEE: f64 = 0.0125;
/// Relay tip assumed on the copy buy / per sell, and the base fee (`curve.rs:113-117`).
const TIP_BUY: f64 = 0.0011;
const TIP_SELL: f64 = 0.001;
const BASE_FEE: f64 = 0.000005;
const LAMPORTS: f64 = 1e9;

// ------------------------------------------------------------------ the study's fill

/// One paper fill (`curve.rs:1612-1633` via `exits.md:93`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fill {
    /// `int(s_lam / 1.0125)`: the lamports that reach the curve
    pub s_net: u64,
    /// tokens the fill bought
    pub t_us: u64,
    /// entry price in lamports per raw token unit, our own fill priced in
    pub p_entry: f64,
}

/// Tokens received for `s_net` lamports on `(vs, vt)`, minus one (`curve.rs:268-275`).
pub fn buy_tokens(vs: u64, vt: u64, s_net: u64) -> i128 {
    let (vs, vt, s) = (u128::from(vs), u128::from(vt), u128::from(s_net));
    let denom = vs + s;
    if denom == 0 {
        return 0;
    }
    vt as i128 - ((vs * vt) / denom) as i128 - 1
}

/// Lamports received for selling `t` tokens on `(vs, vt)` (`curve.rs:278-285`).
pub fn sell_sol(vs: u128, vt: u128, t: u128) -> u128 {
    let denom = vt + t;
    if denom == 0 {
        return 0;
    }
    vs.saturating_sub((vs * vt) / denom)
}

/// The fill of a paper position of `size_lam` on the reserves `(vs, vt)` (`curve.rs:1612-1633`).
/// `None` when the fill is impossible (no tokens, or the pool cannot hold it).
pub fn fill(vs: u64, vt: u64, size_lam: u64) -> Option<Fill> {
    // `FillModel::PumpStudy::net_in` (`curve.rs:347`): the float division, then truncation
    let s_net = (size_lam as f64 / (1.0 + FEE)) as u64;
    let t = buy_tokens(vs, vt, s_net);
    if t <= 0 {
        return None;
    }
    let t_us = u64::try_from(t).ok()?;
    let denom = u128::from(vt).checked_sub(u128::from(t_us))?;
    if denom == 0 {
        return None;
    }
    Some(Fill { s_net, t_us, p_entry: (u128::from(vs) + u128::from(s_net)) as f64 / denom as f64 })
}

/// The reserves a live engine sees at the end of a slot with our own position priced into the
/// pool: `K = vs_end·vt_end`, `vs_live = vs_end + s_net − out_gross`, `vt_live = K / vs_live`
/// (`curve.rs:1644-1653`).  `None` when the pool can no longer hold the position.
pub fn live_reserves(vs_end: u64, vt_end: u64, s_net: u64, out_gross: u128) -> Option<(u128, u128)> {
    let k_prod = u128::from(vs_end) * u128::from(vt_end);
    let vs = i128::from(vs_end) + i128::from(s_net) - i128::try_from(out_gross).unwrap_or(i128::MAX);
    let vs = u128::try_from(vs).ok()?;
    if vs == 0 {
        return None;
    }
    let vt = k_prod / vs;
    (vt > 0).then_some((vs, vt))
}

// ------------------------------------------------------------------ the arms (§8.3)

/// One paper arm: an id, whether the protect interrupts are on, and the `ExitSpecPinned` that
/// goes into `exit_loop::evaluate` (SPEC §8.3's table).
#[derive(Debug, Clone, PartialEq)]
pub struct ArmSpec {
    pub id: &'static str,
    pub protect: bool,
    pub spec: ExitSpecPinned,
}

/// The five arms of SPEC §8.3 × protect off / on, in a fixed order (the order of every output
/// line, so a diff of two runs is a line diff).
///
/// `L` / `C` / `timeout_k` come from the position's own pinned spec (§8.1), never from a
/// constant here.  `hold6` is the one ladder kept (`ladder_D` = `[(6, 100)]`, decision 37:
/// chunked exits are reported, never adoption candidates).
pub fn arm_specs(lead_sell_lam: u64, creator_sell_lam: u64, timeout_k: usize) -> Vec<ArmSpec> {
    let base = |b: Base, flow: Option<(usize, f64)>, green: Option<f64>, protect: bool| ExitSpecPinned {
        base: b,
        lead_sell_lam,
        creator_sell_lam,
        timeout_k,
        overlay_flow: flow,
        overlay_green: green,
        protect,
    };
    let mut out = Vec::with_capacity(10);
    for protect in [false, true] {
        // `exits.md:115-116`: flip = sell everything at the end of s+1, hold5 at s+5
        out.push(ArmSpec { id: "flip", protect, spec: base(Base::Tick(1), None, None, protect) });
        out.push(ArmSpec { id: "hold5", protect, spec: base(Base::Tick(5), None, None, protect) });
        // `exits.md:152-155`: the plain hold6 baseline decision 32 requires beside the deferral
        out.push(ArmSpec { id: "hold6", protect, spec: base(Base::Ladder(vec![(6, 100)]), None, None, protect) });
        // `exits.md:117`: flip base, stay while the flow is positive, cap s+10, stop 0.90 × peak
        out.push(ArmSpec { id: "flow_all", protect, spec: base(Base::Tick(1), Some((10, 0.90)), None, protect) });
        // `exits.md:118`: the MEASURED one-green-deferral — hold6 base, one deferral at 1.10×
        out.push(ArmSpec { id: "green1", protect, spec: base(Base::Tick(6), None, Some(1.10), protect) });
    }
    out
}

/// The arm id that IS a position's acting exit (§8.1's mapping, read back): the paired
/// comparison of §8.4 is `arm − base` against this one with protect on.
pub fn base_arm_id(spec: &ExitSpecPinned) -> &'static str {
    match &spec.base {
        Base::Tick(1) => "flip",
        Base::Tick(5) => "hold5",
        Base::Tick(6) => "green1",
        Base::Tick(_) => "tick",
        Base::Ladder(_) => "hold6",
        // never an acting exit (no engine row parses to it)
        Base::Chain { .. } => "chain",
    }
}

// ------------------------------------------------------------------ running one arm

/// One sale of one arm (SPEC §2).  `k_decided` is the slot the RULE fired in (the replay run's
/// step), which is the slot `sol_replay` is priced on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sale {
    pub k_decided: usize,
    pub reason: Reason,
    pub tokens: u64,
    /// the study's convention: the sale on the end reserves of `k_decided`
    pub sol_replay: f64,
    /// the optimistic end of the live bracket: the sale landing FIRST in the slot it is sent into
    pub sol_live_first: f64,
    /// the live value §7.1 and §11 adopt on: the sale landing LAST in the slot it is sent into
    pub sol_live: f64,
    /// the pool could not hold the position (`vs_live ≤ 0 || vt_live == 0`): nothing is booked,
    /// no fee, no tip (`curve.rs:1661-1663`)
    pub unpriced: bool,
}

/// One arm's result on one paper position (SPEC §2 `Arm`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arm {
    pub id: String,
    pub protect: bool,
    pub sales: Vec<Sale>,
    /// the position had not sold by the last observed slot (or by k = 90): forced there
    pub censored: bool,
    /// sales the pool could not price
    pub unpriced: u32,
    pub pnl_replay: f64,
    pub pnl_live: f64,
    /// deferrals a `Base::Chain` arm took on the study's timing (its `n_def`); 0 — and not
    /// written — on every other arm, so the ten of §8.3 serialise as they always did
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub n_def: u32,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

impl Arm {
    /// P&L per SOL of position (`exit_engine.rs:778-779`), on the live timing (§11 adopts here).
    pub fn per_sol_live(&self, size_lam: u64) -> f64 {
        self.pnl_live / (size_lam as f64 / LAMPORTS)
    }

    pub fn per_sol_replay(&self, size_lam: u64) -> f64 {
        self.pnl_replay / (size_lam as f64 / LAMPORTS)
    }
}

/// Which observations the evaluator may read (the table at the top of this file).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timing {
    /// the study's: slot `k` is already closed when the rule for step `k` runs
    Replay,
    /// the bot's: at the boundary that opens slot `k` only slot `k-1` is closed
    Live,
}

#[derive(Debug, Clone)]
struct RunOut {
    sales: Vec<Sale>,
    censored: bool,
    unpriced: u32,
    pnl: f64,
    /// `Base::Chain` only: the deferrals taken
    n_def: u32,
}

/// `price_live` per slot with our own position in the pool and nothing sold yet
/// (`curve.rs:1704-1711`): the series the peak and `overlay_flow`'s stop read.
///
/// [design] `out_gross` is taken as 0 for the whole vector.  Every arm of §8.3 sells its
/// position in ONE sale (`hold6` is a single 100 % chunk), so `out_gross` is 0 until the arm
/// closes; a true multi-chunk ladder would need the series rebuilt per arm after each chunk.
pub fn live_view(slots: &[SlotObs], f: &Fill) -> Vec<SlotObs> {
    slots
        .iter()
        .map(|o| {
            let mut v = *o;
            v.price_live = match live_reserves(o.vs_end, o.vt_end, f.s_net, 0) {
                Some((vs, vt)) if f.p_entry > 0.0 => (vs as f64 / vt as f64) / f.p_entry,
                _ => 0.0,
            };
            v
        })
        .collect()
}

/// One run of one arm over one position's slots.  `view` is `live_view`'s output, dense from
/// `k = 0`; `complete_k` is the slot the curve completed in, if it did.
fn run(spec: &ExitSpecPinned, f: &Fill, view: &[SlotObs], size_lam: u64, complete_k: Option<usize>, timing: Timing) -> RunOut {
    // §8.3 / `exits.md:219`: an arm whose rule reads slot k's CLOSED data cannot decide at the
    // boundary that OPENS k — only slot `k-1` is closed there.  `overlay_flow` gets that lag for
    // free (it is re-tested at every step, so the live run's first failing read is one step
    // later); a `Tick` base does NOT, because `k < t` needs no observation and fires at the same
    // `k` in both runs.  `green1` (`Tick(6)` + `overlay_green`) is the arm that would otherwise
    // compare `price_end(5)` with `price_end(4)` instead of the study's `price_end_6 ≥ 1.10 ×
    // price_end_5` and price the sale at `end(6)` where SPEC.md:570-573 wants `end(7)`.  So the
    // live run of a closed-data overlay meets its tick one slot later: it then reads exactly the
    // study's pair and `sol_live = end(k_decided + 1)`, `sol_live_first = end(k_decided)`.
    let lagged;
    let spec = match (timing, spec.overlay_green, &spec.base) {
        (Timing::Live, Some(_), Base::Tick(t)) => {
            lagged = ExitSpecPinned { base: Base::Tick(t + 1), ..spec.clone() };
            &lagged
        }
        _ => spec,
    };
    let last_k = view.len().saturating_sub(1).min(HORIZON_K);
    let mut st = EvalState::new(u128::from(f.t_us), f.p_entry);
    // the replay run's step 1 already looks at `obs[1]`, so slot 0's price would never enter the
    // peak; the study's own loop starts at k = 0 and raises the peak there before `continue`
    // (`curve.rs:1755-1760`).  The live run visits `obs[0]` at step 1 by itself.
    if timing == Timing::Replay {
        if let Some(o) = view.first() {
            if o.price_live > st.peak {
                st.peak = o.price_live;
            }
        }
    }
    let mut out = RunOut { sales: Vec::new(), censored: false, unpriced: 0, pnl: 0.0, n_def: 0 };
    let mut remaining = u128::from(f.t_us);
    let mut out_gross: u128 = 0;
    let mut sold = 0.0f64;
    let mut n_sells = 0u32;
    // the last sale an arm could make came back unpriced: the arm ends there (below)
    let mut ended_unpriced = false;
    // review batch 9: a schedule whose first chunk is due IN the fill slot (`35_30_30`'s
    // `(0, 35)`, `tails_replay.py:32`) is looked at from step 0 — the sale is priced on the end
    // of the fill slot, as the study prices it.  Every other arm starts at step 1, as it did
    // (the study's interrupts count from slot 1, `tails_replay.py:56-58`).  An empty view has
    // no slot 0 to look at.
    let mut k = match &spec.base {
        Base::Ladder(c) | Base::Chain { chunks: c, .. } if !view.is_empty() && c.first().is_some_and(|x| x.0 == 0) => 0,
        _ => 1,
    };
    while k <= last_k && remaining > 0 {
        let seen = match timing {
            Timing::Replay => &view[..=k],
            Timing::Live => &view[..k],
        };
        // the last slot that is CLOSED at this step (none at the live step 0)
        let obs_k = match timing {
            Timing::Replay => Some(k),
            Timing::Live => k.checked_sub(1),
        };
        st.complete = complete_k.is_some_and(|c| obs_k.is_some_and(|o| c <= o));
        st.remaining = remaining;
        match evaluate(spec, seen, k, &mut st) {
            Verdict::Stay { .. } => {}
            Verdict::Sell { tokens, reason } => {
                let amt = tokens.min(remaining);
                let (sol, gross, unpriced) = value_at(view, k, f, out_gross, amt);
                let (first, _, _) = value_at(view, k.saturating_sub(1), f, out_gross, amt);
                out.sales.push(Sale {
                    k_decided: k,
                    reason,
                    tokens: u64::try_from(amt).unwrap_or(u64::MAX),
                    sol_replay: sol,
                    sol_live_first: first,
                    sol_live: sol,
                    unpriced,
                });
                if unpriced {
                    out.unpriced += 1;
                    // `curve.rs:1661-1663`: nothing is booked, no fee, no tip — and the study
                    // never retries, so an arm whose sale was everything it held ends here.  A
                    // CHUNK the pool could not price is skipped and the schedule moves on
                    // (`tails_replay.py:86-87, 122-123`: `do_sell` returns False, the loop goes
                    // to the next chunk) — every arm of §8.3 sells everything in one sale
                    if amt >= remaining {
                        ended_unpriced = true;
                        break;
                    }
                } else {
                    sold += sol;
                    out_gross += gross;
                    remaining -= amt;
                    n_sells += 1;
                }
            }
        }
        k += 1;
    }
    out.n_def = st.chain.deferrals;
    if remaining > 0 && !ended_unpriced {
        // §8.3: a sale due past the horizon is CENSORED at the last observed slot
        let (sol, _, unpriced) = value_at(view, last_k, f, out_gross, remaining);
        let (first, _, _) = value_at(view, last_k.saturating_sub(1), f, out_gross, remaining);
        out.sales.push(Sale {
            k_decided: last_k,
            reason: Reason::Censored,
            tokens: u64::try_from(remaining).unwrap_or(u64::MAX),
            sol_replay: sol,
            sol_live_first: first,
            sol_live: sol,
            unpriced,
        });
        out.censored = true;
        if unpriced {
            out.unpriced += 1;
        } else {
            sold += sol;
            n_sells += 1;
        }
    }
    let size_sol = size_lam as f64 / LAMPORTS;
    out.pnl = sold - (size_sol + TIP_BUY + BASE_FEE + f64::from(n_sells) * (TIP_SELL + BASE_FEE));
    out
}

/// One sale of `amt` tokens priced on the end reserves of slot `j`: `(SOL, gross, unpriced)`
/// (`curve.rs:1656-1680`).
fn value_at(view: &[SlotObs], j: usize, f: &Fill, out_gross: u128, amt: u128) -> (f64, u128, bool) {
    let Some(o) = view.get(j) else {
        return (0.0, 0, true);
    };
    let Some((vs, vt)) = live_reserves(o.vs_end, o.vt_end, f.s_net, out_gross) else {
        return (0.0, 0, true);
    };
    let gross = sell_sol(vs, vt, amt);
    (gross as f64 * (1.0 - FEE) / LAMPORTS, gross, false)
}

/// One arm, both timings, merged into SPEC §2's `Sale` shape: `k_decided` and `sol_replay` from
/// the replay run, `sol_live` / `sol_live_first` from the live run (the bracket of §8.3).
pub fn run_arm(a: &ArmSpec, f: &Fill, view: &[SlotObs], size_lam: u64, complete_k: Option<usize>) -> Arm {
    let r = run(&a.spec, f, view, size_lam, complete_k, Timing::Replay);
    let l = run(&a.spec, f, view, size_lam, complete_k, Timing::Live);
    let n = r.sales.len().max(l.sales.len());
    let mut sales = Vec::with_capacity(n);
    for i in 0..n {
        let rs = r.sales.get(i);
        let ls = l.sales.get(i);
        let base = ls.or(rs).copied().unwrap_or(Sale {
            k_decided: 0,
            reason: Reason::Censored,
            tokens: 0,
            sol_replay: 0.0,
            sol_live_first: 0.0,
            sol_live: 0.0,
            unpriced: true,
        });
        sales.push(Sale {
            // the study's firing slot, which is what `sol_replay` is priced on
            k_decided: rs.map(|s| s.k_decided).unwrap_or(base.k_decided),
            reason: base.reason,
            tokens: base.tokens,
            sol_replay: rs.map(|s| s.sol_replay).unwrap_or(0.0),
            sol_live_first: ls.map(|s| s.sol_live_first).unwrap_or(0.0),
            sol_live: ls.map(|s| s.sol_live).unwrap_or(0.0),
            unpriced: rs.map(|s| s.unpriced).unwrap_or(true) || ls.map(|s| s.unpriced).unwrap_or(true),
        });
    }
    Arm {
        id: a.id.to_string(),
        protect: a.protect,
        sales,
        censored: r.censored || l.censored,
        unpriced: r.unpriced.max(l.unpriced),
        pnl_replay: r.pnl,
        pnl_live: l.pnl,
        n_def: r.n_def,
    }
}

/// Every arm of §8.3 on one fill and one slot vector.
pub fn run_all(specs: &[ArmSpec], f: &Fill, slots: &[SlotObs], size_lam: u64, complete_k: Option<usize>) -> Vec<Arm> {
    let view = live_view(slots, f);
    specs.iter().map(|a| run_arm(a, f, &view, size_lam, complete_k)).collect()
}

// ------------------------------------------------------------------ the output line (§8.4)

/// One line of `paper_positions_<stamp>.jsonl` (SPEC §8.4).  The five join fields come first, in
/// the order of the scorer's row key `(lane, m, s, lead_u, lead_txi)` (`facts/streams.md:284`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaperLine {
    pub ev: String,
    pub lane: Lane,
    #[serde(with = "crate::types::pk58")]
    pub mint: Pubkey,
    pub slot: u64,
    #[serde(with = "crate::types::pk58")]
    pub lead: Pubkey,
    pub lead_txi: u32,
    #[serde(with = "crate::types::pk58")]
    pub creator: Pubkey,
    pub class: String,
    pub engine_class: Option<String>,
    pub class_ix: usize,
    /// the arm id of the position's ACTING exit: the base of every paired comparison (§8.4)
    pub base_arm: String,
    pub size_lamports: u64,
    /// 0 live (§7.1, the only fill visible pre-confirmation); the join re-values at 1 (§8.3);
    /// **2 = the end of the trigger's slot**, which only (C)'s late-default arm writes;
    /// **3 = our own landed buy** (`ev = "paper_live_fill"`, review batch 9)
    pub fill_position: u8,
    /// `Some(terminal)` on (C)'s late-default arm (DECISIONS 49(b)), absent on every §8.3 line
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late_terminal: Option<String>,
    /// `paper_live_fill` only (review batch 9): the live position this row values, by the book's
    /// id — the `position_id` of its `buy_landed` / `sell_landed` lines
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_id: Option<u64>,
    /// `paper_live_fill` only: the slot OUR buy landed in — `k` counts from it on such a row,
    /// while `slot` / `lead_txi` stay the TRIGGER's (the decision row's join key)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_slot: Option<u64>,
    /// `paper_age_out` only (review batch 10): the coin's age at the trigger, in slots — written
    /// as `null` when it was unknown (read back, an unknown age and an absent key are both
    /// `None`: `skip` tells them apart); the key is absent on every other kind of line
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_slots: Option<Option<u64>>,
    /// `paper_age_out` only: the age skip the trigger's decision row carries
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip: Option<crate::decide::AgeSkip>,
    pub fill_txi: u32,
    pub vs_fill: u64,
    pub vt_fill: u64,
    pub s_net: u64,
    pub t_us: u64,
    pub p_entry: f64,
    pub last_k: usize,
    pub complete_k: Option<usize>,
    /// a `broken` slot voided the window (`exits.md:198-200`): never priced, never paired
    pub broken: bool,
    /// a stream gap overlapped the window (§3.4): reported apart, never priced into the run
    pub censored: bool,
    // the §11 integer vectors, k = 0..last_k, against the row (k ≤ 20) and the tail (21..90)
    pub vs_end_k: Vec<u64>,
    pub vt_end_k: Vec<u64>,
    pub buys_all_k: Vec<u64>,
    pub sells_all_k: Vec<u64>,
    pub lead_sell_lam_k: Vec<u64>,
    pub creator_sell_lam_k: Vec<u64>,
    pub n_trades_k: Vec<u32>,
    pub arms: Vec<Arm>,
    /// the landing-cost scenarios of the engine JSON, SOL per position (§8.3)
    pub scenarios: Vec<(String, f64)>,
    /// the trigger's frame carried a `transactionIndex`; `lead_txi` above is the scorer's
    /// spelling of the key (`types::join_txi`), so this flag is where the unknown case shows
    #[serde(default = "crate::paper::txi_known_default")]
    pub txi_known: bool,
}

/// Older `paper_positions_*.jsonl` lines carry no `txi_known`; they were written with a real
/// index far more often than not, and the join prints the count either way.
pub fn txi_known_default() -> bool {
    true
}

impl PaperLine {
    /// The arm of this line by id and protect setting.
    pub fn arm(&self, id: &str, protect: bool) -> Option<&Arm> {
        self.arms.iter().find(|a| a.id == id && a.protect == protect)
    }

    /// The scorer row's join key `(lane, m, s, lead_u, lead_txi)` (`facts/streams.md:284`), the
    /// lane as the archive writes it (`"W"` / `"C"`).
    pub fn key(&self) -> (String, String, u64, String, u32) {
        (format!("{:?}", self.lane), self.mint.to_string(), self.slot, self.lead.to_string(), self.lead_txi)
    }
}

// ------------------------------------------------------------------ the paper book

/// One open paper position: the fill, the accumulator and what the line needs.
#[derive(Debug)]
pub struct PaperPosition {
    pub key: TriggerKey,
    pub creator: Pubkey,
    pub class: String,
    pub engine_class: Option<String>,
    pub class_ix: usize,
    pub base_arm: &'static str,
    pub size_lamports: u64,
    pub fill: Fill,
    pub vs_fill: u64,
    pub vt_fill: u64,
    pub obs: SlotObsBuilder,
    pub specs: Vec<ArmSpec>,
    pub complete_k: Option<usize>,
    pub censored: bool,
    /// `Some(terminal)` = this is (C)'s late-default arm (DECISIONS 49(b)), opened on a DISCARDED
    /// trigger at the end-of-slot fill.  It is written with `ev = "paper_late_default"` so it can
    /// never be mistaken for, or averaged into, an acted position.
    pub late: Option<String>,
    /// `Some` = this window is OUR OWN landed buy (review batch 9): written with `ev =
    /// "paper_live_fill"`, the arms valued on the real fill
    pub own: Option<OwnFill>,
    /// `Some` = the copy of a trigger `decide` skipped ONLY for the coin's age (review batch 10,
    /// `paper.age_out`): the acted position's fill, sizes and arms, written with `ev =
    /// "paper_age_out"` so it is never averaged into the acted population
    pub age_out: Option<AgeOutTag>,
}

/// The paper book: one position per (acted trigger × paper size), fed by the same backbone
/// events as the live book and finalised at `k = 90` (SPEC §8.3, §8.4).
#[derive(Debug)]
pub struct PaperBook {
    pub open: Vec<PaperPosition>,
    pub path: PathBuf,
    out: BufWriter<File>,
    scenarios: Vec<(String, f64)>,
    pub opened: u64,
    pub written: u64,
    pub broken: u64,
    pub censored: u64,
    /// arms that could not price a sale (§8.3 `unpriced`)
    pub unpriced: u64,
    /// which arm families value a position (`paper.arms.*`; both on unless `with_arms` says so)
    pub arms: ArmSwitches,
    /// windows opened on our own landed buys (`paper_live_fill` rows, review batch 9)
    pub opened_own: u64,
    /// positions opened on triggers skipped only for the coin's age (`paper_age_out` rows)
    pub opened_age_out: u64,
}

impl PaperBook {
    pub fn new(out_dir: &Path, stamp: &str, scenarios: Vec<(String, f64)>) -> std::io::Result<PaperBook> {
        let path = out_dir.join(format!("paper_positions_{stamp}.jsonl"));
        let out = BufWriter::with_capacity(1 << 16, File::create(&path)?);
        Ok(PaperBook { open: Vec::new(), path, out, scenarios, opened: 0, written: 0, broken: 0, censored: 0, unpriced: 0, arms: ArmSwitches::default(), opened_own: 0, opened_age_out: 0 })
    }

    /// The arm families of the config (`paper.arms.study`, `paper.arms.target`).  With both off
    /// no acted trigger and no own fill opens a window.
    pub fn with_arms(mut self, arms: ArmSwitches) -> PaperBook {
        self.arms = arms;
        self
    }

    /// Opens one paper position per size of §8.3 on an acted trigger.  `r1` are the reserves the
    /// trigger's own buy left — the fill the live paper book takes (position 0, §7.1).
    #[allow(clippy::too_many_arguments)]
    pub fn open_trigger(
        &mut self,
        t: &Trigger,
        creator: Pubkey,
        class: &str,
        engine_class: Option<&str>,
        class_ix: usize,
        r1: (u64, u64),
        spec: &ExitSpecPinned,
    ) {
        self.open_trigger_key(&t.key, creator, class, engine_class, class_ix, r1, spec);
    }

    /// The same, from the trigger's key alone — all `open_trigger` ever read of the trigger;
    /// what the paper thread receives (`paper_thread.rs`, step 3D).
    #[allow(clippy::too_many_arguments)]
    pub fn open_trigger_key(
        &mut self,
        key: &TriggerKey,
        creator: Pubkey,
        class: &str,
        engine_class: Option<&str>,
        class_ix: usize,
        r1: (u64, u64),
        spec: &ExitSpecPinned,
    ) {
        if !self.arms.any() {
            return;
        }
        for size in PAPER_SIZES_LAM {
            let Some(f) = fill(r1.0, r1.1, size) else { continue };
            let obs = SlotObsBuilder::new(key.slot, key.lead_txi, key.lead, creator, r1.0, r1.1, f.p_entry);
            self.open.push(PaperPosition {
                key: key.clone(),
                creator,
                class: class.to_string(),
                engine_class: engine_class.map(String::from),
                class_ix,
                base_arm: base_arm_id(spec),
                size_lamports: size,
                fill: f,
                vs_fill: r1.0,
                vt_fill: r1.1,
                obs,
                specs: arms_for(self.arms, spec.lead_sell_lam, spec.creator_sell_lam, spec.timeout_k),
                complete_k: None,
                censored: false,
                late: None,
                own: None,
                age_out: None,
            });
            self.opened += 1;
        }
    }

    /// (C) DECISIONS 49(b) — the default-size late entry as a PAPER ARM, on precisely the
    /// discarded triggers.
    ///
    /// **Never a live path.** The decision rejected the live fallback outright: the end-of-slot
    /// fill is **−0.0037 ± 0.0017 per SOL at a 0.30 win rate** before landing costs
    /// (`results/18_wallet_luck/gated_hot_by_fill.json`, 7,965 hot buys of gated wallets), an
    /// undecodable trigger lands later than that, and **the missing field is the SIDE, not the
    /// size** — so a live default-size entry would buy blind into the wallet's exit about half the
    /// time.  This records what it WOULD have earned, valued net of landing costs by the same
    /// `scenarios` every other arm is valued by, so the idea is dropped or adopted by numbers.
    ///
    /// `(vs, vt)` are the curve's reserves at the END of the trigger's own slot — one position,
    /// one size, `fill_position` reported as 2 so the join can never confuse it with §8.3's 0/1.
    #[allow(clippy::too_many_arguments)]
    pub fn open_late_default(
        &mut self,
        mint: &Pubkey,
        lead: &Pubkey,
        slot: u64,
        txi: u32,
        creator: Pubkey,
        class: &str,
        engine_class: Option<&str>,
        class_ix: usize,
        r_end: (u64, u64),
        size_lamports: u64,
        spec: &ExitSpecPinned,
        terminal: &str,
    ) -> bool {
        let Some(f) = fill(r_end.0, r_end.1, size_lamports) else { return false };
        let key = TriggerKey { lane: Lane::W, mint: *mint, slot, lead: *lead, lead_txi: txi };
        let obs = SlotObsBuilder::new(slot, txi, *lead, creator, r_end.0, r_end.1, f.p_entry);
        self.open.push(PaperPosition {
            key,
            creator,
            class: class.to_string(),
            engine_class: engine_class.map(String::from),
            class_ix,
            base_arm: base_arm_id(spec),
            size_lamports,
            fill: f,
            vs_fill: r_end.0,
            vt_fill: r_end.1,
            obs,
            // the study's ten, whatever `paper.arms.target` says: a late-default copy is its own
            // family (`paper.late_default`) and its rows are the rows it always wrote
            specs: arm_specs(spec.lead_sell_lam, spec.creator_sell_lam, spec.timeout_k),
            complete_k: None,
            censored: false,
            late: Some(terminal.to_string()),
            own: None,
            age_out: None,
        });
        self.opened += 1;
        true
    }

    /// One trade on a coin a paper position holds.
    pub fn on_trade(&mut self, mint: &Pubkey, slot: u64, txi: u32, trade: &crate::wire::events::Trade) {
        for p in self.open.iter_mut().filter(|p| &p.key.mint == mint) {
            match p.own.as_mut() {
                None => p.obs.on_trade(slot, txi, trade),
                Some(own) => own.on_trade(&mut p.obs, slot, txi, trade),
            }
        }
    }

    /// The curve completed on a coin a paper position holds.
    pub fn on_complete(&mut self, mint: &Pubkey, slot: u64) {
        for p in self.open.iter_mut().filter(|p| &p.key.mint == mint && p.complete_k.is_none()) {
            // `k` counts from the window's own first slot (the trigger's, or our fill's)
            p.complete_k = Some((slot.saturating_sub(p.obs.fill_slot)) as usize);
        }
    }

    /// A stream gap over an open window (§3.4): the slots it covers are `broken` and the
    /// position is flagged — it is reported, never priced into the run's figure.
    pub fn on_gap(&mut self) {
        for p in self.open.iter_mut().filter(|p| !p.censored) {
            p.obs.mark_gap_broken();
            p.censored = true;
            self.censored += 1;
        }
    }

    /// One slot boundary: close every accumulator through the slot that ended, then finalise
    /// every position whose horizon is complete.
    pub fn on_slot_boundary(&mut self, slot: u64) {
        for p in self.open.iter_mut() {
            p.obs.close_through(slot);
        }
        let due: Vec<usize> = self
            .open
            .iter()
            .enumerate()
            .filter(|(_, p)| slot > p.obs.fill_slot + HORIZON_K as u64)
            .map(|(i, _)| i)
            .collect();
        for i in due.into_iter().rev() {
            let p = self.open.remove(i);
            self.finish_one(p);
        }
    }

    /// The run ends: every open position is finalised on what it has (its arms are censored).
    pub fn finish(&mut self) {
        let rest = std::mem::take(&mut self.open);
        for p in rest {
            self.finish_one(p);
        }
        let _ = self.out.flush();
    }

    fn finish_one(&mut self, p: PaperPosition) {
        let line = self.line_of(&p);
        if let Ok(s) = serde_json::to_string(&line) {
            let _ = self.out.write_all(s.as_bytes());
            let _ = self.out.write_all(b"\n");
            self.written += 1;
        }
    }

    /// The finished line of one paper position (public so a test can read it without the file).
    pub fn line_of(&mut self, p: &PaperPosition) -> PaperLine {
        let slots: Vec<SlotObs> = p.obs.closed().iter().take(HORIZON_K + 1).copied().collect();
        let broken = slots.iter().any(|o| o.broken);
        if broken {
            self.broken += 1;
        }
        // §8.3: a broken slot VOIDS the position — it is written for the count, never priced
        // a window on our own fill is valued on reserves that already carry the position
        // (`OwnFill`): nothing is added back, where a paper fill adds its own `s_net`
        let valued = if p.own.is_some() { Fill { s_net: 0, ..p.fill } } else { p.fill };
        let arms = if broken || slots.is_empty() { Vec::new() } else { run_all(&p.specs, &valued, &slots, p.size_lamports, p.complete_k) };
        self.unpriced += arms.iter().filter(|a| a.unpriced > 0).count() as u64;
        PaperLine {
            // (C) DECISIONS 49(b): the late-default arm is written under its own `ev`, so nothing
            // downstream can average it into the acted population it is meant to be compared with
            ev: if p.own.is_some() {
                "paper_live_fill".into()
            } else if p.late.is_some() {
                "paper_late_default".into()
            } else if p.age_out.is_some() {
                // review batch 10: an age-out copy is the acted position under its own name
                "paper_age_out".into()
            } else {
                "paper_position".into()
            },
            lane: p.key.lane,
            mint: p.key.mint,
            slot: p.key.slot,
            lead: p.key.lead,
            // the SCORER's spelling of the key (`types::join_txi`), so a trigger whose frame
            // carried no `transactionIndex` still joins to its row in §11
            lead_txi: crate::types::join_txi(p.key.lead_txi),
            creator: p.creator,
            class: p.class.clone(),
            engine_class: p.engine_class.clone(),
            class_ix: p.class_ix,
            base_arm: p.base_arm.to_string(),
            size_lamports: p.size_lamports,
            // 0 = §7.1's live fill (the only one visible pre-confirmation); **2 = the end of the
            // trigger's slot**, which is where a late default-size entry could ever have landed
            // (DECISIONS 49(b)) — a value §8.3 never writes, so the join cannot confuse the two
            // **3 = our own landed buy** (review batch 9): the chain's fill, wherever it landed
            fill_position: if p.own.is_some() {
                3
            } else if p.late.is_some() {
                2
            } else {
                0
            },
            late_terminal: p.late.clone(),
            position_id: p.own.map(|o| o.position_id),
            fill_slot: p.own.map(|_| p.obs.fill_slot),
            age_slots: p.age_out.map(|a| a.age_slots),
            skip: p.age_out.map(|a| a.skip),
            fill_txi: if p.own.is_some() { p.obs.fill_txi } else { p.key.lead_txi },
            vs_fill: p.vs_fill,
            vt_fill: p.vt_fill,
            s_net: p.fill.s_net,
            t_us: p.fill.t_us,
            p_entry: p.fill.p_entry,
            last_k: slots.len().saturating_sub(1),
            complete_k: p.complete_k,
            broken,
            censored: p.censored,
            vs_end_k: slots.iter().map(|o| o.vs_end).collect(),
            vt_end_k: slots.iter().map(|o| o.vt_end).collect(),
            buys_all_k: slots.iter().map(|o| o.buys_all_lam).collect(),
            sells_all_k: slots.iter().map(|o| o.sells_all_lam).collect(),
            lead_sell_lam_k: slots.iter().map(|o| o.lead_sold_lam).collect(),
            creator_sell_lam_k: slots.iter().map(|o| o.creator_sold_lam).collect(),
            n_trades_k: slots.iter().map(|o| o.n_trades).collect(),
            arms,
            scenarios: self.scenarios.clone(),
            txi_known: p.key.lead_txi != crate::types::TXI_UNKNOWN,
        }
    }
}

// ------------------------------------------------------------------ the paired statistics (§8.4)

/// The CR1 coin-clustered paired comparison of `research/docs/study_final/results/studylib.py:75-84`
/// (`paired` → `cr1_mean`): mean of `a − b`, clustered standard error, n, discordant rows.
///
/// `v = Σ_g (Σ_{i∈g} (x_i − m))² / n² × G/(G−1)`; `se = √v`.  `None` for the SE when fewer than
/// two clusters carry rows, exactly as the reference returns `None` (`studylib.py:36-38`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Paired {
    pub mean: f64,
    pub se: Option<f64>,
    pub n: usize,
    pub clusters: usize,
    pub discordant: usize,
}

impl Paired {
    pub fn t(&self) -> Option<f64> {
        self.se.filter(|s| *s > 0.0).map(|s| self.mean / s)
    }
}

/// `x` and its cluster id per row (the mint, decision 37).
pub fn cr1_mean(x: &[f64], g: &[String]) -> Option<Paired> {
    let n = x.len();
    if n == 0 || g.len() != n {
        return None;
    }
    let m = x.iter().sum::<f64>() / n as f64;
    let mut sums: std::collections::BTreeMap<&str, f64> = std::collections::BTreeMap::new();
    for (xi, gi) in x.iter().zip(g.iter()) {
        *sums.entry(gi.as_str()).or_insert(0.0) += xi - m;
    }
    let clusters = sums.len();
    let discordant = x.iter().filter(|v| **v != 0.0).count();
    if clusters < 2 || n < 2 {
        return Some(Paired { mean: m, se: None, n, clusters, discordant });
    }
    let v = sums.values().map(|u| u * u).sum::<f64>() / (n as f64 * n as f64) * (clusters as f64 / (clusters as f64 - 1.0));
    Some(Paired { mean: m, se: Some(v.sqrt()), n, clusters, discordant })
}

/// `paired(a, b, g)` of `studylib.py:75-84`: the same rows, in the same order.
pub fn paired(a: &[f64], b: &[f64], g: &[String]) -> Option<Paired> {
    if a.len() != b.len() {
        return None;
    }
    let d: Vec<f64> = a.iter().zip(b.iter()).map(|(x, y)| x - y).collect();
    cr1_mean(&d, g)
}

#[cfg(test)]
#[path = "paper_tests.rs"]
mod tests;
