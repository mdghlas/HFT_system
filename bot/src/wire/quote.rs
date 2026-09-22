//! The venues' integer price arithmetic (bot/SPEC.md §6.2; bot/facts/templates.md §4), ported
//! from `program/svm-tests/src/lib.rs:304-341` and `tests/e2e.rs:452-460` — the formulas the
//! harness proved equal pump's own fills and payouts to the unit.  All `u128`, no floats.

/// `ceil(amount × bps / 10,000)` — every pump fee rounds up (`lib.rs:322-326`).
pub fn ceil_bps(amount: u128, bps: u128) -> u128 {
    (amount * bps).div_ceil(10_000)
}

/// `floor(x × (10,000 − allowance_bps) / 10,000)` — the engine's allowance floor
/// (`templates.md:191,202`).  Callers assert `allowance_bps < 10,000`.
pub fn floor_allowance(x: u128, allowance_bps: u128) -> u128 {
    x * (10_000u128.saturating_sub(allowance_bps)) / 10_000
}

/// What pump's `buy_exact_sol_in(spendable)` does with the SOL (`e2e.rs:452-460`;
/// `templates.md:187-189`; `program/SPEC.md:517-526`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuyQuote {
    /// The SOL that reaches the curve after the fee correction.
    pub net_in: u128,
    /// `ceil_bps(net, protocol) + ceil_bps(net, creator)`.
    pub fees: u128,
    /// Tokens received: `(net − 1) × vt / (vs + net − 1)` — equals the fill to the unit
    /// (2,262,561,876,534 on `curve_DVL2…`, `cu.md:100`).
    pub tokens: u128,
}

/// pump's own SOL → tokens quote on reserves `(vsr, vtr)` with the fee bps of the last
/// `TradeEvent` (never constants).  `None` when `spendable` is too small to buy anything
/// (net would underflow) — the caller treats it as an unpriceable buy.
///
/// **There is deliberately no holder-rewards term here, and adding one would be an active error.**
/// The holder reward is a REDIRECT of the creator fee, not a charge on top of it: on 6,316 of
/// 6,316 landed holder-reward trades `creator_fee == holder_rewards` and
/// `creator_fee_bps == holder_rewards_bps`, and on all 3,656 SOL-quote ones the creator-vault
/// delta equals `creator_fee` with no other account credited those lamports — the charge is
/// exactly `net + ceil(net·protocol) + ceil(net·creator)`, which is what this function computes
/// (`bot/facts/holder_rewards.md` §3; DECISIONS 52(e) asked the question, §3 answered it).
/// A `holder_rewards_bps` term would double-charge 30 bps, making `min_tokens_out` ~30 bps
/// pessimistic and losing fills we should take.  Regression: `holder_reward_fee_is_a_redirect`
/// in `tests/holder_rewards.rs`, on a real holder-reward `TradeEvent`.
pub fn buy_quote(spendable: u128, vsr: u128, vtr: u128, protocol_bps: u128, creator_bps: u128) -> Option<BuyQuote> {
    let total = protocol_bps + creator_bps;
    let mut net = spendable * 10_000 / (10_000 + total);
    let fees = ceil_bps(net, protocol_bps) + ceil_bps(net, creator_bps);
    if net + fees > spendable {
        net -= net + fees - spendable;
    }
    if net == 0 {
        return None;
    }
    let denom = vsr + net - 1;
    if denom == 0 {
        return None;
    }
    let tokens = (net - 1) * vtr / denom;
    Some(BuyQuote { net_in: net, fees: ceil_bps(net, protocol_bps) + ceil_bps(net, creator_bps), tokens })
}

/// Reserves after a `buy_exact_sol_in(s)` on `(vs0, vt0)`: `R1 = (vs0 + net, vt0 − tokens)`
/// (`templates.md:184-185`; `program/SPEC.md:521-523`).
pub fn project_exact_sol_in(vs0: u128, vt0: u128, s: u128, protocol_bps: u128, creator_bps: u128) -> Option<(u128, u128)> {
    let q = buy_quote(s, vs0, vt0, protocol_bps, creator_bps)?;
    Some((vs0 + q.net_in, vt0.checked_sub(q.tokens)?))
}

/// Reserves after a legacy `buy(amount, max_sol_cost)` on `(vs0, vt0)`: the IDL reverse quote
/// `net = ceil(amount × vs0 / (vt0 − amount)) + 1` → `R1 = (vs0 + net, vt0 − amount)`
/// (`templates.md:185-186`; `program/SPEC.md:524-525`).
pub fn project_token_buy(vs0: u128, vt0: u128, amount: u128) -> Option<(u128, u128)> {
    let left = vt0.checked_sub(amount)?;
    if left == 0 {
        return None;
    }
    let net = (amount * vs0).div_ceil(left) + 1;
    Some((vs0 + net, left))
}

/// The bonding curve's gross payout for `t` tokens, pump's own integer form
/// `floor(vs × t / (vt + t))` (`lib.rs:312-320`; exact on every harness sale, `cu.md:23-32`).
pub fn curve_sell_gross(vs: u128, vt: u128, t: u128) -> u128 {
    let denom = vt + t;
    if denom == 0 {
        return 0;
    }
    (vs * t) / denom
}

/// What pump actually pays out: gross minus each fee, each rounded up (`lib.rs:329-331`).
pub fn curve_net(gross: u128, fee_bps: u128, creator_bps: u128) -> u128 {
    gross.saturating_sub(ceil_bps(gross, fee_bps)).saturating_sub(ceil_bps(gross, creator_bps))
}

/// The floor pump compares `min_sol_output` against: `net` on a plain coin, `net −
/// ceil_bps(gross, cashback_bps)` on a cashback coin [measured, step 1a: the cashback vector's
/// floor probes `program/svm-tests/results/template_vectors.json` `sell_keep0_close_cashback`
/// — `event_net` fails 6003, `event_net − cashback` lands].  `cashback_bps` = 0 on a plain coin.
pub fn curve_sell_floor_base(gross: u128, fee_bps: u128, creator_bps: u128, cashback_bps: u128) -> u128 {
    curve_net(gross, fee_bps, creator_bps).saturating_sub(ceil_bps(gross, cashback_bps))
}

/// PumpSwap's quote-out before fees (`lib.rs:333-341`; `templates.md:205-206`):
/// `(quote_reserve + virtual_quote_reserves) × base_in / (base_reserve + base_in)`.
pub fn amm_quote_out(quote_reserve: u128, virtual_quote_reserves: u128, base_reserve: u128, base_in: u128) -> u128 {
    let denom = base_reserve + base_in;
    if denom == 0 {
        return 0;
    }
    ((quote_reserve + virtual_quote_reserves) * base_in) / denom
}

/// The AMM's net: `quote_out` minus lp / protocol / creator, each `ceil_bps` on `quote_out`
/// (`templates.md:210-211`: 3,275,752,805 − 6,551,506 − 31,119,652 − 1,637,877 = 3,236,443,770).
pub fn amm_net(quote_out: u128, lp_bps: u128, protocol_bps: u128, creator_bps: u128) -> u128 {
    quote_out
        .saturating_sub(ceil_bps(quote_out, lp_bps))
        .saturating_sub(ceil_bps(quote_out, protocol_bps))
        .saturating_sub(ceil_bps(quote_out, creator_bps))
}

/// The pool's market cap the AMM fee tier is chosen by:
/// `(quote_reserve + virtual_quote_reserves) × mint_supply / base_reserve` (`templates.md:213`).
pub fn amm_market_cap(quote_reserve: u128, virtual_quote_reserves: u128, mint_supply: u128, base_reserve: u128) -> u128 {
    if base_reserve == 0 {
        return 0;
    }
    (quote_reserve + virtual_quote_reserves) * mint_supply / base_reserve
}

/// The curve's market cap for the pump fee tier: `vs × token_total_supply / vt` (SPEC §5).
pub fn curve_market_cap(vs: u128, vt: u128, token_total_supply: u128) -> u128 {
    if vt == 0 {
        return 0;
    }
    vs * token_total_supply / vt
}

#[cfg(test)]
mod tests {
    use super::*;

    // program/fixtures/curve_DVL2…json curve_state at slot 447,836,528
    const VS: u128 = 83_573_467_413;
    const VT: u128 = 385_170_099_858_500;

    #[test]
    fn buy_quote_matches_fixture_fill() {
        // templates.md:189 / cu.md:100: 0.5 SOL on curve_DVL2… fills 2,262,561,876,534 to the unit.
        let q = buy_quote(500_000_000, VS, VT, 95, 30).unwrap();
        assert_eq!(q.tokens, 2_262_561_876_534);
        assert!(q.net_in + q.fees <= 500_000_000);
        // the legacy-Token fixture (curve_26qm…): 5,732,965,118,589 (template_vectors.json)
        let q2 = buy_quote(500_000_000, 52_410_933_889, 614_184_831_223_386, 95, 30).unwrap();
        assert_eq!(q2.tokens, 5_732_965_118_589);
    }

    #[test]
    fn sell_net_matches_fixture_events() {
        // template_vectors.json sell_keep0_close_t22: A = 5e12 → sol_amount 1,070,987,595, net 1,057,600,249
        let gross = curve_sell_gross(VS, VT, 5_000_000_000_000);
        assert_eq!(gross, 1_070_987_595);
        assert_eq!(curve_net(gross, 95, 30), 1_057_600_249);
        // keep K = 1e6 → sold 5e12 − 1e6: 1,057,600,040
        let gross_k = curve_sell_gross(VS, VT, 5_000_000_000_000 - 1_000_000);
        assert_eq!(curve_net(gross_k, 95, 30), 1_057_600_040);
        // the cashback coin: event gross 28,169,425, net 27,901,815, floor 27,817,306 (cashback 30 bps)
        let g = curve_sell_gross(30_126_773_370, 1_068_484_820_935_874, 1_000_000_000_000);
        assert_eq!(g, 28_169_425);
        assert_eq!(curve_net(g, 95, 0), 27_901_815);
        assert_eq!(curve_sell_floor_base(g, 95, 0, 30), 27_817_306);
        assert_eq!(curve_sell_floor_base(g, 95, 0, 0), 27_901_815);
    }

    #[test]
    fn amm_quote_matches_3236443770() {
        // templates.md:209-211 on amm_hb7Q…: reserves 97,423,976,442 / 170,545,117,929,552,
        // virtual_quote_reserves 17,584,506,061, tier (20, 5, 95) → net 3,236,443,770 (cu.md:118).
        let out = amm_quote_out(97_423_976_442, 17_584_506_061, 170_545_117_929_552, 5_000_000_000_000);
        assert_eq!(out, 3_275_752_805);
        assert_eq!(amm_net(out, 20, 5, 95), 3_236_443_770);
    }

    #[test]
    fn projections() {
        let (vs1, vt1) = project_exact_sol_in(VS, VT, 500_000_000, 95, 30).unwrap();
        let q = buy_quote(500_000_000, VS, VT, 95, 30).unwrap();
        assert_eq!(vs1, VS + q.net_in);
        assert_eq!(vt1, VT - q.tokens);
        let (vs2, vt2) = project_token_buy(VS, VT, 1_000_000_000_000).unwrap();
        assert_eq!(vt2, VT - 1_000_000_000_000);
        assert_eq!(vs2, VS + (1_000_000_000_000u128 * VS).div_ceil(VT - 1_000_000_000_000) + 1);
        assert!(project_token_buy(VS, VT, VT).is_none());
        assert!(buy_quote(0, VS, VT, 95, 30).is_none());
        assert_eq!(floor_allowance(10_000, 50), 9_950);
        assert_eq!(ceil_bps(223_374_737, 95), 2_122_061);
        assert_eq!(ceil_bps(223_374_737, 30), 670_125);
    }
}
