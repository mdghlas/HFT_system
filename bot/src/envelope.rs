//! Envelope parsing (bot/SPEC.md §4.1): raw wire bytes → `TxView` through
//! `wincode::deserialize::<VersionedTransaction>`, which handles legacy, v0 and v1 — the path the
//! harness proved in LiteSVM with sigverify (`bot/facts/crate_deps.md:102-104, 159-161`).  No
//! hand-written byte rule is written against the live v1 layout (it is [open],
//! `crate_deps.md:332-333`); the zero-allocation hand parser is Phase 4.
//!
//! The envelope kind is read from the first byte BEFORE anything else (`terminals.md:52-55`,
//! trap 9): `0x81` v1, else after the shortvec signatures a message byte `0x80` is v0 and
//! `< 0x80` legacy.  `wincode`'s reader does exactly that (`solana-transaction 4.1.6`
//! `versioned/mod.rs:393-450`); this module reports the kind from `tx.version()`.
//!
//! An account index ≥ `keys.len()` names an ALT-LOADED address, which a raw pre-confirmation frame
//! does not carry.  Since `docs/DECISIONS.md` 46 those are filled from the lookup-table cache
//! (`crate::alt::AltCache`, re-exported below) into `TxView::loaded`, and only what the cache could
//! not name stays unresolved — a DISCARD, never a guess and never a blocking fetch.  SPEC §4.1's
//! "no ALT cache in Phase 2" is SUPERSEDED by decision 46, which made the cache required.

use solana_message::VersionedMessage;
use solana_pubkey::Pubkey;
use solana_transaction::versioned::{TransactionVersion, VersionedTransaction};

use crate::types::EnvelopeKind;

/// The lookup-table cache lives in `crate::alt` (decision 46(f) names this file; the type is a
/// module of its own so this one stays inside the 900-line rule) and is re-exported here because
/// this is where the resolution it feeds belongs.
pub use crate::alt::{AltCache, Resolution};

/// One compiled instruction (SPEC §4.1 `CompiledIx`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledIx {
    pub program: u8,
    pub accounts: Vec<u8>,
    pub data: Vec<u8>,
}

/// One address-table lookup of a v0 message: `(table, writable indexes, readonly indexes)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup {
    pub table: Pubkey,
    pub writable: Vec<u8>,
    pub readonly: Vec<u8>,
}

/// The parsed transaction (SPEC §4.1): static keys only (v1: all keys are static), signers =
/// `keys[0..n_signers]`, fee payer = `keys[0]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxView {
    pub envelope: EnvelopeKind,
    /// the first signature = the transaction id (`terminals.md:291-293`); zero when the
    /// transaction carries none (a malformed frame the reader still accepted)
    pub signature: [u8; 64],
    pub n_signatures: u8,
    pub keys: Vec<Pubkey>,
    pub n_signers: u8,
    /// `[required signatures, readonly signed, readonly unsigned]`
    pub header: [u8; 3],
    pub lookups: Vec<Lookup>,
    pub ixs: Vec<CompiledIx>,
    /// The ALT-loaded addresses, in the runtime's order — every lookup's writable indices in
    /// lookup order, then every lookup's readonly indices [doc: `program/facts/runtime_rules.md:507-514`].
    /// Empty until `AltCache::resolve_into` runs (it runs only once a listed signer is found, and
    /// an ALT address can never be a signer, so that test is exact on the static keys alone).
    /// `None` at a position = the cache could not name it → `Discard` (decision 46(a)).
    pub loaded: Vec<Option<Pubkey>>,
    /// v1 only: the message's `TransactionConfig` (`priority_fee`, `compute_unit_limit`,
    /// `loaded_accounts_data_size_limit`, `heap_size`) — recorded, never decided on
    pub v1_config: Option<V1Config>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct V1Config {
    pub priority_fee: Option<u64>,
    pub compute_unit_limit: Option<u32>,
    pub loaded_accounts_data_size_limit: Option<u32>,
    pub heap_size: Option<u32>,
}

/// Why bytes did not become a `TxView` (→ `Discard(Envelope)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeError {
    Empty,
    /// `wincode` refused the bytes (the reader's own message)
    Deserialize(String),
    /// bytes remained after the transaction — a frame that is not one transaction
    Trailing(usize),
}

impl std::fmt::Display for EnvelopeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EnvelopeError::Empty => f.write_str("empty frame"),
            EnvelopeError::Deserialize(e) => write!(f, "wincode: {e}"),
            EnvelopeError::Trailing(n) => write!(f, "{n} trailing bytes after the transaction"),
        }
    }
}

impl std::error::Error for EnvelopeError {}

impl TxView {
    /// Parses one transaction's wire bytes (WS: the base64 payload; preconf: `frame[18..]`).
    pub fn parse(bytes: &[u8]) -> Result<TxView, EnvelopeError> {
        if bytes.is_empty() {
            return Err(EnvelopeError::Empty);
        }
        // `deserialize_exact` refuses trailing bytes: a frame is exactly one transaction
        let tx: VersionedTransaction = match wincode::deserialize_exact(bytes) {
            Ok(t) => t,
            Err(e) => {
                // distinguish "too many bytes" from a layout error for the counters
                return match wincode::deserialize::<VersionedTransaction>(bytes) {
                    Ok(_) => Err(EnvelopeError::Trailing(trailing_len(bytes))),
                    Err(_) => Err(EnvelopeError::Deserialize(format!("{e:?}"))),
                };
            }
        };
        Ok(Self::from_tx(&tx))
    }

    /// The view of an already-decoded transaction (the templates' own output, tests).
    pub fn from_tx(tx: &VersionedTransaction) -> TxView {
        let envelope = match tx.version() {
            TransactionVersion::Legacy(_) => EnvelopeKind::Legacy,
            TransactionVersion::Number(0) => EnvelopeKind::V0,
            TransactionVersion::Number(_) => EnvelopeKind::V1,
        };
        let mut signature = [0u8; 64];
        if let Some(s) = tx.signatures.first() {
            signature.copy_from_slice(s.as_ref());
        }
        let header = tx.message.header();
        let (lookups, v1_config) = match &tx.message {
            VersionedMessage::Legacy(_) => (Vec::new(), None),
            VersionedMessage::V0(m) => (
                m.address_table_lookups
                    .iter()
                    .map(|l| Lookup { table: l.account_key, writable: l.writable_indexes.clone(), readonly: l.readonly_indexes.clone() })
                    .collect(),
                None,
            ),
            VersionedMessage::V1(m) => (
                Vec::new(),
                Some(V1Config {
                    priority_fee: m.config.priority_fee,
                    compute_unit_limit: m.config.compute_unit_limit,
                    loaded_accounts_data_size_limit: m.config.loaded_accounts_data_size_limit,
                    heap_size: m.config.heap_size,
                }),
            ),
        };
        TxView {
            envelope,
            signature,
            n_signatures: tx.signatures.len() as u8,
            keys: tx.message.static_account_keys().to_vec(),
            n_signers: header.num_required_signatures,
            header: [header.num_required_signatures, header.num_readonly_signed_accounts, header.num_readonly_unsigned_accounts],
            lookups,
            ixs: tx
                .message
                .instructions()
                .iter()
                .map(|ix| CompiledIx { program: ix.program_id_index, accounts: ix.accounts.clone(), data: ix.data.clone() })
                .collect(),
            loaded: Vec::new(),
            v1_config,
        }
    }

    /// The signers: `keys[0..n_signers]` (SPEC §4.2 step 1).
    pub fn signers(&self) -> &[Pubkey] {
        let n = (self.n_signers as usize).min(self.keys.len());
        &self.keys[..n]
    }

    /// The fee payer, `keys[0]`.
    pub fn payer(&self) -> Option<&Pubkey> {
        self.keys.first()
    }

    /// Resolves an account index against the static keys, then the ALT-loaded addresses the cache
    /// filled; `None` = the cache could not name it, or the index is past the message.
    pub fn key(&self, index: u8) -> Option<&Pubkey> {
        let i = index as usize;
        if i < self.keys.len() {
            return self.keys.get(i);
        }
        self.loaded.get(i - self.keys.len()).and_then(|k| k.as_ref())
    }

    /// `true` when the index names an ALT-loaded address rather than a static key (decision
    /// 46(e)'s question, asked of one index).
    pub fn is_loaded_index(&self, index: u8) -> bool {
        (index as usize) >= self.keys.len()
    }

    /// `true` when every index of the instruction resolves (statically or from the cache).
    pub fn fully_resolved(&self, ix: &CompiledIx) -> bool {
        self.key(ix.program).is_some() && ix.accounts.iter().all(|&a| self.key(a).is_some())
    }

    /// The instruction's program, or `None` when its index is unresolved.
    pub fn program_of(&self, ix: &CompiledIx) -> Option<&Pubkey> {
        self.key(ix.program)
    }

    /// The number of loaded (ALT) addresses the message expects, from the lookups alone.
    pub fn n_loaded(&self) -> usize {
        self.lookups.iter().map(|l| l.writable.len() + l.readonly.len()).sum()
    }
}

fn trailing_len(bytes: &[u8]) -> usize {
    // the lenient reader accepted a prefix: its canonical re-serialisation is what it consumed
    match wincode::deserialize::<VersionedTransaction>(bytes).ok().and_then(|tx| wincode::serialize(&tx).ok()) {
        Some(w) => bytes.len().saturating_sub(w.len()),
        None => 0,
    }
}

#[cfg(test)]
pub mod test_support {
    //! Builders shared by the envelope, detector and stream tests (`#[cfg(test)]`); the
    //! integration tests carry their own copy in `tests/common.rs`.
    use solana_hash::Hash;
    use solana_instruction::{AccountMeta, Instruction};
    use solana_keypair::Keypair;
    use solana_message::{v0, v1, VersionedMessage};
    use solana_pubkey::Pubkey;
    use solana_signer::Signer;
    use solana_transaction::versioned::VersionedTransaction;

    /// A deterministic keypair from one byte.
    pub fn kp(b: u8) -> Keypair {
        Keypair::new_from_array([b; 32])
    }

    pub fn ix(program: Pubkey, accounts: &[(Pubkey, bool, bool)], data: Vec<u8>) -> Instruction {
        Instruction {
            program_id: program,
            accounts: accounts
                .iter()
                .map(|(k, w, s)| if *w { AccountMeta::new(*k, *s) } else { AccountMeta::new_readonly(*k, *s) })
                .collect(),
            data,
        }
    }

    pub fn legacy_tx(payer: &Keypair, extra_signers: &[&Keypair], ixs: &[Instruction]) -> VersionedTransaction {
        let msg = solana_message::Message::new_with_blockhash(ixs, Some(&payer.pubkey()), &Hash::new_from_array([9; 32]));
        let mut signers: Vec<&Keypair> = vec![payer];
        signers.extend_from_slice(extra_signers);
        VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &signers).expect("sign legacy")
    }

    pub fn v1_tx(payer: &Keypair, extra_signers: &[&Keypair], ixs: &[Instruction]) -> VersionedTransaction {
        let config = v1::TransactionConfig::empty().with_compute_unit_limit(100_000).with_priority_fee(1_000);
        let msg = v1::Message::try_compile_with_config(&payer.pubkey(), ixs, Hash::new_from_array([9; 32]), config).expect("v1");
        let mut signers: Vec<&Keypair> = vec![payer];
        signers.extend_from_slice(extra_signers);
        VersionedTransaction::try_new(VersionedMessage::V1(msg), &signers).expect("sign v1")
    }

    /// A v0 message with one lookup table whose loaded addresses are referenced by `ixs`
    /// (indexes ≥ the static count); built by hand because the compiler needs the table contents.
    pub fn v0_tx_with_lookup(payer: &Keypair, static_keys: Vec<Pubkey>, table: Pubkey, n_writable: u8, n_readonly: u8, ixs: Vec<solana_message::compiled_instruction::CompiledInstruction>) -> VersionedTransaction {
        let mut keys = vec![payer.pubkey()];
        keys.extend(static_keys);
        let msg = v0::Message {
            header: solana_message::MessageHeader { num_required_signatures: 1, num_readonly_signed_accounts: 0, num_readonly_unsigned_accounts: 0 },
            account_keys: keys,
            recent_blockhash: Hash::new_from_array([9; 32]),
            instructions: ixs,
            address_table_lookups: vec![v0::MessageAddressTableLookup {
                account_key: table,
                writable_indexes: (0..n_writable).collect(),
                readonly_indexes: (0..n_readonly).collect(),
            }],
        };
        VersionedTransaction::try_new(VersionedMessage::V0(msg), &[payer]).expect("sign v0")
    }

    pub fn wire(tx: &VersionedTransaction) -> Vec<u8> {
        wincode::serialize(tx).expect("wire")
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use solana_message::compiled_instruction::CompiledInstruction;
    use solana_signer::Signer;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    #[test]
    fn legacy_roundtrip() {
        let payer = kp(1);
        let tx = legacy_tx(&payer, &[], &[ix(pk(0x50), &[(pk(0x10), true, false), (payer.pubkey(), true, true)], vec![1, 2, 3])]);
        let bytes = wire(&tx);
        let v = TxView::parse(&bytes).expect("legacy");
        assert_eq!(v.envelope, EnvelopeKind::Legacy);
        assert_eq!(v.n_signers, 1);
        assert_eq!(v.signers(), &[payer.pubkey()]);
        assert_eq!(v.ixs.len(), 1);
        assert_eq!(v.ixs[0].data, vec![1, 2, 3]);
        assert_eq!(v.program_of(&v.ixs[0]), Some(&pk(0x50)));
        assert!(v.lookups.is_empty());
        assert_eq!(v.v1_config, None);
        assert_eq!(v.signature[..], tx.signatures[0].as_ref()[..]);
        assert_eq!(v, TxView::from_tx(&tx));
        // the first byte is the shortvec signature count (1), not a version byte
        assert_eq!(bytes[0], 1);
        assert!(bytes[65] < 0x80, "legacy message header byte");
    }

    #[test]
    fn v0_with_lookups() {
        let payer = kp(2);
        let table = pk(0x77);
        // static keys: payer, program; instruction reads accounts 2, 3 = loaded addresses
        let ixs = vec![CompiledInstruction { program_id_index: 1, accounts: vec![2, 3], data: vec![7] }];
        let tx = v0_tx_with_lookup(&payer, vec![pk(0x50)], table, 1, 1, ixs);
        let bytes = wire(&tx);
        assert_eq!(bytes[0], 1);
        assert_eq!(bytes[65], 0x80, "v0 version byte after one signature");
        let v = TxView::parse(&bytes).expect("v0");
        assert_eq!(v.envelope, EnvelopeKind::V0);
        assert_eq!(v.lookups.len(), 1);
        assert_eq!(v.lookups[0].table, table);
        assert_eq!(v.n_loaded(), 2);
        assert_eq!(v.keys.len(), 2);
    }

    #[test]
    fn v0_alt_index_unresolved_flagged() {
        let payer = kp(2);
        let ixs = vec![CompiledInstruction { program_id_index: 1, accounts: vec![2, 3], data: vec![7] }];
        let tx = v0_tx_with_lookup(&payer, vec![pk(0x50)], pk(0x77), 1, 1, ixs);
        let v = TxView::parse(&wire(&tx)).expect("v0");
        // the instruction is kept, its loaded indexes are unresolved
        assert_eq!(v.ixs.len(), 1);
        assert!(v.program_of(&v.ixs[0]).is_some());
        assert_eq!(v.key(2), None);
        assert_eq!(v.key(3), None);
        assert!(!v.fully_resolved(&v.ixs[0]));
        // an unresolved PROGRAM index too
        let ixs = vec![CompiledInstruction { program_id_index: 2, accounts: vec![0], data: vec![] }];
        let tx = v0_tx_with_lookup(&payer, vec![pk(0x50)], pk(0x77), 1, 0, ixs);
        let v = TxView::parse(&wire(&tx)).expect("v0");
        assert_eq!(v.program_of(&v.ixs[0]), None);
    }

    #[test]
    fn v1_two_instructions_roundtrip() {
        let payer = kp(3);
        let second = kp(4);
        let a = ix(pk(0x50), &[(pk(0x10), true, false), (payer.pubkey(), true, true)], vec![1, 2, 3, 4, 5]);
        let b = ix(pk(0x51), &[(second.pubkey(), false, true), (pk(0x11), false, false)], vec![9]);
        let tx = v1_tx(&payer, &[&second], &[a, b]);
        let bytes = wire(&tx);
        // first byte 0x81, signatures at the tail: the last 128 bytes are the two signatures
        assert_eq!(bytes[0], 0x81);
        assert_eq!(bytes[1], 2, "header[0] = required signatures");
        let n = bytes.len();
        assert_eq!(&bytes[n - 128..n - 64], tx.signatures[0].as_ref());
        assert_eq!(&bytes[n - 64..], tx.signatures[1].as_ref());
        assert_eq!(n, tx.message.serialize().len() + 128);
        let v = TxView::parse(&bytes).expect("v1");
        assert_eq!(v.envelope, EnvelopeKind::V1);
        assert_eq!(v.n_signers, 2);
        assert_eq!(v.n_signatures, 2);
        assert_eq!(v.signers(), &[payer.pubkey(), second.pubkey()]);
        assert_eq!(v.ixs.len(), 2);
        assert_eq!(v.ixs[0].data, vec![1, 2, 3, 4, 5]);
        assert_eq!(v.ixs[1].data, vec![9]);
        assert_eq!(v.program_of(&v.ixs[0]), Some(&pk(0x50)));
        assert_eq!(v.program_of(&v.ixs[1]), Some(&pk(0x51)));
        assert!(v.lookups.is_empty());
        let c = v.v1_config.expect("config");
        assert_eq!(c.compute_unit_limit, Some(100_000));
        assert_eq!(c.priority_fee, Some(1_000));
        assert!(v.ixs.iter().all(|i| v.fully_resolved(i)), "v1 has no lookup tables");
        // decoded back to the same view as the in-memory transaction
        assert_eq!(v, TxView::from_tx(&tx));
        // and re-serialising the decoded transaction reproduces the bytes
        let back: VersionedTransaction = wincode::deserialize(&bytes).expect("back");
        assert_eq!(wincode::serialize(&back).expect("re"), bytes);
    }

    #[test]
    fn shortvec_count_129_is_not_v1() {
        // the scorer's failure (`scorer_changes.md:60-62`): a v1 body starts `81 01`, which a
        // shortvec-first reader takes as 129 signatures.  The bot's reader dispatches on the
        // first byte: `81 01 …` is a v1 transaction with ONE signer.
        let payer = kp(5);
        let tx = v1_tx(&payer, &[], &[ix(pk(0x50), &[(payer.pubkey(), true, true)], vec![1])]);
        let bytes = wire(&tx);
        assert_eq!(&bytes[..2], &[0x81, 0x01]);
        let v = TxView::parse(&bytes).expect("v1 with one signer");
        assert_eq!(v.envelope, EnvelopeKind::V1);
        assert_eq!(v.n_signers, 1);
        assert_eq!(v.n_signatures, 1);
        // and a legacy body with a real shortvec count of 1 is still legacy
        let l = legacy_tx(&payer, &[], &[ix(pk(0x50), &[(payer.pubkey(), true, true)], vec![1])]);
        assert_eq!(TxView::parse(&wire(&l)).expect("legacy").envelope, EnvelopeKind::Legacy);
    }

    #[test]
    fn garbage_is_discard_envelope() {
        assert_eq!(TxView::parse(&[]), Err(EnvelopeError::Empty));
        assert!(matches!(TxView::parse(&[0x81, 0x01, 0x00]), Err(EnvelopeError::Deserialize(_))));
        assert!(matches!(TxView::parse(&[0x01; 40]), Err(EnvelopeError::Deserialize(_))));
        assert!(matches!(TxView::parse(&[0xff; 300]), Err(EnvelopeError::Deserialize(_))));
        // a valid transaction followed by junk is not one transaction
        let payer = kp(6);
        let mut bytes = wire(&legacy_tx(&payer, &[], &[ix(pk(0x50), &[(payer.pubkey(), true, true)], vec![1])]));
        bytes.extend_from_slice(&[0, 0, 0]);
        assert_eq!(TxView::parse(&bytes), Err(EnvelopeError::Trailing(3)));
        // a truncated v1 body
        let v1 = wire(&v1_tx(&payer, &[], &[ix(pk(0x50), &[(payer.pubkey(), true, true)], vec![1])]));
        assert!(TxView::parse(&v1[..v1.len() - 10]).is_err());
    }
}
