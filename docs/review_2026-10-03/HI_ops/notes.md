# HI_ops review notes (server, deploy, configs, operations) — 2026-10-03

## Declared hypotheses (written after a first skim, before deep reading)
H1. The cron guard (deploy/scripts/guard.sh) cannot stop the runs we now plan: it watches the swept trial key and
    writes KILL only into bot/out_live and bot/out_probe, while config.burst.json / config.tiers.json use
    bot/out_burst / bot/out_tiers; SCORER_BASE unset makes it fire on the scorer's lifetime meter.
H2. The runbook (§12, §13) and NEXT_SESSION carry commands that fail against the code (flags, subcommands,
    config edits that validate() refuses, e.g. "the same config with mode.shadow: true").
H3. A config-side money/credit stop does not stop: risk.credits_per_day, the lifetime credit_budget semantics
    across runs, or the shadow/live engine mismatch (config.tiers.json reads engine v2, the live config L1).
H4. The systemd units: a reboot or a crash does something unsafe (a live run restarting, or a crashed live run
    leaving positions with no exit and no alarm); TimeoutStopSec vs the drain + shutdown work.
H5. The isolated-core setup for the new 48-core EPYC is unspecified: hot_core=7 and shreds.core=6 come from the
    old 8-core netcup box; SMT sibling, IRQs, governor not handled; the bot spins on its core.
H6. The credit budgets in the configs do not carry one day of the three-feed shadow (tiers credit_budget 600k
    lifetime against laser + decoded shreds + pre-confirmations).
H7. check-config on the needed live three-tier config would be refused for reasons nobody has listed
    (seed placeholder, empty nonce pool, relay names vs engine landing.relays, etc.).

## H1 guard.sh — HELD
- guard.sh:16 `HOT="SWATm6p…"` = the trial key swept 2026-09-22; :19 kill_all writes KILL only into bot/out_live,
  bot/out_probe; :29 the bot meters read are out_live/out_probe/out_shadow. config.burst.json paths.out_dir =
  bot/out_burst, config.tiers.json bot/out_tiers. KillSwitch reads `<paths.out_dir>/KILL` (main.rs:299,
  metrics.rs:394). => the guard's balance stop and credit stop never reach the planned runs, and the credit sum omits
  the bot entirely. :36 `sudo systemctl stop` from cron needs a NOPASSWD rule (none in deploy/). :41/:45 journalctl
  for a system unit needs hft in systemd-journal/adm (not in any setup step) — otherwise the alarm and unit-down
  notifications never fire. Fixed version: guard.sh in this folder.

## H2 runbook / NEXT_SESSION vs code — HELD (partly; PROJECT_MAP §6 already corrects several)
- All subcommands/flags used in runbook §13 exist (config.rs:40-170: check-config FILE, run, feed-lead --feeds
  --with-list --seconds --dump, shred-probe --seconds --check-blocks --json --capture --replay).
- runbook §12 (3) "a shadow run of the same config with mode.shadow: true" -> validate() HotKeyInShadow
  (config.rs:1309-1312) because hot_keypair_path is set; also NoncePoolInShadow once filled. PROJECT_MAP §6 step 13 says so.
- runbook header/§0-§9 describe the netcup box, hft-vps, the swept hot key SWATm6…, config.live/probe — stale.
- runbook §11 "isolated core — done": done on the OLD box only.
- `hft-bot --init-shadow-seed` named in config.example.json/_comment and config.rs:1588 doc; no such flag.
- Fresh box: bot/out_burst, bot/logs_burst, scorer/logs_v1 are gitignored (absent after clone). hft-leader-regions.service
  ReadWritePaths on two absent dirs -> 226/NAMESPACE; StandardOutput=append:<absent dir>/… -> 209/STDOUT;
  hft-scorer.service StandardOutput=append:scorer/logs_v1/scorer.stdout.log -> 209/STDOUT. PROJECT_MAP step 9 mkdirs
  the bot dirs; step 10 does not mkdir scorer/logs_v1.

## H3 stops that do not stop — HELD
- risk.credits_per_day is dead: decide.rs:285 compares `credits_24h`, set to the constant 0.0 at runtime/mod.rs:1001
  (the only producer; grep shows 5 occurrences, all tests or that literal). The only credit stop is the LIFETIME
  streams.credit_budget (watchdog main.rs:1174).
- config.burst.json -> check-config refuses: relays bloxroute_ny / bloxroute_tokyo / bloxroute_uk are in `relays` but in
  neither the engine's landing.relays nor any burst path (burst.rs:278 relay_names), so validate_relays_with
  (config.rs:1384) returns RelayNotInEngine{bloxroute_ny} — check-config exit 2 and start_run_mode (main.rs:240) refuses.
  No test runs validate_relays_with over the shipped configs (config_tests.rs:349 only parses). Test: tests/.
- Shadow/live engine mismatch: tiers shadow reads engine v2 (no max_trigger_age_ms, priority 0, 4 positions);
  live reads L1 (10 ms age gate live only, build.rs:272). The age gate is skipped in shadow anyway (build.rs:272 `!shadow`).
  Low: the shadow cannot show how many triggers the live 10 ms gate would refuse, except via trigger_age_ms_hist.

## H4 units: reboot / crash / stop — PARTLY HELD
- hft-bot.service: Restart=no, not enabled per runbook, but it carries `[Install] WantedBy=multi-user.target`, so a
  `systemctl enable` (e.g. by analogy with the scorer) makes every reboot start whatever bot/.run.env names, live
  included. Patch: drop [Install] (patches/hft-bot.service.diff).
- A crashed live run is not restarted and nothing exits its positions until the next start (re-armed then). The old
  guard's "unit down" check needs journal access and only fires within 70 s of the failure. Fixed guard check 4 repeats
  every 10 min while a live position is in the book and the unit is down.
- TimeoutStopSec=200 vs drain_s=120 + recorder close: the close gzips the last hour synchronously (recorder.rs:346-347,
  main.rs:963-981, BEFORE finish_writes ~:1000). Measured gzip speed: 2.40 GB in 46 s on the laptop (BUILD_LOG:100-103);
  a full laser hour on the box ~1.85-2.35 GB (37-47k credits/h at 20 credits/MB) -> ~45 s. 120 + 45 < 200: DID NOT HOLD
  (margin ~30 s; measure on the box: the stop's wall time on a full hour).
- hft-scorer.service / hft-leader-regions.service fail on a fresh clone (gitignored dirs; see H2).

## H5 isolated cores on the EPYC — HELD (doc/ops gap)
- Every live config: ops.hot_core 7, require_pinning true; pin_this_thread (main.rs:432-449) proves only that
  sched_setaffinity succeeded; no isolation check (BUILD_LOG 3D left open). Runbook §11 "done" refers to the old box.
- The hot thread spins on its core when pinned (main.rs:958 IdleWait::Spin): on a 2-thread SMT core the sibling (likely
  cpu 55) must be isolated too, else whatever lands there shares the core.
- Relay workers (relay/mod.rs:486-493 new_multi_thread worker_threads, no affinity) cannot be pinned by config; NEXT_SESSION
  step 4(6) "relay workers pinned off the hot path's isolated core" has no knob — a unit CPUAffinity can place them.
- streams.shreds.core = 6 (config.tiers.json) is not isolated by any written step.
- New-box section written: patches/VPS_RUNBOOK_new_box_section.md.

## H6 credit budgets — HELD
Inputs: LaserStream backbone 37-47k credits/h [doc: NEXT_SESSION 2026-10-01 plan; runbook §3 trial ~47k/h];
decoded shreds 143-1,035 credits/min measured on the laptop (out_tiers_smoke run_1..run_8 meters; 143-299/min on the
last two runs, which carry the five-program exclusion) = 0.21-1.49 M/day [measured]; pre-confirmations with the
signer+marker filter: 5-9k/h [design estimate, DECISIONS 91(p)], 0.12-0.22 M/day; trial unfiltered 13-19 msg/s
= 470-680k/h [measured, DECISIONS 70]; RPC: getSlotLeaders 30 s + ALT refresh 30 s = 5,760/day; scorer pump-only ~46k/h
= 1.1 M/day [doc runbook §3], price sidecar 1.5k/h = 36k/day.
Per day, the live three-tier bot: laser 0.89-1.13 M + preproc 0.21-0.43 M (with exclusion; 1.49 M without) +
preconf 0.12-0.22 M + rpc 0.006 M = 1.2-1.8 M/day (up to 2.9 M if the exclusion stops matching the spam).
Plan: Pro window 48 h, cap 3 M, budget 2.1 M (LaserStream 1.8 M + preconf 0.2 M for 12 h + 0.1 M probes) —
the decoded-shred feed is missing from that budget (+0.41-0.86 M over 48 h; +3.0 M at the laptop's worst rate).
48 h of the three-tier bot = 2.4-3.6 M > the 3 M cap at the upper half. config.tiers.json credit_budget 600k is
LIFETIME per out_dir (main.rs:547-553): one 4 h window ~ 200-300k; the second window in bot/out_tiers stops part-way.
feed-lead meters into its own CreditMeter (tools.rs:329) that is never saved: invisible to every budget and the guard.
risk.credits_per_day never acts (runtime/mod.rs:1001 credits_24h: 0.0).

## H7 check-config on the live three-tier config — predicted
config.live_tiers.json (this folder), live build: 1) FATAL LiveKeysIncomplete (nonce_pool empty — kept empty because
config_tests.rs:369 asserts every shipped config's pool is empty); 2) after the pool: FATAL ShadowSeedInvalid
(placeholder); 3) then: relays ⊆ engine + burst (python replica: 0 refused, the three unused bloXroute relays removed),
burst resolve live (all Jito relays carry bundle_endpoint; Sender carries min_tip_swqos/min_priority; tips >= minimums).
At `run` (not check-config): NODE1_API_KEY, NOZOMI_API_KEY, BLOXROUTE_AUTH_HEADER required by name (relay/wire.rs:142-145),
hot key file 0600, >= 2 initialised nonce accounts on chain, the follow list, the engine keys_missing empty.
Same check on today's config.burst.json: refused on relays.bloxroute_ny (test in tests/).

## Q5 retire (propose; do not delete) — move to bot/archive/
Configs of the trial: config.feeds.json, config.live.json, config.live_preconf.json, config.probe.json,
config.probe_L2.json, config.probe_preconf.json, config.preconf_ab.json. Keep: config.live_tiers.json (new),
config.tiers.json, config.burst.json (until live_tiers replaces it; then retire too), config.json, config.example.json,
config.replay.json (old replays only). Engines of the trial only: FINAL_MATH_ENGINE_L1_guard.json (live_preconf,
probe_preconf), FINAL_MATH_ENGINE_L1_probe.json (probe), FINAL_MATH_ENGINE_L2_probe.json (probe_L2);
FINAL_MATH_ENGINE_L2.json is referenced by no config (the pre-declared higher-priority rung: keep as an option).
NOTE: config_tests.rs:358 asserts `names.len() >= 11` shipped configs — moving seven out breaks that test; change it
to the list that stays. guard.sh (old), watch_live.sh's examples and runbook §6-§8a name the retired configs/folders.

## Q7 runbook §13 + NEXT_SESSION walked against the code — steps that fail as written
1. §13 A `check-config bot/config.tiers.json`: FATAL keys.shadow_seed (placeholder; §13 has no seed step).
2. §13 A `feed-lead --with-list` and the shadow run: need scorer/out_v1/follow_list.json — absent on a fresh box until
   the scorer has produced a list; LaserStream and pre-confirmations need the Professional key.
3. §13 A `systemctl start hft-bot`: the unit's ReadOnlyPaths=/home/hft/.config/hft/keys must exist even in shadow.
4. §12 (2) `check-config bot/config.burst.json`: FATAL LiveKeysIncomplete, then shadow_seed, then relays.bloxroute_ny.
5. §12 (3) "same config with mode.shadow: true": FATAL HotKeyInShadow.
6. §12 (1) leader-regions service on a fresh box: 226/NAMESPACE / 209/STDOUT until bot/out_burst, bot/logs_burst exist.
7. §11 isolated core "done": the old box; nothing on the new one. §13 B.6 shreds.core 6 not isolated.
8. NEXT_SESSION step 4: the per-lane v1 probe, the warm pools (1), Jito's cold cost (2), bloXroute spellings (3),
   Nozomi 429s (5), relay_threads spread (6) — no command produces them: no stale-nonce tool exists (grep), and a
   shadow run installs no LiveSender (main.rs:353 `if !cfg.mode.shadow`), so relay_log (wire/ping stamps) is empty.
   Workaround with no SOL but needing hot key + nonces: a live config started with KILL already in its out_dir opens
   and warms every lane (pings logged) and buys nothing.
9. NEXT_SESSION step 4(6) "relay workers pinned off the isolated core": no config key (relay/mod.rs:486-493).
10. NEXT_SESSION step 5 "the most-contested third": the scorer emits no contention_tercile (grep scorer/src: none) and
    the bot has no filter on it — the live run would trade every lead; the 24% / 13% lines were declared on the third.
11. "Found 2026-10-02" #4: the old guard cannot KILL bot/out_burst at all (not "within a minute"); fixed guard here.
12. hft-scorer.service on a fresh clone: 209/STDOUT (scorer/logs_v1 absent); PROJECT_MAP §6 step 10 has no mkdir.
