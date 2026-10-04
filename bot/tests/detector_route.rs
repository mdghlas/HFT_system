//! The two terminal decodes of `docs/archive/PHASE_AUDIT.md` §6 item 3, driven by REAL on-chain bytes.
//!
//! * Padre `Route` — DECISIONS 47, rule `bot/facts/padre_route.md` §8.  Fixture
//!   `fixtures/padre_route_frames.jsonl`: five records copied **verbatim** out of
//!   `bot/out/padre_frames.jsonl` (the 10-minute recording of 2026-09-19), one per form.
//! * Padre `Route` with the platform fee of 2026-10 (`docs/review_2026-10-03/padre_drift/REPORT.md`).
//!   Fixture `fixtures/padre_route_fee_20261003.jsonl`: four REAL v1 transactions of 2026-10-03,
//!   one per form (fee buy, fee sell, fee-less buy, fee-less sell), their wire bytes copied
//!   byte-exact out of the WS frames of `bot/out_tiers_smoke/run_{1,3,5,8}` together with the
//!   frame's own `TradeEvent` and the fee wallet's balance change.  Those bytes are parsed as a live
//!   frame is (`TxView::parse`), with NO key substituted: the detector never checks a signature,
//!   so the recorded lead's own pubkey goes on the list.
//! * Axiom's safe subset — DECISIONS 50(c)(d), sheet `bot/facts/axiom_v3.md`.  Fixture
//!   `fixtures/axiom_v3_frames.jsonl`: nine transactions fetched by `getTransaction`
//!   (`maxSupportedTransactionVersion: 1`) — the sheet's own worked examples of §10.5 and §11.3
//!   plus a fresh `2c`/`2b` pair and one instance of every new-block route shape.  Axiom's
//!   envelopes are all v1, which `scripts/extract_terminal_frames.py` skips, so RPC is the only
//!   bounded way to get them (task brief).
//!
//! Neither fixture is hand-edited.  The ONE substitution each test makes is the trader's pubkey:
//! a recorded wallet has no keypair here, so its key is replaced at every index it occupies by a
//! test keypair that can sign.  Mint, bonding curve, quote mint, account count and geometry stay
//! exactly as they were on chain — which is the whole point, because those are what the rules read.

mod common;

use base64::Engine as _;
use common::*;
use hft_bot::detector::tier2::{AXIOM, PADRE, PADRE_ROUTE_DISC};
use hft_bot::detector::{Detector, DiscardReason, Outcome, Terminal, Trigger};
use hft_bot::envelope::TxView;
use hft_bot::types::{EnvelopeKind, Side, Venue};
use hft_bot::wire::{self, PUMP};
use solana_keypair::Keypair;
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

// ------------------------------------------------------------------ fixture records

/// One instruction of a recorded transaction: its program, its resolved account list and, per
/// account, whether the raw frame could resolve it (false = it came out of a lookup table, so a
/// pre-confirmation reader does NOT have it).
struct FrameIx {
    program: Pubkey,
    program_alt: bool,
    accounts: Vec<(Pubkey, bool)>,
    data: Vec<u8>,
}

/// One defect in the recording extractor is repaired here rather than in the fixture, which stays
/// verbatim: it writes the all-zero System program key with one leading `1` too many (33
/// characters = 33 zero bytes, `WrongSize` to a real base58 decoder).  Every other key in the file
/// round-trips, and the System program is read by no rule — recorded in `bot/BUILD_LOG.md` so the
/// producer gets fixed too.
fn pk_of(v: &serde_json::Value) -> Pubkey {
    let s = v.as_str().expect("pubkey string");
    if s.chars().all(|c| c == '1') {
        return Pubkey::default();
    }
    s.parse().expect("pubkey")
}

fn jsonl(name: &str) -> Vec<serde_json::Value> {
    let p = root().join("tests/fixtures").join(name);
    let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    text.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).expect("fixture line")).collect()
}

/// Every key of `ix` mapped through `swap` (the trader substitution).
fn subst(k: Pubkey, swap: &(Pubkey, Pubkey)) -> Pubkey {
    if k == swap.0 {
        swap.1
    } else {
        k
    }
}

// ------------------------------------------------------------------ Padre: the recorded frames

/// The Padre `Route` instructions of one recorded transaction, with the trader replaced.
fn padre_frame(rec: &serde_json::Value, user: Pubkey) -> (Vec<FrameIx>, u16) {
    let ixs = rec["instructions"].as_array().expect("instructions");
    let mut route_user = None;
    for ix in ixs {
        let d = hex(ix["data_hex"].as_str().expect("data"));
        if ix["program"].as_str() == Some("term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3") && d.len() >= 8 && d[..8] == [0xe5, 0x17, 0xcb, 0x97, 0x7a, 0xe3, 0xad, 0x2a] {
            route_user = Some(pk_of(&ix["account_keys"][0]));
        }
    }
    let swap = (route_user.expect("a Route instruction"), user);
    let mut nonce = 0u16;
    let mut out = Vec::new();
    for ix in ixs {
        let program: Pubkey = pk_of(&ix["program"]);
        let data = hex(ix["data_hex"].as_str().expect("data"));
        if data.len() >= 10 && data[..8] == [0xde, 0x44, 0xee, 0x3b, 0xb9, 0xb6, 0x3f, 0x88] {
            nonce = u16::from_le_bytes([data[8], data[9]]);
        }
        let keys = ix["account_keys"].as_array().expect("account_keys");
        let alt = ix["accounts_alt_loaded"].as_array().expect("accounts_alt_loaded");
        let accounts = keys.iter().zip(alt.iter()).map(|(k, a)| (subst(pk_of(k), &swap), a.as_bool().unwrap_or(false))).collect();
        out.push(FrameIx { program, program_alt: ix["program_alt_loaded"].as_bool().unwrap_or(false), accounts, data });
    }
    (out, nonce)
}

/// A v0 transaction that reproduces the frame as the PRE-CONFIRMATION lane sees it: everything the
/// recording marked ALT-loaded goes into the table and is therefore UNRESOLVED here, exactly as it
/// is on a raw pre-confirmation frame with no cache (`bot/facts/lookup_tables.md`, DECISIONS 46).
fn v0_from_frame(payer: &Keypair, ixs: &[FrameIx]) -> VersionedTransaction {
    fn push(k: Pubkey, alt: bool, payer: &Pubkey, statics: &mut Vec<Pubkey>, loaded: &mut Vec<Pubkey>) {
        if k == *payer || statics.contains(&k) || loaded.contains(&k) {
            return;
        }
        if alt {
            loaded.push(k);
        } else {
            statics.push(k);
        }
    }
    let me = payer.pubkey();
    let mut statics: Vec<Pubkey> = Vec::new();
    let mut loaded: Vec<Pubkey> = Vec::new();
    for ix in ixs {
        push(ix.program, ix.program_alt, &me, &mut statics, &mut loaded);
        for (k, alt) in &ix.accounts {
            push(*k, *alt, &me, &mut statics, &mut loaded);
        }
    }
    let index_of = |k: &Pubkey| -> u8 {
        if *k == payer.pubkey() {
            return 0;
        }
        if let Some(i) = statics.iter().position(|s| s == k) {
            return (i + 1) as u8;
        }
        let i = loaded.iter().position(|s| s == k).expect("key placed");
        (1 + statics.len() + i) as u8
    };
    let compiled: Vec<(u8, Vec<u8>, Vec<u8>)> =
        ixs.iter().map(|ix| (index_of(&ix.program), ix.accounts.iter().map(|(k, _)| index_of(k)).collect(), ix.data.clone())).collect();
    v0_with_table(payer, statics.clone(), loaded.len() as u8, &compiled)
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

/// The record whose `Route` payload is `len` bytes long.
fn padre_rec(recs: &[serde_json::Value], len: usize) -> &serde_json::Value {
    recs.iter()
        .find(|r| {
            r["instructions"].as_array().expect("ixs").iter().any(|ix| {
                let d = ix["data_hex"].as_str().unwrap_or("");
                d.starts_with("e517cb977ae3ad2a") && d.len() / 2 == len
            })
        })
        .unwrap_or_else(|| panic!("no {len}-byte Route in the fixture"))
}

/// `padre_route.md` §2, §3, §5: the 60-byte SOL buy — size `u64@14` fee-inclusive and exact,
/// mint `ta[9]`, curve `ta[11]` (the derived PDA), user `ta[0]`, and **no ALT resolution**.
#[test]
fn padre_route_60_buy_size_at_14_alt_free() {
    let recs = jsonl("padre_route_frames.jsonl");
    let rec = padre_rec(&recs, 60);
    let user = kp(11);
    let (ixs, nonce) = padre_frame(rec, user.pubkey());
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = v0_from_frame(&user, &ixs);
    let t = trigger(detect(&tx, &l));
    assert_eq!((t.terminal, t.side, t.venue), (Terminal::Padre, Side::Buy, Venue::Curve));
    // the transaction's own TradeEvent: 14,962,962 lamports to the curve, and the declared field
    // is the fee-inclusive gross `quote + fee + creator_fee` (177/177 in the recording)
    assert_eq!(t.size_lamports, 15_150_000);
    assert!(t.size_exact, "the Padre buy field is exact, not a ceiling (405/405 across two windows)");
    let ev = &rec["trade_events"][0];
    assert_eq!(ev["sol_amount"].as_u64(), Some(14_962_962));
    assert_eq!(ev["is_buy"].as_bool(), Some(true));
    assert_eq!(t.key.mint.to_string(), ev["mint"].as_str().expect("mint"));
    assert_eq!(t.curve_or_pool, wire::bonding_curve(&t.key.mint), "the curve is the derived PDA, not a trusted index");
    assert_eq!(t.dedup, Some((user.pubkey(), nonce)));
    // the pump program itself IS in the lookup table on this frame, and the decode did not need it
    let route = ixs.iter().find(|x| x.program == PADRE && x.data.len() == 60).expect("route ix");
    assert!(route.accounts.iter().any(|(k, alt)| *k == PUMP && *alt), "the recorded frame keeps pump in the table");
}

/// The 51-byte SOL sell: size `u64@30` = the executed token amount exactly, mint `ta[11]`,
/// curve `ta[9]` (`padre_route.md` §2, §3).
#[test]
fn padre_route_51_sell_size_at_30_exact_tokens() {
    let recs = jsonl("padre_route_frames.jsonl");
    let rec = padre_rec(&recs, 51);
    let user = kp(12);
    let (ixs, nonce) = padre_frame(rec, user.pubkey());
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let t = trigger(detect(&v0_from_frame(&user, &ixs), &l));
    assert_eq!((t.terminal, t.side, t.venue), (Terminal::Padre, Side::Sell, Venue::Curve));
    let ev = &rec["trade_events"][0];
    assert_eq!(ev["is_buy"].as_bool(), Some(false));
    assert_eq!(Some(t.size_lamports), ev["token_amount"].as_u64(), "u64@30 == TradeEvent.token_amount (258/258)");
    assert!(t.size_exact);
    assert_eq!(t.key.mint.to_string(), ev["mint"].as_str().expect("mint"));
    assert_eq!(t.curve_or_pool, wire::bonding_curve(&t.key.mint));
    assert_eq!(t.dedup, Some((user.pubkey(), nonce)));
}

/// `padre_route.md` §3, §B.7: every multi-leg form is token-quoted and carries NO SOL amount, and
/// the 33-byte form carries no pump leg at all — all counted discards, never a guessed size.
#[test]
fn padre_route_multileg_forms_are_counted_discards() {
    let recs = jsonl("padre_route_frames.jsonl");
    for len in [86usize, 64, 33] {
        let rec = padre_rec(&recs, len);
        let user = kp(13);
        let (ixs, _) = padre_frame(rec, user.pubkey());
        let l = list(&[(user.pubkey(), "wallet", "hot")]);
        assert_eq!(discard(detect(&v0_from_frame(&user, &ixs), &l)), (Terminal::Padre, DiscardReason::Unknown), "len {len}");
    }
}

/// DECISIONS 47, the condition of shipping: Padre multicasts 2–3 copies per intent, so once an
/// intent — one `(fee payer, ValidateNonce u16)` — has been DECIDED, another transaction of it is
/// a `Duplicate`, not a second position, and the ring is consulted BEFORE the trigger (and
/// therefore before any sizing) is emitted.
///
/// Changed by review A1 (2026-10-03), because it encoded the defect: it asserted `Duplicate` for
/// the second sight of a key whatever had been done with the first.  With the outcome rule the
/// first copy is often a sighting that is only HELD, and the ring then swallowed the copy that
/// carried the outcome — the trigger was never decided.  The ring now answers `Duplicate` only
/// for an intent ingest decided (`mark_decided`), and only for ANOTHER transaction of it: the
/// same transaction on a second feed is ingest's `duplicate_feed`, as for every other terminal.
#[test]
fn padre_route_intent_dedup_before_sizing() {
    let recs = jsonl("padre_route_frames.jsonl");
    let rec = padre_rec(&recs, 60);
    let user = kp(14);
    let (ixs, nonce) = padre_frame(rec, user.pubkey());
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = v0_from_frame(&user, &ixs);
    let mut v = view(&tx);
    // another transaction of the SAME intent, as the multicast fleet sends it: its own signature
    let mut copy = v.clone();
    copy.signature[0] ^= 0xff;
    let mut d = Detector::new();
    let first = trigger(d.detect(&mut v, &l, &ctx(1, 1)));
    assert_eq!(first.dedup, Some((user.pubkey(), nonce)));
    // nothing was decided on the first copy (a sighting with no outcome): the next copy — the
    // backbone's, or a multicast one — must still reach ingest, which decides once
    assert!(matches!(d.detect(&mut v, &l, &ctx(1, 1)), Outcome::Trigger(_)), "the copy that carries the outcome was swallowed by the ring");
    assert!(matches!(d.detect(&mut copy, &l, &ctx(1, 2)), Outcome::Trigger(_)));
    // ingest decides, on the first transaction
    d.mark_decided((user.pubkey(), nonce), &v.signature);
    // a second copy of the SAME intent, in a later slot, as the multicast fleet delivers it
    match d.detect(&mut copy, &l, &ctx(2, 9)) {
        Outcome::Duplicate { terminal, dedup } => assert_eq!((terminal, dedup), (Terminal::Padre, (user.pubkey(), nonce))),
        other => panic!("expected a duplicate, got {other:?}"),
    }
    // the decided transaction itself on another feed is not a multicast copy
    assert!(matches!(d.detect(&mut v, &l, &ctx(1, 1)), Outcome::Trigger(_)), "the same transaction on a second feed is ingest's `duplicate_feed`");
    assert_eq!(d.dedup_len(), 1);
}

/// A `Route` with no `ValidateNonce` cannot be deduplicated, so it may not size anything
/// (DECISIONS 47): its own counter, not a trigger.
#[test]
fn padre_route_without_nonce_is_refused() {
    let recs = jsonl("padre_route_frames.jsonl");
    let rec = padre_rec(&recs, 60);
    let user = kp(15);
    let (ixs, _) = padre_frame(rec, user.pubkey());
    let without: Vec<FrameIx> = ixs.into_iter().filter(|x| !(x.data.len() >= 8 && x.data[..8] == [0xde, 0x44, 0xee, 0x3b, 0xb9, 0xb6, 0x3f, 0x88])).collect();
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    assert_eq!(discard(detect(&v0_from_frame(&user, &without), &l)), (Terminal::Padre, DiscardReason::NoDedupKey));
}

/// The PDA guard of `padre_route.md` §8 is what makes a moved account list a discard rather than a
/// wrong coin: bend one byte of the mint and the derived curve no longer matches.
#[test]
fn padre_route_wrong_coin_fails_the_pda_guard() {
    let recs = jsonl("padre_route_frames.jsonl");
    let rec = padre_rec(&recs, 60);
    let user = kp(16);
    let (mut ixs, _) = padre_frame(rec, user.pubkey());
    let route = ixs.iter_mut().find(|x| x.program == PADRE && x.data.len() == 60).expect("route");
    route.accounts[9].0 = dummy(4242);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    assert_eq!(discard(detect(&v0_from_frame(&user, &ixs), &l)), (Terminal::Padre, DiscardReason::LayoutDrift));
}

// ------------------------------------------------------------------ Padre: the 2026-10 fee forms, real v1 bytes

/// One record's recorded wire bytes, parsed exactly as a live frame is.
fn fee_view(rec: &serde_json::Value) -> TxView {
    let b64 = rec["wire_b64"].as_str().expect("wire_b64");
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).expect("base64");
    TxView::parse(&bytes).expect("the recorded v1 bytes parse")
}

fn fee_rec<'a>(recs: &'a [serde_json::Value], form: &str) -> &'a serde_json::Value {
    recs.iter().find(|r| r["form"].as_str() == Some(form)).unwrap_or_else(|| panic!("no {form} record in the fixture"))
}

/// The recorded lead: the `TradeEvent`'s user, which is also the fee payer and `ta[0] == ta[1]`.
fn fee_lead(rec: &serde_json::Value) -> Pubkey {
    rec["trade_event"]["user"].as_str().expect("user").parse().expect("user pubkey")
}

/// The index of the transaction's `Route` instruction.
fn route_at(v: &TxView) -> usize {
    v.ixs.iter().position(|x| v.program_of(x) == Some(&PADRE) && x.data.len() >= 8 && x.data[..8] == PADRE_ROUTE_DISC).expect("a Route instruction")
}

/// A fresh detector (and so an empty dedup ring) on one view, the lead listed.
fn fee_detect(v: &mut TxView, lead: Pubkey, slot: u64) -> Outcome {
    let l = list(&[(lead, "wallet", "hot")]);
    let mut d = Detector::new();
    d.detect(v, &l, &ctx(slot, 1))
}

/// 2026-10-03: Padre began charging a platform fee on `Route` — `u16@len-5` = 100 bps and three
/// more accounts — and the old pin of 36 / 33 accounts discarded every Padre trade of the day as
/// `layout_drift` (160 of 160 logged rows; `docs/review_2026-10-03/padre_drift/REPORT.md`).  On
/// four REAL v1 transactions, one per form: the fee forms decode, the buy size is NET of Padre's
/// cut — equal to the frame's own `sol_amount + fee + creator_fee`, the identity 1,226 of 1,226
/// fee buys held — and the cut equals what the fee wallet was credited; the fee-less forms decode
/// as before IN v1, which is what shows the v1 envelope was never the cause.
#[test]
fn padre_route_fee_forms_decode_on_real_v1_bytes() {
    let recs = jsonl("padre_route_fee_20261003.jsonl");
    assert_eq!(recs.len(), 4, "one record per form");
    for rec in &recs {
        let form = rec["form"].as_str().expect("form");
        let ev = &rec["trade_event"];
        let lead = fee_lead(rec);
        let mut v = fee_view(rec);
        assert_eq!(v.envelope, EnvelopeKind::V1, "{form}");
        assert_eq!(bs58::encode(v.signature).into_string(), rec["signature"].as_str().expect("signature"), "{form}: the bytes are that transaction");
        let r = route_at(&v);
        assert_eq!(Some(v.ixs[r].accounts.len() as u64), rec["n_accounts"].as_u64(), "{form}");
        let fee_bps = rec["fee_bps"].as_u64().expect("fee_bps");
        let len = v.ixs[r].data.len();
        assert_eq!(u64::from(u16::from_le_bytes([v.ixs[r].data[len - 5], v.ixs[r].data[len - 4]])), fee_bps, "{form}: the fee field");
        let t = trigger(fee_detect(&mut v, lead, rec["slot"].as_u64().expect("slot")));
        let buy = ev["is_buy"].as_bool().expect("is_buy");
        let side = if buy { Side::Buy } else { Side::Sell };
        assert_eq!((t.terminal.clone(), t.side, t.venue), (Terminal::Padre, side, Venue::Curve), "{form}");
        assert!(t.size_exact, "{form}");
        assert_eq!(t.key.lead, lead, "{form}");
        assert_eq!(t.key.mint.to_string(), ev["mint"].as_str().expect("mint"), "{form}");
        assert_eq!(t.curve_or_pool, wire::bonding_curve(&t.key.mint), "{form}: the curve is the derived PDA");
        let nonce = u16::try_from(rec["nonce"].as_u64().expect("nonce")).expect("u16 nonce");
        assert_eq!(t.dedup, Some((lead, nonce)), "{form}: (fee payer, ValidateNonce)");
        assert_eq!(t.lead_token_account.map(|k| k.to_string()).as_deref(), rec["lead_token_account"].as_str(), "{form}: ta[8] / ta[13]");
        let declared = rec["declared"].as_u64().expect("declared");
        if buy {
            let gross = ev["sol_amount"].as_u64().expect("sol") + ev["fee"].as_u64().expect("fee") + ev["creator_fee"].as_u64().expect("creator_fee");
            assert_eq!(t.size_lamports, gross, "{form}: what reached the curve, fee-inclusive");
            assert_eq!(declared - t.size_lamports, rec["fee_wallet_lamports"].as_u64().expect("fee_wallet_lamports"), "{form}: Padre's cut == its fee wallet's credit");
            if fee_bps > 0 {
                assert!(t.size_lamports < declared, "{form}: the declared amount is gross of the cut and is NOT the size");
            }
        } else {
            assert_eq!(Some(t.size_lamports), ev["token_amount"].as_u64(), "{form}: u64@30 == TradeEvent.token_amount");
            assert_eq!(t.size_lamports, declared, "{form}");
        }
    }
}

/// The fee form's own guards, on the same real bytes: three more accounts exactly when a fee is
/// charged; a rate the size rule was never checked on is a counted `unknown`; a fee block whose
/// `ta[n-2]` is not `ta[6]`, or a WSOL slot holding something else, is a layout change — never a
/// trade at a guessed size.
#[test]
fn padre_route_fee_block_is_pinned() {
    let recs = jsonl("padre_route_fee_20261003.jsonl");
    for form in ["buy_fee", "sell_fee"] {
        let rec = fee_rec(&recs, form);
        let lead = fee_lead(rec);
        let slot = rec["slot"].as_u64().expect("slot");
        let base = fee_view(rec);
        let r = route_at(&base);
        let len = base.ixs[r].data.len();
        let n = base.ixs[r].accounts.len();
        assert!(matches!(fee_detect(&mut base.clone(), lead, slot), Outcome::Trigger(_)), "{form}: the untouched bytes decode");
        // a rate never seen: 50 bps
        let mut v = base.clone();
        v.ixs[r].data[len - 5] = 50;
        assert_eq!(discard(fee_detect(&mut v, lead, slot)), (Terminal::Padre, DiscardReason::Unknown), "{form}: 50 bps");
        // the field says no fee, but the block is there
        let mut v = base.clone();
        v.ixs[r].data[len - 5] = 0;
        assert_eq!(discard(fee_detect(&mut v, lead, slot)), (Terminal::Padre, DiscardReason::LayoutDrift), "{form}: 0 bps with the block");
        // a fee, one account short
        let mut v = base.clone();
        v.ixs[r].accounts.truncate(n - 1);
        assert_eq!(discard(fee_detect(&mut v, lead, slot)), (Terminal::Padre, DiscardReason::LayoutDrift), "{form}: n - 1 accounts");
        // the block's repeat of the trader's WSOL account moved
        let mut v = base.clone();
        v.ixs[r].accounts[n - 2] = v.ixs[r].accounts[n - 4];
        assert_eq!(discard(fee_detect(&mut v, lead, slot)), (Terminal::Padre, DiscardReason::LayoutDrift), "{form}: ta[n-2] != ta[6]");
        // a WSOL slot of the block holding the fee wallet instead
        let mut v = base.clone();
        v.ixs[r].accounts[n - 1] = v.ixs[r].accounts[n - 4];
        assert_eq!(discard(fee_detect(&mut v, lead, slot)), (Terminal::Padre, DiscardReason::LayoutDrift), "{form}: ta[n-1] != WSOL");
    }
}

// ------------------------------------------------------------------ Axiom: the fetched frames

/// One Axiom `0x00` instruction of a fetched transaction, its trader replaced by `user`.
fn axiom_ix(rec: &serde_json::Value, user: Pubkey) -> (Vec<Pubkey>, Vec<u8>) {
    let ix = rec["axiom_ixs"]
        .as_array()
        .expect("axiom_ixs")
        .iter()
        .find(|ix| {
            let d = hex(ix["data_hex"].as_str().unwrap_or(""));
            d.first() == Some(&0x00) && d.len() >= 22
        })
        .expect("an Axiom 0x00 instruction");
    let data = hex(ix["data_hex"].as_str().expect("data"));
    let keys: Vec<Pubkey> = ix["account_keys"].as_array().expect("account_keys").iter().map(pk_of).collect();
    // the trader is `ta[p+18]` on the new block and `ta[14]` on the old one (`axiom_v3.md` §2);
    // every index holding that key becomes the test signer, so `ta[1] == trader` survives too
    let ps: Vec<usize> = keys.iter().enumerate().filter(|(_, k)| **k == PUMP).map(|(i, _)| i).collect();
    let trader_i = match (ps.first(), ps.get(1)) {
        (Some(p), Some(q)) if q - p == 14 => 14,
        (Some(p), Some(_)) => p + 18,
        _ => 1,
    };
    let trader = keys[trader_i];
    (keys.into_iter().map(|k| if k == trader { user } else { k }).collect(), data)
}

fn axiom_rec(recs: &[serde_json::Value], route_hex: &str) -> serde_json::Value {
    recs.iter()
        .find(|r| {
            r["axiom_ixs"].as_array().expect("ixs").iter().any(|ix| {
                let d = hex(ix["data_hex"].as_str().unwrap_or(""));
                d.first() == Some(&0x00) && d.len() >= 22 && hex_of(&d[19..19 + d[18] as usize]) == route_hex
            })
        })
        .unwrap_or_else(|| panic!("no route {route_hex} in the fixture"))
        .clone()
}

fn hex_of(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn axiom_outcome(rec: &serde_json::Value, user: &Keypair) -> Outcome {
    let (keys, data) = axiom_ix(rec, user.pubkey());
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = legacy(user, &[], &[ix(AXIOM, &keys, &[user.pubkey()], data)]);
    let mut d = Detector::new();
    d.detect(&mut view(&tx), &l, &ctx(448_477_000, 7))
}

/// The SOL-quoted block still decodes with the anchor moved from the fixed `ta[5]` to the lowest
/// pump index — on the renumbered ids AND on `21` / `1a`, which DECISIONS 50 measured still live
/// (`axiom_v3.md` §10.5(1), §11.3(1)).  Sizes are checked against each transaction's own
/// `TradeEvent`.
#[test]
fn axiom_sol_quoted_block_decodes_on_the_lowest_pump_anchor() {
    let recs = jsonl("axiom_v3_frames.jsonl");
    for (route, side, exact) in [("2c", Side::Buy, true), ("21", Side::Buy, true), ("2b", Side::Sell, false), ("1a", Side::Sell, false)] {
        let rec = axiom_rec(&recs, route);
        let user = kp(21);
        let t = trigger(axiom_outcome(&rec, &user));
        assert_eq!((t.terminal, t.side, t.venue), (Terminal::Axiom, side, Venue::Curve), "route {route}");
        assert_eq!(t.size_exact, exact, "route {route}: a router-declared sell is an upper bound");
        assert_eq!(t.curve_or_pool, wire::bonding_curve(&t.key.mint), "route {route}");
        let ev = &rec["trade_events"][0];
        assert_eq!(ev["is_buy"].as_bool(), Some(side == Side::Buy), "route {route}");
        if side == Side::Sell {
            assert_eq!(Some(t.size_lamports), ev["token_amount"].as_u64(), "route {route}: p1 == token_amount here");
        } else {
            // DECISIONS 45, the identity the new hop ids were re-derived against: `p1 −
            // (sol_amount + fee + creator_fee) ∈ {0, −1}` on 83 of 83 buys.  The fixture carries
            // `fee` and `creator_fee`, so the test asserts that identity and not a ±1.7% band —
            // a band this wide passes on a decoder that dropped the creator fee entirely.
            let sol = ev["sol_amount"].as_u64().expect("sol");
            match (ev["fee"].as_u64(), ev["creator_fee"].as_u64()) {
                (Some(fee), Some(creator_fee)) => {
                    let gross = sol + fee + creator_fee;
                    assert!(
                        t.size_lamports == gross || t.size_lamports + 1 == gross,
                        "route {route}: p1 {} − (sol + fee + creator_fee) {gross} must be 0 or −1",
                        t.size_lamports
                    );
                }
                // an older capture with no fee fields: only the band can be checked, and it is
                // recorded as the weaker assertion it is
                _ => assert!(t.size_lamports >= sol && t.size_lamports - sol <= sol / 60, "route {route}: p1 is the fee-inclusive gross"),
            }
        }
    }
}

/// DECISIONS 50(b)(c): the non-SOL-quoted block is now NAMED.  Every one of these is a real
/// pump.fun curve trade whose quote asset is an SPL token — identified by geometry and the curve
/// PDA, classified by reading `ta[p+7]`, and discarded as `non_sol_quote` rather than `unknown`.
/// Two of the three have `p != 5`, which is exactly what the old fixed anchor got wrong.
#[test]
fn axiom_new_block_is_named_non_wsol_quote() {
    let recs = jsonl("axiom_v3_frames.jsonl");
    for route in ["2d0e0d00", "0d0e2e00", "2a2e00"] {
        let rec = axiom_rec(&recs, route);
        let user = kp(22);
        assert_eq!(discard(axiom_outcome(&rec, &user)), (Terminal::Axiom, DiscardReason::NonWsolQuote), "route {route}");
        // the geometry the rule used: pump twice, 30 (sell) or 31 (buy) apart, and never at 5 on a buy
        let (keys, data) = axiom_ix(&rec, user.pubkey());
        let ps: Vec<usize> = keys.iter().enumerate().filter(|(_, k)| **k == PUMP).map(|(i, _)| i).collect();
        assert_eq!(ps.len(), 2, "route {route}");
        let gap = ps[1] - ps[0];
        assert_eq!(gap, if data[17] == 1 { 30 } else { 31 }, "route {route}");
        assert_eq!(wire::bonding_curve(&keys[ps[0] + 6]), keys[ps[0] + 15], "route {route}: the curve is the mint's PDA");
        assert_ne!(keys[ps[0] + 7], hft_bot::wire::WSOL, "route {route}: 0 of 688 new-block quotes were WSOL");
    }
}

/// `axiom_v3.md` §11.2: a decoder that keeps the OLD block's offsets on the new one reads a real
/// but wrong pubkey — pump's own `Global` PDA — as the "mint", 72 of 72.  Only the bonding-curve
/// derivation rejects it.  This pins that the wrong reading is in fact wrong, on real bytes.
#[test]
fn axiom_new_block_stale_offsets_would_read_the_wrong_coin() {
    let recs = jsonl("axiom_v3_frames.jsonl");
    for route in ["2d0e0d00", "0d0e2e00"] {
        let rec = axiom_rec(&recs, route);
        let (keys, _) = axiom_ix(&rec, kp(23).pubkey());
        let p = keys.iter().position(|k| *k == PUMP).expect("pump");
        let stale_mint = keys[p + 5];
        let stale_curve = keys[p + 6];
        assert_ne!(wire::bonding_curve(&stale_mint), stale_curve, "route {route}: the stale pair must not derive");
        assert_ne!(stale_mint, keys[p + 6], "route {route}");
    }
}

/// A transaction's Axiom instructions are the swap PLUS its siblings (`01`/10 wrap, `05`/1,
/// `03`/2, `06`/9 — `axiom_v3.md` §2).  `detect()` lets the FIRST discard name the whole
/// transaction, so while those siblings discarded as `unknown` the swap's own verdict never
/// surfaced: all 213 Axiom discards of the 1-hour shadow window were the sibling's, 0 the swap's.
/// They are `Ignore(NonTrade)` now, and this pins that a real `2d` transaction reports
/// `non_sol_quote` with every sibling present — the counter DECISIONS 50(e) says to watch.
#[test]
fn axiom_siblings_do_not_mask_the_swap_verdict() {
    let recs = jsonl("axiom_v3_frames.jsonl");
    let rec = axiom_rec(&recs, "2d0e0d00");
    let user = kp(25);
    let (swap_keys, _) = axiom_ix(&rec, user.pubkey());
    let mut ixs = Vec::new();
    let mut siblings = 0usize;
    for a in rec["axiom_ixs"].as_array().expect("axiom_ixs") {
        let data = hex(a["data_hex"].as_str().expect("data"));
        if data.first() == Some(&0x00) {
            ixs.push(ix(AXIOM, &swap_keys, &[user.pubkey()], data));
        } else {
            siblings += 1;
            let keys: Vec<Pubkey> = a["account_keys"].as_array().expect("keys").iter().map(pk_of).collect();
            ixs.push(ix(AXIOM, &keys, &[], data));
        }
    }
    assert!(siblings > 0, "the fixture transaction carries at least one sibling");
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = legacy(&user, &[], &ixs);
    let mut d = Detector::new();
    assert_eq!(
        discard(d.detect(&mut view(&tx), &l, &ctx(448_413_000, 3))),
        (Terminal::Axiom, DiscardReason::NonWsolQuote),
        "the swap's verdict, not the sibling's"
    );
}

/// The two forms the id/length gate still loses, on the sheet's own worked examples: a `2d` sell
/// carrying an extra hop payload (len 35 ≠ 21+n) and a gap-31 curve buy with NO allow-listed hop
/// id at all (`axiom_v3.md` §10.5(2), §11.3(2)).  Both are real curve trades; both are counted
/// discards here, which is recall lost, never a wrong size (DECISIONS 41).
#[test]
fn axiom_unmapped_length_and_hopless_route_are_counted_discards() {
    let recs = jsonl("axiom_v3_frames.jsonl");
    for route in ["2d0a0800", "0a0a00"] {
        let rec = axiom_rec(&recs, route);
        let user = kp(24);
        assert_eq!(discard(axiom_outcome(&rec, &user)), (Terminal::Axiom, DiscardReason::Unknown), "route {route}");
    }
}
