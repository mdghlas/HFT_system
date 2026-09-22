//! Mint-extension refusals (bot/SPEC.md §4.4; `bot/facts/terminals.md` §6; layout
//! `program/facts/token_layout.md:64-108`): the mint bytes are not in any frame; the RPC side
//! task (step 3) fetches each mint once on first sight and caches `{owner, refused, checked_slot}`.
//! This module holds the pure check and the cache; nothing here runs on the hot path.
//!
//! A pump mint is 82 bytes without extensions; a longer Token-2022 mint has zero padding to
//! byte 165, `AccountType` at 165 = 1 (Mint), then TLV entries from 166: `type u16 LE, length
//! u16 LE, value`; type 0 ends the list.  Refused types: `TransferFeeConfig` (1),
//! `DefaultAccountState` (6) with value byte ≠ 1 (Initialized) [open: the Frozen encoding],
//! `NonTransferable` (9), `CpiGuard` (11), `PermanentDelegate` (12), `TransferHook` (14).

use std::collections::HashMap;

use solana_pubkey::Pubkey;

use crate::wire::TOKEN22;

/// Mint length without extensions.
pub const MINT_BASE_LEN: usize = 82;
/// `AccountType` byte offset and the TLV start.
pub const ACCOUNT_TYPE_OFFSET: usize = 165;
pub const TLV_START: usize = 166;
pub const ACCOUNT_TYPE_MINT: u8 = 1;

pub const EXT_TRANSFER_FEE_CONFIG: u16 = 1;
pub const EXT_DEFAULT_ACCOUNT_STATE: u16 = 6;
pub const EXT_NON_TRANSFERABLE: u16 = 9;
pub const EXT_CPI_GUARD: u16 = 11;
pub const EXT_PERMANENT_DELEGATE: u16 = 12;
pub const EXT_TRANSFER_HOOK: u16 = 14;
/// The two extensions a normal pump mint carries (`token_layout.md:123-124`).
pub const EXT_METADATA_POINTER: u16 = 18;
pub const EXT_TOKEN_METADATA: u16 = 19;
/// `DefaultAccountState` value `Initialized` (`wire::layout::STATE_INITIALIZED`).
pub const ACCOUNT_STATE_INITIALIZED: u8 = 1;

/// The cached verdict on one mint.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MintCheck {
    /// the mint account's owner = the token program to pass (`terminals.md:299`)
    pub owner: Pubkey,
    pub refused: bool,
    /// every extension type found, in order
    pub extensions: Vec<u16>,
    /// the refused ones
    pub refused_by: Vec<u16>,
    pub checked_slot: u64,
    /// the TLV could not be walked (torn entry): treated as refused, fail-closed
    pub malformed: bool,
}

/// Decides from the account's owner and data.
pub fn check_mint(owner: &Pubkey, data: &[u8], checked_slot: u64) -> MintCheck {
    let mut out = MintCheck { owner: *owner, refused: false, extensions: Vec::new(), refused_by: Vec::new(), checked_slot, malformed: false };
    if *owner != TOKEN22 || data.len() <= ACCOUNT_TYPE_OFFSET {
        return out;
    }
    if data[ACCOUNT_TYPE_OFFSET] != ACCOUNT_TYPE_MINT {
        out.malformed = true;
        out.refused = true;
        return out;
    }
    let mut o = TLV_START;
    // a list that ends without a type-0 terminator is complete (padding is optional)
    while let Some(head) = data.get(o..o + 4) {
        let ty = u16::from_le_bytes([head[0], head[1]]);
        let len = u16::from_le_bytes([head[2], head[3]]) as usize;
        if ty == 0 {
            break;
        }
        let Some(value) = data.get(o + 4..o + 4 + len) else {
            out.malformed = true;
            out.refused = true;
            break;
        };
        out.extensions.push(ty);
        let refuse = match ty {
            EXT_TRANSFER_FEE_CONFIG | EXT_NON_TRANSFERABLE | EXT_CPI_GUARD | EXT_PERMANENT_DELEGATE | EXT_TRANSFER_HOOK => true,
            EXT_DEFAULT_ACCOUNT_STATE => value.first().is_none_or(|v| *v != ACCOUNT_STATE_INITIALIZED),
            _ => false,
        };
        if refuse {
            out.refused = true;
            out.refused_by.push(ty);
        }
        o += 4 + len;
    }
    out
}

/// The cache the decision engine reads (`Skip(MintUnchecked)` when absent, `MintRefused` when
/// refused); launches are inserted without a fetch (`create_v2` → TOKEN22, refused = false).
#[derive(Debug, Default)]
pub struct MintCache {
    map: HashMap<Pubkey, MintCheck>,
    pub fetches: u64,
    pub misses: u64,
}

impl MintCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, mint: &Pubkey) -> Option<&MintCheck> {
        self.map.get(mint)
    }

    /// A fetched account.
    pub fn insert_from_account(&mut self, mint: Pubkey, owner: &Pubkey, data: &[u8], slot: u64) -> &MintCheck {
        self.fetches += 1;
        let c = check_mint(owner, data, slot);
        self.map.entry(mint).or_insert(c)
    }

    /// A launch: the token program is fixed by the instruction, no fetch (`terminals.md:299-301`).
    pub fn insert_launch(&mut self, mint: Pubkey, token_program: Pubkey, slot: u64) {
        self.map.entry(mint).or_insert(MintCheck { owner: token_program, refused: false, extensions: Vec::new(), refused_by: Vec::new(), checked_slot: slot, malformed: false });
    }

    /// Counts a miss (a trigger on an unchecked mint) — the §13 `MintUnchecked` rate.
    pub fn note_miss(&mut self) {
        self.misses += 1;
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::TOKEN;

    fn mint_with(exts: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut d = vec![0u8; ACCOUNT_TYPE_OFFSET];
        d.push(ACCOUNT_TYPE_MINT);
        for (ty, v) in exts {
            d.extend_from_slice(&ty.to_le_bytes());
            d.extend_from_slice(&(v.len() as u16).to_le_bytes());
            d.extend_from_slice(v);
        }
        d
    }

    #[test]
    fn extension_refusals() {
        let k = Pubkey::new_from_array([1; 32]);
        // a plain 82-byte mint, and a legacy-token mint of any length: never refused
        assert!(!check_mint(&TOKEN22, &[0u8; MINT_BASE_LEN], 1).refused);
        assert!(!check_mint(&TOKEN, &mint_with(&[(EXT_TRANSFER_FEE_CONFIG, vec![0; 108])]), 1).refused);
        // the normal pump pair
        let normal = mint_with(&[(EXT_METADATA_POINTER, vec![0; 64]), (EXT_TOKEN_METADATA, vec![7; 40])]);
        let c = check_mint(&TOKEN22, &normal, 5);
        assert!(!c.refused);
        assert_eq!(c.extensions, vec![18, 19]);
        assert_eq!(c.checked_slot, 5);
        // each refused type
        for ty in [EXT_TRANSFER_FEE_CONFIG, EXT_NON_TRANSFERABLE, EXT_CPI_GUARD, EXT_PERMANENT_DELEGATE, EXT_TRANSFER_HOOK] {
            let c = check_mint(&TOKEN22, &mint_with(&[(EXT_METADATA_POINTER, vec![0; 64]), (ty, vec![0; 4])]), 1);
            assert!(c.refused, "type {ty}");
            assert_eq!(c.refused_by, vec![ty]);
        }
        // DefaultAccountState: Initialized (1) passes, anything else refuses
        assert!(!check_mint(&TOKEN22, &mint_with(&[(EXT_DEFAULT_ACCOUNT_STATE, vec![1])]), 1).refused);
        assert!(check_mint(&TOKEN22, &mint_with(&[(EXT_DEFAULT_ACCOUNT_STATE, vec![2])]), 1).refused);
        assert!(check_mint(&TOKEN22, &mint_with(&[(EXT_DEFAULT_ACCOUNT_STATE, vec![])]), 1).refused);
        // a torn entry is fail-closed
        let mut torn = mint_with(&[(EXT_METADATA_POINTER, vec![0; 64])]);
        torn.truncate(TLV_START + 10);
        let c = check_mint(&TOKEN22, &torn, 1);
        assert!(c.refused && c.malformed);
        // a wrong account type is fail-closed
        let mut bad = normal.clone();
        bad[ACCOUNT_TYPE_OFFSET] = 2;
        assert!(check_mint(&TOKEN22, &bad, 1).malformed);
        // the cache
        let mut cache = MintCache::new();
        assert!(cache.get(&k).is_none());
        cache.insert_from_account(k, &TOKEN22, &normal, 9);
        assert_eq!(cache.get(&k).map(|c| c.refused), Some(false));
        cache.insert_launch(Pubkey::new_from_array([2; 32]), TOKEN22, 10);
        assert_eq!(cache.len(), 2);
        cache.note_miss();
        assert_eq!((cache.fetches, cache.misses), (1, 1));
    }
}
