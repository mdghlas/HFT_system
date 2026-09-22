//! Decoding of Helius `transactionNotification` messages into pump.fun events.
//!
//! The base64 transaction is never parsed. pump.fun emits its events through a self-CPI
//! whose instruction data is the 8-byte event-CPI discriminator `e445a52e51cb9a1d`, the
//! 8-byte event discriminator, then the Borsh-encoded event; that data is available
//! base58-encoded in `meta.innerInstructions[*].instructions[*].data`.
//!
//! The fixed prefix of a `TradeEvent` (through `last_update_timestamp`) is required; the
//! tail (`ix_name`, `mayhem_mode`, cashback, buyback, shareholders, quote fields) is parsed
//! best-effort and a short tail never fails the trade.
//!
//! Every event also carries its [`Route`]: the top-level program of the instruction that
//! emitted it, read from `meta.logMessages` (`Program <id> invoke [1]` lines, in order) and
//! the inner-instruction group's `index`; unknown when the log was truncated or the index
//! is out of range.

use std::borrow::Cow;
use std::fmt;

use serde::Deserialize;
use serde::de::Error as _;

use crate::route::Route;

/// Anchor event-CPI instruction discriminator.
pub const EVENT_CPI_DISC: [u8; 8] = [0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d];
/// `TradeEvent` discriminator.
pub const TRADE_EVENT_DISC: [u8; 8] = [0xbd, 0xdb, 0x7f, 0xd3, 0x4e, 0xe6, 0x61, 0xee];
/// `CreateEvent` discriminator.
pub const CREATE_EVENT_DISC: [u8; 8] = [0x1b, 0x72, 0xa9, 0x4d, 0xde, 0xeb, 0x63, 0x76];
/// `CompleteEvent` discriminator (graduation).
pub const COMPLETE_EVENT_DISC: [u8; 8] = [0x5f, 0x72, 0x61, 0x9c, 0xd4, 0x2e, 0x98, 0x08];
/// Wrapped SOL mint `So11111111111111111111111111111111111111112`.
pub const WSOL: Pubkey = Pubkey([
    0x06, 0x9b, 0x88, 0x57, 0xfe, 0xab, 0x81, 0x84, 0xfb, 0x68, 0x7f, 0x63, 0x46, 0x18, 0xc0, 0x35,
    0xda, 0xc4, 0x39, 0xdc, 0x1a, 0xeb, 0x3b, 0x55, 0x98, 0xa0, 0xf0, 0x00, 0x00, 0x00, 0x00, 0x01,
]);
/// Fixed prefix length of a `TradeEvent` (through `last_update_timestamp`).
const TRADE_PREFIX_LEN: usize = 250;
/// Largest base58 payload worth decoding (events are a few hundred bytes).
const MAX_DATA_CHARS: usize = 4096;
/// Scratch buffer size for base58 decoding.
pub const DECODE_BUF_LEN: usize = 4096;

/// A 32-byte Solana public key; hashed and compared as raw bytes, displayed as base58.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Pubkey(pub [u8; 32]);

impl Pubkey {
    pub const ZERO: Pubkey = Pubkey([0u8; 32]);

    pub fn from_base58(s: &str) -> Option<Self> {
        let mut out = [0u8; 32];
        match bs58::decode(s).onto(&mut out[..]) {
            Ok(32) => Some(Pubkey(out)),
            _ => None,
        }
    }

    pub fn to_base58(self) -> String {
        bs58::encode(&self.0).into_string()
    }

    /// `abcd..wxyz` form for tables.
    pub fn short(&self) -> String {
        let s = self.to_base58();
        if s.len() <= 12 {
            s
        } else {
            format!("{}..{}", &s[..5], &s[s.len() - 5..])
        }
    }

    /// First eight bytes as a little-endian integer: a cheap distinct-mint identifier.
    pub fn hash64(&self) -> u64 {
        let mut b = [0u8; 8];
        b.copy_from_slice(&self.0[..8]);
        u64::from_le_bytes(b)
    }
}

impl fmt::Display for Pubkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_base58())
    }
}

impl fmt::Debug for Pubkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_base58())
    }
}

impl serde::Serialize for Pubkey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_base58())
    }
}

impl<'de> Deserialize<'de> for Pubkey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s: Cow<'de, str> = Deserialize::deserialize(d)?;
        Pubkey::from_base58(&s).ok_or_else(|| D::Error::custom("invalid base58 pubkey"))
    }
}

/// Best-effort tail of a `TradeEvent` (fields after `last_update_timestamp`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TradeTail {
    pub ix_name: Option<String>,
    pub mayhem_mode: Option<bool>,
    pub cashback_fee_basis_points: Option<u64>,
    pub cashback: Option<u64>,
    pub buyback_fee_basis_points: Option<u64>,
    pub buyback_fee: Option<u64>,
    pub shareholders: Option<u32>,
    pub quote_mint: Option<Pubkey>,
    pub quote_amount: Option<u64>,
    pub virtual_quote_reserves: Option<u64>,
    pub real_quote_reserves: Option<u64>,
}

/// pump.fun `TradeEvent`; reserves are post-trade, `sol_amount` excludes fees.
#[derive(Clone, Debug, PartialEq)]
pub struct TradeEvent {
    pub mint: Pubkey,
    pub sol_amount: u64,
    pub token_amount: u64,
    pub is_buy: bool,
    pub user: Pubkey,
    pub timestamp: i64,
    pub virtual_sol_reserves: u64,
    pub virtual_token_reserves: u64,
    pub real_sol_reserves: u64,
    pub real_token_reserves: u64,
    pub fee_recipient: Pubkey,
    pub fee_basis_points: u64,
    pub fee: u64,
    pub creator: Pubkey,
    pub creator_fee_basis_points: u64,
    pub creator_fee: u64,
    pub track_volume: bool,
    pub total_unclaimed_tokens: u64,
    pub total_claimed_tokens: u64,
    pub current_sol_volume: u64,
    pub last_update_timestamp: i64,
    pub tail: TradeTail,
    /// Program the transaction went through (not part of the event; see the module comment).
    pub route: Route,
}

impl TradeEvent {
    /// True unless the tail names a quote mint that is neither the zero key (SOL curves
    /// emit `11111111111111111111111111111111`) nor wrapped SOL.
    pub fn is_sol_quote(&self) -> bool {
        match self.tail.quote_mint {
            None => true,
            Some(q) => q == Pubkey::ZERO || q == WSOL,
        }
    }

    pub fn is_mayhem(&self) -> bool {
        self.tail.mayhem_mode == Some(true)
    }
}

/// pump.fun `CreateEvent` (the URI is skipped).
#[derive(Clone, Debug, PartialEq)]
pub struct CreateEvent {
    pub name: String,
    pub symbol: String,
    pub mint: Pubkey,
    pub bonding_curve: Pubkey,
    pub user: Pubkey,
    pub creator: Pubkey,
    pub timestamp: i64,
    pub virtual_token_reserves: u64,
    pub virtual_sol_reserves: u64,
    pub real_token_reserves: u64,
    pub token_total_supply: u64,
    pub token_program: Pubkey,
    pub is_mayhem_mode: Option<bool>,
    pub is_cashback_enabled: Option<bool>,
    pub quote_mint: Option<Pubkey>,
    pub virtual_quote_reserves: Option<u64>,
    /// Program the launch transaction went through.
    pub route: Route,
}

impl CreateEvent {
    pub fn is_sol_quote(&self) -> bool {
        match self.quote_mint {
            None => true,
            Some(q) => q == Pubkey::ZERO || q == WSOL,
        }
    }
}

/// pump.fun `CompleteEvent`: the curve graduated.
#[derive(Clone, Debug, PartialEq)]
pub struct CompleteEvent {
    pub user: Pubkey,
    pub mint: Pubkey,
    pub bonding_curve: Pubkey,
    pub timestamp: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Trade(Box<TradeEvent>),
    Create(Box<CreateEvent>),
    Complete(CompleteEvent),
}

/// One successful transaction with its pump.fun events in instruction order.
#[derive(Clone, Debug, Default)]
pub struct DecodedTx {
    pub slot: u64,
    pub transaction_index: u64,
    pub has_transaction_index: bool,
    pub signature: String,
    pub events: Vec<Event>,
    /// Event payloads with a known discriminator that did not decode.
    pub decode_failures: u32,
}

/// Outcome of parsing one WebSocket text frame.
#[derive(Debug)]
pub enum Parsed {
    Notification(DecodedTx),
    /// A transaction that is not a successful one (should not happen with `failed: false`).
    Failed { signature: String },
    SubscribeAck(serde_json::Value),
    RpcError(String),
    Ignored,
}

#[derive(Debug)]
pub enum DecodeError {
    Json(serde_json::Error),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Json(e) => write!(f, "json: {e}"),
        }
    }
}

impl std::error::Error for DecodeError {}

// ---------------------------------------------------------------------------------------
// JSON envelopes (only the fields the scorer needs; everything else is skipped)
// ---------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow)]
    method: Option<Cow<'a, str>>,
    #[serde(borrow)]
    params: Option<Params<'a>>,
    result: Option<serde_json::Value>,
    error: Option<serde_json::Value>,
    id: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Params<'a> {
    #[serde(borrow)]
    result: NotifResult<'a>,
}

#[derive(Deserialize)]
struct NotifResult<'a> {
    slot: u64,
    #[serde(borrow)]
    signature: Cow<'a, str>,
    #[serde(rename = "transactionIndex")]
    transaction_index: Option<u64>,
    #[serde(borrow)]
    transaction: TxEnvelope<'a>,
}

#[derive(Deserialize)]
struct TxEnvelope<'a> {
    #[serde(borrow)]
    meta: Option<Meta<'a>>,
}

#[derive(Deserialize)]
struct Meta<'a> {
    err: Option<serde_json::Value>,
    #[serde(rename = "innerInstructions", borrow)]
    inner_instructions: Option<Vec<InnerGroup<'a>>>,
    #[serde(rename = "logMessages", borrow, default)]
    log_messages: Option<Vec<LogLine<'a>>>,
}

#[derive(Deserialize)]
struct InnerGroup<'a> {
    /// Position of the top-level instruction this group belongs to.
    index: Option<u64>,
    #[serde(borrow)]
    instructions: Vec<InnerIx<'a>>,
}

/// One log line, borrowed from the frame when it has no escapes (the common case) and
/// copied otherwise, so a line with an escaped quote never fails the whole notification.
struct LogLine<'a>(Cow<'a, str>);

impl<'de: 'a, 'a> Deserialize<'de> for LogLine<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Cow<'de, str>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a log line")
            }

            fn visit_borrowed_str<E: serde::de::Error>(self, v: &'de str) -> Result<Self::Value, E> {
                Ok(Cow::Borrowed(v))
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(Cow::Owned(v.to_owned()))
            }

            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(Cow::Owned(v))
            }
        }
        d.deserialize_str(V).map(LogLine)
    }
}

/// Program ids of the top-level instructions in order (`Program <id> invoke [1]` lines);
/// `None` once the log is truncated, because the positions can no longer be trusted.
fn top_level_programs<'a>(logs: &'a [LogLine<'_>]) -> Option<Vec<&'a str>> {
    let mut out = Vec::with_capacity(8);
    for line in logs {
        let line: &str = &line.0;
        if line.contains("Log truncated") {
            return None;
        }
        if let Some(rest) = line.strip_prefix("Program ")
            && let Some(id) = rest.strip_suffix(" invoke [1]")
            && !id.contains(' ')
        {
            out.push(id);
        }
    }
    Some(out)
}

/// The route of an inner-instruction group: the top-level program at its `index`.
fn route_of(top: Option<&[&str]>, index: Option<u64>) -> Route {
    let (Some(list), Some(i)) = (top, index) else {
        return Route::UNKNOWN;
    };
    usize::try_from(i)
        .ok()
        .and_then(|i| list.get(i))
        .and_then(|id| Pubkey::from_base58(id))
        .map_or(Route::UNKNOWN, Route::known)
}

#[derive(Deserialize)]
struct InnerIx<'a> {
    #[serde(borrow)]
    data: Option<Cow<'a, str>>,
}

/// `getTransaction` result shape (used by the fixture tests and any offline replay).
#[derive(Deserialize)]
struct RpcEnvelope<'a> {
    #[serde(borrow)]
    result: Option<RpcResult<'a>>,
}

#[derive(Deserialize)]
struct RpcResult<'a> {
    slot: u64,
    #[serde(rename = "transactionIndex")]
    transaction_index: Option<u64>,
    #[serde(borrow)]
    meta: Option<Meta<'a>>,
}

/// Parses one WebSocket text frame. `buf` is a reusable scratch buffer of
/// [`DECODE_BUF_LEN`] bytes.
pub fn parse_message(text: &str, buf: &mut [u8]) -> Result<Parsed, DecodeError> {
    let env: Envelope<'_> = serde_json::from_str(text).map_err(DecodeError::Json)?;
    if let Some(err) = env.error {
        return Ok(Parsed::RpcError(err.to_string()));
    }
    match (env.method.as_deref(), env.params) {
        (Some("transactionNotification"), Some(p)) => {
            let r = p.result;
            let Some(meta) = r.transaction.meta else {
                return Ok(Parsed::Ignored);
            };
            if meta.err.as_ref().is_some_and(|e| !e.is_null()) {
                return Ok(Parsed::Failed {
                    signature: r.signature.into_owned(),
                });
            }
            let mut tx = DecodedTx {
                slot: r.slot,
                transaction_index: r.transaction_index.unwrap_or(0),
                has_transaction_index: r.transaction_index.is_some(),
                signature: r.signature.into_owned(),
                events: Vec::new(),
                decode_failures: 0,
            };
            decode_events(&meta, buf, &mut tx);
            Ok(Parsed::Notification(tx))
        }
        (None, None) if env.id.is_some() => Ok(Parsed::SubscribeAck(
            env.result.unwrap_or(serde_json::Value::Null),
        )),
        _ => Ok(Parsed::Ignored),
    }
}

/// Parses a `getTransaction` (encoding base64, any version) JSON-RPC response.
pub fn decode_rpc_result(text: &str, buf: &mut [u8]) -> Result<Option<DecodedTx>, DecodeError> {
    let env: RpcEnvelope<'_> = serde_json::from_str(text).map_err(DecodeError::Json)?;
    let Some(r) = env.result else {
        return Ok(None);
    };
    let Some(meta) = r.meta else {
        return Ok(None);
    };
    let mut tx = DecodedTx {
        slot: r.slot,
        transaction_index: r.transaction_index.unwrap_or(0),
        has_transaction_index: r.transaction_index.is_some(),
        ..DecodedTx::default()
    };
    decode_events(&meta, buf, &mut tx);
    Ok(Some(tx))
}

/// Walks every inner instruction and appends the pump.fun events it finds, each tagged
/// with its group's route (resolved once per group that carries an event).
fn decode_events(meta: &Meta<'_>, buf: &mut [u8], tx: &mut DecodedTx) {
    let Some(groups) = &meta.inner_instructions else {
        return;
    };
    // None: no log at all or a truncated one; Some(list): top-level programs in order.
    let top: Option<Vec<&str>> = meta.log_messages.as_deref().and_then(top_level_programs);
    for group in groups {
        let mut route: Option<Route> = None;
        for ix in &group.instructions {
            let Some(data) = ix.data.as_deref() else {
                continue;
            };
            // 16 bytes of discriminators need at least 22 base58 characters.
            if data.len() < 22 || data.len() > MAX_DATA_CHARS {
                continue;
            }
            let Ok(n) = bs58::decode(data).onto(&mut buf[..]) else {
                continue;
            };
            let bytes = &buf[..n];
            if n < 16 || bytes[..8] != EVENT_CPI_DISC {
                continue;
            }
            let body = &bytes[16..];
            if bytes[8..16] == TRADE_EVENT_DISC {
                match decode_trade(body) {
                    Some(mut t) => {
                        t.route = *route.get_or_insert_with(|| route_of(top.as_deref(), group.index));
                        tx.events.push(Event::Trade(Box::new(t)));
                    }
                    None => tx.decode_failures += 1,
                }
            } else if bytes[8..16] == CREATE_EVENT_DISC {
                match decode_create(body) {
                    Some(mut c) => {
                        c.route = *route.get_or_insert_with(|| route_of(top.as_deref(), group.index));
                        tx.events.push(Event::Create(Box::new(c)));
                    }
                    None => tx.decode_failures += 1,
                }
            } else if bytes[8..16] == COMPLETE_EVENT_DISC {
                match decode_complete(body) {
                    Some(c) => tx.events.push(Event::Complete(c)),
                    None => tx.decode_failures += 1,
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Borsh reader
// ---------------------------------------------------------------------------------------

struct Reader<'a> {
    b: &'a [u8],
    o: usize,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, o: 0 }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.o.checked_add(n)?;
        let s = self.b.get(self.o..end)?;
        self.o = end;
        Some(s)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }

    fn bool(&mut self) -> Option<bool> {
        self.u8().map(|v| v != 0)
    }

    fn u32(&mut self) -> Option<u32> {
        let s = self.take(4)?;
        Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn u64(&mut self) -> Option<u64> {
        let s = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(s);
        Some(u64::from_le_bytes(a))
    }

    fn i64(&mut self) -> Option<i64> {
        self.u64().map(|v| v as i64)
    }

    fn pubkey(&mut self) -> Option<Pubkey> {
        let s = self.take(32)?;
        let mut a = [0u8; 32];
        a.copy_from_slice(s);
        Some(Pubkey(a))
    }

    /// Borsh string: u32 length then bytes (lossy UTF-8).
    fn string(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        let s = self.take(n)?;
        Some(String::from_utf8_lossy(s).into_owned())
    }
}

/// Decodes a `TradeEvent` body; the fixed prefix is mandatory, the tail is optional.
pub fn decode_trade(b: &[u8]) -> Option<TradeEvent> {
    if b.len() < TRADE_PREFIX_LEN {
        return None;
    }
    let mut r = Reader::new(b);
    let mut t = TradeEvent {
        mint: r.pubkey()?,
        sol_amount: r.u64()?,
        token_amount: r.u64()?,
        is_buy: r.bool()?,
        user: r.pubkey()?,
        timestamp: r.i64()?,
        virtual_sol_reserves: r.u64()?,
        virtual_token_reserves: r.u64()?,
        real_sol_reserves: r.u64()?,
        real_token_reserves: r.u64()?,
        fee_recipient: r.pubkey()?,
        fee_basis_points: r.u64()?,
        fee: r.u64()?,
        creator: r.pubkey()?,
        creator_fee_basis_points: r.u64()?,
        creator_fee: r.u64()?,
        track_volume: r.bool()?,
        total_unclaimed_tokens: r.u64()?,
        total_claimed_tokens: r.u64()?,
        current_sol_volume: r.u64()?,
        last_update_timestamp: r.i64()?,
        tail: TradeTail::default(),
        route: Route::UNKNOWN,
    };
    t.tail = decode_trade_tail(&mut r);
    Some(t)
}

/// Best-effort tail: stops at the first field that does not fit.
fn decode_trade_tail(r: &mut Reader<'_>) -> TradeTail {
    let mut tail = TradeTail::default();
    let Some(name) = r.string() else {
        return tail;
    };
    tail.ix_name = Some(name);
    tail.mayhem_mode = r.bool();
    if tail.mayhem_mode.is_none() {
        return tail;
    }
    tail.cashback_fee_basis_points = r.u64();
    tail.cashback = r.u64();
    tail.buyback_fee_basis_points = r.u64();
    tail.buyback_fee = r.u64();
    if tail.buyback_fee.is_none() {
        return tail;
    }
    let Some(n_sh) = r.u32() else {
        return tail;
    };
    tail.shareholders = Some(n_sh);
    // Each shareholder is a pubkey plus a u16 share; skip them.
    if r.take((n_sh as usize).saturating_mul(34)).is_none() {
        return tail;
    }
    tail.quote_mint = r.pubkey();
    tail.quote_amount = r.u64();
    tail.virtual_quote_reserves = r.u64();
    tail.real_quote_reserves = r.u64();
    tail
}

/// Decodes a `CreateEvent` body; the fields after `token_program` are optional.
pub fn decode_create(b: &[u8]) -> Option<CreateEvent> {
    let mut r = Reader::new(b);
    let name = r.string()?;
    let symbol = r.string()?;
    let _uri = r.string()?;
    let mut c = CreateEvent {
        name,
        symbol,
        mint: r.pubkey()?,
        bonding_curve: r.pubkey()?,
        user: r.pubkey()?,
        creator: r.pubkey()?,
        timestamp: r.i64()?,
        virtual_token_reserves: r.u64()?,
        virtual_sol_reserves: r.u64()?,
        real_token_reserves: r.u64()?,
        token_total_supply: r.u64()?,
        token_program: r.pubkey()?,
        is_mayhem_mode: None,
        is_cashback_enabled: None,
        quote_mint: None,
        virtual_quote_reserves: None,
        route: Route::UNKNOWN,
    };
    c.is_mayhem_mode = r.bool();
    c.is_cashback_enabled = r.bool();
    c.quote_mint = r.pubkey();
    c.virtual_quote_reserves = r.u64();
    Some(c)
}

/// Decodes a `CompleteEvent` body.
pub fn decode_complete(b: &[u8]) -> Option<CompleteEvent> {
    let mut r = Reader::new(b);
    Some(CompleteEvent {
        user: r.pubkey()?,
        mint: r.pubkey()?,
        bonding_curve: r.pubkey()?,
        timestamp: r.i64()?,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    const CREATE: &str = include_str!("../tests/fixtures/create.json");
    const BUY: &str = include_str!("../tests/fixtures/trade_buy.json");
    const SELL: &str = include_str!("../tests/fixtures/trade_sell.json");
    const EXPECTED: &str = include_str!("../tests/fixtures/expected.json");

    fn expected(name: &str) -> serde_json::Value {
        let v: serde_json::Value = serde_json::from_str(EXPECTED).unwrap();
        v[name].clone()
    }

    fn decode(text: &str) -> DecodedTx {
        let mut buf = vec![0u8; DECODE_BUF_LEN];
        decode_rpc_result(text, &mut buf).unwrap().unwrap()
    }

    /// Field-by-field comparison with the values `recovered/session2/scripts/decode.py` produced.
    fn assert_trade_matches(t: &TradeEvent, e: &serde_json::Value) {
        assert_eq!(e["kind"], "trade");
        assert_eq!(t.mint.to_base58(), e["mint"]);
        assert_eq!(t.user.to_base58(), e["user"]);
        assert_eq!(t.is_buy, e["is_buy"].as_bool().unwrap());
        assert_eq!(t.sol_amount, e["sol_amount"].as_u64().unwrap());
        assert_eq!(t.token_amount, e["token_amount"].as_u64().unwrap());
        assert_eq!(t.timestamp, e["timestamp"].as_i64().unwrap());
        assert_eq!(t.virtual_sol_reserves, e["virtual_sol_reserves"].as_u64().unwrap());
        assert_eq!(t.virtual_token_reserves, e["virtual_token_reserves"].as_u64().unwrap());
        assert_eq!(t.real_sol_reserves, e["real_sol_reserves"].as_u64().unwrap());
        assert_eq!(t.real_token_reserves, e["real_token_reserves"].as_u64().unwrap());
        assert_eq!(t.fee_recipient.to_base58(), e["fee_recipient"]);
        assert_eq!(t.fee_basis_points, e["fee_basis_points"].as_u64().unwrap());
        assert_eq!(t.fee, e["fee"].as_u64().unwrap());
        assert_eq!(t.creator.to_base58(), e["creator"]);
        assert_eq!(t.creator_fee_basis_points, e["creator_fee_basis_points"].as_u64().unwrap());
        assert_eq!(t.creator_fee, e["creator_fee"].as_u64().unwrap());
        assert_eq!(t.track_volume, e["track_volume"].as_bool().unwrap());
        assert_eq!(t.total_unclaimed_tokens, e["total_unclaimed_tokens"].as_u64().unwrap());
        assert_eq!(t.total_claimed_tokens, e["total_claimed_tokens"].as_u64().unwrap());
        assert_eq!(t.current_sol_volume, e["current_sol_volume"].as_u64().unwrap());
        assert_eq!(t.last_update_timestamp, e["last_update_timestamp"].as_i64().unwrap());
        // The reference leaves the tail undecoded; check its length and our parse of it.
        let rest_len = e["rest_len"].as_u64().unwrap() as usize;
        let rest = e["rest_hex"].as_str().unwrap();
        assert_eq!(rest.len(), rest_len * 2);
        let name = t.tail.ix_name.as_deref().unwrap();
        assert_eq!(rest_len, 4 + name.len() + 1 + 32 + 4 + 32 + 24);
        assert_eq!(t.tail.quote_amount, Some(t.sol_amount));
        assert_eq!(t.tail.virtual_quote_reserves, Some(t.virtual_sol_reserves));
        assert_eq!(t.tail.real_quote_reserves, Some(t.real_sol_reserves));
        assert_eq!(t.tail.quote_mint, Some(Pubkey::ZERO));
        assert_eq!(t.tail.mayhem_mode, Some(false));
        assert!(t.is_sol_quote());
    }

    #[test]
    fn create_fixture_matches_reference() {
        let tx = decode(CREATE);
        let e = expected("create.json");
        assert_eq!(tx.slot, e["slot"].as_u64().unwrap());
        assert_eq!(tx.transaction_index, e["transactionIndex"].as_u64().unwrap());
        assert!(tx.has_transaction_index);
        assert_eq!(tx.decode_failures, 0);
        assert_eq!(tx.events.len(), 2, "create + dev buy");
        let Event::Create(c) = &tx.events[0] else {
            panic!("first event is the CreateEvent");
        };
        assert_eq!(c.mint.to_base58(), "2kno9Uk98M5yDGQU1byzmfZ3QPbNi9rGyp4R1vFypump");
        assert_eq!(c.creator.to_base58(), "CzbN6T1gKkKutvuPXcxNmV8FLqzjsDWebWmg9o8e2ZbU");
        assert_eq!(c.user, c.creator);
        assert_eq!(c.symbol, "UP");
        assert_eq!(c.name, "Up and to the Right");
        assert_eq!(c.virtual_sol_reserves, 30_000_000_000);
        assert_eq!(c.virtual_token_reserves, 1_073_000_000_000_000);
        assert_eq!(c.real_token_reserves, 793_100_000_000_000);
        assert_eq!(c.token_total_supply, 1_000_000_000_000_000);
        assert_eq!(c.is_mayhem_mode, Some(false));
        assert_eq!(c.is_cashback_enabled, Some(true));
        assert_eq!(c.quote_mint, Some(Pubkey::ZERO));
        assert_eq!(c.virtual_quote_reserves, Some(30_000_000_000));
        assert!(c.is_sol_quote());
        let Event::Trade(t) = &tx.events[1] else {
            panic!("second event is the dev buy");
        };
        assert_trade_matches(t, &e["events"][1]);
        assert_eq!(t.user, c.creator, "dev buy is by the creator");
        assert_eq!(t.sol_amount, 2_500_000_000);
        assert_eq!(t.tail.ix_name.as_deref(), Some("buy"));
    }

    #[test]
    fn buy_fixture_matches_reference() {
        let tx = decode(BUY);
        let e = expected("trade_buy.json");
        assert_eq!(tx.slot, e["slot"].as_u64().unwrap());
        assert_eq!(tx.transaction_index, e["transactionIndex"].as_u64().unwrap());
        assert_eq!(tx.events.len(), 1);
        let Event::Trade(t) = &tx.events[0] else {
            panic!("trade");
        };
        assert!(t.is_buy);
        assert_trade_matches(t, &e["events"][0]);
        assert_eq!(t.tail.ix_name.as_deref(), Some("buy"));
    }

    #[test]
    fn sell_fixture_matches_reference() {
        let tx = decode(SELL);
        let e = expected("trade_sell.json");
        assert_eq!(tx.slot, e["slot"].as_u64().unwrap());
        assert_eq!(tx.events.len(), 1);
        let Event::Trade(t) = &tx.events[0] else {
            panic!("trade");
        };
        assert!(!t.is_buy);
        assert_trade_matches(t, &e["events"][0]);
        assert_eq!(t.tail.ix_name.as_deref(), Some("sell"));
        assert_eq!(t.creator_fee, 14_953_119);
    }

    #[test]
    fn truncated_tail_never_fails_a_trade() {
        let tx = decode(BUY);
        let Event::Trade(full) = &tx.events[0] else {
            panic!("trade");
        };
        // Rebuild the raw body from the fixture and cut it at several points.
        let v: serde_json::Value = serde_json::from_str(BUY).unwrap();
        let mut body = Vec::new();
        for g in v["result"]["meta"]["innerInstructions"].as_array().unwrap() {
            for ix in g["instructions"].as_array().unwrap() {
                let d = bs58::decode(ix["data"].as_str().unwrap()).into_vec().unwrap();
                if d.len() > 16 && d[..8] == EVENT_CPI_DISC && d[8..16] == TRADE_EVENT_DISC {
                    body = d[16..].to_vec();
                }
            }
        }
        assert!(body.len() > TRADE_PREFIX_LEN);
        for cut in [TRADE_PREFIX_LEN, TRADE_PREFIX_LEN + 3, TRADE_PREFIX_LEN + 8, body.len() - 10] {
            let t = decode_trade(&body[..cut]).expect("prefix decodes");
            assert_eq!(t.mint, full.mint);
            assert_eq!(t.virtual_sol_reserves, full.virtual_sol_reserves);
            assert!(t.is_sol_quote(), "unknown quote is treated as SOL");
        }
        assert!(decode_trade(&body[..TRADE_PREFIX_LEN - 1]).is_none());
    }

    #[test]
    fn notification_envelope_parses() {
        let v: serde_json::Value = serde_json::from_str(SELL).unwrap();
        let notif = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "transactionNotification",
            "params": {
                "subscription": 42,
                "result": {
                    "transaction": {"transaction": ["AAAA", "base64"], "meta": v["result"]["meta"], "version": 0},
                    "signature": "33dKhsrtT2JWmGMDtiYJeRt7VRT8US3cK4TTWJfsrrXBSVj64XkqRtgt519knebf427YYcMNo8QTb5svbZmsexDi",
                    "slot": v["result"]["slot"],
                    "transactionIndex": 1168
                }
            }
        });
        let mut buf = vec![0u8; DECODE_BUF_LEN];
        let text = notif.to_string();
        match parse_message(&text, &mut buf).unwrap() {
            Parsed::Notification(tx) => {
                assert_eq!(tx.slot, 445_248_075);
                assert_eq!(tx.transaction_index, 1168);
                assert_eq!(tx.events.len(), 1);
                assert!(tx.signature.starts_with("33dKhsrt"));
            }
            other => panic!("unexpected {other:?}"),
        }
        let ack = r#"{"jsonrpc":"2.0","id":1,"result":123}"#;
        assert!(matches!(parse_message(ack, &mut buf).unwrap(), Parsed::SubscribeAck(_)));
        let err = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"bad"}}"#;
        assert!(matches!(parse_message(err, &mut buf).unwrap(), Parsed::RpcError(_)));
        assert!(parse_message("not json", &mut buf).is_err());
    }

    /// The route of every event in a fixture, as labels.
    fn routes(text: &str) -> Vec<String> {
        decode(text)
            .events
            .iter()
            .map(|e| match e {
                Event::Trade(t) => crate::route::label_of(t.route),
                Event::Create(c) => crate::route::label_of(c.route),
                Event::Complete(_) => String::from("complete"),
            })
            .collect()
    }

    #[test]
    fn routes_follow_the_top_level_program_of_the_group() {
        // create.json: groups at index 2 (CreateEvent) and 4 (dev buy), both top-level pump.fun
        let tx = decode(CREATE);
        let Event::Create(c) = &tx.events[0] else {
            panic!("create");
        };
        assert_eq!(c.route.0.map(|p| p.to_base58()).as_deref(), Some("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"));
        assert_eq!(routes(CREATE), ["direct", "direct"]);
        // trade_buy.json: group index 3 -> FLASHX8... (Axiom)
        let tx = decode(BUY);
        let Event::Trade(t) = &tx.events[0] else {
            panic!("trade");
        };
        assert_eq!(t.route.0.map(|p| p.to_base58()).as_deref(), Some("FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"));
        assert_eq!(routes(BUY), ["axiom"]);
        // trade_sell.json: group index 2 -> DF1ow4... (DFlow)
        let tx = decode(SELL);
        let Event::Trade(t) = &tx.events[0] else {
            panic!("trade");
        };
        assert_eq!(t.route.0.map(|p| p.to_base58()).as_deref(), Some("DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH"));
        assert_eq!(routes(SELL), ["dflow"]);
    }

    #[test]
    fn truncated_or_inconsistent_logs_give_an_unknown_route() {
        let mut buf = vec![0u8; DECODE_BUF_LEN];
        let mut with_logs = |edit: &dyn Fn(&mut serde_json::Value)| {
            let mut v: serde_json::Value = serde_json::from_str(BUY).unwrap();
            edit(&mut v["result"]["meta"]);
            let text = v.to_string();
            let tx = decode_rpc_result(&text, &mut buf).unwrap().unwrap();
            let Event::Trade(t) = &tx.events[0] else {
                panic!("trade");
            };
            (t.route, crate::route::label_of(t.route))
        };
        // a truncated log: the invoke lines after the cut are missing, so nothing is trusted
        let (r, label) = with_logs(&|m| {
            let logs = m["logMessages"].as_array_mut().unwrap();
            logs.truncate(4);
            logs.push(serde_json::Value::String("Log truncated".into()));
        });
        assert_eq!(r, Route::UNKNOWN);
        assert_eq!(label, "unknown");
        // the group index points past the top-level list
        let (r, _) = with_logs(&|m| m["innerInstructions"][1]["index"] = serde_json::json!(9));
        assert_eq!(r, Route::UNKNOWN);
        // no log messages at all (null)
        let (r, _) = with_logs(&|m| m["logMessages"] = serde_json::Value::Null);
        assert_eq!(r, Route::UNKNOWN);
        // an escaped quote inside a log line is copied, never a parse failure
        let (r, label) = with_logs(&|m| {
            let logs = m["logMessages"].as_array_mut().unwrap();
            logs.insert(0, serde_json::Value::String("Program log: \"quoted\" \u{e9}".into()));
        });
        assert_eq!(label, "axiom");
        assert!(r.0.is_some());
        // a group without an index is unknown too
        let (r, _) = with_logs(&|m| {
            m["innerInstructions"][1].as_object_mut().unwrap().remove("index");
        });
        assert_eq!(r, Route::UNKNOWN);
    }

    #[test]
    fn wsol_constant_is_correct() {
        assert_eq!(WSOL.to_base58(), "So11111111111111111111111111111111111111112");
        assert_eq!(Pubkey::ZERO.to_base58(), "11111111111111111111111111111111");
        let p = Pubkey::from_base58("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P").unwrap();
        assert_eq!(p.to_base58(), "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P");
        assert_eq!(p.short(), "6EF8r..EwF6P");
    }
}
