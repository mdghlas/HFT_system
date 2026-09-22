//! `0x01 guard` — the full Mollusk case set of SPEC_CORE.md §9, first bullet.
//!
//! Every check of §3's table G1–G10, every code it can return, and the compute units of
//! the two success paths.  The slot comes from `Clock::get()`, so every deadline case is
//! driven by `mollusk.warp_to_slot(S)`; off chain the syscall does not exist, which is why
//! none of this can live in the program crate's host tests.
//!
//! `guard` issues no CPI, so these cases load our ELF alone.

use mollusk_svm::Mollusk;
use solana_account::Account;
use solana_instruction::{AccountMeta, Instruction};
use solana_pubkey::Pubkey;
use svm_tests::{mollusk_env::*, *};

// Pinned compute units.  0 = "record only"; the measured value is written in after the
// first run so a later change that moves the hot path fails here.
const CU_MIN_ZERO_NO_ACCOUNTS: u64 = 175;
const CU_REAL_TOKEN_ACCOUNT_T22: u64 = 312;
const CU_REAL_TOKEN_ACCOUNT_LEGACY: u64 = 307;

const T22_FIXTURE: &str = "curve_DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump.json";
const LEGACY_FIXTURE: &str = "curve_26qm8f8znEwnr4ShayDj4JrXnT4H4BngwedJAWNdmYXJ.json";

/// The three guard accounts, in SPEC_CORE §3's order: mint, tracked wallet, tracked token
/// account.  All read-only; none is ever written.
fn metas(mint: Pubkey, wallet: Pubkey, token_account: Pubkey) -> Vec<AccountMeta> {
    vec![
        AccountMeta::new_readonly(mint, false),
        AccountMeta::new_readonly(wallet, false),
        AccountMeta::new_readonly(token_account, false),
    ]
}

fn ix(deadline: u64, tracked_min: u64, metas: Vec<AccountMeta>) -> Instruction {
    instruction(ix_data(OP_GUARD, deadline, tracked_min), metas)
}

/// The tracked wallet's real, dumped token account: the bonding curve's own
/// `associated_bonding_curve`, held by the curve PDA.  Real mainnet bytes, real balance.
struct Tracked {
    fixture: Fixture,
    mint: Pubkey,
    wallet: Pubkey,
    token_account: Pubkey,
    amount: u64,
    token_program: Pubkey,
}

impl Tracked {
    fn load(file: &str) -> Self {
        let fixture = Fixture::load(file);
        let mint = fixture.key("mint");
        let wallet = fixture.key("bonding_curve");
        let token_account = fixture.key("associated_bonding_curve");
        let amount = fixture.u64_at(&["associated_bonding_curve_state", "amount"]);
        let token_program = parse_pubkey(&fixture.str_field("token_program"));
        Self {
            fixture,
            mint,
            wallet,
            token_account,
            amount,
            token_program,
        }
    }

    fn metas(&self) -> Vec<AccountMeta> {
        metas(self.mint, self.wallet, self.token_account)
    }

    /// The account list, with index 2 replaced by whatever the case wants to see there.
    fn accounts(&self, at_index_2: Account) -> Vec<(Pubkey, Account)> {
        vec![
            self.fixture.keyed("mint"),
            self.fixture.keyed("bonding_curve"),
            (self.token_account, at_index_2),
        ]
    }

    fn real(&self) -> Account {
        self.fixture.account("associated_bonding_curve")
    }
}

fn env(slot: u64) -> Mollusk {
    mollusk_guard(slot)
}

// ------------------------------------------------------------------ G1: data length

#[test]
fn g1_data_length() {
    let t = Tracked::load(T22_FIXTURE);
    let m = env(t.fixture.slot);
    let accounts = t.accounts(t.real());
    let full = ix_data(OP_GUARD, t.fixture.slot, 0);

    for (name, data, want) in [
        ("empty", Vec::new(), code::BAD_DATA_LENGTH),
        ("16 bytes", full[..16].to_vec(), code::BAD_DATA_LENGTH),
        ("18 bytes", {
            let mut d = full.clone();
            d.push(0);
            d
        }, code::BAD_DATA_LENGTH),
        ("opcode 0x00", vec![0u8; 17], code::UNKNOWN_OPCODE),
        ("opcode 0x04", {
            let mut d = full.clone();
            d[0] = 0x04;
            d
        }, code::UNKNOWN_OPCODE),
    ] {
        let mut i = ix(0, 0, t.metas());
        i.data = data;
        let r = m.process_instruction(&i, &accounts);
        assert_code(&r, want, &format!("guard data {name}"));
    }
}

// ------------------------------------------------------------------ G2 / G3: the slot

#[test]
fn g2_g3_deadline_and_horizon() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);
    // tracked_min = 0 ⇒ no accounts are read at all; §3 G4 returns before G5.
    let accounts: Vec<(Pubkey, Account)> = Vec::new();

    for (name, deadline, want) in [
        ("slot == deadline (D)", s, None),
        ("slot == D + 1", s - 1, Some(code::DEADLINE_PASSED)),
        ("deadline far behind", s - 1_000, Some(code::DEADLINE_PASSED)),
        ("deadline 0 — no '0 disables'", 0, Some(code::DEADLINE_PASSED)),
        ("deadline S + 1", s + 1, None),
        ("deadline S + 64 (the horizon)", s + 64, None),
        ("deadline S + 65", s + 65, Some(code::DEADLINE_TOO_FAR)),
        ("deadline u64::MAX", u64::MAX, Some(code::DEADLINE_TOO_FAR)),
    ] {
        let r = m.process_instruction(&ix(deadline, 0, Vec::new()), &accounts);
        match want {
            Some(code) => assert_code(&r, code, &format!("guard {name}")),
            None => {
                assert_success(&r, &format!("guard {name}"));
                assert_no_panic(&r, &format!("guard {name}"));
            }
        }
    }
}

/// The horizon is measured against the CURRENT slot, so the same deadline flips as the
/// chain moves: proven by warping, not by arithmetic.
#[test]
fn g3_horizon_moves_with_the_slot() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let deadline = s + 64;
    let accounts: Vec<(Pubkey, Account)> = Vec::new();

    let r = env(s).process_instruction(&ix(deadline, 0, Vec::new()), &accounts);
    assert_success(&r, "deadline S+64 at slot S");
    // One slot earlier the same deadline is 65 ahead.
    let r = env(s - 1).process_instruction(&ix(deadline, 0, Vec::new()), &accounts);
    assert_code(&r, code::DEADLINE_TOO_FAR, "deadline S+64 at slot S-1");
    // One slot after the deadline it is past.
    let r = env(deadline + 1).process_instruction(&ix(deadline, 0, Vec::new()), &accounts);
    assert_code(&r, code::DEADLINE_PASSED, "deadline S+64 at slot S+65");
}

// ------------------------------------------------------------------ G4: the hot path

#[test]
fn g4_tracked_min_zero_reads_nothing() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);

    // No accounts at all — the shape the BUY template sends on every copy.
    let r = m.process_instruction(&ix(s + 8, 0, Vec::new()), &[]);
    assert_success(&r, "guard min=0, no accounts");
    assert_no_panic(&r, "guard min=0, no accounts");
    assert!(
        r.inner_instructions.is_empty(),
        "guard must issue no CPI, got {:?}",
        inner_prefixes(&r)
    );
    pin_cu(&r, CU_MIN_ZERO_NO_ACCOUNTS, "guard/min0_no_accounts");

    // Accounts passed with min = 0 are IGNORED, even nonsense ones.
    let junk = Account {
        lamports: 1,
        data: vec![0xFF; 200],
        owner: SYSTEM,
        executable: false,
        rent_epoch: 0,
    };
    let r = m.process_instruction(&ix(s + 8, 0, t.metas()), &t.accounts(junk));
    assert_success(&r, "guard min=0 ignores the accounts it was given");
}

// ------------------------------------------------------------------ G5: account count

#[test]
fn g5_too_few_accounts() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);
    let all = t.metas();
    let accounts = t.accounts(t.real());

    for n in 0..3usize {
        let r = m.process_instruction(&ix(s + 8, 1, all[..n].to_vec()), &accounts);
        assert_code(&r, code::NOT_ENOUGH_ACCOUNTS, &format!("guard {n} accounts, min 1"));
    }
    // Three is enough.
    let r = m.process_instruction(&ix(s + 8, 1, all), &accounts);
    assert_success(&r, "guard 3 accounts, min 1");
}

// ------------------------------------------------------------------ G6 / G9: holding

#[test]
fn g6_g9_real_token_account_above_and_below_min() {
    for file in [T22_FIXTURE, LEGACY_FIXTURE] {
        let t = Tracked::load(file);
        let s = t.fixture.slot;
        let m = env(s);
        let accounts = t.accounts(t.real());
        let a = t.amount;
        assert!(a > 1, "fixture balance {a}");

        let r = m.process_instruction(&ix(s + 8, a, t.metas()), &accounts);
        assert_success(&r, &format!("{file}: min == amount"));
        assert_no_panic(&r, "min == amount");
        assert!(r.inner_instructions.is_empty(), "guard must issue no CPI");
        let t22 = file == T22_FIXTURE;
        pin_cu(
            &r,
            if t22 { CU_REAL_TOKEN_ACCOUNT_T22 } else { CU_REAL_TOKEN_ACCOUNT_LEGACY },
            &format!("guard/real_token_account/{}", if t22 { "t22" } else { "legacy" }),
        );

        let r = m.process_instruction(&ix(s + 8, 1, t.metas()), &accounts);
        assert_success(&r, &format!("{file}: min = 1"));

        let r = m.process_instruction(&ix(s + 8, a + 1, t.metas()), &accounts);
        assert_code(&r, code::TRACKED_NOT_HOLDING, &format!("{file}: min == amount + 1"));

        let r = m.process_instruction(&ix(s + 8, u64::MAX, t.metas()), &accounts);
        assert_code(&r, code::TRACKED_NOT_HOLDING, &format!("{file}: min == u64::MAX"));

        // A zero-balance but otherwise valid account is "not holding", never "bad".
        let zero = token_account(&t.mint, &t.wallet, 0, &t.token_program);
        let r = m.process_instruction(&ix(s + 8, 1, t.metas()), &t.accounts(zero));
        assert_code(&r, code::TRACKED_NOT_HOLDING, &format!("{file}: balance 0"));
    }
}

/// The deadline is checked BEFORE the hold, so a late copy of a still-holding wallet is
/// 211 and never 212 — the bot's classifier depends on that order (§8).
#[test]
fn g2_precedes_g6() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);
    let r = m.process_instruction(&ix(s - 1, u64::MAX, t.metas()), &t.accounts(Account::default()));
    assert_code(&r, code::DEADLINE_PASSED, "deadline beats the hold check");
}

// ------------------------------------------------------------------ G6: absent

#[test]
fn g6_absent_is_212() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);

    // Never created.
    let r = m.process_instruction(&ix(s + 8, 1, t.metas()), &t.accounts(Account::default()));
    assert_code(&r, code::TRACKED_NOT_HOLDING, "guard: index 2 never created");

    // Closed: both token programs leave lamports 0 / data 0 / owner System.
    let closed = Account {
        lamports: 0,
        data: Vec::new(),
        owner: SYSTEM,
        executable: false,
        rent_epoch: 0,
    };
    let r = m.process_instruction(&ix(s + 8, 1, t.metas()), &t.accounts(closed));
    assert_code(&r, code::TRACKED_NOT_HOLDING, "guard: index 2 closed");
}

// ------------------------------------------------------------------ G7: bad

#[test]
fn g7_bad_token_accounts_are_213() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);
    let a = 1_000_000u64;
    let other_mint = Fixture::load("misc.json").key("usdc_mint");

    let cases: Vec<(&str, Account)> = vec![
        (
            "system-owned 165-byte lookalike",
            lookalike(&t.mint, &t.wallet, a, 165, SYSTEM),
        ),
        (
            "system-owned 182-byte lookalike",
            lookalike(&t.mint, &t.wallet, a, 182, SYSTEM),
        ),
        (
            "pump-owned lookalike",
            lookalike(&t.mint, &t.wallet, a, 165, PUMP),
        ),
        (
            "a plain wallet at index 2 (the superseded H §3.1 order)",
            Account {
                lamports: 5_000_000_000,
                data: Vec::new(),
                owner: SYSTEM,
                executable: false,
                rent_epoch: 0,
            },
        ),
        (
            "lamports 0 with 165 bytes of system-owned data",
            Account {
                lamports: 0,
                data: token_account_data(&t.mint, &t.wallet, a, 165),
                owner: SYSTEM,
                executable: false,
                rent_epoch: 0,
            },
        ),
        (
            "wrong mint",
            token_account(&other_mint, &t.wallet, a, &t.token_program),
        ),
        (
            "wrong owner",
            token_account(&t.mint, &HOT, a, &t.token_program),
        ),
        (
            "mint and owner swapped",
            token_account(&t.wallet, &t.mint, a, &t.token_program),
        ),
        (
            "state 0 (uninitialised)",
            with_byte(token_account(&t.mint, &t.wallet, a, &t.token_program), 108, 0),
        ),
        (
            "state 3 (out of range)",
            with_byte(token_account(&t.mint, &t.wallet, a, &t.token_program), 108, 3),
        ),
        (
            "164 bytes",
            sized_token_account(&t.mint, &t.wallet, a, 164, TOKEN22),
        ),
        (
            "355 bytes (Multisig length)",
            sized_token_account(&t.mint, &t.wallet, a, 355, TOKEN22),
        ),
        (
            "Token-2022 182 bytes with AccountType 1 (Mint)",
            with_byte(
                sized_token_account(&t.mint, &t.wallet, a, 182, TOKEN22),
                165,
                1,
            ),
        ),
        (
            "legacy Token at 182 bytes (Pack::unpack demands exactly 165)",
            sized_token_account(&t.mint, &t.wallet, a, 182, TOKEN),
        ),
    ];

    for (name, account) in cases {
        let r = m.process_instruction(&ix(s + 8, 1, t.metas()), &t.accounts(account));
        assert_code(&r, code::BAD_TOKEN_ACCOUNT, &format!("guard: {name}"));
    }
}

/// The mint at index 0 and the wallet at index 1 are the EXPECTED values the classifier
/// compares against: getting either wrong is a template bug, not a missed hold.
#[test]
fn g7_wrong_expectation_accounts_are_213() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);
    let real = t.real();
    let other_mint = Fixture::load("misc.json").key("usdc_mint");
    let misc = Fixture::load("misc.json");

    // Wrong mint at index 0.
    let mut accounts = t.accounts(real.clone());
    accounts.push(misc.keyed("usdc_mint"));
    let r = m.process_instruction(
        &ix(s + 8, 1, metas(other_mint, t.wallet, t.token_account)),
        &accounts,
    );
    assert_code(&r, code::BAD_TOKEN_ACCOUNT, "guard: wrong mint at index 0");

    // Wrong wallet at index 1.
    let mut accounts = t.accounts(real);
    accounts.push((HOT, hot_account()));
    let r = m.process_instruction(
        &ix(s + 8, 1, metas(t.mint, HOT, t.token_account)),
        &accounts,
    );
    assert_code(&r, code::BAD_TOKEN_ACCOUNT, "guard: wrong wallet at index 1");
}

// ------------------------------------------------------------------ G8: frozen

#[test]
fn g8_frozen_is_215() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);
    let frozen = with_byte(
        token_account(&t.mint, &t.wallet, 1_000_000, &t.token_program),
        108,
        2,
    );
    let r = m.process_instruction(&ix(s + 8, 1, t.metas()), &t.accounts(frozen.clone()));
    assert_code(&r, code::TOKEN_ACCOUNT_FROZEN, "guard: frozen");

    // Frozen beats the balance test: it is a persistent state, never a race.
    let r = m.process_instruction(&ix(s + 8, u64::MAX, t.metas()), &t.accounts(frozen));
    assert_code(&r, code::TOKEN_ACCOUNT_FROZEN, "guard: frozen, min above balance");
}

// ------------------------------------------------------------------ token-2022 lengths

#[test]
fn g10_token2022_lengths_that_must_pass() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);
    let a = 7_777_777u64;

    for len in [165usize, 166, 182, 170] {
        let account = sized_token_account(&t.mint, &t.wallet, a, len, TOKEN22);
        let r = m.process_instruction(&ix(s + 8, a, t.metas()), &t.accounts(account));
        assert_success(&r, &format!("guard: Token-2022 {len} bytes"));
        assert_no_panic(&r, &format!("guard: Token-2022 {len} bytes"));
    }
    // Legacy at exactly 165.
    let account = sized_token_account(&t.mint, &t.wallet, a, 165, TOKEN);
    let r = m.process_instruction(&ix(s + 8, a, t.metas()), &t.accounts(account));
    assert_success(&r, "guard: legacy Token 165 bytes");
}

/// The balance really is read at `data[64..72]`, not anywhere else.
#[test]
fn g9_amount_is_read_at_64() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);
    for amount in [1u64, 2, u64::MAX / 2, u64::MAX] {
        let account = token_account(&t.mint, &t.wallet, amount, &t.token_program);
        let r = m.process_instruction(&ix(s + 8, amount, t.metas()), &t.accounts(account.clone()));
        assert_success(&r, &format!("guard: amount {amount} meets min {amount}"));
        if amount < u64::MAX {
            let r =
                m.process_instruction(&ix(s + 8, amount + 1, t.metas()), &t.accounts(account));
            assert_code(
                &r,
                code::TRACKED_NOT_HOLDING,
                &format!("guard: amount {amount} misses min {}", amount + 1),
            );
        }
    }
}

/// Nothing is written and no lamport moves — `guard` is a pure read.
#[test]
fn guard_writes_nothing() {
    let t = Tracked::load(T22_FIXTURE);
    let s = t.fixture.slot;
    let m = env(s);
    let before = t.accounts(t.real());
    let r = m.process_instruction(&ix(s + 8, 1, t.metas()), &before);
    assert_success(&r, "guard read-only");
    for (key, account) in &before {
        let after = r
            .resulting_accounts
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, a)| a.clone())
            .unwrap_or_default();
        assert_eq!(after.lamports, account.lamports, "{key}: lamports moved");
        assert_eq!(after.data, account.data, "{key}: data changed");
        assert_eq!(after.owner, account.owner, "{key}: owner changed");
    }
}
