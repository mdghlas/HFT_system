# Resume state — pump_scorer v4 (StonkFun/LaunchLab + pump custom pairs)
Written 2026-09-11 ~14:00 UTC, before a context compaction. Read this first on resume.

## STRICTER FOLLOW LIST: the finding is solid, the SPEC must be rebuilt - 2026-09-14 ~15:00 UTC
User asked how to make the list strict so it stops admitting creators with few coins and wallets with
lucky hits. Measured on 470,664 in-scope rows; everything preserved in
**docs/study_final/strict_list_design/** (DESIGN.md, redteam.json 17 issues, measurements.json,
depth_study/ with extract/analyse/refute scripts).

**THE FINDING - depth is the wrong lever, consistency is the right one.** Forward edge by distinct
prior coins (lane W): 1 -> +0.0175, 5 -> +0.0205, **10 -> +0.0218 (peak)**, 30 -> +0.0146,
50 -> +0.0122, 100 -> +0.0001; by trigger count it goes NEGATIVE (-0.0045 past 200). Deep wallets are
high-frequency bots with ~zero per-trade edge, so a strict depth floor selects the wrong population.
**Consistency (profitable in BOTH halves of its own prior history) separates ~20x harder:** lane W
>=5 coins consistent **+0.0701 +/- 0.0029** vs not **-0.0074 +/- 0.0009**; lane C >=5 launches
**+0.0722 +/- 0.0062** vs **-0.0103**. For scale the target nets +0.081. Refutations passed: label
shuffle collapses r to ~0; dropping straddling coins changes nothing; age-0 exclusion changes nothing.
Caveat that did bite: ~60% of the edge is within-coin timing, not coin selection. Also: "active days"
could NOT be tested - nothing in a 4.5-day recording has more than 2 days of prior history.

**THE SPEC IS NOT USABLE - 17 red-team findings, 6 critical.** Do not implement DESIGN.md as written:
its depth floor of 10 was chosen by looking at the scores (best-of-N, the exact forbidden failure);
it said the floor would be re-derived at day 5, which makes it unfalsifiable; 2 of 6 promotion gates
read the data the design declared off-limits; the new per-entry state is wiped every round by the
wholesale assignment at registry.rs:727; the armed list actually falls 302 -> ~42 wallets (7.2x, not
the claimed 3.5-5x) against ~2,400 lane-W triggers/day; and re-evaluating consistency every round and
admitting on first pass is best-of-N over time.
**Rebuild at the day-5 stop**, with thresholds declared before looking, alongside the W0-W3 verdicts
which test the same question. Deriving it now would mean deriving it twice.

## ~/pump_scorer_holderfix IS REDUNDANT - checked 2026-09-14 ~16:10 UTC, safe to archive
A third scorer copy exists at /home/mdghlas/pump_scorer_holderfix (branch master, clean tree, binary
built 2026-09-12 21:32). It holds the dev-from-signer / holder-reward work as three commits on its own
`baseline:` root, so its history is UNRELATED to the live repo and its SHAs never appear there:
  baf161d  Holder-reward markets first seen through a trade name no stand-in creator (engine/recorder/v4_replay)
  fee3033  test fix (v4_replay only)
  cf35dd8  a_real_checkpoint_resumes_through_the_startup_path (main.rs only)
**All three are nevertheless IN LIVE**, re-implemented through ~/pump_scorer_crowd and shipped by this
session's swaps - verified, not assumed: the `holder_reward` hunk in engine.rs `on_trade` is byte-identical
between the two trees; `a_holder_reward_market_seen_first_through_a_trade...` and
`a_real_checkpoint_resumes_through_the_startup_path` are both present in live; live's v4_replay.rs has 8
tests to holderfix's 7 (live is a superset). So do NOT try to merge or cherry-pick that repo - it is
stale, not pending.

**It is demonstrably working in production.** Newest rows file, 5,230 pump_curve rows:
  3,795  is_holder_reward=false, creator set, creator_raw set   (ordinary coin, create seen)
  1,005  is_holder_reward=true,  creator set, creator_raw set   (holder-reward, create seen -> launcher)
    183  is_holder_reward=true,  creator=ZERO, creator_raw set  <- THE FIXED CASE, firing live
    240  is_holder_reward=null,  creator set, creator_raw null  (ordinary coin, create never seen)
      7  is_holder_reward=null,  creator=ZERO, creator_raw null

**One residual improvement, for the day-5 build (not a bug, a recoverable exclusion).** In the else
branch of that hunk, `is_holder_reward` is left None. When the trade carries
`holder_rewards_bps == Some(0)` the engine positively KNOWS the coin is not a holder-reward coin and
could set `Some(false)`; only `bps == None` (field absent) is genuinely unknown. Today those 240 rows
(4.6% of pump_curve rows) are "unlabelled" and the study's scope filter drops them, so this would
recover ~4.6% of rows. Do it at the stop, never mid-run: changing creator attribution partway through
would split the five-day dataset into two incompatible halves.

## EXIT-POLICY REPLAY DONE 2026-09-14 ~13:30 UTC - the user's actual question, answered on partial data
The user's question in their words: replay the target's exit schedules on our follow-list trades,
then again with his skip rule (hold while buys keep coming, resume the schedule when they fade),
and measure the difference per SOL at 1-3 SOL. Done: docs/study_final/interim_exit_replay/
(RUN_REPORT.md is the plain-language summary; RESULT.md/RESULT_TABLES.md the full grid; exit_replay.py
the script, which reproduces the rows' stored flip/hold/ladder on 18,000 comparisons with 0 mismatches).
**Answer on ~21 h of tails: the skip rule adds nothing separable in the positive direction on any of
the target's schedules; where it separates it is slightly negative (worst on dev launches).** The most
consequential number is about the LIST, not the rule: base schedules earn ~+0.09 SOL/SOL on the
deployed list but ~+0.02 on the out-of-sample list (5x circularity). Logged in PRE_REGISTRATION §8.1;
three practical lessons added to DAY5_EXECUTION_PLAN section C (snapshot the follow list; "buying
fades" needs a decline criterion, not a sign; always say which list). Re-run at the stop with ~3 days
of tails. Scorer untouched throughout (peak 172 MB, never below 917 MB free).

## DAY-5 IS PLANNED IN ADVANCE - read these two first at the stop (written 2026-09-14)
User's sequence, stated 2026-09-14: at the day-5 stop, run the study and the final math engine, then
report whether the pump_scorer ranking thresholds are good enough; THEN they give the go-ahead to
build the live system, and they intend to raise 100 SOL for it.

- **docs/study_final/DAY5_EXECUTION_PLAN.md** - the stop procedure (clean SIGINT, copy rows+tails off
  FIRST because --record-keep deletes by file count with only ~18 h of margin after the stop, integrity
  checks, wallets_evicted check, the two known coverage holes to declare), the analysis order, and
  section C: the threshold question is answered by the pre-registered **W0-W3** and NOT by searching
  for better thresholds afterwards (that would add arms to a closed list, PRE_REGISTRATION §5.7/§6.1).
  W0 failing means the follow list is not used at all; W2/W3 failing removes that specific gate.
- **docs/study_final/TAILS_ANALYSIS_PLAN.md** - written before any tail data was looked at, as required.
  Closed list of five questions, plus the biases every tail figure must carry (tails cover only ~3 days
  against the rows' 5.7, ~1% broken-tail selection effect, voided tails from the hibernation gap).

Both were written BEFORE the data completed, deliberately. Do not rewrite them after seeing results.

## RETRACTION PROPAGATED 2026-09-14 - "the target had a pre-execution feed" is NOT established
The user challenged the claim and was right. Evidence audit verdict: pre-CONFIRMATION sight is
established; pre-EXECUTION sight is not. The "558 front-runs" are 558 FAILED copies that hit the 2801
balance guard and bought nothing; on trades that filled, the target is ahead of the wallet in only 1.8%
of same-slot cut-ins and in 0 of 1,192 creation snipes; error 481 is the SLIPPAGE guard (arrived late),
not "too fast", and since 2801 is checked before 481 every 481 is a copy that arrived AFTER the wallet's
buy. A pre-confirmation-driven bot reproduces the same signature because a pre-confirmed transaction can
still fail to land. node1.me sells only post-execution streams, so it cannot be the claimed tap.

**Already corrected:** docs/final_system/VISIBILITY_LATENCY.md (rewritten), NODE1_PROBE.md (rewritten),
COLOCATION_AND_LANDING.md (TeraSwitch inference withdrawn; slot time is 350 ms since epoch 1020 on
2026-08-22, not a pending proposal), ANALYSIS_REPORT.md:222, MATH_ENGINE_V2.md:16,
LIVE_SYSTEM_DESIGN.md:155 and :222, math_engine_blueprint.json (481_too_fast -> custom_481_slippage),
math_engine_v2.json.

**STILL OUTSTANDING - do not rediscover these by accident:**
1. **Three conflicting 0x1c censuses** must be reconciled before any figure is quoted:
   router_re.json (5,505 / 558 / 2,098) vs target_system.json (5,485) vs blueprint:2223 (5,417 / 546 /
   2,061). The headline "558" changes depending on which is authoritative.
2. **Count DISTINCT INTENTS, not copies.** At 17-25+ copies per intent, 558 aborts could be ~25 events.
   Every per-copy ratio quoted anywhere is suspect until this is done.
3. **docs/final_system/FEASIBILITY_ANSWERS_DRAFT.md:83** still carries the old framing.
4. **The settling test** (join each 2801 abort to the wallet's buy and lamport trajectory) would decide
   it outright - but see item 5.
5. **THE RAW WINDOW DATASET IS GONE.** sigs_window.json, txs_window.jsonl (~300 MB), norm.jsonl,
   norm_slim.jsonl and positions.json lived in a session scratchpad that has been deleted, and no copy
   exists anywhere on disk. Re-running the settling test means re-fetching ~45,631 transactions, which
   is a deliberate credits decision, not a free same-session task. Recorded here per the keep-expensive-
   artifacts rule.
6. **Same-slot landing test** (~0.01 SOL at the cheap tip tier, 1,000 harmless transactions): the result
   is an integer slot delta, immune to clock error, and it gates the whole strategy. Run it BEFORE any
   feed race - if same-slot landing is already high a 5 ms feed edge changes nothing, and if it is very
   low no feed rescues it. Report stratified by time-into-slot and by leader, never pooled.

## BIGGEST IN-RUN DATA LOSS SINCE THE HIBERNATION - 2026-09-14 16:06-16:15 UTC
**Cost: 10,725 notifications dropped, 34 new gap events (gaps 132 -> 166), 113 more triggers voided
(660 -> 773).** Recovered on its own by 16:15:29; dropped froze at 10,725, backlog back to 1.

Sequence: 16:06:13 the watchdog forced a reconnect after a **65 s** silence (2nd forced reconnect of
the day; there were also two remote-side "connection reset" resets at 13:04 and 13:16). That produced
a 218-slot gap with 36 pending triggers. The checkpoint that completed at 16:12:02 then reported
**134,781 ms** against 3,123-33,449 ms for the eight before it.

**Diagnosis - three of my own theories were wrong, so hold this one loosely too.** NOT memory
pressure (vmstat si/so = 0, VmSwap 0 kB for the scorer, MemAvailable ~1.15 GB). NOT disk
(io-wait **0%**, writes 116-882 blocks/s, 914 GB free). NOT checkpoint file size (it grew 0.5%,
330.0 -> 331.7 MB, while the write time grew 43x). The process sat in **`futex_wait_queue` with every
tokio thread at 0.0% CPU** - that is lock contention, not I/O. Most likely the reconnect catch-up
burst held the engine lock and the checkpoint's reported duration includes waiting for it, so the slow
checkpoint is a SYMPTOM of the reconnect rather than the cause of the drops. Marked inferred, not
established; the alternative (serialisation genuinely slow under page-cache pressure) is not excluded.

**Watch, do not intervene mid-study.** A restart guarantees a gap, loses every pending tail and forces
a 331 MB reload. The checkpoint interval is the default 10 m (flag not set) and changing it needs a
restart. Day-5 options if this recurs: lengthen `--checkpoint-interval`, shrink what is checkpointed,
or take the write off the engine lock. Note `out/state.json*` holds ~2.3 GB of rollback backups
(pre-gates/pre-tails/pre-archive-cap/pre-cap-rejected-only) - **do not delete, they are the rollback
path**, and disk is not the constraint anyway.

**Monitoring gap that this exposed:** when the silence filter was retuned at 14:27 the
`checkpoint written.*ms` pattern was dropped from it, so slow checkpoints went unwatched for ~2 h.
Re-armed 16:18 as a separate watcher. Lesson: when narrowing a filter, re-check what the narrowing
silently removed.

## STREAM JITTER + A MONITORING BUG - 2026-09-14 ~13:25 UTC
**Stall rate tripled after the 02:56 reconnect, but it is costing almost nothing.** Status lines whose
slot age exceeded 5 s: 2026-09-13 **59/2,744 = 2.2%**; 2026-09-14 **91/1,337 = 6.8%**, zero in hour 00
and 5-13 every hour from 03 on, worst 20-48 s. These are catch-up stalls, not data loss: today has only
**3 gap events** (the 01:24-02:54 hibernation of 17,382 slots, plus 13:04 and 13:16 of **7 slots each**),
which voided 28 triggers out of 133,172 rows written = **0.02%**. For contrast 2026-09-13 logged **127**
gap lines, almost all from the two compile-induced stalls and three restarts that day.
**Decision: do not force a reconnect to chase the jitter.** A reconnect certainly costs a gap; the
jitter currently costs 0.02%. Watch it; act only if gap events start growing.

**MONITORING BUG - do not trust the silence of any monitor armed before 13:25 UTC today.** Several
stream watchers were armed as
`tail -F ... | grep --line-buffered -aE "..." | cut -c1-180`.
`grep --line-buffered` flushes per line, but **`cut` then block-buffers (~4 KB), so matches never
reached the harness** - the 13:04 and 13:16 gaps fell inside a watcher's window and were never
reported. The battery watcher used a bash `echo` loop with no `cut` and fired correctly, which
confirms the cause. **Rule: never put `cut`, `head` or an unflushed `awk` after the grep in a Monitor
pipeline.**

**CORRECTION (16:35 UTC): a `cut`-buffered watcher is NOT inert - it DELAYS.** I first judged the
broken watcher harmless and left it running. It then flushed its 4 KB buffer and delivered the 16:14
gap flood at 16:33 - **nineteen minutes stale** - which reads exactly like a live incident and was
briefly treated as one. A delayed alarm is more dangerous than a dead one. Both old watchers are now
stopped (`b3063q7px`, `b9jkwcb0h`); the live set is `b8edb65bv` (gaps, reconnects, channel-full,
silence >= 50 s), `bovvoj6ih` (slow checkpoints and drop onset), `bq5xhvpfa` (laptop power) and
`bgx48no27` (target-recorder liveness). **General lesson: remove a broken instrument, do not annotate
it** - reasoning about what a broken thing cannot do is how you get surprised by it.

## STUDY COVERAGE HOLES - keep for the data-quality section
Two events so far in the five-day run, both on the recording box, neither a scorer fault:
1. **2026-09-13 17:15-17:32 UTC, ~8 min of stream**, in two stalls: compiling on this 3.7 GB box while
   the live scorer ran starved it of memory; a 294 MB checkpoint write took 154 s instead of 2-50 s,
   the engine channel (4,096) filled and 22,991 notifications were dropped. 169 triggers voided.
   Rule since: no cargo compile while the scorer records (see the section below).
2. **2026-09-14 ~01:24-02:54 UTC, ~1 h 56 m of chain**: the WSL laptop SUSPENDED. Evidence: a 90-minute
   hole in the status lines, the scorer's uptime reading 6h02m when wall clock said 7h32m, `uptime -p`
   short of wall clock by ~1 h 45 m, and `ps lstart` shifted by the same amount. No crash and no
   restart (same pid 294959; run_forever logged nothing). One stream gap on BOTH feeds,
   **slots 446850342..446867724 (17,382 slots)**. `dropped` stayed 0 - the data was never received
   rather than discarded. The watchdog forced a reconnect after 60 s of silence and the stream was
   fully back by 02:56:32 (58.6 notif/s, backlog 1, slot age 0.0s). Voided so far +16 triggers and
   +84 tails, and still rising as pending windows come due.
   **Cause established from the Windows event log** (Kernel-Power): event 42 at 04:24:29 local
   "entering sleep. Sleep Reason: **Battery**", then event 507 at 05:54:43 local "exiting Modern
   Standby Reason: **Resume from Hibernate**", with event 105 "Power source change" at 05:55:06 -
   i.e. the laptop was on battery, ran down, and Windows applied its CRITICAL-BATTERY action
   (sleep then hibernate) until it was plugged back in. The power-plan timeouts are irrelevant to
   this: "Sleep after" and "Hibernate after" are already set to never on both AC and battery, and
   lid-close does nothing. **The fix is simply to keep the laptop on mains power for the rest of the
   run.** Secondary risk seen in the same log: the machine still enters Modern Standby on
   "Idle Timeout" even with sleep set to never, so a keep-awake tool is worth running too.
Rows are unaffected in quality: gapped slots are voided by design, never mis-scored. These are holes
in coverage, and both belong in the study's data-quality note. **Ask the user to stop the laptop
sleeping for the rest of the run** (about 63 h left at the time of writing); a repeat costs far more
than the build stalls did.

## FINAL LIVE SYSTEM FEASIBILITY - 2026-09-13 ~20:15 UTC
User asked whether Claude can build the final system (pinocchio router + off-chain bot fed by the
follow list), listening design, dynamic list, LOC, VPS, tip endpoints, fees vs the target, wallet
funding, confidence, starting capital. Workflow wf_db008cfb-a5b answered from the docs; outputs in
docs/final_system/ (README summarises; the red team's corrections override the draft). Answer given
in the terminal: build = high confidence, landing parity and profit = not established.

## REJECTED-ONLY CAP DEPLOYED - 2026-09-13 19:22:29 UTC (user chose a planned outage)
scratchpad/stop_build_swap.sh: SIGINT at 19:20:49, clean exit 0 at 19:21:07, release build with the
scorer stopped (69 s), new binary 87888c57 installed, restarted 19:22:29 (outage 1 min 43 s).
Backups *.pre-cap-rejected-only.bak (binary, state, registry, archive). Committed + pushed
(branch wallet-gates-and-tails, main ff). Next swap needs a new STAMP in both scripts.

## DO NOT COMPILE WHILE THE LIVE SCORER RECORDS - data-loss incidents 2026-09-13
Two engine stalls caused by compiling on this 3.7 GB box while the live scorer ran:
- 17:15-17:19:30 UTC: the fix agent's full test compile (6 min instead of ~1.5) overlapped the
  10-minute checkpoint write (294 MB); the write took 154 s instead of 2-50 s, the engine channel
  (4,096) filled, 6,173 notifications dropped, 16 gaps, 21 triggers voided.
- ~17:27-17:31 UTC: my release build overlapped the next checkpoint; dropped rose to 21,599 until I
  killed rustc at 17:31:04.
Cause: the checkpoint write blocks ingestion and slows drastically under memory pressure (swap full,
VSCode hosts ~670 MB + Claude Code ~340 MB + scorer ~700-800 MB). Gapped slots are voided by design,
so rows stay clean; this is a coverage hole to note in the study's data-quality section.
Rule until the study stops: no cargo compile on this box. The rejected-only cap is finished and
tested in ~/pump_scorer_crowd (clippy clean, 343 passed / 0 failed / 7 ignored, my own run); build and
swap it at the day-5 stop (2026-09-16 ~17:52 UTC) while the scorer is stopped. The live archive holds
only rejected records (2,074 lines), so the old rule drops nothing a dormant wallet needs before then.
After the study: make the checkpoint write stop blocking ingestion (snapshot off the engine lock) or
enlarge the engine channel, so a slow disk/memory moment cannot drop the stream.

## CAP ONLY REJECTED RECORDS - BUILT, DEPLOY DEFERRED (see above) 2026-09-13 ~16:40 UTC (user: "do it")
User asked: the archive cap must drop only gate-REJECTED records; archived records that are not
rejected (dormant creators, dormant listed wallets) are kept with no cap, so a stable wallet quiet >7 d
keeps its all-time record. Workflow archive-cap-rejected-only (build, 2 reviews, fix) in the sandbox.
Then: verify clippy/tests, release build, swap (STAMP already set to pre-cap-rejected-only), check the
startup log line, commit + push (branch then ff main, not book.json). Every live archive record is
rejected today, so the 17:23 round on the current build drops the same 1,118 records either way.

## ARCHIVE CAP SWAPPED IN - 2026-09-13 16:23:19 UTC
Live binary 01cfc329 (was df1c2919; backups *.pre-archive-cap.bak incl. registry_archive.jsonl, 14.4 MB,
3,179 lines). Clean stop (exit 0). run_forever 262599, scorer 262603. Startup log: archive 3,179 lines,
3,118 wallet keys indexed, 1,118 over the 2,000 cap -> dropped at the first registry write (~17:23 UTC,
--registry-interval 1h). Rows/tails flowing, dropped 0; "broken" on the status line is cumulative
(checkpointed EngineStats), 72 of ~12.9k tails = 0.6%. Verify after the first round: archive <= ~2,000
lines, registry.json entry count unchanged (973 at load: 689 wallets + 284 creators). README merged
(sandbox = live d2678e5 + cap hunks + a "What changed after v4" row); cap commit pushed on
wallet-gates-and-tails and main ff. Swap script STAMP is now pre-archive-cap: change it before any
further swap.

## REGISTRY ARCHIVE CAP - IN PROGRESS 2026-09-13 ~15:20 UTC (user asked: drop the oldest archived at a cap)
Archive today: 3,158 lines / 3,151 keys / 14 MB, all gate-rejected wallets (3,068 from the 10:14 gates
swap), append-only, never rewritten. Workflow wf_449ed605-dad (registry-archive-cap) builds in
~/pump_scorer_crowd: --registry-archive-cap N (default 2000, per role, 0 = old behaviour), oldest by
archived_slot then last_seen_slot dropped from index + file, crash-safe rewrite (tmp+fsync+rename),
applied at the first archive round after start; then 3 read-only reviews + fixer. After it: verify
clippy/tests myself, release build, swap with swap_gates.sh using a NEW STAMP (pre-archive-cap), check
the startup/round log shows the archive capped to 2000 wallets and registry.json/follow list unchanged,
then commit + push (branch then ff main, book.json excluded - the sidecar rewrites it at run time).
Commit of gates+backfill+exit engine+tails pushed 2026-09-13 ~15:22 UTC (branch wallet-gates-and-tails, main ff).
README UPDATE (user asked ~15:30): the LIVE repo README got a new intro, "What changed after v4" section,
study command + clean-stop note, record-keep-counts-files note, and an exit-engine section, committed on
top of 86919db. The sandbox README meanwhile gets the cap workflow's edits. BEFORE the cap swap (which
copies the sandbox README over live) do a 3-way merge:
  git -C ~/pump_scorer show 86919db:README.md > /tmp/.../scratchpad/README.base
  cp ~/pump_scorer/README.md scratchpad/README.ours; git merge-file -p scratchpad/README.ours scratchpad/README.base ~/pump_scorer_crowd/README.md > scratchpad/README.merged
  check no conflict markers, then cp README.merged to BOTH ~/pump_scorer_crowd/README.md and ~/pump_scorer/README.md.
Also add an "archive cap" row to the "What changed after v4" table.
Retention: rows and tails each keep 168 closed hourly files (a restart closes one early, so each
restart shortens the window by ~1 h). Rows: 77 closed at 15:10 -> first file (2026-09-10 01:32)
deleted after ~91 more rolls, about 2026-09-17 ~10:00 UTC. Tails started 14:59:44 -> oldest deleted
about 2026-09-20 15:00 UTC. Tails ~475 B/line gz, ~95 MB/day.

## TAIL SWAP DONE - 2026-09-13 14:58:40 UTC
Live binary now df1c2919 (was 405769fb; backups *.pre-tails.bak for binary, state, registry,
archive). Stop was clean (exit 0 at 14:57:53). New run_forever pid 237615, scorer 237619, same
flags + --backfill-rows out/rows. First check at 14:59:52: tails_20260913T145944Z.jsonl, 38 lines,
all 22 keys, tail_schema_version 1, every vector 70 long, no zero prices, k0/k1 = 21/90, 38/38 join
to a triggers_* row; rows unchanged in shape (W 96/105, C 95/104); rows dropped 0, tails dropped 0.
Remaining: offer the GitHub commit (existing private repo only); write the tails analysis plan
before anyone looks at tail data.

## TAIL SWAP STATUS - 2026-09-13 ~14:56 UTC
Steps 1-2 below are done: wf_0cabc3cf-d71 finished; the fixer fixed all 5 review findings (tails
roll swept triggers_* early; the 90-slot gap reach could change a late row's void -> separate
tail_gaps; zero-reserve trade in s+21..s+90 now voids the tail via new counter tail_broken; tails
sidecar/queue off when --horizon != 20). My own run: clippy -D warnings clean, cargo test 329
passed / 0 failed / 6 ignored. Release build was running (log: scratchpad/verify_tails.log; wait
for BUILD_RC=0 and a new target/release/pump-scorer mtime, the pre-build one is 13:04 local).
Row key-set baseline (pre-swap, correct figures): W 96 (pump_curve) / 105 (custom quote, LaunchLab:
+9 venue keys); C 95 / 104. No schema key on the row. Post-swap check script:
scratchpad/check_tails.py (processes, RSS, row shapes, tails lines/keys/70-long vectors/zero
prices/join to rows, status line).

## NEXT STEPS AFTER COMPACTION (tail swap) - written 2026-09-13 ~13:30 UTC

1. Wait for workflow wf_0cabc3cf-d71 (tail-records-90). Its per-agent results are in
   ~/.claude/projects/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/subagents/workflows/wf_0cabc3cf-d71/journal.jsonl
   (read the last "result" line = the fixer's report: findings fixed/rejected, test counts).
2. Verify yourself in ~/pump_scorer_crowd, one compile at a time:
   systemd-run --user --scope -q -p MemoryMax=1100M -p MemorySwapMax=0 cargo clippy --all-targets --jobs 1 -- -D warnings
   systemd-run ... cargo test --jobs 1   (debug; rerun if cut off)
   then systemd-run ... cargo build --release --jobs 1 (release build of the binary).
3. Swap: bash scratchpad/swap_gates.sh (STAMP=pre-tails; refuses to overwrite backups; one SIGINT to
   run_forever; restarts with the same flags + --backfill-rows out/rows).
4. After the swap check: out/rows/tails_*.jsonl appears ~90 slots after triggers; triggers_* key sets
   still 105 (W) / 104 (C) and schema_version 5; status line tail counters; dropped 0; scorer RSS.
5. Tell the user; offer the GitHub commit (existing repo mdghlas/pump_scorer only, private, no secrets).

## 90-SLOT TAIL RECORDS - DECIDED 2026-09-13 ~12:50 UTC (user: "Build now, swap in")

Why: the target's holds run p50 17 / p90 61 / p99 88 slots (winners p50 24.5), long ladders end at
39-80; the 20-slot rows test only the skip rule's first step. Design: leave every existing row,
field, evaluation time (s+20), book and prior fact unchanged; add a separate TAIL record per trigger
written at s+90 with per-slot vectors for k = 21..90 (price_end, reserves, all-wallet buys/sells,
non-affiliated net, lead sells, creator sells), joined to the row by (lane, mint, slot, lead).
Est. ~40 pending tails at a time, ~40-60 MB/day gz. Tails are EXPLORATORY (PRE_REGISTRATION §8.1);
their analysis plan is written before anyone looks at them. Survey done (rows are evaluated at
s+21 lane W / s+31 lane C; tails cover k = 21..90 in separate tails_*.jsonl files because
study_v3.py reads every triggers_* line; gap-prune reach must grow; pending tails die on restart).
Workflow wf_0cabc3cf-d71 building it in ~/pump_scorer_crowd (build, 3 reviews, fix). Then swap with
scratchpad/swap_gates.sh, now STAMP=pre-tails (pre-gates and pre-gates2 backups are kept).
After the swap: tails_* lines appear ~90 slots after the first triggers; triggers_* key sets 105/104
unchanged; tail counters on the status line; scorer RSS.

## EXIT ENGINE BUILT - 2026-09-13 ~12:40 UTC (sandbox only, not live)

wf_a06b415a-64e done: ~/pump_scorer_crowd/src/exit_engine.rs (1,881 lines), recorder.rs test helper
now fills the all-wallet vectors on a rebuilt row (row output unchanged). 308 tests pass, clippy -D
warnings clean (re-verified myself: 29 exit_engine tests pass). Parity with simulate_t1 / hold /
hold_lead / hold_stop exact to the bit; 18 review findings confirmed, 16 fixed + 2 documented;
18 mutants caught. PRE_REGISTRATION §8.1 logs the H2 definitions it fixed (cap-2 reference,
missing k-1, rounded flow). Live binary still 405769fb; live repo has no exit_engine.rs.

## EXIT ENGINE WITH THE TARGET'S SKIP OVERLAY - IN PROGRESS 2026-09-13 ~11:30 UTC

User wants each wallet's base exit (flip, hold k, ...) with the reversed target's skip rule on top:
skip a scheduled sale while price >= 1.10 x the last sale or net buy flow > 0, resume when it fades.
Design: hft_system_decoded/docs/EXIT_ENGINE_SKIP_OVERLAY.md (online rule; protective exits never
deferred; machine-readable ExitSpec per position; overlay OFF/shadow until H1/H2 pass at day 5).
Workflow wf_a06b415a-64e builds src/exit_engine.rs in ~/pump_scorer_crowd (spec, pure decision
function, replay with the scorer's sale arithmetic, parity tests vs simulate_t1/hold/hold_lead/
hold_stop), then 3 adversarial reviewers and a fixer. NOT swapped live; NOT run on the rows (interim
look). NOTE: the sandbox now differs from the live binary 405769fb, whose exact source is the copy
installed in ~/pump_scorer. Next: bot-facing exit spec in follow_list bot_hints at the day-5 build.

## DECISIONS AFTER THE USER'S FOLLOW-UP QUESTIONS - 2026-09-13 ~11:00 UTC

Workflow wf_d03dcf63-870 (4 read-only investigators + adversarial review; outputs in
scratchpad/wf/). The Ctrl-C at 09:26 was the USER (to free memory for the build).
- Rows: unchanged by the gates (keys and schema identical; rejected wallets still recorded). Use ALL
  rows since 2026-09-10 within the pre-registered windows. Eviction: 0 so far, caps not reached for
  ~19 days; check wallets_evicted == 0 at the end.
- buys_tops (own entry at s+20): keep the hard gate and the 20-slot mark; 60 s is not measurable
  (rows stop at s+20, MAX_HORIZON 38). W2 decides at the end of the run. A ranking-penalty variant
  goes into the NEXT pre-registration, not this run.
- Horizon: keep H=20 now; start the next recording at --horizon 38 if the long ladders matter.
- Co-buyer ("who buys behind me") map: build at the day-5 stop (design in the workflow report:
  top-32 co-buyers per registered wallet from the 42-slot trade log, out/cobuyers.json, no rows change).
- Run length: keep 5 days (primary-cell SE ~0.0064 at 2 days vs ~0.0047 at 5 days).
- PRE_REGISTRATION fixed: §1.2 all-wallet flow = buys_all_k - sells_all_k (SOL); §2.1 clarified;
  §8.1 logs two interim looks (W2 in effect; H1 point estimates printed once, unused).

## REFINED WALLET GATES LIVE - 2026-09-13 10:13:56 UTC (binary 405769fb) - CURRENT STATE

Second swap (same script, STAMP pre-gates2): same_entity now joins EVERY partner clearing >=5 and
>=50% (was: only the closest, which left twins in separate groups) and measures the share over the
slot span both rings cover. 279/279 tests, clippy -D warnings clean, dry run + audit on a live copy.
The clean shutdown's registry round archived the rejected wallets: "final registry written
entries=988 archived=3074". Restart: registry 710 wallets + 278 creators, archive 3,074 indexed.
First gated live report (62001cce) at 10:13:18: 969 pass, 3,074 excluded by gates, 313 wallets written.
Backups: *.pre-gates.bak = ORIGINAL binary b47bde19 + pre-gates checkpoint/registry (the true
rollback); *.pre-gates2.bak = the 62001cce build and its final checkpoint/registry/archive.
Sources installed into ~/pump_scorer (not committed). Auditor residual on the dry run: 19 of 313 listed
wallets look same_entity on their FULL row history but not within the scorer's 50-trade rings (a
memory limit, not a bug); 7 "thin" only because rows start 09-10; 2 at zero. Creation-slot and
dev_side verdicts agree 100%.

## WALLET GATES SWAPPED IN - 2026-09-13 09:58:06 UTC (binary 62001cce, from ~/pump_scorer_crowd)

scratchpad/swap_gates.sh: SIGINT to run_forever 09:57:50, scorer exit 0 by 09:58:02 (final checkpoint
09:57:55); backups target/release/pump-scorer.pre-gates.bak (b47bde19), out/state.json.pre-gates.bak,
out/registry.json.pre-gates.bak; 13 source files installed into ~/pump_scorer (cmp-verified, NOT
committed); out/follow_list_clean.* moved to the scratchpad. Restarted with the same flags PLUS
--backfill-rows out/rows (tmux session pump_scorer). Backfill 09:58:42: 71 files, 0 unparsed, own20
on 233,845 outcomes, creator on 232,122, creation counts on 7,428 wallets, 30 s.
ROLLBACK: kill -INT <run_forever pid>, wait, copy the three .pre-gates.bak files back, restart the old
flags WITHOUT --backfill-rows (an old binary cannot read the new 41-element checkpoint rows).
PENDING at 10:05: (a) audit of the live follow_list.json after the first gated report round (~10:13);
(b) refinement build in the pipeline: same_entity share measured over the slot span both rings cover
(the live 62001cce build uses the whole ring; 26 of 313 listed wallets were same_entity by the
auditor's full-record view). If its tests + dry run + audit pass: swap again with swap_gates.sh,
which now uses STAMP=pre-gates2 and refuses to overwrite an existing backup, so the .pre-gates.bak
files (original binary b47bde19) stay the true rollback point.

## LIVE SCORER STOPPED BY CTRL-C - 2026-09-13 09:26:43 UTC, RESTARTED 09:29:03 UTC (old binary b47bde19)

The scorer log: "termination signal received ... signal=Ctrl-C", a duplicate 30 ms later (run_forever
forwarding the same process-group SIGINT), then a later second signal -> exit 130 without the final
checkpoint (the final registry was written 09:26:46). That is Ctrl-C pressed twice in the attached
pump_scorer tmux window. None of the session's commands send keys to tmux. Restart: same flags, new
tmux session pump_scorer (pid run_forever 167057 / scorer 167061); registry saved 09:26:46, checkpoint
resumed from 09:22:23 (about 4 min of book outcomes lost; rows intact - triggers_20260913T085704Z
gzip -t OK). TELL THE USER: detach from tmux with Ctrl-b d, never Ctrl-C.
LESSON: a restart guard with `pgrep -f 'target/release/pump-scorer'` matches its OWN bash command
line; anchor it: pgrep -f '^target/release/pump-scorer', '^bash \./run_forever\.sh'.
BUILD LESSON: `cargo test --release` of this crate needs more than 850 MB for one rustc (cgroup OOM ->
systemd stops the scope -> exit 143); use --jobs 1 with MemoryMax=1100M.

## WALLET GATES IN THE SCORER - IN PROGRESS 2026-09-13 ~10:00 UTC (NOT YET SWAPPED)

User asked (after the crowd filter below): put the filters INTO pump_scorer, never rank the dev's side
wallets (fallback: skip non-dev creation-slot buyers), remove failing wallets from the tracked lists,
one clean list. Built in the sandbox ~/pump_scorer_crowd (clone of live main 642633e):
- score.rs: WalletOutcome gains own20 (own buy marked at s+20) and creator (hash64) as an optional
  41-element checkpoint row tail (39-element rows read back unmeasured; checkpoint stays v9, but an OLD
  binary cannot read a NEW checkpoint - rollback = restore the .bak files). History gains cb =
  creation_buys (lifetime, in registry + archive sums). WALLET_GATES_DEF + wallet_gate():
  creation_buyer > dev_side (>=3 coins and >=50% from one creator) > thin (<5 coins) > buys_tops
  (own20 <= 0 over >=3 coins) > crowd_rider (excess <= 0, baseline activity x size x age rebuilt each
  report round from all rings, leave-own-out, per-coin clustering) > leader (lb > 0) / unseparated;
  same_entity (>=5 and >=50% of (coin,slot) shared with one wallet; the earliest-in-slot represents).
  With gates on, age-0 triggers leave every figure but stay in the ring (rows' prior facts unchanged).
- registry.rs: Status::Rejected (not protected, archived by the archive round); follow list tiers
  (creator stable + wallet leader>=30 coins; creator confirmed; wallet leader_provisional; creator
  provisional; wallet unseparated), wallets ranked by excess_lb; CSV gains 11 gate columns.
- backfill.rs + --backfill-rows DIR: background thread fills own20/creator/creation_buys from rows;
  reporter waits (metrics.backfill_pending). --no-wallet-gates turns everything off.
- clippy clean. Build note: NEVER copy a target/ dir between checkouts (build-script outputs keep
  absolute paths; the holderfix target even points into the LIVE repo's target). Build fresh.
NEXT: cargo test --release, dry-run test on a checkpoint COPY (scratchpad/probe), audit with
crowd_filter.py, then swap with kill -INT to run_forever and restart with +--backfill-rows out/rows.
PROGRESS 09:45 UTC: first test run 270 pass / 7 fail - all expected-value updates for the new fields
(row length 39 -> 41, History 120 -> 128 B, HistorySums 96 -> 104 B, WalletOutcome 192 -> 208 B,
wallet cap 1,916,666 -> 1,769,230; live book ~450k wallet outcomes, 0 evicted, so no eviction) plus
one test that pushed outcomes without record(). Fixed; re-run pending. README documents the gates.
sidecar/crowd_filter.py is now an INDEPENDENT AUDITOR (re-derives every gate from rows, prints; no
list). On the live list before the swap: only 146 of 471 wallets pass (100 creation_buyer, 142
same_entity, 35 dev_side, 40 thin, 8 buys_tops). Swap script ready: scratchpad/swap_gates.sh.
PROGRESS 09:55 UTC: 277/277 tests passed; DRY RUN on a live checkpoint copy (test
a_real_checkpoint_dry_runs_the_wallet_gates, PUMP_STATE_PROBE / PUMP_ROWS_PROBE): backfill 70 files,
0 unparsed, own20 filled on 233,241 outcomes, creator on 231,544, creation counts on 7,422 wallets;
list 988 pass (274 creators, 714 wallets), 3,045 registry wallets rejected; none of the old flagged
wallets listed. Audit agreed on 293/314 and on every creation/dev verdict, but exposed a same_entity
BUG: pairing linked each wallet only to its single closest partner, so twins that each had a closer
third twin stayed in two groups (BJdR29Wy/FEU5fXMF share 49 of 50 ring triggers, both listed).
FIXED in scorer and auditor: every partner clearing >=5 and >=50% joins (union-find); auditor now
judges ALL wallets in the rows, not only listed ones. Test every_qualifying_twin_joins_not_only_the_closest.
RUNNING: scratchpad/pipeline.sh (clippy -D warnings -> tests -> release build -> fresh copy -> dry run),
exit in scratchpad/pipeline.exit. THEN: audit the new dry-run list, then run swap_gates.sh, then audit
the live list after the first report round.

## WALLET LIST: CROWD FILTER - 2026-09-13 ~09:00 UTC

User: the follow list's #1 wallet (4ctgBo...) is down on Axiom (small all-time PnL, last 3 days net
negative). Asked to filter out FOMO / crowd-riding wallets and keep wallets that are profitable and
bring inflow a quiet chart did not already have.
FOUND:
- #1-#3 (4ctgBo, 4jXB4x, 81CYKB) are ONE creation-slot bundle: they buy in the coin's own create slot,
  in a fixed order with fixed sizes (0.9877 / 0.9383 / 0.8547 SOL). The scorer lists any wallet with
  one "age unknown" trigger (u16::MAX = eligible); their 2 unknown-age triggers (09-09, before the age
  column) let them in, and those 2 rows are the only rows in their all-time reach sums
  (n_reach_total = 2 -> sharpe_all 24.08, t_all 34.05). 26 of the top 50 / 62 of the list are such
  wallets; 12 of the top 50 rank on fewer than 5 reach rows.
- Scorer bugs, NOT fixed in the live binary (rows are unaffected, only the list is): score.rs
  score_wallet: `old_enough` / `listable` let "age unknown" through even when every known-age trigger
  is age 0; confidence() gets os.len() (whole ring) while its t comes from the age >= 1 subset;
  stable() and follow_score() read sharpe_all / t_all with no minimum n_reach_total. Plan: fix in the
  next build at the day-5 stop; no mid-run restart is needed because the bot can read the clean list.
- Built pump_scorer/sidecar/crowd_filter.py -> out/follow_list_clean.{json,csv}. Verdicts: bundle /
  thin (< 5 mints) / buys_tops (own buy under water at s+20) / crowd_rider (crowd-adjusted edge <= 0;
  baseline = other wallets' triggers in the same activity x size x age cell, clustered by mint) /
  duplicate (same mint set) / leader / unseparated. Run: cd ~/pump_scorer && python3
  sidecar/crowd_filter.py (~1 min, 24 MB RSS, safe beside the live scorer). Not committed yet.
  Result at 11:27 local: of 472 listed wallets 58 bundle, 62 thin, 74 duplicate, 8 buys_tops; kept 270
  (259 leader + 11 unseparated), of which only 69 are on >= 30 mints (ranked first); 201 provisional.
  Original top 50: 26 bundle, 11 thin, 2 duplicate, 8 kept. New #1 is 4vw54BmA... (orig #29, 111 mints).
  The measured leaders mostly DO enter busy coins (busy share 0.65-0.92) but beat other buyers of
  equally busy coins - consistent with W1. Expect forward excess ~1/3 of the in-sample figure.
- Forward check (docs/study_final/crowd_forward_check.py; all 1,744 ever-registered wallets with >= 5
  mints after first registration, only those later trades): excess +0.065 +/- 0.002 per SOL (today's
  list shows +0.173 in-sample: survivorship); own entries under water before listing +0.019 vs
  +0.038 (~3 SE); any age-0 history +0.036 vs +0.069 (~7 SE); busy-share (the FOMO context itself)
  NOT separated (+0.063 vs +0.060). Pre-registered for the final study in PRE_REGISTRATION.md §3.1.

## SLEEP EPISODE - 2026-09-13 07:34:53 -> 07:50:31 UTC (the laptop SLEPT; it did not power off)

The user reported "my laptop shut off and all the streams went down". They had NOT gone down: WSL
was paused with the host and resumed (continuous uptime since 2026-09-12 16:51 UTC; Windows last
booted 2026-09-11). All three tmux sessions and the same processes kept running. Self-recovery, from
the scorer log: price snapshot stale 925 s -> stream silent 60 s -> the watchdog forced a reconnect
at 07:51:25 -> both subscriptions re-acknowledged at 07:51:28 -> gap slots 446647151..446650280
(3,129 slots) recorded on both feeds and the overlapping trigger windows voided (gaps 25 -> 26,
voided 376 -> 382; LaunchLab gaps 5 -> 6). Rows from all three venues resumed at once, dropped 0.
The sidecar's longest tick gap was 960 s, then back to ~2 s. Loss: about 15.5 minutes, correctly
voided.
LESSON: after any "it went down", CHECK the processes before relaunching. A sleep pauses and resumes
everything, and a second scorer would fight the first over out/state.json, the row files and the
Helius credits. Relaunch only what is actually gone.
TO AVOID MORE HOLES until the run ends (~2026-09-16 17:52 UTC): keep the laptop plugged in and awake
- Windows "put my device to sleep when plugged in: Never" and lid-close action "Do nothing".

## GITHUB - 2026-09-12, after the swap

pump_scorer (git@github.com:mdghlas/pump_scorer, PRIVATE): GitHub main was fast-forwarded from
c72c5d9 (engine v3 - all that GitHub had) to 642633e, four commits:
  689911a engine v4 (LaunchLab/StonkFun + custom-quote venues, rows v4, checkpoint v9)
  48ffd28 sidecar (quote-price feed + resolver)   e3ec7ed watchdog.sh   642633e holder rewards (v5)
Pre-push checks: no API key anywhere, no .env / cache / backup / data files, and the final commit
equals the live working tree. The live repo is on main at 642633e. Its only local change is
sidecar/book.json, which the running resolver keeps extending (committed as a snapshot) - expected.
.gitignore now also ignores __pycache__/ and *.bak. The branch v4-venues-and-holder-rewards stays on
GitHub (already merged; harmless).
hft_system_decoded is NOT on GitHub, by the user's decision: they want only the code pushed, to the
existing pump_scorer repo (done above), and no repo for this directory. A local-only commit made here
while preparing that unwanted publish was REMOVED at the user's request: the repo is back as it was
(branch master, no commits, every file untracked, the original five-line .gitignore, no repo-local
identity, git objects pruned). No working file was changed, and nothing was ever pushed.

SHELL TRAP (a fact about this assistant's Bash tool, found 2026-09-12): `set -e` does NOT stop a
script - neither at the top level nor in a ( subshell ); it only works inside a fresh
`bash -c '...'`. Never use it as a gate. Write explicit `|| { echo ABORT; exit 1; }` checks, or
Python asserts. Everything today that had leaned on it was re-verified afterwards: the running
binary is b47bde19.. (read from /proc/<pid>/exe), the old-binary backup is eac1a26f.., the
checkpoint backup is complete (253,625,918 bytes, ends in '}'), and both orphan-file repairs are
byte-identical to the original rows (09-11: 3,264 lines; 14:56: 9,250 lines).

## HOLDER-REWARD FIX SWAPPED IN - 2026-09-12 18:39:47 UTC. THE LIVE BINARY IS NOW ROWS SCHEMA v5.

The user approved "swap now + move old rows". Done in this order, every step gated:
  18:38:08  SIGINT to run_forever's pid (`kill -INT`, NOT tmux C-c, which signals the whole process
            group including the gzip child). The scorer wrote its final reports and a FRESH checkpoint
            at 18:38:27 and exited 0 at 18:38:28. The hour file triggers_20260912T175005Z.jsonl.gz was
            compressed properly (gzip -t OK, 12,421 rows): the orphaned-hour bug comes from
            process-group signals, and a single SIGINT to run_forever avoids it. USE THIS AT DAY 5.
  backups   target/release/pump-scorer.v4-pre-holderfix.bak   (sha eac1a26f.., the old v4 binary)
            out/state.json.pre-v5.bak   (the 18:38:27 final checkpoint, 253,625,918 bytes)
  install   ~/pump_scorer_holderfix commit cf35dd8's release binary (sha b47bde19..) into
            target/release/pump-scorer, and its 16 changed source files into ~/pump_scorer (each
            verified identical), so the live source matches the live binary.
  18:39:47  restarted with the identical flags. Downtime about 80 s.
ROLLBACK, if ever needed: `kill -INT <run_forever pid>`, wait for it to exit, copy the two .bak files
back over target/release/pump-scorer and out/state.json, restart with the same command.
Proof behind the build (workflow wf_e7776d06-2a3): 267 tests pass, clippy clean; three adversarial
review rounds - "normal coins behave exactly as before" and "decoder safety" found nothing in any
round, two serious findings were fixed and re-reviewed; a copy of the live checkpoint loaded through
the binary's own resume path (v9, no migration, 74,402 wallets).
POST-SWAP ROW RULE: a v5 row on a holder coin is clean only if is_holder_reward is true AND creator
is a real wallet. A holder coin first seen through a trade (launched before the swap, or dropped
from memory after 300 quiet slots) is written with creator = 11111111111111111111111111111111 (the
zero key): its launcher is unknown and its dev's trades count as outside flow - move those out too.
ROW CLEANUP DONE (2026-09-12, right after the swap): every pump.fun row written 15:24:05 -> 18:38 UTC
on a holder-reward coin was moved out of the three closed pre-swap files. 2,770 coins labelled by
byte 124 (190 via the derived curve PDA, derivation checked 200/200): 1,568 holder, 1,202 normal,
0 unlabelled.
    triggers_20260912T145631Z   9,250 rows -> kept  7,403, moved  1,847
    triggers_20260912T164951Z  17,532 rows -> kept  6,321, moved 11,211
    triggers_20260912T175005Z  12,421 rows -> kept  6,264, moved  6,157
19,215 rows moved (lane C: 274 SOL-curve + 1,270 custom-quote; lane W: 2,750 + 14,921). Every source
line was verified to sit in exactly one output, byte-identical, in order; gzip -t OK on all.
Moved rows: out/rows_quarantine/holder_rewards/<file>.holder_rows.jsonl.gz. Untouched originals,
hash-verified: out/rows_quarantine/holder_rewards/originals/. NOTHING WAS DELETED.
Rows written AFTER the swap were not rewritten: an old holder coin's v5 row identifies itself
(is_holder_reward true AND creator = the zero key) and is dropped at study time, no RPC needed.
Verified live right after the swap: 45 of 45 holder launches carry the real launcher and a real dev
buy (no-dev-buy 4.4%, against 100% under the bug); 70 wallet-trigger rows on pre-swap holder coins
carry the zero key as designed; 0 WARN/ERROR, unread tail 0 / create 0.
CUSTOM-QUOTE UNIT CAVEAT (pre-existing since v4, NOT from this fix): on pump_curve_custom_quote rows
dev_buy_sol - and so dev_bucket - is in the quote asset's units, not SOL (a PUMP-quoted launch shows
dev_buy_sol 126.04), so dev_bucket's SOL thresholds are meaningless there. Recompute from the row's
price block before any custom-quote analysis. pump_curve (SOL) rows are unaffected.
KNOWN, NOT YET DONE: CLAUDE.md, the README feature table, SPEC section 4.2 and the deploy runbook's
grep still say schema v4 / 93-94 keys; SPEC 4.1 does not yet describe the zero-key creator; the
recorder's startup log line still says "schema-version-4 keys" (a code string - fix at the next
rebuild, not worth re-proving the build for). Stand-in creator entries and rings recorded 15:24 ->
18:38 stay in the checkpoint (harmless: one coin each).

### [HISTORY] how the fix was built (started after 17:00 UTC)

Being built and proven in an ISOLATED COPY: ~/pump_scorer_holderfix (its own local git repo; commit
9754626 = the live v4 tree exactly as running; the fix is the diff 9754626..HEAD there). Workflow
run wf_e7776d06-2a3 ("holder-reward-fix"): baseline tests -> implement -> up to three rounds of
adversarial review with per-finding verification -> final release build + a checkpoint-load proof on
a COPY of out/state.json. Every compile runs under
    systemd-run --user --scope -p MemoryMax=850M -p MemorySwapMax=0 cargo ... --jobs 2
so a build that grows too large is killed by the kernel instead of taking the machine (and the run)
down. Real-transaction fixtures end up in ~/pump_scorer_holderfix/tests/fixtures/holder_rewards/
(two holder-reward launches with 4.5 / 3.0 SOL dev buys, one normal control).
(At the time this was written the swap had not happened; it has since - see the block above.
~/pump_scorer_holderfix is now only the build sandbox.) What is being fixed: "A REAL SCORER BUG" below.

## RELAUNCHED 2026-09-12 16:49:39 UTC after a 56-minute outage (15:53:24 -> 16:49:39 UTC)

All three sessions are back with the ORIGINAL commands: pump_scorer (via run_forever.sh),
quote_prices, watchdog. Verified: resumed the 15:47:42 checkpoint (credits 2,607,554), both
subscriptions acked (pump 9242833, LaunchLab 9242835), gaps 24 -> 25 / voided 369 -> 376 and the gap
closed, dropped 0, decode fail 0, new row file triggers_20260912T164951Z.jsonl writing, prices ~1 s
old, scorer RSS ~240 MB with ~1.5 GB free. hot/good read 0 for the first ~5 minutes after ANY start:
that is the first scoring pass (yesterday's launch did the same), not lost state.

PUMP.FUN CHANGED ITS EVENT LAYOUT at ~2026-09-12 15:24:05 UTC - before the outage and unrelated to
it. TradeEvent gained 16 trailing bytes (body_len 367, bytes_unread 16, stopped_at=Complete) and
CreateEvent 1 trailing byte (body_len 349). Both are APPENDS: the decoder reads every known field and
only counts the extra tail (tail_bytes_unread_events / create_bytes_unread_events). Verified on the
rows: pump_curve reserves before (n = 2,608) and after (n = 2,102) the change have near-identical
medians, 0 bad values, and the same physical bounds (min vs exactly 30,000,000,000 lamports =
genesis, max ~115.005 SOL = graduation). DECODING is intact - but read the next paragraphs.

WHAT THE NEW BYTES ARE (pump-public-docs HOLDER_REWARDS_README.md, verified on-chain): the "holder
rewards coin". create_v2 takes is_holder_reward; when set, the creator fee goes to holders instead of
the creator. CreateEvent gained `is_holder_reward: bool`; TradeEvent gained `holder_rewards_bps: u64,
holder_rewards: u64` (on opted-in trades they equal the creator fee rate and amount; 0 otherwise).
Cashback mode is deprecated for new coins. FEES ARE UNCHANGED ("computed exactly as before; the only
difference is who ends up receiving the creator fee"), so fee_rate_ppm 12500 is right. Holders are
paid automatically (no claim instruction); the split rule is not documented.

A REAL SCORER BUG THIS EXPOSED (not fixed; needs a code change): on a holder-reward coin the
CreateEvent's `creator` is a per-coin stand-in, NOT the launcher. The launcher is the event's `user`
(= the tx signer). The scorer uses `creator` for the lead, the dev buy, the creator history and the
exclusion set, so on EVERY holder-reward coin it (a) records dev_bucket '0' "no dev buy" although the
dev bought (6 of 6 checked on-chain: 3.0 / 4.5 / 4.5 / 2.0 / 0.088 / 0.0001 SOL by `user`, 0 by
`creator`), (b) scores a fresh unknown creator each time and loses the dev's real history (two
launches by the same signer 9KGv1vhe.. looked like two strangers), (c) counts the dev's own buys and
sells as non-affiliated outside flow (net_lam_k, G, F5) and watches the wrong wallet for the
rug / lead-sell exit. An earlier note in this session said the dev-buy jump was "real, not a bug":
THAT WAS WRONG - it rested on the same `creator` field the scorer uses, so it was not independent.
SIZE - CORRECTED 2026-09-12 ~18:15 UTC: holder-reward coins are the MAJORITY, not a slice. Dry-run over
every pump row written 15:24:05 -> 18:05 UTC: 15,746 of 22,684 rows (69.4%), 1,246 of 2,087 coins.
By venue and lane: pump_curve launch rows 28.5%, pump_curve wallet-trigger rows 39.6%,
custom-quote launch rows 77.3%, custom-quote wallet-trigger rows 84.2%. The "20%" first written here
was lane C SOL-only in the first hour. First-hour detail, still true: lane C SOL rows 385, holder 77,
and ALL 77 recorded "no dev buy".
They explain the whole jump: of the 89 no-dev-buy rows, 77 are holder coins; the other 12 are 3.9% of
non-holder rows, the normal rate. (The 09:00-11:00 UTC spike of 15-19% PREDATES the feature and is
not explained by it. One pre-change coin also had creator != user, so the mismatch existed before as
a rare case.)
REPAIR FOR THE STUDY - cheap, offline, no rebuild: is_holder_reward is byte 124 of the BondingCurve
account in BOTH layouts (125-byte: the last byte; 151-byte: byte 124 with 26 more bytes after it;
124-byte = written before the field existed = 0). VALIDATED on both venues and both layouts against
two independent signals: the create event's own flag (read positionally, the byte right after
extra_u64 - 37 of 37 creates carry exactly one byte there) and the coin's trades (holder_rewards_bps
== creator fee bps > 0 on a holder coin, 0 otherwise). create-vs-trades 36/36; byte 124 vs trades
22/22 on fresh custom-quote coins (125- and 151-byte curves) and all SOL coins checked.
MEASUREMENT TRAP (it fooled me once): coins keep launching, so a label list goes stale within
minutes - label EVERY coin directly and never treat "not on my list" as "normal". An apparent
"byte 124 is wrong on custom-quote" finding was exactly that artifact (3 coins launched after the list
was written) and was withdrawn.
Rows with a null `pool` (the scorer did not see that coin's create, e.g. before a restart) are
labelled from the derived curve PDA: seeds ["bonding-curve", mint] under the pump program,
validated 40/40 per venue against recorded pools. getMultipleAccounts at 100 curves per call then
labels the whole corpus for ~1 credit per 100 coins. Flows cannot be repaired from rows (they hold per-slot
totals, not per-wallet trades), so holder-reward rows are EXCLUDED from the confirmatory analysis -
see docs/study_final/PRE_REGISTRATION.md section 4.2.
FIX FOR THE SCORER / LIVE SYSTEM: the decoder already reads CreateEvent.user. Read is_holder_reward
(create, after extra_u64) and holder_rewards_bps / holder_rewards (trade, after the quote block);
on a holder-reward coin (arguably whenever creator != user) use `user` as the creator/lead for the
dev buy, history, rug watch and exclusion set; add is_holder_reward and the raw creator to the rows
(schema v5). Needs a rebuild + restart. Because holder coins are ~69% of pump rows (not 20%), the
recommendation changed from "after day 5" to SWAP AS SOON AS THE BUILD IS PROVEN - the swap itself
is still the user's decision. Rows on holder coins LAUNCHED BEFORE the swap stay mis-attributed even
when written after it (the scorer does not checkpoint coins, so the new build never sees their
create); only holder coins launched after the swap are clean, and the rest are labelled and excluded.

The block below is the outage record.

WHAT HAPPENED: WSL itself was shut down (Windows did NOT reboot - its last boot is 2026-09-11 08:09
UTC). Almost certainly VS Code closing: the Claude session restarted at the same moment. With no
client attached, WSL stopped the distro and the tmux server died, taking all three sessions. The
scorer logged `shutting down reason=Ctrl-C fatal=false` and was killed mid-"final reports", so the
final checkpoint was NOT written: out/state.json is the 15:47:56 UTC periodic one. It is intact
(ends in `}`, no .tmp). Resuming rewinds to it; the gap handling voids the hole, as it did at launch.
The watchdog could not report the outage: it lives in the same tmux server, same failure domain.

REPAIRED (nothing deleted): the hour in progress, triggers_20260912T145631Z, was left as an intact
112 MB .jsonl (9,250 rows) beside a TRUNCATED 1.5 MB .gz (`gzip -t`: unexpected end of file).
Recompressed, verified byte-identical, renamed; both originals are in out/rows_quarantine/.

ALSO REPAIRED 16:49 UTC: triggers_20260911T103431Z.jsonl (3,264 v3 rows, no .gz twin), left by the
CLEAN stop of 2026-09-11 11:11 UTC - recompressed, verified byte-identical, original in
out/rows_quarantine/. out/rows now holds no stray .jsonl or .tmp. The procedure used (run it BEFORE
the sidecar starts, because the resolver tails out/rows/*.jsonl):
    cd ~/pump_scorer/out/rows && F=triggers_20260911T103431Z
    gzip -c $F.jsonl > $F.jsonl.gz.tmp && gzip -t $F.jsonl.gz.tmp && cmp <(zcat $F.jsonl.gz.tmp) $F.jsonl \
      && mv $F.jsonl.gz.tmp $F.jsonl.gz && mv $F.jsonl ../rows_quarantine/$F.jsonl.original_uncompressed

RELAUNCH (identical to the original run; sidecar first so prices are fresh when the scorer resumes).
The first attempt was blocked by the permission layer; the user approved and it ran at 16:49:39 UTC:
    cd ~/pump_scorer
    tmux new -d -s quote_prices -c ~/pump_scorer 'python3 sidecar/quote_prices.py --out-dir /home/mdghlas/pump_scorer/prices --interval 2'
    tmux new -d -s pump_scorer  -c ~/pump_scorer './run_forever.sh --venue pump,launchlab --quote-prices prices/latest.json --credit-budget 9000000 --dev-trigger-no-buy --record-custom-quote --record-triggers out/rows --record-keep 168'
    tmux new -d -s watchdog     -c ~/pump_scorer './watchdog.sh'

RECORDER DEFECT FOUND BY THIS OUTAGE - UPDATE 2026-09-12 18:38: a single `kill -INT` to run_forever's
pid let the compression finish cleanly; the orphans came from process-group signals (tmux C-c, the
WSL shutdown). Stop that way at day 5 - and still check out/rows afterwards. Original note (the code
is unchanged): the recorder
compresses with an external `gzip -f` child (recorder.rs:733) which receives the same signal as the
scorer, so EVERY stop - clean or not - can leave the current hour uncompressed (09-11) or
half-compressed (09-12). After the deliberate stop at the end of day 5, check out/rows for any
*.jsonl or truncated *.gz and repair as above BEFORE concatenating, or a *.jsonl.gz glob silently
drops that hour.

RECURRENCE RISK: closing VS Code will kill the run again. Options are the user's call - keep a WSL
client open, or install the three processes as systemd units (/etc/wsl.conf has systemd=true) so the
run restarts itself whenever WSL comes back.

## [SUPERSEDED BY THE OUTAGE BLOCK ABOVE] READ THIS FIRST — THE RUN IS LIVE (state as of 2026-09-12 11:20 UTC)

BOTH STREAMS ARE RUNNING. The "STOPPED ON PURPOSE" section below is HISTORY from 2026-09-11 11:11
UTC and is no longer true. Do not act on it.

    tmux pump_scorer   started 2026-09-11 17:52:09 UTC   the 5-day study run
    tmux quote_prices  the price feed (restarted 2026-09-12 04:48 UTC with dedup + gzip)
    tmux watchdog      ./watchdog.sh -> logs/watchdog.log, 30-min heartbeat, problems immediately

Scorer command (run_forever.sh passes these through on every restart):
  --venue pump,launchlab --quote-prices prices/latest.json --credit-budget 9000000
  --dev-trigger-no-buy --record-custom-quote --record-triggers out/rows --record-keep 168

THE RUN ENDS ~2026-09-16 17:52 UTC (5 days). At 11:20 on day 1: 17h up, 370k rows total /168k this
run / 0 dropped, credits 2,438,507 at ~34,000/h with 192 h of headroom, book 110 assets, gaps 24 /
voided 369 (the start-up hole, FLAT for hours), decode failures 0, LaunchLab 444,667 trades with
0 refused and 0 arithmetic mismatches. Everything healthy.

TRAFFIC FALLS AND RISES — that is the chain, not a fault. notif/s went 29 -> 19 and credits/h
47.8k -> 34.2k over Saturday morning. A DEGRADING stream shows gaps climbing, drops, backlog growth
or decode failures; all four are flat at zero. Check those four before worrying about a rate.

## Live scorer: STOPPED ON PURPOSE  [HISTORICAL - 2026-09-11 morning, superseded above]
- The user stopped it at 2026-09-11 11:11 UTC to install the v4 update. Do NOT expect it running.
- Checkpoint: ~/pump_scorer/out/state.json, VERSION 8, ~61,600 wallets / 12,200 creators / ~1.81M credits, last_slot 446105463.
- Backups exist: state.json.v1.bak / v3 / v4 / v7. Take a v8 backup before the v4 binary first runs.
- run_forever last cmd: ./run_forever.sh --record-triggers out/rows --dev-trigger-no-buy --record-keep 168
- Crate HEAD = c72c5d9 (v3). All v4 work is UNCOMMITTED in the working tree (git status shows M on src/*, ?? sidecar/ tests/fixtures/{launchlab,custom_pairs}/).

## Two background workflows running  [HISTORICAL - 2026-09-11 midday, both finished long ago; superseded by the top]
1. BUILD  run wf_f1f98fa1-15c  script /tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/wf/scorer-v4-p0-p4.js
   Implements SCORER_V4_PLAN P0..P4 then Review(4 lenses)/Harden(full gate)/Rehearse(release build + v8->v9 migration on a COPY + replay + DEPLOY_V4.md).
   As of 6/13 agents: P0,P2,P4,sidecar,P3a done; P3a left the tree RED — 2 failing tests to be fixed by Harden:
     - decode::tests::notifications_carry_their_subscription (unwrap on None at decode.rs ~2090)
     - ws::tests::drops_mark_only_their_venue (per-feed drop marking, ws.rs ~937)
   P3a fixed OPT4a to include BOTH StonkFun configs and made --credit-budget venue-aware. Good.
2. PRICES run wf_2bf4bb62-dc6  script .../scratchpad/wf/price-coverage.js
   Finds deepest on-chain pool per quote asset to lift sidecar coverage to ~98% before the run. 1/3 agents done (ranking). Then discover pools, then verify.

Monitor watchdog: task b7lamx9c7 (persistent) reports agent completions/stalls/interrupts for both; prints "BOTH JOBS DONE".

INTERRUPT WARNING: interrupting my reply while these run KILLS them (that is what happened at 11:39). Let replies finish.

## PRICES VERDICT 2026-09-11 14:40 UTC: CHANGES REQUIRED — do NOT merge pools.json as-is
The verify agent adversarially re-derived everything. Byte work is sound (191 pools re-read from raw
bytes, 0 mismatches, all 7 layouts reproduce to the digit). But 3 blockers:
- B1 no depth floor + no cross-source gate. CASHAPP chosen pool holds 15.5 SOL and is 5,280 bp from
  every other source, stable across 3 captures, `second: null` so conf_bp cannot flag it. My recount:
  34 of 97 assets have 1% depth < 25 SOL (12.8% of book legs); 3 assets have NO second route
  (CASHAPP 0.077 SOL, OFFICIAL 0.432, UNI 7.41).
- B2 the 98.3% claim fails out of sample: 85.9% on a fresh disjoint window (1,600 legs). Misses are
  NOT random — 2 unseen assets carried 11.4% of that window, per-burst coverage fell to 5%.
- B3 PRICE_COVERAGE.md section 6 says the discovery rule "was implemented and measured". IT IS NOT.
  No wanted.jsonl / discovered.jsonl / unknown_quote anywhere in src/ or sidecar/. Sidecar ASSETS is
  frozen at import (16 entries). Resolver takes 5-8 s on a synchronous 1 Hz loop = 13-20 slot blackout
  of EVERY price vs a 25-slot staleness limit. Must run on its own thread.
Majors: no `source` field so a Jupiter price would be recorded as a pool price; 18 of 97 chosen pools
>50 bp from Jupiter every round (OPENAI +5003 bp with a healthy-looking 20 bp conf_bp because BOTH its
routes are Meteora DLMM and move together); "98 rejected pools are almost all near-empty shells" is
false — 15 hold >25 SOL, up to 513 SOL, and the depth-weighted-median rule is circular.
Sections 3, 4, 6, 9 of PRICE_COVERAGE.md must be corrected before the run.

## USER DECISIONS 2026-09-11 (asked and answered)
1. Coverage: BUILD THE LIVE RESOLVER FIRST (not start at 86%, not a wider static book). Needs:
   recorder writer for prices/wanted.jsonl on a Missing lookup + a reason field; sidecar asset list
   made mutable under a lock; resolver on a SEPARATE thread handing routes back to the tick loop.
   Target ~98%. Roughly half a day before the run starts.
2. Price feed cost: FULL BOOK AT 2-SECOND TICKS (both routes kept, so conf_bp stays a real
   cross-check). ~0.45-0.65M credits over 5 days vs 0.9-1.3M at 1 Hz. 2 s is ~5 slots, well inside
   the 25-slot staleness limit; assets move ~35 bp/hour.
   NOTE: the merged book is 191 pool accounts, so a tick needs 2-3 getMultipleAccounts calls, not 1.

## What I (the assistant) must do MYSELF after both finish — do not skip
1. Apply the depth floor + different-venue second route + build-time Jupiter gate, correct
   PRICE_COVERAGE.md sections 3/4/6/9, THEN merge into sidecar/quote_prices.py at a 2 s tick.
2. Verify the BUILD rehearsal myself (do NOT trust the report): full `cargo test --jobs 2` GREEN (the 2 P3a failures gone), v8->v9 migration on a copy preserves wallet/creator/ring/credit counts, replay shows rows with venue=launchlab and venue=pump_curve_custom_quote carrying a price block (or null+slot), reference LaunchLab trade reproduced to the unit, ZERO new book entries (valve shut).
3. Confirm the StonkFun-only flag mode: --launchlab-platform-only must include BOTH configs 6BwHHDg3u1854jC8PDLXvR4spTcLNaoBxLJNGC4nTESt (large, ~92% legs) and 4E876qZTE9FJMrBzgVtBrSrzz2TLivB5Y5QXPjB4gZL7. Full LaunchLab mode is the one for the run.
4. Run the deploy myself (user said "I can run those steps myself, i'm down" — but I offered to run it and user agreed to let me; still tell user before/after). Steps: start price sidecar in tmux `quote_prices`; wait for fresh prices/latest.json; back up state.json -> state.json.v8.bak; install ~/pump_scorer from the scratch release build (CARGO_TARGET_DIR=.../scratchpad/v4build); restart scorer in tmux `pump_scorer` with pump+launchlab venues, --quote-prices, raised --credit-budget = user's remaining credits minus margin, --dev-trigger-no-buy, --record-triggers out/rows, --record-keep 168 (5-day run wanted, not 7, due to credits).
5. Watch first hour: migration line, BOTH subscription acks, rows with venue=launchlab arriving with prices, ZERO new LaunchLab entries in evaluated_wallet/evaluated_dev, credits/hour inside band (pump ~27.5k/h + LaunchLab ~15k/h, ceiling +30k).

## BUILD workflow finished 2026-09-11 ~15:40 UTC — and it under-applied its own review
All 13 agents completed. Rehearsal passed on COPIES: v8->v9 migrated 381,390 rows, resumed
62,144 wallets / 12,436 creators / 11,306 rings / 1,847,336 credits, second start identical with no
migration line, zero new book entries, reference trade reproduced to the unit, binary auto-copies
state.json.v8.bak. Release build 7,920,552 bytes in scratchpad/v4build.

MY BUG in the workflow script: Harden received findings as `JSON.stringify(serious).slice(0, 16000)`
but 19 serious findings serialize to 57,738 chars. Only the first 6 survived, and `parallel()` returns
in LENSES order, so WHICH findings survived was decided by my array ordering, not severity.
Harden applied 6; 13 were silently dropped, including BOTH remaining blockers.
=> If this workflow is ever re-run, pass findings via a file path, never an inline slice.

Review totals: 28 findings / 19 serious across 4 lenses. decoder: 0 blockers (all 12 LaunchLab
fixtures replayed by hand, arithmetic EXACT on all 10 decodable trades). regression: proved study
parity byte-identical (study_v3.json 20,248,500 B, cmp clean) on 30k rows, and on a mixed v3+v4+
launchlab file. live-safety: THE ROWS-ONLY VALVE HOLDS (it tried hardest to refute this and could not).

## What I fixed MYSELF after the workflow (gate GREEN: check + clippy -D warnings + 261 tests, 0 failed)
- BLOCKER wSOL: `QuoteInfo::of_mint` now collapses a QuoteRef::SOL lookup to QuoteInfo::SOL. Without
  it every wSOL-quoted LaunchLab row had quote_is_sol=false, six null price fields and a NULL sim —
  and the broad LaunchLab feed is ~89% SOL-quoted, so most LaunchLab rows would have been unusable.
- BLOCKER gap: added a per-session `acked: AtomicU8` on WsTask, set in `reply()`, reset at the top of
  `session()`; `mark_gap` and the `feeds_of` fallback now use `acked_feeds()`. NOTE: the reviewer's
  own fix (derive it from SubscriptionMap::ids) was WRONG — `ids` is a ring ACROSS sessions, so a
  LaunchLab id acked once would keep the feed looking live on every later rejected session.
  Deleted the now-dead `SubscriptionMap::feeds()`.
- MAJOR gap_feeds: PumpCurveCustomQuote now voids on PUMP only (its events all arrive on the pump
  subscription), which also shrinks the gap blocker's blast radius to near zero.
- MAJOR visibility: new `metrics.ll_gap_open_since` + `Engine::gap_open_since`, mirrored from the
  pump path (which always runs) and shown as "GAP OPEN since slot N". `gaps_launchlab` counts CLOSED
  gaps, so the reviewer's suggested mirror would still have printed 0 — this is the real fix.
- MAJOR credit budget: `resume_checkpoint` now bails at startup naming whether the ceiling came from
  the flag or the venue default, instead of shutting down a second later saying "budget reached".
- MAJOR admission_rule: lane C now reports `creator_buy`, not `curve_frac` (no size gate applies to
  a creator's own buy). Test now branches on `RecorderRow.lane`.
- MAJOR quote_token_program: added `TokenProgram::pubkey()` (+ launchlab::token_program_id /
  token_2022_program_id) and of_mint fills it from the table when the caller has none.
- MAJOR [A5]: `--venue` filter added to exit_variants.py (BOTH tree copies, kept byte-identical) and
  ratio_test.py (hft tree only — it has no pump_scorer copy), matching study_v3.py's spelling.
- MAJOR V4_WORK_ORDER.md: 54 citations across 11 files pointed at a file that existed ONLY in the
  session scratchpad. Copied to docs/launchlab/V4_WORK_ORDER.md so they resolve after this session.
- DUPLICATES already applied by Harden: the v9 one-way checkpoint (auto .bak) and the study_v3.py
  null-sim crash. Verified, not re-applied.

## DONE since: gate GREEN at 263 passed / 0 failed / 4 ignored (was 261), clippy -D warnings clean
- Both blocker regression tests written and passing:
  `ws::tests::a_feed_that_never_acknowledged_raises_no_gap` (a rejected LaunchLab subscription
  raises a PUMP-only gap, and the unscannable-frame fallback is PUMP too) and
  `engine::tests::a_wsol_quoted_launchlab_curve_is_a_sol_curve` (quote_mint null, decimals 9).
  The second needed no helper-signature change: a test-local `quoted_wsol()` rewrites
  `identity.quote_mint` on LlTrade and `quote_mint` on LlPoolCreate.
- MAJOR 7 closed, and BOTH the shipped text and the reviewer's proposed replacement were wrong.
  MEASURED: pump quote table = 96 assets, decimals {6, 8, 9, 12} (XMR is the single 12);
  LaunchLab allowlist = {5, 6, 8, 9} (LAUNCHLAB_STONKFUN.md:1038). NO 11-decimal asset exists
  anywhere. Union = {5, 6, 8, 9, 12}. Fixed in recorder.rs ROW definitions and SPEC.md (both
  copies, re-verified byte-identical, md5 03ee7482f19d753ce8cc19b41e332bbf).
- exit_variants.py byte-identical across both trees again (md5 a29f7114895951e6abb0a56564f4b62e).

## V8 -> V9 MIGRATION VERIFIED 2026-09-11 ~19:05 UTC (the check that had never been run)
`import::tests::a_real_v8_checkpoint_round_trips_through_v9` run against a byte-identical COPY of
the live out/state.json (201,107,096 B, copied to scratchpad/v8fixture/, `cmp` clean). PASSED in
40.66 s: "62144 wallets, 12436 creators, 11306 rings, 381390 rows; 100 + 100 sampled scores
identical". 381,390 rows given venue pump_curve + quote SOL at unit_gen 0, venue histogram of
74,580 accumulators back-filled, 0 rings moved, 0 ring-only accumulators dropped.
The test itself refuses a path containing "/pump_scorer/out/" (import.rs:1240), so it cannot be
pointed at the live file. YOUR ACCUMULATED STATE SURVIVES THE MIGRATION — verified, not reported.

## PRICE BOOK REBUILT OFFLINE 2026-09-11 ~19:15 UTC — no credits spent, no chain access
The 3,433-credit discovery scan was rescued from the session scratchpad into
docs/launchlab/price_coverage/raw/ (8.1 MB: ranked.json, disc_pools.jsonl.gz [gzip -t verified],
vault_state.json, final_state.json, assets.json, persist_out.json, rejected_out.json,
resolve_out.json, fresh_coverage.json). IT WAS THE ONLY COPY AND THE SCRATCHPAD IS TEMPORARY.

ranked.json holds per asset `n_candidates` (up to 615) and a `top` list of 3-8 candidates each with
pool, venue, vs, depth_sol and both vaults. That made the different-venue second route solvable
OFFLINE for all 42 assets that lacked one - WBTC gains an 811 SOL Meteora DLMM route, SPYx a 686 SOL
Orca route, MSFTx 352 SOL, WETH 2,183 SOL. So the re-scan I was about to ask the user to fund is
NOT needed.

pools_v2.json written (48 publishable assets = 72.5% of book legs, vs 59.0% for today's sidecar
out of sample). Rules applied: depth floor 25 SOL; second route on a DIFFERENT venue AND decodable
by the four existing decoders; assets >50 bp from Jupiter in every round marked not-publishable.
Held back: 18 on the Jupiter gate, 11 on an undecodable second route (meteora_damm_v2 x6,
raydium_cpmm x4, raydium_amm_v4 x1 - biggest tOpenAI 176 legs, hSOL 154), the rest on depth.

WARNING for whoever continues this: applying the three rules to the ORIGINAL chosen pools gives only
51.3% of legs, which is WORSE than doing nothing. The rules only pay off after the offline
re-selection. Do not ship the naive filter.

## A RE-SELECTION I TRIED AND DISCARDED — do not retry it from stored data
Attempted: re-choose each asset's PRIMARY pool by comparing every candidate in raw/ranked.json
against the same-instant Jupiter capture in raw/persist_out.json, to rescue the 18 assets held back
by the >50 bp Jupiter gate (the verifier showed the depth-weighted-median pick is circular, e.g.
ANTHROPIC's rejected pool is +4.3 bp vs its chosen pool's +68 bp).

I built a validation step first: my reconstructed price for each CHOSEN pool had to reproduce the bp
already recorded for it. IT DID NOT — median |error| 5,086 bp — so the whole re-selection was
DISCARDED unshipped. Diagnosis, confirmed by splitting the error by venue:
  raydium_clmm 4,464 bp / meteora_dlmm 6,308 / orca_whirlpool 5,292  (concentrated: cp_raw/asset_raw
  is a RESERVE ratio, not a price; these need sqrt_price or active_id, which ranked.json omits)
  raydium_amm_v4 138 bp / pumpswap 99 bp  (constant product: method is right, residual is cross-slot
  drift - ranked.json is slot ~446,174,025, the Jupiter capture ~446,178,457-446,180,657, 30-45 min)
CONCLUSION: raw/ranked.json is usable for DEPTH and VENUE only, never for price. The second routes
already re-selected into pools_v2.json were chosen on depth+venue alone, so they are unaffected.
Re-examining those 18 properly needs a FRESH same-instant capture (pool bytes + Jupiter in the same
second), about 50 credits. Ask the user before spending it.

## METEORA DAMM v2 DECODER ADDED TO THE SIDECAR 2026-09-11 ~19:30 UTC (verified offline)
`decode_meteora_damm_v2`: mints @168/@200, sqrt_price u128 @456, price = s^2 / 2^128 (same shape as
Orca). No vault read. Plus METEORA_DAMM_V2 program id cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG,
venue tag DAMM2, VENUE_OWNER + DISC entries, and a dispatch arm in Sidecar.decode_pool.

WHY IT IS TRUSTWORTHY (verified against the preserved scan, no chain access):
- 1,115 of 1,115 DAMM v2 accounts decode at length 1112 with sqrt_price != 0, and the mints at
  @168/@200 pair the scanned asset with SOL or USDC in 1,115 of 1,115 cases.
- hSOL: the sqrt_price in the bytes is BIT-IDENTICAL to the one implied by the ratio recorded in
  pools.json (19996123221430065157), and the ratio matches exactly.
- tOpenAI initially looked 40 bp off. Diagnosed: its recorded denominator is 2^126, not 2^128, so my
  first comparison silently skipped it. Recomputed with the correct x4 scale, the implied sqrt_price
  is 55637518260374002846 - an EXACT perfect square, differing from the scanned value by a factor
  1.0020070 (= 40 bp on price, since price goes as s^2). A wrong formula does not yield an exact
  square. The two files are different captures of a pool that traded; the formula is right.
- liquidity @360 is Q64.64, independently corroborated: tOpenAI reads 1844674407370955161600 = 100.0
  x 2^64 exactly. Not used by the decoder; reading it as a plain integer overstates depth by 1e18.

COLLISION WARNING: DAMM v2's account is also called `Pool`, so its discriminator is byte-identical
to PumpSwap's (f19a6d0411b16dbc), exactly as Raydium CPMM's is to Raydium CLMM's (f7ede3f5d7c3de46).
`Sidecar.decode_pool` checks OWNER BEFORE the discriminator, which is the only reason this is safe.
DO NOT REORDER THOSE TWO CHECKS. A comment in the source says so.

DELIBERATELY NOT ADDED: Raydium CPMM and AMM v4. Together they cover only 5 assets, both need vault
balances, and both would mean generalising the PumpSwap vault-learning path and growing the per-tick
account list. DAMM v2 unlocks 6 assets and needs none of that.

## THE CORRECTED BOOK, AND A COST REVISION IN THE USER'S FAVOUR 2026-09-11 ~19:40 UTC
pools_v2.json regenerated with the COMPLETE rule set (the first build omitted one rule: it never
checked that the CHOSEN pool's own venue is decodable, so it overstated coverage at 72.5%).
Final: 48 publishable of 97 assets = 76.2% of 24h book legs, against 59.0% for today's shipped
sidecar measured out of sample. Held back: 18 on the Jupiter gate, 6 whose chosen pool is Raydium
AMM v4, 4 whose second route is Raydium CPMM, the rest on the 25 SOL depth floor.

sidecar/book.json written (schema 1, loaded at run time rather than a code literal - that is what
lets the resolver add an asset later without editing code). All 48 assets carry TWO routes; routes[0]
is the published price and routes[1] is the different-venue cross-check, and that ORDER IS
LOAD-BEARING because publish() takes priced[0] as the price and priced[1] for conf_bp.
Venues: orca 33, raydium_clmm 29, meteora_dlmm 25, meteora_damm_v2 6, pumpswap 3. 55 of 96 routes
are USDC-quoted.

COST REVISION: the publishable book is 96 pool accounts, not the 191 I told the user earlier.
A price tick is ~104 accounts (96 + 2 SOL/USDC cross + <=6 pumpswap vaults), a mints tick ~153.
So a tick is 2 getMultipleAccounts calls, NOT 3. At the 2 s interval the user chose that is 1 call/s
= 86,400 credits/day = ~432,000 over five days - the LOW end of the 0.45-0.65M band they approved,
and no more than today's 1 Hz single-call sidecar costs. Tell the user this supersedes the earlier
0.9-1.3M figure.

CHUNKING INVARIANT: the SOL/USDC cross is resolved once per tick and used for EVERY USDC-quoted
asset, so it must be REPLICATED INTO EVERY CHUNK. Otherwise a USDC-quoted asset in chunk 2 is
crossed against chunk 1's slot, silently mixing slots - the one thing this sidecar was built to
prevent. Per-chunk slots are safe on the reader side: latest.json carries a per-mint `slot` and the
Rust reader ignores the file-level `context_slot` (quote_prices.rs:133 says so explicitly).

## LAUNCH 2026-09-11 ~20:50 UTC — sidecar verified live, binary rebuilt and installed
SIDECAR VERIFIED AGAINST THE REAL NETWORK (12 s smoke run, 12 credits): 48/48 assets priced,
48/48 with a two-route conf_bp, median 11 bp. The 3 PumpSwap pools self-heal exactly as designed
("vaults learned this tick" -> "decodes again" two seconds later). latest.json showed TWO distinct
per-mint slots (446217552/446217553), which is the per-chunk design working as intended.

CALLS PER TICK - I got this wrong once and corrected it. COLD (vaults unknown) a price tick is 1
call of 97 accounts. WARM (after the 3 PumpSwap pools' 6 vaults are learned) it is 103 accounts, so
2 calls, sizes [99, 6]. Steady state at 2 s ticks = 60 calls/min = 86,400 credits/day = 432,000 over
5 days. An earlier note claiming ~223,000 was computed from the COLD plan and is WRONG.

CROSS-CHECK WATCH LIST from the first live tick (conf_bp = disagreement between an asset's two
routes; the PUBLISHED price is routes[0], the deeper one):
  >=100 bp: tKalshi 4091, ANTHROPIC 269, tOpenAI 182
  50-100 bp: hSOL 83, XMR 65, xBTC 53, COINx 51
DECISION: keep them in the book. A loud conf_bp means the routes disagree, not that routes[0] is
wrong, and the recorder writes quote_price_conf_bp onto every row - so the study can exclude
high-spread rows OFFLINE. Pulling them now would lose those rows irrecoverably. Treat rows with
conf_bp >= 100 as provisional when the study runs.

CREDIT BUDGET: Helius getAccountPlan returns "plan unknown" and wants `signup`, which touches the
user's billing - NOT called. Ceiling set from arithmetic instead. The 7,200,000 figure first written
here was SUPERSEDED before launch: the running process uses **--credit-budget 9000000** (see the
flags at "BOTH STREAMS LIVE" below). At the observed ~34k/h that ceiling gives roughly EIGHT days of
headroom, so the budget is NOT what ends the run at five days - the operator is. The sidecar is a
SEPARATE process and is not in that meter.

Backups taken before anything ran: out/state.json.v8.bak (byte-identical to state.json) and
target/release/pump-scorer.v3.bak.

## BOTH STREAMS LIVE 2026-09-11 17:52 UTC — and the first live fix
tmux sessions: `pump_scorer` (started 17:52:09) and `quote_prices` (restarted 17:57:46).
Scorer flags: --venue pump,launchlab --quote-prices prices/latest.json --credit-budget 9000000
--dev-trigger-no-buy --record-custom-quote --record-triggers out/rows --record-keep 168.
Startup verified: migration 8->9 ran ONCE (381,390 rows, 74,580 accumulators - matches the offline
test exactly), BOTH subscriptions acked (pump 161147, LaunchLab 161148), recorder schema_version=4.
LaunchLab decoder on live traffic: 1,116 trades, 0 refused, 0 arith mismatch, 0 sub rejected,
0 unknown sub. `gaps 20 voided 306` at startup is the 8.4 h hole between the checkpoint's last_slot
(446,142,478) and the chain - correct behaviour, and it stopped climbing.

FIRST LIVE PROBLEM AND FIX (within 5 minutes of launch): 105 of 120 LaunchLab rows were being
written with quote_price_status=missing. Cause: ONE asset, oreoU2P8bN6jkk3jbaiVxYnG1dCXcYxwhwyK9jSybcp,
carried 160 of 170 unpriced rows. It is NOT in the preserved discovery scan because it launched
after that scan was taken. This is exactly the section 6 resolver case, arriving on day one.
Resolved by hand on-chain for 46 credits total (getProgramAccountsV2 per venue per mint offset,
then getMultipleAccounts to price and depth the candidates):
  OREO oreoU2P8... decimals 11, spl. chosen orca 27ExzqiGapKFd6NhffapRfdSkuykTVUqY5qeuNnrzBNm
    (1,212 SOL, SOL-quoted); second orca 6R7SzxMok5XVHuPxRZaESKYPSP2T7vFbkwyq32P3Tg97 (35.9 SOL, USDC)
  XSA XsaHND8s... decimals 8, t22. chosen raydium_clmm H3qMpQnUiod9qfEMZL84nvoYd2pXrscHA6NQAb6icwxD
    (536 SOL, USDC); SINGLE ROUTE - every alternative was under 0.12 SOL
JUDGEMENT CALL, documented: OREO's only DIFFERENT-venue candidate was a 0.06 SOL shell. A conf_bp
computed against that is noise dressed as a measurement, which is worse than none. The
different-venue rule is a proxy for INDEPENDENCE (it exists because OPENAI's two routes were both
Meteora DLMM bins that drift together); an Orca/SOL pool vs an Orca/USDC pool does not share that
failure mode. So the second route is same-venue/different-counterpart, and XSA ships single-route
with a null conf_bp. Result after restart: rows went from ~12% priced to ~66% priced.

I WAS WRONG ABOUT quote_decimals AND HAVE CORRECTED IT AGAIN. An hour earlier I removed "11" from
the definition as an invented value, because it is in neither the 96-asset pump table (6/8/9/12) nor
the documented LaunchLab allowlist (5/6/8/9). OREO has ELEVEN decimals and is live on LaunchLab now.
The set is at least {5,6,8,9,11,12} and is OPEN-ENDED. Both SPEC.md copies corrected and verified
byte-identical (md5 f37396cfde4971d2762d676d567f87bd). NOTE: src/recorder.rs still carries my
earlier (wrong) string - deliberately NOT edited, because changing a shipped string while its binary
runs would put source and binary out of step. FIX IT AT THE NEXT REBUILD.

Backups before launch: out/state.json.v8.bak (byte-identical) and target/release/pump-scorer.v3.bak.

## THE ROWS-ONLY VALVE IS PROVEN ON LIVE DATA 2026-09-11 18:02:20 UTC
First v9 checkpoint written. version 9 on disk. The counters that matter:
  rows_only_launchlab      1042
  rows_only_custom_quote     60
  evaluated_wallet       533056  (was 532400 before the run -> +656)
  evaluated_dev           33981  (was  33882 -> +99)
  ll_trades                7515   custom_quote_admitted 1211   recorder_rows 203805
1,102 non-pump outcomes were evaluated and counted as ROWS-ONLY - refused at exactly the point where
record_wallet / record_creator would have been called - while the book counters grew by only 656/99,
which is pump traffic. If LaunchLab were leaking into the books those would have grown by ~1,100
more. THE USER'S EXISTING WALLET AND CREATOR SCORES ARE NOT BEING CONTAMINATED. This is the live
evidence for the claim the live-safety reviewer said it tried hardest to refute and could not.

## PRICE COVERAGE: 3% -> 88.6%, AND THE MEASURED CASE FOR THE RESOLVER
Measured by slot phase over the real rows (my first two attempts at this measurement were BOTH
broken - `CUT=$CUT` after `python3 -c` is a positional arg not an env var, and `python3 - <<EOF`
consumes stdin as the PROGRAM so a piped `cat` is discarded. Open the files inside the script.):
  phase A, before any fix           3,870 rows   3.0% priced
  phase B, 50-asset book              368 rows  86.4% priced
  phase C, 58-asset book               44 rows  88.6% priced
Phase A's 3,264 venue=None rows are old v3 rows from earlier runs, not failures.

HAND-RESOLVED 17 QUOTE ASSETS IN ~40 MINUTES FOR ~200 CREDITS, and six MORE appeared in the last ten
minutes (JTOJTO, 4K3DYJ on a 10,232 SOL pool, XSABXG, BOTX8Y, WENAZ2 1,544 SOL, XSPZCW). Book is now
64 assets. THIS IS THE MEASURED ARRIVAL RATE OF NEW QUOTE ASSETS - hand-patching is not a strategy,
it is the argument for building the section 6 resolver during the run. The algorithm is proven:
getProgramAccountsV2 per venue per mint offset (memcmp + dataSize + dataSlice length 0), then
getMultipleAccounts to decode candidates and read counterpart vault balances for depth, then chosen
= deepest >= 25 SOL, second = different venue >= 10 SOL else same-venue/different-counterpart >= 10
SOL else single route. ~12 credits and a few seconds per mint. 17 for 17 resolved.

ALWAYS: back up book.json, write book.json.new, VALIDATE it through load_book, then os.replace.
A malformed book kills the sidecar and turns every non-SOL row `stale`, which is worse than the gap
being fixed.

## FINAL LAUNCH STATE 2026-09-11 18:05 UTC — 99% PRICE COVERAGE
Book: 64 assets, ALL 64 priced in latest.json, 0 unpriced. The 5 single-route assets
(4K3DYJ, ARBZQT, UNIHFU, XSA, XSEH7W) are EXACTLY the 5 reporting a null conf_bp - the book and the
live snapshot agree. Median conf_bp 22 bp.
Coverage measured by slot phase on real rows:
  50-asset book  626 rows  89.5% priced
  58-asset book  258 rows  93.8% priced
  64-asset book  104 rows  99.0% priced   (1 row unpriced: RBLXDGRD64At)

WATCH LIST (conf_bp >= 100 bp = the two routes disagree; the PUBLISHED price is routes[0], the
deeper pool, so this is a confidence flag, not proof the price is wrong). Treat these rows as
PROVISIONAL when the study runs; quote_price_conf_bp is on every row so they can be excluded
offline:  tKalshi ~4080, ANTHROPIC ~269, tOpenAI ~182-273, BOTX8Y 106, SPCX ~101, XMR ~97, hSOL ~83.

A MISTAKE I MADE AND CAUGHT: I "verified" the six newest assets using full 44-char mint addresses I
TYPED from 12-char prefixes in earlier output - i.e. I fabricated the tails, and 4 of 6 lookups
missed, which looked like a failure. There was no failure. NEVER reconstruct an address from a
truncated log; read it from book.json / the source file.

## RESOLVER BUILT + BOOK PRUNED TO TREASURY GRADE 2026-09-11 ~18:40 UTC
USER DECISION: only quote assets with REAL liquidity depth are worth pricing - they must be
holdable in treasury and tradeable without sudden impact. Dust quotes are to be ignored, not
chased. This was their call and it is right: of the 17 assets hand-resolved today, NOT ONE fell
below the old 25 SOL floor (48 to 10,232 SOL), i.e. quote assets that carry real volume almost
always have real pools. The dust ones simply do not appear in the rows.

BOOK PRUNED to a 100 SOL 1%-depth floor: 64 -> 49 assets. At 100 SOL a 3 SOL conversion moves the
price about 0.03%. Dropped (depth in SOL): UPSQUE 6.6, UNIHFU 7.4, BOTX8Y 22.3, LULU 29.3,
BULL 29.5, METAx 47.4, XSEH7W 48.5, BABA 49.0, xBTC 55.9, CATE 56.6, AAPLx 57.8, ARBZQT 65.1,
DJT 87.5, AMZNx 89.5, TAO 99.3. A 250 SOL floor would cut to 30 and was judged to over-prune.
The floor is one number: book.json _meta.depth_floor_sol and --resolve-min-depth-sol.

RESOLVER DESIGN - IT NEEDS NO CHANGE TO THE SCORER. The original plan was to change the Rust
recorder to write prices/wanted.jsonl on a Missing lookup, which would have meant rebuilding and
RESTARTING the live scorer mid-run. Unnecessary: the rows ALREADY carry `quote_mint` and
`quote_price_status`, so the resolver reads out/rows/*.jsonl (read-only) instead. All the work is
in the Python sidecar, which restarts in two seconds. This halved the build and removed its only
dangerous part.
Implementation, all in sidecar/quote_prices.py:
  - Rpc.get_program_accounts (getProgramAccountsV2, 1 credit; the unpaginated form is 10)
  - resolve_pools() / pick_routes(): the algorithm proven by hand 17/17 today
  - class Resolver(threading.Thread): OWN thread, OWN Rpc connection. A resolve takes 5-8 s; on
    the tick loop's thread it would black out every price for 13-20 slots vs a 25-slot staleness
    limit, and sharing the connection would corrupt both.
  - Sidecar.lock (RLock) + add_asset(); plan_tick snapshots the book under it and run_tick reads
    each asset under it, because the resolver mutates the book while the tick loop reads it.
  - Guards: >=3 rows before spending a credit, 20 resolutions/hour cap, 24 h cooldown on an asset
    rejected for depth, and any resolver fault is caught so it can never stop pricing.
  - Flags: --rows-dir, --no-resolve, --resolve-min-depth-sol.
A rejected asset is a DELIBERATE outcome, not a failure: its rows stay unpriced and the study
drops them, which is correct because a position in a thin quote could not be entered or exited.

CLEANUP DONE: removed out/state.json.v1/.v3/.v4.bak (superseded; v7 and v8 KEPT), the duplicate
book backup, and ~1.7 GB of spent scratch (v4, v4build, v8fixture, smoke, sidecheck, pricecov,
pricecov_verify). The 3,433-credit discovery scan is preserved in
docs/launchlab/price_coverage/raw/ and disc_pools.jsonl.gz re-verified with gzip -t.
KEPT FOR ROLLBACK: out/state.json.v7.bak, out/state.json.v8.bak, target/release/pump-scorer.v3.bak,
sidecar/book.json.bak.

A MISTAKE WORTH REMEMBERING: my first attempt to add Rpc.get_program_accounts failed with "string
not found" because the anchor assumed `return slot, vals` was followed by `def read_api_key` - but
load_book had been inserted between them earlier in the session. Had I not checked the tool result,
the Resolver would have called a method that does not exist, raised AttributeError on every scan,
had it swallowed by its own broad except, and logged errors forever while doing nothing.

## RESOLVER LIVE AND WORKING 2026-09-11 19:30:19 UTC
First decisions within 65 seconds of starting, on real traffic:
  19:30:52  REJECTED 9BB6NFEc...pump  no pool >= 100 SOL  (it had the LARGEST backlog: 73 rows)
  19:31:24  ADDED    4TYZGQ  meteora_dlmm    128.8 SOL  1 route  dec=6 t22
  19:31:55  ADDED    HIMSSZ  orca_whirlpool  105.5 SOL  2 routes dec=6 t22
  19:32:26  ADDED    PREWEJ  meteora_dlmm  2,637.5 SOL  2 routes dec=9 t22  <- this is OPENAI
  19:32:58  REJECTED Xs3oZwbH... (SPCXx)   no pool >= 100 SOL
  19:33:29  REJECTED GtDZKAqv...           no pool >= 100 SOL
3 adopted / 3 rejected - the floor filters, it does not rubber-stamp. ~10-15 credits per lookup,
1.1-1.4 s each. Adoptions are persisted into book.json, so a restart keeps them (verified).

NOTE ON OPENAI: I had excluded it earlier on a Jupiter price disagreement. The resolver re-admitted
it on a 2,637 SOL pool - by far the deepest asset it has seen. The user's depth rule overrode my
caution and I think the rule was right: the earlier disagreement was most likely a bad POOL choice,
not a bad asset, and the resolver picked a different and far deeper pool. conf_bp is on every row
either way, so the study can still judge it.

BOOK GROWTH IS NEARLY FREE - measured, not assumed. From 52 assets / 102 pools / 2 calls per tick:
  +10 assets -> 2 calls/tick, 86,400 credits/day (unchanged)
  +25        -> 2 calls/tick, 87,840/day
  +50        -> 2 calls/tick, 89,280/day  (+3%)
  +100       -> 3 calls/tick, 132,480/day
So no cap on book size is needed; the 20/hour limit and the depth floor are enough. The 432,000
over 5 days figure holds.

KNOWN LIMITATION, DELIBERATELY NOT FIXED: the 24 h cooldown on a rejected asset is IN MEMORY ONLY.
After a sidecar restart the resolver re-reads the current rows file from the start and re-attempts
assets it already rejected, about 10-15 credits each. With a handful of rejections that is ~45
credits per restart and nothing auto-restarts the sidecar, so it does not justify the extra code.
If restarts ever become frequent, persist the rejection list (e.g. a `_rejected` map in book.json).

A LOGGING BUG I WROTE AND FIXED: the resolver logged `self.rpc.calls`, which is CUMULATIVE on that
connection, in a sentence that reads as the cost of one lookup ("1.4 s, 53 calls"). Now logs the
delta and the total separately. Per-lookup cost is really 10-15 credits.

## PRICE FEED: DEDUP + GZIP 2026-09-12 04:48 UTC — 4.4x less written, losslessly
The feed was writing 57.2 MB/h into prices/history_*.jsonl and pools_*.jsonl, with NO retention on
either (unlike rows, which rotate under --record-keep). Measured cause: 71.5% of price lines and
92.9% of pool-state entries repeated the previous tick VERBATIM.
Changes in sidecar/quote_prices.py, all verified before restart:
  - append_history() now writes only what CHANGED. An entry means "this value held from here until
    the next entry for the same key", so nothing is lost. A pools record is tagged `full` when it
    carries every pool (first after a start or day roll) and `delta` otherwise; a reader of a delta
    record carries forward the last state it saw for any pool not mentioned.
  - Sidecar.gzip_closed(): a finished daily file is gzipped in the background on day roll.
  - self.last_hist / self.last_pool / self.pools_first hold the dedup state; they are CLEARED on a
    day roll so every daily file stands alone.
MEASURED AFTER: 57.2 -> 12.9 MB/h (history 42.4 -> 11.7, pools 14.8 -> 1.24). 5-day projection
6.7-11.4 GB -> ~1.5 GB. That first sample was only 3.1 min and included the start-up burst where
everything writes once, so steady state is lower still.
Compressing the previous day's closed files by hand: pools 94 MB -> 2 MB (40x), history 270 MB ->
41 MB (6.6x). The 40x directly confirms the 93% redundancy.
NOTE: gzip alone is only 2.6x on this data (the repeats are far apart, outside gzip's window).
DEDUP is what does the work, not compression.

## POOL CAP + PERSISTED REJECTIONS (and a projection I got wrong)
I told the user "no cap needed" from a COST curve without ever measuring the GROWTH rate. Then
measured it: the book went 52 -> 98 assets in 3.5 h, ~9-14 adoptions/hour and not decaying to zero,
which over 5 days is ~1,000 assets, ~1,800 extra pools and ten calls a tick. Added:
  - MAX_BOOK_POOLS = 320 (flag --max-book-pools). Every adopted asset adds ~1.8 pools to EVERY tick
    for the rest of the run, so the book's size IS the running cost. The depth floor bounds quality;
    this bounds cost. At 320 pools a tick is at most 4 calls (~175,000 credits/day).
  - Rejections persist in book.json under `_rejected` (wall-clock, so it survives the process). On
    the next restart it logged "36 previously rejected quote assets are still in cooldown", saving
    ~360 credits of re-rejection.
POSTSCRIPT: by 05:10 UTC the book had stabilised at 110 assets and stayed there for 6+ hours. The
resolver caught up with the tradeable universe and stopped on its own; the cap was never reached.

## FILE RETENTION DECISION 2026-09-12 — KEEP EVERYTHING (the user asked, this is the answer)
Disk is 4% used, 922 GB free. Nothing is under pressure, so no deletion is worth any risk.
Specifically DO NOT DELETE:
  - docs/study_v3/rows_v3.jsonl.gz (30 MB) — cited 3x in src/recorder.rs and it is the FROZEN
    corpus that proved the new study script byte-identical to the old. It is the baseline the
    5-day study must be compared against.
  - MATH_ENGINE_V2.md / math_engine_blueprint.json / SIGNAL_STUDY_AND_EXECUTION.md — cited by
    MATH_ENGINE_V3.md, README.md, CLAUDE.md AND by src/curve.rs and src/score.rs. They are the
    derivation trail for constants the running code depends on.
  - recovered/session3 (145 MB) — the raw reverse-engineering evidence; the most expensive thing
    here to regenerate and what the live sniper gets built from.
  - out/ — state.json (236 MB) is the live scores; state.json.v8.bak is the rollback for THIS run.
    The wallets_*/creators_* snapshots self-rotate under --snapshot-keep.
AFTER THE RUN ENDS, two things are then worth doing:
  1. `cargo clean` frees ~1.9 GB of target/ (only once nothing runs from target/release/).
  2. Concatenate out/rows/*.jsonl.gz into ONE rows_v3.jsonl.gz and ARCHIVE it before --record-keep
     168 can ever delete the oldest. That archive is the study's input.

## ROW COMPOSITION AND THE ORACLE CEILING (for designing the study)
At 282,841 rows the mix was: v3_pump_only 71.7% (PREVIOUS runs, no venue key - the study treats
them as pump_curve), pump_curve 17.0%, launchlab 10.2%, pump_curve_custom_quote 1.1%. Lanes:
W 265,408 / C 17,433. Hourly rotation, gzipped on close, ~13-17k rows/hour at launch.
ORACLE (perfect foresight, lane C, 1 SOL) from math_engine_v3.json:
  all  position 1: best real policy hold_6_lead +0.0356 vs oracle +0.1253  (28% captured)
  good position 1: hold_6_lead +0.1453 vs oracle +0.3641                   (40% captured)
  good position 0: oracle +0.6717   all position 0: oracle +0.3056
WHAT THAT MEANS FOR THE STUDY: exit headroom is REAL but bounded - the measured spread between the
best and worst of 45 policies on lane C good is only ~+0.030 and the leader is not separated from
6 others at 1 SE. POSITION DOMINATES: oracle at position 0 (+0.6717) vs position 1 (+0.3641), and
landing late instead of position 1 costs -0.116 on good. So SPEND THE SEARCH BUDGET ON ENTRY GATES,
CLASS CUTS AND THE NEW VENUE'S THRESHOLDS, NOT ON SWEEPING EXIT POLICIES - that space is already at
its resolution limit. See the pinned memory `wide-search-finds-confident-noise`.

## WATCH LIST (assets whose two routes disagree badly; rows carry quote_price_conf_bp)
tKalshi ~4,200 bp; PRELWG ~2,390; 9PFYNC ~560; tOpenAI ~320; ANTHROPIC 269; XSFCC9 ~136; HCRLC9
~314 (varies). They clear the 100 SOL depth bar, which is the user's stated rule, so they stay in
the book. Treat rows with conf_bp >= 100 as PROVISIONAL in the study; the field is on every row.

## THREE MEASUREMENT MISTAKES OF MINE — DO NOT REPEAT THEM
1. `cat out/rows/*.jsonl | wc -l` UNDERCOUNTS by ~270,000. Closed hourly files are .jsonl.GZ. Use
   zcat for the rotated ones, or read "rows N (written M, dropped D)" from the scorer status line.
2. I declared the watchdog DEAD because pgrep did not match it. It was alive; its heartbeat is
   every 6 HOURS and it had simply not spoken since the previous one. A quiet monitor and a dead
   one look identical - check the process properly before announcing an outage.
3. `errs=$(grep -cE ... file || echo 0)` yields "0\n0" because grep EXITS 1 on zero matches, so the
   `|| echo 0` appends a second zero and every later `[ "$errs" -gt 0 ]` dies with "integer
   expression expected". Use `errs=$(grep -c ... ) || errs=0`.
Also: three separate narrow `grep`/`awk` time-window filters returned empty and looked like
failures. When a measurement disagrees with itself, SUSPECT THE MEASUREMENT FIRST.

## STILL OPEN (the run is live; none of this blocks it)
1. ~~BUILD THE RESOLVER~~ — DONE 2026-09-11, running since. Do NOT rebuild it. It is a `Resolver`
   thread in sidecar/quote_prices.py (own RPC connection, own thread) that tails out/rows/*.jsonl
   for quote_price_status == "missing", requires RESOLVE_MIN_ROWS = 3 sightings, searches four
   venues, applies the depth floor and the --max-book-pools cap, and writes its choice into
   sidecar/book.json (rejections into _rejected with a 24 h cooldown). The prices/wanted.jsonl
   recorder change was CONSIDERED AND REJECTED - the resolver reads the row files directly, so no
   Rust change was needed and none should be made.
2. src/recorder.rs quote_decimals string: FIXED IN SOURCE 2026-09-12. Note the running binary still
   emits the OLD string into each row file's `definitions` block until the next rebuild, so rows
   recorded during this run carry the stale text. Editing the .rs file is harmless to the running
   process (only a rebuild would matter); the earlier note here claiming otherwise was wrong.
3. Regenerate DEPLOY_V4.md - it describes a tree that still had two live blockers and a different
   flag set than the one actually running.
4. Raydium CPMM and AMM v4 decoders (5 assets) remain unwritten; both need vault reads.
5. After 5 days: run the final study on out/rows, then regenerate the math engine, then P6/P7 to
   open the books to StonkFun.

## STILL OPEN before deploy  [HISTORICAL - pre-launch list, superseded by "STILL OPEN (the run is live)" below. Every item here was either done or folded into the price-feed rework before 2026-09-11 17:52 UTC. The only one still live is MAJOR 8. The "206 accounts" figure is stale: it came from the superseded 191-pool merged book; the live book is 110 assets / 199 pool routes priced in 3 chunked calls per 2 s tick.]
1. MAJOR 8: P1 sidecar acceptance never evaluated, captured run fails 2 of 3 criteria — folded
   into the price-feed rework, not closable by an edit.
3. The whole price-feed rework (resolver on its own thread + 2 s ticks + 3-way chunking of 206
   accounts + depth floor + different-venue second route + Raydium AMM v4 decoder + correcting
   PRICE_COVERAGE.md sections 3/4/6/9), then re-verify coverage on a FRESH window.
4. REBUILD the scratch release binary — the existing one was built from the pre-fix tree.
5. Regenerate DEPLOY_V4.md — the shipped one describes a tree that still had two live blockers,
   and the behaviour has changed since (startup refusal on an exhausted credit budget, and a new
   "GAP OPEN since slot N" field on the status line).

## The plan the user agreed to
- Record 5 days of rows across pump.fun (SOL + custom quote) AND StonkFun/LaunchLab. Books stay pump-only during the 5 days (P3 valve).
- Then run the final study on those rows -> regenerate the FINAL math engine.
- Then a 3rd step (P6/P7, ~1 day build) opens the books to StonkFun: re-derive SOL/lamport thresholds as curve fractions, shadow-test on pump, then switch on per-venue class cut points. THAT is when the scorer starts scoring wallets' StonkFun trades.
- Scoring StonkFun needs BOTH: (a) the price feed in place from hour one, (b) the 5-day study to set per-venue thresholds, (c) the P6/P7 code change. Trading StonkFun is a separate yes/no the study's GATE L answers.

## Key decoded facts (so a fresh session need not re-derive)
- LaunchLab program LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj. StonkFun = a platform config on it, not its own program.
- 84% of LaunchLab trades are router-wrapped (Axiom 47%, top-level 15.6%, Jupiter 15.3%, DFlow 8%, GMGN 5%, Padre 3%). AFTER execution the inner LaunchLab instruction + TradeEvent give pool/mints/side/exact size on every route -> the scorer (post-execution) needs no terminal decoding. Pre-execution (future sniper) does.
- LaunchLab TradeEvent shares pump's discriminator bddb7fd34ee661ee -> P0 program-gated dispatch is essential.
- Quote units: 6dp Backpack equities, 8dp xStocks, etc. Edge is a same-unit ratio (price cancels). Price only needed for SOL notional, sizing, and netting SOL tips/fees. Price >25 slots old = recorded null, never guessed.
- Target wallet 2CQgjcdN...: trades stock-quoted coins via top-level buy_exact_quote_in_v2, spends QUOTE INVENTORY not SOL. Treasury 9BhkaAyb... did one bulk SOL->quote conversion (140 SOL, 11 swaps, ~1h) on 2026-09-09, then recycles. Working inventory needed ~31.7 SOL-eq (14.34 for WBTC/SPYx/NVDAx/TSLAx = 89% of P&L). To copy: separate treasury wallet, bulk-buy each asset via Jupiter, create ATA first, top up out-of-band.
- Docs: docs/launchlab/{LAUNCHLAB_STONKFUN.md,SCORER_V4_PLAN.md,ROUTING.md,STONKFUN.md,PRICING.md,LIFECYCLE.md,SCORER_IMPACT.md,price_coverage/}, docs/custom_pairs/{CUSTOM_PAIRS.md,TARGET_CUSTOM_PAIRS.md,D3_ROUTER_LAUNCHLAB_INVENTORY.md}.

## Row schema v4 (what a row will contain — for the user)
Old fields unchanged (184k old rows stay readable). +29 keys: venue; pool; quote_mint/decimals/is_sol; price block (num/den/pool/slot/conf/status); fee_rate_bps; curve_quote_total; *_q_* quote-unit flow twins; ts + ts_source; base/quote token programs + transfer fees; scaled-UI multiplier. On a pump SOL row every new field is trivial (price 1/1, *_q_* == *_lam_*). study_v3.py gained a --venue filter (both copies edited).

## TARGET WALLET EXIT STUDY — data sources measured 2026-09-15 (read this before fetching anything)
Goal (user's words): record the market from his entry until his full exit, per position, to learn
how many exit strategies he has and what triggers each one. Measured facts:
- **Helius keeps his full history >= 60 days, bodies included** (probes at 3/7/14/30/60 days all
  succeeded, failed txs too). Signatures are NOT perishable; the old claim is retracted in
  docs/target_live/README.md. Any window can be backfilled after the fact.
- **The scorer already recorded the market for 84% of his positions, free.** Census window
  (09-13 16:08 -> 09-14 17:04): 810 complete positions; 694 have a scorer trigger on the same coin
  <= 30 slots before his entry, 682 have his final exit inside that trigger's 90-slot window, and
  672 of those have the tail record on disk. Rows carry price_end_k / vs_end_k / vt_end_k /
  net_lam_k / buys / sells / lead_sell / creator_sell for k=0..20; tails carry k=21..90.
  Not covered: pump_amm positions (33) and, likely, Meteora/Raydium positions (the quick grouping
  could not pair their buys and sells).
- **Per-coin polling instead is heavy**: median 475, max 2,730 market txs per position (n=12).
- **Exit type is only partly set by the signal**: 65% of positions use their signal's usual type,
  only 5 of 53 signals always use one type. The rest looks like the market overriding the plan.
- Rates (per day, with scorer market data): first chunk 100% (single dump) 210, 40% 156, 30% 128,
  35% 100, 60% 35, 17% 18, 20% 16, 33% 13. At ~400 per type (200 derive / 200 confirm): the first
  four reach it by about the day-5 stop; 60% needs ~11 days; 17/20/33% need 22-30 days.
- Live pieces (MOVED 2026-09-16 to /home/mdghlas/target_wallet_live/): record_sigs.py poller (target_watch/, detached, survives session restarts);
  batch_fetch.sh (target_bodies/, started 2026-09-14 21:03 UTC, 300 bodies per 20 min,
  skips rounds when memory < 700 MB or the scorer stalled in the last 10 min; stop: touch
  STOP_BATCH; log batch.log). Durable copy of the signature list: docs/target_live/target_sigs.live_copy.jsonl.
- Pruning: tails from 09-13 14:59 are deleted from ~09-20 15:00 UTC by --record-keep 168. The
  day-5 archive step must run first.
- Reports: docs/target_live/CENSUS_RESULT.md; data-loss incidents in
  docs/study_final/DATA_LOSS_INCIDENTS.md and DATA_QUALITY_FOR_ANALYSIS.md.

## DAY-5 STOP IS AUTOMATED — armed 2026-09-16 ~10:25 UTC
`/home/mdghlas/study_archive/day5_stop.sh` runs in tmux session `day5_stop` and fires at
**2026-09-16 17:52:00 UTC**. It follows DAY5_EXECUTION_PLAN.md section A: one `kill -INT` to
run_forever.sh (pid 294955), waits for the final checkpoint with no timeout and no SIGKILL, copies
out/rows to `/home/mdghlas/study_archive/day5_2026-09-16/rows` verified by sha256, snapshots state
and logs (verified), runs gzip -t plus `day5_integrity.py` on the ARCHIVE copy, records the final
counters, stops the quote-price sidecar only once the scorer is gone, writes STOP_REPORT.md (also
copied to docs/study_final/), and makes the archive read-only. It never deletes anything.
- Cancel before 17:52: `touch /home/mdghlas/study_archive/ABORT_DAY5_STOP`
- Watch: `tmux attach -t day5_stop`; log: `/home/mdghlas/study_archive/day5_stop.log`
- Dry run 10:23 UTC: 0 problems; row key counts W 96/105, C 95/104 as expected; tail shape checks clean.
- The poller and batch body fetcher keep running after the stop (tiny).
- Starting the study afterwards: docs/study_final/STUDY_SESSION_START.md (close VS Code, tmux, claude,
  paste the prompt). The analysis reads only from the archive copy.

## FOR THE STUDY SESSION — entry point written 2026-09-16
Start at `docs/study_final/START_HERE.md` (reading order, steps, file map). A root `CLAUDE.md` now points
there, so any session opened in ~/hft_system_decoded is told on start. The exit-trigger study is
pre-registered in `docs/study_final/TARGET_EXIT_TRIGGER_PLAN.md` (written before the stop; its §1 logs the
descriptive looks already taken). Launch instructions for Fable 5.1 in a terminal:
`docs/study_final/STUDY_SESSION_START.md`. Target-wallet live data now lives in ~/target_wallet_live/.

## MOVED 2026-09-16 21:58 UTC — this archive is now HFT_system/research
`~/hft_system_decoded` → `~/HFT_system/research` (symlink left at the old path). The live system is built in
`~/HFT_system` (`CLAUDE.md` there is the map; `docs/` the design). Target-wallet polling lives in
`~/target_wallet_live/` (fetcher fixed 09-16 to retry bodies Helius had not indexed; full decode 42,153 rows).
Entry latency measured 09-16: `docs/target_live/ENTRY_LATENCY.md` — pre-confirmation-class sight confirmed.
