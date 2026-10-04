//! Tier 2 — side, size, coin, per terminal (bot/SPEC.md §4.3 table; `bot/facts/terminals.md` §4,
//! traps §7; worked examples `research/docs/verified/{axiom,padre,pumpfun_mobile,gmgn}_verified.json`,
//! copied verbatim into `bot/tests/fixtures/`).  Route by **program id first, discriminator
//! second** (trap 1: GMgnVFR8's buy disc equals pump's `buy` with the arguments reversed).
//! Offsets are into the instruction's `data`; `ta[i]` into its account list, resolved.
//! A size of 0 → `Discard(SizeZero)` (trap 7).  Everything not in the tables → `Discard(Unknown)`.
//!
//! The two ROUTER decodes — Axiom and Padre, the ones that drift (DECISIONS 45, 47, 50) — live in
//! the sibling module `routers`, which uses the ids, discriminators and helpers declared here.
//! The split keeps both files inside the project's ~900-line rule; the dispatch is unchanged.

use solana_pubkey::Pubkey;

use super::{DiscardReason, FrameCtx, LaunchArgs, Trigger, TriggerKey};
use crate::envelope::{CompiledIx, TxView};
use crate::list::{ListSnapshot, Role2};
use crate::types::{Lane, Side, Venue};
use crate::wire::{pk, BUY_EXACT_SOL_IN_DISC, PAMM, PUMP, SELL_DISC, TOKEN, TOKEN22, WSOL};

// ------------------------------------------------------------------ program ids (`terminals.md` §2)

/// Axiom router — `axiom_verified.json:3`.
pub const AXIOM: Pubkey = pk("FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9");
/// Padre `terminal-proxy` — `padre_verified.json:3`.
pub const PADRE: Pubkey = pk("term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3");
/// pump.fun mobile proxy — `pumpfun_mobile_verified.json:3`.
pub const PUMP_MOBILE: Pubkey = pk("6Vo3245eszAb5wuqEMw8mGdbfRUdKbHhDHP5LcaGuTAB");
/// GMGN pump proxy (`gmgn-pump-fun`) — `gmgn_verified.json:3`.
pub const GMGN_PUMP: Pubkey = pk("GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb");
/// GMGN aggregator (`gmgn-solana-dex-swap`) — DISCARD — `gmgn_verified.json:5`.
pub const GMGN_DEX: Pubkey = pk("GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1");

/// Routers that are always DISCARD (`terminals.md` §5; ids `scorer/src/route.rs:54-67`,
/// `scorer/src/preconf.rs:240-380`), counted per program id.
pub const KNOWN_ROUTERS: [(Pubkey, &str); 15] = [
    (pk("JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4"), "jupiter"),
    (GMGN_DEX, "gmgn-dex"),
    (pk("DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH"), "dflow"),
    (pk("b1oomGGqPKGD6errbyfbVMBuzSC8WtAAYo8MwNafWW1"), "bloom"),
    (pk("proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u"), "okx"),
    (pk("BSfD6SHZigAfDWSjzD5Q41jw8LmKwtmjskPH9XW1mrRW"), "photon"),
    (pk("BBRouter1cVunVXvkcqeKkZQcBK7ruan37PPm3xzWaXD"), "bbrouter"),
    (pk("MAyhSmzXzV1pTf7LsNkrNwkWKTo4ougAJ1PPg47MD4e"), "mayhem"),
    (pk("3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA"), "target-router"),
    (pk("G7MVcM9YzGxrmLtmobUgyt8A6WhQ2dgQX3aSJcPejdEp"), "gmgn-clone"),
    (pk("GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU"), "gsaj3"),
    (pk("J7pourVwqP1VtRNBiFNqbdGxwkx7ta2LHAURURRRJqmd"), "j7pour"),
    (pk("DDDDUigGhUBq9LGJFEsbNckwuQiYJY6y5kFXF5tbpL9Z"), "embedded-dddd"),
    (pk("DJtncJgdXjcbbYHgN2fXN6DzEFzrW7Zf5Qi7SDgv1wbW"), "embedded-djtn"),
    // the fourth embedded-CPI router of `terminals.md:282` (`preconf.rs:22-25,344-378,638-658`);
    // without it its ALT-loaded instructions produce no discard at all
    (pk("3CSRQSomjeEdimgg2jZxWLaq53drtzVnu25PTBpL2rhi"), "embedded-3csr"),
];

// ------------------------------------------------------------------ discriminators

/// pump `buy` (tokens out, max_sol_cost) — `terminals.md:81`; GMGN reuses it with (sol_in, min_tokens).
pub const PUMP_BUY_DISC: [u8; 8] = [0x66, 0x06, 0x3d, 0x12, 0x01, 0xda, 0xeb, 0xea];
/// pump `buy_exact_quote_in_v2` — `terminals.md:84`.
pub const BUY_EXACT_QUOTE_IN_V2_DISC: [u8; 8] = [0xc2, 0xab, 0x1c, 0x46, 0x68, 0x4d, 0x5b, 0x2f];
/// pump `sell_v2` — `terminals.md:85`.
pub const SELL_V2_DISC: [u8; 8] = [0x5d, 0xf6, 0x82, 0x3c, 0xe7, 0xe9, 0x40, 0xb2];
/// pump `buy_v2` (USDC-quoted) — `terminals.md:86`.
pub const BUY_V2_DISC: [u8; 8] = [0xb8, 0x17, 0xee, 0x61, 0x67, 0xc5, 0xd3, 0x3d];
/// pump `create` — `terminals.md:87`.
pub const CREATE_DISC: [u8; 8] = [0x18, 0x1e, 0xc8, 0x28, 0x05, 0x1c, 0x07, 0x77];
/// pump `create_v2` — `terminals.md:88`.
pub const CREATE_V2_DISC: [u8; 8] = [0xd6, 0x90, 0x4c, 0xec, 0x5f, 0x8b, 0x31, 0xb4];
/// PAMM `buy_exact_quote_in` — `terminals.md:90`.
pub const AMM_BUY_EXACT_QUOTE_IN_DISC: [u8; 8] = [0xc6, 0x2e, 0x15, 0x52, 0xb4, 0xd9, 0xe8, 0x70];
/// Padre `ValidateNonce` — `padre_verified.json:37`.
pub const PADRE_VALIDATE_NONCE_DISC: [u8; 8] = [0xde, 0x44, 0xee, 0x3b, 0xb9, 0xb6, 0x3f, 0x88];
/// Padre bookkeeping instructions — `padre_verified.json:44-56, 126-131`.
pub const PADRE_ROUTE_OPEN_DISC: [u8; 8] = [0x49, 0xf2, 0xac, 0xe2, 0x9e, 0x1c, 0x9a, 0x3f];
pub const PADRE_ROUTE_CLOSE_DISC: [u8; 8] = [0x3f, 0x09, 0x72, 0x42, 0x04, 0xf5, 0x2f, 0xa1];
pub const PADRE_INITIALIZE_DISC: [u8; 8] = [0xaf, 0xaf, 0x6d, 0x1f, 0x0d, 0x98, 0x9b, 0xed];
pub const PADRE_RAYDIUM_CLMM_DISC: [u8; 8] = [0x08, 0x07, 0x6c, 0x73, 0x0d, 0xcf, 0x1a, 0x10];
pub const PADRE_SELL_ALL_CLMM_DISC: [u8; 8] = [0x86, 0xce, 0xda, 0x78, 0xec, 0xc9, 0xb6, 0x78];
pub const PADRE_RAYDIUM_V4_DISC: [u8; 8] = [0x3d, 0xc4, 0x0d, 0x63, 0x3e, 0x03, 0x81, 0xc7];
/// Padre `Route` = `sha256("global:route")[..8]` — the ONE trade instruction Padre has used since
/// ~2026-09-18: the verified `a0bb`/`9ae7` forms below appear 0 times in 1,254 top-level Padre
/// instructions (`bot/facts/padre_route.md` §0; DECISIONS 45, 47).
pub const PADRE_ROUTE_DISC: [u8; 8] = [0xe5, 0x17, 0xcb, 0x97, 0x7a, 0xe3, 0xad, 0x2a];
/// The leg marker of the pump.fun bonding curve inside a `Route` payload: `venue | op | has_amount`
/// (`padre_route.md` §1 leg table).  Venue `05` is the curve; op `18` buy (209/209 `is_buy = 1`,
/// 228/228 out of sample), op `17` sell (142/142, 137/137); `has_amount = 1` means the leg's own
/// `u64` follows, which is what makes the size readable at all.
pub(super) const PADRE_VENUE_CURVE: u8 = 0x05;
pub(super) const PADRE_OP_BUY: u8 = 0x18;
pub(super) const PADRE_OP_SELL: u8 = 0x17;
/// Padre's platform fee on a `Route`, in basis points: the u16 LE at `len-5` of the two SOL forms
/// (`docs/review_2026-10-03/padre_drift/REPORT.md`).  `0000` on every Route recorded through
/// 2026-09-21 (358/358 and 365/365 in `padre_route.md`; 2,259/2,259 SOL forms on 2026-09-20/21);
/// `0x0064` = 100 on 2,293 of the 2,312 SOL forms of 2026-10-03.  100 is the ONE non-zero rate the
/// size rule of `routers.rs::padre_route` is verified at, so any other rate is a counted discard.
pub(super) const PADRE_FEE_BPS: u16 = 100;
/// The accounts a fee-charging `Route` adds (2026-10-03, 2,293/2,293): the fee-less list with
/// `[fee wallet, WSOL, ta[6] again]` inserted before its final WSOL — 36 → 39 on the buy, 33 → 36
/// on the sell.  Every index the decoder reads (0, 1, 7, 8, 9, 11, 13) is in front of the block.
pub(super) const PADRE_FEE_BLOCK: usize = 3;
/// Padre `V2BuyExactInPumpFun` — `padre_verified.json:58`.
pub const PADRE_BUY_DISC: [u8; 8] = [0xa0, 0xbb, 0xe3, 0x97, 0xd2, 0x05, 0x22, 0x55];
/// Padre `V2SellExactInPumpFun` — `padre_verified.json:70`.
pub const PADRE_SELL_DISC: [u8; 8] = [0x9a, 0xe7, 0x82, 0xee, 0x07, 0x2e, 0x13, 0x73];
/// Padre `V2BuyExactInPumpFunWsol` (USDC-settled) — `padre_verified.json:82`.
pub const PADRE_BUY_WSOL_DISC: [u8; 8] = [0x53, 0xf1, 0xe4, 0x86, 0x23, 0x53, 0x3e, 0x38];
/// Padre `V2SellExactInPumpFunWsol` (sell to USDC) — `padre_verified.json:94`.
pub const PADRE_SELL_WSOL_DISC: [u8; 8] = [0x65, 0x59, 0x06, 0xd1, 0x8e, 0xf3, 0x14, 0x06];
/// Padre `V2SellExactOutPumpFun` — `padre_verified.json:106`.
pub const PADRE_SELL_EXACT_OUT_DISC: [u8; 8] = [0xde, 0xf8, 0xe0, 0xa6, 0x74, 0x67, 0x8e, 0x2f];
/// Padre `SellExactOutPumpSwapV3` — `padre_verified.json:118`.
pub const PADRE_AMM_SELL_EXACT_OUT_DISC: [u8; 8] = [0xe9, 0xd3, 0xfe, 0x25, 0xd0, 0x81, 0x81, 0xc5];
/// mobile `BondingCurveV3` — `pumpfun_mobile_verified.json:41`.
pub const MOBILE_CURVE_DISC: [u8; 8] = [0xcf, 0xa2, 0xf6, 0x12, 0xaa, 0x6d, 0xbf, 0x37];
/// mobile `PumpSwapV3` — `pumpfun_mobile_verified.json:60`.
pub const MOBILE_AMM_DISC: [u8; 8] = [0xaf, 0x05, 0x19, 0x81, 0xa0, 0xd8, 0x38, 0x9d];
/// mobile `SellBondingCurvePercentage` — `:73`.
pub const MOBILE_CURVE_PCT_SELL_DISC: [u8; 8] = [0xf4, 0xf8, 0xe7, 0x2d, 0x8f, 0xd1, 0xdc, 0x8f];
/// mobile `SellPumpSwapPercentage` — `:84`.
pub const MOBILE_AMM_PCT_SELL_DISC: [u8; 8] = [0xf0, 0xf3, 0x77, 0x4c, 0x5c, 0x21, 0xc0, 0x72];
/// mobile `CreateCoinAndBuyBondingCurveV3` — `:93`.
pub const MOBILE_CREATE_BUY_DISC: [u8; 8] = [0x7a, 0xba, 0x70, 0x89, 0x32, 0x51, 0xee, 0x63];
/// mobile exact-quote-out sells — `:104,111`.
pub const MOBILE_CURVE_EXACT_OUT_DISC: [u8; 8] = [0x19, 0x75, 0xbc, 0x19, 0x8d, 0xee, 0xd7, 0xf1];
pub const MOBILE_AMM_EXACT_OUT_DISC: [u8; 8] = [0xfd, 0x9c, 0xb9, 0xe4, 0xf0, 0x69, 0xdc, 0xa9];

/// Axiom hop ids (`axiom_verified.json` `hop_ids`, verified 2026-09-05).
pub const AXIOM_HOP_CURVE_BUY: u8 = 0x21;
pub const AXIOM_HOP_CURVE_SELL: u8 = 0x1a;
pub const AXIOM_HOP_AMM: u8 = 0x1f;
pub const AXIOM_HOP_UNWRAP: u8 = 0x00;
/// Axiom's renumbered hop ids [design, provisional]: on the 2026-09-19 recording
/// (`bot/out/rec10_20260919T084649Z`) every pump-routed Axiom instruction carried `2c` (curve
/// buy, 32 accounts), `2b` (curve sell, 30 accounts) or `2a 00` (AMM, 43 accounts) — the
/// verified ids `21` / `1a` / `1f 00` no longer appear.  Byte layout, account positions
/// (mint 10, curve 11, user 1/14, pump 5/19; AMM mint 12, pool 9, user 1/10) and p1
/// semantics are unchanged: verified against the frames' TradeEvents, 83 buys (p1 − total ∈
/// {0, −1}) and 491 sells (p1 ≥ tokens on 491/491, equal on 484), 0 mismatches
/// (`scratchpad/decode_ax2.py`, BUILD_LOG.md).  The AMM route has 4 samples and is pinned by
/// the canonical-pool check only.  Both id sets are accepted.
pub const AXIOM_HOP_CURVE_BUY_V2: u8 = 0x2c;
pub const AXIOM_HOP_CURVE_SELL_V2: u8 = 0x2b;
pub const AXIOM_HOP_AMM_V2: u8 = 0x2a;
/// Axiom's **non-SOL-quoted** curve hops [measured, DECISIONS 50(b); `bot/facts/axiom_v3.md` §2].
/// Axiom did not change its format; it began routing pump.fun curves whose QUOTE asset is an
/// arbitrary SPL token through these two, whose pump account block is 30 / 31 wide instead of 14.
/// They may sit anywhere in the route slice (`2d 0e 0d 00`, `0d 0e 2e 00`, `2a 2e 00`, …), so
/// they are matched by containment, not by an exact slice.  `TradeEvent.sol_amount == 0` on
/// 487/487 and `ta[p+7]` was never WSOL (0 of 688 across six windows) — they are named and
/// discarded, never traded, and the naming is the point: it moves ~94% of Axiom's `unknown`
/// discards onto a counter the drift alarm can ignore (DECISIONS 50(e)).
pub const AXIOM_HOP_CURVE_SELL_V3: u8 = 0x2d;
pub const AXIOM_HOP_CURVE_BUY_V3: u8 = 0x2e;
/// Distance between the pump program's two occurrences in the account list, per block
/// (`axiom_v3.md` §2 table, 450/450 in set D): 14 on the SOL-quoted block, 30 on a `2d` sell,
/// 31 on a `2e` buy.  It is a cross-check on the geometry, never the thing that names the coin.
pub(super) const AXIOM_GAP_OLD: usize = 14;
pub(super) const AXIOM_GAP_V3_SELL: usize = 30;
pub(super) const AXIOM_GAP_V3_BUY: usize = 31;

// ------------------------------------------------------------------ terminals

/// The terminal a trigger came through (SPEC §2).
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Terminal {
    Direct,
    Axiom,
    Padre,
    PumpMobile,
    GmgnPump,
    /// Jupiter, GMGNreQc, DFlow, bloom, OKX, Photon, BBRouter, Mayhem, unlabelled — one
    /// variant, counted per program id
    Router(#[serde(with = "crate::types::pk58")] Pubkey),
    /// the program index itself was unresolved [design]
    Unresolved,
}

impl Terminal {
    /// The counter label: `direct`, `axiom`, …, `router:<label or id>`.
    pub fn label(&self) -> String {
        match self {
            Terminal::Direct => "direct".into(),
            Terminal::Axiom => "axiom".into(),
            Terminal::Padre => "padre".into(),
            Terminal::PumpMobile => "pump-mobile".into(),
            Terminal::GmgnPump => "gmgn".into(),
            Terminal::Router(p) => match KNOWN_ROUTERS.iter().find(|(k, _)| k == p) {
                Some((_, name)) => format!("router:{name}"),
                None => format!("router:{p}"),
            },
            Terminal::Unresolved => "unresolved".into(),
        }
    }
}

/// Program id → terminal (route by program id first, trap 1).
pub fn terminal_of(program: &Pubkey) -> Terminal {
    if *program == PUMP || *program == PAMM {
        Terminal::Direct
    } else if *program == AXIOM {
        Terminal::Axiom
    } else if *program == PADRE {
        Terminal::Padre
    } else if *program == PUMP_MOBILE {
        Terminal::PumpMobile
    } else if *program == GMGN_PUMP {
        Terminal::GmgnPump
    } else {
        Terminal::Router(*program)
    }
}

pub fn is_known_router(program: &Pubkey) -> bool {
    KNOWN_ROUTERS.iter().any(|(k, _)| k == program)
}

// ------------------------------------------------------------------ decodes

/// A decoded trade (before validity and dedup).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeDecode {
    pub terminal: Terminal,
    pub ix_index: u8,
    pub side: Side,
    pub venue: Venue,
    pub size: u64,
    pub size_exact: bool,
    pub tokens_out: Option<u64>,
    pub mint: Pubkey,
    pub curve_or_pool: Pubkey,
    pub user: Pubkey,
    pub lead_token_account: Option<Pubkey>,
    pub dedup: Option<(Pubkey, u16)>,
}

impl TradeDecode {
    pub fn into_trigger(self, view: &TxView, ctx: &FrameCtx) -> Trigger {
        Trigger {
            key: TriggerKey { lane: Lane::W, mint: self.mint, slot: ctx.slot, lead: self.user, lead_txi: ctx.txi },
            sig: view.signature,
            first_seen: ctx.first_seen,
            recv_unix_ns: ctx.recv_unix_ns,
            recv_mono_ns: ctx.recv_mono_ns,
            preconf_status: ctx.preconf_status,
            envelope: view.envelope,
            terminal: self.terminal,
            side: self.side,
            venue: self.venue,
            ix_index: self.ix_index,
            size_lamports: self.size,
            size_exact: self.size_exact,
            tokens_out: self.tokens_out,
            curve_or_pool: self.curve_or_pool,
            token_program: None,
            lead_token_account: self.lead_token_account,
            dedup: self.dedup,
            creator_launch: None,
        }
    }
}

/// A decoded launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchDecode {
    pub terminal: Terminal,
    pub ix_index: u8,
    pub mint: Pubkey,
    pub curve: Pubkey,
    /// the listed creator that matched (user first, `creator` arg second, `terminals.md:136-138`)
    pub lead: Pubkey,
    /// the instruction's own `user` account — the signer that launched.  It is the `lead` when
    /// the signer itself is listed, and a DIFFERENT key when the launch was keyed on the
    /// `creator` ARGUMENT; the dev buy in the same transaction is signed by THIS key, so the
    /// `dev_buy_lamports` lookup must accept it (SPEC §4.2 step 3) [design]
    pub launcher: Pubkey,
    pub args: LaunchArgs,
    pub dev_buy_lamports: u64,
    /// the dev buy's exact TOKEN amount when its SOL figure is only the `max_sol_cost` bound
    /// (2026-09-22); the projection uses it instead of the bound
    pub dev_buy_tokens: Option<u64>,
}

impl LaunchDecode {
    pub fn into_trigger(mut self, view: &TxView, ctx: &FrameCtx, dev_buy: u64) -> Trigger {
        self.args.dev_buy_lamports = dev_buy;
        self.args.dev_buy_tokens = self.dev_buy_tokens;
        Trigger {
            key: TriggerKey { lane: Lane::C, mint: self.mint, slot: ctx.slot, lead: self.lead, lead_txi: ctx.txi },
            sig: view.signature,
            first_seen: ctx.first_seen,
            recv_unix_ns: ctx.recv_unix_ns,
            recv_mono_ns: ctx.recv_mono_ns,
            preconf_status: ctx.preconf_status,
            envelope: view.envelope,
            terminal: self.terminal,
            side: Side::Buy,
            venue: Venue::Curve,
            ix_index: self.ix_index,
            size_lamports: dev_buy,
            size_exact: true,
            tokens_out: None,
            curve_or_pool: self.curve,
            token_program: Some(self.args.token_program),
            lead_token_account: None,
            dedup: None,
            creator_launch: Some(self.args),
        }
    }
}

/// What tier 2 says about one pump-touching instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tier2 {
    Trade(TradeDecode),
    Launch(LaunchDecode),
    /// a pump instruction that is not a trade (set_creator, collect_creator_fee, extend_account, …)
    NonTrade,
    Discard(DiscardReason),
}

pub(super) fn u64_at(d: &[u8], off: usize) -> Option<u64> {
    d.get(off..off + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap_or([0; 8])))
}

pub(super) fn u16_at(d: &[u8], off: usize) -> Option<u16> {
    d.get(off..off + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}

pub(super) fn disc(d: &[u8]) -> Option<[u8; 8]> {
    d.get(..8).and_then(|s| s.try_into().ok())
}

/// `ta[i]`: `Unknown` when the list is too short (a layout the table does not describe),
/// `AltUnresolved` when the index is ALT-loaded and absent from the raw frame (§4.1) — only the
/// accounts a rule READS decide, so a create whose mayhem accounts sit in a table still decodes.
pub(super) fn ta(view: &TxView, ix: &CompiledIx, i: usize) -> Result<Pubkey, DiscardReason> {
    let idx = *ix.accounts.get(i).ok_or(DiscardReason::Unknown)?;
    view.key(idx).copied().ok_or(DiscardReason::AltUnresolved)
}

/// Is `key` anywhere in this instruction's RESOLVED account list, and did every index resolve?
///
/// The index-free coin check for a proxy that DERIVES its curve rather than reading it: the
/// bonding-curve PDA must still be an account of the launch instruction (a `create` CPI cannot
/// run without it), so a mint read at a moved index yields a PDA that is simply absent — which
/// fails safe, exactly as DECISIONS 50(d) requires and unlike any fixed index.  The second
/// value separates "absent" from "we could not see the whole list" (an ALT miss), so an
/// unresolved frame is never reported as a layout change.
pub(super) fn ix_contains(view: &TxView, ix: &CompiledIx, key: &Pubkey) -> (bool, bool) {
    let mut all_resolved = true;
    let mut found = false;
    for &i in &ix.accounts {
        match view.key(i) {
            Some(k) => found |= k == key,
            None => all_resolved = false,
        }
    }
    (found, all_resolved)
}

/// Where `program` sits in the instruction's RESOLVED account list: the lowest index, the second
/// one, and how many times it occurs.
///
/// **Anchor on the lowest index, never on a fixed one** — DECISIONS 50(c) measured `ta[5] == PUMP`
/// FALSE on Axiom's new block (the lowest pump index is 15/27/34/35/37/39 there), and a fixed
/// index yields a *real but wrong* pubkey that nothing loud rejects: `axiom_v3.md` §11.2 measured
/// a stale old-block decoder reading pump's own `Global` PDA as the "mint" on 72 of 72 new-block
/// instructions.  Only the bonding-curve PDA derivation fails safe, so every caller of this
/// derives it.  An ALT-unresolved index simply does not match (Axiom has never used a table:
/// 0 of ~3,970 transactions; `axiom_v3.md` §1, §11.2).
pub(super) fn program_at(view: &TxView, ix: &CompiledIx, program: &Pubkey) -> (Option<usize>, Option<usize>, usize) {
    let (mut first, mut second, mut n) = (None, None, 0usize);
    for (i, a) in ix.accounts.iter().enumerate() {
        if view.key(*a) == Some(program) {
            n += 1;
            if first.is_none() {
                first = Some(i);
            } else if second.is_none() {
                second = Some(i);
            }
        }
    }
    (first, second, n)
}

/// The Padre `ValidateNonce` u16 of the transaction, if any (`padre_verified.json:37-42`).
pub fn padre_nonce(view: &TxView) -> Option<u16> {
    view.ixs.iter().find_map(|ix| {
        if view.program_of(ix) != Some(&PADRE) || disc(&ix.data) != Some(PADRE_VALIDATE_NONCE_DISC) || ix.data.len() < 10 {
            return None;
        }
        u16_at(&ix.data, 8)
    })
}

/// Tier 2 on one instruction.  `listed` = the listed signers; a decoded user must be one of
/// them (`UserNotListed` otherwise).
pub fn decode(view: &TxView, ix_index: u8, ix: &CompiledIx, program: &Pubkey, listed: &[Pubkey], list: &ListSnapshot, dedup: Option<(Pubkey, u16)>) -> Tier2 {
    let t = terminal_of(program);
    match t {
        Terminal::Direct if *program == PUMP => pump_direct(view, ix_index, ix, listed, list),
        Terminal::Direct => pamm_direct(view, ix_index, ix, listed, dedup),
        Terminal::Axiom => super::routers::axiom(view, ix_index, ix, listed),
        Terminal::Padre => super::routers::padre(view, ix_index, ix, listed, dedup),
        Terminal::PumpMobile => mobile(view, ix_index, ix, listed, list),
        Terminal::GmgnPump => gmgn(view, ix_index, ix, listed),
        Terminal::Router(_) | Terminal::Unresolved => Tier2::Discard(DiscardReason::Router),
    }
}

pub(super) fn check_user(user: Result<Pubkey, DiscardReason>, listed: &[Pubkey]) -> Result<Pubkey, DiscardReason> {
    let u = user?;
    if listed.contains(&u) {
        Ok(u)
    } else {
        Err(DiscardReason::UserNotListed)
    }
}

pub(super) fn nonzero(size: Option<u64>) -> Result<u64, DiscardReason> {
    match size {
        Some(0) | None => Err(DiscardReason::SizeZero),
        Some(s) => Ok(s),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn trade(terminal: Terminal, ix_index: u8, side: Side, venue: Venue, size: u64, size_exact: bool, tokens_out: Option<u64>, mint: Pubkey, curve_or_pool: Pubkey, user: Pubkey, lta: Option<Pubkey>, dedup: Option<(Pubkey, u16)>) -> Tier2 {
    Tier2::Trade(TradeDecode { terminal, ix_index, side, venue, size, size_exact, tokens_out, mint, curve_or_pool, user, lead_token_account: lta, dedup })
}

macro_rules! need {
    ($e:expr) => {
        match $e {
            Some(v) => v,
            None => return Tier2::Discard(DiscardReason::Unknown),
        }
    };
}

macro_rules! try_d {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(why) => return Tier2::Discard(why),
        }
    };
}

// both macros are used by the sibling `routers` module too (the Axiom / Padre split)
pub(super) use {need, try_d};

// ------------------------------------------------------------------ PUMP direct (§4.3 rows 1–6; `terminals.md` §4.1)

fn pump_direct(view: &TxView, i: u8, ix: &CompiledIx, listed: &[Pubkey], list: &ListSnapshot) -> Tier2 {
    let d = &ix.data;
    let Some(disc) = disc(d) else { return Tier2::NonTrade };
    match disc {
        BUY_EXACT_SOL_IN_DISC | PUMP_BUY_DISC | SELL_DISC => {
            // `data.len() ≥ 24`, read the first 24 (`terminals.md:93-96`); mint 2 / curve 3 / user 6 / ata 5
            if d.len() < 24 {
                return Tier2::Discard(DiscardReason::Unknown);
            }
            let mint = try_d!(ta(view, ix, 2));
            let curve = try_d!(ta(view, ix, 3));
            let user = try_d!(check_user(ta(view, ix, 6), listed));
            let lta = ta(view, ix, 5).ok();
            if disc == BUY_EXACT_SOL_IN_DISC {
                let size = try_d!(nonzero(u64_at(d, 8)));
                trade(Terminal::Direct, i, Side::Buy, Venue::Curve, size, true, None, mint, curve, user, lta, None)
            } else if disc == PUMP_BUY_DISC {
                // `buy(amount = tokens out @8, max_sol_cost @16)`: the SOL is an upper bound
                let bound = try_d!(nonzero(u64_at(d, 16)));
                let tokens = try_d!(nonzero(u64_at(d, 8)));
                trade(Terminal::Direct, i, Side::Buy, Venue::Curve, bound, false, Some(tokens), mint, curve, user, lta, None)
            } else {
                let size = try_d!(nonzero(u64_at(d, 8)));
                trade(Terminal::Direct, i, Side::Sell, Venue::Curve, size, true, None, mint, curve, user, lta, None)
            }
        }
        BUY_EXACT_QUOTE_IN_V2_DISC | SELL_V2_DISC => {
            // v2 forms: base mint 1, quote mint 2 (must be WSOL, trap 12), curve 10, user 13, ata 14
            if d.len() < 24 {
                return Tier2::Discard(DiscardReason::Unknown);
            }
            if try_d!(ta(view, ix, 2)) != WSOL {
                return Tier2::Discard(DiscardReason::NonWsolQuote);
            }
            let mint = try_d!(ta(view, ix, 1));
            let curve = try_d!(ta(view, ix, 10));
            let user = try_d!(check_user(ta(view, ix, 13), listed));
            let size = try_d!(nonzero(u64_at(d, 8)));
            let side = if disc == BUY_EXACT_QUOTE_IN_V2_DISC { Side::Buy } else { Side::Sell };
            trade(Terminal::Direct, i, side, Venue::Curve, size, true, None, mint, curve, user, ta(view, ix, 14).ok(), None)
        }
        BUY_V2_DISC => Tier2::Discard(DiscardReason::UsdcQuote),
        CREATE_DISC | CREATE_V2_DISC => pump_create(view, i, ix, list, disc == CREATE_V2_DISC),
        _ => Tier2::NonTrade,
    }
}

/// The `creator` argument of a `create` / `create_v2` (after the three Borsh strings) and the
/// offset just past it.
fn create_args(d: &[u8]) -> Option<(Pubkey, usize)> {
    let mut o = 8usize;
    for _ in 0..3 {
        let n = d.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)?;
        o = o.checked_add(4)?.checked_add(n)?;
    }
    let creator = Pubkey::new_from_array(d.get(o..o + 32).and_then(|s| s.try_into().ok())?);
    Some((creator, o + 32))
}

/// The arguments a `create` / `create_v2` carries after `creator`, walked in IDL order.
///
/// `create_v2(name, symbol, uri, creator, is_mayhem_mode: bool, is_cashback_enabled: OptionBool,
/// creator_fee_bps: OptionU64, is_holder_reward: OptionBool)` — `program/SPEC.md:1033`,
/// `program/facts/pump_idl_sdk_2.0.0.json`, evidence in `program/facts/spec_evidence.md:288-293`:
/// `OptionBool` is a struct of ONE bool (**one wire byte, no Option tag**), `OptionU64` a struct of
/// one u64 (8 bytes LE), and "the trailing ones are EOF-tolerant" — a byte that is not there reads
/// as the type's DEFAULT, i.e. false / 0.
///
/// So bytes that ran out map to `Some(false)`, **never `None`** (DECISIONS 52;
/// `bot/facts/holder_rewards.md` §4(2) item 1).  `None` here means "we could not read it", and
/// `decide.rs` §5 fails closed on it — which is why hard-coding `None` refused EVERY lane-C launch
/// off a pre-confirmation frame, holder-reward or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CreateTail {
    is_mayhem: bool,
    is_cashback_enabled: Option<bool>,
    /// read and stepped over so `is_holder_reward` lands on the right byte; SOL-quoted coins
    /// store 0 and the pump-fees schedule decides the rate (`spec_evidence.md:291`), so the
    /// engine never uses this value — the cached `FeeConfig` tier does (`runtime/mod.rs`).
    #[allow(dead_code)]
    creator_fee_bps: u64,
    is_holder_reward: Option<bool>,
}

/// One EOF-tolerant `OptionBool`: absent = the default `false`; a byte that is neither 0 nor 1 is
/// not a Borsh bool at all, so the layout moved → `None` (fail-closed, and the §9.2 mismatch
/// counter names it).  Same rule as the `CreateEvent` tail reader (`wire/events.rs:302-308`).
fn option_bool(d: &[u8], at: usize) -> Option<bool> {
    match d.get(at) {
        None => Some(false),
        Some(0) => Some(false),
        Some(1) => Some(true),
        Some(_) => None,
    }
}

fn create_tail(d: &[u8], o: usize, v2: bool) -> Option<CreateTail> {
    if !v2 {
        // legacy `create(name, symbol, uri, creator)` has no trailing arguments at all
        // (`spec_evidence.md:280-282`; `program/SPEC.md:598-601` tables every flag as `false`):
        // the coin cannot be mayhem, cashback or holder-reward, so these are measured falses.
        return Some(CreateTail { is_mayhem: false, is_cashback_enabled: Some(false), creator_fee_bps: 0, is_holder_reward: Some(false) });
    }
    // `is_mayhem_mode` is a plain `bool`, NOT one of the EOF-tolerant three: a `create_v2` that
    // ends before it is malformed, and the caller discards the frame.
    let is_mayhem = *d.get(o)? != 0;
    let creator_fee_bps = d.get(o + 2..o + 10).and_then(|s| s.try_into().ok()).map(u64::from_le_bytes).unwrap_or(0);
    Some(CreateTail {
        is_mayhem,
        is_cashback_enabled: option_bool(d, o + 1),
        creator_fee_bps,
        is_holder_reward: option_bool(d, o + 10),
    })
}

/// A listed creator named by the `creator` argument of a top-level pump create in this
/// transaction (tier 1 falls back to it when no signer is listed).
pub fn listed_creator_arg(view: &TxView, list: &ListSnapshot) -> Option<Pubkey> {
    view.ixs.iter().find_map(|ix| {
        if view.program_of(ix) != Some(&PUMP) {
            return None;
        }
        let dsc = disc(&ix.data)?;
        if dsc != CREATE_DISC && dsc != CREATE_V2_DISC {
            return None;
        }
        let (creator, _) = create_args(&ix.data)?;
        list.has_role(&creator, Role2::Creator).then_some(creator)
    })
}

/// A launch (§4.2 step 3): `create_v2` user `ta[5]`, `create` user `ta[7]`; the `creator` arg
/// follows the three Borsh strings; `create_v2` adds `is_mayhem_mode` and the three EOF-tolerant
/// trailing arguments `create_tail` walks (`is_cashback_enabled`, `creator_fee_bps`,
/// `is_holder_reward`).
fn pump_create(view: &TxView, i: u8, ix: &CompiledIx, list: &ListSnapshot, v2: bool) -> Tier2 {
    let d = &ix.data;
    let user_idx = if v2 { 5 } else { 7 };
    let user = try_d!(ta(view, ix, user_idx));
    let mint = try_d!(ta(view, ix, 0));
    let curve = try_d!(ta(view, ix, 2));
    // DECISIONS 50(d): **verify the coin by `PDA(["bonding-curve", mint])`, never by a fixed
    // index** — a fixed index that has moved yields a *real but wrong* pubkey that nothing loud
    // rejects (`tier2.rs` `program_at`, `axiom_v3.md` §11.2: a stale decoder read pump's `Global`
    // PDA as the "mint" on 72 of 72 instructions), and only this derivation fails safe.
    // `detect()` applies it to every TRADE (`detector/mod.rs`, `Venue::Curve`) but returns on the
    // LAUNCH branch before that block, so lane C was the one path with no coin binding at all.
    // Both accounts are already read, so the check is free; decision 45 measured terminal layouts
    // going stale inside two weeks, which is the case it guards.
    if crate::wire::bonding_curve(&mint) != curve {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    }
    let (creator, o) = need!(create_args(d));
    let tail = need!(create_tail(d, o, v2));
    // the launcher is matched as `user` first, `creator` second (`terminals.md:136-138`), and
    // both must be listed **as a creator** — SPEC §4.2 step 3 ("is a listed creator"); a listed
    // WALLET that launches a coin is not a lane-C trigger (its dev buy is an ordinary lane-W
    // trade, skipped as `SelfBuy` by §5 item 4)
    let lead = if list.has_role(&user, Role2::Creator) {
        user
    } else if list.has_role(&creator, Role2::Creator) {
        creator
    } else {
        return Tier2::Discard(DiscardReason::UserNotListed);
    };
    let idl_accounts = if v2 { 16 } else { 14 };
    Tier2::Launch(LaunchDecode {
        terminal: Terminal::Direct,
        ix_index: i,
        mint,
        curve,
        lead,
        launcher: user,
        args: LaunchArgs {
            creator,
            token_program: if v2 { TOKEN22 } else { TOKEN },
            is_mayhem: tail.is_mayhem,
            is_holder_reward: tail.is_holder_reward,
            is_cashback_enabled: tail.is_cashback_enabled,
            non_sol_quote: ix.accounts.len() > idl_accounts,
            dev_buy_lamports: 0,
            dev_buy_tokens: None,
        },
        dev_buy_lamports: 0,
        dev_buy_tokens: None,
    })
}

// ------------------------------------------------------------------ PAMM direct (§4.3 rows 7–9; `terminals.md` §4.2)

fn pamm_direct(view: &TxView, i: u8, ix: &CompiledIx, listed: &[Pubkey], dedup: Option<(Pubkey, u16)>) -> Tier2 {
    let d = &ix.data;
    let Some(disc) = disc(d) else { return Tier2::NonTrade };
    if !matches!(disc, AMM_BUY_EXACT_QUOTE_IN_DISC | SELL_DISC | PUMP_BUY_DISC) {
        return Tier2::NonTrade;
    }
    if d.len() < 24 {
        return Tier2::Discard(DiscardReason::Unknown);
    }
    // pool 0, user 1, base mint 3, quote mint 4; inverted pools (base = WSOL) are DISCARD (trap 8)
    let base = try_d!(ta(view, ix, 3));
    let quote = try_d!(ta(view, ix, 4));
    if base == WSOL || quote != WSOL {
        return Tier2::Discard(DiscardReason::Inverted);
    }
    let pool = try_d!(ta(view, ix, 0));
    let user = try_d!(check_user(ta(view, ix, 1), listed));
    // the Padre marker makes a top-level PAMM trade Padre's (`padre_verified.json:133-134`)
    let terminal = if dedup.is_some() { Terminal::Padre } else { Terminal::Direct };
    let lta = ta(view, ix, 5).ok();
    match disc {
        AMM_BUY_EXACT_QUOTE_IN_DISC => {
            let size = try_d!(nonzero(u64_at(d, 8)));
            trade(terminal, i, Side::Buy, Venue::Amm, size, true, None, base, pool, user, lta, dedup)
        }
        SELL_DISC => {
            let size = try_d!(nonzero(u64_at(d, 8)));
            trade(terminal, i, Side::Sell, Venue::Amm, size, true, None, base, pool, user, lta, dedup)
        }
        _ => {
            let bound = try_d!(nonzero(u64_at(d, 16)));
            let tokens = try_d!(nonzero(u64_at(d, 8)));
            trade(terminal, i, Side::Buy, Venue::Amm, bound, false, Some(tokens), base, pool, user, lta, dedup)
        }
    }
}

// ------------------------------------------------------------------ pump mobile (§4.3; `terminals.md` §4.5; `pumpfun_mobile_verified.json`)

fn mobile(view: &TxView, i: u8, ix: &CompiledIx, listed: &[Pubkey], list: &ListSnapshot) -> Tier2 {
    let d = &ix.data;
    let Some(disc) = disc(d) else { return Tier2::NonTrade };
    match disc {
        MOBILE_CURVE_DISC | MOBILE_AMM_DISC => {
            if d.len() != 26 {
                return Tier2::Discard(DiscardReason::Unknown);
            }
            let curve_form = disc == MOBILE_CURVE_DISC;
            // `data[24]` is the side, `data[25]` the settle asset (trap 5)
            let is_buy = d[24] == 1;
            let settle_usdc = d[25] == 1;
            let (mint_i, quote_i, venue_i, user_i, lta_i) = if curve_form { (1, 2, 10, 13, 14) } else { (3, 4, 0, 1, 5) };
            if try_d!(ta(view, ix, quote_i)) != WSOL {
                return Tier2::Discard(DiscardReason::NonWsolQuote);
            }
            if is_buy && settle_usdc {
                // a1 is micro-USDC: no SOL size in the bytes
                return Tier2::Discard(DiscardReason::UsdcSettled);
            }
            let mint = try_d!(ta(view, ix, mint_i));
            let venue_acct = try_d!(ta(view, ix, venue_i));
            let user = try_d!(check_user(ta(view, ix, user_i), listed));
            let size = try_d!(nonzero(u64_at(d, 8)));
            let venue = if curve_form { Venue::Curve } else { Venue::Amm };
            let lta = if is_buy { ta(view, ix, lta_i).ok() } else { None };
            trade(Terminal::PumpMobile, i, if is_buy { Side::Buy } else { Side::Sell }, venue, size, true, None, mint, venue_acct, user, lta, None)
        }
        MOBILE_CURVE_PCT_SELL_DISC | MOBILE_AMM_PCT_SELL_DISC => Tier2::Discard(DiscardReason::PercentageSell),
        MOBILE_CURVE_EXACT_OUT_DISC | MOBILE_AMM_EXACT_OUT_DISC => Tier2::Discard(DiscardReason::ExactOut),
        MOBILE_CREATE_BUY_DISC => mobile_create(view, i, ix, list),
        // limit orders, setup instructions
        _ => Tier2::Discard(DiscardReason::Unknown),
    }
}

/// `CreateCoinAndBuyBondingCurveV3`: 3 strings, creator, `is_mayhem`, `a1`, `a2`, `00`,
/// `settle`, `cashback` (`pumpfun_mobile_verified.json:95`); new mint `ta[1]`, user `ta[13]`.
fn mobile_create(view: &TxView, i: u8, ix: &CompiledIx, list: &ListSnapshot) -> Tier2 {
    let d = &ix.data;
    let user = try_d!(ta(view, ix, 13));
    let mint = try_d!(ta(view, ix, 1));
    // DECISIONS 50(d), the index-free half: the proxy passes no curve account we can name by
    // index (its own list is the 27 CPI accounts in pump's order, `pumpfun_mobile_verified.json`
    // `CreateCoinAndBuyBondingCurveV3/accounts/note`, which does NOT table the curve), and the
    // curve below is DERIVED from `ta[1]` — so a reordered proxy would hand us a well-formed BUY
    // on some other live coin.  The derivation is checked instead by requiring the PDA to be an
    // account of this very instruction, which a `create` CPI cannot omit.  An ALT-short frame is
    // reported as what it is, never as drift.
    let curve = crate::wire::bonding_curve(&mint);
    match ix_contains(view, ix, &curve) {
        (true, _) => {}
        (false, true) => return Tier2::Discard(DiscardReason::LayoutDrift),
        (false, false) => return Tier2::Discard(DiscardReason::AltUnresolved),
    }
    let (creator, o) = need!(create_args(d));
    let is_mayhem = *need!(d.get(o)) != 0;
    let a1 = need!(u64_at(d, o + 1));
    let settle = *need!(d.get(o + 18));
    let cashback = d.get(o + 19).map(|b| *b != 0);
    // The proxy's OWN argument list ends at `is_cashback_enabled` (o+19) on the verified layout —
    // it has no `is_holder_reward`, so a mobile launch is `Some(false)`, exactly as an exhausted
    // EOF-tolerant argument reads (`bot/facts/holder_rewards.md` §4(2) item 1).  That layout was
    // verified on 2026-09-05 on 3 samples (`pumpfun_mobile_verified.json:95`) and decision 45
    // measured terminal layouts going stale in two weeks: if the list has GROWN past o+19 the
    // reading is no longer ours to make, so the flag is `None` and §5 refuses the launch.
    let is_holder_reward = if d.len() > o + 20 { None } else { Some(false) };
    // a listed CREATOR in either position (SPEC §4.2 step 3), as `pump_create`
    let lead = if list.has_role(&user, Role2::Creator) {
        user
    } else if list.has_role(&creator, Role2::Creator) {
        creator
    } else {
        return Tier2::Discard(DiscardReason::UserNotListed);
    };
    Tier2::Launch(LaunchDecode {
        terminal: Terminal::PumpMobile,
        ix_index: i,
        mint,
        curve,
        lead,
        launcher: user,
        args: LaunchArgs {
            creator,
            token_program: TOKEN22,
            is_mayhem,
            is_holder_reward,
            is_cashback_enabled: cashback,
            non_sol_quote: ta(view, ix, 2).map(|q| q != WSOL).unwrap_or(false),
            dev_buy_lamports: 0,
            dev_buy_tokens: None,
        },
        // the initial buy is priced in the settle asset: lamports only when settle == 0
        dev_buy_lamports: if settle == 0 { a1 } else { 0 },
        dev_buy_tokens: None,
    })
}

// ------------------------------------------------------------------ GMGN pump proxy (§4.3; `terminals.md` §4.6; `gmgn_verified.json`)

fn gmgn(view: &TxView, i: u8, ix: &CompiledIx, listed: &[Pubkey]) -> Tier2 {
    let d = &ix.data;
    let Some(disc) = disc(d) else { return Tier2::Discard(DiscardReason::Unknown) };
    if !matches!(disc, PUMP_BUY_DISC | SELL_DISC) {
        return Tier2::Discard(DiscardReason::Unknown);
    }
    // 24 bytes, 18 accounts (526/526, 196/196) else the layout moved
    if d.len() != 24 || ix.accounts.len() != 18 {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    }
    let mint = try_d!(ta(view, ix, 2));
    let curve = try_d!(ta(view, ix, 3));
    let user = try_d!(check_user(ta(view, ix, 6), listed));
    let size = try_d!(nonzero(u64_at(d, 8)));
    let lta = ta(view, ix, 5).ok();
    if disc == PUMP_BUY_DISC {
        // trap 1: SOL in, fee-inclusive, exact — NOT pump's (tokens, max_sol_cost)
        trade(Terminal::GmgnPump, i, Side::Buy, Venue::Curve, size, true, None, mint, curve, user, lta, None)
    } else {
        trade(Terminal::GmgnPump, i, Side::Sell, Venue::Curve, size, true, None, mint, curve, user, lta, None)
    }
}
