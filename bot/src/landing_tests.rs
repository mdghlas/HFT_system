//! Unit tests of `landing.rs` (bot/SPEC.md §10.3, §10.6): the throw-away key, seeds, the synthetic
//! nonce pool, the intent factory (`allocate → build → commit`), `send_copies` and the shadow sender.

use super::*;
use crate::templates::{build_buy, build_reclaim, test_support, Budget, BuyParams, CurveCtx, GuardArgs, Recipients, Refusal, Signing, V1Config};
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
) -> BuyParams<'a> {
    BuyParams {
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
    let mut l = Landing::new(hot.pubkey(), 1, 0, BTreeSet::new(), NoncePool::synthetic(&hot.pubkey(), 2, 1).unwrap());
    let alloc = l.allocate(Template::Buy).unwrap();
    let sig = Signing { hot: &hot, executor: test_support::executor(), intent_id: alloc.id, provisional: true, shadow: true };
    let first = build_buy(&buy_params(sig, alloc.nonce.unwrap(), alloc.seed, &l.seeds_used, &curve, &global)).expect("the documented flow builds");
    assert_eq!(l.commit(&alloc), Ok(()));
    // the intent carries the allocation's nonce and seed; the record is the first copy's
    let intent = l.intent(&alloc, Template::Buy, curve.mint, 447_836_528, &first.built);
    assert_eq!(intent.nonce, alloc.nonce);
    assert_eq!(intent.seed, alloc.seed);
    // the same seed again (a second build after the commit) is refused by the builder
    let again = build_buy(&buy_params(sig, alloc.nonce.unwrap(), alloc.seed, &l.seeds_used, &curve, &global));
    assert_eq!(again.unwrap_err(), Refusal::SeedReused.into());
    // and a new allocation derives a new seed that builds
    let next = l.allocate(Template::Buy).unwrap();
    assert_ne!(next.seed, alloc.seed);
    assert!(build_buy(&buy_params(sig, next.nonce.unwrap(), next.seed, &l.seeds_used, &curve, &global)).is_ok());
}

#[test]
fn copies_one_per_relay() {
    let tips = Tips { buy: 1_100_000, sell: 1_000_000, jito_sell: 110_000 };
    let relays = vec!["helius_sender_fra".to_string(), "jito_fra".to_string()];
    let placeholder = Pubkey::new_from_array([0x7A; 32]);
    let t = relay_targets(&relays, &BTreeMap::new(), placeholder, &tips, Template::Buy, 3);
    assert_eq!(t.len(), 2);
    assert!(t.iter().all(|x| x.placeholder && x.tip_account == placeholder));
    assert_eq!(t[0].tip_lamports, 1_100_000);
    assert_eq!(t[1].tip_lamports, 1_100_000);
    let s = relay_targets(&relays, &BTreeMap::new(), placeholder, &tips, Template::Sell, 3);
    assert_eq!((s[0].tip_lamports, s[1].tip_lamports), (1_000_000, 110_000), "jito sell tip");
    assert_eq!(relay_targets(&relays, &BTreeMap::new(), placeholder, &tips, Template::Reclaim, 3)[0].tip_lamports, 0);
    // a configured list rotates by intent id
    let mut accounts = BTreeMap::new();
    accounts.insert("jito_fra".to_string(), vec![Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32])]);
    let r = relay_targets(&relays, &accounts, placeholder, &tips, Template::Buy, 3);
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
    );
    let copies: Vec<(RelayTarget, Built)> = targets.into_iter().map(|t| (t, built.clone())).collect();
    let sender = ShadowSender::new();
    let outcomes = send_copies(&mut intent, &copies, &sender, 12_345, true).unwrap();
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
    // in tests/no_relay_strings.rs); this type holds only a Mutex<Vec<_>>.
    assert!(!crate::live_feature());
}

/// A BUY intent with its first copy, plus the world it was built in.
struct BuyWorld {
    hot: solana_keypair::Keypair,
    global: Global,
    curve: CurveCtx,
    landing: Landing,
    alloc: Allocation,
    first: Built,
}

fn buy_world() -> BuyWorld {
    let hot = test_support::hot();
    let (global, curve) = (test_support::test_support_global(), test_support::curve_ctx_dvl2());
    let mut landing = Landing::new(hot.pubkey(), 1, 0, BTreeSet::new(), NoncePool::synthetic(&hot.pubkey(), 2, 1).unwrap());
    let alloc = landing.allocate(Template::Buy).unwrap();
    let sig = Signing { hot: &hot, executor: test_support::executor(), intent_id: alloc.id, provisional: true, shadow: true };
    let first = build_buy(&buy_params(sig, alloc.nonce.unwrap(), alloc.seed, &landing.seeds_used, &curve, &global)).unwrap().built;
    landing.commit(&alloc).unwrap();
    BuyWorld { hot, global, curve, landing, alloc, first }
}

fn targets_for(w: &BuyWorld, template: Template) -> Vec<RelayTarget> {
    relay_targets(
        &["helius_sender_fra".to_string(), "jito_fra".to_string()],
        &BTreeMap::new(),
        Pubkey::new_from_array([0x7A; 32]),
        &Tips { buy: 1_100_000, sell: 1_000_000, jito_sell: 110_000 },
        template,
        w.alloc.id,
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
    let on_other_nonce = build_buy(&buy_params(sig, other_lease, w.alloc.seed, &empty, &w.curve, &w.global)).unwrap().built;
    let copies = vec![(targets[0].clone(), w.first.clone()), (targets[1].clone(), on_other_nonce)];
    assert_eq!(send_copies(&mut intent, &copies, &sender, 1, true), Err(CopyMismatch::NonceMismatch { relay: "jito_fra".into() }));
    assert!(sender.is_empty() && intent.copies.is_empty() && intent.state == IntentState::Built);
    // a second copy with a DIFFERENT seed: refused
    let on_other_seed = build_buy(&buy_params(sig, w.alloc.nonce.unwrap(), *b"deadbeef0001", &empty, &w.curve, &w.global)).unwrap().built;
    let copies = vec![(targets[0].clone(), w.first.clone()), (targets[1].clone(), on_other_seed)];
    assert_eq!(send_copies(&mut intent, &copies, &sender, 1, true), Err(CopyMismatch::SeedMismatch { relay: "jito_fra".into() }));
    assert!(sender.is_empty() && intent.copies.is_empty());
    // a copy of another template (a different map): refused
    let reclaim = build_reclaim(&sig, &Lifetime::Nonce(w.alloc.nonce.unwrap())).unwrap();
    let copies = vec![(targets[0].clone(), reclaim)];
    assert_eq!(send_copies(&mut intent, &copies, &sender, 1, true), Err(CopyMismatch::MapMismatch { relay: "helius_sender_fra".into() }));
    // a copy with a different buy size (same map, same nonce, same seed): refused on the Buy role
    let mut p = buy_params(sig, w.alloc.nonce.unwrap(), w.alloc.seed, &empty, &w.curve, &w.global);
    p.sol_in = 400_000_000;
    let other_size = build_buy(&p).unwrap().built;
    let copies = vec![(targets[0].clone(), w.first.clone()), (targets[1].clone(), other_size)];
    assert_eq!(send_copies(&mut intent, &copies, &sender, 1, true), Err(CopyMismatch::DataMismatch { relay: "jito_fra".into(), role: Role::Buy }));
    assert!(send_copies(&mut intent, &[], &sender, 1, true).is_err());
    // a copy whose tip is not the target's (the record would lie): refused
    let mut p = buy_params(sig, w.alloc.nonce.unwrap(), w.alloc.seed, &empty, &w.curve, &w.global);
    p.tip = crate::templates::Tip { account: Pubkey::new_from_array([0x7B; 32]), lamports: 1_100_000 };
    let other_tip = build_buy(&p).unwrap().built;
    let copies = vec![(targets[0].clone(), w.first.clone()), (targets[1].clone(), other_tip.clone())];
    assert_eq!(send_copies(&mut intent, &copies, &sender, 1, true), Err(CopyMismatch::TipMismatch { relay: "jito_fra".into() }));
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
    );
    let copies = vec![(honest[0].clone(), w.first.clone()), (honest[1].clone(), other_tip)];
    let outcomes = send_copies(&mut intent, &copies, &sender, 7, true).unwrap();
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
        send_copies(&mut intent, &copies, &sender, 1, false),
        Err(CopyMismatch::PlaceholderTipOutsideShadow { relay: "helius_sender_fra".into() })
    );
    assert!(sender.is_empty() && intent.copies.is_empty() && intent.state == IntentState::Built);
    // a configured tip account is not a placeholder: the batch passes the tip check
    let mut accounts = BTreeMap::new();
    accounts.insert("helius_sender_fra".to_string(), vec![Pubkey::new_from_array([0x7A; 32])]);
    let real = relay_targets(&["helius_sender_fra".to_string()], &accounts, Pubkey::new_from_array([0x7A; 32]), &Tips { buy: 1_100_000, sell: 1, jito_sell: 1 }, Template::Buy, w.alloc.id);
    assert!(!real[0].placeholder);
    let copies = vec![(real[0].clone(), w.first.clone())];
    assert!(send_copies(&mut intent, &copies, &sender, 1, false).is_ok());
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
    assert_eq!(pool.observe(&n0, [0x5C; 32]), Some([0x5A; 32]));
    assert_eq!(pool.observe(&n0, [0x5C; 32]), None);
    assert_eq!(pool.slot_of(&n0).unwrap().state, NonceState::InFlight(11));
    // the verdict frees it with that value
    assert_eq!(pool.advance(&n0, Some([0x5C; 32])), Some([0x5C; 32]));
    assert_eq!(pool.slot_of(&n0).unwrap().state, NonceState::Free);
    // the first free slot is n0 again, carrying its NEW value; then n1; then none
    let again = pool.lease(12).unwrap();
    assert_eq!((again.account, again.value), (n0, [0x5C; 32]));
    assert_eq!(pool.lease(13).unwrap().account, n1);
    assert!(pool.lease(14).is_none());
}
