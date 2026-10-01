//! The acceptance test of step 1b (bot/SPEC.md §10.5 `templates_equal_harness_vectors`):
//! every vector of `program/svm-tests/results/template_vectors.json` — built by the harness
//! with fixed inputs, executed and landed in LiteSVM against the real pump.fun / PumpSwap
//! binaries — is rebuilt here with the bot's builders from the vector's own inputs, and the
//! unsigned message bytes must be EQUAL, byte for byte, as must the `index_map`.
//!
//! Extra strictness beyond the spec's minimum: the message's account flags, every
//! instruction's data by role, and (legacy envelopes) the full signed wire bytes — the shadow
//! key is the harness's deterministic `[0xA0; 32]`, so signatures are reproducible.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use base64::Engine as _;
use hft_bot::coin_addrs::CoinAddrs;
use hft_bot::landing::shadow_keypair;
use hft_bot::templates::{
    build_amm_sell, build_buy, build_reclaim, build_sell, build_sweep, price_amm_sell, price_buy, price_sell, AmmSellParams,
    Budget, BuyParams, CurveCtx, GuardArgs, IndexMap, PoolCtx, PoolPolicy, Recipients, Role, SellAllowance, SellKind,
    SellParams, Signing, Template, Tip, TrackedAccounts, TriggerBuy, V1Config,
};
use hft_bot::types::{EnvelopeKind, Lifetime, NonceLease};
use hft_bot::wire::{
    self,
    layout::{BondingCurve, Fees, Global, GlobalConfig},
};
use serde_json::Value;
use solana_pubkey::Pubkey;
use solana_signer::Signer;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().expect("HFT_system").to_path_buf()
}

fn hex_decode(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn pk(v: &Value) -> Pubkey {
    wire::parse_pubkey(v.as_str().expect("pubkey string")).expect("base58")
}

fn u64_of(v: &Value) -> u64 {
    v.as_u64().expect("u64")
}

/// One fixture file: role → (pubkey, owner, lamports, data).
struct Fixture {
    json: Value,
    accounts: BTreeMap<String, (Pubkey, Pubkey, u64, Vec<u8>)>,
}

impl Fixture {
    fn load(name: &str) -> Self {
        let path = root().join("program/fixtures").join(name);
        let json: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).expect("fixture json");
        let mut accounts = BTreeMap::new();
        for (role, rec) in json["accounts"].as_object().expect("accounts") {
            if rec["absent"].as_bool().unwrap_or(false) {
                accounts.insert(role.clone(), (pk(&rec["pubkey"]), wire::SYSTEM, 0, Vec::new()));
                continue;
            }
            let data = match rec["data_base64"].as_str() {
                Some(s) if !s.is_empty() => base64::engine::general_purpose::STANDARD.decode(s).expect("base64"),
                _ => Vec::new(),
            };
            accounts.insert(role.clone(), (pk(&rec["pubkey"]), pk(&rec["owner"]), rec["lamports"].as_u64().unwrap_or(0), data));
        }
        Self { json, accounts }
    }

    fn acct(&self, role: &str) -> &(Pubkey, Pubkey, u64, Vec<u8>) {
        self.accounts.get(role).unwrap_or_else(|| panic!("no fixture account {role}"))
    }
}

fn hex32(v: &Value) -> [u8; 32] {
    let b = hex_decode(v.as_str().expect("hex"));
    b.try_into().expect("32 bytes")
}

fn index_map_of(v: &Value) -> Vec<(String, u8)> {
    v.as_array().expect("index_map").iter().map(|e| (e[0].as_str().unwrap().to_string(), e[1].as_u64().unwrap() as u8)).collect()
}

fn roles_of(m: &IndexMap) -> Vec<(String, u8)> {
    m.roles.iter().map(|(r, i)| (serde_json::to_value(r).unwrap().as_str().unwrap().to_string(), *i)).collect()
}

fn signing(hot: &solana_keypair::Keypair) -> Signing<'_> {
    Signing { hot, executor: Pubkey::new_from_array([0xE1; 32]), intent_id: 1, provisional: true, shadow: true }
}

fn budget(inputs: &Value) -> Budget {
    Budget { cu_limit: u64_of(&inputs["cu_limit"]) as u32, priority_fee_lamports: inputs["priority_fee_lamports"].as_u64().unwrap_or(0) }
}

fn tip(inputs: &Value) -> Tip {
    Tip { account: pk(&inputs["tip_account"]), lamports: u64_of(&inputs["tip_lamports"]) }
}

/// The vectors' hot key and its nonce lease (`nonce0`, value `[0x11; 32]`).
fn hot_and_nonce(inputs: &Value) -> (solana_keypair::Keypair, NonceLease) {
    let hot = shadow_keypair(&[0xA0; 32]);
    let lease = NonceLease { account: wire::nonce_address(&hot.pubkey(), 0).unwrap(), value: hex32(&inputs["nonce_value_hex"]), synthetic: true };
    assert_eq!(lease.account, pk(&inputs["nonce_account"]), "the vectors' nonce is create_with_seed(hot, \"nonce0\", System)");
    (hot, lease)
}

struct Rebuilt {
    unsigned: Vec<u8>,
    wire: Vec<u8>,
    map: IndexMap,
    accounts: Vec<(Pubkey, bool, bool)>,
    data_by_role: Vec<(Role, Vec<u8>)>,
}

fn rebuilt(b: &hft_bot::templates::Built) -> Rebuilt {
    Rebuilt { unsigned: b.unsigned.clone(), wire: b.wire.clone(), map: b.record.map.clone(), accounts: b.record.accounts.clone(), data_by_role: b.record.data_by_role.clone() }
}

fn rebuild_buy(v: &Value, f: &Fixture) -> Rebuilt {
    let inputs = &v["inputs"];
    let (hot, lease) = hot_and_nonce(inputs);
    let mint = pk(&inputs["mint"]);
    let (mint_key, mint_owner, _, _) = f.acct("mint");
    assert_eq!(*mint_key, mint);
    assert_eq!(mint_owner.to_string(), inputs["token_program"].as_str().unwrap(), "token program = the mint's owner");
    let curve = BondingCurve::decode(&f.acct("bonding_curve").3).expect("curve");
    let ctx = CurveCtx::from_curve(mint, *mint_owner, &curve);
    let global = Global::decode(&f.acct("global").3).expect("global");
    let recipients = Recipients { fee_recipient: pk(&inputs["fee_recipient"]), buyback_fee_recipient: pk(&inputs["buyback_fee_recipient"]) };
    // the vectors' pricing: R0 = the fixture reserves, no trigger projected, allowance 0
    let fees = Fees { lp_bps: 0, protocol_bps: u64_of(&inputs["protocol_fee_bps"]), creator_bps: u64_of(&inputs["creator_fee_bps"]) };
    let r0 = (u64_of(&inputs["virtual_sol_reserves"]) as u128, u64_of(&inputs["virtual_token_reserves"]) as u128);
    let priced = price_buy(r0, TriggerBuy::None, u64_of(&inputs["sol_in"]), fees, None).expect("priced");
    assert_eq!(priced.min_tokens_out, u64_of(&inputs["min_tokens_out"]), "{}: the bot's quote is the harness's fill", v["name"]);
    assert_eq!(priced.t_quote as u64, u64_of(&v["expected"]["fill_tokens"]));
    let tracked_min = u64_of(&inputs["tracked_min"]);
    let guard = GuardArgs {
        tracked_min,
        tracked: if tracked_min > 0 {
            Some(TrackedAccounts { wallet: pk(&inputs["tracked_wallet"]), token_account: pk(&inputs["tracked_token_account"]) })
        } else {
            None
        },
    };
    let envelope = match v["envelope"].as_str().unwrap() {
        "legacy" => EnvelopeKind::Legacy,
        "v1" => EnvelopeKind::V1,
        other => panic!("envelope {other}"),
    };
    let seeds = BTreeSet::new();
    // step 3D: the coin's addresses come cached from the curve cache in the bot; here they are
    // derived once from the same ctx — the bytes must not move (the regression gate of D2)
    let addrs = CoinAddrs::derive(&ctx.mint, Some(ctx.mint_owner), &ctx.creator);
    let params = BuyParams {
        addrs: &addrs,
        uva: wire::user_volume_accumulator(&hot.pubkey()),
        sig: signing(&hot),
        envelope,
        lifetime: Lifetime::Nonce(lease),
        seed: inputs["seed"].as_str().unwrap().as_bytes().try_into().unwrap(),
        seeds_used: &seeds,
        bot_slot: u64_of(&v["slot"]),
        deadline_slot: u64_of(&inputs["deadline_slot"]),
        guard,
        curve: &ctx,
        global: &global,
        recipients,
        sol_in: u64_of(&inputs["sol_in"]),
        t_quote: priced.t_quote,
        min_tokens_out: priced.min_tokens_out,
        rent_lamports: u64_of(&inputs["rent_lamports"]),
        budget: budget(inputs),
        tip: tip(inputs),
        v1: V1Config { loaded_accounts_data_size_limit: inputs["loaded_accounts_data_size_limit"].as_u64().map(|x| x as u32) },
    };
    let b = build_buy(&params).expect("build_buy");
    assert_eq!(b.seeded.to_string(), inputs["seeded"].as_str().unwrap());
    assert_eq!(b.user_volume_accumulator.to_string(), inputs["user_volume_accumulator"].as_str().unwrap());
    rebuilt(&b.built)
}

fn rebuild_sell(v: &Value, f: &Fixture) -> Rebuilt {
    let inputs = &v["inputs"];
    let hot = shadow_keypair(&[0xA0; 32]);
    let mint = pk(&inputs["mint"]);
    let (_, mint_owner, _, _) = f.acct("mint");
    let curve = BondingCurve::decode(&f.acct("bonding_curve").3).expect("curve");
    let ctx = CurveCtx::from_curve(mint, *mint_owner, &curve);
    assert_eq!(ctx.is_cashback, inputs["cashback"].as_bool().unwrap(), "cashback from the curve @82");
    let global = Global::decode(&f.acct("global").3).expect("global");
    let seeded = wire::seeded(&hot.pubkey(), inputs["seed"].as_str().unwrap(), mint_owner).unwrap();
    assert_eq!(seeded.to_string(), inputs["seeded"].as_str().unwrap());
    let fallback = v["template"].as_str().unwrap() == "FALLBACK";
    let balance = u64_of(&inputs["balance"]);
    let kind = if fallback {
        SellKind::Fallback { amount: u64_of(&inputs["amount"]), confirmed_balance: balance }
    } else {
        SellKind::Program { keep: u64_of(&inputs["keep"]) }
    };
    // the bot's floor equals the harness's measured floor (allowance 0): net, minus the cashback
    let sold = if fallback { u64_of(&inputs["amount"]) } else { balance - u64_of(&inputs["keep"]) };
    let cashback_bps = inputs["event_cashback"]["bps"].as_u64().unwrap_or(0);
    let priced = price_sell(
        (u64_of(&inputs["virtual_sol_reserves"]) as u128, u64_of(&inputs["virtual_token_reserves"]) as u128),
        sold,
        u64_of(&inputs["protocol_fee_bps"]),
        u64_of(&inputs["creator_fee_bps"]),
        cashback_bps,
        SellAllowance { sell_slippage_bps: None, widen_bps: 0, cap_bps: 0, n6003: 0 },
    )
    .expect("priced");
    assert_eq!(priced.net, u64_of(&inputs["event_net"]), "{}: net == pump's event net", v["name"]);
    assert_eq!(priced.min_sol_out, u64_of(&inputs["min_sol_out"]), "{}: the floor pump accepted", v["name"]);
    let params = SellParams {
        sig: signing(&hot),
        lifetime: Lifetime::Blockhash(hex32(&inputs["recent_blockhash_hex"])),
        curve: &ctx,
        global: &global,
        recipients: Recipients { fee_recipient: pk(&inputs["fee_recipient"]), buyback_fee_recipient: pk(&inputs["buyback_fee_recipient"]) },
        seeded,
        kind,
        min_sol_out: priced.min_sol_out,
        budget: budget(inputs),
        tip: tip(inputs),
        // the vectors are the legacy form (step 3B: the v1 sell is a config choice, not a vector)
        envelope: EnvelopeKind::Legacy,
        v1: V1Config { loaded_accounts_data_size_limit: None },
    };
    rebuilt(&build_sell(&params).expect("build_sell"))
}

fn rebuild_amm(v: &Value, f: &Fixture) -> Rebuilt {
    let inputs = &v["inputs"];
    let hot = shadow_keypair(&[0xA0; 32]);
    let mint = pk(&inputs["mint"]);
    let (base_mint_key, base_mint_owner, _, _) = f.acct("base_mint");
    assert_eq!(*base_mint_key, mint);
    assert_eq!(base_mint_owner.to_string(), inputs["token_program"].as_str().unwrap());
    let (pool_key, _, _, pool_data) = f.acct("pool");
    assert_eq!(*pool_key, pk(&inputs["pool"]));
    assert_eq!(pool_data.len(), u64_of(&inputs["pool_data_len"]) as usize);
    let pool = PoolCtx::decode(*pool_key, pool_data, u64_of(&inputs["pool_base_reserve"]), u64_of(&inputs["pool_quote_reserve"])).expect("pool");
    assert_eq!(pool.needs_extend(), inputs["extend_account"].as_bool().unwrap());
    assert_eq!(pool.pool.has_coin_creator(), inputs["pool_v2_passed"].as_bool().unwrap());
    let config = GlobalConfig::decode(&f.acct("global_config").3).expect("global_config");
    let seeded = wire::seeded(&hot.pubkey(), inputs["seed"].as_str().unwrap(), base_mint_owner).unwrap();
    assert_eq!(seeded.to_string(), inputs["seeded"].as_str().unwrap());
    assert_eq!(wire::wsol_ata(&hot.pubkey()).to_string(), inputs["wsol_ata"].as_str().unwrap());
    // the 301-byte pool is the canonical one; the 245-byte fixture pool is index 1 (not canonical)
    let policy = if pool.is_canonical_for(&mint) { PoolPolicy::CanonicalOnly } else { PoolPolicy::AllowNonCanonical };
    if v["name"].as_str() == Some("amm_sell_keep0_hb7q") {
        assert_eq!(policy, PoolPolicy::CanonicalOnly);
        // and the bot's price on the fixture reserves is the harness's payout (tier 20/5/95)
        let priced = price_amm_sell(&pool, u64_of(&inputs["balance"]), Fees { lp_bps: 20, protocol_bps: 5, creator_bps: 95 }, SellAllowance {
            sell_slippage_bps: None,
            widen_bps: 0,
            cap_bps: 0,
            n6003: 0,
        })
        .expect("priced");
        assert_eq!(priced.min_quote_out, u64_of(&inputs["min_quote_out"]));
        assert_eq!(priced.net, u64_of(&v["expected"]["payout_lamports"]));
    }
    let params = AmmSellParams {
        sig: signing(&hot),
        lifetime: Lifetime::Blockhash(hex32(&inputs["recent_blockhash_hex"])),
        mint,
        mint_owner: *base_mint_owner,
        seeded,
        pool: &pool,
        config: &config,
        protocol_fee_recipient: pk(&inputs["fee_recipient"]),
        buyback_fee_recipient: pk(&inputs["buyback_fee_recipient"]),
        keep: u64_of(&inputs["keep"]),
        min_quote_out: u64_of(&inputs["min_quote_out"]),
        budget: budget(inputs),
        tip: tip(inputs),
        pool_policy: policy,
    };
    let b = build_amm_sell(&params).expect("build_amm_sell");
    assert_eq!(b.tx.message.instructions()[b.record.map.index_of(Role::SellKeepAmm).unwrap() as usize].accounts.len(), u64_of(&inputs["sell_keep_amm_accounts"]) as usize);
    rebuilt(&b)
}

fn rebuild_reclaim(v: &Value) -> Rebuilt {
    let (hot, lease) = hot_and_nonce(&v["inputs"]);
    rebuilt(&build_reclaim(&signing(&hot), &Lifetime::Nonce(lease)).expect("build_reclaim"))
}

fn rebuild_sweep(v: &Value, f: &Fixture) -> Rebuilt {
    let inputs = &v["inputs"];
    let hot = shadow_keypair(&[0xA0; 32]);
    let (_, mint_owner, _, _) = f.acct("mint");
    let seeded = wire::seeded(&hot.pubkey(), inputs["seed"].as_str().unwrap(), mint_owner).unwrap();
    assert_eq!(seeded.to_string(), inputs["seeded"].as_str().unwrap());
    rebuilt(
        &build_sweep(&signing(&hot), &Lifetime::Blockhash(hex32(&inputs["recent_blockhash_hex"])), *mint_owner, seeded, u64_of(&inputs["cu_limit"]) as u32, tip(inputs))
            .expect("build_sweep"),
    )
}

#[test]
fn templates_equal_harness_vectors() {
    let path = root().join("program/svm-tests/results/template_vectors.json");
    let vectors: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).expect("vectors json");
    assert_eq!(vectors.len(), 16, "step 1a wrote 16 vectors");
    let mut seen = BTreeSet::new();
    for v in &vectors {
        let name = v["name"].as_str().unwrap();
        assert!(v["executed"]["ok"].as_bool().unwrap(), "{name}: the harness vector itself landed");
        let fixture = Fixture::load(v["fixture_file"].as_str().unwrap());
        let template: Template = serde_json::from_value(v["template"].clone()).unwrap();
        let r = match template {
            Template::Buy => rebuild_buy(v, &fixture),
            Template::Sell | Template::Fallback => rebuild_sell(v, &fixture),
            Template::AmmSell => rebuild_amm(v, &fixture),
            Template::Reclaim => rebuild_reclaim(v),
            Template::Sweep => rebuild_sweep(v, &fixture),
        };
        // 1. the acceptance criterion: byte equality of the unsigned message
        assert_eq!(hex(&r.unsigned), v["unsigned_message_hex"].as_str().unwrap(), "{name}: unsigned message bytes");
        // 2. the index map
        assert_eq!(roles_of(&r.map), index_map_of(&v["index_map"]), "{name}: index_map");
        assert_eq!(r.map.template, template);
        assert_eq!(&serde_json::to_value(r.map.envelope).unwrap(), &v["envelope"], "{name}: envelope");
        // 3. extra: account flags, data by role, and the signed wire bytes
        let accounts: Vec<(Pubkey, bool, bool)> = v["accounts"].as_array().unwrap().iter().map(|a| (pk(&a[0]), a[1].as_bool().unwrap(), a[2].as_bool().unwrap())).collect();
        assert_eq!(r.accounts, accounts, "{name}: message accounts");
        let data: Vec<(String, String)> = r.data_by_role.iter().map(|(role, d)| (serde_json::to_value(role).unwrap().as_str().unwrap().to_string(), hex(d))).collect();
        let want: Vec<(String, String)> = v["data_by_role"].as_array().unwrap().iter().map(|e| (e[0].as_str().unwrap().to_string(), e[1].as_str().unwrap().to_string())).collect();
        assert_eq!(data, want, "{name}: instruction data by role");
        let signed = v["signed_tx_hex"].as_str().unwrap();
        if r.map.envelope == EnvelopeKind::V1 {
            // SIMD-0385: message first, signatures last, no length prefix — the harness's
            // `signed_tx_hex` is its signatures-first formula (1,072 B); the wire is 1,071 B
            // (crate_deps.md §4.1 / §10 item 4, settled here by `wincode::serialize`).
            assert_eq!(r.wire.len(), r.unsigned.len() + 64, "{name}: v1 wire = message + one signature");
            assert_eq!(&r.wire[..r.unsigned.len()], &r.unsigned[..], "{name}: v1 wire starts with the message");
            assert_eq!(hex(&r.wire[r.unsigned.len()..]), &signed[2..2 + 128], "{name}: the same signature");
        } else {
            assert_eq!(hex(&r.wire), signed, "{name}: signed wire bytes (deterministic shadow key)");
        }
        let harness_len = u64_of(&v["wire_bytes"]) as usize;
        let want_len = if r.map.envelope == EnvelopeKind::V1 { harness_len - 1 } else { harness_len };
        assert_eq!(r.wire.len(), want_len, "{name}: wire length (v1: one byte under the harness's prefix formula)");
        assert!(r.wire.len() <= wire::MTU);
        seen.insert(name.to_string());
    }
    for must in [
        "buy_legacy_guard_accounts_t22",
        "buy_legacy_guard_noaccounts_t22",
        "buy_v1_t22",
        "buy_legacy_guard_accounts_legacytoken",
        "buy_legacy_guard_noaccounts_legacytoken",
        "buy_v1_legacytoken",
        "sell_keep0_close_t22",
        "sell_keepk_t22",
        "sell_keep0_close_legacytoken",
        "sell_keepk_legacytoken",
        "sell_keep0_close_cashback",
        "fallback_pump_sell_t22",
        "amm_sell_keep0_hb7q",
        "amm_sell_keep0_extend_short",
        "reclaim_advance_nonce",
        "sweep_close_empty_t22",
    ] {
        assert!(seen.contains(must), "vector {must} present");
    }
}

/// A MIGRATED SELL build on a real fixture pool (keep 0, min 1, allowance-free), for the
/// fixture-level cases SPEC §10.5 names.
fn amm_build_on_fixture(file: &str) -> Result<hft_bot::templates::Built, hft_bot::templates::TemplateError> {
    let f = Fixture::load(file);
    let hot = shadow_keypair(&[0xA0; 32]);
    let mint = pk(&f.json["mint"]);
    let (pool_key, _, _, pool_data) = f.acct("pool");
    let pool = PoolCtx::decode(*pool_key, pool_data, 1, 1).expect("pool");
    let config = GlobalConfig::decode(&f.acct("global_config").3).expect("global_config");
    let (_, base_owner, _, _) = f.acct("base_mint");
    let params = AmmSellParams {
        sig: signing(&hot),
        lifetime: Lifetime::Blockhash([0xAE; 32]),
        mint,
        mint_owner: *base_owner,
        seeded: wire::seeded(&hot.pubkey(), "000000000001", base_owner).unwrap(),
        pool: &pool,
        config: &config,
        protocol_fee_recipient: config.protocol_fee_recipients[0],
        buyback_fee_recipient: config.buyback_fee_recipients[3],
        keep: 0,
        min_quote_out: 1,
        budget: Budget { cu_limit: 127_000, priority_fee_lamports: 0 },
        tip: Tip { account: Pubkey::new_from_array([0x7A; 32]), lamports: 1_000_000 },
        pool_policy: PoolPolicy::AllowNonCanonical,
    };
    build_amm_sell(&params)
}

/// The real inverted pool (`base_mint = WSOL`, 55% of the census's AMM trades): refused before
/// anything else is read — the on-chain 225 is a backstop, not a plan.
#[test]
fn amm_refuses_inverted_pool() {
    let err = amm_build_on_fixture("amm_inverted_14HfsZP9kC9hnwtAYn93C815KXfY7tWpCyfd4EucuGV.json").unwrap_err();
    assert_eq!(err, hft_bot::templates::TemplateError::Refused(hft_bot::templates::Refusal::InvertedPool));
}

/// The real USDC-quoted pool: the payout would not be SOL — refused (the on-chain 226's twin).
#[test]
fn amm_refuses_usdc_pool() {
    let err = amm_build_on_fixture("amm_usdc_ComiecDMCEQg1xyoGzVt6B8xGNdGgvvYRuwzbtDb6FY.json").unwrap_err();
    assert_eq!(err, hft_bot::templates::TemplateError::Refused(hft_bot::templates::Refusal::QuoteNotWsol));
}

/// The real 245-byte pool: the `extend_account` form (ix2), 23 accounts (no coin creator → no
/// `pool_v2`), every later role shifted by one — the same bytes as the harness vector
/// `amm_sell_keep0_extend_short` (asserted in `templates_equal_harness_vectors`).
#[test]
fn amm_extend_account_when_short() {
    let b = amm_build_on_fixture("amm_short_1sWPLSZ3DUgwTe2Q12Vf1V9WcCyomvxptbrRd8JP57V.json").expect("builds");
    assert_eq!(b.record.map.index_of(Role::ExtendAccount), Some(2));
    assert_eq!(b.record.map.index_of(Role::CreateAta), Some(3));
    assert_eq!(b.record.map.index_of(Role::SellKeepAmm), Some(4));
    assert_eq!(b.record.map.index_of(Role::CloseWsol), Some(5));
    assert_eq!(b.record.map.index_of(Role::Close), Some(6));
    assert_eq!(b.record.map.index_of(Role::Tip), Some(7));
    assert_eq!(b.tx.message.instructions()[4].accounts.len(), 23);
    assert_eq!(b.record.data_by_role[2].1, wire::EXTEND_ACCOUNT_DISC.to_vec());
}
