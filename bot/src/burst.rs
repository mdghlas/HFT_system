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
//!
//! The published minimums are checked here for EVERY send kind since the 2026-10-03 review
//! (E-03, `check_send_minimums`): the burst's paths as before, and the sells, a buy without the
//! burst and the tipless service sends, which used to reach the relays unchecked.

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
                path_floor(p.variant, p.tip_lamports, priority, &p.relay, r, true).map_err(|e| format!("landing.burst.buy[{}]: {e}", p.path))?;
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

/// What a run sends, by kind (review E-03, 2026-10-03): each is checked against the published
/// minimums of the relay its copies go through (`check_send_minimums`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendKind {
    /// a BUY copy on one path of the burst table
    BurstBuy,
    /// a BUY copy on an engine relay (the burst is off)
    Buy,
    /// a SELL copy on an engine relay
    Sell,
    /// the tipless RECLAIM on the service relay
    Reclaim,
    /// the tipless SWEEP on the service relay
    Sweep,
}

impl SendKind {
    pub const fn name(self) -> &'static str {
        match self {
            SendKind::BurstBuy | SendKind::Buy => "BUY",
            SendKind::Sell => "SELL",
            SendKind::Reclaim => "RECLAIM",
            SendKind::Sweep => "SWEEP",
        }
    }
}

/// The fees every send kind of a run carries, as the engine and the config give them.
#[derive(Debug, Clone, Copy)]
pub struct SendFees<'a> {
    /// the engine's `landing.relays`: one SELL copy each, and one BUY copy each without the burst
    pub engine_relays: &'a [String],
    /// the engine's `landing.tips_lamports`
    pub tips: &'a crate::landing::Tips,
    /// the engine's `landing.priority_fee_lamports` `(buy, sell)`
    pub priority: (u64, u64),
    /// the burst table when `landing.burst_buys` is set (the buys go out as its paths)
    pub burst: Option<&'a BurstTable>,
    /// `landing.service_relay`: the lane of the tipless RECLAIM and SWEEP
    pub service_relay: &'a str,
}

/// One burst path's tip and priority against the published minimums of the relay its copy goes
/// through (`relays.<relay>`): the tip floor of its variant (Sender Max, node1, a Jito bundle,
/// Nozomi, bloXroute: `min_tip_lamports`; Sender SWQoS-only: `min_tip_swqos_lamports`; the plain
/// path: none) and, on a Sender lane, `min_priority_fee_lamports`.  `live`: a minimum the config
/// does not declare is itself an error — a run that sends needs the provider's published figure;
/// otherwise only what is declared is compared.
fn path_floor(variant: Variant, tip: u64, priority: u64, relay: &str, r: &RelayCfg, live: bool) -> Result<(), String> {
    let need = |key: &str, v: Option<u64>| -> Result<Option<u64>, String> {
        match v {
            None if live => Err(format!("relays.{relay}.{key} is not declared; a live run needs the provider's published minimum (CLAUDE.md §3.5)")),
            v => Ok(v),
        }
    };
    match variant {
        Variant::SenderMax | Variant::Quic | Variant::JitoBundle | Variant::Nozomi | Variant::Bloxroute => {
            if let Some(min) = need("min_tip_lamports", r.min_tip_lamports)? {
                if tip < min {
                    return Err(format!("tip {tip} is under relays.{relay}.min_tip_lamports {min}"));
                }
            }
        }
        Variant::SenderSwqos => {
            if let Some(min) = need("min_tip_swqos_lamports", r.min_tip_swqos_lamports)? {
                if tip < min {
                    return Err(format!("tip {tip} is under relays.{relay}.min_tip_swqos_lamports {min}"));
                }
            }
        }
        Variant::Plain => {}
    }
    if variant.is_sender() {
        if let Some(min) = need("min_priority_fee_lamports", r.min_priority_fee_lamports)? {
            if priority < min {
                return Err(format!("priority {priority} is under relays.{relay}.min_priority_fee_lamports {min}"));
            }
        }
    }
    Ok(())
}

/// A relay that takes a tip for its service — by protocol and by the name's family, the rule
/// `relay::wire` builds the relay's own lane by: node1 (QUIC), Helius Sender, Jito, Nozomi,
/// bloXroute.  Anything else is a plain RPC lane.
fn is_tip_relay(name: &str, r: &RelayCfg) -> bool {
    r.protocol.as_deref() == Some("quic") || ["helius_sender", "jito", "nozomi", "bloxroute"].iter().any(|family| name.starts_with(family))
}

/// Review E-03 (2026-10-03): every send kind's tip and priority against the published minimums
/// of the relay its copy goes through — until now only the burst's BUY paths were compared
/// (`BurstPlan::resolve`), and a sell, a buy without the burst and the service sends never were.
/// One line per kind and relay under a minimum, each naming both; empty = nothing is.
///
/// * BUY, with the burst: every path as `resolve` checks it, and a leader path also against
///   every regional Sender relay the config declares (its copy goes to the leader's region with
///   the path's own tip and priority).  Without the burst: one copy per engine relay at
///   `tips.buy` and the buy rung.
/// * SELL: one copy per engine relay at `Tips::for_copy` (a Jito relay: `jito_sell`) and the
///   sell rung.  An engine relay needs `min_tip_lamports`; a Helius Sender relay also
///   `min_priority_fee_lamports` — Sender refuses a copy without both a tip and a priority fee
///   (helius.dev, re-read 2026-10-03), which is every sell of an engine whose sell rung is 0.
/// * RECLAIM and SWEEP: tipless and without a priority fee ON PURPOSE, through
///   `landing.service_relay` (SPEC §6.1, DECISIONS 67(c)).  Legal on a plain RPC lane; a tip
///   relay, or a relay that declares a minimum above 0, refuses them.
///
/// `live` = the config sends: a minimum it does not declare, or a relay it lacks, is a line too.
/// A shadow config is judged on the minimums it carries (its lines are warnings: nothing of it is
/// sent).  With the fee rule on a buy bids at least the rung, so the rung is the case to check.
pub fn check_send_minimums(fees: &SendFees<'_>, relays: &BTreeMap<String, RelayCfg>, live: bool) -> Vec<String> {
    use crate::templates::Template;
    let mut out: Vec<String> = Vec::new();
    // ---- BUY, as the burst's paths
    if let Some(table) = fees.burst {
        for p in &table.buy {
            let priority = p.priority_fee_lamports(fees.priority.0);
            let mut lanes: Vec<String> = vec![p.relay.clone()];
            if p.region == PathRegion::Leader {
                lanes.extend(Region::ALL.iter().map(|r| r.sender_relay()).filter(|n| *n != p.relay && relays.contains_key(n)));
            }
            for relay in lanes {
                let said = match relays.get(&relay) {
                    Some(r) => path_floor(p.variant, p.tip_lamports, priority, &relay, r, live).err(),
                    None => Some(format!("relays.{relay} is not in the config")),
                };
                if let Some(why) = said {
                    out.push(format!("{} path {} on {relay}: {why}", SendKind::BurstBuy.name(), p.path));
                }
            }
        }
    }
    // ---- the engine relays' own copies: the sells always, the buys when the burst is off
    let mut kinds: Vec<(SendKind, Template, u64, &str)> = Vec::new();
    if fees.burst.is_none() {
        kinds.push((SendKind::Buy, Template::Buy, fees.priority.0, "buy"));
    }
    kinds.push((SendKind::Sell, Template::Sell, fees.priority.1, "sell"));
    for (kind, template, priority, side) in kinds {
        for relay in fees.engine_relays {
            let Some(r) = relays.get(relay) else {
                if live {
                    out.push(format!("{} on {relay}: relays.{relay} is not in the config", kind.name()));
                }
                continue;
            };
            let tip = fees.tips.for_copy(relay, template);
            let tip_key = if kind == SendKind::Sell && relay.starts_with("jito") { "jito_sell" } else { side };
            match r.min_tip_lamports {
                Some(min) if tip < min => out.push(format!("{} on {relay}: tip {tip} lamports (landing.tips_lamports.{tip_key}) is under relays.{relay}.min_tip_lamports {min}", kind.name())),
                None if live => out.push(format!("{} on {relay}: relays.{relay}.min_tip_lamports is not declared; a run that sends needs the provider's published minimum (CLAUDE.md §3.5)", kind.name())),
                _ => {}
            }
            // `min_priority_fee_lamports` is Helius Sender's key (as for the burst's paths: the
            // priority floor is read on a Sender lane only)
            if !relay.starts_with("helius_sender") {
                continue;
            }
            match r.min_priority_fee_lamports {
                Some(min) if priority < min => out.push(format!(
                    "{} on {relay}: priority {priority} lamports (landing.priority_fee_lamports.{side}) is under relays.{relay}.min_priority_fee_lamports {min} — Helius Sender refuses a copy without both a tip and a priority fee",
                    kind.name()
                )),
                None if live => out.push(format!("{} on {relay}: relays.{relay}.min_priority_fee_lamports is not declared; a run that sends needs the provider's published minimum (CLAUDE.md §3.5)", kind.name())),
                _ => {}
            }
        }
    }
    // ---- the service sends: tipless by design, legal on a plain lane only
    let service = fees.service_relay;
    for kind in [SendKind::Reclaim, SendKind::Sweep] {
        let head = format!("{} on {service} (landing.service_relay)", kind.name());
        let Some(r) = relays.get(service) else {
            if live {
                out.push(format!("{head}: relays.{service} is not in the config"));
            }
            continue;
        };
        let why = match (r.min_tip_lamports.unwrap_or(0), r.min_priority_fee_lamports.unwrap_or(0)) {
            (tip, _) if tip > 0 => Some(format!("relays.{service}.min_tip_lamports is {tip}")),
            (_, prio) if prio > 0 => Some(format!("relays.{service}.min_priority_fee_lamports is {prio}")),
            _ if is_tip_relay(service, r) => Some(format!("{service} is a tip relay, and no tip relay forwards a tipless transaction")),
            _ => None,
        };
        if let Some(why) = why {
            out.push(format!("{head}: a {} carries no tip and no priority fee on purpose (SPEC §6.1, DECISIONS 67(c)) and {why} — the service relay must be a plain RPC lane", kind.name()));
        }
    }
    out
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
#[path = "burst_tests.rs"]
mod tests;
