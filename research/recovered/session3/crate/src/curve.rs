//! Bonding-curve arithmetic and the simulated copy trades of the signal study, reproducing
//! `recovered/session3/scripts/replay_signals.py` (`outcomes` and `simulate`) exactly:
//! the per-slot follow-through of a trigger (`G`, `F_k`, end-of-slot prices), the one-slot
//! flip `T1` at a given fill position, and the `flow` exit policy, with the study's fee and
//! tip constants.
//!
//! All SOL figures are in SOL (not lamports) once they leave the curve; reserves stay in
//! lamports and raw token units, and products use 128-bit integers exactly like Python.
//!
//! Besides the study's figures (which count every trade after the trigger, the trigger
//! wallet's own included) the outcome carries the noise filters: the net flow and the
//! distinct buyers of *other* wallets only (`g_others`, `f_others`, `followers_g`,
//! `followers_5`), and [`uniq_before`] counts the distinct other buyers already present in
//! the trigger's window (slot `s - 1` and slot `s` before the trigger).

use crate::decode::Pubkey;
use crate::route::Route;

/// pump.fun fee per side.
pub const FEE: f64 = 0.0125;
/// Relay tip assumed on the copy buy.
pub const TIP_BUY: f64 = 0.0011;
/// Relay tip assumed per sell.
pub const TIP_SELL: f64 = 0.001;
/// Base transaction fee.
pub const BASE_FEE: f64 = 0.000005;
pub const LAMPORTS: f64 = 1e9;
/// Size of the simulated copy position.
pub const COPY_SOL: f64 = 1.0;
/// `flow` policy: sell at the latest at the end of this slot offset.
pub const FLOW_MAX_K: usize = 10;
/// `flow` policy: sell when the end-of-slot price is at or below this share of the peak.
pub const FLOW_DRAWDOWN: f64 = 0.90;
/// Slot offset through which followers are counted (`followers_5`, `f5_others`).
pub const FOLLOW_K: usize = 5;

/// One trade in a mint's log; reserves are post-trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trade {
    pub slot: u64,
    pub txi: u32,
    pub intra: u16,
    pub is_buy: bool,
    pub user: Pubkey,
    pub sol: u64,
    pub tokens: u64,
    pub vs: u64,
    pub vt: u64,
    pub rs: u64,
    /// Program the trade went through.
    pub route: Route,
    /// Chain timestamp of the trade (the event's `timestamp`, unix seconds); dates the
    /// outcome's UTC day in the accumulator histories.
    pub ts: i64,
}

impl Trade {
    /// Global ordering key: slot, block position, intra-transaction index.
    pub fn key(&self) -> (u64, u32, u16) {
        (self.slot, self.txi, self.intra)
    }

    pub fn sol_f(&self) -> f64 {
        self.sol as f64 / LAMPORTS
    }
}

/// Price in lamports per raw token unit.
pub fn price(vs: u64, vt: u64) -> f64 {
    if vt == 0 {
        0.0
    } else {
        vs as f64 / vt as f64
    }
}

/// Net lamports that reach the curve for a copy of `copy_sol` (`int(s_lam / 1.0125)`).
pub fn copy_net_lamports(copy_sol: f64) -> u64 {
    let s_lam = (copy_sol * LAMPORTS) as u64;
    (s_lam as f64 / (1.0 + FEE)) as u64
}

/// Tokens received for `s_net` lamports on reserves `(vs, vt)`, minus one (the study's rounding).
pub fn buy_tokens(vs: u64, vt: u64, s_net: u64) -> i128 {
    let (vs, vt, s) = (u128::from(vs), u128::from(vt), u128::from(s_net));
    let denom = vs + s;
    if denom == 0 {
        return 0;
    }
    vt as i128 - ((vs * vt) / denom) as i128 - 1
}

/// Lamports received for selling `t` tokens on reserves `(vs, vt)`.
pub fn sell_sol(vs: u128, vt: u128, t: u128) -> u128 {
    let denom = vt + t;
    if denom == 0 {
        return 0;
    }
    vs.saturating_sub((vs * vt) / denom)
}

/// Follow-through of one trigger over `horizon` slots (index `k` = slots after the trigger).
#[derive(Clone, Debug)]
pub struct Outcome {
    pub horizon: usize,
    pub p0: f64,
    pub buys: Vec<f64>,
    pub sells: Vec<f64>,
    pub csells: Vec<f64>,
    /// Cumulative net flow `F_k`.
    pub cum: Vec<f64>,
    /// End-of-slot price (forward-filled).
    pub pend: Vec<f64>,
    /// End-of-slot reserves `(vs, vt, rs)` (forward-filled).
    pub st_end: Vec<(u64, u64, u64)>,
    /// Post-trade reserves of the first five buys after the trigger in its own slot.
    pub after_buys0: Vec<(u64, u64)>,
    /// Max post-trade price within the horizon divided by `p0`.
    pub maxx: f64,
    /// Creator sell SOL within the horizon.
    pub creator_sold_sol: f64,
    /// Creator sell tokens within the rug window.
    pub creator_sold_tokens: u64,
    /// Trades within the horizon.
    pub n_events: u32,
    /// Trades within the first 10 slots.
    pub n_events_10: u32,
    /// Cumulative net flow of wallets other than the trigger wallet.
    pub cum_others: Vec<f64>,
    /// Distinct other wallets buying behind the trigger in its own slot.
    pub followers_g: u16,
    /// Distinct other wallets buying after the trigger through slot `s + FOLLOW_K`.
    pub followers_5: u16,
}

/// Distinct pubkeys in `v` (sorted in place), saturated to `u16`.
fn distinct(v: &mut Vec<Pubkey>) -> u16 {
    v.sort_unstable();
    v.dedup();
    u16::try_from(v.len()).unwrap_or(u16::MAX)
}

/// Distinct buyers other than the trigger wallet in slot `s - 1` and in slot `s` before the
/// trigger; `before` iterates the log backwards from the trade just before the trigger.
pub fn uniq_before<'a>(before: impl Iterator<Item = &'a Trade>, trigger: &Trade) -> u16 {
    let floor = trigger.slot.saturating_sub(1);
    let mut buyers = Vec::new();
    for x in before {
        if x.slot < floor {
            break;
        }
        if x.is_buy && x.user != trigger.user {
            buyers.push(x.user);
        }
    }
    distinct(&mut buyers)
}

impl Outcome {
    /// Builds the outcome from the trades that follow `trigger` on the same mint, in order.
    ///
    /// Every trade after the trigger counts, the trigger wallet's own later buys and sells
    /// included: "other wallets" in the study means everyone but our simulated copy, which
    /// is exactly what `replay_signals.py::outcomes` does (no user filter), and the class
    /// thresholds (`F5` median 1.0 / 1.5 / 0.5, `P(G >= 1)`) were calibrated on that
    /// definition. Only the creator's sells are additionally tracked on their own.
    pub fn build<'a>(
        after: impl Iterator<Item = &'a Trade>,
        trigger: &Trade,
        creator: Pubkey,
        horizon: usize,
        rug_window: usize,
    ) -> Outcome {
        let n = horizon + 1;
        let p0 = price(trigger.vs, trigger.vt);
        let mut o = Outcome {
            horizon,
            p0,
            buys: vec![0.0; n],
            sells: vec![0.0; n],
            csells: vec![0.0; n],
            cum: vec![0.0; n],
            pend: vec![p0; n],
            st_end: vec![(trigger.vs, trigger.vt, trigger.rs); n],
            after_buys0: Vec::with_capacity(5),
            maxx: 1.0,
            creator_sold_sol: 0.0,
            creator_sold_tokens: 0,
            n_events: 0,
            n_events_10: 0,
            cum_others: vec![0.0; n],
            followers_g: 0,
            followers_5: 0,
        };
        let mut has_trade = vec![false; n];
        let mut net_others = vec![0.0; n];
        let mut buyers_g = Vec::new();
        let mut buyers_5 = Vec::new();
        let mut maxp = p0;
        let span = horizon.max(rug_window) as u64;
        for x in after {
            let k64 = x.slot.saturating_sub(trigger.slot);
            if k64 > span {
                break;
            }
            let is_creator = x.user == creator;
            if !x.is_buy && is_creator && k64 as usize <= rug_window {
                o.creator_sold_tokens = o.creator_sold_tokens.saturating_add(x.tokens);
            }
            let k = k64 as usize;
            if k > horizon {
                continue;
            }
            o.n_events += 1;
            if k <= 10 {
                o.n_events_10 += 1;
            }
            let v = x.sol_f();
            let is_other = x.user != trigger.user;
            if is_other {
                net_others[k] += if x.is_buy { v } else { -v };
            }
            if x.is_buy {
                o.buys[k] += v;
                if k == 0 && o.after_buys0.len() < 5 {
                    o.after_buys0.push((x.vs, x.vt));
                }
                if is_other && k <= FOLLOW_K {
                    buyers_5.push(x.user);
                    if k == 0 {
                        buyers_g.push(x.user);
                    }
                }
            } else {
                o.sells[k] += v;
                if is_creator {
                    o.creator_sold_sol += v;
                    o.csells[k] += v;
                }
            }
            has_trade[k] = true;
            o.st_end[k] = (x.vs, x.vt, x.rs);
            let p = price(x.vs, x.vt);
            if p > maxp {
                maxp = p;
            }
        }
        let mut cum = 0.0;
        let mut cum_others = 0.0;
        for (k, &filled) in has_trade.iter().enumerate() {
            cum += o.buys[k] - o.sells[k];
            o.cum[k] = cum;
            cum_others += net_others[k];
            o.cum_others[k] = cum_others;
            if k > 0 && !filled {
                o.st_end[k] = o.st_end[k - 1];
            }
            o.pend[k] = price(o.st_end[k].0, o.st_end[k].1);
        }
        o.followers_g = distinct(&mut buyers_g);
        o.followers_5 = distinct(&mut buyers_5);
        o.maxx = if p0 > 0.0 { maxp / p0 } else { 1.0 };
        o
    }

    /// Net SOL that landed behind the trigger inside its own slot (every wallet, see `build`).
    pub fn g(&self) -> f64 {
        self.buys[0] - self.sells[0]
    }

    /// Cumulative net flow through slot offset `k` (clamped to the horizon), every wallet.
    pub fn f(&self, k: usize) -> f64 {
        self.cum[k.min(self.horizon)]
    }

    /// `G` without the trigger wallet's own later trades.
    pub fn g_others(&self) -> f64 {
        self.cum_others[0]
    }

    /// `F_k` without the trigger wallet's own later trades.
    pub fn f_others(&self, k: usize) -> f64 {
        self.cum_others[k.min(self.horizon)]
    }

    /// End-of-slot price at offset `k` relative to the trigger price.
    pub fn px(&self, k: usize) -> f64 {
        if self.p0 > 0.0 {
            self.pend[k.min(self.horizon)] / self.p0
        } else {
            1.0
        }
    }

    /// Real SOL in the curve at the end of slot offset `k`.
    pub fn reach_sol(&self, k: usize) -> f64 {
        self.st_end[k.min(self.horizon)].2 as f64 / LAMPORTS
    }

    /// No trade within the first ten slots.
    pub fn dead(&self) -> bool {
        self.n_events_10 == 0
    }

    /// Reserves our copy fills on at position `k`: `k = 1` right behind the trigger,
    /// `k >= 2` behind `k - 1` further buys in the trigger slot (or the end of the slot when
    /// fewer buys followed). The study's `T1_pos{N}` is position `N + 1` here.
    pub fn fill_at_position(&self, trigger: &Trade, k: usize) -> (u64, u64) {
        if k <= 1 {
            return (trigger.vs, trigger.vt);
        }
        match self.after_buys0.get(k - 2) {
            Some(&(vs, vt)) => (vs, vt),
            None => (self.st_end[0].0, self.st_end[0].1),
        }
    }
}

/// An open simulated position and its running exit accounting.
struct Position {
    s_net: u64,
    t_us: u128,
    p_entry: f64,
    remaining: u128,
    sold_sol: f64,
    n_sells: u32,
    out_gross: u128,
    tok_sold: u128,
}

impl Position {
    fn open(fill_vs: u64, fill_vt: u64, copy_sol: f64) -> Option<Position> {
        let s_net = copy_net_lamports(copy_sol);
        let t_us = buy_tokens(fill_vs, fill_vt, s_net);
        if t_us <= 0 {
            return None;
        }
        let t_us = t_us as u128;
        let denom = u128::from(fill_vt).checked_sub(t_us)?;
        if denom == 0 {
            return None;
        }
        Some(Position {
            s_net,
            t_us,
            p_entry: (u128::from(fill_vs) + u128::from(s_net)) as f64 / denom as f64,
            remaining: t_us,
            sold_sol: 0.0,
            n_sells: 0,
            out_gross: 0,
            tok_sold: 0,
        })
    }

    /// Sells everything left on the end-of-slot reserves of offset `k`, adjusted for our fill.
    fn sell_all(&mut self, o: &Outcome, k: usize) {
        let amt = self.remaining;
        if amt == 0 {
            return;
        }
        let (vs, vt, _) = o.st_end[k.min(o.horizon)];
        let vs = i128::from(vs) + i128::from(self.s_net) - self.out_gross as i128;
        let vt = i128::from(vt) - self.t_us as i128 + self.tok_sold as i128;
        if vs <= 0 || vt <= 0 {
            return;
        }
        let gross = sell_sol(vs as u128, vt as u128, amt);
        self.sold_sol += gross as f64 * (1.0 - FEE) / LAMPORTS;
        self.out_gross += gross;
        self.tok_sold += amt;
        self.remaining -= amt;
        self.n_sells += 1;
    }

    fn pnl(&self, copy_sol: f64) -> f64 {
        let cost = copy_sol + TIP_BUY + BASE_FEE + f64::from(self.n_sells) * (TIP_SELL + BASE_FEE);
        self.sold_sol - cost
    }
}

/// One-slot flip: buy `copy_sol` exact-in at `(fill_vs, fill_vt)`, sell everything on the
/// end-of-slot reserves of the next slot. Returns SOL of profit, or `None` if the fill is
/// impossible (no tokens left on the curve).
pub fn simulate_t1(o: &Outcome, fill_vs: u64, fill_vt: u64, copy_sol: f64) -> Option<f64> {
    let mut p = Position::open(fill_vs, fill_vt, copy_sol)?;
    if o.horizon >= 1 {
        p.sell_all(o, 1);
    }
    if p.remaining > 0 {
        p.sell_all(o, o.horizon);
    }
    Some(p.pnl(copy_sol))
}

/// `flow` policy: hold from slot +1, sell everything on the first slot whose net flow is
/// non-positive or whose end-of-slot price is at or below 90% of the peak since entry, and at
/// slot +10 at the latest.
pub fn simulate_flow(o: &Outcome, fill_vs: u64, fill_vt: u64, copy_sol: f64) -> Option<f64> {
    let mut p = Position::open(fill_vs, fill_vt, copy_sol)?;
    let mut maxp = p.p_entry;
    for k in 0..=o.horizon {
        let pr = o.pend[k];
        let px = pr / p.p_entry;
        if pr > maxp {
            maxp = pr;
        }
        if k == 0 {
            continue;
        }
        let net = o.buys[k] - o.sells[k];
        if net <= 0.0 || px <= FLOW_DRAWDOWN * (maxp / p.p_entry) || k == FLOW_MAX_K {
            p.sell_all(o, k);
            break;
        }
    }
    if p.remaining > 0 {
        p.sell_all(o, o.horizon);
    }
    Some(p.pnl(copy_sol))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_the_study() {
        assert_eq!(copy_net_lamports(1.0), 987_654_320);
        assert!((TIP_BUY + BASE_FEE + TIP_SELL + BASE_FEE - 0.00211).abs() < 1e-12);
    }

    #[test]
    fn curve_math_matches_python_integers() {
        // vt - (vs*vt)//(vs+s) - 1 on the fixture's post-dev-buy reserves
        let t = buy_tokens(32_500_000_000, 990_461_538_461_539, 987_654_320);
        assert_eq!(t, 29_211_768_847_934);
        let s = sell_sol(33_487_654_320, 961_249_769_613_605, 29_211_768_847_934);
        assert_eq!(s, 987_654_320);
    }

    #[allow(clippy::too_many_arguments)]
    fn trade(slot: u64, txi: u32, user: u8, is_buy: bool, sol: u64, tokens: u64, vs: u64, vt: u64, rs: u64) -> Trade {
        Trade {
            slot,
            txi,
            intra: 0,
            is_buy,
            user: Pubkey([user; 32]),
            sol,
            tokens,
            vs,
            vt,
            rs,
            route: Route::UNKNOWN,
            ts: 0,
        }
    }

    #[test]
    fn empty_follow_through_is_a_fee_loss() {
        let trig = trade(100, 1, 9, true, 1_000_000_000, 1, 33_500_000_000, 960_895_522_388_059, 3_500_000_000);
        let o = Outcome::build(std::iter::empty(), &trig, Pubkey([1; 32]), 20, 30);
        assert_eq!(o.g(), 0.0);
        assert!(o.dead());
        assert_eq!(o.px(5), 1.0);
        let t1 = simulate_t1(&o, trig.vs, trig.vt, 1.0).unwrap();
        // round trip on unchanged reserves: lose both fees, the rounding and the tips
        assert!(t1 < -0.024 && t1 > -0.028, "{t1}");
        let (vs, vt) = o.fill_at_position(&trig, 3);
        assert_eq!((vs, vt), (trig.vs, trig.vt));
    }

    #[test]
    fn flow_counts_the_trigger_wallets_own_later_trades() {
        // W buys 1 SOL (trigger), W itself sells 0.5 in the same slot, X buys 2 behind it:
        // G = 2 - 0.5 = 1.5 as in replay_signals.py (an other-wallets-only rule would say 2).
        let trig = trade(10, 5, b'W', true, 1_000_000_000, 1, 33_500_000_000, 960_895_522_388_059, 3_500_000_000);
        let own_sell = trade(10, 7, b'W', false, 500_000_000, 1, 33_000_000_000, 975_000_000_000_000, 3_000_000_000);
        let other_buy = trade(10, 9, b'X', true, 2_000_000_000, 1, 35_000_000_000, 920_000_000_000_000, 5_000_000_000);
        let creator_sell = trade(12, 1, b'C', false, 300_000_000, 40, 34_700_000_000, 928_000_000_000_000, 4_700_000_000);
        let after = [own_sell, other_buy, creator_sell];
        let o = Outcome::build(after.iter(), &trig, Pubkey([b'C'; 32]), 20, 30);
        assert!((o.g() - 1.5).abs() < 1e-9, "G {}", o.g());
        assert!((o.f(1) - 1.5).abs() < 1e-9);
        assert!((o.f(5) - 1.2).abs() < 1e-9, "F5 {}", o.f(5));
        assert!((o.creator_sold_sol - 0.3).abs() < 1e-9);
        assert_eq!(o.creator_sold_tokens, 40);
        assert_eq!(o.n_events, 3);
        // the noise filters leave W's own sell out: G_others = 2.0, one follower (X)
        assert!((o.g_others() - 2.0).abs() < 1e-9, "g_others {}", o.g_others());
        assert!((o.f_others(5) - 1.7).abs() < 1e-9, "f5_others {}", o.f_others(5));
        assert_eq!(o.followers_g, 1);
        assert_eq!(o.followers_5, 1);
    }

    /// The trigger wallet buys again behind itself: `G` counts it, `g_others` does not, and
    /// it is no follower; a wallet that buys twice is one follower; sells are not followers.
    #[test]
    fn followers_and_others_exclude_the_trigger_wallet() {
        let trig = trade(10, 5, b'W', true, 1_000_000_000, 1, 33_500_000_000, 960_895_522_388_059, 3_500_000_000);
        let own_again = trade(10, 6, b'W', true, 2_000_000_000, 1, 35_500_000_000, 906_000_000_000_000, 5_500_000_000);
        let x_sell = trade(10, 8, b'X', false, 100_000_000, 1, 35_400_000_000, 909_000_000_000_000, 5_400_000_000);
        let y1 = trade(11, 1, b'Y', true, 300_000_000, 1, 35_700_000_000, 901_000_000_000_000, 5_700_000_000);
        let y2 = trade(12, 1, b'Y', true, 300_000_000, 1, 36_000_000_000, 894_000_000_000_000, 6_000_000_000);
        let z = trade(15, 1, b'Z', true, 500_000_000, 1, 36_500_000_000, 882_000_000_000_000, 6_500_000_000);
        let late = trade(16, 1, b'Q', true, 900_000_000, 1, 37_400_000_000, 861_000_000_000_000, 7_400_000_000);
        let after = [own_again, x_sell, y1, y2, z, late];
        let o = Outcome::build(after.iter(), &trig, Pubkey([b'C'; 32]), 20, 30);
        assert!((o.g() - 1.9).abs() < 1e-9, "G counts the own buy: {}", o.g());
        assert!((o.g_others() + 0.1).abs() < 1e-9, "g_others is X's sell only: {}", o.g_others());
        assert_eq!(o.followers_g, 0, "nobody else bought in the trigger slot");
        assert!((o.f(5) - 3.0).abs() < 1e-9, "F5 {}", o.f(5));
        assert!((o.f_others(5) - 1.0).abs() < 1e-9, "f5_others {}", o.f_others(5));
        assert_eq!(o.followers_5, 2, "Y (twice) and Z; Q at +6 is outside");
        assert!(o.g() > o.g_others());
        // uniq_before: slot s-1 and slot s before the trigger, other buyers only
        let before = [
            trade(8, 1, b'A', true, 100_000_000, 1, 1, 1, 1),  // too old
            trade(9, 1, b'B', true, 100_000_000, 1, 1, 1, 1),
            trade(9, 2, b'B', true, 100_000_000, 1, 1, 1, 1),  // B again
            trade(9, 3, b'C', false, 100_000_000, 1, 1, 1, 1), // a sell
            trade(10, 1, b'W', true, 100_000_000, 1, 1, 1, 1), // the trigger wallet itself
            trade(10, 2, b'D', true, 100_000_000, 1, 1, 1, 1),
        ];
        assert_eq!(uniq_before(before.iter().rev(), &trig), 2, "B and D");
        assert_eq!(uniq_before(std::iter::empty(), &trig), 0);
    }
}
