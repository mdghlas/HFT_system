//! The review fixes of 2026-09-20 (`bot/BUILD_LOG.md`, "detector debt review"), kept apart from
//! `tests/detector.rs` so neither file passes the ~900-line rule.  Each test pins one rule that
//! failed safe nowhere before it:
//!   * DECISIONS 50(d) — a launch's coin is bound to pump.fun by `PDA(["bonding-curve", mint])`,
//!     on the direct `create_v2` and (index-free) on the pump-mobile proxy;
//!   * DECISIONS 47 — dedup before sizing, for EVERY Padre form, and before the validity checks
//!     that used to return past the ring;
//!   * DECISIONS 49(b) / 50(b) — the default-size paper arm values decoding outages only.

mod common;

use common::*;
use hft_bot::detector::tier2::{PADRE, PADRE_VALIDATE_NONCE_DISC, PUMP_MOBILE};
use hft_bot::detector::{Detector, DiscardReason, Outcome, Terminal, Trigger};
use hft_bot::frame::{kind, Record};
use hft_bot::ingest::Pipeline;
use hft_bot::frame::Source;
use hft_bot::list::ListHandle;
use hft_bot::types::Lane;
use hft_bot::wire::{self, PUMP, TOKEN22, USDC, WSOL};
use solana_pubkey::Pubkey;
use solana_signer::Signer;

struct VecSource(std::collections::VecDeque<Record>);

impl Source for VecSource {
    fn id(&self) -> hft_bot::types::StreamId {
        hft_bot::types::StreamId::Replay
    }
    fn next(&mut self) -> Option<Record> {
        self.0.pop_front()
    }
}

fn mint() -> Pubkey {
    "hb7QGttC8sXSQVAymn7aRdtbN3kdDwbQyihtHiipump".parse().expect("mint")
}

fn curve() -> Pubkey {
    wire::bonding_curve(&mint())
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

fn detect(tx: &solana_transaction::versioned::VersionedTransaction, l: &std::sync::Arc<hft_bot::list::ListSnapshot>) -> Outcome {
    Detector::new().detect(&mut view(tx), l, &ctx(1, 1))
}

fn sample_hex(v: &serde_json::Value, path: &[&str], i: usize) -> Vec<u8> {
    let mut node = v;
    for p in path {
        node = &node[p];
    }
    hex(node["samples"][i]["hex"].as_str().expect("hex"))
}

fn validate_nonce(user: Pubkey, nonce: u16) -> solana_instruction::Instruction {
    let mut d = PADRE_VALIDATE_NONCE_DISC.to_vec();
    d.extend_from_slice(&nonce.to_le_bytes());
    ix(PADRE, &[dummy(500), user], &[user], d)
}

fn padre_buy_accounts(user: Pubkey) -> Vec<Pubkey> {
    // V2BuyExactInPumpFun: 29; curve 0; global 1; base mint 2; quote 3; user 14; ata 15; program 27
    accounts(29, &[(0, curve()), (2, mint()), (3, WSOL), (14, user), (15, dummy(779)), (27, PUMP)])
}

/// `create_v2(name, symbol, uri, creator, is_mayhem_mode, is_cashback_enabled)`.
fn create_v2_data(creator: Pubkey, mayhem: bool, cashback: Option<bool>) -> Vec<u8> {
    let mut d = hft_bot::detector::tier2::CREATE_V2_DISC.to_vec();
    for s in ["Christian Bale", "BALE", "https://ipfs.io/x"] {
        d.extend_from_slice(&(s.len() as u32).to_le_bytes());
        d.extend_from_slice(s.as_bytes());
    }
    d.extend_from_slice(creator.as_ref());
    d.push(u8::from(mayhem));
    if let Some(c) = cashback {
        d.push(u8::from(c));
    }
    d
}

// ------------------------------------------------------------------ the launch path's coin binding

/// DECISIONS 50(d): **verify the coin by `PDA(["bonding-curve", mint])`, never by a fixed index.**
/// `detect()` applies that to every TRADE, but the launch branch used to return before it, so a
/// `create` whose account list moved by one would have produced a complete, well-formed lane-C BUY
/// on a real but wrong coin — the failure decision 50(c) measured on Axiom's stale anchors (a
/// decoder read pump's own `Global` PDA as the "mint" on 72 of 72 instructions), and the one that
/// nothing else catches: the on-chain `guard` only classifies the tracked wallet's token account
/// against the mint we pass it.
#[test]
fn a_launch_whose_curve_is_not_the_mints_pda_is_discarded() {
    let creator = kp(7);
    let new_mint = kp(8);
    let other = kp(9);
    let l = list(&[(creator.pubkey(), "creator", "good")]);
    // exactly the passing case of `create_v2_by_listed_creator_is_lane_c`, with ta[2] moved to
    // ANOTHER live curve — a real pubkey that nothing loud rejects
    let accts = accounts(16, &[(0, new_mint.pubkey()), (2, wire::bonding_curve(&other.pubkey())), (5, creator.pubkey()), (7, TOKEN22), (15, PUMP)]);
    let tx = legacy(
        &creator,
        &[&new_mint],
        &[ix(PUMP, &accts, &[new_mint.pubkey(), creator.pubkey()], create_v2_data(creator.pubkey(), false, Some(false)))],
    );
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Direct, DiscardReason::LayoutDrift));
    // the same bytes with the curve the mint implies are a launch again
    let ok = accounts(16, &[(0, new_mint.pubkey()), (2, wire::bonding_curve(&new_mint.pubkey())), (5, creator.pubkey()), (7, TOKEN22), (15, PUMP)]);
    let tx = legacy(
        &creator,
        &[&new_mint],
        &[ix(PUMP, &ok, &[new_mint.pubkey(), creator.pubkey()], create_v2_data(creator.pubkey(), false, Some(false)))],
    );
    assert_eq!(trigger(detect(&tx, &l)).key.mint, new_mint.pubkey());
}

/// `CreateCoinAndBuyBondingCurveV3`: 3 strings, creator, `is_mayhem`, `a1`, `a2`, `00`, `settle`,
/// `cashback` (`pumpfun_mobile_verified.json:95`); new mint `ta[1]`, user `ta[13]`.
fn mobile_create_data(creator: Pubkey, dev_buy: u64) -> Vec<u8> {
    let mut d = hft_bot::detector::tier2::MOBILE_CREATE_BUY_DISC.to_vec();
    for s in ["Christian Bale", "BALE", "https://ipfs.io/x"] {
        d.extend_from_slice(&(s.len() as u32).to_le_bytes());
        d.extend_from_slice(s.as_bytes());
    }
    d.extend_from_slice(creator.as_ref());
    d.push(0); // is_mayhem
    d.extend_from_slice(&dev_buy.to_le_bytes()); // a1, the initial buy in the settle asset
    d.extend_from_slice(&1u64.to_le_bytes()); // a2, min tokens out
    d.push(0); // reserved
    d.push(0); // settle == 0 → lamports
    d.push(0); // is_cashback_enabled
    d
}

/// The mobile proxy DERIVES its curve from `ta[1]`, so there is no curve index to compare against.
/// The index-free form of the same rule: the derived PDA must be an account of the very
/// instruction (a `create` CPI cannot run without it).  A reordered proxy therefore fails safe
/// instead of handing us a well-formed BUY on some other live coin.
#[test]
fn a_mobile_launch_whose_mint_index_moved_is_discarded() {
    let creator = kp(7);
    let new_mint = kp(8);
    let l = list(&[(creator.pubkey(), "creator", "good")]);
    let data = mobile_create_data(creator.pubkey(), 250_000_000);
    // the proxy's own list: base mint 1, quote 2, curve 10, user 13 (`mobile_curve_accounts`)
    let ok = accounts(35, &[(1, new_mint.pubkey()), (2, WSOL), (10, wire::bonding_curve(&new_mint.pubkey())), (13, creator.pubkey()), (26, PUMP)]);
    let tx = legacy(&creator, &[&new_mint], &[ix(PUMP_MOBILE, &ok, &[new_mint.pubkey(), creator.pubkey()], data.clone())]);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.key.lane, t.key.mint), (Lane::C, new_mint.pubkey()));
    assert_eq!(t.curve_or_pool, wire::bonding_curve(&new_mint.pubkey()));
    assert_eq!(t.creator_launch.expect("launch").dev_buy_lamports, 250_000_000);
    // the proxy reorders and `ta[1]` is now some other real account: the derived PDA is in no
    // slot of this instruction, so the launch is refused rather than built on the wrong coin
    let moved = accounts(35, &[(1, dummy(4242)), (2, WSOL), (10, wire::bonding_curve(&new_mint.pubkey())), (13, creator.pubkey()), (26, PUMP)]);
    let tx = legacy(&creator, &[], &[ix(PUMP_MOBILE, &moved, &[creator.pubkey()], data)]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::PumpMobile, DiscardReason::LayoutDrift));
}

/// DECISIONS 47: dedup before sizing is the condition of shipping Padre AT ALL — "without dedup
/// before sizing our position would be about 2.5× the wallet's".  The `Route` form already failed
/// closed; the V2 forms published a size with no key at all.
#[test]
fn a_padre_v2_trade_with_no_nonce_fails_closed() {
    let f = fixture("padre_verified.json");
    let data = sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFun"], 0);
    let user = kp(2);
    let l = list(&[(user.pubkey(), "wallet", "strict")]);
    // the same instruction WITHOUT its `ValidateNonce`
    let tx = legacy(&user, &[], &[ix(PADRE, &padre_buy_accounts(user.pubkey()), &[user.pubkey()], data.clone())]);
    assert_eq!(discard(detect(&tx, &l)), (Terminal::Padre, DiscardReason::NoDedupKey));
    // with the marker it is a trigger again
    let tx = legacy(&user, &[], &[validate_nonce(user.pubkey(), 0x1234), ix(PADRE, &padre_buy_accounts(user.pubkey()), &[user.pubkey()], data)]);
    assert_eq!(trigger(detect(&tx, &l)).dedup, Some((user.pubkey(), 0x1234)));
}

/// The ring is consulted BEFORE the validity checks, so a multicast copy of a transaction those
/// checks reject counts once, not 2–3 times — the per-terminal discard counter is what the §11
/// layout alarm is calibrated on, and Padre inflates it ~2.6× otherwise (`terminals.md:215-219`).
#[test]
fn padre_copies_of_a_rejected_trade_are_deduplicated_too() {
    let f = fixture("padre_verified.json");
    let data = sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFun"], 0);
    let user = kp(2);
    let l = list(&[(user.pubkey(), "wallet", "strict")]);
    // ta[0] is not the mint's curve: `LayoutDrift`, one of the four checks that used to return
    // before the ring
    let accts = accounts(29, &[(0, wire::bonding_curve(&dummy(77))), (2, mint()), (3, WSOL), (14, user.pubkey()), (15, dummy(779)), (27, PUMP)]);
    let tx = legacy(&user, &[], &[validate_nonce(user.pubkey(), 0x5150), ix(PADRE, &accts, &[user.pubkey()], data)]);
    let mut d = Detector::new();
    assert_eq!(
        match d.detect(&mut view(&tx), &l, &ctx(1, 1)) {
            Outcome::Discard { terminal, why } => (terminal, why),
            other => panic!("{other:?}"),
        },
        (Terminal::Padre, DiscardReason::LayoutDrift)
    );
    match d.detect(&mut view(&tx), &l, &ctx(1, 2)) {
        Outcome::Duplicate { terminal, dedup } => assert_eq!((terminal, dedup), (Terminal::Padre, (user.pubkey(), 0x5150))),
        other => panic!("the second copy must not count as a second discard: {other:?}"),
    }
}

/// DECISIONS 49(b): the default-size paper arm exists so the fallback is "adopted or dropped by
/// numbers rather than by argument" — and the numbers must be measured on triggers a REPAIRED
/// DECODER would have traded.  Running it on every discard put Axiom's and Padre's
/// non-WSOL-quoted rows in the denominator, which SPEC §11's baseline hour makes the majority
/// (`non_sol_quote` 203 + `unknown` 10 of 332 Axiom discards).  DECISIONS 50(b) measured those:
/// `TradeEvent.sol_amount == 0` on 487/487, the quote mint never WSOL (0 of 544), "**None is a
/// tradable trigger**" — and their `virtual_sol_reserves` are denominated in the quote SPL token,
/// so a 1 SOL paper fill priced off the curve cache is a P&L in the wrong unit.
#[test]
fn the_late_default_arm_skips_structurally_untradable_discards() {
    use hft_bot::ingest::late_default_applies;
    use DiscardReason as D;
    // a decoding OUTAGE: a repaired decoder would have traded these
    for why in [D::Unknown, D::SizeUnknown, D::AltUnknownTable, D::AltIndexOob, D::AltUnresolved, D::NoDedupKey] {
        assert!(late_default_applies(why), "{why:?} is a decoding outage");
    }
    // a CLASSIFICATION: no decoding makes these enterable at any fill
    for why in [
        D::NonWsolQuote,
        D::UsdcQuote,
        D::UsdcSettled,
        D::Inverted,
        D::TwoSided,
        D::NonCanonicalPool,
        D::LayoutDrift,
        D::PercentageSell,
        D::ExactOut,
        D::Router,
        D::SizeZero,
        D::UserNotListed,
        D::AltCoinFromTable,
        D::Envelope,
    ] {
        assert!(!late_default_applies(why), "{why:?} is not a decoding outage");
    }

    // …and through the pipeline: a non-WSOL-quoted Padre buy, whose lead's own `TradeEvent` is in
    // the same frame, queues NOTHING and is counted under its own name instead
    let user = kp(2);
    let l = list(&[(user.pubkey(), "wallet", "strict")]);
    let f = fixture("padre_verified.json");
    let data = sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFun"], 0);
    let accts = accounts(29, &[(0, curve()), (2, mint()), (3, USDC), (14, user.pubkey()), (15, dummy(779)), (27, PUMP)]);
    let tx = legacy(&user, &[], &[ix(PADRE, &accts, &[user.pubkey()], data)]);
    let pump_idx = view(&tx).keys.iter().position(|k| *k == PUMP).expect("pump among the keys") as u32;
    let ev = trade_event(mint(), user.pubkey(), 1_000_000_000, 9_500_000, 3_000_000, 500_000_000_000, true);
    let frame = ws_notification(&tx, 444_527_601, 612, &[(0, pump_idx, ev)]);
    let dir = std::env::temp_dir().join(format!("hft_late_default_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Pipeline::new(&dir, "t", ListHandle::new(l)).expect("pipeline");
    let never = std::sync::atomic::AtomicBool::new(false);
    let recs = vec![Record::new(kind::WS_TEXT, 1, 1, 444_527_601, frame.into_bytes())];
    let c = p.run(&mut VecSource(recs.into()), &never).clone();
    assert_eq!(c.discards_by_terminal["padre"]["non_wsol_quote"], 1, "the frame IS a discard");
    assert_eq!(c.late_default_untradable, 1, "counted, so the arm's denominator stays auditable");
    assert_eq!(c.late_default_buys, 0, "nothing is queued for a trade that could never be entered");
    assert_eq!(c.late_default_wrong_side, 0);
    assert_eq!(c.late_default_unknown, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Review 2026-10-03 (`padre_drift/REPORT.md` §8c): the Padre outage — 0 triggers, 48
/// `layout_drift` discards over eight runs of 3–20 minutes — never raised the drift alarm, which
/// waits for 50 attributed instructions in a CLOSED hour.  Through the pipeline: ten undecodable
/// Padre trades and no decoded one raise ONE level-3 alarm inside the hour, counted, on a row of
/// the trigger log, with the decode kit written by the writer thread.
#[test]
fn a_terminal_that_decodes_nothing_raises_the_floor_alarm_inside_the_hour() {
    let f = fixture("padre_verified.json");
    let data = sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFun"], 0);
    let user = kp(2);
    let l = list(&[(user.pubkey(), "wallet", "strict")]);
    // ta[0] is not the mint's curve: `layout_drift`, as every fee-form Route was on 2026-10-03
    let accts = accounts(29, &[(0, wire::bonding_curve(&dummy(77))), (2, mint()), (3, WSOL), (14, user.pubkey()), (15, dummy(779)), (27, PUMP)]);
    let dir = std::env::temp_dir().join(format!("hft_drift_floor_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Pipeline::new(&dir, "t", ListHandle::new(l)).expect("pipeline");
    let mut recs = Vec::new();
    for i in 0..12u16 {
        // twelve intents (distinct nonces), a few seconds apart, all inside one hour
        let tx = legacy(&user, &[], &[validate_nonce(user.pubkey(), 0x6000 + i), ix(PADRE, &accts, &[user.pubkey()], data.clone())]);
        let at = 1_000_000_000 * (1 + u64::from(i));
        recs.push(Record::new(kind::WS_TEXT, at, at, 444_527_601 + u64::from(i), ws_notification(&tx, 444_527_601 + u64::from(i), 3, &[]).into_bytes()));
    }
    let never = std::sync::atomic::AtomicBool::new(false);
    let c = p.run(&mut VecSource(recs.into()), &never).clone();
    assert_eq!(c.discards_by_terminal["padre"]["layout_drift"], 12);
    assert_eq!(c.triggers, 0);
    assert_eq!((c.drift_floor_alarms, c.drift_alarms), (1, 1), "one floor alarm, once per terminal per hour; the hourly alarm has nothing to say (12 < 50)");
    let lines = hft_bot::ingest::read_trigger_log(&p.log_path).expect("log");
    let alarm: Vec<&serde_json::Value> = lines.iter().filter(|x| x["ev"] == "drift_alarm").collect();
    assert_eq!(alarm.len(), 1);
    assert_eq!(alarm[0]["terminal"], "padre");
    assert!(alarm[0]["note"].as_str().is_some_and(|n| n.contains("decoded 0 of 10")), "{:?}", alarm[0]["note"]);
    // the alarm's row follows the tenth discard, not the end of the hour
    let at = lines.iter().position(|x| x["ev"] == "drift_alarm").expect("row");
    assert_eq!(lines[..at].iter().filter(|x| x["ev"] == "discard").count(), 10);
    // the kit: written off the decision thread, on the disk once the run's log is synced
    assert_eq!(c.decode_kits, 1);
    let kit_dir = dir.join("decode_kits");
    let kits: Vec<_> = std::fs::read_dir(&kit_dir).expect("decode_kits").filter_map(|e| e.ok()).collect();
    assert_eq!(kits.len(), 1, "{kit_dir:?}");
    let kit: hft_bot::drift::DecodeKit = serde_json::from_slice(&std::fs::read(kits[0].path()).expect("kit")).expect("kit json");
    assert_eq!((kit.terminal.as_str(), kit.reason.as_str(), kit.samples.len()), ("padre", "layout_drift", 10));
    assert!(!kit.samples[0].wire_b64.is_empty() && !kit.samples[0].accounts.is_empty(), "raw bytes and the resolved accounts");
    let _ = std::fs::remove_dir_all(&dir);
}
