# Batch 10 — `paper.age_out`: paper copies of lane-W triggers skipped only for the coin's age (2026-10-04)

Crate: `/home/mdghlas/HFT_system/bot`. Instruction: `batch10_prompt.md`. Why: study 22 addendum I
(`research/docs/study_final/results/22_edge_only_selection/RESULT_addenda_F_to_I.md` §I) and decision 97(a) — on the
archive a listed hot wallet's buys on coins older than the engine's window (age 301–3000 slots, or age unknown) are
15,347 triggers against 23,541 inside it, and at our arrival a copy there earns what a copy inside earns. Exploratory.
This batch records those triggers as paper positions on new data. **The engine's window does not change; nothing here
builds, signs or sends anything; no live decision reads anything it adds.**

Laptop rules kept: one `nice -n 10 cargo … --jobs 2` at a time; no network, no `.env`, no key file, nothing committed.
Before: 602 / 556 / 546 passed, clippy clean (`docs/review_2026-10-03/final/summary.txt`).

## Running log

### 1. Baseline before any change (13:35 local)

- `bot/target/debug/hft-bot` (built 07:57 local, newer than every file under `bot/src`; `--version`: `commit
  bb6e7cb5fd31-dirty, features laserstream,live`) copied to `<scratch>/b10/hft-bot.before`.
- The two 2026-10-03 recordings replayed with it, as batches 3a–9 did (`<scratch>/b10/config.tiers.replay.json` =
  `bot/config.tiers.json` with `list.max_age_s` 2,000,000 and a dummy `keys.shadow_seed`; a dummy `HELIUS_API_KEY` in
  the environment so no `.env` is opened): `hft-bot.before --config … replay --pace fast --out <scratch>/b10/before_N
  bot/out_tiers_smoke/run_N/frames/*.hftf.gz`.
- run_7: 17,547 triggers / 55 decisions / 13 intents / 12 paper rows; run_8: 1,906 / 77 / 32 / 32. Every file is
  byte-identical to batch 9's own `after_on_N` (only `max_rss_kb` in `counters.json` and the two log paths in
  `run_summary.json` differ) — so this baseline IS today's behaviour.
- What the family will see there (from the baseline's decision rows): run_7 — 25 `age_unknown`, all lane W; run_8 —
  8 `age_unknown` and 1 `age_out_of_range` (age 459 slots), all lane W.
- Pristine copies of every file this batch edits: `<scratch>/b10/pristine/`.

### 2. Design (before any test was written)

**One source of truth for the gates.** `decide` (SPEC §5) was split, without a change of behaviour, into `admit`
(steps 1–5: kill switch and gap, class match, coin age, the population gates, the curve state; `Result<Admitted,
SkipReason>`) and its own tail (6–10: the projection, size, the key check, list age, nonce, deadline, `mint_held`, the
caps, `Act`). `admit` takes an `AgeRule`: `Enforce` (what `decide` passes — the row's `coin_age_slots`, exactly as
before) or `Ignore` (one caller: `decide::age_out`, paper only). Under `Ignore` step 3 keeps `CurveUnknown` (nothing to
price) and passes every age; and step 5's live-only mint check (`!shadow && !mint_checked → MintUnchecked`) is not
asked for — a paper row needs no fetch, and the cached refusal (`curve.refused → MintRefused`) is still read. Under
`Enforce` every line is the line it was (the diff of `decide.rs` against the pristine copy is: the two `if age_rule ==
Enforce` guards, `return Decision::Skip(x)` → `return Err(x)`, the tail reading `Admitted`'s fields, and `R1`'s
`u64` saturation moved into `projected_u64`, which both callers use).

**`decide::age_out(t, ctx) -> Option<AgeOut>`** — pure, allocation-free: `None` unless lane W; `admit(…, Ignore)`
must pass; then the coin's age decides: `create_slot == None` → `AgeUnknown`; `trigger.slot ≥ create_slot` and
`age > row.coin_age_slots.1` → `AgeOutOfRange` with the age; anything else (inside the window, age 0, a trigger slot
before the creation slot) → `None`. The result carries exactly what `open_trigger` is given on an acted decision
(`class_ix`, the curve's stored `creator`, `R1`, the row's exit) plus `age_slots: Option<u64>` and `skip: AgeSkip`
(`age_unknown` | `age_out_of_range`, serde snake_case; `AgeSkip::reason()` maps back to the `SkipReason`).

**The runtime** (`on_trigger`): right after `let d = decide(t, &ctx)`, one `match` on the decision — on
`Skip(AgeUnknown | AgeOutOfRange)` with `paper.age_out` on and an arm family on, `age_out(t, &ctx)`; else `None`.
In the `Skip` arm, after the decision row is emitted, a `Some` becomes one `PaperHandle::open_age_out` push
(`try_send`; `true` accepted → `paper_age_out_opened`, `false` refused → `paper_age_out_dropped`; both
`skip_serializing_if` zero, so a run with the family off writes the counters file it always wrote). The push is
NOT counted in the handle's shared `dropped` counter: a refused age-out copy is lost alone and censors no open
window (a refused trade still does). Nothing else in the runtime reads `age_out`: no decision, build, send, cap,
meter, `sol_hour`, `late_pending`, nonce or chain read.

**The paper book** (`paper_age_out.rs`, 62 lines; `paper.rs` 917 → 940): `PaperBook::open_age_out` calls the acted
path itself (`open_trigger_key`, untouched) and tags whatever it opened (`PaperPosition::age_out: Option<AgeOutTag>`);
`line_of` writes `ev = "paper_age_out"` and the two fields (`age_slots`: `Option<Option<u64>>` written as `null`
when unknown, `skip`), both `skip_serializing_if = None` so every other kind of line is the bytes it was.
`PaperMsg::OpenAgeOut` carries `OpenTrigger`'s fields plus the tag. `hft-replay-join` leaves `paper_age_out` lines out
of its table and its join (as it leaves `paper_live_fill` out).

**Config:** `paper.age_out: bool`, default ON, `deny_unknown_fields` as before; the rule of `late_default`: on without
`paper.arms.study` → `ConfigError::Range { field: "paper.age_out", … }`. The summary line (`check-config` and the start
print) names it: `… late-default copies on (paper.late_default), copies of lane-W triggers skipped only for the
coin's age on (paper.age_out) — 27 arms on every acted trigger at 1 and 3 SOL, on each age-out copy, and on each of
our own landed buys in a live run`. No shipped config writes the block (asserted), so every one keeps loading with
the switch on.

**Fill convention, stated plainly.** The copy opens where the acted trigger's paper row opens: `R1`, right behind the
lead's buy (`fill_position` 0 in the row). The archive's figures in addendum I are at the study's position 1 (behind
the lead's side wallets too). The report therefore sets the age-out flip beside this run's acted lane-W flip (same
fill, same size) and beside the archive, and says so.

**Not done, on purpose:** no `mint_checked` field on the row (`skip == age_unknown` already says the creation was
not seen, which is when the mint check has not run); no per-reason counters (the split is read off the rows and the
decision rows' `by_reason`); no metrics event; no change to the decision row (it must stay byte-identical).

### 3. Tests, seen to fail first

Written against the scaffolding with the family switched off by a temporary constant (`BATCH10_STUB`: `age_out`
returned `None`, the book and the handle opened nothing, the config rule and the summary were the old ones). Run:
`nice -n 10 cargo test --features laserstream,live --jobs 2 --lib -- age_out review_b10` →
`logs/batch10_failfirst_20261004.log`: **10 failed, 2 passed** of 12 selected — the two passes being the pin
`review_b10_decide_returns_what_it_returned_before_the_split` (which must pass before and after) and an unrelated
existing test the filter matched (`engine_json::tests::slippage_out_of_range_refused`). Then the constant was removed,
one existing test's input was given the fourth switch (below) and the run was repeated → `logs/batch10_pass_20261004.log`
(11 of 13 passed; the two left were wrong expectations of mine: the paper file writes a boundary's due positions
last-opened first, so the 3 SOL line precedes the 1 SOL line, and the acted trigger writes three intent lines — its
BUY, its SELL and the account's close — fixed in the tests, `batch10_pass2/3_20261004.log`, all green).

| test | what it pins | failure before |
|---|---|---|
| `decide::age_out_tests::review_b10_decide_returns_what_it_returned_before_the_split` | `decide` == the verbatim copy of the function as it stood (`decide_as_of_2026_10_04`, lines 402–589 of the pristine file, only the name changed — checked with `diff`) on 600,000 seeded draws over every lane, list standing (11 lists), coin age (8), every population gate and curve flag, trigger side/venue/size/bound, launch arguments, both engines, shadow and live, kill/gap/list age/nonce/clock, 17 risk presets; the whole `Decision` (an `Act`'s plan field for field); the draws must reach all 36 outcomes ≥ 20 times live and (where shadow can return them) in shadow, acts with a recorded veto, live acts, lane-C acts | passes before and after (the pin) |
| `…review_b10_age_out_opens_where_decide_would_act_inside_the_window` | on the same 600,000 draws: `age_out` is `Some` iff lane W ∧ `decide` gave an age skip ∧ the coin is older than the window or of unknown age ∧ `decide` ACTS on the twin (the same input with the coin one slot old, in shadow, a fresh list, a free nonce, no risk state); then the copy's `class_ix`, `R1`, exit and creator are the twin plan's; ≥ 20 copies each for: unknown, older, age 301, over 3000, live, live with the mint unchecked, live with provisional keys, live past the deadline, a stale list, no free nonce, the coin held, a cap that would veto, a consistent neutral wallet | `draw 8: … left: false right: true` |
| `…review_b10_age_out_is_the_older_and_the_unknown_coins_of_lane_w` | by hand: age 300 acts (no copy), 301 copies (the acted plan's row, R1, flip), 5,000 copies, unknown copies (`null`), age 0 and a trigger before the create do not, no curve does not, lane C never; the serde names | `age 301: skipped for age alone` |
| `…review_b10_age_out_applies_the_population_gates_and_the_curve_checks` | the floor (at / one lamport under), a bound, 60 SOL / 60 SOL + 1, mayhem, the launcher's own buy, complete, `vs == 0`, `vt == 0`, stale, refused; a sell, PumpSwap, not listed, creator-only, cold, unmapped neutral; a consistent neutral wallet opens | `setup: the plain old coin opens a copy` |
| `…review_b10_age_out_reads_none_of_our_own_state` | a stale list, no nonce, the clock past the deadline, every cap closed, the loss stop, a zero balance, the coin held — shadow and live, both engines: the same copy opens and the decision is still the age skip; KILL / HALT / gap: not an age skip, no copy | `older: setup` |
| `paper_age_out::tests::an_age_out_row_is_the_acted_row_under_its_own_name` | put the acted name back and take the two fields out, and the copy's line is the acted trigger's line byte for byte (both sizes, unknown and older); an acted line carries neither key; it reads back; both families off → nothing; study arms alone → the ten | `left: 0 right: 2` |
| `…age_out_rows_leave_every_other_row_as_it_was` | the same feed into two books (an acted trigger, a late-default copy, our own fill) with and without three age-out copies opened before, between and after them — on the acted coin too: the file without its `paper_age_out` lines is the other file byte for byte; the copy on the acted coin is the acted line under its name | `left: 0 right: 2` |
| `paper_thread::tests::an_age_out_copy_is_one_message_and_a_refused_one_censors_nothing` | inline and threaded books write the same lines; a full queue of two refuses the copy at once (`false`), `dropped()` stays 0, and the acted trigger's windows are written uncensored; a handle whose thread is gone refuses too | `left: 0 right: 2` |
| `config::tests::paper_age_out_defaults_on_needs_the_study_arms_and_is_named` | default on; `{ "age_out": false }`; the summary line either way; refused without the study arms (naming the key and `paper.arms.study`); all four off allowed; mistyped keys; every shipped config loads with the default and writes no block | the old summary line |
| `runtime::tests::review_b10_a_trigger_skipped_only_for_the_coins_age_opens_a_paper_copy` | five triggers at one slot: an old coin, a coin of unknown age, the old coin under the floor, a coin in its creation slot, a coin inside the window → `age_out_of_range ×3, age_unknown, act`; four `paper_age_out` rows (R1 as `decide` projects it, `fill_position` 0, 27 arms, the age / `null`, the skip, the trigger's key), two acted rows without the keys, one BUY built; counters 2 / 0; and with `paper.age_out = false`: the same decisions, the decision rows and the intents byte for byte, every other paper row byte for byte, no `paper_age_out_*` key in the counters | `(0, 0)` vs `(2, 0)` |
| `…review_b10_a_live_run_opens_the_copy_and_sends_nothing` | live (engine v2): the copies open; no intent, no nonce leased, nothing sent, no chain read asked (an unseen coin's mint was never checked), the risk snapshot unchanged; KILL first → no copy; a paper thread that takes nothing more → `dropped` 1, the decision returned all the same; four rows, no other | `(0, 0)` vs `(2, 0)` |

`arms_report.py --selftest` (run with `TMPDIR` = the scratch dir): extended with ten `paper_age_out` rows beside the
synthetic folder's others (two coins the acted rows trade too, the three buckets, a row written without the two keys,
a void row, a gap row, a 3 SOL row) and their decision rows; it asserts the counts per bucket, the flip's mean and
clustered SE in a bucket against `cr1` itself, one coin → no SE, the row without an arm outside the tie set, the
paired column against `flip+protect`, the split by the lead's third, the archive figures beside each bucket, the
sentence, and — on the folder WITHOUT such rows — that no age-out table exists and every other table is the table it
was (the JSON of the non-age-out populations is identical with and without the copies). Seen to fail with the
age-out population left out of `analyse` (`<scratch>/b10/arms_selftest_failfirst.txt`: `AssertionError: []`);
passes with it. The pristine script, run on a folder with age-out rows, neither crashes nor mixes them in (it counts
them under `paper rows:` and tables nothing of them).

**Existing tests touched, and why.** `config_tests.rs` `paper_switches_default_on_and_the_two_dependent_ones_need_the_study_arms`:
its "everything off" JSON now names the fourth switch (`"age_out": false`) — with `age_out` on by default and needing
the study arms, the old all-off JSON is refused by the rule the brief asked for, naming `paper.age_out`; the
assertion ("everything off is allowed") is unchanged. Struct literals that would not compile without the new field:
three `PaperCfg { … }` in `config_tests.rs`, four in `runtime/tests.rs` (`age_out: false` on the two all-off ones),
one `PaperPosition { … }` in `paper_tests.rs` (`age_out: None`). No assertion of any existing test changed.

### 4. The extra work on the decision thread (item 4)

On every trigger: one more `match` on the decision's discriminant (a compare and a branch). On the two age-skip
paths only, with the family on: (i) `age_out` — `admit` again, i.e. the same gates `decide` just ran (two `HashMap`
lookups of the lead on the list snapshot — `get_role`, `contains` is not reached — one scan of the ≤ 6 engine rows for
the class name, the string match of `engine_class_of`, the age arithmetic, the lane-W compares), then `project_r1`
(the forward quote: two `u128` multiply/divides) and `exit_spec` (a struct copy; an engine row's base is `Tick`, no
heap); no allocation, no lock, no syscall; (ii) if `Some`: `open_age_out` — a `TriggerKey` copy (≈80 bytes), the two
small `String`s `open_trigger` also allocates on an acted decision (`class`, `engine_class`), an `ExitSpecPinned`
clone (no heap), one `try_send` on the bounded channel (a CAS on the array queue's tail and a memcpy of the message
into a pre-allocated slot; a futex wake only if the paper thread is parked — as for every other paper message),
one counter increment. A full queue returns at once and the copy is dropped and counted; nothing waits.

### 5. The replay check (item 6; the 2026-10-03 recordings)

`<scratch>/b10/hft-bot.after` (the live-featured debug binary the first final test run built; `--version`: features
`laserstream,live`, as the baseline's) replayed run_7 and run_8 with the baseline's replay config (the family ON by
default) and with `"paper": { "age_out": false }`, compared with `cmp` against `<scratch>/b10/before_N`:

| config | file | run_7 | run_8 |
|---|---|---|---|
| `paper.age_out = false` | every file (`paper_positions` included); `counters.json` but for `max_rss_kb`; `run_summary.json` but for its two log paths | **byte-identical** | **byte-identical** |
| on (the default) | triggers, decisions, intents, live, `book.json`, `nonces.json`, journal | identical (17,547 / 55 / 13 / 0) | identical (1,906 / 77 / 32 / 0) |
| | `paper_positions` | 12 → 30 lines; **without its `paper_age_out` lines, byte-identical** to the baseline's 12 | 32 → 40 lines; the same, to the baseline's 32 |
| | `counters.json` | `paper_age_out_opened: 9` (new key), `paper_positions` 12 → 30, `max_rss_kb` | `paper_age_out_opened: 4`, `paper_positions` 32 → 40, `max_rss_kb` |

**What opened, and why the rest did not.** run_7 (the longer window, started with an empty curve cache, so every coin
older than the process is of unknown age): 25 age skips on the decision rows, all `age_unknown`; copies on **9** of
them (18 rows: 9 at 1 SOL, 9 at 3 SOL); the 16 others were buys under the 0.5 SOL trigger floor on the curve-side
amount — the population gate, as for an acted trigger. run_8 (3 minutes): 9 age skips — 8 `age_unknown`, 1
`age_out_of_range` (age 459 slots); copies on **4** (8 rows): 3 unknown and the one at age 459; of the 5 others, 4 were
under the floor and 1 a declared bound (`size_exact == false`). No copy was dropped (`paper_age_out_dropped` absent =
0). A `paper_age_out` line is the size of an acted line (run_8: 20.9 KB against 22.4 KB on average, 27 arms).

`hft-replay-join --paired` on the replayed run_8 paper file: the table is the baseline's (32 positions), byte for byte
but for the path line — the age-out rows are left out. `arms_report.py` on both replayed folders runs and tables them
apart (`<scratch>/b10/arms_after_on_{7,8}.txt`); run_8's head, for the shape — **a count, not a result** (4 and 9
copies on 3 and 5 coins, every one `age_unknown` but one):

```
by the skip on the decision row: age_out_of_range 1, age_unknown 3
| coins | the flip here, per SOL ± SE | the archive (flip at position 1, 1 SOL) |
| inside the window (this run's acted lane-W triggers, same size) | +0.1070 ± 0.0436 on 14 positions / 7 coins | +0.108 ± 0.002 (23,541 triggers) |
| coin age 301-3000 slots | +0.0500 ± n/a (one coin) on 1 positions / 1 coins | +0.090 ± 0.003 (6,656 triggers) |
| coin age over 3,000 slots | no usable row | +0.043 ± 0.013 (642 triggers) |
| coin age unknown (created before the run saw it) | +0.1165 ± 0.0081 on 3 positions / 2 coins | +0.087 ± 0.003 (8,691 triggers) |
```

Hand checks with the built binary (files only; a dummy `HELIUS_API_KEY`, no `.env`): `check-config` on the replay config
→ exit 0, `paper arms: … late-default copies on (paper.late_default), copies of lane-W triggers skipped only for the
coin's age on (paper.age_out) — 27 arms on every acted trigger at 1 and 3 SOL, on each age-out copy, and on each of our
own landed buys in a live run`; with `age_out: false` → `… age off (paper.age_out) — 27 arms … and on each of our own
landed buys …`; study and target arms off with `late_default: false` → exit 2, `FATAL paper.age_out: needs
paper.arms.study: an age-out paper copy is valued by the study arms (its figure is the flip)`; all four off → exit 0,
`… 0 arms on every acted trigger: no paper position is opened`; `{"ageout": false}` → exit 2, `unknown field `ageout`,
expected one of `arms`, `late_default`, `age_out``.

### 6. Final runs (laptop, one at a time, `nice -n 10 … --jobs 2`; `<scratch>/b10/final_summary.txt`)

| command | result |
|---|---|
| `cargo test --features laserstream,live --jobs 2` | **613 passed, 0 failed** (602 + 11), 109 s |
| `cargo test --features laserstream --jobs 2` | **567 passed, 0 failed** (556 + 11), 99 s |
| `cargo test --jobs 2` | **557 passed, 0 failed** (546 + 11), 94 s |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean |
| `cargo clippy --all-targets --jobs 2 -- -D warnings` | clean |
| `python3 bot/scripts/analysis/arms_report.py --selftest` (`TMPDIR` = the scratch dir) | passes (`<scratch>/b10/arms_selftest.txt`) |

Logs: `bot/logs/batch10_{failfirst,pass,pass2,pass3,test_live,test_laser,test_default,clippy_live,clippy_default}_20261004.log`.
The eleven: 5 in `decide::age_out_tests` (one of them the pin), 2 in `paper_age_out::tests`, 1 in `paper_thread::tests`,
1 in `config::tests`, 2 in `runtime::tests`.

### 7. Files touched

- `bot/src/decide.rs` — `AgeRule`, `Admitted`, `admit` (steps 1–5, moved out of `decide` unchanged), `projected_u64`,
  `decide` = `admit(Enforce)` + its tail (unchanged text), `AgeSkip`, `AgeOut`, `age_out`; the module note. 
  `bot/src/decide_age_out_tests.rs` (new, 791 lines: the verbatim copy of the old `decide`, the sampler, 5 tests).
- `bot/src/paper.rs` — `PaperLine::age_slots` / `skip`, `PaperPosition::age_out`, `PaperBook::opened_age_out`, the
  `ev` branch; the re-export. `bot/src/paper_age_out.rs` (new) — `AgeOutTag`, `PaperBook::open_age_out`;
  `bot/src/paper_age_out_tests.rs` (new, 2 tests). `bot/src/paper_own.rs`, `bot/src/paper_tests.rs` — the literal.
- `bot/src/paper_thread.rs` — `PaperMsg::OpenAgeOut`, `PaperHandle::open_age_out`, 1 test.
- `bot/src/config.rs` — `PaperCfg::age_out`, the rule, the summary line. `bot/src/config_tests.rs` — 1 test; the
  batch 9 test's "everything off" input and its three literals.
- `bot/src/runtime/mod.rs` — the two counters, the second evaluation and the push in `on_trigger`.
  `bot/src/runtime/tests.rs` — 2 tests, 2 helpers; four literals.
- `bot/src/bin/hft-replay-join.rs` — `paper_age_out` lines left out. `bot/src/lib.rs` — the module.
- `bot/scripts/analysis/arms_report.py` — the `paper_age_out` population (age buckets, thirds, the flip beside the
  archive and the run's own acted rows, the sentence), `--selftest` extended; `README.md` there.
- `bot/SPEC.md` §1 (the file table), §5 step 3 (a pointer), §8.3 (the dated note); `docs/TUI_SPEC.md` §2.1 (the
  switches line and its config column), §6; `docs/HOW_IT_WORKS.md` (the one place that names the report);
  `bot/BUILD_LOG.md`.
- Not touched: any engine file, any shipped config, the decision row, anything under `research/` or `scorer/`.

### 8. For the lead

1. **Choices made here** (routine; `docs/DECISIONS.md` if wanted): the live-only mint check is not applied to a paper
   copy (a coin of unknown age has never had its mint checked — the RPC backstop for coins whose creation was not
   seen is deliberately not wired, `book.rs`; the cached refusal IS read; no fetch for a paper row); a refused
   age-out push is counted apart and censors no open window; `paper.age_out` needs `paper.arms.study` exactly as
   `late_default` does, so an "everything off" config now has to name four switches (batch 9's scratch
   `config.tiers.replay.all_off.json` would be refused today — it names three); the row keeps `fill_position` 0 and
   the acted row's `base_arm` (the flip), no `mint_checked` field.
2. **If the window is ever widened, two things the paper rows do not carry:** on a coin of unknown age the human
   LAUNCHER is unknown (the cache holds the curve's stored creator — a PDA on a holder-reward coin), so the lane-W
   self-buy check and the protect arm's creator interrupt read the stored creator there; and a live buy on such a
   coin would be `MintUnchecked` until the mint-extension check is wired for coins whose creation was not seen.
   Neither changes what the rows measure (the flip is a time tick), both would need building before a live buy.
3. **What "unknown age" is in the bot:** a coin created before the process started, or one the curve cache (capped,
   FIFO) evicted and saw again through a trade. In a run started cold most old coins are "unknown" rather than
   "301–3000" (run_7: 25 unknown, 0 out of range), so the unknown bucket will dominate the early hours of every run;
   the 301–3000 bucket fills as the run ages past 300 slots of its own creates. The report keeps them apart.
4. **Volume:** on the archive the family is ~65% more triggers than the acted lane-W ones; a row is ~21 KB with 27
   arms, two rows a trigger. On the two replays the paper file grew 2.5× (run_7) and 1.2× (run_8). The paper thread
   does the work, off the decision thread; disk is the thing to watch on a long shadow window.
5. **Found, not changed:** the trigger floor removed 16 of 25 and 4 of 9 age skips here — the family samples the
   same population gate as the acted rows, by design; the sizes under it were mostly 0.03–0.15 SOL buys.

Nothing committed. No network call, no `.env`, no key file, no SOL.
