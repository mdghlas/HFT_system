//! Unit tests for `runtime.rs` (bot/SPEC.md §10.4, §10.7): the live rent, shadow's
//! deterministic blockhash, the start-up chain reads, and the whole step-3 path on one acting
//! trigger.  Split out of the module to keep the source file under the 900-line rule.

use super::*;


#[test]
fn rent_decodes_and_computes_the_exempt_minimum() {
    // mainnet's rent sysvar: 3,480 lamports per byte-year, threshold 2.0
    let mut d = Vec::new();
    d.extend_from_slice(&3_480u64.to_le_bytes());
    d.extend_from_slice(&2.0f64.to_le_bytes());
    d.push(50);
    let r = Rent::decode(&d).expect("rent");
    assert_eq!(r.lamports_per_byte_year, 3_480);
    // a 165-byte SPL token account: (128 + 165) × 3480 × 2 = 2,039,280 lamports
    assert_eq!(r.exempt_minimum(165), 2_039_280);
    // a 182-byte Token-2022 account
    assert_eq!(r.exempt_minimum(182), 2_157_600);
    assert!(Rent::decode(&[0u8; 17]).is_none(), "a zero rate is not a rent");
    assert!(Rent::decode(&[0u8; 4]).is_none());
}

fn pk(b: u8) -> Pubkey {
    Pubkey::new_from_array([b; 32])
}

fn engine() -> EngineConfig {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    EngineConfig::load(&root.join("research/docs/study_final/results/FINAL_MATH_ENGINE.json")).expect("engine")
}

fn a_runtime(dir: &std::path::Path) -> Runtime {
    let cfg = RuntimeCfg {
        shadow: true,
        out_dir: dir.to_path_buf(),
        relays: vec!["helius_sender_fra".into(), "jito_fra".into()],
        tip_accounts: BTreeMap::new(),
        tip_placeholder: pk(0x7A),
        executor: pk(0xE1),
        v1_record_every: 50,
        list_max_age_s: 7_200,
        config_risk: crate::config::Risk {
            max_open_positions: 10,
            max_sol_per_position: 3.0,
            max_sol_per_hour: 100.0,
            failed_copy_fees_sol_per_hour: 1.0,
            credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0 },
        nonce_pool_size: 4,
        nonce_accounts: Vec::new(),
        service_relay: "helius_rpc".into(),
        sell_verdict_slots: 12,
        reclaim_grace_slots: 2,
        side_volume_from_registry: false,
        side_volume_cap_lamports: 5_000_000_000,
        reclaim_wait_slots: 8,
        cu_limit_sweep: 50_000,
        run_id: 7,
        live_clock: crate::streams::LiveClock::new(),
    };
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let mut rt = Runtime::new(dir, "t", Arc::new(engine()), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    rt
}

fn a_list(addr: Pubkey, class: &str) -> std::sync::Arc<ListSnapshot> {
    let text = serde_json::json!({
        "entries": [{ "address": addr.to_string(), "role": "wallet", "class": class, "group": "g", "status": "listed" }]
    })
    .to_string();
    ListSnapshot::parse(text, std::path::Path::new("<test>"), 0).expect("list")
}

fn a_trigger(mint: Pubkey, lead: Pubkey, slot: u64, size: u64) -> Trigger {
    Trigger {
        key: crate::detector::TriggerKey { lane: Lane::W, mint, slot, lead, lead_txi: 5 },
        sig: [9u8; 64],
        first_seen: crate::types::StreamId::Ws,
        recv_unix_ns: 1,
        recv_mono_ns: 1,
        preconf_status: None,
        envelope: crate::types::EnvelopeKind::V0,
        terminal: crate::detector::Terminal::Direct,
        side: Side::Buy,
        venue: crate::types::Venue::Curve,
        ix_index: 2,
        size_lamports: size,
        size_exact: true,
        tokens_out: None,
        curve_or_pool: wire::bonding_curve(&mint),
        token_program: Some(wire::TOKEN),
        lead_token_account: Some(pk(6)),
        dedup: None,
        creator_launch: None,
    }
}

fn a_trade(mint: Pubkey, user: Pubkey, is_buy: bool, sol: u64, vs: u64, vt: u64) -> crate::wire::events::Trade {
    crate::wire::events::Trade {
        mint,
        sol_amount: sol,
        token_amount: 1_000_000,
        is_buy,
        user,
        timestamp: 0,
        virtual_sol_reserves: vs,
        virtual_token_reserves: vt,
        real_sol_reserves: vs.saturating_sub(30_000_000_000),
        real_token_reserves: 700_000_000_000_000,
        fee_recipient: pk(7),
        fee_basis_points: 95,
        fee: 0,
        creator: pk(9),
        creator_fee_basis_points: 30,
        creator_fee: 0,
        track_volume: false,
        total_unclaimed_tokens: 0,
        total_claimed_tokens: 0,
        current_sol_volume: 0,
        last_update_timestamp: 0,
        tail: crate::wire::events::TradeTail::default(),
    }
}

/// The whole step-3 path on one acting trigger: the curve cache is seeded by the feed's own
/// create, the decision acts, the BUY is built and signed (and only RECORDED), the paper
/// position opens at the trigger's slot, the flip tick sells it at `entry + 1`, and the
/// sale is priced on that slot's end reserves (SPEC §5, §6, §7.1, §8.2).
#[test]
fn a_hot_trigger_opens_and_flips_a_paper_position() {
    let dir = std::env::temp_dir().join(format!("hft-runtime-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mut rt = a_runtime(&dir);
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    // the coin is created at slot 1,000 and trades once, so the cache knows its age and tier
    let create = crate::wire::events::Create {
        name: "t".into(),
        symbol: "T".into(),
        mint,
        bonding_curve: wire::bonding_curve(&mint),
        user: pk(9),
        creator: pk(9),
        timestamp: 0,
        virtual_token_reserves: 1_073_000_000_000_000,
        virtual_sol_reserves: 30_000_000_000,
        real_token_reserves: 793_100_000_000_000,
        token_total_supply: 1_000_000_000_000_000,
        token_program: wire::TOKEN,
        is_mayhem_mode: Some(false),
        is_cashback_enabled: Some(false),
        quote_mint: None,
        virtual_quote_reserves: None,
        extra_u64: None,
        is_holder_reward: Some(false),
        bytes_unread: 0,
    };
    rt.apply_events(1_000, 1, &[(0, PumpEvent::Create(create))]);
    rt.apply_events(1_001, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)))]);
    // the trigger: a hot wallet buying 2 SOL at age 2
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000);
    let d = rt.on_trigger(&t, &list, 1_002, 0, "sig");
    assert!(d.is_act(), "the hot wallet's 2 SOL buy acts: {d:?}");
    assert_eq!(rt.counters.intents_built, 1, "one BUY intent, {:?}", rt.counters.build_refusals);
    assert_eq!(rt.counters.copies_recorded, 2, "one copy per relay");
    assert_eq!(rt.sender.len(), 2, "recorded, never sent");
    assert_eq!(rt.counters.positions_opened, 1);
    let pos = rt.book.positions[0].clone();
    assert_eq!(pos.entry_slot, 1_002);
    assert_eq!(pos.entry_txi, 5);
    assert!(pos.tokens > 0 && pos.paper);
    assert_eq!(pos.exit.base, crate::engine_json::Base::Tick(1), "W/hot is the flip");
    // the trigger's own buy is applied AFTER the decision
    rt.apply_events(1_002, 5, &[(0, PumpEvent::Trade(a_trade(mint, lead, true, 2_000_000_000, 33_000_000_000, 1_000_000_000_000_000)))]);
    // slot 1,003 opens: k = 1 and the flip sells
    rt.apply_events(1_003, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(7), true, 500_000_000, 33_500_000_000, 990_000_000_000_000)))]);
    rt.on_slot_boundary(1_003, 1_000_000_000);
    assert!(matches!(rt.book.positions[0].state, PosState::Selling), "the flip fired at k = 1");
    assert_eq!(rt.counters.intents_built, 2, "the SELL was built too: {:?}", rt.counters.build_refusals);
    // slot 1,004 opens: the sale sent into 1,003 is settled on ITS end reserves
    rt.apply_events(1_004, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(8), true, 100_000_000, 33_600_000_000, 989_000_000_000_000)))]);
    rt.on_slot_boundary(1_004, 2_000_000_000);
    match rt.book.positions[0].state {
        PosState::Closed { slot, sol_out } => {
            assert_eq!(slot, 1_003);
            assert!(sol_out > 0, "the paper sale was priced");
        }
        other => panic!("the position must close: {other:?}"),
    }
    assert_eq!(rt.counters.positions_closed, 1);
    assert_eq!(rt.counters.sales_by_reason.get("scheduled"), Some(&1));
    // the checkpoint is queued to the writer thread (§9 item 1: no fsync on the decision thread),
    // so the run's own shutdown path is what proves the bytes reached the disk
    rt.finish_writes();
    // the artefacts exist and carry the intent's signed bytes
    let decisions = std::fs::read_to_string(&rt.decisions_path).expect("decisions");
    assert_eq!(decisions.lines().count(), 1);
    let intents = std::fs::read_to_string(&rt.intents_path).expect("intents");
    // one BUY (legacy), its v1 second record (§6.1: every `v1_record_every`th intent, and id 0
    // is the first), and the SELL
    assert_eq!(intents.lines().count(), 3, "BUY legacy + BUY v1 + SELL");
    assert_eq!(rt.counters.v1_records, 1);
    assert!(intents.contains("\"envelope\":\"v1\""), "the v1 form is recorded, never sent");
    assert!(intents.contains("\"paper\":true"));
    assert!(dir.join("book.json").exists() && dir.join("nonces.json").exists());
    // §6.7: the paper landing advanced the synthetic nonce, so the pool of 4 is whole again —
    // without it the fifth BUY of a run would be `Skip(NoNonce)` for ever
    assert_eq!(rt.counters.nonces_advanced, 1);
    assert_eq!(rt.landing.nonces.free_count(), 4, "the nonce came back to the pool");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pool of 4 synthetic nonces must survive many more than 4 BUYs (§6.7): every paper landing
/// advances the nonce it used, exactly as a landed copy advances a real one.
#[test]
fn the_nonce_pool_is_not_exhausted_by_repeated_buys() {
    let dir = std::env::temp_dir().join(format!("hft-runtime-nonce-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mut rt = a_runtime(&dir);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    for i in 0..12u8 {
        let mut a = [0u8; 32];
        a[0] = 0xC0 + i;
        let mint = Pubkey::new_from_array(a);
        let slot = 2_000 + i as u64 * 10;
        let create = crate::wire::events::Create {
            name: "t".into(),
            symbol: "T".into(),
            mint,
            bonding_curve: wire::bonding_curve(&mint),
            user: pk(9),
            creator: pk(9),
            timestamp: 0,
            virtual_token_reserves: 1_073_000_000_000_000,
            virtual_sol_reserves: 30_000_000_000,
            real_token_reserves: 793_100_000_000_000,
            token_total_supply: 1_000_000_000_000_000,
            token_program: wire::TOKEN,
            is_mayhem_mode: Some(false),
            is_cashback_enabled: Some(false),
            quote_mint: None,
            virtual_quote_reserves: None,
            extra_u64: None,
            is_holder_reward: Some(false),
            bytes_unread: 0,
        };
        rt.apply_events(slot, 1, &[(0, PumpEvent::Create(create))]);
        rt.apply_events(slot + 1, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)))]);
        let t = a_trigger(mint, lead, slot + 2, 2_000_000_000);
        assert!(rt.on_trigger(&t, &list, slot + 2, 0, "sig").is_act(), "buy {i} must act: {:?}", rt.counters.by_reason);
    }
    assert_eq!(rt.counters.acted, 12);
    assert_eq!(rt.counters.nonces_advanced, 12);
    assert_eq!(rt.landing.nonces.free_count(), 4);
    assert_eq!(rt.counters.by_reason.get("no_nonce"), None, "the pool never ran dry");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shadow_blockhash_is_deterministic() {
    assert_eq!(shadow_blockhash(1, 2, 3), shadow_blockhash(1, 2, 3));
    assert_ne!(shadow_blockhash(1, 2, 3), shadow_blockhash(1, 2, 4));
}

#[test]
fn startup_reads_are_the_three_constants() {
    let shadow = pk(0x5B);
    let [a, b, c, d] = startup_reads(shadow);
    assert_eq!(a, crate::streams::rpc::RpcMethod::GetAccountInfo { pubkey: wire::PUMP_GLOBAL });
    assert_eq!(b, crate::streams::rpc::RpcMethod::GetAccountInfo { pubkey: SYSVAR_RENT });
    assert_eq!(c, crate::streams::rpc::RpcMethod::GetAccountInfo { pubkey: wire::PUMP_FEE_CONFIG });
    assert_eq!(d, crate::streams::rpc::RpcMethod::GetBalance { pubkey: shadow });
    // 4 credits ONCE per run — the whole decision path is otherwise fed by the subscription
    assert_eq!(startup_reads(shadow).len(), 4);
}

/// SPEC §6.5: a funded throw-away key raises alarm 4 on every status line and is NOT fatal —
/// the default build cannot spend it, and a stranger's dust must not stop the bot.
#[test]
fn funded_shadow_key_alarms_not_fatal() {
    let dir = std::env::temp_dir().join(format!("hft-runtime-funded-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mut rt = a_runtime(&dir);
    let shadow = pk(0x5B);
    let zero = serde_json::json!({
        "method": "getBalance", "params": [shadow.to_string(), {"commitment": "processed"}],
        "response": {"jsonrpc": "2.0", "id": 1, "result": {"context": {"slot": 1}, "value": 0}}, "latency_ms": 1
    });
    rt.on_rpc_record(zero.to_string().as_bytes());
    assert!(!rt.shadow_key_funded, "an empty key is the normal case");
    let funded = serde_json::json!({
        "method": "getBalance", "params": [shadow.to_string(), {"commitment": "processed"}],
        "response": {"jsonrpc": "2.0", "id": 2, "result": {"context": {"slot": 2}, "value": 12345}}, "latency_ms": 1
    });
    rt.on_rpc_record(funded.to_string().as_bytes());
    assert!(rt.shadow_key_funded, "the balance is seen");
    // not fatal: the runtime keeps deciding and the flag rides on the status
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000);
    let d = rt.on_trigger(&t, &list, 1_002, 0, "sig");
    assert!(matches!(d, crate::decide::Decision::Skip(_)), "no curve state yet, but the run goes on");
    // the socket `Status` is the PIPELINE's (`ingest::Pipeline::status().to_event()`), so the TUI
    // gets the same fields the minute line prints; the runtime no longer builds a second, empty
    // one of its own
    assert!(matches!(crate::metrics::Status::default().to_event(), MetricsEvent::Status { .. }));
    let _ = std::fs::remove_dir_all(&dir);
}

// ------------------------------------------------------------ the step-3 review's own cases

/// A runtime with one open paper position on `mint`, bought by `lead` at slot 1,002.
fn a_runtime_with_one_position(dir: &std::path::Path) -> (Runtime, Pubkey, Pubkey) {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).expect("mkdir");
    let mut rt = a_runtime(dir);
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    let create = crate::wire::events::Create {
        name: "t".into(),
        symbol: "T".into(),
        mint,
        bonding_curve: wire::bonding_curve(&mint),
        user: pk(9),
        creator: pk(9),
        timestamp: 0,
        virtual_token_reserves: 1_073_000_000_000_000,
        virtual_sol_reserves: 30_000_000_000,
        real_token_reserves: 793_100_000_000_000,
        token_total_supply: 1_000_000_000_000_000,
        token_program: wire::TOKEN,
        is_mayhem_mode: Some(false),
        is_cashback_enabled: Some(false),
        quote_mint: None,
        virtual_quote_reserves: None,
        extra_u64: None,
        is_holder_reward: Some(false),
        bytes_unread: 0,
    };
    rt.apply_events(1_000, 1, &[(0, PumpEvent::Create(create))]);
    rt.apply_events(1_001, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)))]);
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000);
    let d = rt.on_trigger(&t, &list, 1_002, 0, "sig");
    assert!(d.is_act(), "the fixture must open a position: {d:?}");
    (rt, mint, lead)
}

/// SPEC §7.6 (SPEC.md:522-524) / §10.6: **the intent is in the book, checkpointed, BEFORE the
/// first copy is sent**.  The proof is the on-disk book: the checkpoint queued before the send
/// carries the intent with phase `built`, while the in-memory book has already moved it to
/// `opened` — which can only happen if the write was enqueued first.
#[test]
fn intent_checkpointed_before_send() {
    let dir = std::env::temp_dir().join(format!("hft-rt-ckpt-{}", std::process::id()));
    let (mut rt, _mint, _lead) = a_runtime_with_one_position(&dir);
    assert_eq!(rt.counters.intents_built, 1);
    assert_eq!(rt.sender.len(), 2, "the copies were recorded — the send happened");
    // in memory the phase has moved on
    assert!(matches!(rt.book.intents[0].phase, crate::exit_loop::IntentPhase::Opened { .. }));
    let id = rt.book.intents[0].id;
    rt.writer.finish();
    let text = std::fs::read_to_string(dir.join("book.json")).expect("book.json was written before the send");
    let v: serde_json::Value = serde_json::from_str(&text).expect("book.json parses");
    let ints = v["intents"].as_array().expect("intents");
    let mine = ints.iter().find(|i| i["id"] == id).expect("the intent id is on disk");
    assert_eq!(mine["phase"], "built", "the snapshot taken BEFORE the send must show `built`");
    assert!(!mine["seed"].as_str().unwrap_or("").is_empty(), "and its seed, which a restart must not reuse");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC §9.4 / §7.4: `<out_dir>/HALT` is "also no sells; positions Paused".  The boundary driver
/// itself must honour it — `decide.rs` only blocks new BUYs.
#[test]
fn halt_pauses_positions_and_builds_no_sell() {
    let dir = std::env::temp_dir().join(format!("hft-rt-halt-{}", std::process::id()));
    let (mut rt, mint, _lead) = a_runtime_with_one_position(&dir);
    let built_before = rt.counters.intents_built;
    rt.kill.store(crate::metrics::KILL_HALT, Ordering::Relaxed);
    rt.apply_events(1_003, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(7), true, 500_000_000, 33_500_000_000, 990_000_000_000_000)))]);
    rt.on_slot_boundary(1_003, 1_000_000_000);
    assert!(
        matches!(rt.book.positions[0].state, PosState::Paused { why: crate::exit_loop::PauseReason::Operator }),
        "HALT pauses the position, {:?}",
        rt.book.positions[0].state
    );
    assert_eq!(rt.counters.intents_built, built_before, "HALT builds no SELL of any kind");
    assert_eq!(rt.counters.positions_halted, 1);
    // KILL alone keeps selling (§9.4): the file goes, the position resumes and the flip fires
    rt.kill.store(crate::metrics::KILL_KILL, Ordering::Relaxed);
    rt.apply_events(1_004, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(8), true, 100_000_000, 33_600_000_000, 989_000_000_000_000)))]);
    rt.on_slot_boundary(1_004, 2_000_000_000);
    assert!(rt.counters.intents_built > built_before, "KILL does not stop exits");
    rt.finish_writes();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC §3.4 (SPEC.md:194-196): a gap over an open position's window voids it — `SlotObs.broken`
/// on the gap's slots, the position `censored`, and its P&L kept out of the run's figure.
#[test]
fn gap_over_open_position_censors_the_window() {
    let dir = std::env::temp_dir().join(format!("hft-rt-gap-{}", std::process::id()));
    let (mut rt, mint, _lead) = a_runtime_with_one_position(&dir);
    rt.on_gap(1_002);
    assert!(rt.book.positions[0].censored, "the window is voided");
    assert_eq!(rt.counters.positions_censored, 1);
    // the position still runs to its exit, but its number never reaches `pnl_paper_sol`
    rt.apply_events(1_003, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(7), true, 500_000_000, 33_500_000_000, 990_000_000_000_000)))]);
    rt.on_slot_boundary(1_003, 1_000_000_000);
    rt.apply_events(1_004, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(8), true, 100_000_000, 33_600_000_000, 989_000_000_000_000)))]);
    rt.on_slot_boundary(1_004, 2_000_000_000);
    assert!(matches!(rt.book.positions[0].state, PosState::Closed { .. }));
    assert_eq!(rt.counters.pnl_paper_sol, 0.0, "a gap-touched window is never priced into the run");
    assert!(rt.counters.pnl_censored_sol != 0.0, "it is reported on its own line instead");
    // the slot the gap hit is marked, so `hft-replay-join` can void the same window on both sides
    let obs = rt.book.obs.get(&rt.book.positions[0].id);
    assert!(obs.is_none(), "the accumulator is dropped at close");
    rt.finish_writes();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC §8.3 (SPEC.md:550): the paper sale's base is the MARKET's reserves with our own fill
/// added back (`vs_live = vs_end_k + s_net − out_gross`) — so it cannot depend on whether one
/// unrelated trade happened to follow our fill inside the entry slot.
#[test]
fn paper_sale_base_does_not_move_with_a_trade_in_the_entry_slot() {
    let price = |extra_trade_in_entry_slot: bool| -> u64 {
        let dir = std::env::temp_dir().join(format!("hft-rt-base-{}-{}", std::process::id(), extra_trade_in_entry_slot));
        let (mut rt, mint, _lead) = a_runtime_with_one_position(&dir);
        if extra_trade_in_entry_slot {
            // one unrelated 1-lamport buy inside the entry slot, AFTER our fill's txi.  It
            // reports the market's reserves, which our own fill is not part of (shadow), so it
            // overwrites the k = 0 observation with the same numbers the seed carries — the
            // valuation must therefore be identical to the branch with no such trade.
            let id = rt.book.positions[0].id;
            let (vs, vt) = {
                let b = rt.book.obs.get(&id).expect("accumulator");
                (b.partial().vs_end, b.partial().vt_end)
            };
            rt.apply_events(1_002, 6, &[(0, PumpEvent::Trade(a_trade(mint, pk(11), true, 1, vs, vt)))]);
        }
        rt.on_slot_boundary(1_003, 1_000_000_000);
        rt.on_slot_boundary(1_004, 2_000_000_000);
        let out = match rt.book.positions[0].state {
            PosState::Closed { sol_out, .. } => sol_out,
            ref other => panic!("the position must close: {other:?}"),
        };
        rt.finish_writes();
        let _ = std::fs::remove_dir_all(&dir);
        out
    };
    let without = price(false);
    let with = price(true);
    assert!(without > 0 && with > 0, "both sales priced");
    // a 1-lamport buy by a stranger may move the price by a hair; the BASE must not jump by the
    // ~6 % of size the R2 seed used to cause
    let rel = (with as f64 - without as f64).abs() / without as f64;
    assert!(rel < 0.001, "the base must not depend on whether a trade followed our fill: {without} vs {with}");
}

/// A synthetic `FeeConfig` in the file's shape: one tier at threshold 0 paying `p` / `c` bps.
fn a_fee_config(p: u64, c: u64) -> crate::wire::layout::FeeConfig {
    let mut d = vec![0u8; 69 + 40];
    d[0..8].copy_from_slice(&crate::wire::FEE_CONFIG_DISC);
    d[65..69].copy_from_slice(&1u32.to_le_bytes());
    d[69..85].copy_from_slice(&0u128.to_le_bytes());
    d[85..93].copy_from_slice(&0u64.to_le_bytes()); // lp_bps: a curve term is always 0
    d[93..101].copy_from_slice(&p.to_le_bytes());
    d[101..109].copy_from_slice(&c.to_le_bytes());
    crate::wire::layout::FeeConfig::decode(&d).expect("fee config")
}

/// **The first-ever buy of a coin the cache learned from its `CreateEvent` alone must not be
/// priced at zero fees.**  `book.rs` seeds a create-discovered coin with `fee_bps = 0` and
/// `creator_fee_bps = 0` (the create reports no tier), and a launch with no dev buy — or one whose
/// dev-buy `TradeEvent` we never saw — stays that way until its first trade.  With 0/0 the forward
/// quote takes no fee at all, so `t_quote` over-states the real fill by ~125 bps and
/// `min_tokens_out` sits ~125 bps above what pump will deliver: at the provisional allowance
/// (0 bps) the BUY is a guaranteed on-chain revert, and at the documented 150 bps it lands with 25.
/// SPEC §6.2: the fee bps are the last `TradeEvent`'s, **else the live `FeeConfig` tier** — never
/// constants (`bot/facts/holder_rewards.md` §4(3), where this was flagged open).
#[test]
fn a_first_ever_buy_is_priced_at_the_fee_config_tier_not_at_zero() {
    let dir = std::env::temp_dir().join(format!("hft-rt-feetier-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mut rt = a_runtime(&dir);
    rt.fee_config = Some(a_fee_config(95, 30));
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    // the coin is created at slot 1,000 and NOTHING trades it: the cache entry carries 0/0 bps
    let create = crate::wire::events::Create {
        name: "t".into(),
        symbol: "T".into(),
        mint,
        bonding_curve: wire::bonding_curve(&mint),
        user: pk(9),
        creator: pk(9),
        timestamp: 0,
        virtual_token_reserves: 1_073_000_000_000_000,
        virtual_sol_reserves: 30_000_000_000,
        real_token_reserves: 793_100_000_000_000,
        token_total_supply: 1_000_000_000_000_000,
        token_program: wire::TOKEN,
        is_mayhem_mode: Some(false),
        is_cashback_enabled: Some(false),
        quote_mint: None,
        virtual_quote_reserves: None,
        extra_u64: None,
        is_holder_reward: Some(false),
        bytes_unread: 0,
    };
    rt.apply_events(1_000, 1, &[(0, PumpEvent::Create(create))]);
    let cached = rt.cache.get(&mint).expect("the create seeded the cache");
    assert_eq!((cached.fee_bps, cached.creator_fee_bps), (0, 0), "the create carries no tier");
    let (vs0, vt0) = (cached.vs, cached.vt);
    // a listed hot wallet is the coin's FIRST buyer, 2 SOL at age 2
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000);
    let d = rt.on_trigger(&t, &list, 1_002, 0, "sig");
    assert!(d.is_act(), "the hot wallet's 2 SOL buy acts: {d:?}");
    assert_eq!(rt.counters.intents_built, 1, "one BUY intent, {:?}", rt.counters.build_refusals);
    rt.finish_writes();

    // what the price MUST be: the trigger's own 2 SOL buy projected at 95/30, then OUR buy — of
    // the size the engine row chose, which the opened position records — quoted at 95/30
    let sol_in = rt.book.positions[0].sol_in;
    let priced = |p: u64, c: u64| {
        crate::templates::price_buy(
            (vs0 as u128, vt0 as u128),
            crate::templates::TriggerBuy::ExactSolIn(2_000_000_000),
            sol_in,
            crate::wire::layout::Fees { lp_bps: 0, protocol_bps: p, creator_bps: c },
            None,
        )
        .expect("priced")
    };
    let want = priced(95, 30);
    let zero = priced(0, 0);
    // The bug is worth ~102 bps here, not the full 125: the trigger's OWN buy is projected at zero
    // fees too, which moves `R1` further and gives back part of it.  Either way it is two orders of
    // magnitude above a rounding difference, and at the provisional allowance (0 bps) the floor is
    // above the fill — a guaranteed on-chain revert.
    let gap = (zero.min_tokens_out - want.min_tokens_out) as f64 / want.min_tokens_out as f64;
    assert!(gap > 0.009 && gap < 0.013, "the zero-fee floor sits ~100 bps too high: {gap}");

    let intents = std::fs::read_to_string(&rt.intents_path).expect("intents");
    let line: serde_json::Value = serde_json::from_str(intents.lines().next().expect("one intent")).expect("json");
    assert_eq!(line["template"], "buy");
    assert_eq!(line["expected_fill"].as_u64(), Some(want.t_quote), "the quote is the tier's, not the zero-fee one");
    assert_ne!(line["expected_fill"].as_u64(), Some(zero.t_quote));
    // §5 item 6: the decision row's `R1` and the transaction's price must be the SAME projection
    let decisions = std::fs::read_to_string(&rt.decisions_path).expect("decisions");
    let row: serde_json::Value = serde_json::from_str(decisions.lines().next().expect("one decision")).expect("json");
    assert_eq!(row["r1"][0].as_u64(), Some(want.r1.0 as u64), "R1.vs agrees with the builder");
    assert_eq!(row["r1"][1].as_u64(), Some(want.r1.1 as u64), "R1.vt agrees with the builder");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The second line of defence behind `with_fee_tier`: when the live `FeeConfig` was never cached
/// (the start-up read failed, or a restart raced the first trigger) the tier is unknown, `tier_at`
/// returns `(0, 0)` and the cache entry stays at 0/0.  A buy priced there has a `min_tokens_out`
/// ~100 bps too HIGH — the sibling test measures the gap — so it fails on chain with `6042` and
/// burns the priority fee, while the `min_tokens_out >= 1` assert passes happily.  `build_buy`
/// must therefore REFUSE, not build.  Added 2026-09-20 with the guard it covers.
#[test]
fn a_buy_is_refused_while_the_fee_tier_is_unknown() {
    let dir = std::env::temp_dir().join(format!("hft-rt-nofeecfg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mut rt = a_runtime(&dir);
    rt.fee_config = None; // the one difference from `a_first_ever_buy_is_priced_at_the_fee_config_tier_not_at_zero`
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    let create = crate::wire::events::Create {
        name: "t".into(),
        symbol: "T".into(),
        mint,
        bonding_curve: wire::bonding_curve(&mint),
        user: pk(9),
        creator: pk(9),
        timestamp: 0,
        virtual_token_reserves: 1_073_000_000_000_000,
        virtual_sol_reserves: 30_000_000_000,
        real_token_reserves: 793_100_000_000_000,
        token_total_supply: 1_000_000_000_000_000,
        token_program: wire::TOKEN,
        is_mayhem_mode: Some(false),
        is_cashback_enabled: Some(false),
        quote_mint: None,
        virtual_quote_reserves: None,
        extra_u64: None,
        is_holder_reward: Some(false),
        bytes_unread: 0,
    };
    rt.apply_events(1_000, 1, &[(0, PumpEvent::Create(create))]);
    let cached = rt.cache.get(&mint).expect("the create seeded the cache");
    assert_eq!(
        (cached.fee_bps, cached.creator_fee_bps),
        (0, 0),
        "with no FeeConfig the tier cannot be filled"
    );
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000);
    let _ = rt.on_trigger(&t, &list, 1_002, 0, "sig");
    rt.finish_writes();

    assert_eq!(rt.counters.intents_built, 0, "no BUY may be built at an unknown tier");
    assert_eq!(
        rt.counters.build_refusals.get("fee_tier_unknown"),
        Some(&1),
        "the refusal is counted as fee_tier_unknown: {:?}",
        rt.counters.build_refusals
    );
    assert!(rt.book.positions.is_empty(), "and no position opened");
    let _ = std::fs::remove_dir_all(&dir);
}

/// DECISIONS 56(a), wired 2026-09-21: the millisecond budget is MEASURED on every act (a histogram
/// in the counters, never on a diffed line) and GATED only live.  Shadow: the act goes through and
/// the histogram gains an entry.  Live with a zero budget: a trigger stamped at process start is
/// thousands of ms old, the buy is refused as `trigger_too_old` before it enters the book, and
/// the nonce is returned to the pool.
#[test]
fn the_millisecond_gate_measures_in_shadow_and_refuses_live() {
    fn seeded(dir: &std::path::Path, shadow: bool, max_ms: Option<u64>) -> (Runtime, Pubkey, Pubkey, std::sync::Arc<ListSnapshot>) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
        // the forked engine carries all 14 keys, so a LIVE decision reaches build_buy
        let mut engine = EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2");
        engine.landing.max_trigger_age_ms = max_ms;
        let cfg = RuntimeCfg {
            shadow,
            out_dir: dir.to_path_buf(),
            relays: vec!["helius_sender_fra".into(), "jito_fra".into()],
            tip_accounts: BTreeMap::new(),
            tip_placeholder: pk(0x7A),
            executor: pk(0xE1),
            v1_record_every: 50,
            list_max_age_s: 7_200,
            config_risk: crate::config::Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0 },
            nonce_pool_size: 4,
            nonce_accounts: Vec::new(),
            service_relay: "helius_rpc".into(),
            sell_verdict_slots: 12,
            reclaim_grace_slots: 2,
        side_volume_from_registry: false,
        side_volume_cap_lamports: 5_000_000_000,
            reclaim_wait_slots: 8,
            cu_limit_sweep: 50_000,
            run_id: 7,
            live_clock: crate::streams::LiveClock::new(),
        };
        let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
        let mut rt = Runtime::new(dir, "t", Arc::new(engine), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
        rt.global = Some(crate::templates::test_support::test_support_global());
        rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
        rt.fee_config = Some(a_fee_config(95, 30));
        let (mint, lead) = (pk(1), pk(4));
        let list = a_list(lead, "hot");
        let create = crate::wire::events::Create {
            name: "t".into(), symbol: "T".into(), mint, bonding_curve: wire::bonding_curve(&mint), user: pk(9), creator: pk(9), timestamp: 0,
            virtual_token_reserves: 1_073_000_000_000_000, virtual_sol_reserves: 30_000_000_000, real_token_reserves: 793_100_000_000_000,
            token_total_supply: 1_000_000_000_000_000, token_program: wire::TOKEN, is_mayhem_mode: Some(false), is_cashback_enabled: Some(false),
            quote_mint: None, virtual_quote_reserves: None, extra_u64: None, is_holder_reward: Some(false), bytes_unread: 0,
        };
        rt.apply_events(1_000, 1, &[(0, PumpEvent::Create(create))]);
        rt.apply_events(1_001, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)))]);
        (rt, mint, lead, list)
    }
    // --- shadow: measured, not gated, even with a zero budget ---
    let dir = std::env::temp_dir().join(format!("hft-rt-msgate-shadow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let (mut rt, mint, lead, list) = seeded(&dir, true, Some(0));
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000); // recv_mono_ns = 1: as old as a trigger can be
    assert!(rt.on_trigger(&t, &list, 1_002, 0, "sig").is_act());
    assert_eq!(rt.counters.intents_built, 1, "shadow sends nothing and refuses nothing: {:?}", rt.counters.build_refusals);
    assert_eq!(rt.counters.trigger_too_old, 0);
    assert_eq!(rt.counters.trigger_age_ms_hist.values().sum::<u64>(), 1, "one act, one histogram entry");
    let pool_after_shadow = rt.landing.nonces.free_count();
    let _ = std::fs::remove_dir_all(&dir);
    // --- live: the same trigger against a zero budget is refused before the book sees it ---
    let dir = std::env::temp_dir().join(format!("hft-rt-msgate-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let (mut rt, mint, lead, list) = seeded(&dir, false, Some(0));
    let before = rt.landing.nonces.free_count();
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000); // recv_mono_ns = 1
    std::thread::sleep(std::time::Duration::from_millis(5)); // so the age is unambiguously > 0 ms against a zero budget
    let d = rt.on_trigger(&t, &list, 1_002, 0, "sig");
    assert!(d.is_act(), "the DECISION is untouched by the gate (replay-safe): {d:?}");
    assert_eq!(rt.counters.intents_built, 0, "but no intent was built: {:?}", rt.counters.build_refusals);
    assert_eq!(rt.counters.trigger_too_old, 1, "refusals were: {:?}", rt.counters.build_refusals);
    assert_eq!(rt.counters.build_refusals.get("trigger_too_old"), Some(&1));
    assert_eq!(rt.book.intents.len(), 0, "refused BEFORE the book push");
    assert_eq!(rt.landing.nonces.free_count(), before, "the nonce went back to the pool");
    assert_eq!(rt.sender.len(), 0, "nothing reached the sender");
    let _ = pool_after_shadow;
    let _ = std::fs::remove_dir_all(&dir);
}

/// Live mode (2026-09-21, `runtime/live.rs`): the position lifecycle is the CHAIN's, not the
/// paper rule's.  (1) a sent BUY books nothing until its own TradeEvent arrives, and then books
/// the REAL fill; (2) the exit tick sends a SELL on the live blockhash and the position closes
/// only on the sell's own event, with the realised figure; (3) a copy that landed and reverted is
/// a dead intent; (4) a deadline with nothing seen starts §5.1b with a nonce read, and the pool
/// only moves on values the chain reports.
#[test]
fn live_mode_books_from_the_chain_not_from_the_send() {
    fn seeded(dir: &std::path::Path) -> (Runtime, Pubkey, Pubkey, std::sync::Arc<ListSnapshot>) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
        let engine = EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2");
        let mut tips = BTreeMap::new();
        tips.insert("helius_sender_fra".to_string(), vec![pk(0x71)]);
        tips.insert("jito_fra".to_string(), vec![pk(0x72)]);
        let n0 = pk(0xA0);
        let n1 = pk(0xA1);
        let cfg = RuntimeCfg {
            shadow: false,
            out_dir: dir.to_path_buf(),
            relays: vec!["helius_sender_fra".into(), "jito_fra".into()],
            tip_accounts: tips,
            tip_placeholder: pk(0x7A),
            executor: pk(0xE1),
            v1_record_every: 0,
            list_max_age_s: 7_200,
            config_risk: crate::config::Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0 },
            nonce_pool_size: 4,
            nonce_accounts: vec![n0, n1],
            service_relay: "helius_rpc".into(),
            sell_verdict_slots: 12,
            reclaim_grace_slots: 2,
        side_volume_from_registry: false,
        side_volume_cap_lamports: 5_000_000_000,
            reclaim_wait_slots: 8,
            cu_limit_sweep: 50_000,
            run_id: 7,
            live_clock: crate::streams::LiveClock::new(),
        };
        let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
        let mut rt = Runtime::new(dir, "t", Arc::new(engine), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
        rt.global = Some(crate::templates::test_support::test_support_global());
        rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
        rt.fee_config = Some(a_fee_config(95, 30));
        // the real pool, as the start-up read installs it
        rt.landing.nonces = crate::landing::NoncePool::live(vec![(n0, [0x11; 32]), (n1, [0x22; 32])], 7);
        rt.on_blockhash(1_000, [0xBB; 32]);
        let (mint, lead) = (pk(1), pk(4));
        let list = a_list(lead, "hot");
        let create = crate::wire::events::Create {
            name: "t".into(), symbol: "T".into(), mint, bonding_curve: wire::bonding_curve(&mint), user: pk(9), creator: pk(9), timestamp: 0,
            virtual_token_reserves: 1_073_000_000_000_000, virtual_sol_reserves: 30_000_000_000, real_token_reserves: 793_100_000_000_000,
            token_total_supply: 1_000_000_000_000_000, token_program: wire::TOKEN, is_mayhem_mode: Some(false), is_cashback_enabled: Some(false),
            quote_mint: None, virtual_quote_reserves: None, extra_u64: None, is_holder_reward: Some(false), bytes_unread: 0,
        };
        rt.apply_events(1_000, 1, &[(0, PumpEvent::Create(create))]);
        rt.apply_events(1_001, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)))]);
        (rt, mint, lead, list)
    }
    use solana_signer::Signer;
    let dir = std::env::temp_dir().join(format!("hft-rt-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let (mut rt, mint, lead, list) = seeded(&dir);
    let hot = rt.hot.pubkey();
    let (reads_tx, reads_rx) = std::sync::mpsc::sync_channel(16);
    rt.chain_reads = Some(reads_tx);

    // (1) the BUY goes out and NOTHING is booked
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000);
    assert!(rt.on_trigger(&t, &list, 1_002, 0, "sig").is_act());
    assert_eq!(rt.counters.intents_built, 1, "refusals: {:?}", rt.counters.build_refusals);
    assert_eq!(rt.book.positions.len(), 0, "live: no paper position");
    assert_eq!(rt.live.sent.len(), 1);
    let sent = rt.live.sent[0].clone();
    assert_eq!(sent.sigs.len(), 2, "one signature per relay copy");
    let nonce = sent.nonce.expect("a BUY leases a nonce");
    assert!(!nonce.synthetic && nonce.account == pk(0xA0) && nonce.value == [0x11; 32]);
    assert_eq!(rt.landing.nonces.free_count(), 1, "the leased nonce is in flight until the chain rules");
    let deadline = sent.deadline_slot;
    assert!(deadline > 1_002);

    // an unrelated transaction of ours is counted, not matched
    rt.on_own_tx("nope", 1_003, 5, None, &[], -5_000);
    assert_eq!(rt.counters.live.own_tx_unmatched, 1);
    assert_eq!(rt.live.sent.len(), 1);

    // the first copy lands: our own TradeEvent with the real fill opens the position
    // (the engine's live cap clamps the 2 SOL plan to 0.01 SOL — `RiskSnapshot::clamp_size`)
    let mut fill = a_trade(mint, hot, true, 10_000_000, 31_010_000_000, 1_039_665_000_000_000);
    fill.token_amount = 335_000_000_000;
    fill.fee = 95_000;
    rt.on_own_tx(&sent.sigs[0], 1_003, 7, None, &[(3, PumpEvent::Trade(fill.clone()))], -12_200_000);
    assert_eq!(rt.live.sent.len(), 0, "ruled");
    assert_eq!(rt.counters.live.buys_landed, 1);
    assert_eq!(rt.book.positions.len(), 1);
    let p = &rt.book.positions[0];
    assert!(!p.paper && p.tokens_confirmed);
    assert_eq!((p.entry_slot, p.entry_txi, p.tokens, p.sol_in), (1_003, 7, 335_000_000_000, 10_000_000));
    assert_eq!(p.s_net_lam, 10_000_000, "what went into the curve");
    let pid = p.id;
    assert_eq!(rt.counters.live.realised_delta_lamports, -12_200_000, "only matched intents count; the unmatched one did not");
    // the nonce: the chain has not reported its new value yet → a read was asked, the slot waits
    assert_eq!(rt.landing.nonces.free_count(), 1);
    let asked = reads_rx.try_recv().expect("a nonce read");
    assert_eq!(asked.name(), "getAccountInfo");
    // the `nonces` filter delivers the new value with the landed copy's signature → freed
    let mut state = vec![0u8; 80];
    state[0..4].copy_from_slice(&1u32.to_le_bytes());
    state[4..8].copy_from_slice(&1u32.to_le_bytes());
    state[8..40].copy_from_slice(hot.as_ref());
    state[40..72].copy_from_slice(&[0x33; 32]);
    rt.on_nonce_account(pk(0xA0), &state, 1_003, Some(&sent.sigs[0]));
    assert_eq!(rt.counters.live.nonce_changes_seen, 1);
    assert_eq!(rt.landing.nonces.slot_of(&pk(0xA0)).unwrap().value, [0x33; 32]);
    assert_eq!(rt.landing.nonces.free_count(), 2, "the verdict came first, the chain's advance frees the slot");
    // the pending read's reply now says the same and changes nothing
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([pk(0xA0).to_string()]), &serde_json::json!({"result": {"context": {"slot": 1_003}, "value": {"data": [base64_of(&state), "base64"], "owner": "11111111111111111111111111111111", "lamports": 1_500_000}}}));
    assert_eq!(rt.landing.nonces.free_count(), 2);
    assert_eq!(rt.counters.live.nonce_foreign_change, 0);

    // (2) the flip exit: the boundary after the entry slot sends the SELL on the live blockhash
    // (the market trades on the mint feed the observation; our own fill sits inside)
    rt.apply_events(1_003, 7, &[(3, PumpEvent::Trade(fill))]);
    rt.apply_events(1_004, 2, &[(0, PumpEvent::Trade(a_trade(mint, pk(6), true, 500_000_000, 33_500_000_000, 962_000_000_000_000)))]);
    rt.on_slot_boundary(1_005, 5_000);
    let sells: Vec<&crate::runtime::SentIntent> = rt.live.sent.iter().filter(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).collect();
    assert_eq!(sells.len(), 1, "one SELL on the wire: {:?} / refusals {:?}", rt.counters.loop_transitions, rt.counters.build_refusals);
    let sell = sells[0].clone();
    assert_eq!(rt.book.positions[0].state, PosState::Selling);
    assert_eq!(rt.book.positions[0].sell.sends, 1);
    // the paper settle did NOT close it
    rt.on_slot_boundary(1_006, 6_000);
    assert_eq!(rt.book.positions[0].state, PosState::Selling, "no paper close in live mode");
    assert_eq!(rt.counters.positions_closed, 0);
    // the sell's own event closes it with the realised net
    let mut out = a_trade(mint, hot, false, 10_500_000, 33_490_000_000, 962_335_000_000_000);
    out.token_amount = 335_000_000_000;
    out.fee = 100_000;
    out.creator_fee = 31_500;
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, None, &[(2, PumpEvent::Trade(out))], 10_350_000);
    assert_eq!(rt.counters.live.sells_landed, 1);
    assert_eq!(rt.counters.positions_closed, 1);
    assert_eq!(rt.book.positions[0].state, PosState::Closed { slot: 1_006, sol_out: 10_500_000 - 100_000 - 31_500 });
    assert!((rt.counters.pnl_live_sol - (10_368_500.0 - 10_000_000.0) / 1e9).abs() < 1e-12);
    assert_eq!(rt.live.sent.iter().filter(|s| s.intent_id == sell.intent_id).count(), 0);
    let _ = pid;

    // (3) a second BUY whose copy lands and REVERTS is dead, and the nonce stays put until read
    let t2 = a_trigger(mint, lead, 1_010, 2_000_000_000);
    rt.apply_events(1_009, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 300_000_000, 31_700_000_000, 1_016_000_000_000_000)))]);
    assert!(rt.on_trigger(&t2, &list, 1_010, 0, "sig2").is_act(), "{:?}", rt.counters.by_reason);
    assert_eq!(rt.live.sent.len(), 1, "refusals: {:?}", rt.counters.build_refusals);
    let sent2 = rt.live.sent[0].clone();
    rt.on_own_tx(&sent2.sigs[1], 1_011, 9, Some(r#"{"InstructionError":[3,{"Custom":212}]}"#), &[], -5_000);
    assert_eq!(rt.counters.live.buys_failed, 1);
    assert_eq!(rt.counters.live.by_error.get("212"), Some(&1));
    assert_eq!(rt.live.sent.len(), 0);
    assert_eq!(rt.book.positions.len(), 1, "no position from a reverted copy");
    let dead = rt.book.intents.iter().find(|b| b.id == sent2.intent_id).expect("in the book");
    assert!(matches!(dead.phase, crate::exit_loop::IntentPhase::Dead { .. }), "{:?}", dead.phase);

    // (4) a third BUY nobody rules on: past the deadline the close-out asks for the nonce
    while reads_rx.try_recv().is_ok() {}
    let t3 = a_trigger(mint, lead, 1_020, 2_000_000_000);
    rt.apply_events(1_019, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 300_000_000, 32_000_000_000, 1_006_000_000_000_000)))]);
    assert!(rt.on_trigger(&t3, &list, 1_020, 0, "sig3").is_act(), "{:?}", rt.counters.by_reason);
    let sent3 = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Buy(_))).cloned().expect("a third BUY on the wire");
    rt.on_slot_boundary(sent3.deadline_slot + 1, 7_000);
    assert!(reads_rx.try_recv().is_err(), "inside the grace: nothing asked");
    rt.on_slot_boundary(sent3.deadline_slot + 3, 8_000);
    let asked = reads_rx.try_recv().expect("§5.1b step 2: read the nonce");
    assert!(matches!(asked, crate::streams::rpc::RpcMethod::GetAccountInfo { pubkey } if pubkey == sent3.nonce.unwrap().account));
    // the read says "still N" → step 3, a RECLAIM goes out through the service lane
    let mut still = state.clone();
    still[40..72].copy_from_slice(&sent3.nonce.unwrap().value);
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([sent3.nonce.unwrap().account.to_string()]), &serde_json::json!({"result": {"context": {"slot": 1}, "value": {"data": [base64_of(&still), "base64"], "owner": "11111111111111111111111111111111", "lamports": 1_500_000}}}));
    assert_eq!(rt.counters.live.reclaims_sent, 1, "refusals: {:?}; sent: {:?}; pool: {:?}", rt.counters.build_refusals, rt.live.sent.iter().map(|s| (s.intent_id, s.deadline_slot, s.read_in_flight)).collect::<Vec<_>>(), rt.landing.nonces.slots.iter().map(|n| (n.pubkey, n.state, n.value[0])).collect::<Vec<_>>());
    let reclaim = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Reclaim(_))).cloned().expect("the RECLAIM in flight");
    assert_eq!(reclaim.nonce.unwrap().value, sent3.nonce.unwrap().value, "signed against the intent's own N");
    let last = rt.sender.drain().pop().expect("recorded");
    assert_eq!(last.relay, "helius_rpc", "tipless, through the service lane");
    assert_eq!(last.tip_lamports, 0);
    // the RECLAIM lands (the `nonces` filter carries its signature): the BUY is dead
    let mut advanced = state.clone();
    advanced[40..72].copy_from_slice(&[0x44; 32]);
    rt.on_nonce_account(sent3.nonce.unwrap().account, &advanced, 1_040, Some(&reclaim.sigs[0]));
    assert_eq!(rt.counters.live.buys_reclaimed, 1);
    assert!(rt.live.sent.iter().all(|s| s.intent_id != sent3.intent_id && s.intent_id != reclaim.intent_id));
    let dead3 = rt.book.intents.iter().find(|b| b.id == sent3.intent_id).unwrap();
    assert!(matches!(&dead3.phase, crate::exit_loop::IntentPhase::Dead { why } if why == "reclaimed"));
    assert_eq!(rt.landing.nonces.slot_of(&sent3.nonce.unwrap().account).unwrap().value, [0x44; 32]);
    assert_eq!(rt.landing.nonces.slot_of(&sent3.nonce.unwrap().account).unwrap().state, crate::landing::NonceState::Free);
    rt.checkpoint();
    let live_lines = std::fs::read_to_string(&rt.live_path).expect("live lines");
    assert!(live_lines.contains("\"buy_landed\"") && live_lines.contains("\"sell_landed\""));
    // the landing statistic's raw material rides on the buy line: the fill slot's earlier buyers
    // (pk(5) bought at 1_001 — a different slot — so nothing is ahead of our fill at 1_003/7)
    let first = live_lines.lines().find(|l| l.contains("\"buy_landed\"")).unwrap();
    assert!(first.contains("\"k_upper\":0") && first.contains("\"buyers_ahead\":[]"), "{first}");
    assert!(first.contains("\"shortfall_bps\""));
    let _ = std::fs::remove_dir_all(&dir);
}

fn base64_of(b: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(b)
}

/// Live: a sell whose status is still unknown is polled, the position re-armed, and the OLD copies
/// stay on the list — so when the first sell's verdict arrives late it still closes the position,
/// and the second sell's late verdict is noted, never booked twice.
#[test]
fn live_late_sell_verdicts_close_once() {
    use solana_signer::Signer;
    let dir = std::env::temp_dir().join(format!("hft-rt-live-late-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    let engine = EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2");
    let mut tips = BTreeMap::new();
    tips.insert("helius_sender_fra".to_string(), vec![pk(0x71)]);
    tips.insert("jito_fra".to_string(), vec![pk(0x72)]);
    let cfg = RuntimeCfg {
        shadow: false,
        out_dir: dir.to_path_buf(),
        relays: vec!["helius_sender_fra".into(), "jito_fra".into()],
        tip_accounts: tips,
        tip_placeholder: pk(0x7A),
        executor: pk(0xE1),
        v1_record_every: 0,
        list_max_age_s: 7_200,
        config_risk: crate::config::Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0 },
        nonce_pool_size: 4,
        nonce_accounts: vec![pk(0xA0), pk(0xA1)],
        service_relay: "helius_rpc".into(),
        sell_verdict_slots: 4,
        reclaim_grace_slots: 2,
        side_volume_from_registry: false,
        side_volume_cap_lamports: 5_000_000_000,
        reclaim_wait_slots: 8,
        cu_limit_sweep: 50_000,
        run_id: 7,
        live_clock: crate::streams::LiveClock::new(),
    };
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let mut rt = Runtime::new(&dir, "t", Arc::new(engine), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    rt.fee_config = Some(a_fee_config(95, 30));
    rt.landing.nonces = crate::landing::NoncePool::live(vec![(pk(0xA0), [0x11; 32]), (pk(0xA1), [0x22; 32])], 7);
    rt.on_blockhash(1_000, [0xBB; 32]);
    let hot = rt.hot.pubkey();
    let (reads_tx, reads_rx) = std::sync::mpsc::sync_channel(16);
    rt.chain_reads = Some(reads_tx);
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    let create = crate::wire::events::Create {
        name: "t".into(), symbol: "T".into(), mint, bonding_curve: wire::bonding_curve(&mint), user: pk(9), creator: pk(9), timestamp: 0,
        virtual_token_reserves: 1_073_000_000_000_000, virtual_sol_reserves: 30_000_000_000, real_token_reserves: 793_100_000_000_000,
        token_total_supply: 1_000_000_000_000_000, token_program: wire::TOKEN, is_mayhem_mode: Some(false), is_cashback_enabled: Some(false),
        quote_mint: None, virtual_quote_reserves: None, extra_u64: None, is_holder_reward: Some(false), bytes_unread: 0,
    };
    rt.apply_events(1_000, 1, &[(0, PumpEvent::Create(create))]);
    rt.apply_events(1_001, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)))]);
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000);
    assert!(rt.on_trigger(&t, &list, 1_002, 0, "sig").is_act());
    let sent = rt.live.sent[0].clone();
    let mut fill = a_trade(mint, hot, true, 10_000_000, 31_010_000_000, 1_039_665_000_000_000);
    fill.token_amount = 335_000_000_000;
    rt.on_own_tx(&sent.sigs[0], 1_003, 7, None, &[(3, PumpEvent::Trade(fill.clone()))], -12_200_000);
    rt.apply_events(1_003, 7, &[(3, PumpEvent::Trade(fill))]);
    let pid = rt.book.positions[0].id;
    // the first SELL goes out at the flip tick
    rt.on_slot_boundary(1_005, 5_000);
    let first = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("sell 1");
    // its verdict window passes with nothing seen: a status poll goes out
    while reads_rx.try_recv().is_ok() {}
    rt.on_slot_boundary(first.deadline_slot + 3, 6_000);
    let asked = reads_rx.try_recv().expect("a status poll");
    assert!(matches!(&asked, crate::streams::rpc::RpcMethod::GetSignatureStatuses { signatures } if signatures == &first.sigs));
    // the poll says: nothing → the position is re-armed, the old copies STAY listed
    rt.on_live_rpc_reply("getSignatureStatuses", &serde_json::json!([first.sigs.clone()]), &serde_json::json!({"result": {"context": {"slot": 1}, "value": [null, null]}}));
    assert_eq!(rt.counters.live.sells_resent, 1);
    assert_eq!(rt.book.positions[0].state, PosState::Open);
    assert!(rt.live.sent.iter().any(|s| s.intent_id == first.intent_id), "the first sell's copies are still matched");
    // the next boundary sends a SECOND sell
    let slot2 = first.deadline_slot + 4;
    rt.on_slot_boundary(slot2, 7_000);
    let sells: Vec<u64> = rt.live.sent.iter().filter(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).map(|s| s.intent_id).collect();
    assert_eq!(sells.len(), 2, "{sells:?}");
    let second = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. }) && s.intent_id != first.intent_id).cloned().unwrap();
    assert_eq!(rt.book.positions[0].sell.sends, 2);
    // the FIRST sell's verdict arrives late: it closes the position once
    let mut out = a_trade(mint, hot, false, 10_500_000, 33_490_000_000, 962_335_000_000_000);
    out.token_amount = 335_000_000_000;
    out.fee = 100_000;
    rt.on_own_tx(&first.sigs[1], slot2, 3, None, &[(2, PumpEvent::Trade(out.clone()))], 10_350_000);
    assert_eq!(rt.counters.positions_closed, 1);
    assert!(matches!(rt.book.positions[0].state, PosState::Closed { .. }));
    // the SECOND sell can only fail on chain now (nothing left to sell): its verdict changes nothing
    rt.on_own_tx(&second.sigs[0], slot2 + 1, 4, Some(r#"{"InstructionError":[3,{"Custom":6023}]}"#), &[], -5_000);
    assert!(matches!(rt.book.positions[0].state, PosState::Closed { .. }), "a failed late sell never reopens a closed position");
    assert_eq!(rt.counters.positions_closed, 1);
    // and a late LANDED verdict for it (impossible on chain, but the code must not double-book)
    rt.live.sent.push(second.clone());
    rt.on_own_tx(&second.sigs[1], slot2 + 2, 5, None, &[(2, PumpEvent::Trade(out))], 1);
    assert_eq!(rt.counters.positions_closed, 1);
    assert_eq!(rt.counters.live.sells_late_verdict, 1);
    let _ = pid;
    let _ = std::fs::remove_dir_all(&dir);
}

/// A live sender for tests: takes every copy, and refuses the signatures it is told to.
struct RefusingSender(Arc<std::sync::Mutex<std::collections::HashSet<String>>>);

impl crate::landing::sealed::Sealed for RefusingSender {}

impl crate::landing::Sender for RefusingSender {
    fn send(&self, _intent: &crate::landing::Intent, _copy: &crate::landing::CopyRecord, _bytes: &[u8]) -> crate::landing::SendOutcome {
        crate::landing::SendOutcome::Sent
    }
    fn is_refused(&self, sig: &str) -> bool {
        self.0.lock().map(|s| s.contains(sig)).unwrap_or(false)
    }
}

/// A live runtime holding one filled position on `mint` (the setup of `live_late_sell_verdicts_close_once`).
type Refused = Arc<std::sync::Mutex<std::collections::HashSet<String>>>;

fn live_runtime_with_a_position(tag: &str) -> (Runtime, std::sync::mpsc::Receiver<crate::streams::rpc::RpcMethod>, std::path::PathBuf, Pubkey, Refused) {
    let dir = std::env::temp_dir().join(format!("hft-rt-live-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    let engine = EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2");
    let mut tips = BTreeMap::new();
    tips.insert("helius_sender_fra".to_string(), vec![pk(0x71)]);
    tips.insert("jito_fra".to_string(), vec![pk(0x72)]);
    let cfg = RuntimeCfg {
        shadow: false,
        out_dir: dir.to_path_buf(),
        relays: vec!["helius_sender_fra".into(), "jito_fra".into()],
        tip_accounts: tips,
        tip_placeholder: pk(0x7A),
        executor: pk(0xE1),
        v1_record_every: 0,
        list_max_age_s: 7_200,
        config_risk: crate::config::Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0 },
        nonce_pool_size: 4,
        nonce_accounts: vec![pk(0xA0), pk(0xA1)],
        service_relay: "helius_rpc".into(),
        sell_verdict_slots: 4,
        reclaim_grace_slots: 2,
        side_volume_from_registry: false,
        side_volume_cap_lamports: 5_000_000_000,
        reclaim_wait_slots: 8,
        cu_limit_sweep: 50_000,
        run_id: 7,
        live_clock: crate::streams::LiveClock::new(),
    };
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let mut rt = Runtime::new(&dir, "t", Arc::new(engine), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    rt.fee_config = Some(a_fee_config(95, 30));
    rt.landing.nonces = crate::landing::NoncePool::live(vec![(pk(0xA0), [0x11; 32]), (pk(0xA1), [0x22; 32])], 7);
    let refused: Refused = Arc::new(std::sync::Mutex::new(std::collections::HashSet::new()));
    rt.live_sender = Some(Box::new(RefusingSender(refused.clone())));
    rt.on_blockhash(1_000, [0xBB; 32]);
    let hot = { use solana_signer::Signer; rt.hot.pubkey() };
    let (reads_tx, reads_rx) = std::sync::mpsc::sync_channel(64);
    rt.chain_reads = Some(reads_tx);
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    let create = crate::wire::events::Create {
        name: "t".into(), symbol: "T".into(), mint, bonding_curve: wire::bonding_curve(&mint), user: pk(9), creator: pk(9), timestamp: 0,
        virtual_token_reserves: 1_073_000_000_000_000, virtual_sol_reserves: 30_000_000_000, real_token_reserves: 793_100_000_000_000,
        token_total_supply: 1_000_000_000_000_000, token_program: wire::TOKEN, is_mayhem_mode: Some(false), is_cashback_enabled: Some(false),
        quote_mint: None, virtual_quote_reserves: None, extra_u64: None, is_holder_reward: Some(false), bytes_unread: 0,
    };
    rt.apply_events(1_000, 1, &[(0, PumpEvent::Create(create))]);
    rt.apply_events(1_001, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)))]);
    let t = a_trigger(mint, lead, 1_002, 2_000_000_000);
    assert!(rt.on_trigger(&t, &list, 1_002, 0, "sig").is_act());
    let sent = rt.live.sent[0].clone();
    let mut fill = a_trade(mint, hot, true, 10_000_000, 31_010_000_000, 1_039_665_000_000_000);
    fill.token_amount = 335_000_000_000;
    rt.on_own_tx(&sent.sigs[0], 1_003, 7, None, &[(3, PumpEvent::Trade(fill.clone()))], -12_200_000);
    rt.apply_events(1_003, 7, &[(3, PumpEvent::Trade(fill))]);
    assert_eq!(rt.book.positions.len(), 1);
    while reads_rx.try_recv().is_ok() {}
    (rt, reads_rx, dir, mint, refused)
}

/// Live (2026-09-22, position 73): a sell copy the relay REFUSED never counts — the one copy that
/// landed and failed 6005 is the whole verdict, and the position is paused at once (the old rule
/// waited for a copy that could never land and then re-sent every 10 slots, 50 times).
#[test]
fn live_refused_sell_copies_never_hold_the_verdict() {
    let (mut rt, _reads, dir, _mint, refused) = live_runtime_with_a_position("refused");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    assert_eq!(sell.sigs.len(), 2, "two lanes");
    refused.lock().unwrap().insert(sell.sigs[1].clone());
    // the Sender copy lands and reverts 6005: the curve completed under us
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, Some(r#"{"InstructionError":[2,{"Custom":6005}]}"#), &[], -505_001);
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { why: crate::exit_loop::PauseReason::AmmPersistent }), "{:?}", rt.book.positions[0].state);
    assert!(!rt.live.sent.iter().any(|s| s.intent_id == sell.intent_id), "the intent is resolved");
    assert_eq!(rt.counters.positions_paused, 1);
    // no boundary sends again
    rt.on_slot_boundary(1_016, 6_000);
    assert_eq!(rt.book.positions[0].sell.sends, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Live (2026-09-22, position 60): the status poll reads the CODES — every copy failed 2006
/// (`creator_vault` seeds: pump's fee sharing moved the curve's creator) → the curve is re-read,
/// the cache follows the account's creator, and only then does the position sell again.
#[test]
fn live_poll_reads_codes_and_a_moved_creator_is_re_read() {
    use base64::Engine as _;
    let (mut rt, reads, dir, mint, _refused) = live_runtime_with_a_position("creator");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    while reads.try_recv().is_ok() {}
    rt.on_slot_boundary(sell.deadline_slot + 3, 6_000);
    assert!(matches!(reads.try_recv(), Ok(crate::streams::rpc::RpcMethod::GetSignatureStatuses { .. })));
    let err = serde_json::json!({"InstructionError": [2, {"Custom": 2006}]});
    rt.on_live_rpc_reply(
        "getSignatureStatuses",
        &serde_json::json!([sell.sigs.clone()]),
        &serde_json::json!({"result": {"context": {"slot": 1}, "value": [{"slot": 1_007, "err": err, "confirmationStatus": "processed"}, {"slot": 1_008, "err": err}]}}),
    );
    // the verdict: not a re-arm — a curve read, the position waits on it
    assert_eq!(rt.counters.live.sells_resent, 0, "all-failed is a verdict, not 'no status yet'");
    assert_eq!(rt.counters.live.sells_failed, 2);
    assert!(!rt.live.sent.iter().any(|s| s.intent_id == sell.intent_id));
    let pid = rt.book.positions[0].id;
    assert!(rt.live.creator_refresh.contains_key(&pid));
    assert_eq!(rt.book.positions[0].state, PosState::Selling);
    let curve = wire::bonding_curve(&mint);
    assert!(matches!(reads.try_recv(), Ok(crate::streams::rpc::RpcMethod::GetAccountInfo { pubkey }) if pubkey == curve));
    // no send while the read is out
    rt.on_slot_boundary(sell.deadline_slot + 4, 7_000);
    assert_eq!(rt.book.positions[0].sell.sends, 1);
    // the account: the creator moved to a fee-sharing config PDA
    let new_creator = pk(0xC5);
    let mut st = rt.cache.get(&mint).cloned().expect("cached");
    assert_ne!(st.creator, new_creator);
    st.creator = new_creator;
    let data = crate::runtime::build::encode_bonding_curve(&st, 1_000_000_000_000_000);
    let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([curve.to_string()]), &serde_json::json!({"result": {"context": {"slot": 1_012}, "value": {"data": [b64, "base64"], "owner": wire::PUMP.to_string(), "lamports": 1}}}));
    assert_eq!(rt.cache.get(&mint).unwrap().creator, new_creator, "the cache follows the account");
    assert_eq!(rt.counters.live.creator_moves, 1);
    assert!(rt.live.creator_refresh.is_empty());
    assert_eq!(rt.book.positions[0].state, PosState::Open);
    // the next boundary sells again, on the new creator's vault
    rt.on_slot_boundary(sell.deadline_slot + 5, 8_000);
    assert_eq!(rt.book.positions[0].sell.sends, 2);
    let again = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).expect("sell 2").intent_id;
    let vault = wire::creator_vault(&new_creator).to_string();
    { use std::io::Write as _; rt.intents.flush().unwrap(); }
    let line = std::fs::read_to_string(&rt.intents_path).unwrap();
    let last = line.lines().rev().find(|l| l.contains(&format!("\"intent_id\":{again}"))).expect("the second sell's intent line");
    assert!(last.contains(&vault), "the second sell carries creator_vault(new creator)");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Live: a bonding-curve account update on the `curves` filter with `complete` set pauses the
/// position before any curve sell can burn a 6005; an update of a coin nobody holds is ignored.
#[test]
fn live_curve_account_completion_pauses_the_position() {
    let (mut rt, _reads, dir, mint, _refused) = live_runtime_with_a_position("complete");
    let other = pk(0x33);
    let st = rt.cache.get(&mint).cloned().expect("cached");
    let mut done = st.clone();
    done.complete = true;
    let bytes = crate::runtime::build::encode_bonding_curve(&done, 1_000_000_000_000_000);
    rt.on_curve_account(wire::bonding_curve(&other), &bytes, 1_004);
    assert_eq!(rt.counters.live.curve_updates, 0, "a coin nobody holds is ignored");
    rt.on_curve_account(wire::bonding_curve(&mint), &bytes, 1_004);
    assert_eq!(rt.counters.live.curve_updates, 1);
    assert_eq!(rt.counters.live.completed_while_held, 1);
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { why: crate::exit_loop::PauseReason::AmmPersistent }));
    assert!(rt.cache.get(&mint).unwrap().complete);
    rt.on_slot_boundary(1_005, 5_000);
    assert_eq!(rt.book.positions[0].sell.sends, 0, "no curve sell goes out on a completed curve");
    let _ = std::fs::remove_dir_all(&dir);
}
