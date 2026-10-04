//! `Record`, the `Source` trait and the control events (bot/SPEC.md §3.1, §3.3): one frame type
//! for live and replay.  A live source emits records; the same record goes to the recorder and
//! to the parser; replay reads records back.  No conversion anywhere.
//!
//! Record kinds [design, `bot/facts/streams.md:306-311`]: see the `kind` constants.  A record's
//! two clocks are the only time the bot ever reads for a decision (SPEC §3.6): live sources
//! stamp them at receipt, replay carries the recorded values.

use serde::{Deserialize, Serialize};

use crate::types::StreamId;

/// Record kinds (SPEC §3.1).
pub mod kind {
    /// the file header (SPEC §3.3), first record of every `.hftf` file [design: a record, so
    /// one reader reads the whole file]
    pub const HEADER: u8 = 0;
    /// WS text frame, byte-exact JSON
    pub const WS_TEXT: u8 = 1;
    /// pre-confirmation binary frame, 18-byte prefix included
    pub const PRECONF: u8 = 2;
    /// LaserStream `SubscribeUpdate`, prost bytes as received (feature `laserstream`, step 4)
    pub const LASER: u8 = 3;
    /// control event JSON (`Control`)
    pub const CONTROL: u8 = 4;
    /// RPC pair JSON (`request`, `response`, `latency_ms`)
    pub const RPC: u8 = 5;
    /// follow-list snapshot: the whole file + sha256 (`ListSnapshotRecord`)
    pub const LIST: u8 = 6;
    /// clock mark every second (`ClockMark`)
    pub const CLOCK: u8 = 7;
    /// a TEXT frame that arrived on the pre-confirmation socket (a JSON-RPC reply: an
    /// unsubscribe ack, an error).  Its own kind so it is recorded in the PRECONF file and
    /// never parsed as a `transactionSubscribe` notification [design]
    pub const PRECONF_TEXT: u8 = 8;
    /// Kind 9 is RESERVED, never reused: it was a node1 Tx Stream datagram re-framed as a
    /// pre-confirmation frame (2026-09-23; retired 2026-09-30, streams are Helius-only — DECISIONS
    /// 73a).  Old recordings still hold such records (they were routed to the WS file); the
    /// pipeline counts them in `records_by_kind` and skips them (`ingest::Pipeline::handle`).
    pub const RETIRED_NODE1: u8 = 9;
    /// one transaction our own deshredder read out of Helius raw shreds (2026-10-03, DECISIONS
    /// 91): `streams::wsframe::ShredFrame` — `version u8 ‖ slot u64 LE ‖ tx_index u64 LE ‖ flags
    /// u8 ‖ wire tx`, the pre-confirmation frame's 18-byte prefix with a flags byte where the
    /// status is.  A DERIVED record: the raw shreds (megabytes a second) are not recorded, the
    /// transactions that passed the follow-list filter are.
    pub const SHRED_TX: u8 = 10;
    /// a `preprocessedSubscribe` binary frame, byte-exact: `version u8 ‖ slot u64 LE ‖
    /// signature[64] ‖ wire tx` (Helius-decoded shreds over a WebSocket)
    pub const PREPROC: u8 = 11;
    /// a TEXT frame on the `preprocessedSubscribe` socket (a JSON-RPC reply), the twin of
    /// `PRECONF_TEXT`: recorded in the preproc file, never parsed as a notification
    pub const PREPROC_TEXT: u8 = 12;

    /// The kinds the bot writes today (the retired 9 is not among them).
    pub const ALL: [u8; 12] = [HEADER, WS_TEXT, PRECONF, LASER, CONTROL, RPC, LIST, CLOCK, PRECONF_TEXT, SHRED_TX, PREPROC, PREPROC_TEXT];
}

/// The recorder's record (SPEC §3.1): `u32 LE len ‖ u8 kind ‖ u64 LE recv_unix_ns ‖ u64 LE
/// recv_mono_ns ‖ u64 LE slot_hint ‖ payload` on disk (§3.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub kind: u8,
    pub recv_unix_ns: u64,
    pub recv_mono_ns: u64,
    /// the frame's own slot where cheap to read (bytes 1–8 of a pre-confirmation frame; the
    /// `"slot":` scan for WS, `streams.md:311`), else 0
    pub slot_hint: u64,
    pub payload: Vec<u8>,
}

impl Record {
    pub fn new(kind: u8, recv_unix_ns: u64, recv_mono_ns: u64, slot_hint: u64, payload: Vec<u8>) -> Self {
        Self { kind, recv_unix_ns, recv_mono_ns, slot_hint, payload }
    }

    /// A control record with its JSON payload.
    pub fn control(recv_unix_ns: u64, recv_mono_ns: u64, ev: &Control) -> Self {
        let payload = serde_json::to_vec(ev).unwrap_or_default();
        Self::new(kind::CONTROL, recv_unix_ns, recv_mono_ns, 0, payload)
    }

    /// The control event a kind-4 record carries, if it parses.
    pub fn as_control(&self) -> Option<Control> {
        if self.kind != kind::CONTROL {
            return None;
        }
        serde_json::from_slice(&self.payload).ok()
    }

    /// The clock mark a kind-7 record carries, if it parses.
    pub fn as_clock(&self) -> Option<ClockMark> {
        if self.kind != kind::CLOCK {
            return None;
        }
        serde_json::from_slice(&self.payload).ok()
    }

    /// Bytes on disk: 4 + 25 + payload.
    pub fn disk_len(&self) -> usize {
        4 + RECORD_FIXED_LEN + self.payload.len()
    }
}

/// `kind (1) + recv_unix_ns (8) + recv_mono_ns (8) + slot_hint (8)` — the fixed part after the length.
pub const RECORD_FIXED_LEN: usize = 25;

/// One stream's frames, live or replayed (SPEC §3.1).  `next` blocks; `None` = closed.
pub trait Source: Send {
    fn id(&self) -> StreamId;
    fn next(&mut self) -> Option<Record>;
}

/// The control events of a kind-4 record (SPEC §3.1; the names are binding).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Control {
    Connect { stream: StreamId, endpoint: String },
    SubscribeSent { stream: StreamId, request: String },
    Ack { stream: StreamId, subscription: u64 },
    Close { stream: StreamId, reason: String },
    /// notifications of `feeds` between the previous and the next data record may have been
    /// missed (SPEC §3.4; the scorer's `Frame::Gap`).  `through_slot` (review A5, 2026-10-03):
    /// set on the Gap a LaserStream resubscription that REPLAYS (`from_slot`) puts ahead of the
    /// replay — the server's head when the subscription went up; every trigger in a slot up to
    /// it arrives late with a fresh receive stamp and is voided.  Absent on every other Gap, and
    /// then not written, so a Gap without one keeps its exact JSON and old recordings parse.
    Gap {
        feeds: Vec<StreamId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        through_slot: Option<u64>,
    },
    /// `count` records were dropped by a full channel since the last data record
    Drop { stream: StreamId, count: u64 },
    Ping { stream: StreamId },
    Pong { stream: StreamId },
    Reconnect { stream: StreamId, attempt: u64, backoff_ms: u64 },
    /// silence watchdog fired (`warn` = warned only, else forced the reconnect) [design]
    Silence { stream: StreamId, silent_ms: u64, warn: bool },
    /// 2026-09-22 (pre-flight audit): every live source has been silent for `silent_ms` while a
    /// live position is open — `main`'s stall watchdog injects one every 500 ms so the runtime's
    /// slot boundary keeps running (the flip sell goes out on the last fresh blockhash) instead of
    /// freezing with the feed.  Never recorded by a source; never emitted in shadow.
    StallTick { silent_ms: u64 },
    /// 2026-09-30 (step 3A part 3, `leader_map.rs`): the validator identity → Sender-region map
    /// (`bot/scripts/ops/leader_regions.py`), pushed by `main` at start and whenever the file
    /// changes, so the run's frames carry the map and a replay resolves the same region for the
    /// same slot.  `regions` is `[identity base58, region code]` pairs, sorted.
    LeaderRegions { generated_at: String, regions: Vec<(String, String)> },
}

impl Control {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The stream the event belongs to (a gap names its feeds; the first one is its owner).
    pub fn stream(&self) -> StreamId {
        match self {
            Control::Connect { stream, .. }
            | Control::SubscribeSent { stream, .. }
            | Control::Ack { stream, .. }
            | Control::Close { stream, .. }
            | Control::Drop { stream, .. }
            | Control::Ping { stream }
            | Control::Pong { stream }
            | Control::Reconnect { stream, .. }
            | Control::Silence { stream, .. } => *stream,
            Control::Gap { feeds, .. } => feeds.first().copied().unwrap_or(StreamId::Ws),
            Control::StallTick { .. } => StreamId::Laser,
            // an operator input like the list snapshot and the chain reads: it rides the RPC file
            Control::LeaderRegions { .. } => StreamId::Rpc,
        }
    }
}

impl Record {
    /// The stream a record belongs to, for routing to its recorder (kind 1 → WS, 2 → preconf,
    /// 3 → LaserStream, 10 → shreds, 11 → preprocessed, control / clock → the stream they name,
    /// header / list / RPC → WS).
    pub fn stream(&self) -> StreamId {
        match self.kind {
            kind::WS_TEXT => StreamId::Ws,
            kind::PRECONF | kind::PRECONF_TEXT => StreamId::Preconf,
            kind::SHRED_TX => StreamId::Shred,
            kind::PREPROC | kind::PREPROC_TEXT => StreamId::Preproc,
            kind::LASER => StreamId::Laser,
            kind::RPC => StreamId::Rpc,
            kind::CONTROL => self.as_control().map(|c| c.stream()).unwrap_or(StreamId::Ws),
            kind::CLOCK => self.as_clock().map(|c| c.stream).unwrap_or(StreamId::Ws),
            _ => StreamId::Ws,
        }
    }
}

/// The kind-7 clock mark (SPEC §3.1): `slot`, `unix_ns`, `mono_ns`, health.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockMark {
    pub stream: StreamId,
    pub slot: u64,
    pub unix_ns: u64,
    pub mono_ns: u64,
    pub health: StreamHealth,
}

/// Per-stream health carried on the clock mark.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct StreamHealth {
    pub connected: bool,
    pub frames: u64,
    pub bytes: u64,
    pub drops: u64,
    pub gaps: u64,
    pub reconnects: u64,
    pub silent_ms: u64,
}

/// The kind-6 follow-list snapshot: the whole file inline, its sha256 and origin (SPEC §3.1, §3.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSnapshotRecord {
    pub path: String,
    pub size: u64,
    pub sha256: String,
    /// the file's bytes, verbatim (≤ 500 entries)
    pub text: String,
}

/// The kind-5 RPC pair (SPEC §3.2): the request without the URL (the key never travels in a
/// record), the response and the latency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcPair {
    pub method: String,
    pub params: serde_json::Value,
    pub response: serde_json::Value,
    pub latency_ms: u64,
}

/// The kind-0 file header (SPEC §3.3): everything a replay needs to assert the same filter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub magic: String,
    pub format: u16,
    pub stream: StreamId,
    pub run_id: u64,
    pub bot_version: String,
    pub build_unix: u64,
    pub host: String,
    /// the endpoint with the key stripped
    pub endpoint: String,
    pub plan_tier: String,
    /// the subscribe request exactly as sent
    pub subscribe_request: String,
    pub max_supported_transaction_version: u8,
    pub open_unix_ns: u64,
    pub follow_list_path: String,
    pub follow_list_size: u64,
    pub follow_list_sha256: String,
    pub slot_at_open: u64,
    pub shadow: bool,
    pub shadow_pubkey: String,
}

pub const HFTF_MAGIC: &str = "HFTF";
pub const HFTF_FORMAT: u16 = 1;

/// The file-name stem of a stream (`frames/<stream>_<stamp>Z.hftf`, SPEC §3.3).
pub fn stream_name(s: StreamId) -> &'static str {
    match s {
        StreamId::Ws => "ws",
        StreamId::Preconf => "preconf",
        StreamId::Laser => "laser",
        StreamId::Rpc => "rpc",
        StreamId::Replay => "replay",
        StreamId::Shred => "shred",
        StreamId::Preproc => "preproc",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_events_roundtrip_json() {
        let evs = [
            Control::Connect { stream: StreamId::Ws, endpoint: "wss://x".into() },
            Control::Gap { feeds: vec![StreamId::Ws, StreamId::Preconf], through_slot: None },
            Control::Drop { stream: StreamId::Ws, count: 3 },
            Control::Reconnect { stream: StreamId::Preconf, attempt: 2, backoff_ms: 2000 },
        ];
        for ev in evs {
            let r = Record::control(1, 2, &ev);
            assert_eq!(r.kind, kind::CONTROL);
            assert_eq!(r.as_control(), Some(ev.clone()));
            assert!(ev.to_json().starts_with("{\"ev\":\""));
        }
        let r = Record::new(kind::WS_TEXT, 1, 2, 3, b"{}".to_vec());
        assert_eq!(r.as_control(), None);
        assert_eq!(r.disk_len(), 4 + 25 + 2);
    }

    /// Review A5 (2026-10-03): the Gap's `through_slot` is written only when set, so every Gap
    /// without one keeps its exact JSON, and a Gap from a recording made before it parses.
    #[test]
    fn a_gap_without_a_head_keeps_its_json_and_old_recordings_parse() {
        let plain = Control::Gap { feeds: vec![StreamId::Laser], through_slot: None };
        assert_eq!(plain.to_json(), r#"{"ev":"gap","feeds":["Laser"]}"#);
        assert_eq!(serde_json::from_str::<Control>(r#"{"ev":"gap","feeds":["Preproc"]}"#).expect("an old gap"), Control::Gap { feeds: vec![StreamId::Preproc], through_slot: None });
        let head = Control::Gap { feeds: vec![StreamId::Laser], through_slot: Some(449_216_440) };
        assert_eq!(head.to_json(), r#"{"ev":"gap","feeds":["Laser"],"through_slot":449216440}"#);
        assert_eq!(Record::control(1, 2, &head).as_control(), Some(head));
    }
}
