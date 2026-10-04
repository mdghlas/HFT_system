//! The outcome rule per source and per lane (review 2026-10-03, surface A question 8; design
//! `docs/review_2026-10-03/A_streams/design_act_without_outcome.md`).
//!
//! `streams.act_without_outcome` was one bool for four different cells: a BAM pre-confirmation
//! (status "unknown") or a shred copy (raw or Helius-decoded), of a listed creator's launch (lane
//! C: a false one costs a failed transaction's fee) or of a listed wallet's buy (lane W: a false
//! one buys a position with no lead behind it).  It is now a bool or the four cells by name, and
//! each cell has its own counters — what the shadow run measures before the user decides any cell.
//! A config that sends still refuses every cell that is on (`config_tests.rs`).

mod common;

use common::*;
use hft_bot::config::{ActWithoutOutcome, LaneSwitch, OutcomeCells};
use hft_bot::detector::tier2::CREATE_V2_DISC;
use hft_bot::frame::{kind, Control, Record, Source};
use hft_bot::ingest::{Counters, Pipeline, CONFIRM_SLOTS};
use hft_bot::list::ListHandle;
use hft_bot::streams::wsframe::{PreconfFrame, PreprocFrame, ShredFrame};
use hft_bot::types::StreamId;
use hft_bot::wire::{self, BUY_EXACT_SOL_IN_DISC, PUMP, SELL_DISC, TOKEN22};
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

/// Lane W: a direct pump `buy_exact_sol_in` of `lamports` by `user`.
fn buy(user: &Keypair, lamports: u64) -> VersionedTransaction {
    let accts = accounts(16, &[(2, mint()), (3, wire::bonding_curve(&mint())), (5, dummy(783)), (6, user.pubkey()), (11, PUMP)]);
    let mut data = BUY_EXACT_SOL_IN_DISC.to_vec();
    data.extend_from_slice(&lamports.to_le_bytes());
    data.extend_from_slice(&0u64.to_le_bytes());
    legacy(user, &[], &[ix(PUMP, &accts, &[user.pubkey()], data)])
}

/// A direct pump `sell` of `tokens` by `user` (a listed sell opens nothing).
fn sell(user: &Keypair, tokens: u64) -> VersionedTransaction {
    let accts = accounts(14, &[(2, mint()), (3, wire::bonding_curve(&mint())), (5, dummy(783)), (6, user.pubkey()), (10, PUMP)]);
    let mut data = SELL_DISC.to_vec();
    data.extend_from_slice(&tokens.to_le_bytes());
    data.extend_from_slice(&0u64.to_le_bytes());
    legacy(user, &[], &[ix(PUMP, &accts, &[user.pubkey()], data)])
}

/// Lane C: a `create_v2` of a new coin by a listed creator (`detector_guards.rs`).
fn launch(creator: &Keypair, new_mint: &Keypair) -> VersionedTransaction {
    let mut d = CREATE_V2_DISC.to_vec();
    for s in ["Christian Bale", "BALE", "https://ipfs.io/x"] {
        d.extend_from_slice(&(s.len() as u32).to_le_bytes());
        d.extend_from_slice(s.as_bytes());
    }
    d.extend_from_slice(creator.pubkey().as_ref());
    d.push(0);
    d.push(0);
    let accts = accounts(16, &[(0, new_mint.pubkey()), (2, wire::bonding_curve(&new_mint.pubkey())), (5, creator.pubkey()), (7, TOKEN22), (15, PUMP)]);
    legacy(creator, &[new_mint], &[ix(PUMP, &accts, &[new_mint.pubkey(), creator.pubkey()], d)])
}

fn sig_of(tx: &VersionedTransaction) -> [u8; 64] {
    tx.signatures[0].as_ref().try_into().expect("64 bytes")
}

/// The Helius-decoded shred feed.
fn preproc(tx: &VersionedTransaction, slot: u64, at_ms: u64) -> Record {
    Record::new(kind::PREPROC, at_ms, at_ms * MS, slot, PreprocFrame::encode(slot, &sig_of(tx), &wire(tx)))
}

/// The raw shred feed.
fn shred(tx: &VersionedTransaction, slot: u64, at_ms: u64) -> Record {
    Record::new(kind::SHRED_TX, at_ms, at_ms * MS, slot, ShredFrame::encode(slot, Some(3), 0, &wire(tx)))
}

/// A BAM pre-confirmation: status 2, "unknown".
fn bam(tx: &VersionedTransaction, slot: u64, at_ms: u64) -> Record {
    Record::new(kind::PRECONF, at_ms, at_ms * MS, slot, PreconfFrame::encode(slot, 0, 2, &wire(tx)))
}

/// The backbone.
fn ws(tx: &VersionedTransaction, slot: u64, at_ms: u64) -> Record {
    Record::new(kind::WS_TEXT, at_ms, at_ms * MS, slot, ws_notification(tx, slot, 7, &[]).into_bytes())
}

/// A backbone frame of an unlisted wallet: it moves the slot boundary and writes no row.
fn boundary(slot: u64, at_ms: u64) -> Record {
    ws(&buy(&kp(99), 5_000_000_000 + slot), slot, at_ms)
}

fn cells(bam_c: bool, bam_w: bool, shred_c: bool, shred_w: bool) -> ActWithoutOutcome {
    ActWithoutOutcome::Cells(OutcomeCells { bam_preconf: LaneSwitch { c: bam_c, w: bam_w }, shreds: LaneSwitch { c: shred_c, w: shred_w } })
}

fn pipeline(name: &str, wallets: &[&Keypair], creators: &[&Keypair], rule: ActWithoutOutcome) -> (Pipeline, std::path::PathBuf) {
    let mut rows: Vec<(Pubkey, &str, &str)> = wallets.iter().map(|k| (k.pubkey(), "wallet", "hot")).collect();
    rows.extend(creators.iter().map(|k| (k.pubkey(), "creator", "good")));
    let dir = std::env::temp_dir().join(format!("hft_outcome_cells_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Pipeline::new(&dir, "t", ListHandle::new(list(&rows))).expect("pipeline");
    p.set_outcome_rule(rule, 100);
    (p, dir)
}

fn run(p: &mut Pipeline, recs: Vec<Record>) -> (Counters, Vec<serde_json::Value>) {
    let never = std::sync::atomic::AtomicBool::new(false);
    let c = p.run(&mut VecSource(recs.into()), &never).clone();
    let lines = hft_bot::ingest::read_trigger_log(&p.log_path).expect("log");
    (c, lines)
}

fn evs(lines: &[serde_json::Value]) -> Vec<(String, String)> {
    lines.iter().map(|l| (l["ev"].as_str().unwrap_or("").to_string(), l["stream"].as_str().unwrap_or("").to_string())).collect()
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

fn cell(map: &std::collections::BTreeMap<String, u64>, key: &str) -> u64 {
    *map.get(key).unwrap_or(&0)
}

/// Four copies with no outcome, one per cell — a BAM frame and a shred copy, of a launch and of a
/// wallet's buy — each followed by its backbone copy.  With ONE cell on, exactly that cell's copy
/// decides on the spot; the other three are held and decided on the backbone, as with the switch
/// off.  The raw and the decoded shred feeds are one cell.
#[test]
fn each_cell_decides_its_own_copies_and_holds_the_others() {
    // (the rule, the cell's counter key, which of the four no-outcome copies decides)
    let cases: [(ActWithoutOutcome, &str, usize); 4] =
        [(cells(true, false, false, false), "bam/C", 0), (cells(false, true, false, false), "bam/W", 1), (cells(false, false, true, false), "shred/C", 2), (cells(false, false, false, true), "shred/W", 3)];
    for (rule, key, acts) in cases {
        // four leads, so no per-lead limit couples the cells
        let (c1, c2, w1, w2) = (kp(11), kp(12), kp(13), kp(14));
        let (l1, l2) = (launch(&c1, &kp(21)), launch(&c2, &kp(22)));
        let (b1, b2) = (buy(&w1, 1_000_000_000), buy(&w2, 1_100_000_000));
        let (mut p, dir) = pipeline(&format!("one_{acts}"), &[&w1, &w2], &[&c1, &c2], rule);
        let recs = vec![
            bam(&l1, 100, 1),      // bam/C
            bam(&b1, 100, 2),      // bam/W
            preproc(&l2, 100, 3),  // shred/C (decoded)
            shred(&b2, 100, 4),    // shred/W (raw)
            ws(&l1, 100, 10),
            ws(&b1, 100, 11),
            ws(&l2, 100, 12),
            ws(&b2, 100, 13),
            boundary(100 + CONFIRM_SLOTS + 2, 9_000),
        ];
        let (c, lines) = run(&mut p, recs);
        let _ = std::fs::remove_dir_all(&dir);
        let streams = ["Preconf", "Preconf", "Preproc", "Shred"];
        let mut want = Vec::new();
        for (i, s) in streams.iter().enumerate() {
            want.push(pair(if i == acts { "trigger" } else { "sighting" }, s));
        }
        for i in 0..4 {
            want.push(pair(if i == acts { "duplicate_feed" } else { "trigger" }, "Ws"));
        }
        assert_eq!(evs(&lines), want, "{key}");
        assert_eq!(c.acted_without_outcome, 1, "{key}");
        assert_eq!(c.acted_without_outcome_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![(key, 1)], "only the cell that is on acts");
        assert_eq!((c.sightings_held, c.sightings_decided_later), (3, 3), "{key}: the other three are held, then decided on the backbone");
        assert_eq!(c.sightings_held_by_reason.get("observe"), Some(&3), "{key}");
        // every cell saw one first copy, whether it acted or held
        for k in ["bam/C", "bam/W", "shred/C", "shred/W"] {
            assert_eq!(cell(&c.sightings_first_by_cell, k), 1, "{key}: first copies in {k}");
            assert_eq!(c.sighting_lead_ms_by_cell.get(k).map(|l| l.n), Some(1), "{key}: the lead over the backbone in {k}");
        }
        assert!(c.sightings_false_by_cell.is_empty() && c.triggers_unconfirmed_by_cell.is_empty() && c.sightings_unjudged_by_cell.is_empty(), "{key}: all four landed");
        assert_eq!((c.triggers_unconfirmed, c.sightings_unconfirmed, c.triggers_pending_confirm), (0, 0, 0), "{key}");
    }
    // the old bool still means every cell (true) or none (false)
    for (all, acted) in [(true, 4u64), (false, 0)] {
        let (c1, c2, w1, w2) = (kp(11), kp(12), kp(13), kp(14));
        let (l1, l2) = (launch(&c1, &kp(21)), launch(&c2, &kp(22)));
        let (b1, b2) = (buy(&w1, 1_000_000_000), buy(&w2, 1_100_000_000));
        let (mut p, dir) = pipeline(&format!("all_{all}"), &[&w1, &w2], &[&c1, &c2], ActWithoutOutcome::All(all));
        let (c, _) = run(&mut p, vec![bam(&l1, 100, 1), bam(&b1, 100, 2), preproc(&l2, 100, 3), shred(&b2, 100, 4), ws(&l1, 100, 10), ws(&b1, 100, 11), ws(&l2, 100, 12), ws(&b2, 100, 13)]);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(c.acted_without_outcome, acted, "act_without_outcome = {all}");
        assert_eq!(c.acted_without_outcome_by_cell.values().sum::<u64>(), acted);
        assert_eq!(c.sightings_first_by_cell.values().sum::<u64>(), 4);
    }
}

/// "Per source" is per COPY: a copy in a cell that is on decides even when an earlier copy of
/// the same transaction, from a cell that is off, was only held — and the per-lead limits of the
/// bool switch still apply to it.
#[test]
fn a_copy_in_a_cell_that_is_on_decides_a_sighting_another_cell_only_held() {
    let (w1, w2) = (kp(13), kp(14));
    let (a, b, d) = (buy(&w1, 1_000_000_000), buy(&w1, 1_000_000_001), buy(&w2, 2_000_000_000));
    // shreds may act on a wallet's buy; BAM frames may not
    let (mut p, dir) = pipeline("later_copy", &[&w1, &w2], &[], cells(false, false, false, true));
    let recs = vec![
        // A: the BAM frame first (held: its cell is off), then the shred copy (its cell is on)
        bam(&a, 100, 1),
        preproc(&a, 100, 3),
        // B, the same lead, while A is unconfirmed: the BAM frame is held, and the shred copy is
        // held too — one unconfirmed trigger per lead
        bam(&b, 100, 4),
        preproc(&b, 100, 5),
        ws(&a, 100, 10),
        ws(&b, 100, 11),
        // D, another lead: the shred copy first decides; its later BAM frame is one more copy
        preproc(&d, 101, 20),
        bam(&d, 101, 21),
        ws(&d, 101, 30),
        boundary(101 + CONFIRM_SLOTS + 2, 9_000),
    ];
    let (c, lines) = run(&mut p, recs);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        evs(&lines),
        vec![
            pair("sighting", "Preconf"),       // A on the BAM frame
            pair("trigger", "Preproc"),        // A decided on its shred copy
            pair("sighting", "Preconf"),       // B on the BAM frame
            pair("duplicate_feed", "Preproc"), // B's shred copy: the lead has an unconfirmed trigger
            pair("duplicate_feed", "Ws"),      // A confirmed
            pair("trigger", "Ws"),             // B decided on the backbone
            pair("trigger", "Preproc"),        // D
            pair("duplicate_feed", "Preconf"),
            pair("duplicate_feed", "Ws"),
        ]
    );
    assert_eq!((lines[1]["first_seen"].as_str(), lines[1]["feed_lead_ns"].as_i64()), (Some("Preconf"), Some(2_000_000)));
    assert_eq!(c.acted_without_outcome, 2, "A and D");
    assert_eq!(cell(&c.acted_without_outcome_by_cell, "shred/W"), 2);
    assert_eq!(cell(&c.acted_without_outcome_by_cell, "bam/W"), 0);
    // the FIRST copy's cell is where the sighting is counted: A and B were BAM first, D shred first
    assert_eq!((cell(&c.sightings_first_by_cell, "bam/W"), cell(&c.sightings_first_by_cell, "shred/W")), (2, 1));
    assert_eq!((c.sightings_held, c.sightings_decided_later), (2, 1), "A and B were held; B was decided with its outcome known");
    assert_eq!((c.triggers_unconfirmed, c.triggers_pending_confirm), (0, 0));
}

/// The counters per cell on a scripted sequence: a first sighting that is confirmed (its lead
/// over the first copy with an outcome), a false sighting, and one whose window a backbone gap
/// overlapped — not judged, and never counted as false.
#[test]
fn the_counters_per_cell_on_a_scripted_sequence() {
    let (w1, w2, w3, cr) = (kp(13), kp(14), kp(15), kp(11));
    let a = buy(&w1, 1_000_000_000);
    let b = buy(&w1, 1_000_000_001);
    let l = launch(&cr, &kp(21));
    let d = buy(&w2, 2_000_000_000);
    let e = sell(&w1, 5_000_000);
    let f = buy(&w3, 3_000_000_000);
    let gap = |at_ms: u64| Record::control(at_ms, at_ms * MS, &Control::Gap { feeds: vec![StreamId::Ws], through_slot: None });
    let late = 100 + CONFIRM_SLOTS + 2;
    let recs = |with_gap: bool| {
        let mut r = vec![
            // A: sighted on the decoded feed, shown by the backbone 9 ms later
            preproc(&a, 100, 1),
            ws(&a, 100, 10),
            // B: a BAM frame the backbone never shows
            bam(&b, 100, 20),
            // L: a launch on the raw shred feed, then a pre-confirmation SUCCESS 4 ms later (the
            // first copy with an outcome), then the backbone
            shred(&l, 100, 30),
            Record::new(kind::PRECONF, 34, 34 * MS, 100, PreconfFrame::encode(100, 2, 1, &wire(&l))),
            ws(&l, 100, 45),
            // E: a listed SELL sighted and confirmed — a sell opens nothing: not a cell's figure
            preproc(&e, 100, 50),
            ws(&e, 100, 60),
            // D: sighted, never shown
            preproc(&d, 100, 70),
        ];
        if with_gap {
            // … and the backbone had a hole while D and B were waiting
            r.push(gap(80));
        }
        // F: sighted AFTER the hole, never shown
        r.push(preproc(&f, 101, 90));
        r.push(boundary(late + 1, 9_000));
        r
    };
    // every cell off (the default): nothing is acted on, everything is measured
    let (mut p, dir) = pipeline("counters", &[&w1, &w2, &w3], &[&cr], ActWithoutOutcome::All(false));
    let (c, lines) = run(&mut p, recs(false));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(c.acted_without_outcome, 0);
    assert!(c.acted_without_outcome_by_cell.is_empty() && c.triggers_unconfirmed_by_cell.is_empty());
    // first copies: A, D and F on the shred tier (lane W), B on a BAM frame, L on the shred tier (lane C)
    assert_eq!(c.sightings_first_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("bam/W", 1), ("shred/C", 1), ("shred/W", 3)]);
    // the lead: first sighting → first copy with an outcome, on the confirmed ones
    let lw = c.sighting_lead_ms_by_cell.get("shred/W").expect("shred/W leads");
    assert_eq!((lw.n, lw.hist.get("le_0010ms")), (1, Some(&1)), "A: 9 ms; D and F never confirmed: {lw:?}");
    assert!((lw.sum_ms - 9.0).abs() < 1e-9);
    let lc = c.sighting_lead_ms_by_cell.get("shred/C").expect("shred/C leads");
    assert_eq!((lc.n, lc.hist.get("le_0005ms")), (1, Some(&1)), "L: 4 ms to the pre-confirmation success, not 15 to the backbone: {lc:?}");
    assert!(!c.sighting_lead_ms_by_cell.contains_key("bam/W"), "B was never confirmed");
    // false: never shown by the backbone within the window
    assert_eq!(c.sightings_false_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("bam/W", 1), ("shred/W", 2)]);
    assert!(c.sightings_unjudged_by_cell.is_empty());
    // the old totals stand, the sell included
    assert_eq!((c.sightings_held, c.sightings_decided_later, c.sightings_unconfirmed), (6, 3, 3));
    assert_eq!(lines.iter().filter(|l| l["ev"] == "unconfirmed").count(), 3);

    // the same sequence with a backbone gap while B and D waited: they are NOT judged; F, sighted
    // after the gap, still is
    let (mut p, dir) = pipeline("counters_gap", &[&w1, &w2, &w3], &[&cr], ActWithoutOutcome::All(false));
    let (c, _) = run(&mut p, recs(true));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(c.gaps, 1);
    assert_eq!(c.sightings_unjudged_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("bam/W", 1), ("shred/W", 1)]);
    assert_eq!(c.sightings_false_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("shred/W", 1)], "only F");
    assert_eq!(c.sightings_unconfirmed, 3, "the old total counts all three");

    // with the wallet cells on, the false ones were ACTED on: counted per cell, and the one whose
    // window the gap overlapped is not judged there either
    let (mut p, dir) = pipeline("counters_act", &[&w1, &w2, &w3], &[&cr], cells(false, true, false, true));
    let (c, _) = run(&mut p, recs(true));
    let _ = std::fs::remove_dir_all(&dir);
    // A (confirmed), then B: a BAM frame of w1 after A was confirmed; D and F
    assert_eq!(c.acted_without_outcome_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("bam/W", 1), ("shred/W", 3)]);
    assert_eq!(c.triggers_unconfirmed_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("shred/W", 1)], "F; B and D waited through the gap");
    assert_eq!(c.sightings_unjudged_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("bam/W", 1), ("shred/W", 1)]);
    assert_eq!(c.sightings_false_by_cell.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![("shred/W", 1)]);
    assert_eq!(c.triggers_unconfirmed, 3, "the old total: B, D and F were decided and never shown");
    assert_eq!(cell(&c.sightings_first_by_cell, "shred/C"), 1, "the launch's cell is off: held and measured");
    assert_eq!(c.sighting_lead_ms_by_cell.get("shred/W").map(|l| l.n), Some(1), "A's lead is measured whether it was acted on or held");
}
