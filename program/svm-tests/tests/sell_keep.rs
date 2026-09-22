//! `0x02 sell_keep` — the full Mollusk case set of SPEC_CORE.md §9, second bullet.
//!
//! Every case runs the REAL pump.fun mainnet ELF against REAL dumped bonding-curve
//! accounts at the fixture's snapshot slot, with our seeded token account funded to a
//! balance the curve can actually pay for (5 SOL-scale against 22–53 SOL of real
//! reserves).  Both coins are covered: a Token-2022 mint and a legacy Token mint, each
//! with its own pinned compute units.

use solana_account::Account;
use solana_instruction::AccountMeta;
use solana_pubkey::Pubkey;
use svm_tests::{mollusk_env::*, *};

// Pinned compute units.  0 = "record only"; filled in from the first run's record.
const CU_SELL_KEEP_T22: u64 = 58_920;
const CU_SELL_KEEP_LEGACY: u64 = 54_802;

const T22_FIXTURE: &str = "curve_DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump.json";
const LEGACY_FIXTURE: &str = "curve_26qm8f8znEwnr4ShayDj4JrXnT4H4BngwedJAWNdmYXJ.json";

/// The balance our seeded account holds in every case: 5 × 10^12 base units, which on
/// both fixtures sells for well under the curve's real SOL reserves.
const A: u64 = 5_000_000_000_000;

/// pump's own inner CPIs on a sell (`svm_harness.md` §6, `pump_wire.md` §5.1).
const PFEE_DISC: [u8; 8] = [0x9a, 0xed, 0x8a, 0x5c, 0xa2, 0x02, 0xa2, 0xbb];
const TRANSFER_CHECKED: u8 = 0x0c;

fn t22() -> CurveEnv {
    CurveEnv::load(T22_FIXTURE)
}

fn legacy() -> CurveEnv {
    CurveEnv::load(LEGACY_FIXTURE)
}

fn both() -> Vec<(&'static str, CurveEnv)> {
    vec![("t22", t22()), ("legacy", legacy())]
}

/// The other token program than this coin's — for the index 5 / index 9 mismatch cases.
fn other_token_program(env: &CurveEnv) -> Pubkey {
    if env.token_program == TOKEN22 {
        TOKEN
    } else {
        TOKEN22
    }
}

// ------------------------------------------------------------------ S1: data length

#[test]
fn s1_data_length() {
    for (name, env) in both() {
        let m = mollusk(env.slot());
        let accounts = env.accounts(env.our_token_account(A));
        let full = ix_data(OP_SELL_KEEP, 0, 0);
        for (case, data, want) in [
            ("empty", Vec::new(), code::BAD_DATA_LENGTH),
            ("16 bytes", full[..16].to_vec(), code::BAD_DATA_LENGTH),
            ("18 bytes", {
                let mut d = full.clone();
                d.push(0);
                d
            }, code::BAD_DATA_LENGTH),
            ("1 byte 0x02", vec![OP_SELL_KEEP], code::BAD_DATA_LENGTH),
            ("opcode 0x04", {
                let mut d = full.clone();
                d[0] = 0x04;
                d
            }, code::UNKNOWN_OPCODE),
        ] {
            let mut ix = env.ix(0, 0);
            ix.data = data;
            let r = m.process_instruction(&ix, &accounts);
            assert_code(&r, want, &format!("sell_keep/{name}: data {case}"));
        }
    }
}

// ------------------------------------------------------------------ S2 / S3: counts

#[test]
fn s2_s3_account_counts() {
    let env = t22();
    let m = mollusk(env.slot());
    let accounts = env.accounts(env.our_token_account(A));
    let full = env.metas();
    assert_eq!(full.len(), 16, "the live pump sell list is 16 accounts");

    // Below pump's own IDL minimum.
    for n in [0usize, 5, 11, 12, 13] {
        let mut ix = env.ix(0, 0);
        ix.accounts = full[..n].to_vec();
        let r = m.process_instruction(&ix, &accounts);
        assert_code(&r, code::NOT_ENOUGH_ACCOUNTS, &format!("sell_keep: {n} accounts"));
    }
    // 14 is the minimum the program accepts; pump itself then decides.
    let mut ix = env.ix(0, 0);
    ix.accounts = full[..14].to_vec();
    let r = m.process_instruction(&ix, &accounts);
    assert_no_panic(&r, "sell_keep: 14 accounts");
    assert_ne!(custom(&r), Some(code::NOT_ENOUGH_ACCOUNTS), "14 accounts is enough for us");
    record("sell_keep/14_accounts_idl_minimum", &describe(&r));

    // 15: the buyback recipient dropped — pump's own verdict, recorded.
    let mut ix = env.ix(0, 0);
    ix.accounts = full[..15].to_vec();
    let r = m.process_instruction(&ix, &accounts);
    assert_no_panic(&r, "sell_keep: 15 accounts");
    record("sell_keep/15_accounts_no_buyback", &describe(&r));

    // MAX_FWD = 28 forwards; 29 is 204 and never reaches pump.
    let mut ix = env.ix(0, 0);
    ix.accounts = pad_to(full.clone(), 29);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::TOO_MANY_ACCOUNTS, "sell_keep: 29 accounts");

    let mut ix = env.ix(0, 0);
    ix.accounts = pad_to(full.clone(), 28);
    let r = m.process_instruction(&ix, &accounts);
    assert_no_panic(&r, "sell_keep: 28 accounts");
    assert_ne!(
        custom(&r),
        Some(code::TOO_MANY_ACCOUNTS),
        "28 accounts must be forwarded, not rejected"
    );
    record("sell_keep/28_accounts_cpi_ran", &describe(&r));

    // 32 is the entrypoint's bound: still 204, never a truncated forward.
    let mut ix = env.ix(0, 0);
    ix.accounts = pad_to(full, 32);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::TOO_MANY_ACCOUNTS, "sell_keep: 32 accounts");
}

// ------------------------------------------------------------------ S4 / S5

#[test]
fn s4_wrong_pump_program_is_221() {
    let env = t22();
    let m = mollusk(env.slot());
    let accounts = env.accounts(env.our_token_account(A));

    for (name, wrong) in [("fee program", PFEE), ("PumpSwap", PAMM), ("system", SYSTEM)] {
        let mut ix = env.ix(0, 0);
        ix.accounts[11] = AccountMeta::new_readonly(wrong, false);
        let r = m.process_instruction(&ix, &accounts);
        assert_code(&r, code::WRONG_PUMP_PROGRAM, &format!("sell_keep: index 11 = {name}"));
    }
}

#[test]
fn s5_missing_signature_is_222() {
    let env = t22();
    let m = mollusk(env.slot());
    let accounts = env.accounts(env.our_token_account(A));

    let mut ix = env.ix(0, 0);
    ix.accounts[6] = AccountMeta::new(HOT, false);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::MISSING_SIGNATURE, "sell_keep: index 6 not a signer");
}

/// 221 is checked before 222, and both before anything is read from the token account —
/// so a template bug can never be masked by a missing account.
#[test]
fn s4_precedes_s5_precedes_s6() {
    let env = t22();
    let m = mollusk(env.slot());
    let accounts = env.accounts(Account::default());

    let mut ix = env.ix(0, 0);
    ix.accounts[11] = AccountMeta::new_readonly(PFEE, false);
    ix.accounts[6] = AccountMeta::new(HOT, false);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::WRONG_PUMP_PROGRAM, "sell_keep: 221 before 222 and 214");

    let mut ix = env.ix(0, 0);
    ix.accounts[6] = AccountMeta::new(HOT, false);
    let r = m.process_instruction(&ix, &accounts);
    assert_code(&r, code::MISSING_SIGNATURE, "sell_keep: 222 before 214");
}

// ------------------------------------------------------------------ S6: our account

#[test]
fn s6_absent_is_214() {
    for (name, env) in both() {
        let m = mollusk(env.slot());
        // Never created / closed by an earlier landed copy of ours.
        let r = m.process_instruction(&env.ix(0, 0), &env.accounts(Account::default()));
        assert_code(&r, code::TOKEN_ACCOUNT_ABSENT, &format!("sell_keep/{name}: index 5 absent"));

        let closed = Account {
            lamports: 0,
            data: Vec::new(),
            owner: SYSTEM,
            executable: false,
            rent_epoch: 0,
        };
        let r = m.process_instruction(&env.ix(0, 0), &env.accounts(closed));
        assert_code(&r, code::TOKEN_ACCOUNT_ABSENT, &format!("sell_keep/{name}: index 5 closed"));
    }
}

#[test]
fn s6b_bad_is_213() {
    let env = t22();
    let m = mollusk(env.slot());
    let mint = env.mint;
    let other_mint = Fixture::load("misc.json").key("usdc_mint");

    let cases: Vec<(&str, Account)> = vec![
        (
            "a system account with lamports and no data",
            Account {
                lamports: 2_000_000_000,
                data: Vec::new(),
                owner: SYSTEM,
                executable: false,
                rent_epoch: 0,
            },
        ),
        ("a system-owned lookalike", lookalike(&mint, &HOT, A, 182, SYSTEM)),
        ("a pump-owned lookalike", lookalike(&mint, &HOT, A, 182, PUMP)),
        ("wrong mint", token_account(&other_mint, &HOT, A, &TOKEN22)),
        ("wrong owner (not hot)", token_account(&mint, &SEEDED, A, &TOKEN22)),
        (
            "state 0 (uninitialised)",
            with_byte(token_account(&mint, &HOT, A, &TOKEN22), 108, 0),
        ),
        (
            "state 3 (out of range)",
            with_byte(token_account(&mint, &HOT, A, &TOKEN22), 108, 3),
        ),
        ("164 bytes", sized_token_account(&mint, &HOT, A, 164, TOKEN22)),
        ("355 bytes (Multisig)", sized_token_account(&mint, &HOT, A, 355, TOKEN22)),
        (
            "182 bytes with AccountType 1",
            with_byte(sized_token_account(&mint, &HOT, A, 182, TOKEN22), 165, 1),
        ),
        (
            "owned by the OTHER token program than index 9",
            sized_token_account(&mint, &HOT, A, 165, TOKEN),
        ),
    ];

    for (name, account) in cases {
        let r = m.process_instruction(&env.ix(0, 0), &env.accounts(account));
        assert_code(&r, code::BAD_TOKEN_ACCOUNT, &format!("sell_keep: index 5 {name}"));
    }
}

/// The other half of S6b: the account is a perfectly good token account, but index 9
/// names a different program than the one that owns it.
#[test]
fn s6b_token_program_mismatch_is_213() {
    for (name, env) in both() {
        let m = mollusk(env.slot());
        let accounts = env.accounts(env.our_token_account(A));
        let mut ix = env.ix(0, 0);
        ix.accounts[9] = AccountMeta::new_readonly(other_token_program(&env), false);
        let r = m.process_instruction(&ix, &accounts);
        assert_code(
            &r,
            code::BAD_TOKEN_ACCOUNT,
            &format!("sell_keep/{name}: index 9 is the wrong token program"),
        );

        // …and a non-token program at index 9 is equally a template bug.
        let mut ix = env.ix(0, 0);
        ix.accounts[9] = AccountMeta::new_readonly(SYSTEM, false);
        let r = m.process_instruction(&ix, &accounts);
        assert_code(
            &r,
            code::BAD_TOKEN_ACCOUNT,
            &format!("sell_keep/{name}: index 9 is the system program"),
        );
    }
}

#[test]
fn s6c_frozen_is_215() {
    for (name, env) in both() {
        let m = mollusk(env.slot());
        let frozen = with_byte(env.our_token_account(A), 108, 2);
        let r = m.process_instruction(&env.ix(0, 0), &env.accounts(frozen.clone()));
        assert_code(&r, code::TOKEN_ACCOUNT_FROZEN, &format!("sell_keep/{name}: frozen"));

        // Frozen is decided before the keep arithmetic.
        let r = m.process_instruction(&env.ix(u64::MAX, 0), &env.accounts(frozen));
        assert_code(
            &r,
            code::TOKEN_ACCOUNT_FROZEN,
            &format!("sell_keep/{name}: frozen with keep above the balance"),
        );
    }
}

// ------------------------------------------------------------------ S7: nothing to sell

#[test]
fn s7_nothing_to_sell_is_223() {
    for (name, env) in both() {
        let m = mollusk(env.slot());
        let accounts = env.accounts(env.our_token_account(A));
        for keep in [A, A + 1, u64::MAX] {
            let r = m.process_instruction(&env.ix(keep, 0), &accounts);
            assert_code(&r, code::NOTHING_TO_SELL, &format!("sell_keep/{name}: keep {keep} of {A}"));
            assert!(r.inner_instructions.is_empty(), "223 must not reach pump");
        }
        // A zero balance is 223 too — the account exists, there is simply nothing in it.
        let r = m.process_instruction(&env.ix(0, 0), &env.accounts(env.our_token_account(0)));
        assert_code(&r, code::NOTHING_TO_SELL, &format!("sell_keep/{name}: balance 0, keep 0"));
        // keep = A − 1 sells exactly 1.
        let r = m.process_instruction(&env.ix(A - 1, 0), &accounts);
        assert_success(&r, &format!("sell_keep/{name}: keep A-1 sells 1"));
        let ev = trade_event(&r).expect("TradeEvent");
        assert_eq!(ev.token_amount, 1, "keep A-1 must sell exactly 1 token");
    }
}

// ------------------------------------------------------------------ S8 / S9: the sale

#[test]
fn s8_keep_zero_sells_everything() {
    for (name, env) in both() {
        let m = mollusk(env.slot());
        let accounts = env.accounts(env.our_token_account(A));

        let r = m.process_instruction(&env.ix(0, 0), &accounts);
        if custom(&r).is_some() {
            for l in logs(&m) {
                println!("LOG {l}");
            }
        }
        assert_success(&r, &format!("sell_keep/{name}: keep 0, min 0"));
        assert_no_panic(&r, &format!("sell_keep/{name}: keep 0, min 0"));

        // The CPI we built, byte for byte: 33e685a4017f83ad ‖ sell_amount ‖ min_sol_out.
        let mut want = Vec::from(&[0x33u8, 0xe6, 0x85, 0xa4, 0x01, 0x7f, 0x83, 0xad][..]);
        want.extend_from_slice(&A.to_le_bytes());
        want.extend_from_slice(&0u64.to_le_bytes());
        assert!(
            inner_datas(&r).iter().any(|d| *d == want),
            "sell_keep/{name}: the 24-byte sell payload is not among {:?}",
            inner_prefixes(&r)
        );
        // pump's own three inner CPIs.
        assert!(has_inner_prefix(&r, &PFEE_DISC), "{name}: no fee-program CPI");
        assert!(
            inner_datas(&r).iter().any(|d| d.first() == Some(&TRANSFER_CHECKED) && d.len() == 10),
            "{name}: no TransferChecked"
        );
        assert!(
            has_inner_prefix(&r, &[EVENT_CPI_TAG.as_slice(), TRADE_EVENT_DISC.as_slice()].concat()),
            "{name}: no TradeEvent self-CPI"
        );

        // The event, to the unit.
        let ev = trade_event(&r).expect("TradeEvent");
        assert_eq!(ev.token_amount, A, "{name}: sold exactly the balance");
        assert_eq!(ev.mint, env.mint);
        assert_eq!(ev.user, HOT);
        assert!(!ev.is_buy);

        let (vs, vt) = env.virtual_reserves();
        let gross = curve_sell_gross(vs, vt, A as u128);
        assert_eq!(
            ev.sol_amount as u128, gross,
            "{name}: pump's gross is floor(vs·t/(vt+t)) to the unit"
        );
        // studylib's form differs by at most 1 lamport (it floors the product, we floor
        // the difference); that difference IS the tolerance the bot must carry.
        let studylib = curve_sell_sol(vs, vt, A as u128);
        assert!(
            studylib - gross <= 1,
            "{name}: studylib {studylib} vs pump {gross}"
        );
        assert_eq!(
            ev.fee as u128,
            ceil_bps(gross, ev.fee_basis_points as u128),
            "{name}: protocol fee is ceil(gross · bps)"
        );
        assert_eq!(
            ev.creator_fee as u128,
            ceil_bps(gross, ev.creator_fee_basis_points as u128),
            "{name}: creator fee is ceil(gross · bps)"
        );
        let net = curve_net(gross, ev.fee_basis_points as u128, ev.creator_fee_basis_points as u128);
        assert_eq!(ev.net() as u128, net);

        // The account is emptied, not closed — the top-level CloseAccount does that.
        let post = account_of(&r, &SEEDED).expect("seeded account");
        assert_eq!(token_balance(&post), 0, "{name}: balance after keep 0");
        assert_eq!(post.owner, env.token_program, "{name}: owner unchanged");
        assert_eq!(post.data.len(), seeded_space(&env.token_program));

        // Where every lamport went.  The event's `fee` is SPLIT between the normal fee
        // recipient (index 1) and the buyback recipient (index 15), half each; the
        // creator vault takes `creator_fee`; `hot` takes the rest.
        let mut flows: Vec<(String, i128)> = Vec::new();
        for (key, before) in &accounts {
            let after = account_of(&r, key).unwrap_or_default();
            let delta = after.lamports as i128 - before.lamports as i128;
            if delta != 0 {
                flows.push((key.to_string(), delta));
            }
        }
        flows.sort();
        record(&format!("sell_keep/{name}/lamport_flows"), &format!("{flows:?}"));
        for line in inner_detail(&r) {
            record(&format!("sell_keep/{name}/inner"), &line);
        }

        let hot = account_of(&r, &HOT).expect("hot");
        let received = hot.lamports - HOT_START_LAMPORTS;
        record(
            &format!("sell_keep/{name}/payout"),
            &format!(
                "gross={} protocol_fee={} creator_fee={} event_net={} hot_received={received}",
                ev.sol_amount,
                ev.fee,
                ev.creator_fee,
                ev.net()
            ),
        );
        // Conservation: the curve pays out exactly what everyone else receives.
        let curve_delta: i128 = {
            let key = env.fixture.key("bonding_curve");
            let before = env.fixture.account("bonding_curve").lamports as i128;
            account_of(&r, &key).expect("curve").lamports as i128 - before
        };
        let others: i128 = flows
            .iter()
            .filter(|(k, _)| *k != env.fixture.key("bonding_curve").to_string())
            .map(|(_, d)| *d)
            .sum();
        assert_eq!(-curve_delta, others, "{name}: lamports are conserved");
        // The payout, to the unit — with the LIVE rent rate set in the harness (see
        // `set_live_rent`; at Mollusk's default rate pump charges the seller a phantom
        // 524,520-lamport curve top-up that mainnet would not).
        assert_eq!(
            received,
            ev.net(),
            "{name}: hot receives exactly the event's net payout"
        );
        // The protocol fee is split evenly between the fee recipient and the buyback
        // recipient; nothing else leaves the curve.
        let to_fee_recipient = flows
            .iter()
            .find(|(k, _)| *k == env.fixture.key(&format!("fee_recipient_{}", env.fee_recipient_index)).to_string())
            .map(|(_, d)| *d)
            .unwrap_or(0);
        let to_buyback = flows
            .iter()
            .find(|(k, _)| *k == env.fixture.key(&format!("buyback_fee_recipient_{}", env.buyback_index)).to_string())
            .map(|(_, d)| *d)
            .unwrap_or(0);
        assert_eq!(
            to_fee_recipient + to_buyback,
            ev.fee as i128,
            "{name}: the event's fee is what the two recipients receive together"
        );
        assert!(
            (to_fee_recipient - to_buyback).abs() <= 1,
            "{name}: the protocol fee is split evenly ({to_fee_recipient} / {to_buyback})"
        );

        pin_cu(
            &r,
            if name == "t22" { CU_SELL_KEEP_T22 } else { CU_SELL_KEEP_LEGACY },
            &format!("sell_keep/{name}/keep0_min0"),
        );
        record(
            &format!("sell_keep/{name}/economics"),
            &format!(
                "A={A} gross={gross} studylib={studylib} fee_bps={} fee={} creator_bps={} creator_fee={} net={}",
                ev.fee_basis_points, ev.fee, ev.creator_fee_basis_points, ev.creator_fee, ev.net()
            ),
        );
    }
}

#[test]
fn s8_keep_k_leaves_exactly_k() {
    for (name, env) in both() {
        let m = mollusk(env.slot());
        let accounts = env.accounts(env.our_token_account(A));
        for keep in [1u64, 1_000, A / 2, A - 1] {
            let r = m.process_instruction(&env.ix(keep, 0), &accounts);
            assert_success(&r, &format!("sell_keep/{name}: keep {keep}"));
            let post = account_of(&r, &SEEDED).expect("seeded");
            assert_eq!(token_balance(&post), keep, "{name}: post balance for keep {keep}");
            let ev = trade_event(&r).expect("TradeEvent");
            assert_eq!(ev.token_amount, A - keep, "{name}: sold A − keep");
        }
    }
}

/// T-S8c: which quantity does pump compare `min_sol_output` against — the gross payout or
/// the net after fees?  The answer decides how the bot prices every exit.
#[test]
fn s8c_min_sol_out_is_compared_against_the_net() {
    for (name, env) in both() {
        let m = mollusk(env.slot());
        let accounts = env.accounts(env.our_token_account(A));

        let r = m.process_instruction(&env.ix(0, 0), &accounts);
        assert_success(&r, "baseline");
        let ev = trade_event(&r).expect("TradeEvent");
        let (gross, net) = (ev.sol_amount, ev.net());
        assert!(net < gross);

        // Exactly the net: accepted.
        let r = m.process_instruction(&env.ix(0, net), &accounts);
        assert_success(&r, &format!("sell_keep/{name}: min == net({A})"));
        // One lamport more: rejected by pump, not by us.
        let r = m.process_instruction(&env.ix(0, net + 1), &accounts);
        assert_code(
            &r,
            code::PUMP_TOO_LITTLE_SOL_RECEIVED,
            &format!("sell_keep/{name}: min == net + 1"),
        );
        // The gross would only be accepted if pump compared the gross — it does not.
        let r = m.process_instruction(&env.ix(0, gross), &accounts);
        assert_code(
            &r,
            code::PUMP_TOO_LITTLE_SOL_RECEIVED,
            &format!("sell_keep/{name}: min == gross"),
        );
        record(
            &format!("sell_keep/{name}/T-S8c"),
            &format!("gross={gross} net={net} min=net→ok min=net+1→6003 min=gross→6003"),
        );

        // The program itself enforces no floor: min = 0 succeeds, by design.
        let r = m.process_instruction(&env.ix(0, 0), &accounts);
        assert_success(&r, &format!("sell_keep/{name}: min 0 is the builder's problem"));
    }
}

/// WHY `hot` is not paid the TradeEvent's net on every coin.  Recorded, size by size, so
/// the bot's position book uses the right number — SPEC_CORE §9 asks for the payout "to
/// the unit", and the unit differs from the event on the Token-2022 fixture.
#[test]
fn s8_payout_decomposition_by_size() {
    for (name, env) in both() {
        let m = mollusk(env.slot());
        let curve_key = env.fixture.key("bonding_curve");
        let curve_before = env.fixture.account("bonding_curve");
        for a in [1_000_000_000u64, 100_000_000_000, 1_000_000_000_000, A, 20_000_000_000_000] {
            let accounts = env.accounts(env.our_token_account(a));
            let r = m.process_instruction(&env.ix(0, 0), &accounts);
            assert_success(&r, &format!("sell_keep/{name}: A={a}"));
            let ev = trade_event(&r).expect("TradeEvent");
            let hot =
                account_of(&r, &HOT).expect("hot").lamports as i128 - HOT_START_LAMPORTS as i128;
            let curve_after = account_of(&r, &curve_key).expect("curve");
            let topup = ev.net() as i128 - hot;
            record(
                &format!("sell_keep/{name}/payout_by_size"),
                &format!(
                    "A={a} gross={} fee={} creator_fee={} event_net={} hot={hot} \
                     hot_to_curve_topup={topup} curve_len={}→{} curve_lamports={}→{}",
                    ev.sol_amount,
                    ev.fee,
                    ev.creator_fee,
                    ev.net(),
                    curve_before.data.len(),
                    curve_after.data.len(),
                    curve_before.lamports,
                    curve_after.lamports,
                ),
            );
        }
    }
}

/// A completed curve can never be sold on the curve again: pump's own 6005, at OUR index,
/// which is the bot's trigger to switch to the §7.3 migrated-sell template.
#[test]
fn s9_completed_curve_is_6005() {
    let env = CompletedCurve::load(T22_FIXTURE);
    let m = mollusk(env.slot());
    let accounts = env.accounts(env.our_token_account(A));
    let r = m.process_instruction(&env.ix(0, 0), &accounts);
    for l in logs(&m) {
        println!("LOG {l}");
    }
    assert_no_panic(&r, "sell_keep: completed curve");
    record("sell_keep/completed_curve", &describe(&r));
    assert_code(&r, code::PUMP_BONDING_CURVE_COMPLETE, "sell_keep: completed curve");
}

/// Nothing our own code does writes an account: on every failing path the seeded account
/// and the curve are byte-identical afterwards.
#[test]
fn failures_touch_nothing() {
    let env = t22();
    let m = mollusk(env.slot());
    let seeded = env.our_token_account(A);
    let accounts = env.accounts(seeded.clone());

    // 223: the program returns before the CPI.
    let r = m.process_instruction(&env.ix(A, 0), &accounts);
    assert_code(&r, code::NOTHING_TO_SELL, "keep == A");
    let post = account_of(&r, &SEEDED).expect("seeded");
    assert_eq!(post.data, seeded.data, "seeded data untouched");
    assert_eq!(post.lamports, seeded.lamports, "seeded lamports untouched");
    let hot = account_of(&r, &HOT).expect("hot");
    assert_eq!(hot.lamports, HOT_START_LAMPORTS, "hot untouched");
    let curve_before = env.fixture.account("bonding_curve");
    let curve_after = account_of(&r, &env.fixture.key("bonding_curve")).expect("curve");
    assert_eq!(curve_after.lamports, curve_before.lamports, "curve untouched");
    assert_eq!(curve_after.data, curve_before.data, "curve data untouched");
}
