# HFT_system

A pump.fun copy-trading system built to match a reversed target wallet: an off-chain bot (Rust), an on-chain
executor (pinocchio), the wallet scorer that feeds them (its own repo, `mdghlas/pump_scorer`), and the research
and study that every design choice cites.

**Start here, in this order:**

1. `CLAUDE.md` — the current state, the map of the tree and the rules of the project.
2. `docs/NEXT_SESSION.md` — the work queued next and its order.
3. `docs/PLACEMENT_LEVERS.md` — why the bot landed late in the trial, how the target wins contested slots, the ranked levers.
4. `docs/TRIAL_REPORT_2026-09-22.md` — the two-day live trial's numbers and verdict.
5. `docs/DECISIONS.md` — every decision, numbered, with its reason; `docs/STATUS_LOG.md` — the dated history.

Layout: `docs/` (design and reports; `docs/archive/` holds superseded documents, unchanged) · `bot/` (the bot crate,
`bot/scripts/analysis/` the measurement scripts) · `program/` (the executor crate, fixtures and SVM tests) · `deploy/`
(the VPS runbook, systemd units, guard) · `research/` (the archive of the reverse engineering, the five-day study and its
results — the large data files are not in git) · `tui/` (never built).

Not in this repository, by design: keys and `.env` files, the study archive (`study_archive/`, `target_wallet/`,
`scorer/` are links on the original machine), run recordings (`bot/out*`), build output.

Status (2026-09-27): everything is stopped; the executor program stays deployed under the cold key. The next session
measures where the send path loses time and builds the send lane and the program to match the target's.
