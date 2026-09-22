# Day-5 execution plan — written 2026-09-14, BEFORE the data is complete

**Stop time: 2026-09-16 17:52 UTC.** Written in advance so the procedure is fixed before anyone sees
the result, and so it survives this session ending.

---

## A. At the stop — data preservation first, analysis later

**1. Clean stop.** One `kill -INT` to the `run_forever.sh` pid. Never Ctrl-C in the tmux pane: that
signals the whole process group and can orphan the recorder's `gzip` child. Wait for the process to
exit and confirm `logs/run_forever.log` reports **exited 0**.

**Allow the final checkpoint write far longer than you think.** Measured 2026-09-14: normal writes run
3-33 s, but one took **134,781 ms (2m15s)** after a reconnect, and the file is growing ~380 KB per
write - 332 MB at 16:32 on 09-14, so expect **~440 MB and potentially 3+ minutes at the stop**.
**Wait at least 5 minutes before concluding anything is wrong, and never kill the process during a
checkpoint write** - a truncated file loses the entire accumulated book (~450k outcomes). The swap
script already waits 240 s for the process to exit; if it aborts on that timeout, check whether a
checkpoint is still in progress (`ls -la out/state.json*` for a growing temp file) before acting.

**2. Copy the recordings off IMMEDIATELY — this is the only irreversible deadline.**
`--record-keep 168` deletes by **file count, not age**. At 2026-09-14 08:00 there were 93 rows files;
deletion begins at 168 closed files, roughly **2026-09-17 ~12:00 UTC**, leaving about 18 hours of
margin after the stop. Every restart closes a file early and shortens that. **Do not rely on the
margin** — copy `out/rows/` (both `triggers_*` and `tails_*`) to a separate location before anything
else, and verify the copy before touching the originals.

**3. Snapshot the derived state** alongside the rows: `state.json`, `registry.json`,
`registry_archive.jsonl`, `follow_list.json` + `.csv`, `wallets_latest.json`, `creators_latest.json`,
`recorder_meta.json`.

**4. Integrity check before trusting anything.**
- `gzip -t` every `triggers_*.gz` and `tails_*.gz`.
- Row key sets must still be **W 96/105, C 95/104**, schema version **5**.
- Tail lines must be **22 keys**, `tail_schema_version` 1, every vector **70** long, `k0/k1` = 21/90,
  and **no zero prices**.
- Tails must join to rows on `(lane, m, s, lead_u, lead_txi)`. Scan a matched window of rows files or
  the join rate will look falsely low — a tail is written ~36 s after its row.

**5. Record the final counters** for the data-quality section: rows written/dropped, tails
written/live/voided/broken/dropped, gaps, voided triggers, reconnects, and
**`wallets_evicted` / `creators_evicted`**. If eviction is not 0, some wallet history was truncated
during the run and every wallet figure must be reported with that caveat.

**6. Known coverage holes that MUST appear in the data-quality section** (both are machine-side, not
code faults; gapped slots are voided by design so no row is mis-scored):
- **2026-09-13 17:15–17:32 UTC, ~8 min** — compiling on the recording box starved the scorer; a 294 MB
  checkpoint write took 154 s, the engine channel filled, 22,991 notifications dropped, 169 triggers
  voided.
- **2026-09-14 01:24–02:54 UTC, ~1 h 56 m** — the laptop hit its critical-battery action and
  hibernated. One gap on both feeds, slots 446850342–446867724 (17,382 slots). Nothing dropped; the
  data was never received.

---

## B. The analysis — in this order, nothing added

The comparison list is **closed** (`PRE_REGISTRATION.md` §5.7). Anything not named in §2–§4 is
exploratory (§6.1) and may not change the live engine without its own out-of-sample confirmation on
data collected *afterwards*.

**Order:**
1. **H1 (primary)** — does the skip rule's mechanism predict forward return: H1a (flow) and H1b
   (price ≥ 1.10). `pump_curve` SOL-quoted rows only; holder-reward rows excluded (§4.2). The verdict
   turns on the single pre-declared primary cell of §4.
2. **H2** — the hold-extension policy test.
3. **H3–H5** — the v3 confirmations (G rule conditional, creator class gate, hot flag separation).
4. **W0–W3** — the wallet-list confirmations. **This is the answer to "are the ranking thresholds good
   enough" — see section C.**
5. **Exploratory**, reported separately and never with the same visual weight: the tails
   (`TAILS_ANALYSIS_PLAN.md`), cap = 2, the non-affiliated flow arm, non-pump venues, other sizes and
   positions.

**Method, fixed (§5):** split by time at the median slot, derive on the earlier half and score on the
later; never pool venues; clustered SEs everywhere; report **tie sets at 2 clustered SEs, never an
argmax**; carry n, clustered SE and the **discordant** count on every figure; a cell under **30
discordant rows** in the held-out half is provisional and enters no ranking.

**Adoption bar (§6):** positive in the derive half, clears a sign-flip permutation test at family-wise
α = 0.05 (1,000 draws, statistic = max paired *t* over every arm searched) in the held-out half, and
rests on ≥ 30 discordant rows. **A tied or negative result is a successful study** and will be written
down as such.

---

## C. "Are the pump_scorer ranking thresholds good enough?" — how this gets answered

It is answered by **W0–W3, which are already pre-registered with their decision rules fixed**
(§3.1). It is **not** answered by searching for better thresholds after seeing the data — that would
add arms to a closed list (§5.7) and manufacture exactly the confident false edge the project's
standing rule warns about.

| Test | What it asks | If it fails |
|---|---|---|
| **W0** | Does registration carry forward excess? Universe mean second-half excess > 0 | **The scorer's registration has no forward value and the list is not used at all.** This is the gate on the whole approach. |
| **W1** | Does the crowd-entry habit cost anything? Busy share ≥ 0.75 minus < 0.25, predicted ≈ 0 | Passes as stated; a large negative would mean the busy-share signal should become a gate |
| **W2** | Do own entries under water predict less excess? | **Remove the `buys_tops` gate from the filter** |
| **W3** | Does creation-slot history predict less excess? | **Remove the `creation_buyer` gate from the filter** |

Universe and split are fixed: every wallet registered before the dataset's median slot — **including
dropped and demoted wallets, so there is no survivorship bias** — judged only on its triggers after
that slot, needing ≥ 5 second-half mints. SEs are clustered two-way on wallet and mint, which will
widen them.

### TWO TRAPS IN THIS DESIGN, found 2026-09-14 by an interim run — fix before the confirmatory pass

**1. "≥ 5 second-half mints" silently empties lane C.** If the filter counts distinct *clusters* and
the lane-C cluster is the creator itself, every creator counts exactly 1 and **no creator can ever
clear a floor of 5**. Measured: max distinct clusters per creator = 1, max distinct *mints* = 11;
0 creators clear the floor by cluster, 8 clear it by mint. In the interim run this took lane C
membership from **0 to 80** once corrected, i.e. the uncorrected version would have silently reported
"lane C has no data" for ~293 registered creators while looking like a normal null. **Count distinct
MINTS, not clusters, and assert the lane-C member count is non-zero before trusting any lane-C figure.**

**2. The median split must be computed over IN-SCOPE rows only.** Taking the median over all rows
(including the venues and holder-reward rows the study excludes) moved the derive/score boundary by
**156,114 slots ≈ 13.7 hours** versus the in-scope median. Compute the split after applying the scope
filter, not before.

Neither trap is hypothetical: both fired on real data in the interim run, and both would have produced
a plausible-looking but wrong confirmatory result.

### THREE MORE, from the exit-policy replay of 2026-09-14 (`interim_exit_replay/`)

**3. Snapshot `follow_list.json` at the stop, before anything else.** The live scorer rewrites it
during the run (three versions were seen in one afternoon, 303/197 → 304/196 → 303/197 entries). Any
follow-list-restricted analysis must embed the snapshot it used, or it is not reproducible.

**4. "Hold until the buying fades" must be defined by a DECLINE, not by a sign.** With a cumulative
since-previous-chunk flow window, the flow sign locks positive and the deferral never releases: 1,090
of 1,306 twap trades ran into the slot-90 clamp, so that arm measured "hold to 90 minus the ladder",
not "the ladder with skips". Use the per-slot window, or a criterion such as flow over the last N
slots falling below a fraction of its peak, and report the censored share with every figure.

**5. The deployed follow list is flattered ~5x by circularity.** The same base schedules earned
+0.079 to +0.099 SOL/SOL on the deployed list and +0.014 to +0.027 on the registered-before-median
list. Any figure quoted "on the follow list" must say which list, and the out-of-sample one is the
only one that means anything for a wallet we would actually copy tomorrow.

**Honest expectation to set now:** the likely outcome is that some gates confirm and some do not
separate. "This gate does not separate at this sample size" is a real result and will be reported as
one, not quietly dropped or replaced with a tuned alternative.

**Already-logged interim looks** (§8.1) that must be restated in the final write-up: a W2 early look on
2026-09-13 ~10:50 UTC, and H1a/H1b point estimates printed once in the same investigation.

---

## C2. GO / NO-GO — written 2026-09-14, BEFORE the data, because the user asked whether the system is
## worth building at all

Declared in advance so the answer cannot be rationalised after seeing the result. The user's question
deserves a falsifiable commitment, not an opinion formed once the numbers are in.

**STOP and say so plainly if ANY of these holds:**

1. **W0 fails.** Registration carries no forward excess. Already pre-registered (§3.1): "A failed W0
   means the scorer's registration has no forward value, and the list is not used." That is fatal on
   its own - there is no system without a list that predicts.
2. **The consistency separation does not replicate.** Measured 2026-09-14 on 4.5 days: lane W >= 5
   coins, consistent +0.0701 +/- 0.0029 against not-consistent -0.0074 +/- 0.0009. If, on the full
   five days with the derive/score split, consistent-vs-not fails to separate at 2 clustered SEs in
   the held-out half, the one real edge found in this project did not survive and the thesis is dead.
3. **Same-slot landing fails.** If the landing test (~0.01 SOL, section E) shows we cannot land in
   the trigger's own slot at a usable rate, every measured position-1 edge is unreachable and the
   arithmetic collapses: one slot late is negative in every entry class.

**STOP ALSO if TWO of these hold together:**
- The honest (non-circular) out-of-sample edge stays at ~+0.02/SOL with no path to 2-3 SOL sizing,
  which is the size that clears a competitive landing cost.
- No exit policy separates from its runner-up anywhere (currently true: 0 of 10 live cells).
- Landing cost per landed position exceeds the honest edge at the size we can actually run.

**PROCEED only if** a consistency-gated list clears landing costs at a size we can run, on data that
did not select it.

**Note the asymmetry, which is why waiting is right.** Reaching this decision costs ~50 hours of
already-paid recording plus ~1 SOL for the landing test. Acting on it costs 100 SOL of bankroll plus
~10.6 SOL/month of infrastructure. The decision point is cheap; the commitment is not.

**Bias to guard against:** whoever runs this analysis will have built the thing being judged. Sunk
cost pulls toward "keep going". The criteria above exist precisely so that pull cannot decide it.

## D. Scope discipline on the dataset itself

The confirmatory dataset is the **pre-declared five-day window**. Recording may continue afterwards for
future work, but the confirmatory analysis uses the declared window. Extending the window *because the
answer was unwelcome* is p-hacking and is not permitted.

---

## E. Other day-5 tasks (not blocking the analysis)

- **Rebuild the stricter follow-list spec** (substantial; the user asked for it on 2026-09-14). The
  *finding* is measured and holds: gate on **consistency** - profitable in both halves of its own
  prior history - not on depth. Lane W >= 5 coins: consistent +0.0701 +/- 0.0029 against
  not-consistent -0.0074 +/- 0.0009; lane C >= 5 launches +0.0722 +/- 0.0062 against -0.0103. Depth
  past ~10 coins DECAYS to zero (+0.0001 at 100 coins) and turns negative by trigger count, because
  deep entries are high-frequency bots with no per-trade edge. Evidence and scripts:
  `docs/study_final/strict_list_design/` (depth_study/).
  **The spec in that folder's DESIGN.md must NOT be implemented** - 17 red-team findings, 6 critical
  (threshold chosen by looking at the scores; a clause that re-derives the floor on the confirmation
  slice, making it unfalsifiable; two promotion gates reading data the design declared off-limits;
  new per-entry state wiped every round by the wholesale assignment at `registry.rs:727`; armed list
  actually falls 302 -> ~42 wallets, 7.2x not the claimed 3.5-5x, against ~2,400 lane-W triggers/day;
  and re-evaluating consistency every round while admitting on first pass is best-of-N over time).
  Rebuild it here with every threshold declared BEFORE looking at the day-5 slice, and read it
  together with the W0-W3 verdicts, which test the same question on the same data.
- Build the co-buyer map ("who buys behind me").
- Any compiling happens **only while the scorer is stopped** — compiling on this box during recording
  already cost 8 minutes of data once.
- Optional: emit the exit spec in `follow_list.json` `bot_hints` once H1/H2 have a verdict.
