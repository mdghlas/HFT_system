//! `0x03 sell_keep_amm` — the PumpSwap sell for a migrated position.  SPEC_CORE §5.
//!
//! For a position whose curve completed: a curve sell can never succeed again (pump's
//! `6005`) and the liquidity sits in the canonical PumpSwap pool.  Same keep semantics as
//! `0x02`.
//!
//! Data, exactly 17 bytes: `[0] = 0x03`, `[1..9] tokens_to_keep` u64 LE,
//! `[9..17] min_quote_out` u64 LE, forwarded verbatim as `min_quote_amount_out` (the AMM
//! rejects a miss with `6004 ExceededSlippage`).  We deliberately differ from the target
//! here: his 0x09 is 9 bytes and hard-codes a floor of 0 — an unpriced sell.
//!
//! Accounts: the LIVE PumpSwap `sell` list, verbatim, nothing of ours in front — 24 on a
//! graduated pump pool, 26 on a cashback pool.  The program reads only these:
//!
//! | # | account                    | why                                             |
//! |---|----------------------------|-------------------------------------------------|
//! | 1 | `user`                     | our hot key; owns the token account and signs   |
//! | 3 | `base_mint`                | our coin; must NOT be WSOL                      |
//! | 4 | `quote_mint`               | must be WSOL                                    |
//! | 5 | `user_base_token_account`  | OUR token account — the balance to sell         |
//! | 6 | `user_quote_token_account` | OUR WSOL account — where the payout lands       |
//! | 11| `base_token_program`       | must own the token account                      |
//! | 16| `program`                  | must be PumpSwap: it is the CPI target          |
//!
//! **The inverted-pool hazard.** 8,604 of 15,693 successful AMM trades in the census ran
//! on INVERTED pools (`base_mint = WSOL`, quote = the token; 1,501 pools).  On such a pool
//! `AMM.sell(base_in)` is a token BUY paid for in SOL.  A6 refuses `base_mint == WSOL`
//! outright, because the migrated-sell template itself creates a WSOL account owned by our
//! hot key at index 6 — so a swapped 5/6 would otherwise pass the classifier and sell our
//! whole WSOL balance.  A6b refuses a non-WSOL `quote_mint`, because on a USDC- or
//! token-quoted pool the classifier passes, the sale succeeds, and the payout lands in an
//! asset the bot never priced (`min_quote_out` is a lamport-scale number).  Index 4 is the
//! pool's real quote mint — the AMM IDL ties it to the pool — so it cannot be spoofed.
//!
//! Deriving the canonical pool and refusing a non-canonical one is the bot's job; the
//! program has no notion of "our coin" and cannot check more than this.
//!
//! The WSOL unwrap is a top-level `CloseAccount` after ours, not part of the program.
//! There is no post-check, for the same reason as `0x02`.

use pinocchio::{account::AccountView, address::address_eq, error::ProgramResult};

use crate::{
    error::ExecError,
    invoke_sell, sell_amount,
    token::{classify, Class, WSOL},
    u64_at, MAX_FWD, PAMM,
};

const I_USER: usize = 1;
const I_BASE_MINT: usize = 3;
const I_QUOTE_MINT: usize = 4;
const I_USER_BASE_TOKEN_ACCOUNT: usize = 5;
const I_USER_QUOTE_TOKEN_ACCOUNT: usize = 6;
const I_BASE_TOKEN_PROGRAM: usize = 11;
const I_PROGRAM: usize = 16;

/// The AMM IDL's own minimum; we read up to index 16.  The live list is 24 or 26.
const MIN_ACCOUNTS: usize = 21;
const _: () = assert!(MIN_ACCOUNTS <= MAX_FWD);
const _: () = assert!(I_PROGRAM < MIN_ACCOUNTS);
/// A cashback PumpSwap sell carries 26 accounts; all of them must be forwardable.
const _: () = assert!(26 <= MAX_FWD);

/// Sells everything above `tokens_to_keep` into the pool's WSOL side.
///
/// The data length (A1) is checked by the dispatcher.
pub fn sell_keep_amm(accounts: &[AccountView], data: &[u8]) -> ProgramResult {
    let tokens_to_keep = u64_at(data, 1)?;
    let min_quote_out = u64_at(data, 9)?;

    // A2 / A3
    if accounts.len() < MIN_ACCOUNTS {
        return Err(ExecError::NotEnoughAccounts.into());
    }
    if accounts.len() > MAX_FWD {
        return Err(ExecError::TooManyAccounts.into());
    }

    let user = accounts.get(I_USER).ok_or(ExecError::NotEnoughAccounts)?;
    let base_mint = accounts.get(I_BASE_MINT).ok_or(ExecError::NotEnoughAccounts)?;
    let quote_mint = accounts
        .get(I_QUOTE_MINT)
        .ok_or(ExecError::NotEnoughAccounts)?;
    let token_account = accounts
        .get(I_USER_BASE_TOKEN_ACCOUNT)
        .ok_or(ExecError::NotEnoughAccounts)?;
    let quote_account = accounts
        .get(I_USER_QUOTE_TOKEN_ACCOUNT)
        .ok_or(ExecError::NotEnoughAccounts)?;
    let token_program = accounts
        .get(I_BASE_TOKEN_PROGRAM)
        .ok_or(ExecError::NotEnoughAccounts)?;
    let program = accounts.get(I_PROGRAM).ok_or(ExecError::NotEnoughAccounts)?;

    // A4 — the CPI target must be PumpSwap itself and must be in our own account list.
    if !address_eq(program.address(), &PAMM) {
        return Err(ExecError::WrongAmmProgram.into());
    }

    // A5
    if !user.is_signer() {
        return Err(ExecError::MissingSignature.into());
    }

    // A6 — an inverted pool: selling "base" would spend our SOL to buy the token.
    if address_eq(base_mint.address(), &WSOL) {
        return Err(ExecError::BaseMintIsWsol.into());
    }

    // A6b — a USDC- or token-quoted pool: the payout would not be SOL.
    if !address_eq(quote_mint.address(), &WSOL) {
        return Err(ExecError::QuoteMintNotWsol.into());
    }

    // A7 / A7b / A7c
    let class = classify(token_account, base_mint.address(), user.address());
    if class == Err(Class::Absent) {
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

    // A7d — the payout account: neither we nor the AMM constrain index 6 otherwise, so a
    // template bug there would send the whole WSOL payout to a foreign account while
    // `min_quote_out` is still satisfied.  It must be an initialised WSOL token account
    // owned by the signer (the template creates it in the same transaction, so `Absent`
    // is a bug too).  Final review, non-blocking item 1.
    if classify(quote_account, &WSOL, user.address()).is_err() {
        return Err(ExecError::BadTokenAccount.into());
    }

    // A8
    let sell = sell_amount(amount, tokens_to_keep)?;

    // A9 / A10 — forward every account verbatim; no post-check, no return data.
    invoke_sell(&PAMM, accounts, sell, min_quote_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinocchio::error::ProgramError;

    fn data(keep: u64, min_quote_out: u64) -> [u8; 17] {
        let mut d = [0u8; 17];
        d[0] = 0x03;
        d[1..9].copy_from_slice(&keep.to_le_bytes());
        d[9..17].copy_from_slice(&min_quote_out.to_le_bytes());
        d
    }

    fn custom(e: ExecError) -> ProgramError {
        ProgramError::Custom(e as u32)
    }

    /// The indices the program reads are the ones SPEC_CORE §5 names, and they all sit
    /// inside the IDL minimum it demands.  The live list (24 / 26) fits inside MAX_FWD.
    #[test]
    fn indices_are_inside_the_account_minimum() {
        assert_eq!(
            (
                I_USER,
                I_BASE_MINT,
                I_QUOTE_MINT,
                I_USER_BASE_TOKEN_ACCOUNT,
                I_USER_QUOTE_TOKEN_ACCOUNT,
                I_BASE_TOKEN_PROGRAM,
                I_PROGRAM
            ),
            (1, 3, 4, 5, 6, 11, 16)
        );
        assert_eq!(MIN_ACCOUNTS, 21);
        for index in [
            I_USER,
            I_BASE_MINT,
            I_QUOTE_MINT,
            I_USER_BASE_TOKEN_ACCOUNT,
            I_USER_QUOTE_TOKEN_ACCOUNT,
            I_BASE_TOKEN_PROGRAM,
            I_PROGRAM,
        ] {
            assert!(index < MIN_ACCOUNTS);
        }
        // 24 non-cashback, 26 cashback, both forwardable.
        assert_eq!([24usize, 26].map(|n| n <= MAX_FWD), [true, true]);
    }

    /// Fewer than 21 accounts cannot panic; it is 203.  (Every other check needs real
    /// `AccountView`s — SPEC_CORE §9's T-M2 Mollusk set owns them.)
    #[test]
    fn too_few_accounts_is_not_enough_accounts() {
        assert_eq!(
            sell_keep_amm(&[], &data(0, 1)),
            Err(custom(ExecError::NotEnoughAccounts))
        );
    }

    #[test]
    fn fields_parse_at_1_and_9() {
        let d = data(7, u64::MAX);
        assert_eq!(u64_at(&d, 1), Ok(7));
        assert_eq!(u64_at(&d, 9), Ok(u64::MAX));
        assert_eq!(d[0], 0x03);
    }
}
