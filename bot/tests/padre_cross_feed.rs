//! Review 2026-10-03, surface A (streams), finding A1 — the Padre `(fee payer, nonce)` ring
//! against the outcome rule.
//!
//! The detector's ring was consulted BEFORE `ingest::detect_and_log` reached its per-signature
//! logic, and it answered `Duplicate` for every copy after the first.  With the outcome rule
//! (CLAUDE.md §3.2, DECISIONS 91(m)) the first copy is often a SIGHTING — a decoded-shred frame, a
//! raw shred, a BAM pre-confirmation — that is held until a copy with an outcome arrives; the
//! backbone's copy then came back `Duplicate`, which neither decided the held sighting nor
//! confirmed it: the trigger was lost, the sighting was swept as unconfirmed and counted toward
//! the lead's mute.  The recorded smoke runs show the pattern on real frames (`run_7`: 11
//! signatures `discard Preproc` → `duplicate Ws`), masked until the Padre decoder read the fee
//! form again (batch 3b item 1).
//!
//! The rule now: the ring answers `Duplicate` only for an intent a DECISION was taken on
//! (`Detector::mark_decided`, called by ingest when it decides), and only for ANOTHER transaction
//! of it — the same transaction on a second feed stays ingest's `duplicate_feed`.  Padre
//! multicasts 2–3 copies per intent (different signatures, one nonce; 48 intents carried 117
//! signatures on 2026-10-03): one sighting, one decision and one confirmation per intent.
//!
//! The first two tests are the reviewer's (`docs/review_2026-10-03/A_streams/tests/padre_cross_feed.rs`).

mod common;

use common::*;
use hft_bot::detector::tier2::{PADRE, PADRE_VALIDATE_NONCE_DISC};
use hft_bot::frame::{kind, Record, Source};
use hft_bot::ingest::{Pipeline, CONFIRM_SLOTS};
use hft_bot::list::ListHandle;
use hft_bot::streams::wsframe::{PreconfFrame, PreprocFrame};
use hft_bot::types::StreamId;
use hft_bot::wire::{self, PUMP, WSOL};
use solana_keypair::Keypair;
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

struct VecSource(std::collections::VecDeque<Record>);

impl Source for VecSource {
    fn id(&self) -> StreamId {
        StreamId::Replay
    }
    fn next(&mut self) -> Option<Record> {
        self.0.pop_front()
    }
}

const MS: u64 = 1_000_000;

fn mint() -> Pubkey {
    "hb7QGttC8sXSQVAymn7aRdtbN3kdDwbQyihtHiipump".parse().expect("mint")
}

fn sample_hex(v: &serde_json::Value, path: &[&str], i: usize) -> Vec<u8> {
    let mut node = v;
    for p in path {
        node = &node[p];
    }
    hex(node["samples"][i]["hex"].as_str().expect("hex"))
}

/// A Padre `V2BuyExactInPumpFun` with its `ValidateNonce` marker (the passing case of
/// `detector_guards.rs::a_padre_v2_trade_with_no_nonce_fails_closed`).  `copy` makes one more
/// transaction of the SAME intent — the same payer, nonce and trade, another signature — as
/// Padre's multicast does: a trailing instruction to an unrelated program, which no rule reads.
fn padre_copy(user: &Keypair, nonce: u16, copy: u8) -> VersionedTransaction {
    let f = fixture("padre_verified.json");
    let data = sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFun"], 0);
    let accts = accounts(29, &[(0, wire::bonding_curve(&mint())), (2, mint()), (3, WSOL), (14, user.pubkey()), (15, dummy(779)), (27, PUMP)]);
    let mut vn = PADRE_VALIDATE_NONCE_DISC.to_vec();
    vn.extend_from_slice(&nonce.to_le_bytes());
    let mut ixs = vec![ix(PADRE, &[dummy(500), user.pubkey()], &[user.pubkey()], vn), ix(PADRE, &accts, &[user.pubkey()], data)];
    if copy > 0 {
        ixs.push(ix(dummy(600), &[], &[], vec![copy]));
    }
    legacy(user, &[], &ixs)
}

fn padre_buy(user: &Keypair, nonce: u16) -> VersionedTransaction {
    padre_copy(user, nonce, 0)
}

fn sig_of(tx: &VersionedTransaction) -> [u8; 64] {
    tx.signatures[0].as_ref().try_into().expect("64 bytes")
}

fn preproc(tx: &VersionedTransaction, slot: u64, at_ms: u64) -> Record {
    Record::new(kind::PREPROC, at_ms, at_ms * MS, slot, PreprocFrame::encode(slot, &sig_of(tx), &wire(tx)))
}

fn ws(tx: &VersionedTransaction, slot: u64, txi: u64, at_ms: u64) -> Record {
    Record::new(kind::WS_TEXT, at_ms, at_ms * MS, slot, ws_notification(tx, slot, txi, &[]).into_bytes())
}

fn pipeline(name: &str, lead: &Keypair) -> (Pipeline, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("hft_review_a1_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    (Pipeline::new(&dir, "t", ListHandle::new(list(&[(lead.pubkey(), "wallet", "hot")]))).expect("pipeline"), dir)
}

fn run_on(p: &mut Pipeline, recs: Vec<Record>) -> (hft_bot::ingest::Counters, Vec<serde_json::Value>) {
    let never = std::sync::atomic::AtomicBool::new(false);
    let c = p.run(&mut VecSource(recs.into()), &never).clone();
    let lines = hft_bot::ingest::read_trigger_log(&p.log_path).expect("log");
    (c, lines)
}

fn run(name: &str, lead: &Keypair, recs: Vec<Record>) -> (hft_bot::ingest::Counters, Vec<serde_json::Value>) {
    let (mut p, dir) = pipeline(name, lead);
    let out = run_on(&mut p, recs);
    let _ = std::fs::remove_dir_all(&dir);
    out
}

fn evs(lines: &[serde_json::Value]) -> Vec<(String, String)> {
    lines.iter().map(|l| (l["ev"].as_str().unwrap_or("").to_string(), l["stream"].as_str().unwrap_or("").to_string())).collect()
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

/// A backbone frame of an unlisted wallet at `slot`: it moves the slot boundary, so the
/// unconfirmed queue is swept, and writes no row.
fn boundary(slot: u64, at_ms: u64) -> Record {
    ws(&padre_buy(&kp(9), 0x0001), slot, 1, at_ms)
}

#[test]
fn a_padre_buy_sighted_on_the_decoded_feed_is_decided_on_the_backbone_copy() {
    let lead = kp(2);
    let tx = padre_buy(&lead, 0x5151);
    let recs = vec![
        Record::new(kind::PREPROC, 1, MS, 101, PreprocFrame::encode(101, &sig_of(&tx), &wire(&tx))),
        Record::new(kind::WS_TEXT, 10, 10 * MS, 101, ws_notification(&tx, 101, 7, &[]).into_bytes()),
    ];
    let (c, lines) = run("preproc_then_ws", &lead, recs);
    // what the outcome rule promises: one decision, on the backbone's copy
    assert_eq!(c.triggers_first_ws, 1, "the held Padre sighting was never decided; rows: {:?}", evs(&lines));
    assert_eq!(c.sightings_decided_later, 1, "rows: {:?}", evs(&lines));
    assert_eq!(c.duplicates, 0, "the backbone copy of the SAME signature was swallowed by the Padre nonce ring");
    assert_eq!(evs(&lines), vec![pair("sighting", "Preproc"), pair("trigger", "Ws")]);
    assert_eq!((lines[1]["first_seen"].as_str(), lines[1]["feed_lead_ns"].as_i64()), (Some("Preproc"), Some(9_000_000)), "the deciding row carries the sighting's lead");
}

#[test]
fn a_padre_buy_decided_on_a_preconf_success_is_confirmed_by_the_backbone() {
    let lead = kp(2);
    let tx = padre_buy(&lead, 0x6161);
    let recs = vec![
        Record::new(kind::PRECONF, 1, MS, 101, PreconfFrame::encode(101, 4, 1, &wire(&tx))),
        Record::new(kind::WS_TEXT, 10, 10 * MS, 101, ws_notification(&tx, 101, 7, &[]).into_bytes()),
        // 101 + CONFIRM_SLOTS (16) + 2: the unconfirmed queue is swept on this boundary
        boundary(101 + CONFIRM_SLOTS + 2, 9_000),
    ];
    let (c, lines) = run("preconf_then_ws", &lead, recs);
    assert_eq!(c.triggers_first_preconf, 1, "rows: {:?}", evs(&lines));
    // the backbone DID show it: it must not be counted as a trigger that never landed (it feeds
    // the mute's rate and the `triggers_unconfirmed` figure the go/no-go reads)
    assert_eq!(c.triggers_unconfirmed, 0, "a landed Padre trigger was reported unconfirmed; rows: {:?}", evs(&lines));
    // the same transaction on the second feed is the per-signature rule's, as for every other
    // terminal: a `duplicate_feed` row and the pre-confirmation's lead over the backbone, measured
    assert_eq!(evs(&lines), vec![pair("trigger", "Preconf"), pair("duplicate_feed", "Ws")]);
    assert_eq!((c.dup_trigger_feed, c.duplicates), (1, 0));
    assert_eq!(c.feed_lead.get("preconf>ws").map(|l| l.n), Some(1), "the pre-confirmation's lead is measured on Padre triggers too");
}

/// Padre multicasts 2–3 copies of one intent: different signatures, one `(fee payer, nonce)`.
/// On the trigger feed they are ONE sighting; whichever copy the backbone shows decides it, once;
/// the copies that never land are not false sightings, and nothing counts toward the mute.
#[test]
fn padre_multicast_copies_are_one_sighting_and_one_decision() {
    let lead = kp(2);
    let (a, b, c_) = (padre_copy(&lead, 0x7171, 0), padre_copy(&lead, 0x7171, 1), padre_copy(&lead, 0x7171, 2));
    assert!(sig_of(&a) != sig_of(&b) && sig_of(&b) != sig_of(&c_), "three transactions of one intent");
    let recs = vec![
        preproc(&a, 101, 1),
        preproc(&b, 101, 2),
        preproc(&c_, 101, 3),
        // the copy that landed is the SECOND one sighted
        ws(&b, 101, 7, 10),
        // a straggler of the same intent, after the decision
        preproc(&a, 102, 400),
        boundary(101 + CONFIRM_SLOTS + 2, 9_000),
    ];
    let (c, lines) = run("multicast", &lead, recs);
    assert_eq!(
        evs(&lines),
        vec![pair("sighting", "Preproc"), pair("duplicate", "Preproc"), pair("duplicate", "Preproc"), pair("trigger", "Ws"), pair("duplicate", "Preproc")],
        "one sighting, its multicast copies, one decision on the copy that landed"
    );
    assert_eq!(lines.iter().filter(|l| l["ev"] == "trigger").count(), 1, "one intent per nonce");
    assert_eq!((lines[3]["first_seen"].as_str(), lines[3]["feed_lead_ns"].as_i64()), (Some("Preproc"), Some(9_000_000)), "timed against the intent's FIRST copy");
    assert_eq!(lines[3]["sig"].as_str(), Some(bs58::encode(sig_of(&b)).into_string().as_str()), "decided on the transaction that landed");
    assert!(lines[1..3].iter().chain(lines[4..].iter()).all(|l| l["dedup_nonce"] == 0x7171 && l["terminal"] == "padre"));
    assert_eq!((c.sightings_held, c.sightings_decided_later, c.triggers_first_ws, c.duplicates), (1, 1, 1, 3));
    assert_eq!((c.sightings_unconfirmed, c.triggers_unconfirmed, c.leads_suspended, c.triggers_pending_confirm), (0, 0, 0, 0), "the copies that did not land are not failures of the lead");
    assert_eq!(c.triggers_by_terminal.get("padre"), Some(&2), "the sighting and the deciding copy; a multicast copy is a duplicate, as before the review");
    assert!(c.feed_lead.is_empty(), "two transactions of one intent are not one transaction on two feeds: {:?}", c.feed_lead.keys());
}

/// With the switch on, the first copy decides at once.  The intent is confirmed by WHICHEVER of
/// its copies the backbone shows — the lead is free for its next trigger and is not held back.
#[test]
fn a_padre_intent_acted_on_without_an_outcome_is_confirmed_by_whichever_copy_lands() {
    let lead = kp(2);
    let (a, b) = (padre_copy(&lead, 0x8181, 0), padre_copy(&lead, 0x8181, 1));
    let d = padre_buy(&lead, 0x8282);
    let (mut p, dir) = pipeline("blind", &lead);
    p.set_outcome_rule(true, 100);
    let recs = vec![
        // decided on the first copy, with no outcome
        preproc(&a, 101, 1),
        preproc(&b, 101, 2),
        // the backbone shows the OTHER copy: the intent landed
        ws(&b, 101, 7, 10),
        // the lead's next intent: not held for `lead_pending`
        preproc(&d, 102, 20),
        ws(&d, 102, 3, 30),
        boundary(102 + CONFIRM_SLOTS + 2, 9_000),
    ];
    let (c, lines) = run_on(&mut p, recs);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        evs(&lines),
        vec![pair("trigger", "Preproc"), pair("duplicate", "Preproc"), pair("duplicate", "Ws"), pair("trigger", "Preproc"), pair("duplicate_feed", "Ws")],
        "{:?}",
        lines.iter().map(|l| l["note"].clone()).collect::<Vec<_>>()
    );
    assert_eq!((c.acted_without_outcome, c.triggers_first_preproc), (2, 2));
    assert_eq!((c.triggers_unconfirmed, c.leads_suspended, c.sightings_held), (0, 0, 0), "a landed intent was reported as one that never landed");
    assert_eq!(c.triggers_pending_confirm, 0);
}

/// The first copy with an outcome may be a pre-confirmation SUCCESS of another transaction of
/// the intent than the one first sighted: it decides, it — not the sighted one — then waits for
/// the backbone, and the sighting's lead is counted in its cell once the backbone confirms.
#[test]
fn a_padre_sighting_is_decided_by_a_success_of_another_of_its_transactions() {
    let lead = kp(2);
    let (a, b) = (padre_copy(&lead, 0x9191, 0), padre_copy(&lead, 0x9191, 1));
    let recs = vec![
        preproc(&a, 101, 1),
        Record::new(kind::PRECONF, 5, 5 * MS, 101, PreconfFrame::encode(101, 4, 1, &wire(&b))),
        ws(&b, 101, 4, 12),
        boundary(101 + CONFIRM_SLOTS + 2, 9_000),
    ];
    let (c, lines) = run("sibling_success", &lead, recs);
    assert_eq!(evs(&lines), vec![pair("sighting", "Preproc"), pair("trigger", "Preconf"), pair("duplicate_feed", "Ws")]);
    assert_eq!((lines[1]["first_seen"].as_str(), lines[1]["feed_lead_ns"].as_i64()), (Some("Preproc"), Some(4_000_000)));
    assert_eq!((c.sightings_held, c.sightings_decided_later, c.triggers_first_preconf), (1, 1, 1));
    assert_eq!((c.sightings_unconfirmed, c.triggers_unconfirmed, c.triggers_pending_confirm, c.leads_suspended), (0, 0, 0, 0));
    let l = c.sighting_lead_ms_by_cell.get("shred/W").expect("the sighting's lead, in its cell");
    assert_eq!((l.n, l.hist.get("le_0005ms")), (1, Some(&1)), "4 ms to the first copy with an outcome: {l:?}");
    assert_eq!(c.feed_lead.get("preconf>ws").map(|x| x.n), Some(1), "the deciding transaction on its second feed");
    assert!(c.sightings_false_by_cell.is_empty());
}

/// Per source, on a Padre intent: a BAM frame of one transaction is held (its cell is off), a
/// shred copy of ANOTHER transaction of the intent is acted on (its cell is on), and the backbone
/// then shows the first one — the intent landed, and the acted copy is confirmed.
#[test]
fn a_padre_intent_held_in_one_cell_is_acted_on_in_another_and_confirmed_by_either_transaction() {
    use hft_bot::config::{ActWithoutOutcome, LaneSwitch, OutcomeCells};
    let lead = kp(2);
    let (a, b) = (padre_copy(&lead, 0xa1a1, 0), padre_copy(&lead, 0xa1a1, 1));
    let (mut p, dir) = pipeline("sibling_cells", &lead);
    p.set_outcome_rule(ActWithoutOutcome::Cells(OutcomeCells { bam_preconf: LaneSwitch::default(), shreds: LaneSwitch { c: false, w: true } }), 100);
    let recs = vec![
        Record::new(kind::PRECONF, 1, MS, 101, PreconfFrame::encode(101, 0, 2, &wire(&a))),
        preproc(&b, 101, 3),
        ws(&a, 101, 4, 12),
        boundary(101 + CONFIRM_SLOTS + 2, 9_000),
    ];
    let (c, lines) = run_on(&mut p, recs);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(evs(&lines), vec![pair("sighting", "Preconf"), pair("trigger", "Preproc"), pair("duplicate", "Ws")]);
    assert_eq!(c.acted_without_outcome_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("shred/W", 1)]);
    assert_eq!(c.sightings_first_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("bam/W", 1)], "the intent's first copy");
    assert_eq!(c.sighting_lead_ms_by_cell.get("bam/W").map(|l| l.n), Some(1), "11 ms from the BAM frame to the backbone");
    assert_eq!((c.triggers_unconfirmed, c.sightings_unconfirmed, c.triggers_pending_confirm, c.leads_suspended), (0, 0, 0, 0));
    assert!(c.triggers_unconfirmed_by_cell.is_empty() && c.sightings_false_by_cell.is_empty());
}
