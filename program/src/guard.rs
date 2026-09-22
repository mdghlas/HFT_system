//! `0x01 guard` — SPEC_CORE §3.
//!
//! Data, exactly 17 bytes: `[0] = 0x01`, `[1..9] deadline_slot` u64 LE,
//! `[9..17] tracked_min` u64 LE (0 skips the hold check).  There is no "0 disables" for
//! the deadline: a zero makes every landing fail, which is the fail-safe reading of a bot
//! bug.
//!
//! Accounts, required ONLY when `tracked_min > 0` (with 0 the bot passes none, and any it
//! passes are ignored):
//!
//! | # | account                | notes                                   |
//! |---|------------------------|-----------------------------------------|
//! | 0 | `mint`                 | read-only                               |
//! | 1 | `tracked_wallet`       | read-only                               |
//! | 2 | `tracked_token_account`| read-only, may not exist                |
//!
//! The Clock sysvar account is NOT passed: the slot comes from `Clock::get()`
//! (`sol_get_sysvar`), which saves 33 transaction bytes and one account lock.
//!
//! Nothing is written and there is no CPI.

use pinocchio::{
    account::AccountView,
    error::ProgramResult,
    sysvars::{clock::Clock, Sysvar},
};

use crate::{
    error::ExecError,
    token::{classify, Class},
    u64_at, MAX_DEADLINE_HORIZON,
};

const I_MINT: usize = 0;
const I_TRACKED_WALLET: usize = 1;
const I_TRACKED_TOKEN_ACCOUNT: usize = 2;

/// Checks the deadline and, when asked, the tracked wallet's balance.
///
/// The data length (G1) is checked by the dispatcher.
pub fn guard(accounts: &[AccountView], data: &[u8]) -> ProgramResult {
    let deadline_slot = u64_at(data, 1)?;
    let tracked_min = u64_at(data, 9)?;

    // G2 / G3.  `Clock::get` can only fail with `UnsupportedSysvar`, which the
    // sol_get_sysvar feature gate has made unreachable on mainnet.
    let slot = Clock::get()?.slot;
    if slot > deadline_slot {
        return Err(ExecError::DeadlinePassed.into());
    }
    if deadline_slot > slot.saturating_add(MAX_DEADLINE_HORIZON) {
        return Err(ExecError::DeadlineTooFar.into());
    }

    // G4 — with no hold to check, nothing else is read.
    if tracked_min == 0 {
        return Ok(());
    }

    // G5
    let mint = accounts.get(I_MINT).ok_or(ExecError::NotEnoughAccounts)?;
    let wallet = accounts
        .get(I_TRACKED_WALLET)
        .ok_or(ExecError::NotEnoughAccounts)?;
    let token_account = accounts
        .get(I_TRACKED_TOKEN_ACCOUNT)
        .ok_or(ExecError::NotEnoughAccounts)?;

    // G6 / G7 / G8
    let amount = match classify(token_account, mint.address(), wallet.address()) {
        // They never bought, or they already sold and closed.
        Err(Class::Absent) => return Err(ExecError::TrackedNotHolding.into()),
        // Wrong index, wrong mint, wrong wallet: a bot-side template bug, never a race.
        Err(Class::Bad) => return Err(ExecError::BadTokenAccount.into()),
        Err(Class::Frozen) => return Err(ExecError::TokenAccountFrozen.into()),
        Ok(amount) => amount,
    };

    // G9
    if amount < tracked_min {
        return Err(ExecError::TrackedNotHolding.into());
    }

    // G10
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinocchio::error::ProgramError;

    fn data(deadline: u64, tracked_min: u64) -> [u8; 17] {
        let mut d = [0u8; 17];
        d[0] = 0x01;
        d[1..9].copy_from_slice(&deadline.to_le_bytes());
        d[9..17].copy_from_slice(&tracked_min.to_le_bytes());
        d
    }

    /// Off chain there is no Clock syscall: `Clock::get()` answers `UnsupportedSysvar`
    /// (`impl_sysvar_get!` hands the syscall result a stack address, which is never
    /// `SUCCESS`).  So every slot-dependent branch of `guard` is SVM-only — the Mollusk
    /// cases in SPEC_CORE §9 own them.  This test pins the host behaviour so a future
    /// reader does not mistake it for a program bug.
    #[test]
    fn slot_branches_are_svm_only() {
        for (deadline, tracked_min) in [(0u64, 0u64), (64, 0), (65, 0), (u64::MAX, 1)] {
            assert_eq!(
                guard(&[], &data(deadline, tracked_min)),
                Err(ProgramError::UnsupportedSysvar)
            );
        }
    }

    /// The two fields are read at the documented offsets.
    #[test]
    fn fields_parse_at_1_and_9() {
        let d = data(0x0807_0605_0403_0201, 0x1122_3344_5566_7788);
        assert_eq!(u64_at(&d, 1), Ok(0x0807_0605_0403_0201));
        assert_eq!(u64_at(&d, 9), Ok(0x1122_3344_5566_7788));
        assert_eq!(d[0], 0x01);
    }
}
