//! The two ROUTER decodes — Axiom `FLASHX8…` and Padre `term9YPb…` (bot/SPEC.md §4.3;
//! `bot/facts/axiom_v3.md`, `bot/facts/padre_route.md`; DECISIONS 45, 47, 50).
//!
//! Split out of `tier2.rs` to keep both files inside the project's ~900-line rule; the program
//! ids, discriminators and shared helpers stay in `tier2` and are used from here.  Every offset
//! and constant below carries its source (decision number + file section) at its use site.

use solana_pubkey::Pubkey;

use super::tier2::{
    check_user, nonzero, program_at, ta, trade, u16_at, u64_at, Terminal, Tier2, AXIOM_HOP_AMM, AXIOM_HOP_AMM_V2, AXIOM_HOP_CURVE_BUY,
    AXIOM_HOP_CURVE_BUY_V2, AXIOM_HOP_CURVE_BUY_V3, AXIOM_HOP_CURVE_SELL, AXIOM_HOP_CURVE_SELL_V2, AXIOM_HOP_CURVE_SELL_V3, AXIOM_HOP_UNWRAP,
};
use super::tier2::{
    disc, need, try_d, AXIOM_GAP_OLD, AXIOM_GAP_V3_BUY, AXIOM_GAP_V3_SELL, PADRE_AMM_SELL_EXACT_OUT_DISC, PADRE_BUY_DISC, PADRE_BUY_WSOL_DISC,
    PADRE_FEE_BLOCK, PADRE_FEE_BPS, PADRE_INITIALIZE_DISC, PADRE_RAYDIUM_CLMM_DISC, PADRE_RAYDIUM_V4_DISC, PADRE_ROUTE_CLOSE_DISC, PADRE_ROUTE_DISC,
    PADRE_ROUTE_OPEN_DISC, PADRE_SELL_ALL_CLMM_DISC, PADRE_SELL_DISC, PADRE_SELL_EXACT_OUT_DISC, PADRE_SELL_WSOL_DISC, PADRE_VALIDATE_NONCE_DISC,
    PADRE_OP_BUY, PADRE_OP_SELL, PADRE_VENUE_CURVE,
};
use super::DiscardReason;
use crate::envelope::{CompiledIx, TxView};
use crate::types::{Side, Venue};
use crate::wire::{PAMM, PUMP, WSOL};

// ------------------------------------------------------------------ Axiom (§4.3; `terminals.md` §4.3; `axiom_verified.json`)

pub(super) fn axiom(view: &TxView, i: u8, ix: &CompiledIx, listed: &[Pubkey]) -> Tier2 {
    let d = &ix.data;
    // `data[0] == 0x00` is the swap; every other opcode is a SIBLING of the swap in the same
    // transaction (`axiom_v3.md` §2: "the 0x01 10-byte WSOL-wrap sibling and the new 1-byte 0x05 /
    // 9-byte 0x06 siblings are not trades"), carrying no route slice and no pump account block.
    // Census of 1,700 non-`0x00` Axiom instructions in two windows [measured, RPC 2026-09-19]:
    // `01`/10 ×159, `05`/1 ×107, `03`/2 ×59, `06`/9 ×10, nothing else.
    //
    // They must be `Ignore(NonTrade)`, not `Discard(Unknown)`: `detect()` lets the FIRST discard
    // of a transaction name the whole transaction, so while a sibling discarded, the swap's own
    // verdict — including the `non_sol_quote` naming DECISIONS 50(e) wants the alarm to watch —
    // never surfaced.  Measured: 213 of 213 Axiom discards in the 1-hour shadow window were
    // attributed to a sibling, and 0 to the swap.  An unlisted opcode or an unexpected length
    // stays `Unknown`, so real drift still shows.
    if d.first() != Some(&0x00) {
        let sibling = matches!((d.first(), d.len()), (Some(&0x01), 10) | (Some(&0x03), 2) | (Some(&0x05), 1) | (Some(&0x06), 9));
        return if sibling { Tier2::NonTrade } else { Tier2::Discard(DiscardReason::Unknown) };
    }
    if d.len() < 22 {
        return Tier2::Discard(DiscardReason::Unknown);
    }
    let p1 = need!(u64_at(d, 1));
    let is_sell = d[17] == 1;
    let n = d[18] as usize;
    let route = need!(d.get(19..19 + n));
    if d.len() != 21 + n {
        // pump routes are exactly 21 + n bytes (538/538); longer = a non-pump hop payload.
        // KNOWN RESIDUAL [measured, `axiom_v3.md` §10.5(2), §11.3(2)]: 2 of ~1,000 real curve
        // trades carry an extra hop payload (`2d 0a 08 00` at len 35, `0a 0a 00` at len 36) and
        // are lost here.  That is recall, never a wrong size — decision 41's order of preference.
        // Closing it means gating on geometry + PDA instead of on ids and lengths, which widens
        // what is decoded and is deliberately NOT done in this change.
        return Tier2::Discard(DiscardReason::Unknown);
    }
    // the non-SOL-quoted block is matched by CONTAINMENT: its hop can sit anywhere in the route
    // (`2d 0e 0d 00`, `0d 0e 2e 00`, `2a 2e 00`, `2d 2a 00`, …) — DECISIONS 50(b)
    if route.iter().any(|h| *h == AXIOM_HOP_CURVE_SELL_V3 || *h == AXIOM_HOP_CURVE_BUY_V3) {
        return axiom_curve_v3(view, i, ix, listed, route, is_sell, p1);
    }
    match route {
        // `21`/`1a` are the 2026-09-05 ids and `2c`/`2b` the renumbered ones; BOTH run in
        // parallel — `21` is 1 of 380 old-block trades and `1a` 3 of 550, both measured after the
        // renumber (`axiom_v3.md` §10.5(1), §11.3(1)), so neither may be dropped by omission.
        [AXIOM_HOP_CURVE_BUY] | [AXIOM_HOP_CURVE_SELL] | [AXIOM_HOP_CURVE_BUY_V2] | [AXIOM_HOP_CURVE_SELL_V2] => {
            let sell_route = route[0] == AXIOM_HOP_CURVE_SELL || route[0] == AXIOM_HOP_CURVE_SELL_V2;
            if sell_route != is_sell {
                return Tier2::Discard(DiscardReason::LayoutDrift);
            }
            // the SOL-quoted block: pump twice, 14 apart; mint `p+5`, curve `p+6`, user `p+9`,
            // the lead's token account `p+8` (= 10 / 11 / 14 / 13 at the observed p = 5,
            // `axiom_verified.json:82`).  "SOL-quoted iff gap 14" held 780/780 (`axiom_v3.md`
            // §11.2), and these four routes are single-hop, so the pump leg IS `route[0]` and p1
            // denominates it (§5).
            let (first, second, n_pump) = program_at(view, ix, &PUMP);
            let (Some(p), Some(q)) = (first, second) else {
                return Tier2::Discard(DiscardReason::LayoutDrift);
            };
            if n_pump != 2 || q != p + AXIOM_GAP_OLD {
                return Tier2::Discard(DiscardReason::LayoutDrift);
            }
            let mint = try_d!(ta(view, ix, p + 5));
            let curve = try_d!(ta(view, ix, p + 6));
            if crate::wire::bonding_curve(&mint) != curve {
                return Tier2::Discard(DiscardReason::LayoutDrift);
            }
            let user = try_d!(check_user(ta(view, ix, p + 9), listed));
            let size = try_d!(nonzero(Some(p1)));
            let lta = ta(view, ix, p + 8).ok();
            if is_sell {
                // sell p1 is an upper bound (FLASH clamps, `edge_cases.sell_clamp`), and
                // DECISIONS 50(c) sharpened why: `p1 > token_amount` is not rounding but a
                // PERCENTAGE sell, over-stating by 33–300% on 2 of 362 `2b` and 15 of 96 `2d`.
                // Nothing that moves money may read this as an executed amount — the protect
                // interrupt takes the lead's sell from the backbone `TradeEvent`
                // (`book.rs::SlotObsBuilder::on_trade`), never from a declared size.
                trade(Terminal::Axiom, i, Side::Sell, Venue::Curve, size, false, None, mint, curve, user, lta, None)
            } else {
                trade(Terminal::Axiom, i, Side::Buy, Venue::Curve, size, true, None, mint, curve, user, lta, None)
            }
        }
        [AXIOM_HOP_AMM, AXIOM_HOP_UNWRAP] | [AXIOM_HOP_AMM_V2, AXIOM_HOP_UNWRAP] => {
            // the AMM block's offsets follow the ROUTE form, not the PAMM index, and no decision
            // refutes `ta[5]` there (PAMM sat at 5 on every `1f 00` and `2a 00` seen) — so this
            // anchor is left exactly as it was verified.
            let anchor = try_d!(ta(view, ix, 5));
            if anchor != PAMM {
                return Tier2::Discard(DiscardReason::LayoutDrift);
            }
            // `1f 00` (verified): the PAMM block starts at 9 — pool 9, user 10, mint 12, ata 14;
            // `2a 00` (2026-09-19, 43 accounts, 4 sells): the block starts at 10 — pool 10,
            // user 11 (signer), global_config 12, mint 13, quote 14 = WSOL, ata 15, program 26
            // [design, provisional: pinned by the canonical-pool check, no BuyEvent decoded]
            let (pool_i, user_i, mint_i, ata_i) = if route[0] == AXIOM_HOP_AMM { (9, 10, 12, 14) } else { (10, 11, 13, 15) };
            let mint = try_d!(ta(view, ix, mint_i));
            let pool = try_d!(ta(view, ix, pool_i));
            let user = try_d!(check_user(ta(view, ix, user_i), listed));
            let size = try_d!(nonzero(Some(p1)));
            let lta = ta(view, ix, ata_i).ok();
            if is_sell {
                trade(Terminal::Axiom, i, Side::Sell, Venue::Amm, size, false, None, mint, pool, user, lta, None)
            } else {
                trade(Terminal::Axiom, i, Side::Buy, Venue::Amm, size, true, None, mint, pool, user, lta, None)
            }
        }
        // USDC routes: [0d,25,00] buy_v2, [24,0d,00] sell_v2, [1f,0d,00] AMM USDC sell
        [0x0d, 0x25, 0x00] | [0x24, 0x0d, 0x00] | [0x1f, 0x0d, 0x00] => Tier2::Discard(DiscardReason::UsdcQuote),
        _ => Tier2::Discard(DiscardReason::Unknown),
    }
}

/// Axiom's non-SOL-quoted curve block (`2d` sell / `2e` buy) — DECISIONS 50(b)(c)(d),
/// `bot/facts/axiom_v3.md` §2, §3, §5, §7.
///
/// It is decoded so the discard can be NAMED (`non_sol_quote`, ~94% of Axiom's `unknown` rows)
/// and so it degrades correctly if a SOL-quoted one ever appears: the quote mint is READ at
/// `ta[p+7]` and compared with WSOL, never assumed (0 of 688 were WSOL across six windows).
/// Geometry first, then the PDA, then the quote, then the size:
/// * `p` = the LOWEST index of the pump program (never `ta[5]`, DECISIONS 50(c));
/// * exactly TWO pump occurrences — `axiom_v3.md` §11.5: 3,135 of 3,135 instructions carry 0 or 2,
///   and a second curve leg would make the single side byte `data[17]` ambiguous;
/// * the second occurrence at `p+30` (sell) / `p+31` (buy), 450/450;
/// * `mint = ta[p+6]`, `curve = ta[p+15]`, and `curve == PDA(["bonding-curve", mint])` on 544/544
///   — the only check that fails safe when an offset moves;
/// * `user = ta[p+18]` (== `TradeEvent.user` 780/780);
/// * a size ONLY when the pump hop is `route[0]` (§5: `2e` is never `route[0]`, and its `p1`
///   is not even a bound — it exceeds the pump leg's own fee on 41 of 42 and falls below on 1).
fn axiom_curve_v3(view: &TxView, i: u8, ix: &CompiledIx, listed: &[Pubkey], route: &[u8], is_sell: bool, p1: u64) -> Tier2 {
    let sell_hop = route.contains(&AXIOM_HOP_CURVE_SELL_V3);
    let buy_hop = route.contains(&AXIOM_HOP_CURVE_BUY_V3);
    // both, or a hop id that contradicts `data[17]` (450/450 agreed): a form we do not map
    if sell_hop == buy_hop || sell_hop != is_sell {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    }
    let (first, second, n_pump) = program_at(view, ix, &PUMP);
    let (Some(p), Some(q)) = (first, second) else {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    };
    let gap = if is_sell { AXIOM_GAP_V3_SELL } else { AXIOM_GAP_V3_BUY };
    if n_pump != 2 || q != p + gap {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    }
    let mint = try_d!(ta(view, ix, p + 6));
    let curve = try_d!(ta(view, ix, p + 15));
    if crate::wire::bonding_curve(&mint) != curve {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    }
    // read the quote, do not assume it: this is the branch that has to keep working the day a
    // SOL-quoted one appears, and the named counter is what the drift alarm watches
    if try_d!(ta(view, ix, p + 7)) != WSOL {
        return Tier2::Discard(DiscardReason::NonWsolQuote);
    }
    let hop = if is_sell { AXIOM_HOP_CURVE_SELL_V3 } else { AXIOM_HOP_CURVE_BUY_V3 };
    if route.first() != Some(&hop) {
        // the declared amount enters hop 0, which is not the pump leg — no size exists here
        return Tier2::Discard(DiscardReason::SizeUnknown);
    }
    let user = try_d!(check_user(ta(view, ix, p + 18), listed));
    let size = try_d!(nonzero(Some(p1)));
    if is_sell {
        // as `2b`: a declared upper bound, because `p1 > token_amount` is a percentage sell
        // over-stating by 33–300% on 15 of 96 `2d` sells (DECISIONS 50(c))
        trade(Terminal::Axiom, i, Side::Sell, Venue::Curve, size, false, None, mint, curve, user, None, None)
    } else {
        trade(Terminal::Axiom, i, Side::Buy, Venue::Curve, size, true, None, mint, curve, user, None, None)
    }
}

// ------------------------------------------------------------------ Padre (§4.3; `terminals.md` §4.4; `padre_verified.json`)

pub(super) fn padre(view: &TxView, i: u8, ix: &CompiledIx, listed: &[Pubkey], dedup: Option<(Pubkey, u16)>) -> Tier2 {
    let d = &ix.data;
    let Some(disc) = disc(d) else { return Tier2::NonTrade };
    match disc {
        PADRE_BUY_DISC | PADRE_SELL_DISC => {
            if d.len() != 24 {
                return Tier2::Discard(DiscardReason::Unknown);
            }
            let buy = disc == PADRE_BUY_DISC;
            // offsets shifted per discriminator (trap 3): buy mint 2 / quote 3 / user 14 / ata 15;
            // sell mint 3 / quote 4 / user 15; curve at 0 on both
            let (mint_i, quote_i, user_i) = if buy { (2, 3, 14) } else { (3, 4, 15) };
            if try_d!(ta(view, ix, quote_i)) != WSOL {
                return Tier2::Discard(DiscardReason::NonWsolQuote);
            }
            let mint = try_d!(ta(view, ix, mint_i));
            let curve = try_d!(ta(view, ix, 0));
            let user = try_d!(check_user(ta(view, ix, user_i), listed));
            let size = try_d!(nonzero(u64_at(d, 8)));
            let lta = if buy { ta(view, ix, 15).ok() } else { None };
            trade(Terminal::Padre, i, if buy { Side::Buy } else { Side::Sell }, Venue::Curve, size, true, None, mint, curve, user, lta, dedup)
        }
        PADRE_ROUTE_DISC => padre_route(view, i, ix, listed, dedup),
        PADRE_SELL_EXACT_OUT_DISC | PADRE_AMM_SELL_EXACT_OUT_DISC => Tier2::Discard(DiscardReason::ExactOut),
        PADRE_BUY_WSOL_DISC | PADRE_SELL_WSOL_DISC => Tier2::Discard(DiscardReason::UsdcSettled),
        // ValidateNonce / RouteOpen / RouteClose / Initialize and the Raydium / Meteora legs
        // are bookkeeping, not trades (`padre_verified.json:37-56, 126-131`)
        PADRE_VALIDATE_NONCE_DISC | PADRE_ROUTE_OPEN_DISC | PADRE_ROUTE_CLOSE_DISC | PADRE_INITIALIZE_DISC | PADRE_RAYDIUM_CLMM_DISC
        | PADRE_SELL_ALL_CLMM_DISC | PADRE_RAYDIUM_V4_DISC => Tier2::NonTrade,
        // anything else from this program is a form the table does not describe — the alarm of
        // SPEC §11 fires on this counter (the new discriminators `08076c73…`, `2b051ad0…`,
        // `3dc40d63…`, `86ceda78…` of `padre_route.md` §B.5 land here, none of them a Route)
        _ => Tier2::Discard(DiscardReason::Unknown),
    }
}

/// Padre's `Route` — DECISIONS 47; rule `bot/facts/padre_route.md` §8, confirmed out of sample
/// (§B: side 365/365, size 365/365 exact, accounts 365/365, PDA 365/365) and independently
/// re-derived in `bot/out/analysis/padre_route_independent.md`.  The platform-fee forms of
/// 2026-10: `docs/review_2026-10-03/padre_drift/REPORT.md`.
///
/// Only the **two proven single-leg SOL forms** are accepted, each without and with Padre's
/// platform fee; every other length, op, venue, fee rate and account count is a counted discard
/// (§B.7: doing so lost 0 SOL-quoted pump.fun trades out of 526 Routes, while the multi-leg forms
/// carry no SOL amount *in the transaction at all*).
///
/// ```text
/// len 60, data[36..39] == 05 18 01 -> BUY  declared = u64 LE @14 (== @39)
///                                    mint ta[9] (== ta[13]), curve ta[11], user ta[0] (== ta[1])
/// len 51, data[27..30] == 05 17 01 -> SELL size = u64 LE @30 (exact tokens)
///                                    mint ta[11], curve ta[9], user ta[0]
/// both: fee_bps = u16 LE @len-5:   0 -> 36 / 33 accounts
///                                100 -> 39 / 36 accounts, ta[n-4] fee wallet, ta[n-3] WSOL,
///                                       ta[n-2] == ta[6], ta[n-1] WSOL
///                                else -> Discard
/// BUY size = declared - floor(declared * fee_bps / 10_000)  (fee-inclusive lamports, EXACT)
/// both: bonding_curve_pda(mint) == curve, else Discard
/// ```
///
/// **It needs no ALT resolution** (correction to DECISIONS 46, made by 47): the leg's venue byte
/// names the venue, and mint, curve and user are all in the STATIC keys — 298/298 in the
/// recording, 365/365 out of sample.  Only the pump program itself, WSOL and the token programs
/// are table-loaded (177/177 and 121/121 in the recording), which is exactly why this decoder
/// anchors on nothing and derives the curve instead.
fn padre_route(view: &TxView, i: u8, ix: &CompiledIx, listed: &[Pubkey], dedup: Option<(Pubkey, u16)>) -> Tier2 {
    let d = &ix.data;
    // (buy, marker offset, size offset, mint index, curve index, lead-ATA index, fee-less account count)
    let (buy, marker, size_at, mint_i, curve_i, lta_i, n_base) = match d.len() {
        60 => (true, 36, 14, 9, 11, 8, 36),
        51 => (false, 27, 30, 11, 9, 13, 33),
        // 33 / 63 / 64 / 71 / 73 / 77 / 81 / 82 / 86 and anything unseen: the pump leg carries
        // `has_amount = 0` there (its input is the previous leg's output, computed on chain) and
        // every one of them is token-quoted — the number is not in the transaction (§3)
        _ => return Tier2::Discard(DiscardReason::Unknown),
    };
    let op = if buy { PADRE_OP_BUY } else { PADRE_OP_SELL };
    if d.get(marker..marker + 3) != Some(&[PADRE_VENUE_CURVE, op, 1][..]) {
        // the length is right but the leg is not the pump curve with an amount: an unmapped
        // venue/op (§B.5 found ten more venues out of sample) — discard, never guess a side
        return Tier2::Discard(DiscardReason::Unknown);
    }
    // Padre's platform fee (2026-10): the u16 at `len-5`, the field `padre_route.md` §1 saw as
    // `0000` on 358/358.  It reads 100 on 2,293 of the 2,312 SOL forms of 2026-10-03 and 0 on the
    // other 19; any other rate is a form the size rule below was never checked on.
    let fee_bps = need!(u16_at(d, d.len() - 5));
    let fee_block = match fee_bps {
        0 => 0,
        PADRE_FEE_BPS => PADRE_FEE_BLOCK,
        _ => return Tier2::Discard(DiscardReason::Unknown),
    };
    // the account list follows the LEG list, not the data length (§B.5 corrects §1), so the count
    // is pinned per form: 36 on 405 buys and 33 on 258 sells across two disjoint windows, and three
    // more exactly when a fee is charged — 39 on 1,263 buys and 36 on 1,030 sells of 2026-10-03,
    // where 2,293 of 2,293 fee forms carried the block and 19 of 19 fee-less ones did not.  This pin
    // ALONE discarded every Padre trade of 2026-10-03 as `layout_drift` (160 of 160 logged rows)
    // before the fee was read.
    let n = ix.accounts.len();
    if n != n_base + fee_block {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    }
    if fee_block > 0 {
        // the fee block, inserted before the fee-less list's final WSOL (2,293/2,293): `ta[n-4]`
        // the fee wallet (one wallet, `J5XGHmzr…`, credited exactly the buy's cut below on
        // 1,226/1,226), `ta[n-3]` WSOL, `ta[n-2]` the SAME index as `ta[6]` (the trader's
        // temporary WSOL account), `ta[n-1]` WSOL.  Every index read below sits in front of it.
        // The wallet is read by no rule, so it is not pinned; the block's shape is.
        if ix.accounts.get(n - 2) != ix.accounts.get(6) {
            return Tier2::Discard(DiscardReason::LayoutDrift);
        }
        // WSOL is table-loaded on a v0 frame, so — as `ta[7]` below — a cross-check only when it
        // resolves (every fee form seen so far is v1, where it always does)
        for w in [n - 3, n - 1] {
            if let Ok(q) = ta(view, ix, w) {
                if q != WSOL {
                    return Tier2::Discard(DiscardReason::LayoutDrift);
                }
            }
        }
    }
    // the pre-block copy of the size (177/177, 228/228; and on the fee form 1,263/1,263 — the
    // copy is the GROSS declared amount too) and the zero pre-block on sells (121/121, 137/137,
    // 1,030/1,030): a mismatch means the grammar moved under us
    let pre_ok = if buy { u64_at(d, 14) == u64_at(d, 39) } else { u64_at(d, 13) == Some(0) };
    if !pre_ok {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    }
    let mint = try_d!(ta(view, ix, mint_i));
    let curve = try_d!(ta(view, ix, curve_i));
    // the structural venue check of §5: bind the coin to pump.fun by deriving the curve, rather
    // than trusting an index or Padre's own venue byte.  Held on 298/298 and 365/365.
    if crate::wire::bonding_curve(&mint) != curve {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    }
    // `ta[7]` is WSOL on both SOL forms (177/177, 121/121) but is ALWAYS table-loaded, so it can
    // only ever be a cross-check: a resolvable non-WSOL quote is a discard, an unresolved one is
    // not, or the pre-confirmation lane would lose every Padre trigger it can otherwise decode
    if let Ok(q) = ta(view, ix, 7) {
        if q != WSOL {
            return Tier2::Discard(DiscardReason::NonWsolQuote);
        }
    }
    let user = try_d!(check_user(ta(view, ix, 0), listed));
    if ta(view, ix, 1) != Ok(user) {
        return Tier2::Discard(DiscardReason::LayoutDrift);
    }
    // DECISIONS 47, the condition of shipping: Padre multicasts 2–3 copies per intent and 59.6%
    // of its signatures fail, so a Route that cannot be keyed to its `ValidateNonce` must not
    // size anything — without the key our position would be ~2.5× the wallet's.  `detect()`
    // applies the ring BEFORE the trigger is emitted; this refuses the case where the key is
    // missing altogether.
    let Some(key) = dedup else {
        return Tier2::Discard(DiscardReason::NoDedupKey);
    };
    let declared = try_d!(nonzero(u64_at(d, size_at)));
    // BUY: the declared amount is GROSS of Padre's cut, which leaves before the pump leg, so what
    // reaches the curve fee-inclusive — the amount `decide.rs` projects as `ExactSolIn` — is
    // `declared − ⌊declared · fee_bps / 10 000⌋`: equal to `quote + fee + creator_fee` on 1,226 of
    // 1,226 landed fee-form buys of 2026-10-03 (rounding the cut UP fails 50 of them; the declared
    // amount itself matched 0), with the fee wallet credited exactly the cut on 1,226/1,226.  At
    // 0 bps this is `declared`, as before.  SELL: Padre's cut comes off the SOL received, after the
    // curve, so the token amount is untouched (`== TradeEvent.token_amount` on 996/996 fee forms).
    let size = if buy {
        let cut = (u128::from(declared) * u128::from(fee_bps) / 10_000) as u64;
        try_d!(nonzero(Some(declared - cut)))
    } else {
        declared
    };
    let lta = ta(view, ix, lta_i).ok();
    // Both sizes are EXACT, not bounds: the buy size equals `quote + fee + creator_fee` on
    // 405/405 fee-less buys across two disjoint windows and 1,226/1,226 fee buys, and the sell
    // field equals `TradeEvent.token_amount` on 258/258 and 996/996.  §C's open caveat — a
    // partially-absorbed buy could declare more than it spends — has one MEASURED case: on a coin
    // whose creator fee is 0, pump leaves 0.2963% of the input unspent (9 of 9 such buys in the
    // 2026-09-21 11:00Z hour; the shadow run's cross-check counted 6 `size_mismatch` in 1,915 Padre
    // triggers), and none such occurred among the fee forms.  The position book's declared-vs-
    // reconciled alarm catches it; an unknown op is a discard above, so no unseen form reaches here.
    let side = if buy { Side::Buy } else { Side::Sell };
    trade(Terminal::Padre, i, side, Venue::Curve, size, true, None, mint, curve, user, lta, Some(key))
}

