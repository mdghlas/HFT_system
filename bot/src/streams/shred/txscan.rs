//! The length of one wire transaction read from a PREFIX, without allocating (2026-10-03).
//!
//! An entry carries its transactions back to back with no length prefix, so the only way to
//! find where one ends is to walk its layout.  Agave does the same when it parses a block
//! (`entry/src/block_component_parser.rs`: `try_new_unsanitized_from_prefix` per transaction).
//! This scanner walks the three envelopes the cluster carries:
//!
//! * legacy and v0 — `shortvec n ‖ n × 64 signatures ‖ message`; the first byte is `n < 0x80`.
//!   The message is `[0x80]` (v0 only) `‖ header[3] ‖ shortvec keys ‖ 32·keys ‖ blockhash[32] ‖
//!   shortvec instructions ‖ (program u8 ‖ shortvec accounts ‖ shortvec data)…`, and v0 adds
//!   `shortvec lookups ‖ (table[32] ‖ shortvec writable ‖ shortvec readonly)…`.
//! * v1 (SIMD-0385) — first byte `0x81`, message first, signatures LAST: `0x81 ‖ header[3] ‖
//!   config mask u32 ‖ lifetime[32] ‖ n_instructions u8 ‖ n_addresses u8 ‖ 32·addresses ‖
//!   config values ‖ 4·n_instructions headers (program u8, accounts u8, data_len u16) ‖
//!   payloads ‖ 64 × header[0] signatures`.
//!
//! Source [doc]: `solana-transaction 4.1.6` `versioned/mod.rs` (the reader this crate already
//! parses frames with), `solana-message 4.4.1` `versions/mod.rs`, `versions/v1/message.rs`,
//! `versions/v1/config.rs`.  [measured, 2026-10-03]: the same walk, in Python, gave the exact
//! byte length of all 5,918 transactions of mainnet blocks 452,914,314–319 (4,678 legacy, 850
//! v0, 390 v1; v1 up to 2,815 bytes), said `Need` for every strict prefix of 400 of them and
//! never changed its answer when bytes followed.  `tests` holds the same checks against
//! `wincode`, on built transactions and on a sample of those blocks.

use crate::types::EnvelopeKind;

/// SIMD-0385 / SIMD-0296: a v1 transaction may be 4,096 bytes.  Legacy and v0 are bound by the
/// 1,232-byte packet today; the scanner uses the larger bound for every envelope, so a raised
/// limit never turns a valid transaction into a parse error — the bound only stops a desynced
/// stream from waiting forever for bytes that are not a transaction.
pub const MAX_TX_BYTES: usize = 4096;

/// The v1 config mask bits (`solana-message` `TransactionConfigMask`).
const V1_PRIORITY_FEE: u32 = 0b11;
const V1_CU_LIMIT: u32 = 0b100;
const V1_LOADED_DATA: u32 = 0b1000;
const V1_HEAP: u32 = 0b1_0000;
const V1_KNOWN: u32 = V1_PRIORITY_FEE | V1_CU_LIMIT | V1_LOADED_DATA | V1_HEAP;
/// `0x81 ‖ header[3] ‖ mask[4] ‖ lifetime[32] ‖ n_instructions ‖ n_addresses`
const V1_FIXED: usize = 42;

/// Where the pieces of a scanned transaction are, as offsets into its own bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxMeta {
    /// the transaction's length on the wire
    pub len: usize,
    pub envelope: EnvelopeKind,
    /// signatures on the wire (legacy / v0: the shortvec count; v1: `header[0]`)
    pub n_sigs: u8,
    /// `header[0]`: the first `n_required` static keys are the signers
    pub n_required: u8,
    /// the first signature (the transaction id); meaningful only when `n_sigs > 0`
    pub sig_off: usize,
    /// the static account keys: `n_keys × 32` bytes from here
    pub keys_off: usize,
    pub n_keys: usize,
    /// v0 only: the message cites at least one address lookup table
    pub has_lookups: bool,
    /// the signed message: `msg_off .. msg_off + msg_len`
    pub msg_off: usize,
    pub msg_len: usize,
}

impl TxMeta {
    /// The transaction id.
    pub fn signature<'a>(&self, tx: &'a [u8]) -> Option<&'a [u8]> {
        if self.n_sigs == 0 {
            return None;
        }
        tx.get(self.sig_off..self.sig_off + 64)
    }

    /// Signature `i` (it signs the message with static key `i`).
    pub fn signature_at<'a>(&self, tx: &'a [u8], i: usize) -> Option<&'a [u8]> {
        if i >= self.n_sigs as usize {
            return None;
        }
        tx.get(self.sig_off + 64 * i..self.sig_off + 64 * (i + 1))
    }

    /// Static key `i`.
    pub fn key<'a>(&self, tx: &'a [u8], i: usize) -> Option<&'a [u8; 32]> {
        if i >= self.n_keys {
            return None;
        }
        tx.get(self.keys_off + 32 * i..self.keys_off + 32 * (i + 1)).and_then(|s| s.try_into().ok())
    }

    /// How many static keys are signers (`header[0]`, bounded by the keys there are).
    pub fn n_signers(&self) -> usize {
        (self.n_required as usize).min(self.n_keys)
    }

    /// The bytes every signature signs.
    pub fn message<'a>(&self, tx: &'a [u8]) -> Option<&'a [u8]> {
        tx.get(self.msg_off..self.msg_off + self.msg_len)
    }
}

/// Why bytes are not a transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanError {
    /// a first byte that is neither a signature count nor `0x81`
    Discriminator,
    /// a versioned message that is not v0 behind signatures
    MessageVersion,
    /// a shortvec longer than three bytes, past `u16`, or with a zero continuation byte
    ShortVec,
    /// v1: unknown config bits, or one of the two priority-fee bits alone
    ConfigMask,
    /// the layout runs past `MAX_TX_BYTES`
    TooLong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scan {
    Tx(TxMeta),
    /// the prefix ends inside the transaction: more bytes are needed
    Need,
    Bad(ScanError),
}

enum Step<T> {
    Ok(T),
    Need,
    Bad(ScanError),
}

macro_rules! step {
    ($e:expr) => {
        match $e {
            Step::Ok(v) => v,
            Step::Need => return Scan::Need,
            Step::Bad(e) => return Scan::Bad(e),
        }
    };
}

/// A `ShortU16` at `off`: `(value, next offset)`.  One to three bytes, seven bits each, low
/// group first; the canonical form only (the reference reader refuses an alias such as
/// `0x80 0x00`, and a third byte above 3 overflows `u16`).
#[inline]
fn shortvec(b: &[u8], off: usize) -> Step<(usize, usize)> {
    let Some(&b0) = b.get(off) else { return Step::Need };
    if b0 & 0x80 == 0 {
        return Step::Ok((b0 as usize, off + 1));
    }
    let Some(&b1) = b.get(off + 1) else { return Step::Need };
    if b1 & 0x80 == 0 {
        if b1 == 0 {
            return Step::Bad(ScanError::ShortVec);
        }
        return Step::Ok(((b0 & 0x7f) as usize | (b1 as usize) << 7, off + 2));
    }
    let Some(&b2) = b.get(off + 2) else { return Step::Need };
    if b2 == 0 || b2 > 3 {
        return Step::Bad(ScanError::ShortVec);
    }
    Step::Ok(((b0 & 0x7f) as usize | ((b1 & 0x7f) as usize) << 7 | (b2 as usize) << 14, off + 3))
}

/// `off` bytes must exist; past the bound it is not a transaction at all.
#[inline]
fn reach(b: &[u8], off: usize) -> Step<()> {
    if off > MAX_TX_BYTES {
        Step::Bad(ScanError::TooLong)
    } else if b.len() < off {
        Step::Need
    } else {
        Step::Ok(())
    }
}

/// Scans the transaction that starts at `b[0]`; bytes behind it are ignored.
pub fn scan_tx(b: &[u8]) -> Scan {
    let Some(&d) = b.first() else { return Scan::Need };
    if d == 0x81 {
        return scan_v1(b);
    }
    if d & 0x80 != 0 {
        return Scan::Bad(ScanError::Discriminator);
    }
    // legacy / v0: `d` is the one-byte shortvec signature count
    let n_sigs = d as usize;
    let msg_off = 1 + 64 * n_sigs;
    let mut off = msg_off;
    step!(reach(b, off + 1));
    let envelope = if b[off] & 0x80 != 0 {
        if b[off] != 0x80 {
            return Scan::Bad(ScanError::MessageVersion);
        }
        off += 1;
        EnvelopeKind::V0
    } else {
        EnvelopeKind::Legacy
    };
    step!(reach(b, off + 3));
    let n_required = b[off];
    off += 3;
    let (n_keys, o) = step!(shortvec(b, off));
    let keys_off = o;
    off = o + 32 * n_keys + 32;
    step!(reach(b, off));
    let (n_ix, o) = step!(shortvec(b, off));
    off = o;
    for _ in 0..n_ix {
        off += 1;
        step!(reach(b, off));
        let (n, o) = step!(shortvec(b, off));
        off = o + n;
        step!(reach(b, off));
        let (n, o) = step!(shortvec(b, off));
        off = o + n;
        step!(reach(b, off));
    }
    let mut has_lookups = false;
    if envelope == EnvelopeKind::V0 {
        let (n_lookups, o) = step!(shortvec(b, off));
        off = o;
        has_lookups = n_lookups > 0;
        for _ in 0..n_lookups {
            off += 32;
            step!(reach(b, off));
            let (n, o) = step!(shortvec(b, off));
            off = o + n;
            step!(reach(b, off));
            let (n, o) = step!(shortvec(b, off));
            off = o + n;
            step!(reach(b, off));
        }
    }
    step!(reach(b, off));
    Scan::Tx(TxMeta { len: off, envelope, n_sigs: d, n_required, sig_off: 1, keys_off, n_keys, has_lookups, msg_off, msg_len: off - msg_off })
}

fn scan_v1(b: &[u8]) -> Scan {
    step!(reach(b, V1_FIXED));
    let n_required = b[1];
    let mask = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    let fee_bits = mask & V1_PRIORITY_FEE;
    if mask & !V1_KNOWN != 0 || (fee_bits != 0 && fee_bits != V1_PRIORITY_FEE) {
        return Scan::Bad(ScanError::ConfigMask);
    }
    let n_ix = b[40] as usize;
    let n_keys = b[41] as usize;
    let keys_off = V1_FIXED;
    let mut off = keys_off + 32 * n_keys;
    if fee_bits == V1_PRIORITY_FEE {
        off += 8;
    }
    for bit in [V1_CU_LIMIT, V1_LOADED_DATA, V1_HEAP] {
        if mask & bit != 0 {
            off += 4;
        }
    }
    let headers = off;
    off += 4 * n_ix;
    step!(reach(b, off));
    for i in 0..n_ix {
        let h = headers + 4 * i;
        off += b[h + 1] as usize + u16::from_le_bytes([b[h + 2], b[h + 3]]) as usize;
    }
    let msg_len = off;
    off += 64 * n_required as usize;
    step!(reach(b, off));
    Scan::Tx(TxMeta { len: off, envelope: EnvelopeKind::V1, n_sigs: n_required, n_required, sig_off: msg_len, keys_off, n_keys, has_lookups: false, msg_off: 0, msg_len })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::test_support::*;
    use crate::envelope::TxView;
    use solana_message::compiled_instruction::CompiledInstruction;
    use solana_pubkey::Pubkey;
    use solana_signer::Signer;
    use solana_transaction::versioned::VersionedTransaction;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    fn meta_of(bytes: &[u8]) -> TxMeta {
        match scan_tx(bytes) {
            Scan::Tx(m) => m,
            other => panic!("not a transaction: {other:?}"),
        }
    }

    /// The scanner against the reference reader on one transaction: the same length, the same
    /// signature, signers, key count and envelope; `Need` on every strict prefix; the same answer
    /// with bytes behind it; and the signed message verifies under the first signer.
    fn check(bytes: &[u8]) -> TxMeta {
        let m = meta_of(bytes);
        assert_eq!(m.len, bytes.len(), "length");
        let tx: VersionedTransaction = wincode::deserialize_exact(bytes).expect("the reference reader accepts it");
        let v = TxView::from_tx(&tx);
        assert_eq!(m.envelope, v.envelope);
        assert_eq!(m.n_sigs, v.n_signatures);
        assert_eq!(m.n_required, v.n_signers);
        assert_eq!(m.n_keys, v.keys.len());
        assert_eq!(m.has_lookups, !v.lookups.is_empty());
        assert_eq!(m.signature(bytes), tx.signatures.first().map(|s| s.as_ref()));
        for (i, k) in v.keys.iter().enumerate() {
            assert_eq!(m.key(bytes, i), Some(&k.to_bytes()), "key {i}");
        }
        assert_eq!(m.key(bytes, v.keys.len()), None);
        assert_eq!(m.message(bytes).map(|s| s.to_vec()), Some(tx.message.serialize()), "the signed message");
        for cut in 0..bytes.len() {
            assert_eq!(scan_tx(&bytes[..cut]), Scan::Need, "prefix of {cut} / {} bytes", bytes.len());
        }
        let mut longer = bytes.to_vec();
        longer.extend_from_slice(&[0x81, 0x01, 0x7f, 0xff, 0x00, 0x05]);
        assert_eq!(scan_tx(&longer), Scan::Tx(m), "bytes behind the transaction are not read");
        m
    }

    #[test]
    fn scanner_agrees_with_the_reference_reader_on_built_transactions() {
        let payer = kp(1);
        let second = kp(2);
        // legacy: one and two signers, zero to several instructions, data past the one-byte shortvec
        for n_ix in 0..5usize {
            for data_len in [0usize, 1, 127, 128, 300] {
                let ixs: Vec<_> = (0..n_ix).map(|i| ix(pk(0x50 + i as u8), &[(pk(0x10), true, false), (payer.pubkey(), true, true)], vec![i as u8; data_len])).collect();
                let tx = legacy_tx(&payer, &[], &ixs);
                let bytes = wire(&tx);
                if bytes.len() > 1232 {
                    continue;
                }
                let m = check(&bytes);
                assert_eq!(m.envelope, EnvelopeKind::Legacy);
                assert_eq!(m.n_signers(), 1);
                assert!(tx.signatures[0].verify(payer.pubkey().as_ref(), m.message(&bytes).unwrap()), "the message range is what was signed");
            }
        }
        let two = legacy_tx(&payer, &[&second], &[ix(pk(0x50), &[(second.pubkey(), true, true), (payer.pubkey(), true, true)], vec![9; 40])]);
        let bytes = wire(&two);
        let m = check(&bytes);
        assert_eq!((m.n_sigs, m.n_signers()), (2, 2));
        assert_eq!(m.signature_at(&bytes, 1), Some(two.signatures[1].as_ref()));
        assert_eq!(m.signature_at(&bytes, 2), None);
        assert!(two.signatures[1].verify(second.pubkey().as_ref(), m.message(&bytes).unwrap()));

        // v0: with and without lookups
        for (w, r) in [(0u8, 0u8), (1, 1), (3, 0), (0, 5)] {
            let ixs = vec![CompiledInstruction { program_id_index: 1, accounts: vec![0, 2], data: vec![7; 33] }];
            let tx = v0_tx_with_lookup(&payer, vec![pk(0x50), pk(0x51)], pk(0x77), w, r, ixs);
            let m = check(&wire(&tx));
            assert_eq!(m.envelope, EnvelopeKind::V0);
            // the builder always cites one table, even an empty one
            assert!(m.has_lookups);
        }

        // v1: one and two signers, the config values that are set, instruction data past 255 bytes
        for data_len in [0usize, 1, 255, 256, 1500, 3000] {
            let a = ix(pk(0x50), &[(pk(0x10), true, false), (payer.pubkey(), true, true)], vec![3; data_len]);
            let b = ix(pk(0x51), &[(second.pubkey(), false, true), (pk(0x11), false, false)], vec![9]);
            let tx = v1_tx(&payer, &[&second], &[a, b]);
            let bytes = wire(&tx);
            let m = check(&bytes);
            assert_eq!(m.envelope, EnvelopeKind::V1);
            assert_eq!((m.n_sigs, m.n_signers()), (2, 2));
            assert_eq!(m.sig_off, bytes.len() - 128, "v1 signatures are the last bytes");
            assert!(tx.signatures[0].verify(payer.pubkey().as_ref(), m.message(&bytes).unwrap()), "v1: the message includes its 0x81 prefix");
            assert!(tx.signatures[1].verify(second.pubkey().as_ref(), m.message(&bytes).unwrap()));
        }
    }

    #[test]
    fn scanner_refuses_what_the_reference_reader_refuses() {
        // a first byte with the top bit set that is not 0x81
        for d in [0x80u8, 0x82, 0xff] {
            assert_eq!(scan_tx(&[d, 0, 0, 0]), Scan::Bad(ScanError::Discriminator));
            assert!(wincode::deserialize::<VersionedTransaction>(&[d; 300]).is_err());
        }
        // a versioned message other than v0 behind a signature count
        let payer = kp(1);
        let mut bytes = wire(&v0_tx_with_lookup(&payer, vec![pk(0x50)], pk(0x77), 1, 0, vec![CompiledInstruction { program_id_index: 1, accounts: vec![0], data: vec![] }]));
        assert_eq!(bytes[65], 0x80);
        bytes[65] = 0x81;
        assert_eq!(scan_tx(&bytes), Scan::Bad(ScanError::MessageVersion));
        assert!(wincode::deserialize::<VersionedTransaction>(&bytes).is_err());
        bytes[65] = 0x82;
        assert_eq!(scan_tx(&bytes), Scan::Bad(ScanError::MessageVersion));
        // v1 config mask: an unknown bit, and half of the priority-fee pair
        let good = wire(&v1_tx(&payer, &[], &[ix(pk(0x50), &[(payer.pubkey(), true, true)], vec![1])]));
        for bad_mask in [0b10_0000u32, 0b01, 0b10, 0x8000_0000] {
            let mut b = good.clone();
            b[4..8].copy_from_slice(&bad_mask.to_le_bytes());
            assert_eq!(scan_tx(&b), Scan::Bad(ScanError::ConfigMask), "mask {bad_mask:#b}");
            assert!(wincode::deserialize::<VersionedTransaction>(&b).is_err(), "the reference refuses mask {bad_mask:#b} too");
        }
        // shortvec aliases and overflow
        assert!(matches!(shortvec(&[0x80, 0x00], 0), Step::Bad(ScanError::ShortVec)));
        assert!(matches!(shortvec(&[0x80, 0x80, 0x00], 0), Step::Bad(ScanError::ShortVec)));
        assert!(matches!(shortvec(&[0xff, 0xff, 0x04], 0), Step::Bad(ScanError::ShortVec)));
        assert!(matches!(shortvec(&[0xff, 0xff, 0x03], 0), Step::Ok((0xffff, 3))));
        assert!(matches!(shortvec(&[0x80, 0x01], 0), Step::Ok((128, 2))));
        assert!(matches!(shortvec(&[0x7f], 0), Step::Ok((127, 1))));
        assert!(matches!(shortvec(&[0x80], 0), Step::Need));
        assert!(matches!(shortvec(&[], 0), Step::Need));
        // a layout that runs past the bound is refused while it is still incomplete: 127
        // signatures (8,129 bytes) can never be a transaction
        assert_eq!(scan_tx(&[0x7f; 64]), Scan::Bad(ScanError::TooLong));
        // empty input needs bytes
        assert_eq!(scan_tx(&[]), Scan::Need);
    }

    /// Real mainnet transactions (block 452,914,319, fetched 2026-10-03 with `getBlock`, base64):
    /// every one scans to its exact length and to the reference reader's fields.
    #[test]
    fn scanner_agrees_with_the_reference_reader_on_mainnet_transactions() {
        use base64::Engine as _;
        let text = include_str!("../../../tests/fixtures/mainnet_txs_452914319.jsonl");
        let (mut legacy, mut v0, mut v1, mut with_lookups) = (0, 0, 0, 0);
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let v: serde_json::Value = serde_json::from_str(line).expect("fixture line");
            let bytes = base64::engine::general_purpose::STANDARD.decode(v["b64"].as_str().expect("b64")).expect("base64");
            let m = check(&bytes);
            match m.envelope {
                EnvelopeKind::Legacy => legacy += 1,
                EnvelopeKind::V0 => v0 += 1,
                EnvelopeKind::V1 => v1 += 1,
            }
            if m.has_lookups {
                with_lookups += 1;
            }
            assert_eq!(v["v"].as_str(), Some(match m.envelope { EnvelopeKind::Legacy => "legacy", EnvelopeKind::V0 => "0", EnvelopeKind::V1 => "1" }), "the RPC's version");
        }
        assert!(legacy >= 100 && v0 >= 100 && v1 >= 50, "the sample covers the three envelopes: {legacy} / {v0} / {v1}");
        assert!(with_lookups >= 50, "and v0 messages with lookup tables: {with_lookups}");
    }
}
