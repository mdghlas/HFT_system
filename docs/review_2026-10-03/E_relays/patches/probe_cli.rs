//! `hft-bot probe-lanes` — the driver of `relay/probe.rs` (review 2026-10-03, surface E, Q8).
//! DRAFT, not compiled.  Destination: a `#[cfg(feature = "live")] pub fn probe_lanes` in
//! `bot/src/tools.rs` (a binary-crate module: `main.rs` has `mod tools;`), dispatched from `main.rs`.
//!
//! ```text
//! hft-bot --config bot/config.burst.json probe-lanes \
//!     --mint <a live, uncompleted pump mint>       # the coin the copies are built for (read, never bought)
//!     [--nonce-account <pubkey>]                     # default: keys.nonce_pool[0]
//!     [--lanes node1_fra,helius_sender_fra/swqos,…]  # default: every lane of the config (burst + engine + service)
//!     [--envelopes legacy,v1]                        # default: legacy,v1 (v1 only when the engine has the loaded-data keys)
//!     [--out bot/out_probe_lanes]                    # probe_<stamp>.jsonl + summary.json + accepts_v1.suggested.json
//!     --yes                                          # without it: build, check and print every copy, send nothing
//! ```
//!
//! Exit codes: 0 every lane accepted or refused-after-parse; 1 at least one lane failed (auth,
//! framing, transport); 3 a safety check refused (nothing sent); 4 the nonce account moved during
//! the probe (alarm: a copy may have landed or something else advanced it).

use std::path::PathBuf;
use std::time::Duration;

use hft_bot::burst::{burst_targets, BurstPlan};
use hft_bot::config::{load_api_key, Config};
use hft_bot::engine_json::EngineConfig;
use hft_bot::landing::{nonce_authority_from_account, nonce_value_from_account, relay_targets, RelayTarget};
use hft_bot::relay::probe::{self, check_copy_on_probe_nonce, check_probe_values, probe_lane, NonceRead, ProbeEnvelope, ProbeRow};
use hft_bot::relay::wire::lanes_from_config;
use hft_bot::streams::LiveClock;
use hft_bot::templates::{BuyCopyBuilder, BuyParams, Budget, CopyFees, CurveCtx, GuardArgs, Recipients, Signing, Tip, V1Config};
use hft_bot::types::{EnvelopeKind, Lifetime, NonceLease, Template};
use hft_bot::wire::{self, layout::{BondingCurve, Global}};
use hft_bot::coin_addrs::{CoinAddrs, HotAddrs};
use solana_pubkey::Pubkey;
use solana_signer::Signer;

pub struct ProbeLanesArgs {
    pub config: PathBuf,
    pub mint: Pubkey,
    pub nonce_account: Option<Pubkey>,
    pub lanes: Vec<String>,
    pub envelopes: Vec<ProbeEnvelope>,
    pub out: PathBuf,
    pub yes: bool,
}

/// The intent id every probe copy is built under: far above any live id, so the tip-account
/// rotation (`list[id % n]`) is the one a live intent with the same residue gets, and the seed /
/// journal of the bot never sees it (the probe writes no book, no journal, no nonces.json).
const PROBE_INTENT_ID: u64 = 9_000_000_000;

pub async fn probe_lanes(a: ProbeLanesArgs) -> Result<i32, String> {
    let cfg = Config::load(&a.config).map_err(|e| e.to_string())?;
    // (1) a live config with live keys — the probe sends what a live run sends
    if cfg.mode.shadow {
        return Err("probe-lanes: mode.shadow = true — the probe exercises the LIVE lanes of a live config".into());
    }
    cfg.live_rules().map_err(|e| e.to_string())?;
    let hot = cfg.hot_keypair().map_err(|e| e.to_string())?;
    let pool = cfg.nonce_pool_pubkeys().map_err(|e| e.to_string())?;
    let nonce_account = a.nonce_account.or_else(|| pool.first().copied()).ok_or("probe-lanes: keys.nonce_pool is empty")?;
    // (2) the bot must not be running on this out_dir (it could advance the same nonce)
    let sock = cfg.paths.out_dir.join("hft-bot.sock");
    if std::os::unix::net::UnixStream::connect(&sock).is_ok() {
        return Ok(exit_refused(probe::ProbeRefusal::BotRunning));
    }
    let key = load_api_key()?;
    let engine = EngineConfig::load(&cfg.paths.engine_json).map_err(|e| e.to_string())?;
    let burst: Option<BurstPlan> = match (cfg.landing.burst_buys, engine.landing.burst.as_ref()) {
        (true, Some(t)) => Some(BurstPlan::resolve(t, engine.landing.priority_fee.0, &cfg.relays, true)?),
        (true, None) => return Err("landing.burst_buys without an engine burst table".into()),
        _ => None,
    };
    // the SAME lanes a live run opens (endpoints, methods, keys, warm settings) — the gate for v1
    // is bypassed on purpose by building the lane list from a legacy view of the config: the probe
    // is how accepts_v1 gets filled
    let mut legacy_view = cfg.clone();
    legacy_view.landing.envelope = hft_bot::config::Envelope::Legacy;
    legacy_view.landing.sell_envelope = hft_bot::config::Envelope::Legacy;
    let lanes = lanes_from_config(&legacy_view, &engine.landing.relays, burst.as_ref(), &key)?;
    let lanes: Vec<_> = lanes.into_iter().filter(|l| a.lanes.is_empty() || a.lanes.contains(&l.relay)).collect();

    // (3) chain reads (~8 credits): the nonce at three commitments, the latest blockhash, the slot,
    // Global, the curve, the mint's owner, the rent sysvar
    let rpc = Rpc::new(&cfg.streams.backfill.url, &key);
    let mut reads = Vec::new();
    for c in ["processed", "confirmed", "finalized"] {
        let d = rpc.account(&nonce_account, c).await?;
        reads.push(NonceRead { commitment: c, value: d.as_deref().and_then(nonce_value_from_account), authority: d.as_deref().and_then(nonce_authority_from_account) });
    }
    let current = reads[0].value.unwrap_or([0u8; 32]);
    let latest = rpc.latest_blockhash().await?;
    let slot = rpc.slot().await?;
    let global = Global::decode(&rpc.account(&wire::PUMP_GLOBAL, "confirmed").await?.ok_or("Global missing")?).map_err(|e| e.to_string())?;
    let curve_pk = wire::bonding_curve(&a.mint);
    let curve = BondingCurve::decode(&rpc.account(&curve_pk, "confirmed").await?.ok_or("bonding curve missing (is --mint a pump coin?)")?).map_err(|e| e.to_string())?;
    let mint_owner = rpc.owner(&a.mint).await?;
    let rent = rpc.rent().await?;

    // (4) one probe value per (lane, envelope, attempt), all checked before anything is built
    let stamp = chrono_stamp();
    let n = lanes.len() * a.envelopes.len() * 2;
    let values: Vec<[u8; 32]> = (0..n as u32).map(|k| probe::probe_value(&nonce_account, &current, &stamp, k)).collect();
    if let Err(r) = check_probe_values(&nonce_account, &pool, &hot.pubkey(), &reads, &latest, &values) {
        return Ok(exit_refused(r));
    }

    // the copies' common inputs — a real coin, real recipients, the engine's CU limit and v1 keys;
    // the guard deadline 1,000 slots in the PAST (defence in depth: a copy that executed would revert)
    let ctx = CurveCtx::from_curve(a.mint, mint_owner, &curve);
    let token_program = ctx.token_program().map_err(|e| format!("{e:?}"))?;
    let addrs = CoinAddrs::derive(&a.mint, Some(token_program), &curve.creator);
    let hot_addrs = HotAddrs::derive(&hot.pubkey());
    let past = slot.saturating_sub(1_000);
    let cu_limit = engine.landing.cu_limit_buy.ok_or("engine landing.cu_limit_buy missing")?;
    let loaded = engine.landing.loaded_data_limit_buy.map(|l| if token_program == wire::TOKEN22 { l.token22 } else { l.token });

    let mut rows: Vec<ProbeRow> = Vec::new();
    let mut k = 0usize;
    let mut failed = false;
    let clock = LiveClock::new();
    for lane in &lanes {
        // the lane's target exactly as a live intent computes it: a burst lane's path, else the
        // engine relay's sell target (tip and rung of a sell), else the service lane (no tip)
        let target: RelayTarget = target_for_lane(&lane.relay, burst.as_ref(), &cfg, &engine)?;
        for env in &a.envelopes {
            if *env == ProbeEnvelope::V1 && loaded.is_none() {
                continue; // the engine has no loaded-data key: a v1 buy is refused at start anyway
            }
            let mut built = Vec::new();
            for attempt in 0..2 {
                let lease = NonceLease { account: nonce_account, value: values[k], synthetic: false };
                k += 1;
                let seed = probe_seed(k);
                let seeds_used = std::collections::BTreeSet::new();
                let params = BuyParams {
                    sig: Signing { hot: &hot, executor: cfg.executor_program_id().map_err(|e| e.to_string())?, intent_id: PROBE_INTENT_ID + k as u64, provisional: false, shadow: false },
                    envelope: if *env == ProbeEnvelope::V1 { EnvelopeKind::V1 } else { EnvelopeKind::Legacy },
                    lifetime: Lifetime::Nonce(lease),
                    seed,
                    seeds_used: &seeds_used,
                    bot_slot: past,
                    deadline_slot: past,
                    guard: GuardArgs { tracked_min: 0, tracked: None },
                    curve: &ctx,
                    global: &global,
                    recipients: Recipients::rotate(&global, PROBE_INTENT_ID),
                    sol_in: 1_000_000,
                    t_quote: 1,
                    min_tokens_out: 1,
                    rent_lamports: rent.exempt_minimum(wire::seeded_space(&token_program)),
                    budget: Budget { cu_limit, priority_fee_lamports: target.priority_fee_lamports },
                    tip: Tip { account: target.tip_account, lamports: target.tip_lamports },
                    v1: V1Config { loaded_accounts_data_size_limit: loaded },
                    addrs: &addrs,
                    uva: hot_addrs.user_volume_accumulator,
                };
                let fees = CopyFees { priority_fee_lamports: target.priority_fee_lamports, tip: (!target.tipless).then_some(Tip { account: target.tip_account, lamports: target.tip_lamports }) };
                let b = BuyCopyBuilder::new(&params).and_then(|bld| bld.build(&hot, &[fees])).map_err(|e| format!("{}: build: {e:?}", lane.relay))?;
                let b = b.into_iter().next().ok_or("no copy built")?.built;
                // (5) every copy is a durable-nonce transaction on its probe value
                if let Err(r) = check_copy_on_probe_nonce(&lane.relay, &b, &nonce_account, &values[k - 1]) {
                    return Ok(exit_refused(r));
                }
                let _ = attempt;
                built.push(b);
            }
            if !a.yes {
                println!("DRY {} {:?}: {} B, tip {} → {}, priority {} lamports (not sent; --yes sends)", lane.relay, env, built[0].wire.len(), target.tip_lamports, target.tip_account, target.priority_fee_lamports);
                continue;
            }
            let redact = lane.api_key.as_ref().map(|k| k.expose().to_string());
            let r = probe_lane(lane, [(&target, &built[0]), (&target, &built[1])], *env, probe::gap_for(lane), &clock, redact.as_deref()).await;
            failed |= r.iter().any(|x| !x.accepted && !x.refused_after_parse);
            for x in &r {
                println!("{} {:?} #{} accepted={} parsed_refusal={} status={} rtt={}µs reconnected={:?} body={}", x.lane, x.envelope, x.attempt, x.accepted, x.refused_after_parse, x.status, x.rtt_us, x.reconnected, x.body);
            }
            rows.extend(r);
            // pace between lanes of one relay group too (bloXroute's minute, Jito's second per region)
            tokio::time::sleep(probe::gap_for(lane)).await;
        }
    }

    // (6) the after-read: the nonce must not have moved
    tokio::time::sleep(Duration::from_secs(3)).await;
    let after = rpc.account(&nonce_account, "processed").await?.as_deref().and_then(nonce_value_from_account);
    if after != Some(current) {
        eprintln!("ALARM: nonce account {nonce_account} moved during the probe ({:?} → {:?}); check its transactions NOW", current, after);
        return Ok(4);
    }
    write_outputs(&a.out, &stamp, &rows, &probe::accepts_v1_verdicts(&rows, &stamp))?;
    Ok(if failed { 1 } else { 0 })
}

/// The target a lane's live copy carries.  A burst lane: its path's (`burst_targets` at the probe
/// intent id, no leader region — the regional lanes get their fixed paths; a regional lane only a
/// leader path uses gets the leader path's numbers).  An engine relay's own lane outside the
/// burst: the SELL's tip (`Tips::for_copy`) and the sell rung.  The service lane: tipless at the buy rung.
fn target_for_lane(lane: &str, burst: Option<&BurstPlan>, cfg: &Config, engine: &EngineConfig) -> Result<RelayTarget, String> {
    let tips = cfg.relay_tip_accounts();
    if let Some(b) = burst {
        // every region as the "leader" once, so a regional lane that only a leader path reaches is covered
        for leader in std::iter::once(None).chain(hft_bot::leader_map::Region::ALL.iter().copied().map(Some)) {
            let t = burst_targets(b, &tips, Pubkey::default(), PROBE_INTENT_ID, leader, None);
            if let Some(x) = t.targets.into_iter().find(|x| x.relay == lane) {
                return Ok(x);
            }
        }
    }
    if engine.landing.relays.iter().any(|r| r == lane) {
        let v = relay_targets(&[lane.to_string()], &tips, Pubkey::default(), &engine.landing.tips, Template::Sell, PROBE_INTENT_ID, engine.landing.priority_fee.1);
        return v.into_iter().next().ok_or_else(|| format!("{lane}: no target"));
    }
    // the service lane: RECLAIM / SWEEP / plain — no tip
    Ok(RelayTarget { relay: lane.into(), path: lane.into(), region: String::new(), tip_account: Pubkey::default(), tip_lamports: 0, priority_fee_lamports: engine.landing.priority_fee.0, placeholder: false, tipless: true })
}

fn probe_seed(k: usize) -> [u8; 12] {
    let s = format!("prb{:09}", k % 1_000_000_000);
    let mut out = [b'0'; 12];
    out.copy_from_slice(&s.as_bytes()[..12]);
    out
}

fn exit_refused(r: probe::ProbeRefusal) -> i32 {
    eprintln!("probe-lanes REFUSED, nothing sent: {r:?}");
    3
}

fn chrono_stamp() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{s}")
}

fn write_outputs(out: &std::path::Path, stamp: &str, rows: &[ProbeRow], v1: &std::collections::BTreeMap<String, (bool, String)>) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut lines = String::new();
    for r in rows {
        lines.push_str(&serde_json::to_string(r).map_err(|e| e.to_string())?);
        lines.push('\n');
    }
    std::fs::write(out.join(format!("probe_{stamp}.jsonl")), lines).map_err(|e| e.to_string())?;
    let suggested: serde_json::Value = v1.iter().map(|(r, (ok, src))| (r.clone(), serde_json::json!({"accepts_v1": ok, "accepts_v1_source": src}))).collect::<serde_json::Map<_, _>>().into();
    std::fs::write(out.join(format!("accepts_v1.suggested_{stamp}.json")), serde_json::to_string_pretty(&suggested).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// The few reads the probe makes, on the Helius RPC (`streams.backfill.url` + the key).  Same shape
/// as `bin/hft-amm-sell.rs`'s `Rpc`; `owner`, `slot`, `latest_blockhash`, `rent` added.
struct Rpc {
    url: String,
    http: reqwest::Client,
}

impl Rpc {
    fn new(base: &str, key: &hft_bot::config::ApiKey) -> Self {
        Self { url: format!("{base}/?api-key={}", key.expose()), http: reqwest::Client::new() }
    }
    async fn call(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let r = self.http.post(&self.url).json(&body).send().await.map_err(|e| format!("{method}: transport"))?;
        let v: serde_json::Value = r.json().await.map_err(|_| format!("{method}: bad reply"))?;
        if let Some(err) = v.get("error") {
            return Err(format!("{method}: {err}"));
        }
        Ok(v.get("result").cloned().unwrap_or(serde_json::Value::Null))
    }
    async fn account(&self, pk: &Pubkey, commitment: &str) -> Result<Option<Vec<u8>>, String> {
        use base64::Engine as _;
        let r = self.call("getAccountInfo", serde_json::json!([pk.to_string(), {"encoding": "base64", "commitment": commitment}])).await?;
        let Some(v) = r.get("value").filter(|v| !v.is_null()) else { return Ok(None) };
        let d = v.get("data").and_then(|d| d.get(0)).and_then(|d| d.as_str()).unwrap_or("");
        base64::engine::general_purpose::STANDARD.decode(d).map(Some).map_err(|e| format!("{pk}: {e}"))
    }
    async fn owner(&self, pk: &Pubkey) -> Result<Pubkey, String> {
        let r = self.call("getAccountInfo", serde_json::json!([pk.to_string(), {"encoding": "base64", "commitment": "confirmed", "dataSlice": {"offset": 0, "length": 0}}])).await?;
        r.get("value").and_then(|v| v.get("owner")).and_then(|o| o.as_str()).and_then(|s| s.parse().ok()).ok_or_else(|| format!("{pk}: no owner"))
    }
    async fn slot(&self) -> Result<u64, String> {
        self.call("getSlot", serde_json::json!([{"commitment": "processed"}])).await?.as_u64().ok_or_else(|| "getSlot".into())
    }
    async fn latest_blockhash(&self) -> Result<[u8; 32], String> {
        let r = self.call("getLatestBlockhash", serde_json::json!([{"commitment": "processed"}])).await?;
        let s = r.get("value").and_then(|v| v.get("blockhash")).and_then(|b| b.as_str()).ok_or("getLatestBlockhash")?;
        let v = bs58::decode(s).into_vec().map_err(|e| e.to_string())?;
        v.try_into().map_err(|_| "blockhash length".to_string())
    }
    async fn rent(&self) -> Result<hft_bot::runtime::Rent, String> {
        let d = self.account(&hft_bot::runtime::SYSVAR_RENT, "confirmed").await?.ok_or("rent sysvar")?;
        hft_bot::runtime::Rent::decode(&d).ok_or_else(|| "rent sysvar decode".into())
    }
}
