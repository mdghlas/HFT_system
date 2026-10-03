//! `hft-bot shred-probe`: the shred feed looked at on its own, with no follow list and no bot
//! (2026-10-03, DECISIONS 91).  It answers, on the box, the questions a seat raises before any
//! decision rests on it:
//!
//! * are shreds arriving at the port, how many, of which kinds, and does the kernel drop any;
//! * does every erasure set carry the slot leader's signature;
//! * does the deshredder read whole slots, and are the transactions it reads THE BLOCK'S —
//!   `check_blocks` compares its signatures, in order, with `getBlock` for the same slot;
//! * how spread out an erasure set arrives (`set_fill`), which is what `recover_after_us` is
//!   set from.
//!
//! It can also keep the raw datagrams (`Capture`) so a minute of real shreds becomes a file the
//! same code replays offline, generate its own shreds for a loopback self-test before the seat
//! is live (`selftest_shreds`), and time the deshredder alone (`bench`).

use std::collections::BTreeMap;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

use serde::Serialize;
use solana_keypair::Keypair;
use solana_signer::Signer;

use super::assemble::{DeshredCfg, DeshredStats, Deshredder, TxOut};
use super::encode::{make_batch_as, Layout, SlotParams};
use super::entries::serialize_entries;
use super::fec::reed_solomon;
use super::leaders::LeaderWindow;

/// Slots whose signatures are kept for the block check.
pub const KEEP_SLOTS: usize = 256;

/// The capture file: `MAGIC`, then records `kind u8 ‖ mono_ns u64 LE ‖ len u32 LE ‖ payload`.
pub const CAPTURE_MAGIC: &[u8; 10] = b"HFTSHRED1\n";
/// a datagram as received
pub const CAP_DATAGRAM: u8 = 1;
/// the leader window in hand: `start_slot u64 LE ‖ n × 32 bytes`
pub const CAP_LEADERS: u8 = 2;

/// Writes datagrams (and the leader windows they were verified against) to a file.
pub struct Capture<W: Write> {
    w: W,
    pub bytes: u64,
    pub max_bytes: u64,
}

impl Capture<BufWriter<std::fs::File>> {
    pub fn create(path: &Path, max_bytes: u64) -> io::Result<Self> {
        Self::new(BufWriter::with_capacity(1 << 20, std::fs::File::create(path)?), max_bytes)
    }
}

impl<W: Write> Capture<W> {
    pub fn new(mut w: W, max_bytes: u64) -> io::Result<Self> {
        w.write_all(CAPTURE_MAGIC)?;
        Ok(Self { w, bytes: CAPTURE_MAGIC.len() as u64, max_bytes })
    }

    /// `false` once the file has reached its size cap (nothing more is written).
    pub fn full(&self) -> bool {
        self.bytes >= self.max_bytes
    }

    fn record(&mut self, kind: u8, mono_ns: u64, payload: &[u8]) -> io::Result<()> {
        if self.full() {
            return Ok(());
        }
        self.w.write_all(&[kind])?;
        self.w.write_all(&mono_ns.to_le_bytes())?;
        self.w.write_all(&(payload.len() as u32).to_le_bytes())?;
        self.w.write_all(payload)?;
        self.bytes += 13 + payload.len() as u64;
        Ok(())
    }

    pub fn datagram(&mut self, mono_ns: u64, packet: &[u8]) -> io::Result<()> {
        self.record(CAP_DATAGRAM, mono_ns, packet)
    }

    pub fn leaders(&mut self, mono_ns: u64, window: &LeaderWindow) -> io::Result<()> {
        let mut p = Vec::with_capacity(8 + 32 * window.leaders.len());
        p.extend_from_slice(&window.start_slot.to_le_bytes());
        for l in &window.leaders {
            p.extend_from_slice(l);
        }
        self.record(CAP_LEADERS, mono_ns, &p)
    }

    pub fn finish(mut self) -> io::Result<W> {
        self.w.flush()?;
        Ok(self.w)
    }
}

/// One record of a capture file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Captured {
    Datagram { mono_ns: u64, packet: Vec<u8> },
    Leaders(LeaderWindow),
}

/// Reads a capture file back.
pub struct CaptureReader<R: Read> {
    r: R,
}

impl CaptureReader<BufReader<std::fs::File>> {
    pub fn open(path: &Path) -> io::Result<Self> {
        Self::new(BufReader::with_capacity(1 << 20, std::fs::File::open(path)?))
    }
}

impl<R: Read> CaptureReader<R> {
    pub fn new(mut r: R) -> io::Result<Self> {
        let mut magic = [0u8; 10];
        r.read_exact(&mut magic)?;
        if &magic != CAPTURE_MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "not a shred capture file"));
        }
        Ok(Self { r })
    }

    /// The next record; `Ok(None)` at a clean end (a torn last record ends the file too).
    pub fn next_record(&mut self) -> io::Result<Option<Captured>> {
        let mut head = [0u8; 13];
        match self.r.read_exact(&mut head) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        let mono_ns = u64::from_le_bytes(head[1..9].try_into().unwrap_or([0; 8]));
        let len = u32::from_le_bytes(head[9..13].try_into().unwrap_or([0; 4])) as usize;
        if len > 1 << 20 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("capture record of {len} bytes")));
        }
        let mut payload = vec![0u8; len];
        match self.r.read_exact(&mut payload) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        match head[0] {
            CAP_DATAGRAM => Ok(Some(Captured::Datagram { mono_ns, packet: payload })),
            CAP_LEADERS if payload.len() >= 8 && (payload.len() - 8).is_multiple_of(32) => {
                let start_slot = u64::from_le_bytes(payload[..8].try_into().unwrap_or([0; 8]));
                let leaders = payload[8..].chunks_exact(32).map(|c| c.try_into().unwrap_or([0u8; 32])).collect();
                Ok(Some(Captured::Leaders(LeaderWindow { start_slot, leaders })))
            }
            other => Err(io::Error::new(io::ErrorKind::InvalidData, format!("capture record kind {other}"))),
        }
    }
}

/// The transactions the deshredder read for one slot.
#[derive(Debug, Clone, Default)]
pub struct SlotSigs {
    /// `(block index if known, signature)` in the order they came out
    pub sigs: Vec<(Option<u32>, [u8; 64])>,
    /// the slot was read from its first shred to its last
    pub complete: bool,
}

impl SlotSigs {
    /// The signatures in block order, when every one carries its index.
    pub fn ordered(&self) -> Option<Vec<[u8; 64]>> {
        let mut v: Vec<(u32, [u8; 64])> = self.sigs.iter().map(|(i, s)| i.map(|i| (i, *s))).collect::<Option<_>>()?;
        v.sort_unstable_by_key(|x| x.0);
        Some(v.into_iter().map(|x| x.1).collect())
    }
}

/// The probe: a deshredder that keeps every signature it reads, per slot.
pub struct Probe {
    pub d: Deshredder,
    pub slots: BTreeMap<u64, SlotSigs>,
    /// transactions without a signature (never on mainnet)
    pub unsigned: u64,
}

impl Probe {
    pub fn new(cfg: DeshredCfg) -> Self {
        Self { d: Deshredder::new(cfg), slots: BTreeMap::new(), unsigned: 0 }
    }

    pub fn stats(&self) -> &DeshredStats {
        &self.d.stats
    }

    pub fn push(&mut self, packet: &[u8], mono_ns: u64, leader_of: &dyn Fn(u64) -> Option<[u8; 32]>) {
        let (slots, unsigned) = (&mut self.slots, &mut self.unsigned);
        let mut on_tx = |t: TxOut<'_>| match t.meta.signature(t.tx).and_then(|s| <[u8; 64]>::try_from(s).ok()) {
            Some(sig) => slots.entry(t.slot).or_default().sigs.push((t.index, sig)),
            None => *unsigned += 1,
        };
        self.d.push(packet, mono_ns, leader_of, &mut on_tx);
        self.d.poll(mono_ns, &mut on_tx);
        self.settle();
    }

    /// Rebuilds the erasure sets whose delay has passed by `mono_ns` (`u64::MAX`: all of them —
    /// the end of a capture).
    pub fn poll(&mut self, mono_ns: u64) {
        let (slots, unsigned) = (&mut self.slots, &mut self.unsigned);
        self.d.poll(mono_ns, &mut |t: TxOut<'_>| match t.meta.signature(t.tx).and_then(|s| <[u8; 64]>::try_from(s).ok()) {
            Some(sig) => slots.entry(t.slot).or_default().sigs.push((t.index, sig)),
            None => *unsigned += 1,
        });
        self.settle();
    }

    fn settle(&mut self) {
        for (slot, _) in self.d.take_completed() {
            self.slots.entry(slot).or_default().complete = true;
        }
        while self.slots.len() > KEEP_SLOTS {
            self.slots.pop_first();
        }
    }

    /// The slots that were read whole, lowest first.
    pub fn complete_slots(&self) -> Vec<u64> {
        self.slots.iter().filter(|(_, s)| s.complete).map(|(k, _)| *k).collect()
    }
}

/// How one slot's signatures compare with the block the cluster kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum BlockCheck {
    /// the same signatures in the same order
    Identical { txs: usize },
    /// the same signatures; the order could not be compared (some were read behind a hole)
    SameSet { txs: usize },
    /// they differ
    Different { ours: usize, theirs: usize, missing: usize, extra: usize, first_difference: Option<usize> },
    /// the cluster has no block for the slot (it was skipped: the leader's shreds did not stay)
    Skipped,
    /// the RPC did not answer
    Unknown { why: String },
}

/// Compares what the probe read for a slot with the RPC's signature list for it (block order).
pub fn compare_block(ours: &SlotSigs, theirs: &[[u8; 64]]) -> BlockCheck {
    if let Some(ordered) = ours.ordered() {
        if ordered == theirs {
            return BlockCheck::Identical { txs: theirs.len() };
        }
        let first_difference = ordered.iter().zip(theirs.iter()).position(|(a, b)| a != b).or(Some(ordered.len().min(theirs.len())));
        let (missing, extra) = set_difference(&ordered, theirs);
        return BlockCheck::Different { ours: ordered.len(), theirs: theirs.len(), missing, extra, first_difference };
    }
    let mine: Vec<[u8; 64]> = ours.sigs.iter().map(|s| s.1).collect();
    let (missing, extra) = set_difference(&mine, theirs);
    if missing == 0 && extra == 0 && mine.len() == theirs.len() {
        BlockCheck::SameSet { txs: theirs.len() }
    } else {
        BlockCheck::Different { ours: mine.len(), theirs: theirs.len(), missing, extra, first_difference: None }
    }
}

/// `(in theirs and not in ours, in ours and not in theirs)`.
fn set_difference(ours: &[[u8; 64]], theirs: &[[u8; 64]]) -> (usize, usize) {
    let a: std::collections::HashSet<&[u8; 64]> = ours.iter().collect();
    let b: std::collections::HashSet<&[u8; 64]> = theirs.iter().collect();
    (b.difference(&a).count(), a.difference(&b).count())
}

/// The `signatures` of a `getBlock` result, as bytes; `None` when the shape is not that.
pub fn block_signatures(result: &serde_json::Value) -> Option<Vec<[u8; 64]>> {
    result.get("signatures")?.as_array()?.iter().map(|v| bs58::decode(v.as_str()?).into_vec().ok()?.try_into().ok()).collect()
}

/// One made-up slot: its number, its shreds, and its signatures in block order.
pub type SelftestSlot = (u64, Vec<Vec<u8>>, Vec<[u8; 64]>);

/// Shreds of made-up slots, signed by a made-up leader, for the loopback self-test and the
/// bench: `slots` slots of `txs_per_slot` transactions in batches of about 60 KB, in the given
/// layout.  Returns the leader's key, each slot's shreds and each slot's signatures in block
/// order.
pub fn selftest_shreds(layout: Layout, first_slot: u64, slots: u64, txs_per_slot: usize, shred_version: u16) -> (Keypair, Vec<SelftestSlot>) {
    let leader = Keypair::new_from_array([0x5E; 32]);
    let rs = reed_solomon();
    let payer = Keypair::new_from_array([0x5F; 32]);
    let mut out = Vec::new();
    for s in 0..slots {
        let slot = first_slot + s;
        let p = SlotParams { slot, parent_slot: slot.saturating_sub(1), shred_version, reference_tick: 0 };
        let mut sigs = Vec::with_capacity(txs_per_slot);
        let txs: Vec<Vec<u8>> = (0..txs_per_slot)
            .map(|i| {
                let (bytes, sig) = selftest_tx(&payer, slot, i as u64);
                sigs.push(sig);
                bytes
            })
            .collect();
        let (mut shreds, mut chained, mut index) = (Vec::new(), [0u8; 32], 0u32);
        // about 80 transactions (≈ 60 KB) a batch, 16 an entry
        let batches: Vec<&[Vec<u8>]> = txs.chunks(80).collect();
        for (b, batch) in batches.iter().enumerate() {
            let entries: Vec<(u64, [u8; 32], Vec<Vec<u8>>)> = batch.chunks(16).map(|c| (1, [b as u8; 32], c.to_vec())).collect();
            let made = make_batch_as(layout, &leader, &rs, &p, chained, &serialize_entries(&entries), b == batches.len() - 1, index);
            index += made.n_data;
            chained = made.last_root;
            shreds.extend(made.shreds);
        }
        out.push((slot, shreds, sigs));
    }
    (leader, out)
}

/// A signed legacy transaction of a realistic size (≈ 750 bytes) that no chain would accept.
fn selftest_tx(payer: &Keypair, slot: u64, i: u64) -> (Vec<u8>, [u8; 64]) {
    use solana_instruction::{AccountMeta, Instruction};
    let mut data = vec![0u8; 600];
    data[..8].copy_from_slice(&slot.to_le_bytes());
    data[8..16].copy_from_slice(&i.to_le_bytes());
    let ix = Instruction { program_id: solana_pubkey::Pubkey::new_from_array([0x51; 32]), accounts: vec![AccountMeta::new(payer.pubkey(), true)], data };
    let msg = solana_message::Message::new_with_blockhash(&[ix], Some(&payer.pubkey()), &solana_hash::Hash::new_from_array([7; 32]));
    let tx = solana_transaction::versioned::VersionedTransaction::try_new(solana_message::VersionedMessage::Legacy(msg), &[payer]).expect("sign");
    let mut sig = [0u8; 64];
    sig.copy_from_slice(tx.signatures[0].as_ref());
    (wincode::serialize(&tx).expect("wire"), sig)
}

/// What the bench measured.
#[derive(Debug, Clone, Serialize)]
pub struct BenchReport {
    pub shreds: u64,
    pub txs: u64,
    pub slots: u64,
    pub seconds: f64,
    pub shreds_per_s: f64,
    pub txs_per_s: f64,
    /// with the leader signature and every Merkle proof checked
    pub verified: bool,
    pub all_complete: bool,
}

/// The deshredder alone, in memory: `slots` self-test slots pushed as fast as it takes them.
pub fn bench(layout: Layout, slots: u64, txs_per_slot: usize, verify: super::assemble::Verify) -> BenchReport {
    let (leader, made) = selftest_shreds(layout, 1_000_000, slots, txs_per_slot, 1);
    let pk = leader.pubkey().to_bytes();
    let mut d = Deshredder::new(DeshredCfg { verify, max_slots: 16, shred_version: 0, recover_after_ns: 0 });
    let mut txs = 0u64;
    let n_shreds: u64 = made.iter().map(|m| m.1.len() as u64).sum();
    let started = std::time::Instant::now();
    for (_, shreds, _) in &made {
        for s in shreds {
            d.push(s, 0, &|_| Some(pk), &mut |_t: TxOut<'_>| txs += 1);
        }
    }
    let seconds = started.elapsed().as_secs_f64().max(1e-9);
    BenchReport { shreds: n_shreds, txs, slots, seconds, shreds_per_s: n_shreds as f64 / seconds, txs_per_s: txs as f64 / seconds, verified: verify == super::assemble::Verify::Leader, all_complete: d.stats.slots_complete == slots }
}

#[cfg(test)]
mod tests {
    use super::super::assemble::Verify;
    use super::*;

    #[test]
    fn a_capture_replays_to_the_same_transactions() {
        let (leader, made) = selftest_shreds(Layout::Agave43, 500, 3, 200, 50_093);
        let window = LeaderWindow { start_slot: 500, leaders: vec![leader.pubkey().to_bytes(); 4] };
        // record: the leader window, then every datagram with its arrival time
        let mut cap = Capture::new(Vec::new(), u64::MAX).expect("capture");
        cap.leaders(1, &window).expect("leaders");
        let mut t = 10u64;
        for (_, shreds, _) in &made {
            for s in shreds {
                t += 1_000;
                cap.datagram(t, s).expect("datagram");
            }
        }
        let file = cap.finish().expect("finish");
        assert_eq!(&file[..10], CAPTURE_MAGIC);
        // replay: the window is installed when its record is read, the datagrams are pushed
        let mut r = CaptureReader::new(&file[..]).expect("reader");
        let mut probe = Probe::new(DeshredCfg { verify: Verify::Leader, max_slots: 8, shred_version: 50_093, recover_after_ns: 0 });
        let mut leaders = LeaderWindow::default();
        let mut datagrams = 0;
        while let Some(rec) = r.next_record().expect("record") {
            match rec {
                Captured::Leaders(w) => leaders = w,
                Captured::Datagram { mono_ns, packet } => {
                    datagrams += 1;
                    probe.push(&packet, mono_ns, &|slot| leaders.leader_of(slot));
                }
            }
        }
        assert_eq!(datagrams, made.iter().map(|m| m.1.len()).sum::<usize>());
        assert_eq!(probe.complete_slots(), vec![500, 501, 502]);
        for (slot, _, sigs) in &made {
            let ours = &probe.slots[slot];
            assert_eq!(ours.ordered().as_deref(), Some(&sigs[..]), "slot {slot}: the block's signatures in block order");
            assert_eq!(compare_block(ours, sigs), BlockCheck::Identical { txs: 200 });
        }
        assert_eq!(probe.unsigned, 0);
        assert_eq!(probe.stats().sig_fail + probe.stats().no_leader, 0);
        // a torn last record ends the replay cleanly; a file that is not a capture is refused
        let mut r = CaptureReader::new(&file[..file.len() - 7]).expect("reader");
        let mut n = 0;
        while r.next_record().expect("record").is_some() {
            n += 1;
        }
        assert_eq!(n, datagrams, "the leader record and every whole datagram but the torn one");
        assert!(CaptureReader::new(&b"HFTF\0\0\0\0\0\0\0\0"[..]).is_err());
        // a capture stops at its size cap
        let mut small = Capture::new(Vec::new(), 3_000).expect("capture");
        for s in &made[0].1[..10] {
            small.datagram(1, s).expect("datagram");
        }
        assert!(small.full());
        assert!(small.bytes < 5_000);
    }

    #[test]
    fn a_block_check_says_identical_same_set_or_what_differs() {
        let sig = |b: u8| [b; 64];
        let theirs = vec![sig(1), sig(2), sig(3), sig(4)];
        let ours = |v: &[(Option<u32>, u8)]| SlotSigs { sigs: v.iter().map(|(i, b)| (*i, sig(*b))).collect(), complete: true };
        // every index known, any emission order: compared in block order
        assert_eq!(compare_block(&ours(&[(Some(2), 3), (Some(0), 1), (Some(1), 2), (Some(3), 4)]), &theirs), BlockCheck::Identical { txs: 4 });
        // an index unknown: the set is compared
        assert_eq!(compare_block(&ours(&[(Some(0), 1), (None, 3), (None, 2), (Some(3), 4)]), &theirs), BlockCheck::SameSet { txs: 4 });
        // one missing, one that is not in the block, and where the order first differs
        assert_eq!(
            compare_block(&ours(&[(Some(0), 1), (Some(1), 9), (Some(2), 3)]), &theirs),
            BlockCheck::Different { ours: 3, theirs: 4, missing: 2, extra: 1, first_difference: Some(1) }
        );
        assert_eq!(compare_block(&ours(&[(Some(0), 1), (Some(1), 2)]), &theirs), BlockCheck::Different { ours: 2, theirs: 4, missing: 2, extra: 0, first_difference: Some(2) });
        assert_eq!(compare_block(&ours(&[(None, 1), (None, 2)]), &theirs), BlockCheck::Different { ours: 2, theirs: 4, missing: 2, extra: 0, first_difference: None });
        // the RPC's reply shape
        let a = bs58::encode(sig(1)).into_string();
        let b = bs58::encode(sig(2)).into_string();
        assert_eq!(block_signatures(&serde_json::json!({"blockhash": "x", "signatures": [a, b]})), Some(vec![sig(1), sig(2)]));
        assert_eq!(block_signatures(&serde_json::json!({"signatures": ["not base58 !"]})), None);
        assert_eq!(block_signatures(&serde_json::json!({"transactions": []})), None);
        assert!(serde_json::to_string(&BlockCheck::Skipped).unwrap().contains("\"verdict\":\"skipped\""));
    }

    #[test]
    fn the_bench_reads_every_slot_whole_in_every_layout() {
        for layout in Layout::ALL {
            for verify in [Verify::Leader, Verify::Off] {
                let r = bench(layout, 2, 150, verify);
                assert!(r.all_complete, "{layout:?} {verify:?}");
                assert_eq!((r.txs, r.slots), (300, 2));
                assert!(r.shreds >= 2 * 64 && r.shreds_per_s > 0.0);
            }
        }
    }
}
