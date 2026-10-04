// Proposed failing tests — append to bot/src/runtime/tests.rs (they reuse its private helper
// `live_runtime_with_a_position`, `PosState`, and the module's imports).
//
// What they prove: runtime/live.rs::sell_failed_verdict (live.rs:401-428) maps every code other
// than 214 / 6003 / 6004 / 6005 / 2006 to `p.state = PosState::Open`, so a PERSISTENT code of our
// program (213 BadTokenAccount, 215 TokenAccountFrozen, 221/222/201-204 template bugs) re-arms the
// sell loop, which then sends again (boundary.rs:166-216) up to sell_retry_max_attempts (2) +
// SLOW_PHASE_MAX_SENDS (100) times — whereas program/SPEC_CORE.md §8 and bot/src/classify.rs:207-222
// (PauseTemplateBug / PauseFrozen215, "NO further send of any kind") and the comment at
// boundary.rs:177-179 ("a persistent code (6005 complete, 215 frozen, 6053 dust) pauses at once in
// live.rs") say the position pauses at once.
//
// Expected today: both tests FAIL at the first `assert!(matches!(.. Paused ..))`.

#[test]
fn live_sell_frozen_215_pauses_and_never_resends() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("frozen215");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    assert_eq!(sell.sigs.len(), 2, "two lanes");
    // both copies land and revert at our sell_keep (index 2) with 215 TokenAccountFrozen
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, Some(r#"{"InstructionError":[2,{"Custom":215}]}"#), &[], -505_001);
    rt.on_own_tx(&sell.sigs[1], 1_006, 4, Some(r#"{"InstructionError":[2,{"Custom":215}]}"#), &[], -505_001);
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { .. }), "215 must pause, got {:?}", rt.book.positions[0].state);
    rt.on_slot_boundary(1_007, 6_000);
    rt.on_slot_boundary(1_020, 7_000);
    assert_eq!(rt.book.positions[0].sell.sends, 1, "no further send after a persistent code");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn live_sell_template_bug_213_pauses_and_never_resends() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("bug213");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, Some(r#"{"InstructionError":[2,{"Custom":213}]}"#), &[], -505_001);
    rt.on_own_tx(&sell.sigs[1], 1_006, 4, Some(r#"{"InstructionError":[2,{"Custom":213}]}"#), &[], -505_001);
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { .. }), "213 must pause, got {:?}", rt.book.positions[0].state);
    rt.on_slot_boundary(1_007, 6_000);
    assert_eq!(rt.book.positions[0].sell.sends, 1, "no further send after a template bug");
    let _ = std::fs::remove_dir_all(&dir);
}

// Pump curve 6004 is `MintDoesNotMatchBondingCurve` (program/facts/pump_idl_sdk_2.0.0.json), a
// persistent account-list error, NOT slippage (that is the AMM's 6004 ExceededSlippage).  live.rs:408
// treats "6004" on a CURVE sell like 6003: it widens the allowance and re-sends.
#[test]
fn live_curve_sell_6004_is_not_slippage() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("curve6004");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, Some(r#"{"InstructionError":[2,{"Custom":6004}]}"#), &[], -505_001);
    rt.on_own_tx(&sell.sigs[1], 1_006, 4, Some(r#"{"InstructionError":[2,{"Custom":6004}]}"#), &[], -505_001);
    assert_eq!(rt.book.positions[0].sell.n6003, 0, "a curve 6004 is a mint/curve mismatch, never a reason to widen");
    let _ = std::fs::remove_dir_all(&dir);
}
