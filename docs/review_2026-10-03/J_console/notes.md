# J — operator console specification: working notes

Surface: docs/TUI_SPEC.md, CLAUDE.md 3.7 / 8, bot/src/main.rs, metrics.rs, runtime/, landing.rs, paper*, deploy/.
Read-only review; nothing compiled or run.

## Declared hypotheses (before reading deeply)

H1. The Status event cannot feed the Feeds/Header panels: no LaserStream row, slot age fixed 0, tips fixed 0,
    per_s is a whole-run average, emitted once a minute.
H2. The "landing event" is placed in the wrong component by the spec (relay runtime); the landing is known on the
    decision thread (runtime/live.rs), the relay runtime only knows send outcomes.
H3. Pre-live check 2 cannot pass as written: `--version` carries no commit, and the deployed program data is padded
    to --max-len, so a sha256 of the ELF never equals a sha256 of the dump.
H4. KILL / HALT / the socket live in the config's `paths.out_dir`, not in `--out` (HFT_BOT_OUT); the console, the
    guard and the unit comment must agree on that folder, and today they do not.
H5. The closing options "Drain and stop" and "Stop now ... hand-sell command for each" have no complete procedure:
    the drain is bounded by ops.drain_s and there is no curve hand-sell tool.
H6. The Before-screen choices (feeds, act_without_outcome, send subset, risk preset) compose a config that was never
    shadow-run, and one of them (act before outcome) is refused on any sending config.
H7. Paper arms: "always on today", what they cost and where they run; the spec's "10 alternative exits".
H8. Pre-live check 5 relies on the bot's own list-age rule, and that rule is measured from the moment the bot
    loaded the file, not from when the scorer wrote it.

## Checks

### H1 — held
- metrics.rs:95-112 Status fields; ingest/status.rs:65-178 builds them.
- status.rs:76 `slot_age_ms: 0` hard-coded.
- status.rs:105-147: rows pushed for Ws (always, even with ws disabled), Preconf, Shred, Preproc. No StreamId::Laser
  row although counters.frames_laser / bytes_laser exist (ingest/mod.rs:773-774). The Ws row carries `gaps: c.gaps`
  and `reconnects: c.controls["reconnect"]` — run-wide figures — under the "ws" label. In config.burst.json
  (ws disabled, LaserStream the only feed) the only stream row is "ws 0 msg/s" with LaserStream's gaps.
- tips_sol never assigned in status.rs (only fees_sol and failed_copy_fees_sol, lines 171-174).
- per_s = messages / whole-run duration (status.rs:110), not a current rate; derivable from successive Status deltas.
- Emitted only every ops.status_interval_s (60 in every config) from maybe_status (ingest/mod.rs:1304-1339), which
  runs on the pinned hot thread (main.rs:922-925). Header uptime/slot/credits/P&L refresh once a minute.
- to_event() (metrics.rs:540-560) drops preconf_hit, discards_by_terminal, xcheck_mismatches, holder_flag,
  credit_stop (credit stop survives as credits.stopped).

### H2 — held
- runtime/live.rs:502-555 on_own_tx matches the landed signature in `live.sent[ix].sigs`; open_live
  (live.rs:948-990) already computes slots_behind, buyers_ahead, k_upper and writes them to live_<stamp>.jsonl.
- SentIntent (live.rs:118-141) keeps `sigs` in copy order but not the copy's relay/path; CopyRecord
  (landing.rs:139-160) has `relay`, `path`, `sent_mono_ns`, `trigger_recv_mono_ns`. So "which path won" is a
  parallel `paths: Vec<String>` in SentIntent (build.rs:390), and the landing event is one push in open_live.
- The relay runtime (relay-rt) knows per-path accept / reject / round trip — that is the "Sends: paths sent" field,
  not the landing. Trigger-to-landing ms needs the trigger's mono stamp in SentBuy and the own-tx receive stamp.

### H3 — held
- lib.rs:56 `BOT_VERSION = CARGO_PKG_VERSION` ("0.1.0"); clap `version = BOT_VERSION` (config.rs:24);
  build.rs:1-2 "no git hash". `hft-bot --version` prints `hft-bot 0.1.0` for every build.
- deploy_program.sh:21 deploys with `--max-len 24576`; the ELF is 11,736 bytes [measured: stat] with 15 trailing
  zero bytes of its own [measured: python]. The program-data account holds 24,576 bytes after its header; a dump
  of it is 24,576 bytes [doc: solana CLI `program dump` writes the whole data region]. sha256(ELF) != sha256(dump).
  Stripping trailing zeros (what solana-verify does) also mismatches because the ELF itself ends in 15 zeros:
  the comparison must be `head -c $(stat -c%s ELF) dump | sha256sum`.

### H4 — held (partly known)
- The brakes and the socket are in the CONFIG's folder: KillSwitch::new(&cfg.paths.out_dir) (main.rs:299),
  sock = cfg.paths.out_dir.join("hft-bot.sock") (main.rs:305), lock_out_dir(&cfg.paths.out_dir) (main.rs:487),
  Drain writes cfg.paths.out_dir/KILL (main.rs:794, 1149).
- But Hello.out_dir = `out` = `--out` (main.rs:313, 477) — the RUN directory (HFT_BOT_OUT=bot/out_tiers/window_1 in
  run.env.example, a subfolder). A console that takes the brake folder from Hello writes KILL where nothing polls it.
- hft-bot.service comment: "touch bot/out/KILL" — no live or shadow config uses bot/out (burst: bot/out_burst,
  tiers: bot/out_tiers). guard.sh kill_all writes bot/out_live, bot/out_probe only, and sums meter.json of
  out_live/out_probe/out_shadow — not out_burst (the live config). The spec's check 10 already names the key and
  folders; the meter path is not named.
- A drain leaves `<paths.out_dir>/KILL` ("drain: signal") behind (main.rs:1149); the next run starts KILLed and
  buys nothing. Runbook §7 removes it by hand; TUI_SPEC 2.2 has no check for a leftover KILL/HALT.

### H5 — held
- Drain and stop = `systemctl stop hft-bot` → SIGINT → Drain::run: KILL file, wait while exposure > 0 up to
  ops.drain_s (120 in config.burst.json), then stop; TimeoutStopSec=200. Leftover positions "re-armed at next start".
- Stop now: HALT also blocks sells (metrics.rs:396), so a subsequent stop always waits the whole drain_s.
- Hand-sell: only bin/hft-amm-sell (graduated coins via PumpSwap). No tool sells a curve position by hand; the
  procedure is "restart the bot, it re-arms the sell".
- Run report: bot/scripts/analysis/landing_report.py <run_out_dir> exists; run_summary.json written by the bot;
  no arms-comparison script exists (no analysis script reads paper_* lines).
- Copy off box / sweep / close nonces / scorer: no scripts (sweep and close are bare `solana` commands; only
  create_nonces.sh exists). Order matters: close nonce accounts (rent returns to the hot key) before the sweep.

### H6 — held
- TUI_SPEC 2.1 says each answer "sets" streams.*.enabled, the risk block, the relays, act_without_outcome; §5 says
  "a config chosen from checked presets". No preset mechanism exists (grep "preset": only docs). Composing a
  config from answers produces a config no shadow window ran, against CLAUDE.md §8 E.
- act_without_outcome = true is refused by config.rs:1428 for any sending config (decision 91(m)); the two
  non-default choices are unreachable for a live run until the user lifts 91(m).
- "a smaller tested subset" of send paths: BurstPlan::resolve (burst.rs:354) fails if any of the engine's 35
  paths lacks its relay in the config; the engine is read-only. No subset knob exists (burst_first_batch only
  orders the first batch).

### H7 — held
- Arm (a) is NOT valued on the live position: runtime/mod.rs:1107-1113 opens the paper arms "on the SAME fill the
  live paper book takes (R1, position 0)" at PAPER_SIZES_LAM 1 and 3 SOL (paper.rs:52). The spec's "valued on every
  live position" is wrong; an Arms panel set beside the live result compares position-1 paper fills with
  live fills the trial reached at position 1 on 7-13% of sends.
- No paper event reaches the socket: paper.rs / paper_thread.rs never touch metrics. Arms panel: missing.
- Both paper families are always on: no switch in config (grep). They run on their own thread (paper_thread.rs),
  unpinned; the decision thread pays one try_send per trade/boundary.

### H8 — held (known in NEXT_SESSION item 2, not fixed; CLAUDE.md §8 A states the rule as if it held)
- main.rs:515 ListSnapshot::load(&list_path, unix0) → list.rs:197 loaded_unix_ns = unix0 →
  ingest/mod.rs:1121 list_age_s = recv - loaded_unix_ns → runtime/mod.rs:1015 list_stale = age > 7200.
- Laptop file scorer/out_v1/follow_list.json generated_at 2026-09-21T15:28:15Z [measured: head]; a run started now
  treats it as 0 s old and buys on it for 2 h. Test: tests/console_status.rs::a_stale_list_file_is_stale_when_loaded.
  Patch: patches/list_age_from_file.diff.

### Extra (met on the way)
- Companion shadow bot (arm c): every pinned config uses ops.hot_core = 7 (burst, tiers, feeds, live, probes), and
  a pinned hot loop spins (streams/merge.rs:308, IdleWait::Spin when pinned, main.rs:957-959). A companion started
  with config.tiers.json would pin its spinning hot thread to the live bot's isolated core. Nothing refuses it
  (lock is per out_dir only). No second systemd unit exists for a companion.
- Position "closed" events put the sale proceeds into `sol_in` (live.rs:1017 `sol_in: net`, boundary.rs:285
  `sol_in: sol_out`).
- Status `tips_sol` never set; realised_loss_sol (the loss stop's own figure, runtime/mod.rs:987-994) and
  hot_lamports are not on the socket; pnl.all_sol is trade P&L only, so "distance to the loss stop" cannot be derived.
- feed-lead defaults: --feeds preproc,ws, --seconds 120 (config.rs:150-157); the spec's `hft-bot feed-lead
  --with-list` tests neither pre-confirmations nor LaserStream; it exits 0 whatever a feed delivered and reports
  no pre-confirmation status mix.
- `hft-bot --version` = "hft-bot 0.1.0" for every build (no commit, no features).
- node1 certificate re-pin (hft-quic-pin, "by hand before every run", PROJECT_MAP §3) is not a pre-live check;
  five node1 paths are in the burst.
- check-config does not run engine.allows_live_buy() (only `run` does, main.rs:262).
