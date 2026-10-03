//! The deshredder on REAL shreds (`tests/fixtures/shreds/`, 2026-10-03): a mainnet slot's first
//! erasure sets checked against `getBlock`, an Alpenglow-cluster slot with block markers and
//! version-1 transactions, and erasure sets made by Firedancer's shredder.  The expectations
//! come from outside this crate (`tests/fixtures/shreds/README.md`).

use std::collections::HashSet;
use std::path::PathBuf;

use hft_bot::streams::shred::assemble::{DeshredCfg, Verify};
use hft_bot::streams::shred::leaders::LeaderWindow;
use hft_bot::streams::shred::probe::{CaptureReader, Captured, Probe};
use hft_bot::streams::shred::wire;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shreds").join(name)
}

fn expected() -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(fixture("expected.json")).expect("expected.json")).expect("json")
}

fn strings(v: &serde_json::Value) -> Vec<String> {
    v.as_array().expect("array").iter().map(|s| s.as_str().expect("string").to_string()).collect()
}

/// A capture's datagrams and the leader window it carries.
fn load(name: &str) -> (Vec<(u64, Vec<u8>)>, LeaderWindow) {
    let mut r = CaptureReader::open(&fixture(name)).expect("capture");
    let (mut packets, mut window) = (Vec::new(), LeaderWindow::default());
    while let Some(rec) = r.next_record().expect("record") {
        match rec {
            Captured::Leaders(w) => window = w,
            Captured::Datagram { mono_ns, packet } => packets.push((mono_ns, packet)),
        }
    }
    (packets, window)
}

fn cfg(verify: Verify, recover_after_ns: u64) -> DeshredCfg {
    DeshredCfg { verify, max_slots: 8, shred_version: 0, recover_after_ns }
}

/// The signatures the probe read for a slot, in block order (every one must carry its index).
fn ordered(p: &Probe, slot: u64) -> Vec<String> {
    p.slots[&slot].ordered().expect("every transaction carries its block index").iter().map(|s| bs58::encode(s).into_string()).collect()
}

#[test]
fn a_mainnet_slots_first_erasure_sets_decode_to_the_blocks_first_transactions() {
    let (packets, window) = load("mainnet_440711995_head.cap");
    let e = expected();
    let slot = 440_711_995u64;
    let block = strings(&e["mainnet_440711995"]["block_signatures_head"]);
    let leader = bs58::decode(e["mainnet_440711995"]["leader"].as_str().unwrap()).into_vec().unwrap();
    assert_eq!(window.leader_of(slot).map(|l| l.to_vec()), Some(leader), "the capture carries the slot's leader");
    assert_eq!(packets.len(), 193);

    // as it arrived on the wire, with the leader's signature checked on every erasure set
    let mut p = Probe::new(cfg(Verify::Leader, 3_000_000));
    for (t, pkt) in &packets {
        p.push(pkt, *t, &|s| window.leader_of(s));
    }
    p.poll(u64::MAX);
    let st = p.stats().clone();
    assert_eq!((st.fec_sets, st.sets_verified), (3, 3), "three sets, each signed by the slot's leader");
    assert_eq!((st.sig_fail, st.no_leader, st.root_mismatch, st.kind_mismatch, st.bad_total(), st.bad_proof), (0, 0, 0, 0, 0, 0));
    assert_eq!((st.data_shreds, st.code_shreds, st.duplicates), (96, 96, 1), "the capture holds one data shred twice");
    assert_eq!((st.parse.bad, st.parse.truncated, st.parse.trailing_bytes, st.recover_failed), (0, 0, 0, 0));
    let got = ordered(&p, slot);
    assert!(got.len() >= 100, "three sets of a busy slot hold over a hundred transactions: {}", got.len());
    assert_eq!(got, block[..got.len()], "exactly the block's first transactions, in the block's order");
    let whole_run = got.clone();

    // the same sets with most of their data shreds lost: rebuilt from the coding shreds, the
    // rebuilt sets hash to the root the leader signed, and the same transactions come out
    let mut p = Probe::new(cfg(Verify::Leader, 0));
    let mut kept_data = 0;
    for (t, pkt) in &packets {
        let (h, _) = wire::parse(pkt).expect("a mainnet shred parses");
        if h.is_data && (h.index % 32) >= 4 {
            continue; // 28 of every set's 32 data shreds never arrive
        }
        kept_data += usize::from(h.is_data);
        p.push(pkt, *t, &|s| window.leader_of(s));
    }
    assert!(kept_data <= 13);
    let st = p.stats().clone();
    assert_eq!((st.sets_recovered, st.recover_failed), (3, 0), "every set was rebuilt and passed its root check");
    assert_eq!(st.shreds_recovered, 3 * 28);
    let got: HashSet<String> = p.slots[&slot].sigs.iter().map(|s| bs58::encode(s.1).into_string()).collect();
    assert_eq!(got, whole_run.iter().cloned().collect::<HashSet<_>>(), "recovery gives the transactions the wire gave");

    // another validator's key: nothing is taken
    let stranger = [7u8; 32];
    let mut p = Probe::new(cfg(Verify::Leader, 0));
    for (t, pkt) in &packets {
        p.push(pkt, *t, &|_| Some(stranger));
    }
    assert_eq!(p.stats().sig_fail as usize, packets.len());
    assert!(p.slots.is_empty());
}

#[test]
fn an_alpenglow_slot_with_block_markers_and_v1_transactions_is_read_whole() {
    let (packets, _) = load("alpenglow_1752420.cap");
    let want = strings(&expected()["alpenglow_1752420"]["signatures"]);
    assert_eq!(want.len(), 64);
    assert!(packets.iter().all(|(_, p)| p.len() == 1207), "each datagram is a data shred and a 4-byte repair nonce");
    let slot = 1_752_420u64;
    // in index order: one cursor, every index known
    let mut by_index = packets.clone();
    by_index.sort_by_key(|(_, p)| wire::parse(p).expect("shred").0.index);
    let mut p = Probe::new(cfg(Verify::Off, 0));
    for (t, pkt) in &by_index {
        p.push(pkt, *t, &|_| None);
    }
    let st = p.stats().clone();
    assert_eq!((st.data_shreds, st.fec_sets, st.bad_total()), (128, 4, 0));
    assert_eq!(st.parse.markers, 2, "the block header and the block footer");
    assert_eq!((st.parse.batches, st.parse.entries, st.parse.txs), (2, 65, 64));
    assert_eq!((st.parse.bad, st.parse.truncated, st.parse.trailing_bytes), (0, 0, 0));
    assert_eq!(p.complete_slots(), vec![slot]);
    assert_eq!(ordered(&p, slot), want, "the slot's 64 transactions, in order");
    // and in the order the fixture holds them: the same transactions
    let mut q = Probe::new(cfg(Verify::Off, 0));
    for (t, pkt) in &packets {
        q.push(pkt, *t, &|_| None);
    }
    let got: HashSet<String> = q.slots[&slot].sigs.iter().map(|s| bs58::encode(s.1).into_string()).collect();
    assert_eq!(got, want.iter().cloned().collect::<HashSet<_>>());
    assert_eq!(q.complete_slots(), vec![slot]);
}

#[test]
fn erasure_sets_made_by_firedancer_decode_and_recover() {
    let (packets, _) = load("firedancer_demo_head.cap");
    let e = expected();
    let want = strings(&e["firedancer_demo_head"]["signatures"]);
    assert_eq!(packets.len(), 128);
    // every data shred is full: Firedancer pads the batch with zero bytes, never with empty shreds
    for (_, pkt) in &packets {
        let (h, _) = wire::parse(pkt).expect("shred");
        assert!(!h.is_data || h.size == 1051);
    }
    let mut p = Probe::new(cfg(Verify::Off, 0));
    for (t, pkt) in &packets {
        p.push(pkt, *t, &|_| None);
    }
    assert_eq!(ordered(&p, 0), want, "the transactions of the source batch that end inside the two sets, in order");
    assert_eq!((p.stats().parse.bad, p.stats().bad_total(), p.stats().sets_recovered), (0, 0, 0));
    // from the coding shreds alone: both sets rebuilt, the same transactions
    let mut q = Probe::new(cfg(Verify::Off, 0));
    for (t, pkt) in packets.iter().filter(|(_, p)| !wire::parse(p).unwrap().0.is_data) {
        q.push(pkt, *t, &|_| None);
    }
    assert_eq!((q.stats().sets_recovered, q.stats().shreds_recovered, q.stats().recover_failed), (2, 64, 0));
    assert_eq!(ordered(&q, 0), want);
}
