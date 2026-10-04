//! The shred tier in the pipeline (2026-10-03, DECISIONS 91): a transaction read from a shred
//! carries no outcome, so its copy is a `sighting` — logged and timed — and the decision is made
//! on the first copy whose outcome is known; `streams.act_without_outcome` lets the shred copy
//! decide, one unconfirmed trigger per lead, and holds a lead back after a false one.  Also: a
//! trigger feed's gap never voids a window, and only the backbone moves the slot boundary.

mod common;

use common::*;
use hft_bot::frame::{kind, Control, Record, Source};
use hft_bot::ingest::{Pipeline, CONFIRM_SLOTS};
use hft_bot::list::ListHandle;
use hft_bot::streams::wsframe::{PreconfFrame, PreprocFrame, ShredFrame};
use hft_bot::types::StreamId;
use hft_bot::wire::{self, BUY_EXACT_SOL_IN_DISC, PUMP};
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

fn mint() -> Pubkey {
    "hb7QGttC8sXSQVAymn7aRdtbN3kdDwbQyihtHiipump".parse().expect("mint")
}

/// A direct pump `buy_exact_sol_in` of `lamports` by `user` (a different amount = a different
/// transaction and signature).
fn buy(user: &Keypair, lamports: u64) -> VersionedTransaction {
    let accts = accounts(16, &[(2, mint()), (3, wire::bonding_curve(&mint())), (5, dummy(783)), (6, user.pubkey()), (11, PUMP)]);
    let mut data = BUY_EXACT_SOL_IN_DISC.to_vec();
    data.extend_from_slice(&lamports.to_le_bytes());
    data.extend_from_slice(&0u64.to_le_bytes());
    legacy(user, &[], &[ix(PUMP, &accts, &[user.pubkey()], data)])
}

fn sig_of(tx: &VersionedTransaction) -> [u8; 64] {
    tx.signatures[0].as_ref().try_into().expect("64 bytes")
}

const MS: u64 = 1_000_000;

fn preproc(tx: &VersionedTransaction, slot: u64, at_ms: u64) -> Record {
    Record::new(kind::PREPROC, at_ms, at_ms * MS, slot, PreprocFrame::encode(slot, &sig_of(tx), &wire(tx)))
}

fn shred(tx: &VersionedTransaction, slot: u64, txi: Option<u32>, at_ms: u64) -> Record {
    Record::new(kind::SHRED_TX, at_ms, at_ms * MS, slot, ShredFrame::encode(slot, txi, 0, &wire(tx)))
}

fn ws(tx: &VersionedTransaction, slot: u64, txi: u64, at_ms: u64) -> Record {
    Record::new(kind::WS_TEXT, at_ms, at_ms * MS, slot, ws_notification(tx, slot, txi, &[]).into_bytes())
}

fn pipeline(name: &str, leads: &[&Keypair]) -> (Pipeline, std::path::PathBuf) {
    let rows: Vec<(Pubkey, &str, &str)> = leads.iter().map(|k| (k.pubkey(), "wallet", "hot")).collect();
    let dir = std::env::temp_dir().join(format!("hft_shred_tier_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    (Pipeline::new(&dir, "t", ListHandle::new(list(&rows))).expect("pipeline"), dir)
}

fn run(p: &mut Pipeline, recs: Vec<Record>) -> (hft_bot::ingest::Counters, Vec<serde_json::Value>) {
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

#[test]
fn a_shred_copy_is_a_sighting_and_the_first_copy_with_an_outcome_decides() {
    // the default (`act_without_outcome = false`): the decoded-shred copy arrives at 1 ms, the
    // raw-shred copy at 2 ms, the backbone's copy at 10 ms.  One decision, on the backbone's
    // copy — as before the tier existed — and its row says who had shown it first and how long
    // before.
    let lead = kp(5);
    let tx = buy(&lead, 1_000_000_000);
    let (mut p, dir) = pipeline("observe", &[&lead]);
    let (c, lines) = run(&mut p, vec![preproc(&tx, 101, 1), shred(&tx, 101, Some(7), 2), ws(&tx, 101, 7, 10)]);
    assert_eq!(evs(&lines), vec![pair("sighting", "Preproc"), pair("duplicate_feed", "Shred"), pair("trigger", "Ws")]);
    assert!(lines[0]["note"].as_str().is_some_and(|n| n.contains("observe")), "{:?}", lines[0]["note"]);
    assert_eq!((lines[0]["size_lamports"].as_u64(), lines[0]["side"].as_str()), (Some(1_000_000_000), Some("Buy")), "the sighting is fully decoded");
    assert_eq!((lines[1]["first_seen"].as_str(), lines[1]["feed_lead_ns"].as_i64()), (Some("Preproc"), Some(1_000_000)));
    assert_eq!((lines[2]["first_seen"].as_str(), lines[2]["feed_lead_ns"].as_i64()), (Some("Preproc"), Some(9_000_000)), "the deciding row carries the sighting's lead");
    assert_eq!(lines[2]["txi"], 7, "decided with the backbone's block index");
    assert_eq!(lines[0]["sig"], lines[2]["sig"]);
    assert_eq!((c.frames_preproc, c.frames_shred, c.frames_ws), (1, 1, 1));
    assert_eq!((c.sightings_held, c.sightings_first_preproc, c.sightings_first_shred, c.sightings_decided_later), (1, 1, 0, 1));
    assert_eq!(c.sightings_held_by_reason.get("observe"), Some(&1));
    assert_eq!((c.triggers_first_ws, c.triggers_first_preproc, c.triggers_first_shred, c.acted_without_outcome), (1, 0, 0, 0), "nothing was decided on a shred copy");
    assert_eq!(c.dup_trigger_feed, 1, "the second shred copy");
    assert_eq!(c.feed_lead.get("preproc>ws").map(|l| l.n), Some(1));
    assert_eq!(c.feed_lead.get("preproc>shred").map(|l| l.n), Some(1));
    assert_eq!((c.triggers_unconfirmed, c.sightings_unconfirmed, c.triggers_pending_confirm), (0, 0, 0), "the backbone confirmed it");

    // a later copy of a DECIDED signature is a duplicate whatever its feed
    let (mut p2, dir2) = pipeline("observe_dup", &[&lead]);
    let (c2, lines2) = run(&mut p2, vec![ws(&tx, 101, 7, 1), preproc(&tx, 101, 3), shred(&tx, 101, None, 4)]);
    assert_eq!(evs(&lines2), vec![pair("trigger", "Ws"), pair("duplicate_feed", "Preproc"), pair("duplicate_feed", "Shred")]);
    assert_eq!((c2.sightings_held, c2.triggers_first_ws, c2.dup_trigger_feed), (0, 1, 2));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

#[test]
fn a_pre_confirmation_success_decides_a_held_sighting_and_a_failed_one_does_not() {
    // a pre-confirmation carries the leader's own verdict: status 1 decides (as always), status 0
    // and 2 are dropped (as always) and leave the sighting waiting for the backbone
    let lead = kp(5);
    let (a, b) = (buy(&lead, 1_000_000_000), buy(&lead, 2_000_000_000));
    let (mut p, dir) = pipeline("preconf", &[&lead]);
    let recs = vec![
        preproc(&a, 101, 1),
        Record::new(kind::PRECONF, 2, 2 * MS, 101, PreconfFrame::encode(101, 4, 1, &wire(&a))),
        ws(&a, 101, 4, 9),
        preproc(&b, 101, 20),
        Record::new(kind::PRECONF, 21, 21 * MS, 101, PreconfFrame::encode(101, 5, 0, &wire(&b))),
        Record::new(kind::PRECONF, 22, 22 * MS, 101, PreconfFrame::encode(101, 5, 2, &wire(&b))),
    ];
    let (c, lines) = run(&mut p, recs);
    // the failed frame is dropped; the BAM frame (status 2) is one more copy without an outcome
    assert_eq!(evs(&lines), vec![pair("sighting", "Preproc"), pair("trigger", "Preconf"), pair("duplicate_feed", "Ws"), pair("sighting", "Preproc"), pair("duplicate_feed", "Preconf")]);
    assert_eq!((c.triggers_first_preconf, c.sightings_decided_later, c.preconf_status_unexpected), (1, 1, 1));
    assert_eq!(c.triggers_pending_confirm, 1, "the second buy was never shown with an outcome: still waiting, never decided");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_sighting_the_backbone_never_shows_is_counted_and_was_never_decided() {
    // 2026-10-03, measured: one listed wallet sent 3,209 buys in 110 s that never appeared on the
    // backbone.  With the default rule not one of them is a trigger.
    let (spammer, other) = (kp(5), kp(6));
    let (mut p, dir) = pipeline("false", &[&spammer, &other]);
    let mut recs = Vec::new();
    for i in 0..5u64 {
        recs.push(preproc(&buy(&spammer, 4_000_000_000 + i), 100, 1 + i));
    }
    // the backbone moves on: another wallet's buys at slot 101 and, past the wait, at slot 117
    recs.push(ws(&buy(&other, 1_000_000_000), 101, 3, 300));
    recs.push(ws(&buy(&other, 1_100_000_000), 100 + CONFIRM_SLOTS + 1, 3, 4_600));
    let (c, lines) = run(&mut p, recs);
    let e = evs(&lines);
    assert_eq!(e.iter().filter(|x| x.0 == "sighting").count(), 5);
    assert_eq!(e.iter().filter(|x| x.0 == "trigger").count(), 2, "the other wallet's two buys, and nothing of the spammer's");
    assert!(lines.iter().filter(|l| l["ev"] == "trigger").all(|l| l["stream"] == "Ws"));
    let un: Vec<&serde_json::Value> = lines.iter().filter(|l| l["ev"] == "unconfirmed").collect();
    assert_eq!(un.len(), 5);
    assert!(un.iter().all(|l| l["stream"] == "Preproc" && l["slot"] == 100 && l["note"].as_str().is_some_and(|n| n.ends_with("it had not been decided"))));
    assert_eq!(un[0]["lead"].as_str(), Some(spammer.pubkey().to_string().as_str()));
    assert_eq!((c.sightings_held, c.sightings_unconfirmed, c.triggers_unconfirmed, c.acted_without_outcome), (5, 5, 0, 0));
    assert_eq!(c.unconfirmed_by_feed.get("preproc"), Some(&5));
    assert_eq!(c.leads_suspended, 1, "one lead, held back once");
    assert_eq!(c.triggers_pending_confirm, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_act_without_outcome_a_shred_copy_decides_once_per_lead_and_a_false_one_holds_the_lead_back() {
    let (lead, other) = (kp(5), kp(6));
    let (mut p, dir) = pipeline("act", &[&lead, &other]);
    p.set_outcome_rule(true, 100);
    let (a, b, c_, d, e) = (buy(&lead, 1_000_000_000), buy(&lead, 1_000_000_001), buy(&lead, 1_000_000_002), buy(&lead, 1_000_000_003), buy(&lead, 1_000_000_004));
    let far = 100 + CONFIRM_SLOTS + 2; // 118: slots 100 and 101 are past their wait
    let recs = vec![
        // A: decided on the shred copy at once
        preproc(&a, 100, 1),
        // B, while A is unconfirmed: held — one unconfirmed trigger per lead
        preproc(&b, 100, 2),
        // the backbone shows A: confirmed, the lead is free again
        ws(&a, 100, 4, 10),
        // C: decided on the shred copy; the backbone never shows it, nor B
        shred(&c_, 101, Some(9), 300),
        ws(&buy(&other, 2_000_000_000), far, 3, 4_800),
        // D, after a false trigger: held back; the backbone's copy decides it
        preproc(&d, far, 4_801),
        ws(&d, far, 5, 4_810),
        // past the suspension (118 + 100): the lead's shred copy decides again
        ws(&buy(&other, 2_000_000_001), far + 101, 3, 40_000),
        preproc(&e, far + 101, 40_001),
    ];
    let (c, lines) = run(&mut p, recs);
    let got = evs(&lines);
    assert_eq!(
        got,
        vec![
            pair("trigger", "Preproc"),        // A
            pair("sighting", "Preproc"),       // B
            pair("duplicate_feed", "Ws"),      // A confirmed
            pair("trigger", "Shred"),          // C
            pair("unconfirmed", "Preproc"),    // B, at the boundary of slot 118
            pair("unconfirmed", "Shred"),      // C
            pair("trigger", "Ws"),             // the other wallet
            pair("sighting", "Preproc"),       // D
            pair("trigger", "Ws"),             // D decided on the backbone
            pair("trigger", "Ws"),             // the other wallet
            pair("trigger", "Preproc"),        // E
        ],
        "{got:?}"
    );
    assert!(lines[1]["note"].as_str().is_some_and(|n| n.contains("lead_pending")));
    assert!(lines[4]["note"].as_str().is_some_and(|n| n.ends_with("it had not been decided")));
    assert!(lines[5]["note"].as_str().is_some_and(|n| n.ends_with("it had been decided")));
    assert!(lines[7]["note"].as_str().is_some_and(|n| n.contains("lead_suspended")));
    assert_eq!((lines[8]["first_seen"].as_str(), lines[8]["feed_lead_ns"].as_i64()), (Some("Preproc"), Some(9_000_000)));
    assert_eq!(lines[3]["txi"], 9, "the raw shred copy knows its place in the block");
    assert_eq!(c.acted_without_outcome, 3, "A, C and E");
    assert_eq!((c.triggers_first_preproc, c.triggers_first_shred, c.triggers_first_ws), (2, 1, 3));
    assert_eq!((c.sightings_held, c.sightings_decided_later, c.sightings_unconfirmed, c.triggers_unconfirmed), (2, 1, 1, 1));
    assert_eq!((c.sightings_held_by_reason.get("lead_pending"), c.sightings_held_by_reason.get("lead_suspended")), (Some(&1), Some(&1)));
    assert_eq!(c.leads_suspended, 1, "B and C fell at the same boundary: one suspension");
    assert_eq!(c.triggers_pending_confirm, 1, "E, when the run ended");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_trigger_feeds_gap_is_counted_and_a_trigger_feed_never_moves_the_slot_boundary() {
    let lead = kp(5);
    let (mut p, dir) = pipeline("roles", &[&lead]);
    let gap = |stream: StreamId, at_ms: u64| Record::control(at_ms, at_ms * MS, &Control::Gap { feeds: vec![stream], through_slot: None });
    let recs = vec![
        ws(&buy(&lead, 1_000_000_000), 100, 3, 1),
        // the shred tier is a slot ahead of the backbone
        preproc(&buy(&lead, 1_000_000_001), 101, 2),
        gap(StreamId::Preproc, 3),
        gap(StreamId::Shred, 4),
        gap(StreamId::Preconf, 5),
    ];
    let (c, lines) = run(&mut p, recs);
    assert_eq!((c.trigger_feed_gaps, c.gaps), (3, 0), "counted, and no window is voided");
    assert_eq!(lines.iter().filter(|l| l["ev"] == "gap").count(), 3, "each is still a row");
    assert_eq!(c.last_slot, 101, "the highest slot any feed has shown");
    assert_eq!(p.clock.backbone_slot(), 100, "the boundary is the backbone's");
    let _ = std::fs::remove_dir_all(&dir);
}

/// DECISIONS 91(o), (s): a lead whose transactions keep failing at a SPAM RATE is muted on the
/// trigger feeds; the same number of failures spread over time is not — a wallet that fails most
/// of its buys at a human pace is often the list's best leader.
#[test]
fn a_lead_that_spams_failing_transactions_is_muted_and_one_that_fails_slowly_is_not() {
    use hft_bot::streams::merge::DynamicInclude;
    use std::sync::Arc;
    let (spammer, other) = (kp(5), kp(6));
    let past = 100 + CONFIRM_SLOTS + 1;
    let (mut p, dir) = pipeline("mute", &[&spammer, &other]);
    let feed = Arc::new(DynamicInclude::new(vec![spammer.pubkey(), other.pubkey()]));
    p.set_outcome_rule(false, 100);
    p.set_mute(3, 50, vec![feed.clone()]);
    let mut recs = Vec::new();
    // five failing buys in one slot: a burst
    for i in 0..5u64 {
        recs.push(preproc(&buy(&spammer, 4_000_000_000 + i), 100, 10 + i));
    }
    recs.push(ws(&buy(&other, 1_000_000_000), past, 3, 4_600));
    let (c, lines) = run(&mut p, recs);
    assert_eq!(c.sightings_unconfirmed, 5);
    assert_eq!((c.leads_muted, c.leads_unmuted), (1, 0), "muted once, at the third failure inside the window");
    assert_eq!(feed.addrs(), vec![other.pubkey()], "left out of the subscription");
    let m: Vec<&serde_json::Value> = lines.iter().filter(|l| l["ev"] == "muted").collect();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0]["lead"].as_str(), Some(spammer.pubkey().to_string().as_str()));
    assert!(m[0]["note"].as_str().is_some_and(|n| n.starts_with("3 transactions within 50 slots")), "{:?}", m[0]["note"]);
    assert!(lines.iter().filter(|l| l["ev"] == "trigger").all(|l| l["stream"] == "Ws"), "nothing decided on a shred copy");

    // the same five failures, one every 60 slots: never three inside a 50-slot window, never muted
    let (mut ps, dirs) = pipeline("mute_slow", &[&spammer, &other]);
    let feeds = Arc::new(DynamicInclude::new(vec![spammer.pubkey(), other.pubkey()]));
    ps.set_outcome_rule(false, 100);
    ps.set_mute(3, 50, vec![feeds.clone()]);
    let mut recs = Vec::new();
    for i in 0..5u64 {
        let slot = 100 + 60 * i;
        recs.push(preproc(&buy(&spammer, 4_000_000_000 + i), slot, 10 + 16_000 * i));
        recs.push(ws(&buy(&other, 1_000_000_000 + i), slot + CONFIRM_SLOTS + 1, 3, 4_600 + 16_000 * i));
    }
    recs.push(ws(&buy(&other, 2_000_000_000), 100 + 60 * 5 + CONFIRM_SLOTS + 1, 3, 90_000));
    let (cs, _) = run(&mut ps, recs);
    assert_eq!((cs.sightings_unconfirmed, cs.leads_muted, feeds.muted_len()), (5, 0, 0), "a slow failer stays on the feeds");

    // its time is up after 100 backbone slots: back in
    let (mut p2, dir2) = pipeline("mute_back", &[&spammer, &other]);
    let feed2 = Arc::new(DynamicInclude::new(vec![spammer.pubkey(), other.pubkey()]));
    p2.set_outcome_rule(false, 100);
    p2.set_mute(2, 50, vec![feed2.clone()]);
    let recs = vec![
        preproc(&buy(&spammer, 1), 100, 1),
        preproc(&buy(&spammer, 2), 100, 2),
        ws(&buy(&other, 1_000_000_000), past, 3, 4_600),
        ws(&buy(&other, 1_000_000_001), past + 100, 3, 31_000),
    ];
    let (c2, lines2) = run(&mut p2, recs);
    assert_eq!((c2.leads_muted, c2.leads_unmuted), (1, 1));
    assert_eq!(feed2.addrs(), vec![spammer.pubkey(), other.pubkey()]);
    assert_eq!(lines2.iter().filter(|l| l["ev"] == "unmuted").count(), 1);

    // mute_after = 0: never
    let (mut p3, dir3) = pipeline("mute_off", &[&spammer, &other]);
    let feed3 = Arc::new(DynamicInclude::new(vec![spammer.pubkey(), other.pubkey()]));
    p3.set_mute(0, 50, vec![feed3.clone()]);
    let recs = vec![preproc(&buy(&spammer, 1), 100, 1), preproc(&buy(&spammer, 2), 100, 2), ws(&buy(&other, 1_000_000_000), past, 3, 4_600)];
    let (c3, _) = run(&mut p3, recs);
    assert_eq!((c3.leads_muted, feed3.muted_len()), (0, 0));
    for d in [dir, dirs, dir2, dir3] {
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn a_bam_pre_confirmation_is_a_sighting_and_with_the_switch_it_decides() {
    // DECISIONS 91(q): BAM frames carry status 2 (unknown).  By default the BAM copy is timed and
    // the backbone's copy decides; with `act_without_outcome` the BAM copy decides at once — the
    // earliest sighting there is on a BAM leader, before execution.
    let lead = kp(5);
    let tx = buy(&lead, 1_000_000_000);
    let bam = |at_ms: u64| Record::new(kind::PRECONF, at_ms, at_ms * MS, 101, PreconfFrame::encode(101, 0, 2, &wire(&tx)));
    let (mut p, dir) = pipeline("bam", &[&lead]);
    let (c, lines) = run(&mut p, vec![bam(1), ws(&tx, 101, 7, 12)]);
    assert_eq!(evs(&lines), vec![pair("sighting", "Preconf"), pair("trigger", "Ws")]);
    assert_eq!((lines[1]["first_seen"].as_str(), lines[1]["feed_lead_ns"].as_i64()), (Some("Preconf"), Some(11_000_000)));
    assert_eq!((c.sightings_first_preconf, c.sightings_decided_later, c.triggers_first_ws), (1, 1, 1));
    let (mut p2, dir2) = pipeline("bam_act", &[&lead]);
    p2.set_outcome_rule(true, 100);
    let (c2, lines2) = run(&mut p2, vec![bam(1), ws(&tx, 101, 7, 12)]);
    assert_eq!(evs(&lines2), vec![pair("trigger", "Preconf"), pair("duplicate_feed", "Ws")]);
    assert_eq!((c2.acted_without_outcome, c2.triggers_first_preconf, c2.triggers_unconfirmed, c2.triggers_pending_confirm), (1, 1, 0, 0), "decided at once, then confirmed by the backbone");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

