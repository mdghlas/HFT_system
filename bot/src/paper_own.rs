//! The paper arms on OUR OWN landed fill (review batch 9, 2026-10-04; live runs only;
//! `docs/review_2026-10-03/fixes/batch9_arms.md`): what `runtime/live.rs` hands over when a live
//! position is booked, the state of the window opened on it, and the book's `open_live_fill`.
//!
//! Split out of `paper.rs` to keep that file inside the ~900-line rule; `paper.rs` re-exports the
//! two types.  **Paper only**: nothing here builds, signs or sends anything.

use solana_pubkey::Pubkey;

use crate::book::SlotObsBuilder;
use crate::detector::TriggerKey;
use crate::engine_json::ExitSpecPinned;
use crate::paper::{arms_for, base_arm_id, Fill, PaperBook, PaperPosition};

/// What `runtime/live.rs` `open_live` hands over when a live position is booked from its own
/// frame (review batch 9): the real fill — slot, index, tokens, the SOL spent, the reserves it
/// left — so the arm set can be valued on what the bot actually bought, beside what the live
/// exit then realised on the same position.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnFillIn {
    /// the live position's id in the book (its `buy_landed` line's `position_id`)
    pub position_id: u64,
    /// the TRIGGER's key: the join key of the decision row and of the trigger's own paper rows
    pub key: TriggerKey,
    pub creator: Pubkey,
    /// the human launcher — the wallet whose sells the live exit's creator interrupt watches
    /// (`Book::live_open`), so a protect arm here reads what the live exit read
    pub launcher: Pubkey,
    pub class: String,
    pub engine_class: Option<String>,
    pub class_ix: usize,
    /// the hot key: its later trades on the coin are ours, never the market's
    pub hot: Pubkey,
    pub fill_slot: u64,
    pub fill_txi: u32,
    /// what the buy spent — the position's size, the P&L reference (the live book's `sol_in`)
    pub size_lamports: u64,
    /// the fill's `sol_amount` (what reached the curve) and `token_amount`
    pub sol_amount: u64,
    pub token_amount: u64,
    /// the virtual reserves our buy LEFT
    pub vs: u64,
    pub vt: u64,
    /// the position's own pinned exit (its base is the row's `base_arm`)
    pub spec: ExitSpecPinned,
}

/// The state of a window opened on our own fill.
///
/// **The pool the arms are valued on keeps our position in it.**  The chain's reserves after our
/// buy already carry it, so nothing is added back (`s_net = 0` in the valuation, where a paper
/// fill adds its own).  When the LIVE exit then sells, the chain's reserves lose `out` lamports
/// that an arm still holding has not taken: every later observation is put back on the pool
/// "had our key not traded again" — `vs = vs_chain + net_out`, `vt = vs_chain·vt_chain / vs` —
/// the same constant-product carry the study uses for its own fill (`curve.rs:1644-1653`).  Our
/// own later trades are not market flow and are counted in no slot's buys or sells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnFill {
    pub position_id: u64,
    pub hot: Pubkey,
    /// gross lamports our own later sells took out of the curve, less what our later buys put in
    pub net_out: i128,
}

impl OwnFill {
    /// One trade on the coin, for a window opened on our own fill.
    pub(crate) fn on_trade(&mut self, obs: &mut SlotObsBuilder, slot: u64, txi: u32, trade: &crate::wire::events::Trade) {
        if slot < obs.fill_slot || (slot == obs.fill_slot && txi <= obs.fill_txi) {
            // at or before our fill — our own buy among them
            return;
        }
        if trade.user == self.hot {
            let lam = i128::from(trade.sol_amount);
            self.net_out += if trade.is_buy { -lam } else { lam };
            return;
        }
        if self.net_out == 0 {
            obs.on_trade(slot, txi, trade);
            return;
        }
        let vs = i128::from(trade.virtual_sol_reserves) + self.net_out;
        let k_prod = u128::from(trade.virtual_sol_reserves) * u128::from(trade.virtual_token_reserves);
        let mut t = trade.clone();
        match u64::try_from(vs).ok().filter(|v| *v > 0) {
            Some(vs) => {
                t.virtual_sol_reserves = vs;
                t.virtual_token_reserves = u64::try_from(k_prod / u128::from(vs)).unwrap_or(u64::MAX);
            }
            // a pool that could not hold the position: the window is void, as any slot
            // without reserves is (`SlotObsBuilder::on_trade`)
            None => {
                t.virtual_sol_reserves = 0;
                t.virtual_token_reserves = 0;
            }
        }
        obs.on_trade(slot, txi, &t);
    }
}

impl PaperBook {
    /// Review batch 9 — the arm set on OUR OWN landed buy (live runs only): one window, at the
    /// position's real size and entry, written as `ev = "paper_live_fill"` with the live
    /// position's id.  `false` (nothing opened) when both arm families are off or the fill
    /// carries no reserves.  **Paper only**: nothing here builds, signs or sends anything.
    pub fn open_live_fill(&mut self, f: OwnFillIn) -> bool {
        if !self.arms.any() || f.token_amount == 0 || f.vs == 0 || f.vt == 0 {
            return false;
        }
        // the price our fill left: the same quantity a paper fill's `p_entry` is
        let p_entry = f.vs as f64 / f.vt as f64;
        let obs = SlotObsBuilder::new(f.fill_slot, f.fill_txi, f.key.lead, f.launcher, f.vs, f.vt, p_entry);
        let specs = arms_for(self.arms, f.spec.lead_sell_lam, f.spec.creator_sell_lam, f.spec.timeout_k);
        self.open.push(PaperPosition {
            key: f.key,
            creator: f.creator,
            class: f.class,
            engine_class: f.engine_class,
            class_ix: f.class_ix,
            base_arm: base_arm_id(&f.spec),
            size_lamports: f.size_lamports,
            fill: Fill { s_net: f.sol_amount, t_us: f.token_amount, p_entry },
            vs_fill: f.vs,
            vt_fill: f.vt,
            obs,
            specs,
            complete_k: None,
            censored: false,
            late: None,
            own: Some(OwnFill { position_id: f.position_id, hot: f.hot, net_out: 0 }),
            age_out: None,
        });
        self.opened += 1;
        self.opened_own += 1;
        true
    }
}
