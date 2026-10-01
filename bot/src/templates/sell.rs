//! The curve SELL (`sell_keep`) and the program-free FALLBACK (`PUMP.sell`) templates
//! (bot/SPEC.md §6.1; `program/SPEC_CORE.md` §7.2; bytes `bot/facts/templates.md` §3.2–3.3).
//!
//! ```text
//! ix0 ComputeBudget.SetComputeUnitLimit                              02 ‖ u32
//! ix1 ComputeBudget.SetComputeUnitPrice                              03 ‖ u64
//! ix2 OUR.sell_keep  16 / 17 accounts = pump's sell list             02 ‖ keep ‖ min_sol_out
//!     (FALLBACK: PUMP.sell, same accounts,                            33e685a4017f83ad ‖ amount ‖ min_sol_output)
//! ix3 <token_program>.CloseAccount [seeded (w), hot (w), hot (s)]    09   — ONLY when keep == 0 (FALLBACK: amount == confirmed balance)
//! ix4 System.Transfer (tip)                                          02000000 ‖ u64
//! ```
//! Blockhash lane, no nonce (SPEC_CORE §7.2 [design]: a sell must expire).

use solana_instruction::{AccountMeta, Instruction};
use solana_pubkey::Pubkey;
use solana_signer::Signer;

use super::{
    close_account_ix, cu_limit_ix, cu_price_ix, finish, tip_ix, Budget, Built, CurveCtx, Recipients, Refusal, Role,
    Signing, Template, TemplateError, Tip, V1Config,
};
use crate::types::{EnvelopeKind, Lifetime};
use crate::wire::{
    self, layout::Global, OP_SELL_KEEP, PFEE, PUMP, PUMP_EVENT_AUTHORITY, PUMP_FEE_CONFIG, PUMP_GLOBAL, SELL_DISC, SYSTEM,
};

/// Which sell instruction sits at index 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SellKind {
    /// `OUR.sell_keep { tokens_to_keep }` — the amount is read on chain; close iff `keep == 0`
    Program { keep: u64 },
    /// the program-free `PUMP.sell { amount }` — `amount` MUST be a confirmed balance (never a
    /// projection: a stale amount is 6023 or unclosable dust); close iff `amount == confirmed`
    Fallback { amount: u64, confirmed_balance: u64 },
}

pub struct SellParams<'a> {
    pub sig: Signing<'a>,
    /// must be `Lifetime::Blockhash`
    pub lifetime: Lifetime,
    pub curve: &'a CurveCtx,
    pub global: &'a Global,
    pub recipients: Recipients,
    /// the position's seeded account (from the intent's seed)
    pub seeded: Pubkey,
    pub kind: SellKind,
    /// NET of fees, from `price_sell`, never 0
    pub min_sol_out: u64,
    pub budget: Budget,
    pub tip: Tip,
    /// step 3B (2026-09-30): `landing.sell_envelope` — legacy (the two ComputeBudget
    /// instructions) or v1 (the budget in the message config; `v1` must then carry the
    /// engine's `loaded_data_limit_sell` for the coin's token program)
    pub envelope: EnvelopeKind,
    pub v1: V1Config,
}

/// Builds and signs one curve SELL / FALLBACK copy.
pub fn build_sell(p: &SellParams<'_>) -> Result<Built, TemplateError> {
    if p.min_sol_out == 0 {
        return Err(Refusal::MinSolOutZero.into());
    }
    if p.budget.cu_limit == 0 {
        return Err(Refusal::CuLimitZero.into());
    }
    if let Lifetime::Nonce(_) = p.lifetime {
        return Err(Refusal::SellOnNonce.into());
    }
    // The 16/17-account choice below reads `is_cashback` (`BondingCurve` @82): only a ctx read
    // from the real curve may decide it — a launch-seeded ctx is refused (`buy.rs` `for_launch`).
    if p.curve.from_launch {
        return Err(Refusal::SellOnLaunchCtx.into());
    }
    p.recipients.check(p.global)?;
    let token_program = p.curve.token_program()?;
    let (data, close, template, role) = match p.kind {
        SellKind::Program { keep } => (wire::ix_data(OP_SELL_KEEP, keep, p.min_sol_out), keep == 0, Template::Sell, Role::SellKeep),
        SellKind::Fallback { amount, confirmed_balance } => {
            if amount == 0 || amount > confirmed_balance {
                return Err(Refusal::FallbackAmountUnconfirmed { amount, confirmed: confirmed_balance }.into());
            }
            let mut d = Vec::with_capacity(24);
            d.extend_from_slice(&SELL_DISC);
            d.extend_from_slice(&amount.to_le_bytes());
            d.extend_from_slice(&p.min_sol_out.to_le_bytes());
            (d, amount == confirmed_balance, Template::Fallback, Role::PumpSell)
        }
    };
    let hot = p.sig.hot.pubkey();
    let metas = sell_metas(SellKeys {
        fee_recipient: p.recipients.fee_recipient,
        mint: p.curve.mint,
        bonding_curve: wire::bonding_curve(&p.curve.mint),
        associated_bonding_curve: wire::ata(&wire::bonding_curve(&p.curve.mint), &token_program, &p.curve.mint),
        seeded: p.seeded,
        hot,
        creator_vault: wire::creator_vault(&p.curve.creator),
        token_program,
        cashback_uva: if p.curve.is_cashback { Some(wire::user_volume_accumulator(&hot)) } else { None },
        bonding_curve_v2: wire::bonding_curve_v2(&p.curve.mint),
        buyback_fee_recipient: p.recipients.buyback_fee_recipient,
    });
    let program_id = match p.kind {
        SellKind::Program { .. } => p.sig.executor,
        SellKind::Fallback { .. } => PUMP,
    };
    // the legacy form; the v1 form drops ix0–ix1 into the message config (`finish`, step 3B)
    let mut ixs: Vec<(Role, Instruction)> = vec![
        (Role::CuLimit, cu_limit_ix(p.budget.cu_limit)),
        (Role::CuPrice, cu_price_ix(p.budget.cu_price_micro_lamports())),
        (role, Instruction { program_id, accounts: metas, data }),
    ];
    if close {
        ixs.push((Role::Close, close_account_ix(token_program, p.seeded, hot, hot)));
    }
    ixs.push((Role::Tip, tip_ix(&hot, &p.tip)));
    finish(&p.sig, template, p.envelope, &p.lifetime, Some(p.budget), Some(p.v1), ixs)
}

pub(crate) struct SellKeys {
    pub fee_recipient: Pubkey,
    pub mint: Pubkey,
    pub bonding_curve: Pubkey,
    pub associated_bonding_curve: Pubkey,
    pub seeded: Pubkey,
    pub hot: Pubkey,
    pub creator_vault: Pubkey,
    pub token_program: Pubkey,
    /// `Some(our UVA)` on a cashback coin → inserted at 14 (17 accounts)
    pub cashback_uva: Option<Pubkey>,
    pub bonding_curve_v2: Pubkey,
    pub buyback_fee_recipient: Pubkey,
}

/// The LIVE 16-account pump `sell` list in pump's order with pump's flags, nothing of ours in
/// front (`program/svm-tests/src/lib.rs:404-440`; SPEC_CORE §4): built from the buy's list with
/// the 8/9 swap (8 `creator_vault`, 9 `token_program`), then `bonding_curve_v2` (r) and
/// `buyback_fee_recipient` (w); a cashback coin inserts OUR `user_volume_accumulator` (w) at 14
/// (`e2e.rs:2091-2097`; SPEC_CORE §4 "17 accounts").
pub(crate) fn sell_metas(k: SellKeys) -> Vec<AccountMeta> {
    let mut m = vec![
        AccountMeta::new_readonly(PUMP_GLOBAL, false),        // 0  global
        AccountMeta::new(k.fee_recipient, false),              // 1  fee_recipient (w)
        AccountMeta::new_readonly(k.mint, false),              // 2  mint
        AccountMeta::new(k.bonding_curve, false),              // 3  bonding_curve (w)
        AccountMeta::new(k.associated_bonding_curve, false),   // 4  associated_bonding_curve (w)
        AccountMeta::new(k.seeded, false),                     // 5  associated_user = seeded (w) OURS
        AccountMeta::new(k.hot, true),                         // 6  user = hot (w, s) OURS
        AccountMeta::new_readonly(SYSTEM, false),              // 7  system_program
        AccountMeta::new(k.creator_vault, false),              // 8  creator_vault (w)   ← the 8/9 swap
        AccountMeta::new_readonly(k.token_program, false),     // 9  token_program = index 5's owner
        AccountMeta::new_readonly(PUMP_EVENT_AUTHORITY, false), // 10 event_authority
        AccountMeta::new_readonly(PUMP, false),                // 11 program = the CPI target
        AccountMeta::new_readonly(PUMP_FEE_CONFIG, false),     // 12 fee_config
        AccountMeta::new_readonly(PFEE, false),                // 13 fee_program
        AccountMeta::new_readonly(k.bonding_curve_v2, false),  // 14 bonding_curve_v2 (r) — remaining 0
        AccountMeta::new(k.buyback_fee_recipient, false),      // 15 buyback_fee_recipient (w) — remaining 1
    ];
    if let Some(uva) = k.cashback_uva {
        m.insert(14, AccountMeta::new(uva, false)); // 14 user_volume_accumulator (w) OURS; bcv2 / buyback → 15 / 16
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::test_support::*;
    use crate::wire::TOKEN22;

    fn global() -> Global {
        let mut fee = [Pubkey::new_from_array([0x10; 32]); 8];
        fee[7] = wire::parse_pubkey("G5UZAVbAf46s7cKWoyKu8kYTip9DGTpbLZ2qa9Aq69dP").unwrap();
        let mut buyback = [Pubkey::new_from_array([0x20; 32]); 8];
        buyback[4] = wire::parse_pubkey("5cjcW9wExnJJiqgLjq7DEG75Pm6JBgE1hNv4B2vHXUW6").unwrap();
        Global {
            fee_recipients: fee,
            initial_virtual_token_reserves: 0,
            initial_virtual_sol_reserves: 0,
            initial_real_token_reserves: 0,
            token_total_supply: 0,
            reserved_fee_recipients: [SYSTEM; 8],
            is_cashback_enabled: true,
            buyback_fee_recipients: buyback,
            buyback_basis_points: 5_000,
        }
    }

    fn curve(cashback: bool) -> CurveCtx {
        CurveCtx { is_cashback: cashback, ..curve_ctx_dvl2() }
    }

    fn params<'a>(hot: &'a solana_keypair::Keypair, curve: &'a CurveCtx, global: &'a Global, kind: SellKind) -> SellParams<'a> {
        let sig = signing(hot);
        SellParams {
            sig,
            lifetime: Lifetime::Blockhash([0xAE; 32]),
            curve,
            global,
            recipients: Recipients { fee_recipient: global.fee_recipients[7], buyback_fee_recipient: global.buyback_fee_recipients[4] },
            seeded: wire::seeded(&sig.hot.pubkey(), "000000000001", &TOKEN22).unwrap(),
            kind,
            min_sol_out: 1_057_600_249,
            budget: Budget { cu_limit: 81_000, priority_fee_lamports: 0 },
            tip: tip(1_000_000),
            envelope: EnvelopeKind::Legacy,
            v1: V1Config { loaded_accounts_data_size_limit: Some(12_943_360) },
        }
    }

    /// Step 3B: the v1 SELL drops the two ComputeBudget instructions into the message config
    /// (`sell_keep` moves from index 2 to 0) and carries the CU limit, the absolute priority fee
    /// and the loaded-data limit there; without the limit it is refused.
    #[test]
    fn v1_sell_drops_the_budget_instructions_and_refuses_without_the_limit() {
        let (hot, c, g) = (hot(), curve(false), global());
        let mut p = params(&hot, &c, &g, SellKind::Program { keep: 0 });
        p.envelope = EnvelopeKind::V1;
        p.budget = Budget { cu_limit: 81_000, priority_fee_lamports: 500_000 };
        let b = build_sell(&p).unwrap();
        assert_eq!(b.unsigned[0], 0x81, "the v1 prefix byte");
        let roles: Vec<Role> = b.record.map.roles.iter().map(|(r, _)| *r).collect();
        assert_eq!(roles, vec![Role::SellKeep, Role::Close, Role::Tip]);
        let cfg = b.v1_config().expect("a v1 message has a config");
        assert_eq!((cfg.compute_unit_limit, cfg.priority_fee, cfg.loaded_accounts_data_size_limit), (Some(81_000), Some(500_000), Some(12_943_360)));
        let legacy = build_sell(&params(&hot, &c, &g, SellKind::Program { keep: 0 })).unwrap();
        assert!(b.wire.len() < legacy.wire.len(), "v1 {} B < legacy {} B", b.wire.len(), legacy.wire.len());
        assert!(legacy.v1_config().is_none());
        p.v1 = V1Config { loaded_accounts_data_size_limit: None };
        assert_eq!(build_sell(&p).unwrap_err(), Refusal::V1LoadedDataLimitUnset.into());
    }

    #[test]
    fn sell_shapes_keep0_and_keepk() {
        let (hot, c, g) = (hot(), curve(false), global());
        let b = build_sell(&params(&hot, &c, &g, SellKind::Program { keep: 0 })).unwrap();
        let roles: Vec<Role> = b.record.map.roles.iter().map(|(r, _)| *r).collect();
        assert_eq!(roles, vec![Role::CuLimit, Role::CuPrice, Role::SellKeep, Role::Close, Role::Tip]);
        assert_eq!(b.wire.len(), 790, "templates.md:128: 790 B keep 0 + close");
        assert_eq!(b.tx.message.instructions()[2].accounts.len(), 16);
        let k = build_sell(&params(&hot, &c, &g, SellKind::Program { keep: 1_000_000 })).unwrap();
        let roles: Vec<Role> = k.record.map.roles.iter().map(|(r, _)| *r).collect();
        assert_eq!(roles, vec![Role::CuLimit, Role::CuPrice, Role::SellKeep, Role::Tip], "keep K: no close");
        assert_eq!(k.record.data_by_role[2].1, wire::ix_data(OP_SELL_KEEP, 1_000_000, 1_057_600_249));
    }

    #[test]
    fn cashback_sell_has_uva_at_14() {
        let (hot, c, g) = (hot(), curve(true), global());
        let b = build_sell(&params(&hot, &c, &g, SellKind::Program { keep: 0 })).unwrap();
        let ix = &b.tx.message.instructions()[2];
        assert_eq!(ix.accounts.len(), 17);
        let keys = b.tx.message.static_account_keys();
        assert_eq!(keys[ix.accounts[14] as usize], wire::user_volume_accumulator(&hot.pubkey()));
        assert_eq!(keys[ix.accounts[15] as usize], wire::bonding_curve_v2(&c.mint));
        assert_eq!(keys[ix.accounts[16] as usize], g.buyback_fee_recipients[4]);
        // ours is writable (SPEC_CORE §4: writable = {1, 3, 4, 5, 6, 8, uva, buyback})
        let uva_index = ix.accounts[14] as usize;
        assert!(b.record.accounts[uva_index].1, "uva is writable");
    }

    #[test]
    fn fallback_amount_must_be_confirmed() {
        let (hot, c, g) = (hot(), curve(false), global());
        let f = build_sell(&params(&hot, &c, &g, SellKind::Fallback { amount: 5_000_000_000_000, confirmed_balance: 5_000_000_000_000 })).unwrap();
        let roles: Vec<Role> = f.record.map.roles.iter().map(|(r, _)| *r).collect();
        assert_eq!(roles, vec![Role::CuLimit, Role::CuPrice, Role::PumpSell, Role::Close, Role::Tip]);
        assert_eq!(f.record.map.template, Template::Fallback);
        assert_eq!(&f.record.data_by_role[2].1[..8], &SELL_DISC);
        assert_eq!(f.wire.len(), 765, "templates.md:138: 765 B computed");
        let partial = build_sell(&params(&hot, &c, &g, SellKind::Fallback { amount: 1, confirmed_balance: 2 })).unwrap();
        assert!(partial.record.map.index_of(Role::Close).is_none(), "partial amount: no close");
        assert!(matches!(
            build_sell(&params(&hot, &c, &g, SellKind::Fallback { amount: 3, confirmed_balance: 2 })).unwrap_err(),
            TemplateError::Refused(Refusal::FallbackAmountUnconfirmed { .. })
        ));
    }

    #[test]
    fn sell_refusals() {
        let (hot, c, g) = (hot(), curve(false), global());
        let mut p = params(&hot, &c, &g, SellKind::Program { keep: 0 });
        p.min_sol_out = 0;
        assert_eq!(build_sell(&p).unwrap_err(), Refusal::MinSolOutZero.into());
        let mut p = params(&hot, &c, &g, SellKind::Program { keep: 0 });
        p.lifetime = Lifetime::Nonce(nonce_lease(&hot.pubkey()));
        assert_eq!(build_sell(&p).unwrap_err(), Refusal::SellOnNonce.into());
        let mut p = params(&hot, &c, &g, SellKind::Program { keep: 0 });
        p.recipients.fee_recipient = Pubkey::new_from_array([3; 32]);
        assert_eq!(build_sell(&p).unwrap_err(), Refusal::FeeRecipientNotInGlobal.into());
    }

    #[test]
    fn sell_refuses_a_launch_seeded_ctx() {
        // Lane C: the ctx the BUY was built from is a seed (`for_launch`), not the curve — its
        // `is_cashback` is a guess (program/SPEC.md:601 says false; the live Global flag is 1),
        // so the sell must come from a `from_curve` ctx read at s+5.
        let (hot, g) = (hot(), global());
        let launch = CurveCtx::for_launch(curve(false).mint, &launch_args(curve(false).creator, Some(false)), &g, 0);
        assert!(launch.from_launch);
        assert!(!launch.is_cashback, "seeded false per program/SPEC.md:601, never from Global.is_cashback_enabled");
        assert_eq!(build_sell(&params(&hot, &launch, &g, SellKind::Program { keep: 0 })).unwrap_err(), Refusal::SellOnLaunchCtx.into());
        assert_eq!(
            build_sell(&params(&hot, &launch, &g, SellKind::Fallback { amount: 1, confirmed_balance: 1 })).unwrap_err(),
            Refusal::SellOnLaunchCtx.into()
        );
        // the same coin read from its curve builds
        let read = CurveCtx { from_launch: false, ..launch };
        assert!(build_sell(&params(&hot, &read, &g, SellKind::Program { keep: 0 })).is_ok());
    }
}
