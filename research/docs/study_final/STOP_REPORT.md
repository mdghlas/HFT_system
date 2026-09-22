# Day-5 stop report

Written 2026-09-16T18:27:01Z by `day5_stop.sh`. **Problems: 1** (every step is in `/home/mdghlas/study_archive/day5_stop.log`).

## Stop
- SIGINT sent: 2026-09-16T17:52:03Z
- run_forever.sh exited: 2026-09-16T18:18:32Z
- run_forever.log: `2026-09-16T17:52:27Z stopped by signal; pump-scorer exited 0 after 0 restart(s)`
- pump-scorer processes left: 0
- binary sha256 87888c5723d74fb2..., commit 05df5d0
- price sidecar: still running after 2 min (left alone)

## Final counters (last status line)
```
2026-09-16T17:51:44.691831Z  INFO pump_scorer::watchdog: status | up 68h46m36s | slot 447583873 age 0.0s | 63.6 notif/s 20.3/slot | 126745.88 MB | credits 6,111,075 (36,857/h, 78h left) | mints 258 | wallets 124,327 (hot 8,408) | creators 34,570 (good 12,402) | registry 1,844 (follow 1,736, stable 946, archived 1,976, capped 439) | floors dev 1 / wallet 0 points 2 | reconnects 24 | dropped 127909 | gaps 578 voided 2091 | decode fail 425325 (skipped: pump unknown 1184530, launchlab 473, foreign disc 0; unresolved 0; unread: tail 0, create 0, complete 0; quote unknown 0) | launchlab 980,890 notif 16061.67 MB, trades 1,901,658, refused 0, arith mismatch 0, gaps 160, sub rejected 0, unknown sub 0 | backlog 1 | rows 1,387,144 (written 755,123, dropped 0), tails 789,179 (written 742,937, live 83, voided 3,367, broken 9,589, dropped 0), prices age 0.8s | last error: server closed the socket: Some(CloseFrame { code: Away, reason: "" })
```
Shutdown sequence:
```
2026-09-16T17:21:14.087441Z  INFO pump_scorer::recorder: recorder: rows file closed path=out/rows/triggers_20260916T162110Z.jsonl.gz rows=15447
2026-09-16T17:25:44.147961Z  INFO pump_scorer::pipeline: checkpoint written path=out/state.json bytes=466404857 ms=2580
2026-09-16T17:30:30.758024Z  INFO pump_scorer::recorder: recorder: tails file closed path=out/rows/tails_20260916T163028Z.jsonl.gz rows=16174
2026-09-16T17:36:16.917048Z  INFO pump_scorer::pipeline: checkpoint written path=out/state.json bytes=466926448 ms=32765
2026-09-16T17:46:32.452883Z  INFO pump_scorer::pipeline: checkpoint written path=out/state.json bytes=467636975 ms=15533
2026-09-16T17:52:03.604113Z  INFO pump_scorer: termination signal received; writing the final reports signal="Ctrl-C"
2026-09-16T17:52:03.607430Z  INFO pump_scorer: shutting down reason=Ctrl-C fatal=false
2026-09-16T17:52:08.930026Z  INFO pump_scorer::recorder: recorder: rows file closed path=out/rows/triggers_20260916T172114Z.jsonl.gz rows=9185
2026-09-16T17:52:09.945603Z  INFO pump_scorer::recorder: recorder: tails file closed path=out/rows/tails_20260916T173030Z.jsonl.gz rows=6302
2026-09-16T17:52:25.884415Z  INFO pump_scorer: final reports written; exiting reason=Ctrl-C files=12 fatal=false
```
Eviction counters: "creators_evicted": 0 "wallets_evicted": 0 

## Archive
- location: `/home/mdghlas/study_archive/day5_2026-09-16`
- recordings: 226 files, 1.7G; sha256 verified: yes
- gzip -t: 225 of 225 intact
- state snapshot: creators_latest.json follow_list.csv follow_list.json registry.json registry_archive.jsonl state.json wallets_latest.json 
- non-gzipped leftovers in out/rows: none

## Integrity checks (DAY5_EXECUTION_PLAN.md A.4)

- files: 151 rows, 74 tails
- recorder_meta.json schema_version: 5 (expected 5)
- rows: 1,370,337 lines, by lane {'"W"': 1283723, '"C"': 86614}, malformed 0
  - lane C key counts (sampled): {64: 3490, 93: 1884, 95: 7775, 102: 1540, 104: 4472} (expected W 96/105, C 95/104)
  - lane W key counts (sampled): {65: 57245, 94: 27292, 96: 120922, 103: 17284, 105: 57770} (expected W 96/105, C 95/104)
  - schema/version fields (sampled): {}
- tails: 789,235 lines; malformed 0; not 22 keys 0; schema != 1 0; a vector not 70 long 0; k0/k1 != 21/90 0; with a zero price 0
- join tails -> rows: 789,235 of 789,235 (100.00%), expected ~100%
- rows since tails began: 802,447; share carrying a tail 98.4% (below 100% is expected: voided, broken and still-open tails)

**Integrity verdict: PASS**

## Coverage holes to carry into the analysis
DAY5_EXECUTION_PLAN.md A.6, DATA_LOSS_INCIDENTS.md, DATA_QUALITY_FOR_ANALYSIS.md.

## Next
Close VS Code, then start the study from a terminal: see hft_system_decoded/docs/study_final/STUDY_SESSION_START.md

---

## Addendum — written 2026-09-16 18:35 UTC after reading the report

**The one "problem" is cosmetic.** The price-feed sidecar was asked to stop after the recordings were
verified; it exited a little after the script's two-minute wait gave up. It is gone now. No recording
depends on it, and it was stopped only after the copy was verified.

**The stop itself took 24 seconds** (17:52:03 signal → 17:52:27 exit 0), not the 26 minutes the log shows.
The script waited on a "zombie": the wrapper had exited but tmux had not reaped it, and a `kill -0`
liveness check cannot tell the two apart. Reaping it let the script continue. Nothing was touched during
the wait. Lesson for the next stop script: test `/proc/<pid>/status` for state `Z`, not `kill -0`.

**Three row formats across the run — the key-count spread is schema evolution, not corruption.**
Sampled per file (first 300 lines):

| files from | lane W keys | lane C keys | `venue` field | what changed |
|---|---|---|---|---|
| 2026-09-10 01:32 | 65 | 64 | absent (pump.fun only) | the v3-era recorder |
| 2026-09-12 06:55 | 94 / 103 | 93 / 102 | present: pump_curve, pump_curve_custom_quote, launchlab | v4: venues, quote block, `*_q_*` twins |
| 2026-09-13 08:57 → stop | 96 / 105 | 95 / 104 | present | v5: the gates-and-tails deploy (+2 keys) |

The two counts within an era (e.g. 96 and 105) are rows with and without the exit-extension block.
**Tails exist only from 2026-09-13 14:59:44 UTC.** For the analysis: carry the era as a covariate, treat
rows without a `venue` field as `pump_curve` (as `study_v3.py` already does), and never compare a figure
across eras without saying so. This is consistent with `RESUME_STATE.md` ("184k old rows stay readable").

**Eviction counters are 0 / 0**, so no wallet or creator history was truncated during the run: every
wallet figure can be reported without that caveat (plan A.5).

**Coverage.** Final counters: 68h46m up, 24 reconnects, 578 gaps, 2,091 voided triggers, 127,909 dropped
notifications — all of the drops inside 2026-09-14 16:06–18:30 UTC. The rest of the run had gaps but no
drops. See `DATA_LOSS_INCIDENTS.md` and `DATA_QUALITY_FOR_ANALYSIS.md`.

**Verdict stands: Integrity PASS. The archive is complete and read-only.**

**Found after the stop (2026-09-16 ~23:00 UTC):** from ~09-15 06:00 the network carried transaction
version 1, which a version-0 subscriber receives as an empty frame. The recording holds no v1
transaction from then to the stop (~1% of successful pump.fun trades; a third of the target's sells after
09-16 04:33). Details: `docs/study_final/TX_VERSION_1_BLINDNESS.md`. **Integrity verdict unchanged
(the files are whole); coverage verdict amended.**
