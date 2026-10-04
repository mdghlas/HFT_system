// G_scorer review test 3 — belongs in bot/src/streams/ws.rs `mod tests`.
// Claim: when the scorer restarts on an old state it writes an EMPTY follow list (every entry
// dormant, registry.rs:2220); the reloader (main.rs:1440-1446) pushes the empty address set into
// the preprocessed feed's DynamicInclude with no check, and the next subscription is
// accountInclude [] + accountRequired [pump] (config.tiers.json) = every pump transaction.
// main.rs:609 refuses this only at STARTUP (include and required both empty), never on reload.
// EXPECTED TODAY: FAILS — the request is built with an empty accountInclude.
// Fix direction: the builder (or DynamicInclude::set) refuses an empty include list; the
// reloader keeps the last non-empty set and the bot stops buying on an empty list.

    #[test]
    fn an_empty_follow_list_never_subscribes_the_whole_program() {
        let pump = solana_pubkey::Pubkey::from_str_const("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P");
        let req = preprocessed_subscribe_request(1, &[], &[pump], &[]);
        let v: serde_json::Value = serde_json::from_str(&req).unwrap();
        let include = v["params"]["accountInclude"].as_array().map(|a| a.len()).unwrap_or(0);
        assert!(include > 0, "an empty accountInclude with accountRequired [pump] streams every pump transaction: {req}");
    }
