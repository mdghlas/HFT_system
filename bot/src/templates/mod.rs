//! The six transaction builders of bot/SPEC.md §6.1 (= `program/SPEC_CORE.md` §7), the
//! build-time `IndexMap` / `TemplateRecord` of §2, the builder asserts of §6.3 and the
//! integer pricing of §6.2.
//!
//! Layout: this file holds the shared types, the compile-and-sign step (`finish`), the pricing
//! functions and the two small builders (RECLAIM, SWEEP); `buy`, `sell` (curve SELL and the
//! program-free FALLBACK) and `amm` (MIGRATED SELL) hold the large ones.
//!
//! Every builder REFUSES (returns `TemplateError::Refused`) instead of warning — SPEC §6.3.
//! Nothing here sends; signing uses the key the caller passes (in shadow, the throw-away key of
//! §6.5), and every money-shaped number (sizes, floors, tips, CU limits, allowances) is an INPUT
//! taken from the engine JSON / config by the caller, never a constant of this module.

pub mod amm;
pub mod buy;
pub mod sell;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use solana_hash::Hash;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_message::{legacy::Message as LegacyMessage, v1, VersionedMessage};
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

use crate::types::{EnvelopeKind, Lifetime};
use crate::wire::{self, layout::Fees, quote, WireError, MAX_DEADLINE_HORIZON, MTU};

pub use amm::{build_amm_sell, AmmSellParams, PoolCtx, PoolPolicy};
pub use buy::{build_buy, build_buy_copies, build_buy_many, BuyBuilt, BuyCopyBuilder, BuyParams, CopyFees, CurveCtx, GuardArgs, Recipients, TrackedAccounts};
pub use sell::{build_sell, SellKind, SellParams};

// ------------------------------------------------------------------ §2 types

/// The six templates (SPEC §2).  Serialized with the harness's names (`template_vectors.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Template {
    #[serde(rename = "BUY")]
    Buy,
    #[serde(rename = "SELL")]
    Sell,
    #[serde(rename = "FALLBACK")]
    Fallback,
    #[serde(rename = "AMM_SELL")]
    AmmSell,
    #[serde(rename = "RECLAIM")]
    Reclaim,
    #[serde(rename = "SWEEP")]
    Sweep,
}

/// The instruction roles of SPEC §2 — the names the harness writes in `index_map`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    AdvanceNonce,
    CuLimit,
    CuPrice,
    Guard,
    CreateSeed,
    Init3,
    Buy,
    Tip,
    SellKeep,
    Close,
    ExtendAccount,
    CreateAta,
    SellKeepAmm,
    CloseWsol,
    PumpSell,
    AmmSellDirect,
}

/// Role → instruction index, written at build time; the classifier's key (SPEC §2, §6.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexMap {
    pub template: Template,
    pub envelope: EnvelopeKind,
    pub roles: Vec<(Role, u8)>,
}

impl IndexMap {
    pub fn role_at(&self, index: u8) -> Option<Role> {
        self.roles.iter().find(|(_, i)| *i == index).map(|(r, _)| *r)
    }

    pub fn index_of(&self, role: Role) -> Option<u8> {
        self.roles.iter().find(|(r, _)| *r == role).map(|(_, i)| *i)
    }
}

/// The build-time record of one signed transaction (SPEC §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateRecord {
    pub intent_id: u64,
    pub map: IndexMap,
    /// sha256 of the unsigned message bytes [design: sha2 is already in the tree; blake3 is not]
    pub unsigned_hash: [u8; 32],
    /// the signed wire length (`wincode::serialize(&tx).len()`), ≤ 1,232
    pub bytes_len: u16,
    /// true iff any §5.7 engine key was substituted (a real-SOL BUY asserts `!provisional`)
    pub provisional: bool,
    /// `(pubkey, writable, signer)` in message order
    pub accounts: Vec<(Pubkey, bool, bool)>,
    pub data_by_role: Vec<(Role, Vec<u8>)>,
}

/// A built, signed transaction and its record.
#[derive(Debug, Clone)]
pub struct Built {
    pub tx: VersionedTransaction,
    /// the exact bytes a relay would receive (`wincode::serialize(&tx)`)
    pub wire: Vec<u8>,
    /// `tx.message.serialize()` — what the signature covers (= the harness's `unsigned_message_hex`)
    pub unsigned: Vec<u8>,
    pub record: TemplateRecord,
}

impl Built {
    /// The v1 message's `TransactionConfig` (CU limit, priority fee in lamports, loaded-data
    /// limit) — `None` on a legacy envelope, whose budget sits in its two ComputeBudget
    /// instructions.  Read by the copy check (`landing::check_copy`) and the tests.
    pub fn v1_config(&self) -> Option<&v1::TransactionConfig> {
        match &self.tx.message {
            VersionedMessage::V1(m) => Some(&m.config),
            _ => None,
        }
    }
}

// ------------------------------------------------------------------ shared inputs

/// The compute budget of one transaction (SPEC §6.1).  `priority_fee_lamports` is the engine's
/// absolute value; the legacy lane converts it to micro-lamports per CU, v1 carries it as is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub cu_limit: u32,
    pub priority_fee_lamports: u64,
}

impl Budget {
    /// `ceil(priority_fee_lamports × 1e6 / cu_limit)` micro-lamports per CU (SPEC §6.1);
    /// 0 when the fee is 0.  A zero limit is a caller bug and yields 0 (the builder refuses it).
    pub fn cu_price_micro_lamports(&self) -> u64 {
        if self.cu_limit == 0 {
            return 0;
        }
        (self.priority_fee_lamports as u128 * 1_000_000).div_ceil(self.cu_limit as u128) as u64
    }
}

/// The relay tip: a plain system transfer in the same transaction (SPEC_CORE §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tip {
    pub account: Pubkey,
    pub lamports: u64,
}

/// Who signs, which executor program, and the shadow / provisional flags of SPEC §6.3.
#[derive(Clone, Copy)]
pub struct Signing<'a> {
    pub hot: &'a Keypair,
    /// the executor program id (config `keys.executor_program_id`; the deploy decides the real one)
    pub executor: Pubkey,
    pub intent_id: u64,
    /// true iff any §5.7 key was substituted
    pub provisional: bool,
    /// `mode.shadow` — a provisional build outside shadow is refused
    pub shadow: bool,
}

/// v1 message configuration (SPEC §6.1): the two ComputeBudget instructions are dropped and
/// these three move into the message.  `loaded_accounts_data_size_limit` MUST be set: unset =
/// 0 → `MaxLoadedAccountsDataSizeExceeded` (`cu.md:115`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct V1Config {
    pub loaded_accounts_data_size_limit: Option<u32>,
}

// ------------------------------------------------------------------ errors

/// Why a builder refused to sign (SPEC §6.3 / templates.md §9), one variant per assert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    MinTokensOutZero,
    MinSolOutZero,
    MinQuoteOutZero,
    /// an allowance of 10,000 bps or more
    AllowanceTooWide { bps: u32 },
    DeadlineNotAhead { bot_slot: u64, deadline_slot: u64 },
    DeadlineTooFar { bot_slot: u64, deadline_slot: u64 },
    SeedReused,
    BuyOnBlockhash,
    SellOnNonce,
    ReclaimOnBlockhash,
    QuoteExceedsReserves { t_quote: u64, real_token_reserves: u64 },
    V1LoadedDataLimitUnset,
    MintOwnerNotTokenProgram,
    FeeRecipientNotInGlobal,
    BuybackNotInGlobal,
    MayhemCoin,
    CurveComplete,
    GuardAccountsMissing,
    RentZero,
    SolInZero,
    CuLimitZero,
    /// FALLBACK: the amount is not a confirmed balance (0 or above it)
    FallbackAmountUnconfirmed { amount: u64, confirmed: u64 },
    /// `Pool.base_mint == WSOL` — the on-chain 225 twin
    InvertedPool,
    PoolBaseMintMismatch,
    /// `Pool.quote_mint != WSOL` — the on-chain 226 twin
    QuoteNotWsol,
    /// the pool pubkey is not the PumpSwap PDA of its own decoded fields
    PoolNotPumpSwapPda,
    /// the pool is not `canonical_pool(mint)` and the policy is `CanonicalOnly`
    PoolNotCanonical,
    ProtocolRecipientNotInConfig,
    OverMtu { len: usize },
    ProvisionalOutsideShadow,
    NoInstructions,
    /// a SELL from a launch-seeded `CurveCtx` (`for_launch`): `is_cashback` is a guess there —
    /// the lane-C sell is built from the real `BondingCurve` (`program/SPEC.md:617`)
    SellOnLaunchCtx,
    /// the bot builds legacy and v1 only (SPEC §6.1); a v0 message needs address tables it
    /// never uses, and recording `V0` over a legacy message would falsify the `IndexMap`
    V0NotBuilt,
    /// `PoolPolicy::AllowNonCanonical` outside shadow: live sells only the canonical pool
    /// (SPEC_CORE §5; the policy exists for the harness's short fixture pool alone)
    NonCanonicalPolicyOutsideShadow,
    /// the cached `CoinAddrs` handed to the BUY builder are not the coin's for this creator
    /// and token program (a stale cache entry): refuse rather than sign against the wrong
    /// vault or curve token account (step 3D, `coin_addrs.rs`)
    CoinAddrsStale,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    Refused(Refusal),
    Wire(WireError),
    /// the message compiler refused (too many keys, a signer mismatch …)
    Compile(String),
    Sign(String),
}

impl std::fmt::Display for TemplateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TemplateError::Refused(r) => write!(f, "builder refused: {r:?}"),
            TemplateError::Wire(w) => write!(f, "wire: {w}"),
            TemplateError::Compile(s) => write!(f, "compile: {s}"),
            TemplateError::Sign(s) => write!(f, "sign: {s}"),
        }
    }
}

impl std::error::Error for TemplateError {}

impl From<WireError> for TemplateError {
    fn from(w: WireError) -> Self {
        TemplateError::Wire(w)
    }
}

impl From<Refusal> for TemplateError {
    fn from(r: Refusal) -> Self {
        TemplateError::Refused(r)
    }
}

// ------------------------------------------------------------------ instruction helpers

/// `SetComputeUnitLimit` = `02 ‖ u32 LE` (`e2e.rs:310-312`; `templates.md:37`).
pub(crate) fn cu_limit_ix(n: u32) -> Instruction {
    solana_compute_budget_interface::ComputeBudgetInstruction::set_compute_unit_limit(n)
}

/// `SetComputeUnitPrice` = `03 ‖ u64 LE` micro-lamports per CU (`e2e.rs:314-316`).
pub(crate) fn cu_price_ix(n: u64) -> Instruction {
    solana_compute_budget_interface::ComputeBudgetInstruction::set_compute_unit_price(n)
}

/// `CloseAccount`: `09`, accounts `[account (w), destination (w), authority (s)]`
/// (`e2e.rs:347-363`; SPEC_CORE §7.2 ix3).
pub(crate) fn close_account_ix(token_program: Pubkey, account: Pubkey, destination: Pubkey, authority: Pubkey) -> Instruction {
    Instruction {
        program_id: token_program,
        accounts: vec![
            AccountMeta::new(account, false),
            AccountMeta::new(destination, false),
            AccountMeta::new_readonly(authority, true),
        ],
        data: vec![0x09],
    }
}

/// `System.Transfer` = `02000000 ‖ u64 LE`, `[from (s,w), to (w)]` (`e2e.rs:558-562`).
pub(crate) fn tip_ix(hot: &Pubkey, tip: &Tip) -> Instruction {
    solana_system_interface::instruction::transfer(hot, &tip.account, tip.lamports)
}

/// `AdvanceNonceAccount` `04000000`, `[nonce (w), SysvarRecentB1ockHashes (r), hot (s)]`
/// (`e2e.rs:502-504`; SPEC_CORE §7.1 ix0).
pub(crate) fn advance_nonce_ix(nonce: &Pubkey, authority: &Pubkey) -> Instruction {
    solana_system_interface::instruction::advance_nonce_account(nonce, authority)
}

/// The recent-blockhash field: the durable nonce for the nonce lane, the blockhash otherwise.
pub(crate) fn lifetime_hash(l: &Lifetime) -> Hash {
    match l {
        Lifetime::Nonce(n) => Hash::new_from_array(n.value),
        Lifetime::Blockhash(b) => Hash::new_from_array(*b),
    }
}

// ------------------------------------------------------------------ compile, sign, record

/// Compiles `ixs` (with their roles) into the envelope, signs with `hot`, and writes the
/// record.  For `V1` the `CuLimit` / `CuPrice` instructions are dropped and the budget goes
/// into the message's `TransactionConfig` (every later index shifts by −2, `templates.md:41`).
pub(crate) fn finish(
    sig: &Signing<'_>,
    template: Template,
    envelope: EnvelopeKind,
    lifetime: &Lifetime,
    budget: Option<Budget>,
    v1: Option<V1Config>,
    ixs: Vec<(Role, Instruction)>,
) -> Result<Built, TemplateError> {
    if sig.provisional && !sig.shadow {
        return Err(Refusal::ProvisionalOutsideShadow.into());
    }
    if ixs.is_empty() {
        return Err(Refusal::NoInstructions.into());
    }
    if envelope == EnvelopeKind::V0 {
        return Err(Refusal::V0NotBuilt.into());
    }
    let payer = sig.hot.pubkey();
    let hash = lifetime_hash(lifetime);
    let (roles, instrs): (Vec<Role>, Vec<Instruction>) = match envelope {
        EnvelopeKind::Legacy | EnvelopeKind::V0 => ixs.into_iter().unzip(),
        EnvelopeKind::V1 => ixs.into_iter().filter(|(r, _)| !matches!(r, Role::CuLimit | Role::CuPrice)).unzip(),
    };
    let message = match envelope {
        EnvelopeKind::Legacy | EnvelopeKind::V0 => {
            VersionedMessage::Legacy(LegacyMessage::new_with_blockhash(&instrs, Some(&payer), &hash))
        }
        EnvelopeKind::V1 => {
            let limit = v1.and_then(|c| c.loaded_accounts_data_size_limit).ok_or(Refusal::V1LoadedDataLimitUnset)?;
            let b = budget.ok_or(Refusal::CuLimitZero)?;
            let config = v1::TransactionConfig::empty()
                .with_compute_unit_limit(b.cu_limit)
                .with_priority_fee(b.priority_fee_lamports)
                .with_loaded_accounts_data_size_limit(limit);
            let msg = v1::Message::try_compile_with_config(&payer, &instrs, hash, config)
                .map_err(|e| TemplateError::Compile(format!("{e:?}")))?;
            VersionedMessage::V1(msg)
        }
    };
    let tx = VersionedTransaction::try_new(message, &[sig.hot]).map_err(|e| TemplateError::Sign(format!("{e:?}")))?;
    let unsigned = tx.message.serialize();
    let wire = wincode::serialize(&tx).map_err(|e| TemplateError::Sign(format!("wire: {e:?}")))?;
    if wire.len() > MTU {
        return Err(Refusal::OverMtu { len: wire.len() }.into());
    }
    let record = TemplateRecord {
        intent_id: sig.intent_id,
        map: IndexMap {
            template,
            envelope,
            roles: roles.iter().enumerate().map(|(i, r)| (*r, i as u8)).collect(),
        },
        unsigned_hash: Sha256::digest(&unsigned).into(),
        bytes_len: wire.len() as u16,
        provisional: sig.provisional,
        accounts: message_accounts(&tx),
        data_by_role: roles.iter().zip(instrs.iter()).map(|(r, ix)| (*r, ix.data.clone())).collect(),
    };
    Ok(Built { tx, wire, unsigned, record })
}

/// `(pubkey, writable, signer)` in message order from the header (ported from
/// `e2e.rs:1779-1798` `message_accounts`).
fn message_accounts(tx: &VersionedTransaction) -> Vec<(Pubkey, bool, bool)> {
    let h = tx.message.header();
    let keys = tx.message.static_account_keys();
    let n = keys.len();
    let nrs = h.num_required_signatures as usize;
    let nros = h.num_readonly_signed_accounts as usize;
    let nrou = h.num_readonly_unsigned_accounts as usize;
    keys.iter()
        .enumerate()
        .map(|(i, k)| {
            let signer = i < nrs;
            let writable = if signer { i < nrs.saturating_sub(nros) } else { i < n.saturating_sub(nrou) };
            (*k, writable, signer)
        })
        .collect()
}

/// The shared deadline assert (SPEC §6.3): `bot_slot < deadline_slot ≤ bot_slot + 64`.
pub fn check_deadline(bot_slot: u64, deadline_slot: u64) -> Result<(), Refusal> {
    if deadline_slot <= bot_slot {
        return Err(Refusal::DeadlineNotAhead { bot_slot, deadline_slot });
    }
    if deadline_slot > bot_slot.saturating_add(MAX_DEADLINE_HORIZON) {
        return Err(Refusal::DeadlineTooFar { bot_slot, deadline_slot });
    }
    Ok(())
}

/// The token program of a mint is its owner, and it must be one of the two (SPEC §6.3).
pub fn token_program_of(mint_owner: &Pubkey) -> Result<Pubkey, Refusal> {
    if *mint_owner == wire::TOKEN || *mint_owner == wire::TOKEN22 {
        Ok(*mint_owner)
    } else {
        Err(Refusal::MintOwnerNotTokenProgram)
    }
}

// ------------------------------------------------------------------ §6.2 pricing

/// How the trigger's own buy is projected onto `R0` (SPEC §5 item 6, §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerBuy {
    /// `buy_exact_sol_in(s)`: the IDL forward quote
    ExactSolIn(u64),
    /// legacy `buy(amount, max_sol_cost)` / a bound: the IDL reverse quote from the token amount
    TokensOut(u64),
    /// lane C: `R0` already includes the dev buy (seeded from `Global.initial_*`)
    None,
}

/// The BUY price (SPEC §6.2): `R1`, the quote on it, the floor, and `R2` for the blind sell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuyPricing {
    pub r1: (u128, u128),
    pub t_quote: u64,
    pub min_tokens_out: u64,
    pub net_in: u64,
    pub r2: (u128, u128),
    /// the allowance used (0 when provisional)
    pub buy_slippage_bps: u32,
}

/// `price_buy` with the lead's typical SIDE-WALLET volume projected behind the trigger before the
/// quote and the floor (2026-09-22): `t_quote` and `min_tokens_out` are then what a copy landing
/// behind the trigger AND its side wallets gets — the study's position 1 — so such a fill passes
/// and only a larger crowd reverts.  `side_sol_in = 0` is exactly `price_buy`.  The position-1
/// quote without the side volume is returned beside it (`t_quote_p1`) for the landing report.
pub fn price_buy_with_side(r0: (u128, u128), trigger: TriggerBuy, side_sol_in: u64, spendable: u64, fees: Fees, buy_slippage_bps: Option<u32>) -> Result<(BuyPricing, u64), TemplateError> {
    price_buy_with_reference(r0, trigger, side_sol_in, 0, spendable, fees, buy_slippage_bps)
}

/// `price_buy_with_side` plus the strangers the per-lead guard rule admits ahead of us (step 3E,
/// 2026-09-30, `guard_rule.rs`): after the lead's side wallets, `strangers_sol_in` lamports of
/// other buyers are projected on the reserves too, and the quote and the floor are set behind
/// them — so a fill behind the lead, its side wallets AND that many strangers (the study's
/// position 2 where the rule admits one) passes, and only a larger crowd reverts.
/// `strangers_sol_in = 0` is exactly `price_buy_with_side`; both `0` is exactly `price_buy`
/// (today's tight guard).  The position-1 quote without either is returned beside it.
pub fn price_buy_with_reference(r0: (u128, u128), trigger: TriggerBuy, side_sol_in: u64, strangers_sol_in: u64, spendable: u64, fees: Fees, buy_slippage_bps: Option<u32>) -> Result<(BuyPricing, u64), TemplateError> {
    let p1 = price_buy(r0, trigger, spendable, fees, buy_slippage_bps)?;
    if side_sol_in == 0 && strangers_sol_in == 0 {
        return Ok((p1, p1.t_quote));
    }
    let (p, c) = (fees.protocol_bps as u128, fees.creator_bps as u128);
    // the side wallets buy AFTER the trigger: project their SOL on R1, then the admitted
    // strangers' SOL on that (a zero step leaves the reserves as they are), then price ours
    let r1s = if side_sol_in == 0 { p1.r1 } else { quote::project_exact_sol_in(p1.r1.0, p1.r1.1, side_sol_in as u128, p, c).unwrap_or(p1.r1) };
    let r1s = if strangers_sol_in == 0 { r1s } else { quote::project_exact_sol_in(r1s.0, r1s.1, strangers_sol_in as u128, p, c).unwrap_or(r1s) };
    let q = quote::buy_quote(spendable as u128, r1s.0, r1s.1, p, c).ok_or(Refusal::SolInZero)?;
    let bps = buy_slippage_bps.unwrap_or(0);
    let min_tokens_out = quote::floor_allowance(q.tokens, bps as u128);
    if min_tokens_out == 0 {
        return Err(Refusal::MinTokensOutZero.into());
    }
    Ok((
        BuyPricing { r1: r1s, t_quote: q.tokens as u64, min_tokens_out: min_tokens_out as u64, net_in: q.net_in as u64, r2: (r1s.0 + q.net_in, r1s.1.saturating_sub(q.tokens)), buy_slippage_bps: bps },
        p1.t_quote,
    ))
}

/// Prices a BUY of `spendable` lamports on `r0` with the trigger projected first.
/// `buy_slippage_bps` = `None` → provisional: floor = quote exactly (SPEC §5 step 8).
pub fn price_buy(r0: (u128, u128), trigger: TriggerBuy, spendable: u64, fees: Fees, buy_slippage_bps: Option<u32>) -> Result<BuyPricing, TemplateError> {
    let (p, c) = (fees.protocol_bps as u128, fees.creator_bps as u128);
    let r1 = match trigger {
        TriggerBuy::ExactSolIn(s) => quote::project_exact_sol_in(r0.0, r0.1, s as u128, p, c).ok_or(Refusal::SolInZero)?,
        TriggerBuy::TokensOut(a) => quote::project_token_buy(r0.0, r0.1, a as u128).ok_or(Refusal::QuoteExceedsReserves {
            t_quote: a,
            real_token_reserves: r0.1 as u64,
        })?,
        TriggerBuy::None => r0,
    };
    let q = quote::buy_quote(spendable as u128, r1.0, r1.1, p, c).ok_or(Refusal::SolInZero)?;
    let bps = buy_slippage_bps.unwrap_or(0);
    if bps >= 10_000 {
        return Err(Refusal::AllowanceTooWide { bps }.into());
    }
    let min_tokens_out = quote::floor_allowance(q.tokens, bps as u128);
    if min_tokens_out == 0 {
        return Err(Refusal::MinTokensOutZero.into());
    }
    Ok(BuyPricing {
        r1,
        t_quote: q.tokens as u64,
        min_tokens_out: min_tokens_out as u64,
        net_in: q.net_in as u64,
        r2: (r1.0 + q.net_in, r1.1.saturating_sub(q.tokens)),
        buy_slippage_bps: bps,
    })
}

/// The sell allowance ladder of SPEC §6.2: `a = min(sell_slippage_bps + n6003 × widen, cap)`,
/// all three from the engine (`None` → provisional 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SellAllowance {
    pub sell_slippage_bps: Option<u32>,
    pub widen_bps: u32,
    pub cap_bps: u32,
    pub n6003: u32,
}

impl SellAllowance {
    pub fn bps(&self) -> Result<u32, Refusal> {
        let a = match self.sell_slippage_bps {
            None => 0,
            Some(s) => s.saturating_add(self.n6003.saturating_mul(self.widen_bps)).min(self.cap_bps),
        };
        if a >= 10_000 {
            return Err(Refusal::AllowanceTooWide { bps: a });
        }
        Ok(a)
    }
}

/// A curve SELL's price (SPEC §6.2): gross, net, the floor base pump compares against
/// (net minus the cashback on a cashback coin, step 1a), and `min_sol_out`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SellPricing {
    pub gross: u64,
    pub net: u64,
    pub floor_base: u64,
    pub min_sol_out: u64,
    pub allowance_bps: u32,
}

/// `t` = confirmed tokens else `min_tokens_out`; reserves = last processed else `R2`;
/// fee bps from the last `TradeEvent` (`fee_basis_points`, `creator_fee_basis_points`,
/// `cashback_fee_basis_points`) else the `FeeConfig` tier — never constants.
pub fn price_sell(reserves: (u128, u128), t: u64, fee_bps: u64, creator_bps: u64, cashback_bps: u64, allowance: SellAllowance) -> Result<SellPricing, TemplateError> {
    let gross = quote::curve_sell_gross(reserves.0, reserves.1, t as u128);
    let net = quote::curve_net(gross, fee_bps as u128, creator_bps as u128);
    let floor_base = quote::curve_sell_floor_base(gross, fee_bps as u128, creator_bps as u128, cashback_bps as u128);
    let a = allowance.bps()?;
    let min_sol_out = quote::floor_allowance(floor_base, a as u128);
    if min_sol_out == 0 {
        return Err(Refusal::MinSolOutZero.into());
    }
    Ok(SellPricing { gross: gross as u64, net: net as u64, floor_base: floor_base as u64, min_sol_out: min_sol_out as u64, allowance_bps: a })
}

/// A MIGRATED SELL's price (SPEC §6.2): `quote_out` minus lp / protocol / creator, floored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmmPricing {
    pub quote_out: u64,
    pub net: u64,
    pub min_quote_out: u64,
    pub allowance_bps: u32,
}

/// `tier` = the bps from the pool's last trade event or the re-decoded `FeeConfig` tier at the
/// pool's market cap — never a hard-coded tier (SPEC §6.2).
pub fn price_amm_sell(pool: &PoolCtx, base_in: u64, tier: Fees, allowance: SellAllowance) -> Result<AmmPricing, TemplateError> {
    let vqr = if pool.pool.virtual_quote_reserves < 0 { 0 } else { pool.pool.virtual_quote_reserves as u128 };
    let quote_out = quote::amm_quote_out(pool.quote_reserve as u128, vqr, pool.base_reserve as u128, base_in as u128);
    let net = quote::amm_net(quote_out, tier.lp_bps as u128, tier.protocol_bps as u128, tier.creator_bps as u128);
    let a = allowance.bps()?;
    let min_quote_out = quote::floor_allowance(net, a as u128);
    if min_quote_out == 0 {
        return Err(Refusal::MinQuoteOutZero.into());
    }
    Ok(AmmPricing { quote_out: quote_out as u64, net: net as u64, min_quote_out: min_quote_out as u64, allowance_bps: a })
}

// ------------------------------------------------------------------ RECLAIM and SWEEP (§6.1)

/// RECLAIM = one `AdvanceNonceAccount(nonce, authority = hot)`, fee payer `hot`,
/// `recent_blockhash = N` (the intent's own nonce value), legacy envelope (`templates.md:172-174`).
pub fn build_reclaim(sig: &Signing<'_>, lifetime: &Lifetime) -> Result<Built, TemplateError> {
    let nonce = match lifetime {
        Lifetime::Nonce(n) => n,
        Lifetime::Blockhash(_) => return Err(Refusal::ReclaimOnBlockhash.into()),
    };
    let ixs = vec![(Role::AdvanceNonce, advance_nonce_ix(&nonce.account, &sig.hot.pubkey()))];
    finish(sig, Template::Reclaim, EnvelopeKind::Legacy, lifetime, None, None, ixs)
}

/// SWEEP = `CuLimit · CloseAccount [seeded (w), hot (w), hot (s)] · tip`, blockhash lane, for an
/// empty token account the book did not close (`templates.md:175-176`; SPEC §6.1).
/// `cu_limit` is the config's `landing.cu_limit_sweep` (50,000 in SPEC §6.1), never typed here.
pub fn build_sweep(sig: &Signing<'_>, lifetime: &Lifetime, token_program: Pubkey, seeded: Pubkey, cu_limit: u32, tip: Tip) -> Result<Built, TemplateError> {
    if let Lifetime::Nonce(_) = lifetime {
        return Err(Refusal::SellOnNonce.into());
    }
    if cu_limit == 0 {
        return Err(Refusal::CuLimitZero.into());
    }
    token_program_of(&token_program)?;
    let hot = sig.hot.pubkey();
    let ixs = vec![
        (Role::CuLimit, cu_limit_ix(cu_limit)),
        (Role::Close, close_account_ix(token_program, seeded, hot, hot)),
        (Role::Tip, tip_ix(&hot, &tip)),
    ];
    finish(sig, Template::Sweep, EnvelopeKind::Legacy, lifetime, None, None, ixs)
}

#[cfg(test)]
pub(crate) mod test_support {
    //! Shared fixtures for the builder unit tests (the golden vectors' inputs).
    use super::*;
    use crate::types::NonceLease;
    use crate::wire::layout::Global;

    pub fn hot() -> Keypair {
        Keypair::new_from_array([0xA0; 32])
    }

    /// A decoded `create_v2` (`tier2::create_tail`'s output) with the holder-reward flag the
    /// caller wants to exercise.
    pub fn launch_args(creator: Pubkey, is_holder_reward: Option<bool>) -> crate::detector::LaunchArgs {
        crate::detector::LaunchArgs {
            creator,
            token_program: wire::TOKEN22,
            is_mayhem: false,
            is_holder_reward,
            is_cashback_enabled: Some(false),
            non_sol_quote: false,
            dev_buy_lamports: 0,
            dev_buy_tokens: None,
        }
    }

    pub fn executor() -> Pubkey {
        Pubkey::new_from_array([0xE1; 32])
    }

    pub fn nonce_lease(hot: &Pubkey) -> NonceLease {
        NonceLease { account: wire::nonce_address(hot, 0).unwrap(), value: [0x11; 32], synthetic: true }
    }

    pub fn tip(lamports: u64) -> Tip {
        Tip { account: Pubkey::new_from_array([0x7A; 32]), lamports }
    }

    pub fn signing(hot: &Keypair) -> Signing<'_> {
        Signing { hot, executor: executor(), intent_id: 1, provisional: true, shadow: true }
    }

    /// A pump `Global` with the vectors' recipient at index 7 and buyback at index 4, the live
    /// initial reserves (`spec_evidence.md:230-242`) and `is_cashback_enabled = 1`.
    pub fn test_support_global() -> Global {
        let mut fee = [Pubkey::new_from_array([0x10; 32]); 8];
        fee[7] = wire::parse_pubkey("G5UZAVbAf46s7cKWoyKu8kYTip9DGTpbLZ2qa9Aq69dP").unwrap();
        let mut buyback = [Pubkey::new_from_array([0x20; 32]); 8];
        buyback[4] = wire::parse_pubkey("5cjcW9wExnJJiqgLjq7DEG75Pm6JBgE1hNv4B2vHXUW6").unwrap();
        Global {
            fee_recipients: fee,
            initial_virtual_token_reserves: 1_073_000_000_000_000,
            initial_virtual_sol_reserves: 30_000_000_000,
            initial_real_token_reserves: 793_100_000_000_000,
            token_total_supply: 1_000_000_000_000_000,
            reserved_fee_recipients: [wire::SYSTEM; 8],
            is_cashback_enabled: true,
            buyback_fee_recipients: buyback,
            buyback_basis_points: 5_000,
        }
    }

    /// The `curve_DVL2…` fixture's ctx (Token-2022, non-cashback), as read from the curve.
    pub fn curve_ctx_dvl2() -> CurveCtx {
        CurveCtx {
            mint: wire::parse_pubkey("DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump").unwrap(),
            mint_owner: wire::TOKEN22,
            creator: wire::parse_pubkey("4oEa2ecQXs8fkTNEurzHwMmpgbC9xffh8Fgp1kR4vLrH").unwrap(),
            is_mayhem: false,
            is_cashback: false,
            real_token_reserves: 105_270_099_858_500,
            complete: false,
            from_launch: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::types::NonceLease;

    #[test]
    fn cu_price_is_microlamports_per_cu() {
        assert_eq!(Budget { cu_limit: 105_000, priority_fee_lamports: 0 }.cu_price_micro_lamports(), 0);
        // 3,500 lamports over 105,000 CU = 33,333.33 → ceil 33,334 µlamports/CU
        assert_eq!(Budget { cu_limit: 105_000, priority_fee_lamports: 3_500 }.cu_price_micro_lamports(), 33_334);
        assert_eq!(Budget { cu_limit: 0, priority_fee_lamports: 1 }.cu_price_micro_lamports(), 0);
    }

    #[test]
    fn deadline_window() {
        assert!(check_deadline(100, 100).is_err());
        assert!(check_deadline(100, 101).is_ok());
        assert!(check_deadline(100, 164).is_ok());
        assert_eq!(check_deadline(100, 165), Err(Refusal::DeadlineTooFar { bot_slot: 100, deadline_slot: 165 }));
    }

    #[test]
    fn reclaim_and_sweep_shapes() {
        let hot = hot();
        let sig = signing(&hot);
        let lease = nonce_lease(&sig.hot.pubkey());
        let r = build_reclaim(&sig, &Lifetime::Nonce(lease)).unwrap();
        assert_eq!(r.record.map.roles, vec![(Role::AdvanceNonce, 0)]);
        assert_eq!(r.record.data_by_role[0].1, vec![4, 0, 0, 0]);
        assert_eq!(build_reclaim(&sig, &Lifetime::Blockhash([1; 32])).unwrap_err(), Refusal::ReclaimOnBlockhash.into());

        let seeded = wire::seeded(&sig.hot.pubkey(), "000000000001", &wire::TOKEN22).unwrap();
        let s = build_sweep(&sig, &Lifetime::Blockhash([2; 32]), wire::TOKEN22, seeded, 50_000, tip(1_000_000)).unwrap();
        assert_eq!(s.record.map.roles, vec![(Role::CuLimit, 0), (Role::Close, 1), (Role::Tip, 2)]);
        assert_eq!(s.record.data_by_role[1].1, vec![0x09]);
        assert_eq!(
            build_sweep(&sig, &Lifetime::Nonce(lease), wire::TOKEN22, seeded, 50_000, tip(1)).unwrap_err(),
            Refusal::SellOnNonce.into()
        );
        assert_eq!(
            build_sweep(&sig, &Lifetime::Blockhash([2; 32]), wire::SYSTEM, seeded, 50_000, tip(1)).unwrap_err(),
            Refusal::MintOwnerNotTokenProgram.into()
        );
    }

    #[test]
    fn asserts_refuse_provisional_keys_outside_shadow() {
        let hot = hot();
        let sig = Signing { hot: &hot, executor: executor(), intent_id: 1, provisional: true, shadow: false };
        let lease: NonceLease = nonce_lease(&sig.hot.pubkey());
        assert_eq!(build_reclaim(&sig, &Lifetime::Nonce(lease)).unwrap_err(), Refusal::ProvisionalOutsideShadow.into());
    }

    #[test]
    fn price_buy_with_side_admits_the_side_wallets_and_not_a_larger_crowd() {
        let fees = Fees { lp_bps: 0, protocol_bps: 95, creator_bps: 30 };
        let r0 = (30_000_000_000u128, 1_073_000_000_000_000u128);
        let trig = TriggerBuy::ExactSolIn(1_000_000_000);
        let plain = price_buy(r0, trig, 10_000_000, fees, Some(300)).unwrap();
        let (side, p1) = price_buy_with_side(r0, trig, 2_000_000_000, 10_000_000, fees, Some(300)).unwrap();
        assert_eq!(p1, plain.t_quote, "the position-1 quote is reported unchanged");
        assert!(side.t_quote < plain.t_quote, "2 SOL of side wallets behind the lead lowers what 0.01 SOL buys");
        assert!(side.min_tokens_out < plain.min_tokens_out);
        // what a fill lands behind the lead + 2 SOL of side wallets: exactly the side quote — admitted
        assert!(side.t_quote >= side.min_tokens_out);
        // behind the lead + 4 SOL of strangers: fewer tokens than the floor — reverts
        let (crowd, _) = price_buy_with_side(r0, trig, 4_000_000_000, 10_000_000, fees, Some(300)).unwrap();
        assert!(crowd.t_quote < side.min_tokens_out, "a larger crowd still trips the guard");
        // side volume 0 is price_buy
        let (zero, _) = price_buy_with_side(r0, trig, 0, 10_000_000, fees, Some(300)).unwrap();
        assert_eq!(zero, plain);
    }

    /// Step 3E: no strangers projected is `price_buy_with_side` to the byte, with and without
    /// side volume; nothing projected at all is `price_buy` (today's tight guard).
    #[test]
    fn strangers_zero_is_price_buy_with_side() {
        let fees = Fees { lp_bps: 0, protocol_bps: 95, creator_bps: 30 };
        let r0 = (30_000_000_000u128, 1_073_000_000_000_000u128);
        let trig = TriggerBuy::ExactSolIn(1_000_000_000);
        for side in [0u64, 2_000_000_000] {
            let a = price_buy_with_side(r0, trig, side, 10_000_000, fees, Some(300)).unwrap();
            let b = price_buy_with_reference(r0, trig, side, 0, 10_000_000, fees, Some(300)).unwrap();
            assert_eq!(a, b, "side {side}");
        }
        let plain = price_buy(r0, trig, 10_000_000, fees, Some(300)).unwrap();
        let (tight, p1) = price_buy_with_reference(r0, trig, 0, 0, 10_000_000, fees, Some(300)).unwrap();
        assert_eq!((tight, p1), (plain, plain.t_quote));
        // strangers without side volume: the same projection as side volume of that size (one
        // exact-SOL buy on R1 either way)
        let (as_side, _) = price_buy_with_side(r0, trig, 1_500_000_000, 10_000_000, fees, Some(300)).unwrap();
        let (as_stranger, _) = price_buy_with_reference(r0, trig, 0, 1_500_000_000, 10_000_000, fees, Some(300)).unwrap();
        assert_eq!(as_side, as_stranger);
    }

    /// Step 3E: on a lead where the rule admits one stranger, a fill behind the lead, its side
    /// wallets and one stranger of the projected size clears the floor (today's side-only floor
    /// would reject that very fill), and a fill behind two such strangers still reverts; where
    /// the rule admits none (low, mid, unknown) the floor is today's.
    #[test]
    fn one_stranger_is_admitted_only_where_the_rule_says() {
        use crate::guard_rule::{GuardRule, LeadHints};
        let fees = Fees { lp_bps: 0, protocol_bps: 95, creator_bps: 30 };
        let r0 = (30_000_000_000u128, 1_073_000_000_000_000u128);
        let trig = TriggerBuy::ExactSolIn(1_000_000_000);
        let rule = GuardRule::parse(&crate::guard_rule::tests::shipped_json()).unwrap();
        let (side_only, p1) = price_buy_with_side(r0, trig, 2_000_000_000, 10_000_000, fees, Some(300)).unwrap();
        // high: side 2 SOL from the registry, one stranger at the lead's expected 1.5 SOL inflow
        let high = rule.reference(&LeadHints { side_sol_registry: Some(2_000_000_000), contention_tercile: Some(crate::fee_rule::Tercile::High), contention_share: None, expected_g_sol_lamports: Some(1_500_000_000) });
        assert_eq!((high.side_sol_lamports, high.strangers_sol_lamports, high.strangers_admitted), (2_000_000_000, 1_500_000_000, 1));
        let (with_one, p1b) = price_buy_with_reference(r0, trig, high.side_sol_lamports, high.strangers_sol_lamports, 10_000_000, fees, Some(300)).unwrap();
        assert_eq!(p1b, p1, "the position-1 quote is reported unchanged");
        assert!(with_one.min_tokens_out < side_only.min_tokens_out, "the floor moves behind the stranger");
        // the fill behind lead + side + one 1.5 SOL stranger gets exactly `with_one.t_quote`:
        // admitted by the new floor, rejected by the side-only floor (1.5 SOL on a 33 SOL curve
        // is about 8.5% fewer tokens, more than the 300 bps allowance)
        assert!(with_one.t_quote >= with_one.min_tokens_out);
        assert!(with_one.t_quote < side_only.min_tokens_out, "today's floor rejects the position-2 fill");
        // behind two such strangers: fewer tokens than the widened floor — still reverts
        let (two, _) = price_buy_with_reference(r0, trig, 2_000_000_000, 3_000_000_000, 10_000_000, fees, Some(300)).unwrap();
        assert!(two.t_quote < with_one.min_tokens_out, "a larger crowd still trips the guard");
        // low, mid and unknown: nothing admitted, the floor is the side-only one
        for tercile in [Some(crate::fee_rule::Tercile::Low), Some(crate::fee_rule::Tercile::Mid), None] {
            let r = rule.reference(&LeadHints { side_sol_registry: Some(2_000_000_000), contention_tercile: tercile, contention_share: None, expected_g_sol_lamports: Some(1_500_000_000) });
            assert_eq!((r.strangers_sol_lamports, r.strangers_admitted), (0, 0), "{tercile:?}");
            let (p, _) = price_buy_with_reference(r0, trig, r.side_sol_lamports, r.strangers_sol_lamports, 10_000_000, fees, Some(300)).unwrap();
            assert_eq!(p, side_only, "{tercile:?}");
        }
    }

    #[test]
    fn price_buy_and_sell_use_fixture_numbers() {
        // curve_DVL2… R0 as the vectors use it (already after the trigger: TriggerBuy::None)
        let fees = Fees { lp_bps: 0, protocol_bps: 95, creator_bps: 30 };
        let p = price_buy((83_573_467_413, 385_170_099_858_500), TriggerBuy::None, 500_000_000, fees, None).unwrap();
        assert_eq!(p.t_quote, 2_262_561_876_534);
        assert_eq!(p.min_tokens_out, 2_262_561_876_534, "provisional: floor == quote");
        let p50 = price_buy((83_573_467_413, 385_170_099_858_500), TriggerBuy::None, 500_000_000, fees, Some(50)).unwrap();
        assert_eq!(p50.min_tokens_out, 2_262_561_876_534u128 as u64 * 9_950 / 10_000);
        assert!(price_buy((83_573_467_413, 385_170_099_858_500), TriggerBuy::None, 500_000_000, fees, Some(10_000)).is_err());
        // the sell floor of the keep-0 vector
        let s = price_sell(
            (83_573_467_413, 385_170_099_858_500),
            5_000_000_000_000,
            95,
            30,
            0,
            SellAllowance { sell_slippage_bps: None, widen_bps: 0, cap_bps: 0, n6003: 0 },
        )
        .unwrap();
        assert_eq!(s.min_sol_out, 1_057_600_249);
        // the ladder: 100 + 2 × 50 = 200, capped at 150
        let a = SellAllowance { sell_slippage_bps: Some(100), widen_bps: 50, cap_bps: 150, n6003: 2 };
        assert_eq!(a.bps(), Ok(150));
        assert!(SellAllowance { sell_slippage_bps: Some(9_999), widen_bps: 1, cap_bps: 10_000, n6003: 1 }.bps().is_err());
    }
}
