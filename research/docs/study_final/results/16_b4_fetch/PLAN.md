# 16 — B.4: the market on the target's 260 uncovered positions (routine RPC, user's go 2026-09-17)

Declared in `STUDY_PLAN.md` B.4 and decisions 23 / 28; the user approved running it on 2026-09-17.

- **What:** for each of the 260 curve positions of `07_target_positions/uncovered_positions.json` (11,156 slots;
  191 with no recorded row at all, 69 whose exit lies beyond the recorded 90 slots), the coin's end-of-slot curve
  reserves for every slot between his entry buy and his last curve sell.
- **How (frugal):** `getSignaturesForAddress` on the bonding-curve PDA between his own two transactions
  (`until` = entry buy, `before` = last landed curve sell; both touch the curve), then ONE `getTransaction`
  (json, maxSupportedTransactionVersion 1) per slot — the last successful signature of the slot — and the last
  pump.fun TradeEvent of that coin inside it gives the virtual reserves at the end of the slot. Net SOL flow per
  slot is the change in virtual SOL reserves, so the price path and the flow path both come from this; single-trade
  sizes (the "buy ≥ 1 SOL in the last 3 slots" candidate) do not, and stay measured on the covered set only.
- **Validation before the run:** the same procedure on 3 recorded coins must reproduce the recorder's own
  `vs_end_k` / `vt_end_k` for slots s … s+20.
- **Ledger:** every HTTP attempt counts 10 credits (the census's conservative ledger; documented cost 1); hard stop at
  300,000. ≤ 4 requests in flight, `nice`, memory floor 400 MB, resumable (one JSON line per finished position),
  `touch STOP` ends it cleanly. The key is read from the scorer's .env and never printed or written.
- **Output:** `fetched_positions.jsonl`, `fetch.log`, `ledger.json`.
