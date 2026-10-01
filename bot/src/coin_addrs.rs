//! A coin's derived addresses, computed ONCE when the coin is first seen and kept beside its
//! `CurveState` in the curve cache (step 3D of `docs/NEXT_SESSION.md`; plan
//! `bot/plan_2026-09-30/S1_feeds_and_decision_thread.md` D2).
//!
//! Before this the BUY builder ran five `find_program_address` loops per COPY (`templates/buy.rs`
//! derived `bonding_curve`, `associated_bonding_curve`, `creator_vault`, `bonding_curve_v2` and
//! our `user_volume_accumulator` inside `build_buy`, and `runtime/build.rs` called it once per
//! relay target).  Each loop is sha256 + an on-curve check per bump, tens of microseconds, on the
//! decision thread, between the trigger and the send.  Now the coin's four addresses are derived
//! when its `CreateEvent` (or first trade, or account read) enters the cache, our own
//! `user_volume_accumulator` once per run, and the build path derives only the per-intent seeded
//! token account (`wire::seeded`, one sha256, no curve check) — `wire::pda_derivations()` counts
//! the loops, and `runtime/tests.rs::build_buy_derives_no_pda_with_cached_addrs` asserts zero.
//!
//! Dependency direction (SPEC §1): this is a leaf over `wire`; `book` stores it, `templates`
//! reads it.

use solana_pubkey::Pubkey;

use crate::wire;

/// The per-coin address set of the 18-account `buy_exact_sol_in` list (`templates.md:81-103`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoinAddrs {
    pub mint: Pubkey,
    /// `PDA(PUMP, ["bonding-curve", mint])`
    pub bonding_curve: Pubkey,
    /// `PDA(PUMP, ["bonding-curve-v2", mint])` — passed even when absent on chain
    pub bonding_curve_v2: Pubkey,
    /// the mint's token program, when known.  A coin first seen by a `TradeEvent` (its creation
    /// unseen) carries none — such a coin is `AgeUnknown` and never bought (DECISIONS 48), so
    /// its curve token account is left underived rather than guessed.
    pub token_program: Option<Pubkey>,
    /// `ata(bonding_curve, token_program, mint)` — `None` while the token program is unknown
    pub associated_bonding_curve: Option<Pubkey>,
    /// the creator the CURVE stores — what `creator_vault` follows (DECISIONS 52: on a
    /// holder-reward coin this is `PDA(PUMP, ["holder-rewards", mint])`, not the launcher)
    pub creator: Pubkey,
    /// `PDA(PUMP, ["creator-vault", creator])`
    pub creator_vault: Pubkey,
}

impl CoinAddrs {
    /// Derives the set: three or four PDA loops, once per coin.
    pub fn derive(mint: &Pubkey, token_program: Option<Pubkey>, creator: &Pubkey) -> CoinAddrs {
        let bonding_curve = wire::bonding_curve(mint);
        CoinAddrs {
            mint: *mint,
            bonding_curve,
            bonding_curve_v2: wire::bonding_curve_v2(mint),
            token_program,
            associated_bonding_curve: token_program.map(|tp| wire::ata(&bonding_curve, &tp, mint)),
            creator: *creator,
            creator_vault: wire::creator_vault(creator),
        }
    }

    /// The same coin under a moved creator (`MigrateBondingCurveCreator`, a trade that reports
    /// another creator): only the vault is re-derived, and only when the creator differs.
    pub fn with_creator(&self, creator: &Pubkey) -> CoinAddrs {
        if *creator == self.creator {
            return *self;
        }
        CoinAddrs { creator: *creator, creator_vault: wire::creator_vault(creator), ..*self }
    }

    /// The same coin once its token program is known: fills the curve token account when it was
    /// underived, re-derives it when the program differs from what was stored.
    pub fn with_token_program(&self, token_program: Pubkey) -> CoinAddrs {
        if self.token_program == Some(token_program) {
            return *self;
        }
        CoinAddrs {
            token_program: Some(token_program),
            associated_bonding_curve: Some(wire::ata(&self.bonding_curve, &token_program, &self.mint)),
            ..*self
        }
    }

    /// True when the set is what a build for `(creator, token_program)` needs — the builder's
    /// own consistency assert (`templates/buy.rs`), so a stale cache entry can never sign a
    /// BUY against the wrong vault or curve token account.
    pub fn matches(&self, mint: &Pubkey, creator: &Pubkey, token_program: &Pubkey) -> bool {
        self.mint == *mint && self.creator == *creator && self.token_program == Some(*token_program) && self.associated_bonding_curve.is_some()
    }
}

/// Our own per-run addresses, derived once in `Runtime::new` (the hot key never changes
/// inside a run).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotAddrs {
    pub hot: Pubkey,
    /// `PDA(PUMP, ["user_volume_accumulator", hot])` — OURS, index 13 of the buy list
    pub user_volume_accumulator: Pubkey,
}

impl HotAddrs {
    pub fn derive(hot: &Pubkey) -> HotAddrs {
        HotAddrs { hot: *hot, user_volume_accumulator: wire::user_volume_accumulator(hot) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    /// The cached set equals the wire derivations the builder used to run per copy, for both
    /// token programs; a coin without a known token program has no curve token account.
    #[test]
    fn coin_addrs_equal_the_wire_derivations() {
        let (mint, creator) = (pk(1), pk(2));
        for tp in [wire::TOKEN, wire::TOKEN22] {
            let a = CoinAddrs::derive(&mint, Some(tp), &creator);
            assert_eq!(a.bonding_curve, wire::bonding_curve(&mint));
            assert_eq!(a.bonding_curve_v2, wire::bonding_curve_v2(&mint));
            assert_eq!(a.associated_bonding_curve, Some(wire::ata(&wire::bonding_curve(&mint), &tp, &mint)));
            assert_eq!(a.creator_vault, wire::creator_vault(&creator));
            assert!(a.matches(&mint, &creator, &tp));
            assert!(!a.matches(&mint, &pk(3), &tp), "another creator does not match");
        }
        let unknown = CoinAddrs::derive(&mint, None, &creator);
        assert_eq!(unknown.associated_bonding_curve, None);
        assert!(!unknown.matches(&mint, &creator, &wire::TOKEN));
        // learning the program later fills exactly the missing address
        let learnt = unknown.with_token_program(wire::TOKEN22);
        assert_eq!(learnt.associated_bonding_curve, Some(wire::ata(&wire::bonding_curve(&mint), &wire::TOKEN22, &mint)));
        assert_eq!(learnt.creator_vault, unknown.creator_vault);
    }

    /// A moved creator re-derives the vault and nothing else; the same creator is a no-op with
    /// no derivation at all.
    #[test]
    fn a_moved_creator_recomputes_only_the_vault() {
        let a = CoinAddrs::derive(&pk(1), Some(wire::TOKEN), &pk(2));
        let before = wire::pda_derivations();
        let same = a.with_creator(&pk(2));
        assert_eq!(same, a);
        assert_eq!(wire::pda_derivations(), before, "an unchanged creator derives nothing");
        let moved = a.with_creator(&pk(9));
        assert_eq!(wire::pda_derivations(), before + 1, "exactly one loop: the vault");
        assert_eq!(moved.creator, pk(9));
        assert_eq!(moved.creator_vault, wire::creator_vault(&pk(9)));
        assert_eq!(moved.bonding_curve, a.bonding_curve);
        assert_eq!(moved.associated_bonding_curve, a.associated_bonding_curve);
    }
}
