//! bot/SPEC.md §10.2: one case per row of the §4.3 table, built from the worked examples in
//! `tests/fixtures/{axiom,padre,pumpfun_mobile,gmgn}_verified.json` (data hex copied verbatim;
//! account lists laid out at the indices the JSONs verified).

mod common;

use common::*;
use hft_bot::detector::tier2::{AXIOM, GMGN_PUMP, PADRE, PADRE_VALIDATE_NONCE_DISC, PUMP_MOBILE};
use hft_bot::detector::{cross_check, CrossCheck, Detector, DiscardReason, Outcome, Terminal, Trigger};
use hft_bot::frame::{kind, Record, Source};
use hft_bot::ingest::Pipeline;
use hft_bot::list::ListHandle;
use hft_bot::streams::wsframe::PreconfFrame;
use hft_bot::types::{Lane, Side, StreamId, Venue};
use hft_bot::wire::events::{decode_event, Event};
use hft_bot::wire::{self, BUY_EXACT_SOL_IN_DISC, EXTEND_ACCOUNT_DISC, PAMM, PUMP, SELL_DISC, TOKEN22, USDC, WSOL};
use solana_pubkey::Pubkey;
use solana_signer::Signer;

const JUPITER: &str = "JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4";

fn mint() -> Pubkey {
    "hb7QGttC8sXSQVAymn7aRdtbN3kdDwbQyihtHiipump".parse().expect("mint")
}

fn curve() -> Pubkey {
    wire::bonding_curve(&mint())
}

fn pool() -> Pubkey {
    wire::canonical_pool(&mint())
}

fn trigger(o: Outcome) -> Trigger {
    match o {
        Outcome::Trigger(t) => *t,
        other => panic!("expected a trigger, got {other:?}"),
    }
}

fn discard(o: Outcome) -> (Terminal, DiscardReason) {
    match o {
        Outcome::Discard { terminal, why } => (terminal, why),
        other => panic!("expected a discard, got {other:?}"),
    }
}

fn sample_hex(v: &serde_json::Value, path: &[&str], i: usize) -> Vec<u8> {
    let mut cur = v;
    for p in path {
        cur = &cur[p];
    }
    hex(cur["samples"][i]["hex"].as_str().expect("hex"))
}

// ------------------------------------------------------------------ Axiom

fn axiom_curve_accounts(user: Pubkey) -> Vec<Pubkey> {
    // `axiom_verified.json` routes.21.axiom_accounts: 32; user [0,1,14]; pump [5,19]; mint 10; curve 11; ata 13
    accounts(32, &[(0, user), (1, user), (14, user), (5, PUMP), (19, PUMP), (10, mint()), (11, curve()), (13, dummy(777))])
}

#[test]
fn axiom_21_buy_p1_exact() {
    let f = fixture("axiom_verified.json");
    let data = sample_hex(&f, &["routes", "21"], 0);
    let user = kp(1);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = legacy(&user, &[], &[ix(AXIOM, &axiom_curve_accounts(user.pubkey()), &[user.pubkey()], data)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.terminal, Terminal::Axiom);
    assert_eq!((t.side, t.venue), (Side::Buy, Venue::Curve));
    assert_eq!(t.size_lamports, 2_475_000_000, "p1 = SOL delivered to pump, fee-inclusive");
    assert!(t.size_exact);
    assert_eq!(t.key.mint, mint());
    assert_eq!(t.curve_or_pool, curve());
    assert_eq!(t.key.lead, user.pubkey());
    assert_eq!(t.lead_token_account, Some(dummy(777)));
    assert_eq!((t.key.lane, t.key.slot, t.key.lead_txi), (Lane::W, 444_527_601, 612));
}

#[test]
fn axiom_1a_sell_upper_bound() {
    let f = fixture("axiom_verified.json");
    let data = sample_hex(&f, &["routes", "1a"], 0);
    let user = kp(1);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = legacy(&user, &[], &[ix(AXIOM, &axiom_curve_accounts(user.pubkey()), &[user.pubkey()], data)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.terminal, Terminal::Axiom);
    assert_eq!(t.side, Side::Sell);
    assert_eq!(t.size_lamports, 528_484_638_282);
    assert!(!t.size_exact, "a router-declared sell size is an upper bound (FLASH clamps)");
    // the route byte and the is_sell byte must agree: [1a] with is_sell = 0 is drift
    let mut bad = sample_hex(&f, &["routes", "1a"], 0);
    bad[17] = 0;
    let tx = legacy(&user, &[], &[ix(AXIOM, &axiom_curve_accounts(user.pubkey()), &[user.pubkey()], bad)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Axiom, DiscardReason::LayoutDrift));
}

#[test]
fn axiom_1f00_amm_buy() {
    let f = fixture("axiom_verified.json");
    let data = sample_hex(&f, &["routes", "1f00_buy"], 0);
    let user = kp(1);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    // routes.1f00_buy.axiom_accounts: 44; user [1,10]; amm [5,25]; pool 9; mint 12; quote 13; user_base_ata 14
    let accts = accounts(44, &[(1, user.pubkey()), (10, user.pubkey()), (5, PAMM), (25, PAMM), (9, pool()), (12, mint()), (13, WSOL), (14, dummy(778))]);
    let tx = legacy(&user, &[], &[ix(AXIOM, &accts, &[user.pubkey()], data)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.terminal, Terminal::Axiom);
    assert_eq!((t.side, t.venue), (Side::Buy, Venue::Amm));
    assert_eq!(t.size_lamports, 5_940_000, "WSOL spent, gross");
    assert!(t.size_exact);
    assert_eq!(t.key.mint, mint());
    assert_eq!(t.curve_or_pool, pool());
    assert_eq!(t.lead_token_account, Some(dummy(778)));
    // the AMM sell form on the same layout is a bound
    let sell = sample_hex(&f, &["routes", "1f00_sell"], 0);
    let tx = legacy(&user, &[], &[ix(AXIOM, &accts, &[user.pubkey()], sell)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.side, t.size_exact, t.size_lamports), (Side::Sell, false, 21_059_239_908_306));
}

#[test]
fn axiom_usdc_route_discarded() {
    let f = fixture("axiom_verified.json");
    let user = kp(1);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    // routes.0d2500: 55 accounts; Raydium at 5; pump [15,45]; mint 20; user [1,13,32]
    let accts = accounts(55, &[(1, user.pubkey()), (13, user.pubkey()), (32, user.pubkey()), (15, PUMP), (45, PUMP), (20, mint())]);
    for route in ["0d2500", "240d00", "1f0d00"] {
        let data = sample_hex(&f, &["routes", route], 0);
        let tx = legacy(&user, &[], &[ix(AXIOM, &accts, &[user.pubkey()], data)]);
        assert_eq!(discard(detect(&tx, &l)), (Terminal::Axiom, DiscardReason::UsdcQuote), "{route}");
    }
    // a non-pump route (`29 39`) that still references pump somewhere is Unknown, not a trade
    let mut d = vec![0x00u8];
    d.extend_from_slice(&1u64.to_le_bytes());
    d.extend_from_slice(&0u64.to_le_bytes());
    d.extend_from_slice(&[1, 2, 0x29, 0x39]);
    d.extend_from_slice(&[0u8; 59]);
    d.extend_from_slice(&[0x32, 0x00]);
    let tx = legacy(&user, &[], &[ix(AXIOM, &accts, &[user.pubkey()], d)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Axiom, DiscardReason::Unknown));
}

// ------------------------------------------------------------------ Padre

fn validate_nonce(user: Pubkey, nonce: u16) -> solana_instruction::Instruction {
    let mut d = PADRE_VALIDATE_NONCE_DISC.to_vec();
    d.extend_from_slice(&nonce.to_le_bytes());
    ix(PADRE, &[dummy(500), user], &[user], d)
}

fn padre_buy_accounts(user: Pubkey) -> Vec<Pubkey> {
    // V2BuyExactInPumpFun: 29; curve 0; global 1; base mint 2; quote 3; user 14; ata 15; program 27
    accounts(29, &[(0, curve()), (2, mint()), (3, WSOL), (14, user), (15, dummy(779)), (27, PUMP)])
}

#[test]
fn padre_a0bb_buy_mint_at_2() {
    let f = fixture("padre_verified.json");
    let data = sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFun"], 0);
    let user = kp(2);
    let l = list(&[(user.pubkey(), "wallet", "strict")]);
    let tx = legacy(&user, &[], &[validate_nonce(user.pubkey(), 0xa4c2), ix(PADRE, &padre_buy_accounts(user.pubkey()), &[user.pubkey()], data)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.terminal, Terminal::Padre);
    assert_eq!((t.side, t.venue), (Side::Buy, Venue::Curve));
    assert_eq!(t.size_lamports, 10_000_000);
    assert!(t.size_exact);
    assert_eq!(t.key.mint, mint(), "mint at 2, not ta[1] (global)");
    assert_eq!(t.ix_index, 1);
    assert_eq!(t.dedup, Some((user.pubkey(), 0xa4c2)));
    assert_eq!(t.lead_token_account, Some(dummy(779)));
}

#[test]
fn padre_9ae7_sell_mint_at_3() {
    let f = fixture("padre_verified.json");
    let data = sample_hex(&f, &["padre_instructions", "V2SellExactInPumpFun"], 0);
    let user = kp(2);
    let l = list(&[(user.pubkey(), "wallet", "strict")]);
    // 29; curve 0; abc 1; global 2; base mint 3; quote 4; user 15; program 27
    let accts = accounts(29, &[(0, curve()), (3, mint()), (4, WSOL), (15, user.pubkey()), (27, PUMP)]);
    let tx = legacy(&user, &[], &[validate_nonce(user.pubkey(), 7), ix(PADRE, &accts, &[user.pubkey()], data)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.terminal, t.side), (Terminal::Padre, Side::Sell));
    assert_eq!(t.size_lamports, 270_768_978_968);
    assert!(t.size_exact, "over-balance sells fail (6023), no clamp");
    assert_eq!(t.key.mint, mint(), "mint at 3");
    assert_eq!(t.lead_token_account, None);
}

#[test]
fn padre_duplicate_nonce_skipped() {
    let f = fixture("padre_verified.json");
    let data = sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFun"], 1);
    let user = kp(2);
    let l = list(&[(user.pubkey(), "wallet", "strict")]);
    let tx = legacy(&user, &[], &[validate_nonce(user.pubkey(), 0x8846), ix(PADRE, &padre_buy_accounts(user.pubkey()), &[user.pubkey()], data)]);
    let mut d = Detector::new();
    let mut v = view(&tx);
    assert!(matches!(d.detect(&mut v, &l, &ctx(1, 1)), Outcome::Trigger(_)));
    // review A1 (2026-10-03) — this test asserted `Duplicate` for the second sight of a key
    // whatever was done with the first, which is the defect: a first copy that is only a held
    // sighting must not make the ring swallow the copy that carries the outcome.  A copy is a
    // duplicate once the intent was DECIDED (ingest calls `mark_decided`), and only when it is
    // another transaction of it (Padre's multicast: its own signature, the same nonce)
    let mut copy = v.clone();
    copy.signature[0] ^= 0xff;
    assert!(matches!(d.detect(&mut copy, &l, &ctx(1, 2)), Outcome::Trigger(_)), "not decided yet: the copy reaches ingest");
    d.mark_decided((user.pubkey(), 0x8846), &v.signature);
    // a second copy (Padre multicasts byte-identical copies) is a duplicate, whatever its slot
    match d.detect(&mut copy, &l, &ctx(2, 5)) {
        Outcome::Duplicate { terminal, dedup } => {
            assert_eq!(terminal, Terminal::Padre);
            assert_eq!(dedup, (user.pubkey(), 0x8846));
        }
        other => panic!("{other:?}"),
    }
    // a different nonce is a new trade
    let tx2 = legacy(&user, &[], &[validate_nonce(user.pubkey(), 0x8847), ix(PADRE, &padre_buy_accounts(user.pubkey()), &[user.pubkey()], sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFun"], 1))]);
    assert!(matches!(d.detect(&mut view(&tx2), &l, &ctx(2, 6)), Outcome::Trigger(_)));
    assert_eq!(d.dedup_len(), 2);
    // a top-level PAMM trade with the marker is Padre's, without it direct
    let amm = sample_hex(&f, &["pumpswap_amm_direct_top_level", "buy_exact_quote_in"], 0);
    let amm_accts = accounts(17, &[(0, pool()), (1, user.pubkey()), (3, mint()), (4, WSOL), (5, dummy(780)), (16, PAMM)]);
    let with_marker = legacy(&user, &[], &[validate_nonce(user.pubkey(), 9), ix(PAMM, &amm_accts, &[user.pubkey()], amm.clone())]);
    let t = trigger(d.detect(&mut view(&with_marker), &l, &ctx(3, 1)));
    assert_eq!((t.terminal, t.venue, t.size_lamports), (Terminal::Padre, Venue::Amm, 150_000_000));
    let without = legacy(&user, &[], &[ix(PAMM, &amm_accts, &[user.pubkey()], amm)]);
    let t = trigger(d.detect(&mut view(&without), &l, &ctx(3, 2)));
    assert_eq!((t.terminal, t.dedup), (Terminal::Direct, None));
}

#[test]
fn padre_exact_out_discarded() {
    let f = fixture("padre_verified.json");
    let user = kp(2);
    let l = list(&[(user.pubkey(), "wallet", "strict")]);
    let accts = accounts(29, &[(0, curve()), (3, mint()), (4, WSOL), (15, user.pubkey()), (27, PUMP)]);
    let data = sample_hex(&f, &["padre_instructions", "V2SellExactOutPumpFun"], 0);
    let tx = legacy(&user, &[], &[validate_nonce(user.pubkey(), 1), ix(PADRE, &accts, &[user.pubkey()], data)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Padre, DiscardReason::ExactOut));
    let wsol = sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFunWsol"], 0);
    let tx = legacy(&user, &[], &[validate_nonce(user.pubkey(), 2), ix(PADRE, &accts, &[user.pubkey()], wsol)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Padre, DiscardReason::UsdcSettled));
}

// ------------------------------------------------------------------ pump mobile

fn mobile_curve_accounts(user: Pubkey) -> Vec<Pubkey> {
    // BondingCurveV3: 35; global 0; base mint 1; quote 2; curve 10; user 13; ata 14; program 26
    accounts(35, &[(1, mint()), (2, WSOL), (10, curve()), (13, user), (14, dummy(781)), (26, PUMP)])
}

#[test]
fn mobile_cfa2_side_byte_24_settle_25() {
    let f = fixture("pumpfun_mobile_verified.json");
    let user = kp(3);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let buy = sample_hex(&f, &["instructions", "BondingCurveV3"], 0); // "SOL curve, pay SOL"
    assert_eq!((buy[24], buy[25]), (1, 0));
    let tx = legacy(&user, &[], &[ix(PUMP_MOBILE, &mobile_curve_accounts(user.pubkey()), &[user.pubkey()], buy)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.terminal, t.side, t.venue), (Terminal::PumpMobile, Side::Buy, Venue::Curve));
    assert_eq!(t.size_lamports, 48_604_550);
    assert!(t.size_exact);
    assert_eq!(t.key.mint, mint());
    assert_eq!(t.lead_token_account, Some(dummy(781)));
    let sell = sample_hex(&f, &["instructions", "BondingCurveV3"], 4); // "SOL curve sell, receive SOL"
    assert_eq!((sell[24], sell[25]), (0, 0));
    let tx = legacy(&user, &[], &[ix(PUMP_MOBILE, &mobile_curve_accounts(user.pubkey()), &[user.pubkey()], sell)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.side, t.size_lamports, t.size_exact), (Side::Sell, 1_189_100_838_903, true));
    // the AMM form: pool 0, user 1, base 3, quote 4
    let amm_buy = sample_hex(&f, &["instructions", "PumpSwapV3"], 0);
    let accts = accounts(35, &[(0, pool()), (1, user.pubkey()), (3, mint()), (4, WSOL), (5, dummy(782)), (22, PAMM)]);
    let tx = legacy(&user, &[], &[ix(PUMP_MOBILE, &accts, &[user.pubkey()], amm_buy)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.venue, t.size_lamports, t.curve_or_pool), (Venue::Amm, 50_000_000, pool()));
}

#[test]
fn mobile_settle_usdc_discarded() {
    let f = fixture("pumpfun_mobile_verified.json");
    let user = kp(3);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let usdc = sample_hex(&f, &["instructions", "BondingCurveV3"], 1); // "SOL curve, pay USDC": a1 is uUSDC
    assert_eq!((usdc[24], usdc[25]), (1, 1));
    let tx = legacy(&user, &[], &[ix(PUMP_MOBILE, &mobile_curve_accounts(user.pubkey()), &[user.pubkey()], usdc)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::PumpMobile, DiscardReason::UsdcSettled));
    // a USDC-quoted venue (quote ta[2] != WSOL) is out of scope too
    let buy = sample_hex(&f, &["instructions", "BondingCurveV3"], 0);
    let mut accts = mobile_curve_accounts(user.pubkey());
    accts[2] = USDC;
    let tx = legacy(&user, &[], &[ix(PUMP_MOBILE, &accts, &[user.pubkey()], buy)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::PumpMobile, DiscardReason::NonWsolQuote));
}

#[test]
fn mobile_percentage_sell_discarded() {
    let f = fixture("pumpfun_mobile_verified.json");
    let user = kp(3);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let pct = sample_hex(&f, &["instructions", "SellBondingCurvePercentage"], 0);
    assert_eq!(pct.len(), 19);
    let tx = legacy(&user, &[], &[ix(PUMP_MOBILE, &mobile_curve_accounts(user.pubkey()), &[user.pubkey()], pct)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::PumpMobile, DiscardReason::PercentageSell));
    let exact_out = hex("1975bc198deed7f100e1f50500000000dd7a61431c23000000b4c4040000000001");
    let tx = legacy(&user, &[], &[ix(PUMP_MOBILE, &mobile_curve_accounts(user.pubkey()), &[user.pubkey()], exact_out)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::PumpMobile, DiscardReason::ExactOut));
}

#[test]
fn relayer_signed_mobile_lead_is_ta13() {
    let f = fixture("pumpfun_mobile_verified.json");
    let relayer = kp(9);
    let trader = kp(3);
    let l = list(&[(trader.pubkey(), "wallet", "hot")]);
    let buy = sample_hex(&f, &["instructions", "BondingCurveV3"], 0);
    // the relayer pays; the trader signs too and sits at ta[13]
    let tx = legacy(&relayer, &[&trader], &[ix(PUMP_MOBILE, &mobile_curve_accounts(trader.pubkey()), &[trader.pubkey()], buy)]);
    let v = view(&tx);
    assert_eq!(v.signers()[0], relayer.pubkey());
    assert_eq!(v.n_signers, 2);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.key.lead, trader.pubkey(), "the trader, not the fee payer");
    // an unlisted trader under a listed relayer is not the listed wallet trading
    let l2 = list(&[(relayer.pubkey(), "wallet", "hot")]);
    assert_eq!(discard(detect(&tx, &l2)), (Terminal::PumpMobile, DiscardReason::UserNotListed));
}

// ------------------------------------------------------------------ GMGN and direct

fn pump_accounts(user: Pubkey, n: usize) -> Vec<Pubkey> {
    // pump `buy` / `buy_exact_sol_in` / `sell` IDL order: mint 2, curve 3, ata 5, user 6, program 11
    accounts(n, &[(2, mint()), (3, curve()), (5, dummy(783)), (6, user), (11, PUMP)])
}

#[test]
fn gmgn_buy_is_sol_in_not_tokens() {
    let f = fixture("gmgn_verified.json");
    let data = hex("66063d1201daebea00e9a4350000000097d823ad41040000"); // worked_example
    let example = f["instructions"]["GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"]["buy"]["worked_example"].as_str().expect("example");
    assert!(example.contains("900,000,000 lamports"));
    let user = kp(4);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = legacy(&user, &[], &[ix(GMGN_PUMP, &pump_accounts(user.pubkey(), 18), &[user.pubkey()], data.clone())]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.terminal, t.side), (Terminal::GmgnPump, Side::Buy));
    assert_eq!(t.size_lamports, 900_000_000, "SOL in, fee-inclusive — not 900,000,000 tokens");
    assert!(t.size_exact);
    assert_eq!(t.tokens_out, None);
    assert_eq!(t.lead_token_account, Some(dummy(783)));
    // 17 accounts: the layout moved
    let tx = legacy(&user, &[], &[ix(GMGN_PUMP, &pump_accounts(user.pubkey(), 17), &[user.pubkey()], data)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::GmgnPump, DiscardReason::LayoutDrift));
    // the GMGN sell coincides with pump's
    let sell = hex("33e685a4017f83ad18bc160b3f00000021762b0200000000");
    let tx = legacy(&user, &[], &[ix(GMGN_PUMP, &pump_accounts(user.pubkey(), 18), &[user.pubkey()], sell)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.side, t.size_lamports, t.size_exact), (Side::Sell, 270_768_978_968, true));
}

#[test]
fn pump_buy_projects_r1_from_tokens() {
    // the same bytes under PUMP decode as pump's `buy(amount = tokens @8, max_sol_cost @16)`
    let data = hex("66063d1201daebea00e9a4350000000097d823ad41040000");
    let user = kp(4);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], data)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.terminal, t.side), (Terminal::Direct, Side::Buy));
    assert!(!t.size_exact, "max_sol_cost is an upper bound");
    assert_eq!(t.size_lamports, 4_680_124_192_919, "u64@16");
    assert_eq!(t.tokens_out, Some(900_000_000), "u64@8 = tokens out, the R1 projection input");
}

#[test]
fn direct_buy_exact_sol_in() {
    let mut data = BUY_EXACT_SOL_IN_DISC.to_vec();
    data.extend_from_slice(&1_000_000_000u64.to_le_bytes());
    data.extend_from_slice(&123u64.to_le_bytes());
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = v1_tx(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 18), &[user.pubkey()], data.clone())]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.envelope, hft_bot::types::EnvelopeKind::V1);
    assert_eq!((t.terminal, t.side, t.venue), (Terminal::Direct, Side::Buy, Venue::Curve));
    assert_eq!((t.size_lamports, t.size_exact), (1_000_000_000, true));
    assert_eq!(t.lead_token_account, Some(dummy(783)));
    assert_eq!(t.curve_or_pool, curve());
    // the 25th trailing byte (`track_volume`) is accepted: read the first 24 only
    data.push(1);
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 18), &[user.pubkey()], data)]);
    assert_eq!(trigger(detect(&tx, &l)).size_lamports, 1_000_000_000);
    // a listed signer whose transaction touches no pump instruction
    let tx = legacy(&user, &[], &[ix(dummy(600), &[user.pubkey()], &[user.pubkey()], vec![1])]);
    assert_eq!(detect(&tx, &l), Outcome::NoPumpIx);
    // no listed signer at all
    let stranger = kp(6);
    let tx = legacy(&stranger, &[], &[ix(PUMP, &pump_accounts(stranger.pubkey(), 18), &[stranger.pubkey()], BUY_EXACT_SOL_IN_DISC.to_vec())]);
    assert_eq!(detect(&tx, &l), Outcome::NotListed);
}

#[test]
fn direct_v2_non_wsol_quote_discarded() {
    let mut data = hft_bot::detector::tier2::BUY_EXACT_QUOTE_IN_V2_DISC.to_vec();
    data.extend_from_slice(&10_000_000u64.to_le_bytes());
    data.extend_from_slice(&0u64.to_le_bytes());
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    // v2: base mint 1, quote 2, curve 10, user 13, ata 14, program 26
    let ok = accounts(27, &[(1, mint()), (2, WSOL), (10, curve()), (13, user.pubkey()), (14, dummy(784)), (26, PUMP)]);
    let t = trigger(detect(&legacy(&user, &[], &[ix(PUMP, &ok, &[user.pubkey()], data.clone())]), &l));
    assert_eq!((t.size_lamports, t.lead_token_account), (10_000_000, Some(dummy(784))));
    let mut usdc = ok.clone();
    usdc[2] = USDC;
    assert_eq!(discard(detect(&legacy(&user, &[], &[ix(PUMP, &usdc, &[user.pubkey()], data)]), &l)), (Terminal::Direct, DiscardReason::NonWsolQuote));
    // buy_v2 (USDC-quoted) is a discard by discriminator
    let tx = legacy(&user, &[], &[ix(PUMP, &ok, &[user.pubkey()], hft_bot::detector::tier2::BUY_V2_DISC.to_vec())]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Direct, DiscardReason::UsdcQuote));
}

#[test]
fn pamm_inverted_pool_discarded() {
    let f = fixture("padre_verified.json");
    let amm = sample_hex(&f, &["pumpswap_amm_direct_top_level", "buy_exact_quote_in"], 0);
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    // base = WSOL: inverted (55% of AMM trades)
    let inverted = accounts(17, &[(0, pool()), (1, user.pubkey()), (3, WSOL), (4, mint()), (16, PAMM)]);
    assert_eq!(discard(detect(&legacy(&user, &[], &[ix(PAMM, &inverted, &[user.pubkey()], amm.clone())]), &l)), (Terminal::Direct, DiscardReason::Inverted));
    // quote = USDC
    let usdc = accounts(17, &[(0, pool()), (1, user.pubkey()), (3, mint()), (4, USDC), (16, PAMM)]);
    assert_eq!(discard(detect(&legacy(&user, &[], &[ix(PAMM, &usdc, &[user.pubkey()], amm.clone())]), &l)), (Terminal::Direct, DiscardReason::Inverted));
    // a pool that is not the canonical PDA of (mint, WSOL)
    let other = accounts(17, &[(0, dummy(50)), (1, user.pubkey()), (3, mint()), (4, WSOL), (16, PAMM)]);
    assert_eq!(discard(detect(&legacy(&user, &[], &[ix(PAMM, &other, &[user.pubkey()], amm)]), &l)), (Terminal::Direct, DiscardReason::NonCanonicalPool));
}

#[test]
fn jupiter_discarded_counted() {
    let jup: Pubkey = JUPITER.parse().expect("jup");
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let accts = accounts(30, &[(0, user.pubkey()), (12, PUMP), (20, mint())]);
    let tx = legacy(&user, &[], &[ix(jup, &accts, &[user.pubkey()], hex("e517cb977ae3ad2a01000000"))]);
    let (terminal, why) = discard(detect(&tx, &l));
    assert_eq!(why, DiscardReason::Router);
    assert_eq!(terminal, Terminal::Router(jup));
    assert_eq!(terminal.label(), "router:jupiter");
    // an unlabelled router is counted under its own id
    let unl = dummy(999);
    let tx = legacy(&user, &[], &[ix(unl, &accts, &[user.pubkey()], vec![1, 2, 3])]);
    let (terminal, _) = discard(detect(&tx, &l));
    assert_eq!(terminal.label(), format!("router:{unl}"));
}

#[test]
fn two_sided_tx_discarded() {
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&1_000_000_000u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let mut sell = SELL_DISC.to_vec();
    sell.extend_from_slice(&5_000u64.to_le_bytes());
    sell.extend_from_slice(&0u64.to_le_bytes());
    let a = pump_accounts(user.pubkey(), 16);
    let tx = legacy(&user, &[], &[ix(PUMP, &a, &[user.pubkey()], buy), ix(PUMP, &a, &[user.pubkey()], sell)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Direct, DiscardReason::TwoSided));
}

#[test]
fn curve_pda_mismatch_discarded() {
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&1_000_000_000u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let mut a = pump_accounts(user.pubkey(), 16);
    a[3] = dummy(51);
    let tx = legacy(&user, &[], &[ix(PUMP, &a, &[user.pubkey()], buy)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Direct, DiscardReason::LayoutDrift));
}

#[test]
fn size_zero_discarded() {
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&0u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], buy)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Direct, DiscardReason::SizeZero));
    // a short data (23 bytes) is Unknown, not a size
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], SELL_DISC.iter().chain([0u8; 15].iter()).copied().collect())]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Direct, DiscardReason::Unknown));
}

#[test]
fn non_trade_pump_ix_is_ignore_not_discard() {
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], EXTEND_ACCOUNT_DISC.to_vec())]);
    assert_eq!(detect(&tx, &l), Outcome::Ignore { terminal: Terminal::Direct });
    // an extend_account BEFORE a buy does not hide the buy (the walk continues)
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&2_000_000_000u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let a = pump_accounts(user.pubkey(), 16);
    let tx = legacy(&user, &[], &[ix(PUMP, &a, &[user.pubkey()], EXTEND_ACCOUNT_DISC.to_vec()), ix(PUMP, &a, &[user.pubkey()], buy)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.ix_index, t.size_lamports), (1, 2_000_000_000));
}

// ------------------------------------------------------------------ lane C

/// `create_v2(name, symbol, uri, creator, is_mayhem_mode, …)` with `tail` appended verbatim after
/// `is_mayhem_mode` — the three EOF-tolerant trailing arguments `is_cashback_enabled` (1 byte),
/// `creator_fee_bps` (8 bytes LE) and `is_holder_reward` (1 byte), truncated wherever the caller
/// wants (`program/SPEC.md:1033`; `spec_evidence.md:288-293`).
fn create_v2_bytes(creator: Pubkey, mayhem: bool, tail: &[u8]) -> Vec<u8> {
    let mut d = hft_bot::detector::tier2::CREATE_V2_DISC.to_vec();
    for s in ["Christian Bale", "BALE", "https://ipfs.io/x"] {
        d.extend_from_slice(&(s.len() as u32).to_le_bytes());
        d.extend_from_slice(s.as_bytes());
    }
    d.extend_from_slice(creator.as_ref());
    d.push(u8::from(mayhem));
    d.extend_from_slice(tail);
    d
}

/// The common shape: `is_cashback_enabled` present or the arguments ending right after
/// `is_mayhem_mode`, with no `creator_fee_bps` and no `is_holder_reward` byte.
fn create_v2_data(creator: Pubkey, mayhem: bool, cashback: Option<bool>) -> Vec<u8> {
    create_v2_bytes(creator, mayhem, &cashback.map(|c| vec![u8::from(c)]).unwrap_or_default())
}

/// The full argument list, as a current mainnet `create_v2` carries it.
fn create_v2_full(creator: Pubkey, mayhem: bool, cashback: bool, creator_fee_bps: u64, holder: bool) -> Vec<u8> {
    let mut tail = vec![u8::from(cashback)];
    tail.extend_from_slice(&creator_fee_bps.to_le_bytes());
    tail.push(u8::from(holder));
    create_v2_bytes(creator, mayhem, &tail)
}

#[test]
fn create_v2_by_listed_creator_is_lane_c() {
    let creator = kp(7);
    let new_mint = kp(8);
    let l = list(&[(creator.pubkey(), "creator", "good")]);
    // create_v2 accounts: mint 0 (signer), curve 2, user 5 (signer), token_program 7; a 17th = a non-SOL quote
    let accts = accounts(17, &[(0, new_mint.pubkey()), (2, wire::bonding_curve(&new_mint.pubkey())), (5, creator.pubkey()), (7, TOKEN22), (15, PUMP)]);
    let create = ix(PUMP, &accts, &[new_mint.pubkey(), creator.pubkey()], create_v2_data(creator.pubkey(), true, Some(true)));
    // the dev buy in the same transaction (3.3 SOL, `buy_exact_sol_in`)
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&3_300_000_000u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let buy_accts = accounts(16, &[(2, new_mint.pubkey()), (3, wire::bonding_curve(&new_mint.pubkey())), (5, dummy(785)), (6, creator.pubkey()), (11, PUMP)]);
    let tx = legacy(&creator, &[&new_mint], &[create, ix(PUMP, &buy_accts, &[creator.pubkey()], buy)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.key.lane, Lane::C);
    assert_eq!(t.key.mint, new_mint.pubkey());
    assert_eq!(t.key.lead, creator.pubkey());
    assert_eq!((t.side, t.venue, t.ix_index), (Side::Buy, Venue::Curve, 0));
    assert_eq!(t.curve_or_pool, wire::bonding_curve(&new_mint.pubkey()));
    assert_eq!(t.token_program, Some(TOKEN22));
    let a = t.creator_launch.expect("launch args");
    assert_eq!(a.creator, creator.pubkey());
    assert_eq!(a.token_program, TOKEN22);
    assert!(a.is_mayhem);
    assert_eq!(a.is_cashback_enabled, Some(true));
    // the arguments end after `is_cashback_enabled`: the two EOF-tolerant ones that follow read as
    // their defaults, so the flag is a decoded FALSE, never `None` (DECISIONS 52;
    // `bot/facts/holder_rewards.md` §4(2) item 1)
    assert_eq!(a.is_holder_reward, Some(false), "exhausted bytes are Some(false)");
    assert!(a.non_sol_quote, "a remaining account beyond the IDL's 16");
    assert_eq!(a.dev_buy_lamports, 3_300_000_000);
    assert_eq!(t.size_lamports, 3_300_000_000);
    // a plain create_v2 (16 accounts, no dev buy, no cashback byte) by an unlisted signer whose
    // `creator` ARG is listed: the creator stands in as the lead
    let launcher = kp(10);
    let accts16 = accounts(16, &[(0, new_mint.pubkey()), (2, wire::bonding_curve(&new_mint.pubkey())), (5, launcher.pubkey()), (7, TOKEN22), (15, PUMP)]);
    let tx = legacy(&launcher, &[&new_mint], &[ix(PUMP, &accts16, &[new_mint.pubkey(), launcher.pubkey()], create_v2_data(creator.pubkey(), false, None))]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.key.lead, creator.pubkey());
    let a = t.creator_launch.expect("launch args");
    assert!(!a.is_mayhem && !a.non_sol_quote && a.dev_buy_lamports == 0);
    assert_eq!(a.is_cashback_enabled, Some(false), "no byte left: the EOF-tolerant default");
    assert_eq!(a.is_holder_reward, Some(false));
    // a wallet-role listing does not make a creator: only the creator role keys a launch by arg
    let l2 = list(&[(creator.pubkey(), "wallet", "hot")]);
    assert_eq!(detect(&tx, &l2), Outcome::NotListed);
}

#[test]
fn a_listed_wallet_that_launches_is_not_lane_c() {
    // SPEC §4.2 step 3: the launch's signer (`ta[5]`) must be a listed **CREATOR**.  A listed
    // wallet that creates a coin is not a lane-C trigger; its dev buy is an ordinary lane-W
    // trade (which §5 item 4 then skips as `SelfBuy`).
    let wallet = kp(21);
    let new_mint = kp(22);
    let l = list(&[(wallet.pubkey(), "wallet", "hot")]);
    let curve = wire::bonding_curve(&new_mint.pubkey());
    let accts = accounts(16, &[(0, new_mint.pubkey()), (2, curve), (5, wallet.pubkey()), (7, TOKEN22), (15, PUMP)]);
    let create = ix(PUMP, &accts, &[new_mint.pubkey(), wallet.pubkey()], create_v2_data(wallet.pubkey(), false, None));
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&1_500_000_000u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let buy_accts = accounts(16, &[(2, new_mint.pubkey()), (3, curve), (6, wallet.pubkey()), (11, PUMP)]);
    let tx = legacy(&wallet, &[&new_mint], &[create, ix(PUMP, &buy_accts, &[wallet.pubkey()], buy)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.key.lane, Lane::W, "a wallet's own launch is not a creator trigger");
    assert!(t.creator_launch.is_none());
    assert_eq!(t.size_lamports, 1_500_000_000);
    // the create alone, with no dev buy, is a discard, not a trigger
    let only = legacy(&wallet, &[&new_mint], &[ix(PUMP, &accts, &[new_mint.pubkey(), wallet.pubkey()], create_v2_data(wallet.pubkey(), false, None))]);
    assert_eq!(discard(detect(&only, &l)), (Terminal::Direct, DiscardReason::UserNotListed));
}

#[test]
fn creator_arg_launch_prices_its_dev_buy() {
    // the launch is keyed on the `creator` ARGUMENT (the signer is an unlisted launch service).
    // The dev buy in the same transaction is signed by that launcher, so it is not a listed
    // user — it must still set `dev_buy_lamports`, because lane C prices `R0` through it
    // (SPEC §5 item 6, `program/SPEC.md:606`); at 0 the projection stays at the untouched
    // initial reserves and `min_tokens_out` is above what the curve can deliver (revert 6042).
    let creator = kp(23);
    let launcher = kp(24);
    let new_mint = kp(25);
    let l = list(&[(creator.pubkey(), "creator", "good")]);
    let curve = wire::bonding_curve(&new_mint.pubkey());
    let accts = accounts(16, &[(0, new_mint.pubkey()), (2, curve), (5, launcher.pubkey()), (7, TOKEN22), (15, PUMP)]);
    let mk_create = || ix(PUMP, &accts, &[new_mint.pubkey(), launcher.pubkey()], create_v2_data(creator.pubkey(), false, None));
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&2_750_000_000u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let buy_accts = accounts(16, &[(2, new_mint.pubkey()), (3, curve), (6, launcher.pubkey()), (11, PUMP)]);
    let tx = legacy(&launcher, &[&new_mint], &[mk_create(), ix(PUMP, &buy_accts, &[launcher.pubkey()], buy)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.key.lane, t.key.lead), (Lane::C, creator.pubkey()));
    let a = t.creator_launch.clone().expect("launch args");
    assert_eq!(a.dev_buy_lamports, 2_750_000_000, "the launcher's dev buy, not 0");
    assert_eq!(t.size_lamports, 2_750_000_000);
    // a dev buy of ANOTHER mint in the same transaction is not this launch's
    let other = kp(26);
    let other_accts = accounts(16, &[(2, other.pubkey()), (3, wire::bonding_curve(&other.pubkey())), (6, launcher.pubkey()), (11, PUMP)]);
    let mut buy2 = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy2.extend_from_slice(&9_000_000_000u64.to_le_bytes());
    buy2.extend_from_slice(&0u64.to_le_bytes());
    let tx = legacy(&launcher, &[&new_mint], &[mk_create(), ix(PUMP, &other_accts, &[launcher.pubkey()], buy2)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(t.creator_launch.expect("launch args").dev_buy_lamports, 0);
}

// ------------------------------------------------------------------ lead token accounts, cross-check, preconf status

#[test]
fn lead_token_account_per_terminal() {
    // direct / GMGN 5, v2 14, mobile 14, Padre 15, Axiom 13 — asserted by the terminal cases
    // above; here the sells never carry one (they open nothing) and the `None` → derived ATA
    // fallback is the builder's (`tracked_ata_source = Derived`, step 3)
    let f = fixture("padre_verified.json");
    let user = kp(2);
    let l = list(&[(user.pubkey(), "wallet", "strict")]);
    let sell = sample_hex(&f, &["padre_instructions", "V2SellExactInPumpFun"], 0);
    let accts = accounts(29, &[(0, curve()), (3, mint()), (4, WSOL), (15, user.pubkey()), (27, PUMP)]);
    let t = trigger(detect(&legacy(&user, &[], &[validate_nonce(user.pubkey(), 3), ix(PADRE, &accts, &[user.pubkey()], sell)]), &l));
    assert_eq!(t.lead_token_account, None);
    let expected = [("direct", 5usize), ("gmgn", 5), ("v2", 14), ("mobile", 14), ("padre", 15), ("axiom", 13)];
    assert_eq!(expected.len(), 6);
}

#[test]
fn bound_size_cross_check_is_le() {
    let user = kp(4);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    // pump `buy` (bound 4,680,124,192,919; tokens 900,000,000)
    let data = hex("66063d1201daebea00e9a4350000000097d823ad41040000");
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], data)]);
    let t = trigger(detect(&tx, &l));
    assert!(!t.size_exact);
    let ev = |total: u64| -> Vec<(u32, Event)> {
        let bytes = trade_event(mint(), user.pubkey(), total - 13, 10, 3, 900_000_000, true);
        vec![(0, decode_event(&bytes).expect("event"))]
    };
    assert_eq!(cross_check(&t, &ev(4_680_124_192_919)), CrossCheck::Match, "event == bound");
    assert_eq!(cross_check(&t, &ev(1_000_000)), CrossCheck::Match, "event < bound");
    assert_eq!(cross_check(&t, &ev(4_680_124_192_920)), CrossCheck::BoundViolated { bound: 4_680_124_192_919, event: 4_680_124_192_920 });
    // an exact buy: ±2 lamports
    let mut exact = BUY_EXACT_SOL_IN_DISC.to_vec();
    exact.extend_from_slice(&1_000_000_000u64.to_le_bytes());
    exact.extend_from_slice(&0u64.to_le_bytes());
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], exact)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(cross_check(&t, &ev(1_000_000_002)), CrossCheck::Match);
    assert_eq!(cross_check(&t, &ev(999_999_998)), CrossCheck::Match);
    assert_eq!(cross_check(&t, &ev(1_000_000_003)), CrossCheck::SizeMismatch { decoded: 1_000_000_000, event: 1_000_000_003 });
    // side and absence
    let sell_ev = trade_event(mint(), user.pubkey(), 5, 0, 0, 7, false);
    assert_eq!(cross_check(&t, &[(0, decode_event(&sell_ev).unwrap())]), CrossCheck::SideMismatch);
    assert_eq!(cross_check(&t, &[]), CrossCheck::NoEvent);
    // an exact sell must equal the token amount
    let mut sell = SELL_DISC.to_vec();
    sell.extend_from_slice(&7u64.to_le_bytes());
    sell.extend_from_slice(&0u64.to_le_bytes());
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], sell)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!(cross_check(&t, &[(0, decode_event(&sell_ev).unwrap())]), CrossCheck::Match);
    let off = trade_event(mint(), user.pubkey(), 5, 0, 0, 8, false);
    assert_eq!(cross_check(&t, &[(0, decode_event(&off).unwrap())]), CrossCheck::SizeMismatch { decoded: 7, event: 8 });
}

struct VecSource(std::collections::VecDeque<Record>);

impl Source for VecSource {
    fn id(&self) -> StreamId {
        StreamId::Replay
    }
    fn next(&mut self) -> Option<Record> {
        self.0.pop_front()
    }
}

/// 2026-10-03 (DECISIONS 91(q)): status 0 (failed on the leader) is dropped; status 2 (unknown —
/// every BAM frame) is a SIGHTING with no outcome, decided by the first copy that has one; status
/// 1 decides.  Until 2026-10-03 status 2 was dropped too (the trial's frames all carried status 1).
#[test]
fn preconf_status_failed_dropped_and_unknown_is_a_sighting() {
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&1_000_000_000u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], buy)]);
    let bytes = wire(&tx);
    let dir = std::env::temp_dir().join(format!("hft_preconf_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Pipeline::new(&dir, "t", ListHandle::new(l)).expect("pipeline");
    let recs = vec![
        Record::new(kind::PRECONF, 1, 1, 100, PreconfFrame::encode(100, 3, 0, &bytes)), // failed on the leader
        Record::new(kind::PRECONF, 2, 2, 100, PreconfFrame::encode(100, 0, 2, &bytes)), // BAM, unknown
        Record::new(kind::PRECONF, 3, 3, 101, PreconfFrame::encode(101, 5, 1, &bytes)), // success
    ];
    let never = std::sync::atomic::AtomicBool::new(false);
    let c = p.run(&mut VecSource(recs.into()), &never).clone();
    assert_eq!(c.frames_preconf, 3);
    assert_eq!((c.preconf_status_failed, c.preconf_status_unknown, c.preconf_status_success), (1, 1, 1));
    assert_eq!(c.preconf_status_unexpected, 1, "only the failed frame is dropped");
    assert_eq!((c.sightings_first_preconf, c.sightings_decided_later, c.triggers_first_preconf), (1, 1, 1), "decided on the success copy");
    assert_eq!(c.envelope_legacy, 2, "the two accepted frames are parsed");
    assert_eq!(c.last_slot, 101);
    let lines = hft_bot::ingest::read_trigger_log(&p.log_path).expect("log");
    assert_eq!(lines.len(), 2);
    assert_eq!((lines[0]["ev"].as_str(), lines[0]["stream"].as_str()), (Some("sighting"), Some("Preconf")), "the BAM frame: no outcome, not decided");
    assert_eq!((lines[1]["ev"].as_str(), lines[1]["stream"].as_str()), (Some("trigger"), Some("Preconf")), "the success decides");
    assert_eq!((lines[1]["first_seen"].as_str(), lines[1]["feed_lead_ns"].as_i64()), (Some("Preconf"), Some(1)));
    assert_eq!(lines[1]["slot"], 101);
    assert_eq!(lines[1]["txi"], 5);
    assert_eq!(lines[1]["role"], "wallet");
    assert_eq!(lines[1]["size_lamports"], 1_000_000_000u64);
    assert!(lines[1].get("xcheck").is_none(), "no event on a raw frame");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn alt_loaded_accounts_matter_only_when_read() {
    // the smoke recording's two v0 cases (bot/out/smoke, 2026-09-19): (a) a `create_v2` whose
    // mayhem accounts sit in a lookup table still decodes — user / mint / curve are static;
    // (b) a mobile PumpSwapV3 whose quote mint is table-loaded is `AltUnresolved` for
    // pump-mobile, and a ComputeBudget instruction referencing a table address (the
    // `jitodontfront` marker) does not pre-empt it
    let creator = kp(11);
    let new_mint = kp(12);
    let l = list(&[(creator.pubkey(), "creator", "good")]);
    let curve = wire::bonding_curve(&new_mint.pubkey());
    // static: 0 payer/creator, 1 mint, 2 curve, 3 PUMP, 4 ComputeBudget; loaded: 5.. (16 of them)
    let statics = vec![new_mint.pubkey(), curve, PUMP, wire::COMPUTE_BUDGET];
    let create = create_v2_data(creator.pubkey(), false, None);
    // create_v2 accounts: mint 0, authority 1(alt), curve 2, abc 3(alt), global 4(alt), user 5, … 16 entries
    let create_accts: Vec<u8> = vec![1, 5, 2, 6, 7, 0, 8, 9, 10, 11, 12, 13, 14, 15, 16, 3];
    let tx = v0_with_table(&creator, statics.clone(), 16, &[(4, vec![17], vec![2, 0, 0, 0, 0]), (3, create_accts, create)]);
    let mut v = view(&tx);
    assert_eq!(v.envelope, hft_bot::types::EnvelopeKind::V0);
    assert!(!v.fully_resolved(&v.ixs[1]));
    let mut d = Detector::new();
    let t = trigger(d.detect(&mut v, &l, &ctx(1, 1)));
    assert_eq!(t.key.lane, Lane::C);
    assert_eq!(t.key.mint, new_mint.pubkey());
    assert_eq!(t.creator_launch.as_ref().map(|a| a.non_sol_quote), Some(false));
    // (b): mobile AMM with the quote (ta[4]) in the table
    let user = kp(13);
    let l2 = list(&[(user.pubkey(), "wallet", "hot")]);
    let amm = sample_hex(&fixture("pumpfun_mobile_verified.json"), &["instructions", "PumpSwapV3"], 0);
    // static: 0 user, 1 pool, 2 mint, 3 PUMP_MOBILE, 4 ComputeBudget; loaded 5..: quote(5), PAMM(6), …
    let statics2 = vec![pool(), mint(), PUMP_MOBILE, wire::COMPUTE_BUDGET];
    let mut accts: Vec<u8> = (0..35).map(|i| 5 + (i % 20) as u8).collect();
    accts[0] = 1; // pool
    accts[1] = 0; // user
    accts[3] = 2; // base mint
    accts[4] = 5; // quote: loaded
    let tx = v0_with_table(&user, statics2, 22, &[(4, vec![25], vec![2, 0, 0, 0, 0]), (3, accts, amm)]);
    let o = d.detect(&mut view(&tx), &l2, &ctx(1, 2));
    // DECISIONS 46(f): the reason is now the NAMED counter the fetcher and the operator need —
    // `AltUnknownTable` ("never fetched; the next trigger on that table resolves"), not the old
    // umbrella `AltUnresolved`, which survives only with the cache switched off
    assert_eq!(o, Outcome::Discard { terminal: Terminal::PumpMobile, why: DiscardReason::AltUnknownTable });
    // and with the table cached the same frame resolves the quote and is judged on it (not WSOL
    // here, so it is still a discard — but a DECODED one, under its own name)
    d.alt.insert(dummy(4000), vec![wire::USDC; 22]);
    let o = d.detect(&mut view(&tx), &l2, &ctx(1, 3));
    assert_ne!(o, Outcome::Discard { terminal: Terminal::PumpMobile, why: DiscardReason::AltUnknownTable });
}

#[test]
fn axiom_renumbered_hops_2c_2b_2a() {
    // the 2026-09-19 recording: Axiom's hop ids moved (21 → 2c buy, 1a → 2b sell, 1f → 2a AMM),
    // the layouts did not; both id sets decode (provisional, see tier2.rs)
    let f = fixture("axiom_verified.json");
    let user = kp(1);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let mut buy = sample_hex(&f, &["routes", "21"], 0);
    buy[19] = 0x2c;
    let tx = legacy(&user, &[], &[ix(AXIOM, &axiom_curve_accounts(user.pubkey()), &[user.pubkey()], buy)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.terminal, t.side, t.size_lamports, t.size_exact), (Terminal::Axiom, Side::Buy, 2_475_000_000, true));
    // the recorded sell `008395a96d760f0000000000000000000001012ba03c`: p1 = 17,001,320,387,971 tokens (u64 LE @1)
    let sell = hex("008395a96d760f0000000000000000000001012ba03c");
    let tx = legacy(&user, &[], &[ix(AXIOM, &axiom_curve_accounts(user.pubkey()), &[user.pubkey()], sell)]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.side, t.size_lamports, t.size_exact), (Side::Sell, 17_001_320_387_971, false));
    let mut amm = sample_hex(&f, &["routes", "1f00_buy"], 0);
    amm[19] = 0x2a;
    // the 43-account `2a 00` block: pool 10, user 11, mint 13, quote 14, ata 15, PAMM at 5 and 26
    let accts = accounts(43, &[(1, user.pubkey()), (11, user.pubkey()), (5, PAMM), (26, PAMM), (10, pool()), (13, mint()), (14, WSOL), (15, dummy(790))]);
    let t = trigger(detect(&legacy(&user, &[], &[ix(AXIOM, &accts, &[user.pubkey()], amm)]), &l));
    assert_eq!((t.venue, t.size_lamports, t.curve_or_pool, t.lead_token_account), (Venue::Amm, 5_940_000, pool(), Some(dummy(790))));
    // a Padre form the table does not describe is a DISCARD (the alarm), not an ignore
    let p = kp(2);
    let l2 = list(&[(p.pubkey(), "wallet", "hot")]);
    let route = hex("e517cb977ae3ad2a040000000100005ed0b2000000000100");
    let accts = accounts(36, &[(0, p.pubkey()), (30, PUMP)]);
    let tx = legacy(&p, &[], &[validate_nonce(p.pubkey(), 5), ix(PADRE, &accts, &[p.pubkey()], route)]);
    assert_eq!(discard(detect(&tx, &l2)), (Terminal::Padre, DiscardReason::Unknown));
}

// ------------------------------------------------------------------ the fixes of the step-2 review

/// pump's `CreateEvent` bytes (tag ‖ disc ‖ body, `wire::events::decode_create` +
/// `read_create_tail`): the holder-reward flag is the LAST byte of the tail.
fn create_event(mint: Pubkey, user: Pubkey, creator: Pubkey, holder_reward: Option<bool>) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&hft_bot::wire::EVENT_CPI_TAG);
    b.extend_from_slice(&hft_bot::wire::CREATE_EVENT_DISC);
    for s in ["Christian Bale", "BALE", "https://ipfs.io/x"] {
        b.extend_from_slice(&(s.len() as u32).to_le_bytes());
        b.extend_from_slice(s.as_bytes());
    }
    b.extend_from_slice(mint.as_ref());
    b.extend_from_slice(wire::bonding_curve(&mint).as_ref());
    b.extend_from_slice(user.as_ref());
    b.extend_from_slice(creator.as_ref());
    b.extend_from_slice(&0i64.to_le_bytes());
    for v in [1_073_000_000_000_000u64, 30_000_000_000, 793_100_000_000_000, 1_000_000_000_000_000] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(TOKEN22.as_ref());
    // the tail: is_mayhem_mode, is_cashback_enabled, quote block (32 + 8), extra u64, holder byte
    b.push(0);
    b.push(0);
    b.extend_from_slice(WSOL.as_ref());
    b.extend_from_slice(&30_000_000_000u64.to_le_bytes());
    b.extend_from_slice(&0u64.to_le_bytes());
    if let Some(h) = holder_reward {
        b.push(u8::from(h));
    }
    b
}

/// `is_holder_reward` is READ FROM THE INSTRUCTION (`tier2::create_tail`; DECISIONS 52(d) corrects
/// the earlier "the CreateEvent carries it" reading), including off a pre-confirmation frame, which
/// has no events at all.  Every truncation of the EOF-tolerant tail reads as `Some(false)`.
#[test]
fn holder_reward_is_parsed_from_the_create_v2_arguments() {
    let creator = kp(31);
    let new_mint = kp(32);
    let l = list(&[(creator.pubkey(), "creator", "good")]);
    let curve = wire::bonding_curve(&new_mint.pubkey());
    let accts = accounts(16, &[(0, new_mint.pubkey()), (2, curve), (5, creator.pubkey()), (7, TOKEN22), (15, PUMP)]);
    let launch = |data: Vec<u8>| {
        let tx = legacy(&creator, &[&new_mint], &[ix(PUMP, &accts, &[new_mint.pubkey(), creator.pubkey()], data)]);
        trigger(detect(&tx, &l)).creator_launch.expect("launch args")
    };

    // the full argument list, both ways round
    let a = launch(create_v2_full(creator.pubkey(), false, false, 0, true));
    assert_eq!(a.is_holder_reward, Some(true));
    assert_eq!(a.is_cashback_enabled, Some(false));
    assert_eq!(a.curve_creator(&new_mint.pubkey()), wire::holder_rewards(&new_mint.pubkey()), "the curve stores the PDA");
    let a = launch(create_v2_full(creator.pubkey(), false, false, 0, false));
    assert_eq!(a.is_holder_reward, Some(false));
    assert_eq!(a.curve_creator(&new_mint.pubkey()), creator.pubkey(), "an ordinary coin keeps the argument");
    // a non-zero `creator_fee_bps` must not shift the holder byte
    let a = launch(create_v2_full(creator.pubkey(), true, true, 300, true));
    assert_eq!((a.is_mayhem, a.is_cashback_enabled, a.is_holder_reward), (true, Some(true), Some(true)));

    // every truncation of the EOF-tolerant tail: exhausted bytes are the type's default
    for n in 0..10usize {
        let mut tail = vec![0u8];
        tail.extend_from_slice(&7u64.to_le_bytes());
        let a = launch(create_v2_bytes(creator.pubkey(), false, &tail[..n]));
        assert_eq!(a.is_holder_reward, Some(false), "tail of {n} bytes");
    }
    // a legacy `create` has no trailing arguments at all — also a decoded false
    let mut legacy_data = hft_bot::detector::tier2::CREATE_DISC.to_vec();
    for s in ["Christian Bale", "BALE", "https://ipfs.io/x"] {
        legacy_data.extend_from_slice(&(s.len() as u32).to_le_bytes());
        legacy_data.extend_from_slice(s.as_bytes());
    }
    legacy_data.extend_from_slice(creator.pubkey().as_ref());
    let accts14 = accounts(14, &[(0, new_mint.pubkey()), (2, curve), (7, creator.pubkey()), (9, TOKEN22), (13, PUMP)]);
    let tx = legacy(&creator, &[&new_mint], &[ix(PUMP, &accts14, &[new_mint.pubkey(), creator.pubkey()], legacy_data)]);
    let a = trigger(detect(&tx, &l)).creator_launch.expect("launch args");
    assert_eq!(a.is_holder_reward, Some(false), "legacy create has no holder-reward argument");

    // a byte that is not a Borsh bool means the layout moved: fail-closed, and §5 refuses it
    let a = launch(create_v2_bytes(creator.pubkey(), false, &[0, 0, 0, 0, 0, 0, 0, 0, 0, 2]));
    assert_eq!(a.is_holder_reward, None, "0x02 is not a bool");
}

/// The parse is CHECKED against the mint's own `CreateEvent` wherever the frame carries events
/// (`bot/facts/holder_rewards.md` §4(2) item 2): agreement counts, disagreement counts and alarms,
/// and the event's value wins for that trigger.
#[test]
fn holder_reward_parse_is_checked_against_the_create_event() {
    let creator = kp(31);
    let new_mint = kp(32);
    let l = list(&[(creator.pubkey(), "creator", "good")]);
    let curve = wire::bonding_curve(&new_mint.pubkey());
    let accts = accounts(16, &[(0, new_mint.pubkey()), (2, curve), (5, creator.pubkey()), (7, TOKEN22), (15, PUMP)]);
    let run = |arg_holder: bool, event_holder: Option<bool>| -> (serde_json::Value, u64, u64, u64) {
        let data = create_v2_full(creator.pubkey(), false, false, 0, arg_holder);
        let tx = legacy(&creator, &[&new_mint], &[ix(PUMP, &accts, &[new_mint.pubkey(), creator.pubkey()], data)]);
        // the event's CPI instruction names the pump program by its index in the message keys
        let pump_idx = view(&tx).keys.iter().position(|k| *k == PUMP).expect("pump among the keys") as u32;
        let ev = create_event(new_mint.pubkey(), creator.pubkey(), creator.pubkey(), event_holder);
        let frame = ws_notification(&tx, 444_527_601, 612, &[(0, pump_idx, ev)]);
        let dir = std::env::temp_dir().join(format!("hft_holder_{}_{arg_holder}_{event_holder:?}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = Pipeline::new(&dir, "t", ListHandle::new(l.clone())).expect("pipeline");
        let never = std::sync::atomic::AtomicBool::new(false);
        let recs = vec![Record::new(kind::WS_TEXT, 1, 1, 444_527_601, frame.into_bytes())];
        let c = p.run(&mut VecSource(recs.into()), &never).clone();
        assert_eq!(c.triggers, 1);
        let line = hft_bot::ingest::read_trigger_log(&p.log_path).expect("log")[0].clone();
        let _ = std::fs::remove_dir_all(&dir);
        (line, c.holder_flag_checked, c.holder_flag_mismatch, c.holder_flag_unparsed)
    };

    // agreement: counted, not alarmed
    let (line, checked, mismatch, unparsed) = run(true, Some(true));
    assert_eq!(line["xcheck"]["xcheck"], "launch_match");
    assert_eq!(line["launch"]["is_holder_reward"], serde_json::Value::Bool(true));
    assert_eq!((checked, mismatch, unparsed), (1, 0, 0));

    // disagreement: the argument layout moved — counted as a mismatch, the EVENT wins
    let (line, checked, mismatch, _) = run(true, Some(false));
    assert_eq!(line["launch"]["is_holder_reward"], serde_json::Value::Bool(false), "the confirmed event is the truth");
    assert_eq!((checked, mismatch), (1, 1));

    // an old CreateEvent without the byte: nothing to check against, the parse stands
    let (line, checked, mismatch, _) = run(true, None);
    assert_eq!(line["launch"]["is_holder_reward"], serde_json::Value::Bool(true));
    assert_eq!((checked, mismatch), (0, 0), "no event value, no check");
}

#[test]
fn a_recorder_drop_is_a_gap() {
    // SPEC §3.4: "a lost session, **a channel drop**, or a forced reconnect" emits a gap, and a
    // trigger whose window overlaps a gap is voided.  A drop that only bumped `drops_reported`
    // let the replay price the hole from partial curve state.
    let user = kp(33);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let dir = std::env::temp_dir().join(format!("hft_drop_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Pipeline::new(&dir, "t", ListHandle::new(l)).expect("pipeline");
    let recs = vec![
        Record::control(1, 1, &hft_bot::frame::Control::Drop { stream: StreamId::Ws, count: 7 }),
        Record::control(2, 2, &hft_bot::frame::Control::Gap { feeds: vec![StreamId::Ws], through_slot: None }),
    ];
    let never = std::sync::atomic::AtomicBool::new(false);
    let c = p.run(&mut VecSource(recs.into()), &never).clone();
    assert_eq!(c.drops_reported, 7);
    assert_eq!(c.gaps, 2, "the drop is a gap too");
    let lines = hft_bot::ingest::read_trigger_log(&p.log_path).expect("log");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["ev"], "gap");
    assert_eq!(lines[0]["control"]["ev"], "drop");
    assert_eq!(lines[0]["control"]["count"], 7);
    assert_eq!(lines[1]["ev"], "gap");
    assert_eq!(lines[1]["control"]["ev"], "gap");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kind_9_record_is_skipped_by_the_pipeline() {
    // a 2026-09-23 recording's WS file holds node1 Tx Stream datagrams as kind 9 (the recorder
    // routed them there); the kind is retired since 2026-09-30: the record is counted under its
    // kind and nothing else happens — no frame counter, no parse, no trigger row
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&1_000_000_000u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], buy)]);
    let bytes = wire(&tx);
    let dir = std::env::temp_dir().join(format!("hft_kind9_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Pipeline::new(&dir, "t", ListHandle::new(l)).expect("pipeline");
    // the datagram as udp.rs re-framed it: a valid pre-confirmation frame under the retired kind
    let recs = vec![Record::new(kind::RETIRED_NODE1, 1, 1, 100, PreconfFrame::encode(100, 0, 1, &bytes))];
    let never = std::sync::atomic::AtomicBool::new(false);
    let c = p.run(&mut VecSource(recs.into()), &never).clone();
    assert_eq!(kind::RETIRED_NODE1, 9);
    assert_eq!(c.records, 1);
    assert_eq!(c.records_by_kind.get(&9), Some(&1), "counted under its kind");
    assert_eq!((c.frames_preconf, c.envelope_legacy, c.triggers, c.not_listed), (0, 0, 0, 0), "never parsed");
    let lines = hft_bot::ingest::read_trigger_log(&p.log_path).expect("log");
    assert!(lines.is_empty(), "no row for a retired kind: {lines:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn second_sighting_writes_a_duplicate_feed_line_with_its_lead() {
    // step 3C (2026-09-30): the copy consumed FIRST is the one decided, whichever feed brought it;
    // every later copy of the signature is a `duplicate_feed` row that says which feed was acted
    // on and how far behind this copy was — the per-trigger pre-confirmation lead the trial only
    // had as a run-level p50 (decision 70).  Here the pre-confirmation copy arrives at 1.000 ms,
    // the WebSocket copy (with the trade event) at 10.001 ms, and the WebSocket copy once more
    // (a reconnect replaying the slot) at 10.500 ms: one decision, two duplicate rows.
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let mut buy = BUY_EXACT_SOL_IN_DISC.to_vec();
    buy.extend_from_slice(&1_000_000_000u64.to_le_bytes());
    buy.extend_from_slice(&0u64.to_le_bytes());
    let tx = legacy(&user, &[], &[ix(PUMP, &pump_accounts(user.pubkey(), 16), &[user.pubkey()], buy)]);
    let bytes = wire(&tx);
    // the cross-check compares the decoded 1 SOL against sol_amount + fee + creator_fee (±2 lamports)
    let ev = trade_event(mint(), user.pubkey(), 985_000_000, 10_000_000, 5_000_000, 30_000_000_000_000, true);
    // the event's CPI instruction names the pump program by its index in the message keys
    let pump_idx = view(&tx).keys.iter().position(|k| *k == PUMP).expect("pump among the keys") as u32;
    let ws = ws_notification(&tx, 101, 5, &[(0, pump_idx, ev)]);
    let dir = std::env::temp_dir().join(format!("hft_dupfeed_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Pipeline::new(&dir, "t", ListHandle::new(l)).expect("pipeline");
    let recs = vec![
        Record::new(kind::PRECONF, 1, 1_000_000, 101, PreconfFrame::encode(101, 5, 1, &bytes)),
        Record::new(kind::WS_TEXT, 2, 10_001_000, 101, ws.clone().into_bytes()),
        Record::new(kind::WS_TEXT, 3, 10_500_000, 101, ws.into_bytes()),
    ];
    let never = std::sync::atomic::AtomicBool::new(false);
    let c = p.run(&mut VecSource(recs.into()), &never).clone();
    assert_eq!(c.triggers, 3, "every sighting is a trigger row");
    assert_eq!((c.triggers_first_preconf, c.triggers_first_ws, c.triggers_first_laser), (1, 0, 0), "decided once, on the pre-confirmation copy");
    assert_eq!(c.dup_trigger_feed, 2);
    assert_eq!(c.dup_events_feed, 1, "the events of the third copy were already applied by the second");
    let lead = c.feed_lead.get("preconf>ws").expect("the feed pair");
    assert_eq!((lead.n, lead.negative), (2, 0));
    assert_eq!(lead.hist.get("le_0010ms"), Some(&2), "9.001 ms and 9.500 ms behind");
    assert!((lead.max_ms - 9.5).abs() < 1e-9, "{}", lead.max_ms);
    let lines = hft_bot::ingest::read_trigger_log(&p.log_path).expect("log");
    assert_eq!(lines.len(), 3);
    assert_eq!((lines[0]["ev"].as_str(), lines[0]["stream"].as_str()), (Some("trigger"), Some("Preconf")));
    assert!(lines[0].get("first_seen").is_none() && lines[0].get("feed_lead_ns").is_none(), "the acted row carries no lead");
    assert_eq!((lines[1]["ev"].as_str(), lines[1]["stream"].as_str()), (Some("duplicate_feed"), Some("Ws")));
    assert_eq!(lines[1]["first_seen"], "Preconf");
    assert_eq!(lines[1]["feed_lead_ns"], 9_001_000i64);
    assert_eq!(lines[1]["sig"], lines[0]["sig"], "the same signature");
    assert_eq!(lines[1]["xcheck"]["xcheck"], "match", "the event-carrying copy still cross-checks the decoded trigger");
    assert_eq!((lines[2]["ev"].as_str(), lines[2]["feed_lead_ns"].as_i64()), (Some("duplicate_feed"), Some(9_500_000)));
    let _ = std::fs::remove_dir_all(&dir);
}
