//! bot/SPEC.md §10.9: `replay_fast_equals_paced` (the trigger log is byte-identical whatever the
//! pace) and `list_snapshot_reloads_list` (a kind-6 record loads the list the live bot had).

mod common;

use std::path::Path;
use std::sync::atomic::AtomicBool;

use common::*;
use hft_bot::frame::{kind, Control, ListSnapshotRecord, Record};
use hft_bot::ingest::{read_trigger_log, Pipeline};
use hft_bot::list::{ListHandle, ListSnapshot};
use hft_bot::streams::recorder::{header_record, read_all, write_prefix, write_record};
use hft_bot::streams::replay::{Pace, ReplaySource};
use hft_bot::types::StreamId;
use hft_bot::wire::{self, BUY_EXACT_SOL_IN_DISC, PUMP};
use solana_pubkey::Pubkey;
use solana_signer::Signer;

fn list_text(rows: &[(Pubkey, &str)]) -> String {
    let entries: Vec<String> = rows.iter().enumerate().map(|(i, (a, role))| format!(r#"{{"rank":{i},"address":"{a}","role":"{role}","group":"stable","class":"hot","status":"active"}}"#)).collect();
    format!(r#"{{"generated_at":"t","slot":1,"entries":[{}]}}"#, entries.join(","))
}

fn list_record(text: &str, unix: u64, mono: u64) -> Record {
    let sha = hft_bot::ingest::sha256_hex_of(text);
    let payload = ListSnapshotRecord { path: "live_list.json".into(), size: text.len() as u64, sha256: sha, text: text.to_string() };
    Record::new(kind::LIST, unix, mono, 0, serde_json::to_vec(&payload).unwrap())
}

/// A 10-record fixture: header, list, three direct buys by the listed wallet (with their
/// TradeEvents), one stranger, a gap, a clock mark, a list reload that drops the wallet, and
/// one more buy that must then be NotListed.
fn write_fixture(dir: &Path) -> (Vec<std::path::PathBuf>, Pubkey) {
    std::fs::create_dir_all(dir).unwrap();
    let user = kp(21);
    let stranger = kp(22);
    let mint: Pubkey = "hb7QGttC8sXSQVAymn7aRdtbN3kdDwbQyihtHiipump".parse().unwrap();
    let curve = wire::bonding_curve(&mint);
    let accts = |u: Pubkey| accounts(16, &[(2, mint), (3, curve), (5, dummy(70)), (6, u), (11, PUMP)]);
    let buy = |lamports: u64| {
        let mut d = BUY_EXACT_SOL_IN_DISC.to_vec();
        d.extend_from_slice(&lamports.to_le_bytes());
        d.extend_from_slice(&0u64.to_le_bytes());
        d
    };
    let base_unix = 1_789_581_135_000_000_000u64;
    let mut recs = Vec::new();
    let h = hft_bot::frame::Header {
        magic: "HFTF".into(),
        format: 1,
        stream: StreamId::Ws,
        run_id: 1,
        bot_version: "t".into(),
        build_unix: 0,
        host: "t".into(),
        endpoint: "wss://mainnet.helius-rpc.com".into(),
        plan_tier: "t".into(),
        subscribe_request: "{}".into(),
        max_supported_transaction_version: 1,
        open_unix_ns: base_unix,
        follow_list_path: "live_list.json".into(),
        follow_list_size: 0,
        follow_list_sha256: String::new(),
        slot_at_open: 0,
        shadow: true,
        shadow_pubkey: String::new(),
    };
    recs.push(header_record(&h, base_unix, 0));
    recs.push(list_record(&list_text(&[(user.pubkey(), "wallet")]), base_unix + 1, 1_000));
    let mut mono = 2_000_000u64; // 2 ms
    let mut slot = 444_527_600u64;
    let push_buy = |recs: &mut Vec<Record>, mono: &mut u64, slot: &mut u64, who: &solana_keypair::Keypair, lamports: u64, txi: u64| {
        let tx = legacy(who, &[], &[ix(PUMP, &accts(who.pubkey()), &[who.pubkey()], buy(lamports))]);
        let v = view(&tx);
        let pump_idx = v.keys.iter().position(|k| *k == PUMP).unwrap() as u32;
        let ev = trade_event(mint, who.pubkey(), lamports - 13, 10, 3, 123_456_789, true);
        let text = ws_notification(&tx, *slot, txi, &[(0, pump_idx, ev)]);
        recs.push(Record::new(kind::WS_TEXT, base_unix + *mono, *mono, *slot, text.into_bytes()));
        *mono += 1_500_000;
        *slot += 1;
    };
    push_buy(&mut recs, &mut mono, &mut slot, &user, 1_000_000_000, 10);
    push_buy(&mut recs, &mut mono, &mut slot, &user, 2_500_000_000, 11);
    push_buy(&mut recs, &mut mono, &mut slot, &stranger, 3_000_000_000, 12);
    push_buy(&mut recs, &mut mono, &mut slot, &user, 500_000_000, 13);
    recs.push(Record::control(base_unix + mono, mono, &Control::Gap { feeds: vec![StreamId::Ws], through_slot: None }));
    mono += 1_000_000;
    let mark = hft_bot::frame::ClockMark { stream: StreamId::Ws, slot, unix_ns: base_unix + mono, mono_ns: mono, health: Default::default() };
    recs.push(Record::new(kind::CLOCK, base_unix + mono, mono, 0, serde_json::to_vec(&mark).unwrap()));
    mono += 1_000_000;
    recs.push(list_record(&list_text(&[(stranger.pubkey(), "wallet")]), base_unix + mono, mono));
    mono += 1_000_000;
    push_buy(&mut recs, &mut mono, &mut slot, &user, 700_000_000, 14);
    push_buy(&mut recs, &mut mono, &mut slot, &stranger, 800_000_000, 15);
    // two files: the second hour holds the last record
    let split = recs.len() - 1;
    let p1 = dir.join("ws_20260916T170000Z.hftf");
    let p2 = dir.join("ws_20260916T180000Z.hftf");
    for (path, slice) in [(&p1, &recs[..split]), (&p2, &recs[split..])] {
        let mut f = std::fs::File::create(path).unwrap();
        write_prefix(&mut f, StreamId::Ws).unwrap();
        if path == &p2 {
            write_record(&mut f, &header_record(&h, base_unix + mono, mono)).unwrap();
        }
        for r in slice {
            write_record(&mut f, r).unwrap();
        }
    }
    (vec![p1, p2], user.pubkey())
}

fn run(files: &[std::path::PathBuf], pace: Pace, out: &Path) -> (Vec<u8>, hft_bot::ingest::Counters) {
    let empty = ListSnapshot::parse(r#"{"entries":[]}"#.into(), Path::new("<none>"), 0).unwrap();
    let mut p = Pipeline::new(out, &pace.name(), ListHandle::new(empty)).unwrap();
    let mut src = ReplaySource::open(files, pace).unwrap();
    let never = AtomicBool::new(false);
    let c = p.run(&mut src, &never).clone();
    (std::fs::read(&p.log_path).unwrap(), c)
}

#[test]
fn replay_fast_equals_paced() {
    let dir = std::env::temp_dir().join(format!("hft_replay_eq_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (files, user) = write_fixture(&dir.join("frames"));
    let (_, recs) = read_all(&files[0]).unwrap();
    assert_eq!(recs[0].kind, kind::HEADER);
    let started = std::time::Instant::now();
    let (fast, cf) = run(&files, Pace::Fast, &dir.join("fast"));
    let fast_took = started.elapsed();
    let started = std::time::Instant::now();
    let (slot, cs) = run(&files, Pace::Slot, &dir.join("slot"));
    let slot_took = started.elapsed();
    assert_eq!(fast, slot, "the trigger logs must be byte-identical");
    assert!(!fast.is_empty());
    // the paced run really slept the recorded deltas (≈ 10 ms of them)
    assert!(slot_took >= std::time::Duration::from_millis(9), "{slot_took:?} vs fast {fast_took:?}");
    assert_eq!(cf.triggers, cs.triggers);
    assert_eq!(cf.gaps, 1);
    assert_eq!(cf.clock_marks, 1);
    assert_eq!(cf.records_by_kind[&kind::HEADER], 2);
    let lines = read_trigger_log(&dir.join("fast").join("triggers_fast.jsonl")).unwrap();
    let evs: Vec<&str> = lines.iter().map(|l| l["ev"].as_str().unwrap()).collect();
    assert_eq!(evs, vec!["trigger", "trigger", "trigger", "gap", "trigger"]);
    assert_eq!(lines[0]["lead"], user.to_string());
    assert_eq!(lines[0]["xcheck"]["xcheck"], "match");
    assert_eq!(lines[0]["size_lamports"], 1_000_000_000u64);
    assert_eq!(lines[1]["slot"], 444_527_601u64);
    assert_eq!(lines[1]["txi"], 11);
    // every clock value on a line is the record's, never the OS's
    assert_eq!(lines[0]["recv_unix_ns"], 1_789_581_135_000_000_000u64 + 2_000_000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn list_snapshot_reloads_list() {
    let dir = std::env::temp_dir().join(format!("hft_replay_list_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (files, user) = write_fixture(&dir.join("frames"));
    let (_, c) = run(&files, Pace::Fast, &dir.join("out"));
    // the pipeline started with an EMPTY list: the first kind-6 record loaded the wallet
    // (3 of its buys are triggers), the second record replaced it with the stranger (the
    // wallet's 4th buy is NotListed, the stranger's 2nd is a trigger)
    assert_eq!(c.list_reloads, 2);
    assert_eq!(c.list_reload_failures, 0);
    assert_eq!(c.triggers, 4);
    assert_eq!(c.not_listed, 2);
    assert_eq!(c.list_len, 1);
    let lines = read_trigger_log(&dir.join("out").join("triggers_fast.jsonl")).unwrap();
    let leads: Vec<String> = lines.iter().filter(|l| l["ev"] == "trigger").map(|l| l["lead"].as_str().unwrap().to_string()).collect();
    assert_eq!(leads[..3], vec![user.to_string(); 3][..]);
    assert_ne!(leads[3], user.to_string(), "after the reload the stranger is the listed one");
    assert_eq!(c.xcheck_by_terminal["direct"].matched, 4);
    assert_eq!(c.xcheck_mismatches, 0);
    let _ = std::fs::remove_dir_all(&dir);
}
