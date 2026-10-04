# Fix batch 4 — the send path and operations (2026-10-04)

Findings: `docs/review_2026-10-03/E_relays/` (E-03, E-09), `J_console/` (J2, J4), `HI_ops/` (HI-8), `B_hotpath/` (B2;
`patches/P4_in_box_us_hist.diff`), `G_scorer/` (G5, the bot half; `patches/creator_consistency_both_sides.diff`,
`tests/bot_decide_inconsistent_creator.rs`). Prompt: `fixes/batch4_prompt.md`. Batches 1, 2, 3a and 3b had landed
(`fixes/batch1_book.md`, `batch2_money.md`, `batch3a_streams.md`, `batch3b_padre_outcome.md`); their code was read and
kept. Method per item: the test first, run on the unchanged behaviour to see it fail, then the fix, then the pass. Every
compile: `nice -n 10 cargo … --jobs 2`, one at a time, on the laptop (no box reachable). No network, no keys, nothing
committed.

## Progress

- started: read the prompt, the four batch logs, E's / J's / HI's / B's / G's findings, notes, patches and tests, and
  the code paths (`burst.rs`, `leader_map.rs`, `landing.rs`, `runtime/build.rs`, `runtime/mod.rs`, `runtime/live.rs`
  RECLAIM / SWEEP sends, `relay/wire.rs` lanes, `config.rs`, `config_tests.rs`, `decide.rs`, `main.rs`, `lib.rs`,
  `build.rs`, the shipped configs and their engines' tips / priorities / minimums, `deploy/VPS_RUNBOOK.md` §A.2,
  `deploy/systemd/hft-bot.service`).
- design notes before the tests:
  - item 1: the check is ONE function over every send kind (`burst::check_send_minimums`: the burst's BUY paths with
    the leader's regional lanes, or one BUY per engine relay without the burst; the SELL copies; the tipless RECLAIM and
    SWEEP on `landing.service_relay`), returning one line per kind and relay under a minimum. A config that sends is
    refused on the first at start and `check-config` ends FATAL on it; a shadow config's lines are warnings (the lead's
    note: the shadow configs on engine v2 carry a zero priority by design and are never sent). The rule for RECLAIM /
    SWEEP is "the service relay must be a plain lane": tip 0 and priority 0 are legal exactly where the relay declares
    no minimum above 0 and is not a tip relay (DECISIONS 67(c)).
  - item 2: the age is judged on the RECORD clock, not the wall clock — the stamp of the `getSlotLeaders` reply that
    rebuilds the slot → region join (every `landing.slot_leaders_refresh_s`), so a replay judges the map as the run did;
    `ingest` is not touched (the map's own record carries no clock into the runtime).
  - items 3 + 4: a library module `src/cores.rs` (the lock, the two sysfs readers, the start-up rule
    `claim_hot_core`), so the rule is unit-tested with the lock directory and the sysfs directory named by the test;
    `main.rs` only calls it. The lock and the isolation check run BEFORE anything is created (today the pin is the last
    step before the loop: a refusal there came after the start-up reads, the recorders and, live, the relay lanes).
  - item 5: `BOT_VERSION` itself becomes the full string, so every place that already prints or records it
    (`--version`, the usage line, `check-config`, the frame headers, the metrics `Hello`) carries the commit with no
    call-site change; the build script's rules live in `bot/build_version.rs`, included by `build.rs` and mounted as a
    test module by `lib.rs` (a build script cannot be unit-tested otherwise).
  - item 6: the `ShadowSender` keeps a bounded tail (the newest 512 records) instead of being drained by the runtime —
    fourteen places in `runtime/tests.rs` read the last sends back through `rt.sender`, and a bound fixes the growth
    without changing what they see.
- tests written first (15), against the unchanged behaviour. Hooks the tests needed were added INERT first (today's
  behaviour exactly, batch 2's method): `burst::check_send_minimums` (returns nothing) and `Config::send_minimum_violations`;
  `LeaderMap::age_s` / `is_stale` (unknown / never), the counter `leader_map_stale` (never written);
  `src/cores.rs` with empty bodies (`parse_cpu_list` → nothing, `CoreIsolation::read` → unknown, `CoreLock::acquire_in`
  → always granted, `claim_hot_core` → pin whenever a core is named); `GIT_COMMIT` / `BUILD_FEATURES` (empty) beside
  the old `BOT_VERSION`; the two histogram maps (never written), `timing::in_box_bucket` (empty), `ShadowSender::KEEP`
  / `sent_total` (unbounded). Run: `nice -n 10 cargo test --features laserstream,live --jobs 2 --no-fail-fast --lib --
  <the names>` (log `bot/logs/batch4_send_ops_prefix_20261004.log`, 18 s compile) → **14 failed, each on its intended
  assertion; 1 passed** (the build script's wording rule, new pure code with no "before"):

| test | item | failure seen before the fix |
|---|---|---|
| `burst::every_send_kind_is_checked_against_its_relays_minimums` (E's, widened) | 1 | engine v2's zero sell priority on Sender: `[]` (nothing said) |
| `config::shipped_configs_meet_the_relay_minimums_on_every_send_kind` | 1 | "config.feeds.json: the zero sell priority on Sender must be said: []" |
| `leader_map::a_map_knows_its_age_and_is_stale_past_48_hours` | 2 | age `None`, expected `Some(0)` |
| `runtime::review_e09_a_leader_map_older_than_48_hours_is_treated_as_absent` | 2 | "a map older than 48 h places no leader": `Some(Tyo)` |
| `cores::two_bots_never_hold_one_core` | 3 | "a second bot on core 7" was GRANTED the lock |
| `cores::the_hot_core_is_claimed_before_the_thread_pins` | 3 + 4 | the live bot holds no lock |
| `cores::the_kernels_cpu_list_parses` | 4 | `Ok([])` for `"7,55"` |
| `cores::a_cores_isolation_and_its_sibling_are_read_from_sysfs` | 4 | `(None, None, [])`, expected `(Some(true), Some([55]), [])` |
| `version_tests::the_version_names_the_commit_and_the_features` | 5 | the commit is `""` |
| `config::the_cli_version_carries_the_commit_and_the_features` | 5 | `"hft-bot 0.1.0\n"` |
| `landing::the_shadow_sender_keeps_a_bounded_tail` | 6 | 2,051 records held, bound 512 |
| `runtime::review_b2_the_in_box_buckets_are_50_microseconds_wide` | 6 | `""` for 0 ns |
| `runtime::review_b2_every_buy_is_timed_in_box_and_the_shadow_sender_is_bounded` | 6 | "one count per BUY: {}" |
| `decide::an_inconsistent_creator_does_not_act` (G's, widened) | 7 | `Act(…)` for a `good` creator with `consistent: false` |
- fixes written; `nice -n 10 cargo test --features laserstream,live --jobs 2 --no-fail-fast --lib --bin hft-bot -- <the
  names> leader plan_resolves burst_ shadow_sender the_first_batch the_millisecond_gate` → the 15 pass with the existing
  tests of the code they touch (33 passed, 0 failed; `bot/logs/batch4_send_ops_after_20261004.log`). One correction on
  the way: the first form of the check compared `min_priority_fee_lamports` on any relay that declares it; the key is
  Helius Sender's (as `BurstPlan::resolve` reads it), so the priority floor is read on a Sender relay only.

## The fixes (lines as of the end of the batch)

**Item 1 — E-03, the relay minimums for every send kind (medium) — fixed.**
- `burst.rs:575` `check_send_minimums(&SendFees, &relays, live) -> Vec<String>`: one line per send kind and relay
  under a minimum, each naming both. BUY with the burst: every path through `path_floor` (`:514` — the block
  `BurstPlan::resolve` used to carry inline; `resolve` calls it at `:362`, its error texts unchanged), and a leader
  path also against every regional `helius_sender_<region>` relay the config declares (its copy goes there with the
  path's own tip and priority; `resolve` checked those lanes' protocol and tip accounts, never their minimums). BUY
  without the burst: one copy per engine relay at `tips.buy` and the buy rung. SELL: one copy per engine relay at
  `Tips::for_copy` (`jito_sell` on a Jito relay) and the sell rung; `min_tip_lamports` on every engine relay,
  `min_priority_fee_lamports` on a Helius Sender relay (the key is Sender's, as `resolve` reads it). RECLAIM and SWEEP:
  tip 0 and priority 0 on `landing.service_relay` — legal where that relay declares no minimum above 0 and is not a tip
  relay (`is_tip_relay` `:551`: QUIC, or the Sender / Jito / Nozomi / bloXroute name families, the rule `relay/wire.rs`
  builds a relay's own lane by); otherwise one line per kind saying the service relay must be a plain RPC lane
  (DECISIONS 67(c) stays legal on `helius_rpc`, `min_tip_lamports: 0`). `live` = the config sends: a minimum it does not
  declare, or a relay it lacks, is a line too; a shadow config is judged on what it declares.
- `config.rs:1489` `Config::send_minimum_violations(&engine.landing)` (the glue: the burst table only when
  `landing.burst_buys`) and `:1503` `send_minimums_at_start`: a config that sends → `Err("send minimums: <first line>
  (and N more…)")`; a shadow config → the lines back as warnings.
- `main.rs:263` (`start_run_mode`, after the burst is resolved): a LIVE run is refused; a shadow run prints one
  `WARN send minimums (shadow: nothing is sent): …` per line (the lead's note: the shadow configs on engine v2 carry a
  zero priority by design). `check-config` (`main.rs:1945`): a config that sends → `FATAL send minimums: …` per line, exit
  2; a shadow config → `WARN send minimums (a shadow config: …)` per line; nothing under a minimum → one line naming
  what was checked.
- Tests: `burst::every_send_kind_is_checked_against_its_relays_minimums` (E's test, widened: L1 with and without the
  burst passes; v2's zero rung names BUY and SELL on Sender, with the burst only the SELL; node1 at the page's 0.002
  SOL floor names the SELL and the burst's node1 path; a Jito sell is read at `jito_sell`; the leader's regional lane;
  the service sends on a Sender or node1 relay; undeclared minimums live against shadow; a missing relay),
  `config::shipped_configs_meet_the_relay_minimums_on_every_send_kind` (every shipped config that SENDS passes; every
  shadow config on engine v2 that declares Sender's minimum is told about the sell; the start-up rule on
  `config.live_tiers.json` with its own engine, with engine v2, and with the service relay on Sender).
- Measured on the shipped files (the test, and `check-config` by hand below): the seven configs that send
  (`config.burst`, `live`, `live_preconf`, `live_tiers`, `probe`, `probe_L2`, `probe_preconf`) are at or above every
  declared minimum — sell tips 1,000,000 / 110,000 (Jito) against 1,000,000 / 1,000 / 1,000,000, sell priority 500,000
  against Sender's 5,000; the four shadow configs on engine v2 (`config.json`, `tiers`, `feeds`, `preconf_ab`) are warned
  twice each (BUY and SELL on `helius_sender_fra`, priority 0 < 5,000).

**Item 2 — E-09, the leader map's age (low) — fixed.**
- `leader_map.rs:160-181`: `LeaderMap::generated_unix_ns` (the stamp `leader_regions.py` writes, through
  `list::unix_ns_of_rfc3339`), `age_s(now)` (0 while the clock is behind the stamp, `None` when it does not parse),
  `is_stale(now)`, `LEADER_MAP_MAX_AGE_S` = 48 h (one missed daily run of `hft-leader-regions.service` is tolerated, two
  are not).
- `runtime/mod.rs:798` `rebuild_slot_regions`: a map older than 48 h is treated as ABSENT — `slot_regions` is emptied, so
  `leader_region_for` is `None` and `burst_targets` falls back exactly as for a leader the map does not place (counted
  `leader_region_fallback` per intent, as before). Each window left unjoined is counted (`leader_map_stale`, new, in
  `run_summary.json`) and ONE level-3 alarm `leader_map_stale` is raised per map. The clock is the record clock of the
  `getSlotLeaders` reply (`on_slot_leaders(…, unix_ns)` `:772`, every `landing.slot_leaders_refresh_s`), so a map goes
  stale DURING a run and a replay judges it as the run did; a rewritten map (`on_leader_regions` `:757`) is joined at
  once on the clock in hand. A map whose stamp does not parse ages from the first window it was joined with (the
  follow list's rule for a list without a stamp, review G1). `ingest` untouched.
- `main.rs:943-952`: the start-up line carries the age, and a map already past 48 h is a loud `WARNING` (the record is
  still fed: the runtime judges). `check-config` (`tools.rs:497` `check_leader_map`): the path, the identities, the age,
  the bound, `WARN` when stale or unreadable.
- Tests: `leader_map::a_map_knows_its_age_and_is_stale_past_48_hours`,
  `runtime::review_e09_a_leader_map_older_than_48_hours_is_treated_as_absent` (in use at 47 h; absent at 48 h + 1 s with
  one count and one alarm; an acted trigger's leader copy falls back; the next window counts again and raises nothing; a
  rewritten map is used at once and the leader copy goes to the leader's region). The existing
  `the_leader_copy_follows_the_slot_leader_window_joined_with_the_map` passes unchanged.

**Item 3 — J2, two bots never pin one core (medium) — fixed.** New module `src/cores.rs` (535 lines with its tests).
- `CoreLock` (`cores.rs:184`): an advisory `flock(LOCK_EX | LOCK_NB)` on `/dev/shm/hft-bot-core-<n>.lock`
  (`CORE_LOCK_DIR`; a tmpfs every process of the machine shares — the unit's `PrivateTmp=` hides `/tmp`, not it —
  emptied by a reboot), held by the open descriptor for the life of the process (the kernel drops it however the
  process ends; the file stays). The holder writes `{"pid", "out_dir", "core", "since_unix_ns"}` into it, so the
  process that is refused names the other run's `out_dir` (`CoreLockError::Held`, `CoreHolder`). The file is created
  0666 before the umask; when it is another user's and cannot be opened for writing (a sticky directory under
  `fs.protected_regular`), a read-only descriptor still carries the lock — only the record is then not rewritten.
  `CoreLock::holder_in` (`:259`) probes without taking (a shared lock released at once): `check-config`'s line.
- `claim_hot_core` (`cores.rs:343`), called by `main.rs:528` right after the out_dir lock and BEFORE anything is created
  (no key read, no stream, no credit): `ops.hot_core < 0` → nothing; the lock held by another bot → with
  `ops.require_pinning` the start is refused (`ops.require_pinning: ops.hot_core — core 7 is already taken by another
  hft-bot (pid …, out_dir …; lock …): two bots must never pin one core — give this run another core, or -1 for no
  pinning`), without it the run starts UNPINNED with that text as a warning (`HotCore.pin = false` → `main.rs:1048`
  never calls `sched_setaffinity`, and the merge loop yields instead of spinning). The guard lives until `record`
  returns.
- Also under the same lock: `streams.shreds.core` when the raw shred feed is on (`main.rs:544`; held by another bot →
  refused). And a required pin to a core the machine does not have is refused here too (`tools.rs:478`
  `core_is_online`; it used to be found at the pin, after the streams were up).
- Tests: `cores::two_bots_never_hold_one_core` (two locks in one process — `flock` belongs to the open file
  description, so a second open is refused exactly as another process's is: refused at once with the holder's `out_dir`
  and pid; another core free; released with the first holder; the record rewritten by the next; a lock directory that
  is absent is an error, not a pass), `cores::the_hot_core_is_claimed_before_the_thread_pins` (below).

**Item 4 — HI-8, the isolation of `ops.hot_core` (medium) — fixed.**
- `cores.rs:38` `parse_cpu_list` (the kernel's cpulist format: `7,55`, `6-7`, `0-3,8-11`, an empty line = none; sorted,
  each CPU once; anything else an error — a backwards range, a stride, a number past 65,535), `CoreIsolation::read(dir,
  core)` (`:93`: `<dir>/isolated` and `<dir>/cpu<n>/topology/thread_siblings_list`; `dir` is `SYSFS_CPU` =
  `/sys/devices/system/cpu` on the box and the test's own folder in a test — nothing depends on the machine),
  `siblings_not_isolated`, `summary` (`check-config`'s and the start-up line).
- `isolation_rule` (`cores.rs:307`), the second half of `claim_hot_core`: a LIVE run with `ops.require_pinning` on a
  core the kernel does not isolate — or whose state cannot be read — is refused, the message saying how to isolate it
  (`isolcpus=managed_irq,domain,<core>,<sibling> nohz_full=… rcu_nocbs=…`, reboot, `cat …/isolated`,
  `deploy/VPS_RUNBOOK.md §A.2`); a shadow run, or a run that does not require its pin, is warned; a sibling hardware
  thread that is not isolated is a warning in every case. A refusal drops the core's lock with it.
- `check-config` (`tools.rs:515` `check_hot_core`): `hot core: core 7: isolated (kernel isolated list: 7,55); SMT
  sibling 55: isolated; lock free`, then what a run of this config does on THIS machine (`WARN a run of this config
  REFUSES to start …` / the warnings / the holder). Machine state is a WARN there, never an exit code — as the brake
  files and the stale list are.
- Tests: `cores::the_kernels_cpu_list_parses`, `cores::a_cores_isolation_and_its_sibling_are_read_from_sysfs` (both
  isolated; the sibling left to the scheduler; a range; nothing isolated; files absent or unparseable → unknown, the
  file named), `cores::the_hot_core_is_claimed_before_the_thread_pins` (no pinning asked; the live bot on an isolated
  pair; the shadow twin beside it refused by name; a companion without `require_pinning` unpinned with a warning; a
  live run on a core that is not isolated refused with the remedy and the core left free; the list unreadable → the
  same refusal; a shadow run warned twice and pinned; a live run without `require_pinning` warned; the core isolated
  and its sibling not → starts, told about the sibling), `tools::the_core_check_and_the_leader_map_age_text`.

**Item 5 — J4, the commit in the version string (medium) — fixed.**
- `bot/build_version.rs` (new, 66 lines, std only; `build.rs` includes it, `lib.rs:92` mounts it as a test module):
  `git_commit` = `git -C <crate> rev-parse --short=12 HEAD` (a FIXED length, so the laptop's and the box's strings are
  comparable) plus `-dirty` when `git status --porcelain --untracked-files=normal -- src build.rs build_version.rs
  Cargo.toml Cargo.lock` prints anything — the files the binary is compiled from, untracked ones included; a doc or a
  config elsewhere in the tree does not mark a binary dirty — or when the status could not be read; `unknown` when
  there is no git or no repository. `GIT_OPTIONAL_LOCKS=0`: the build never rewrites the index. Read-only git only.
- `build.rs`: emits `HFT_GIT_COMMIT` and `HFT_BUILD_FEATURES` (`default` | `laserstream` | `live` |
  `laserstream,live`, from `CARGO_FEATURE_*`), and re-runs when those files change or HEAD moves (`<git dir>/HEAD` and
  its reflog; it used to re-run on `Cargo.toml` alone — the commit would have gone stale).
- `lib.rs:60-77`: `PKG_VERSION`, `GIT_COMMIT`, `BUILD_FEATURES`, and `BOT_VERSION` = `0.1.0 (commit bb6e7cb5fd31-dirty,
  features laserstream,live)` — so `hft-bot --version` (clap), the usage line, `check-config`'s last line, every frame
  file's header and the metrics `Hello` (`bot_version`) carry it with no call-site change; and a first line at the
  start of `run` / `record` / `replay` (`main.rs:515`, `:1768`).
- Tests: `version_tests::the_version_names_the_commit_and_the_features` (twelve hex + optional `-dirty`, or `unknown`;
  the features of the very test binary — it runs in all three builds), `version_tests::the_commit_is_worded_by_one_rule_and_unknown_without_git`
  (the wording rule; a git program that does not exist → `unknown`; a folder outside any work tree),
  `config::the_cli_version_carries_the_commit_and_the_features` (clap's rendered `--version`).

**Item 6 — B2, the in-box path in microseconds and the shadow sender (medium) — fixed.**
- `runtime/mod.rs:183-184` `RuntimeCounters.in_box_first_us_hist` / `in_box_last_us_hist`; `runtime/timing.rs` (new, 54
  lines; `age_bucket` moved there from `build.rs`, which is 894 lines): `in_box_bucket(ns)` — 50 µs steps under 5 ms
  (`000300-000350us`), then `005000-010000us`, `010000-050000us`, `050000+us`, keys that sort by their lower edge — and
  `Runtime::note_in_box`. `runtime/build.rs:346`: every BUY, shadow and live, adds one count to each: FIRST = the first
  batch's hand-off stamp − the trigger's receive stamp (the stamp every copy of the first batch carries, so the live
  relay log and the histogram agree); LAST = a clock read when the last batch's hand-off returned (`:319`, `:335` —
  every copy of the intent is with the sender; with one batch, after that batch) − the receive stamp. Deviation from
  P4 (it read each batch's stamp BEFORE its hand-off, so `b2` left out the second batch's 28 hand-offs): the last
  figure is taken after the last copy left. Recorded after the last hand-off, so no copy waits for it; in the counters
  only (`run_summary.json` → `runtime`), on no row.
- `landing.rs:82-150` `ShadowSender`: a ring of the newest `KEEP` = 512 records (`VecDeque`, the oldest dropped) and
  `sent_total()`; `drain` still returns the kept records in send order. The runtime does not drain it: fourteen places
  in `runtime/tests.rs` read the last sends back through `rt.sender`, and the bound fixes the growth (35 records an
  intent, for ever) without changing what they see.
- Tests: `landing::the_shadow_sender_keeps_a_bounded_tail`, `runtime::review_b2_the_in_box_buckets_are_50_microseconds_wide`,
  `runtime::review_b2_every_buy_is_timed_in_box_and_the_shadow_sender_is_bounded` (20 BUYs of a 35-path burst in two
  batches: 20 counts in each histogram, first ≤ last, 700 copies counted and at most 512 held, the newest kept, no
  timing field in `decisions_*.jsonl` or `intents_*.jsonl`, both maps in the serialised counters).

**Item 7 — G5, the bot side: lane C reads the consistency flag (medium) — fixed.** `decide.rs:339`
`engine_class_of(Lane::C, "good" | "strong", Some(false))` → `None` → `Skip(ClassUnmapped)` (the reason a `neutral`
wallet without the flag gets: the entry maps to no engine row; a new reason would have added a wire name for a case the
scorer no longer lists); `Some(true)` and `None` (a list written before the flag) keep `good`; `neutral` → `mid` and
lane W untouched (the patch's form). Test `decide::an_inconsistent_creator_does_not_act` (G's, widened to both
classes, the three flag values, the `mid` row and lane W). On the list in hand (`scorer/out_v1/follow_list.json`,
2026-09-21T15:28:15Z) all 101 listed creators carry `consistent: true` [measured], so no decision on it changes: this
is the bot's backstop behind the scorer's own gate.

## Hand checks (the real binary; `bot/logs/batch4_send_ops_handchecks_20261004.log`)

Scratch copies of the shipped configs (a dummy shadow seed; for the live ones a dummy hot-key PATH and two dummy nonce
pubkeys; scratch output folders), `HELIUS_API_KEY` set to a dummy so no `.env` is opened; no key file is read and no
network is reached (each refusal is before the key and the streams). The laptop has 6 cores, none isolated.

- `hft-bot --version` → `hft-bot 0.1.0 (commit bb6e7cb5fd31-dirty, features laserstream,live)`.
- `check-config` of `config.live_tiers.json` (filled): `send minimums: no send kind is under a published minimum the
  config declares (BUY as the burst's paths, SELL on ["helius_sender_fra", "jito_fra", "node1_fra"], the tipless RECLAIM
  / SWEEP on helius_rpc)`; `WARN leader map bot/out_burst/leader_regions.json: No such file …`; `hot core: core 7: NOT
  isolated (kernel isolated list: empty); SMT sibling unknown […]; lock free`; `WARN ops.hot_core — core 7 is not on
  this machine (6 online): a run of this config REFUSES to start here`; exit 0, last line `… bot 0.1.0 (commit
  bb6e7cb5fd31-dirty, features laserstream,live) build …`.
- the same file on engine v2 → `FATAL send minimums: SELL on helius_sender_fra: priority 0 lamports
  (landing.priority_fee_lamports.sell) is under relays.helius_sender_fra.min_priority_fee_lamports 5000 — Helius Sender
  refuses a copy without both a tip and a priority fee`, exit 2; with `landing.service_relay = helius_sender_fra` →
  `FATAL send minimums: RECLAIM on helius_sender_fra (landing.service_relay): … the service relay must be a plain RPC
  lane` and the same for SWEEP, exit 2.
- `check-config` of `config.tiers.json` (shadow, engine v2): two `WARN send minimums (a shadow config: nothing of it is
  sent; …)` lines (BUY and SELL on `helius_sender_fra`), exit 0. `config.shadow_live_tiers.json`: none.
- `run` of the live file with `ops.hot_core = 3` (a core the laptop has): `FATAL ops.require_pinning: ops.hot_core 3
  is not an isolated core (the kernel's isolated list is empty): … (deploy/VPS_RUNBOOK.md §A.2)`, exit 2; with core 7:
  `FATAL ops.require_pinning: ops.hot_core — core 7 is not on this machine (6 online)`, exit 2.
- `run` of the shadow twin while another process holds `/dev/shm/hft-bot-core-3.lock`: `FATAL ops.require_pinning:
  ops.hot_core — core 3 is already taken by another hft-bot (pid …, out_dir bot/out_live_tiers; lock
  /dev/shm/hft-bot-core-3.lock): two bots must never pin one core — give this run another core, or -1 for no pinning`,
  exit 2; `check-config` meanwhile: `… lock HELD by another hft-bot (pid …, out_dir bot/out_live_tiers)`; once the holder
  ended: `lock free`. The test lock files were removed from `/dev/shm` afterwards.

## The replay check

`bot/target/debug/hft-bot --config <batch 3b's scratch>/config.tiers.replay.json replay --pace fast --out
<scratch>/batch4/final_N bot/out_tiers_smoke/run_N/frames/*.hftf.gz` (the final `laserstream,live` binary; no `.env`,
no socket), against batch 3b's own final replays: **run_7 — triggers 17,547 / decisions 55 / intents 15 / paper
positions 14 rows, every file byte-identical; run_8 — 1,906 / 77 / 36 / 36, byte-identical.** The runtime counters
differ only in the three new keys (`in_box_first_us_hist` and `in_box_last_us_hist` hold 7 and 18 counts, all in
`000000-000050us` — a replay's clock is unrelated to the recorded stamps, as for `trigger_age_ms_hist`;
`leader_map_stale` 0), the ingest counters only in `max_rss_kb`.

## Not changed / left open

- **The shadow twin cannot run BESIDE the live bot on one box as it stands.** `config.shadow_live_tiers.json` carries the
  live file's `ops` (`hot_core` 7, `require_pinning` true — the twin test pins every key but mode, keys and paths), so a
  companion started on it while the live bot runs is now refused by name (that is J2's fix). The console's companion
  arm needs a decision: (a) the companion on `hot_core = -1` / `require_pinning = false` — it starts, yields instead of
  spinning, and its in-box timings are not the live bot's; or (b) a second isolated core pair for it — the twin test
  must then exempt `ops.hot_core`, and the runbook isolates four hardware threads, not two.
- **On the new box, before §A.2 is done, every LIVE start of the shipped live configs is refused** (hot core 7 not
  isolated); a shadow run starts with two warnings. `check-config` says which it will be. [pending: the box] that the
  runbook's kernel line (`isolcpus=managed_irq,domain,7,55`) makes `/sys/devices/system/cpu/isolated` print `7,55`, and
  that `/dev/shm/hft-bot-core-7.lock` is written under the unit (`ProtectSystem=strict`, `PrivateTmp=true` — `/dev`
  stays writable under `strict`; not run here).
- The measurement tools (`shred-probe`, `feed-lead`) take no core lock; a probe pinned to `streams.shreds.core` beside
  a run is not refused.
- The 48 h bound of the leader map is a constant (`LEADER_MAP_MAX_AGE_S`), not a config key — an operational bound, not
  a money rule; a key would need `RuntimeCfg` to carry it.
- A replay of an OLD burst recording whose leader map was more than 48 h old at the time now sends its leader copies
  to the fallback lane where the run used the map (by design; none of the laptop's recordings carries a leader map).
- E-03 reads the minimums the CONFIG declares. node1's page says 0.002 SOL where the config carries 1,000,000 (E-04,
  the user's): at 2,000,000 the live configs would be refused on the 1,000,000 sell tip and on the burst's five node1
  paths at 1,100,000 — the test shows both lines.
- A build without git, or from a checkout git refuses to read (another user's: "dubious ownership"), says `commit
  unknown`; the console's check 2 is then "not passed", which is the intent. The check itself: the commit of
  `hft-bot --version` equals `git rev-parse --short=12 HEAD` and carries no `-dirty`.
- `accepts_v1` per lane (E-07), the Jito lanes' warm-up (E-08) and the comment at `relay/mod.rs:452` (E-10) are not in
  this batch's items; `relay/` is untouched.
- Docs (the docs batch; none edited here): `bot/SPEC.md` (§9.5 / §9.6: the core lock and the isolation check in the
  start-up order, the version string, `check-config`'s new lines; §13: `leader_map_stale`, the two histograms),
  `docs/TUI_SPEC.md` (check 2's "to add" is done — compare `--version`'s commit; the Before screen's box check can
  read `check-config`'s hot-core line; the alarm list: `leader_map_stale`, level 3), `docs/HOW_IT_WORKS.md`,
  `docs/PROJECT_MAP.md` (new files `src/cores.rs`, `src/burst_tests.rs`, `src/runtime/timing.rs`, `build_version.rs`),
  `docs/RELAY_FACTS.md` (its E-03 line now holds), `docs/DECISIONS.md` (routine decisions taken here: the 48 h bound on
  the record clock; the lock under `/dev/shm`; `-dirty` judged on the binary's own sources; `ClassUnmapped` for an
  inconsistent creator; minimum violations are FATAL in `check-config` for a config that sends and warnings for a
  shadow one).

## After the fixes

- No existing test was changed. `burst.rs`'s tests moved to `src/burst_tests.rs` (the file was 1,084 lines with the new
  code and tests; 765 now — the pattern of `drift_tests.rs`), unchanged but for the indentation. `check-config`'s two
  machine-state prints and the two helpers they share with the start-up path live in `tools.rs` (the prompt's file for
  `check-config` printing), `main.rs` calls them.
- The final runs, one after another (logs `bot/logs/batch4_send_ops_*_20261004.log`; the pre-fix run `…_prefix_…`):

| run | after batch 3b | after batch 4 |
|---|---|---|
| `cargo test --features laserstream,live --jobs 2` | 527 passed / 0 failed | **543 / 0** |
| `cargo test --features laserstream --jobs 2` | 503 / 0 | **519 / 0** |
| `cargo test --jobs 2` | 493 / 0 | **509 / 0** |
| `cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings` | clean | **clean** |
| `cargo clippy --all-targets --jobs 2 -- -D warnings` | clean | **clean** |

  +16 in each: the 15 tests written first (`burst` 1, `config` 2, `leader_map` 1, `runtime` 3, `cores` 4, `version_tests`
  2, `landing` 1, `decide` 1) and `tools::the_core_check_and_the_leader_map_age_text` (the binary's own test target).
- Files: `bot/src/burst.rs`, `src/burst_tests.rs` (new: the moved tests + E-03's), `src/config.rs` (two methods),
  `src/config_tests.rs`, `src/leader_map.rs`, `src/cores.rs` (new), `src/landing.rs` (`ShadowSender` only),
  `src/landing_tests.rs`, `src/runtime/build.rs`, `src/runtime/mod.rs` (the counters, the leader map's age, `mod
  timing`), `src/runtime/timing.rs` (new), `src/runtime/tests.rs`, `src/decide.rs`, `src/lib.rs` (the version
  constants, `pub mod cores`, the two test modules), `src/main.rs` (the start-up claims and checks, the version line,
  `check-config`), `src/tools.rs` (`check-config`'s machine-state lines), `bot/build.rs`, `bot/build_version.rs` (new),
  `bot/BUILD_LOG.md`. No config, engine, stream, ingest, detector or relay file touched; no doc but this log and the
  build log. No network, no keys, nothing committed.
- 2026-10-04 — batch 4 done.
