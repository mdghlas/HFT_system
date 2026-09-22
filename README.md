# HFT_system

A pump.fun copy-trading system built to match a reversed target wallet: an off-chain bot (Rust), an on-chain
executor (pinocchio), the wallet scorer that feeds them (its own repo, `mdghlas/pump_scorer`), and the research
and study that every design choice cites.

**Start here, in this order:**

1. `docs/HANDOFF_2026-09-22.md` — what happened from the recording to the live trial, the state of every piece,
   and what is worth doing next.
2. `CLAUDE.md` — the rules of the project, the map of the tree, the measured facts, the status log.
3. `docs/TRIAL_REPORT_2026-09-22.md` — the two-day live trial's numbers and verdict.
4. `bot/BUILD_LOG.md` — every step of the build and the trial, timestamped.
5. `docs/DECISIONS.md` — every decision, numbered, with its reason.

Layout: `docs/` (design and reports) · `bot/` (the bot crate, `bot/scripts/analysis/` the measurement scripts) ·
`program/` (the executor crate, fixtures and SVM tests) · `deploy/` (the VPS runbook, systemd units, guard) ·
`research/` (the archive of the reverse engineering, the five-day study and its results — the large data files are
not in git) · `tui/` (never built).

Not in this repository, by design: keys and `.env` files, the study archive (`study_archive/`, `target_wallet/`,
`scorer/` are links on the original machine), run recordings (`bot/out*`), build output.

Status (2026-09-22): the trial is over and everything is stopped; the executor program stays deployed under the cold
key. The measured verdict — a clean position-1 fill pays, the machine reaches it on 7–13% of sends, and the misses
cost more than the fills earn — and the levers that could change it are in the trial report.
