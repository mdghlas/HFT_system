//! The shared enums of bot/SPEC.md §2 that more than one module reads.
//!
//! [design] SPEC §1 names no file for these (it lists them under §2 "Types"); they live here so
//! that `wire`, `templates`, `landing` and the later stream / detector modules agree on one
//! definition without a dependency cycle.  Field and variant names are the binding ones of §2.

use serde::{Deserialize, Serialize};

/// A transaction index the frame did not carry (WS `transactionIndex` absent, `engine.rs:577`
/// `missing_txi` counts the same case on the scorer).  Internally it sorts LAST, which is what
/// "unknown position in the block" must mean for the fill-order tests.
pub const TXI_UNKNOWN: u32 = u32::MAX;

/// The same index as the SCORER writes it into a row's join key: `transaction_index.unwrap_or(0)`
/// with a separate `has_transaction_index` flag (`scorer/src/decode.rs:873-874, 905-906`).  The
/// five-field key `(lane, m, s, lead_u, lead_txi)` (`facts/streams.md:284`) only joins if both
/// sides spell the unknown case the same way; a bot line carrying 4,294,967,295 where the row
/// carries 0 drops that trigger out of every §11 row without a counter.
pub fn join_txi(txi: u32) -> u32 {
    if txi == TXI_UNKNOWN {
        0
    } else {
        txi
    }
}

/// The two trigger lanes (SPEC §2): W = a listed wallet's buy, C = a listed creator's launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lane {
    W,
    C,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    Buy,
    Sell,
}

/// Where a position's liquidity is: the bonding curve, or the PumpSwap pool after graduation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Venue {
    Curve,
    Amm,
}

/// The stream a frame arrived on (SPEC §2, §3).
///
/// Roles since 2026-10-03 (DECISIONS 91): `Preconf`, `Shred` and `Preproc` are TRIGGER feeds —
/// they carry a listed wallet's signed transaction and nothing else (no events, no account
/// state); `Laser` and `Ws` are the BACKBONE — events, curve accounts, our own transactions, the
/// slot boundary.  A trigger is decided on whichever feed shows it first (`ingest`), so on a slot
/// whose leader the pre-confirmation feed covers that feed is first, on any other slot the shred
/// feed is, and the backbone is the last resort for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StreamId {
    Ws,
    Preconf,
    Laser,
    Rpc,
    Replay,
    /// Helius Shred Delivery: raw shreds over UDP, deshredded by `streams::shred`
    Shred,
    /// Helius `preprocessedSubscribe`: the same shreds decoded by Helius, over a WebSocket
    Preproc,
}

/// Stream bytes that `.hftf` files once carried and that no `StreamId` maps to any more: 5 was
/// node1's Tx Stream (`Node1`, 2026-09-23, retired 2026-09-30 — streams are Helius-only, DECISIONS
/// 73a; node1 stays a relay).  Never reused: an old file with this prefix is skipped by the replay
/// (`streams/replay.rs`), not misread as another stream — which is why `StreamId::file_byte` is
/// its own mapping and not `index()`.  Record kind 9 is reserved the same way (`frame::kind`).
pub const RETIRED_STREAM_BYTES: [u8; 1] = [5];

impl StreamId {
    /// Every variant, in the order `clock::SlotClock` indexes them (`index()` is the position).
    pub const ALL: [StreamId; 7] = [
        StreamId::Ws,
        StreamId::Preconf,
        StreamId::Laser,
        StreamId::Rpc,
        StreamId::Replay,
        StreamId::Shred,
        StreamId::Preproc,
    ];

    /// The lowercase name on the status line and in the counters (`Debug` prints `Ws`).
    pub const fn label(self) -> &'static str {
        match self {
            StreamId::Ws => "ws",
            StreamId::Preconf => "preconf",
            StreamId::Laser => "laser",
            StreamId::Rpc => "rpc",
            StreamId::Replay => "replay",
            StreamId::Shred => "shred",
            StreamId::Preproc => "preproc",
        }
    }

    /// The position in `ALL`: the clock's slot, the meter's slot and the pipeline's recorder slot.
    /// Dense, and NOT the byte a `.hftf` file carries — that is `file_byte()`, which skips the
    /// retired byte 5.
    pub const fn index(self) -> usize {
        match self {
            StreamId::Ws => 0,
            StreamId::Preconf => 1,
            StreamId::Laser => 2,
            StreamId::Rpc => 3,
            StreamId::Replay => 4,
            StreamId::Shred => 5,
            StreamId::Preproc => 6,
        }
    }

    /// The stream byte of a `.hftf` file prefix (`streams/recorder.rs`).  The first five are their
    /// `index()`; 5 was node1's Tx Stream and is never reused (`RETIRED_STREAM_BYTES`), so the two
    /// feeds of 2026-10-03 take 6 and 7.
    pub const fn file_byte(self) -> u8 {
        match self {
            StreamId::Ws => 0,
            StreamId::Preconf => 1,
            StreamId::Laser => 2,
            StreamId::Rpc => 3,
            StreamId::Replay => 4,
            StreamId::Shred => 6,
            StreamId::Preproc => 7,
        }
    }

    /// The stream a file byte names; `None` for the retired byte and for anything unknown.
    pub const fn from_file_byte(b: u8) -> Option<StreamId> {
        match b {
            0 => Some(StreamId::Ws),
            1 => Some(StreamId::Preconf),
            2 => Some(StreamId::Laser),
            3 => Some(StreamId::Rpc),
            4 => Some(StreamId::Replay),
            6 => Some(StreamId::Shred),
            7 => Some(StreamId::Preproc),
            _ => None,
        }
    }

    /// A feed that carries execution results — pump events, account state, our own transactions
    /// — and therefore the slot boundary and the windows (`clock::SlotClock`, `ingest`).  A gap
    /// on any other feed loses early sightings and nothing else.
    pub const fn is_backbone(self) -> bool {
        matches!(self, StreamId::Ws | StreamId::Laser)
    }

    /// A feed whose only job is to show a listed wallet's transaction early.
    pub const fn is_trigger_only(self) -> bool {
        matches!(self, StreamId::Preconf | StreamId::Shred | StreamId::Preproc)
    }

    /// Whether a transaction that reaches the detector from this feed is known to have
    /// SUCCEEDED.  The backbone feeds deliver successful transactions only, and a
    /// pre-confirmation frame is taken only with status "success".  A transaction read out of a
    /// shred has no outcome at all: it may have failed (`ingest::Pipeline`, the outcome rule).
    pub const fn carries_outcome(self) -> bool {
        !matches!(self, StreamId::Shred | StreamId::Preproc)
    }
}

#[cfg(test)]
mod stream_id_tests {
    use super::*;

    #[test]
    fn stream_id_indexes_are_dense_and_file_bytes_skip_the_retired_one() {
        // the clock's slot, the meter's slot and the pipeline's recorder slot are all `index()`:
        // the position in `ALL`, with no hole
        assert_eq!(StreamId::ALL.len(), 7, "node1's Tx Stream is gone (2026-09-30); Shred and Preproc joined on 2026-10-03");
        for (i, s) in StreamId::ALL.iter().enumerate() {
            assert_eq!(s.index(), i, "{s:?}");
        }
        // the byte a file carries is its own mapping: it never lands on a retired byte, it is
        // distinct per stream, it round-trips, and the five streams that existing recordings hold
        // keep the byte they were written with
        let mut seen = std::collections::HashSet::new();
        for s in StreamId::ALL {
            let b = s.file_byte();
            assert!(!RETIRED_STREAM_BYTES.contains(&b), "{s:?} sits on a retired byte");
            assert!(seen.insert(b), "{s:?} shares byte {b}");
            assert_eq!(StreamId::from_file_byte(b), Some(s));
        }
        for (s, b) in [(StreamId::Ws, 0u8), (StreamId::Preconf, 1), (StreamId::Laser, 2), (StreamId::Rpc, 3), (StreamId::Replay, 4)] {
            assert_eq!(s.file_byte(), b, "{s:?}: recordings made before 2026-10-03 carry this byte");
        }
        assert_eq!(RETIRED_STREAM_BYTES, [5]);
        assert_eq!(StreamId::from_file_byte(5), None, "the retired byte names no stream");
        assert_eq!(StreamId::from_file_byte(8), None);
        assert!(serde_json::from_str::<StreamId>("\"Node1\"").is_err(), "the old name no longer parses; the replay skips such files");
    }

    #[test]
    fn every_stream_has_one_role_or_none() {
        for s in StreamId::ALL {
            assert!(!(s.is_backbone() && s.is_trigger_only()), "{s:?}");
        }
        assert!(StreamId::Laser.is_backbone() && StreamId::Ws.is_backbone());
        assert!(StreamId::Preconf.is_trigger_only() && StreamId::Shred.is_trigger_only() && StreamId::Preproc.is_trigger_only());
        // the chain reads and the replay are neither
        assert!(!StreamId::Rpc.is_backbone() && !StreamId::Rpc.is_trigger_only());
        assert!(!StreamId::Replay.is_backbone() && !StreamId::Replay.is_trigger_only());
        // only the two shred feeds deliver a transaction without its outcome
        for s in StreamId::ALL {
            assert_eq!(s.carries_outcome(), !matches!(s, StreamId::Shred | StreamId::Preproc), "{s:?}");
        }
        assert!(StreamId::Laser.carries_outcome() && StreamId::Preconf.carries_outcome());
    }
}

/// The transaction envelope (SPEC §2, §4.1): legacy, v0 (address lookups) or v1
/// (SIMD-0385, first byte `0x81`, compute budget in the message's `TransactionConfig`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnvelopeKind {
    Legacy,
    V0,
    V1,
}

/// A durable nonce leased to one intent (SPEC §2, §6.7): the account, the value its copies
/// are signed against (bytes 40..72 of the account), and whether it is shadow's synthetic pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonceLease {
    pub account: solana_pubkey::Pubkey,
    pub value: [u8; 32],
    pub synthetic: bool,
}

/// What a transaction's `recent_blockhash` field carries (SPEC §6.1): a durable nonce (the
/// BUY lane, mandatory; RECLAIM) or a recent blockhash (every sell, the sweep).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifetime {
    Nonce(NonceLease),
    Blockhash([u8; 32]),
}

/// serde for a 64-byte signature as base58 text (serde has no `[u8; 64]` impl); used by the
/// detector's `Trigger` and the landing records.
pub mod sig64 {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(sig: &[u8; 64], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&bs58::encode(sig).into_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 64], D::Error> {
        let text = String::deserialize(d)?;
        let bytes = bs58::decode(&text).into_vec().map_err(serde::de::Error::custom)?;
        bytes.try_into().map_err(|_| serde::de::Error::custom("signature is not 64 bytes"))
    }
}

/// serde for a `Pubkey` as base58 text (the crate's own `serde` impl writes a byte array,
/// unreadable on a log line and useless as a join key).
pub mod pk58 {
    use serde::{Deserialize, Deserializer, Serializer};
    use solana_pubkey::Pubkey;

    pub fn serialize<S: Serializer>(k: &Pubkey, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&k.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Pubkey, D::Error> {
        let text = String::deserialize(d)?;
        text.parse::<Pubkey>().map_err(|e| serde::de::Error::custom(format!("{e:?}")))
    }
}

/// `pk58` for `Option<Pubkey>`.
pub mod pk58_opt {
    use serde::{Deserialize, Deserializer, Serializer};
    use solana_pubkey::Pubkey;

    pub fn serialize<S: Serializer>(k: &Option<Pubkey>, s: S) -> Result<S::Ok, S::Error> {
        match k {
            Some(k) => s.serialize_some(&k.to_string()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Pubkey>, D::Error> {
        let text: Option<String> = Option::deserialize(d)?;
        match text {
            Some(t) => t.parse::<Pubkey>().map(Some).map_err(|e| serde::de::Error::custom(format!("{e:?}"))),
            None => Ok(None),
        }
    }
}

/// `pk58` for `Option<Vec<Pubkey>>` (the side wallets a sent BUY carries, `runtime::SentBuy`):
/// base58 text per key; pair it with `#[serde(default)]` so a record written without the field
/// reads back `None`.
pub mod pk58_vec_opt {
    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serializer};
    use solana_pubkey::Pubkey;

    pub fn serialize<S: Serializer>(k: &Option<Vec<Pubkey>>, s: S) -> Result<S::Ok, S::Error> {
        match k {
            Some(keys) => {
                let mut seq = s.serialize_seq(Some(keys.len()))?;
                for key in keys {
                    seq.serialize_element(&key.to_string())?;
                }
                seq.end()
            }
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<Pubkey>>, D::Error> {
        let text: Option<Vec<String>> = Option::deserialize(d)?;
        match text {
            Some(v) => v.iter().map(|t| t.parse::<Pubkey>().map_err(|e| serde::de::Error::custom(format!("{e:?}")))).collect::<Result<Vec<_>, _>>().map(Some),
            None => Ok(None),
        }
    }
}
