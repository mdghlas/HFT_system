//! The shred wire layout: header fields, the data region, the Merkle proof and the leader's
//! signature (2026-10-03, DECISIONS 91).
//!
//! Source [doc, external]: Agave `ledger/src/shred.rs`, `shred/merkle.rs`, `shred/merkle_tree.rs`,
//! `shred/wire.rs`, `shred/filter.rs` at master `ffa314a` (4.5.0-alpha.1, read 2026-10-03).
//! [measured]: the two payloads of Agave's own tests `test_serde_compat_shred_data` and
//! `test_serde_compat_shred_data_empty` parse to the documented fields here, their Merkle root
//! computed from the proof is the message their signature signs, and the encoder in `encode.rs`
//! reproduces both byte for byte (`tests::agave_golden_*`).
//!
//! ```text
//! data shred, 1203 bytes                          coding shred, 1228 bytes
//!   0..64   signature (leader, over the root)       0..64   signature
//!  64       variant                                 64      variant
//!  65..73   slot u64 LE                             65..73  slot
//!  73..77   index u32 LE                            73..77  index
//!  77..79   shred version u16 LE                    77..79  shred version
//!  79..83   fec_set_index u32 LE                    79..83  fec_set_index
//!  83..85   parent_offset u16 LE                    83..85  num_data_shreds u16 LE
//!  85       flags                                   85..87  num_coding_shreds u16 LE
//!  86..88   size u16 LE (headers + data)            87..89  position u16 LE
//!  88..     data, zero padded to `capacity`         89..    erasure shard (`capacity` bytes)
//!  then [chained merkle root 32] ‖ proof (20 × proof_size) ‖ [retransmitter signature 64]
//! ```
//! The erasure-coded slice of a data shred is `64 .. 88 + capacity`; of a coding shred
//! `89 .. 89 + capacity`.  The Merkle leaf is `sha256(LEAF_PREFIX ‖ payload[64 .. proof_offset])`.

use sha2::{Digest, Sha256};

pub const SIZE_OF_SIGNATURE: usize = 64;
pub const OFF_VARIANT: usize = 64;
pub const OFF_SLOT: usize = 65;
pub const OFF_INDEX: usize = 73;
pub const OFF_VERSION: usize = 77;
pub const OFF_FEC_SET_INDEX: usize = 79;
/// common header (83) + `parent_offset u16 ‖ flags u8 ‖ size u16`
pub const DATA_HEADERS: usize = 88;
/// common header (83) + `num_data u16 ‖ num_coding u16 ‖ position u16`
pub const CODE_HEADERS: usize = 89;
pub const DATA_PAYLOAD: usize = 1203;
pub const CODE_PAYLOAD: usize = 1228;
pub const SIZE_OF_MERKLE_ROOT: usize = 32;
pub const SIZE_OF_PROOF_ENTRY: usize = 20;
/// Every erasure set is 32 data + 32 coding shreds (SIMD-0317; Agave's ingest filter drops
/// anything else — `filter.rs` `check_fixed_fec_set`, `erasure_config.is_fixed()`), so a set has
/// 64 Merkle leaves and every proof has 6 entries.
pub const DATA_PER_FEC: usize = 32;
pub const CODE_PER_FEC: usize = 32;
pub const SHREDS_PER_FEC: usize = DATA_PER_FEC + CODE_PER_FEC;
pub const PROOF_ENTRIES: u8 = 6;
/// Agave `MAX_DATA_SHREDS_PER_SLOT` / `MAX_CODE_SHREDS_PER_SLOT`.
pub const MAX_SHREDS_PER_SLOT: u32 = 32_768;

/// `ShredFlags`: the low six bits are the reference tick.
pub const FLAG_TICK_MASK: u8 = 0b0011_1111;
pub const FLAG_DATA_COMPLETE: u8 = 0b0100_0000;
/// also implies `DATA_COMPLETE`
pub const FLAG_LAST_IN_SLOT: u8 = 0b1100_0000;

pub const MERKLE_HASH_PREFIX_LEAF: &[u8] = b"\x00SOLANA_MERKLE_SHREDS_LEAF";
pub const MERKLE_HASH_PREFIX_NODE: &[u8] = b"\x01SOLANA_MERKLE_SHREDS_NODE";

/// Why a datagram is not a shred this decoder reads (each has its own counter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShredError {
    /// shorter than the payload size of its type
    Short,
    /// the variant byte is not a Merkle shred (legacy shreds left mainnet in 2024)
    Variant,
    /// a proof size other than 6: not a 32:32 erasure set
    ProofSize,
    /// `fec_set_index` is not a multiple of 32, or the index is outside its set
    FecAlign,
    /// an index past the per-slot bound
    Index,
    /// `LAST_IN_SLOT` without `DATA_COMPLETE`, or a completion flag off the set's last shred
    Flags,
    /// `size` outside `88 ..= 88 + capacity`
    DataSize,
    /// a coding header that is not 32:32, or a position past the set
    Erasure,
}

impl ShredError {
    pub const ALL: [ShredError; 8] =
        [ShredError::Short, ShredError::Variant, ShredError::ProofSize, ShredError::FecAlign, ShredError::Index, ShredError::Flags, ShredError::DataSize, ShredError::Erasure];

    pub const fn label(self) -> &'static str {
        match self {
            ShredError::Short => "short",
            ShredError::Variant => "variant",
            ShredError::ProofSize => "proof_size",
            ShredError::FecAlign => "fec_align",
            ShredError::Index => "index",
            ShredError::Flags => "flags",
            ShredError::DataSize => "data_size",
            ShredError::Erasure => "erasure",
        }
    }
}

/// The parsed headers of one shred.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShredHdr {
    pub is_data: bool,
    /// the previous erasure set's Merkle root sits between the data and the proof
    pub chained: bool,
    /// a retransmitter signature (64 bytes) trails the proof: the slot's last erasure set(s)
    pub resigned: bool,
    pub proof_size: u8,
    pub slot: u64,
    /// data shreds: the data index; coding shreds: the coding index (both run in step, 32 a set)
    pub index: u32,
    pub version: u16,
    pub fec_set_index: u32,
    /// data only
    pub parent_offset: u16,
    pub flags: u8,
    pub size: u16,
    /// coding only
    pub num_data: u16,
    pub num_coding: u16,
    pub position: u16,
}

/// The variant byte: `(is_data, chained, resigned, proof_size)`.
pub const fn variant_of(byte: u8) -> Option<(bool, bool, bool, u8)> {
    let proof = byte & 0x0F;
    match byte & 0xF0 {
        0x40 => Some((false, false, false, proof)),
        0x60 => Some((false, true, false, proof)),
        0x70 => Some((false, true, true, proof)),
        0x80 => Some((true, false, false, proof)),
        0x90 => Some((true, true, false, proof)),
        0xB0 => Some((true, true, true, proof)),
        // 0xA5 / 0x5A are the legacy shreds; everything else was never a variant
        _ => None,
    }
}

/// The variant byte of a shred kind (the encoder and the recovery stub).
pub const fn variant_byte(is_data: bool, chained: bool, resigned: bool, proof_size: u8) -> u8 {
    let hi = match (is_data, chained, resigned) {
        (false, false, _) => 0x40,
        (false, true, false) => 0x60,
        (false, true, true) => 0x70,
        (true, false, _) => 0x80,
        (true, true, false) => 0x90,
        (true, true, true) => 0xB0,
    };
    hi | (proof_size & 0x0F)
}

impl ShredHdr {
    pub const fn headers(&self) -> usize {
        if self.is_data {
            DATA_HEADERS
        } else {
            CODE_HEADERS
        }
    }

    pub const fn payload_len(&self) -> usize {
        if self.is_data {
            DATA_PAYLOAD
        } else {
            CODE_PAYLOAD
        }
    }

    /// Data shreds: the most ledger bytes one shred carries.  Coding shreds: the erasure shard
    /// length.  `None` when the proof does not fit (never for proof size 6).
    pub const fn capacity(&self) -> Option<usize> {
        capacity(self.is_data, self.chained, self.resigned, self.proof_size)
    }

    /// Where the Merkle proof starts.
    pub const fn proof_offset(&self) -> Option<usize> {
        match self.capacity() {
            Some(c) => Some(self.headers() + c + if self.chained { SIZE_OF_MERKLE_ROOT } else { 0 }),
            None => None,
        }
    }

    /// The shred's leaf position in its erasure set's Merkle tree, which is also its Reed-Solomon
    /// shard index: data `index − fec_set_index`, coding `num_data + position`.
    pub const fn shard_index(&self) -> usize {
        if self.is_data {
            (self.index - self.fec_set_index) as usize
        } else {
            self.num_data as usize + self.position as usize
        }
    }

    pub const fn data_complete(&self) -> bool {
        self.is_data && self.flags & FLAG_DATA_COMPLETE != 0
    }

    pub const fn last_in_slot(&self) -> bool {
        self.is_data && self.flags & FLAG_LAST_IN_SLOT == FLAG_LAST_IN_SLOT
    }
}

/// `capacity` for a shred kind (Agave `impl_merkle_shred!` `capacity`).
pub const fn capacity(is_data: bool, chained: bool, resigned: bool, proof_size: u8) -> Option<usize> {
    let (payload, headers) = if is_data { (DATA_PAYLOAD, DATA_HEADERS) } else { (CODE_PAYLOAD, CODE_HEADERS) };
    let tail = (if chained { SIZE_OF_MERKLE_ROOT } else { 0 }) + proof_size as usize * SIZE_OF_PROOF_ENTRY + if resigned { SIZE_OF_SIGNATURE } else { 0 };
    payload.checked_sub(headers + tail)
}

/// The erasure shard length of a set (the same for its data and coding shreds).
pub const fn shard_len(chained: bool, resigned: bool, proof_size: u8) -> Option<usize> {
    capacity(false, chained, resigned, proof_size)
}

#[inline]
fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

#[inline]
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

#[inline]
fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

/// Parses one datagram into its headers and its payload, truncated to the payload size of its
/// type (a repair response carries a 4-byte nonce behind the shred; Agave truncates the same
/// way).  The checks are the ones every validator applies before it stores or retransmits a
/// shred (`filter.rs` `should_discard_shred`, `shred_data::sanitize`, `shred_code::sanitize`), so
/// a datagram refused here is one the cluster would have refused too.
pub fn parse(packet: &[u8]) -> Result<(ShredHdr, &[u8]), ShredError> {
    if packet.len() < DATA_HEADERS + 1 {
        return Err(ShredError::Short);
    }
    let (is_data, chained, resigned, proof_size) = variant_of(packet[OFF_VARIANT]).ok_or(ShredError::Variant)?;
    let want = if is_data { DATA_PAYLOAD } else { CODE_PAYLOAD };
    if packet.len() < want {
        return Err(ShredError::Short);
    }
    let payload = &packet[..want];
    if proof_size != PROOF_ENTRIES {
        return Err(ShredError::ProofSize);
    }
    let mut h = ShredHdr {
        is_data,
        chained,
        resigned,
        proof_size,
        slot: u64_at(payload, OFF_SLOT),
        index: u32_at(payload, OFF_INDEX),
        version: u16_at(payload, OFF_VERSION),
        fec_set_index: u32_at(payload, OFF_FEC_SET_INDEX),
        parent_offset: 0,
        flags: 0,
        size: 0,
        num_data: 0,
        num_coding: 0,
        position: 0,
    };
    if h.index >= MAX_SHREDS_PER_SLOT {
        return Err(ShredError::Index);
    }
    // `check_fixed_fec_set`, applied to data and coding indexes alike
    if !h.fec_set_index.is_multiple_of(DATA_PER_FEC as u32) || h.index < h.fec_set_index || h.index - h.fec_set_index >= DATA_PER_FEC as u32 {
        return Err(ShredError::FecAlign);
    }
    let cap = h.capacity().ok_or(ShredError::ProofSize)?;
    if is_data {
        h.parent_offset = u16_at(payload, 83);
        h.flags = payload[85];
        h.size = u16_at(payload, 86);
        // LAST_IN_SLOT is the two top bits; the upper one alone is not a flag
        if h.flags & FLAG_LAST_IN_SLOT == 0b1000_0000 {
            return Err(ShredError::Flags);
        }
        // a batch (and a slot) ends on its erasure set's last data shred, nowhere else
        if h.flags & FLAG_DATA_COMPLETE != 0 && h.index - h.fec_set_index != DATA_PER_FEC as u32 - 1 {
            return Err(ShredError::Flags);
        }
        let size = h.size as usize;
        if !(DATA_HEADERS..=DATA_HEADERS + cap).contains(&size) {
            return Err(ShredError::DataSize);
        }
    } else {
        h.num_data = u16_at(payload, 83);
        h.num_coding = u16_at(payload, 85);
        h.position = u16_at(payload, 87);
        if h.num_data as usize != DATA_PER_FEC || h.num_coding as usize != CODE_PER_FEC || h.position as usize >= CODE_PER_FEC {
            return Err(ShredError::Erasure);
        }
    }
    Ok((h, payload))
}

/// The ledger bytes of a data shred: `payload[88 .. size]`.
#[inline]
pub fn data_of<'a>(h: &ShredHdr, payload: &'a [u8]) -> &'a [u8] {
    &payload[DATA_HEADERS..h.size as usize]
}

/// The erasure-coded slice of a shred (`None` only for a proof size that does not fit).
#[inline]
pub fn shard_of<'a>(h: &ShredHdr, payload: &'a [u8]) -> Option<&'a [u8]> {
    let cap = h.capacity()?;
    if h.is_data {
        payload.get(SIZE_OF_SIGNATURE..DATA_HEADERS + cap)
    } else {
        payload.get(CODE_HEADERS..CODE_HEADERS + cap)
    }
}

/// `sha256(prefix ‖ parts…)`.
#[inline]
fn hashv(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}

/// The Merkle leaf of a shred: everything behind the signature and before the proof.
#[inline]
pub fn leaf_hash(h: &ShredHdr, payload: &[u8]) -> Option<[u8; 32]> {
    let end = h.proof_offset()?;
    Some(hashv(&[MERKLE_HASH_PREFIX_LEAF, payload.get(SIZE_OF_SIGNATURE..end)?]))
}

/// A parent node: the two children are truncated to 20 bytes each.
#[inline]
pub fn join_nodes(left: &[u8], right: &[u8]) -> [u8; 32] {
    hashv(&[MERKLE_HASH_PREFIX_NODE, &left[..SIZE_OF_PROOF_ENTRY], &right[..SIZE_OF_PROOF_ENTRY]])
}

/// Walks a proof from a leaf to the root (Agave `get_merkle_root`): at each level the index's
/// low bit says which side the node is on.  `None` when the proof is too short for the index.
pub fn root_from_proof(leaf: [u8; 32], mut index: usize, proof: &[u8]) -> Option<[u8; 32]> {
    if !proof.len().is_multiple_of(SIZE_OF_PROOF_ENTRY) {
        return None;
    }
    let mut node = leaf;
    for other in proof.chunks_exact(SIZE_OF_PROOF_ENTRY) {
        node = if index.is_multiple_of(2) { join_nodes(&node, other) } else { join_nodes(other, &node) };
        index >>= 1;
    }
    (index == 0).then_some(node)
}

/// The Merkle root a shred's own proof leads to, and its leaf.
pub fn merkle_root(h: &ShredHdr, payload: &[u8]) -> Option<([u8; 32], [u8; 32])> {
    let off = h.proof_offset()?;
    let proof = payload.get(off..off + h.proof_size as usize * SIZE_OF_PROOF_ENTRY)?;
    let leaf = leaf_hash(h, payload)?;
    Some((root_from_proof(leaf, h.shard_index(), proof)?, leaf))
}

/// The whole tree of an erasure set, bottom level first (Agave `MerkleTree::try_new`): 64 leaves
/// give 127 nodes, the last one the root.  An odd level pairs its last node with itself.
pub fn merkle_tree(leaves: &[[u8; 32]]) -> Vec<[u8; 32]> {
    let mut nodes: Vec<[u8; 32]> = leaves.to_vec();
    let mut size = leaves.len();
    while size > 1 {
        let offset = nodes.len() - size;
        let mut i = offset;
        while i < offset + size {
            let other = (i + 1).min(offset + size - 1);
            let parent = join_nodes(&nodes[i], &nodes[other]);
            nodes.push(parent);
            i += 2;
        }
        size = size.div_ceil(2);
    }
    nodes
}

/// The proof of leaf `index` in a tree built by `merkle_tree` over `size` leaves, as the
/// concatenated 20-byte entries (Agave `MerkleTree::make_merkle_proof`).
pub fn merkle_proof(nodes: &[[u8; 32]], mut index: usize, mut size: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(PROOF_ENTRIES as usize * SIZE_OF_PROOF_ENTRY);
    let mut offset = 0;
    while size > 1 {
        let sibling = offset + (index ^ 1).min(size - 1);
        out.extend_from_slice(&nodes[sibling][..SIZE_OF_PROOF_ENTRY]);
        offset += size;
        size = size.div_ceil(2);
        index >>= 1;
    }
    out
}

/// The leader's signature over the Merkle root (the only thing a leader signs in a shred).
#[inline]
pub fn verify_root(signature: &[u8], leader: &[u8; 32], root: &[u8; 32]) -> bool {
    let Ok(sig) = <[u8; 64]>::try_from(signature) else { return false };
    solana_signature::Signature::from(sig).verify(leader, root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacities_are_agaves() {
        // `merkle.rs`: `const_assert_eq!(ShredData::SIZE_OF_PAYLOAD, 1203)` / `ShredCode 1228`;
        // chained, proof size 6: 963 data bytes a shred, 899 with the retransmitter signature
        assert_eq!(capacity(true, true, false, 6), Some(963));
        assert_eq!(capacity(true, true, true, 6), Some(899));
        // the erasure shard is the same length on both kinds: 24 header bytes + the data buffer
        assert_eq!(shard_len(true, false, 6), Some(987));
        assert_eq!(shard_len(true, true, 6), Some(923));
        assert_eq!(capacity(true, true, false, 6).map(|c| c + DATA_HEADERS - SIZE_OF_SIGNATURE), shard_len(true, false, 6));
        assert_eq!(capacity(true, true, true, 6).map(|c| c + DATA_HEADERS - SIZE_OF_SIGNATURE), shard_len(true, true, 6));
        // the unchained kind has 32 bytes more
        assert_eq!(capacity(true, false, false, 6), Some(995));
        // the largest proof a variant byte can name (15 entries) still fits
        assert_eq!(capacity(true, true, true, 15), Some(1203 - 88 - 32 - 300 - 64));
    }

    #[test]
    fn variant_bytes_roundtrip_and_legacy_is_refused() {
        for (byte, want) in [(0x46u8, (false, false, false, 6u8)), (0x66, (false, true, false, 6)), (0x76, (false, true, true, 6)), (0x86, (true, false, false, 6)), (0x96, (true, true, false, 6)), (0xB6, (true, true, true, 6))] {
            assert_eq!(variant_of(byte), Some(want), "{byte:#x}");
            assert_eq!(variant_byte(want.0, want.1, want.2, want.3), byte);
        }
        // legacy data / code, and the nibbles no variant ever used
        for byte in [0xA5u8, 0x5A, 0x00, 0x16, 0x26, 0x36, 0xC6, 0xD6, 0xE6, 0xF6] {
            assert_eq!(variant_of(byte), None, "{byte:#x}");
        }
    }

    #[test]
    fn a_tree_of_64_leaves_proves_every_leaf() {
        let leaves: Vec<[u8; 32]> = (0..64u8).map(|i| hashv(&[&[i]])).collect();
        let nodes = merkle_tree(&leaves);
        assert_eq!(nodes.len(), 127);
        let root = *nodes.last().unwrap();
        for (i, leaf) in leaves.iter().enumerate() {
            let proof = merkle_proof(&nodes, i, 64);
            assert_eq!(proof.len(), 6 * SIZE_OF_PROOF_ENTRY);
            assert_eq!(root_from_proof(*leaf, i, &proof), Some(root), "leaf {i}");
            // the same proof at another index does not reach the root
            assert_ne!(root_from_proof(*leaf, i ^ 1, &proof), Some(root));
        }
        // an index the proof is too short for
        assert_eq!(root_from_proof(leaves[0], 64, &merkle_proof(&nodes, 0, 64)), None);
    }
}
