//! `hft-replay-join` — the named checks of bot/SPEC.md §10.12, run against the binary itself.
//!
//! The fixture is two lines of a real step-3 replay's `paper_positions_*.jsonl` (the same trigger
//! at both paper sizes).  The row and the tail the join needs are BUILT FROM THAT LINE's own
//! vectors, so the curve-state comparison of §11 must come out at **0 integer mismatches** — what
//! is under test is the join and the position-1 re-valuation, not the data.

use std::io::Write;
use std::process::Command;

use hft_bot::paper::PaperLine;
use serde_json::json;

const BIN: &str = env!("CARGO_BIN_EXE_hft-replay-join");
const PAPER: &str = "tests/fixtures/paper_positions_sample.jsonl";

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("hft-join-{}-{}", std::process::id(), name));
    std::fs::create_dir_all(&d).expect("tmp dir");
    d
}

fn run(args: &[&str]) -> (String, bool) {
    let out = Command::new(BIN).args(args).output().expect("hft-replay-join runs");
    (String::from_utf8_lossy(&out.stdout).to_string(), out.status.success())
}

fn lines() -> Vec<PaperLine> {
    std::fs::read_to_string(PAPER)
        .expect("paper fixture")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("paper line"))
        .collect()
}

/// §11's replay-clean row: a file against itself is **0 differing lines**, and one changed byte
/// is found and reported.
#[test]
fn diff_is_zero_on_identical_files_and_finds_a_change() {
    let (out, ok) = run(&["--diff", PAPER, PAPER]);
    assert!(ok, "identical files exit 0");
    assert!(out.contains("differ 0"), "{out}");

    let dir = tmp("diff");
    let changed = dir.join("changed.jsonl");
    let text = std::fs::read_to_string(PAPER).unwrap();
    let mut f = std::fs::File::create(&changed).unwrap();
    f.write_all(text.replace("\"class_ix\":0", "\"class_ix\":1").as_bytes()).unwrap();
    drop(f);
    let (out, ok) = run(&["--diff", PAPER, changed.to_str().unwrap()]);
    assert!(!ok, "a difference exits non-zero");
    assert!(out.contains("differ 2"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// §8.4: the paired table prints one row per (lane, class, arm, protect, size, timing) with n.
#[test]
fn paired_prints_the_table_with_n() {
    let (out, ok) = run(&["--paired", PAPER]);
    assert!(ok);
    assert!(out.contains("positions used 2"), "{out}");
    // the base arm against itself is exactly 0, which is what makes the table readable
    let flip = out.lines().find(|l| l.contains(" flip ") && l.contains(" true ") && l.contains(" live ")).expect("a flip row");
    assert!(flip.contains("0.00000"), "{flip}");
    // every arm of §8.3 × protect × 2 sizes × 2 timings
    for arm in ["flip", "hold5", "hold6", "flow_all", "green1"] {
        assert_eq!(out.lines().filter(|l| l.contains(&format!(" {arm} "))).count(), 8, "arm {arm}: 2 protect × 2 sizes × 2 timings\n{out}");
    }
    assert!(out.contains("scenario B ="), "{out}");
}

/// The join of §11: the paper position's own vectors against a row (k ≤ 20) and a tail (21..90)
/// built from them — **0 integer mismatches** — and the arms re-valued at `positions["1"]`.
#[test]
fn join_matches_the_row_vectors_and_revalues_at_position_1() {
    let ls = lines();
    let l = &ls[0];
    let dir = tmp("join");
    let rows = dir.join("triggers_test.jsonl");
    let tails = dir.join("tails_test.jsonl");
    // the archive's own units: `buys_all_k` / `sells_all_k` are SOL on the 1e-6 grid
    let sol6 = |v: &[u64], a: usize, b: usize| -> Vec<f64> { v[a..b].iter().map(|x| (*x as f64 / 1e3).round() / 1e6).collect() };
    let row = json!({
        "lane": "W", "m": l.mint.to_string(), "s": l.slot, "lead_u": l.lead.to_string(), "lead_txi": l.lead_txi,
        "venue": "pump_curve", "hot": true, "creator": l.creator.to_string(),
        "vs_end_k": &l.vs_end_k[..21], "vt_end_k": &l.vt_end_k[..21],
        "buys_all_k": sol6(&l.buys_all_k, 0, 21), "sells_all_k": sol6(&l.sells_all_k, 0, 21),
        "lead_sell_lam_k": &l.lead_sell_lam_k[..21], "creator_sell_lam_k": &l.creator_sell_lam_k[..21],
        "n_trades_k": &l.n_trades_k[..21], "complete_20": false,
        "positions": {
            "0": { "vs": l.vs_fill, "vt": l.vt_fill },
            // position 1 is behind one further buy: a different fill, so the re-valuation moves
            "1": { "vs": l.vs_fill + 500_000_000u64, "vt": l.vt_fill - 1_000_000_000u64 },
        },
    });
    let tail = json!({
        "lane": "W", "m": l.mint.to_string(), "s": l.slot, "lead_u": l.lead.to_string(), "lead_txi": l.lead_txi,
        "k0": 21, "k1": 90, "complete_slot": Option::<u64>::None,
        "vs_end_k": &l.vs_end_k[21..], "vt_end_k": &l.vt_end_k[21..],
        "buys_all_k": sol6(&l.buys_all_k, 21, l.buys_all_k.len()), "sells_all_k": sol6(&l.sells_all_k, 21, l.sells_all_k.len()),
        "lead_sell_lam_k": &l.lead_sell_lam_k[21..], "creator_sell_lam_k": &l.creator_sell_lam_k[21..],
        "n_trades_k": &l.n_trades_k[21..],
    });
    std::fs::write(&rows, format!("{row}\n")).unwrap();
    std::fs::write(&tails, format!("{tail}\n")).unwrap();

    let (out, ok) = run(&["--paper", PAPER, "--rows", rows.to_str().unwrap(), "--tails", tails.to_str().unwrap()]);
    assert!(ok, "{out}");
    assert!(out.contains("rows read 1, joined 1"), "{out}");
    assert!(out.contains("integer vector mismatches 0"), "{out}");
    assert!(out.contains("re-valued at fill position 1"), "{out}");
    // the re-valuation used the OTHER reserves, so the base arm's own level moved
    let at1 = out.split("re-valued at fill position 1").nth(1).unwrap_or_default();
    assert!(at1.contains("flip"), "the table is printed at position 1\n{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// §11's recognition row is **rows → decisions**: a lane-W row on the list snapshot that the bot
/// produced no decision for must be COUNTED and NAMED, not pruned.  The same run checks that a
/// class mismatch is counted in both directions (`EXIT_CRITERION.md:28`).
#[test]
fn recognition_counts_a_row_the_bot_never_decided() {
    let ls = lines();
    let l = &ls[0];
    let dir = tmp("recognition");
    let (rows, decisions, list) = (dir.join("triggers_test.jsonl"), dir.join("decisions.jsonl"), dir.join("follow_list.json"));
    let missed_lead = "So11111111111111111111111111111111111111112";
    let row_of = |lead: &str, slot: u64| {
        json!({
            "lane": "W", "m": l.mint.to_string(), "s": slot, "lead_u": lead, "lead_txi": l.lead_txi,
            "venue": "pump_curve", "hot": true, "creator": l.creator.to_string(),
            "positions": { "0": { "vs": l.vs_fill, "vt": l.vt_fill } },
        })
    };
    std::fs::write(&rows, format!("{}\n{}\n", row_of(&l.lead.to_string(), l.slot), row_of(missed_lead, l.slot))).unwrap();
    // one decision, on the first row only, and with NO engine class although the row says `hot`
    let d = json!({
        "seq": 1, "ev": "decision", "lane": "W", "mint": l.mint.to_string(), "slot": l.slot,
        "lead": l.lead.to_string(), "lead_txi": l.lead_txi, "terminal": "direct", "decision": "skip",
        "txi_known": true,
    });
    std::fs::write(&decisions, format!("{d}\n")).unwrap();
    let entry = |a: &str| json!({ "address": a, "role": "wallet", "class": "hot", "group": "g", "status": "confirmed" });
    std::fs::write(&list, json!({ "generated_at": "", "slot": 0, "entries": [entry(&l.lead.to_string()), entry(missed_lead)] }).to_string()).unwrap();

    let (out, ok) = run(&["--decisions", decisions.to_str().unwrap(), "--rows", rows.to_str().unwrap(), "--list", list.to_str().unwrap()]);
    assert!(ok, "{out}");
    assert!(out.contains("1/2 have a decision line = 50.00%"), "the missed row is in the denominator\n{out}");
    assert!(out.contains(&format!("MISSED: {} {} lead {missed_lead}", l.mint, l.slot)), "the miss is named\n{out}");
    // the row says `hot`, the bot produced no engine class: a mismatch, and in that direction
    assert!(out.contains("row classed where the bot did not 1"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
