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
            credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0, max_positions_per_mint: 1 },
        nonce_pool_size: 4,
        nonce_accounts: Vec::new(),
        service_relay: "helius_rpc".into(),
        sell_verdict_slots: 12,
        reclaim_grace_slots: 2,
        guard_mode: crate::guard_rule::GuardMode::Tight,
        reclaim_wait_slots: 8,
        cu_limit_sweep: 50_000,
        burst: None,
        leader_slot_offset: 1,
        slot_leaders_refresh_s: 30,
        slot_leaders_limit: 200,
        buy_envelope: crate::types::EnvelopeKind::Legacy,
        sell_envelope: crate::types::EnvelopeKind::Legacy,
        fee_estimate_poll_ms: 2_000,
        run_id: 7,
        live_clock: crate::streams::LiveClock::new(),
        paper: crate::config::PaperCfg::default(),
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
    // step 3D: the journal was truncated after the shutdown's snapshot
    assert_eq!(std::fs::read_to_string(dir.join(crate::runtime::journal::JOURNAL_FILE)).expect("journal"), "");
    assert_eq!(rt.counters.paper_dropped, 0);
    assert_eq!(rt.counters.log_lines_dropped, 0);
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
    rt.on_rpc_record(zero.to_string().as_bytes(), 0);
    assert!(!rt.shadow_key_funded, "an empty key is the normal case");
    let funded = serde_json::json!({
        "method": "getBalance", "params": [shadow.to_string(), {"commitment": "processed"}],
        "response": {"jsonrpc": "2.0", "id": 2, "result": {"context": {"slot": 2}, "value": 12345}}, "latency_ms": 1
    });
    rt.on_rpc_record(funded.to_string().as_bytes(), 0);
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

/// SPEC §7.6 (SPEC.md:522-524) / §10.6: **the intent is on its way to the disk as `Built`, BEFORE
/// the first copy is sent** — since step 3D as one journal line (`runtime/journal.rs`), not a
/// whole-book snapshot.  The proof is the on-disk journal: the line queued before the send carries
/// the intent with phase `built`, its seed, its nonce and both copy signatures, while the
/// in-memory book has already moved it to `opened` — which can only happen if the append was
/// enqueued first.  `book.json` need not exist yet: no checkpoint ran.
#[test]
fn intent_journaled_before_send() {
    let dir = std::env::temp_dir().join(format!("hft-rt-journal-{}", std::process::id()));
    let (mut rt, _mint, _lead) = a_runtime_with_one_position(&dir);
    assert_eq!(rt.counters.intents_built, 1);
    assert_eq!(rt.sender.len(), 2, "the copies were recorded — the send happened");
    // in memory the phase has moved on
    assert!(matches!(rt.book.intents[0].phase, crate::exit_loop::IntentPhase::Opened { .. }));
    let id = rt.book.intents[0].id;
    let nonce = rt.book.intents[0].nonce.expect("a BUY leases a nonce");
    assert_eq!(rt.counters.journal_appends, 1);
    rt.writer.finish();
    assert!(!dir.join("book.json").exists(), "no snapshot was queued on the trigger path");
    let text = std::fs::read_to_string(dir.join(crate::runtime::journal::JOURNAL_FILE)).expect("the journal was written before the send");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 1, "one intent, one line");
    let line: crate::runtime::journal::JournalLine = serde_json::from_str(lines[0]).expect("the line parses");
    assert_eq!(line.intent.id, id);
    assert_eq!(line.intent.phase, crate::exit_loop::IntentPhase::Built, "the line taken BEFORE the send must show `built`");
    assert_eq!(line.intent.seed.len(), 12, "and its seed, which a restart must not reuse");
    assert_eq!(line.intent.nonce, Some(nonce));
    assert_eq!(line.intent.copy_sigs.len(), 2, "every copy's signature is known before the send");
    assert_eq!(line.next_intent_id, id + 1);
    let slot = line.nonce_slot.expect("the leased slot rides along");
    assert_eq!((slot.pubkey, slot.state), (nonce, crate::landing::NonceState::InFlight(id)));
    // the plan's size bound: a five-copy line stays under a kilobyte; this two-copy one is
    // measured here so a growth of the record is noticed
    assert!(lines[0].len() < 1_024, "the journal line is {} bytes", lines[0].len());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Step 3D: the trigger path queues no whole-book snapshot any more — only the journal append.
#[test]
fn no_snapshot_on_the_trigger_path() {
    let dir = std::env::temp_dir().join(format!("hft-rt-nosnap-{}", std::process::id()));
    let (rt, _mint, _lead) = a_runtime_with_one_position(&dir);
    assert_eq!(rt.counters.book_snapshots, 0, "the whole-book write left the trigger path");
    assert_eq!(rt.counters.journal_appends, 1);
    assert_eq!(rt.counters.log_lines_dropped, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The checkpoint writes the snapshot and THEN empties the journal (the writer's FIFO): after it
/// the intent is in `book.json` and the journal file exists, empty.
#[test]
fn checkpoint_truncates_the_journal_after_the_snapshot() {
    let dir = std::env::temp_dir().join(format!("hft-rt-truncate-{}", std::process::id()));
    let (mut rt, _mint, _lead) = a_runtime_with_one_position(&dir);
    let id = rt.book.intents[0].id;
    rt.checkpoint();
    assert_eq!(rt.counters.book_snapshots, 1);
    rt.writer.finish();
    let text = std::fs::read_to_string(dir.join("book.json")).expect("the checkpoint's snapshot");
    let v: serde_json::Value = serde_json::from_str(&text).expect("book.json parses");
    assert!(v["intents"].as_array().unwrap().iter().any(|i| i["id"] == id), "the intent is in the snapshot");
    let journal = std::fs::read_to_string(dir.join(crate::runtime::journal::JOURNAL_FILE)).expect("the journal file stays");
    assert!(journal.is_empty(), "truncated after the snapshot landed: {journal:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The crash rule end to end: a run acts, its journal line lands, and the process ends WITHOUT a
/// checkpoint.  The next run on the same `out_dir` folds the line: the intent is in its book as
/// `built`, the seed is used, the next intent id is past it — and the journal is emptied by the
/// first checkpoint once the snapshot carries it.
#[test]
fn journal_recovers_a_sent_intent_at_restart() {
    let dir = std::env::temp_dir().join(format!("hft-rt-restart-{}", std::process::id()));
    let (id, seed) = {
        let (rt, _mint, _lead) = a_runtime_with_one_position(&dir);
        let b = &rt.book.intents[0];
        (b.id, b.seed.clone())
        // dropped here without `finish_writes`: the writer joins on drop (the append is on the
        // disk), no snapshot was ever written
    };
    assert!(!dir.join("book.json").exists());
    let mut rt = a_runtime(&dir);
    assert_eq!(rt.counters.journal_folded_at_start, 1, "the sent intent came back from the journal");
    assert_eq!(rt.counters.journal_torn_tail, 0);
    let back = rt.book.intents.iter().find(|b| b.id == id).expect("the intent is in the book");
    assert_eq!(back.phase, crate::exit_loop::IntentPhase::Built);
    assert_eq!(back.seed, seed);
    assert!(rt.book.seeds_used.contains(seed.as_bytes()), "its seed is used");
    assert_eq!(rt.book.next_intent_id, id + 1);
    assert_eq!(rt.landing.next_intent_id, id + 1, "the next BUY gets a fresh id and seed");
    // the first checkpoint moves it into the snapshot and empties the journal
    rt.checkpoint();
    rt.writer.finish();
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("book.json")).unwrap()).unwrap();
    assert!(v["intents"].as_array().unwrap().iter().any(|i| i["id"] == id && i["seed"] == seed));
    assert!(std::fs::read_to_string(dir.join(crate::runtime::journal::JOURNAL_FILE)).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Step 3D (D2): for a coin the cache has seen, the whole trigger path — decide, build every
/// copy, sign, record, open the paper position — runs NO program-derived-address loop: the
/// coin's addresses were derived once when its `CreateEvent` entered the cache, ours once at
/// start.  `wire::pda_derivations()` counts this thread's loops.  Without the lead's token
/// account on the trigger the guard derives that one ATA and nothing else.
#[test]
fn build_buy_derives_no_pda_with_cached_addrs() {
    let dir = std::env::temp_dir().join(format!("hft-rt-nopda-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mut rt = a_runtime(&dir);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    let act = |rt: &mut Runtime, mint: Pubkey, slot: u64, lead_token_account: Option<Pubkey>| -> u64 {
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
        assert!(rt.cache.addrs(&mint).is_some(), "the create derived the coin's addresses");
        let mut t = a_trigger(mint, lead, slot + 2, 2_000_000_000);
        t.lead_token_account = lead_token_account;
        let before = wire::pda_derivations();
        let d = rt.on_trigger(&t, &list, slot + 2, 0, "sig");
        assert!(d.is_act(), "the buy must act: {:?}", rt.counters.build_refusals);
        wire::pda_derivations() - before
    };
    assert_eq!(act(&mut rt, pk(0xA1), 1_000, Some(pk(6))), 0, "a cached coin: no PDA loop between the trigger and the send");
    assert_eq!(rt.counters.copies_recorded, 2, "two copies were signed off the one shared instruction list");
    assert!(act(&mut rt, pk(0xA2), 2_000, None) <= 1, "without the lead's token account only the guard's ATA is derived");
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
    rt.on_gap(1_002, None);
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
            config_risk: crate::config::Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0, max_positions_per_mint: 1 },
            nonce_pool_size: 4,
            nonce_accounts: Vec::new(),
            service_relay: "helius_rpc".into(),
            sell_verdict_slots: 12,
            reclaim_grace_slots: 2,
        guard_mode: crate::guard_rule::GuardMode::Tight,
            reclaim_wait_slots: 8,
            cu_limit_sweep: 50_000,
            burst: None,
            leader_slot_offset: 1,
            slot_leaders_refresh_s: 30,
            slot_leaders_limit: 200,
        buy_envelope: crate::types::EnvelopeKind::Legacy,
        sell_envelope: crate::types::EnvelopeKind::Legacy,
        fee_estimate_poll_ms: 2_000,
            run_id: 7,
            live_clock: crate::streams::LiveClock::new(),
            paper: crate::config::PaperCfg::default(),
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
            config_risk: crate::config::Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0, max_positions_per_mint: 1 },
            nonce_pool_size: 4,
            nonce_accounts: vec![n0, n1],
            service_relay: "helius_rpc".into(),
            sell_verdict_slots: 12,
            reclaim_grace_slots: 2,
        guard_mode: crate::guard_rule::GuardMode::Tight,
            reclaim_wait_slots: 8,
            cu_limit_sweep: 50_000,
            burst: None,
            leader_slot_offset: 1,
            slot_leaders_refresh_s: 30,
            slot_leaders_limit: 200,
        buy_envelope: crate::types::EnvelopeKind::Legacy,
        sell_envelope: crate::types::EnvelopeKind::Legacy,
        fee_estimate_poll_ms: 2_000,
            run_id: 7,
            live_clock: crate::streams::LiveClock::new(),
            paper: crate::config::PaperCfg::default(),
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
    // the live log is the writer thread's (step 3D): the checkpoint queued its flush, wait for it
    rt.writer.sync();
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
        config_risk: crate::config::Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0, max_positions_per_mint: 1 },
        nonce_pool_size: 4,
        nonce_accounts: vec![pk(0xA0), pk(0xA1)],
        service_relay: "helius_rpc".into(),
        sell_verdict_slots: 4,
        reclaim_grace_slots: 2,
        guard_mode: crate::guard_rule::GuardMode::Tight,
        reclaim_wait_slots: 8,
        cu_limit_sweep: 50_000,
        burst: None,
        leader_slot_offset: 1,
        slot_leaders_refresh_s: 30,
        slot_leaders_limit: 200,
        buy_envelope: crate::types::EnvelopeKind::Legacy,
        sell_envelope: crate::types::EnvelopeKind::Legacy,
        fee_estimate_poll_ms: 2_000,
        run_id: 7,
        live_clock: crate::streams::LiveClock::new(),
        paper: crate::config::PaperCfg::default(),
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
    // and a late LANDED verdict for it (impossible on chain, but the code must not double-book).
    // Review F5 (2026-10-03): this fixture's two sells are the SAME bytes (one blockhash, one
    // price, the test `Global`'s recipients equal at both intent ids), so `second.sigs[1]` is the
    // signature that already landed as `first.sigs[1]` — delivered again, it is ignored before
    // anything books (until F5 it reached the late-verdict path below as a second landing)
    assert_eq!(second.sigs, first.sigs, "the fixture's two sells sign the same bytes");
    rt.live.sent.push(second.clone());
    rt.on_own_tx(&second.sigs[1], slot2 + 2, 5, None, &[(2, PumpEvent::Trade(out.clone()))], 1);
    assert_eq!(rt.counters.positions_closed, 1);
    assert_eq!((rt.counters.live.own_tx_duplicate, rt.counters.live.sells_late_verdict), (1, 0));
    // a landed copy with a signature of its own takes the late-verdict path: noted, not booked
    let mut late = second.clone();
    late.sigs = vec!["a-late-copy".into()];
    rt.live.sent.push(late);
    rt.on_own_tx("a-late-copy", slot2 + 2, 6, None, &[(2, PumpEvent::Trade(out))], 1);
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
        config_risk: crate::config::Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0, max_positions_per_mint: 1 },
        nonce_pool_size: 4,
        nonce_accounts: vec![pk(0xA0), pk(0xA1)],
        service_relay: "helius_rpc".into(),
        sell_verdict_slots: 4,
        reclaim_grace_slots: 2,
        guard_mode: crate::guard_rule::GuardMode::Tight,
        reclaim_wait_slots: 8,
        cu_limit_sweep: 50_000,
        burst: None,
        leader_slot_offset: 1,
        slot_leaders_refresh_s: 30,
        slot_leaders_limit: 200,
        buy_envelope: crate::types::EnvelopeKind::Legacy,
        sell_envelope: crate::types::EnvelopeKind::Legacy,
        fee_estimate_poll_ms: 2_000,
        run_id: 7,
        live_clock: crate::streams::LiveClock::new(),
        paper: crate::config::PaperCfg::default(),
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
    // the intents log is the writer thread's (step 3D): flush it and wait
    rt.writer.sync();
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
    // 2026-10-02 (DECISIONS 90): a price move of the held coin, and of a cached coin nobody
    // holds, changes no position, so no whole-book write is queued on the hot thread
    let snaps = rt.counters.book_snapshots;
    let moving = crate::runtime::build::encode_bonding_curve(&st, 1_000_000_000_000_000);
    rt.on_curve_account(wire::bonding_curve(&mint), &moving, 1_003);
    let cached = pk(0x34);
    seed_coin(&mut rt, cached, 1_000);
    let cached_bytes = crate::runtime::build::encode_bonding_curve(rt.cache.get(&cached).expect("seeded"), 1_000_000_000_000_000);
    rt.on_curve_account(wire::bonding_curve(&cached), &cached_bytes, 1_003);
    assert_eq!(rt.counters.live.curve_updates, 2, "both updates were followed");
    assert_eq!(rt.counters.book_snapshots, snaps, "no position changed: no book write");
    assert!(matches!(rt.book.positions[0].state, PosState::Open));
    rt.on_curve_account(wire::bonding_curve(&mint), &bytes, 1_004);
    assert_eq!(rt.counters.live.curve_updates, 3);
    assert_eq!(rt.counters.book_snapshots, snaps + 1, "the pause changed the book: one write");
    assert_eq!(rt.counters.live.completed_while_held, 1);
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { why: crate::exit_loop::PauseReason::AmmPersistent }));
    assert!(rt.cache.get(&mint).unwrap().complete);
    rt.on_slot_boundary(1_005, 5_000);
    assert_eq!(rt.book.positions[0].sell.sends, 0, "no curve sell goes out on a completed curve");
    let _ = std::fs::remove_dir_all(&dir);
}

// ================================================================== step 3B (2026-09-30): the v1 envelope, the fee rule

/// The create + first trade that make `mint` a known coin at `slot` (the same fixture the other
/// tests seed by hand).
fn seed_coin(rt: &mut Runtime, mint: Pubkey, slot: u64) {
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
}

/// A shadow runtime on a given engine with a given buy envelope (the shipped `a_runtime` is
/// legacy on the research engine, which carries no loaded-data key).
fn a_runtime_on(dir: &std::path::Path, engine: EngineConfig, buy_envelope: crate::types::EnvelopeKind) -> Runtime {
    let mut rt = a_runtime(dir);
    let mut cfg = rt.cfg.clone();
    cfg.buy_envelope = buy_envelope;
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).expect("mkdir");
    rt = Runtime::new(dir, "t", Arc::new(engine), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    rt
}

fn engine_v2_text() -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    std::fs::read_to_string(root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2")
}

/// A v1 BUY builds from the engine's keys: every copy is a v1 message whose config carries the
/// engine's CU limit, the copy's own priority and the loaded-data limit of the coin's token
/// program; no second record is written (the sent form is v1 already); and the same run on an
/// engine without the key refuses the build by name instead of guessing a limit.
#[test]
fn a_v1_buy_builds_with_the_engine_limits_and_refuses_without_them() {
    let dir = std::env::temp_dir().join(format!("hft-rt-v1-{}", std::process::id()));
    let v2 = EngineConfig::parse(&engine_v2_text(), std::path::Path::new("<v2>")).expect("v2");
    let limits = v2.landing.loaded_data_limit_buy.expect("v2 carries the key");
    let cu = v2.landing.cu_limit_buy.expect("cu");
    let mut rt = a_runtime_on(&dir, v2, crate::types::EnvelopeKind::V1);
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    seed_coin(&mut rt, mint, 1_000);
    let d = rt.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), &list, 1_002, 0, "sig");
    assert!(d.is_act(), "{d:?} / {:?}", rt.counters.build_refusals);
    assert_eq!((rt.counters.intents_built, rt.counters.buys_v1, rt.counters.v1_records), (1, 1, 0), "one v1 intent, no second record");
    let sent = rt.sender.drain();
    assert_eq!(sent.len(), 2, "one copy per relay");
    for s in &sent {
        // W/hot guards with three accounts: the legacy form is 1,164 B (`cu.md:111`), the v1
        // form 26 B less (two ComputeBudget instructions out, the config in)
        assert_eq!(s.bytes_len, 1_138, "the guarded v1 buy's wire");
    }
    rt.finish_writes();
    let intents = std::fs::read_to_string(&rt.intents_path).expect("intents");
    assert_eq!(intents.lines().count(), 1);
    let line: serde_json::Value = serde_json::from_str(intents.lines().next().unwrap()).expect("json");
    assert_eq!(line["envelope"], "v1");
    assert!(line.get("fee_source").is_none(), "the rule is off: no fee fields on the line");
    let roles: Vec<String> = line["index_map"].as_array().unwrap().iter().map(|p| p[0].as_str().unwrap().to_string()).collect();
    assert_eq!(roles, vec!["AdvanceNonce", "Guard", "CreateSeed", "Init3", "Buy", "Tip"]);
    // the signed bytes carry the config the engine wrote: the coin is a legacy-Token coin
    use base64::Engine as _;
    let wire = base64::engine::general_purpose::STANDARD.decode(line["signed_tx_base64"].as_str().unwrap()).expect("b64");
    let view = crate::envelope::TxView::parse(&wire).expect("a v1 wire parses");
    assert_eq!(view.envelope, crate::types::EnvelopeKind::V1);
    let cfg = view.v1_config.expect("config");
    assert_eq!((cfg.compute_unit_limit, cfg.loaded_accounts_data_size_limit), (Some(cu), Some(limits.token)));
    assert_eq!(cfg.priority_fee, Some(rt.engine.landing.priority_fee.0), "the rung, as the rule is off");
    let _ = std::fs::remove_dir_all(&dir);
    // the research engine has no loaded-data key: a v1 run refuses the build, by name, and
    // leaves nothing behind (the nonce and seed go back)
    let dir2 = std::env::temp_dir().join(format!("hft-rt-v1-nokey-{}", std::process::id()));
    let mut rt2 = a_runtime_on(&dir2, engine(), crate::types::EnvelopeKind::V1);
    assert!(rt2.engine.landing.loaded_data_limit_buy.is_none());
    assert!(rt2.engine.check_envelopes(crate::types::EnvelopeKind::V1, crate::types::EnvelopeKind::Legacy).is_err(), "main refuses the start");
    seed_coin(&mut rt2, mint, 1_000);
    let d = rt2.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), &list, 1_002, 0, "sig");
    assert!(!d.is_act() || rt2.counters.intents_built == 0, "no intent without the key: {d:?}");
    assert_eq!(rt2.counters.build_refusals.get("v1_loaded_data_limit_missing"), Some(&1), "{:?}", rt2.counters.build_refusals);
    assert_eq!(rt2.landing.nonces.free_count(), 4, "the nonce came back");
    let _ = std::fs::remove_dir_all(&dir2);
}

/// The fee rule: OFF (every shipped file) bids the rung and writes no fee field; ON with the
/// estimate source it asks `getPriorityFeeEstimate` on the ops tick (one job per poll
/// interval), reads the reply as a kind-5 record, prices the next buy from it (estimate ×
/// CU limit × the lead's premium, clamped to the rung and the cap), ignores a stale estimate,
/// and writes how it priced on the intent line.
#[test]
fn the_fee_rule_off_bids_the_rung_and_on_reads_the_estimate_record() {
    let dir = std::env::temp_dir().join(format!("hft-rt-feerule-{}", std::process::id()));
    let mut v: serde_json::Value = serde_json::from_str(&engine_v2_text()).expect("json");
    v["landing"]["priority_fee_lamports"]["buy"] = serde_json::json!(1_800_000);
    let off = EngineConfig::parse(&v.to_string(), std::path::Path::new("<off>")).expect("off");
    let mut rt = a_runtime_on(&dir, off, crate::types::EnvelopeKind::Legacy);
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    // off: no ask, whatever the tick
    let (tx, rx) = std::sync::mpsc::sync_channel::<crate::streams::rpc::RpcMethod>(8);
    rt.chain_reads = Some(tx);
    rt.maybe_ask_fee_estimate(10_000_000_000);
    assert!(rx.try_recv().is_err(), "the rule is off: nothing asked");
    seed_coin(&mut rt, mint, 1_000);
    assert!(rt.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), &list, 1_002, 0, "sig").is_act());
    let sent = rt.sender.drain();
    assert!(sent.iter().all(|s| s.priority_fee_lamports == 1_800_000), "off: the rung on every copy");
    assert_eq!(rt.counters.fee_rule_applied, 0);
    let _ = std::fs::remove_dir_all(&dir);

    // on, with the estimate source
    v["landing"]["priority_fee_rule"]["enabled"] = serde_json::json!(true);
    let on = EngineConfig::parse(&v.to_string(), std::path::Path::new("<on>")).expect("on");
    assert!(on.landing.priority_fee_rule.as_ref().unwrap().polls_estimate());
    let dir = std::env::temp_dir().join(format!("hft-rt-feerule-on-{}", std::process::id()));
    let mut rt = a_runtime_on(&dir, on, crate::types::EnvelopeKind::Legacy);
    let (tx, rx) = std::sync::mpsc::sync_channel::<crate::streams::rpc::RpcMethod>(8);
    rt.chain_reads = Some(tx);
    // the ops tick asks once per poll interval (2 s in the test config): three ticks, two asks
    rt.maybe_ask_fee_estimate(10_000_000_000);
    rt.maybe_ask_fee_estimate(10_500_000_000);
    rt.maybe_ask_fee_estimate(12_100_000_000);
    let asked: Vec<crate::streams::rpc::RpcMethod> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(matches!(&asked[0], crate::streams::rpc::RpcMethod::GetPriorityFeeEstimate { account_keys, lookback_slots: 150 } if account_keys.len() == 1 && account_keys[0] == wire::PUMP));
    // the reply arrives as a kind-5 record at record time 12.2 s: high = 30M µlamports/CU
    let reply = serde_json::json!({"method": "getPriorityFeeEstimate", "params": [{}], "response": {"result": {"priorityFeeEstimate": 1.0, "priorityFeeLevels": {"min": 0.0, "low": 1.0, "medium": 2.0, "high": 30000000.0, "veryHigh": 5.0, "unsafeMax": 6.0}}}, "latency_ms": 3});
    rt.on_rpc_record(reply.to_string().as_bytes(), 12_200_000_000);
    assert_eq!(rt.counters.fee_estimate_updates, 1);
    assert_eq!(rt.fee_estimate.map(|e| e.micro_per_cu), Some(30_000_000));
    // an error reply leaves the last estimate standing
    rt.on_rpc_record(serde_json::json!({"method": "getPriorityFeeEstimate", "params": [{}], "response": {"error": "x"}, "latency_ms": 3}).to_string().as_bytes(), 12_300_000_000);
    assert_eq!((rt.counters.fee_estimate_updates, rt.fee_estimate.map(|e| e.micro_per_cu)), (1, Some(30_000_000)));
    seed_coin(&mut rt, mint, 1_000);
    // a trigger 1 s after the reply: fresh → 30M × 105,000 / 1e6 = 3.15M lamports × low 1.0
    let mut t = a_trigger(mint, lead, 1_002, 2_000_000_000);
    t.recv_unix_ns = 13_200_000_000;
    assert!(rt.on_trigger(&t, &list, 1_002, 0, "sig").is_act(), "{:?}", rt.counters.build_refusals);
    let sent = rt.sender.drain();
    assert_eq!(sent.len(), 2);
    assert!(sent.iter().all(|s| s.priority_fee_lamports == 3_150_000), "{:?}", sent.iter().map(|s| s.priority_fee_lamports).collect::<Vec<_>>());
    assert_eq!(rt.counters.fee_rule_applied, 1);
    // a lead whose hint says `high`: × 2.5 = 7.875M, under the 8.8M cap
    let lead_high = pk(0x44);
    let hinted = serde_json::json!({"entries": [{"address": lead_high.to_string(), "role": "wallet", "class": "hot", "group": "g", "status": "listed", "bot_hints": {"contention_tercile": "high", "contention_share": 0.95}}]}).to_string();
    let list_high = ListSnapshot::parse(hinted, std::path::Path::new("<t>"), 0).expect("list");
    let mint2 = pk(2);
    seed_coin(&mut rt, mint2, 1_000);
    let mut t2 = a_trigger(mint2, lead_high, 1_002, 2_000_000_000);
    t2.recv_unix_ns = 13_300_000_000;
    assert!(rt.on_trigger(&t2, &list_high, 1_002, 0, "sig2").is_act(), "{:?}", rt.counters.build_refusals);
    let sent = rt.sender.drain();
    assert!(sent.iter().all(|s| s.priority_fee_lamports == 7_875_000), "{:?}", sent.iter().map(|s| s.priority_fee_lamports).collect::<Vec<_>>());
    // a trigger 5 s after the reply: stale (max age 3 s) → the rung × low 1.0 = 1.8M
    let mint3 = pk(3);
    seed_coin(&mut rt, mint3, 1_000);
    let mut t3 = a_trigger(mint3, lead, 1_002, 2_000_000_000);
    t3.recv_unix_ns = 17_300_000_000;
    assert!(rt.on_trigger(&t3, &list, 1_002, 0, "sig3").is_act(), "{:?}", rt.counters.build_refusals);
    let sent = rt.sender.drain();
    assert!(sent.iter().all(|s| s.priority_fee_lamports == 1_800_000), "{:?}", sent.iter().map(|s| s.priority_fee_lamports).collect::<Vec<_>>());
    rt.finish_writes();
    let intents = std::fs::read_to_string(&rt.intents_path).expect("intents");
    let all: Vec<serde_json::Value> = intents.lines().map(|l| serde_json::from_str(l).expect("json")).collect();
    // intent 0 also has its every-50th v1 second record (legacy runs keep it): four lines, the
    // three sent forms carry the fee fields, the record repeats intent 0's
    assert_eq!(all.len(), 4, "{all:?}");
    assert_eq!(all[1]["envelope"], "v1");
    assert_eq!(all[1]["fee_source"], all[0]["fee_source"]);
    let lines: Vec<&serde_json::Value> = all.iter().filter(|l| l["envelope"] == "legacy").collect();
    assert_eq!(lines.len(), 3);
    assert_eq!((lines[0]["fee_source"].as_str(), lines[0]["estimate_micro_per_cu"].as_u64(), lines[0]["estimate_age_ms"].as_u64(), lines[0]["contention_tercile"].as_str()), (Some("estimate"), Some(30_000_000), Some(1_000), Some("low")));
    assert_eq!((lines[1]["fee_source"].as_str(), lines[1]["contention_tercile"].as_str()), (Some("estimate"), Some("high")));
    assert_eq!((lines[2]["fee_source"].as_str(), lines[2]["estimate_micro_per_cu"].as_u64(), lines[2]["contention_tercile"].as_str()), (Some("flat_premium"), None, Some("low")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A list whose one lead carries every hint the per-lead guard can read (the scorer's
/// `contention_tercile`, `contention_share`, `expected_g_sol_p50`) plus, when given, a registry
/// side volume — the inputs `per_lead` prices on and `tight` must ignore.
fn hinted_list(lead: Pubkey, tercile: Option<&str>, g_sol: Option<f64>, side_sol_lamports: Option<u64>) -> std::sync::Arc<ListSnapshot> {
    let mut hints = serde_json::Map::new();
    if let Some(t) = tercile {
        hints.insert("contention_tercile".into(), serde_json::json!(t));
        hints.insert("contention_share".into(), serde_json::json!(0.95));
    }
    if let Some(g) = g_sol {
        hints.insert("expected_g_sol_p50".into(), serde_json::json!(g));
    }
    let text = serde_json::json!({"entries": [{"address": lead.to_string(), "role": "wallet", "class": "hot", "group": "g", "status": "listed", "bot_hints": hints}]}).to_string();
    let mut s = ListSnapshot::parse(text, std::path::Path::new("<t>"), 0).expect("list");
    if let Some(v) = side_sol_lamports {
        std::sync::Arc::get_mut(&mut s).expect("fresh").side_sol_lamports.insert(lead, v);
    }
    s
}

/// One shadow runtime on `engine_text` with the given guard mode, one hot trigger of 2 SOL on
/// a fresh coin, and what it wrote: the decision line, the intent line (the sent form only).
fn one_guarded_buy(tag: &str, engine_text: &str, mode: crate::guard_rule::GuardMode, list: &std::sync::Arc<ListSnapshot>, lead: Pubkey) -> (serde_json::Value, serde_json::Value) {
    let dir = std::env::temp_dir().join(format!("hft-rt-guard-{tag}-{}", std::process::id()));
    let engine = EngineConfig::parse(engine_text, std::path::Path::new("<e>")).expect("engine");
    let mut rt = a_runtime_on(&dir, engine, crate::types::EnvelopeKind::Legacy);
    rt.cfg.guard_mode = mode;
    let mint = pk(1);
    seed_coin(&mut rt, mint, 1_000);
    let d = rt.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), list, 1_002, 0, "sig");
    assert!(d.is_act(), "{tag}: {d:?} / {:?}", rt.counters.build_refusals);
    assert_eq!(rt.counters.intents_built, 1, "{tag}");
    rt.finish_writes();
    let decisions = std::fs::read_to_string(&rt.decisions_path).expect("decisions");
    let decision: serde_json::Value = decisions.lines().map(|l| serde_json::from_str(l).expect("json")).find(|v: &serde_json::Value| v["ev"] == "decision").expect("a decision line");
    let intents = std::fs::read_to_string(&rt.intents_path).expect("intents");
    let intent: serde_json::Value = intents.lines().map(|l| serde_json::from_str(l).expect("json")).find(|v: &serde_json::Value| v["envelope"] == "legacy").expect("the sent form");
    let _ = std::fs::remove_dir_all(&dir);
    (decision, intent)
}

/// Step 3E: `tight` (every shipped config) is today's guard to the byte — the same unsigned
/// message and expected fill whether the lead carries every hint and a registry side volume or
/// nothing at all, no guard field on the decision line, `side_sol_lamports` 0 — and `per_lead`
/// on an engine whose block is bare (the tight defaults) builds those same bytes, only now the
/// decision line says what the rule read.
#[test]
fn guard_rule_tight_builds_todays_bytes() {
    use crate::guard_rule::GuardMode;
    let lead = pk(4);
    let v2 = engine_v2_text();
    let hinted = hinted_list(lead, Some("high"), Some(3.0), Some(2_000_000_000));
    let plain = a_list(lead, "hot");
    let (d_hinted, i_hinted) = one_guarded_buy("tight-hinted", &v2, GuardMode::Tight, &hinted, lead);
    let (d_plain, i_plain) = one_guarded_buy("tight-plain", &v2, GuardMode::Tight, &plain, lead);
    assert_eq!(i_hinted["unsigned_hash"], i_plain["unsigned_hash"], "tight ignores the hints and the registry");
    assert_eq!(i_hinted["expected_fill"], i_plain["expected_fill"]);
    assert!(i_hinted["expected_fill"].as_u64().unwrap() > 0);
    for d in [&d_hinted, &d_plain] {
        assert_eq!(d["side_sol_lamports"], 0, "{d}");
        assert!(d.get("strangers_sol_lamports").is_none() && d.get("strangers_admitted").is_none() && d.get("guard_tercile").is_none(), "tight writes no guard field: {d}");
    }
    // per_lead on a bare block: the same bytes, the rule's reading on the line
    let mut bare: serde_json::Value = serde_json::from_str(&v2).expect("json");
    bare["landing"]["guard_rule"] = serde_json::json!({"derivation": "test: bare block = the tight defaults"});
    let (d_bare, i_bare) = one_guarded_buy("per-lead-bare", &bare.to_string(), GuardMode::PerLead, &hinted, lead);
    assert_eq!(i_bare["unsigned_hash"], i_hinted["unsigned_hash"], "the defaults reproduce the tight guard exactly");
    assert_eq!((d_bare["side_sol_lamports"].as_u64(), d_bare["strangers_sol_lamports"].as_u64(), d_bare["strangers_admitted"].as_u64(), d_bare["guard_tercile"].as_str()), (Some(0), Some(0), Some(0), Some("high")));
}

/// Step 3E: `per_lead` on the shipped block prices a high-tercile lead behind its side wallets
/// and one stranger of its expected inflow (a lower fill than tight, both recorded on the
/// decision line); a low lead gets its side wallets only; a lead with no hint and no registry
/// row prices exactly as tight — the rule widens only where it says.
#[test]
fn guard_rule_per_lead_widens_only_high() {
    use crate::guard_rule::GuardMode;
    let lead = pk(4);
    let v2 = engine_v2_text();
    let e = EngineConfig::parse(&v2, std::path::Path::new("<v2>")).expect("v2");
    assert!(e.check_guard_mode(GuardMode::PerLead).is_ok(), "the shipped file carries the block");
    let (_, i_tight) = one_guarded_buy("pl-tight", &v2, GuardMode::Tight, &a_list(lead, "hot"), lead);
    let fill_tight = i_tight["expected_fill"].as_u64().unwrap();
    // high: side 2 SOL + one stranger of 3 SOL
    let high = hinted_list(lead, Some("high"), Some(3.0), Some(2_000_000_000));
    let (d_high, i_high) = one_guarded_buy("pl-high", &v2, GuardMode::PerLead, &high, lead);
    let fill_high = i_high["expected_fill"].as_u64().unwrap();
    assert!(fill_high < fill_tight, "5 SOL projected behind the trigger lowers the quote: {fill_high} vs {fill_tight}");
    assert_eq!((d_high["side_sol_lamports"].as_u64(), d_high["strangers_sol_lamports"].as_u64(), d_high["strangers_admitted"].as_u64(), d_high["guard_tercile"].as_str()), (Some(2_000_000_000), Some(3_000_000_000), Some(1), Some("high")));
    assert_ne!(i_high["unsigned_hash"], i_tight["unsigned_hash"]);
    // low: the same hints, side wallets only
    let low = hinted_list(lead, Some("low"), Some(3.0), Some(2_000_000_000));
    let (d_low, i_low) = one_guarded_buy("pl-low", &v2, GuardMode::PerLead, &low, lead);
    let fill_low = i_low["expected_fill"].as_u64().unwrap();
    assert!(fill_high < fill_low && fill_low < fill_tight, "{fill_high} < {fill_low} < {fill_tight}");
    assert_eq!((d_low["side_sol_lamports"].as_u64(), d_low["strangers_sol_lamports"].as_u64(), d_low["strangers_admitted"].as_u64(), d_low["guard_tercile"].as_str()), (Some(2_000_000_000), Some(0), Some(0), Some("low")));
    // the share alone, through the engine's bounds (0.95 ≥ 0.80 → high)
    let mut by_share = hinted_list(lead, Some("high"), Some(3.0), Some(2_000_000_000));
    {
        let s = std::sync::Arc::get_mut(&mut by_share).expect("fresh");
        s.entries[0].contention_tercile = None;
    }
    let (d_share, i_share) = one_guarded_buy("pl-share", &v2, GuardMode::PerLead, &by_share, lead);
    assert_eq!(i_share["unsigned_hash"], i_high["unsigned_hash"], "the share through the bounds prices like the explicit tercile");
    assert_eq!(d_share["guard_tercile"].as_str(), Some("high"));
    // a high lead without a size hint: one stranger admitted, 0 SOL projected — side only
    let no_size = hinted_list(lead, Some("high"), None, Some(2_000_000_000));
    let (d_ns, i_ns) = one_guarded_buy("pl-nosize", &v2, GuardMode::PerLead, &no_size, lead);
    assert_eq!(i_ns["unsigned_hash"], i_low["unsigned_hash"]);
    assert_eq!((d_ns["strangers_sol_lamports"].as_u64(), d_ns["strangers_admitted"].as_u64()), (Some(0), Some(1)));
    // no hint, no registry row: exactly tight, and the line says the tercile is unknown
    let (d_none, i_none) = one_guarded_buy("pl-none", &v2, GuardMode::PerLead, &a_list(lead, "hot"), lead);
    assert_eq!(i_none["unsigned_hash"], i_tight["unsigned_hash"], "nothing measured: never widened");
    assert_eq!((d_none["side_sol_lamports"].as_u64(), d_none["strangers_sol_lamports"].as_u64(), d_none["strangers_admitted"].as_u64(), d_none["guard_tercile"].as_str()), (Some(0), Some(0), Some(0), Some("unknown")));
}

/// Step 3A part 3 end to end at the runtime level (2026-09-30 review; the pieces are tested in
/// `leader_map.rs` and `burst.rs`): the ops tick asks `getSlotLeaders` (a kind-5 ask), a
/// `Control::LeaderRegions` record installs the map (the serde shape a replay reads back), the
/// reply joins it into `slot_regions`, and an acted trigger's leader copy goes to the leader's
/// regional lane — with the shipped config's identical regional tip lists, under its own
/// signature.  A leader the map does not place falls back to fra, where the fixed fra copy
/// already goes: the copy is dropped and both facts are counted.
#[test]
fn the_leader_copy_follows_the_slot_leader_window_joined_with_the_map() {
    let dir = std::env::temp_dir().join(format!("hft-rt-leader-{}", std::process::id()));
    let v2 = EngineConfig::parse(&engine_v2_text(), std::path::Path::new("<v2>")).expect("v2");
    // 2026-10-01: the shipped table is the all-regions burst (every region a fixed copy, no leader
    // path), so the leader mechanism is exercised on the 2026-09-30 six-path table instead
    let table = crate::burst::BurstTable::parse(&serde_json::json!({
        "buy": [
            {"path": "node1_quic", "relay": "node1_fra", "variant": "quic", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 0},
            {"path": "sender_max_leader", "relay": "helius_sender_fra", "variant": "sender_max", "region": "leader", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "sender_swqos", "relay": "helius_sender_fra", "variant": "sender_swqos", "region": "fra", "tip_lamports": 5000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "jito_bundle", "relay": "jito_fra", "variant": "jito_bundle", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 0.0, "priority_floor_lamports": 0},
            {"path": "sender_max_fra", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "plain_tipless", "relay": "helius_rpc", "variant": "plain", "region": "fra", "tip_lamports": 0, "priority_multiplier": 1.0, "priority_floor_lamports": 0}
        ],
        "max_bid_lamports": 10000000,
        "derivation": "test fixture: the 2026-09-30 shipped table (RESULT_target_copies.md), kept here to exercise the leader-region path"
    })).expect("the six-path table with a leader path");
    let mut relays: BTreeMap<String, crate::config::RelayCfg> = BTreeMap::new();
    for n in table.relay_names() {
        relays.insert(n, crate::config::RelayCfg::default());
    }
    for r in crate::leader_map::Region::ALL {
        relays.entry(r.sender_relay()).or_default();
    }
    let plan = crate::burst::BurstPlan::resolve(&table, v2.landing.priority_fee.0, &relays, false).expect("a shadow plan");
    assert!(plan.region_lanes[crate::leader_map::Region::Tyo.index()].is_some());
    let mut rt = a_runtime(&dir);
    let mut cfg = rt.cfg.clone();
    cfg.burst = Some(Arc::new(plan));
    // as `config.burst.json`: every regional Sender relay carries the SAME tip list
    let sender_list = vec![pk(0x11), pk(0x12), pk(0x13)];
    for r in crate::leader_map::Region::ALL {
        cfg.tip_accounts.insert(r.sender_relay(), sender_list.clone());
    }
    cfg.tip_accounts.insert("jito_fra".into(), vec![pk(0x21)]);
    cfg.tip_accounts.insert("node1_fra".into(), vec![pk(0x22)]);
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    rt = Runtime::new(&dir, "t", Arc::new(v2), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    // the ops tick asks for the window: one kind-5 ask per refresh interval, 200 slots ahead
    let (tx, rx) = std::sync::mpsc::sync_channel::<crate::streams::rpc::RpcMethod>(8);
    rt.chain_reads = Some(tx);
    rt.maybe_ask_slot_leaders(10_000_000_000, 1_000);
    rt.maybe_ask_slot_leaders(10_500_000_000, 1_001);
    let asked: Vec<crate::streams::rpc::RpcMethod> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert_eq!(asked.len(), 1, "one ask per refresh interval: {asked:?}");
    assert!(matches!(asked[0], crate::streams::rpc::RpcMethod::GetSlotLeaders { start_slot: 1_000, limit: 200 }), "{asked:?}");
    // the map arrives as the kind-4 control record `main` pushes: the leader of slot 1,003 sits
    // in Tokyo; a line that is not a pubkey is skipped, not fatal
    let (tyo_leader, unplaced) = (pk(0xA1), pk(0xA2));
    let rec = crate::frame::Record::control(1, 1, &crate::frame::Control::LeaderRegions { generated_at: "2026-09-30T00:00:00Z".into(), regions: vec![(tyo_leader.to_string(), "tyo".into()), ("not-a-key".into(), "fra".into())] });
    match rec.as_control() {
        Some(crate::frame::Control::LeaderRegions { generated_at, regions }) => rt.on_leader_regions(&generated_at, &regions),
        other => panic!("{other:?}"),
    }
    assert_eq!(rt.counters.leader_map_updates, 1);
    // the reply, a kind-5 record: 200 leaders from slot 1,000; index 3 (slot 1,003 = the
    // trigger's slot 1,002 + `leader_slot_offset` 1) is the Tokyo leader
    let mut leaders: Vec<String> = vec![unplaced.to_string(); 200];
    leaders[3] = tyo_leader.to_string();
    let reply = serde_json::json!({"method": "getSlotLeaders", "params": [1000, 200], "response": {"result": leaders}, "latency_ms": 3});
    rt.on_rpc_record(reply.to_string().as_bytes(), 10_100_000_000);
    assert_eq!(rt.counters.slot_leaders_updates, 1);
    assert_eq!(rt.leader_region_for(1_002), Some(crate::leader_map::Region::Tyo));
    assert_eq!(rt.leader_region_for(1_003), None, "slot 1,004's leader is not placed");
    assert_eq!(rt.leader_region_for(5_000), None, "outside the window");
    // an acted trigger at slot 1,002: six copies, the leader copy on the tyo lane, and under
    // the shared list its tip account differs from the fixed fra copy's — six signatures
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    seed_coin(&mut rt, mint, 1_000);
    assert!(rt.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), &list, 1_002, 0, "sig").is_act(), "{:?}", rt.counters.build_refusals);
    let sent = rt.sender.drain();
    assert_eq!(sent.len(), 6, "{:?}", sent.iter().map(|s| s.path.clone()).collect::<Vec<_>>());
    let leader_copy = sent.iter().find(|s| s.path == "sender_max_leader").expect("the leader copy");
    let fra_copy = sent.iter().find(|s| s.path == "sender_max_fra").expect("the fixed fra copy");
    assert_eq!((leader_copy.relay.as_str(), leader_copy.region.as_str()), ("helius_sender_tyo", "tyo"));
    assert_eq!((fra_copy.relay.as_str(), fra_copy.region.as_str()), ("helius_sender_fra", "fra"));
    assert_ne!(leader_copy.tip_account, fra_copy.tip_account, "the leader copy stepped past the fra copy's account");
    assert!(sender_list.contains(&leader_copy.tip_account) && sender_list.contains(&fra_copy.tip_account), "both Helius tip accounts");
    assert_eq!((leader_copy.tip_lamports, leader_copy.priority_fee_lamports), (fra_copy.tip_lamports, fra_copy.priority_fee_lamports), "the same Helius tip amount and priority");
    assert_eq!(sent.iter().map(|s| s.sig).collect::<std::collections::BTreeSet<[u8; 64]>>().len(), 6, "six signatures");
    assert_eq!((rt.counters.leader_region_used, rt.counters.leader_region_fallback, rt.counters.leader_region_dropped), (1, 0, 0));
    // a trigger whose next slot's leader is unplaced: fallback to fra, where the fixed fra copy
    // goes — the leader copy is dropped, five copies, both facts counted
    let mint2 = pk(2);
    seed_coin(&mut rt, mint2, 1_050);
    assert!(rt.on_trigger(&a_trigger(mint2, lead, 1_052, 2_000_000_000), &list, 1_052, 0, "sig2").is_act(), "{:?}", rt.counters.build_refusals);
    let sent = rt.sender.drain();
    assert_eq!(sent.len(), 5);
    assert!(sent.iter().all(|s| s.path != "sender_max_leader"));
    assert_eq!((rt.counters.leader_region_used, rt.counters.leader_region_fallback, rt.counters.leader_region_dropped), (1, 1, 1));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 2026-10-02 (DECISIONS 88, `landing.burst_first_batch`): with a first batch of 2 on a six-path
/// table the copies still go out in table order under six distinct signatures; the journal
/// carries the intent TWICE — the line queued before the first send with the first two
/// signatures, the line queued before the second send with all six, both `built` — and the
/// counters see one second batch.  SPEC §7.6 (journaled before the send) holds per batch.
#[test]
fn the_first_batch_is_signed_and_handed_off_before_the_rest() {
    let dir = std::env::temp_dir().join(format!("hft-rt-batches-{}", std::process::id()));
    let v2 = EngineConfig::parse(&engine_v2_text(), std::path::Path::new("<v2>")).expect("v2");
    let table = crate::burst::BurstTable::parse(&serde_json::json!({
        "buy": [
            {"path": "node1_quic", "relay": "node1_fra", "variant": "quic", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 0},
            {"path": "sender_max_fra", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "sender_swqos", "relay": "helius_sender_fra", "variant": "sender_swqos", "region": "fra", "tip_lamports": 5000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "jito_bundle", "relay": "jito_fra", "variant": "jito_bundle", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 0.0, "priority_floor_lamports": 0},
            {"path": "sender_max_tyo", "relay": "helius_sender_tyo", "variant": "sender_max", "region": "tyo", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "plain_tipless", "relay": "helius_rpc", "variant": "plain", "region": "fra", "tip_lamports": 0, "priority_multiplier": 1.0, "priority_floor_lamports": 0}
        ],
        "max_bid_lamports": 10000000, "derivation": "test fixture: six fixed paths (RESULT_target_copies.md shape), to exercise the two-batch hand-off"
    }))
    .expect("table");
    let mut relays: BTreeMap<String, crate::config::RelayCfg> = BTreeMap::new();
    for n in table.relay_names() {
        relays.insert(n, crate::config::RelayCfg::default());
    }
    let mut plan = crate::burst::BurstPlan::resolve(&table, v2.landing.priority_fee.0, &relays, false).expect("a shadow plan");
    assert_eq!(plan.first_batch, 0, "resolve leaves one batch; the config sets the split");
    plan.first_batch = 2;
    let mut rt = a_runtime(&dir);
    let mut cfg = rt.cfg.clone();
    cfg.burst = Some(Arc::new(plan));
    cfg.tip_accounts.insert("helius_sender_fra".into(), vec![pk(0x11), pk(0x12)]);
    cfg.tip_accounts.insert("helius_sender_tyo".into(), vec![pk(0x13)]);
    cfg.tip_accounts.insert("jito_fra".into(), vec![pk(0x21)]);
    cfg.tip_accounts.insert("node1_fra".into(), vec![pk(0x22)]);
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    rt = Runtime::new(&dir, "t", Arc::new(v2), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    let (mint, lead) = (pk(1), pk(4));
    let list = a_list(lead, "hot");
    seed_coin(&mut rt, mint, 1_000);
    assert!(rt.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), &list, 1_002, 0, "sig").is_act(), "{:?}", rt.counters.build_refusals);
    let sent = rt.sender.drain();
    let paths: Vec<&str> = sent.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths, vec!["node1_quic", "sender_max_fra", "sender_swqos", "jito_bundle", "sender_max_tyo", "plain_tipless"], "table order across both batches");
    assert_eq!(sent.iter().map(|s| s.sig).collect::<std::collections::BTreeSet<[u8; 64]>>().len(), 6, "six signatures");
    assert!(sent[2].mono_ns >= sent[1].mono_ns, "the second batch is handed off after the first");
    assert_eq!(sent[0].mono_ns, sent[1].mono_ns, "one hand-off stamp per batch");
    assert_eq!((rt.counters.burst_second_batches, rt.counters.intents_built, rt.counters.copies_recorded), (1, 1, 6));
    assert_eq!(rt.counters.journal_appends, 2, "one journal line per batch, each queued before its send");
    assert_eq!(rt.book.intents[0].copy_sigs.len(), 6);
    rt.writer.finish();
    let text = std::fs::read_to_string(dir.join(crate::runtime::journal::JOURNAL_FILE)).expect("the journal");
    let lines: Vec<crate::runtime::journal::JournalLine> = text.lines().map(|l| serde_json::from_str(l).expect("a journal line")).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!((lines[0].intent.copy_sigs.len(), lines[1].intent.copy_sigs.len()), (2, 6), "the first line carries the first batch's signatures, the second every signature");
    assert!(lines.iter().all(|l| l.intent.phase == crate::exit_loop::IntentPhase::Built), "both lines were queued before their sends");
    assert_eq!(lines[1].intent.copy_sigs[..2], lines[0].intent.copy_sigs[..]);
    let sigs: Vec<String> = sent.iter().map(|s| bs58::encode(s.sig).into_string()).collect();
    assert_eq!(lines[1].intent.copy_sigs, sigs, "the journal's signatures are the sent copies', in order");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A batch `send_copies` refuses (2026-09-30 review: two fixed Sender Max paths on a one-entry
/// tip list sign the same bytes — `DuplicateSignature`) sends and records nothing, is counted by
/// name, returns the nonce lease to the pool and closes the journaled intent as dead, so a run
/// whose table is wrong cannot empty its nonce pool one refusal at a time.
#[test]
fn a_refused_batch_returns_the_nonce_and_closes_the_intent() {
    let dir = std::env::temp_dir().join(format!("hft-rt-refused-{}", std::process::id()));
    let v2 = EngineConfig::parse(&engine_v2_text(), std::path::Path::new("<v2>")).expect("v2");
    let table = crate::burst::BurstTable::parse(&serde_json::json!({
        "buy": [
            {"path": "sender_max_a", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "sender_max_b", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000}
        ],
        "max_bid_lamports": 10000000, "derivation": "test: two fixed paths that sign the same bytes"
    }))
    .expect("table");
    let mut relays: BTreeMap<String, crate::config::RelayCfg> = BTreeMap::new();
    relays.insert("helius_sender_fra".into(), crate::config::RelayCfg::default());
    let plan = crate::burst::BurstPlan::resolve(&table, v2.landing.priority_fee.0, &relays, false).expect("a shadow plan");
    let mut rt = a_runtime(&dir);
    let mut cfg = rt.cfg.clone();
    cfg.burst = Some(Arc::new(plan));
    cfg.tip_accounts.insert("helius_sender_fra".into(), vec![pk(0x11)]);
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    rt = Runtime::new(&dir, "t", Arc::new(v2), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    let lead = pk(4);
    let list = a_list(lead, "hot");
    let free = |rt: &Runtime| rt.landing.nonces.slots.iter().filter(|s| s.state == crate::landing::NonceState::Free).count();
    assert_eq!(free(&rt), 4);
    for i in 0..5u8 {
        let mint = pk(0x30 + i);
        seed_coin(&mut rt, mint, 1_000);
        // the decision acts (the verdict is the engine's); the BUILD refuses the batch
        let d = rt.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), &list, 1_002, 0, "sig");
        assert!(d.is_act(), "{d:?}");
        assert!(rt.sender.is_empty(), "nothing recorded");
        assert_eq!(rt.counters.intents_built, 0);
        assert_eq!(free(&rt), 4, "the nonce lease came back (refusal {i})");
    }
    assert_eq!(rt.counters.build_refusals.get("send_copies:DuplicateSignature { relay: \"helius_sender_fra\" }"), Some(&5), "{:?}", rt.counters.build_refusals);
    assert_eq!(rt.counters.intents_built, 0);
    assert!(rt.book.intents.iter().all(|b| matches!(b.phase, crate::exit_loop::IntentPhase::Dead { .. })), "every journaled intent is closed");
    // the journal holds the final phase for a restart
    rt.writer.finish();
    let text = std::fs::read_to_string(dir.join(crate::runtime::journal::JOURNAL_FILE)).expect("journal");
    let last: crate::runtime::journal::JournalLine = serde_json::from_str(text.lines().last().unwrap()).expect("the last line parses");
    assert!(matches!(last.intent.phase, crate::exit_loop::IntentPhase::Dead { .. }), "{:?}", last.intent.phase);
    let _ = std::fs::remove_dir_all(&dir);
}

// ================================================================== review F (2026-10-03): the book, exits, recovery
//
// Fix batch 1 of the whole-system review (`docs/review_2026-10-03/fixes/batch1_book.md`).  The
// reviewer's tests (`docs/review_2026-10-03/F_book/tests/review_f_tests.rs`), adapted where a fix
// changed what the setup may assume, and the batch's own.  Each names the finding of
// `docs/review_2026-10-03/F_book/findings.json` (or `refute/C_money__C2.md`) it pins.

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

/// An SPL token account (the 165-byte layout) holding `amount` of `mint` for `owner`.
fn review_f_token_account(mint: Pubkey, owner: Pubkey, amount: u64) -> Vec<u8> {
    let mut d = vec![0u8; 165];
    d[0..32].copy_from_slice(mint.as_ref());
    d[32..64].copy_from_slice(owner.as_ref());
    d[64..72].copy_from_slice(&amount.to_le_bytes());
    d[108] = 1;
    d
}

/// The alarms a test runtime pushed since the last call: `(level, code, text)`.
fn review_f_alarms(rx: &crate::metrics::MetricsRx) -> Vec<(u8, String, String)> {
    let mut out = Vec::new();
    while let Some(ev) = rx.recv_timeout(std::time::Duration::ZERO) {
        if let crate::metrics::Event::Alarm { level, code, text, .. } = ev {
            out.push((level, code, text));
        }
    }
    out
}

/// The orphan sweep's reply (legacy Token program) listing one token account of the hot key.
fn review_f_sweep_reply(rt: &mut Runtime, account: Pubkey, mint: Pubkey, amount: u64, slot: u64) {
    use solana_signer::Signer;
    let hot = rt.hot.pubkey();
    let params = serde_json::json!([hot.to_string(), {"programId": wire::TOKEN.to_string()}, {"encoding": "jsonParsed", "commitment": "processed"}]);
    let reply = serde_json::json!({"result": {"context": {"slot": slot}, "value": [{"pubkey": account.to_string(), "account": {"data": {"parsed": {"info": {"mint": mint.to_string(), "owner": hot.to_string(), "tokenAmount": {"amount": amount.to_string(), "decimals": 6}}, "type": "account"}, "program": "spl-token"}, "owner": wire::TOKEN.to_string(), "lamports": 2_039_280}}]}});
    rt.on_live_rpc_reply("getTokenAccountsByOwner", &params, &reply);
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

/// The fixture's second BUY taken to its close-out: the deadline passed with nothing seen, the
/// nonce read says the account MOVED (a copy landed, its own-tx frame was lost) — the state F1
/// starts from.  Returns B, its seeded account and its mint; the statuses poll is drained.
fn review_f_buy_in_close_out(rt: &mut Runtime, reads: &std::sync::mpsc::Receiver<crate::streams::rpc::RpcMethod>) -> (crate::runtime::SentIntent, Pubkey, Pubkey, u64) {
    use solana_signer::Signer;
    let b = review_f_second_buy(rt, reads, 1_006);
    let n = b.nonce.expect("B holds a nonce");
    let (seeded, mint2) = match &b.kind {
        crate::runtime::SentKind::Buy(bb) => (bb.seeded, bb.mint),
        _ => unreachable!(),
    };
    let d = b.deadline_slot + rt.cfg.reclaim_grace_slots + 1;
    rt.on_slot_boundary(d, 10_000);
    while reads.try_recv().is_ok() {}
    let hot = rt.hot.pubkey();
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([n.account.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x44; 32]), d));
    while reads.try_recv().is_ok() {}
    (b, seeded, mint2, d)
}

/// F1: a BUY the close-out found LANDED (nonce moved, a status names the copy) whose fill fetch
/// fails once (a transport error / 429 the reader records, or a `null` from the `confirmed`
/// getTransaction) is never fetched again: the intent sits in `live.sent` for ever, its tokens are
/// never sold, its nonce stays in flight, the orphan sweep skips its seeded account (in flight),
/// and it keeps one of the `max_open_positions` slots for the run — the only one, so no other buy
/// was ever taken, while the live cap was 1 (when this was written; 3 since 2026-10-04).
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

/// F1 (the fallback): a landed BUY whose fill never reads back — `confirmed` lagging the
/// `processed` status, or an RPC that keeps failing — is booked from the seeded account's
/// balance (the chain's own number) after a bounded number of fetches, and its row says so.
#[test]
fn review_f_a_fill_that_never_reads_books_from_the_seeded_balance() {
    use solana_signer::Signer;
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f1-seeded");
    let (b, seeded, mint2, d) = review_f_buy_in_close_out(&mut rt, &reads);
    let size = match &b.kind {
        crate::runtime::SentKind::Buy(bb) => bb.size_lamports,
        _ => unreachable!(),
    };
    let hot = rt.hot.pubkey();
    let mut vals = vec![serde_json::Value::Null; b.sigs.len()];
    vals[0] = serde_json::json!({"slot": d - 3, "err": null, "confirmationStatus": "processed"});
    rt.on_live_rpc_reply("getSignatureStatuses", &serde_json::json!([b.sigs.clone()]), &serde_json::json!({"result": {"context": {"slot": d}, "value": vals}}));
    // the chain: `getTransaction` (confirmed) answers null every time; the seeded account holds the tokens
    let mut fetches = 0;
    for s in d..d + 40 {
        if s > d {
            rt.on_slot_boundary(s, 11_000 + s);
        }
        while let Ok(m) = reads.try_recv() {
            match m {
                RpcMethod::GetTransaction { signature } => {
                    fetches += 1;
                    rt.on_live_rpc_reply("getTransaction", &serde_json::json!([signature]), &serde_json::json!({"result": null}));
                }
                RpcMethod::GetAccountInfo { pubkey } if pubkey == seeded => {
                    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([pubkey.to_string()]), &review_f_account_reply(&review_f_token_account(mint2, hot, 777_000), s));
                }
                _ => {}
            }
        }
        if rt.book.positions.iter().any(|p| p.mint == mint2) {
            break;
        }
    }
    let p = rt.book.positions.iter().find(|p| p.mint == mint2).expect("the landed BUY is booked from the seeded account's balance");
    assert_eq!((p.tokens, p.sol_in, p.paper), (777_000, size, false));
    assert!(matches!(p.state, PosState::Open | PosState::Selling));
    assert!((2..=8).contains(&fetches), "{fetches} fetches: asked again, and bounded");
    assert!(!rt.live.sent.iter().any(|s| s.intent_id == b.intent_id), "the intent is ruled");
    rt.writer.sync();
    let lines = std::fs::read_to_string(&rt.live_path).expect("live lines");
    let row = lines.lines().find(|l| l.contains("\"buy_landed\"") && l.contains(&format!("\"intent_id\":{}", b.intent_id))).expect("the buy row");
    assert!(row.contains("seeded_balance"), "the row says where the fill came from: {row}");
    assert_eq!((rt.counters.live.fills_from_seeded, rt.counters.live.buys_landed), (1, 2));
    let _ = std::fs::remove_dir_all(&dir);
}

/// F1 (the loops): with the nonce moved and no status naming a copy, the close-out polls the
/// statuses once a slot — never again inside the reply — and a seeded account that holds tokens
/// books the position from its balance at once instead of bouncing between the statuses and the
/// seeded read at the RPC's pace.
#[test]
fn review_f_the_close_out_polls_once_a_slot_and_the_seeded_read_ends_it() {
    use solana_signer::Signer;
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f1-loop");
    let (b, seeded, mint2, d) = review_f_buy_in_close_out(&mut rt, &reads);
    let hot = rt.hot.pubkey();
    let empty = serde_json::json!({"result": {"context": {"slot": d}, "value": vec![serde_json::Value::Null; b.sigs.len()]}});
    rt.on_live_rpc_reply("getSignatureStatuses", &serde_json::json!([b.sigs.clone()]), &empty);
    assert!(reads.try_recv().is_err(), "an empty poll is asked again at the next boundary, never inside its own reply");
    let mut polls_per_slot = Vec::new();
    let mut seeded_asked = false;
    for s in d + 1..d + 30 {
        rt.on_slot_boundary(s, 11_000 + s);
        let mut polls = 0;
        while let Ok(m) = reads.try_recv() {
            match m {
                RpcMethod::GetSignatureStatuses { signatures } if signatures == b.sigs => {
                    polls += 1;
                    rt.on_live_rpc_reply("getSignatureStatuses", &serde_json::json!([b.sigs.clone()]), &empty);
                }
                RpcMethod::GetAccountInfo { pubkey } if pubkey == seeded => {
                    seeded_asked = true;
                    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([pubkey.to_string()]), &review_f_account_reply(&review_f_token_account(mint2, hot, 555_000), s));
                }
                _ => {}
            }
        }
        polls_per_slot.push(polls);
        if rt.book.positions.iter().any(|p| p.mint == mint2) {
            break;
        }
    }
    assert!(polls_per_slot.iter().all(|&p| p <= 1), "one poll a slot at most: {polls_per_slot:?}");
    assert!(seeded_asked, "the seeded account decides after the empty polls");
    let p = rt.book.positions.iter().find(|p| p.mint == mint2).expect("booked from the seeded balance");
    assert_eq!(p.tokens, 555_000);
    assert!(!rt.live.sent.iter().any(|s| s.intent_id == b.intent_id), "the intent is ruled");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F1 (the dead end): a seeded account that exists with 0 tokens ends the close-out — alarm 4,
/// the intent dead, its nonce on its way back — instead of holding an open-position slot.
#[test]
fn review_f_an_empty_seeded_account_ends_the_close_out() {
    use solana_signer::Signer;
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f1-empty");
    let (mtx, mrx) = crate::metrics::ring(1_024);
    rt.metrics = mtx;
    let (b, seeded, mint2, d) = review_f_buy_in_close_out(&mut rt, &reads);
    let hot = rt.hot.pubkey();
    let empty = serde_json::json!({"result": {"context": {"slot": d}, "value": vec![serde_json::Value::Null; b.sigs.len()]}});
    rt.on_live_rpc_reply("getSignatureStatuses", &serde_json::json!([b.sigs.clone()]), &empty);
    for s in d + 1..d + 40 {
        rt.on_slot_boundary(s, 11_000 + s);
        while let Ok(m) = reads.try_recv() {
            match m {
                RpcMethod::GetSignatureStatuses { signatures } if signatures == b.sigs => {
                    rt.on_live_rpc_reply("getSignatureStatuses", &serde_json::json!([b.sigs.clone()]), &empty);
                }
                RpcMethod::GetAccountInfo { pubkey } if pubkey == seeded => {
                    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([pubkey.to_string()]), &review_f_account_reply(&review_f_token_account(mint2, hot, 0), s));
                }
                _ => {}
            }
        }
        if !rt.live.sent.iter().any(|x| x.intent_id == b.intent_id) {
            break;
        }
    }
    assert!(!rt.live.sent.iter().any(|x| x.intent_id == b.intent_id), "an empty seeded account must end the close-out, not hold the slot for the run");
    assert!(review_f_alarms(&mrx).iter().any(|(l, _, t)| *l == 4 && t.contains("0 tokens")), "the operator is told");
    assert!(!rt.book.positions.iter().any(|p| p.mint == mint2), "nothing to book");
    assert_eq!(rt.counters.live.seeded_empty, 1);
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
    // a read from a node at the stream's own slot that has not replayed the advance yet is just as stale
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a0.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x11; 32]), 1_003));
    assert_eq!(rt.landing.nonces.slot_of(&a0).unwrap().value, [0x33; 32], "a read never displaces the stream's value at the same slot");
    assert_eq!(rt.counters.live.nonce_stale_seen, 2);
    // a NEWER read moves it: the account advanced again
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a0.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x77; 32]), 1_010));
    assert_eq!(rt.landing.nonces.slot_of(&a0).unwrap().value, [0x77; 32]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// F3b: the reply to a nonce read asked by `nonce_back` for intent A is applied to whichever BUY
/// holds that nonce NOW: a fresh BUY B, nowhere near its deadline, gets a RECLAIM sent against
/// its own N — the bot cancels its own buy.  (Adapted: the least-recently-freed lease, F3c, would
/// give B the other nonce, so a1 is made busy and B can only take a0, the one with a read out.)
#[test]
fn review_f_a_stray_nonce_reply_never_reclaims_a_fresh_buy() {
    use solana_signer::Signer;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f3-stray");
    let (a0, a1) = (pk(0xA0), pk(0xA1));
    let hot = rt.hot.pubkey();
    rt.on_nonce_account(a0, &review_f_nonce_data(hot, [0x33; 32]), 1_003, None);
    rt.landing.nonces.set_state(&a1, crate::landing::NonceState::InFlight(999));
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    assert_eq!(b.nonce.map(|n| (n.account, n.value)), Some((a0, [0x33; 32])), "setup: B leased a0, whose read is still out");
    // A's read comes back now, correct and current
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a0.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x33; 32]), 1_006));
    assert!(!rt.live.sent.iter().any(|s| matches!(s.kind, crate::runtime::SentKind::Reclaim(_))), "a RECLAIM went out against a BUY that is still inside its deadline");
    assert!(rt.live.sent.iter().any(|s| s.intent_id == b.intent_id), "B is untouched");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F3c: a fresh BUY leases the nonce freed LONGEST ago, not the first free one — the nonce just
/// returned to the pool is the one a late read may still be on its way for.
#[test]
fn review_f_a_fresh_buy_leases_the_nonce_freed_longest_ago() {
    use solana_signer::Signer;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f3-lru");
    let (a0, a1) = (pk(0xA0), pk(0xA1));
    let hot = rt.hot.pubkey();
    // a0 (A's) is freed just now; a1 has been free since the start
    rt.on_nonce_account(a0, &review_f_nonce_data(hot, [0x33; 32]), 1_003, None);
    assert_eq!(rt.landing.nonces.free_count(), 2);
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    assert_eq!(b.nonce.map(|n| n.account), Some(a1), "B took the nonce freed most recently");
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

/// F4 (the re-send): a RECLAIM whose wait passed is not re-sent blind — the nonce is read
/// first.  Still `N`: the same bytes go out again.  Moved (the RECLAIM or a late copy of the BUY
/// consumed `N`, and the stream did not say which): nothing is re-sent, the RECLAIM is over, and
/// the BUY's own statuses decide.
#[test]
fn review_f_a_reclaim_reads_the_nonce_before_each_resend() {
    use solana_signer::Signer;
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f4-resend");
    let a1 = pk(0xA1);
    let hot = rt.hot.pubkey();
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    assert_eq!(b.nonce.map(|n| n.account), Some(a1));
    let grace = rt.cfg.reclaim_grace_slots;
    let d = b.deadline_slot + grace + 1;
    rt.on_slot_boundary(d, 10_000);
    while reads.try_recv().is_ok() {}
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a1.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x22; 32]), d));
    let r = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Reclaim(_))).cloned().expect("setup: the RECLAIM");
    while reads.try_recv().is_ok() {}
    // the RECLAIM's wait passes with nothing seen
    let due = r.deadline_slot + grace + 1;
    for s in d + 1..=due {
        rt.on_slot_boundary(s, 10_000 + s);
    }
    let asked: Vec<RpcMethod> = std::iter::from_fn(|| reads.try_recv().ok()).collect();
    assert_eq!(rt.counters.live.reclaims_resent, 0, "the same bytes went out again without a look at the account");
    assert!(asked.iter().any(|m| matches!(m, RpcMethod::GetAccountInfo { pubkey } if *pubkey == a1)), "the nonce is read before a re-send: {asked:?}");
    // still N: the re-send goes out
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a1.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x22; 32]), due));
    assert_eq!(rt.counters.live.reclaims_resent, 1);
    let r2 = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Reclaim(_))).cloned().expect("still listed");
    while reads.try_recv().is_ok() {}
    // the next wait: the account MOVED — no re-send; the BUY's statuses decide
    let due2 = r2.deadline_slot + grace + 1;
    for s in due + 1..=due2 {
        rt.on_slot_boundary(s, 10_000 + s);
    }
    let asked: Vec<RpcMethod> = std::iter::from_fn(|| reads.try_recv().ok()).collect();
    assert!(asked.iter().any(|m| matches!(m, RpcMethod::GetAccountInfo { pubkey } if *pubkey == a1)), "{asked:?}");
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([a1.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x66; 32]), due2));
    assert_eq!(rt.counters.live.reclaims_resent, 1, "a RECLAIM against a spent N can never land: not re-sent");
    assert!(!rt.live.sent.iter().any(|s| matches!(s.kind, crate::runtime::SentKind::Reclaim(_))), "the RECLAIM is over");
    let polled = std::iter::from_fn(|| reads.try_recv().ok()).any(|m| matches!(&m, RpcMethod::GetSignatureStatuses { signatures } if *signatures == b.sigs));
    assert!(polled, "the BUY's statuses decide what consumed N");
    assert_eq!(rt.counters.live.reclaims_overtaken, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// F5: one failed copy delivered twice (LaserStream's `from_slot` replay re-sends the highest
/// slot on a reconnect) counts as two failed copies: "every copy failed" fires while the other
/// lane's copy can still land, the position is re-armed, and the failed-fee meter and the running
/// balance take the fee twice.
#[test]
fn review_f_a_replayed_failed_sell_copy_is_counted_once() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("f5-dup");
    rt.hot_lamports = Some(1_000_000_000);
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    assert_eq!(sell.sigs.len(), 2);
    let err = Some(r#"{"InstructionError":[2,{"Custom":6003}]}"#);
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, err, &[], -5_000);
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, err, &[], -5_000);
    assert!(rt.live.sent.iter().any(|s| s.intent_id == sell.intent_id), "one copy seen twice was read as 'every copy failed'");
    assert_eq!(rt.counters.live.failed_cost_lamports, 5_000, "the failed fee is metered once");
    assert_eq!(rt.counters.live.by_error.get("6003"), Some(&1));
    assert_eq!(rt.hot_lamports, Some(999_995_000), "the running balance takes the fee once");
    assert_eq!(rt.counters.live.realised_delta_lamports, -12_200_000 - 5_000);
    assert_eq!(rt.counters.live.own_tx_duplicate, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// F6: the orphan sweep books ANY token account the hot key owns.  An airdropped (spam) token —
/// anyone can create an account for the hot key and send it tokens — is booked as a position whose
/// curve does not exist: `build_sell` returns `None` at `cache.get(mint)?` every slot, the curve is
/// asked once only, and the position stays Open for ever, holding one of the live config's
/// `max_open_positions` slots (the only one when this was written — no buy for the rest of the run;
/// one of three since 2026-10-04), also after a restart (it is re-armed and carried).
#[test]
fn review_f_an_airdropped_token_never_blocks_the_book() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("f6-spam");
    let (spam, ata) = (pk(0x5D), pk(0x5E));
    review_f_sweep_reply(&mut rt, ata, spam, 1_000_000, 1_004);
    rt.on_slot_boundary(1_005, 5_000);
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([wire::bonding_curve(&spam).to_string()]), &serde_json::json!({"result": {"context": {"slot": 1_005}, "value": null}}));
    for s in 1_006..1_040 {
        rt.on_slot_boundary(s, 6_000 + s);
    }
    let stuck = rt.book.positions.iter().filter(|p| p.mint == spam && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm)).count();
    assert_eq!(stuck, 0, "an unsellable airdrop holds an open-position slot for ever");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F6: an account that is neither ours nor on a live pump curve is never booked: its mint's curve
/// is read (re-asked while it answers nothing), and when the chain says there is no curve it is
/// recorded ONCE — one alarm — and a later sweep that lists it again books nothing and asks
/// nothing.
#[test]
fn review_f_an_untradable_orphan_is_recorded_once_and_never_rebooked() {
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f6-once");
    let (mtx, mrx) = crate::metrics::ring(1_024);
    rt.metrics = mtx;
    let (spam, ata) = (pk(0x5D), pk(0x5E));
    let curve = wire::bonding_curve(&spam);
    review_f_sweep_reply(&mut rt, ata, spam, 1_000_000, 1_004);
    assert!(!rt.book.positions.iter().any(|p| p.mint == spam), "not booked before its curve is seen");
    let mut curve_reads = 0;
    for s in 1_005..1_040 {
        rt.on_slot_boundary(s, 6_000 + s);
        while let Ok(m) = reads.try_recv() {
            if matches!(m, RpcMethod::GetAccountInfo { pubkey } if pubkey == curve) {
                curve_reads += 1;
                rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([curve.to_string()]), &serde_json::json!({"result": {"context": {"slot": s}, "value": null}}));
            }
        }
    }
    assert!((2..=5).contains(&curve_reads), "re-asked, and bounded: {curve_reads}");
    let alarms: Vec<(u8, String, String)> = review_f_alarms(&mrx).into_iter().filter(|(_, _, t)| t.contains(&ata.to_string())).collect();
    assert_eq!(alarms.len(), 1, "recorded once: {alarms:?}");
    // the next sweep lists it again: nothing booked, nothing asked
    review_f_sweep_reply(&mut rt, ata, spam, 1_000_000, 1_040);
    rt.on_slot_boundary(1_041, 9_000);
    let asked: Vec<RpcMethod> = std::iter::from_fn(|| reads.try_recv().ok()).collect();
    assert!(!asked.iter().any(|m| matches!(m, RpcMethod::GetAccountInfo { pubkey } if *pubkey == curve)), "{asked:?}");
    assert!(!rt.book.positions.iter().any(|p| p.mint == spam));
    assert!(review_f_alarms(&mrx).iter().all(|(_, _, t)| !t.contains(&ata.to_string())), "no second alarm");
    assert_eq!(rt.counters.live.orphans_ignored, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// F6: a token account that IS ours — the seeded account of one of our BUY intents (here one a
/// crash left unbooked, folded from the journal) — is booked at once and sold, even on a coin no
/// market trade ever moves again: the curve read prices the sale (the observation's reserves were
/// zero, so the sell was refused every slot until a trade arrived — for a dead coin, never).
#[test]
fn review_f_our_own_orphan_is_booked_and_sold_without_a_market_trade() {
    use solana_signer::Signer;
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, mint, _refused) = live_runtime_with_a_position("f6-ours");
    let hot = rt.hot.pubkey();
    let mint3 = pk(0x63);
    rt.book.intents.push(crate::book::BookIntent {
        id: 500,
        template: crate::templates::Template::Buy,
        mint: mint3,
        built_slot: 990,
        deadline_slot: 991,
        seed: "0123456789ab".into(),
        nonce: None,
        copy_sigs: Vec::new(),
        phase: crate::exit_loop::IntentPhase::Built,
        paper: false,
    });
    let seeded = wire::seeded(&hot, "0123456789ab", &wire::TOKEN).expect("seeded");
    rt.book.last_slot = 1_004;
    review_f_sweep_reply(&mut rt, seeded, mint3, 5_000_000, 1_004);
    let id = rt.book.positions.iter().find(|p| p.mint == mint3).map(|p| p.id).expect("ours: booked at once");
    rt.on_slot_boundary(1_005, 5_000);
    let curve = wire::bonding_curve(&mint3);
    let asked: Vec<RpcMethod> = std::iter::from_fn(|| reads.try_recv().ok()).collect();
    assert!(asked.iter().any(|m| matches!(m, RpcMethod::GetAccountInfo { pubkey } if *pubkey == curve)), "its curve is read: {asked:?}");
    let st = rt.cache.get(&mint).cloned().expect("a curve to copy");
    let bytes = crate::runtime::build::encode_bonding_curve(&st, 1_000_000_000_000_000);
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([curve.to_string()]), &serde_json::json!({"result": {"context": {"slot": 1_005}, "value": {"data": [base64_of(&bytes), "base64"], "owner": wire::PUMP.to_string(), "lamports": 1}}}));
    assert!(rt.cache.get(&mint3).is_some(), "the curve read seeds the cache");
    rt.on_slot_boundary(1_006, 6_000);
    let p = rt.book.positions.iter().find(|p| p.id == id).expect("the position");
    assert_eq!(p.sell.sends, 1, "sold at the next boundary on the curve read's reserves: {:?} / refusals {:?}", p.state, rt.counters.build_refusals);
    assert!(rt.live.sent.iter().any(|s| matches!(&s.kind, crate::runtime::SentKind::Sell { position_id, .. } if *position_id == id)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// F6 (every later run): a position an earlier run's sweep booked on an airdrop is carried and
/// re-armed at start; its curve read says there is no curve, so it is paused (no template can sell
/// it) and stops counting against the open-position cap — and while it waited, the sell the
/// boundary could not build was counted, not silent.
#[test]
fn review_f_a_carried_position_without_a_curve_is_paused_not_counted() {
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f6-carried");
    let spam = pk(0x5D);
    let engine = rt.engine.clone();
    let id = rt.book.book_orphan(pk(0x5E), spam, wire::TOKEN, 1_000_000, 1_000, &engine).expect("booked by the old rule");
    rt.rearm_reads.push((spam, wire::TOKEN));
    let curve = wire::bonding_curve(&spam);
    for s in 1_005..1_040 {
        rt.on_slot_boundary(s, 6_000 + s);
        while let Ok(m) = reads.try_recv() {
            if matches!(m, RpcMethod::GetAccountInfo { pubkey } if pubkey == curve) {
                rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([curve.to_string()]), &serde_json::json!({"result": {"context": {"slot": s}, "value": null}}));
            }
        }
    }
    let p = rt.book.positions.iter().find(|p| p.id == id).expect("kept in the book");
    assert!(matches!(p.state, PosState::Paused { why: crate::exit_loop::PauseReason::NoCurve }), "no curve: paused for the operator, {:?}", p.state);
    assert_eq!(rt.counters.live.curves_absent, 1);
    assert!(!rt.book.positions.iter().any(|p| p.mint == spam && matches!(p.state, PosState::Open | PosState::Selling | PosState::SellingAmm)), "never counted against max_open_positions");
    assert!(rt.counters.build_refusals.get("sell_no_curve").copied().unwrap_or(0) >= 1, "the refused sell is counted: {:?}", rt.counters.build_refusals);
    let _ = std::fs::remove_dir_all(&dir);
}

/// F7: SPEC §7.5 — the live orphan sweep runs AT START-UP (as soon as the chain reader exists),
/// not one full interval later; then every interval.
#[test]
fn review_f_the_first_live_sweep_runs_at_start_up() {
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("f7-sweep");
    let tx = rt.chain_reads.take().expect("the fixture's reader");
    let list = a_list(pk(4), "hot");
    let mut p = crate::ingest::Pipeline::new(&dir.join("pipe"), "t", crate::list::ListHandle::new(list)).expect("pipeline");
    p.set_runtime(rt);
    let rec = |u: u64| crate::frame::Record::new(crate::frame::kind::RPC, u, u, 0, b"{}".to_vec());
    // `main` feeds the start-up records before it installs the chain reader: nothing can go out yet
    p.feed(rec(1_000_000_000), crate::types::StreamId::Rpc);
    assert!(reads.try_recv().is_err());
    p.runtime.as_mut().expect("runtime").chain_reads = Some(tx);
    p.feed(rec(2_000_000_000), crate::types::StreamId::Rpc);
    let asked: Vec<RpcMethod> = std::iter::from_fn(|| reads.try_recv().ok()).collect();
    assert_eq!(asked.iter().filter(|m| matches!(m, RpcMethod::GetTokenAccountsByOwner { .. })).count(), 2, "the sweep runs at start-up: {asked:?}");
    // then once an interval, not once a record
    p.feed(rec(3_000_000_000), crate::types::StreamId::Rpc);
    assert!(!std::iter::from_fn(|| reads.try_recv().ok()).any(|m| matches!(m, RpcMethod::GetTokenAccountsByOwner { .. })));
    p.feed(rec(62_500_000_000), crate::types::StreamId::Rpc);
    assert!(std::iter::from_fn(|| reads.try_recv().ok()).any(|m| matches!(m, RpcMethod::GetTokenAccountsByOwner { .. })), "the interval's sweep");
    drop(p);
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

/// C2 (`refute/C_money__C2.md`): a `getBalance` reply without `result.value` (a transport error
/// the reader recorded) was booked as 0 lamports — the floor and the loss stop then refused every
/// buy until the next good read.  A failed read keeps the last good balance.
#[test]
fn review_f_a_failed_balance_read_keeps_the_last_good_balance() {
    use solana_signer::Signer;
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("c2-balance");
    let hot = rt.hot.pubkey().to_string();
    let good = serde_json::json!({"method": "getBalance", "params": [hot, {"commitment": "processed"}], "response": {"jsonrpc": "2.0", "id": 1, "result": {"context": {"slot": 1_004}, "value": 2_000_000_000u64}}, "latency_ms": 3});
    rt.on_rpc_record(good.to_string().as_bytes(), 1);
    assert_eq!((rt.hot_lamports, rt.hot_lamports_start), (Some(2_000_000_000), Some(2_000_000_000)));
    let failed = serde_json::json!({"method": "getBalance", "params": [hot, {"commitment": "processed"}], "response": {"error": "transport: operation timed out"}, "latency_ms": 3});
    rt.on_rpc_record(failed.to_string().as_bytes(), 2);
    assert_eq!(rt.hot_lamports, Some(2_000_000_000), "a failed read is not a zero balance");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The reviewers' cross note: decide counts open positions AND buys in flight against
/// `max_open_positions`, so with a cap of 1 (set here; the live configs carried 1 when this was
/// written, 3 since 2026-10-04) any stuck book state ends trading for the run without a word.  A
/// holder keeping its slot past `CAP_HOLD_ALARM_SLOTS` raises one level-4 alarm naming it and
/// its state — here on the refusals alone (no boundary runs); with slots still free,
/// `review_b8b_a_stuck_holder_alarms_while_other_slots_are_free`.
#[test]
fn review_f_a_stuck_cap_holder_raises_one_alarm() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("cap-stuck");
    let (mtx, mrx) = crate::metrics::ring(1_024);
    rt.metrics = mtx;
    rt.cfg.config_risk.max_open_positions = 1;
    let pid = rt.book.positions[0].id;
    let lead = pk(4);
    let list = a_list(lead, "hot");
    let mut refused = 0;
    for (i, slot) in [1_010u64, 1_100, 1_200, 1_300].into_iter().enumerate() {
        let mint = pk(0x40 + i as u8);
        seed_coin(&mut rt, mint, slot - 2);
        let d = rt.on_trigger(&a_trigger(mint, lead, slot, 2_000_000_000), &list, slot, 0, "sig");
        if matches!(d, crate::decide::Decision::Skip(crate::decide::SkipReason::RiskCap(crate::engine_json::RiskKey::MaxOpenPositions))) {
            refused += 1;
        }
    }
    assert_eq!(refused, 4, "setup: the open position holds the only slot");
    let alarms: Vec<(u8, String, String)> = review_f_alarms(&mrx).into_iter().filter(|(l, _, _)| *l == 4).collect();
    assert_eq!(alarms.len(), 1, "one alarm for one stuck holder: {alarms:?}");
    assert!(alarms[0].2.contains(&format!("position {pid}")) && alarms[0].2.contains("Open"), "{alarms:?}");
    assert_eq!(rt.counters.live.cap_held_alarms, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// ================================================================== review batch 2 (2026-10-03): money and safety rules
//
// Fix batch 2 of the whole-system review (`docs/review_2026-10-03/fixes/batch2_money.md`): the
// hourly cap's charge (L2), the daily credit cap (C5 / A6 / HI-5), decide against the build's
// deadline (L3), the live verdicts on our program's codes (D1 / D2 / D3), the list's age on the
// status line (G1 / J1).  The reviewers' tests where they exist (`D_program/tests/`), adapted to
// the batch-1 fixtures; each names the finding it pins.

/// A burst of `n` fixed Sender Max paths through one lane, the tips a lamport apart so every copy
/// signs distinct bytes: the shape of the shipped 35-path table, for the hourly meter.
fn review_b2_burst(n: usize, rung: u64) -> crate::burst::BurstPlan {
    let paths: Vec<serde_json::Value> = (0..n)
        .map(|i| serde_json::json!({"path": format!("sender_max_{i:02}"), "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1_100_000 + i as u64, "priority_multiplier": 1.0, "priority_floor_lamports": 10_000}))
        .collect();
    let table = crate::burst::BurstTable::parse(&serde_json::json!({"buy": paths, "max_bid_lamports": 100_000_000u64, "derivation": "test: n fixed paths on one lane"})).expect("table");
    let mut relays: BTreeMap<String, crate::config::RelayCfg> = BTreeMap::new();
    relays.insert("helius_sender_fra".into(), crate::config::RelayCfg::default());
    crate::burst::BurstPlan::resolve(&table, rung, &relays, false).expect("a shadow plan")
}

/// L2: one durable nonce per BUY intent means at most ONE of its copies can land (the rest fail
/// nonce validation before execution and cost nothing), yet the hourly meter was charged the size
/// plus the tips of EVERY copy — 35 copies at 1.1 M ≈ 0.0385 SOL that can never be spent, so a
/// 0.5 SOL/h cap stopped the live test after about five sends an hour.  The charge is the size
/// plus the costliest single copy (its tip + its priority + the base fee per signature), live and
/// on the paper path.
#[test]
fn review_l2_a_35_copy_buy_charges_its_size_and_one_copy() {
    // live
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("l2-hour");
    let plan = review_b2_burst(35, rt.engine.landing.priority_fee.0);
    let one_copy = plan.max_bid() + 5_000;
    let all_tips: u64 = plan.paths.iter().map(|p| p.tip_lamports).sum();
    rt.cfg.burst = Some(Arc::new(plan));
    let before = rt.sol_hour.len();
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    assert_eq!(b.sigs.len(), 35, "setup: one copy per path");
    assert_eq!(rt.sol_hour.len(), before + 1, "one charge per intent");
    let size = match &b.kind {
        SentKind::Buy(bb) => bb.size_lamports,
        _ => unreachable!(),
    };
    let charged = rt.sol_hour.back().map(|(_, s)| *s).expect("charged");
    assert!(
        (charged - (size + one_copy) as f64 / 1e9).abs() < 1e-12,
        "charged {charged} SOL; size + one copy = {}, size + all 35 tips = {}",
        (size + one_copy) as f64 / 1e9,
        (size + all_tips) as f64 / 1e9
    );
    let _ = std::fs::remove_dir_all(&dir);
    // the paper path: the same rule, on the size LIVE would have sent (review C4: shadow records
    // what live would do — the paper position keeps the engine's 1 SOL)
    let dir = std::env::temp_dir().join(format!("hft-rt-l2-paper-{}", std::process::id()));
    let v2 = EngineConfig::parse(&engine_v2_text(), std::path::Path::new("<v2>")).expect("v2");
    let mut rt = a_runtime_on(&dir, v2, crate::types::EnvelopeKind::Legacy);
    let plan = review_b2_burst(35, rt.engine.landing.priority_fee.0);
    let one_copy = plan.max_bid() + 5_000;
    rt.cfg.burst = Some(Arc::new(plan));
    let (mint, lead) = (pk(1), pk(4));
    seed_coin(&mut rt, mint, 1_000);
    assert!(rt.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), &a_list(lead, "hot"), 1_002, 0, "sig").is_act(), "{:?}", rt.counters.build_refusals);
    assert_eq!(rt.sender.drain().len(), 35, "setup: 35 recorded copies");
    assert_eq!(rt.book.positions[0].sol_in, 1_000_000_000, "the paper position keeps the engine's size");
    let live_size = (rt.engine.risk.min_with(&rt.cfg.config_risk).max_sol_per_position * 1e9) as u64;
    let charged = rt.sol_hour.back().map(|(_, s)| *s).expect("charged");
    assert!((charged - (live_size + one_copy) as f64 / 1e9).abs() < 1e-12, "paper charged {charged} SOL; live would charge {}", (live_size + one_copy) as f64 / 1e9);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A6 / C5 / HI-5: `risk.credits_per_day` never acted — the snapshot's `credits_24h` was the
/// constant 0.  The run's own credit meter (the one the status line and the lifetime budget read)
/// feeds it: a meter holding more than the cap skips a live buy with the credits cap, shadow
/// records the same would-be veto, and the meter is read again at the checkpoint.
#[test]
fn review_c5_the_credit_meter_feeds_the_daily_credit_cap() {
    use solana_signer::Signer;
    let now = crate::streams::unix_ns_now();
    let list = a_list(pk(4), "hot");
    // live: 1,200 credits in the last 24 h against a cap of 1,000
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("c5-credits");
    rt.cfg.config_risk.credits_per_day = 1_000;
    let hot = rt.hot.pubkey();
    // A's nonce comes back, so the decision reaches the caps
    rt.on_nonce_account(pk(0xA0), &review_f_nonce_data(hot, [0x33; 32]), 1_003, None);
    let meter = Arc::new(crate::streams::rpc::CreditMeter::new());
    meter.laser_bytes(60_000_000, now); // 60 MB × 20 µcredits = 1,200 credits
    rt.set_credit_meter(meter, now);
    seed_coin(&mut rt, pk(2), 1_004);
    let d = rt.on_trigger(&a_trigger(pk(2), pk(4), 1_006, 2_000_000_000), &list, 1_006, 0, "sig2");
    assert_eq!(d, Decision::Skip(SkipReason::RiskCap(crate::engine_json::RiskKey::CreditsPerDay)), "{:?}", rt.counters.by_reason);
    let _ = std::fs::remove_dir_all(&dir);
    // shadow: an empty meter vetoes nothing; credits spent later reach the snapshot at the next
    // checkpoint, and the would-be veto is recorded while the paper position opens
    let dir = std::env::temp_dir().join(format!("hft-rt-c5-paper-{}", std::process::id()));
    let v2 = EngineConfig::parse(&engine_v2_text(), std::path::Path::new("<v2>")).expect("v2");
    let mut rt = a_runtime_on(&dir, v2, crate::types::EnvelopeKind::Legacy);
    rt.cfg.config_risk.credits_per_day = 1_000;
    let meter = Arc::new(crate::streams::rpc::CreditMeter::new());
    rt.set_credit_meter(meter.clone(), now);
    seed_coin(&mut rt, pk(1), 1_000);
    let Decision::Act(p) = rt.on_trigger(&a_trigger(pk(1), pk(4), 1_002, 2_000_000_000), &list, 1_002, 0, "sig") else { panic!("shadow opens") };
    assert_eq!(p.risk_veto, None, "an empty meter vetoes nothing");
    meter.laser_bytes(60_000_000, now);
    rt.checkpoint();
    seed_coin(&mut rt, pk(2), 1_000);
    let Decision::Act(p) = rt.on_trigger(&a_trigger(pk(2), pk(4), 1_002, 2_000_000_000), &list, 1_002, 0, "sig2") else { panic!("shadow opens") };
    assert_eq!(p.risk_veto, Some(crate::engine_json::RiskKey::CreditsPerDay), "the would-be veto once the meter holds more than the cap");
    let _ = std::fs::remove_dir_all(&dir);
}

/// L3 at the runtime: a live trigger decided when the bot's clock already reads its deadline slot
/// (trigger + `deadline_offset_slots`) acted, leased a nonce and was refused by the builder
/// (`DeadlineNotAhead`), counted as a build refusal; it is a named `TriggerStale` skip now, and
/// nothing is leased or built.
#[test]
fn review_l3_a_trigger_decided_at_its_deadline_is_a_named_skip() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("l3-deadline");
    let offset = rt.engine.keys_pinned().deadline_offset_slots;
    seed_coin(&mut rt, pk(2), 1_004);
    let free = rt.landing.nonces.free_count();
    assert!(free > 0, "setup: a free nonce");
    let built = rt.counters.intents_built;
    let d = rt.on_trigger(&a_trigger(pk(2), pk(4), 1_006, 2_000_000_000), &a_list(pk(4), "hot"), 1_006 + offset, 0, "sig2");
    assert_eq!(d, Decision::Skip(SkipReason::TriggerStale), "refusals {:?}", rt.counters.build_refusals);
    assert!(rt.counters.build_refusals.keys().all(|k| !k.contains("DeadlineNotAhead")), "the builder refused it instead: {:?}", rt.counters.build_refusals);
    assert_eq!((rt.counters.intents_built, rt.landing.nonces.free_count()), (built, free), "nothing built, nothing leased");
    let _ = std::fs::remove_dir_all(&dir);
}

/// D1 (the reviewer's test): `215 TokenAccountFrozen` at our `sell_keep` re-armed the sell loop
/// (`_ => Open`), which then sent again up to 2 + 100 times; nothing can sell a frozen account
/// (`program/SPEC_CORE.md` §8): paused at once, no further send.
#[test]
fn live_sell_frozen_215_pauses_and_never_resends() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("frozen215");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    assert_eq!(sell.sigs.len(), 2, "two lanes");
    // both copies land and revert at our sell_keep (index 2) with 215 TokenAccountFrozen
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, Some(r#"{"InstructionError":[2,{"Custom":215}]}"#), &[], -505_001);
    rt.on_own_tx(&sell.sigs[1], 1_006, 4, Some(r#"{"InstructionError":[2,{"Custom":215}]}"#), &[], -505_001);
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { why: crate::exit_loop::PauseReason::Frozen215 }), "215 must pause, got {:?}", rt.book.positions[0].state);
    rt.on_slot_boundary(1_007, 6_000);
    rt.on_slot_boundary(1_020, 7_000);
    assert_eq!(rt.book.positions[0].sell.sends, 1, "no further send after a persistent code");
    let _ = std::fs::remove_dir_all(&dir);
}

/// D1 (the reviewer's test): OUR template-bug codes at `sell_keep` (here 213) pause the position
/// with `TemplateBug(code)` — the transaction we built is wrong, not the market — and never send
/// again (`classify.rs` `PauseTemplateBug`, DECISIONS 43).
#[test]
fn live_sell_template_bug_213_pauses_and_never_resends() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("bug213");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, Some(r#"{"InstructionError":[2,{"Custom":213}]}"#), &[], -505_001);
    rt.on_own_tx(&sell.sigs[1], 1_006, 4, Some(r#"{"InstructionError":[2,{"Custom":213}]}"#), &[], -505_001);
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { why: crate::exit_loop::PauseReason::TemplateBug(213) }), "213 must pause, got {:?}", rt.book.positions[0].state);
    rt.on_slot_boundary(1_007, 6_000);
    assert_eq!(rt.book.positions[0].sell.sends, 1, "no further send after a template bug");
    let _ = std::fs::remove_dir_all(&dir);
}

/// D1 (the reviewer's test): pump curve `6004` is `MintDoesNotMatchBondingCurve`
/// (`program/facts/pump_idl_sdk_2.0.0.json`), a persistent account-list error — NOT slippage (that
/// is the AMM's 6004 `ExceededSlippage`).  It was widened and re-sent like 6003; it is a template
/// bug of the curve sell now.
#[test]
fn live_curve_sell_6004_is_not_slippage() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("curve6004");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, Some(r#"{"InstructionError":[2,{"Custom":6004}]}"#), &[], -505_001);
    rt.on_own_tx(&sell.sigs[1], 1_006, 4, Some(r#"{"InstructionError":[2,{"Custom":6004}]}"#), &[], -505_001);
    assert_eq!(rt.book.positions[0].sell.n6003, 0, "a curve 6004 is a mint/curve mismatch, never a reason to widen");
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { why: crate::exit_loop::PauseReason::TemplateBug(6004) }), "{:?}", rt.book.positions[0].state);
    let _ = std::fs::remove_dir_all(&dir);
}

/// D1: the verdict is the most severe across the copies, not the last one to arrive — a template
/// bug on one lane's copy is not undone by a slippage on the other's.  And the same code at
/// another instruction is not our program's (D3): 213 at the close (index 3) re-sends.
#[test]
fn review_d1_the_most_severe_copy_decides_the_sell_verdict() {
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("d1-severe");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, Some(r#"{"InstructionError":[2,{"Custom":213}]}"#), &[], -505_001);
    rt.on_own_tx(&sell.sigs[1], 1_006, 4, Some(r#"{"InstructionError":[2,{"Custom":6003}]}"#), &[], -505_001);
    assert!(matches!(rt.book.positions[0].state, PosState::Paused { why: crate::exit_loop::PauseReason::TemplateBug(213) }), "the last copy's 6003 decided: {:?}", rt.book.positions[0].state);
    assert_eq!(rt.book.positions[0].sell.n6003, 0, "nothing widened");
    rt.on_slot_boundary(1_007, 6_000);
    assert_eq!(rt.book.positions[0].sell.sends, 1, "no further send");
    let _ = std::fs::remove_dir_all(&dir);
    // 213 at the CloseAccount (index 3): the close's row — the sell reverted with it, sent again
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("d1-close");
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, Some(r#"{"InstructionError":[3,{"Custom":213}]}"#), &[], -505_001);
    rt.on_own_tx(&sell.sigs[1], 1_006, 4, Some(r#"{"InstructionError":[3,{"Custom":213}]}"#), &[], -505_001);
    assert_eq!(rt.book.positions[0].state, PosState::Open, "not our program's code: re-armed, not paused");
    rt.on_slot_boundary(1_007, 6_000);
    assert_eq!(rt.book.positions[0].sell.sends, 2, "sent again");
    let _ = std::fs::remove_dir_all(&dir);
}

/// D2: a live BUY copy that lands and fails at OUR guard with a template-bug code (213 / 215 /
/// 216 / 201–204, `program/SPEC_CORE.md` §8: "template bug: stop the lane, alarm") only marked the
/// intent dead; every further buy failed the same way, bounded only by the failed-fee meter.  The
/// buy lane stops now: the KILL file with the reason, the kill flag, one level-4 alarm — from the
/// copy's own frame and from a status poll alike.  The same code at another instruction is not the
/// guard's and stops nothing (D3: keyed on the index).
#[test]
fn review_d2_a_guard_template_bug_stops_the_buy_lane() {
    use std::sync::atomic::Ordering;
    // the copy's own frame: 213 at index 3, the guard of the legacy BUY
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("d2-guard");
    let (mtx, mrx) = crate::metrics::ring(1_024);
    rt.metrics = mtx;
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    rt.on_own_tx(&b.sigs[0], 1_007, 4, Some(r#"{"InstructionError":[3,{"Custom":213}]}"#), &[], -1_805_000);
    assert_eq!(rt.kill.load(Ordering::Relaxed), crate::metrics::KILL_KILL, "the buy lane is stopped");
    let kill = std::fs::read_to_string(dir.join("KILL")).expect("the KILL file names the reason");
    assert!(kill.contains("guard_template_bug") && kill.contains("213"), "{kill}");
    let alarms: Vec<(u8, String, String)> = review_f_alarms(&mrx).into_iter().filter(|(l, _, _)| *l == 4).collect();
    assert_eq!(alarms.len(), 1, "{alarms:?}");
    assert_eq!(alarms[0].1, "guard_template_bug");
    let _ = std::fs::remove_dir_all(&dir);
    // a status poll that finds the copy failed (its frame was lost): the same stop
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("d2-poll");
    let (b, _seeded, _mint2, d) = review_f_buy_in_close_out(&mut rt, &reads);
    let mut vals = vec![serde_json::Value::Null; b.sigs.len()];
    vals[0] = serde_json::json!({"slot": d - 3, "err": {"InstructionError": [3, {"Custom": 216}]}, "confirmationStatus": "processed"});
    rt.on_live_rpc_reply("getSignatureStatuses", &serde_json::json!([b.sigs.clone()]), &serde_json::json!({"result": {"context": {"slot": d}, "value": vals}}));
    assert!(!rt.live.sent.iter().any(|s| s.intent_id == b.intent_id), "setup: the BUY is dead");
    assert_eq!(rt.kill.load(Ordering::Relaxed), crate::metrics::KILL_KILL, "a guard template bug found by the poll stops the lane too");
    assert!(std::fs::read_to_string(dir.join("KILL")).map(|k| k.contains("216")).unwrap_or(false));
    let _ = std::fs::remove_dir_all(&dir);
    // 213 at the BUY's own index (6): not the guard — dead, no stop
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("d2-other");
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    rt.on_own_tx(&b.sigs[0], 1_007, 4, Some(r#"{"InstructionError":[6,{"Custom":213}]}"#), &[], -1_805_000);
    assert!(!rt.live.sent.iter().any(|s| s.intent_id == b.intent_id), "dead");
    assert_eq!(rt.kill.load(Ordering::Relaxed), 0, "not the guard's code");
    assert!(!dir.join("KILL").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// D3: live read the code alone, so `Custom(0)` from `InitializeAccount3` (the Token program's
/// `NotRentExempt`) was taken for the System program's `AccountAlreadyInUse` at the seeded
/// account's creation and stopped every buy with a false `seeded_in_use`.  Keyed on (index, code)
/// through the intent's IndexMap: 0 at the create (index 4) still stops the lane for the
/// signature audit; 0 at InitializeAccount3 (index 5) is a not-opened alarm and stops nothing.
#[test]
fn review_d3_custom_0_is_read_at_its_instruction() {
    use std::sync::atomic::Ordering;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("d3-init3");
    let (mtx, mrx) = crate::metrics::ring(1_024);
    rt.metrics = mtx;
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    rt.on_own_tx(&b.sigs[0], 1_007, 4, Some(r#"{"InstructionError":[5,{"Custom":0}]}"#), &[], -1_805_000);
    assert!(!rt.live.sent.iter().any(|s| s.intent_id == b.intent_id), "dead");
    assert_eq!(rt.kill.load(Ordering::Relaxed), 0, "InitializeAccount3's 0 is not AccountAlreadyInUse");
    assert!(!dir.join("KILL").exists());
    let alarms = review_f_alarms(&mrx);
    assert!(alarms.iter().all(|(_, c, _)| c != "seeded_in_use"), "{alarms:?}");
    assert!(alarms.iter().any(|(_, _, t)| t.contains("init3")), "the not-opened alarm names the instruction: {alarms:?}");
    let _ = std::fs::remove_dir_all(&dir);
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("d3-create");
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    rt.on_own_tx(&b.sigs[0], 1_007, 4, Some(r#"{"InstructionError":[4,{"Custom":0}]}"#), &[], -1_805_000);
    assert_eq!(rt.kill.load(Ordering::Relaxed), crate::metrics::KILL_KILL, "AccountAlreadyInUse at the create: stop and audit");
    assert!(std::fs::read_to_string(dir.join("KILL")).map(|k| k.contains("seeded_in_use")).unwrap_or(false));
    let _ = std::fs::remove_dir_all(&dir);
}

/// G1 / J1: the status line's list age and stale flag are the decision's — counted from the
/// file's `generated_at`, so a list the scorer wrote 11 days before the run shows STALE the moment
/// it is loaded (it read fresh, "reloaded 60s ago", for two hours).
#[test]
fn review_g1_the_status_line_reports_the_files_age() {
    let dir = std::env::temp_dir().join(format!("hft-rt-g1-status-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let rt = a_runtime(&dir.join("rt"));
    // the laptop's list: generated 2026-09-21T15:28:15Z; the run loads it on 2026-10-03T00:00:00Z
    let now: u64 = 1_790_985_600 * 1_000_000_000;
    let text = r#"{"generated_at":"2026-09-21T15:28:15Z","slot":449095528,"entries":[]}"#;
    let snap = ListSnapshot::parse(text.to_string(), std::path::Path::new("follow_list.json"), now).expect("list");
    let mut p = crate::ingest::Pipeline::new(&dir.join("pipe"), "t", crate::list::ListHandle::new(snap)).expect("pipeline");
    p.set_runtime(rt);
    let l = p.status(now + 60_000_000_000).list.expect("the list stat");
    assert!(l.stale, "a 11-day-old list is stale at load: {l:?}");
    assert_eq!(l.reloaded_s_ago, (now + 60_000_000_000) / 1_000_000_000 - 1_790_004_495, "the list's age as the stop counts it");
    drop(p);
    let _ = std::fs::remove_dir_all(&dir);
}

// ================================================================== review batch 3a (2026-10-03): the streams
//
// Fix batch 3a (`docs/review_2026-10-03/fixes/batch3a_streams.md`), finding A5: after a backbone
// reconnect LaserStream replays from the highest slot delivered, every replayed record stamped on
// arrival.  In a LaserStream-only live run the replayed slot IS the clock's, so a trigger from the
// outage passed the gap rule (`now_slot + 1`), the deadline check and the 10 ms age gate, and its
// copies failed the guard's deadline on chain, paying the fee.  The reconnect is scripted here as
// the records the run sees: the session's `close` and gap, the resubscription's gap through the
// server's head, the replayed updates, then the live ones.

fn review_a5_trade_bytes(t: &crate::wire::events::Trade) -> Vec<u8> {
    let mut b = Vec::with_capacity(266);
    b.extend_from_slice(&wire::EVENT_CPI_TAG);
    b.extend_from_slice(&wire::TRADE_EVENT_DISC);
    b.extend_from_slice(t.mint.as_ref());
    b.extend_from_slice(&t.sol_amount.to_le_bytes());
    b.extend_from_slice(&t.token_amount.to_le_bytes());
    b.push(u8::from(t.is_buy));
    b.extend_from_slice(t.user.as_ref());
    b.extend_from_slice(&t.timestamp.to_le_bytes());
    for v in [t.virtual_sol_reserves, t.virtual_token_reserves, t.real_sol_reserves, t.real_token_reserves] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(t.fee_recipient.as_ref());
    b.extend_from_slice(&t.fee_basis_points.to_le_bytes());
    b.extend_from_slice(&t.fee.to_le_bytes());
    b.extend_from_slice(t.creator.as_ref());
    b.extend_from_slice(&t.creator_fee_basis_points.to_le_bytes());
    b.extend_from_slice(&t.creator_fee.to_le_bytes());
    b.push(u8::from(t.track_volume));
    for v in [t.total_unclaimed_tokens, t.total_claimed_tokens, t.current_sol_volume] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&t.last_update_timestamp.to_le_bytes());
    b
}

/// A kind-3 LaserStream record of `user`'s pump `buy_exact_sol_in` of `lamports` on `mint` (the
/// direct layout the detector reads, `tests/shred_tier.rs`), with `trade` as its `TradeEvent`.
#[cfg(feature = "laserstream")]
fn review_a5_laser_buy(user: &solana_keypair::Keypair, mint: Pubkey, lamports: u64, slot: u64, txi: u64, trade: Option<&crate::wire::events::Trade>, at_ns: u64) -> crate::frame::Record {
    use solana_instruction::{AccountMeta, Instruction};
    use solana_message::VersionedMessage;
    use solana_transaction::versioned::VersionedTransaction;
    use yellowstone_grpc_proto::prelude::{
        subscribe_update::UpdateOneof, CompiledInstruction, InnerInstruction, InnerInstructions, Message, MessageHeader, SubscribeUpdate, SubscribeUpdateTransaction, SubscribeUpdateTransactionInfo, Transaction, TransactionStatusMeta,
    };
    use yellowstone_grpc_proto::prost::Message as _;
    let dummy = |i: usize| {
        let mut a = [0xD0u8; 32];
        a[0] = (i & 0xff) as u8;
        a[1] = ((i >> 8) & 0xff) as u8;
        a[31] = 0x11;
        Pubkey::new_from_array(a)
    };
    let mut accts: Vec<Pubkey> = (0..16).map(dummy).collect();
    for (i, k) in [(2, mint), (3, wire::bonding_curve(&mint)), (5, dummy(783)), (6, user.pubkey()), (11, wire::PUMP)] {
        accts[i] = k;
    }
    let mut data = wire::BUY_EXACT_SOL_IN_DISC.to_vec();
    data.extend_from_slice(&lamports.to_le_bytes());
    data.extend_from_slice(&0u64.to_le_bytes());
    let ix = Instruction { program_id: wire::PUMP, accounts: accts.iter().map(|k| AccountMeta::new(*k, *k == user.pubkey())).collect(), data };
    let msg = solana_message::Message::new_with_blockhash(&[ix], Some(&user.pubkey()), &solana_hash::Hash::new_from_array([9; 32]));
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg.clone()), &[user]).expect("sign");
    let sig: Vec<u8> = tx.signatures[0].as_ref().to_vec();
    let pump_ix = msg.account_keys.iter().position(|k| *k == wire::PUMP).expect("pump among the keys") as u32;
    let proto_msg = Message {
        header: Some(MessageHeader {
            num_required_signatures: u32::from(msg.header.num_required_signatures),
            num_readonly_signed_accounts: u32::from(msg.header.num_readonly_signed_accounts),
            num_readonly_unsigned_accounts: u32::from(msg.header.num_readonly_unsigned_accounts),
        }),
        account_keys: msg.account_keys.iter().map(|k| k.to_bytes().to_vec()).collect(),
        recent_blockhash: msg.recent_blockhash.to_bytes().to_vec(),
        instructions: msg.instructions.iter().map(|c| CompiledInstruction { program_id_index: u32::from(c.program_id_index), accounts: c.accounts.clone(), data: c.data.clone() }).collect(),
        versioned: false,
        address_table_lookups: Vec::new(),
        config: None,
    };
    let inner = trade.map(|t| vec![InnerInstructions { index: 0, instructions: vec![InnerInstruction { program_id_index: pump_ix, accounts: Vec::new(), data: review_a5_trade_bytes(t), stack_height: Some(2) }] }]).unwrap_or_default();
    let info = SubscribeUpdateTransactionInfo {
        signature: sig.clone(),
        is_vote: false,
        transaction: Some(Transaction { signatures: vec![sig], message: Some(proto_msg) }),
        meta: Some(TransactionStatusMeta { err: None, inner_instructions: inner, ..Default::default() }),
        index: txi,
    };
    let update = SubscribeUpdate { filters: vec![crate::streams::laser::FILTER_NAME.into()], update_oneof: Some(UpdateOneof::Transaction(SubscribeUpdateTransaction { transaction: Some(info), slot })), created_at: None };
    crate::frame::Record::new(crate::frame::kind::LASER, at_ns, at_ns, slot, update.encode_to_vec())
}

/// A live runtime with no position, the coin of `mint` created at 1,000 and traded at 1,001 (the
/// start of `live_runtime_with_a_position`), behind a pipeline whose list holds `lead` as "hot".
#[cfg(feature = "laserstream")]
fn review_a5_live_pipeline(tag: &str, lead: Pubkey, mint: Pubkey) -> (crate::ingest::Pipeline, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("hft-rt-a5-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    let engine = EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2");
    let mut tips = BTreeMap::new();
    tips.insert("helius_sender_fra".to_string(), vec![pk(0x71)]);
    tips.insert("jito_fra".to_string(), vec![pk(0x72)]);
    let cfg = RuntimeCfg {
        shadow: false,
        out_dir: dir.join("rt"),
        relays: vec!["helius_sender_fra".into(), "jito_fra".into()],
        tip_accounts: tips,
        tip_placeholder: pk(0x7A),
        executor: pk(0xE1),
        v1_record_every: 0,
        list_max_age_s: 7_200,
        config_risk: crate::config::Risk { max_open_positions: 10, max_sol_per_position: 3.0, max_sol_per_hour: 100.0, failed_copy_fees_sol_per_hour: 1.0, credits_per_day: 1_000_000, max_loss_sol: 0.0, min_balance_reserve_sol: 0.0, max_positions_per_mint: 1 },
        nonce_pool_size: 4,
        nonce_accounts: vec![pk(0xA0), pk(0xA1)],
        service_relay: "helius_rpc".into(),
        sell_verdict_slots: 4,
        reclaim_grace_slots: 2,
        guard_mode: crate::guard_rule::GuardMode::Tight,
        reclaim_wait_slots: 8,
        cu_limit_sweep: 50_000,
        burst: None,
        leader_slot_offset: 1,
        slot_leaders_refresh_s: 30,
        slot_leaders_limit: 200,
        buy_envelope: crate::types::EnvelopeKind::Legacy,
        sell_envelope: crate::types::EnvelopeKind::Legacy,
        fee_estimate_poll_ms: 2_000,
        run_id: 7,
        live_clock: crate::streams::LiveClock::new(),
        paper: crate::config::PaperCfg::default(),
    };
    std::fs::create_dir_all(dir.join("rt")).expect("mkdir");
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let mut rt = Runtime::new(&dir.join("rt"), "t", Arc::new(engine), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    rt.fee_config = Some(a_fee_config(95, 30));
    rt.landing.nonces = crate::landing::NoncePool::live(vec![(pk(0xA0), [0x11; 32]), (pk(0xA1), [0x22; 32])], 7);
    rt.live_sender = Some(Box::new(RefusingSender(Arc::new(std::sync::Mutex::new(std::collections::HashSet::new())))));
    rt.on_blockhash(1_000, [0xBB; 32]);
    let create = crate::wire::events::Create {
        name: "t".into(), symbol: "T".into(), mint, bonding_curve: wire::bonding_curve(&mint), user: pk(9), creator: pk(9), timestamp: 0,
        virtual_token_reserves: 1_073_000_000_000_000, virtual_sol_reserves: 30_000_000_000, real_token_reserves: 793_100_000_000_000,
        token_total_supply: 1_000_000_000_000_000, token_program: wire::TOKEN, is_mayhem_mode: Some(false), is_cashback_enabled: Some(false),
        quote_mint: None, virtual_quote_reserves: None, extra_u64: None, is_holder_reward: Some(false), bytes_unread: 0,
    };
    rt.apply_events(1_000, 1, &[(0, PumpEvent::Create(create))]);
    rt.apply_events(1_001, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)))]);
    let mut p = crate::ingest::Pipeline::new(&dir.join("pipe"), "t", crate::list::ListHandle::new(a_list(lead, "hot"))).expect("pipeline");
    p.set_runtime(rt);
    (p, dir)
}

/// A5: the replayed trigger of the outage is voided through the server's head; the first live
/// one after it acts.  Before the fix both replayed triggers were acted on — BUYs whose guard
/// deadline (trigger slot + 1) had passed on chain long before they were sent.
#[cfg(feature = "laserstream")]
#[test]
fn review_a5_a_trigger_replayed_after_a_backbone_reconnect_is_never_sent() {
    use crate::frame::{Control, Record};
    use crate::types::StreamId;
    let lead_kp = solana_keypair::Keypair::new_from_array([0x44; 32]);
    let market = solana_keypair::Keypair::new_from_array([0x55; 32]);
    let (lead, mint) = (lead_kp.pubkey(), pk(1));
    let (mut p, dir) = review_a5_live_pipeline("replay", lead, mint);
    let ms = 1_000_000u64;
    let trade = |user: Pubkey, sol: u64, vs: u64, vt: u64| a_trade(mint, user, true, sol, vs, vt);
    // the backbone up to slot 1,005: a market buy on the coin
    p.feed(review_a5_laser_buy(&market, mint, 300_000_000, 1_005, 3, Some(&trade(market.pubkey(), 300_000_000, 31_300_000_000, 1_030_000_000_000_000)), 10 * ms), StreamId::Laser);
    // the session ends; the resubscription replays from 1,005 and the server's head was 1,030
    p.feed(Record::control(11 * ms, 11 * ms, &Control::Close { stream: StreamId::Laser, reason: "stream closed".into() }), StreamId::Laser);
    p.feed(Record::control(11 * ms, 11 * ms, &Control::Gap { feeds: vec![StreamId::Laser], through_slot: None }), StreamId::Laser);
    p.feed(Record::control(9_000 * ms, 9_000 * ms, &Control::Gap { feeds: vec![StreamId::Laser], through_slot: Some(1_030) }), StreamId::Laser);
    // the replay, stamped as it arrives: a market buy refreshes the coin, then the lead's buys at
    // 1,020 and at the head itself
    p.feed(review_a5_laser_buy(&market, mint, 200_000_000, 1_015, 2, Some(&trade(market.pubkey(), 200_000_000, 31_500_000_000, 1_020_000_000_000_000)), 9_001 * ms), StreamId::Laser);
    p.feed(review_a5_laser_buy(&lead_kp, mint, 2_000_000_000, 1_020, 4, None, 9_002 * ms), StreamId::Laser);
    p.feed(review_a5_laser_buy(&lead_kp, mint, 2_100_000_000, 1_030, 4, None, 9_003 * ms), StreamId::Laser);
    // live again: a market buy, then the lead's next buy
    p.feed(review_a5_laser_buy(&market, mint, 100_000_000, 1_031, 2, Some(&trade(market.pubkey(), 100_000_000, 31_600_000_000, 1_010_000_000_000_000)), 9_400 * ms), StreamId::Laser);
    p.feed(review_a5_laser_buy(&lead_kp, mint, 2_200_000_000, 1_032, 4, None, 9_800 * ms), StreamId::Laser);
    let rt = p.runtime.as_ref().expect("runtime");
    let built: Vec<u64> = rt.live.sent.iter().filter(|s| matches!(s.kind, crate::runtime::SentKind::Buy(_))).filter_map(|s| rt.book.intents.iter().find(|b| b.id == s.intent_id).map(|b| b.built_slot)).collect();
    assert_eq!(built, vec![1_032], "no BUY for a trigger the replay delivered; the live one goes out: decisions {:?}, refusals {:?}", rt.counters.by_reason, rt.counters.build_refusals);
    assert_eq!(rt.counters.by_reason.get("gap"), Some(&2), "{:?}", rt.counters.by_reason);
    assert_eq!(p.counters.gaps, 2, "the session's gap and the resubscription's");
    drop(p);
    let _ = std::fs::remove_dir_all(&dir);
}

// ================================================================== review batch 4 (2026-10-04)
//
// Fix batch 4 of the whole-system review (`docs/review_2026-10-03/fixes/batch4_send_ops.md`): the
// leader map's age (E-09) and the in-box path at microsecond resolution with a bounded shadow
// sender (B2).

/// A shadow runtime on engine v2 whose burst carries a leader path (the 2026-09-30 six-path
/// table, as `the_leader_copy_follows_the_slot_leader_window_joined_with_the_map`), a chain
/// reader's inbox and a metrics ring.
fn review_e09_leader_runtime(tag: &str) -> (Runtime, crate::metrics::MetricsRx, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("hft-rt-{tag}-{}", std::process::id()));
    let v2 = EngineConfig::parse(&engine_v2_text(), std::path::Path::new("<v2>")).expect("v2");
    let table = crate::burst::BurstTable::parse(&serde_json::json!({
        "buy": [
            {"path": "node1_quic", "relay": "node1_fra", "variant": "quic", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 0},
            {"path": "sender_max_leader", "relay": "helius_sender_fra", "variant": "sender_max", "region": "leader", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "sender_max_fra", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000}
        ],
        "max_bid_lamports": 10000000,
        "derivation": "test fixture: a leader path beside its fixed fra copy"
    }))
    .expect("a table with a leader path");
    let mut relays: BTreeMap<String, crate::config::RelayCfg> = BTreeMap::new();
    for n in table.relay_names() {
        relays.insert(n, crate::config::RelayCfg::default());
    }
    let plan = crate::burst::BurstPlan::resolve(&table, v2.landing.priority_fee.0, &relays, false).expect("a shadow plan");
    let rt0 = a_runtime(&dir);
    let mut cfg = rt0.cfg.clone();
    drop(rt0);
    cfg.burst = Some(Arc::new(plan));
    for r in crate::leader_map::Region::ALL {
        cfg.tip_accounts.insert(r.sender_relay(), vec![pk(0x11), pk(0x12), pk(0x13)]);
    }
    cfg.tip_accounts.insert("node1_fra".into(), vec![pk(0x22)]);
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let (tx, rx) = crate::metrics::ring(64);
    let mut rt = Runtime::new(&dir, "t", Arc::new(v2), cfg, hot, tx, Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    (rt, rx, dir)
}

/// E-09: the leader map's `generated_at` was parsed and never compared with now, so a map whose
/// daily builder had stopped kept choosing the leader copy's region for ever.  A map older than
/// 48 h on the RECORD clock (the slot-leader reply's stamp: a replay judges it the same way) is
/// treated as absent — the leader copy falls back exactly as for a leader the map does not place
/// — each window left unjoined is counted, one alarm is raised per map, and a rewritten map is
/// used at once.
#[test]
fn review_e09_a_leader_map_older_than_48_hours_is_treated_as_absent() {
    use crate::leader_map::Region;
    let (mut rt, rx, dir) = review_e09_leader_runtime("e09-map-age");
    let t0 = crate::list::unix_ns_of_rfc3339("2026-10-01T00:00:00Z").expect("a stamp");
    let at = |s: u64| t0 + s * 1_000_000_000;
    let tyo_leader = pk(0xA1);
    let window = |rt: &mut Runtime, unix_ns: u64| {
        let leaders: Vec<String> = vec![tyo_leader.to_string(); 200];
        let reply = serde_json::json!({"method": "getSlotLeaders", "params": [1000, 200], "response": {"result": leaders}, "latency_ms": 3});
        rt.on_rpc_record(reply.to_string().as_bytes(), unix_ns);
    };
    rt.on_leader_regions("2026-10-01T00:00:00Z", &[(tyo_leader.to_string(), "tyo".into())]);
    // 47 h old at the window's record: in use
    window(&mut rt, at(47 * 3_600));
    assert_eq!(rt.leader_region_for(1_002), Some(Region::Tyo));
    assert_eq!(rt.counters.leader_map_stale, 0);
    assert!(review_f_alarms(&rx).iter().all(|(_, code, _)| code != "leader_map_stale"));
    // the same map at the next window, now past 48 h: absent
    window(&mut rt, at(48 * 3_600 + 1));
    assert_eq!(rt.leader_region_for(1_002), None, "a map older than 48 h places no leader");
    assert_eq!(rt.counters.leader_map_stale, 1);
    let alarms = review_f_alarms(&rx);
    assert_eq!(alarms.iter().filter(|(_, code, _)| code == "leader_map_stale").count(), 1, "{alarms:?}");
    // an acted trigger: the leader copy falls back to its own relay's lane (fra), where the fixed
    // fra copy already goes — dropped, as for an unknown leader, and counted as a fallback
    let (mint, lead) = (pk(1), pk(4));
    seed_coin(&mut rt, mint, 1_000);
    assert!(rt.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), &a_list(lead, "hot"), 1_002, 0, "sig").is_act(), "{:?}", rt.counters.build_refusals);
    let sent = rt.sender.drain();
    assert!(sent.iter().all(|s| s.relay != "helius_sender_tyo"), "{:?}", sent.iter().map(|s| (s.path.clone(), s.relay.clone())).collect::<Vec<_>>());
    assert_eq!((rt.counters.leader_region_used, rt.counters.leader_region_fallback), (0, 1));
    // every further window is counted; the alarm is raised once per map
    window(&mut rt, at(48 * 3_600 + 31));
    assert_eq!(rt.counters.leader_map_stale, 2);
    assert!(review_f_alarms(&rx).iter().all(|(_, code, _)| code != "leader_map_stale"), "one alarm per map");
    // the builder runs again: the rewritten map is used at once, on the clock the runtime holds
    rt.on_leader_regions("2026-10-03T00:00:00Z", &[(tyo_leader.to_string(), "tyo".into())]);
    assert_eq!(rt.leader_region_for(1_002), Some(Region::Tyo), "a fresh map is joined with the window in hand");
    window(&mut rt, at(48 * 3_600 + 61));
    assert_eq!(rt.leader_region_for(1_002), Some(Region::Tyo));
    assert_eq!(rt.counters.leader_map_stale, 2);
    let mint2 = pk(2);
    seed_coin(&mut rt, mint2, 1_000);
    assert!(rt.on_trigger(&a_trigger(mint2, lead, 1_002, 2_000_000_000), &a_list(lead, "hot"), 1_002, 0, "sig2").is_act(), "{:?}", rt.counters.build_refusals);
    assert!(rt.sender.drain().iter().any(|s| s.relay == "helius_sender_tyo" && s.path == "sender_max_leader"));
    assert_eq!((rt.counters.leader_region_used, rt.counters.leader_region_fallback), (1, 1));
    drop(rt);
    let _ = std::fs::remove_dir_all(&dir);
}

/// B2, the buckets: 50 µs steps under 5 ms, coarse above, keys that sort by their lower edge.
#[test]
fn review_b2_the_in_box_buckets_are_50_microseconds_wide() {
    use super::timing::in_box_bucket;
    assert_eq!(in_box_bucket(0), "000000-000050us");
    assert_eq!(in_box_bucket(49_999), "000000-000050us");
    assert_eq!(in_box_bucket(50_000), "000050-000100us");
    assert_eq!(in_box_bucket(337_000), "000300-000350us");
    assert_eq!(in_box_bucket(4_999_999), "004950-005000us");
    assert_eq!(in_box_bucket(5_000_000), "005000-010000us");
    assert_eq!(in_box_bucket(9_999_999), "005000-010000us");
    assert_eq!(in_box_bucket(10_000_000), "010000-050000us");
    assert_eq!(in_box_bucket(50_000_000), "050000+us");
    assert_eq!(in_box_bucket(u64::MAX), "050000+us");
    let keys = [in_box_bucket(60_000), in_box_bucket(1_200_000), in_box_bucket(7_000_000), in_box_bucket(20_000_000), in_box_bucket(80_000_000)];
    let mut sorted = keys.to_vec();
    sorted.sort();
    assert_eq!(sorted, keys.to_vec(), "the keys sort by their lower edge");
}

/// B2: a shadow run recorded no per-copy send stamp anywhere a report could read it — the
/// `ShadowSender` kept every record in a `Vec` nothing drained (35 more per intent, for ever) and
/// the only in-box figure was a whole-millisecond histogram taken BEFORE the send.  Every BUY now
/// adds one count to each of two 50 µs histograms on the live clock — receive → first hand-off,
/// receive → last hand-off — in the counters only (no row carries them: a replay's rows stay
/// byte-identical), and the shadow sender keeps a bounded tail.
#[test]
fn review_b2_every_buy_is_timed_in_box_and_the_shadow_sender_is_bounded() {
    let dir = std::env::temp_dir().join(format!("hft-rt-b2-inbox-{}", std::process::id()));
    let v2 = EngineConfig::parse(&engine_v2_text(), std::path::Path::new("<v2>")).expect("v2");
    let mut rt = a_runtime_on(&dir, v2, crate::types::EnvelopeKind::Legacy);
    let mut plan = review_b2_burst(35, rt.engine.landing.priority_fee.0);
    plan.first_batch = 7;
    rt.cfg.burst = Some(Arc::new(plan));
    let lead = pk(4);
    let list = a_list(lead, "hot");
    let lower_edge = |h: &BTreeMap<String, u64>| -> u64 { h.keys().next().and_then(|k| k.get(..6)).and_then(|d| d.parse().ok()).expect("a bucket key that starts with its lower edge") };
    let intents = 20u64;
    for i in 0..intents {
        let mint = pk(100 + i as u8);
        seed_coin(&mut rt, mint, 1_000);
        let mut t = a_trigger(mint, lead, 1_002, 2_000_000_000);
        t.key.lead_txi = 5 + i as u32;
        // stamped on the runtime's own clock, as a live source stamps a record
        t.recv_mono_ns = rt.cfg.live_clock.mono_ns();
        assert!(rt.on_trigger(&t, &list, 1_002, 0, &format!("sig{i}")).is_act(), "intent {i}: {:?}", rt.counters.build_refusals);
        if i == 0 {
            assert_eq!(rt.counters.in_box_first_us_hist.values().sum::<u64>(), 1, "one count per BUY: {:?}", rt.counters.in_box_first_us_hist);
            assert_eq!(rt.counters.in_box_last_us_hist.values().sum::<u64>(), 1, "{:?}", rt.counters.in_box_last_us_hist);
            assert!(lower_edge(&rt.counters.in_box_first_us_hist) <= lower_edge(&rt.counters.in_box_last_us_hist), "the last hand-off is not before the first");
        }
    }
    assert_eq!(rt.counters.intents_built, intents, "{:?}", rt.counters.build_refusals);
    assert_eq!(rt.counters.burst_second_batches, intents, "setup: two batches per intent (7 + 28)");
    assert_eq!(rt.counters.in_box_first_us_hist.values().sum::<u64>(), intents);
    assert_eq!(rt.counters.in_box_last_us_hist.values().sum::<u64>(), intents);
    // the shadow sender: 700 copies went through it, a bounded tail is kept — the newest
    assert_eq!(rt.sender.sent_total(), 35 * intents);
    assert!(rt.sender.len() <= crate::landing::ShadowSender::KEEP, "{} records held after {} copies", rt.sender.len(), 35 * intents);
    let tail = rt.sender.drain();
    assert_eq!(tail.last().map(|r| r.path.as_str()), Some("sender_max_34"), "the newest record is the last copy sent");
    assert!(tail.len() >= 35, "a test still reads the last intent's copies");
    // nothing of the timing on any row
    rt.finish_writes();
    for path in [&rt.decisions_path, &rt.intents_path] {
        let text = std::fs::read_to_string(path).expect("a log");
        assert!(!text.is_empty());
        assert!(!text.contains("in_box") && !text.contains("us_hist") && !text.contains("mono_ns"), "{}: a timing field on a row breaks the replay's byte identity", path.display());
    }
    // …and it is in the run's counters, which `run_summary.json` carries
    let counters = serde_json::to_value(&rt.counters).expect("counters");
    assert_eq!(counters["in_box_first_us_hist"].as_object().map(|o| o.values().filter_map(|v| v.as_u64()).sum::<u64>()), Some(intents));
    assert_eq!(counters["in_box_last_us_hist"].as_object().map(|o| o.values().filter_map(|v| v.as_u64()).sum::<u64>()), Some(intents));
    drop(rt);
    let _ = std::fs::remove_dir_all(&dir);
}

// ================================================================== review batch 8 (2026-10-04): the lead's third, its arrival score and its side wallets on the rows
//
// `docs/review_2026-10-03/fixes/batch8_bot_selection.md`: the scorer's arrival hints
// (`bot_hints.contention_tercile`, `ev_arrival`, `side_wallets`; `pump_scorer` batch 7) on the
// decision row and the live open row, and the buyers ahead of a fill counted apart from the
// lead's own side wallets (`k_strangers`, `side_ahead`).  Study: `22_edge_only_selection` run 4.

/// A list whose one wallet `lead` carries the given `bot_hints`.
fn review_b8_list(lead: Pubkey, hints: serde_json::Value) -> std::sync::Arc<ListSnapshot> {
    let text = serde_json::json!({"entries": [{"address": lead.to_string(), "role": "wallet", "class": "hot", "group": "g", "status": "listed", "bot_hints": hints}]}).to_string();
    ListSnapshot::parse(text, std::path::Path::new("<t>"), 0).expect("list")
}

/// The decision rows a shadow runtime on the v2 engine writes for one acting trigger (2 SOL)
/// and one skipped one (0.1 SOL: under the size floor) of `lead` — the raw lines.
fn review_b8_decision_rows(tag: &str, list: &std::sync::Arc<ListSnapshot>, lead: Pubkey) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("hft-rt-b8-{tag}-{}", std::process::id()));
    let engine = EngineConfig::parse(&engine_v2_text(), std::path::Path::new("<e>")).expect("engine");
    let mut rt = a_runtime_on(&dir, engine, crate::types::EnvelopeKind::Legacy);
    let mint = pk(1);
    seed_coin(&mut rt, mint, 1_000);
    assert!(rt.on_trigger(&a_trigger(mint, lead, 1_002, 2_000_000_000), list, 1_002, 0, "sig").is_act(), "{tag}: {:?}", rt.counters.build_refusals);
    let mut small = a_trigger(mint, lead, 1_003, 100_000_000);
    small.sig = [8u8; 64];
    assert!(matches!(rt.on_trigger(&small, list, 1_003, 0, "sig2"), crate::decide::Decision::Skip(crate::decide::SkipReason::SizeBelowFloor)), "{tag}");
    rt.finish_writes();
    let rows: Vec<String> = std::fs::read_to_string(&rt.decisions_path).expect("decisions").lines().filter(|l| l.contains("\"ev\":\"decision\"")).map(String::from).collect();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(rows.len(), 2, "{tag}: one act row, one skip row");
    rows
}

/// Item 3: every decision row of a listed lead — the act and the skip — carries the lead's
/// contention third and the scorer's `ev_arrival` when the list carries them; the third is
/// resolved as the fee and guard rules resolve it (the scorer's own, else its share through the
/// engine's bounds).  A list without the hints writes the line it wrote before: the two keys
/// are absent, and the line still ends on `txi_known`.
#[test]
fn the_decision_row_carries_the_leads_third_and_arrival_score_only_when_the_list_does() {
    let lead = pk(4);
    let hinted = review_b8_list(lead, serde_json::json!({"contention_tercile": "mid", "contention_share": 0.75, "ev_arrival": 0.0773, "fill_share_arrival": 0.25, "side_wallets": [{"address": pk(0x51).to_string(), "count": 3}]}));
    for row in review_b8_decision_rows("hinted", &hinted, lead) {
        let v: serde_json::Value = serde_json::from_str(&row).expect("json");
        assert_eq!((v["contention_tercile"].as_str(), v["ev_arrival"].as_f64()), (Some("mid"), Some(0.0773)), "{row}");
        assert!(row.ends_with(",\"contention_tercile\":\"mid\",\"ev_arrival\":0.0773}"), "appended at the end of the line: {row}");
        assert!(v.get("side_wallets").is_none() && v.get("fill_share_arrival").is_none(), "the row carries the third and the score, nothing else of the hints: {row}");
    }
    // a share alone: the engine's bounds (v2: 0.62 / 0.80) give the third; no score, no key
    let share_only = review_b8_list(lead, serde_json::json!({"contention_share": 0.9}));
    for row in review_b8_decision_rows("share", &share_only, lead) {
        let v: serde_json::Value = serde_json::from_str(&row).expect("json");
        assert_eq!(v["contention_tercile"].as_str(), Some("high"), "{row}");
        assert!(v.get("ev_arrival").is_none(), "{row}");
    }
    // under the scorer's depth the keys are null: nothing is written
    let thin = review_b8_list(lead, serde_json::json!({"contention_tercile": null, "contention_share": null, "ev_arrival": null, "side_wallets": []}));
    let plain = a_list(lead, "hot");
    let thin_rows = review_b8_decision_rows("thin", &thin, lead);
    let plain_rows = review_b8_decision_rows("plain", &plain, lead);
    assert_eq!(thin_rows, plain_rows, "a lead without a measured hint writes the lines of a list without hints");
    for row in &plain_rows {
        assert!(!row.contains("contention_tercile") && !row.contains("ev_arrival"), "{row}");
        assert!(row.ends_with("\"txi_known\":true}"), "the line a run before 2026-10-04 wrote: {row}");
    }
    // and the hinted act row is the plain act row plus the two keys — nothing else moved
    let hinted_rows = review_b8_decision_rows("hinted-2", &hinted, lead);
    assert_eq!(hinted_rows[0].replace(",\"contention_tercile\":\"mid\",\"ev_arrival\":0.0773}", "}"), plain_rows[0]);
}

/// A live BUY of the fixture's runtime on a fresh coin (mint `pk(2)`, trigger at `slot`, the
/// lead at index 5) under `list`; returns the sent intent.
fn review_b8_live_buy(rt: &mut Runtime, list: &std::sync::Arc<ListSnapshot>, lead: Pubkey, mint: Pubkey, slot: u64, sig: u8) -> crate::runtime::SentIntent {
    seed_coin(rt, mint, slot - 2);
    let mut t = a_trigger(mint, lead, slot, 2_000_000_000);
    t.sig = [sig; 64];
    assert!(rt.on_trigger(&t, list, slot, 0, "sig-b8").is_act(), "setup: the trigger acts ({:?})", rt.counters.by_reason);
    rt.live.sent.iter().find(|s| matches!(&s.kind, crate::runtime::SentKind::Buy(b) if b.mint == mint)).cloned().expect("the BUY in flight")
}

/// The `buy_landed` row of `intent_id` in the live log.
fn review_b8_open_row(rt: &mut Runtime, intent_id: u64) -> serde_json::Value {
    rt.writer.sync();
    let lines = std::fs::read_to_string(&rt.live_path).expect("live lines");
    let row = lines.lines().find(|l| l.contains("\"buy_landed\"") && l.contains(&format!("\"intent_id\":{intent_id},"))).unwrap_or_else(|| panic!("no buy_landed row of intent {intent_id}: {lines}"));
    serde_json::from_str(row).expect("json")
}

/// Items 2 and 3 on the live open row.  Behind the lead in its slot: its side wallet, a
/// stranger, its second side wallet, the lead itself again — then our fill.  `k_upper` counts
/// everyone but the lead and ourselves (3), as it always did; `k_strangers` leaves the lead's
/// side wallets out as well (1) and `side_ahead` says how many they were (2): the study counts a
/// fill right behind the lead's own side wallets as position 1.  The identities are the list's
/// AT THE TIME OF THE BUY, carried on the sent intent — the row also carries the lead's third and
/// its `ev_arrival` from that same moment.  A lead whose entry names nobody still gets the two
/// counts (`side_ahead` 0); a list without the identities writes the row it wrote before.
#[test]
fn the_open_row_counts_strangers_apart_from_the_leads_side_wallets() {
    use solana_signer::Signer;
    let (mut rt, _reads, dir, _mint, _refused) = live_runtime_with_a_position("b8-strangers");
    let hot = rt.hot.pubkey();
    let lead = pk(4);
    let (side1, side2, stranger) = (pk(0x51), pk(0x52), pk(0x60));
    let buy_of = |rt: &mut Runtime, mint: Pubkey, user: Pubkey, slot: u64, txi: u32| rt.apply_events(slot, txi, &[(0, PumpEvent::Trade(a_trade(mint, user, true, 300_000_000, 31_500_000_000, 1_020_000_000_000_000)))]);
    let land = |rt: &mut Runtime, sent: &crate::runtime::SentIntent, mint: Pubkey, slot: u64, txi: u32| {
        let mut fill = a_trade(mint, hot, true, 10_000_000, 32_000_000_000, 1_005_000_000_000_000);
        fill.token_amount = 300_000_000_000;
        rt.on_own_tx(&sent.sigs[0], slot, txi, None, &[(3, PumpEvent::Trade(fill))], -12_200_000);
        // the chain's advance frees the nonce for the next BUY (the pool holds two)
        let n = sent.nonce.expect("a BUY leases a nonce");
        rt.on_nonce_account(n.account, &review_f_nonce_data(hot, [0x80 + (slot - 1_000) as u8; 32]), slot, Some(&sent.sigs[0]));
    };
    // the fixture's own BUY landed at 1_003: its nonce is free once the chain shows the advance
    rt.on_nonce_account(pk(0xA0), &review_f_nonce_data(hot, [0x33; 32]), 1_004, None);

    // (a) the list names two side wallets, a third and an arrival score
    let hinted = review_b8_list(lead, serde_json::json!({"contention_tercile": "high", "contention_share": 0.9, "ev_arrival": 0.0773,
        "side_wallets": [{"address": side1.to_string(), "count": 3}, {"address": side2.to_string(), "count": 2}]}));
    let mint_a = pk(2);
    let sent = review_b8_live_buy(&mut rt, &hinted, lead, mint_a, 1_010, 0x21);
    match &sent.kind {
        crate::runtime::SentKind::Buy(b) => {
            assert_eq!(b.side_wallets, Some(vec![side1, side2]), "the identities ride on the sent intent");
            assert_eq!((b.contention, b.ev_arrival), (Some(crate::fee_rule::Tercile::High), Some(0.0773)));
        }
        _ => unreachable!(),
    }
    for (user, txi) in [(side1, 6), (stranger, 7), (side2, 8), (lead, 9)] {
        buy_of(&mut rt, mint_a, user, 1_010, txi);
    }
    land(&mut rt, &sent, mint_a, 1_010, 12);
    let row = review_b8_open_row(&mut rt, sent.intent_id);
    assert_eq!(row["buyers_ahead"].as_array().map(|a| a.len()), Some(4), "{row}");
    assert_eq!((row["k_upper"].as_u64(), row["k_strangers"].as_u64(), row["side_ahead"].as_u64()), (Some(3), Some(1), Some(2)), "{row}");
    assert_eq!((row["contention_tercile"].as_str(), row["ev_arrival"].as_f64()), (Some("high"), Some(0.0773)), "{row}");

    // (b) the scorer names nobody for this lead (an empty list is still a measured statement):
    // the two counts are written, every buyer ahead is a stranger; no third, no score → no key
    let nobody = review_b8_list(lead, serde_json::json!({"contention_tercile": null, "ev_arrival": null, "side_wallets": []}));
    let mint_b = pk(3);
    let sent_b = review_b8_live_buy(&mut rt, &nobody, lead, mint_b, 1_020, 0x22);
    for (user, txi) in [(side1, 6), (stranger, 7)] {
        buy_of(&mut rt, mint_b, user, 1_020, txi);
    }
    land(&mut rt, &sent_b, mint_b, 1_020, 12);
    let row_b = review_b8_open_row(&mut rt, sent_b.intent_id);
    assert_eq!((row_b["k_upper"].as_u64(), row_b["k_strangers"].as_u64(), row_b["side_ahead"].as_u64()), (Some(2), Some(2), Some(0)), "{row_b}");
    assert!(row_b.get("contention_tercile").is_none() && row_b.get("ev_arrival").is_none(), "{row_b}");

    // (c) a list written before the scorer carried the identities: the row of before — the bot
    // cannot tell a side wallet from a stranger, and does not pretend to
    let plain = a_list(lead, "hot");
    let mint_c = pk(0x0C);
    let sent_c = review_b8_live_buy(&mut rt, &plain, lead, mint_c, 1_030, 0x23);
    match &sent_c.kind {
        crate::runtime::SentKind::Buy(b) => assert_eq!((b.side_wallets.clone(), b.contention, b.ev_arrival), (None, None, None)),
        _ => unreachable!(),
    }
    // nothing of the tags in the journal line of a BUY on a list without them
    let journal = serde_json::to_string(&sent_c).expect("json");
    assert!(!journal.contains("side_wallets") && !journal.contains("ev_arrival") && !journal.contains("\"contention\""), "{journal}");
    let back: crate::runtime::SentIntent = serde_json::from_str(&journal).expect("an intent written before the tags reads back");
    assert!(matches!(&back.kind, crate::runtime::SentKind::Buy(b) if b.side_wallets.is_none()));
    // …and the tags of (a) survive the journal (a restart between the send and the landing)
    let journal_a = serde_json::to_string(&sent).expect("json");
    assert!(journal_a.contains(&format!("\"side_wallets\":[\"{side1}\",\"{side2}\"]")), "base58, as every key on a line: {journal_a}");
    let back_a: crate::runtime::SentIntent = serde_json::from_str(&journal_a).expect("reads back");
    assert!(matches!(&back_a.kind, crate::runtime::SentKind::Buy(b) if b.side_wallets == Some(vec![side1, side2]) && b.contention == Some(crate::fee_rule::Tercile::High) && b.ev_arrival == Some(0.0773)));
    for (user, txi) in [(side1, 6), (stranger, 7)] {
        buy_of(&mut rt, mint_c, user, 1_030, txi);
    }
    land(&mut rt, &sent_c, mint_c, 1_030, 12);
    let row_c = review_b8_open_row(&mut rt, sent_c.intent_id);
    assert_eq!(row_c["k_upper"].as_u64(), Some(2), "{row_c}");
    for key in ["k_strangers", "side_ahead", "contention_tercile", "ev_arrival"] {
        assert!(row_c.get(key).is_none(), "{key} on a row whose list carried none: {row_c}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// ================================================================== review batch 8b (2026-10-04): more than one open position
//
// `docs/review_2026-10-03/fixes/batch8b_multi_position.md`: what still assumed a single open
// position once three were allowed live (`risk.max_open_positions` 3, 0.05 SOL a position) — the
// balance the next buy may use, the loss stop with buys in flight, one position per coin, the
// stuck-holder alarm per holder.  (The nonce-pool rule is in `config_tests.rs`, the snapshot's
// arithmetic in `decide.rs`.)

/// A live runtime with NO position yet: the batch-1 fixture's configuration on engine v2 (its
/// position cap makes every buy 0.01 SOL, its own ceiling is 4 positions), `max_open` slots and
/// four nonce accounts — one for every buy that can be in flight.
fn review_b8b_live_runtime(tag: &str, max_open: u32) -> (Runtime, std::sync::mpsc::Receiver<crate::streams::rpc::RpcMethod>, std::path::PathBuf) {
    let (seed, _reads, seed_dir, _mint, _refused) = live_runtime_with_a_position(&format!("b8b-{tag}-cfg"));
    let mut cfg = seed.cfg.clone();
    drop(seed);
    let _ = std::fs::remove_dir_all(&seed_dir);
    let dir = std::env::temp_dir().join(format!("hft-rt-b8b-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let nonces = [pk(0xA0), pk(0xA1), pk(0xA2), pk(0xA3)];
    cfg.out_dir = dir.clone();
    cfg.config_risk.max_open_positions = max_open;
    cfg.nonce_accounts = nonces.to_vec();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    let engine = EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2");
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let mut rt = Runtime::new(&dir, "t", Arc::new(engine), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    rt.fee_config = Some(a_fee_config(95, 30));
    rt.landing.nonces = crate::landing::NoncePool::live(nonces.iter().enumerate().map(|(i, k)| (*k, [0x11 + i as u8; 32])).collect(), 7);
    rt.live_sender = Some(Box::new(RefusingSender(Arc::new(std::sync::Mutex::new(std::collections::HashSet::new())))));
    rt.on_blockhash(1_000, [0xBB; 32]);
    let (reads_tx, reads_rx) = std::sync::mpsc::sync_channel(256);
    rt.chain_reads = Some(reads_tx);
    (rt, reads_rx, dir)
}

/// The hot key's balance as a `getBalance` reply reports it: the start-up read (the first one is
/// the run's starting point), the orphan sweep's every 60 s, a re-read.
fn review_b8b_balance(rt: &mut Runtime, lamports: u64, slot: u64) {
    use solana_signer::Signer;
    let hot = rt.hot.pubkey().to_string();
    let rec = serde_json::json!({"method": "getBalance", "params": [hot, {"commitment": "processed"}], "response": {"jsonrpc": "2.0", "id": 1, "result": {"context": {"slot": slot}, "value": lamports}}, "latency_ms": 3});
    rt.on_rpc_record(rec.to_string().as_bytes(), 1);
}

/// The size of every live buy of these fixtures (engine v2's position cap, 0.01 SOL) and the hot
/// key's change when one lands: the size, the fees, the tip and the seeded account's rent.
const REVIEW_B8B_SIZE: u64 = 10_000_000;
const REVIEW_B8B_LANDED_DELTA: i64 = -12_200_000;

/// Our own fill of a 0.01 SOL buy of `mint`, as its `TradeEvent` reports it.
fn review_b8b_fill(rt: &Runtime, mint: Pubkey) -> crate::wire::events::Trade {
    use solana_signer::Signer;
    let mut fill = a_trade(mint, rt.hot.pubkey(), true, REVIEW_B8B_SIZE, 32_000_000_000, 1_005_000_000_000_000);
    fill.token_amount = 300_000_000_000;
    fill
}

/// The BUYs in flight.
fn review_b8b_in_flight(rt: &Runtime) -> usize {
    rt.live.sent.iter().filter(|s| matches!(s.kind, crate::runtime::SentKind::Buy(_))).count()
}

/// A listed wallet's 2 SOL buy of `mint` at `slot` (the coin already seeded), decided.
fn review_b8b_trigger(rt: &mut Runtime, list: &std::sync::Arc<ListSnapshot>, lead: Pubkey, mint: Pubkey, slot: u64, n: u8) -> Decision {
    let mut t = a_trigger(mint, lead, slot, 2_000_000_000);
    t.sig = [0x30 + n; 64];
    t.key.lead_txi = 5 + n as u32;
    rt.on_trigger(&t, list, slot, 0, "sig-b8b")
}

/// Item 1 — the balance the next buy may use.  Three listed buys in one slot against a hot key
/// that funds two (each: its size plus what a buy costs beyond it) and the reserve.  The chain
/// balance moves only when a transaction of ours lands, so all three were approved against the
/// same lamports and the third would have failed on chain, its fee burned.  Now each BUY in
/// flight commits its size and its cost off the balance the next one is sized and vetoed against:
/// two go out, the third is a `balance_floor` skip.  A key that funds three takes all three — the
/// reserve is held once for the sum, not once per buy.
#[test]
fn review_b8b_three_triggers_in_one_slot_against_a_key_that_funds_two() {
    let lead = pk(4);
    let list = a_list(lead, "hot");
    let mints = [pk(0x41), pk(0x42), pk(0x43)];
    let run = |tag: &str, funded_buys: u64| -> (Runtime, std::path::PathBuf, Vec<Decision>, u64, u64) {
        let (mut rt, _reads, dir) = review_b8b_live_runtime(tag, 3);
        let (cost, reserve) = (rt.buy_cost_lamports(), rt.reserve_lamports());
        assert_eq!(rt.fixed_cost_lamports(), cost + reserve, "the floor's cost term: one buy's cost and the reserve");
        for m in mints {
            seed_coin(&mut rt, m, 1_008);
        }
        review_b8b_balance(&mut rt, funded_buys * (REVIEW_B8B_SIZE + cost) + reserve, 1_009);
        let decisions = mints.iter().enumerate().map(|(i, m)| review_b8b_trigger(&mut rt, &list, lead, *m, 1_010, i as u8)).collect();
        (rt, dir, decisions, cost, reserve)
    };
    // the key funds two
    let (rt, dir, d, cost, reserve) = run("floor-two", 2);
    assert!(d[0].is_act() && d[1].is_act(), "the two the key funds go out: {d:?} / {:?}", rt.counters.build_refusals);
    assert_eq!(d[2], Decision::Skip(SkipReason::RiskCap(crate::engine_json::RiskKey::BalanceFloor)), "the third was approved against lamports two buys in flight had already committed");
    assert_eq!(review_b8b_in_flight(&rt), 2);
    assert_eq!(rt.counters.by_reason.get("risk_cap:balance_floor"), Some(&1));
    assert_eq!(rt.hot_lamports, Some(2 * (REVIEW_B8B_SIZE + cost) + reserve), "nothing has landed: the chain balance still shows every lamport");
    let snap = rt.risk_snapshot(&mints[2]);
    assert_eq!(snap.in_flight_committed_lamports, 2 * (REVIEW_B8B_SIZE + cost), "each buy in flight commits its size and its cost");
    assert_eq!(snap.spendable_lamports(), Some(reserve), "what a third buy may count on is the reserve, which no buy may touch");
    let _ = std::fs::remove_dir_all(&dir);
    // the key funds three: all three go out
    let (rt, dir, d, _, _) = run("floor-three", 3);
    assert!(d.iter().all(|x| x.is_act()), "a key that funds three takes three — the reserve is held once: {d:?}");
    assert_eq!(review_b8b_in_flight(&rt), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Item 2 — the loss stop with three buys in flight and none landed.  The balance is debited at
/// the landing (the own-transaction frame's delta), which is also when a buy stops being "in
/// flight"; a buy still in flight has taken nothing from the balance, so adding its size back
/// made the loss read one size smaller per buy — 0.15 SOL low on three 0.05 SOL buys against the
/// 0.25 SOL stop.  Here: the run is 0.10 SOL down on the chain's own balance while three buys are
/// in flight; the loss reads 0.10 (it read 0.07), and the 0.10 SOL stop refuses the next buy.
#[test]
fn review_b8b_the_loss_stop_adds_nothing_back_for_buys_that_have_not_landed() {
    let (mut rt, _reads, dir) = review_b8b_live_runtime("loss-flight", 4);
    rt.cfg.config_risk.max_loss_sol = 0.10;
    let lead = pk(4);
    let list = a_list(lead, "hot");
    review_b8b_balance(&mut rt, 1_000_000_000, 1_007);
    assert_eq!(rt.hot_lamports_start, Some(1_000_000_000));
    for (i, m) in [pk(0x41), pk(0x42), pk(0x43)].into_iter().enumerate() {
        review_b8_live_buy(&mut rt, &list, lead, m, 1_010, 0x31 + i as u8);
    }
    assert_eq!(review_b8b_in_flight(&rt), 3);
    // the sweep's balance read: 0.10 SOL is gone since the start, and none of the three has landed
    review_b8b_balance(&mut rt, 900_000_000, 1_010);
    let snap = rt.risk_snapshot(&pk(0x44));
    assert_eq!((snap.in_flight_buys, snap.open_positions), (3, 0));
    assert!((snap.realised_loss_sol - 0.10).abs() < 1e-9, "start 1.0, balance 0.90, nothing landed: the loss is 0.10 SOL, read {}", snap.realised_loss_sol);
    // …and the stop holds: one slot is free, the fourth trigger is refused for the loss
    seed_coin(&mut rt, pk(0x44), 1_008);
    let d = review_b8b_trigger(&mut rt, &list, lead, pk(0x44), 1_010, 4);
    assert_eq!(d, Decision::Skip(SkipReason::RiskCap(crate::engine_json::RiskKey::LossStop)), "{:?}", rt.counters.by_reason);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Item 2 — the loss stop with one buy landed and booked, one landed whose fill is still being
/// fetched, one in flight.  A booked position's size is added back (the balance was debited for
/// it at its landing); so is a buy whose own frame debited the balance while it is still listed
/// (its fill carried no TradeEvent of ours and is being fetched); a buy that has not landed adds
/// nothing.  What is left is what the landings cost beyond their sizes.
#[test]
fn review_b8b_the_loss_stop_adds_back_only_what_the_balance_was_debited_for() {
    let (mut rt, _reads, dir) = review_b8b_live_runtime("loss-landed", 3);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    review_b8b_balance(&mut rt, 1_000_000_000, 1_007);
    let (mint_a, mint_b, mint_c) = (pk(0x41), pk(0x42), pk(0x43));
    let a = review_b8_live_buy(&mut rt, &list, lead, mint_a, 1_010, 0x31);
    let b = review_b8_live_buy(&mut rt, &list, lead, mint_b, 1_010, 0x32);
    let _c = review_b8_live_buy(&mut rt, &list, lead, mint_c, 1_010, 0x33);
    let cost = rt.buy_cost_lamports();
    let landing_cost = (-REVIEW_B8B_LANDED_DELTA) as u64 - REVIEW_B8B_SIZE;
    // A lands: its own frame carries the fill and the hot key's delta; the position is booked
    let fill = review_b8b_fill(&rt, mint_a);
    rt.on_own_tx(&a.sigs[0], 1_011, 7, None, &[(3, PumpEvent::Trade(fill))], REVIEW_B8B_LANDED_DELTA);
    assert_eq!(rt.hot_lamports, Some(1_000_000_000 - 12_200_000));
    assert_eq!((rt.book.positions.len(), rt.book.positions[0].sol_in, review_b8b_in_flight(&rt)), (1, REVIEW_B8B_SIZE, 2));
    let snap = rt.risk_snapshot(&pk(0x44));
    assert!((snap.realised_loss_sol - landing_cost as f64 / 1e9).abs() < 1e-9, "one landed and booked, two in flight: the loss is A's landing cost (0.0022 SOL), read {}", snap.realised_loss_sol);
    assert_eq!(snap.in_flight_committed_lamports, 2 * (REVIEW_B8B_SIZE + cost), "B and C are still to come off the balance");
    // B lands and its frame carries no TradeEvent of ours: the balance is debited, the fill is
    // fetched, B stays listed — its size is added back, and it commits nothing more
    rt.on_own_tx(&b.sigs[0], 1_011, 9, None, &[], REVIEW_B8B_LANDED_DELTA);
    assert_eq!(rt.hot_lamports, Some(1_000_000_000 - 24_400_000));
    assert!(rt.live.sent.iter().any(|s| s.intent_id == b.intent_id && s.landed_sig.is_some()), "B landed, its fill is being fetched");
    let snap = rt.risk_snapshot(&pk(0x44));
    assert!((snap.realised_loss_sol - 2.0 * landing_cost as f64 / 1e9).abs() < 1e-9, "two landings' costs (0.0044 SOL), read {}", snap.realised_loss_sol);
    assert_eq!(snap.in_flight_committed_lamports, REVIEW_B8B_SIZE + cost, "only C is still to come off the balance");
    assert_eq!((snap.in_flight_buys, snap.open_positions), (2, 1), "B still holds its slot");
    // B's fill reads back: it is booked, and the delta its frame already applied is not applied again
    let fill_b = review_b8b_fill(&rt, mint_b);
    let reply = serde_json::json!({"result": {"slot": 1_011, "meta": {"err": null, "preBalances": [987_800_000u64], "postBalances": [975_600_000u64],
        "innerInstructions": [{"index": 3, "instructions": [{"data": bs58::encode(review_a5_trade_bytes(&fill_b)).into_string()}]}]}}});
    rt.on_live_rpc_reply("getTransaction", &serde_json::json!([b.sigs[0].clone()]), &reply);
    assert_eq!((rt.book.positions.len(), review_b8b_in_flight(&rt)), (2, 1), "B is booked, C is in flight");
    assert_eq!(rt.hot_lamports, Some(1_000_000_000 - 24_400_000), "one landing, one debit");
    let snap = rt.risk_snapshot(&pk(0x44));
    assert!((snap.realised_loss_sol - 2.0 * landing_cost as f64 / 1e9).abs() < 1e-9, "read {}", snap.realised_loss_sol);
    assert_eq!(snap.in_flight_committed_lamports, REVIEW_B8B_SIZE + cost);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Takes a BUY in flight to the fetch of its fill with its own frame LOST: the deadline passes,
/// the nonce read says the account moved, a status names the landed copy.  Returns the slot.
fn review_b8b_landed_by_status(rt: &mut Runtime, reads: &std::sync::mpsc::Receiver<crate::streams::rpc::RpcMethod>, b: &crate::runtime::SentIntent) -> u64 {
    use solana_signer::Signer;
    let n = b.nonce.expect("a BUY holds a nonce");
    let d = b.deadline_slot + rt.cfg.reclaim_grace_slots + 1;
    rt.on_slot_boundary(d, 10_000);
    while reads.try_recv().is_ok() {}
    let hot = rt.hot.pubkey();
    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([n.account.to_string()]), &review_f_account_reply(&review_f_nonce_data(hot, [0x44; 32]), d));
    while reads.try_recv().is_ok() {}
    let mut vals = vec![serde_json::Value::Null; b.sigs.len()];
    vals[0] = serde_json::json!({"slot": d - 3, "err": null, "confirmationStatus": "processed"});
    rt.on_live_rpc_reply("getSignatureStatuses", &serde_json::json!([b.sigs.clone()]), &serde_json::json!({"result": {"context": {"slot": d}, "value": vals}}));
    d
}

/// Item 2 — a BUY booked WITHOUT its own frame (the frame was lost; a status named the landed
/// copy and `getTransaction` returned the fill).  Only a frame or a balance read ever moved the
/// running balance, so this position's size was added back to a balance it had never left: the
/// loss read (size + landing cost) low, and the floor counted lamports the chain no longer held,
/// until the next 60 s balance read.  The fetch's own balance delta is applied when the fill is
/// booked, and the balance is read again.
#[test]
fn review_b8b_a_buy_booked_from_a_fetched_fill_takes_its_delta_off_the_balance() {
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir) = review_b8b_live_runtime("loss-fetch", 3);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    review_b8b_balance(&mut rt, 1_000_000_000, 1_007);
    let mint = pk(0x41);
    let b = review_b8_live_buy(&mut rt, &list, lead, mint, 1_010, 0x31);
    let d = review_b8b_landed_by_status(&mut rt, &reads, &b);
    assert!(matches!(reads.try_recv(), Ok(RpcMethod::GetTransaction { signature }) if signature == b.sigs[0]), "setup: the fill is fetched");
    while reads.try_recv().is_ok() {}
    assert_eq!(rt.hot_lamports, Some(1_000_000_000), "setup: no frame, so nothing has moved the balance");
    let fill = review_b8b_fill(&rt, mint);
    let reply = serde_json::json!({"result": {"slot": d - 3, "meta": {"err": null, "preBalances": [1_000_000_000u64], "postBalances": [987_800_000u64],
        "innerInstructions": [{"index": 3, "instructions": [{"data": bs58::encode(review_a5_trade_bytes(&fill)).into_string()}]}]}}});
    rt.on_live_rpc_reply("getTransaction", &serde_json::json!([b.sigs[0].clone()]), &reply);
    let p = rt.book.positions.iter().find(|p| p.mint == mint).expect("booked from the fetched fill");
    assert_eq!((p.sol_in, review_b8b_in_flight(&rt)), (REVIEW_B8B_SIZE, 0));
    assert_eq!(rt.hot_lamports, Some(987_800_000), "the fetch's own delta comes off the balance: no frame did it");
    let snap = rt.risk_snapshot(&pk(0x44));
    assert!((snap.realised_loss_sol - 0.0022).abs() < 1e-9, "the landing's cost beyond its size, read {}", snap.realised_loss_sol);
    let mut reread = false;
    while let Ok(m) = reads.try_recv() {
        reread |= matches!(m, RpcMethod::GetBalance { .. });
    }
    assert!(reread, "the balance is read again: a 60 s read that fell between the landing and the fetch would have counted it twice");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Item 2 — the same for a BUY booked from its seeded account's balance (review F1: the fill
/// never read back).  What the buy cost is unknown there; its size is certain, comes off the
/// running balance, and the balance is read again — the read's own number then stands.
#[test]
fn review_b8b_a_buy_booked_from_its_seeded_balance_takes_its_size_off_the_balance() {
    use solana_signer::Signer;
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir) = review_b8b_live_runtime("loss-seeded", 3);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    review_b8b_balance(&mut rt, 1_000_000_000, 1_007);
    let mint = pk(0x41);
    let b = review_b8_live_buy(&mut rt, &list, lead, mint, 1_010, 0x31);
    let seeded = match &b.kind {
        crate::runtime::SentKind::Buy(bb) => bb.seeded,
        _ => unreachable!(),
    };
    let d = review_b8b_landed_by_status(&mut rt, &reads, &b);
    let hot = rt.hot.pubkey();
    // `getTransaction` answers null every time; the seeded account holds the tokens
    let mut reread = false;
    for s in d..d + 40 {
        if s > d {
            rt.on_slot_boundary(s, 11_000 + s);
        }
        while let Ok(m) = reads.try_recv() {
            match m {
                RpcMethod::GetTransaction { signature } => rt.on_live_rpc_reply("getTransaction", &serde_json::json!([signature]), &serde_json::json!({"result": null})),
                RpcMethod::GetAccountInfo { pubkey } if pubkey == seeded => {
                    rt.on_live_rpc_reply("getAccountInfo", &serde_json::json!([pubkey.to_string()]), &review_f_account_reply(&review_f_token_account(mint, hot, 777_000), s));
                }
                RpcMethod::GetBalance { .. } => reread = true,
                _ => {}
            }
        }
        if rt.book.positions.iter().any(|p| p.mint == mint) {
            break;
        }
    }
    let p = rt.book.positions.iter().find(|p| p.mint == mint).expect("booked from the seeded account's balance");
    assert_eq!((p.tokens, p.sol_in), (777_000, REVIEW_B8B_SIZE));
    while let Ok(m) = reads.try_recv() {
        reread |= matches!(m, RpcMethod::GetBalance { .. });
    }
    assert_eq!(rt.hot_lamports, Some(1_000_000_000 - REVIEW_B8B_SIZE), "the size it certainly took comes off the balance");
    assert!(reread, "and the balance is read again for what the landing really cost");
    // the read's own number stands
    review_b8b_balance(&mut rt, 987_800_000, d + 40);
    let snap = rt.risk_snapshot(&pk(0x44));
    assert!((snap.realised_loss_sol - 0.0022).abs() < 1e-9, "read {}", snap.realised_loss_sol);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A list of two listed hot wallets.
fn review_b8b_two_leads(a: Pubkey, b: Pubkey) -> std::sync::Arc<ListSnapshot> {
    let entries: Vec<serde_json::Value> = [a, b].iter().map(|x| serde_json::json!({ "address": x.to_string(), "role": "wallet", "class": "hot", "group": "g", "status": "listed" })).collect();
    ListSnapshot::parse(serde_json::json!({ "entries": entries }).to_string(), std::path::Path::new("<test>"), 0).expect("list")
}

/// Item 3 — one position per coin, live.  With a cap of 1 the bot could never hold two positions
/// in one coin; with 3 nothing refused a second buy of a coin it holds or has a BUY in flight
/// for.  `risk.max_positions_per_mint` (default 1) is the rule: a trigger on such a coin is the
/// skip `mint_held`, counted; a different coin is still bought; the coin is free again once
/// nothing of ours is on it; and with the number at 2 a second position is taken, a third not.
#[test]
fn review_b8b_a_coin_already_held_is_not_bought_again() {
    use solana_signer::Signer;
    let (mut rt, _reads, dir) = review_b8b_live_runtime("mint-held", 4);
    let hot = rt.hot.pubkey();
    let (lead, lead2) = (pk(4), pk(0x45));
    let list = review_b8b_two_leads(lead, lead2);
    let (coin, other) = (pk(0x41), pk(0x42));
    // the chain's advance of a ruled BUY's nonce frees it for the next one
    let free_nonce = |rt: &mut Runtime, sent: &crate::runtime::SentIntent, value: u8| {
        let n = sent.nonce.expect("a BUY leases a nonce");
        rt.on_nonce_account(n.account, &review_f_nonce_data(hot, [value; 32]), 1_011, Some(&sent.sigs[0]));
    };
    assert_eq!(rt.cfg.config_risk.max_positions_per_mint, 1, "the default");
    let a = review_b8_live_buy(&mut rt, &list, lead, coin, 1_010, 0x31);
    // a second listed wallet buys the same coin in the same slot: our BUY for it is in flight
    assert_eq!(review_b8b_trigger(&mut rt, &list, lead2, coin, 1_010, 1), Decision::Skip(SkipReason::MintHeld), "a BUY in flight holds the coin: {:?}", rt.counters.by_reason);
    assert_eq!(rt.risk_snapshot(&coin).mint_positions, 1);
    // a different coin is still bought
    review_b8_live_buy(&mut rt, &list, lead2, other, 1_010, 0x32);
    assert_eq!(review_b8b_in_flight(&rt), 2);
    // our BUY of the coin lands and reverts: nothing of ours is on the coin, it is bought again
    rt.on_own_tx(&a.sigs[0], 1_011, 4, Some(r#"{"InstructionError":[3,{"Custom":212}]}"#), &[], -5_000);
    free_nonce(&mut rt, &a, 0x81);
    assert_eq!(rt.risk_snapshot(&coin).mint_positions, 0, "a dead BUY holds nothing");
    let d = review_b8b_trigger(&mut rt, &list, lead2, coin, 1_011, 2);
    assert!(d.is_act(), "the coin is free again: {d:?} / {:?}", rt.counters.build_refusals);
    let a2 = rt.live.sent.iter().find(|s| matches!(&s.kind, crate::runtime::SentKind::Buy(b) if b.mint == coin)).cloned().expect("the second BUY of the coin");
    // it lands: the open position holds the coin
    let fill = review_b8b_fill(&rt, coin);
    rt.on_own_tx(&a2.sigs[0], 1_011, 12, None, &[(3, PumpEvent::Trade(fill))], REVIEW_B8B_LANDED_DELTA);
    free_nonce(&mut rt, &a2, 0x82);
    assert_eq!(rt.book.positions.iter().filter(|p| p.mint == coin).count(), 1);
    assert_eq!(review_b8b_trigger(&mut rt, &list, lead, coin, 1_012, 3), Decision::Skip(SkipReason::MintHeld), "an open position holds the coin: {:?}", rt.counters.by_reason);
    assert_eq!(rt.counters.by_reason.get("mint_held"), Some(&2), "counted under its own name");
    rt.writer.sync();
    let rows = std::fs::read_to_string(&rt.decisions_path).expect("decisions");
    assert_eq!(rows.lines().filter(|l| l.contains("\"decision\":\"mint_held\"") && l.contains("\"reason\":\"mint_held\"")).count(), 2, "{rows}");
    // the rule is the number in the risk block: with 2 a second position is taken, a third is not
    rt.cfg.config_risk.max_positions_per_mint = 2;
    let d = review_b8b_trigger(&mut rt, &list, lead2, coin, 1_012, 4);
    assert!(d.is_act(), "{d:?} / {:?}", rt.counters.build_refusals);
    assert_eq!(rt.risk_snapshot(&coin).mint_positions, 2, "the position and the second BUY in flight");
    assert_eq!(review_b8b_trigger(&mut rt, &list, lead, coin, 1_012, 5), Decision::Skip(SkipReason::MintHeld));
    assert_eq!(rt.risk_snapshot(&other).mint_positions, 1, "counted per coin");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Item 3 — the same rule in shadow: a skip, not a recorded veto, so the shadow twin's rows say
/// what the live run would do.  The paper position holds the coin until its paper sale settles.
#[test]
fn review_b8b_a_held_coin_is_skipped_in_shadow_too() {
    let dir = std::env::temp_dir().join(format!("hft-rt-b8b-shadow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mut rt = a_runtime(&dir);
    assert!(rt.cfg.shadow);
    let (lead, lead2) = (pk(4), pk(0x45));
    let list = review_b8b_two_leads(lead, lead2);
    let (coin, other) = (pk(0x41), pk(0x42));
    seed_coin(&mut rt, coin, 1_000);
    seed_coin(&mut rt, other, 1_000);
    assert!(review_b8b_trigger(&mut rt, &list, lead, coin, 1_002, 0).is_act(), "{:?}", rt.counters.build_refusals);
    assert_eq!(rt.counters.positions_opened, 1, "the paper position is open");
    assert_eq!(review_b8b_trigger(&mut rt, &list, lead2, coin, 1_002, 1), Decision::Skip(SkipReason::MintHeld), "{:?}", rt.counters.by_reason);
    assert!(review_b8b_trigger(&mut rt, &list, lead2, other, 1_002, 2).is_act(), "a different coin is still bought");
    assert_eq!((rt.counters.acted, rt.counters.positions_opened, rt.counters.by_reason.get("mint_held").copied()), (2, 2, Some(1)));
    // the flip sells at 1,003 and settles at 1,004: the coin is free again
    rt.apply_events(1_003, 1, &[(0, PumpEvent::Trade(a_trade(coin, pk(7), true, 500_000_000, 33_500_000_000, 990_000_000_000_000)))]);
    rt.on_slot_boundary(1_003, 1_000_000_000);
    assert_eq!(review_b8b_trigger(&mut rt, &list, lead2, coin, 1_003, 3), Decision::Skip(SkipReason::MintHeld), "selling still holds the coin");
    rt.apply_events(1_004, 1, &[(0, PumpEvent::Trade(a_trade(coin, pk(8), true, 100_000_000, 33_600_000_000, 989_000_000_000_000)))]);
    rt.on_slot_boundary(1_004, 2_000_000_000);
    assert!(rt.book.positions.iter().filter(|p| p.mint == coin).all(|p| matches!(p.state, PosState::Closed { .. })), "setup: the paper sale settled");
    assert!(review_b8b_trigger(&mut rt, &list, lead2, coin, 1_004, 4).is_act(), "{:?}", rt.counters.by_reason);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Item 4 — the stuck-holder alarm, per holder.  The alarm followed the OLDEST holder and was
/// raised only on a refusal for the cap, so with three slots a stuck position kept one of them
/// for ever unseen while the other two turned over.  Every holder — a position, a BUY in flight
/// — that has kept its slot for more than `CAP_HOLD_ALARM_SLOTS` raises one level-4 alarm,
/// whether or not the cap is full: here three slots, a position whose sell never lands and a BUY
/// nobody rules on, one slot free — no trigger is ever refused for the cap, and both are named.
#[test]
fn review_b8b_a_stuck_holder_alarms_while_other_slots_are_free() {
    use solana_signer::Signer;
    let (mut rt, reads, dir, _mint, _refused) = live_runtime_with_a_position("b8b-stuck");
    let (mtx, mrx) = crate::metrics::ring(4_096);
    rt.metrics = mtx;
    rt.cfg.config_risk.max_open_positions = 3;
    let hot = rt.hot.pubkey();
    // the fixture's own BUY landed at 1,003: its nonce is free once the chain shows the advance
    rt.on_nonce_account(pk(0xA0), &review_f_nonce_data(hot, [0x33; 32]), 1_004, None);
    let pid = rt.book.positions[0].id;
    // a BUY of another coin goes out at 1,006 and nothing is ever heard of it
    let b = review_f_second_buy(&mut rt, &reads, 1_006);
    let mut cap_held: Vec<String> = Vec::new();
    let run = |rt: &mut Runtime, from: u64, to: u64, out: &mut Vec<String>| {
        for s in from..=to {
            rt.on_slot_boundary(s, s * 1_000);
            while reads.try_recv().is_ok() {}
            out.extend(review_f_alarms(&mrx).into_iter().filter(|(l, c, _)| *l == 4 && c == "cap_held").map(|(_, _, t)| t));
        }
    };
    run(&mut rt, 1_007, 1_150, &mut cap_held);
    assert!(cap_held.is_empty(), "inside {} slots nothing is stuck: {cap_held:?}", crate::runtime::recovery::CAP_HOLD_ALARM_SLOTS);
    assert!(rt.book.positions.iter().any(|p| p.id == pid && matches!(p.state, PosState::Open | PosState::Selling)), "setup: the position still holds its slot");
    assert!(rt.live.sent.iter().any(|s| s.intent_id == b.intent_id), "setup: the BUY is still in flight");
    run(&mut rt, 1_151, 1_170, &mut cap_held);
    assert_eq!(cap_held.len(), 2, "one alarm per stuck holder, with a slot still free: {cap_held:?}");
    assert!(cap_held.iter().any(|t| t.contains(&format!("position {pid}"))), "{cap_held:?}");
    assert!(cap_held.iter().any(|t| t.contains(&format!("BUY intent {}", b.intent_id))), "{cap_held:?}");
    // the third slot kept turning over: no trigger was ever refused for the cap, and a third coin is bought
    assert_eq!(rt.counters.by_reason.get("risk_cap:max_open_positions"), None);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    seed_coin(&mut rt, pk(0x43), 1_169);
    let d = review_b8b_trigger(&mut rt, &list, lead, pk(0x43), 1_171, 7);
    assert!(d.is_act(), "{d:?} / {:?} / {:?}", rt.counters.by_reason, rt.counters.build_refusals);
    // once per holder
    run(&mut rt, 1_172, 1_190, &mut cap_held);
    assert_eq!((cap_held.len(), rt.counters.live.cap_held_alarms), (2, 2), "{cap_held:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Item 5, on the chain's side — the pool the start-up read INSTALLS (an account that is not an
/// initialised nonce, or whose authority is not the hot key, is left out and alarmed) must cover
/// the positions too: with two usable accounts of three and three positions allowed, the third
/// buy in flight would be a `no_nonce` skip for the whole run.  The start refuses it, as it
/// refused a pool below two.
#[test]
fn review_b8b_the_installed_nonce_pool_covers_the_position_cap() {
    use solana_signer::Signer;
    let (mut rt, _reads, dir) = review_b8b_live_runtime("nonces", 3);
    let hot = rt.hot.pubkey();
    let accounts = [pk(0xA0), pk(0xA1), pk(0xA2)];
    let reply = |authorities: [Pubkey; 3]| {
        let values: Vec<serde_json::Value> = authorities.iter().enumerate().map(|(i, a)| serde_json::json!({"data": [base64_of(&review_f_nonce_data(*a, [0x11 + i as u8; 32])), "base64"], "owner": "11111111111111111111111111111111", "lamports": 1_447_680})).collect();
        serde_json::json!({"result": {"context": {"slot": 1_000}, "value": values}})
    };
    // three accounts, all the hot key's: three positions are covered
    rt.install_live_nonces(&accounts, &reply([hot, hot, hot]));
    assert_eq!(rt.live_nonces(), (3, 3), "(installed, needed)");
    assert!(rt.nonces_ready());
    // the third account's authority is somebody else's: two usable accounts for three positions
    rt.install_live_nonces(&accounts, &reply([hot, hot, pk(0x77)]));
    assert_eq!(rt.live_nonces(), (2, 3));
    assert!(!rt.nonces_ready(), "two usable nonce accounts cannot carry three buys in flight");
    // with the cap at 2 (or 1) the same pool is enough; the floor of two stands
    rt.cfg.config_risk.max_open_positions = 2;
    assert!(rt.nonces_ready());
    rt.cfg.config_risk.max_open_positions = 1;
    assert_eq!(rt.live_nonces(), (2, 2), "never fewer than two");
    assert!(rt.nonces_ready());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Item 2 — principal that was already out when the run's starting balance was read: a live
/// position carried over a restart (re-armed in `Runtime::new` before any read).  The start
/// balance never held its size, yet the size was added back while it was open, and its sale's
/// proceeds then read as a gain — so the loss stop stayed loose by about that position's size for
/// the rest of the run (three carried positions of 0.05 SOL: 0.15 SOL against a 0.25 SOL stop).
/// The starting point is the balance PLUS the principal out at that moment.
#[test]
fn review_b8b_the_loss_stop_counts_the_principal_that_was_out_at_the_start() {
    use solana_signer::Signer;
    // a live position of 0.01 SOL is open before the run's first balance read
    let (mut rt, _reads, dir, mint, _refused) = live_runtime_with_a_position("b8b-carried");
    let hot = rt.hot.pubkey();
    assert_eq!((rt.hot_lamports_start, rt.book.positions[0].sol_in), (None, REVIEW_B8B_SIZE));
    review_b8b_balance(&mut rt, 1_000_000_000, 1_004);
    assert!(rt.risk_snapshot(&pk(0x44)).realised_loss_sol.abs() < 1e-12, "nothing is lost at the start");
    // it is sold at a loss: 0.006 SOL comes home for the 0.01 SOL that went out
    rt.on_slot_boundary(1_005, 5_000);
    let sell = rt.live.sent.iter().find(|s| matches!(s.kind, crate::runtime::SentKind::Sell { .. })).cloned().expect("the flip sell");
    let mut out = a_trade(mint, hot, false, 6_100_000, 31_003_900_000, 1_040_000_000_000_000);
    out.token_amount = 335_000_000_000;
    rt.on_own_tx(&sell.sigs[0], 1_006, 3, None, &[(2, PumpEvent::Trade(out))], 6_000_000);
    assert!(matches!(rt.book.positions[0].state, PosState::Closed { .. }), "{:?}", rt.book.positions[0].state);
    assert_eq!(rt.hot_lamports, Some(1_006_000_000));
    let snap = rt.risk_snapshot(&pk(0x44));
    assert!((snap.realised_loss_sol - 0.004).abs() < 1e-9, "0.01 SOL out before the start, 0.006 SOL home: the run lost 0.004 SOL, read {}", snap.realised_loss_sol);
    let _ = std::fs::remove_dir_all(&dir);
}

// ================================================================== review batch 9 (2026-10-04)
//
// `docs/review_2026-10-03/fixes/batch9_arms.md`: the reversed target's exits as paper arms beside
// the ten, a switch per arm family, and the arm set on our OWN landed fill in a live run.  (The
// arms' arithmetic against the study's is in `paper_tests.rs`; the evaluator's rule in
// `exit_loop_tests.rs`; the config keys in `config_tests.rs`.)

/// A shadow runtime as `a_runtime` builds it, with the paper switches of `paper`.
fn review_b9_shadow_runtime(tag: &str, paper: crate::config::PaperCfg) -> (Runtime, std::path::PathBuf) {
    let seed_dir = std::env::temp_dir().join(format!("hft-rt-b9-{tag}-seed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&seed_dir);
    std::fs::create_dir_all(&seed_dir).expect("mkdir");
    let seed = a_runtime(&seed_dir);
    let mut cfg = seed.cfg.clone();
    drop(seed);
    let _ = std::fs::remove_dir_all(&seed_dir);
    let dir = std::env::temp_dir().join(format!("hft-rt-b9-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    cfg.out_dir = dir.clone();
    cfg.paper = paper;
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let mut rt = Runtime::new(&dir, "t", Arc::new(engine()), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    (rt, dir)
}

/// The lines of the run's `paper_positions_t.jsonl`, parsed (after `finish_writes`).
fn review_b9_paper_rows(dir: &std::path::Path) -> Vec<serde_json::Value> {
    let text = std::fs::read_to_string(dir.join("paper_positions_t.jsonl")).expect("the paper file");
    text.lines().map(|l| serde_json::from_str(l).expect("a paper line")).collect()
}

/// Item 2 — a switch per paper family.  One acted trigger and one refused trigger the backbone
/// showed to be a buy, under four configs: everything on (the default) — both paper sizes carry
/// the ten and then the target's seventeen, the late-default copy carries its ten; the target's
/// arms off — the ten alone; the late-default copies off — nothing is queued; every arm off —
/// the acted trigger opens no paper position at all (the decision and its intent are unchanged).
#[test]
fn review_b9_the_switches_choose_what_the_paper_book_opens() {
    use crate::config::{PaperArms, PaperCfg};
    let run = |tag: &str, paper: PaperCfg| -> (Vec<serde_json::Value>, u64, u64, usize) {
        let (mut rt, dir) = review_b9_shadow_runtime(tag, paper);
        let (mint, other, lead) = (pk(1), pk(2), pk(4));
        let list = a_list(lead, "hot");
        seed_coin(&mut rt, mint, 1_000);
        seed_coin(&mut rt, other, 1_000);
        let t = a_trigger(mint, lead, 1_002, 2_000_000_000);
        assert!(rt.on_trigger(&t, &list, 1_002, 0, "sig-b9").is_act(), "{:?}", rt.counters.by_reason);
        rt.apply_events(1_002, 5, &[(0, PumpEvent::Trade(a_trade(mint, lead, true, 2_000_000_000, 33_000_000_000, 1_000_000_000_000_000)))]);
        // a trigger the detector refused, on another coin, the backbone later showing a buy
        rt.queue_late_default(&other, &lead, 1_002, 9, "padre", 0, &list);
        let queued = rt.late_pending.len();
        for k in 1..=4u64 {
            rt.apply_events(1_002 + k, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(7), true, 500_000_000, 33_000_000_000 + k * 500_000_000, 1_000_000_000_000_000 - k * 10_000_000_000_000)))]);
            rt.on_slot_boundary(1_003 + k, k * 1_000_000_000);
        }
        let intents = rt.counters.intents_built;
        rt.finish_writes();
        let rows = review_b9_paper_rows(&dir);
        let late = rt.counters.late_default_opened;
        let _ = std::fs::remove_dir_all(&dir);
        (rows, intents, late, queued)
    };
    let ids = |row: &serde_json::Value| -> Vec<String> { row["arms"].as_array().unwrap().iter().map(|a| format!("{}{}", a["id"].as_str().unwrap(), if a["protect"] == true { "+p" } else { "" })).collect() };
    let of = |rows: &[serde_json::Value], ev: &str| -> Vec<serde_json::Value> { rows.iter().filter(|r| r["ev"] == ev).cloned().collect() };
    const TEN: [&str; 10] = ["flip", "hold5", "hold6", "flow_all", "green1", "flip+p", "hold5+p", "hold6+p", "flow_all+p", "green1+p"];

    // the default: everything on
    let (rows, intents_on, late, queued) = run("on", PaperCfg::default());
    let (acted, late_rows) = (of(&rows, "paper_position"), of(&rows, "paper_late_default"));
    assert_eq!((acted.len(), late_rows.len(), late, queued), (2, 1, 1, 1), "two paper sizes and the late-default copy");
    for r in &acted {
        let got = ids(r);
        assert_eq!(got.len(), 27, "the ten and the target's seventeen");
        assert_eq!(&got[..10], &TEN[..], "the ten first, in their order");
        assert_eq!(&got[10..13], &["his_L40", "his_L40+cond", "his_L40+cond_cap1"]);
        assert_eq!(got[26], "35_30_30");
    }
    assert_eq!(ids(&late_rows[0]), TEN, "a late-default copy keeps its ten");
    assert!(of(&rows, "paper_live_fill").is_empty(), "shadow: nothing of ours is on chain");

    // the target's arms off: the ten alone, as before this batch
    let (rows, intents, _, _) = run("study", PaperCfg { arms: PaperArms { study: true, target: false }, late_default: true, age_out: true });
    assert_eq!(intents, intents_on);
    assert_eq!(of(&rows, "paper_position").iter().map(ids).collect::<Vec<_>>(), vec![TEN.to_vec(), TEN.to_vec()]);
    assert_eq!(of(&rows, "paper_late_default").len(), 1);

    // the late-default copies off: nothing is queued, nothing is opened
    let (rows, _, late, queued) = run("nolate", PaperCfg { arms: PaperArms::default(), late_default: false, age_out: true });
    assert_eq!((of(&rows, "paper_position").len(), of(&rows, "paper_late_default").len(), late, queued), (2, 0, 0, 0));

    // every paper arm off: the trigger is decided and built as it was, and opens no paper position
    let (rows, intents, late, queued) = run("off", PaperCfg { arms: PaperArms { study: false, target: false }, late_default: false, age_out: false });
    assert_eq!((rows.len(), late, queued), (0, 0, 0), "{rows:?}");
    assert_eq!(intents, intents_on, "the switches touch no decision and no intent");
}

/// Item 3 — the arms on OUR OWN fill, live.  A BUY that lands with its own frame books the live
/// position from the chain and — one message to the paper thread — opens the whole arm set on
/// that fill: its real size, the tokens and the SOL the chain reported, the reserves it left,
/// the position's id.  The trigger's own paper positions (the study's fill, 1 and 3 SOL) are
/// written beside it as before.  A BUY booked WITHOUT its frame (the fill fetched later) opens
/// none and is counted: the trades since its landing were never shown to a new window.
#[test]
fn review_b9_a_live_position_opens_the_arm_set_on_its_own_fill() {
    use crate::streams::rpc::RpcMethod;
    let (mut rt, reads, dir) = review_b8b_live_runtime("b9-own", 3);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    review_b8b_balance(&mut rt, 1_000_000_000, 1_007);
    let (mint_a, mint_b) = (pk(0x41), pk(0x42));
    let a = review_b8_live_buy(&mut rt, &list, lead, mint_a, 1_010, 0x31);
    let b = review_b8_live_buy(&mut rt, &list, lead, mint_b, 1_010, 0x32);
    // A lands in the next slot at index 7: the frame carries our fill; then, as the feed does,
    // the frame's events reach the cache and the books
    let fill = review_b8b_fill(&rt, mint_a);
    let events = [(3, PumpEvent::Trade(fill.clone()))];
    rt.on_own_tx(&a.sigs[0], 1_011, 7, None, &events, REVIEW_B8B_LANDED_DELTA);
    rt.apply_events(1_011, 7, &events);
    assert_eq!((rt.counters.paper_live_fills, rt.counters.paper_live_fills_unframed), (1, 0));
    let position_id = rt.book.positions.iter().find(|p| p.mint == mint_a).expect("booked from the chain").id;
    // a stranger buys behind us, and the slot closes
    rt.apply_events(1_011, 9, &[(0, PumpEvent::Trade(a_trade(mint_a, pk(7), true, 200_000_000, 32_200_000_000, 998_800_000_000_000)))]);
    rt.on_slot_boundary(1_012, 1_000_000_000);
    rt.apply_events(1_012, 2, &[(0, PumpEvent::Trade(a_trade(mint_a, pk(7), true, 100_000_000, 32_300_000_000, 995_700_000_000_000)))]);
    rt.on_slot_boundary(1_013, 2_000_000_000);
    // B's frame is lost: a status names its copy, the fill is fetched — booked, but no arm set
    while reads.try_recv().is_ok() {}
    let d = review_b8b_landed_by_status(&mut rt, &reads, &b);
    assert!(std::iter::from_fn(|| reads.try_recv().ok()).any(|m| matches!(m, RpcMethod::GetTransaction { ref signature } if *signature == b.sigs[0])), "setup: B's fill is fetched");
    let fill_b = review_b8b_fill(&rt, mint_b);
    let reply = serde_json::json!({"result": {"slot": d - 3, "meta": {"err": null, "preBalances": [987_800_000u64], "postBalances": [975_600_000u64],
        "innerInstructions": [{"index": 3, "instructions": [{"data": bs58::encode(review_a5_trade_bytes(&fill_b)).into_string()}]}]}}});
    rt.on_live_rpc_reply("getTransaction", &serde_json::json!([b.sigs[0].clone()]), &reply);
    assert!(rt.book.positions.iter().any(|p| p.mint == mint_b), "setup: B is booked from the fetched fill");
    assert_eq!((rt.counters.paper_live_fills, rt.counters.paper_live_fills_unframed), (1, 1), "a fill booked without its frame opens no arm set, and is counted");
    rt.finish_writes();
    let rows = review_b9_paper_rows(&dir);
    let own: Vec<&serde_json::Value> = rows.iter().filter(|r| r["ev"] == "paper_live_fill").collect();
    assert_eq!(own.len(), 1, "one arm set, on A's fill");
    let r = own[0];
    assert_eq!(r["position_id"], position_id, "the live position's id");
    assert_eq!((r["mint"].as_str(), r["lead"].as_str()), (Some(mint_a.to_string().as_str()), Some(lead.to_string().as_str())));
    assert_eq!((r["slot"].as_u64(), r["lead_txi"].as_u64()), (Some(1_010), Some(5)), "the trigger's key, as on the decision row");
    assert_eq!((r["fill_slot"].as_u64(), r["fill_txi"].as_u64(), r["fill_position"].as_u64()), (Some(1_011), Some(7), Some(3)), "where OUR buy landed");
    assert_eq!((r["size_lamports"].as_u64(), r["s_net"].as_u64(), r["t_us"].as_u64()), (Some(REVIEW_B8B_SIZE), Some(fill.sol_amount), Some(fill.token_amount)), "the position's real size, the SOL that reached the curve, the tokens");
    assert_eq!((r["vs_fill"].as_u64(), r["vt_fill"].as_u64()), (Some(fill.virtual_sol_reserves), Some(fill.virtual_token_reserves)), "the reserves our buy left");
    assert_eq!(r["base_arm"], "flip");
    assert_eq!(r["arms"].as_array().map(|a| a.len()), Some(27), "the whole arm set");
    assert_eq!((r["vs_end_k"][0].as_u64(), r["buys_all_k"][0].as_u64()), (Some(32_200_000_000), Some(200_000_000)), "k counts from our fill slot: the stranger behind us");
    // the flip on our own fill: sold at the end of the slot after it, on the pool as observed
    let flip = r["arms"].as_array().unwrap().iter().find(|a| a["id"] == "flip" && a["protect"] == false).expect("flip");
    let want = crate::paper::sell_sol(32_300_000_000, 995_700_000_000_000, u128::from(fill.token_amount)) as f64 * (1.0 - 0.0125) / 1e9;
    assert_eq!((flip["sales"][0]["k_decided"].as_u64(), flip["sales"][0]["sol_live"].as_f64()), (Some(1), Some(want)));
    // and the trigger's own paper positions are written beside it, on the study's fill
    let acted: Vec<&serde_json::Value> = rows.iter().filter(|r| r["ev"] == "paper_position" && r["mint"] == mint_a.to_string()).collect();
    assert_eq!(acted.iter().map(|r| (r["size_lamports"].as_u64().unwrap(), r["fill_position"].as_u64().unwrap(), r["arms"].as_array().unwrap().len())).collect::<Vec<_>>(), vec![(1_000_000_000, 0, 27), (3_000_000_000, 0, 27)]);
    assert!(acted.iter().all(|r| r.get("position_id").is_none() && r.get("fill_slot").is_none()), "the two new keys are on the own-fill row only");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Item 3 — with every paper arm switched off a live landing opens nothing on the paper thread.
#[test]
fn review_b9_no_arm_set_on_our_fill_when_the_arms_are_off() {
    let (seed, _reads, seed_dir) = review_b8b_live_runtime("b9-own-off-seed", 3);
    let mut cfg = seed.cfg.clone();
    drop(seed);
    let _ = std::fs::remove_dir_all(&seed_dir);
    let dir = std::env::temp_dir().join(format!("hft-rt-b9-own-off-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    cfg.out_dir = dir.clone();
    cfg.paper = crate::config::PaperCfg { arms: crate::config::PaperArms { study: false, target: false }, late_default: false, age_out: false };
    let nonces = [pk(0xA0), pk(0xA1), pk(0xA2), pk(0xA3)];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    let engine = EngineConfig::load(&root.join("bot/engine/FINAL_MATH_ENGINE_v2.json")).expect("engine v2");
    let hot = crate::landing::shadow_keypair(&[0x5A; 32]);
    let mut rt = Runtime::new(&dir, "t", Arc::new(engine), cfg, hot, MetricsTx::disabled(), Arc::new(AtomicU8::new(0))).expect("runtime");
    rt.global = Some(crate::templates::test_support::test_support_global());
    rt.rent = Some(Rent { lamports_per_byte_year: 3_480, exemption_threshold: 2.0 });
    rt.fee_config = Some(a_fee_config(95, 30));
    rt.landing.nonces = crate::landing::NoncePool::live(nonces.iter().enumerate().map(|(i, k)| (*k, [0x11 + i as u8; 32])).collect(), 7);
    rt.live_sender = Some(Box::new(RefusingSender(Arc::new(std::sync::Mutex::new(std::collections::HashSet::new())))));
    rt.on_blockhash(1_000, [0xBB; 32]);
    let (reads_tx, _reads_rx) = std::sync::mpsc::sync_channel(256);
    rt.chain_reads = Some(reads_tx);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    review_b8b_balance(&mut rt, 1_000_000_000, 1_007);
    let mint = pk(0x41);
    let a = review_b8_live_buy(&mut rt, &list, lead, mint, 1_010, 0x31);
    let fill = review_b8b_fill(&rt, mint);
    rt.on_own_tx(&a.sigs[0], 1_011, 7, None, &[(3, PumpEvent::Trade(fill))], REVIEW_B8B_LANDED_DELTA);
    assert_eq!(rt.book.positions.len(), 1, "the live position is booked as ever");
    assert_eq!((rt.counters.paper_live_fills, rt.counters.paper_live_fills_unframed), (0, 0));
    rt.on_slot_boundary(1_012, 1_000_000_000);
    rt.finish_writes();
    assert!(review_b9_paper_rows(&dir).is_empty(), "no paper row of any kind");
    let _ = std::fs::remove_dir_all(&dir);
}

// ================================================================== review batch 10 (2026-10-04)
//
// `docs/review_2026-10-03/fixes/batch10_age_out.md`: `paper.age_out` — a lane-W trigger `decide`
// skips ONLY for the coin's age (unknown, or older than the row's window) opens the paper
// position an acted trigger would, under its own name.  Paper only: the decision, the intents,
// the book, the meters and every existing row are what they were.  (Which triggers: `decide`'s
// own tests, `decide_age_out_tests.rs`; the row: `paper_age_out_tests.rs`; the queue:
// `paper_thread.rs`; the config key: `config_tests.rs`.)

/// A coin whose creation was never seen: the cache's first sight of it is a trade, so its age is
/// unknown (`create_slot == None`) — a coin older than the run.
fn review_b10_unseen_coin(rt: &mut Runtime, mint: Pubkey, slot: u64) {
    rt.apply_events(slot, 1, &[(0, PumpEvent::Trade(a_trade(mint, pk(5), true, 1_000_000_000, 31_000_000_000, 1_040_000_000_000_000)))]);
    assert_eq!(rt.cache.get(&mint).map(|c| c.create_slot), Some(None), "setup: the creation was not seen");
}

/// One shadow run of five lane-W triggers at slot 2,000 — an old coin (age 1,000), a coin of
/// unknown age, the old coin again with a buy under the trigger floor, a coin in its creation
/// slot (age 0), a coin inside the window (acted) — then some market and the end of the run.
/// Returns the decisions, the files' text (paper, decisions, intents) and the runtime's counters.
fn review_b10_run(tag: &str, paper: crate::config::PaperCfg) -> (Vec<Decision>, String, String, String, RuntimeCounters, (u64, u64)) {
    let (mut rt, dir) = review_b9_shadow_runtime(tag, paper);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    let (old, unseen, young, inside) = (pk(1), pk(2), pk(3), pk(0x21));
    seed_coin(&mut rt, old, 1_000);
    review_b10_unseen_coin(&mut rt, unseen, 1_001);
    seed_coin(&mut rt, inside, 1_990);
    // the young coin: its create is in the trigger's own slot
    let create = crate::wire::events::Create {
        name: "y".into(),
        symbol: "Y".into(),
        mint: young,
        bonding_curve: wire::bonding_curve(&young),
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
    rt.apply_events(2_000, 1, &[(0, PumpEvent::Create(create))]);
    // the reserves the copies must open on: `R1`, what `decide` projects for an acted trigger
    let r1_of = |rt: &Runtime, t: &Trigger| {
        let c = rt.with_fee_tier(rt.cache.get(&t.key.mint).cloned().expect("cached"));
        let r1 = crate::decide::project_r1(t, &c);
        (r1.0 as u64, r1.1 as u64)
    };
    let triggers = [
        a_trigger(old, lead, 2_000, 2_000_000_000),
        a_trigger(unseen, lead, 2_000, 2_000_000_000),
        a_trigger(old, lead, 2_000, 300_000_000),
        a_trigger(young, lead, 2_000, 2_000_000_000),
        a_trigger(inside, lead, 2_000, 2_000_000_000),
    ];
    let r1 = (r1_of(&rt, &triggers[0]), r1_of(&rt, &triggers[1]));
    let decisions: Vec<Decision> = triggers.iter().enumerate().map(|(i, t)| rt.on_trigger(t, &list, 2_000, 0, &format!("sig-b10-{i}"))).collect();
    // the leads' buys reach the books, then four slots of strangers on the two age-out coins
    rt.apply_events(2_000, 5, &[(0, PumpEvent::Trade(a_trade(old, lead, true, 2_000_000_000, 33_000_000_000, 1_000_000_000_000_000)))]);
    for k in 1..=4u64 {
        for (i, mint) in [old, unseen, inside].into_iter().enumerate() {
            rt.apply_events(2_000 + k, 1 + i as u32, &[(0, PumpEvent::Trade(a_trade(mint, pk(7), true, 500_000_000, 33_000_000_000 + k * 500_000_000, 1_000_000_000_000_000 - k * 10_000_000_000_000)))]);
        }
        rt.on_slot_boundary(2_001 + k, k * 1_000_000_000);
    }
    assert_eq!((rt.book.positions.len(), rt.sol_hour.len(), rt.late_pending.len()), (1, 1, 0), "the one acted trigger is the only position and the only charge on the hour");
    rt.finish_writes();
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let out = (decisions, read("paper_positions_t.jsonl"), read("decisions_t.jsonl"), read("intents_t.jsonl"), rt.counters.clone(), (r1.0 .0, r1.1 .0));
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// Items 2–4.  A lane-W trigger skipped only for the coin's age opens the acted trigger's paper
/// position — `R1`, 1 and 3 SOL, the whole arm set — as `paper_age_out` rows with `age_slots`
/// and `skip`; a trigger that also fails a population gate, and a coin in its creation slot,
/// open nothing.  The decisions are what they are without the family, to the byte: with
/// `paper.age_out = false` the decision rows, the intents and every other paper row are
/// identical and no `paper_age_out` row exists.
#[test]
fn review_b10_a_trigger_skipped_only_for_the_coins_age_opens_a_paper_copy() {
    use crate::config::PaperCfg;
    let (decisions, paper, decision_rows, intents, counters, r1) = review_b10_run("b10-on", PaperCfg::default());
    let skip = |r| Decision::Skip(r);
    assert_eq!(decisions[..4], [skip(SkipReason::AgeOutOfRange), skip(SkipReason::AgeUnknown), skip(SkipReason::AgeOutOfRange), skip(SkipReason::AgeOutOfRange)], "the engine's window is what it was");
    assert!(decisions[4].is_act(), "{:?}", decisions[4]);
    assert_eq!((counters.decisions, counters.acted, counters.skipped, counters.intents_built), (5, 1, 4, 2), "the acted trigger's own intents: nothing is built for a copy");
    let intent_mints: Vec<String> = intents.lines().map(|l| serde_json::from_str::<serde_json::Value>(l).expect("an intent line")["mint"].as_str().unwrap_or_default().to_string()).collect();
    assert!(intent_mints.len() >= 2 && intent_mints.iter().all(|m| *m == pk(0x21).to_string()), "every intent line (the BUY, the SELL, the account's close) is on the coin inside the window: {intent_mints:?}");
    assert_eq!((counters.by_reason.get("age_out_of_range"), counters.by_reason.get("age_unknown")), (Some(&3), Some(&1)));
    assert_eq!((counters.paper_age_out_opened, counters.paper_age_out_dropped), (2, 0), "the old coin and the coin of unknown age");
    let rows: Vec<serde_json::Value> = paper.lines().map(|l| serde_json::from_str(l).expect("a paper line")).collect();
    let of = |ev: &str| -> Vec<&serde_json::Value> { rows.iter().filter(|r| r["ev"] == ev).collect() };
    let (copies, acted) = (of("paper_age_out"), of("paper_position"));
    assert_eq!((copies.len(), acted.len(), rows.len()), (4, 2, 6), "two copies at two sizes, the acted trigger at two sizes");
    let on = |mint: Pubkey| -> Vec<&serde_json::Value> { copies.iter().copied().filter(|r| r["mint"] == mint.to_string()).collect() };
    let (old, unseen) = (on(pk(1)), on(pk(2)));
    for (name, rows, age, skip, vs_fill) in [("old", &old, serde_json::json!(1_000), "age_out_of_range", r1.0), ("unseen", &unseen, serde_json::Value::Null, "age_unknown", r1.1)] {
        assert_eq!(rows.iter().map(|r| r["size_lamports"].as_u64().unwrap()).collect::<Vec<_>>(), vec![1_000_000_000, 3_000_000_000], "{name}: the two paper sizes");
        for r in rows.iter() {
            assert!(r.get("age_slots").is_some(), "{name}: the key is written even when the age is unknown");
            assert_eq!((&r["age_slots"], r["skip"].as_str()), (&age, Some(skip)), "{name}");
            assert_eq!((r["lane"].as_str(), r["slot"].as_u64(), r["lead"].as_str(), r["lead_txi"].as_u64()), (Some("W"), Some(2_000), Some(pk(4).to_string().as_str()), Some(5)), "{name}: the trigger's key, as on its decision row");
            assert_eq!((r["fill_position"].as_u64(), r["vs_fill"].as_u64(), r["base_arm"].as_str(), r["class"].as_str(), r["engine_class"].as_str()), (Some(0), Some(vs_fill), Some("flip"), Some("hot"), Some("hot")), "{name}: filled right behind the lead's buy, on R1");
            assert_eq!(r["arms"].as_array().map(|a| a.len()), Some(27), "{name}: the whole arm set");
            assert_eq!(r["last_k"].as_u64(), Some(4), "{name}: the window saw the four slots after the trigger");
        }
    }
    assert!(old[0]["vs_fill"].as_u64() > Some(31_000_000_000), "R1 is past the lead's own buy");
    assert!(acted.iter().all(|r| r.get("age_slots").is_none() && r.get("skip").is_none()), "the two keys are on the copies only");
    // the decision rows say what they said: no row names the copy
    assert!(!decision_rows.contains("paper_age_out") && decision_rows.lines().count() == 5);

    // the family off: nothing of it, and everything else to the byte
    let (decisions_off, paper_off, decision_rows_off, intents_off, counters_off, _) = review_b10_run("b10-off", PaperCfg { age_out: false, ..PaperCfg::default() });
    assert_eq!(decisions_off, decisions, "`decide` returns what it returned");
    assert_eq!((decision_rows_off, intents_off), (decision_rows, intents), "the decision rows and the intents, byte for byte");
    assert_eq!((counters_off.paper_age_out_opened, counters_off.paper_age_out_dropped), (0, 0));
    let json_off = serde_json::to_value(&counters_off).unwrap();
    assert!(json_off.get("paper_age_out_opened").is_none() && json_off.get("paper_age_out_dropped").is_none(), "not written while 0: the counters file is the one it was");
    assert_eq!(serde_json::to_value(&counters).unwrap()["paper_age_out_opened"], 2);
    assert!(!paper_off.contains("paper_age_out"));
    let others: String = paper.lines().filter(|l| !l.starts_with("{\"ev\":\"paper_age_out\"")).map(|l| format!("{l}\n")).collect();
    assert_eq!(others, paper_off, "every other paper row, byte for byte");
    assert_eq!((counters_off.paper_positions, counters.paper_positions), (2, 6));
    let (by_on, by_off) = (&counters.by_reason, &counters_off.by_reason);
    assert_eq!((by_on, counters.acted, counters.intents_built), (by_off, counters_off.acted, counters_off.intents_built));
}

/// Item 2, live.  In a LIVE run the copy opens the same way and nothing is built, signed, sent
/// or fetched for it: no intent, no nonce leased, no chain read — on a coin of unknown age the
/// mint check has never run (its creation was not seen) and no fetch is started for a paper
/// row.  The caps and the meters are untouched.  KILL comes before the age: no copy.
#[test]
fn review_b10_a_live_run_opens_the_copy_and_sends_nothing() {
    let (mut rt, reads, dir) = review_b8b_live_runtime("b10-live", 3);
    let lead = pk(4);
    let list = a_list(lead, "hot");
    review_b8b_balance(&mut rt, 1_000_000_000, 1_007);
    let (old, unseen) = (pk(0x51), pk(0x52));
    seed_coin(&mut rt, old, 500);
    review_b10_unseen_coin(&mut rt, unseen, 1_008);
    assert_eq!(rt.cache.get(&unseen).map(|c| c.mint_checked), Some(false), "setup: an unseen coin's mint was never checked");
    while reads.try_recv().is_ok() {}
    let free = rt.landing.nonces.free_count();
    let before = rt.risk_snapshot(&unseen);
    let d_unseen = rt.on_trigger(&a_trigger(unseen, lead, 1_010, 2_000_000_000), &list, 1_010, 0, "sig-b10-live-1");
    let d_old = rt.on_trigger(&a_trigger(old, lead, 1_010, 2_000_000_000), &list, 1_010, 0, "sig-b10-live-2");
    assert_eq!((d_unseen, d_old), (Decision::Skip(SkipReason::AgeUnknown), Decision::Skip(SkipReason::AgeOutOfRange)));
    assert_eq!((rt.counters.paper_age_out_opened, rt.counters.paper_age_out_dropped), (2, 0));
    assert!(reads.try_recv().is_err(), "no chain read was asked for: a paper row starts no fetch");
    assert_eq!((rt.live.sent.len(), rt.counters.intents_built, rt.counters.copies_recorded, rt.landing.nonces.free_count()), (0, 0, 0, free), "nothing built, nothing sent, no nonce leased");
    assert_eq!(rt.risk_snapshot(&unseen), before, "the caps, the meters and the balance read what they read");
    assert!(rt.book.positions.is_empty() && rt.sol_hour.is_empty());
    // KILL: `decide` says so before it looks at the age — not an age skip, no copy
    rt.kill.store(1, Ordering::Relaxed);
    assert_eq!(rt.on_trigger(&a_trigger(old, lead, 1_011, 2_000_000_000), &list, 1_011, 0, "sig-b10-live-3"), Decision::Skip(SkipReason::Kill));
    assert_eq!(rt.counters.paper_age_out_opened, 2);
    rt.kill.store(0, Ordering::Relaxed);
    // a paper thread that takes nothing more (its queue refuses): dropped and counted, and the
    // decision comes back all the same — the decision thread never waits for the paper thread
    let _ = rt.paper.finish();
    assert_eq!(rt.on_trigger(&a_trigger(old, lead, 1_012, 2_000_000_000), &list, 1_012, 0, "sig-b10-live-4"), Decision::Skip(SkipReason::AgeOutOfRange));
    assert_eq!((rt.counters.paper_age_out_opened, rt.counters.paper_age_out_dropped), (2, 1));
    let rows = review_b9_paper_rows(&dir);
    assert_eq!(rows.iter().filter(|r| r["ev"] == "paper_age_out").count(), 4, "two copies at two sizes");
    assert_eq!(rows.len(), 4, "and no other row: nothing was bought");
    assert!(rows.iter().any(|r| r["skip"] == "age_unknown" && r["age_slots"].is_null()) && rows.iter().any(|r| r["skip"] == "age_out_of_range" && r["age_slots"] == 510));
    let _ = std::fs::remove_dir_all(&dir);
}
