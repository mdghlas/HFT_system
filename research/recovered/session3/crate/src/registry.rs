//! The registry: a permanent record of every wallet and creator that has ever passed the
//! registration bar (`--registry-bar`: listed and confirmed, or, under `listed`, also
//! listed as hot / strict / good / strong), and the **follow list** a live sniper loads
//! from it.
//!
//! * An entry is added the first time its accumulator qualifies and updated on every report
//!   round while the accumulator exists; when the accumulator is evicted the entry keeps its
//!   last values and only its age (`hours_since_seen`, `status`, the recency factor of the
//!   `follow_score`) keeps moving. A wallet that turns cold after having been hot stays, with
//!   `best_class` above `class` and `demoted = true`.
//! * At start the registry is loaded before the checkpoint and merged into the books once
//!   the checkpoint is in: an entry with more all-time outcomes than its accumulator (the
//!   checkpoint is older) replaces the accumulator's history; an `active` or `idle` entry
//!   without an accumulator (evicted, or a `--fresh` start) seeds one carrying only its
//!   history, so the all-time record continues while the 50-outcome ring restarts. A
//!   dormant entry is not seeded: its history is re-attached the moment its wallet triggers
//!   again (`Engine::record_wallet` / `record_creator` look every new accumulator up here),
//!   and the same re-attachment covers a registered wallet evicted at runtime. An entry
//!   never accepts a history with fewer outcomes than the one it holds.
//! * Entries seen within `--registry-dormant-hours` (`active`, `idle`) shield their
//!   accumulators from least-recently-seen eviction ([`crate::score::Book::set_protected`]);
//!   the protected sets are in place before the merge seeds anything.
//! * Ageing uses the slot distance while the stream is live; before the first notification
//!   of a run (and for an entry whose last trigger lies beyond the current slot) it uses the
//!   wall clock against `last_seen_utc`, so a start or an early exit never revives dormant
//!   entries with a zero age.
//! * **Archive.** The in-memory registry holds only the entries seen within the dormant
//!   bound. At every registry write round (and on shutdown) each dormant entry is appended
//!   to `registry_archive.jsonl` (append-only, one full entry per line with `archived_utc`
//!   and `archived_slot`, never rewritten) and removed from the map; a compact
//!   [`IndexRecord`] stays in the archive index (about 150 bytes: the registration dates,
//!   the best class, the reactivation count and the all-time sums without the ring). A new
//!   accumulator for an archived key inherits those sums (`Engine` counts it as
//!   `reattached_from_archive`), and when the wallet qualifies again its new entry takes
//!   `first_registered` from the index, `reactivations + 1`, and the index record goes
//!   (when the entry goes dormant again it is appended again; readers take the last record
//!   of a key). At start the archive is streamed line by line (a corrupt line is counted
//!   and skipped), the last record of a key by `archived_slot` wins, and between an index
//!   record and a `registry.json` entry the newer of `archived_slot` / `updated_slot` wins.
//! * The follow list ranks the in-memory entries by `follow_score` inside three groups
//!   (stable, then confirmed, then provisional), leaves out dormant entries and cold / bad
//!   classes, honours `--confirmed-only` and `--min-followers`, keeps the top `--follow-top`
//!   (the counts stay complete), and gives each entry `bot_hints`: what to wait for, the
//!   on-chain guard of the target system, how early to land and what size.
//!
//! Files: `registry.json` / `registry.csv` (every in-memory entry, by `follow_score`),
//! written atomically every `--registry-interval` and on shutdown; `follow_list.json` /
//! `follow_list.csv`, written at report rounds when the registry changed since the last
//! write (an add, an update that changed an entry's record, a status transition or an
//! archive) and on shutdown; `registry_archive.jsonl`, appended. The registry files are
//! streamed entry by entry from a source the caller supplies (the reporter looks the
//! entries up under short engine locks in the order the round fixed), never built as one
//! buffer or cloned as a whole; the JSON is compact and carries the 30-day ring once
//! (`history.d`; `all_time` is rebuilt from it at load). `--fresh` keeps the registry;
//! `--fresh-registry` moves `registry.json` and `registry_archive.jsonl` to `.bak` names
//! (never over an earlier backup).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize, Serializer};
use tracing::{debug, warn};

use crate::config::{CREATOR_POSITIONS, DEFAULT_DORMANT_HOURS, IMPACT_CAP_SOL, RegistryBar};
use crate::decode::Pubkey;
use crate::report::{backup_path, write_atomic, write_atomic_with};
use crate::score::{self, AllTime, Book, Confidence, CreatorAcc, CreatorScore, History, HistorySums, ScoreParams, WalletAcc, WalletScore};

/// Bumped when the file layout changes (fields added since version 1 have defaults:
/// `reactivations`, `history.da`).
pub const REGISTRY_VERSION: u32 = 1;
/// `active` within this many hours of the last trigger, `idle` up to the dormant bound.
pub const ACTIVE_HOURS: f64 = 24.0;
/// A creator position is worth landing at while its edge is at least this (SOL per SOL).
pub const MIN_POSITION_EDGE: f64 = 0.02;
/// The copy must land within this many slots of the trigger (the one-slot flip).
pub const DEADLINE_SLOTS: u64 = 1;

pub const STATUS_DEF: &str = "status: active = last trigger within 24 h, idle = 24 h to --registry-dormant-hours (default 168 h), dormant = older (hours_since_seen from the slot distance at 2.5 slots/s while the stream is live; from last_seen_utc and the wall clock before the first notification of a run; a dormant entry keeps ageing after its accumulator is evicted and is moved to registry_archive.jsonl at the next registry write)";
pub const HISTORY_DEF: &str = "history: raw all-time sums of the accumulator (fs first_seen_slot, ts last trigger chain time, nt outcomes, wt wins, da UTC days with an outcome over the whole life, s1/s2 sum of T1 and its square, ng G>=1, nf f5_others>=1, nk followers_5>=2, sg sum of g_others, d ring rows [day, n, wins, sum_t1, n_f5_others_ge1], day = days since 1970-01-01 UTC); all_time is derived from it and carries the ring only as days_active / days_positive / triggers_per_active_day here";
pub const ARCHIVE_DEF: &str = "archive: registry_archive.jsonl holds one full entry per line (plus archived_utc, archived_slot) for every entry that went dormant, appended at every registry write and never rewritten; the last line of an address wins; reactivations counts how many times the entry came back from the archive";
pub const FOLLOW_RANKING: &str = "group (stable, then confirmed, then provisional), then follow_score descending";
pub const FOLLOW_FILTERS: &str = "excluded: dormant entries, class cold or bad; --confirmed-only keeps confirmed entries only; --min-followers requires that median followers_5; --follow-top keeps the first N entries after ranking (counts.total, stable, confirmed, provisional stay complete; counts.written and counts.cut_by_top say what the file holds)";

/// The registration rule as written into the files.
pub fn registry_rule(bar: RegistryBar) -> &'static str {
    match bar {
        RegistryBar::Confirmed => "an entry is added the first report round that finds a listed wallet or creator confirmed (any class), then updated every report round while its accumulator exists and kept, ageing, after eviction; its history is re-attached when the wallet triggers again and never replaced by a shorter one; a wallet cold after having been hot stays with demoted = true; dormant entries move to registry_archive.jsonl",
        RegistryBar::Listed => "an entry is added the first report round that finds a listed wallet hot or strict (creator: good or strong) or confirmed, then updated every report round while its accumulator exists and kept, ageing, after eviction; its history is re-attached when the wallet triggers again and never replaced by a shorter one; a wallet cold after having been hot stays with demoted = true; dormant entries move to registry_archive.jsonl",
    }
}
pub const BOT_HINTS_DEF: &str = "bot_hints: trigger = what to wait for; guard = the on-chain check of the target system (wallets: the whale's lamports must have dropped below its balance before the pending buy, the 0x1c guard; creators: clock.slot <= create_slot + 1); land_at_position = the latest fill position whose recency-weighted edge is still >= 0.02 SOL per SOL (wallets are measured at position 1 only; 0 = no position pays); expected_g_sol_p50 = median SOL of other-wallet inflow behind the trigger in its slot; deadline_slots = 1 (the one-slot flip); size_hint_sol = min(median trigger size, 1 SOL impact cap: the edge was simulated with a 1 SOL copy)";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Wallet,
    Creator,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Wallet => "wallet",
            Role::Creator => "creator",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Active,
    Idle,
    Dormant,
}

impl Status {
    /// Active up to 24 h (or the dormant bound when that is lower), idle up to
    /// `dormant_hours`, dormant beyond.
    pub fn of(hours_since_seen: f64, dormant_hours: f64) -> Status {
        if hours_since_seen <= ACTIVE_HOURS.min(dormant_hours) {
            Status::Active
        } else if hours_since_seen <= dormant_hours {
            Status::Idle
        } else {
            Status::Dormant
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Status::Active => "active",
            Status::Idle => "idle",
            Status::Dormant => "dormant",
        }
    }

    /// Active and idle entries shield their accumulators from eviction.
    pub fn is_protected(self) -> bool {
        !matches!(self, Status::Dormant)
    }
}

/// The instant of a report round.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    /// The engine's slot: the newest streamed slot, or, before the first notification of
    /// a run, the slot of the files it was restored from.
    pub slot: u64,
    pub utc: DateTime<Utc>,
    /// Whether `slot` comes from the live stream (ages are measured in slots) rather than
    /// from a file (ages are measured on the wall clock against `last_seen_utc`).
    pub streaming: bool,
}

impl Now {
    pub fn current(slot: u64, streaming: bool) -> Self {
        Self {
            slot,
            utc: Utc::now(),
            streaming,
        }
    }

    pub fn stamp(&self) -> String {
        self.utc.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    }

    /// Hours between `utc` (RFC 3339) and this instant; `None` when it does not parse.
    fn hours_since_utc(&self, utc: &str) -> Option<f64> {
        let then = DateTime::parse_from_rfc3339(utc).ok()?;
        Some((self.utc.timestamp() - then.timestamp()).max(0) as f64 / 3600.0)
    }
}

/// Unix seconds of an RFC 3339 stamp; 0 when it does not parse.
fn ts_of(utc: &str) -> i64 {
    DateTime::parse_from_rfc3339(utc).map_or(0, |t| t.timestamp())
}

/// The RFC 3339 stamp of unix seconds, or `fallback` for 0.
fn utc_or(ts: i64, fallback: &str) -> String {
    score::utc_of(ts).unwrap_or_else(|| fallback.to_string())
}

/// Recency-weighted statistics both roles share.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Common {
    pub edge_pos1: f64,
    pub std_pos1: f64,
    pub sharpe: f64,
    pub t_stat: f64,
    pub win: f64,
    pub p_g_ge1: f64,
    pub f5_median: f64,
    pub hit: f64,
    pub flow: f64,
    pub f5_others_median: f64,
    pub g_others_median: f64,
    pub followers_5_median: f64,
    pub p_f5_others_ge1: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WalletDetail {
    pub curve_sol: f64,
    pub size_sol: f64,
    pub size_median: f64,
    pub curve_p90: f64,
    pub creator_sold: f64,
    pub route: String,
    pub route_share: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CreatorDetail {
    pub edge_by_position: [f64; CREATOR_POSITIONS],
    pub win_by_position: [f64; CREATOR_POSITIONS],
    pub reach_sol: f64,
    pub rug_rate: f64,
    pub dev_buy_sol: f64,
    pub dev_buy_median: f64,
    pub launch_route: String,
    pub launch_route_share: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegistryEntry {
    pub address: Pubkey,
    pub role: Role,
    pub status: Status,
    pub first_registered_utc: String,
    pub first_registered_slot: u64,
    pub first_seen_slot: u64,
    pub last_seen_slot: u64,
    pub last_seen_utc: Option<String>,
    pub hours_since_seen: f64,
    pub class: String,
    pub best_class: String,
    pub best_class_utc: String,
    pub best_class_slot: u64,
    /// The current class is below the best class ever (cold after hot, bad after good, ...).
    pub demoted: bool,
    pub conf: Confidence,
    pub stable: bool,
    pub motion: bool,
    pub follow_score: f64,
    /// How many times the entry came back from the archive (0 for a first registration).
    #[serde(default)]
    pub reactivations: u32,
    /// Outcomes and distinct mints of the current 50-outcome ring.
    pub n: u32,
    pub mints: u32,
    /// Derived from `history`: written without its `days` ring (that is `history.d`) and
    /// rebuilt from `history` at load.
    #[serde(serialize_with = "all_time_summary", skip_deserializing)]
    pub all_time: AllTime,
    pub current: Common,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallet: Option<WalletDetail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator: Option<CreatorDetail>,
    /// The accumulator's raw all-time sums (for the startup merge).
    pub history: History,
    /// Slot of the last update from a live accumulator.
    pub updated_slot: u64,
    /// Whether a live accumulator backed the last report round.
    pub live: bool,
}

/// `AllTime` without its `days` ring, for the registry file (every scalar, borrowed).
#[derive(Serialize)]
struct AllTimeSummary<'a> {
    first_seen_slot: u64,
    n_total: u32,
    wins_total: u32,
    win_all: f64,
    mean_all: f64,
    std_all: f64,
    sharpe_all: f64,
    t_all: f64,
    p_g_ge1_all: f64,
    p_f5_others_ge1_all: f64,
    p_followers_ge2_all: f64,
    g_others_mean_all: f64,
    days_active: u32,
    days_positive: u32,
    triggers_per_active_day: f64,
    days_active_total: u32,
    /// Where the ring is in this file.
    days: &'a str,
}

/// Serialises `all_time` without the ring (see [`AllTimeSummary`]).
fn all_time_summary<S: Serializer>(a: &AllTime, s: S) -> Result<S::Ok, S::Error> {
    AllTimeSummary {
        first_seen_slot: a.first_seen_slot,
        n_total: a.n_total,
        wins_total: a.wins_total,
        win_all: a.win_all,
        mean_all: a.mean_all,
        std_all: a.std_all,
        sharpe_all: a.sharpe_all,
        t_all: a.t_all,
        p_g_ge1_all: a.p_g_ge1_all,
        p_f5_others_ge1_all: a.p_f5_others_ge1_all,
        p_followers_ge2_all: a.p_followers_ge2_all,
        g_others_mean_all: a.g_others_mean_all,
        days_active: a.days_active,
        days_positive: a.days_positive,
        triggers_per_active_day: a.triggers_per_active_day,
        days_active_total: a.days_active_total,
        days: "see history.d",
    }
    .serialize(s)
}

/// What one report round observed about an entry, from either score.
struct Observed<'a> {
    class: &'static str,
    conf: Confidence,
    stable: bool,
    motion: bool,
    n: u32,
    mints: u32,
    last_seen_slot: u64,
    last_seen_utc: Option<String>,
    all_time: &'a AllTime,
    current: Common,
    wallet: Option<WalletDetail>,
    creator: Option<CreatorDetail>,
    history: &'a History,
}

impl<'a> Observed<'a> {
    fn wallet(s: &'a WalletScore) -> Self {
        Self {
            class: s.class.name(),
            conf: s.conf,
            stable: s.stable,
            motion: s.motion,
            n: s.n,
            mints: s.mints,
            last_seen_slot: s.last_seen,
            last_seen_utc: s.last_seen_utc.clone(),
            all_time: &s.all_time,
            current: Common {
                edge_pos1: s.edge_pos1,
                std_pos1: s.std_pos1,
                sharpe: s.sharpe,
                t_stat: s.t_stat,
                win: s.win,
                p_g_ge1: s.p_g_ge1,
                f5_median: s.f5_median,
                hit: s.hit,
                flow: s.flow,
                f5_others_median: s.f5_others_median,
                g_others_median: s.g_others_median,
                followers_5_median: s.followers_5_median,
                p_f5_others_ge1: s.p_f5_others_ge1,
            },
            wallet: Some(WalletDetail {
                curve_sol: s.curve_sol,
                size_sol: s.size_sol,
                size_median: s.size_median,
                curve_p90: s.curve_p90,
                creator_sold: s.creator_sold,
                route: s.route.clone(),
                route_share: s.route_share,
            }),
            creator: None,
            history: &s.history,
        }
    }

    fn creator(s: &'a CreatorScore) -> Self {
        Self {
            class: s.class.name(),
            conf: s.conf,
            stable: s.stable,
            motion: s.motion,
            n: s.launches,
            mints: s.mints,
            last_seen_slot: s.last_launch,
            last_seen_utc: s.last_seen_utc.clone(),
            all_time: &s.all_time,
            current: Common {
                edge_pos1: s.edge_pos1,
                std_pos1: s.std_pos1,
                sharpe: s.sharpe,
                t_stat: s.t_stat,
                win: s.win_by_position[0],
                p_g_ge1: s.p_g_ge1,
                f5_median: s.f5_median,
                hit: s.hit,
                flow: s.flow,
                f5_others_median: s.f5_others_median,
                g_others_median: s.g_others_median,
                followers_5_median: s.followers_5_median,
                p_f5_others_ge1: s.p_f5_others_ge1,
            },
            wallet: None,
            creator: Some(CreatorDetail {
                edge_by_position: s.edge_by_position,
                win_by_position: s.win_by_position,
                reach_sol: s.reach_sol,
                rug_rate: s.rug_rate,
                dev_buy_sol: s.dev_buy_sol,
                dev_buy_median: s.dev_buy_median,
                launch_route: s.launch_route.clone(),
                launch_route_share: s.launch_route_share,
            }),
            history: &s.history,
        }
    }
}

impl RegistryEntry {
    /// A new entry from this round's observation. With a `prior` archive record (the key
    /// came back from the archive) the registration dates, the best class ever, the
    /// reactivation count (plus one) and the all-time sums continue from it.
    fn new(address: Pubkey, role: Role, o: Observed<'_>, now: &Now, prior: Option<IndexRecord>, dormant_hours: f64) -> Self {
        let mut e = RegistryEntry {
            address,
            role,
            status: Status::Active,
            first_registered_utc: now.stamp(),
            first_registered_slot: now.slot,
            first_seen_slot: o.all_time.first_seen_slot,
            last_seen_slot: o.last_seen_slot,
            last_seen_utc: None,
            hours_since_seen: 0.0,
            class: o.class.to_string(),
            best_class: o.class.to_string(),
            best_class_utc: now.stamp(),
            best_class_slot: now.slot,
            demoted: false,
            conf: o.conf,
            stable: o.stable,
            motion: o.motion,
            follow_score: 0.0,
            reactivations: 0,
            n: o.n,
            mints: o.mints,
            all_time: AllTime::default(),
            current: Common::default(),
            wallet: None,
            creator: None,
            history: History::default(),
            updated_slot: now.slot,
            live: true,
        };
        if let Some(p) = prior {
            e.first_registered_utc = utc_or(p.first_registered_ts, &e.first_registered_utc);
            e.first_registered_slot = p.first_registered_slot;
            e.reactivations = p.reactivations.saturating_add(1);
            if p.best_class_rank > score::class_rank(o.class) {
                e.best_class = class_of_rank(role, p.best_class_rank).to_string();
                e.best_class_utc = utc_or(p.best_class_ts, &e.best_class_utc);
                e.best_class_slot = p.best_class_slot;
            }
            e.last_seen_slot = e.last_seen_slot.max(p.last_seen_slot);
            e.first_seen_slot = p.sums.first_seen;
            e.history = p.history();
            e.all_time = e.history.all_time();
        }
        e.apply(o, now, dormant_hours);
        e
    }

    /// The fields whose change means the follow list is stale: a new outcome, a later
    /// trigger, or a class / confidence / stability / motion change.
    fn fingerprint(&self) -> (u32, u64, u8, bool, Confidence, bool, bool) {
        (
            self.history.n_total,
            self.last_seen_slot,
            score::class_rank(&self.class),
            self.demoted,
            self.conf,
            self.stable,
            self.motion,
        )
    }

    /// Takes this round's observation over; the best class ever is kept. The all-time
    /// record (`history`, `all_time`, `first_seen_slot`) is taken only when it holds at
    /// least as many outcomes as the entry's own: an accumulator that lost its history
    /// can never shrink the permanent record. Returns whether the record was refused.
    fn apply(&mut self, o: Observed<'_>, now: &Now, dormant_hours: f64) -> bool {
        if score::class_rank(o.class) > score::class_rank(&self.best_class) {
            self.best_class = o.class.to_string();
            self.best_class_utc = now.stamp();
            self.best_class_slot = now.slot;
        }
        self.class = o.class.to_string();
        self.demoted = score::class_rank(&self.class) < score::class_rank(&self.best_class);
        self.conf = o.conf;
        self.stable = o.stable;
        self.motion = o.motion;
        self.n = o.n;
        self.mints = o.mints;
        self.last_seen_slot = self.last_seen_slot.max(o.last_seen_slot);
        if o.last_seen_utc.is_some() {
            self.last_seen_utc = o.last_seen_utc;
        }
        let refused = o.history.n_total < self.history.n_total;
        if refused {
            // The observed stability was judged on the shorter record; judge it on ours.
            let a = &self.all_time;
            self.stable = score::stable(o.conf, a.days_active, a.days_positive, a.t_all);
        } else {
            self.first_seen_slot = o.all_time.first_seen_slot;
            self.all_time = o.all_time.clone();
            self.history = o.history.clone();
        }
        self.current = o.current;
        self.wallet = o.wallet;
        self.creator = o.creator;
        self.updated_slot = now.slot;
        self.live = true;
        self.refresh(now, dormant_hours);
        refused
    }

    /// Ages the entry to `now`: hours since seen, status and the follow score's recency
    /// factor (its other inputs are the last observed values). The age is the slot
    /// distance while the stream is live and the entry's last trigger is not ahead of
    /// `now.slot`; otherwise it is the wall-clock distance from `last_seen_utc`, and when
    /// that is unknown the stored age is kept. Returns whether the status changed.
    pub fn refresh(&mut self, now: &Now, dormant_hours: f64) -> bool {
        let hours = if now.streaming && now.slot >= self.last_seen_slot {
            Some(score::hours_since(now.slot, self.last_seen_slot))
        } else {
            self.last_seen_utc.as_deref().and_then(|utc| now.hours_since_utc(utc))
        };
        if let Some(h) = hours {
            self.hours_since_seen = h;
        }
        let before = self.status;
        self.status = Status::of(self.hours_since_seen, dormant_hours);
        self.follow_score = score::follow_score(
            self.all_time.sharpe_all,
            self.all_time.p_g_ge1_all,
            self.motion,
            self.all_time.days_active,
            self.hours_since_seen,
        );
        self.status != before
    }

    /// Edge at the position the bot should land at (position 1 for wallets).
    pub fn edge_at_landing(&self) -> f64 {
        match &self.creator {
            Some(c) => {
                let k = land_at_position(&c.edge_by_position);
                if k == 0 { c.edge_by_position[0] } else { c.edge_by_position[k - 1] }
            }
            None => self.current.edge_pos1,
        }
    }

    /// The mechanism of the target system this entry maps onto.
    pub fn bot_hints(&self) -> BotHints {
        match &self.creator {
            Some(c) => BotHints {
                trigger: format!("create_v2 by {} with dev buy about {:.2} SOL", self.address, c.dev_buy_median),
                guard: format!("clock.slot <= create_slot + {DEADLINE_SLOTS}"),
                land_at_position: land_at_position(&c.edge_by_position),
                expected_g_sol_p50: self.current.g_others_median,
                deadline_slots: DEADLINE_SLOTS,
                size_hint_sol: IMPACT_CAP_SOL,
                rug_rate: Some(c.rug_rate),
            },
            None => {
                let w = self.wallet.clone().unwrap_or_default();
                BotHints {
                    trigger: format!(
                        "buy >= {:.2} SOL by {} on a curve with <= {:.1} SOL real",
                        w.size_median, self.address, w.curve_p90
                    ),
                    guard: format!("lamports({}) < its balance before the pending buy (the target's 0x1c guard)", self.address),
                    land_at_position: 1,
                    expected_g_sol_p50: self.current.g_others_median,
                    deadline_slots: DEADLINE_SLOTS,
                    size_hint_sol: w.size_median.min(IMPACT_CAP_SOL),
                    rug_rate: None,
                }
            }
        }
    }
}

/// The largest position `k` (1-based) whose edge is still at least `MIN_POSITION_EDGE`;
/// 0 when no position pays.
pub fn land_at_position(edge_by_position: &[f64]) -> usize {
    edge_by_position
        .iter()
        .rposition(|e| *e >= MIN_POSITION_EDGE)
        .map_or(0, |i| i + 1)
}

/// The class name of a rank (`score::class_rank`) for a role: the archive index keeps the
/// best class as its rank.
pub fn class_of_rank(role: Role, rank: u8) -> &'static str {
    match (role, rank) {
        (Role::Wallet, 3) => "strict",
        (Role::Wallet, 2) => "hot",
        (Role::Wallet, 0) => "cold",
        (Role::Creator, 3) => "strong",
        (Role::Creator, 2) => "good",
        (Role::Creator, 0) => "bad",
        _ => "neutral",
    }
}

/// The registration bar for a wallet: listed and confirmed, or under `listed` also
/// listed and hot / strict.
pub fn wallet_qualifies(bar: RegistryBar, s: &WalletScore) -> bool {
    s.listed
        && match bar {
            RegistryBar::Confirmed => s.conf.is_confirmed(),
            RegistryBar::Listed => s.class.is_hot() || s.conf.is_confirmed(),
        }
}

/// The registration bar for a creator: listed and confirmed, or under `listed` also
/// listed and good / strong.
pub fn creator_qualifies(bar: RegistryBar, s: &CreatorScore) -> bool {
    s.listed
        && match bar {
            RegistryBar::Confirmed => s.conf.is_confirmed(),
            RegistryBar::Listed => s.class.is_good() || s.conf.is_confirmed(),
        }
}

// ---------------------------------------------------------------------------------------
// the archive index
// ---------------------------------------------------------------------------------------

/// What stays in memory for an archived entry: the registration dates, the best class ever
/// (as its rank), the reactivation count and the all-time sums without the ring (the ring
/// of an archived entry lives in the archive file and in the accumulator, if any). 120
/// bytes, 160 with its key, about 185 with the hash map's control bytes and load factor
/// (pinned by a test).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IndexRecord {
    pub first_registered_ts: i64,
    pub best_class_ts: i64,
    pub first_registered_slot: u64,
    pub last_seen_slot: u64,
    pub best_class_slot: u64,
    /// The slot the record was archived at (the precedence key against `registry.json`).
    pub archived_slot: u64,
    pub reactivations: u32,
    pub best_class_rank: u8,
    /// `first_seen`, `last_ts`, the counts and sums, `days_active_total`.
    pub sums: HistorySums,
}

impl IndexRecord {
    /// The record of an entry archived at `archived_slot`.
    fn from_entry(e: &RegistryEntry, archived_slot: u64) -> Self {
        IndexRecord {
            first_registered_ts: ts_of(&e.first_registered_utc),
            best_class_ts: ts_of(&e.best_class_utc),
            first_registered_slot: e.first_registered_slot,
            last_seen_slot: e.last_seen_slot,
            best_class_slot: e.best_class_slot,
            archived_slot,
            reactivations: e.reactivations,
            best_class_rank: score::class_rank(&e.best_class),
            sums: e.history.sums(),
        }
    }

    /// The all-time record a new accumulator (or a new entry) continues from.
    pub fn history(&self) -> History {
        History::from_sums(self.sums)
    }

    /// Takes a longer all-time record over (an accumulator that grew while the key was
    /// archived), so an eviction after a re-attachment loses nothing.
    fn refresh(&mut self, history: &History, last_seen_slot: u64) {
        if history.n_total >= self.sums.n_total {
            self.sums = history.sums();
            self.last_seen_slot = self.last_seen_slot.max(last_seen_slot);
        }
    }
}

/// What a line of the archive is read for: the fields of the index record (every other
/// field of the entry is skipped; of `history` only the sums are read, the ring `d` is
/// counted for the `days_active_total` floor).
#[derive(Deserialize)]
struct ArchiveLineIn {
    address: Pubkey,
    role: Role,
    #[serde(default)]
    first_registered_utc: String,
    #[serde(default)]
    first_registered_slot: u64,
    #[serde(default)]
    last_seen_slot: u64,
    #[serde(default)]
    best_class: String,
    #[serde(default)]
    best_class_utc: String,
    #[serde(default)]
    best_class_slot: u64,
    #[serde(default)]
    reactivations: u32,
    #[serde(default)]
    history: HistorySumsIn,
    archived_slot: u64,
}

/// `history` of an archive line: the sums, plus the ring's length.
#[derive(Default, Deserialize)]
struct HistorySumsIn {
    #[serde(flatten)]
    sums: HistorySums,
    #[serde(default)]
    d: Vec<serde::de::IgnoredAny>,
}

impl ArchiveLineIn {
    fn into_record(self) -> ((Pubkey, Role), IndexRecord) {
        let ring_len = u32::try_from(self.history.d.len()).unwrap_or(u32::MAX);
        let record = IndexRecord {
            first_registered_ts: ts_of(&self.first_registered_utc),
            best_class_ts: ts_of(&self.best_class_utc),
            first_registered_slot: self.first_registered_slot,
            last_seen_slot: self.last_seen_slot,
            best_class_slot: self.best_class_slot,
            archived_slot: self.archived_slot,
            reactivations: self.reactivations,
            best_class_rank: score::class_rank(&self.best_class),
            sums: self.history.sums.floored(ring_len),
        };
        ((self.address, self.role), record)
    }
}

/// What a startup read of the archive found.
#[derive(Default)]
pub struct ArchiveLoad {
    /// The last record of every key (by `archived_slot`, then file order).
    pub index: HashMap<(Pubkey, Role), IndexRecord>,
    /// Lines that parsed, and lines that did not (skipped, never fatal).
    pub read: u64,
    pub corrupt: u64,
}

/// What the startup merge did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merge {
    /// Accumulators created from active or idle registry entries that had none.
    pub seeded: usize,
    /// Accumulators whose history the registry replaced (the checkpoint was older).
    pub refreshed: usize,
    /// Accumulators left as they were (the checkpoint was at least as new).
    pub kept: usize,
    /// Dormant entries without an accumulator, left for the lazy re-attachment.
    pub skipped_dormant: usize,
    /// Accumulators whose history an archive index record replaced (the checkpoint was
    /// older than the archive).
    pub refreshed_from_archive: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RegistryCounts {
    pub wallets: usize,
    pub creators: usize,
    pub stable: usize,
    pub active: usize,
    pub idle: usize,
    pub dormant: usize,
    pub follow_list: usize,
    /// Archive index records in memory, entries appended to the archive this run, and
    /// entries that came back from the archive this run.
    pub archive_index: usize,
    pub archived: u64,
    pub reactivated: u64,
}

#[derive(Clone, Debug)]
pub struct Registry {
    entries: HashMap<(Pubkey, Role), RegistryEntry>,
    /// Compact records of the archived entries (see [`IndexRecord`]).
    archive: HashMap<(Pubkey, Role), IndexRecord>,
    /// The registration bar and the dormant bound in hours (`--registry-bar`,
    /// `--registry-dormant-hours`).
    bar: RegistryBar,
    dormant_hours: f64,
    /// Slot and time recorded in the file this registry was loaded from.
    pub loaded_slot: u64,
    pub loaded_at: String,
    /// Observations whose all-time record was shorter than the entry's and was refused
    /// (should stay 0: the re-attachment keeps histories whole; logged once).
    pub shrink_refused: u64,
    /// Archive lines read and skipped at start, entries archived and reactivated this run.
    pub archive_read: u64,
    pub archive_corrupt: u64,
    pub archived: u64,
    pub reactivated: u64,
    /// Changes that make the follow list stale (adds, record updates, status transitions,
    /// archives), and the change the last follow-list write covered.
    change_seq: u64,
    follow_written_seq: u64,
    /// Size of the follow list at the last report round (for the registry file's counts).
    last_follow_total: usize,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            archive: HashMap::new(),
            bar: RegistryBar::Confirmed,
            dormant_hours: DEFAULT_DORMANT_HOURS,
            loaded_slot: 0,
            loaded_at: String::new(),
            shrink_refused: 0,
            archive_read: 0,
            archive_corrupt: 0,
            archived: 0,
            reactivated: 0,
            change_seq: 0,
            follow_written_seq: 0,
            last_follow_total: 0,
        }
    }

    /// Sets the registration bar and the dormant bound (from the flags, after the load).
    pub fn configure(&mut self, bar: RegistryBar, dormant_hours: f64) {
        self.bar = bar;
        self.dormant_hours = dormant_hours.max(f64::MIN_POSITIVE);
    }

    pub fn bar(&self) -> RegistryBar {
        self.bar
    }

    pub fn dormant_hours(&self) -> f64 {
        self.dormant_hours
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn count(&self, role: Role) -> usize {
        self.entries.keys().filter(|(_, r)| *r == role).count()
    }

    pub fn contains(&self, address: &Pubkey, role: Role) -> bool {
        self.entries.contains_key(&(*address, role))
    }

    /// Whether the key is in the map or in the archive index (either wants this round's
    /// observation).
    pub fn tracks(&self, address: &Pubkey, role: Role) -> bool {
        self.contains(address, role) || self.archive.contains_key(&(*address, role))
    }

    pub fn get(&self, address: &Pubkey, role: Role) -> Option<&RegistryEntry> {
        self.entries.get(&(*address, role))
    }

    /// The archive index record of a key, if the key is archived.
    pub fn archived(&self, address: &Pubkey, role: Role) -> Option<&IndexRecord> {
        self.archive.get(&(*address, role))
    }

    pub fn archive_len(&self) -> usize {
        self.archive.len()
    }

    /// Every entry, in map order.
    pub fn iter(&self) -> impl Iterator<Item = &RegistryEntry> {
        self.entries.values()
    }

    /// The registration bar applied to a wallet score.
    pub fn wallet_qualifies(&self, s: &WalletScore) -> bool {
        wallet_qualifies(self.bar, s)
    }

    pub fn creator_qualifies(&self, s: &CreatorScore) -> bool {
        creator_qualifies(self.bar, s)
    }

    /// Adds the wallet when it qualifies, updates it when it is registered (or refreshes
    /// its archive record when it is archived); `true` when the entry was added.
    pub fn observe_wallet(&mut self, s: &WalletScore, now: &Now) -> bool {
        let qualifies = self.wallet_qualifies(s);
        self.observe(s.wallet, Role::Wallet, qualifies, Observed::wallet(s), now)
    }

    pub fn observe_creator(&mut self, s: &CreatorScore, now: &Now) -> bool {
        let qualifies = self.creator_qualifies(s);
        self.observe(s.creator, Role::Creator, qualifies, Observed::creator(s), now)
    }

    fn observe(&mut self, address: Pubkey, role: Role, qualifies: bool, o: Observed<'_>, now: &Now) -> bool {
        let key = (address, role);
        if let Some(e) = self.entries.get_mut(&key) {
            let observed_n = o.history.n_total;
            let before = e.fingerprint();
            if e.apply(o, now, self.dormant_hours) {
                if self.shrink_refused == 0 {
                    warn!(
                        address = %address,
                        role = role.name(),
                        entry_n_total = e.history.n_total,
                        observed_n_total = observed_n,
                        "an accumulator offered a shorter all-time record than the registry holds; the registry's record is kept"
                    );
                }
                self.shrink_refused += 1;
            }
            if e.fingerprint() != before {
                self.change_seq += 1;
            }
            false
        } else if qualifies {
            let prior = self.archive.remove(&key);
            if prior.is_some() {
                self.reactivated += 1;
            }
            self.entries.insert(key, RegistryEntry::new(address, role, o, now, prior, self.dormant_hours));
            self.change_seq += 1;
            true
        } else {
            if let Some(r) = self.archive.get_mut(&key) {
                r.refresh(o.history, o.last_seen_slot);
            }
            false
        }
    }

    /// Opens a report round: no entry is backed by a live accumulator until this round's
    /// observation says so.
    pub fn start_round(&mut self) {
        for e in self.entries.values_mut() {
            e.live = false;
        }
    }

    /// Ages every entry to `now` (see [`RegistryEntry::refresh`]); a status transition
    /// makes the follow list stale.
    pub fn refresh(&mut self, now: &Now) {
        let dormant_hours = self.dormant_hours;
        let mut transitions = 0u64;
        for e in self.entries.values_mut() {
            if e.refresh(now, dormant_hours) {
                transitions += 1;
            }
        }
        if transitions > 0 {
            self.change_seq += 1;
        }
    }

    /// The change counter: the follow list is stale while it differs from the value the
    /// last follow-list write covered.
    pub fn change_seq(&self) -> u64 {
        self.change_seq
    }

    pub fn follow_dirty(&self) -> bool {
        self.change_seq != self.follow_written_seq
    }

    /// Records that a follow list built at change `seq` was written; a change after the
    /// snapshot keeps the list dirty.
    pub fn follow_written(&mut self, seq: u64) {
        self.follow_written_seq = seq;
    }

    /// Remembers the size of the follow list of the last report round.
    pub fn set_last_follow_total(&mut self, n: usize) {
        self.last_follow_total = n;
    }

    pub fn last_follow_total(&self) -> usize {
        self.last_follow_total
    }

    /// Keys of the dormant entries (map order): what the next archive round moves out.
    pub fn dormant_keys(&self) -> Vec<(Pubkey, Role)> {
        self.entries
            .iter()
            .filter(|(_, e)| e.status == Status::Dormant)
            .map(|(k, _)| *k)
            .collect()
    }

    /// Appends the archive line of a dormant entry to `buf` (the full entry plus
    /// `archived_utc` and `archived_slot`, one line); `false` when the key is gone or no
    /// longer dormant.
    pub fn write_archive_line(&self, key: &(Pubkey, Role), now: &Now, buf: &mut Vec<u8>) -> Result<bool> {
        let Some(e) = self.entries.get(key) else {
            return Ok(false);
        };
        if e.status != Status::Dormant {
            return Ok(false);
        }
        serde_json::to_writer(&mut *buf, e).context("serialising an archive line")?;
        // The entry is a JSON object: reopen it for the two extra fields.
        buf.pop();
        writeln!(buf, ",\"archived_utc\":\"{}\",\"archived_slot\":{}}}", now.stamp(), now.slot)?;
        Ok(true)
    }

    /// Once their lines are on disk: moves the (still dormant) entries out of the map and
    /// into the archive index as records archived at `slot`. Returns how many moved.
    pub fn finish_archive(&mut self, keys: &[(Pubkey, Role)], slot: u64) -> usize {
        let mut moved = 0;
        for key in keys {
            if self.entries.get(key).is_some_and(|e| e.status == Status::Dormant)
                && let Some(e) = self.entries.remove(key)
            {
                self.archive.insert(*key, IndexRecord::from_entry(&e, slot));
                moved += 1;
            }
        }
        if moved > 0 {
            self.archived += moved as u64;
            self.change_seq += 1;
        }
        moved
    }

    /// Installs the archive index read at start, applying the precedence rule against the
    /// loaded entries: an index record newer than the entry (`archived_slot` above
    /// `updated_slot`) replaces it, an older one is dropped.
    fn install_archive(&mut self, load: ArchiveLoad) {
        self.archive_read = load.read;
        self.archive_corrupt = load.corrupt;
        self.archive = load.index;
        for (key, record) in &self.archive {
            if let Some(e) = self.entries.get(key)
                && record.archived_slot <= e.updated_slot
            {
                continue;
            }
            self.entries.remove(key);
        }
        let entries = &self.entries;
        self.archive.retain(|key, _| !entries.contains_key(key));
    }

    /// Addresses of this role seen within the dormant bound (shielded from eviction).
    pub fn protected(&self, role: Role) -> HashSet<Pubkey> {
        self.entries
            .iter()
            .filter(|((_, r), e)| *r == role && e.status.is_protected())
            .map(|((k, _), _)| *k)
            .collect()
    }

    /// The keys of every entry, best follow score first (ties by address): the order of
    /// the registry files. A small vector, so a round never clones the entries.
    pub fn order(&self) -> Vec<(Pubkey, Role)> {
        let mut v: Vec<(f64, Pubkey, Role)> = self.entries.values().map(|e| (e.follow_score, e.address, e.role)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
        v.into_iter().map(|(_, k, r)| (k, r)).collect()
    }

    /// Every entry cloned in file order (tests and small registries).
    #[cfg(test)]
    pub fn sorted(&self) -> Vec<RegistryEntry> {
        self.order()
            .into_iter()
            .filter_map(|(k, r)| self.entries.get(&(k, r)).cloned())
            .collect()
    }

    pub fn counts(&self, follow_list: usize) -> RegistryCounts {
        let mut c = RegistryCounts {
            follow_list,
            archive_index: self.archive.len(),
            archived: self.archived,
            reactivated: self.reactivated,
            ..RegistryCounts::default()
        };
        for e in self.entries.values() {
            match e.role {
                Role::Wallet => c.wallets += 1,
                Role::Creator => c.creators += 1,
            }
            if e.stable {
                c.stable += 1;
            }
            match e.status {
                Status::Active => c.active += 1,
                Status::Idle => c.idle += 1,
                Status::Dormant => c.dormant += 1,
            }
        }
        c
    }

    /// The startup merge (see the module comment). The registry wins for the all-time
    /// aggregates wherever it holds more outcomes than the accumulator; only active and
    /// idle entries seed a missing accumulator, and seeding never evicts (the caller has
    /// the protected sets in place, [`Book::merge`] skips the cap check).
    pub fn merge_into(&self, wallets: &mut Book<WalletAcc>, creators: &mut Book<CreatorAcc>) -> Merge {
        let mut m = Merge::default();
        for ((key, role), e) in &self.entries {
            match role {
                Role::Wallet => merge_entry(wallets, *key, e, &mut m, |a| (&mut a.history, &mut a.last_seen)),
                Role::Creator => merge_entry(creators, *key, e, &mut m, |a| (&mut a.history, &mut a.last_launch)),
            }
        }
        // An archived key whose accumulator survived in an older checkpoint: the index
        // holds the longer record (the ring stays the checkpoint's).
        for ((key, role), r) in &self.archive {
            let refreshed = match role {
                Role::Wallet => refresh_from_index(wallets.map.get_mut(key), r, |a| (&mut a.history, &mut a.last_seen)),
                Role::Creator => refresh_from_index(creators.map.get_mut(key), r, |a| (&mut a.history, &mut a.last_launch)),
            };
            if refreshed {
                m.refreshed_from_archive += 1;
            }
        }
        m
    }
}

/// Replaces the accumulator's history by the index record's when that holds more
/// outcomes; `false` when there is no accumulator or nothing to take.
fn refresh_from_index<T>(acc: Option<&mut T>, r: &IndexRecord, parts: impl FnOnce(&mut T) -> (&mut History, &mut u64)) -> bool {
    let Some(acc) = acc else {
        return false;
    };
    let (history, last_seen) = parts(acc);
    if r.sums.n_total <= history.n_total {
        return false;
    }
    let days = std::mem::take(&mut history.days);
    *history = r.history();
    history.days = days;
    *last_seen = (*last_seen).max(r.last_seen_slot);
    true
}

/// Seeds (active or idle entries only) or refreshes one accumulator from its registry entry.
fn merge_entry<T: score::Recent + Default>(
    book: &mut Book<T>,
    key: Pubkey,
    e: &RegistryEntry,
    m: &mut Merge,
    parts: impl FnOnce(&mut T) -> (&mut History, &mut u64),
) {
    let existed = book.map.contains_key(&key);
    if !existed && !e.status.is_protected() {
        m.skipped_dormant += 1;
        return;
    }
    let mut refreshed = false;
    book.merge(key, |acc| {
        let (history, last_seen) = parts(acc);
        if e.history.n_total > history.n_total {
            *history = e.history.clone();
            refreshed = true;
        }
        *last_seen = (*last_seen).max(e.last_seen_slot);
    });
    if !existed {
        m.seeded += 1;
    } else if refreshed {
        m.refreshed += 1;
    } else {
        m.kept += 1;
    }
}

/// What a new accumulator inherits from the registry.
#[derive(Clone, Debug, PartialEq)]
pub struct Inherited {
    pub history: History,
    pub last_seen: u64,
    /// From the archive index (ring empty) rather than from an in-memory entry.
    pub from_archive: bool,
}

/// The history and last-seen slot a new accumulator inherits from its registry entry (a
/// wallet evicted at runtime, or a dormant entry the startup merge left alone) or from
/// its archive index record: the all-time record continues where it stopped instead of
/// restarting from one outcome.
pub fn inherit(reg: &Registry, address: &Pubkey, role: Role) -> Option<Inherited> {
    if let Some(e) = reg.get(address, role) {
        return Some(Inherited {
            history: e.history.clone(),
            last_seen: e.last_seen_slot,
            from_archive: false,
        });
    }
    reg.archived(address, role).map(|r| Inherited {
        history: r.history(),
        last_seen: r.last_seen_slot,
        from_archive: true,
    })
}

// ---------------------------------------------------------------------------------------
// the follow list
// ---------------------------------------------------------------------------------------

/// Listing groups of the follow list, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Stable,
    Confirmed,
    Provisional,
}

impl Group {
    pub fn of(e: &RegistryEntry) -> Group {
        if e.stable {
            Group::Stable
        } else if e.conf.is_confirmed() {
            Group::Confirmed
        } else {
            Group::Provisional
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Group::Stable => "stable",
            Group::Confirmed => "confirmed",
            Group::Provisional => "provisional",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BotHints {
    pub trigger: String,
    pub guard: String,
    pub land_at_position: usize,
    pub expected_g_sol_p50: f64,
    pub deadline_slots: u64,
    pub size_hint_sol: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rug_rate: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FollowEntry {
    pub rank: usize,
    pub address: Pubkey,
    pub role: Role,
    pub group: Group,
    pub class: String,
    pub conf: Confidence,
    pub stable: bool,
    pub motion: bool,
    pub follow_score: f64,
    /// Edge at `bot_hints.land_at_position` (position 1 for wallets), SOL per 1 SOL.
    pub edge: f64,
    pub edge_pos1: f64,
    pub sharpe_all: f64,
    pub t_all: f64,
    pub n_total: u32,
    pub days_active: u32,
    pub days_positive: u32,
    pub triggers_per_active_day: f64,
    pub hours_since_seen: f64,
    pub status: Status,
    pub last_seen_utc: Option<String>,
    pub bot_hints: BotHints,
}

/// How many entries each filter left out, and what the file holds.
#[derive(Clone, Debug, Default, Serialize)]
pub struct FollowCounts {
    /// Entries that passed the filters (the group counts add up to it), before the cap.
    pub total: usize,
    pub stable: usize,
    pub confirmed: usize,
    pub provisional: usize,
    pub excluded_dormant: usize,
    pub excluded_negative_class: usize,
    pub excluded_by_flags: usize,
    /// Entries in the file, and entries ranked below `--follow-top` and left out of it.
    pub written: usize,
    pub cut_by_top: usize,
}

/// The follow list of `entries` (any order), ranked and filtered as documented and cut to
/// the first `p.follow_top` entries (0 = all; the counts stay complete). Built by
/// reference: the round never clones the registry.
pub fn follow_list<'a>(entries: impl Iterator<Item = &'a RegistryEntry>, p: ScoreParams) -> (Vec<FollowEntry>, FollowCounts) {
    let mut counts = FollowCounts::default();
    let mut kept: Vec<&RegistryEntry> = Vec::new();
    for e in entries {
        if e.status == Status::Dormant {
            counts.excluded_dormant += 1;
        } else if score::class_is_negative(&e.class) {
            counts.excluded_negative_class += 1;
        } else if (p.confirmed_only && !e.conf.is_confirmed()) || e.current.followers_5_median < f64::from(p.min_followers) {
            counts.excluded_by_flags += 1;
        } else {
            kept.push(e);
        }
    }
    kept.sort_by(|a, b| {
        Group::of(a)
            .cmp(&Group::of(b))
            .then_with(|| b.follow_score.total_cmp(&a.follow_score))
            .then_with(|| a.address.cmp(&b.address))
    });
    for e in &kept {
        match Group::of(e) {
            Group::Stable => counts.stable += 1,
            Group::Confirmed => counts.confirmed += 1,
            Group::Provisional => counts.provisional += 1,
        }
    }
    counts.total = kept.len();
    counts.written = if p.follow_top == 0 { kept.len() } else { kept.len().min(p.follow_top) };
    counts.cut_by_top = kept.len() - counts.written;
    let list: Vec<FollowEntry> = kept
        .into_iter()
        .take(counts.written)
        .enumerate()
        .map(|(i, e)| {
            let group = Group::of(e);
            FollowEntry {
                rank: i + 1,
                address: e.address,
                role: e.role,
                group,
                class: e.class.clone(),
                conf: e.conf,
                stable: e.stable,
                motion: e.motion,
                follow_score: e.follow_score,
                edge: e.edge_at_landing(),
                edge_pos1: e.current.edge_pos1,
                sharpe_all: e.all_time.sharpe_all,
                t_all: e.all_time.t_all,
                n_total: e.all_time.n_total,
                days_active: e.all_time.days_active,
                days_positive: e.all_time.days_positive,
                triggers_per_active_day: e.all_time.triggers_per_active_day,
                hours_since_seen: e.hours_since_seen,
                status: e.status,
                last_seen_utc: e.last_seen_utc.clone(),
                bot_hints: e.bot_hints(),
            }
        })
        .collect();
    (list, counts)
}

// ---------------------------------------------------------------------------------------
// files
// ---------------------------------------------------------------------------------------

pub fn registry_path(out_dir: &Path) -> PathBuf {
    out_dir.join("registry.json")
}

/// The append-only archive of dormant entries.
pub fn archive_path(out_dir: &Path) -> PathBuf {
    out_dir.join("registry_archive.jsonl")
}

/// The registry file header (everything but the entries), written first; the entries are
/// streamed into the open object after it.
#[derive(Serialize)]
struct RegistryHead<'a> {
    version: u32,
    generated_at: &'a str,
    slot: u64,
    ranking: &'static str,
    registry_bar: &'static str,
    dormant_hours: f64,
    registry_rule: &'static str,
    stable_definition: &'static str,
    motion_definition: &'static str,
    follow_score_definition: &'static str,
    status_definition: &'static str,
    history_definition: &'static str,
    archive_definition: &'static str,
    counts: &'a RegistryCounts,
}

/// What the header of a registry file needs from the registry.
#[derive(Clone, Copy, Debug)]
pub struct HeadParams {
    pub bar: RegistryBar,
    pub dormant_hours: f64,
}

impl HeadParams {
    pub fn of(reg: &Registry) -> Self {
        Self {
            bar: reg.bar(),
            dormant_hours: reg.dormant_hours(),
        }
    }
}

/// The parts of the file a load needs (definition strings are ignored).
#[derive(Deserialize)]
struct RegistryFileIn {
    version: u32,
    #[serde(default)]
    generated_at: String,
    #[serde(default)]
    slot: u64,
    entries: Vec<RegistryEntry>,
}

/// Takes one entry of a registry file at a time (a writer's serialiser).
pub type EntrySink<'a> = dyn FnMut(&RegistryEntry) -> Result<()> + 'a;

/// Feeds the entries in file order to a sink, one at a time. The reporter's source looks
/// them up under short engine locks in the order the round fixed; a test's source walks a
/// slice. A writer calls it once per file.
pub type EntrySource<'a> = dyn FnMut(&mut EntrySink<'_>) -> Result<()> + 'a;

/// `registry.json`, written atomically and streamed: the header, then every entry the
/// source yields, compact, never as one in-memory buffer.
pub fn write_registry(path: &Path, head: HeadParams, counts: &RegistryCounts, now: &Now, source: &mut EntrySource<'_>) -> Result<()> {
    let stamp = now.stamp();
    let head = RegistryHead {
        version: REGISTRY_VERSION,
        generated_at: &stamp,
        slot: now.slot,
        ranking: "follow_score descending",
        registry_bar: head.bar.name(),
        dormant_hours: head.dormant_hours,
        registry_rule: registry_rule(head.bar),
        stable_definition: score::STABLE_DEF,
        motion_definition: score::MOTION_DEF,
        follow_score_definition: score::FOLLOW_SCORE_DEF,
        status_definition: STATUS_DEF,
        history_definition: HISTORY_DEF,
        archive_definition: ARCHIVE_DEF,
        counts,
    };
    let mut head = serde_json::to_vec(&head).context("serialising the registry header")?;
    // Leave the header object open: the entries are streamed into it.
    head.pop();
    write_atomic_with(path, |w| {
        w.write_all(&head)?;
        w.write_all(b",\"entries\":[")?;
        let mut first = true;
        source(&mut |e| {
            if !first {
                w.write_all(b",")?;
            }
            first = false;
            serde_json::to_writer(&mut *w, e).context("serialising a registry entry")
        })?;
        w.write_all(b"]}")?;
        Ok(())
    })
}

/// `registry.csv`, written atomically and streamed one line per entry.
pub fn write_registry_csv(path: &Path, source: &mut EntrySource<'_>) -> Result<()> {
    write_atomic_with(path, |w| {
        w.write_all(registry_csv_header().as_bytes())?;
        let mut rank = 0usize;
        source(&mut |e| {
            rank += 1;
            w.write_all(registry_csv_row(rank, e).as_bytes()).map_err(Into::into)
        })
    })
}

/// A source over a slice (tests).
#[cfg(test)]
pub fn slice_source(entries: &[RegistryEntry]) -> impl FnMut(&mut EntrySink<'_>) -> Result<()> {
    move |sink| entries.iter().try_for_each(sink)
}

#[derive(Serialize)]
struct FollowFile<'a> {
    generated_at: &'a str,
    slot: u64,
    ranking: &'static str,
    filters: &'static str,
    bot_hints_definition: &'static str,
    follow_score_definition: &'static str,
    units: &'static str,
    counts: &'a FollowCounts,
    entries: &'a [FollowEntry],
}

/// `follow_list.json`, written atomically.
pub fn write_follow_list(path: &Path, list: &[FollowEntry], counts: &FollowCounts, now: &Now) -> Result<()> {
    let stamp = now.stamp();
    let file = FollowFile {
        generated_at: &stamp,
        slot: now.slot,
        ranking: FOLLOW_RANKING,
        filters: FOLLOW_FILTERS,
        bot_hints_definition: BOT_HINTS_DEF,
        follow_score_definition: score::FOLLOW_SCORE_DEF,
        units: "edge: SOL of profit per 1 SOL of position for the one-slot flip; expected_g_sol_p50, size_hint_sol: SOL; hours_since_seen: hours",
        counts,
        entries: list,
    };
    write_atomic(path, &serde_json::to_vec_pretty(&file).context("serialising the follow list")?)
}

/// Loads `registry.json`; a missing file is an empty registry.
pub fn load_registry(path: &Path) -> Result<Registry> {
    if !path.exists() {
        return Ok(Registry::new());
    }
    let file = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let reader = BufReader::with_capacity(1 << 16, file);
    let parsed: RegistryFileIn = serde_json::from_reader(reader).with_context(|| format!("parsing {}", path.display()))?;
    if parsed.version != REGISTRY_VERSION {
        bail!(
            "{} is registry version {}; this build reads version {REGISTRY_VERSION}",
            path.display(),
            parsed.version
        );
    }
    let mut reg = Registry {
        entries: HashMap::with_capacity(parsed.entries.len()),
        loaded_slot: parsed.slot,
        loaded_at: parsed.generated_at,
        ..Registry::new()
    };
    for mut e in parsed.entries {
        // The file carries the ring once, in `history`; the derived block is rebuilt.
        e.all_time = e.history.all_time();
        reg.entries.insert((e.address, e.role), e);
    }
    Ok(reg)
}

/// Streams `registry_archive.jsonl` line by line into an index: the last record of a key
/// by `archived_slot` (file order on ties) wins; a line that does not parse (a partial
/// write, a corrupt line) is counted and skipped, never fatal. A missing file is empty.
pub fn load_archive(path: &Path) -> Result<ArchiveLoad> {
    let mut load = ArchiveLoad::default();
    if !path.exists() {
        return Ok(load);
    }
    let file = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let reader = BufReader::with_capacity(1 << 16, file);
    for (i, line) in reader.split(b'\n').enumerate() {
        let line = line.with_context(|| format!("reading line {} of {}", i + 1, path.display()))?;
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice::<ArchiveLineIn>(&line) {
            Ok(parsed) => {
                load.read += 1;
                let (key, record) = parsed.into_record();
                if load.index.get(&key).is_none_or(|old| record.archived_slot >= old.archived_slot) {
                    load.index.insert(key, record);
                }
            }
            Err(e) => {
                load.corrupt += 1;
                debug!(line = i + 1, error = %e, "archive line skipped");
            }
        }
    }
    Ok(load)
}

/// Loads the registry and its archive at start, or under `--fresh-registry` moves both
/// files aside (to `registry.json.bak` / `registry_archive.jsonl.bak`, never over an
/// earlier backup) and starts empty; returns the files moved. A registry that exists but
/// cannot be read is an error naming the flag: a permanent record is never discarded
/// silently. The archive index is installed with the precedence rule (see
/// [`Registry::install_archive`]).
pub fn startup_registry(out_dir: &Path, fresh_registry: bool) -> Result<(Registry, Vec<PathBuf>)> {
    let path = registry_path(out_dir);
    let archive = archive_path(out_dir);
    if fresh_registry {
        let mut moved = Vec::new();
        for (p, name) in [(&path, "registry.json"), (&archive, "registry_archive.jsonl")] {
            if !p.exists() {
                continue;
            }
            let bak = backup_path(out_dir, name);
            fs::rename(p, &bak).with_context(|| format!("moving {} to {}", p.display(), bak.display()))?;
            moved.push(bak);
        }
        return Ok((Registry::new(), moved));
    }
    let mut reg = load_registry(&path).with_context(|| {
        format!(
            "cannot load {}; start with --fresh-registry to move it (and the archive) aside and begin an empty registry",
            path.display()
        )
    })?;
    let load = load_archive(&archive).with_context(|| {
        format!(
            "cannot read {}; start with --fresh-registry to move it (and the registry) aside and begin an empty registry",
            archive.display()
        )
    })?;
    reg.install_archive(load);
    Ok((reg, Vec::new()))
}

/// Appends archive lines (already serialised, newline-terminated) to the archive file and
/// flushes them; the caller moves the entries out of the map only after this returns.
pub fn append_archive(file: &mut fs::File, lines: &[u8]) -> Result<()> {
    file.write_all(lines).context("appending to the archive")?;
    file.flush().context("flushing the archive")?;
    Ok(())
}

/// Opens the archive for appending (created if missing).
pub fn open_archive(path: &Path) -> Result<fs::File> {
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("opening {} for appending", path.display()))
}

// ---------------------------------------------------------------------------------------
// CSV
// ---------------------------------------------------------------------------------------

/// Quotes a CSV field when it needs it.
fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// `opt` as a fixed-precision number, or empty.
fn opt_num(v: Option<f64>, prec: usize) -> String {
    v.map_or_else(String::new, |x| format!("{x:.prec$}"))
}

/// The ring as `YYYY-MM-DD:n/wins/mean_t1|...`.
fn days_cell(a: &AllTime) -> String {
    a.days
        .iter()
        .map(|d| format!("{}:{}/{}/{:+.4}", d.day, d.n, d.wins, d.mean_t1))
        .collect::<Vec<_>>()
        .join("|")
}

/// The header line of `registry.csv`.
pub fn registry_csv_header() -> String {
    let mut s = String::from(
        "rank,address,role,status,class,best_class,best_class_utc,best_class_slot,demoted,conf,stable,motion,follow_score,first_registered_utc,first_registered_slot,first_seen_slot,last_seen_slot,last_seen_utc,hours_since_seen,live,reactivations,n,mints,n_total,wins_total,win_all,mean_all,std_all,sharpe_all,t_all,p_g_ge1_all,p_f5_others_ge1_all,p_followers_ge2_all,g_others_mean_all,days_active,days_positive,triggers_per_active_day,days_active_total,edge_pos1,std_pos1,sharpe,t_stat,win,p_g_ge1,f5_median,hit,flow,f5_others_median,g_others_median,followers_5_median,p_f5_others_ge1,curve_sol,size_sol,size_median,curve_p90,creator_sold,route,route_share",
    );
    for k in 1..=CREATOR_POSITIONS {
        s.push_str(&format!(",edge_pos{k}"));
    }
    for k in 1..=CREATOR_POSITIONS {
        s.push_str(&format!(",win_pos{k}"));
    }
    s.push_str(",reach_sol,rug_rate,dev_buy_sol,dev_buy_median,launch_route,launch_route_share,land_at_position,days\n");
    s
}

/// The whole CSV of `entries` (tests).
#[cfg(test)]
pub fn registry_csv(entries: &[RegistryEntry]) -> String {
    let mut s = registry_csv_header();
    for (i, e) in entries.iter().enumerate() {
        s.push_str(&registry_csv_row(i + 1, e));
    }
    s
}

/// One CSV line (with its newline) for a registry entry at `rank`, every field included.
pub fn registry_csv_row(rank: usize, e: &RegistryEntry) -> String {
    let a = &e.all_time;
    let c = &e.current;
    let mut s = String::with_capacity(768);
    s.push_str(&format!(
        "{},{},{},{},{},{},{},{},{},{},{},{},{:.4},{},{},{},{},{},{:.2},{},{},{},{},{},{},{:.4},{:.6},{:.6},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{},{},{:.3},{},{:.6},{:.6},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.6},{:.4},{:.4},{:.1},{:.4}",
        rank,
        e.address,
        e.role.name(),
        e.status.name(),
        e.class,
        e.best_class,
        e.best_class_utc,
        e.best_class_slot,
        e.demoted,
        e.conf.name(),
        e.stable,
        e.motion,
        e.follow_score,
        e.first_registered_utc,
        e.first_registered_slot,
        e.first_seen_slot,
        e.last_seen_slot,
        e.last_seen_utc.as_deref().unwrap_or(""),
        e.hours_since_seen,
        e.live,
        e.reactivations,
        e.n,
        e.mints,
        a.n_total,
        a.wins_total,
        a.win_all,
        a.mean_all,
        a.std_all,
        a.sharpe_all,
        a.t_all,
        a.p_g_ge1_all,
        a.p_f5_others_ge1_all,
        a.p_followers_ge2_all,
        a.g_others_mean_all,
        a.days_active,
        a.days_positive,
        a.triggers_per_active_day,
        a.days_active_total,
        c.edge_pos1,
        c.std_pos1,
        c.sharpe,
        c.t_stat,
        c.win,
        c.p_g_ge1,
        c.f5_median,
        c.hit,
        c.flow,
        c.f5_others_median,
        c.g_others_median,
        c.followers_5_median,
        c.p_f5_others_ge1,
    ));
    let w = e.wallet.as_ref();
    s.push_str(&format!(
        ",{},{},{},{},{},{},{}",
        opt_num(w.map(|w| w.curve_sol), 4),
        opt_num(w.map(|w| w.size_sol), 4),
        opt_num(w.map(|w| w.size_median), 4),
        opt_num(w.map(|w| w.curve_p90), 4),
        opt_num(w.map(|w| w.creator_sold), 4),
        w.map_or("", |w| w.route.as_str()),
        opt_num(w.map(|w| w.route_share), 4),
    ));
    let cr = e.creator.as_ref();
    for k in 0..CREATOR_POSITIONS {
        s.push_str(&format!(",{}", opt_num(cr.map(|c| c.edge_by_position[k]), 6)));
    }
    for k in 0..CREATOR_POSITIONS {
        s.push_str(&format!(",{}", opt_num(cr.map(|c| c.win_by_position[k]), 4)));
    }
    s.push_str(&format!(
        ",{},{},{},{},{},{},{},{}\n",
        opt_num(cr.map(|c| c.reach_sol), 4),
        opt_num(cr.map(|c| c.rug_rate), 4),
        opt_num(cr.map(|c| c.dev_buy_sol), 4),
        opt_num(cr.map(|c| c.dev_buy_median), 4),
        cr.map_or("", |c| c.launch_route.as_str()),
        opt_num(cr.map(|c| c.launch_route_share), 4),
        e.bot_hints().land_at_position,
        csv_field(&days_cell(a)),
    ));
    s
}

/// One line per follow-list entry, the bot hints included.
pub fn follow_csv(list: &[FollowEntry]) -> String {
    let mut s = String::from(
        "rank,address,role,group,class,conf,stable,motion,follow_score,edge,edge_pos1,land_at_position,expected_g_sol_p50,size_hint_sol,rug_rate,deadline_slots,hours_since_seen,status,last_seen_utc,sharpe_all,t_all,n_total,days_active,days_positive,triggers_per_active_day,trigger,guard\n",
    );
    for e in list {
        let h = &e.bot_hints;
        s.push_str(&format!(
            "{},{},{},{},{},{},{},{},{:.4},{:+.4},{:+.4},{},{:.4},{:.4},{},{},{:.2},{},{},{:.4},{:.4},{},{},{},{:.3},{},{}\n",
            e.rank,
            e.address,
            e.role.name(),
            e.group.name(),
            e.class,
            e.conf.name(),
            e.stable,
            e.motion,
            e.follow_score,
            e.edge,
            e.edge_pos1,
            h.land_at_position,
            h.expected_g_sol_p50,
            h.size_hint_sol,
            opt_num(h.rug_rate, 4),
            h.deadline_slots,
            e.hours_since_seen,
            e.status.name(),
            e.last_seen_utc.as_deref().unwrap_or(""),
            e.sharpe_all,
            e.t_all,
            e.n_total,
            e.days_active,
            e.days_positive,
            e.triggers_per_active_day,
            csv_field(&h.trigger),
            csv_field(&h.guard),
        ));
    }
    s
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use super::*;
    use crate::route::Route;
    use crate::score::{CreatorOutcome, WalletOutcome, score_creator, score_wallet};

    /// 2026-09-08T00:00:00Z.
    const DAY_TS: i64 = 1_788_825_600;

    fn wo(slot: u64, mint: u64, t1: f32) -> WalletOutcome {
        WalletOutcome {
            slot,
            mint,
            f5: 2.0,
            g: 1.5,
            px5: 1.2,
            t1,
            flow: t1,
            curve_sol: 5.0 + mint as f32,
            size_sol: 1.0 + 0.1 * mint as f32,
            creator_sold: false,
            dead: false,
            g_others: 1.2,
            f5_others: 1.8,
            followers_g: 1,
            followers_5: 3,
            uniq_before: 1,
        }
    }

    fn co(slot: u64, mint: u64, t1: [f32; CREATOR_POSITIONS]) -> CreatorOutcome {
        CreatorOutcome {
            slot,
            mint,
            dev_buy_sol: 2.0 + 0.5 * mint as f32,
            f5: 3.0,
            g: 2.5,
            px5: 1.2,
            reach_sol: 6.0,
            rugged: mint.is_multiple_of(3),
            creator_sold_sol: 1.0,
            t1,
            flow: t1[0],
            f5_others: 2.5,
            followers_g: 2,
            followers_5: 4,
            g_others: 2.0,
        }
    }

    /// A wallet with `n` consistent outcomes at slots `base + 10 i`, spread over `days` days.
    pub(crate) fn wallet_acc_at(base: u64, n: u64, days: i64) -> WalletAcc {
        let mut acc = WalletAcc::default();
        for i in 0..n {
            let day = (i as i64) % days;
            acc.record(wo(base + 10 * i, i, 0.10 + 0.001 * i as f32), Route::UNKNOWN, DAY_TS + day * 86_400 + i as i64);
        }
        acc
    }

    pub(crate) fn wallet_acc(n: u64, days: i64) -> WalletAcc {
        wallet_acc_at(1000, n, days)
    }

    /// A creator with `n` launches at slots `base + 100 i`, all paying at positions 1 and 2.
    pub(crate) fn creator_acc_at(base: u64, n: u64) -> CreatorAcc {
        let mut acc = CreatorAcc::default();
        for i in 0..n {
            acc.record(co(base + 100 * i, i, [0.30, 0.10, 0.01, 0.0, -0.01, -0.02]), Route::UNKNOWN, DAY_TS + (i as i64 % 2) * 86_400);
        }
        acc
    }

    /// A live-stream instant at `slot`, on 2026-09-08T00:00:00Z.
    fn now(slot: u64) -> Now {
        Now {
            slot,
            utc: DateTime::from_timestamp(DAY_TS, 0).unwrap(),
            streaming: true,
        }
    }

    /// The same instant `hours` later, before any notification arrived (a start).
    fn start(slot: u64, hours: i64) -> Now {
        Now {
            slot,
            utc: DateTime::from_timestamp(DAY_TS + hours * 3600, 0).unwrap(),
            streaming: false,
        }
    }

    #[test]
    fn positions_status_and_qualification() {
        assert_eq!(land_at_position(&[0.30, 0.10, 0.01, 0.0, -0.01, -0.02]), 2, "the edge drops below 0.02 at position 3");
        assert_eq!(land_at_position(&[0.30, 0.10, 0.02, 0.019, 0.0, 0.0]), 3);
        assert_eq!(land_at_position(&[0.01, 0.0, 0.0, 0.0, 0.0, 0.0]), 0, "no position pays");
        assert_eq!(land_at_position(&[0.05; 6]), 6);
        let d = DEFAULT_DORMANT_HOURS;
        assert_eq!(Status::of(0.0, d), Status::Active);
        assert_eq!(Status::of(24.0, d), Status::Active);
        assert_eq!(Status::of(24.1, d), Status::Idle);
        assert_eq!(Status::of(168.0, d), Status::Idle);
        assert_eq!(Status::of(168.1, d), Status::Dormant);
        assert_eq!(Status::of(30.0, 48.0), Status::Idle, "a shorter dormant bound");
        assert_eq!(Status::of(48.1, 48.0), Status::Dormant);
        assert_eq!(Status::of(0.0005, 0.001), Status::Active, "a bound below 24 h caps the active band too");
        assert_eq!(Status::of(0.002, 0.001), Status::Dormant);
        assert!(Status::Idle.is_protected() && !Status::Dormant.is_protected());
        let p = ScoreParams::new(3);
        let s = score_wallet(Pubkey([1; 32]), &wallet_acc(6, 3), 1060, p);
        assert!(s.listed && s.conf.is_confirmed());
        assert!(wallet_qualifies(RegistryBar::Confirmed, &s) && wallet_qualifies(RegistryBar::Listed, &s));
        let few = score_wallet(Pubkey([1; 32]), &wallet_acc(2, 1), 1020, p);
        assert!(!few.listed && few.class.is_hot(), "hot but not listed: not registered");
        assert!(!wallet_qualifies(RegistryBar::Listed, &few) && !wallet_qualifies(RegistryBar::Confirmed, &few));
        assert_eq!(class_of_rank(Role::Wallet, 3), "strict");
        assert_eq!(class_of_rank(Role::Wallet, 2), "hot");
        assert_eq!(class_of_rank(Role::Wallet, 0), "cold");
        assert_eq!(class_of_rank(Role::Creator, 3), "strong");
        assert_eq!(class_of_rank(Role::Creator, 2), "good");
        assert_eq!(class_of_rank(Role::Creator, 0), "bad");
        assert_eq!(class_of_rank(Role::Creator, 1), "neutral");
        for role in [Role::Wallet, Role::Creator] {
            for name in ["strict", "hot", "neutral", "cold", "strong", "good", "bad"] {
                let rank = score::class_rank(name);
                assert_eq!(score::class_rank(class_of_rank(role, rank)), rank, "{role:?} {name}");
            }
        }
    }

    /// The registration bar: under `confirmed` a listed wallet needs to be confirmed
    /// (whatever its class); under `listed` a listed hot / strict (creator: good / strong)
    /// wallet is enough. An entry already present is kept and updated whatever the bar.
    #[test]
    fn confirmed_bar_versus_listed_bar() {
        const BASE: u64 = 3_000_000;
        let p = ScoreParams::new(3);
        let hot_prov = score_wallet(Pubkey([b'H'; 32]), &wallet_acc_at(BASE, 4, 2), BASE + 40, p);
        assert!(hot_prov.listed && hot_prov.class.is_hot() && !hot_prov.conf.is_confirmed(), "4 outcomes: hot, listed, provisional");
        let confirmed = score_wallet(Pubkey([b'C'; 32]), &wallet_acc_at(BASE, 6, 3), BASE + 60, p);
        assert!(confirmed.listed && confirmed.conf.is_confirmed());
        assert!(!wallet_qualifies(RegistryBar::Confirmed, &hot_prov));
        assert!(wallet_qualifies(RegistryBar::Listed, &hot_prov));
        assert!(wallet_qualifies(RegistryBar::Confirmed, &confirmed) && wallet_qualifies(RegistryBar::Listed, &confirmed));
        let mut acc = CreatorAcc::default();
        for i in 0..3u64 {
            acc.record(co(BASE + 100 * i, i, [0.30, 0.10, 0.01, 0.0, -0.01, -0.02]), Route::UNKNOWN, DAY_TS);
        }
        let good_prov = score_creator(Pubkey([b'G'; 32]), &acc, BASE + 300, p);
        assert!(good_prov.listed && good_prov.class.is_good() && !good_prov.conf.is_confirmed(), "{:?} {:?}", good_prov.class, good_prov.conf);
        assert!(!creator_qualifies(RegistryBar::Confirmed, &good_prov) && creator_qualifies(RegistryBar::Listed, &good_prov));
        // the default bar is confirmed
        let mut reg = Registry::new();
        assert_eq!(reg.bar(), RegistryBar::Confirmed);
        assert_eq!(reg.dormant_hours(), DEFAULT_DORMANT_HOURS);
        assert!(!reg.observe_wallet(&hot_prov, &now(BASE + 40)));
        assert!(!reg.observe_creator(&good_prov, &now(BASE + 300)));
        assert!(reg.is_empty());
        assert!(reg.observe_wallet(&confirmed, &now(BASE + 60)));
        assert_eq!(reg.len(), 1);
        // under listed both register
        let mut reg = Registry::new();
        reg.configure(RegistryBar::Listed, DEFAULT_DORMANT_HOURS);
        assert_eq!(reg.bar(), RegistryBar::Listed);
        assert!(reg.observe_wallet(&hot_prov, &now(BASE + 40)));
        assert!(reg.observe_creator(&good_prov, &now(BASE + 300)));
        assert!(reg.observe_wallet(&confirmed, &now(BASE + 60)));
        assert_eq!(reg.len(), 3);
        // an entry already present is kept and updated when the bar is raised
        reg.configure(RegistryBar::Confirmed, DEFAULT_DORMANT_HOURS);
        assert!(!reg.observe_wallet(&hot_prov, &now(BASE + 41)), "updated, not added");
        assert!(reg.contains(&Pubkey([b'H'; 32]), Role::Wallet));
        assert_eq!(reg.get(&Pubkey([b'H'; 32]), Role::Wallet).unwrap().updated_slot, BASE + 41);
        assert!(registry_rule(RegistryBar::Confirmed).contains("confirmed (any class)"));
        assert!(registry_rule(RegistryBar::Listed).contains("hot or strict"));
    }

    #[test]
    fn registry_adds_updates_ages_and_marks_demotion() {
        let p = ScoreParams::new(3);
        let mut reg = Registry::new();
        let key = Pubkey([7; 32]);
        let acc = wallet_acc(6, 3);
        let s = score_wallet(key, &acc, 1060, p);
        assert!(reg.observe_wallet(&s, &now(1060)), "added on first qualification");
        assert!(!reg.observe_wallet(&s, &now(1061)), "updated, not added again");
        assert_eq!(reg.len(), 1);
        assert!(reg.contains(&key, Role::Wallet) && !reg.contains(&key, Role::Creator));
        let e = reg.get(&key, Role::Wallet).unwrap();
        assert_eq!(e.role, Role::Wallet);
        assert_eq!(e.first_registered_slot, 1060);
        assert_eq!(e.first_registered_utc, "2026-09-08T00:00:00Z");
        assert_eq!(e.first_seen_slot, 1000);
        assert_eq!(e.last_seen_slot, 1050);
        assert_eq!(e.class, s.class.name());
        assert_eq!(e.best_class, e.class);
        assert!(!e.demoted);
        assert_eq!(e.conf, Confidence::Confirmed);
        assert!(e.stable, "3 active days, all positive, t_all high");
        assert!(e.motion);
        assert_eq!(e.all_time.n_total, 6);
        assert_eq!(e.history, acc.history);
        assert_eq!(e.status, Status::Active);
        assert!(e.wallet.is_some() && e.creator.is_none());
        assert!(e.follow_score > 0.9, "{}", e.follow_score);
        assert!(e.live);
        // a cold wallet that qualifies is never added; one already registered turns cold and stays
        let mut cold = WalletAcc::default();
        for i in 0..4u64 {
            let o = WalletOutcome {
                f5: 0.1,
                ..wo(2000 + i, i, -0.02)
            };
            cold.record(o, Route::UNKNOWN, DAY_TS + i as i64);
        }
        let c = score_wallet(Pubkey([8; 32]), &cold, 2010, p);
        assert_eq!(c.class, score::WalletClass::Cold);
        assert!(!reg.observe_wallet(&c, &now(2010)));
        assert_eq!(reg.len(), 1);
        let demoted = score_wallet(key, &cold, 2010, p);
        reg.observe_wallet(&demoted, &now(2010));
        let e = reg.get(&key, Role::Wallet).unwrap();
        assert_eq!(e.class, "cold");
        assert_eq!(e.best_class, s.class.name());
        assert!(e.demoted, "cold after having been hot is kept and marked");
        assert_eq!(e.best_class_slot, 1060, "the best class keeps its date");
        // ageing: the accumulator is gone, the entry stays and its status moves on
        reg.start_round();
        reg.refresh(&now(1060 + 9_000 * 30));
        let e = reg.get(&key, Role::Wallet).unwrap();
        assert!(!e.live, "no accumulator backed it this round");
        assert_eq!(e.last_seen_slot, 2003, "the last cold trigger");
        assert!((e.hours_since_seen - score::hours_since(1060 + 9_000 * 30, 2003)).abs() < 1e-9);
        assert_eq!(e.status, Status::Idle);
        assert!(e.follow_score < 0.9);
        reg.refresh(&now(2010 + 9_000 * 200));
        assert_eq!(reg.get(&key, Role::Wallet).unwrap().status, Status::Dormant);
        assert!(reg.protected(Role::Wallet).is_empty(), "dormant entries are not protected");
        reg.refresh(&now(2010 + 9_000 * 100));
        assert_eq!(reg.protected(Role::Wallet), HashSet::from([key]));
        let counts = reg.counts(0);
        assert_eq!((counts.wallets, counts.creators, counts.idle), (1, 0, 1));
    }

    #[test]
    fn creators_register_with_their_positions() {
        let p = ScoreParams::new(3);
        let mut acc = CreatorAcc::default();
        for i in 0..6u64 {
            acc.record(co(100 * i, i, [0.30, 0.10, 0.01, 0.0, -0.01, -0.02]), Route::UNKNOWN, DAY_TS + (i as i64 % 2) * 86_400);
        }
        let key = Pubkey([9; 32]);
        let s = score_creator(key, &acc, 600, p);
        assert!(creator_qualifies(RegistryBar::Confirmed, &s), "{:?} {:?}", s.class, s.conf);
        let mut reg = Registry::new();
        reg.configure(RegistryBar::Listed, DEFAULT_DORMANT_HOURS);
        assert!(reg.observe_creator(&s, &now(600)));
        let e = reg.get(&key, Role::Creator).unwrap();
        let c = e.creator.as_ref().unwrap();
        assert!((c.edge_by_position[0] - 0.30).abs() < 1e-6);
        assert!((c.dev_buy_median - 3.25).abs() < 1e-6);
        let h = e.bot_hints();
        assert_eq!(h.land_at_position, 2, "the edge drops below 0.02 at position 3");
        assert!((e.edge_at_landing() - 0.10).abs() < 1e-6);
        assert!(h.trigger.starts_with("create_v2 by ") && h.trigger.ends_with("with dev buy about 3.25 SOL"), "{}", h.trigger);
        assert_eq!(h.guard, "clock.slot <= create_slot + 1");
        assert!((h.expected_g_sol_p50 - 2.0).abs() < 1e-6);
        assert_eq!(h.deadline_slots, 1);
        assert_eq!(h.size_hint_sol, IMPACT_CAP_SOL);
        assert!((h.rug_rate.unwrap() - s.rug_rate).abs() < 1e-9);
        // a creator whose curve pays at no position lands at 0
        let mut flat = CreatorAcc::default();
        for i in 0..6u64 {
            flat.record(co(100 * i, i, [0.01, 0.0, 0.0, 0.0, 0.0, 0.0]), Route::UNKNOWN, DAY_TS);
        }
        let f = score_creator(Pubkey([10; 32]), &flat, 600, p);
        assert!(f.class.is_good() && !f.conf.is_confirmed(), "registered by the listed bar only");
        assert!(reg.observe_creator(&f, &now(600)));
        let e = reg.get(&Pubkey([10; 32]), Role::Creator).unwrap();
        assert_eq!(e.bot_hints().land_at_position, 0);
        assert!((e.edge_at_landing() - 0.01).abs() < 1e-6, "position 1 is reported when nothing pays");
    }

    #[test]
    fn follow_list_orders_groups_and_filters() {
        let p = ScoreParams::new(3);
        let mut reg = Registry::new();
        reg.configure(RegistryBar::Listed, DEFAULT_DORMANT_HOURS);
        // A: stable; B: confirmed on one day (not stable); C: provisional (4 outcomes);
        // D: registered then cold; E: stable but last seen 222 hours ago (dormant)
        const BASE: u64 = 2_000_000;
        let a = score_wallet(Pubkey([b'A'; 32]), &wallet_acc_at(BASE, 6, 3), BASE + 60, p);
        let b = score_wallet(Pubkey([b'B'; 32]), &wallet_acc_at(BASE, 6, 1), BASE + 60, p);
        let c = score_wallet(Pubkey([b'C'; 32]), &wallet_acc_at(BASE, 4, 2), BASE + 60, p);
        assert!(a.stable && !b.stable && b.conf.is_confirmed() && !c.conf.is_confirmed());
        assert!(c.class.is_hot() && c.listed, "provisional but hot: registered");
        for s in [&a, &b, &c] {
            assert!(reg.observe_wallet(s, &now(BASE + 60)));
        }
        let d_hot = score_wallet(Pubkey([b'D'; 32]), &wallet_acc_at(BASE, 6, 3), BASE + 60, p);
        reg.observe_wallet(&d_hot, &now(BASE + 60));
        let mut cold = WalletAcc::default();
        for i in 0..4u64 {
            cold.record(WalletOutcome { f5: 0.1, ..wo(BASE + 1000 + i, i, -0.02) }, Route::UNKNOWN, DAY_TS);
        }
        reg.observe_wallet(&score_wallet(Pubkey([b'D'; 32]), &cold, BASE + 1010, p), &now(BASE + 1010));
        let e = score_wallet(Pubkey([b'E'; 32]), &wallet_acc(6, 3), 1060, p);
        reg.observe_wallet(&e, &now(1060));
        reg.refresh(&now(BASE + 1010));
        assert_eq!(reg.len(), 5);
        assert_eq!(reg.get(&Pubkey([b'E'; 32]), Role::Wallet).unwrap().status, Status::Dormant);
        let entries = reg.sorted();
        assert!(entries.windows(2).all(|w| w[0].follow_score >= w[1].follow_score), "registry sorted by follow_score");
        let (list, counts) = follow_list(entries.iter(), p);
        let order: Vec<u8> = list.iter().map(|f| f.address.0[0]).collect();
        assert_eq!(order, [b'A', b'B', b'C'], "stable, then confirmed, then provisional; D cold and E dormant left out");
        assert_eq!(list[0].group, Group::Stable);
        assert_eq!(list[1].group, Group::Confirmed);
        assert_eq!(list[2].group, Group::Provisional);
        assert_eq!(list[0].rank, 1);
        assert_eq!((counts.total, counts.stable, counts.confirmed, counts.provisional), (3, 1, 1, 1));
        assert_eq!((counts.excluded_dormant, counts.excluded_negative_class, counts.excluded_by_flags), (1, 1, 0));
        assert_eq!((counts.written, counts.cut_by_top), (3, 0), "follow_top 0 = all");
        // --follow-top cuts the tail after the ranking; the totals stay complete
        let (top, counts) = follow_list(entries.iter(), ScoreParams { follow_top: 2, ..p });
        assert_eq!(top.iter().map(|f| f.address.0[0]).collect::<Vec<_>>(), [b'A', b'B']);
        assert_eq!((counts.total, counts.stable, counts.confirmed, counts.provisional), (3, 1, 1, 1));
        assert_eq!((counts.written, counts.cut_by_top), (2, 1));
        assert_eq!(top[1].rank, 2);
        let (all, counts) = follow_list(entries.iter(), ScoreParams { follow_top: 50, ..p });
        assert_eq!((all.len(), counts.written, counts.cut_by_top), (3, 3, 0));
        // the wallet hints
        let h = &list[0].bot_hints;
        assert_eq!(h.land_at_position, 1);
        assert!(h.trigger.starts_with("buy >= ") && h.trigger.contains(" SOL by ") && h.trigger.contains(" on a curve with <= "), "{}", h.trigger);
        assert!(h.guard.starts_with("lamports(") && h.guard.contains("0x1c"), "{}", h.guard);
        assert!((h.expected_g_sol_p50 - 1.2).abs() < 1e-6);
        assert_eq!(h.deadline_slots, 1);
        let w = entries.iter().find(|e| e.address == Pubkey([b'A'; 32])).unwrap().wallet.clone().unwrap();
        assert!((h.size_hint_sol - w.size_median.min(IMPACT_CAP_SOL)).abs() < 1e-9);
        assert!(h.size_hint_sol <= IMPACT_CAP_SOL);
        assert!(h.rug_rate.is_none());
        // --confirmed-only drops the provisional entry; --min-followers above the median drops all
        let (only, counts) = follow_list(entries.iter(), ScoreParams { confirmed_only: true, ..p });
        assert_eq!(only.len(), 2);
        assert_eq!(counts.excluded_by_flags, 1);
        let (none, _) = follow_list(entries.iter(), ScoreParams { min_followers: 4, ..p });
        assert!(none.is_empty());
        // CSVs
        let csv = follow_csv(&list);
        assert!(csv.starts_with("rank,address,role,group,"));
        assert_eq!(csv.lines().count(), 4);
        assert!(csv.contains(",stable,") && csv.contains("the target's 0x1c guard"), "{csv}");
        let csv = registry_csv(&entries);
        assert_eq!(csv.lines().count(), 6);
        assert!(csv.contains(",dormant,") && csv.contains(",cold,strict,"), "{csv}");
        assert!(csv.contains("2026-09-08:"), "the ring column");
    }

    #[test]
    fn registry_persists_round_trips_and_merges() {
        let dir = std::env::temp_dir().join(format!("pump-scorer-registry-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = ScoreParams::new(3);
        let mut reg = Registry::new();
        let key = Pubkey([b'A'; 32]);
        let acc = wallet_acc(6, 3);
        reg.observe_wallet(&score_wallet(key, &acc, 1060, p), &now(1060));
        let mut cacc = CreatorAcc::default();
        for i in 0..6u64 {
            cacc.record(co(100 * i, i, [0.30, 0.10, 0.01, 0.0, -0.01, -0.02]), Route::UNKNOWN, DAY_TS);
        }
        reg.observe_creator(&score_creator(Pubkey([b'K'; 32]), &cacc, 600, p), &now(1060));
        reg.refresh(&now(1060));
        let entries = reg.sorted();
        let path = registry_path(&dir);
        write_registry(&path, HeadParams::of(&reg), &reg.counts(2), &now(1060), &mut slice_source(&entries)).unwrap();
        assert!(!fs::read_dir(&dir).unwrap().flatten().any(|e| e.file_name().to_str().unwrap().ends_with(".tmp")));
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains('\n'), "the registry file is compact");
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["version"], REGISTRY_VERSION);
        assert_eq!(v["slot"], 1060);
        assert_eq!(v["entries"].as_array().unwrap().len(), 2);
        assert!(v["follow_score_definition"].as_str().unwrap().contains("0.5 ^"));
        assert_eq!(v["registry_bar"], "confirmed");
        assert_eq!(v["dormant_hours"], DEFAULT_DORMANT_HOURS);
        assert!(v["archive_definition"].as_str().unwrap().contains("registry_archive.jsonl"));
        assert!(v["counts"]["wallets"].is_number(), "the header precedes the entries");
        assert_eq!(v["counts"]["archive_index"], 0);
        let first = &v["entries"][0];
        for field in ["address", "role", "status", "first_registered_utc", "first_seen_slot", "last_seen_slot", "hours_since_seen", "class", "best_class", "conf", "stable", "motion", "follow_score", "reactivations", "all_time", "current", "history"] {
            assert!(!first[field].is_null(), "{field} missing");
        }
        assert!(first["all_time"]["t_all"].is_number() && first["all_time"]["days_active"].is_number());
        assert_eq!(first["all_time"]["days_active_total"], 3);
        assert_eq!(first["all_time"]["days"], "see history.d", "the ring is written once");
        assert!(first["history"]["d"].as_array().is_some_and(|d| !d.is_empty()));
        assert_eq!(first["history"]["da"], 3);
        assert_eq!(first["reactivations"], 0);
        // the same entries as a CSV stream, in the same order
        let csv_path = dir.join("registry.csv");
        write_registry_csv(&csv_path, &mut slice_source(&entries)).unwrap();
        let csv = fs::read_to_string(&csv_path).unwrap();
        assert_eq!(csv, registry_csv(&entries));
        assert_eq!(csv.lines().count(), 3);
        assert!(csv.lines().nth(1).unwrap().starts_with(&format!("1,{}", entries[0].address)), "{csv}");
        // loaded back: same entries, same file slot, all_time rebuilt from the history
        let back = load_registry(&path).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back.loaded_slot, 1060);
        let e = back.get(&key, Role::Wallet).unwrap();
        assert_eq!(e.history, acc.history);
        assert_eq!(e.all_time, acc.history.all_time(), "days and every derived figure are back");
        assert_eq!(e.first_registered_utc, "2026-09-08T00:00:00Z");
        assert!(back.get(&Pubkey([b'K'; 32]), Role::Creator).unwrap().creator.is_some());
        // a version-1 file written before `reactivations` and `history.da` existed loads
        // with the defaults (the counter floored by the ring at read time)
        let older = text.replace("\"reactivations\":0,", "").replace("\"da\":3,", "");
        assert_ne!(older, text);
        fs::write(&path, &older).unwrap();
        let old = load_registry(&path).unwrap();
        let e = old.get(&key, Role::Wallet).unwrap();
        assert_eq!(e.reactivations, 0);
        assert_eq!(e.history.days_active_total, 0);
        assert_eq!(e.all_time.days_active_total, 3, "floored by the ring");
        fs::write(&path, &text).unwrap();
        // merge: (1) the checkpoint is older (fewer outcomes): the registry's history wins
        let mut wallets: Book<WalletAcc> = Book::named("test", 1000, 100_000);
        let mut creators: Book<CreatorAcc> = Book::named("test", 1000, 100_000);
        wallets.update(key, |a| {
            *a = wallet_acc(4, 2);
        });
        let m = back.merge_into(&mut wallets, &mut creators);
        assert_eq!(m, Merge { seeded: 1, refreshed: 1, kept: 0, skipped_dormant: 0, refreshed_from_archive: 0 });
        assert_eq!(wallets.map.get(&key).unwrap().history.n_total, 6);
        assert_eq!(wallets.map.get(&key).unwrap().outcomes.len(), 4, "the ring is the checkpoint's");
        let seeded = creators.map.get(&Pubkey([b'K'; 32])).unwrap();
        assert_eq!(seeded.history.n_total, 6);
        assert!(seeded.outcomes.is_empty() && seeded.launches == 0);
        assert_eq!(seeded.last_launch, 500);
        // (2) the checkpoint is newer (more outcomes): kept
        let mut wallets: Book<WalletAcc> = Book::named("test", 1000, 100_000);
        wallets.update(key, |a| {
            *a = wallet_acc(9, 3);
        });
        let m = back.merge_into(&mut wallets, &mut creators);
        assert_eq!((m.refreshed, m.kept), (0, 2));
        assert_eq!(wallets.map.get(&key).unwrap().history.n_total, 9);
        // --fresh-registry moves the file aside, never over an earlier backup; --fresh
        // (the checkpoint flag) is not this function's business and leaves it alone
        let (fresh, moved) = startup_registry(&dir, true).unwrap();
        assert!(fresh.is_empty());
        assert_eq!(moved, vec![dir.join("registry.json.bak")]);
        assert!(!path.exists());
        let (empty, moved) = startup_registry(&dir, false).unwrap();
        assert!(empty.is_empty() && moved.is_empty());
        fs::write(&path, &text).unwrap();
        let (again, moved) = startup_registry(&dir, true).unwrap();
        assert!(again.is_empty());
        assert_eq!(moved.len(), 1);
        let name = moved[0].file_name().unwrap().to_str().unwrap().to_string();
        assert!(name.starts_with("registry.json.") && name.ends_with(".bak") && name != "registry.json.bak", "{name}");
        assert_eq!(fs::read_to_string(dir.join("registry.json.bak")).unwrap(), text, "the first backup survived");
        // a corrupt or older file is refused with the flag named
        fs::write(&path, b"{\"version\":99,\"entries\":[]}").unwrap();
        let err = format!("{:#}", startup_registry(&dir, false).unwrap_err());
        assert!(err.contains("registry version 99") && err.contains("--fresh-registry"), "{err}");
        fs::write(&path, b"nonsense").unwrap();
        assert!(startup_registry(&dir, false).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Finding: a registered wallet whose accumulator was evicted must not lose its all-time
    /// record when it trades again. The entry refuses a shorter history (belt and braces),
    /// and `inherit` hands a new accumulator the entry's history (the fix proper).
    #[test]
    fn a_shorter_history_never_replaces_the_record_and_new_accumulators_inherit_it() {
        let p = ScoreParams::new(3);
        let mut reg = Registry::new();
        let key = Pubkey([b'R'; 32]);
        let full = wallet_acc(6, 3);
        reg.observe_wallet(&score_wallet(key, &full, 1060, p), &now(1060));
        let before = reg.get(&key, Role::Wallet).unwrap().clone();
        assert_eq!(before.all_time.n_total, 6);
        assert_eq!(before.all_time.days_active, 3);
        // the accumulator was evicted and re-created from one outcome (the bug's path)
        let fresh = wallet_acc_at(5000, 1, 1);
        assert!(!reg.observe_wallet(&score_wallet(key, &fresh, 5010, p), &now(5010)));
        let e = reg.get(&key, Role::Wallet).unwrap();
        assert_eq!(reg.shrink_refused, 1);
        assert_eq!(e.history, before.history, "the permanent record is untouched");
        assert_eq!(e.all_time.n_total, 6);
        assert_eq!(e.all_time.days_active, 3);
        assert_eq!(e.first_seen_slot, 1000);
        assert!(e.follow_score > 0.0, "the activity factor is still there");
        assert_eq!(e.n, 1, "the ring figures follow the accumulator");
        assert_eq!(e.last_seen_slot, 5000);
        assert!(e.live);
        assert!(!e.stable, "confidence comes from the ring, which restarted with one outcome");
        // the fix proper: a new accumulator for the key starts from the entry's history
        let Inherited { history, last_seen, from_archive } = inherit(&reg, &key, Role::Wallet).unwrap();
        assert_eq!(history, before.history);
        assert_eq!(last_seen, 5000);
        assert!(!from_archive);
        assert!(inherit(&reg, &key, Role::Creator).is_none());
        assert!(inherit(&reg, &Pubkey([b'X'; 32]), Role::Wallet).is_none());
        let mut acc = WalletAcc {
            history,
            last_seen,
            ..WalletAcc::default()
        };
        acc.record(wo(6000, 9, 0.1), Route::UNKNOWN, DAY_TS + 4 * 86_400);
        assert_eq!(acc.history.n_total, 7);
        assert_eq!(acc.history.first_seen, 1000);
        assert!(!reg.observe_wallet(&score_wallet(key, &acc, 6010, p), &now(6010)));
        assert_eq!(reg.get(&key, Role::Wallet).unwrap().all_time.n_total, 7, "the record grows on");
        assert_eq!(reg.shrink_refused, 1, "nothing more was refused");
    }

    /// Findings: ageing at slot 0 (a `--fresh` or checkpoint-less start, or an exit before
    /// the first notification) must not revive dormant entries; before the stream is live
    /// the wall clock ages them, and the file's slot never moves backwards.
    #[test]
    fn ageing_before_the_stream_is_live_uses_the_wall_clock() {
        let p = ScoreParams::new(3);
        let mut reg = Registry::new();
        let key = Pubkey([b'Z'; 32]);
        // last trigger at slot 1050, chain time 2026-09-08 (the outcome timestamps)
        reg.observe_wallet(&score_wallet(key, &wallet_acc(6, 3), 1060, p), &now(1060));
        reg.refresh(&now(1060 + 9_000 * 200));
        let dormant = reg.get(&key, Role::Wallet).unwrap().clone();
        assert_eq!(dormant.status, Status::Dormant);
        assert!(dormant.hours_since_seen > 199.0);
        assert!(dormant.follow_score < 0.06, "{}", dormant.follow_score);
        assert!(dormant.last_seen_utc.is_some());
        // the old bug: refresh at slot 0 made it active with a full score; on the wall
        // clock the last trigger's chain time (two days after DAY_TS) has not passed yet
        reg.refresh(&start(0, 0));
        let e = reg.get(&key, Role::Wallet).unwrap();
        assert!(e.hours_since_seen < 1.0, "the wall clock says the trigger just happened: {}", e.hours_since_seen);
        assert_eq!(e.status, Status::Active);
        // ten days after DAY_TS (eight after the trigger), still no notification: dormant
        reg.refresh(&start(0, 10 * 24));
        let e = reg.get(&key, Role::Wallet).unwrap();
        assert!((e.hours_since_seen - 192.0).abs() < 1.0, "{}", e.hours_since_seen);
        assert_eq!(e.status, Status::Dormant);
        assert!((e.follow_score - 0.0625).abs() < 1e-3, "0.5^4 of a full base: {}", e.follow_score);
        assert!(reg.protected(Role::Wallet).is_empty());
        // the stream is live again at a slot 100 hours after the trigger: slots rule
        reg.refresh(&now(1050 + 9_000 * 100));
        let e = reg.get(&key, Role::Wallet).unwrap();
        assert!((e.hours_since_seen - 100.0).abs() < 1e-9);
        assert_eq!(e.status, Status::Idle);
        // a live slot behind the entry's last trigger falls back to the clock as well
        reg.refresh(&Now { streaming: true, ..start(10, 30 * 24) });
        assert_eq!(reg.get(&key, Role::Wallet).unwrap().status, Status::Dormant);
        // an entry without a chain time keeps its stored age when the stream is not live
        let mut untimed = wallet_acc(6, 3);
        untimed.history.last_ts = 0;
        let key2 = Pubkey([b'U'; 32]);
        reg.observe_wallet(&score_wallet(key2, &untimed, 1060, p), &now(1060 + 9_000 * 30));
        assert_eq!(reg.get(&key2, Role::Wallet).unwrap().status, Status::Idle);
        reg.refresh(&start(0, 0));
        let e = reg.get(&key2, Role::Wallet).unwrap();
        assert!(e.last_seen_utc.is_none());
        assert_eq!(e.status, Status::Idle, "stored age kept");
        assert!((e.hours_since_seen - 30.0).abs() < 0.01, "{}", e.hours_since_seen);
    }

    /// Finding: the startup merge must not evict live accumulators from a book at its cap,
    /// and dormant entries are not seeded (they are re-attached when they trigger again).
    #[test]
    fn merge_into_a_full_book_evicts_nothing_and_skips_dormant_entries() {
        let p = ScoreParams::new(3);
        let mut reg = Registry::new();
        // registry keys 110..119; the book's live keys are 1..100
        for i in 0..10u8 {
            let key = Pubkey([110 + i; 32]);
            reg.observe_wallet(&score_wallet(key, &wallet_acc_at(1000 + 100 * u64::from(i), 6, 3), 2000, p), &now(2000));
        }
        // half the entries went dormant
        reg.refresh(&now(2000 + 9_000 * 200));
        for i in 5..10u8 {
            reg.observe_wallet(&score_wallet(Pubkey([110 + i; 32]), &wallet_acc_at(3_000_000, 6, 3), 3_000_100, p), &now(3_000_100));
        }
        reg.refresh(&now(3_000_100));
        let counts = reg.counts(0);
        assert_eq!((counts.dormant, counts.active), (5, 5));
        let mut wallets: Book<WalletAcc> = Book::named("test", 100, 100_000);
        for i in 0..100u64 {
            wallets.update(Pubkey([(i + 1) as u8; 32]), |a| a.last_seen = i);
        }
        assert_eq!(wallets.len(), 100, "at its cap");
        let mut creators: Book<CreatorAcc> = Book::named("test", 100, 100_000);
        let m = reg.merge_into(&mut wallets, &mut creators);
        assert_eq!(m, Merge { seeded: 5, refreshed: 0, kept: 0, skipped_dormant: 5, refreshed_from_archive: 0 });
        assert_eq!(wallets.evicted, 0, "seeding never evicts");
        assert_eq!(wallets.len(), 105, "over the cap until the next regular update");
        for i in 0..100u64 {
            assert!(wallets.map.contains_key(&Pubkey([(i + 1) as u8; 32])), "live accumulator {i} kept");
        }
        for i in 5..10u8 {
            let seeded = wallets.map.get(&Pubkey([110 + i; 32])).unwrap();
            assert_eq!(seeded.history.n_total, 6);
            assert!(seeded.outcomes.is_empty());
        }
        for i in 0..5u8 {
            assert!(!wallets.map.contains_key(&Pubkey([110 + i; 32])), "dormant entry {i} not seeded");
            assert!(inherit(&reg, &Pubkey([110 + i; 32]), Role::Wallet).is_some(), "but ready to be inherited");
        }
        // the next regular update of a new key brings the map back under its cap
        wallets.update(Pubkey([255; 32]), |a| a.last_seen = 9_999_999);
        assert!(wallets.len() <= 100);
        assert!(wallets.evicted >= 6);
    }

    /// A fresh temp directory for a file test.
    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pump-scorer-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Ages the registry to `slot`, serialises its dormant entries as archive lines and
    /// moves them to the index; returns the lines.
    fn archive_all(reg: &mut Registry, slot: u64) -> Vec<u8> {
        reg.refresh(&now(slot));
        let keys = reg.dormant_keys();
        let mut buf = Vec::new();
        for key in &keys {
            assert!(reg.write_archive_line(key, &now(slot), &mut buf).unwrap());
        }
        assert_eq!(reg.finish_archive(&keys, slot), keys.len());
        buf
    }

    /// A dormant entry is appended to the archive as one valid JSON line (the full entry
    /// plus `archived_utc` / `archived_slot`), removed from the map once the line is on
    /// disk, and kept as a compact index record; active entries are never archived.
    #[test]
    fn dormant_entries_are_archived_one_line_each_and_indexed() {
        let dir = temp_dir("archive");
        let p = ScoreParams::new(3);
        let mut reg = Registry::new();
        let (a, k, z) = (Pubkey([b'A'; 32]), Pubkey([b'K'; 32]), Pubkey([b'Z'; 32]));
        reg.observe_wallet(&score_wallet(a, &wallet_acc(6, 3), 1060, p), &now(1060));
        reg.observe_creator(&score_creator(k, &creator_acc_at(0, 6), 600, p), &now(1060));
        // 200 hours later a third entry is registered and stays active
        let late = 1060 + 9_000 * 200;
        reg.observe_wallet(&score_wallet(z, &wallet_acc_at(late - 100, 6, 3), late, p), &now(late));
        reg.refresh(&now(late));
        assert_eq!(reg.counts(0).dormant, 2);
        let seq = reg.change_seq();
        let mut keys = reg.dormant_keys();
        keys.sort();
        assert_eq!(keys, [(a, Role::Wallet), (k, Role::Creator)]);
        let mut buf = Vec::new();
        for key in &keys {
            assert!(reg.write_archive_line(key, &now(late), &mut buf).unwrap());
        }
        assert!(!reg.write_archive_line(&(z, Role::Wallet), &now(late), &mut buf).unwrap(), "active: not archived");
        assert!(!reg.write_archive_line(&(Pubkey([1; 32]), Role::Wallet), &now(late), &mut buf).unwrap(), "unknown key");
        let text = String::from_utf8(buf.clone()).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert_eq!(text.matches('\n').count(), 2, "one newline per line, nothing pretty-printed");
        for line in text.lines() {
            let v: serde_json::Value = serde_json::from_str(line).unwrap();
            assert_eq!(v["archived_utc"], "2026-09-08T00:00:00Z");
            assert_eq!(v["archived_slot"], late);
            assert_eq!(v["status"], "dormant");
            assert_eq!(v["reactivations"], 0);
            assert!(v["history"]["d"].is_array() && v["all_time"]["n_total"] == 6, "{line}");
        }
        assert_eq!(reg.len(), 3, "still in the map until the lines are on disk");
        let path = archive_path(&dir);
        let mut file = open_archive(&path).unwrap();
        append_archive(&mut file, &buf).unwrap();
        assert_eq!(reg.finish_archive(&keys, late), 2);
        assert_eq!(reg.len(), 1);
        assert!(reg.contains(&z, Role::Wallet) && !reg.contains(&a, Role::Wallet) && !reg.contains(&k, Role::Creator));
        assert_eq!(reg.archive_len(), 2);
        assert!(reg.tracks(&a, Role::Wallet) && reg.tracks(&k, Role::Creator) && !reg.tracks(&a, Role::Creator));
        let r = reg.archived(&a, Role::Wallet).unwrap();
        assert_eq!((r.sums.n_total, r.sums.days_active_total, r.sums.first_seen), (6, 3, 1000));
        assert_eq!((r.first_registered_slot, r.first_registered_ts), (1060, DAY_TS));
        assert_eq!((r.best_class_rank, r.best_class_slot, r.best_class_ts), (3, 1060, DAY_TS));
        assert_eq!((r.last_seen_slot, r.archived_slot, r.reactivations), (1050, late, 0));
        assert_eq!(reg.archived(&k, Role::Creator).unwrap().best_class_rank, 3, "strong");
        let c = reg.counts(0);
        assert_eq!((c.archive_index, c.archived, c.dormant, c.wallets, c.creators), (2, 2, 0, 1, 0));
        assert!(reg.change_seq() > seq, "an archive makes the follow list stale");
        assert_eq!(reg.finish_archive(&keys, late), 0, "nothing left to move");
        // the file reads back into the same records
        let load = load_archive(&path).unwrap();
        assert_eq!((load.read, load.corrupt, load.index.len()), (2, 0, 2));
        assert_eq!(load.index[&(a, Role::Wallet)], *reg.archived(&a, Role::Wallet).unwrap());
        assert_eq!(load.index[&(k, Role::Creator)], *reg.archived(&k, Role::Creator).unwrap());
        // a second round appends (never rewrites): the file has both rounds' lines
        append_archive(&mut file, &buf).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 4);
        assert_eq!(load_archive(&path).unwrap().index.len(), 2, "readers take the last record");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Reading the archive: the last record of a key by `archived_slot` wins whatever the
    /// line order, corrupt and partial lines are counted and skipped, and against
    /// `registry.json` the newer of `archived_slot` / `updated_slot` wins.
    #[test]
    fn archive_load_takes_the_last_record_and_the_newer_of_registry_and_archive() {
        let dir = temp_dir("archive-load");
        let p = ScoreParams::new(3);
        let a = Pubkey([b'A'; 32]);
        // life 1: registered at 1060 with 6 outcomes, archived at l1
        let mut reg = Registry::new();
        reg.observe_wallet(&score_wallet(a, &wallet_acc(6, 3), 1060, p), &now(1060));
        let l1 = 1060 + 9_000 * 200;
        let line1 = archive_all(&mut reg, l1);
        // life 2: back with 12 outcomes, registered again, archived at l2
        let inh = inherit(&reg, &a, Role::Wallet).unwrap();
        assert!(inh.from_archive);
        let mut acc = WalletAcc {
            history: inh.history,
            last_seen: inh.last_seen,
            ..WalletAcc::default()
        };
        for i in 0..6u64 {
            acc.record(wo(l1 + 100 + 10 * i, 20 + i, 0.1), Route::UNKNOWN, DAY_TS + 10 * 86_400 + i as i64);
        }
        assert!(reg.observe_wallet(&score_wallet(a, &acc, l1 + 200, p), &now(l1 + 200)));
        assert_eq!(reg.get(&a, Role::Wallet).unwrap().reactivations, 1);
        let l2 = l1 + 200 + 9_000 * 200;
        let line2 = archive_all(&mut reg, l2);
        assert_eq!(reg.archived(&a, Role::Wallet).unwrap().sums.n_total, 12);
        let (line1, line2) = (String::from_utf8(line1).unwrap(), String::from_utf8(line2).unwrap());
        // the file: line 1, a corrupt line, an empty line, an object without the fields, line 2
        let path = archive_path(&dir);
        let text = format!("{line1}nonsense\n\n{{\"address\":\"x\"}}\n{line2}");
        fs::write(&path, &text).unwrap();
        let load = load_archive(&path).unwrap();
        assert_eq!((load.read, load.corrupt, load.index.len()), (2, 2, 1));
        let r = &load.index[&(a, Role::Wallet)];
        assert_eq!((r.archived_slot, r.reactivations, r.sums.n_total), (l2, 1, 12));
        // the same records in reverse order: the higher archived_slot still wins
        fs::write(&path, format!("{line2}{line1}")).unwrap();
        assert_eq!(load_archive(&path).unwrap().index[&(a, Role::Wallet)].archived_slot, l2);
        // a partial last line (a crash mid-append) is skipped, the rest is read
        fs::write(&path, format!("{text}{{\"address\":\"A\",\"role\":\"wal")).unwrap();
        let load = load_archive(&path).unwrap();
        assert_eq!((load.read, load.corrupt), (2, 3));
        assert_eq!(load_archive(&dir.join("missing.jsonl")).unwrap().read, 0, "no file: empty, not an error");
        fs::write(&path, &text).unwrap();
        // precedence against registry.json: an entry updated after the archive record wins
        let mut newer = Registry::new();
        newer.observe_wallet(&score_wallet(a, &acc, l2 + 1, p), &now(l2 + 1));
        assert_eq!(newer.get(&a, Role::Wallet).unwrap().updated_slot, l2 + 1);
        write_registry(&registry_path(&dir), HeadParams::of(&newer), &newer.counts(0), &now(l2 + 1), &mut slice_source(&newer.sorted())).unwrap();
        let (reg, moved) = startup_registry(&dir, false).unwrap();
        assert!(moved.is_empty());
        assert!(reg.contains(&a, Role::Wallet) && reg.archived(&a, Role::Wallet).is_none());
        assert_eq!((reg.archive_read, reg.archive_corrupt, reg.archive_len()), (2, 2, 0));
        // ... and an entry older than the archive record gives way to it
        let mut older = Registry::new();
        older.observe_wallet(&score_wallet(a, &acc, l2 - 1, p), &now(l2 - 1));
        write_registry(&registry_path(&dir), HeadParams::of(&older), &older.counts(0), &now(l2 - 1), &mut slice_source(&older.sorted())).unwrap();
        let (reg, _) = startup_registry(&dir, false).unwrap();
        assert!(!reg.contains(&a, Role::Wallet));
        assert_eq!(reg.archived(&a, Role::Wallet).unwrap().archived_slot, l2);
        assert_eq!((reg.archive_read, reg.archive_len()), (2, 1));
        assert!(reg.tracks(&a, Role::Wallet));
        // an archive that holds only garbage is not an error either
        fs::write(&path, "garbage\n").unwrap();
        let (reg, _) = startup_registry(&dir, false).unwrap();
        assert_eq!((reg.archive_read, reg.archive_corrupt, reg.archive_len()), (0, 1, 0));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A key that comes back from the archive: the new accumulator inherits the all-time
    /// sums, `days_active_total` and `first_seen` (ring empty); while it is below the bar
    /// the index record follows its record; when it qualifies again the new entry takes
    /// the registration dates and the best class from the index, counts a reactivation,
    /// and the index record goes; archived again, the line carries the count.
    #[test]
    fn reattachment_from_the_archive_seeds_the_record_and_requalification_reactivates() {
        let p = ScoreParams::new(3);
        let a = Pubkey([b'A'; 32]);
        let mut reg = Registry::new();
        reg.observe_wallet(&score_wallet(a, &wallet_acc(6, 3), 1060, p), &now(1060));
        let before = reg.get(&a, Role::Wallet).unwrap().clone();
        assert_eq!(before.best_class, "strict");
        let l1 = 1060 + 9_000 * 200;
        archive_all(&mut reg, l1);
        assert!(inherit(&reg, &Pubkey([b'X'; 32]), Role::Wallet).is_none());
        assert!(inherit(&reg, &a, Role::Creator).is_none());
        let inh = inherit(&reg, &a, Role::Wallet).unwrap();
        assert!(inh.from_archive);
        assert_eq!(inh.last_seen, 1050);
        let h = &inh.history;
        assert_eq!((h.n_total, h.wins_total, h.first_seen, h.days_active_total), (6, 6, 1000, 3));
        assert_eq!((h.n_g_ge1, h.n_f5_others_ge1, h.n_followers_ge2), (6, 6, 6));
        assert!((h.sum_t1 - before.history.sum_t1).abs() < 1e-12 && (h.sum_t1_sq - before.history.sum_t1_sq).abs() < 1e-12);
        assert!((h.sum_g_others - before.history.sum_g_others).abs() < 1e-9);
        assert_eq!(h.last_ts, before.history.last_ts);
        assert!(h.days.is_empty(), "the ring is not in the index");
        // the accumulator continues from it; one outcome is below the bar: no entry, but
        // the index record follows the accumulator's record
        let mut acc = WalletAcc {
            history: inh.history,
            last_seen: inh.last_seen,
            ..WalletAcc::default()
        };
        let comeback = |slot: u64, mint: u64, i: u64| WalletOutcome {
            f5: 1.2,
            ..wo(slot, mint, 0.1 + 0.001 * i as f32)
        };
        acc.record(comeback(l1 + 100, 50, 0), Route::UNKNOWN, DAY_TS + 10 * 86_400);
        assert_eq!((acc.history.n_total, acc.history.days_active_total, acc.history.first_seen), (7, 4, 1000));
        let s = score_wallet(a, &acc, l1 + 110, p);
        assert!(!s.listed);
        assert!(!reg.observe_wallet(&s, &now(l1 + 110)));
        assert!(!reg.contains(&a, Role::Wallet));
        let r = reg.archived(&a, Role::Wallet).unwrap();
        assert_eq!((r.sums.n_total, r.sums.days_active_total, r.last_seen_slot), (7, 4, l1 + 100));
        assert_eq!(reg.reactivated, 0);
        // five more on other mints: confirmed again (hot, not strict: f5 median 1.2)
        for i in 1..6u64 {
            acc.record(comeback(l1 + 100 + 10 * i, 50 + i, i), Route::UNKNOWN, DAY_TS + 10 * 86_400 + i as i64);
        }
        let s = score_wallet(a, &acc, l1 + 200, p);
        assert!(s.listed && s.conf.is_confirmed() && s.class == score::WalletClass::Hot, "{:?} {:?}", s.class, s.conf);
        assert!(reg.observe_wallet(&s, &now(l1 + 200)), "registered again");
        assert!(reg.archived(&a, Role::Wallet).is_none(), "the index record is dropped");
        assert_eq!(reg.reactivated, 1);
        assert_eq!(reg.counts(0).reactivated, 1);
        let e = reg.get(&a, Role::Wallet).unwrap();
        assert_eq!(e.reactivations, 1);
        assert_eq!((e.first_registered_slot, e.first_registered_utc.as_str()), (1060, "2026-09-08T00:00:00Z"));
        assert_eq!(e.first_seen_slot, 1000);
        assert_eq!((e.all_time.n_total, e.all_time.days_active_total), (12, 4));
        assert_eq!(e.history.days.len(), 1, "the ring restarted with the comeback");
        assert_eq!((e.class.as_str(), e.best_class.as_str(), e.best_class_slot), ("hot", "strict", 1060));
        assert!(e.demoted, "hot after strict, the strict from the previous life");
        assert_eq!(e.status, Status::Active);
        assert_eq!(e.last_seen_slot, l1 + 150);
        assert_eq!(reg.shrink_refused, 0);
        // archived again: the line carries the reactivation count and the original dates
        let l2 = l1 + 200 + 9_000 * 200;
        let line = archive_all(&mut reg, l2);
        let v: serde_json::Value = serde_json::from_slice(&line).unwrap();
        assert_eq!((v["reactivations"].as_u64(), v["first_registered_slot"].as_u64()), (Some(1), Some(1060)));
        assert_eq!(v["best_class"], "strict");
        let r = reg.archived(&a, Role::Wallet).unwrap();
        assert_eq!((r.reactivations, r.best_class_rank, r.sums.n_total, r.archived_slot), (1, 3, 12, l2));
        assert_eq!(reg.archived, 2);
        // a third life increments again
        let inh = inherit(&reg, &a, Role::Wallet).unwrap();
        let mut acc = WalletAcc {
            history: inh.history,
            last_seen: inh.last_seen,
            ..WalletAcc::default()
        };
        for i in 0..6u64 {
            acc.record(wo(l2 + 100 + 10 * i, 90 + i, 0.1 + 0.001 * i as f32), Route::UNKNOWN, DAY_TS + 20 * 86_400);
        }
        assert!(reg.observe_wallet(&score_wallet(a, &acc, l2 + 200, p), &now(l2 + 200)));
        let e = reg.get(&a, Role::Wallet).unwrap();
        assert_eq!((e.reactivations, e.all_time.n_total, e.all_time.days_active_total), (2, 18, 5));
        assert_eq!(reg.reactivated, 2);
    }

    /// The startup merge takes an index record's longer sums over an older checkpoint's
    /// accumulator (the ring stays the checkpoint's) and leaves a newer one alone.
    #[test]
    fn merge_refreshes_an_older_checkpoint_from_the_index() {
        let p = ScoreParams::new(3);
        let a = Pubkey([b'A'; 32]);
        let mut reg = Registry::new();
        reg.observe_wallet(&score_wallet(a, &wallet_acc(6, 3), 1060, p), &now(1060));
        archive_all(&mut reg, 1060 + 9_000 * 200);
        let mut wallets: Book<WalletAcc> = Book::named("test", 1000, 100_000);
        let mut creators: Book<CreatorAcc> = Book::named("test", 1000, 100_000);
        wallets.update(a, |acc| *acc = wallet_acc(4, 2));
        let m = reg.merge_into(&mut wallets, &mut creators);
        assert_eq!(m, Merge { refreshed_from_archive: 1, ..Merge::default() });
        let acc = wallets.map.get(&a).unwrap();
        assert_eq!((acc.history.n_total, acc.outcomes.len(), acc.history.days.len()), (6, 4, 2));
        assert_eq!(acc.history.days_active_total, 3);
        wallets.update(a, |acc| *acc = wallet_acc(9, 3));
        let m = reg.merge_into(&mut wallets, &mut creators);
        assert_eq!(m, Merge::default());
        assert_eq!(wallets.map.get(&a).unwrap().history.n_total, 9);
    }

    /// The archive index record stays small: 120 bytes, 160 with its key, under 200 with
    /// the hash map's control byte and load factor.
    #[test]
    fn index_records_are_compact() {
        use std::mem::size_of;
        assert_eq!(size_of::<HistorySums>(), 64);
        assert!(size_of::<IndexRecord>() <= 120, "{}", size_of::<IndexRecord>());
        assert!(size_of::<(Pubkey, Role)>() <= 40);
        let keyed = size_of::<((Pubkey, Role), IndexRecord)>();
        assert!(keyed <= 160, "{keyed}");
        let per_record = (keyed + 1) as f64 * 8.0 / 7.0;
        assert!(per_record < 200.0, "{per_record} bytes per record at the map's full load factor");
        assert!(size_of::<IndexRecord>() < size_of::<RegistryEntry>() / 4, "far below an entry");
    }

    /// The follow list is written when the registry changed since the last write: an add,
    /// an update that changed an entry's record, a status transition or an archive; ageing
    /// alone and an observation that changed nothing keep it clean, and a change after the
    /// snapshot's sequence keeps it dirty.
    #[test]
    fn follow_list_is_dirty_only_after_a_change() {
        let p = ScoreParams::new(3);
        let mut reg = Registry::new();
        assert!(!reg.follow_dirty(), "nothing to write at the start");
        assert_eq!(reg.change_seq(), 0);
        let a = Pubkey([b'A'; 32]);
        let acc = wallet_acc(6, 3);
        let s = score_wallet(a, &acc, 1060, p);
        reg.observe_wallet(&s, &now(1060));
        assert!(reg.follow_dirty(), "an add");
        reg.follow_written(reg.change_seq());
        assert!(!reg.follow_dirty());
        reg.start_round();
        reg.observe_wallet(&s, &now(1061));
        reg.refresh(&now(1061));
        assert!(!reg.follow_dirty(), "an update that changed nothing keeps the list clean");
        assert_eq!(reg.get(&a, Role::Wallet).unwrap().updated_slot, 1061, "the entry was updated all the same");
        let mut more = acc.clone();
        more.record(wo(1100, 9, 0.1), Route::UNKNOWN, DAY_TS + 3 * 86_400);
        reg.observe_wallet(&score_wallet(a, &more, 1110, p), &now(1110));
        assert!(reg.follow_dirty(), "a new outcome");
        reg.follow_written(reg.change_seq());
        reg.refresh(&now(1110 + 9_000 * 10));
        assert!(!reg.follow_dirty(), "10 hours of ageing without a transition");
        reg.refresh(&now(1110 + 9_000 * 30));
        assert!(reg.follow_dirty(), "active -> idle");
        reg.follow_written(reg.change_seq());
        let seq = reg.change_seq();
        reg.refresh(&now(1110 + 9_000 * 200));
        assert!(reg.follow_dirty(), "idle -> dormant");
        reg.follow_written(seq);
        assert!(reg.follow_dirty(), "the write covered an older change");
        reg.follow_written(reg.change_seq());
        assert!(!reg.follow_dirty());
        archive_all(&mut reg, 1110 + 9_000 * 200);
        assert!(reg.follow_dirty(), "an archive");
        reg.follow_written(reg.change_seq());
        reg.refresh(&now(1110 + 9_000 * 300));
        assert!(!reg.follow_dirty(), "nothing left to age");
    }

    /// `--fresh-registry` moves both `registry.json` and `registry_archive.jsonl` aside,
    /// never over an earlier backup, and moves only what exists.
    #[test]
    fn fresh_registry_moves_both_files_and_never_overwrites_a_backup() {
        let dir = temp_dir("fresh-registry");
        let (reg_path, arc_path) = (registry_path(&dir), archive_path(&dir));
        fs::write(&reg_path, b"{\"version\":1,\"entries\":[]}").unwrap();
        fs::write(&arc_path, b"line1\n").unwrap();
        let (reg, moved) = startup_registry(&dir, true).unwrap();
        assert!(reg.is_empty() && reg.archive_len() == 0);
        assert_eq!(moved, vec![dir.join("registry.json.bak"), dir.join("registry_archive.jsonl.bak")]);
        assert!(!reg_path.exists() && !arc_path.exists());
        assert_eq!(fs::read_to_string(dir.join("registry_archive.jsonl.bak")).unwrap(), "line1\n");
        // a second time: timestamped names, the first backups untouched
        fs::write(&reg_path, b"{\"version\":1,\"entries\":[]}").unwrap();
        fs::write(&arc_path, b"line2\n").unwrap();
        let (_, moved) = startup_registry(&dir, true).unwrap();
        assert_eq!(moved.len(), 2);
        for (m, prefix) in moved.iter().zip(["registry.json.", "registry_archive.jsonl."]) {
            let name = m.file_name().unwrap().to_str().unwrap();
            assert!(name.starts_with(prefix) && name.ends_with(".bak") && name != format!("{prefix}bak"), "{name}");
        }
        assert_eq!(fs::read_to_string(dir.join("registry_archive.jsonl.bak")).unwrap(), "line1\n", "the first backup survived");
        assert_eq!(fs::read_to_string(&moved[1]).unwrap(), "line2\n");
        assert_eq!(fs::read_to_string(dir.join("registry.json.bak")).unwrap(), "{\"version\":1,\"entries\":[]}");
        // only the archive present: only it moves; nothing present: nothing moves
        fs::write(&arc_path, b"line3\n").unwrap();
        let (_, moved) = startup_registry(&dir, true).unwrap();
        assert_eq!(moved.len(), 1);
        assert!(moved[0].file_name().unwrap().to_str().unwrap().starts_with("registry_archive.jsonl."));
        assert!(startup_registry(&dir, true).unwrap().1.is_empty());
        // without the flag a missing pair is an empty start
        let (reg, moved) = startup_registry(&dir, false).unwrap();
        assert!(reg.is_empty() && reg.archive_len() == 0 && moved.is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }
}
