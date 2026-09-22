# 14 — congestion entry from a post-execution stream (the user's idea) — plan, written BEFORE any outcome is read

Written 2026-09-17 (session 3), before the script was run. Status: **exploratory** (not in the
pre-registration; asked for by the user after the Phase 0 report). Derive on the first half, confirm on the
second, one declared primary metric, tie sets, n and coin-clustered SE on every figure.

## The idea, in the user's words
Enter "congested" coins from the gRPC stream only: many unique signers and much SOL volume in a tight window,
read from the global buys and sells (post-execution), instead of decoding listed wallets' instructions
before they execute.

## What the recording holds that answers it
Every lane-W row (any of the 124k tracked wallets' buys — the crowd, not the list) carries, for its coin:
`pre_uniq_5` = distinct other wallets that traded in the 5 slots before the buy plus the same slot before it
(~1.6 s); `pre_sol_5` = those wallets' net SOL (buys minus sells); and the end-of-slot curve reserves of
slots s … s+20 (`vs_end_k`, `vt_end_k`).

## Unit, fill, exit, cost
- Universe: in-scope lane-W rows inside the five-day window (correction before any outcome was read: `complete_20`
  means "the curve graduated within 20 slots", not data completeness, so it is NOT a filter; an arm whose fill or
  exit slot has no curve reserves is left unpriced and counted). Unit: one per (coin, slot) —
  the last row of that coin in that slot (its pre-fields see the most of the slot).
- A post-execution stream shows slot s after it executed, so the fills priced are the END of slot s+k_in:
  k_in = 0 (zero-latency, optimistic), **k_in = 1 (primary: see s, land in s+1)**, k_in = 2.
- Exit: sell everything at the end of slot s + k_in + h, h = 1, **5 (primary)**, 10. 1 SOL, the study's costs
  (1.25% each side, tips 0.0011 / 0.001, base fees), our own position inside the pool (studylib.Position).
- Bands fixed now: unique wallets U5 ∈ {0, 1–2, 3–5, 6–10, 11–20, 21+}; net SOL V5 ∈ {<0, 0–1, 1–3, 3–10, 10+}.

## Decision rule (declared)
1. First half (s < median 447,073,190): the 30 cells' mean P&L per SOL at the primary metric (k_in 1, h 5).
   The derived rule = union of cells with n ≥ 300 and mean − 2·SE > 0. If no cell qualifies: the idea is
   rejected on the derive half and the confirm half is reported for information only.
2. Second half: the derived rule's mean ± coin-clustered SE, against 0 and against the bar (+0.081).
3. Descriptive only, never used to pick: the same table at k_in 0 / 2 and h 1 / 10; young (age < 30 slots)
   vs older coins for the derived rule; the pre-v1 period.
No other signal, band or exit is tried after looking.
