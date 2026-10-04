//! The stale-nonce lane probe — `hft-bot probe-lanes` (review 2026-10-03, surface E, question 8;
//! built 2026-10-04 from the reviewer's draft, `docs/review_2026-10-03/E_relays/patches/`).
//! No live run before every send lane of the live config has passed it
//! (`docs/NEXT_SESSION.md` item 1, `deploy/VPS_RUNBOOK.md` section C).
//!
//! ```text
//! hft-bot --config bot/config.live_tiers.json probe-lanes \
//!     --mint <a live, uncompleted pump mint>         # the coin the copies are built for (read, never bought)
//!     [--nonce-account <pubkey>]                     # default: keys.nonce_pool[0]
//!     [--lanes node1_fra,helius_sender_fra/swqos,…]  # default: every lane of the config
//!     [--envelopes legacy,v1]                        # default: both (v1 only when the engine carries the loaded-data key)
//!     [--out bot/out_probe_lanes]                    # probe_<stamp>.jsonl, summary_<stamp>.json, accepts_v1.suggested.json
//!     [--yes]                                        # without it: the plan and every safety check, nothing sent
//! ```
//! Exit codes: **0** every lane accepted or refused after parse (a dry run: every check passed);
//! **1** at least one lane failed (auth, framing, transport, a refusal that names neither the
//! blockhash nor the nonce); **2** a bad flag or an unreadable file; **3** a safety check refused —
//! nothing was sent; **4** ALARM — the nonce account moved during the probe, or could not be read
//! afterwards.
//!
//! **What it proves, per lane of a live config.**  A BUY copy built by the SAME builder as a live
//! copy (`templates::BuyCopyBuilder`), with the tip account, tip and priority a live copy of that
//! lane carries (`burst::burst_targets` for a burst path, the engine's sell tip and rung on a lane
//! only sells use, no tip on the service lane), sent through the lane's own client
//! (`relay::wire::lanes_from_config`: endpoint, method, key; `http.rs` / `quic.rs`: the bytes on
//! the wire), reaches the relay, passes its transport, its authentication, its framing, its parse
//! of the envelope and any STATIC check it runs on the bytes (Sender's mandatory tip and priority
//! fee, bloXroute's and Nozomi's tip) — and what the relay answers: the HTTP or QUIC status, the
//! body, the round trip on a cold connection and on a reused one.  Each envelope (legacy, v1) is
//! sent: the v1 rows are the evidence `relays.<name>.accepts_v1` needs.
//!
//! **What it does NOT prove.**  Anything a relay decides by EXECUTING the transaction: a relay that
//! simulates stops at the nonce check, before it ever looks at the tip, so "refused after parse"
//! proves the wire and the format, not that the tip would satisfy an auction (a relay that
//! simulates on a FRESH blockhash gets past the nonce and stops at the guard's passed deadline
//! or at pump's floor instead: the same proof, read the same way — `classify`).  Nothing about
//! landing, about a tip a relay drops in silence (node1's 0.002 SOL floor, `docs/RELAY_FACTS.md`),
//! or about a leader's view of v1.  A front door that accepts a v1 transaction is necessary, not
//! sufficient — and a relay that answers before it parses (Nozomi's API v2: `200`, empty body)
//! says less than one that answers the signature.  And a probe copy is always a BUY: on a lane
//! that carries only sells (`jito_fra` with the burst) it is a BUY with the sell's tip and
//! priority — the lane, not the sell template; a lane that carries buys and sells is probed with
//! the buy's fees.
//!
//! **Why the copy can never land (the construction).**  Every probe copy is a durable-nonce
//! transaction — ix0 is `AdvanceNonceAccount(nonce_account, hot)`, the BUY template's own ix0 —
//! whose `recent_blockhash` field is
//!
//! ```text
//!   probe_value = sha256("hft-bot/stale-nonce-probe/v1" ‖ nonce_account ‖ current_value ‖ stamp ‖ k)
//! ```
//!
//! The runtime (Agave `check_transaction_age`, Firedancer's equivalent) takes a transaction only
//! if its `recent_blockhash` is (a) in the bank's recent-blockhash queue, or (b) — ix0 being
//! `AdvanceNonceAccount` — equal to the durable nonce the named account stores NOW.  A durable
//! nonce is `sha256("DURABLE_NONCE" ‖ blockhash)` and a blockhash is a proof-of-history hash; the
//! probe value is a SHA-256 under another domain prefix, so it equals neither unless SHA-256
//! collides.  Neither holds → `BlockhashNotFound` at the leader's age check, BEFORE fee
//! collection: no fee, no tip, no nonce advance, nothing in a block.  Every value the account
//! will ever store is the hash of a later blockhash, so a value it does not hold now cannot
//! become current later: there is no race between the safety read and the send.
//!
//! **Defence in depth**, should the construction ever be wrong: (2) the guard's `deadline_slot`
//! is `PROBE_DEADLINE_PAST_SLOTS` (1,000) slots in the PAST, so the guard instruction reverts the
//! whole transaction — the buy and the tip with it (`program/src/guard.rs`: `slot > deadline` →
//! 211); (3) the buy asks for `u64::MAX` tokens at least (`min_tokens_out`), which pump refuses on
//! any curve; and the size is 0.001 SOL.  The worst case is then one base fee plus that copy's
//! priority fee, and the after-read shows the nonce moved (exit 4).
//!
//! **Safety checks — all before the first byte goes to a relay; any failure is exit 3, nothing sent.**
//! 1. A LIVE config (`mode.shadow = false`) that passes the live rules, an engine that allows a
//!    live buy, the hot key, the `live` feature.
//! 2. No bot runs on the config's `paths.out_dir`: the probe takes the run's own lock
//!    (`config::OUT_DIR_LOCK_FILE`) and holds it for the round, and the metrics socket must refuse.
//!    A KILL or HALT file there does not matter — the probe is not a run — and is only reported.
//! 3. The nonce account is in `keys.nonce_pool`, exists, is owned by the System program, is an
//!    initialised nonce whose authority is the hot key — read at processed, confirmed and
//!    finalized, and the three reads agree (a value that still differs between them was advanced
//!    in the last seconds: something is using the account).
//! 4. Every probe value differs from the account's value at all three reads and from
//!    `getLatestBlockhash`.
//! 5. Every built copy, re-read from the very bytes a relay would receive: `recent_blockhash` is
//!    its probe value, ix0 is `AdvanceNonceAccount` on that account by the hot key, the signature
//!    verifies, the guard's deadline is in the past and sits before the buy, the buy is 0.001 SOL
//!    for `u64::MAX` tokens, the tip and the priority are the lane's.
//! 6. After the round the nonce account is read again; a changed or unreadable value is exit 4.
//!
//! **Pacing.**  The copies go out one at a time, and after each one nothing is sent for that
//! lane's gap (`gap_for`): 1.1 s after a copy to a 1-request-per-second relay (Jito), 1.5 / tps
//! otherwise, 1.1 s for a per-minute budget (bloXroute's 60).  One copy at a time means no
//! relay ever sees two of ours closer than its own gap, whichever lanes they came through and
//! however its limit is scoped (per region, per IP, per account).  A node1 lane whose connect
//! failed keeps its reconnect gate shut (1 s, then 2 s, 4 s …): the probe waits it out, so a row
//! is always the relay's answer and never the gate's.  The probe opens its own lane objects and
//! never the bot's rate buckets; it pins no core and takes no core lock.
//!
//! **Cost.**  No SOL.  About 11 RPC credits (nine reads before, two after); one bloXroute credit
//! per bloXroute copy (twelve on the shipped table, of 60 a minute); about 75 s for the shipped
//! 35 lanes in both envelopes.
//!
//! Layout: this file holds the construction, the checks, the plan, the lane round and the
//! verdicts; `probe/run.rs` the chain reads, the driver and the output files; `probe_tests.rs`
//! the tests (offline: a loopback server, an injected reader).

mod run;

pub use run::{lanes_for_probe, run, AccountRead, ChainReads, ProbeArgs, ProbeInputs, ProbeOutcome, RpcReads};

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};
use solana_keypair::Keypair;
use solana_message::VersionedMessage;
use solana_pubkey::Pubkey;
use solana_transaction::versioned::{TransactionVersion, VersionedTransaction};

use super::{http::HttpLane, quic::QuicLane, LaneCfg, LaneStats, Protocol, RpcWire};
use crate::burst::{burst_targets, BurstPlan};
use crate::coin_addrs::CoinAddrs;
use crate::config::{redact, Config};
use crate::engine_json::EngineConfig;
use crate::landing::{nonce_authority_from_account, nonce_value_from_account, relay_targets, RelayTarget};
use crate::leader_map::Region;
use crate::streams::LiveClock;
use crate::templates::{Budget, Built, BuyCopyBuilder, BuyParams, CopyFees, CurveCtx, GuardArgs, Recipients, Role, Signing, Template, Tip, V1Config};
use crate::types::{EnvelopeKind, Lifetime, NonceLease};
use crate::wire::{self, layout::Global};

/// Domain prefix of every probe value (never `DURABLE_NONCE`, never a proof-of-history hash).
pub const PROBE_DOMAIN: &[u8] = b"hft-bot/stale-nonce-probe/v1";
/// The size every probe copy names: 0.001 SOL.
pub const PROBE_SOL_IN: u64 = 1_000_000;
/// The floor every probe copy names: more tokens than any curve holds (the third layer).
pub const PROBE_MIN_TOKENS_OUT: u64 = u64::MAX;
/// How far in the past the guard's deadline is set (the second layer): 1,000 slots, ~400 s.
pub const PROBE_DEADLINE_PAST_SLOTS: u64 = 1_000;
/// The intent id the copies' tip accounts and fee recipients rotate on: far above any live id.
/// The whole round is one intent's set of targets, so no two lanes share a tip account that a
/// live intent would not share.  The probe writes no book, no journal and no `nonces.json`.
pub const PROBE_INTENT_ID: u64 = 9_000_000_000;
/// Copies per lane and envelope.  The lane's very first copy finds it cold; every later one
/// (the second of that envelope, both of the next) the connection the first one opened.
pub const ATTEMPTS: usize = 2;
/// The commitments the nonce account is read at before anything is built.
pub const COMMITMENTS: [&str; 3] = ["processed", "confirmed", "finalized"];

pub const EXIT_OK: u8 = 0;
pub const EXIT_LANE_FAILED: u8 = 1;
pub const EXIT_USAGE: u8 = 2;
pub const EXIT_REFUSED: u8 = 3;
pub const EXIT_NONCE_MOVED: u8 = 4;

/// The envelope a probe copy is built in (`landing.envelope` spellings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProbeEnvelope {
    Legacy,
    V1,
}

impl ProbeEnvelope {
    pub fn parse(s: &str) -> Option<ProbeEnvelope> {
        match s.trim() {
            "legacy" => Some(ProbeEnvelope::Legacy),
            "v1" => Some(ProbeEnvelope::V1),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            ProbeEnvelope::Legacy => "legacy",
            ProbeEnvelope::V1 => "v1",
        }
    }

    pub const fn kind(self) -> EnvelopeKind {
        match self {
            ProbeEnvelope::Legacy => EnvelopeKind::Legacy,
            ProbeEnvelope::V1 => EnvelopeKind::V1,
        }
    }
}

/// Why the probe refused to send anything (exit 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeRefusal {
    /// not a live config with live keys on a live build (check 1)
    NotLive(String),
    /// a bot holds the config's out_dir, or its metrics socket answers (check 2)
    BotRunning { how: String },
    /// `--nonce-account` is not one of `keys.nonce_pool` (check 3)
    NotInPool { account: Pubkey },
    NonceAccountMissing { commitment: &'static str },
    NotANonceAccount { commitment: &'static str, why: String },
    WrongAuthority { commitment: &'static str, have: Pubkey, want: Pubkey },
    /// the account's value differs between the commitments: it was advanced seconds ago
    NonceInMotion,
    /// a probe value equals a value the account holds, or the latest blockhash: it could land (check 4)
    ProbeValueIsCurrent { which: &'static str },
    /// a built copy is not the durable-nonce transaction the probe may send (check 5)
    CopyNotProbeSafe { lane: String, why: String },
    /// the coin cannot carry a BUY (completed, mayhem, not a pump coin, not SOL-quoted)
    MintNotUsable(String),
    /// a check could not be made (a chain read failed, the run lock could not be opened)
    CheckFailed(String),
    /// no lane is left to probe
    NothingToProbe(String),
}

impl std::fmt::Display for ProbeRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProbeRefusal::NotLive(why) => write!(f, "not a live config with live keys: {why}"),
            ProbeRefusal::BotRunning { how } => write!(f, "a bot is running on this config's out_dir ({how}): it could advance the same nonce during the probe — stop it first"),
            ProbeRefusal::NotInPool { account } => write!(f, "the nonce account {account} is not in keys.nonce_pool"),
            ProbeRefusal::NonceAccountMissing { commitment } => write!(f, "the nonce account does not exist (read at {commitment}): keys.nonce_pool names an account that was never created or was closed"),
            ProbeRefusal::NotANonceAccount { commitment, why } => write!(f, "the account is not an initialised nonce account (read at {commitment}): {why}"),
            ProbeRefusal::WrongAuthority { commitment, have, want } => write!(f, "the nonce account's authority is {have}, not the hot key {want} (read at {commitment})"),
            ProbeRefusal::NonceInMotion => write!(f, "the nonce account's value differs between processed, confirmed and finalized: it was advanced in the last seconds — something is using it; wait half a minute and run again"),
            ProbeRefusal::ProbeValueIsCurrent { which } => write!(f, "a probe value equals {which}: such a copy could land"),
            ProbeRefusal::CopyNotProbeSafe { lane, why } => write!(f, "lane {lane}: the built copy is not a probe copy ({why})"),
            ProbeRefusal::MintNotUsable(why) => write!(f, "--mint cannot carry a BUY copy: {why} — pick a live pump.fun coin whose curve has not completed"),
            ProbeRefusal::CheckFailed(why) => write!(f, "a safety check could not be made: {why}"),
            ProbeRefusal::NothingToProbe(why) => write!(f, "nothing to probe: {why}"),
        }
    }
}

// ------------------------------------------------------------------ the probe value and the nonce

/// The k-th probe value of a run: domain-separated, so it is never a durable nonce or a blockhash.
pub fn probe_value(account: &Pubkey, current: &[u8; 32], stamp: &str, k: u32) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(PROBE_DOMAIN);
    h.update(account.as_ref());
    h.update(current);
    h.update(stamp.as_bytes());
    h.update(k.to_le_bytes());
    h.finalize().into()
}

/// One read of the nonce account at a commitment: `None` = the account does not exist there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonceRead {
    pub commitment: &'static str,
    pub account: Option<AccountRead>,
}

/// The value one read shows, when it is an initialised nonce of the System program whose
/// authority is `hot` — else the refusal that names what is wrong (check 3).
pub fn nonce_value_of(read: &NonceRead, hot: &Pubkey) -> Result<[u8; 32], ProbeRefusal> {
    let commitment = read.commitment;
    let Some(acc) = read.account.as_ref() else { return Err(ProbeRefusal::NonceAccountMissing { commitment }) };
    if acc.owner != wire::SYSTEM {
        return Err(ProbeRefusal::NotANonceAccount { commitment, why: format!("it is owned by {}, not the System program", acc.owner) });
    }
    let (Some(value), Some(authority)) = (nonce_value_from_account(&acc.data), nonce_authority_from_account(&acc.data)) else {
        return Err(ProbeRefusal::NotANonceAccount { commitment, why: format!("{} bytes that are not a current-version, initialised nonce", acc.data.len()) });
    };
    if authority != *hot {
        return Err(ProbeRefusal::WrongAuthority { commitment, have: authority, want: *hot });
    }
    Ok(value)
}

/// Check 3: the account is a pool nonce of the hot key at every read, and the reads agree.
/// Returns the one value the account holds.
pub fn check_nonce(account: &Pubkey, pool: &[Pubkey], hot: &Pubkey, reads: &[NonceRead]) -> Result<[u8; 32], ProbeRefusal> {
    if !pool.contains(account) {
        return Err(ProbeRefusal::NotInPool { account: *account });
    }
    let mut current: Option<[u8; 32]> = None;
    for r in reads {
        let v = nonce_value_of(r, hot)?;
        match current {
            None => current = Some(v),
            Some(c) if c != v => return Err(ProbeRefusal::NonceInMotion),
            Some(_) => {}
        }
    }
    current.ok_or(ProbeRefusal::NonceAccountMissing { commitment: "processed" })
}

/// Check 4: no probe value is a value the account holds at any read, nor the latest blockhash.
pub fn check_probe_values(values: &[[u8; 32]], held: &[(&'static str, [u8; 32])], latest_blockhash: &[u8; 32]) -> Result<(), ProbeRefusal> {
    for v in values {
        if let Some((which, _)) = held.iter().find(|(_, h)| h == v) {
            return Err(ProbeRefusal::ProbeValueIsCurrent { which });
        }
        if v == latest_blockhash {
            return Err(ProbeRefusal::ProbeValueIsCurrent { which: "the latest blockhash" });
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ the plan: one job per lane

/// Whose fees a lane's probe copies carry — what a LIVE copy on that lane carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FeesOf {
    /// a path of the engine's burst table: its tip account, tip and priority
    BurstBuy,
    /// a BUY on an engine relay (a config without the burst)
    Buy,
    /// a lane only sells use with the burst (`jito_fra`): the sell's tip and rung
    Sell,
    /// the service lane outside the burst: no tip, no priority, as a RECLAIM
    Service,
}

impl FeesOf {
    /// In the plan's words.
    pub const fn describe(self) -> &'static str {
        match self {
            FeesOf::BurstBuy => "the burst's BUY",
            FeesOf::Buy => "the BUY",
            FeesOf::Sell => "the SELL (only sells use this lane)",
            FeesOf::Service => "the service sends",
        }
    }
}

/// One lane of the config and what its probe copies carry.
#[derive(Debug, Clone)]
pub struct LaneJob {
    pub lane: LaneCfg,
    /// the config relay the lane belongs to (`relays.<relay>`)
    pub relay: String,
    /// one target per path a live copy takes through this lane, in the table's order: a burst
    /// lane's fixed path, and the leader path where the leader's region resolves here.  The
    /// lane's copies rotate over them.
    pub targets: Vec<RelayTarget>,
    pub fees_of: FeesOf,
}

/// The targets a live copy on `lane` carries (see `FeesOf`).
fn targets_for_lane(lane: &str, engine: &EngineConfig, burst: Option<&BurstPlan>, tips: &BTreeMap<String, Vec<Pubkey>>, placeholder: Pubkey) -> (Vec<RelayTarget>, FeesOf) {
    if let Some(b) = burst {
        // no leader known (the fallback), then every region as the leader once: a regional lane
        // that only the leader path reaches is covered, and so is the leader path itself
        let mut found: Vec<RelayTarget> = Vec::new();
        for leader in std::iter::once(None).chain(Region::ALL.iter().copied().map(Some)) {
            for t in burst_targets(b, tips, placeholder, PROBE_INTENT_ID, leader, None).targets {
                if t.relay == lane && !found.iter().any(|f| f.path == t.path) {
                    found.push(t);
                }
            }
        }
        if !found.is_empty() {
            return (found, FeesOf::BurstBuy);
        }
    }
    if engine.landing.relays.iter().any(|r| r == lane) {
        let (template, rung, fees_of) = if burst.is_some() { (Template::Sell, engine.landing.priority_fee.1, FeesOf::Sell) } else { (Template::Buy, engine.landing.priority_fee.0, FeesOf::Buy) };
        return (relay_targets(&[lane.to_string()], tips, placeholder, &engine.landing.tips, template, PROBE_INTENT_ID, rung), fees_of);
    }
    (vec![RelayTarget { relay: lane.to_string(), path: lane.to_string(), region: String::new(), tip_account: Pubkey::default(), tip_lamports: 0, priority_fee_lamports: 0, placeholder: false, tipless: true }], FeesOf::Service)
}

/// One job per lane of `lanes` (the config's whole lane list, in its order).  A lane whose
/// target would tip the shadow placeholder is an error: the config lists no tip account for it.
pub fn plan_jobs(cfg: &Config, engine: &EngineConfig, burst: Option<&BurstPlan>, lanes: &[LaneCfg]) -> Result<Vec<LaneJob>, String> {
    let tips = cfg.relay_tip_accounts();
    let placeholder = cfg.shadow_tip_placeholder().map_err(|e| e.to_string())?;
    let mut jobs = Vec::with_capacity(lanes.len());
    for lane in lanes {
        let (targets, fees_of) = targets_for_lane(&lane.relay, engine, burst, &tips, placeholder);
        if let Some(t) = targets.iter().find(|t| t.placeholder) {
            return Err(format!("lane {} (path {}): relays.{}.tip_accounts is empty — the copy would tip the shadow placeholder, which is nobody's key", lane.relay, t.path, super::relay_of_lane(&lane.relay)));
        }
        jobs.push(LaneJob { lane: lane.clone(), relay: super::relay_of_lane(&lane.relay).to_string(), targets, fees_of });
    }
    Ok(jobs)
}

// ------------------------------------------------------------------ building one copy

/// What every copy of a round shares: the keys, the coin as the chain shows it, the engine's limits.
pub struct BuildCtx<'a> {
    pub hot: &'a Keypair,
    pub executor: Pubkey,
    pub nonce_account: Pubkey,
    /// the chain's slot at the reads (`getSlot`, processed)
    pub slot: u64,
    pub global: &'a Global,
    pub curve: &'a CurveCtx,
    pub addrs: &'a CoinAddrs,
    /// OUR `user_volume_accumulator` (`coin_addrs::HotAddrs`)
    pub uva: Pubkey,
    /// the live rent-exempt minimum of the seeded token account for the coin's token program
    pub rent_lamports: u64,
    /// the engine's `landing.cu_limit_buy` and buy rung (`landing.priority_fee_lamports.buy`)
    pub cu_limit: u32,
    pub rung: u64,
    /// the engine's `landing.loaded_data_limit_buy` for the coin's token program (v1 only)
    pub loaded_limit: Option<u32>,
}

/// The seed of the k-th probe copy: `prb` + nine digits.  A live seed is twelve hex characters
/// (`landing::seed_for`), so the token account a probe copy names can never be a live intent's.
pub fn probe_seed(k: u32) -> [u8; 12] {
    let s = format!("prb{:09}", k % 1_000_000_000);
    let mut out = [b'0'; 12];
    out.copy_from_slice(&s.as_bytes()[..12]);
    out
}

/// The guard deadline of a round: `PROBE_DEADLINE_PAST_SLOTS` behind the chain's slot.
pub fn probe_deadline(slot: u64) -> Option<u64> {
    slot.checked_sub(PROBE_DEADLINE_PAST_SLOTS).filter(|d| *d >= 2)
}

/// One probe copy for `target`, built as `runtime/build.rs` builds a live copy — the same
/// `BuyParams`, `BuyCopyBuilder::new` at the engine's rung, `build` with the target's own fees —
/// except: the nonce VALUE is `value` (the account is the real one), the guard deadline is in the
/// past (the builder's own window check is satisfied by naming the slot before it as the bot's),
/// the size is 0.001 SOL and the floor `u64::MAX`.
pub fn build_probe_copy(ctx: &BuildCtx<'_>, target: &RelayTarget, envelope: ProbeEnvelope, value: [u8; 32], k: u32) -> Result<Built, String> {
    let deadline_slot = probe_deadline(ctx.slot).ok_or_else(|| format!("the chain's slot {} is too low to set a deadline {PROBE_DEADLINE_PAST_SLOTS} slots in the past", ctx.slot))?;
    let seeds_used = BTreeSet::new();
    let params = BuyParams {
        sig: Signing { hot: ctx.hot, executor: ctx.executor, intent_id: PROBE_INTENT_ID, provisional: false, shadow: false },
        envelope: envelope.kind(),
        lifetime: Lifetime::Nonce(NonceLease { account: ctx.nonce_account, value, synthetic: false }),
        seed: probe_seed(k),
        seeds_used: &seeds_used,
        bot_slot: deadline_slot - 1,
        deadline_slot,
        guard: GuardArgs { tracked_min: 0, tracked: None },
        curve: ctx.curve,
        global: ctx.global,
        recipients: Recipients::rotate(ctx.global, PROBE_INTENT_ID),
        sol_in: PROBE_SOL_IN,
        t_quote: 1,
        min_tokens_out: PROBE_MIN_TOKENS_OUT,
        rent_lamports: ctx.rent_lamports,
        budget: Budget { cu_limit: ctx.cu_limit, priority_fee_lamports: ctx.rung },
        // not read by the copy builder: the copy's own fees are below
        tip: Tip { account: target.tip_account, lamports: target.tip_lamports },
        v1: V1Config { loaded_accounts_data_size_limit: ctx.loaded_limit },
        addrs: ctx.addrs,
        uva: ctx.uva,
    };
    let fees = CopyFees { priority_fee_lamports: target.priority_fee_lamports, tip: (!target.tipless).then_some(Tip { account: target.tip_account, lamports: target.tip_lamports }) };
    let mut built = BuyCopyBuilder::new(&params).and_then(|b| b.build(ctx.hot, &[fees])).map_err(|e| e.to_string())?;
    built.pop().map(|b| b.built).ok_or_else(|| "the builder returned no copy".to_string())
}

/// What check 5 holds one built copy to.
pub struct CopyExpect<'a> {
    pub lane: &'a str,
    pub hot: &'a Pubkey,
    pub executor: &'a Pubkey,
    pub nonce_account: &'a Pubkey,
    pub probe: &'a [u8; 32],
    pub slot: u64,
    pub target: &'a RelayTarget,
    pub envelope: ProbeEnvelope,
    pub cu_limit: u32,
}

fn u64_le(d: &[u8], at: usize) -> Option<u64> {
    d.get(at..at + 8).and_then(|b| b.try_into().ok()).map(u64::from_le_bytes)
}

/// Check 5 on one copy, read back from `built.wire` — the very bytes a relay would receive, not
/// the builder's own record of them.
pub fn check_probe_copy(built: &Built, e: &CopyExpect<'_>) -> Result<(), ProbeRefusal> {
    let bad = |why: &str| ProbeRefusal::CopyNotProbeSafe { lane: e.lane.to_string(), why: why.to_string() };
    let tx: VersionedTransaction = wincode::deserialize_exact(&built.wire).map_err(|_| bad("its wire bytes do not decode as one transaction"))?;
    // the envelope asked for
    let is_v1 = match tx.version() {
        TransactionVersion::Legacy(_) => false,
        TransactionVersion::Number(1) => true,
        TransactionVersion::Number(_) => return Err(bad("it is neither a legacy nor a v1 transaction")),
    };
    if is_v1 != (e.envelope == ProbeEnvelope::V1) {
        return Err(bad("its envelope is not the one asked for"));
    }
    let msg = &tx.message;
    let keys = msg.static_account_keys();
    let ixs = msg.instructions();
    let key_of = |i: u8| keys.get(i as usize);
    // the lifetime: the probe value, and nothing else
    if *msg.recent_blockhash() != solana_hash::Hash::new_from_array(*e.probe) {
        return Err(bad("its recent_blockhash is not its probe value"));
    }
    // ix0 = System.AdvanceNonceAccount [nonce (w), SysvarRecentBlockhashes, hot (s)]
    let ix0 = ixs.first().ok_or_else(|| bad("it has no instruction"))?;
    let advance = key_of(ix0.program_id_index) == Some(&wire::SYSTEM) && ix0.data == [4, 0, 0, 0] && ix0.accounts.len() == 3;
    if !advance {
        return Err(bad("ix0 is not AdvanceNonceAccount"));
    }
    if key_of(ix0.accounts[0]) != Some(e.nonce_account) || key_of(ix0.accounts[1]) != Some(&wire::SYSVAR_RECENT_BLOCKHASHES) || key_of(ix0.accounts[2]) != Some(e.hot) {
        return Err(bad("ix0 does not advance the probe's nonce account under the hot key"));
    }
    // signed by the hot key, once, and the signature is the message's
    if keys.first() != Some(e.hot) || msg.header().num_required_signatures != 1 || tx.signatures.len() != 1 {
        return Err(bad("it is not signed by the hot key alone"));
    }
    if !tx.signatures[0].verify(e.hot.as_ref(), &msg.serialize()) {
        return Err(bad("its signature does not verify"));
    }
    // the second layer: our guard, its deadline in the past, ahead of the buy
    let guard_at = ixs.iter().position(|ix| key_of(ix.program_id_index) == Some(e.executor)).ok_or_else(|| bad("it carries no guard instruction"))?;
    let guard = &ixs[guard_at];
    let deadline = (guard.data.len() == 17 && guard.data[0] == wire::OP_GUARD).then(|| u64_le(&guard.data, 1)).flatten().ok_or_else(|| bad("its guard instruction is not `guard`"))?;
    if e.slot.saturating_sub(deadline) < PROBE_DEADLINE_PAST_SLOTS {
        return Err(bad("its guard deadline is not in the past"));
    }
    // the buy: pump's buy_exact_sol_in, behind the guard, 0.001 SOL for u64::MAX tokens
    let buy_at = ixs.iter().position(|ix| key_of(ix.program_id_index) == Some(&wire::PUMP)).ok_or_else(|| bad("it carries no pump instruction"))?;
    let buy = &ixs[buy_at];
    if guard_at >= buy_at {
        return Err(bad("its guard does not sit before the buy"));
    }
    if buy.data.len() != 24 || buy.data[..8] != wire::BUY_EXACT_SOL_IN_DISC || u64_le(&buy.data, 8) != Some(PROBE_SOL_IN) || u64_le(&buy.data, 16) != Some(PROBE_MIN_TOKENS_OUT) {
        return Err(bad("its buy is not 0.001 SOL for u64::MAX tokens"));
    }
    // the lane's tip: one System transfer, last, to the target's account — or none on a tipless lane
    let transfers: Vec<usize> = ixs.iter().enumerate().filter(|(_, ix)| key_of(ix.program_id_index) == Some(&wire::SYSTEM) && ix.data.len() == 12 && ix.data[..4] == [2, 0, 0, 0]).map(|(i, _)| i).collect();
    if e.target.tipless {
        if !transfers.is_empty() {
            return Err(bad("a tipless lane's copy carries a transfer"));
        }
    } else {
        let ok = transfers.len() == 1
            && transfers[0] == ixs.len() - 1
            && ixs[transfers[0]].accounts.get(1).and_then(|i| key_of(*i)) == Some(&e.target.tip_account)
            && u64_le(&ixs[transfers[0]].data, 4) == Some(e.target.tip_lamports);
        if !ok {
            return Err(bad("its tip is not the lane's tip account and amount"));
        }
    }
    // the lane's priority, over the engine's CU limit
    let want = e.target.priority_fee_lamports;
    match msg {
        VersionedMessage::V1(m) => {
            if m.config.priority_fee != Some(want) || m.config.compute_unit_limit != Some(e.cu_limit) || m.config.loaded_accounts_data_size_limit.unwrap_or(0) == 0 {
                return Err(bad("its v1 config does not carry the lane's priority, the CU limit and a loaded-data limit"));
            }
        }
        _ => {
            let budget: Vec<&[u8]> = ixs.iter().filter(|ix| key_of(ix.program_id_index) == Some(&wire::COMPUTE_BUDGET)).map(|ix| ix.data.as_slice()).collect();
            let limit = budget.iter().find(|d| d.len() == 5 && d[0] == 2).map(|d| u32::from_le_bytes([d[1], d[2], d[3], d[4]]));
            let price = budget.iter().find(|d| d.len() == 9 && d[0] == 3).and_then(|d| u64_le(d, 1));
            if limit != Some(e.cu_limit) || price != Some(Budget { cu_limit: e.cu_limit, priority_fee_lamports: want }.cu_price_micro_lamports()) {
                return Err(bad("its compute budget does not carry the lane's priority over the CU limit"));
            }
        }
    }
    // and the builder's own record agrees on what ix0 is
    if built.record.map.index_of(Role::AdvanceNonce) != Some(0) || built.record.map.template != Template::Buy {
        return Err(bad("the builder did not record a nonce BUY"));
    }
    Ok(())
}

// ------------------------------------------------------------------ the rows

/// What a relay did with one copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RowOutcome {
    /// the relay took it (HTTP: the lane's own accept — a JSON-RPC `result`, a 2xx, a `signature`;
    /// QUIC: status 200)
    Accepted,
    /// the relay answered with a refusal that names what the PROBE made wrong with the copy — its
    /// lifetime (the blockhash, the nonce) or, from a relay that simulates on a fresh blockhash,
    /// the guard's passed deadline or pump's floor: it parsed the copy and judged it — the wire,
    /// the key and the envelope are proven
    RefusedAfterParse,
    /// anything else: no answer, an auth or framing refusal, a rate limit, a text that names
    /// neither — read the status and the body
    Failed,
}

impl RowOutcome {
    pub const fn ok(self) -> bool {
        matches!(self, RowOutcome::Accepted | RowOutcome::RefusedAfterParse)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            RowOutcome::Accepted => "accepted",
            RowOutcome::RefusedAfterParse => "refused_after_parse",
            RowOutcome::Failed => "failed",
        }
    }
}

/// The statuses that are never "refused after parse", whatever the text says: the relay turned
/// the REQUEST away (the key, the path, the method, the rate), not the transaction.
const NOT_A_PARSE_REFUSAL: [u16; 5] = [401, 403, 404, 405, 429];

/// Whether a refusal's text names one of the three things the probe itself made wrong with the
/// copy.  (1) Its lifetime: the word `blockhash` or `nonce` — what a relay that looks the copy
/// up or simulates it reports (`Blockhash not found`, `BlockhashNotFound`, a nonce error).
/// (2) and (3), from a relay that simulates with the blockhash REPLACED by a fresh one and so
/// gets past the lifetime: the guard's passed deadline, our program's custom error 211 (`0xd3`),
/// or pump's `TooLittleTokensReceived`, custom error 6042 (`0x179a`).  Deliberately narrow: a
/// text that says only `expired` may be about a key, and a custom error with another code is
/// something the probe did not plan — both are failures to be read.
fn names_the_probes_own_fault(said: &str) -> bool {
    let said = said.to_ascii_lowercase();
    if said.contains("blockhash") || said.contains("nonce") {
        return true;
    }
    // the code as a whole word within a few words of `custom` (`custom program error: 0xd3`,
    // `{"Custom":211}`): a slot or an amount that merely contains the digits does not count
    said.match_indices("custom").any(|(at, _)| {
        let tail: String = said[at..].chars().take(40).collect();
        tail.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| matches!(word, "0xd3" | "211" | "0x179a" | "6042"))
    })
}

/// The outcome of one copy from the lane's own verdict, the status and what the relay said.
pub fn classify(accepted: bool, status: u16, said: &str) -> RowOutcome {
    if accepted {
        return RowOutcome::Accepted;
    }
    if status == 0 || NOT_A_PARSE_REFUSAL.contains(&status) {
        return RowOutcome::Failed;
    }
    if names_the_probes_own_fault(said) {
        RowOutcome::RefusedAfterParse
    } else {
        RowOutcome::Failed
    }
}

/// `text` with every secret of `secrets` (the Helius key, each lane's own key or header) and
/// every `api-key=` style query value replaced, cut to `max` characters.
pub fn scrub(text: &str, secrets: &[String], max: usize) -> String {
    let mut out = redact(text, None);
    for s in secrets.iter().filter(|s| !s.is_empty()) {
        out = out.replace(s.as_str(), "<redacted>");
    }
    out.chars().take(max).collect()
}

/// What one probe copy produced — one JSON line of `probe_<stamp>.jsonl`.
#[derive(Debug, Clone, Serialize)]
pub struct ProbeRow {
    pub stamp: String,
    pub lane: String,
    pub relay: String,
    /// `http_jsonrpc` | `quic`, and the lane's wire form (`SendTransaction`, `SendBundle`, …)
    pub protocol: &'static str,
    pub wire: String,
    pub path: String,
    pub fees_of: FeesOf,
    pub envelope: ProbeEnvelope,
    /// 0 or 1 within the envelope
    pub attempt: u8,
    /// the lane's first copy of the round — the one that has to make the lane's connection; a
    /// later copy finds it open when the relay kept it (and after a failed connect makes its own)
    pub cold: bool,
    pub sig: String,
    pub tip_account: String,
    pub tip_lamports: u64,
    pub priority_fee_lamports: u64,
    pub bytes_len: usize,
    pub outcome: RowOutcome,
    pub status: u16,
    /// what the relay answered, redacted, at most 400 characters (an accept's body too: the
    /// signature, the bundle id)
    pub body: String,
    /// the lane's own error text (a transport error, the JSON-RPC message), redacted
    pub error: String,
    /// from the hand-off to the transport to the reply: on an HTTP lane's cold copy the TCP and
    /// TLS handshakes are inside it; on QUIC the connect is not (see `total_us`)
    pub rtt_us: u32,
    /// the whole call, a QUIC connect and login included
    pub total_us: u32,
    /// QUIC: this copy made a connection (the lane's first always does); `None` on HTTP, where
    /// the client hides it — compare the cold and the reused round trips
    pub reconnected: Option<bool>,
    /// QUIC: 1 when the copy was re-sent on a fresh connection
    pub retries: u8,
    pub unix_ns: u64,
}

/// One copy of the round: its envelope, its target, the signed bytes.
pub struct ProbeCopy {
    pub envelope: ProbeEnvelope,
    pub attempt: u8,
    pub target: RelayTarget,
    pub built: Built,
}

// ------------------------------------------------------------------ pacing

/// The quiet time after one copy on `cfg`'s lane (module docs, "Pacing"): at least 1.1 s for a
/// relay that takes one request a second (Jito) or counts by the minute (bloXroute: 60 / minute
/// → one copy every 1.1 s is 55), 1.5 / tps for any other limit, 100 ms where none is declared.
pub fn gap_for(cfg: &LaneCfg) -> Duration {
    let ms = match (cfg.rate_limit_per_minute, cfg.rate_limit_tps) {
        (Some(per_minute), _) => (66_000 / u64::from(per_minute.max(1))).max(1_100),
        (None, Some(tps)) if tps <= 1 => 1_100,
        (None, Some(tps)) => (1_500 / u64::from(tps)).max(50),
        (None, None) => 100,
    };
    Duration::from_millis(ms)
}

/// One copy at a time, and after each nothing goes out before its lane's gap has passed.
#[derive(Debug, Default)]
pub struct Pacer {
    not_before: Option<tokio::time::Instant>,
}

impl Pacer {
    pub async fn wait(&self) {
        if let Some(t) = self.not_before {
            tokio::time::sleep_until(t).await;
        }
    }

    pub fn sent(&mut self, gap: Duration) {
        self.not_before = Some(tokio::time::Instant::now() + gap);
    }
}

// ------------------------------------------------------------------ the lane round

fn micros(ns: u64) -> u32 {
    u32::try_from(ns / 1_000).unwrap_or(u32::MAX)
}

/// The copies of one lane, one after the other through ONE lane object — the one `LiveSender`
/// would run (`HttpLane::new` / `QuicLane::new` on the same `LaneCfg`), so the URL, the method,
/// the headers, the pool and the QUIC login are the live ones.  The first copy finds the lane
/// cold, the rest its reused connection.  Never through the bot's rate bucket: `pacer` keeps
/// every relay inside its budget instead.
pub async fn probe_lane(job: &LaneJob, copies: &[ProbeCopy], pacer: &mut Pacer, clock: &LiveClock, secrets: &[String], stamp: &str) -> Vec<ProbeRow> {
    enum Transport {
        Http(HttpLane),
        Quic(Box<QuicLane>),
    }
    let cfg = &job.lane;
    let transport = match cfg.protocol {
        Protocol::HttpJsonRpc => Transport::Http(HttpLane::new(cfg)),
        Protocol::Quic => Transport::Quic(Box::new(QuicLane::new(cfg))),
    };
    let stats = LaneStats::default();
    let gap = gap_for(cfg);
    let mut rows = Vec::with_capacity(copies.len());
    for (n, copy) in copies.iter().enumerate() {
        pacer.wait().await;
        // a QUIC lane whose last connect failed keeps its reconnect gate shut for 1 s, then 2 s,
        // 4 s … (`quic::ConnGate`); a live copy fails on a shut gate at once, the probe waits it
        // out so that every row is the relay's own answer, never the gate's
        if let Transport::Quic(q) = &transport {
            if let Some(left) = q.gate_left().await {
                tokio::time::sleep(left + Duration::from_millis(20)).await;
            }
        }
        let reconnects_before = stats.reconnects.load(std::sync::atomic::Ordering::Relaxed);
        let call_ns = clock.mono_ns();
        let (attempt, body) = match &transport {
            Transport::Http(h) => h.send_with_body(&copy.built.wire, clock).await,
            Transport::Quic(q) => q.send_with_body(&copy.built.wire, &stats, clock).await,
        };
        let (unix_ns, reply_ns) = clock.stamp();
        pacer.sent(gap);
        let reconnected = match &transport {
            Transport::Quic(_) => Some(stats.reconnects.load(std::sync::atomic::Ordering::Relaxed) > reconnects_before),
            Transport::Http(_) => None,
        };
        let body = scrub(&body, secrets, 400);
        let error = scrub(&attempt.error, secrets, 400);
        let outcome = classify(attempt.accepted, attempt.status, &format!("{error} {body}"));
        rows.push(ProbeRow {
            stamp: stamp.to_string(),
            lane: cfg.relay.clone(),
            relay: job.relay.clone(),
            protocol: if cfg.protocol == Protocol::Quic { "quic" } else { "http_jsonrpc" },
            wire: wire_name(cfg),
            path: copy.target.path.clone(),
            fees_of: job.fees_of,
            envelope: copy.envelope,
            attempt: copy.attempt,
            cold: n == 0,
            sig: copy.built.tx.signatures.first().map(|s| bs58::encode(s.as_ref()).into_string()).unwrap_or_default(),
            tip_account: if copy.target.tipless { String::new() } else { copy.target.tip_account.to_string() },
            tip_lamports: copy.target.tip_lamports,
            priority_fee_lamports: copy.target.priority_fee_lamports,
            bytes_len: copy.built.wire.len(),
            outcome,
            status: attempt.status,
            body,
            error,
            rtt_us: attempt.wire.map(|w| micros(reply_ns.saturating_sub(w.mono_ns))).unwrap_or(0),
            total_us: micros(reply_ns.saturating_sub(call_ns)),
            reconnected,
            retries: attempt.retries,
            unix_ns,
        });
    }
    rows
}

/// The lane's wire form, as the rows and the plan name it.
pub fn wire_name(cfg: &LaneCfg) -> String {
    match (&cfg.protocol, cfg.wire) {
        (Protocol::Quic, _) => "node1_quic".to_string(),
        (_, RpcWire::SendTransaction) => if cfg.skip_preflight { "sendTransaction(skipPreflight)" } else { "sendTransaction" }.to_string(),
        (_, RpcWire::SendBundle) => "sendBundle".to_string(),
        (_, RpcWire::NozomiV2) => "nozomi_v2".to_string(),
        (_, RpcWire::BloxrouteText) => "bloxroute_plain_text".to_string(),
    }
}

// ------------------------------------------------------------------ the accepts_v1 suggestion

/// What the probe suggests for one relay's `accepts_v1` — written to `accepts_v1.suggested.json`
/// for the operator to copy; the probe never edits a config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct V1Verdict {
    pub accepts_v1: bool,
    /// the text for `relays.<name>.accepts_v1_source` when true; why not when false
    pub accepts_v1_source: String,
}

/// One verdict per relay of `lanes_by_relay` (EVERY lane of the config, not only the probed
/// ones).  `accepts_v1: true` only when every lane of the relay sent both copies in BOTH
/// envelopes and every one of them was accepted or refused after parse: the config's key is per
/// relay, so one lane left out (a `--lanes` subset) or one lane that fails leaves the relay
/// uncleared, and a lane that refuses the legacy copy too proves nothing about v1.
pub fn accepts_v1_verdicts(rows: &[ProbeRow], lanes_by_relay: &BTreeMap<String, Vec<String>>, stamp: &str) -> BTreeMap<String, V1Verdict> {
    let mut out = BTreeMap::new();
    for (relay, lanes) in lanes_by_relay {
        let mut missing: Vec<String> = Vec::new();
        let (mut legacy_ok, mut v1_ok, mut total) = (0usize, 0usize, 0usize);
        for lane in lanes {
            for env in [ProbeEnvelope::Legacy, ProbeEnvelope::V1] {
                let of: Vec<&ProbeRow> = rows.iter().filter(|r| r.lane == *lane && r.envelope == env).collect();
                let ok = of.iter().filter(|r| r.outcome.ok()).count();
                total += ATTEMPTS;
                match env {
                    ProbeEnvelope::Legacy => legacy_ok += ok,
                    ProbeEnvelope::V1 => v1_ok += ok,
                }
                if of.len() < ATTEMPTS {
                    missing.push(format!("{lane}: {} not probed", env.as_str()));
                } else if ok < of.len() {
                    let first = of.iter().find(|r| !r.outcome.ok()).map(|r| format!("status {}", r.status)).unwrap_or_default();
                    missing.push(format!("{lane}: {} failed on {} of {} copies ({first})", env.as_str(), of.len() - ok, of.len()));
                }
            }
        }
        let half = total / 2;
        let verdict = if missing.is_empty() && !lanes.is_empty() {
            V1Verdict {
                accepts_v1: true,
                accepts_v1_source: format!("stale-nonce probe {stamp} (hft-bot probe-lanes): lanes {lanes:?}, legacy {legacy_ok}/{half} and v1 {v1_ok}/{half} copies accepted or refused after parse — the relay's front door only; a landed v1 copy is not shown"),
            }
        } else {
            V1Verdict { accepts_v1: false, accepts_v1_source: format!("not cleared by the stale-nonce probe {stamp}: {}", missing.join("; ")) }
        };
        out.insert(relay.clone(), verdict);
    }
    out
}

#[cfg(test)]
#[path = "probe_tests.rs"]
mod tests;
