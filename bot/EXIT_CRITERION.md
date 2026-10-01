# bot/EXIT_CRITERION.md — the Phase-2 exit criterion, declared before the 24-hour shadow run

Written 2026-09-19 (step 4, W-D), **before any 24-hour run started**, from `bot/SPEC.md` §11 verbatim —
this file is the criterion, not a summary of it. Nothing in it may be changed after the run starts; a row
that turns out to be unmeasurable is recorded as unmeasured in `bot/BUILD_LOG.md`, never re-worded.

Run stamp: **not started** (`bot/scripts/shadow24h.sh` is prepared and waits for the user's go).
Fill in here at the start: `run stamp = ____________`, `out dir = bot/out/shadow24h_<stamp>`,
`engine sha256 = ____________`, `list snapshot = ____________`.

## 0. Preconditions (each must hold when the run starts, or the row it feeds is unmeasured)

| precondition | why | who |
|---|---|---|
| **The scorer runs beside the bot, v1-capable, with `--record-triggers`, for the same hours** | the "decisions vs study replay" and "curve state vs rows" rows join the bot's own logs to the scorer's rows and tails; without them both rows are unmeasured. The scorer has been stopped since 2026-09-16 17:52 UTC and **never compiles while anything is recording** (`CLAUDE.md` §0, §7; SPEC §13) | user's go |
| **The follow list is fresh** | a snapshot older than `list.max_age_s` stops new BUYs (`SkipReason::ListStale`), and the §11 class comparison is against "the snapshot at `s`" | user / scorer |
| **The engine JSON is the one the run pins** | every acting rule and the paper arms' `L` / `C` / timeout come from it; its sha256 is on the recorder header and in `run_summary.json` | automatic |
| **The machine is the 3.7 GB WSL laptop, shadow only** | nothing is sent; the default build has no relay client at all (SPEC §0). RSS ≤ 512 MB is a gated row below | this box |
| **Credits**: pump.fun-only WS subscription (`docs/DECISIONS.md` 44) | measured on the 10-minute proof run: 461 kB/s of frames, 33–45 k credits/h → **≈ 0.8–1.1 M credits for the 24 hours** at 2 credits per 0.1 MB. The run's own meter (`meter.json`) stops it at `risk.credits_per_day` | user's budget |
| **Pre-confirmation and LaserStream are off** unless the plan is Professional | the hit-rate row then prints `-` and is reported as unmeasured, never as 0 (SPEC §13) | user |
| **`hft-replay-join` and the harness sync test are built and green before the run** | they are what reads the run; a criterion whose tool is written afterwards is not a criterion | done (step 4) |

## 1. The criterion (SPEC §11, verbatim)

| criterion | measurement | pass rule |
|---|---|---|
| replay-clean | the 24 h shadow run's frames replayed `--pace fast` and `--pace slot`; `hft-replay-join --diff` against the live logs | **0** differing lines in `decisions_*` and `intents_*` (signatures included — the shadow key is deterministic). **Tolerance since 2026-09-30** (step 3C: the live merge has no settle hold, `bot/SPEC.md` §3.1): a row may differ **only in `first_seen`** — a trigger both feeds delivered within the stamp-to-channel skew is consumed live in arrival order and replayed in stamp order. Such rows are at most the live run's `counters.merge_reordered`, are listed one by one, and count as differing for anything else on the row. `hft-replay-join --diff` does not apply the tolerance itself yet; the listed rows are checked by hand against that counter. **Precondition since 2026-09-30 (step 3D)**: the live run's `counters.log_lines_dropped`, `trigger_log_dropped` and `paper_dropped` are all **0** — the logs are written by a side thread that drops a line when its queue is full, so a run with a drop has a hole the replay does not, and is not comparable. |
| decisions vs study replay | join to the scorer's rows (**precondition: the scorer, v1-capable, runs with `--record-triggers` on this box during the 24 h shadow — the user's go, CLAUDE.md §0**) for the same hours, gap-free windows only; both sides filtered by the §5 item 4 flags | every lane-W row whose `lead_u` is on the list snapshot at `s` has a decision line (recognition **100%**); class mismatch **0** where the snapshot is the row's; `R1` integer-equal to `positions["0"].vs/vt` on **100%** of joined direct / GMGN / Padre / mobile rows and within ±1 lamport / ±1 token unit on Axiom (its inner buy is the client's `buy(amount, p1+1)`, `terminals.md:194-198`); exit base per class equals the engine's (`flip` W, `hold5` C); every mismatch explained in `BUILD_LOG.md` or fixed |
| curve state vs rows | per paper position, `vs_end_k, vt_end_k, buys_all_k, sells_all_k, lead_sell_lam_k, creator_sell_lam_k` for k ≤ 90 against the row (k ≤ 20) and tail (21..90) | **0** integer mismatches on gap-free windows; gap-touched windows voided on both sides |
| tier-2 cross-check (§4.5) | per terminal: side mismatch count, exact buy size within ±2 lamports, exact sell size equal; bounds tested as `event ≤ bound` | side mismatches **0**; size mismatches ≤ **0.1%** and bound violations **0** per terminal with n ≥ 200, else the layout is wrong and is fixed before Phase 3 |
| detector discards | discards per (terminal, hour) vs the baselines Axiom 0/538, Padre 5/607, mobile 6/332, GMGN 0/722, direct v2/USDC only (`terminals.md:153-159`) | alarm when the hourly share exceeds `baseline + 3·sqrt(baseline·(1−baseline)/n) + 1/n` at n ≥ 50; the run passes when every alarm is explained |
| pre-confirmation hit rate | when the feed is on: `preconf_seen / triggers_on_backbone` by hour and lane (status is always 1 under §3.2's request); `recv_ns` delta distribution | **reported, not gated**; prints `-` on the WS-only plan |
**The `≥ 2,000` floor below means 2,000 PAIRED POSITIONS (distinct trigger × size cells), not 2,000 written lines.**
*(Settled in writing 2026-09-20, BEFORE the run ended, precisely so the reading cannot be chosen afterwards —
DECISIONS 61(i). Every acted trigger writes two paper lines, one at 1 SOL and one at 3 SOL, and the paired table's
cells are per size, so "2,000" was ambiguous between ~2,000 and ~4,000 lines. The floor is per size cell.)*
**And the row is expected to come back UNRESOLVED on this run**: measured lane-W-hot paired positions run at ~43/h
and the bot self-stops on its credit budget at ~22.5 h, reaching ~1,000. At that n the rule's own `≥ 2 CR1 SE` bar
is **+1.55% per SOL** instead of the +1.10% that 2,000 would give. **Do not lower the floor to make it clear** — the
bar moves with n automatically, so a smaller sample admits *fewer* arms, not more (`bot/BUILD_LOG.md`, 2026-09-20).
Report the arms with the resolution achieved and leave them on paper.

| paired exit arms (adoption) | `hft-replay-join --paired` on `sol_live` (the bracket's later end: `end(k)` for ticks/protect, `end(k+1)` for flow/green, §8.3), **at position 1** (`positions["1"]` of the joined row), size 1 SOL and 3 SOL, scenario B | an arm is adopted into the engine JSON only if `arm − base ≥ +2 CR1 SE` on **≥ 2,000** paired lane-W-hot positions, positive in **both** time halves, and `≥ 0` after scenario B (decisions 32/37, `docs/DECISIONS.md:122-128`, `:170-177`); otherwise it stays paper. **`hold6`/ladders are reported, never adoption candidates** (decision 37). `sol_replay` for flip and hold5 at position 1 is reported beside the study's own figures on the same coins; position-0 figures beside them as the upper bound |
| engine keys shadow must fill | distributions of `1 − fill/t_quote` (BUY), `1 − realised_net/projected_net` (SELL tick, `sol_live` vs `sol_replay`), slot-to-slot net-payout drop on falling positions | reported with n and quantiles; the **engine owner** writes the keys after declaring the quantile |
| run health | 24 h continuous on the laptop in shadow; `events_dropped`, ingest drops, recorder drops; RSS | drops **0** outside recorded silences; RSS ≤ 512 MB; the run is extended, never shortened, until lane-W-hot paper positions ≥ 2,000 |

**The whole phase passes when every gated row passes and every reported row is in `BUILD_LOG.md` with n and SE.**

## 2. How each row is read off the run (the commands, so no judgement is needed afterwards)

```bash
RUN=bot/out/shadow24h_<stamp>
J=bot/target/debug/hft-replay-join

# replay-clean (both paces), against the run's own logs
bot/scripts/replay_diff.sh "$RUN" fast
bot/scripts/replay_diff.sh "$RUN" slot
$J --diff "$RUN"/decisions_<stamp>.jsonl "$RUN"/replay_fast/decisions_replay_fast.jsonl   # differ 0
$J --diff "$RUN"/intents_<stamp>.jsonl   "$RUN"/replay_fast/intents_replay_fast.jsonl     # differ 0

# decisions vs the study, the curve-state vectors, and the paired arms at position 1.
# --list is the recognition DENOMINATOR (rows -> decisions, not the other way round) and --engine
# gives the `act` and exit-base rows; without them those three rows print UNMEASURED.
# --window is the run's own first/last slot from run_summary.json (without it the denominator is
# the span of the decision lines, which cannot see a row before the first or after the last).
$J --decisions "$RUN"/decisions_<stamp>.jsonl --paper "$RUN"/paper_positions_<stamp>.jsonl \
   --rows  ~/pump_scorer/out/rows/triggers_*.jsonl.gz \
   --tails ~/pump_scorer/out/rows/tails_*.jsonl.gz \
   --list  bot/data/follow_list.json \
   --engine research/docs/study_final/results/FINAL_MATH_ENGINE.json \
   --window <first slot> <last slot>

# the arms as run (fill position 0 — the reported upper bound)
# 2026-09-20: `--lane W` REMOVED (DECISIONS 61(h)). Lane C is ~35% of everything the bot acts on and has been
# producing a full arm set at lane W's rate all along; this flag was discarding it at read time on a tool that is
# lane-agnostic. Print both lanes; the ADOPTION rule below still applies to lane W only, and lane C is REPORTED.
$J --paired "$RUN"/paper_positions_<stamp>.jsonl

# tier-2, discards, streams, drops, RSS
jq '.xcheck_by_terminal, .discards_by_hour, .counters' "$RUN"/counters.json
grep status bot/logs/shadow24h_<stamp>.log | tail -5
grep "Maximum resident set size" bot/logs/shadow24h_<stamp>.log

# the harness sync test on THIS run's own intents (§10.11; without the variable it takes the
# newest intents log under bot/out/**)
cd program/svm-tests && HFT_SYNC_INTENTS="$RUN"/intents_<stamp>.jsonl \
  nice -n 10 cargo test --jobs 1 --features e2e --test sync -- --test-threads=1
```

## 3. What the run does NOT decide

- **No adoption happens automatically.** `--paired` prints the table; the engine JSON is edited by hand,
  by the engine owner, and only for an arm that clears all three bars of the adoption row above.
- **Nothing here needs SOL.** The same-slot landing test (C2 criterion 3) is Phase 3 and is the user's
  call; the shadow run cannot answer it.
- **A row with no data is unmeasured, not passed.** If the scorer did not run, "decisions vs study replay"
  and "curve state vs rows" are recorded as unmeasured and the phase does not pass on the others alone.
