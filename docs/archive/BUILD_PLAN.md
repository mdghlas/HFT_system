# Build plan

Order, exit criteria, environment. Nothing that moves money is written before the study's verdict.

## Phase 0 — the study (now)

Start: `research/docs/study_final/STUDY_SESSION_START.md`. Output:
`research/docs/study_final/results/FINAL_MATH_ENGINE.{md,json}` and the GO / NO-GO. Exit criterion:
the user has read the verdict and said which way we go.

## Phase 1 — the program (`program/`), first

Why first: smallest piece, stable interface, must be audited and deployed once, and the landing test
needs it. Pinocchio; two instructions (`buy_guarded`, `sell_keep`); layouts in `docs/ARCHITECTURE.md` §4.
Tests: unit tests on the guard arithmetic; a devnet deploy; a mainnet deploy with the upgrade authority on
the user's cold key. Exit criterion: one 0.01 SOL buy and sell through it on mainnet, approved by the
user, decoded back from chain and matching the intent exactly.

## Phase 2 — the bot core (`bot/`), in shadow mode

Streams (LaserStream first, then pre-confirmation), the two-tier detector, the position book and curve
state, the landing engine with sending **disabled**, metrics and the Unix socket. Runs on the laptop for
correctness only (`cargo --jobs 2`; never while anything records), on the VPS for timing. Exit
criterion: over 24 h of shadow, the bot's decisions match a replay of the same hours through the study's
code, and its curve state matches the scorer's rows for the same triggers.

## Phase 3 — the machine, and the one test that gates the build (user-approved, ~0.01–0.1 SOL)

Set up the Frankfurt box; run the bot in shadow there; then the same-slot landing test of
`docs/STREAMS_AND_LATENCY.md` §5. Exit criterion: the same-slot landing rate and index gap are measured
and written into `FINAL_MATH_ENGINE.json`'s `landing` block; §C2 criterion 3 is answered.

## Phase 4 — the engine, the TUI, the gates

Load the classes and exits from the `.json`; enable sending; run the spend gates (0.01 → 0.05–0.10 →
≤0.75 SOL per position → the study's size) with the user approving each step; `hft-tui`. Exit criterion:
net per SOL over a user-chosen window, reported with n and SE against the +8.1% bar.

## Phase 5 — modify the scorer; widen

The consistency gate; exits in `bot_hints`; PumpSwap scoring; then Meteora / CPMM and token-quoted
trading only if a study of them says so.

## The machine

[design] Frankfurt, bare metal or dedicated: 8 dedicated cores (two isolated for the hot thread), 32 GB,
NVMe, 1 Gbps+, static public IPv4 (node1 delivers over UDP to a whitelisted address), Ubuntu 24.04,
`chrony` or PTP, kernel with `isolcpus` / `nohz_full` for the two cores. Indicative reach: ~1.2 ms to
Frankfurt clusters from Equinix FR5 / Falkenstein; AWS eu-central-1 1.5–2.5 ms
[`COLOCATION_AND_LANDING.md`, vendor figures]. The scorer runs on the same box in its own cgroup with a
memory limit; it needs about 1 GB and one Helius websocket. Infrastructure was estimated at about
10.6 SOL a month [`DAY5_EXECUTION_PLAN.md` §C2]. node1 is not used.

**The laptop (3.7 GB, WSL2) compiles and shadow-tests. It never trades.**

## Keys and money [design, from `research/docs/final_system/README.md`]

- Hot trading key: on the VPS, learning-size funds, rotated after any incident.
- Program upgrade authority: a cold key the user holds. Never on the VPS.
- Treasury: cold; receives sweeps; tops the hot key up out-of-band (the target's own shape).
- Bankroll planned by the user: 100 SOL. Spend gates as above; hard caps and the kill switch are set by
  the user before the first live send.

## What is measured before what is built

| before building | measure |
|---|---|
| the decision engine | the study's verdict |
| relying on pre-confirmation | its hit rate on our list, from the bot's counters in shadow |
| the sizing rule | the same-slot landing test at 0.01 SOL |
