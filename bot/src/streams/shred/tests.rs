//! The deshredder against a shredder that is checked against Agave (`encode.rs`), on blocks
//! built from real mainnet transactions (`tests/fixtures/mainnet_txs_452914319.jsonl`), in the
//! three layouts leaders use (`encode::Layout`: Agave 4.3, Agave 4.4, Firedancer).
//!
//! What every case asserts: each transaction of the block comes out, byte for byte, exactly
//! once — whatever the order, the loss or the repetition of the datagrams — and a transaction
//! that carries a block index carries the right one.

use std::collections::{HashMap, HashSet};

use base64::Engine as _;
use solana_keypair::Keypair;
use solana_signer::Signer;

use super::assemble::{DeshredCfg, Deshredder, Pushed, TxOut, Verify};
use super::encode::{make_batch_as, seal_set, Layout, SlotParams};
use super::entries::serialize_entries;
use super::fec::reed_solomon;
use super::wire::{self, CODE_HEADERS, DATA_PER_FEC, FLAG_DATA_COMPLETE, FLAG_LAST_IN_SLOT, SHREDS_PER_FEC};

/// A small deterministic generator (xorshift64*): the cases must not depend on a seed of the day.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// The fixture's transactions: real mainnet wire bytes, the three envelopes.
fn mainnet_txs() -> Vec<Vec<u8>> {
    include_str!("../../../tests/fixtures/mainnet_txs_452914319.jsonl")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let v: serde_json::Value = serde_json::from_str(l).expect("fixture line");
            base64::engine::general_purpose::STANDARD.decode(v["b64"].as_str().expect("b64")).expect("base64")
        })
        .collect()
}

struct Block {
    leader: Keypair,
    slot: u64,
    /// every shred of the slot, batch by batch, per set its data shreds then its coding shreds
    shreds: Vec<Vec<u8>>,
    /// the block's transactions in block order
    txs: Vec<Vec<u8>>,
    /// the first data index of each batch
    batch_starts: Vec<u32>,
    /// each batch as serialized (what its data shreds carry before any padding)
    batch_data: Vec<Vec<u8>>,
    /// how many transactions each batch holds
    batch_txs: Vec<usize>,
}

impl Block {
    /// The batch a transaction (by block position) is in.
    fn batch_of(&self, tx: usize) -> usize {
        let mut seen = 0;
        for (b, n) in self.batch_txs.iter().enumerate() {
            seen += n;
            if tx < seen {
                return b;
            }
        }
        self.batch_txs.len() - 1
    }

    fn data_shreds(&self) -> Vec<&Vec<u8>> {
        self.shreds.iter().filter(|s| wire::parse(s).expect("a shred of the block").0.is_data).collect()
    }
}

/// A slot of `n_batches` entry batches over the given transactions: each batch a few entries of
/// a few transactions with tick entries between them, the last batch ending the slot.
fn block(layout: Layout, slot: u64, txs: &[Vec<u8>], n_batches: usize, seed: u64) -> Block {
    let leader = Keypair::new_from_array([(slot % 251) as u8 + 1; 32]);
    let rs = reed_solomon();
    let p = SlotParams { slot, parent_slot: slot - 1, shred_version: 50_093, reference_tick: 3 };
    let mut rng = Rng(seed | 1);
    let per_batch = txs.len().div_ceil(n_batches.max(1));
    let (mut shreds, mut starts, mut datas, mut counts, mut chained, mut index) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), [9u8; 32], 0u32);
    let chunks: Vec<&[Vec<u8>]> = txs.chunks(per_batch.max(1)).collect();
    for (b, chunk) in chunks.iter().enumerate() {
        let mut entries: Vec<(u64, [u8; 32], Vec<Vec<u8>>)> = Vec::new();
        let mut rest: &[Vec<u8>] = chunk;
        while !rest.is_empty() {
            let n = (1 + rng.below(6)).min(rest.len());
            entries.push((1 + rng.below(9) as u64, [rng.below(256) as u8; 32], rest[..n].to_vec()));
            rest = &rest[n..];
            if rng.below(3) == 0 {
                entries.push((12_500, [0xAA; 32], Vec::new())); // a tick
            }
        }
        let data = serialize_entries(&entries);
        let batch = make_batch_as(layout, &leader, &rs, &p, chained, &data, b == chunks.len() - 1, index);
        starts.push(index);
        counts.push(chunk.len());
        index += batch.n_data;
        chained = batch.last_root;
        shreds.extend(batch.shreds);
        datas.push(data);
    }
    Block { leader, slot, shreds, txs: txs.to_vec(), batch_starts: starts, batch_data: datas, batch_txs: counts }
}

/// What came out, in emission order: `(slot, block index if known, bytes)`.
#[derive(Default)]
struct Out {
    txs: Vec<(u64, Option<u32>, Vec<u8>)>,
}

impl Out {
    fn sink(&mut self) -> impl FnMut(TxOut<'_>) + '_ {
        |t| {
            assert_eq!(t.tx.len(), t.meta.len);
            self.txs.push((t.slot, t.index, t.tx.to_vec()))
        }
    }

    /// The block positions of what came out for `block`, checked: every transaction is one of
    /// the block's, none came out twice, and an index that is given is the block's.
    fn positions(&self, block: &Block) -> HashSet<usize> {
        let mut pos: HashMap<&[u8], usize> = HashMap::new();
        for (i, t) in block.txs.iter().enumerate() {
            assert!(pos.insert(t.as_slice(), i).is_none(), "the fixture holds a transaction twice");
        }
        let mut seen = HashSet::new();
        for (_, index, tx) in self.txs.iter().filter(|t| t.0 == block.slot) {
            let i = *pos.get(tx.as_slice()).expect("a transaction that is not in the block came out");
            assert!(seen.insert(i), "transaction {i} came out twice");
            if let Some(ix) = index {
                assert_eq!(*ix as usize, i, "a block index that is given is the block's");
            }
        }
        seen
    }

    /// Every transaction of `block`, once each.
    fn assert_exactly(&self, block: &Block) {
        assert_eq!(self.positions(block).len(), block.txs.len(), "slot {}: every transaction once", block.slot);
    }

    fn in_block_order(&self, block: &Block) -> bool {
        self.txs.iter().filter(|t| t.0 == block.slot).map(|t| &t.2).eq(block.txs.iter())
    }
}

fn leader_of(b: &Block) -> impl Fn(u64) -> Option<[u8; 32]> + '_ {
    move |slot| (slot == b.slot).then(|| b.leader.pubkey().to_bytes())
}

fn cfg(recover_after_ns: u64) -> DeshredCfg {
    DeshredCfg { verify: Verify::Leader, max_slots: 16, shred_version: 0, recover_after_ns }
}

#[test]
fn a_whole_slot_in_order_gives_every_transaction_with_its_block_index() {
    for layout in Layout::ALL {
        let b = block(layout, 1_000, &mainnet_txs(), 7, 1);
        assert!(b.shreds.len() >= 7 * 64, "{layout:?}: at least one erasure set a batch: {}", b.shreds.len());
        let mut d = Deshredder::new(cfg(0));
        let mut out = Out::default();
        for s in &b.shreds {
            assert_eq!(d.push(s, 0, &leader_of(&b), &mut out.sink()), Pushed::Stored);
        }
        out.assert_exactly(&b);
        assert!(out.in_block_order(&b), "{layout:?}");
        assert!(out.txs.iter().enumerate().all(|(i, t)| t.1 == Some(i as u32)), "{layout:?}: one cursor from shred 0, every index is known");
        assert_eq!(d.take_completed(), vec![(1_000, b.txs.len() as u32)]);
        let st = &d.stats;
        assert_eq!((st.slots, st.slots_complete, st.cursors_ahead), (1, 1, 0), "{layout:?}");
        assert_eq!(st.parse.txs, b.txs.len() as u64);
        assert_eq!(st.parse.batches, 7);
        assert_eq!((st.parse.bad, st.parse.truncated, st.parse.trailing_bytes, st.bad_total(), st.root_mismatch, st.sets_recovered), (0, 0, 0, 0, 0, 0), "{layout:?}");
        // one signature check per erasure set, not per shred
        assert_eq!(st.sets_verified, st.fec_sets);
        assert_eq!(st.fec_sets as usize, b.shreds.len() / SHREDS_PER_FEC);
        // the same slot again: every datagram is a duplicate, nothing comes out twice
        let n = out.txs.len();
        for s in &b.shreds {
            assert_eq!(d.push(s, 0, &leader_of(&b), &mut out.sink()), Pushed::Duplicate);
        }
        assert_eq!(out.txs.len(), n);
    }
}

#[test]
fn a_transaction_comes_out_with_its_last_data_shred_not_with_the_batch() {
    // one batch that does not end the slot; its data shreds fed one at a time.  After each one,
    // EXACTLY the transactions whose last byte is in are out — so the whole batch is out with
    // the shred that holds its last byte, before the shred that carries the completion flag.
    let txs = mainnet_txs();
    for layout in Layout::ALL {
        // two batches, so the first one ends on DATA_COMPLETE and not on the slot's end
        let b = block(layout, 1_001, &txs[..80], 2, 5);
        let first_batch: Vec<&Vec<u8>> = b.data_shreds().into_iter().filter(|s| wire::parse(s).unwrap().0.index < b.batch_starts[1]).collect();
        let (data, n_txs) = (&b.batch_data[0], b.batch_txs[0]);
        // the byte of the batch at which each transaction ends: the batch through a parser of
        // its own, one byte at a time
        let mut ends: Vec<usize> = Vec::new();
        let mut probe = super::entries::BatchParser::new();
        for (i, byte) in data.iter().enumerate() {
            probe.push(std::slice::from_ref(byte), &mut |_, _| ends.push(i + 1));
        }
        assert_eq!(ends.len(), n_txs);
        let mut d = Deshredder::new(cfg(0));
        let mut out = Out::default();
        let mut bytes_in = 0usize;
        let mut done_at: Option<usize> = None;
        for (i, s) in first_batch.iter().enumerate() {
            let (h, payload) = wire::parse(s).unwrap();
            d.push(s, 0, &leader_of(&b), &mut out.sink());
            bytes_in += wire::data_of(&h, payload).len();
            let complete = ends.iter().filter(|e| **e <= bytes_in).count();
            assert_eq!(out.txs.len(), complete, "{layout:?}: after shred {i} ({bytes_in} bytes) exactly the complete transactions are out");
            if complete == n_txs && done_at.is_none() {
                done_at = Some(i);
            }
        }
        let done_at = done_at.expect("the batch's bytes all arrived");
        assert_eq!(first_batch.len() % DATA_PER_FEC, 0);
        assert!(done_at < first_batch.len() - 1, "{layout:?}: the last byte is in shred {done_at} of {}, before the completion flag", first_batch.len());
        assert!(wire::parse(first_batch[first_batch.len() - 1]).unwrap().0.data_complete());
    }
}

#[test]
fn any_order_any_32_of_64_and_repeats_give_the_same_transactions() {
    let txs = mainnet_txs();
    for layout in Layout::ALL {
        for seed in 1..=8u64 {
            let b = block(layout, 2_000 + seed, &txs, 1 + (seed as usize % 6), seed);
            let mut rng = Rng(seed * 7919);
            // per erasure set keep a random 32..=64 of its 64 shreds, then shuffle the whole
            // slot and send some datagrams twice
            let mut kept: Vec<&Vec<u8>> = Vec::new();
            for set in b.shreds.chunks(SHREDS_PER_FEC) {
                let mut idx: Vec<usize> = (0..SHREDS_PER_FEC).collect();
                rng.shuffle(&mut idx);
                let n = DATA_PER_FEC + rng.below(DATA_PER_FEC + 1);
                kept.extend(idx[..n].iter().map(|i| &set[*i]));
            }
            rng.shuffle(&mut kept);
            let mut d = Deshredder::new(cfg(0));
            let mut out = Out::default();
            for s in &kept {
                d.push(s, 0, &leader_of(&b), &mut out.sink());
                if rng.below(5) == 0 {
                    assert_eq!(d.push(s, 0, &leader_of(&b), &mut out.sink()), Pushed::Duplicate);
                }
            }
            out.assert_exactly(&b);
            assert_eq!(d.stats.recover_failed, 0, "{layout:?} seed {seed}: every rebuilt set hashed to its signed root");
            assert_eq!((d.stats.parse.bad, d.stats.parse.truncated, d.stats.root_mismatch), (0, 0, 0), "{layout:?} seed {seed}");
            assert_eq!(d.stats.slots_complete, 1, "{layout:?} seed {seed}: the slot was read whole");
            assert_eq!(d.take_completed(), vec![(b.slot, b.txs.len() as u32)]);
        }
    }
}

#[test]
fn a_set_with_fewer_than_32_shreds_loses_its_batch_and_nothing_else() {
    let txs = mainnet_txs();
    for layout in Layout::ALL {
        let b = block(layout, 3_000, &txs, 5, 3);
        // drop 40 shreds of the erasure set where the THIRD batch starts: 24 are left, not enough
        let hole = b.batch_starts[2];
        let mut d = Deshredder::new(cfg(0));
        let mut out = Out::default();
        let mut dropped = 0;
        for s in &b.shreds {
            let (h, _) = wire::parse(s).unwrap();
            // every data shred of the set from its fourth on, and coding shreds up to 40 in all
            if h.fec_set_index == hole && dropped < 40 && (!h.is_data || h.index >= hole + 3) {
                dropped += 1;
                continue;
            }
            d.push(s, 0, &leader_of(&b), &mut out.sink());
        }
        assert_eq!(dropped, 40);
        let got = out.positions(&b);
        // the batches before and behind the hole are complete; the batch in the hole is not
        for i in 0..b.txs.len() {
            if b.batch_of(i) != 2 {
                assert!(got.contains(&i), "{layout:?}: transaction {i} of batch {} is not in the hole", b.batch_of(i));
            }
        }
        assert!(got.len() < b.txs.len(), "{layout:?}: the batch in the hole is not whole");
        assert!(d.stats.cursors_ahead >= 1, "{layout:?}: the batches behind the hole were read by a cursor started ahead");
        assert_eq!(d.stats.slots_complete, 0);
        assert_eq!(d.stats.recover_failed, 0);
        // an index is given up to the hole and not behind it
        for (_, index, tx) in &out.txs {
            let i = b.txs.iter().position(|t| t == tx).expect("in the block");
            assert_eq!(index.is_some(), b.batch_of(i) <= 2, "{layout:?}: transaction {i} of batch {}", b.batch_of(i));
        }
    }
}

#[test]
fn a_cursor_that_catches_up_gives_the_one_ahead_its_block_index() {
    // the slot's first erasure set is held back; the middle of the slot arrives and is read at
    // once, without an index.  When the first set arrives, the cursor from shred 0 reads up to
    // where the other one began and hands over its count: what arrives after carries its index.
    let txs = mainnet_txs();
    for layout in Layout::ALL {
        let b = block(layout, 3_100, &txs, 6, 11);
        let (first_set, rest): (Vec<&Vec<u8>>, Vec<&Vec<u8>>) = b.shreds.iter().partition(|s| wire::parse(s).unwrap().0.fec_set_index == 0);
        let tail_start = b.batch_starts[4];
        let (middle, tail): (Vec<&Vec<u8>>, Vec<&Vec<u8>>) = rest.into_iter().partition(|s| wire::parse(s).unwrap().0.fec_set_index < tail_start);
        let mut d = Deshredder::new(cfg(0));
        let mut out = Out::default();
        for s in &middle {
            d.push(s, 0, &leader_of(&b), &mut out.sink());
        }
        assert!(!out.txs.is_empty() && out.txs.iter().all(|t| t.1.is_none()), "{layout:?}: read ahead of the hole, without an index");
        let ahead: HashSet<usize> = out.positions(&b);
        assert!(ahead.iter().all(|i| (1..4).contains(&b.batch_of(*i))), "{layout:?}: batches 1 to 3 were read ahead");
        for s in first_set.iter().chain(tail.iter()) {
            d.push(s, 0, &leader_of(&b), &mut out.sink());
        }
        out.assert_exactly(&b);
        for (_, index, tx) in &out.txs {
            let i = b.txs.iter().position(|t| t == tx).unwrap();
            assert_eq!(index.is_some(), !ahead.contains(&i), "{layout:?}: transaction {i} (batch {})", b.batch_of(i));
        }
        assert_eq!(d.stats.slots_complete, 1, "{layout:?}: the slot was read whole, by two cursors");
        assert_eq!(d.take_completed(), vec![(b.slot, b.txs.len() as u32)]);
    }
}

#[test]
fn recovery_waits_for_its_delay_and_poll_runs_it() {
    let txs = mainnet_txs();
    let b = block(Layout::Agave43, 4_000, &txs[..60], 1, 9);
    // the first erasure set without its data shred 0: 31 data + 32 coding
    let mut d = Deshredder::new(cfg(3_000_000));
    let mut out = Out::default();
    let held = b.shreds.iter().find(|s| matches!(wire::parse(s), Ok((h, _)) if h.is_data && h.index == 0)).expect("shred 0");
    for s in b.shreds.iter().filter(|s| !std::ptr::eq(*s, held)) {
        d.push(s, 1_000, &leader_of(&b), &mut out.sink());
    }
    assert!(out.txs.is_empty(), "the cursor waits at shred 0");
    assert_eq!(d.next_due(), Some(3_001_000), "the set is rebuildable and waits out its delay");
    d.poll(3_000_999, &mut out.sink());
    assert!(out.txs.is_empty(), "not yet");
    assert_eq!(d.stats.sets_recovered, 0);
    d.poll(3_001_000, &mut out.sink());
    assert_eq!((d.stats.sets_recovered, d.stats.shreds_recovered), (1, 1));
    out.assert_exactly(&b);
    assert!(out.in_block_order(&b));
    assert_eq!(d.next_due(), None);
    // the shred itself arriving later is a duplicate
    assert_eq!(d.push(held, 9_000_000, &leader_of(&b), &mut out.sink()), Pushed::Duplicate);

    // and when the missing shred arrives inside the delay, nothing is rebuilt at all
    let mut d = Deshredder::new(cfg(3_000_000));
    let mut out = Out::default();
    for s in b.shreds.iter().filter(|s| !std::ptr::eq(*s, held)) {
        d.push(s, 1_000, &leader_of(&b), &mut out.sink());
    }
    d.push(held, 500_000, &leader_of(&b), &mut out.sink());
    out.assert_exactly(&b);
    d.poll(10_000_000, &mut out.sink());
    assert_eq!(d.stats.sets_recovered, 0, "the straggler came first");
    out.assert_exactly(&b);
}

#[test]
fn shreds_that_are_not_the_leaders_are_refused() {
    let txs = mainnet_txs();
    let b = block(Layout::Agave43, 5_000, &txs[..30], 1, 2);
    let stranger = Keypair::new_from_array([0xEE; 32]).pubkey().to_bytes();
    let mut out = Out::default();
    // another leader's key: nothing gets in, no state is made
    let mut d = Deshredder::new(cfg(0));
    for s in &b.shreds {
        assert_eq!(d.push(s, 0, &|_| Some(stranger), &mut out.sink()), Pushed::SigFail);
    }
    assert_eq!((d.stats.sig_fail as usize, d.slots_tracked()), (b.shreds.len(), 0));
    // a slot whose leader is not known
    for s in &b.shreds[..5] {
        assert_eq!(d.push(s, 0, &|_| None, &mut out.sink()), Pushed::NoLeader);
    }
    assert!(out.txs.is_empty());
    // a shred of the right set with one data byte changed: its proof no longer leads to the root
    let mut d = Deshredder::new(cfg(0));
    assert_eq!(d.push(&b.shreds[0], 0, &leader_of(&b), &mut out.sink()), Pushed::Stored);
    let mut forged = b.shreds[1].clone();
    forged[200] ^= 1;
    assert_eq!(d.push(&forged, 0, &leader_of(&b), &mut out.sink()), Pushed::RootMismatch);
    // the same forgery as the FIRST shred of a set fails the signature
    let mut d2 = Deshredder::new(cfg(0));
    assert_eq!(d2.push(&forged, 0, &leader_of(&b), &mut out.sink()), Pushed::SigFail);
    // a changed signature on an untouched shred of a known set
    let mut resigned = b.shreds[2].clone();
    resigned[3] ^= 0x40;
    assert_eq!(d.push(&resigned, 0, &leader_of(&b), &mut out.sink()), Pushed::RootMismatch);
    // the real shreds still go in and the slot reads whole
    for s in &b.shreds[1..] {
        d.push(s, 0, &leader_of(&b), &mut out.sink());
    }
    out.assert_exactly(&b);
    // without verification the same datagrams are taken on their own word
    let mut off = Deshredder::new(DeshredCfg { verify: Verify::Off, ..cfg(0) });
    let mut out2 = Out::default();
    for s in &b.shreds {
        assert_eq!(off.push(s, 0, &|_| None, &mut out2.sink()), Pushed::Stored);
    }
    out2.assert_exactly(&b);
    assert_eq!(off.stats.sets_verified, 0);
    // a shred version filter drops the rest of the cluster's traffic
    let mut v = Deshredder::new(DeshredCfg { shred_version: 1, ..cfg(0) });
    assert_eq!(v.push(&b.shreds[0], 0, &leader_of(&b), &mut out2.sink()), Pushed::VersionMismatch);
    let mut v = Deshredder::new(DeshredCfg { shred_version: 50_093, ..cfg(0) });
    assert_eq!(v.push(&b.shreds[0], 0, &leader_of(&b), &mut out2.sink()), Pushed::Stored);
}

#[test]
fn a_set_whose_coding_shreds_do_not_match_its_data_is_not_used_for_recovery() {
    // a leader that lies: every shred verifies (the tree is built over what it sends), but the
    // coding shreds are not the erasure code of the data.  Rebuilding from them gives bytes the
    // leader never signed — the rebuilt set does not hash to the root, and nothing is taken.
    let txs = mainnet_txs();
    let b = block(Layout::Agave43, 6_000, &txs[..50], 2, 4);
    let mut set: Vec<Vec<u8>> = b.shreds[..SHREDS_PER_FEC].to_vec();
    assert!(b.shreds.len() > SHREDS_PER_FEC, "the block has more than one erasure set");
    for s in set[DATA_PER_FEC..].iter_mut() {
        for byte in s[CODE_HEADERS..CODE_HEADERS + 400].iter_mut() {
            *byte = byte.wrapping_add(1);
        }
    }
    // sealed again with the same chained root and kind: the tree, the signature and the proofs
    // now cover the changed coding shreds, so each shred verifies
    let resigned = wire::parse(&set[0]).unwrap().0.resigned;
    seal_set(&b.leader, &mut set, [9u8; 32], resigned);
    let mut d = Deshredder::new(cfg(0));
    let mut out = Out::default();
    // every shred but data shred 0
    for s in set.iter().skip(1) {
        assert_eq!(d.push(s, 0, &leader_of(&b), &mut out.sink()), Pushed::Stored, "each shred of the lying set verifies on its own");
    }
    assert_eq!(d.stats.recover_failed, 1, "tried once, refused");
    assert_eq!(d.stats.sets_recovered, 0);
    assert!(out.txs.is_empty(), "nothing was read out of a rebuilt shred that is not the leader's");
    // the shred itself arriving later is still read normally, and so is the rest of the block
    d.push(&set[0], 0, &leader_of(&b), &mut out.sink());
    for s in &b.shreds[SHREDS_PER_FEC..] {
        d.push(s, 0, &leader_of(&b), &mut out.sink());
    }
    out.assert_exactly(&b);
}

#[test]
fn markers_empty_batches_and_an_exactly_filled_batch_are_read_through() {
    let txs = mainnet_txs();
    let leader = Keypair::new_from_array([42; 32]);
    let rs = reed_solomon();
    let slot = 7_000u64;
    let p = SlotParams { slot, parent_slot: slot - 1, shred_version: 50_093, reference_tick: 1 };
    let pk = leader.pubkey().to_bytes();
    let who = move |s: u64| (s == slot).then_some(pk);
    // a version-1 block marker
    let mut marker = Vec::new();
    marker.extend_from_slice(&0u64.to_le_bytes());
    marker.extend_from_slice(&1u16.to_le_bytes());
    marker.push(1);
    marker.extend_from_slice(&40u16.to_le_bytes());
    marker.extend_from_slice(&[0x5A; 40]);
    // a batch that fills one erasure set to the byte: `8 + 48 + sum(tx) + 48 × ticks = 30,816`,
    // so the transactions' sizes must leave a multiple of 48 — the first prefix of the fixture
    // (minus at most one transaction) that does
    let cap_total = DATA_PER_FEC * 963;
    let mut a: Vec<Vec<u8>> = Vec::new();
    'pick: for n in 5..60usize {
        for skip in 0..=n {
            let cand: Vec<Vec<u8>> = txs[..n].iter().enumerate().filter(|(i, _)| *i != skip).map(|(_, t)| t.clone()).collect();
            let sum: usize = cand.iter().map(|t| t.len()).sum();
            if 8 + 48 + sum <= cap_total && (cap_total - 8 - 48 - sum).is_multiple_of(48) {
                a = cand;
                break 'pick;
            }
        }
    }
    assert!(!a.is_empty(), "no prefix of the fixture fills a set exactly");
    let mut entries: Vec<(u64, [u8; 32], Vec<Vec<u8>>)> = vec![(1, [1; 32], a.clone())];
    while serialize_entries(&entries).len() < cap_total {
        entries.push((12_500, [2; 32], Vec::new()));
    }
    let exact = serialize_entries(&entries);
    assert_eq!(exact.len(), cap_total, "the batch fills its erasure set to the byte");
    let b2: Vec<Vec<u8>> = txs[60..85].to_vec();
    let normal = serialize_entries(&[(2, [3; 32], b2.clone())]);
    let empty: Vec<u8> = Vec::new();
    let want: Vec<Vec<u8>> = a.iter().chain(b2.iter()).cloned().collect();

    for layout in Layout::ALL {
        // batch 0: a marker; batch 1: the exactly filled batch (its last data shred is full AND
        // carries the completion flag); batch 2: an erasure set of padding only (the Agave
        // layouts — Firedancer never sends an empty batch); batch 3: a normal batch; batch 4: a
        // marker that ends the slot
        let mut plan: Vec<(&Vec<u8>, bool)> = vec![(&marker, false), (&exact, false)];
        if layout != Layout::Firedancer {
            plan.push((&empty, false));
        }
        plan.push((&normal, false));
        plan.push((&marker, true));
        let n_batches = plan.len();
        let (mut shreds, mut chained, mut index) = (Vec::new(), [0u8; 32], 0u32);
        for (data, last) in plan {
            let batch = make_batch_as(layout, &leader, &rs, &p, chained, data, last, index);
            index += batch.n_data;
            chained = batch.last_root;
            shreds.extend(batch.shreds);
        }
        let flags: Vec<u8> = shreds.iter().filter_map(|s| wire::parse(s).ok()).filter(|(h, _)| h.is_data).map(|(h, _)| h.flags).collect();
        assert_eq!(flags.iter().filter(|f| **f & FLAG_DATA_COMPLETE != 0).count(), n_batches, "{layout:?}: one completion flag a batch");
        assert_eq!(flags.last().map(|f| f & FLAG_LAST_IN_SLOT), Some(FLAG_LAST_IN_SLOT));

        // in order; then every datagram in reverse order, where each erasure set is rebuilt from
        // its coding shreds alone and every completion flag is seen before the batch it ends
        for reverse in [false, true] {
            let mut d = Deshredder::new(cfg(0));
            let mut got: Vec<(Option<u32>, Vec<u8>)> = Vec::new();
            let feed: Vec<&Vec<u8>> = if reverse { shreds.iter().rev().collect() } else { shreds.iter().collect() };
            for s in feed {
                d.push(s, 0, &who, &mut |t: TxOut<'_>| got.push((t.index, t.tx.to_vec())));
            }
            let mut sorted: Vec<Vec<u8>> = got.iter().map(|g| g.1.clone()).collect();
            if !reverse {
                assert_eq!(sorted, want, "{layout:?}: block order when the slot arrives in order");
                assert!(got.iter().enumerate().all(|(i, g)| g.0 == Some(i as u32)), "{layout:?}");
                assert_eq!(d.stats.sets_recovered, 0);
            } else {
                let mut w = want.clone();
                sorted.sort();
                w.sort();
                assert_eq!(sorted, w, "{layout:?} reversed: the same transactions");
                assert_eq!(d.stats.sets_recovered as usize, shreds.len() / SHREDS_PER_FEC, "{layout:?} reversed: every set came out of its coding shreds");
                assert_eq!(d.stats.recover_failed, 0);
            }
            assert_eq!(d.stats.parse.markers, 2, "{layout:?} reverse {reverse}: both markers were recognised");
            assert_eq!((d.stats.parse.bad, d.stats.parse.truncated, d.stats.parse.trailing_bytes), (0, 0, 0), "{layout:?} reverse {reverse}");
            assert_eq!(d.stats.slots_complete, 1, "{layout:?} reverse {reverse}: read to the slot's last shred");
            assert_eq!(d.take_completed(), vec![(slot, want.len() as u32)]);
        }
    }
}

#[test]
fn slots_interleave_and_the_lowest_is_dropped_when_the_window_is_full() {
    let txs = mainnet_txs();
    let blocks: Vec<Block> = (0..6u64).map(|i| block(Layout::ALL[i as usize % 3], 8_000 + i, &txs[(i as usize * 50)..(i as usize * 50 + 50)], 2, i + 1)).collect();
    let leaders: HashMap<u64, [u8; 32]> = blocks.iter().map(|b| (b.slot, b.leader.pubkey().to_bytes())).collect();
    let who = |s: u64| leaders.get(&s).copied();
    // round-robin over the six slots, a shred of each in turn
    let longest = blocks.iter().map(|b| b.shreds.len()).max().unwrap();
    let mut d = Deshredder::new(DeshredCfg { max_slots: 4, ..cfg(0) });
    let mut out = Out::default();
    for i in 0..longest {
        for b in &blocks {
            if let Some(s) = b.shreds.get(i) {
                d.push(s, 0, &who, &mut out.sink());
            }
        }
    }
    // a window of four: the two lowest slots were dropped when the fifth and sixth appeared (on
    // their first shred, so at most what one shred holds was read of them); the other four read
    // whole
    assert_eq!(d.slots_tracked(), 4);
    assert_eq!(d.stats.slots_evicted, 2);
    for b in &blocks[2..] {
        out.assert_exactly(b);
    }
    assert!(d.stats.old_slot > 0, "late shreds of a dropped slot are refused");
    for b in &blocks[..2] {
        assert!(out.positions(b).len() <= 5, "a dropped slot gave at most its first shred's transactions");
    }
    // with room for all six, all six read whole
    let mut d = Deshredder::new(cfg(0));
    let mut out = Out::default();
    for i in 0..longest {
        for b in &blocks {
            if let Some(s) = b.shreds.get(i) {
                d.push(s, 0, &who, &mut out.sink());
            }
        }
    }
    for b in &blocks {
        out.assert_exactly(b);
    }
    assert_eq!(d.stats.slots_complete, 6);
    let mut done = d.take_completed();
    done.sort();
    assert_eq!(done, blocks.iter().map(|b| (b.slot, 50u32)).collect::<Vec<_>>());
}

#[test]
fn joining_in_the_middle_of_a_slot_reads_from_the_next_batch_start() {
    let txs = mainnet_txs();
    for layout in Layout::ALL {
        let b = block(layout, 9_000, &txs, 6, 21);
        // the feed starts ten datagrams into the second batch's first erasure set
        let join = b.shreds.iter().position(|s| wire::parse(s).unwrap().0.fec_set_index == b.batch_starts[1]).unwrap() + 10;
        let mut d = Deshredder::new(cfg(0));
        let mut out = Out::default();
        for s in &b.shreds[join..] {
            d.push(s, 0, &leader_of(&b), &mut out.sink());
        }
        let got = out.positions(&b);
        for i in 0..b.txs.len() {
            match b.batch_of(i) {
                // never seen
                0 => assert!(!got.contains(&i), "{layout:?}"),
                // every shred of it is here (the first ten rebuilt), but where it starts was
                // never announced: it is not guessed
                1 => assert!(!got.contains(&i), "{layout:?}: transaction {i} was read from a start nobody announced"),
                // behind a completion flag that was seen: whole
                _ => assert!(got.contains(&i), "{layout:?}: transaction {i} of batch {}", b.batch_of(i)),
            }
        }
        assert!(out.txs.iter().all(|t| t.1.is_none()), "{layout:?}: no index without the slot's start");
        assert_eq!((d.stats.parse.bad, d.stats.parse.truncated), (0, 0), "{layout:?}: nothing was parsed from a guessed position");
        assert_eq!(d.stats.slots_complete, 0);
    }
}

#[test]
fn garbage_datagrams_are_counted_and_change_nothing() {
    let txs = mainnet_txs();
    let b = block(Layout::Firedancer, 9_500, &txs[..30], 1, 8);
    let mut d = Deshredder::new(cfg(0));
    let mut out = Out::default();
    let mut rng = Rng(5);
    for s in &b.shreds {
        // a datagram of noise, a truncated shred and a legacy-variant shred between the real ones
        let noise: Vec<u8> = (0..1203).map(|_| rng.below(256) as u8).collect();
        assert!(matches!(d.push(&noise, 0, &leader_of(&b), &mut out.sink()), Pushed::Bad(_) | Pushed::SigFail | Pushed::NoLeader | Pushed::BadProof));
        assert_eq!(d.push(&s[..600], 0, &leader_of(&b), &mut out.sink()), Pushed::Bad(wire::ShredError::Short));
        let mut legacy = s.clone();
        legacy[64] = 0xA5;
        assert_eq!(d.push(&legacy, 0, &leader_of(&b), &mut out.sink()), Pushed::Bad(wire::ShredError::Variant));
        d.push(s, 0, &leader_of(&b), &mut out.sink());
    }
    out.assert_exactly(&b);
    assert!(out.in_block_order(&b));
    assert!(d.stats.bad_total() >= 2 * b.shreds.len() as u64);
    assert_eq!(d.slots_tracked(), 1, "noise made no slot");
}
