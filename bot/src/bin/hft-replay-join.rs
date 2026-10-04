//! `hft-replay-join` — the archive decision-replay tool of bot/SPEC.md §10.12.
//!
//! Three jobs, none of which touches the chain, the archive (read-only) or the bot's own run:
//!
//! * `--diff A B` — the replay-clean criterion of §11: two `decisions_*.jsonl` / `intents_*.jsonl`
//!   compared line for line.  **0 differing lines** is the pass.
//! * `--paired PAPER.jsonl` — the §8.4 comparison: per (arm, protect, size, timing) the mean of
//!   `arm − base` per SOL with the CR1 coin-clustered SE (`studylib.py:75-84`), n, discordant, both
//!   halves of the run by time, and the arm's own level after landing-cost scenario B.
//! * the join — `--decisions`/`--paper` against the scorer's rows and tails of the same hours on
//!   `(lane, m, s, lead_u, lead_txi)` (`facts/streams.md:284`), reporting the §11 fields, and the
//!   **position-1 re-valuation** every engine figure is stated at (`list_and_engine.md:205-209`):
//!   the arms re-run on the joined row's `positions["1"]` reserves and its own slot vectors.
//!
//! Every figure prints n and its SE; nothing here adopts anything — §11's rules do, by hand.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use clap::Parser;
use serde_json::Value;

use hft_bot::decide::engine_class_of;
use hft_bot::engine_json::EngineConfig;
use hft_bot::exit_loop::SlotObs;
use hft_bot::list::{ListSnapshot, Role2};
use hft_bot::paper::{self, Arm, ArmSpec, PaperLine};
use hft_bot::types::Lane;

const HORIZON_K: usize = paper::HORIZON_K;

#[derive(Parser, Debug)]
#[command(name = "hft-replay-join", about = "SPEC §10.12: replay-clean diff, the paired arm table, and the scorer-row join")]
struct Cli {
    /// two JSONL files to compare line for line (the §11 replay-clean criterion)
    #[arg(long, num_args = 2, value_names = ["A", "B"])]
    diff: Option<Vec<PathBuf>>,
    /// `paper_positions_<stamp>.jsonl`: print the §8.4 paired table
    #[arg(long)]
    paired: Option<PathBuf>,
    /// `decisions_<stamp>.jsonl` for the join
    #[arg(long)]
    decisions: Option<PathBuf>,
    /// `paper_positions_<stamp>.jsonl` for the join (the curve-state and re-valuation rows)
    #[arg(long)]
    paper: Option<PathBuf>,
    /// the scorer's row files (`triggers_*.jsonl[.gz]`), read-only
    #[arg(long, num_args = 1..)]
    rows: Vec<PathBuf>,
    /// the scorer's tail files (`tails_*.jsonl[.gz]`), read-only
    #[arg(long, num_args = 1..)]
    tails: Vec<PathBuf>,
    /// the follow-list snapshot the run used (`follow_list.json`): the DENOMINATOR of §11's
    /// recognition row — "every lane-W row whose `lead_u` is on the list snapshot at `s`"
    #[arg(long)]
    list: Option<PathBuf>,
    /// the engine JSON the run pinned (`FINAL_MATH_ENGINE.json`): §11's `act` and exit-base rows,
    /// and the protect thresholds the position-1 re-valuation must re-use
    #[arg(long)]
    engine: Option<PathBuf>,
    /// the run's own slot window for the recognition row.  The default is the span of the decision
    /// lines themselves, which cannot see a row BEFORE the first decision or AFTER the last one —
    /// pass the run's real first/last slot (`run_summary.json`) to close those two edges.
    #[arg(long, num_args = 2, value_names = ["LO", "HI"])]
    window: Option<Vec<u64>>,
    /// how many differing lines `--diff` prints
    #[arg(long, default_value_t = 5)]
    show: usize,
    /// only these lanes in the paired table (`W`, `C`)
    #[arg(long)]
    lane: Option<String>,
}

fn main() {
    let cli = Cli::parse();
    let mut any = false;
    let mut bad = false;
    if let Some(files) = &cli.diff {
        any = true;
        bad |= diff(&files[0], &files[1], cli.show);
    }
    if let Some(p) = &cli.paired {
        any = true;
        let lines = read_paper(p);
        println!("# paired arms (SPEC §8.4) — {} paper positions from {}", lines.len(), p.display());
        paired_table(&lines, cli.lane.as_deref(), "as run, fill position 0");
    }
    if cli.decisions.is_some() || cli.paper.is_some() {
        any = true;
        join(&cli);
    }
    if !any {
        eprintln!("nothing to do: pass --diff A B, --paired FILE, or --decisions/--paper with --rows/--tails");
        std::process::exit(2);
    }
    if bad {
        std::process::exit(1);
    }
}

// ------------------------------------------------------------------ --diff (§11 replay-clean)

/// Line-for-line comparison.  Prints `differ N` and the first `show` differences; returns true
/// when the two files are not identical.
fn diff(a: &Path, b: &Path, show: usize) -> bool {
    let (la, lb) = (lines_of(a), lines_of(b));
    let n = la.len().max(lb.len());
    let mut differ = 0usize;
    for i in 0..n {
        let (x, y) = (la.get(i), lb.get(i));
        if x != y {
            differ += 1;
            if differ <= show {
                println!("line {}:", i + 1);
                println!("  a: {}", x.map(String::as_str).unwrap_or("<absent>"));
                println!("  b: {}", y.map(String::as_str).unwrap_or("<absent>"));
            }
        }
    }
    println!("# diff {} vs {}", a.display(), b.display());
    println!("lines a {} b {} differ {}", la.len(), lb.len(), differ);
    differ > 0
}

fn lines_of(p: &Path) -> Vec<String> {
    let f = File::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    BufReader::new(f).lines().map_while(Result::ok).collect()
}

// ------------------------------------------------------------------ the paired table (§8.4)

fn read_paper(p: &Path) -> Vec<PaperLine> {
    let f = File::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    BufReader::new(f)
        .lines()
        .map_while(Result::ok)
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| match serde_json::from_str::<PaperLine>(&l) {
            Ok(v) => Some(v),
            Err(e) => {
                eprintln!("skipping a paper line: {e}");
                None
            }
        })
        // review batch 9 (2026-10-04): the arm set on our OWN landed buys (`paper_live_fill`,
        // live runs) is another population on another fill — never part of §8.4's table or of
        // the join against the scorer's rows; `scripts/analysis/arms_report.py` reads it
        // review batch 10: nor are the copies of triggers skipped only for the coin's age
        // (`paper_age_out`) — a population the engine does not act on, read apart by the report
        .filter(|l| l.ev != "paper_live_fill" && l.ev != "paper_age_out")
        .collect()
}

/// One row of the table: `(lane, class, arm, protect, size, timing)`.
#[derive(Debug, Default)]
struct Cell {
    d: Vec<f64>,
    g: Vec<String>,
    slot: Vec<u64>,
    /// the arm's own level per SOL (for the scenario-B line)
    level: Vec<f64>,
    censored: usize,
}

/// The §8.4 comparison.  `base` is the position's OWN acting exit (`base_arm`) with protect on:
/// what the engine would do today, which is what an adoption has to beat (§11).
fn paired_table(lines: &[PaperLine], lane_filter: Option<&str>, what: &str) {
    let mut cells: BTreeMap<(String, String, String, bool, u64, &'static str), Cell> = BTreeMap::new();
    let mut skipped_broken = 0usize;
    let mut skipped_gap = 0usize;
    // `(A, B)` of the engine JSON's landing-cost scenarios, SOL per position.  BOTH are needed:
    // the arms' own P&L already books scenario A (`paper.rs:346` charges `TIP_BUY + BASE_FEE +
    // n_sells × (TIP_SELL + BASE_FEE)` = 0.00211 on a single-sale arm, the study's `STUDY`
    // constant), and the study charges a scenario by REPLACING that booking, not by adding to it —
    // `research/docs/study_final/results/19_exits_after_costs/costs.py:34-35`:
    // `after_pump = net + STUDY / S`, then `after_scenario = after_pump − v / S` (its RESULT.md:10
    // prints the raw held-out +0.13667 unchanged under the column "A study minimum").
    let mut scenarios: Option<(f64, f64)> = None;
    let mut used = 0usize;
    for l in lines {
        if let Some(f) = lane_filter {
            if format!("{:?}", l.lane) != f {
                continue;
            }
        }
        if l.broken || l.arms.is_empty() {
            skipped_broken += 1;
            continue;
        }
        if l.censored {
            // §3.4: a gap-voided window is reported apart, never priced into the figure
            skipped_gap += 1;
            continue;
        }
        let Some(base) = l.arm(&l.base_arm, true) else { continue };
        if scenarios.is_none() {
            let a = l.scenarios.iter().find(|(k, _)| k.starts_with('A')).map(|(_, v)| *v);
            let b = l.scenarios.iter().find(|(k, _)| k.starts_with('B')).map(|(_, v)| *v);
            if let (Some(a), Some(b)) = (a, b) {
                scenarios = Some((a, b));
            }
        }
        used += 1;
        let class = l.engine_class.clone().unwrap_or_else(|| l.class.clone());
        for a in &l.arms {
            for (timing, av, bv) in [
                ("replay", a.per_sol_replay(l.size_lamports), base.per_sol_replay(l.size_lamports)),
                ("live", a.per_sol_live(l.size_lamports), base.per_sol_live(l.size_lamports)),
            ] {
                let c = cells
                    .entry((format!("{:?}", l.lane), class.clone(), a.id.clone(), a.protect, l.size_lamports / 1_000_000_000, timing))
                    .or_default();
                c.d.push(av - bv);
                c.level.push(av);
                c.g.push(l.mint.to_string());
                c.slot.push(l.slot);
                if a.censored {
                    c.censored += 1;
                }
            }
        }
    }
    match scenarios {
        Some((a, b)) => println!(
            "positions used {used}, voided by a broken slot {skipped_broken}, touched by a gap {skipped_gap}; \
             scenario A = {a:.6} (already booked in every arm's P&L), scenario B = {b:.6} SOL per position — \
             'after B' charges B INSTEAD of A ({what})"
        ),
        None => println!(
            "positions used {used}, voided by a broken slot {skipped_broken}, touched by a gap {skipped_gap}; \
             NO landing-cost scenarios on these lines (the engine JSON carried no \
             `session3_exploratory.landing_cost_scenarios`): the 'after B' column is UNMEASURED, not 0 ({what})"
        ),
    }
    println!("{:<5} {:<10} {:<9} {:<8} {:<5} {:<7} {:>8} {:>9} {:>6} {:>5} {:>6} {:>10} {:>10} {:>11} {:>11}", "lane", "class", "arm", "protect", "size", "timing", "mean", "se", "t", "n", "clust", "disc", "cens", "arm/SOL", "after B");
    for ((lane, class, arm, protect, size, timing), c) in &cells {
        let Some(p) = paper::cr1_mean(&c.d, &c.g) else { continue };
        let level = c.level.iter().sum::<f64>() / c.level.len() as f64;
        // the scenario cost is per POSITION, so it cancels in the paired difference and moves the
        // arm's own level (§11: "≥ 0 after scenario B").  `level` already carries scenario A
        // (`paper.rs:346`), so B REPLACES it: `level + (A − B) / size`, never `level − B / size`,
        // which would charge the buy tip and the base fees twice.
        let after_b = scenarios.map(|(a, b)| level + (a - b) / (*size as f64)).unwrap_or(f64::NAN);
        let (h1, h2) = halves(c);
        println!(
            "{lane:<5} {class:<10} {arm:<9} {:<8} {size:<5} {timing:<7} {:>8.5} {:>9.5} {:>6.2} {:>5} {:>6} {:>10} {:>10} {:>11.5} {:>11.5}   halves {:.5} / {:.5}",
            protect,
            p.mean,
            p.se.unwrap_or(f64::NAN),
            p.t().unwrap_or(f64::NAN),
            p.n,
            p.clusters,
            p.discordant,
            c.censored,
            level,
            after_b,
            h1,
            h2,
        );
    }
    if cells.is_empty() {
        println!("(no paired rows: no paper position carried arms)");
    }
}

/// The run split in two by time (the entry slot), each half's own mean (§11: "positive in both").
fn halves(c: &Cell) -> (f64, f64) {
    if c.slot.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let mut s = c.slot.clone();
    s.sort_unstable();
    let mid = s[s.len() / 2];
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for (d, slot) in c.d.iter().zip(c.slot.iter()) {
        if *slot <= mid {
            a.push(*d)
        } else {
            b.push(*d)
        }
    }
    let mean = |v: &Vec<f64>| if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 };
    (mean(&a), mean(&b))
}

// ------------------------------------------------------------------ the join (§11)

type Key = (String, String, u64, String, u32);

fn key_of(v: &Value, lane: &str, mint: &str, slot: &str, lead: &str, txi: &str) -> Option<Key> {
    Some((
        v[lane].as_str()?.to_string(),
        v[mint].as_str()?.to_string(),
        v[slot].as_u64()?,
        v[lead].as_str()?.to_string(),
        v[txi].as_u64()? as u32,
    ))
}

fn read_jsonl(p: &Path) -> Vec<Value> {
    let f = File::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let r: Box<dyn Read> = if p.extension().is_some_and(|e| e == "gz") { Box::new(flate2::read::GzDecoder::new(f)) } else { Box::new(f) };
    BufReader::new(r).lines().map_while(Result::ok).filter_map(|l| serde_json::from_str(&l).ok()).collect()
}

/// What the row pass counts for §11's recognition row, INDEPENDENTLY of the bot's own keys: a
/// lane-W row inside the run's slot window whose `lead_u` is on the list snapshot is *eligible*,
/// whether or not the bot produced a decision for it.  Without this the recognition figure is
/// rows-that-were-found ÷ rows-that-were-found, and a trigger the bot missed leaves no trace.
struct Eligible<'a> {
    /// the run's slot window `[lo, hi]`, from the decision lines themselves
    window: (u64, u64),
    /// addresses listed as WALLETS in the run's list snapshot; `None` = no `--list`, row unmeasured
    wallets: Option<&'a BTreeSet<String>>,
    /// every eligible key seen, in file order
    keys: Vec<Key>,
}

/// Streams one row/tail file and keeps ONLY the lines whose key is wanted (the archive files are
/// 10–17 MB compressed; nothing else may stay in memory on this box).  The same pass collects
/// §11's recognition denominator when `elig` is given.
fn collect_wanted(files: &[PathBuf], wanted: &BTreeSet<Key>, out: &mut HashMap<Key, Value>, mut elig: Option<&mut Eligible>) -> usize {
    let mut seen = 0usize;
    for p in files {
        let f = match File::open(p) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("{}: {e}", p.display());
                continue;
            }
        };
        let r: Box<dyn Read> = if p.extension().is_some_and(|e| e == "gz") { Box::new(flate2::read::GzDecoder::new(f)) } else { Box::new(f) };
        for line in BufReader::new(r).lines().map_while(Result::ok) {
            if line.trim().is_empty() {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            seen += 1;
            if let Some(k) = key_of(&v, "lane", "m", "s", "lead_u", "lead_txi") {
                if let Some(e) = elig.as_deref_mut() {
                    if let Some(w) = e.wallets {
                        if k.0 == "W" && k.2 >= e.window.0 && k.2 <= e.window.1 && w.contains(&k.3) {
                            e.keys.push(k.clone());
                        }
                    }
                }
                if wanted.contains(&k) {
                    out.insert(k, v);
                }
            }
        }
    }
    seen
}

fn join(cli: &Cli) {
    let decisions: Vec<Value> = cli.decisions.as_ref().map(|p| read_jsonl(p)).unwrap_or_default();
    let paper_lines: Vec<PaperLine> = cli.paper.as_ref().map(|p| read_paper(p)).unwrap_or_default();
    println!("# join (SPEC §11) — {} decision lines, {} paper positions", decisions.len(), paper_lines.len());
    let engine = load_engine(cli.engine.as_deref());
    let wallets = load_listed_wallets(cli.list.as_deref());

    let mut wanted: BTreeSet<Key> = BTreeSet::new();
    let mut window: Option<(u64, u64)> = None;
    for d in &decisions {
        if let Some(k) = key_of(d, "lane", "mint", "slot", "lead", "lead_txi") {
            window = Some(match window {
                None => (k.2, k.2),
                Some((lo, hi)) => (lo.min(k.2), hi.max(k.2)),
            });
            wanted.insert(k);
        }
    }
    for l in &paper_lines {
        window = Some(match window {
            None => (l.slot, l.slot),
            Some((lo, hi)) => (lo.min(l.slot), hi.max(l.slot)),
        });
        wanted.insert(l.key());
    }
    if let Some(w) = &cli.window {
        window = Some((w[0], w[1]));
    }
    // the bot's own count of frames with no `transactionIndex` (both sides spell that key `0`
    // now — `types::join_txi` — so the population is visible instead of silently unjoinable)
    let missing_txi_decisions = decisions.iter().filter(|d| d["txi_known"] == Value::Bool(false)).count();
    let missing_txi_paper = paper_lines.iter().filter(|l| !l.txi_known).count();

    let mut elig = Eligible { window: window.unwrap_or((u64::MAX, 0)), wallets: wallets.as_ref(), keys: Vec::new() };
    let mut rows: HashMap<Key, Value> = HashMap::new();
    let rows_seen = collect_wanted(&cli.rows, &wanted, &mut rows, Some(&mut elig));
    let mut tails: HashMap<Key, Value> = HashMap::new();
    let tails_seen = collect_wanted(&cli.tails, &wanted, &mut tails, None);
    println!("rows read {rows_seen}, joined {}; tails read {tails_seen}, joined {}", rows.len(), tails.len());
    println!("frames with no transactionIndex (written as lead_txi 0, the scorer's spelling): decisions {missing_txi_decisions}, paper {missing_txi_paper}");
    if rows.is_empty() {
        println!(
            "NO OVERLAP: the run's hours and the row files' hours do not meet.  §11's decisions-vs-study row\n\
             needs the scorer running with --record-triggers during the shadow window (the user's go)."
        );
    }

    recognition_row(&decisions, &elig, window);
    class_and_r1_rows(&decisions, &rows, engine.as_ref());
    curve_state_and_revaluation(cli, &paper_lines, &rows, &tails, engine.as_ref());
}

/// §11's recognition row, in the direction the criterion states it: **rows → decisions**.  The
/// denominator is every lane-W row of the run's slot window whose `lead_u` is on the list
/// snapshot; the numerator is how many of those the bot wrote a decision line for.  Counting the
/// other way (decisions that found a row) cannot see a trigger the bot missed, which is the whole
/// failure the criterion exists to catch (`EXIT_CRITERION.md:28`).
fn recognition_row(decisions: &[Value], elig: &Eligible, window: Option<(u64, u64)>) {
    let Some(w) = elig.wallets else {
        println!("recognition: UNMEASURED — pass --list <the run's follow_list.json> for §11's denominator");
        return;
    };
    let Some((lo, hi)) = window else {
        println!("recognition: UNMEASURED — no decision line carried a slot, so the run's window is unknown");
        return;
    };
    let seen: BTreeSet<Key> = decisions.iter().filter_map(|d| key_of(d, "lane", "mint", "slot", "lead", "lead_txi")).collect();
    let mut eligible: BTreeSet<Key> = BTreeSet::new();
    for k in &elig.keys {
        eligible.insert(k.clone());
    }
    let misses: Vec<&Key> = eligible.iter().filter(|k| !seen.contains(*k)).collect();
    let n = eligible.len();
    let got = n - misses.len();
    let pct = if n == 0 { f64::NAN } else { 100.0 * got as f64 / n as f64 };
    println!("recognition (lane-W rows on the list, slots {lo}..{hi}, {} listed wallets): {got}/{n} have a decision line = {pct:.2}% (100% required)", w.len());
    for k in misses.iter().take(20) {
        println!("  MISSED: {} {} lead {} txi {}", k.1, k.2, k.3, k.4);
    }
    if misses.len() > 20 {
        println!("  … and {} more", misses.len() - 20);
    }
}

/// The class, `act` and `R1` rows of §11, on the decisions that found their row.
fn class_and_r1_rows(decisions: &[Value], rows: &HashMap<Key, Value>, engine: Option<&EngineConfig>) {
    let mut joined = 0usize;
    // both directions of a class mismatch, never silenced: the bot said a class the row does not
    // carry, or the row carries one the bot did not produce
    let (mut mism_bot_extra, mut mism_row_extra, mut mism_other) = (0usize, 0usize, 0usize);
    let mut act_agree = (0usize, 0usize);
    let mut r1_exact: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut shown = 0usize;
    for d in decisions {
        let Some(k) = key_of(d, "lane", "mint", "slot", "lead", "lead_txi") else { continue };
        let Some(row) = rows.get(&k) else { continue };
        joined += 1;
        // The ROW's class mapped through the SAME table as the bot's (`decide::engine_class_of`,
        // SPEC §10.4 `strong_creator_maps_to_good`) — comparing a mapped value against a raw one
        // made every lane-C `strong` row a mismatch although the bot behaved exactly as specified.
        let (lane, row_class) = if k.0 == "W" {
            (Lane::W, if row["hot"].as_bool().unwrap_or(false) { Some("hot") } else { None })
        } else {
            (Lane::C, engine_class_of(Lane::C, row["creator_class"].as_str().unwrap_or(""), None))
        };
        let bot_class = d["engine_class"].as_str();
        let same = match (bot_class, row_class) {
            (Some(b), Some(r)) => b == r,
            (None, None) => true,
            _ => false,
        };
        if !same {
            match (bot_class, row_class) {
                (Some(_), None) => mism_bot_extra += 1,
                (None, Some(_)) => mism_row_extra += 1,
                _ => mism_other += 1,
            }
            if shown < 20 {
                shown += 1;
                println!("  class mismatch on {} {}: bot {:?}, row {:?}", k.1, k.2, bot_class, row_class);
            }
        }
        // §10.12's `act`: what the engine's own class row says versus what the bot decided
        if let (Some(e), Some(rc)) = (engine, row_class) {
            if let Some(er) = e.row(lane, rc) {
                let acted = d["decision"].as_str() == Some("act");
                act_agree.1 += 1;
                if acted == er.act {
                    act_agree.0 += 1;
                }
            }
        }
        // `R1` integer-equal to `positions["0"].vs/vt` (Axiom within ±1, `terminals.md:194-198`)
        if let Some(r1) = d["r1"].as_array() {
            let terminal = d["terminal"].as_str().unwrap_or("?").to_string();
            let (vs, vt) = (r1[0].as_u64().unwrap_or(0), r1[1].as_u64().unwrap_or(0));
            let (pvs, pvt) = (row["positions"]["0"]["vs"].as_u64().unwrap_or(0), row["positions"]["0"]["vt"].as_u64().unwrap_or(0));
            let tol = if terminal == "axiom" { 1 } else { 0 };
            let ok = vs.abs_diff(pvs) <= tol && vt.abs_diff(pvt) <= tol;
            let e = r1_exact.entry(terminal).or_insert((0, 0));
            e.1 += 1;
            if ok {
                e.0 += 1;
            }
        }
    }
    let total = mism_bot_extra + mism_row_extra + mism_other;
    println!(
        "decisions joined to a row {joined}; engine-class mismatches {total} (0 required) — bot classed where the row does not {mism_bot_extra}, row classed where the bot did not {mism_row_extra}, different names {mism_other}"
    );
    match engine {
        Some(_) => println!("  act agrees with the engine's own class row: {}/{}", act_agree.0, act_agree.1),
        None => println!("  act: UNMEASURED — pass --engine <FINAL_MATH_ENGINE.json>"),
    }
    for (t, (ok, n)) in &r1_exact {
        println!("  R1 vs positions[\"0\"] — {t}: {ok}/{n} equal");
    }
}

/// The curve-state row of §11 (gap-touched windows voided on BOTH sides, exactly as the paired
/// table voids them), the exit-base row, and the position-1 re-valuation.
fn curve_state_and_revaluation(cli: &Cli, paper_lines: &[PaperLine], rows: &HashMap<Key, Value>, tails: &HashMap<Key, Value>, engine: Option<&EngineConfig>) {
    let mut vec_rows = 0usize;
    let mut vec_mismatch = 0usize;
    let mut voided = 0usize;
    let mut no_tail = 0usize;
    let mut base_ok: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut revalued: Vec<PaperLine> = Vec::new();
    for l in paper_lines {
        let Some(row) = rows.get(&l.key()) else { continue };
        let tail = tails.get(&l.key());
        if tail.is_none() {
            no_tail += 1;
        }
        // §11 / EXIT_CRITERION §1: "gap-touched windows voided on BOTH sides".  A window the run
        // flagged `censored` (a stream gap crossed it) or `broken` never enters the figure — the
        // same rule `paired_table` applies at :162-166.
        if l.censored || l.broken {
            voided += 1;
        } else {
            vec_rows += 1;
            let (mism, detail) = compare_vectors(l, row, tail);
            vec_mismatch += mism;
            if mism > 0 {
                println!("  vectors differ on {} {}: {detail}", l.mint, l.slot);
            }
        }
        // §11's "exit base per class equals the engine's (`flip` W, `hold5` C)"
        if let Some(e) = engine {
            let class = l.engine_class.clone().unwrap_or_else(|| l.class.clone());
            if let Some(er) = e.row(l.lane, &class) {
                let want = paper::base_arm_id(&e.exit_spec(er));
                let c = base_ok.entry(format!("{:?} {}", l.lane, class)).or_insert((0, 0));
                c.1 += 1;
                if l.base_arm == want {
                    c.0 += 1;
                } else {
                    println!("  exit base on {} {}: bot {}, engine {want}", l.mint, l.slot, l.base_arm);
                }
            }
        }
        if let Some(r) = revalue_at_position_1(l, row, tail, engine) {
            revalued.push(r);
        }
    }
    println!(
        "paper positions compared {vec_rows}; integer vector mismatches {vec_mismatch} (0 required on gap-free windows); \
         voided on both sides (gap or broken) {voided}; joined with NO tail {no_tail} (their k = 21..90 is not compared)"
    );
    match engine {
        Some(_) => {
            for (c, (ok, n)) in &base_ok {
                println!("  exit base — {c}: {ok}/{n} equal to the engine's");
            }
        }
        None => println!("  exit base: UNMEASURED — pass --engine <FINAL_MATH_ENGINE.json>"),
    }
    if !revalued.is_empty() {
        println!("\n# the same arms re-valued on the row's positions[\"1\"] reserves and its own vectors (§8.3, §11)");
        paired_table(&revalued, cli.lane.as_deref(), "re-valued at fill position 1");
    }
}

/// The engine JSON the run pinned, or `None` (its rows then print UNMEASURED, never a silent 0).
fn load_engine(path: Option<&Path>) -> Option<EngineConfig> {
    let p = path?;
    match EngineConfig::load(p) {
        Ok(e) => Some(e),
        Err(e) => {
            eprintln!("--engine {}: {e}", p.display());
            None
        }
    }
}

/// The addresses listed as WALLETS in the run's list snapshot (§11's recognition denominator).
fn load_listed_wallets(path: Option<&Path>) -> Option<BTreeSet<String>> {
    let p = path?;
    match ListSnapshot::load(p, 0) {
        Ok(s) => Some(s.entries.iter().filter(|e| e.role == Role2::Wallet).map(|e| e.address.to_string()).collect()),
        Err(e) => {
            eprintln!("--list {}: {e}", p.display());
            None
        }
    }
}

/// `vs_end_k, vt_end_k, buys_all_k, sells_all_k, lead_sell_lam_k, creator_sell_lam_k` for k ≤ 90
/// against the row (k ≤ 20) and the tail (21..90) — §11's "0 integer mismatches".
fn compare_vectors(l: &PaperLine, row: &Value, tail: Option<&Value>) -> (usize, String) {
    let mut bad = 0usize;
    let mut first = String::new();
    let mut check = |name: &str, k: usize, got: u64, want: u64| {
        if got != want {
            bad += 1;
            if first.is_empty() {
                first = format!("{name} at k = {k}: bot {got}, row {want}");
            }
        }
    };
    let n = l.vs_end_k.len();
    for k in 0..n.min(21) {
        check("vs_end_k", k, l.vs_end_k[k], row["vs_end_k"][k].as_u64().unwrap_or(0));
        check("vt_end_k", k, l.vt_end_k[k], row["vt_end_k"][k].as_u64().unwrap_or(0));
        check("buys_all_k", k, grid(l.buys_all_k[k]), lam_of(&row["buys_all_k"][k]));
        check("sells_all_k", k, grid(l.sells_all_k[k]), lam_of(&row["sells_all_k"][k]));
        check("lead_sell_lam_k", k, l.lead_sell_lam_k[k], row["lead_sell_lam_k"][k].as_u64().unwrap_or(0));
        check("creator_sell_lam_k", k, l.creator_sell_lam_k[k], row["creator_sell_lam_k"][k].as_u64().unwrap_or(0));
    }
    if let Some(t) = tail {
        for k in 21..n.min(HORIZON_K + 1) {
            let i = k - 21;
            check("vs_end_k", k, l.vs_end_k[k], t["vs_end_k"][i].as_u64().unwrap_or(0));
            check("vt_end_k", k, l.vt_end_k[k], t["vt_end_k"][i].as_u64().unwrap_or(0));
            check("buys_all_k", k, grid(l.buys_all_k[k]), lam_of(&t["buys_all_k"][i]));
            check("sells_all_k", k, grid(l.sells_all_k[k]), lam_of(&t["sells_all_k"][i]));
            check("lead_sell_lam_k", k, l.lead_sell_lam_k[k], t["lead_sell_lam_k"][i].as_u64().unwrap_or(0));
            check("creator_sell_lam_k", k, l.creator_sell_lam_k[k], t["creator_sell_lam_k"][i].as_u64().unwrap_or(0));
        }
    }
    (bad, first)
}

/// `buys_all_k` / `sells_all_k` are SOL on the 1e-6 grid in the archive (`facts/streams.md:275`);
/// the bot carries lamports.  Both are compared on the archive's grid.
fn lam_of(v: &Value) -> u64 {
    (v.as_f64().unwrap_or(0.0) * 1e6).round() as u64 * 1_000
}

fn grid(lamports: u64) -> u64 {
    ((lamports as f64 / 1_000.0).round() as u64) * 1_000
}

/// The arms re-run at fill position 1 on the row's own vectors (row k ≤ 20 + tail 21..90).
/// Everything else on the line is kept, so `paired_table` reads it exactly as it reads a run.
fn revalue_at_position_1(l: &PaperLine, row: &Value, tail: Option<&Value>, engine: Option<&EngineConfig>) -> Option<PaperLine> {
    let p = row.get("positions")?.get("1")?;
    let (vs, vt) = (p["vs"].as_u64()?, p["vt"].as_u64()?);
    let f = paper::fill(vs, vt, l.size_lamports)?;
    let slots = slots_of(row, tail);
    if slots.is_empty() {
        return None;
    }
    // the tail's EXACT completion slot when it carried one; `complete_20` only says the curve
    // completed somewhere in k ≤ 20, so it dates the completion at 20 and nothing better
    let complete_k = tail
        .and_then(|t| t["complete_slot"].as_u64())
        .filter(|s| *s >= l.slot)
        .map(|s| (s - l.slot) as usize)
        .or_else(|| row.get("complete_20").and_then(|v| v.as_bool()).filter(|b| *b).map(|_| 20));
    let specs: Vec<ArmSpec> = arm_specs_like(&l.arms, l, engine);
    let arms = paper::run_all(&specs, &f, &slots, l.size_lamports, complete_k);
    let mut out = l.clone();
    out.fill_position = 1;
    // `broken` is a property of the SLOT VECTORS being priced, and these are the ROW's, not the
    // bot's window (`paper.rs:617-621` derives it the same way from the slots it prices)
    out.broken = slots.iter().any(|o| o.broken);
    out.vs_fill = vs;
    out.vt_fill = vt;
    out.s_net = f.s_net;
    out.t_us = f.t_us;
    out.p_entry = f.p_entry;
    out.arms = arms;
    Some(out)
}

/// The arm set a line was written with, rebuilt as specs.  The protect thresholds L / C and the
/// timeout are the position's OWN pinned ones (§8.1: `engine.exit_spec(class row)`), read from the
/// engine JSON the run pinned when `--engine` is given — a re-valuation under other thresholds
/// would not be the same arm.  Without it §8.1's shadow-provisional 0.5 SOL / 0.5 SOL / 90 are
/// used, which is what every Phase-2 row carries today (`engine_json.rs:495-497`).
fn arm_specs_like(arms: &[Arm], l: &PaperLine, engine: Option<&EngineConfig>) -> Vec<ArmSpec> {
    let want: BTreeSet<(String, bool)> = arms.iter().map(|a| (a.id.clone(), a.protect)).collect();
    let pinned = engine.and_then(|e| {
        let class = l.engine_class.clone().unwrap_or_else(|| l.class.clone());
        e.row(l.lane, &class).map(|r| e.exit_spec(r))
    });
    let (lead, creator, timeout) = match &pinned {
        Some(s) => (s.lead_sell_lam, s.creator_sell_lam, s.timeout_k),
        None => (500_000_000, 500_000_000, HORIZON_K),
    };
    // every arm the bot can write — the study's ten and the target's (review batch 9) — kept
    // when the line carries it
    paper::arms_for(paper::ArmSwitches { study: true, target: true }, lead, creator, timeout)
        .into_iter()
        .filter(|s| want.is_empty() || want.contains(&(s.id.to_string(), s.protect)))
        .collect()
}

/// `SlotObs` k = 0..90 from a row (0..20) and its tail (21..90).  `buys_all_k` / `sells_all_k`
/// are the archive's SOL grid; `flow_all_lam()` is their difference, the flow the bot computes.
fn slots_of(row: &Value, tail: Option<&Value>) -> Vec<SlotObs> {
    let mut out: Vec<SlotObs> = Vec::with_capacity(HORIZON_K + 1);
    let mut push = |k: usize, src: &Value, i: usize| {
        let vs = src["vs_end_k"][i].as_u64().unwrap_or(0);
        let vt = src["vt_end_k"][i].as_u64().unwrap_or(0);
        out.push(SlotObs {
            k,
            price_end: if vt == 0 { 0.0 } else { vs as f64 / vt as f64 },
            price_live: 0.0,
            buys_all_lam: lam_of(&src["buys_all_k"][i]),
            sells_all_lam: lam_of(&src["sells_all_k"][i]),
            lead_sold_lam: src["lead_sell_lam_k"][i].as_u64().unwrap_or(0),
            creator_sold_lam: src["creator_sell_lam_k"][i].as_u64().unwrap_or(0),
            vs_end: vs,
            vt_end: vt,
            n_trades: src["n_trades_k"][i].as_u64().unwrap_or(0) as u32,
            broken: vs == 0 || vt == 0,
        });
    };
    let n = row["vs_end_k"].as_array().map(|a| a.len()).unwrap_or(0);
    for k in 0..n {
        push(k, row, k);
    }
    if let Some(t) = tail {
        let m = t["vs_end_k"].as_array().map(|a| a.len()).unwrap_or(0);
        for i in 0..m {
            push(21 + i, t, i);
        }
    }
    out
}
