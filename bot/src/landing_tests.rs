//! Unit tests of `landing.rs` (bot/SPEC.md §10.3, §10.6): the throw-away key, seeds, the synthetic
//! nonce pool, the intent factory (`allocate → build → commit`), `send_copies` and the shadow sender.

use super::*;
use crate::coin_addrs::CoinAddrs;
use crate::templates::{build_buy, build_buy_copies, build_reclaim, test_support, Budget, BuyCopyBuilder, BuyParams, CopyFees, CurveCtx, GuardArgs, Recipients, Refusal, Signing, TemplateError, V1Config};
use crate::types::{EnvelopeKind, Lifetime};
use crate::wire::layout::Global;
use solana_signer::Signer;

#[test]
fn shadow_key_is_the_harness_derivation() {
    let k = shadow_keypair(&[0xA0; 32]);
    assert_eq!(k.pubkey().to_string(), "DCLeVsUWC6b68dUoPgewFCEHD3quwRCgPBp8V4XLDCjc");
    assert!(NEVER_FUND_BANNER.starts_with("NEVER FUND"));
}

#[test]
fn seed_is_12_hex_and_deterministic() {
    let s = seed_for(&Pubkey::new_from_array([1; 32]), 7, 42);
    assert!(s.iter().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(s, seed_for(&Pubkey::new_from_array([1; 32]), 7, 42));
    assert_ne!(s, seed_for(&Pubkey::new_from_array([1; 32]), 8, 42));
    assert_ne!(s, seed_for(&Pubkey::new_from_array([1; 32]), 7, 43));
}

#[test]
fn synthetic_nonce_advances() {
    let base = shadow_keypair(&[0xA0; 32]).pubkey();
    let mut pool = NoncePool::synthetic(&base, 4, 9).unwrap();
    assert_eq!(pool.slots.len(), 4);
    assert_eq!(pool.slots[0].pubkey.to_string(), "Fcwz7V8xLFRu1YcBHeTXF8ABrFgVx95UaQaRZvkMauSp", "create_with_seed(hot, \"nonce0\", System)");
    assert!(pool.slots.iter().all(|s| s.synthetic));
    let v0 = pool.slots[0].value;
    let lease = pool.lease(1).unwrap();
    assert_eq!(lease.account, pool.slots[0].pubkey);
    assert_eq!(lease.value, v0);
    assert!(lease.synthetic);
    assert_eq!(pool.slots[0].state, NonceState::InFlight(1));
    assert_eq!(pool.free_count(), 3);
    // a paper landing advances it and frees it; the new value is the deterministic next one
    let v1 = pool.advance(&lease.account, None).unwrap();
    assert_ne!(v1, v0);
    assert_eq!(v1, synthetic_value(0, 9, 1));
    assert_eq!(pool.slots[0].state, NonceState::Free);
    assert_eq!(pool.free_count(), 4);
    // the pool can run dry: the fifth lease is NoNonce
    for i in 0..4 {
        assert!(pool.lease(10 + i).is_some());
    }
    assert!(pool.lease(99).is_none());
    // a live (non-synthetic) slot needs the chain's value
    let mut live = pool.clone();
    live.slots[0].synthetic = false;
    assert!(live.advance(&lease.account, None).is_none());
    assert_eq!(live.advance(&lease.account, Some([5; 32])), Some([5; 32]));
}

#[test]
fn one_nonce_one_seed_per_intent() {
    let hot = shadow_keypair(&[0xA0; 32]);
    let pool = NoncePool::synthetic(&hot.pubkey(), 2, 1).unwrap();
    let mut l = Landing::new(hot.pubkey(), 1, 0, BTreeSet::new(), pool);
    let a = l.allocate(Template::Buy).unwrap();
    let b = l.allocate(Template::Buy).unwrap();
    assert_eq!((a.id, b.id), (0, 1));
    assert_ne!(a.seed, b.seed);
    assert_ne!(a.nonce.unwrap().account, b.nonce.unwrap().account);
    // allocate does not insert: the builder's own `seeds_used` assert must still pass
    assert!(l.seeds_used.is_empty());
    assert_eq!(l.commit(&a), Ok(()));
    assert_eq!(l.commit(&b), Ok(()));
    assert_eq!(l.seeds_used.len(), 2);
    assert_eq!(l.commit(&a), Err(AllocError::SeedReused), "a second commit is a caller bug");
    // the pool is dry: NoNonce, and neither the id nor the seed set moved
    assert_eq!(l.allocate(Template::Buy), Err(AllocError::NoNonce));
    assert_eq!(l.next_intent_id, 2);
    assert_eq!(l.seeds_used.len(), 2);
    // a sell needs no nonce
    let s = l.allocate(Template::Sell).unwrap();
    assert!(s.nonce.is_none());
    // a RECLAIM rides the BUY's nonce: never a fresh lease
    assert_eq!(l.allocate(Template::Reclaim), Err(AllocError::ReclaimNeedsNonce));
    let r = l.allocate_reclaim(a.nonce.unwrap()).unwrap();
    assert_eq!(r.nonce, a.nonce);
    assert_eq!(l.nonces.get(&a.nonce.unwrap().account).unwrap().state, NonceState::Reclaiming(a.id));
    // aborting the RECLAIM hands the nonce back to the BUY; a free nonce cannot be reclaimed
    l.abort(&r);
    assert_eq!(l.nonces.get(&a.nonce.unwrap().account).unwrap().state, NonceState::InFlight(a.id));
    l.nonces.advance(&b.nonce.unwrap().account, None);
    assert_eq!(l.allocate_reclaim(b.nonce.unwrap()), Err(AllocError::NonceNotInFlight));
    // a seed already used (e.g. restored from book.json) is refused
    let mut l2 = Landing::new(hot.pubkey(), 1, 0, BTreeSet::from([seed_for(&hot.pubkey(), 0, 1)]), NoncePool::synthetic(&hot.pubkey(), 1, 1).unwrap());
    assert_eq!(l2.allocate(Template::Sell), Err(AllocError::SeedReused));
}

#[test]
fn abort_returns_the_nonce_and_keeps_the_seed_unused() {
    let hot = shadow_keypair(&[0xA0; 32]);
    let mut l = Landing::new(hot.pubkey(), 1, 5, BTreeSet::new(), NoncePool::synthetic(&hot.pubkey(), 1, 1).unwrap());
    let a = l.allocate(Template::Buy).unwrap();
    assert_eq!(l.nonces.free_count(), 0);
    l.abort(&a);
    assert_eq!(l.nonces.free_count(), 1);
    assert!(l.seeds_used.is_empty());
    assert_eq!(l.next_intent_id, 6, "the id is never reused");
    let again = l.allocate(Template::Buy).unwrap();
    assert_eq!(again.id, 6);
    assert_ne!(again.seed, a.seed);
}

/// The production path of SPEC §6.3: `allocate → build_buy(&landing.seeds_used) → commit`.
fn buy_params<'a>(
    sig: Signing<'a>,
    lease: NonceLease,
    seed: [u8; 12],
    seeds_used: &'a BTreeSet<[u8; 12]>,
    curve: &'a CurveCtx,
    global: &'a Global,
    addrs: &'a CoinAddrs,
) -> BuyParams<'a> {
    BuyParams {
        addrs,
        uva: crate::wire::user_volume_accumulator(&sig.hot.pubkey()),
        sig,
        envelope: EnvelopeKind::Legacy,
        lifetime: Lifetime::Nonce(lease),
        seed,
        seeds_used,
        bot_slot: 447_836_528,
        deadline_slot: 447_836_536,
        guard: GuardArgs { tracked_min: 0, tracked: None },
        curve,
        global,
        recipients: Recipients { fee_recipient: global.fee_recipients[7], buyback_fee_recipient: global.buyback_fee_recipients[4] },
        sol_in: 500_000_000,
        t_quote: 2_262_561_876_534,
        min_tokens_out: 2_262_561_876_534,
        rent_lamports: 1_574_800,
        budget: Budget { cu_limit: 105_000, priority_fee_lamports: 0 },
        tip: test_support::tip(1_100_000),
        v1: V1Config { loaded_accounts_data_size_limit: Some(64 * 1024 * 1024) },
    }
}

#[test]
fn allocate_then_build_buy_succeeds_and_second_build_with_same_seed_refused() {
    let hot = test_support::hot();
    let (global, curve) = (test_support::test_support_global(), test_support::curve_ctx_dvl2());
    let addrs = CoinAddrs::derive(&curve.mint, Some(curve.mint_owner), &curve.creator);
    let mut l = Landing::new(hot.pubkey(), 1, 0, BTreeSet::new(), NoncePool::synthetic(&hot.pubkey(), 2, 1).unwrap());
    let alloc = l.allocate(Template::Buy).unwrap();
    let sig = Signing { hot: &hot, executor: test_support::executor(), intent_id: alloc.id, provisional: true, shadow: true };
    let first = build_buy(&buy_params(sig, alloc.nonce.unwrap(), alloc.seed, &l.seeds_used, &curve, &global, &addrs)).expect("the documented flow builds");
    assert_eq!(l.commit(&alloc), Ok(()));
    // the intent carries the allocation's nonce and seed; the record is the first copy's
    let intent = l.intent(&alloc, Template::Buy, curve.mint, 447_836_528, &first.built);
    assert_eq!(intent.nonce, alloc.nonce);
    assert_eq!(intent.seed, alloc.seed);
    // the same seed again (a second build after the commit) is refused by the builder
    let again = build_buy(&buy_params(sig, alloc.nonce.unwrap(), alloc.seed, &l.seeds_used, &curve, &global, &addrs));
    assert_eq!(again.unwrap_err(), Refusal::SeedReused.into());
    // and a new allocation derives a new seed that builds
    let next = l.allocate(Template::Buy).unwrap();
    assert_ne!(next.seed, alloc.seed);
    assert!(build_buy(&buy_params(sig, next.nonce.unwrap(), next.seed, &l.seeds_used, &curve, &global, &addrs)).is_ok());
}

#[test]
fn copies_one_per_relay() {
    let tips = Tips { buy: 1_100_000, sell: 1_000_000, jito_sell: 110_000 };
    let relays = vec!["helius_sender_fra".to_string(), "jito_fra".to_string()];
    let placeholder = Pubkey::new_from_array([0x7A; 32]);
    let t = relay_targets(&relays, &BTreeMap::new(), placeholder, &tips, Template::Buy, 3, 0);
    assert_eq!(t.len(), 2);
    assert!(t.iter().all(|x| x.placeholder && x.tip_account == placeholder));
    assert_eq!(t[0].tip_lamports, 1_100_000);
    assert_eq!(t[1].tip_lamports, 1_100_000);
    let s = relay_targets(&relays, &BTreeMap::new(), placeholder, &tips, Template::Sell, 3, 0);
    assert_eq!((s[0].tip_lamports, s[1].tip_lamports), (1_000_000, 110_000), "jito sell tip");
    assert_eq!(relay_targets(&relays, &BTreeMap::new(), placeholder, &tips, Template::Reclaim, 3, 0)[0].tip_lamports, 0);
    // a configured list rotates by intent id
    let mut accounts = BTreeMap::new();
    accounts.insert("jito_fra".to_string(), vec![Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32])]);
    let r = relay_targets(&relays, &accounts, placeholder, &tips, Template::Buy, 3, 0);
    assert!(r[0].placeholder);
    assert!(!r[1].placeholder);
    assert_eq!(r[1].tip_account, Pubkey::new_from_array([2; 32]));
}

#[test]
fn shadow_sender_records_and_opens_no_socket() {
    // Two RECLAIM copies (the smallest template) through the shadow sender: one record per
    // relay, the signature and hash of each copy, nothing else happens.
    let hot = test_support::hot();
    let sig = Signing { hot: &hot, executor: test_support::executor(), intent_id: 0, provisional: true, shadow: true };
    let lease = test_support::nonce_lease(&hot.pubkey());
    let built = build_reclaim(&sig, &Lifetime::Nonce(lease)).unwrap();
    let mut l = Landing::new(hot.pubkey(), 1, 0, BTreeSet::new(), NoncePool::synthetic(&hot.pubkey(), 1, 1).unwrap());
    // the BUY intent 0 holds nonce0; its RECLAIM rides the same lease
    assert!(l.nonces.set_state(&lease.account, NonceState::InFlight(0)));
    let alloc = l.allocate_reclaim(lease).unwrap();
    let mut intent = l.intent(&alloc, Template::Reclaim, Pubkey::new_from_array([3; 32]), 100, &built);
    assert_eq!(intent.nonce, Some(lease), "one nonce per intent (BUY, RECLAIM)");
    let targets = relay_targets(
        &["helius_sender_fra".to_string(), "jito_fra".to_string()],
        &BTreeMap::new(),
        Pubkey::new_from_array([0x7A; 32]),
        &Tips { buy: 1, sell: 1, jito_sell: 1 },
        Template::Reclaim,
        alloc.id,
        0,
    );
    let copies: Vec<(RelayTarget, Built)> = targets.into_iter().map(|t| (t, built.clone())).collect();
    let sender = ShadowSender::new();
    let outcomes = send_copies(&mut intent, &copies, &sender, SendStamps::at(12_345), true).unwrap();
    assert_eq!(outcomes, vec![SendOutcome::Recorded, SendOutcome::Recorded]);
    assert_eq!(intent.state, IntentState::Sent);
    assert_eq!(intent.copies.len(), 2);
    let recs = sender.drain();
    assert_eq!(recs.len(), 2);
    assert_eq!(recs[0].relay, "helius_sender_fra");
    assert_eq!(recs[1].relay, "jito_fra");
    assert_eq!(recs[0].bytes_len as usize, built.wire.len());
    assert_eq!(recs[0].unsigned_hash, built.record.unsigned_hash);
    assert_eq!(recs[0].sig, intent.copies[0].sig);
    assert_eq!(recs[0].mono_ns, 12_345);
    assert!(recs.iter().all(|r| r.tip_account_placeholder), "empty relay lists → the shadow placeholder, recorded as such");
    assert!(sender.is_empty(), "drained");
    // no socket: the default build has no relay client at all (see the binary-strings test
    // in tests/no_relay_strings.rs); this type holds only a Mutex<Vec<_>>.  The assertion is
    // the shadow contract of the DEFAULT build; a test run with the live feature compiled in
    // (`--features live`, the box's suite) would fail it by construction, so it is gated
    // (2026-10-02; the 2026-09-30 build logs carried the failure as a known one).
    #[cfg(not(feature = "live"))]
    assert!(!crate::live_feature());
}

/// Review B2 (2026-10-03): the shadow sender kept every record in a `Vec` that nothing in a run
/// drains — 35 records per intent, for as long as the shadow run lasts.  It keeps the newest
/// `ShadowSender::KEEP` now (what a test or a report reads back), counts every copy it was
/// handed, and a drain still returns the records in send order.
#[test]
fn the_shadow_sender_keeps_a_bounded_tail() {
    let hot = test_support::hot();
    let sig = Signing { hot: &hot, executor: test_support::executor(), intent_id: 0, provisional: true, shadow: true };
    let lease = test_support::nonce_lease(&hot.pubkey());
    let built = build_reclaim(&sig, &Lifetime::Nonce(lease)).unwrap();
    let mut l = Landing::new(hot.pubkey(), 1, 0, BTreeSet::new(), NoncePool::synthetic(&hot.pubkey(), 1, 1).unwrap());
    assert!(l.nonces.set_state(&lease.account, NonceState::InFlight(0)));
    let alloc = l.allocate_reclaim(lease).unwrap();
    let intent = l.intent(&alloc, Template::Reclaim, Pubkey::new_from_array([3; 32]), 100, &built);
    let sender = ShadowSender::new();
    let copy = |i: u64| CopyRecord {
        relay: "lane".into(),
        sig: [7; 64],
        tip_account: Pubkey::new_from_array([0x7A; 32]),
        tip_lamports: i,
        sent_mono_ns: i,
        trigger_recv_mono_ns: 0,
        unsigned_hash: built.record.unsigned_hash,
        bytes_len: built.record.bytes_len,
        tip_account_placeholder: true,
        path: "lane".into(),
        region: String::new(),
        priority_fee_lamports: 0,
    };
    let total = 4 * ShadowSender::KEEP as u64 + 3;
    for i in 0..total {
        assert_eq!(sender.send(&intent, &copy(i), &built.wire), SendOutcome::Recorded);
    }
    assert_eq!(sender.sent_total(), total, "every copy is counted");
    assert_eq!(sender.len(), ShadowSender::KEEP, "the memory a shadow run holds is bounded");
    let recs = sender.drain();
    assert_eq!(recs.len(), ShadowSender::KEEP);
    let expect: Vec<u64> = (total - ShadowSender::KEEP as u64..total).collect();
    assert_eq!(recs.iter().map(|r| r.tip_lamports).collect::<Vec<_>>(), expect, "the newest records, in send order");
    assert!(sender.is_empty() && sender.sent_total() == total, "a drain empties the tail, not the count");
    // under the bound nothing is dropped
    for i in 0..3 {
        sender.send(&intent, &copy(i), &built.wire);
    }
    assert_eq!((sender.len(), sender.sent_total()), (3, total + 3));
}

/// A BUY intent with its first copy, plus the world it was built in.
struct BuyWorld {
    hot: solana_keypair::Keypair,
    global: Global,
    curve: CurveCtx,
    addrs: CoinAddrs,
    landing: Landing,
    alloc: Allocation,
    first: Built,
}

fn buy_world() -> BuyWorld {
    let hot = test_support::hot();
    let (global, curve) = (test_support::test_support_global(), test_support::curve_ctx_dvl2());
    let addrs = CoinAddrs::derive(&curve.mint, Some(curve.mint_owner), &curve.creator);
    let mut landing = Landing::new(hot.pubkey(), 1, 0, BTreeSet::new(), NoncePool::synthetic(&hot.pubkey(), 2, 1).unwrap());
    let alloc = landing.allocate(Template::Buy).unwrap();
    let sig = Signing { hot: &hot, executor: test_support::executor(), intent_id: alloc.id, provisional: true, shadow: true };
    let first = build_buy(&buy_params(sig, alloc.nonce.unwrap(), alloc.seed, &landing.seeds_used, &curve, &global, &addrs)).unwrap().built;
    landing.commit(&alloc).unwrap();
    BuyWorld { hot, global, curve, addrs, landing, alloc, first }
}

fn targets_for(w: &BuyWorld, template: Template) -> Vec<RelayTarget> {
    relay_targets(
        &["helius_sender_fra".to_string(), "jito_fra".to_string()],
        &BTreeMap::new(),
        Pubkey::new_from_array([0x7A; 32]),
        &Tips { buy: 1_100_000, sell: 1_000_000, jito_sell: 110_000 },
        template,
        w.alloc.id,
        0,
    )
}

#[test]
fn copies_share_intent_nonce_and_seed() {
    let w = buy_world();
    let mut intent = w.landing.intent(&w.alloc, Template::Buy, w.curve.mint, 447_836_528, &w.first);
    let sig = Signing { hot: &w.hot, executor: test_support::executor(), intent_id: w.alloc.id, provisional: true, shadow: true };
    let targets = targets_for(&w, Template::Buy);
    let sender = ShadowSender::new();
    // a second copy on a DIFFERENT lease (the second pool slot): refused, nothing recorded
    let other_lease = NonceLease { account: w.landing.nonces.slots[1].pubkey, value: w.landing.nonces.slots[1].value, synthetic: true };
    let empty = BTreeSet::new();
    let on_other_nonce = build_buy(&buy_params(sig, other_lease, w.alloc.seed, &empty, &w.curve, &w.global, &w.addrs)).unwrap().built;
    let copies = vec![(targets[0].clone(), w.first.clone()), (targets[1].clone(), on_other_nonce)];
    assert_eq!(send_copies(&mut intent, &copies, &sender, SendStamps::at(1), true), Err(CopyMismatch::NonceMismatch { relay: "jito_fra".into() }));
    assert!(sender.is_empty() && intent.copies.is_empty() && intent.state == IntentState::Built);
    // a second copy with a DIFFERENT seed: refused
    let on_other_seed = build_buy(&buy_params(sig, w.alloc.nonce.unwrap(), *b"deadbeef0001", &empty, &w.curve, &w.global, &w.addrs)).unwrap().built;
    let copies = vec![(targets[0].clone(), w.first.clone()), (targets[1].clone(), on_other_seed)];
    assert_eq!(send_copies(&mut intent, &copies, &sender, SendStamps::at(1), true), Err(CopyMismatch::SeedMismatch { relay: "jito_fra".into() }));
    assert!(sender.is_empty() && intent.copies.is_empty());
    // a copy of another template (a different map): refused
    let reclaim = build_reclaim(&sig, &Lifetime::Nonce(w.alloc.nonce.unwrap())).unwrap();
    let copies = vec![(targets[0].clone(), reclaim)];
    assert_eq!(send_copies(&mut intent, &copies, &sender, SendStamps::at(1), true), Err(CopyMismatch::MapMismatch { relay: "helius_sender_fra".into() }));
    // a copy with a different buy size (same map, same nonce, same seed): refused on the Buy role
    let mut p = buy_params(sig, w.alloc.nonce.unwrap(), w.alloc.seed, &empty, &w.curve, &w.global, &w.addrs);
    p.sol_in = 400_000_000;
    let other_size = build_buy(&p).unwrap().built;
    let copies = vec![(targets[0].clone(), w.first.clone()), (targets[1].clone(), other_size)];
    assert_eq!(send_copies(&mut intent, &copies, &sender, SendStamps::at(1), true), Err(CopyMismatch::DataMismatch { relay: "jito_fra".into(), role: Role::Buy }));
    assert!(send_copies(&mut intent, &[], &sender, SendStamps::at(1), true).is_err());
    // a copy whose tip is not the target's (the record would lie): refused
    let mut p = buy_params(sig, w.alloc.nonce.unwrap(), w.alloc.seed, &empty, &w.curve, &w.global, &w.addrs);
    p.tip = crate::templates::Tip { account: Pubkey::new_from_array([0x7B; 32]), lamports: 1_100_000 };
    let other_tip = build_buy(&p).unwrap().built;
    let copies = vec![(targets[0].clone(), w.first.clone()), (targets[1].clone(), other_tip.clone())];
    assert_eq!(send_copies(&mut intent, &copies, &sender, SendStamps::at(1), true), Err(CopyMismatch::TipMismatch { relay: "jito_fra".into() }));
    assert!(sender.is_empty() && intent.copies.is_empty() && intent.state == IntentState::Built);
    // the honest batch: the same transaction with only the tip changed, each copy to ITS relay's account
    let mut accounts = BTreeMap::new();
    accounts.insert("jito_fra".to_string(), vec![Pubkey::new_from_array([0x7B; 32])]);
    let honest = relay_targets(
        &["helius_sender_fra".to_string(), "jito_fra".to_string()],
        &accounts,
        Pubkey::new_from_array([0x7A; 32]),
        &Tips { buy: 1_100_000, sell: 1_000_000, jito_sell: 110_000 },
        Template::Buy,
        w.alloc.id,
        0,
    );
    let copies = vec![(honest[0].clone(), w.first.clone()), (honest[1].clone(), other_tip)];
    let outcomes = send_copies(&mut intent, &copies, &sender, SendStamps::at(7), true).unwrap();
    assert_eq!(outcomes.len(), 2);
    assert_eq!(intent.state, IntentState::Sent);
    assert_eq!(sender.len(), 2);
    assert_eq!(intent.copies[1].tip_account, Pubkey::new_from_array([0x7B; 32]));
    assert!(!intent.copies[1].tip_account_placeholder && intent.copies[0].tip_account_placeholder);
}

#[test]
fn placeholder_tip_refused_outside_shadow() {
    let w = buy_world();
    let mut intent = w.landing.intent(&w.alloc, Template::Buy, w.curve.mint, 447_836_528, &w.first);
    let targets = targets_for(&w, Template::Buy);
    assert!(targets.iter().all(|t| t.placeholder));
    let copies = vec![(targets[0].clone(), w.first.clone())];
    let sender = ShadowSender::new();
    assert_eq!(
        send_copies(&mut intent, &copies, &sender, SendStamps::at(1), false),
        Err(CopyMismatch::PlaceholderTipOutsideShadow { relay: "helius_sender_fra".into() })
    );
    assert!(sender.is_empty() && intent.copies.is_empty() && intent.state == IntentState::Built);
    // a configured tip account is not a placeholder: the batch passes the tip check
    let mut accounts = BTreeMap::new();
    accounts.insert("helius_sender_fra".to_string(), vec![Pubkey::new_from_array([0x7A; 32])]);
    let real = relay_targets(&["helius_sender_fra".to_string()], &accounts, Pubkey::new_from_array([0x7A; 32]), &Tips { buy: 1_100_000, sell: 1, jito_sell: 1 }, Template::Buy, w.alloc.id, 0);
    assert!(!real[0].placeholder);
    let copies = vec![(real[0].clone(), w.first.clone())];
    assert!(send_copies(&mut intent, &copies, &sender, SendStamps::at(1), false).is_ok());
}

#[test]
fn a_live_nonce_pool_reads_and_observes_chain_values() {
    // an 80-byte Current/Initialized nonce state: version 1, state 1, authority, value, fee
    let auth = Pubkey::new_from_array([0xA1; 32]);
    let mut data = vec![0u8; 80];
    data[0..4].copy_from_slice(&1u32.to_le_bytes());
    data[4..8].copy_from_slice(&1u32.to_le_bytes());
    data[8..40].copy_from_slice(auth.as_ref());
    data[40..72].copy_from_slice(&[0x5A; 32]);
    assert_eq!(nonce_value_from_account(&data), Some([0x5A; 32]));
    assert_eq!(nonce_authority_from_account(&data), Some(auth));
    // uninitialised (state 0) and legacy (version 0) are refused, as is a short buffer
    let mut un = data.clone();
    un[4..8].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(nonce_value_from_account(&un), None);
    let mut legacy = data.clone();
    legacy[0..4].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(nonce_value_from_account(&legacy), None);
    assert_eq!(nonce_value_from_account(&data[..79]), None);

    let n0 = Pubkey::new_from_array([1; 32]);
    let n1 = Pubkey::new_from_array([2; 32]);
    let mut pool = NoncePool::live(vec![(n0, [0x5A; 32]), (n1, [0x5B; 32])], 7);
    assert_eq!(pool.slots.len(), 2);
    assert!(pool.slots.iter().all(|s| !s.synthetic && s.state == NonceState::Free));
    // a lease takes the stored value; a synthetic advance (no value) is refused on a live slot
    let lease = pool.lease(11).unwrap();
    assert_eq!(lease.value, [0x5A; 32]);
    assert_eq!(pool.advance(&n0, None), None, "a live nonce only moves to a value the chain reported");
    assert_eq!(pool.slot_of(&n0).unwrap().state, NonceState::InFlight(11));
    // the chain reports a new value: observe() records it without touching the state
    assert_eq!(pool.observe(&n0, [0x5C; 32], 100, NonceSeen::Stream), Observed::Changed([0x5A; 32]));
    assert_eq!(pool.observe(&n0, [0x5C; 32], 100, NonceSeen::Read), Observed::Same);
    assert_eq!(pool.slot_of(&n0).unwrap().state, NonceState::InFlight(11));
    // review F3 (2026-10-03): ordered by slot — an older observation, or a read at the slot of
    // the value held (a node that has not replayed the write yet), never rolls the value back
    assert_eq!(pool.observe(&n0, [0x5A; 32], 99, NonceSeen::Stream), Observed::Stale);
    assert_eq!(pool.observe(&n0, [0x5A; 32], 100, NonceSeen::Read), Observed::Stale);
    assert_eq!(pool.slot_of(&n0).unwrap().value, [0x5C; 32]);
    // the verdict frees it with that value
    assert_eq!(pool.advance(&n0, Some([0x5C; 32])), Some([0x5C; 32]));
    assert_eq!(pool.slot_of(&n0).unwrap().state, NonceState::Free);
    // review F3: the next lease takes the slot that came back LONGEST ago — n1, free since the
    // start — not n0, just freed (whose late read may still be on its way); then n0 with its NEW
    // value; then none.  (Until 2026-10-03 this asserted the first free slot, n0, again.)
    assert_eq!(pool.lease(12).unwrap().account, n1);
    let again = pool.lease(13).unwrap();
    assert_eq!((again.account, again.value), (n0, [0x5C; 32]));
    assert!(pool.lease(14).is_none());
}

/// Step 3A (2026-09-30): the copy record carries the hand-off stamp AND the trigger's receive
/// stamp, so receive→send is on the record; the shadow record's `mono_ns` is the hand-off.
/// A record written before the field existed still parses (`#[serde(default)]`).
#[test]
fn send_copies_stamps_the_send_not_the_trigger() {
    let hot = test_support::hot();
    let sig = Signing { hot: &hot, executor: test_support::executor(), intent_id: 0, provisional: true, shadow: true };
    let lease = test_support::nonce_lease(&hot.pubkey());
    let built = build_reclaim(&sig, &Lifetime::Nonce(lease)).unwrap();
    let mut l = Landing::new(hot.pubkey(), 1, 0, BTreeSet::new(), NoncePool::synthetic(&hot.pubkey(), 1, 1).unwrap());
    assert!(l.nonces.set_state(&lease.account, NonceState::InFlight(0)));
    let alloc = l.allocate_reclaim(lease).unwrap();
    let mut intent = l.intent(&alloc, Template::Reclaim, Pubkey::new_from_array([3; 32]), 100, &built);
    let targets = relay_targets(&["helius_sender_fra".to_string()], &BTreeMap::new(), Pubkey::new_from_array([0x7A; 32]), &Tips { buy: 1, sell: 1, jito_sell: 1 }, Template::Reclaim, alloc.id, 0);
    let copies: Vec<(RelayTarget, Built)> = targets.into_iter().map(|t| (t, built.clone())).collect();
    let sender = ShadowSender::new();
    let stamps = SendStamps { trigger_recv_mono_ns: 5_000, send_mono_ns: 9_000 };
    send_copies(&mut intent, &copies, &sender, stamps, true).unwrap();
    let c = &intent.copies[0];
    assert_eq!((c.sent_mono_ns, c.trigger_recv_mono_ns), (9_000, 5_000));
    assert!(c.sent_mono_ns > c.trigger_recv_mono_ns, "the send is after the trigger");
    assert_eq!(sender.drain()[0].mono_ns, 9_000, "the shadow record's stamp is the hand-off");
    assert_eq!(SendStamps::at(7), SendStamps { trigger_recv_mono_ns: 0, send_mono_ns: 7 });
    // a copy record from before 2026-09-30 (no `trigger_recv_mono_ns`) still parses
    let mut v = serde_json::to_value(c).unwrap();
    assert!(v.as_object_mut().unwrap().remove("trigger_recv_mono_ns").is_some());
    let old: CopyRecord = serde_json::from_value(v).unwrap();
    assert_eq!((old.sent_mono_ns, old.trigger_recv_mono_ns), (9_000, 0));
}

/// Two copies of one intent that sign the same bytes — the same tip account, tip and priority
/// under one nonce, as the shipped config's identical regional tip lists would give a leader
/// copy outside fra without `burst_targets`' rotation — are ONE transaction under two lane
/// names (2026-09-30 review): the batch is refused, nothing is sent or recorded, and the second
/// lane is named.  Two copies that differ only in the tip account pass.
#[test]
fn a_batch_with_two_copies_of_one_signature_is_refused() {
    let w = buy_world();
    let sig = Signing { hot: &w.hot, executor: test_support::executor(), intent_id: w.alloc.id, provisional: true, shadow: true };
    let empty = BTreeSet::new();
    let p = buy_params(sig, w.alloc.nonce.unwrap(), w.alloc.seed, &empty, &w.curve, &w.global, &w.addrs);
    let (a, b) = (Pubkey::new_from_array([0x71; 32]), Pubkey::new_from_array([0x72; 32]));
    let fees = |account: Pubkey| CopyFees { priority_fee_lamports: 1_800_000, tip: Some(crate::templates::Tip { account, lamports: 1_100_000 }) };
    let built = build_buy_copies(&p, &[fees(a), fees(a), fees(b)]).unwrap();
    assert_eq!(built[0].built.tx.signatures.first(), built[1].built.tx.signatures.first(), "the same bytes sign the same: ed25519 is deterministic");
    assert_ne!(built[0].built.tx.signatures.first(), built[2].built.tx.signatures.first());
    let target = |lane: &str, account: Pubkey| RelayTarget { relay: lane.into(), path: lane.into(), region: "fra".into(), tip_account: account, tip_lamports: 1_100_000, priority_fee_lamports: 1_800_000, placeholder: false, tipless: false };
    let mut intent = w.landing.intent(&w.alloc, Template::Buy, w.curve.mint, 447_836_528, &built[0].built);
    let sender = ShadowSender::new();
    let copies = vec![(target("helius_sender_fra", a), built[0].built.clone()), (target("helius_sender_tyo", a), built[1].built.clone())];
    assert_eq!(send_copies(&mut intent, &copies, &sender, SendStamps::at(1), true), Err(CopyMismatch::DuplicateSignature { relay: "helius_sender_tyo".into() }));
    assert!(sender.is_empty() && intent.copies.is_empty() && intent.state == IntentState::Built);
    let copies = vec![(target("helius_sender_fra", a), built[0].built.clone()), (target("helius_sender_tyo", b), built[2].built.clone())];
    assert_eq!(send_copies(&mut intent, &copies, &sender, SendStamps::at(1), true).unwrap().len(), 2, "another tip account: two signatures, two copies");
    assert_eq!(intent.copies.iter().map(|c| c.sig).collect::<BTreeSet<[u8; 64]>>().len(), 2);
}

/// 2026-10-02 (DECISIONS 88): the copies of one intent may go in two batches (`runtime/build.rs`,
/// `landing.burst_first_batch`).  `BuyCopyBuilder` signs the batches separately and yields the
/// bytes one `build_buy_copies` would; the second batch is checked against the first — a copy
/// whose signature the first batch already sent is refused by lane name and nothing of the second
/// batch is sent — and a second batch of fresh signatures joins the intent's copies in order; a
/// signer other than the payer the copies were compiled for is refused.
#[test]
fn a_second_batch_of_the_same_intent_is_checked_against_the_first() {
    let w = buy_world();
    let sig = Signing { hot: &w.hot, executor: test_support::executor(), intent_id: w.alloc.id, provisional: true, shadow: true };
    let empty = BTreeSet::new();
    let p = buy_params(sig, w.alloc.nonce.unwrap(), w.alloc.seed, &empty, &w.curve, &w.global, &w.addrs);
    let accounts: Vec<Pubkey> = (1u8..=3).map(|b| Pubkey::new_from_array([0x80 + b; 32])).collect();
    let fees = |i: usize| CopyFees { priority_fee_lamports: 1_800_000, tip: Some(crate::templates::Tip { account: accounts[i], lamports: 1_100_000 }) };
    let builder = BuyCopyBuilder::new(&p).unwrap();
    let first = builder.build(&w.hot, &[fees(0), fees(1)]).unwrap();
    let second = builder.build(&w.hot, &[fees(2), fees(0)]).unwrap();
    let all = build_buy_copies(&p, &[fees(0), fees(1), fees(2), fees(0)]).unwrap();
    assert_eq!(first.iter().chain(second.iter()).map(|b| b.built.wire.clone()).collect::<Vec<_>>(), all.iter().map(|b| b.built.wire.clone()).collect::<Vec<_>>(), "batched signing yields the bytes of one build");
    let target = |lane: &str, i: usize| RelayTarget { relay: lane.into(), path: lane.into(), region: "fra".into(), tip_account: accounts[i], tip_lamports: 1_100_000, priority_fee_lamports: 1_800_000, placeholder: false, tipless: false };
    let mut intent = w.landing.intent(&w.alloc, Template::Buy, w.curve.mint, 447_836_528, &first[0].built);
    let sender = ShadowSender::new();
    let batch1 = vec![(target("node1_fra", 0), first[0].built.clone()), (target("helius_sender_fra", 1), first[1].built.clone())];
    assert_eq!(send_copies(&mut intent, &batch1, &sender, SendStamps::at(1), true).unwrap().len(), 2);
    assert_eq!((sender.len(), intent.copies.len()), (2, 2));
    assert!(intent.state == IntentState::Sent);
    // the second batch repeats the first batch's first copy (same account, tip and priority = the
    // same bytes): refused by the lane that repeats it, nothing of the batch sent or recorded
    let bad = vec![(target("helius_sender_tyo", 2), second[0].built.clone()), (target("helius_sender_ams", 0), second[1].built.clone())];
    assert_eq!(send_copies(&mut intent, &bad, &sender, SendStamps::at(2), true), Err(CopyMismatch::DuplicateSignature { relay: "helius_sender_ams".into() }));
    assert_eq!((sender.len(), intent.copies.len()), (2, 2), "the refused second batch sent and recorded nothing; the first stands");
    // a second batch of fresh signatures joins the intent in order
    let good = vec![(target("helius_sender_tyo", 2), second[0].built.clone())];
    assert_eq!(send_copies(&mut intent, &good, &sender, SendStamps::at(3), true).unwrap().len(), 1);
    assert_eq!(intent.copies.iter().map(|c| c.relay.as_str()).collect::<Vec<_>>(), vec!["node1_fra", "helius_sender_fra", "helius_sender_tyo"]);
    assert_eq!(intent.copies.iter().map(|c| c.sig).collect::<BTreeSet<[u8; 64]>>().len(), 3);
    assert_eq!(sender.drain().len(), 3);
    let other = crate::landing::shadow_keypair(&[0x33; 32]);
    assert!(matches!(builder.build(&other, &[fees(0)]), Err(TemplateError::Sign(_))), "another signer than the payer is refused");
}

/// Step 3A part 3 (2026-09-30, `burst.rs`): six copies of one intent — six paths, six distinct
/// signatures, ONE nonce value, ONE seed — each with its own priority (its own
/// `SetComputeUnitPrice`) and its tip, the last with no tip instruction at all; `check_copy`
/// accepts a copy whose priority is its target's and refuses one whose priority is not, a tipped
/// copy against a tipless target, and a tipless copy against a tipped one.
#[test]
fn six_burst_copies_share_the_nonce_and_seed_and_carry_their_own_fees() {
    let w = buy_world();
    let sig = Signing { hot: &w.hot, executor: test_support::executor(), intent_id: w.alloc.id, provisional: true, shadow: true };
    let empty = BTreeSet::new();
    let p = buy_params(sig, w.alloc.nonce.unwrap(), w.alloc.seed, &empty, &w.curve, &w.global, &w.addrs);
    let accounts: Vec<Pubkey> = (1u8..=5).map(|b| Pubkey::new_from_array([0x70 + b; 32])).collect();
    // (tip, priority, tip account index): node1, Sender leader, SWQoS, the bundle at 0 priority, Sender fra, plain tipless
    let fees: [(u64, u64, Option<usize>); 6] = [(1_100_000, 1_800_000, Some(0)), (1_100_000, 1_800_000, Some(1)), (5_000, 1_800_000, Some(2)), (1_100_000, 0, Some(3)), (1_100_000, 1_800_000, Some(4)), (0, 1_800_000, None)];
    let copy_fees: Vec<CopyFees> = fees.iter().map(|(tip, prio, acc)| CopyFees { priority_fee_lamports: *prio, tip: acc.map(|i| crate::templates::Tip { account: accounts[i], lamports: *tip }) }).collect();
    let built = build_buy_copies(&p, &copy_fees).unwrap();
    assert_eq!(built.len(), 6);
    let targets: Vec<RelayTarget> = fees
        .iter()
        .enumerate()
        .map(|(i, (tip, prio, acc))| RelayTarget {
            relay: format!("lane{i}"),
            path: format!("path{i}"),
            region: "fra".into(),
            tip_account: acc.map(|a| accounts[a]).unwrap_or_default(),
            tip_lamports: *tip,
            priority_fee_lamports: *prio,
            placeholder: false,
            tipless: acc.is_none(),
        })
        .collect();
    // the intent's record is the FIRST copy's (a tipped one, by the table's rule)
    let mut intent = w.landing.intent(&w.alloc, Template::Buy, w.curve.mint, 447_836_528, &built[0].built);
    let copies: Vec<(RelayTarget, Built)> = targets.iter().cloned().zip(built.iter().map(|b| b.built.clone())).collect();
    let sender = ShadowSender::new();
    let outcomes = send_copies(&mut intent, &copies, &sender, SendStamps::at(9), true).unwrap();
    assert_eq!(outcomes.len(), 6);
    assert_eq!(intent.state, IntentState::Sent);
    let sigs: BTreeSet<[u8; 64]> = intent.copies.iter().map(|c| c.sig).collect();
    assert_eq!(sigs.len(), 6, "six distinct signatures");
    let nonce = solana_hash::Hash::new_from_array(w.alloc.nonce.unwrap().value);
    assert!(built.iter().all(|b| *b.built.tx.message.recent_blockhash() == nonce), "one nonce value on every copy");
    let seed = |b: &Built| b.record.data_by_role.iter().find(|(r, _)| *r == Role::CreateSeed).map(|(_, d)| create_seed_bytes(d).unwrap().to_vec()).unwrap();
    assert!(built.iter().all(|b| seed(&b.built) == w.alloc.seed.to_vec()), "one seed on every copy");
    // the copies differ in their CuPrice data where the priority differs; the tipless one has no Tip role
    let price = |b: &Built| b.record.data_by_role.iter().find(|(r, _)| *r == Role::CuPrice).map(|(_, d)| d.clone()).unwrap();
    assert_eq!(price(&built[0].built), price(&built[1].built));
    assert_ne!(price(&built[0].built), price(&built[3].built), "the bundle copy bids 0 priority");
    assert!(built[5].built.record.map.index_of(Role::Tip).is_none() && built[0].built.record.map.index_of(Role::Tip).is_some());
    assert_eq!(built[5].built.record.map.roles.len(), built[0].built.record.map.roles.len() - 1);
    assert!(built[5].built.wire.len() < built[0].built.wire.len(), "no tip instruction: fewer bytes");
    // the records carry the path, the region and the priority — the shadow records too
    assert_eq!(intent.copies[3].priority_fee_lamports, 0);
    assert_eq!((intent.copies[5].path.as_str(), intent.copies[5].tip_lamports, intent.copies[5].priority_fee_lamports), ("path5", 0, 1_800_000));
    let recs = sender.drain();
    assert_eq!((recs[2].priority_fee_lamports, recs[2].region.as_str(), recs[2].path.as_str()), (1_800_000, "fra", "path2"));
    // a copy whose priority is NOT its target's: refused, nothing recorded
    let mut intent2 = w.landing.intent(&w.alloc, Template::Buy, w.curve.mint, 447_836_528, &built[0].built);
    let mut wrong = targets[3].clone();
    wrong.priority_fee_lamports = 1_800_000;
    let copies = vec![(targets[0].clone(), built[0].built.clone()), (wrong, built[3].built.clone())];
    assert_eq!(send_copies(&mut intent2, &copies, &sender, SendStamps::at(1), true), Err(CopyMismatch::PriorityMismatch { relay: "lane3".into() }));
    assert!(sender.is_empty() && intent2.copies.is_empty());
    // a tipped copy against a tipless target
    let mut tipless_target = targets[0].clone();
    tipless_target.tipless = true;
    tipless_target.tip_lamports = 0;
    assert_eq!(send_copies(&mut intent2, &[(tipless_target, built[0].built.clone())], &sender, SendStamps::at(1), true), Err(CopyMismatch::TipMismatch { relay: "lane0".into() }));
    // a tipless copy against a tipped target: its map is not the intent's
    let mut tipped_target = targets[5].clone();
    tipped_target.tipless = false;
    tipped_target.tip_lamports = 1;
    let copies = vec![(targets[0].clone(), built[0].built.clone()), (tipped_target, built[5].built.clone())];
    assert_eq!(send_copies(&mut intent2, &copies, &sender, SendStamps::at(1), true), Err(CopyMismatch::MapMismatch { relay: "lane5".into() }));
    assert!(sender.is_empty() && intent2.copies.is_empty() && intent2.state == IntentState::Built);
}

/// A copy record and a shadow record written before 2026-09-30 (no `path`, `region`,
/// `priority_fee_lamports`) still parse, with the fields empty / 0.
/// Step 3B: v1 copies are SENT now.  Every copy of one intent carries its own priority in the
/// message config (no `SetComputeUnitPrice` to read), the CU and loaded-data limits set, one
/// nonce and one seed; a copy whose config fee is not its target's is refused
/// (`PriorityMismatch`), so the record never lies about what a v1 copy bids.
#[test]
fn v1_burst_copies_carry_their_own_priority_in_the_config() {
    let w = buy_world();
    let sig = Signing { hot: &w.hot, executor: test_support::executor(), intent_id: w.alloc.id, provisional: true, shadow: true };
    let empty = BTreeSet::new();
    let mut p = buy_params(sig, w.alloc.nonce.unwrap(), w.alloc.seed, &empty, &w.curve, &w.global, &w.addrs);
    p.envelope = EnvelopeKind::V1;
    p.v1 = V1Config { loaded_accounts_data_size_limit: Some(12_943_360) };
    let accounts: Vec<Pubkey> = (1u8..=3).map(|b| Pubkey::new_from_array([0x70 + b; 32])).collect();
    let fees: [(u64, u64, Option<usize>); 3] = [(1_100_000, 1_800_000, Some(0)), (1_100_000, 0, Some(1)), (0, 2_160_000, None)];
    let copy_fees: Vec<CopyFees> = fees.iter().map(|(tip, prio, acc)| CopyFees { priority_fee_lamports: *prio, tip: acc.map(|i| crate::templates::Tip { account: accounts[i], lamports: *tip }) }).collect();
    let built = build_buy_copies(&p, &copy_fees).unwrap();
    assert_eq!(built.len(), 3);
    for (b, (_, prio, _)) in built.iter().zip(fees.iter()) {
        assert_eq!(b.built.unsigned[0], 0x81, "every copy is v1");
        let cfg = b.built.v1_config().expect("config");
        assert_eq!((cfg.compute_unit_limit, cfg.priority_fee, cfg.loaded_accounts_data_size_limit), (Some(105_000), Some(*prio), Some(12_943_360)));
        assert!(b.built.record.map.index_of(crate::templates::Role::CuPrice).is_none(), "no ComputeBudget instruction on a v1 copy");
    }
    let targets: Vec<RelayTarget> = fees
        .iter()
        .enumerate()
        .map(|(i, (tip, prio, acc))| RelayTarget {
            relay: format!("lane{i}"),
            path: format!("path{i}"),
            region: "fra".into(),
            tip_account: acc.map(|a| accounts[a]).unwrap_or_default(),
            tip_lamports: *tip,
            priority_fee_lamports: *prio,
            placeholder: false,
            tipless: acc.is_none(),
        })
        .collect();
    let mut intent = w.landing.intent(&w.alloc, Template::Buy, w.curve.mint, 447_836_528, &built[0].built);
    let copies: Vec<(RelayTarget, Built)> = targets.iter().cloned().zip(built.iter().map(|b| b.built.clone())).collect();
    let sender = ShadowSender::new();
    let outcomes = send_copies(&mut intent, &copies, &sender, SendStamps::at(9), true).unwrap();
    assert_eq!(outcomes.len(), 3);
    let sigs: BTreeSet<[u8; 64]> = intent.copies.iter().map(|c| c.sig).collect();
    assert_eq!(sigs.len(), 3, "three distinct signatures under one nonce");
    assert_eq!(intent.copies.iter().map(|c| c.priority_fee_lamports).collect::<Vec<_>>(), vec![1_800_000, 0, 2_160_000]);
    // a target that claims another fee than the copy's config carries is refused
    let mut wrong = targets.clone();
    wrong[2].priority_fee_lamports = 1_800_000;
    let copies2: Vec<(RelayTarget, Built)> = wrong.iter().cloned().zip(built.iter().map(|b| b.built.clone())).collect();
    let mut intent2 = w.landing.intent(&w.alloc, Template::Buy, w.curve.mint, 447_836_528, &built[0].built);
    assert_eq!(send_copies(&mut intent2, &copies2, &sender, SendStamps::at(1), true), Err(CopyMismatch::PriorityMismatch { relay: "lane2".into() }));
}

#[test]
fn old_intent_lines_without_path_still_parse() {
    let c = CopyRecord {
        relay: "jito_fra".into(),
        sig: [9u8; 64],
        tip_account: Pubkey::new_from_array([2; 32]),
        tip_lamports: 1_100_000,
        sent_mono_ns: 5,
        trigger_recv_mono_ns: 1,
        unsigned_hash: [3u8; 32],
        bytes_len: 1_100,
        tip_account_placeholder: true,
        path: "jito_bundle".into(),
        region: "fra".into(),
        priority_fee_lamports: 7,
    };
    let mut v = serde_json::to_value(&c).unwrap();
    for k in ["path", "region", "priority_fee_lamports"] {
        assert!(v.as_object_mut().unwrap().remove(k).is_some());
    }
    let old: CopyRecord = serde_json::from_value(v).unwrap();
    assert_eq!((old.path.as_str(), old.region.as_str(), old.priority_fee_lamports), ("", "", 0));
    assert_eq!((old.relay.as_str(), old.tip_lamports, old.sig), ("jito_fra", 1_100_000, [9u8; 64]));
    let r = ShadowSendRecord { intent_id: 1, relay: "x".into(), sig: [1u8; 64], tip_account: Pubkey::default(), tip_lamports: 0, tip_account_placeholder: false, bytes_len: 1, unsigned_hash: [0u8; 32], mono_ns: 2, path: "p".into(), region: "fra".into(), priority_fee_lamports: 3 };
    let mut v = serde_json::to_value(&r).unwrap();
    for k in ["path", "region", "priority_fee_lamports"] {
        assert!(v.as_object_mut().unwrap().remove(k).is_some());
    }
    let old: ShadowSendRecord = serde_json::from_value(v).unwrap();
    assert_eq!((old.path.as_str(), old.region.as_str(), old.priority_fee_lamports, old.mono_ns), ("", "", 0, 2));
}
