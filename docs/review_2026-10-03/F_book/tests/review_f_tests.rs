// Reviewer F (position book, exits, recovery), 2026-10-03.
//
// WHERE: append to the end of `bot/src/runtime/tests.rs` (it uses that file's private helpers:
// `live_runtime_with_a_position`, `seed_coin`, `a_list`, `a_trigger`, `pk`, `wire`, `PumpEvent`).
// RUN (on the box, by the lead): `cargo test --features laserstream --lib review_f_`
//
// Every test below asserts the CORRECT behaviour and is expected to FAIL on the current tree;
// each names the finding id of docs/review_2026-10-03/F_book/findings.json it reproduces.

fn review_f_nonce_data(authority: Pubkey, value: [u8; 32]) -> Vec<u8> {
    // NonceVersions::Current(State::Initialized(Data { authority, durable_nonce, fee_calculator }))
    let mut d = vec![0u8; 80];
    d[0..4].copy_from_slice(&1u32.to_le_bytes());
    d[4..8].copy_from_slice(&1u32.to_le_bytes());
    d[8..40].copy_from_slice(authority.as_ref());
    d[40..72].copy_from_slice(&value);
    d
}

fn review_f_account_reply(data: &[u8], slot: u64) -> serde_json::Value {
    serde_json::json!({"result": {"context": {"slot": slot}, "value": {"data": [base64_of(data), "base64"], "owner": "11111111111111111111111111111111", "lamports": 1_447_680}}})
}

/// A second acting trigger on a fresh coin (mint pk(2)), after the fixture's position A.
fn review_f_second_buy(rt: &mut Runtime, reads: &std::sync::mpsc::Receiver<crate::streams::rpc::RpcMethod>, slot: u64) -> crate::runtime::SentIntent {
    let mint2 = pk(2);
    seed_coin(rt, mint2, slot - 2);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    let mut t = a_trigger(mint2, lead, slot, 2_000_000_000);
    t.sig = [8u8; 64];
    assert!(rt.on_trigger(&t, &list, slot, 0, "sig2").is_act(), "setup: the second trigger acts");
    while reads.try_recv().is_ok() {}
    rt.live.sent.iter().find(|s| matches!(&s.kind, crate::runtime::SentKind::Buy(b) if b.mint == mint2)).cloned().expect("buy B")
}

/// F1: a BUY the close-out found LANDED (nonce moved, a status names the copy) whose fill fetch
/// fails once (a transport error / 429 the reader records, or a `null` from the `confirmed`
/// getTransaction) is never fetched again: the intent sits in `live.sent` for ever, its tokens are
/// never sold, its nonce stays in flight, the orphan sweep skips its seeded account (in flight),
/// and with `max_open_positions = 1` (config.burst.json) no other buy is ever taken.
#[test]
fn review_f_a_failed_fill_fetch_after_a_landed_status_is_asked_again() {
    use solana_signer::Signer;
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f1-fetch");
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    let n = b.nonce.expect("B holds a nonce");
    // the own-tx frame of B's landed copy never arrives (a dropped LaserStream frame); the deadline passes
    let d = b.deadline_slot + rt.cfg.reclaim_grace_slots + 1;
    rt.on_slot_boundary(d, 10_000);
    let mut asked_nonce = false;
    while let Ok(m) = reads.try_recv() {
        if matches!(&m, RpcMethod::GetAccountInfo { pubkey } if *pubkey == n.account) {
            asked_nonce = true;
        }
    }
    assert!(asked_nonce, "setup: the close-out reads the nonce");
    let hot = rt.hot.pubkey();
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([n.account.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x44; 32]), d));
    while reads.try_recv().is_ok() {}
    let mut vals = vec![serde_json::Value::Null; b.sigs.len()];
    vals[0] = serde_json::json!({"slot": d - 3, "err": null, "confirmationStatus": "processed"});
    rt.on_live_rpc_reply("getSignatureStatuses", &serde_json::json!([b.sigs.clone()]), &serde_json::json!({"result": {"context": {"slot": d}, "value": vals}}));
    let fetch = reads.try_recv().expect("setup: a getTransaction");
    assert!(matches!(&fetch, RpcMethod::GetTransaction { signature } if *signature == b.sigs[0]));
    while reads.try_recv().is_ok() {}
    // the fetch fails once
    rt.on_live_rpc_reply("getTransaction", &serde_json::json!([b.sigs[0].clone()]), &serde_json::json!({"error": {"code": 429, "message": "rate limited"}}));
    let mut refetched = false;
    for s in d + 1..d + 60 {
        rt.on_slot_boundary(s, 11_000 + s);
        while let Ok(m) = reads.try_recv() {
            if matches!(&m, RpcMethod::GetTransaction { signature } if *signature == b.sigs[0]) {
                refetched = true;
            }
        }
    }
    assert!(refetched, "the landed BUY's fill is never fetched again: never booked, never sold, nonce in flight, sweep blind");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F2: HALT while a SELL is in flight.  Its copies fail (6003) during the HALT: the verdict is
/// consumed against a Paused position (no change), the intent is removed, and `leave_halt`
/// restores `Selling` with no intent behind it.  `on_slot_boundary` skips a `Selling` position and
/// nothing else re-arms it: the tokens are never sold again this run.
#[test]
fn review_f_a_sell_verdict_during_halt_does_not_strand_the_position() {
    use std::sync::atomic::Ordering;
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("f2-halt");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    assert_eq!(sell.sigs.len(), 2);
    rt.kill.store(crate::metrics::KILL_HALT, Ordering::Relaxed);
    rt.on_slot_boundary(1_006, 6_000);
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { .. }));
    let err = Some(r#"{"InstructionError":[2,{"Custom":6003}]}"#);
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, err, &[], -5_000);
    rt.on_own_tx(&sell.sigs[1], 1_006, 4, err, &[], -5_000);
    assert!(!rt.live.sent.iter().any(|s| s.intent_id == sell.intent_id), "setup: the verdict consumed the intent");
    rt.kill.store(0, Ordering::Relaxed);
    for s in 1_007..1_040 {
        rt.on_slot_boundary(s, 7_000 + s);
    }
    assert!(rt.book.positions[0].sell.sends >= 2, "after HALT the position never sells again: state {:?}, sends {}", rt.book.positions[0].state, rt.book.positions[0].sell.sends);
    let _ = std::fs::remove_dir_all(&dir);
}

/// F3a: `NoncePool::observe` keeps no slot: a getAccountInfo reply older than the stream's
/// update rolls the pool's value BACK to the spent N (and raises a false level-4
/// `nonce_foreign_advance`).  The next BUY leased there signs against a spent nonce.
#[test]
fn review_f_a_stale_nonce_read_never_rolls_the_pool_back() {
    use solana_signer::Signer;
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("f3-rollback");
    let a0 = pk(0xA0);
    let hot = rt.hot.pubkey();
    // fixture: A's own-tx frame came before the account update, so `nonce_back` asked a read
    assert!(matches!(rt.landing.nonces.slot_of(&a0).map(|s| s.state), Some(crate::landing::NonceState::InFlight(_))));
    rt.on_nonce_account(a0, &review_f_nonce_data(hot, [0x33; 32]), 1_003, None);
    let s = *rt.landing.nonces.slot_of(&a0).unwrap();
    assert_eq!((s.state, s.value), (crate::landing::NonceState::Free, [0x33; 32]), "setup: the stream freed a0 at its new value");
    // the read comes back from an RPC node a slot behind the stream: the OLD, spent value
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a0.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x11; 32]), 1_002));
    let s = *rt.landing.nonces.slot_of(&a0).unwrap();
    assert_eq!(s.value, [0x33; 32], "the pool took the spent value back");
    assert_eq!(rt.counters.live.nonce_foreign_change, 0, "a stale read is not a foreign advance");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F3b: the reply to a nonce read asked by `nonce_back` for intent A is applied to whichever BUY
/// holds that nonce NOW: a fresh BUY B, nowhere near its deadline, gets a RECLAIM sent against
/// its own N — the bot cancels its own buy.
#[test]
fn review_f_a_stray_nonce_reply_never_reclaims_a_fresh_buy() {
    use solana_signer::Signer;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f3-stray");
    let a0 = pk(0xA0);
    let hot = rt.hot.pubkey();
    rt.on_nonce_account(a0, &review_f_nonce_data(hot, [0x33; 32]), 1_003, None);
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    assert_eq!(b.nonce.map(|n| (n.account, n.value)), Some((a0, [0x33; 32])), "setup: B leased the first free nonce, a0");
    // A's read comes back now, correct and current
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a0.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x33; 32]), 1_006));
    assert!(!rt.live.sent.iter().any(|s| matches!(s.kind, crate::runtime::SentKind::Reclaim(_))), "a RECLAIM went out against a BUY that is still inside its deadline");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F4: a RECLAIM is in flight when a late copy of its BUY lands (failed at the guard's deadline)
/// and advances the nonce.  The BUY resolves dead; the RECLAIM's SentIntent is never removed, and
/// when the advance is learnt by the read `nonce_back` asked, the RECLAIM (same account, same N)
/// is taken as the holder, so the slot is never freed: one nonce lost for the run, the RECLAIM
/// re-sent for ever (a false `reclaim_stuck` level-4 alarm after 40).
#[test]
fn review_f_a_late_buy_copy_frees_the_nonce_and_ends_its_reclaim() {
    use solana_signer::Signer;
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f4-reclaim");
    let a1 = pk(0xA1);
    let hot = rt.hot.pubkey();
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    assert_eq!(b.nonce.map(|n| n.account), Some(a1), "setup: a0 is still in flight for A's read, B takes a1");
    let d = b.deadline_slot + rt.cfg.reclaim_grace_slots + 1;
    rt.on_slot_boundary(d, 10_000);
    while reads.try_recv().is_ok() {}
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a1.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x22; 32]), d));
    assert!(rt.live.sent.iter().any(|s| matches!(s.kind, crate::runtime::SentKind::Reclaim(_))), "setup: the RECLAIM went out");
    while reads.try_recv().is_ok() {}
    // a late copy of B lands and fails at the guard; the own-tx frame arrives before the account update
    rt.on_own_tx(&b.sigs[0], d + 1, 4, Some(r#"{"InstructionError":[1,{"Custom":6000}]}"#), &[], -10_000);
    let asked = std::iter::from_fn(|| reads.try_recv().ok()).any(|m| matches!(m, RpcMethod::GetAccountInfo { pubkey } if pubkey == a1));
    assert!(asked, "setup: nonce_back asked a read");
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a1.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x55; 32]), d + 2));
    let s = *rt.landing.nonces.slot_of(&a1).unwrap();
    assert_eq!(s.state, crate::landing::NonceState::Free, "the nonce is never returned to the pool");
    assert!(!rt.live.sent.iter().any(|s| matches!(s.kind, crate::runtime::SentKind::Reclaim(_))), "the RECLAIM of a dead BUY is re-sent for ever");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F5: one failed copy delivered twice (LaserStream's `from_slot` replay re-sends the highest
/// slot on a reconnect) counts as two failed copies: "every copy failed" fires while the other
/// lane's copy can still land, the position is re-armed, and the failed-fee meter and the running
/// balance take the fee twice.
#[test]
fn review_f_a_replayed_failed_sell_copy_is_counted_once() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("f5-dup");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    assert_eq!(sell.sigs.len(), 2);
    let err = Some(r#"{"InstructionError":[2,{"Custom":6003}]}"#);
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, err, &[], -5_000);
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, err, &[], -5_000);
    assert!(rt.live.sent.iter().any(|s| s.intent_id == sell.intent_id), "one copy seen twice was read as 'every copy failed'");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F6: the orphan sweep books ANY token account the hot key owns.  An airdropped (spam) token —
/// anyone can create an account for the hot key and send it tokens — is booked as a position whose
/// curve does not exist: `build_sell` returns `None` at `cache.get(mint)?` every slot, the curve is
/// asked once only, and the position stays Open for ever, holding the live config's single
/// `max_open_positions` slot (config.burst.json risk.max_open_positions = 1): no buy for the rest of
/// the run, nor after a restart (it is re-armed and carried).
#[test]
fn review_f_an_airdropped_token_never_blocks_the_book() {
    use solana_signer::Signer;
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("f6-spam");
    let hot = rt.hot.pubkey();
    let (spam, ata) = (pk(0x5D), pk(0x5E));
    let params = serde_json::json!([hot.to_string(), {"programId": wire::TOKEN.to_string()}, {"encoding": "jsonParsed", "commitment": "processed"}]);
    let reply = serde_json::json!({"result": {"context": {"slot": 1_004}, "value": [{"pubkey": ata.to_string(), "account": {"data": {"parsed": {"info": {"mint": spam.to_string(), "owner": hot.to_string(), "tokenAmount": {"amount": "1000000", "decimals": 6}}, "type": "account"}, "program": "spl-token"}, "owner": wire::TOKEN.to_string(), "lamports": 2_039_280}}]}});
    rt.on_live_rpc_reply("getTokenAccountsByOwner", &params, &reply);
    rt.on_slot_boundary(1_005, 5_000);
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([wire::bonding_curve(&spam).to_string()]), &serde_json::json!({"result": {"context": {"slot": 1_005}, "value": null}}));
    for s in 1_006..1_040 {
        rt.on_slot_boundary(s, 6_000 + s);
    }
    let stuck = rt.book.positions.iter().filter(|p| p.mint == spam && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm)).count();
    assert_eq!(stuck, 0, "an unsellable airdrop holds an open-position slot for ever");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F8: one nonce read that finds the account moved steps the close-out TWICE
/// (`on_nonce_account` → ChangedUnknown, then the reply handler → ChangedUnknown again), so two
/// getSignatureStatuses go out, the second clearing the first's `read_in_flight`.
#[test]
fn review_f_one_nonce_read_polls_the_statuses_once() {
    use solana_signer::Signer;
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f8-double");
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    let n = b.nonce.expect("nonce");
    let d = b.deadline_slot + rt.cfg.reclaim_grace_slots + 1;
    rt.on_slot_boundary(d, 10_000);
    while reads.try_recv().is_ok() {}
    let hot = rt.hot.pubkey();
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([n.account.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x44; 32]), d));
    let polls = std::iter::from_fn(|| reads.try_recv().ok()).filter(|m| matches!(m, RpcMethod::GetSignatureStatuses { .. })).count();
    assert_eq!(polls, 1, "one nonce read, {polls} status polls");
    let _ = std::fs::remove_dir_all(&dir);
}
