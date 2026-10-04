//! Review 2026-10-03, surface A (streams), finding A1.
//! Belongs in: bot/tests/padre_cross_feed.rs (a new integration test file; it uses tests/common).
//! Run:        cargo test --features laserstream --test padre_cross_feed
//!
//! The detector's Padre dedup ring (`detector/mod.rs:402-409`, key = (fee payer, u16 nonce)) is
//! consulted BEFORE `ingest::detect_and_log` reaches the per-signature `seen_triggers` logic
//! (`ingest/mod.rs:1041-1100`).  The SAME transaction seen on two feeds carries the same key, so
//! the second feed's copy comes back `Outcome::Duplicate` and never reaches the code that decides
//! a held sighting on the first copy with an outcome, nor `confirm()`.
//!
//! Expected (CLAUDE.md 3.2, DECISIONS 91(m)): a Padre buy sighted first on the decoded-shred feed
//! is decided once, on the backbone's copy.  Observed today: `sighting` (Preproc) then
//! `duplicate` (Ws) and no decision at all — the replay of bot/out_tiers_smoke/run_7 shows the
//! same pattern on real frames (11 signatures `discard Preproc` -> `duplicate Ws`).
//! Both tests FAIL on the current tree.

mod common;

use common::*;
use hft_bot::detector::tier2::{PADRE, PADRE_VALIDATE_NONCE_DISC};
use hft_bot::frame::{kind, Record, Source};
use hft_bot::ingest::Pipeline;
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
/// `detector_guards.rs::a_padre_v2_trade_with_no_nonce_fails_closed`).
fn padre_buy(user: &Keypair, nonce: u16) -> VersionedTransaction {
    let f = fixture("padre_verified.json");
    let data = sample_hex(&f, &["padre_instructions", "V2BuyExactInPumpFun"], 0);
    let accts = accounts(29, &[(0, wire::bonding_curve(&mint())), (2, mint()), (3, WSOL), (14, user.pubkey()), (15, dummy(779)), (27, PUMP)]);
    let mut vn = PADRE_VALIDATE_NONCE_DISC.to_vec();
    vn.extend_from_slice(&nonce.to_le_bytes());
    legacy(user, &[], &[ix(PADRE, &[dummy(500), user.pubkey()], &[user.pubkey()], vn), ix(PADRE, &accts, &[user.pubkey()], data)])
}

fn sig_of(tx: &VersionedTransaction) -> [u8; 64] {
    tx.signatures[0].as_ref().try_into().expect("64 bytes")
}

fn run(name: &str, lead: &Keypair, recs: Vec<Record>) -> (hft_bot::ingest::Counters, Vec<serde_json::Value>) {
    let dir = std::env::temp_dir().join(format!("hft_review_a1_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Pipeline::new(&dir, "t", ListHandle::new(list(&[(lead.pubkey(), "wallet", "hot")]))).expect("pipeline");
    let never = std::sync::atomic::AtomicBool::new(false);
    let c = p.run(&mut VecSource(recs.into()), &never).clone();
    let lines = hft_bot::ingest::read_trigger_log(&p.log_path).expect("log");
    let _ = std::fs::remove_dir_all(&dir);
    (c, lines)
}

fn evs(lines: &[serde_json::Value]) -> Vec<(String, String)> {
    lines.iter().map(|l| (l["ev"].as_str().unwrap_or("").to_string(), l["stream"].as_str().unwrap_or("").to_string())).collect()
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
}

#[test]
fn a_padre_buy_decided_on_a_preconf_success_is_confirmed_by_the_backbone() {
    let lead = kp(2);
    let tx = padre_buy(&lead, 0x6161);
    // an unrelated direct-pump-free filler: any backbone frame at a later slot runs the sweep
    let filler = padre_buy(&kp(9), 0x0001);
    let recs = vec![
        Record::new(kind::PRECONF, 1, MS, 101, PreconfFrame::encode(101, 4, 1, &wire(&tx))),
        Record::new(kind::WS_TEXT, 10, 10 * MS, 101, ws_notification(&tx, 101, 7, &[]).into_bytes()),
        // 101 + CONFIRM_SLOTS (16) + 2: the unconfirmed queue is swept on this boundary
        Record::new(kind::WS_TEXT, 9_000, 9_000 * MS, 119, ws_notification(&filler, 119, 1, &[]).into_bytes()),
    ];
    let (c, lines) = run("preconf_then_ws", &lead, recs);
    assert_eq!(c.triggers_first_preconf, 1, "rows: {:?}", evs(&lines));
    // the backbone DID show it: it must not be counted as a trigger that never landed (it feeds
    // the mute's rate and the `triggers_unconfirmed` figure the go/no-go reads)
    assert_eq!(c.triggers_unconfirmed, 0, "a landed Padre trigger was reported unconfirmed; rows: {:?}", evs(&lines));
}
