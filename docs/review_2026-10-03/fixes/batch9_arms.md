# Batch 9 — the shadow ("paper") arms: the target's exits, a switch per family, the arms on our own fill, the report (2026-10-04)

Crate: `/home/mdghlas/HFT_system/bot`. Instruction: `batch9_prompt.md` (the user, 2026-10-04: "keep the shadow arms of the
target wallet, all types of exit strategies, for the live test, to see how he got an edge there which we didn't see in
the study math"). Laptop rules: one `nice -n 10 cargo … --jobs 2` at a time; no network, no `.env`, no key, nothing
committed. Before: 587 / 541 / 531 passed, clippy clean (`batch8b_multi_position.md`).

Two facts since the prompt was written, both kept to: the exit is NOT set by the lead's third (study 22 found no exit
that separates from the flip — lane W exits by its class row = the flip, lane C = the five-slot hold), so the report's
reference exit is the row's own `base_arm`; and since batch 8b at most one position per coin is held, in shadow too.

Nothing here touches the decision thread's hot path: the arms run on the paper thread (`paper_thread.rs`), the one
new thing the decision thread does is one more bounded `try_send` when a live buy lands, and no arm sends anything.

## Summary

| item | result |
|---|---|
| 1. the target's exits as paper arms | **built** — 17 arms after the ten (27 in all), each an `ExitSpecPinned` value; one evaluator extension (`Base::Chain`); verified against the study's own `replay()` on 8 recorded rows with tails, bit for bit |
| 2. a switch per arm family | **built** — `paper.arms.study`, `paper.arms.target`, `paper.late_default`, all default ON; validated; every shipped config loads unchanged |
| 3. the arms on our own fill (live) | **built** — `paper_live_fill` rows with the live position's id; one bounded non-blocking push from `open_live` |
| 4. the arms report | **built** — `bot/scripts/analysis/arms_report.py`, tie sets, `--selftest`; run on `out_tiers_smoke/run_8` as recorded (old rows) and as replayed (27 arms) |
| 5. documents | `bot/SPEC.md` §8.3 (dated note), `docs/TUI_SPEC.md` §2.1 (+ the two lines of §3 and §6 the switches made stale), `bot/scripts/analysis/README.md` |

## Baseline before any change

`hft-bot` as batch 8b left it (debug, default features, built 06:47), copied to the scratch dir, and the two recorded
shadow windows replayed with it: `hft-bot --config <scratch>/config.tiers.replay.json replay --pace fast --out
<scratch>/b9/before_N bot/out_tiers_smoke/run_N/frames/*.hftf.gz` (the scratch config is `bot/config.tiers.json` with
`list.max_age_s` 2,000,000 and a dummy `keys.shadow_seed`, as batches 3a–8b did). run_7: triggers 17,547 / decisions
55 / intents 13 / paper rows 12; run_8: 1,906 / 77 / 32 / 32 — byte-identical to batch 8b's own `after_N`.

## Item 1 — the target's exits as paper arms

### What `green1` is (asked: "say which it is, from the code")

`green1` = `Tick(6)` + `overlay_green(1.10)`: at k = 6, if `price_end_6 ≥ 1.10 × price_end_5`, defer ONCE by one slot
and sell at 7 (`paper.rs` `arm_specs`; `exit_loop.rs` step 3). That is exactly the study's **`hold6+cond_cap1`**
(= `his_D+cond_cap1`: chunks `[(6, 100)]`, a single chunk's tick is 1 slot, the first chunk's reference is the slot
before it came due, cap 1 — `tails_replay.py:33-39, 111-119`; `bot/facts/exits.md` §2.2 names it so). So:

- `hold6+cond_cap1` is **not added**: it is `green1`. Pinned by `green1_is_the_studys_hold6_cond_cap1_and_hold6_is_his_d`:
  on the eight recorded rows at both sizes `green1`'s sale slot, amount and P&L equal the study's `hold6+cond_cap1`
  (bit for bit), and the chain form of the same rule gives the same sale and the same live bracket. (The one
  difference is in the last bit of an exact tie: `green1` compares two `f64` prices, the study cross-multiplies
  integer reserves. It did not show on the rows.)
- `his_D` is **not added**: it is `hold6` (`Ladder([(6, 100)])`), same test.
- `hold6+cond` (the UNCAPPED hold) **is added**: it is a different arm — it keeps deferring, one slot at a time, for as
  long as the price stays at least 1.10 × slot 5's (the reference does not move with the deferrals).

### The seventeen (protect off on every one; `paper.rs` `target_arm_specs`, in this order after the ten)

| arm | value | the study's definition |
|---|---|---|
| `his_L40`, `his_L35`, `his_L30` | `Ladder` — `[(1,40),(7,rest)]`, `[(1,35),(9,rest)]`, `[(10,30),(18,18),(26,16),(34,17),(42,18),(50,rest)]` | `10_his_rule_on_our_tails/his_rule_result.json` `his_schedules` (`RESULT.md:8-10`) |
| `his_L40+cond`, `his_L35+cond`, `his_L30+cond` | `Chain { chunks, defer: 11/10, cap: None }` | `his_rule.py:99, 115` (`P1_price_ge_110_prev_chunk`) |
| `his_L40+cond_cap1`, `his_L35+cond_cap1`, `his_L30+cond_cap1` | `Chain { …, cap: Some(1) }` | `his_rule.py:115` |
| `hold6+cond` | `Chain { [(6,100)], cap: None }` | `his_rule.py:117` |
| `late60`, `40late`, `quick35_t1`, `twap`, `20x5`, `17x5_15`, `35_30_30` | `Ladder` | `06_tails_exit_replay/tails_replay.py:27-32` |

The schedules are not a second hand-typed copy: `target_arms_are_seventeen_values_added_after_the_ten` reads them back
from the reference file the study's own script wrote (below) and compares slot by slot, share by share.

**Protect is off on all seventeen** [design]: the prompt lists each "plain, +cond and +cond_cap1"; his rule has no stop
and no interrupt; `his_rule.py:115` builds `+protect` / `+cond+protect` as OUR interrupt laid over his schedule.
Not built, each one value away: those two protect forms, `hold7`, `flip+cond` (`his_rule.py:112, 117`).

### The one extension of the evaluator: `Base::Chain` (`engine_json.rs`, `exit_loop.rs`)

A plain schedule needed nothing new: without a deferral the chain IS the fixed ladder, so the ten plain arms are
`Base::Ladder` values through the code that was there. Two things could not be written:

- **the deferral against the previous chunk's price, re-evaluated at the next tick** — `overlay_green` is one
  deferral, against the slot before, on a `Tick`;
- **the chaining** — a `Ladder`'s slots are fixed; his next chunk is due a gap after the previous one LANDED, so a
  deferral moves everything behind it.

`Base::Chain { chunks, defer: Deferral { num, den, cap } }` + `EvalState.chain` (`ChainState`: chunk index, due slot,
deferrals used on this chunk, the reference slot, chunks landed, deferrals in all) mirror `tails_replay.py:99-125`
line for line:

- the gap and the tick come from the schedule as `_prep` computes them (`engine_json::chain_gap`, `chain_tick`);
- the reference is the slot the previous chunk landed in; before any chunk, the slot before the first chunk first
  came due — and a deferral does not move it;
- the test is the study's integer one, `den·vs_k·vt_ref ≥ num·vs_ref·vt_k` on the market's end reserves;
- a chunk that comes due on the horizon sells everything left (`if last or k >= hz`; the horizon is the spec's
  `timeout_k`, which the target's arms carry as the paper horizon, 90); a hold ON the horizon counts no deferral and
  is censored there; a deferral to past the horizon is censored at 90 — the study's `censored = 1`, the same sale;
- a chunk the pool could not price is skipped and the schedule moves on (`paper.rs` `run`; an arm whose sale was
  everything it held still ends there, as before).

It is a hold, never an early sell: nothing in the branch sells before the due slot. No engine row parses to it
(`Base::parse` knows `flip` and `hold5` only).

**The live bracket** (SPEC §8.3's two rows). A plain ladder is a time tick: decided before its slot opens, it lands in
it — `end(k−1) .. end(k)`. A chain reads the CLOSED price of the slot a chunk is due in; at a live boundary only slot
`k−1` is closed, so the evaluator decides on the last closed slot and every sale lands one slot after the study's —
`end(k) .. end(k+1)`, the convention `green1` already had. The chain keeps the study's clock, so the lag is one slot
for every chunk and never adds up (in live words: at each tick, compare the last closed price with the last closed
price when the previous chunk was sent). `run_arm` therefore reports the study's `k_decided` and `sol_replay` and
the live `sol_live_first / sol_live` for each sale, as for the ten.

`35_30_30`'s first chunk is due IN the fill slot: such a schedule is looked at from step 0 and that sale is priced on
the end of the fill slot in both timings (the study's own price for it). Every other arm starts at step 1, as it did.

### Existing arms unchanged

- the paper tests that pin the ten (ids, order, arithmetic) pass unmodified; one literal in `broken_slot_voids` takes
  the new `PaperPosition::own` field (it would not compile);
- `Arm` gains `n_def`, written only when non-zero — and it is only ever non-zero on a `Chain` arm;
- `the_ten_are_written_as_before_and_the_switches_choose_the_rest`: the same feed into a book with the target's arms
  on and one with them off — the line up to the arms, the ten arms' bytes and everything after the arms are identical;
  the seventeen follow the tenth; a late-default line is the same line in both;
- the replay (below): with `paper.arms.target` off the new binary writes the baseline's files byte for byte.

### Verification against the study's own arithmetic — a bit-comparison, on recorded rows

`bot/scripts/analysis/target_arms_reference.py` IMPORTS `research/docs/study_final/results/06_tails_exit_replay/
tails_replay.py` and calls its `replay()` — the function `his_rule.py` runs every arm through — unchanged, with his
schedules read from `his_rule_result.json` and the condition as `his_rule.py:99` defines it. Rows:
`00_data_layer/rows_vec.jsonl.gz` (k = 0..20) joined to `tails_vec.jsonl.gz` (k = 21..90), both streamed, the first 400
tails-era candidates (in scope, position 1 present, lane W at coin age ≥ 1); of the 396 that joined, 8 are kept by a
greedy cover of what the rule can do — a deferral on each conditional arm, two or more on one chunk, a chain
censored at 90, a last chunk landing ON slot 90, both lanes — then the busiest rows left. Nothing under `research/`
is written (`sys.dont_write_bytecode`). Output: `bot/tests/fixtures/target_arms_reference.json` (73 KB): 5 lane-W and
3 lane-C rows, sizes 1 and 3 SOL, fill = `positions["1"]`.

`target_arms_reproduce_the_studys_replay` then asserts, for each of the 17 arms × 2 sizes × 8 rows = **272 runs**:
every sale's slot and token amount, the censoring flag, the number of deferrals — and the P&L **bit for bit**
(`f64::to_bits`). The same eight rows carry `flip`, `hold5`, `hold6`, `his_D` and `hold6+cond_cap1`, which
`green1_is_the_studys_hold6_cond_cap1_and_hold6_is_his_d` compares the existing arms against (another 80 runs).
What the hand-built paths add (`exit_loop_tests.rs`, `paper_tests.rs`): the `≥` at exactly 1.10 ×; the reference that
does not move; the cap per chunk; the horizon; the live bracket of a plain and of a conditional schedule; a chain that
may never defer equals the ladder; the fill-slot chunk.

## Item 2 — a switch per arm family (`config.rs`)

```json
"paper": { "arms": { "study": true, "target": true }, "late_default": true }
```

- `paper.arms.study` — the ten; `paper.arms.target` — the seventeen; `paper.late_default` — the late-default copies.
  Each ON when the file does not say; `deny_unknown_fields` on both blocks (a mistyped key is an error).
- Validation: `target` needs `study`, and `late_default` needs `study` — the target's arms are read against the
  engine's own exit, which is a study arm, and a late-default copy is valued by the study arms. All three off is
  allowed: a run with no paper position at all. Each refusal names its key.
- Where they act: `RuntimeCfg.paper` → the paper book's `ArmSwitches` (`PaperBook::with_arms`); with both families off
  the decision thread pushes no `OpenTrigger` and no own-fill message; `queue_late_default` returns at once when
  `late_default` is off. A late-default copy keeps the study's ten whatever `target` says (its rows are the rows it
  always wrote). No decision, no intent and no send reads any of them.
- `check-config` and the start print one line: `paper arms: study arms on (paper.arms.study), the target's arms on
  (paper.arms.target), late-default copies on (paper.late_default) — 27 arms on every acted trigger at 1 and 3 SOL,
  and on each of our own landed buys in a live run`.
- No shipped config writes the block: all of them load with every switch on (asserted).

Tests: `config::tests::paper_switches_default_on_and_the_two_dependent_ones_need_the_study_arms`;
`runtime::tests::review_b9_the_switches_choose_what_the_paper_book_opens` (everything on: 27 arms on both paper sizes,
ten on the late-default copy; target off: the ten; late-default off: nothing queued; all off: no paper row, the same
intents).

## Item 3 — the arms on our own fill (live runs)

`runtime/live.rs` `open_live`: when a live position is booked from ITS OWN FRAME, `open_paper_on_own_fill` pushes one
`PaperMsg::OpenLiveFill` (`PaperHandle::open_live_fill` → `try_send`; a full queue drops and counts, as every paper
message). The paper thread opens ONE window on that fill and runs the whole arm set on it; the line is written when
the window's 90 slots are over (or at the end of the run):

| field of the `paper_live_fill` line | what |
|---|---|
| `ev` | `"paper_live_fill"` |
| `position_id` | the live position's id in the book (its `buy_landed` / `sell_landed` lines' `position_id`) |
| `lane, mint, slot, lead, lead_txi` | the TRIGGER's key — the decision row's, and the trigger's own `paper_position` rows' |
| `fill_slot, fill_txi`, `fill_position` 3 | where OUR buy landed; `k` counts from `fill_slot` |
| `size_lamports` | what the buy spent — the position's size, the P&L reference (the live book's `sol_in`) |
| `s_net`, `t_us` | the SOL that reached the curve and the tokens, from our own `TradeEvent` |
| `vs_fill, vt_fill`, `p_entry` | the reserves our buy LEFT and their price |
| `vs_end_k …` | the pool WITH our position in it (below) |
| `arms` | the arms the switches allow, the ten first |

**The pool the arms are valued on** [design]. The chain's reserves after our buy already carry the position, so the
valuation adds nothing back (a paper fill adds its own `s_net`). When the LIVE exit sells, the chain's reserves lose
that SOL while an arm that holds longer has not sold: from then on every observation is put back on the pool "had our
key not traded again" — `vs = vs_chain + out`, `vt = vs_chain·vt_chain / vs`, the study's own constant-product carry
for its fill (`curve.rs:1644-1653`). Our own later trades (the hot key's) are in no slot's buys or sells. The horizon
counts from our fill slot.

**A fill booked WITHOUT its frame opens none** — a fill fetched by `getTransaction`, or booked from the seeded
account's balance: the trades between the landing and the booking were never shown to a window opened afterwards.
Counted: `counters.paper_live_fills_unframed` (and `paper_live_fills` for the ones opened; neither is written while 0,
so a shadow run's `counters.json` is the file it was).

**What the arm figures are, and what they are not.** They are the study's arithmetic on the real fill: end-of-slot
reserves, the float 1.25 % fee, the study's tips (0.0011 on the buy, 0.001005 on every sale). At 0.05 SOL a sale's
0.001005 SOL is 2 % of the position, so a six-chunk ladder carries 12 % of landing costs: the report prints each arm
both after those costs and before any landing cost, and compares the latter with what the live exit took from the
curve. The realised line is the chain's own.

Tests: `paper::tests::the_arm_set_opens_on_our_own_fill` (the row's fields; our own buy and a trade ahead of it change
nothing; our own sale is no flow and its SOL is put back under later observations; the flip sold on the observed pool;
the horizon from the fill slot; off / no reserves / the ten alone); `paper_thread::tests::
an_own_fill_is_one_message_and_never_blocks` (inline and threaded books write the same line; a full queue returns at
once and counts the drop); `runtime::tests::review_b9_a_live_position_opens_the_arm_set_on_its_own_fill` (a framed
landing opens it with the position's id and real fill, beside the trigger's two paper positions; a fetched fill
opens none and is counted); `…review_b9_no_arm_set_on_our_fill_when_the_arms_are_off`.

`hft-replay-join` leaves `paper_live_fill` lines out of its paired table and its join (they are another population on
another fill) and can re-value the target's arms at position 1 (`arm_specs_like` now offers all 27).

## Item 4 — the arms report (`bot/scripts/analysis/arms_report.py <run_dir>`)

Stdlib only; each paper line is read, reduced to its arms' figures and dropped. Per population — `paper_position` at
each size, `paper_live_fill`, `paper_late_default` (apart, never mixed in) — and per split (all leads; lane W / lane
C; the lead's third from the decision rows, `high / mid / low / none`; a `paper_live_fill` row falls back on its
`buy_landed` line's third):

- per arm: n positions, mean per SOL ± a coin-clustered SE (CR1, `studylib.cr1_mean`), the share that made money, the
  mean on the study's timing, the mean before landing costs, the PAIRED difference against the engine's own exit for
  that position (the row's `base_arm` with protect on — the flip on lane W, the five-slot hold on lane C) with its SE
  and how many positions differ, the share censored, the share where his hold fired;
- **tie set**: the arms whose paired difference to the best mean is within `--width` (default 1) clustered SEs.
  Never a bare winner: an arm alone in its tie set is printed with the positions and coins it rests on and the note
  that one SE is a low bar (the study used 2); with one coin EVERY arm is in the tie set;
- live: the arms on our own fills beside the realised result of the same positions — each arm before landing costs
  against the realised curve result (paired), the realised mean before costs and after the REAL landing costs (the hot
  key's balance change over both legs), and what the live sales were sold for;
- rows a broken slot voided or a gap touched are counted and left out; a row with fewer arms (written before the
  target's arms existed) does not crash it — an arm is tabled on the rows that carry it and only arms on every row of
  a cell enter its tie set.

`--selftest`: the clustered SE against the reference case `paper_tests.rs` pins (mean 0.07, SE 0.03340658617698014,
n 5, 3 coins, 4 differing), then a synthetic run folder under the temp dir (the scratch dir via `TMPDIR`): 7 usable
positions on 5 coins, a row without `his_L40`, a void row, a gap row, a 3 SOL row, a late-default copy, three own
fills with two realised sales, a torn last line. It asserts the counts, the paired difference per lane, the tie sets
at 1 and 3 SE, "every arm" on one coin, the realised figures and the paired arm-against-realised.

### The report on the recorded run

`python3 bot/scripts/analysis/arms_report.py bot/out_tiers_smoke/run_8` — the folder as recorded on 2026-10-03 (a
3-minute shadow window; 30 `paper_position` rows written by the old binary, ten arms each; no third on its list, no
live fill). It does not crash on the old rows; 15 positions on 7 coins at each size:

```
### all leads — 15 positions, 7 coins
tie set (within 1 SE of the best mean, paired by position, clustered by coin): hold5, hold6, green1, hold5+protect, hold6+protect, green1+protect
  6 of 10 arms cannot be told from the best mean (+0.1808, hold6) on 15 positions / 7 coins — none of them is a winner
  at the study's bar (2 SE): 10 of 10 — every arm
### lane W — 13 positions, 7 coins
tie set (within 1 SE of the best mean, …): flip, hold5, hold6, flow_all, green1, flip+protect, hold5+protect, hold6+protect, flow_all+protect, green1+protect
  10 of 10 arms cannot be told from the best mean (+0.1172, green1) on 13 positions / 7 coins — none of them is a winner
### lane C — 2 positions, 2 coins
tie set (within 1 SE of the best mean, …): hold5, hold6, green1, hold5+protect, hold6+protect, green1+protect
```

The same frames REPLAYED with this batch's binary and `config.tiers.json` (`<scratch>/b9/after_on_8`: 77 decisions, 32
paper rows — the run of the day, under its own binary and config, wrote 63 and 30 — so 16 positions on 8 coins at each
size, all 27 arms), 1 SOL, every lead:

```
tie set (within 1 SE of the best mean, paired by position, clustered by coin): hold6, green1, hold6+protect, green1+protect, his_L40, his_L40+cond, hold6+cond, 40late, twap, 17x5_15
  10 of 27 arms cannot be told from the best mean (+0.2429, 17x5_15) on 16 positions / 8 coins — none of them is a winner
  at the study's bar (2 SE): 26 of 27 — every arm but his_L30+cond
| arm | n | mean/SOL ± SE | win | study timing | before landing costs | vs the engine's own exit ± SE (differ) | censored | holds | tie |
| flip | 16 | +0.1364 ± 0.0403 | 0.81 | +0.1364 | +0.1385 | -0.0376 ± 0.0327 (2) | 0.00 | 0.00 |  |
| hold5 | 16 | +0.1561 ± 0.0574 | 0.75 | +0.1561 | +0.1582 | -0.0178 ± 0.0325 (14) | 0.00 | 0.00 |  |
| hold6 | 16 | +0.1811 ± 0.0546 | 0.75 | +0.1811 | +0.1832 | +0.0072 ± 0.0266 (14) | 0.00 | 0.00 | tied |
| flow_all | 16 | +0.1090 ± 0.0364 | 0.75 | +0.0892 | +0.1111 | -0.0650 ± 0.0369 (9) | 0.00 | 0.00 |  |
| green1 | 16 | +0.2019 ± 0.0659 | 0.75 | +0.1943 | +0.2040 | +0.0280 ± 0.0357 (15) | 0.00 | 0.00 | tied |
| flip+protect | 16 | +0.1364 ± 0.0403 | 0.81 | +0.1364 | +0.1385 | -0.0376 ± 0.0327 (2) | 0.00 | 0.00 |  |
| hold5+protect | 16 | +0.1506 ± 0.0541 | 0.75 | +0.1428 | +0.1527 | -0.0234 ± 0.0290 (13) | 0.00 | 0.00 |  |
| hold6+protect | 16 | +0.1782 ± 0.0532 | 0.75 | +0.1704 | +0.1803 | +0.0043 ± 0.0252 (13) | 0.00 | 0.00 | tied |
| flow_all+protect | 16 | +0.1090 ± 0.0364 | 0.75 | +0.0892 | +0.1111 | -0.0650 ± 0.0369 (9) | 0.00 | 0.00 |  |
| green1+protect | 16 | +0.2080 ± 0.0676 | 0.75 | +0.1836 | +0.2101 | +0.0340 ± 0.0366 (14) | 0.00 | 0.00 | tied |
| his_L40 | 16 | +0.1716 ± 0.0502 | 0.81 | +0.1716 | +0.1747 | -0.0024 ± 0.0230 (16) | 0.00 | 0.00 | tied |
| his_L40+cond | 16 | +0.1642 ± 0.0398 | 0.81 | +0.1562 | +0.1673 | -0.0098 ± 0.0412 (16) | 0.19 | 0.44 | tied |
| his_L40+cond_cap1 | 16 | +0.1600 ± 0.0532 | 0.75 | +0.1679 | +0.1631 | -0.0140 ± 0.0319 (16) | 0.00 | 0.44 |  |
| his_L35 | 16 | +0.1615 ± 0.0492 | 0.81 | +0.1615 | +0.1646 | -0.0125 ± 0.0194 (16) | 0.00 | 0.00 |  |
| his_L35+cond | 16 | +0.1309 ± 0.0469 | 0.75 | +0.1315 | +0.1339 | -0.0431 ± 0.0341 (16) | 0.06 | 0.31 |  |
| his_L35+cond_cap1 | 16 | +0.1365 ± 0.0488 | 0.75 | +0.1355 | +0.1396 | -0.0375 ± 0.0315 (16) | 0.00 | 0.31 |  |
| his_L30 | 16 | +0.2063 ± 0.0760 | 0.75 | +0.2063 | +0.2135 | +0.0324 ± 0.0640 (16) | 0.00 | 0.00 |  |
| his_L30+cond | 16 | +0.1688 ± 0.0775 | 0.75 | +0.1710 | +0.1752 | -0.0052 ± 0.0687 (16) | 0.50 | 0.69 |  |
| his_L30+cond_cap1 | 16 | +0.2216 ± 0.0910 | 0.75 | +0.2249 | +0.2287 | +0.0476 ± 0.0792 (16) | 0.00 | 0.69 |  |
| hold6+cond | 16 | +0.1839 ± 0.0684 | 0.69 | +0.1814 | +0.1860 | +0.0099 ± 0.0345 (15) | 0.06 | 0.12 | tied |
| late60 | 16 | +0.1677 ± 0.0618 | 0.69 | +0.1677 | +0.1708 | -0.0063 ± 0.0407 (16) | 0.00 | 0.00 |  |
| 40late | 16 | +0.1819 ± 0.0609 | 0.75 | +0.1819 | +0.1870 | +0.0079 ± 0.0397 (16) | 0.00 | 0.00 | tied |
| quick35_t1 | 16 | +0.1541 ± 0.0473 | 0.81 | +0.1541 | +0.1572 | -0.0199 ± 0.0240 (16) | 0.00 | 0.00 |  |
| twap | 16 | +0.2112 ± 0.0742 | 0.75 | +0.2112 | +0.2184 | +0.0373 ± 0.0648 (16) | 0.00 | 0.00 | tied |
| 20x5 | 16 | +0.2151 ± 0.0824 | 0.75 | +0.2151 | +0.2212 | +0.0411 ± 0.0731 (16) | 0.00 | 0.00 |  |
| 17x5_15 | 16 | +0.2429 ± 0.0972 | 0.81 | +0.2429 | +0.2500 | +0.0689 ± 0.0944 (16) | 0.00 | 0.00 | tied |
| 35_30_30 | 16 | +0.1667 ± 0.0606 | 0.75 | +0.1667 | +0.1718 | -0.0073 ± 0.0493 (16) | 0.00 | 0.00 |  |
```

**These are not results.** Sixteen paper positions on eight coins in three minutes, at the study's fill and at 1 SOL: no
arm's paired difference against the engine's own exit is as large as its standard error twice over, and at the
study's bar every arm but one is in the tie set. The table shows that the report runs and how it reads; the question
it exists for ("how did he get an edge there") is answered by the `paper_live_fill` rows of a live run, of which
there are none yet. The full outputs are `<scratch>/b9/arms_run8_recorded.txt` and `arms_run8_replayed.txt`.

## The tests, seen to fail first

Fifteen new tests, written before the implementation was switched on and run against the code with the batch stubbed
out (a temporary constant, removed: no target arm, the chain read as the plain ladder, the switches and the own-fill
push ignored): `cargo test --features laserstream,live --jobs 2 --lib -- <names>` → **0 passed, 15 failed**
(`bot/logs/batch9_failfirst_20261004.log`); with the implementation → **15 passed** (`batch9_pass_20261004.log`).

| test | failure before |
|---|---|
| `exit_loop::tests::review_b9_chain_holds_a_due_chunk_while_the_price_is_110_percent_of_the_previous_chunk` | `left: ([(1, 400, Scheduled), (7, 600, Scheduled)], [], 0)  right: ([(1, 400, Scheduled), (13, 600, Deferred)], [(7, "defer")], 1)` |
| `…review_b9_a_first_chunk_is_measured_against_the_slot_before_it_came_due_and_the_cap_is_per_chunk` | `left: ([(6, 1000, Scheduled)], 0)  right: ([(8, 1000, Deferred)], 2)` |
| `…review_b9_chain_on_closed_data_decides_one_boundary_after_the_study` | `left: [(1, 400), (7, 600)]  right: [(2, 400), (8, 600)]` |
| `…review_b9_a_chunk_due_on_the_horizon_sells_the_rest` | `left: Sell { tokens: 200 }  right: Sell { tokens: 700 }` |
| `paper::tests::target_arms_are_seventeen_values_added_after_the_ten` | `left: 10  right: 27` |
| `…target_arms_reproduce_the_studys_replay` | `no arm his_L40` |
| `…green1_is_the_studys_hold6_cond_cap1_and_hold6_is_his_d` | `no arm hold6+cond` |
| `…target_arms_live_bracket_and_the_chain_without_a_deferral_is_the_ladder` | `no arm his_L40` |
| `…the_ten_are_written_as_before_and_the_switches_choose_the_rest` | `left: 10  right: 27` |
| `…the_arm_set_opens_on_our_own_fill` | `assertion failed: book.open_live_fill(own.clone())` |
| `paper_thread::tests::an_own_fill_is_one_message_and_never_blocks` | `assertion failed: b.open_live_fill(own())` |
| `config::tests::paper_switches_default_on_and_the_two_dependent_ones_need_the_study_arms` | the summary said "10 arms" (then the two refusals, not reached) |
| `runtime::tests::review_b9_the_switches_choose_what_the_paper_book_opens` | `left: 10  right: 27` |
| `…review_b9_a_live_position_opens_the_arm_set_on_its_own_fill` | `left: (0, 0)  right: (1, 0)` (no arm set was opened) |
| `…review_b9_no_arm_set_on_our_fill_when_the_arms_are_off` | `no paper row of any kind` (the switches were ignored) |

`arms_report.py --selftest` was written with the script (a new file: nothing existed to fail against); it passes.

## The replay check (2026-10-03 recordings)

`hft-bot --config <scratch>/b9/config.tiers.replay[…].json replay --pace fast --out <scratch>/b9/after_<v>_N
bot/out_tiers_smoke/run_N/frames/*.hftf.gz` with the final binary (default features, built by the third test run),
against the baseline taken before any change, compared with `cmp`:

| config | file | run_7 | run_8 |
|---|---|---|---|
| every switch on (the default) | triggers / decisions / intents / live / `book.json` / `nonces.json` / journal | identical (17,547 / 55 / 13 / 0) | identical (1,906 / 77 / 32 / 0) |
| | `paper_positions` | 12 of 12 lines: the line up to the arms, the TEN arms and everything after the arms **byte-identical**; the seventeen follow | 32 of 32, the same |
| | `counters.json` | `max_rss_kb` only | `max_rss_kb` only |
| `paper.arms.target` off | every file, `paper_positions` included | **byte-identical** (12 lines) | **byte-identical** (32 lines) |
| all three off | `paper_positions` | empty | empty |
| | every other file | identical (`run_summary.json`: `paper_positions` 12 → 0) | identical (32 → 0) |

In the default replay his hold fired on 36 arm-rows of run_7 and 96 of run_8; the seventeen arms made 720 and 1,892
sales. The paper file of run_8 grows from 256 KB to 652 KB (32 lines: 8 KB → 20 KB a line).

## Hand check with the built binary (files only; a dummy `HELIUS_API_KEY`, so no `.env` is opened)

- `check-config <scratch copy of config.tiers.json>` → exit 0, line 10: `paper arms: study arms on (paper.arms.study),
  the target's arms on (paper.arms.target), late-default copies on (paper.late_default) — 27 arms on every acted
  trigger at 1 and 3 SOL, and on each of our own landed buys in a live run`; with `target` off: `… 10 arms …`; with all
  three off: `… 0 arms on every acted trigger: no paper position is opened`.
- `"paper": {"arms": {"study": false}}` → exit 2, `FATAL paper.arms.target: needs paper.arms.study: the target's arms
  are read against the engine's own exit …`; `{"arms": {"study": false, "target": false}}` → exit 2, `FATAL
  paper.late_default: needs paper.arms.study …`; `{"arms": {"his": true}}` → exit 2, `unknown field `his`, expected
  `study` or `target``.
- `hft-replay-join --paired <the replayed paper file>` → exit 0, the table with all 27 arms (327 lines).

## Final runs (laptop, one at a time, `nice -n 10 … --jobs 2`)

| command | result |
|---|---|
| `cargo test --features laserstream,live --jobs 2` | **602 passed, 0 failed**, 2 ignored (587 + 15) |
| `cargo test --features laserstream --jobs 2` | **556 passed, 0 failed**, 2 ignored (541 + 15) |
| `cargo test --jobs 2` | **546 passed, 0 failed**, 2 ignored (531 + 15) |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean |
| `cargo clippy --all-targets --jobs 2 -- -D warnings` | clean |
| `python3 bot/scripts/analysis/arms_report.py --selftest` (`TMPDIR` = the scratch dir) | passes |
| `python3 bot/scripts/analysis/landing_report.py --selftest` | still passes |

Logs: `bot/logs/batch9_arms_{test_live,test_laser,test_default,clippy_live,clippy_default}_20261004.log`. The fifteen:
4 in `exit_loop::tests`, 6 in `paper::tests`, 1 in `paper_thread::tests`, 1 in `config::tests`, 3 in `runtime::tests`.

Existing tests: no assertion changed. Touched in test code, and why: `paper_tests.rs` `broken_slot_voids` — its
`PaperPosition { … }` literal takes the new `own` field; six `RuntimeCfg { … }` literals in `runtime/tests.rs` and
one in `tests/hotpath_replay_timing.rs` take the new `paper` field (they would not compile).

## Files touched

- `bot/src/engine_json.rs` — `Base::Chain`, `Deferral`, `chain_gap`, `chain_tick`; `Base::tick`.
- `bot/src/exit_loop.rs` — `ChainState` in `EvalState`; the `Chain` branch of `evaluate`. `exit_loop_tests.rs` — 4 tests.
- `bot/src/paper.rs` — `Arm::n_def`; `run`: the fill-slot start, an unpriced chunk; `PaperLine::position_id` /
  `fill_slot`, `fill_position` 3; `PaperPosition::own`; `PaperBook::arms` / `with_arms` / `opened_own`; own windows
  in `on_trade`; the horizon and the completion slot counted from the window's own first slot; the re-exports.
  917 lines (827 before): the arm values and the own-fill window went to modules of their own for the ~900-line rule.
- `bot/src/paper_arms.rs` (new) — `ArmSwitches`, his schedules and the families, `target_arm_specs`, `arms_for`.
- `bot/src/paper_own.rs` (new) — `OwnFillIn`, `OwnFill`, `PaperBook::open_live_fill`.
- `bot/src/paper_thread.rs` — `PaperMsg::OpenLiveFill`, `PaperHandle::open_live_fill`, 1 test. `paper_tests.rs` — 6 tests.
- `bot/src/config.rs` — `PaperCfg`, `PaperArms`, the two rules, `summary`. `config_tests.rs` — 1 test.
- `bot/src/runtime/mod.rs` — `RuntimeCfg::paper`; the book built with the switches; the two gates; two counters.
- `bot/src/runtime/live.rs` — `open_paper_on_own_fill`; `open_live` / `on_own_landed` take `framed`.
  `runtime/tests.rs` — 3 tests, 2 helpers.
- `bot/src/main.rs` — `paper: cfg.paper` (twice), the `paper arms:` line at start and in `check-config`.
- `bot/src/bin/hft-replay-join.rs` — own-fill lines left out; all 27 arms offered to the position-1 re-valuation.
- `bot/src/lib.rs` — the two modules. `bot/tests/hotpath_replay_timing.rs` — the literal.
- `bot/scripts/analysis/arms_report.py`, `target_arms_reference.py` (new); `README.md` there.
- `bot/tests/fixtures/target_arms_reference.json` (new, 73 KB).
- `bot/SPEC.md` §1, §8.3; `docs/TUI_SPEC.md` §2.1, §3, §6; `bot/BUILD_LOG.md`.
- Not touched: `decide.rs`, the exits the bot acts on, any engine file, any shipped config, anything under
  `research/` or `scorer/`.

## For the lead

1. **Choices made here that belong in `docs/DECISIONS.md`:**
   - the target's arms run with protect OFF (his rule has no interrupt); the study's `+protect` forms are not built;
   - `green1` stands for `hold6+cond_cap1` and `hold6` for his D — neither is added twice;
   - the live bracket of a conditional chain: every sale one slot after the study's, the study's clock kept (no lag
     adding up from chunk to chunk);
   - `paper.arms.target` and `paper.late_default` each need `paper.arms.study`; all three off is allowed;
   - a late-default copy keeps the study's ten whatever `paper.arms.target` says;
   - the own-fill window: the pool keeps our position, our own later trades are no flow, a fill booked without its
     frame opens none; the arm figures on it use the study's arithmetic and tips, not the real landing costs;
   - the report's tie set is at 1 SE as asked, and prints the study's 2 SE under it.
2. **What the arms on our fill will and will not show.** At 0.05 SOL the study's 0.001005 SOL per sale is 2 % of the
   position: every chunked arm starts 2 % × (chunks − 1) behind a single sale before the price has moved. The report
   therefore prints each arm before landing costs as well — that is the column to read his schedules on at this size.
3. **Found, not changed:**
   - in a LIVE run the trigger's own paper positions (`paper_position`, the study's fill) see our real buy and sale
     as market trades — they are in the stream — so their `buys_all_k / sells_all_k` and reserves carry 0.05 SOL of
     our own flow. It was so before this batch; the own-fill window does not have it (it knows the hot key);
   - `hft-replay-join --paired` averages `paper_late_default` lines into its table (it never filtered by `ev`);
     `paper.rs` says such a line must never be averaged into the acted population. Left as it was (an existing
     tool's output); `arms_report.py` keeps the three kinds apart. Its "after B" column replaces scenario A by B
     assuming ONE sale, so on a ladder the extra sells stay charged at the study's 0.001005 each;
   - `paper_position` rows use the list's class for `class`; the own-fill row has only the engine's class row to
     hand (`SentBuy` carries `class_ix`), so its `class` and `engine_class` are both the engine's name;
   - `paper.rs` is 917 lines after the split (the ~900-line rule).
4. **Not built, each one value away:** `his_X+protect`, `his_X+cond+protect`, `hold7`, `flip+cond` (all in
   `his_rule.py`); an arms event on the metrics socket for the console (`docs/TUI_SPEC.md` §6 still lists it).
5. **Documents not edited:** `docs/HOW_IT_WORKS.md`, `docs/PROJECT_MAP.md` and `deploy/VPS_RUNBOOK.md` do not name the
   `paper` block, the `paper_live_fill` rows or `arms_report.py`.
6. **Row size:** a `paper_position` line is about 20 KB with 27 arms (8 KB with ten); a live run adds one such line
   per landed buy.

Nothing committed. No network call, no `.env`, no key file, no SOL.
