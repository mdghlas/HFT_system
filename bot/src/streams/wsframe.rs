//! Frame decoders (bot/SPEC.md §3.2, §4.1, §4.5): the Enhanced WebSocket notification JSON
//! (`bot/facts/streams.md:45-67`) and the pre-confirmation binary frame (`streams.md:127-139`).
//!
//! The WS frame serves two roles from one parse: the wire bytes go to the detector as if they
//! were a pre-confirmation frame (no meta read for the decision), and the meta's inner
//! instructions carry the pump events for the tier-2 cross-check and, later, the book.

use base64::Engine as _;
use serde::Deserialize;
use solana_pubkey::Pubkey;

use crate::wire::{events, PUMP};

/// Bytes before the transaction in a pre-confirmation frame (`streams.md:131-135`).
pub const PRECONF_PREFIX_LEN: usize = 18;
/// The only payload schema version documented ("Currently 1").
pub const PRECONF_VERSION: u8 = 1;

/// Head / tail of a frame the bounded scans read (`scorer/src/ws.rs:60-66`).
const SCAN_HEAD: usize = 256;
const SCAN_TAIL: usize = 64;

/// A pre-confirmation frame: `version u8 ‖ slot u64 LE ‖ tx_index u64 LE ‖ status u8 ‖ tx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreconfFrame<'a> {
    pub version: u8,
    pub slot: u64,
    pub tx_index: u64,
    /// 0 failed, 1 success, 2 unknown (BAM)
    pub status: u8,
    pub tx: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    /// shorter than the prefix
    Short(usize),
    /// a payload version this bot does not read ("Always read and check the version byte first")
    Version(u8),
    Json(String),
    /// `transaction: {}` — the v0-subscriber symptom (`scorer_changes.md:128-138`)
    NoBody,
    Base64(String),
    NotNotification,
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FrameError::Short(n) => write!(f, "binary frame of {n} bytes is shorter than its prefix"),
            FrameError::Version(v) => write!(f, "binary frame payload version {v} unsupported"),
            FrameError::Json(e) => write!(f, "ws frame json: {e}"),
            FrameError::NoBody => f.write_str("ws frame without a transaction body"),
            FrameError::Base64(e) => write!(f, "ws frame base64: {e}"),
            FrameError::NotNotification => f.write_str("ws frame is not a transactionNotification"),
        }
    }
}

impl std::error::Error for FrameError {}

impl<'a> PreconfFrame<'a> {
    pub fn parse(frame: &'a [u8]) -> Result<Self, FrameError> {
        if frame.len() < PRECONF_PREFIX_LEN {
            return Err(FrameError::Short(frame.len()));
        }
        if frame[0] != PRECONF_VERSION {
            return Err(FrameError::Version(frame[0]));
        }
        Ok(Self {
            version: frame[0],
            slot: u64::from_le_bytes(frame[1..9].try_into().unwrap_or([0; 8])),
            tx_index: u64::from_le_bytes(frame[9..17].try_into().unwrap_or([0; 8])),
            status: frame[17],
            tx: &frame[PRECONF_PREFIX_LEN..],
        })
    }

    /// The slot from bytes 1–8 without validating the rest (the recorder's `slot_hint`).
    pub fn slot_hint(frame: &[u8]) -> u64 {
        if frame.len() < 9 {
            return 0;
        }
        u64::from_le_bytes(frame[1..9].try_into().unwrap_or([0; 8]))
    }

    /// Builds a frame (tests, fixtures).
    pub fn encode(slot: u64, tx_index: u64, status: u8, tx: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(PRECONF_PREFIX_LEN + tx.len());
        out.push(PRECONF_VERSION);
        out.extend_from_slice(&slot.to_le_bytes());
        out.extend_from_slice(&tx_index.to_le_bytes());
        out.push(status);
        out.extend_from_slice(tx);
        out
    }
}

// ------------------------------------------------------------------ the two shred-tier frames

/// Bytes before the transaction in a derived shred frame (the pre-confirmation prefix's shape).
pub const SHRED_PREFIX_LEN: usize = 18;
pub const SHRED_FRAME_VERSION: u8 = 1;
/// `tx_index` of a transaction read behind a hole in its slot: its position is not known.
pub const SHRED_TXI_UNKNOWN: u64 = u64::MAX;

/// One transaction our deshredder read out of raw shreds (record kind 10, 2026-10-03):
/// `version u8 ‖ slot u64 LE ‖ tx_index u64 LE ‖ flags u8 ‖ wire tx`.  The layout is the
/// pre-confirmation frame's with a flags byte (0 today) where that frame has the execution
/// status — a shred carries the signed transaction and not its outcome, so there is none to give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShredFrame<'a> {
    pub version: u8,
    pub slot: u64,
    /// the transaction's index in its block, or `SHRED_TXI_UNKNOWN`
    pub tx_index: u64,
    pub flags: u8,
    pub tx: &'a [u8],
}

impl<'a> ShredFrame<'a> {
    pub fn parse(frame: &'a [u8]) -> Result<Self, FrameError> {
        if frame.len() < SHRED_PREFIX_LEN {
            return Err(FrameError::Short(frame.len()));
        }
        if frame[0] != SHRED_FRAME_VERSION {
            return Err(FrameError::Version(frame[0]));
        }
        Ok(Self {
            version: frame[0],
            slot: u64::from_le_bytes(frame[1..9].try_into().unwrap_or([0; 8])),
            tx_index: u64::from_le_bytes(frame[9..17].try_into().unwrap_or([0; 8])),
            flags: frame[17],
            tx: &frame[SHRED_PREFIX_LEN..],
        })
    }

    /// The index as the detector takes it: `TXI_UNKNOWN` when the frame does not know it.
    pub fn txi(&self) -> u32 {
        if self.tx_index == SHRED_TXI_UNKNOWN {
            crate::types::TXI_UNKNOWN
        } else {
            self.tx_index.min(u32::MAX as u64 - 1) as u32
        }
    }

    pub fn encode(slot: u64, tx_index: Option<u32>, flags: u8, tx: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(SHRED_PREFIX_LEN + tx.len());
        out.push(SHRED_FRAME_VERSION);
        out.extend_from_slice(&slot.to_le_bytes());
        out.extend_from_slice(&tx_index.map(u64::from).unwrap_or(SHRED_TXI_UNKNOWN).to_le_bytes());
        out.push(flags);
        out.extend_from_slice(tx);
        out
    }
}

/// Bytes before the transaction in a `preprocessedSubscribe` frame.
pub const PREPROC_PREFIX_LEN: usize = 73;
/// "Payload schema version. Currently `1`." (helius.dev/docs/preprocessed-transactions, 2026-10-03)
pub const PREPROC_VERSION: u8 = 1;

/// A `preprocessedSubscribe` frame (record kind 11): `version u8 ‖ slot u64 LE ‖ signature[64] ‖
/// wire tx` — Helius-decoded shreds, "the slot the transaction was observed in", no index, no
/// status.  "Always read and check the `version` byte first."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreprocFrame<'a> {
    pub version: u8,
    pub slot: u64,
    /// "the transaction's first signature, in binary form"
    pub signature: &'a [u8],
    pub tx: &'a [u8],
}

impl<'a> PreprocFrame<'a> {
    pub fn parse(frame: &'a [u8]) -> Result<Self, FrameError> {
        if frame.len() < PREPROC_PREFIX_LEN {
            return Err(FrameError::Short(frame.len()));
        }
        if frame[0] != PREPROC_VERSION {
            return Err(FrameError::Version(frame[0]));
        }
        Ok(Self { version: frame[0], slot: u64::from_le_bytes(frame[1..9].try_into().unwrap_or([0; 8])), signature: &frame[9..PREPROC_PREFIX_LEN], tx: &frame[PREPROC_PREFIX_LEN..] })
    }

    /// The slot from bytes 1–8 without validating the rest (the recorder's `slot_hint`; the
    /// same bytes on all three binary frames).
    pub fn slot_hint(frame: &[u8]) -> u64 {
        PreconfFrame::slot_hint(frame)
    }

    /// Builds a frame (tests, fixtures).
    pub fn encode(slot: u64, signature: &[u8; 64], tx: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(PREPROC_PREFIX_LEN + tx.len());
        out.push(PREPROC_VERSION);
        out.extend_from_slice(&slot.to_le_bytes());
        out.extend_from_slice(signature);
        out.extend_from_slice(tx);
        out
    }
}

// ------------------------------------------------------------------ the WS notification

#[derive(Deserialize)]
struct Envelope {
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    params: Option<Params>,
    #[serde(default)]
    id: Option<serde_json::Value>,
    #[serde(default)]
    result: Option<serde_json::Value>,
    #[serde(default)]
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Params {
    subscription: u64,
    result: NotifResult,
}

#[derive(Deserialize)]
struct NotifResult {
    signature: String,
    slot: u64,
    #[serde(default, rename = "transactionIndex")]
    transaction_index: Option<u64>,
    transaction: TxWrap,
}

#[derive(Deserialize)]
struct TxWrap {
    #[serde(default)]
    transaction: Option<(String, String)>,
    #[serde(default)]
    meta: Option<Meta>,
}

#[derive(Deserialize)]
struct Meta {
    #[serde(default)]
    err: serde_json::Value,
    #[serde(default, rename = "innerInstructions")]
    inner_instructions: Option<Vec<InnerGroup>>,
    #[serde(default, rename = "loadedAddresses")]
    loaded_addresses: Option<Loaded>,
    #[serde(default, rename = "computeUnitsConsumed")]
    compute_units_consumed: Option<u64>,
}

#[derive(Deserialize)]
struct InnerGroup {
    index: u32,
    instructions: Vec<InnerIxRaw>,
}

#[derive(Deserialize)]
struct InnerIxRaw {
    #[serde(rename = "programIdIndex")]
    program_id_index: u32,
    #[serde(default)]
    data: String,
    #[serde(default, rename = "stackHeight")]
    stack_height: Option<u32>,
}

#[derive(Deserialize, Default)]
struct Loaded {
    #[serde(default)]
    writable: Vec<String>,
    #[serde(default)]
    readonly: Vec<String>,
}

/// One inner instruction of the meta, data base58-decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InnerIx {
    /// index of the top-level instruction it ran under
    pub top_index: u32,
    pub program_id_index: u32,
    pub stack_height: Option<u32>,
    pub data: Vec<u8>,
}

/// What one frame carries (SPEC §3.2): the wire bytes for the detector, the meta for the
/// cross-check / book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsNotification {
    pub subscription: u64,
    pub signature: String,
    pub slot: u64,
    pub transaction_index: Option<u64>,
    pub tx_bytes: Vec<u8>,
    /// `meta.err != null`
    pub failed: bool,
    pub inner: Vec<InnerIx>,
    pub loaded_writable: Vec<Pubkey>,
    pub loaded_readonly: Vec<Pubkey>,
    pub compute_units_consumed: Option<u64>,
}

/// A JSON-RPC reply frame (`{"id":N,"result":…}` or `{"id":N,"error":…}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub id: Option<u64>,
    pub result: Option<serde_json::Value>,
    pub error: Option<serde_json::Value>,
}

/// What a text frame is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsText {
    Notification(Box<WsNotification>),
    Reply(Reply),
}

impl WsNotification {
    /// Parses a text frame.  A notification with `transaction: {}` is `NoBody` (counted, never
    /// silently ignored — `scorer_changes.md:133-138`).
    pub fn parse(text: &str) -> Result<WsText, FrameError> {
        let env: Envelope = serde_json::from_str(text).map_err(|e| FrameError::Json(e.to_string()))?;
        if env.method.as_deref() != Some("transactionNotification") {
            if env.result.is_some() || env.error.is_some() {
                return Ok(WsText::Reply(Reply { id: env.id.as_ref().and_then(|v| v.as_u64()), result: env.result, error: env.error }));
            }
            return Err(FrameError::NotNotification);
        }
        let p = env.params.ok_or(FrameError::NotNotification)?;
        let r = p.result;
        let Some((b64, enc)) = r.transaction.transaction else {
            return Err(FrameError::NoBody);
        };
        if enc != "base64" {
            return Err(FrameError::Base64(format!("encoding {enc}")));
        }
        let tx_bytes = base64::engine::general_purpose::STANDARD.decode(&b64).map_err(|e| FrameError::Base64(e.to_string()))?;
        let (failed, inner, loaded_writable, loaded_readonly, cu) = match r.transaction.meta {
            None => (false, Vec::new(), Vec::new(), Vec::new(), None),
            Some(m) => {
                let mut inner = Vec::new();
                for g in m.inner_instructions.unwrap_or_default() {
                    for ix in g.instructions {
                        let data = bs58::decode(&ix.data).into_vec().unwrap_or_default();
                        inner.push(InnerIx { top_index: g.index, program_id_index: ix.program_id_index, stack_height: ix.stack_height, data });
                    }
                }
                let l = m.loaded_addresses.unwrap_or_default();
                let parse = |v: Vec<String>| v.iter().filter_map(|s| s.parse::<Pubkey>().ok()).collect::<Vec<_>>();
                (!m.err.is_null(), inner, parse(l.writable), parse(l.readonly), m.compute_units_consumed)
            }
        };
        Ok(WsText::Notification(Box::new(WsNotification {
            subscription: p.subscription,
            signature: r.signature,
            slot: r.slot,
            transaction_index: r.transaction_index,
            tx_bytes,
            failed,
            inner,
            loaded_writable,
            loaded_readonly,
            compute_units_consumed: cu,
        })))
    }

    /// The full key list `static ++ loaded writable ++ loaded readonly` (`terminals.md:34-35`).
    pub fn full_keys(&self, static_keys: &[Pubkey]) -> Vec<Pubkey> {
        let mut k = static_keys.to_vec();
        k.extend_from_slice(&self.loaded_writable);
        k.extend_from_slice(&self.loaded_readonly);
        k
    }

    /// The pump events of this frame: inner self-CPIs whose program resolves to `PUMP`
    /// (dispatch on the emitting program, `terminals.md:100-101`).
    pub fn pump_events(&self, static_keys: &[Pubkey]) -> Vec<(u32, events::Event)> {
        let keys = self.full_keys(static_keys);
        self.inner
            .iter()
            .filter(|ix| keys.get(ix.program_id_index as usize) == Some(&PUMP))
            .filter_map(|ix| events::decode_event(&ix.data).map(|e| (ix.top_index, e)))
            .collect()
    }
}

/// The `"slot":N` of a notification by a bounded scan of its head and tail (the recorder's
/// `slot_hint`, `streams.md:311`; the scorer's `scan_subscription` pattern, `ws.rs:283-315`).
pub fn scan_slot(text: &str) -> u64 {
    scan_u64(text, "\"slot\":").unwrap_or(0)
}

/// The `"subscription":N` of a notification, same scan.
pub fn scan_subscription(text: &str) -> Option<u64> {
    scan_u64(text, "\"subscription\":")
}

fn scan_u64(text: &str, needle: &str) -> Option<u64> {
    let b = text.as_bytes();
    let head = &b[..b.len().min(SCAN_HEAD)];
    let tail = &b[b.len().saturating_sub(SCAN_TAIL)..];
    find_u64(head, needle.as_bytes()).or_else(|| find_u64(tail, needle.as_bytes()))
}

fn find_u64(hay: &[u8], needle: &[u8]) -> Option<u64> {
    let pos = hay.windows(needle.len()).position(|w| w == needle)?;
    let mut i = pos + needle.len();
    while i < hay.len() && hay[i] == b' ' {
        i += 1;
    }
    let start = i;
    while i < hay.len() && hay[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    std::str::from_utf8(&hay[start..i]).ok()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preconf_frame_prefix_18() {
        let tx = vec![0x81u8, 0x01, 0xAA, 0xBB];
        let f = PreconfFrame::encode(447_583_931, 612, 1, &tx);
        assert_eq!(f.len(), PRECONF_PREFIX_LEN + 4);
        assert_eq!(f[0], 1);
        let p = PreconfFrame::parse(&f).expect("frame");
        assert_eq!(p.version, 1);
        assert_eq!(p.slot, 447_583_931);
        assert_eq!(p.tx_index, 612);
        assert_eq!(p.status, 1);
        assert_eq!(p.tx, &tx[..]);
        assert_eq!(PreconfFrame::slot_hint(&f), 447_583_931);
        assert_eq!(PreconfFrame::slot_hint(&f[..5]), 0);
        assert_eq!(PreconfFrame::parse(&f[..17]), Err(FrameError::Short(17)));
        let mut bad = f.clone();
        bad[0] = 2;
        assert_eq!(PreconfFrame::parse(&bad), Err(FrameError::Version(2)));
    }

    #[test]
    fn shred_frame_has_the_preconf_prefix_shape_and_an_unknown_index() {
        let tx = vec![0x01u8, 0xAA, 0xBB];
        let f = ShredFrame::encode(452_914_319, Some(612), 0, &tx);
        assert_eq!(f.len(), SHRED_PREFIX_LEN + 3);
        let p = ShredFrame::parse(&f).expect("frame");
        assert_eq!((p.version, p.slot, p.tx_index, p.flags, p.tx), (1, 452_914_319, 612, 0, &tx[..]));
        assert_eq!(p.txi(), 612);
        // the same 18 bytes a pre-confirmation frame has: slot at 1..9, index at 9..17
        assert_eq!(PreconfFrame::slot_hint(&f), 452_914_319);
        assert_eq!(PreconfFrame::parse(&f).map(|q| (q.slot, q.tx_index)), Ok((452_914_319, 612)));
        // behind a hole the index is not known, and the detector is told so
        let u = ShredFrame::encode(7, None, 0, &tx);
        let p = ShredFrame::parse(&u).expect("frame");
        assert_eq!(p.tx_index, SHRED_TXI_UNKNOWN);
        assert_eq!(p.txi(), crate::types::TXI_UNKNOWN);
        assert_eq!(ShredFrame::parse(&f[..17]), Err(FrameError::Short(17)));
        let mut bad = f.clone();
        bad[0] = 9;
        assert_eq!(ShredFrame::parse(&bad), Err(FrameError::Version(9)));
    }

    #[test]
    fn preprocessed_frame_prefix_73() {
        // helius.dev/docs/preprocessed-transactions/preprocessed-subscribe (2026-10-03): bytes 0
        // version, 1–8 slot LE, 9–72 the first signature, 73+ the wire transaction
        let sig = [0x5Au8; 64];
        let tx = vec![0x81u8, 0x01, 0xAA];
        let f = PreprocFrame::encode(452_914_319, &sig, &tx);
        assert_eq!(f.len(), PREPROC_PREFIX_LEN + 3);
        assert_eq!((f[0], &f[9..73], &f[73..]), (1, &sig[..], &tx[..]));
        let p = PreprocFrame::parse(&f).expect("frame");
        assert_eq!((p.version, p.slot, p.signature, p.tx), (1, 452_914_319, &sig[..], &tx[..]));
        assert_eq!(PreprocFrame::slot_hint(&f), 452_914_319);
        assert_eq!(PreprocFrame::parse(&f[..72]), Err(FrameError::Short(72)));
        let mut bad = f.clone();
        bad[0] = 2;
        assert_eq!(PreprocFrame::parse(&bad), Err(FrameError::Version(2)), "a new payload version is refused, not guessed at");
    }

    const NOTIF: &str = r#"{"jsonrpc":"2.0","method":"transactionNotification","params":{"subscription":24040,"result":{"signature":"5Ym1StBNknffN7j6gS3pjCERbLwzES39fMUVLDdvp2BBRbs18uxqXLfv6zWXajjtHitVRne8Xju2qUBYA8JLMc9c","slot":444527597,"transactionIndex":612,"transaction":{"transaction":["AQID","base64"],"meta":{"err":null,"status":{"Ok":null},"fee":5000,"innerInstructions":[{"index":2,"instructions":[{"programIdIndex":5,"accounts":[1],"data":"3Bxs4h24hBtQy9rw","stackHeight":2}]}],"loadedAddresses":{"writable":["So11111111111111111111111111111111111111112"],"readonly":[]},"computeUnitsConsumed":41000}}}}}"#;

    #[test]
    fn ws_notification_parses_body_meta_and_scans() {
        let WsText::Notification(n) = WsNotification::parse(NOTIF).expect("notification") else {
            panic!("not a notification");
        };
        assert_eq!(n.subscription, 24040);
        assert_eq!(n.slot, 444527597);
        assert_eq!(n.transaction_index, Some(612));
        assert_eq!(n.tx_bytes, vec![1, 2, 3]);
        assert!(!n.failed);
        assert_eq!(n.inner.len(), 1);
        assert_eq!(n.inner[0].top_index, 2);
        assert_eq!(n.inner[0].program_id_index, 5);
        assert_eq!(n.inner[0].data, bs58::decode("3Bxs4h24hBtQy9rw").into_vec().unwrap());
        assert_eq!(n.loaded_writable, vec![crate::wire::WSOL]);
        assert_eq!(n.compute_units_consumed, Some(41000));
        assert_eq!(scan_slot(NOTIF), 444527597);
        assert_eq!(scan_subscription(NOTIF), Some(24040));
        // the empty body of a v0 subscriber on a v1 transaction
        let empty = NOTIF.replace(r#"{"transaction":["AQID","base64"],"meta":{"err":null,"status":{"Ok":null},"fee":5000,"innerInstructions":[{"index":2,"instructions":[{"programIdIndex":5,"accounts":[1],"data":"3Bxs4h24hBtQy9rw","stackHeight":2}]}],"loadedAddresses":{"writable":["So11111111111111111111111111111111111111112"],"readonly":[]},"computeUnitsConsumed":41000}}"#, "{}");
        assert!(empty.contains("\"transaction\":{}"));
        assert_eq!(WsNotification::parse(&empty).unwrap_err(), FrameError::NoBody);
        // a failed transaction
        let failed = NOTIF.replace("\"err\":null", "\"err\":{\"InstructionError\":[2,{\"Custom\":6003}]}");
        let WsText::Notification(f) = WsNotification::parse(&failed).unwrap() else { panic!() };
        assert!(f.failed);
        // replies
        let WsText::Reply(r) = WsNotification::parse(r#"{"jsonrpc":"2.0","id":1,"result":24040}"#).unwrap() else { panic!() };
        assert_eq!((r.id, r.result), (Some(1), Some(serde_json::json!(24040))));
        let WsText::Reply(e) = WsNotification::parse(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"x"}}"#).unwrap() else { panic!() };
        assert!(e.error.is_some());
        assert!(matches!(WsNotification::parse("{}"), Err(FrameError::NotNotification)));
        assert!(matches!(WsNotification::parse("nope"), Err(FrameError::Json(_))));
        // the tail scan (Solana RPC puts `subscription` last)
        let tail_form = r#"{"jsonrpc":"2.0","method":"transactionNotification","params":{"result":{"slot": 12,"x":"y"},"subscription": 7}}"#;
        assert_eq!(scan_subscription(tail_form), Some(7));
        assert_eq!(scan_slot(tail_form), 12);
    }
}
