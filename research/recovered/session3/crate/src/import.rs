//! Checkpoint migration and import.
//!
//! **Migration** ([`migrate`]): a checkpoint from `engine::MIN_CHECKPOINT_VERSION` up is read with
//! the current serde structs (a version-3 creator row has 14 elements and reads back with
//! `g_others = g`, the value the earlier build used; the history block `h` is absent and
//! reads back empty) and then brought to the current shape in memory: every accumulator's
//! all-time history is derived from its retained outcomes, so a resumed or imported
//! version-3 file keeps a real all-time record instead of starting every entry at zero.
//! The UTC day of each outcome is derived from its slot (see [`slot_ts`]).
//!
//! **Import** ([`import_into`], `--import-checkpoint`): a second checkpoint is merged into
//! the running engine after the normal one was resumed. A key present only in the imported
//! file is inserted as it is, through the books' caps (never evicting a live entry: when
//! the map is full the imported entries are inserted newest-seen first and the rest are
//! dropped and counted); a key present in both has its outcomes unioned (deduplicated on
//! `(slot, mint hash)`, sorted by slot, the newest `MAX_OUTCOMES` kept) and its histories
//! merged ([`History::merge`], with the duplicates taken out of the all-time scalars
//! again). Top level: `last_slot` takes the maximum, the engine counters, credits and
//! bytes add. The import is idempotent: the imported file's identity (`saved_at`,
//! `last_slot`) is recorded in the checkpoint and a file already recorded is skipped, so
//! the flag can stay on a permanent command line.

use std::collections::HashSet;

use crate::config::{MAX_OUTCOMES, SLOTS_PER_SECOND};
use crate::decode::Pubkey;
use crate::engine::{CHECKPOINT_VERSION, Checkpoint, Engine, ImportMark};
use crate::score::{Book, CreatorAcc, History, Recent, Sample, WalletAcc};

// ---------------------------------------------------------------------------------------
// migration
// ---------------------------------------------------------------------------------------

/// What [`migrate`] did, for the log line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Migration {
    pub from: u32,
    /// Accumulators whose history was derived from their outcomes.
    pub wallets_derived: usize,
    pub creators_derived: usize,
    /// Outcomes folded into those histories.
    pub wallet_outcomes: usize,
    /// Creator rows read without `g_others` (defaulted to `g`).
    pub creator_outcomes: usize,
    /// Unix time the file's `saved_at` resolved to (the wall clock when it did not parse).
    pub reference_ts: i64,
    pub saved_at_unparsed: bool,
}

impl Migration {
    /// The one log line: source and target versions and what was defaulted.
    pub fn describe(&self, path: &std::path::Path) -> String {
        format!(
            "migrated {} from checkpoint version {} to {CHECKPOINT_VERSION}: all-time histories derived from the retained outcomes of {} wallets ({} outcomes) and {} creators ({} launches, g_others defaulted to g on every creator row); UTC days assigned from the slot distance to last_slot at {SLOTS_PER_SECOND} slots/s against saved_at{}; import list empty",
            path.display(),
            self.from,
            self.wallets_derived,
            self.wallet_outcomes,
            self.creators_derived,
            self.creator_outcomes,
            if self.saved_at_unparsed { " (unparsable: the wall clock was used)" } else { "" }
        )
    }
}

/// Brings a loaded checkpoint of an older layout to the current one; `None` when it is
/// current already. The caller has checked the version is at least
/// `engine::MIN_CHECKPOINT_VERSION`. The version-3 to 4 step derives every history; the creator
/// rows were already defaulted by the row deserialiser.
pub fn migrate(cp: &mut Checkpoint) -> Option<Migration> {
    if cp.version >= CHECKPOINT_VERSION {
        return None;
    }
    let mut m = Migration {
        from: cp.version,
        ..Migration::default()
    };
    if cp.version < 4 {
        let (reference_ts, unparsed) = match reference_ts(&cp.saved_at) {
            Some(ts) => (ts, false),
            None => (chrono::Utc::now().timestamp(), true),
        };
        m.reference_ts = reference_ts;
        m.saved_at_unparsed = unparsed;
        let last_slot = cp.last_slot;
        for (_, acc) in &mut cp.wallets {
            acc.history = derived_history(&acc.outcomes, |o| Sample::of_wallet(o, slot_ts(reference_ts, last_slot, o.slot)));
            m.wallets_derived += 1;
            m.wallet_outcomes += acc.outcomes.len();
        }
        for (_, acc) in &mut cp.creators {
            acc.history = derived_history(&acc.outcomes, |o| Sample::of_creator(o, slot_ts(reference_ts, last_slot, o.slot)));
            m.creators_derived += 1;
            m.creator_outcomes += acc.outcomes.len();
        }
        cp.imports.clear();
    }
    cp.version = CHECKPOINT_VERSION;
    Some(m)
}

/// Unix time of a checkpoint's `saved_at` (RFC 3339).
fn reference_ts(saved_at: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(saved_at).ok().map(|t| t.timestamp())
}

/// Approximate chain time of `slot`, counted back from the file's reference point
/// (`saved_at` at `last_slot`) at [`SLOTS_PER_SECOND`]. Solana slots are scheduled at 400 ms
/// but skipped slots and leader changes make the real pace vary by a few percent, so an
/// outcome a day older than the file may land a few minutes off; the day bucket is right
/// except for outcomes within minutes of a UTC midnight, which is all the migrated ring is
/// used for (`days_active`, `days_positive`).
pub fn slot_ts(reference_ts: i64, last_slot: u64, slot: u64) -> i64 {
    let delta = (slot as f64 - last_slot as f64) / SLOTS_PER_SECOND;
    reference_ts.saturating_add(delta.round() as i64)
}

/// The all-time history an accumulator would hold had it recorded exactly `outcomes`
/// (in slot order: the ring window closes on the newest day).
fn derived_history<T: Copy>(outcomes: &[T], sample: impl Fn(&T) -> Sample) -> History {
    let mut samples: Vec<Sample> = outcomes.iter().map(sample).collect();
    samples.sort_by_key(|s| s.slot);
    let mut h = History::default();
    for s in samples {
        h.record(s);
    }
    h
}

// ---------------------------------------------------------------------------------------
// merge
// ---------------------------------------------------------------------------------------

/// An accumulator that can absorb the same key's accumulator from another checkpoint.
trait Mergeable: Recent + Default {
    /// Folds `other` in; returns the number of outcomes dropped as duplicates.
    fn merge_from(&mut self, other: Self) -> usize;
}

/// Appends the outcomes of `theirs` that `ours` lacks (same `(slot, mint)`), sorts by slot,
/// keeps the newest `MAX_OUTCOMES`; returns the duplicates that were left out.
fn union_outcomes<T: Copy>(ours: &mut Vec<T>, theirs: Vec<T>, key: impl Fn(&T) -> (u64, u64)) -> Vec<T> {
    let seen: HashSet<(u64, u64)> = ours.iter().map(&key).collect();
    let mut dups = Vec::new();
    for o in theirs {
        if seen.contains(&key(&o)) {
            dups.push(o);
        } else {
            ours.push(o);
        }
    }
    ours.sort_by_key(|o| key(o).0);
    if ours.len() > MAX_OUTCOMES {
        let excess = ours.len() - MAX_OUTCOMES;
        ours.drain(..excess);
    }
    ours.shrink_to_fit();
    dups
}

/// The trigger count after a merge: both counts, minus the duplicates, never below the
/// outcomes held.
fn merged_count(a: u32, b: u32, dups: usize, held: usize) -> u32 {
    a.saturating_add(b)
        .saturating_sub(u32::try_from(dups).unwrap_or(u32::MAX))
        .max(u32::try_from(held).unwrap_or(u32::MAX))
}

impl Mergeable for WalletAcc {
    fn merge_from(&mut self, other: WalletAcc) -> usize {
        let dups = union_outcomes(&mut self.outcomes, other.outcomes, |o| (o.slot, o.mint));
        self.history.merge(&other.history);
        for d in &dups {
            self.history.unrecord(Sample::of_wallet(d, 0));
        }
        self.count = merged_count(self.count, other.count, dups.len(), self.outcomes.len());
        self.last_seen = self.last_seen.max(other.last_seen);
        self.routes.merge(&other.routes);
        dups.len()
    }
}

impl Mergeable for CreatorAcc {
    fn merge_from(&mut self, other: CreatorAcc) -> usize {
        let dups = union_outcomes(&mut self.outcomes, other.outcomes, |o| (o.slot, o.mint));
        self.history.merge(&other.history);
        for d in &dups {
            self.history.unrecord(Sample::of_creator(d, 0));
        }
        self.launches = merged_count(self.launches, other.launches, dups.len(), self.outcomes.len());
        self.last_launch = self.last_launch.max(other.last_launch);
        self.routes.merge(&other.routes);
        dups.len()
    }
}

/// What happened to one book.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BookImport {
    pub inserted: usize,
    pub merged: usize,
    /// Keys absent from the map that found no room under its caps.
    pub dropped: usize,
    pub deduped: usize,
}

/// Merges `entries` into `book`: present keys merge in place, absent ones are inserted
/// newest-seen first while the caps leave room.
fn import_book<T: Mergeable>(book: &mut Book<T>, entries: Vec<(Pubkey, T)>) -> BookImport {
    let mut r = BookImport::default();
    let mut absent: Vec<(Pubkey, T)> = Vec::new();
    for (key, acc) in entries {
        if book.map.contains_key(&key) {
            let mut dups = 0;
            book.merge(key, |ours| dups = ours.merge_from(acc));
            r.merged += 1;
            r.deduped += dups;
        } else {
            absent.push((key, acc));
        }
    }
    absent.sort_by_key(|(_, acc)| std::cmp::Reverse(acc.last_slot()));
    for (key, acc) in absent {
        if book.insert_if_room(key, acc) {
            r.inserted += 1;
        } else {
            r.dropped += 1;
        }
    }
    r
}

/// The result of [`import_into`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportSummary {
    /// The file was merged before (its identity is recorded): nothing was changed.
    pub already_applied: bool,
    pub identity: ImportMark,
    pub wallets: BookImport,
    pub creators: BookImport,
    /// Credits and bytes the imported run spent (to be carried into the meter).
    pub credits_added: f64,
    pub bytes_added: u64,
}

impl ImportSummary {
    /// The summary of a file whose identity was already recorded.
    pub fn skipped(identity: ImportMark) -> Self {
        ImportSummary {
            already_applied: true,
            identity,
            ..ImportSummary::default()
        }
    }

    /// The one summary line.
    pub fn describe(&self, path: &std::path::Path) -> String {
        if self.already_applied {
            return format!(
                "import of {} skipped: already applied (saved {} at slot {})",
                path.display(),
                self.identity.saved_at,
                self.identity.last_slot
            );
        }
        format!(
            "imported {} (saved {} at slot {}): wallets {} inserted, {} merged, {} dropped (no room under the map caps); creators {} inserted, {} merged, {} dropped; {} duplicate outcomes deduplicated; credits added {:.2} ({} bytes)",
            path.display(),
            self.identity.saved_at,
            self.identity.last_slot,
            self.wallets.inserted,
            self.wallets.merged,
            self.wallets.dropped,
            self.creators.inserted,
            self.creators.merged,
            self.creators.dropped,
            self.wallets.deduped + self.creators.deduped,
            self.credits_added,
            self.bytes_added
        )
    }
}

/// Merges a loaded (and migrated) checkpoint into the engine, unless its identity is
/// already recorded. The caller carries `credits_added` / `bytes_added` into the meter.
pub fn import_into(engine: &mut Engine, cp: Checkpoint) -> ImportSummary {
    let identity = cp.identity();
    if engine.imports.contains(&identity) {
        return ImportSummary::skipped(identity);
    }
    let wallets = import_book(&mut engine.wallets, cp.wallets);
    let creators = import_book(&mut engine.creators, cp.creators);
    engine.stats.add(&cp.stats);
    engine.max_slot = engine.max_slot.max(cp.last_slot);
    // The file's own imports are ours now too: importing A into B and then B into C must
    // not let A into C a second time.
    for mark in cp.imports {
        if !engine.imports.contains(&mark) {
            engine.imports.push(mark);
        }
    }
    engine.imports.push(identity.clone());
    ImportSummary {
        already_applied: false,
        identity,
        wallets,
        creators,
        credits_added: cp.credits_used,
        bytes_added: cp.bytes_streamed,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::config::{CREATOR_POSITIONS, HISTORY_DAYS};
    use crate::engine::{EngineParams, EngineStats};
    use crate::score::{CreatorOutcome, Day, WalletOutcome, utc_day};

    fn pk(n: u8) -> Pubkey {
        Pubkey([n; 32])
    }

    fn wallet_outcome(slot: u64, mint: u64, t1: f32, g: f32, f5_others: f32, followers_5: u16) -> WalletOutcome {
        WalletOutcome {
            slot,
            mint,
            f5: g,
            g,
            px5: 1.0,
            t1,
            flow: 0.0,
            curve_sol: 10.0,
            size_sol: 1.0,
            creator_sold: false,
            dead: false,
            g_others: g,
            f5_others,
            followers_g: followers_5,
            followers_5,
            uniq_before: 0,
        }
    }

    fn creator_outcome(slot: u64, mint: u64, t1: f32, g: f32) -> CreatorOutcome {
        CreatorOutcome {
            slot,
            mint,
            dev_buy_sol: 1.0,
            f5: g,
            g,
            px5: 1.0,
            reach_sol: 5.0,
            rugged: false,
            creator_sold_sol: 0.0,
            t1: [t1; CREATOR_POSITIONS],
            flow: 0.0,
            f5_others: g,
            followers_g: 1,
            followers_5: 2,
            g_others: g,
        }
    }

    fn wallet_acc(outcomes: &[WalletOutcome], ts_of: impl Fn(u64) -> i64) -> WalletAcc {
        let mut acc = WalletAcc::default();
        for o in outcomes {
            acc.record(*o, crate::route::Route::UNKNOWN, ts_of(o.slot));
        }
        acc
    }

    fn checkpoint(saved_at: &str, last_slot: u64, credits: f64, bytes: u64) -> Checkpoint {
        Checkpoint {
            version: CHECKPOINT_VERSION,
            saved_at: saved_at.to_string(),
            last_slot,
            credits_used: credits,
            bytes_streamed: bytes,
            stats: EngineStats::default(),
            imports: Vec::new(),
            wallets: Vec::new(),
            creators: Vec::new(),
        }
    }

    /// 2026-09-08T11:05:51Z, the reference of the real version-3 file.
    const SAVED_AT: &str = "2026-09-08T11:05:51.045780307+00:00";
    const SAVED_TS: i64 = 1_788_865_551;
    const LAST_SLOT: u64 = 445_322_559;

    /// A version-3 file as the earlier build wrote it: 16-element wallet rows, 14-element
    /// creator rows, no `h` block, no `imports` list.
    fn v3_text() -> String {
        // wallet W: three outcomes; the oldest is 1,000,000 slots (4.63 days) before
        // last_slot, the other two within the last hour of the file
        let w = format!(
            r#"["{w}",{{"n":5,"l":{s3},"o":[[{s1},11,0.5,2.0,1.2,0.1,0.05,10.0,1.0,false,false,1.5,1.5,1,3,0],[{s2},22,0.3,0.5,0.9,-0.02,0.0,20.0,0.7,true,false,0.4,0.4,0,1,2],[{s3},33,1.0,1.0,1.3,0.2,0.1,5.0,2.0,false,false,1.0,1.0,2,2,1]],"r":[[0,5,0,0,0,0,0,0,0,0,0,0],0,"11111111111111111111111111111111",0]}}]"#,
            w = pk(1),
            s1 = LAST_SLOT - 1_000_000,
            s2 = LAST_SLOT - 9_000,
            s3 = LAST_SLOT - 100,
        );
        // creator C: one 14-element row (no g_others), g = 3.5
        let c = format!(
            r#"["{c}",{{"n":1,"l":{s},"o":[[{s},44,1.0,4.0,3.5,1.5,6.0,false,0.0,[0.4,0.3,0.2,0.1,0.05,0.0],0.3,4.0,2,5]],"r":[[1,0,0,0,0,0,0,0,0,0,0,0],0,"11111111111111111111111111111111",0]}}]"#,
            c = pk(2),
            s = LAST_SLOT - 50,
        );
        format!(
            r#"{{"version":3,"saved_at":"{SAVED_AT}","last_slot":{LAST_SLOT},"credits_used":27993.16082,"bytes_streamed":1399608041,"stats":{{"trades":95205,"creates":1721}},"wallets":[{w}],"creators":[{c}]}}"#
        )
    }

    #[test]
    fn slot_time_counts_back_from_the_reference() {
        assert_eq!(slot_ts(SAVED_TS, LAST_SLOT, LAST_SLOT), SAVED_TS);
        assert_eq!(slot_ts(SAVED_TS, LAST_SLOT, LAST_SLOT - 250), SAVED_TS - 100);
        assert_eq!(slot_ts(SAVED_TS, LAST_SLOT, LAST_SLOT + 25), SAVED_TS + 10);
        assert_eq!(reference_ts(SAVED_AT), Some(SAVED_TS));
        assert_eq!(reference_ts(""), None);
    }

    #[test]
    fn a_version_3_file_migrates_with_derived_histories() {
        let mut cp: Checkpoint = serde_json::from_str(&v3_text()).unwrap();
        assert_eq!(cp.version, 3);
        assert_eq!(cp.wallets[0].1.history, History::default(), "no h block in the file");
        // the 14-element creator row reads back with g_others = g, as the earlier build did
        assert_eq!(cp.creators[0].1.outcomes[0].g_others, 3.5);
        let m = migrate(&mut cp).unwrap();
        assert_eq!(cp.version, CHECKPOINT_VERSION);
        assert_eq!((m.from, m.wallets_derived, m.creators_derived), (3, 1, 1));
        assert_eq!((m.wallet_outcomes, m.creator_outcomes), (3, 1));
        assert_eq!(m.reference_ts, SAVED_TS);
        assert!(!m.saved_at_unparsed);
        assert!(m.describe(std::path::Path::new("x")).contains("version 3 to 4"));

        // hand-computed wallet figures: t1 = 0.1, -0.02, 0.2 -> 2 wins, sum 0.28,
        // sum of squares 0.0504; g = 2.0, 0.5, 1.0 -> two >= 1; f5_others 1.5, 0.4, 1.0
        // -> two >= 1; followers_5 3, 1, 2 -> two >= 2; g_others sum 2.9
        let h = &cp.wallets[0].1.history;
        assert_eq!(h.n_total, 3);
        assert_eq!(h.wins_total, 2);
        assert!((h.sum_t1 - 0.28).abs() < 1e-6, "{}", h.sum_t1);
        assert!((h.sum_t1_sq - 0.0504).abs() < 1e-6, "{}", h.sum_t1_sq);
        assert_eq!((h.n_g_ge1, h.n_f5_others_ge1, h.n_followers_ge2), (2, 2, 2));
        assert!((h.sum_g_others - 2.9).abs() < 1e-6);
        assert_eq!(h.first_seen, LAST_SLOT - 1_000_000);
        assert_eq!(h.last_ts, SAVED_TS - 40, "100 slots before saved_at");
        // days: the oldest outcome is 400,000 s (4.63 d) before 11:05:51Z on 2026-09-08,
        // i.e. 2026-09-03 19:59:11Z; the other two are on 2026-09-08 -> two active days
        let day_0908 = utc_day(SAVED_TS);
        assert_eq!(h.days.len(), 2);
        assert_eq!(h.days[0].day, day_0908 - 5);
        assert_eq!(h.days[0].n, 1);
        assert_eq!(h.days[1], Day {
            day: day_0908,
            n: 2,
            wins: 1,
            sum_t1: 0.18,
            n_f5_others_ge1: 1
        });
        assert_eq!(h.days_active_total, 2);
        // the count of the accumulator (5 triggers, 3 retained) is untouched
        assert_eq!(cp.wallets[0].1.count, 5);

        // creator: one launch, t1 = t1[0] = 0.4 (a win), g 3.5 >= 1, f5_others 4 >= 1,
        // followers 5 >= 2, g_others (defaulted to g) 3.5
        let h = &cp.creators[0].1.history;
        assert_eq!((h.n_total, h.wins_total, h.n_g_ge1, h.n_f5_others_ge1, h.n_followers_ge2), (1, 1, 1, 1, 1));
        assert!((h.sum_t1 - 0.4).abs() < 1e-6 && (h.sum_g_others - 3.5).abs() < 1e-6);
        assert_eq!(h.days.len(), 1);
        assert_eq!(h.days_active_total, 1);
        // a current file is left alone
        assert!(migrate(&mut cp).is_none());
    }

    #[test]
    fn unparsable_saved_at_falls_back_to_the_wall_clock() {
        let mut cp = checkpoint("not a date", 100, 0.0, 0);
        cp.version = 3;
        cp.wallets.push((pk(1), wallet_acc(&[wallet_outcome(100, 1, 0.1, 1.0, 1.0, 2)], |_| 0)));
        cp.wallets[0].1.history = History::default();
        let m = migrate(&mut cp).unwrap();
        assert!(m.saved_at_unparsed);
        assert!((m.reference_ts - chrono::Utc::now().timestamp()).abs() < 5);
        assert_eq!(cp.wallets[0].1.history.days[0].day, utc_day(0), "today");
    }

    /// Two checkpoints sharing wallet W: A holds outcomes at slots 100..=140 (five), B holds
    /// 120..=180 (four, two of them duplicates of A's) on different UTC days.
    #[test]
    fn merging_an_overlapping_key_unions_dedups_and_merges_histories() {
        let day = |slot: u64| 86_400 * (1_000 + i64::try_from(slot / 100).unwrap()) + 60;
        let a_out: Vec<WalletOutcome> = (0..5).map(|i| wallet_outcome(100 + 10 * i, i, 0.1, 2.0, 1.0, 3)).collect();
        let b_out = [
            wallet_outcome(120, 2, 0.1, 2.0, 1.0, 3), // duplicate of A's third
            wallet_outcome(140, 4, 0.1, 2.0, 1.0, 3), // duplicate of A's fifth
            wallet_outcome(160, 6, -0.3, 0.2, 0.0, 0),
            wallet_outcome(180, 7, 0.5, 5.0, 4.0, 6),
        ];
        let mut a = wallet_acc(&a_out, day);
        let b = wallet_acc(&b_out, day);
        assert_eq!((a.history.days.len(), b.history.days.len()), (1, 1), "days 1001 and 1001");
        let dups = a.merge_from(b);
        assert_eq!(dups, 2);
        let slots: Vec<u64> = a.outcomes.iter().map(|o| o.slot).collect();
        assert_eq!(slots, vec![100, 110, 120, 130, 140, 160, 180]);
        assert_eq!(a.count, 5 + 4 - 2);
        assert_eq!(a.last_seen, 180);
        assert_eq!(a.routes.total(), 9, "route counts add as recorded");
        let h = &a.history;
        assert_eq!(h.n_total, 7);
        assert_eq!(h.wins_total, 6);
        assert!((h.sum_t1 - (0.5 + 0.1 * 5.0 - 0.3)).abs() < 1e-5, "{}", h.sum_t1);
        assert_eq!((h.n_g_ge1, h.n_f5_others_ge1, h.n_followers_ge2), (6, 6, 6));
        assert_eq!(h.first_seen, 100);
        assert_eq!(h.last_ts, day(180));
        // the ring: both sides bucketed everything into day 1001 (slots 100..199), so the
        // union is one day holding every outcome recorded on either side
        assert_eq!(h.days.len(), 1);
        assert_eq!(h.days[0].n, 9);
        assert_eq!(h.days_active_total, 1);
    }

    #[test]
    fn merging_histories_unions_the_day_ring() {
        let mut a = History::default();
        let mut b = History::default();
        let s = |slot: u64, day: u32| Sample {
            slot,
            ts: i64::from(day) * 86_400 + 1,
            t1: 0.1,
            g: 1.0,
            g_others: 1.0,
            f5_others: 1.0,
            followers_5: 2,
        };
        a.record(s(10, 1000));
        a.record(s(20, 1002));
        b.record(s(15, 1002));
        b.record(s(30, 1005));
        b.days_active_total = 7; // b's lifetime counter outlives its ring
        a.merge(&b);
        let days: Vec<(u32, u32)> = a.days.iter().map(|d| (d.day, d.n)).collect();
        assert_eq!(days, vec![(1000, 1), (1002, 2), (1005, 1)]);
        assert_eq!(a.days_active_total, 2 + 7 - 1, "the shared day is counted once");
        assert_eq!((a.n_total, a.first_seen), (4, 10));
        // a ring stretching past HISTORY_DAYS is trimmed to the window ending on the newest day
        let mut far = History::default();
        far.record(s(99, 1000 + HISTORY_DAYS as u32 + 3));
        a.merge(&far);
        assert_eq!(a.days.first().unwrap().day, 1005);
        assert_eq!(a.days.len(), 2);
        assert_eq!(a.days_active_total, 9);
        // merging an empty history changes nothing
        let before = a.clone();
        a.merge(&History::default());
        assert_eq!(a, before);
    }

    #[test]
    fn the_union_keeps_the_newest_outcomes_under_the_cap() {
        let a_out: Vec<WalletOutcome> = (0..40).map(|i| wallet_outcome(1_000 + i, i, 0.1, 1.0, 1.0, 2)).collect();
        let b_out: Vec<WalletOutcome> = (0..40).map(|i| wallet_outcome(500 + i, 100 + i, 0.1, 1.0, 1.0, 2)).collect();
        let mut a = wallet_acc(&a_out, |_| 1);
        let b = wallet_acc(&b_out, |_| 1);
        assert_eq!(a.merge_from(b), 0);
        assert_eq!(a.outcomes.len(), MAX_OUTCOMES);
        assert_eq!(a.outcomes.capacity(), MAX_OUTCOMES);
        assert_eq!(a.outcomes[0].slot, 530, "the 30 oldest of B fell out");
        assert_eq!(a.outcomes.last().unwrap().slot, 1_039);
        assert_eq!(a.count, 80);
        assert_eq!(a.history.n_total, 80, "the all-time record keeps everything");
    }

    fn engine() -> Engine {
        Engine::new(EngineParams {
            max_wallets: 4,
            max_creators: 4,
            ..crate::engine::tests::params()
        })
    }

    #[test]
    fn import_is_idempotent_and_adds_the_top_level() {
        let mut e = engine();
        e.wallets.update(pk(1), |a| a.record(wallet_outcome(50, 9, 0.2, 1.0, 1.0, 2), crate::route::Route::UNKNOWN, 1));
        e.stats.trades = 10;
        e.max_slot = 60;
        let mut cp = checkpoint("2026-09-08T11:05:51Z", 200, 1_000.5, 50_000);
        cp.stats.trades = 5;
        cp.stats.creates = 2;
        cp.wallets.push((pk(1), wallet_acc(&[wallet_outcome(50, 9, 0.2, 1.0, 1.0, 2), wallet_outcome(70, 10, 0.3, 1.0, 1.0, 2)], |_| 1)));
        cp.wallets.push((pk(2), wallet_acc(&[wallet_outcome(80, 11, 0.3, 1.0, 1.0, 2)], |_| 1)));
        cp.creators.push((pk(3), {
            let mut c = CreatorAcc::default();
            c.record(creator_outcome(90, 12, 0.1, 2.0), crate::route::Route::UNKNOWN, 1);
            c
        }));
        cp.imports.push(ImportMark {
            saved_at: "earlier".into(),
            last_slot: 1,
        });
        let text = serde_json::to_string(&cp).unwrap();
        let s = import_into(&mut e, cp);
        assert!(!s.already_applied);
        assert_eq!(s.wallets, BookImport {
            inserted: 1,
            merged: 1,
            dropped: 0,
            deduped: 1
        });
        assert_eq!(s.creators, BookImport {
            inserted: 1,
            merged: 0,
            dropped: 0,
            deduped: 0
        });
        assert!((s.credits_added - 1_000.5).abs() < 1e-9 && s.bytes_added == 50_000);
        assert!(s.describe(std::path::Path::new("f")).contains("1 duplicate outcomes"));
        assert_eq!((e.stats.trades, e.stats.creates), (15, 2), "stats add");
        assert_eq!(e.max_slot, 200, "last_slot takes the maximum");
        assert_eq!(e.wallets.len(), 2);
        assert_eq!(e.wallets.retained, 3);
        assert_eq!(e.wallets.map[&pk(1)].outcomes.len(), 2);
        assert_eq!(e.wallets.map[&pk(1)].history.n_total, 2);
        assert_eq!(e.creators.len(), 1);
        assert_eq!(e.imports.len(), 2, "the file's own marks come along");
        assert_eq!(e.imports[1], ImportMark {
            saved_at: "2026-09-08T11:05:51Z".into(),
            last_slot: 200
        });
        // the same file again: skipped, nothing changes, and the skip is reported
        let again: Checkpoint = serde_json::from_str(&text).unwrap();
        let s2 = import_into(&mut e, again);
        assert!(s2.already_applied);
        assert!(s2.describe(std::path::Path::new("f")).contains("skipped: already applied"));
        assert_eq!((e.wallets.len(), e.wallets.retained, e.creators.len()), (2, 3, 1));
        assert_eq!(e.wallets.map[&pk(1)].history.n_total, 2);
        assert_eq!(e.stats.trades, 15);
        assert_eq!(e.imports.len(), 2);
        // the marks survive the checkpoint header (the books are appended by the writer)
        let mut head = serde_json::to_string(&e.checkpoint_head(0.0, 0)).unwrap();
        assert!(head.contains("\"imports\":[{\"saved_at\":\"earlier\""), "{head}");
        head.pop();
        head.push_str(",\"wallets\":[],\"creators\":[]}");
        let back: Checkpoint = serde_json::from_str(&head).unwrap();
        assert_eq!(back.imports, e.imports);
        let mut e3 = engine();
        e3.restore(back);
        assert_eq!(e3.imports.len(), 2, "restored with the checkpoint");
    }

    #[test]
    fn a_full_map_takes_the_newest_imported_keys_and_drops_the_rest() {
        let mut e = engine();
        for k in 1..=2u8 {
            e.wallets.update(pk(k), |a| a.record(wallet_outcome(10, 1, 0.1, 1.0, 1.0, 2), crate::route::Route::UNKNOWN, 1));
        }
        let mut cp = checkpoint("t", 100, 0.0, 0);
        for (k, slot) in [(10u8, 30u64), (11, 90), (12, 60), (13, 45)] {
            cp.wallets.push((pk(k), wallet_acc(&[wallet_outcome(slot, 1, 0.1, 1.0, 1.0, 2)], |_| 1)));
        }
        let s = import_into(&mut e, cp);
        assert_eq!(s.wallets, BookImport {
            inserted: 2,
            merged: 0,
            dropped: 2,
            deduped: 0
        });
        assert_eq!(e.wallets.len(), 4, "at the cap, nothing evicted");
        assert!(e.wallets.map.contains_key(&pk(11)) && e.wallets.map.contains_key(&pk(12)), "the two newest-seen");
        assert!(e.wallets.map.contains_key(&pk(1)) && e.wallets.map.contains_key(&pk(2)), "the live entries stay");
        assert_eq!(e.wallets.evicted, 0);
    }

    #[test]
    fn stats_add_covers_every_field() {
        let mut v = serde_json::to_value(EngineStats::default()).unwrap();
        for (_, x) in v.as_object_mut().unwrap().iter_mut() {
            *x = serde_json::Value::from(1u64);
        }
        let one: EngineStats = serde_json::from_value(v).unwrap();
        let mut sum = one.clone();
        sum.add(&one);
        let v = serde_json::to_value(&sum).unwrap();
        for (name, x) in v.as_object().unwrap() {
            assert_eq!(x.as_u64(), Some(2), "{name} is not added by EngineStats::add");
        }
    }
}
