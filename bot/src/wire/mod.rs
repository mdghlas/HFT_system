//! Wire constants and derivations (bot/SPEC.md §1 `wire.rs`): program ids, discriminators,
//! opcodes, error codes, PDA / ATA / seeded-address derivations.  Account layouts are in
//! `layout`, the integer venue quotes in `quote`.
//!
//! Ported from `program/svm-tests/src/lib.rs` (the harness the golden vectors were built with)
//! and `bot/facts/templates.md` §1, §5.  Every constant names its source.

pub mod events;
pub mod layout;
pub mod quote;

use solana_pubkey::Pubkey;

// ------------------------------------------------------------------ program ids

/// pump.fun bonding-curve program — `program/svm-tests/src/lib.rs:18`, `templates.md:16`.
pub const PUMP: Pubkey = pk("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P");
/// PumpSwap AMM — `lib.rs:19`, `templates.md:17`.
pub const PAMM: Pubkey = pk("pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA");
/// pump fee program — `lib.rs:20`, `templates.md:18`.
pub const PFEE: Pubkey = pk("pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ");
/// SPL Token — `lib.rs:21`.
pub const TOKEN: Pubkey = pk("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
/// Token-2022 — `lib.rs:22`.
pub const TOKEN22: Pubkey = pk("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
/// Associated Token Account program — `lib.rs:23`.
pub const ATA_PROGRAM: Pubkey = pk("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");
/// Wrapped SOL mint — `lib.rs:24`.
pub const WSOL: Pubkey = pk("So11111111111111111111111111111111111111112");
/// System program — `lib.rs:25`.
pub const SYSTEM: Pubkey = pk("11111111111111111111111111111111");
/// ComputeBudget program (legacy-lane `SetComputeUnitLimit` / `SetComputeUnitPrice`, SPEC_CORE §7).
pub const COMPUTE_BUDGET: Pubkey = pk("ComputeBudget111111111111111111111111111111");
/// The RecentBlockhashes sysvar `AdvanceNonceAccount` reads (SPEC_CORE §7.1 ix0).
pub const SYSVAR_RECENT_BLOCKHASHES: Pubkey = pk("SysvarRecentB1ockHashes11111111111111111111");
/// USDC (test input: the non-WSOL quote refusal, `program/fixtures/amm_usdc_Comi…`).
pub const USDC: Pubkey = pk("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v");

/// pump `global` = PDA(PUMP, ["global"]) — `templates.md:25`, `program/facts/pump_wire.md:162`;
/// re-derived by `wire::tests::pump_pdas_match_constants`.
pub const PUMP_GLOBAL: Pubkey = pk("4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf");
/// pump `event_authority` = PDA(PUMP, ["__event_authority"]) — `templates.md:25`.
pub const PUMP_EVENT_AUTHORITY: Pubkey = pk("Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1");
/// pump `global_volume_accumulator` = PDA(PUMP, ["global_volume_accumulator"]) — `templates.md:25`.
pub const PUMP_GLOBAL_VOLUME_ACCUMULATOR: Pubkey = pk("Hq2wp8uJ9jCPsYgNHex8RtqdvMPfVGoYwjvF1ATiwn2Y");
/// pump `mint_authority` = PDA(PUMP, ["mint-authority"]) — `padre_route.md:301-302`.  An
/// account of `create` and `create_v2` and of no trade: the stream filters' "a launch" marker
/// (`config::programs_of` `pump_create`), as `PUMP_GLOBAL_VOLUME_ACCUMULATOR` is their "a buy"
/// marker (`buy` / `buy_exact_sol_in` carry it at 12, `sell` does not, `templates.md:97`).
pub const PUMP_MINT_AUTHORITY: Pubkey = pk("TSLvdd1pWpHVjahSpsvCXUbgwsL3JAcvokwaKt1eokM");
/// pump `fee_config` = PDA(PFEE, ["fee_config", PUMP]) — `templates.md:25,99`.
pub const PUMP_FEE_CONFIG: Pubkey = pk("8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt");
/// AMM `global_config` = PDA(PAMM, ["global_config"]) — `program/SPEC_CORE.md:147`.
pub const AMM_GLOBAL_CONFIG: Pubkey = pk("ADyA8hdefvWN2dbGGWFotbzWxrAvLW83WG6QCVXvJKqw");
/// AMM `event_authority` = PDA(PAMM, ["__event_authority"]) — `SPEC_CORE.md:160`.
pub const AMM_EVENT_AUTHORITY: Pubkey = pk("GS4CU59F31iL7aR2Q8zVS8DRrcRnXX1yjQ66TqNVQnaR");
/// AMM `fee_config` = PDA(PFEE, ["fee_config", PAMM]) — `SPEC_CORE.md:164`.
pub const AMM_FEE_CONFIG: Pubkey = pk("5PHirr8joyTMp9JMm6nW7hNDVyEYdkzDqazxPD7RaTjx");

/// `const`-evaluable base58 → `Pubkey`, ported from `program/svm-tests/src/lib.rs:31-62`.
/// Panics at compile time on a bad string, so every constant above is checked by the build.
pub const fn pk(s: &str) -> Pubkey {
    let bytes = s.as_bytes();
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        let mut v = 255u8;
        let alphabet = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
        let mut j = 0;
        while j < alphabet.len() {
            if alphabet[j] == c {
                v = j as u8;
            }
            j += 1;
        }
        assert!(v != 255, "invalid base58 character");
        let mut carry = v as u32;
        let mut k = 32;
        while k > 0 {
            k -= 1;
            let x = out[k] as u32 * 58 + carry;
            out[k] = (x & 0xff) as u8;
            carry = x >> 8;
        }
        assert!(carry == 0, "base58 string does not fit in 32 bytes");
        i += 1;
    }
    Pubkey::new_from_array(out)
}

// ------------------------------------------------------------------ discriminators

/// Anchor `sell` on both venues: `sha256("global:sell")[..8]` — `SPEC_CORE.md:37,42`; `templates.md:21`.
pub const SELL_DISC: [u8; 8] = [0x33, 0xe6, 0x85, 0xa4, 0x01, 0x7f, 0x83, 0xad];
/// pump `buy_exact_sol_in` — `templates.md:22`; `program/facts/pump_wire.md:40`.
pub const BUY_EXACT_SOL_IN_DISC: [u8; 8] = [0x38, 0xfc, 0x74, 0x08, 0x9e, 0xdf, 0xcd, 0x5f];
/// PumpSwap `extend_account` = `sha256("global:extend_account")[..8]` — `SPEC_CORE.md:237`; `templates.md:23`.
pub const EXTEND_ACCOUNT_DISC: [u8; 8] = [0xea, 0x66, 0xc2, 0xcb, 0x96, 0x48, 0x3e, 0xe5];
/// Anchor event self-CPI tag — `program/svm-tests/src/lib.rs:364`.
pub const EVENT_CPI_TAG: [u8; 8] = [0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d];
/// pump `TradeEvent` — `lib.rs:365`; `CLAUDE.md` §3.3 (`bddb7fd34ee661ee`).
pub const TRADE_EVENT_DISC: [u8; 8] = [0xbd, 0xdb, 0x7f, 0xd3, 0x4e, 0xe6, 0x61, 0xee];
/// pump `CreateEvent` — `CLAUDE.md` §3.3 (`1b72a94ddeeb6376`; `scorer/src/decode.rs`).
pub const CREATE_EVENT_DISC: [u8; 8] = [0x1b, 0x72, 0xa9, 0x4d, 0xde, 0xeb, 0x63, 0x76];
/// pump `CompleteEvent` — `CLAUDE.md` §3.3 (`5f72619cd42e9808`).
pub const COMPLETE_EVENT_DISC: [u8; 8] = [0x5f, 0x72, 0x61, 0x9c, 0xd4, 0x2e, 0x98, 0x08];
/// `BondingCurve` account discriminator — `templates.md:242`.
pub const BONDING_CURVE_DISC: [u8; 8] = [0x17, 0xb7, 0xf8, 0x37, 0x60, 0xd8, 0xac, 0x60];
/// AMM `Pool` account discriminator — `templates.md:247`.
pub const POOL_DISC: [u8; 8] = [0xf1, 0x9a, 0x6d, 0x04, 0x11, 0xb1, 0x6d, 0xbc];
/// pump `FeeConfig` account discriminator — `templates.md:246`.
pub const FEE_CONFIG_DISC: [u8; 8] = [0x8f, 0x34, 0x92, 0xbb, 0xdb, 0x7b, 0x4c, 0x9b];
/// pump `Global` account discriminator — decoded from `program/fixtures/curve_DVL2…json` `global`
/// (`a7e8e8b1c86c727f`) while writing this module.
pub const GLOBAL_DISC: [u8; 8] = [0xa7, 0xe8, 0xe8, 0xb1, 0xc8, 0x6c, 0x72, 0x7f];
/// PumpSwap `GlobalConfig` account discriminator — `program/facts/pump_amm_idl_sdk_1.20.0.json`
/// `accounts[GlobalConfig].discriminator` (`95089ccaa0fcb0d9`), the same first 8 bytes on the
/// `global_config` account of `program/fixtures/amm_hb7Q…json` and `amm_short_1sWP…json`.
pub const AMM_GLOBAL_CONFIG_DISC: [u8; 8] = [0x95, 0x08, 0x9c, 0xca, 0xa0, 0xfc, 0xb0, 0xd9];

// ------------------------------------------------------------------ our program

/// Opcodes of the executor (`program/SPEC_CORE.md` §1; `lib.rs:66-68`).
pub const OP_GUARD: u8 = 0x01;
pub const OP_SELL_KEEP: u8 = 0x02;
pub const OP_SELL_KEEP_AMM: u8 = 0x03;

/// The guard's deadline horizon: `deadline_slot > slot + 64` is `216 DeadlineTooFar`
/// (`SPEC_CORE.md:38,93`); the builder's twin assert is `deadline − bot_slot ≤ 64` (SPEC §6.3).
pub const MAX_DEADLINE_HORIZON: u64 = 64;

/// Solana's wire limit for one signed transaction (`templates.md:27`; `e2e.rs:70`).
pub const MTU: usize = 1_232;

/// `POOL_ACCOUNT_NEW_SIZE`: a PumpSwap pool shorter than this needs `extend_account` before a
/// sell (`SPEC_CORE.md:277`; `templates.md:147`).
pub const POOL_ACCOUNT_NEW_SIZE: usize = 300;

/// [measured] A PumpSwap sale of ≤ 1,000 base units fails `6053` with EVERY buyback recipient,
/// ≥ 1,000,000 units is accepted by every recipient (`program/svm-tests/results/cu.md:39-45`;
/// `bot/facts/templates.md:162`; bot/SPEC.md §7.4 `SellingAmm --6053 (remainder ≤ 1,000)-->`).
/// A remainder above this is NOT dust: the code then means the recipient list moved on chain.
pub const AMM_DUST_MAX_BASE_UNITS: u64 = 1_000;

/// The three instructions all carry exactly 17 bytes: `opcode ‖ u64 LE ‖ u64 LE`
/// (`SPEC_CORE.md:27`; `lib.rs:94-101`).
pub fn ix_data(opcode: u8, a: u64, b: u64) -> Vec<u8> {
    let mut d = Vec::with_capacity(17);
    d.push(opcode);
    d.extend_from_slice(&a.to_le_bytes());
    d.extend_from_slice(&b.to_le_bytes());
    d
}

/// SPEC_CORE §2's error table (`program/src/error.rs:15-58`; `lib.rs:71-92`).  The bot keys on
/// (template, role at the index, code) — `classify.rs`.
pub mod code {
    pub const BAD_DATA_LENGTH: u32 = 201;
    pub const UNKNOWN_OPCODE: u32 = 202;
    pub const NOT_ENOUGH_ACCOUNTS: u32 = 203;
    pub const TOO_MANY_ACCOUNTS: u32 = 204;
    pub const DEADLINE_PASSED: u32 = 211;
    pub const TRACKED_NOT_HOLDING: u32 = 212;
    pub const BAD_TOKEN_ACCOUNT: u32 = 213;
    pub const TOKEN_ACCOUNT_ABSENT: u32 = 214;
    pub const TOKEN_ACCOUNT_FROZEN: u32 = 215;
    pub const DEADLINE_TOO_FAR: u32 = 216;
    pub const WRONG_PUMP_PROGRAM: u32 = 221;
    pub const MISSING_SIGNATURE: u32 = 222;
    pub const NOTHING_TO_SELL: u32 = 223;
    pub const WRONG_AMM_PROGRAM: u32 = 224;
    pub const BASE_MINT_IS_WSOL: u32 = 225;
    pub const QUOTE_MINT_NOT_WSOL: u32 = 226;
    // The callees' codes the classifier maps at our index (`templates.md` §7).
    pub const PUMP_TOO_LITTLE_SOL_RECEIVED: u32 = 6003;
    pub const PUMP_BONDING_CURVE_COMPLETE: u32 = 6005;
    pub const PUMP_BUY_ZERO_AMOUNT: u32 = 6020;
    pub const PUMP_TOO_LITTLE_TOKENS_RECEIVED: u32 = 6042;
    pub const AMM_EXCEEDED_SLIPPAGE: u32 = 6004;
    /// AMM `BuybackFeeRecipientNotAuthorized` (`program/facts/pump_amm_idl_sdk_1.20.0.json:5912-5914`):
    /// the buyback recipient at the second-last account is not in the on-chain
    /// `GlobalConfig.buyback_fee_recipients`.  It is ALSO what a dust sale returns with every
    /// recipient (≤ 1,000 base units, `program/svm-tests/results/cu.md:39-45`), so the code alone
    /// does not say which — see `AMM_DUST_MAX_BASE_UNITS` and `classify::resolve_amm_buyback_rejected`.
    pub const AMM_BUYBACK_RECIPIENT_NOT_AUTHORIZED: u32 = 6053;
    /// SPL Token `NonNativeHasBalance` (`CloseAccount` on a non-empty account, `templates.md:129,286`).
    pub const TOKEN_NON_NATIVE_HAS_BALANCE: u32 = 11;
    /// System `AccountAlreadyInUse` (`CreateAccountWithSeed` on an existing address, `templates.md:269`).
    pub const SYSTEM_ACCOUNT_ALREADY_IN_USE: u32 = 0;
}

// ------------------------------------------------------------------ derived addresses (templates.md §5)

thread_local! {
    /// How many program-derived-address searches THIS thread has run (`find_pda` below).  A
    /// `find_program_address` is a loop of sha256 + an on-curve check per bump (tens of
    /// microseconds each), so the decision thread must not run one per copy for a coin it has
    /// already seen (step 3D, `docs/NEXT_SESSION.md`; `bot/facts/runtime_and_safety.md:81`:
    /// "PDA derivation … never on the hot thread").  Thread-local so a test measures only its own
    /// derivations while other tests run beside it.
    static PDA_DERIVATIONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The calling thread's count of PDA searches so far (a test reads it before and after the
/// path it measures).
pub fn pda_derivations() -> u64 {
    PDA_DERIVATIONS.with(|c| c.get())
}

/// The one counted `find_program_address` every derivation in this module goes through.
fn find_pda(seeds: &[&[u8]], program: &Pubkey) -> (Pubkey, u8) {
    PDA_DERIVATIONS.with(|c| c.set(c.get() + 1));
    Pubkey::find_program_address(seeds, program)
}

/// `PDA(PUMP, ["bonding-curve", mint])` — `pump_wire.md:167`.
pub fn bonding_curve(mint: &Pubkey) -> Pubkey {
    find_pda(&[b"bonding-curve", mint.as_ref()], &PUMP).0
}

/// `PDA(PUMP, ["bonding-curve-v2", mint])` — passed even when absent on chain (`pump_wire.md:170`).
pub fn bonding_curve_v2(mint: &Pubkey) -> Pubkey {
    find_pda(&[b"bonding-curve-v2", mint.as_ref()], &PUMP).0
}

/// `PDA(PUMP, ["creator-vault", creator])` — creator = `BondingCurve` bytes 49..81 (`pump_wire.md:169`).
pub fn creator_vault(creator: &Pubkey) -> Pubkey {
    find_pda(&[b"creator-vault", creator.as_ref()], &PUMP).0
}

/// `PDA(PUMP, ["holder-rewards", mint])` — the curve creator of a **holder-reward** coin
/// (`program/SPEC.md:598`, Q-C2 `:1296`; seed from `distribute_fee_to_holders`,
/// `program/facts/spec_evidence.md:294-296`).  The 30 bps creator fee is REDIRECTED to this PDA
/// instead of the launcher, which is the flag's only mechanical effect
/// (`bot/facts/holder_rewards.md` §1, §3; DECISIONS 52).  Confirmed on chain against the T-B9h
/// fixture, where `BondingCurve.creator` IS this address.
///
/// A holder-reward coin's `creator_vault` is therefore
/// `creator_vault(&holder_rewards(&mint))` — the doubly-derived vault T-B9h pins.
pub fn holder_rewards(mint: &Pubkey) -> Pubkey {
    find_pda(&[b"holder-rewards", mint.as_ref()], &PUMP).0
}

/// `PDA(PUMP, ["user_volume_accumulator", hot])` — OURS, never the trigger's (`e2e.rs:526-527`).
pub fn user_volume_accumulator(hot: &Pubkey) -> Pubkey {
    find_pda(&[b"user_volume_accumulator", hot.as_ref()], &PUMP).0
}

/// `PDA(PUMP, ["global"])` — `pump_wire.md:162`.
pub fn pump_global() -> Pubkey {
    find_pda(&[b"global"], &PUMP).0
}

/// `PDA(PUMP, ["__event_authority"])` — `pump_wire.md:163`.
pub fn pump_event_authority() -> Pubkey {
    find_pda(&[b"__event_authority"], &PUMP).0
}

/// `PDA(PUMP, ["global_volume_accumulator"])` — `pump_wire.md:164`.
pub fn pump_global_volume_accumulator() -> Pubkey {
    find_pda(&[b"global_volume_accumulator"], &PUMP).0
}

pub fn pump_mint_authority() -> Pubkey {
    find_pda(&[b"mint-authority"], &PUMP).0
}

/// `PDA(PFEE, ["fee_config", program])` — `pump_wire.md:166`; `dump_fixtures.py:557`.
pub fn fee_config(program: &Pubkey) -> Pubkey {
    find_pda(&[b"fee_config", program.as_ref()], &PFEE).0
}

/// `PDA(PUMP, ["pool-authority", mint])` — the creator of every canonical PumpSwap pool
/// (`dump_fixtures.py:489-499`; SWAP-SDK `canonicalPumpPoolPda`).
pub fn pool_authority(mint: &Pubkey) -> Pubkey {
    find_pda(&[b"pool-authority", mint.as_ref()], &PUMP).0
}

/// The general PumpSwap pool PDA: `PDA(PAMM, ["pool", u16 LE index, creator, base_mint, quote_mint])`.
pub fn pool_pda(index: u16, creator: &Pubkey, base_mint: &Pubkey, quote_mint: &Pubkey) -> Pubkey {
    find_pda(
        &[b"pool", &index.to_le_bytes(), creator.as_ref(), base_mint.as_ref(), quote_mint.as_ref()],
        &PAMM,
    )
    .0
}

/// The canonical pool of a graduated pump coin: index 0, creator = `pool_authority(mint)`, base =
/// the coin, quote = WSOL — by construction the coin is the base and WSOL the quote
/// (`SPEC_CORE.md:145,197`; `templates.md:231`).
pub fn canonical_pool(mint: &Pubkey) -> Pubkey {
    pool_pda(0, &pool_authority(mint), mint, &WSOL)
}

/// `PDA(PAMM, ["pool-v2", mint])` — `dump_fixtures.py:558`.
pub fn pool_v2(mint: &Pubkey) -> Pubkey {
    find_pda(&[b"pool-v2", mint.as_ref()], &PAMM).0
}

/// `PDA(PAMM, ["creator_vault", Pool.coin_creator])` — `dump_fixtures.py:545-547`; `SPEC_CORE.md:163`.
pub fn amm_creator_vault_authority(coin_creator: &Pubkey) -> Pubkey {
    find_pda(&[b"creator_vault", coin_creator.as_ref()], &PAMM).0
}

/// `PDA(PAMM, ["user_volume_accumulator", hot])` — the cashback remaining account (`SPEC_CORE.md:171`).
pub fn amm_user_volume_accumulator(hot: &Pubkey) -> Pubkey {
    find_pda(&[b"user_volume_accumulator", hot.as_ref()], &PAMM).0
}

/// `PDA(PAMM, ["global_config"])` — `spec_evidence.md:178-185`.
pub fn amm_global_config() -> Pubkey {
    find_pda(&[b"global_config"], &PAMM).0
}

/// `PDA(PAMM, ["__event_authority"])`.
pub fn amm_event_authority() -> Pubkey {
    find_pda(&[b"__event_authority"], &PAMM).0
}

/// The associated token account `PDA(ATA_PROGRAM, [owner, token_program, mint])`
/// (`pump_wire.md:168`; `e2e.rs:1265-1272`).
pub fn ata(owner: &Pubkey, token_program: &Pubkey, mint: &Pubkey) -> Pubkey {
    find_pda(&[owner.as_ref(), token_program.as_ref(), mint.as_ref()], &ATA_PROGRAM).0
}

/// `hot`'s WSOL ATA under the legacy Token program (`e2e.rs:1184-1191`; `templates.md:235`).
pub fn wsol_ata(hot: &Pubkey) -> Pubkey {
    ata(hot, &TOKEN, &WSOL)
}

/// The per-intent token account `create_with_seed(hot, seed, token_program)` =
/// `sha256(hot ‖ seed ‖ token_program)` — not a PDA (`e2e.rs:525`; `templates.md:74,236`).
/// `seed` is the intent's 12 ASCII characters (`program/SPEC.md:498-499`).
pub fn seeded(hot: &Pubkey, seed: &str, token_program: &Pubkey) -> Result<Pubkey, WireError> {
    Pubkey::create_with_seed(hot, seed, token_program).map_err(|_| WireError::BadSeed)
}

/// The synthetic / real durable-nonce account address `create_with_seed(base, "nonce{i}", System)`
/// (SPEC §6.7; the harness's `fixed_nonce`, `e2e.rs:1915`).
pub fn nonce_address(base: &Pubkey, i: u32) -> Result<Pubkey, WireError> {
    Pubkey::create_with_seed(base, &format!("nonce{i}"), &SYSTEM).map_err(|_| WireError::BadSeed)
}

/// Space `InitializeAccount3` is given for a mint owned by `token_program`
/// (SPEC_CORE §7.1 ix4: 182 / TOKEN22, 165 / TOKEN; `lib.rs:271-279`).
pub fn seeded_space(token_program: &Pubkey) -> u64 {
    if *token_program == TOKEN22 {
        182
    } else {
        165
    }
}

/// Errors of the wire layer: layouts that do not fit, seeds that do not derive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    /// `what` is the account kind, `need` the minimum length, `got` the actual.
    TooShort { what: &'static str, need: usize, got: usize },
    /// The account's 8-byte discriminator is not the expected one.
    BadDiscriminator { what: &'static str },
    /// A legacy Token account must be exactly 165 bytes; a Token-2022 one ≥ 165 with
    /// `AccountType::Account` at 165 (`SPEC_CORE.md` §2 classifier).
    BadTokenAccount { why: &'static str },
    /// `Pubkey::create_with_seed` refused the seed (length > 32 or an illegal owner).
    BadSeed,
    /// A base58 string that is not a 32-byte key.
    BadPubkey,
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WireError::TooShort { what, need, got } => write!(f, "{what}: {got} bytes, need {need}"),
            WireError::BadDiscriminator { what } => write!(f, "{what}: bad discriminator"),
            WireError::BadTokenAccount { why } => write!(f, "token account: {why}"),
            WireError::BadSeed => write!(f, "seed does not derive"),
            WireError::BadPubkey => write!(f, "not a 32-byte base58 key"),
        }
    }
}

impl std::error::Error for WireError {}

/// Base58 → `Pubkey` at run time (config, fixtures, follow list).
pub fn parse_pubkey(s: &str) -> Result<Pubkey, WireError> {
    let bytes = bs58::decode(s).into_vec().map_err(|_| WireError::BadPubkey)?;
    let arr: [u8; 32] = bytes.try_into().map_err(|_| WireError::BadPubkey)?;
    Ok(Pubkey::new_from_array(arr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pump_pdas_match_constants() {
        assert_eq!(pump_global(), PUMP_GLOBAL);
        assert_eq!(pump_event_authority(), PUMP_EVENT_AUTHORITY);
        assert_eq!(pump_global_volume_accumulator(), PUMP_GLOBAL_VOLUME_ACCUMULATOR);
        assert_eq!(pump_mint_authority(), PUMP_MINT_AUTHORITY);
        assert_eq!(fee_config(&PUMP), PUMP_FEE_CONFIG);
        assert_eq!(amm_global_config(), AMM_GLOBAL_CONFIG);
        assert_eq!(amm_event_authority(), AMM_EVENT_AUTHORITY);
        assert_eq!(fee_config(&PAMM), AMM_FEE_CONFIG);
    }

    #[test]
    fn program_ids_round_trip_base58() {
        assert_eq!(PUMP.to_string(), "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P");
        assert_eq!(PAMM.to_string(), "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA");
        assert_eq!(WSOL.to_string(), "So11111111111111111111111111111111111111112");
        assert_eq!(SYSTEM.to_string(), "11111111111111111111111111111111");
        assert_eq!(parse_pubkey(&TOKEN22.to_string()), Ok(TOKEN22));
        assert_eq!(parse_pubkey("not-a-key"), Err(WireError::BadPubkey));
    }

    #[test]
    fn fixture_curve_pdas() {
        // program/fixtures/curve_DVL2…json roles (decoded while writing wire.rs).
        let mint = parse_pubkey("DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump").unwrap();
        let creator = parse_pubkey("4oEa2ecQXs8fkTNEurzHwMmpgbC9xffh8Fgp1kR4vLrH").unwrap();
        assert_eq!(bonding_curve(&mint).to_string(), "6wSywnN5SvsiTvmqm7c1QSueuiEPu2xD887qKcvWw5dW");
        assert_eq!(
            ata(&bonding_curve(&mint), &TOKEN22, &mint).to_string(),
            "9r9p59jFP8dH6LtYgXdT18UCPQMLg2e3DYUgFXJ9mhYa"
        );
        assert_eq!(bonding_curve_v2(&mint).to_string(), "FpybBrpJ6wknUW84hVKCtQHimB8fGPEqxBfCqWSG4Wq4");
        assert_eq!(creator_vault(&creator).to_string(), "5HfMz6ximSg3FSPxQGVZ1co2HzCGjw3vWJgf9yUSi9d3");
    }

    /// The holder-reward derivation, against the real mainnet fixture
    /// `program/fixtures/curve_holder_45frLahF…json` (dumped 2026-09-19 at slot 448,464,325):
    /// its `BondingCurve.creator` IS `PDA(PUMP, ["holder-rewards", mint])`, and its
    /// `creator_vault` role is the vault of that PDA (`program/SPEC.md:598`, Q-C2 `:1296`).
    /// T-B9h re-asserts the same two identities against the real pump binary.
    #[test]
    fn fixture_holder_reward_pdas() {
        let mint = parse_pubkey("45frLahFpZEvtiJuBYfgPi9FDPe7sjvR4jZvfMngajgU").unwrap();
        let hr = holder_rewards(&mint);
        assert_eq!(hr.to_string(), "HCtNprzK9soPUpEoKu3zRuJFfaCU4tjtatFnyuMY4EPZ", "the fixture curve's stored creator");
        assert_eq!(creator_vault(&hr).to_string(), "FMycXJ2cuGieqZ9XHd2eD2mx3LxCWf8euZ29uz2UZ59W", "the fixture's creator_vault role");
    }

    #[test]
    fn fixture_amm_pdas() {
        // program/fixtures/amm_hb7Q…json: pool 8PLwf3wS… is index 0 with creator = pool_authority(mint).
        let mint = parse_pubkey("hb7QGttC8sXSQVAymn7aRdtbN3kdDwbQyihtHiipump").unwrap();
        assert_eq!(pool_authority(&mint).to_string(), "8ZHtjeKM7EfrQTRQ3XFQpHHSGNAyuq3EUxhNYDEcuTiM");
        assert_eq!(canonical_pool(&mint).to_string(), "8PLwf3wSu6uyxbZYxAA378MTGxSanMdCSjyLMFF4do6d");
        assert_eq!(pool_v2(&mint).to_string(), "BpiU9W97VWLz7jTnaexga68fR9fwtG6iD5c1rXjb9XNp");
        let coin_creator = parse_pubkey("9oVxideA8i64wqKBdoLLJPH99Xa9jJeVy6ziwD5gZWdR").unwrap();
        let ccva = amm_creator_vault_authority(&coin_creator);
        assert_eq!(ccva.to_string(), "EtE4ycFm4X25dULhLNANkgEYxeMrxLqx7qFDAhU88U32");
        assert_eq!(ata(&ccva, &TOKEN, &WSOL).to_string(), "2bcMq4KBa9vooHvXXxG8XkrLMEaYv6FG8JkSVphkioTP");
        // the default-creator vault authority shared by the short / inverted / usdc fixtures
        assert_eq!(
            amm_creator_vault_authority(&SYSTEM).to_string(),
            "8N3GDaZ2iwN65oxVatKTLPNooAVUJTbfiVJ1ahyqwjSk"
        );
        // the short pool is index 1 under its own creator: NOT canonical
        let short_mint = parse_pubkey("9DizMYYzhx3cemkbjSUaZEeBwBpcYzRVc53FVt8Pmoon").unwrap();
        let short_creator = parse_pubkey("Cg3BBfuvGeHY4u1gLZcXLLqNPSe3cRdSwc8uuEzBiYuk").unwrap();
        assert_eq!(
            pool_pda(1, &short_creator, &short_mint, &WSOL).to_string(),
            "1sWPLSZ3DUgwTe2Q12Vf1V9WcCyomvxptbrRd8JP57V"
        );
        assert_ne!(canonical_pool(&short_mint).to_string(), "1sWPLSZ3DUgwTe2Q12Vf1V9WcCyomvxptbrRd8JP57V");
    }

    #[test]
    fn seeded_and_nonce_addresses() {
        // the golden vectors' hot key [0xA0; 32] (e2e.rs `hot_keypair`)
        let hot = solana_signer::Signer::pubkey(&solana_keypair::Keypair::new_from_array([0xA0; 32]));
        assert_eq!(hot.to_string(), "DCLeVsUWC6b68dUoPgewFCEHD3quwRCgPBp8V4XLDCjc");
        assert_eq!(
            seeded(&hot, "000000000001", &TOKEN22).unwrap().to_string(),
            "7XVACuNd7z3KdFHiYtkfqpDhHFQ6b2FHxmMGYPAwQuMQ"
        );
        assert_eq!(
            seeded(&hot, "000000000001", &TOKEN).unwrap().to_string(),
            "AgRBdLMmFH4tFPQdGz5kpcUr6PSKQuv5Fi8W4wALqHUD"
        );
        assert_eq!(nonce_address(&hot, 0).unwrap().to_string(), "Fcwz7V8xLFRu1YcBHeTXF8ABrFgVx95UaQaRZvkMauSp");
        assert_eq!(user_volume_accumulator(&hot).to_string(), "9Ca9aBSE3C4D5G62Dpptaqr2MGrLnhwEoDN8gAWWxhdg");
        assert_eq!(wsol_ata(&hot).to_string(), "bytqx7k8xXrphMwMx59Wv84yY2pgVMpZpuYzV3aHh4C");
        assert_eq!(seeded_space(&TOKEN22), 182);
        assert_eq!(seeded_space(&TOKEN), 165);
        assert!(seeded(&hot, "a seed that is far longer than thirty-two bytes", &TOKEN).is_err());
    }

    #[test]
    fn ix_data_is_17_bytes() {
        let d = ix_data(OP_SELL_KEEP, 1, 2);
        assert_eq!(d.len(), 17);
        assert_eq!(d[0], 0x02);
        assert_eq!(&d[1..9], &1u64.to_le_bytes());
        assert_eq!(&d[9..17], &2u64.to_le_bytes());
    }
}
