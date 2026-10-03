//! The buy burst (2026-09-30, step 3A part 3: `docs/NEXT_SESSION.md` step 3A "four to six
//! independent paths per intent, one copy each, all under the intent's one durable nonce";
//! plan `bot/plan_2026-09-30/S2_send_path.md` C4 + C5; DECISIONS 79).
//!
//! Until this step a BUY was one copy per engine relay, all copies identical but the tip
//! account, and `landing::check_copy` refused a differing priority by design.  Now the **path**
//! is the unit: the engine's `landing.burst.buy` table names each path's relay, its variant
//! (Helius Sender Max, Sender SWQoS-only, node1 QUIC, a Jito bundle, the plain tipless RPC
//! send), its region (a fixed Sender region, or `leader` = the region of the slot's leader from
//! `leader_map`), its tip and its priority as a multiplier of the engine's rung
//! (`landing.priority_fee_lamports.buy`) under a floor.  Every number that moves money is in
//! that table with its derivation (`RESULT_target_copies.md`); this module reads it, checks it
//! against the config's relays and the providers' published minimums, and turns it into one
//! `RelayTarget` per path for each intent.  Only one copy can land (one nonce), so the intent's
//! cost is the largest single path's tip + priority, never the sum — the table's
//! `max_bid_lamports` bounds that maximum and a table over it is refused at start.
//!
//! What stays outside: sells (one copy per `landing.relays` entry, `landing::relay_targets`),
//! the contention ladder and per-SOL scaling (step 3B's fee rule from the scorer's hints).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use solana_pubkey::Pubkey;

use crate::config::RelayCfg;
use crate::landing::RelayTarget;
use crate::leader_map::Region;

/// How a path's copy is sent — the wire shape and the lane it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Variant {
    /// Helius Sender Max: `POST <region>-sender.helius-rpc.com/fast`, tip ≥ 0.001 SOL enters the
    /// tip buffer (VENDOR_FACTS 4.3 / 4.4)
    SenderMax,
    /// Helius Sender SWQoS-only: the same host with `?swqos_only=true`, tip ≥ 0.000005 SOL (4.3)
    SenderSwqos,
    /// node1 over QUIC (`relay/quic.rs`)
    Quic,
    /// Jito `sendBundle` with the copy as a one-transaction bundle; the copy's own tip transfer
    /// (to a Jito tip account) is the bundle's tip
    JitoBundle,
    /// Nozomi (Temporal) API v2 on a `nozomi_<region>` relay: a tip ≥ 0.001 SOL to one of its
    /// 17 tip accounts inside the copy, the key as `?c=`, 5 requests/s per key per region
    /// (`use.temporal.xyz/nozomi`, read 2026-10-02; DECISIONS 85) — his Nozomi copies, 8% of his
    /// placed wins
    Nozomi,
    /// bloXroute Trader API plain-text submit on a `bloxroute_<region>` relay: a tip ≥ 0.001 SOL
    /// to one of its 17 tip wallets inside the copy (required by `useStakedRPCs`), the account's
    /// authorization string in a header, 1 credit per submit against a per-account budget per
    /// minute (`docs.bloxroute.com/solana/trader-api`, read 2026-10-02; DECISIONS 86) — his
    /// "bloom" copies, 5.5% of his placed wins
    Bloxroute,
    /// a plain `sendTransaction` on the Helius RPC (staked connections, 4.15): a priority fee
    /// and NO tip transfer at all — his "none" copies, 23% of his placed wins
    Plain,
}

impl Variant {
    pub fn parse(s: &str) -> Option<Variant> {
        match s {
            "sender_max" => Some(Variant::SenderMax),
            "sender_swqos" => Some(Variant::SenderSwqos),
            "quic" => Some(Variant::Quic),
            "jito_bundle" => Some(Variant::JitoBundle),
            "nozomi" => Some(Variant::Nozomi),
            "bloxroute" => Some(Variant::Bloxroute),
            "plain" => Some(Variant::Plain),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Variant::SenderMax => "sender_max",
            Variant::SenderSwqos => "sender_swqos",
            Variant::Quic => "quic",
            Variant::JitoBundle => "jito_bundle",
            Variant::Nozomi => "nozomi",
            Variant::Bloxroute => "bloxroute",
            Variant::Plain => "plain",
        }
    }

    pub const fn is_sender(self) -> bool {
        matches!(self, Variant::SenderMax | Variant::SenderSwqos)
    }

    /// The copy carries no tip transfer (the template drops `Role::Tip`).
    pub const fn tipless(self) -> bool {
        matches!(self, Variant::Plain)
    }

    /// The `relays.<name>.protocol` the relay must run.
    pub const fn protocol(self) -> &'static str {
        match self {
            Variant::Quic => "quic",
            _ => "http_jsonrpc",
        }
    }

    /// A variant that needs a lane of its own beside the relay's default lane gets this suffix
    /// on the lane name (`<relay>/swqos`, `<relay>/bundle`); the others ride the relay's lane.
    pub const fn lane_suffix(self) -> Option<&'static str> {
        match self {
            Variant::SenderSwqos => Some("swqos"),
            Variant::JitoBundle => Some("bundle"),
            _ => None,
        }
    }

    /// Helius requires `skipPreflight: true`; Jito documents it nowhere; Nozomi's API v2 has no
    /// JSON to carry it (`relay/mod.rs`).
    pub const fn skip_preflight(self) -> bool {
        !matches!(self, Variant::JitoBundle | Variant::Nozomi | Variant::Bloxroute)
    }
}

/// The lane a path's copies go through: the relay's own lane, or a variant lane beside it.
pub fn lane_name(relay: &str, variant: Variant) -> String {
    match variant.lane_suffix() {
        Some(s) => format!("{relay}/{s}"),
        None => relay.to_string(),
    }
}

/// A path's region: fixed, or the slot leader's (resolved per intent from `leader_map`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathRegion {
    Leader,
    Fixed(Region),
}

/// One row of `landing.burst.buy`, as the engine file carries it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BurstPath {
    pub path: String,
    /// the config relay name (`relays.<relay>`): endpoint, protocol, tip accounts, minimums
    pub relay: String,
    pub variant: Variant,
    pub region: PathRegion,
    pub tip_lamports: u64,
    /// the priority fee as a multiple of the rung (`landing.priority_fee_lamports.buy`)
    pub priority_multiplier: f64,
    /// the least priority the path carries whatever the rung (Sender: Helius's recommended
    /// minimum, so the copy stays valid at a rung of 0)
    pub priority_floor_lamports: u64,
    /// a leader path only (`on_shared_lane`): `false` = "drop" — when a fixed path already goes
    /// through the lane the leader resolves to, the leader copy is not sent (the 2026-09-30
    /// rule; right for a relay with a per-region quota such as Jito's 1/s); `true` =
    /// "second_copy" — the leader copy goes as a SECOND copy through that lane, on the next tip
    /// account no fixed copy signs with, so the leader's region gets two chances and the faster
    /// one executes (the user's design of 2026-10-01, DECISIONS 84; Sender's 50 TPS carries it)
    pub second_copy: bool,
}

impl BurstPath {
    /// `max(floor, round(rung × multiplier))`, lamports.
    pub fn priority_fee_lamports(&self, rung: u64) -> u64 {
        let scaled = (rung as f64 * self.priority_multiplier).round();
        let scaled = if scaled.is_finite() && scaled > 0.0 { scaled as u64 } else { 0 };
        scaled.max(self.priority_floor_lamports)
    }
}

/// `landing.burst` of the engine file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BurstTable {
    pub buy: Vec<BurstPath>,
    /// the largest single path's tip + priority allowed, lamports (the intent's cost is the
    /// max over paths: one nonce, one landing)
    pub max_bid_lamports: u64,
    /// where the numbers come from — required, never empty
    pub derivation: String,
}

fn u64_of(v: &Value, key: &str) -> Option<u64> {
    v.get(key).and_then(|x| x.as_u64())
}

impl BurstTable {
    /// The table's own rules (shape, not money): a non-empty `buy`, unique path names, known
    /// variants and regions, `leader` only on Sender Max, a tipless variant with tip 0 and a
    /// tipped one with a tip, the first path tipped (its record is the intent's), a positive
    /// bar and a derivation.  Money rules run in `BurstPlan::resolve` against the config.
    pub fn parse(v: &Value) -> Result<BurstTable, String> {
        let rows = v.get("buy").and_then(|b| b.as_array()).ok_or("landing.burst.buy is absent or not an array")?;
        if rows.is_empty() {
            return Err("landing.burst.buy is empty".into());
        }
        let mut buy = Vec::with_capacity(rows.len());
        for (i, r) in rows.iter().enumerate() {
            let path = r.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if path.is_empty() {
                return Err(format!("landing.burst.buy[{i}]: path is missing"));
            }
            if buy.iter().any(|p: &BurstPath| p.path == path) {
                return Err(format!("landing.burst.buy: path {path:?} appears twice"));
            }
            let relay = r.get("relay").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if relay.is_empty() {
                return Err(format!("landing.burst.buy[{path}]: relay is missing"));
            }
            let vs = r.get("variant").and_then(|x| x.as_str()).unwrap_or("");
            let variant = Variant::parse(vs).ok_or_else(|| format!("landing.burst.buy[{path}]: variant {vs:?} is not one of sender_max, sender_swqos, quic, jito_bundle, nozomi, bloxroute, plain"))?;
            let rs = r.get("region").and_then(|x| x.as_str()).unwrap_or("");
            let region = if rs == "leader" {
                if variant != Variant::SenderMax {
                    return Err(format!("landing.burst.buy[{path}]: region \"leader\" needs variant sender_max (the regional lanes are helius_sender_<region>)"));
                }
                PathRegion::Leader
            } else {
                PathRegion::Fixed(Region::parse(rs).ok_or_else(|| format!("landing.burst.buy[{path}]: region {rs:?} is not a Sender region code or \"leader\""))?)
            };
            let tip_lamports = u64_of(r, "tip_lamports").ok_or_else(|| format!("landing.burst.buy[{path}]: tip_lamports is missing"))?;
            let priority_multiplier = r.get("priority_multiplier").and_then(|x| x.as_f64()).ok_or_else(|| format!("landing.burst.buy[{path}]: priority_multiplier is missing"))?;
            if !priority_multiplier.is_finite() || priority_multiplier < 0.0 {
                return Err(format!("landing.burst.buy[{path}]: priority_multiplier must be a finite number ≥ 0"));
            }
            let priority_floor_lamports = u64_of(r, "priority_floor_lamports").unwrap_or(0);
            if variant.tipless() && tip_lamports != 0 {
                return Err(format!("landing.burst.buy[{path}]: a plain path carries no tip transfer; tip_lamports must be 0"));
            }
            if !variant.tipless() && tip_lamports == 0 {
                return Err(format!("landing.burst.buy[{path}]: a {} path needs a tip (a 0-lamport transfer buys nothing)", variant.name()));
            }
            let second_copy = match r.get("on_shared_lane").and_then(|x| x.as_str()) {
                None | Some("drop") => false,
                Some("second_copy") => true,
                Some(other) => return Err(format!("landing.burst.buy[{path}]: on_shared_lane {other:?} is not \"drop\" or \"second_copy\"")),
            };
            if second_copy && region != PathRegion::Leader {
                return Err(format!("landing.burst.buy[{path}]: on_shared_lane applies to a \"leader\" path only (a fixed path is its own lane)"));
            }
            buy.push(BurstPath { path, relay, variant, region, tip_lamports, priority_multiplier, priority_floor_lamports, second_copy });
        }
        if buy[0].variant.tipless() {
            return Err("landing.burst.buy: the first path must carry a tip (its record is the intent's record, and every other copy is checked against it)".into());
        }
        let max_bid_lamports = u64_of(v, "max_bid_lamports").filter(|m| *m > 0).ok_or("landing.burst.max_bid_lamports is missing or 0")?;
        let derivation = v.get("derivation").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        if derivation.is_empty() {
            return Err("landing.burst.derivation is missing: the table must say where its numbers come from".into());
        }
        Ok(BurstTable { buy, max_bid_lamports, derivation })
    }

    /// The costliest single path at `rung`: `(tip + priority, path name)` — on a tie, the first
    /// in the table's order.
    pub fn max_bid(&self, rung: u64) -> (u64, String) {
        let mut best: Option<(u64, &str)> = None;
        for p in &self.buy {
            let bid = p.tip_lamports.saturating_add(p.priority_fee_lamports(rung));
            if best.map(|(b, _)| bid > b).unwrap_or(true) {
                best = Some((bid, p.path.as_str()));
            }
        }
        best.map(|(b, n)| (b, n.to_string())).unwrap_or((0, String::new()))
    }

    /// The bar: no single path over `max_bid_lamports` (PLACEMENT_LEVERS §5 row 10).
    pub fn check_bar(&self, rung: u64) -> Result<(), String> {
        let (bid, path) = self.max_bid(rung);
        if bid > self.max_bid_lamports {
            return Err(format!("landing.burst: path {path} bids {bid} lamports (tip + priority at rung {rung}), over max_bid_lamports {}", self.max_bid_lamports));
        }
        Ok(())
    }

    pub fn has_leader_path(&self) -> bool {
        self.buy.iter().any(|p| p.region == PathRegion::Leader)
    }

    /// Every config relay name the table may use: each path's relay, plus the seven regional
    /// Sender names when a path follows the leader (the config may declare any of them).
    pub fn relay_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for p in &self.buy {
            if !out.contains(&p.relay) {
                out.push(p.relay.clone());
            }
        }
        if self.has_leader_path() {
            for r in Region::ALL {
                let name = r.sender_relay();
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }
}

/// One path resolved against the config: its lane, its absolute fees, its fallback region.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedPath {
    pub path: String,
    /// the lane (`LiveSender` key) the copy goes through when the region is fixed, or the
    /// fallback lane of a leader path
    pub lane: String,
    pub relay: String,
    pub variant: Variant,
    pub region: PathRegion,
    /// a leader path's region when the leader's region has no lane: its own relay's
    pub fallback_region: Region,
    pub tipless: bool,
    pub tip_lamports: u64,
    /// the priority at the plan's rung (the start-up value; the fee rule re-prices per intent)
    pub priority_fee_lamports: u64,
    /// the table's own multiplier and floor, kept so `priority_at` can re-price the path at
    /// another rung (step 3B: the fee rule's output replaces the rung per intent)
    pub priority_multiplier: f64,
    pub priority_floor_lamports: u64,
    /// `BurstPath::second_copy`: a leader copy is sent as a second copy on a shared lane
    pub second_copy: bool,
}

impl PlannedPath {
    /// `max(floor, round(rung × multiplier))` at `rung` — the table's rule, the rule's rung.
    pub fn priority_at(&self, rung: u64) -> u64 {
        let scaled = (rung as f64 * self.priority_multiplier).round();
        let scaled = if scaled.is_finite() && scaled > 0.0 { scaled as u64 } else { 0 };
        scaled.max(self.priority_floor_lamports)
    }
}

/// The table resolved once at start: what the hot path indexes per intent.
#[derive(Debug, Clone, PartialEq)]
pub struct BurstPlan {
    pub paths: Vec<PlannedPath>,
    /// region index (`Region::index`) → the lane of `helius_sender_<region>` when the config
    /// declares it
    pub region_lanes: [Option<String>; 7],
    pub max_bid_lamports: u64,
    pub rung: u64,
    /// 2026-10-02 (DECISIONS 88, `landing.burst_first_batch`): how many of the table's first
    /// paths are signed and handed to the sender BEFORE the rest are signed; 0 = every copy in
    /// one batch.  Set by `main` from the config after `resolve`; not a money rule.
    pub first_batch: usize,
}

impl BurstPlan {
    /// The money rules, against the config (`relays.<name>`) and the providers' published
    /// minimums the config carries.  `live` = the run may spend: the floors are enforced and
    /// every tipped relay must list its tip accounts; in shadow the shape and the bar are checked
    /// and the rest is only what the config happens to carry.
    pub fn resolve(table: &BurstTable, rung: u64, relays: &BTreeMap<String, RelayCfg>, live: bool) -> Result<BurstPlan, String> {
        table.check_bar(rung)?;
        let mut paths = Vec::with_capacity(table.buy.len());
        for p in &table.buy {
            let r = relays.get(&p.relay).ok_or_else(|| format!("landing.burst.buy[{}]: relays.{} is not in the config", p.path, p.relay))?;
            check_relay(&p.path, &p.relay, p.variant, r, live)?;
            let priority = p.priority_fee_lamports(rung);
            if live {
                let need = |key: &str, v: Option<u64>| v.ok_or_else(|| format!("landing.burst.buy[{}]: relays.{}.{key} is not declared; a live run needs the provider's published minimum (CLAUDE.md §3.5)", p.path, p.relay));
                match p.variant {
                    Variant::SenderMax | Variant::Quic | Variant::JitoBundle | Variant::Nozomi | Variant::Bloxroute => {
                        let min = need("min_tip_lamports", r.min_tip_lamports)?;
                        if p.tip_lamports < min {
                            return Err(format!("landing.burst.buy[{}]: tip {} is under relays.{}.min_tip_lamports {min}", p.path, p.tip_lamports, p.relay));
                        }
                    }
                    Variant::SenderSwqos => {
                        let min = need("min_tip_swqos_lamports", r.min_tip_swqos_lamports)?;
                        if p.tip_lamports < min {
                            return Err(format!("landing.burst.buy[{}]: tip {} is under relays.{}.min_tip_swqos_lamports {min}", p.path, p.tip_lamports, p.relay));
                        }
                    }
                    Variant::Plain => {}
                }
                if p.variant.is_sender() {
                    let min = need("min_priority_fee_lamports", r.min_priority_fee_lamports)?;
                    if priority < min {
                        return Err(format!("landing.burst.buy[{}]: priority {priority} is under relays.{}.min_priority_fee_lamports {min}", p.path, p.relay));
                    }
                }
                if !p.variant.tipless() && r.tip_accounts.is_empty() {
                    return Err(format!("landing.burst.buy[{}]: relays.{}.tip_accounts is empty (the shadow placeholder is nobody's key)", p.path, p.relay));
                }
            }
            paths.push(PlannedPath {
                path: p.path.clone(),
                lane: lane_name(&p.relay, p.variant),
                relay: p.relay.clone(),
                variant: p.variant,
                region: p.region,
                fallback_region: Region::of_relay_name(&p.relay).unwrap_or(Region::Fra),
                tipless: p.variant.tipless(),
                tip_lamports: p.tip_lamports,
                priority_fee_lamports: priority,
                priority_multiplier: p.priority_multiplier,
                priority_floor_lamports: p.priority_floor_lamports,
                second_copy: p.second_copy,
            });
        }
        let mut region_lanes: [Option<String>; 7] = Default::default();
        if table.has_leader_path() {
            for region in Region::ALL {
                let name = region.sender_relay();
                if let Some(r) = relays.get(&name) {
                    check_relay("<leader>", &name, Variant::SenderMax, r, live)?;
                    if live && r.tip_accounts.is_empty() {
                        return Err(format!("relays.{name}.tip_accounts is empty (a leader-region lane tips like the Sender path)"));
                    }
                    region_lanes[region.index()] = Some(name);
                }
            }
        }
        Ok(BurstPlan { paths, region_lanes, max_bid_lamports: table.max_bid_lamports, rung, first_batch: 0 })
    }

    /// Every lane the plan can send through, distinct: `(lane, relay, variant)` — the fixed
    /// lanes of the paths and the regional Sender lanes.
    pub fn lanes(&self) -> Vec<(String, String, Variant)> {
        let mut out: Vec<(String, String, Variant)> = Vec::new();
        for p in &self.paths {
            if !out.iter().any(|(l, _, _)| *l == p.lane) {
                out.push((p.lane.clone(), p.relay.clone(), p.variant));
            }
        }
        for lane in self.region_lanes.iter().flatten() {
            if !out.iter().any(|(l, _, _)| l == lane) {
                out.push((lane.clone(), lane.clone(), Variant::SenderMax));
            }
        }
        out
    }

    pub fn has_leader_path(&self) -> bool {
        self.paths.iter().any(|p| p.region == PathRegion::Leader)
    }

    /// The largest single path's tip + priority (the intent's cost when one copy lands).
    pub fn max_bid(&self) -> u64 {
        self.paths.iter().map(|p| p.tip_lamports.saturating_add(p.priority_fee_lamports)).max().unwrap_or(0)
    }

    /// The same at another rung (the fee rule's cap: the most an intent can cost).
    pub fn max_bid_at(&self, rung: u64) -> u64 {
        self.paths.iter().map(|p| p.tip_lamports.saturating_add(p.priority_at(rung))).max().unwrap_or(0)
    }

    /// One line for the start-up log: every path with its lane and fees.
    pub fn summary(&self) -> String {
        let paths: Vec<String> = self
            .paths
            .iter()
            .map(|p| {
                let region = match p.region {
                    PathRegion::Leader => "leader".to_string(),
                    PathRegion::Fixed(r) => r.code().to_string(),
                };
                format!("{}→{} [{} {region} tip {} prio {}]", p.path, p.lane, p.variant.name(), p.tip_lamports, p.priority_fee_lamports)
            })
            .collect();
        let regions: Vec<&str> = Region::ALL.iter().filter(|r| self.region_lanes[r.index()].is_some()).map(|r| r.code()).collect();
        format!("{} paths at rung {} (max bid {} of {} lamports): {}; leader-region lanes: {:?}", self.paths.len(), self.rung, self.max_bid(), self.max_bid_lamports, paths.join(", "), regions)
    }
}

/// A path's relay must run the variant's protocol and, live, carry an endpoint (and, for a
/// bundle, the bundle endpoint).
fn check_relay(path: &str, relay: &str, variant: Variant, r: &RelayCfg, live: bool) -> Result<(), String> {
    if let Some(p) = r.protocol.as_deref() {
        if p != variant.protocol() {
            return Err(format!("landing.burst.buy[{path}]: relays.{relay}.protocol is {p:?} but variant {} needs {:?}", variant.name(), variant.protocol()));
        }
    } else if live {
        return Err(format!("landing.burst.buy[{path}]: relays.{relay}.protocol is required for a live run"));
    }
    if live && r.endpoint.is_none() {
        return Err(format!("landing.burst.buy[{path}]: relays.{relay}.endpoint is required for a live run"));
    }
    if live && variant == Variant::JitoBundle && r.bundle_endpoint.is_none() {
        return Err(format!("landing.burst.buy[{path}]: relays.{relay}.bundle_endpoint is required for a jito_bundle path"));
    }
    Ok(())
}

/// What `burst_targets` reports beside the targets (the runtime's counters).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BurstTargets {
    pub targets: Vec<RelayTarget>,
    /// a leader path went to the leader's own regional lane
    pub leader_used: bool,
    /// a leader path fell back to its own relay (no map, no window, no lane for that region)
    pub leader_fallback: bool,
    /// a leader path resolved to a lane another path of this intent already covers, or its
    /// lane's every tip account would repeat a fixed copy's bytes, and it was dropped (two
    /// copies with the same tip account, tip and priority under one nonce are ONE signature)
    pub leader_dropped: bool,
}

/// One target per path for one intent, in the table's order (the send order).  `leader` is the
/// region of the slot's leader when known (`leader_map::SlotRegions::region_for`).  `rung` is
/// the fee rule's priority for this intent (step 3B) — `None` = the plan's own rung, which is
/// what a run with the rule off sends.
///
/// The leader copy always differs in bytes from every fixed copy of the intent (2026-09-30
/// review): the shipped config gives every `helius_sender_<region>` relay the same tip list, so
/// a leader outside fra would otherwise draw the same account as the fixed fra copy at the same
/// tip and priority — ed25519 is deterministic, and one signature under two lanes cannot be told
/// apart in the landing report, while a refusal of either lane marks both refused
/// (`live_copies`).  The leader copy then takes the next account of its lane's list (the same
/// Helius tip amount, another Helius tip account); a list with no other account drops the copy
/// (`leader_dropped`).  `landing::send_copies` refuses a batch with two equal signatures, so
/// the rule is enforced there, not assumed here.
pub fn burst_targets(plan: &BurstPlan, tip_accounts: &BTreeMap<String, Vec<Pubkey>>, placeholder: Pubkey, intent_id: u64, leader: Option<Region>, rung: Option<u64>) -> BurstTargets {
    let mut out = BurstTargets { targets: Vec::with_capacity(plan.paths.len()), ..Default::default() };
    // the resolved lane's own list (a regional Sender lane is a config relay) or the path's
    // relay's (a variant lane such as `<relay>/swqos` shares its relay's accounts)
    let list_of = |lane: &str, relay: &str| -> &[Pubkey] { tip_accounts.get(lane).filter(|v| !v.is_empty()).or_else(|| tip_accounts.get(relay)).map(|v| v.as_slice()).unwrap_or(&[]) };
    let priority_of = |p: &PlannedPath| match rung {
        Some(r) => p.priority_at(r),
        None => p.priority_fee_lamports,
    };
    // the (tip account, tip, priority) every FIXED tipped path of this intent signs with
    let fixed_bytes: Vec<(Pubkey, u64, u64)> = plan
        .paths
        .iter()
        .filter(|q| q.region != PathRegion::Leader && !q.tipless)
        .map(|q| {
            let list = list_of(&q.lane, &q.relay);
            let account = if list.is_empty() { placeholder } else { list[(intent_id % list.len() as u64) as usize] };
            (account, q.tip_lamports, priority_of(q))
        })
        .collect();
    for p in &plan.paths {
        let (lane, region): (&str, Region) = match p.region {
            PathRegion::Fixed(r) => (p.lane.as_str(), r),
            PathRegion::Leader => match leader.and_then(|r| plan.region_lanes[r.index()].as_deref().map(|l| (l, r))) {
                Some((l, r)) => {
                    out.leader_used = true;
                    (l, r)
                }
                None => {
                    out.leader_fallback = true;
                    (p.lane.as_str(), p.fallback_region)
                }
            },
        };
        if p.region == PathRegion::Leader && !p.second_copy && plan.paths.iter().any(|q| q.region != PathRegion::Leader && q.lane == lane && q.variant == p.variant) {
            out.leader_dropped = true;
            continue;
        }
        let priority_fee_lamports = priority_of(p);
        let (tip_account, is_placeholder) = if p.tipless {
            (Pubkey::default(), false)
        } else {
            let list = list_of(lane, &p.relay);
            let repeats_a_fixed_copy = |account: Pubkey| fixed_bytes.iter().any(|(a, tip, prio)| *a == account && *tip == p.tip_lamports && *prio == priority_fee_lamports);
            if list.is_empty() {
                // shadow's placeholder (§6.6): the same bytes on every tipped copy by
                // construction, never sent — `send_copies` exempts placeholder pairs
                (placeholder, true)
            } else {
                let base = (intent_id % list.len() as u64) as usize;
                let pick = if p.region == PathRegion::Leader && repeats_a_fixed_copy(list[base]) {
                    // the next account of the list that no fixed copy signs with
                    (1..list.len()).map(|k| list[(base + k) % list.len()]).find(|a| !repeats_a_fixed_copy(*a))
                } else {
                    Some(list[base])
                };
                match pick {
                    Some(a) => (a, false),
                    None => {
                        out.leader_dropped = true;
                        continue;
                    }
                }
            }
        };
        out.targets.push(RelayTarget {
            relay: lane.to_string(),
            path: p.path.clone(),
            region: region.code().to_string(),
            tip_account,
            tip_lamports: p.tip_lamports,
            priority_fee_lamports,
            placeholder: is_placeholder,
            tipless: p.tipless,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped table's shape (`bot/engine/FINAL_MATH_ENGINE_*.json`, `landing.burst`).
    pub(crate) fn table_json(max_bid: u64) -> Value {
        serde_json::json!({
            "buy": [
                {"path": "node1_quic", "relay": "node1_fra", "variant": "quic", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 0},
                {"path": "sender_max_leader", "relay": "helius_sender_fra", "variant": "sender_max", "region": "leader", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
                {"path": "sender_swqos", "relay": "helius_sender_fra", "variant": "sender_swqos", "region": "fra", "tip_lamports": 5000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
                {"path": "jito_bundle", "relay": "jito_fra", "variant": "jito_bundle", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 0.0, "priority_floor_lamports": 0},
                {"path": "sender_max_fra", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
                {"path": "plain_tipless", "relay": "helius_rpc", "variant": "plain", "region": "fra", "tip_lamports": 0, "priority_multiplier": 1.0, "priority_floor_lamports": 0}
            ],
            "max_bid_lamports": max_bid,
            "derivation": "test"
        })
    }

    fn http(min_tip: u64) -> RelayCfg {
        RelayCfg { endpoint: Some("http://x/fast".into()), protocol: Some("http_jsonrpc".into()), min_tip_lamports: Some(min_tip), min_tip_swqos_lamports: Some(5_000), min_priority_fee_lamports: Some(5_000), tip_accounts: vec![Pubkey::new_from_array([7; 32]).to_string()], ..RelayCfg::default() }
    }

    pub(crate) fn relays_live() -> BTreeMap<String, RelayCfg> {
        let mut m = BTreeMap::new();
        m.insert("helius_sender_fra".into(), http(1_000_000));
        m.insert("helius_sender_tyo".into(), http(1_000_000));
        m.insert("jito_fra".into(), RelayCfg { bundle_endpoint: Some("https://j/api/v1/bundles".into()), ..http(1_000) });
        m.insert("node1_fra".into(), RelayCfg { endpoint: Some("fra.node1.me:16666".into()), protocol: Some("quic".into()), min_tip_lamports: Some(1_000_000), tip_accounts: vec![Pubkey::new_from_array([8; 32]).to_string()], ..RelayCfg::default() });
        m.insert("helius_rpc".into(), RelayCfg { endpoint: Some("https://rpc".into()), protocol: Some("http_jsonrpc".into()), min_tip_lamports: Some(0), ..RelayCfg::default() });
        m
    }

    #[test]
    fn table_parses_and_prices_every_path_against_the_rung() {
        let t = BurstTable::parse(&table_json(10_000_000)).unwrap();
        assert_eq!(t.buy.len(), 6);
        assert!(t.has_leader_path());
        assert_eq!(t.buy[1].region, PathRegion::Leader);
        assert_eq!(t.buy[3].region, PathRegion::Fixed(Region::Fra));
        // L1's rung: 1.8M lamports — node1, both Sender Max copies and the plain copy carry it,
        // the bundle carries 0 (his Jito winners bid no priority), the floors are under it
        let at = |i: usize, rung: u64| t.buy[i].priority_fee_lamports(rung);
        assert_eq!((at(0, 1_800_000), at(1, 1_800_000), at(2, 1_800_000), at(3, 1_800_000), at(5, 1_800_000)), (1_800_000, 1_800_000, 1_800_000, 0, 1_800_000));
        // v2's rung is 0: the Sender floors (Helius's recommended 10,000) hold the copies valid
        assert_eq!((at(0, 0), at(1, 0), at(2, 0), at(3, 0), at(5, 0)), (0, 10_000, 10_000, 0, 0));
        assert_eq!(t.max_bid(7_900_000), (9_000_000, "node1_quic".into()), "L2: 1.1M tip + 7.9M priority; the Sender Max rows tie and the first in table order is named");
        assert_eq!(t.max_bid(0), (1_110_000, "sender_max_leader".into()), "at a rung of 0 the Sender floor makes the leader copy the costliest");
        assert!(t.check_bar(7_900_000).is_ok());
        let names = t.relay_names();
        assert!(names.contains(&"helius_sender_tyo".to_string()) && names.contains(&"node1_fra".to_string()) && names.contains(&"helius_rpc".to_string()));
        assert_eq!(names.len(), 4 + 6, "four relays of the paths plus the six other regional Sender names");
    }

    #[test]
    fn burst_bid_over_bar_is_refused() {
        let t = BurstTable::parse(&table_json(8_999_999)).unwrap();
        let e = t.check_bar(7_900_000).unwrap_err();
        assert!(e.contains("9000000") && e.contains("8999999"), "{e}");
        assert!(BurstPlan::resolve(&t, 7_900_000, &relays_live(), true).is_err());
        assert!(t.check_bar(1_800_000).is_ok(), "the same table is inside the bar at L1");
    }

    #[test]
    fn table_shape_rules_refuse_what_cannot_be_sent() {
        let ok = table_json(10_000_000);
        let mutate = |f: &dyn Fn(&mut Value)| {
            let mut v = ok.clone();
            f(&mut v);
            BurstTable::parse(&v).unwrap_err()
        };
        assert!(mutate(&|v| v["buy"][2]["path"] = "node1_quic".into()).contains("twice"));
        assert!(mutate(&|v| v["buy"][0]["variant"] = "udp".into()).contains("variant"));
        assert!(mutate(&|v| v["buy"][0]["region"] = "leader".into()).contains("sender_max"), "leader only on Sender Max");
        assert!(mutate(&|v| v["buy"][0]["region"] = "nyc".into()).contains("region"));
        assert!(mutate(&|v| v["buy"][5]["tip_lamports"] = 1.into()).contains("plain"));
        assert!(mutate(&|v| v["buy"][0]["tip_lamports"] = 0.into()).contains("needs a tip"));
        assert!(mutate(&|v| { let first = v["buy"][5].clone(); v["buy"].as_array_mut().unwrap().insert(0, first); v["buy"][0]["path"] = "p0".into(); }).contains("first path"));
        assert!(mutate(&|v| v["buy"][0]["priority_multiplier"] = (-1.0).into()).contains("≥ 0"));
        assert!(mutate(&|v| v["derivation"] = "".into()).contains("derivation"));
        assert!(mutate(&|v| v["max_bid_lamports"] = 0.into()).contains("max_bid"));
        assert!(mutate(&|v| v["buy"] = serde_json::json!([])).contains("empty"));
        assert!(BurstTable::parse(&serde_json::json!({})).is_err());
    }

    #[test]
    fn plan_resolves_lanes_and_enforces_the_floors_live() {
        let t = BurstTable::parse(&table_json(10_000_000)).unwrap();
        let plan = BurstPlan::resolve(&t, 1_800_000, &relays_live(), true).unwrap();
        let lanes: Vec<String> = plan.paths.iter().map(|p| p.lane.clone()).collect();
        assert_eq!(lanes, vec!["node1_fra", "helius_sender_fra", "helius_sender_fra/swqos", "jito_fra/bundle", "helius_sender_fra", "helius_rpc"]);
        assert_eq!(plan.region_lanes[Region::Tyo.index()].as_deref(), Some("helius_sender_tyo"));
        assert_eq!(plan.region_lanes[Region::Fra.index()].as_deref(), Some("helius_sender_fra"));
        assert!(plan.region_lanes[Region::Sg.index()].is_none(), "no relays.helius_sender_sg in this config");
        assert_eq!(plan.max_bid(), 2_900_000);
        assert!(plan.paths[5].tipless && plan.paths[5].tip_lamports == 0);
        let all: Vec<String> = plan.lanes().iter().map(|(l, _, _)| l.clone()).collect();
        assert_eq!(all, vec!["node1_fra", "helius_sender_fra", "helius_sender_fra/swqos", "jito_fra/bundle", "helius_rpc", "helius_sender_tyo"]);
        assert!(plan.summary().contains("6 paths at rung 1800000"));
        // live floors: a Sender tip under the provider's minimum, a SWQoS tip under its own, a
        // Sender priority under Helius's minimum, a relay without tip accounts, a bundle path
        // without its endpoint, a variant on the wrong protocol
        let mut low_tip = t.clone();
        low_tip.buy[1].tip_lamports = 999_999;
        assert!(BurstPlan::resolve(&low_tip, 1_800_000, &relays_live(), true).unwrap_err().contains("min_tip_lamports"));
        let mut low_swqos = t.clone();
        low_swqos.buy[2].tip_lamports = 4_999;
        assert!(BurstPlan::resolve(&low_swqos, 1_800_000, &relays_live(), true).unwrap_err().contains("min_tip_swqos_lamports"));
        let mut low_prio = t.clone();
        low_prio.buy[1].priority_floor_lamports = 0;
        assert!(BurstPlan::resolve(&low_prio, 0, &relays_live(), true).unwrap_err().contains("min_priority_fee_lamports"));
        let mut no_accounts = relays_live();
        no_accounts.get_mut("node1_fra").unwrap().tip_accounts.clear();
        assert!(BurstPlan::resolve(&t, 1_800_000, &no_accounts, true).unwrap_err().contains("tip_accounts"));
        let mut no_bundle = relays_live();
        no_bundle.get_mut("jito_fra").unwrap().bundle_endpoint = None;
        assert!(BurstPlan::resolve(&t, 1_800_000, &no_bundle, true).unwrap_err().contains("bundle_endpoint"));
        let mut wrong_proto = relays_live();
        wrong_proto.get_mut("node1_fra").unwrap().protocol = Some("http_jsonrpc".into());
        assert!(BurstPlan::resolve(&t, 1_800_000, &wrong_proto, true).unwrap_err().contains("protocol"));
        let mut missing = relays_live();
        missing.remove("helius_rpc");
        assert!(BurstPlan::resolve(&t, 1_800_000, &missing, false).unwrap_err().contains("relays.helius_rpc"));
        // shadow: bare relay blocks (tips only, no protocol, no minimums) resolve — nothing is sent
        let mut bare = BTreeMap::new();
        for n in ["helius_sender_fra", "jito_fra", "node1_fra", "helius_rpc"] {
            bare.insert(n.to_string(), RelayCfg::default());
        }
        let shadow = BurstPlan::resolve(&t, 0, &bare, false).unwrap();
        // `helius_sender_fra` is itself the fra regional lane; no other region is declared
        assert!(shadow.region_lanes.iter().enumerate().all(|(i, l)| (i == Region::Fra.index()) == l.is_some()), "{:?}", shadow.region_lanes);
        assert_eq!(shadow.paths[1].priority_fee_lamports, 10_000);
    }

    #[test]
    fn burst_targets_one_per_path_with_its_own_fee_and_the_leader_region() {
        let t = BurstTable::parse(&table_json(10_000_000)).unwrap();
        let plan = BurstPlan::resolve(&t, 1_800_000, &relays_live(), true).unwrap();
        let mut accounts: BTreeMap<String, Vec<Pubkey>> = BTreeMap::new();
        // as the shipped `config.burst.json`: every regional Sender relay carries the SAME list
        let sender_list = vec![Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32])];
        accounts.insert("helius_sender_fra".into(), sender_list.clone());
        accounts.insert("helius_sender_tyo".into(), sender_list.clone());
        accounts.insert("jito_fra".into(), vec![Pubkey::new_from_array([4; 32])]);
        accounts.insert("node1_fra".into(), vec![Pubkey::new_from_array([5; 32])]);
        let placeholder = Pubkey::new_from_array([0x7A; 32]);
        // the leader is in Tokyo: six targets, the leader copy on the tyo lane — and since the
        // fixed fra copy draws list[11 % 2] = [2] at the same tip and priority, the leader copy
        // takes the next account, [1]: two copies, two signatures (2026-09-30 review)
        let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Tyo), None);
        assert!(b.leader_used && !b.leader_fallback && !b.leader_dropped);
        assert_eq!(b.targets.len(), 6);
        let lanes: Vec<&str> = b.targets.iter().map(|t| t.relay.as_str()).collect();
        assert_eq!(lanes, vec!["node1_fra", "helius_sender_tyo", "helius_sender_fra/swqos", "jito_fra/bundle", "helius_sender_fra", "helius_rpc"]);
        assert_eq!(b.targets[1].region, "tyo");
        assert_eq!(b.targets[1].tip_account, Pubkey::new_from_array([1; 32]), "the leader copy steps past the fixed fra copy's account");
        assert_eq!(b.targets[2].tip_account, Pubkey::new_from_array([2; 32]), "the swqos lane rotates its relay's list by intent id (11 % 2)");
        assert_eq!(b.targets[4].tip_account, Pubkey::new_from_array([2; 32]));
        let bytes: std::collections::BTreeSet<(Pubkey, u64, u64)> = b.targets.iter().map(|t| (t.tip_account, t.tip_lamports, t.priority_fee_lamports)).collect();
        assert_eq!(bytes.len(), 6, "no two copies sign the same (tip account, tip, priority)");
        // a different tyo list: the leader copy draws from it as before (no collision)
        let mut own = accounts.clone();
        own.insert("helius_sender_tyo".into(), vec![Pubkey::new_from_array([3; 32])]);
        let b = burst_targets(&plan, &own, placeholder, 11, Some(Region::Tyo), None);
        assert!(b.leader_used && !b.leader_dropped && b.targets[1].tip_account == Pubkey::new_from_array([3; 32]));
        // one shared account only: the leader copy would be the fra copy's bytes — dropped
        let mut one = accounts.clone();
        one.insert("helius_sender_fra".into(), vec![Pubkey::new_from_array([1; 32])]);
        one.insert("helius_sender_tyo".into(), vec![Pubkey::new_from_array([1; 32])]);
        let b = burst_targets(&plan, &one, placeholder, 11, Some(Region::Tyo), None);
        assert!(b.leader_used && b.leader_dropped, "{b:?}");
        assert_eq!(b.targets.len(), 5);
        assert!(b.targets.iter().all(|t| t.path != "sender_max_leader"));
        let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Tyo), None);
        let fees: Vec<(u64, u64)> = b.targets.iter().map(|t| (t.tip_lamports, t.priority_fee_lamports)).collect();
        assert_eq!(fees, vec![(1_100_000, 1_800_000), (1_100_000, 1_800_000), (5_000, 1_800_000), (1_100_000, 0), (1_100_000, 1_800_000), (0, 1_800_000)]);
        assert!(b.targets[5].tipless && !b.targets[5].placeholder && b.targets[5].tip_account == Pubkey::default());
        assert!(b.targets.iter().all(|t| !t.placeholder));
        let paths: Vec<&str> = b.targets.iter().map(|t| t.path.as_str()).collect();
        assert_eq!(paths, vec!["node1_quic", "sender_max_leader", "sender_swqos", "jito_bundle", "sender_max_fra", "plain_tipless"]);
        // no leader known: the leader copy falls back to fra, where the fixed fra copy already
        // goes — it is dropped, five targets, and both facts are reported
        let b = burst_targets(&plan, &accounts, placeholder, 11, None, None);
        assert!(!b.leader_used && b.leader_fallback && b.leader_dropped);
        assert_eq!(b.targets.len(), 5);
        assert!(b.targets.iter().all(|t| t.path != "sender_max_leader"));
        // a leader in a region without a lane (sg): the same fallback
        let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Sg), None);
        assert!(b.leader_fallback && b.leader_dropped && b.targets.len() == 5);
        // no accounts at all: placeholders on the tipped paths (shadow), never on the tipless
        // one; the leader copy keeps its lane (the placeholder makes it the fra copy's bytes,
        // which `send_copies` tolerates for placeholder copies only — they are never sent)
        let b = burst_targets(&plan, &BTreeMap::new(), placeholder, 3, Some(Region::Tyo), None);
        assert!(b.leader_used && !b.leader_dropped);
        assert_eq!(b.targets.iter().filter(|t| t.placeholder).count(), 5);
        assert!(!b.targets[5].placeholder && b.targets[5].tipless);
        // step 3B: the fee rule's rung re-prices every path by the table's own multiplier and
        // floor — the bundle stays at 0 (×0.0), the tips never move
        let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Tyo), Some(3_600_000));
        let fees: Vec<(u64, u64)> = b.targets.iter().map(|t| (t.tip_lamports, t.priority_fee_lamports)).collect();
        assert_eq!(fees, vec![(1_100_000, 3_600_000), (1_100_000, 3_600_000), (5_000, 3_600_000), (1_100_000, 0), (1_100_000, 3_600_000), (0, 3_600_000)]);
        assert_eq!(plan.max_bid_at(3_600_000), 4_700_000, "the costliest path at that rung: node1's tip + priority");
        assert_eq!(plan.max_bid_at(0), 1_110_000, "at a rung of 0 the costliest path is Sender Max: its 1.1M tip + the 10,000 floor");
    }

    /// 2026-10-01 (DECISIONS 84): a leader path with `on_shared_lane: second_copy` is sent as a
    /// second copy through a lane a fixed path already uses — on the next tip account no fixed
    /// copy signs with — instead of being dropped; with one shared account it is still dropped.
    #[test]
    fn a_second_copy_leader_path_doubles_the_leaders_region() {
        let mut v = table_json(10_000_000);
        v["buy"][1]["on_shared_lane"] = "second_copy".into();
        let t = BurstTable::parse(&v).unwrap();
        assert!(t.buy[1].second_copy && !t.buy[0].second_copy);
        let plan = BurstPlan::resolve(&t, 1_800_000, &relays_live(), true).unwrap();
        let mut accounts: BTreeMap<String, Vec<Pubkey>> = BTreeMap::new();
        let sender_list = vec![Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32])];
        accounts.insert("helius_sender_fra".into(), sender_list.clone());
        accounts.insert("helius_sender_tyo".into(), sender_list.clone());
        accounts.insert("jito_fra".into(), vec![Pubkey::new_from_array([4; 32])]);
        accounts.insert("node1_fra".into(), vec![Pubkey::new_from_array([5; 32])]);
        let placeholder = Pubkey::new_from_array([0x7A; 32]);
        // the leader is in fra, where the fixed fra copy goes: six copies, two of them on the fra
        // lane with different tip accounts
        let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Fra), None);
        assert!(b.leader_used && !b.leader_fallback && !b.leader_dropped, "{b:?}");
        assert_eq!(b.targets.len(), 6);
        let fra: Vec<&RelayTarget> = b.targets.iter().filter(|t| t.relay == "helius_sender_fra").collect();
        assert_eq!(fra.len(), 2);
        assert_ne!(fra[0].tip_account, fra[1].tip_account, "two copies, two signatures");
        assert_eq!((fra[0].tip_lamports, fra[0].priority_fee_lamports), (fra[1].tip_lamports, fra[1].priority_fee_lamports));
        // no leader known: the fallback is fra too — still a second copy, both facts counted
        let b = burst_targets(&plan, &accounts, placeholder, 11, None, None);
        assert!(!b.leader_used && b.leader_fallback && !b.leader_dropped);
        assert_eq!(b.targets.len(), 6);
        // one shared account: the second copy would repeat the fixed copy's bytes — dropped
        let mut one = accounts.clone();
        one.insert("helius_sender_fra".into(), vec![Pubkey::new_from_array([1; 32])]);
        let b = burst_targets(&plan, &one, placeholder, 11, Some(Region::Fra), None);
        assert!(b.leader_dropped && b.targets.len() == 5);
        // the key is refused on a fixed path and with an unknown value
        let mut bad = table_json(10_000_000);
        bad["buy"][0]["on_shared_lane"] = "second_copy".into();
        assert!(BurstTable::parse(&bad).unwrap_err().contains("leader"));
        let mut bad2 = table_json(10_000_000);
        bad2["buy"][1]["on_shared_lane"] = "twice".into();
        assert!(BurstTable::parse(&bad2).unwrap_err().contains("on_shared_lane"));
    }
}
