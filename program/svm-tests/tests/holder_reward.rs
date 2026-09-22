//! **T-B9h** (`program/SPEC.md:1151`, Q-C2 `:1296`; DECISIONS 52; `bot/facts/holder_rewards.md`
//! §4(2) item 4) — the case that pins the `is_holder_reward` derivation, specified in Phase 1 and
//! never built until now.
//!
//! On a holder-reward coin pump stores `PDA(PUMP, ["holder-rewards", mint])` as the curve's
//! creator, so the account the 30 bps creator fee is paid into is
//! `PDA(PUMP, ["creator-vault", PDA(PUMP, ["holder-rewards", mint])])` — derived twice.  **The
//! program needs no change for any of this**: it derives no PDA and forwards `creator_vault`
//! verbatim (SPEC_CORE §4), so what is under test is the BOT's derivation, executed against the
//! real mainnet pump.fun binary and a real holder-reward curve.
//!
//! Fixture: `program/fixtures/curve_holder_45frLahF…json`, dumped read-only from mainnet at slot
//! 448,464,325 by `dump_fixtures_extra.py holder` — an open, SOL-quoted 151-byte `BondingCurve`
//! with byte 124 set (`bot/facts/templates.md:246`), 17.5 SOL of real reserves.

use mollusk_svm::result::ProgramResult;
use solana_instruction::AccountMeta;
use solana_pubkey::Pubkey;
use svm_tests::{mollusk_env::*, *};

const HOLDER_FIXTURE: &str = "curve_holder_45frLahFpZEvtiJuBYfgPi9FDPe7sjvR4jZvfMngajgU.json";

/// The balance the seeded account holds: 1e12 base units, far inside the curve's real reserves.
const A: u64 = 1_000_000_000_000;

fn env() -> CurveEnv {
    CurveEnv::load(HOLDER_FIXTURE)
}

/// `PDA(PUMP, ["holder-rewards", mint])` — the seed the IDL declares for
/// `distribute_fee_to_holders` (`program/facts/spec_evidence.md:294-296`).
fn holder_rewards_pda(mint: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"holder-rewards", mint.as_ref()], &PUMP).0
}

fn creator_vault_pda(creator: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"creator-vault", creator.as_ref()], &PUMP).0
}

/// T-B9h, first half: the fixture's own bytes say the curve's creator IS the holder-rewards PDA,
/// and the vault the templates address is that PDA's vault.
#[test]
fn t_b9h_curve_creator_is_the_holder_rewards_pda() {
    let e = env();
    assert_eq!(e.fixture.u64_at(&["curve_state", "is_holder_reward"]), 1, "the fixture must be a holder-reward coin");
    assert_eq!(e.fixture.u64_at(&["curve_state", "is_cashback_coin"]), 0, "16-account sell, not the cashback form");
    assert_eq!(e.fixture.str_field("mint"), e.mint.to_string());

    let stored = parse_pubkey(e.fixture.json["curve_state"]["creator"].as_str().expect("creator"));
    let hr = holder_rewards_pda(&e.mint);
    assert_eq!(stored, hr, "BondingCurve.creator == PDA(PUMP, [\"holder-rewards\", mint])");
    assert_eq!(e.fixture.key("creator_vault"), creator_vault_pda(&hr), "creator_vault is derived from THAT PDA");

    record(
        "holder_reward/derivation",
        &format!("mint={} curve_creator={hr} creator_vault={}", e.mint, e.fixture.key("creator_vault")),
    );
}

/// T-B9h, second half: a `sell_keep` carrying the doubly-derived `creator_vault` succeeds on the
/// real binary, the `TradeEvent` names the PDA as creator, and the creator fee is credited to that
/// vault to the lamport — the REDIRECT of `bot/facts/holder_rewards.md` §3, on chain.
#[test]
fn t_b9h_sell_with_the_derived_creator_vault_succeeds() {
    let e = env();
    let m = mollusk(e.slot());
    let accounts = e.accounts(e.our_token_account(A));
    let vault = e.fixture.key("creator_vault");
    let vault_before = accounts.iter().find(|(k, _)| *k == vault).map(|(_, a)| a.lamports).expect("the vault is in the account set");

    let r = m.process_instruction(&e.ix(0, 0), &accounts);
    if custom(&r).is_some() {
        for l in logs(&m) {
            println!("LOG {l}");
        }
    }
    assert_success(&r, "T-B9h: sell_keep(0, 0) on the holder-reward curve");
    assert_no_panic(&r, "T-B9h: sell_keep(0, 0) on the holder-reward curve");

    let ev = trade_event(&r).expect("TradeEvent");
    assert!(!ev.is_buy);
    assert_eq!(ev.mint, e.mint);
    assert_eq!(ev.token_amount, A, "keep 0 sells the whole balance");
    assert_eq!(ev.creator, holder_rewards_pda(&e.mint), "the event's creator is the holder-rewards PDA");
    assert_eq!(ev.creator_fee_basis_points, 30, "SOL-quote holder-reward coins charge 30 bps");

    // the gross and the two fees, by the harness's own formula (`svm_tests::curve_*`)
    let (vsr, vtr) = e.virtual_reserves();
    let gross = curve_sell_gross(vsr, vtr, A as u128);
    assert_eq!(gross, ev.sol_amount as u128, "the lib gross == pump's own");
    assert_eq!(ceil_bps(gross, ev.creator_fee_basis_points as u128), ev.creator_fee as u128);

    // the redirect lands in the DOUBLY-DERIVED vault, to the lamport
    let vault_after = account_of(&r, &vault).expect("the vault after the sale").lamports;
    assert_eq!(vault_after - vault_before, ev.creator_fee, "creator_fee credited to PDA(creator-vault, holder-rewards PDA)");

    record("holder_reward/t_b9h_sell", &format!("{} creator_fee={} cu={}", describe(&r), ev.creator_fee, r.compute_units_consumed));
}

/// The derivation is load-bearing: the same sell with a `creator_vault` derived from anything else
/// — as it would be if the bot took the launch's `creator` ARGUMENT verbatim (DECISIONS 52(d):
/// that matches 0 of 53) — does not succeed.  pump's own verdict is recorded, not asserted as a
/// particular code.
#[test]
fn t_b9h_a_wrong_creator_vault_does_not_sell() {
    let e = env();
    let m = mollusk(e.slot());
    let hr = holder_rewards_pda(&e.mint);

    // stand-ins for "not the curve's creator": the mint's own vault, and the trader's.
    for (name, wrong_creator) in [("mint", e.mint), ("hot", HOT)] {
        let wrong = creator_vault_pda(&wrong_creator);
        assert_ne!(wrong, e.fixture.key("creator_vault"));
        let mut accounts = e.accounts(e.our_token_account(A));
        accounts.push((wrong, solana_account::Account::default()));
        let mut ix = e.ix(0, 0);
        ix.accounts[8] = AccountMeta::new(wrong, false); // index 8 = creator_vault (`sell_keep_metas`)
        let r = m.process_instruction(&ix, &accounts);
        assert!(
            !matches!(r.program_result, ProgramResult::Success),
            "T-B9h negative ({name}): a vault derived from {wrong_creator} must not sell"
        );
        assert_no_panic(&r, &format!("T-B9h negative ({name})"));
        record(&format!("holder_reward/wrong_vault_{name}"), &describe(&r));
    }

    record("holder_reward/right_vault", &format!("{}", creator_vault_pda(&hr)));
}
