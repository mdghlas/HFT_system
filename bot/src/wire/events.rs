//! pump.fun anchor events, ported from `scorer/src/decode.rs:1682-1930` (`Reader`, `decode_trade`,
//! `decode_trade_tail`, `decode_create`, `decode_complete`).  The bot reads them from a WS
//! frame's `meta.innerInstructions` (the self-CPI whose data is `EVENT_CPI_TAG ‖ disc ‖ body`,
//! `bot/facts/streams.md:58-59`) for the tier-2 cross-check of SPEC §4.5 and for lane-C launch
//! attribution; a pre-confirmation frame never carries one (`terminals.md:98`).
//!
//! Dispatch is on the emitting program (the caller resolves the inner instruction's program id
//! to `PUMP`), never on the discriminator alone: Raydium LaunchLab emits a `TradeEvent` with the
//! same eight bytes (`terminals.md:100-101`).  Every field offset is the Borsh layout the scorer
//! verified against `recovered/session2/scripts/decode.py` (`decode.rs:1965-1985`).
//!
//! `wire::layout::TradeEvent` (the harness's fixed-prefix decoder the templates use) stays as it
//! is; this module is the full port with the optional tail.

use solana_pubkey::Pubkey;

use super::{COMPLETE_EVENT_DISC, CREATE_EVENT_DISC, EVENT_CPI_TAG, TRADE_EVENT_DISC};

/// Bytes of the mandatory `TradeEvent` prefix (`decode.rs:94`).
pub const TRADE_PREFIX_LEN: usize = 250;
/// Size of the tail's quote block: `quote_mint` (32) and three `u64`s (`decode.rs:1803`).
const QUOTE_BLOCK_LEN: usize = 32 + 3 * 8;
/// One shareholder entry: a pubkey and a `u16` share (`decode.rs:1805`).
const SHAREHOLDER_LEN: usize = 34;
/// The holder-rewards pair (`decode.rs:1855`).
const HOLDER_REWARDS_LEN: usize = 2 * 8;
/// A create's quote block: `quote_mint` (32) + `virtual_quote_reserves` (8) (`decode.rs:1893`).
const CREATE_QUOTE_BLOCK_LEN: usize = 32 + 8;

/// The scorer's bounded Borsh reader (`decode.rs:1682-1750`): every read is checked, nothing panics.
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
    fn remaining(&self) -> usize {
        self.b.len().saturating_sub(self.o)
    }
    fn unread(&self) -> u32 {
        u32::try_from(self.remaining()).unwrap_or(u32::MAX)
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
        Some(Pubkey::new_from_array(a))
    }
    /// Borsh string: u32 length then bytes (lossy UTF-8); reads nothing when it does not fit.
    fn string(&mut self) -> Option<String> {
        let start = self.o;
        let s = self.u32().and_then(|n| self.take(usize::try_from(n).ok()?));
        let Some(s) = s else {
            self.o = start;
            return None;
        };
        Some(String::from_utf8_lossy(s).into_owned())
    }
}

/// Where the best-effort tail read stopped (`decode.rs` `TailStop`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TailStop {
    IxName,
    Mayhem,
    Fees,
    Shareholders,
    Quote,
    HolderRewards,
    #[default]
    Complete,
}

/// The optional tail of a `TradeEvent` (`decode.rs` `TradeTail`), group by group.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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
    pub holder_rewards_bps: Option<u64>,
    pub holder_rewards: Option<u64>,
    pub stopped_at: TailStop,
    pub bytes_unread: u32,
}

/// pump's `TradeEvent`, the full port of `decode.rs` `TradeEvent` minus the scorer's
/// pipeline fields (`route`, `payer`, `user_pre_lamports`, `ix_stack_height`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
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
}

impl Trade {
    /// What the user paid on a buy: the curve amount plus both fees (SPEC §4.5's comparison;
    /// `gmgn_verified.json` "sol_in == sol_amount + fee + creator_fee").
    pub fn buy_total(&self) -> u64 {
        self.sol_amount.saturating_add(self.fee).saturating_add(self.creator_fee)
    }
}

/// Decodes a `TradeEvent` body (after the 16-byte tag + discriminator); the fixed prefix is
/// mandatory, the tail optional (`decode_trade`, `decode.rs:1754-1789`).
pub fn decode_trade(b: &[u8]) -> Option<Trade> {
    if b.len() < TRADE_PREFIX_LEN {
        return None;
    }
    let mut r = Reader::new(b);
    let mut t = Trade {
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
    };
    t.tail.stopped_at = read_trade_tail(&mut r, &mut t.tail);
    t.tail.bytes_unread = r.unread();
    Some(t)
}

/// `read_trade_tail` (`decode.rs:1809-1853`): group by group in layout order, stopping at the
/// first group that does not fit; a group that does not fit consumes nothing.
fn read_trade_tail(r: &mut Reader<'_>, tail: &mut TradeTail) -> TailStop {
    let Some(name) = r.string() else {
        return TailStop::IxName;
    };
    tail.ix_name = Some(name);
    let Some(mayhem) = r.bool() else {
        return TailStop::Mayhem;
    };
    tail.mayhem_mode = Some(mayhem);
    for field in [&mut tail.cashback_fee_basis_points, &mut tail.cashback, &mut tail.buyback_fee_basis_points, &mut tail.buyback_fee] {
        let Some(v) = r.u64() else {
            return TailStop::Fees;
        };
        *field = Some(v);
    }
    let start = r.o;
    let listed = r.u32().and_then(|n| r.take(usize::try_from(n).ok()?.checked_mul(SHAREHOLDER_LEN)?).map(|_| n));
    let Some(n_sh) = listed else {
        r.o = start;
        return TailStop::Shareholders;
    };
    tail.shareholders = Some(n_sh);
    let Some(block) = r.take(QUOTE_BLOCK_LEN) else {
        return TailStop::Quote;
    };
    let mut q = Reader::new(block);
    tail.quote_mint = q.pubkey();
    tail.quote_amount = q.u64();
    tail.virtual_quote_reserves = q.u64();
    tail.real_quote_reserves = q.u64();
    if r.unread() == 0 {
        return TailStop::Complete;
    }
    let Some(pair) = r.take(HOLDER_REWARDS_LEN) else {
        return TailStop::HolderRewards;
    };
    let mut h = Reader::new(pair);
    tail.holder_rewards_bps = h.u64();
    tail.holder_rewards = h.u64();
    TailStop::Complete
}

/// pump's `CreateEvent` (`decode.rs` `CreateEvent`, minus the pipeline fields).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Create {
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
    pub extra_u64: Option<u64>,
    pub is_holder_reward: Option<bool>,
    pub bytes_unread: u32,
}

/// `decode_create` (`decode.rs:1859-1889`): the fields after `token_program` are optional.
pub fn decode_create(b: &[u8]) -> Option<Create> {
    let mut r = Reader::new(b);
    let name = r.string()?;
    let symbol = r.string()?;
    let _uri = r.string()?;
    let mut c = Create {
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
        extra_u64: None,
        is_holder_reward: None,
        bytes_unread: 0,
    };
    read_create_tail(&mut r, &mut c);
    c.bytes_unread = r.unread();
    Some(c)
}

/// `read_create_tail` (`decode.rs:1897-1913`).
fn read_create_tail(r: &mut Reader<'_>, c: &mut Create) -> Option<()> {
    c.is_mayhem_mode = Some(r.bool()?);
    c.is_cashback_enabled = Some(r.bool()?);
    let mut q = Reader::new(r.take(CREATE_QUOTE_BLOCK_LEN)?);
    c.quote_mint = q.pubkey();
    c.virtual_quote_reserves = q.u64();
    c.extra_u64 = Some(r.u64()?);
    let start = r.o;
    match r.u8()? {
        0 => c.is_holder_reward = Some(false),
        1 => c.is_holder_reward = Some(true),
        _ => r.o = start,
    }
    Some(())
}

/// pump's `CompleteEvent` (`decode.rs` `CompleteEvent`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Complete {
    pub user: Pubkey,
    pub mint: Pubkey,
    pub bonding_curve: Pubkey,
    pub timestamp: i64,
    pub quote_mint: Option<Pubkey>,
    pub bytes_unread: u32,
}

/// `decode_complete` (`decode.rs:1916-1929`): `quote_mint` is optional (a 104-byte body predates it).
pub fn decode_complete(b: &[u8]) -> Option<Complete> {
    let mut r = Reader::new(b);
    let mut c = Complete {
        user: r.pubkey()?,
        mint: r.pubkey()?,
        bonding_curve: r.pubkey()?,
        timestamp: r.i64()?,
        quote_mint: None,
        bytes_unread: 0,
    };
    c.quote_mint = r.pubkey();
    c.bytes_unread = r.unread();
    Some(c)
}

/// One decoded pump event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Trade(Trade),
    Create(Create),
    Complete(Complete),
}

/// Decodes a self-CPI inner instruction's data: `EVENT_CPI_TAG ‖ disc ‖ body`
/// (`decode.rs:69-75`, `streams.md:58-59`).  `None` for anything else — the caller has already
/// established the emitting program is `PUMP`.
pub fn decode_event(data: &[u8]) -> Option<Event> {
    if data.len() < 16 || data[0..8] != EVENT_CPI_TAG {
        return None;
    }
    let (disc, body) = (&data[8..16], &data[16..]);
    if disc == TRADE_EVENT_DISC {
        decode_trade(body).map(Event::Trade)
    } else if disc == CREATE_EVENT_DISC {
        decode_create(body).map(Event::Create)
    } else if disc == COMPLETE_EVENT_DISC {
        decode_complete(body).map(Event::Complete)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    /// Serialises a trade body the way pump does, so the port is checked field for field.
    fn trade_body(with_tail: bool) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(key(1).as_ref()); // mint
        b.extend_from_slice(&1_000u64.to_le_bytes()); // sol_amount
        b.extend_from_slice(&2_000u64.to_le_bytes()); // token_amount
        b.push(1); // is_buy
        b.extend_from_slice(key(2).as_ref()); // user
        b.extend_from_slice(&7i64.to_le_bytes()); // timestamp
        for v in [30u64, 31, 32, 33] {
            b.extend_from_slice(&v.to_le_bytes()); // reserves
        }
        b.extend_from_slice(key(3).as_ref()); // fee_recipient
        b.extend_from_slice(&95u64.to_le_bytes()); // fee_basis_points
        b.extend_from_slice(&10u64.to_le_bytes()); // fee
        b.extend_from_slice(key(4).as_ref()); // creator
        b.extend_from_slice(&30u64.to_le_bytes()); // creator_fee_basis_points
        b.extend_from_slice(&3u64.to_le_bytes()); // creator_fee
        b.push(0); // track_volume
        for v in [40u64, 41, 42] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&8i64.to_le_bytes()); // last_update_timestamp
        assert_eq!(b.len(), TRADE_PREFIX_LEN);
        if with_tail {
            b.extend_from_slice(&3u32.to_le_bytes());
            b.extend_from_slice(b"buy");
            b.push(0); // mayhem
            for v in [0u64, 0, 0, 0] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b.extend_from_slice(&0u32.to_le_bytes()); // shareholders
            b.extend_from_slice(key(5).as_ref()); // quote_mint
            for v in [1_000u64, 30, 32] {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        b
    }

    #[test]
    fn trade_prefix_and_tail_decode() {
        let t = decode_trade(&trade_body(true)).expect("trade");
        assert_eq!(t.mint, key(1));
        assert_eq!(t.sol_amount, 1_000);
        assert_eq!(t.token_amount, 2_000);
        assert!(t.is_buy);
        assert_eq!(t.user, key(2));
        assert_eq!(t.fee, 10);
        assert_eq!(t.creator_fee, 3);
        assert_eq!(t.buy_total(), 1_013);
        assert_eq!(t.tail.ix_name.as_deref(), Some("buy"));
        assert_eq!(t.tail.quote_mint, Some(key(5)));
        assert_eq!(t.tail.stopped_at, TailStop::Complete);
        assert_eq!(t.tail.bytes_unread, 0);
        // the prefix alone is complete with an empty tail; one byte short is nothing
        let short = decode_trade(&trade_body(false)).expect("prefix only");
        assert_eq!(short.tail.stopped_at, TailStop::IxName);
        assert!(decode_trade(&trade_body(false)[..TRADE_PREFIX_LEN - 1]).is_none());
        // the event wrapper
        let mut data = EVENT_CPI_TAG.to_vec();
        data.extend_from_slice(&TRADE_EVENT_DISC);
        data.extend_from_slice(&trade_body(true));
        assert!(matches!(decode_event(&data), Some(Event::Trade(_))));
        assert!(decode_event(&data[1..]).is_none());
    }

    #[test]
    fn create_and_complete_decode() {
        let mut b = Vec::new();
        for s in ["N", "S", "uri"] {
            b.extend_from_slice(&(s.len() as u32).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
        }
        for k in [1u8, 2, 3, 4] {
            b.extend_from_slice(key(k).as_ref());
        }
        b.extend_from_slice(&9i64.to_le_bytes());
        for v in [1u64, 2, 3, 4] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(key(6).as_ref()); // token_program
        let c = decode_create(&b).expect("create");
        assert_eq!((c.name.as_str(), c.symbol.as_str()), ("N", "S"));
        assert_eq!(c.mint, key(1));
        assert_eq!(c.creator, key(4));
        assert_eq!(c.token_program, key(6));
        assert_eq!(c.is_mayhem_mode, None);
        b.push(1); // mayhem
        b.push(0); // cashback
        b.extend_from_slice(key(7).as_ref());
        b.extend_from_slice(&5u64.to_le_bytes());
        b.extend_from_slice(&6u64.to_le_bytes());
        b.push(1); // holder reward
        let c = decode_create(&b).expect("create v2");
        assert_eq!(c.is_mayhem_mode, Some(true));
        assert_eq!(c.is_cashback_enabled, Some(false));
        assert_eq!(c.quote_mint, Some(key(7)));
        assert_eq!(c.is_holder_reward, Some(true));
        assert_eq!(c.bytes_unread, 0);

        let mut d = Vec::new();
        for k in [1u8, 2, 3] {
            d.extend_from_slice(key(k).as_ref());
        }
        d.extend_from_slice(&1i64.to_le_bytes());
        let x = decode_complete(&d).expect("complete");
        assert_eq!(x.mint, key(2));
        assert_eq!(x.quote_mint, None);
        assert!(decode_complete(&d[..100]).is_none());
    }
}
