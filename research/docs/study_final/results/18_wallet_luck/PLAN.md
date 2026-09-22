# 18 — are the followed wallets skilled or lucky? (plan written before running; descriptive + held-out)

The user's question: are hot / listed wallets guaranteed skilled, not lucky, not dev-side; which thresholds.
Nothing is guaranteed by any gate; what can be measured is how much of a wallet's record repeats.

Rows: step 05's own selection (in-scope lane W, in the window, coin age ≥ 1, trigger ≥ 0.5 SOL, position-1 flip at
1 SOL present). A wallet's edge = mean over its coins of the per-coin mean (each coin counts once). "Before" =
first half (s < median), "after" = second half. Gates are computed ONLY from before; judged ONLY on after.

1. **Persistence.** Wallets with ≥ 5 coins before and ≥ 3 after: rank correlation of before vs after; after-edge
   and share of wallets positive after, by before-quintile. Pure luck predicts a flat table and zero correlation.
2. **How much of a record is luck.** True between-wallet variance = covariance of before and after edges; noise =
   pooled within-wallet variance of per-coin results. Reliability of an n-coin record = true / (true + noise / n),
   reported at n = 5, 10, 20, 50.
3. **Gates, all declared here, judged after:** (G0) ≥ 5 coins; (G1) consistency gate of step 05; (G2) lower
   confidence bound: before-edge − 2·SE > 0 on ≥ 10 coins; (G3) G1 and G2; each also with dev-side wallets removed
   (scorer's definition: ≥ 3 coins and ≥ half of them from ONE creator). Reported: wallets, triggers per day after,
   trigger-level edge after ± coin-clustered SE, share of wallets positive after.
4. **Hot flag** (row-level, walk-forward by construction): after-half edge of hot rows by the wallet's gate, and
   the share of hot-row wallets that are dev-side.
No gate is tuned on the after half; no other threshold is tried.
