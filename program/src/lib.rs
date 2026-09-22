//! `pump_copy_executor` — the on-chain executor of the pump.fun copy-trading system.
//!
//! Binding spec: `program/SPEC_CORE.md` (2026-09-17).  Three instructions, no state, no
//! PDAs, no signer seeds, no config accounts, never panics:
//!
//! | opcode | name            | what only on-chain code can answer at execution time     |
//! |--------|-----------------|----------------------------------------------------------|
//! | `0x01` | `guard`         | is it still slot ≤ deadline, and does the tracked wallet still hold ≥ N? (no CPI) |
//! | `0x02` | `sell_keep`     | sell all but `tokens_to_keep` on the bonding curve, whatever the balance is now |
//! | `0x03` | `sell_keep_amm` | the same keep semantics on PumpSwap, for a migrated position |
//!
//! `0x02` and `0x03` read the balance at execution, so the next sale can be built and
//! sent blind, before our own fill is confirmed by the processed stream.
//!
//! Invariants (SPEC_CORE §2): no path can panic — no `unwrap`, no `expect`, no indexing
//! that can panic, `overflow-checks = true` and `checked_sub` on the only subtraction;
//! our own code writes no account and moves no lamports; no heap; no logging; the success
//! path issues no syscall besides `sol_get_sysvar` (0x01) and `sol_invoke_signed_c`
//! (0x02 / 0x03); every `Err` is a `Custom` code from `error::ExecError`.

#![cfg_attr(not(test), no_std)]

pub mod error;
pub mod guard;
pub mod sell_keep;
pub mod sell_keep_amm;
pub mod token;

use pinocchio::{
    account::AccountView,
    address::Address,
    cpi::invoke_with_bounds,
    error::ProgramResult,
    instruction::{InstructionAccount, InstructionView},
    no_allocator, nostd_panic_handler, program_entrypoint,
};

use crate::error::ExecError;

/// pump.fun bonding curve — `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`.
pub const PUMP: Address = Address::new_from_array([
    1, 86, 224, 246, 147, 102, 90, 207, 68, 219, 21, 104, 191, 23, 91, 170, 81, 137, 203, 151, 245,
    210, 255, 59, 101, 93, 43, 182, 253, 109, 24, 176,
]);

/// PumpSwap (the AMM) — `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`.
pub const PAMM: Address = Address::new_from_array([
    12, 20, 222, 252, 130, 94, 198, 118, 148, 37, 8, 24, 187, 101, 64, 101, 244, 41, 141, 49, 86,
    213, 113, 180, 212, 248, 9, 12, 24, 233, 168, 99,
]);

/// `sha256("global:sell")[..8]` = `33e685a4017f83ad`.  One constant serves BOTH CPI
/// targets: it is the bonding curve's `sell` discriminator and PumpSwap's alike, and both
/// take two `u64 LE` arguments in the same positions.
pub const SELL_DISCRIMINATOR: [u8; 8] = [51, 230, 133, 164, 1, 127, 131, 173];

/// How far ahead of the current slot a `guard` deadline may sit, in slots.
pub const MAX_DEADLINE_HORIZON: u64 = 64;

/// The largest account list we forward to a CPI: a cashback PumpSwap sell carries 26,
/// plus 2 of headroom.  ≤ `MAX_STATIC_CPI_ACCOUNTS` (64).
pub const MAX_FWD: usize = 28;

/// How many accounts the entrypoint deserialises.  Accounts beyond this are silently
/// dropped by pinocchio, so it must stay STRICTLY above [`MAX_FWD`]: that way a list too
/// long to forward still reaches us intact and returns `TooManyAccounts` instead of being
/// truncated to 28 and forwarded (review_core_bytes.md S16).
pub const ENTRYPOINT_MAX_ACCOUNTS: usize = 32;
const _: () = assert!(MAX_FWD < ENTRYPOINT_MAX_ACCOUNTS);
/// `invoke_with_bounds` const-asserts this itself; failing here names the reason.
const _: () = assert!(MAX_FWD <= 64, "MAX_FWD exceeds MAX_STATIC_CPI_ACCOUNTS");

/// Every instruction's data is exactly this long: opcode + two `u64 LE` fields.
pub const DATA_LEN: usize = 17;

program_entrypoint!(process_instruction, { ENTRYPOINT_MAX_ACCOUNTS });
no_allocator!();
nostd_panic_handler!();

/// Dispatch — SPEC_CORE §2.
///
/// `data[0]` is the opcode; empty data is `BadDataLength`, an opcode outside
/// {0x01, 0x02, 0x03} is `UnknownOpcode`, and any length other than 17 is
/// `BadDataLength`.  `#[inline(never)]` keeps the handler out of the entrypoint's stack
/// frame.
#[inline(never)]
pub fn process_instruction(
    _program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let opcode = *data.first().ok_or(ExecError::BadDataLength)?;
    if opcode == 0 || opcode > 0x03 {
        return Err(ExecError::UnknownOpcode.into());
    }
    if data.len() != DATA_LEN {
        return Err(ExecError::BadDataLength.into());
    }
    match opcode {
        0x01 => guard::guard(accounts, data),
        0x02 => sell_keep::sell_keep(accounts, data),
        0x03 => sell_keep_amm::sell_keep_amm(accounts, data),
        // Unreachable: the opcode was range-checked above.  Returning beats panicking.
        _ => Err(ExecError::UnknownOpcode.into()),
    }
}

/// Reads a little-endian `u64` at `data[off..off + 8]` without a panicking index.
pub(crate) fn u64_at(data: &[u8], off: usize) -> Result<u64, ExecError> {
    let end = off.checked_add(8).ok_or(ExecError::BadDataLength)?;
    let bytes = data.get(off..end).ok_or(ExecError::BadDataLength)?;
    let value: [u8; 8] = bytes.try_into().map_err(|_| ExecError::BadDataLength)?;
    Ok(u64::from_le_bytes(value))
}

/// `amount − tokens_to_keep` — the only subtraction in the program (SPEC_CORE §4 S7,
/// §5 A8).  A keep at or above the balance leaves nothing to sell: that is a duplicate
/// copy of a sale that already landed, not an error the bot should stop on.
pub(crate) fn sell_amount(amount: u64, tokens_to_keep: u64) -> Result<u64, ExecError> {
    match amount.checked_sub(tokens_to_keep) {
        Some(0) | None => Err(ExecError::NothingToSell),
        Some(n) => Ok(n),
    }
}

/// The 24-byte `sell` payload: discriminator ‖ `amount` LE ‖ `min_out` LE.
pub(crate) fn sell_ix_data(amount: u64, min_out: u64) -> [u8; 24] {
    let mut payload = [0u8; 24];
    let amount = amount.to_le_bytes();
    let min_out = min_out.to_le_bytes();
    for (dst, src) in payload
        .iter_mut()
        .zip(SELL_DISCRIMINATOR.iter().chain(amount.iter()).chain(min_out.iter()))
    {
        *dst = *src;
    }
    payload
}

/// Forwards **every** account it received, verbatim and in order, to `target`'s `sell`
/// (SPEC_CORE §4 S8, §5 A9).
///
/// `InstructionAccount::from(&AccountView)` copies the transaction's own writable/signer
/// flags, which is what a verbatim forward means; the runtime forbids escalation beyond
/// what the caller itself holds.  No signer seeds: the program signs for nothing.
///
/// Every `Ref` taken by the classifier is already dropped by the time this runs, so the
/// borrow check inside `invoke_with_bounds` cannot fail.
pub(crate) fn invoke_sell<'a>(
    target: &'a Address,
    accounts: &'a [AccountView],
    amount: u64,
    min_out: u64,
) -> ProgramResult {
    let count = accounts.len();
    // The callers already returned 204; this repeat makes truncation impossible.
    if count > MAX_FWD {
        return Err(ExecError::TooManyAccounts.into());
    }
    let payload = sell_ix_data(amount, min_out);

    let mut metas: [InstructionAccount; MAX_FWD] =
        core::array::from_fn(|_| InstructionAccount::readonly(target));
    for (slot, account) in metas.iter_mut().zip(accounts.iter()) {
        *slot = InstructionAccount::from(account);
    }
    let metas = metas.get(..count).ok_or(ExecError::TooManyAccounts)?;

    let instruction = InstructionView {
        program_id: target,
        accounts: metas,
        data: &payload,
    };
    invoke_with_bounds::<MAX_FWD, AccountView>(&instruction, accounts)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use pinocchio::error::ProgramError;

    /// Minimal base58 decoder, tests only, so the embedded 32-byte constants are pinned
    /// against the strings the spec names without a runtime dependency.
    pub(crate) fn bs58_decode(s: &str) -> [u8; 32] {
        const ALPHABET: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
        let mut out = [0u8; 32];
        for c in s.bytes() {
            let value = ALPHABET.iter().position(|&a| a == c).expect("base58 char") as u32;
            let mut carry = value;
            for byte in out.iter_mut().rev() {
                let x = (*byte as u32) * 58 + carry;
                *byte = (x & 0xff) as u8;
                carry = x >> 8;
            }
            assert_eq!(carry, 0, "base58 string does not fit in 32 bytes");
        }
        out
    }

    fn custom(e: ExecError) -> ProgramError {
        ProgramError::Custom(e as u32)
    }

    /// 17 bytes: opcode, then two little-endian u64s.
    fn data(opcode: u8, a: u64, b: u64) -> [u8; 17] {
        let mut d = [0u8; 17];
        d[0] = opcode;
        d[1..9].copy_from_slice(&a.to_le_bytes());
        d[9..17].copy_from_slice(&b.to_le_bytes());
        d
    }

    #[test]
    fn program_ids_decode_from_base58() {
        assert_eq!(
            PUMP.as_array(),
            &bs58_decode("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P")
        );
        assert_eq!(
            PAMM.as_array(),
            &bs58_decode("pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA")
        );
    }

    /// `33e685a4017f83ad`, the discriminator of both `pump.sell` and `PumpSwap.sell`.
    #[test]
    fn sell_discriminator_is_the_documented_bytes() {
        assert_eq!(
            SELL_DISCRIMINATOR,
            [0x33, 0xe6, 0x85, 0xa4, 0x01, 0x7f, 0x83, 0xad]
        );
    }

    /// The two bounds above are compile-time asserts; these pin the numbers themselves.
    #[test]
    fn bounds_are_consistent() {
        assert_eq!(MAX_FWD, 28);
        assert_eq!(ENTRYPOINT_MAX_ACCOUNTS, 32);
        assert_eq!(DATA_LEN, 17);
        assert_eq!(MAX_DEADLINE_HORIZON, 64);
    }

    #[test]
    fn empty_data_is_bad_length() {
        let r = process_instruction(&PUMP, &mut [], &[]);
        assert_eq!(r, Err(custom(ExecError::BadDataLength)));
    }

    #[test]
    fn unknown_opcodes_are_rejected_before_the_length_check() {
        for opcode in [0x00u8, 0x04, 0x07, 0x1c, 0xff] {
            // A bare opcode byte...
            assert_eq!(
                process_instruction(&PUMP, &mut [], &[opcode]),
                Err(custom(ExecError::UnknownOpcode)),
                "{opcode:#04x}"
            );
            // ... and a full-length body.
            assert_eq!(
                process_instruction(&PUMP, &mut [], &data(opcode, 1, 2)),
                Err(custom(ExecError::UnknownOpcode)),
                "{opcode:#04x}"
            );
        }
    }

    #[test]
    fn wrong_lengths_are_rejected_for_every_opcode() {
        for opcode in [0x01u8, 0x02, 0x03] {
            let full = data(opcode, 1, 2);
            for len in [1usize, 9, 16, 18, 24] {
                let mut buf = full.to_vec();
                buf.resize(len, 0);
                assert_eq!(
                    process_instruction(&PUMP, &mut [], &buf),
                    Err(custom(ExecError::BadDataLength)),
                    "{opcode:#04x}/{len}"
                );
            }
        }
    }

    /// With 17 bytes the dispatcher reaches the handler.  The two sells report their
    /// missing accounts; `guard` reaches the Clock syscall, which does not exist off
    /// chain, so it answers `UnsupportedSysvar` — that is the proof it was reached.
    #[test]
    fn full_length_data_reaches_each_handler() {
        assert_eq!(
            process_instruction(&PUMP, &mut [], &data(0x02, 0, 0)),
            Err(custom(ExecError::NotEnoughAccounts))
        );
        assert_eq!(
            process_instruction(&PUMP, &mut [], &data(0x03, 0, 0)),
            Err(custom(ExecError::NotEnoughAccounts))
        );
        assert_eq!(
            process_instruction(&PUMP, &mut [], &data(0x01, 0, 0)),
            Err(ProgramError::UnsupportedSysvar)
        );
    }

    #[test]
    fn fields_are_little_endian_at_1_and_9() {
        let d = data(0x02, 0x0102_0304_0506_0708, u64::MAX);
        assert_eq!(u64_at(&d, 1), Ok(0x0102_0304_0506_0708));
        assert_eq!(u64_at(&d, 9), Ok(u64::MAX));
        // Out of range never panics.
        assert_eq!(u64_at(&d, 10), Err(ExecError::BadDataLength));
        assert_eq!(u64_at(&d, usize::MAX), Err(ExecError::BadDataLength));
        assert_eq!(u64_at(&[], 1), Err(ExecError::BadDataLength));
    }

    #[test]
    fn sell_amount_is_checked() {
        assert_eq!(sell_amount(100, 0), Ok(100));
        assert_eq!(sell_amount(100, 1), Ok(99));
        assert_eq!(sell_amount(100, 99), Ok(1));
        // keep == amount and keep > amount both mean "nothing to sell".
        assert_eq!(sell_amount(100, 100), Err(ExecError::NothingToSell));
        assert_eq!(sell_amount(100, 101), Err(ExecError::NothingToSell));
        assert_eq!(sell_amount(0, 0), Err(ExecError::NothingToSell));
        assert_eq!(sell_amount(0, u64::MAX), Err(ExecError::NothingToSell));
        assert_eq!(sell_amount(u64::MAX, 0), Ok(u64::MAX));
        assert_eq!(sell_amount(u64::MAX, u64::MAX), Err(ExecError::NothingToSell));
        assert_eq!(sell_amount(u64::MAX, u64::MAX - 1), Ok(1));
    }

    #[test]
    fn cpi_payload_is_24_bytes_in_the_documented_order() {
        let payload = sell_ix_data(1, 2);
        assert_eq!(payload.len(), 24);
        assert_eq!(&payload[0..8], &SELL_DISCRIMINATOR);
        assert_eq!(&payload[8..16], &1u64.to_le_bytes());
        assert_eq!(&payload[16..24], &2u64.to_le_bytes());

        // The exact bytes of his landed sell `HpmYdFGd…`: amount 0x000001d4b3848e61,
        // min_sol_output 0.
        let payload = sell_ix_data(0x0000_01d4_b384_8e61, 0);
        let mut expected = [0u8; 24];
        expected[0..8].copy_from_slice(&SELL_DISCRIMINATOR);
        expected[8..16].copy_from_slice(&0x0000_01d4_b384_8e61u64.to_le_bytes());
        assert_eq!(payload, expected);
        assert_eq!(
            payload,
            [
                0x33, 0xe6, 0x85, 0xa4, 0x01, 0x7f, 0x83, 0xad, 0x61, 0x8e, 0x84, 0xb3, 0xd4, 0x01,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            ]
        );

        // Extremes carry through unchanged.
        let payload = sell_ix_data(u64::MAX, u64::MAX);
        assert_eq!(&payload[8..24], &[0xffu8; 16]);
    }
}
