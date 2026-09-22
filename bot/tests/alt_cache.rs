//! The lookup-table cache end to end through the detector (`docs/DECISIONS.md` 46, sheet
//! `bot/facts/lookup_tables.md`).
//!
//! The case these tests reproduce is the one the 10-minute recording measured: **the venue program
//! is reachable only through the table** — 74 of 81 venue-blind cases (`lookup_tables.md:60-61`),
//! and 67 of 67 Padre frames plus 11 of 11 pump-mobile frames in that window.  With no cache tier 1
//! cannot fire at all, because the address it looks for is not in the message.
//!
//! Every fact these tests pin:
//!   * an unknown table is a DISCARD under `alt_unknown_table`, and the table key goes to the
//!     fetcher's work list (discovery needs no RPC — the key is in the wire bytes);
//!   * a cached table asked for an index past its length is a DISCARD under `alt_index_oob` — the
//!     table was EXTENDED, which append-only (46(a)) makes a miss and never a wrong address;
//!   * a hit turns exactly the same bytes into a trigger, with the size the layout says;
//!   * 46(e): a trigger whose **mint** or **curve** came out of a table is refused, whatever else
//!     resolved — the rule that means a cached resolution can never name the wrong coin.

mod common;

use common::*;
use hft_bot::alt::AltCache;
use hft_bot::detector::{Detector, DiscardReason, Outcome, Terminal, Trigger};
use hft_bot::types::{Side, Venue};
use hft_bot::wire::{self, BUY_EXACT_SOL_IN_DISC, PUMP};
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

fn mint() -> Pubkey {
    "hb7QGttC8sXSQVAymn7aRdtbN3kdDwbQyihtHiipump".parse().expect("mint")
}

fn curve() -> Pubkey {
    wire::bonding_curve(&mint())
}

/// `common::v0_with_table` puts the lookup on this key with readonly indexes `0..n_loaded`.
fn table() -> Pubkey {
    dummy(4000)
}

/// One SOL of `buy_exact_sol_in`, the direct pump form (`bot/facts/terminals.md`, SPEC §4.3).
fn buy_data() -> Vec<u8> {
    let mut d = BUY_EXACT_SOL_IN_DISC.to_vec();
    d.extend_from_slice(&1_000_000_000u64.to_le_bytes());
    d.extend_from_slice(&123u64.to_le_bytes());
    d
}

/// A v0 pump buy shaped like the venue-blind frames of the window: the **pump program itself** is
/// ALT-loaded (table index 0) while the mint, the curve, the ATA and the user stay in the static
/// keys — which is exactly what Padre does (mint static 67 of 67, `lookup_tables.md:64-70`).
///
/// `mint_in_table` moves the MINT into the table as well (table index 1), the case decision 46(e)
/// refuses.  It has never been observed: 0 of the 83 addresses ever ALT-loaded in the window was a
/// coin mint.
fn venue_blind_buy(user: &solana_keypair::Keypair, mint_in_table: bool) -> VersionedTransaction {
    // message keys: 0 = user (payer & signer), then the statics, then the table's addresses
    let mut statics: Vec<Pubkey> = vec![curve(), dummy(783)];
    if !mint_in_table {
        statics.insert(0, mint());
    }
    // filler statics so the instruction's 18 slots all resolve
    let n_fill = 18 - 5;
    for i in 0..n_fill {
        statics.push(dummy(900 + i));
    }
    let n_static = 1 + statics.len() as u8; // +1 for the payer at index 0
    let idx = |k: &Pubkey| -> u8 {
        if *k == user.pubkey() {
            return 0;
        }
        (1 + statics.iter().position(|s| s == k).unwrap_or_else(|| panic!("static {k}"))) as u8
    };
    let pump_ix = n_static; // table index 0
    let mint_ix = if mint_in_table { n_static + 1 } else { idx(&mint()) };
    let n_loaded = if mint_in_table { 2 } else { 1 };
    // the pump IDL order the detector reads: mint 2, curve 3, user ATA 5, user 6, program 11
    let mut accounts: Vec<u8> = Vec::with_capacity(18);
    let mut fill = statics.iter().filter(|k| **k != mint() && **k != curve() && **k != dummy(783)).map(idx).collect::<Vec<u8>>().into_iter();
    for slot in 0..18u8 {
        accounts.push(match slot {
            2 => mint_ix,
            3 => idx(&curve()),
            5 => idx(&dummy(783)),
            6 => 0,
            11 => pump_ix,
            _ => fill.next().expect("filler"),
        });
    }
    v0_with_table(user, statics, n_loaded, &[(pump_ix, accounts, buy_data())])
}

/// The table's addresses in the order the message's readonly indexes name them.
fn table_addresses(mint_in_table: bool) -> Vec<Pubkey> {
    if mint_in_table {
        vec![PUMP, mint()]
    } else {
        vec![PUMP]
    }
}

fn run(d: &mut Detector, tx: &VersionedTransaction, l: &std::sync::Arc<hft_bot::list::ListSnapshot>) -> Outcome {
    d.detect(&mut view(tx), l, &ctx(448_357_640, 12))
}

fn trigger(o: Outcome) -> Trigger {
    match o {
        Outcome::Trigger(t) => *t,
        other => panic!("expected a trigger, got {other:?}"),
    }
}

#[test]
fn an_unknown_table_discards_and_asks_for_the_table() {
    // DECISIONS 46(c): with the venue program in the table, tier 1 cannot fire at all — the trade
    // is not even recognised as a pump trade.  That is 78 of 82 discards in the window.
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = venue_blind_buy(&user, false);
    let mut d = Detector::new();
    assert!(d.alt.is_empty(), "the cache starts empty");
    match run(&mut d, &tx, &l) {
        Outcome::Discard { terminal, why } => {
            assert_eq!(why, DiscardReason::AltUnknownTable);
            assert_eq!(terminal, Terminal::Unresolved, "the venue is hidden, so no terminal is named");
        }
        other => panic!("expected a discard, got {other:?}"),
    }
    assert_eq!(d.alt.stats.alt_unknown_table, 1);
    assert_eq!(d.alt.stats.alt_index_oob, 0);
    assert_eq!(d.alt.stats.alt_short_tx, 1);
    // 46(f): the table key is in the wire bytes of every frame, so discovery needs no RPC — the
    // fetcher's work list fills itself and the NEXT trigger on that table resolves
    assert_eq!(d.alt.wanted(10), vec![table()]);
    assert_eq!(d.alt.stats.tables_wanted, 1);
}

#[test]
fn a_cache_hit_turns_the_same_bytes_into_a_trigger() {
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = venue_blind_buy(&user, false);
    let mut d = Detector::new();
    // the off-hot-path `getMultipleAccounts` came back (1 credit, ≤ 100 keys — 46(f))
    d.alt.insert(table(), table_addresses(false));
    let t = trigger(run(&mut d, &tx, &l));
    assert_eq!((t.terminal, t.side, t.venue), (Terminal::Direct, Side::Buy, Venue::Curve));
    assert_eq!((t.size_lamports, t.size_exact), (1_000_000_000, true));
    assert_eq!(t.key.mint, mint());
    assert_eq!(t.curve_or_pool, curve());
    assert_eq!(t.lead_token_account, Some(dummy(783)));
    // the hot path did one hash lookup and one Vec index, and no network call ever happens here
    assert_eq!(d.alt.stats.alt_resolved_tx, 1);
    assert_eq!(d.alt.stats.alt_resolved_addrs, 1);
    assert_eq!(d.alt.stats.alt_unknown_table, 0);
    assert_eq!(d.alt.stats.alt_coin_from_table, 0);
    assert!(d.alt.wanted(10).is_empty(), "nothing is owed once the table is held");
}

#[test]
fn an_extended_table_is_out_of_bounds_and_discards_never_guesses() {
    // 46(a): the list is APPEND-ONLY, so an index past our copy means the table grew — a MISS,
    // never a wrong address.  The counter is its own (`alt_index_oob`), because it means "refetch",
    // where `alt_unknown_table` means "fetch for the first time".
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = venue_blind_buy(&user, false);
    let mut d = Detector::new();
    d.alt.insert(table(), Vec::new()); // the table exists but our copy is short
    match run(&mut d, &tx, &l) {
        Outcome::Discard { why, .. } => assert_eq!(why, DiscardReason::AltIndexOob),
        other => panic!("expected a discard, got {other:?}"),
    }
    assert_eq!(d.alt.stats.alt_index_oob, 1);
    assert_eq!(d.alt.stats.alt_unknown_table, 0, "a short table is not an unknown one");
    // **The wiring, not just the type.**  This test used to call `insert` itself and call the
    // result self-healing; it passed on a cache that never asked for the extended table at all,
    // so the short copy would have been kept for the rest of the run and every later frame on
    // that table would have discarded forever.  A refetch can only arrive if it was REQUESTED:
    assert_eq!(d.alt.wanted(10), vec![table()], "an extended table is put back on the fetcher's work list");
    assert_eq!(d.alt.stats.alt_refresh_requested, 1);
    // …and it is asked for ONCE per actual growth, never once per frame (the cooldown is the
    // cached length we last asked at), so a malformed index cannot spin the fetcher
    let _ = run(&mut d, &tx, &l);
    assert_eq!(d.alt.stats.alt_index_oob, 2, "the second frame still discards");
    assert_eq!(d.alt.stats.alt_refresh_requested, 1, "but it does not ask again");
    // the requested refetch arrives and the same bytes now resolve — the cache is self-healing
    d.alt.insert(table(), table_addresses(false));
    assert_eq!(trigger(run(&mut d, &tx, &l)).key.mint, mint());
    // and a refetch may only GROW a table (46(a)); a shorter answer is refused and counted
    assert!(!d.alt.insert(table(), Vec::new()));
    assert_eq!(d.alt.stats.table_shrank, 1);
    assert_eq!(d.alt.get(&table()).map(|t| t.len()), Some(1));
}

#[test]
fn a_mint_that_came_out_of_a_table_is_refused() {
    // DECISIONS 46(e), the rule that makes the cache un-dangerous.  Everything resolves, the
    // layout decodes, the curve is the mint's own PDA — and it is STILL refused, because the coin
    // was named by a cached table rather than by the message.  It costs nothing today (0 of the 83
    // ever-loaded addresses was a coin mint) and it is the tripwire for the day that changes.
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = venue_blind_buy(&user, true);
    let mut d = Detector::new();
    d.alt.insert(table(), table_addresses(true));
    match run(&mut d, &tx, &l) {
        Outcome::Discard { terminal, why } => {
            assert_eq!(why, DiscardReason::AltCoinFromTable);
            assert_eq!(terminal, Terminal::Direct, "the terminal IS known here — only the coin is refused");
        }
        other => panic!("expected the 46(e) refusal, got {other:?}"),
    }
    assert_eq!(d.alt.stats.alt_coin_from_table, 1);
    // the resolution itself succeeded: this is a refusal, not a miss
    assert_eq!(d.alt.stats.alt_resolved_tx, 1);
    assert_eq!(d.alt.stats.alt_unknown_table, 0);
    assert_eq!(d.alt.stats.alt_index_oob, 0);
}

#[test]
fn the_cache_can_be_turned_off_and_the_old_behaviour_returns() {
    // the pre-decision-46 run, kept so the two can be compared on the same frames
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = venue_blind_buy(&user, false);
    let mut d = Detector::with_alt(AltCache::new(false));
    d.alt.insert(table(), table_addresses(false));
    match run(&mut d, &tx, &l) {
        Outcome::Discard { why, .. } => assert_eq!(why, DiscardReason::AltUnresolved),
        other => panic!("expected a discard, got {other:?}"),
    }
}

#[test]
fn the_truth_comparison_measures_what_a_live_preconf_bot_would_have_missed() {
    // DECISIONS 46 refinement (ii) and (iii): the bot resolves from the CACHE ALONE — the
    // WebSocket's `meta.loadedAddresses` is ground truth only — and the difference, per terminal,
    // is precisely which triggers a live pre-confirmation bot would have missed.
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = venue_blind_buy(&user, false);
    let truth = table_addresses(false);

    let mut cold = Detector::new();
    let mut v = view(&tx);
    let _ = cold.detect(&mut v, &l, &ctx(448_357_640, 12));
    cold.alt.compare_truth(&v, &[], &truth, "direct");
    assert_eq!(cold.alt.stats.truth["direct"].missing, 1, "the live lane would have missed this one");
    assert_eq!(cold.alt.stats.truth["direct"].agree, 0);
    assert_eq!(cold.alt.stats.truth["direct"].wrong, 0);

    let mut warm = Detector::new();
    warm.alt.insert(table(), truth.clone());
    let mut v = view(&tx);
    let _ = warm.detect(&mut v, &l, &ctx(448_357_640, 12));
    warm.alt.compare_truth(&v, &[], &truth, "direct");
    assert_eq!(warm.alt.stats.truth["direct"].agree, 1);
    assert_eq!(warm.alt.stats.truth["direct"].missing, 0);
    // `wrong` is the one that must stay 0 for ever: append-only says a cached pair can go missing,
    // never wrong (46(a)), so a non-zero count refutes the premise of the cache itself
    assert_eq!(warm.alt.stats.truth["direct"].wrong, 0);
}

#[test]
fn a_message_with_no_table_never_touches_the_cache() {
    // 46(b): exposure is a v0 phenomenon — 0 of 18,970 v1 and 0 of 59,459 legacy frames in the
    // window carried a table.  Axiom's own move to v1 removed its exposure without any work by us.
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let accts = accounts(18, &[(2, mint()), (3, curve()), (5, dummy(783)), (6, user.pubkey()), (11, PUMP)]);
    let tx = v1_tx(&user, &[], &[ix(PUMP, &accts, &[user.pubkey()], buy_data())]);
    let mut d = Detector::new();
    let t = trigger(run(&mut d, &tx, &l));
    assert_eq!(t.envelope, hft_bot::types::EnvelopeKind::V1);
    assert_eq!(d.alt.stats, Default::default(), "nothing in the cache moved");
}

#[test]
fn a_dropped_fetch_request_is_offered_again_on_the_next_frame() {
    // The want set is STICKY (a table is asked for once), so a key whose `try_send` was refused by
    // the bounded channel must NOT be marked wanted — otherwise one full channel blinds the bot to
    // that table for the rest of the run, which is the opposite of what `alt.rs` claims ("a dropped
    // request costs one more round of discards and nothing else", DECISIONS 46(f)).
    let user = kp(5);
    let l = list(&[(user.pubkey(), "wallet", "hot")]);
    let tx = venue_blind_buy(&user, false);
    let mut d = Detector::new();
    // a channel with no room at all: every request is dropped
    let (tx_full, rx) = std::sync::mpsc::sync_channel::<Pubkey>(1);
    tx_full.try_send(dummy(1)).expect("fill the one slot");
    d.alt.set_want_sender(tx_full);
    assert!(matches!(run(&mut d, &tx, &l), Outcome::Discard { .. }));
    assert_eq!(d.alt.stats.want_dropped, 1);
    assert!(d.alt.wanted(10).is_empty(), "a request the channel refused is not recorded as asked for");
    // the receiver drains and the very next frame on the same table offers the key again
    let _ = rx.recv().expect("drain");
    assert!(matches!(run(&mut d, &tx, &l), Outcome::Discard { .. }));
    assert_eq!(d.alt.stats.want_dropped, 1, "no second drop");
    assert_eq!(d.alt.wanted(10), vec![table()]);
    assert_eq!(rx.recv().expect("the key reached the fetcher"), table());
}
