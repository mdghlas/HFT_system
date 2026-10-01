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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StreamId {
    Ws,
    Preconf,
    Laser,
    Rpc,
    Replay,
}

/// Stream bytes that `.hftf` files once carried and that no `StreamId` maps to any more: 5 was
/// node1's Tx Stream (`Node1`, 2026-09-23, retired 2026-09-30 — streams are Helius-only, DECISIONS
/// 73a; node1 stays a relay).  Never reused: an old file with this prefix is skipped by the replay
/// (`streams/replay.rs`), not misread as another stream.  Record kind 9 is reserved the same way
/// (`frame::kind`).
pub const RETIRED_STREAM_BYTES: [u8; 1] = [5];

impl StreamId {
    /// Every variant, in the order `clock::SlotClock` indexes them (`index()` is the position).
    pub const ALL: [StreamId; 5] = [
        StreamId::Ws,
        StreamId::Preconf,
        StreamId::Laser,
        StreamId::Rpc,
        StreamId::Replay,
    ];

    /// The lowercase name on the status line and in the counters (`Debug` prints `Ws`).
    pub const fn label(self) -> &'static str {
        match self {
            StreamId::Ws => "ws",
            StreamId::Preconf => "preconf",
            StreamId::Laser => "laser",
            StreamId::Rpc => "rpc",
            StreamId::Replay => "replay",
        }
    }

    /// The position in `ALL`, the recorder's stream byte and the clock's slot (5 is retired, see
    /// `RETIRED_STREAM_BYTES`).
    pub const fn index(self) -> usize {
        match self {
            StreamId::Ws => 0,
            StreamId::Preconf => 1,
            StreamId::Laser => 2,
            StreamId::Rpc => 3,
            StreamId::Replay => 4,
        }
    }
}

#[cfg(test)]
mod stream_id_tests {
    use super::*;

    #[test]
    fn stream_id_indexes_are_dense_and_five() {
        // the recorder's stream byte, the clock's slot and the pipeline's recorder slot are all
        // `index()`: it must be the position in `ALL`, with no hole and no reuse of the retired byte
        assert_eq!(StreamId::ALL.len(), 5, "node1's Tx Stream is gone (2026-09-30)");
        for (i, s) in StreamId::ALL.iter().enumerate() {
            assert_eq!(s.index(), i, "{s:?}");
            assert!(!RETIRED_STREAM_BYTES.contains(&(i as u8)), "{s:?} sits on a retired byte");
        }
        assert_eq!(RETIRED_STREAM_BYTES, [5]);
        assert!(serde_json::from_str::<StreamId>("\"Node1\"").is_err(), "the old name no longer parses; the replay skips such files");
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
