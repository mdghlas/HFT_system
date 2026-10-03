//! Helius Shred Delivery: raw shreds over UDP, turned back into transactions here (2026-10-03,
//! DECISIONS 91).
//!
//! Why it exists: the pre-confirmation feed shows a transaction when its leader executes it, but
//! only for leaders that forward to Helius or run BAM — 49.55% of stake on 2026-10-03
//! [measured: `getPreConfCoverage`].  On every other slot the earliest a client can see a
//! transaction is in the leader's shreds.  This module is that second tier: it covers every
//! leader, it arrives before LaserStream's `processed` copy of the same transaction, and it
//! knows nothing about the outcome (a shred carries the signed transaction, not its result).
//!
//! The pieces, bottom up:
//! * `wire` — the shred layout, the Merkle proof, the leader's signature;
//! * `fec` — one erasure set: authentication and Reed-Solomon recovery;
//! * `txscan` — the length of one wire transaction read from a prefix;
//! * `entries` — the entry stream of one batch, parsed as it arrives;
//! * `assemble` — slots, cursors, the deshredder;
//! * `leaders` — slot → leader, for the signature check;
//! * `source` — the UDP socket, its thread, the follow-list filter, the channel to the consumer;
//! * `probe` — `hft-bot shred-probe`: the feed checked on its own, against `getBlock`;
//! * `encode` — a shredder, for the tests and the self-test, checked against Agave's vectors.

pub mod assemble;
pub mod encode;
pub mod entries;
pub mod fec;
pub mod leaders;
pub mod probe;
pub mod source;
pub mod txscan;
pub mod wire;

pub use assemble::{DeshredCfg, DeshredStats, Deshredder, Pushed, TxOut, Verify};
pub use leaders::{LeaderSchedule, LeaderWindow};
pub use source::{LiveShredSource, ShredReport, ShredSourceCfg, TxFilter};

#[cfg(test)]
mod tests;
