// Review C (2026-10-03). Append to bot/src/runtime/tests.rs (the module's own helpers are used:
// `live_runtime_with_a_position`, `pk`). Expected today: FAILS (the failed read becomes the run's
// starting balance). Passes with patches/01a_balance_read_failure_is_not_zero.diff.

/// A failed `getBalance` reply (the RPC client records a transport error, an HTTP 429 or a
/// JSON-RPC error as a pair with no `result`, streams/rpc.rs:430-461) must not become the hot
/// key's balance, and above all not the run's starting point: with `hot_lamports_start = 0` the
/// realised loss `(start - (now + open + in_flight)) / 1e9` is negative forever, is clamped to 0
/// (runtime/mod.rs on_trigger) and `risk.max_loss_sol` can never fire.
#[test]
fn review_c_a_failed_first_balance_read_is_not_a_zero_balance() {
    let (mut rt, _reads, _dir, _mint, _refused) = live_runtime_with_a_position("review-c-bal");
    assert!(rt.hot_lamports_start.is_none(), "the fixture never answered getBalance");
    let hot = { use solana_signer::Signer; rt.hot.pubkey() };
    let failed = serde_json::json!({
        "method": "getBalance", "params": [hot.to_string(), {"commitment": "processed"}],
        "response": {"error": "operation timed out"}, "latency_ms": 1
    });
    rt.on_rpc_record(failed.to_string().as_bytes(), 0);
    assert_ne!(rt.hot_lamports_start, Some(0), "a failed read became the run's starting balance: the loss stop is dead for the run");
    assert_ne!(rt.hot_lamports, Some(0), "a failed read is no balance");
    // the next good read is the starting point
    let good = serde_json::json!({
        "method": "getBalance", "params": [hot.to_string(), {"commitment": "processed"}],
        "response": {"jsonrpc": "2.0", "id": 9, "result": {"context": {"slot": 1}, "value": 2_000_000_000u64}}, "latency_ms": 1
    });
    rt.on_rpc_record(good.to_string().as_bytes(), 0);
    assert_eq!(rt.hot_lamports_start, Some(2_000_000_000));
}
