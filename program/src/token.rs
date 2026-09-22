//! The token-account classifier shared by all three instructions.
//!
//! SPEC_CORE §2 ("Token-account classifier"), facts/token_layout.md §2–§6.
//!
//! The rule, first match wins:
//!
//! | result      | condition                                                                   |
//! |-------------|-----------------------------------------------------------------------------|
//! | `Absent`    | `lamports == 0 && data_len == 0` — never created, or closed                 |
//! | `Bad`       | owner ∉ {TOKEN, TOKEN22}; `len < 165`; legacy and `len != 165`;             |
//! |             | Token-2022 and (`len == 355` or (`len > 165` and `data[165] != 2`))        |
//! | `Bad`       | `data[0..32] != mint`, `data[32..64] != owner`, `data[108] == 0` or `> 2`   |
//! | `Frozen`    | `data[108] == 2`                                                            |
//! | `Ok(amount)`| `data[108] == 1`; `amount = u64 LE at data[64..72]`                          |
//!
//! `Absent` is the only benign non-`Ok` outcome; `Bad` always means a bot-side template
//! or index bug; `Frozen` means the mint authority froze the account.  Each instruction
//! maps the three to its own error code so the bot never guesses "race" from "bug".

use pinocchio::{
    account::AccountView,
    address::{address_eq, Address},
};

/// SPL Token (legacy) — `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA`.
pub const TOKEN: Address = Address::new_from_array([
    6, 221, 246, 225, 215, 101, 161, 147, 217, 203, 225, 70, 206, 235, 121, 172, 28, 180, 133, 237,
    95, 91, 55, 145, 58, 140, 245, 133, 126, 255, 0, 169,
]);

/// Token-2022 — `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb`.
pub const TOKEN22: Address = Address::new_from_array([
    6, 221, 246, 225, 238, 117, 143, 222, 24, 66, 93, 188, 228, 108, 205, 218, 182, 26, 252, 77,
    131, 185, 13, 39, 254, 189, 249, 40, 216, 161, 139, 252,
]);

/// Wrapped SOL — `So11111111111111111111111111111111111111112`.
pub const WSOL: Address = Address::new_from_array([
    6, 155, 136, 87, 254, 171, 129, 132, 251, 104, 127, 99, 70, 24, 192, 53, 218, 196, 57, 220, 26,
    235, 59, 85, 152, 160, 240, 0, 0, 0, 0, 1,
]);

/// Byte offsets inside a token account (facts/token_layout.md §2).
const OFF_MINT: usize = 0;
const OFF_OWNER: usize = 32;
const OFF_AMOUNT: usize = 64;
const OFF_DELEGATE: usize = 72;
const OFF_STATE: usize = 108;
/// Token-2022 writes `AccountType` here whenever the account is longer than the base.
const OFF_ACCOUNT_TYPE: usize = 165;

/// `Account::LEN` — the base layout, identical for both token programs.
const BASE_LEN: usize = 165;
/// `Multisig::LEN` — never extensible, never a token account.
const MULTISIG_LEN: usize = 355;

/// `AccountType::Account`.
const ACCOUNT_TYPE_ACCOUNT: u8 = 2;
/// `AccountState::Initialized`.
const STATE_INITIALIZED: u8 = 1;
/// `AccountState::Frozen`.
const STATE_FROZEN: u8 = 2;

/// Everything [`classify`] can return other than a balance.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    /// lamports 0 AND data_len 0 — never created, or closed (both token programs leave
    /// lamports 0 / data_len 0 / owner System, and a never-created address loads the same).
    Absent,
    /// Not an initialised token account of the expected mint and owner.
    Bad,
    /// Initialised, of the right mint and owner, but frozen.
    Frozen,
}

/// Classifies `a` as the token account of `expected_mint` held by `expected_owner`,
/// returning its balance.  Reads nothing else and writes nothing.
///
/// The `Ref` taken here is dropped before the function returns, so no borrow is ever
/// alive across a CPI.
pub fn classify(
    a: &AccountView,
    expected_mint: &Address,
    expected_owner: &Address,
) -> Result<u64, Class> {
    // `try_borrow` can only fail if the account is already mutably borrowed; this program
    // never takes a mutable borrow, so the arm is unreachable — and `Bad` is the safe
    // answer if it ever were not.
    let data = a.try_borrow().map_err(|_| Class::Bad)?;
    classify_parts(a.lamports(), a.owner(), &data, expected_mint, expected_owner)
}

/// The whole classifier decision on plain bytes — the host-testable half of [`classify`].
pub fn classify_parts(
    lamports: u64,
    owner_program: &Address,
    data: &[u8],
    expected_mint: &Address,
    expected_owner: &Address,
) -> Result<u64, Class> {
    if lamports == 0 && data.is_empty() {
        return Err(Class::Absent);
    }

    let legacy = address_eq(owner_program, &TOKEN);
    if !legacy && !address_eq(owner_program, &TOKEN22) {
        return Err(Class::Bad);
    }

    let len = data.len();
    if len < BASE_LEN {
        return Err(Class::Bad);
    }
    if legacy {
        // The legacy program's `Pack::unpack` demands EXACTLY 165 bytes.
        if len != BASE_LEN {
            return Err(Class::Bad);
        }
    } else {
        // Token-2022: a Multisig is 355 bytes and is never extensible; anything longer
        // than the base carries `AccountType` at byte 165 and must say `Account`.
        if len == MULTISIG_LEN {
            return Err(Class::Bad);
        }
        if len > BASE_LEN && data.get(OFF_ACCOUNT_TYPE) != Some(&ACCOUNT_TYPE_ACCOUNT) {
            return Err(Class::Bad);
        }
    }

    let want_mint: &[u8] = expected_mint.as_ref();
    let want_owner: &[u8] = expected_owner.as_ref();
    if data.get(OFF_MINT..OFF_OWNER) != Some(want_mint) {
        return Err(Class::Bad);
    }
    if data.get(OFF_OWNER..OFF_AMOUNT) != Some(want_owner) {
        return Err(Class::Bad);
    }

    match data.get(OFF_STATE) {
        Some(&STATE_INITIALIZED) => {}
        Some(&STATE_FROZEN) => return Err(Class::Frozen),
        // 0 = uninitialised, > 2 = invalid, None = unreachable (len >= 165).
        _ => return Err(Class::Bad),
    }

    let bytes = data.get(OFF_AMOUNT..OFF_DELEGATE).ok_or(Class::Bad)?;
    let amount: [u8; 8] = bytes.try_into().map_err(|_| Class::Bad)?;
    Ok(u64::from_le_bytes(amount))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINT: Address = Address::new_from_array([7u8; 32]);
    const OWNER: Address = Address::new_from_array([9u8; 32]);
    const OTHER: Address = Address::new_from_array([5u8; 32]);
    const SYSTEM: Address = Address::new_from_array([0u8; 32]);

    /// A synthetic token-account body: `len` bytes, the given mint/owner/amount/state,
    /// and `AccountType` at byte 165 when the buffer is long enough to have one.
    fn body(len: usize, mint: &Address, owner: &Address, amount: u64, state: u8, ty: u8) -> Vec<u8> {
        let mut b = vec![0u8; len];
        if len >= 165 {
            b[0..32].copy_from_slice(mint.as_ref());
            b[32..64].copy_from_slice(owner.as_ref());
            b[64..72].copy_from_slice(&amount.to_le_bytes());
            b[108] = state;
        }
        if len > 165 {
            b[165] = ty;
        }
        b
    }

    /// A well-formed, initialised account of MINT held by OWNER.
    fn good(len: usize, amount: u64) -> Vec<u8> {
        body(len, &MINT, &OWNER, amount, STATE_INITIALIZED, ACCOUNT_TYPE_ACCOUNT)
    }

    fn classify_t(lamports: u64, prog: &Address, data: &[u8]) -> Result<u64, Class> {
        classify_parts(lamports, prog, data, &MINT, &OWNER)
    }

    #[test]
    fn absent_is_lamports_zero_and_len_zero() {
        assert_eq!(classify_t(0, &SYSTEM, &[]), Err(Class::Absent));
        // Owner is irrelevant to `Absent`: a closed account is owned by System, a
        // never-created one loads with the same default.
        assert_eq!(classify_t(0, &TOKEN, &[]), Err(Class::Absent));
    }

    #[test]
    fn lamports_alone_never_decides() {
        // lamports > 0 but no data: not Absent, and not a token account either.
        assert_eq!(classify_t(1_000, &TOKEN, &[]), Err(Class::Bad));
        assert_eq!(classify_t(1_000, &SYSTEM, &[]), Err(Class::Bad));
        // lamports 0 with a full 165-byte body owned by System: Bad on the owner rule —
        // the classifier deliberately has NO `lamports == 0` rule beyond `Absent`
        // (review_core_bytes.md S4).
        assert_eq!(classify_t(0, &SYSTEM, &good(165, 5)), Err(Class::Bad));
        // ... and the same body owned by the token program still classifies Ok.
        assert_eq!(classify_t(0, &TOKEN, &good(165, 5)), Ok(5));
    }

    #[test]
    fn owner_program_must_be_a_token_program() {
        assert_eq!(classify_t(1, &SYSTEM, &good(165, 1)), Err(Class::Bad));
        assert_eq!(classify_t(1, &OTHER, &good(165, 1)), Err(Class::Bad));
        assert_eq!(classify_t(1, &TOKEN, &good(165, 1)), Ok(1));
        assert_eq!(classify_t(1, &TOKEN22, &good(165, 1)), Ok(1));
    }

    #[test]
    fn lengths_82_164_and_355_are_rejected() {
        for len in [82usize, 164] {
            assert_eq!(classify_t(1, &TOKEN, &good(len, 0)), Err(Class::Bad), "{len}");
            assert_eq!(classify_t(1, &TOKEN22, &good(len, 0)), Err(Class::Bad), "{len}");
        }
        // A Multisig is 355 bytes; it is rejected even though byte 165 could be forged.
        assert_eq!(classify_t(1, &TOKEN22, &good(355, 3)), Err(Class::Bad));
        assert_eq!(classify_t(1, &TOKEN, &good(355, 3)), Err(Class::Bad));
    }

    #[test]
    fn legacy_must_be_exactly_165() {
        assert_eq!(classify_t(1, &TOKEN, &good(165, 42)), Ok(42));
        for len in [166usize, 182, 200] {
            assert_eq!(classify_t(1, &TOKEN, &good(len, 42)), Err(Class::Bad), "{len}");
        }
    }

    #[test]
    fn token2022_extended_needs_account_type_2() {
        for len in [166usize, 182] {
            assert_eq!(classify_t(1, &TOKEN22, &good(len, 77)), Ok(77), "{len}");
            let mint_type = body(len, &MINT, &OWNER, 77, STATE_INITIALIZED, 1);
            assert_eq!(classify_t(1, &TOKEN22, &mint_type), Err(Class::Bad), "{len}");
            let zero_type = body(len, &MINT, &OWNER, 77, STATE_INITIALIZED, 0);
            assert_eq!(classify_t(1, &TOKEN22, &zero_type), Err(Class::Bad), "{len}");
        }
        // Exactly 165 has no AccountType byte at all and is fine for both programs.
        assert_eq!(classify_t(1, &TOKEN22, &good(165, 77)), Ok(77));
    }

    #[test]
    fn mint_and_owner_must_match() {
        let wrong_mint = body(165, &OTHER, &OWNER, 1, STATE_INITIALIZED, 0);
        assert_eq!(classify_t(1, &TOKEN, &wrong_mint), Err(Class::Bad));
        let wrong_owner = body(165, &MINT, &OTHER, 1, STATE_INITIALIZED, 0);
        assert_eq!(classify_t(1, &TOKEN, &wrong_owner), Err(Class::Bad));
        // A one-byte difference in either key is enough.
        let mut near = good(165, 1);
        near[31] ^= 1;
        assert_eq!(classify_t(1, &TOKEN, &near), Err(Class::Bad));
        let mut near = good(165, 1);
        near[63] ^= 1;
        assert_eq!(classify_t(1, &TOKEN, &near), Err(Class::Bad));
    }

    #[test]
    fn state_byte_decides_ok_frozen_bad() {
        for len in [165usize, 182] {
            let prog = if len == 165 { TOKEN } else { TOKEN22 };
            let ok = body(len, &MINT, &OWNER, 11, 1, ACCOUNT_TYPE_ACCOUNT);
            assert_eq!(classify_t(1, &prog, &ok), Ok(11), "{len}");
            let frozen = body(len, &MINT, &OWNER, 11, 2, ACCOUNT_TYPE_ACCOUNT);
            assert_eq!(classify_t(1, &prog, &frozen), Err(Class::Frozen), "{len}");
            for state in [0u8, 3, 255] {
                let bad = body(len, &MINT, &OWNER, 11, state, ACCOUNT_TYPE_ACCOUNT);
                assert_eq!(classify_t(1, &prog, &bad), Err(Class::Bad), "{len}/{state}");
            }
        }
    }

    #[test]
    fn amount_is_little_endian_at_64() {
        for amount in [0u64, 1, 0x0102_0304_0506_0708, u64::MAX] {
            assert_eq!(classify_t(1, &TOKEN, &good(165, amount)), Ok(amount));
            assert_eq!(classify_t(1, &TOKEN22, &good(182, amount)), Ok(amount));
        }
        // The bytes really are read at 64..72 and nowhere else.
        let mut b = good(165, 0);
        b[64] = 0x01;
        b[71] = 0x80;
        assert_eq!(classify_t(1, &TOKEN, &b), Ok(0x8000_0000_0000_0001));
    }

    #[test]
    fn constants_decode_from_base58() {
        assert_eq!(
            TOKEN.as_array(),
            &crate::tests::bs58_decode("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA")
        );
        assert_eq!(
            TOKEN22.as_array(),
            &crate::tests::bs58_decode("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb")
        );
        assert_eq!(
            WSOL.as_array(),
            &crate::tests::bs58_decode("So11111111111111111111111111111111111111112")
        );
    }
}
