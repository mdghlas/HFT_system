//! `0x03 sell_keep_amm` — T-M2, the full Mollusk case set of SPEC_CORE.md §9, third
//! bullet.
//!
//! Every case runs the REAL PumpSwap mainnet ELF against the REAL dumped pool
//! `8PLwf3wSu6uyxbZYxAA378MTGxSanMdCSjyLMFF4do6d` (coin `hb7QGttC…pump`, graduated,
//! non-cashback, 301-byte pool) at its snapshot slot, with our seeded base-token account
//! and a WSOL account for the payout.
//!
//! The two codes this instruction exists for — 225 (inverted pool) and 226 (non-WSOL
//! quote) — are the ones that would otherwise sell the wrong asset, so both are asserted
//! against the real binary, not against a mock.

use solana_account::Account;
use solana_instruction::AccountMeta;
use solana_pubkey::Pubkey;
use svm_tests::{mollusk_env::*, *};

// Pinned compute units.  0 = "record only"; filled in from the first run's record.
const CU_SELL_KEEP_AMM: u64 = 79_863;

/// Our balance in the pool's base token: 5 × 10^12 of 170 × 10^12 in the pool.
const B: u64 = 5_000_000_000_000;

/// `PDA(PAMM, ["user_volume_accumulator", hot])` and its WSOL ATA — the two accounts a
/// CASHBACK pool's 26-account list carries at 21 / 22.  Derived for the harness's fixed
/// `hot` ([0xA0; 32]) while writing this file; the fixture pool is NOT a cashback pool, so
/// these only exercise the 26-account forward, and the AMM's verdict is recorded.
const UVA: Pubkey = parse_pubkey_const("8MBxM6XvUEkhPsFLMgU6kwRRXP8RLG1Rj6ncoLVsXEyQ");
const UVA_ATA: Pubkey = parse_pubkey_const("8phGoexVm5eu31E7zYL2btwWkZxfSpKxS84L1ucEJz6Q");

/// `const` base58 → `Pubkey`, the same decoder `lib.rs` uses for the program ids.
const fn parse_pubkey_const(s: &str) -> Pubkey {
    let bytes = s.as_bytes();
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        let alphabet = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
        let mut v = 255u8;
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

fn env() -> AmmEnv {
    AmmEnv::load()
}

fn seeded(env: &AmmEnv) -> Account {
    env.our_token_account(B)
}

// ------------------------------------------------------------------ the fixture itself

#[test]
fn a0_fixture_is_a_canonical_graduated_pool() {
    let e = env();
    assert_eq!(e.base_token_program, TOKEN22);
    assert_eq!(e.quote_token_program, TOKEN);
    assert_eq!(e.fixture.key("quote_mint"), WSOL, "the quote side is WSOL");
    assert_eq!(e.fixture.key("base_mint"), e.mint);
    assert_eq!(e.fixture.u64_at(&["pool_state", "is_cashback_coin"]), 0);
    assert_eq!(e.metas().len(), 24, "the live non-cashback sell list is 24 accounts");
    let (base, quote) = e.reserves();
    assert!(base > 0 && quote > 0, "reserves {base} / {quote}");
    // The pool is already at the new size, so §7.3's extend_account is not needed.
    assert!(e.fixture.account("pool").data.len() >= 300);
}

// ------------------------------------------------------------------ A1: data length

#[test]
fn a1_data_length() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(seeded(&e), e.wsol_account());
    let full = ix_data(OP_SELL_KEEP_AMM, 0, 0);
    for (case, data, want) in [
        ("empty", Vec::new(), code::BAD_DATA_LENGTH),
        ("16 bytes", full[..16].to_vec(), code::BAD_DATA_LENGTH),
        ("18 bytes", {
            let mut d = full.clone();
            d.push(0);
            d
        }, code::BAD_DATA_LENGTH),
        ("opcode 0x04", {
            let mut d = full.clone();
            d[0] = 0x04;
            d
        }, code::UNKNOWN_OPCODE),
    ] {
        let mut ix = e.ix(0, 0);
        ix.data = data;
        let r = m.process_instruction(&ix, &accounts);
        assert_code(&r, want, &format!("sell_keep_amm: data {case}"));
    }
}

// ------------------------------------------------------------------ A2 / A3: counts

#[test]
fn a2_a3_account_counts() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(seeded(&e), e.wsol_account());
    let full = e.metas();

    for n in [0usize, 16, 17, 20] {
        let mut ix = e.ix(0, 0);
        ix.accounts = full[..n].to_vec();
        let r = m.process_instruction(&ix, &accounts);
        assert_code(&r, code::NOT_ENOUGH_ACCOUNTS, &format!("sell_keep_amm: {n} accounts"));
    }
    // 21 is the AMM IDL's own minimum; the AMM itself then decides.
    let mut ix = e.ix(0, 0);
    ix.accounts = full[..21].to_vec();
    let r = m.process_instruction(&ix, &accounts);
    assert_no_panic(&r, "sell_keep_amm: 21 accounts");
    assert_ne!(custom(&r), Some(code::NOT_ENOUGH_ACCOUNTS));
    record("sell_keep_amm/21_accounts_idl_minimum", &describe(&r));

    // MAX_FWD = 28 forwards; 29 is 204 and never reaches the AMM.
    let mut ix = e.ix(0, 0);
    ix.accounts = pad_to(full.clone(), 29);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::TOO_MANY_ACCOUNTS, "sell_keep_amm: 29 accounts");

    let mut ix = e.ix(0, 0);
    ix.accounts = pad_to(full.clone(), 28);
    let r = m.process_instruction(&ix, &accounts);
    assert_no_panic(&r, "sell_keep_amm: 28 accounts");
    assert_ne!(
        custom(&r),
        Some(code::TOO_MANY_ACCOUNTS),
        "28 accounts must be forwarded, not rejected"
    );
    record("sell_keep_amm/28_accounts_cpi_ran", &describe(&r));

    let mut ix = e.ix(0, 0);
    ix.accounts = pad_to(full, 32);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::TOO_MANY_ACCOUNTS, "sell_keep_amm: 32 accounts");
}

/// The 26-account CASHBACK list: `[uva_ata, uva, pool_v2, buyback, buyback_ata]` after
/// index 20.  The fixture pool is not a cashback pool, so this proves only that 26
/// accounts forward without a stack fault; the AMM's verdict is recorded, not asserted.
#[test]
fn a3_cashback_26_account_list_forwards() {
    let e = env();
    let m = mollusk(e.slot());
    let mut accounts = e.accounts(seeded(&e), e.wsol_account());
    accounts.push((UVA, Account::default()));
    accounts.push((UVA_ATA, Account::default()));

    let base = e.metas();
    let mut metas = base[..21].to_vec();
    metas.push(AccountMeta::new(UVA_ATA, false));
    metas.push(AccountMeta::new(UVA, false));
    metas.extend_from_slice(&base[21..]);
    assert_eq!(metas.len(), 26);

    let mut ix = e.ix(0, 0);
    ix.accounts = metas;
    let r = m.process_instruction(&ix, &accounts);
    assert_no_panic(&r, "sell_keep_amm: 26-account cashback list");
    assert_ne!(custom(&r), Some(code::TOO_MANY_ACCOUNTS), "26 must forward");
    record("sell_keep_amm/26_accounts_cashback_shape", &describe(&r));
}

// ------------------------------------------------------------------ A4 / A5

#[test]
fn a4_wrong_amm_program_is_224() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(seeded(&e), e.wsol_account());
    for (name, wrong) in [("pump.fun", PUMP), ("the fee program", PFEE), ("system", SYSTEM)] {
        let mut ix = e.ix(0, 0);
        ix.accounts[16] = AccountMeta::new_readonly(wrong, false);
        let r = m.process_instruction(&ix, &accounts);
        assert_code(&r, code::WRONG_AMM_PROGRAM, &format!("sell_keep_amm: index 16 = {name}"));
    }
}

#[test]
fn a5_missing_signature_is_222() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(seeded(&e), e.wsol_account());
    let mut ix = e.ix(0, 0);
    ix.accounts[1] = AccountMeta::new(HOT, false);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::MISSING_SIGNATURE, "sell_keep_amm: index 1 not a signer");
}

// ------------------------------------------------------------------ A6 / A6b

/// The inverted-pool refusal.  55% of successful AMM trades in the census ran on pools
/// whose base mint is WSOL; on one of those, `sell(base_in)` spends SOL to BUY the token.
/// 225 fires before anything else is read.
#[test]
fn a6_base_mint_wsol_is_225() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(seeded(&e), e.wsol_account());

    let mut ix = e.ix(0, 0);
    ix.accounts[3] = AccountMeta::new_readonly(WSOL, false);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::BASE_MINT_IS_WSOL, "sell_keep_amm: index 3 = WSOL");
    assert!(r.inner_instructions.is_empty(), "225 must not reach the AMM");

    // The hazard in full: indices 5 and 6 swapped on an inverted pool.  Our WSOL account
    // would classify as a perfectly good token account of the base mint held by hot —
    // 225 is the only thing between that and selling the whole WSOL balance.
    let mut ix = e.ix(0, 0);
    ix.accounts[3] = AccountMeta::new_readonly(WSOL, false);
    ix.accounts[5] = AccountMeta::new(WSOL_ATA, false);
    ix.accounts[6] = AccountMeta::new(SEEDED, false);
    ix.accounts[11] = AccountMeta::new_readonly(TOKEN, false);
    let funded = token_account(&WSOL, &HOT, 9_000_000_000, &TOKEN);
    let r = m.process_instruction(&ix, &e.accounts(seeded(&e), funded));
    assert_code(&r, code::BASE_MINT_IS_WSOL, "sell_keep_amm: inverted pool with 5/6 swapped");
    assert!(r.inner_instructions.is_empty(), "225 must not reach the AMM");
}

/// The non-WSOL quote refusal (review finding B1): our coin at 3, our coin's account at 5,
/// everything classifying fine — and the payout would land in USDC, priced with a
/// lamport-scale floor.  226 is the only check that stops it.
#[test]
fn a6b_quote_mint_not_wsol_is_226() {
    let e = env();
    let m = mollusk(e.slot());
    let misc = Fixture::load("misc.json");
    let mut accounts = e.accounts(seeded(&e), e.wsol_account());
    accounts.push(misc.keyed("usdc_mint"));

    for (name, mint) in [
        ("USDC", misc.key("usdc_mint")),
        ("the base mint itself", e.mint),
        ("the system program", SYSTEM),
    ] {
        let mut ix = e.ix(0, 0);
        ix.accounts[4] = AccountMeta::new_readonly(mint, false);
        let r = m.process_instruction(&ix, &accounts);
        assert_code(&r, code::QUOTE_MINT_NOT_WSOL, &format!("sell_keep_amm: index 4 = {name}"));
        assert!(r.inner_instructions.is_empty(), "226 must not reach the AMM");
    }
}

/// 224 → 222 → 225 → 226 → the classifier: a template bug is never masked by a later one.
#[test]
fn a4_a5_a6_order() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(Account::default(), e.wsol_account());

    let mut ix = e.ix(0, 0);
    ix.accounts[16] = AccountMeta::new_readonly(PUMP, false);
    ix.accounts[1] = AccountMeta::new(HOT, false);
    ix.accounts[3] = AccountMeta::new_readonly(WSOL, false);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::WRONG_AMM_PROGRAM, "224 first");

    let mut ix = e.ix(0, 0);
    ix.accounts[1] = AccountMeta::new(HOT, false);
    ix.accounts[3] = AccountMeta::new_readonly(WSOL, false);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::MISSING_SIGNATURE, "222 before 225");

    let mut ix = e.ix(0, 0);
    ix.accounts[3] = AccountMeta::new_readonly(WSOL, false);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::BASE_MINT_IS_WSOL, "225 before 214");
}

// ------------------------------------------------------------------ A7: our account

#[test]
fn a7_absent_is_214() {
    let e = env();
    let m = mollusk(e.slot());
    let r = m.process_instruction(&e.ix(0, 0), &e.accounts(Account::default(), e.wsol_account()));
    assert_code(&r, code::TOKEN_ACCOUNT_ABSENT, "sell_keep_amm: index 5 absent");

    let closed = Account {
        lamports: 0,
        data: Vec::new(),
        owner: SYSTEM,
        executable: false,
        rent_epoch: 0,
    };
    let r = m.process_instruction(&e.ix(0, 0), &e.accounts(closed, e.wsol_account()));
    assert_code(&r, code::TOKEN_ACCOUNT_ABSENT, "sell_keep_amm: index 5 closed");
}

#[test]
fn a7b_bad_is_213() {
    let e = env();
    let m = mollusk(e.slot());
    let mint = e.mint;
    let misc = Fixture::load("misc.json");
    let other_mint = misc.key("usdc_mint");

    let cases: Vec<(&str, Account)> = vec![
        (
            "a system account with lamports",
            Account {
                lamports: 2_000_000_000,
                data: Vec::new(),
                owner: SYSTEM,
                executable: false,
                rent_epoch: 0,
            },
        ),
        ("a system-owned lookalike", lookalike(&mint, &HOT, B, 182, SYSTEM)),
        ("wrong mint", token_account(&other_mint, &HOT, B, &TOKEN22)),
        ("wrong owner (not hot)", token_account(&mint, &SEEDED, B, &TOKEN22)),
        ("state 0", with_byte(token_account(&mint, &HOT, B, &TOKEN22), 108, 0)),
        ("state 3", with_byte(token_account(&mint, &HOT, B, &TOKEN22), 108, 3)),
        ("164 bytes", sized_token_account(&mint, &HOT, B, 164, TOKEN22)),
        ("355 bytes (Multisig)", sized_token_account(&mint, &HOT, B, 355, TOKEN22)),
        (
            "owned by the OTHER token program than index 11",
            sized_token_account(&mint, &HOT, B, 165, TOKEN),
        ),
    ];
    for (name, account) in cases {
        let r = m.process_instruction(&e.ix(0, 0), &e.accounts(account, e.wsol_account()));
        assert_code(&r, code::BAD_TOKEN_ACCOUNT, &format!("sell_keep_amm: index 5 {name}"));
    }

    // The account is fine; index 11 names the wrong program.
    let accounts = e.accounts(seeded(&e), e.wsol_account());
    for (name, wrong) in [("the other token program", TOKEN), ("the system program", SYSTEM)] {
        let mut ix = e.ix(0, 0);
        ix.accounts[11] = AccountMeta::new_readonly(wrong, false);
        let r = m.process_instruction(&ix, &accounts);
        assert_code(&r, code::BAD_TOKEN_ACCOUNT, &format!("sell_keep_amm: index 11 = {name}"));
    }
}

#[test]
fn a7c_frozen_is_215() {
    let e = env();
    let m = mollusk(e.slot());
    let frozen = with_byte(seeded(&e), 108, 2);
    let r = m.process_instruction(&e.ix(0, 0), &e.accounts(frozen.clone(), e.wsol_account()));
    assert_code(&r, code::TOKEN_ACCOUNT_FROZEN, "sell_keep_amm: frozen");
    let r = m.process_instruction(&e.ix(u64::MAX, 0), &e.accounts(frozen, e.wsol_account()));
    assert_code(
        &r,
        code::TOKEN_ACCOUNT_FROZEN,
        "sell_keep_amm: frozen with keep above the balance",
    );
}

// ------------------------------------------------------------------ A8

#[test]
fn a8_nothing_to_sell_is_223() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(seeded(&e), e.wsol_account());
    for keep in [B, B + 1, u64::MAX] {
        let r = m.process_instruction(&e.ix(keep, 0), &accounts);
        assert_code(&r, code::NOTHING_TO_SELL, &format!("sell_keep_amm: keep {keep} of {B}"));
        assert!(r.inner_instructions.is_empty(), "223 must not reach the AMM");
    }
    let r = m.process_instruction(
        &e.ix(0, 0),
        &e.accounts(e.our_token_account(0), e.wsol_account()),
    );
    assert_code(&r, code::NOTHING_TO_SELL, "sell_keep_amm: balance 0");
}

// ------------------------------------------------------------------ A9 / A10: the sale

#[test]
fn a9_keep_zero_sells_everything() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(seeded(&e), e.wsol_account());

    let r = m.process_instruction(&e.ix(0, 0), &accounts);
    if custom(&r).is_some() {
        for l in logs(&m) {
            println!("LOG {l}");
        }
    }
    assert_success(&r, "sell_keep_amm: keep 0, min 0");
    assert_no_panic(&r, "sell_keep_amm: keep 0, min 0");

    // The CPI payload, byte for byte.
    let mut want = Vec::from(&[0x33u8, 0xe6, 0x85, 0xa4, 0x01, 0x7f, 0x83, 0xad][..]);
    want.extend_from_slice(&B.to_le_bytes());
    want.extend_from_slice(&0u64.to_le_bytes());
    assert!(
        inner_datas(&r).iter().any(|d| *d == want),
        "the 24-byte sell payload is not among {:?}",
        inner_prefixes(&r)
    );
    assert!(
        r.inner_instructions.len() > 1,
        "the AMM's own inner instructions are missing: {:?}",
        inner_prefixes(&r)
    );
    record("sell_keep_amm/inner", &format!("{:?}", inner_prefixes(&r)));

    // Our base account is emptied; the payout lands in the WSOL account.
    let post = account_of(&r, &SEEDED).expect("seeded");
    assert_eq!(token_balance(&post), 0, "post balance after keep 0");
    assert_eq!(post.owner, e.base_token_program);
    let wsol = account_of(&r, &WSOL_ATA).expect("wsol");
    let net = token_balance(&wsol);
    assert!(net > 0, "the quote payout must be positive");
    // A native WSOL account carries the payout in lamports too, which is what §7.3's ix5
    // `CloseAccount` hands back to `hot`.
    assert_eq!(
        wsol.lamports,
        rent_exempt(165) + net,
        "the WSOL account's lamports track its token balance"
    );

    // The pool moved by exactly what we sold.
    let (base_before, quote_before) = e.reserves();
    let pool_base = account_of(&r, &e.fixture.key("pool_base_token_account")).expect("pool base");
    assert_eq!(
        token_balance(&pool_base) as u128,
        base_before + B as u128,
        "the pool's base reserve took exactly our sale"
    );
    let gross_formula = amm_quote_out(quote_before, 0, base_before, B as u128);
    record(
        "sell_keep_amm/economics",
        &format!(
            "B={B} net_observed={net} gross_formula(no virtual reserves)={gross_formula} \
             fees={} base_reserve={base_before} quote_reserve={quote_before}",
            gross_formula as i128 - net as i128
        ),
    );
    pin_cu(&r, CU_SELL_KEEP_AMM, "sell_keep_amm/keep0_min0");

    // The floor: exactly the net is accepted, one lamport more is the AMM's 6004.
    let r = m.process_instruction(&e.ix(0, net), &accounts);
    assert_success(&r, "sell_keep_amm: min == the net quote");
    let r = m.process_instruction(&e.ix(0, net + 1), &accounts);
    assert_code(&r, code::AMM_EXCEEDED_SLIPPAGE, "sell_keep_amm: min == net + 1");
    let r = m.process_instruction(&e.ix(0, u64::MAX), &accounts);
    assert_code(&r, code::AMM_EXCEEDED_SLIPPAGE, "sell_keep_amm: min == u64::MAX");
}

#[test]
fn a9_keep_k_leaves_exactly_k() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(seeded(&e), e.wsol_account());
    for keep in [1u64, 1_000, B / 2] {
        let r = m.process_instruction(&e.ix(keep, 0), &accounts);
        assert_success(&r, &format!("sell_keep_amm: keep {keep}"));
        let post = account_of(&r, &SEEDED).expect("seeded");
        assert_eq!(token_balance(&post), keep, "post balance for keep {keep}");
        let pool_base =
            account_of(&r, &e.fixture.key("pool_base_token_account")).expect("pool base");
        let (base_before, _) = e.reserves();
        assert_eq!(
            token_balance(&pool_base) as u128,
            base_before + (B - keep) as u128,
            "the pool took exactly B − keep"
        );
    }
}

/// Which of the eight buyback fee recipients PumpSwap accepts, per sale size.  Found
/// because `keep = B − 1` (a one-unit sale) came back `6053
/// BuybackFeeRecipientNotAuthorized` with the recipient every larger sale accepts: the
/// AMM's choice is not free, so the bot's template cannot pick one at random.  Recorded,
/// not asserted — it is the callee's rule, and Phase 2 reads it from this table.
#[test]
fn a9_buyback_recipient_selection() {
    let e = env();
    let m = mollusk(e.slot());
    for sold in [1u64, 1_000, 1_000_000, 100_000_000, 1_000_000_000, B / 2, B] {
        let keep = B - sold;
        let mut accepted: Vec<usize> = Vec::new();
        let mut verdicts: Vec<String> = Vec::new();
        for index in 0..8usize {
            let mut env_i = env();
            env_i.buyback_index = index;
            let accounts = env_i.accounts(env_i.our_token_account(B), env_i.wsol_account());
            let r = m.process_instruction(&env_i.ix(keep, 0), &accounts);
            assert_no_panic(&r, &format!("sell_keep_amm: buyback {index}, sold {sold}"));
            match custom(&r) {
                None => accepted.push(index),
                Some(c) => verdicts.push(format!("{index}:{c}")),
            }
        }
        record(
            "sell_keep_amm/buyback_recipient_selection",
            &format!("sold={sold} accepted={accepted:?} rejected={verdicts:?}"),
        );
    }
}

/// On every failing path our own code writes nothing: the pool, our base account and the
/// WSOL account come back byte-identical.
#[test]
fn failures_touch_nothing() {
    let e = env();
    let m = mollusk(e.slot());
    let base = seeded(&e);
    let wsol = e.wsol_account();
    let accounts = e.accounts(base.clone(), wsol.clone());

    let r = m.process_instruction(&e.ix(B, 0), &accounts);
    assert_code(&r, code::NOTHING_TO_SELL, "keep == B");
    assert_eq!(account_of(&r, &SEEDED).unwrap().data, base.data);
    assert_eq!(account_of(&r, &WSOL_ATA).unwrap().data, wsol.data);
    let pool_before = e.fixture.account("pool");
    assert_eq!(account_of(&r, &e.fixture.key("pool")).unwrap().data, pool_before.data);
    assert_eq!(
        account_of(&r, &HOT).unwrap().lamports,
        HOT_START_LAMPORTS,
        "hot untouched"
    );
}

/// A7d (final review item 1): index 6, the payout account, must be OUR initialised WSOL
/// account.  A foreign owner, the wrong mint, a system account or an absent account are all
/// 213 — the AMM is never reached, so the payout can never go anywhere but `hot`.
#[test]
fn a7d_payout_account_must_be_ours() {
    let e = env();
    let m = mollusk(e.slot());
    let misc = Fixture::load("misc.json");
    let foreign_owner = Pubkey::new_from_array([0x77; 32]);
    let mut wrong_owner = e.wsol_account();
    wrong_owner.data[32..64].copy_from_slice(foreign_owner.as_ref());
    let mut wrong_mint = e.wsol_account();
    wrong_mint.data[0..32].copy_from_slice(misc.key("usdc_mint").as_ref());
    let system_account = Account { lamports: 1, data: vec![], owner: SYSTEM, executable: false, rent_epoch: 0 };
    for (name, quote) in [
        ("owned by a foreign wallet", wrong_owner),
        ("a USDC token account", wrong_mint),
        ("a system account", system_account),
        ("absent", Account::default()),
    ] {
        let ix = e.ix(0, 0);
        let r = m.process_instruction(&ix, &e.accounts(seeded(&e), quote));
        assert_code(&r, code::BAD_TOKEN_ACCOUNT, &format!("sell_keep_amm: index 6 {name}"));
        assert!(r.inner_instructions.is_empty(), "213 must not reach the AMM");
    }
}
