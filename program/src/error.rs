//! The program's error codes — SPEC_CORE §2, table "Error codes".
//!
//! Every `Err` this program returns is a `ProgramError::Custom(code)` with a code from
//! this table.  201–226 collides with nothing that can reach the bot (pump 6000–6093,
//! PumpSwap 6000–6073, Anchor 100–103 / 2xxx / 3xxx, System and SPL Token small codes).
//! Code 0 is deliberately unused: `Custom(0)` has the special wire value `1 << 32`.
//!
//! The bot keys on (template, instruction index, code) — never on the code alone.

use pinocchio::error::ProgramError;

/// One code per failure the program can return.  The discriminants ARE the wire values.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExecError {
    /// 201 — instruction data empty, or its length is not 17.  Template bug.
    BadDataLength = 201,
    /// 202 — `data[0]` is not one of 0x01, 0x02, 0x03.  Template bug.
    UnknownOpcode = 202,
    /// 203 — too few accounts: guard with `tracked_min > 0` < 3, `sell_keep` < 14,
    /// `sell_keep_amm` < 21.  Template bug.
    NotEnoughAccounts = 203,
    /// 204 — more than [`crate::MAX_FWD`] accounts to forward.  Template bug, or the
    /// venue grew past 28 accounts.
    TooManyAccounts = 204,
    /// 211 — `clock.slot > deadline_slot`.  Benign, terminal for this copy.
    DeadlinePassed = 211,
    /// 212 — the tracked wallet's token account is absent, or holds < `tracked_min`.
    /// Benign, terminal for this copy.
    TrackedNotHolding = 212,
    /// 213 — the classifier said `Bad`, or (on a sell) the token account's owner program
    /// is not the token program the instruction forwards.  Persistent bug: stop, alarm.
    BadTokenAccount = 213,
    /// 214 — our token account has lamports 0 and data_len 0.  Benign: reconcile.
    TokenAccountAbsent = 214,
    /// 215 — `data[108] == 2`, the mint authority froze the account.  Persistent: alarm.
    TokenAccountFrozen = 215,
    /// 216 — `deadline_slot > clock.slot + 64`.  Template bug.
    DeadlineTooFar = 216,
    /// 221 — `sell_keep` account 11 is not the pump.fun program.  Template bug.
    WrongPumpProgram = 221,
    /// 222 — the user account is not a transaction signer.  Template bug.
    MissingSignature = 222,
    /// 223 — `tokens_to_keep >= amount`: nothing to sell.  Benign: reconcile.
    NothingToSell = 223,
    /// 224 — `sell_keep_amm` account 16 is not the PumpSwap program.  Template bug.
    WrongAmmProgram = 224,
    /// 225 — `sell_keep_amm` account 3 (`base_mint`) is WSOL: an INVERTED pool, on which
    /// `sell` would spend our SOL to buy the token.  Stop the lane, alarm, no further
    /// send of any kind.
    BaseMintIsWsol = 225,
    /// 226 — `sell_keep_amm` account 4 (`quote_mint`) is not WSOL: a USDC- or
    /// token-quoted pool, whose payout is not SOL and whose floor we never priced.
    /// Stop the lane, alarm, no further send of any kind.
    QuoteMintNotWsol = 226,
}

impl From<ExecError> for ProgramError {
    #[inline(always)]
    fn from(e: ExecError) -> Self {
        ProgramError::Custom(e as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every code is exactly the number in SPEC_CORE §2's table, and reaches the wire as
    /// `Custom(n)`.
    #[test]
    fn codes_match_the_spec_table() {
        let table = [
            (ExecError::BadDataLength, 201u32),
            (ExecError::UnknownOpcode, 202),
            (ExecError::NotEnoughAccounts, 203),
            (ExecError::TooManyAccounts, 204),
            (ExecError::DeadlinePassed, 211),
            (ExecError::TrackedNotHolding, 212),
            (ExecError::BadTokenAccount, 213),
            (ExecError::TokenAccountAbsent, 214),
            (ExecError::TokenAccountFrozen, 215),
            (ExecError::DeadlineTooFar, 216),
            (ExecError::WrongPumpProgram, 221),
            (ExecError::MissingSignature, 222),
            (ExecError::NothingToSell, 223),
            (ExecError::WrongAmmProgram, 224),
            (ExecError::BaseMintIsWsol, 225),
            (ExecError::QuoteMintNotWsol, 226),
        ];
        assert_eq!(table.len(), 16);
        for (err, code) in table {
            assert_eq!(err as u32, code);
            assert_eq!(ProgramError::from(err), ProgramError::Custom(code));
        }
    }

    /// No two codes share a number, and none is 0 (whose wire value is `1 << 32`).
    #[test]
    fn codes_are_distinct_and_non_zero() {
        let codes = [
            201u32, 202, 203, 204, 211, 212, 213, 214, 215, 216, 221, 222, 223, 224, 225, 226,
        ];
        for (i, a) in codes.iter().enumerate() {
            assert_ne!(*a, 0);
            for b in codes.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
        }
    }
}
