# Triage of the 69 workflow findings + the lead's own checks (2026-10-03)

Severity after refutation where a refuter ran. Action: FIX = routine fix with a test now; DOC = document correction;
USER = the user's decision (with the consequence of each answer, in the review); BOX = a box measurement; NONE = no action.

## Found by the lead outside the reviewers' findings (from their cross-surface notes, verified in code/data)

| id | what | sev | action |
|---|---|---|---|
| L1 | **Padre decodes nothing since ~2026-09-21**: 2026-09-20 shadow 1,922 Padre triggers/24 h; every 2026-10-03 run 0 triggers, all `layout_drift`, all v1 envelopes. Padre ≈ 18% of the list's curve trades; lost in every config, live included | high | FIX (background agent diagnosing from frames → `padre_drift/`) + A1 together |
| L2 | live path charges `size + Σ tips of all 35 copies` (≈ +0.037 SOL) to `max_sol_per_hour` per intent (`runtime/build.rs:391-392`, `:459-460`); one nonce → one copy can pay. At a 0.5 SOL/h cap: ~5 sends/h | high (with an approved-size hourly cap) | FIX: count size + the max single copy's tip |
| L3 | `decide.rs:487` lets a live send through at now_slot = trigger+1; `check_deadline` (`templates/mod.rs:405`, bot_slot = max(now, trigger)) refuses that slot. 0 refusals in 88 shadow intents (in-order backbone) | low | FIX: make decide agree with the build (no behaviour change) |
| L4 | C's cross note "the 10 ms age gate uses the sighting's stamp" | — | NONE: refuted, the decided trigger carries its own copy's stamp (`tier2.rs:234,283`) |

## Reviewer findings

| id | sev (after) | action | note |
|---|---|---|---|
| C1 | high | FIX config: 0.05 cap (top of the approved band; HI-9 break-even ≈ 0.039) | USER may choose 0.01–0.05 |
| F1 | high (confirmed) | FIX | re-ask getTransaction; bound the loop; book from seeded balance after N |
| F6 | high (confirmed) | FIX | sweep books only our seeded accounts / mints with a curve; re-ask failed curve reads |
| F2 | medium | FIX | leave_halt restores Selling → Open when no sell intent is listed |
| F3, F4, F5, F7, F8 | medium/low | FIX | nonce ordering, RECLAIM removal, own-tx dedup, start-up sweep, double step |
| F9, J3 | medium | DOC | KILL folder = paths.out_dir everywhere |
| F10 | low | defer (report only) | recovered P&L |
| A1 | medium | FIX with L1 | ring returns Duplicate only for decided keys |
| A2 | medium | FIX | LaserStream backoff reset |
| A3 | medium | FIX | gap_pending on a full channel |
| A4 | medium | FIX | DynamicInclude bumps only on a changed set |
| A5 | medium | FIX if cheap, else BOX | replayed triggers after a reconnect |
| A6/C5/HI-5 | medium | FIX | credits_24h from the meter |
| A7/G2 | medium | FIX | never subscribe an empty include |
| A8 | low | BOX | merge order under backlog |
| stall KILL | medium | FIX | the watchdog lifts only its own KILL after recovery |
| B1 | medium | BOX first (harness), then FIX | sign batch 2 off the pinned core |
| B2 | medium | FIX | in-box µs histogram per batch, shadow and live |
| B3 | medium | FIX stamp-first; BOX the rest | |
| B4, B6 | medium/low | measure (harness) then decide | |
| B5 | medium | DOC + decide (routine): the journal guarantee as delivered | |
| C2 | low | FIX | failed getBalance is not 0 |
| C3/D5 | medium/low | USER + DOC (PARITY 2.2) | guard on re-buys |
| C4 | medium | FIX | shadow veto on the clamped size |
| C6 | low | check DECISIONS 65(c) → DOC or USER | protect 1 SOL vs study 0.5 |
| C7 | low | defer | paper P&L priority |
| D1, D2, D3 | medium/low | FIX | wire the error classes (stop/alarm on template bugs) |
| D4 | low | FIX configs | executor id 3yNH… everywhere |
| D6 | low | DOC | SPEC_CORE §8 row 212 |
| E-01 | medium | USER | bids vs the target (refuter: we underbid on every band) |
| E-02, E-04, E-05, E-06, E-08 | medium/low | BOX (probe) / USER (node1 floor) | |
| E-03 | medium | FIX | relay minimums on every send kind |
| E-07 | low | FIX if cheap | accepts_v1 per lane |
| E-09 | low | FIX | leader map age |
| E-10 | low | DOC | |
| G1/J1 | medium | FIX | list age from the file's generated_at |
| G3 | medium | USER | refill rule |
| G4 | medium | FIX unit | --exclude-wallet-file (hot pubkey) |
| G5 | medium | FIX (scorer + bot) | creators need consistency too |
| G6 | medium | USER | neutral consistent wallets at +0.067 < bar |
| G7/HI-3 | medium | USER (+ build if chosen) | most-contested third selection |
| G8 | low | defer | |
| G9 | low | FIX configs | classes hot+strict |
| HI-1 | medium | FIX | guard.sh replaced |
| HI-2 | medium | FIX | drop 3 bloXroute relays; test every shipped live config validates |
| HI-4 | medium | FIX | build the stale-nonce probe (E's draft) |
| HI-6 | medium | USER + DOC | credit plan incl. decoded feed |
| HI-7, HI-10, HI-11 | medium/low | DOC/FIX deploy | |
| HI-8 | medium | FIX (bot reads /sys/.../isolated) + BOX | |
| HI-9 | medium | USER (with C1) | |
| HI-12, HI-13 | low | DOC / new shadow twin of the live config | |
| J2 | medium | FIX | per-core lock: two bots never pin one core |
| J4 | medium | FIX build.rs commit + DOC | |
| J5 | medium | FIX | live start refuses with KILL/HALT present |
| J6–J12 | medium/low | TUI work list | |
