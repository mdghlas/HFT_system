//! The entry stream of one batch, parsed as its bytes arrive (2026-10-03).
//!
//! The data shreds between two `DATA_COMPLETE` flags carry one serialized block component
//! [doc: Agave `entry/src/block_component.rs`, `block_component_parser.rs`; `blockstore.rs` "one
//! range in CompletedRanges corresponds to one BlockComponent"]:
//!
//! ```text
//! entry batch:   count u64 LE (> 0) ‖ count × ( num_hashes u64 ‖ hash[32] ‖ tx_count u64 ‖ tx… )
//! block marker:  count u64 LE = 0   ‖ version u16 LE ‖ variant u8 ‖ len u16 LE ‖ len bytes   (version 1)
//! aborted block: count u64 LE = 0   and nothing behind it
//! ```
//!
//! A transaction sits in an entry in its wire form with no length in front of it, so it is
//! walked by `txscan::scan_tx`.  Agave's own reader does the same, and ignores bytes behind the
//! last entry ("trailing bytes after the last entry are intentionally ignored").
//!
//! This parser does NOT wait for the batch to be complete: every transaction is handed out the
//! moment its last byte is in, which is the moment its last data shred arrived.  A leader pads
//! the final erasure set of a batch with empty data shreds and puts the completion flag on the
//! last of them (`merkle.rs` `make_shreds_from_data`); waiting for that flag would hold every
//! transaction of the batch for shreds that carry nothing.

use super::txscan::{scan_tx, Scan, ScanError, TxMeta};

/// Bounds that only a desynced stream reaches.  A slot holds at most 32,768 data shreds of 963
/// bytes; an entry header is 48 bytes and a transaction at least 100.
pub const MAX_ENTRIES_PER_BATCH: u64 = 1_000_000;
pub const MAX_TXS_PER_ENTRY: u64 = 100_000;
/// `num_hashes u64 ‖ hash[32] ‖ tx_count u64`
pub const ENTRY_HEADER: usize = 48;
/// `version u16 ‖ variant u8 ‖ len u16` behind a zero entry count
const MARKER_HEADER: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum St {
    /// between batches: the next eight bytes are an entry count
    Count,
    /// `left` entries still to read; the next bytes are an entry header
    Entry { left: u64 },
    /// `txs` transactions of the current entry still to read, then `left` more entries
    Tx { left: u64, txs: u64 },
    /// a zero count was read: a marker header follows, or nothing (an aborted block)
    MarkerHeader,
    /// `left` bytes of a version-1 marker still to pass
    MarkerBody { left: usize },
    /// the batch did not parse, or is a marker of a version this reader does not know: nothing
    /// more is read from it; the next batch starts behind its completion flag
    Skip,
    /// every entry (or the whole marker) was read: what follows in this batch is padding
    Done,
}

/// How a batch looked when its completion flag was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchEnd {
    /// every entry was read, or the batch was a marker, an aborted block or empty padding
    Clean,
    /// the flag came in the middle of an entry or a transaction
    Truncated,
    /// the batch had stopped parsing earlier (`Skip`)
    Skipped,
}

/// What the parser counted (copied into the source's stats).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParseStats {
    /// entry batches whose count was read
    pub batches: u64,
    pub entries: u64,
    pub txs: u64,
    /// block markers (a zero entry count and a marker behind it)
    pub markers: u64,
    /// a zero entry count with nothing or only zeros behind it: an aborted block (Agave's "empty
    /// entry batch"), or zero padding that runs on into another erasure set — Firedancer's
    /// replay notes that "trailing bytes can span many FEC sets" (`fd_sched.c`)
    pub empty: u64,
    /// batches abandoned on a layout error: an impossible count, a transaction that does not scan
    pub bad: u64,
    /// batches whose completion flag came mid-entry
    pub truncated: u64,
    /// non-zero bytes seen behind the last entry of a batch
    pub trailing_bytes: u64,
    pub last_error: Option<ScanError>,
}

/// One batch at a time, fed data shred by data shred in index order.
#[derive(Debug)]
pub struct BatchParser {
    st: St,
    buf: Vec<u8>,
    pub stats: ParseStats,
}

impl Default for BatchParser {
    fn default() -> Self {
        Self::new()
    }
}

impl BatchParser {
    pub fn new() -> Self {
        Self { st: St::Count, buf: Vec::with_capacity(4096), stats: ParseStats::default() }
    }

    /// `true` between batches with nothing buffered: an empty shred changes nothing here.
    pub fn is_idle(&self) -> bool {
        self.st == St::Count && self.buf.is_empty()
    }

    /// `true` once the batch's content is fully read: the rest of the batch is padding and need
    /// not be waited for.
    pub fn is_done(&self) -> bool {
        self.st == St::Done
    }

    /// `true` when nothing further will be read from this batch (`Done` or `Skip`).
    pub fn is_finished(&self) -> bool {
        matches!(self.st, St::Done | St::Skip)
    }

    fn bad(&mut self, e: Option<ScanError>) {
        self.stats.bad += 1;
        self.stats.last_error = e;
        self.st = St::Skip;
    }

    /// Appends the data of the batch's next shred and hands every transaction that is now
    /// complete to `on_tx`, in block order.
    pub fn push(&mut self, data: &[u8], on_tx: &mut dyn FnMut(&[u8], &TxMeta)) {
        if data.is_empty() {
            return;
        }
        if self.is_finished() {
            // padding behind the last entry is zeros; anything else is counted, never parsed
            if self.st == St::Done {
                self.stats.trailing_bytes += data.iter().filter(|b| **b != 0).count() as u64;
            }
            return;
        }
        self.buf.extend_from_slice(data);
        let mut pos = 0usize;
        loop {
            let b = &self.buf[pos..];
            match self.st {
                St::Count => {
                    if b.len() < 8 {
                        break;
                    }
                    let n = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
                    pos += 8;
                    if n == 0 {
                        self.st = St::MarkerHeader;
                    } else if n > MAX_ENTRIES_PER_BATCH {
                        self.bad(None);
                    } else {
                        self.stats.batches += 1;
                        self.st = St::Entry { left: n };
                    }
                }
                St::Entry { left } => {
                    if b.len() < ENTRY_HEADER {
                        break;
                    }
                    let txs = u64::from_le_bytes([b[40], b[41], b[42], b[43], b[44], b[45], b[46], b[47]]);
                    pos += ENTRY_HEADER;
                    if txs > MAX_TXS_PER_ENTRY {
                        self.bad(None);
                        continue;
                    }
                    self.stats.entries += 1;
                    self.st = Self::after(left - 1, txs);
                }
                St::Tx { left, txs } => match scan_tx(b) {
                    Scan::Need => break,
                    Scan::Bad(e) => self.bad(Some(e)),
                    Scan::Tx(m) => {
                        on_tx(&b[..m.len], &m);
                        pos += m.len;
                        self.stats.txs += 1;
                        self.st = Self::after(left, txs - 1);
                    }
                },
                St::MarkerHeader => {
                    if b.len() < MARKER_HEADER {
                        break;
                    }
                    let version = u16::from_le_bytes([b[0], b[1]]);
                    let len = u16::from_le_bytes([b[3], b[4]]) as usize;
                    pos += MARKER_HEADER;
                    self.st = if version == 1 {
                        self.stats.markers += 1;
                        if len == 0 {
                            St::Done
                        } else {
                            St::MarkerBody { left: len }
                        }
                    } else if version == 0 {
                        // no marker has version 0: these are zeros — padding that ran on from the
                        // batch before.  Nothing to read up to the completion flag.
                        self.stats.empty += 1;
                        St::Skip
                    } else {
                        // a marker version this reader does not know: its length is not ours to
                        // guess, the batch's completion flag ends it
                        self.stats.markers += 1;
                        St::Skip
                    };
                }
                St::MarkerBody { left } => {
                    let take = left.min(b.len());
                    pos += take;
                    self.st = if take == left { St::Done } else { St::MarkerBody { left: left - take } };
                    if take < left {
                        break;
                    }
                }
                St::Skip => {
                    pos = self.buf.len();
                    break;
                }
                St::Done => {
                    self.stats.trailing_bytes += b.iter().filter(|x| **x != 0).count() as u64;
                    pos = self.buf.len();
                    break;
                }
            }
        }
        self.buf.drain(..pos);
    }

    /// The state behind an entry header (`txs` of it to read) or behind a transaction.
    fn after(left: u64, txs: u64) -> St {
        if txs > 0 {
            St::Tx { left, txs }
        } else if left > 0 {
            St::Entry { left }
        } else {
            St::Done
        }
    }

    /// The batch's completion flag was reached (or its remaining shreds are known padding): says
    /// how the batch ended and makes the parser ready for the next one.
    pub fn end_batch(&mut self) -> BatchEnd {
        let end = match self.st {
            St::Done => BatchEnd::Clean,
            St::Skip => BatchEnd::Skipped,
            // nothing at all, or a zero count with nothing behind it (Agave's "empty entry batch":
            // the leader aborted the block)
            St::Count if self.buf.is_empty() => BatchEnd::Clean,
            St::MarkerHeader if self.buf.is_empty() => {
                self.stats.empty += 1;
                BatchEnd::Clean
            }
            _ => {
                self.stats.truncated += 1;
                BatchEnd::Truncated
            }
        };
        self.st = St::Count;
        self.buf.clear();
        end
    }
}

/// One entry for [`serialize_entries`]: `(num_hashes, hash, transactions in wire form)`.
pub type EntrySpec = (u64, [u8; 32], Vec<Vec<u8>>);

/// Serialises entries the way a leader does (`wincode::serialize(&Vec<Entry>)`): the count, then
/// per entry its header and its transactions' wire bytes.  For the encoder, the self-test and
/// the tests; `entries` is `(num_hashes, hash, transactions)`.
pub fn serialize_entries(entries: &[EntrySpec]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    for (num_hashes, hash, txs) in entries {
        out.extend_from_slice(&num_hashes.to_le_bytes());
        out.extend_from_slice(hash);
        out.extend_from_slice(&(txs.len() as u64).to_le_bytes());
        for tx in txs {
            out.extend_from_slice(tx);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::test_support::*;
    use solana_pubkey::Pubkey;
    use solana_signer::Signer;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    fn txs(n: usize, seed: u8) -> Vec<Vec<u8>> {
        (0..n)
            .map(|i| {
                let payer = kp(seed.wrapping_add(i as u8).max(1));
                let one = ix(pk(0x50), &[(pk(0x10), true, false), (payer.pubkey(), true, true)], vec![i as u8; 10 + 37 * (i % 7)]);
                match i % 3 {
                    0 => wire(&legacy_tx(&payer, &[], &[one])),
                    1 => wire(&v1_tx(&payer, &[], &[one])),
                    _ => wire(&v0_tx_with_lookup(&payer, vec![pk(0x50)], pk(0x77), 1, 1, vec![solana_message::compiled_instruction::CompiledInstruction { program_id_index: 1, accounts: vec![0, 2], data: vec![i as u8; 20] }])),
                }
            })
            .collect()
    }

    fn collect(p: &mut BatchParser, data: &[u8], chunk: usize) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for piece in data.chunks(chunk.max(1)) {
            p.push(piece, &mut |tx, m| {
                assert_eq!(tx.len(), m.len);
                out.push(tx.to_vec());
            });
        }
        out
    }

    #[test]
    fn a_batch_parses_the_same_whatever_the_shred_size() {
        // three entries: 4 transactions, a tick (none), 5 transactions
        let (a, b) = (txs(4, 1), txs(5, 40));
        let batch = serialize_entries(&[(3, [7; 32], a.clone()), (12_500, [8; 32], vec![]), (1, [9; 32], b.clone())]);
        let want: Vec<Vec<u8>> = a.iter().chain(b.iter()).cloned().collect();
        // the reference reader agrees on what the bytes hold: a `Vec<Entry>` is the count then
        // the entries, and `wincode` reads each transaction off the front of what is left
        let mut cur: &[u8] = &batch[8..];
        for e in 0..3 {
            let n = u64::from_le_bytes(cur[40..48].try_into().unwrap()) as usize;
            cur = &cur[48..];
            for _ in 0..n {
                let tx: solana_transaction::versioned::VersionedTransaction = wincode::deserialize(cur).expect("reference");
                cur = &cur[wincode::serialize(&tx).expect("len").len()..];
            }
            assert!(e < 3);
        }
        assert!(cur.is_empty(), "the reference reader consumes the batch exactly");
        // one byte at a time, a shred at a time (963), and all at once
        for chunk in [1usize, 7, 88, 963, 899, batch.len()] {
            let mut p = BatchParser::new();
            let got = collect(&mut p, &batch, chunk);
            assert_eq!(got, want, "chunk {chunk}");
            assert!(p.is_done(), "chunk {chunk}: every entry read");
            assert_eq!((p.stats.batches, p.stats.entries, p.stats.txs), (1, 3, 9));
            assert_eq!(p.end_batch(), BatchEnd::Clean);
            assert!(p.is_idle());
        }
    }

    #[test]
    fn a_transaction_is_handed_out_before_the_batch_is_complete() {
        let a = txs(3, 1);
        let batch = serialize_entries(&[(1, [1; 32], a.clone())]);
        let mut p = BatchParser::new();
        let mut seen = 0usize;
        // everything up to the last byte of the first transaction, and not one byte more
        let cut = 8 + ENTRY_HEADER + a[0].len();
        p.push(&batch[..cut - 1], &mut |_, _| seen += 1);
        assert_eq!(seen, 0, "one byte short");
        p.push(&batch[cut - 1..cut], &mut |_, _| seen += 1);
        assert_eq!(seen, 1, "the first transaction is out while two are still on the way");
        assert!(!p.is_done());
        // a completion flag here would be a truncated batch
        let mut q = BatchParser::new();
        q.push(&batch[..cut], &mut |_, _| {});
        assert_eq!(q.end_batch(), BatchEnd::Truncated);
        assert_eq!(q.stats.truncated, 1);
        // and the parser is ready for the next batch all the same
        let got = collect(&mut q, &batch, 100);
        assert_eq!(got, a);
    }

    #[test]
    fn padding_markers_and_aborted_blocks_end_cleanly() {
        // padding: empty shreds change nothing, zero bytes behind the last entry are not counted
        let a = txs(2, 9);
        let batch = serialize_entries(&[(1, [1; 32], a.clone())]);
        let mut p = BatchParser::new();
        assert_eq!(collect(&mut p, &batch, 300), a);
        p.push(&[], &mut |_, _| panic!("nothing to read"));
        p.push(&[0; 50], &mut |_, _| panic!("padding is not parsed"));
        assert_eq!(p.stats.trailing_bytes, 0);
        p.push(&[0, 5, 0, 6], &mut |_, _| panic!("nor is anything else behind the last entry"));
        assert_eq!(p.stats.trailing_bytes, 2);
        assert_eq!(p.end_batch(), BatchEnd::Clean);

        // an idle parser that meets a completion flag (a trailing all-padding erasure set)
        let mut p = BatchParser::new();
        assert!(p.is_idle());
        assert_eq!(p.end_batch(), BatchEnd::Clean);
        assert_eq!(p.stats.truncated, 0);

        // a version-1 block marker: zero count, version 1, variant, length, body — then done
        let mut marker = Vec::new();
        marker.extend_from_slice(&0u64.to_le_bytes());
        marker.extend_from_slice(&1u16.to_le_bytes());
        marker.push(1); // BlockHeader
        marker.extend_from_slice(&41u16.to_le_bytes());
        marker.extend_from_slice(&[0xEE; 41]);
        for chunk in [1usize, 5, 13, marker.len()] {
            let mut p = BatchParser::new();
            assert!(collect(&mut p, &marker, chunk).is_empty());
            assert!(p.is_done(), "chunk {chunk}: the marker's own length ends it");
            assert_eq!((p.stats.markers, p.stats.batches, p.stats.bad), (1, 0, 0));
            assert_eq!(p.end_batch(), BatchEnd::Clean);
        }
        // a marker of an unknown version is skipped to the completion flag
        let mut unknown = marker.clone();
        unknown[8] = 2;
        let mut p = BatchParser::new();
        assert!(collect(&mut p, &unknown, 9).is_empty());
        assert!(p.is_finished() && !p.is_done());
        assert_eq!(p.end_batch(), BatchEnd::Skipped);
        assert_eq!((p.stats.markers, p.stats.empty), (1, 0), "an unknown version is still a marker");
        // an aborted block: the eight zero bytes and nothing else
        let mut p = BatchParser::new();
        assert!(collect(&mut p, &0u64.to_le_bytes(), 8).is_empty());
        assert_eq!(p.end_batch(), BatchEnd::Clean);
        assert_eq!((p.stats.truncated, p.stats.markers, p.stats.empty), (0, 0, 1));
        // zero padding that runs on into the next erasure set: a set of zeros is not a marker,
        // it is skipped to its completion flag, and the batch behind it parses
        let mut p = BatchParser::new();
        for _ in 0..32 {
            p.push(&[0u8; 963], &mut |_, _| panic!("zeros hold no transaction"));
        }
        assert_eq!((p.stats.markers, p.stats.empty, p.stats.bad, p.stats.trailing_bytes), (0, 1, 0, 0));
        assert_eq!(p.end_batch(), BatchEnd::Skipped);
        assert_eq!(collect(&mut p, &batch, 300), a);
        // a marker cut short is a truncated batch
        let mut p = BatchParser::new();
        collect(&mut p, &marker[..20], 20);
        assert_eq!(p.end_batch(), BatchEnd::Truncated);
    }

    #[test]
    fn garbage_is_abandoned_and_the_next_batch_still_parses() {
        let a = txs(3, 20);
        let good = serialize_entries(&[(1, [1; 32], a.clone())]);
        // an impossible entry count
        let mut p = BatchParser::new();
        p.push(&u64::MAX.to_le_bytes(), &mut |_, _| panic!("no transaction in garbage"));
        p.push(&[0xAB; 500], &mut |_, _| panic!("no transaction in garbage"));
        assert_eq!(p.stats.bad, 1);
        assert_eq!(p.end_batch(), BatchEnd::Skipped);
        assert_eq!(collect(&mut p, &good, 200), a, "the batch behind it parses");
        // a transaction that does not scan (a bad first byte) inside a plausible entry
        let mut broken = serialize_entries(&[(1, [1; 32], a.clone())]);
        let first_tx = 8 + ENTRY_HEADER;
        broken[first_tx] = 0xC3;
        let mut p = BatchParser::new();
        assert!(collect(&mut p, &broken, 400).is_empty());
        assert_eq!(p.stats.bad, 1);
        assert_eq!(p.stats.last_error, Some(ScanError::Discriminator));
        assert_eq!(p.end_batch(), BatchEnd::Skipped);
        // an impossible transaction count in an entry header
        let mut hdr = Vec::new();
        hdr.extend_from_slice(&1u64.to_le_bytes());
        hdr.extend_from_slice(&[0; 40]);
        hdr.extend_from_slice(&(MAX_TXS_PER_ENTRY + 1).to_le_bytes());
        let mut p = BatchParser::new();
        p.push(&hdr, &mut |_, _| panic!("none"));
        assert_eq!(p.stats.bad, 1);
        assert_eq!(p.end_batch(), BatchEnd::Skipped);
    }
}
