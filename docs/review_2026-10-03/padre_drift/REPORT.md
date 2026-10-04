# Padre regression — diagnosis and fix (2026-10-03)

Written by the review's Padre agent (Python only; nothing compiled); saved by the lead. All figures are [measured] from
recordings on the laptop; scripts and outputs are in this folder (`notes.md`, `census_*.txt`, `fee_rule_today.txt`,
`map_discards_today.txt`, `verify_fix.txt`, `fix.diff`).

## 1. Answer

Padre changed its `Route` instruction; our v1 parsing is not the cause.
- Padre now charges a **1% platform fee**, written as the u16 at `len-5` (`0x0064` = 100 bps; `bot/facts/padre_route.md` §1
  recorded this field as `0000` on 358/358).
- When the fee is charged, Padre adds **three accounts**: buys 36 → 39, sells 33 → 36.
- The decoder pins the count (`bot/src/detector/routers.rs:272`), so every fee-charging Route is discarded as
  `layout_drift` — exit 1 of the four in `padre_route`. The other three exits and the `detect()` curve check never fire:
  indexes are unchanged and the curve PDA matches on 2,293/2,293.
- Relaxing the count alone would be wrong: the declared buy amount `u64@14` is now gross of Padre's cut (equal to the
  curve spend on 0/1,226). The size must be `declared − ⌊declared·bps/10⁴⌋`.

## 2. The failing check, n/n

| what | n | exit fired (`padre_lib.padre_route_check`, a port of `routers.rs`) |
|---|---|---|
| Padre rows the bot logged today (`bot/out_tiers_smoke/run_*/triggers_*.jsonl`) | 160 rows / 117 signatures (48 discards, 112 duplicates) | `LD1_count` 160/160: 26 discards on buys (60 B, 39 accounts), 22 on sells (51 B, 36 accounts) |
| SOL-form Routes in today's frames (WS + decoded shreds, runs 1–8) | 2,312 | `LD1_count` on 2,293 (60 B/39 ×1,263, 51 B/36 ×1,030); the 19 old-count forms decode |
| other Route lengths | 40 | `unknown` by length, as before |

The counters agree: `padre.layout_drift` = 5, 3, 2, 0, 7, 1, 16, 14 across runs 1–8 = 48. Worked example `5mrwnUMy…`
(39 accounts): declared 29,562,500; cut ⌊·1%⌋ = 295,625 = what the fee wallet received; 29,266,875 = sol 28,905,555 +
fee 274,603 + creator_fee 86,717.

## 3. What changed

Same length, marker and pre-block (`u64@14 == u64@39` on 1,263/1,263 buys; `u64@13 == 0` on 1,030/1,030 sells). Only the
fee field changed.

| sample | trailer `len-5..len` | fee_bps | accounts (buy/sell) |
|---|---|---|---|
| 2026-09-19 (`padre_route.md`) | `0000 01 0000` | 0 | 36 / 33 |
| 2026-09-20 08:43–08:52Z | `0000 01 0000`, 314/314 | 0 | 36 / 33 |
| 2026-09-21 11:00–11:24Z | `0000 01 0000`, 1,945/1,945 | 0 | 36 / 33 |
| **2026-10-03 12:26–14:09Z** | `6400 01 0000` ×2,293; `0000…` ×19 | **100** / 0 | **39 / 36** and 36 / 33 |

All 40 multi-leg Routes today also read 100. The fee and the block always go together (2,293/2,293; none of the 19
fee-less ones carry it). The fee forms come from 591 payers and 238 mints, the fee-less ones from 12 other payers; no
payer sent both, so the fee is set per account.

**Accounts.** Positions `0..n-5` are identical. The block is inserted before the old final WSOL: `ta[n-4]` = the fee
wallet `J5XGHmzrRmnYWbmw45DbYkdZAU2bwERFZ11qCDXPvFB5` (writable); `ta[n-3]` = WSOL; `ta[n-2]` = the same index as `ta[6]`
(the trader's temporary WSOL account); `ta[n-1]` = WSOL. The lead-token-account indexes 8 (buy) and 13 (sell) still hold
the lead's token account (checked against the frames' token balances on 1,226/1,226 and 996/996).

**Size rule**, against each frame's own TradeEvent and lamport balances:

| rule | holds |
|---|---|
| buy: `declared − ⌊declared·100/10⁴⌋ == sol + fee + creator_fee` | **1,226/1,226** (rounding the cut up: 1,176) |
| buy: the old rule `declared == sol + fee + creator_fee` | **0/1,226** |
| buy: fee wallet credit `== ⌊declared·1%⌋` | 1,226/1,226 |
| sell: `u64@30 == token_amount` | 996/996 |
| sell: fee wallet credit `== ⌊(sol − fee − creator_fee)·1%⌋` | 995/996 (the exception is a creator-fee-0 coin) |
| side, mint, user | 2,241/2,241 |

## 4. An instruction change, not the envelope

1. v1 Routes with the old counts decode end to end today (4 buys, 8 sells); fixture records `buy_nofee_v1`, `sell_nofee_v1`.
2. In 39-account v1 buys the PDA of `ta[9]` is at `ta[11]` and PUMP at `ta[10]` on 1,263/1,263, as in v0.
3. The changed bytes are in the instruction (the fee field and the account count); the new account is a real fee
   recipient credited the exact fee.
4. The Python v1 parser (a port of solana-message 4.4.1 / solana-transaction 4.1.6) parsed 2,414/2,414 rows with no
   trailing bytes; the bot's own counters show `envelope_fail` 0 on 13,156 v1 frames in run_7.
5. Padre's v0 → v1 move (100% v0 on 09-20/21, 99.7% v1 today) happened in the same window; separate and harmless.

## 5. When

Last seen decoding 2026-09-21 11:24:05Z (last recorded frame, 1,945/1,945) and in the VPS smoke run about 16:15–16:35Z
that day (`bot/BUILD_LOG.md`: padre 35 triggers). First seen broken 2026-10-03 12:26:13Z. No recording in between: the
window is **2026-09-21 16:35Z – 2026-10-03 12:26Z**.

## 6. The fix (`fix.diff`; passes `git apply --check`; NOT compiled by this agent)

In `routers.rs::padre_route`, plus `PADRE_FEE_BPS = 100` and `PADRE_FEE_BLOCK = 3` in `tier2.rs`:
- fee gate: `fee_bps = u16@len-5`; 0 → the old count; 100 → the old count + 3 with the block's shape checked; any other
  rate → `Unknown` (the size rule is verified at 100 only);
- a wrong count for the declared fee stays `LayoutDrift`;
- block shape: `ta[n-2]` the same index as `ta[6]`; `ta[n-3]`, `ta[n-1]` WSOL when resolvable (cross-check, like `ta[7]`);
- the fee wallet is not pinned (no rule reads it; pinning would cause another outage if Padre rotates it);
- buy size `declared − ⌊declared·bps/10⁴⌋` in u128 (the amount `decide.rs` projects as `ExactSolIn` and the cross-check
  compares to ±2 lamports); sell size unchanged;
- kept: the curve PDA from the mint, the `ta[7]` WSOL cross-check, the user check, the dedup key before sizing, the
  pre-block, `nonzero`, `size_exact`.

Tests (`bot/tests/detector_route.rs`) on 4 real v1 transactions copied byte-exact from today's WS frames into
`bot/tests/fixtures/padre_route_fee_20261003.jsonl`: `padre_route_fee_forms_decode_on_real_v1_bytes` (side, PDA, dedup,
lead token account, size against the TradeEvent and the fee wallet's credit) and `padre_route_fee_block_is_pinned`
(50 bps → unknown; 0 bps with the block → layout_drift; one account short → layout_drift; `ta[n-2] ≠ ta[6]` →
layout_drift; `ta[n-1]` not WSOL → layout_drift).

Python mirror of the patched rule (`verify_fix.txt`):

| sample | old rule | fixed rule | sizes vs TradeEvent |
|---|---|---|---|
| 09-20 08h (314 SOL forms) | 314 trade | 314 trade | all exact |
| 09-21 11h (1,945) | 1,945 trade | 1,945 trade | 1,129 buys exact, 9 over (§8a), 807 sells exact |
| 10-03 (2,312) | 19 trade, 2,293 layout_drift | **2,312 trade** | 1,237 buys exact, 1,004 sells exact |
| the bot's 160 rows | all dropped | 48 trades + 112 duplicates | — |

## 7. Other terminals

Padre is the only terminal with `layout_drift` today. Axiom cross-check 197/197 (`unknown` 0), GMGN 13/13, pump-mobile
20/20 (its 2 `unknown` rows are one `BondingCurveJupiter` transaction, a form the mobile table never had), direct 29.

## 8. Other findings (not this regression)

- a. Creator-fee-0 coins: the Padre buy size is a bound there (pump leaves 0.2963% unspent; 9/9 on 09-21) — explains the
  bot's `xcheck padre size_mismatch` 6/1,915 in shadow_ext; ~0.3% over-projection; documented, behaviour unchanged.
- b. Unchanged recall gap: SOL-quoted multi-leg Routes (len 63 ×2, len 71 ×3 today); the len-63 sells carry an exact
  token amount and could be decoded.
- c. **The drift alarm stayed silent**: it needs ≥ 50 attributed instructions per closed hour (`drift.rs:18-19`) and every
  smoke run was 3–20 minutes.
- d. Scorer: DECISIONS 92's `undecodable` gate counts `padre` as decodable, so Padre-routed wallets pass the gate but
  produce no triggers until this fix ships.
- e. Duplicates: 117 signatures carried 48 intents today, 2.4 copies each (DECISIONS 47: 2–3).
