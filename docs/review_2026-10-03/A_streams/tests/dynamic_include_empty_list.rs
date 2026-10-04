// Review 2026-10-03, surface A, finding A7.
// Belongs in: bot/src/streams/merge.rs, inside `mod tests` (uses `super::*`, `Pubkey`), and the
// second test in bot/src/streams/ws.rs `mod tests`.
// Run:        cargo test --lib streams::merge::tests::an_empty_reload_never_reaches_a_trigger_subscription
//             cargo test --lib streams::ws::tests::a_preconf_request_never_goes_out_without_a_signer_list
//
// Helius (bot/facts/helius_docs_2026-10-03/pre-confirmations_preconf-subscribe.md:96): signerInclude
// "If non-empty, the transaction must be signed by at least one of these accounts" — an EMPTY list
// is no constraint.  The mute already refuses to empty it (merge.rs:76, "an empty signerInclude is
// every signer"), but the list itself can arrive empty: the scorer writes an empty follow_list.json
// when no entry is active (scorer report.rs:617, written whenever `follow_dirty` or at shutdown),
// or `wallets_only` / `classes` filter it to nothing.  `DynamicInclude::set` takes it (merge.rs:111),
// the session ends, and the next one subscribes `signerInclude: []` + accountRequired pump +
// accountInclude [pump_buy, pump_create]: every pump buy and launch on the network at 10 credits a
// message (and the decoded feed, `accountInclude: []` + accountRequired pump: every pump transaction
// at 0.1).  Nothing refuses it at start either (main.rs:517-519, 572-598).  Both tests FAIL today.

    #[test]
    fn an_empty_reload_never_reaches_a_trigger_subscription() {
        let a = Pubkey::new_from_array([1; 32]);
        let d = DynamicInclude::new(vec![a]);
        let v0 = d.version();
        d.set(Vec::new());
        assert_eq!(d.addrs(), vec![a], "an empty list must keep the last non-empty subscription (or stop the feed), never subscribe to every signer");
        assert_eq!(d.version(), v0);
    }

    // in streams/ws.rs `mod tests`
    #[test]
    fn a_preconf_request_never_goes_out_without_a_signer_list() {
        let feed = Feed::Preconf { include: Vec::new(), regions: Vec::new(), include_bam: true, required: vec![crate::wire::PUMP], by_signer: true, any: Vec::new(), exclude: Vec::new() };
        let v: serde_json::Value = serde_json::from_str(&feed.request_dynamic(&[], &[])).expect("json");
        let signers = v["params"][0]["signerInclude"].as_array().map(|a| a.len()).unwrap_or(0);
        assert!(signers > 0, "a pre-confirmation subscription with no signer list streams the whole network: {v}");
    }
