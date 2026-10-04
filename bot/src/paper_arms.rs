//! The reversed target's exits as paper-arm VALUES, and the switches that choose which arm
//! families run (review batch 9, 2026-10-04; `docs/review_2026-10-03/fixes/batch9_arms.md`).
//!
//! Split out of `paper.rs` to keep that file inside the ~900-line rule; `paper.rs` re-exports
//! everything here.  **No exit rule lives in this file**: every arm is an `ExitSpecPinned` value
//! fed to the one evaluator (`exit_loop::evaluate`), exactly as the ten of SPEC §8.3 are.

use crate::engine_json::{Base, Deferral, ExitSpecPinned};
use crate::paper::{arm_specs, ArmSpec, HORIZON_K};

/// Which arm families value a paper position (`paper.arms.*` of the config; both on by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmSwitches {
    /// the ten of SPEC §8.3 (`arm_specs`)
    pub study: bool,
    /// the reversed target's schedules and his conditional hold (`target_arm_specs`)
    pub target: bool,
}

impl Default for ArmSwitches {
    fn default() -> Self {
        ArmSwitches { study: true, target: true }
    }
}

impl ArmSwitches {
    pub fn any(&self) -> bool {
        self.study || self.target
    }
}

/// The target's three ladders as the study derived them from his own positions
/// (`research/docs/study_final/results/10_his_rule_on_our_tails/his_rule_result.json`
/// `his_schedules`, printed at `RESULT.md:7-10`): `(slot, pct of the original position)`; the
/// last chunk is the study's `"rest"` — it sells whatever is left, its number here is only what
/// the others leave of 100.  His fourth schedule, D = `[(6, 100)]`, is the arm `hold6`.
pub const HIS_L40: [(usize, u8); 2] = [(1, 40), (7, 60)];
pub const HIS_L35: [(usize, u8); 2] = [(1, 35), (9, 65)];
pub const HIS_L30: [(usize, u8); 6] = [(10, 30), (18, 18), (26, 16), (34, 17), (42, 18), (50, 1)];
/// The other ladder families `his_rule.py:112` replays beside his own
/// (`06_tails_exit_replay/tails_replay.py:27-32` `FAMILIES`), in the order added here.
pub const LADDER_FAMILIES: [(&str, &[(usize, u8)]); 7] = [
    ("late60", &[(11, 60), (16, 40)]),
    ("40late", &[(7, 40), (13, 20), (19, 20), (28, 20)]),
    ("quick35_t1", &[(1, 35), (10, 65)]),
    ("twap", &[(10, 30), (19, 17), (28, 17), (39, 17), (49, 17), (58, 2)]),
    ("20x5", &[(13, 20), (20, 20), (29, 20), (35, 20), (42, 20)]),
    ("17x5_15", &[(18, 17), (27, 17), (35, 17), (43, 17), (51, 17), (60, 15)]),
    ("35_30_30", &[(0, 35), (19, 30), (29, 30), (39, 5)]),
];
/// His one conditional element: hold the due chunk while the price is at least 1.10 × the price
/// at his previous chunk (`P1_price_ge_110_prev_chunk`; `tails_replay.py:25` `SKIP_NUM, SKIP_DEN`).
pub const HIS_HOLD_NUM: u32 = 11;
pub const HIS_HOLD_DEN: u32 = 10;

/// The target's exits as paper arms, in a fixed order, ADDED after the ten of `arm_specs`
/// (review batch 9, 2026-10-04; the user's "keep the shadow arms of the target wallet, all types
/// of exit strategies, for the live test").  Seventeen values, every one with protect OFF — his
/// rule has no stop and no interrupt (`his_rule.py:115-117` builds the protect forms as OUR
/// overlay on his schedule; they are not built here):
///
/// * `his_L40`, `his_L35`, `his_L30` — each plain (a `Ladder`: without a deferral the chain is
///   the fixed schedule), `+cond` (his hold, for as long as it holds) and `+cond_cap1` (at most
///   one deferral a chunk);
/// * `hold6+cond` — his D with the uncapped hold.  **`hold6+cond_cap1` is the existing arm
///   `green1`** (`Tick(6)` + `overlay_green(1.10)`: one deferral of one slot on `price_end_6 ≥
///   1.10 × price_end_5`), and his D plain is the existing `hold6`, so neither is added twice;
/// * the seven other ladder families of the study's script.
///
/// `timeout_k` is the paper horizon: the one thing a chain reads it for is the study's "a chunk
/// that comes due on the last slot sells everything" (`tails_replay.py:121`).
pub fn target_arm_specs(lead_sell_lam: u64, creator_sell_lam: u64) -> Vec<ArmSpec> {
    let spec = |base: Base| ExitSpecPinned { base, lead_sell_lam, creator_sell_lam, timeout_k: HORIZON_K, overlay_flow: None, overlay_green: None, protect: false };
    let hold = |cap: Option<u32>| Deferral { num: HIS_HOLD_NUM, den: HIS_HOLD_DEN, cap };
    let mut out = Vec::with_capacity(17);
    // one of his ladders in its three forms: plain, with his hold, with the hold capped at one
    let mut his = |plain: &'static str, cond: &'static str, cap1: &'static str, chunks: &[(usize, u8)]| {
        out.push(ArmSpec { id: plain, protect: false, spec: spec(Base::Ladder(chunks.to_vec())) });
        out.push(ArmSpec { id: cond, protect: false, spec: spec(Base::Chain { chunks: chunks.to_vec(), defer: hold(None) }) });
        out.push(ArmSpec { id: cap1, protect: false, spec: spec(Base::Chain { chunks: chunks.to_vec(), defer: hold(Some(1)) }) });
    };
    his("his_L40", "his_L40+cond", "his_L40+cond_cap1", &HIS_L40);
    his("his_L35", "his_L35+cond", "his_L35+cond_cap1", &HIS_L35);
    his("his_L30", "his_L30+cond", "his_L30+cond_cap1", &HIS_L30);
    out.push(ArmSpec { id: "hold6+cond", protect: false, spec: spec(Base::Chain { chunks: vec![(6, 100)], defer: hold(None) }) });
    for (id, chunks) in LADDER_FAMILIES {
        out.push(ArmSpec { id, protect: false, spec: spec(Base::Ladder(chunks.to_vec())) });
    }
    out
}

/// The arms a paper position is valued by under `sw`: the study's ten first, in their order,
/// then the target's — so a line's first ten arms are the ones it always carried.
pub fn arms_for(sw: ArmSwitches, lead_sell_lam: u64, creator_sell_lam: u64, timeout_k: usize) -> Vec<ArmSpec> {
    let mut out = if sw.study { arm_specs(lead_sell_lam, creator_sell_lam, timeout_k) } else { Vec::new() };
    if sw.target {
        out.extend(target_arm_specs(lead_sell_lam, creator_sell_lam));
    }
    out
}
