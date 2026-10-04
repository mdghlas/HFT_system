//! The drift alarm and its decode kit (`docs/DECISIONS.md` 49(a), 50(e), 45; `bot/SPEC.md` §11's
//! "detector discards" row).
//!
//! **What it watches.** Discards per terminal per hour above a declared baseline, and `no_pump_ix`
//! per hour — which today runs at 18/h with **no alarm at all** and is the only counter that can
//! see a terminal going dark by moving its venue program into a lookup table
//! (`bot/facts/lookup_tables.md:96-98`, residual risk 1).
//!
//! **What it must NOT watch.** The raw discard rate.  Decision 50(e) measured the same terminal's
//! new block going from **22% to 70%** of its pump-curve instructions within one hour (and back to
//! 16% half an hour later, `bot/BUILD_LOG.md`), so a rate alarm calibrated on a morning baseline
//! cries wolf all day.  The watch is therefore on the **named** counters only — `non_sol_quote`
//! (`DiscardReason::NonWsolQuote`) and `unknown` (`DiscardReason::Unknown`) by default — and the
//! aggregate is refused by construction: `DriftWatch::watched` rejects any reason that is not in
//! the configured named set, and there is no "total" key.
//!
//! **The test** (SPEC §11, unchanged): with `n` decoded instructions for that terminal in the hour
//! and a baseline share `b`, alarm when
//! `share > b + z·sqrt(b·(1−b)/n) + 1/n` at `n ≥ min_n` (defaults `z = 3`, `min_n = 50`).
//! The `1/n` term is what keeps a single extra discard on a small hour from firing.
//!
//! **The decode kit** (decision 49(a)).  When it fires the bot writes the kit ITSELF: the
//! undecodable transactions' signatures and raw bytes, their resolved account lists, and the
//! matching `TradeEvent`s the backbone delivers one slot later.  That is exactly the input a
//! re-decode needs and is precisely what had to be assembled BY HAND for Padre and Axiom on
//! 2026-09-19.  One file per (terminal, hour), bounded in size and in count.
//!
//! The samples are collected in a bounded ring as they arrive and flushed when the alarm fires —
//! an alarm is about transactions that already happened, so a ring that only starts on the alarm
//! would capture the wrong hour.
//!
//! **The floor** (review 2026-10-03, `docs/review_2026-10-03/padre_drift/REPORT.md` §8c).  The
//! hourly test needs `min_n` attributed instructions in a CLOSED hour and measures a rise against
//! a baseline, so it stayed silent through the Padre outage of 2026-10-03 — 0 triggers and 48
//! `layout_drift` discards over eight runs of 3–20 minutes — and it cannot see a terminal that was
//! already broken when its baseline was taken.  The floor is absolute and does not wait for the
//! hour: once a terminal has `floor_min_discards` discards of the two reasons that mean "a trade
//! the decoder could not read" (`layout_drift`, `unknown`) in the run, and it DECODED less than
//! `floor_decode_share` of its trades (`triggers / (triggers + those discards)`), one level-3
//! alarm is raised for that terminal, at most once an hour, with the same decode kit.  A healthy
//! terminal sits far above it: Padre decoded 3,837 of 4,536 (85%) and Axiom 8,281 of 9,872 (84%)
//! over the 26.7 shadow hours of 2026-09-20/21.  The hourly alarm is unchanged.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The reasons the alarm is allowed to watch — NAMED counters only (decision 50(e)).  These are
/// the `snake_case` serde spellings of `DiscardReason`.
pub const DEFAULT_WATCHED: [&str; 2] = ["unknown", "non_wsol_quote"];

/// `no_pump_ix` today: 3 per 600 s = 18/hour, with no alarm (`lookup_tables.md:96-98`).
pub const NO_PUMP_IX_BASELINE_PER_HOUR: f64 = 18.0;

/// Alarm level for a drift alarm on the metrics socket (SPEC §9.1: 4 = the operator must look).
pub const DRIFT_ALARM_LEVEL: u8 = 4;
/// The floor alarm's level (SPEC §9.1: 3 = worth a look).  Lower than the hourly alarm's: it says
/// "this terminal is mostly not being decoded", not "a measured rise against the baseline".
pub const FLOOR_ALARM_LEVEL: u8 = 3;
/// The floor alarm's code on the metrics socket.
pub const FLOOR_CODE: &str = "decode_floor";
/// The discard reasons that mean "a trade of this terminal the decoder could not read" — the
/// `snake_case` serde spellings of `DiscardReason::LayoutDrift` and `::Unknown`.  Every other
/// reason is a classification (a non-SOL quote, a router, a percentage sell) or a fetch problem
/// (the ALT misses), never an outage of the decoder.
pub const FLOOR_REASONS: [&str; 2] = ["layout_drift", "unknown"];
fn d_level() -> u8 {
    DRIFT_ALARM_LEVEL
}
fn d_floor_min() -> u64 {
    10
}
fn d_floor_share() -> f64 {
    0.5
}

/// What the kit is for, written into the file so whoever opens it in six weeks knows.
pub const KIT_NOTE: &str = "DECISIONS 49(a): signatures + raw bytes + resolved account lists + the backbone's own events — the input a re-decode needs, and exactly what had to be assembled BY HAND for Padre and Axiom on 2026-09-19. The operator re-derives the layout and stands that terminal down meanwhile (DECISIONS 41, 45) — the bot does NOT stop trading it on the alarm alone; a default-size late entry is NOT the repair (49(b): the missing field is the SIDE, and the end-of-slot fill is -0.0037 per SOL at a 0.30 win rate).";

fn d_z() -> f64 {
    3.0
}
fn d_min_n() -> u64 {
    50
}
fn d_max_kits() -> usize {
    32
}
fn d_max_kit_tx() -> usize {
    50
}
fn d_max_kit_bytes() -> usize {
    1 << 20
}
fn d_watched() -> Vec<String> {
    DEFAULT_WATCHED.iter().map(|s| s.to_string()).collect()
}
fn d_no_pump_ix() -> f64 {
    NO_PUMP_IX_BASELINE_PER_HOUR
}
fn d_true() -> bool {
    true
}

/// The alarm's configuration (config key `drift`).  **No baseline is typed into code**: the
/// `baselines` map is the run's configuration, seeded from SPEC §11's re-measured table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriftCfg {
    #[serde(default = "d_true")]
    pub enabled: bool,
    /// `"<terminal>/<reason>"` → the baseline SHARE of that terminal's decoded instructions.
    /// SPEC §11, re-measured 2026-09-19 after the Padre / Axiom re-decodes.
    #[serde(default)]
    pub baselines: BTreeMap<String, f64>,
    /// the named reasons the alarm may watch; anything else is refused (decision 50(e))
    #[serde(default = "d_watched")]
    pub watched: Vec<String>,
    #[serde(default = "d_z")]
    pub z: f64,
    #[serde(default = "d_min_n")]
    pub min_n: u64,
    /// `no_pump_ix` per hour above which the alarm fires (the counter that sees a terminal going
    /// dark by moving its venue into a table)
    #[serde(default = "d_no_pump_ix")]
    pub no_pump_ix_baseline_per_hour: f64,
    #[serde(default = "d_max_kits")]
    pub max_kits: usize,
    #[serde(default = "d_max_kit_tx")]
    pub max_kit_tx: usize,
    #[serde(default = "d_max_kit_bytes")]
    pub max_kit_bytes: usize,
    /// the floor: `layout_drift` + `unknown` discards of one terminal in the RUN before the floor
    /// is judged at all (0 = the floor is off)
    #[serde(default = "d_floor_min")]
    pub floor_min_discards: u64,
    /// the floor: the share of its trades a terminal must DECODE — `triggers / (triggers +
    /// layout_drift + unknown)` — below which the alarm is raised
    #[serde(default = "d_floor_share")]
    pub floor_decode_share: f64,
}

impl Default for DriftCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            baselines: BTreeMap::new(),
            watched: d_watched(),
            z: d_z(),
            min_n: d_min_n(),
            no_pump_ix_baseline_per_hour: d_no_pump_ix(),
            max_kits: d_max_kits(),
            max_kit_tx: d_max_kit_tx(),
            max_kit_bytes: d_max_kit_bytes(),
            floor_min_discards: d_floor_min(),
            floor_decode_share: d_floor_share(),
        }
    }
}

/// SPEC §11's threshold, as a function so it is testable on its own:
/// `b + z·sqrt(b·(1−b)/n) + 1/n`.  Returns `None` when `n` is below the floor.
pub fn threshold(baseline: f64, n: u64, z: f64, min_n: u64) -> Option<f64> {
    if n < min_n || n == 0 {
        return None;
    }
    let b = baseline.clamp(0.0, 1.0);
    let nf = n as f64;
    Some(b + z * (b * (1.0 - b) / nf).sqrt() + 1.0 / nf)
}

/// One transaction the decoder could not read, kept for the kit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitSample {
    pub sig: String,
    pub slot: u64,
    pub txi: u32,
    pub terminal: String,
    pub reason: String,
    pub envelope: String,
    /// the raw wire bytes, base64 — a re-decode starts here
    pub wire_b64: String,
    /// the account list AS THE BOT RESOLVED IT: static keys, then the ALT-loaded addresses the
    /// cache named (`?` where it could not).  This is the half that had to be reconstructed by
    /// hand for Padre.
    pub accounts: Vec<String>,
    /// the lookups the message cites, so a re-decode knows which tables to fetch
    pub tables: Vec<String>,
    /// the `TradeEvent`s / `CreateEvent`s the backbone delivered for the same transaction — the
    /// ground truth a re-derived layout is checked against (decision 45 did exactly this)
    pub events: Vec<serde_json::Value>,
}

/// The file one alarm writes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecodeKit {
    pub ev: String,
    pub terminal: String,
    pub hour: String,
    pub reason: String,
    pub n_decoded: u64,
    pub n_reason: u64,
    pub share: f64,
    pub baseline: f64,
    pub threshold: f64,
    pub samples: Vec<KitSample>,
    /// THIS kit's own samples, trimmed from the front to fit `max_kit_bytes`
    pub samples_dropped: u64,
    /// the run's total ring overflow across every (terminal, reason) — context, not this kit's
    #[serde(default)]
    pub ring_dropped_run: u64,
    pub note: String,
}

/// One alarm the watcher raised.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriftAlarm {
    pub code: String,
    pub terminal: String,
    pub hour: String,
    pub reason: String,
    pub n: u64,
    pub k: u64,
    pub share: f64,
    pub baseline: f64,
    pub threshold: f64,
    pub kit_path: Option<String>,
    /// the level it goes out at on the metrics socket: 4 the hourly alarms, 3 the floor
    #[serde(default = "d_level")]
    pub level: u8,
}

impl DriftAlarm {
    pub fn text(&self) -> String {
        if self.code == FLOOR_CODE {
            // the floor: `n` trades of the terminal in the run, `k` of them undecodable, `share`
            // the decoded share, `threshold` the floor
            return format!(
                "{} decoded {} of {} trades in this run — {} discarded as layout_drift / unknown, mostly {}; decoded share {:.3}, floor {:.3} (hour {}) — the decoder does not read this terminal's current layout; re-decode it and stand that terminal down meanwhile (DECISIONS 41, 45; this alarm does NOT stop trading by itself){}",
                self.terminal,
                self.n - self.k,
                self.n,
                self.k,
                self.reason,
                self.share,
                self.threshold,
                self.hour,
                match &self.kit_path {
                    Some(p) => format!("; decode kit → {p}"),
                    None => String::new(),
                }
            );
        }
        format!(
            // The alarm STATES what it measured and what it asks for; it does not assert a state
            // the bot has entered.  Nothing here gates trading — decision 45 has the operator
            // re-decode and stand the terminal down, and the baselines this fires on come from one
            // hour and are not yet stable enough to stop a terminal automatically (SPEC §11
            // "detector discards": re-measure them per terminal per hour on the 24-hour run).
            "{} discards on {} rose to {:.3} of {} decoded instructions in hour {} (baseline {:.3}, threshold {:.3}) — the layout may have changed; re-decode it and stand that terminal down meanwhile (DECISIONS 41, 45; this alarm does NOT stop trading by itself){}",
            self.reason,
            self.terminal,
            self.share,
            self.n,
            self.hour,
            self.baseline,
            self.threshold,
            match &self.kit_path {
                Some(p) => format!("; decode kit → {p}"),
                None => String::new(),
            }
        )
    }
}

/// One (terminal, reason) whose closed hour crossed its threshold.
#[derive(Debug, Clone)]
struct Fired {
    terminal: String,
    reason: String,
    n: u64,
    k: u64,
    share: f64,
    baseline: f64,
    threshold: f64,
}

/// What one terminal did over the whole RUN, for the floor: trades decoded, and the two kinds of
/// discard that mean a trade was there and could not be read.
#[derive(Debug, Default)]
struct RunCounts {
    triggers: u64,
    layout_drift: u64,
    unknown: u64,
}

#[derive(Debug, Default)]
struct HourCounts {
    /// every instruction attributed to this terminal in the hour (triggers + discards + ignores +
    /// duplicates) — the denominator SPEC §11 names
    decoded: u64,
    by_reason: BTreeMap<String, u64>,
}

/// The watcher.  One per run, fed from the ingest pipeline.
#[derive(Debug)]
pub struct DriftWatch {
    pub cfg: DriftCfg,
    dir: PathBuf,
    hour: String,
    per_terminal: BTreeMap<String, HourCounts>,
    no_pump_ix_hour: u64,
    /// samples waiting for an alarm, per (terminal, reason), bounded
    ring: BTreeMap<(String, String), VecDeque<KitSample>>,
    fired: HashSet<(String, String, String)>,
    /// alarms the caller has not taken yet
    pending: Vec<DriftAlarm>,
    /// the floor: per terminal, the run's counts — never reset at the hour
    run: BTreeMap<String, RunCounts>,
    /// the floor: per terminal, the hour its alarm was last raised in (once per terminal per hour)
    floor_fired: BTreeMap<String, String>,
    /// decode kits of floor alarms, serialised and waiting for the caller's writer thread
    /// (`take_kits`): the floor fires in the middle of the stream, never at an hour's end
    kit_jobs: Vec<(PathBuf, Vec<u8>)>,
    pub alarms: Vec<DriftAlarm>,
    pub floor_alarms: u64,
    pub kits_written: u64,
    pub kits_suppressed: u64,
    pub samples_dropped: u64,
}

impl DriftWatch {
    pub fn new(cfg: DriftCfg, dir: &Path) -> DriftWatch {
        DriftWatch {
            cfg,
            dir: dir.to_path_buf(),
            hour: String::new(),
            per_terminal: BTreeMap::new(),
            no_pump_ix_hour: 0,
            ring: BTreeMap::new(),
            fired: HashSet::new(),
            pending: Vec::new(),
            run: BTreeMap::new(),
            floor_fired: BTreeMap::new(),
            kit_jobs: Vec::new(),
            alarms: Vec::new(),
            floor_alarms: 0,
            kits_written: 0,
            kits_suppressed: 0,
            samples_dropped: 0,
        }
    }

    /// Is this reason one the alarm is allowed to watch?  Decision 50(e): the named counters only,
    /// never the raw rate — so an unnamed reason (and the aggregate, which has no key at all) can
    /// never fire.
    pub fn watched(&self, reason: &str) -> bool {
        self.cfg.watched.iter().any(|w| w == reason)
    }

    /// A new hour has started: the one that just ended is **closed** and evaluated.
    ///
    /// The test is SPEC §11's, and §11 says the **hourly** share.  Evaluating a partial hour
    /// instead would make the alarm depend on the ORDER events arrive in — a burst of one reason at
    /// the top of an hour reads as a 100% share at `n = min_n` and fires on a terminal that ends
    /// the hour exactly at its baseline.  That is the same "cries wolf" failure decision 50(e)
    /// warns about, in a different disguise, so the hour is closed first.  Cost: the alarm is
    /// hour-lagged, up to 60 minutes behind a layout change.  It is still the counter that caught
    /// Padre, and the terminal's discards are visible on every minute's status line meanwhile.
    fn roll(&mut self, hour: &str) {
        if self.hour == hour {
            return;
        }
        if !self.hour.is_empty() {
            self.close_hour();
        }
        self.hour = hour.to_string();
        self.per_terminal.clear();
        self.no_pump_ix_hour = 0;
        self.ring.clear();
    }

    /// Evaluates the hour now in `self.hour` and queues whatever fired.  Called when the hour
    /// rolls, and once at the end of the run (`finish`).
    fn close_hour(&mut self) {
        if !self.cfg.enabled || self.hour.is_empty() {
            return;
        }
        let watched: Vec<String> = self.cfg.watched.clone();
        let hour = self.hour.clone();
        let mut fire: Vec<Fired> = Vec::new();
        for (terminal, counts) in &self.per_terminal {
            for reason in &watched {
                let k = *counts.by_reason.get(reason).unwrap_or(&0);
                if k == 0 {
                    continue;
                }
                let n = counts.decoded;
                let baseline = *self.cfg.baselines.get(&format!("{terminal}/{reason}")).unwrap_or(&0.0);
                let Some(th) = threshold(baseline, n, self.cfg.z, self.cfg.min_n) else { continue };
                let share = k as f64 / n as f64;
                if share > th {
                    fire.push(Fired { terminal: terminal.clone(), reason: reason.clone(), n, k, share, baseline, threshold: th });
                }
            }
        }
        for f in fire {
            if !self.fired.insert((f.terminal.clone(), f.reason.clone(), hour.clone())) {
                continue;
            }
            let kit_path = self.write_kit(&f);
            let a = DriftAlarm {
                code: "detector_drift".into(),
                terminal: f.terminal,
                hour: hour.clone(),
                reason: f.reason,
                n: f.n,
                k: f.k,
                share: f.share,
                baseline: f.baseline,
                threshold: f.threshold,
                kit_path: kit_path.map(|p| p.display().to_string()),
                level: DRIFT_ALARM_LEVEL,
            };
            self.alarms.push(a.clone());
            self.pending.push(a);
        }
        // `no_pump_ix` has no terminal: it is exactly the counter that sees a terminal going dark
        // by moving its venue program into a table (`lookup_tables.md:96-98`, residual risk 1),
        // and until now it had no alarm at all.
        let k = self.no_pump_ix_hour;
        let b = self.cfg.no_pump_ix_baseline_per_hour;
        let th = b + self.cfg.z * b.sqrt();
        if b > 0.0 && (k as f64) > th && self.fired.insert(("-".into(), "no_pump_ix".into(), hour.clone())) {
            let a = DriftAlarm {
                code: "no_pump_ix_drift".into(),
                terminal: "-".into(),
                hour,
                reason: "no_pump_ix".into(),
                n: k,
                k,
                share: k as f64,
                baseline: b,
                threshold: th,
                kit_path: None,
                level: DRIFT_ALARM_LEVEL,
            };
            self.alarms.push(a.clone());
            self.pending.push(a);
        }
    }

    /// The run ends: the open hour is closed and evaluated like any other.
    pub fn finish(&mut self) {
        self.close_hour();
        self.hour.clear();
    }

    /// Every alarm raised since the last call (the caller logs them and puts them on the socket).
    pub fn take_alarms(&mut self) -> Vec<DriftAlarm> {
        std::mem::take(&mut self.pending)
    }

    /// One instruction attributed to a terminal: the denominator of every share.
    pub fn note_decoded(&mut self, hour: &str, terminal: &str) {
        self.roll(hour);
        self.per_terminal.entry(terminal.to_string()).or_default().decoded += 1;
    }

    /// One TRIGGER of a terminal — a trade the decoder read: the hour's denominator, as
    /// `note_decoded`, and the numerator of the floor's decoded share.  (A duplicate or an ignore
    /// is attributed with `note_decoded` only: neither is a decode of a trade.)
    pub fn note_trigger(&mut self, hour: &str, terminal: &str) {
        self.note_decoded(hour, terminal);
        match self.run.get_mut(terminal) {
            Some(r) => r.triggers += 1,
            None => {
                self.run.insert(terminal.to_string(), RunCounts { triggers: 1, ..RunCounts::default() });
            }
        }
    }

    /// The decode kits of floor alarms raised since the last call, as `(path, bytes)`: the caller
    /// hands them to its writer thread (`ingest::Pipeline::drain_drift`), so the file write is
    /// never on the thread that decides.
    pub fn take_kits(&mut self) -> Vec<(PathBuf, Vec<u8>)> {
        std::mem::take(&mut self.kit_jobs)
    }

    /// The floor (module doc).  Called on a `layout_drift` / `unknown` discard, after it was
    /// counted: a few integer compares unless it fires, and it fires at most once per terminal
    /// per hour.
    fn check_floor(&mut self, terminal: &str) {
        let min = self.cfg.floor_min_discards;
        if !self.cfg.enabled || min == 0 {
            return;
        }
        let Some(r) = self.run.get(terminal) else { return };
        let undecoded = r.layout_drift + r.unknown;
        if undecoded < min {
            return;
        }
        let n = r.triggers + undecoded;
        let share = r.triggers as f64 / n as f64;
        if share >= self.cfg.floor_decode_share {
            return;
        }
        if self.floor_fired.get(terminal).is_some_and(|h| *h == self.hour) {
            return;
        }
        // the reason that names the alarm: the larger of the two
        let reason = if r.unknown > r.layout_drift { "unknown" } else { "layout_drift" };
        let f = Fired { terminal: terminal.to_string(), reason: reason.to_string(), n, k: undecoded, share, baseline: self.cfg.floor_decode_share, threshold: self.cfg.floor_decode_share };
        self.floor_fired.insert(f.terminal.clone(), self.hour.clone());
        let kit_path = self.queue_floor_kit(&f);
        let a = DriftAlarm {
            code: FLOOR_CODE.into(),
            terminal: f.terminal,
            hour: self.hour.clone(),
            reason: f.reason,
            n,
            k: undecoded,
            share,
            baseline: f.baseline,
            threshold: f.threshold,
            kit_path: kit_path.map(|p| p.display().to_string()),
            level: FLOOR_ALARM_LEVEL,
        };
        self.floor_alarms += 1;
        self.alarms.push(a.clone());
        self.pending.push(a);
    }

    /// The floor's decode kit: the hourly kit's contents — this hour's samples of BOTH reasons,
    /// oldest first — serialised here and queued for the caller's writer thread.  Bounded by the
    /// same `max_kits`, `max_kit_tx` (per reason) and `max_kit_bytes`.
    fn queue_floor_kit(&mut self, f: &Fired) -> Option<PathBuf> {
        if self.kits_written as usize >= self.cfg.max_kits {
            self.kits_suppressed += 1;
            return None;
        }
        let mut samples: Vec<KitSample> = Vec::new();
        for reason in FLOOR_REASONS {
            if let Some(r) = self.ring.get(&(f.terminal.clone(), reason.to_string())) {
                samples.extend(r.iter().cloned());
            }
        }
        samples.sort_by_key(|s| (s.slot, s.txi));
        let kit = self.kit_of(f, samples);
        let path = self.kit_path(&f.terminal, "floor");
        let bytes = serde_json::to_vec_pretty(&kit).ok()?;
        self.kit_jobs.push((path.clone(), bytes));
        self.kits_written += 1;
        Some(path)
    }

    /// One `no_pump_ix`: a listed-wallet frame with no pump instruction found at all.
    pub fn note_no_pump_ix(&mut self, hour: &str) {
        self.roll(hour);
        self.no_pump_ix_hour += 1;
    }

    /// One discard, with the sample the kit would need.  The sample goes into a bounded ring
    /// whether or not anything ever fires — an alarm is about transactions that already happened,
    /// so a ring that started only on the alarm would capture the wrong hour.
    pub fn note_discard(&mut self, hour: &str, terminal: &str, reason: &str, sample: Option<KitSample>) {
        self.roll(hour);
        {
            let e = self.per_terminal.entry(terminal.to_string()).or_default();
            e.decoded += 1;
            *e.by_reason.entry(reason.to_string()).or_insert(0) += 1;
        }
        let floor_reason = FLOOR_REASONS.contains(&reason);
        // only the samples of a reason that can FIRE are kept — a watched one (the hourly alarm,
        // decision 50(e)) or one of the floor's two: any other can never raise an alarm, so its
        // bytes would be memory spent on a kit that is never written
        if let (Some(s), true) = (sample, self.watched(reason) || floor_reason) {
            let key = (terminal.to_string(), reason.to_string());
            let ring = self.ring.entry(key).or_default();
            if ring.len() >= self.cfg.max_kit_tx {
                ring.pop_front();
                self.samples_dropped += 1;
            }
            ring.push_back(s);
        }
        if floor_reason {
            if !self.run.contains_key(terminal) {
                self.run.insert(terminal.to_string(), RunCounts::default());
            }
            if let Some(r) = self.run.get_mut(terminal) {
                if reason == "unknown" {
                    r.unknown += 1;
                } else {
                    r.layout_drift += 1;
                }
            }
            self.check_floor(terminal);
        }
    }

    /// Writes the kit for one (terminal, hour).  Bounded: `max_kits` files per run, `max_kit_tx`
    /// transactions and `max_kit_bytes` bytes per file.
    fn write_kit(&mut self, f: &Fired) -> Option<PathBuf> {
        let (terminal, reason) = (f.terminal.as_str(), f.reason.as_str());
        if self.kits_written as usize >= self.cfg.max_kits {
            self.kits_suppressed += 1;
            return None;
        }
        let samples: Vec<KitSample> = self.ring.get(&(terminal.to_string(), reason.to_string())).map(|r| r.iter().cloned().collect()).unwrap_or_default();
        let kit = self.kit_of(f, samples);
        if std::fs::create_dir_all(&self.dir).is_err() {
            return None;
        }
        let path = self.kit_path(terminal, reason);
        let text = serde_json::to_string_pretty(&kit).ok()?;
        std::fs::write(&path, text).ok()?;
        self.kits_written += 1;
        Some(path)
    }

    /// `decode_kit_<terminal>_<tag>_<hour>.json` under the kit directory: `tag` is the reason of
    /// an hourly alarm, `floor` for the floor's.
    fn kit_path(&self, terminal: &str, tag: &str) -> PathBuf {
        let safe: String = terminal.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let hour_safe: String = self.hour.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        self.dir.join(format!("decode_kit_{safe}_{tag}_{hour_safe}.json"))
    }

    /// The kit of one alarm from its samples, trimmed to `max_kit_bytes`.
    fn kit_of(&self, f: &Fired, mut samples: Vec<KitSample>) -> DecodeKit {
        let mut dropped = 0u64;
        // trim from the FRONT (oldest) until the file fits: the transactions nearest the alarm are
        // the ones that show what changed
        while samples.len() > 1 {
            let bytes = serde_json::to_vec(&samples).map(|v| v.len()).unwrap_or(0);
            if bytes <= self.cfg.max_kit_bytes {
                break;
            }
            samples.remove(0);
            dropped += 1;
        }
        DecodeKit {
            ev: "decode_kit".into(),
            terminal: f.terminal.clone(),
            hour: self.hour.clone(),
            reason: f.reason.clone(),
            n_decoded: f.n,
            n_reason: f.k,
            share: f.share,
            baseline: f.baseline,
            threshold: f.threshold,
            samples,
            // THIS file's own trimming only.  `self.samples_dropped` is every ring's overflow
            // across the run, so adding it here reported a kit as having lost transactions it
            // never held — the reader of a kit needs to know what was trimmed out of THIS kit
            samples_dropped: dropped,
            ring_dropped_run: self.samples_dropped,
            note: KIT_NOTE.to_string(),
        }
    }

    /// For the status line and `counters.json`.
    pub fn hour_share(&self, terminal: &str, reason: &str) -> Option<(u64, u64)> {
        let e = self.per_terminal.get(terminal)?;
        Some((*e.by_reason.get(reason).unwrap_or(&0), e.decoded))
    }
}

#[cfg(test)]
#[path = "drift_tests.rs"]
mod tests;
