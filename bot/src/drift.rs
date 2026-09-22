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
}

impl DriftAlarm {
    pub fn text(&self) -> String {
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
    pub alarms: Vec<DriftAlarm>,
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
            alarms: Vec::new(),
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
        // only a WATCHED reason's samples are kept: an unwatched one can never fire, so keeping
        // its bytes would be memory spent on a kit that is never written (decision 50(e))
        if let (Some(s), true) = (sample, self.watched(reason)) {
            let key = (terminal.to_string(), reason.to_string());
            let ring = self.ring.entry(key).or_default();
            if ring.len() >= self.cfg.max_kit_tx {
                ring.pop_front();
                self.samples_dropped += 1;
            }
            ring.push_back(s);
        }
    }

    /// Writes the kit for one (terminal, hour).  Bounded: `max_kits` files per run, `max_kit_tx`
    /// transactions and `max_kit_bytes` bytes per file.
    fn write_kit(&mut self, f: &Fired) -> Option<PathBuf> {
        let (terminal, reason, n, k, share, baseline, th) = (f.terminal.as_str(), f.reason.as_str(), f.n, f.k, f.share, f.baseline, f.threshold);
        if self.kits_written as usize >= self.cfg.max_kits {
            self.kits_suppressed += 1;
            return None;
        }
        let mut samples: Vec<KitSample> = self.ring.get(&(terminal.to_string(), reason.to_string())).map(|r| r.iter().cloned().collect()).unwrap_or_default();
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
        let kit = DecodeKit {
            ev: "decode_kit".into(),
            terminal: terminal.to_string(),
            hour: self.hour.clone(),
            reason: reason.to_string(),
            n_decoded: n,
            n_reason: k,
            share,
            baseline,
            threshold: th,
            samples,
            // THIS file's own trimming only.  `self.samples_dropped` is every ring's overflow
            // across the run, so adding it here reported a kit as having lost transactions it
            // never held — the reader of a kit needs to know what was trimmed out of THIS kit
            samples_dropped: dropped,
            ring_dropped_run: self.samples_dropped,
            note: KIT_NOTE.to_string(),
        };
        if std::fs::create_dir_all(&self.dir).is_err() {
            return None;
        }
        let safe: String = terminal.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let hour_safe: String = self.hour.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let path = self.dir.join(format!("decode_kit_{safe}_{reason}_{hour_safe}.json"));
        let text = serde_json::to_string_pretty(&kit).ok()?;
        std::fs::write(&path, text).ok()?;
        self.kits_written += 1;
        Some(path)
    }

    /// For the status line and `counters.json`.
    pub fn hour_share(&self, terminal: &str, reason: &str) -> Option<(u64, u64)> {
        let e = self.per_terminal.get(terminal)?;
        Some((*e.by_reason.get(reason).unwrap_or(&0), e.decoded))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> DriftCfg {
        let mut c = DriftCfg { min_n: 50, z: 3.0, ..Default::default() };
        // SPEC §11's re-measured baselines: Axiom non_sol_quote 203 of 332, unknown 10 of 332
        c.baselines.insert("axiom/non_wsol_quote".into(), 203.0 / 332.0);
        c.baselines.insert("axiom/unknown".into(), 10.0 / 332.0);
        c.baselines.insert("padre/unknown".into(), 82.0 / 379.0);
        c
    }

    fn sample(sig: &str) -> KitSample {
        KitSample {
            sig: sig.into(),
            slot: 448_357_640,
            txi: 12,
            terminal: "axiom".into(),
            reason: "unknown".into(),
            envelope: "V1".into(),
            wire_b64: "AAEC".into(),
            accounts: vec!["11111111111111111111111111111111".into()],
            tables: vec![],
            events: vec![serde_json::json!({"trade": {"is_buy": true}})],
        }
    }

    #[test]
    fn threshold_arithmetic_is_spec_11() {
        // b + z·sqrt(b(1−b)/n) + 1/n
        let t = threshold(0.2, 100, 3.0, 50).expect("n ≥ min_n");
        let want = 0.2 + 3.0 * (0.2 * 0.8 / 100.0f64).sqrt() + 0.01;
        assert!((t - want).abs() < 1e-12, "{t} vs {want}");
        // below the floor there is no test at all
        assert_eq!(threshold(0.2, 49, 3.0, 50), None);
        assert_eq!(threshold(0.2, 0, 3.0, 50), None);
        // a zero baseline still needs more than 1/n to fire
        let t0 = threshold(0.0, 100, 3.0, 50).expect("n");
        assert!((t0 - 0.01).abs() < 1e-12);
    }

    #[test]
    fn a_stable_terminal_at_its_baseline_never_fires() {
        // decision 50(e): Axiom's new block swung 22% -> 70% -> 16% of its pump-curve instructions
        // inside half an hour.  What must never fire is a terminal sitting AT its baseline — and
        // it must not fire because of the ORDER the hour arrived in either, which is why the hour
        // is closed before it is judged.
        let d = tempdir();
        let mut w = DriftWatch::new(cfg(), &d);
        for i in 0..332 {
            if i < 203 {
                w.note_discard("2026-09-19T12", "axiom", "non_wsol_quote", None);
            } else if i < 213 {
                w.note_discard("2026-09-19T12", "axiom", "unknown", None);
            } else {
                w.note_decoded("2026-09-19T12", "axiom");
            }
        }
        assert!(w.take_alarms().is_empty(), "nothing fires inside the hour");
        w.finish();
        assert!(w.alarms.is_empty(), "{:?}", w.alarms);
        assert!(w.take_alarms().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_raw_discard_rate_can_never_fire_only_named_counters_can() {
        // decision 50(e): calibrate on the NAMED counters, never on the raw rate.  An unnamed
        // reason — here the ALT misses, which are a fetch problem, not a layout change — moves the
        // denominator but can never raise an alarm, and there is no aggregate key at all.
        let d = tempdir();
        let mut w = DriftWatch::new(cfg(), &d);
        assert!(!w.watched("alt_unknown_table"));
        assert!(!w.watched("router"));
        assert!(!w.watched("alt_coin_from_table"));
        assert!(w.watched("unknown"));
        assert!(w.watched("non_wsol_quote"));
        for _ in 0..500 {
            w.note_discard("2026-09-19T12", "padre", "alt_unknown_table", Some(sample("s")));
        }
        w.finish();
        assert!(w.alarms.is_empty(), "{:?}", w.alarms);
        assert_eq!(w.kits_written, 0, "an unwatched reason keeps no samples and writes no kit");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_synthetic_drift_fires_once_and_writes_the_decode_kit() {
        let d = tempdir();
        let mut w = DriftWatch::new(cfg(), &d);
        // Axiom's `unknown` baseline is 10/332 = 3.0%.  A layout change takes it to ~50%.
        for i in 0..200 {
            if i % 2 == 0 {
                w.note_discard("2026-09-19T13", "axiom", "unknown", Some(sample(&format!("sig{i}"))));
            } else {
                w.note_decoded("2026-09-19T13", "axiom");
            }
        }
        assert!(w.take_alarms().is_empty(), "the hour is judged when it closes, not inside it");
        // the hour rolls: the finished hour is evaluated
        w.note_decoded("2026-09-19T14", "axiom");
        let fired = w.take_alarms();
        assert_eq!(fired.len(), 1, "one alarm per terminal/reason/hour, not one per discard");
        let a = &fired[0];
        assert_eq!(a.code, "detector_drift");
        assert_eq!(a.terminal, "axiom");
        assert_eq!(a.reason, "unknown");
        assert_eq!(a.hour, "2026-09-19T13");
        assert_eq!((a.n, a.k), (200, 100));
        assert!(a.share > a.threshold, "{} vs {}", a.share, a.threshold);
        assert!(a.n >= 50, "n = {}", a.n);
        assert_eq!(w.kits_written, 1);
        // the kit itself: the four things a re-decode needs (decision 49(a))
        let path = a.kit_path.clone().expect("kit path");
        let text = std::fs::read_to_string(&path).expect("kit written");
        let kit: DecodeKit = serde_json::from_str(&text).expect("kit parses");
        assert_eq!(kit.ev, "decode_kit");
        assert_eq!(kit.terminal, "axiom");
        assert_eq!(kit.hour, "2026-09-19T13");
        assert_eq!(kit.n_decoded, 200);
        assert_eq!(kit.n_reason, 100);
        assert!(!kit.samples.is_empty());
        assert!(kit.samples.len() <= w.cfg.max_kit_tx, "bounded to max_kit_tx");
        assert!(kit.note.contains("49(a)"));
        let s = &kit.samples[0];
        assert!(s.sig.starts_with("sig"), "signatures");
        assert_eq!(s.wire_b64, "AAEC", "raw bytes");
        assert_eq!(s.accounts.len(), 1, "resolved account lists");
        assert_eq!(s.events.len(), 1, "the backbone's matching events");
        // a second hour is judged on its own counts and may fire again
        for i in 0..200 {
            if i % 2 == 0 {
                w.note_discard("2026-09-19T14", "axiom", "unknown", Some(sample("s")));
            } else {
                w.note_decoded("2026-09-19T14", "axiom");
            }
        }
        w.finish();
        assert_eq!(w.alarms.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn no_pump_ix_has_an_alarm_now() {
        // `lookup_tables.md:96-98`: 18/hour today, "it has no alarm today; it is the only counter
        // that can see a terminal going dark this way".  18 + 3*sqrt(18) = 30.7.
        let d = tempdir();
        let mut w = DriftWatch::new(cfg(), &d);
        for _ in 0..25 {
            w.note_no_pump_ix("2026-09-19T15");
        }
        w.note_decoded("2026-09-19T16", "axiom");
        assert!(w.take_alarms().is_empty(), "25/h is inside 18 + 3*sqrt(18) = 30.7");
        for _ in 0..35 {
            w.note_no_pump_ix("2026-09-19T16");
        }
        w.finish();
        let fired = w.take_alarms();
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].code, "no_pump_ix_drift");
        assert_eq!(fired[0].k, 35);
        assert_eq!(fired[0].terminal, "-");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_kit_count_is_bounded_per_run() {
        let d = tempdir();
        let mut c = cfg();
        c.max_kits = 1;
        let mut w = DriftWatch::new(c, &d);
        for h in ["T01", "T02", "T03"] {
            for i in 0..200 {
                if i % 2 == 0 {
                    w.note_discard(h, "axiom", "unknown", Some(sample("s")));
                } else {
                    w.note_decoded(h, "axiom");
                }
            }
        }
        w.finish();
        assert_eq!(w.alarms.len(), 3, "the alarm still fires");
        assert_eq!(w.kits_written, 1, "the files are capped");
        assert_eq!(w.kits_suppressed, 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn tempdir() -> PathBuf {
        let p = std::env::temp_dir().join(format!("hft_drift_{}_{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        let _ = std::fs::create_dir_all(&p);
        p
    }
}
