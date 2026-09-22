//! Account layouts the builder, detector and book read (bot/facts/templates.md §6; verified
//! byte by byte on `program/fixtures/*.json` while writing this module — see the tests).
//! Every offset names its source.  Nothing here allocates on the hot path beyond the decoded
//! struct; every read is length-checked and returns `WireError` instead of panicking.

use solana_pubkey::Pubkey;

use super::{
    WireError, AMM_GLOBAL_CONFIG_DISC, BONDING_CURVE_DISC, EVENT_CPI_TAG, FEE_CONFIG_DISC, GLOBAL_DISC, POOL_DISC,
    SYSTEM, TOKEN, TOKEN22, TRADE_EVENT_DISC,
};

fn key_at(d: &[u8], o: usize) -> Pubkey {
    let mut b = [0u8; 32];
    b.copy_from_slice(&d[o..o + 32]);
    Pubkey::new_from_array(b)
}

fn u64_at(d: &[u8], o: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&d[o..o + 8]);
    u64::from_le_bytes(b)
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    let mut b = [0u8; 4];
    b.copy_from_slice(&d[o..o + 4]);
    u32::from_le_bytes(b)
}

fn u16_at(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}

fn i128_at(d: &[u8], o: usize) -> i128 {
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[o..o + 16]);
    i128::from_le_bytes(b)
}

fn need(what: &'static str, d: &[u8], n: usize) -> Result<(), WireError> {
    if d.len() < n {
        Err(WireError::TooShort { what, need: n, got: d.len() })
    } else {
        Ok(())
    }
}

// ------------------------------------------------------------------ BondingCurve

/// pump `BondingCurve` (151 B) — `templates.md:242`; `dump_fixtures.py:277-292`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BondingCurve {
    /// u64 @8
    pub virtual_token_reserves: u64,
    /// u64 @16
    pub virtual_sol_reserves: u64,
    /// u64 @24
    pub real_token_reserves: u64,
    /// u64 @32
    pub real_sol_reserves: u64,
    /// u64 @40
    pub token_total_supply: u64,
    /// bool @48
    pub complete: bool,
    /// @49..81
    pub creator: Pubkey,
    /// bool @81 — a mayhem coin needs the reserved fee recipients; skipped (SPEC §5 item 4)
    pub is_mayhem_mode: bool,
    /// bool @82 — 17-account sell with our UVA at 14 (SPEC_CORE §4)
    pub is_cashback_coin: bool,
    /// @83..115 — the zero key means SOL
    pub quote_mint: Pubkey,
    /// u64 @115 (absent on a short account → 0)
    pub creator_fee_bps: u64,
    /// bool @124 (absent on a short account → false)
    pub is_holder_reward: bool,
}

impl BondingCurve {
    pub const MIN_LEN: usize = 83;
    /// the account's on-chain size (`pump_wire.md:172`) — the `curves` stream filter keys on it
    pub const LEN: usize = 151;

    pub fn decode(d: &[u8]) -> Result<Self, WireError> {
        need("BondingCurve", d, Self::MIN_LEN)?;
        if d[0..8] != BONDING_CURVE_DISC {
            return Err(WireError::BadDiscriminator { what: "BondingCurve" });
        }
        Ok(Self {
            virtual_token_reserves: u64_at(d, 8),
            virtual_sol_reserves: u64_at(d, 16),
            real_token_reserves: u64_at(d, 24),
            real_sol_reserves: u64_at(d, 32),
            token_total_supply: u64_at(d, 40),
            complete: d[48] == 1,
            creator: key_at(d, 49),
            is_mayhem_mode: d[81] == 1,
            is_cashback_coin: d[82] == 1,
            quote_mint: if d.len() >= 115 { key_at(d, 83) } else { SYSTEM },
            creator_fee_bps: if d.len() >= 123 { u64_at(d, 115) } else { 0 },
            is_holder_reward: d.len() > 124 && d[124] == 1,
        })
    }

    /// SOL-quoted iff the quote mint is the zero key (`templates.md:242`).
    pub fn is_sol_quoted(&self) -> bool {
        self.quote_mint == SYSTEM
    }
}

// ------------------------------------------------------------------ token account

/// An SPL / Token-2022 token account as `InitializeAccount3` leaves it (`templates.md:243`;
/// `program/facts/token_layout.md:34-43,108-111`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenAccount {
    /// @0..32
    pub mint: Pubkey,
    /// @32..64
    pub owner: Pubkey,
    /// u64 @64..72
    pub amount: u64,
    /// u8 @108: 0 uninitialized, 1 initialized, 2 frozen
    pub state: u8,
    /// COption<u64> @109..121: `Some(rent reserve)` on a native (WSOL) account
    pub is_native: Option<u64>,
}

pub const STATE_UNINITIALIZED: u8 = 0;
pub const STATE_INITIALIZED: u8 = 1;
pub const STATE_FROZEN: u8 = 2;

impl TokenAccount {
    /// Decodes with the program's own classifier rules (`SPEC_CORE.md` §2): legacy Token is
    /// exactly 165 bytes; Token-2022 is ≥ 165 with `AccountType::Account` (2) at 165 (a bare
    /// 165-byte T22 account is accepted too); 355 (Multisig) and < 165 are refused.
    pub fn decode(owner_program: &Pubkey, d: &[u8]) -> Result<Self, WireError> {
        if d.len() < 165 {
            return Err(WireError::BadTokenAccount { why: "shorter than 165 bytes" });
        }
        if *owner_program == TOKEN && d.len() != 165 {
            return Err(WireError::BadTokenAccount { why: "legacy Token account is not 165 bytes" });
        }
        if *owner_program == TOKEN22 && (d.len() == 355 || (d.len() > 165 && d[165] != 2)) {
            return Err(WireError::BadTokenAccount { why: "Token-2022 account type is not Account" });
        }
        if *owner_program != TOKEN && *owner_program != TOKEN22 {
            return Err(WireError::BadTokenAccount { why: "owner is not a token program" });
        }
        let state = d[108];
        if state == STATE_UNINITIALIZED || state > STATE_FROZEN {
            return Err(WireError::BadTokenAccount { why: "state is not initialized/frozen" });
        }
        let is_native = if u32_at(d, 109) == 1 { Some(u64_at(d, 113)) } else { None };
        Ok(Self { mint: key_at(d, 0), owner: key_at(d, 32), amount: u64_at(d, 64), state, is_native })
    }

    /// The bytes `InitializeAccount3` leaves: 165 for legacy, 182 for Token-2022 (ported from
    /// `program/svm-tests/src/lib.rs:259-269`; used by tests and the sync-test fixture writer).
    pub fn encode(mint: &Pubkey, owner: &Pubkey, amount: u64, len: usize) -> Vec<u8> {
        let mut d = vec![0u8; len.max(165)];
        d[0..32].copy_from_slice(mint.as_ref());
        d[32..64].copy_from_slice(owner.as_ref());
        d[64..72].copy_from_slice(&amount.to_le_bytes());
        d[108] = STATE_INITIALIZED;
        if d.len() > 165 {
            d[165] = 2; // AccountType::Account
        }
        d
    }
}

/// An absent / closed account: lamports 0 and no data (`templates.md:244`).
pub fn is_absent(lamports: u64, data_len: usize) -> bool {
    lamports == 0 && data_len == 0
}

// ------------------------------------------------------------------ nonce account

/// A durable-nonce account (80 B): `01000000 ‖ 01000000 ‖ authority[32] ‖ durable_nonce @40..72 ‖ u64`
/// (`templates.md:249`; `e2e.rs:466-468,491-497`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NonceAccount {
    pub authority: Pubkey,
    /// bytes 40..72 — what a BUY's `recent_blockhash` must equal
    pub value: [u8; 32],
    pub initialized: bool,
}

impl NonceAccount {
    pub fn decode(d: &[u8]) -> Result<Self, WireError> {
        need("nonce account", d, 80)?;
        let mut value = [0u8; 32];
        value.copy_from_slice(&d[40..72]);
        Ok(Self { authority: key_at(d, 8), value, initialized: u32_at(d, 4) == 1 })
    }
}

// ------------------------------------------------------------------ pump Global

/// pump `Global` (1,087 B) — `templates.md:245`; `program/facts/spec_evidence.md:230-242`;
/// every offset re-verified on `curve_DVL2…json` `global` (tests below).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Global {
    /// `fee_recipient` @41 (index 0 of the rotation) then `fee_recipients[7]` @162 (indices 1..7)
    pub fee_recipients: [Pubkey; 8],
    /// u64 @73
    pub initial_virtual_token_reserves: u64,
    /// u64 @81
    pub initial_virtual_sol_reserves: u64,
    /// u64 @89
    pub initial_real_token_reserves: u64,
    /// u64 @97
    pub token_total_supply: u64,
    /// `reserved_fee_recipient` @483 then `[7]` @516 — mayhem coins only
    pub reserved_fee_recipients: [Pubkey; 8],
    /// bool @740
    pub is_cashback_enabled: bool,
    /// `buyback_fee_recipients[8]` @741
    pub buyback_fee_recipients: [Pubkey; 8],
    /// u64 @997
    pub buyback_basis_points: u64,
}

impl Global {
    pub const MIN_LEN: usize = 1_005;

    pub fn decode(d: &[u8]) -> Result<Self, WireError> {
        need("Global", d, Self::MIN_LEN)?;
        if d[0..8] != GLOBAL_DISC {
            return Err(WireError::BadDiscriminator { what: "Global" });
        }
        let mut fee_recipients = [SYSTEM; 8];
        fee_recipients[0] = key_at(d, 41);
        for (i, k) in fee_recipients.iter_mut().enumerate().skip(1) {
            *k = key_at(d, 162 + 32 * (i - 1));
        }
        let mut reserved = [SYSTEM; 8];
        reserved[0] = key_at(d, 483);
        for (i, k) in reserved.iter_mut().enumerate().skip(1) {
            *k = key_at(d, 516 + 32 * (i - 1));
        }
        let mut buyback = [SYSTEM; 8];
        for (i, k) in buyback.iter_mut().enumerate() {
            *k = key_at(d, 741 + 32 * i);
        }
        Ok(Self {
            fee_recipients,
            initial_virtual_token_reserves: u64_at(d, 73),
            initial_virtual_sol_reserves: u64_at(d, 81),
            initial_real_token_reserves: u64_at(d, 89),
            token_total_supply: u64_at(d, 97),
            reserved_fee_recipients: reserved,
            is_cashback_enabled: d[740] == 1,
            buyback_fee_recipients: buyback,
            buyback_basis_points: u64_at(d, 997),
        })
    }
}

// ------------------------------------------------------------------ pump / AMM FeeConfig

/// One fee tier: `(lp, protocol, creator)` bps in the file's field order (`templates.md:214`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fees {
    pub lp_bps: u64,
    pub protocol_bps: u64,
    pub creator_bps: u64,
}

/// pump / AMM `FeeConfig` (4,097 B) — `templates.md:246`: `flat_fees` @41 (3 × u64), `fee_tiers`
/// = u32 count @65 then each `u128 market_cap_threshold ‖ 3 × u64`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeeConfig {
    pub flat_fees: Fees,
    /// ascending by threshold, as stored
    pub tiers: Vec<(u128, Fees)>,
}

impl FeeConfig {
    pub fn decode(d: &[u8]) -> Result<Self, WireError> {
        need("FeeConfig", d, 69)?;
        if d[0..8] != FEE_CONFIG_DISC {
            return Err(WireError::BadDiscriminator { what: "FeeConfig" });
        }
        let flat_fees = Fees { lp_bps: u64_at(d, 41), protocol_bps: u64_at(d, 49), creator_bps: u64_at(d, 57) };
        let n = u32_at(d, 65) as usize;
        need("FeeConfig tiers", d, 69 + 40 * n)?;
        let mut tiers = Vec::with_capacity(n);
        for i in 0..n {
            let o = 69 + 40 * i;
            let mut t = [0u8; 16];
            t.copy_from_slice(&d[o..o + 16]);
            tiers.push((
                u128::from_le_bytes(t),
                Fees { lp_bps: u64_at(d, o + 16), protocol_bps: u64_at(d, o + 24), creator_bps: u64_at(d, o + 32) },
            ));
        }
        Ok(Self { flat_fees, tiers })
    }

    /// The tier whose threshold is the largest ≤ `market_cap_lamports` (the SDK's
    /// `computeFeesBps`, `templates.md:212-214`); the first tier when none matches.
    pub fn tier_for(&self, market_cap_lamports: u128) -> Option<Fees> {
        let mut best: Option<Fees> = None;
        for (threshold, fees) in &self.tiers {
            if *threshold <= market_cap_lamports {
                best = Some(*fees);
            } else {
                break;
            }
        }
        best.or_else(|| self.tiers.first().map(|(_, f)| *f))
    }
}

// ------------------------------------------------------------------ AMM Pool

/// PumpSwap `Pool` (301 B live, 245 B before `extend_account`) — `templates.md:247`;
/// `dump_fixtures.py:295-312`; `spec_evidence.md:191-193`; verified on the four AMM fixtures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pool {
    /// u8 @8
    pub pool_bump: u8,
    /// u16 @9
    pub index: u16,
    /// @11..43 — the canonical pool's creator is `pool_authority(mint)`
    pub creator: Pubkey,
    /// @43..75
    pub base_mint: Pubkey,
    /// @75..107
    pub quote_mint: Pubkey,
    /// @107..139
    pub lp_mint: Pubkey,
    /// @139..171
    pub pool_base_token_account: Pubkey,
    /// @171..203
    pub pool_quote_token_account: Pubkey,
    /// u64 @203
    pub lp_supply: u64,
    /// @211..243 — the zero key means "no creator": no `pool_v2` remaining account (BUILD_LOG 1a)
    pub coin_creator: Pubkey,
    /// bool @243 (245-byte pools carry it)
    pub is_mayhem_mode: bool,
    /// bool @244
    pub is_cashback_coin: bool,
    /// i128 @245..261 (absent on a short pool → 0)
    pub virtual_quote_reserves: i128,
    /// u64 @261 (absent on a short pool → 0)
    pub creator_fee_bps: u64,
}

impl Pool {
    pub const MIN_LEN: usize = 245;

    pub fn decode(d: &[u8]) -> Result<Self, WireError> {
        need("Pool", d, Self::MIN_LEN)?;
        if d[0..8] != POOL_DISC {
            return Err(WireError::BadDiscriminator { what: "Pool" });
        }
        Ok(Self {
            pool_bump: d[8],
            index: u16_at(d, 9),
            creator: key_at(d, 11),
            base_mint: key_at(d, 43),
            quote_mint: key_at(d, 75),
            lp_mint: key_at(d, 107),
            pool_base_token_account: key_at(d, 139),
            pool_quote_token_account: key_at(d, 171),
            lp_supply: u64_at(d, 203),
            coin_creator: key_at(d, 211),
            is_mayhem_mode: d[243] == 1,
            is_cashback_coin: d[244] == 1,
            virtual_quote_reserves: if d.len() >= 261 { i128_at(d, 245) } else { 0 },
            creator_fee_bps: if d.len() >= 269 { u64_at(d, 261) } else { 0 },
        })
    }

    /// `pool_v2` is a remaining account only when the pool has a coin creator (measured in
    /// step 1a, `program/BUILD_LOG.md`; SWAP-SDK rule, `SPEC_CORE.md:172`).
    pub fn has_coin_creator(&self) -> bool {
        self.coin_creator != SYSTEM
    }
}

// ------------------------------------------------------------------ AMM GlobalConfig

/// PumpSwap `GlobalConfig` (949 B) — `templates.md:248`; `spec_evidence.md:214-224`; the
/// recipient offsets verified on the AMM fixtures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalConfig {
    /// u64 @40
    pub lp_fee_basis_points: u64,
    /// u64 @48
    pub protocol_fee_basis_points: u64,
    /// @57..313
    pub protocol_fee_recipients: [Pubkey; 8],
    /// u64 @313
    pub coin_creator_fee_basis_points: u64,
    /// @643..899
    pub buyback_fee_recipients: [Pubkey; 8],
    /// u64 @899
    pub buyback_basis_points: u64,
}

impl GlobalConfig {
    pub const MIN_LEN: usize = 907;

    pub fn decode(d: &[u8]) -> Result<Self, WireError> {
        need("GlobalConfig", d, Self::MIN_LEN)?;
        if d[0..8] != AMM_GLOBAL_CONFIG_DISC {
            return Err(WireError::BadDiscriminator { what: "GlobalConfig" });
        }
        let mut protocol = [SYSTEM; 8];
        for (i, k) in protocol.iter_mut().enumerate() {
            *k = key_at(d, 57 + 32 * i);
        }
        let mut buyback = [SYSTEM; 8];
        for (i, k) in buyback.iter_mut().enumerate() {
            *k = key_at(d, 643 + 32 * i);
        }
        Ok(Self {
            lp_fee_basis_points: u64_at(d, 40),
            protocol_fee_basis_points: u64_at(d, 48),
            protocol_fee_recipients: protocol,
            coin_creator_fee_basis_points: u64_at(d, 313),
            buyback_fee_recipients: buyback,
            buyback_basis_points: u64_at(d, 899),
        })
    }
}

// ------------------------------------------------------------------ TradeEvent

/// pump's `TradeEvent`, decoded from the self-CPI inner instruction (`templates.md:250`;
/// ported from `program/svm-tests/src/lib.rs:345-400` plus the cashback tail of
/// `e2e.rs:2273-2284`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TradeEvent {
    pub mint: Pubkey,
    pub sol_amount: u64,
    pub token_amount: u64,
    pub is_buy: bool,
    pub user: Pubkey,
    pub virtual_sol_reserves: u64,
    pub virtual_token_reserves: u64,
    pub real_sol_reserves: u64,
    pub real_token_reserves: u64,
    pub fee_basis_points: u64,
    pub fee: u64,
    pub creator_fee_basis_points: u64,
    pub creator_fee: u64,
    /// `(cashback_fee_basis_points, cashback)` after `ix_name` and `mayhem_mode` — `None` on an
    /// event too short to carry them
    pub cashback: Option<(u64, u64)>,
}

impl TradeEvent {
    pub fn decode(data: &[u8]) -> Option<Self> {
        if data.len() < 16 + 233 || data[0..8] != EVENT_CPI_TAG || data[8..16] != TRADE_EVENT_DISC {
            return None;
        }
        let cashback = (|| {
            // `ix_name`'s u32 length sits at 266..270 (`e2e.rs:2273-2284`): an event that ends
            // before it (249..269 B) simply carries no cashback tail.
            if data.len() < 270 {
                return None;
            }
            let name_len = u32_at(data, 266) as usize;
            let o = 270usize.checked_add(name_len)?.checked_add(1)?; // past ix_name and mayhem_mode
            if data.len() < o + 16 {
                return None;
            }
            Some((u64_at(data, o), u64_at(data, o + 8)))
        })();
        Some(Self {
            mint: key_at(data, 16),
            sol_amount: u64_at(data, 48),
            token_amount: u64_at(data, 56),
            is_buy: data[64] == 1,
            user: key_at(data, 65),
            virtual_sol_reserves: u64_at(data, 105),
            virtual_token_reserves: u64_at(data, 113),
            real_sol_reserves: u64_at(data, 121),
            real_token_reserves: u64_at(data, 129),
            fee_basis_points: u64_at(data, 169),
            fee: u64_at(data, 177),
            creator_fee_basis_points: u64_at(data, 217),
            creator_fee: u64_at(data, 225),
            cashback,
        })
    }

    /// What the user is paid: gross minus each fee (`lib.rs:396-399`).
    pub fn net(&self) -> u64 {
        self.sol_amount.saturating_sub(self.fee).saturating_sub(self.creator_fee)
    }
}

/// The mint account's `supply` (u64 @36) — for the fee tier's market cap (`templates.md:213`).
pub fn mint_supply(d: &[u8]) -> Result<u64, WireError> {
    need("Mint", d, 44)?;
    Ok(u64_at(d, 36))
}

/// Every pump coin is minted with **6 decimals** (`program/facts/pump_wire.md:149`: his landed
/// sell CPIs `TransferChecked` with `decimals 6`).
pub const PUMP_MINT_DECIMALS: u8 = 6;

/// The SPL `Mint` account of a pump coin, for SPEC §10.11's `accounts_at_slot` (`Mint::LEN = 82`,
/// `program/facts/token_layout.md:48`): `mint_authority` COption @0 (4 tag + 32), `supply` @36,
/// `decimals` @44, `is_initialized` @45, `freeze_authority` COption @46.
///
/// Both authorities are written **None**: pump revokes the mint authority at creation and sets no
/// freeze authority, and neither is read by a buy or a sell.  `synth`, never a dump: a real
/// Token-2022 mint may carry extensions this cannot know (a shadow run reads no mint — §4.4).
pub fn encode_mint(supply: u64, decimals: u8) -> Vec<u8> {
    let mut d = vec![0u8; 82];
    d[36..44].copy_from_slice(&supply.to_le_bytes());
    d[44] = decimals;
    d[45] = 1; // is_initialized
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::WSOL;

    #[test]
    fn token_account_roundtrip_and_classifier() {
        let mint = Pubkey::new_from_array([1; 32]);
        let owner = Pubkey::new_from_array([2; 32]);
        let d = TokenAccount::encode(&mint, &owner, 42, 182);
        let t = TokenAccount::decode(&TOKEN22, &d).unwrap();
        assert_eq!((t.mint, t.owner, t.amount, t.state, t.is_native), (mint, owner, 42, 1, None));
        let d165 = TokenAccount::encode(&mint, &owner, 7, 165);
        assert_eq!(TokenAccount::decode(&TOKEN, &d165).unwrap().amount, 7);
        assert!(TokenAccount::decode(&TOKEN, &d).is_err(), "legacy must be exactly 165");
        let mut bad = d.clone();
        bad[165] = 1;
        assert!(TokenAccount::decode(&TOKEN22, &bad).is_err(), "T22 account type must be 2");
        let mut frozen = d165.clone();
        frozen[108] = STATE_FROZEN;
        assert_eq!(TokenAccount::decode(&TOKEN, &frozen).unwrap().state, STATE_FROZEN);
        let mut uninit = d165.clone();
        uninit[108] = 0;
        assert!(TokenAccount::decode(&TOKEN, &uninit).is_err());
        assert!(TokenAccount::decode(&SYSTEM, &d165).is_err());
        assert!(is_absent(0, 0));
        assert!(!is_absent(1, 0));
        // native: is_native = Some(reserve)
        let mut native = TokenAccount::encode(&WSOL, &owner, 0, 165);
        native[109..113].copy_from_slice(&1u32.to_le_bytes());
        native[113..121].copy_from_slice(&1_488_440u64.to_le_bytes());
        assert_eq!(TokenAccount::decode(&TOKEN, &native).unwrap().is_native, Some(1_488_440));
    }

    #[test]
    fn nonce_account_layout() {
        let mut d = vec![0u8; 80];
        d[0..4].copy_from_slice(&1u32.to_le_bytes());
        d[4..8].copy_from_slice(&1u32.to_le_bytes());
        d[8..40].copy_from_slice(&[9u8; 32]);
        d[40..72].copy_from_slice(&[0x11u8; 32]);
        let n = NonceAccount::decode(&d).unwrap();
        assert_eq!(n.value, [0x11; 32]);
        assert_eq!(n.authority, Pubkey::new_from_array([9; 32]));
        assert!(n.initialized);
        assert!(NonceAccount::decode(&d[..79]).is_err());
    }

    #[test]
    fn bonding_curve_short_is_refused() {
        assert!(matches!(BondingCurve::decode(&[0u8; 50]), Err(WireError::TooShort { .. })));
        let mut d = vec![0u8; 151];
        d[0..8].copy_from_slice(&[9; 8]);
        assert!(matches!(BondingCurve::decode(&d), Err(WireError::BadDiscriminator { .. })));
        d[0..8].copy_from_slice(&BONDING_CURVE_DISC);
        d[48] = 1;
        d[82] = 1;
        let c = BondingCurve::decode(&d).unwrap();
        assert!(c.complete && c.is_cashback_coin && !c.is_mayhem_mode && c.is_sol_quoted());
    }

    #[test]
    fn fee_config_tier_lookup() {
        // a synthetic 3-tier config in the file's shape
        let mut d = vec![0u8; 69 + 40 * 3];
        d[0..8].copy_from_slice(&FEE_CONFIG_DISC);
        d[65..69].copy_from_slice(&3u32.to_le_bytes());
        for (i, (thr, fees)) in [(0u128, [2u64, 93, 30]), (420_000_000_000, [20, 5, 95]), (1_470_000_000_000, [20, 5, 90])]
            .iter()
            .enumerate()
        {
            let o = 69 + 40 * i;
            d[o..o + 16].copy_from_slice(&thr.to_le_bytes());
            for (j, f) in fees.iter().enumerate() {
                d[o + 16 + 8 * j..o + 24 + 8 * j].copy_from_slice(&f.to_le_bytes());
            }
        }
        let fc = FeeConfig::decode(&d).unwrap();
        assert_eq!(fc.tier_for(0).unwrap().protocol_bps, 93);
        assert_eq!(fc.tier_for(674_000_000_000).unwrap(), Fees { lp_bps: 20, protocol_bps: 5, creator_bps: 95 });
        assert_eq!(fc.tier_for(u128::MAX).unwrap().creator_bps, 90);
    }

    #[test]
    fn global_config_checks_its_discriminator() {
        let mut d = vec![0u8; GlobalConfig::MIN_LEN];
        assert!(matches!(GlobalConfig::decode(&d), Err(WireError::BadDiscriminator { what: "GlobalConfig" })));
        d[0..8].copy_from_slice(&AMM_GLOBAL_CONFIG_DISC);
        d[40..48].copy_from_slice(&20u64.to_le_bytes());
        assert_eq!(GlobalConfig::decode(&d).unwrap().lp_fee_basis_points, 20);
        assert!(matches!(GlobalConfig::decode(&d[..906]), Err(WireError::TooShort { .. })));
    }

    #[test]
    fn trade_event_short_tail_has_no_cashback_and_no_panic() {
        // 249..269 bytes: a valid event whose tail ends before `ix_name`'s length (266..270)
        for len in [249usize, 255, 266, 269] {
            let mut d = vec![0u8; len];
            d[0..8].copy_from_slice(&EVENT_CPI_TAG);
            d[8..16].copy_from_slice(&TRADE_EVENT_DISC);
            d[56..64].copy_from_slice(&7u64.to_le_bytes());
            let e = TradeEvent::decode(&d).expect("a 233-byte body decodes");
            assert_eq!(e.token_amount, 7);
            assert_eq!(e.cashback, None, "len {len}");
        }
        assert!(TradeEvent::decode(&[0u8; 248]).is_none());
    }

    #[test]
    fn pool_default_creator_means_no_pool_v2() {
        let mut d = vec![0u8; 245];
        d[0..8].copy_from_slice(&POOL_DISC);
        d[9..11].copy_from_slice(&1u16.to_le_bytes());
        d[43..75].copy_from_slice(WSOL.as_ref());
        let p = Pool::decode(&d).unwrap();
        assert_eq!(p.index, 1);
        assert!(!p.has_coin_creator());
        assert_eq!(p.base_mint, WSOL);
        assert_eq!(p.virtual_quote_reserves, 0);
        assert!(Pool::decode(&d[..244]).is_err());
    }
}
