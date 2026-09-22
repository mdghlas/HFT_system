//! The curve-state helpers of the run-mode stage: the fee tier a coin is priced at (SPEC §6.2)
//! and the lane-C seed (SPEC §5, `program/SPEC.md:605-608`).  Split out of `runtime/mod.rs` to
//! keep both files under the 900-line rule; they are methods of the same `Runtime`.

use solana_pubkey::Pubkey;

use super::Runtime;
use crate::decide::CurveState;
use crate::detector::Trigger;
use crate::types::Lane;
use crate::wire::layout::Fees;
use crate::wire;

impl Runtime {
    /// The fee basis points of one coin: the last `TradeEvent`'s, else the live `FeeConfig` tier
    /// at the coin's market cap (SPEC §6.2: **never a hard-coded tier**).  A coin seeded by a
    /// `CreateEvent` alone carries no tier — the create does not report one — so a launch with no
    /// dev buy would otherwise be priced at zero fees until its first trade.
    pub(crate) fn fee_bps_of(&self, mint: &Pubkey, vs: u64, vt: u64) -> (u64, u64, u64) {
        let cached = self.cache.get(mint);
        if let Some(c) = cached {
            if c.fee_bps > 0 || c.creator_fee_bps > 0 {
                return (c.fee_bps, c.creator_fee_bps, c.cashback_bps);
            }
        }
        let (p, c) = self.tier_at(vs, vt);
        (p, c, cached.map(|c| c.cashback_bps).unwrap_or(0))
    }

    /// The live `FeeConfig` tier at a curve's own market cap (`vs × token_total_supply / vt`),
    /// `(0, 0)` while the config is not cached yet.  The one place the tier is read.
    pub(crate) fn tier_at(&self, vs: u64, vt: u64) -> (u64, u64) {
        let supply = self.global.as_ref().map(|g| g.token_total_supply as u128).unwrap_or(0);
        let mcap = wire::quote::curve_market_cap(vs as u128, vt.max(1) as u128, supply);
        match self.fee_config.as_ref().and_then(|f| f.tier_for(mcap)) {
            Some(f) => (f.protocol_bps, f.creator_bps),
            None => (0, 0),
        }
    }

    /// Fills a cache entry's fee tier when the entry carries none (SPEC §6.2).  The only way both
    /// fields are zero is a coin known solely from its `CreateEvent`: every `TradeEvent` writes
    /// `fee_basis_points @169` / `creator_fee_basis_points @217` into the entry (`book.rs`), and
    /// pump's own tiers are never both zero (the flat tier is 95/30, `wire/layout.rs` `FeeConfig`).
    /// Leaves the entry untouched when the `FeeConfig` is not cached yet — `tier_at` returns
    /// `(0, 0)` then.  **Correction 2026-09-20**: this comment previously named the builder's
    /// `min_tokens_out ≥ 1` assert as the backstop, and it is not one — zero fees make the quote
    /// too HIGH, not zero, so that assert passes and the buy fails on chain with `6042`.  The real
    /// backstop is `build_buy`'s `fee_tier_unknown` refusal, which declines to build a BUY while
    /// both fields are zero (a SELL is not guarded: there the error only raises the floor, which
    /// the `6003` ladder absorbs, and refusing to sell would strand a position).
    pub(crate) fn with_fee_tier(&self, mut c: CurveState) -> CurveState {
        if c.fee_bps == 0 && c.creator_fee_bps == 0 {
            let (p, cr) = self.tier_at(c.vs, c.vt);
            c.fee_bps = p;
            c.creator_fee_bps = cr;
        }
        c
    }

    /// The lane-C seed of SPEC §5 (`None` for anything else, or while `Global` is not cached).
    pub(crate) fn seed_lane_c(&self, t: &Trigger) -> Option<CurveState> {
        if t.key.lane != Lane::C {
            return None;
        }
        let l = t.creator_launch.as_ref()?;
        let g = self.global.as_ref()?;
        let (vs, vt) = (g.initial_virtual_sol_reserves, g.initial_virtual_token_reserves);
        // the tier is read at the coin's own market cap, `vs × token_total_supply / vt`
        let mcap = wire::quote::curve_market_cap(vs as u128, vt as u128, g.token_total_supply as u128);
        let fees = self.fee_config.as_ref().and_then(|f| f.tier_for(mcap)).unwrap_or(Fees { lp_bps: 0, protocol_bps: 0, creator_bps: 0 });
        Some(CurveState {
            vs,
            vt,
            real_sol: 0,
            real_token: g.initial_real_token_reserves,
            complete: false,
            // the creator the CURVE will store, not the `creator` argument: on a holder-reward
            // launch they differ and `creator_vault` follows the stored one
            // (`LaunchArgs::curve_creator`, `program/SPEC.md:598`; DECISIONS 52)
            creator: l.curve_creator(&t.key.mint),
            // the human: on a holder-reward launch the listed lead (the signer when listed), else
            // the `creator` argument — the `CreateEvent` of the next slot overwrites it exactly
            launcher: if l.is_holder_reward == Some(true) { t.key.lead } else { l.creator },
            create_slot: Some(t.key.slot),
            token_program: Some(l.token_program),
            // the launch instruction fixes the token program (`terminals.md:299-301`); SPEC §4.4
            mint_checked: true,
            refused: false,
            mayhem: l.is_mayhem,
            // `program/SPEC.md:601`: the create argument is deprecated and must be false; a SELL
            // never trusts a launch-seeded flag anyway (`CurveCtx::for_launch`, SPEC §13)
            cashback: false,
            fee_bps: fees.protocol_bps,
            creator_fee_bps: fees.creator_bps,
            cashback_bps: 0,
            last_slot: t.key.slot,
            last_txi: t.key.lead_txi,
            stale: false,
        })
    }
}
