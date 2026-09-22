//! Harness smoke test: prove the fixtures load, the real binaries execute, and one
//! `sell_keep` against the real pump.fun program on a real open bonding curve lands.
//! Everything else in SPEC_CORE §9 builds on this.

use mollusk_svm::result::ProgramResult;
use svm_tests::{mollusk_env::*, *};

fn t22_fixture() -> CurveEnv {
    CurveEnv::load("curve_DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump.json")
}

#[test]
fn fixtures_load_and_are_consistent() {
    let env = t22_fixture();
    assert_eq!(env.token_program, TOKEN22);
    let (vs, vt) = env.virtual_reserves();
    assert!(vs > 30_000_000_000, "vs {vs}");
    assert!(vt > 0);
    // The bonding curve really is open and SOL-quoted.
    assert!(!env.fixture.json["curve_state"]["complete"].as_bool().unwrap());
    assert_eq!(
        env.fixture.json["curve_state"]["quote_mint"].as_str().unwrap(),
        "11111111111111111111111111111111"
    );
    // The `bonding_curve_v2` PDA does not exist on chain and is passed anyway.
    let bcv2 = env.fixture.account("bonding_curve_v2");
    assert_eq!((bcv2.lamports, bcv2.data.len()), (0, 0));
    println!("slot {} mint {} vs {vs} vt {vt}", env.slot(), env.mint);
}

#[test]
fn dispatch_rejects_bad_data_without_touching_accounts() {
    let env = t22_fixture();
    let mollusk = mollusk(env.slot());
    let accounts = env.accounts(env.our_token_account(1_000_000));
    for (data, want) in [
        (vec![], code::BAD_DATA_LENGTH),
        (vec![0x04u8], code::UNKNOWN_OPCODE),
        (ix_data(0x04, 0, 0), code::UNKNOWN_OPCODE),
        (ix_data(OP_SELL_KEEP, 0, 0)[..16].to_vec(), code::BAD_DATA_LENGTH),
    ] {
        let mut ix = env.ix(0, 0);
        ix.data = data.clone();
        let r = mollusk.process_instruction(&ix, &accounts);
        assert_code(&r, want, &format!("dispatch {data:02x?}"));
    }
}

#[test]
fn sell_keep_against_the_real_pump_program() {
    let env = t22_fixture();
    let mollusk = mollusk(env.slot());
    let balance: u64 = 5_000_000_000_000;
    let accounts = env.accounts(env.our_token_account(balance));

    // keep 0, no floor: the sale must succeed and empty our account.
    let r = mollusk.process_instruction(&env.ix(0, 0), &accounts);
    if !matches!(r.program_result, ProgramResult::Success) {
        for l in logs(&mollusk) {
            println!("LOG {l}");
        }
    }
    assert_success(&r, "sell_keep keep=0 min=0");
    println!("inner: {:?}", inner_prefixes(&r));

    let ev = trade_event(&r).expect("TradeEvent in the pump self-CPI");
    println!("event {ev:?}");
    assert_eq!(ev.token_amount, balance, "sold exactly the balance");
    assert_eq!(ev.mint, env.mint);
    assert_eq!(ev.user, HOT);
    assert!(!ev.is_buy);

    // The curve formula from studylib.py, to the unit.
    let (vs, vt) = env.virtual_reserves();
    let gross = curve_sell_sol(vs, vt, balance as u128);
    println!(
        "gross formula {gross} vs event {} (delta {})",
        ev.sol_amount,
        ev.sol_amount as i128 - gross as i128
    );

    let post = account_of(&r, &SEEDED).expect("seeded account");
    assert_eq!(token_balance(&post), 0);

    record(
        "smoke/sell_keep_t22",
        &format!(
            "cu={} gross={} formula={} fee_bps={} fee={} creator_bps={} creator_fee={} net={}",
            r.compute_units_consumed,
            ev.sol_amount,
            gross,
            ev.fee_basis_points,
            ev.fee,
            ev.creator_fee_basis_points,
            ev.creator_fee,
            ev.net()
        ),
    );
}
