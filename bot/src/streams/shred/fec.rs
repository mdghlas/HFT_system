//! One erasure set: the 32 data and 32 coding shreds a leader signs together, their Merkle
//! root, and the Reed-Solomon recovery of data shreds that did not arrive (2026-10-03).
//!
//! Source [doc]: Agave `ledger/src/shred/merkle.rs` — `recover`, `make_stub_shred`,
//! `finish_erasure_batch`.  The leader signs ONE Merkle root per set; every shred of the set
//! carries that signature and its own proof.  So a set is authenticated once (one ed25519
//! verification) and every later shred of it only has to hash to the same root.
//!
//! Recovery uses the `reed-solomon-erasure` crate Agave uses, with the same 32:32 geometry, and
//! is CHECKED: the 64 leaves of the rebuilt set must hash to the signed root before a recovered
//! shred is used.  A layout mistake here would therefore show as `RecoverError::BadRoot`, never
//! as wrong bytes handed to the parser.

use reed_solomon_erasure::galois_8::ReedSolomon;
use sha2::{Digest, Sha256};

use super::wire::{self, ShredHdr, CODE_HEADERS, CODE_PAYLOAD, CODE_PER_FEC, DATA_PAYLOAD, DATA_PER_FEC, SHREDS_PER_FEC, SIZE_OF_MERKLE_ROOT, SIZE_OF_SIGNATURE};

const DATA_MASK: u64 = 0xFFFF_FFFF;

/// What `FecSet::insert` did with a shred.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Insert {
    /// stored; this shred fixed the set's root
    First,
    /// stored; it hashed to the set's root
    Stored,
    /// this position is already held
    Duplicate,
    /// its proof leads to another root, or its signature differs: not of this set as signed
    RootMismatch,
    /// its kind (chained / resigned) differs from the set's
    KindMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoverError {
    /// fewer than 32 shreds, or no coding shred to take the set's fields from
    TooFew,
    /// the erasure code could not rebuild
    Erasure,
    /// the rebuilt set does not hash to the signed root
    BadRoot,
    /// a rebuilt data shred's headers do not name its position
    Layout,
}

/// One erasure set of one slot.
pub struct FecSet {
    pub fec_set_index: u32,
    /// the root every shred of the set must hash to; `None` until a shred was accepted
    pub root: Option<[u8; 32]>,
    signature: [u8; SIZE_OF_SIGNATURE],
    chained: bool,
    resigned: bool,
    /// bit `i` = shard `i` was accepted (0..32 data, 32..64 coding)
    have: u64,
    /// payloads by shard index, while they are needed
    shreds: Vec<Option<Box<[u8]>>>,
    leaves: [[u8; 32]; SHREDS_PER_FEC],
    /// a recovery was tried and failed its check: not tried again
    pub recover_failed: bool,
    /// nothing in this set is waited for any more (every data shred is here, or what is missing
    /// is known padding): coding payloads are dropped and no recovery runs
    closed: bool,
    /// when the set's first shred arrived (the caller's monotonic clock)
    pub first_ns: u64,
}

impl FecSet {
    pub fn new(fec_set_index: u32) -> Self {
        Self {
            fec_set_index,
            root: None,
            signature: [0; SIZE_OF_SIGNATURE],
            chained: true,
            resigned: false,
            have: 0,
            shreds: (0..SHREDS_PER_FEC).map(|_| None).collect(),
            leaves: [[0; 32]; SHREDS_PER_FEC],
            recover_failed: false,
            closed: false,
            first_ns: 0,
        }
    }

    pub fn has(&self, shard: usize) -> bool {
        shard < SHREDS_PER_FEC && self.have & (1u64 << shard) != 0
    }

    pub fn n_data(&self) -> usize {
        (self.have & DATA_MASK).count_ones() as usize
    }

    pub fn n_code(&self) -> usize {
        (self.have >> DATA_PER_FEC).count_ones() as usize
    }

    /// The payload of data shred `i` of this set (0..32).
    pub fn data(&self, i: usize) -> Option<&[u8]> {
        if i >= DATA_PER_FEC {
            return None;
        }
        self.shreds[i].as_deref()
    }

    pub fn data_complete(&self) -> bool {
        self.have & DATA_MASK == DATA_MASK
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// `true` when data shreds are missing and enough shreds are here to rebuild them.
    pub fn can_recover(&self) -> bool {
        !self.closed && !self.recover_failed && !self.data_complete() && self.have.count_ones() as usize >= DATA_PER_FEC && self.have >> DATA_PER_FEC != 0
    }

    /// The set needs nothing more: the coding payloads (kept only for recovery) are dropped.
    pub fn close(&mut self) {
        self.closed = true;
        for s in self.shreds[DATA_PER_FEC..].iter_mut() {
            *s = None;
        }
    }

    /// Stores a parsed shred.  `root` and `leaf` are what the shred's own proof gives
    /// (`wire::merkle_root`); the caller has verified the leader's signature over `root` before
    /// the FIRST shred of a set gets here (or verification is off).
    pub fn insert(&mut self, h: &ShredHdr, payload: &[u8], root: [u8; 32], leaf: [u8; 32]) -> Insert {
        let shard = h.shard_index();
        if shard >= SHREDS_PER_FEC {
            return Insert::KindMismatch;
        }
        if self.has(shard) {
            return Insert::Duplicate;
        }
        let first = self.root.is_none();
        if first {
            self.root = Some(root);
            self.signature.copy_from_slice(&payload[..SIZE_OF_SIGNATURE]);
            self.chained = h.chained;
            self.resigned = h.resigned;
        } else if h.chained != self.chained || h.resigned != self.resigned {
            return Insert::KindMismatch;
        } else if self.root != Some(root) || self.signature[..] != payload[..SIZE_OF_SIGNATURE] {
            return Insert::RootMismatch;
        }
        self.have |= 1u64 << shard;
        self.leaves[shard] = leaf;
        // a coding shred of a set that needs nothing more is counted and not kept
        if h.is_data || !self.closed {
            self.shreds[shard] = Some(Box::from(payload));
        }
        if self.data_complete() && !self.closed {
            self.close();
        }
        if first {
            Insert::First
        } else {
            Insert::Stored
        }
    }

    /// Rebuilds the missing data shreds from the shreds that are here.  Returns the positions
    /// (0..32) recovered, each now readable through `data()`.  On `BadRoot`, `Erasure` or `Layout`
    /// the set is marked `recover_failed` and nothing else changed.
    pub fn recover(&mut self, rs: &ReedSolomon) -> Result<Vec<usize>, RecoverError> {
        let (Some(root), Some(shard_len)) = (self.root, wire::shard_len(self.chained, self.resigned, wire::PROOF_ENTRIES)) else {
            return Err(RecoverError::TooFew);
        };
        // any coding shred that is here gives the fields every coding shred of the set shares
        let Some(code_ref) = self.shreds[DATA_PER_FEC..].iter().find_map(|s| s.as_deref().filter(|p| p.len() == CODE_PAYLOAD)) else {
            return Err(RecoverError::TooFew);
        };
        let Ok((code_hdr, _)) = wire::parse(code_ref) else { return Err(RecoverError::Layout) };
        let first_code_index = code_hdr.index - u32::from(code_hdr.position);
        let chained_root: Option<[u8; SIZE_OF_MERKLE_ROOT]> = if self.chained {
            let off = CODE_HEADERS + shard_len;
            let mut r = [0u8; SIZE_OF_MERKLE_ROOT];
            r.copy_from_slice(&code_ref[off..off + SIZE_OF_MERKLE_ROOT]);
            Some(r)
        } else {
            None
        };
        // payload[64..89] of a coding shred: variant ‖ slot ‖ index ‖ version ‖ fec_set_index ‖
        // num_data ‖ num_coding ‖ position
        let mut code_common = [0u8; CODE_HEADERS - SIZE_OF_SIGNATURE];
        code_common.copy_from_slice(&code_ref[SIZE_OF_SIGNATURE..CODE_HEADERS]);

        let mut shards: Vec<Option<Vec<u8>>> = (0..SHREDS_PER_FEC)
            .map(|i| {
                let p = self.shreds[i].as_deref()?;
                if i < DATA_PER_FEC {
                    p.get(SIZE_OF_SIGNATURE..SIZE_OF_SIGNATURE + shard_len).map(<[u8]>::to_vec)
                } else {
                    p.get(CODE_HEADERS..CODE_HEADERS + shard_len).map(<[u8]>::to_vec)
                }
            })
            .collect();
        if shards.iter().filter(|s| s.is_some()).count() < DATA_PER_FEC {
            return Err(RecoverError::TooFew);
        }
        let missing: Vec<usize> = (0..SHREDS_PER_FEC).filter(|i| shards[*i].is_none()).collect();
        if rs.reconstruct(&mut shards).is_err() {
            self.recover_failed = true;
            return Err(RecoverError::Erasure);
        }
        // the check: the leaves of the rebuilt set must give the root the leader signed
        let mut leaves = self.leaves;
        for &i in &missing {
            let Some(shard) = shards[i].as_deref() else {
                self.recover_failed = true;
                return Err(RecoverError::Erasure);
            };
            leaves[i] = if i < DATA_PER_FEC {
                leaf_of(&[shard], chained_root.as_ref())
            } else {
                let mut common = code_common;
                let position = (i - DATA_PER_FEC) as u16;
                // index is payload 73..77 and position payload 87..89; `common` starts at byte 64
                common[9..13].copy_from_slice(&(first_code_index + u32::from(position)).to_le_bytes());
                common[23..25].copy_from_slice(&position.to_le_bytes());
                leaf_of(&[&common, shard], chained_root.as_ref())
            };
        }
        if wire::merkle_tree(&leaves).last() != Some(&root) {
            self.recover_failed = true;
            return Err(RecoverError::BadRoot);
        }
        // the rebuilt data shreds as payloads the reader can use: signature ‖ shard ‖ chained
        // root.  The proof bytes stay zero — the set is authenticated as a whole just above.
        let mut rebuilt: Vec<(usize, Box<[u8]>)> = Vec::new();
        for &i in missing.iter().filter(|i| **i < DATA_PER_FEC) {
            let Some(shard) = shards[i].as_deref() else { continue };
            let mut payload = vec![0u8; DATA_PAYLOAD];
            payload[..SIZE_OF_SIGNATURE].copy_from_slice(&self.signature);
            payload[SIZE_OF_SIGNATURE..SIZE_OF_SIGNATURE + shard_len].copy_from_slice(shard);
            if let Some(cr) = chained_root.as_ref() {
                let off = SIZE_OF_SIGNATURE + shard_len;
                payload[off..off + SIZE_OF_MERKLE_ROOT].copy_from_slice(cr);
            }
            // the headers came out of the erasure code: they must name this very position
            let ok = match wire::parse(&payload) {
                Ok((h, _)) => h.is_data && h.fec_set_index == self.fec_set_index && h.shard_index() == i && h.chained == self.chained && h.resigned == self.resigned,
                Err(_) => false,
            };
            if !ok {
                self.recover_failed = true;
                return Err(RecoverError::Layout);
            }
            rebuilt.push((i, payload.into_boxed_slice()));
        }
        let mut recovered = Vec::with_capacity(rebuilt.len());
        for (i, payload) in rebuilt {
            self.leaves[i] = leaves[i];
            self.shreds[i] = Some(payload);
            self.have |= 1u64 << i;
            recovered.push(i);
        }
        if self.data_complete() {
            self.close();
        }
        Ok(recovered)
    }
}

/// `sha256(LEAF_PREFIX ‖ parts… ‖ [chained root])`: the leaf of a shred rebuilt from its shard.
fn leaf_of(parts: &[&[u8]], chained_root: Option<&[u8; SIZE_OF_MERKLE_ROOT]>) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(wire::MERKLE_HASH_PREFIX_LEAF);
    for p in parts {
        h.update(p);
    }
    if let Some(cr) = chained_root {
        h.update(cr);
    }
    h.finalize().into()
}

/// The 32:32 coder every set uses (built once; the crate caches its decode matrices).
pub fn reed_solomon() -> ReedSolomon {
    ReedSolomon::new(DATA_PER_FEC, CODE_PER_FEC).expect("32:32 is a valid Reed-Solomon geometry")
}
