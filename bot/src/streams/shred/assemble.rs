//! The deshredder: datagrams in, transactions out, in block order, the moment each one's last
//! byte is here (2026-10-03, DECISIONS 91).
//!
//! Per slot it keeps the erasure sets (`fec.rs`) and one or more CURSORS.  A cursor walks the
//! slot's data shreds in index order from a batch start and feeds a `BatchParser`
//! (`entries.rs`).  Batch starts are known exactly, never guessed:
//!
//! * shred 0 of the slot;
//! * the shred behind one that carries `DATA_COMPLETE` — a flag that only ever sits on the last
//!   data shred of an erasure set (Agave `filter.rs`: `unexpected_data_complete_shred`);
//! * the next erasure set, once a cursor has read every entry of its batch: what is left of the
//!   set is padding (`merkle.rs` `make_shreds_from_data`: "a set containing a data shred below
//!   maximum size must carry the batch complete flag on its last data shred, and the only place
//!   a batch may end is at the end of the data").
//!
//! In a slot that arrives whole there is ONE cursor and it never waits for a padding shred.
//! When shreds are missing, the cursor waits at the hole; a completion flag seen further on
//! starts a second cursor behind it, so later batches are read without waiting for the hole to
//! fill.  Every batch start is claimed once (`starts`), so no shred is ever read twice and no
//! transaction is handed out twice.
//!
//! A hole fills from the erasure code once 32 of the set's 64 shreds are here — after
//! `recover_after_ns`.  Rebuilding a set costs a few hundred microseconds on this thread, so it
//! pays only when the missing shreds are further behind than that.  How far behind they are is a
//! property of the link: `fill_hist` measures it (on the public 2026-08-21 mainnet capture, most
//! sets took 3–10 ms from their first shred to their last data shred), and the delay is a config
//! key (`streams.shreds.recover_after_us`, 1,000 µs by default).

use std::collections::{BTreeMap, VecDeque};

use reed_solomon_erasure::galois_8::ReedSolomon;

use super::entries::{BatchEnd, BatchParser, ParseStats};
use super::fec::{reed_solomon, FecSet, Insert, RecoverError};
use super::txscan::TxMeta;
use super::wire::{self, ShredError, DATA_HEADERS, DATA_PER_FEC, FLAG_DATA_COMPLETE, FLAG_LAST_IN_SLOT, MAX_SHREDS_PER_SLOT};

/// How a new erasure set is authenticated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verify {
    /// the set's Merkle root must carry the signature of the slot's leader; a slot whose leader
    /// is not known is dropped.  The default: a UDP port takes datagrams from anyone.
    Leader,
    /// no signature check (a capture file, a trusted link): the first shred of a set fixes its
    /// root and the rest must still hash to it
    Off,
}

#[derive(Debug, Clone, Copy)]
pub struct DeshredCfg {
    pub verify: Verify,
    /// slots kept at once; the lowest is dropped when a new one arrives
    pub max_slots: usize,
    /// 0 = any; else shreds of another shred version are dropped
    pub shred_version: u16,
    /// how long a set must have been rebuildable-but-incomplete before it is rebuilt (0 = at once)
    pub recover_after_ns: u64,
}

impl Default for DeshredCfg {
    fn default() -> Self {
        Self { verify: Verify::Leader, max_slots: 16, shred_version: 0, recover_after_ns: 1_000_000 }
    }
}

/// One transaction read out of the shreds.
#[derive(Debug, Clone, Copy)]
pub struct TxOut<'a> {
    pub slot: u64,
    /// the transaction's index in its block, when the slot has been read from its first shred
    /// without a hole so far; `None` behind a hole
    pub index: Option<u32>,
    pub tx: &'a [u8],
    pub meta: &'a TxMeta,
}

/// What the deshredder counted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeshredStats {
    pub packets: u64,
    pub data_shreds: u64,
    pub code_shreds: u64,
    /// refused by `wire::parse`, by reason (`ShredError::ALL` order)
    pub bad: [u64; 8],
    pub bad_proof: u64,
    pub version_mismatch: u64,
    /// a slot below the window
    pub old_slot: u64,
    pub duplicates: u64,
    /// `Verify::Leader`: the slot's leader is not in the schedule window
    pub no_leader: u64,
    /// the signature is not the slot leader's over this root
    pub sig_fail: u64,
    /// erasure sets authenticated by a leader signature
    pub sets_verified: u64,
    /// a shred whose proof or signature is not its set's
    pub root_mismatch: u64,
    pub kind_mismatch: u64,
    pub fec_sets: u64,
    pub sets_recovered: u64,
    pub shreds_recovered: u64,
    /// recoveries whose rebuilt set did not hash to the signed root (or did not decode)
    pub recover_failed: u64,
    pub slots: u64,
    /// slots whose every data shred was read, from shred 0 to the last
    pub slots_complete: u64,
    pub slots_evicted: u64,
    /// cursors started behind a hole (a completion flag seen ahead of the reading position)
    pub cursors_ahead: u64,
    pub parse: ParseStats,
    pub max_slot: u64,
    /// erasure sets whose 32 data shreds all ARRIVED, by how long after the set's first shred
    /// the last of them came (`FILL_EDGES_US`, the last bin is everything slower).  It says how
    /// spread out a set arrives on this link, which is what `recover_after_ns` should sit above.
    pub fill_hist: [u64; FILL_BINS],
}

/// The upper edges of `DeshredStats::fill_hist`, in microseconds.
pub const FILL_EDGES_US: [u64; FILL_BINS - 1] = [100, 300, 1_000, 3_000, 10_000, 30_000, 100_000];
pub const FILL_BINS: usize = 8;

fn fill_bin(elapsed_ns: u64) -> usize {
    FILL_EDGES_US.iter().position(|edge| elapsed_ns <= edge * 1_000).unwrap_or(FILL_BINS - 1)
}

impl DeshredStats {
    pub fn bad_total(&self) -> u64 {
        self.bad.iter().sum()
    }

    fn absorb(&mut self, p: ParseStats) {
        self.parse.batches += p.batches;
        self.parse.entries += p.entries;
        self.parse.txs += p.txs;
        self.parse.markers += p.markers;
        self.parse.empty += p.empty;
        self.parse.bad += p.bad;
        self.parse.truncated += p.truncated;
        self.parse.trailing_bytes += p.trailing_bytes;
        if p.last_error.is_some() {
            self.parse.last_error = p.last_error;
        }
    }
}

/// `take_completed` is the probe's; a live source that never asks must not grow the list.
const MAX_COMPLETED: usize = 4_096;

fn error_slot(e: ShredError) -> usize {
    ShredError::ALL.iter().position(|x| *x == e).unwrap_or(0)
}

/// What happened to one datagram (the tests and the probe read it; the live path reads `stats`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pushed {
    Stored,
    Bad(ShredError),
    BadProof,
    VersionMismatch,
    OldSlot,
    Duplicate,
    NoLeader,
    SigFail,
    RootMismatch,
    KindMismatch,
}

struct Cursor {
    /// where this cursor began reading: shred 0, or the start a completion flag announced
    origin: u32,
    /// the next data shred it reads
    next: u32,
    parser: BatchParser,
    /// transactions of the slot that sit before this cursor's position, when that is known: the
    /// cursor from shred 0 knows it, and a cursor started behind a hole learns it when the
    /// cursor before it reaches its origin
    tx_base: Option<u32>,
    /// transactions this cursor handed out since its origin
    emitted: u32,
    dead: bool,
}

impl Cursor {
    fn new(origin: u32, tx_base: Option<u32>) -> Self {
        Self { origin, next: origin, parser: BatchParser::new(), tx_base, emitted: 0, dead: false }
    }
}

struct SlotAsm {
    /// by `fec_set_index / 32`
    sets: Vec<Option<Box<FecSet>>>,
    cursors: Vec<Cursor>,
    /// batch starts already claimed, one bit per erasure set (a start is a multiple of 32)
    starts: [u64; (MAX_SHREDS_PER_SLOT as usize / DATA_PER_FEC).div_ceil(64)],
    /// batch starts announced by a completion flag, not claimed yet
    announced: Vec<u32>,
    last_index: Option<u32>,
    /// the stretches of data shreds finished cursors have read: `(origin, end exclusive)`
    covered: Vec<(u32, u32)>,
    /// the stretches chain from shred 0 past the slot's last shred: every transaction was read
    complete: bool,
    /// transactions handed out for this slot
    txs: u32,
}

impl SlotAsm {
    fn new() -> Self {
        let mut s = Self { sets: Vec::new(), cursors: Vec::with_capacity(2), starts: [0; (MAX_SHREDS_PER_SLOT as usize / DATA_PER_FEC).div_ceil(64)], announced: Vec::new(), last_index: None, covered: Vec::new(), complete: false, txs: 0 };
        s.claim(0);
        s.cursors.push(Cursor::new(0, Some(0)));
        s
    }

    fn claimed(&self, start: u32) -> bool {
        let k = start as usize / DATA_PER_FEC;
        self.starts.get(k / 64).is_some_and(|w| w & (1u64 << (k % 64)) != 0)
    }

    /// Claims a batch start; `false` when it was claimed before (or lies past the slot's bound).
    fn claim(&mut self, start: u32) -> bool {
        if start >= MAX_SHREDS_PER_SLOT || self.claimed(start) {
            return false;
        }
        let k = start as usize / DATA_PER_FEC;
        self.starts[k / 64] |= 1u64 << (k % 64);
        true
    }

    fn set(&self, fec_set_index: u32) -> Option<&FecSet> {
        self.sets.get(fec_set_index as usize / DATA_PER_FEC).and_then(|s| s.as_deref())
    }

    /// A data shred became readable (it arrived, or the erasure code rebuilt it).
    fn note_data(&mut self, index: u32, flags: u8) {
        if flags & FLAG_LAST_IN_SLOT == FLAG_LAST_IN_SLOT {
            self.last_index = Some(index);
        } else if flags & FLAG_DATA_COMPLETE != 0 {
            self.announced.push(index + 1);
        }
    }

    /// Runs every cursor as far as the shreds allow, then starts a cursor at each announced
    /// batch start nobody reached, until nothing moves.
    fn drive(&mut self, slot: u64, on_tx: &mut dyn FnMut(TxOut<'_>), stats: &mut DeshredStats) {
        loop {
            let mut moved = false;
            for ci in 0..self.cursors.len() {
                moved |= self.run(ci, slot, on_tx, stats);
            }
            self.cursors.retain(|c| !c.dead);
            for start in std::mem::take(&mut self.announced) {
                if self.claim(start) {
                    self.cursors.push(Cursor::new(start, None));
                    stats.cursors_ahead += 1;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        self.check_complete(stats);
    }

    /// The slot is read whole when the finished cursors' stretches chain from shred 0 past its
    /// last shred — one cursor in a slot that arrived in order, several when holes were read
    /// around.
    fn check_complete(&mut self, stats: &mut DeshredStats) {
        let Some(last) = self.last_index else { return };
        if self.complete {
            return;
        }
        let mut at = 0u32;
        while let Some(&(_, end)) = self.covered.iter().find(|(origin, _)| *origin == at) {
            if end <= at {
                return;
            }
            at = end;
            if at > last {
                self.complete = true;
                stats.slots_complete += 1;
                return;
            }
        }
    }

    /// One cursor, as far as it can go.  `true` when it read at least one shred or ended.
    fn run(&mut self, ci: usize, slot: u64, on_tx: &mut dyn FnMut(TxOut<'_>), stats: &mut DeshredStats) -> bool {
        let mut moved = false;
        // where the cursor stopped for good, if it did (the end of the stretch it read)
        let mut ended: Option<u32> = None;
        loop {
            let c = &mut self.cursors[ci];
            if c.dead {
                break;
            }
            let k = c.next;
            if let Some(last) = self.last_index {
                if k > last {
                    // the slot's last shred is behind this cursor: it has read everything
                    c.dead = true;
                    ended = Some(last + 1);
                    moved = true;
                    break;
                }
            }
            let Some(set) = self.sets.get_mut(k as usize / DATA_PER_FEC).and_then(|s| s.as_deref_mut()) else { break };
            let Some(payload) = set.data(k as usize % DATA_PER_FEC) else { break };
            // `size` was bounded when the shred was parsed (or rebuilt and re-parsed)
            let flags = payload[85];
            let size = u16::from_le_bytes([payload[86], payload[87]]) as usize;
            let base = c.tx_base;
            let mut n = 0u32;
            c.parser.push(&payload[DATA_HEADERS..size], &mut |tx, meta| {
                on_tx(TxOut { slot, index: base.map(|b| b + n), tx, meta });
                n += 1;
            });
            if let Some(b) = c.tx_base.as_mut() {
                *b += n;
            }
            c.emitted += n;
            self.txs += n;
            c.next = k + 1;
            moved = true;
            // where the next batch starts, if this shred settles it
            let next_start = if flags & FLAG_LAST_IN_SLOT == FLAG_LAST_IN_SLOT {
                c.parser.end_batch();
                self.last_index = Some(k);
                None
            } else if flags & FLAG_DATA_COMPLETE != 0 {
                c.parser.end_batch();
                Some(k + 1)
            } else if c.parser.is_done() {
                // every entry of the batch is read; the rest of this erasure set is padding and
                // nothing in it is waited for (nor rebuilt)
                let end = c.parser.end_batch();
                debug_assert_eq!(end, BatchEnd::Clean);
                let next_set = (k / DATA_PER_FEC as u32 + 1) * DATA_PER_FEC as u32;
                if k + 1 < next_set {
                    set.close();
                }
                Some(next_set)
            } else {
                continue;
            };
            stats.absorb(std::mem::take(&mut c.parser.stats));
            let Some(s) = next_start else {
                continue; // the `k > last` test above ends the cursor on the next round
            };
            let k_set = s as usize / DATA_PER_FEC;
            let claimed = self.starts.get(k_set / 64).is_some_and(|w| w & (1u64 << (k_set % 64)) != 0);
            if s >= MAX_SHREDS_PER_SLOT || claimed {
                // a cursor started there behind a hole and reads from there already.  This one
                // is done; what it knows — how many transactions sit before `s` — goes to that
                // cursor, whose later transactions then carry their block index again.
                let base = c.tx_base;
                c.dead = true;
                ended = Some(s);
                if let (Some(b), Some(other)) = (base, self.cursors.iter_mut().find(|o| !o.dead && o.origin == s && o.tx_base.is_none())) {
                    other.tx_base = Some(b + other.emitted);
                }
                break;
            }
            self.starts[k_set / 64] |= 1u64 << (k_set % 64);
            c.next = s;
        }
        stats.absorb(std::mem::take(&mut self.cursors[ci].parser.stats));
        if let Some(end) = ended {
            self.covered.push((self.cursors[ci].origin, end));
        }
        moved
    }
}

/// The deshredder.
pub struct Deshredder {
    cfg: DeshredCfg,
    slots: BTreeMap<u64, SlotAsm>,
    /// slots at or below this were dropped: their late shreds are refused (`None` until a slot
    /// has been dropped — slot 0 is a slot like any other)
    floor: Option<u64>,
    rs: ReedSolomon,
    /// sets that can be rebuilt and are waiting out `recover_after_ns`: `(due, slot, set)`
    pending: VecDeque<(u64, u64, u32)>,
    /// slots that were read whole since the last `take_completed`: `(slot, transactions)`
    completed: Vec<(u64, u32)>,
    pub stats: DeshredStats,
}

impl Deshredder {
    pub fn new(cfg: DeshredCfg) -> Self {
        Self { cfg, slots: BTreeMap::new(), floor: None, rs: reed_solomon(), pending: VecDeque::new(), completed: Vec::new(), stats: DeshredStats::default() }
    }

    /// Slots read from their first shred to their last since the previous call, with the number
    /// of transactions each held.
    pub fn take_completed(&mut self) -> Vec<(u64, u32)> {
        std::mem::take(&mut self.completed)
    }

    pub fn slots_tracked(&self) -> usize {
        self.slots.len()
    }

    /// One datagram.  `leader_of` names a slot's leader (only asked for the first shred of an
    /// erasure set); `now_ns` is a monotonic clock for the recovery delay; `on_tx` gets every
    /// transaction that became readable, in block order.
    pub fn push(&mut self, packet: &[u8], now_ns: u64, leader_of: &dyn Fn(u64) -> Option<[u8; 32]>, on_tx: &mut dyn FnMut(TxOut<'_>)) -> Pushed {
        self.stats.packets += 1;
        let (h, payload) = match wire::parse(packet) {
            Ok(x) => x,
            Err(e) => {
                self.stats.bad[error_slot(e)] += 1;
                return Pushed::Bad(e);
            }
        };
        if self.cfg.shred_version != 0 && h.version != self.cfg.shred_version {
            self.stats.version_mismatch += 1;
            return Pushed::VersionMismatch;
        }
        if self.floor.is_some_and(|f| h.slot <= f) {
            self.stats.old_slot += 1;
            return Pushed::OldSlot;
        }
        // a second copy costs nothing: no hash, no signature
        let known = self.slots.get(&h.slot).and_then(|s| s.set(h.fec_set_index));
        if known.is_some_and(|s| s.has(h.shard_index())) {
            self.stats.duplicates += 1;
            return Pushed::Duplicate;
        }
        let Some((root, leaf)) = wire::merkle_root(&h, payload) else {
            self.stats.bad_proof += 1;
            return Pushed::BadProof;
        };
        match known.and_then(|s| s.root) {
            Some(r) if r != root => {
                self.stats.root_mismatch += 1;
                return Pushed::RootMismatch;
            }
            Some(_) => {}
            None => {
                if self.cfg.verify == Verify::Leader {
                    let Some(leader) = leader_of(h.slot) else {
                        self.stats.no_leader += 1;
                        return Pushed::NoLeader;
                    };
                    if !wire::verify_root(&payload[..wire::SIZE_OF_SIGNATURE], &leader, &root) {
                        self.stats.sig_fail += 1;
                        return Pushed::SigFail;
                    }
                    self.stats.sets_verified += 1;
                }
            }
        }
        // the slot's state: made only for a shred that passed everything above
        if !self.slots.contains_key(&h.slot) {
            if self.slots.len() >= self.cfg.max_slots.max(1) {
                let lowest = *self.slots.keys().next().expect("a non-empty map has a first key");
                if h.slot < lowest {
                    self.stats.old_slot += 1;
                    return Pushed::OldSlot;
                }
                self.slots.remove(&lowest);
                self.floor = Some(self.floor.map_or(lowest, |f| f.max(lowest)));
                self.stats.slots_evicted += 1;
            }
            self.slots.insert(h.slot, SlotAsm::new());
            self.stats.slots += 1;
        }
        self.stats.max_slot = self.stats.max_slot.max(h.slot);
        let slot = self.slots.get_mut(&h.slot).expect("inserted above");
        let k = h.fec_set_index as usize / DATA_PER_FEC;
        if slot.sets.len() <= k {
            slot.sets.resize_with(k + 1, || None);
        }
        if slot.sets[k].is_none() {
            let mut set = Box::new(FecSet::new(h.fec_set_index));
            set.first_ns = now_ns;
            slot.sets[k] = Some(set);
            self.stats.fec_sets += 1;
        }
        let set = slot.sets[k].as_deref_mut().expect("made above");
        let had_all_data = set.data_complete();
        match set.insert(&h, payload, root, leaf) {
            Insert::First | Insert::Stored => {
                if !had_all_data && set.data_complete() {
                    self.stats.fill_hist[fill_bin(now_ns.saturating_sub(set.first_ns))] += 1;
                }
            }
            Insert::Duplicate => {
                self.stats.duplicates += 1;
                return Pushed::Duplicate;
            }
            Insert::RootMismatch => {
                self.stats.root_mismatch += 1;
                return Pushed::RootMismatch;
            }
            Insert::KindMismatch => {
                self.stats.kind_mismatch += 1;
                return Pushed::KindMismatch;
            }
        }
        let rebuild_now = set.can_recover() && self.cfg.recover_after_ns == 0;
        if set.can_recover() && !rebuild_now && !self.pending.iter().any(|(_, s, f)| *s == h.slot && *f == h.fec_set_index) {
            self.pending.push_back((now_ns.saturating_add(self.cfg.recover_after_ns), h.slot, h.fec_set_index));
        }
        if h.is_data {
            self.stats.data_shreds += 1;
            slot.note_data(h.index, h.flags);
        } else {
            self.stats.code_shreds += 1;
        }
        if rebuild_now {
            Self::recover_set(slot, k, &self.rs, &mut self.stats);
        }
        let was_complete = slot.complete;
        slot.drive(h.slot, on_tx, &mut self.stats);
        if slot.complete && !was_complete && self.completed.len() < MAX_COMPLETED {
            self.completed.push((h.slot, slot.txs));
        }
        Pushed::Stored
    }

    /// Rebuilds the sets whose delay has passed.  Called between datagrams.
    pub fn poll(&mut self, now_ns: u64, on_tx: &mut dyn FnMut(TxOut<'_>)) {
        while let Some(&(due, slot_no, fec_set_index)) = self.pending.front() {
            if due > now_ns {
                break;
            }
            self.pending.pop_front();
            let Some(slot) = self.slots.get_mut(&slot_no) else { continue };
            let k = fec_set_index as usize / DATA_PER_FEC;
            if !slot.sets.get(k).and_then(|s| s.as_deref()).is_some_and(|s| s.can_recover()) {
                continue;
            }
            Self::recover_set(slot, k, &self.rs, &mut self.stats);
            let was_complete = slot.complete;
            slot.drive(slot_no, on_tx, &mut self.stats);
            if slot.complete && !was_complete && self.completed.len() < MAX_COMPLETED {
                self.completed.push((slot_no, slot.txs));
            }
        }
    }

    /// The next time `poll` has work, if any.
    pub fn next_due(&self) -> Option<u64> {
        self.pending.front().map(|p| p.0)
    }

    fn recover_set(slot: &mut SlotAsm, k: usize, rs: &ReedSolomon, stats: &mut DeshredStats) {
        let Some(set) = slot.sets.get_mut(k).and_then(|s| s.as_deref_mut()) else { return };
        match set.recover(rs) {
            Ok(positions) => {
                stats.sets_recovered += 1;
                stats.shreds_recovered += positions.len() as u64;
                let base = set.fec_set_index;
                let flags: Vec<(u32, u8)> = positions.iter().filter_map(|i| set.data(*i).map(|p| (base + *i as u32, p[85]))).collect();
                for (index, f) in flags {
                    slot.note_data(index, f);
                }
            }
            Err(RecoverError::TooFew) => {}
            Err(_) => stats.recover_failed += 1,
        }
    }
}
