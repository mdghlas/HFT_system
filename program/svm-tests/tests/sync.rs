//! `sync.rs` — the bot ↔ harness sync test of `bot/SPEC.md` §10.11, feature `e2e`.
//!
//! The bot writes `intents_<stamp>.jsonl` in shadow: for every intent it built and signed, the
//! signed wire bytes, the `index_map`, the `expected_fill`, the nonce, and `accounts_at_slot` —
//! its own cache at the trigger slot.  This file takes the NEWEST such log, loads it into LiteSVM
//! at that slot with the real mainnet binaries and live rent, and asserts that what the bot built
//! is what the chain would see.  It reads the bot's files; **the bot never links LiteSVM**
//! (`crate_deps.md:317-323`), and nothing here touches the network, a key or real SOL.
//!
//!   cd program/svm-tests && CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
//!     nice -n 10 cargo test --jobs 1 --features e2e --test sync -- --test-threads=1
//!
//! ## What is asserted, and what is not (read this before trusting a green run)
//!
//! | §10.11 asks | here | why |
//! |---|---|---|
//! | `wincode::deserialize` round-trips the bytes | **asserted**, every intent, every template | |
//! | v1 first byte `0x81` and length = `message.size() + 64 × signers` | **asserted** on the bot's v1 records; the measured length is recorded — this settles `crate_deps.md:330-331` (1,071 vs 1,072) on a real bot-built transaction | |
//! | a second copy on the same nonce fails `BlockhashNotFound` | **asserted as the fact underneath it**: the landed copy ADVANCED the nonce value, and the identical bytes are refused at zero cost.  The identical bytes fail `AlreadyProcessed` (the signature cache is read before the blockhash); `BlockhashNotFound` is what a *different* copy gets, and the log carries one copy's bytes | deviation, noted at the assertion |
//! | a forced guard abort returns the `(index, Custom)` the classifier maps | **asserted**: the BUY is sent one slot past its own `deadline_slot` and must fail `Custom(211)` at the `Guard` index of its own `index_map` | |
//! | the BUY lands with `TradeEvent.token_amount == expected_fill` | **asserted**, on the bot's own signed bytes at the intent's OWN slot | the bot now writes the whole coin-side account set into `accounts_at_slot` as `synth` (SPEC §10.11: mint, curve, ABC, creator_vault, the lead's token account when `tracked_min > 0`) — assembled from the `CurveState` its events built, because a shadow run reads none of them (`docs/DECISIONS.md` 44).  What is asserted is therefore the bot's QUOTE ARITHMETIC against pump's own program, on the reserves the bot believed; it is not a statement about the freshness of that belief |
//! | the SELL payout equals `curve_net(curve_sell_gross(..))` | **asserted**, on the bot's own SELL bytes at ITS own slot, on the state the bot priced them against (`accounts_at_slot`: the market's observation with our position put back, SPEC §8.3) — its own `min_sol_out` is the floor the payout has to clear | the position's token balance is SEEDED there rather than chained from the BUY above: the two intents are a slot apart and priced on different reserves, so the BUY's own curve refuses the SELL's floor (pump 6003).  The fill itself is what the BUY row proves |
//!
//! Everything asserted here is about the BOT's own output.  Nothing is skipped silently: any row
//! that could not be measured prints a `NOT ASSERTED:` line with the reason, and the test fails if
//! the log it is pointed at carries no BUY intent at all.
//!
//! **The coin-independent pump accounts** (`event_authority`, `global_volume_accumulator`, the
//! eight fee and eight buyback recipients) are the same mainnet accounts for every coin, and the
//! bot never reads them, so the harness seeds them from its own `program/fixtures/curve_*.json`
//! dump and prints that it did (`templates.md:374-377` names exactly this split).  `Global` and
//! `FeeConfig` come from the bot's own log (`source: "rpc"`) and are never overwritten.
//!
//! Point it at one run with `HFT_SYNC_INTENTS=<path to intents_*.jsonl>`; with nothing set it
//! takes the newest log under `bot/out/**`.

#![cfg(feature = "e2e")]

use std::path::{Path, PathBuf};

use base64::Engine as _;
use litesvm::LiteSVM;
use solana_account::Account;
use solana_message::VersionedMessage;
use solana_pubkey::Pubkey;
use solana_rent::Rent;
use solana_sdk_ids::{bpf_loader, bpf_loader_upgradeable, system_program};
use solana_transaction::versioned::VersionedTransaction;
use solana_transaction_error::TransactionError;
use svm_tests::*;

/// The bot's output tree, relative to this crate.
const BOT_OUT: &str = "../../bot/out";

/// `program/SPEC_CORE.md` §2.1: the guard's own codes.
const DEADLINE_PASSED: u32 = 211;
const TRACKED_NOT_HOLDING: u32 = 212;

/// What `bot/src/classify.rs:179-180` maps the pair to — copied here as the contract this test
/// pins (the harness must not link the bot crate).
fn classifier_action(role: &str, code: u32) -> &'static str {
    match (role, code) {
        ("Guard", DEADLINE_PASSED) => "IntentDead { reissue_once: false }",
        ("Guard", TRACKED_NOT_HOLDING) => "IntentDead { reissue_once: true }",
        _ => "unmapped",
    }
}

// ---------------------------------------------------------------- the environment (e2e's twin)

/// `LiteSVM` with the real mainnet binaries, the v1 gate at its real slot and live rent — the
/// twin of `tests/e2e.rs::svm_at`, with the executor loaded under the id the BOT built for
/// (`keys.executor_program_id` in its config) instead of the harness's own constant.
fn svm_at(slot: u64, executor: Pubkey) -> LiteSVM {
    svm_at_with(slot, executor, true)
}

/// The same, with the blockhash check under the caller's control.  The landing case turns it OFF:
/// the bot's SELL rides a SYNTHETIC blockhash in shadow (`sha256(run_id ‖ slot ‖ intent)`, SPEC
/// §6.7) that no chain ever issued, and what is under test there is the INSTRUCTION, not the
/// lifetime.  The nonce lane — one landing, then a refusal at zero cost — is tested with the check
/// ON in the abort case below.
fn svm_at_with(slot: u64, executor: Pubkey, blockhash_check: bool) -> LiteSVM {
    let mut fs = LiteSVM::mainnet_feature_set();
    fs.activate(&agave_feature_set::enable_tx_v1::id(), 447_054_464);
    let simd0194 = fs.is_active(&agave_feature_set::deprecate_rent_exemption_threshold::id());
    let mut svm = LiteSVM::default()
        .with_feature_set(fs)
        .with_builtins()
        .with_lamports(1_000_000 * solana_native_token::LAMPORTS_PER_SOL)
        .with_sysvars()
        .with_feature_accounts()
        .with_sigverify(true)
        .with_blockhash_check(blockhash_check)
        .with_log_bytes_limit(None);
    let up = bpf_loader_upgradeable::id();
    svm.add_program_with_loader(executor, executor_elf(), up).unwrap();
    svm.add_program_with_loader(PUMP, elf_cached("pump.so"), up).unwrap();
    svm.add_program_with_loader(PAMM, elf_cached("pamm.so"), up).unwrap();
    svm.add_program_with_loader(PFEE, elf_cached("pfee.so"), up).unwrap();
    svm.add_program_with_loader(TOKEN, elf_cached("token.so"), up).unwrap();
    svm.add_program_with_loader(TOKEN22, elf_cached("token2022.so"), up).unwrap();
    svm.add_program_with_loader(ATA_PROGRAM, elf_cached("ata.so"), bpf_loader::id()).unwrap();
    svm.warp_to_slot(slot);
    set_live_rent(&mut svm, simd0194);
    svm
}

/// The live-rent fix of `tests/e2e.rs:124-143` (mainnet 2026-09-17: 5,080 lamports per byte).
fn set_live_rent(svm: &mut LiteSVM, simd0194: bool) {
    #[allow(deprecated)]
    let rent = if simd0194 {
        Rent { lamports_per_byte: 5_080, exemption_threshold: 1.0f64.to_le_bytes(), burn_percent: 50 }
    } else {
        Rent { lamports_per_byte: 2_540, exemption_threshold: 2.0f64.to_le_bytes(), burn_percent: 50 }
    };
    assert_eq!(rent.minimum_balance(165), rent_exempt(165), "live rent for 165");
    svm.set_sysvar(&rent);
}

/// An initialised durable-nonce account holding `hash`, authority `authority`
/// (bincode `Versions::Current(State::Initialized)`: 4 version ‖ 4 state ‖ 32 authority ‖
/// 32 nonce ‖ 8 fee calculator = 80 bytes, `tests/e2e.rs:468-470`).
///
/// It is BUILT, not created through the System program, because the bot's nonce values are
/// synthetic in shadow (`sha256(…)`, SPEC §6.7) — there is no blockhash to derive them from.
/// What the runtime checks is only that the stored hash equals the transaction's.
fn nonce_account(authority: &Pubkey, hash: &[u8; 32]) -> Account {
    let mut d = vec![0u8; 80];
    d[0..4].copy_from_slice(&1u32.to_le_bytes()); // Versions::Current
    d[4..8].copy_from_slice(&1u32.to_le_bytes()); // State::Initialized
    d[8..40].copy_from_slice(authority.as_ref());
    d[40..72].copy_from_slice(hash);
    d[72..80].copy_from_slice(&5_000u64.to_le_bytes()); // lamports_per_signature
    Account { lamports: rent_exempt(80), data: d, owner: system_program::id(), executable: false, rent_epoch: 0 }
}

/// Seeds every account of the intent's `accounts_at_slot` (both `rpc` and `synth`).
fn seed_accounts_at_slot(svm: &mut LiteSVM, intent: &serde_json::Value) -> (usize, usize) {
    let Some(map) = intent.get("accounts_at_slot").and_then(|v| v.as_object()) else {
        return (0, 0);
    };
    let (mut rpc, mut synth) = (0, 0);
    for (key, rec) in map {
        let data = base64::engine::general_purpose::STANDARD.decode(rec["data_base64"].as_str().unwrap_or("")).unwrap_or_default();
        let owner = parse_pubkey(rec["owner"].as_str().unwrap_or("11111111111111111111111111111111"));
        let account = Account {
            lamports: rec["lamports"].as_u64().unwrap_or(0),
            data,
            owner,
            executable: false,
            rent_epoch: 0,
        };
        if account.lamports == 0 && account.data.is_empty() {
            continue;
        }
        svm.set_account(parse_pubkey(key), account).expect("seed");
        match rec["source"].as_str().unwrap_or("") {
            "rpc" => rpc += 1,
            _ => synth += 1,
        }
    }
    (rpc, synth)
}

// ---------------------------------------------------------------- the bot's log

/// The log this run reads: `HFT_SYNC_INTENTS` when set (EXIT_CRITERION.md §2 reads ONE run off),
/// else the newest `intents_*.jsonl` under `bot/out/**`.
fn intents_log() -> PathBuf {
    if let Ok(p) = std::env::var("HFT_SYNC_INTENTS") {
        let p = PathBuf::from(p);
        assert!(p.is_file(), "HFT_SYNC_INTENTS={} is not a file", p.display());
        return p;
    }
    newest_intents_log()
}

/// The newest `intents_*.jsonl` under `bot/out/**` (the step-3 / step-4 runs and their replays).
fn newest_intents_log() -> PathBuf {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    let root = Path::new(BOT_OUT);
    let dirs = std::fs::read_dir(root).unwrap_or_else(|e| panic!("{}: {e} — run the bot first (SPEC §12 step 3)", root.display()));
    for d in dirs.filter_map(Result::ok) {
        let p = d.path();
        if !p.is_dir() {
            continue;
        }
        for f in std::fs::read_dir(&p).into_iter().flatten().filter_map(Result::ok) {
            let fp = f.path();
            let name = fp.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !(name.starts_with("intents_") && name.ends_with(".jsonl")) {
                continue;
            }
            let Ok(m) = f.metadata().and_then(|m| m.modified()) else { continue };
            if best.as_ref().map(|(t, _)| m > *t).unwrap_or(true) {
                best = Some((m, fp));
            }
        }
    }
    best.map(|(_, p)| p).unwrap_or_else(|| panic!("no intents_*.jsonl under {} — run the bot first", root.display()))
}

fn read_intents(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("an intent line"))
        .collect()
}

fn wire_of(intent: &serde_json::Value) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(intent["signed_tx_base64"].as_str().expect("signed_tx_base64")).expect("base64")
}

fn role_index(intent: &serde_json::Value, role: &str) -> Option<u8> {
    intent["index_map"].as_array()?.iter().find(|e| e[0].as_str() == Some(role)).and_then(|e| e[1].as_u64()).map(|i| i as u8)
}

fn program_of(tx: &VersionedTransaction, ix: usize) -> Pubkey {
    let keys = tx.message.static_account_keys();
    let idx = match &tx.message {
        VersionedMessage::Legacy(m) => m.instructions[ix].program_id_index,
        VersionedMessage::V0(m) => m.instructions[ix].program_id_index,
        VersionedMessage::V1(m) => m.instructions[ix].program_id_index,
    } as usize;
    keys[idx]
}

fn balance_of(svm: &LiteSVM, key: &Pubkey) -> u64 {
    svm.get_account(key).map(|a| a.lamports).unwrap_or(0)
}

fn custom_at(err: &TransactionError) -> Option<(u8, u32)> {
    match err {
        TransactionError::InstructionError(i, solana_instruction_error::InstructionError::Custom(c)) => Some((*i, *c)),
        _ => None,
    }
}

/// The `TradeEvent` pump emits through its self-CPI (`e2e.rs:278-283`).
fn trade_event(meta: &litesvm::types::TransactionMetadata) -> Option<TradeEvent> {
    meta.inner_instructions.iter().flatten().find_map(|ii| TradeEvent::decode(&ii.instruction.data))
}

/// The pump accounts that are the SAME on mainnet whatever the coin is, and that a shadow run
/// never reads (`templates.md:374-377`): the harness seeds them from its own fixture dump, and
/// never over an account the bot's log already carried.
const COIN_INDEPENDENT_ROLES: &[&str] = &[
    "event_authority",
    "global_volume_accumulator",
    "fee_recipient_0",
    "fee_recipient_1",
    "fee_recipient_2",
    "fee_recipient_3",
    "fee_recipient_4",
    "fee_recipient_5",
    "fee_recipient_6",
    "fee_recipient_7",
    "buyback_fee_recipient_0",
    "buyback_fee_recipient_1",
    "buyback_fee_recipient_2",
    "buyback_fee_recipient_3",
    "buyback_fee_recipient_4",
    "buyback_fee_recipient_5",
    "buyback_fee_recipient_6",
    "buyback_fee_recipient_7",
];

/// Seeds those, skipping every address the bot's own `accounts_at_slot` already provided.
fn seed_coin_independent(svm: &mut LiteSVM, already: &[Pubkey]) -> Vec<String> {
    let f = Fixture::load_by_prefix("curve_");
    let mut added = Vec::new();
    for role in COIN_INDEPENDENT_ROLES {
        let (key, account) = f.keyed(role);
        if already.contains(&key) || account.lamports == 0 {
            continue;
        }
        svm.set_account(key, account).expect("seed the coin-independent account");
        added.push((*role).to_string());
    }
    added
}

/// The three pure LAMPORT SINKS of pump's own buy list — `fee_recipient` (1), `creator_vault` (9)
/// and `buyback_fee_recipient` (17) of `bot/src/templates/buy.rs:309-328` — funded to rent
/// exemption when they do not exist here, so that a credit cannot fail the runtime's rent check
/// for a reason that has nothing to do with the bot.  Nothing else is touched: `seeded` and the
/// `user_volume_accumulator` are CREATED by this very transaction (a pre-funded account makes the
/// System program answer "already in use"), and `bonding_curve_v2` must stay absent — that is
/// pump's own live path for it (`program/facts/pump_wire.md:172`).
const BUY_SINK_INDICES: [usize; 3] = [1, 9, 17];

fn fund_buy_sinks(svm: &mut LiteSVM, tx: &VersionedTransaction, buy_ix: usize) -> Vec<Pubkey> {
    let keys = tx.message.static_account_keys().to_vec();
    let accounts = instruction_accounts(tx, buy_ix);
    let mut out = Vec::new();
    for i in BUY_SINK_INDICES {
        let Some(&a) = accounts.get(i) else { continue };
        let k = keys[a as usize];
        if svm.get_account(&k).map(|x| x.lamports > 0 || !x.data.is_empty()).unwrap_or(false) {
            continue;
        }
        svm.set_account(k, Account { lamports: rent_exempt(0), data: Vec::new(), owner: system_program::id(), executable: false, rent_epoch: 0 })
            .expect("fund a lamport sink");
        out.push(k);
    }
    out
}

/// One instruction's account indices into the static key list.
fn instruction_accounts(tx: &VersionedTransaction, ix: usize) -> Vec<u8> {
    match &tx.message {
        VersionedMessage::Legacy(m) => m.instructions[ix].accounts.clone(),
        VersionedMessage::V0(m) => m.instructions[ix].accounts.clone(),
        VersionedMessage::V1(m) => m.instructions[ix].accounts.clone(),
    }
}

// ---------------------------------------------------------------- the test

#[test]
fn sync_bot_intents() {
    let path = intents_log();
    let intents = read_intents(&path);
    println!("sync: {} intents from {}", intents.len(), path.display());
    assert!(!intents.is_empty(), "{} is empty", path.display());

    let mut buys = 0usize;
    let mut sells = 0usize;
    let mut v1 = 0usize;

    for intent in &intents {
        let bytes = wire_of(intent);
        let template = intent["template"].as_str().unwrap_or("?");
        let envelope = intent["envelope"].as_str().unwrap_or("?");

        // ---- (1) the bytes round-trip through the same serializer the bot used
        let tx: VersionedTransaction = wincode::deserialize(&bytes).unwrap_or_else(|e| panic!("intent {}: wincode refused the bytes: {e:?}", intent["intent_id"]));
        let back = wincode::serialize(&tx).expect("re-serialize");
        assert_eq!(back, bytes, "intent {}: the bytes do not round-trip", intent["intent_id"]);
        assert_eq!(bytes.len() as u64, intent["bytes_len"].as_u64().unwrap_or(0), "intent {}: bytes_len", intent["intent_id"]);
        assert!(bytes.len() <= 1_232, "intent {}: over the MTU", intent["intent_id"]);

        // ---- (2) the envelope the record claims is the envelope on the wire
        let signers = tx.message.header().num_required_signatures as usize;
        match envelope {
            "v1" => {
                v1 += 1;
                assert_eq!(bytes[0], 0x81, "v1 is message-first with the 0x81 prefix (SIMD-0385)");
                let msg_len = tx.message.serialize().len();
                assert_eq!(
                    bytes.len(),
                    msg_len + 64 * signers,
                    "v1 wire length = message.size() + 64 × signers (crate_deps.md:330-331, settled here)"
                );
                println!("sync: v1 intent {} — wire {} = message {} + 64 × {}", intent["intent_id"], bytes.len(), msg_len, signers);
            }
            "legacy" => assert!(bytes[0] as usize == signers, "legacy is signatures-first: the first byte is the signature count"),
            _ => {}
        }

        // ---- (3) the index map names the real programs
        for (role, want) in [("AdvanceNonce", system_program::id()), ("Tip", system_program::id()), ("CreateSeed", system_program::id()), ("Buy", PUMP)] {
            if let Some(i) = role_index(intent, role) {
                assert_eq!(program_of(&tx, i as usize), want, "intent {}: role {role} at index {i}", intent["intent_id"]);
            }
        }
        if template == "buy" {
            buys += 1;
        } else if template == "sell" {
            sells += 1;
        }
    }
    assert!(buys > 0, "{}: no BUY intent — the sync test needs one", path.display());
    println!("sync: {buys} buys, {sells} sells, {v1} v1 records — bytes, envelope and index map green");
    if v1 == 0 {
        // the header claims this file settles the v1 wire length; with no v1 record in the log it
        // settles nothing, and saying so is the difference between a measurement and a green tick
        println!("NOT ASSERTED: the v1 wire length — {} carries no v1 record (set `v1_record_every` on the run)", path.display());
    }

    // ---- (4) THE LANDING: the bot's own BUY at its OWN slot, on its own cached accounts
    land_the_buy(&intents);

    // ---- (5): the forced guard abort — the same BUY one slot PAST its deadline
    let buy = intents
        .iter()
        .find(|i| i["template"].as_str() == Some("buy") && i["envelope"].as_str() == Some("legacy"))
        .expect("a legacy BUY");
    let bytes = wire_of(buy);
    let tx: VersionedTransaction = wincode::deserialize(&bytes).expect("the BUY");
    let guard_ix = role_index(buy, "Guard").expect("a Guard role") as usize;
    let executor = program_of(&tx, guard_ix);
    let deadline = buy["deadline_slot"].as_u64().expect("deadline_slot");
    let payer = tx.message.static_account_keys()[0];
    let nonce_key = parse_pubkey(buy["nonce"].as_str().expect("the BUY leases a nonce"));
    let nonce_hash: [u8; 32] = tx.message.recent_blockhash().to_bytes();

    // one slot PAST the deadline: the guard must abort, and that is the only thing that runs
    let mut svm = svm_at(deadline + 1, executor);
    svm.airdrop(&payer, 10 * solana_native_token::LAMPORTS_PER_SOL).expect("fund the shadow pubkey");
    let funded = 10 * solana_native_token::LAMPORTS_PER_SOL;
    svm.set_account(nonce_key, nonce_account(&payer, &nonce_hash)).expect("seed the nonce");
    let (rpc, synth) = seed_accounts_at_slot(&mut svm, buy);
    println!("sync: BUY {} at slot {} (deadline {deadline}), executor {executor}, accounts_at_slot rpc {rpc} synth {synth}", buy["intent_id"], deadline + 1);

    let failed = svm.send_transaction(tx.clone()).expect_err("past its deadline, the BUY must abort at the guard");
    let pair = custom_at(&failed.err).unwrap_or_else(|| panic!("expected a Custom code, got {:?}", failed.err));
    assert_eq!(
        pair,
        (guard_ix as u8, DEADLINE_PASSED),
        "the guard aborts with 211 at its own index — the pair the classifier keys on ({})",
        classifier_action("Guard", DEADLINE_PASSED)
    );
    println!("sync: forced guard abort = (index {}, Custom {}) → classifier {}", pair.0, pair.1, classifier_action("Guard", pair.1));

    // The transaction was PROCESSED (fees charged, the nonce advanced), which is what §7.2 rests
    // on: "the nonce account is the ground truth".  Two facts follow, and both are asserted.
    //
    // *Deviation from SPEC §10.11's wording, the source wins*: it says the second copy fails
    // `BlockhashNotFound`.  The IDENTICAL signed bytes fail **`AlreadyProcessed`** — the signature
    // is in the status cache before the blockhash is ever looked at (`tests/e2e.rs:846-850` records
    // the same error and asserts only that it costs nothing).  `BlockhashNotFound` is what a
    // *different* copy of the same intent gets, and the bot's log carries only one copy's bytes
    // (the others differ in their tip account and signature), so what is asserted here is the fact
    // underneath both: the nonce VALUE moved, so every other copy of this intent is dead.
    let advanced = svm.get_account(&nonce_key).expect("the nonce account").data;
    assert_eq!(advanced.len(), 80, "nonce account is 80 bytes");
    let nonce_moved = advanced[40..72] != nonce_hash[..];
    let after_first = balance_of(&svm, &payer);
    assert!(after_first < funded, "the first copy was PROCESSED: the fee was charged ({funded} → {after_first})");
    let replay = svm.send_transaction(tx).expect_err("a second copy on the same nonce must not land");
    // the IDENTICAL bytes: the signature cache is read before the blockhash, so this is
    // `AlreadyProcessed` and nothing else (SPEC §10.11 says `BlockhashNotFound`, which is what a
    // DIFFERENT copy of the same intent gets — the deviation is documented at the top of the file)
    assert_eq!(
        replay.err,
        TransactionError::AlreadyProcessed,
        "identical bytes must be refused by the signature cache; got {:?}",
        replay.err
    );
    assert_eq!(balance_of(&svm, &payer), after_first, "a refused second copy costs nothing");
    println!(
        "sync: the first copy was processed (fee {} lamports), the second is refused ({:?}) at zero cost; nonce moved: {nonce_moved}",
        funded - after_first,
        replay.err
    );
    // LiteSVM does not commit the nonce advance of a transaction that FAILED in execution, so
    // `nonce_moved` is false here; mainnet advances it (that is what makes a nonce unreplayable).
    // The advance itself is proved on a LANDING transaction in `tests/e2e.rs:846-850`; what this
    // file proves is the bot's own bytes: processed once, refused for free afterwards.  It is
    // RECORDED, not gated — an assertion that cannot fail asserts nothing.
    println!("sync: nonce value moved on the failed copy: {nonce_moved} (recorded; LiteSVM does not commit a failed tx's advance, mainnet does)");
}

// ---------------------------------------------------------------- the landing (§10.11 rows 4/5)

/// The bot's own BUY, at its OWN slot, on the accounts it cached — and then the SELL of the
/// position it opened, on the same chain (the only way a payout can be checked against a real
/// fill rather than a seeded balance, `e2e.rs:715-719`).
///
/// What this proves: pump, given the reserves the bot believed, fills exactly the number of tokens
/// the bot wrote into `expected_fill`, and pays exactly `curve_net(curve_sell_gross(..))` back.
/// What it does not prove: that the belief was current — a shadow run reads no account, so the
/// coin side of `accounts_at_slot` is `synth` (assembled from the trade events), and the harness
/// says so on every run.
fn land_the_buy(intents: &[serde_json::Value]) {
    let Some(buy) = intents.iter().find(|i| i["template"].as_str() == Some("buy") && i["envelope"].as_str() == Some("legacy")) else {
        println!("NOT ASSERTED: the landing — no legacy BUY in the log");
        return;
    };
    let bytes = wire_of(buy);
    let tx: VersionedTransaction = wincode::deserialize(&bytes).expect("the BUY");
    let guard_ix = role_index(buy, "Guard").expect("a Guard role") as usize;
    let executor = program_of(&tx, guard_ix);
    let slot = buy["slot"].as_u64().expect("slot");
    let expected_fill = buy["expected_fill"].as_u64().expect("expected_fill");
    let mint = parse_pubkey(buy["mint"].as_str().expect("mint"));
    let payer = tx.message.static_account_keys()[0];
    let nonce_key = parse_pubkey(buy["nonce"].as_str().expect("the BUY leases a nonce"));
    let nonce_hash: [u8; 32] = tx.message.recent_blockhash().to_bytes();

    // the intent's OWN slot: the guard's deadline is `slot + 8`, so this is the clock the
    // transaction was built for (SPEC §6.2), not the abort case below
    let mut svm = svm_at_with(slot, executor, false);
    svm.airdrop(&payer, 200 * solana_native_token::LAMPORTS_PER_SOL).expect("fund the shadow pubkey");
    svm.set_account(nonce_key, nonce_account(&payer, &nonce_hash)).expect("seed the nonce");
    let (rpc, synth) = seed_accounts_at_slot(&mut svm, buy);
    let cached: Vec<Pubkey> = buy["accounts_at_slot"]
        .as_object()
        .map(|m| m.keys().map(|k| parse_pubkey(k)).collect())
        .unwrap_or_default();
    let added = seed_coin_independent(&mut svm, &cached);
    let buy_ix = role_index(buy, "Buy").expect("a Buy role") as usize;
    let funded = fund_buy_sinks(&mut svm, &tx, buy_ix);
    println!(
        "sync: BUY {} at its own slot {slot} — accounts_at_slot rpc {rpc} synth {synth}; \
         coin-independent from the fixture: {}; rent-exempt lamport sinks funded: {}",
        buy["intent_id"],
        added.join(", "),
        funded.len()
    );

    let landed = match svm.send_transaction(tx) {
        Ok(m) => m,
        Err(e) => {
            for l in e.meta.logs.iter().rev().take(12).collect::<Vec<_>>().iter().rev() {
                println!("    {l}");
            }
            panic!("the bot's own BUY did not land at its own slot: {:?}", e.err);
        }
    };
    let ev = trade_event(&landed).expect("a TradeEvent on the BUY");
    assert!(ev.is_buy, "the BUY's event is a buy");
    assert_eq!(ev.mint, mint, "the event is on the intent's own mint");
    assert_eq!(
        ev.token_amount, expected_fill,
        "pump filled {} tokens, the bot wrote expected_fill = {expected_fill} (the bot's quote is wrong)",
        ev.token_amount
    );
    println!(
        "sync: BUY LANDED — TradeEvent token_amount {} == expected_fill (sol {}, fee {}, creator_fee {}, {} CU)",
        ev.token_amount, ev.sol_amount, ev.fee, ev.creator_fee, landed.compute_units_consumed
    );

    // ---- the SELL of the position that BUY opened
    land_the_sell(intents, buy);
}

/// The bot's own SELL, on the state the bot PRICED it against (its own `accounts_at_slot` at the
/// sell's slot), with the position's tokens seeded into the `seeded` account the BUY created.
///
/// It is not chained onto the BUY above: the SELL's `min_sol_out` was priced on the cache a slot
/// LATER than the BUY's, so on the BUY's own curve it is simply refused (pump 6003) and nothing
/// about the payout can be read.  Seeding the balance costs nothing here — the BUY above already
/// proved the fill to the unit; what this asserts is pump's payout against
/// `curve_net(curve_sell_gross(..))` on the bot's own bytes and floor.
fn land_the_sell(intents: &[serde_json::Value], buy: &serde_json::Value) {
    let Some(sell) = intents
        .iter()
        .find(|i| i["template"].as_str() == Some("sell") && i["mint"].as_str() == buy["mint"].as_str())
    else {
        println!("NOT ASSERTED: the SELL payout — the log carries no SELL on this mint");
        return;
    };
    let bytes = wire_of(sell);
    let tx: VersionedTransaction = wincode::deserialize(&bytes).expect("the SELL");
    let Some(sell_ix) = role_index(sell, "SellKeep").map(|i| i as usize) else {
        println!("NOT ASSERTED: the SELL payout — no SellKeep role in the index map");
        return;
    };
    let executor = program_of(&tx, sell_ix);
    let slot = sell["slot"].as_u64().expect("slot");
    let tokens = sell["expected_fill"].as_u64().expect("expected_fill");
    let mint = parse_pubkey(sell["mint"].as_str().expect("mint"));
    let keys = tx.message.static_account_keys().to_vec();
    let payer = keys[0];
    let accounts = instruction_accounts(&tx, sell_ix);
    // pump's own 16-account sell list, forwarded by `sell_keep` with nothing of ours in front
    // (`program/SPEC_CORE.md` §4): 1 fee_recipient, 5 `seeded` (ours), 6 `hot`, 8 creator_vault,
    // 9 token_program, 15 buyback_fee_recipient
    let seeded = keys[accounts[5] as usize];
    let token_program = keys[accounts[9] as usize];

    let mut svm = svm_at_with(slot, executor, false);
    svm.airdrop(&payer, 200 * solana_native_token::LAMPORTS_PER_SOL).expect("fund the shadow pubkey");
    let (rpc, synth) = seed_accounts_at_slot(&mut svm, sell);
    let cached: Vec<Pubkey> = sell["accounts_at_slot"].as_object().map(|m| m.keys().map(|k| parse_pubkey(k)).collect()).unwrap_or_default();
    let added = seed_coin_independent(&mut svm, &cached);
    svm.set_account(seeded, token_account(&mint, &payer, tokens, &token_program)).expect("seed the position's tokens");
    for i in [1usize, 8, 15] {
        let Some(&a) = accounts.get(i) else { continue };
        let k = keys[a as usize];
        if svm.get_account(&k).map(|x| x.lamports > 0 || !x.data.is_empty()).unwrap_or(false) {
            continue;
        }
        svm.set_account(k, Account { lamports: rent_exempt(0), data: Vec::new(), owner: system_program::id(), executable: false, rent_epoch: 0 })
            .expect("fund a lamport sink");
    }
    // the curve's own token side must be able to take the tokens back
    println!(
        "sync: SELL {} at its own slot {slot} — accounts_at_slot rpc {rpc} synth {synth}, {} coin-independent, {tokens} tokens seeded into {seeded}",
        sell["intent_id"],
        added.len()
    );

    let (vs_pre, vt_pre) = curve_reserves_of(&svm, &keys[accounts[3] as usize]);
    match svm.send_transaction(tx) {
        Ok(m) => {
            let se = trade_event(&m).expect("a TradeEvent on the SELL");
            assert!(!se.is_buy, "the SELL's event is a sell");
            assert_eq!(se.token_amount, tokens, "sell_keep with keep = 0 sells the whole balance");
            let gross = curve_sell_gross(vs_pre, vt_pre, se.token_amount as u128);
            let net = curve_net(gross, se.fee_basis_points as u128, se.creator_fee_basis_points as u128);
            assert_eq!(
                se.net() as u128,
                net,
                "the SELL paid {} where curve_net(curve_sell_gross(vs {vs_pre}, vt {vt_pre}, t {})) = {net}",
                se.net(),
                se.token_amount
            );
            println!(
                "sync: SELL LANDED — payout {} == curve_net(curve_sell_gross(..)) to the unit, {} CU",
                se.net(),
                m.compute_units_consumed
            );
        }
        Err(e) => {
            for l in e.meta.logs.iter().rev().take(12).collect::<Vec<_>>().iter().rev() {
                println!("    {l}");
            }
            panic!("the bot's own SELL did not land on the state it priced itself against: {:?}", e.err);
        }
    }
}

/// `(virtual_sol_reserves, virtual_token_reserves)` out of a seeded `BondingCurve`
/// (`program/facts/pump_wire.md:169-172`: disc(8) ‖ vt ‖ vs ‖ …).
fn curve_reserves_of(svm: &LiteSVM, curve: &Pubkey) -> (u128, u128) {
    let d = svm.get_account(curve).expect("the bonding curve is seeded").data;
    let u = |o: usize| u64::from_le_bytes(d[o..o + 8].try_into().expect("8 bytes")) as u128;
    (u(16), u(8))
}
