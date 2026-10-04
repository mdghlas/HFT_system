//! The stale-nonce lane probe (review 2026-10-03, surface E, question 8) — DRAFT, not compiled.
//! Destination: `bot/src/relay/probe.rs` (behind the `live` feature like the rest of `relay`),
//! wired by `patches/probe_wiring.diff` as `hft-bot probe-lanes`.
//!
//! **What it proves, per lane of a live config:** that a BUY copy built by the SAME builder as a
//! live copy (`templates::BuyCopyBuilder`, `burst::burst_targets` for the tip account / tip /
//! priority of that lane, `relay::wire::lanes_from_config` for the endpoint, method and key)
//! reaches the relay, passes its transport, authentication, framing and envelope parsing and any
//! STATIC check it runs on the bytes (Sender's mandatory tip + priority; bloXroute's tip;
//! Nozomi's tip floor), and what the relay answers — with the HTTP / QUIC status, the body, the
//! round trip cold and on a reused connection.  Run once per envelope (legacy, v1): the v1 rows
//! are the evidence `relays.<r>.accepts_v1` needs.
//!
//! **What it does NOT prove:** anything a relay decides by EXECUTING the transaction (Jito's
//! bundle simulation fails the probe at the nonce check before it ever reaches the tip check, so
//! a Jito "accepted" proves the wire, not that the tip account would satisfy the auction), and
//! nothing about landing or the leader's view of v1.  A relay's front door accepting a v1
//! transaction is necessary, not sufficient: the per-lane landing of v1 copies is still owed.
//!
//! **Why the copy can never land (the construction):** every probe copy is a durable-nonce
//! transaction — ix0 is `AdvanceNonceAccount(nonce_account, hot)` (the BUY template's own ix0,
//! `templates/buy.rs`) — whose `recent_blockhash` field is
//!
//! ```text
//!   probe_value = sha256("hft-bot/stale-nonce-probe/v1" ‖ nonce_account ‖ current_value ‖ stamp ‖ k)
//! ```
//!
//! The runtime (Agave `check_transaction_age`, Firedancer's equivalent) accepts a transaction only
//! if its `recent_blockhash` is (a) in the bank's recent-blockhash queue, or (b) — ix0 being
//! `AdvanceNonceAccount` — equal to the durable nonce the named nonce account stores now.  A
//! durable nonce is `sha256("DURABLE_NONCE" ‖ blockhash)`; a blockhash is a PoH hash.  The probe
//! value is a sha256 under a different domain prefix, so it equals neither unless SHA-256
//! collides.  Neither holds → `BlockhashNotFound` at the leader's age check, BEFORE fee
//! collection: no fee, no tip, no nonce advance, nothing in a block.  A durable nonce only moves
//! forward (each advance stores the hash of a newer blockhash), so a value the account does not
//! hold now can never become current later — there is no race between the safety read and the send.
//!
//! The three cases the requirement asks about:
//! * the account holds the probe value — impossible by construction; checked anyway against the
//!   processed, confirmed and finalized reads, and the probe REFUSES (exit 3) before any socket.
//! * the account holds another value (the normal case) — `BlockhashNotFound`; never lands.
//! * the account does not exist / is not an initialised nonce / has another authority — the
//!   runtime cannot load a nonce → `BlockhashNotFound`; never lands either.  The probe REFUSES
//!   it all the same (exit 3): the point is to send exactly what a live copy sends, and a pool
//!   account that is missing means the config is wrong, which the operator must see first.
//!
//! What relays do with such a copy [pending — the probe's output is the measurement]: a relay
//! that only forwards (Sender with `skipPreflight`, node1, Nozomi v2, bloXroute with
//! `skipPreFlight=true`, the Helius RPC with `skipPreflight`) is expected to answer as for a live
//! copy (Sender/RPC: the signature; node1: status 200; Nozomi: 200 empty; bloXroute:
//! `{"signature"}`), and the leader drops it.  A relay that simulates first (Jito's block engine;
//! any RPC without `skipPreflight`) is expected to refuse it with a blockhash/nonce error — a
//! well-formed refusal, recorded as `refused_after_parse`, which still proves the transport,
//! the auth and the parse.  An auth or framing failure (401/403, 400 "failed to deserialize",
//! node1 non-200 at login) is a lane FAILURE.
//!
//! **Defence in depth** (in case the construction above were ever wrong): the guard's
//! `deadline_slot` is set 1,000 slots in the PAST, so the guard instruction (ix3) reverts the
//! whole transaction — the buy and the tip with it — if it somehow executed; the worst case is
//! then the base fee + that copy's priority fee (≤ 1.81M lamports at the L1 rung), and the
//! after-read below would show the nonce moved.  `sol_in` is 0.001 SOL.
//!
//! **Safety checks (all before the first socket write; any failure = exit 3, nothing sent):**
//! 1. `mode.shadow = false` config, live keys present, the `live` feature (it reuses the lanes).
//! 2. The bot is not running on this out_dir (`hft-bot.sock` refuses a connect) — a running bot
//!    could advance the same nonce mid-probe and make the after-read ambiguous.
//! 3. The nonce account is in `keys.nonce_pool`, exists, is an initialised nonce, its authority
//!    is the hot key; its value is read at processed, confirmed and finalized.
//! 4. Every probe value differs from all three reads and from a `getLatestBlockhash` read.
//! 5. Every built copy: `recent_blockhash == probe_value`, ix0 is `AdvanceNonceAccount` on that
//!    account, the lifetime is `Lifetime::Nonce` (the builder refuses `Blockhash` for a BUY —
//!    `Refusal::BuyOnBlockhash` — and this module never constructs one).
//! 6. After the round: the nonce account is read again; a changed value is a LOUD failure
//!    (exit 4) — something advanced it, which this probe must never do.
//!
//! **Cost:** no SOL.  Credits: ~8 RPC reads (Helius); bloXroute: 1 credit per bloXroute row (of
//! 60 a minute); Jito: one request per region per ≥1.1 s (paced, never a 429 of our making);
//! Nozomi / node1 / Sender: well inside their per-second budgets (paced per lane).

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};
use solana_pubkey::Pubkey;

use super::{http::HttpLane, quic::QuicLane, Attempt, LaneCfg, LaneStats, Protocol};
use crate::streams::LiveClock;

/// Domain prefix of every probe value (never `DURABLE_NONCE`, never a PoH hash).
pub const PROBE_DOMAIN: &[u8] = b"hft-bot/stale-nonce-probe/v1";

/// The envelope a probe row was built in (`landing.envelope` spellings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProbeEnvelope {
    Legacy,
    V1,
}

/// Why the probe refused to send anything (exit 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeRefusal {
    NonceAccountMissing,
    NotANonceAccount,
    WrongAuthority { have: Pubkey, want: Pubkey },
    NotInPool,
    /// a probe value equals a value the account holds (or a recent blockhash): it could land
    ProbeValueIsCurrent { which: &'static str },
    /// a built copy is not a durable-nonce transaction on the probe value
    CopyNotOnProbeNonce { lane: String },
    BotRunning,
}

/// One nonce read: the value the account stores at a commitment, `None` = absent / not a nonce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NonceRead {
    pub commitment: &'static str,
    pub value: Option<[u8; 32]>,
    pub authority: Option<Pubkey>,
}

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

/// Safety checks 3 and 4: the account is a live pool nonce of the hot key, and no probe value is
/// a value it holds at any commitment, nor the latest blockhash.
pub fn check_probe_values(account: &Pubkey, pool: &[Pubkey], hot: &Pubkey, reads: &[NonceRead], latest_blockhash: &[u8; 32], values: &[[u8; 32]]) -> Result<(), ProbeRefusal> {
    if !pool.contains(account) {
        return Err(ProbeRefusal::NotInPool);
    }
    for r in reads {
        let Some(_) = r.value else {
            return Err(if r.authority.is_none() { ProbeRefusal::NonceAccountMissing } else { ProbeRefusal::NotANonceAccount });
        };
        match r.authority {
            Some(a) if a == *hot => {}
            Some(a) => return Err(ProbeRefusal::WrongAuthority { have: a, want: *hot }),
            None => return Err(ProbeRefusal::NotANonceAccount),
        }
    }
    for v in values {
        for r in reads {
            if r.value.as_ref() == Some(v) {
                return Err(ProbeRefusal::ProbeValueIsCurrent { which: r.commitment });
            }
        }
        if v == latest_blockhash {
            return Err(ProbeRefusal::ProbeValueIsCurrent { which: "latest_blockhash" });
        }
    }
    Ok(())
}

/// Safety check 5 on one built copy: a durable-nonce transaction on the probe value.
pub fn check_copy_on_probe_nonce(lane: &str, built: &crate::templates::Built, nonce_account: &Pubkey, probe: &[u8; 32]) -> Result<(), ProbeRefusal> {
    let bad = || ProbeRefusal::CopyNotOnProbeNonce { lane: lane.to_string() };
    let msg = &built.tx.message;
    if msg.recent_blockhash().as_ref() != probe.as_slice() {
        return Err(bad());
    }
    let keys = msg.static_account_keys();
    let ix0 = msg.instructions().first().ok_or_else(bad)?;
    let program = keys.get(ix0.program_id_index as usize).ok_or_else(bad)?;
    // System program, `AdvanceNonceAccount` = discriminant 4 (u32 LE), account 0 = the nonce
    let is_advance = *program == crate::wire::SYSTEM && ix0.data.len() == 4 && ix0.data[..4] == [4, 0, 0, 0];
    let on_account = ix0.accounts.first().and_then(|i| keys.get(*i as usize)) == Some(nonce_account);
    if !is_advance || !on_account {
        return Err(bad());
    }
    Ok(())
}

/// What one probe send produced — one JSONL line in `probe_<stamp>.jsonl`.
#[derive(Debug, Clone, Serialize)]
pub struct ProbeRow {
    pub lane: String,
    pub relay: String,
    pub path: String,
    pub variant: String,
    pub envelope: ProbeEnvelope,
    /// 0 = the lane's first copy (the connection opened by this copy: cold), 1 = the second copy
    /// on the same lane object (a reused connection if the relay kept it)
    pub attempt: u8,
    pub sig: String,
    pub tip_account: String,
    pub tip_lamports: u64,
    pub priority_fee_lamports: u64,
    pub bytes_len: usize,
    /// the relay took it (HTTP: JSON-RPC result / 2xx per the lane's wire; QUIC: 200)
    pub accepted: bool,
    /// refused with a status and a body that names the nonce / blockhash: the relay parsed and
    /// simulated the copy — the wire, the auth and the envelope are proven, the tip is not
    pub refused_after_parse: bool,
    pub status: u16,
    /// redacted, at most 400 characters; the accept body too (signature / bundle id)
    pub body: String,
    pub rtt_us: u32,
    /// QUIC: the lane reconnected for this copy; HTTP: unknown (reqwest hides it) — compare the
    /// two attempts' `rtt_us` instead
    pub reconnected: Option<bool>,
    pub unix_ns: u64,
}

/// Body words that mean "parsed, then refused on the lifetime" (the expected Jito / preflight answer).
fn names_the_lifetime(body: &str) -> bool {
    let b = body.to_ascii_lowercase();
    ["blockhash not found", "blockhashnotfound", "nonce", "expired", "blockhash"].iter().any(|w| b.contains(w))
}

/// The two copies of one lane: built by the caller (same builder as a live copy), sent here one
/// after the other through the lane's own transport, paced by `gap`.  The lane object is the one
/// `LiveSender` would run (`HttpLane::new` / `QuicLane::new` on the same `LaneCfg`), so the
/// connection pool / QUIC connection is the live one's.  Never through the lane's rate bucket:
/// the pacing here keeps every relay inside its documented budget instead.
pub async fn probe_lane(cfg: &LaneCfg, copies: [(&crate::landing::RelayTarget, &crate::templates::Built); 2], envelope: ProbeEnvelope, gap: Duration, clock: &LiveClock, redact_key: Option<&str>) -> Vec<ProbeRow> {
    let mut rows = Vec::with_capacity(2);
    let stats = LaneStats::default();
    enum T {
        H(HttpLane),
        Q(Box<QuicLane>),
    }
    let t = match cfg.protocol {
        Protocol::HttpJsonRpc => T::H(HttpLane::new(cfg)),
        Protocol::Quic => T::Q(Box::new(QuicLane::new(cfg))),
    };
    for (attempt, (target, built)) in copies.into_iter().enumerate() {
        if attempt > 0 {
            tokio::time::sleep(gap).await;
        }
        let reconnects_before = stats.reconnects.load(std::sync::atomic::Ordering::Relaxed);
        let (a, body): (Attempt, String) = match &t {
            // `send_with_body` = `send` that also returns the reply body (probe_wiring.diff)
            T::H(h) => h.send_with_body(&built.wire, clock).await,
            T::Q(q) => {
                let a = q.send(&built.wire, &stats, clock).await;
                let body = a.error.clone();
                (a, body)
            }
        };
        let reconnected = match &t {
            T::Q(_) => Some(stats.reconnects.load(std::sync::atomic::Ordering::Relaxed) > reconnects_before),
            T::H(_) => None,
        };
        let body = crate::config::redact(&body, redact_key);
        let reply = clock.stamp();
        let rtt_us = a.wire.map(|w| u32::try_from(reply.1.saturating_sub(w.mono_ns) / 1_000).unwrap_or(u32::MAX)).unwrap_or(0);
        rows.push(ProbeRow {
            lane: cfg.relay.clone(),
            relay: super::relay_of_lane(&cfg.relay).to_string(),
            path: target.path.clone(),
            variant: format!("{:?}", cfg.wire),
            envelope,
            attempt: attempt as u8,
            sig: built.tx.signatures.first().map(|s| bs58::encode(s).into_string()).unwrap_or_default(),
            tip_account: target.tip_account.to_string(),
            tip_lamports: target.tip_lamports,
            priority_fee_lamports: target.priority_fee_lamports,
            bytes_len: built.wire.len(),
            accepted: a.accepted,
            refused_after_parse: !a.accepted && a.status != 0 && names_the_lifetime(&body),
            status: a.status,
            body: body.chars().take(400).collect(),
            rtt_us,
            reconnected,
            unix_ns: reply.0,
        });
    }
    rows
}

/// The pacing per lane from its config: ≥ 1.1 s for a 1/s relay (Jito), ≥ 1/tps × 1.5 otherwise,
/// ≥ 1.1 s for a per-minute budget (bloXroute: two credits per lane per envelope).
pub fn gap_for(cfg: &LaneCfg) -> Duration {
    match (cfg.rate_limit_per_minute, cfg.rate_limit_tps) {
        (Some(_), _) => Duration::from_millis(1_100),
        (None, Some(t)) if t <= 1 => Duration::from_millis(1_100),
        (None, Some(t)) => Duration::from_millis((1_500 / u64::from(t)).max(50)),
        (None, None) => Duration::from_millis(100),
    }
}

/// The verdict per relay the operator copies into the config (never written by the probe):
/// `accepts_v1: true` only when BOTH v1 copies of EVERY lane of that relay were `accepted` or
/// `refused_after_parse`, and the legacy copies of the same lanes were too (a lane that refuses
/// legacy as well proves nothing about v1).  The source names the date and the lanes.
pub fn accepts_v1_verdicts(rows: &[ProbeRow], date: &str) -> BTreeMap<String, (bool, String)> {
    let ok = |r: &ProbeRow| r.accepted || r.refused_after_parse;
    let mut by_relay: BTreeMap<String, Vec<&ProbeRow>> = BTreeMap::new();
    for r in rows {
        by_relay.entry(r.relay.clone()).or_default().push(r);
    }
    by_relay
        .into_iter()
        .map(|(relay, rs)| {
            let v1: Vec<&&ProbeRow> = rs.iter().filter(|r| r.envelope == ProbeEnvelope::V1).collect();
            let legacy: Vec<&&ProbeRow> = rs.iter().filter(|r| r.envelope == ProbeEnvelope::Legacy).collect();
            let verdict = !v1.is_empty() && v1.iter().all(|r| ok(r)) && !legacy.is_empty() && legacy.iter().all(|r| ok(r));
            let lanes: std::collections::BTreeSet<&str> = rs.iter().map(|r| r.lane.as_str()).collect();
            (relay, (verdict, format!("stale-nonce probe {date}, lanes {:?}, legacy {}/{} ok, v1 {}/{} ok", lanes, legacy.iter().filter(|r| ok(r)).count(), legacy.len(), v1.iter().filter(|r| ok(r)).count(), v1.len())))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pk(b: u8) -> Pubkey {
        Pubkey::new_from_array([b; 32])
    }

    #[test]
    fn probe_values_are_domain_separated_and_distinct() {
        let a = pk(1);
        let cur = [9u8; 32];
        let v0 = probe_value(&a, &cur, "20261003T000000Z", 0);
        let v1 = probe_value(&a, &cur, "20261003T000000Z", 1);
        assert_ne!(v0, v1, "two copies of a lane get two signatures");
        assert_ne!(v0, cur);
        // a durable nonce is sha256("DURABLE_NONCE" ‖ blockhash): another domain
        let mut h = Sha256::new();
        h.update(b"DURABLE_NONCE");
        h.update(cur);
        let dn: [u8; 32] = h.finalize().into();
        assert_ne!(v0, dn);
    }

    #[test]
    fn a_probe_value_the_account_holds_is_refused_before_any_send() {
        let a = pk(1);
        let hot = pk(2);
        let cur = [9u8; 32];
        let reads = [
            NonceRead { commitment: "processed", value: Some(cur), authority: Some(hot) },
            NonceRead { commitment: "confirmed", value: Some(cur), authority: Some(hot) },
            NonceRead { commitment: "finalized", value: Some([8u8; 32]), authority: Some(hot) },
        ];
        let good = probe_value(&a, &cur, "s", 0);
        assert!(check_probe_values(&a, &[a], &hot, &reads, &[7u8; 32], &[good]).is_ok());
        assert_eq!(check_probe_values(&a, &[a], &hot, &reads, &[7u8; 32], &[cur]), Err(ProbeRefusal::ProbeValueIsCurrent { which: "processed" }));
        assert_eq!(check_probe_values(&a, &[a], &hot, &reads, &[7u8; 32], &[[8u8; 32]]), Err(ProbeRefusal::ProbeValueIsCurrent { which: "finalized" }));
        assert_eq!(check_probe_values(&a, &[a], &hot, &reads, &good, &[good]), Err(ProbeRefusal::ProbeValueIsCurrent { which: "latest_blockhash" }));
        assert_eq!(check_probe_values(&a, &[], &hot, &reads, &[7u8; 32], &[good]), Err(ProbeRefusal::NotInPool));
        let missing = [NonceRead { commitment: "processed", value: None, authority: None }];
        assert_eq!(check_probe_values(&a, &[a], &hot, &missing, &[7u8; 32], &[good]), Err(ProbeRefusal::NonceAccountMissing));
        let other = [NonceRead { commitment: "processed", value: Some(cur), authority: Some(pk(3)) }];
        assert!(matches!(check_probe_values(&a, &[a], &hot, &other, &[7u8; 32], &[good]), Err(ProbeRefusal::WrongAuthority { .. })));
    }

    #[test]
    fn the_v1_verdict_needs_every_lane_of_the_relay_in_both_envelopes() {
        let row = |lane: &str, env: ProbeEnvelope, accepted: bool| ProbeRow {
            lane: lane.into(),
            relay: lane.split('/').next().unwrap().into(),
            path: lane.into(),
            variant: String::new(),
            envelope: env,
            attempt: 0,
            sig: String::new(),
            tip_account: String::new(),
            tip_lamports: 0,
            priority_fee_lamports: 0,
            bytes_len: 0,
            accepted,
            refused_after_parse: false,
            status: if accepted { 200 } else { 400 },
            body: String::new(),
            rtt_us: 0,
            reconnected: None,
            unix_ns: 0,
        };
        let rows = vec![
            row("jito_fra", ProbeEnvelope::Legacy, true),
            row("jito_fra", ProbeEnvelope::V1, true),
            row("jito_fra/bundle", ProbeEnvelope::Legacy, true),
            row("jito_fra/bundle", ProbeEnvelope::V1, false),
            row("helius_sender_fra", ProbeEnvelope::Legacy, true),
            row("helius_sender_fra", ProbeEnvelope::V1, true),
        ];
        let v = accepts_v1_verdicts(&rows, "2026-10-xx");
        assert!(!v["jito_fra"].0, "the bundle lane refused v1: the relay is not cleared (the per-relay gate covers both lanes)");
        assert!(v["helius_sender_fra"].0);
    }
}
