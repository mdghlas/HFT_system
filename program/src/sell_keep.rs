//! `0x02 sell_keep` — the bonding-curve sell.  SPEC_CORE §4.
//!
//! Data, exactly 17 bytes: `[0] = 0x02`, `[1..9] tokens_to_keep` u64 LE (0 = sell
//! everything), `[9..17] min_sol_out` u64 LE, forwarded verbatim as pump's
//! `min_sol_output`.  Pump compares that floor against the NET payout, after protocol and
//! creator fees; the program enforces no floor of its own — that is a bot builder assert.
//!
//! Accounts: the LIVE pump.fun `sell` list, in pump's order, with pump's flags, nothing of
//! ours in front.  The IDL names 14; the live instruction carries 16 (`… bonding_curve_v2,
//! buyback_fee_recipient`) or 17 on a cashback coin (`… user_volume_accumulator,
//! bonding_curve_v2, buyback_fee_recipient`).  The program reads only these:
//!
//! | # | account            | why                                                    |
//! |---|--------------------|--------------------------------------------------------|
//! | 2 | `mint`             | the mint the token account must be of                  |
//! | 5 | `associated_user`  | OUR token account — the balance to sell                |
//! | 6 | `user`             | our hot key; must be the token account's owner and sign |
//! | 9 | `token_program`    | must own the token account (`sell` swaps buy's 8 / 9)  |
//! | 11| `program`          | must be pump.fun: it is the CPI target                 |
//!
//! Everything else is forwarded untouched.  There is no post-check and no `CloseAccount`
//! inside: pump enforces `min_sol_output` itself and a CPI error aborts the whole
//! transaction, so any check of ours could only run in a state pump already accepted —
//! and re-deriving pump's fee schedule is exactly the mistake that would break the day a
//! fee tier is added.  The `CloseAccount` is a top-level instruction the bot appends when
//! `tokens_to_keep == 0`.

use pinocchio::{
    account::AccountView,
    address::address_eq,
    error::ProgramResult,
};

use crate::{
    error::ExecError,
    invoke_sell, sell_amount,
    token::{classify, Class},
    u64_at, MAX_FWD, PUMP,
};

const I_MINT: usize = 2;
const I_ASSOCIATED_USER: usize = 5;
const I_USER: usize = 6;
const I_TOKEN_PROGRAM: usize = 9;
const I_PROGRAM: usize = 11;

/// pump's own IDL minimum; we read up to index 11.  The live list is 16 or 17.
const MIN_ACCOUNTS: usize = 14;
const _: () = assert!(MIN_ACCOUNTS <= MAX_FWD);
const _: () = assert!(I_PROGRAM < MIN_ACCOUNTS);

/// Sells everything above `tokens_to_keep` on the bonding curve.
///
/// The data length (S1) is checked by the dispatcher.
pub fn sell_keep(accounts: &[AccountView], data: &[u8]) -> ProgramResult {
    let tokens_to_keep = u64_at(data, 1)?;
    let min_sol_out = u64_at(data, 9)?;

    // S2 / S3
    if accounts.len() < MIN_ACCOUNTS {
        return Err(ExecError::NotEnoughAccounts.into());
    }
    if accounts.len() > MAX_FWD {
        return Err(ExecError::TooManyAccounts.into());
    }

    let mint = accounts.get(I_MINT).ok_or(ExecError::NotEnoughAccounts)?;
    let token_account = accounts
        .get(I_ASSOCIATED_USER)
        .ok_or(ExecError::NotEnoughAccounts)?;
    let user = accounts.get(I_USER).ok_or(ExecError::NotEnoughAccounts)?;
    let token_program = accounts
        .get(I_TOKEN_PROGRAM)
        .ok_or(ExecError::NotEnoughAccounts)?;
    let program = accounts.get(I_PROGRAM).ok_or(ExecError::NotEnoughAccounts)?;

    // S4 — the CPI target must be pump.fun itself and must be in our own account list.
    if !address_eq(program.address(), &PUMP) {
        return Err(ExecError::WrongPumpProgram.into());
    }

    // S5
    if !user.is_signer() {
        return Err(ExecError::MissingSignature.into());
    }

    // S6 / S6b / S6c
    let class = classify(token_account, mint.address(), user.address());
    if class == Err(Class::Absent) {
        // Closed by an earlier landed copy of ours, or the buy has not landed yet.
        return Err(ExecError::TokenAccountAbsent.into());
    }
    if class == Err(Class::Bad) || !address_eq(token_account.owner(), token_program.address()) {
        return Err(ExecError::BadTokenAccount.into());
    }
    let amount = match class {
        Ok(amount) => amount,
        // `Absent` and `Bad` returned above; only `Frozen` is left.
        Err(_) => return Err(ExecError::TokenAccountFrozen.into()),
    };

    // S7
    let sell = sell_amount(amount, tokens_to_keep)?;

    // S8 / S9 — forward every account verbatim; no post-check, no return data.
    invoke_sell(&PUMP, accounts, sell, min_sol_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinocchio::error::ProgramError;

    fn data(keep: u64, min_sol_out: u64) -> [u8; 17] {
        let mut d = [0u8; 17];
        d[0] = 0x02;
        d[1..9].copy_from_slice(&keep.to_le_bytes());
        d[9..17].copy_from_slice(&min_sol_out.to_le_bytes());
        d
    }

    fn custom(e: ExecError) -> ProgramError {
        ProgramError::Custom(e as u32)
    }

    /// The indices the program reads are the ones SPEC_CORE §4 names, and they all sit
    /// inside the IDL minimum it demands.
    #[test]
    fn indices_are_inside_the_account_minimum() {
        assert_eq!(
            (I_MINT, I_ASSOCIATED_USER, I_USER, I_TOKEN_PROGRAM, I_PROGRAM),
            (2, 5, 6, 9, 11)
        );
        assert_eq!(MIN_ACCOUNTS, 14);
        for index in [I_MINT, I_ASSOCIATED_USER, I_USER, I_TOKEN_PROGRAM, I_PROGRAM] {
            assert!(index < MIN_ACCOUNTS);
        }
        // The live list (16, or 17 on a cashback coin) is forwardable.
        assert_eq!([16usize, 17].map(|n| n <= MAX_FWD), [true, true]);
    }

    /// An empty account list cannot panic; it is 203.  (Every other check needs real
    /// `AccountView`s, which only an SVM harness can build — SPEC_CORE §9's Mollusk set.)
    #[test]
    fn no_accounts_is_not_enough_accounts() {
        assert_eq!(
            sell_keep(&[], &data(0, 1)),
            Err(custom(ExecError::NotEnoughAccounts))
        );
    }

    #[test]
    fn fields_parse_at_1_and_9() {
        let d = data(u64::MAX, 1);
        assert_eq!(u64_at(&d, 1), Ok(u64::MAX));
        assert_eq!(u64_at(&d, 9), Ok(1));
        assert_eq!(d[0], 0x02);
    }
}
