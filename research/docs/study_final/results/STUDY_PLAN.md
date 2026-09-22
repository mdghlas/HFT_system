# The day-5 study — plan, declared 2026-09-16 23:35 UTC before any outcome was read

Session brief: `docs/START_PROMPT.md` Phase 0. Binding rules: `PRE_REGISTRATION.md` (§0, §4–§6),
`DAY5_EXECUTION_PLAN.md` (§B, §C with its five traps, §C2, §D), `TAILS_ANALYSIS_PLAN.md` (§1a, §1b),
`TARGET_EXIT_TRIGGER_PLAN.md`, `DATA_QUALITY_FOR_ANALYSIS.md`, `TX_VERSION_1_BLINDNESS.md`.

## 0. Inputs, all read-only

| input | where | size |
|---|---|---|
| rows (151 files, 09-10 01:32 → 09-16 17:52) | `study_archive/rows/triggers_*.jsonl.gz` | 1.3 GB gz, 1,370,337 lines |
| tails (74 files, 09-13 14:59 → 09-16 17:30) | `study_archive/rows/tails_*.jsonl.gz` | 370 MB gz, 789,235 lines |
| follow-list snapshot at the stop | `study_archive/state/follow_list.json` (2026-09-16T17:52:15Z, slot 447583931, 500 entries) | |
| registry + archive (for the registered-before-median universe) | `study_archive/state/registry.json` (1,765), `registry_archive.jsonl` (2,465) | |
| scorer logs (gap ranges, status ticks) | `study_archive/logs/` → extracted to `results/00_data_layer/` | |
| the target's complete decode | `target_wallet/target_bodies/decoded3.jsonl` (46,985; 45,735 his; 09-13 16:08 → 09-16 19:20) | 60 MB |

Machine: 3.7 GB RAM, no numpy/pandas — pure-stdlib Python, streaming, one heavy job at a time.

## 1. Steps and output folders (`results/<step>/`)

| step | what | folder |
|---|---|---|
| 0 | data layer: hourly coverage series (observed vs expected slots from the status-tick slot clock and the gap log, dropped-notification deltas, the v1 flag), scope filter, in-scope median split on the five-day window, compact per-row extract (one pass over rows), compact tail extract joined on `(lane, m, s, lead_u, lead_txi)` (one pass over tails), follow-list snapshot embedded | `00_data_layer` |
| A1 | H1 primary and secondary cells, exactly §2 | `01_H1_mechanism` |
| A2 | H2 hold-extension, exactly §2.1–§2.2 | `02_H2_hold_extension` |
| A3 | H3–H5 confirmations, §3 | `03_H3_H5_confirmations` |
| A4 | W0–W3, §3.1 with traps 1, 2, 3, 5 | `04_W0_W3_wallet_list` |
| A5 | the consistency gate: derived on the first half, confirmed on the second (C2 criterion 2) | `05_consistency_gate` |
| A6 | tails §1a/§1b: the target's exit families as bases, with and without the skip rule; the price-only headline arm; deployed vs registered-before-median universes; censored shares | `06_tails_exit_replay` |
| B0 | the target's positions (definitions of `TARGET_EXIT_TRIGGER_PLAN.md` §3), joined to rows and tails on his coins; the position dataset on disk (B.4) with the uncovered remainder fetched by routine RPC under a measured credit ledger | `07_target_positions` |
| B1–B3 | entries (what he reacted to), his follow list and copy rule, sizing | `08_target_entries_sizing` |
| B5 | exits: Q1–Q4 as written; dynamic chunking; the late-sell condition | `09_target_exits` |
| B6 | his rule replayed on our follow-list tails against the fixed strategies | `10_his_rule_on_our_tails` |
| B7 | where the edge is: forward returns by fill position, his and ours | `11_edge_by_position` |
| B8 | fees and failures per landed position, by lane and route | `12_fees_failures` |
| C | recommendations: gates, row fields, terminal routes (C.3), exit engine, other | `13_recommendations` |
| final | `FINAL_MATH_ENGINE.md` + `.json`, the GO / NO-GO / INSUFFICIENT verdict against +8.1% | `results/` |

Every step writes: `RESULT.md` (plain language), the script, and a JSON of every table, as soon as it
finishes.

## 2. Statistical rules applied everywhere

Split by time at the median slot of the in-scope row set (after the scope filter); derive on the earlier
half, score on the later. CR1 standard errors clustered on the creator (lane C) or the mint (lane W); two-way
wallet × mint (or a mint-cluster bootstrap) for wallet-level figures. Tie sets at 2 clustered SEs, never an
argmax. n, clustered SE and the discordant count on every figure; a cell below 30 discordant rows in the
held-out half is provisional and enters no ranking. Family-wise sign-flip permutation (1,000 draws, max
paired t over the arms searched) for any adoption. Lane C counts distinct mints (trap 1). Every
list-restricted figure names its list (trap 5). Coverage: each figure whose window overlaps 09-14 16:00
onward or 09-15 06:00 onward carries the coverage flag, and every headline is rerun on the clean period.

## 3. Part B — candidate explanations, declared now, before his transactions are joined

The split for every Part B question: his in-scope positions (or entries) ordered by entry slot, the
first half derives, the second half confirms. Every figure carries n and a mint-clustered SE. A
candidate counts as established only when its sign is the same on both halves, it is ≥ 2 clustered SEs
from zero on the confirm half, and each arm rests on ≥ 30 events. Tie sets, never a single winner.

**B.1 Entries — what he reacted to.** Per landed entry, the closed list: (a) a tracked wallet's buy
(the 18 wallets named in his guards, or the wallet that leads the nearest row) in the same slot or the
slot before; (b) the coin's creation in the same slot or the slot before (lane 1/0); (c) a creation by a
creator he has sniped before in the window; (d) a large buy (≥ 1 SOL) by any other wallet in the same
slot or the slot before; (e) nothing visible in the recording. Covariates read from the nearest row at
or before his entry: coin age, `pre_uniq_5` (busy-ness), curve SOL (`curve_sol` / `vs_end_k`), by lane.

**B.2 His follow list and copy rule.** The list: distinct wallets from account 19 of his guarded buys
(0x1c/0x22) plus, for each signal id, the wallet that leads the recorded trigger in the same slot on ≥ 3
of that id's landed copies. Which of their buys he copies: for every recorded trigger by a listed wallet,
copied = any buy of his on that coin within 0–5 slots. Declared cuts: their size (0.5–1 / 1–2 / 2–3 /
3–5 / 5+ SOL), coin age (1 / 2 / 3–5 / 6–20 / 21–300 / >300 slots), curve SOL (< 5 / 5–15 / 15–35 / 35+),
first buy on the coin (yes / no), busy-ness (`pre_uniq_5` 0 / 1–2 / 3–5 / 6+). His copy's size relative
to theirs (ratio bands < 0.5 / 0.5–1 / 1–2 / 2+) and delay (slot offset; same-slot index gap).

**B.3 Sizing.** Outcome: his landed entry size on the discrete ladder. Candidates: the signal id, the
lane, coin age band, curve SOL band, hour of day (UTC, four 6-hour bands), the tracked wallet's size
band. Measure: the share of size variation each candidate explains (between-group sum of squares over
total, on log size) on the derive half, confirmed on the other; and the modal size per signal id with its
share.

**B.4 The trades in between.** Position = `TARGET_EXIT_TRIGGER_PLAN.md` §3. Market from the row whose
trigger slot lies in `[entry − 30, entry]` (latest) plus its tail; a position is covered if its final exit
is ≤ s + 90. Uncovered positions and slots beyond 90: the coin's own history by `getSignaturesForAddress`
on the bonding curve + `getTransaction` (v1), under a credit ledger with a cap of 300,000 credits declared
now (the census measured 1 credit per call). Stored as one JSON line per position with per-slot vectors.

**B.5 Exits.** Q1–Q4 exactly as `TARGET_EXIT_TRIGGER_PLAN.md`. Dynamic chunking (descriptive): first-chunk
share and tick spacing against price ratio since entry, net flow since entry, and n_trades since entry at
the first sell. The late-sell condition — at every expected tick he did not fire (no sell attempt within
± 2 slots), which of these held at the tick: (i) price ≥ 1.10 × the previous landed chunk's price;
(ii) per-slot net buying > 0 at the tick; (iii) a buy ≥ 1 SOL in the last 3 slots; (iv) trades in the last
3 slots above the position's median per-3-slot count; (v) the lead wallet sold in the last 3 slots;
(vi) the creator sold in the last 3 slots; (vii) time since entry ≥ 30 slots; (viii) none. Measure: hold
rate when the condition holds minus when it does not, and the accuracy (precision and recall of "held")
of each single condition and of (i) or (ii) on the confirm half. The rule is stated as a condition with
its accuracy, never as a fixed delay.

**B.6 Replay on our follow-list tails.** His strategy = the base schedule per exit type from Q1 (chunk
shares and modal tick spacing from the derive half), assigned by the Q2 rule, plus the late-sell
condition from B.5 (the best-supported single condition, or (i)-or-(ii) if nothing separates), applied
on our tails at 1, 2 and 3 SOL at position 1, against the fixed strategies of §1a/§1b. Per lane, class
and size: P&L per SOL, difference, n, mint-clustered SE, win rate, condition-fired share, censored share
at slot 90, tie sets. Our tails split in half by slot; confirm on the second half.

**B.7 Where the edge is.** His: realised P&L per SOL per position (his own buys and sells) by entry offset
from the trigger (same slot / next slot / later) and by same-slot index gap band (0–10 / 11–50 / 51–200 /
200+). Ours: the rows' position-1 against later positions and the end-of-slot ("late") fill, on the
follow-list triggers, so speed (position), selection (list vs universe) and exits (family vs flip) are
priced as three separate differences.

**B.8 Fees and failures.** Per landed position: fees on his failed copies for that coin in the position's
window, fees and tips on landed transactions, per SOL of entry, by lane and route; the share of failed
copies per intent.

## 4. Expected running time

Data layer: ~25 min (one pass over rows, one over tails). Part A: ~2 h of compute, mostly sequential
passes over the compact extract plus the tails replay (~20 min). Part B: the join and positions ~30 min;
the RPC fetch for uncovered positions depends on their count (measured before any call; ≤ 5 requests in
flight, `nice`, memory floor 400 MB); the exit analyses ~1 h; the replay ~30 min. Part C and the final
engine file: ~1 h of writing. Total: roughly 6–9 hours of wall time, results written as each step ends.
