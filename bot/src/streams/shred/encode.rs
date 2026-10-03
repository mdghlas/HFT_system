//! A shredder: serialized entries → signed data and coding shreds, the way a leader makes them
//! (2026-10-03).  It exists for three things, none of them the live path:
//!
//! 1. the tests of the deshredder (`assemble.rs`), which need complete, lossy, reordered and
//!    duplicated erasure sets to read;
//! 2. `hft-bot shred-probe --selftest`, which sends such sets to the UDP port so the socket,
//!    the thread and the firewall can be checked on the box before the Helius seat is live;
//! 3. being CHECKED against Agave: `tests::agave_golden_*` rebuild the two shreds whose bytes
//!    Agave's own tests hard-code (`ledger/src/shred.rs` `test_serde_compat_shred_data`,
//!    `test_serde_compat_shred_data_empty`) and compare byte for byte.  A data shred's Merkle
//!    proof covers the other 63 leaves of its set and its signature covers the root, so equal
//!    bytes on one shred mean the whole set — padding shreds, Reed-Solomon coding shreds, coding
//!    headers, tree, signature — is what Agave built from the same input.
//!
//! Source [doc]: Agave `ledger/src/shred/merkle.rs` `make_shreds_from_data`, `shred_fec_set`,
//! `make_shreds_data`, `make_shreds_code_header_only`, `finish_erasure_batch` at master `ffa314a`.

use reed_solomon_erasure::galois_8::ReedSolomon;
use solana_keypair::Keypair;
use solana_signer::Signer;

use super::wire::{
    self, CODE_HEADERS, CODE_PAYLOAD, CODE_PER_FEC, DATA_HEADERS, DATA_PAYLOAD, DATA_PER_FEC, FLAG_DATA_COMPLETE, FLAG_LAST_IN_SLOT, FLAG_TICK_MASK, PROOF_ENTRIES, SHREDS_PER_FEC, SIZE_OF_MERKLE_ROOT,
    SIZE_OF_SIGNATURE,
};

/// The fields every shred of a slot shares.
#[derive(Debug, Clone, Copy)]
pub struct SlotParams {
    pub slot: u64,
    pub parent_slot: u64,
    pub shred_version: u16,
    pub reference_tick: u8,
}

/// How a leader lays one batch out over erasure sets.  The three differ only in where the
/// padding goes, and all three are on mainnet or about to be (2026-10-03: Agave 4.3 and its Jito
/// / BAM / Harmonic builds 84% of stake, Firedancer and Frankendancer 15.5%), so the deshredder
/// is tested against each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Agave 4.4 and master (`merkle.rs` `make_shreds_from_data` at `ffa314a`): full sets, then
    /// one padded final set — short and empty data shreds only at the END of a batch.
    Agave44,
    /// Agave 4.3 (`v4.3` `f1d3533`): as above for every batch but a slot's last.  There the
    /// final 28,768 bytes go into one FULL resigned set and what is before them into plain sets
    /// whose last one is padded — short and empty data shreds in the MIDDLE of the batch.
    Agave43,
    /// Firedancer v26.09 (`fd_shred_tile.c`): the batch is zero-padded to whole erasure sets, so
    /// every data shred is full and the padding is zero BYTES behind the last entry; every set of
    /// a slot's last batch is resigned.
    Firedancer,
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Agave44, Layout::Agave43, Layout::Firedancer];
}

/// The shreds of one batch (one `Vec<Entry>` or one marker), in the order a leader lists them:
/// per erasure set its 32 data shreds, then its 32 coding shreds.
#[derive(Debug, Clone)]
pub struct Batch {
    pub shreds: Vec<Vec<u8>>,
    /// the Merkle root of the batch's last erasure set: the next batch chains to it
    pub last_root: [u8; 32],
    /// data shreds made (the next batch's first index is `first_index + n_data`)
    pub n_data: u32,
}

/// The erasure sets of a batch under a layout: per set `(resigned, its bytes)`.
fn plan(layout: Layout, data: &[u8], is_last_in_slot: bool) -> Vec<(bool, Vec<u8>)> {
    let total = DATA_PER_FEC * wire::capacity(true, true, false, PROOF_ENTRIES).expect("capacity");
    let total_signed = DATA_PER_FEC * wire::capacity(true, true, true, PROOF_ENTRIES).expect("capacity");
    let mut sets: Vec<(bool, Vec<u8>)> = Vec::new();
    match layout {
        Layout::Agave44 => {
            // "Data is split into full FEC sets, with the remainder going into a final, padded,
            // FEC set": the final set is the resigned one when the batch ends the slot
            let last_total = if is_last_in_slot { total_signed } else { total };
            let mut data = data;
            while data.len() > last_total {
                // too short to fill a plain set yet too long for the final resigned one: a full
                // resigned set
                let (resigned, t) = if data.len() > total { (false, total) } else { (true, total_signed) };
                let (chunk, rest) = data.split_at(t);
                sets.push((resigned, chunk.to_vec()));
                data = rest;
            }
            sets.push((is_last_in_slot, data.to_vec()));
        }
        Layout::Agave43 => {
            // "Reserve at least one signed batch (may be empty) at the end": the last 28,768
            // bytes of a slot's last batch are the resigned set, everything before is plain
            let (mut unsigned, signed): (&[u8], &[u8]) = if !is_last_in_slot {
                (data, &[])
            } else if data.len() > total_signed {
                data.split_at(data.len() - total_signed)
            } else {
                (&[], data)
            };
            while unsigned.len() >= total {
                let (chunk, rest) = unsigned.split_at(total);
                sets.push((false, chunk.to_vec()));
                unsigned = rest;
            }
            if !unsigned.is_empty() || (sets.is_empty() && !is_last_in_slot) {
                sets.push((false, unsigned.to_vec()));
            }
            if !signed.is_empty() || (sets.is_empty() && is_last_in_slot) {
                sets.push((true, signed.to_vec()));
            }
        }
        Layout::Firedancer => {
            // `batch_sz_padded = load_for_32_shreds * ceil(batch_sz / load_for_32_shreds)`, zeros
            let load = if is_last_in_slot { total_signed } else { total };
            let mut padded = data.to_vec();
            padded.resize(load * data.len().div_ceil(load).max(1), 0);
            for chunk in padded.chunks(load) {
                sets.push((is_last_in_slot, chunk.to_vec()));
            }
        }
    }
    sets
}

/// Shreds `data` (a serialized batch) starting at data index `next_index` (a multiple of 32; the
/// coding indexes run in step).  `chained_root` is the Merkle root of the previous erasure set
/// (the parent slot's last set for the slot's first batch).
pub fn make_batch(keypair: &Keypair, rs: &ReedSolomon, p: &SlotParams, chained_root: [u8; 32], data: &[u8], is_last_in_slot: bool, next_index: u32) -> Batch {
    make_batch_as(Layout::Agave44, keypair, rs, p, chained_root, data, is_last_in_slot, next_index)
}

/// `make_batch` under a named layout.
#[allow(clippy::too_many_arguments)]
pub fn make_batch_as(layout: Layout, keypair: &Keypair, rs: &ReedSolomon, p: &SlotParams, chained_root: [u8; 32], data: &[u8], is_last_in_slot: bool, next_index: u32) -> Batch {
    assert!(next_index.is_multiple_of(DATA_PER_FEC as u32), "a batch starts on an erasure-set boundary");
    let sets = plan(layout, data, is_last_in_slot);
    let parent_offset = u16::try_from(p.slot - p.parent_slot).expect("parent within 65535 slots");
    let tick_flags = p.reference_tick.min(FLAG_TICK_MASK);
    let n_sets = sets.len();
    let mut shreds = Vec::with_capacity(SHREDS_PER_FEC * n_sets);
    let mut chained = chained_root;
    let mut index = next_index;
    for (k, (resigned, chunk)) in sets.into_iter().enumerate() {
        let c = wire::capacity(true, true, resigned, PROOF_ENTRIES).expect("capacity");
        assert!(chunk.len() <= DATA_PER_FEC * c, "a set holds at most 32 shreds of data");
        let fec_set_index = index;
        let mut set: Vec<Vec<u8>> = Vec::with_capacity(SHREDS_PER_FEC);
        // 32 data shreds: the chunk in pieces of `c`, then empty ones as padding
        let mut pieces = chunk.chunks(c);
        for i in 0..DATA_PER_FEC as u32 {
            let piece = pieces.next().unwrap_or(&[]);
            let mut s = vec![0u8; DATA_PAYLOAD];
            write_common(&mut s, wire::variant_byte(true, true, resigned, PROOF_ENTRIES), p, fec_set_index + i, fec_set_index);
            s[83..85].copy_from_slice(&parent_offset.to_le_bytes());
            // only the very last data shred of the batch carries a completion flag
            let last_of_batch = k == n_sets - 1 && i == DATA_PER_FEC as u32 - 1;
            s[85] = tick_flags | if !last_of_batch { 0 } else if is_last_in_slot { FLAG_LAST_IN_SLOT } else { FLAG_DATA_COMPLETE };
            s[86..88].copy_from_slice(&((DATA_HEADERS + piece.len()) as u16).to_le_bytes());
            s[DATA_HEADERS..DATA_HEADERS + piece.len()].copy_from_slice(piece);
            set.push(s);
        }
        // 32 coding shreds: headers now, the erasure code below
        for pos in 0..CODE_PER_FEC as u32 {
            let mut s = vec![0u8; CODE_PAYLOAD];
            write_common(&mut s, wire::variant_byte(false, true, resigned, PROOF_ENTRIES), p, fec_set_index + pos, fec_set_index);
            s[83..85].copy_from_slice(&(DATA_PER_FEC as u16).to_le_bytes());
            s[85..87].copy_from_slice(&(CODE_PER_FEC as u16).to_le_bytes());
            s[87..89].copy_from_slice(&(pos as u16).to_le_bytes());
            set.push(s);
        }
        chained = finish_set(keypair, rs, &mut set, chained, resigned);
        shreds.extend(set);
        index += DATA_PER_FEC as u32;
    }
    Batch { shreds, last_root: chained, n_data: index - next_index }
}

fn write_common(s: &mut [u8], variant: u8, p: &SlotParams, index: u32, fec_set_index: u32) {
    s[wire::OFF_VARIANT] = variant;
    s[wire::OFF_SLOT..wire::OFF_SLOT + 8].copy_from_slice(&p.slot.to_le_bytes());
    s[wire::OFF_INDEX..wire::OFF_INDEX + 4].copy_from_slice(&index.to_le_bytes());
    s[wire::OFF_VERSION..wire::OFF_VERSION + 2].copy_from_slice(&p.shred_version.to_le_bytes());
    s[wire::OFF_FEC_SET_INDEX..wire::OFF_FEC_SET_INDEX + 4].copy_from_slice(&fec_set_index.to_le_bytes());
}

/// `finish_erasure_batch`: the erasure code over the 32 data shards, then `seal_set`.
/// Returns the root.
fn finish_set(keypair: &Keypair, rs: &ReedSolomon, set: &mut [Vec<u8>], chained_root: [u8; 32], resigned: bool) -> [u8; 32] {
    let shard_len = wire::shard_len(true, resigned, PROOF_ENTRIES).expect("shard length");
    let data_shards: Vec<Vec<u8>> = set[..DATA_PER_FEC].iter().map(|s| s[SIZE_OF_SIGNATURE..SIZE_OF_SIGNATURE + shard_len].to_vec()).collect();
    let mut parity: Vec<Vec<u8>> = vec![vec![0u8; shard_len]; CODE_PER_FEC];
    rs.encode_sep(&data_shards, &mut parity).expect("32:32 encode");
    for (s, par) in set[DATA_PER_FEC..].iter_mut().zip(parity.iter()) {
        s[CODE_HEADERS..CODE_HEADERS + shard_len].copy_from_slice(par);
    }
    seal_set(keypair, set, chained_root, resigned)
}

/// The second half of `finish_erasure_batch`, on 64 shreds whose headers and erasure-coded
/// slices are final: the chained root into every shred, the Merkle tree over all of them, the
/// leader's signature over its root, and each shred's proof.  Returns the root.  Public so a
/// test can seal a set whose coding shreds do NOT match its data (what a leader that lies would
/// send) and see the recovery refuse it.
pub fn seal_set(keypair: &Keypair, set: &mut [Vec<u8>], chained_root: [u8; 32], resigned: bool) -> [u8; 32] {
    assert_eq!(set.len(), SHREDS_PER_FEC);
    let shard_len = wire::shard_len(true, resigned, PROOF_ENTRIES).expect("shard length");
    // the chained root sits right behind the erasure-coded slice on both kinds
    for (i, s) in set.iter_mut().enumerate() {
        let off = if i < DATA_PER_FEC { SIZE_OF_SIGNATURE + shard_len } else { CODE_HEADERS + shard_len };
        s[off..off + SIZE_OF_MERKLE_ROOT].copy_from_slice(&chained_root);
    }
    let leaves: Vec<[u8; 32]> = set
        .iter()
        .map(|s| {
            let (h, payload) = wire::parse(s).expect("a shred this encoder wrote parses");
            wire::leaf_hash(&h, payload).expect("leaf")
        })
        .collect();
    let nodes = wire::merkle_tree(&leaves);
    let root = *nodes.last().expect("a tree has a root");
    let signature = keypair.sign_message(&root);
    for (i, s) in set.iter_mut().enumerate() {
        let proof = wire::merkle_proof(&nodes, i, SHREDS_PER_FEC);
        let off = (if i < DATA_PER_FEC { SIZE_OF_SIGNATURE + shard_len } else { CODE_HEADERS + shard_len }) + SIZE_OF_MERKLE_ROOT;
        s[off..off + proof.len()].copy_from_slice(&proof);
        s[..SIZE_OF_SIGNATURE].copy_from_slice(signature.as_ref());
    }
    root
}

#[cfg(test)]
mod tests {
    use super::super::fec::reed_solomon;
    use super::*;

    /// Agave's golden vectors and the inputs its tests derive them from, written to
    /// `tests/fixtures/agave_shred_golden.json` on 2026-10-03: the payloads are the base58
    /// strings of `ledger/src/shred.rs` (master `ffa314a`); `seed` and `data` are the first 32
    /// and the next 4,096 bytes of `ChaChaRng::from_seed([1; 32])`, which is how those tests
    /// make their keypair and their data.
    fn golden() -> serde_json::Value {
        serde_json::from_str(include_str!("../../../tests/fixtures/agave_shred_golden.json")).expect("fixture")
    }

    fn hex(v: &serde_json::Value) -> Vec<u8> {
        let s = v.as_str().expect("hex string");
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
    }

    fn keypair(g: &serde_json::Value) -> Keypair {
        let seed: [u8; 32] = hex(&g["seed"]).try_into().expect("32 bytes");
        Keypair::new_from_array(seed)
    }

    const SLOT: u64 = 142_076_266;

    #[test]
    fn agave_golden_data_shred_is_reproduced_byte_for_byte() {
        // `Shredder::new(slot, slot - 1, 0, 42)` · `make_shreds_from_data_slice(&keypair, &data,
        // false, Hash::default(), 64, 64, …)` · the first shred
        let g = golden();
        let kp = keypair(&g);
        let data = hex(&g["data"]);
        assert_eq!(data.len(), 4096);
        let want = bs58::decode(g["data_shred_b58"].as_str().unwrap()).into_vec().expect("base58");
        assert_eq!(want.len(), DATA_PAYLOAD);
        let p = SlotParams { slot: SLOT, parent_slot: SLOT - 1, shred_version: 42, reference_tick: 0 };
        let batch = make_batch(&kp, &reed_solomon(), &p, [0; 32], &data, false, 64);
        assert_eq!(batch.shreds.len(), 64, "4,096 bytes are one padded erasure set");
        assert_eq!(batch.n_data, 32);
        assert_eq!(batch.shreds[0], want, "the first data shred is Agave's, byte for byte");
        // what that equality carries: the fields, the data, and a signature the leader's key made
        let (h, payload) = wire::parse(&batch.shreds[0]).expect("parse");
        assert_eq!((h.slot, h.index, h.fec_set_index, h.version, h.parent_offset, h.flags, h.size), (SLOT, 64, 64, 42, 1, 0, 1051));
        assert_eq!(wire::data_of(&h, payload), &data[..963]);
        let (root, _) = wire::merkle_root(&h, payload).expect("root");
        assert!(wire::verify_root(&payload[..64], &kp.pubkey().to_bytes(), &root));
        assert_eq!(root, batch.last_root);
        // 4,096 = 4 × 963 + 244: five data-carrying shreds, 27 empty, the flag on the last
        let sizes: Vec<u16> = batch.shreds[..32].iter().map(|s| wire::parse(s).unwrap().0.size).collect();
        assert_eq!(&sizes[..6], &[1051, 1051, 1051, 1051, 88 + 244, 88]);
        assert!(sizes[5..].iter().all(|s| *s == 88));
        let flags: Vec<u8> = batch.shreds[..32].iter().map(|s| wire::parse(s).unwrap().0.flags).collect();
        assert!(flags[..31].iter().all(|f| *f == 0) && flags[31] == FLAG_DATA_COMPLETE);
    }

    #[test]
    fn agave_golden_last_in_slot_shred_is_reproduced_byte_for_byte() {
        // `Shredder::single_shred_for_tests(slot, &keypair)`: entries `[]` (eight zero bytes),
        // last in slot, indexes from 0, and the LAST data shred of the set is the one kept
        let g = golden();
        let kp = keypair(&g);
        let want = bs58::decode(g["empty_shred_b58"].as_str().unwrap()).into_vec().expect("base58");
        let p = SlotParams { slot: SLOT, parent_slot: SLOT - 1, shred_version: 42, reference_tick: 0 };
        let batch = make_batch(&kp, &reed_solomon(), &p, [0; 32], &0u64.to_le_bytes(), true, 0);
        assert_eq!(batch.shreds.len(), 64);
        assert_eq!(batch.shreds[31], want, "the resigned, last-in-slot data shred is Agave's, byte for byte");
        let (h, payload) = wire::parse(&batch.shreds[31]).expect("parse");
        assert!(h.resigned && h.last_in_slot() && h.data_complete());
        assert_eq!((h.index, h.fec_set_index, h.size, h.flags), (31, 0, 88, FLAG_LAST_IN_SLOT));
        assert_eq!(h.capacity(), Some(899));
        let (root, _) = wire::merkle_root(&h, payload).expect("root");
        assert!(wire::verify_root(&payload[..64], &kp.pubkey().to_bytes(), &root));
        // the retransmitter signature is left zero by the leader
        assert!(payload[DATA_PAYLOAD - 64..].iter().all(|b| *b == 0));
        // the first shred of that set carries the eight bytes
        assert_eq!(wire::parse(&batch.shreds[0]).unwrap().0.size, 96);
    }

    #[test]
    fn the_three_layouts_put_the_padding_where_their_clients_do() {
        let kp = Keypair::new_from_array([7; 32]);
        let rs = reed_solomon();
        let p = SlotParams { slot: 77, parent_slot: 76, shred_version: 50_093, reference_tick: 0 };
        // per data shred of a batch: (resigned, data bytes, flags)
        let shape = |layout: Layout, len: usize, last: bool| -> Vec<(bool, usize, u8)> {
            let data: Vec<u8> = (0..len).map(|i| (i % 250) as u8 + 1).collect();
            let b = make_batch_as(layout, &kp, &rs, &p, [0; 32], &data, last, 0);
            let mut joined = Vec::new();
            let mut out = Vec::new();
            for s in &b.shreds {
                let (h, payload) = wire::parse(s).expect("parse");
                if h.is_data {
                    joined.extend_from_slice(wire::data_of(&h, payload));
                    out.push((h.resigned, h.size as usize - DATA_HEADERS, h.flags));
                }
            }
            // whatever the layout: the data shreds in order carry the batch, then at most zeros
            assert_eq!(&joined[..len], &data[..], "{layout:?}");
            assert!(joined[len..].iter().all(|b| *b == 0), "{layout:?}: only zero padding behind the batch");
            out
        };
        // a batch that does not end the slot, 40,000 bytes: one full set and 9,184 bytes more
        for layout in [Layout::Agave44, Layout::Agave43] {
            let s = shape(layout, 40_000, false);
            assert_eq!(s.len(), 64);
            assert!(s[..32].iter().all(|x| *x == (false, 963, 0)));
            // 9,184 = 9 × 963 + 517: nine full shreds, a short one, 22 empty; the flag on the last
            assert!(s[32..41].iter().all(|x| x.1 == 963));
            assert_eq!(s[41].1, 517);
            assert!(s[42..].iter().all(|x| x.1 == 0));
            assert_eq!(s[63].2, FLAG_DATA_COMPLETE);
        }
        let s = shape(Layout::Firedancer, 40_000, false);
        assert!(s.iter().all(|x| x.1 == 963), "Firedancer: every data shred is full, the padding is zero bytes inside");
        assert_eq!(s[63].2, FLAG_DATA_COMPLETE);

        // the slot's last batch, 40,000 bytes.  Agave 4.4: a full plain set, then a padded
        // resigned one.  Agave 4.3: a PADDED plain set (11,232 bytes), then a FULL resigned set —
        // empty shreds in the middle of the batch.  Firedancer: two resigned sets, zero padded.
        let s = shape(Layout::Agave44, 40_000, true);
        assert!(s[..32].iter().all(|x| *x == (false, 963, 0)));
        assert!(s[32..].iter().all(|x| x.0), "the final set is resigned");
        assert_eq!(s[32..].iter().map(|x| x.1).sum::<usize>(), 40_000 - 30_816);
        assert_eq!(s[63].2, FLAG_LAST_IN_SLOT);
        let s = shape(Layout::Agave43, 40_000, true);
        assert!(s[..32].iter().all(|x| !x.0));
        assert_eq!(s[..32].iter().map(|x| x.1).sum::<usize>(), 40_000 - 28_768, "what is before the last 28,768 bytes");
        assert!(s[12..32].iter().all(|x| x.1 == 0), "empty data shreds in the middle of the batch");
        assert!(s[..32].iter().all(|x| x.2 == 0), "and no completion flag on that set");
        assert!(s[32..].iter().all(|x| *x == (true, 899, x.2)), "then a full resigned set");
        assert_eq!(s[63].2, FLAG_LAST_IN_SLOT);
        let s = shape(Layout::Firedancer, 40_000, true);
        assert_eq!(s.len(), 64);
        assert!(s.iter().all(|x| x.0 && x.1 == 899));
        assert_eq!(s[63].2, FLAG_LAST_IN_SLOT);
        // a small last batch is one resigned set everywhere
        for layout in Layout::ALL {
            let s = shape(layout, 5_000, true);
            assert_eq!(s.len(), 32, "{layout:?}");
            assert!(s.iter().all(|x| x.0), "{layout:?}");
        }
    }

    #[test]
    fn every_shred_of_a_batch_proves_into_one_signed_root_per_set() {
        let kp = Keypair::new_from_array([7; 32]);
        let leader = kp.pubkey().to_bytes();
        let p = SlotParams { slot: 1_000, parent_slot: 998, shred_version: 50_093, reference_tick: 9 };
        // 70,000 bytes: two full plain sets (30,816 each) and a padded third
        let data: Vec<u8> = (0..70_000u32).map(|i| (i * 31 % 251) as u8).collect();
        for last in [false, true] {
            let batch = make_batch(&kp, &reed_solomon(), &p, [3; 32], &data, last, 96);
            assert_eq!(batch.shreds.len(), 3 * 64);
            let mut roots = Vec::new();
            let mut joined = Vec::new();
            for (i, s) in batch.shreds.iter().enumerate() {
                let (h, payload) = wire::parse(s).unwrap_or_else(|e| panic!("shred {i}: {e:?}"));
                let (root, _) = wire::merkle_root(&h, payload).expect("root");
                assert!(wire::verify_root(&payload[..64], &leader, &root), "shred {i} verifies");
                assert_eq!(h.fec_set_index, 96 + 32 * (i as u32 / 64));
                if i % 64 == 0 {
                    roots.push(root);
                }
                assert_eq!(root, roots[i / 64], "one root per set");
                if h.is_data {
                    assert_eq!(h.parent_offset, 2);
                    assert_eq!(h.flags & FLAG_TICK_MASK, 9);
                    joined.extend_from_slice(wire::data_of(&h, payload));
                }
                // the final set of a slot is the resigned kind, the others are not
                assert_eq!(h.resigned, last && i >= 128, "shred {i}");
            }
            assert_eq!(joined, data, "the data shreds carry the batch, in order");
            assert_eq!(batch.last_root, roots[2]);
            // each set chains to the root before it
            for (k, root) in roots.iter().enumerate().skip(1) {
                let (h, payload) = wire::parse(&batch.shreds[64 * k]).unwrap();
                let off = DATA_HEADERS + h.capacity().unwrap();
                assert_eq!(&payload[off..off + 32], &roots[k - 1][..], "set {k} chains to set {}", k - 1);
                assert_ne!(root, &roots[k - 1]);
            }
        }
    }
}
