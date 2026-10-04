//! The driver of the stale-nonce lane probe (`relay/probe.rs` holds the construction and the
//! docs): the chain reads behind a trait — the Helius RPC in a run, an injected reader in the
//! tests — the run lock, `run` itself (checks 1–6 in order, nothing sent before check 5 passed),
//! and the three output files.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{json, Value};
use solana_keypair::Keypair;
use solana_pubkey::Pubkey;
use solana_signer::Signer;

use super::{
    accepts_v1_verdicts, build_probe_copy, check_nonce, check_probe_copy, check_probe_values, gap_for, plan_jobs, probe_deadline, probe_lane, probe_value, scrub, wire_name, BuildCtx, CopyExpect, LaneJob, NonceRead,
    Pacer, ProbeCopy, ProbeEnvelope, ProbeRefusal, ProbeRow, RowOutcome, V1Verdict, ATTEMPTS, COMMITMENTS, EXIT_LANE_FAILED, EXIT_NONCE_MOVED, EXIT_OK, EXIT_REFUSED, EXIT_USAGE, PROBE_DEADLINE_PAST_SLOTS,
};
use crate::burst::BurstPlan;
use crate::coin_addrs::{CoinAddrs, HotAddrs};
use crate::config::{redact, ApiKey, Config, Envelope, METRICS_SOCKET_FILE, OUT_DIR_LOCK_FILE};
use crate::engine_json::EngineConfig;
use crate::metrics::KillSwitch;
use crate::relay::{LaneCfg, Protocol};
use crate::runtime::{Rent, SYSVAR_RENT};
use crate::streams::LiveClock;
use crate::templates::{token_program_of, CurveCtx};
use crate::wire::{self, layout::{BondingCurve, Global}};

// ------------------------------------------------------------------ the chain reads

/// An account as a read returns it: who owns it and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRead {
    pub owner: Pubkey,
    pub data: Vec<u8>,
}

/// The reads the probe makes — three methods, all reads.  `RpcReads` is the Helius RPC; the
/// tests inject their own, so no test touches a network.
#[allow(async_fn_in_trait)] // awaited in place by `run`, never spawned: no `Send` bound is needed
pub trait ChainReads {
    /// `getAccountInfo` at `commitment` (`processed` | `confirmed` | `finalized`); `None` = absent
    async fn account(&self, pubkey: &Pubkey, commitment: &'static str) -> Result<Option<AccountRead>, String>;
    /// `getLatestBlockhash` at processed
    async fn latest_blockhash(&self) -> Result<[u8; 32], String>;
    /// `getSlot` at processed
    async fn slot(&self) -> Result<u64, String>;
}

/// The probe's reads on the Helius RPC (`streams.backfill.url` + the key).  Reads only: the
/// three method names below are the only ones this type can post.  Every error text is redacted
/// (the key travels in the URL).
pub struct RpcReads {
    http: reqwest::Client,
    url: String,
    key: String,
    calls: AtomicU64,
}

impl RpcReads {
    pub fn new(base: &str, key: &ApiKey) -> Result<RpcReads, String> {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(10)).build().map_err(|e| redact(&e.without_url().to_string(), Some(key.expose())))?;
        Ok(RpcReads { http, url: crate::streams::ws::endpoint_with_key(base, key.expose()), key: key.expose().to_string(), calls: AtomicU64::new(0) })
    }

    /// How many calls were made (one credit each).
    pub fn calls(&self) -> u64 {
        self.calls.load(Ordering::Relaxed)
    }

    async fn call(&self, method: &'static str, params: Value) -> Result<Value, String> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let red = |s: String| redact(&s, Some(&self.key));
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let resp = self.http.post(&self.url).json(&body).send().await.map_err(|e| red(format!("{method}: {}", e.without_url())))?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| red(format!("{method}: {}", e.without_url())))?;
        let v: Value = serde_json::from_str(&text).map_err(|_| red(format!("{method}: http {status}, not JSON: {}", text.chars().take(120).collect::<String>())))?;
        if let Some(err) = v.get("error") {
            return Err(red(format!("{method}: {err}")));
        }
        v.get("result").cloned().ok_or_else(|| format!("{method}: http {status}, a reply without a result"))
    }
}

impl ChainReads for RpcReads {
    async fn account(&self, pubkey: &Pubkey, commitment: &'static str) -> Result<Option<AccountRead>, String> {
        use base64::Engine as _;
        let r = self.call("getAccountInfo", json!([pubkey.to_string(), {"encoding": "base64", "commitment": commitment}])).await?;
        let Some(v) = r.get("value").filter(|v| !v.is_null()) else { return Ok(None) };
        let owner = v.get("owner").and_then(|o| o.as_str()).and_then(|s| s.parse::<Pubkey>().ok()).ok_or_else(|| format!("getAccountInfo {pubkey}: no owner in the reply"))?;
        let b64 = v.get("data").and_then(|d| d.get(0)).and_then(|d| d.as_str()).ok_or_else(|| format!("getAccountInfo {pubkey}: no base64 data in the reply"))?;
        let data = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| format!("getAccountInfo {pubkey}: {e}"))?;
        Ok(Some(AccountRead { owner, data }))
    }

    async fn latest_blockhash(&self) -> Result<[u8; 32], String> {
        let r = self.call("getLatestBlockhash", json!([{"commitment": "processed"}])).await?;
        let s = r.get("value").and_then(|v| v.get("blockhash")).and_then(|b| b.as_str()).ok_or("getLatestBlockhash: no blockhash in the reply")?;
        bs58::decode(s).into_vec().ok().and_then(|v| <[u8; 32]>::try_from(v).ok()).ok_or_else(|| "getLatestBlockhash: the blockhash is not 32 bytes".to_string())
    }

    async fn slot(&self) -> Result<u64, String> {
        self.call("getSlot", json!([{"commitment": "processed"}])).await?.as_u64().ok_or_else(|| "getSlot: not a number".to_string())
    }
}

// ------------------------------------------------------------------ the inputs and the outcome

/// The flags of `hft-bot probe-lanes`, parsed.
#[derive(Debug, Clone)]
pub struct ProbeArgs {
    pub mint: Pubkey,
    /// default: the first of `keys.nonce_pool`
    pub nonce_account: Option<Pubkey>,
    /// lane names; empty = every lane of the config
    pub lanes: Vec<String>,
    pub envelopes: Vec<ProbeEnvelope>,
    pub out: PathBuf,
    pub yes: bool,
}

/// Everything `run` needs beside the reads: the config and its engine as a run loads them, the
/// burst plan resolved as a run resolves it, the hot key, the config's WHOLE lane list
/// (`lanes_for_probe`), the Helius key (to redact), the flags.
pub struct ProbeInputs<'a> {
    pub config_path: &'a Path,
    pub cfg: &'a Config,
    pub engine: &'a EngineConfig,
    pub burst: Option<&'a BurstPlan>,
    pub hot: &'a Keypair,
    pub lanes: Vec<LaneCfg>,
    pub helius_key: &'a str,
    pub args: &'a ProbeArgs,
    /// `YYYYmmddTHHMMSSZ` of the round: in every probe value and every file name
    pub stamp: String,
    /// how long after the last copy the nonce account is read again (3 s in a run)
    pub settle: Duration,
}

/// What a round ended as.
#[derive(Debug)]
pub struct ProbeOutcome {
    /// the process's exit code (`EXIT_*`)
    pub code: u8,
    pub refusal: Option<ProbeRefusal>,
    pub copies_built: usize,
    /// one per copy SENT; empty for a dry run and for a refusal
    pub rows: Vec<ProbeRow>,
    pub verdicts: BTreeMap<String, V1Verdict>,
    pub files: Vec<PathBuf>,
}

impl ProbeOutcome {
    fn ended(code: u8, refusal: Option<ProbeRefusal>) -> ProbeOutcome {
        ProbeOutcome { code, refusal, copies_built: 0, rows: Vec::new(), verdicts: BTreeMap::new(), files: Vec::new() }
    }
}

/// The lanes a live run of `cfg` opens (`wire::lanes_from_config_with`: endpoints, methods, keys,
/// warm settings), listed from a LEGACY view of the config: the v1 gate (`accepts_v1`) is what
/// this probe exists to fill, so it must not stop the probe from listing the lanes.
pub fn lanes_for_probe(cfg: &Config, engine: &EngineConfig, burst: Option<&BurstPlan>, key: &ApiKey, named_key: &dyn Fn(&str) -> Option<ApiKey>) -> Result<Vec<LaneCfg>, String> {
    let mut legacy_view = cfg.clone();
    legacy_view.landing.envelope = Envelope::Legacy;
    legacy_view.landing.sell_envelope = Envelope::Legacy;
    crate::relay::wire::lanes_from_config_with(&legacy_view, &engine.landing.relays, burst, key, named_key)
}

// ------------------------------------------------------------------ check 2: no bot on this out_dir

/// Holds the run's own lock on the config's out_dir for as long as it lives.
struct OutDirHold {
    _lock: Option<std::fs::File>,
}

/// Check 2.  The lock first: it asks nothing of a running bot (a connect to its metrics socket
/// would take the console's place on it), and holding it keeps a bot from starting under the
/// probe.  The socket only once the lock is ours.  A dry run does not create a folder that is
/// not there (no bot has run in it); a sending round does, to hold the lock.
fn hold_out_dir(out_dir: &Path, create: bool) -> Result<OutDirHold, ProbeRefusal> {
    use std::os::unix::io::AsRawFd;
    if !out_dir.exists() {
        if !create {
            return Ok(OutDirHold { _lock: None });
        }
        std::fs::create_dir_all(out_dir).map_err(|e| ProbeRefusal::CheckFailed(format!("{}: {e}", out_dir.display())))?;
    }
    let path = out_dir.join(OUT_DIR_LOCK_FILE);
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).map_err(|e| ProbeRefusal::CheckFailed(format!("the run lock {} cannot be opened: {e}", path.display())))?;
    // LOCK_EX | LOCK_NB, as `main.rs` `lock_out_dir`: refused at once while a run holds it
    let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        return Err(ProbeRefusal::BotRunning { how: format!("it holds {}", path.display()) });
    }
    let sock = out_dir.join(METRICS_SOCKET_FILE);
    if std::os::unix::net::UnixStream::connect(&sock).is_ok() {
        return Err(ProbeRefusal::BotRunning { how: format!("its metrics socket {} accepts a connection", sock.display()) });
    }
    Ok(OutDirHold { _lock: Some(f) })
}

// ------------------------------------------------------------------ the round

/// Why the preparation stopped before anything was sent.
enum Stop {
    Refused(ProbeRefusal),
    Usage(String),
}

impl From<ProbeRefusal> for Stop {
    fn from(r: ProbeRefusal) -> Self {
        Stop::Refused(r)
    }
}

/// A round ready to send: every check up to 5 has passed.
struct Prepared {
    _hold: OutDirHold,
    nonce_account: Pubkey,
    current: [u8; 32],
    slot: u64,
    envelopes: Vec<ProbeEnvelope>,
    /// one entry per lane to probe: the job and its copies, in sending order
    work: Vec<(LaneJob, Vec<ProbeCopy>)>,
    /// every lane of the config by relay (the verdicts judge a relay on all of them)
    lanes_by_relay: BTreeMap<String, Vec<String>>,
}

fn b58(v: &[u8; 32]) -> String {
    bs58::encode(v).into_string()
}

async fn read_or_refuse<R: ChainReads>(reads: &R, pk: &Pubkey, commitment: &'static str, what: &str) -> Result<Option<AccountRead>, ProbeRefusal> {
    reads.account(pk, commitment).await.map_err(|e| ProbeRefusal::CheckFailed(format!("{what}: {e}")))
}

/// Checks 1 to 5, in order; nothing here writes to a relay.
async fn prepare<R: ChainReads>(inp: &ProbeInputs<'_>, reads: &R, say: &mut dyn FnMut(&str)) -> Result<Prepared, Stop> {
    let (cfg, engine, args) = (inp.cfg, inp.engine, inp.args);
    let hot = inp.hot.pubkey();
    // ---- check 1: a live config with live keys
    if cfg.mode.shadow {
        return Err(ProbeRefusal::NotLive("mode.shadow = true — the probe exercises the LIVE lanes of a live config (a shadow config opens no relay)".into()).into());
    }
    cfg.live_rules().map_err(|e| ProbeRefusal::NotLive(e.to_string()))?;
    if !engine.allows_live_buy() {
        return Err(ProbeRefusal::NotLive(format!("the engine has keys missing, a live run is refused: {:?}", engine.keys_missing)).into());
    }
    let cu_limit = engine.landing.cu_limit_buy.ok_or_else(|| ProbeRefusal::NotLive("the engine carries no landing.cu_limit_buy".into()))?;
    let executor = cfg.executor_program_id().map_err(|e| ProbeRefusal::NotLive(e.to_string()))?;
    let pool = cfg.nonce_pool_pubkeys().map_err(|e| ProbeRefusal::NotLive(e.to_string()))?;
    say(&format!("check 1 ok: a live config; hot key {hot}, {} nonce accounts in keys.nonce_pool, executor {executor}", pool.len()));
    for b in KillSwitch::brake_files(&cfg.paths.out_dir) {
        say(&format!(
            "note: brake file {} is present ({}) — the probe is not a run and goes on; a LIVE run refuses to start until the file is removed",
            b.path.display(),
            if b.reason.is_empty() { "no reason written" } else { b.reason.as_str() }
        ));
    }
    // ---- check 2: no bot on this out_dir, and none can start under the probe
    let hold = hold_out_dir(&cfg.paths.out_dir, args.yes)?;
    say(&format!(
        "check 2 ok: no bot runs on {} ({})",
        cfg.paths.out_dir.display(),
        if hold._lock.is_some() { "its run lock is free and held by the probe until it ends; the metrics socket refuses" } else { "the folder does not exist yet" }
    ));
    // ---- the lanes
    let jobs = plan_jobs(cfg, engine, inp.burst, &inp.lanes).map_err(ProbeRefusal::NotLive)?;
    let mut lanes_by_relay: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for j in &jobs {
        lanes_by_relay.entry(j.relay.clone()).or_default().push(j.lane.relay.clone());
    }
    if let Some(unknown) = args.lanes.iter().find(|n| !jobs.iter().any(|j| j.lane.relay == **n)) {
        let names: Vec<&str> = jobs.iter().map(|j| j.lane.relay.as_str()).collect();
        return Err(Stop::Usage(format!("--lanes {unknown}: not a lane of this config; its lanes are {}", names.join(", "))));
    }
    let jobs: Vec<LaneJob> = jobs.into_iter().filter(|j| args.lanes.is_empty() || args.lanes.contains(&j.lane.relay)).collect();
    if jobs.is_empty() {
        return Err(ProbeRefusal::NothingToProbe("the config has no lane".into()).into());
    }
    // ---- check 3: the nonce account, at three commitments
    let nonce_account = args.nonce_account.or_else(|| pool.first().copied()).ok_or_else(|| ProbeRefusal::NotLive("keys.nonce_pool is empty".into()))?;
    if !pool.contains(&nonce_account) {
        return Err(ProbeRefusal::NotInPool { account: nonce_account }.into());
    }
    let mut nonce_reads = Vec::with_capacity(COMMITMENTS.len());
    for commitment in COMMITMENTS {
        nonce_reads.push(NonceRead { commitment, account: read_or_refuse(reads, &nonce_account, commitment, "the nonce account").await? });
    }
    let current = check_nonce(&nonce_account, &pool, &hot, &nonce_reads)?;
    say(&format!("check 3 ok: {nonce_account} is an initialised nonce account of the hot key; it holds {} at processed, confirmed and finalized", b58(&current)));
    // ---- the chain's clock and the coin
    let latest = reads.latest_blockhash().await.map_err(ProbeRefusal::CheckFailed)?;
    let slot = reads.slot().await.map_err(ProbeRefusal::CheckFailed)?;
    let deadline = probe_deadline(slot).ok_or_else(|| ProbeRefusal::CheckFailed(format!("the chain's slot {slot} is too low for a deadline {PROBE_DEADLINE_PAST_SLOTS} slots in the past")))?;
    let global_acc = read_or_refuse(reads, &wire::PUMP_GLOBAL, "confirmed", "pump Global").await?.ok_or_else(|| ProbeRefusal::CheckFailed("pump Global is absent".into()))?;
    let global = Global::decode(&global_acc.data).map_err(|e| ProbeRefusal::CheckFailed(format!("pump Global: {e}")))?;
    let mint_acc = read_or_refuse(reads, &args.mint, "confirmed", "the mint").await?.ok_or_else(|| ProbeRefusal::MintNotUsable(format!("{} does not exist", args.mint)))?;
    let token_program = token_program_of(&mint_acc.owner).map_err(|_| ProbeRefusal::MintNotUsable(format!("{} is owned by {}, not by a token program", args.mint, mint_acc.owner)))?;
    let curve_pk = wire::bonding_curve(&args.mint);
    let curve_acc = read_or_refuse(reads, &curve_pk, "confirmed", "the bonding curve").await?.ok_or_else(|| ProbeRefusal::MintNotUsable(format!("{} has no pump bonding curve ({curve_pk})", args.mint)))?;
    if curve_acc.owner != wire::PUMP {
        return Err(ProbeRefusal::MintNotUsable(format!("the curve account {curve_pk} is not pump's")).into());
    }
    let curve = BondingCurve::decode(&curve_acc.data).map_err(|e| ProbeRefusal::MintNotUsable(format!("the curve account does not decode: {e}")))?;
    let unusable = if curve.complete {
        Some("its curve has completed")
    } else if curve.is_mayhem_mode {
        Some("it is a mayhem coin, which the bot never buys")
    } else if !curve.is_sol_quoted() {
        Some("it is not quoted in SOL")
    } else if curve.real_token_reserves < 2 {
        Some("its curve holds no tokens")
    } else {
        None
    };
    if let Some(why) = unusable {
        return Err(ProbeRefusal::MintNotUsable(why.into()).into());
    }
    let rent_acc = read_or_refuse(reads, &SYSVAR_RENT, "confirmed", "the rent sysvar").await?.ok_or_else(|| ProbeRefusal::CheckFailed("the rent sysvar is absent".into()))?;
    let rent = Rent::decode(&rent_acc.data).ok_or_else(|| ProbeRefusal::CheckFailed("the rent sysvar does not decode".into()))?;
    let ctx = CurveCtx::from_curve(args.mint, mint_acc.owner, &curve);
    let addrs = CoinAddrs::derive(&args.mint, Some(token_program), &curve.creator);
    // ---- the envelopes: v1 needs the engine's loaded-data limit for this coin's token program
    let loaded_limit = engine.landing.loaded_data_limit_buy.and_then(|l| l.for_program(&token_program));
    let mut envelopes: Vec<ProbeEnvelope> = Vec::new();
    for e in &args.envelopes {
        if *e == ProbeEnvelope::V1 && loaded_limit.is_none() {
            say("note: v1 is NOT probed — the engine carries no landing.loaded_data_limit_buy for this coin's token program (a v1 buy is refused at start without it)");
        } else if !envelopes.contains(e) {
            envelopes.push(*e);
        }
    }
    if envelopes.is_empty() {
        return Err(ProbeRefusal::NothingToProbe("no envelope is left to send".into()).into());
    }
    // ---- check 4: one probe value per copy, none of them a value that could be current
    let n = jobs.len() * envelopes.len() * ATTEMPTS;
    let values: Vec<[u8; 32]> = (0..n as u32).map(|k| probe_value(&nonce_account, &current, &inp.stamp, k)).collect();
    let held: Vec<(&'static str, [u8; 32])> = COMMITMENTS.iter().map(|c| (*c, current)).collect();
    check_probe_values(&values, &held, &latest)?;
    say(&format!("check 4 ok: {n} probe values, none equal to the account's value at any commitment or to the latest blockhash"));
    // ---- check 5: every copy built, then re-read from its wire bytes
    let build = BuildCtx {
        hot: inp.hot,
        executor,
        nonce_account,
        slot,
        global: &global,
        curve: &ctx,
        addrs: &addrs,
        uva: HotAddrs::derive(&hot).user_volume_accumulator,
        rent_lamports: rent.exempt_minimum(wire::seeded_space(&token_program)),
        cu_limit,
        rung: engine.landing.priority_fee.0,
        loaded_limit,
    };
    let mut work: Vec<(LaneJob, Vec<ProbeCopy>)> = Vec::with_capacity(jobs.len());
    let mut k = 0usize;
    for job in jobs {
        let mut copies = Vec::with_capacity(envelopes.len() * ATTEMPTS);
        for envelope in &envelopes {
            for attempt in 0..ATTEMPTS {
                let target = job.targets[attempt % job.targets.len()].clone();
                let built = build_probe_copy(&build, &target, *envelope, values[k], k as u32).map_err(|why| ProbeRefusal::CopyNotProbeSafe { lane: job.lane.relay.clone(), why })?;
                check_probe_copy(&built, &CopyExpect { lane: &job.lane.relay, hot: &hot, executor: &executor, nonce_account: &nonce_account, probe: &values[k], slot, target: &target, envelope: *envelope, cu_limit })?;
                copies.push(ProbeCopy { envelope: *envelope, attempt: attempt as u8, target, built });
                k += 1;
            }
        }
        work.push((job, copies));
    }
    say(&format!(
        "check 5 ok: {n} copies built and re-read from their wire bytes — each a durable-nonce BUY on its own probe value, guard deadline {deadline} ({PROBE_DEADLINE_PAST_SLOTS} slots behind slot {slot}), 0.001 SOL for u64::MAX tokens, its lane's tip and priority"
    ));
    Ok(Prepared { _hold: hold, nonce_account, current, slot, envelopes, work, lanes_by_relay })
}

/// The plan, one line per lane, and its totals.
fn say_plan(p: &Prepared, say: &mut dyn FnMut(&str)) {
    let mut quiet = Duration::ZERO;
    let mut bloxroute = 0usize;
    for (job, copies) in &p.work {
        let sizes: Vec<String> = p.envelopes.iter().map(|e| format!("{} {} B", e.as_str(), copies.iter().find(|c| c.envelope == *e).map(|c| c.built.wire.len()).unwrap_or(0))).collect();
        let paths: Vec<String> = job
            .targets
            .iter()
            .map(|t| if t.tipless { format!("{} (no tip, priority {})", t.path, t.priority_fee_lamports) } else { format!("{} (tip {} → {}, priority {})", t.path, t.tip_lamports, t.tip_account, t.priority_fee_lamports) })
            .collect();
        let gap = gap_for(&job.lane);
        quiet += gap * copies.len() as u32;
        if job.lane.relay.starts_with("bloxroute") {
            bloxroute += copies.len();
        }
        say(&format!(
            "  lane {} [{}] → {}: the fees of {} — {}; {}; {} ms quiet after each copy",
            job.lane.relay,
            wire_name(&job.lane),
            job.lane.endpoint,
            job.fees_of.describe(),
            paths.join(", "),
            sizes.join(", "),
            gap.as_millis()
        ));
    }
    let copies: usize = p.work.iter().map(|(_, c)| c.len()).sum();
    say(&format!(
        "plan: {} lane{} × {} envelope(s) × {ATTEMPTS} copies = {copies} copies, one at a time, about {} s{}",
        p.work.len(),
        if p.work.len() == 1 { "" } else { "s" },
        p.envelopes.len(),
        quiet.as_secs() + 1,
        if bloxroute > 0 { format!("; {bloxroute} of them spend a bloXroute credit (the account's budget is per minute)") } else { String::new() }
    ));
}

/// Check 6: the nonce account after the round.  `Ok` = it still holds `current` at processed and
/// at confirmed; `Err` = it moved, is gone, or could not be read in three tries (unknown is not ok).
async fn after_read<R: ChainReads>(reads: &R, nonce_account: &Pubkey, hot: &Pubkey, current: &[u8; 32], retry_wait: Duration) -> Result<(), String> {
    let mut last = String::new();
    for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(retry_wait).await;
        }
        let mut failed = None;
        for commitment in ["processed", "confirmed"] {
            match reads.account(nonce_account, commitment).await {
                Ok(account) => match super::nonce_value_of(&NonceRead { commitment, account }, hot) {
                    Ok(v) if v == *current => {}
                    Ok(v) => return Err(format!("it MOVED: {} → {} (read at {commitment})", b58(current), b58(&v))),
                    Err(r) => return Err(format!("it CHANGED: {r}")),
                },
                Err(e) => failed = Some(format!("the read at {commitment} failed: {e}")),
            }
        }
        match failed {
            None => return Ok(()),
            Some(e) => last = e,
        }
    }
    Err(format!("its value after the round is UNKNOWN — {last}"))
}

/// The stale-nonce probe, from its inputs to its exit code.  `say` gets every line an operator
/// reads (already redacted).  Nothing reaches a relay before checks 1–5 passed, and nothing at
/// all without `args.yes`.
pub async fn run<R: ChainReads>(inp: &ProbeInputs<'_>, reads: &R, say: &mut dyn FnMut(&str)) -> ProbeOutcome {
    // every lane's key and the Helius key: scrubbed from every line and every row
    let mut secrets: Vec<String> = inp.lanes.iter().filter_map(|l| l.api_key.as_ref().map(|k| k.expose().to_string())).collect();
    secrets.push(inp.helius_key.to_string());
    secrets.sort();
    secrets.dedup();
    let secrets = secrets;
    let mut say = |line: &str| say(&scrub(line, &secrets, usize::MAX));
    let args = inp.args;
    say(&format!(
        "probe-lanes {}: config {}, mint {} — {}",
        inp.stamp,
        inp.config_path.display(),
        args.mint,
        if args.yes { "--yes: the copies are SENT (none can land)" } else { "dry run: nothing is sent" }
    ));
    let prepared = match prepare(inp, reads, &mut say).await {
        Ok(p) => p,
        Err(Stop::Refused(r)) => {
            say(&format!("probe-lanes REFUSED, nothing sent: {r}"));
            return ProbeOutcome::ended(EXIT_REFUSED, Some(r));
        }
        Err(Stop::Usage(e)) => {
            say(&format!("probe-lanes: {e} (nothing sent)"));
            return ProbeOutcome::ended(EXIT_USAGE, None);
        }
    };
    say_plan(&prepared, &mut say);
    let copies_built: usize = prepared.work.iter().map(|(_, c)| c.len()).sum();
    if !args.yes {
        say(&format!("DRY RUN: every check passed and nothing was sent. Add --yes to send the {copies_built} copies."));
        return ProbeOutcome { copies_built, ..ProbeOutcome::ended(EXIT_OK, None) };
    }
    // the rows file is opened BEFORE the first copy leaves: a folder that cannot be written is
    // found now, and every lane's rows are on disk as soon as the lane is done
    let rows_path = args.out.join(format!("probe_{}.jsonl", inp.stamp));
    let mut rows_file = match std::fs::create_dir_all(&args.out).and_then(|_| std::fs::OpenOptions::new().create(true).append(true).open(&rows_path)) {
        Ok(f) => f,
        Err(e) => {
            say(&format!("probe-lanes: --out {}: {e} (nothing sent)", args.out.display()));
            return ProbeOutcome { copies_built, ..ProbeOutcome::ended(EXIT_USAGE, None) };
        }
    };
    let mut files = vec![rows_path.clone()];
    let clock = LiveClock::new();
    let mut pacer = Pacer::default();
    let mut rows: Vec<ProbeRow> = Vec::with_capacity(copies_built);
    let mut write_failed: Option<String> = None;
    for (job, copies) in &prepared.work {
        let lane_rows = probe_lane(job, copies, &mut pacer, &clock, &secrets, &inp.stamp).await;
        for r in &lane_rows {
            say(&format!(
                "{} {} #{} ({}): {} — status {}, round trip {:.1} ms, whole call {:.1} ms{}{}{}",
                r.lane,
                r.envelope.as_str(),
                r.attempt,
                if r.cold { "the lane's first copy" } else { "a later copy" },
                r.outcome.as_str(),
                r.status,
                f64::from(r.rtt_us) / 1e3,
                f64::from(r.total_us) / 1e3,
                match r.reconnected {
                    Some(true) => ", connected for this copy",
                    Some(false) if r.status != 0 => ", on the open connection",
                    _ => "",
                },
                if r.error.is_empty() { String::new() } else { format!(" — {}", r.error) },
                if r.body.is_empty() { String::new() } else { format!(" — body: {}", r.body) }
            ));
            let line = serde_json::to_string(r).unwrap_or_default();
            if let Err(e) = writeln!(rows_file, "{line}") {
                write_failed.get_or_insert(format!("{}: {e}", rows_path.display()));
                say(&format!("ROW {line}"));
            }
        }
        let _ = rows_file.flush();
        rows.extend(lane_rows);
    }
    // ---- check 6: the nonce account must hold what it held
    tokio::time::sleep(inp.settle).await;
    let moved = after_read(reads, &prepared.nonce_account, &inp.hot.pubkey(), &prepared.current, inp.settle.min(Duration::from_secs(2))).await.err();
    match &moved {
        None => say(&format!("check 6 ok: the nonce account {} still holds {} — nothing landed", prepared.nonce_account, b58(&prepared.current))),
        Some(why) => say(&format!(
            "ALARM: the nonce account {} — {why}. A probe copy cannot advance it: either one LANDED (the construction is wrong: stop, do not run live) or something else used the account during the probe. Look at its transactions NOW: solana transaction-history {} --limit 5",
            prepared.nonce_account, prepared.nonce_account
        )),
    }
    let count = |o: RowOutcome| rows.iter().filter(|r| r.outcome == o).count();
    let (accepted, refused, failed) = (count(RowOutcome::Accepted), count(RowOutcome::RefusedAfterParse), count(RowOutcome::Failed));
    let code = if moved.is_some() {
        EXIT_NONCE_MOVED
    } else if failed > 0 {
        EXIT_LANE_FAILED
    } else {
        EXIT_OK
    };
    // ---- the verdicts and the two other files; no suggestion from a round that ended in the alarm
    let verdicts = if moved.is_some() { BTreeMap::new() } else { accepts_v1_verdicts(&rows, &prepared.lanes_by_relay, &inp.stamp) };
    let summary = summary_json(inp, &prepared, &rows, &verdicts, code, moved.as_deref());
    let summary_path = args.out.join(format!("summary_{}.json", inp.stamp));
    match std::fs::write(&summary_path, serde_json::to_string_pretty(&summary).unwrap_or_default()) {
        Ok(()) => files.push(summary_path),
        Err(e) => {
            write_failed.get_or_insert(format!("{}: {e}", summary_path.display()));
        }
    }
    if moved.is_none() {
        let suggested_path = args.out.join("accepts_v1.suggested.json");
        match std::fs::write(&suggested_path, serde_json::to_string_pretty(&suggested_json(inp, &prepared, &verdicts, &rows_path)).unwrap_or_default()) {
            Ok(()) => files.push(suggested_path),
            Err(e) => {
                write_failed.get_or_insert(format!("{}: {e}", suggested_path.display()));
            }
        }
    } else {
        say("no accepts_v1 suggestion is written from a round that ended in the alarm");
    }
    let failed_lanes: std::collections::BTreeSet<&str> = rows.iter().filter(|r| !r.outcome.ok()).map(|r| r.lane.as_str()).collect();
    say(&format!(
        "{} copies sent through {} lane{}: {accepted} accepted, {refused} refused after parse, {failed} failed{}",
        rows.len(),
        prepared.work.len(),
        if prepared.work.len() == 1 { "" } else { "s" },
        if failed_lanes.is_empty() { String::new() } else { format!(" — lanes with a failed copy: {}", failed_lanes.into_iter().collect::<Vec<_>>().join(", ")) }
    ));
    for f in &files {
        say(&format!("→ {}", f.display()));
    }
    let code = match &write_failed {
        Some(e) if code != EXIT_NONCE_MOVED => {
            say(&format!("probe-lanes: an output file could not be written ({e}); the rows are in the lines above"));
            EXIT_USAGE
        }
        _ => code,
    };
    ProbeOutcome { code, refusal: None, copies_built, rows, verdicts, files }
}

// ------------------------------------------------------------------ the output files

/// `summary_<stamp>.json`: what was probed, what came back per lane, the exit code.
fn summary_json(inp: &ProbeInputs<'_>, p: &Prepared, rows: &[ProbeRow], verdicts: &BTreeMap<String, V1Verdict>, code: u8, moved: Option<&str>) -> Value {
    let lanes: Vec<Value> = p
        .work
        .iter()
        .map(|(job, _)| {
            let of: Vec<&ProbeRow> = rows.iter().filter(|r| r.lane == job.lane.relay).collect();
            let outcomes = |e: ProbeEnvelope| -> Vec<&'static str> { of.iter().filter(|r| r.envelope == e).map(|r| r.outcome.as_str()).collect() };
            let reused: Vec<u32> = of.iter().filter(|r| !r.cold).map(|r| r.rtt_us).collect();
            json!({
                "lane": job.lane.relay,
                "relay": job.relay,
                "protocol": if job.lane.protocol == Protocol::Quic { "quic" } else { "http_jsonrpc" },
                "wire": wire_name(&job.lane),
                "endpoint": job.lane.endpoint,
                "fees_of": job.fees_of,
                "paths": job.targets.iter().map(|t| t.path.clone()).collect::<Vec<_>>(),
                "legacy": outcomes(ProbeEnvelope::Legacy),
                "v1": outcomes(ProbeEnvelope::V1),
                "statuses": of.iter().map(|r| r.status).collect::<Vec<_>>(),
                "rtt_cold_us": of.iter().find(|r| r.cold).map(|r| r.rtt_us),
                "total_cold_us": of.iter().find(|r| r.cold).map(|r| r.total_us),
                "rtt_reused_us": reused,
                "quic_connects": of.iter().filter(|r| r.reconnected == Some(true)).count(),
            })
        })
        .collect();
    let count = |o: RowOutcome| rows.iter().filter(|r| r.outcome == o).count();
    json!({
        "stamp": inp.stamp,
        "bot_version": crate::BOT_VERSION,
        "config": inp.config_path.display().to_string(),
        "engine_sha256": inp.engine.sha256,
        "mint": inp.args.mint.to_string(),
        "nonce_account": p.nonce_account.to_string(),
        "nonce_value": b58(&p.current),
        "nonce_after": match moved { None => "unchanged".to_string(), Some(why) => why.to_string() },
        "slot": p.slot,
        "guard_deadline_slot": probe_deadline(p.slot),
        "envelopes": p.envelopes,
        "lanes_probed": p.work.len(),
        "lanes_of_the_config": inp.lanes.len(),
        "copies_sent": rows.len(),
        "outcomes": { "accepted": count(RowOutcome::Accepted), "refused_after_parse": count(RowOutcome::RefusedAfterParse), "failed": count(RowOutcome::Failed) },
        "exit_code": code,
        "lanes": lanes,
        "accepts_v1": verdicts,
    })
}

/// `accepts_v1.suggested.json`: per relay, the two keys an operator copies into
/// `relays.<name>` of the config — by hand; the probe never edits a config.
fn suggested_json(inp: &ProbeInputs<'_>, p: &Prepared, verdicts: &BTreeMap<String, V1Verdict>, rows_path: &Path) -> Value {
    json!({
        "_read_me": "Suggested relays.<name>.accepts_v1 / accepts_v1_source from one stale-nonce probe round. Copy a relay's two keys into the config by hand, and only where accepts_v1 is true. true = every lane of that relay took both copies in BOTH envelopes (accepted, or refused with a text that names the blockhash or the nonce). It shows the relay's front door, not a landed v1 copy.",
        "stamp": inp.stamp,
        "config": inp.config_path.display().to_string(),
        "rows": rows_path.display().to_string(),
        "envelopes_sent": p.envelopes,
        "relays": verdicts,
    })
}
