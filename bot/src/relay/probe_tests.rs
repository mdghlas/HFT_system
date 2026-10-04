//! Tests of the stale-nonce lane probe (`probe.rs`, `probe/run.rs`).  All offline: the chain is
//! an injected reader, the relays are a loopback HTTP server on 127.0.0.1, the keys are test keys
//! made here, and no test reads the environment or a `.env` file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use solana_keypair::Keypair;
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

use super::*;
use crate::coin_addrs::HotAddrs;
use crate::config::ApiKey;
use crate::relay::WarmCfg;
use crate::templates::test_support::{curve_ctx_dvl2, test_support_global};
use crate::wire::layout::BondingCurve;

// ------------------------------------------------------------------ fixtures

fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn pk(b: u8) -> Pubkey {
    Pubkey::new_from_array([b; 32])
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hft-probe-{tag}-{}-{}", std::process::id(), crate::streams::unix_ns_now()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A test hot key (never a real one).
fn hot() -> Keypair {
    Keypair::new_from_array([0xB7; 32])
}

const STAMP: &str = "20261004T120000Z";
const SLOT: u64 = 452_000_000;
const NODE1_UUID: &str = "123e4567-e89b-12d3-a456-426614174000";

/// The relays' own credentials, from a table — never from the environment.
fn named(name: &str) -> Option<ApiKey> {
    match name {
        "NODE1_API_KEY" => Some(ApiKey::test_key(NODE1_UUID)),
        "NOZOMI_API_KEY" => Some(ApiKey::test_key("nozomi-test-key")),
        "BLOXROUTE_AUTH_HEADER" => Some(ApiKey::test_key("blxr-test-auth")),
        _ => None,
    }
}

/// The shipped live config with what the box fills in (three nonce accounts) and a scratch
/// out_dir, its own engine, and the burst plan resolved as a live run resolves it.
struct World {
    cfg: Config,
    engine: EngineConfig,
    plan: BurstPlan,
    hot: Keypair,
    nonce: Pubkey,
    dir: PathBuf,
}

fn world(tag: &str) -> World {
    let dir = temp_dir(tag);
    let mut cfg = Config::parse(&std::fs::read_to_string(crate_dir().join("config.live_tiers.json")).unwrap()).unwrap();
    // three accounts: the shipped live config allows three positions, and a live config carries a
    // nonce account for each (review batch 8b, `Config::live_rules`) — with two the probe is refused
    cfg.keys.nonce_pool = vec![pk(0x51).to_string(), pk(0x52).to_string(), pk(0x54).to_string()];
    cfg.paths.out_dir = dir.join("out_live");
    let engine = EngineConfig::load(&crate_dir().join("engine/FINAL_MATH_ENGINE_L1.json")).unwrap();
    let plan = BurstPlan::resolve(engine.landing.burst.as_ref().expect("L1 carries the burst table"), engine.landing.priority_fee.0, &cfg.relays, true).unwrap();
    World { cfg, engine, plan, hot: hot(), nonce: pk(0x51), dir }
}

/// What the copies of a round share, on the harness's Token-2022 coin.
struct Coin {
    global: Global,
    curve: CurveCtx,
    addrs: CoinAddrs,
}

fn coin() -> Coin {
    let curve = curve_ctx_dvl2();
    Coin { global: test_support_global(), addrs: CoinAddrs::derive(&curve.mint, Some(curve.mint_owner), &curve.creator), curve }
}

fn build_ctx<'a>(w: &'a World, c: &'a Coin, slot: u64) -> BuildCtx<'a> {
    BuildCtx {
        hot: &w.hot,
        executor: w.cfg.executor_program_id().unwrap(),
        nonce_account: w.nonce,
        slot,
        global: &c.global,
        curve: &c.curve,
        addrs: &c.addrs,
        uva: HotAddrs::derive(&w.hot.pubkey()).user_volume_accumulator,
        rent_lamports: 2_074_080,
        cu_limit: w.engine.landing.cu_limit_buy.unwrap(),
        rung: w.engine.landing.priority_fee.0,
        loaded_limit: w.engine.landing.loaded_data_limit_buy.and_then(|l| l.for_program(&c.curve.mint_owner)),
    }
}

fn decode(wire: &[u8]) -> VersionedTransaction {
    wincode::deserialize_exact(wire).expect("the wire bytes are one transaction")
}

/// The guard deadline a copy carries (the instruction of the executor program).
fn guard_deadline(tx: &VersionedTransaction, executor: &Pubkey) -> u64 {
    let keys = tx.message.static_account_keys();
    let ix = tx.message.instructions().iter().find(|ix| keys[ix.program_id_index as usize] == *executor).expect("a guard instruction");
    u64::from_le_bytes(ix.data[1..9].try_into().unwrap())
}

// ------------------------------------------------------------------ the probe value

/// The probe value is never the value the account holds, never the durable nonce of that value
/// or of a blockhash it was fed, never the blockhash itself — and every copy has its own.
#[test]
fn a_probe_value_is_never_current_and_differs_per_copy() {
    let account = pk(1);
    let current = [9u8; 32];
    let v0 = probe_value(&account, &current, STAMP, 0);
    assert_eq!(v0, probe_value(&account, &current, STAMP, 0), "the same inputs give the same value");
    assert_ne!(v0, current, "never the value the account holds");
    // a durable nonce is sha256("DURABLE_NONCE" ‖ blockhash): another domain
    let durable = |blockhash: &[u8; 32]| -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(b"DURABLE_NONCE");
        h.update(blockhash);
        h.finalize().into()
    };
    assert_ne!(v0, durable(&current));
    // 2,000 copies of one round: all distinct, none the current value, none its durable nonce —
    // and none a plain sha256 of the inputs without the domain prefix
    let mut seen = std::collections::BTreeSet::new();
    for k in 0..2_000u32 {
        let v = probe_value(&account, &current, STAMP, k);
        assert!(seen.insert(v), "copy {k} repeats a value");
        assert!(v != current && v != durable(&current) && v != durable(&v0));
        let mut plain = Sha256::new();
        plain.update(account.as_ref());
        plain.update(current);
        plain.update(STAMP.as_bytes());
        plain.update(k.to_le_bytes());
        let plain: [u8; 32] = plain.finalize().into();
        assert_ne!(v, plain, "the domain prefix is in the hash");
    }
    // another round, another account or another current value: other values
    assert_ne!(v0, probe_value(&account, &current, "20261004T120001Z", 0));
    assert_ne!(v0, probe_value(&pk(2), &current, STAMP, 0));
    assert_ne!(v0, probe_value(&account, &[8u8; 32], STAMP, 0));
    // the values pass check 4 against what the account holds and an unrelated blockhash …
    let values: Vec<[u8; 32]> = (0..140).map(|k| probe_value(&account, &current, STAMP, k)).collect();
    let held = [("processed", current), ("confirmed", current), ("finalized", current)];
    assert_eq!(check_probe_values(&values, &held, &[7u8; 32]), Ok(()));
    // … and a value that IS held, at any commitment, or that is the latest blockhash, is refused
    assert_eq!(check_probe_values(&[current], &held, &[7u8; 32]), Err(ProbeRefusal::ProbeValueIsCurrent { which: "processed" }));
    let held_late = [("processed", current), ("confirmed", current), ("finalized", [8u8; 32])];
    assert_eq!(check_probe_values(&[values[3], [8u8; 32]], &held_late, &[7u8; 32]), Err(ProbeRefusal::ProbeValueIsCurrent { which: "finalized" }));
    assert_eq!(check_probe_values(&values, &held, &values[139]), Err(ProbeRefusal::ProbeValueIsCurrent { which: "the latest blockhash" }));
}

// ------------------------------------------------------------------ check 3 as a pure rule

/// An 80-byte nonce account: version 1, state 1 (initialised), the authority, the stored value.
fn nonce_bytes(authority: &Pubkey, value: &[u8; 32]) -> Vec<u8> {
    let mut d = vec![0u8; 80];
    d[0..4].copy_from_slice(&1u32.to_le_bytes());
    d[4..8].copy_from_slice(&1u32.to_le_bytes());
    d[8..40].copy_from_slice(authority.as_ref());
    d[40..72].copy_from_slice(value);
    d[72..80].copy_from_slice(&5_000u64.to_le_bytes());
    d
}

fn nonce_read(commitment: &'static str, authority: &Pubkey, value: &[u8; 32]) -> NonceRead {
    NonceRead { commitment, account: Some(AccountRead { owner: wire::SYSTEM, data: nonce_bytes(authority, value) }) }
}

#[test]
fn the_nonce_account_is_judged_at_every_commitment() {
    let (account, hot) = (pk(1), pk(2));
    let cur = [9u8; 32];
    let good = || vec![nonce_read("processed", &hot, &cur), nonce_read("confirmed", &hot, &cur), nonce_read("finalized", &hot, &cur)];
    assert_eq!(check_nonce(&account, &[pk(7), account], &hot, &good()), Ok(cur));
    // not one of the pool's accounts
    assert_eq!(check_nonce(&account, &[pk(7)], &hot, &good()), Err(ProbeRefusal::NotInPool { account }));
    // absent at one commitment (created seconds ago, or closed)
    let mut r = good();
    r[2].account = None;
    assert_eq!(check_nonce(&account, &[account], &hot, &r), Err(ProbeRefusal::NonceAccountMissing { commitment: "finalized" }));
    // nonce-shaped bytes under another program are not a nonce account
    let mut r = good();
    r[0].account.as_mut().unwrap().owner = wire::TOKEN;
    assert!(matches!(check_nonce(&account, &[account], &hot, &r), Err(ProbeRefusal::NotANonceAccount { commitment: "processed", .. })));
    // uninitialised (state 0), and too short
    let mut r = good();
    r[1].account.as_mut().unwrap().data[4] = 0;
    assert!(matches!(check_nonce(&account, &[account], &hot, &r), Err(ProbeRefusal::NotANonceAccount { commitment: "confirmed", .. })));
    let mut r = good();
    r[0].account.as_mut().unwrap().data.truncate(40);
    assert!(matches!(check_nonce(&account, &[account], &hot, &r), Err(ProbeRefusal::NotANonceAccount { .. })));
    // another authority: the hot key could never advance it, and a live copy on it never lands
    let r = vec![nonce_read("processed", &pk(3), &cur)];
    assert_eq!(check_nonce(&account, &[account], &hot, &r), Err(ProbeRefusal::WrongAuthority { commitment: "processed", have: pk(3), want: hot }));
    // advanced seconds ago: finalized still shows the old value
    let r = vec![nonce_read("processed", &hot, &cur), nonce_read("confirmed", &hot, &cur), nonce_read("finalized", &hot, &[8u8; 32])];
    assert_eq!(check_nonce(&account, &[account], &hot, &r), Err(ProbeRefusal::NonceInMotion));
    // every refusal says what to do in plain words
    for refusal in [ProbeRefusal::NonceInMotion, ProbeRefusal::NotInPool { account }, ProbeRefusal::BotRunning { how: "x".into() }, ProbeRefusal::ProbeValueIsCurrent { which: "processed" }] {
        assert!(refusal.to_string().len() > 30, "{refusal}");
    }
}

// ------------------------------------------------------------------ the plan and check 5 on the shipped config

/// Every lane of `bot/config.live_tiers.json` on `bot/engine/FINAL_MATH_ENGINE_L1.json`: the 35
/// lanes, every one of the 35 burst paths among their targets, and every probe copy — for every
/// path, in both envelopes — passes check 5 with that path's tip account, tip and priority.
#[test]
fn every_probe_copy_of_every_burst_path_of_l1_passes_the_copy_checks() {
    let w = world("plan");
    let lanes = lanes_for_probe(&w.cfg, &w.engine, Some(&w.plan), &ApiKey::test_key("helius-test-key"), &named).unwrap();
    assert_eq!(lanes.len(), 35, "the live config's lanes: {:?}", lanes.iter().map(|l| l.relay.as_str()).collect::<Vec<_>>());
    let jobs = plan_jobs(&w.cfg, &w.engine, Some(&w.plan), &lanes).unwrap();
    assert_eq!(jobs.len(), 35);
    // every path of the engine's table is some lane's target, with the table's own tip
    let table = w.engine.landing.burst.as_ref().unwrap();
    assert_eq!(table.buy.len(), 35);
    for p in &table.buy {
        let hits: Vec<&RelayTarget> = jobs.iter().flat_map(|j| j.targets.iter()).filter(|t| t.path == p.path).collect();
        assert!(!hits.is_empty(), "path {} is on no lane", p.path);
        assert!(hits.iter().all(|t| t.tip_lamports == p.tip_lamports && t.priority_fee_lamports == p.priority_fee_lamports(w.engine.landing.priority_fee.0) && t.tipless == p.variant.tipless()), "{}", p.path);
    }
    let by = |name: &str| jobs.iter().find(|j| j.lane.relay == name).unwrap_or_else(|| panic!("no lane {name}"));
    // the leader path rides every regional Sender lane beside that lane's fixed path, on another tip account
    for region in ["fra", "ams", "lon", "ewr", "slc", "sg", "tyo"] {
        let j = by(&format!("helius_sender_{region}"));
        let paths: Vec<&str> = j.targets.iter().map(|t| t.path.as_str()).collect();
        assert!(paths.contains(&"sender_max_leader") && paths.contains(&format!("sender_max_{region}").as_str()), "{region}: {paths:?}");
        assert_eq!(j.targets.len(), 2);
        assert_ne!(j.targets[0].tip_account, j.targets[1].tip_account, "{region}: two copies, two tip accounts");
        assert_eq!(j.fees_of, FeesOf::BurstBuy);
    }
    // the one lane only sells use: Jito's sendTransaction, with the sell's tip and rung
    let sells = by("jito_fra");
    assert_eq!((sells.fees_of, sells.targets[0].tip_lamports, sells.targets[0].priority_fee_lamports), (FeesOf::Sell, w.engine.landing.tips.jito_sell, w.engine.landing.priority_fee.1));
    assert_eq!(wire_name(&sells.lane), "sendTransaction");
    assert_eq!((by("jito_fra/bundle").fees_of, wire_name(&by("jito_fra/bundle").lane).as_str(), by("jito_fra/bundle").relay.as_str()), (FeesOf::BurstBuy, "sendBundle", "jito_fra"));
    // the plain path: no tip at all, the rung as its priority
    let plain = by("helius_rpc");
    assert!(plain.targets[0].tipless && plain.targets[0].priority_fee_lamports == 1_800_000 && plain.fees_of == FeesOf::BurstBuy);
    assert_eq!(wire_name(&plain.lane), "sendTransaction(skipPreflight)");
    assert_eq!(wire_name(&by("node1_fra").lane), "node1_quic");
    assert!(jobs.iter().flat_map(|j| j.targets.iter()).all(|t| !t.placeholder), "a live config tips real accounts");

    // ---- every copy of every path, both envelopes
    let c = coin();
    let ctx = build_ctx(&w, &c, SLOT);
    let current = [0x33u8; 32];
    let executor = w.cfg.executor_program_id().unwrap();
    let hot = w.hot.pubkey();
    let mut sigs = std::collections::BTreeSet::new();
    let mut k = 0u32;
    let mut built_n = 0;
    for job in &jobs {
        for envelope in [ProbeEnvelope::Legacy, ProbeEnvelope::V1] {
            for target in &job.targets {
                let value = probe_value(&w.nonce, &current, STAMP, k);
                let built = build_probe_copy(&ctx, target, envelope, value, k).unwrap_or_else(|e| panic!("{} {}: {e}", job.lane.relay, target.path));
                let expect = CopyExpect { lane: &job.lane.relay, hot: &hot, executor: &executor, nonce_account: &w.nonce, probe: &value, slot: SLOT, target, envelope, cu_limit: ctx.cu_limit };
                assert_eq!(check_probe_copy(&built, &expect), Ok(()), "{} {} {envelope:?}", job.lane.relay, target.path);
                // the same facts, read here from the wire bytes without the check's help
                let tx = decode(&built.wire);
                assert_eq!(tx.message.recent_blockhash().as_ref(), &value[..], "recent_blockhash is the probe value");
                assert_ne!(tx.message.recent_blockhash().as_ref(), &current[..], "never the value the account holds");
                let keys = tx.message.static_account_keys();
                let ix0 = &tx.message.instructions()[0];
                assert_eq!((keys[ix0.program_id_index as usize], ix0.data.as_slice(), keys[ix0.accounts[0] as usize]), (wire::SYSTEM, &[4u8, 0, 0, 0][..], w.nonce), "ix0 advances the nonce account");
                assert_eq!(guard_deadline(&tx, &executor), SLOT - PROBE_DEADLINE_PAST_SLOTS, "the guard deadline is 1,000 slots in the past");
                assert_eq!(built.record.map.index_of(Role::AdvanceNonce), Some(0), "a nonce lifetime");
                assert!(built.wire.len() <= wire::MTU);
                match (envelope, target.tipless) {
                    (ProbeEnvelope::Legacy, false) => assert_eq!(built.wire.len(), 1_097, "the live legacy BUY's length"),
                    (ProbeEnvelope::V1, false) => assert_eq!(built.wire.len(), 1_071, "the live v1 BUY's length"),
                    _ => assert!(built.wire.len() < 1_097),
                }
                assert!(sigs.insert(built.tx.signatures[0]), "two copies with one signature");
                k += 1;
                built_n += 1;
            }
        }
    }
    assert_eq!(built_n, (35 + 7) * 2, "35 lanes, the seven regional Sender lanes with two paths each, two envelopes");
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// A config without the burst: the engine relays carry the BUY's tip and rung, and the service
/// lane a copy with no tip and no priority fee — what a RECLAIM is.
#[test]
fn without_the_burst_the_engine_relays_carry_the_buy_and_the_service_lane_nothing() {
    let mut w = world("noburst");
    w.cfg.landing.burst_buys = false;
    let lanes = lanes_for_probe(&w.cfg, &w.engine, None, &ApiKey::test_key("helius-test-key"), &named).unwrap();
    let names: Vec<&str> = lanes.iter().map(|l| l.relay.as_str()).collect();
    assert_eq!(names, vec!["helius_sender_fra", "jito_fra", "node1_fra", "helius_rpc"]);
    let jobs = plan_jobs(&w.cfg, &w.engine, None, &lanes).unwrap();
    for j in &jobs[..3] {
        assert_eq!((j.fees_of, j.targets.len(), j.targets[0].tip_lamports, j.targets[0].priority_fee_lamports), (FeesOf::Buy, 1, w.engine.landing.tips.buy, w.engine.landing.priority_fee.0), "{}", j.lane.relay);
    }
    let service = &jobs[3];
    assert_eq!((service.fees_of, service.targets[0].tipless, service.targets[0].tip_lamports, service.targets[0].priority_fee_lamports), (FeesOf::Service, true, 0, 0));
    let c = coin();
    let ctx = build_ctx(&w, &c, SLOT);
    let value = probe_value(&w.nonce, &[1u8; 32], STAMP, 0);
    let built = build_probe_copy(&ctx, &service.targets[0], ProbeEnvelope::Legacy, value, 0).unwrap();
    let (hot, executor) = (w.hot.pubkey(), w.cfg.executor_program_id().unwrap());
    assert_eq!(check_probe_copy(&built, &CopyExpect { lane: "helius_rpc", hot: &hot, executor: &executor, nonce_account: &w.nonce, probe: &value, slot: SLOT, target: &service.targets[0], envelope: ProbeEnvelope::Legacy, cu_limit: ctx.cu_limit }), Ok(()));
    // a relay whose tip list is empty would be tipped the shadow placeholder: refused by name
    w.cfg.relays.get_mut("node1_fra").unwrap().tip_accounts.clear();
    let e = plan_jobs(&w.cfg, &w.engine, None, &lanes).unwrap_err();
    assert!(e.contains("node1_fra") && e.contains("tip_accounts"), "{e}");
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// Check 5 refuses what is not a probe copy: another value, another nonce account, a deadline
/// that is not in the past (a LIVE copy), another tip or priority, the wrong envelope, bytes that
/// were touched after signing.
#[test]
fn a_copy_that_is_not_a_probe_copy_is_refused() {
    let w = world("refuse");
    let c = coin();
    let ctx = build_ctx(&w, &c, SLOT);
    let lanes = lanes_for_probe(&w.cfg, &w.engine, Some(&w.plan), &ApiKey::test_key("helius-test-key"), &named).unwrap();
    let jobs = plan_jobs(&w.cfg, &w.engine, Some(&w.plan), &lanes).unwrap();
    let job = jobs.iter().find(|j| j.lane.relay == "node1_fra").unwrap();
    let target = &job.targets[0];
    let value = probe_value(&w.nonce, &[1u8; 32], STAMP, 0);
    let (hot, executor) = (w.hot.pubkey(), w.cfg.executor_program_id().unwrap());
    let refused = |built: &Built, e: &CopyExpect<'_>, word: &str| match check_probe_copy(built, e) {
        Err(ProbeRefusal::CopyNotProbeSafe { lane, why }) => assert!(lane == "node1_fra" && why.contains(word), "expected {word:?}, got {why:?}"),
        other => panic!("expected a refusal about {word:?}, got {other:?}"),
    };
    for envelope in [ProbeEnvelope::Legacy, ProbeEnvelope::V1] {
        let built = build_probe_copy(&ctx, target, envelope, value, 0).unwrap();
        let good = || CopyExpect { lane: "node1_fra", hot: &hot, executor: &executor, nonce_account: &w.nonce, probe: &value, slot: SLOT, target, envelope, cu_limit: ctx.cu_limit };
        assert_eq!(check_probe_copy(&built, &good()), Ok(()));
        let other = [0x44u8; 32];
        refused(&built, &CopyExpect { probe: &other, ..good() }, "recent_blockhash");
        let other_account = pk(0x52);
        refused(&built, &CopyExpect { nonce_account: &other_account, ..good() }, "nonce account");
        // a copy whose deadline is NOT 1,000 slots behind the chain — e.g. a live copy's
        let late = BuildCtx { slot: SLOT + 2 * PROBE_DEADLINE_PAST_SLOTS, ..build_ctx(&w, &c, SLOT) };
        let live_like = build_probe_copy(&late, target, envelope, value, 0).unwrap();
        refused(&live_like, &good(), "deadline is not in the past");
        let mut t = target.clone();
        t.tip_lamports += 1;
        refused(&built, &CopyExpect { target: &t, ..good() }, "tip");
        let mut t = target.clone();
        t.tip_account = pk(0x66);
        refused(&built, &CopyExpect { target: &t, ..good() }, "tip");
        let mut t = target.clone();
        t.tipless = true;
        refused(&built, &CopyExpect { target: &t, ..good() }, "tipless");
        let mut t = target.clone();
        t.priority_fee_lamports += 1;
        refused(&built, &CopyExpect { target: &t, ..good() }, "priority");
        refused(&built, &CopyExpect { cu_limit: ctx.cu_limit + 1, ..good() }, "priority");
        let other_env = if envelope == ProbeEnvelope::Legacy { ProbeEnvelope::V1 } else { ProbeEnvelope::Legacy };
        refused(&built, &CopyExpect { envelope: other_env, ..good() }, "envelope");
        let other_hot = pk(0x67);
        refused(&built, &CopyExpect { hot: &other_hot, ..good() }, "hot key");
        // bytes touched after signing: the signature no longer verifies; cut short: no transaction
        let mut bent = built.clone();
        let last = bent.wire.len() - 1;
        bent.wire[last] ^= 1;
        refused(&bent, &good(), "");
        let mut cut = built.clone();
        cut.wire.truncate(200);
        refused(&cut, &good(), "do not decode");
    }
    // the builder itself refuses a BUY on a blockhash: the probe cannot make one by accident
    assert!(probe_deadline(1_001).is_none() && probe_deadline(1_002) == Some(2), "a deadline needs a slot before it");
    let low = BuildCtx { slot: 500, ..build_ctx(&w, &c, SLOT) };
    assert!(build_probe_copy(&low, target, ProbeEnvelope::Legacy, value, 0).unwrap_err().contains("too low"));
    // a completed curve cannot carry a BUY
    let mut done = coin();
    done.curve.complete = true;
    let ctx_done = build_ctx(&w, &done, SLOT);
    assert!(build_probe_copy(&ctx_done, target, ProbeEnvelope::Legacy, value, 0).unwrap_err().contains("CurveComplete"));
    // v1 without the engine's loaded-data limit is refused by the builder, never sent at a default
    let no_limit = BuildCtx { loaded_limit: None, ..build_ctx(&w, &c, SLOT) };
    assert!(build_probe_copy(&no_limit, target, ProbeEnvelope::V1, value, 0).unwrap_err().contains("V1LoadedDataLimitUnset"));
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// A probe copy is the live copy of its lane except where the probe says so: against a BUY built
/// the way `runtime/build.rs` builds one (the account's real value, a deadline ahead, a live
/// size and floor, a hex seed), it has the same length, the same instructions on the same
/// programs with the same account lists, and its data differs only in the guard's deadline, the
/// seeded account's seed and the buy's two amounts.
#[test]
fn a_probe_copy_differs_from_a_live_copy_only_where_stated() {
    use crate::templates::{build_buy_copies, Budget, BuyParams, CopyFees, GuardArgs, Recipients, Signing, Tip, V1Config};
    let w = world("shape");
    let c = coin();
    let ctx = build_ctx(&w, &c, SLOT);
    let lanes = lanes_for_probe(&w.cfg, &w.engine, Some(&w.plan), &ApiKey::test_key("helius-test-key"), &named).unwrap();
    let jobs = plan_jobs(&w.cfg, &w.engine, Some(&w.plan), &lanes).unwrap();
    let executor = w.cfg.executor_program_id().unwrap();
    for lane in ["helius_sender_fra", "jito_fra/bundle", "helius_rpc"] {
        let target = &jobs.iter().find(|j| j.lane.relay == lane).unwrap().targets[0];
        for envelope in [ProbeEnvelope::Legacy, ProbeEnvelope::V1] {
            let value = probe_value(&w.nonce, &[1u8; 32], STAMP, 7);
            let probe = build_probe_copy(&ctx, target, envelope, value, 7).unwrap();
            let seeds = std::collections::BTreeSet::new();
            let live = BuyParams {
                sig: Signing { hot: &w.hot, executor, intent_id: PROBE_INTENT_ID, provisional: false, shadow: false },
                envelope: envelope.kind(),
                lifetime: Lifetime::Nonce(NonceLease { account: w.nonce, value: [1u8; 32], synthetic: false }),
                seed: crate::landing::seed_for(&w.hot.pubkey(), 41, 1),
                seeds_used: &seeds,
                bot_slot: SLOT,
                deadline_slot: SLOT + 1,
                guard: GuardArgs { tracked_min: 0, tracked: None },
                curve: &c.curve,
                global: &c.global,
                recipients: Recipients::rotate(&c.global, PROBE_INTENT_ID),
                sol_in: 50_000_000,
                t_quote: 1_000_000,
                min_tokens_out: 990_000,
                rent_lamports: ctx.rent_lamports,
                budget: Budget { cu_limit: ctx.cu_limit, priority_fee_lamports: ctx.rung },
                tip: Tip { account: target.tip_account, lamports: target.tip_lamports },
                v1: V1Config { loaded_accounts_data_size_limit: ctx.loaded_limit },
                addrs: &c.addrs,
                uva: ctx.uva,
            };
            let fees = CopyFees { priority_fee_lamports: target.priority_fee_lamports, tip: (!target.tipless).then_some(Tip { account: target.tip_account, lamports: target.tip_lamports }) };
            let live = build_buy_copies(&live, &[fees]).unwrap().pop().unwrap().built;
            assert_eq!(probe.wire.len(), live.wire.len(), "{lane} {envelope:?}: the same length on the wire");
            assert_eq!(probe.record.map, live.record.map, "{lane}: the same instructions in the same places");
            let (p, l) = (decode(&probe.wire), decode(&live.wire));
            assert_eq!(p.message.header(), l.message.header());
            assert_eq!(p.message.static_account_keys().len(), l.message.static_account_keys().len());
            let differing: Vec<Role> = probe.record.data_by_role.iter().zip(live.record.data_by_role.iter()).filter(|(a, b)| a.1 != b.1).map(|(a, _)| a.0).collect();
            assert_eq!(differing, vec![Role::Guard, Role::CreateSeed, Role::Buy], "{lane} {envelope:?}: only the deadline, the seed and the buy's amounts differ in the data");
            for (pi, li) in p.message.instructions().iter().zip(l.message.instructions().iter()) {
                assert_eq!(pi.data.len(), li.data.len());
                assert_eq!(pi.accounts.len(), li.accounts.len());
            }
            assert_ne!(p.message.recent_blockhash(), l.message.recent_blockhash(), "and the nonce VALUE");
        }
    }
    // a probe seed is never a live seed: live seeds are twelve hex characters
    assert_eq!(&probe_seed(7), b"prb000000007");
    assert!(crate::landing::seed_for(&w.hot.pubkey(), 7, 1).iter().all(|b| b.is_ascii_hexdigit()));
    assert_ne!(probe_seed(1), probe_seed(2));
    let _ = std::fs::remove_dir_all(&w.dir);
}

// ------------------------------------------------------------------ the rows' rules

#[test]
fn a_reply_is_accepted_refused_after_parse_or_failed() {
    use RowOutcome::*;
    assert_eq!(classify(true, 200, ""), Accepted);
    // a relay that simulated the copy and stopped at its lifetime: the wire and the format are proven
    assert_eq!(classify(false, 200, "rpc: Transaction simulation failed: Blockhash not found"), RefusedAfterParse);
    assert_eq!(classify(false, 400, r#"{"code":3,"message":"BlockhashNotFound"}"#), RefusedAfterParse);
    assert_eq!(classify(false, 500, "the durable NONCE of this transaction is stale"), RefusedAfterParse);
    assert_eq!(classify(false, 400, "node1 400: invalid blockhash"), RefusedAfterParse);
    // a relay that simulates on a fresh blockhash gets past the nonce and stops at the probe's
    // second layer (our guard: custom error 211 = 0xd3) or third (pump's floor: 6042 = 0x179a)
    assert_eq!(classify(false, 200, "rpc: Transaction simulation failed: Error processing Instruction 3: custom program error: 0xd3"), RefusedAfterParse);
    assert_eq!(classify(false, 400, r#"{"err":{"InstructionError":[3,{"Custom":211}]}}"#), RefusedAfterParse);
    assert_eq!(classify(false, 200, "rpc: simulation failed: Error processing Instruction 6: custom program error: 0x179a"), RefusedAfterParse);
    assert_eq!(classify(false, 400, r#"{"InstructionError":[6,{"Custom":6042}]}"#), RefusedAfterParse);
    // any other custom error is something the probe did not plan: a failure to be read
    assert_eq!(classify(false, 200, "rpc: Transaction simulation failed: custom program error: 0x1"), Failed);
    assert_eq!(classify(false, 400, r#"{"InstructionError":[3,{"Custom":213}]}"#), Failed);
    assert_eq!(classify(false, 400, "error 0xd3 without the word"), Failed);
    assert_eq!(classify(false, 200, "rpc: custom program error: 0x1 at slot 452112110, 6042 lamports short"), Failed, "the code must be the error's, not digits elsewhere");
    // framing and format refusals are lane failures
    assert_eq!(classify(false, 400, "failed to deserialize transaction"), Failed);
    assert_eq!(classify(false, 200, "rpc: unsupported transaction version"), Failed);
    assert_eq!(classify(false, 400, "tip too low"), Failed);
    // the request was turned away, whatever the text says: the key, the path, the method, the rate
    for status in [401, 403, 404, 405, 429] {
        assert_eq!(classify(false, status, "blockhash not found, nonce"), Failed, "{status}");
    }
    assert_eq!(classify(false, 401, "your token has expired"), Failed);
    assert_eq!(classify(false, 400, "your key has expired"), Failed, "`expired` alone names no lifetime");
    // never reached a relay
    assert_eq!(classify(false, 0, "transport: connection refused (blockhash)"), Failed);
    assert!(Accepted.ok() && RefusedAfterParse.ok() && !Failed.ok());
    assert_eq!((Accepted.as_str(), RefusedAfterParse.as_str(), Failed.as_str()), ("accepted", "refused_after_parse", "failed"));
    assert_eq!(serde_json::to_string(&RefusedAfterParse).unwrap(), r#""refused_after_parse""#);
}

#[test]
fn a_row_never_carries_a_key() {
    let secrets = vec!["nozomi-test-key".to_string(), "blxr-test-auth".to_string(), "helius-key-0123".to_string(), String::new()];
    let said = "bad request to https://x/api/sendTransaction2?c=nozomi-test-key with Authorization: blxr-test-auth via https://rpc/?api-key=helius-key-0123&x=1 and ?api-key=someone-elses";
    let out = scrub(said, &secrets, 400);
    for s in &secrets[..3] {
        assert!(!out.contains(s.as_str()), "{out}");
    }
    assert!(!out.contains("someone-elses"), "an api-key query value is redacted whoever's it is: {out}");
    assert_eq!(out.matches("<redacted>").count(), 4, "{out}");
    assert_eq!(scrub(&"x".repeat(900), &secrets, 400).len(), 400, "at most 400 characters");
    assert_eq!(scrub("plain", &[], 400), "plain");
}

#[test]
fn the_quiet_time_keeps_every_relay_inside_its_limit() {
    let lane = |tps: Option<u32>, per_minute: Option<u32>| LaneCfg { rate_limit_tps: tps, rate_limit_per_minute: per_minute, ..http_lane("x", "http://127.0.0.1:1/", RpcWire::SendTransaction, None) };
    assert_eq!(gap_for(&lane(Some(1), None)), Duration::from_millis(1_100), "Jito: one request a second per region");
    assert_eq!(gap_for(&lane(Some(5), None)), Duration::from_millis(300), "node1, Nozomi: 5 a second → 3.3");
    assert_eq!(gap_for(&lane(Some(10), None)), Duration::from_millis(150));
    assert_eq!(gap_for(&lane(Some(50), None)), Duration::from_millis(50), "Sender: 50 a second → 20");
    assert_eq!(gap_for(&lane(None, Some(60))), Duration::from_millis(1_100), "bloXroute: 60 a minute → 55");
    assert_eq!(gap_for(&lane(Some(50), Some(60))), Duration::from_millis(1_100), "the minute budget wins");
    assert_eq!(gap_for(&lane(None, Some(20))), Duration::from_millis(3_300), "a smaller budget, a longer quiet");
    assert_eq!(gap_for(&lane(None, None)), Duration::from_millis(100));
    // on the shipped live config: no relay's own rate is ever exceeded by one copy per gap
    let w = world("gaps");
    let lanes = lanes_for_probe(&w.cfg, &w.engine, Some(&w.plan), &ApiKey::test_key("helius-test-key"), &named).unwrap();
    for l in &lanes {
        let per_second = 1_000.0 / gap_for(l).as_millis() as f64;
        if let Some(tps) = l.rate_limit_tps {
            assert!(per_second < f64::from(tps), "{}: {per_second} a second against {tps}", l.relay);
        }
        if let Some(m) = l.rate_limit_per_minute {
            assert!(per_second * 60.0 < f64::from(m), "{}", l.relay);
        }
    }
    let _ = std::fs::remove_dir_all(&w.dir);
}

// ------------------------------------------------------------------ the accepts_v1 suggestion

fn row(lane: &str, envelope: ProbeEnvelope, attempt: u8, outcome: RowOutcome) -> ProbeRow {
    ProbeRow {
        stamp: STAMP.into(),
        lane: lane.into(),
        relay: lane.split('/').next().unwrap().into(),
        protocol: "http_jsonrpc",
        wire: "sendTransaction".into(),
        path: lane.into(),
        fees_of: FeesOf::BurstBuy,
        envelope,
        attempt,
        cold: attempt == 0,
        sig: String::new(),
        tip_account: String::new(),
        tip_lamports: 0,
        priority_fee_lamports: 0,
        bytes_len: 0,
        outcome,
        status: if outcome == RowOutcome::Failed { 400 } else { 200 },
        body: String::new(),
        error: String::new(),
        rtt_us: 0,
        total_us: 0,
        reconnected: None,
        retries: 0,
        unix_ns: 0,
    }
}

/// `accepts_v1` is a key per RELAY: it is suggested true only when every lane of the relay took
/// both copies in both envelopes.  A lane left out of the round, a lane that fails v1, and a
/// lane that fails the legacy copy too all leave the relay uncleared.
#[test]
fn the_v1_suggestion_needs_every_lane_of_the_relay_in_both_envelopes() {
    use ProbeEnvelope::{Legacy, V1};
    use RowOutcome::{Accepted, Failed, RefusedAfterParse};
    let mut lanes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    lanes.insert("jito_fra".into(), vec!["jito_fra".into(), "jito_fra/bundle".into()]);
    lanes.insert("helius_sender_fra".into(), vec!["helius_sender_fra".into(), "helius_sender_fra/swqos".into()]);
    lanes.insert("node1_fra".into(), vec!["node1_fra".into()]);
    lanes.insert("nozomi_fra".into(), vec!["nozomi_fra".into()]);
    let both = |lane: &str, env: ProbeEnvelope, o: RowOutcome| vec![row(lane, env, 0, o), row(lane, env, 1, o)];
    let mut rows = Vec::new();
    // jito_fra: the transactions lane takes v1, the bundle lane refuses it with a framing error
    rows.extend(both("jito_fra", Legacy, Accepted));
    rows.extend(both("jito_fra", V1, Accepted));
    rows.extend(both("jito_fra/bundle", Legacy, RefusedAfterParse));
    rows.extend(vec![row("jito_fra/bundle", V1, 0, RefusedAfterParse), row("jito_fra/bundle", V1, 1, Failed)]);
    // helius_sender_fra: both lanes, both envelopes, accepted or refused after parse
    for lane in ["helius_sender_fra", "helius_sender_fra/swqos"] {
        rows.extend(both(lane, Legacy, Accepted));
        rows.extend(both(lane, V1, RefusedAfterParse));
    }
    // node1_fra: v1 was not sent (a legacy-only round); nozomi_fra: fails legacy AND v1
    rows.extend(both("node1_fra", Legacy, Accepted));
    rows.extend(both("nozomi_fra", Legacy, Failed));
    rows.extend(both("nozomi_fra", V1, Failed));
    let v = accepts_v1_verdicts(&rows, &lanes, STAMP);
    assert!(v["helius_sender_fra"].accepts_v1);
    let src = &v["helius_sender_fra"].accepts_v1_source;
    assert!(src.contains(STAMP) && src.contains("legacy 4/4") && src.contains("v1 4/4") && src.contains("helius_sender_fra/swqos"), "{src}");
    assert!(!v["jito_fra"].accepts_v1, "one lane of the relay failed a v1 copy");
    assert!(v["jito_fra"].accepts_v1_source.contains("jito_fra/bundle: v1 failed on 1 of 2"), "{}", v["jito_fra"].accepts_v1_source);
    assert!(!v["node1_fra"].accepts_v1 && v["node1_fra"].accepts_v1_source.contains("node1_fra: v1 not probed"));
    assert!(!v["nozomi_fra"].accepts_v1 && v["nozomi_fra"].accepts_v1_source.contains("legacy failed"), "a lane that refuses legacy too proves nothing about v1");
    // a `--lanes` subset: the swqos lane was not in the round — the relay is not cleared by the other
    let subset: Vec<ProbeRow> = rows.iter().filter(|r| r.lane != "helius_sender_fra/swqos").cloned().collect();
    let v = accepts_v1_verdicts(&subset, &lanes, STAMP);
    assert!(!v["helius_sender_fra"].accepts_v1 && v["helius_sender_fra"].accepts_v1_source.contains("helius_sender_fra/swqos: legacy not probed"), "{}", v["helius_sender_fra"].accepts_v1_source);
    assert_eq!(v.len(), 4, "one verdict per relay of the config, probed or not");
}

// ------------------------------------------------------------------ a loopback relay

/// One request a loopback relay received.
#[derive(Debug, Clone)]
struct Hit {
    at: Instant,
    /// the request target: path and query
    target: String,
    /// the `Authorization` header, as sent
    auth: String,
    body: String,
}

type Script = dyn Fn(usize, &Hit) -> (u16, String) + Send + Sync;

/// An HTTP server on 127.0.0.1 whose answer to the n-th POST is `script(n, hit)`; connections
/// are kept open, so a lane's second copy can reuse the first one's.  Its own runtime.
struct Loopback {
    addr: std::net::SocketAddr,
    hits: Arc<Mutex<Vec<Hit>>>,
    conns: Arc<AtomicU64>,
    _rt: tokio::runtime::Runtime,
}

impl Loopback {
    fn start(script: impl Fn(usize, &Hit) -> (u16, String) + Send + Sync + 'static) -> Loopback {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(Mutex::new(Vec::new()));
        let conns = Arc::new(AtomicU64::new(0));
        let script: Arc<Script> = Arc::new(script);
        let (h, c) = (hits.clone(), conns.clone());
        rt.spawn(async move {
            loop {
                let Ok((sock, _)) = listener.accept().await else { break };
                c.fetch_add(1, Ordering::Relaxed);
                tokio::spawn(serve(sock, h.clone(), script.clone()));
            }
        });
        Loopback { addr, hits, conns, _rt: rt }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    fn hits(&self) -> Vec<Hit> {
        self.hits.lock().unwrap().clone()
    }
}

async fn serve(mut sock: tokio::net::TcpStream, hits: Arc<Mutex<Vec<Hit>>>, script: Arc<Script>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let head_end = loop {
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
            let mut tmp = [0u8; 4096];
            match sock.read(&mut tmp).await {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
            }
        };
        let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
        let header = |name: &str| head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string())).unwrap_or_default();
        let len: usize = header("content-length").parse().unwrap_or(0);
        while buf.len() < head_end + len {
            let mut tmp = [0u8; 4096];
            match sock.read(&mut tmp).await {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
            }
        }
        let hit = Hit { at: Instant::now(), target: head.split_whitespace().nth(1).unwrap_or("").to_string(), auth: header("authorization"), body: String::from_utf8_lossy(&buf[head_end..head_end + len]).to_string() };
        buf.drain(..head_end + len);
        let (status, body) = {
            let mut g = hits.lock().unwrap();
            let n = g.len();
            g.push(hit.clone());
            script(n, &hit)
        };
        let resp = format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}", body.len());
        if sock.write_all(resp.as_bytes()).await.is_err() {
            return;
        }
    }
}

fn http_lane(name: &str, endpoint: &str, wire: RpcWire, key: Option<&str>) -> LaneCfg {
    LaneCfg {
        relay: name.into(),
        endpoint: endpoint.into(),
        protocol: Protocol::HttpJsonRpc,
        wire,
        rate_limit_tps: None,
        rate_limit_group: None,
        rate_limit_per_minute: None,
        api_key: key.map(ApiKey::test_key),
        skip_preflight: wire == RpcWire::SendTransaction,
        cert_pin_sha256: None,
        in_flight: 1,
        warm: WarmCfg::none(),
    }
}

/// The copies of one lane job on the test coin: `envelopes` × two attempts, each on its own value.
fn copies_for(w: &World, job: &LaneJob, envelopes: &[ProbeEnvelope], first_k: u32) -> Vec<ProbeCopy> {
    let c = coin();
    let ctx = build_ctx(w, &c, SLOT);
    let mut out = Vec::new();
    let mut k = first_k;
    for envelope in envelopes {
        for attempt in 0..ATTEMPTS {
            let target = job.targets[attempt % job.targets.len()].clone();
            let built = build_probe_copy(&ctx, &target, *envelope, probe_value(&w.nonce, &[1u8; 32], STAMP, k), k).unwrap();
            out.push(ProbeCopy { envelope: *envelope, attempt: attempt as u8, target, built });
            k += 1;
        }
    }
    out
}

fn job_on(w: &World, lane: LaneCfg) -> LaneJob {
    plan_jobs(&w.cfg, &w.engine, Some(&w.plan), &[lane]).unwrap().pop().unwrap()
}

fn block_on<F: std::future::Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap().block_on(f)
}

/// One lane round against a loopback relay: an accept's body and a refusal's body are on the
/// rows, a relay that echoes the Authorization header does not get it into a row, the bytes the
/// relay received are the built copy's, and the first copy is the cold one.
#[test]
fn a_lane_round_records_what_the_relay_said_and_redacts_the_key() {
    use base64::Engine as _;
    let secret = "blxr-SECRET-auth-header-0123456789";
    let relay = Loopback::start(|n, hit| match n {
        0 => (200, r#"{"signature":"5igAccepted111"}"#.to_string()),
        1 => (400, r#"{"code":3,"message":"Transaction simulation failed: Blockhash not found"}"#.to_string()),
        2 => (401, format!(r#"{{"message":"unknown account for Authorization {} on {}"}}"#, hit.auth, hit.target)),
        _ => (400, r#"{"message":"failed to deserialize transaction"}"#.to_string()),
    });
    let w = world("round");
    // a bloXroute lane: the key travels in the Authorization header
    let lane = LaneCfg { rate_limit_tps: Some(50), ..http_lane("bloxroute_germany", &relay.url("/api/v2/submit-plain-text?skipPreFlight=true"), RpcWire::BloxrouteText, Some(secret)) };
    let job = job_on(&w, lane);
    assert_eq!((job.fees_of, job.relay.as_str(), job.targets[0].path.as_str()), (FeesOf::BurstBuy, "bloxroute_germany", "bloxroute_germany"));
    let copies = copies_for(&w, &job, &[ProbeEnvelope::Legacy, ProbeEnvelope::V1], 0);
    let secrets = vec![secret.to_string()];
    let rows = block_on(async {
        let mut pacer = Pacer::default();
        probe_lane(&job, &copies, &mut pacer, &LiveClock::new(), &secrets, STAMP).await
    });
    assert_eq!(rows.len(), 4);
    let outcomes: Vec<RowOutcome> = rows.iter().map(|r| r.outcome).collect();
    assert_eq!(outcomes, vec![RowOutcome::Accepted, RowOutcome::RefusedAfterParse, RowOutcome::Failed, RowOutcome::Failed]);
    assert_eq!(rows.iter().map(|r| r.status).collect::<Vec<_>>(), vec![200, 400, 401, 400]);
    assert_eq!(rows.iter().map(|r| (r.envelope, r.attempt, r.cold)).collect::<Vec<_>>(), vec![(ProbeEnvelope::Legacy, 0, true), (ProbeEnvelope::Legacy, 1, false), (ProbeEnvelope::V1, 0, false), (ProbeEnvelope::V1, 1, false)]);
    // the accept's body and the refusals' bodies are recorded
    assert!(rows[0].body.contains("5igAccepted111") && rows[0].error.is_empty(), "{:?}", rows[0]);
    assert!(rows[1].body.contains("Blockhash not found"), "{:?}", rows[1]);
    assert!(rows[3].body.contains("failed to deserialize"));
    // the relay echoed our Authorization header: the row holds neither it nor any part of it
    let hits = relay.hits();
    assert_eq!(hits.len(), 4);
    assert!(hits.iter().all(|h| h.auth == secret), "the lane authenticates as the live lane does");
    assert!(rows[2].body.contains("<redacted>") && rows[2].error.contains("<redacted>"), "{:?}", rows[2]);
    let all = serde_json::to_string(&rows).unwrap();
    assert!(!all.contains(secret) && !all.contains("SECRET"), "no row carries the key");
    // what the relay received is the built copy, byte for byte, as base64 text
    for (hit, copy) in hits.iter().zip(copies.iter()) {
        assert_eq!(hit.body, base64::engine::general_purpose::STANDARD.encode(&copy.built.wire));
        assert_eq!(hit.target, "/api/v2/submit-plain-text?skipPreFlight=true");
    }
    // one lane object for the whole round: its connection is reused
    assert_eq!(relay.conns.load(Ordering::Relaxed), 1, "four copies on one connection");
    for (r, copy) in rows.iter().zip(copies.iter()) {
        assert_eq!(r.sig, bs58::encode(copy.built.tx.signatures[0].as_ref()).into_string());
        assert_eq!((r.lane.as_str(), r.wire.as_str(), r.protocol, r.bytes_len), ("bloxroute_germany", "bloxroute_plain_text", "http_jsonrpc", copy.built.wire.len()));
        assert_eq!((r.tip_lamports, r.priority_fee_lamports, r.reconnected, r.retries), (1_100_000, 1_800_000, None, 0));
        assert!(r.rtt_us > 0 && r.total_us >= r.rtt_us && r.unix_ns > 0);
        assert_eq!(r.stamp, STAMP);
    }
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// The key of a lane that carries it in the URL (`?api-key=`, Nozomi's `?c=`) never reaches a
/// row either — not from a relay that echoes the URL, and not from a transport error, whose text
/// names the URL.
#[test]
fn a_key_in_the_url_never_reaches_a_row() {
    let relay = Loopback::start(|_, hit| (403, format!("forbidden: {}", hit.target)));
    let w = world("urlkey");
    let key = "helius-URL-key-9876543210";
    let job = job_on(&w, LaneCfg { rate_limit_tps: Some(50), ..http_lane("helius_rpc", &relay.url("/"), RpcWire::SendTransaction, Some(key)) });
    let copies = copies_for(&w, &job, &[ProbeEnvelope::Legacy], 0);
    let secrets = vec![key.to_string()];
    let rows = block_on(async { probe_lane(&job, &copies, &mut Pacer::default(), &LiveClock::new(), &secrets, STAMP).await });
    assert!(relay.hits().iter().all(|h| h.target.contains(key)), "the key is on the wire, as in a live send");
    assert!(rows.iter().all(|r| r.outcome == RowOutcome::Failed && r.status == 403));
    assert!(rows.iter().all(|r| r.tip_account.is_empty() && r.tip_lamports == 0), "the plain path carries no tip");
    // Nozomi's key is `?c=<key>`, which no query marker covers: it is removed by value
    let nozomi_key = "nozomi-URL-key-555";
    let nozomi = job_on(&w, LaneCfg { rate_limit_tps: Some(50), ..http_lane("nozomi_fra", &relay.url("/api/sendTransaction2"), RpcWire::NozomiV2, Some(nozomi_key)) });
    let n_copies = copies_for(&w, &nozomi, &[ProbeEnvelope::Legacy], 10);
    let n_rows = block_on(async { probe_lane(&nozomi, &n_copies, &mut Pacer::default(), &LiveClock::new(), &[nozomi_key.to_string()], STAMP).await });
    assert!(relay.hits().iter().any(|h| h.target == format!("/api/sendTransaction2?c={nozomi_key}")));
    // a port nobody listens on: a transport failure, status 0, and the error's URL is scrubbed
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap()
    };
    let dead = job_on(&w, LaneCfg { rate_limit_tps: Some(50), ..http_lane("helius_rpc", &format!("http://{closed}/"), RpcWire::SendTransaction, Some(key)) });
    let d_copies = copies_for(&w, &dead, &[ProbeEnvelope::Legacy], 20);
    let d_rows = block_on(async { probe_lane(&dead, &d_copies, &mut Pacer::default(), &LiveClock::new(), &secrets, STAMP).await });
    assert!(d_rows.iter().all(|r| r.outcome == RowOutcome::Failed && r.status == 0 && r.error.contains("transport")), "{d_rows:?}");
    let all = format!("{}{}{}", serde_json::to_string(&rows).unwrap(), serde_json::to_string(&n_rows).unwrap(), serde_json::to_string(&d_rows).unwrap());
    assert!(!all.contains(key) && !all.contains(nozomi_key), "{all}");
    assert!(all.contains("<redacted>"));
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// Two copies on one rate-limited lane (Jito: one request a second) leave at least its quiet
/// time apart, and the pacer carries the quiet time over to the next lane.
#[test]
fn two_copies_on_a_rate_limited_lane_are_paced() {
    let relay = Loopback::start(|_, _| (200, r#"{"jsonrpc":"2.0","id":1,"result":"bundle-id-1"}"#.to_string()));
    let w = world("pace");
    let jito = job_on(&w, LaneCfg { rate_limit_tps: Some(1), ..http_lane("jito_fra/bundle", &relay.url("/api/v1/bundles"), RpcWire::SendBundle, None) });
    let sender = job_on(&w, LaneCfg { rate_limit_tps: Some(50), ..http_lane("helius_sender_fra", &relay.url("/fast"), RpcWire::SendTransaction, None) });
    let jito_copies = copies_for(&w, &jito, &[ProbeEnvelope::Legacy], 0);
    let sender_copies = copies_for(&w, &sender, &[ProbeEnvelope::Legacy], 2);
    let t0 = Instant::now();
    let rows = block_on(async {
        let (mut pacer, clock) = (Pacer::default(), LiveClock::new());
        let mut rows = probe_lane(&jito, &jito_copies, &mut pacer, &clock, &[], STAMP).await;
        rows.extend(probe_lane(&sender, &sender_copies, &mut pacer, &clock, &[], STAMP).await);
        rows
    });
    assert!(rows.iter().all(|r| r.outcome == RowOutcome::Accepted), "{rows:?}");
    assert!(rows[0].body.contains("bundle-id-1"), "the accept's body (the bundle id) is on the row");
    let hits = relay.hits();
    assert_eq!(hits.len(), 4);
    let gap = |a: usize, b: usize| hits[b].at.duration_since(hits[a].at);
    assert!(gap(0, 1) >= Duration::from_millis(1_100), "the two Jito copies: {:?} apart", gap(0, 1));
    assert!(gap(1, 2) >= Duration::from_millis(1_100), "the next lane's first copy waits out Jito's quiet time too: {:?}", gap(1, 2));
    assert!(gap(2, 3) >= Duration::from_millis(50) && gap(2, 3) < Duration::from_millis(1_000), "Sender's own quiet time is short: {:?}", gap(2, 3));
    assert!(t0.elapsed() < Duration::from_secs(10));
    // the bundle lane posted Jito's one-transaction bundle; the Sender lane a sendTransaction
    let bodies: Vec<serde_json::Value> = hits.iter().map(|h| serde_json::from_str(&h.body).unwrap()).collect();
    assert_eq!((bodies[0]["method"].as_str(), bodies[2]["method"].as_str()), (Some("sendBundle"), Some("sendTransaction")));
    assert_eq!(bodies[2]["params"][1]["skipPreflight"], true);
    // the Sender lane's two copies are its two paths: the leader copy and the fixed fra copy
    assert_eq!((rows[2].path.as_str(), rows[3].path.as_str()), ("sender_max_leader", "sender_max_fra"));
    assert_ne!(rows[2].tip_account, rows[3].tip_account);
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// A QUIC lane that cannot connect: every copy fails before any socket, the row says why, and
/// each later copy waits out the lane's reconnect gate (1 s, then 2 s) instead of failing on it.
#[test]
fn a_quic_lane_that_cannot_connect_fails_every_copy_by_name() {
    let w = world("quic");
    let lane = LaneCfg { protocol: Protocol::Quic, api_key: Some(ApiKey::test_key("not-a-uuid")), rate_limit_tps: Some(5), ..http_lane("node1_fra", "127.0.0.1:1", RpcWire::SendTransaction, None) };
    let job = job_on(&w, lane);
    let mut copies = copies_for(&w, &job, &[ProbeEnvelope::Legacy, ProbeEnvelope::V1], 0);
    copies.truncate(3);
    let t0 = Instant::now();
    let rows = block_on(async { probe_lane(&job, &copies, &mut Pacer::default(), &LiveClock::new(), &["not-a-uuid".to_string()], STAMP).await });
    assert_eq!(rows.len(), 3);
    for r in &rows {
        assert_eq!((r.outcome, r.status, r.rtt_us, r.reconnected, r.protocol, r.wire.as_str()), (RowOutcome::Failed, 0, 0, Some(false), "quic", "node1_quic"), "{r:?}");
        assert!(r.error.contains("not a UUID") && !r.error.contains("backoff"), "{}", r.error);
    }
    assert!(t0.elapsed() >= Duration::from_secs(3), "the second copy waited out the gate's 1 s, the third its 2 s: {:?}", t0.elapsed());
    assert_eq!(rows.iter().map(|r| r.cold).collect::<Vec<_>>(), vec![true, false, false]);
    let _ = std::fs::remove_dir_all(&w.dir);
}

// ------------------------------------------------------------------ the whole round, the chain injected

/// pump `Global` as account bytes (the offsets `Global::decode` reads).
fn global_bytes(g: &Global) -> Vec<u8> {
    let mut d = vec![0u8; 1_087];
    d[0..8].copy_from_slice(&wire::GLOBAL_DISC);
    d[41..73].copy_from_slice(g.fee_recipients[0].as_ref());
    d[73..81].copy_from_slice(&g.initial_virtual_token_reserves.to_le_bytes());
    d[81..89].copy_from_slice(&g.initial_virtual_sol_reserves.to_le_bytes());
    d[89..97].copy_from_slice(&g.initial_real_token_reserves.to_le_bytes());
    d[97..105].copy_from_slice(&g.token_total_supply.to_le_bytes());
    for i in 1..8 {
        d[162 + 32 * (i - 1)..194 + 32 * (i - 1)].copy_from_slice(g.fee_recipients[i].as_ref());
        d[516 + 32 * (i - 1)..548 + 32 * (i - 1)].copy_from_slice(g.reserved_fee_recipients[i].as_ref());
    }
    d[483..515].copy_from_slice(g.reserved_fee_recipients[0].as_ref());
    d[740] = u8::from(g.is_cashback_enabled);
    for i in 0..8 {
        d[741 + 32 * i..773 + 32 * i].copy_from_slice(g.buyback_fee_recipients[i].as_ref());
    }
    d[997..1005].copy_from_slice(&g.buyback_basis_points.to_le_bytes());
    d
}

/// A pump `BondingCurve` account for `curve` (151 bytes, SOL-quoted).
fn curve_bytes(curve: &CurveCtx, complete: bool) -> Vec<u8> {
    let mut d = vec![0u8; BondingCurve::LEN];
    d[0..8].copy_from_slice(&wire::BONDING_CURVE_DISC);
    d[8..16].copy_from_slice(&385_170_099_858_500u64.to_le_bytes());
    d[16..24].copy_from_slice(&83_573_467_413u64.to_le_bytes());
    d[24..32].copy_from_slice(&curve.real_token_reserves.to_le_bytes());
    d[32..40].copy_from_slice(&53_573_467_413u64.to_le_bytes());
    d[40..48].copy_from_slice(&1_000_000_000_000_000u64.to_le_bytes());
    d[48] = u8::from(complete);
    d[49..81].copy_from_slice(curve.creator.as_ref());
    d
}

/// What one `account` read answers.
type ReadResult = Result<Option<AccountRead>, String>;

/// The chain as the probe reads it, from a table: one account set for every commitment, with
/// overrides per commitment, a nonce account that can change after a number of reads, and a
/// switch that makes every read fail.
struct FakeChain {
    accounts: Mutex<BTreeMap<Pubkey, AccountRead>>,
    at: Mutex<BTreeMap<(Pubkey, &'static str), Option<AccountRead>>>,
    latest: Mutex<[u8; 32]>,
    slot: u64,
    nonce: Pubkey,
    /// the reads of the nonce account so far, and what it reads as from the n-th on
    nonce_reads: AtomicUsize,
    later: Mutex<Option<(usize, ReadResult)>>,
    failing: Mutex<Option<String>>,
    calls: AtomicUsize,
}

const CURRENT: [u8; 32] = [0x5Au8; 32];

impl FakeChain {
    /// A healthy chain for `w`: the nonce account of the hot key holding `CURRENT`, pump's
    /// Global, the test coin with an open curve, the rent sysvar.
    fn healthy(w: &World) -> FakeChain {
        let c = coin();
        let mut accounts = BTreeMap::new();
        accounts.insert(w.nonce, AccountRead { owner: wire::SYSTEM, data: nonce_bytes(&w.hot.pubkey(), &CURRENT) });
        accounts.insert(wire::PUMP_GLOBAL, AccountRead { owner: wire::PUMP, data: global_bytes(&c.global) });
        accounts.insert(c.curve.mint, AccountRead { owner: c.curve.mint_owner, data: vec![0u8; 82] });
        accounts.insert(wire::bonding_curve(&c.curve.mint), AccountRead { owner: wire::PUMP, data: curve_bytes(&c.curve, false) });
        let mut rent = vec![0u8; 17];
        rent[0..8].copy_from_slice(&3_480u64.to_le_bytes());
        rent[8..16].copy_from_slice(&2.0f64.to_le_bytes());
        rent[16] = 50;
        accounts.insert(crate::runtime::SYSVAR_RENT, AccountRead { owner: pk(0), data: rent });
        FakeChain { accounts: Mutex::new(accounts), at: Mutex::new(BTreeMap::new()), latest: Mutex::new([0x77u8; 32]), slot: SLOT, nonce: w.nonce, nonce_reads: AtomicUsize::new(0), later: Mutex::new(None), failing: Mutex::new(None), calls: AtomicUsize::new(0) }
    }

    fn set(&self, pk: Pubkey, f: impl FnOnce(&mut AccountRead)) {
        f(self.accounts.lock().unwrap().get_mut(&pk).expect("an account of the fixture"));
    }
}

impl ChainReads for FakeChain {
    async fn account(&self, pubkey: &Pubkey, commitment: &'static str) -> Result<Option<AccountRead>, String> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        if let Some(e) = self.failing.lock().unwrap().clone() {
            return Err(e);
        }
        if *pubkey == self.nonce {
            let n = self.nonce_reads.fetch_add(1, Ordering::Relaxed);
            if let Some((from, what)) = self.later.lock().unwrap().as_ref() {
                if n >= *from {
                    return what.clone();
                }
            }
        }
        if let Some(over) = self.at.lock().unwrap().get(&(*pubkey, commitment)) {
            return Ok(over.clone());
        }
        Ok(self.accounts.lock().unwrap().get(pubkey).cloned())
    }

    async fn latest_blockhash(&self) -> Result<[u8; 32], String> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        match self.failing.lock().unwrap().clone() {
            Some(e) => Err(e),
            None => Ok(*self.latest.lock().unwrap()),
        }
    }

    async fn slot(&self) -> Result<u64, String> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(self.slot)
    }
}

/// The lanes of a round against `relay`: three lanes of the live config under their own names —
/// a Sender lane (two paths), the Jito bundle lane, the plain RPC lane with its key in the URL.
fn round_lanes(relay: &Loopback) -> Vec<LaneCfg> {
    vec![
        LaneCfg { rate_limit_tps: Some(50), ..http_lane("helius_sender_fra", &relay.url("/fast"), RpcWire::SendTransaction, None) },
        LaneCfg { rate_limit_tps: Some(50), ..http_lane("jito_fra/bundle", &relay.url("/api/v1/bundles"), RpcWire::SendBundle, None) },
        LaneCfg { rate_limit_tps: Some(50), ..http_lane("helius_rpc", &relay.url("/"), RpcWire::SendTransaction, Some("helius-ROUND-key-42")) },
    ]
}

fn args(w: &World, yes: bool) -> ProbeArgs {
    ProbeArgs { mint: curve_ctx_dvl2().mint, nonce_account: None, lanes: Vec::new(), envelopes: vec![ProbeEnvelope::Legacy, ProbeEnvelope::V1], out: w.dir.join("out_probe"), yes }
}

/// One round: the outcome and every line it said.
fn round(w: &World, lanes: Vec<LaneCfg>, a: &ProbeArgs, chain: &FakeChain) -> (ProbeOutcome, Vec<String>) {
    let inputs = ProbeInputs {
        config_path: Path::new("bot/config.live_tiers.json"),
        cfg: &w.cfg,
        engine: &w.engine,
        burst: Some(&w.plan),
        hot: &w.hot,
        lanes,
        helius_key: "helius-ROUND-key-42",
        args: a,
        stamp: STAMP.to_string(),
        settle: Duration::ZERO,
    };
    let mut lines: Vec<String> = Vec::new();
    let outcome = block_on(run(&inputs, chain, &mut |l: &str| lines.push(l.to_string())));
    (outcome, lines)
}

fn accept_all() -> Loopback {
    Loopback::start(|n, _| (200, format!(r#"{{"jsonrpc":"2.0","id":1,"result":"accepted-{n}"}}"#)))
}

/// The transaction a loopback relay received in a JSON-RPC body (`sendTransaction` or `sendBundle`).
fn tx_of(hit: &Hit) -> VersionedTransaction {
    use base64::Engine as _;
    let v: serde_json::Value = serde_json::from_str(&hit.body).unwrap();
    let b64 = v["params"][0].as_str().or_else(|| v["params"][0][0].as_str()).expect("a base64 transaction");
    decode(&base64::engine::general_purpose::STANDARD.decode(b64).unwrap())
}

/// Without `--yes`: the reads, every check and the plan — and not one byte to a relay, no file.
/// A KILL file in the config's out_dir does not stop the probe, which says so.
#[test]
fn a_dry_run_checks_everything_and_sends_nothing() {
    let w = world("dry");
    std::fs::create_dir_all(&w.cfg.paths.out_dir).unwrap();
    std::fs::write(w.cfg.paths.out_dir.join("KILL"), "drain: signal\n").unwrap();
    let relay = accept_all();
    let chain = FakeChain::healthy(&w);
    let (o, lines) = round(&w, round_lanes(&relay), &args(&w, false), &chain);
    let text = lines.join("\n");
    assert_eq!((o.code, o.refusal.is_none(), o.rows.len(), o.copies_built), (EXIT_OK, true, 0, 12), "{text}");
    for check in ["check 1 ok", "check 2 ok", "check 3 ok", "check 4 ok", "check 5 ok", "DRY RUN", "dry run: nothing is sent"] {
        assert!(text.contains(check), "{check}: {text}");
    }
    assert!(text.contains("brake file") && text.contains("drain: signal") && text.contains("the probe is not a run"), "{text}");
    assert!(text.contains("plan: 3 lanes × 2 envelope(s) × 2 copies = 12 copies"), "{text}");
    assert!(text.contains("lane jito_fra/bundle [sendBundle]") && text.contains("sender_max_leader") && text.contains("legacy 1097 B, v1 1071 B"), "{text}");
    assert_eq!(relay.conns.load(Ordering::Relaxed), 0, "a dry run opens no connection to a relay");
    assert!(!args(&w, false).out.exists(), "a dry run writes no file");
    assert!(!text.contains("helius-ROUND-key-42"), "no line carries a key");
    assert_eq!(chain.calls.load(Ordering::Relaxed), 9, "nine reads: the nonce at three commitments, the blockhash, the slot, Global, the mint, the curve, rent");
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// With `--yes`: every copy the relays received is a probe copy on its own value, the rows and
/// the two other files are written, and the round ends 0.
#[test]
fn a_round_sends_only_probe_copies_and_writes_its_rows() {
    let w = world("send");
    let relay = accept_all();
    let chain = FakeChain::healthy(&w);
    let a = args(&w, true);
    let (o, lines) = round(&w, round_lanes(&relay), &a, &chain);
    let text = lines.join("\n");
    assert_eq!((o.code, o.rows.len(), o.copies_built), (EXIT_OK, 12, 12), "{text}");
    assert!(text.contains("check 6 ok") && text.contains("12 accepted, 0 refused after parse, 0 failed"), "{text}");
    // what left: twelve transactions, each a durable-nonce copy on one of the round's probe values
    let values: Vec<[u8; 32]> = (0..12).map(|k| probe_value(&w.nonce, &CURRENT, STAMP, k)).collect();
    let hits = relay.hits();
    assert_eq!(hits.len(), 12);
    let executor = w.cfg.executor_program_id().unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for h in &hits {
        let tx = tx_of(h);
        let hash: [u8; 32] = tx.message.recent_blockhash().as_ref().try_into().unwrap();
        assert!(values.contains(&hash) && hash != CURRENT, "a copy left on a value that is not the round's");
        assert!(seen.insert(hash), "two copies on one value");
        assert_eq!(tx.message.instructions()[0].data, vec![4, 0, 0, 0]);
        assert_eq!(guard_deadline(&tx, &executor), SLOT - PROBE_DEADLINE_PAST_SLOTS);
    }
    // lane by lane, one copy at a time: Sender, the bundle lane, the plain lane with its key
    assert!(hits[..4].iter().all(|h| h.target == "/fast") && hits[4..8].iter().all(|h| h.target == "/api/v1/bundles") && hits[8..].iter().all(|h| h.target == "/?api-key=helius-ROUND-key-42"));
    assert_eq!(relay.conns.load(Ordering::Relaxed), 3, "one connection per lane, reused by its four copies");
    // the files
    let rows_file = a.out.join(format!("probe_{STAMP}.jsonl"));
    let rows: Vec<serde_json::Value> = std::fs::read_to_string(&rows_file).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(rows.len(), 12);
    assert!(rows.iter().all(|r| r["outcome"] == "accepted" && r["status"] == 200 && r["body"].as_str().unwrap().contains("accepted-")));
    assert_eq!((rows[0]["lane"].as_str(), rows[0]["envelope"].as_str(), rows[0]["cold"].as_bool(), rows[2]["envelope"].as_str()), (Some("helius_sender_fra"), Some("legacy"), Some(true), Some("v1")));
    assert_eq!(rows[5]["cold"], false);
    let summary: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(a.out.join(format!("summary_{STAMP}.json"))).unwrap()).unwrap();
    assert_eq!((summary["exit_code"].as_u64(), summary["copies_sent"].as_u64(), summary["nonce_after"].as_str(), summary["outcomes"]["accepted"].as_u64()), (Some(0), Some(12), Some("unchanged"), Some(12)));
    assert_eq!(summary["guard_deadline_slot"], SLOT - PROBE_DEADLINE_PAST_SLOTS);
    assert_eq!(summary["lanes"][1]["v1"], serde_json::json!(["accepted", "accepted"]));
    let suggested: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(a.out.join("accepts_v1.suggested.json")).unwrap()).unwrap();
    assert_eq!(suggested["relays"]["helius_sender_fra"]["accepts_v1"], true);
    assert_eq!(suggested["relays"]["jito_fra"]["accepts_v1"], true, "the only lane of jito_fra in this round's config is the bundle lane");
    assert!(suggested["relays"]["helius_rpc"]["accepts_v1_source"].as_str().unwrap().contains(STAMP));
    assert_eq!(o.verdicts.len(), 3);
    assert_eq!(o.files.len(), 3);
    for f in &o.files {
        let content = std::fs::read_to_string(f).unwrap();
        assert!(!content.contains("helius-ROUND-key-42"), "{} carries the key", f.display());
    }
    assert!(!text.contains("helius-ROUND-key-42"));
    // the probe held the run's lock for the round and let it go: a run can take it now
    assert!(w.cfg.paths.out_dir.join(crate::config::OUT_DIR_LOCK_FILE).exists());
    assert_eq!(chain.calls.load(Ordering::Relaxed), 11, "nine reads before, two after");
    // `--lanes`: one lane only — and the relay with a lane left out is not cleared … here every
    // relay has one lane, so the two that were not probed are simply not cleared
    let mut one = args(&w, true);
    one.lanes = vec!["jito_fra/bundle".into()];
    one.envelopes = vec![ProbeEnvelope::V1, ProbeEnvelope::V1];
    one.out = w.dir.join("out_one");
    let (o, lines) = round(&w, round_lanes(&relay), &one, &FakeChain::healthy(&w));
    assert_eq!((o.code, o.rows.len()), (EXIT_OK, 2), "{}", lines.join("\n"));
    assert!(o.rows.iter().all(|r| r.lane == "jito_fra/bundle" && r.envelope == ProbeEnvelope::V1));
    assert!(o.verdicts.values().all(|v| !v.accepts_v1), "legacy was not sent: nothing is cleared — {:?}", o.verdicts);
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// A lane the relay turns away ends the round 1 — with every row written; a refusal that names
/// the blockhash is not a failure.
#[test]
fn a_failed_lane_ends_the_round_1_and_a_parse_refusal_does_not() {
    let w = world("fail");
    let relay = Loopback::start(|_, hit| match hit.target.as_str() {
        "/api/v1/bundles" => (401, r#"{"error":"unauthorized"}"#.to_string()),
        "/fast" => (200, r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32002,"message":"Transaction simulation failed: Blockhash not found"}}"#.to_string()),
        _ => (200, r#"{"jsonrpc":"2.0","id":1,"result":"sig"}"#.to_string()),
    });
    let a = args(&w, true);
    let (o, lines) = round(&w, round_lanes(&relay), &a, &FakeChain::healthy(&w));
    let text = lines.join("\n");
    assert_eq!(o.code, EXIT_LANE_FAILED, "{text}");
    assert!(text.contains("4 accepted, 4 refused after parse, 4 failed") && text.contains("lanes with a failed copy: jito_fra/bundle"), "{text}");
    assert_eq!(std::fs::read_to_string(a.out.join(format!("probe_{STAMP}.jsonl"))).unwrap().lines().count(), 12);
    assert!(o.verdicts["helius_sender_fra"].accepts_v1, "refused after parse in both envelopes clears the relay's front door");
    assert!(!o.verdicts["jito_fra"].accepts_v1);
    // only the parse refusals: 0
    let relay = Loopback::start(|_, _| (200, r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32002,"message":"Blockhash not found"}}"#.to_string()));
    let mut a2 = args(&w, true);
    a2.out = w.dir.join("out_2");
    let (o, _) = round(&w, round_lanes(&relay), &a2, &FakeChain::healthy(&w));
    assert_eq!((o.code, o.rows.iter().filter(|r| r.outcome == RowOutcome::RefusedAfterParse).count()), (EXIT_OK, 12));
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// Every refusal is exit 3 with nothing sent: no connection to a relay, no row, no file.
#[test]
fn every_refusal_is_exit_3_with_nothing_sent() {
    let relay = accept_all();
    let refused = |w: &World, a: &ProbeArgs, chain: &FakeChain, what: &str| -> ProbeRefusal {
        let (o, lines) = round(w, round_lanes(&relay), a, chain);
        let text = lines.join("\n");
        assert_eq!(o.code, EXIT_REFUSED, "{what}: {text}");
        assert!(o.rows.is_empty() && o.files.is_empty(), "{what}");
        assert!(text.contains("REFUSED, nothing sent"), "{what}: {text}");
        assert!(!a.out.exists(), "{what}: a refused round writes no file");
        assert_eq!(relay.conns.load(Ordering::Relaxed), 0, "{what}: a refused round opens no connection to a relay");
        o.refusal.expect("a refusal")
    };
    let w = world("refusals");
    let a = args(&w, true);
    // a probe value equal to a value read from the chain — here the latest blockhash
    let chain = FakeChain::healthy(&w);
    *chain.latest.lock().unwrap() = probe_value(&w.nonce, &CURRENT, STAMP, 5);
    assert_eq!(refused(&w, &a, &chain, "value"), ProbeRefusal::ProbeValueIsCurrent { which: "the latest blockhash" });
    // the nonce account is missing — everywhere, and at finalized only (created seconds ago)
    let chain = FakeChain::healthy(&w);
    chain.accounts.lock().unwrap().remove(&w.nonce);
    assert_eq!(refused(&w, &a, &chain, "missing"), ProbeRefusal::NonceAccountMissing { commitment: "processed" });
    let chain = FakeChain::healthy(&w);
    chain.at.lock().unwrap().insert((w.nonce, "finalized"), None);
    assert_eq!(refused(&w, &a, &chain, "missing at finalized"), ProbeRefusal::NonceAccountMissing { commitment: "finalized" });
    // another authority
    let chain = FakeChain::healthy(&w);
    chain.set(w.nonce, |acc| acc.data = nonce_bytes(&pk(0x99), &CURRENT));
    assert_eq!(refused(&w, &a, &chain, "authority"), ProbeRefusal::WrongAuthority { commitment: "processed", have: pk(0x99), want: w.hot.pubkey() });
    // not a nonce account: owned by another program
    let chain = FakeChain::healthy(&w);
    chain.set(w.nonce, |acc| acc.owner = wire::TOKEN);
    assert!(matches!(refused(&w, &a, &chain, "owner"), ProbeRefusal::NotANonceAccount { .. }));
    // advanced seconds ago: finalized still shows the value before
    let chain = FakeChain::healthy(&w);
    chain.at.lock().unwrap().insert((w.nonce, "finalized"), Some(AccountRead { owner: wire::SYSTEM, data: nonce_bytes(&w.hot.pubkey(), &[0x11u8; 32]) }));
    assert_eq!(refused(&w, &a, &chain, "in motion"), ProbeRefusal::NonceInMotion);
    // not in the pool: refused before a single read
    let chain = FakeChain::healthy(&w);
    let mut other = args(&w, true);
    other.nonce_account = Some(pk(0x53));
    assert_eq!(refused(&w, &other, &chain, "pool"), ProbeRefusal::NotInPool { account: pk(0x53) });
    assert_eq!(chain.calls.load(Ordering::Relaxed), 0, "no read is made for an account outside the pool");
    // the second account of the pool is taken when asked for (it does not exist on this chain)
    let mut second = args(&w, true);
    second.nonce_account = Some(pk(0x52));
    assert_eq!(refused(&w, &second, &FakeChain::healthy(&w), "second"), ProbeRefusal::NonceAccountMissing { commitment: "processed" });
    // a read that fails: the check cannot be made
    let chain = FakeChain::healthy(&w);
    *chain.failing.lock().unwrap() = Some("getAccountInfo: timed out".into());
    assert!(matches!(refused(&w, &a, &chain, "read"), ProbeRefusal::CheckFailed(e) if e.contains("timed out")));
    // the coin: a completed curve, no curve at all, a mint that is no token
    let c = coin();
    let chain = FakeChain::healthy(&w);
    chain.set(wire::bonding_curve(&c.curve.mint), |acc| acc.data = curve_bytes(&c.curve, true));
    assert!(matches!(refused(&w, &a, &chain, "complete"), ProbeRefusal::MintNotUsable(e) if e.contains("completed")));
    let chain = FakeChain::healthy(&w);
    chain.accounts.lock().unwrap().remove(&wire::bonding_curve(&c.curve.mint));
    assert!(matches!(refused(&w, &a, &chain, "no curve"), ProbeRefusal::MintNotUsable(_)));
    let chain = FakeChain::healthy(&w);
    chain.set(c.curve.mint, |acc| acc.owner = wire::SYSTEM);
    assert!(matches!(refused(&w, &a, &chain, "mint owner"), ProbeRefusal::MintNotUsable(_)));
    // a shadow config, an incomplete live config, an engine that does not allow a live buy
    let mut shadow = world("refusals-shadow");
    shadow.cfg.mode.shadow = true;
    assert!(matches!(refused(&shadow, &args(&shadow, true), &FakeChain::healthy(&shadow), "shadow"), ProbeRefusal::NotLive(e) if e.contains("mode.shadow")));
    let mut no_pool = world("refusals-pool");
    no_pool.cfg.keys.nonce_pool.clear();
    assert!(matches!(refused(&no_pool, &args(&no_pool, true), &FakeChain::healthy(&no_pool), "pool empty"), ProbeRefusal::NotLive(_)));
    let mut no_keys = world("refusals-engine");
    no_keys.engine.keys_missing.push("landing.cu_limit_buy".into());
    assert!(matches!(refused(&no_keys, &args(&no_keys, true), &FakeChain::healthy(&no_keys), "engine"), ProbeRefusal::NotLive(e) if e.contains("keys missing")));
    // v1 alone on an engine without the loaded-data key: nothing is left to send
    let mut no_v1 = world("refusals-v1");
    no_v1.engine.landing.loaded_data_limit_buy = None;
    let mut only_v1 = args(&no_v1, true);
    only_v1.envelopes = vec![ProbeEnvelope::V1];
    assert!(matches!(refused(&no_v1, &only_v1, &FakeChain::healthy(&no_v1), "v1"), ProbeRefusal::NothingToProbe(_)));
    for d in [&w.dir, &shadow.dir, &no_pool.dir, &no_keys.dir, &no_v1.dir] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// A bot running on the config's out_dir — its run lock is held, or its metrics socket answers —
/// refuses the probe before any read; a lane name the config does not have is a usage error.
#[test]
fn a_running_bot_refuses_the_probe_and_an_unknown_lane_is_a_usage_error() {
    use std::os::unix::io::AsRawFd;
    let relay = accept_all();
    let w = world("running");
    std::fs::create_dir_all(&w.cfg.paths.out_dir).unwrap();
    // the run's lock, held as `hft-bot run` holds it (another open file description)
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(w.cfg.paths.out_dir.join(crate::config::OUT_DIR_LOCK_FILE)).unwrap();
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
    for yes in [false, true] {
        let chain = FakeChain::healthy(&w);
        let (o, lines) = round(&w, round_lanes(&relay), &args(&w, yes), &chain);
        assert_eq!(o.code, EXIT_REFUSED, "{}", lines.join("\n"));
        assert!(matches!(o.refusal, Some(ProbeRefusal::BotRunning { ref how }) if how.contains(".hft-bot.lock")), "{:?}", o.refusal);
        assert_eq!(chain.calls.load(Ordering::Relaxed), 0, "refused before any read");
    }
    drop(lock);
    // the lock is free but something answers on the metrics socket
    let listener = std::os::unix::net::UnixListener::bind(w.cfg.paths.out_dir.join(crate::config::METRICS_SOCKET_FILE)).unwrap();
    let (o, _) = round(&w, round_lanes(&relay), &args(&w, true), &FakeChain::healthy(&w));
    assert!(matches!(o.refusal, Some(ProbeRefusal::BotRunning { ref how }) if how.contains("socket")), "{:?}", o.refusal);
    assert_eq!(o.code, EXIT_REFUSED);
    drop(listener);
    // a socket file nobody listens on (a run that ended) refuses the connect: the probe goes on
    let (o, lines) = round(&w, round_lanes(&relay), &args(&w, false), &FakeChain::healthy(&w));
    assert_eq!(o.code, EXIT_OK, "{}", lines.join("\n"));
    assert_eq!(relay.conns.load(Ordering::Relaxed), 0);
    // a lane name that is not the config's: exit 2, the lanes named, nothing sent
    let mut bad = args(&w, true);
    bad.lanes = vec!["helius_sender_fra".into(), "jito_fra_bundle".into()];
    let (o, lines) = round(&w, round_lanes(&relay), &bad, &FakeChain::healthy(&w));
    assert_eq!((o.code, o.rows.len()), (EXIT_USAGE, 0));
    assert!(lines.join("\n").contains("--lanes jito_fra_bundle: not a lane of this config; its lanes are helius_sender_fra, jito_fra/bundle, helius_rpc"), "{}", lines.join("\n"));
    assert_eq!(relay.conns.load(Ordering::Relaxed), 0);
    let _ = std::fs::remove_dir_all(&w.dir);
}

/// Check 6: a nonce account that holds another value after the round — or cannot be read — is
/// exit 4, loud, with the rows written and no accepts_v1 suggestion.
#[test]
fn a_nonce_that_moved_during_the_round_is_exit_4() {
    let w = world("moved");
    let relay = accept_all();
    // the fourth read of the nonce account (the first after the round) shows another value
    let chain = FakeChain::healthy(&w);
    *chain.later.lock().unwrap() = Some((3, Ok(Some(AccountRead { owner: wire::SYSTEM, data: nonce_bytes(&w.hot.pubkey(), &[0x6Bu8; 32]) }))));
    let a = args(&w, true);
    let (o, lines) = round(&w, round_lanes(&relay), &a, &chain);
    let text = lines.join("\n");
    assert_eq!((o.code, o.rows.len()), (EXIT_NONCE_MOVED, 12), "{text}");
    assert!(text.contains("ALARM") && text.contains("MOVED") && text.contains(&w.nonce.to_string()), "{text}");
    assert_eq!(std::fs::read_to_string(a.out.join(format!("probe_{STAMP}.jsonl"))).unwrap().lines().count(), 12, "the rows are the evidence: written");
    assert!(!a.out.join("accepts_v1.suggested.json").exists() && o.verdicts.is_empty(), "no suggestion from a round that ended in the alarm");
    let summary: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(a.out.join(format!("summary_{STAMP}.json"))).unwrap()).unwrap();
    assert_eq!(summary["exit_code"], 4);
    assert!(summary["nonce_after"].as_str().unwrap().contains("MOVED"));
    // the account is gone after the round
    let chain = FakeChain::healthy(&w);
    *chain.later.lock().unwrap() = Some((3, Ok(None)));
    let mut a2 = args(&w, true);
    a2.out = w.dir.join("out_gone");
    let (o, lines) = round(&w, round_lanes(&relay), &a2, &chain);
    assert_eq!(o.code, EXIT_NONCE_MOVED);
    assert!(lines.join("\n").contains("CHANGED"));
    // the after-read fails three times: unknown is not ok
    let chain = FakeChain::healthy(&w);
    *chain.later.lock().unwrap() = Some((3, Err("getAccountInfo: connection reset".into())));
    let mut a3 = args(&w, true);
    a3.out = w.dir.join("out_unknown");
    let (o, lines) = round(&w, round_lanes(&relay), &a3, &chain);
    assert_eq!(o.code, EXIT_NONCE_MOVED);
    assert!(lines.join("\n").contains("UNKNOWN"), "{}", lines.join("\n"));
    assert_eq!(chain.nonce_reads.load(Ordering::Relaxed), 3 + 6, "three tries of the two after-reads");
    // one failed read, then the value is there again: no alarm
    struct Flaky(FakeChain, AtomicUsize);
    impl ChainReads for Flaky {
        async fn account(&self, pubkey: &Pubkey, commitment: &'static str) -> Result<Option<AccountRead>, String> {
            if *pubkey == self.0.nonce && self.1.fetch_add(1, Ordering::Relaxed) == 3 {
                return Err("getAccountInfo: one timeout".into());
            }
            self.0.account(pubkey, commitment).await
        }
        async fn latest_blockhash(&self) -> Result<[u8; 32], String> {
            self.0.latest_blockhash().await
        }
        async fn slot(&self) -> Result<u64, String> {
            self.0.slot().await
        }
    }
    let flaky = Flaky(FakeChain::healthy(&w), AtomicUsize::new(0));
    let mut a4 = args(&w, true);
    a4.out = w.dir.join("out_flaky");
    let inputs = ProbeInputs { config_path: Path::new("c.json"), cfg: &w.cfg, engine: &w.engine, burst: Some(&w.plan), hot: &w.hot, lanes: round_lanes(&relay), helius_key: "helius-ROUND-key-42", args: &a4, stamp: STAMP.to_string(), settle: Duration::ZERO };
    let o = block_on(run(&inputs, &flaky, &mut |_: &str| {}));
    assert_eq!(o.code, EXIT_OK, "a read that failed once is read again");
    let _ = std::fs::remove_dir_all(&w.dir);
}

// ------------------------------------------------------------------ the RPC reader, against a loopback

/// The probe's own reader against a local JSON-RPC server: the three reads, their parameters, an
/// absent account, an RPC error and a dead endpoint — and no error text carries the key.
#[test]
fn the_rpc_reader_reads_parses_and_never_leaks_the_key() {
    use base64::Engine as _;
    let key = "helius-READER-key-13579";
    let account = pk(0x21);
    let data = nonce_bytes(&pk(0x22), &[0x23u8; 32]);
    let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
    let blockhash = bs58::encode([0x24u8; 32]).into_string();
    let rpc = Loopback::start(move |_, hit| {
        let v: serde_json::Value = serde_json::from_str(&hit.body).unwrap();
        let reply = match v["method"].as_str().unwrap() {
            "getSlot" => serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": 452_000_123u64}),
            "getLatestBlockhash" => serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": {"context": {"slot": 1}, "value": {"blockhash": blockhash, "lastValidBlockHeight": 9}}}),
            "getAccountInfo" if v["params"][1]["commitment"] == "finalized" => serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": {"context": {"slot": 1}, "value": null}}),
            "getAccountInfo" if v["params"][1]["commitment"] == "confirmed" => serde_json::json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32005, "message": format!("node is behind; request was {}", hit.target)}}),
            "getAccountInfo" => serde_json::json!({"jsonrpc": "2.0", "id": 1, "result": {"context": {"slot": 1}, "value": {"owner": wire::SYSTEM.to_string(), "lamports": 1_447_680, "data": [b64, "base64"], "executable": false}}}),
            other => panic!("the reader posted {other}"),
        };
        (200, reply.to_string())
    });
    let reads = RpcReads::new(&rpc.url(""), &ApiKey::test_key(key)).unwrap();
    let (slot, hash, found, absent, err) = block_on(async { (reads.slot().await, reads.latest_blockhash().await, reads.account(&account, "processed").await, reads.account(&account, "finalized").await, reads.account(&account, "confirmed").await) });
    assert_eq!(slot, Ok(452_000_123));
    assert_eq!(hash, Ok([0x24u8; 32]));
    assert_eq!(found, Ok(Some(AccountRead { owner: wire::SYSTEM, data: data.clone() })));
    assert_eq!(absent, Ok(None));
    let err = err.unwrap_err();
    assert!(err.contains("getAccountInfo") && err.contains("node is behind") && !err.contains(key), "{err}");
    assert_eq!(reads.calls(), 5);
    let hits = rpc.hits();
    assert!(hits.iter().all(|h| h.target == format!("/?api-key={key}")), "the key travels in the URL, as on every Helius read");
    let methods: Vec<String> = hits.iter().map(|h| serde_json::from_str::<serde_json::Value>(&h.body).unwrap()["method"].as_str().unwrap().to_string()).collect();
    assert!(methods.iter().all(|m| ["getSlot", "getLatestBlockhash", "getAccountInfo"].contains(&m.as_str())), "reads only: {methods:?}");
    let first_account: serde_json::Value = serde_json::from_str(&hits[2].body).unwrap();
    assert_eq!(first_account["params"], serde_json::json!([account.to_string(), {"encoding": "base64", "commitment": "processed"}]));
    // the read as the probe judges it: a nonce account of another authority
    assert_eq!(nonce_value_of(&NonceRead { commitment: "processed", account: found.unwrap() }, &pk(0x22)), Ok([0x23u8; 32]));
    // a dead endpoint: an error, and its text names no key
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap()
    };
    let dead = RpcReads::new(&format!("http://{closed}"), &ApiKey::test_key(key)).unwrap();
    let e = block_on(dead.slot()).unwrap_err();
    assert!(e.starts_with("getSlot") && !e.contains(key) && !e.contains("api-key"), "{e}");
}
