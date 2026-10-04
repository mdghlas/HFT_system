# Refutation of E-01: the flat bid compared with the target's landed bids

Verdict: **partly**. Severity is lowered from high to **medium**.

Script: `docs/review_2026-10-03/refute/E_relays__E-01_bidsplit.py`. It joins `target_wallet/target_bodies/decoded3.jsonl` to `bot/out/analysis/target_fill_position_rows.json`, using the same join as `target_copies.py`.

## 1. The claim that we overpay uncontested slots 13x is an artifact

The reviewer compared prices per compute unit. His per-contention landed cu_price p50 (RESULT_target_copies.md:17-20) mixes all relays. That includes his Jito and Helius Sender winners, which carry a cu_price of 0 and pay in the tip instead (25 Jito and 14 Sender out of 137 in the uncontested band). Comparing like with like gives a different result:

| others in slot | n | his non-Jito/Sender landed cu_price p50 | ours/his | his total landed bid p50 (tip + priority) | his bid per SOL p50 |
|---|---|---|---|---|---|
| 0 | 137 (98 non-Jito/Sender) | 11.78M | 1.46 | 4.9M lamports | 6.0M |
| 1 | 148 (108) | 37.15M | 0.46 | 9.4M | 12.5M |
| 2-3 | 192 (143) | 43.99M | 0.39 | 23.0M | 11.4M |
| 4+ | 251 (187) | 299.4M | 0.06 | 39.1M | 11.9M |

Our winning copy costs 2.9M lamports (1.1M tip plus 1.8M priority), which is 2.9M per SOL at 1 SOL. Even in uncontested slots his total bid is above ours. So the "1.67M lamports overpaid per fill (0.17% per SOL)" figure does not hold. Fix (a)'s "lower rung" goes in the wrong direction.

## 2. The claim that we underbid contested slots stands, and the gap is larger than reported

Against his non-Jito/Sender winners, our bid is 0.39x his in the 2-3 band and 0.06x in the 4+ band. The reviewer reported 0.78x and 0.36x. His Jito winners' tip p50 is 67M, 59M, 84M and 126M lamports by band, against our 1.1M.

## 3. Why this is medium and not high

- **It is a documented [design] state, not a hidden defect.** The burst derivation says "NOT scaled to our sizes, stated as such" and that the contention ladder waits for the fee rule. The `priority_fee_rule` is OFF and waits for the scorer's `contention_tercile` export (NEXT_SESSION:205-231). The next run is a measurement phase.
- **Our bar keeps us from matching him.** The bar is `max_bid_lamports` 10M, and the fee-rule cap is 8.8M. His contested total bid p50 is 23M to 39M lamports, or about 12M per SOL on his roughly 3 SOL fills. Neither fix (a) nor fix (b) closes that gap at 1 SOL. Closing it needs PLACEMENT_LEVERS lever 10 (larger size) or a raised bar. Both are user spend decisions that are already listed.
- **The cost of being "ordered behind his" is conditional.** Fee ordering applies only among copies queued at the same moment (PLACEMENT_LEVERS:53-58, 117-122). In the trial, the rivals ahead of us paid 0.9M/CU against our 12.9M and still landed first, so arrival dominated. The cost also applies only to leads he copies too.
- **Losing Jito bundles cost nothing.** One nonce means only one copy lands. The 8 Jito paths are wasted sends, not lost SOL.

Fix: present it to the user as a decision. Record the bid gap per contention band with the like-for-like numbers above. Decide the Jito tip or the pruning after the first live window. Note that matching his contested bids requires lever 10 (size or bar), not only the fee rule.
