//! Unit tests of `drift.rs`: SPEC §11's hourly threshold and its decode kit (DECISIONS 49(a),
//! 50(e)), the `no_pump_ix` alarm, and the floor of 2026-10-03 (a terminal that decodes less than
//! half of its trades).  Split out of `drift.rs` on 2026-10-04 to keep that file inside the
//! ~900-line rule; nothing else moved.

use super::*;

/// The HOURLY alarm's tests run with the floor off (`floor_min_discards: 0`): they model an
/// hour as a block of discards followed by a block of `note_decoded` — no `note_trigger`, and
/// the discards first — which is exactly the stream the floor (2026-10-03) speaks on.  What
/// they pin is the hourly rule, unchanged; the floor has its own tests on `floor_cfg()`.
fn cfg() -> DriftCfg {
    let mut c = DriftCfg { min_n: 50, z: 3.0, floor_min_discards: 0, ..Default::default() };
    // SPEC §11's re-measured baselines: Axiom non_sol_quote 203 of 332, unknown 10 of 332
    c.baselines.insert("axiom/non_wsol_quote".into(), 203.0 / 332.0);
    c.baselines.insert("axiom/unknown".into(), 10.0 / 332.0);
    c.baselines.insert("padre/unknown".into(), 82.0 / 379.0);
    c
}

/// The same baselines with the floor at its defaults (10 discards, 50% decoded).
fn floor_cfg() -> DriftCfg {
    DriftCfg { floor_min_discards: d_floor_min(), ..cfg() }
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

/// The Padre outage of 2026-10-03 (`docs/review_2026-10-03/padre_drift/REPORT.md` §8c): Padre
/// decoded NOTHING — 0 triggers, 48 `layout_drift` discards over eight runs of 3–20 minutes —
/// and the hourly alarm never spoke: it needs 50 attributed instructions in a CLOSED hour,
/// `layout_drift` was not a watched reason, and an alarm measured against its own baseline
/// cannot see a terminal that was already broken when the baseline was taken.  The floor is
/// absolute and does not wait for the hour.
#[test]
fn the_floor_speaks_inside_the_hour_for_a_terminal_that_decodes_nothing() {
    let d = tempdir();
    let mut w = DriftWatch::new(floor_cfg(), &d);
    let mut s = sample("p");
    s.terminal = "padre".into();
    s.reason = "layout_drift".into();
    // nine discards: below the floor's count
    for i in 0..9 {
        w.note_discard("2026-10-03T13", "padre", "layout_drift", Some(KitSample { sig: format!("sig{i}"), ..s.clone() }));
        assert!(w.take_alarms().is_empty(), "discard {i}");
    }
    // the tenth: one alarm, at once — run_7 (16 discards in 3 minutes) and run_8 (14) cross here
    w.note_discard("2026-10-03T13", "padre", "layout_drift", Some(KitSample { sig: "sig9".into(), ..s.clone() }));
    let fired = w.take_alarms();
    assert_eq!(fired.len(), 1, "the floor fires inside the hour");
    let a = &fired[0];
    assert_eq!((a.code.as_str(), a.terminal.as_str(), a.reason.as_str(), a.hour.as_str()), (FLOOR_CODE, "padre", "layout_drift", "2026-10-03T13"));
    assert_eq!(a.level, FLOOR_ALARM_LEVEL, "level 3: an absolute floor, not a measured rise");
    assert_eq!((a.k, a.n), (10, 10), "10 undecodable of 10 trades");
    assert!(a.share == 0.0 && a.threshold == 0.5, "decode share {} against the floor {}", a.share, a.threshold);
    assert!(a.text().contains("padre") && a.text().contains("decoded 0 of 10"), "{}", a.text());
    // the decode kit: the same contents as the hourly alarm's, handed to the caller's writer
    // thread instead of written here — the floor fires in the middle of the stream
    let kits = w.take_kits();
    assert_eq!(kits.len(), 1);
    assert_eq!(a.kit_path.as_deref(), Some(kits[0].0.display().to_string().as_str()));
    assert!(!kits[0].0.exists(), "not written on this thread");
    let kit: DecodeKit = serde_json::from_slice(&kits[0].1).expect("the kit parses");
    assert_eq!((kit.terminal.as_str(), kit.reason.as_str(), kit.n_reason, kit.samples.len()), ("padre", "layout_drift", 10, 10));
    assert_eq!(kit.samples[9].sig, "sig9");
    assert_eq!(w.kits_written, 1);
    // once per terminal per hour, however many more arrive
    for _ in 0..40 {
        w.note_discard("2026-10-03T13", "padre", "layout_drift", Some(s.clone()));
    }
    assert!(w.take_alarms().is_empty(), "once per terminal per hour");
    // the next hour: still broken, said again — once
    for _ in 0..3 {
        w.note_discard("2026-10-03T14", "padre", "layout_drift", Some(s.clone()));
    }
    let again = w.take_alarms();
    assert_eq!(again.iter().filter(|a| a.code == FLOOR_CODE).count(), 1, "{again:?}");
    assert_eq!(again.iter().find(|a| a.code == FLOOR_CODE).map(|a| (a.hour.as_str(), a.k)), Some(("2026-10-03T14", 51)), "the run's count, at the hour's first discard");
    w.finish();
    assert_eq!(w.alarms.iter().filter(|a| a.code == FLOOR_CODE).count(), 2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_floor_is_on_the_decode_share_and_stays_silent_on_a_terminal_that_works() {
    let d = tempdir();
    let mut w = DriftWatch::new(floor_cfg(), &d);
    // a terminal that decodes most of its trades: Padre's own healthy mix was 3,837 triggers
    // to 699 `unknown` (85%), Axiom's 8,281 to 1,591 (84%) [counters of 2026-09-20/21]
    for i in 0..100 {
        if i % 5 == 0 {
            w.note_discard("T01", "axiom", "unknown", Some(sample("s")));
        } else {
            w.note_trigger("T01", "axiom");
        }
    }
    assert!(w.take_alarms().is_empty(), "20 unknown against 80 triggers: 80% decoded");
    // `unknown` counts toward the floor as `layout_drift` does, and it is the SHARE that
    // decides: 12 undecodable against 11 decoded is 48%
    for _ in 0..11 {
        w.note_trigger("T01", "gmgn");
    }
    for i in 0..11 {
        w.note_discard("T01", "gmgn", if i % 2 == 0 { "unknown" } else { "layout_drift" }, None);
    }
    assert!(w.take_alarms().is_empty(), "11 of 22 decoded is not below the 50% floor");
    w.note_discard("T01", "gmgn", "unknown", None);
    let fired = w.take_alarms();
    assert_eq!(fired.len(), 1);
    assert_eq!((fired[0].terminal.as_str(), fired[0].k, fired[0].n), ("gmgn", 12, 23));
    assert_eq!(fired[0].reason, "unknown", "the larger of the two reasons names it (7 unknown, 5 layout_drift)");
    // a classification is not an outage: non-SOL quotes, routers, percentage sells never count
    for _ in 0..500 {
        w.note_discard("T01", "pump-mobile", "percentage_sell", None);
        w.note_discard("T01", "direct", "non_wsol_quote", None);
        w.note_discard("T01", "jupiter", "router", None);
    }
    assert!(w.take_alarms().is_empty());
    // duplicates and ignores are not decodes: they do not lift the share
    for _ in 0..10 {
        w.note_discard("T01", "padre", "layout_drift", None);
        w.note_decoded("T01", "padre");
        w.note_decoded("T01", "padre");
    }
    assert_eq!(w.take_alarms().iter().filter(|a| a.terminal == "padre").count(), 1, "20 duplicates beside 10 discards are still 0 decoded");
    // 0 = off
    let mut off = floor_cfg();
    off.floor_min_discards = 0;
    let mut w = DriftWatch::new(off, &d);
    for _ in 0..100 {
        w.note_discard("T01", "padre", "layout_drift", None);
    }
    assert!(w.take_alarms().is_empty());
    // and the hourly alarm is untouched by it: 100 `layout_drift` are not a watched reason
    w.finish();
    assert!(w.alarms.is_empty(), "{:?}", w.alarms);
    let _ = std::fs::remove_dir_all(&d);
}

fn tempdir() -> PathBuf {
    let p = std::env::temp_dir().join(format!("hft_drift_{}_{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = std::fs::create_dir_all(&p);
    p
}
