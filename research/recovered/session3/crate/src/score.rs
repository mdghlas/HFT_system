//! Per-wallet and per-creator accumulators and the scores derived from them, following
//! `SIGNAL_STUDY_AND_EXECUTION.md` section 4 and the `G` rule of section 5:
//!
//! * a wallet keeps its last 50 trigger outcomes; from them: `F5` median, `P(G >= 1)`, the
//!   `px5 >= 1.10` hit rate, mean and standard deviation of the position-1 flip `T1`, win
//!   rate, mean `flow`, mean curve depth and trigger size, creator-sold share;
//! * a creator keeps its last 50 launches; from them: `F5` median after the dev buy,
//!   `P(G >= 1)`, launch reach, rug rate, and `T1` mean and win rate per fill position;
//! * every weighted mean uses exponential recency weights with a 24-hour half-life;
//! * `sharpe = mean(T1_pos1) / max(std, 0.02)` ranks the lists, ties broken by the edge;
//! * hot / strict / cold and good / strong / bad classes, and the listing rule
//!   (`--min-samples` outcomes on at least two distinct mints, optionally a median of
//!   `--min-followers` followers, else "candidate");
//! * the noise filters: followers (distinct other wallets buying behind the trigger), the
//!   net flow of other wallets only (`g_others`, `f5_others`), the buyers already present
//!   before the trigger (`uniq_before`), and the confidence rule `t_stat = sharpe * sqrt(n)`
//!   (confirmed: n >= 5, t >= 2, f5_others median >= 1 SOL, median followers_5 >= 2);
//! * a bounded route histogram per entry (which program the wallet trades through);
//! * an all-time [`History`] per entry (never trimmed with the 50-outcome ring): sums of
//!   `T1` and its square, win and `G >= 1` counts, the other-wallet inflow counts, and a
//!   ring of the last 30 UTC days, from which `sharpe_all`, `t_all`, `days_active` and
//!   `days_positive` are derived;
//! * the **stable** rule (confirmed, active and positive on at least two days, `t_all >= 2.5`),
//!   the **motion** rule (real inflow from other wallets behind the entry's buys) and the
//!   **follow score** that ranks the bot's follow list ([`follow_score`]).
//!
//! The maps are capped with least-recently-seen eviction so the process runs for weeks: by
//! entry count, and by the total number of retained outcomes (the part that costs memory).
//! Entries the registry marks active or idle are shielded from eviction unless nothing else
//! is left to evict (then plain LRU, logged once).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use tracing::warn;

use crate::config::{CREATOR_POSITIONS, HISTORY_DAYS, MAX_OUTCOMES, RECENCY_HALF_LIFE_SLOTS, SLOTS_PER_SECOND};
use crate::decode::Pubkey;
use crate::route::{Route, RouteHist, RouteMap};

/// Floor for the standard deviation in the sharpe ratio.
pub const SHARPE_STD_FLOOR: f64 = 0.02;
/// Price hit threshold: `px5 >= 1.10`.
pub const HIT_PX: f64 = 1.10;
/// Confidence rule: minimum outcomes, t statistic, `f5_others` median and median followers.
pub const CONF_MIN_N: usize = 5;
pub const CONF_MIN_T: f64 = 2.0;
pub const CONF_MIN_F5_OTHERS: f64 = 1.0;
pub const CONF_MIN_FOLLOWERS: f64 = 2.0;

/// One evaluated wallet trigger. In the checkpoint it is the positional row
/// `[slot, mint, f5, g, px5, t1, flow, curve_sol, size_sol, creator_sold, dead,
/// g_others, f5_others, followers_g, followers_5, uniq_before]` ([`WalletRow`]): no field
/// names, so the file stays a third smaller.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(from = "WalletRow", into = "WalletRow")]
pub struct WalletOutcome {
    pub slot: u64,
    pub mint: u64,
    pub f5: f32,
    pub g: f32,
    pub px5: f32,
    pub t1: f32,
    pub flow: f32,
    pub curve_sol: f32,
    pub size_sol: f32,
    pub creator_sold: bool,
    pub dead: bool,
    /// `G` and `F5` without the trigger wallet's own later trades.
    pub g_others: f32,
    pub f5_others: f32,
    /// Distinct other wallets buying behind the trigger in its slot / through `s + 5`.
    pub followers_g: u16,
    pub followers_5: u16,
    /// Distinct other buyers in slot `s - 1` and in slot `s` before the trigger.
    pub uniq_before: u16,
}

/// Checkpoint row of a [`WalletOutcome`] (a JSON array, field order as documented there).
#[derive(Serialize, Deserialize)]
pub struct WalletRow(u64, u64, f32, f32, f32, f32, f32, f32, f32, bool, bool, f32, f32, u16, u16, u16);

impl From<WalletOutcome> for WalletRow {
    fn from(o: WalletOutcome) -> Self {
        WalletRow(
            o.slot,
            o.mint,
            o.f5,
            o.g,
            o.px5,
            o.t1,
            o.flow,
            o.curve_sol,
            o.size_sol,
            o.creator_sold,
            o.dead,
            o.g_others,
            o.f5_others,
            o.followers_g,
            o.followers_5,
            o.uniq_before,
        )
    }
}

impl From<WalletRow> for WalletOutcome {
    fn from(r: WalletRow) -> Self {
        WalletOutcome {
            slot: r.0,
            mint: r.1,
            f5: r.2,
            g: r.3,
            px5: r.4,
            t1: r.5,
            flow: r.6,
            curve_sol: r.7,
            size_sol: r.8,
            creator_sold: r.9,
            dead: r.10,
            g_others: r.11,
            f5_others: r.12,
            followers_g: r.13,
            followers_5: r.14,
            uniq_before: r.15,
        }
    }
}

/// One evaluated launch. Checkpoint row ([`CreatorRow`]):
/// `[slot, mint, dev_buy_sol, f5, g, px5, reach_sol, rugged, creator_sold_sol,
/// [t1 per position], flow, f5_others, followers_g, followers_5, g_others]` (the last
/// element was added later; a 14-element row is read with `g_others = g`).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(from = "CreatorRow", into = "CreatorRow")]
pub struct CreatorOutcome {
    pub slot: u64,
    pub mint: u64,
    pub dev_buy_sol: f32,
    pub f5: f32,
    pub g: f32,
    pub px5: f32,
    pub reach_sol: f32,
    pub rugged: bool,
    pub creator_sold_sol: f32,
    pub t1: [f32; CREATOR_POSITIONS],
    pub flow: f32,
    /// `F5` without the creator's own trades after the dev buy.
    pub f5_others: f32,
    /// Distinct other wallets buying behind the dev buy in the create slot / through `s + 5`.
    pub followers_g: u16,
    pub followers_5: u16,
    /// `G` without the creator's own trades after the dev buy.
    pub g_others: f32,
}

/// Checkpoint row of a [`CreatorOutcome`].
#[derive(Serialize)]
pub struct CreatorRow(u64, u64, f32, f32, f32, f32, f32, bool, f32, [f32; CREATOR_POSITIONS], f32, f32, u16, u16, f32);

impl From<CreatorOutcome> for CreatorRow {
    fn from(o: CreatorOutcome) -> Self {
        CreatorRow(
            o.slot,
            o.mint,
            o.dev_buy_sol,
            o.f5,
            o.g,
            o.px5,
            o.reach_sol,
            o.rugged,
            o.creator_sold_sol,
            o.t1,
            o.flow,
            o.f5_others,
            o.followers_g,
            o.followers_5,
            o.g_others,
        )
    }
}

impl From<CreatorRow> for CreatorOutcome {
    fn from(r: CreatorRow) -> Self {
        CreatorOutcome {
            slot: r.0,
            mint: r.1,
            dev_buy_sol: r.2,
            f5: r.3,
            g: r.4,
            px5: r.5,
            reach_sol: r.6,
            rugged: r.7,
            creator_sold_sol: r.8,
            t1: r.9,
            flow: r.10,
            f5_others: r.11,
            followers_g: r.12,
            followers_5: r.13,
            g_others: r.14,
        }
    }
}

/// The next required element of a row.
fn row_elem<'de, A: SeqAccess<'de>, T: Deserialize<'de>>(seq: &mut A, index: usize) -> Result<T, A::Error> {
    seq.next_element()?
        .ok_or_else(|| de::Error::invalid_length(index, &"a creator outcome row of 14 or 15 elements"))
}

/// Reads a 15-element row, or a 14-element row written before `g_others` existed (then
/// `g_others = g`, the value the study's `G` rule used for creators).
impl<'de> Deserialize<'de> for CreatorRow {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct RowVisitor;
        impl<'de> Visitor<'de> for RowVisitor {
            type Value = CreatorRow;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a creator outcome row of 14 or 15 elements")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<CreatorRow, A::Error> {
                let slot = row_elem(&mut seq, 0)?;
                let mint = row_elem(&mut seq, 1)?;
                let dev_buy_sol = row_elem(&mut seq, 2)?;
                let f5 = row_elem(&mut seq, 3)?;
                let g: f32 = row_elem(&mut seq, 4)?;
                let px5 = row_elem(&mut seq, 5)?;
                let reach_sol = row_elem(&mut seq, 6)?;
                let rugged = row_elem(&mut seq, 7)?;
                let creator_sold_sol = row_elem(&mut seq, 8)?;
                let t1 = row_elem(&mut seq, 9)?;
                let flow = row_elem(&mut seq, 10)?;
                let f5_others = row_elem(&mut seq, 11)?;
                let followers_g = row_elem(&mut seq, 12)?;
                let followers_5 = row_elem(&mut seq, 13)?;
                let g_others: Option<f32> = seq.next_element()?;
                Ok(CreatorRow(
                    slot,
                    mint,
                    dev_buy_sol,
                    f5,
                    g,
                    px5,
                    reach_sol,
                    rugged,
                    creator_sold_sol,
                    t1,
                    flow,
                    f5_others,
                    followers_g,
                    followers_5,
                    g_others.unwrap_or(g),
                ))
            }
        }
        d.deserialize_seq(RowVisitor)
    }
}

// ---------------------------------------------------------------------------------------
// all-time history
// ---------------------------------------------------------------------------------------

/// One UTC day of outcomes in the daily ring. Checkpoint row ([`DayRow`]):
/// `[day, n, wins, sum_t1, n_f5_others_ge1]`, `day` = days since 1970-01-01 UTC.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "DayRow", into = "DayRow")]
pub struct Day {
    pub day: u32,
    pub n: u32,
    pub wins: u32,
    pub sum_t1: f32,
    pub n_f5_others_ge1: u32,
}

#[derive(Serialize, Deserialize)]
pub struct DayRow(u32, u32, u32, f32, u32);

impl From<Day> for DayRow {
    fn from(d: Day) -> Self {
        DayRow(d.day, d.n, d.wins, d.sum_t1, d.n_f5_others_ge1)
    }
}

impl From<DayRow> for Day {
    fn from(r: DayRow) -> Self {
        Day {
            day: r.0,
            n: r.1,
            wins: r.2,
            sum_t1: r.3,
            n_f5_others_ge1: r.4,
        }
    }
}

impl Day {
    /// Mean `T1` of the day.
    pub fn mean_t1(&self) -> f64 {
        if self.n == 0 { 0.0 } else { f64::from(self.sum_t1) / f64::from(self.n) }
    }

    /// A day with at least two outcomes and a positive mean `T1`.
    pub fn is_positive(&self) -> bool {
        self.n >= 2 && self.sum_t1 > 0.0
    }
}

/// The UTC day (days since the epoch) of a chain timestamp; the wall clock when the
/// timestamp is missing.
pub fn utc_day(ts: i64) -> u32 {
    let ts = if ts > 0 { ts } else { chrono::Utc::now().timestamp() };
    u32::try_from(ts / 86_400).unwrap_or(0)
}

/// `YYYY-MM-DD` of a day number.
pub fn day_label(day: u32) -> String {
    chrono::DateTime::from_timestamp(i64::from(day) * 86_400, 0)
        .map(|t| t.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| day.to_string())
}

/// What one outcome contributes to the all-time history.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub slot: u64,
    /// Chain timestamp of the trigger (unix seconds); 0 when unknown.
    pub ts: i64,
    pub t1: f64,
    pub g: f64,
    pub g_others: f64,
    pub f5_others: f64,
    pub followers_5: u16,
}

impl Sample {
    /// What a wallet outcome contributes; `ts` is the chain timestamp of its trigger.
    pub fn of_wallet(o: &WalletOutcome, ts: i64) -> Self {
        Sample {
            slot: o.slot,
            ts,
            t1: f64::from(o.t1),
            g: f64::from(o.g),
            g_others: f64::from(o.g_others),
            f5_others: f64::from(o.f5_others),
            followers_5: o.followers_5,
        }
    }

    /// What a launch outcome contributes (`T1` at position 1); `ts` as above.
    pub fn of_creator(o: &CreatorOutcome, ts: i64) -> Self {
        Sample {
            slot: o.slot,
            ts,
            t1: f64::from(o.t1[0]),
            g: f64::from(o.g),
            g_others: f64::from(o.g_others),
            f5_others: f64::from(o.f5_others),
            followers_5: o.followers_5,
        }
    }
}

/// All-time aggregates of an accumulator, updated on every outcome and never trimmed with
/// the 50-outcome ring, plus the last [`HISTORY_DAYS`] UTC days with at least one outcome
/// (oldest first). 88 bytes plus 20 per active day. Checkpoint keys are short: the
/// checkpoint holds one per accumulator.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    /// Slot of the first outcome ever.
    #[serde(rename = "fs")]
    pub first_seen: u64,
    /// Chain timestamp of the last trigger (unix seconds).
    #[serde(rename = "ts")]
    pub last_ts: i64,
    #[serde(rename = "nt")]
    pub n_total: u32,
    #[serde(rename = "wt")]
    pub wins_total: u32,
    /// UTC days that ever opened a bucket in the ring (a lifetime counter, never trimmed
    /// with the ring; absent in files written before it existed, then floored by the
    /// ring's length).
    #[serde(rename = "da")]
    pub days_active_total: u32,
    #[serde(rename = "s1")]
    pub sum_t1: f64,
    #[serde(rename = "s2")]
    pub sum_t1_sq: f64,
    #[serde(rename = "ng")]
    pub n_g_ge1: u32,
    #[serde(rename = "nf")]
    pub n_f5_others_ge1: u32,
    #[serde(rename = "nk")]
    pub n_followers_ge2: u32,
    #[serde(rename = "sg")]
    pub sum_g_others: f64,
    #[serde(rename = "d")]
    pub days: Vec<Day>,
}

impl History {
    pub fn record(&mut self, s: Sample) {
        if self.n_total == 0 || s.slot < self.first_seen {
            self.first_seen = s.slot;
        }
        self.last_ts = self.last_ts.max(s.ts);
        self.n_total = self.n_total.saturating_add(1);
        let win = s.t1 > 0.0;
        if win {
            self.wins_total = self.wins_total.saturating_add(1);
        }
        self.sum_t1 += s.t1;
        self.sum_t1_sq += s.t1 * s.t1;
        if s.g >= 1.0 {
            self.n_g_ge1 = self.n_g_ge1.saturating_add(1);
        }
        let f5_others_ge1 = s.f5_others >= 1.0;
        if f5_others_ge1 {
            self.n_f5_others_ge1 = self.n_f5_others_ge1.saturating_add(1);
        }
        if s.followers_5 >= 2 {
            self.n_followers_ge2 = self.n_followers_ge2.saturating_add(1);
        }
        self.sum_g_others += s.g_others;
        if let Some(d) = self.day_mut(utc_day(s.ts)) {
            d.n = d.n.saturating_add(1);
            if win {
                d.wins = d.wins.saturating_add(1);
            }
            d.sum_t1 += s.t1 as f32;
            if f5_others_ge1 {
                d.n_f5_others_ge1 = d.n_f5_others_ge1.saturating_add(1);
            }
        }
    }

    /// The ring entry of `day`, created if needed; `None` for a day older than the window
    /// (`HISTORY_DAYS` calendar days ending on the newest day seen). Creating an entry
    /// drops the days that fell out of the window and counts the new day in
    /// `days_active_total`; the vector never holds spare capacity.
    fn day_mut(&mut self, day: u32) -> Option<&mut Day> {
        let newest = self.days.last().map_or(day, |d| d.day.max(day));
        let oldest_kept = newest.saturating_sub(HISTORY_DAYS as u32 - 1);
        if day < oldest_kept {
            return None;
        }
        let pos = self.days.partition_point(|d| d.day < day);
        if self.days.get(pos).is_none_or(|d| d.day != day) {
            let drop = self.days.partition_point(|d| d.day < oldest_kept);
            self.days.drain(..drop);
            self.days.reserve_exact(1);
            let pos = self.days.partition_point(|d| d.day < day);
            self.days.insert(pos, Day { day, ..Day::default() });
            self.days_active_total = self.days_active_total.saturating_add(1).max(self.days.len() as u32);
            return self.days.get_mut(pos);
        }
        self.days.get_mut(pos)
    }

    /// Lifetime count of active days: the counter, floored by the ring for records written
    /// before the counter existed.
    pub fn days_active_total(&self) -> u32 {
        self.days_active_total.max(self.days.len() as u32)
    }

    /// The sums without the 30-day ring, `days_active_total` floored by it (what the
    /// archive index keeps).
    pub fn sums(&self) -> HistorySums {
        HistorySums {
            first_seen: self.first_seen,
            last_ts: self.last_ts,
            n_total: self.n_total,
            wins_total: self.wins_total,
            days_active_total: self.days_active_total(),
            n_g_ge1: self.n_g_ge1,
            n_f5_others_ge1: self.n_f5_others_ge1,
            n_followers_ge2: self.n_followers_ge2,
            sum_t1: self.sum_t1,
            sum_t1_sq: self.sum_t1_sq,
            sum_g_others: self.sum_g_others,
        }
    }

    /// A history from its sums, with an empty ring (`Vec::new` allocates nothing).
    pub fn from_sums(s: HistorySums) -> History {
        History {
            first_seen: s.first_seen,
            last_ts: s.last_ts,
            n_total: s.n_total,
            wins_total: s.wins_total,
            days_active_total: s.days_active_total,
            sum_t1: s.sum_t1,
            sum_t1_sq: s.sum_t1_sq,
            n_g_ge1: s.n_g_ge1,
            n_f5_others_ge1: s.n_f5_others_ge1,
            n_followers_ge2: s.n_followers_ge2,
            sum_g_others: s.sum_g_others,
            days: Vec::new(),
        }
    }

    /// Takes the contribution of one outcome out of the all-time scalars again (a duplicate
    /// found when two checkpoints are merged). The day ring is left alone: the day an
    /// outcome was bucketed into is not stored with it.
    pub fn unrecord(&mut self, s: Sample) {
        self.n_total = self.n_total.saturating_sub(1);
        if s.t1 > 0.0 {
            self.wins_total = self.wins_total.saturating_sub(1);
        }
        self.sum_t1 -= s.t1;
        self.sum_t1_sq -= s.t1 * s.t1;
        if s.g >= 1.0 {
            self.n_g_ge1 = self.n_g_ge1.saturating_sub(1);
        }
        if s.f5_others >= 1.0 {
            self.n_f5_others_ge1 = self.n_f5_others_ge1.saturating_sub(1);
        }
        if s.followers_5 >= 2 {
            self.n_followers_ge2 = self.n_followers_ge2.saturating_sub(1);
        }
        self.sum_g_others -= s.g_others;
    }

    /// Folds `other` (the same key from another checkpoint) into this history: counters and
    /// sums add, `first_seen` takes the minimum, `last_ts` the maximum, the day ring merges
    /// per UTC day (a day present on both sides adds its figures) and is trimmed to the
    /// [`HISTORY_DAYS`] window ending on the newest day, and `days_active_total` becomes the
    /// number of distinct days in the union (the two lifetime counters minus the days both
    /// rings held, floored by the merged ring's length).
    pub fn merge(&mut self, other: &History) {
        if other.n_total == 0 && other.days.is_empty() {
            return;
        }
        self.first_seen = match (self.n_total, other.n_total) {
            (0, _) => other.first_seen,
            (_, 0) => self.first_seen,
            _ => self.first_seen.min(other.first_seen),
        };
        self.last_ts = self.last_ts.max(other.last_ts);
        self.n_total = self.n_total.saturating_add(other.n_total);
        self.wins_total = self.wins_total.saturating_add(other.wins_total);
        self.sum_t1 += other.sum_t1;
        self.sum_t1_sq += other.sum_t1_sq;
        self.n_g_ge1 = self.n_g_ge1.saturating_add(other.n_g_ge1);
        self.n_f5_others_ge1 = self.n_f5_others_ge1.saturating_add(other.n_f5_others_ge1);
        self.n_followers_ge2 = self.n_followers_ge2.saturating_add(other.n_followers_ge2);
        self.sum_g_others += other.sum_g_others;
        let mut shared_days = 0u32;
        for d in &other.days {
            let pos = self.days.partition_point(|x| x.day < d.day);
            match self.days.get_mut(pos) {
                Some(x) if x.day == d.day => {
                    shared_days += 1;
                    x.n = x.n.saturating_add(d.n);
                    x.wins = x.wins.saturating_add(d.wins);
                    x.sum_t1 += d.sum_t1;
                    x.n_f5_others_ge1 = x.n_f5_others_ge1.saturating_add(d.n_f5_others_ge1);
                }
                _ => self.days.insert(pos, *d),
            }
        }
        let union_len = self.days.len() as u32;
        let lifetime = self.days_active_total.saturating_add(other.days_active_total).saturating_sub(shared_days);
        self.days_active_total = lifetime.max(union_len);
        if let Some(newest) = self.days.last().map(|d| d.day) {
            let oldest_kept = newest.saturating_sub(HISTORY_DAYS as u32 - 1);
            let drop = self.days.partition_point(|d| d.day < oldest_kept);
            self.days.drain(..drop);
        }
        self.days.shrink_to_fit();
    }
}

/// The scalar part of a [`History`] (no ring), 64 bytes: the archive index keeps one per
/// archived entry. Reads the same short keys as the history in the files (`d` is ignored).
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct HistorySums {
    #[serde(rename = "fs")]
    pub first_seen: u64,
    #[serde(rename = "ts")]
    pub last_ts: i64,
    #[serde(rename = "nt")]
    pub n_total: u32,
    #[serde(rename = "wt")]
    pub wins_total: u32,
    #[serde(rename = "da")]
    pub days_active_total: u32,
    #[serde(rename = "ng")]
    pub n_g_ge1: u32,
    #[serde(rename = "nf")]
    pub n_f5_others_ge1: u32,
    #[serde(rename = "nk")]
    pub n_followers_ge2: u32,
    #[serde(rename = "s1")]
    pub sum_t1: f64,
    #[serde(rename = "s2")]
    pub sum_t1_sq: f64,
    #[serde(rename = "sg")]
    pub sum_g_others: f64,
}

impl HistorySums {
    /// Floors `days_active_total` by `ring_len` (a record read from a file written before
    /// the counter existed).
    pub fn floored(mut self, ring_len: u32) -> Self {
        self.days_active_total = self.days_active_total.max(ring_len);
        self
    }
}

impl History {
    pub fn mean(&self) -> f64 {
        if self.n_total == 0 { 0.0 } else { self.sum_t1 / f64::from(self.n_total) }
    }

    /// Population standard deviation of `T1` over every outcome ever.
    pub fn std(&self) -> f64 {
        if self.n_total == 0 {
            return 0.0;
        }
        let m = self.mean();
        (self.sum_t1_sq / f64::from(self.n_total) - m * m).max(0.0).sqrt()
    }

    /// Days in the ring with at least one outcome (every ring entry has one).
    pub fn days_active(&self) -> u32 {
        self.days.len() as u32
    }

    /// Days in the ring with at least two outcomes and a positive mean `T1`.
    pub fn days_positive(&self) -> u32 {
        self.days.iter().filter(|d| d.is_positive()).count() as u32
    }

    /// The derived all-time statistics.
    pub fn all_time(&self) -> AllTime {
        let n = f64::from(self.n_total);
        let share = |k: u32| if self.n_total == 0 { 0.0 } else { f64::from(k) / n };
        let mean_all = self.mean();
        let std_all = self.std();
        let sharpe_all = mean_all / std_all.max(SHARPE_STD_FLOOR);
        let days_active = self.days_active();
        let ring_n: u32 = self.days.iter().map(|d| d.n).sum();
        AllTime {
            first_seen_slot: self.first_seen,
            n_total: self.n_total,
            wins_total: self.wins_total,
            win_all: share(self.wins_total),
            mean_all,
            std_all,
            sharpe_all,
            t_all: t_stat(sharpe_all, self.n_total as usize),
            p_g_ge1_all: share(self.n_g_ge1),
            p_f5_others_ge1_all: share(self.n_f5_others_ge1),
            p_followers_ge2_all: share(self.n_followers_ge2),
            g_others_mean_all: if self.n_total == 0 { 0.0 } else { self.sum_g_others / n },
            days_active,
            days_positive: self.days_positive(),
            triggers_per_active_day: if days_active == 0 { 0.0 } else { f64::from(ring_n) / f64::from(days_active) },
            days_active_total: self.days_active_total(),
            days: self.days.iter().map(DayView::from).collect(),
        }
    }
}

/// One ring day as reported.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DayView {
    pub day: String,
    pub n: u32,
    pub wins: u32,
    pub mean_t1: f64,
    pub n_f5_others_ge1: u32,
}

impl From<&Day> for DayView {
    fn from(d: &Day) -> Self {
        DayView {
            day: day_label(d.day),
            n: d.n,
            wins: d.wins,
            mean_t1: d.mean_t1(),
            n_f5_others_ge1: d.n_f5_others_ge1,
        }
    }
}

/// The all-time statistics of an entry, derived from its [`History`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AllTime {
    pub first_seen_slot: u64,
    pub n_total: u32,
    pub wins_total: u32,
    pub win_all: f64,
    pub mean_all: f64,
    pub std_all: f64,
    /// `mean_all / max(std_all, 0.02)`.
    pub sharpe_all: f64,
    /// `sharpe_all * sqrt(n_total)`.
    pub t_all: f64,
    pub p_g_ge1_all: f64,
    pub p_f5_others_ge1_all: f64,
    pub p_followers_ge2_all: f64,
    pub g_others_mean_all: f64,
    /// Days of the 30-day ring with at least one outcome.
    pub days_active: u32,
    /// Days of the ring with at least two outcomes and a positive mean `T1`.
    pub days_positive: u32,
    /// Outcomes in the ring per active day.
    pub triggers_per_active_day: f64,
    /// UTC days with an outcome over the whole life of the entry (never trimmed).
    pub days_active_total: u32,
    pub days: Vec<DayView>,
}

impl Default for AllTime {
    fn default() -> Self {
        History::default().all_time()
    }
}

/// Hours between `last_seen` and `now_slot` at 2.5 slots per second.
pub fn hours_since(now_slot: u64, last_seen: u64) -> f64 {
    now_slot.saturating_sub(last_seen) as f64 / SLOTS_PER_SECOND / 3600.0
}

/// `last_seen_utc` from the chain timestamp of the last trigger.
pub fn utc_of(ts: i64) -> Option<String> {
    if ts <= 0 {
        return None;
    }
    chrono::DateTime::from_timestamp(ts, 0).map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
}

/// Anything that can be evicted by recency and costs memory in proportion to `retained()`.
pub trait Recent {
    fn last_slot(&self) -> u64;
    /// Outcomes held by this entry.
    fn retained(&self) -> usize;
    /// Releases spare capacity (after a checkpoint reload).
    fn compact(&mut self);
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WalletAcc {
    #[serde(rename = "n")]
    pub count: u32,
    #[serde(rename = "l")]
    pub last_seen: u64,
    #[serde(rename = "o")]
    pub outcomes: Vec<WalletOutcome>,
    /// Routes of every recorded trigger (all-time, bounded).
    #[serde(rename = "r", default)]
    pub routes: RouteHist,
    /// All-time aggregates and the 30-day ring (absent in checkpoints written before them).
    #[serde(rename = "h", default)]
    pub history: History,
}

impl WalletAcc {
    /// Records an outcome; `ts` is the chain timestamp of the trigger (its UTC day).
    pub fn record(&mut self, o: WalletOutcome, route: Route, ts: i64) {
        self.count = self.count.saturating_add(1);
        self.last_seen = self.last_seen.max(o.slot);
        self.routes.add(route);
        self.history.record(Sample::of_wallet(&o, ts));
        push_capped(&mut self.outcomes, o);
    }
}

impl Recent for WalletAcc {
    fn last_slot(&self) -> u64 {
        self.last_seen
    }

    fn retained(&self) -> usize {
        self.outcomes.len()
    }

    fn compact(&mut self) {
        self.outcomes.shrink_to_fit();
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CreatorAcc {
    #[serde(rename = "n")]
    pub launches: u32,
    #[serde(rename = "l")]
    pub last_launch: u64,
    #[serde(rename = "o")]
    pub outcomes: Vec<CreatorOutcome>,
    /// Routes of every recorded launch transaction (all-time, bounded).
    #[serde(rename = "r", default)]
    pub routes: RouteHist,
    /// All-time aggregates and the 30-day ring (absent in checkpoints written before them).
    #[serde(rename = "h", default)]
    pub history: History,
}

impl CreatorAcc {
    /// Records a launch outcome; `ts` is the chain timestamp of the dev buy (its UTC day).
    pub fn record(&mut self, o: CreatorOutcome, launch_route: Route, ts: i64) {
        self.launches = self.launches.saturating_add(1);
        self.last_launch = self.last_launch.max(o.slot);
        self.routes.add(launch_route);
        self.history.record(Sample::of_creator(&o, ts));
        push_capped(&mut self.outcomes, o);
    }
}

impl Recent for CreatorAcc {
    fn last_slot(&self) -> u64 {
        self.last_launch
    }

    fn retained(&self) -> usize {
        self.outcomes.len()
    }

    fn compact(&mut self) {
        self.outcomes.shrink_to_fit();
    }
}

/// Keeps the last `MAX_OUTCOMES` items; the vector grows naturally and is sized to exactly
/// `MAX_OUTCOMES` (never the doubled 64) once it would overshoot the cap.
fn push_capped<T>(v: &mut Vec<T>, item: T) {
    if v.len() >= MAX_OUTCOMES {
        v.remove(0);
    } else if v.len() == v.capacity() && v.capacity() * 2 > MAX_OUTCOMES {
        v.reserve_exact(MAX_OUTCOMES - v.len());
    }
    v.push(item);
}

/// A capped map with least-recently-seen eviction (5% of the cap at a time), by entry count
/// and by the total number of retained outcomes. Keys in the protected set (registry
/// entries seen within the last week) are evicted only when nothing else is left.
#[derive(Clone, Debug)]
pub struct Book<T> {
    pub map: HashMap<Pubkey, T>,
    cap: usize,
    max_retained: usize,
    /// Outcomes held across the map (kept in step by `update`, `load` and eviction).
    pub retained: usize,
    pub evicted: u64,
    /// Keys shielded from eviction, refreshed from the registry at every report round.
    protected: HashSet<Pubkey>,
    /// Evictions that fell back to plain LRU because every remaining entry was protected.
    pub protected_fallbacks: u64,
    /// Which map this is, for the fallback log line.
    name: &'static str,
}

impl<T: Recent + Default> Book<T> {
    /// `name` labels the map in the eviction-fallback log line.
    pub fn named(name: &'static str, cap: usize, max_retained: usize) -> Self {
        Self {
            map: HashMap::new(),
            cap: cap.max(1),
            max_retained: max_retained.max(1),
            retained: 0,
            evicted: 0,
            protected: HashSet::new(),
            protected_fallbacks: 0,
            name,
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Replaces the protected set (the registry's active and idle entries of this role).
    pub fn set_protected(&mut self, keys: HashSet<Pubkey>) {
        self.protected = keys;
    }

    pub fn protected_len(&self) -> usize {
        self.protected.len()
    }

    /// Applies `f` to the entry, creating it first; when the map is full or the retained
    /// outcomes are at their cap, the least-recently-seen 5% are evicted beforehand.
    pub fn update(&mut self, key: Pubkey, f: impl FnOnce(&mut T)) {
        if !self.map.contains_key(&key) && self.map.len() >= self.cap {
            self.evict();
        }
        while self.retained >= self.max_retained && !self.map.is_empty() {
            self.evict();
        }
        let t = self.map.entry(key).or_default();
        let before = t.retained();
        f(t);
        let after = t.retained();
        self.retained = (self.retained + after).saturating_sub(before);
    }

    /// Applies `f` to the entry, creating it first, without the eviction checks of
    /// [`Book::update`]: the startup merge seeds registry entries this way, so seeding a few
    /// thousand entries into a map at its cap never evicts a batch of live accumulators
    /// (the next regular update evicts when the map is over its cap).
    pub fn merge(&mut self, key: Pubkey, f: impl FnOnce(&mut T)) {
        let t = self.map.entry(key).or_default();
        let before = t.retained();
        f(t);
        let after = t.retained();
        self.retained = (self.retained + after).saturating_sub(before);
    }

    /// Inserts a whole accumulator for a key not in the map when both caps leave room for
    /// it, never evicting anything (an imported checkpoint yields to the live entries);
    /// returns whether it was inserted. A key already present is left untouched.
    pub fn insert_if_room(&mut self, key: Pubkey, mut acc: T) -> bool {
        if self.map.contains_key(&key) || self.map.len() >= self.cap || self.retained + acc.retained() > self.max_retained {
            return false;
        }
        acc.compact();
        self.retained += acc.retained();
        self.map.insert(key, acc);
        true
    }

    /// Evicts the least-recently-seen entries, unprotected ones first; when every remaining
    /// entry is protected the eviction falls back to plain LRU over all of them (logged
    /// once per map, counted in `protected_fallbacks`).
    fn evict(&mut self) {
        let target = self.cap * 95 / 100;
        let n_remove = self.map.len().saturating_sub(target).max(1);
        let mut order: Vec<(u64, Pubkey)> = self
            .map
            .iter()
            .filter(|(k, _)| !self.protected.contains(k))
            .map(|(k, v)| (v.last_slot(), *k))
            .collect();
        if order.is_empty() && !self.map.is_empty() {
            if self.protected_fallbacks == 0 {
                warn!(
                    map = self.name,
                    entries = self.map.len(),
                    protected = self.protected.len(),
                    "every entry is protected by the registry; evicting by plain least-recently-seen order"
                );
            }
            self.protected_fallbacks += 1;
            order = self.map.iter().map(|(k, v)| (v.last_slot(), *k)).collect();
        }
        let n_remove = n_remove.min(order.len());
        if n_remove == 0 {
            return;
        }
        if n_remove < order.len() {
            order.select_nth_unstable(n_remove - 1);
        }
        for (_, k) in order.into_iter().take(n_remove) {
            if let Some(v) = self.map.remove(&k) {
                self.retained = self.retained.saturating_sub(v.retained());
                self.evicted += 1;
            }
        }
    }

    /// Replaces the contents (used by `--resume`).
    pub fn load(&mut self, entries: impl IntoIterator<Item = (Pubkey, T)>) {
        self.map.clear();
        self.retained = 0;
        for (k, mut v) in entries {
            v.compact();
            self.retained += v.retained();
            self.map.insert(k, v);
        }
        while (self.map.len() > self.cap || self.retained > self.max_retained) && !self.map.is_empty() {
            self.evict();
        }
    }
}

// ---------------------------------------------------------------------------------------
// weighted statistics
// ---------------------------------------------------------------------------------------

/// Exponential recency weight of an outcome observed `age` slots ago.
pub fn recency_weight(age: u64) -> f64 {
    0.5f64.powf(age as f64 / RECENCY_HALF_LIFE_SLOTS)
}

/// Recency-weighted mean of `f(item)`.
fn wmean<T>(items: &[T], w: &[f64], f: impl Fn(&T) -> f64) -> f64 {
    let (mut sw, mut sx) = (0.0, 0.0);
    for (o, &wt) in items.iter().zip(w) {
        sw += wt;
        sx += wt * f(o);
    }
    if sw > 0.0 { sx / sw } else { 0.0 }
}

/// Recency-weighted population standard deviation of `f(item)` around `mean`.
fn wstd<T>(items: &[T], w: &[f64], f: impl Fn(&T) -> f64, mean: f64) -> f64 {
    let (mut sw, mut s2) = (0.0, 0.0);
    for (o, &wt) in items.iter().zip(w) {
        let d = f(o) - mean;
        sw += wt;
        s2 += wt * d * d;
    }
    if sw > 0.0 { (s2 / sw).sqrt() } else { 0.0 }
}

/// Recency-weighted share of items with `f(item)` true.
fn wshare<T>(items: &[T], w: &[f64], f: impl Fn(&T) -> bool) -> f64 {
    let (mut sw, mut s) = (0.0, 0.0);
    for (o, &wt) in items.iter().zip(w) {
        sw += wt;
        if f(o) {
            s += wt;
        }
    }
    if sw > 0.0 { s / sw } else { 0.0 }
}

/// Plain median (mean of the two middle values for even counts, like `statistics.median`).
pub fn median(mut xs: Vec<f64>) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    xs.sort_by(f64::total_cmp);
    let n = xs.len();
    if n % 2 == 1 { xs[n / 2] } else { (xs[n / 2 - 1] + xs[n / 2]) / 2.0 }
}

/// Nearest-rank percentile (`p` in 0..=1): `p = 0.5` is the upper median.
pub fn percentile(mut xs: Vec<f64>, p: f64) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    xs.sort_by(f64::total_cmp);
    let rank = (p.clamp(0.0, 1.0) * xs.len() as f64).ceil() as usize;
    xs[rank.clamp(1, xs.len()) - 1]
}

fn distinct_mints(mints: impl Iterator<Item = u64>) -> u32 {
    let mut v: Vec<u64> = mints.collect();
    v.sort_unstable();
    v.dedup();
    v.len() as u32
}

// ---------------------------------------------------------------------------------------
// confidence
// ---------------------------------------------------------------------------------------

/// Whether an entry's edge stands on enough independent evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Confirmed,
    Provisional,
}

impl Confidence {
    /// Table label.
    pub fn label(self) -> &'static str {
        match self {
            Confidence::Confirmed => "CONF",
            Confidence::Provisional => "prov",
        }
    }

    /// JSON / CSV value.
    pub fn name(self) -> &'static str {
        match self {
            Confidence::Confirmed => "confirmed",
            Confidence::Provisional => "provisional",
        }
    }

    pub fn is_confirmed(self) -> bool {
        matches!(self, Confidence::Confirmed)
    }
}

/// `t_stat = sharpe * sqrt(n)` over the `n` retained outcomes the sharpe was computed from.
pub fn t_stat(sharpe: f64, n: usize) -> f64 {
    sharpe * (n as f64).sqrt()
}

/// Confirmed when `n >= 5`, `t_stat >= 2`, the `f5_others` median is at least 1 SOL and the
/// median of `followers_5` is at least 2: the inflow behind the wallet comes from several
/// other wallets, not from its own follow-up buys or from a single follower.
pub fn confidence(n: usize, t_stat: f64, f5_others_median: f64, followers_5_median: f64) -> Confidence {
    if n >= CONF_MIN_N && t_stat >= CONF_MIN_T && f5_others_median >= CONF_MIN_F5_OTHERS && followers_5_median >= CONF_MIN_FOLLOWERS {
        Confidence::Confirmed
    } else {
        Confidence::Provisional
    }
}

/// Route summary of an accumulator: dominant label and its share, plus the histogram.
fn route_summary(h: &RouteHist) -> (String, f64, RouteMap) {
    let (label, share) = h.dominant();
    (label, share, RouteMap(*h))
}

// ---------------------------------------------------------------------------------------
// stability, motion and the follow score
// ---------------------------------------------------------------------------------------

/// Stable: confirmed, and the all-time record holds up across days.
pub const STABLE_MIN_DAYS_ACTIVE: u32 = 2;
pub const STABLE_MIN_DAYS_POSITIVE: u32 = 2;
pub const STABLE_MIN_T_ALL: f64 = 2.5;
/// Motion: real inflow from other wallets behind the entry's buys.
pub const MOTION_MIN_G_OTHERS: f64 = 0.5;
pub const MOTION_MIN_FOLLOWERS: f64 = 2.0;
pub const MOTION_MIN_P_F5_OTHERS: f64 = 0.5;
/// Follow score: sharpe clip, weights, activity ramp and recency half-life.
pub const SCORE_SHARPE_CAP: f64 = 5.0;
pub const SCORE_W_SHARPE: f64 = 0.5;
pub const SCORE_W_G: f64 = 0.3;
pub const SCORE_W_MOTION: f64 = 0.2;
pub const SCORE_ACTIVITY_DAYS: f64 = 3.0;
pub const SCORE_RECENCY_HALF_LIFE_H: f64 = 48.0;

pub const STABLE_DEF: &str = "stable = conf confirmed AND days_active >= 2 AND days_positive >= 2 AND t_all >= 2.5 (days over the 30-day ring; a wallet that is only good today is not stable)";
pub const MOTION_DEF: &str = "motion = g_others_median >= 0.5 SOL AND followers_5_median >= 2 AND p_f5_others_ge1 >= 0.5 over the last 50 outcomes (real inflow from other wallets behind the entry's buys, what a copy landing behind it captures)";
pub const FOLLOW_SCORE_DEF: &str = "follow_score = (clip(sharpe_all, 0, 5) / 5 * 0.5 + p_g_ge1_all * 0.3 + (1 if motion else 0) * 0.2) * min(1, days_active / 3) * 0.5 ^ (hours_since_seen / 48); hours_since_seen = (current slot - last_seen_slot) / 2.5 / 3600";

/// Confirmed, active on at least two days, positive on at least two, and an all-time t
/// statistic of at least 2.5: a wallet that is only good today is not stable.
pub fn stable(conf: Confidence, days_active: u32, days_positive: u32, t_all: f64) -> bool {
    conf.is_confirmed() && days_active >= STABLE_MIN_DAYS_ACTIVE && days_positive >= STABLE_MIN_DAYS_POSITIVE && t_all >= STABLE_MIN_T_ALL
}

/// At least 0.5 SOL of median inflow from other wallets in the trigger slot, a median of two
/// followers within five slots and other-wallet inflow of at least 1 SOL half of the time.
pub fn motion(g_others_median: f64, followers_5_median: f64, p_f5_others_ge1: f64) -> bool {
    g_others_median >= MOTION_MIN_G_OTHERS && followers_5_median >= MOTION_MIN_FOLLOWERS && p_f5_others_ge1 >= MOTION_MIN_P_F5_OTHERS
}

/// The bot list's ranking key, in `[0, 1]`: the all-time sharpe (clipped to 5) at half
/// weight, `P(G >= 1)` at 0.3, motion at 0.2, scaled by the activity ramp (full at three
/// active days) and a 48-hour half-life on the time since the entry was last seen.
pub fn follow_score(sharpe_all: f64, p_g_ge1_all: f64, motion: bool, days_active: u32, hours_since_seen: f64) -> f64 {
    let base = sharpe_all.clamp(0.0, SCORE_SHARPE_CAP) / SCORE_SHARPE_CAP * SCORE_W_SHARPE
        + p_g_ge1_all.clamp(0.0, 1.0) * SCORE_W_G
        + if motion { SCORE_W_MOTION } else { 0.0 };
    let activity = (f64::from(days_active) / SCORE_ACTIVITY_DAYS).min(1.0);
    let recency = 0.5f64.powf(hours_since_seen.max(0.0) / SCORE_RECENCY_HALF_LIFE_H);
    base * activity * recency
}

// ---------------------------------------------------------------------------------------
// scores
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WalletClass {
    Strict,
    Hot,
    Cold,
    Neutral,
}

impl WalletClass {
    pub fn label(self) -> &'static str {
        match self {
            WalletClass::Strict => "STRICT",
            WalletClass::Hot => "HOT",
            WalletClass::Cold => "COLD",
            WalletClass::Neutral => "-",
        }
    }

    pub fn is_hot(self) -> bool {
        matches!(self, WalletClass::Strict | WalletClass::Hot)
    }

    /// JSON / CSV / registry value.
    pub fn name(self) -> &'static str {
        match self {
            WalletClass::Strict => "strict",
            WalletClass::Hot => "hot",
            WalletClass::Cold => "cold",
            WalletClass::Neutral => "neutral",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CreatorClass {
    Strong,
    Good,
    Bad,
    Neutral,
}

impl CreatorClass {
    pub fn label(self) -> &'static str {
        match self {
            CreatorClass::Strong => "STRONG",
            CreatorClass::Good => "GOOD",
            CreatorClass::Bad => "BAD",
            CreatorClass::Neutral => "-",
        }
    }

    pub fn is_good(self) -> bool {
        matches!(self, CreatorClass::Strong | CreatorClass::Good)
    }

    /// JSON / CSV / registry value.
    pub fn name(self) -> &'static str {
        match self {
            CreatorClass::Strong => "strong",
            CreatorClass::Good => "good",
            CreatorClass::Bad => "bad",
            CreatorClass::Neutral => "neutral",
        }
    }
}

/// Order of the class names for "best class ever": strict > hot > neutral > cold, and
/// strong > good > neutral > bad.
pub fn class_rank(name: &str) -> u8 {
    match name {
        "strict" | "strong" => 3,
        "hot" | "good" => 2,
        "neutral" => 1,
        _ => 0,
    }
}

/// The classes the follow list leaves out.
pub fn class_is_negative(name: &str) -> bool {
    matches!(name, "cold" | "bad")
}

/// Everything reported about one wallet.
#[derive(Clone, Debug, Serialize)]
pub struct WalletScore {
    pub wallet: Pubkey,
    pub class: WalletClass,
    pub conf: Confidence,
    pub listed: bool,
    pub n: u32,
    pub mints: u32,
    /// Mean profit of the one-slot flip at position 1 (SOL per 1 SOL of position).
    pub edge_pos1: f64,
    pub std_pos1: f64,
    pub sharpe: f64,
    pub t_stat: f64,
    pub win: f64,
    pub p_g_ge1: f64,
    pub f5_median: f64,
    pub hit: f64,
    pub flow: f64,
    pub curve_sol: f64,
    pub size_sol: f64,
    pub creator_sold: f64,
    pub dead: f64,
    /// Noise filters (other wallets only).
    pub followers_5: f64,
    pub followers_5_median: f64,
    pub p_followers_ge2: f64,
    pub f5_others_median: f64,
    pub g_others_median: f64,
    /// Recency-weighted share of outcomes with at least 1 SOL of other-wallet inflow.
    pub p_f5_others_ge1: f64,
    pub uniq_before: f64,
    /// Median trigger size and the 90th percentile of the curve depth (the bot's trigger).
    pub size_median: f64,
    pub curve_p90: f64,
    /// Dominant route label, its share, and the histogram.
    pub route: String,
    pub route_share: f64,
    pub routes: RouteMap,
    pub last_seen: u64,
    pub slots_since_seen: u64,
    pub hours_since_seen: f64,
    /// Chain time of the last trigger.
    pub last_seen_utc: Option<String>,
    pub stable: bool,
    pub motion: bool,
    pub follow_score: f64,
    pub all_time: AllTime,
    /// The raw all-time sums (copied into the registry; `all_time` is their derived form).
    #[serde(skip)]
    pub history: History,
}

/// Everything reported about one creator.
#[derive(Clone, Debug, Serialize)]
pub struct CreatorScore {
    pub creator: Pubkey,
    pub class: CreatorClass,
    pub conf: Confidence,
    pub listed: bool,
    pub launches: u32,
    pub mints: u32,
    /// Mean profit of the one-slot flip per fill position (index 0 = position 1).
    pub edge_by_position: [f64; CREATOR_POSITIONS],
    pub win_by_position: [f64; CREATOR_POSITIONS],
    pub edge_pos1: f64,
    pub std_pos1: f64,
    pub sharpe: f64,
    pub t_stat: f64,
    pub p_g_ge1: f64,
    pub f5_median: f64,
    pub hit: f64,
    pub reach_sol: f64,
    pub rug_rate: f64,
    pub dev_buy_sol: f64,
    pub flow: f64,
    pub creator_sold_sol: f64,
    /// Noise filters (wallets other than the creator).
    pub followers_g: f64,
    pub followers_5: f64,
    pub followers_5_median: f64,
    pub f5_others_median: f64,
    pub g_others_median: f64,
    pub p_f5_others_ge1: f64,
    /// Median dev buy (the bot's trigger description).
    pub dev_buy_median: f64,
    /// Dominant launch route label, its share, and the histogram.
    pub launch_route: String,
    pub launch_route_share: f64,
    pub launch_routes: RouteMap,
    pub last_launch: u64,
    pub slots_since_launch: u64,
    pub hours_since_seen: f64,
    /// Chain time of the last launch.
    pub last_seen_utc: Option<String>,
    pub stable: bool,
    pub motion: bool,
    pub follow_score: f64,
    pub all_time: AllTime,
    /// The raw all-time sums (copied into the registry; `all_time` is their derived form).
    #[serde(skip)]
    pub history: History,
}

/// Thresholds that the listing rule and the follow list depend on.
#[derive(Clone, Copy, Debug)]
pub struct ScoreParams {
    pub min_samples: usize,
    /// Listing additionally requires a median of this many `followers_5`.
    pub min_followers: u32,
    /// Keep only confirmed entries in the ranked list and the CSV.
    pub confirmed_only: bool,
    /// Entries written into the follow list after ranking (`--follow-top`; 0 = all).
    pub follow_top: usize,
}

impl ScoreParams {
    pub fn new(min_samples: usize) -> Self {
        Self {
            min_samples,
            min_followers: 0,
            confirmed_only: false,
            follow_top: 0,
        }
    }

    pub fn from_cli(cli: &crate::config::Cli) -> Self {
        Self {
            min_followers: cli.min_followers,
            confirmed_only: cli.confirmed_only,
            follow_top: cli.follow_top,
            ..Self::new(cli.min_samples)
        }
    }
}

pub fn score_wallet(key: Pubkey, acc: &WalletAcc, now_slot: u64, p: ScoreParams) -> WalletScore {
    let w: Vec<f64> = acc
        .outcomes
        .iter()
        .map(|o| recency_weight(now_slot.saturating_sub(o.slot)))
        .collect();
    let os = acc.outcomes.as_slice();
    let edge = wmean(os, &w, |o| f64::from(o.t1));
    let std = wstd(os, &w, |o| f64::from(o.t1), edge);
    let sharpe = edge / std.max(SHARPE_STD_FLOOR);
    let t = t_stat(sharpe, os.len());
    let n = acc.count;
    let mints = distinct_mints(os.iter().map(|o| o.mint));
    let f5_median = median(os.iter().map(|o| f64::from(o.f5)).collect());
    let hit = wshare(os, &w, |o| f64::from(o.px5) >= HIT_PX);
    let class = if n >= 3 && mints >= 2 && f5_median >= 1.5 && hit >= 0.6 {
        WalletClass::Strict
    } else if n >= 2 && mints >= 2 && f5_median >= 1.0 && hit >= 0.5 {
        WalletClass::Hot
    } else if n >= 2 && f5_median < 0.5 {
        WalletClass::Cold
    } else {
        WalletClass::Neutral
    };
    let followers_5_median = median(os.iter().map(|o| f64::from(o.followers_5)).collect());
    let f5_others_median = median(os.iter().map(|o| f64::from(o.f5_others)).collect());
    let g_others_median = median(os.iter().map(|o| f64::from(o.g_others)).collect());
    let p_f5_others_ge1 = wshare(os, &w, |o| o.f5_others >= 1.0);
    let conf = confidence(os.len(), t, f5_others_median, followers_5_median);
    let (route, route_share, routes) = route_summary(&acc.routes);
    let all_time = acc.history.all_time();
    let hours_since_seen = hours_since(now_slot, acc.last_seen);
    let stable = stable(conf, all_time.days_active, all_time.days_positive, all_time.t_all);
    let motion = motion(g_others_median, followers_5_median, p_f5_others_ge1);
    let follow_score = follow_score(all_time.sharpe_all, all_time.p_g_ge1_all, motion, all_time.days_active, hours_since_seen);
    WalletScore {
        wallet: key,
        class,
        conf,
        listed: (n as usize) >= p.min_samples && mints >= 2 && followers_5_median >= f64::from(p.min_followers),
        n,
        mints,
        edge_pos1: edge,
        std_pos1: std,
        sharpe,
        t_stat: t,
        win: wshare(os, &w, |o| o.t1 > 0.0),
        p_g_ge1: wshare(os, &w, |o| o.g >= 1.0),
        f5_median,
        hit,
        flow: wmean(os, &w, |o| f64::from(o.flow)),
        curve_sol: wmean(os, &w, |o| f64::from(o.curve_sol)),
        size_sol: wmean(os, &w, |o| f64::from(o.size_sol)),
        creator_sold: wshare(os, &w, |o| o.creator_sold),
        dead: wshare(os, &w, |o| o.dead),
        followers_5: wmean(os, &w, |o| f64::from(o.followers_5)),
        followers_5_median,
        p_followers_ge2: wshare(os, &w, |o| o.followers_5 >= 2),
        f5_others_median,
        g_others_median,
        p_f5_others_ge1,
        uniq_before: wmean(os, &w, |o| f64::from(o.uniq_before)),
        size_median: median(os.iter().map(|o| f64::from(o.size_sol)).collect()),
        curve_p90: percentile(os.iter().map(|o| f64::from(o.curve_sol)).collect(), 0.9),
        route,
        route_share,
        routes,
        last_seen: acc.last_seen,
        slots_since_seen: now_slot.saturating_sub(acc.last_seen),
        hours_since_seen,
        last_seen_utc: utc_of(acc.history.last_ts),
        stable,
        motion,
        follow_score,
        all_time,
        history: acc.history.clone(),
    }
}

pub fn score_creator(key: Pubkey, acc: &CreatorAcc, now_slot: u64, p: ScoreParams) -> CreatorScore {
    let w: Vec<f64> = acc
        .outcomes
        .iter()
        .map(|o| recency_weight(now_slot.saturating_sub(o.slot)))
        .collect();
    let os = acc.outcomes.as_slice();
    let mut edge_by_position = [0.0; CREATOR_POSITIONS];
    let mut win_by_position = [0.0; CREATOR_POSITIONS];
    for k in 0..CREATOR_POSITIONS {
        edge_by_position[k] = wmean(os, &w, |o| f64::from(o.t1[k]));
        win_by_position[k] = wshare(os, &w, |o| o.t1[k] > 0.0);
    }
    let edge = edge_by_position[0];
    let std = wstd(os, &w, |o| f64::from(o.t1[0]), edge);
    let sharpe = edge / std.max(SHARPE_STD_FLOOR);
    let t = t_stat(sharpe, os.len());
    let launches = acc.launches;
    let mints = distinct_mints(os.iter().map(|o| o.mint));
    let f5_median = median(os.iter().map(|o| f64::from(o.f5)).collect());
    let p_g_ge1 = wshare(os, &w, |o| o.g >= 1.0);
    let rug_rate = wshare(os, &w, |o| o.rugged);
    let class = if launches >= 1 && f5_median >= 1.0 {
        if launches >= 2 && p_g_ge1 >= 0.8 && rug_rate <= 0.4 {
            CreatorClass::Strong
        } else {
            CreatorClass::Good
        }
    } else if launches >= 1 && f5_median < 0.5 {
        CreatorClass::Bad
    } else {
        CreatorClass::Neutral
    };
    let followers_5_median = median(os.iter().map(|o| f64::from(o.followers_5)).collect());
    let f5_others_median = median(os.iter().map(|o| f64::from(o.f5_others)).collect());
    let g_others_median = median(os.iter().map(|o| f64::from(o.g_others)).collect());
    let p_f5_others_ge1 = wshare(os, &w, |o| o.f5_others >= 1.0);
    let conf = confidence(os.len(), t, f5_others_median, followers_5_median);
    let (launch_route, launch_route_share, launch_routes) = route_summary(&acc.routes);
    let all_time = acc.history.all_time();
    let hours_since_seen = hours_since(now_slot, acc.last_launch);
    let stable = stable(conf, all_time.days_active, all_time.days_positive, all_time.t_all);
    let motion = motion(g_others_median, followers_5_median, p_f5_others_ge1);
    let follow_score = follow_score(all_time.sharpe_all, all_time.p_g_ge1_all, motion, all_time.days_active, hours_since_seen);
    CreatorScore {
        creator: key,
        class,
        conf,
        listed: (launches as usize) >= p.min_samples && mints >= 2 && followers_5_median >= f64::from(p.min_followers),
        launches,
        mints,
        edge_by_position,
        win_by_position,
        edge_pos1: edge,
        std_pos1: std,
        sharpe,
        t_stat: t,
        p_g_ge1,
        f5_median,
        hit: wshare(os, &w, |o| f64::from(o.px5) >= HIT_PX),
        reach_sol: wmean(os, &w, |o| f64::from(o.reach_sol)),
        rug_rate,
        dev_buy_sol: wmean(os, &w, |o| f64::from(o.dev_buy_sol)),
        flow: wmean(os, &w, |o| f64::from(o.flow)),
        creator_sold_sol: wmean(os, &w, |o| f64::from(o.creator_sold_sol)),
        followers_g: wmean(os, &w, |o| f64::from(o.followers_g)),
        followers_5: wmean(os, &w, |o| f64::from(o.followers_5)),
        followers_5_median,
        f5_others_median,
        g_others_median,
        p_f5_others_ge1,
        dev_buy_median: median(os.iter().map(|o| f64::from(o.dev_buy_sol)).collect()),
        launch_route,
        launch_route_share,
        launch_routes,
        last_launch: acc.last_launch,
        slots_since_launch: now_slot.saturating_sub(acc.last_launch),
        hours_since_seen,
        last_seen_utc: utc_of(acc.history.last_ts),
        stable,
        motion,
        follow_score,
        all_time,
        history: acc.history.clone(),
    }
}

/// Sharpe descending, edge descending, then key for determinism.
pub fn rank_order(a_sharpe: f64, a_edge: f64, a_key: &Pubkey, b_sharpe: f64, b_edge: f64, b_key: &Pubkey) -> Ordering {
    b_sharpe
        .total_cmp(&a_sharpe)
        .then_with(|| b_edge.total_cmp(&a_edge))
        .then_with(|| a_key.cmp(b_key))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn wo(slot: u64, mint: u64, f5: f32, g: f32, px5: f32, t1: f32) -> WalletOutcome {
        WalletOutcome {
            slot,
            mint,
            f5,
            g,
            px5,
            t1,
            flow: t1,
            curve_sol: 5.0,
            size_sol: 1.0,
            creator_sold: false,
            dead: false,
            g_others: g,
            f5_others: f5,
            followers_g: 1,
            followers_5: 3,
            uniq_before: 1,
        }
    }

    fn axiom() -> Route {
        Route::known(Pubkey::from_base58("FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9").unwrap())
    }

    /// The memory figures in `config.rs` and the README (64 B and 88 B per outcome, 88 B of
    /// history scalars per entry, about 385 MB at the caps) rest on these layouts; a field
    /// added later must update them.
    #[test]
    fn outcome_sizes_match_the_documented_budget() {
        assert_eq!(std::mem::size_of::<History>(), 88);
        assert_eq!(std::mem::size_of::<Day>(), 20);
        assert_eq!(std::mem::size_of::<WalletOutcome>(), 64);
        assert_eq!(std::mem::size_of::<CreatorOutcome>(), 88);
        let rows = crate::config::MAX_WALLET_OUTCOMES_TOTAL * std::mem::size_of::<WalletOutcome>()
            + crate::config::MAX_CREATOR_OUTCOMES_TOTAL * std::mem::size_of::<CreatorOutcome>();
        assert_eq!(rows, 280_000_000);
    }

    #[test]
    fn median_and_weights() {
        assert_eq!(median(vec![3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(vec![4.0, 1.0, 2.0, 3.0]), 2.5);
        assert_eq!(median(vec![]), 0.0);
        assert!((recency_weight(0) - 1.0).abs() < 1e-12);
        assert!((recency_weight(216_000) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn wallet_classes_and_listing() {
        let p = ScoreParams::new(3);
        let mut acc = WalletAcc::default();
        acc.record(wo(100, 1, 2.0, 1.5, 1.2, 0.10), axiom(), 0);
        let s = score_wallet(Pubkey([1; 32]), &acc, 200, p);
        assert_eq!(s.class, WalletClass::Neutral);
        assert!(!s.listed);
        acc.record(wo(150, 2, 1.2, 0.2, 1.15, 0.05), axiom(), 0);
        let s = score_wallet(Pubkey([1; 32]), &acc, 200, p);
        assert_eq!(s.class, WalletClass::Hot, "2 triggers, 2 mints, median 1.6, hit 1.0");
        assert!(!s.listed, "needs 3 samples");
        // two outcomes 50 slots apart: recency weights differ by 0.5^(50/216000), so ~0.5
        assert!((s.p_g_ge1 - 0.5).abs() < 1e-3, "{}", s.p_g_ge1);
        acc.record(wo(180, 3, 1.6, 3.0, 1.3, 0.20), Route::UNKNOWN, 0);
        let s = score_wallet(Pubkey([1; 32]), &acc, 200, p);
        assert_eq!(s.class, WalletClass::Strict);
        assert!(s.listed);
        assert!(s.sharpe > 0.0 && s.edge_pos1 > 0.05);
        assert!((s.win - 1.0).abs() < 1e-9);
        assert_eq!(s.route, "axiom");
        assert!((s.route_share - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(s.conf, Confidence::Provisional, "3 outcomes only");
        assert!((s.t_stat - s.sharpe * 3f64.sqrt()).abs() < 1e-12);
        assert!((s.followers_5 - 3.0).abs() < 1e-9 && (s.p_followers_ge2 - 1.0).abs() < 1e-9);
        assert!((s.f5_others_median - 1.6).abs() < 1e-6);
        // --min-followers above the median unlists it
        let strict = ScoreParams { min_followers: 4, ..p };
        assert!(!score_wallet(Pubkey([1; 32]), &acc, 200, strict).listed);
        // a cold wallet
        let mut cold = WalletAcc::default();
        cold.record(wo(1, 1, 0.1, 0.0, 0.9, -0.02), Route::UNKNOWN, 0);
        cold.record(wo(2, 1, 0.2, 0.0, 0.9, -0.02), Route::UNKNOWN, 0);
        let s = score_wallet(Pubkey([2; 32]), &cold, 10, p);
        assert_eq!(s.class, WalletClass::Cold);
        assert_eq!(s.mints, 1);
        assert!(!s.listed);
        assert!(s.sharpe < 0.0, "negative edge with a floored std");
        assert_eq!(s.route, "unknown");
    }

    #[test]
    fn confidence_rule() {
        assert_eq!(confidence(5, 2.0, 1.0, 2.0), Confidence::Confirmed);
        assert_eq!(confidence(4, 9.0, 5.0, 5.0), Confidence::Provisional, "n < 5");
        assert_eq!(confidence(5, 1.99, 5.0, 5.0), Confidence::Provisional, "t < 2");
        assert_eq!(confidence(5, 9.0, 0.99, 5.0), Confidence::Provisional, "own inflow only");
        assert_eq!(confidence(5, 9.0, 5.0, 1.0), Confidence::Provisional, "a single follower");
        assert!((t_stat(0.5, 16) - 2.0).abs() < 1e-12);
        assert_eq!(Confidence::Confirmed.label(), "CONF");
        assert_eq!(Confidence::Provisional.name(), "provisional");
        assert_eq!(serde_json::to_string(&Confidence::Confirmed).unwrap(), "\"confirmed\"");
        // through the scorer: six consistent outcomes with several followers each
        let p = ScoreParams::new(3);
        let mut acc = WalletAcc::default();
        for i in 0..6u64 {
            acc.record(wo(10 * i, i, 2.0, 1.5, 1.2, 0.10 + 0.001 * i as f32), axiom(), 0);
        }
        let s = score_wallet(Pubkey([1; 32]), &acc, 100, p);
        assert!(s.t_stat >= 2.0, "{}", s.t_stat);
        assert_eq!(s.conf, Confidence::Confirmed);
        // the same edge driven by the wallet's own follow-up buys stays provisional
        let mut own = WalletAcc::default();
        for i in 0..6u64 {
            let o = WalletOutcome {
                f5_others: 0.2,
                followers_5: 1,
                ..wo(10 * i, i, 2.0, 1.5, 1.2, 0.10 + 0.001 * i as f32)
            };
            own.record(o, axiom(), 0);
        }
        let s = score_wallet(Pubkey([1; 32]), &own, 100, p);
        assert!(s.t_stat >= 2.0);
        assert_eq!(s.conf, Confidence::Provisional);
        assert!(s.listed, "listing does not depend on confidence");
    }

    fn co(slot: u64, mint: u64, f5: f32, g: f32, rug: bool) -> CreatorOutcome {
        CreatorOutcome {
            slot,
            mint,
            dev_buy_sol: 2.0,
            f5,
            g,
            px5: 1.2,
            reach_sol: 6.0,
            rugged: rug,
            creator_sold_sol: 1.0,
            t1: [0.3, 0.2, 0.1, 0.05, 0.0, -0.01],
            flow: 0.3,
            f5_others: f5,
            followers_g: 2,
            followers_5: 4,
            g_others: g,
        }
    }

    #[test]
    fn creator_classes() {
        let p = ScoreParams::new(3);
        let direct = Route::known(Pubkey::from_base58("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P").unwrap());
        let mut acc = CreatorAcc::default();
        acc.record(co(10, 1, 3.0, 4.0, false), direct, 0);
        let s = score_creator(Pubkey([3; 32]), &acc, 100, p);
        assert_eq!(s.class, CreatorClass::Good);
        acc.record(co(50, 2, 2.0, 2.0, false), direct, 0);
        let s = score_creator(Pubkey([3; 32]), &acc, 100, p);
        assert_eq!(s.class, CreatorClass::Strong);
        assert!(!s.listed);
        acc.record(co(90, 3, 1.5, 0.0, true), Route::UNKNOWN, 0);
        let s = score_creator(Pubkey([3; 32]), &acc, 100, p);
        assert_eq!(s.class, CreatorClass::Good, "P(G>=1) fell to 2/3");
        assert!(s.listed);
        assert!((s.edge_by_position[0] - 0.3).abs() < 1e-6);
        assert!((s.win_by_position[4]).abs() < 1e-9);
        assert_eq!(s.launch_route, "direct");
        assert!((s.launch_route_share - 2.0 / 3.0).abs() < 1e-9);
        assert!((s.followers_g - 2.0).abs() < 1e-9 && (s.followers_5 - 4.0).abs() < 1e-9);
        assert!((s.f5_others_median - 2.0).abs() < 1e-9);
        assert_eq!(s.conf, Confidence::Provisional);
        let mut bad = CreatorAcc::default();
        bad.record(co(10, 1, 0.1, 0.0, true), direct, 0);
        assert_eq!(score_creator(Pubkey([4; 32]), &bad, 100, p).class, CreatorClass::Bad);
    }

    fn key(i: u64) -> Pubkey {
        let mut key = [0u8; 32];
        key[..8].copy_from_slice(&i.to_le_bytes());
        Pubkey(key)
    }

    #[test]
    fn book_evicts_least_recently_seen() {
        let mut book: Book<WalletAcc> = Book::named("test", 1000, 1_000_000);
        for i in 0..1000u64 {
            book.update(key(i), |a| a.last_seen = i);
        }
        assert_eq!(book.len(), 1000);
        let mut newest = [9u8; 32];
        newest[0] = 1;
        book.update(Pubkey(newest), |a| a.last_seen = 5000);
        assert_eq!(book.len(), 951, "5% evicted before the insert");
        assert!(book.evicted >= 50);
        assert!(!book.map.contains_key(&key(0)));
        assert!(book.map.contains_key(&Pubkey(newest)));
    }

    #[test]
    fn book_caps_the_total_retained_outcomes() {
        let mut book: Book<WalletAcc> = Book::named("test", 1000, 100);
        for i in 0..40u64 {
            for j in 0..3 {
                book.update(key(i), |a| a.record(wo(i * 10 + j, j, 1.0, 1.0, 1.0, 0.1), Route::UNKNOWN, 0));
            }
        }
        assert!(book.retained <= 100, "retained {}", book.retained);
        assert_eq!(book.retained, book.map.values().map(|a| a.outcomes.len()).sum::<usize>());
        assert!(book.evicted > 0);
        assert!(!book.map.contains_key(&key(0)), "the least recently seen wallet went first");
        assert!(book.map.contains_key(&key(39)));
        // reloading keeps the counter consistent and enforces the cap
        let entries: Vec<(Pubkey, WalletAcc)> = book.map.iter().map(|(k, v)| (*k, v.clone())).collect();
        let mut again: Book<WalletAcc> = Book::named("test", 1000, 30);
        again.load(entries);
        assert!(again.retained <= 30);
        assert_eq!(again.retained, again.map.values().map(|a| a.outcomes.len()).sum::<usize>());
    }

    #[test]
    fn outcomes_serialise_as_positional_rows() {
        let o = WalletOutcome {
            flow: -0.02,
            ..wo(443_300_000, 77, 1.25, 0.5, 1.1, 0.03)
        };
        let text = serde_json::to_string(&o).unwrap();
        assert_eq!(text, "[443300000,77,1.25,0.5,1.1,0.03,-0.02,5.0,1.0,false,false,0.5,1.25,1,3,1]");
        let back: WalletOutcome = serde_json::from_str(&text).unwrap();
        assert_eq!(back.slot, o.slot);
        assert_eq!(back.mint, o.mint);
        assert_eq!(back.flow, o.flow);
        assert!(!back.dead);
        assert_eq!(back.followers_5, 3);
        assert_eq!(back.uniq_before, 1);
        let c = CreatorOutcome {
            rugged: true,
            ..co(1, 2, 3.0, 4.0, true)
        };
        let text = serde_json::to_string(&c).unwrap();
        assert_eq!(text, "[1,2,2.0,3.0,4.0,1.2,6.0,true,1.0,[0.3,0.2,0.1,0.05,0.0,-0.01],0.3,3.0,2,4,4.0]");
        let back: CreatorOutcome = serde_json::from_str(&text).unwrap();
        assert!(back.rugged && back.t1[5] == -0.01 && back.followers_5 == 4 && back.g_others == 4.0);
        // a 14-element row from before g_others existed reads back with g_others = g
        let old: CreatorOutcome = serde_json::from_str("[1,2,2.0,3.0,4.0,1.2,6.0,true,1.0,[0.3,0.2,0.1,0.05,0.0,-0.01],0.3,3.0,2,4]").unwrap();
        assert_eq!(old.g_others, 4.0);
        assert_eq!(old.followers_5, 4);
        assert!(serde_json::from_str::<CreatorOutcome>("[1,2,2.0,3.0,4.0,1.2,6.0,true,1.0,[0.3,0.2,0.1,0.05,0.0,-0.01],0.3,3.0,2]").is_err(), "13 elements");
        // an accumulator without the history block (older checkpoint) loads with an empty one
        let acc_old: WalletAcc = serde_json::from_str(r#"{"n":1,"l":5,"o":[],"r":[[0,1,0,0,0,0,0,0,0,0,0,0],0,"11111111111111111111111111111111",0]}"#).unwrap();
        assert_eq!(acc_old.history, History::default());
        // the old named-field layout is not a row, and a version-2 row (11 fields) is refused
        assert!(serde_json::from_str::<WalletOutcome>(r#"{"s":1,"m":2}"#).is_err());
        assert!(serde_json::from_str::<WalletOutcome>("[443300000,77,1.25,0.5,1.1,0.03,-0.02,5.0,1.0,false,false]").is_err());
        // the accumulator carries its route histogram under "r"
        let mut acc = WalletAcc::default();
        acc.record(o, axiom(), 0);
        let text = serde_json::to_string(&acc).unwrap();
        assert!(text.contains("\"r\":[[0,1,"), "{text}");
        let back: WalletAcc = serde_json::from_str(&text).unwrap();
        assert_eq!(back.routes, acc.routes);
    }

    #[test]
    fn outcome_vectors_never_exceed_the_cap_capacity() {
        let mut acc = WalletAcc::default();
        for i in 0..(MAX_OUTCOMES as u64 + 20) {
            acc.record(wo(i, i, 1.0, 1.0, 1.0, 0.1), Route::UNKNOWN, 0);
        }
        assert_eq!(acc.outcomes.len(), MAX_OUTCOMES);
        assert_eq!(acc.outcomes.capacity(), MAX_OUTCOMES);
        assert_eq!(acc.count, MAX_OUTCOMES as u32 + 20);
        assert_eq!(acc.outcomes[0].slot, 20, "the oldest outcomes were dropped");
        // the history kept every one of them
        assert_eq!(acc.history.n_total, MAX_OUTCOMES as u32 + 20);
        assert_eq!(acc.history.first_seen, 0);
    }

    /// 2026-09-08T00:00:00Z as a unix timestamp and as a day number.
    const DAY_TS: i64 = 1_788_825_600;
    const DAY_NO: u32 = 20_704;

    #[test]
    fn history_aggregates_and_daily_ring_roll_over_at_utc_midnight() {
        assert_eq!(utc_day(DAY_TS), DAY_NO);
        assert_eq!(day_label(DAY_NO), "2026-09-08");
        assert_eq!(utc_of(DAY_TS).as_deref(), Some("2026-09-08T00:00:00Z"));
        assert_eq!(utc_of(0), None);
        let mut acc = WalletAcc::default();
        // three outcomes late on day 0, two right after midnight, one the day after
        let ts = [DAY_TS + 86_000, DAY_TS + 86_300, DAY_TS + 86_399, DAY_TS + 86_400, DAY_TS + 86_401, DAY_TS + 2 * 86_400 + 5];
        let t1 = [0.10f32, -0.02, 0.05, 0.20, 0.10, -0.03];
        for (i, (&ts, &t1)) in ts.iter().zip(&t1).enumerate() {
            let o = WalletOutcome {
                g_others: 0.7,
                f5_others: if i % 2 == 0 { 1.5 } else { 0.5 },
                ..wo(1000 + i as u64 * 10, i as u64, 2.0, if i < 4 { 1.5 } else { 0.5 }, 1.2, t1)
            };
            acc.record(o, axiom(), ts);
        }
        let h = &acc.history;
        assert_eq!(h.n_total, 6);
        assert_eq!(h.wins_total, 4);
        assert_eq!(h.first_seen, 1000);
        assert_eq!(h.last_ts, DAY_TS + 2 * 86_400 + 5);
        assert_eq!(h.n_g_ge1, 4);
        assert_eq!(h.n_f5_others_ge1, 3);
        assert_eq!(h.n_followers_ge2, 6);
        assert!((h.sum_g_others - 4.2).abs() < 1e-6, "{}", h.sum_g_others);
        let sum: f64 = t1.iter().map(|&x| f64::from(x)).sum();
        assert!((h.sum_t1 - sum).abs() < 1e-9);
        assert_eq!(h.days.len(), 3, "the ring rolled over at midnight twice");
        assert_eq!(h.days.iter().map(|d| d.day).collect::<Vec<_>>(), [DAY_NO, DAY_NO + 1, DAY_NO + 2]);
        assert_eq!(h.days.iter().map(|d| d.n).collect::<Vec<_>>(), [3, 2, 1]);
        assert_eq!(h.days[0].wins, 2);
        assert_eq!(h.days[1].n_f5_others_ge1, 1);
        assert!(h.days[0].is_positive() && h.days[1].is_positive() && !h.days[2].is_positive(), "one outcome is never a positive day");
        assert_eq!(h.days.capacity(), h.days.len(), "no spare capacity");
        let a = h.all_time();
        assert_eq!(a.days_active, 3);
        assert_eq!(a.days_positive, 2);
        assert!((a.triggers_per_active_day - 2.0).abs() < 1e-9);
        assert!((a.mean_all - sum / 6.0).abs() < 1e-9);
        let var = t1.iter().map(|&x| (f64::from(x) - a.mean_all).powi(2)).sum::<f64>() / 6.0;
        assert!((a.std_all - var.sqrt()).abs() < 1e-9);
        assert!((a.sharpe_all - a.mean_all / a.std_all.max(SHARPE_STD_FLOOR)).abs() < 1e-12);
        assert!((a.t_all - a.sharpe_all * 6f64.sqrt()).abs() < 1e-12);
        assert!((a.win_all - 4.0 / 6.0).abs() < 1e-12);
        assert!((a.p_g_ge1_all - 4.0 / 6.0).abs() < 1e-12);
        assert!((a.p_f5_others_ge1_all - 0.5).abs() < 1e-12);
        assert!((a.p_followers_ge2_all - 1.0).abs() < 1e-12);
        assert_eq!(a.days[0].day, "2026-09-08");
        assert!((a.days[1].mean_t1 - 0.15).abs() < 1e-6);
        // the ring keeps HISTORY_DAYS calendar days: a day 30 days later drops the first
        let mut late = acc.clone();
        late.record(wo(2000, 9, 1.0, 1.0, 1.0, 0.1), axiom(), DAY_TS + 31 * 86_400);
        assert_eq!(late.history.days.iter().map(|d| d.day).collect::<Vec<_>>(), [DAY_NO + 2, DAY_NO + 31]);
        assert_eq!(late.history.n_total, 7, "the all-time counters keep everything");
        // an outcome dated before the window updates the sums but not the ring
        late.record(wo(2001, 9, 1.0, 1.0, 1.0, 0.1), axiom(), DAY_TS - 5 * 86_400);
        assert_eq!(late.history.days.len(), 2);
        assert_eq!(late.history.n_total, 8);
        // never more than HISTORY_DAYS entries
        let mut daily = WalletAcc::default();
        for d in 0..(HISTORY_DAYS as i64 + 10) {
            daily.record(wo(d as u64, 1, 1.0, 1.0, 1.0, 0.1), axiom(), DAY_TS + d * 86_400);
        }
        assert_eq!(daily.history.days.len(), HISTORY_DAYS);
        assert_eq!(daily.history.days[0].day, DAY_NO + 10);
        assert_eq!(daily.history.days_active_total(), HISTORY_DAYS as u32 + 10, "the lifetime counter outlives the ring");
        // checkpoint round trip of the history
        let text = serde_json::to_string(&daily).unwrap();
        assert!(text.contains("\"h\":{\"fs\":0,"), "{text}");
        assert!(text.contains("\"da\":40,"), "{text}");
        let back: WalletAcc = serde_json::from_str(&text).unwrap();
        assert_eq!(back.history, daily.history);
        // a timestamp of 0 falls back to the wall clock
        let today = utc_day(0);
        assert!(today >= DAY_NO);
        // creators feed the same history from position 1
        let mut c = CreatorAcc::default();
        c.record(co(10, 1, 3.0, 4.0, false), Route::UNKNOWN, DAY_TS);
        assert_eq!(c.history.n_total, 1);
        assert!((c.history.sum_t1 - 0.3).abs() < 1e-6);
        assert!((c.history.sum_g_others - 4.0).abs() < 1e-6);
    }

    /// `days_active_total` opens with the first outcome, steps at every UTC midnight that
    /// brings an outcome, ignores further outcomes of a day already open, and is floored
    /// by the ring for a history written before the counter existed.
    #[test]
    fn days_active_total_increments_across_utc_day_boundaries() {
        let mut acc = WalletAcc::default();
        assert_eq!(acc.history.days_active_total(), 0);
        acc.record(wo(1, 1, 1.0, 1.0, 1.0, 0.1), axiom(), DAY_TS + 86_000);
        acc.record(wo(2, 1, 1.0, 1.0, 1.0, 0.1), axiom(), DAY_TS + 86_399);
        assert_eq!(acc.history.days_active_total, 1, "two outcomes on one day");
        acc.record(wo(3, 1, 1.0, 1.0, 1.0, 0.1), axiom(), DAY_TS + 86_400);
        assert_eq!(acc.history.days_active_total, 2, "the first second of the next UTC day opened a bucket");
        acc.record(wo(4, 1, 1.0, 1.0, 1.0, 0.1), axiom(), DAY_TS + 86_401);
        assert_eq!(acc.history.days_active_total, 2);
        // a day older than the ring window counts nothing (no bucket opens)
        acc.record(wo(5, 1, 1.0, 1.0, 1.0, 0.1), axiom(), DAY_TS - 40 * 86_400);
        assert_eq!(acc.history.days_active_total, 2);
        assert_eq!(acc.history.all_time().days_active_total, 2);
        let sums = acc.history.sums();
        assert_eq!((sums.days_active_total, sums.n_total, sums.first_seen), (2, 5, 1));
        let back = History::from_sums(sums);
        assert!(back.days.is_empty());
        assert_eq!(back.n_total, 5);
        assert_eq!(back.sums(), sums, "sums round-trip through a ring-less history");
        assert!((back.sum_t1 - acc.history.sum_t1).abs() < 1e-12);
        assert_eq!(std::mem::size_of::<HistorySums>(), 64);
        // a sums record read from a file with a short key set: the ring floors the counter
        let old: HistorySums = serde_json::from_str(r#"{"fs":9,"nt":4,"d":[[1,1,1,0.1,1]]}"#).unwrap();
        assert_eq!((old.first_seen, old.n_total, old.days_active_total), (9, 4, 0));
        assert_eq!(old.floored(1).days_active_total, 1);
        // an older record without the counter: floored by its ring at read time
        let mut old = acc.history.clone();
        old.days_active_total = 0;
        assert_eq!(old.days_active_total(), 2);
        let text = serde_json::to_string(&old).unwrap().replace("\"da\":0,", "");
        let back: History = serde_json::from_str(&text).unwrap();
        assert_eq!(back.days_active_total, 0);
        assert_eq!(back.days_active_total(), 2);
        assert_eq!(back.all_time().days_active_total, 2);
    }

    #[test]
    fn stable_and_motion_rules() {
        let (c, p) = (Confidence::Confirmed, Confidence::Provisional);
        assert!(stable(c, 2, 2, 2.5));
        assert!(!stable(p, 5, 5, 9.0), "never without confirmation");
        assert!(!stable(c, 1, 1, 9.0), "a wallet that is only good today is not stable");
        assert!(!stable(c, 3, 1, 9.0), "positive on one day only");
        assert!(!stable(c, 3, 3, 2.49), "t_all below 2.5");
        assert!(motion(0.5, 2.0, 0.5));
        assert!(!motion(0.49, 5.0, 1.0), "inflow below 0.5 SOL");
        assert!(!motion(5.0, 1.0, 1.0), "a single follower");
        assert!(!motion(5.0, 5.0, 0.49), "other-wallet inflow too rare");
        // through the scorer: six confirmed outcomes on one day are not stable; spread over
        // three days with two positive days they are
        let mut acc = WalletAcc::default();
        for i in 0..6u64 {
            acc.record(wo(10 * i, i, 2.0, 1.5, 1.2, 0.10 + 0.001 * i as f32), axiom(), DAY_TS + i as i64);
        }
        let s = score_wallet(Pubkey([1; 32]), &acc, 100, ScoreParams::new(3));
        assert_eq!(s.conf, Confidence::Confirmed);
        assert!(s.all_time.t_all >= 2.5, "{}", s.all_time.t_all);
        assert!(!s.stable, "one active day");
        assert!(s.motion, "g_others 1.5, followers 3, f5_others 2.0 on every outcome");
        assert_eq!(s.all_time.days_active, 1);
        let mut spread = WalletAcc::default();
        for i in 0..6u64 {
            spread.record(wo(10 * i, i, 2.0, 1.5, 1.2, 0.10 + 0.001 * i as f32), axiom(), DAY_TS + (i as i64 / 2) * 86_400);
        }
        let s = score_wallet(Pubkey([1; 32]), &spread, 50, ScoreParams::new(3));
        assert_eq!(s.all_time.days_active, 3);
        assert_eq!(s.all_time.days_positive, 3);
        assert!(s.stable);
        assert!(s.follow_score > 0.0);
        // the same wallet whose inflow is its own: no motion, and a lower score
        let mut own = WalletAcc::default();
        for i in 0..6u64 {
            let o = WalletOutcome {
                g_others: 0.1,
                ..wo(10 * i, i, 2.0, 1.5, 1.2, 0.10 + 0.001 * i as f32)
            };
            own.record(o, axiom(), DAY_TS + (i as i64 / 2) * 86_400);
        }
        let t = score_wallet(Pubkey([1; 32]), &own, 50, ScoreParams::new(3));
        assert!(!t.motion);
        assert_eq!(s.hours_since_seen, 0.0, "scored at the slot of the last trigger");
        assert!((s.follow_score - t.follow_score - SCORE_W_MOTION).abs() < 1e-9, "motion is worth exactly 0.2 at full activity and zero age");
    }

    #[test]
    fn follow_score_formula() {
        // full marks: sharpe >= 5, P(G >= 1) = 1, motion, three active days, seen now
        assert!((follow_score(5.0, 1.0, true, 3, 0.0) - 1.0).abs() < 1e-12);
        assert!((follow_score(9.0, 1.0, true, 30, 0.0) - 1.0).abs() < 1e-12, "sharpe clipped at 5");
        assert!((follow_score(2.5, 0.5, false, 3, 0.0) - (0.25 + 0.15)).abs() < 1e-12);
        assert!((follow_score(2.5, 0.5, true, 1, 0.0) - (0.25 + 0.15 + 0.2) / 3.0).abs() < 1e-12, "one active day = a third");
        assert!((follow_score(5.0, 1.0, true, 3, 48.0) - 0.5).abs() < 1e-12, "48 h halves it");
        assert!((follow_score(5.0, 1.0, true, 3, 96.0) - 0.25).abs() < 1e-12);
        assert!((follow_score(-3.0, 1.0, true, 3, 0.0) - 0.5).abs() < 1e-12, "a negative sharpe counts as zero");
        assert_eq!(follow_score(5.0, 1.0, true, 0, 0.0), 0.0, "no active day, no score");
        assert!((hours_since(9_000 + 100, 100) - 1.0).abs() < 1e-12, "9,000 slots = 1 h at 2.5 slots/s");
        assert_eq!(hours_since(5, 10), 0.0);
        assert!(FOLLOW_SCORE_DEF.contains("0.5 ^ (hours_since_seen / 48)"));
        assert_eq!(percentile(vec![3.0, 1.0, 2.0, 4.0, 5.0], 0.9), 5.0);
        assert_eq!(percentile(vec![3.0, 1.0, 2.0, 4.0, 5.0], 0.5), 3.0);
        assert_eq!(percentile(vec![], 0.9), 0.0);
        assert_eq!(class_rank("strict"), 3);
        assert!(class_rank("hot") > class_rank("neutral") && class_rank("neutral") > class_rank("cold"));
        assert!(class_is_negative("bad") && class_is_negative("cold") && !class_is_negative("hot"));
        assert_eq!(WalletClass::Hot.name(), "hot");
        assert_eq!(CreatorClass::Strong.name(), "strong");
    }

    #[test]
    fn protected_entries_survive_eviction_until_nothing_else_is_left() {
        let mut book: Book<WalletAcc> = Book::named("wallets", 1000, 1_000_000);
        for i in 0..1000u64 {
            book.update(key(i), |a| a.last_seen = i);
        }
        // the 30 oldest entries are protected: the eviction skips them
        let protected: HashSet<Pubkey> = (0..30u64).map(key).collect();
        book.set_protected(protected.clone());
        assert_eq!(book.protected_len(), 30);
        book.update(key(5000), |a| a.last_seen = 5000);
        assert_eq!(book.len(), 951);
        assert!(protected.iter().all(|k| book.map.contains_key(k)), "protected entries kept");
        assert!(!book.map.contains_key(&key(30)), "the oldest unprotected entry went first");
        assert_eq!(book.protected_fallbacks, 0);
        // back at the cap with every entry protected: the next insert falls back to plain
        // LRU (counted, logged once) and the oldest protected entry goes
        for i in 0..49u64 {
            book.update(key(20_000 + i), |a| a.last_seen = 20_000 + i);
        }
        assert_eq!(book.len(), 1000);
        let all: HashSet<Pubkey> = book.map.keys().copied().collect();
        book.set_protected(all);
        book.update(key(30_000), |a| a.last_seen = 30_000);
        assert_eq!(book.protected_fallbacks, 1);
        assert_eq!(book.len(), 951);
        assert!(!book.map.contains_key(&key(0)), "plain LRU evicted the oldest protected entry");
        assert!(book.map.contains_key(&key(30_000)));
        // a second fallback is counted but no longer logged (the counter is the switch)
        for i in 0..49u64 {
            book.update(key(40_000 + i), |a| a.last_seen = 40_000 + i);
        }
        let all: HashSet<Pubkey> = book.map.keys().copied().collect();
        book.set_protected(all);
        book.update(key(50_000), |a| a.last_seen = 50_000);
        assert_eq!(book.protected_fallbacks, 2);
    }

    /// The startup merge's insert path: a new key on a book at its cap evicts nothing
    /// (the next regular insert does), and the retained count stays in step.
    #[test]
    fn merge_inserts_without_evicting() {
        let mut book: Book<WalletAcc> = Book::named("wallets", 100, 1_000_000);
        for i in 0..100u64 {
            book.update(key(i), |a| a.last_seen = i);
        }
        let evicted = book.evicted;
        book.merge(key(7_000), |a| {
            a.history.n_total = 9;
            a.last_seen = 7_000;
        });
        assert_eq!(book.len(), 101);
        assert_eq!(book.evicted, evicted, "nothing evicted");
        assert_eq!(book.map.get(&key(7_000)).unwrap().history.n_total, 9);
        book.merge(key(7_000), |a| a.outcomes.push(WalletOutcome::from(WalletRow(1, 1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, false, false, 0.0, 0.0, 0, 0, 0))));
        assert_eq!(book.retained, 1, "retained outcomes are counted through merge too");
        book.update(key(8_000), |a| a.last_seen = 8_000);
        assert_eq!(book.len(), 96, "the regular insert brought the map back under its cap");
        assert!(book.map.contains_key(&key(7_000)) && book.map.contains_key(&key(8_000)));
    }
}
