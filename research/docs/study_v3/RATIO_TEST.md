# RATIO_TEST - selling on the buy/sell ratio's decline, tested on the live rows

Generated 2026-09-10T12:05:23Z by `docs/study_v3/ratio_test.py` from `/home/mdghlas/pump_scorer/out/rows` - **56,229 rows** in 9 files (slots 445759199..445879448, 120,249 slots ~ 13.36 h). Lane C rows 2,849; lane W rows kept for the tables (age >= 1, trigger >= 2 SOL) 3,580.

**Rows are not independent and every standard error here says so.** Lane W's 3,580 rows sit on 766 distinct mints (4.67 rows per mint) and 460 creators; lane C's 2,849 rows sit on 2,849 mints but only 1,170 creators (2.44 rows per creator). Every paired difference below therefore carries a CR1 standard error clustered on the mint (lane W) or the creator (lane C), and **that clustered error is the one every tie, separation and verdict uses**; the iid one is shown only where the two are compared.

**The cells are not independent either.** 36 (cell, combo) rows in section 5 rest on 13 distinct row populations, of which 10 are pairwise disjoint: a (size, position) combo is the SAME rows re-priced (the per-row paired difference of a cell's own best ratio variant correlates 0.885 to 1.000 between `s1_p1` and `s3_p1`), and `C.all`, `W.cold.all`, `W.hot.all` are the unions of the cells under them. Every count in section 0.1 is taken over the disjoint set (canonical combo `s1_p1`, rollups excluded).

## 0. What was tested and how the identity was proved

The proposal under test: **after our fill, watch each slot's buy/sell ratio and sell when it declines against the previous slot, instead of holding a fixed number of slots.** `r_k = buys_lam_k / (buys_lam_k + sells_lam_k)` over the non-affiliated other wallets' flow. A slot with no flow at all is undefined and both conventions are carried through every table: **`_a`** carries the previous slot's ratio forward, **`_b`** treats the empty slot as a decline.

- **hard_exits** - every ratio policy also sells everything on the first slot k = 1..10 with lead_sell_lam_k >= 500,000,000 (0.5 SOL), or creator_sell_lam_k > 0 (the row's creator sell, taken literally as the brief asks; the engine's own rug rule uses >= 0.5 SOL instead, and ratio_full_r05 is the same policy under that threshold so the choice can be priced), or an end price <= 0.90 x the running peak (peak seeded with the entry price and the fill slot's end), and unconditionally at k = 10. ratio_hold6 is the stated exception: a 6-slot hold with the lead-sell exit only
- **ratio_full** - sell everything on the first slot k >= 1 with r_k < r_{k-1}
- **ratio_chunk_X** - on each declining slot sell X% of the ORIGINAL token amount (X x unit tokens, unit = original // 100, floor 5%), keep the rest
- **ratio_prop** - on a declining slot sell pct = round(100 x (r_{k-1} - r_k)) percent of the original amount, clipped to [5, 100]; under _b an empty slot is r_k = 0, so pct = round(100 x r_{k-1})
- **ratio_level_L** - sell everything on the first slot whose r_k is below L/100, whatever the previous slot did
- **ratio_two** - sell everything only after two consecutive declining slots (one decline sells nothing)
- **ratio_hold6** - hold six slots with the lead-sell exit, but sell everything early when r_k < 0.5 in two consecutive slots (the pair may include the fill slot)
- **ratio_g** - ratio_chunk_40, armed only when G_lam >= 1e9 (at least 1 SOL landed behind our fill in the fill slot); otherwise flip
- **ratio_cum** - the cumulative ratio R_k = sum(buys_lam_0..k) / sum(buys_lam_0..k + sells_lam_0..k) with the same decline rule as ratio_full; under _b a slot with no flow of its own is a decline
- **baselines** - flip = sell at the end of s+1; hold_k = sell everything at the end of s+k and nothing else; hold_6_lead = hold_6 with the lead-sell exit armed for k = 1..5; flow = the engine's (sell all on the first slot with net_lam_k <= 0, or price <= 0.90 x peak, or k = 10); oracle = the best single end-of-slot sale inside k = 0..20, the ceiling. None of the ratio policies carries flowx's fill-slot rules (no quick chunk, no G < 0.5 flip) except ratio_g's arming gate

**Identity check.** 999 live rows were re-simulated from their own per-slot vectors with `study_v3.simulate`, at sizes 1 and 3 SOL and the positions used below, and matched against the row's stored `sim`, which the Rust recorder computed independently. The sample is drawn under a **per-file quota of 111 rows**, so every row file contributes - including the last one, which the live scorer may still have been appending to while this ran (triggers_20260910T013201Z.jsonl.gz 111, triggers_20260910T023203Z.jsonl.gz 111, triggers_20260910T033207Z.jsonl.gz 111, triggers_20260910T043208Z.jsonl.gz 111, triggers_20260910T084035Z.jsonl.gz 111, triggers_20260910T084906Z.jsonl.gz 111, triggers_20260910T095028Z.jsonl.gz 111, triggers_20260910T105151Z.jsonl.gz 111, triggers_20260910T115302Z.jsonl 111). The stored figures are rounded to 5 decimals, so the raw deviation is bounded by 5e-6; after rounding the recomputation to 5 decimals the deviation is **exactly zero** for every policy compared (`flip` 0.0, `hold5` 0.0, raw maxima 4.995e-06 / 5e-06). This file's own `flip` and `hold_5` - written in `sim_pol`, the same function every ratio policy runs through - match the stored figures to the same zero ({'flip': 0.0, 'hold_5': 0.0}). The fill, the fees, the tips, the chunk arithmetic and the constant-product own-impact pricing are therefore the study's, and a policy below differs from the baselines only in when and how much it sells.

## 0.1 The verdict in one paragraph

**No, on the evidence that matters. In 1 of the 13 distinct row-sets (`W.cold.2-3`) the family clears a family-wise 5% bar against both `hold_5` and `flip` in sample - but in every one of them the out-of-sample half then puts `flip` back more than one clustered standard error ahead of the chosen variant, so nothing survives both corrections at once.** Read over the 10 DISJOINT non-provisional cells (canonical combo `s1_p1`, rollups excluded), the cell's best ratio variant is the cell argmax in **5** and is inside the leader's tie set in **10**; against the fixed references it is more than one clustered standard error ahead of `hold_5` in **6** cells and behind it in **1**, ahead of `hold_6` in **6**, ahead of `flip` in **3** and behind it in **1**, and ahead of BOTH in **3**. Those marks are not tests: `best_ratio` is the argmax of 24 correlated variants chosen inside the very cell it is then judged in, so a one-standard-error bar calibrated for a single comparison is being applied to the maximum of 24. The sign-flip permutation that corrects for exactly that search (1000 draws, statistic = max over the 24 variants of the paired t) gives, over the 13 distinct row-sets: the best ratio variant beats `hold_5` at a family-wise 5% level in **6** (4 of them disjoint: `W.hot.2-3` p=0.025, `W.hot.3-5` p=0.001, `W.cold.2-3` p=0.024, `W.cold.3-5` p=0.004), beats `hold_6` in **7**, beats `flip` in **2**: `C.unknown` p=0.006, `W.cold.2-3` p=0.041, and beats BOTH in **1**. Out of sample: splitting each row-set at its median slot, choosing the best ratio variant on the earlier half and scoring THAT variant on the later half, the chosen variant beats `hold_5` by more than one clustered standard error in **8 of 12** row-sets but beats `flip` in **1**, is beaten by `flip` in **6**, and is still the later half's own best variant in only **2**. For the record, the uncorrected in-sample counts over all 36 (cell, combo) rows - the way an earlier draft of this document reported them - are 18 ahead of hold_5, 16 ahead of flip and 10 ahead of both; they are the maximum of a 24-variant search counted two-to-four times over overlapping cells, and they are not evidence. The pattern underneath is structural, not statistical: section 4.1 shows the ratio rule can only act where the flow rule would not on a small minority of rows, and under the `_b` convention it collapses onto the flow rule almost exactly.

Where the ratio family does clear a family-wise 5% bar against `hold_5` - all of it in lane W - the plain `flip` beats `hold_5` in 5 of those 6 cells by more than one clustered standard error too, and the ratio variant clears the same bar against `flip` in 1 of them. So where the ratio family wins it is mostly because `hold_5` is the wrong baseline in that cell, not because the ratio signal is right.

**0 of the 10 disjoint cells (0 of all 36) have a leader separated from the whole field at 2 clustered standard errors**, so in effectively every cell the honest reading is a tied set of policies rather than a winning one.

Marks in the tables: **<-** the cell's argmax, *~* a policy not separated from it at 2 CLUSTERED standard errors of the paired difference. Cells under 30 rows are marked PROVISIONAL and are not results.

## 1. Lane C by creator class

### 1.1 class `good`

#### lane C, class good, 1 SOL at position 1  (n = 1127)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_5` **<-** | 1127 | +0.0450 | 0.529 | -0.0939 | +0.0057 | +0.2484 | 0.230 | +0.0000 +/- 0.0000 | +0.0046 +/- 0.0028 | +0.0056 +/- 0.0057 |
| `hold_4` *~* | 1127 | +0.0431 | 0.523 | -0.0615 | +0.0052 | +0.2289 | 0.221 | -0.0018 +/- 0.0025 | +0.0027 +/- 0.0042 | +0.0037 +/- 0.0055 |
| `hold_6` *~* | 1127 | +0.0404 | 0.507 | -0.1321 | +0.0020 | +0.2690 | 0.207 | -0.0046 +/- 0.0028 | +0.0000 +/- 0.0000 | +0.0010 +/- 0.0056 |
| `ratio_hold6_a` *~* | 1127 | +0.0404 | 0.520 | -0.1094 | +0.0045 | +0.2495 | 0.207 | -0.0046 +/- 0.0026 | +0.0000 +/- 0.0020 | +0.0010 +/- 0.0052 |
| `ratio_hold6_b` *~* | 1127 | +0.0403 | 0.535 | -0.0268 | +0.0060 | +0.1880 | 0.206 | -0.0047 +/- 0.0046 | -0.0001 +/- 0.0043 | +0.0009 +/- 0.0036 |
| `ratio_level_50_a` *~* | 1127 | +0.0397 | 0.524 | -0.1124 | +0.0054 | +0.2424 | 0.203 | -0.0053 +/- 0.0036 | -0.0007 +/- 0.0033 | +0.0003 +/- 0.0051 |
| `hold_6_lead` *~* | 1127 | +0.0396 | 0.504 | -0.1300 | +0.0007 | +0.2592 | 0.203 | -0.0054 +/- 0.0030 | -0.0008 +/- 0.0017 | +0.0002 +/- 0.0056 |
| `flip` *~* | 1127 | +0.0394 | 0.547 | -0.0268 | +0.0062 | +0.1626 | 0.202 | -0.0056 +/- 0.0057 | -0.0010 +/- 0.0056 | +0.0000 +/- 0.0000 |
| `ratio_level_60_a` *~* | 1127 | +0.0391 | 0.525 | -0.1118 | +0.0054 | +0.2360 | 0.200 | -0.0058 +/- 0.0037 | -0.0012 +/- 0.0034 | -0.0002 +/- 0.0051 |
| `ratio_full_a` *~* | 1127 | +0.0388 | 0.525 | -0.1118 | +0.0055 | +0.2373 | 0.198 | -0.0062 +/- 0.0039 | -0.0016 +/- 0.0037 | -0.0006 +/- 0.0049 |
| `ratio_prop_a` *~* | 1127 | +0.0388 | 0.522 | -0.1124 | +0.0049 | +0.2488 | 0.199 | -0.0061 +/- 0.0036 | -0.0015 +/- 0.0033 | -0.0005 +/- 0.0050 |
| `ratio_g_b` *~* | 1127 | +0.0388 | 0.532 | -0.0268 | +0.0044 | +0.1602 | 0.199 | -0.0061 +/- 0.0051 | -0.0015 +/- 0.0053 | -0.0005 +/- 0.0018 |
| `ratio_cum_a` *~* | 1127 | +0.0388 | 0.525 | -0.1118 | +0.0055 | +0.2394 | 0.199 | -0.0062 +/- 0.0039 | -0.0016 +/- 0.0037 | -0.0006 +/- 0.0049 |
| `ratio_full_r05_a` *~* | 1127 | +0.0386 | 0.525 | -0.1118 | +0.0054 | +0.2373 | 0.198 | -0.0064 +/- 0.0039 | -0.0018 +/- 0.0037 | -0.0008 +/- 0.0049 |
| `ratio_cum_b` *~* | 1127 | +0.0382 | 0.541 | -0.0268 | +0.0060 | +0.1709 | 0.195 | -0.0068 +/- 0.0052 | -0.0022 +/- 0.0051 | -0.0012 +/- 0.0024 |
| `ratio_full_b` *~* | 1127 | +0.0381 | 0.541 | -0.0268 | +0.0060 | +0.1700 | 0.195 | -0.0069 +/- 0.0052 | -0.0023 +/- 0.0050 | -0.0013 +/- 0.0024 |
| `ratio_full_r05_b` *~* | 1127 | +0.0381 | 0.541 | -0.0268 | +0.0060 | +0.1700 | 0.195 | -0.0069 +/- 0.0052 | -0.0023 +/- 0.0050 | -0.0013 +/- 0.0024 |
| `ratio_two_b` *~* | 1127 | +0.0379 | 0.539 | -0.0283 | +0.0064 | +0.1904 | 0.194 | -0.0071 +/- 0.0045 | -0.0025 +/- 0.0042 | -0.0015 +/- 0.0036 |
| `flow` *~* | 1127 | +0.0376 | 0.541 | -0.0268 | +0.0060 | +0.1690 | 0.193 | -0.0073 +/- 0.0053 | -0.0028 +/- 0.0051 | -0.0018 +/- 0.0025 |
| `ratio_level_50_b` *~* | 1127 | +0.0376 | 0.542 | -0.0268 | +0.0061 | +0.1689 | 0.192 | -0.0074 +/- 0.0053 | -0.0028 +/- 0.0051 | -0.0018 +/- 0.0025 |
| `ratio_level_60_b` *~* | 1127 | +0.0376 | 0.542 | -0.0268 | +0.0061 | +0.1689 | 0.193 | -0.0073 +/- 0.0053 | -0.0028 +/- 0.0051 | -0.0018 +/- 0.0025 |
| `hold_8` *~* | 1127 | +0.0371 | 0.480 | -0.1656 | -0.0034 | +0.2745 | 0.190 | -0.0079 +/- 0.0041 | -0.0033 +/- 0.0029 | -0.0023 +/- 0.0058 |
| `ratio_chunk_40_b` *~* | 1127 | +0.0371 | 0.547 | -0.0310 | +0.0097 | +0.1737 | 0.190 | -0.0078 +/- 0.0041 | -0.0032 +/- 0.0041 | -0.0022 +/- 0.0029 |
| `ratio_prop_b` *~* | 1127 | +0.0368 | 0.559 | -0.0368 | +0.0093 | +0.1740 | 0.189 | -0.0081 +/- 0.0047 | -0.0035 +/- 0.0046 | -0.0025 +/- 0.0031 |
| `ratio_chunk_50_b` *~* | 1127 | +0.0367 | 0.546 | -0.0288 | +0.0074 | +0.1727 | 0.188 | -0.0083 +/- 0.0047 | -0.0037 +/- 0.0046 | -0.0027 +/- 0.0029 |
| `ratio_chunk_25_b` | 1127 | +0.0362 | 0.536 | -0.0583 | +0.0072 | +0.1838 | 0.185 | -0.0088 +/- 0.0032 | -0.0042 +/- 0.0034 | -0.0032 +/- 0.0033 |
| `ratio_g_a` *~* | 1127 | +0.0360 | 0.485 | -0.0268 | -0.0013 | +0.1685 | 0.184 | -0.0089 +/- 0.0050 | -0.0044 +/- 0.0052 | -0.0034 +/- 0.0025 |
| `ratio_chunk_50_a` | 1127 | +0.0358 | 0.514 | -0.1224 | +0.0036 | +0.2421 | 0.183 | -0.0092 +/- 0.0043 | -0.0046 +/- 0.0035 | -0.0036 +/- 0.0054 |
| `ratio_chunk_40_a` | 1127 | +0.0343 | 0.503 | -0.1264 | +0.0007 | +0.2412 | 0.175 | -0.0107 +/- 0.0046 | -0.0061 +/- 0.0036 | -0.0051 +/- 0.0056 |
| `ratio_chunk_25_a` | 1127 | +0.0323 | 0.490 | -0.1316 | -0.0028 | +0.2427 | 0.165 | -0.0127 +/- 0.0050 | -0.0081 +/- 0.0038 | -0.0071 +/- 0.0059 |
| `ratio_two_a` | 1127 | +0.0319 | 0.468 | -0.1467 | -0.0076 | +0.2507 | 0.163 | -0.0131 +/- 0.0057 | -0.0085 +/- 0.0044 | -0.0075 +/- 0.0067 |
| `oracle` | 1127 | +0.1954 | 0.755 | -0.0268 | +0.0960 | +0.5219 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_5` +0.0450; runner-up `hold_4` by +0.0018 +/- 0.0025 (t 0.74 clustered); **25 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_hold6_a` +0.0404 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0046 +/- 0.0026, vs hold_6 +0.0000 +/- 0.0020, vs flip +0.0010 +/- 0.0052, capture 0.207. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.998, vs flip 0.776.

#### lane C, class good, 1 SOL at position 0  (n = 1127)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_5` **<-** | 1127 | +0.2926 | 0.877 | -0.0199 | +0.2315 | +0.6134 | 0.604 | +0.0000 +/- 0.0000 | +0.0055 +/- 0.0034 | +0.0092 +/- 0.0096 |
| `hold_4` *~* | 1127 | +0.2904 | 0.887 | -0.0119 | +0.2344 | +0.5930 | 0.600 | -0.0021 +/- 0.0032 | +0.0033 +/- 0.0053 | +0.0071 +/- 0.0094 |
| `ratio_hold6_b` *~* | 1127 | +0.2887 | 0.908 | +0.0070 | +0.2362 | +0.5804 | 0.596 | -0.0039 +/- 0.0056 | +0.0016 +/- 0.0056 | +0.0053 +/- 0.0076 |
| `ratio_g_b` *~* | 1127 | +0.2879 | 0.933 | +0.0299 | +0.2435 | +0.5441 | 0.595 | -0.0047 +/- 0.0071 | +0.0008 +/- 0.0073 | +0.0045 +/- 0.0062 |
| `ratio_hold6_a` *~* | 1127 | +0.2873 | 0.874 | -0.0219 | +0.2271 | +0.6179 | 0.593 | -0.0053 +/- 0.0032 | +0.0002 +/- 0.0027 | +0.0039 +/- 0.0092 |
| `hold_6` *~* | 1127 | +0.2871 | 0.860 | -0.0268 | +0.2226 | +0.6531 | 0.593 | -0.0055 +/- 0.0034 | +0.0000 +/- 0.0000 | +0.0037 +/- 0.0096 |
| `ratio_level_50_a` *~* | 1127 | +0.2869 | 0.876 | -0.0217 | +0.2276 | +0.6017 | 0.593 | -0.0056 +/- 0.0046 | -0.0001 +/- 0.0043 | +0.0036 +/- 0.0090 |
| `hold_6_lead` *~* | 1127 | +0.2862 | 0.868 | -0.0246 | +0.2225 | +0.6317 | 0.591 | -0.0063 +/- 0.0037 | -0.0008 +/- 0.0022 | +0.0029 +/- 0.0096 |
| `ratio_cum_b` *~* | 1127 | +0.2862 | 0.922 | +0.0228 | +0.2435 | +0.5592 | 0.591 | -0.0063 +/- 0.0066 | -0.0009 +/- 0.0067 | +0.0029 +/- 0.0067 |
| `ratio_prop_a` *~* | 1127 | +0.2861 | 0.876 | -0.0227 | +0.2284 | +0.6016 | 0.591 | -0.0065 +/- 0.0045 | -0.0010 +/- 0.0043 | +0.0027 +/- 0.0090 |
| `ratio_level_60_a` *~* | 1127 | +0.2861 | 0.877 | -0.0204 | +0.2284 | +0.5966 | 0.591 | -0.0064 +/- 0.0047 | -0.0010 +/- 0.0044 | +0.0028 +/- 0.0090 |
| `ratio_cum_a` *~* | 1127 | +0.2859 | 0.876 | -0.0216 | +0.2284 | +0.6097 | 0.591 | -0.0066 +/- 0.0049 | -0.0011 +/- 0.0048 | +0.0026 +/- 0.0089 |
| `ratio_full_b` *~* | 1127 | +0.2858 | 0.922 | +0.0228 | +0.2435 | +0.5592 | 0.590 | -0.0068 +/- 0.0065 | -0.0013 +/- 0.0066 | +0.0024 +/- 0.0067 |
| `ratio_full_r05_b` *~* | 1127 | +0.2858 | 0.922 | +0.0228 | +0.2435 | +0.5592 | 0.590 | -0.0068 +/- 0.0065 | -0.0013 +/- 0.0066 | +0.0024 +/- 0.0067 |
| `ratio_full_a` *~* | 1127 | +0.2855 | 0.876 | -0.0216 | +0.2284 | +0.6185 | 0.590 | -0.0070 +/- 0.0049 | -0.0015 +/- 0.0048 | +0.0022 +/- 0.0089 |
| `flow` *~* | 1127 | +0.2854 | 0.922 | +0.0228 | +0.2435 | +0.5601 | 0.590 | -0.0071 +/- 0.0066 | -0.0016 +/- 0.0066 | +0.0021 +/- 0.0068 |
| `ratio_level_60_b` *~* | 1127 | +0.2854 | 0.922 | +0.0228 | +0.2435 | +0.5601 | 0.589 | -0.0072 +/- 0.0066 | -0.0017 +/- 0.0066 | +0.0020 +/- 0.0067 |
| `ratio_full_r05_a` *~* | 1127 | +0.2854 | 0.876 | -0.0216 | +0.2284 | +0.6185 | 0.589 | -0.0072 +/- 0.0049 | -0.0017 +/- 0.0048 | +0.0020 +/- 0.0089 |
| `ratio_level_50_b` *~* | 1127 | +0.2853 | 0.922 | +0.0228 | +0.2435 | +0.5601 | 0.589 | -0.0073 +/- 0.0066 | -0.0018 +/- 0.0066 | +0.0020 +/- 0.0067 |
| `ratio_two_b` *~* | 1127 | +0.2848 | 0.910 | +0.0091 | +0.2347 | +0.5724 | 0.588 | -0.0078 +/- 0.0056 | -0.0023 +/- 0.0056 | +0.0014 +/- 0.0077 |
| `ratio_chunk_40_b` *~* | 1127 | +0.2843 | 0.917 | +0.0206 | +0.2371 | +0.5677 | 0.587 | -0.0083 +/- 0.0052 | -0.0028 +/- 0.0054 | +0.0009 +/- 0.0071 |
| `ratio_prop_b` *~* | 1127 | +0.2843 | 0.914 | +0.0117 | +0.2454 | +0.5593 | 0.587 | -0.0082 +/- 0.0059 | -0.0027 +/- 0.0060 | +0.0010 +/- 0.0072 |
| `ratio_chunk_50_b` *~* | 1127 | +0.2841 | 0.918 | +0.0206 | +0.2364 | +0.5695 | 0.587 | -0.0085 +/- 0.0059 | -0.0030 +/- 0.0060 | +0.0007 +/- 0.0071 |
| `ratio_g_a` *~* | 1127 | +0.2838 | 0.925 | +0.0244 | +0.2313 | +0.5522 | 0.586 | -0.0088 +/- 0.0068 | -0.0033 +/- 0.0069 | +0.0004 +/- 0.0066 |
| `flip` *~* | 1127 | +0.2834 | 0.935 | +0.0323 | +0.2455 | +0.5453 | 0.585 | -0.0092 +/- 0.0096 | -0.0037 +/- 0.0096 | +0.0000 +/- 0.0000 |
| `hold_8` *~* | 1127 | +0.2832 | 0.837 | -0.0268 | +0.2107 | +0.6479 | 0.585 | -0.0094 +/- 0.0051 | -0.0039 +/- 0.0036 | -0.0002 +/- 0.0097 |
| `ratio_chunk_25_b` | 1127 | +0.2832 | 0.905 | +0.0057 | +0.2343 | +0.5673 | 0.585 | -0.0094 +/- 0.0041 | -0.0039 +/- 0.0045 | -0.0002 +/- 0.0074 |
| `ratio_chunk_50_a` *~* | 1127 | +0.2829 | 0.871 | -0.0263 | +0.2238 | +0.6246 | 0.584 | -0.0096 +/- 0.0054 | -0.0042 +/- 0.0046 | -0.0004 +/- 0.0094 |
| `ratio_chunk_40_a` *~* | 1127 | +0.2817 | 0.869 | -0.0268 | +0.2213 | +0.6190 | 0.582 | -0.0108 +/- 0.0056 | -0.0053 +/- 0.0047 | -0.0016 +/- 0.0095 |
| `ratio_chunk_25_a` | 1127 | +0.2787 | 0.863 | -0.0268 | +0.2189 | +0.6051 | 0.576 | -0.0139 +/- 0.0062 | -0.0084 +/- 0.0049 | -0.0047 +/- 0.0099 |
| `ratio_two_a` | 1127 | +0.2782 | 0.854 | -0.0268 | +0.2107 | +0.6196 | 0.574 | -0.0144 +/- 0.0071 | -0.0089 +/- 0.0056 | -0.0052 +/- 0.0107 |
| `oracle` | 1127 | +0.4842 | 0.954 | +0.0606 | +0.3608 | +1.0043 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_5` +0.2926; runner-up `hold_4` by +0.0021 +/- 0.0032 (t 0.67 clustered); **27 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_hold6_b` +0.2887 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0039 +/- 0.0056, vs hold_6 +0.0016 +/- 0.0056, vs flip +0.0053 +/- 0.0076, capture 0.596. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.982, vs flip 0.485.

#### lane C, class good, 3 SOL at position 1  (n = 1127)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_5` **<-** | 1127 | +0.0401 | 0.526 | -0.0881 | +0.0049 | +0.2300 | 0.226 | +0.0000 +/- 0.0000 | +0.0043 +/- 0.0025 | +0.0045 +/- 0.0052 |
| `hold_4` *~* | 1127 | +0.0385 | 0.521 | -0.0576 | +0.0041 | +0.2100 | 0.217 | -0.0016 +/- 0.0023 | +0.0028 +/- 0.0039 | +0.0030 +/- 0.0050 |
| `ratio_hold6_b` *~* | 1127 | +0.0361 | 0.533 | -0.0254 | +0.0051 | +0.1723 | 0.203 | -0.0040 +/- 0.0042 | +0.0004 +/- 0.0039 | +0.0006 +/- 0.0033 |
| `ratio_hold6_a` *~* | 1127 | +0.0359 | 0.518 | -0.1020 | +0.0036 | +0.2285 | 0.202 | -0.0042 +/- 0.0024 | +0.0002 +/- 0.0019 | +0.0004 +/- 0.0048 |
| `hold_6` *~* | 1127 | +0.0358 | 0.504 | -0.1234 | +0.0011 | +0.2464 | 0.201 | -0.0043 +/- 0.0025 | +0.0000 +/- 0.0000 | +0.0002 +/- 0.0052 |
| `ratio_level_50_a` *~* | 1127 | +0.0358 | 0.522 | -0.1046 | +0.0045 | +0.2235 | 0.201 | -0.0043 +/- 0.0033 | +0.0000 +/- 0.0030 | +0.0002 +/- 0.0048 |
| `flip` *~* | 1127 | +0.0356 | 0.543 | -0.0254 | +0.0052 | +0.1497 | 0.200 | -0.0045 +/- 0.0052 | -0.0002 +/- 0.0052 | +0.0000 +/- 0.0000 |
| `ratio_prop_a` *~* | 1127 | +0.0355 | 0.521 | -0.1048 | +0.0044 | +0.2281 | 0.200 | -0.0046 +/- 0.0033 | -0.0002 +/- 0.0030 | -0.0001 +/- 0.0047 |
| `ratio_g_b` *~* | 1127 | +0.0355 | 0.530 | -0.0254 | +0.0036 | +0.1492 | 0.200 | -0.0046 +/- 0.0047 | -0.0003 +/- 0.0049 | -0.0001 +/- 0.0016 |
| `ratio_level_60_a` *~* | 1127 | +0.0353 | 0.523 | -0.1039 | +0.0045 | +0.2169 | 0.199 | -0.0048 +/- 0.0034 | -0.0005 +/- 0.0031 | -0.0003 +/- 0.0047 |
| `hold_6_lead` *~* | 1127 | +0.0351 | 0.502 | -0.1217 | +0.0002 | +0.2382 | 0.198 | -0.0050 +/- 0.0028 | -0.0006 +/- 0.0015 | -0.0005 +/- 0.0051 |
| `ratio_cum_a` *~* | 1127 | +0.0350 | 0.523 | -0.1039 | +0.0049 | +0.2203 | 0.197 | -0.0051 +/- 0.0036 | -0.0008 +/- 0.0034 | -0.0006 +/- 0.0046 |
| `ratio_full_a` *~* | 1127 | +0.0349 | 0.523 | -0.1039 | +0.0049 | +0.2181 | 0.197 | -0.0052 +/- 0.0036 | -0.0008 +/- 0.0034 | -0.0006 +/- 0.0046 |
| `ratio_chunk_25_b` *~* | 1127 | +0.0348 | 0.545 | -0.0437 | +0.0086 | +0.1698 | 0.196 | -0.0053 +/- 0.0030 | -0.0009 +/- 0.0032 | -0.0007 +/- 0.0031 |
| `ratio_full_r05_a` *~* | 1127 | +0.0348 | 0.523 | -0.1039 | +0.0045 | +0.2181 | 0.196 | -0.0053 +/- 0.0036 | -0.0010 +/- 0.0034 | -0.0008 +/- 0.0046 |
| `ratio_chunk_40_b` *~* | 1127 | +0.0346 | 0.549 | -0.0274 | +0.0093 | +0.1657 | 0.195 | -0.0054 +/- 0.0038 | -0.0011 +/- 0.0038 | -0.0009 +/- 0.0027 |
| `ratio_cum_b` *~* | 1127 | +0.0346 | 0.539 | -0.0254 | +0.0051 | +0.1571 | 0.195 | -0.0055 +/- 0.0048 | -0.0012 +/- 0.0047 | -0.0010 +/- 0.0023 |
| `ratio_full_b` *~* | 1127 | +0.0345 | 0.539 | -0.0254 | +0.0051 | +0.1566 | 0.194 | -0.0056 +/- 0.0048 | -0.0013 +/- 0.0046 | -0.0011 +/- 0.0023 |
| `ratio_full_r05_b` *~* | 1127 | +0.0345 | 0.539 | -0.0254 | +0.0051 | +0.1566 | 0.194 | -0.0056 +/- 0.0048 | -0.0013 +/- 0.0046 | -0.0011 +/- 0.0023 |
| `ratio_chunk_50_a` *~* | 1127 | +0.0343 | 0.516 | -0.1096 | +0.0037 | +0.2247 | 0.193 | -0.0058 +/- 0.0037 | -0.0015 +/- 0.0032 | -0.0013 +/- 0.0050 |
| `ratio_chunk_50_b` *~* | 1127 | +0.0343 | 0.549 | -0.0261 | +0.0079 | +0.1626 | 0.193 | -0.0058 +/- 0.0044 | -0.0015 +/- 0.0042 | -0.0013 +/- 0.0027 |
| `ratio_prop_b` *~* | 1127 | +0.0343 | 0.561 | -0.0293 | +0.0094 | +0.1610 | 0.193 | -0.0057 +/- 0.0044 | -0.0014 +/- 0.0042 | -0.0012 +/- 0.0029 |
| `ratio_two_b` *~* | 1127 | +0.0342 | 0.538 | -0.0254 | +0.0055 | +0.1742 | 0.192 | -0.0059 +/- 0.0042 | -0.0016 +/- 0.0039 | -0.0014 +/- 0.0034 |
| `flow` *~* | 1127 | +0.0341 | 0.539 | -0.0254 | +0.0050 | +0.1560 | 0.192 | -0.0060 +/- 0.0049 | -0.0017 +/- 0.0047 | -0.0015 +/- 0.0024 |
| `ratio_level_60_b` *~* | 1127 | +0.0341 | 0.540 | -0.0254 | +0.0052 | +0.1554 | 0.192 | -0.0060 +/- 0.0048 | -0.0017 +/- 0.0047 | -0.0015 +/- 0.0023 |
| `ratio_level_50_b` *~* | 1127 | +0.0340 | 0.540 | -0.0254 | +0.0052 | +0.1554 | 0.191 | -0.0061 +/- 0.0048 | -0.0017 +/- 0.0046 | -0.0015 +/- 0.0023 |
| `ratio_chunk_40_a` *~* | 1127 | +0.0336 | 0.507 | -0.1145 | +0.0027 | +0.2293 | 0.189 | -0.0065 +/- 0.0039 | -0.0021 +/- 0.0032 | -0.0019 +/- 0.0051 |
| `ratio_g_a` *~* | 1127 | +0.0335 | 0.487 | -0.0254 | -0.0013 | +0.1572 | 0.189 | -0.0065 +/- 0.0045 | -0.0022 +/- 0.0049 | -0.0020 +/- 0.0025 |
| `hold_8` *~* | 1127 | +0.0326 | 0.477 | -0.1542 | -0.0038 | +0.2510 | 0.183 | -0.0075 +/- 0.0038 | -0.0032 +/- 0.0026 | -0.0030 +/- 0.0053 |
| `ratio_chunk_25_a` | 1127 | +0.0309 | 0.497 | -0.1224 | -0.0005 | +0.2309 | 0.174 | -0.0091 +/- 0.0043 | -0.0048 +/- 0.0034 | -0.0046 +/- 0.0054 |
| `ratio_two_a` | 1127 | +0.0288 | 0.468 | -0.1397 | -0.0075 | +0.2357 | 0.162 | -0.0113 +/- 0.0053 | -0.0069 +/- 0.0041 | -0.0068 +/- 0.0064 |
| `oracle` | 1127 | +0.1777 | 0.752 | -0.0254 | +0.0872 | +0.4776 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_5` +0.0401; runner-up `hold_4` by +0.0016 +/- 0.0023 (t 0.68 clustered); **28 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_hold6_b` +0.0361 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0040 +/- 0.0042, vs hold_6 +0.0004 +/- 0.0039, vs flip +0.0006 +/- 0.0033, capture 0.203. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.992, vs flip 0.791.

#### lane C, class good, 3 SOL at position 0  (n = 1127)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_5` **<-** | 1127 | +0.2628 | 0.877 | -0.0191 | +0.2104 | +0.5513 | 0.606 | +0.0000 +/- 0.0000 | +0.0051 +/- 0.0031 | +0.0067 +/- 0.0081 |
| `hold_4` *~* | 1127 | +0.2610 | 0.887 | -0.0117 | +0.2122 | +0.5331 | 0.602 | -0.0018 +/- 0.0029 | +0.0033 +/- 0.0048 | +0.0050 +/- 0.0080 |
| `ratio_hold6_b` *~* | 1127 | +0.2597 | 0.908 | +0.0056 | +0.2152 | +0.5219 | 0.599 | -0.0031 +/- 0.0051 | +0.0020 +/- 0.0051 | +0.0036 +/- 0.0062 |
| `ratio_g_b` *~* | 1127 | +0.2597 | 0.933 | +0.0275 | +0.2214 | +0.4880 | 0.599 | -0.0031 +/- 0.0064 | +0.0020 +/- 0.0066 | +0.0037 +/- 0.0048 |
| `ratio_level_50_a` *~* | 1127 | +0.2583 | 0.876 | -0.0207 | +0.2073 | +0.5408 | 0.596 | -0.0045 +/- 0.0041 | +0.0006 +/- 0.0038 | +0.0022 +/- 0.0076 |
| `ratio_hold6_a` *~* | 1127 | +0.2581 | 0.874 | -0.0209 | +0.2068 | +0.5562 | 0.595 | -0.0047 +/- 0.0029 | +0.0004 +/- 0.0024 | +0.0020 +/- 0.0078 |
| `ratio_prop_a` *~* | 1127 | +0.2580 | 0.876 | -0.0209 | +0.2081 | +0.5434 | 0.595 | -0.0048 +/- 0.0041 | +0.0003 +/- 0.0038 | +0.0019 +/- 0.0076 |
| `ratio_cum_b` *~* | 1127 | +0.2579 | 0.922 | +0.0200 | +0.2214 | +0.5028 | 0.595 | -0.0049 +/- 0.0059 | +0.0002 +/- 0.0060 | +0.0019 +/- 0.0054 |
| `hold_6` *~* | 1127 | +0.2577 | 0.860 | -0.0254 | +0.2028 | +0.5862 | 0.595 | -0.0051 +/- 0.0031 | +0.0000 +/- 0.0000 | +0.0017 +/- 0.0081 |
| `ratio_chunk_25_b` *~* | 1127 | +0.2576 | 0.909 | +0.0090 | +0.2158 | +0.5153 | 0.594 | -0.0052 +/- 0.0037 | -0.0001 +/- 0.0042 | +0.0016 +/- 0.0060 |
| `ratio_chunk_50_a` *~* | 1127 | +0.2576 | 0.874 | -0.0230 | +0.2073 | +0.5572 | 0.594 | -0.0052 +/- 0.0045 | -0.0002 +/- 0.0040 | +0.0015 +/- 0.0078 |
| `ratio_level_60_a` *~* | 1127 | +0.2576 | 0.877 | -0.0195 | +0.2073 | +0.5395 | 0.594 | -0.0052 +/- 0.0042 | -0.0001 +/- 0.0039 | +0.0016 +/- 0.0076 |
| `ratio_full_b` *~* | 1127 | +0.2575 | 0.922 | +0.0200 | +0.2214 | +0.5028 | 0.594 | -0.0053 +/- 0.0059 | -0.0002 +/- 0.0059 | +0.0015 +/- 0.0053 |
| `ratio_chunk_40_b` *~* | 1127 | +0.2575 | 0.917 | +0.0187 | +0.2176 | +0.5131 | 0.594 | -0.0053 +/- 0.0047 | -0.0002 +/- 0.0049 | +0.0015 +/- 0.0057 |
| `ratio_cum_a` *~* | 1127 | +0.2575 | 0.876 | -0.0206 | +0.2078 | +0.5571 | 0.594 | -0.0054 +/- 0.0044 | -0.0003 +/- 0.0043 | +0.0014 +/- 0.0074 |
| `ratio_full_r05_b` *~* | 1127 | +0.2575 | 0.922 | +0.0200 | +0.2214 | +0.5028 | 0.594 | -0.0053 +/- 0.0059 | -0.0002 +/- 0.0059 | +0.0015 +/- 0.0053 |
| `ratio_prop_b` *~* | 1127 | +0.2573 | 0.915 | +0.0113 | +0.2237 | +0.5048 | 0.594 | -0.0055 +/- 0.0054 | -0.0004 +/- 0.0054 | +0.0013 +/- 0.0058 |
| `flow` *~* | 1127 | +0.2572 | 0.922 | +0.0200 | +0.2214 | +0.5050 | 0.593 | -0.0056 +/- 0.0060 | -0.0005 +/- 0.0059 | +0.0012 +/- 0.0054 |
| `ratio_level_60_b` *~* | 1127 | +0.2572 | 0.922 | +0.0200 | +0.2214 | +0.5050 | 0.593 | -0.0056 +/- 0.0059 | -0.0005 +/- 0.0059 | +0.0011 +/- 0.0053 |
| `ratio_full_a` *~* | 1127 | +0.2571 | 0.876 | -0.0206 | +0.2078 | +0.5589 | 0.593 | -0.0057 +/- 0.0044 | -0.0006 +/- 0.0043 | +0.0011 +/- 0.0074 |
| `ratio_chunk_50_b` *~* | 1127 | +0.2571 | 0.918 | +0.0188 | +0.2170 | +0.5140 | 0.593 | -0.0057 +/- 0.0053 | -0.0007 +/- 0.0054 | +0.0010 +/- 0.0057 |
| `ratio_level_50_b` *~* | 1127 | +0.2571 | 0.922 | +0.0200 | +0.2214 | +0.5050 | 0.593 | -0.0057 +/- 0.0059 | -0.0006 +/- 0.0059 | +0.0011 +/- 0.0053 |
| `hold_6_lead` *~* | 1127 | +0.2570 | 0.868 | -0.0234 | +0.2017 | +0.5714 | 0.593 | -0.0058 +/- 0.0034 | -0.0007 +/- 0.0019 | +0.0010 +/- 0.0081 |
| `ratio_full_r05_a` *~* | 1127 | +0.2569 | 0.876 | -0.0206 | +0.2075 | +0.5589 | 0.593 | -0.0059 +/- 0.0044 | -0.0008 +/- 0.0043 | +0.0009 +/- 0.0075 |
| `ratio_two_b` *~* | 1127 | +0.2565 | 0.910 | +0.0075 | +0.2139 | +0.5153 | 0.592 | -0.0063 +/- 0.0050 | -0.0012 +/- 0.0050 | +0.0005 +/- 0.0063 |
| `flip` *~* | 1127 | +0.2561 | 0.934 | +0.0288 | +0.2229 | +0.4906 | 0.591 | -0.0067 +/- 0.0081 | -0.0017 +/- 0.0081 | +0.0000 +/- 0.0000 |
| `ratio_g_a` *~* | 1127 | +0.2559 | 0.925 | +0.0223 | +0.2114 | +0.4923 | 0.590 | -0.0069 +/- 0.0060 | -0.0018 +/- 0.0063 | -0.0002 +/- 0.0052 |
| `ratio_chunk_40_a` *~* | 1127 | +0.2555 | 0.871 | -0.0238 | +0.2055 | +0.5557 | 0.589 | -0.0073 +/- 0.0047 | -0.0022 +/- 0.0040 | -0.0005 +/- 0.0080 |
| `ratio_chunk_25_a` *~* | 1127 | +0.2541 | 0.865 | -0.0254 | +0.2028 | +0.5643 | 0.586 | -0.0087 +/- 0.0052 | -0.0036 +/- 0.0043 | -0.0019 +/- 0.0083 |
| `hold_8` *~* | 1127 | +0.2540 | 0.837 | -0.0254 | +0.1915 | +0.5825 | 0.586 | -0.0088 +/- 0.0046 | -0.0037 +/- 0.0033 | -0.0021 +/- 0.0082 |
| `ratio_two_a` *~* | 1127 | +0.2506 | 0.850 | -0.0254 | +0.1918 | +0.5649 | 0.578 | -0.0122 +/- 0.0065 | -0.0071 +/- 0.0051 | -0.0054 +/- 0.0093 |
| `oracle` | 1127 | +0.4335 | 0.953 | +0.0545 | +0.3273 | +0.9009 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_5` +0.2628; runner-up `hold_4` by +0.0018 +/- 0.0029 (t 0.62 clustered); **30 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_hold6_b` +0.2597 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0031 +/- 0.0051, vs hold_6 +0.0020 +/- 0.0051, vs flip +0.0036 +/- 0.0062, capture 0.599. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.966, vs flip 0.483.

Lane C class `good` at 1 SOL, position 1: the argmax is `hold_5` at +0.0450 per SOL over 1127 rows, with 25 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_hold6_a` at +0.0404 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 -0.0046 +/- 0.0026, vs hold_6 +0.0000 +/- 0.0020, vs flip +0.0010 +/- 0.0052, and once the 24-way search is corrected for, family-wise p 0.998 against hold_5 and 0.776 against flip - it clears neither at 5%. The fixed reference points are hold_5 +0.0450 (win 0.53), hold_6 +0.0404 and flip +0.0394 (win 0.55); the ceiling `oracle` is +0.1954, and the best ratio variant captures 0.207 of it against 0.230 for the best baseline (n/a where the policy's own mean is not positive).

### 1.2 class `mid`

#### lane C, class mid, 1 SOL at position 1  (n = 221)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_full_a` **<-** | 221 | +0.0123 | 0.407 | -0.0699 | -0.0160 | +0.1146 | 0.156 | +0.0072 +/- 0.0021 | +0.0089 +/- 0.0018 | +0.0146 +/- 0.0043 |
| `ratio_cum_a` *~* | 221 | +0.0123 | 0.407 | -0.0699 | -0.0160 | +0.1146 | 0.156 | +0.0072 +/- 0.0021 | +0.0089 +/- 0.0018 | +0.0146 +/- 0.0043 |
| `ratio_full_r05_a` *~* | 221 | +0.0121 | 0.403 | -0.0699 | -0.0163 | +0.1146 | 0.152 | +0.0070 +/- 0.0021 | +0.0086 +/- 0.0018 | +0.0143 +/- 0.0044 |
| `ratio_level_60_a` | 221 | +0.0114 | 0.407 | -0.0699 | -0.0160 | +0.1191 | 0.144 | +0.0063 +/- 0.0021 | +0.0080 +/- 0.0018 | +0.0136 +/- 0.0041 |
| `ratio_level_50_a` | 221 | +0.0112 | 0.407 | -0.0726 | -0.0160 | +0.1191 | 0.142 | +0.0061 +/- 0.0021 | +0.0078 +/- 0.0018 | +0.0135 +/- 0.0041 |
| `ratio_prop_a` | 221 | +0.0107 | 0.407 | -0.0726 | -0.0169 | +0.1183 | 0.135 | +0.0056 +/- 0.0022 | +0.0072 +/- 0.0018 | +0.0129 +/- 0.0041 |
| `ratio_chunk_50_a` *~* | 221 | +0.0100 | 0.398 | -0.0753 | -0.0163 | +0.1146 | 0.126 | +0.0049 +/- 0.0023 | +0.0066 +/- 0.0022 | +0.0122 +/- 0.0035 |
| `ratio_chunk_40_a` *~* | 221 | +0.0095 | 0.398 | -0.0766 | -0.0172 | +0.1146 | 0.120 | +0.0044 +/- 0.0024 | +0.0060 +/- 0.0025 | +0.0117 +/- 0.0034 |
| `ratio_chunk_25_a` *~* | 221 | +0.0080 | 0.398 | -0.0766 | -0.0175 | +0.1212 | 0.101 | +0.0029 +/- 0.0027 | +0.0045 +/- 0.0028 | +0.0102 +/- 0.0033 |
| `ratio_two_a` *~* | 221 | +0.0076 | 0.394 | -0.0842 | -0.0184 | +0.1212 | 0.096 | +0.0025 +/- 0.0035 | +0.0042 +/- 0.0037 | +0.0099 +/- 0.0037 |
| `hold_4` | 221 | +0.0051 | 0.330 | -0.0357 | -0.0172 | +0.0754 | 0.065 | +0.0000 +/- 0.0018 | +0.0017 +/- 0.0015 | +0.0074 +/- 0.0050 |
| `hold_5` | 221 | +0.0051 | 0.330 | -0.0531 | -0.0172 | +0.0963 | 0.065 | +0.0000 +/- 0.0000 | +0.0017 +/- 0.0012 | +0.0074 +/- 0.0047 |
| `hold_6_lead` | 221 | +0.0049 | 0.366 | -0.0699 | -0.0163 | +0.1018 | 0.062 | -0.0002 +/- 0.0011 | +0.0014 +/- 0.0008 | +0.0071 +/- 0.0044 |
| `ratio_hold6_a` | 221 | +0.0037 | 0.362 | -0.0699 | -0.0163 | +0.1018 | 0.047 | -0.0014 +/- 0.0010 | +0.0003 +/- 0.0009 | +0.0059 +/- 0.0043 |
| `ratio_prop_b` | 221 | +0.0035 | 0.407 | -0.0358 | -0.0101 | +0.0625 | 0.044 | -0.0017 +/- 0.0042 | +0.0000 +/- 0.0035 | +0.0057 +/- 0.0051 |
| `hold_6` | 221 | +0.0034 | 0.362 | -0.0766 | -0.0163 | +0.1024 | 0.043 | -0.0017 +/- 0.0012 | +0.0000 +/- 0.0000 | +0.0057 +/- 0.0046 |
| `hold_8` | 221 | +0.0013 | 0.371 | -0.0886 | -0.0175 | +0.1140 | 0.017 | -0.0038 +/- 0.0038 | -0.0021 +/- 0.0034 | +0.0036 +/- 0.0022 |
| `ratio_hold6_b` | 221 | -0.0009 | 0.339 | -0.0268 | -0.0163 | +0.0526 | n/a | -0.0060 +/- 0.0053 | -0.0043 +/- 0.0051 | +0.0014 +/- 0.0011 |
| `flow` | 221 | -0.0014 | 0.348 | -0.0268 | -0.0160 | +0.0445 | n/a | -0.0065 +/- 0.0050 | -0.0048 +/- 0.0048 | +0.0008 +/- 0.0010 |
| `ratio_full_b` | 221 | -0.0014 | 0.348 | -0.0268 | -0.0160 | +0.0445 | n/a | -0.0065 +/- 0.0050 | -0.0048 +/- 0.0048 | +0.0008 +/- 0.0010 |
| `ratio_level_50_b` | 221 | -0.0014 | 0.348 | -0.0268 | -0.0160 | +0.0445 | n/a | -0.0065 +/- 0.0050 | -0.0048 +/- 0.0048 | +0.0008 +/- 0.0010 |
| `ratio_level_60_b` | 221 | -0.0014 | 0.348 | -0.0268 | -0.0160 | +0.0445 | n/a | -0.0065 +/- 0.0050 | -0.0048 +/- 0.0048 | +0.0008 +/- 0.0010 |
| `ratio_cum_b` | 221 | -0.0014 | 0.348 | -0.0268 | -0.0160 | +0.0445 | n/a | -0.0065 +/- 0.0050 | -0.0048 +/- 0.0048 | +0.0008 +/- 0.0010 |
| `ratio_full_r05_b` | 221 | -0.0014 | 0.348 | -0.0268 | -0.0160 | +0.0445 | n/a | -0.0065 +/- 0.0050 | -0.0048 +/- 0.0048 | +0.0008 +/- 0.0010 |
| `ratio_two_b` | 221 | -0.0018 | 0.344 | -0.0268 | -0.0160 | +0.0538 | n/a | -0.0069 +/- 0.0045 | -0.0052 +/- 0.0046 | +0.0005 +/- 0.0022 |
| `ratio_chunk_40_b` | 221 | -0.0019 | 0.321 | -0.0288 | -0.0175 | +0.0518 | n/a | -0.0070 +/- 0.0038 | -0.0053 +/- 0.0037 | +0.0004 +/- 0.0014 |
| `ratio_chunk_25_b` | 221 | -0.0021 | 0.299 | -0.0308 | -0.0192 | +0.0558 | n/a | -0.0072 +/- 0.0027 | -0.0056 +/- 0.0025 | +0.0001 +/- 0.0025 |
| `flip` | 221 | -0.0022 | 0.344 | -0.0268 | -0.0160 | +0.0407 | n/a | -0.0074 +/- 0.0047 | -0.0057 +/- 0.0046 | +0.0000 +/- 0.0000 |
| `ratio_g_b` | 221 | -0.0024 | 0.344 | -0.0268 | -0.0160 | +0.0407 | n/a | -0.0075 +/- 0.0047 | -0.0058 +/- 0.0046 | -0.0002 +/- 0.0001 |
| `ratio_g_a` | 221 | -0.0026 | 0.335 | -0.0268 | -0.0160 | +0.0368 | n/a | -0.0077 +/- 0.0049 | -0.0060 +/- 0.0048 | -0.0003 +/- 0.0009 |
| `ratio_chunk_50_b` | 221 | -0.0034 | 0.317 | -0.0288 | -0.0180 | +0.0466 | n/a | -0.0085 +/- 0.0045 | -0.0068 +/- 0.0045 | -0.0012 +/- 0.0012 |
| `oracle` | 221 | +0.0793 | 0.629 | -0.0267 | +0.0184 | +0.2476 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_full_a` +0.0123; runner-up `ratio_cum_a` by -0.0000 +/- 0.0000 (t None clustered); **6 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_a` +0.0123 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0072 +/- 0.0021, vs hold_6 +0.0089 +/- 0.0018, vs flip +0.0146 +/- 0.0043, capture 0.156. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.088, vs flip 0.087.

#### lane C, class mid, 1 SOL at position 0  (n = 221)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_full_a` **<-** | 221 | +0.0437 | 0.602 | -0.0270 | +0.0115 | +0.1540 | 0.387 | +0.0076 +/- 0.0025 | +0.0095 +/- 0.0022 | +0.0152 +/- 0.0052 |
| `ratio_cum_a` *~* | 221 | +0.0437 | 0.602 | -0.0270 | +0.0115 | +0.1540 | 0.387 | +0.0076 +/- 0.0025 | +0.0095 +/- 0.0022 | +0.0152 +/- 0.0052 |
| `ratio_full_r05_a` *~* | 221 | +0.0434 | 0.597 | -0.0270 | +0.0115 | +0.1540 | 0.384 | +0.0074 +/- 0.0025 | +0.0092 +/- 0.0022 | +0.0149 +/- 0.0052 |
| `ratio_level_60_a` | 221 | +0.0428 | 0.602 | -0.0270 | +0.0115 | +0.1575 | 0.378 | +0.0067 +/- 0.0025 | +0.0085 +/- 0.0022 | +0.0142 +/- 0.0049 |
| `ratio_level_50_a` | 221 | +0.0426 | 0.602 | -0.0270 | +0.0115 | +0.1575 | 0.377 | +0.0065 +/- 0.0025 | +0.0083 +/- 0.0022 | +0.0141 +/- 0.0050 |
| `ratio_prop_a` | 221 | +0.0420 | 0.597 | -0.0278 | +0.0115 | +0.1462 | 0.372 | +0.0059 +/- 0.0026 | +0.0078 +/- 0.0022 | +0.0135 +/- 0.0050 |
| `ratio_chunk_50_a` *~* | 221 | +0.0412 | 0.602 | -0.0405 | +0.0132 | +0.1366 | 0.364 | +0.0051 +/- 0.0026 | +0.0069 +/- 0.0025 | +0.0126 +/- 0.0041 |
| `ratio_chunk_40_a` *~* | 221 | +0.0406 | 0.597 | -0.0405 | +0.0133 | +0.1439 | 0.359 | +0.0045 +/- 0.0028 | +0.0064 +/- 0.0027 | +0.0121 +/- 0.0040 |
| `ratio_chunk_25_a` *~* | 221 | +0.0390 | 0.597 | -0.0405 | +0.0125 | +0.1396 | 0.345 | +0.0030 +/- 0.0031 | +0.0048 +/- 0.0030 | +0.0105 +/- 0.0038 |
| `ratio_two_a` *~* | 221 | +0.0386 | 0.584 | -0.0487 | +0.0111 | +0.1494 | 0.341 | +0.0025 +/- 0.0039 | +0.0044 +/- 0.0039 | +0.0101 +/- 0.0039 |
| `hold_4` | 221 | +0.0362 | 0.615 | -0.0268 | +0.0115 | +0.1154 | 0.320 | +0.0001 +/- 0.0019 | +0.0020 +/- 0.0017 | +0.0077 +/- 0.0061 |
| `hold_5` | 221 | +0.0361 | 0.593 | -0.0268 | +0.0089 | +0.1256 | 0.319 | +0.0000 +/- 0.0000 | +0.0018 +/- 0.0012 | +0.0076 +/- 0.0056 |
| `hold_6_lead` | 221 | +0.0358 | 0.602 | -0.0268 | +0.0097 | +0.1256 | 0.316 | -0.0003 +/- 0.0011 | +0.0015 +/- 0.0009 | +0.0073 +/- 0.0053 |
| `ratio_prop_b` | 221 | +0.0350 | 0.670 | -0.0232 | +0.0130 | +0.1013 | 0.309 | -0.0011 +/- 0.0044 | +0.0008 +/- 0.0039 | +0.0065 +/- 0.0061 |
| `ratio_hold6_a` | 221 | +0.0346 | 0.593 | -0.0268 | +0.0094 | +0.1181 | 0.306 | -0.0015 +/- 0.0010 | +0.0003 +/- 0.0009 | +0.0061 +/- 0.0052 |
| `hold_6` | 221 | +0.0342 | 0.597 | -0.0268 | +0.0094 | +0.1259 | 0.303 | -0.0018 +/- 0.0012 | +0.0000 +/- 0.0000 | +0.0057 +/- 0.0056 |
| `hold_8` | 221 | +0.0319 | 0.566 | -0.0604 | +0.0098 | +0.1444 | 0.282 | -0.0042 +/- 0.0044 | -0.0023 +/- 0.0040 | +0.0034 +/- 0.0026 |
| `ratio_hold6_b` | 221 | +0.0299 | 0.633 | -0.0268 | +0.0135 | +0.0973 | 0.264 | -0.0062 +/- 0.0062 | -0.0044 +/- 0.0061 | +0.0014 +/- 0.0011 |
| `flow` | 221 | +0.0294 | 0.656 | -0.0257 | +0.0135 | +0.0967 | 0.260 | -0.0067 +/- 0.0059 | -0.0049 +/- 0.0058 | +0.0008 +/- 0.0010 |
| `ratio_full_b` | 221 | +0.0294 | 0.656 | -0.0257 | +0.0135 | +0.0967 | 0.260 | -0.0067 +/- 0.0059 | -0.0049 +/- 0.0058 | +0.0008 +/- 0.0010 |
| `ratio_level_50_b` | 221 | +0.0294 | 0.656 | -0.0257 | +0.0135 | +0.0967 | 0.260 | -0.0067 +/- 0.0059 | -0.0049 +/- 0.0058 | +0.0008 +/- 0.0010 |
| `ratio_level_60_b` | 221 | +0.0294 | 0.656 | -0.0257 | +0.0135 | +0.0967 | 0.260 | -0.0067 +/- 0.0059 | -0.0049 +/- 0.0058 | +0.0008 +/- 0.0010 |
| `ratio_cum_b` | 221 | +0.0294 | 0.656 | -0.0257 | +0.0135 | +0.0967 | 0.260 | -0.0067 +/- 0.0059 | -0.0049 +/- 0.0058 | +0.0008 +/- 0.0010 |
| `ratio_full_r05_b` | 221 | +0.0294 | 0.656 | -0.0257 | +0.0135 | +0.0967 | 0.260 | -0.0067 +/- 0.0059 | -0.0049 +/- 0.0058 | +0.0008 +/- 0.0010 |
| `ratio_chunk_40_b` | 221 | +0.0288 | 0.611 | -0.0282 | +0.0119 | +0.0951 | 0.255 | -0.0073 +/- 0.0044 | -0.0054 +/- 0.0043 | +0.0003 +/- 0.0017 |
| `ratio_chunk_25_b` | 221 | +0.0287 | 0.593 | -0.0308 | +0.0095 | +0.0931 | 0.254 | -0.0074 +/- 0.0030 | -0.0055 +/- 0.0029 | +0.0002 +/- 0.0031 |
| `flip` | 221 | +0.0285 | 0.656 | -0.0257 | +0.0124 | +0.0962 | 0.252 | -0.0076 +/- 0.0056 | -0.0057 +/- 0.0056 | +0.0000 +/- 0.0000 |
| `ratio_two_b` | 221 | +0.0285 | 0.638 | -0.0268 | +0.0135 | +0.0983 | 0.252 | -0.0076 +/- 0.0054 | -0.0057 +/- 0.0055 | -0.0000 +/- 0.0027 |
| `ratio_g_b` | 221 | +0.0284 | 0.656 | -0.0257 | +0.0124 | +0.0951 | 0.251 | -0.0077 +/- 0.0056 | -0.0059 +/- 0.0056 | -0.0002 +/- 0.0001 |
| `ratio_g_a` | 221 | +0.0281 | 0.652 | -0.0257 | +0.0121 | +0.0937 | 0.249 | -0.0080 +/- 0.0058 | -0.0061 +/- 0.0057 | -0.0004 +/- 0.0009 |
| `ratio_chunk_50_b` | 221 | +0.0271 | 0.620 | -0.0277 | +0.0115 | +0.0946 | 0.240 | -0.0090 +/- 0.0054 | -0.0071 +/- 0.0054 | -0.0014 +/- 0.0014 |
| `oracle` | 221 | +0.1131 | 0.815 | -0.0092 | +0.0587 | +0.2801 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_full_a` +0.0437; runner-up `ratio_cum_a` by -0.0000 +/- 0.0000 (t None clustered); **6 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_a` +0.0437 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0076 +/- 0.0025, vs hold_6 +0.0095 +/- 0.0022, vs flip +0.0152 +/- 0.0052, capture 0.387. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.084, vs flip 0.125.

#### lane C, class mid, 3 SOL at position 1  (n = 221)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_full_a` **<-** | 221 | +0.0102 | 0.407 | -0.0651 | -0.0155 | +0.1037 | 0.143 | +0.0066 +/- 0.0019 | +0.0081 +/- 0.0016 | +0.0131 +/- 0.0040 |
| `ratio_cum_a` *~* | 221 | +0.0102 | 0.407 | -0.0651 | -0.0155 | +0.1037 | 0.143 | +0.0066 +/- 0.0019 | +0.0081 +/- 0.0016 | +0.0131 +/- 0.0040 |
| `ratio_full_r05_a` *~* | 221 | +0.0100 | 0.403 | -0.0651 | -0.0157 | +0.1037 | 0.140 | +0.0064 +/- 0.0019 | +0.0079 +/- 0.0017 | +0.0129 +/- 0.0040 |
| `ratio_level_60_a` | 221 | +0.0094 | 0.407 | -0.0651 | -0.0155 | +0.1080 | 0.132 | +0.0058 +/- 0.0019 | +0.0073 +/- 0.0016 | +0.0123 +/- 0.0037 |
| `ratio_level_50_a` | 221 | +0.0092 | 0.407 | -0.0677 | -0.0155 | +0.1080 | 0.129 | +0.0056 +/- 0.0019 | +0.0071 +/- 0.0017 | +0.0121 +/- 0.0037 |
| `ratio_prop_a` | 221 | +0.0090 | 0.403 | -0.0651 | -0.0157 | +0.1080 | 0.127 | +0.0054 +/- 0.0020 | +0.0070 +/- 0.0017 | +0.0119 +/- 0.0037 |
| `ratio_chunk_50_a` *~* | 221 | +0.0084 | 0.389 | -0.0677 | -0.0165 | +0.1052 | 0.117 | +0.0048 +/- 0.0020 | +0.0063 +/- 0.0018 | +0.0113 +/- 0.0034 |
| `ratio_chunk_40_a` *~* | 221 | +0.0080 | 0.394 | -0.0677 | -0.0157 | +0.1048 | 0.112 | +0.0044 +/- 0.0022 | +0.0059 +/- 0.0022 | +0.0109 +/- 0.0031 |
| `ratio_two_a` *~* | 221 | +0.0068 | 0.394 | -0.0782 | -0.0177 | +0.1108 | 0.096 | +0.0032 +/- 0.0033 | +0.0048 +/- 0.0036 | +0.0097 +/- 0.0036 |
| `ratio_chunk_25_a` *~* | 221 | +0.0065 | 0.389 | -0.0723 | -0.0169 | +0.1080 | 0.091 | +0.0029 +/- 0.0025 | +0.0044 +/- 0.0025 | +0.0094 +/- 0.0031 |
| `hold_4` | 221 | +0.0037 | 0.326 | -0.0335 | -0.0166 | +0.0681 | 0.052 | +0.0001 +/- 0.0017 | +0.0016 +/- 0.0014 | +0.0066 +/- 0.0046 |
| `hold_5` | 221 | +0.0036 | 0.326 | -0.0495 | -0.0166 | +0.0870 | 0.051 | +0.0000 +/- 0.0000 | +0.0015 +/- 0.0011 | +0.0065 +/- 0.0043 |
| `ratio_prop_b` | 221 | +0.0036 | 0.389 | -0.0284 | -0.0085 | +0.0567 | 0.050 | -0.0000 +/- 0.0038 | +0.0015 +/- 0.0032 | +0.0065 +/- 0.0046 |
| `hold_6_lead` | 221 | +0.0034 | 0.357 | -0.0651 | -0.0157 | +0.0921 | 0.048 | -0.0002 +/- 0.0010 | +0.0013 +/- 0.0008 | +0.0063 +/- 0.0040 |
| `ratio_hold6_a` | 221 | +0.0024 | 0.353 | -0.0651 | -0.0157 | +0.0921 | 0.033 | -0.0013 +/- 0.0009 | +0.0003 +/- 0.0008 | +0.0053 +/- 0.0039 |
| `hold_6` | 221 | +0.0021 | 0.353 | -0.0712 | -0.0157 | +0.0927 | 0.029 | -0.0015 +/- 0.0011 | +0.0000 +/- 0.0000 | +0.0050 +/- 0.0042 |
| `hold_8` | 221 | +0.0002 | 0.366 | -0.0824 | -0.0169 | +0.1028 | 0.002 | -0.0034 +/- 0.0035 | -0.0019 +/- 0.0031 | +0.0031 +/- 0.0021 |
| `ratio_chunk_25_b` | 221 | -0.0001 | 0.303 | -0.0264 | -0.0164 | +0.0546 | n/a | -0.0037 +/- 0.0024 | -0.0022 +/- 0.0022 | +0.0028 +/- 0.0023 |
| `ratio_chunk_40_b` | 221 | -0.0013 | 0.330 | -0.0261 | -0.0161 | +0.0477 | n/a | -0.0049 +/- 0.0034 | -0.0034 +/- 0.0033 | +0.0016 +/- 0.0013 |
| `ratio_two_b` | 221 | -0.0017 | 0.339 | -0.0254 | -0.0155 | +0.0484 | n/a | -0.0053 +/- 0.0041 | -0.0037 +/- 0.0043 | +0.0013 +/- 0.0023 |
| `ratio_hold6_b` | 221 | -0.0017 | 0.335 | -0.0254 | -0.0157 | +0.0473 | n/a | -0.0053 +/- 0.0048 | -0.0037 +/- 0.0047 | +0.0012 +/- 0.0010 |
| `flow` | 221 | -0.0021 | 0.344 | -0.0254 | -0.0155 | +0.0399 | n/a | -0.0057 +/- 0.0046 | -0.0042 +/- 0.0044 | +0.0008 +/- 0.0009 |
| `ratio_full_b` | 221 | -0.0021 | 0.344 | -0.0254 | -0.0155 | +0.0399 | n/a | -0.0057 +/- 0.0046 | -0.0042 +/- 0.0044 | +0.0008 +/- 0.0009 |
| `ratio_level_50_b` | 221 | -0.0021 | 0.344 | -0.0254 | -0.0155 | +0.0399 | n/a | -0.0057 +/- 0.0046 | -0.0042 +/- 0.0044 | +0.0008 +/- 0.0009 |
| `ratio_level_60_b` | 221 | -0.0021 | 0.344 | -0.0254 | -0.0155 | +0.0399 | n/a | -0.0057 +/- 0.0046 | -0.0042 +/- 0.0044 | +0.0008 +/- 0.0009 |
| `ratio_cum_b` | 221 | -0.0021 | 0.344 | -0.0254 | -0.0155 | +0.0399 | n/a | -0.0057 +/- 0.0046 | -0.0042 +/- 0.0044 | +0.0008 +/- 0.0009 |
| `ratio_full_r05_b` | 221 | -0.0021 | 0.344 | -0.0254 | -0.0155 | +0.0399 | n/a | -0.0057 +/- 0.0046 | -0.0042 +/- 0.0044 | +0.0008 +/- 0.0009 |
| `ratio_chunk_50_b` | 221 | -0.0028 | 0.326 | -0.0261 | -0.0162 | +0.0438 | n/a | -0.0064 +/- 0.0041 | -0.0049 +/- 0.0041 | +0.0001 +/- 0.0011 |
| `flip` | 221 | -0.0029 | 0.339 | -0.0254 | -0.0155 | +0.0367 | n/a | -0.0065 +/- 0.0043 | -0.0050 +/- 0.0042 | +0.0000 +/- 0.0000 |
| `ratio_g_a` | 221 | -0.0029 | 0.335 | -0.0254 | -0.0155 | +0.0329 | n/a | -0.0065 +/- 0.0045 | -0.0050 +/- 0.0043 | -0.0000 +/- 0.0008 |
| `ratio_g_b` | 221 | -0.0030 | 0.339 | -0.0254 | -0.0155 | +0.0367 | n/a | -0.0066 +/- 0.0043 | -0.0051 +/- 0.0042 | -0.0001 +/- 0.0001 |
| `oracle` | 221 | +0.0713 | 0.629 | -0.0253 | +0.0161 | +0.2238 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_full_a` +0.0102; runner-up `ratio_cum_a` by -0.0000 +/- 0.0000 (t None clustered); **6 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_a` +0.0102 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0066 +/- 0.0019, vs hold_6 +0.0081 +/- 0.0016, vs flip +0.0131 +/- 0.0040, capture 0.143. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.097, vs flip 0.093.

#### lane C, class mid, 3 SOL at position 0  (n = 221)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_full_a` **<-** | 221 | +0.0388 | 0.597 | -0.0256 | +0.0097 | +0.1398 | 0.381 | +0.0069 +/- 0.0023 | +0.0086 +/- 0.0020 | +0.0136 +/- 0.0047 |
| `ratio_cum_a` *~* | 221 | +0.0388 | 0.597 | -0.0256 | +0.0097 | +0.1398 | 0.381 | +0.0069 +/- 0.0023 | +0.0086 +/- 0.0020 | +0.0136 +/- 0.0047 |
| `ratio_full_r05_a` *~* | 221 | +0.0385 | 0.593 | -0.0256 | +0.0096 | +0.1398 | 0.378 | +0.0067 +/- 0.0022 | +0.0084 +/- 0.0020 | +0.0133 +/- 0.0047 |
| `ratio_level_60_a` | 221 | +0.0379 | 0.597 | -0.0256 | +0.0097 | +0.1426 | 0.372 | +0.0061 +/- 0.0023 | +0.0078 +/- 0.0020 | +0.0127 +/- 0.0044 |
| `ratio_level_50_a` | 221 | +0.0378 | 0.597 | -0.0256 | +0.0096 | +0.1426 | 0.371 | +0.0059 +/- 0.0023 | +0.0076 +/- 0.0020 | +0.0126 +/- 0.0044 |
| `ratio_prop_a` | 221 | +0.0376 | 0.593 | -0.0257 | +0.0096 | +0.1324 | 0.369 | +0.0058 +/- 0.0023 | +0.0074 +/- 0.0020 | +0.0124 +/- 0.0044 |
| `ratio_chunk_40_a` *~* | 221 | +0.0370 | 0.593 | -0.0379 | +0.0121 | +0.1317 | 0.364 | +0.0052 +/- 0.0024 | +0.0069 +/- 0.0021 | +0.0118 +/- 0.0039 |
| `ratio_chunk_50_a` *~* | 221 | +0.0370 | 0.584 | -0.0370 | +0.0103 | +0.1243 | 0.364 | +0.0052 +/- 0.0023 | +0.0068 +/- 0.0020 | +0.0118 +/- 0.0040 |
| `ratio_two_a` *~* | 221 | +0.0351 | 0.584 | -0.0455 | +0.0093 | +0.1426 | 0.345 | +0.0032 +/- 0.0036 | +0.0049 +/- 0.0038 | +0.0099 +/- 0.0038 |
| `ratio_chunk_25_a` *~* | 221 | +0.0350 | 0.597 | -0.0379 | +0.0112 | +0.1268 | 0.344 | +0.0032 +/- 0.0028 | +0.0049 +/- 0.0028 | +0.0098 +/- 0.0035 |
| `ratio_prop_b` | 221 | +0.0323 | 0.656 | -0.0193 | +0.0117 | +0.0934 | 0.317 | +0.0005 +/- 0.0040 | +0.0021 +/- 0.0035 | +0.0071 +/- 0.0054 |
| `hold_4` | 221 | +0.0320 | 0.606 | -0.0254 | +0.0097 | +0.1044 | 0.314 | +0.0002 +/- 0.0017 | +0.0018 +/- 0.0016 | +0.0068 +/- 0.0055 |
| `hold_5` | 221 | +0.0318 | 0.584 | -0.0254 | +0.0074 | +0.1141 | 0.313 | +0.0000 +/- 0.0000 | +0.0017 +/- 0.0011 | +0.0066 +/- 0.0051 |
| `hold_6_lead` | 221 | +0.0316 | 0.593 | -0.0254 | +0.0084 | +0.1141 | 0.310 | -0.0003 +/- 0.0011 | +0.0014 +/- 0.0008 | +0.0064 +/- 0.0047 |
| `ratio_hold6_a` | 221 | +0.0305 | 0.584 | -0.0254 | +0.0079 | +0.1069 | 0.300 | -0.0013 +/- 0.0009 | +0.0003 +/- 0.0009 | +0.0053 +/- 0.0047 |
| `hold_6` | 221 | +0.0302 | 0.588 | -0.0254 | +0.0079 | +0.1143 | 0.296 | -0.0017 +/- 0.0011 | +0.0000 +/- 0.0000 | +0.0050 +/- 0.0050 |
| `hold_8` | 221 | +0.0281 | 0.561 | -0.0563 | +0.0084 | +0.1310 | 0.276 | -0.0038 +/- 0.0039 | -0.0021 +/- 0.0036 | +0.0029 +/- 0.0024 |
| `ratio_chunk_25_b` | 221 | +0.0281 | 0.602 | -0.0264 | +0.0106 | +0.0870 | 0.276 | -0.0037 +/- 0.0027 | -0.0021 +/- 0.0026 | +0.0029 +/- 0.0028 |
| `ratio_chunk_40_b` | 221 | +0.0268 | 0.615 | -0.0255 | +0.0114 | +0.0872 | 0.263 | -0.0051 +/- 0.0039 | -0.0034 +/- 0.0038 | +0.0016 +/- 0.0016 |
| `ratio_hold6_b` | 221 | +0.0264 | 0.629 | -0.0254 | +0.0116 | +0.0879 | 0.260 | -0.0054 +/- 0.0056 | -0.0038 +/- 0.0055 | +0.0012 +/- 0.0010 |
| `ratio_two_b` | 221 | +0.0261 | 0.633 | -0.0254 | +0.0116 | +0.0902 | 0.256 | -0.0058 +/- 0.0049 | -0.0041 +/- 0.0050 | +0.0009 +/- 0.0027 |
| `flow` | 221 | +0.0260 | 0.652 | -0.0243 | +0.0116 | +0.0871 | 0.255 | -0.0059 +/- 0.0053 | -0.0042 +/- 0.0052 | +0.0008 +/- 0.0009 |
| `ratio_full_b` | 221 | +0.0260 | 0.652 | -0.0243 | +0.0116 | +0.0871 | 0.255 | -0.0059 +/- 0.0053 | -0.0042 +/- 0.0052 | +0.0008 +/- 0.0009 |
| `ratio_level_50_b` | 221 | +0.0260 | 0.652 | -0.0243 | +0.0116 | +0.0871 | 0.255 | -0.0059 +/- 0.0053 | -0.0042 +/- 0.0052 | +0.0008 +/- 0.0009 |
| `ratio_level_60_b` | 221 | +0.0260 | 0.652 | -0.0243 | +0.0116 | +0.0871 | 0.255 | -0.0059 +/- 0.0053 | -0.0042 +/- 0.0052 | +0.0008 +/- 0.0009 |
| `ratio_cum_b` | 221 | +0.0260 | 0.652 | -0.0243 | +0.0116 | +0.0871 | 0.255 | -0.0059 +/- 0.0053 | -0.0042 +/- 0.0052 | +0.0008 +/- 0.0009 |
| `ratio_full_r05_b` | 221 | +0.0260 | 0.652 | -0.0243 | +0.0116 | +0.0871 | 0.255 | -0.0059 +/- 0.0053 | -0.0042 +/- 0.0052 | +0.0008 +/- 0.0009 |
| `flip` | 221 | +0.0252 | 0.652 | -0.0243 | +0.0106 | +0.0868 | 0.247 | -0.0066 +/- 0.0051 | -0.0050 +/- 0.0050 | +0.0000 +/- 0.0000 |
| `ratio_g_a` | 221 | +0.0252 | 0.652 | -0.0243 | +0.0106 | +0.0849 | 0.248 | -0.0066 +/- 0.0052 | -0.0049 +/- 0.0051 | +0.0000 +/- 0.0008 |
| `ratio_chunk_50_b` | 221 | +0.0251 | 0.615 | -0.0250 | +0.0109 | +0.0867 | 0.246 | -0.0068 +/- 0.0048 | -0.0051 +/- 0.0048 | -0.0001 +/- 0.0013 |
| `ratio_g_b` | 221 | +0.0251 | 0.652 | -0.0243 | +0.0106 | +0.0868 | 0.246 | -0.0068 +/- 0.0050 | -0.0051 +/- 0.0050 | -0.0001 +/- 0.0001 |
| `oracle` | 221 | +0.1018 | 0.815 | -0.0092 | +0.0528 | +0.2534 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_full_a` +0.0388; runner-up `ratio_cum_a` by -0.0000 +/- 0.0000 (t None clustered); **6 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_a` +0.0388 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0069 +/- 0.0023, vs hold_6 +0.0086 +/- 0.0020, vs flip +0.0136 +/- 0.0047, capture 0.381. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.090, vs flip 0.127.

Lane C class `mid` at 1 SOL, position 1: the argmax is `ratio_full_a` at +0.0123 per SOL over 221 rows, with 6 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_full_a` at +0.0123 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0072 +/- 0.0021, vs hold_6 +0.0089 +/- 0.0018, vs flip +0.0146 +/- 0.0043, and once the 24-way search is corrected for, family-wise p 0.088 against hold_5 and 0.087 against flip - it clears neither at 5%. The fixed reference points are hold_5 +0.0051 (win 0.33), hold_6 +0.0034 and flip -0.0022 (win 0.34); the ceiling `oracle` is +0.0793, and the best ratio variant captures 0.156 of it against 0.065 for the best baseline (n/a where the policy's own mean is not positive).

### 1.3 class `unknown`

#### lane C, class unknown, 1 SOL at position 1  (n = 785)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_two_a` **<-** | 785 | +0.0251 | 0.317 | -0.0517 | -0.0203 | +0.1737 | 0.279 | +0.0063 +/- 0.0037 | +0.0047 +/- 0.0035 | +0.0134 +/- 0.0046 |
| `ratio_full_a` *~* | 785 | +0.0232 | 0.336 | -0.0411 | -0.0201 | +0.1633 | 0.257 | +0.0044 +/- 0.0031 | +0.0028 +/- 0.0030 | +0.0115 +/- 0.0037 |
| `ratio_cum_a` *~* | 785 | +0.0232 | 0.336 | -0.0411 | -0.0201 | +0.1633 | 0.257 | +0.0044 +/- 0.0031 | +0.0028 +/- 0.0030 | +0.0115 +/- 0.0037 |
| `ratio_full_r05_a` *~* | 785 | +0.0224 | 0.333 | -0.0412 | -0.0201 | +0.1633 | 0.248 | +0.0035 +/- 0.0031 | +0.0020 +/- 0.0030 | +0.0107 +/- 0.0037 |
| `hold_8` *~* | 785 | +0.0223 | 0.315 | -0.0422 | -0.0201 | +0.1656 | 0.248 | +0.0035 +/- 0.0029 | +0.0019 +/- 0.0025 | +0.0107 +/- 0.0042 |
| `ratio_prop_a` *~* | 785 | +0.0220 | 0.330 | -0.0412 | -0.0201 | +0.1583 | 0.244 | +0.0032 +/- 0.0030 | +0.0016 +/- 0.0028 | +0.0103 +/- 0.0037 |
| `ratio_chunk_50_a` *~* | 785 | +0.0219 | 0.335 | -0.0455 | -0.0201 | +0.1634 | 0.243 | +0.0031 +/- 0.0030 | +0.0015 +/- 0.0029 | +0.0102 +/- 0.0038 |
| `ratio_level_50_a` *~* | 785 | +0.0218 | 0.330 | -0.0426 | -0.0203 | +0.1646 | 0.242 | +0.0030 +/- 0.0031 | +0.0014 +/- 0.0030 | +0.0101 +/- 0.0038 |
| `ratio_chunk_40_a` *~* | 785 | +0.0215 | 0.336 | -0.0470 | -0.0201 | +0.1740 | 0.239 | +0.0027 +/- 0.0030 | +0.0011 +/- 0.0029 | +0.0098 +/- 0.0038 |
| `ratio_level_60_a` *~* | 785 | +0.0215 | 0.333 | -0.0412 | -0.0201 | +0.1633 | 0.239 | +0.0027 +/- 0.0031 | +0.0011 +/- 0.0029 | +0.0098 +/- 0.0038 |
| `ratio_chunk_25_a` | 785 | +0.0207 | 0.326 | -0.0504 | -0.0201 | +0.1703 | 0.229 | +0.0019 +/- 0.0031 | +0.0003 +/- 0.0030 | +0.0090 +/- 0.0039 |
| `hold_6` *~* | 785 | +0.0204 | 0.308 | -0.0268 | -0.0204 | +0.1368 | 0.226 | +0.0016 +/- 0.0015 | +0.0000 +/- 0.0000 | +0.0087 +/- 0.0035 |
| `hold_6_lead` *~* | 785 | +0.0201 | 0.303 | -0.0268 | -0.0204 | +0.1368 | 0.223 | +0.0013 +/- 0.0014 | -0.0003 +/- 0.0005 | +0.0084 +/- 0.0035 |
| `ratio_hold6_a` *~* | 785 | +0.0196 | 0.308 | -0.0268 | -0.0204 | +0.1360 | 0.217 | +0.0008 +/- 0.0015 | -0.0008 +/- 0.0012 | +0.0079 +/- 0.0034 |
| `hold_5` *~* | 785 | +0.0188 | 0.290 | -0.0268 | -0.0206 | +0.1308 | 0.209 | +0.0000 +/- 0.0000 | -0.0016 +/- 0.0015 | +0.0071 +/- 0.0035 |
| `hold_4` *~* | 785 | +0.0178 | 0.292 | -0.0268 | -0.0207 | +0.1165 | 0.198 | -0.0010 +/- 0.0018 | -0.0025 +/- 0.0022 | +0.0062 +/- 0.0030 |
| `ratio_two_b` *~* | 785 | +0.0174 | 0.284 | -0.0268 | -0.0208 | +0.1005 | 0.193 | -0.0014 +/- 0.0026 | -0.0030 +/- 0.0027 | +0.0057 +/- 0.0026 |
| `ratio_prop_b` | 785 | +0.0150 | 0.301 | -0.0358 | -0.0217 | +0.1062 | 0.166 | -0.0038 +/- 0.0028 | -0.0054 +/- 0.0029 | +0.0033 +/- 0.0022 |
| `ratio_chunk_40_b` | 785 | +0.0136 | 0.278 | -0.0288 | -0.0249 | +0.0950 | 0.150 | -0.0053 +/- 0.0025 | -0.0068 +/- 0.0027 | +0.0019 +/- 0.0018 |
| `ratio_hold6_b` | 785 | +0.0136 | 0.270 | -0.0268 | -0.0268 | +0.0938 | 0.150 | -0.0052 +/- 0.0025 | -0.0068 +/- 0.0027 | +0.0019 +/- 0.0023 |
| `ratio_level_50_b` | 785 | +0.0133 | 0.274 | -0.0268 | -0.0268 | +0.0918 | 0.147 | -0.0056 +/- 0.0031 | -0.0071 +/- 0.0032 | +0.0016 +/- 0.0015 |
| `flow` | 785 | +0.0132 | 0.274 | -0.0268 | -0.0268 | +0.0918 | 0.146 | -0.0057 +/- 0.0031 | -0.0072 +/- 0.0032 | +0.0015 +/- 0.0015 |
| `ratio_chunk_25_b` | 785 | +0.0132 | 0.281 | -0.0308 | -0.0253 | +0.1017 | 0.147 | -0.0056 +/- 0.0020 | -0.0072 +/- 0.0022 | +0.0016 +/- 0.0022 |
| `ratio_full_b` | 785 | +0.0130 | 0.274 | -0.0268 | -0.0268 | +0.0898 | 0.144 | -0.0058 +/- 0.0032 | -0.0074 +/- 0.0033 | +0.0013 +/- 0.0014 |
| `ratio_cum_b` | 785 | +0.0130 | 0.274 | -0.0268 | -0.0268 | +0.0898 | 0.144 | -0.0058 +/- 0.0032 | -0.0074 +/- 0.0033 | +0.0013 +/- 0.0014 |
| `ratio_full_r05_b` | 785 | +0.0130 | 0.274 | -0.0268 | -0.0268 | +0.0898 | 0.144 | -0.0058 +/- 0.0032 | -0.0074 +/- 0.0033 | +0.0013 +/- 0.0014 |
| `ratio_level_60_b` | 785 | +0.0128 | 0.274 | -0.0268 | -0.0268 | +0.0904 | 0.142 | -0.0060 +/- 0.0032 | -0.0076 +/- 0.0032 | +0.0011 +/- 0.0015 |
| `ratio_chunk_50_b` | 785 | +0.0126 | 0.268 | -0.0288 | -0.0257 | +0.0922 | 0.140 | -0.0062 +/- 0.0028 | -0.0078 +/- 0.0029 | +0.0009 +/- 0.0017 |
| `flip` | 785 | +0.0117 | 0.273 | -0.0268 | -0.0268 | +0.0854 | 0.130 | -0.0071 +/- 0.0035 | -0.0087 +/- 0.0035 | +0.0000 +/- 0.0000 |
| `ratio_g_b` | 785 | +0.0111 | 0.264 | -0.0268 | -0.0268 | +0.0819 | 0.124 | -0.0077 +/- 0.0032 | -0.0093 +/- 0.0033 | -0.0005 +/- 0.0010 |
| `ratio_g_a` | 785 | +0.0082 | 0.250 | -0.0268 | -0.0268 | +0.0768 | 0.091 | -0.0106 +/- 0.0033 | -0.0122 +/- 0.0034 | -0.0034 +/- 0.0019 |
| `oracle` | 785 | +0.0901 | 0.460 | -0.0268 | -0.0091 | +0.3116 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_two_a` +0.0251; runner-up `ratio_full_a` by +0.0019 +/- 0.0030 (t 0.63 clustered); **15 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` +0.0251 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0063 +/- 0.0037, vs hold_6 +0.0047 +/- 0.0035, vs flip +0.0134 +/- 0.0046, capture 0.279. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.223, vs flip 0.006.

#### lane C, class unknown, 1 SOL at position 0  (n = 785)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_two_a` **<-** | 785 | +0.8341 | 0.506 | -0.0268 | +0.0032 | +0.9678 | 0.909 | +0.0059 +/- 0.0062 | +0.0042 +/- 0.0061 | +0.0145 +/- 0.0071 |
| `hold_8` *~* | 785 | +0.8335 | 0.494 | -0.0268 | -0.0019 | +0.9245 | 0.908 | +0.0053 +/- 0.0038 | +0.0036 +/- 0.0032 | +0.0139 +/- 0.0054 |
| `hold_6` *~* | 785 | +0.8300 | 0.497 | -0.0268 | -0.0011 | +0.8410 | 0.904 | +0.0017 +/- 0.0018 | +0.0000 +/- 0.0000 | +0.0103 +/- 0.0045 |
| `hold_6_lead` *~* | 785 | +0.8296 | 0.495 | -0.0268 | -0.0015 | +0.8410 | 0.904 | +0.0013 +/- 0.0017 | -0.0004 +/- 0.0006 | +0.0099 +/- 0.0044 |
| `ratio_full_a` *~* | 785 | +0.8292 | 0.516 | -0.0268 | +0.0041 | +0.8276 | 0.904 | +0.0009 +/- 0.0054 | -0.0007 +/- 0.0054 | +0.0096 +/- 0.0059 |
| `ratio_cum_a` *~* | 785 | +0.8292 | 0.516 | -0.0268 | +0.0041 | +0.8276 | 0.904 | +0.0009 +/- 0.0054 | -0.0007 +/- 0.0054 | +0.0096 +/- 0.0059 |
| `ratio_level_50_a` *~* | 785 | +0.8288 | 0.513 | -0.0268 | +0.0037 | +0.8511 | 0.903 | +0.0005 +/- 0.0056 | -0.0012 +/- 0.0055 | +0.0091 +/- 0.0062 |
| `ratio_hold6_a` *~* | 785 | +0.8287 | 0.495 | -0.0268 | -0.0019 | +0.8410 | 0.903 | +0.0004 +/- 0.0018 | -0.0012 +/- 0.0015 | +0.0091 +/- 0.0042 |
| `ratio_prop_a` *~* | 785 | +0.8286 | 0.515 | -0.0268 | +0.0041 | +0.8355 | 0.903 | +0.0004 +/- 0.0053 | -0.0013 +/- 0.0053 | +0.0090 +/- 0.0060 |
| `hold_5` *~* | 785 | +0.8283 | 0.494 | -0.0268 | -0.0020 | +0.8741 | 0.902 | +0.0000 +/- 0.0000 | -0.0017 +/- 0.0018 | +0.0086 +/- 0.0044 |
| `ratio_chunk_50_a` *~* | 785 | +0.8283 | 0.516 | -0.0268 | +0.0041 | +0.8362 | 0.902 | -0.0000 +/- 0.0053 | -0.0017 +/- 0.0053 | +0.0086 +/- 0.0060 |
| `ratio_chunk_40_a` *~* | 785 | +0.8282 | 0.516 | -0.0268 | +0.0043 | +0.8322 | 0.902 | -0.0001 +/- 0.0054 | -0.0017 +/- 0.0053 | +0.0086 +/- 0.0061 |
| `ratio_full_r05_a` *~* | 785 | +0.8281 | 0.510 | -0.0268 | +0.0036 | +0.8313 | 0.902 | -0.0001 +/- 0.0054 | -0.0018 +/- 0.0054 | +0.0085 +/- 0.0059 |
| `ratio_chunk_25_a` | 785 | +0.8278 | 0.513 | -0.0268 | +0.0037 | +0.8539 | 0.902 | -0.0005 +/- 0.0055 | -0.0021 +/- 0.0054 | +0.0082 +/- 0.0062 |
| `ratio_level_60_a` *~* | 785 | +0.8275 | 0.515 | -0.0268 | +0.0039 | +0.8441 | 0.902 | -0.0008 +/- 0.0054 | -0.0025 +/- 0.0053 | +0.0079 +/- 0.0060 |
| `hold_4` *~* | 785 | +0.8270 | 0.497 | -0.0268 | -0.0019 | +0.8708 | 0.901 | -0.0013 +/- 0.0023 | -0.0030 +/- 0.0027 | +0.0073 +/- 0.0037 |
| `ratio_two_b` *~* | 785 | +0.8269 | 0.504 | -0.0268 | +0.0031 | +0.8405 | 0.901 | -0.0014 +/- 0.0033 | -0.0031 +/- 0.0033 | +0.0072 +/- 0.0033 |
| `ratio_prop_b` *~* | 785 | +0.8237 | 0.510 | -0.0293 | +0.0042 | +0.8203 | 0.898 | -0.0046 +/- 0.0036 | -0.0062 +/- 0.0037 | +0.0041 +/- 0.0025 |
| `ratio_chunk_25_b` *~* | 785 | +0.8227 | 0.503 | -0.0308 | +0.0004 | +0.8155 | 0.896 | -0.0056 +/- 0.0027 | -0.0073 +/- 0.0029 | +0.0031 +/- 0.0027 |
| `ratio_chunk_40_b` *~* | 785 | +0.8222 | 0.507 | -0.0288 | +0.0021 | +0.8103 | 0.896 | -0.0061 +/- 0.0032 | -0.0077 +/- 0.0034 | +0.0026 +/- 0.0022 |
| `ratio_hold6_b` *~* | 785 | +0.8222 | 0.498 | -0.0268 | -0.0013 | +0.8381 | 0.896 | -0.0060 +/- 0.0032 | -0.0077 +/- 0.0032 | +0.0026 +/- 0.0030 |
| `ratio_level_50_b` *~* | 785 | +0.8217 | 0.503 | -0.0268 | +0.0031 | +0.7975 | 0.895 | -0.0066 +/- 0.0040 | -0.0083 +/- 0.0040 | +0.0020 +/- 0.0019 |
| `flow` *~* | 785 | +0.8215 | 0.503 | -0.0268 | +0.0031 | +0.7975 | 0.895 | -0.0067 +/- 0.0040 | -0.0084 +/- 0.0040 | +0.0019 +/- 0.0019 |
| `ratio_full_b` *~* | 785 | +0.8212 | 0.503 | -0.0268 | +0.0031 | +0.7541 | 0.895 | -0.0070 +/- 0.0041 | -0.0087 +/- 0.0041 | +0.0016 +/- 0.0018 |
| `ratio_cum_b` *~* | 785 | +0.8212 | 0.503 | -0.0268 | +0.0031 | +0.7541 | 0.895 | -0.0070 +/- 0.0041 | -0.0087 +/- 0.0041 | +0.0016 +/- 0.0018 |
| `ratio_full_r05_b` *~* | 785 | +0.8212 | 0.503 | -0.0268 | +0.0031 | +0.7541 | 0.895 | -0.0070 +/- 0.0041 | -0.0087 +/- 0.0041 | +0.0016 +/- 0.0018 |
| `ratio_level_60_b` *~* | 785 | +0.8211 | 0.503 | -0.0268 | +0.0031 | +0.7975 | 0.895 | -0.0071 +/- 0.0040 | -0.0088 +/- 0.0041 | +0.0015 +/- 0.0018 |
| `ratio_chunk_50_b` *~* | 785 | +0.8210 | 0.503 | -0.0288 | +0.0014 | +0.7628 | 0.895 | -0.0072 +/- 0.0036 | -0.0089 +/- 0.0037 | +0.0014 +/- 0.0021 |
| `flip` | 785 | +0.8196 | 0.506 | -0.0268 | +0.0031 | +0.7370 | 0.893 | -0.0086 +/- 0.0044 | -0.0103 +/- 0.0045 | +0.0000 +/- 0.0000 |
| `ratio_g_b` | 785 | +0.8194 | 0.504 | -0.0268 | +0.0031 | +0.7771 | 0.893 | -0.0089 +/- 0.0040 | -0.0106 +/- 0.0041 | -0.0003 +/- 0.0013 |
| `ratio_g_a` | 785 | +0.8129 | 0.503 | -0.0268 | +0.0018 | +0.8294 | 0.886 | -0.0154 +/- 0.0057 | -0.0171 +/- 0.0058 | -0.0068 +/- 0.0047 |
| `oracle` | 785 | +0.9177 | 0.603 | -0.0223 | +0.0554 | +1.3058 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_two_a` +0.8341; runner-up `hold_8` by +0.0006 +/- 0.0053 (t 0.11 clustered); **26 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` +0.8341 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0059 +/- 0.0062, vs hold_6 +0.0042 +/- 0.0061, vs flip +0.0145 +/- 0.0071, capture 0.909. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.624, vs flip 0.071.

#### lane C, class unknown, 3 SOL at position 1  (n = 785)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_two_a` **<-** | 785 | +0.0219 | 0.313 | -0.0484 | -0.0195 | +0.1588 | 0.269 | +0.0054 +/- 0.0034 | +0.0040 +/- 0.0032 | +0.0118 +/- 0.0042 |
| `ratio_full_a` *~* | 785 | +0.0205 | 0.333 | -0.0385 | -0.0188 | +0.1481 | 0.251 | +0.0039 +/- 0.0029 | +0.0025 +/- 0.0028 | +0.0103 +/- 0.0034 |
| `ratio_cum_a` *~* | 785 | +0.0205 | 0.333 | -0.0385 | -0.0188 | +0.1481 | 0.251 | +0.0039 +/- 0.0029 | +0.0025 +/- 0.0028 | +0.0103 +/- 0.0034 |
| `ratio_prop_a` *~* | 785 | +0.0199 | 0.327 | -0.0386 | -0.0193 | +0.1462 | 0.244 | +0.0034 +/- 0.0027 | +0.0019 +/- 0.0026 | +0.0097 +/- 0.0034 |
| `hold_8` *~* | 785 | +0.0197 | 0.311 | -0.0395 | -0.0193 | +0.1535 | 0.242 | +0.0032 +/- 0.0026 | +0.0017 +/- 0.0022 | +0.0095 +/- 0.0038 |
| `ratio_full_r05_a` *~* | 785 | +0.0197 | 0.329 | -0.0386 | -0.0192 | +0.1481 | 0.241 | +0.0031 +/- 0.0028 | +0.0017 +/- 0.0027 | +0.0095 +/- 0.0034 |
| `ratio_chunk_50_a` *~* | 785 | +0.0195 | 0.334 | -0.0415 | -0.0188 | +0.1462 | 0.239 | +0.0029 +/- 0.0028 | +0.0015 +/- 0.0026 | +0.0093 +/- 0.0034 |
| `ratio_level_50_a` *~* | 785 | +0.0193 | 0.326 | -0.0398 | -0.0194 | +0.1515 | 0.236 | +0.0027 +/- 0.0029 | +0.0013 +/- 0.0027 | +0.0091 +/- 0.0035 |
| `ratio_chunk_40_a` *~* | 785 | +0.0191 | 0.335 | -0.0416 | -0.0188 | +0.1588 | 0.235 | +0.0026 +/- 0.0027 | +0.0011 +/- 0.0026 | +0.0090 +/- 0.0034 |
| `ratio_level_60_a` *~* | 785 | +0.0190 | 0.329 | -0.0386 | -0.0193 | +0.1481 | 0.233 | +0.0024 +/- 0.0028 | +0.0010 +/- 0.0027 | +0.0088 +/- 0.0035 |
| `hold_6` *~* | 785 | +0.0180 | 0.306 | -0.0254 | -0.0195 | +0.1258 | 0.221 | +0.0014 +/- 0.0013 | +0.0000 +/- 0.0000 | +0.0078 +/- 0.0033 |
| `ratio_chunk_25_a` | 785 | +0.0179 | 0.322 | -0.0446 | -0.0188 | +0.1589 | 0.220 | +0.0013 +/- 0.0028 | -0.0001 +/- 0.0027 | +0.0077 +/- 0.0036 |
| `hold_6_lead` *~* | 785 | +0.0177 | 0.301 | -0.0254 | -0.0195 | +0.1258 | 0.217 | +0.0012 +/- 0.0013 | -0.0003 +/- 0.0004 | +0.0076 +/- 0.0032 |
| `ratio_hold6_a` *~* | 785 | +0.0173 | 0.306 | -0.0254 | -0.0195 | +0.1249 | 0.212 | +0.0007 +/- 0.0014 | -0.0007 +/- 0.0011 | +0.0071 +/- 0.0031 |
| `hold_5` *~* | 785 | +0.0165 | 0.288 | -0.0254 | -0.0197 | +0.1201 | 0.203 | +0.0000 +/- 0.0000 | -0.0014 +/- 0.0013 | +0.0064 +/- 0.0032 |
| `hold_4` *~* | 785 | +0.0157 | 0.287 | -0.0254 | -0.0198 | +0.1062 | 0.193 | -0.0009 +/- 0.0017 | -0.0023 +/- 0.0020 | +0.0055 +/- 0.0027 |
| `ratio_two_b` *~* | 785 | +0.0153 | 0.276 | -0.0254 | -0.0199 | +0.0921 | 0.188 | -0.0012 +/- 0.0023 | -0.0026 +/- 0.0025 | +0.0052 +/- 0.0023 |
| `ratio_prop_b` *~* | 785 | +0.0147 | 0.302 | -0.0284 | -0.0201 | +0.0976 | 0.181 | -0.0018 +/- 0.0026 | -0.0032 +/- 0.0027 | +0.0046 +/- 0.0020 |
| `ratio_chunk_25_b` | 785 | +0.0139 | 0.292 | -0.0264 | -0.0217 | +0.0955 | 0.171 | -0.0026 +/- 0.0019 | -0.0041 +/- 0.0021 | +0.0037 +/- 0.0020 |
| `ratio_chunk_40_b` | 785 | +0.0130 | 0.281 | -0.0261 | -0.0225 | +0.0912 | 0.159 | -0.0036 +/- 0.0023 | -0.0050 +/- 0.0025 | +0.0028 +/- 0.0017 |
| `ratio_chunk_50_b` | 785 | +0.0121 | 0.271 | -0.0261 | -0.0232 | +0.0893 | 0.149 | -0.0044 +/- 0.0025 | -0.0058 +/- 0.0027 | +0.0020 +/- 0.0016 |
| `ratio_hold6_b` | 785 | +0.0118 | 0.262 | -0.0254 | -0.0254 | +0.0898 | 0.145 | -0.0047 +/- 0.0023 | -0.0062 +/- 0.0024 | +0.0016 +/- 0.0021 |
| `ratio_level_50_b` | 785 | +0.0116 | 0.265 | -0.0254 | -0.0254 | +0.0849 | 0.142 | -0.0050 +/- 0.0029 | -0.0064 +/- 0.0030 | +0.0014 +/- 0.0014 |
| `flow` | 785 | +0.0115 | 0.265 | -0.0254 | -0.0254 | +0.0849 | 0.141 | -0.0051 +/- 0.0029 | -0.0065 +/- 0.0030 | +0.0013 +/- 0.0014 |
| `ratio_full_b` | 785 | +0.0113 | 0.265 | -0.0254 | -0.0254 | +0.0832 | 0.139 | -0.0052 +/- 0.0029 | -0.0067 +/- 0.0030 | +0.0011 +/- 0.0013 |
| `ratio_cum_b` | 785 | +0.0113 | 0.265 | -0.0254 | -0.0254 | +0.0832 | 0.139 | -0.0052 +/- 0.0029 | -0.0067 +/- 0.0030 | +0.0011 +/- 0.0013 |
| `ratio_full_r05_b` | 785 | +0.0113 | 0.265 | -0.0254 | -0.0254 | +0.0832 | 0.139 | -0.0052 +/- 0.0029 | -0.0067 +/- 0.0030 | +0.0011 +/- 0.0013 |
| `ratio_level_60_b` | 785 | +0.0111 | 0.265 | -0.0254 | -0.0254 | +0.0842 | 0.137 | -0.0054 +/- 0.0029 | -0.0068 +/- 0.0030 | +0.0010 +/- 0.0013 |
| `flip` | 785 | +0.0102 | 0.264 | -0.0254 | -0.0254 | +0.0780 | 0.125 | -0.0064 +/- 0.0032 | -0.0078 +/- 0.0033 | +0.0000 +/- 0.0000 |
| `ratio_g_b` | 785 | +0.0099 | 0.255 | -0.0254 | -0.0254 | +0.0767 | 0.121 | -0.0066 +/- 0.0029 | -0.0081 +/- 0.0030 | -0.0003 +/- 0.0009 |
| `ratio_g_a` | 785 | +0.0069 | 0.239 | -0.0254 | -0.0254 | +0.0754 | 0.085 | -0.0096 +/- 0.0030 | -0.0110 +/- 0.0031 | -0.0032 +/- 0.0018 |
| `oracle` | 785 | +0.0815 | 0.452 | -0.0254 | -0.0090 | +0.2885 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_two_a` +0.0219; runner-up `ratio_full_a` by +0.0015 +/- 0.0028 (t 0.53 clustered); **16 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` +0.0219 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0054 +/- 0.0034, vs hold_6 +0.0040 +/- 0.0032, vs flip +0.0118 +/- 0.0042, capture 0.269. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.276, vs flip 0.007.

#### lane C, class unknown, 3 SOL at position 0  (n = 785)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_two_a` **<-** | 785 | +0.6753 | 0.506 | -0.0254 | +0.0020 | +0.8598 | 0.901 | +0.0049 +/- 0.0054 | +0.0034 +/- 0.0053 | +0.0124 +/- 0.0062 |
| `hold_8` *~* | 785 | +0.6749 | 0.494 | -0.0254 | -0.0027 | +0.8234 | 0.900 | +0.0045 +/- 0.0033 | +0.0030 +/- 0.0029 | +0.0120 +/- 0.0048 |
| `hold_6` *~* | 785 | +0.6719 | 0.497 | -0.0254 | -0.0017 | +0.7543 | 0.896 | +0.0015 +/- 0.0016 | +0.0000 +/- 0.0000 | +0.0090 +/- 0.0040 |
| `hold_6_lead` *~* | 785 | +0.6716 | 0.495 | -0.0254 | -0.0019 | +0.7543 | 0.896 | +0.0012 +/- 0.0015 | -0.0003 +/- 0.0005 | +0.0087 +/- 0.0039 |
| `ratio_full_a` *~* | 785 | +0.6716 | 0.516 | -0.0254 | +0.0028 | +0.7375 | 0.896 | +0.0011 +/- 0.0047 | -0.0004 +/- 0.0047 | +0.0086 +/- 0.0052 |
| `ratio_cum_a` *~* | 785 | +0.6716 | 0.516 | -0.0254 | +0.0028 | +0.7375 | 0.896 | +0.0011 +/- 0.0047 | -0.0004 +/- 0.0047 | +0.0086 +/- 0.0052 |
| `ratio_level_50_a` *~* | 785 | +0.6711 | 0.513 | -0.0254 | +0.0025 | +0.7598 | 0.895 | +0.0006 +/- 0.0048 | -0.0009 +/- 0.0048 | +0.0081 +/- 0.0054 |
| `ratio_hold6_a` *~* | 785 | +0.6709 | 0.495 | -0.0254 | -0.0027 | +0.7543 | 0.895 | +0.0005 +/- 0.0016 | -0.0010 +/- 0.0013 | +0.0079 +/- 0.0037 |
| `ratio_chunk_50_a` *~* | 785 | +0.6708 | 0.518 | -0.0254 | +0.0030 | +0.7412 | 0.895 | +0.0004 +/- 0.0046 | -0.0011 +/- 0.0045 | +0.0079 +/- 0.0051 |
| `ratio_prop_a` *~* | 785 | +0.6708 | 0.516 | -0.0254 | +0.0028 | +0.7423 | 0.895 | +0.0003 +/- 0.0046 | -0.0012 +/- 0.0046 | +0.0078 +/- 0.0052 |
| `ratio_full_r05_a` *~* | 785 | +0.6706 | 0.510 | -0.0254 | +0.0024 | +0.7407 | 0.895 | +0.0002 +/- 0.0047 | -0.0013 +/- 0.0047 | +0.0076 +/- 0.0052 |
| `hold_5` *~* | 785 | +0.6704 | 0.494 | -0.0254 | -0.0028 | +0.7798 | 0.894 | +0.0000 +/- 0.0000 | -0.0015 +/- 0.0016 | +0.0075 +/- 0.0039 |
| `ratio_chunk_40_a` *~* | 785 | +0.6704 | 0.517 | -0.0254 | +0.0030 | +0.7484 | 0.894 | -0.0000 +/- 0.0046 | -0.0015 +/- 0.0045 | +0.0075 +/- 0.0052 |
| `ratio_level_60_a` *~* | 785 | +0.6701 | 0.515 | -0.0254 | +0.0026 | +0.7515 | 0.894 | -0.0004 +/- 0.0047 | -0.0019 +/- 0.0046 | +0.0071 +/- 0.0052 |
| `ratio_chunk_25_a` | 785 | +0.6697 | 0.512 | -0.0254 | +0.0025 | +0.7766 | 0.893 | -0.0008 +/- 0.0048 | -0.0023 +/- 0.0047 | +0.0067 +/- 0.0055 |
| `hold_4` *~* | 785 | +0.6693 | 0.495 | -0.0254 | -0.0027 | +0.7759 | 0.893 | -0.0011 +/- 0.0021 | -0.0026 +/- 0.0024 | +0.0064 +/- 0.0033 |
| `ratio_two_b` *~* | 785 | +0.6692 | 0.504 | -0.0254 | +0.0019 | +0.7514 | 0.893 | -0.0012 +/- 0.0029 | -0.0027 +/- 0.0030 | +0.0063 +/- 0.0029 |
| `ratio_prop_b` *~* | 785 | +0.6680 | 0.513 | -0.0255 | +0.0036 | +0.7324 | 0.891 | -0.0024 +/- 0.0033 | -0.0039 +/- 0.0033 | +0.0051 +/- 0.0023 |
| `ratio_chunk_25_b` *~* | 785 | +0.6673 | 0.511 | -0.0264 | +0.0020 | +0.7387 | 0.890 | -0.0031 +/- 0.0025 | -0.0046 +/- 0.0027 | +0.0043 +/- 0.0023 |
| `ratio_chunk_40_b` *~* | 785 | +0.6661 | 0.507 | -0.0261 | +0.0018 | +0.7261 | 0.889 | -0.0043 +/- 0.0029 | -0.0058 +/- 0.0031 | +0.0032 +/- 0.0020 |
| `ratio_hold6_b` *~* | 785 | +0.6651 | 0.498 | -0.0254 | -0.0021 | +0.7457 | 0.887 | -0.0053 +/- 0.0028 | -0.0068 +/- 0.0029 | +0.0022 +/- 0.0027 |
| `ratio_chunk_50_b` *~* | 785 | +0.6649 | 0.504 | -0.0261 | +0.0016 | +0.6834 | 0.887 | -0.0055 +/- 0.0032 | -0.0071 +/- 0.0033 | +0.0019 +/- 0.0019 |
| `ratio_level_50_b` *~* | 785 | +0.6646 | 0.503 | -0.0254 | +0.0019 | +0.7116 | 0.887 | -0.0058 +/- 0.0035 | -0.0073 +/- 0.0036 | +0.0017 +/- 0.0017 |
| `flow` *~* | 785 | +0.6645 | 0.503 | -0.0254 | +0.0019 | +0.7116 | 0.887 | -0.0059 +/- 0.0035 | -0.0074 +/- 0.0036 | +0.0016 +/- 0.0017 |
| `ratio_full_b` *~* | 785 | +0.6643 | 0.503 | -0.0254 | +0.0019 | +0.6766 | 0.886 | -0.0062 +/- 0.0036 | -0.0077 +/- 0.0036 | +0.0013 +/- 0.0016 |
| `ratio_cum_b` *~* | 785 | +0.6643 | 0.503 | -0.0254 | +0.0019 | +0.6766 | 0.886 | -0.0062 +/- 0.0036 | -0.0077 +/- 0.0036 | +0.0013 +/- 0.0016 |
| `ratio_full_r05_b` *~* | 785 | +0.6643 | 0.503 | -0.0254 | +0.0019 | +0.6766 | 0.886 | -0.0062 +/- 0.0036 | -0.0077 +/- 0.0036 | +0.0013 +/- 0.0016 |
| `ratio_level_60_b` *~* | 785 | +0.6642 | 0.503 | -0.0254 | +0.0019 | +0.7116 | 0.886 | -0.0063 +/- 0.0036 | -0.0078 +/- 0.0036 | +0.0012 +/- 0.0016 |
| `flip` *~* | 785 | +0.6630 | 0.506 | -0.0254 | +0.0019 | +0.6588 | 0.884 | -0.0075 +/- 0.0039 | -0.0090 +/- 0.0040 | +0.0000 +/- 0.0000 |
| `ratio_g_b` | 785 | +0.6629 | 0.504 | -0.0254 | +0.0019 | +0.6951 | 0.884 | -0.0075 +/- 0.0036 | -0.0090 +/- 0.0037 | -0.0000 +/- 0.0012 |
| `ratio_g_a` | 785 | +0.6571 | 0.503 | -0.0254 | +0.0008 | +0.7374 | 0.877 | -0.0133 +/- 0.0050 | -0.0148 +/- 0.0051 | -0.0059 +/- 0.0040 |
| `oracle` | 785 | +0.7496 | 0.600 | -0.0213 | +0.0495 | +1.1492 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_two_a` +0.6753; runner-up `hold_8` by +0.0004 +/- 0.0046 (t 0.09 clustered); **27 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` +0.6753 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0049 +/- 0.0054, vs hold_6 +0.0034 +/- 0.0053, vs flip +0.0124 +/- 0.0062, capture 0.901. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.642, vs flip 0.069.

Lane C class `unknown` at 1 SOL, position 1: the argmax is `ratio_two_a` at +0.0251 per SOL over 785 rows, with 15 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_two_a` at +0.0251 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0063 +/- 0.0037, vs hold_6 +0.0047 +/- 0.0035, vs flip +0.0134 +/- 0.0046, and once the 24-way search is corrected for, family-wise p 0.223 against hold_5 and 0.006 against flip - it clears flip but not hold_5 at 5%. The fixed reference points are hold_5 +0.0188 (win 0.29), hold_6 +0.0204 and flip +0.0117 (win 0.27); the ceiling `oracle` is +0.0901, and the best ratio variant captures 0.279 of it against 0.248 for the best baseline (n/a where the policy's own mean is not positive).

### 1.4 class `bad`

#### lane C, class bad, 1 SOL at position 1  (n = 716)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_two_a` **<-** | 716 | -0.0188 | 0.119 | -0.0421 | -0.0240 | +0.0070 | n/a | +0.0014 +/- 0.0025 | +0.0025 +/- 0.0020 | +0.0017 +/- 0.0045 |
| `ratio_hold6_a` *~* | 716 | -0.0194 | 0.107 | -0.0275 | -0.0241 | +0.0008 | n/a | +0.0008 +/- 0.0016 | +0.0019 +/- 0.0011 | +0.0011 +/- 0.0042 |
| `ratio_full_a` *~* | 716 | -0.0195 | 0.124 | -0.0388 | -0.0239 | +0.0096 | n/a | +0.0007 +/- 0.0021 | +0.0018 +/- 0.0018 | +0.0010 +/- 0.0039 |
| `ratio_chunk_25_a` *~* | 716 | -0.0195 | 0.116 | -0.0418 | -0.0240 | +0.0074 | n/a | +0.0008 +/- 0.0022 | +0.0019 +/- 0.0018 | +0.0011 +/- 0.0043 |
| `ratio_cum_a` *~* | 716 | -0.0195 | 0.124 | -0.0388 | -0.0239 | +0.0096 | n/a | +0.0007 +/- 0.0021 | +0.0018 +/- 0.0018 | +0.0010 +/- 0.0039 |
| `hold_6_lead` *~* | 716 | -0.0196 | 0.106 | -0.0287 | -0.0241 | +0.0004 | n/a | +0.0006 +/- 0.0016 | +0.0017 +/- 0.0010 | +0.0009 +/- 0.0042 |
| `ratio_full_r05_a` *~* | 716 | -0.0196 | 0.124 | -0.0382 | -0.0239 | +0.0096 | n/a | +0.0007 +/- 0.0021 | +0.0018 +/- 0.0018 | +0.0010 +/- 0.0039 |
| `ratio_prop_a` *~* | 716 | -0.0197 | 0.121 | -0.0406 | -0.0240 | +0.0076 | n/a | +0.0005 +/- 0.0022 | +0.0016 +/- 0.0017 | +0.0008 +/- 0.0043 |
| `ratio_chunk_40_a` *~* | 716 | -0.0198 | 0.119 | -0.0408 | -0.0240 | +0.0096 | n/a | +0.0005 +/- 0.0022 | +0.0016 +/- 0.0018 | +0.0008 +/- 0.0042 |
| `ratio_chunk_50_a` *~* | 716 | -0.0198 | 0.120 | -0.0398 | -0.0240 | +0.0096 | n/a | +0.0004 +/- 0.0022 | +0.0015 +/- 0.0018 | +0.0007 +/- 0.0041 |
| `ratio_level_60_a` *~* | 716 | -0.0198 | 0.121 | -0.0397 | -0.0240 | +0.0080 | n/a | +0.0005 +/- 0.0022 | +0.0016 +/- 0.0017 | +0.0008 +/- 0.0043 |
| `ratio_level_50_a` *~* | 716 | -0.0199 | 0.121 | -0.0406 | -0.0240 | +0.0080 | n/a | +0.0003 +/- 0.0022 | +0.0014 +/- 0.0018 | +0.0006 +/- 0.0043 |
| `hold_5` *~* | 716 | -0.0202 | 0.099 | -0.0269 | -0.0245 | -0.0006 | n/a | +0.0000 +/- 0.0000 | +0.0011 +/- 0.0014 | +0.0003 +/- 0.0045 |
| `flip` *~* | 716 | -0.0205 | 0.066 | -0.0268 | -0.0268 | -0.0071 | n/a | -0.0003 +/- 0.0045 | +0.0008 +/- 0.0047 | +0.0000 +/- 0.0000 |
| `ratio_full_b` *~* | 716 | -0.0208 | 0.071 | -0.0268 | -0.0268 | -0.0051 | n/a | -0.0005 +/- 0.0039 | +0.0006 +/- 0.0041 | -0.0002 +/- 0.0010 |
| `ratio_level_50_b` *~* | 716 | -0.0208 | 0.071 | -0.0268 | -0.0268 | -0.0051 | n/a | -0.0005 +/- 0.0039 | +0.0006 +/- 0.0041 | -0.0002 +/- 0.0010 |
| `ratio_level_60_b` *~* | 716 | -0.0208 | 0.071 | -0.0268 | -0.0268 | -0.0051 | n/a | -0.0005 +/- 0.0039 | +0.0006 +/- 0.0041 | -0.0002 +/- 0.0010 |
| `ratio_cum_b` *~* | 716 | -0.0208 | 0.071 | -0.0268 | -0.0268 | -0.0051 | n/a | -0.0005 +/- 0.0039 | +0.0006 +/- 0.0041 | -0.0002 +/- 0.0010 |
| `ratio_full_r05_b` *~* | 716 | -0.0208 | 0.071 | -0.0268 | -0.0268 | -0.0051 | n/a | -0.0005 +/- 0.0039 | +0.0006 +/- 0.0041 | -0.0002 +/- 0.0010 |
| `ratio_g_b` *~* | 716 | -0.0209 | 0.066 | -0.0268 | -0.0268 | -0.0071 | n/a | -0.0007 +/- 0.0045 | +0.0004 +/- 0.0047 | -0.0004 +/- 0.0002 |
| `flow` *~* | 716 | -0.0210 | 0.071 | -0.0268 | -0.0268 | -0.0051 | n/a | -0.0008 +/- 0.0039 | +0.0003 +/- 0.0041 | -0.0005 +/- 0.0010 |
| `ratio_hold6_b` *~* | 716 | -0.0210 | 0.075 | -0.0268 | -0.0268 | -0.0051 | n/a | -0.0008 +/- 0.0034 | +0.0003 +/- 0.0037 | -0.0005 +/- 0.0018 |
| `hold_6` *~* | 716 | -0.0213 | 0.106 | -0.0287 | -0.0241 | +0.0004 | n/a | -0.0011 +/- 0.0014 | +0.0000 +/- 0.0000 | -0.0008 +/- 0.0047 |
| `ratio_g_a` *~* | 716 | -0.0215 | 0.063 | -0.0268 | -0.0268 | -0.0080 | n/a | -0.0013 +/- 0.0045 | -0.0002 +/- 0.0047 | -0.0010 +/- 0.0004 |
| `ratio_two_b` *~* | 716 | -0.0216 | 0.082 | -0.0268 | -0.0265 | -0.0036 | n/a | -0.0014 +/- 0.0032 | -0.0003 +/- 0.0035 | -0.0011 +/- 0.0021 |
| `hold_4` *~* | 716 | -0.0218 | 0.089 | -0.0268 | -0.0242 | -0.0028 | n/a | -0.0015 +/- 0.0022 | -0.0004 +/- 0.0029 | -0.0013 +/- 0.0035 |
| `hold_8` | 716 | -0.0221 | 0.121 | -0.0336 | -0.0240 | +0.0039 | n/a | -0.0019 +/- 0.0024 | -0.0008 +/- 0.0016 | -0.0016 +/- 0.0046 |
| `ratio_chunk_50_b` *~* | 716 | -0.0229 | 0.068 | -0.0288 | -0.0282 | -0.0063 | n/a | -0.0027 +/- 0.0035 | -0.0016 +/- 0.0038 | -0.0024 +/- 0.0015 |
| `ratio_chunk_40_b` *~* | 716 | -0.0231 | 0.074 | -0.0288 | -0.0276 | -0.0053 | n/a | -0.0028 +/- 0.0032 | -0.0017 +/- 0.0036 | -0.0026 +/- 0.0017 |
| `ratio_prop_b` *~* | 716 | -0.0233 | 0.096 | -0.0358 | -0.0252 | -0.0014 | n/a | -0.0031 +/- 0.0028 | -0.0020 +/- 0.0034 | -0.0028 +/- 0.0026 |
| `ratio_chunk_25_b` | 716 | -0.0249 | 0.078 | -0.0308 | -0.0286 | -0.0059 | n/a | -0.0046 +/- 0.0026 | -0.0035 +/- 0.0030 | -0.0044 +/- 0.0021 |
| `oracle` | 716 | +0.0225 | 0.212 | -0.0268 | -0.0208 | +0.1015 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_two_a` -0.0188; runner-up `ratio_hold6_a` by +0.0006 +/- 0.0019 (t 0.32 clustered); **28 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` -0.0188 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0014 +/- 0.0025, vs hold_6 +0.0025 +/- 0.0020, vs flip +0.0017 +/- 0.0045, capture n/a. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.668, vs flip 0.834.

#### lane C, class bad, 1 SOL at position 0  (n = 716)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_two_a` **<-** | 716 | +0.0011 | 0.204 | -0.0269 | -0.0208 | +0.0504 | 0.023 | +0.0019 +/- 0.0027 | +0.0030 +/- 0.0023 | +0.0018 +/- 0.0052 |
| `ratio_chunk_25_a` *~* | 716 | +0.0002 | 0.205 | -0.0278 | -0.0208 | +0.0531 | 0.004 | +0.0011 +/- 0.0024 | +0.0021 +/- 0.0020 | +0.0009 +/- 0.0049 |
| `ratio_hold6_a` *~* | 716 | +0.0002 | 0.207 | -0.0268 | -0.0208 | +0.0344 | 0.004 | +0.0011 +/- 0.0017 | +0.0021 +/- 0.0013 | +0.0009 +/- 0.0048 |
| `hold_6_lead` *~* | 716 | -0.0000 | 0.207 | -0.0268 | -0.0208 | +0.0344 | n/a | +0.0008 +/- 0.0017 | +0.0019 +/- 0.0011 | +0.0007 +/- 0.0048 |
| `ratio_full_a` *~* | 716 | -0.0000 | 0.208 | -0.0269 | -0.0208 | +0.0531 | n/a | +0.0008 +/- 0.0023 | +0.0019 +/- 0.0020 | +0.0007 +/- 0.0044 |
| `ratio_cum_a` *~* | 716 | -0.0000 | 0.208 | -0.0269 | -0.0208 | +0.0531 | n/a | +0.0008 +/- 0.0023 | +0.0019 +/- 0.0020 | +0.0007 +/- 0.0044 |
| `ratio_prop_a` *~* | 716 | -0.0001 | 0.207 | -0.0278 | -0.0208 | +0.0504 | n/a | +0.0008 +/- 0.0023 | +0.0018 +/- 0.0019 | +0.0006 +/- 0.0049 |
| `ratio_full_r05_a` *~* | 716 | -0.0001 | 0.208 | -0.0269 | -0.0208 | +0.0531 | n/a | +0.0008 +/- 0.0023 | +0.0018 +/- 0.0020 | +0.0006 +/- 0.0044 |
| `ratio_chunk_40_a` *~* | 716 | -0.0002 | 0.204 | -0.0278 | -0.0208 | +0.0531 | n/a | +0.0007 +/- 0.0023 | +0.0017 +/- 0.0019 | +0.0005 +/- 0.0048 |
| `ratio_level_60_a` *~* | 716 | -0.0002 | 0.207 | -0.0269 | -0.0208 | +0.0504 | n/a | +0.0007 +/- 0.0024 | +0.0017 +/- 0.0019 | +0.0005 +/- 0.0049 |
| `ratio_chunk_50_a` *~* | 716 | -0.0003 | 0.205 | -0.0278 | -0.0208 | +0.0531 | n/a | +0.0005 +/- 0.0023 | +0.0016 +/- 0.0019 | +0.0004 +/- 0.0047 |
| `ratio_level_50_a` *~* | 716 | -0.0004 | 0.207 | -0.0269 | -0.0208 | +0.0504 | n/a | +0.0005 +/- 0.0024 | +0.0015 +/- 0.0019 | +0.0003 +/- 0.0049 |
| `flip` *~* | 716 | -0.0007 | 0.204 | -0.0268 | -0.0257 | +0.0415 | n/a | +0.0002 +/- 0.0051 | +0.0012 +/- 0.0054 | +0.0000 +/- 0.0000 |
| `hold_5` *~* | 716 | -0.0009 | 0.204 | -0.0268 | -0.0209 | +0.0344 | n/a | +0.0000 +/- 0.0000 | +0.0010 +/- 0.0015 | -0.0002 +/- 0.0051 |
| `ratio_g_b` *~* | 716 | -0.0011 | 0.204 | -0.0268 | -0.0257 | +0.0415 | n/a | -0.0003 +/- 0.0051 | +0.0008 +/- 0.0054 | -0.0004 +/- 0.0002 |
| `ratio_full_b` *~* | 716 | -0.0012 | 0.214 | -0.0268 | -0.0258 | +0.0415 | n/a | -0.0003 +/- 0.0044 | +0.0007 +/- 0.0047 | -0.0005 +/- 0.0011 |
| `ratio_level_50_b` *~* | 716 | -0.0012 | 0.214 | -0.0268 | -0.0258 | +0.0415 | n/a | -0.0003 +/- 0.0044 | +0.0007 +/- 0.0047 | -0.0005 +/- 0.0011 |
| `ratio_level_60_b` *~* | 716 | -0.0012 | 0.214 | -0.0268 | -0.0258 | +0.0415 | n/a | -0.0003 +/- 0.0044 | +0.0007 +/- 0.0047 | -0.0005 +/- 0.0011 |
| `ratio_cum_b` *~* | 716 | -0.0012 | 0.214 | -0.0268 | -0.0258 | +0.0415 | n/a | -0.0003 +/- 0.0044 | +0.0007 +/- 0.0047 | -0.0005 +/- 0.0011 |
| `ratio_full_r05_b` *~* | 716 | -0.0012 | 0.214 | -0.0268 | -0.0258 | +0.0415 | n/a | -0.0003 +/- 0.0044 | +0.0007 +/- 0.0047 | -0.0005 +/- 0.0011 |
| `flow` *~* | 716 | -0.0014 | 0.212 | -0.0268 | -0.0262 | +0.0415 | n/a | -0.0006 +/- 0.0044 | +0.0005 +/- 0.0047 | -0.0007 +/- 0.0012 |
| `ratio_hold6_b` *~* | 716 | -0.0015 | 0.214 | -0.0268 | -0.0262 | +0.0387 | n/a | -0.0006 +/- 0.0038 | +0.0005 +/- 0.0041 | -0.0007 +/- 0.0021 |
| `ratio_g_a` *~* | 716 | -0.0018 | 0.204 | -0.0268 | -0.0257 | +0.0401 | n/a | -0.0010 +/- 0.0051 | +0.0001 +/- 0.0054 | -0.0011 +/- 0.0004 |
| `hold_6` *~* | 716 | -0.0019 | 0.201 | -0.0269 | -0.0209 | +0.0340 | n/a | -0.0010 +/- 0.0015 | +0.0000 +/- 0.0000 | -0.0012 +/- 0.0054 |
| `ratio_two_b` *~* | 716 | -0.0023 | 0.214 | -0.0268 | -0.0209 | +0.0344 | n/a | -0.0015 +/- 0.0035 | -0.0004 +/- 0.0039 | -0.0016 +/- 0.0024 |
| `hold_8` *~* | 716 | -0.0025 | 0.201 | -0.0269 | -0.0208 | +0.0433 | n/a | -0.0016 +/- 0.0025 | -0.0006 +/- 0.0017 | -0.0018 +/- 0.0052 |
| `hold_4` *~* | 716 | -0.0026 | 0.204 | -0.0268 | -0.0209 | +0.0344 | n/a | -0.0017 +/- 0.0024 | -0.0007 +/- 0.0032 | -0.0019 +/- 0.0040 |
| `ratio_chunk_50_b` *~* | 716 | -0.0034 | 0.191 | -0.0288 | -0.0257 | +0.0325 | n/a | -0.0026 +/- 0.0039 | -0.0015 +/- 0.0043 | -0.0027 +/- 0.0017 |
| `ratio_chunk_40_b` *~* | 716 | -0.0037 | 0.194 | -0.0288 | -0.0251 | +0.0324 | n/a | -0.0028 +/- 0.0036 | -0.0018 +/- 0.0041 | -0.0030 +/- 0.0020 |
| `ratio_prop_b` *~* | 716 | -0.0041 | 0.201 | -0.0358 | -0.0223 | +0.0475 | n/a | -0.0033 +/- 0.0032 | -0.0022 +/- 0.0038 | -0.0034 +/- 0.0029 |
| `ratio_chunk_25_b` *~* | 716 | -0.0055 | 0.180 | -0.0308 | -0.0260 | +0.0304 | n/a | -0.0046 +/- 0.0029 | -0.0036 +/- 0.0034 | -0.0048 +/- 0.0025 |
| `oracle` | 716 | +0.0453 | 0.317 | -0.0268 | -0.0158 | +0.1591 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_two_a` +0.0011; runner-up `ratio_hold6_a` by +0.0009 +/- 0.0022 (t 0.4 clustered); **30 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` +0.0011 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0019 +/- 0.0027, vs hold_6 +0.0030 +/- 0.0023, vs flip +0.0018 +/- 0.0052, capture 0.023. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.634, vs flip 0.847.

#### lane C, class bad, 3 SOL at position 1  (n = 716)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_two_a` **<-** | 716 | -0.0186 | 0.116 | -0.0394 | -0.0228 | +0.0059 | n/a | +0.0011 +/- 0.0022 | +0.0021 +/- 0.0018 | +0.0011 +/- 0.0043 |
| `ratio_chunk_25_a` *~* | 716 | -0.0188 | 0.116 | -0.0388 | -0.0228 | +0.0070 | n/a | +0.0008 +/- 0.0020 | +0.0018 +/- 0.0016 | +0.0009 +/- 0.0041 |
| `ratio_hold6_a` *~* | 716 | -0.0189 | 0.101 | -0.0260 | -0.0230 | -0.0000 | n/a | +0.0008 +/- 0.0015 | +0.0018 +/- 0.0010 | +0.0008 +/- 0.0039 |
| `hold_6_lead` *~* | 716 | -0.0191 | 0.099 | -0.0272 | -0.0229 | -0.0003 | n/a | +0.0006 +/- 0.0014 | +0.0016 +/- 0.0009 | +0.0006 +/- 0.0039 |
| `ratio_full_a` *~* | 716 | -0.0192 | 0.121 | -0.0364 | -0.0228 | +0.0079 | n/a | +0.0004 +/- 0.0019 | +0.0015 +/- 0.0016 | +0.0005 +/- 0.0038 |
| `ratio_cum_a` *~* | 716 | -0.0192 | 0.121 | -0.0364 | -0.0228 | +0.0079 | n/a | +0.0004 +/- 0.0019 | +0.0015 +/- 0.0016 | +0.0005 +/- 0.0038 |
| `ratio_full_r05_a` *~* | 716 | -0.0192 | 0.121 | -0.0358 | -0.0228 | +0.0079 | n/a | +0.0004 +/- 0.0019 | +0.0015 +/- 0.0016 | +0.0005 +/- 0.0038 |
| `ratio_prop_a` *~* | 716 | -0.0193 | 0.119 | -0.0381 | -0.0228 | +0.0068 | n/a | +0.0003 +/- 0.0020 | +0.0014 +/- 0.0015 | +0.0004 +/- 0.0041 |
| `ratio_chunk_40_a` *~* | 716 | -0.0194 | 0.116 | -0.0382 | -0.0228 | +0.0079 | n/a | +0.0002 +/- 0.0019 | +0.0013 +/- 0.0015 | +0.0003 +/- 0.0040 |
| `ratio_level_60_a` *~* | 716 | -0.0194 | 0.119 | -0.0372 | -0.0228 | +0.0069 | n/a | +0.0002 +/- 0.0020 | +0.0012 +/- 0.0015 | +0.0003 +/- 0.0041 |
| `ratio_chunk_50_a` *~* | 716 | -0.0195 | 0.119 | -0.0372 | -0.0228 | +0.0079 | n/a | +0.0002 +/- 0.0019 | +0.0012 +/- 0.0015 | +0.0003 +/- 0.0039 |
| `ratio_level_50_a` *~* | 716 | -0.0195 | 0.119 | -0.0381 | -0.0228 | +0.0069 | n/a | +0.0001 +/- 0.0020 | +0.0011 +/- 0.0015 | +0.0002 +/- 0.0041 |
| `hold_5` *~* | 716 | -0.0196 | 0.095 | -0.0255 | -0.0233 | -0.0013 | n/a | +0.0000 +/- 0.0000 | +0.0010 +/- 0.0013 | +0.0001 +/- 0.0042 |
| `flip` *~* | 716 | -0.0197 | 0.064 | -0.0254 | -0.0254 | -0.0073 | n/a | -0.0001 +/- 0.0042 | +0.0010 +/- 0.0043 | +0.0000 +/- 0.0000 |
| `ratio_full_b` *~* | 716 | -0.0199 | 0.070 | -0.0254 | -0.0254 | -0.0054 | n/a | -0.0003 +/- 0.0036 | +0.0007 +/- 0.0038 | -0.0002 +/- 0.0009 |
| `ratio_level_50_b` *~* | 716 | -0.0199 | 0.070 | -0.0254 | -0.0254 | -0.0054 | n/a | -0.0003 +/- 0.0036 | +0.0007 +/- 0.0038 | -0.0002 +/- 0.0009 |
| `ratio_level_60_b` *~* | 716 | -0.0199 | 0.070 | -0.0254 | -0.0254 | -0.0054 | n/a | -0.0003 +/- 0.0036 | +0.0007 +/- 0.0038 | -0.0002 +/- 0.0009 |
| `ratio_g_b` *~* | 716 | -0.0199 | 0.064 | -0.0254 | -0.0254 | -0.0073 | n/a | -0.0002 +/- 0.0042 | +0.0008 +/- 0.0043 | -0.0002 +/- 0.0001 |
| `ratio_cum_b` *~* | 716 | -0.0199 | 0.070 | -0.0254 | -0.0254 | -0.0054 | n/a | -0.0003 +/- 0.0036 | +0.0007 +/- 0.0038 | -0.0002 +/- 0.0009 |
| `ratio_full_r05_b` *~* | 716 | -0.0199 | 0.070 | -0.0254 | -0.0254 | -0.0054 | n/a | -0.0003 +/- 0.0036 | +0.0007 +/- 0.0038 | -0.0002 +/- 0.0009 |
| `flow` *~* | 716 | -0.0202 | 0.070 | -0.0254 | -0.0254 | -0.0054 | n/a | -0.0005 +/- 0.0036 | +0.0005 +/- 0.0038 | -0.0005 +/- 0.0009 |
| `ratio_hold6_b` *~* | 716 | -0.0202 | 0.073 | -0.0254 | -0.0254 | -0.0054 | n/a | -0.0006 +/- 0.0031 | +0.0005 +/- 0.0034 | -0.0005 +/- 0.0016 |
| `ratio_prop_b` *~* | 716 | -0.0204 | 0.092 | -0.0284 | -0.0232 | -0.0014 | n/a | -0.0008 +/- 0.0026 | +0.0002 +/- 0.0030 | -0.0007 +/- 0.0024 |
| `ratio_g_a` *~* | 716 | -0.0205 | 0.061 | -0.0254 | -0.0254 | -0.0080 | n/a | -0.0008 +/- 0.0041 | +0.0002 +/- 0.0043 | -0.0008 +/- 0.0003 |
| `hold_6` *~* | 716 | -0.0207 | 0.099 | -0.0272 | -0.0229 | -0.0003 | n/a | -0.0010 +/- 0.0013 | +0.0000 +/- 0.0000 | -0.0010 +/- 0.0043 |
| `ratio_chunk_40_b` *~* | 716 | -0.0208 | 0.075 | -0.0261 | -0.0250 | -0.0045 | n/a | -0.0012 +/- 0.0029 | -0.0002 +/- 0.0032 | -0.0011 +/- 0.0017 |
| `ratio_chunk_50_b` *~* | 716 | -0.0209 | 0.071 | -0.0261 | -0.0258 | -0.0054 | n/a | -0.0013 +/- 0.0031 | -0.0002 +/- 0.0034 | -0.0012 +/- 0.0015 |
| `hold_4` *~* | 716 | -0.0210 | 0.085 | -0.0254 | -0.0230 | -0.0034 | n/a | -0.0014 +/- 0.0020 | -0.0003 +/- 0.0026 | -0.0013 +/- 0.0032 |
| `ratio_two_b` *~* | 716 | -0.0210 | 0.078 | -0.0254 | -0.0251 | -0.0039 | n/a | -0.0014 +/- 0.0028 | -0.0003 +/- 0.0031 | -0.0013 +/- 0.0021 |
| `ratio_chunk_25_b` *~* | 716 | -0.0211 | 0.082 | -0.0264 | -0.0247 | -0.0037 | n/a | -0.0015 +/- 0.0023 | -0.0004 +/- 0.0026 | -0.0014 +/- 0.0022 |
| `hold_8` *~* | 716 | -0.0214 | 0.117 | -0.0316 | -0.0228 | +0.0028 | n/a | -0.0017 +/- 0.0022 | -0.0007 +/- 0.0015 | -0.0017 +/- 0.0042 |
| `oracle` | 716 | +0.0194 | 0.209 | -0.0254 | -0.0199 | +0.0918 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_two_a` -0.0186; runner-up `ratio_chunk_25_a` by +0.0003 +/- 0.0006 (t 0.45 clustered); **30 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` -0.0186 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0011 +/- 0.0022, vs hold_6 +0.0021 +/- 0.0018, vs flip +0.0011 +/- 0.0043, capture n/a. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.712, vs flip 0.870.

#### lane C, class bad, 3 SOL at position 0  (n = 716)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_two_a` **<-** | 716 | -0.0005 | 0.198 | -0.0255 | -0.0199 | +0.0455 | n/a | +0.0014 +/- 0.0024 | +0.0024 +/- 0.0020 | +0.0011 +/- 0.0049 |
| `ratio_chunk_25_a` *~* | 716 | -0.0008 | 0.197 | -0.0257 | -0.0199 | +0.0477 | n/a | +0.0011 +/- 0.0021 | +0.0020 +/- 0.0017 | +0.0007 +/- 0.0046 |
| `ratio_hold6_a` *~* | 716 | -0.0009 | 0.203 | -0.0254 | -0.0199 | +0.0306 | n/a | +0.0010 +/- 0.0016 | +0.0020 +/- 0.0012 | +0.0006 +/- 0.0043 |
| `hold_6_lead` *~* | 716 | -0.0011 | 0.203 | -0.0254 | -0.0199 | +0.0306 | n/a | +0.0007 +/- 0.0015 | +0.0017 +/- 0.0011 | +0.0004 +/- 0.0043 |
| `ratio_full_a` *~* | 716 | -0.0014 | 0.203 | -0.0255 | -0.0199 | +0.0477 | n/a | +0.0005 +/- 0.0020 | +0.0015 +/- 0.0017 | +0.0002 +/- 0.0042 |
| `ratio_prop_a` *~* | 716 | -0.0014 | 0.197 | -0.0257 | -0.0199 | +0.0455 | n/a | +0.0005 +/- 0.0020 | +0.0015 +/- 0.0016 | +0.0002 +/- 0.0047 |
| `ratio_cum_a` *~* | 716 | -0.0014 | 0.203 | -0.0255 | -0.0199 | +0.0477 | n/a | +0.0005 +/- 0.0020 | +0.0015 +/- 0.0017 | +0.0002 +/- 0.0042 |
| `ratio_full_r05_a` *~* | 716 | -0.0014 | 0.203 | -0.0255 | -0.0199 | +0.0477 | n/a | +0.0005 +/- 0.0020 | +0.0015 +/- 0.0017 | +0.0002 +/- 0.0042 |
| `flip` *~* | 716 | -0.0016 | 0.201 | -0.0254 | -0.0243 | +0.0373 | n/a | +0.0003 +/- 0.0047 | +0.0013 +/- 0.0049 | +0.0000 +/- 0.0000 |
| `ratio_chunk_40_a` *~* | 716 | -0.0016 | 0.196 | -0.0257 | -0.0199 | +0.0467 | n/a | +0.0003 +/- 0.0020 | +0.0013 +/- 0.0016 | +0.0000 +/- 0.0045 |
| `ratio_chunk_50_a` *~* | 716 | -0.0016 | 0.198 | -0.0257 | -0.0199 | +0.0467 | n/a | +0.0003 +/- 0.0020 | +0.0013 +/- 0.0016 | -0.0001 +/- 0.0044 |
| `ratio_level_60_a` *~* | 716 | -0.0016 | 0.201 | -0.0255 | -0.0199 | +0.0455 | n/a | +0.0003 +/- 0.0021 | +0.0013 +/- 0.0016 | -0.0000 +/- 0.0047 |
| `ratio_level_50_a` *~* | 716 | -0.0017 | 0.201 | -0.0255 | -0.0199 | +0.0455 | n/a | +0.0002 +/- 0.0021 | +0.0012 +/- 0.0016 | -0.0001 +/- 0.0047 |
| `ratio_g_b` *~* | 716 | -0.0018 | 0.201 | -0.0254 | -0.0243 | +0.0373 | n/a | +0.0001 +/- 0.0047 | +0.0011 +/- 0.0049 | -0.0002 +/- 0.0001 |
| `hold_5` *~* | 716 | -0.0019 | 0.201 | -0.0254 | -0.0200 | +0.0306 | n/a | +0.0000 +/- 0.0000 | +0.0010 +/- 0.0014 | -0.0003 +/- 0.0047 |
| `ratio_full_b` *~* | 716 | -0.0020 | 0.211 | -0.0254 | -0.0245 | +0.0373 | n/a | -0.0001 +/- 0.0040 | +0.0009 +/- 0.0043 | -0.0004 +/- 0.0011 |
| `ratio_level_50_b` *~* | 716 | -0.0020 | 0.211 | -0.0254 | -0.0245 | +0.0373 | n/a | -0.0001 +/- 0.0040 | +0.0009 +/- 0.0043 | -0.0004 +/- 0.0011 |
| `ratio_level_60_b` *~* | 716 | -0.0020 | 0.211 | -0.0254 | -0.0245 | +0.0373 | n/a | -0.0001 +/- 0.0040 | +0.0009 +/- 0.0043 | -0.0004 +/- 0.0011 |
| `ratio_cum_b` *~* | 716 | -0.0020 | 0.211 | -0.0254 | -0.0245 | +0.0373 | n/a | -0.0001 +/- 0.0040 | +0.0009 +/- 0.0043 | -0.0004 +/- 0.0011 |
| `ratio_full_r05_b` *~* | 716 | -0.0020 | 0.211 | -0.0254 | -0.0245 | +0.0373 | n/a | -0.0001 +/- 0.0040 | +0.0009 +/- 0.0043 | -0.0004 +/- 0.0011 |
| `flow` *~* | 716 | -0.0022 | 0.209 | -0.0254 | -0.0249 | +0.0373 | n/a | -0.0003 +/- 0.0040 | +0.0006 +/- 0.0043 | -0.0007 +/- 0.0011 |
| `ratio_hold6_b` *~* | 716 | -0.0023 | 0.212 | -0.0254 | -0.0249 | +0.0345 | n/a | -0.0004 +/- 0.0035 | +0.0006 +/- 0.0037 | -0.0007 +/- 0.0019 |
| `ratio_g_a` *~* | 716 | -0.0024 | 0.201 | -0.0254 | -0.0243 | +0.0359 | n/a | -0.0005 +/- 0.0047 | +0.0005 +/- 0.0049 | -0.0009 +/- 0.0004 |
| `ratio_prop_b` *~* | 716 | -0.0028 | 0.194 | -0.0284 | -0.0207 | +0.0431 | n/a | -0.0009 +/- 0.0029 | +0.0001 +/- 0.0034 | -0.0013 +/- 0.0026 |
| `hold_6` *~* | 716 | -0.0029 | 0.197 | -0.0255 | -0.0200 | +0.0302 | n/a | -0.0010 +/- 0.0014 | +0.0000 +/- 0.0000 | -0.0013 +/- 0.0049 |
| `ratio_chunk_40_b` *~* | 716 | -0.0030 | 0.193 | -0.0261 | -0.0226 | +0.0299 | n/a | -0.0011 +/- 0.0033 | -0.0001 +/- 0.0036 | -0.0015 +/- 0.0019 |
| `ratio_chunk_50_b` *~* | 716 | -0.0031 | 0.191 | -0.0261 | -0.0232 | +0.0303 | n/a | -0.0012 +/- 0.0035 | -0.0002 +/- 0.0038 | -0.0015 +/- 0.0017 |
| `ratio_chunk_25_b` *~* | 716 | -0.0033 | 0.191 | -0.0264 | -0.0221 | +0.0296 | n/a | -0.0014 +/- 0.0026 | -0.0004 +/- 0.0029 | -0.0017 +/- 0.0025 |
| `ratio_two_b` *~* | 716 | -0.0033 | 0.209 | -0.0254 | -0.0200 | +0.0306 | n/a | -0.0014 +/- 0.0031 | -0.0005 +/- 0.0034 | -0.0018 +/- 0.0024 |
| `hold_4` *~* | 716 | -0.0034 | 0.201 | -0.0254 | -0.0200 | +0.0306 | n/a | -0.0015 +/- 0.0022 | -0.0005 +/- 0.0029 | -0.0018 +/- 0.0037 |
| `hold_8` *~* | 716 | -0.0034 | 0.198 | -0.0255 | -0.0199 | +0.0387 | n/a | -0.0015 +/- 0.0023 | -0.0006 +/- 0.0016 | -0.0019 +/- 0.0048 |
| `oracle` | 716 | +0.0399 | 0.316 | -0.0254 | -0.0154 | +0.1446 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_two_a` -0.0005; runner-up `ratio_chunk_25_a` by +0.0004 +/- 0.0007 (t 0.53 clustered); **30 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` -0.0005 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0014 +/- 0.0024, vs hold_6 +0.0024 +/- 0.0020, vs flip +0.0011 +/- 0.0049, capture n/a. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.676, vs flip 0.885.

Lane C class `bad` at 1 SOL, position 1: the argmax is `ratio_two_a` at -0.0188 per SOL over 716 rows, with 28 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_two_a` at -0.0188 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0014 +/- 0.0025, vs hold_6 +0.0025 +/- 0.0020, vs flip +0.0017 +/- 0.0045, and once the 24-way search is corrected for, family-wise p 0.668 against hold_5 and 0.834 against flip - it clears neither at 5%. The fixed reference points are hold_5 -0.0202 (win 0.10), hold_6 -0.0213 and flip -0.0205 (win 0.07); the ceiling `oracle` is +0.0225, and the best ratio variant captures n/a of it against n/a for the best baseline (n/a where the policy's own mean is not positive).

### 1.5 class `all`  (ROLLUP - the union of good/mid/unknown/bad, not extra evidence)

#### lane C, class all, 1 SOL at position 1  (n = 2849)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_5` **<-** | 2849 | +0.0183 | 0.340 | -0.0441 | -0.0205 | +0.1597 | 0.161 | +0.0000 +/- 0.0000 | +0.0018 +/- 0.0013 | +0.0048 +/- 0.0028 |
| `ratio_full_a` *~* | 2849 | +0.0178 | 0.363 | -0.0711 | -0.0198 | +0.1725 | 0.156 | -0.0005 +/- 0.0019 | +0.0013 +/- 0.0018 | +0.0043 +/- 0.0026 |
| `ratio_cum_a` *~* | 2849 | +0.0178 | 0.363 | -0.0711 | -0.0198 | +0.1725 | 0.156 | -0.0005 +/- 0.0019 | +0.0013 +/- 0.0018 | +0.0043 +/- 0.0026 |
| `ratio_level_50_a` *~* | 2849 | +0.0176 | 0.360 | -0.0751 | -0.0201 | +0.1682 | 0.154 | -0.0007 +/- 0.0018 | +0.0011 +/- 0.0016 | +0.0041 +/- 0.0026 |
| `ratio_full_r05_a` *~* | 2849 | +0.0174 | 0.362 | -0.0731 | -0.0201 | +0.1725 | 0.153 | -0.0008 +/- 0.0019 | +0.0009 +/- 0.0018 | +0.0040 +/- 0.0026 |
| `ratio_prop_a` *~* | 2849 | +0.0173 | 0.359 | -0.0748 | -0.0201 | +0.1682 | 0.152 | -0.0010 +/- 0.0018 | +0.0008 +/- 0.0016 | +0.0038 +/- 0.0026 |
| `ratio_level_60_a` *~* | 2849 | +0.0173 | 0.361 | -0.0739 | -0.0201 | +0.1672 | 0.152 | -0.0009 +/- 0.0018 | +0.0008 +/- 0.0017 | +0.0039 +/- 0.0026 |
| `hold_4` *~* | 2849 | +0.0169 | 0.336 | -0.0269 | -0.0205 | +0.1497 | 0.148 | -0.0014 +/- 0.0012 | +0.0004 +/- 0.0019 | +0.0034 +/- 0.0026 |
| `ratio_hold6_a` *~* | 2849 | +0.0168 | 0.346 | -0.0563 | -0.0204 | +0.1597 | 0.147 | -0.0015 +/- 0.0012 | +0.0003 +/- 0.0009 | +0.0033 +/- 0.0026 |
| `hold_6_lead` *~* | 2849 | +0.0167 | 0.338 | -0.0654 | -0.0206 | +0.1605 | 0.146 | -0.0016 +/- 0.0014 | +0.0002 +/- 0.0007 | +0.0032 +/- 0.0027 |
| `hold_6` *~* | 2849 | +0.0165 | 0.340 | -0.0682 | -0.0206 | +0.1633 | 0.145 | -0.0018 +/- 0.0013 | +0.0000 +/- 0.0000 | +0.0030 +/- 0.0028 |
| `ratio_chunk_50_a` *~* | 2849 | +0.0160 | 0.357 | -0.0781 | -0.0204 | +0.1689 | 0.140 | -0.0023 +/- 0.0021 | -0.0005 +/- 0.0017 | +0.0025 +/- 0.0027 |
| `hold_8` *~* | 2849 | +0.0154 | 0.336 | -0.0886 | -0.0207 | +0.1797 | 0.135 | -0.0029 +/- 0.0020 | -0.0011 +/- 0.0014 | +0.0019 +/- 0.0028 |
| `ratio_two_a` *~* | 2849 | +0.0154 | 0.333 | -0.0915 | -0.0208 | +0.1734 | 0.135 | -0.0029 +/- 0.0027 | -0.0011 +/- 0.0022 | +0.0019 +/- 0.0033 |
| `ratio_chunk_40_a` *~* | 2849 | +0.0153 | 0.352 | -0.0844 | -0.0204 | +0.1709 | 0.134 | -0.0030 +/- 0.0022 | -0.0012 +/- 0.0018 | +0.0018 +/- 0.0028 |
| `ratio_hold6_b` *~* | 2849 | +0.0143 | 0.331 | -0.0268 | -0.0211 | +0.1192 | 0.126 | -0.0040 +/- 0.0022 | -0.0022 +/- 0.0021 | +0.0008 +/- 0.0016 |
| `ratio_chunk_25_a` *~* | 2849 | +0.0142 | 0.344 | -0.0859 | -0.0206 | +0.1713 | 0.125 | -0.0041 +/- 0.0024 | -0.0023 +/- 0.0019 | +0.0007 +/- 0.0029 |
| `ratio_two_b` *~* | 2849 | +0.0142 | 0.339 | -0.0268 | -0.0198 | +0.1219 | 0.125 | -0.0041 +/- 0.0022 | -0.0023 +/- 0.0021 | +0.0008 +/- 0.0017 |
| `flip` *~* | 2849 | +0.0135 | 0.335 | -0.0268 | -0.0203 | +0.1050 | 0.118 | -0.0048 +/- 0.0028 | -0.0030 +/- 0.0028 | +0.0000 +/- 0.0000 |
| `ratio_cum_b` *~* | 2849 | +0.0134 | 0.335 | -0.0268 | -0.0204 | +0.1100 | 0.117 | -0.0049 +/- 0.0026 | -0.0031 +/- 0.0025 | -0.0001 +/- 0.0011 |
| `ratio_full_b` *~* | 2849 | +0.0133 | 0.335 | -0.0268 | -0.0204 | +0.1096 | 0.117 | -0.0050 +/- 0.0026 | -0.0032 +/- 0.0025 | -0.0002 +/- 0.0011 |
| `ratio_full_r05_b` *~* | 2849 | +0.0133 | 0.335 | -0.0268 | -0.0204 | +0.1096 | 0.117 | -0.0050 +/- 0.0026 | -0.0032 +/- 0.0025 | -0.0002 +/- 0.0011 |
| `ratio_level_50_b` *~* | 2849 | +0.0132 | 0.335 | -0.0268 | -0.0204 | +0.1092 | 0.116 | -0.0051 +/- 0.0026 | -0.0033 +/- 0.0025 | -0.0003 +/- 0.0011 |
| `flow` | 2849 | +0.0131 | 0.335 | -0.0268 | -0.0204 | +0.1100 | 0.115 | -0.0052 +/- 0.0026 | -0.0034 +/- 0.0025 | -0.0003 +/- 0.0011 |
| `ratio_prop_b` | 2849 | +0.0131 | 0.360 | -0.0358 | -0.0170 | +0.1193 | 0.115 | -0.0052 +/- 0.0022 | -0.0034 +/- 0.0022 | -0.0004 +/- 0.0016 |
| `ratio_level_60_b` | 2849 | +0.0131 | 0.335 | -0.0268 | -0.0203 | +0.1086 | 0.115 | -0.0052 +/- 0.0026 | -0.0034 +/- 0.0025 | -0.0004 +/- 0.0011 |
| `ratio_g_b` | 2849 | +0.0130 | 0.326 | -0.0268 | -0.0207 | +0.1009 | 0.114 | -0.0053 +/- 0.0026 | -0.0035 +/- 0.0027 | -0.0005 +/- 0.0008 |
| `ratio_chunk_40_b` | 2849 | +0.0125 | 0.337 | -0.0288 | -0.0214 | +0.1188 | 0.110 | -0.0058 +/- 0.0020 | -0.0040 +/- 0.0021 | -0.0010 +/- 0.0013 |
| `ratio_chunk_50_b` | 2849 | +0.0120 | 0.331 | -0.0288 | -0.0220 | +0.1120 | 0.105 | -0.0063 +/- 0.0023 | -0.0045 +/- 0.0023 | -0.0015 +/- 0.0013 |
| `ratio_chunk_25_b` | 2849 | +0.0115 | 0.332 | -0.0308 | -0.0231 | +0.1270 | 0.101 | -0.0067 +/- 0.0016 | -0.0050 +/- 0.0017 | -0.0019 +/- 0.0016 |
| `ratio_g_a` | 2849 | +0.0109 | 0.303 | -0.0268 | -0.0212 | +0.0945 | 0.096 | -0.0074 +/- 0.0025 | -0.0056 +/- 0.0026 | -0.0026 +/- 0.0011 |
| `oracle` | 2849 | +0.1139 | 0.528 | -0.0268 | +0.0057 | +0.3898 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_5` +0.0183; runner-up `ratio_cum_a` by +0.0005 +/- 0.0019 (t 0.26 clustered); **22 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_a` +0.0178 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0005 +/- 0.0019, vs hold_6 +0.0013 +/- 0.0018, vs flip +0.0043 +/- 0.0026, capture 0.156. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.932, vs flip 0.137.

#### lane C, class all, 1 SOL at position 0  (n = 2849)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_5` **<-** | 2849 | +0.3465 | 0.580 | -0.0268 | +0.0334 | +0.5541 | 0.746 | +0.0000 +/- 0.0000 | +0.0021 +/- 0.0015 | +0.0066 +/- 0.0043 |
| `ratio_level_50_a` *~* | 2849 | +0.3451 | 0.587 | -0.0268 | +0.0371 | +0.5502 | 0.743 | -0.0015 +/- 0.0025 | +0.0007 +/- 0.0024 | +0.0051 +/- 0.0042 |
| `ratio_cum_a` *~* | 2849 | +0.3450 | 0.588 | -0.0268 | +0.0379 | +0.5507 | 0.743 | -0.0016 +/- 0.0026 | +0.0005 +/- 0.0025 | +0.0050 +/- 0.0041 |
| `hold_4` *~* | 2849 | +0.3449 | 0.587 | -0.0268 | +0.0363 | +0.5423 | 0.742 | -0.0016 +/- 0.0015 | +0.0005 +/- 0.0024 | +0.0049 +/- 0.0041 |
| `ratio_full_a` *~* | 2849 | +0.3448 | 0.588 | -0.0268 | +0.0379 | +0.5507 | 0.742 | -0.0017 +/- 0.0026 | +0.0004 +/- 0.0025 | +0.0048 +/- 0.0041 |
| `ratio_prop_a` *~* | 2849 | +0.3447 | 0.587 | -0.0268 | +0.0368 | +0.5485 | 0.742 | -0.0018 +/- 0.0025 | +0.0003 +/- 0.0023 | +0.0048 +/- 0.0042 |
| `ratio_hold6_a` *~* | 2849 | +0.3447 | 0.580 | -0.0268 | +0.0322 | +0.5559 | 0.742 | -0.0018 +/- 0.0015 | +0.0003 +/- 0.0012 | +0.0048 +/- 0.0041 |
| `hold_6_lead` *~* | 2849 | +0.3446 | 0.578 | -0.0268 | +0.0295 | +0.5657 | 0.742 | -0.0020 +/- 0.0017 | +0.0002 +/- 0.0009 | +0.0046 +/- 0.0042 |
| `ratio_level_60_a` *~* | 2849 | +0.3445 | 0.587 | -0.0268 | +0.0377 | +0.5493 | 0.741 | -0.0021 +/- 0.0025 | +0.0000 +/- 0.0024 | +0.0045 +/- 0.0042 |
| `hold_6` *~* | 2849 | +0.3444 | 0.574 | -0.0268 | +0.0276 | +0.5685 | 0.741 | -0.0021 +/- 0.0015 | +0.0000 +/- 0.0000 | +0.0045 +/- 0.0043 |
| `ratio_full_r05_a` *~* | 2849 | +0.3444 | 0.586 | -0.0268 | +0.0375 | +0.5507 | 0.741 | -0.0021 +/- 0.0026 | -0.0000 +/- 0.0025 | +0.0044 +/- 0.0041 |
| `hold_8` *~* | 2849 | +0.3435 | 0.562 | -0.0268 | +0.0222 | +0.5674 | 0.740 | -0.0030 +/- 0.0025 | -0.0009 +/- 0.0018 | +0.0036 +/- 0.0044 |
| `ratio_chunk_50_a` *~* | 2849 | +0.3432 | 0.585 | -0.0268 | +0.0341 | +0.5565 | 0.739 | -0.0033 +/- 0.0027 | -0.0012 +/- 0.0024 | +0.0033 +/- 0.0043 |
| `ratio_two_a` *~* | 2849 | +0.3431 | 0.574 | -0.0268 | +0.0267 | +0.5550 | 0.739 | -0.0034 +/- 0.0035 | -0.0013 +/- 0.0029 | +0.0032 +/- 0.0049 |
| `ratio_chunk_40_a` *~* | 2849 | +0.3428 | 0.583 | -0.0268 | +0.0330 | +0.5533 | 0.738 | -0.0038 +/- 0.0029 | -0.0017 +/- 0.0025 | +0.0028 +/- 0.0044 |
| `ratio_hold6_b` *~* | 2849 | +0.3427 | 0.599 | -0.0268 | +0.0410 | +0.5145 | 0.738 | -0.0038 +/- 0.0027 | -0.0017 +/- 0.0027 | +0.0027 +/- 0.0032 |
| `ratio_two_b` *~* | 2849 | +0.3421 | 0.602 | -0.0268 | +0.0410 | +0.5108 | 0.736 | -0.0044 +/- 0.0027 | -0.0023 +/- 0.0026 | +0.0021 +/- 0.0033 |
| `ratio_g_b` *~* | 2849 | +0.3416 | 0.610 | -0.0268 | +0.0547 | +0.4733 | 0.735 | -0.0050 +/- 0.0034 | -0.0029 +/- 0.0035 | +0.0016 +/- 0.0025 |
| `ratio_cum_b` *~* | 2849 | +0.3415 | 0.608 | -0.0268 | +0.0496 | +0.4807 | 0.735 | -0.0050 +/- 0.0031 | -0.0029 +/- 0.0032 | +0.0015 +/- 0.0027 |
| `ratio_chunk_25_a` *~* | 2849 | +0.3414 | 0.581 | -0.0268 | +0.0299 | +0.5534 | 0.735 | -0.0051 +/- 0.0031 | -0.0030 +/- 0.0026 | +0.0014 +/- 0.0045 |
| `ratio_full_b` *~* | 2849 | +0.3413 | 0.608 | -0.0268 | +0.0496 | +0.4807 | 0.735 | -0.0052 +/- 0.0031 | -0.0031 +/- 0.0031 | +0.0013 +/- 0.0027 |
| `ratio_full_r05_b` *~* | 2849 | +0.3413 | 0.608 | -0.0268 | +0.0496 | +0.4807 | 0.735 | -0.0052 +/- 0.0031 | -0.0031 +/- 0.0031 | +0.0013 +/- 0.0027 |
| `flow` *~* | 2849 | +0.3412 | 0.608 | -0.0268 | +0.0496 | +0.4807 | 0.734 | -0.0053 +/- 0.0032 | -0.0032 +/- 0.0032 | +0.0012 +/- 0.0027 |
| `ratio_level_50_b` *~* | 2849 | +0.3412 | 0.608 | -0.0268 | +0.0496 | +0.4808 | 0.735 | -0.0053 +/- 0.0032 | -0.0032 +/- 0.0031 | +0.0013 +/- 0.0027 |
| `ratio_prop_b` *~* | 2849 | +0.3411 | 0.604 | -0.0333 | +0.0455 | +0.4907 | 0.734 | -0.0054 +/- 0.0027 | -0.0033 +/- 0.0028 | +0.0011 +/- 0.0031 |
| `ratio_level_60_b` *~* | 2849 | +0.3411 | 0.608 | -0.0268 | +0.0496 | +0.4807 | 0.734 | -0.0054 +/- 0.0032 | -0.0033 +/- 0.0031 | +0.0012 +/- 0.0027 |
| `ratio_chunk_40_b` | 2849 | +0.3403 | 0.599 | -0.0288 | +0.0449 | +0.4974 | 0.733 | -0.0062 +/- 0.0025 | -0.0041 +/- 0.0026 | +0.0004 +/- 0.0029 |
| `flip` *~* | 2849 | +0.3400 | 0.611 | -0.0268 | +0.0559 | +0.4715 | 0.732 | -0.0066 +/- 0.0043 | -0.0045 +/- 0.0043 | +0.0000 +/- 0.0000 |
| `ratio_chunk_50_b` | 2849 | +0.3398 | 0.598 | -0.0288 | +0.0453 | +0.4976 | 0.732 | -0.0067 +/- 0.0028 | -0.0046 +/- 0.0029 | -0.0001 +/- 0.0029 |
| `ratio_chunk_25_b` | 2849 | +0.3396 | 0.588 | -0.0308 | +0.0414 | +0.5184 | 0.731 | -0.0070 +/- 0.0020 | -0.0049 +/- 0.0022 | -0.0004 +/- 0.0031 |
| `ratio_g_a` | 2849 | +0.3380 | 0.606 | -0.0268 | +0.0454 | +0.4792 | 0.728 | -0.0086 +/- 0.0034 | -0.0065 +/- 0.0035 | -0.0020 +/- 0.0029 |
| `oracle` | 2849 | +0.4646 | 0.686 | -0.0238 | +0.1207 | +0.8636 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_5` +0.3465; runner-up `ratio_level_50_a` by +0.0015 +/- 0.0025 (t 0.58 clustered); **26 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_a` +0.3451 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0015 +/- 0.0025, vs hold_6 +0.0007 +/- 0.0024, vs flip +0.0051 +/- 0.0042, capture 0.743. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.978, vs flip 0.296.

#### lane C, class all, 3 SOL at position 1  (n = 2849)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_5` **<-** | 2849 | +0.0158 | 0.337 | -0.0414 | -0.0196 | +0.1459 | 0.153 | +0.0000 +/- 0.0000 | +0.0017 +/- 0.0012 | +0.0041 +/- 0.0026 |
| `ratio_full_a` *~* | 2849 | +0.0154 | 0.360 | -0.0658 | -0.0188 | +0.1590 | 0.149 | -0.0003 +/- 0.0018 | +0.0014 +/- 0.0016 | +0.0037 +/- 0.0024 |
| `ratio_prop_a` *~* | 2849 | +0.0154 | 0.357 | -0.0687 | -0.0188 | +0.1563 | 0.149 | -0.0004 +/- 0.0017 | +0.0013 +/- 0.0015 | +0.0037 +/- 0.0024 |
| `ratio_cum_a` *~* | 2849 | +0.0154 | 0.360 | -0.0658 | -0.0188 | +0.1590 | 0.150 | -0.0003 +/- 0.0018 | +0.0014 +/- 0.0016 | +0.0037 +/- 0.0024 |
| `ratio_level_50_a` *~* | 2849 | +0.0153 | 0.358 | -0.0698 | -0.0190 | +0.1543 | 0.148 | -0.0005 +/- 0.0017 | +0.0012 +/- 0.0015 | +0.0036 +/- 0.0025 |
| `ratio_full_r05_a` *~* | 2849 | +0.0151 | 0.359 | -0.0678 | -0.0188 | +0.1590 | 0.147 | -0.0006 +/- 0.0018 | +0.0011 +/- 0.0016 | +0.0034 +/- 0.0024 |
| `ratio_level_60_a` *~* | 2849 | +0.0150 | 0.359 | -0.0683 | -0.0188 | +0.1532 | 0.146 | -0.0007 +/- 0.0017 | +0.0010 +/- 0.0015 | +0.0033 +/- 0.0024 |
| `ratio_chunk_50_a` *~* | 2849 | +0.0147 | 0.356 | -0.0722 | -0.0190 | +0.1577 | 0.142 | -0.0011 +/- 0.0018 | +0.0006 +/- 0.0015 | +0.0030 +/- 0.0025 |
| `hold_4` *~* | 2849 | +0.0146 | 0.332 | -0.0255 | -0.0197 | +0.1375 | 0.141 | -0.0012 +/- 0.0011 | +0.0005 +/- 0.0018 | +0.0029 +/- 0.0024 |
| `ratio_hold6_a` *~* | 2849 | +0.0144 | 0.342 | -0.0527 | -0.0196 | +0.1459 | 0.140 | -0.0014 +/- 0.0011 | +0.0003 +/- 0.0008 | +0.0027 +/- 0.0024 |
| `ratio_chunk_40_a` *~* | 2849 | +0.0143 | 0.353 | -0.0749 | -0.0194 | +0.1605 | 0.139 | -0.0014 +/- 0.0019 | +0.0002 +/- 0.0016 | +0.0026 +/- 0.0026 |
| `hold_6_lead` *~* | 2849 | +0.0142 | 0.334 | -0.0612 | -0.0197 | +0.1470 | 0.138 | -0.0015 +/- 0.0013 | +0.0002 +/- 0.0007 | +0.0026 +/- 0.0025 |
| `hold_6` *~* | 2849 | +0.0141 | 0.336 | -0.0640 | -0.0197 | +0.1494 | 0.136 | -0.0017 +/- 0.0012 | +0.0000 +/- 0.0000 | +0.0024 +/- 0.0026 |
| `ratio_two_a` *~* | 2849 | +0.0133 | 0.331 | -0.0857 | -0.0199 | +0.1629 | 0.129 | -0.0024 +/- 0.0025 | -0.0008 +/- 0.0020 | +0.0016 +/- 0.0031 |
| `hold_8` *~* | 2849 | +0.0130 | 0.332 | -0.0824 | -0.0198 | +0.1644 | 0.126 | -0.0028 +/- 0.0019 | -0.0011 +/- 0.0013 | +0.0013 +/- 0.0026 |
| `ratio_chunk_25_a` *~* | 2849 | +0.0129 | 0.345 | -0.0790 | -0.0196 | +0.1577 | 0.126 | -0.0028 +/- 0.0020 | -0.0011 +/- 0.0017 | +0.0012 +/- 0.0027 |
| `ratio_prop_b` *~* | 2849 | +0.0128 | 0.358 | -0.0284 | -0.0158 | +0.1112 | 0.124 | -0.0030 +/- 0.0020 | -0.0013 +/- 0.0020 | +0.0011 +/- 0.0015 |
| `ratio_chunk_25_b` | 2849 | +0.0123 | 0.340 | -0.0264 | -0.0193 | +0.1194 | 0.119 | -0.0035 +/- 0.0015 | -0.0018 +/- 0.0016 | +0.0006 +/- 0.0015 |
| `ratio_two_b` *~* | 2849 | +0.0123 | 0.335 | -0.0254 | -0.0188 | +0.1136 | 0.120 | -0.0034 +/- 0.0020 | -0.0017 +/- 0.0019 | +0.0006 +/- 0.0016 |
| `ratio_hold6_b` *~* | 2849 | +0.0123 | 0.328 | -0.0254 | -0.0201 | +0.1092 | 0.120 | -0.0034 +/- 0.0020 | -0.0017 +/- 0.0020 | +0.0006 +/- 0.0015 |
| `ratio_chunk_40_b` | 2849 | +0.0119 | 0.339 | -0.0261 | -0.0193 | +0.1119 | 0.116 | -0.0038 +/- 0.0019 | -0.0021 +/- 0.0019 | +0.0002 +/- 0.0013 |
| `flip` *~* | 2849 | +0.0117 | 0.330 | -0.0254 | -0.0193 | +0.0961 | 0.113 | -0.0041 +/- 0.0026 | -0.0024 +/- 0.0026 | +0.0000 +/- 0.0000 |
| `ratio_full_b` *~* | 2849 | +0.0116 | 0.331 | -0.0254 | -0.0193 | +0.1009 | 0.112 | -0.0042 +/- 0.0023 | -0.0025 +/- 0.0023 | -0.0001 +/- 0.0010 |
| `ratio_cum_b` *~* | 2849 | +0.0116 | 0.331 | -0.0254 | -0.0193 | +0.1009 | 0.113 | -0.0041 +/- 0.0023 | -0.0024 +/- 0.0023 | -0.0001 +/- 0.0010 |
| `ratio_full_r05_b` *~* | 2849 | +0.0116 | 0.331 | -0.0254 | -0.0193 | +0.1009 | 0.112 | -0.0042 +/- 0.0023 | -0.0025 +/- 0.0023 | -0.0001 +/- 0.0010 |
| `ratio_level_50_b` *~* | 2849 | +0.0115 | 0.331 | -0.0254 | -0.0193 | +0.0997 | 0.111 | -0.0043 +/- 0.0024 | -0.0026 +/- 0.0023 | -0.0002 +/- 0.0010 |
| `ratio_g_b` *~* | 2849 | +0.0115 | 0.322 | -0.0254 | -0.0198 | +0.0931 | 0.112 | -0.0042 +/- 0.0024 | -0.0025 +/- 0.0025 | -0.0002 +/- 0.0007 |
| `flow` *~* | 2849 | +0.0114 | 0.331 | -0.0254 | -0.0193 | +0.1009 | 0.111 | -0.0044 +/- 0.0024 | -0.0027 +/- 0.0023 | -0.0003 +/- 0.0011 |
| `ratio_chunk_50_b` | 2849 | +0.0114 | 0.335 | -0.0261 | -0.0195 | +0.1051 | 0.111 | -0.0043 +/- 0.0021 | -0.0026 +/- 0.0021 | -0.0003 +/- 0.0012 |
| `ratio_level_60_b` *~* | 2849 | +0.0114 | 0.331 | -0.0254 | -0.0193 | +0.0992 | 0.110 | -0.0044 +/- 0.0024 | -0.0027 +/- 0.0023 | -0.0003 +/- 0.0010 |
| `ratio_g_a` | 2849 | +0.0098 | 0.300 | -0.0254 | -0.0202 | +0.0876 | 0.095 | -0.0059 +/- 0.0023 | -0.0043 +/- 0.0025 | -0.0019 +/- 0.0011 |
| `oracle` | 2849 | +0.1031 | 0.523 | -0.0254 | +0.0044 | +0.3559 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_5` +0.0158; runner-up `ratio_cum_a` by +0.0003 +/- 0.0018 (t 0.18 clustered); **26 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_a` +0.0154 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0003 +/- 0.0018, vs hold_6 +0.0014 +/- 0.0016, vs flip +0.0037 +/- 0.0024, capture 0.149. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.912, vs flip 0.159.

#### lane C, class all, 3 SOL at position 0  (n = 2849)

_The same rows as the canonical cell above, re-priced at another size / fill position - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_5` **<-** | 2849 | +0.2907 | 0.579 | -0.0254 | +0.0296 | +0.4995 | 0.734 | +0.0000 +/- 0.0000 | +0.0020 +/- 0.0014 | +0.0052 +/- 0.0037 |
| `ratio_level_50_a` *~* | 2849 | +0.2896 | 0.585 | -0.0254 | +0.0328 | +0.4972 | 0.731 | -0.0011 +/- 0.0022 | +0.0009 +/- 0.0021 | +0.0041 +/- 0.0036 |
| `ratio_cum_a` *~* | 2849 | +0.2895 | 0.586 | -0.0254 | +0.0338 | +0.4972 | 0.731 | -0.0011 +/- 0.0023 | +0.0008 +/- 0.0022 | +0.0040 +/- 0.0035 |
| `ratio_full_a` *~* | 2849 | +0.2894 | 0.586 | -0.0254 | +0.0338 | +0.4972 | 0.731 | -0.0013 +/- 0.0023 | +0.0007 +/- 0.0022 | +0.0039 +/- 0.0035 |
| `ratio_prop_a` *~* | 2849 | +0.2894 | 0.584 | -0.0254 | +0.0337 | +0.4956 | 0.731 | -0.0012 +/- 0.0022 | +0.0007 +/- 0.0020 | +0.0039 +/- 0.0036 |
| `hold_4` *~* | 2849 | +0.2893 | 0.585 | -0.0254 | +0.0321 | +0.4887 | 0.731 | -0.0014 +/- 0.0014 | +0.0006 +/- 0.0021 | +0.0038 +/- 0.0035 |
| `ratio_chunk_50_a` *~* | 2849 | +0.2892 | 0.584 | -0.0254 | +0.0322 | +0.4990 | 0.730 | -0.0015 +/- 0.0023 | +0.0005 +/- 0.0021 | +0.0037 +/- 0.0037 |
| `ratio_level_60_a` *~* | 2849 | +0.2891 | 0.586 | -0.0254 | +0.0335 | +0.4948 | 0.730 | -0.0016 +/- 0.0022 | +0.0004 +/- 0.0021 | +0.0036 +/- 0.0036 |
| `ratio_hold6_a` *~* | 2849 | +0.2891 | 0.578 | -0.0254 | +0.0285 | +0.5016 | 0.730 | -0.0016 +/- 0.0013 | +0.0004 +/- 0.0011 | +0.0036 +/- 0.0035 |
| `ratio_full_r05_a` *~* | 2849 | +0.2891 | 0.584 | -0.0254 | +0.0332 | +0.4972 | 0.730 | -0.0016 +/- 0.0023 | +0.0003 +/- 0.0022 | +0.0035 +/- 0.0036 |
| `hold_6_lead` *~* | 2849 | +0.2889 | 0.577 | -0.0254 | +0.0260 | +0.5087 | 0.730 | -0.0018 +/- 0.0015 | +0.0002 +/- 0.0008 | +0.0034 +/- 0.0036 |
| `hold_6` *~* | 2849 | +0.2887 | 0.572 | -0.0254 | +0.0244 | +0.5120 | 0.729 | -0.0020 +/- 0.0014 | +0.0000 +/- 0.0000 | +0.0032 +/- 0.0037 |
| `ratio_chunk_40_a` *~* | 2849 | +0.2883 | 0.582 | -0.0254 | +0.0300 | +0.4957 | 0.728 | -0.0024 +/- 0.0024 | -0.0004 +/- 0.0021 | +0.0028 +/- 0.0037 |
| `ratio_two_a` *~* | 2849 | +0.2878 | 0.571 | -0.0254 | +0.0232 | +0.5033 | 0.727 | -0.0029 +/- 0.0032 | -0.0009 +/- 0.0026 | +0.0023 +/- 0.0043 |
| `hold_8` *~* | 2849 | +0.2877 | 0.560 | -0.0254 | +0.0195 | +0.5109 | 0.727 | -0.0029 +/- 0.0022 | -0.0010 +/- 0.0016 | +0.0022 +/- 0.0037 |
| `ratio_chunk_25_a` *~* | 2849 | +0.2876 | 0.579 | -0.0254 | +0.0276 | +0.4972 | 0.726 | -0.0031 +/- 0.0026 | -0.0012 +/- 0.0022 | +0.0020 +/- 0.0039 |
| `ratio_prop_b` *~* | 2849 | +0.2876 | 0.603 | -0.0266 | +0.0420 | +0.4444 | 0.727 | -0.0030 +/- 0.0025 | -0.0011 +/- 0.0025 | +0.0021 +/- 0.0026 |
| `ratio_hold6_b` *~* | 2849 | +0.2875 | 0.599 | -0.0254 | +0.0367 | +0.4632 | 0.726 | -0.0032 +/- 0.0024 | -0.0012 +/- 0.0024 | +0.0019 +/- 0.0026 |
| `ratio_chunk_25_b` *~* | 2849 | +0.2871 | 0.595 | -0.0264 | +0.0405 | +0.4660 | 0.725 | -0.0035 +/- 0.0018 | -0.0016 +/- 0.0020 | +0.0016 +/- 0.0026 |
| `ratio_two_b` *~* | 2849 | +0.2871 | 0.601 | -0.0254 | +0.0367 | +0.4604 | 0.725 | -0.0036 +/- 0.0024 | -0.0016 +/- 0.0024 | +0.0015 +/- 0.0027 |
| `ratio_g_b` *~* | 2849 | +0.2869 | 0.609 | -0.0254 | +0.0493 | +0.4306 | 0.725 | -0.0038 +/- 0.0030 | -0.0018 +/- 0.0031 | +0.0014 +/- 0.0019 |
| `ratio_chunk_40_b` *~* | 2849 | +0.2867 | 0.599 | -0.0261 | +0.0422 | +0.4483 | 0.724 | -0.0039 +/- 0.0023 | -0.0020 +/- 0.0023 | +0.0012 +/- 0.0024 |
| `ratio_cum_b` *~* | 2849 | +0.2866 | 0.607 | -0.0254 | +0.0446 | +0.4347 | 0.724 | -0.0041 +/- 0.0028 | -0.0021 +/- 0.0028 | +0.0011 +/- 0.0022 |
| `ratio_full_b` *~* | 2849 | +0.2864 | 0.607 | -0.0254 | +0.0446 | +0.4347 | 0.723 | -0.0043 +/- 0.0028 | -0.0023 +/- 0.0028 | +0.0009 +/- 0.0022 |
| `ratio_level_50_b` *~* | 2849 | +0.2864 | 0.607 | -0.0254 | +0.0446 | +0.4354 | 0.723 | -0.0043 +/- 0.0028 | -0.0023 +/- 0.0028 | +0.0009 +/- 0.0022 |
| `ratio_full_r05_b` *~* | 2849 | +0.2864 | 0.607 | -0.0254 | +0.0446 | +0.4347 | 0.723 | -0.0043 +/- 0.0028 | -0.0023 +/- 0.0028 | +0.0009 +/- 0.0022 |
| `flow` *~* | 2849 | +0.2863 | 0.607 | -0.0254 | +0.0446 | +0.4347 | 0.723 | -0.0044 +/- 0.0028 | -0.0024 +/- 0.0028 | +0.0008 +/- 0.0022 |
| `ratio_level_60_b` *~* | 2849 | +0.2863 | 0.607 | -0.0254 | +0.0446 | +0.4347 | 0.723 | -0.0044 +/- 0.0028 | -0.0024 +/- 0.0028 | +0.0007 +/- 0.0022 |
| `ratio_chunk_50_b` *~* | 2849 | +0.2861 | 0.598 | -0.0261 | +0.0414 | +0.4474 | 0.722 | -0.0046 +/- 0.0025 | -0.0026 +/- 0.0026 | +0.0005 +/- 0.0023 |
| `flip` *~* | 2849 | +0.2855 | 0.610 | -0.0254 | +0.0499 | +0.4254 | 0.721 | -0.0052 +/- 0.0037 | -0.0032 +/- 0.0037 | +0.0000 +/- 0.0000 |
| `ratio_g_a` | 2849 | +0.2836 | 0.606 | -0.0254 | +0.0408 | +0.4346 | 0.716 | -0.0071 +/- 0.0031 | -0.0051 +/- 0.0032 | -0.0019 +/- 0.0023 |
| `oracle` | 2849 | +0.3960 | 0.685 | -0.0227 | +0.1096 | +0.7767 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_5` +0.2907; runner-up `ratio_level_50_a` by +0.0011 +/- 0.0022 (t 0.5 clustered); **29 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_a` +0.2896 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0011 +/- 0.0022, vs hold_6 +0.0009 +/- 0.0021, vs flip +0.0041 +/- 0.0036, capture 0.731. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.969, vs flip 0.338.

Lane C class `all` at 1 SOL, position 1: the argmax is `hold_5` at +0.0183 per SOL over 2849 rows, with 22 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_full_a` at +0.0178 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 -0.0005 +/- 0.0019, vs hold_6 +0.0013 +/- 0.0018, vs flip +0.0043 +/- 0.0026, and once the 24-way search is corrected for, family-wise p 0.932 against hold_5 and 0.137 against flip - it clears neither at 5%. The fixed reference points are hold_5 +0.0183 (win 0.34), hold_6 +0.0165 and flip +0.0135 (win 0.33); the ceiling `oracle` is +0.1139, and the best ratio variant captures 0.156 of it against 0.161 for the best baseline (n/a where the policy's own mean is not positive).

## 2. Lane W, age >= 1, position 1, hot / cold x size bucket

### 2.cold.2-3

#### lane W cold.2-3, 1 SOL at position 1  (n = 2167)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_level_50_b` **<-** | 2167 | +0.0022 | 0.324 | -0.0705 | -0.0247 | +0.0902 | 0.025 | +0.0050 +/- 0.0023 | +0.0055 +/- 0.0028 | +0.0033 +/- 0.0018 |
| `flow` *~* | 2167 | +0.0019 | 0.321 | -0.0712 | -0.0248 | +0.0890 | 0.021 | +0.0047 +/- 0.0022 | +0.0052 +/- 0.0027 | +0.0029 +/- 0.0017 |
| `ratio_level_60_b` *~* | 2167 | +0.0018 | 0.322 | -0.0696 | -0.0245 | +0.0896 | 0.021 | +0.0047 +/- 0.0023 | +0.0052 +/- 0.0028 | +0.0029 +/- 0.0017 |
| `ratio_two_b` *~* | 2167 | +0.0008 | 0.342 | -0.0983 | -0.0228 | +0.1040 | 0.009 | +0.0037 +/- 0.0022 | +0.0042 +/- 0.0027 | +0.0019 +/- 0.0024 |
| `ratio_hold6_b` *~* | 2167 | +0.0006 | 0.323 | -0.0824 | -0.0268 | +0.1010 | 0.007 | +0.0035 +/- 0.0021 | +0.0040 +/- 0.0022 | +0.0017 +/- 0.0020 |
| `ratio_cum_b` *~* | 2167 | +0.0003 | 0.330 | -0.0726 | -0.0237 | +0.0902 | 0.004 | +0.0032 +/- 0.0022 | +0.0037 +/- 0.0026 | +0.0014 +/- 0.0012 |
| `ratio_full_b` *~* | 2167 | +0.0002 | 0.329 | -0.0725 | -0.0237 | +0.0902 | 0.002 | +0.0031 +/- 0.0022 | +0.0036 +/- 0.0026 | +0.0013 +/- 0.0012 |
| `ratio_full_r05_b` *~* | 2167 | +0.0002 | 0.329 | -0.0725 | -0.0237 | +0.0902 | 0.002 | +0.0031 +/- 0.0022 | +0.0036 +/- 0.0026 | +0.0013 +/- 0.0012 |
| `ratio_prop_b` | 2167 | +0.0001 | 0.356 | -0.0967 | -0.0185 | +0.0966 | 0.001 | +0.0029 +/- 0.0021 | +0.0034 +/- 0.0028 | +0.0012 +/- 0.0021 |
| `ratio_level_50_a` *~* | 2167 | -0.0008 | 0.352 | -0.1018 | -0.0223 | +0.1025 | n/a | +0.0020 +/- 0.0022 | +0.0025 +/- 0.0026 | +0.0003 +/- 0.0025 |
| `ratio_level_60_a` *~* | 2167 | -0.0010 | 0.351 | -0.1006 | -0.0223 | +0.1014 | n/a | +0.0018 +/- 0.0023 | +0.0023 +/- 0.0027 | +0.0001 +/- 0.0024 |
| `flip` *~* | 2167 | -0.0011 | 0.321 | -0.0637 | -0.0236 | +0.0827 | n/a | +0.0018 +/- 0.0026 | +0.0023 +/- 0.0027 | +0.0000 +/- 0.0000 |
| `ratio_chunk_50_b` | 2167 | -0.0018 | 0.330 | -0.0811 | -0.0243 | +0.0879 | n/a | +0.0011 +/- 0.0020 | +0.0016 +/- 0.0025 | -0.0007 +/- 0.0014 |
| `ratio_g_b` | 2167 | -0.0018 | 0.309 | -0.0643 | -0.0239 | +0.0806 | n/a | +0.0011 +/- 0.0024 | +0.0016 +/- 0.0026 | -0.0007 +/- 0.0006 |
| `ratio_chunk_40_b` | 2167 | -0.0020 | 0.332 | -0.0835 | -0.0235 | +0.0914 | n/a | +0.0008 +/- 0.0019 | +0.0013 +/- 0.0023 | -0.0010 +/- 0.0015 |
| `hold_4` | 2167 | -0.0023 | 0.354 | -0.1121 | -0.0207 | +0.1060 | n/a | +0.0005 +/- 0.0011 | +0.0010 +/- 0.0018 | -0.0012 +/- 0.0025 |
| `ratio_prop_a` | 2167 | -0.0027 | 0.378 | -0.1175 | -0.0192 | +0.1072 | n/a | +0.0002 +/- 0.0020 | +0.0007 +/- 0.0023 | -0.0016 +/- 0.0023 |
| `ratio_full_a` | 2167 | -0.0028 | 0.380 | -0.1144 | -0.0179 | +0.1029 | n/a | +0.0001 +/- 0.0021 | +0.0006 +/- 0.0023 | -0.0017 +/- 0.0020 |
| `ratio_cum_a` | 2167 | -0.0028 | 0.381 | -0.1156 | -0.0180 | +0.1031 | n/a | +0.0001 +/- 0.0021 | +0.0006 +/- 0.0023 | -0.0017 +/- 0.0020 |
| `ratio_full_r05_a` | 2167 | -0.0028 | 0.381 | -0.1150 | -0.0179 | +0.1038 | n/a | +0.0001 +/- 0.0021 | +0.0006 +/- 0.0023 | -0.0017 +/- 0.0020 |
| `hold_5` | 2167 | -0.0029 | 0.368 | -0.1213 | -0.0204 | +0.1125 | n/a | +0.0000 +/- 0.0000 | +0.0005 +/- 0.0014 | -0.0018 +/- 0.0026 |
| `ratio_hold6_a` | 2167 | -0.0029 | 0.348 | -0.1112 | -0.0226 | +0.1060 | n/a | -0.0000 +/- 0.0017 | +0.0005 +/- 0.0018 | -0.0018 +/- 0.0024 |
| `hold_6` *~* | 2167 | -0.0034 | 0.369 | -0.1298 | -0.0196 | +0.1228 | n/a | -0.0005 +/- 0.0014 | +0.0000 +/- 0.0000 | -0.0023 +/- 0.0027 |
| `ratio_g_a` | 2167 | -0.0038 | 0.292 | -0.0701 | -0.0250 | +0.0800 | n/a | -0.0009 +/- 0.0023 | -0.0004 +/- 0.0024 | -0.0027 +/- 0.0010 |
| `hold_6_lead` | 2167 | -0.0040 | 0.365 | -0.1264 | -0.0201 | +0.1183 | n/a | -0.0011 +/- 0.0015 | -0.0006 +/- 0.0009 | -0.0029 +/- 0.0025 |
| `ratio_chunk_25_b` | 2167 | -0.0043 | 0.333 | -0.0956 | -0.0245 | +0.0956 | n/a | -0.0015 +/- 0.0017 | -0.0010 +/- 0.0021 | -0.0032 +/- 0.0017 |
| `ratio_chunk_50_a` | 2167 | -0.0046 | 0.375 | -0.1199 | -0.0196 | +0.1076 | n/a | -0.0017 +/- 0.0019 | -0.0012 +/- 0.0021 | -0.0035 +/- 0.0022 |
| `ratio_chunk_40_a` | 2167 | -0.0050 | 0.372 | -0.1214 | -0.0203 | +0.1097 | n/a | -0.0021 +/- 0.0019 | -0.0016 +/- 0.0020 | -0.0039 +/- 0.0022 |
| `ratio_two_a` | 2167 | -0.0052 | 0.374 | -0.1344 | -0.0207 | +0.1223 | n/a | -0.0024 +/- 0.0022 | -0.0019 +/- 0.0020 | -0.0041 +/- 0.0026 |
| `hold_8` | 2167 | -0.0053 | 0.384 | -0.1406 | -0.0193 | +0.1303 | n/a | -0.0025 +/- 0.0022 | -0.0020 +/- 0.0015 | -0.0042 +/- 0.0032 |
| `ratio_chunk_25_a` | 2167 | -0.0056 | 0.370 | -0.1238 | -0.0208 | +0.1166 | n/a | -0.0028 +/- 0.0019 | -0.0023 +/- 0.0020 | -0.0045 +/- 0.0023 |
| `oracle` | 2167 | +0.0882 | 0.638 | -0.0268 | +0.0309 | +0.2697 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_level_50_b` +0.0022; runner-up `flow` by +0.0003 +/- 0.0004 (t 0.79 clustered); **11 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.0022 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0050 +/- 0.0023, vs hold_6 +0.0055 +/- 0.0028, vs flip +0.0033 +/- 0.0018, capture 0.025. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.024, vs flip 0.041.

#### lane W cold.2-3, 3 SOL at position 1  (n = 2167)

_The same rows as the canonical cell above, re-priced at 3 SOL - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_level_50_b` **<-** | 2167 | +0.0017 | 0.324 | -0.0668 | -0.0233 | +0.0838 | 0.021 | +0.0048 +/- 0.0021 | +0.0053 +/- 0.0026 | +0.0031 +/- 0.0016 |
| `flow` *~* | 2167 | +0.0014 | 0.321 | -0.0670 | -0.0235 | +0.0829 | 0.017 | +0.0045 +/- 0.0021 | +0.0050 +/- 0.0026 | +0.0027 +/- 0.0016 |
| `ratio_level_60_b` *~* | 2167 | +0.0014 | 0.322 | -0.0661 | -0.0231 | +0.0833 | 0.017 | +0.0045 +/- 0.0022 | +0.0050 +/- 0.0027 | +0.0027 +/- 0.0016 |
| `ratio_prop_b` *~* | 2167 | +0.0010 | 0.361 | -0.0913 | -0.0167 | +0.0922 | 0.013 | +0.0041 +/- 0.0020 | +0.0046 +/- 0.0026 | +0.0023 +/- 0.0020 |
| `ratio_two_b` *~* | 2167 | +0.0005 | 0.344 | -0.0933 | -0.0215 | +0.0981 | 0.006 | +0.0036 +/- 0.0021 | +0.0041 +/- 0.0025 | +0.0018 +/- 0.0022 |
| `ratio_hold6_b` *~* | 2167 | +0.0003 | 0.322 | -0.0781 | -0.0254 | +0.0938 | 0.003 | +0.0033 +/- 0.0019 | +0.0038 +/- 0.0021 | +0.0016 +/- 0.0019 |
| `ratio_cum_b` *~* | 2167 | +0.0000 | 0.330 | -0.0691 | -0.0224 | +0.0841 | 0.000 | +0.0031 +/- 0.0021 | +0.0036 +/- 0.0024 | +0.0013 +/- 0.0011 |
| `ratio_full_b` *~* | 2167 | -0.0001 | 0.330 | -0.0685 | -0.0224 | +0.0838 | n/a | +0.0030 +/- 0.0021 | +0.0035 +/- 0.0024 | +0.0012 +/- 0.0011 |
| `ratio_full_r05_b` *~* | 2167 | -0.0001 | 0.330 | -0.0685 | -0.0224 | +0.0838 | n/a | +0.0030 +/- 0.0021 | +0.0035 +/- 0.0024 | +0.0012 +/- 0.0011 |
| `ratio_chunk_50_b` | 2167 | -0.0008 | 0.337 | -0.0760 | -0.0218 | +0.0839 | n/a | +0.0023 +/- 0.0019 | +0.0028 +/- 0.0023 | +0.0005 +/- 0.0014 |
| `ratio_chunk_40_b` | 2167 | -0.0011 | 0.339 | -0.0787 | -0.0212 | +0.0870 | n/a | +0.0020 +/- 0.0018 | +0.0025 +/- 0.0022 | +0.0002 +/- 0.0014 |
| `ratio_level_50_a` *~* | 2167 | -0.0011 | 0.351 | -0.0965 | -0.0212 | +0.0960 | n/a | +0.0020 +/- 0.0021 | +0.0025 +/- 0.0025 | +0.0002 +/- 0.0023 |
| `flip` *~* | 2167 | -0.0013 | 0.321 | -0.0604 | -0.0223 | +0.0783 | n/a | +0.0018 +/- 0.0025 | +0.0023 +/- 0.0025 | +0.0000 +/- 0.0000 |
| `ratio_level_60_a` *~* | 2167 | -0.0013 | 0.350 | -0.0953 | -0.0210 | +0.0953 | n/a | +0.0018 +/- 0.0022 | +0.0023 +/- 0.0026 | +0.0000 +/- 0.0023 |
| `ratio_g_b` | 2167 | -0.0017 | 0.311 | -0.0613 | -0.0226 | +0.0769 | n/a | +0.0014 +/- 0.0023 | +0.0019 +/- 0.0024 | -0.0004 +/- 0.0006 |
| `ratio_chunk_25_b` | 2167 | -0.0023 | 0.345 | -0.0883 | -0.0208 | +0.0923 | n/a | +0.0008 +/- 0.0016 | +0.0013 +/- 0.0020 | -0.0010 +/- 0.0015 |
| `ratio_prop_a` | 2167 | -0.0024 | 0.378 | -0.1114 | -0.0180 | +0.1001 | n/a | +0.0006 +/- 0.0019 | +0.0011 +/- 0.0022 | -0.0011 +/- 0.0021 |
| `hold_4` | 2167 | -0.0026 | 0.355 | -0.1064 | -0.0196 | +0.0998 | n/a | +0.0005 +/- 0.0010 | +0.0010 +/- 0.0017 | -0.0013 +/- 0.0023 |
| `ratio_full_a` | 2167 | -0.0029 | 0.380 | -0.1083 | -0.0169 | +0.0967 | n/a | +0.0002 +/- 0.0020 | +0.0006 +/- 0.0022 | -0.0016 +/- 0.0019 |
| `ratio_full_r05_a` | 2167 | -0.0029 | 0.380 | -0.1086 | -0.0168 | +0.0978 | n/a | +0.0001 +/- 0.0020 | +0.0006 +/- 0.0022 | -0.0016 +/- 0.0019 |
| `ratio_cum_a` | 2167 | -0.0030 | 0.380 | -0.1091 | -0.0170 | +0.0967 | n/a | +0.0001 +/- 0.0020 | +0.0006 +/- 0.0022 | -0.0017 +/- 0.0019 |
| `hold_5` | 2167 | -0.0031 | 0.367 | -0.1144 | -0.0193 | +0.1062 | n/a | +0.0000 +/- 0.0000 | +0.0005 +/- 0.0013 | -0.0018 +/- 0.0025 |
| `ratio_hold6_a` | 2167 | -0.0031 | 0.348 | -0.1054 | -0.0214 | +0.0985 | n/a | -0.0000 +/- 0.0016 | +0.0005 +/- 0.0017 | -0.0018 +/- 0.0023 |
| `hold_6` | 2167 | -0.0036 | 0.369 | -0.1230 | -0.0185 | +0.1151 | n/a | -0.0005 +/- 0.0013 | +0.0000 +/- 0.0000 | -0.0023 +/- 0.0025 |
| `ratio_g_a` | 2167 | -0.0036 | 0.293 | -0.0666 | -0.0236 | +0.0760 | n/a | -0.0006 +/- 0.0022 | -0.0001 +/- 0.0023 | -0.0023 +/- 0.0009 |
| `ratio_chunk_50_a` | 2167 | -0.0039 | 0.379 | -0.1114 | -0.0180 | +0.1006 | n/a | -0.0008 +/- 0.0018 | -0.0003 +/- 0.0020 | -0.0026 +/- 0.0020 |
| `hold_6_lead` | 2167 | -0.0041 | 0.365 | -0.1197 | -0.0190 | +0.1116 | n/a | -0.0010 +/- 0.0014 | -0.0005 +/- 0.0008 | -0.0028 +/- 0.0024 |
| `ratio_chunk_40_a` | 2167 | -0.0043 | 0.375 | -0.1131 | -0.0187 | +0.1041 | n/a | -0.0012 +/- 0.0018 | -0.0007 +/- 0.0019 | -0.0030 +/- 0.0020 |
| `ratio_chunk_25_a` | 2167 | -0.0049 | 0.373 | -0.1156 | -0.0193 | +0.1098 | n/a | -0.0018 +/- 0.0018 | -0.0013 +/- 0.0018 | -0.0036 +/- 0.0021 |
| `ratio_two_a` | 2167 | -0.0054 | 0.374 | -0.1277 | -0.0196 | +0.1158 | n/a | -0.0024 +/- 0.0021 | -0.0019 +/- 0.0019 | -0.0041 +/- 0.0025 |
| `hold_8` | 2167 | -0.0055 | 0.384 | -0.1326 | -0.0182 | +0.1231 | n/a | -0.0024 +/- 0.0021 | -0.0019 +/- 0.0014 | -0.0042 +/- 0.0030 |
| `oracle` | 2167 | +0.0825 | 0.636 | -0.0254 | +0.0291 | +0.2527 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_level_50_b` +0.0017; runner-up `flow` by +0.0003 +/- 0.0004 (t 0.83 clustered); **11 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.0017 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0048 +/- 0.0021, vs hold_6 +0.0053 +/- 0.0026, vs flip +0.0031 +/- 0.0016, capture 0.021. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.018, vs flip 0.039.

Lane W `cold.2-3` at 1 SOL, position 1: the argmax is `ratio_level_50_b` at +0.0022 per SOL over 2167 rows, with 11 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_level_50_b` at +0.0022 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0050 +/- 0.0023, vs hold_6 +0.0055 +/- 0.0028, vs flip +0.0033 +/- 0.0018, and once the 24-way search is corrected for, family-wise p 0.024 against hold_5 and 0.041 against flip - it clears both at 5%. The fixed reference points are hold_5 -0.0029 (win 0.37), hold_6 -0.0034 and flip -0.0011 (win 0.32); the ceiling `oracle` is +0.0882, and the best ratio variant captures 0.025 of it against 0.021 for the best baseline (n/a where the policy's own mean is not positive).

### 2.cold.3-5

#### lane W cold.3-5, 1 SOL at position 1  (n = 716)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 716 | +0.0007 | 0.316 | -0.0616 | -0.0239 | +0.0868 | 0.007 | +0.0115 +/- 0.0044 | +0.0115 +/- 0.0047 | +0.0000 +/- 0.0000 |
| `ratio_cum_b` *~* | 716 | -0.0009 | 0.324 | -0.0732 | -0.0243 | +0.0953 | n/a | +0.0099 +/- 0.0037 | +0.0099 +/- 0.0041 | -0.0016 +/- 0.0015 |
| `ratio_full_r05_b` *~* | 716 | -0.0010 | 0.323 | -0.0732 | -0.0241 | +0.0936 | n/a | +0.0097 +/- 0.0037 | +0.0097 +/- 0.0041 | -0.0017 +/- 0.0015 |
| `ratio_full_b` *~* | 716 | -0.0011 | 0.323 | -0.0732 | -0.0243 | +0.0936 | n/a | +0.0097 +/- 0.0037 | +0.0097 +/- 0.0041 | -0.0018 +/- 0.0015 |
| `ratio_level_60_b` | 716 | -0.0019 | 0.311 | -0.0668 | -0.0258 | +0.0845 | n/a | +0.0089 +/- 0.0043 | +0.0088 +/- 0.0046 | -0.0026 +/- 0.0009 |
| `ratio_level_50_b` | 716 | -0.0020 | 0.311 | -0.0700 | -0.0264 | +0.0890 | n/a | +0.0087 +/- 0.0043 | +0.0087 +/- 0.0046 | -0.0027 +/- 0.0010 |
| `ratio_g_b` | 716 | -0.0028 | 0.297 | -0.0650 | -0.0243 | +0.0797 | n/a | +0.0080 +/- 0.0041 | +0.0080 +/- 0.0044 | -0.0035 +/- 0.0008 |
| `flow` | 716 | -0.0030 | 0.310 | -0.0749 | -0.0265 | +0.0879 | n/a | +0.0078 +/- 0.0042 | +0.0078 +/- 0.0046 | -0.0037 +/- 0.0013 |
| `ratio_g_a` | 716 | -0.0042 | 0.283 | -0.0683 | -0.0250 | +0.0758 | n/a | +0.0065 +/- 0.0040 | +0.0065 +/- 0.0043 | -0.0049 +/- 0.0012 |
| `ratio_chunk_50_b` | 716 | -0.0054 | 0.314 | -0.0855 | -0.0256 | +0.0840 | n/a | +0.0054 +/- 0.0033 | +0.0053 +/- 0.0037 | -0.0061 +/- 0.0018 |
| `ratio_prop_b` | 716 | -0.0054 | 0.334 | -0.0960 | -0.0220 | +0.0936 | n/a | +0.0053 +/- 0.0032 | +0.0053 +/- 0.0036 | -0.0061 +/- 0.0020 |
| `ratio_hold6_b` | 716 | -0.0059 | 0.304 | -0.0841 | -0.0268 | +0.0868 | n/a | +0.0049 +/- 0.0034 | +0.0049 +/- 0.0038 | -0.0066 +/- 0.0019 |
| `ratio_level_60_a` | 716 | -0.0064 | 0.325 | -0.0811 | -0.0249 | +0.0896 | n/a | +0.0044 +/- 0.0040 | +0.0044 +/- 0.0043 | -0.0071 +/- 0.0020 |
| `ratio_chunk_40_b` | 716 | -0.0066 | 0.314 | -0.0866 | -0.0260 | +0.0840 | n/a | +0.0041 +/- 0.0030 | +0.0041 +/- 0.0034 | -0.0073 +/- 0.0020 |
| `ratio_level_50_a` | 716 | -0.0070 | 0.325 | -0.0858 | -0.0252 | +0.0904 | n/a | +0.0037 +/- 0.0039 | +0.0037 +/- 0.0043 | -0.0077 +/- 0.0020 |
| `ratio_two_b` | 716 | -0.0071 | 0.325 | -0.0998 | -0.0247 | +0.0956 | n/a | +0.0036 +/- 0.0027 | +0.0036 +/- 0.0032 | -0.0078 +/- 0.0028 |
| `ratio_cum_a` | 716 | -0.0071 | 0.349 | -0.1012 | -0.0219 | +0.0967 | n/a | +0.0037 +/- 0.0031 | +0.0037 +/- 0.0036 | -0.0078 +/- 0.0025 |
| `ratio_full_a` | 716 | -0.0074 | 0.346 | -0.1010 | -0.0219 | +0.0957 | n/a | +0.0033 +/- 0.0031 | +0.0033 +/- 0.0036 | -0.0081 +/- 0.0025 |
| `ratio_full_r05_a` | 716 | -0.0074 | 0.346 | -0.1010 | -0.0219 | +0.0957 | n/a | +0.0034 +/- 0.0031 | +0.0034 +/- 0.0036 | -0.0081 +/- 0.0025 |
| `hold_4` | 716 | -0.0078 | 0.338 | -0.1136 | -0.0234 | +0.1029 | n/a | +0.0029 +/- 0.0020 | +0.0029 +/- 0.0025 | -0.0085 +/- 0.0035 |
| `ratio_hold6_a` | 716 | -0.0090 | 0.328 | -0.1010 | -0.0250 | +0.0980 | n/a | +0.0018 +/- 0.0028 | +0.0018 +/- 0.0031 | -0.0097 +/- 0.0027 |
| `ratio_prop_a` | 716 | -0.0095 | 0.334 | -0.1062 | -0.0242 | +0.0929 | n/a | +0.0012 +/- 0.0029 | +0.0012 +/- 0.0033 | -0.0102 +/- 0.0027 |
| `ratio_chunk_25_b` | 716 | -0.0096 | 0.320 | -0.0972 | -0.0276 | +0.0865 | n/a | +0.0011 +/- 0.0026 | +0.0011 +/- 0.0030 | -0.0103 +/- 0.0027 |
| `hold_6` | 716 | -0.0107 | 0.349 | -0.1228 | -0.0235 | +0.1260 | n/a | +0.0000 +/- 0.0016 | +0.0000 +/- 0.0000 | -0.0115 +/- 0.0047 |
| `hold_5` | 716 | -0.0108 | 0.348 | -0.1197 | -0.0236 | +0.1109 | n/a | +0.0000 +/- 0.0000 | -0.0000 +/- 0.0016 | -0.0115 +/- 0.0044 |
| `hold_6_lead` | 716 | -0.0112 | 0.351 | -0.1190 | -0.0237 | +0.1062 | n/a | -0.0004 +/- 0.0022 | -0.0004 +/- 0.0021 | -0.0119 +/- 0.0038 |
| `ratio_chunk_50_a` | 716 | -0.0113 | 0.338 | -0.1120 | -0.0237 | +0.0948 | n/a | -0.0005 +/- 0.0029 | -0.0005 +/- 0.0033 | -0.0120 +/- 0.0026 |
| `ratio_chunk_40_a` | 716 | -0.0119 | 0.345 | -0.1173 | -0.0234 | +0.0954 | n/a | -0.0011 +/- 0.0028 | -0.0011 +/- 0.0031 | -0.0126 +/- 0.0028 |
| `hold_8` | 716 | -0.0121 | 0.355 | -0.1321 | -0.0222 | +0.1276 | n/a | -0.0014 +/- 0.0030 | -0.0014 +/- 0.0026 | -0.0128 +/- 0.0060 |
| `ratio_chunk_25_a` | 716 | -0.0128 | 0.345 | -0.1268 | -0.0241 | +0.0966 | n/a | -0.0021 +/- 0.0026 | -0.0021 +/- 0.0028 | -0.0136 +/- 0.0033 |
| `ratio_two_a` | 716 | -0.0140 | 0.344 | -0.1328 | -0.0246 | +0.1010 | n/a | -0.0032 +/- 0.0029 | -0.0032 +/- 0.0030 | -0.0147 +/- 0.0035 |
| `oracle` | 716 | +0.0945 | 0.638 | -0.0268 | +0.0272 | +0.2554 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.0007; runner-up `ratio_cum_b` by +0.0016 +/- 0.0015 (t 1.02 clustered); **3 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_cum_b` -0.0009 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0099 +/- 0.0037, vs hold_6 +0.0099 +/- 0.0041, vs flip -0.0016 +/- 0.0015, capture n/a. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.004, vs flip 0.999.

#### lane W cold.3-5, 3 SOL at position 1  (n = 716)

_The same rows as the canonical cell above, re-priced at 3 SOL - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 716 | +0.0004 | 0.317 | -0.0588 | -0.0226 | +0.0836 | 0.005 | +0.0108 +/- 0.0041 | +0.0109 +/- 0.0044 | +0.0000 +/- 0.0000 |
| `ratio_cum_b` *~* | 716 | -0.0011 | 0.325 | -0.0698 | -0.0230 | +0.0900 | n/a | +0.0093 +/- 0.0035 | +0.0094 +/- 0.0038 | -0.0015 +/- 0.0014 |
| `ratio_full_r05_b` *~* | 716 | -0.0012 | 0.324 | -0.0698 | -0.0228 | +0.0888 | n/a | +0.0092 +/- 0.0035 | +0.0092 +/- 0.0039 | -0.0016 +/- 0.0015 |
| `ratio_full_b` *~* | 716 | -0.0013 | 0.324 | -0.0698 | -0.0230 | +0.0888 | n/a | +0.0091 +/- 0.0035 | +0.0092 +/- 0.0039 | -0.0017 +/- 0.0015 |
| `ratio_level_60_b` | 716 | -0.0021 | 0.313 | -0.0634 | -0.0245 | +0.0799 | n/a | +0.0083 +/- 0.0040 | +0.0084 +/- 0.0044 | -0.0025 +/- 0.0008 |
| `ratio_level_50_b` | 716 | -0.0022 | 0.313 | -0.0661 | -0.0250 | +0.0855 | n/a | +0.0082 +/- 0.0041 | +0.0083 +/- 0.0044 | -0.0026 +/- 0.0010 |
| `ratio_g_b` | 716 | -0.0025 | 0.302 | -0.0614 | -0.0230 | +0.0768 | n/a | +0.0079 +/- 0.0039 | +0.0079 +/- 0.0042 | -0.0029 +/- 0.0008 |
| `flow` | 716 | -0.0031 | 0.311 | -0.0711 | -0.0251 | +0.0850 | n/a | +0.0073 +/- 0.0040 | +0.0074 +/- 0.0043 | -0.0035 +/- 0.0012 |
| `ratio_g_a` | 716 | -0.0036 | 0.286 | -0.0644 | -0.0237 | +0.0725 | n/a | +0.0068 +/- 0.0038 | +0.0068 +/- 0.0041 | -0.0040 +/- 0.0011 |
| `ratio_prop_b` | 716 | -0.0042 | 0.339 | -0.0901 | -0.0200 | +0.0901 | n/a | +0.0062 +/- 0.0031 | +0.0062 +/- 0.0035 | -0.0046 +/- 0.0019 |
| `ratio_chunk_50_b` | 716 | -0.0043 | 0.324 | -0.0796 | -0.0230 | +0.0812 | n/a | +0.0061 +/- 0.0031 | +0.0061 +/- 0.0035 | -0.0047 +/- 0.0017 |
| `ratio_chunk_40_b` | 716 | -0.0055 | 0.320 | -0.0815 | -0.0235 | +0.0812 | n/a | +0.0049 +/- 0.0029 | +0.0050 +/- 0.0033 | -0.0059 +/- 0.0019 |
| `ratio_hold6_b` | 716 | -0.0058 | 0.306 | -0.0799 | -0.0254 | +0.0836 | n/a | +0.0046 +/- 0.0032 | +0.0046 +/- 0.0036 | -0.0062 +/- 0.0018 |
| `ratio_level_60_a` | 716 | -0.0062 | 0.327 | -0.0776 | -0.0236 | +0.0850 | n/a | +0.0042 +/- 0.0038 | +0.0042 +/- 0.0041 | -0.0066 +/- 0.0019 |
| `ratio_level_50_a` | 716 | -0.0069 | 0.327 | -0.0816 | -0.0238 | +0.0857 | n/a | +0.0035 +/- 0.0037 | +0.0036 +/- 0.0041 | -0.0073 +/- 0.0019 |
| `ratio_cum_a` | 716 | -0.0069 | 0.351 | -0.0965 | -0.0207 | +0.0909 | n/a | +0.0035 +/- 0.0030 | +0.0035 +/- 0.0034 | -0.0073 +/- 0.0023 |
| `ratio_two_b` | 716 | -0.0071 | 0.325 | -0.0951 | -0.0235 | +0.0915 | n/a | +0.0033 +/- 0.0026 | +0.0033 +/- 0.0030 | -0.0075 +/- 0.0026 |
| `ratio_full_a` | 716 | -0.0072 | 0.348 | -0.0961 | -0.0207 | +0.0906 | n/a | +0.0032 +/- 0.0030 | +0.0032 +/- 0.0034 | -0.0076 +/- 0.0023 |
| `ratio_full_r05_a` | 716 | -0.0072 | 0.348 | -0.0961 | -0.0207 | +0.0906 | n/a | +0.0032 +/- 0.0030 | +0.0032 +/- 0.0034 | -0.0076 +/- 0.0023 |
| `ratio_chunk_25_b` | 716 | -0.0075 | 0.330 | -0.0896 | -0.0239 | +0.0820 | n/a | +0.0029 +/- 0.0024 | +0.0030 +/- 0.0028 | -0.0079 +/- 0.0025 |
| `hold_4` | 716 | -0.0077 | 0.339 | -0.1078 | -0.0222 | +0.0987 | n/a | +0.0027 +/- 0.0019 | +0.0028 +/- 0.0024 | -0.0081 +/- 0.0033 |
| `ratio_prop_a` | 716 | -0.0085 | 0.341 | -0.1003 | -0.0227 | +0.0900 | n/a | +0.0019 +/- 0.0027 | +0.0019 +/- 0.0032 | -0.0089 +/- 0.0025 |
| `ratio_hold6_a` | 716 | -0.0087 | 0.331 | -0.0960 | -0.0237 | +0.0930 | n/a | +0.0017 +/- 0.0026 | +0.0017 +/- 0.0029 | -0.0091 +/- 0.0025 |
| `ratio_chunk_50_a` | 716 | -0.0099 | 0.344 | -0.1036 | -0.0226 | +0.0915 | n/a | +0.0005 +/- 0.0028 | +0.0006 +/- 0.0031 | -0.0103 +/- 0.0025 |
| `hold_5` | 716 | -0.0104 | 0.349 | -0.1136 | -0.0224 | +0.1035 | n/a | +0.0000 +/- 0.0000 | +0.0000 +/- 0.0015 | -0.0108 +/- 0.0041 |
| `hold_6` | 716 | -0.0104 | 0.352 | -0.1169 | -0.0223 | +0.1213 | n/a | -0.0000 +/- 0.0015 | +0.0000 +/- 0.0000 | -0.0109 +/- 0.0044 |
| `ratio_chunk_40_a` | 716 | -0.0104 | 0.349 | -0.1065 | -0.0221 | +0.0906 | n/a | +0.0000 +/- 0.0026 | +0.0000 +/- 0.0030 | -0.0108 +/- 0.0027 |
| `hold_6_lead` | 716 | -0.0108 | 0.353 | -0.1133 | -0.0224 | +0.1008 | n/a | -0.0004 +/- 0.0020 | -0.0004 +/- 0.0020 | -0.0112 +/- 0.0036 |
| `ratio_chunk_25_a` | 716 | -0.0117 | 0.351 | -0.1133 | -0.0228 | +0.0932 | n/a | -0.0013 +/- 0.0024 | -0.0012 +/- 0.0027 | -0.0121 +/- 0.0031 |
| `hold_8` | 716 | -0.0118 | 0.356 | -0.1264 | -0.0210 | +0.1219 | n/a | -0.0014 +/- 0.0029 | -0.0013 +/- 0.0025 | -0.0122 +/- 0.0057 |
| `ratio_two_a` | 716 | -0.0136 | 0.344 | -0.1278 | -0.0233 | +0.0966 | n/a | -0.0032 +/- 0.0027 | -0.0032 +/- 0.0028 | -0.0140 +/- 0.0033 |
| `oracle` | 716 | +0.0889 | 0.640 | -0.0254 | +0.0260 | +0.2399 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.0004; runner-up `ratio_cum_b` by +0.0015 +/- 0.0014 (t 1.01 clustered); **3 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_cum_b` -0.0011 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0093 +/- 0.0035, vs hold_6 +0.0094 +/- 0.0038, vs flip -0.0015 +/- 0.0014, capture n/a. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.004, vs flip 0.999.

Lane W `cold.3-5` at 1 SOL, position 1: the argmax is `flip` at +0.0007 per SOL over 716 rows, with 3 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_cum_b` at -0.0009 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0099 +/- 0.0037, vs hold_6 +0.0099 +/- 0.0041, vs flip -0.0016 +/- 0.0015, and once the 24-way search is corrected for, family-wise p 0.004 against hold_5 and 0.999 against flip - it clears hold_5 but not flip at 5%. The fixed reference points are hold_5 -0.0108 (win 0.35), hold_6 -0.0107 and flip +0.0007 (win 0.32); the ceiling `oracle` is +0.0945, and the best ratio variant captures n/a of it against 0.007 for the best baseline (n/a where the policy's own mean is not positive).

### 2.cold.>=5

#### lane W cold.>=5, 1 SOL at position 1  (n = 146)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_hold6_a` **<-** | 146 | +0.0437 | 0.411 | -0.0985 | -0.0197 | +0.1972 | 0.265 | +0.0050 +/- 0.0080 | +0.0040 +/- 0.0076 | +0.0131 +/- 0.0200 |
| `ratio_prop_b` *~* | 146 | +0.0398 | 0.418 | -0.1044 | -0.0199 | +0.1796 | 0.241 | +0.0012 +/- 0.0088 | +0.0001 +/- 0.0095 | +0.0093 +/- 0.0159 |
| `hold_6` *~* | 146 | +0.0397 | 0.431 | -0.1120 | -0.0187 | +0.1972 | 0.240 | +0.0010 +/- 0.0037 | +0.0000 +/- 0.0000 | +0.0091 +/- 0.0214 |
| `hold_6_lead` *~* | 146 | +0.0392 | 0.425 | -0.0996 | -0.0195 | +0.1972 | 0.237 | +0.0005 +/- 0.0044 | -0.0005 +/- 0.0030 | +0.0086 +/- 0.0212 |
| `ratio_level_50_a` *~* | 146 | +0.0388 | 0.418 | -0.0985 | -0.0229 | +0.1740 | 0.235 | +0.0001 +/- 0.0093 | -0.0009 +/- 0.0099 | +0.0082 +/- 0.0165 |
| `hold_5` *~* | 146 | +0.0387 | 0.431 | -0.1117 | -0.0187 | +0.2052 | 0.234 | +0.0000 +/- 0.0000 | -0.0010 +/- 0.0037 | +0.0081 +/- 0.0193 |
| `ratio_level_60_a` *~* | 146 | +0.0383 | 0.411 | -0.0985 | -0.0229 | +0.1740 | 0.232 | -0.0003 +/- 0.0092 | -0.0014 +/- 0.0098 | +0.0077 +/- 0.0165 |
| `ratio_full_a` *~* | 146 | +0.0378 | 0.438 | -0.1116 | -0.0198 | +0.1995 | 0.229 | -0.0009 +/- 0.0074 | -0.0019 +/- 0.0080 | +0.0072 +/- 0.0169 |
| `ratio_full_r05_a` *~* | 146 | +0.0378 | 0.438 | -0.1116 | -0.0198 | +0.1995 | 0.229 | -0.0009 +/- 0.0074 | -0.0019 +/- 0.0080 | +0.0072 +/- 0.0169 |
| `hold_8` *~* | 146 | +0.0360 | 0.445 | -0.1420 | -0.0172 | +0.2343 | 0.218 | -0.0027 +/- 0.0065 | -0.0037 +/- 0.0052 | +0.0054 +/- 0.0229 |
| `hold_4` *~* | 146 | +0.0349 | 0.418 | -0.1142 | -0.0187 | +0.1783 | 0.211 | -0.0038 +/- 0.0051 | -0.0048 +/- 0.0061 | +0.0043 +/- 0.0175 |
| `ratio_cum_a` *~* | 146 | +0.0347 | 0.438 | -0.1264 | -0.0198 | +0.1995 | 0.210 | -0.0040 +/- 0.0072 | -0.0050 +/- 0.0078 | +0.0041 +/- 0.0171 |
| `ratio_prop_a` *~* | 146 | +0.0325 | 0.438 | -0.1293 | -0.0176 | +0.1798 | 0.197 | -0.0061 +/- 0.0070 | -0.0072 +/- 0.0078 | +0.0020 +/- 0.0172 |
| `ratio_full_b` *~* | 146 | +0.0324 | 0.418 | -0.0852 | -0.0204 | +0.1899 | 0.196 | -0.0063 +/- 0.0189 | -0.0073 +/- 0.0210 | +0.0018 +/- 0.0032 |
| `ratio_full_r05_b` *~* | 146 | +0.0324 | 0.418 | -0.0852 | -0.0204 | +0.1899 | 0.196 | -0.0063 +/- 0.0189 | -0.0073 +/- 0.0210 | +0.0018 +/- 0.0032 |
| `ratio_chunk_40_b` *~* | 146 | +0.0320 | 0.411 | -0.0964 | -0.0201 | +0.1733 | 0.194 | -0.0067 +/- 0.0129 | -0.0077 +/- 0.0150 | +0.0014 +/- 0.0072 |
| `ratio_chunk_40_a` *~* | 146 | +0.0319 | 0.431 | -0.1293 | -0.0175 | +0.1733 | 0.193 | -0.0067 +/- 0.0063 | -0.0077 +/- 0.0071 | +0.0014 +/- 0.0172 |
| `ratio_chunk_50_a` *~* | 146 | +0.0319 | 0.438 | -0.1293 | -0.0178 | +0.1796 | 0.193 | -0.0068 +/- 0.0066 | -0.0078 +/- 0.0073 | +0.0013 +/- 0.0171 |
| `ratio_chunk_25_a` | 146 | +0.0315 | 0.438 | -0.1293 | -0.0176 | +0.1735 | 0.191 | -0.0072 +/- 0.0061 | -0.0082 +/- 0.0070 | +0.0009 +/- 0.0174 |
| `flow` *~* | 146 | +0.0311 | 0.397 | -0.0820 | -0.0236 | +0.1646 | 0.188 | -0.0076 +/- 0.0190 | -0.0086 +/- 0.0212 | +0.0005 +/- 0.0030 |
| `ratio_chunk_25_b` *~* | 146 | +0.0309 | 0.418 | -0.1001 | -0.0218 | +0.1538 | 0.187 | -0.0077 +/- 0.0093 | -0.0087 +/- 0.0113 | +0.0004 +/- 0.0109 |
| `ratio_chunk_50_b` *~* | 146 | +0.0307 | 0.411 | -0.0932 | -0.0211 | +0.1796 | 0.186 | -0.0080 +/- 0.0155 | -0.0090 +/- 0.0176 | +0.0001 +/- 0.0051 |
| `ratio_cum_b` *~* | 146 | +0.0307 | 0.418 | -0.0876 | -0.0204 | +0.1899 | 0.186 | -0.0080 +/- 0.0187 | -0.0090 +/- 0.0210 | +0.0001 +/- 0.0036 |
| `flip` *~* | 146 | +0.0306 | 0.404 | -0.0723 | -0.0198 | +0.1768 | 0.185 | -0.0081 +/- 0.0193 | -0.0091 +/- 0.0214 | +0.0000 +/- 0.0000 |
| `ratio_level_50_b` *~* | 146 | +0.0301 | 0.397 | -0.0820 | -0.0236 | +0.1646 | 0.182 | -0.0086 +/- 0.0190 | -0.0096 +/- 0.0212 | -0.0005 +/- 0.0030 |
| `ratio_level_60_b` *~* | 146 | +0.0301 | 0.397 | -0.0820 | -0.0236 | +0.1646 | 0.182 | -0.0086 +/- 0.0190 | -0.0096 +/- 0.0212 | -0.0005 +/- 0.0030 |
| `ratio_two_a` | 146 | +0.0299 | 0.438 | -0.1356 | -0.0192 | +0.2199 | 0.181 | -0.0088 +/- 0.0067 | -0.0098 +/- 0.0076 | -0.0007 +/- 0.0177 |
| `ratio_two_b` *~* | 146 | +0.0295 | 0.445 | -0.1011 | -0.0183 | +0.1910 | 0.178 | -0.0092 +/- 0.0117 | -0.0102 +/- 0.0139 | -0.0011 +/- 0.0088 |
| `ratio_hold6_b` *~* | 146 | +0.0288 | 0.397 | -0.0859 | -0.0214 | +0.1576 | 0.174 | -0.0099 +/- 0.0186 | -0.0109 +/- 0.0208 | -0.0018 +/- 0.0045 |
| `ratio_g_b` *~* | 146 | +0.0274 | 0.390 | -0.0723 | -0.0214 | +0.1439 | 0.166 | -0.0113 +/- 0.0191 | -0.0123 +/- 0.0212 | -0.0032 +/- 0.0014 |
| `ratio_g_a` *~* | 146 | +0.0231 | 0.370 | -0.0732 | -0.0226 | +0.1425 | 0.140 | -0.0156 +/- 0.0190 | -0.0166 +/- 0.0211 | -0.0075 +/- 0.0026 |
| `oracle` | 146 | +0.1652 | 0.657 | -0.0268 | +0.0750 | +0.4510 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_hold6_a` +0.0437; runner-up `ratio_prop_b` by +0.0039 +/- 0.0057 (t 0.68 clustered); **28 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_hold6_a` +0.0437 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0050 +/- 0.0080, vs hold_6 +0.0040 +/- 0.0076, vs flip +0.0131 +/- 0.0200, capture 0.265. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.677, vs flip 0.667.

#### lane W cold.>=5, 3 SOL at position 1  (n = 146)

_The same rows as the canonical cell above, re-priced at 3 SOL - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_hold6_a` **<-** | 146 | +0.0404 | 0.411 | -0.0931 | -0.0186 | +0.1867 | 0.261 | +0.0048 +/- 0.0077 | +0.0039 +/- 0.0073 | +0.0116 +/- 0.0182 |
| `ratio_prop_b` *~* | 146 | +0.0382 | 0.425 | -0.0941 | -0.0181 | +0.1684 | 0.247 | +0.0025 +/- 0.0085 | +0.0017 +/- 0.0090 | +0.0093 +/- 0.0145 |
| `hold_6` *~* | 146 | +0.0365 | 0.431 | -0.1066 | -0.0177 | +0.1867 | 0.236 | +0.0009 +/- 0.0034 | +0.0000 +/- 0.0000 | +0.0076 +/- 0.0196 |
| `hold_6_lead` *~* | 146 | +0.0361 | 0.425 | -0.0940 | -0.0184 | +0.1867 | 0.233 | +0.0004 +/- 0.0041 | -0.0005 +/- 0.0028 | +0.0072 +/- 0.0194 |
| `ratio_level_50_a` *~* | 146 | +0.0359 | 0.418 | -0.0926 | -0.0216 | +0.1634 | 0.232 | +0.0002 +/- 0.0089 | -0.0006 +/- 0.0094 | +0.0070 +/- 0.0150 |
| `hold_5` *~* | 146 | +0.0357 | 0.431 | -0.1058 | -0.0177 | +0.1926 | 0.230 | +0.0000 +/- 0.0000 | -0.0009 +/- 0.0034 | +0.0068 +/- 0.0177 |
| `ratio_level_60_a` *~* | 146 | +0.0355 | 0.411 | -0.0926 | -0.0216 | +0.1634 | 0.229 | -0.0002 +/- 0.0089 | -0.0010 +/- 0.0094 | +0.0066 +/- 0.0150 |
| `ratio_full_a` *~* | 146 | +0.0349 | 0.438 | -0.1076 | -0.0188 | +0.1899 | 0.225 | -0.0008 +/- 0.0071 | -0.0016 +/- 0.0075 | +0.0060 +/- 0.0154 |
| `ratio_full_r05_a` *~* | 146 | +0.0349 | 0.438 | -0.1076 | -0.0188 | +0.1899 | 0.225 | -0.0008 +/- 0.0071 | -0.0016 +/- 0.0075 | +0.0060 +/- 0.0154 |
| `hold_8` *~* | 146 | +0.0329 | 0.445 | -0.1343 | -0.0163 | +0.2245 | 0.212 | -0.0028 +/- 0.0060 | -0.0036 +/- 0.0049 | +0.0040 +/- 0.0210 |
| `hold_4` *~* | 146 | +0.0322 | 0.418 | -0.1088 | -0.0177 | +0.1666 | 0.208 | -0.0035 +/- 0.0049 | -0.0044 +/- 0.0057 | +0.0033 +/- 0.0160 |
| `ratio_cum_a` *~* | 146 | +0.0319 | 0.438 | -0.1211 | -0.0188 | +0.1899 | 0.206 | -0.0037 +/- 0.0069 | -0.0046 +/- 0.0074 | +0.0031 +/- 0.0156 |
| `ratio_prop_a` *~* | 146 | +0.0310 | 0.438 | -0.1221 | -0.0165 | +0.1711 | 0.200 | -0.0047 +/- 0.0067 | -0.0055 +/- 0.0074 | +0.0021 +/- 0.0157 |
| `ratio_chunk_40_b` *~* | 146 | +0.0309 | 0.411 | -0.0901 | -0.0181 | +0.1651 | 0.200 | -0.0047 +/- 0.0119 | -0.0056 +/- 0.0137 | +0.0021 +/- 0.0069 |
| `ratio_chunk_25_b` *~* | 146 | +0.0307 | 0.425 | -0.0929 | -0.0190 | +0.1481 | 0.198 | -0.0049 +/- 0.0086 | -0.0058 +/- 0.0104 | +0.0018 +/- 0.0102 |
| `ratio_chunk_50_a` *~* | 146 | +0.0306 | 0.438 | -0.1221 | -0.0173 | +0.1720 | 0.198 | -0.0050 +/- 0.0064 | -0.0059 +/- 0.0070 | +0.0018 +/- 0.0156 |
| `ratio_full_b` *~* | 146 | +0.0305 | 0.418 | -0.0815 | -0.0194 | +0.1771 | 0.197 | -0.0051 +/- 0.0173 | -0.0060 +/- 0.0193 | +0.0016 +/- 0.0029 |
| `ratio_full_r05_b` *~* | 146 | +0.0305 | 0.418 | -0.0815 | -0.0194 | +0.1771 | 0.197 | -0.0051 +/- 0.0173 | -0.0060 +/- 0.0193 | +0.0016 +/- 0.0029 |
| `ratio_chunk_40_a` *~* | 146 | +0.0300 | 0.431 | -0.1221 | -0.0159 | +0.1651 | 0.194 | -0.0056 +/- 0.0061 | -0.0065 +/- 0.0068 | +0.0012 +/- 0.0158 |
| `ratio_chunk_50_b` *~* | 146 | +0.0300 | 0.418 | -0.0853 | -0.0187 | +0.1720 | 0.194 | -0.0057 +/- 0.0142 | -0.0066 +/- 0.0161 | +0.0011 +/- 0.0048 |
| `flow` *~* | 146 | +0.0293 | 0.397 | -0.0779 | -0.0223 | +0.1562 | 0.189 | -0.0064 +/- 0.0175 | -0.0072 +/- 0.0194 | +0.0004 +/- 0.0028 |
| `flip` *~* | 146 | +0.0289 | 0.404 | -0.0691 | -0.0188 | +0.1652 | 0.186 | -0.0068 +/- 0.0177 | -0.0076 +/- 0.0196 | +0.0000 +/- 0.0000 |
| `ratio_cum_b` *~* | 146 | +0.0289 | 0.418 | -0.0832 | -0.0194 | +0.1771 | 0.187 | -0.0068 +/- 0.0172 | -0.0076 +/- 0.0192 | +0.0000 +/- 0.0033 |
| `ratio_chunk_25_a` | 146 | +0.0287 | 0.438 | -0.1242 | -0.0167 | +0.1674 | 0.186 | -0.0069 +/- 0.0059 | -0.0078 +/- 0.0067 | -0.0001 +/- 0.0160 |
| `ratio_level_50_b` *~* | 146 | +0.0284 | 0.397 | -0.0779 | -0.0223 | +0.1562 | 0.183 | -0.0073 +/- 0.0175 | -0.0081 +/- 0.0194 | -0.0005 +/- 0.0028 |
| `ratio_level_60_b` *~* | 146 | +0.0284 | 0.397 | -0.0779 | -0.0223 | +0.1562 | 0.183 | -0.0073 +/- 0.0175 | -0.0081 +/- 0.0194 | -0.0005 +/- 0.0028 |
| `ratio_two_b` *~* | 146 | +0.0276 | 0.445 | -0.0959 | -0.0173 | +0.1802 | 0.178 | -0.0081 +/- 0.0106 | -0.0089 +/- 0.0126 | -0.0013 +/- 0.0083 |
| `ratio_two_a` | 146 | +0.0274 | 0.438 | -0.1328 | -0.0181 | +0.2092 | 0.177 | -0.0083 +/- 0.0064 | -0.0091 +/- 0.0072 | -0.0015 +/- 0.0162 |
| `ratio_hold6_b` *~* | 146 | +0.0271 | 0.397 | -0.0814 | -0.0203 | +0.1492 | 0.175 | -0.0085 +/- 0.0170 | -0.0094 +/- 0.0190 | -0.0017 +/- 0.0042 |
| `ratio_g_b` *~* | 146 | +0.0262 | 0.390 | -0.0691 | -0.0205 | +0.1377 | 0.169 | -0.0095 +/- 0.0176 | -0.0103 +/- 0.0195 | -0.0027 +/- 0.0013 |
| `ratio_g_a` *~* | 146 | +0.0218 | 0.370 | -0.0696 | -0.0223 | +0.1347 | 0.141 | -0.0138 +/- 0.0174 | -0.0147 +/- 0.0193 | -0.0071 +/- 0.0024 |
| `oracle` | 146 | +0.1548 | 0.657 | -0.0254 | +0.0719 | +0.4289 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_hold6_a` +0.0404; runner-up `ratio_prop_b` by +0.0023 +/- 0.0053 (t 0.43 clustered); **28 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_hold6_a` +0.0404 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0048 +/- 0.0077, vs hold_6 +0.0039 +/- 0.0073, vs flip +0.0116 +/- 0.0182, capture 0.261. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.667, vs flip 0.677.

Lane W `cold.>=5` at 1 SOL, position 1: the argmax is `ratio_hold6_a` at +0.0437 per SOL over 146 rows, with 28 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_hold6_a` at +0.0437 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0050 +/- 0.0080, vs hold_6 +0.0040 +/- 0.0076, vs flip +0.0131 +/- 0.0200, and once the 24-way search is corrected for, family-wise p 0.677 against hold_5 and 0.667 against flip - it clears neither at 5%. The fixed reference points are hold_5 +0.0387 (win 0.43), hold_6 +0.0397 and flip +0.0306 (win 0.40); the ceiling `oracle` is +0.1652, and the best ratio variant captures 0.265 of it against 0.240 for the best baseline (n/a where the policy's own mean is not positive).

### 2.cold.all  (ROLLUP - the union of the size buckets, not extra evidence)

#### lane W cold.all, 1 SOL at position 1  (n = 3029)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_level_50_b` **<-** | 3029 | +0.0025 | 0.324 | -0.0713 | -0.0249 | +0.0956 | 0.027 | +0.0053 +/- 0.0022 | +0.0056 +/- 0.0026 | +0.0017 +/- 0.0013 |
| `ratio_level_60_b` *~* | 3029 | +0.0023 | 0.323 | -0.0707 | -0.0248 | +0.0918 | 0.025 | +0.0050 +/- 0.0024 | +0.0053 +/- 0.0027 | +0.0014 +/- 0.0013 |
| `flow` *~* | 3029 | +0.0021 | 0.322 | -0.0725 | -0.0249 | +0.0947 | 0.023 | +0.0048 +/- 0.0022 | +0.0052 +/- 0.0026 | +0.0013 +/- 0.0013 |
| `ratio_full_b` *~* | 3029 | +0.0015 | 0.332 | -0.0736 | -0.0237 | +0.0955 | 0.016 | +0.0042 +/- 0.0022 | +0.0045 +/- 0.0025 | +0.0006 +/- 0.0010 |
| `ratio_cum_b` *~* | 3029 | +0.0015 | 0.333 | -0.0744 | -0.0237 | +0.0959 | 0.016 | +0.0042 +/- 0.0022 | +0.0045 +/- 0.0025 | +0.0007 +/- 0.0010 |
| `ratio_full_r05_b` *~* | 3029 | +0.0015 | 0.332 | -0.0736 | -0.0237 | +0.0955 | 0.016 | +0.0042 +/- 0.0022 | +0.0045 +/- 0.0025 | +0.0006 +/- 0.0010 |
| `flip` *~* | 3029 | +0.0009 | 0.324 | -0.0640 | -0.0236 | +0.0879 | 0.009 | +0.0036 +/- 0.0025 | +0.0039 +/- 0.0026 | +0.0000 +/- 0.0000 |
| `ratio_prop_b` *~* | 3029 | +0.0007 | 0.354 | -0.0969 | -0.0199 | +0.0998 | 0.007 | +0.0034 +/- 0.0018 | +0.0037 +/- 0.0023 | -0.0002 +/- 0.0018 |
| `ratio_hold6_b` *~* | 3029 | +0.0005 | 0.322 | -0.0836 | -0.0268 | +0.1013 | 0.005 | +0.0032 +/- 0.0020 | +0.0035 +/- 0.0021 | -0.0004 +/- 0.0016 |
| `ratio_two_b` *~* | 3029 | +0.0003 | 0.343 | -0.0996 | -0.0232 | +0.1042 | 0.003 | +0.0030 +/- 0.0019 | +0.0033 +/- 0.0022 | -0.0006 +/- 0.0019 |
| `ratio_level_50_a` *~* | 3029 | -0.0004 | 0.349 | -0.0985 | -0.0235 | +0.1023 | n/a | +0.0023 +/- 0.0020 | +0.0026 +/- 0.0023 | -0.0013 +/- 0.0020 |
| `ratio_level_60_a` *~* | 3029 | -0.0004 | 0.348 | -0.0968 | -0.0232 | +0.1014 | n/a | +0.0023 +/- 0.0022 | +0.0026 +/- 0.0024 | -0.0012 +/- 0.0020 |
| `ratio_g_b` | 3029 | -0.0006 | 0.310 | -0.0654 | -0.0240 | +0.0831 | n/a | +0.0021 +/- 0.0023 | +0.0024 +/- 0.0025 | -0.0015 +/- 0.0005 |
| `ratio_chunk_50_b` | 3029 | -0.0011 | 0.331 | -0.0828 | -0.0244 | +0.0955 | n/a | +0.0017 +/- 0.0019 | +0.0020 +/- 0.0023 | -0.0019 +/- 0.0012 |
| `ratio_chunk_40_b` | 3029 | -0.0015 | 0.332 | -0.0850 | -0.0240 | +0.0955 | n/a | +0.0012 +/- 0.0018 | +0.0015 +/- 0.0021 | -0.0024 +/- 0.0013 |
| `hold_4` | 3029 | -0.0018 | 0.354 | -0.1135 | -0.0211 | +0.1087 | n/a | +0.0009 +/- 0.0010 | +0.0012 +/- 0.0015 | -0.0027 +/- 0.0022 |
| `ratio_full_a` | 3029 | -0.0019 | 0.375 | -0.1113 | -0.0195 | +0.1044 | n/a | +0.0008 +/- 0.0019 | +0.0011 +/- 0.0020 | -0.0028 +/- 0.0018 |
| `ratio_full_r05_a` | 3029 | -0.0019 | 0.375 | -0.1117 | -0.0195 | +0.1046 | n/a | +0.0008 +/- 0.0019 | +0.0011 +/- 0.0020 | -0.0028 +/- 0.0018 |
| `ratio_cum_a` | 3029 | -0.0020 | 0.376 | -0.1134 | -0.0195 | +0.1044 | n/a | +0.0007 +/- 0.0019 | +0.0010 +/- 0.0020 | -0.0029 +/- 0.0018 |
| `ratio_hold6_a` | 3029 | -0.0021 | 0.347 | -0.1076 | -0.0235 | +0.1055 | n/a | +0.0006 +/- 0.0015 | +0.0009 +/- 0.0016 | -0.0029 +/- 0.0021 |
| `ratio_prop_a` | 3029 | -0.0026 | 0.370 | -0.1172 | -0.0206 | +0.1066 | n/a | +0.0001 +/- 0.0017 | +0.0004 +/- 0.0019 | -0.0035 +/- 0.0020 |
| `ratio_g_a` | 3029 | -0.0026 | 0.293 | -0.0709 | -0.0249 | +0.0819 | n/a | +0.0001 +/- 0.0023 | +0.0004 +/- 0.0024 | -0.0035 +/- 0.0008 |
| `hold_5` | 3029 | -0.0027 | 0.366 | -0.1206 | -0.0209 | +0.1157 | n/a | +0.0000 +/- 0.0000 | +0.0003 +/- 0.0011 | -0.0036 +/- 0.0025 |
| `hold_6` | 3029 | -0.0030 | 0.367 | -0.1276 | -0.0204 | +0.1294 | n/a | -0.0003 +/- 0.0011 | +0.0000 +/- 0.0000 | -0.0039 +/- 0.0026 |
| `hold_6_lead` | 3029 | -0.0036 | 0.365 | -0.1229 | -0.0208 | +0.1227 | n/a | -0.0009 +/- 0.0012 | -0.0006 +/- 0.0008 | -0.0044 +/- 0.0024 |
| `ratio_chunk_25_b` | 3029 | -0.0039 | 0.334 | -0.0962 | -0.0251 | +0.0968 | n/a | -0.0012 +/- 0.0015 | -0.0009 +/- 0.0018 | -0.0047 +/- 0.0015 |
| `ratio_chunk_50_a` | 3029 | -0.0044 | 0.369 | -0.1178 | -0.0207 | +0.1093 | n/a | -0.0017 +/- 0.0017 | -0.0014 +/- 0.0019 | -0.0053 +/- 0.0019 |
| `ratio_chunk_40_a` | 3029 | -0.0048 | 0.368 | -0.1217 | -0.0209 | +0.1099 | n/a | -0.0021 +/- 0.0017 | -0.0018 +/- 0.0018 | -0.0057 +/- 0.0020 |
| `hold_8` | 3029 | -0.0049 | 0.380 | -0.1386 | -0.0196 | +0.1349 | n/a | -0.0022 +/- 0.0019 | -0.0019 +/- 0.0013 | -0.0058 +/- 0.0032 |
| `ratio_chunk_25_a` | 3029 | -0.0055 | 0.367 | -0.1261 | -0.0213 | +0.1182 | n/a | -0.0028 +/- 0.0016 | -0.0025 +/- 0.0016 | -0.0064 +/- 0.0021 |
| `ratio_two_a` | 3029 | -0.0056 | 0.370 | -0.1343 | -0.0215 | +0.1228 | n/a | -0.0029 +/- 0.0018 | -0.0026 +/- 0.0017 | -0.0065 +/- 0.0023 |
| `oracle` | 3029 | +0.0934 | 0.639 | -0.0268 | +0.0309 | +0.2712 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_level_50_b` +0.0025; runner-up `ratio_level_60_b` by +0.0002 +/- 0.0003 (t 0.74 clustered); **11 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.0025 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0053 +/- 0.0022, vs hold_6 +0.0056 +/- 0.0026, vs flip +0.0017 +/- 0.0013, capture 0.027. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.008, vs flip 0.189.

#### lane W cold.all, 3 SOL at position 1  (n = 3029)

_The same rows as the canonical cell above, re-priced at 3 SOL - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_level_50_b` **<-** | 3029 | +0.0021 | 0.325 | -0.0676 | -0.0236 | +0.0896 | 0.024 | +0.0050 +/- 0.0021 | +0.0054 +/- 0.0025 | +0.0015 +/- 0.0012 |
| `ratio_level_60_b` *~* | 3029 | +0.0019 | 0.324 | -0.0668 | -0.0234 | +0.0873 | 0.022 | +0.0048 +/- 0.0022 | +0.0052 +/- 0.0025 | +0.0013 +/- 0.0012 |
| `flow` *~* | 3029 | +0.0017 | 0.323 | -0.0689 | -0.0236 | +0.0894 | 0.020 | +0.0047 +/- 0.0021 | +0.0050 +/- 0.0024 | +0.0012 +/- 0.0012 |
| `ratio_prop_b` *~* | 3029 | +0.0016 | 0.359 | -0.0913 | -0.0176 | +0.0946 | 0.018 | +0.0045 +/- 0.0017 | +0.0048 +/- 0.0022 | +0.0010 +/- 0.0016 |
| `ratio_cum_b` *~* | 3029 | +0.0012 | 0.333 | -0.0708 | -0.0224 | +0.0895 | 0.013 | +0.0041 +/- 0.0020 | +0.0044 +/- 0.0023 | +0.0006 +/- 0.0009 |
| `ratio_full_b` *~* | 3029 | +0.0011 | 0.333 | -0.0702 | -0.0224 | +0.0894 | 0.013 | +0.0040 +/- 0.0021 | +0.0044 +/- 0.0023 | +0.0006 +/- 0.0009 |
| `ratio_full_r05_b` *~* | 3029 | +0.0011 | 0.333 | -0.0702 | -0.0224 | +0.0894 | 0.013 | +0.0041 +/- 0.0021 | +0.0044 +/- 0.0023 | +0.0006 +/- 0.0009 |
| `flip` *~* | 3029 | +0.0006 | 0.324 | -0.0606 | -0.0224 | +0.0823 | 0.006 | +0.0035 +/- 0.0024 | +0.0038 +/- 0.0025 | +0.0000 +/- 0.0000 |
| `ratio_hold6_b` *~* | 3029 | +0.0001 | 0.322 | -0.0793 | -0.0254 | +0.0950 | 0.001 | +0.0031 +/- 0.0018 | +0.0034 +/- 0.0020 | -0.0004 +/- 0.0015 |
| `ratio_two_b` *~* | 3029 | +0.0000 | 0.345 | -0.0949 | -0.0220 | +0.0985 | 0.000 | +0.0030 +/- 0.0018 | +0.0033 +/- 0.0021 | -0.0005 +/- 0.0018 |
| `ratio_chunk_50_b` | 3029 | -0.0001 | 0.338 | -0.0772 | -0.0220 | +0.0901 | n/a | +0.0028 +/- 0.0018 | +0.0031 +/- 0.0021 | -0.0007 +/- 0.0011 |
| `ratio_g_b` | 3029 | -0.0005 | 0.312 | -0.0622 | -0.0227 | +0.0796 | n/a | +0.0024 +/- 0.0022 | +0.0027 +/- 0.0024 | -0.0011 +/- 0.0005 |
| `ratio_chunk_40_b` | 3029 | -0.0006 | 0.338 | -0.0797 | -0.0217 | +0.0910 | n/a | +0.0023 +/- 0.0017 | +0.0027 +/- 0.0020 | -0.0011 +/- 0.0012 |
| `ratio_level_50_a` | 3029 | -0.0007 | 0.349 | -0.0935 | -0.0222 | +0.0962 | n/a | +0.0022 +/- 0.0019 | +0.0026 +/- 0.0022 | -0.0012 +/- 0.0019 |
| `ratio_level_60_a` | 3029 | -0.0007 | 0.347 | -0.0917 | -0.0220 | +0.0954 | n/a | +0.0023 +/- 0.0020 | +0.0026 +/- 0.0023 | -0.0012 +/- 0.0019 |
| `ratio_chunk_25_b` | 3029 | -0.0019 | 0.345 | -0.0896 | -0.0215 | +0.0938 | n/a | +0.0010 +/- 0.0014 | +0.0013 +/- 0.0017 | -0.0025 +/- 0.0014 |
| `hold_4` | 3029 | -0.0021 | 0.355 | -0.1067 | -0.0200 | +0.1026 | n/a | +0.0008 +/- 0.0009 | +0.0012 +/- 0.0014 | -0.0027 +/- 0.0021 |
| `ratio_full_a` | 3029 | -0.0021 | 0.375 | -0.1059 | -0.0184 | +0.0988 | n/a | +0.0008 +/- 0.0018 | +0.0011 +/- 0.0019 | -0.0027 +/- 0.0016 |
| `ratio_full_r05_a` | 3029 | -0.0021 | 0.375 | -0.1062 | -0.0184 | +0.0989 | n/a | +0.0008 +/- 0.0018 | +0.0011 +/- 0.0019 | -0.0027 +/- 0.0016 |
| `ratio_cum_a` | 3029 | -0.0022 | 0.376 | -0.1075 | -0.0184 | +0.0988 | n/a | +0.0007 +/- 0.0018 | +0.0010 +/- 0.0019 | -0.0028 +/- 0.0017 |
| `ratio_prop_a` | 3029 | -0.0023 | 0.372 | -0.1107 | -0.0191 | +0.1010 | n/a | +0.0007 +/- 0.0016 | +0.0010 +/- 0.0018 | -0.0028 +/- 0.0018 |
| `ratio_hold6_a` | 3029 | -0.0023 | 0.347 | -0.1024 | -0.0223 | +0.0986 | n/a | +0.0006 +/- 0.0014 | +0.0009 +/- 0.0015 | -0.0029 +/- 0.0020 |
| `ratio_g_a` | 3029 | -0.0024 | 0.295 | -0.0668 | -0.0236 | +0.0786 | n/a | +0.0005 +/- 0.0022 | +0.0008 +/- 0.0023 | -0.0030 +/- 0.0007 |
| `hold_5` | 3029 | -0.0029 | 0.366 | -0.1137 | -0.0198 | +0.1097 | n/a | +0.0000 +/- 0.0000 | +0.0003 +/- 0.0010 | -0.0035 +/- 0.0024 |
| `hold_6` | 3029 | -0.0033 | 0.368 | -0.1216 | -0.0193 | +0.1233 | n/a | -0.0003 +/- 0.0010 | +0.0000 +/- 0.0000 | -0.0038 +/- 0.0025 |
| `ratio_chunk_50_a` | 3029 | -0.0037 | 0.374 | -0.1108 | -0.0191 | +0.1030 | n/a | -0.0007 +/- 0.0016 | -0.0004 +/- 0.0018 | -0.0042 +/- 0.0017 |
| `hold_6_lead` | 3029 | -0.0038 | 0.365 | -0.1166 | -0.0196 | +0.1152 | n/a | -0.0008 +/- 0.0012 | -0.0005 +/- 0.0008 | -0.0043 +/- 0.0022 |
| `ratio_chunk_40_a` | 3029 | -0.0041 | 0.372 | -0.1122 | -0.0196 | +0.1040 | n/a | -0.0011 +/- 0.0016 | -0.0008 +/- 0.0017 | -0.0046 +/- 0.0018 |
| `ratio_chunk_25_a` | 3029 | -0.0049 | 0.371 | -0.1160 | -0.0199 | +0.1107 | n/a | -0.0019 +/- 0.0015 | -0.0016 +/- 0.0015 | -0.0054 +/- 0.0020 |
| `hold_8` | 3029 | -0.0051 | 0.380 | -0.1313 | -0.0187 | +0.1272 | n/a | -0.0022 +/- 0.0018 | -0.0019 +/- 0.0012 | -0.0057 +/- 0.0030 |
| `ratio_two_a` | 3029 | -0.0058 | 0.370 | -0.1279 | -0.0204 | +0.1163 | n/a | -0.0028 +/- 0.0017 | -0.0025 +/- 0.0016 | -0.0063 +/- 0.0021 |
| `oracle` | 3029 | +0.0875 | 0.638 | -0.0254 | +0.0292 | +0.2547 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_level_50_b` +0.0021; runner-up `ratio_level_60_b` by +0.0002 +/- 0.0003 (t 0.74 clustered); **9 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.0021 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0050 +/- 0.0021, vs hold_6 +0.0054 +/- 0.0025, vs flip +0.0015 +/- 0.0012, capture 0.024. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.005, vs flip 0.194.

Lane W `cold.all` at 1 SOL, position 1: the argmax is `ratio_level_50_b` at +0.0025 per SOL over 3029 rows, with 11 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_level_50_b` at +0.0025 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0053 +/- 0.0022, vs hold_6 +0.0056 +/- 0.0026, vs flip +0.0017 +/- 0.0013, and once the 24-way search is corrected for, family-wise p 0.008 against hold_5 and 0.189 against flip - it clears hold_5 but not flip at 5%. The fixed reference points are hold_5 -0.0027 (win 0.37), hold_6 -0.0030 and flip +0.0009 (win 0.32); the ceiling `oracle` is +0.0934, and the best ratio variant captures 0.027 of it against 0.023 for the best baseline (n/a where the policy's own mean is not positive).

### 2.hot.2-3

#### lane W hot.2-3, 1 SOL at position 1  (n = 372)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 372 | +0.1252 | 0.793 | -0.0268 | +0.0923 | +0.3374 | 0.516 | +0.0134 +/- 0.0065 | +0.0178 +/- 0.0072 | +0.0000 +/- 0.0000 |
| `ratio_level_50_b` *~* | 372 | +0.1232 | 0.769 | -0.0268 | +0.0923 | +0.3409 | 0.507 | +0.0114 +/- 0.0052 | +0.0158 +/- 0.0060 | -0.0020 +/- 0.0038 |
| `ratio_level_60_b` *~* | 372 | +0.1227 | 0.766 | -0.0268 | +0.0923 | +0.3409 | 0.505 | +0.0110 +/- 0.0052 | +0.0153 +/- 0.0061 | -0.0025 +/- 0.0038 |
| `ratio_cum_b` *~* | 372 | +0.1222 | 0.771 | -0.0268 | +0.0923 | +0.3380 | 0.503 | +0.0104 +/- 0.0054 | +0.0148 +/- 0.0061 | -0.0030 +/- 0.0036 |
| `ratio_full_b` *~* | 372 | +0.1221 | 0.769 | -0.0268 | +0.0909 | +0.3380 | 0.503 | +0.0103 +/- 0.0054 | +0.0147 +/- 0.0061 | -0.0031 +/- 0.0036 |
| `ratio_full_r05_b` *~* | 372 | +0.1221 | 0.769 | -0.0268 | +0.0909 | +0.3380 | 0.503 | +0.0103 +/- 0.0054 | +0.0147 +/- 0.0061 | -0.0031 +/- 0.0036 |
| `flow` *~* | 372 | +0.1218 | 0.763 | -0.0268 | +0.0904 | +0.3409 | 0.502 | +0.0101 +/- 0.0051 | +0.0144 +/- 0.0060 | -0.0034 +/- 0.0039 |
| `ratio_prop_b` *~* | 372 | +0.1214 | 0.782 | -0.0252 | +0.0913 | +0.3354 | 0.500 | +0.0097 +/- 0.0049 | +0.0140 +/- 0.0058 | -0.0038 +/- 0.0040 |
| `ratio_two_b` *~* | 372 | +0.1195 | 0.774 | -0.0272 | +0.0861 | +0.3409 | 0.492 | +0.0078 +/- 0.0047 | +0.0121 +/- 0.0055 | -0.0057 +/- 0.0043 |
| `ratio_chunk_50_b` *~* | 372 | +0.1190 | 0.769 | -0.0288 | +0.0841 | +0.3357 | 0.490 | +0.0072 +/- 0.0049 | +0.0116 +/- 0.0056 | -0.0062 +/- 0.0037 |
| `hold_8` *~* | 372 | +0.1184 | 0.723 | -0.0981 | +0.0840 | +0.3680 | 0.487 | +0.0066 +/- 0.0067 | +0.0110 +/- 0.0050 | -0.0068 +/- 0.0094 |
| `ratio_chunk_40_b` *~* | 372 | +0.1180 | 0.769 | -0.0288 | +0.0834 | +0.3322 | 0.486 | +0.0062 +/- 0.0046 | +0.0106 +/- 0.0054 | -0.0073 +/- 0.0037 |
| `ratio_g_b` | 372 | +0.1170 | 0.750 | -0.0268 | +0.0832 | +0.3322 | 0.482 | +0.0053 +/- 0.0051 | +0.0096 +/- 0.0061 | -0.0082 +/- 0.0027 |
| `ratio_full_r05_a` | 372 | +0.1154 | 0.763 | -0.0437 | +0.0874 | +0.3342 | 0.475 | +0.0036 +/- 0.0054 | +0.0080 +/- 0.0059 | -0.0098 +/- 0.0043 |
| `ratio_chunk_25_b` | 372 | +0.1153 | 0.763 | -0.0353 | +0.0823 | +0.3483 | 0.475 | +0.0036 +/- 0.0041 | +0.0080 +/- 0.0045 | -0.0099 +/- 0.0043 |
| `ratio_level_50_a` | 372 | +0.1153 | 0.758 | -0.0413 | +0.0878 | +0.3374 | 0.475 | +0.0035 +/- 0.0052 | +0.0079 +/- 0.0059 | -0.0099 +/- 0.0041 |
| `ratio_cum_a` | 372 | +0.1153 | 0.766 | -0.0437 | +0.0878 | +0.3342 | 0.475 | +0.0035 +/- 0.0054 | +0.0079 +/- 0.0059 | -0.0099 +/- 0.0043 |
| `ratio_hold6_b` *~* | 372 | +0.1151 | 0.750 | -0.0328 | +0.0733 | +0.3438 | 0.474 | +0.0034 +/- 0.0044 | +0.0077 +/- 0.0056 | -0.0101 +/- 0.0052 |
| `ratio_full_a` | 372 | +0.1150 | 0.763 | -0.0437 | +0.0874 | +0.3342 | 0.473 | +0.0032 +/- 0.0054 | +0.0076 +/- 0.0059 | -0.0102 +/- 0.0042 |
| `ratio_prop_a` | 372 | +0.1150 | 0.758 | -0.0389 | +0.0881 | +0.3354 | 0.474 | +0.0033 +/- 0.0050 | +0.0076 +/- 0.0055 | -0.0102 +/- 0.0046 |
| `ratio_level_60_a` | 372 | +0.1149 | 0.755 | -0.0413 | +0.0878 | +0.3374 | 0.473 | +0.0032 +/- 0.0052 | +0.0075 +/- 0.0060 | -0.0103 +/- 0.0040 |
| `ratio_g_a` | 372 | +0.1147 | 0.726 | -0.0292 | +0.0812 | +0.3326 | 0.472 | +0.0029 +/- 0.0045 | +0.0073 +/- 0.0052 | -0.0105 +/- 0.0039 |
| `ratio_chunk_50_a` | 372 | +0.1144 | 0.758 | -0.0495 | +0.0862 | +0.3357 | 0.471 | +0.0026 +/- 0.0045 | +0.0070 +/- 0.0049 | -0.0108 +/- 0.0050 |
| `ratio_chunk_40_a` | 372 | +0.1143 | 0.755 | -0.0570 | +0.0878 | +0.3326 | 0.470 | +0.0025 +/- 0.0043 | +0.0069 +/- 0.0045 | -0.0109 +/- 0.0053 |
| `hold_4` *~* | 372 | +0.1141 | 0.742 | -0.0555 | +0.0859 | +0.3551 | 0.470 | +0.0024 +/- 0.0034 | +0.0067 +/- 0.0050 | -0.0111 +/- 0.0057 |
| `ratio_hold6_a` | 372 | +0.1135 | 0.747 | -0.0479 | +0.0712 | +0.3655 | 0.467 | +0.0017 +/- 0.0042 | +0.0061 +/- 0.0048 | -0.0117 +/- 0.0058 |
| `ratio_two_a` *~* | 372 | +0.1133 | 0.739 | -0.0778 | +0.0830 | +0.3487 | 0.467 | +0.0015 +/- 0.0051 | +0.0059 +/- 0.0050 | -0.0119 +/- 0.0072 |
| `ratio_chunk_25_a` | 372 | +0.1132 | 0.745 | -0.0723 | +0.0866 | +0.3273 | 0.466 | +0.0014 +/- 0.0043 | +0.0058 +/- 0.0040 | -0.0120 +/- 0.0060 |
| `hold_5` | 372 | +0.1118 | 0.734 | -0.0607 | +0.0791 | +0.3696 | 0.460 | +0.0000 +/- 0.0000 | +0.0044 +/- 0.0034 | -0.0134 +/- 0.0065 |
| `hold_6_lead` | 372 | +0.1085 | 0.731 | -0.0759 | +0.0747 | +0.3707 | 0.447 | -0.0033 +/- 0.0034 | +0.0011 +/- 0.0010 | -0.0167 +/- 0.0070 |
| `hold_6` | 372 | +0.1074 | 0.729 | -0.0859 | +0.0747 | +0.3707 | 0.442 | -0.0044 +/- 0.0034 | +0.0000 +/- 0.0000 | -0.0178 +/- 0.0072 |
| `oracle` | 372 | +0.2429 | 0.900 | +0.0010 | +0.1596 | +0.5284 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.1252; runner-up `ratio_level_50_b` by +0.0020 +/- 0.0038 (t 0.53 clustered); **14 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.1232 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0114 +/- 0.0052, vs hold_6 +0.0158 +/- 0.0060, vs flip -0.0020 +/- 0.0038, capture 0.507. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.025, vs flip 0.969.

#### lane W hot.2-3, 3 SOL at position 1  (n = 372)

_The same rows as the canonical cell above, re-priced at 3 SOL - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 372 | +0.1168 | 0.793 | -0.0254 | +0.0874 | +0.3149 | 0.518 | +0.0128 +/- 0.0061 | +0.0170 +/- 0.0068 | +0.0000 +/- 0.0000 |
| `ratio_level_50_b` *~* | 372 | +0.1148 | 0.769 | -0.0254 | +0.0870 | +0.3200 | 0.509 | +0.0108 +/- 0.0049 | +0.0150 +/- 0.0057 | -0.0020 +/- 0.0036 |
| `ratio_level_60_b` *~* | 372 | +0.1144 | 0.766 | -0.0254 | +0.0870 | +0.3200 | 0.507 | +0.0104 +/- 0.0049 | +0.0145 +/- 0.0057 | -0.0024 +/- 0.0035 |
| `ratio_prop_b` *~* | 372 | +0.1141 | 0.785 | -0.0222 | +0.0867 | +0.3176 | 0.506 | +0.0101 +/- 0.0046 | +0.0143 +/- 0.0055 | -0.0027 +/- 0.0037 |
| `ratio_cum_b` *~* | 372 | +0.1139 | 0.771 | -0.0254 | +0.0870 | +0.3193 | 0.505 | +0.0099 +/- 0.0051 | +0.0140 +/- 0.0057 | -0.0029 +/- 0.0034 |
| `ratio_full_b` *~* | 372 | +0.1138 | 0.769 | -0.0254 | +0.0861 | +0.3193 | 0.504 | +0.0098 +/- 0.0051 | +0.0140 +/- 0.0057 | -0.0030 +/- 0.0034 |
| `ratio_full_r05_b` *~* | 372 | +0.1138 | 0.769 | -0.0254 | +0.0861 | +0.3193 | 0.504 | +0.0098 +/- 0.0051 | +0.0140 +/- 0.0057 | -0.0030 +/- 0.0034 |
| `flow` *~* | 372 | +0.1135 | 0.763 | -0.0254 | +0.0859 | +0.3200 | 0.503 | +0.0095 +/- 0.0048 | +0.0137 +/- 0.0056 | -0.0033 +/- 0.0037 |
| `ratio_chunk_50_b` *~* | 372 | +0.1124 | 0.774 | -0.0261 | +0.0816 | +0.3176 | 0.498 | +0.0083 +/- 0.0046 | +0.0125 +/- 0.0053 | -0.0044 +/- 0.0035 |
| `ratio_two_b` *~* | 372 | +0.1116 | 0.774 | -0.0257 | +0.0816 | +0.3200 | 0.495 | +0.0076 +/- 0.0044 | +0.0118 +/- 0.0051 | -0.0052 +/- 0.0041 |
| `ratio_chunk_40_b` *~* | 372 | +0.1112 | 0.780 | -0.0261 | +0.0789 | +0.3077 | 0.493 | +0.0072 +/- 0.0044 | +0.0113 +/- 0.0051 | -0.0056 +/- 0.0035 |
| `hold_8` *~* | 372 | +0.1100 | 0.723 | -0.0936 | +0.0786 | +0.3433 | 0.487 | +0.0060 +/- 0.0063 | +0.0101 +/- 0.0047 | -0.0068 +/- 0.0088 |
| `ratio_g_b` | 372 | +0.1099 | 0.758 | -0.0254 | +0.0769 | +0.3073 | 0.487 | +0.0059 +/- 0.0048 | +0.0100 +/- 0.0058 | -0.0069 +/- 0.0026 |
| `ratio_chunk_25_b` | 372 | +0.1092 | 0.777 | -0.0308 | +0.0794 | +0.3139 | 0.484 | +0.0052 +/- 0.0039 | +0.0094 +/- 0.0044 | -0.0076 +/- 0.0037 |
| `ratio_chunk_50_a` *~* | 372 | +0.1082 | 0.763 | -0.0422 | +0.0792 | +0.3059 | 0.479 | +0.0042 +/- 0.0043 | +0.0083 +/- 0.0047 | -0.0086 +/- 0.0047 |
| `ratio_g_a` | 372 | +0.1079 | 0.731 | -0.0257 | +0.0758 | +0.3099 | 0.478 | +0.0039 +/- 0.0043 | +0.0081 +/- 0.0050 | -0.0089 +/- 0.0036 |
| `ratio_prop_a` | 372 | +0.1078 | 0.761 | -0.0368 | +0.0820 | +0.3166 | 0.478 | +0.0037 +/- 0.0047 | +0.0079 +/- 0.0052 | -0.0090 +/- 0.0043 |
| `ratio_chunk_40_a` *~* | 372 | +0.1077 | 0.761 | -0.0445 | +0.0804 | +0.3099 | 0.477 | +0.0037 +/- 0.0041 | +0.0079 +/- 0.0044 | -0.0091 +/- 0.0050 |
| `ratio_chunk_25_a` *~* | 372 | +0.1076 | 0.750 | -0.0641 | +0.0847 | +0.3133 | 0.477 | +0.0036 +/- 0.0040 | +0.0078 +/- 0.0039 | -0.0092 +/- 0.0055 |
| `ratio_cum_a` | 372 | +0.1075 | 0.766 | -0.0414 | +0.0829 | +0.3145 | 0.476 | +0.0034 +/- 0.0051 | +0.0076 +/- 0.0055 | -0.0093 +/- 0.0040 |
| `ratio_full_r05_a` | 372 | +0.1075 | 0.763 | -0.0414 | +0.0822 | +0.3145 | 0.477 | +0.0035 +/- 0.0051 | +0.0077 +/- 0.0055 | -0.0093 +/- 0.0040 |
| `ratio_level_50_a` | 372 | +0.1074 | 0.758 | -0.0393 | +0.0823 | +0.3166 | 0.476 | +0.0034 +/- 0.0049 | +0.0076 +/- 0.0056 | -0.0094 +/- 0.0038 |
| `ratio_full_a` | 372 | +0.1072 | 0.763 | -0.0414 | +0.0822 | +0.3145 | 0.475 | +0.0031 +/- 0.0051 | +0.0073 +/- 0.0055 | -0.0096 +/- 0.0040 |
| `ratio_hold6_b` *~* | 372 | +0.1072 | 0.750 | -0.0311 | +0.0685 | +0.3200 | 0.475 | +0.0031 +/- 0.0041 | +0.0073 +/- 0.0053 | -0.0096 +/- 0.0049 |
| `ratio_level_60_a` | 372 | +0.1071 | 0.755 | -0.0393 | +0.0823 | +0.3166 | 0.475 | +0.0031 +/- 0.0049 | +0.0072 +/- 0.0056 | -0.0097 +/- 0.0037 |
| `hold_4` *~* | 372 | +0.1062 | 0.742 | -0.0524 | +0.0795 | +0.3296 | 0.471 | +0.0022 +/- 0.0032 | +0.0064 +/- 0.0047 | -0.0106 +/- 0.0054 |
| `ratio_two_a` *~* | 372 | +0.1057 | 0.742 | -0.0736 | +0.0780 | +0.3245 | 0.469 | +0.0017 +/- 0.0048 | +0.0059 +/- 0.0047 | -0.0111 +/- 0.0067 |
| `ratio_hold6_a` | 372 | +0.1056 | 0.747 | -0.0458 | +0.0675 | +0.3386 | 0.468 | +0.0015 +/- 0.0039 | +0.0057 +/- 0.0045 | -0.0113 +/- 0.0054 |
| `hold_5` | 372 | +0.1040 | 0.734 | -0.0572 | +0.0743 | +0.3462 | 0.461 | +0.0000 +/- 0.0000 | +0.0042 +/- 0.0032 | -0.0128 +/- 0.0061 |
| `hold_6_lead` | 372 | +0.1009 | 0.731 | -0.0716 | +0.0711 | +0.3449 | 0.447 | -0.0032 +/- 0.0032 | +0.0010 +/- 0.0010 | -0.0159 +/- 0.0066 |
| `hold_6` | 372 | +0.0999 | 0.729 | -0.0814 | +0.0711 | +0.3449 | 0.443 | -0.0042 +/- 0.0032 | +0.0000 +/- 0.0000 | -0.0170 +/- 0.0068 |
| `oracle` | 372 | +0.2256 | 0.900 | +0.0010 | +0.1513 | +0.4913 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.1168; runner-up `ratio_level_50_b` by +0.0020 +/- 0.0036 (t 0.55 clustered); **17 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.1148 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0108 +/- 0.0049, vs hold_6 +0.0150 +/- 0.0057, vs flip -0.0020 +/- 0.0036, capture 0.509. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.024, vs flip 0.975.

Lane W `hot.2-3` at 1 SOL, position 1: the argmax is `flip` at +0.1252 per SOL over 372 rows, with 14 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_level_50_b` at +0.1232 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0114 +/- 0.0052, vs hold_6 +0.0158 +/- 0.0060, vs flip -0.0020 +/- 0.0038, and once the 24-way search is corrected for, family-wise p 0.025 against hold_5 and 0.969 against flip - it clears hold_5 but not flip at 5%. The fixed reference points are hold_5 +0.1118 (win 0.73), hold_6 +0.1074 and flip +0.1252 (win 0.79); the ceiling `oracle` is +0.2429, and the best ratio variant captures 0.507 of it against 0.516 for the best baseline (n/a where the policy's own mean is not positive).

### 2.hot.3-5

#### lane W hot.3-5, 1 SOL at position 1  (n = 149)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 149 | +0.0980 | 0.685 | -0.0661 | +0.0592 | +0.3464 | 0.364 | +0.0330 +/- 0.0119 | +0.0152 +/- 0.0187 | +0.0000 +/- 0.0000 |
| `flow` *~* | 149 | +0.0958 | 0.671 | -0.0676 | +0.0544 | +0.3192 | 0.356 | +0.0308 +/- 0.0103 | +0.0129 +/- 0.0174 | -0.0022 +/- 0.0046 |
| `ratio_g_a` *~* | 149 | +0.0957 | 0.651 | -0.0715 | +0.0571 | +0.3081 | 0.356 | +0.0307 +/- 0.0130 | +0.0128 +/- 0.0129 | -0.0023 +/- 0.0101 |
| `ratio_level_50_b` *~* | 149 | +0.0956 | 0.678 | -0.0661 | +0.0567 | +0.3288 | 0.355 | +0.0306 +/- 0.0118 | +0.0127 +/- 0.0186 | -0.0024 +/- 0.0030 |
| `ratio_level_60_b` *~* | 149 | +0.0952 | 0.678 | -0.0661 | +0.0567 | +0.3288 | 0.354 | +0.0302 +/- 0.0119 | +0.0123 +/- 0.0187 | -0.0028 +/- 0.0026 |
| `ratio_full_b` *~* | 149 | +0.0949 | 0.678 | -0.0839 | +0.0578 | +0.3378 | 0.352 | +0.0299 +/- 0.0117 | +0.0120 +/- 0.0186 | -0.0031 +/- 0.0028 |
| `ratio_cum_b` *~* | 149 | +0.0949 | 0.678 | -0.0839 | +0.0578 | +0.3378 | 0.352 | +0.0299 +/- 0.0117 | +0.0120 +/- 0.0186 | -0.0031 +/- 0.0028 |
| `ratio_full_r05_b` *~* | 149 | +0.0949 | 0.678 | -0.0839 | +0.0578 | +0.3378 | 0.352 | +0.0299 +/- 0.0117 | +0.0120 +/- 0.0186 | -0.0031 +/- 0.0028 |
| `ratio_g_b` *~* | 149 | +0.0918 | 0.664 | -0.0676 | +0.0571 | +0.3151 | 0.341 | +0.0268 +/- 0.0105 | +0.0089 +/- 0.0176 | -0.0063 +/- 0.0035 |
| `ratio_hold6_b` *~* | 149 | +0.0902 | 0.638 | -0.0899 | +0.0651 | +0.3148 | 0.335 | +0.0252 +/- 0.0107 | +0.0073 +/- 0.0159 | -0.0078 +/- 0.0085 |
| `ratio_prop_b` | 149 | +0.0901 | 0.678 | -0.1056 | +0.0543 | +0.3296 | 0.335 | +0.0251 +/- 0.0115 | +0.0072 +/- 0.0185 | -0.0080 +/- 0.0035 |
| `ratio_chunk_40_a` *~* | 149 | +0.0898 | 0.671 | -0.1313 | +0.0537 | +0.3081 | 0.334 | +0.0248 +/- 0.0127 | +0.0069 +/- 0.0127 | -0.0083 +/- 0.0106 |
| `ratio_chunk_50_a` *~* | 149 | +0.0898 | 0.658 | -0.1291 | +0.0553 | +0.3109 | 0.334 | +0.0248 +/- 0.0122 | +0.0069 +/- 0.0133 | -0.0083 +/- 0.0092 |
| `ratio_chunk_50_b` | 149 | +0.0897 | 0.664 | -0.1058 | +0.0586 | +0.3157 | 0.333 | +0.0247 +/- 0.0110 | +0.0069 +/- 0.0180 | -0.0083 +/- 0.0038 |
| `hold_8` *~* | 149 | +0.0886 | 0.597 | -0.1666 | +0.0398 | +0.3310 | 0.329 | +0.0236 +/- 0.0213 | +0.0057 +/- 0.0111 | -0.0094 +/- 0.0264 |
| `ratio_chunk_25_a` *~* | 149 | +0.0886 | 0.631 | -0.1318 | +0.0546 | +0.3150 | 0.329 | +0.0236 +/- 0.0139 | +0.0057 +/- 0.0119 | -0.0094 +/- 0.0128 |
| `ratio_level_50_a` | 149 | +0.0880 | 0.658 | -0.0796 | +0.0504 | +0.3192 | 0.327 | +0.0230 +/- 0.0119 | +0.0051 +/- 0.0189 | -0.0101 +/- 0.0048 |
| `ratio_hold6_a` *~* | 149 | +0.0878 | 0.651 | -0.1358 | +0.0651 | +0.3093 | 0.326 | +0.0228 +/- 0.0109 | +0.0050 +/- 0.0156 | -0.0102 +/- 0.0089 |
| `hold_6_lead` *~* | 149 | +0.0875 | 0.644 | -0.1624 | +0.0586 | +0.3183 | 0.325 | +0.0225 +/- 0.0133 | +0.0046 +/- 0.0047 | -0.0105 +/- 0.0171 |
| `ratio_two_a` *~* | 149 | +0.0874 | 0.624 | -0.1433 | +0.0483 | +0.3358 | 0.325 | +0.0223 +/- 0.0167 | +0.0045 +/- 0.0123 | -0.0107 +/- 0.0165 |
| `ratio_full_a` | 149 | +0.0871 | 0.658 | -0.1171 | +0.0567 | +0.3094 | 0.324 | +0.0221 +/- 0.0116 | +0.0042 +/- 0.0187 | -0.0109 +/- 0.0039 |
| `ratio_chunk_40_b` | 149 | +0.0871 | 0.658 | -0.1101 | +0.0537 | +0.3151 | 0.324 | +0.0221 +/- 0.0102 | +0.0042 +/- 0.0175 | -0.0109 +/- 0.0042 |
| `ratio_cum_a` | 149 | +0.0871 | 0.658 | -0.1171 | +0.0567 | +0.3094 | 0.324 | +0.0221 +/- 0.0116 | +0.0042 +/- 0.0187 | -0.0109 +/- 0.0039 |
| `ratio_full_r05_a` | 149 | +0.0871 | 0.658 | -0.1171 | +0.0567 | +0.3094 | 0.324 | +0.0221 +/- 0.0116 | +0.0042 +/- 0.0187 | -0.0109 +/- 0.0039 |
| `ratio_level_60_a` | 149 | +0.0859 | 0.658 | -0.0796 | +0.0508 | +0.3097 | 0.319 | +0.0209 +/- 0.0120 | +0.0030 +/- 0.0189 | -0.0122 +/- 0.0043 |
| `ratio_chunk_25_b` | 149 | +0.0845 | 0.644 | -0.1128 | +0.0549 | +0.3162 | 0.314 | +0.0195 +/- 0.0098 | +0.0017 +/- 0.0144 | -0.0135 +/- 0.0064 |
| `hold_6` *~* | 149 | +0.0829 | 0.617 | -0.1683 | +0.0504 | +0.3269 | 0.308 | +0.0179 +/- 0.0132 | +0.0000 +/- 0.0000 | -0.0152 +/- 0.0187 |
| `ratio_two_b` | 149 | +0.0823 | 0.631 | -0.1355 | +0.0544 | +0.3163 | 0.306 | +0.0173 +/- 0.0103 | -0.0006 +/- 0.0175 | -0.0158 +/- 0.0062 |
| `ratio_prop_a` | 149 | +0.0812 | 0.658 | -0.1255 | +0.0504 | +0.3181 | 0.302 | +0.0162 +/- 0.0114 | -0.0017 +/- 0.0185 | -0.0168 +/- 0.0044 |
| `hold_4` *~* | 149 | +0.0804 | 0.611 | -0.1314 | +0.0449 | +0.3095 | 0.299 | +0.0154 +/- 0.0064 | -0.0025 +/- 0.0151 | -0.0176 +/- 0.0092 |
| `hold_5` | 149 | +0.0650 | 0.584 | -0.1346 | +0.0435 | +0.2966 | 0.241 | +0.0000 +/- 0.0000 | -0.0179 +/- 0.0132 | -0.0330 +/- 0.0119 |
| `oracle` | 149 | +0.2692 | 0.899 | +0.0010 | +0.1946 | +0.5246 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.0980; runner-up `flow` by +0.0022 +/- 0.0046 (t 0.49 clustered); **18 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_g_a` +0.0957 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0307 +/- 0.0130, vs hold_6 +0.0128 +/- 0.0129, vs flip -0.0023 +/- 0.0101, capture 0.356. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.001, vs flip 0.973.

#### lane W hot.3-5, 3 SOL at position 1  (n = 149)

_The same rows as the canonical cell above, re-priced at 3 SOL - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 149 | +0.0917 | 0.685 | -0.0628 | +0.0576 | +0.3263 | 0.364 | +0.0313 +/- 0.0113 | +0.0149 +/- 0.0175 | +0.0000 +/- 0.0000 |
| `flow` *~* | 149 | +0.0896 | 0.671 | -0.0641 | +0.0529 | +0.3038 | 0.356 | +0.0291 +/- 0.0098 | +0.0127 +/- 0.0163 | -0.0022 +/- 0.0043 |
| `ratio_level_50_b` *~* | 149 | +0.0894 | 0.678 | -0.0628 | +0.0532 | +0.3058 | 0.355 | +0.0290 +/- 0.0112 | +0.0126 +/- 0.0174 | -0.0023 +/- 0.0028 |
| `ratio_level_60_b` *~* | 149 | +0.0890 | 0.678 | -0.0628 | +0.0532 | +0.3058 | 0.354 | +0.0286 +/- 0.0113 | +0.0122 +/- 0.0175 | -0.0027 +/- 0.0024 |
| `ratio_full_b` *~* | 149 | +0.0887 | 0.678 | -0.0795 | +0.0557 | +0.3134 | 0.352 | +0.0283 +/- 0.0111 | +0.0119 +/- 0.0174 | -0.0030 +/- 0.0026 |
| `ratio_cum_b` *~* | 149 | +0.0887 | 0.678 | -0.0795 | +0.0557 | +0.3134 | 0.352 | +0.0283 +/- 0.0111 | +0.0119 +/- 0.0174 | -0.0030 +/- 0.0026 |
| `ratio_full_r05_b` *~* | 149 | +0.0887 | 0.678 | -0.0795 | +0.0557 | +0.3134 | 0.352 | +0.0283 +/- 0.0111 | +0.0119 +/- 0.0174 | -0.0030 +/- 0.0026 |
| `ratio_g_b` *~* | 149 | +0.0859 | 0.664 | -0.0641 | +0.0543 | +0.2943 | 0.341 | +0.0254 +/- 0.0099 | +0.0090 +/- 0.0164 | -0.0059 +/- 0.0034 |
| `ratio_g_a` *~* | 149 | +0.0848 | 0.651 | -0.0683 | +0.0543 | +0.2898 | 0.337 | +0.0244 +/- 0.0097 | +0.0080 +/- 0.0139 | -0.0069 +/- 0.0056 |
| `ratio_prop_b` | 149 | +0.0845 | 0.678 | -0.1000 | +0.0533 | +0.3122 | 0.336 | +0.0240 +/- 0.0109 | +0.0076 +/- 0.0173 | -0.0073 +/- 0.0033 |
| `ratio_hold6_b` *~* | 149 | +0.0844 | 0.638 | -0.0860 | +0.0625 | +0.2946 | 0.336 | +0.0240 +/- 0.0101 | +0.0076 +/- 0.0147 | -0.0073 +/- 0.0080 |
| `ratio_chunk_25_a` *~* | 149 | +0.0843 | 0.651 | -0.1267 | +0.0538 | +0.3005 | 0.335 | +0.0239 +/- 0.0129 | +0.0075 +/- 0.0114 | -0.0074 +/- 0.0119 |
| `ratio_chunk_50_b` | 149 | +0.0842 | 0.658 | -0.1003 | +0.0487 | +0.2949 | 0.335 | +0.0237 +/- 0.0104 | +0.0074 +/- 0.0169 | -0.0075 +/- 0.0035 |
| `ratio_level_50_a` | 149 | +0.0823 | 0.658 | -0.0752 | +0.0476 | +0.3038 | 0.327 | +0.0218 +/- 0.0113 | +0.0054 +/- 0.0177 | -0.0094 +/- 0.0045 |
| `ratio_hold6_a` *~* | 149 | +0.0822 | 0.651 | -0.1288 | +0.0606 | +0.2939 | 0.327 | +0.0217 +/- 0.0103 | +0.0053 +/- 0.0145 | -0.0096 +/- 0.0084 |
| `hold_8` *~* | 149 | +0.0819 | 0.597 | -0.1600 | +0.0386 | +0.3094 | 0.326 | +0.0215 +/- 0.0196 | +0.0051 +/- 0.0104 | -0.0098 +/- 0.0246 |
| `ratio_chunk_40_b` | 149 | +0.0818 | 0.658 | -0.1042 | +0.0518 | +0.2943 | 0.325 | +0.0214 +/- 0.0096 | +0.0050 +/- 0.0163 | -0.0099 +/- 0.0040 |
| `ratio_full_a` | 149 | +0.0814 | 0.658 | -0.1105 | +0.0532 | +0.2915 | 0.324 | +0.0210 +/- 0.0110 | +0.0046 +/- 0.0175 | -0.0103 +/- 0.0037 |
| `ratio_cum_a` | 149 | +0.0814 | 0.658 | -0.1105 | +0.0532 | +0.2915 | 0.324 | +0.0210 +/- 0.0110 | +0.0046 +/- 0.0175 | -0.0103 +/- 0.0037 |
| `ratio_full_r05_a` | 149 | +0.0814 | 0.658 | -0.1105 | +0.0532 | +0.2915 | 0.324 | +0.0210 +/- 0.0110 | +0.0046 +/- 0.0175 | -0.0103 +/- 0.0037 |
| `hold_6_lead` *~* | 149 | +0.0813 | 0.644 | -0.1550 | +0.0553 | +0.3040 | 0.323 | +0.0209 +/- 0.0122 | +0.0045 +/- 0.0045 | -0.0104 +/- 0.0159 |
| `ratio_two_a` *~* | 149 | +0.0811 | 0.624 | -0.1375 | +0.0455 | +0.3176 | 0.322 | +0.0206 +/- 0.0154 | +0.0042 +/- 0.0117 | -0.0107 +/- 0.0152 |
| `ratio_level_60_a` | 149 | +0.0803 | 0.658 | -0.0752 | +0.0494 | +0.2936 | 0.319 | +0.0198 +/- 0.0114 | +0.0034 +/- 0.0177 | -0.0115 +/- 0.0040 |
| `ratio_chunk_25_b` | 149 | +0.0794 | 0.651 | -0.1054 | +0.0532 | +0.2990 | 0.315 | +0.0189 +/- 0.0089 | +0.0025 +/- 0.0141 | -0.0124 +/- 0.0055 |
| `ratio_chunk_40_a` | 149 | +0.0790 | 0.664 | -0.1267 | +0.0517 | +0.2898 | 0.314 | +0.0186 +/- 0.0094 | +0.0022 +/- 0.0137 | -0.0127 +/- 0.0063 |
| `ratio_chunk_50_a` | 149 | +0.0773 | 0.651 | -0.1242 | +0.0487 | +0.2934 | 0.307 | +0.0168 +/- 0.0094 | +0.0004 +/- 0.0152 | -0.0145 +/- 0.0049 |
| `hold_6` *~* | 149 | +0.0768 | 0.617 | -0.1614 | +0.0470 | +0.3073 | 0.305 | +0.0164 +/- 0.0122 | +0.0000 +/- 0.0000 | -0.0149 +/- 0.0175 |
| `ratio_two_b` | 149 | +0.0768 | 0.631 | -0.1287 | +0.0529 | +0.2952 | 0.305 | +0.0164 +/- 0.0097 | -0.0000 +/- 0.0163 | -0.0149 +/- 0.0059 |
| `ratio_prop_a` | 149 | +0.0762 | 0.658 | -0.1190 | +0.0473 | +0.2987 | 0.303 | +0.0157 +/- 0.0109 | -0.0006 +/- 0.0174 | -0.0155 +/- 0.0043 |
| `hold_4` *~* | 149 | +0.0750 | 0.611 | -0.1260 | +0.0437 | +0.2939 | 0.298 | +0.0146 +/- 0.0061 | -0.0018 +/- 0.0140 | -0.0167 +/- 0.0087 |
| `hold_5` | 149 | +0.0605 | 0.584 | -0.1273 | +0.0410 | +0.2827 | 0.240 | +0.0000 +/- 0.0000 | -0.0164 +/- 0.0122 | -0.0313 +/- 0.0113 |
| `oracle` | 149 | +0.2517 | 0.899 | +0.0013 | +0.1836 | +0.4865 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.0917; runner-up `flow` by +0.0022 +/- 0.0043 (t 0.5 clustered); **16 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.0894 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0290 +/- 0.0112, vs hold_6 +0.0126 +/- 0.0174, vs flip -0.0023 +/- 0.0028, capture 0.355. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.002, vs flip 0.995.

Lane W `hot.3-5` at 1 SOL, position 1: the argmax is `flip` at +0.0980 per SOL over 149 rows, with 18 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_g_a` at +0.0957 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0307 +/- 0.0130, vs hold_6 +0.0128 +/- 0.0129, vs flip -0.0023 +/- 0.0101, and once the 24-way search is corrected for, family-wise p 0.001 against hold_5 and 0.973 against flip - it clears hold_5 but not flip at 5%. The fixed reference points are hold_5 +0.0650 (win 0.58), hold_6 +0.0829 and flip +0.0980 (win 0.68); the ceiling `oracle` is +0.2692, and the best ratio variant captures 0.356 of it against 0.364 for the best baseline (n/a where the policy's own mean is not positive).

### 2.hot.>=5

#### lane W hot.>=5, 1 SOL at position 1  (n = 30)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 30 | +0.0897 | 0.767 | -0.0248 | +0.0733 | +0.2152 | 0.537 | +0.0113 +/- 0.0113 | +0.0098 +/- 0.0122 | +0.0000 +/- 0.0000 |
| `hold_8` *~* | 30 | +0.0887 | 0.733 | -0.0433 | +0.0883 | +0.2560 | 0.531 | +0.0103 +/- 0.0156 | +0.0088 +/- 0.0113 | -0.0010 +/- 0.0177 |
| `hold_6_lead` *~* | 30 | +0.0868 | 0.767 | -0.0448 | +0.0925 | +0.2010 | 0.519 | +0.0084 +/- 0.0079 | +0.0069 +/- 0.0038 | -0.0029 +/- 0.0116 |
| `ratio_chunk_50_b` *~* | 30 | +0.0862 | 0.767 | -0.0242 | +0.0704 | +0.1773 | 0.516 | +0.0078 +/- 0.0109 | +0.0063 +/- 0.0123 | -0.0035 +/- 0.0039 |
| `ratio_full_b` *~* | 30 | +0.0861 | 0.800 | -0.0248 | +0.0687 | +0.1929 | 0.515 | +0.0077 +/- 0.0119 | +0.0062 +/- 0.0127 | -0.0036 +/- 0.0026 |
| `ratio_full_r05_b` *~* | 30 | +0.0861 | 0.800 | -0.0248 | +0.0687 | +0.1929 | 0.515 | +0.0077 +/- 0.0119 | +0.0062 +/- 0.0127 | -0.0036 +/- 0.0026 |
| `ratio_g_b` *~* | 30 | +0.0857 | 0.767 | -0.0248 | +0.0796 | +0.1767 | 0.513 | +0.0073 +/- 0.0105 | +0.0058 +/- 0.0113 | -0.0040 +/- 0.0028 |
| `ratio_g_a` *~* | 30 | +0.0851 | 0.733 | -0.0279 | +0.0908 | +0.1767 | 0.509 | +0.0067 +/- 0.0095 | +0.0052 +/- 0.0101 | -0.0046 +/- 0.0049 |
| `ratio_level_50_b` *~* | 30 | +0.0847 | 0.767 | -0.0279 | +0.0687 | +0.1929 | 0.507 | +0.0063 +/- 0.0118 | +0.0048 +/- 0.0124 | -0.0050 +/- 0.0049 |
| `ratio_level_60_b` *~* | 30 | +0.0847 | 0.767 | -0.0279 | +0.0687 | +0.1929 | 0.507 | +0.0063 +/- 0.0118 | +0.0048 +/- 0.0124 | -0.0050 +/- 0.0049 |
| `ratio_chunk_40_b` *~* | 30 | +0.0837 | 0.767 | -0.0297 | +0.0754 | +0.1767 | 0.501 | +0.0053 +/- 0.0101 | +0.0038 +/- 0.0113 | -0.0060 +/- 0.0037 |
| `ratio_prop_b` *~* | 30 | +0.0835 | 0.767 | -0.0282 | +0.0687 | +0.1897 | 0.500 | +0.0051 +/- 0.0118 | +0.0036 +/- 0.0120 | -0.0062 +/- 0.0041 |
| `ratio_cum_b` *~* | 30 | +0.0833 | 0.767 | -0.0279 | +0.0687 | +0.1929 | 0.498 | +0.0049 +/- 0.0122 | +0.0034 +/- 0.0131 | -0.0065 +/- 0.0044 |
| `ratio_two_a` *~* | 30 | +0.0821 | 0.733 | -0.0666 | +0.0687 | +0.2368 | 0.492 | +0.0038 +/- 0.0138 | +0.0023 +/- 0.0106 | -0.0076 +/- 0.0147 |
| `ratio_hold6_b` *~* | 30 | +0.0812 | 0.800 | -0.0248 | +0.0859 | +0.1655 | 0.486 | +0.0028 +/- 0.0111 | +0.0013 +/- 0.0108 | -0.0085 +/- 0.0058 |
| `ratio_chunk_25_b` *~* | 30 | +0.0809 | 0.733 | -0.0342 | +0.0797 | +0.1951 | 0.484 | +0.0025 +/- 0.0094 | +0.0010 +/- 0.0095 | -0.0088 +/- 0.0053 |
| `ratio_chunk_25_a` *~* | 30 | +0.0808 | 0.733 | -0.0475 | +0.0889 | +0.1974 | 0.483 | +0.0024 +/- 0.0079 | +0.0009 +/- 0.0070 | -0.0090 +/- 0.0093 |
| `hold_6` *~* | 30 | +0.0799 | 0.767 | -0.0448 | +0.0859 | +0.2010 | 0.478 | +0.0015 +/- 0.0072 | +0.0000 +/- 0.0000 | -0.0098 +/- 0.0122 |
| `hold_4` *~* | 30 | +0.0788 | 0.800 | -0.0224 | +0.0720 | +0.1787 | 0.472 | +0.0004 +/- 0.0071 | -0.0011 +/- 0.0099 | -0.0109 +/- 0.0089 |
| `ratio_chunk_40_a` *~* | 30 | +0.0787 | 0.733 | -0.0389 | +0.0908 | +0.1767 | 0.471 | +0.0003 +/- 0.0072 | -0.0012 +/- 0.0085 | -0.0110 +/- 0.0079 |
| `hold_5` *~* | 30 | +0.0784 | 0.767 | -0.0629 | +0.0829 | +0.2071 | 0.469 | +0.0000 +/- 0.0000 | -0.0015 +/- 0.0072 | -0.0113 +/- 0.0113 |
| `ratio_two_b` *~* | 30 | +0.0781 | 0.767 | -0.0304 | +0.0811 | +0.1655 | 0.467 | -0.0003 +/- 0.0129 | -0.0018 +/- 0.0125 | -0.0116 +/- 0.0070 |
| `ratio_full_a` *~* | 30 | +0.0770 | 0.767 | -0.0408 | +0.0811 | +0.1827 | 0.461 | -0.0014 +/- 0.0090 | -0.0029 +/- 0.0102 | -0.0127 +/- 0.0076 |
| `ratio_full_r05_a` *~* | 30 | +0.0770 | 0.767 | -0.0408 | +0.0811 | +0.1827 | 0.461 | -0.0014 +/- 0.0090 | -0.0029 +/- 0.0102 | -0.0127 +/- 0.0076 |
| `ratio_chunk_50_a` *~* | 30 | +0.0768 | 0.733 | -0.0294 | +0.0800 | +0.1773 | 0.460 | -0.0016 +/- 0.0078 | -0.0030 +/- 0.0100 | -0.0129 +/- 0.0079 |
| `ratio_level_50_a` *~* | 30 | +0.0756 | 0.733 | -0.0629 | +0.0811 | +0.1827 | 0.453 | -0.0028 +/- 0.0085 | -0.0043 +/- 0.0095 | -0.0141 +/- 0.0084 |
| `ratio_level_60_a` *~* | 30 | +0.0756 | 0.733 | -0.0629 | +0.0811 | +0.1827 | 0.453 | -0.0028 +/- 0.0085 | -0.0043 +/- 0.0095 | -0.0141 +/- 0.0084 |
| `ratio_prop_a` *~* | 30 | +0.0741 | 0.733 | -0.0396 | +0.0809 | +0.1792 | 0.443 | -0.0043 +/- 0.0084 | -0.0058 +/- 0.0090 | -0.0157 +/- 0.0080 |
| `ratio_cum_a` *~* | 30 | +0.0741 | 0.733 | -0.0629 | +0.0811 | +0.1827 | 0.444 | -0.0042 +/- 0.0092 | -0.0057 +/- 0.0105 | -0.0156 +/- 0.0081 |
| `ratio_hold6_a` | 30 | +0.0719 | 0.767 | -0.0448 | +0.0859 | +0.1655 | 0.430 | -0.0065 +/- 0.0084 | -0.0080 +/- 0.0081 | -0.0178 +/- 0.0086 |
| `flow` *~* | 30 | +0.0711 | 0.733 | -0.0403 | +0.0633 | +0.1915 | 0.425 | -0.0073 +/- 0.0130 | -0.0088 +/- 0.0137 | -0.0186 +/- 0.0097 |
| `oracle` | 30 | +0.1671 | 0.833 | -0.0140 | +0.1367 | +0.3790 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.0897; runner-up `hold_8` by +0.0010 +/- 0.0177 (t 0.06 clustered); **29 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_chunk_50_b` +0.0862 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0078 +/- 0.0109, vs hold_6 +0.0063 +/- 0.0123, vs flip -0.0035 +/- 0.0039, capture 0.516. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.528, vs flip 0.981.

#### lane W hot.>=5, 3 SOL at position 1  (n = 30)

_The same rows as the canonical cell above, re-priced at 3 SOL - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 30 | +0.0851 | 0.767 | -0.0235 | +0.0703 | +0.2016 | 0.536 | +0.0106 +/- 0.0107 | +0.0092 +/- 0.0116 | +0.0000 +/- 0.0000 |
| `hold_8` *~* | 30 | +0.0844 | 0.733 | -0.0412 | +0.0829 | +0.2452 | 0.532 | +0.0099 +/- 0.0148 | +0.0085 +/- 0.0107 | -0.0007 +/- 0.0167 |
| `ratio_chunk_50_b` *~* | 30 | +0.0828 | 0.767 | -0.0218 | +0.0667 | +0.1707 | 0.522 | +0.0083 +/- 0.0103 | +0.0069 +/- 0.0117 | -0.0023 +/- 0.0037 |
| `hold_6_lead` *~* | 30 | +0.0824 | 0.767 | -0.0428 | +0.0878 | +0.1917 | 0.519 | +0.0079 +/- 0.0076 | +0.0065 +/- 0.0036 | -0.0026 +/- 0.0110 |
| `ratio_full_b` *~* | 30 | +0.0816 | 0.800 | -0.0235 | +0.0650 | +0.1782 | 0.514 | +0.0071 +/- 0.0113 | +0.0057 +/- 0.0121 | -0.0034 +/- 0.0025 |
| `ratio_full_r05_b` *~* | 30 | +0.0816 | 0.800 | -0.0235 | +0.0650 | +0.1782 | 0.514 | +0.0071 +/- 0.0113 | +0.0057 +/- 0.0121 | -0.0034 +/- 0.0025 |
| `ratio_g_b` *~* | 30 | +0.0814 | 0.767 | -0.0235 | +0.0756 | +0.1644 | 0.513 | +0.0069 +/- 0.0099 | +0.0055 +/- 0.0107 | -0.0037 +/- 0.0027 |
| `ratio_level_50_b` *~* | 30 | +0.0803 | 0.767 | -0.0265 | +0.0650 | +0.1782 | 0.506 | +0.0058 +/- 0.0112 | +0.0044 +/- 0.0118 | -0.0047 +/- 0.0047 |
| `ratio_level_60_b` *~* | 30 | +0.0803 | 0.767 | -0.0265 | +0.0650 | +0.1782 | 0.506 | +0.0058 +/- 0.0112 | +0.0044 +/- 0.0118 | -0.0047 +/- 0.0047 |
| `ratio_prop_b` *~* | 30 | +0.0802 | 0.767 | -0.0255 | +0.0650 | +0.1758 | 0.505 | +0.0057 +/- 0.0112 | +0.0043 +/- 0.0113 | -0.0049 +/- 0.0039 |
| `ratio_g_a` *~* | 30 | +0.0798 | 0.733 | -0.0263 | +0.0866 | +0.1644 | 0.503 | +0.0053 +/- 0.0088 | +0.0039 +/- 0.0098 | -0.0053 +/- 0.0046 |
| `ratio_two_a` *~* | 30 | +0.0797 | 0.733 | -0.0637 | +0.0650 | +0.2250 | 0.503 | +0.0052 +/- 0.0131 | +0.0038 +/- 0.0103 | -0.0053 +/- 0.0139 |
| `ratio_chunk_40_b` *~* | 30 | +0.0795 | 0.767 | -0.0285 | +0.0713 | +0.1644 | 0.501 | +0.0050 +/- 0.0095 | +0.0036 +/- 0.0107 | -0.0055 +/- 0.0037 |
| `ratio_cum_b` *~* | 30 | +0.0789 | 0.767 | -0.0265 | +0.0650 | +0.1782 | 0.497 | +0.0044 +/- 0.0116 | +0.0030 +/- 0.0125 | -0.0062 +/- 0.0042 |
| `ratio_hold6_b` *~* | 30 | +0.0770 | 0.800 | -0.0235 | +0.0826 | +0.1604 | 0.485 | +0.0025 +/- 0.0106 | +0.0011 +/- 0.0102 | -0.0081 +/- 0.0055 |
| `hold_6` *~* | 30 | +0.0759 | 0.767 | -0.0428 | +0.0829 | +0.1917 | 0.478 | +0.0014 +/- 0.0069 | +0.0000 +/- 0.0000 | -0.0092 +/- 0.0116 |
| `ratio_two_b` *~* | 30 | +0.0758 | 0.767 | -0.0289 | +0.0767 | +0.1682 | 0.478 | +0.0013 +/- 0.0122 | -0.0001 +/- 0.0121 | -0.0093 +/- 0.0064 |
| `ratio_chunk_25_b` *~* | 30 | +0.0755 | 0.733 | -0.0298 | +0.0761 | +0.1782 | 0.476 | +0.0010 +/- 0.0083 | -0.0004 +/- 0.0088 | -0.0095 +/- 0.0051 |
| `hold_4` *~* | 30 | +0.0749 | 0.800 | -0.0213 | +0.0690 | +0.1685 | 0.472 | +0.0004 +/- 0.0068 | -0.0010 +/- 0.0095 | -0.0102 +/- 0.0084 |
| `hold_5` *~* | 30 | +0.0745 | 0.733 | -0.0602 | +0.0794 | +0.1960 | 0.469 | +0.0000 +/- 0.0000 | -0.0014 +/- 0.0069 | -0.0106 +/- 0.0107 |
| `ratio_chunk_50_a` *~* | 30 | +0.0740 | 0.733 | -0.0277 | +0.0767 | +0.1707 | 0.467 | -0.0005 +/- 0.0074 | -0.0019 +/- 0.0094 | -0.0110 +/- 0.0074 |
| `ratio_chunk_40_a` *~* | 30 | +0.0735 | 0.733 | -0.0358 | +0.0866 | +0.1644 | 0.463 | -0.0010 +/- 0.0065 | -0.0024 +/- 0.0082 | -0.0116 +/- 0.0075 |
| `ratio_chunk_25_a` *~* | 30 | +0.0731 | 0.733 | -0.0441 | +0.0835 | +0.1693 | 0.460 | -0.0014 +/- 0.0062 | -0.0028 +/- 0.0068 | -0.0120 +/- 0.0085 |
| `ratio_full_a` *~* | 30 | +0.0730 | 0.767 | -0.0388 | +0.0767 | +0.1756 | 0.460 | -0.0015 +/- 0.0086 | -0.0029 +/- 0.0098 | -0.0121 +/- 0.0071 |
| `ratio_full_r05_a` *~* | 30 | +0.0730 | 0.767 | -0.0388 | +0.0767 | +0.1756 | 0.460 | -0.0015 +/- 0.0086 | -0.0029 +/- 0.0098 | -0.0121 +/- 0.0071 |
| `ratio_level_50_a` *~* | 30 | +0.0717 | 0.733 | -0.0602 | +0.0767 | +0.1756 | 0.452 | -0.0028 +/- 0.0082 | -0.0042 +/- 0.0091 | -0.0134 +/- 0.0080 |
| `ratio_level_60_a` *~* | 30 | +0.0717 | 0.733 | -0.0602 | +0.0767 | +0.1756 | 0.452 | -0.0028 +/- 0.0082 | -0.0042 +/- 0.0091 | -0.0134 +/- 0.0080 |
| `ratio_prop_a` *~* | 30 | +0.0708 | 0.733 | -0.0408 | +0.0767 | +0.1728 | 0.446 | -0.0037 +/- 0.0081 | -0.0051 +/- 0.0085 | -0.0143 +/- 0.0076 |
| `ratio_cum_a` *~* | 30 | +0.0703 | 0.733 | -0.0602 | +0.0767 | +0.1756 | 0.443 | -0.0042 +/- 0.0088 | -0.0056 +/- 0.0100 | -0.0148 +/- 0.0076 |
| `ratio_hold6_a` | 30 | +0.0681 | 0.767 | -0.0428 | +0.0826 | +0.1604 | 0.429 | -0.0064 +/- 0.0081 | -0.0078 +/- 0.0077 | -0.0169 +/- 0.0081 |
| `flow` *~* | 30 | +0.0676 | 0.733 | -0.0382 | +0.0607 | +0.1766 | 0.426 | -0.0069 +/- 0.0123 | -0.0083 +/- 0.0130 | -0.0174 +/- 0.0091 |
| `oracle` | 30 | +0.1587 | 0.833 | -0.0135 | +0.1276 | +0.3615 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.0851; runner-up `hold_8` by +0.0007 +/- 0.0167 (t 0.04 clustered); **29 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_chunk_50_b` +0.0828 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0083 +/- 0.0103, vs hold_6 +0.0069 +/- 0.0117, vs flip -0.0023 +/- 0.0037, capture 0.522. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.485, vs flip 0.978.

Lane W `hot.>=5` at 1 SOL, position 1: the argmax is `flip` at +0.0897 per SOL over 30 rows, with 29 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_chunk_50_b` at +0.0862 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0078 +/- 0.0109, vs hold_6 +0.0063 +/- 0.0123, vs flip -0.0035 +/- 0.0039, and once the 24-way search is corrected for, family-wise p 0.528 against hold_5 and 0.981 against flip - it clears neither at 5%. The fixed reference points are hold_5 +0.0784 (win 0.77), hold_6 +0.0799 and flip +0.0897 (win 0.77); the ceiling `oracle` is +0.1671, and the best ratio variant captures 0.516 of it against 0.537 for the best baseline (n/a where the policy's own mean is not positive).

### 2.hot.all  (ROLLUP - the union of the size buckets, not extra evidence)

#### lane W hot.all, 1 SOL at position 1  (n = 551)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 551 | +0.1159 | 0.762 | -0.0272 | +0.0852 | +0.3348 | 0.471 | +0.0186 +/- 0.0058 | +0.0167 +/- 0.0074 | +0.0000 +/- 0.0000 |
| `ratio_level_50_b` *~* | 551 | +0.1136 | 0.744 | -0.0329 | +0.0851 | +0.3280 | 0.462 | +0.0163 +/- 0.0051 | +0.0144 +/- 0.0068 | -0.0023 +/- 0.0027 |
| `ratio_level_60_b` *~* | 551 | +0.1132 | 0.742 | -0.0316 | +0.0846 | +0.3280 | 0.461 | +0.0159 +/- 0.0051 | +0.0140 +/- 0.0069 | -0.0027 +/- 0.0026 |
| `ratio_full_b` *~* | 551 | +0.1128 | 0.746 | -0.0316 | +0.0846 | +0.3348 | 0.459 | +0.0155 +/- 0.0052 | +0.0135 +/- 0.0068 | -0.0032 +/- 0.0026 |
| `ratio_full_r05_b` *~* | 551 | +0.1128 | 0.746 | -0.0316 | +0.0846 | +0.3348 | 0.459 | +0.0155 +/- 0.0052 | +0.0135 +/- 0.0068 | -0.0032 +/- 0.0026 |
| `ratio_cum_b` *~* | 551 | +0.1127 | 0.746 | -0.0337 | +0.0851 | +0.3348 | 0.458 | +0.0154 +/- 0.0052 | +0.0134 +/- 0.0068 | -0.0032 +/- 0.0026 |
| `flow` *~* | 551 | +0.1120 | 0.737 | -0.0370 | +0.0824 | +0.3191 | 0.456 | +0.0147 +/- 0.0047 | +0.0128 +/- 0.0065 | -0.0039 +/- 0.0031 |
| `ratio_prop_b` *~* | 551 | +0.1109 | 0.753 | -0.0380 | +0.0854 | +0.3270 | 0.451 | +0.0136 +/- 0.0048 | +0.0116 +/- 0.0066 | -0.0050 +/- 0.0029 |
| `ratio_chunk_50_b` | 551 | +0.1093 | 0.741 | -0.0372 | +0.0790 | +0.3226 | 0.445 | +0.0120 +/- 0.0047 | +0.0100 +/- 0.0064 | -0.0066 +/- 0.0028 |
| `hold_8` *~* | 551 | +0.1087 | 0.690 | -0.1188 | +0.0773 | +0.3559 | 0.442 | +0.0114 +/- 0.0078 | +0.0094 +/- 0.0051 | -0.0072 +/- 0.0102 |
| `ratio_g_b` | 551 | +0.1085 | 0.728 | -0.0370 | +0.0774 | +0.3194 | 0.441 | +0.0112 +/- 0.0047 | +0.0092 +/- 0.0065 | -0.0074 +/- 0.0021 |
| `ratio_g_a` | 551 | +0.1080 | 0.706 | -0.0448 | +0.0763 | +0.3094 | 0.439 | +0.0107 +/- 0.0049 | +0.0087 +/- 0.0051 | -0.0080 +/- 0.0039 |
| `ratio_chunk_40_b` | 551 | +0.1077 | 0.739 | -0.0425 | +0.0774 | +0.3194 | 0.438 | +0.0104 +/- 0.0044 | +0.0085 +/- 0.0062 | -0.0082 +/- 0.0029 |
| `ratio_two_b` | 551 | +0.1072 | 0.735 | -0.0612 | +0.0785 | +0.3281 | 0.436 | +0.0099 +/- 0.0045 | +0.0079 +/- 0.0060 | -0.0087 +/- 0.0036 |
| `ratio_hold6_b` | 551 | +0.1065 | 0.722 | -0.0469 | +0.0716 | +0.3281 | 0.433 | +0.0092 +/- 0.0043 | +0.0073 +/- 0.0059 | -0.0094 +/- 0.0045 |
| `ratio_level_50_a` | 551 | +0.1058 | 0.730 | -0.0531 | +0.0775 | +0.3191 | 0.430 | +0.0085 +/- 0.0051 | +0.0065 +/- 0.0067 | -0.0102 +/- 0.0031 |
| `ratio_chunk_40_a` | 551 | +0.1057 | 0.731 | -0.0704 | +0.0815 | +0.3094 | 0.430 | +0.0084 +/- 0.0047 | +0.0064 +/- 0.0048 | -0.0102 +/- 0.0047 |
| `ratio_chunk_50_a` | 551 | +0.1057 | 0.730 | -0.0653 | +0.0782 | +0.3236 | 0.430 | +0.0084 +/- 0.0047 | +0.0064 +/- 0.0051 | -0.0102 +/- 0.0043 |
| `ratio_full_r05_a` | 551 | +0.1057 | 0.735 | -0.0650 | +0.0827 | +0.3160 | 0.430 | +0.0084 +/- 0.0051 | +0.0064 +/- 0.0067 | -0.0103 +/- 0.0031 |
| `ratio_full_a` | 551 | +0.1054 | 0.735 | -0.0650 | +0.0827 | +0.3160 | 0.429 | +0.0081 +/- 0.0051 | +0.0061 +/- 0.0067 | -0.0105 +/- 0.0031 |
| `ratio_cum_a` | 551 | +0.1054 | 0.735 | -0.0650 | +0.0839 | +0.3160 | 0.429 | +0.0081 +/- 0.0051 | +0.0062 +/- 0.0067 | -0.0105 +/- 0.0031 |
| `ratio_chunk_25_b` | 551 | +0.1051 | 0.730 | -0.0593 | +0.0764 | +0.3302 | 0.428 | +0.0078 +/- 0.0041 | +0.0059 +/- 0.0051 | -0.0108 +/- 0.0036 |
| `ratio_level_60_a` | 551 | +0.1049 | 0.728 | -0.0493 | +0.0775 | +0.3174 | 0.427 | +0.0076 +/- 0.0051 | +0.0057 +/- 0.0068 | -0.0110 +/- 0.0030 |
| `ratio_chunk_25_a` | 551 | +0.1048 | 0.713 | -0.0858 | +0.0792 | +0.3111 | 0.426 | +0.0075 +/- 0.0049 | +0.0055 +/- 0.0043 | -0.0111 +/- 0.0055 |
| `ratio_two_a` *~* | 551 | +0.1046 | 0.708 | -0.1015 | +0.0751 | +0.3446 | 0.425 | +0.0073 +/- 0.0060 | +0.0053 +/- 0.0048 | -0.0113 +/- 0.0068 |
| `ratio_hold6_a` | 551 | +0.1043 | 0.722 | -0.0698 | +0.0707 | +0.3441 | 0.424 | +0.0070 +/- 0.0043 | +0.0050 +/- 0.0053 | -0.0117 +/- 0.0048 |
| `ratio_prop_a` | 551 | +0.1037 | 0.730 | -0.0652 | +0.0837 | +0.3209 | 0.422 | +0.0064 +/- 0.0048 | +0.0044 +/- 0.0064 | -0.0123 +/- 0.0034 |
| `hold_4` | 551 | +0.1031 | 0.710 | -0.0815 | +0.0741 | +0.3281 | 0.419 | +0.0058 +/- 0.0032 | +0.0038 +/- 0.0056 | -0.0128 +/- 0.0051 |
| `hold_6_lead` | 551 | +0.1016 | 0.710 | -0.1052 | +0.0746 | +0.3450 | 0.413 | +0.0043 +/- 0.0046 | +0.0024 +/- 0.0015 | -0.0143 +/- 0.0069 |
| `hold_6` | 551 | +0.0993 | 0.701 | -0.1061 | +0.0705 | +0.3499 | 0.404 | +0.0020 +/- 0.0045 | +0.0000 +/- 0.0000 | -0.0167 +/- 0.0074 |
| `hold_5` | 551 | +0.0973 | 0.695 | -0.0843 | +0.0714 | +0.3298 | 0.396 | +0.0000 +/- 0.0000 | -0.0020 +/- 0.0045 | -0.0186 +/- 0.0058 |
| `oracle` | 551 | +0.2459 | 0.897 | -0.0018 | +0.1655 | +0.5231 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.1159; runner-up `ratio_level_50_b` by +0.0023 +/- 0.0027 (t 0.84 clustered); **9 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.1136 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0163 +/- 0.0051, vs hold_6 +0.0144 +/- 0.0068, vs flip -0.0023 +/- 0.0027, capture 0.462. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.001, vs flip 0.995.

#### lane W hot.all, 3 SOL at position 1  (n = 551)

_The same rows as the canonical cell above, re-priced at 3 SOL - not an independent cell._

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 551 | +0.1083 | 0.762 | -0.0258 | +0.0808 | +0.3077 | 0.473 | +0.0177 +/- 0.0055 | +0.0160 +/- 0.0069 | +0.0000 +/- 0.0000 |
| `ratio_level_50_b` *~* | 551 | +0.1061 | 0.744 | -0.0313 | +0.0796 | +0.3044 | 0.463 | +0.0154 +/- 0.0048 | +0.0137 +/- 0.0064 | -0.0022 +/- 0.0026 |
| `ratio_level_60_b` *~* | 551 | +0.1057 | 0.742 | -0.0298 | +0.0788 | +0.3044 | 0.462 | +0.0150 +/- 0.0048 | +0.0134 +/- 0.0064 | -0.0026 +/- 0.0025 |
| `ratio_full_b` *~* | 551 | +0.1053 | 0.746 | -0.0298 | +0.0801 | +0.3115 | 0.460 | +0.0146 +/- 0.0049 | +0.0129 +/- 0.0064 | -0.0030 +/- 0.0025 |
| `ratio_full_r05_b` *~* | 551 | +0.1053 | 0.746 | -0.0298 | +0.0801 | +0.3115 | 0.460 | +0.0146 +/- 0.0049 | +0.0129 +/- 0.0064 | -0.0030 +/- 0.0025 |
| `ratio_cum_b` *~* | 551 | +0.1052 | 0.746 | -0.0320 | +0.0808 | +0.3115 | 0.459 | +0.0145 +/- 0.0049 | +0.0129 +/- 0.0064 | -0.0031 +/- 0.0025 |
| `flow` *~* | 551 | +0.1045 | 0.737 | -0.0350 | +0.0767 | +0.3015 | 0.457 | +0.0139 +/- 0.0044 | +0.0122 +/- 0.0061 | -0.0037 +/- 0.0029 |
| `ratio_prop_b` *~* | 551 | +0.1043 | 0.755 | -0.0363 | +0.0826 | +0.3018 | 0.455 | +0.0136 +/- 0.0045 | +0.0119 +/- 0.0062 | -0.0040 +/- 0.0027 |
| `ratio_chunk_50_b` *~* | 551 | +0.1031 | 0.742 | -0.0334 | +0.0758 | +0.3041 | 0.450 | +0.0125 +/- 0.0044 | +0.0108 +/- 0.0060 | -0.0052 +/- 0.0026 |
| `ratio_g_b` | 551 | +0.1018 | 0.733 | -0.0352 | +0.0721 | +0.2991 | 0.445 | +0.0112 +/- 0.0044 | +0.0095 +/- 0.0061 | -0.0065 +/- 0.0020 |
| `ratio_chunk_40_b` | 551 | +0.1015 | 0.746 | -0.0405 | +0.0755 | +0.3008 | 0.443 | +0.0109 +/- 0.0041 | +0.0092 +/- 0.0058 | -0.0068 +/- 0.0027 |
| `hold_8` *~* | 551 | +0.1010 | 0.690 | -0.1120 | +0.0744 | +0.3363 | 0.441 | +0.0104 +/- 0.0073 | +0.0087 +/- 0.0047 | -0.0073 +/- 0.0095 |
| `ratio_two_b` | 551 | +0.1003 | 0.735 | -0.0585 | +0.0742 | +0.3031 | 0.438 | +0.0096 +/- 0.0042 | +0.0079 +/- 0.0056 | -0.0080 +/- 0.0034 |
| `ratio_g_a` | 551 | +0.1001 | 0.710 | -0.0413 | +0.0689 | +0.3008 | 0.437 | +0.0095 +/- 0.0041 | +0.0078 +/- 0.0052 | -0.0082 +/- 0.0030 |
| `ratio_chunk_25_a` *~* | 551 | +0.0995 | 0.722 | -0.0775 | +0.0762 | +0.2986 | 0.434 | +0.0088 +/- 0.0046 | +0.0071 +/- 0.0041 | -0.0088 +/- 0.0051 |
| `ratio_hold6_b` | 551 | +0.0994 | 0.722 | -0.0446 | +0.0676 | +0.3031 | 0.434 | +0.0087 +/- 0.0041 | +0.0071 +/- 0.0055 | -0.0089 +/- 0.0042 |
| `ratio_chunk_25_b` | 551 | +0.0993 | 0.741 | -0.0546 | +0.0737 | +0.3045 | 0.434 | +0.0087 +/- 0.0038 | +0.0070 +/- 0.0050 | -0.0090 +/- 0.0031 |
| `ratio_level_50_a` | 551 | +0.0987 | 0.730 | -0.0503 | +0.0737 | +0.3031 | 0.431 | +0.0081 +/- 0.0048 | +0.0064 +/- 0.0063 | -0.0096 +/- 0.0029 |
| `ratio_full_r05_a` | 551 | +0.0986 | 0.735 | -0.0617 | +0.0766 | +0.2928 | 0.430 | +0.0080 +/- 0.0048 | +0.0063 +/- 0.0063 | -0.0097 +/- 0.0029 |
| `ratio_cum_a` | 551 | +0.0984 | 0.735 | -0.0617 | +0.0768 | +0.2928 | 0.430 | +0.0078 +/- 0.0049 | +0.0061 +/- 0.0063 | -0.0099 +/- 0.0030 |
| `ratio_full_a` | 551 | +0.0983 | 0.735 | -0.0617 | +0.0766 | +0.2928 | 0.429 | +0.0077 +/- 0.0049 | +0.0060 +/- 0.0063 | -0.0099 +/- 0.0029 |
| `ratio_chunk_40_a` | 551 | +0.0981 | 0.733 | -0.0653 | +0.0762 | +0.3027 | 0.428 | +0.0074 +/- 0.0039 | +0.0058 +/- 0.0049 | -0.0102 +/- 0.0039 |
| `ratio_chunk_50_a` | 551 | +0.0980 | 0.731 | -0.0621 | +0.0720 | +0.3041 | 0.428 | +0.0073 +/- 0.0040 | +0.0056 +/- 0.0054 | -0.0103 +/- 0.0035 |
| `ratio_level_60_a` | 551 | +0.0979 | 0.728 | -0.0471 | +0.0737 | +0.3015 | 0.427 | +0.0073 +/- 0.0048 | +0.0056 +/- 0.0064 | -0.0104 +/- 0.0028 |
| `ratio_two_a` *~* | 551 | +0.0977 | 0.710 | -0.0968 | +0.0705 | +0.3181 | 0.426 | +0.0070 +/- 0.0055 | +0.0053 +/- 0.0045 | -0.0106 +/- 0.0063 |
| `ratio_prop_a` | 551 | +0.0972 | 0.731 | -0.0621 | +0.0765 | +0.3018 | 0.424 | +0.0066 +/- 0.0045 | +0.0049 +/- 0.0061 | -0.0111 +/- 0.0032 |
| `ratio_hold6_a` | 551 | +0.0972 | 0.722 | -0.0661 | +0.0660 | +0.3201 | 0.424 | +0.0066 +/- 0.0041 | +0.0049 +/- 0.0050 | -0.0111 +/- 0.0045 |
| `hold_4` | 551 | +0.0961 | 0.710 | -0.0768 | +0.0700 | +0.3056 | 0.419 | +0.0054 +/- 0.0031 | +0.0038 +/- 0.0053 | -0.0122 +/- 0.0048 |
| `hold_6_lead` | 551 | +0.0946 | 0.710 | -0.0999 | +0.0708 | +0.3251 | 0.413 | +0.0039 +/- 0.0043 | +0.0023 +/- 0.0014 | -0.0137 +/- 0.0065 |
| `hold_6` | 551 | +0.0923 | 0.701 | -0.1015 | +0.0656 | +0.3251 | 0.403 | +0.0017 +/- 0.0042 | +0.0000 +/- 0.0000 | -0.0160 +/- 0.0069 |
| `hold_5` | 551 | +0.0906 | 0.693 | -0.0796 | +0.0662 | +0.3126 | 0.396 | +0.0000 +/- 0.0000 | -0.0017 +/- 0.0042 | -0.0177 +/- 0.0055 |
| `oracle` | 551 | +0.2290 | 0.897 | -0.0013 | +0.1584 | +0.4847 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.1083; runner-up `ratio_level_50_b` by +0.0022 +/- 0.0026 (t 0.87 clustered); **11 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.1061 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0154 +/- 0.0048, vs hold_6 +0.0137 +/- 0.0064, vs flip -0.0022 +/- 0.0026, capture 0.463. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 0.001, vs flip 0.996.

Lane W `hot.all` at 1 SOL, position 1: the argmax is `flip` at +0.1159 per SOL over 551 rows, with 9 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_level_50_b` at +0.1136 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0163 +/- 0.0051, vs hold_6 +0.0144 +/- 0.0068, vs flip -0.0023 +/- 0.0027, and once the 24-way search is corrected for, family-wise p 0.001 against hold_5 and 0.995 against flip - it clears hold_5 but not flip at 5%. The fixed reference points are hold_5 +0.0973 (win 0.70), hold_6 +0.0993 and flip +0.1159 (win 0.76); the ceiling `oracle` is +0.2459, and the best ratio variant captures 0.462 of it against 0.471 for the best baseline (n/a where the policy's own mean is not positive).

## 3. The two best cells of each lane, split by the flow behind the fill (G)

Best lane C cells by the argmax's mean at 1 SOL / position 1: `good`, `unknown`. Best lane W cells: `hot.2-3`, `hot.3-5`. G is the net non-affiliated SOL that landed behind our fill inside the fill slot. These sub-cells are descriptive: they are cut out of cells already reported above, they carry no family-wise test, and their argmaxes are searched twice over.

### 3.C.good

#### lane C good, 1 SOL position 1, G <0.5  (n = 690)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_level_60_a` **<-** | 690 | +0.0082 | 0.386 | -0.1332 | -0.0213 | +0.1906 | 0.061 | +0.0016 +/- 0.0039 | +0.0044 +/- 0.0035 | +0.0028 +/- 0.0072 |
| `ratio_hold6_b` *~* | 690 | +0.0078 | 0.320 | -0.0268 | -0.0151 | +0.1352 | 0.059 | +0.0013 +/- 0.0039 | +0.0040 +/- 0.0048 | +0.0025 +/- 0.0047 |
| `ratio_level_50_a` *~* | 690 | +0.0076 | 0.386 | -0.1409 | -0.0214 | +0.1901 | 0.057 | +0.0010 +/- 0.0039 | +0.0038 +/- 0.0035 | +0.0022 +/- 0.0072 |
| `ratio_hold6_a` *~* | 690 | +0.0069 | 0.377 | -0.1393 | -0.0221 | +0.1911 | 0.051 | +0.0003 +/- 0.0025 | +0.0031 +/- 0.0021 | +0.0015 +/- 0.0070 |
| `hold_5` *~* | 690 | +0.0066 | 0.386 | -0.1135 | -0.0203 | +0.1727 | 0.049 | +0.0000 +/- 0.0000 | +0.0027 +/- 0.0030 | +0.0012 +/- 0.0064 |
| `ratio_prop_a` | 690 | +0.0065 | 0.386 | -0.1409 | -0.0214 | +0.1894 | 0.049 | -0.0000 +/- 0.0038 | +0.0027 +/- 0.0035 | +0.0012 +/- 0.0070 |
| `ratio_cum_a` *~* | 690 | +0.0061 | 0.386 | -0.1409 | -0.0214 | +0.1973 | 0.045 | -0.0005 +/- 0.0038 | +0.0023 +/- 0.0038 | +0.0008 +/- 0.0067 |
| `ratio_full_a` *~* | 690 | +0.0059 | 0.386 | -0.1409 | -0.0214 | +0.1949 | 0.044 | -0.0007 +/- 0.0038 | +0.0021 +/- 0.0038 | +0.0006 +/- 0.0067 |
| `ratio_full_r05_a` *~* | 690 | +0.0057 | 0.386 | -0.1409 | -0.0214 | +0.1949 | 0.043 | -0.0008 +/- 0.0038 | +0.0019 +/- 0.0038 | +0.0004 +/- 0.0067 |
| `flip` *~* | 690 | +0.0053 | 0.296 | -0.0268 | -0.0123 | +0.0701 | 0.040 | -0.0012 +/- 0.0064 | +0.0015 +/- 0.0072 | +0.0000 +/- 0.0000 |
| `ratio_g_a` *~* | 690 | +0.0053 | 0.296 | -0.0268 | -0.0123 | +0.0701 | 0.040 | -0.0012 +/- 0.0064 | +0.0015 +/- 0.0072 | +0.0000 +/- 0.0000 |
| `ratio_g_b` *~* | 690 | +0.0053 | 0.296 | -0.0268 | -0.0123 | +0.0701 | 0.040 | -0.0012 +/- 0.0064 | +0.0015 +/- 0.0072 | +0.0000 +/- 0.0000 |
| `ratio_two_b` *~* | 690 | +0.0050 | 0.329 | -0.0465 | -0.0138 | +0.1369 | 0.037 | -0.0016 +/- 0.0039 | +0.0012 +/- 0.0048 | -0.0004 +/- 0.0046 |
| `hold_6_lead` *~* | 690 | +0.0039 | 0.371 | -0.1469 | -0.0243 | +0.1781 | 0.029 | -0.0026 +/- 0.0030 | +0.0001 +/- 0.0017 | -0.0014 +/- 0.0073 |
| `hold_6` *~* | 690 | +0.0038 | 0.378 | -0.1555 | -0.0233 | +0.1883 | 0.029 | -0.0027 +/- 0.0030 | +0.0000 +/- 0.0000 | -0.0015 +/- 0.0072 |
| `hold_4` *~* | 690 | +0.0036 | 0.352 | -0.0946 | -0.0209 | +0.1536 | 0.027 | -0.0030 +/- 0.0021 | -0.0002 +/- 0.0036 | -0.0018 +/- 0.0060 |
| `ratio_chunk_40_b` *~* | 690 | +0.0036 | 0.341 | -0.0515 | -0.0144 | +0.1158 | 0.027 | -0.0030 +/- 0.0038 | -0.0002 +/- 0.0048 | -0.0017 +/- 0.0038 |
| `ratio_chunk_50_a` | 690 | +0.0036 | 0.384 | -0.1467 | -0.0237 | +0.1887 | 0.027 | -0.0030 +/- 0.0043 | -0.0002 +/- 0.0037 | -0.0018 +/- 0.0074 |
| `hold_8` *~* | 690 | +0.0030 | 0.388 | -0.1895 | -0.0216 | +0.1922 | 0.022 | -0.0036 +/- 0.0036 | -0.0008 +/- 0.0032 | -0.0023 +/- 0.0073 |
| `ratio_chunk_50_b` *~* | 690 | +0.0029 | 0.323 | -0.0295 | -0.0141 | +0.1106 | 0.021 | -0.0037 +/- 0.0045 | -0.0010 +/- 0.0054 | -0.0025 +/- 0.0037 |
| `ratio_chunk_25_b` *~* | 690 | +0.0028 | 0.341 | -0.0857 | -0.0192 | +0.1287 | 0.021 | -0.0037 +/- 0.0029 | -0.0010 +/- 0.0038 | -0.0025 +/- 0.0045 |
| `flow` *~* | 690 | +0.0027 | 0.303 | -0.0268 | -0.0134 | +0.0924 | 0.020 | -0.0038 +/- 0.0054 | -0.0011 +/- 0.0061 | -0.0026 +/- 0.0032 |
| `ratio_cum_b` *~* | 690 | +0.0027 | 0.303 | -0.0268 | -0.0134 | +0.0896 | 0.020 | -0.0039 +/- 0.0054 | -0.0011 +/- 0.0061 | -0.0026 +/- 0.0031 |
| `ratio_level_60_b` *~* | 690 | +0.0026 | 0.304 | -0.0268 | -0.0132 | +0.0896 | 0.019 | -0.0040 +/- 0.0054 | -0.0012 +/- 0.0061 | -0.0028 +/- 0.0031 |
| `ratio_full_b` *~* | 690 | +0.0025 | 0.303 | -0.0268 | -0.0134 | +0.0896 | 0.019 | -0.0041 +/- 0.0054 | -0.0013 +/- 0.0061 | -0.0028 +/- 0.0031 |
| `ratio_level_50_b` *~* | 690 | +0.0025 | 0.304 | -0.0268 | -0.0132 | +0.0896 | 0.018 | -0.0041 +/- 0.0054 | -0.0014 +/- 0.0061 | -0.0029 +/- 0.0031 |
| `ratio_full_r05_b` *~* | 690 | +0.0025 | 0.303 | -0.0268 | -0.0134 | +0.0896 | 0.019 | -0.0041 +/- 0.0054 | -0.0013 +/- 0.0061 | -0.0028 +/- 0.0031 |
| `ratio_chunk_40_a` | 690 | +0.0022 | 0.381 | -0.1467 | -0.0240 | +0.1853 | 0.016 | -0.0044 +/- 0.0045 | -0.0016 +/- 0.0039 | -0.0032 +/- 0.0076 |
| `ratio_prop_b` *~* | 690 | +0.0021 | 0.332 | -0.0656 | -0.0106 | +0.1118 | 0.016 | -0.0045 +/- 0.0047 | -0.0017 +/- 0.0054 | -0.0033 +/- 0.0043 |
| `ratio_chunk_25_a` | 690 | -0.0001 | 0.372 | -0.1524 | -0.0257 | +0.1811 | n/a | -0.0067 +/- 0.0049 | -0.0039 +/- 0.0041 | -0.0055 +/- 0.0078 |
| `ratio_two_a` | 690 | -0.0019 | 0.365 | -0.1672 | -0.0265 | +0.1714 | n/a | -0.0084 +/- 0.0055 | -0.0057 +/- 0.0046 | -0.0072 +/- 0.0083 |
| `oracle` | 690 | +0.1339 | 0.612 | -0.0268 | +0.0346 | +0.4143 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_level_60_a` +0.0082; runner-up `ratio_hold6_b` by +0.0003 +/- 0.0052 (t 0.07 clustered); **25 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_60_a` +0.0082 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0016 +/- 0.0039, vs hold_6 +0.0044 +/- 0.0035, vs flip +0.0028 +/- 0.0072, capture 0.061. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

#### lane C good, 1 SOL position 1, G 0.5-1  (n = 114)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_5` **<-** | 114 | +0.0238 | 0.640 | -0.1214 | +0.0131 | +0.2196 | 0.130 | +0.0000 +/- 0.0000 | +0.0010 +/- 0.0052 | +0.0091 +/- 0.0133 |
| `ratio_full_a` *~* | 114 | +0.0229 | 0.535 | -0.1462 | +0.0053 | +0.2445 | 0.124 | -0.0010 +/- 0.0095 | +0.0000 +/- 0.0116 | +0.0081 +/- 0.0131 |
| `ratio_cum_a` *~* | 114 | +0.0229 | 0.535 | -0.1462 | +0.0053 | +0.2445 | 0.124 | -0.0010 +/- 0.0095 | +0.0000 +/- 0.0116 | +0.0081 +/- 0.0131 |
| `ratio_full_r05_a` *~* | 114 | +0.0229 | 0.535 | -0.1462 | +0.0053 | +0.2445 | 0.124 | -0.0010 +/- 0.0095 | +0.0000 +/- 0.0116 | +0.0081 +/- 0.0131 |
| `hold_6` *~* | 114 | +0.0228 | 0.597 | -0.1182 | +0.0100 | +0.2193 | 0.124 | -0.0010 +/- 0.0052 | +0.0000 +/- 0.0000 | +0.0080 +/- 0.0148 |
| `ratio_prop_a` *~* | 114 | +0.0200 | 0.526 | -0.1462 | +0.0048 | +0.2486 | 0.109 | -0.0039 +/- 0.0091 | -0.0028 +/- 0.0113 | +0.0052 +/- 0.0125 |
| `ratio_level_50_a` *~* | 114 | +0.0198 | 0.535 | -0.1462 | +0.0046 | +0.2445 | 0.108 | -0.0040 +/- 0.0093 | -0.0030 +/- 0.0115 | +0.0050 +/- 0.0122 |
| `ratio_chunk_50_a` *~* | 114 | +0.0191 | 0.535 | -0.1527 | +0.0083 | +0.2239 | 0.104 | -0.0047 +/- 0.0103 | -0.0037 +/- 0.0119 | +0.0043 +/- 0.0128 |
| `ratio_level_60_a` *~* | 114 | +0.0178 | 0.544 | -0.1462 | +0.0046 | +0.2203 | 0.097 | -0.0060 +/- 0.0094 | -0.0050 +/- 0.0117 | +0.0030 +/- 0.0119 |
| `hold_4` *~* | 114 | +0.0174 | 0.649 | -0.1178 | +0.0106 | +0.1694 | 0.095 | -0.0065 +/- 0.0092 | -0.0054 +/- 0.0120 | +0.0026 +/- 0.0130 |
| `flow` *~* | 114 | +0.0171 | 0.833 | -0.0014 | +0.0144 | +0.0484 | 0.093 | -0.0067 +/- 0.0123 | -0.0057 +/- 0.0141 | +0.0023 +/- 0.0044 |
| `ratio_chunk_40_a` *~* | 114 | +0.0168 | 0.517 | -0.1559 | +0.0059 | +0.2498 | 0.091 | -0.0070 +/- 0.0109 | -0.0060 +/- 0.0123 | +0.0020 +/- 0.0128 |
| `ratio_level_50_b` *~* | 114 | +0.0168 | 0.833 | -0.0014 | +0.0144 | +0.0484 | 0.091 | -0.0071 +/- 0.0123 | -0.0060 +/- 0.0142 | +0.0020 +/- 0.0039 |
| `ratio_level_60_b` *~* | 114 | +0.0168 | 0.833 | -0.0014 | +0.0144 | +0.0484 | 0.091 | -0.0071 +/- 0.0123 | -0.0060 +/- 0.0142 | +0.0020 +/- 0.0039 |
| `ratio_hold6_a` *~* | 114 | +0.0161 | 0.605 | -0.1368 | +0.0100 | +0.1822 | 0.088 | -0.0077 +/- 0.0057 | -0.0067 +/- 0.0089 | +0.0013 +/- 0.0114 |
| `ratio_prop_b` *~* | 114 | +0.0156 | 0.833 | -0.0024 | +0.0133 | +0.0474 | 0.085 | -0.0083 +/- 0.0123 | -0.0073 +/- 0.0142 | +0.0008 +/- 0.0038 |
| `ratio_full_b` *~* | 114 | +0.0153 | 0.833 | -0.0014 | +0.0143 | +0.0451 | 0.083 | -0.0085 +/- 0.0125 | -0.0075 +/- 0.0144 | +0.0005 +/- 0.0034 |
| `ratio_cum_b` *~* | 114 | +0.0153 | 0.833 | -0.0014 | +0.0143 | +0.0451 | 0.083 | -0.0085 +/- 0.0125 | -0.0075 +/- 0.0144 | +0.0005 +/- 0.0034 |
| `ratio_full_r05_b` *~* | 114 | +0.0153 | 0.833 | -0.0014 | +0.0143 | +0.0451 | 0.083 | -0.0085 +/- 0.0125 | -0.0075 +/- 0.0144 | +0.0005 +/- 0.0034 |
| `flip` *~* | 114 | +0.0148 | 0.860 | -0.0007 | +0.0142 | +0.0332 | 0.080 | -0.0091 +/- 0.0133 | -0.0080 +/- 0.0148 | +0.0000 +/- 0.0000 |
| `ratio_g_a` *~* | 114 | +0.0148 | 0.860 | -0.0007 | +0.0142 | +0.0332 | 0.080 | -0.0091 +/- 0.0133 | -0.0080 +/- 0.0148 | +0.0000 +/- 0.0000 |
| `ratio_g_b` *~* | 114 | +0.0148 | 0.860 | -0.0007 | +0.0142 | +0.0332 | 0.080 | -0.0091 +/- 0.0133 | -0.0080 +/- 0.0148 | +0.0000 +/- 0.0000 |
| `ratio_chunk_25_a` *~* | 114 | +0.0145 | 0.509 | -0.1559 | +0.0025 | +0.2546 | 0.079 | -0.0094 +/- 0.0119 | -0.0084 +/- 0.0130 | -0.0003 +/- 0.0131 |
| `hold_8` *~* | 114 | +0.0139 | 0.482 | -0.1451 | -0.0009 | +0.2516 | 0.075 | -0.0100 +/- 0.0094 | -0.0090 +/- 0.0073 | -0.0009 +/- 0.0155 |
| `hold_6_lead` *~* | 114 | +0.0126 | 0.597 | -0.1405 | +0.0100 | +0.1822 | 0.069 | -0.0112 +/- 0.0060 | -0.0102 +/- 0.0087 | -0.0021 +/- 0.0115 |
| `ratio_two_a` *~* | 114 | +0.0106 | 0.474 | -0.1600 | -0.0039 | +0.2663 | 0.058 | -0.0132 +/- 0.0144 | -0.0122 +/- 0.0153 | -0.0042 +/- 0.0148 |
| `ratio_chunk_50_b` *~* | 114 | +0.0104 | 0.781 | -0.0111 | +0.0118 | +0.0469 | 0.057 | -0.0134 +/- 0.0125 | -0.0124 +/- 0.0144 | -0.0044 +/- 0.0039 |
| `ratio_chunk_40_b` *~* | 114 | +0.0085 | 0.737 | -0.0373 | +0.0123 | +0.0574 | 0.046 | -0.0153 +/- 0.0115 | -0.0143 +/- 0.0136 | -0.0063 +/- 0.0043 |
| `ratio_hold6_b` *~* | 114 | +0.0080 | 0.754 | -0.0278 | +0.0143 | +0.0489 | 0.044 | -0.0158 +/- 0.0128 | -0.0148 +/- 0.0148 | -0.0068 +/- 0.0056 |
| `ratio_two_b` *~* | 114 | +0.0077 | 0.754 | -0.0278 | +0.0143 | +0.0489 | 0.042 | -0.0161 +/- 0.0128 | -0.0151 +/- 0.0148 | -0.0071 +/- 0.0055 |
| `ratio_chunk_25_b` *~* | 114 | +0.0059 | 0.711 | -0.0685 | +0.0079 | +0.0928 | 0.032 | -0.0179 +/- 0.0094 | -0.0169 +/- 0.0118 | -0.0089 +/- 0.0063 |
| `oracle` | 114 | +0.1840 | 0.956 | +0.0052 | +0.0554 | +0.4339 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_5` +0.0238; runner-up `ratio_full_a` by +0.0010 +/- 0.0095 (t 0.1 clustered); **30 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_a` +0.0229 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0010 +/- 0.0095, vs hold_6 +0.0000 +/- 0.0116, vs flip +0.0081 +/- 0.0131, capture 0.124. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

#### lane C good, 1 SOL position 1, G >=1  (n = 323)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_4` **<-** | 323 | +0.1367 | 0.845 | -0.0268 | +0.0939 | +0.3692 | 0.413 | +0.0022 +/- 0.0063 | +0.0120 +/- 0.0089 | +0.0159 +/- 0.0138 |
| `hold_5` *~* | 323 | +0.1345 | 0.796 | -0.0410 | +0.0858 | +0.4341 | 0.406 | +0.0000 +/- 0.0000 | +0.0098 +/- 0.0053 | +0.0137 +/- 0.0121 |
| `hold_6_lead` *~* | 323 | +0.1253 | 0.755 | -0.0698 | +0.0742 | +0.4129 | 0.379 | -0.0092 +/- 0.0058 | +0.0006 +/- 0.0036 | +0.0045 +/- 0.0108 |
| `hold_6` *~* | 323 | +0.1247 | 0.749 | -0.0799 | +0.0742 | +0.4135 | 0.377 | -0.0098 +/- 0.0053 | +0.0000 +/- 0.0000 | +0.0039 +/- 0.0109 |
| `ratio_full_b` *~* | 323 | +0.1221 | 0.947 | +0.0308 | +0.0936 | +0.2596 | 0.369 | -0.0124 +/- 0.0101 | -0.0027 +/- 0.0091 | +0.0012 +/- 0.0052 |
| `ratio_cum_b` *~* | 323 | +0.1221 | 0.947 | +0.0308 | +0.0936 | +0.2596 | 0.369 | -0.0124 +/- 0.0101 | -0.0027 +/- 0.0091 | +0.0012 +/- 0.0052 |
| `ratio_full_r05_b` *~* | 323 | +0.1221 | 0.947 | +0.0308 | +0.0936 | +0.2596 | 0.369 | -0.0124 +/- 0.0101 | -0.0027 +/- 0.0091 | +0.0012 +/- 0.0052 |
| `ratio_hold6_b` *~* | 323 | +0.1209 | 0.916 | +0.0062 | +0.0858 | +0.3071 | 0.365 | -0.0136 +/- 0.0094 | -0.0038 +/- 0.0085 | +0.0001 +/- 0.0078 |
| `flip` *~* | 323 | +0.1208 | 0.972 | +0.0338 | +0.1000 | +0.2605 | 0.365 | -0.0137 +/- 0.0121 | -0.0039 +/- 0.0109 | +0.0000 +/- 0.0000 |
| `ratio_hold6_a` *~* | 323 | +0.1206 | 0.796 | -0.0445 | +0.0740 | +0.3707 | 0.364 | -0.0139 +/- 0.0060 | -0.0041 +/- 0.0059 | -0.0002 +/- 0.0097 |
| `ratio_level_50_b` *~* | 323 | +0.1199 | 0.947 | +0.0308 | +0.0909 | +0.2570 | 0.362 | -0.0146 +/- 0.0103 | -0.0048 +/- 0.0092 | -0.0009 +/- 0.0052 |
| `ratio_level_60_b` *~* | 323 | +0.1199 | 0.947 | +0.0308 | +0.0909 | +0.2570 | 0.362 | -0.0146 +/- 0.0103 | -0.0049 +/- 0.0092 | -0.0009 +/- 0.0052 |
| `flow` *~* | 323 | +0.1194 | 0.947 | +0.0298 | +0.0909 | +0.2570 | 0.361 | -0.0151 +/- 0.0103 | -0.0053 +/- 0.0092 | -0.0014 +/- 0.0051 |
| `ratio_chunk_40_b` *~* | 323 | +0.1189 | 0.923 | +0.0180 | +0.0904 | +0.2771 | 0.359 | -0.0156 +/- 0.0086 | -0.0058 +/- 0.0080 | -0.0019 +/- 0.0062 |
| `ratio_two_b` *~* | 323 | +0.1189 | 0.910 | +0.0051 | +0.0858 | +0.2802 | 0.359 | -0.0156 +/- 0.0099 | -0.0058 +/- 0.0088 | -0.0019 +/- 0.0076 |
| `ratio_g_b` *~* | 323 | +0.1189 | 0.923 | +0.0180 | +0.0904 | +0.2771 | 0.359 | -0.0156 +/- 0.0086 | -0.0058 +/- 0.0080 | -0.0019 +/- 0.0062 |
| `ratio_prop_b` *~* | 323 | +0.1186 | 0.947 | +0.0280 | +0.0899 | +0.2572 | 0.358 | -0.0159 +/- 0.0101 | -0.0061 +/- 0.0092 | -0.0022 +/- 0.0052 |
| `ratio_chunk_50_b` *~* | 323 | +0.1183 | 0.938 | +0.0250 | +0.0873 | +0.2685 | 0.357 | -0.0162 +/- 0.0096 | -0.0065 +/- 0.0088 | -0.0025 +/- 0.0057 |
| `hold_8` *~* | 323 | +0.1182 | 0.675 | -0.1267 | +0.0635 | +0.4366 | 0.357 | -0.0163 +/- 0.0098 | -0.0065 +/- 0.0069 | -0.0026 +/- 0.0116 |
| `ratio_chunk_25_b` | 323 | +0.1182 | 0.892 | -0.0051 | +0.0884 | +0.2817 | 0.357 | -0.0163 +/- 0.0069 | -0.0065 +/- 0.0068 | -0.0026 +/- 0.0076 |
| `ratio_level_50_a` | 323 | +0.1154 | 0.817 | -0.0469 | +0.0698 | +0.3074 | 0.349 | -0.0191 +/- 0.0072 | -0.0094 +/- 0.0074 | -0.0055 +/- 0.0095 |
| `ratio_full_a` | 323 | +0.1146 | 0.820 | -0.0445 | +0.0794 | +0.3023 | 0.346 | -0.0199 +/- 0.0083 | -0.0102 +/- 0.0080 | -0.0063 +/- 0.0092 |
| `ratio_prop_a` | 323 | +0.1145 | 0.811 | -0.0469 | +0.0742 | +0.3085 | 0.346 | -0.0200 +/- 0.0071 | -0.0102 +/- 0.0070 | -0.0063 +/- 0.0093 |
| `ratio_full_r05_a` | 323 | +0.1144 | 0.820 | -0.0445 | +0.0794 | +0.3023 | 0.346 | -0.0201 +/- 0.0082 | -0.0104 +/- 0.0080 | -0.0065 +/- 0.0092 |
| `ratio_cum_a` | 323 | +0.1143 | 0.820 | -0.0445 | +0.0794 | +0.2997 | 0.345 | -0.0201 +/- 0.0082 | -0.0104 +/- 0.0080 | -0.0065 +/- 0.0092 |
| `ratio_level_60_a` | 323 | +0.1128 | 0.817 | -0.0469 | +0.0722 | +0.3033 | 0.341 | -0.0217 +/- 0.0072 | -0.0119 +/- 0.0074 | -0.0080 +/- 0.0092 |
| `ratio_two_a` | 323 | +0.1115 | 0.684 | -0.0884 | +0.0630 | +0.3735 | 0.337 | -0.0230 +/- 0.0092 | -0.0132 +/- 0.0076 | -0.0093 +/- 0.0109 |
| `ratio_chunk_50_a` | 323 | +0.1106 | 0.783 | -0.0637 | +0.0758 | +0.3217 | 0.334 | -0.0239 +/- 0.0076 | -0.0141 +/- 0.0070 | -0.0102 +/- 0.0090 |
| `ratio_chunk_40_a` | 323 | +0.1091 | 0.758 | -0.0662 | +0.0711 | +0.3347 | 0.330 | -0.0254 +/- 0.0076 | -0.0156 +/- 0.0068 | -0.0117 +/- 0.0090 |
| `ratio_g_a` | 323 | +0.1091 | 0.758 | -0.0662 | +0.0711 | +0.3347 | 0.330 | -0.0254 +/- 0.0076 | -0.0156 +/- 0.0068 | -0.0117 +/- 0.0090 |
| `ratio_chunk_25_a` | 323 | +0.1079 | 0.734 | -0.0699 | +0.0704 | +0.3452 | 0.326 | -0.0266 +/- 0.0083 | -0.0169 +/- 0.0070 | -0.0129 +/- 0.0092 |
| `oracle` | 323 | +0.3310 | 0.991 | +0.0573 | +0.2338 | +0.6966 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_4` +0.1367; runner-up `hold_5` by +0.0022 +/- 0.0063 (t 0.36 clustered); **18 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_b` +0.1221 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 -0.0124 +/- 0.0101, vs hold_6 -0.0027 +/- 0.0091, vs flip +0.0012 +/- 0.0052, capture 0.369. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

Lane C `good`, G >= 1 SOL: the argmax is `hold_4` at +0.1367 per SOL over 323 rows, with 18 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_full_b` at +0.1221 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 -0.0124 +/- 0.0101, vs hold_6 -0.0027 +/- 0.0091, vs flip +0.0012 +/- 0.0052, and once the 24-way search is corrected for, family-wise p - against hold_5 and - against flip - it clears neither at 5%. The fixed reference points are hold_5 +0.1345 (win 0.80), hold_6 +0.1247 and flip +0.1208 (win 0.97); the ceiling `oracle` is +0.3310, and the best ratio variant captures 0.369 of it against 0.413 for the best baseline (n/a where the policy's own mean is not positive).

### 3.C.unknown

#### lane C unknown, 1 SOL position 1, G <0.5  (n = 642)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_full_a` **<-** | 642 | +0.0044 | 0.241 | -0.0410 | -0.0207 | +0.0879 | 0.093 | +0.0063 +/- 0.0028 | +0.0055 +/- 0.0026 | +0.0181 +/- 0.0038 |
| `ratio_cum_a` *~* | 642 | +0.0044 | 0.241 | -0.0410 | -0.0207 | +0.0879 | 0.093 | +0.0063 +/- 0.0028 | +0.0055 +/- 0.0026 | +0.0181 +/- 0.0038 |
| `ratio_level_50_a` *~* | 642 | +0.0037 | 0.241 | -0.0411 | -0.0207 | +0.0905 | 0.079 | +0.0056 +/- 0.0029 | +0.0049 +/- 0.0026 | +0.0174 +/- 0.0037 |
| `ratio_full_r05_a` *~* | 642 | +0.0036 | 0.240 | -0.0412 | -0.0207 | +0.0879 | 0.076 | +0.0055 +/- 0.0028 | +0.0047 +/- 0.0025 | +0.0173 +/- 0.0039 |
| `ratio_prop_a` *~* | 642 | +0.0035 | 0.240 | -0.0411 | -0.0207 | +0.0930 | 0.074 | +0.0054 +/- 0.0029 | +0.0046 +/- 0.0026 | +0.0172 +/- 0.0037 |
| `ratio_level_60_a` *~* | 642 | +0.0034 | 0.240 | -0.0411 | -0.0207 | +0.0879 | 0.071 | +0.0052 +/- 0.0029 | +0.0045 +/- 0.0027 | +0.0170 +/- 0.0037 |
| `ratio_chunk_50_a` | 642 | +0.0027 | 0.243 | -0.0421 | -0.0207 | +0.0926 | 0.056 | +0.0046 +/- 0.0028 | +0.0038 +/- 0.0026 | +0.0163 +/- 0.0037 |
| `ratio_chunk_40_a` | 642 | +0.0022 | 0.244 | -0.0442 | -0.0207 | +0.0880 | 0.045 | +0.0040 +/- 0.0029 | +0.0033 +/- 0.0026 | +0.0158 +/- 0.0037 |
| `ratio_chunk_25_a` | 642 | +0.0014 | 0.241 | -0.0442 | -0.0207 | +0.0870 | 0.029 | +0.0033 +/- 0.0030 | +0.0025 +/- 0.0028 | +0.0150 +/- 0.0037 |
| `ratio_two_a` | 642 | +0.0010 | 0.238 | -0.0444 | -0.0207 | +0.0879 | 0.021 | +0.0029 +/- 0.0031 | +0.0021 +/- 0.0028 | +0.0147 +/- 0.0037 |
| `hold_8` *~* | 642 | +0.0003 | 0.232 | -0.0298 | -0.0207 | +0.1043 | 0.007 | +0.0022 +/- 0.0026 | +0.0015 +/- 0.0022 | +0.0140 +/- 0.0034 |
| `hold_6` | 642 | -0.0011 | 0.206 | -0.0268 | -0.0208 | +0.0670 | n/a | +0.0008 +/- 0.0014 | +0.0000 +/- 0.0000 | +0.0125 +/- 0.0032 |
| `ratio_hold6_a` | 642 | -0.0011 | 0.207 | -0.0268 | -0.0208 | +0.0748 | n/a | +0.0008 +/- 0.0013 | +0.0000 +/- 0.0006 | +0.0126 +/- 0.0031 |
| `hold_6_lead` | 642 | -0.0013 | 0.204 | -0.0268 | -0.0208 | +0.0673 | n/a | +0.0006 +/- 0.0014 | -0.0002 +/- 0.0005 | +0.0124 +/- 0.0032 |
| `hold_5` | 642 | -0.0019 | 0.187 | -0.0268 | -0.0210 | +0.0666 | n/a | +0.0000 +/- 0.0000 | -0.0008 +/- 0.0014 | +0.0118 +/- 0.0031 |
| `hold_4` | 642 | -0.0051 | 0.179 | -0.0268 | -0.0210 | +0.0443 | n/a | -0.0032 +/- 0.0015 | -0.0040 +/- 0.0019 | +0.0086 +/- 0.0026 |
| `ratio_two_b` | 642 | -0.0076 | 0.157 | -0.0268 | -0.0232 | +0.0247 | n/a | -0.0057 +/- 0.0024 | -0.0064 +/- 0.0025 | +0.0061 +/- 0.0021 |
| `ratio_chunk_25_b` | 642 | -0.0094 | 0.162 | -0.0308 | -0.0264 | +0.0470 | n/a | -0.0075 +/- 0.0018 | -0.0083 +/- 0.0019 | +0.0043 +/- 0.0020 |
| `ratio_prop_b` | 642 | -0.0094 | 0.168 | -0.0358 | -0.0223 | +0.0373 | n/a | -0.0075 +/- 0.0025 | -0.0082 +/- 0.0025 | +0.0043 +/- 0.0024 |
| `ratio_chunk_40_b` | 642 | -0.0101 | 0.153 | -0.0288 | -0.0254 | +0.0267 | n/a | -0.0082 +/- 0.0022 | -0.0090 +/- 0.0024 | +0.0036 +/- 0.0018 |
| `ratio_hold6_b` | 642 | -0.0106 | 0.142 | -0.0268 | -0.0268 | +0.0222 | n/a | -0.0087 +/- 0.0025 | -0.0094 +/- 0.0026 | +0.0031 +/- 0.0019 |
| `ratio_level_50_b` | 642 | -0.0114 | 0.132 | -0.0268 | -0.0268 | +0.0083 | n/a | -0.0095 +/- 0.0028 | -0.0103 +/- 0.0029 | +0.0022 +/- 0.0016 |
| `flow` | 642 | -0.0115 | 0.132 | -0.0268 | -0.0268 | +0.0083 | n/a | -0.0097 +/- 0.0028 | -0.0104 +/- 0.0029 | +0.0021 +/- 0.0016 |
| `ratio_chunk_50_b` | 642 | -0.0116 | 0.134 | -0.0288 | -0.0260 | +0.0221 | n/a | -0.0097 +/- 0.0025 | -0.0105 +/- 0.0026 | +0.0021 +/- 0.0017 |
| `ratio_level_60_b` | 642 | -0.0119 | 0.131 | -0.0268 | -0.0268 | +0.0066 | n/a | -0.0100 +/- 0.0028 | -0.0107 +/- 0.0029 | +0.0018 +/- 0.0015 |
| `ratio_full_b` | 642 | -0.0120 | 0.131 | -0.0268 | -0.0268 | +0.0066 | n/a | -0.0101 +/- 0.0028 | -0.0108 +/- 0.0029 | +0.0017 +/- 0.0015 |
| `ratio_cum_b` | 642 | -0.0120 | 0.131 | -0.0268 | -0.0268 | +0.0066 | n/a | -0.0101 +/- 0.0028 | -0.0108 +/- 0.0029 | +0.0017 +/- 0.0015 |
| `ratio_full_r05_b` | 642 | -0.0120 | 0.131 | -0.0268 | -0.0268 | +0.0066 | n/a | -0.0101 +/- 0.0028 | -0.0108 +/- 0.0029 | +0.0017 +/- 0.0015 |
| `flip` | 642 | -0.0137 | 0.123 | -0.0268 | -0.0268 | +0.0059 | n/a | -0.0118 +/- 0.0031 | -0.0125 +/- 0.0032 | +0.0000 +/- 0.0000 |
| `ratio_g_a` | 642 | -0.0137 | 0.123 | -0.0268 | -0.0268 | +0.0059 | n/a | -0.0118 +/- 0.0031 | -0.0125 +/- 0.0032 | +0.0000 +/- 0.0000 |
| `ratio_g_b` | 642 | -0.0137 | 0.123 | -0.0268 | -0.0268 | +0.0059 | n/a | -0.0118 +/- 0.0031 | -0.0125 +/- 0.0032 | +0.0000 +/- 0.0000 |
| `oracle` | 642 | +0.0475 | 0.343 | -0.0268 | -0.0164 | +0.2052 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_full_a` +0.0044; runner-up `ratio_cum_a` by -0.0000 +/- 0.0000 (t None clustered); **6 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_a` +0.0044 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0063 +/- 0.0028, vs hold_6 +0.0055 +/- 0.0026, vs flip +0.0181 +/- 0.0038, capture 0.093. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

#### lane C unknown, 1 SOL position 1, G 0.5-1  (n = 38)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold_8` **<-** | 38 | +0.0350 | 0.605 | -0.2775 | +0.0075 | +0.2502 | 0.204 | +0.0419 +/- 0.0219 | +0.0304 +/- 0.0197 | +0.0230 +/- 0.0363 |
| `ratio_two_a` *~* | 38 | +0.0346 | 0.526 | -0.2522 | +0.0033 | +0.2923 | 0.202 | +0.0414 +/- 0.0214 | +0.0300 +/- 0.0209 | +0.0226 +/- 0.0334 |
| `ratio_chunk_25_a` *~* | 38 | +0.0256 | 0.553 | -0.2338 | +0.0069 | +0.2463 | 0.149 | +0.0324 +/- 0.0169 | +0.0210 +/- 0.0176 | +0.0136 +/- 0.0281 |
| `ratio_two_b` *~* | 38 | +0.0226 | 0.763 | -0.0510 | +0.0051 | +0.1092 | 0.132 | +0.0295 +/- 0.0195 | +0.0180 +/- 0.0192 | +0.0106 +/- 0.0234 |
| `ratio_chunk_40_a` *~* | 38 | +0.0192 | 0.579 | -0.2241 | +0.0127 | +0.2239 | 0.112 | +0.0260 +/- 0.0157 | +0.0146 +/- 0.0170 | +0.0072 +/- 0.0256 |
| `ratio_chunk_50_a` *~* | 38 | +0.0149 | 0.579 | -0.2241 | +0.0127 | +0.1941 | 0.087 | +0.0217 +/- 0.0160 | +0.0103 +/- 0.0178 | +0.0029 +/- 0.0245 |
| `ratio_hold6_b` *~* | 38 | +0.0136 | 0.737 | -0.0589 | +0.0046 | +0.1092 | 0.079 | +0.0205 +/- 0.0162 | +0.0090 +/- 0.0169 | +0.0016 +/- 0.0196 |
| `flip` *~* | 38 | +0.0120 | 0.842 | -0.0184 | +0.0063 | +0.0329 | 0.070 | +0.0188 +/- 0.0246 | +0.0074 +/- 0.0267 | +0.0000 +/- 0.0000 |
| `ratio_g_a` *~* | 38 | +0.0120 | 0.842 | -0.0184 | +0.0063 | +0.0329 | 0.070 | +0.0188 +/- 0.0246 | +0.0074 +/- 0.0267 | +0.0000 +/- 0.0000 |
| `ratio_g_b` *~* | 38 | +0.0120 | 0.842 | -0.0184 | +0.0063 | +0.0329 | 0.070 | +0.0188 +/- 0.0246 | +0.0074 +/- 0.0267 | +0.0000 +/- 0.0000 |
| `flow` *~* | 38 | +0.0117 | 0.816 | -0.0184 | +0.0063 | +0.0477 | 0.068 | +0.0185 +/- 0.0234 | +0.0071 +/- 0.0256 | -0.0003 +/- 0.0063 |
| `ratio_level_50_b` *~* | 38 | +0.0117 | 0.816 | -0.0184 | +0.0063 | +0.0477 | 0.068 | +0.0185 +/- 0.0234 | +0.0071 +/- 0.0256 | -0.0003 +/- 0.0063 |
| `ratio_level_60_b` *~* | 38 | +0.0117 | 0.816 | -0.0184 | +0.0063 | +0.0477 | 0.068 | +0.0185 +/- 0.0234 | +0.0071 +/- 0.0256 | -0.0003 +/- 0.0063 |
| `ratio_full_b` *~* | 38 | +0.0096 | 0.816 | -0.0184 | +0.0063 | +0.0477 | 0.056 | +0.0164 +/- 0.0235 | +0.0050 +/- 0.0257 | -0.0024 +/- 0.0050 |
| `ratio_cum_b` *~* | 38 | +0.0096 | 0.816 | -0.0184 | +0.0063 | +0.0477 | 0.056 | +0.0164 +/- 0.0235 | +0.0050 +/- 0.0257 | -0.0024 +/- 0.0050 |
| `ratio_full_r05_b` *~* | 38 | +0.0096 | 0.816 | -0.0184 | +0.0063 | +0.0477 | 0.056 | +0.0164 +/- 0.0235 | +0.0050 +/- 0.0257 | -0.0024 +/- 0.0050 |
| `ratio_prop_b` *~* | 38 | +0.0091 | 0.763 | -0.0202 | +0.0041 | +0.0460 | 0.053 | +0.0160 +/- 0.0237 | +0.0045 +/- 0.0260 | -0.0029 +/- 0.0059 |
| `hold_6` *~* | 38 | +0.0046 | 0.632 | -0.2665 | +0.0050 | +0.1589 | 0.027 | +0.0115 +/- 0.0051 | +0.0000 +/- 0.0000 | -0.0074 +/- 0.0267 |
| `ratio_chunk_25_b` *~* | 38 | +0.0034 | 0.553 | -0.1044 | +0.0065 | +0.0752 | 0.020 | +0.0102 +/- 0.0174 | -0.0012 +/- 0.0202 | -0.0086 +/- 0.0135 |
| `ratio_hold6_a` *~* | 38 | +0.0032 | 0.605 | -0.2522 | +0.0046 | +0.1589 | 0.019 | +0.0100 +/- 0.0048 | -0.0014 +/- 0.0035 | -0.0088 +/- 0.0263 |
| `hold_6_lead` *~* | 38 | +0.0029 | 0.579 | -0.2522 | +0.0040 | +0.1589 | 0.017 | +0.0097 +/- 0.0047 | -0.0017 +/- 0.0033 | -0.0091 +/- 0.0261 |
| `ratio_prop_a` *~* | 38 | +0.0022 | 0.553 | -0.2241 | +0.0069 | +0.1424 | 0.013 | +0.0090 +/- 0.0172 | -0.0024 +/- 0.0200 | -0.0098 +/- 0.0235 |
| `ratio_level_60_a` *~* | 38 | +0.0022 | 0.579 | -0.2241 | +0.0069 | +0.1410 | 0.013 | +0.0090 +/- 0.0161 | -0.0024 +/- 0.0191 | -0.0098 +/- 0.0229 |
| `ratio_chunk_40_b` *~* | 38 | +0.0018 | 0.632 | -0.0640 | +0.0039 | +0.0626 | 0.011 | +0.0086 +/- 0.0200 | -0.0028 +/- 0.0225 | -0.0102 +/- 0.0100 |
| `ratio_chunk_50_b` *~* | 38 | -0.0001 | 0.684 | -0.0413 | +0.0023 | +0.0371 | n/a | +0.0067 +/- 0.0209 | -0.0047 +/- 0.0234 | -0.0121 +/- 0.0084 |
| `ratio_full_a` *~* | 38 | -0.0002 | 0.579 | -0.2241 | +0.0069 | +0.1169 | n/a | +0.0066 +/- 0.0164 | -0.0049 +/- 0.0193 | -0.0122 +/- 0.0225 |
| `ratio_cum_a` *~* | 38 | -0.0002 | 0.579 | -0.2241 | +0.0069 | +0.1169 | n/a | +0.0066 +/- 0.0164 | -0.0049 +/- 0.0193 | -0.0122 +/- 0.0225 |
| `ratio_level_50_a` *~* | 38 | -0.0006 | 0.526 | -0.2522 | +0.0033 | +0.1678 | n/a | +0.0063 +/- 0.0199 | -0.0052 +/- 0.0224 | -0.0126 +/- 0.0256 |
| `ratio_full_r05_a` *~* | 38 | -0.0015 | 0.553 | -0.2241 | +0.0035 | +0.1169 | n/a | +0.0054 +/- 0.0164 | -0.0061 +/- 0.0193 | -0.0135 +/- 0.0225 |
| `hold_4` *~* | 38 | -0.0049 | 0.632 | -0.2580 | +0.0073 | +0.1527 | n/a | +0.0019 +/- 0.0107 | -0.0095 +/- 0.0119 | -0.0169 +/- 0.0236 |
| `hold_5` *~* | 38 | -0.0069 | 0.553 | -0.2665 | +0.0031 | +0.1283 | n/a | +0.0000 +/- 0.0000 | -0.0115 +/- 0.0051 | -0.0188 +/- 0.0246 |
| `oracle` | 38 | +0.1713 | 0.947 | +0.0028 | +0.0930 | +0.5094 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `hold_8` +0.0350; runner-up `ratio_two_a` by +0.0004 +/- 0.0126 (t 0.04 clustered); **30 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` +0.0346 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0414 +/- 0.0214, vs hold_6 +0.0300 +/- 0.0209, vs flip +0.0226 +/- 0.0334, capture 0.202. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

#### lane C unknown, 1 SOL position 1, G >=1  (n = 105)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_two_a` **<-** | 105 | +0.1690 | 0.724 | -0.0795 | +0.0853 | +0.5904 | 0.526 | +0.0145 +/- 0.0192 | +0.0114 +/- 0.0185 | +0.0026 +/- 0.0228 |
| `ratio_two_b` *~* | 105 | +0.1682 | 0.886 | -0.0063 | +0.0875 | +0.4093 | 0.524 | +0.0136 +/- 0.0101 | +0.0106 +/- 0.0105 | +0.0018 +/- 0.0117 |
| `ratio_full_b` *~* | 105 | +0.1667 | 0.952 | +0.0308 | +0.0938 | +0.3991 | 0.519 | +0.0121 +/- 0.0140 | +0.0091 +/- 0.0137 | +0.0003 +/- 0.0053 |
| `ratio_cum_b` *~* | 105 | +0.1667 | 0.952 | +0.0308 | +0.0938 | +0.3991 | 0.519 | +0.0121 +/- 0.0140 | +0.0091 +/- 0.0137 | +0.0003 +/- 0.0053 |
| `ratio_full_r05_b` *~* | 105 | +0.1667 | 0.952 | +0.0308 | +0.0938 | +0.3991 | 0.519 | +0.0121 +/- 0.0140 | +0.0091 +/- 0.0137 | +0.0003 +/- 0.0053 |
| `flip` *~* | 105 | +0.1664 | 0.981 | +0.0328 | +0.0938 | +0.3999 | 0.518 | +0.0119 +/- 0.0149 | +0.0088 +/- 0.0147 | +0.0000 +/- 0.0000 |
| `hold_4` *~* | 105 | +0.1664 | 0.857 | -0.0268 | +0.0848 | +0.4552 | 0.518 | +0.0118 +/- 0.0090 | +0.0087 +/- 0.0109 | -0.0001 +/- 0.0127 |
| `ratio_prop_b` *~* | 105 | +0.1660 | 0.943 | +0.0304 | +0.0928 | +0.4275 | 0.517 | +0.0114 +/- 0.0123 | +0.0084 +/- 0.0124 | -0.0004 +/- 0.0060 |
| `ratio_chunk_50_b` *~* | 105 | +0.1649 | 0.933 | +0.0125 | +0.0918 | +0.4199 | 0.513 | +0.0103 +/- 0.0117 | +0.0072 +/- 0.0119 | -0.0016 +/- 0.0072 |
| `flow` *~* | 105 | +0.1647 | 0.943 | +0.0290 | +0.0927 | +0.3991 | 0.513 | +0.0101 +/- 0.0137 | +0.0070 +/- 0.0135 | -0.0018 +/- 0.0056 |
| `ratio_level_50_b` *~* | 105 | +0.1647 | 0.943 | +0.0290 | +0.0927 | +0.3991 | 0.513 | +0.0101 +/- 0.0137 | +0.0070 +/- 0.0135 | -0.0018 +/- 0.0056 |
| `ratio_level_60_b` *~* | 105 | +0.1638 | 0.952 | +0.0290 | +0.0927 | +0.3991 | 0.510 | +0.0092 +/- 0.0138 | +0.0062 +/- 0.0135 | -0.0026 +/- 0.0052 |
| `ratio_chunk_40_b` *~* | 105 | +0.1624 | 0.914 | +0.0117 | +0.0918 | +0.4133 | 0.506 | +0.0078 +/- 0.0105 | +0.0048 +/- 0.0110 | -0.0040 +/- 0.0078 |
| `ratio_g_b` *~* | 105 | +0.1624 | 0.914 | +0.0117 | +0.0918 | +0.4133 | 0.506 | +0.0078 +/- 0.0105 | +0.0048 +/- 0.0110 | -0.0040 +/- 0.0078 |
| `ratio_hold6_b` *~* | 105 | +0.1610 | 0.886 | -0.0064 | +0.0866 | +0.4093 | 0.501 | +0.0064 +/- 0.0093 | +0.0034 +/- 0.0101 | -0.0054 +/- 0.0111 |
| `hold_6` *~* | 105 | +0.1576 | 0.819 | -0.0268 | +0.0841 | +0.3924 | 0.491 | +0.0031 +/- 0.0064 | +0.0000 +/- 0.0000 | -0.0088 +/- 0.0147 |
| `hold_6_lead` *~* | 105 | +0.1572 | 0.809 | -0.0268 | +0.0841 | +0.3924 | 0.490 | +0.0027 +/- 0.0063 | -0.0004 +/- 0.0017 | -0.0092 +/- 0.0147 |
| `ratio_chunk_25_b` *~* | 105 | +0.1551 | 0.914 | +0.0034 | +0.0853 | +0.4027 | 0.483 | +0.0006 +/- 0.0084 | -0.0025 +/- 0.0093 | -0.0113 +/- 0.0093 |
| `hold_5` *~* | 105 | +0.1546 | 0.829 | -0.0268 | +0.0848 | +0.4470 | 0.481 | +0.0000 +/- 0.0000 | -0.0031 +/- 0.0064 | -0.0119 +/- 0.0149 |
| `hold_8` *~* | 105 | +0.1523 | 0.714 | -0.0888 | +0.0768 | +0.5334 | 0.474 | -0.0023 +/- 0.0121 | -0.0053 +/- 0.0106 | -0.0141 +/- 0.0192 |
| `ratio_hold6_a` *~* | 105 | +0.1519 | 0.819 | -0.0253 | +0.0853 | +0.4011 | 0.473 | -0.0027 +/- 0.0073 | -0.0057 +/- 0.0078 | -0.0145 +/- 0.0131 |
| `ratio_full_a` *~* | 105 | +0.1463 | 0.829 | -0.0237 | +0.0882 | +0.3991 | 0.456 | -0.0082 +/- 0.0147 | -0.0113 +/- 0.0144 | -0.0201 +/- 0.0122 |
| `ratio_cum_a` *~* | 105 | +0.1463 | 0.829 | -0.0237 | +0.0882 | +0.3991 | 0.456 | -0.0082 +/- 0.0147 | -0.0113 +/- 0.0144 | -0.0201 +/- 0.0122 |
| `ratio_full_r05_a` *~* | 105 | +0.1455 | 0.819 | -0.0237 | +0.0882 | +0.3991 | 0.453 | -0.0091 +/- 0.0147 | -0.0121 +/- 0.0144 | -0.0209 +/- 0.0122 |
| `ratio_prop_a` *~* | 105 | +0.1420 | 0.800 | -0.0320 | +0.0829 | +0.4396 | 0.442 | -0.0125 +/- 0.0122 | -0.0156 +/- 0.0119 | -0.0244 +/- 0.0134 |
| `ratio_chunk_50_a` *~* | 105 | +0.1419 | 0.809 | -0.0316 | +0.0801 | +0.4169 | 0.442 | -0.0127 +/- 0.0128 | -0.0157 +/- 0.0129 | -0.0245 +/- 0.0137 |
| `ratio_chunk_40_a` *~* | 105 | +0.1407 | 0.809 | -0.0316 | +0.0823 | +0.4152 | 0.438 | -0.0138 +/- 0.0127 | -0.0169 +/- 0.0128 | -0.0257 +/- 0.0143 |
| `ratio_g_a` *~* | 105 | +0.1407 | 0.809 | -0.0316 | +0.0823 | +0.4152 | 0.438 | -0.0138 +/- 0.0127 | -0.0169 +/- 0.0128 | -0.0257 +/- 0.0143 |
| `ratio_level_50_a` *~* | 105 | +0.1404 | 0.800 | -0.0347 | +0.0848 | +0.4461 | 0.437 | -0.0142 +/- 0.0134 | -0.0172 +/- 0.0128 | -0.0260 +/- 0.0139 |
| `ratio_level_60_a` *~* | 105 | +0.1396 | 0.809 | -0.0310 | +0.0848 | +0.4461 | 0.435 | -0.0150 +/- 0.0134 | -0.0180 +/- 0.0128 | -0.0268 +/- 0.0137 |
| `ratio_chunk_25_a` | 105 | +0.1368 | 0.762 | -0.0532 | +0.0840 | +0.4156 | 0.426 | -0.0178 +/- 0.0129 | -0.0208 +/- 0.0130 | -0.0296 +/- 0.0154 |
| `oracle` | 105 | +0.3211 | 1.000 | +0.0530 | +0.1948 | +0.7686 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_two_a` +0.1690; runner-up `ratio_two_b` by +0.0008 +/- 0.0197 (t 0.04 clustered); **29 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_two_a` +0.1690 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0145 +/- 0.0192, vs hold_6 +0.0114 +/- 0.0185, vs flip +0.0026 +/- 0.0228, capture 0.526. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

Lane C `unknown`, G >= 1 SOL: the argmax is `ratio_two_a` at +0.1690 per SOL over 105 rows, with 29 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_two_a` at +0.1690 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0145 +/- 0.0192, vs hold_6 +0.0114 +/- 0.0185, vs flip +0.0026 +/- 0.0228, and once the 24-way search is corrected for, family-wise p - against hold_5 and - against flip - it clears neither at 5%. The fixed reference points are hold_5 +0.1546 (win 0.83), hold_6 +0.1576 and flip +0.1664 (win 0.98); the ceiling `oracle` is +0.3211, and the best ratio variant captures 0.526 of it against 0.518 for the best baseline (n/a where the policy's own mean is not positive).

### 3.W.hot.2-3

#### lane W hot.2-3, 1 SOL position 1, G <0.5  (n = 95)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flow` **<-** | 95 | +0.0130 | 0.379 | -0.0444 | -0.0206 | +0.0997 | 0.143 | +0.0068 +/- 0.0086 | +0.0133 +/- 0.0095 | +0.0049 +/- 0.0079 |
| `ratio_level_50_b` *~* | 95 | +0.0130 | 0.379 | -0.0444 | -0.0206 | +0.0997 | 0.143 | +0.0068 +/- 0.0086 | +0.0133 +/- 0.0095 | +0.0049 +/- 0.0079 |
| `ratio_hold6_b` *~* | 95 | +0.0130 | 0.410 | -0.0453 | -0.0206 | +0.1124 | 0.143 | +0.0068 +/- 0.0083 | +0.0134 +/- 0.0087 | +0.0049 +/- 0.0071 |
| `ratio_two_b` *~* | 95 | +0.0128 | 0.463 | -0.0748 | -0.0077 | +0.1187 | 0.141 | +0.0066 +/- 0.0064 | +0.0132 +/- 0.0076 | +0.0047 +/- 0.0075 |
| `ratio_level_60_b` *~* | 95 | +0.0125 | 0.368 | -0.0444 | -0.0206 | +0.0991 | 0.137 | +0.0062 +/- 0.0087 | +0.0128 +/- 0.0097 | +0.0044 +/- 0.0078 |
| `ratio_prop_b` *~* | 95 | +0.0115 | 0.453 | -0.0797 | -0.0118 | +0.1113 | 0.126 | +0.0052 +/- 0.0065 | +0.0118 +/- 0.0081 | +0.0034 +/- 0.0091 |
| `ratio_two_a` *~* | 95 | +0.0111 | 0.495 | -0.1107 | -0.0012 | +0.1420 | 0.122 | +0.0049 +/- 0.0065 | +0.0115 +/- 0.0057 | +0.0030 +/- 0.0105 |
| `ratio_cum_b` *~* | 95 | +0.0110 | 0.390 | -0.0627 | -0.0193 | +0.0997 | 0.121 | +0.0047 +/- 0.0087 | +0.0113 +/- 0.0097 | +0.0029 +/- 0.0082 |
| `ratio_chunk_40_b` *~* | 95 | +0.0109 | 0.432 | -0.0649 | -0.0126 | +0.1081 | 0.120 | +0.0047 +/- 0.0066 | +0.0113 +/- 0.0078 | +0.0029 +/- 0.0077 |
| `ratio_chunk_50_b` *~* | 95 | +0.0107 | 0.410 | -0.0560 | -0.0128 | +0.1048 | 0.118 | +0.0045 +/- 0.0072 | +0.0111 +/- 0.0083 | +0.0026 +/- 0.0079 |
| `ratio_full_b` *~* | 95 | +0.0106 | 0.379 | -0.0627 | -0.0193 | +0.0991 | 0.117 | +0.0044 +/- 0.0087 | +0.0109 +/- 0.0097 | +0.0025 +/- 0.0081 |
| `ratio_prop_a` *~* | 95 | +0.0106 | 0.484 | -0.1052 | -0.0072 | +0.1300 | 0.117 | +0.0044 +/- 0.0074 | +0.0110 +/- 0.0071 | +0.0026 +/- 0.0095 |
| `ratio_full_r05_b` *~* | 95 | +0.0106 | 0.379 | -0.0627 | -0.0193 | +0.0991 | 0.117 | +0.0044 +/- 0.0087 | +0.0109 +/- 0.0097 | +0.0025 +/- 0.0081 |
| `ratio_cum_a` *~* | 95 | +0.0100 | 0.474 | -0.1052 | -0.0106 | +0.1289 | 0.110 | +0.0038 +/- 0.0080 | +0.0103 +/- 0.0078 | +0.0019 +/- 0.0100 |
| `ratio_chunk_25_b` *~* | 95 | +0.0099 | 0.453 | -0.0872 | -0.0112 | +0.1127 | 0.109 | +0.0036 +/- 0.0053 | +0.0102 +/- 0.0068 | +0.0018 +/- 0.0078 |
| `ratio_level_50_a` *~* | 95 | +0.0099 | 0.442 | -0.0968 | -0.0151 | +0.1257 | 0.109 | +0.0037 +/- 0.0080 | +0.0103 +/- 0.0079 | +0.0018 +/- 0.0086 |
| `ratio_chunk_50_a` *~* | 95 | +0.0096 | 0.474 | -0.1052 | -0.0064 | +0.1204 | 0.105 | +0.0033 +/- 0.0067 | +0.0099 +/- 0.0064 | +0.0015 +/- 0.0096 |
| `ratio_chunk_40_a` *~* | 95 | +0.0093 | 0.484 | -0.1052 | -0.0046 | +0.1273 | 0.102 | +0.0030 +/- 0.0065 | +0.0096 +/- 0.0061 | +0.0012 +/- 0.0098 |
| `ratio_level_60_a` *~* | 95 | +0.0091 | 0.432 | -0.0968 | -0.0151 | +0.1243 | 0.101 | +0.0029 +/- 0.0081 | +0.0095 +/- 0.0080 | +0.0010 +/- 0.0085 |
| `ratio_full_a` *~* | 95 | +0.0088 | 0.463 | -0.1052 | -0.0106 | +0.1196 | 0.097 | +0.0025 +/- 0.0080 | +0.0091 +/- 0.0078 | +0.0007 +/- 0.0098 |
| `ratio_hold6_a` *~* | 95 | +0.0088 | 0.463 | -0.0901 | -0.0077 | +0.1283 | 0.097 | +0.0026 +/- 0.0076 | +0.0092 +/- 0.0065 | +0.0007 +/- 0.0095 |
| `ratio_full_r05_a` *~* | 95 | +0.0088 | 0.463 | -0.1052 | -0.0106 | +0.1196 | 0.097 | +0.0025 +/- 0.0080 | +0.0091 +/- 0.0078 | +0.0007 +/- 0.0098 |
| `ratio_chunk_25_a` *~* | 95 | +0.0084 | 0.474 | -0.1058 | -0.0015 | +0.1341 | 0.093 | +0.0022 +/- 0.0063 | +0.0088 +/- 0.0057 | +0.0004 +/- 0.0101 |
| `flip` *~* | 95 | +0.0081 | 0.368 | -0.0456 | -0.0198 | +0.0959 | 0.089 | +0.0018 +/- 0.0109 | +0.0084 +/- 0.0121 | +0.0000 +/- 0.0000 |
| `ratio_g_a` *~* | 95 | +0.0081 | 0.368 | -0.0456 | -0.0198 | +0.0959 | 0.089 | +0.0018 +/- 0.0109 | +0.0084 +/- 0.0121 | +0.0000 +/- 0.0000 |
| `ratio_g_b` *~* | 95 | +0.0081 | 0.368 | -0.0456 | -0.0198 | +0.0959 | 0.089 | +0.0018 +/- 0.0109 | +0.0084 +/- 0.0121 | +0.0000 +/- 0.0000 |
| `hold_4` *~* | 95 | +0.0066 | 0.463 | -0.1000 | -0.0077 | +0.1134 | 0.073 | +0.0004 +/- 0.0048 | +0.0070 +/- 0.0071 | -0.0015 +/- 0.0088 |
| `hold_5` *~* | 95 | +0.0062 | 0.442 | -0.1000 | -0.0077 | +0.1187 | 0.069 | +0.0000 +/- 0.0000 | +0.0066 +/- 0.0053 | -0.0018 +/- 0.0109 |
| `hold_8` *~* | 95 | +0.0014 | 0.484 | -0.1837 | -0.0072 | +0.1497 | 0.015 | -0.0048 +/- 0.0086 | +0.0018 +/- 0.0051 | -0.0067 +/- 0.0136 |
| `hold_6` *~* | 95 | -0.0004 | 0.453 | -0.1196 | -0.0077 | +0.1297 | n/a | -0.0066 +/- 0.0053 | +0.0000 +/- 0.0000 | -0.0084 +/- 0.0121 |
| `hold_6_lead` *~* | 95 | -0.0004 | 0.453 | -0.1196 | -0.0077 | +0.1297 | n/a | -0.0066 +/- 0.0053 | +0.0000 +/- 0.0000 | -0.0084 +/- 0.0121 |
| `oracle` | 95 | +0.0908 | 0.621 | -0.0268 | +0.0508 | +0.2757 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flow` +0.0130; runner-up `ratio_hold6_b` by -0.0000 +/- 0.0041 (t -0.0 clustered); **30 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.0130 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0068 +/- 0.0086, vs hold_6 +0.0133 +/- 0.0095, vs flip +0.0049 +/- 0.0079, capture 0.143. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

#### lane W hot.2-3, 1 SOL position 1, G 0.5-1  (n = 16  **PROVISIONAL**)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_hold6_a` **<-** | 16 | +0.0223 | 0.625 | -0.0142 | +0.0150 | +0.0525 | 0.312 | +0.0047 +/- 0.0028 | +0.0107 +/- 0.0069 | +0.0112 +/- 0.0075 |
| `ratio_hold6_b` *~* | 16 | +0.0218 | 0.625 | -0.0153 | +0.0150 | +0.0497 | 0.304 | +0.0042 +/- 0.0029 | +0.0102 +/- 0.0070 | +0.0107 +/- 0.0076 |
| `hold_4` *~* | 16 | +0.0200 | 0.625 | -0.0484 | +0.0117 | +0.0598 | 0.280 | +0.0024 +/- 0.0033 | +0.0084 +/- 0.0052 | +0.0089 +/- 0.0102 |
| `ratio_two_b` *~* | 16 | +0.0200 | 0.562 | -0.0199 | +0.0082 | +0.0497 | 0.280 | +0.0025 +/- 0.0039 | +0.0085 +/- 0.0075 | +0.0089 +/- 0.0080 |
| `ratio_level_50_b` *~* | 16 | +0.0187 | 0.500 | -0.0174 | +0.0011 | +0.0444 | 0.261 | +0.0011 +/- 0.0045 | +0.0071 +/- 0.0079 | +0.0076 +/- 0.0078 |
| `ratio_level_60_b` *~* | 16 | +0.0187 | 0.500 | -0.0174 | +0.0011 | +0.0444 | 0.261 | +0.0011 +/- 0.0045 | +0.0071 +/- 0.0079 | +0.0076 +/- 0.0078 |
| `hold_5` *~* | 16 | +0.0176 | 0.625 | -0.0400 | +0.0150 | +0.0525 | 0.246 | +0.0000 +/- 0.0000 | +0.0060 +/- 0.0043 | +0.0065 +/- 0.0085 |
| `ratio_prop_b` | 16 | +0.0158 | 0.500 | -0.0187 | +0.0001 | +0.0429 | 0.221 | -0.0018 +/- 0.0035 | +0.0042 +/- 0.0069 | +0.0047 +/- 0.0064 |
| `ratio_chunk_40_b` | 16 | +0.0156 | 0.562 | -0.0157 | +0.0017 | +0.0456 | 0.218 | -0.0020 +/- 0.0041 | +0.0040 +/- 0.0075 | +0.0045 +/- 0.0049 |
| `ratio_chunk_50_b` *~* | 16 | +0.0155 | 0.562 | -0.0116 | +0.0006 | +0.0450 | 0.217 | -0.0020 +/- 0.0049 | +0.0040 +/- 0.0082 | +0.0044 +/- 0.0041 |
| `ratio_chunk_25_b` | 16 | +0.0138 | 0.500 | -0.0240 | +0.0014 | +0.0443 | 0.193 | -0.0038 +/- 0.0031 | +0.0022 +/- 0.0064 | +0.0027 +/- 0.0064 |
| `hold_6_lead` *~* | 16 | +0.0131 | 0.625 | -0.0464 | +0.0113 | +0.0525 | 0.184 | -0.0044 +/- 0.0046 | +0.0015 +/- 0.0015 | +0.0020 +/- 0.0109 |
| `flow` *~* | 16 | +0.0118 | 0.500 | -0.0395 | +0.0011 | +0.0444 | 0.165 | -0.0058 +/- 0.0072 | +0.0002 +/- 0.0097 | +0.0007 +/- 0.0107 |
| `hold_6` *~* | 16 | +0.0116 | 0.625 | -0.0563 | +0.0113 | +0.0525 | 0.162 | -0.0060 +/- 0.0043 | +0.0000 +/- 0.0000 | +0.0005 +/- 0.0110 |
| `flip` *~* | 16 | +0.0111 | 0.500 | -0.0174 | +0.0011 | +0.0444 | 0.155 | -0.0065 +/- 0.0085 | -0.0005 +/- 0.0110 | +0.0000 +/- 0.0000 |
| `ratio_g_a` *~* | 16 | +0.0111 | 0.500 | -0.0174 | +0.0011 | +0.0444 | 0.155 | -0.0065 +/- 0.0085 | -0.0005 +/- 0.0110 | +0.0000 +/- 0.0000 |
| `ratio_g_b` *~* | 16 | +0.0111 | 0.500 | -0.0174 | +0.0011 | +0.0444 | 0.155 | -0.0065 +/- 0.0085 | -0.0005 +/- 0.0110 | +0.0000 +/- 0.0000 |
| `ratio_full_b` *~* | 16 | +0.0109 | 0.500 | -0.0174 | +0.0011 | +0.0444 | 0.152 | -0.0067 +/- 0.0085 | -0.0007 +/- 0.0110 | -0.0002 +/- 0.0003 |
| `ratio_cum_b` *~* | 16 | +0.0109 | 0.500 | -0.0174 | +0.0011 | +0.0444 | 0.152 | -0.0067 +/- 0.0085 | -0.0007 +/- 0.0110 | -0.0002 +/- 0.0003 |
| `ratio_full_r05_b` *~* | 16 | +0.0109 | 0.500 | -0.0174 | +0.0011 | +0.0444 | 0.152 | -0.0067 +/- 0.0085 | -0.0007 +/- 0.0110 | -0.0002 +/- 0.0003 |
| `ratio_level_50_a` *~* | 16 | +0.0050 | 0.500 | -0.0777 | +0.0001 | +0.0521 | 0.070 | -0.0126 +/- 0.0136 | -0.0066 +/- 0.0154 | -0.0061 +/- 0.0156 |
| `ratio_level_60_a` *~* | 16 | +0.0050 | 0.500 | -0.0777 | +0.0001 | +0.0521 | 0.070 | -0.0126 +/- 0.0136 | -0.0066 +/- 0.0154 | -0.0061 +/- 0.0156 |
| `ratio_prop_a` *~* | 16 | +0.0022 | 0.500 | -0.0897 | -0.0004 | +0.0511 | 0.031 | -0.0154 +/- 0.0131 | -0.0094 +/- 0.0147 | -0.0089 +/- 0.0148 |
| `hold_8` *~* | 16 | -0.0010 | 0.625 | -0.1293 | +0.0113 | +0.0576 | n/a | -0.0186 +/- 0.0136 | -0.0126 +/- 0.0132 | -0.0121 +/- 0.0173 |
| `ratio_full_a` *~* | 16 | -0.0028 | 0.500 | -0.0777 | +0.0001 | +0.0520 | n/a | -0.0203 +/- 0.0149 | -0.0143 +/- 0.0167 | -0.0139 +/- 0.0129 |
| `ratio_cum_a` *~* | 16 | -0.0028 | 0.500 | -0.0777 | +0.0001 | +0.0520 | n/a | -0.0203 +/- 0.0149 | -0.0143 +/- 0.0167 | -0.0139 +/- 0.0129 |
| `ratio_full_r05_a` *~* | 16 | -0.0028 | 0.500 | -0.0777 | +0.0001 | +0.0520 | n/a | -0.0203 +/- 0.0149 | -0.0143 +/- 0.0167 | -0.0139 +/- 0.0129 |
| `ratio_chunk_50_a` *~* | 16 | -0.0047 | 0.500 | -0.0829 | -0.0006 | +0.0510 | n/a | -0.0223 +/- 0.0142 | -0.0163 +/- 0.0154 | -0.0158 +/- 0.0149 |
| `ratio_chunk_40_a` | 16 | -0.0063 | 0.500 | -0.0842 | -0.0024 | +0.0510 | n/a | -0.0239 +/- 0.0144 | -0.0179 +/- 0.0153 | -0.0174 +/- 0.0157 |
| `ratio_chunk_25_a` | 16 | -0.0093 | 0.500 | -0.0959 | -0.0038 | +0.0535 | n/a | -0.0269 +/- 0.0151 | -0.0209 +/- 0.0154 | -0.0205 +/- 0.0172 |
| `ratio_two_a` | 16 | -0.0131 | 0.500 | -0.1244 | -0.0038 | +0.0650 | n/a | -0.0307 +/- 0.0173 | -0.0247 +/- 0.0168 | -0.0243 +/- 0.0203 |
| `oracle` | 16 | +0.0715 | 0.938 | +0.0016 | +0.0307 | +0.2441 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_hold6_a` +0.0223; runner-up `ratio_hold6_b` by +0.0005 +/- 0.0004 (t 1.43 clustered); **24 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_hold6_a` +0.0223 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0047 +/- 0.0028, vs hold_6 +0.0107 +/- 0.0069, vs flip +0.0112 +/- 0.0075, capture 0.312. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

#### lane W hot.2-3, 1 SOL position 1, G >=1  (n = 261)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 261 | +0.1748 | 0.966 | +0.0344 | +0.1264 | +0.3847 | 0.566 | +0.0189 +/- 0.0077 | +0.0223 +/- 0.0084 | +0.0000 +/- 0.0000 |
| `ratio_level_50_b` *~* | 261 | +0.1697 | 0.927 | +0.0227 | +0.1195 | +0.4040 | 0.550 | +0.0138 +/- 0.0067 | +0.0172 +/- 0.0076 | -0.0051 +/- 0.0037 |
| `ratio_full_b` *~* | 261 | +0.1695 | 0.927 | +0.0227 | +0.1216 | +0.4010 | 0.549 | +0.0135 +/- 0.0068 | +0.0170 +/- 0.0075 | -0.0054 +/- 0.0034 |
| `ratio_cum_b` *~* | 261 | +0.1695 | 0.927 | +0.0227 | +0.1216 | +0.4010 | 0.549 | +0.0135 +/- 0.0068 | +0.0170 +/- 0.0075 | -0.0054 +/- 0.0034 |
| `ratio_full_r05_b` *~* | 261 | +0.1695 | 0.927 | +0.0227 | +0.1216 | +0.4010 | 0.549 | +0.0135 +/- 0.0068 | +0.0170 +/- 0.0075 | -0.0054 +/- 0.0034 |
| `ratio_level_60_b` *~* | 261 | +0.1692 | 0.927 | +0.0227 | +0.1195 | +0.4040 | 0.548 | +0.0133 +/- 0.0067 | +0.0168 +/- 0.0076 | -0.0056 +/- 0.0037 |
| `hold_8` *~* | 261 | +0.1683 | 0.816 | -0.0520 | +0.1251 | +0.4364 | 0.545 | +0.0123 +/- 0.0087 | +0.0158 +/- 0.0068 | -0.0066 +/- 0.0116 |
| `flow` *~* | 261 | +0.1682 | 0.919 | +0.0150 | +0.1173 | +0.4040 | 0.545 | +0.0122 +/- 0.0065 | +0.0157 +/- 0.0075 | -0.0067 +/- 0.0039 |
| `ratio_prop_b` *~* | 261 | +0.1679 | 0.919 | +0.0172 | +0.1214 | +0.3940 | 0.544 | +0.0120 +/- 0.0065 | +0.0155 +/- 0.0075 | -0.0069 +/- 0.0036 |
| `ratio_chunk_50_b` | 261 | +0.1647 | 0.912 | +0.0055 | +0.1162 | +0.3922 | 0.533 | +0.0088 +/- 0.0062 | +0.0122 +/- 0.0071 | -0.0101 +/- 0.0036 |
| `ratio_two_b` | 261 | +0.1645 | 0.900 | +0.0020 | +0.1216 | +0.4013 | 0.533 | +0.0085 +/- 0.0059 | +0.0120 +/- 0.0068 | -0.0103 +/- 0.0050 |
| `ratio_chunk_40_b` | 261 | +0.1632 | 0.904 | +0.0037 | +0.1199 | +0.3930 | 0.529 | +0.0072 +/- 0.0059 | +0.0107 +/- 0.0068 | -0.0117 +/- 0.0037 |
| `ratio_g_b` | 261 | +0.1632 | 0.904 | +0.0037 | +0.1199 | +0.3930 | 0.529 | +0.0072 +/- 0.0059 | +0.0107 +/- 0.0068 | -0.0117 +/- 0.0037 |
| `ratio_full_r05_a` | 261 | +0.1615 | 0.889 | -0.0033 | +0.1197 | +0.3847 | 0.523 | +0.0055 +/- 0.0068 | +0.0090 +/- 0.0074 | -0.0134 +/- 0.0042 |
| `ratio_full_a` | 261 | +0.1609 | 0.889 | -0.0033 | +0.1195 | +0.3847 | 0.521 | +0.0049 +/- 0.0068 | +0.0084 +/- 0.0075 | -0.0140 +/- 0.0042 |
| `ratio_cum_a` | 261 | +0.1609 | 0.889 | -0.0033 | +0.1195 | +0.3847 | 0.521 | +0.0049 +/- 0.0068 | +0.0084 +/- 0.0075 | -0.0140 +/- 0.0042 |
| `ratio_level_50_a` | 261 | +0.1604 | 0.889 | -0.0033 | +0.1197 | +0.3847 | 0.520 | +0.0045 +/- 0.0066 | +0.0080 +/- 0.0074 | -0.0144 +/- 0.0042 |
| `ratio_level_60_a` | 261 | +0.1602 | 0.889 | -0.0033 | +0.1195 | +0.3847 | 0.519 | +0.0042 +/- 0.0066 | +0.0077 +/- 0.0074 | -0.0147 +/- 0.0042 |
| `ratio_chunk_25_b` | 261 | +0.1600 | 0.893 | -0.0020 | +0.1216 | +0.3910 | 0.518 | +0.0040 +/- 0.0053 | +0.0075 +/- 0.0057 | -0.0149 +/- 0.0044 |
| `ratio_chunk_40_a` | 261 | +0.1599 | 0.870 | -0.0155 | +0.1172 | +0.3817 | 0.518 | +0.0039 +/- 0.0054 | +0.0074 +/- 0.0059 | -0.0150 +/- 0.0054 |
| `ratio_chunk_50_a` | 261 | +0.1599 | 0.877 | -0.0122 | +0.1160 | +0.3877 | 0.518 | +0.0039 +/- 0.0056 | +0.0074 +/- 0.0063 | -0.0150 +/- 0.0050 |
| `ratio_prop_a` | 261 | +0.1599 | 0.874 | -0.0053 | +0.1192 | +0.3897 | 0.518 | +0.0040 +/- 0.0063 | +0.0075 +/- 0.0071 | -0.0149 +/- 0.0045 |
| `ratio_g_a` | 261 | +0.1599 | 0.870 | -0.0155 | +0.1172 | +0.3817 | 0.518 | +0.0039 +/- 0.0054 | +0.0074 +/- 0.0059 | -0.0150 +/- 0.0054 |
| `hold_4` | 261 | +0.1590 | 0.851 | -0.0359 | +0.1254 | +0.3966 | 0.515 | +0.0031 +/- 0.0041 | +0.0065 +/- 0.0061 | -0.0158 +/- 0.0072 |
| `ratio_chunk_25_a` | 261 | +0.1588 | 0.858 | -0.0230 | +0.1216 | +0.4005 | 0.514 | +0.0029 +/- 0.0054 | +0.0064 +/- 0.0053 | -0.0160 +/- 0.0064 |
| `ratio_two_a` | 261 | +0.1582 | 0.843 | -0.0395 | +0.1159 | +0.4140 | 0.513 | +0.0023 +/- 0.0068 | +0.0058 +/- 0.0069 | -0.0166 +/- 0.0082 |
| `ratio_hold6_b` | 261 | +0.1580 | 0.881 | -0.0136 | +0.1195 | +0.3950 | 0.512 | +0.0021 +/- 0.0051 | +0.0055 +/- 0.0067 | -0.0168 +/- 0.0062 |
| `ratio_hold6_a` | 261 | +0.1571 | 0.858 | -0.0344 | +0.1197 | +0.3962 | 0.509 | +0.0012 +/- 0.0049 | +0.0047 +/- 0.0058 | -0.0177 +/- 0.0065 |
| `hold_5` | 261 | +0.1560 | 0.847 | -0.0483 | +0.1272 | +0.4035 | 0.505 | +0.0000 +/- 0.0000 | +0.0035 +/- 0.0042 | -0.0189 +/- 0.0077 |
| `hold_6_lead` | 261 | +0.1539 | 0.839 | -0.0471 | +0.1197 | +0.4093 | 0.499 | -0.0020 +/- 0.0042 | +0.0014 +/- 0.0015 | -0.0209 +/- 0.0080 |
| `hold_6` | 261 | +0.1525 | 0.835 | -0.0481 | +0.1197 | +0.4093 | 0.494 | -0.0035 +/- 0.0042 | +0.0000 +/- 0.0000 | -0.0223 +/- 0.0084 |
| `oracle` | 261 | +0.3087 | 1.000 | +0.0692 | +0.2140 | +0.6184 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.1748; runner-up `ratio_level_50_b` by +0.0051 +/- 0.0037 (t 1.37 clustered); **8 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_level_50_b` +0.1697 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0138 +/- 0.0067, vs hold_6 +0.0172 +/- 0.0076, vs flip -0.0051 +/- 0.0037, capture 0.550. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

Lane W `hot.2-3`, G >= 1 SOL: the argmax is `flip` at +0.1748 per SOL over 261 rows, with 8 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_level_50_b` at +0.1697 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0138 +/- 0.0067, vs hold_6 +0.0172 +/- 0.0076, vs flip -0.0051 +/- 0.0037, and once the 24-way search is corrected for, family-wise p - against hold_5 and - against flip - it clears neither at 5%. The fixed reference points are hold_5 +0.1560 (win 0.85), hold_6 +0.1525 and flip +0.1748 (win 0.97); the ceiling `oracle` is +0.3087, and the best ratio variant captures 0.550 of it against 0.566 for the best baseline (n/a where the policy's own mean is not positive).

### 3.W.hot.3-5

#### lane W hot.3-5, 1 SOL position 1, G <0.5  (n = 47)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ratio_hold6_b` **<-** | 47 | -0.0196 | 0.298 | -0.1547 | -0.0268 | +0.1292 | n/a | +0.0218 +/- 0.0122 | +0.0134 +/- 0.0100 | +0.0116 +/- 0.0084 |
| `hold_8` *~* | 47 | -0.0273 | 0.468 | -0.1683 | -0.0226 | +0.1438 | n/a | +0.0141 +/- 0.0139 | +0.0057 +/- 0.0086 | +0.0039 +/- 0.0158 |
| `ratio_level_60_b` *~* | 47 | -0.0306 | 0.298 | -0.1295 | -0.0268 | +0.0943 | n/a | +0.0109 +/- 0.0107 | +0.0025 +/- 0.0132 | +0.0007 +/- 0.0044 |
| `flow` *~* | 47 | -0.0309 | 0.298 | -0.1295 | -0.0268 | +0.0943 | n/a | +0.0106 +/- 0.0106 | +0.0022 +/- 0.0132 | +0.0004 +/- 0.0044 |
| `ratio_level_50_b` *~* | 47 | -0.0309 | 0.298 | -0.1295 | -0.0268 | +0.0943 | n/a | +0.0106 +/- 0.0106 | +0.0022 +/- 0.0132 | +0.0004 +/- 0.0044 |
| `flip` *~* | 47 | -0.0312 | 0.298 | -0.1295 | -0.0268 | +0.0880 | n/a | +0.0102 +/- 0.0111 | +0.0018 +/- 0.0128 | +0.0000 +/- 0.0000 |
| `ratio_g_a` *~* | 47 | -0.0312 | 0.298 | -0.1295 | -0.0268 | +0.0880 | n/a | +0.0102 +/- 0.0111 | +0.0018 +/- 0.0128 | +0.0000 +/- 0.0000 |
| `ratio_g_b` *~* | 47 | -0.0312 | 0.298 | -0.1295 | -0.0268 | +0.0880 | n/a | +0.0102 +/- 0.0111 | +0.0018 +/- 0.0128 | +0.0000 +/- 0.0000 |
| `ratio_hold6_a` | 47 | -0.0328 | 0.383 | -0.1743 | -0.0386 | +0.1292 | n/a | +0.0086 +/- 0.0123 | +0.0002 +/- 0.0091 | -0.0016 +/- 0.0101 |
| `hold_6` *~* | 47 | -0.0331 | 0.425 | -0.1755 | -0.0416 | +0.1292 | n/a | +0.0084 +/- 0.0117 | +0.0000 +/- 0.0000 | -0.0018 +/- 0.0128 |
| `hold_4` *~* | 47 | -0.0338 | 0.319 | -0.1397 | -0.0398 | +0.1228 | n/a | +0.0077 +/- 0.0068 | -0.0007 +/- 0.0120 | -0.0025 +/- 0.0091 |
| `ratio_level_60_a` *~* | 47 | -0.0344 | 0.340 | -0.1457 | -0.0337 | +0.0965 | n/a | +0.0071 +/- 0.0100 | -0.0013 +/- 0.0130 | -0.0031 +/- 0.0053 |
| `ratio_level_50_a` *~* | 47 | -0.0347 | 0.340 | -0.1457 | -0.0337 | +0.0965 | n/a | +0.0068 +/- 0.0099 | -0.0016 +/- 0.0129 | -0.0034 +/- 0.0053 |
| `hold_6_lead` *~* | 47 | -0.0383 | 0.404 | -0.1884 | -0.0447 | +0.1292 | n/a | +0.0031 +/- 0.0118 | -0.0052 +/- 0.0043 | -0.0071 +/- 0.0125 |
| `ratio_full_b` | 47 | -0.0383 | 0.298 | -0.1670 | -0.0268 | +0.0943 | n/a | +0.0032 +/- 0.0102 | -0.0052 +/- 0.0131 | -0.0070 +/- 0.0059 |
| `ratio_cum_b` | 47 | -0.0383 | 0.298 | -0.1670 | -0.0268 | +0.0943 | n/a | +0.0032 +/- 0.0102 | -0.0052 +/- 0.0131 | -0.0070 +/- 0.0059 |
| `ratio_full_r05_b` | 47 | -0.0383 | 0.298 | -0.1670 | -0.0268 | +0.0943 | n/a | +0.0032 +/- 0.0102 | -0.0052 +/- 0.0131 | -0.0070 +/- 0.0059 |
| `ratio_two_b` | 47 | -0.0410 | 0.298 | -0.1743 | -0.0281 | +0.0967 | n/a | +0.0005 +/- 0.0089 | -0.0079 +/- 0.0127 | -0.0097 +/- 0.0076 |
| `hold_5` *~* | 47 | -0.0414 | 0.319 | -0.1479 | -0.0499 | +0.1248 | n/a | +0.0000 +/- 0.0000 | -0.0084 +/- 0.0117 | -0.0102 +/- 0.0111 |
| `ratio_chunk_50_b` | 47 | -0.0419 | 0.277 | -0.1670 | -0.0288 | +0.0965 | n/a | -0.0004 +/- 0.0096 | -0.0088 +/- 0.0129 | -0.0106 +/- 0.0063 |
| `ratio_prop_b` | 47 | -0.0423 | 0.319 | -0.1670 | -0.0268 | +0.0981 | n/a | -0.0008 +/- 0.0099 | -0.0092 +/- 0.0129 | -0.0110 +/- 0.0070 |
| `ratio_chunk_40_b` | 47 | -0.0441 | 0.298 | -0.1670 | -0.0394 | +0.0969 | n/a | -0.0027 +/- 0.0086 | -0.0110 +/- 0.0125 | -0.0129 +/- 0.0065 |
| `ratio_full_a` | 47 | -0.0450 | 0.319 | -0.1670 | -0.0337 | +0.0965 | n/a | -0.0036 +/- 0.0095 | -0.0119 +/- 0.0128 | -0.0138 +/- 0.0067 |
| `ratio_cum_a` | 47 | -0.0450 | 0.319 | -0.1670 | -0.0337 | +0.0965 | n/a | -0.0036 +/- 0.0095 | -0.0119 +/- 0.0128 | -0.0138 +/- 0.0067 |
| `ratio_full_r05_a` | 47 | -0.0450 | 0.319 | -0.1670 | -0.0337 | +0.0965 | n/a | -0.0036 +/- 0.0095 | -0.0119 +/- 0.0128 | -0.0138 +/- 0.0067 |
| `ratio_prop_a` | 47 | -0.0484 | 0.340 | -0.1670 | -0.0305 | +0.0981 | n/a | -0.0070 +/- 0.0091 | -0.0154 +/- 0.0126 | -0.0172 +/- 0.0066 |
| `ratio_chunk_25_b` | 47 | -0.0490 | 0.298 | -0.1670 | -0.0415 | +0.0966 | n/a | -0.0076 +/- 0.0073 | -0.0160 +/- 0.0117 | -0.0178 +/- 0.0071 |
| `ratio_chunk_40_a` | 47 | -0.0491 | 0.362 | -0.1670 | -0.0386 | +0.0907 | n/a | -0.0077 +/- 0.0082 | -0.0160 +/- 0.0113 | -0.0179 +/- 0.0069 |
| `ratio_chunk_50_a` | 47 | -0.0491 | 0.319 | -0.1670 | -0.0372 | +0.0897 | n/a | -0.0076 +/- 0.0085 | -0.0160 +/- 0.0115 | -0.0178 +/- 0.0067 |
| `ratio_chunk_25_a` | 47 | -0.0508 | 0.340 | -0.1670 | -0.0386 | +0.0923 | n/a | -0.0094 +/- 0.0081 | -0.0177 +/- 0.0112 | -0.0196 +/- 0.0080 |
| `ratio_two_a` | 47 | -0.0515 | 0.383 | -0.1743 | -0.0515 | +0.0961 | n/a | -0.0100 +/- 0.0094 | -0.0184 +/- 0.0115 | -0.0202 +/- 0.0099 |
| `oracle` | 47 | +0.1245 | 0.723 | -0.0420 | +0.0531 | +0.3397 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `ratio_hold6_b` -0.0196; runner-up `hold_8` by +0.0077 +/- 0.0136 (t 0.57 clustered); **13 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_hold6_b` -0.0196 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0218 +/- 0.0122, vs hold_6 +0.0134 +/- 0.0100, vs flip +0.0116 +/- 0.0084, capture n/a. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

#### lane W hot.3-5, 1 SOL position 1, G 0.5-1  (n = 9  **PROVISIONAL**)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 9 | -0.0411 | 0.333 | -0.1060 | -0.0226 | +0.0485 | n/a | +0.0349 +/- 0.0141 | +0.0441 +/- 0.0155 | +0.0000 +/- 0.0000 |
| `ratio_full_b` *~* | 9 | -0.0411 | 0.333 | -0.1060 | -0.0226 | +0.0485 | n/a | +0.0349 +/- 0.0141 | +0.0441 +/- 0.0155 | +0.0000 +/- 0.0000 |
| `ratio_g_a` *~* | 9 | -0.0411 | 0.333 | -0.1060 | -0.0226 | +0.0485 | n/a | +0.0349 +/- 0.0141 | +0.0441 +/- 0.0155 | +0.0000 +/- 0.0000 |
| `ratio_g_b` *~* | 9 | -0.0411 | 0.333 | -0.1060 | -0.0226 | +0.0485 | n/a | +0.0349 +/- 0.0141 | +0.0441 +/- 0.0155 | +0.0000 +/- 0.0000 |
| `ratio_cum_b` *~* | 9 | -0.0411 | 0.333 | -0.1060 | -0.0226 | +0.0485 | n/a | +0.0349 +/- 0.0141 | +0.0441 +/- 0.0155 | +0.0000 +/- 0.0000 |
| `ratio_full_r05_b` *~* | 9 | -0.0411 | 0.333 | -0.1060 | -0.0226 | +0.0485 | n/a | +0.0349 +/- 0.0141 | +0.0441 +/- 0.0155 | +0.0000 +/- 0.0000 |
| `ratio_chunk_50_a` *~* | 9 | -0.0431 | 0.333 | -0.1245 | -0.0197 | +0.0499 | n/a | +0.0329 +/- 0.0146 | +0.0421 +/- 0.0181 | -0.0020 +/- 0.0099 |
| `flow` *~* | 9 | -0.0441 | 0.333 | -0.1060 | -0.0226 | +0.0377 | n/a | +0.0319 +/- 0.0125 | +0.0410 +/- 0.0142 | -0.0030 +/- 0.0031 |
| `ratio_level_50_b` *~* | 9 | -0.0441 | 0.333 | -0.1060 | -0.0226 | +0.0377 | n/a | +0.0319 +/- 0.0125 | +0.0410 +/- 0.0142 | -0.0030 +/- 0.0031 |
| `ratio_level_60_b` *~* | 9 | -0.0441 | 0.333 | -0.1060 | -0.0226 | +0.0377 | n/a | +0.0319 +/- 0.0125 | +0.0410 +/- 0.0142 | -0.0030 +/- 0.0031 |
| `ratio_two_a` *~* | 9 | -0.0445 | 0.333 | -0.1478 | -0.0209 | +0.0619 | n/a | +0.0315 +/- 0.0195 | +0.0407 +/- 0.0239 | -0.0034 +/- 0.0174 |
| `ratio_chunk_50_b` *~* | 9 | -0.0460 | 0.333 | -0.1245 | -0.0186 | +0.0438 | n/a | +0.0300 +/- 0.0110 | +0.0392 +/- 0.0121 | -0.0049 +/- 0.0039 |
| `ratio_chunk_40_a` *~* | 9 | -0.0462 | 0.333 | -0.1280 | -0.0223 | +0.0335 | n/a | +0.0298 +/- 0.0145 | +0.0390 +/- 0.0185 | -0.0051 +/- 0.0121 |
| `ratio_prop_b` *~* | 9 | -0.0465 | 0.333 | -0.1139 | -0.0177 | +0.0267 | n/a | +0.0295 +/- 0.0108 | +0.0387 +/- 0.0127 | -0.0054 +/- 0.0047 |
| `ratio_full_a` *~* | 9 | -0.0482 | 0.222 | -0.1060 | -0.0230 | +0.0209 | n/a | +0.0278 +/- 0.0161 | +0.0370 +/- 0.0180 | -0.0071 +/- 0.0049 |
| `ratio_cum_a` *~* | 9 | -0.0482 | 0.222 | -0.1060 | -0.0230 | +0.0209 | n/a | +0.0278 +/- 0.0161 | +0.0370 +/- 0.0180 | -0.0071 +/- 0.0049 |
| `ratio_full_r05_a` *~* | 9 | -0.0482 | 0.222 | -0.1060 | -0.0230 | +0.0209 | n/a | +0.0278 +/- 0.0161 | +0.0370 +/- 0.0180 | -0.0071 +/- 0.0049 |
| `ratio_chunk_25_a` *~* | 9 | -0.0508 | 0.222 | -0.1333 | -0.0210 | +0.0305 | n/a | +0.0252 +/- 0.0159 | +0.0344 +/- 0.0203 | -0.0097 +/- 0.0164 |
| `ratio_chunk_40_b` *~* | 9 | -0.0512 | 0.222 | -0.1280 | -0.0186 | +0.0261 | n/a | +0.0248 +/- 0.0096 | +0.0340 +/- 0.0107 | -0.0101 +/- 0.0055 |
| `ratio_level_50_a` *~* | 9 | -0.0513 | 0.222 | -0.1060 | -0.0230 | +0.0154 | n/a | +0.0247 +/- 0.0145 | +0.0339 +/- 0.0168 | -0.0102 +/- 0.0054 |
| `ratio_level_60_a` *~* | 9 | -0.0513 | 0.222 | -0.1060 | -0.0230 | +0.0154 | n/a | +0.0247 +/- 0.0145 | +0.0339 +/- 0.0168 | -0.0102 +/- 0.0054 |
| `ratio_prop_a` *~* | 9 | -0.0534 | 0.222 | -0.1139 | -0.0202 | +0.0127 | n/a | +0.0226 +/- 0.0130 | +0.0318 +/- 0.0154 | -0.0123 +/- 0.0063 |
| `ratio_two_b` | 9 | -0.0585 | 0.222 | -0.1478 | -0.0226 | +0.0377 | n/a | +0.0176 +/- 0.0118 | +0.0267 +/- 0.0119 | -0.0174 +/- 0.0062 |
| `ratio_chunk_25_b` | 9 | -0.0608 | 0.111 | -0.1333 | -0.0206 | -0.0032 | n/a | +0.0152 +/- 0.0085 | +0.0244 +/- 0.0098 | -0.0197 +/- 0.0087 |
| `ratio_hold6_a` *~* | 9 | -0.0628 | 0.222 | -0.1464 | -0.0268 | +0.0219 | n/a | +0.0132 +/- 0.0054 | +0.0224 +/- 0.0085 | -0.0217 +/- 0.0138 |
| `ratio_hold6_b` *~* | 9 | -0.0629 | 0.222 | -0.1464 | -0.0268 | +0.0219 | n/a | +0.0131 +/- 0.0054 | +0.0223 +/- 0.0084 | -0.0218 +/- 0.0137 |
| `hold_4` *~* | 9 | -0.0669 | 0.222 | -0.1818 | -0.0268 | +0.0479 | n/a | +0.0091 +/- 0.0083 | +0.0183 +/- 0.0101 | -0.0258 +/- 0.0211 |
| `hold_5` | 9 | -0.0760 | 0.222 | -0.1827 | -0.0397 | +0.0220 | n/a | +0.0000 +/- 0.0000 | +0.0092 +/- 0.0050 | -0.0349 +/- 0.0141 |
| `hold_6_lead` | 9 | -0.0841 | 0.222 | -0.2018 | -0.0469 | +0.0219 | n/a | -0.0081 +/- 0.0053 | +0.0011 +/- 0.0007 | -0.0430 +/- 0.0156 |
| `hold_6` | 9 | -0.0852 | 0.222 | -0.2028 | -0.0469 | +0.0219 | n/a | -0.0092 +/- 0.0050 | +0.0000 +/- 0.0000 | -0.0441 +/- 0.0155 |
| `hold_8` | 9 | -0.0933 | 0.111 | -0.2310 | -0.0589 | -0.0000 | n/a | -0.0173 +/- 0.0076 | -0.0081 +/- 0.0040 | -0.0522 +/- 0.0150 |
| `oracle` | 9 | +0.0969 | 0.778 | -0.0070 | +0.0703 | +0.1957 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` -0.0411; runner-up `ratio_full_b` by -0.0000 +/- 0.0000 (t None clustered); **24 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_b` -0.0411 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0349 +/- 0.0141, vs hold_6 +0.0441 +/- 0.0155, vs flip +0.0000 +/- 0.0000, capture n/a. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

#### lane W hot.3-5, 1 SOL position 1, G >=1  (n = 93)

| policy | n | mean | win | p10 | p50 | p90 | capture | vs hold_5 | vs hold_6 | vs flip |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `flip` **<-** | 93 | +0.1768 | 0.914 | +0.0133 | +0.1460 | +0.3902 | 0.493 | +0.0444 +/- 0.0166 | +0.0191 +/- 0.0277 | +0.0000 +/- 0.0000 |
| `ratio_full_b` *~* | 93 | +0.1753 | 0.903 | +0.0133 | +0.1420 | +0.3900 | 0.488 | +0.0429 +/- 0.0161 | +0.0176 +/- 0.0274 | -0.0015 +/- 0.0031 |
| `ratio_cum_b` *~* | 93 | +0.1753 | 0.903 | +0.0133 | +0.1420 | +0.3900 | 0.488 | +0.0429 +/- 0.0161 | +0.0176 +/- 0.0274 | -0.0015 +/- 0.0031 |
| `ratio_full_r05_b` *~* | 93 | +0.1753 | 0.903 | +0.0133 | +0.1420 | +0.3900 | 0.488 | +0.0429 +/- 0.0161 | +0.0176 +/- 0.0274 | -0.0015 +/- 0.0031 |
| `flow` *~* | 93 | +0.1734 | 0.892 | -0.0044 | +0.1416 | +0.3826 | 0.483 | +0.0409 +/- 0.0134 | +0.0156 +/- 0.0252 | -0.0035 +/- 0.0070 |
| `ratio_chunk_40_a` *~* | 93 | +0.1731 | 0.860 | -0.0212 | +0.1308 | +0.4121 | 0.482 | +0.0407 +/- 0.0184 | +0.0154 +/- 0.0175 | -0.0037 +/- 0.0162 |
| `ratio_g_a` *~* | 93 | +0.1731 | 0.860 | -0.0212 | +0.1308 | +0.4121 | 0.482 | +0.0407 +/- 0.0184 | +0.0154 +/- 0.0175 | -0.0037 +/- 0.0162 |
| `ratio_level_50_b` *~* | 93 | +0.1730 | 0.903 | +0.0133 | +0.1416 | +0.3833 | 0.482 | +0.0406 +/- 0.0160 | +0.0153 +/- 0.0273 | -0.0038 +/- 0.0043 |
| `ratio_chunk_50_a` *~* | 93 | +0.1728 | 0.860 | -0.0171 | +0.1318 | +0.4127 | 0.481 | +0.0403 +/- 0.0174 | +0.0150 +/- 0.0186 | -0.0040 +/- 0.0141 |
| `ratio_chunk_25_a` *~* | 93 | +0.1726 | 0.817 | -0.0410 | +0.1321 | +0.4047 | 0.481 | +0.0401 +/- 0.0205 | +0.0148 +/- 0.0163 | -0.0043 +/- 0.0198 |
| `ratio_level_60_b` *~* | 93 | +0.1723 | 0.903 | +0.0133 | +0.1377 | +0.3833 | 0.480 | +0.0398 +/- 0.0163 | +0.0145 +/- 0.0274 | -0.0046 +/- 0.0037 |
| `ratio_two_a` *~* | 93 | +0.1703 | 0.774 | -0.0813 | +0.1136 | +0.3934 | 0.474 | +0.0378 +/- 0.0252 | +0.0125 +/- 0.0169 | -0.0066 +/- 0.0255 |
| `ratio_prop_b` *~* | 93 | +0.1702 | 0.892 | -0.0074 | +0.1278 | +0.3847 | 0.474 | +0.0377 +/- 0.0158 | +0.0124 +/- 0.0271 | -0.0067 +/- 0.0041 |
| `ratio_chunk_50_b` *~* | 93 | +0.1694 | 0.892 | -0.0083 | +0.1236 | +0.3930 | 0.472 | +0.0370 +/- 0.0149 | +0.0117 +/- 0.0265 | -0.0074 +/- 0.0050 |
| `hold_6_lead` *~* | 93 | +0.1677 | 0.806 | -0.0719 | +0.1247 | +0.4505 | 0.467 | +0.0353 +/- 0.0189 | +0.0100 +/- 0.0075 | -0.0091 +/- 0.0247 |
| `ratio_full_a` *~* | 93 | +0.1670 | 0.871 | -0.0090 | +0.1384 | +0.3900 | 0.465 | +0.0346 +/- 0.0160 | +0.0093 +/- 0.0276 | -0.0098 +/- 0.0051 |
| `ratio_cum_a` *~* | 93 | +0.1670 | 0.871 | -0.0090 | +0.1384 | +0.3900 | 0.465 | +0.0346 +/- 0.0160 | +0.0093 +/- 0.0276 | -0.0098 +/- 0.0051 |
| `ratio_full_r05_a` *~* | 93 | +0.1670 | 0.871 | -0.0090 | +0.1384 | +0.3900 | 0.465 | +0.0346 +/- 0.0160 | +0.0093 +/- 0.0276 | -0.0098 +/- 0.0051 |
| `ratio_chunk_40_b` *~* | 93 | +0.1668 | 0.882 | -0.0140 | +0.1292 | +0.4025 | 0.465 | +0.0343 +/- 0.0139 | +0.0090 +/- 0.0258 | -0.0101 +/- 0.0057 |
| `ratio_g_b` *~* | 93 | +0.1668 | 0.882 | -0.0140 | +0.1292 | +0.4025 | 0.465 | +0.0343 +/- 0.0139 | +0.0090 +/- 0.0258 | -0.0101 +/- 0.0057 |
| `ratio_chunk_25_b` *~* | 93 | +0.1661 | 0.871 | -0.0315 | +0.1293 | +0.3978 | 0.463 | +0.0336 +/- 0.0135 | +0.0084 +/- 0.0207 | -0.0107 +/- 0.0094 |
| `hold_8` *~* | 93 | +0.1648 | 0.710 | -0.1351 | +0.1104 | +0.4937 | 0.459 | +0.0323 +/- 0.0318 | +0.0070 +/- 0.0163 | -0.0120 +/- 0.0392 |
| `ratio_level_50_a` *~* | 93 | +0.1634 | 0.860 | -0.0140 | +0.1384 | +0.3833 | 0.455 | +0.0310 +/- 0.0165 | +0.0057 +/- 0.0277 | -0.0134 +/- 0.0072 |
| `ratio_hold6_a` *~* | 93 | +0.1634 | 0.828 | -0.0383 | +0.1371 | +0.3942 | 0.455 | +0.0310 +/- 0.0133 | +0.0057 +/- 0.0236 | -0.0134 +/- 0.0119 |
| `ratio_hold6_b` *~* | 93 | +0.1606 | 0.850 | -0.0304 | +0.1247 | +0.3942 | 0.447 | +0.0281 +/- 0.0133 | +0.0028 +/- 0.0238 | -0.0163 +/- 0.0115 |
| `ratio_level_60_a` | 93 | +0.1599 | 0.860 | -0.0111 | +0.1371 | +0.3833 | 0.445 | +0.0274 +/- 0.0167 | +0.0021 +/- 0.0278 | -0.0169 +/- 0.0063 |
| `ratio_prop_a` | 93 | +0.1598 | 0.860 | -0.0178 | +0.1333 | +0.3847 | 0.445 | +0.0273 +/- 0.0158 | +0.0020 +/- 0.0273 | -0.0170 +/- 0.0063 |
| `ratio_two_b` | 93 | +0.1582 | 0.839 | -0.0483 | +0.1226 | +0.3934 | 0.441 | +0.0257 +/- 0.0138 | +0.0004 +/- 0.0255 | -0.0186 +/- 0.0087 |
| `hold_6` *~* | 93 | +0.1577 | 0.753 | -0.0972 | +0.1410 | +0.4620 | 0.439 | +0.0253 +/- 0.0191 | +0.0000 +/- 0.0000 | -0.0191 +/- 0.0277 |
| `hold_4` *~* | 93 | +0.1524 | 0.796 | -0.0568 | +0.1186 | +0.4109 | 0.425 | +0.0200 +/- 0.0087 | -0.0053 +/- 0.0223 | -0.0244 +/- 0.0131 |
| `hold_5` | 93 | +0.1325 | 0.753 | -0.0987 | +0.1214 | +0.3964 | 0.369 | +0.0000 +/- 0.0000 | -0.0253 +/- 0.0191 | -0.0444 +/- 0.0166 |
| `oracle` | 93 | +0.3590 | 1.000 | +0.0894 | +0.2809 | +0.6127 | 1.000 | - | - | - |

_Paired differences are given as d +/- the MINT/CREATOR-clustered standard error; `capture` is n/a wherever the policy's own mean is not positive._

Leader `flip` +0.1768; runner-up `ratio_full_b` by +0.0015 +/- 0.0031 (t 0.48 clustered); **26 of 31 policies are within 2 clustered standard errors of it** - the cell's answer is the tied set, not the argmax.
Best ratio variant `ratio_full_b` +0.1753 - **the argmax of 24 variants inside this cell, so its margins are the maximum of a search and are biased upward**: vs hold_5 +0.0429 +/- 0.0161, vs hold_6 +0.0176 +/- 0.0274, vs flip -0.0015 +/- 0.0031, capture 0.488. Family-wise sign-flip p (corrected for the 24-way search): vs hold_5 -, vs flip -.

Lane W `hot.3-5`, G >= 1 SOL: the argmax is `flip` at +0.1768 per SOL over 93 rows, with 26 of 31 policies inside 2 clustered standard errors of it, so this is a tie and not a win. The best of the 24 ratio variants here is `ratio_full_b` at +0.1753 - chosen as this cell's own maximum, so read it as an upper bound: vs hold_5 +0.0429 +/- 0.0161, vs hold_6 +0.0176 +/- 0.0274, vs flip -0.0015 +/- 0.0031, and once the 24-way search is corrected for, family-wise p - against hold_5 and - against flip - it clears neither at 5%. The fixed reference points are hold_5 +0.1325 (win 0.75), hold_6 +0.1577 and flip +0.1768 (win 0.91); the ceiling `oracle` is +0.3590, and the best ratio variant captures 0.488 of it against 0.493 for the best baseline (n/a where the policy's own mean is not positive).

## 3.5 Does the winner survive out of sample?

The out-of-sample test. Sort the cell's rows by slot `s`, pick the argmax over the 24 ratio variants on the earlier half, and measure THAT variant on the later half against hold_5 and against flip. `repeats` says whether the same variant is also the later half's argmax. Nothing else in this file is out of sample.

| lane | cell | rollup | n | train | test | best ratio on the earlier half | best on the later half | repeats | test d vs hold_5 | test d vs hold_6 | test d vs flip |
|---|---|:--:|---:|---:|---:|---|---|:--:|---:|---:|---:|
| C | good |  | 1127 | 563 | 564 | `ratio_hold6_a` | `ratio_g_b` | no | -0.0039 +/- 0.0037 | -0.0003 +/- 0.0029 | -0.0041 +/- 0.0068 |
| C | mid |  | 221 | 110 | 111 | `ratio_full_a` | `ratio_full_a` | YES | +0.0063 +/- 0.0014 | +0.0078 +/- 0.0014 | +0.0066 +/- 0.0024 |
| C | unknown |  | 785 | 392 | 393 | `ratio_two_a` | `ratio_two_b` | no | +0.0021 +/- 0.0038 | +0.0024 +/- 0.0036 | +0.0044 +/- 0.0055 |
| C | bad |  | 716 | 358 | 358 | `ratio_hold6_a` | `ratio_two_a` | no | +0.0002 +/- 0.0025 | +0.0027 +/- 0.0011 | -0.0008 +/- 0.0056 |
| C | all | yes | 2849 | 1424 | 1425 | `ratio_full_a` | `ratio_cum_a` | no | +0.0005 +/- 0.0023 | +0.0028 +/- 0.0021 | +0.0004 +/- 0.0032 |
| W | hot.2-3 |  | 372 | 186 | 186 | `ratio_prop_b` | `ratio_hold6_b` | no | +0.0074 +/- 0.0063 | +0.0122 +/- 0.0074 | -0.0060 +/- 0.0029 |
| W | hot.3-5 |  | 149 | 74 | 75 | `ratio_full_b` | `ratio_g_a` | no | +0.0271 +/- 0.0151 | -0.0061 +/- 0.0286 | -0.0068 +/- 0.0035 |
| W | hot.all | yes | 551 | 275 | 276 | `ratio_cum_b` | `ratio_level_50_b` | no | +0.0143 +/- 0.0065 | +0.0088 +/- 0.0098 | -0.0046 +/- 0.0017 |
| W | cold.2-3 |  | 2167 | 1083 | 1084 | `ratio_hold6_b` | `ratio_level_60_b` | no | +0.0045 +/- 0.0024 | +0.0062 +/- 0.0028 | -0.0040 +/- 0.0015 |
| W | cold.3-5 |  | 716 | 358 | 358 | `ratio_full_r05_b` | `ratio_level_60_b` | no | +0.0119 +/- 0.0040 | +0.0125 +/- 0.0045 | -0.0034 +/- 0.0015 |
| W | cold.>=5 |  | 146 | 73 | 73 | `ratio_hold6_a` | `ratio_hold6_a` | YES | +0.0212 +/- 0.0134 | +0.0139 +/- 0.0127 | +0.0175 +/- 0.0391 |
| W | cold.all | yes | 3029 | 1514 | 1515 | `ratio_level_50_b` | `ratio_level_60_b` | no | +0.0082 +/- 0.0029 | +0.0092 +/- 0.0032 | -0.0015 +/- 0.0007 |

Reading: over the 12 distinct row-sets the variant chosen on the earlier half beats `hold_5` on the later half by more than one clustered standard error in **8**, beats `flip` in **1** and is beaten by `flip` in **6**; the identity of the winner replicates in only **2** of 12 (`C.mid` ratio_full_a, `W.cold.>=5` ratio_hold6_a). A family whose best member cannot be identified from one half of the data, and whose out-of-sample edge is against the wrong fixed hold rather than against the flip, is not a rule; it is a substitute for a badly chosen hold.

## 4. The two structural questions

### 4.1 How often does the ratio decline while the net flow is still positive?

That is the only situation in which the user's rule can differ from the flow rule the engine already runs: when the net flow is non-positive the flow rule is already out.

Two populations are given for every counter, because they are not the same rows: **all rows** (56,229) is every trigger the recorder wrote, and **simulated rows** (6,429) is the subset every table in sections 1-3 actually prices (lane C in full, lane W only age >= 1 and trigger >= 2 SOL). Section 0.1 reasons about the second column.

**all rows** - 56,229 rows, 562,290 row-slots (k = 1..10, before any exit); 27.2% carry a positive net flow and 53.7% carry no flow at all.

| convention | slots declining | declining AND net > 0 | share of declines that are net-positive | share of net-positive slots that decline |
|---|---:|---:|---:|---:|
| `_a` | 15.4% | 3.2% | 20.7% | 11.7% |
| `_b` | 69.1% | 3.2% | 4.6% | 11.7% |

**simulated rows** - 6,429 rows, 64,290 row-slots (k = 1..10, before any exit); 25.2% carry a positive net flow and 58.9% carry no flow at all.

| convention | slots declining | declining AND net > 0 | share of declines that are net-positive | share of net-positive slots that decline |
|---|---:|---:|---:|---:|
| `_a` | 13.8% | 3.0% | 21.9% | 11.9% |
| `_b` | 72.6% | 3.0% | 4.1% | 11.9% |

Which slot each rule fires on first, under two readings of the flow rule. `net leg only` is the first k with `net_lam_k <= 0`; `full flow rule` is the `flow` policy this document defines - net <= 0, OR an end price at or below 0.90 x the running peak, OR the k = 10 deadline - and under it the flow rule always fires by k = 10, so `ratio only` and `neither` are empty by construction. The price leg is read off the row's own end prices without our fill's impact, because this counter is position-free.

| population | flow rule read as | convention | rows | ratio fires first | same slot | flow fires first | ratio only | flow only | neither |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| all | net leg only | `_a` | 56,229 | 4,775 | 10,756 | 23,298 | 28 | 17,369 | 3 |
| all | net leg only | `_b` | 56,229 | 4,775 | 47,238 | 4,182 | 28 | 3 | 3 |
| all | full flow rule | `_a` | 56,229 | 4,670 | 10,763 | 23,424 | 0 | 17,372 | 0 |
| all | full flow rule | `_b` | 56,229 | 4,670 | 47,194 | 4,359 | 0 | 6 | 0 |
| simulated | net leg only | `_a` | 6,429 | 455 | 1,087 | 2,424 | 4 | 2,459 | 0 |
| simulated | net leg only | `_b` | 6,429 | 455 | 5,661 | 309 | 4 | 0 | 0 |
| simulated | full flow rule | `_a` | 6,429 | 439 | 1,089 | 2,442 | 0 | 2,459 | 0 |
| simulated | full flow rule | `_b` | 6,429 | 439 | 5,654 | 336 | 0 | 0 | 0 |

Reading (on the simulated rows, the population every table prices): a slot with a positive net flow always has flow in it, so the two conventions can only differ on empty slots and the answer to the question is the same under both - **3.0% of the row-slots have a declining ratio while the net flow is still positive**, which is 11.9% of every net-positive slot, 21.9% of the declines under `_a` and 4.1% of them under `_b`. At row level the ratio rule fires strictly before the flow rule on 439 of 6,429 rows (6.8%) under `_a` and 439 (6.8%) under `_b` when the flow rule is read in full; against the net leg alone the same figure is 459 (7.1%), which is why the net-leg-only column overstates the disagreement - it forgets that the flow rule also sells on a 10% drawdown and at k = 10. Those rows are the only ones on which the user's rule can act where the engine's flow rule would not. Everywhere else the ratio rule is either the same decision (1,089 rows under `_a`, 5,654 under `_b`) or the later one (4,901 rows under `_a`, 336 under `_b`): `_a` is a slower flow rule, `_b` is very nearly the flow rule itself.

### 4.2 How much of the oracle ceiling does each family capture?

capture = mean(policy) / mean(oracle) on the same rows; the oracle is the best single end-of-slot sale inside k = 0..20 with our own fill priced in, i.e. the ceiling a perfect-foresight single exit reaches

**capture is published only where the policy's own mean is positive.** Where a policy loses money, mean(policy) / mean(oracle) is a negative number and is not a share of a ceiling - it is printed `n/a`, and the means are what should be read instead. In cells where every policy loses, this section's ranking of families carries no information at all.

| lane | cell | combo | n | oracle | best ratio | mean | capture | best baseline | mean | capture | flip | flow | hold_5 |
|---|---|---|---:|---:|---|---:|---:|---|---:|---:|---:|---:|---:|
| C | good | s1_p1 | 1127 | +0.1954 | `ratio_hold6_a` | +0.0404 | 0.207 | `hold_5` | +0.0450 | 0.230 | 0.202 | 0.193 | 0.230 |
| C | good | s1_p0 | 1127 | +0.4842 | `ratio_hold6_b` | +0.2887 | 0.596 | `hold_5` | +0.2926 | 0.604 | 0.585 | 0.590 | 0.604 |
| C | good | s3_p1 | 1127 | +0.1777 | `ratio_hold6_b` | +0.0361 | 0.203 | `hold_5` | +0.0401 | 0.226 | 0.200 | 0.192 | 0.226 |
| C | good | s3_p0 | 1127 | +0.4335 | `ratio_hold6_b` | +0.2597 | 0.599 | `hold_5` | +0.2628 | 0.606 | 0.591 | 0.593 | 0.606 |
| C | mid | s1_p1 | 221 | +0.0793 | `ratio_full_a` | +0.0123 | 0.156 | `hold_4` | +0.0051 | 0.065 | n/a | n/a | 0.065 |
| C | mid | s1_p0 | 221 | +0.1131 | `ratio_full_a` | +0.0437 | 0.387 | `hold_4` | +0.0362 | 0.320 | 0.252 | 0.260 | 0.319 |
| C | mid | s3_p1 | 221 | +0.0713 | `ratio_full_a` | +0.0102 | 0.143 | `hold_4` | +0.0037 | 0.052 | n/a | n/a | 0.051 |
| C | mid | s3_p0 | 221 | +0.1018 | `ratio_full_a` | +0.0388 | 0.381 | `hold_4` | +0.0320 | 0.314 | 0.247 | 0.255 | 0.313 |
| C | unknown | s1_p1 | 785 | +0.0901 | `ratio_two_a` | +0.0251 | 0.279 | `hold_8` | +0.0223 | 0.248 | 0.130 | 0.146 | 0.209 |
| C | unknown | s1_p0 | 785 | +0.9177 | `ratio_two_a` | +0.8341 | 0.909 | `hold_8` | +0.8335 | 0.908 | 0.893 | 0.895 | 0.902 |
| C | unknown | s3_p1 | 785 | +0.0815 | `ratio_two_a` | +0.0219 | 0.269 | `hold_8` | +0.0197 | 0.242 | 0.125 | 0.141 | 0.203 |
| C | unknown | s3_p0 | 785 | +0.7496 | `ratio_two_a` | +0.6753 | 0.901 | `hold_8` | +0.6749 | 0.900 | 0.884 | 0.887 | 0.894 |
| C | bad | s1_p1 | 716 | +0.0225 | `ratio_two_a` | -0.0188 | n/a | `hold_6_lead` | -0.0196 | n/a | n/a | n/a | n/a |
| C | bad | s1_p0 | 716 | +0.0453 | `ratio_two_a` | +0.0011 | 0.023 | `hold_6_lead` | -0.0000 | n/a | n/a | n/a | n/a |
| C | bad | s3_p1 | 716 | +0.0194 | `ratio_two_a` | -0.0186 | n/a | `hold_6_lead` | -0.0191 | n/a | n/a | n/a | n/a |
| C | bad | s3_p0 | 716 | +0.0399 | `ratio_two_a` | -0.0005 | n/a | `hold_6_lead` | -0.0011 | n/a | n/a | n/a | n/a |
| C | all | s1_p1 | 2849 | +0.1139 | `ratio_full_a` | +0.0178 | 0.156 | `hold_5` | +0.0183 | 0.161 | 0.118 | 0.115 | 0.161 |
| C | all | s1_p0 | 2849 | +0.4646 | `ratio_level_50_a` | +0.3451 | 0.743 | `hold_5` | +0.3465 | 0.746 | 0.732 | 0.734 | 0.746 |
| C | all | s3_p1 | 2849 | +0.1031 | `ratio_full_a` | +0.0154 | 0.149 | `hold_5` | +0.0158 | 0.153 | 0.113 | 0.111 | 0.153 |
| C | all | s3_p0 | 2849 | +0.3960 | `ratio_level_50_a` | +0.2896 | 0.731 | `hold_5` | +0.2907 | 0.734 | 0.721 | 0.723 | 0.734 |
| W | hot.2-3 | s1_p1 | 372 | +0.2429 | `ratio_level_50_b` | +0.1232 | 0.507 | `flip` | +0.1252 | 0.516 | 0.516 | 0.502 | 0.460 |
| W | hot.2-3 | s3_p1 | 372 | +0.2256 | `ratio_level_50_b` | +0.1148 | 0.509 | `flip` | +0.1168 | 0.518 | 0.518 | 0.503 | 0.461 |
| W | hot.3-5 | s1_p1 | 149 | +0.2692 | `ratio_g_a` | +0.0957 | 0.356 | `flip` | +0.0980 | 0.364 | 0.364 | 0.356 | 0.241 |
| W | hot.3-5 | s3_p1 | 149 | +0.2517 | `ratio_level_50_b` | +0.0894 | 0.355 | `flip` | +0.0917 | 0.364 | 0.364 | 0.356 | 0.240 |
| W | hot.>=5 | s1_p1 | 30 | +0.1671 | `ratio_chunk_50_b` | +0.0862 | 0.516 | `flip` | +0.0897 | 0.537 | 0.537 | 0.425 | 0.469 |
| W | hot.>=5 | s3_p1 | 30 | +0.1587 | `ratio_chunk_50_b` | +0.0828 | 0.522 | `flip` | +0.0851 | 0.536 | 0.536 | 0.426 | 0.469 |
| W | hot.all | s1_p1 | 551 | +0.2459 | `ratio_level_50_b` | +0.1136 | 0.462 | `flip` | +0.1159 | 0.471 | 0.471 | 0.456 | 0.396 |
| W | hot.all | s3_p1 | 551 | +0.2290 | `ratio_level_50_b` | +0.1061 | 0.463 | `flip` | +0.1083 | 0.473 | 0.473 | 0.457 | 0.396 |
| W | cold.2-3 | s1_p1 | 2167 | +0.0882 | `ratio_level_50_b` | +0.0022 | 0.025 | `flow` | +0.0019 | 0.021 | n/a | 0.021 | n/a |
| W | cold.2-3 | s3_p1 | 2167 | +0.0825 | `ratio_level_50_b` | +0.0017 | 0.021 | `flow` | +0.0014 | 0.017 | n/a | 0.017 | n/a |
| W | cold.3-5 | s1_p1 | 716 | +0.0945 | `ratio_cum_b` | -0.0009 | n/a | `flip` | +0.0007 | 0.007 | 0.007 | n/a | n/a |
| W | cold.3-5 | s3_p1 | 716 | +0.0889 | `ratio_cum_b` | -0.0011 | n/a | `flip` | +0.0004 | 0.005 | 0.005 | n/a | n/a |
| W | cold.>=5 | s1_p1 | 146 | +0.1652 | `ratio_hold6_a` | +0.0437 | 0.265 | `hold_6` | +0.0397 | 0.240 | 0.185 | 0.188 | 0.234 |
| W | cold.>=5 | s3_p1 | 146 | +0.1548 | `ratio_hold6_a` | +0.0404 | 0.261 | `hold_6` | +0.0365 | 0.236 | 0.186 | 0.189 | 0.230 |
| W | cold.all | s1_p1 | 3029 | +0.0934 | `ratio_level_50_b` | +0.0025 | 0.027 | `flow` | +0.0021 | 0.023 | 0.009 | 0.023 | n/a |
| W | cold.all | s3_p1 | 3029 | +0.0875 | `ratio_level_50_b` | +0.0021 | 0.024 | `flow` | +0.0017 | 0.020 | 0.006 | 0.020 | n/a |

### 4.3 What the hard exits themselves fire on

**all rows** - over 562,290 row-slots, 15,700 carry a creator sell and 1,807 of those (11.5%) are below 0.5 SOL, so reading the brief's creator-sell exit literally (any sell) rather than at the engine's rug threshold matters on a minority of the sells; `ratio_full_r05` is the same policy at >= 0.5 SOL and prices that choice in every table. 8,963 row-slots carry a lead sell of at least 0.5 SOL.

**simulated rows** - over 64,290 row-slots, 1,979 carry a creator sell and 216 of those (10.9%) are below 0.5 SOL, so reading the brief's creator-sell exit literally (any sell) rather than at the engine's rug threshold matters on a minority of the sells; `ratio_full_r05` is the same policy at >= 0.5 SOL and prices that choice in every table. 1,986 row-slots carry a lead sell of at least 0.5 SOL.

## 5. Head to head: the best ratio variant against hold_5 and against flip, in every cell

`disj` marks the cells the section 0.1 counts are taken over: the canonical combo of a non-rollup cell. The other rows are the same rows at another size / fill position, or a union of cells already listed. `p_fw` are the family-wise sign-flip p-values that correct for the 24-variant search; `oos` is the split-half out-of-sample paired difference of the variant chosen on the earlier half. All +/- are clustered standard errors.

| lane | cell | combo | disj | n | leader | mean | within 2 SE | best ratio | mean | vs hold_5 | vs flip | p_fw h5 | p_fw flip | oos vs h5 | oos vs flip |
|---|---|---|:--:|---:|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|
| C | good | s1_p1 | * | 1127 | `hold_5` | +0.0450 | 25/31 | `ratio_hold6_a` | +0.0404 | -0.0046 +/- 0.0026 | +0.0010 +/- 0.0052 | 0.998 | 0.776 | -0.0039 +/- 0.0037 | -0.0041 +/- 0.0068 |
| C | good | s1_p0 |  | 1127 | `hold_5` | +0.2926 | 27/31 | `ratio_hold6_b` | +0.2887 | -0.0039 +/- 0.0056 | +0.0053 +/- 0.0076 | 0.982 | 0.485 | -0.0014 +/- 0.0070 | +0.0046 +/- 0.0135 |
| C | good | s3_p1 |  | 1127 | `hold_5` | +0.0401 | 28/31 | `ratio_hold6_b` | +0.0361 | -0.0040 +/- 0.0042 | +0.0006 +/- 0.0033 | 0.992 | 0.791 | -0.0035 +/- 0.0034 | -0.0043 +/- 0.0063 |
| C | good | s3_p0 |  | 1127 | `hold_5` | +0.2628 | 30/31 | `ratio_hold6_b` | +0.2597 | -0.0031 +/- 0.0051 | +0.0036 +/- 0.0062 | 0.966 | 0.483 | -0.0010 +/- 0.0063 | +0.0022 +/- 0.0107 |
| C | mid | s1_p1 | * | 221 | `ratio_full_a` | +0.0123 | 6/31 | `ratio_full_a` | +0.0123 | +0.0072 +/- 0.0021 | +0.0146 +/- 0.0043 | 0.088 | 0.087 | +0.0063 +/- 0.0014 | +0.0066 +/- 0.0024 |
| C | mid | s1_p0 |  | 221 | `ratio_full_a` | +0.0437 | 6/31 | `ratio_full_a` | +0.0437 | +0.0076 +/- 0.0025 | +0.0152 +/- 0.0052 | 0.084 | 0.125 | +0.0064 +/- 0.0014 | +0.0063 +/- 0.0024 |
| C | mid | s3_p1 |  | 221 | `ratio_full_a` | +0.0102 | 6/31 | `ratio_full_a` | +0.0102 | +0.0066 +/- 0.0019 | +0.0131 +/- 0.0040 | 0.097 | 0.093 | +0.0057 +/- 0.0013 | +0.0059 +/- 0.0022 |
| C | mid | s3_p0 |  | 221 | `ratio_full_a` | +0.0388 | 6/31 | `ratio_full_a` | +0.0388 | +0.0069 +/- 0.0023 | +0.0136 +/- 0.0047 | 0.090 | 0.127 | +0.0058 +/- 0.0013 | +0.0056 +/- 0.0022 |
| C | unknown | s1_p1 | * | 785 | `ratio_two_a` | +0.0251 | 15/31 | `ratio_two_a` | +0.0251 | +0.0063 +/- 0.0037 | +0.0134 +/- 0.0046 | 0.223 | 0.006 | +0.0021 +/- 0.0038 | +0.0044 +/- 0.0055 |
| C | unknown | s1_p0 |  | 785 | `ratio_two_a` | +0.8341 | 26/31 | `ratio_two_a` | +0.8341 | +0.0059 +/- 0.0062 | +0.0145 +/- 0.0071 | 0.624 | 0.071 | +0.0043 +/- 0.0054 | +0.0070 +/- 0.0073 |
| C | unknown | s3_p1 |  | 785 | `ratio_two_a` | +0.0219 | 16/31 | `ratio_two_a` | +0.0219 | +0.0054 +/- 0.0034 | +0.0118 +/- 0.0042 | 0.276 | 0.007 | +0.0017 +/- 0.0035 | +0.0036 +/- 0.0051 |
| C | unknown | s3_p0 |  | 785 | `ratio_two_a` | +0.6753 | 27/31 | `ratio_two_a` | +0.6753 | +0.0049 +/- 0.0054 | +0.0124 +/- 0.0062 | 0.642 | 0.069 | +0.0033 +/- 0.0048 | +0.0054 +/- 0.0065 |
| C | bad | s1_p1 | * | 716 | `ratio_two_a` | -0.0188 | 28/31 | `ratio_two_a` | -0.0188 | +0.0014 +/- 0.0025 | +0.0017 +/- 0.0045 | 0.668 | 0.834 | +0.0002 +/- 0.0025 | -0.0008 +/- 0.0056 |
| C | bad | s1_p0 |  | 716 | `ratio_two_a` | +0.0011 | 30/31 | `ratio_two_a` | +0.0011 | +0.0019 +/- 0.0027 | +0.0018 +/- 0.0052 | 0.634 | 0.847 | +0.0007 +/- 0.0027 | -0.0009 +/- 0.0064 |
| C | bad | s3_p1 |  | 716 | `ratio_two_a` | -0.0186 | 30/31 | `ratio_two_a` | -0.0186 | +0.0011 +/- 0.0022 | +0.0011 +/- 0.0043 | 0.712 | 0.870 | +0.0002 +/- 0.0023 | -0.0010 +/- 0.0050 |
| C | bad | s3_p0 |  | 716 | `ratio_two_a` | -0.0005 | 30/31 | `ratio_two_a` | -0.0005 | +0.0014 +/- 0.0024 | +0.0011 +/- 0.0049 | 0.676 | 0.885 | +0.0006 +/- 0.0024 | -0.0011 +/- 0.0057 |
| C | all | s1_p1 |  | 2849 | `hold_5` | +0.0183 | 22/31 | `ratio_full_a` | +0.0178 | -0.0005 +/- 0.0019 | +0.0043 +/- 0.0026 | 0.932 | 0.137 | +0.0005 +/- 0.0023 | +0.0004 +/- 0.0032 |
| C | all | s1_p0 |  | 2849 | `hold_5` | +0.3465 | 26/31 | `ratio_level_50_a` | +0.3451 | -0.0015 +/- 0.0025 | +0.0051 +/- 0.0042 | 0.978 | 0.296 | -0.0011 +/- 0.0021 | +0.0010 +/- 0.0062 |
| C | all | s3_p1 |  | 2849 | `hold_5` | +0.0158 | 26/31 | `ratio_full_a` | +0.0154 | -0.0003 +/- 0.0018 | +0.0037 +/- 0.0024 | 0.912 | 0.159 | +0.0007 +/- 0.0021 | +0.0003 +/- 0.0030 |
| C | all | s3_p0 |  | 2849 | `hold_5` | +0.2907 | 29/31 | `ratio_level_50_a` | +0.2896 | -0.0011 +/- 0.0022 | +0.0041 +/- 0.0036 | 0.969 | 0.338 | -0.0010 +/- 0.0018 | -0.0001 +/- 0.0051 |
| W | hot.2-3 | s1_p1 | * | 372 | `flip` | +0.1252 | 14/31 | `ratio_level_50_b` | +0.1232 | +0.0114 +/- 0.0052 | -0.0020 +/- 0.0038 | 0.025 | 0.969 | +0.0074 +/- 0.0063 | -0.0060 +/- 0.0029 |
| W | hot.2-3 | s3_p1 |  | 372 | `flip` | +0.1168 | 17/31 | `ratio_level_50_b` | +0.1148 | +0.0108 +/- 0.0049 | -0.0020 +/- 0.0036 | 0.024 | 0.975 | +0.0081 +/- 0.0060 | -0.0044 +/- 0.0028 |
| W | hot.3-5 | s1_p1 | * | 149 | `flip` | +0.0980 | 18/31 | `ratio_g_a` | +0.0957 | +0.0307 +/- 0.0130 | -0.0023 +/- 0.0101 | 0.001 | 0.973 | +0.0271 +/- 0.0151 | -0.0068 +/- 0.0035 |
| W | hot.3-5 | s3_p1 |  | 149 | `flip` | +0.0917 | 16/31 | `ratio_level_50_b` | +0.0894 | +0.0290 +/- 0.0112 | -0.0023 +/- 0.0028 | 0.002 | 0.995 | +0.0258 +/- 0.0144 | -0.0064 +/- 0.0033 |
| W | hot.>=5 | s1_p1 | * | 30 | `flip` | +0.0897 | 29/31 | `ratio_chunk_50_b` | +0.0862 | +0.0078 +/- 0.0109 | -0.0035 +/- 0.0039 | 0.528 | 0.981 | - | - |
| W | hot.>=5 | s3_p1 |  | 30 | `flip` | +0.0851 | 29/31 | `ratio_chunk_50_b` | +0.0828 | +0.0083 +/- 0.0103 | -0.0023 +/- 0.0037 | 0.485 | 0.978 | - | - |
| W | hot.all | s1_p1 |  | 551 | `flip` | +0.1159 | 9/31 | `ratio_level_50_b` | +0.1136 | +0.0163 +/- 0.0051 | -0.0023 +/- 0.0027 | 0.001 | 0.995 | +0.0143 +/- 0.0065 | -0.0046 +/- 0.0017 |
| W | hot.all | s3_p1 |  | 551 | `flip` | +0.1083 | 11/31 | `ratio_level_50_b` | +0.1061 | +0.0154 +/- 0.0048 | -0.0022 +/- 0.0026 | 0.001 | 0.996 | +0.0135 +/- 0.0061 | -0.0043 +/- 0.0016 |
| W | cold.2-3 | s1_p1 | * | 2167 | `ratio_level_50_b` | +0.0022 | 11/31 | `ratio_level_50_b` | +0.0022 | +0.0050 +/- 0.0023 | +0.0033 +/- 0.0018 | 0.024 | 0.041 | +0.0045 +/- 0.0024 | -0.0040 +/- 0.0015 |
| W | cold.2-3 | s3_p1 |  | 2167 | `ratio_level_50_b` | +0.0017 | 11/31 | `ratio_level_50_b` | +0.0017 | +0.0048 +/- 0.0021 | +0.0031 +/- 0.0016 | 0.018 | 0.039 | +0.0043 +/- 0.0022 | -0.0038 +/- 0.0014 |
| W | cold.3-5 | s1_p1 | * | 716 | `flip` | +0.0007 | 3/31 | `ratio_cum_b` | -0.0009 | +0.0099 +/- 0.0037 | -0.0016 +/- 0.0015 | 0.004 | 0.999 | +0.0119 +/- 0.0040 | -0.0034 +/- 0.0015 |
| W | cold.3-5 | s3_p1 |  | 716 | `flip` | +0.0004 | 3/31 | `ratio_cum_b` | -0.0011 | +0.0093 +/- 0.0035 | -0.0015 +/- 0.0014 | 0.004 | 0.999 | +0.0112 +/- 0.0038 | -0.0032 +/- 0.0014 |
| W | cold.>=5 | s1_p1 | * | 146 | `ratio_hold6_a` | +0.0437 | 28/31 | `ratio_hold6_a` | +0.0437 | +0.0050 +/- 0.0080 | +0.0131 +/- 0.0200 | 0.677 | 0.667 | +0.0212 +/- 0.0134 | +0.0175 +/- 0.0391 |
| W | cold.>=5 | s3_p1 |  | 146 | `ratio_hold6_a` | +0.0404 | 28/31 | `ratio_hold6_a` | +0.0404 | +0.0048 +/- 0.0077 | +0.0116 +/- 0.0182 | 0.667 | 0.677 | +0.0202 +/- 0.0130 | +0.0151 +/- 0.0355 |
| W | cold.all | s1_p1 |  | 3029 | `ratio_level_50_b` | +0.0025 | 11/31 | `ratio_level_50_b` | +0.0025 | +0.0053 +/- 0.0022 | +0.0017 +/- 0.0013 | 0.008 | 0.189 | +0.0082 +/- 0.0029 | -0.0015 +/- 0.0007 |
| W | cold.all | s3_p1 |  | 3029 | `ratio_level_50_b` | +0.0021 | 9/31 | `ratio_level_50_b` | +0.0021 | +0.0050 +/- 0.0021 | +0.0015 +/- 0.0012 | 0.005 | 0.194 | +0.0079 +/- 0.0027 | -0.0014 +/- 0.0006 |

Reading: over the 10 disjoint non-provisional cells the best ratio variant is the cell argmax in 5, is more than one clustered standard error ahead of hold_5 in 6 and of flip in 3, and behind them in 1 and 1 - but every one of those marks is the maximum of a 24-way search judged at a one-comparison bar. Corrected, the family clears 5% family-wise against hold_5 in 6 of the 13 distinct row-sets and against flip in 2. 10 of the 10 disjoint cells have at least one other policy inside 2 clustered standard errors of the argmax, so in those the answer is the tied set and not the winner.

## 6. Definitions

- **arithmetic** - study_v3.py verbatim: FEE 0.0125 per side, TIP_BUY 0.0011, TIP_SELL 0.001, BASE 0.000005 per signature, unit = original_tokens // 100 (chunk floor 5%), and the live constant-product price K = vs_end_k x vt_end_k, vs_live = vs_end_k + s_net - out_gross, vt_live = K // vs_live. Every flow test reads the row's integer lamports
- **baselines** - flip = sell at the end of s+1; hold_k = sell everything at the end of s+k and nothing else; hold_6_lead = hold_6 with the lead-sell exit armed for k = 1..5; flow = the engine's (sell all on the first slot with net_lam_k <= 0, or price <= 0.90 x peak, or k = 10); oracle = the best single end-of-slot sale inside k = 0..20, the ceiling. None of the ratio policies carries flowx's fill-slot rules (no quick chunk, no G < 0.5 flip) except ratio_g's arming gate
- **best_ratio** - the argmax of the 24 ratio variants INSIDE the cell. It is selected to be the cell's maximum, so its mean, its paired differences and its 1-SE marks are the maximum of a 24-way search and are biased upward - the winner's curse. Judge it by `p_familywise_*` and by the `split_half` block, never by the 1-SE marks
- **capture** - capture = mean(policy) / mean(oracle) on the same rows, reported ONLY when both means are positive. Where the policy loses money the ratio is negative and is not a share of a ceiling, so it is published as null and printed as n/a rather than as a negative share
- **cells** - mean, win rate, p10 / p50 / p90, n, capture (see `capture`), se, and the paired difference against hold_5 and against flip (d, its iid standard error, its mint/creator-clustered standard error, and the share of rows where the policy is ahead)
- **convention_a** - _a: carry the previous slot's ratio forward. An empty slot repeats the last known ratio, so it is neither a decline nor a rise. Before any slot with flow the ratio has no value and no decline can fire
- **convention_b** - _b: an empty slot is a decline (stagnation is bad news). For the sizing rules (ratio_prop, ratio_level_*, ratio_hold6) an empty slot counts as r_k = 0; the previous ratio is still the last known one
- **hard_exits** - every ratio policy also sells everything on the first slot k = 1..10 with lead_sell_lam_k >= 500,000,000 (0.5 SOL), or creator_sell_lam_k > 0 (the row's creator sell, taken literally as the brief asks; the engine's own rug rule uses >= 0.5 SOL instead, and ratio_full_r05 is the same policy under that threshold so the choice can be priced), or an end price <= 0.90 x the running peak (peak seeded with the entry price and the fill slot's end), and unconditionally at k = 10. ratio_hold6 is the stated exception: a 6-slot hold with the lead-sell exit only
- **money** - SOL of profit per 1 SOL of position, net of the fees and tips above, with our own fill priced into every later price on the constant product
- **p_familywise** - a sign-flip permutation test that corrects for exactly that search. Statistic: max over the 24 ratio variants of the paired t against the reference. Under the null that a row's paired difference is symmetric about zero, flipping its sign leaves the distribution unchanged, and sum(d_i^2) is invariant under a flip, so only sum(s_i d_i) moves. p_familywise = (1 + #{draws with max-t >= observed}) / (1 + draws), 1000 draws, seed 20260910. It answers: could the BEST of the 24 variants look this good by chance?
- **positions** - lane C position 1 = the fill behind the lead's affiliated run, position 0 = directly behind the lead and ahead of its side wallets; lane W position 1. Sizes 1 and 3 SOL
- **r_k** - r_k = buys_lam_k / (buys_lam_k + sells_lam_k), the non-affiliated other wallets' flow of slot k, netted per wallet inside the slot as the schema does. A slot with buys_lam_k + sells_lam_k == 0 is undefined
- **ratio_chunk_X** - on each declining slot sell X% of the ORIGINAL token amount (X x unit tokens, unit = original // 100, floor 5%), keep the rest
- **ratio_cum** - the cumulative ratio R_k = sum(buys_lam_0..k) / sum(buys_lam_0..k + sells_lam_0..k) with the same decline rule as ratio_full; under _b a slot with no flow of its own is a decline
- **ratio_full** - sell everything on the first slot k >= 1 with r_k < r_{k-1}
- **ratio_full_r05** - ratio_full with the creator-sell hard exit at >= 0.5 SOL (the engine's rug threshold) instead of > 0; the gap between it and ratio_full is the price of reading the brief's creator-sell exit literally
- **ratio_g** - ratio_chunk_40, armed only when G_lam >= 1e9 (at least 1 SOL landed behind our fill in the fill slot); otherwise flip
- **ratio_hold6** - hold six slots with the lead-sell exit, but sell everything early when r_k < 0.5 in two consecutive slots (the pair may include the fill slot)
- **ratio_level_L** - sell everything on the first slot whose r_k is below L/100, whatever the previous slot did
- **ratio_prop** - on a declining slot sell pct = round(100 x (r_{k-1} - r_k)) percent of the original amount, clipped to [5, 100]; under _b an empty slot is r_k = 0, so pct = round(100 x r_{k-1})
- **ratio_two** - sell everything only after two consecutive declining slots (one decline sells nothing)
- **row_sets** - the 34-36 cells are not 34-36 independent tests. Each lane-C cell is the same rows at 4 (size, position) combos and each lane-W cell at 2, so a combo is the same rows RE-PRICED, not more data (measured: see row_sets.combo_paired_difference_correlation). On top of that lane C `all` is the union of good/mid/unknown/bad and lane W `hot.all` / `cold.all` are the unions of their size buckets. The counts in section 0.1 are therefore taken over DISJOINT row-sets: the canonical combo s1_p1 only, rollup cells excluded
- **se_cluster** - rows are NOT independent: the same launch is triggered many times, so its per-slot flow vectors - and therefore its paired differences - are shared. Every paired difference carries a CR1 cluster-robust standard error alongside the iid one: se_cluster = sqrt(G/(G-1) x sum_g (sum_{i in g} (d_i - dbar))^2) / n, clustered on the MINT in lane W and on the CREATOR in lane C (lane C has one row per mint but repeat creators). se_cluster is the one every separation and tie decision in this file uses; se is printed only so the two can be compared
- **source** - the live rows written by the running pump_scorer recorder (rows_v3 schema, SPEC.md section 4); every policy is re-simulated from the row's own per-slot vectors
- **split_half** - the out-of-sample test. Sort the cell's rows by slot `s`, pick the argmax over the 24 ratio variants on the earlier half, and measure THAT variant on the later half against hold_5 and against flip. `repeats` says whether the same variant is also the later half's argmax. Nothing else in this file is out of sample
- **tie_set** - n_within_2se_cluster = how many of the other advice policies are NOT separated from the leader at two CLUSTERED standard errors of the PAIRED difference; that is the bar a leader has to clear to be called separated, because the leader is itself the argmax of 31 correlated candidates. n_within_1se is the old one-iid-standard-error count, kept only for comparison. A non-empty tie set means the cell's honest answer is the tied family, not the argmax

## 7. What this means for the engine

### Does the declining-ratio rule beat holding five or six slots?

**In sample the best-of-24 ratio variant is ahead of `hold_5` in 6 of the 10 disjoint cells and of `hold_6` in 6; corrected for its own search it clears a family-wise 5% bar against `hold_5` in 6 of the 13 row-sets, against `hold_6` in 7, against `flip` in 2 and against both `hold_5` and `flip` in 1; out of sample it beats `hold_5` in 8 of 12 row-sets and `flip` in 1, and the 1 row-set that clears both bars in sample is put back behind `flip` by the out-of-sample half, so the answer is still no.** The honest table is short. Over the 13 distinct row-sets, the best of the 24 ratio variants clears a family-wise 5% bar against `hold_5` in 6 - `W.hot.2-3` (n=372, d +0.0114 +/- 0.0052, p_fw 0.025), `W.hot.3-5` (n=149, d +0.0307 +/- 0.0130, p_fw 0.001), `W.hot.all` (n=551, d +0.0163 +/- 0.0051, p_fw 0.001), `W.cold.2-3` (n=2167, d +0.0050 +/- 0.0023, p_fw 0.024), `W.cold.3-5` (n=716, d +0.0099 +/- 0.0037, p_fw 0.004), `W.cold.all` (n=3029, d +0.0053 +/- 0.0022, p_fw 0.008) - and against `hold_6` in 7 - `C.mid`, `C.bad`, `W.hot.2-3`, `W.hot.all`, `W.cold.2-3`, `W.cold.3-5`, `W.cold.all`. Against `flip` it clears that bar in 2 (`C.unknown` p_fw 0.006, `W.cold.2-3` p_fw 0.041), and against hold_5 and flip together in 1. In 5 of those 6 hold_5-beating cells the plain `flip` beats `hold_5` by more than one clustered standard error as well, so what the ratio family is mostly detecting there is that a five-slot hold is the wrong default in that cell - not a signal of its own.

The same question asked without the search: `ratio_hold6_a` is the variant that comes out best in the most disjoint cells (2 of 10), so take it as a PRE-DECLARED policy and score it everywhere without re-choosing. It is then more than one clustered standard error ahead of `hold_5` in 1 of the 10 disjoint cells and behind it in 2; ahead of `flip` in 2 and behind it in 4.

| lane | cell | rollup | n | `ratio_hold6_a` mean | vs hold_5 | vs hold_6 | vs flip |
|---|---|:--:|---:|---:|---:|---:|---:|
| C | good |  | 1127 | +0.0404 | -0.0046 +/- 0.0026 | +0.0000 +/- 0.0020 | +0.0010 +/- 0.0052 |
| C | mid |  | 221 | +0.0037 | -0.0014 +/- 0.0010 | +0.0003 +/- 0.0009 | +0.0059 +/- 0.0043 |
| C | unknown |  | 785 | +0.0196 | +0.0008 +/- 0.0015 | -0.0008 +/- 0.0012 | +0.0079 +/- 0.0034 |
| C | bad |  | 716 | -0.0194 | +0.0008 +/- 0.0016 | +0.0019 +/- 0.0011 | +0.0011 +/- 0.0042 |
| C | all | yes | 2849 | +0.0168 | -0.0015 +/- 0.0012 | +0.0003 +/- 0.0009 | +0.0033 +/- 0.0026 |
| W | hot.2-3 |  | 372 | +0.1135 | +0.0017 +/- 0.0042 | +0.0061 +/- 0.0048 | -0.0117 +/- 0.0058 |
| W | hot.3-5 |  | 149 | +0.0878 | +0.0228 +/- 0.0109 | +0.0050 +/- 0.0156 | -0.0102 +/- 0.0089 |
| W | hot.>=5 |  | 30 | +0.0719 | -0.0065 +/- 0.0084 | -0.0080 +/- 0.0081 | -0.0178 +/- 0.0086 |
| W | hot.all | yes | 551 | +0.1043 | +0.0070 +/- 0.0043 | +0.0050 +/- 0.0053 | -0.0117 +/- 0.0048 |
| W | cold.2-3 |  | 2167 | -0.0029 | -0.0000 +/- 0.0017 | +0.0005 +/- 0.0018 | -0.0018 +/- 0.0024 |
| W | cold.3-5 |  | 716 | -0.0090 | +0.0018 +/- 0.0028 | +0.0018 +/- 0.0031 | -0.0097 +/- 0.0027 |
| W | cold.>=5 |  | 146 | +0.0437 | +0.0050 +/- 0.0080 | +0.0040 +/- 0.0076 | +0.0131 +/- 0.0200 |
| W | cold.all | yes | 3029 | -0.0021 | +0.0006 +/- 0.0015 | +0.0009 +/- 0.0016 | -0.0029 +/- 0.0021 |

### Is any of it separated from noise, or is it all a tie set?

It is a tie set. 10 of the 10 disjoint cells have at least one rival policy within 2 clustered standard errors of the argmax, and across all 36 reported (cell, combo) rows only 0 have a separated leader. Three separate things are inflating any margin that looks real: the leader is the argmax of 31 correlated policies; `best_ratio` is on top of that the argmax of 24 correlated variants chosen inside the same cell it is judged in; and the standard errors were, until this revision, computed as if rows were independent when lane W carries 4.67 rows per mint and lane C 2.44 rows per creator - clustering alone moves the headline best-ratio-vs-hold_5 t-statistic down by a median of 9% and by up to 36%; in 4 of the 34 cells it moves the other way, by as much as 74%, where the differences inside a mint offset each other.

### Does the live data agree with the six-hour study?

Broadly yes on the shape, and it does not overturn `MATH_ENGINE_V3.md` section 4.1. The live rows put the same families on top in the same cells and, like the study, put almost everything in a tie set. The levels are lower here because this is a different (and mostly quieter) stretch of the day and because these cells price the fill at position 1 of the live recorder's rows. Column `study` is the six-hour study's chosen policy for that cell with its mean there.

| lane | cell | n (live) | study_v3 pick | study mean | live mean of that pick | live argmax | live argmax mean | pick inside the live tie set? |
|---|---|---:|---|---:|---:|---|---:|:--:|
| C | good | 1127 | `hold_6_lead` | +0.1453 | +0.0396 | `hold_5` | +0.0450 | yes |
| C | mid | 221 | `flip` | +0.0321 | -0.0022 | `ratio_full_a` | +0.0123 | no |
| C | unknown | 785 | `hold_6_lead` | +0.0420 | +0.0201 | `ratio_two_a` | +0.0251 | yes |
| C | bad | 716 | no position | - | - | `ratio_two_a` | -0.0188 | - |
| W | hot.2-3 | 372 | `hold_8` | +0.1242 | +0.1184 | `flip` | +0.1252 | yes |
| W | hot.3-5 | 149 | `hold_4` | +0.2197 | +0.0804 | `flip` | +0.0980 | yes |
| W | hot.>=5 | 30 | `hold_4` | +0.2197 | +0.0788 | `flip` | +0.0897 | yes |
| W | cold.2-3 | 2167 | `flow` | +0.0477 | +0.0019 | `ratio_level_50_b` | +0.0022 | yes |
| W | cold.3-5 | 716 | `flow` | +0.1021 | -0.0030 | `flip` | +0.0007 | no |
| W | cold.>=5 | 146 | `flow` | +0.1021 | +0.0311 | `ratio_hold6_a` | +0.0437 | yes |

The study's pick is still inside the live tie set in **7 of the 9** cells the study rules on, so nothing here asks the engine to change its exit. Where the live rows are sharper than the study is lane W, where a five-slot hold is clearly the wrong default - `flip`, `flow` and the ratio family all beat it - which is exactly where the ratio family's best family-wise results appear. That agrees with the study's own instruction not to run a fixed hold on a cold lane W trigger of 2-3 SOL; it is not new evidence for the ratio rule.

### What would have to be true for the ratio rule to win?

1. **The decline would have to carry information the net-flow sign does not.** It mostly cannot: on the simulated rows the ratio rule fires strictly before the full flow rule on 6.8% of rows under `_a` and 6.8% under `_b`. On every other row it is the flow rule's decision, or a later one. A rule that can only act on about one row in 15 has to be right by a very large margin on those rows to move a cell mean, and it is not.
2. **One variant would have to be identifiable in advance.** It is not: the best variant of the earlier half is still the best variant of the later half in 2 of 12 row-sets, and the label rotates between level rules, cumulative rules and chunked rules with no pattern. Until a variant is picked on principle rather than by argmax, every number the family produces is a maximum of 24.
3. **The edge would have to be against the flip, not against a badly chosen hold.** Out of sample the chosen variant beats `hold_5` in 8 of 12 row-sets and `flip` in 1. Beating a five-slot hold in lane W is not an achievement; the flip already does it, at one signature and one tip.

### What to measure next as more live rows arrive

- **Count mints, not rows.** Lane W's effective sample is its 766 mints, not its 3,580 rows. The cells worth re-testing are the ones that already have a disjoint row-set and a real n; re-run this file unchanged when lane W has roughly three times the mints it has now and see whether any family-wise p moves below 5% against `flip` rather than against `hold_5`.
- **Score `ratio_hold6_a` (or whatever is pre-declared) and nothing else.** The moment the variant is fixed in advance, the 1-SE bars in the tables become real tests again and the required sample drops by roughly the square of the search width.
- **Keep the split-half as the standing gate.** Section 3.5 is regenerated on every run; a ratio variant is worth a second look only when it is the earlier half's argmax AND still beats `flip` on the later half, in the same cell, twice in a row on different days.
- **Watch the two structural counters in 4.1.** If the share of rows where the ratio rule fires strictly before the full flow rule rises well above its current level, the rule starts to have room to differ from what the engine already does; while it sits near it, no amount of extra data can make the two rules meaningfully different.

### Should it be wired into the scorer's advice?

**No - keep it a research policy.** It is not separated from the flow rule it would replace (4.1), it is not separated from the tie set it sits in (0.1), its only family-wise-significant wins are against a baseline the engine does not use in those cells anyway, and out of sample it loses to a plain flip in 6 of 12 row-sets while beating it in 1. Wiring it in would add 24 tunable variants, a second exit precedence and a per-slot ratio computation to the hot path in exchange for a difference this data cannot distinguish from zero. The engine's current answer - the hold family gated on class and hot in `MATH_ENGINE_V3.md` 4.1, with the lead-sell exit and the flow rule where the hold is wrong - still stands. Leave `ratio_test.py` in the repository as the standing test, re-run it on each new batch of rows, and revisit only if a PRE-DECLARED variant beats `flip` out of sample in a disjoint cell.

