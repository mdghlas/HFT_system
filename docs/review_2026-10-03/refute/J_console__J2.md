# J2 refutation notes: companion shadow bot pinned to the live core

Verdict: partly. Severity goes from high to medium.

Checked:
- hot_core = 7 and require_pinning = true in burst, live, live_preconf, feeds, tiers, preconf_ab, probe, probe_L2 and probe_preconf. Only example, config.json and replay use -1.
- main.rs:925 pins the consumer thread with sched_setaffinity (main.rs:432-450). It never checks whether another process already holds that core.
- main.rs:958: when pinned, idle = IdleWait::Spin. merge.rs:303-311 spins for SPIN_FOR (200 us, merge.rs:145) after the last message, then calls yield_now with no sleep. A pinned process therefore keeps the CPU busy all the time.
- The only exclusion between processes is the flock in lock_out_dir (main.rs:452-462), and it is per out_dir. tiers uses bot/out_tiers and burst uses bot/out_burst, so the lock does not stop them running together.
- config.rs:1333 refuses streams.shreds.core == ops.hot_core only inside one config. Nothing compares two processes.
- deploy/systemd has only the single hft-bot.service (Restart=no, one run per .run.env). No companion unit exists.
- isolcpus=7 (VPS_RUNBOOK §11) turns off load balancing on core 7, so both pinned threads stay there and share the core under CFS/EEVDF. nohz_full also stops working once two tasks are runnable.

Why the mechanism stands: both bots wake on the same messages. Right after each message the companion is processing or in its spin phase, which is exactly when the live bot needs the core. The live bot can wait up to a scheduler slice, on the order of milliseconds; this is not measured. Compare that with the 7-9 ms pre-confirmation lead and the ~50 ms crowd gap.

Why medium and not high:
- The companion arm (c) exists only in TUI_SPEC 2.1. The console is not built, and the spec already states the rule "never on the live bot's core".
- No shipped procedure (runbook, systemd, NEXT_SESSION step 4) runs a shadow bot beside a live bot today. The trial's shadow windows were separate runs.
- The fix is a routine design item for the console build: refuse a companion whose hot_core equals the live config's, or give companion configs hot_core = -1.
