//! The MIGRATED SELL template through `0x03 sell_keep_amm` (bot/SPEC.md §6.1;
//! `program/SPEC_CORE.md` §5, §7.3; bytes `bot/facts/templates.md` §3.4).
//!
//! ```text
//! ix0 ComputeBudget.SetComputeUnitLimit                                          02 ‖ u32
//! ix1 ComputeBudget.SetComputeUnitPrice                                          03 ‖ u64
//! ix2 [PAMM.extend_account] [pool (w), hot (s,w), system (r), amm_event_authority (r), PAMM (r)]
//!                                                   ea66c2cb96483ee5   — ONLY if pool.data_len < 300
//! ix3 ATA.CreateIdempotent [hot (s,w), wsol_ata (w), hot (r), WSOL (r), system (r), TOKEN (r)]  01 — ALWAYS
//! ix4 OUR.sell_keep_amm  24 / 26 accounts = PumpSwap's sell list                 03 ‖ keep ‖ min_quote_out
//! ix5 TOKEN.CloseAccount [wsol_ata (w), hot (w), hot (s)]                        09 — unwrap, always
//! ix6 [<base_token_program>.CloseAccount seeded]                                 09 — ONLY when keep == 0
//! ix7 System.Transfer (tip)
//! ```
//! Bot-side assertions before any build (SPEC_CORE §5 "what the bot must do"): the pool is
//! decoded, `base_mint == our coin`, `base_mint != WSOL` (225's twin), `quote_mint == WSOL`
//! (226's twin), the pool is the PumpSwap PDA of its own fields, and — unless the caller says
//! otherwise — the canonical pool of the mint.

use solana_instruction::{AccountMeta, Instruction};
use solana_pubkey::Pubkey;
use solana_signer::Signer;

use super::{
    close_account_ix, cu_limit_ix, cu_price_ix, finish, tip_ix, token_program_of, Budget, Built, Refusal, Role, Signing,
    Template, TemplateError, Tip,
};
use crate::types::{EnvelopeKind, Lifetime};
use crate::wire::{
    self,
    layout::{GlobalConfig, Pool},
    WireError, AMM_EVENT_AUTHORITY, AMM_FEE_CONFIG, AMM_GLOBAL_CONFIG, ATA_PROGRAM, EXTEND_ACCOUNT_DISC, OP_SELL_KEEP_AMM,
    PAMM, PFEE, POOL_ACCOUNT_NEW_SIZE, SYSTEM, TOKEN, WSOL,
};

/// The pool as read at build time: pubkey, decoded state, its length (re-read per build for
/// `extend_account`) and the two reserve accounts' `amount` @64 (for pricing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolCtx {
    pub pubkey: Pubkey,
    pub pool: Pool,
    pub data_len: usize,
    pub base_reserve: u64,
    pub quote_reserve: u64,
}

impl PoolCtx {
    pub fn decode(pubkey: Pubkey, data: &[u8], base_reserve: u64, quote_reserve: u64) -> Result<Self, WireError> {
        Ok(Self { pubkey, pool: Pool::decode(data)?, data_len: data.len(), base_reserve, quote_reserve })
    }

    /// `pool.data_len < POOL_ACCOUNT_NEW_SIZE` → the `extend_account` form (SPEC_CORE §7.3 ix2).
    pub fn needs_extend(&self) -> bool {
        self.data_len < POOL_ACCOUNT_NEW_SIZE
    }

    /// The pool is `canonical_pool(mint)`: index 0, creator = the pump pool authority.
    pub fn is_canonical_for(&self, mint: &Pubkey) -> bool {
        self.pubkey == wire::canonical_pool(mint)
    }
}

/// Whether a non-canonical pool may be built on.
///
/// `CanonicalOnly` is what the live exit loop passes: after graduation the liquidity sits in
/// the canonical pool and nowhere else.  `AllowNonCanonical` exists for one reason [design]:
/// the harness's 245-byte fixture pool (`amm_short_1sWP…`, index 1, no coin creator) is the only
/// pool under 300 B in the tree (step 1a: every canonical pool is already 301 B), so the
/// `extend_account` form can only be proved on it.  Every other assert still applies, and the
/// builder refuses it outside shadow (`Refusal::NonCanonicalPolicyOutsideShadow`), so it can
/// never price a live sell on a shallow side pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolPolicy {
    CanonicalOnly,
    AllowNonCanonical,
}

pub struct AmmSellParams<'a> {
    pub sig: Signing<'a>,
    /// must be `Lifetime::Blockhash`
    pub lifetime: Lifetime,
    /// our coin
    pub mint: Pubkey,
    /// the mint account's owner = `base_token_program`
    pub mint_owner: Pubkey,
    /// the position's seeded account (the coin)
    pub seeded: Pubkey,
    pub pool: &'a PoolCtx,
    /// the AMM `GlobalConfig` — the recipients must be in ITS lists (they differ from pump's)
    pub config: &'a GlobalConfig,
    pub protocol_fee_recipient: Pubkey,
    pub buyback_fee_recipient: Pubkey,
    pub keep: u64,
    /// from `price_amm_sell`, never 0
    pub min_quote_out: u64,
    pub budget: Budget,
    pub tip: Tip,
    pub pool_policy: PoolPolicy,
}

/// Builds and signs one MIGRATED SELL copy.
pub fn build_amm_sell(p: &AmmSellParams<'_>) -> Result<Built, TemplateError> {
    if p.min_quote_out == 0 {
        return Err(Refusal::MinQuoteOutZero.into());
    }
    if p.budget.cu_limit == 0 {
        return Err(Refusal::CuLimitZero.into());
    }
    if let Lifetime::Nonce(_) = p.lifetime {
        return Err(Refusal::SellOnNonce.into());
    }
    let pool = &p.pool.pool;
    // SPEC_CORE §5: an inverted pool (base = WSOL) would sell our SOL; a non-WSOL quote pays in
    // an asset we never priced.  Checked from the DECODED pool, before anything else.
    if pool.base_mint == WSOL {
        return Err(Refusal::InvertedPool.into());
    }
    if pool.base_mint != p.mint {
        return Err(Refusal::PoolBaseMintMismatch.into());
    }
    if pool.quote_mint != WSOL {
        return Err(Refusal::QuoteNotWsol.into());
    }
    if p.pool.pubkey != wire::pool_pda(pool.index, &pool.creator, &pool.base_mint, &pool.quote_mint) {
        return Err(Refusal::PoolNotPumpSwapPda.into());
    }
    if p.pool_policy == PoolPolicy::AllowNonCanonical && !p.sig.shadow {
        // the fixture-only policy never reaches a live key (SPEC_CORE §5: canonical pool only)
        return Err(Refusal::NonCanonicalPolicyOutsideShadow.into());
    }
    if p.pool_policy == PoolPolicy::CanonicalOnly && !p.pool.is_canonical_for(&p.mint) {
        return Err(Refusal::PoolNotCanonical.into());
    }
    if !p.config.protocol_fee_recipients.contains(&p.protocol_fee_recipient) {
        return Err(Refusal::ProtocolRecipientNotInConfig.into());
    }
    if !p.config.buyback_fee_recipients.contains(&p.buyback_fee_recipient) {
        return Err(Refusal::BuybackNotInGlobal.into());
    }
    let base_token_program = token_program_of(&p.mint_owner)?;
    let hot = p.sig.hot.pubkey();
    let wsol_ata = wire::wsol_ata(&hot);

    let mut ixs: Vec<(Role, Instruction)> = Vec::with_capacity(8);
    ixs.push((Role::CuLimit, cu_limit_ix(p.budget.cu_limit)));
    ixs.push((Role::CuPrice, cu_price_ix(p.budget.cu_price_micro_lamports())));
    if p.pool.needs_extend() {
        // PAMM.extend_account: account (w), user (s), system_program, event_authority, program
        // (`e2e.rs:1374-1386`; AMM IDL `extend_account`)
        ixs.push((
            Role::ExtendAccount,
            Instruction {
                program_id: PAMM,
                accounts: vec![
                    AccountMeta::new(p.pool.pubkey, false),
                    AccountMeta::new(hot, true),
                    AccountMeta::new_readonly(SYSTEM, false),
                    AccountMeta::new_readonly(AMM_EVENT_AUTHORITY, false),
                    AccountMeta::new_readonly(PAMM, false),
                ],
                data: EXTEND_ACCOUNT_DISC.to_vec(),
            },
        ));
    }
    ixs.push((Role::CreateAta, ata_create_idempotent_ix(hot, wsol_ata, hot, WSOL, TOKEN)));
    ixs.push((
        Role::SellKeepAmm,
        Instruction {
            program_id: p.sig.executor,
            accounts: amm_metas(AmmKeys {
                pool: p.pool.pubkey,
                hot,
                base_mint: p.mint,
                seeded: p.seeded,
                wsol_ata,
                pool_base: pool.pool_base_token_account,
                pool_quote: pool.pool_quote_token_account,
                protocol_fee_recipient: p.protocol_fee_recipient,
                base_token_program,
                coin_creator: pool.coin_creator,
                cashback: pool.is_cashback_coin,
                buyback_fee_recipient: p.buyback_fee_recipient,
            }),
            data: wire::ix_data(OP_SELL_KEEP_AMM, p.keep, p.min_quote_out),
        },
    ));
    ixs.push((Role::CloseWsol, close_account_ix(TOKEN, wsol_ata, hot, hot)));
    if p.keep == 0 {
        ixs.push((Role::Close, close_account_ix(base_token_program, p.seeded, hot, hot)));
    }
    ixs.push((Role::Tip, tip_ix(&hot, &p.tip)));
    finish(&p.sig, Template::AmmSell, EnvelopeKind::Legacy, &p.lifetime, Some(p.budget), None, ixs)
}

/// `ATA.CreateIdempotent`: enum index `01`, six accounts (`e2e.rs:365-386`;
/// `program/facts/ata_interface_instruction.rs`).
pub(crate) fn ata_create_idempotent_ix(payer: Pubkey, ata: Pubkey, owner: Pubkey, mint: Pubkey, token_program: Pubkey) -> Instruction {
    Instruction {
        program_id: ATA_PROGRAM,
        accounts: vec![
            AccountMeta::new(payer, true),
            AccountMeta::new(ata, false),
            AccountMeta::new_readonly(owner, false),
            AccountMeta::new_readonly(mint, false),
            AccountMeta::new_readonly(SYSTEM, false),
            AccountMeta::new_readonly(token_program, false),
        ],
        data: vec![0x01],
    }
}

pub(crate) struct AmmKeys {
    pub pool: Pubkey,
    pub hot: Pubkey,
    pub base_mint: Pubkey,
    pub seeded: Pubkey,
    pub wsol_ata: Pubkey,
    pub pool_base: Pubkey,
    pub pool_quote: Pubkey,
    pub protocol_fee_recipient: Pubkey,
    pub base_token_program: Pubkey,
    pub coin_creator: Pubkey,
    pub cashback: bool,
    pub buyback_fee_recipient: Pubkey,
}

/// The LIVE PumpSwap `sell` list, verbatim, nothing of ours in front (`lib.rs:442-497`;
/// SPEC_CORE §5): 21 IDL accounts, then `[uva_ata (w), uva (w)]` on a cashback pool, then
/// `pool_v2` (r) iff the pool has a coin creator (measured, step 1a), then `buyback_fee_recipient`
/// (r) and its WSOL ATA (w).  24 accounts for a graduated non-cashback pool, 26 cashback.
pub(crate) fn amm_metas(k: AmmKeys) -> Vec<AccountMeta> {
    let ccva = wire::amm_creator_vault_authority(&k.coin_creator);
    let mut m = vec![
        AccountMeta::new(k.pool, false),                                            // 0  pool (w)
        AccountMeta::new(k.hot, true),                                              // 1  user = hot (w, s)
        AccountMeta::new_readonly(AMM_GLOBAL_CONFIG, false),                        // 2  global_config
        AccountMeta::new_readonly(k.base_mint, false),                              // 3  base_mint = our coin
        AccountMeta::new_readonly(WSOL, false),                                     // 4  quote_mint = WSOL
        AccountMeta::new(k.seeded, false),                                          // 5  user_base_token_account = seeded (w) OURS
        AccountMeta::new(k.wsol_ata, false),                                        // 6  user_quote_token_account = ATA(WSOL, hot) (w)
        AccountMeta::new(k.pool_base, false),                                       // 7  pool_base_token_account (w)
        AccountMeta::new(k.pool_quote, false),                                      // 8  pool_quote_token_account (w)
        AccountMeta::new_readonly(k.protocol_fee_recipient, false),                 // 9  protocol_fee_recipient
        AccountMeta::new(wire::ata(&k.protocol_fee_recipient, &TOKEN, &WSOL), false), // 10 its WSOL ATA (w)
        AccountMeta::new_readonly(k.base_token_program, false),                     // 11 base_token_program
        AccountMeta::new_readonly(TOKEN, false),                                    // 12 quote_token_program
        AccountMeta::new_readonly(SYSTEM, false),                                   // 13 system_program
        AccountMeta::new_readonly(ATA_PROGRAM, false),                              // 14 associated_token_program
        AccountMeta::new_readonly(AMM_EVENT_AUTHORITY, false),                      // 15 event_authority
        AccountMeta::new_readonly(PAMM, false),                                     // 16 program = the CPI target
        AccountMeta::new(wire::ata(&ccva, &TOKEN, &WSOL), false),                   // 17 coin_creator_vault_ata (w)
        AccountMeta::new_readonly(ccva, false),                                     // 18 coin_creator_vault_authority
        AccountMeta::new_readonly(AMM_FEE_CONFIG, false),                           // 19 fee_config
        AccountMeta::new_readonly(PFEE, false),                                     // 20 fee_program
    ];
    if k.cashback {
        let uva = wire::amm_user_volume_accumulator(&k.hot);
        m.push(AccountMeta::new(wire::ata(&uva, &TOKEN, &WSOL), false)); // 21 uva's WSOL ATA (w) OURS
        m.push(AccountMeta::new(uva, false)); // 22 user_volume_accumulator (w) OURS
    }
    if k.coin_creator != SYSTEM {
        m.push(AccountMeta::new_readonly(wire::pool_v2(&k.base_mint), false)); // pool_v2 (r)
    }
    m.push(AccountMeta::new_readonly(k.buyback_fee_recipient, false)); // buyback_fee_recipient (r)
    m.push(AccountMeta::new(wire::ata(&k.buyback_fee_recipient, &TOKEN, &WSOL), false)); // its WSOL ATA (w)
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::test_support::*;
    use crate::wire::{POOL_DISC, TOKEN22};

    fn config(protocol: Pubkey, buyback: Pubkey) -> GlobalConfig {
        let mut p = [Pubkey::new_from_array([0x30; 32]); 8];
        p[0] = protocol;
        let mut b = [Pubkey::new_from_array([0x40; 32]); 8];
        b[3] = buyback;
        GlobalConfig {
            lp_fee_basis_points: 20,
            protocol_fee_basis_points: 5,
            protocol_fee_recipients: p,
            coin_creator_fee_basis_points: 5,
            buyback_fee_recipients: b,
            buyback_basis_points: 5_000,
        }
    }

    /// A pool account in the file's shape (`Pool::decode` offsets) — `len` 301 or 245.
    fn pool_bytes(index: u16, creator: &Pubkey, base: &Pubkey, quote: &Pubkey, coin_creator: &Pubkey, len: usize) -> Vec<u8> {
        let mut d = vec![0u8; len];
        d[0..8].copy_from_slice(&POOL_DISC);
        d[9..11].copy_from_slice(&index.to_le_bytes());
        d[11..43].copy_from_slice(creator.as_ref());
        d[43..75].copy_from_slice(base.as_ref());
        d[75..107].copy_from_slice(quote.as_ref());
        d[139..171].copy_from_slice(&[0x51; 32]);
        d[171..203].copy_from_slice(&[0x52; 32]);
        d[211..243].copy_from_slice(coin_creator.as_ref());
        d
    }

    struct W {
        hot: solana_keypair::Keypair,
        mint: Pubkey,
        pool: PoolCtx,
        config: GlobalConfig,
    }

    fn canonical_world(len: usize) -> W {
        let hot = hot();
        let mint = Pubkey::new_from_array([0x77; 32]);
        let creator = wire::pool_authority(&mint);
        let coin_creator = Pubkey::new_from_array([0x78; 32]);
        let pubkey = wire::canonical_pool(&mint);
        let pool = PoolCtx::decode(pubkey, &pool_bytes(0, &creator, &mint, &WSOL, &coin_creator, len), 1_000, 1_000).unwrap();
        let config = config(Pubkey::new_from_array([0x31; 32]), Pubkey::new_from_array([0x41; 32]));
        W { hot, mint, pool, config }
    }

    fn params<'a>(w: &'a W, policy: PoolPolicy) -> AmmSellParams<'a> {
        let sig = signing(&w.hot);
        AmmSellParams {
            sig,
            lifetime: Lifetime::Blockhash([0xAE; 32]),
            mint: w.mint,
            mint_owner: TOKEN22,
            seeded: wire::seeded(&sig.hot.pubkey(), "000000000001", &TOKEN22).unwrap(),
            pool: &w.pool,
            config: &w.config,
            protocol_fee_recipient: w.config.protocol_fee_recipients[0],
            buyback_fee_recipient: w.config.buyback_fee_recipients[3],
            keep: 0,
            min_quote_out: 1,
            budget: Budget { cu_limit: 127_000, priority_fee_lamports: 0 },
            tip: tip(1_000_000),
            pool_policy: policy,
        }
    }

    #[test]
    fn canonical_pool_shape_24_accounts() {
        let w = canonical_world(301);
        let b = build_amm_sell(&params(&w, PoolPolicy::CanonicalOnly)).unwrap();
        let roles: Vec<Role> = b.record.map.roles.iter().map(|(r, _)| *r).collect();
        assert_eq!(roles, vec![Role::CuLimit, Role::CuPrice, Role::CreateAta, Role::SellKeepAmm, Role::CloseWsol, Role::Close, Role::Tip]);
        assert_eq!(b.tx.message.instructions()[3].accounts.len(), 24);
        assert!(b.wire.len() <= wire::MTU);
        let mut p = params(&w, PoolPolicy::CanonicalOnly);
        p.keep = 5;
        let k = build_amm_sell(&p).unwrap();
        assert!(k.record.map.index_of(Role::Close).is_none(), "keep K: the seeded account stays");
    }

    #[test]
    fn amm_extend_account_when_short() {
        // a 245-byte canonical pool → the extend_account form at index 2, everything after +1
        let w = canonical_world(245);
        assert!(w.pool.needs_extend());
        let b = build_amm_sell(&params(&w, PoolPolicy::CanonicalOnly)).unwrap();
        let roles: Vec<Role> = b.record.map.roles.iter().map(|(r, _)| *r).collect();
        assert_eq!(
            roles,
            vec![Role::CuLimit, Role::CuPrice, Role::ExtendAccount, Role::CreateAta, Role::SellKeepAmm, Role::CloseWsol, Role::Close, Role::Tip]
        );
        assert_eq!(b.record.data_by_role[2].1, EXTEND_ACCOUNT_DISC.to_vec());
        assert_eq!(b.record.map.index_of(Role::SellKeepAmm), Some(4));
    }

    #[test]
    fn amm_refuses_inverted_pool() {
        // base = WSOL, quote = the token (the amm_inverted_14Hf… shape)
        let hot = hot();
        let token = Pubkey::new_from_array([0x2C; 32]);
        let creator = Pubkey::new_from_array([0x2D; 32]);
        let pubkey = wire::pool_pda(0, &creator, &WSOL, &token);
        let pool = PoolCtx::decode(pubkey, &pool_bytes(0, &creator, &WSOL, &token, &SYSTEM, 301), 1, 1).unwrap();
        let config = config(Pubkey::new_from_array([0x31; 32]), Pubkey::new_from_array([0x41; 32]));
        let w = W { hot, mint: WSOL, pool, config };
        assert_eq!(build_amm_sell(&params(&w, PoolPolicy::AllowNonCanonical)).unwrap_err(), Refusal::InvertedPool.into());
    }

    #[test]
    fn amm_refuses_usdc_pool() {
        let hot = hot();
        let mint = Pubkey::new_from_array([0x2E; 32]);
        let creator = Pubkey::new_from_array([0x2F; 32]);
        let pubkey = wire::pool_pda(0, &creator, &mint, &wire::USDC);
        let pool = PoolCtx::decode(pubkey, &pool_bytes(0, &creator, &mint, &wire::USDC, &SYSTEM, 300), 1, 1).unwrap();
        let config = config(Pubkey::new_from_array([0x31; 32]), Pubkey::new_from_array([0x41; 32]));
        let w = W { hot, mint, pool, config };
        assert_eq!(build_amm_sell(&params(&w, PoolPolicy::AllowNonCanonical)).unwrap_err(), Refusal::QuoteNotWsol.into());
    }

    #[test]
    fn amm_refuses_non_canonical_pool_by_default() {
        let hot = hot();
        let mint = Pubkey::new_from_array([0x2E; 32]);
        let creator = Pubkey::new_from_array([0x2F; 32]); // not the pool authority
        let pubkey = wire::pool_pda(1, &creator, &mint, &WSOL);
        let pool = PoolCtx::decode(pubkey, &pool_bytes(1, &creator, &mint, &WSOL, &SYSTEM, 245), 1, 1).unwrap();
        let config = config(Pubkey::new_from_array([0x31; 32]), Pubkey::new_from_array([0x41; 32]));
        let w = W { hot, mint, pool, config };
        assert_eq!(build_amm_sell(&params(&w, PoolPolicy::CanonicalOnly)).unwrap_err(), Refusal::PoolNotCanonical.into());
        // allowed explicitly: builds the 23-account form (no coin creator → no pool_v2) with extend
        let b = build_amm_sell(&params(&w, PoolPolicy::AllowNonCanonical)).unwrap();
        assert_eq!(b.tx.message.instructions()[4].accounts.len(), 23);
        // a pool whose pubkey is not its own PDA is refused under any policy
        let bad = PoolCtx { pubkey: Pubkey::new_from_array([0x11; 32]), ..w.pool };
        let w2 = W { hot: crate::templates::test_support::hot(), mint, pool: bad, config: w.config.clone() };
        assert_eq!(build_amm_sell(&params(&w2, PoolPolicy::AllowNonCanonical)).unwrap_err(), Refusal::PoolNotPumpSwapPda.into());
        // outside shadow the policy itself is refused, before any pool check
        let mut live = params(&w, PoolPolicy::AllowNonCanonical);
        live.sig = Signing { shadow: false, provisional: false, ..live.sig };
        assert_eq!(build_amm_sell(&live).unwrap_err(), Refusal::NonCanonicalPolicyOutsideShadow.into());
    }

    #[test]
    fn amm_refusals_misc() {
        let w = canonical_world(301);
        let mut p = params(&w, PoolPolicy::CanonicalOnly);
        p.min_quote_out = 0;
        assert_eq!(build_amm_sell(&p).unwrap_err(), Refusal::MinQuoteOutZero.into());
        let mut p = params(&w, PoolPolicy::CanonicalOnly);
        p.protocol_fee_recipient = Pubkey::new_from_array([1; 32]);
        assert_eq!(build_amm_sell(&p).unwrap_err(), Refusal::ProtocolRecipientNotInConfig.into());
        let mut p = params(&w, PoolPolicy::CanonicalOnly);
        p.mint = Pubkey::new_from_array([1; 32]);
        assert_eq!(build_amm_sell(&p).unwrap_err(), Refusal::PoolBaseMintMismatch.into());
        let mut p = params(&w, PoolPolicy::CanonicalOnly);
        p.lifetime = Lifetime::Nonce(nonce_lease(&w.hot.pubkey()));
        assert_eq!(build_amm_sell(&p).unwrap_err(), Refusal::SellOnNonce.into());
        // cashback pool → 26 accounts
        let mut bytes = pool_bytes(0, &wire::pool_authority(&w.mint), &w.mint, &WSOL, &Pubkey::new_from_array([0x78; 32]), 301);
        bytes[244] = 1;
        let pool = PoolCtx::decode(w.pool.pubkey, &bytes, 1, 1).unwrap();
        let w2 = W { hot: hot(), mint: w.mint, pool, config: w.config.clone() };
        let b = build_amm_sell(&params(&w2, PoolPolicy::CanonicalOnly)).unwrap();
        assert_eq!(b.tx.message.instructions()[3].accounts.len(), 26);
    }
}
