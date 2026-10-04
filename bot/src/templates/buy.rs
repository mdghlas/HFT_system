//! The BUY template (bot/SPEC.md §6.1; `program/SPEC_CORE.md` §7.1; bytes measured in
//! `bot/facts/templates.md` §3.1) — one per intent, one nonce per intent, one copy per relay.
//!
//! ```text
//! ix0 System.AdvanceNonceAccount [nonce (w), SysvarRecentB1ockHashes (r), hot (s)]   04000000
//! ix1 ComputeBudget.SetComputeUnitLimit                                             02 ‖ u32   (legacy only)
//! ix2 ComputeBudget.SetComputeUnitPrice                                             03 ‖ u64   (legacy only)
//! ix3 OUR.guard  [] or [mint (r), tracked_wallet (r), tracked_token_account (r)]     01 ‖ deadline ‖ tracked_min
//! ix4 System.CreateAccountWithSeed [hot (s,w), seeded (w)]                          03000000 ‖ … (104 B)
//! ix5 <token_program>.InitializeAccount3 [seeded (w), mint (r)]                     12 ‖ hot[32]
//! ix6 PUMP.buy_exact_sol_in  18 accounts                                            38fc74089edfcd5f ‖ sol_in ‖ min_tokens_out
//! ix7 System.Transfer (tip) [hot (s,w), tip (w)]                                    02000000 ‖ u64
//! ```

use std::collections::BTreeSet;

use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_pubkey::Pubkey;
use solana_signer::Signer;

use super::{
    advance_nonce_ix, check_deadline, cu_limit_ix, cu_price_ix, finish, tip_ix, token_program_of, Budget, Built,
    Refusal, Role, Signing, Template, TemplateError, Tip, V1Config,
};
use crate::coin_addrs::CoinAddrs;
use crate::types::{EnvelopeKind, Lifetime};
use crate::wire::{
    self,
    layout::{BondingCurve, Global},
    BUY_EXACT_SOL_IN_DISC, OP_GUARD, PFEE, PUMP, PUMP_EVENT_AUTHORITY, PUMP_FEE_CONFIG, PUMP_GLOBAL,
    PUMP_GLOBAL_VOLUME_ACCUMULATOR, SYSTEM,
};

/// What the builder needs to know about the coin (SPEC §6.1): from the cached `BondingCurve`
/// on lane W, from `LaunchArgs` + `Global` on lane C (no curve exists yet).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurveCtx {
    pub mint: Pubkey,
    /// the mint account's owner: `TOKEN22` or `TOKEN` — it decides `space` / `owner` / index 8
    pub mint_owner: Pubkey,
    /// `BondingCurve` bytes 49..81, or `LaunchArgs.creator` on a lane-C build
    pub creator: Pubkey,
    /// `BondingCurve` @81 — refused (needs the reserved fee recipients)
    pub is_mayhem: bool,
    /// `BondingCurve` @82 — 17-account sell with our UVA at 14.  Only a ctx read from the real
    /// curve (`from_curve`) may decide a SELL's account list: see `from_launch`.
    pub is_cashback: bool,
    /// the cap on any fill; lane C: `initial_real_token_reserves − dev_buy_tokens`
    pub real_token_reserves: u64,
    /// `BondingCurve` @48
    pub complete: bool,
    /// true iff this ctx was seeded at a launch (`for_launch`) and not read from the curve.
    /// A launch-seeded ctx builds the BUY only: `build_sell` refuses it
    /// (`Refusal::SellOnLaunchCtx`), so a lane-C SELL is always built from the real
    /// `BondingCurve` (by s+5 it exists — `program/SPEC.md:617`).
    pub from_launch: bool,
}

impl CurveCtx {
    /// Lane W: from the decoded curve and the mint account's owner.
    pub fn from_curve(mint: Pubkey, mint_owner: Pubkey, curve: &BondingCurve) -> Self {
        Self {
            mint,
            mint_owner,
            creator: curve.creator,
            is_mayhem: curve.is_mayhem_mode,
            is_cashback: curve.is_cashback_coin,
            real_token_reserves: curve.real_token_reserves,
            complete: curve.complete,
            from_launch: false,
        }
    }

    /// Lane C: the curve does not exist yet — seeded from the launch and `Global` (SPEC §5:
    /// `vs`/`vt`/`real_token` from `Global`, `creator`/`token_program` from `LaunchArgs`,
    /// `mayhem = is_mayhem`).  The BUY's 18-account list does not depend on `is_cashback`.
    ///
    /// `is_cashback` is seeded `false` per `program/SPEC.md:601` (`is_cashback_coin | false |
    /// false` for `create` and `create_v2`, the argument is "deprecated and must be false",
    /// E §E16) — [design] NOT from `Global.is_cashback_enabled` (live value 1): how pump
    /// initialises `BondingCurve` @82 at create is not established in this tree (the two
    /// open-curve fixtures carry @82 = 0, the `curve_cashback_EuorDTUi…` fixture 1; [open] pin
    /// it with the T-C1 fresh-curve fixture).  Whatever the answer, a SELL never trusts this
    /// value: `from_launch = true` makes `build_sell` refuse the ctx.
    /// `args` is the launch's decoded arguments: the creator comes from
    /// `LaunchArgs::curve_creator(mint)`, never from `args.creator` verbatim — on a holder-reward
    /// coin the curve stores `PDA(PUMP, ["holder-rewards", mint])` and `creator_vault` follows it
    /// (`program/SPEC.md:598`, Q-C2 `:1296`; DECISIONS 52; T-B9h).
    pub fn for_launch(mint: Pubkey, args: &crate::detector::LaunchArgs, global: &Global, dev_buy_tokens: u64) -> Self {
        Self {
            mint,
            mint_owner: args.token_program,
            creator: args.curve_creator(&mint),
            is_mayhem: args.is_mayhem,
            is_cashback: false,
            real_token_reserves: global.initial_real_token_reserves.saturating_sub(dev_buy_tokens),
            complete: false,
            from_launch: true,
        }
    }

    pub fn token_program(&self) -> Result<Pubkey, Refusal> {
        token_program_of(&self.mint_owner)
    }
}

/// The fee and buyback recipients of one intent (SPEC §6.1): never copied from the trigger's
/// instruction; from the cached `Global`, rotated by `intent_id % 8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipients {
    pub fee_recipient: Pubkey,
    pub buyback_fee_recipient: Pubkey,
}

impl Recipients {
    /// `fee_recipients[intent_id % 8]` (index 0 = `fee_recipient` @41) and
    /// `buyback_fee_recipients[intent_id % 8]` @741 [design: spread].
    pub fn rotate(global: &Global, intent_id: u64) -> Self {
        let i = (intent_id % 8) as usize;
        Self { fee_recipient: global.fee_recipients[i], buyback_fee_recipient: global.buyback_fee_recipients[i] }
    }

    /// The builder assert: both must be in `Global`'s lists (SPEC §6.3).
    pub fn check(&self, global: &Global) -> Result<(), Refusal> {
        if !global.fee_recipients.contains(&self.fee_recipient) {
            return Err(Refusal::FeeRecipientNotInGlobal);
        }
        if !global.buyback_fee_recipients.contains(&self.buyback_fee_recipient) {
            return Err(Refusal::BuybackNotInGlobal);
        }
        Ok(())
    }
}

/// The guard's accounts when `tracked_min > 0` (`SPEC_CORE.md` §3): the tracked wallet and its
/// own token account (`Trigger.lead_token_account`, else the derived ATA — the caller decides).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackedAccounts {
    pub wallet: Pubkey,
    pub token_account: Pubkey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuardArgs {
    /// 0 skips the hold check on chain (G4) — then NO accounts are passed
    pub tracked_min: u64,
    pub tracked: Option<TrackedAccounts>,
}

/// Every input of one BUY build.  Money-shaped fields come from the engine / config / pricing.
pub struct BuyParams<'a> {
    pub sig: Signing<'a>,
    pub envelope: EnvelopeKind,
    /// must be `Lifetime::Nonce`: a BUY on a blockhash is refused (SPEC §6.3)
    pub lifetime: Lifetime,
    /// 12 ASCII characters, never reused (checked against `seeds_used`)
    pub seed: [u8; 12],
    pub seeds_used: &'a BTreeSet<[u8; 12]>,
    pub bot_slot: u64,
    pub deadline_slot: u64,
    pub guard: GuardArgs,
    pub curve: &'a CurveCtx,
    pub global: &'a Global,
    pub recipients: Recipients,
    /// the fee-inclusive SOL in (`size_lamports`)
    pub sol_in: u64,
    /// `price_buy`'s quote and floor
    pub t_quote: u64,
    pub min_tokens_out: u64,
    /// the LIVE rent-exempt minimum for `seeded_space(token_program)` — never a constant
    pub rent_lamports: u64,
    pub budget: Budget,
    pub tip: Tip,
    pub v1: V1Config,
    /// the coin's derived addresses, from the curve cache (one derivation per coin at first
    /// sight, `coin_addrs.rs`, step 3D) — the builder checks them against `curve` and derives
    /// nothing per copy but the seeded token account
    pub addrs: &'a CoinAddrs,
    /// OUR `user_volume_accumulator`, derived once per run (`HotAddrs`)
    pub uva: Pubkey,
}

/// The built BUY plus the addresses the book keeps.
#[derive(Debug, Clone)]
pub struct BuyBuilt {
    pub built: Built,
    pub seeded: Pubkey,
    pub user_volume_accumulator: Pubkey,
    pub token_program: Pubkey,
}

/// Builds and signs one BUY copy (SPEC §6.1, every assert of §6.3) — `build_buy_many` with the
/// one tip of `p`.
pub fn build_buy(p: &BuyParams<'_>) -> Result<BuyBuilt, TemplateError> {
    let mut v = build_buy_many(p, std::slice::from_ref(&p.tip))?;
    v.pop().ok_or(Refusal::NoInstructions.into())
}

/// One copy's own fees (2026-09-30, step 3A part 3, `burst.rs`): its priority fee — its own
/// `SetComputeUnitPrice` over the shared CU limit — and its tip transfer, `None` = no tip
/// instruction at all (the plain path; his "none" copies).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyFees {
    pub priority_fee_lamports: u64,
    pub tip: Option<Tip>,
}

/// Builds and signs one copy of the SAME intent per tip (step 3D): the asserts run once, the
/// seven shared instructions (ix0–ix6) are built once, and each copy adds its own tip transfer
/// (ix7), compiles and signs.  `p.tip` is not read here — every element of `tips` is a copy, in
/// order, every copy at `p.budget`'s priority.  The bytes of a copy equal what `build_buy` yields
/// with that tip (`copies_of_one_intent_equal_single_builds`).
pub fn build_buy_many(p: &BuyParams<'_>, tips: &[Tip]) -> Result<Vec<BuyBuilt>, TemplateError> {
    let fees: Vec<CopyFees> = tips.iter().map(|t| CopyFees { priority_fee_lamports: p.budget.priority_fee_lamports, tip: Some(*t) }).collect();
    build_buy_copies(p, &fees)
}

/// `build_buy_many` with each copy's OWN fees (the burst): the shared instructions are built
/// once at `p.budget`; a copy whose priority differs gets its own `SetComputeUnitPrice` (same
/// index, same role), a copy with `tip: None` has no tip instruction (the map is the others'
/// without `Role::Tip`).  The CU limit is shared — the engine's one `cu_limit_buy`.  One batch of
/// `BuyCopyBuilder` (below), which the runtime uses in two.
pub fn build_buy_copies(p: &BuyParams<'_>, copies: &[CopyFees]) -> Result<Vec<BuyBuilt>, TemplateError> {
    BuyCopyBuilder::new(p)?.build(p.sig.hot, copies)
}

/// The shared part of one intent's copies (2026-10-02, DECISIONS 88): `new` runs the asserts once
/// and builds the seven shared instructions (ix0–ix6) once; `build` signs any subset of the copies,
/// in order — so the runtime signs and hands off the table's first paths before it signs the rest
/// (`runtime/build.rs`, `landing.burst_first_batch`) instead of every copy waiting ~30 µs for each
/// copy signed before it (35 copies ≈ 1 ms before the first leaves).  The builder borrows nothing
/// of the runtime's state: the signer is passed to `build` and must be the payer `new` compiled
/// for.  The bytes of a copy equal what `build_buy` yields with that tip, whatever the batching
/// (`landing_tests::a_second_batch_of_the_same_intent_is_checked_against_the_first`).
pub struct BuyCopyBuilder {
    executor: Pubkey,
    intent_id: u64,
    provisional: bool,
    shadow: bool,
    envelope: EnvelopeKind,
    lifetime: Lifetime,
    budget: Budget,
    v1: V1Config,
    /// ix0..ix6, shared by every copy; a copy adds its own CU price and tip
    prefix: Vec<(Role, Instruction)>,
    hot: Pubkey,
    seeded: Pubkey,
    uva: Pubkey,
    token_program: Pubkey,
}

impl BuyCopyBuilder {
    /// The asserts (refuse to sign; SPEC §6.3 / templates.md §9), the derived addresses and the
    /// shared instructions — once per intent.
    pub fn new(p: &BuyParams<'_>) -> Result<Self, TemplateError> {
        // --- asserts (refuse to sign; SPEC §6.3 / templates.md §9)
        if p.min_tokens_out == 0 {
            return Err(Refusal::MinTokensOutZero.into());
        }
        if p.sol_in == 0 {
            return Err(Refusal::SolInZero.into());
        }
        if p.rent_lamports == 0 {
            return Err(Refusal::RentZero.into());
        }
        if p.budget.cu_limit == 0 {
            return Err(Refusal::CuLimitZero.into());
        }
        check_deadline(p.bot_slot, p.deadline_slot)?;
        let nonce = match &p.lifetime {
            Lifetime::Nonce(n) => *n,
            Lifetime::Blockhash(_) => return Err(Refusal::BuyOnBlockhash.into()),
        };
        if p.seeds_used.contains(&p.seed) {
            return Err(Refusal::SeedReused.into());
        }
        if p.t_quote >= p.curve.real_token_reserves {
            return Err(Refusal::QuoteExceedsReserves { t_quote: p.t_quote, real_token_reserves: p.curve.real_token_reserves }.into());
        }
        if p.curve.is_mayhem {
            return Err(Refusal::MayhemCoin.into());
        }
        if p.curve.complete {
            return Err(Refusal::CurveComplete.into());
        }
        p.recipients.check(p.global)?;
        let token_program = p.curve.token_program()?;
        let guard_accounts: Vec<AccountMeta> = if p.guard.tracked_min == 0 {
            Vec::new()
        } else {
            let t = p.guard.tracked.ok_or(Refusal::GuardAccountsMissing)?;
            vec![
                AccountMeta::new_readonly(p.curve.mint, false),
                AccountMeta::new_readonly(t.wallet, false),
                AccountMeta::new_readonly(t.token_account, false),
            ]
        };

        // --- derived addresses (templates.md §5): the coin's come CACHED (`CoinAddrs`, one
        // derivation set per coin at first sight) and are checked against the ctx — a stale set
        // refuses rather than signs; only the per-intent seeded account is derived here (one
        // sha256, no curve check).  `wire::pda_derivations()` measures this path at zero loops.
        if !p.addrs.matches(&p.curve.mint, &p.curve.creator, &token_program) {
            return Err(Refusal::CoinAddrsStale.into());
        }
        let hot = p.sig.hot.pubkey();
        let seed_str = std::str::from_utf8(&p.seed).map_err(|_| wire::WireError::BadSeed)?;
        let seeded = wire::seeded(&hot, seed_str, &token_program)?;
        let uva = p.uva;
        let bonding_curve = p.addrs.bonding_curve;
        let associated_bonding_curve = p.addrs.associated_bonding_curve.ok_or(Refusal::CoinAddrsStale)?;
        let creator_vault = p.addrs.creator_vault;
        let bonding_curve_v2 = p.addrs.bonding_curve_v2;
        let space = wire::seeded_space(&token_program);

        // --- instructions (SPEC_CORE §7.1), ix0..ix6 shared by every copy, ix7 (the tip) per copy;
        // the legacy form (v1 drops ix1–ix2)
        let prefix: Vec<(Role, Instruction)> = vec![
            (Role::AdvanceNonce, advance_nonce_ix(&nonce.account, &hot)),
            (Role::CuLimit, cu_limit_ix(p.budget.cu_limit)),
            (Role::CuPrice, cu_price_ix(p.budget.cu_price_micro_lamports())),
            (
                Role::Guard,
                Instruction { program_id: p.sig.executor, accounts: guard_accounts, data: wire::ix_data(OP_GUARD, p.deadline_slot, p.guard.tracked_min) },
            ),
            (
                Role::CreateSeed,
                solana_system_interface::instruction::create_account_with_seed(&hot, &seeded, &hot, seed_str, p.rent_lamports, space, &token_program),
            ),
            (Role::Init3, initialize_account3_ix(token_program, seeded, p.curve.mint, &hot)),
            (
                Role::Buy,
                buy_exact_sol_in_ix(
                    buy_metas(BuyKeys {
                        fee_recipient: p.recipients.fee_recipient,
                        mint: p.curve.mint,
                        bonding_curve,
                        associated_bonding_curve,
                        seeded,
                        hot,
                        token_program,
                        creator_vault,
                        uva,
                        bonding_curve_v2,
                        buyback_fee_recipient: p.recipients.buyback_fee_recipient,
                    }),
                    p.sol_in,
                    p.min_tokens_out,
                ),
            ),
        ];
        Ok(Self {
            executor: p.sig.executor,
            intent_id: p.sig.intent_id,
            provisional: p.sig.provisional,
            shadow: p.sig.shadow,
            envelope: p.envelope,
            lifetime: p.lifetime,
            budget: p.budget,
            v1: p.v1,
            prefix,
            hot,
            seeded,
            uva,
            token_program,
        })
    }

    /// Signs `copies` — any subset of the intent's, in order — with `hot`, each at its own
    /// priority (its own `SetComputeUnitPrice`, same index, same role) and with its tip (`None` =
    /// no tip instruction).  A signer other than the payer the copies were compiled for is refused.
    pub fn build(&self, hot: &Keypair, copies: &[CopyFees]) -> Result<Vec<BuyBuilt>, TemplateError> {
        if hot.pubkey() != self.hot {
            return Err(TemplateError::Sign("the signer is not the payer the copies were compiled for".into()));
        }
        let sig = Signing { hot, executor: self.executor, intent_id: self.intent_id, provisional: self.provisional, shadow: self.shadow };
        let mut out = Vec::with_capacity(copies.len());
        for c in copies {
            let mut ixs = self.prefix.clone();
            let budget = Budget { cu_limit: self.budget.cu_limit, priority_fee_lamports: c.priority_fee_lamports };
            if c.priority_fee_lamports != self.budget.priority_fee_lamports {
                if let Some(slot) = ixs.iter_mut().find(|(r, _)| *r == Role::CuPrice) {
                    slot.1 = cu_price_ix(budget.cu_price_micro_lamports());
                }
            }
            if let Some(tip) = c.tip.as_ref() {
                ixs.push((Role::Tip, tip_ix(&self.hot, tip)));
            }
            let built = finish(&sig, Template::Buy, self.envelope, &self.lifetime, Some(budget), Some(self.v1), ixs)?;
            out.push(BuyBuilt { built, seeded: self.seeded, user_volume_accumulator: self.uva, token_program: self.token_program });
        }
        Ok(out)
    }
}

/// `InitializeAccount3`: `12 ‖ owner[32]`, accounts `[account (w), mint (r)]` (`e2e.rs:327-345`).
pub(crate) fn initialize_account3_ix(token_program: Pubkey, account: Pubkey, mint: Pubkey, owner: &Pubkey) -> Instruction {
    let mut data = Vec::with_capacity(33);
    data.push(0x12);
    data.extend_from_slice(owner.as_ref());
    Instruction {
        program_id: token_program,
        accounts: vec![AccountMeta::new(account, false), AccountMeta::new_readonly(mint, false)],
        data,
    }
}

/// The keys of the live 18-account `buy_exact_sol_in` list (`templates.md:81-103`).
pub(crate) struct BuyKeys {
    pub fee_recipient: Pubkey,
    pub mint: Pubkey,
    pub bonding_curve: Pubkey,
    pub associated_bonding_curve: Pubkey,
    pub seeded: Pubkey,
    pub hot: Pubkey,
    pub token_program: Pubkey,
    pub creator_vault: Pubkey,
    pub uva: Pubkey,
    pub bonding_curve_v2: Pubkey,
    pub buyback_fee_recipient: Pubkey,
}

/// The LIVE 18-account `buy_exact_sol_in` list with ours substituted at 5 (`associated_user`
/// = `seeded`), 6 (`user` = `hot`) and 13 (`user_volume_accumulator` = ours) — ported from
/// `e2e.rs:388-417`; flags confirmed on his landed buy (`templates.md:81`).
pub(crate) fn buy_metas(k: BuyKeys) -> Vec<AccountMeta> {
    vec![
        AccountMeta::new_readonly(PUMP_GLOBAL, false),               // 0  global
        AccountMeta::new(k.fee_recipient, false),                     // 1  fee_recipient (w)
        AccountMeta::new_readonly(k.mint, false),                     // 2  mint
        AccountMeta::new(k.bonding_curve, false),                     // 3  bonding_curve (w)
        AccountMeta::new(k.associated_bonding_curve, false),          // 4  associated_bonding_curve (w)
        AccountMeta::new(k.seeded, false),                            // 5  associated_user = seeded (w) OURS
        AccountMeta::new(k.hot, true),                                // 6  user = hot (w, s) OURS
        AccountMeta::new_readonly(SYSTEM, false),                     // 7  system_program
        AccountMeta::new_readonly(k.token_program, false),            // 8  token_program = the mint's owner
        AccountMeta::new(k.creator_vault, false),                     // 9  creator_vault (w)
        AccountMeta::new_readonly(PUMP_EVENT_AUTHORITY, false),       // 10 event_authority
        AccountMeta::new_readonly(PUMP, false),                       // 11 program
        AccountMeta::new_readonly(PUMP_GLOBAL_VOLUME_ACCUMULATOR, false), // 12 global_volume_accumulator
        AccountMeta::new(k.uva, false),                               // 13 user_volume_accumulator (w) OURS
        AccountMeta::new_readonly(PUMP_FEE_CONFIG, false),            // 14 fee_config
        AccountMeta::new_readonly(PFEE, false),                       // 15 fee_program
        AccountMeta::new_readonly(k.bonding_curve_v2, false),         // 16 bonding_curve_v2 (passed even when absent)
        AccountMeta::new(k.buyback_fee_recipient, false),             // 17 buyback_fee_recipient (w)
    ]
}

/// `buy_exact_sol_in` = `38fc74089edfcd5f ‖ u64 LE spendable_sol_in ‖ u64 LE min_tokens_out`,
/// 24 bytes, NO `track_volume` byte (`e2e.rs:419-429`; `templates.md:71`).
pub(crate) fn buy_exact_sol_in_ix(metas: Vec<AccountMeta>, spendable_sol_in: u64, min_tokens_out: u64) -> Instruction {
    let mut data = Vec::with_capacity(24);
    data.extend_from_slice(&BUY_EXACT_SOL_IN_DISC);
    data.extend_from_slice(&spendable_sol_in.to_le_bytes());
    data.extend_from_slice(&min_tokens_out.to_le_bytes());
    Instruction { program_id: PUMP, accounts: metas, data }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::test_support::*;
    use crate::wire::{layout::Global, TOKEN22};

    /// A `Global` with the fixture's recipient at index 7 and buyback at index 4 (the vectors').
    fn global() -> Global {
        test_support_global()
    }

    #[test]
    fn launch_ctx_seeds_no_cashback_and_marks_itself() {
        // program/SPEC.md:601: a lane-C coin is seeded non-cashback (16-account sell) — never
        // from Global.is_cashback_enabled (1 here, as live) — and the ctx says it is a seed.
        let g = global();
        assert!(g.is_cashback_enabled);
        let c = CurveCtx::for_launch(curve().mint, &launch_args(curve().creator, Some(false)), &g, 2_000);
        assert!(c.from_launch);
        assert!(!c.is_cashback);
        assert_eq!(c.real_token_reserves, 793_100_000_000_000 - 2_000);
        assert!(!c.complete);
        assert_eq!(c.mint_owner, TOKEN22);
        // the BUY's 18-account list does not read is_cashback: a launch ctx builds the BUY
        let w = world_of(g, c);
        let b = build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap();
        assert_eq!(b.built.tx.message.instructions()[6].accounts.len(), 18);
        // a ctx read from the curve is not a seed
        assert!(!curve().from_launch);
    }

    /// A holder-reward launch prices and builds against the PDA creator, so the BUY carries
    /// `creator_vault = PDA(PUMP, ["creator-vault", PDA(PUMP, ["holder-rewards", mint])])`
    /// (`program/SPEC.md:598`, Q-C2 `:1296`; DECISIONS 52; the program derives nothing and
    /// forwards what we send — T-B9h pins the same pair on the real binary).
    #[test]
    fn holder_reward_launch_ctx_uses_the_pda_creator() {
        let g = global();
        let mint = curve().mint;
        let launcher = curve().creator;
        let hr = crate::wire::holder_rewards(&mint);
        assert_ne!(hr, launcher, "the argument creator is the launcher, never the PDA");

        let plain = CurveCtx::for_launch(mint, &launch_args(launcher, Some(false)), &g, 0);
        assert_eq!(plain.creator, launcher);

        let holder = CurveCtx::for_launch(mint, &launch_args(launcher, Some(true)), &g, 0);
        assert_eq!(holder.creator, hr);

        // and it reaches the wire: index 9 of the 18-account buy list is the creator vault
        for (ctx, want) in [(plain, crate::wire::creator_vault(&launcher)), (holder, crate::wire::creator_vault(&hr))] {
            let w = world_of(g.clone(), ctx);
            let b = build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap();
            let m = &b.built.tx.message;
            let buy_ix = &m.instructions()[6];
            assert_eq!(m.static_account_keys()[buy_ix.accounts[9] as usize], want);
        }
    }

    fn curve() -> CurveCtx {
        curve_ctx_dvl2()
    }

    struct World {
        hot: solana_keypair::Keypair,
        global: Global,
        curve: CurveCtx,
        seeds: BTreeSet<[u8; 12]>,
        addrs: CoinAddrs,
    }

    fn world() -> World {
        world_of(global(), curve())
    }

    fn world_of(global: Global, curve: CurveCtx) -> World {
        World { hot: hot(), global, addrs: CoinAddrs::derive(&curve.mint, Some(curve.mint_owner), &curve.creator), curve, seeds: BTreeSet::new() }
    }

    /// Step 3D: one intent, three tips — every copy of `build_buy_many` is byte-identical to
    /// the single `build_buy` with that tip (the shared prefix changes nothing), the copies
    /// differ only where the tip lives, and no PDA loop runs on the build path (the seeded
    /// account is `create_with_seed`, not a PDA).
    #[test]
    fn copies_of_one_intent_equal_single_builds() {
        let w = world();
        let tips = [tip(1_100_000), tip(2_000_000), Tip { account: Pubkey::new_from_array([0x77; 32]), lamports: 3_000_000 }];
        // the params carry our UVA, derived once per run in the bot (`HotAddrs`): built here
        // before the measured window
        let p = params(&w, EnvelopeKind::Legacy);
        let before = crate::wire::pda_derivations();
        let many = build_buy_many(&p, &tips).unwrap();
        assert_eq!(crate::wire::pda_derivations(), before, "cached addresses: no PDA loop per intent or per copy");
        assert_eq!(many.len(), 3);
        for (i, t) in tips.iter().enumerate() {
            let mut p = params(&w, EnvelopeKind::Legacy);
            p.tip = *t;
            let one = build_buy(&p).unwrap();
            assert_eq!(many[i].built.wire, one.built.wire, "copy {i}: the same bytes as a single build");
            assert_eq!(many[i].built.record.map, one.built.record.map);
            assert_eq!(many[i].seeded, one.seeded);
        }
        assert_ne!(many[0].built.wire, many[1].built.wire, "different tips, different bytes");
        // the seven shared instructions carry the same data in every copy; only ix7 differs
        for (r, d) in &many[0].built.record.data_by_role {
            let other = many[2].built.record.data_by_role.iter().find(|(r2, _)| r2 == r).map(|(_, d2)| d2).unwrap();
            if *r == Role::Tip {
                assert_ne!(d, other);
            } else {
                assert_eq!(d, other, "{r:?}");
            }
        }
        // v1 too
        let v1 = build_buy_many(&params(&w, EnvelopeKind::V1), &tips[..2]).unwrap();
        assert_eq!(v1[1].built.wire, { let mut p = params(&w, EnvelopeKind::V1); p.tip = tips[1]; build_buy(&p).unwrap().built.wire });
    }

    /// A `CoinAddrs` set for another creator, another mint or without the curve token account
    /// is refused before anything is signed.
    #[test]
    fn stale_addrs_are_refused() {
        let w = world();
        let moved = w.addrs.with_creator(&Pubkey::new_from_array([0x55; 32]));
        let mut p = params(&w, EnvelopeKind::Legacy);
        p.addrs = &moved;
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::CoinAddrsStale.into());
        let other_mint = CoinAddrs::derive(&Pubkey::new_from_array([0x56; 32]), Some(w.curve.mint_owner), &w.curve.creator);
        p.addrs = &other_mint;
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::CoinAddrsStale.into());
        let no_program = CoinAddrs::derive(&w.curve.mint, None, &w.curve.creator);
        p.addrs = &no_program;
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::CoinAddrsStale.into());
        p.addrs = &w.addrs;
        assert!(build_buy(&p).is_ok());
    }

    fn params<'a>(w: &'a World, envelope: EnvelopeKind) -> BuyParams<'a> {
        let sig = signing(&w.hot);
        BuyParams {
            addrs: &w.addrs,
            uva: crate::wire::user_volume_accumulator(&w.hot.pubkey()),
            sig,
            envelope,
            lifetime: Lifetime::Nonce(nonce_lease(&sig.hot.pubkey())),
            seed: *b"000000000001",
            seeds_used: &w.seeds,
            bot_slot: 447_836_528,
            deadline_slot: 447_836_536,
            guard: GuardArgs { tracked_min: 0, tracked: None },
            curve: &w.curve,
            global: &w.global,
            recipients: Recipients {
                fee_recipient: w.global.fee_recipients[7],
                buyback_fee_recipient: w.global.buyback_fee_recipients[4],
            },
            sol_in: 500_000_000,
            t_quote: 2_262_561_876_534,
            min_tokens_out: 2_262_561_876_534,
            rent_lamports: 1_574_800,
            budget: Budget { cu_limit: 105_000, priority_fee_lamports: 0 },
            tip: tip(1_100_000),
            v1: V1Config { loaded_accounts_data_size_limit: Some(64 * 1024 * 1024) },
        }
    }

    #[test]
    fn legacy_buy_shape() {
        let w = world();
        let b = build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap();
        let roles: Vec<Role> = b.built.record.map.roles.iter().map(|(r, _)| *r).collect();
        assert_eq!(
            roles,
            vec![Role::AdvanceNonce, Role::CuLimit, Role::CuPrice, Role::Guard, Role::CreateSeed, Role::Init3, Role::Buy, Role::Tip]
        );
        assert_eq!(b.built.record.map.index_of(Role::Buy), Some(6));
        assert_eq!(b.built.wire.len(), 1_097, "templates.md:104: 1,097 B without guard accounts");
        assert_eq!(b.seeded.to_string(), "7XVACuNd7z3KdFHiYtkfqpDhHFQ6b2FHxmMGYPAwQuMQ");
        assert_eq!(b.built.record.data_by_role[3].1, wire::ix_data(OP_GUARD, 447_836_536, 0));
        assert_eq!(b.built.record.data_by_role[6].1.len(), 24);
        assert!(b.built.record.provisional, "the test signing is provisional (shadow)");
    }

    /// The v1 BUY (SENT since step 3B, `landing.envelope`): the two ComputeBudget instructions
    /// are gone, the CU limit, the absolute priority fee and the loaded-data limit sit in the
    /// message config, the wire is 1,072 B (`cu.md:114`) against the legacy 1,097, and a build
    /// without the limit is refused.
    #[test]
    fn v1_sets_loaded_data_limit() {
        let w = world();
        let mut p = params(&w, EnvelopeKind::V1);
        p.budget = Budget { cu_limit: 105_000, priority_fee_lamports: 1_800_000 };
        p.v1 = V1Config { loaded_accounts_data_size_limit: Some(12_943_360) };
        let ok = build_buy(&p).unwrap();
        assert_eq!(ok.built.unsigned[0], 0x81, "the v1 prefix byte");
        let roles: Vec<Role> = ok.built.record.map.roles.iter().map(|(r, _)| *r).collect();
        assert_eq!(roles, vec![Role::AdvanceNonce, Role::Guard, Role::CreateSeed, Role::Init3, Role::Buy, Role::Tip]);
        assert_eq!(ok.built.record.map.index_of(Role::Guard), Some(1));
        let cfg = ok.built.v1_config().expect("a v1 message carries its config");
        assert_eq!((cfg.compute_unit_limit, cfg.priority_fee, cfg.loaded_accounts_data_size_limit), (Some(105_000), Some(1_800_000), Some(12_943_360)));
        // the harness logged 1,072 for its own v1 build (`cu.md:114`); the bot's wincode wire is
        // 1,071 (`crate_deps.md:330-331`, SPEC.md:889 — the sync test on the box settles the byte)
        assert_eq!(ok.built.wire.len(), 1_071, "26 B under the legacy 1,097: two ComputeBudget instructions out, the config in");
        assert_eq!(ok.built.record.bytes_len, 1_071);
        let legacy = build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap();
        assert_eq!(legacy.built.wire.len(), 1_097);
        assert!(legacy.built.v1_config().is_none());
        assert_eq!(ok.seeded, legacy.seeded, "the same seeded account either way");
        p.v1 = V1Config { loaded_accounts_data_size_limit: None };
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::V1LoadedDataLimitUnset.into());
    }

    #[test]
    fn asserts_refuse_min_tokens_out_0() {
        let w = world();
        let mut p = params(&w, EnvelopeKind::Legacy);
        p.min_tokens_out = 0;
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::MinTokensOutZero.into());
    }

    #[test]
    fn asserts_refuse_deadline_65() {
        let w = world();
        let mut p = params(&w, EnvelopeKind::Legacy);
        p.deadline_slot = p.bot_slot + 65;
        assert!(matches!(build_buy(&p).unwrap_err(), TemplateError::Refused(Refusal::DeadlineTooFar { .. })));
        p.deadline_slot = p.bot_slot + 64;
        assert!(build_buy(&p).is_ok());
        p.deadline_slot = p.bot_slot;
        assert!(matches!(build_buy(&p).unwrap_err(), TemplateError::Refused(Refusal::DeadlineNotAhead { .. })));
    }

    #[test]
    fn asserts_refuse_seed_reuse() {
        let mut w = world();
        w.seeds.insert(*b"000000000001");
        assert_eq!(build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap_err(), Refusal::SeedReused.into());
    }

    #[test]
    fn asserts_refuse_buy_on_blockhash() {
        let w = world();
        let mut p = params(&w, EnvelopeKind::Legacy);
        p.lifetime = Lifetime::Blockhash([7; 32]);
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::BuyOnBlockhash.into());
    }

    #[test]
    fn fee_recipient_from_global_never_trigger() {
        // An Axiom trigger's ta[1] is the user (axiom_verified.json:82): a recipient outside
        // Global's list is refused, whatever the trigger carried.
        let w = world();
        let mut p = params(&w, EnvelopeKind::Legacy);
        p.recipients.fee_recipient = Pubkey::new_from_array([0x99; 32]);
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::FeeRecipientNotInGlobal.into());
        let mut p = params(&w, EnvelopeKind::Legacy);
        p.recipients.buyback_fee_recipient = Pubkey::new_from_array([0x99; 32]);
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::BuybackNotInGlobal.into());
        // the rotation picks from Global by intent id
        let r = Recipients::rotate(&w.global, 15);
        assert_eq!(r.fee_recipient, w.global.fee_recipients[7]);
        assert_eq!(r.buyback_fee_recipient, w.global.buyback_fee_recipients[7]);
        // the built BUY carries Global's recipient at index 1 of the buy instruction
        let b = build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap();
        let buy_ix = &b.built.tx.message.instructions()[6];
        let keys = b.built.tx.message.static_account_keys();
        assert_eq!(keys[buy_ix.accounts[1] as usize], w.global.fee_recipients[7]);
        assert_eq!(keys[buy_ix.accounts[17] as usize], w.global.buyback_fee_recipients[4]);
    }

    #[test]
    fn mayhem_complete_reserves_and_guard_accounts() {
        let mut w = world();
        w.curve.is_mayhem = true;
        assert_eq!(build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap_err(), Refusal::MayhemCoin.into());
        let mut w = world();
        w.curve.complete = true;
        assert_eq!(build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap_err(), Refusal::CurveComplete.into());
        let mut w = world();
        w.curve.real_token_reserves = 2_262_561_876_534;
        assert!(matches!(build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap_err(), TemplateError::Refused(Refusal::QuoteExceedsReserves { .. })));
        let mut w = world();
        w.curve.mint_owner = SYSTEM;
        assert_eq!(build_buy(&params(&w, EnvelopeKind::Legacy)).unwrap_err(), Refusal::MintOwnerNotTokenProgram.into());
        let w = world();
        let mut p = params(&w, EnvelopeKind::Legacy);
        p.guard = GuardArgs { tracked_min: 1, tracked: None };
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::GuardAccountsMissing.into());
        p.guard = GuardArgs {
            tracked_min: 1,
            tracked: Some(TrackedAccounts { wallet: Pubkey::new_from_array([0x21; 32]), token_account: Pubkey::new_from_array([0x22; 32]) }),
        };
        let b = build_buy(&p).unwrap();
        assert_eq!(b.built.wire.len(), 1_164, "templates.md:104: 1,164 B with the three guard accounts");
        assert_eq!(b.built.tx.message.instructions()[3].accounts.len(), 3);
        let mut p = params(&w, EnvelopeKind::Legacy);
        p.rent_lamports = 0;
        assert_eq!(build_buy(&p).unwrap_err(), Refusal::RentZero.into());
    }

    /// The per-copy cost of the BUY build on the hot thread (review 2026-10-03, B1): the builder,
    /// the first batch of 7, the second batch of 28, one ed25519 signature, one base58.  Run alone,
    /// in release: `cargo test --release --lib templates::buy::tests::stage_costs_of_the_burst_build
    /// -- --ignored --nocapture`; `#[ignore]` so the suite never runs it.
    #[test]
    #[ignore]
    fn stage_costs_of_the_burst_build() {
        use solana_signer::Signer;
        use std::time::Instant;

        fn pct(v: &mut [f64], q: f64) -> f64 {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[((v.len() as f64 - 1.0) * q).round() as usize]
        }
        fn report(name: &str, mut v: Vec<f64>) {
            let p50 = pct(&mut v, 0.50);
            let p99 = pct(&mut v, 0.99);
            eprintln!("{name:<44} n={:>5}  p50={p50:>9.1} us  p99={p99:>9.1} us", v.len());
        }

        let w = world();
        let p = params(&w, EnvelopeKind::Legacy);
        // 35 copies, each with its own tip account and a priority, like the burst table
        let fees: Vec<CopyFees> = (0..35u8)
            .map(|i| CopyFees {
                priority_fee_lamports: 10_000 + u64::from(i),
                tip: if i == 34 { None } else { Some(Tip { account: Pubkey::new_from_array([0x80 + i; 32]), lamports: 1_100_000 }) },
            })
            .collect();
        const N: usize = 300;
        let (mut t_new, mut t_b1, mut t_b2, mut t_all, mut t_per_copy) = (vec![], vec![], vec![], vec![], vec![]);
        let mut last_unsigned = Vec::new();
        // warm-up (page faults, lazy statics, CPU feature detection)
        for _ in 0..20 {
            let b = BuyCopyBuilder::new(&p).unwrap();
            let _ = b.build(&w.hot, &fees).unwrap();
        }
        for _ in 0..N {
            let t0 = Instant::now();
            let b = BuyCopyBuilder::new(&p).unwrap();
            let t1 = Instant::now();
            let first = b.build(&w.hot, &fees[..7]).unwrap();
            let t2 = Instant::now();
            let second = b.build(&w.hot, &fees[7..]).unwrap();
            let t3 = Instant::now();
            t_new.push((t1 - t0).as_secs_f64() * 1e6);
            t_b1.push((t2 - t1).as_secs_f64() * 1e6);
            t_b2.push((t3 - t2).as_secs_f64() * 1e6);
            t_all.push((t3 - t0).as_secs_f64() * 1e6);
            t_per_copy.push((t3 - t1).as_secs_f64() * 1e6 / 35.0);
            last_unsigned = first[0].built.unsigned.clone();
            std::hint::black_box((first, second));
        }
        // the signature alone, over the same message bytes
        let mut t_sign = vec![];
        for _ in 0..N {
            let t0 = Instant::now();
            let s = w.hot.sign_message(&last_unsigned);
            t_sign.push(t0.elapsed().as_secs_f64() * 1e6);
            std::hint::black_box(s);
        }
        // one base58 signature (runtime/build.rs copy_signature; 35 per BUY on the hot thread)
        let sig = w.hot.sign_message(&last_unsigned);
        let mut t_b58 = vec![];
        for _ in 0..N {
            let t0 = Instant::now();
            let s = bs58::encode(sig.as_ref()).into_string();
            t_b58.push(t0.elapsed().as_secs_f64() * 1e6);
            std::hint::black_box(s);
        }
        eprintln!("message bytes {}", last_unsigned.len());
        report("BuyCopyBuilder::new (once per intent)", t_new);
        report("first batch, 7 copies", t_b1);
        report("second batch, 28 copies", t_b2);
        report("new + all 35 copies", t_all);
        report("per copy (both batches / 35)", t_per_copy);
        report("ed25519 sign alone (1 copy)", t_sign);
        report("bs58 of one signature", t_b58);
    }
}
