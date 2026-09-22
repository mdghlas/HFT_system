# Math engine v3: creations and tracked wallets, priced behind the side wallets

Companion: `math_engine_v3.json` (every constant and rule of sections 2 to 5 in machine-readable form, each with its provenance tag and the exact path in `docs/study_v3/study_v3.json` or `docs/study_v3/exit_variants.json`, plus the recorder row schema). Predecessors: `MATH_ENGINE_V2.md` (the target's mechanics), `SIGNAL_STUDY_AND_EXECUTION.md` (the first six-hour signal study), `LIVE_SYSTEM_DESIGN.md` (the system this engine has to fit: sections 3, 5 and 7), `ANALYSIS_REPORT.md` section 7 (the target's own exit engine). Study contract and outputs: `docs/study_v3/SPEC.md`, `study_v3.json`, `STUDY_V3_RESULTS.md`, `exit_variants.json`, `EXIT_VARIANTS.md`, `run_meta.json`.

Tags: **[measured]** = computed on the study v3 dataset described below, with `n` on the number; **[proven]** = exact on the target's 48 h dataset or its disassembly; **[math]** = follows from the curve arithmetic and was checked numerically; **[design]** = my proposal, not yet measured.

**Units.** Every figure is **SOL of profit per 1 SOL of position**, net of the 1.25% pump fee per side, a 0.0011 SOL buy tip and 0.001005 SOL per sell, with our own fill's impact carried through every later price on the constant product (`K = vs_end_k × vt_end_k`, `vs_live = vs_end_k + s_net − out_gross`, `vt_live = K // vs_live`). "win" is the share of positions with positive net profit. A figure without `n` does not exist in this document.

**Positions.** `0` = the fill directly behind the lead (the creator's dev buy, or the tracked wallet's buy) and **ahead of its side wallets** — this is the fill `SIGNAL_STUDY_AND_EXECUTION.md` called "+1". `k ≥ 1` = the fill behind the last affiliated buy plus `k − 1` further non-affiliated buys of the same slot. `late` = the end of the trigger slot. When the detector flags nothing, position 1 **is** position 0.

**Dataset.** Six one-hour windows of every successful pump.fun bonding-curve transaction (start slots 443300000 / 443390000 / 443480000 / 443570000 / 443660000 / 443750000; 739,085 trades on 16,116 mints after hygiene). Lane C: 4,614 launches with at least one trade, mayhem mints, decoder-broken mints (608) and trade-less creates (392) dropped. Lane W: 26,917 buys of ≥ 1 SOL by a non-creator on a curve holding ≤ 60 SOL real. Every "prior" feature is walk-forward (only trades with `slot + 5 < s`), no fill and no flow figure reads anything after the fill slot, and the sanity block still reproduces `exit_measure.py`'s dev-trigger figure exactly (n = 2,799, +0.0059, win 23.69%). Numbers quoted from the pre-fix run of the same script are **not** this run's: the hygiene and pricing fixes moved lane C's headline by 2–4× (`fix_impact` in `run_meta.json`).

---

## 1. The short answers

### 1.1 Is a scored creator's launch worth 1, 2 or 3 SOL, and where does it stop paying?

**Worth all three, at the good class, and the per-SOL edge only decays about 5% per extra SOL** [measured].

At the realistic fill — position 1, behind the launcher's side wallets — the `good` class (n = 576) returns **+0.1117 / 65% per SOL at 1 SOL, +0.1065 / 66% at 2 SOL, +0.1011 / 65% at 3 SOL** under a one-slot flip (`lane_C.by_class.good.{1,2,3}.1.flip`). In absolute SOL that is **+0.112 / +0.213 / +0.303 SOL of profit per launch**: size still pays, because the decay per extra SOL (−0.005 per SOL) is far smaller than the extra SOL itself. The same shape holds at every position and in lane W (active × hot ≥ 2 SOL: +0.1143 / +0.1104 / +0.1060 per SOL, n = 494).

**Where it stops paying is a property of the class, not of the size** [measured], flip at 1 SOL:

| class | n | pos 0 | pos 1 | pos 2 | pos 3 | late |
|---|---|---|---|---|---|---|
| good | 576 | +0.3668 / 90% | **+0.1117 / 65%** | +0.0545 / 50% | +0.0265 / 37% | −0.0044 / 23% |
| unknown | 2164 | +0.2361 / 36% | +0.0244 / 24% | +0.0004 / 16% | −0.0078 / 13% | −0.0157 / 9% |
| mid | 195 | +0.1864 / 74% | +0.0321 / 54% | +0.0032 / 31% | −0.0071 / 23% | −0.0153 / 14% |
| all | 4614 | +0.1809 / 42% | +0.0209 / 25% | −0.0006 / 17% | −0.0090 / 13% | −0.0173 / 8% |
| bad | 1679 | +0.0452 / 28% | −0.0161 / 9% | −0.0212 / 5% | −0.0230 / 4% | −0.0241 / 2% |

`lane_C.by_class.<class>.1.<position>.flip`. So: **good pays to position 3 and is flat at the end of the slot; unknown and mid pay to position 1; all-classes stops at position 2; bad never pays at any position.** Under the winning exit (section 4) the good class is still +0.0234 at `late` and +0.0553 at position 3 (`lane_C.by_class.good.1.{3,late}.hold5`), which is the only reason to hold a launch you entered late.

### 1.2 What the side-wallet layout looks like, and what it costs to sit behind it

**Layout** [measured, over the 4,614 lane C launches, computed from `rows_v3.jsonl.gz`]:

- A contiguous affiliated run behind the dev buy exists on **1,404 of 4,614 launches (30.4%)**; on the `good` class 386 of 576 (67.0%); on launches with a dev buy ≥ 0.3 SOL 1,320 of 2,708 (48.7%).
- When the run exists it is **3 wallets at the median** (mean 3.04, p90 5) carrying **4.28 SOL at the median** (mean 6.43, p90 10.9). On the `good` class with a run: 3 wallets (mean 3.23), 4.5 SOL median, p90 11.4.
- It is **not** an atomic bundle: only **0.6%** of runs put a side wallet in the lead's own transaction, **98.9%** are fully contiguous in transaction index, and **1.1%** have a gap. Of the 2,199 launches with any buy behind the lead in the create slot, the first sits at **the very next index in 1,390 (63%)**, at +2 in 11, at +3 or later in 790, in the same transaction in 8.
- Which detector rule flags them: contiguous run 4,240 buys on 1,398 launches, route-and-size twin 2,233 on 825, pre-balance twin 383 on 165, same fee payer 20 on 12. The sells-with-the-lead rule would add 1,038 buys on 513 launches, but it reads up to 30 slots after the fill, so it is kept as a hindsight column only and never places a fill (`side_n_hind`, `last_aff_hind`).

**What it costs to sit behind it** [measured] — the position-0-versus-position-1 decomposition, flip at 1 SOL (`lane_C.position_decomposition`):

| group | n | position 0 | position 1 | cost of the run |
|---|---|---|---|---|
| all | 4614 | +0.1809 / 42% | +0.0209 / 25% | **−0.160** |
| dev buy ≥ 0.3 (the old study's population) | 2708 | **+0.2128 / 61%** | +0.0285 / 33% | −0.184 |
| good | 576 | +0.3668 / 90% | +0.1117 / 65% | −0.255 |

The old study reported **+0.225** at its "+1" on 2,802 launches with a dev buy ≥ 0.3 SOL. On the same population this run reproduces it at **+0.213 / 61% (n = 2,708)** at position 0; the residual is the decoder-broken and trade-less launches this run drops plus the constant-product pricing fix, which costs about **0.011 per SOL** at position 0 where the whole slot buys behind the fill.

**But that number is an auction price, not an available return** [measured]. Split on whether a contiguous run exists at all: on the dev-buy ≥ 0.3 group, position 0 is **+0.019 / 24% on the 1,388 launches with no run** and **+0.416 / 99% on the 1,320 that have one**; lane-wide **+0.008 / 17% (n = 3,210)** against **+0.576 / 98% (n = 1,404)**. The whole creation edge lives on exactly the launches where reaching position 0 means beating a three-wallet contiguous run to the index right after the create. `SIGNAL_STUDY_AND_EXECUTION.md`'s own caveat stands: **treat position 1 as the target and position 0 as the prize of a backrun-bundle auction.** And the position-1 column is a mixture of two depths — on the 70% of lane C rows the detector flags nothing, position 1 *is* position 0 — so only position 0 is a single comparable depth across the two studies.

### 1.3 Do quiet or active mints pay more for a tracked-wallet buy of ≥ 2 SOL, at which size, and what does the age split change?

**Neither: the hot flag is the lane's selector, not quiet-versus-active** [measured]. At ≥ 2 SOL, position 1, 1 SOL, age ≥ 1 (`lane_W.main.<qa>.ge2.<hot>.ge1.1.1.flip`):

| cut | quiet | active |
|---|---|---|
| all wallets | +0.0359 / 34% (n = 1262) | **+0.0563 / 44% (n = 3288)** |
| hot wallet | **+0.1620 / 68% (n = 120)** | +0.1143 / 62% (n = 494) |
| cold wallet | +0.0227 / 31% (n = 1142) | +0.0460 / 41% (n = 2794) |

At the all-wallet cut active leads by +0.020; at the hot cut quiet's point estimate is higher by +0.048 ± 0.038, which is **not a separated difference** at n = 120. What *is* separated is hot against cold: **+0.139 ± 0.036 on quiet (n = 1,262)** and **+0.068 ± 0.015 on active (n = 3,288)**, 4,550 rows in total — 3.9 and 4.4 standard errors, both paired against the cold cell of the *same* context.

**Size**: the paying bucket is **3–5 SOL**, not "bigger is better" [measured, position 1, 1 SOL, age ≥ 1, `lane_W.main`]: active 1–2 +0.020 (n = 12,758), 2–3 +0.023 (n = 2,093), **3–5 +0.129 / 51% (n = 1,034)**, ≥ 5 +0.022 (n = 161); quiet 1–2 +0.018 (n = 4,920), 2–3 +0.017 (n = 915), **3–5 +0.097 / 32% (n = 285)**, ≥ 5 +0.039 (n = 62). Below 3 SOL the edge is within a fee of zero; above 5 SOL the trigger is a wallet buying alone.

**The age split is the fix that changed the lane** [measured]. An age-0 trigger sits inside the mint's own create slot: it is one of lane C's side wallets seen from the other side, and mixing it in diluted every earlier lane W headline. At ≥ 2 SOL with a hot wallet:

| cell | age 0 | age ≥ 1 | age 1–300 | age > 300 | age unknown | all ages |
|---|---|---|---|---|---|---|
| quiet × hot | +0.019 (n=184) | **+0.162 (n=120)** | +0.202 (n=66) | +0.132 (n=31) | +0.088 (n=23)* | +0.075 (n=304) |
| active × hot | +0.034 (n=318) | **+0.114 (n=494)** | +0.119 (n=385) | +0.101 (n=78) | +0.093 (n=31) | +0.083 (n=812) |

(*below 30 rows, provisional.) `lane_W.main.<qa>.ge2.hot.<age>.1.1.flip`. The best band is **1–300 slots old**; mints older than 300 slots and mints created before the window are materially weaker at the all-wallet cut (quiet ≥ 2 SOL: 1–300 +0.089 n = 367, > 300 +0.022 n = 459, unknown +0.006 n = 436).

### 1.4 Which exit wins per lane and class, by how much — and the honest statement

**Fixed 4-to-8-slot holds beat every flow-driven rule in lane C and in the hot lane W cells; at ≥ 2 SOL — in the cold cells and in the pooled lane W population — the flip or the flow leads and no fixed horizon rises above them (W ≥2 active × cold n = 2,794; W ≥2 all n = 4,550)** [measured]. **At ≥ 3 SOL the cold cell reverses**: `hold_8` +0.1112 leads the flip's +0.1036 and the flow's +0.1021 on n = 1,006, inside an 8-policy tie set that still contains both — so the honest word there is *tied*, not "every fixed horizon is below". `W_ge3_quiet_cold`'s argmax is `costfirst_a50` (+0.0726, n = 325), also neither the flip nor the flow. Largest mean among 45 correlated advice policies at 1 SOL, position 1 (`exit_variants.json:headline`):

| group | n | leader | vs `hold5` | vs `flowx` | vs `flip` | not separated from |
|---|---|---|---|---|---|---|
| lane C good | 576 | **hold_6_lead +0.1453 / 57%** | +0.004 ± 0.005 (+0.1418) | +0.030 ± 0.011 (+0.1156) | +0.1117 | 6 of 45 |
| lane C unknown | 2164 | hold_6_lead +0.0420 / 27% | +0.003 ± 0.001 (+0.0389) | +0.016 ± 0.003 (+0.0258) | +0.0244 | 4 of 45 |
| lane C all | 4614 | hold_6_lead +0.0356 / 25% | +0.001 ± 0.001 (+0.0343) | +0.013 ± 0.003 (+0.0221) | +0.0209 | 1 of 45 |
| lane C mid | 195 | trail +0.0429 / 42% | +0.025 ± 0.017 (+0.0181) | +0.010 ± 0.022 (+0.0329) | +0.0321 | **29 of 45** |
| lane C bad | 1679 | hold_4 −0.0063 / 12% | +0.000 ± 0.002 | +0.010 ± 0.004 | −0.0161 | 9 of 45 |
| W ≥2 quiet × hot | 120 | hold_8 +0.1811 / 64% | +0.013 ± 0.019 | +0.030 ± 0.027 | +0.1620 | 16 of 45 |
| W ≥2 active × hot | 494 | hold_7 +0.1242 / 60% | +0.005 ± 0.005 (+0.1191) | +0.015 ± 0.012 (+0.1097) | +0.1143 | 12 of 45 |
| W ≥3 active × hot | 189 | hold_4 +0.2197 / 63% | +0.004 ± 0.011 (+0.2152) | +0.054 ± 0.023 (+0.1654) | +0.1705 | 9 of 45 |
| W ≥2 active × cold | 2794 | **flow +0.0477 / 40%** | +0.009 ± 0.004 (+0.0393) | +0.005 ± 0.002 (+0.0425) | +0.0460 | 3 of 45 |
| W ≥3 active × cold | 1006 | **hold_8 +0.1112 / 47%** | +0.009 ± 0.006 (+0.1027) | +0.014 ± 0.010 (+0.0969) | +0.1036 | 8 of 45 |
| W ≥2 all (pooled) | 4550 | **flow +0.0508 / 40%** | +0.005 ± 0.003 (+0.0458) | +0.004 ± 0.001 (+0.0466) | +0.0507 | 3 of 45 |

**`mid` is the one lane C class where the hold family is the *worst* family**: `hold_6_lead` +0.0165 and `hold_6` +0.0124 sit below `hold5` +0.0181, the flip +0.0321, `flowx` +0.0329 and the flow +0.0383 (n = 195), and the argmax `trail` +0.0429 heads a 29-policy tie set. Do not carry lane C's hold default into it.

**Every leader in that table is the largest of 45 correlated sample means and none is separated from its runner-up at one standard error.** The honest reading of a row is its tied set, not its argmax; the separated statements are the *family* ones, and they carry their scope: holds beat the flow family in lane C on `good`, `unknown` and `all` by +0.010 to +0.030 per SOL — **but not on `mid`, where the hold family is last** — and the flow family beats the holds in cold lane W **at 2–3 SOL only**, by +0.005 to +0.009, not at ≥ 3 SOL where the cold cell's own argmax is a hold. The `lane_W_all_ge2` horizon curve peaks at k = 2 (+0.048) and never rises above the flip (+0.051), so **any spec that uses a fixed hold has to gate it on the hot flag and the trigger size**.

**Why the flow rules lose here: the flow behind your fill arrives in the following slots, not in the fill slot** [measured]. G — the net non-affiliated SOL landing behind the fill *inside the fill slot* — is ≥ 1 SOL on only **14% of lane C rows at position 1 (n = 4,614)**, 43% for good creators (n = 576), and it falls to 7% / 24% one position later (`lane_C.G_fill`). In lane W at ≥ 2 SOL, age ≥ 1: 23% quiet (n = 1,262), 35% active (n = 3,288). `flowx`'s two fill-slot decisions — the 40% quick chunk at `G ≥ max(0.5·S, 1 SOL)` and the "sell everything at s+1" at `G < 0.5` — therefore fire on missing information in 6 rows out of 7, and the second one sells positions that pay later. Measured cost of putting flowx's fill rule in front of a hold: **−0.019 per SOL on lane C good** (best pure hold +0.142 against +0.123 with the fill rule) and −0.003 on lane W hot × active (`exit_variants.json:findings[3]`). Split by G, the rules agree exactly where G is observable: lane C good with G ≥ 1 (n = 249) flip +0.234, flowx +0.245, hold5 +0.260; with G < 0.5 (n = 279) flip +0.017, flowx +0.017, hold5 +0.047 — the entire difference is the rows where flowx exits at s+1 and the price rises afterwards.

### 1.5 What one slot of lateness costs

**At the entry it is the whole trade; at the exit it is nothing measurable** [measured].

Entry: a fill that lands at the end of the trigger slot instead of at position 1, flip at 1 SOL — lane C all **+0.0209 → −0.0173 (−0.038, n = 4,614)**; lane C good **+0.1117 → −0.0044 (−0.116, n = 576)**; lane W active ≥ 2 SOL age ≥ 1 **+0.0563 → −0.0122 (−0.069, n = 3,288)**; lane W quiet × hot ≥ 2 SOL **+0.1620 → +0.0027 (−0.159, n = 120)**. That is on top of the −0.160 to −0.255 the affiliated run already costs between positions 0 and 1.

Exit: `flowx_t1` is `flowx` with **every** decision executed one slot late (the quick chunk at s+1, the no-flow exit at s+2). Lane C all position 1 **+0.0247 against flowx +0.0221**; lane C good **+0.1188 against +0.1156**; lane W active × hot **+0.1061 against +0.1097**; lane W quiet × hot **+0.1533 against +0.1513**. The lag is worth **±0.004 per SOL and is positive more often than negative**, for the same reason the flow rules lose: the information the exit is waiting for has not arrived in the fill slot anyway. **A tier-1-only engine loses the entry, not the exit.**

---

## 2. Lane C: rules for creations

### 2.1 The gate is the walk-forward creator class [measured]

Class from prior launches only (`slot_prior + 5 < s`): **good** = at least one prior launch and the median of their F5 (net non-affiliated other-wallet inflow through s+5) ≥ 1 SOL; **bad** = at least one prior and that median < 0.5; **mid** = in between; **unknown** = no prior launch in the data.

| class | n (share) | dev buy p50 | has dev buy | side_n p50 | buys in slot p50 | F5 p50 | F5 ≥ 1 | creator sells ≤ 30 | ≤ 5 |
|---|---|---|---|---|---|---|---|---|---|
| good | 576 (12%) | 3.0 | 88% | 3.0 | 4.0 | 1.924 | 64% | 76% | 30% |
| mid | 195 (4%) | 3.0 | 89% | 2.0 | 3.0 | 0.502 | 32% | 70% | 26% |
| bad | 1679 (36%) | 0.594 | 97% | 0.0 | 0.0 | 0.0 | 9% | 40% | 12% |
| unknown | 2164 (47%) | 0.494 | 91% | 0.0 | 0.0 | 0.02 | 23% | 30% | 10% |

`lane_C.class_features`. **The class is the only lane C feature that separates launches before the fill.** Gates, in order:

1. `class ∈ {good, unknown}` — trade them; `mid` only at position 0/1 and at reduced size (n = 195, +0.0321 at position 1) and **never on lane C's hold exit** — the hold family is the worst family on `mid` (§4.1); **never `bad`** (−0.0161 at position 1, and no exit rescues it: the best of 45 policies on class bad is −0.0063, n = 1,679).
2. **No dev-buy gate** [measured]. The dev buy sizes the launch, it does not select it: the *no dev buy at all* bucket is the best bucket in the study (+0.1290 / 43% flip, +0.2390 hold5, n = 326 at position 1) and the 2–10 SOL bucket returns +0.0380 (n = 1,505), while 0.5–2 returns +0.0230 (n = 859) and < 0.5 returns −0.0080 (n = 1,212). `lane_C.by_dev_bucket`.
3. **Veto a dust dev buy** — as a risk decision on the win rate, not on the mean. A dev buy under 0.001 SOL is negative at **position 1 and deeper** at every exit and every size: −0.0234 / 3% at position 1, −0.0262 at position 2, −0.0268 at `late` (flip, 1 SOL, n = 549), and all 17 policies are negative at each of those depths. **At position 0 it is positive** — +0.0255 / 4% on the flip, +0.0211 at 2 SOL, +0.0256 `hold5`, +0.0257 `harvest_a50`, +0.0297 `oracle`; all 51 cells (3 sizes × 17 policies) are above zero. That mean is a heavy tail: dust wins on 4.0% of launches at position 0, so the veto is a decision to refuse a lottery, not a negative-EV avoidance. Because §2.3 bids position 0 through the backrun bundle, state it explicitly: **the veto applies to the bundle lane too, despite the positive position-0 mean.** It is a different animal from "no dev buy" and must be its own bucket (`lane_C.by_dev_bucket.dust`).
4. Mayhem off, curve SOL-quoted, not complete, non-broken decoding (`vs > 0`, and never `q == 0 while t > 0`).

### 2.2 Size by class and position [measured]

Per-SOL edge at 1 / 2 / 3 SOL, flip (`lane_C.by_class`):

| class | position | 1 SOL | 2 SOL | 3 SOL | best total SOL |
|---|---|---|---|---|---|
| good | 0 | +0.3668 | +0.3469 | +0.3284 | 0.985 SOL at 3 SOL |
| good | 1 | +0.1117 | +0.1065 | +0.1011 | 0.303 SOL at 3 SOL |
| good | 2 | +0.0545 | +0.0521 | +0.0492 | 0.148 SOL at 3 SOL |
| unknown | 1 | +0.0244 | +0.0230 | +0.0211 | 0.063 SOL at 3 SOL |
| all | 1 | +0.0209 | +0.0197 | +0.0181 | 0.054 SOL at 3 SOL |

n = 576 / 2,164 / 4,614. **Rule** [design on measured decay]: size 3 SOL at `good`, 1 SOL at `unknown` and `mid`, 0 at `bad`; the per-SOL decay of −0.005 per extra SOL is the measured cost of the impact, and it does **not** model the followers a 3 SOL fill scares off, so keep `MATH_ENGINE_V2`'s impact cap (20% of the virtual SOL at grade A = 2.9 SOL on a fresh curve) as the binding constraint above 3 SOL. Nothing in this study measures a size above 3 SOL.

### 2.3 Which positions to bid for [measured]

- **Position 0 only through a backrun bundle, and only when a run is expected.** It is worth +0.576 / 98% (n = 1,404) on launches with a contiguous run and +0.008 / 17% (n = 3,210) without one; the bundle lane is the only one that lands deterministically at the create's index + 1 (the target won it 29 of 31 times at a 0.035 SOL tip **[proven]**). Bid it at `0.30 × EV` capped at 6% of size, exactly as `LIVE_SYSTEM_DESIGN.md` section 6 already specifies.
- **Position 1 is the target for every ordinary lane.** Expect to sit behind 3 side wallets carrying 4.28 SOL at the median when a run exists (67% of good-class launches).
- **Position 2 is the last position with a positive expectation, and only for `good`** (+0.0545, n = 576; all-classes −0.0006, n = 4,614). Position 3 pays only at `good` (+0.0265) and only under a hold (+0.0553).
- **Abort rather than land at the end of the slot**: `late` is −0.0173 all-classes, −0.0044 good (flip). Deadline = frame slot + 1, never + 2 for a creation.

### 2.4 The timing rule [measured]

`txi_frac` = the lead's transaction index over the highest index seen in that slot. It moves the *result* far less than the class does, but it moves **G**, which is what the exit reads (`lane_C.timing`):

| class | txi_frac | n | flip pos 1 | hold5 pos 1 | G ≥ 1 behind pos 1 |
|---|---|---|---|---|---|
| all | < 0.25 | 1103 | +0.025 | +0.041 | 18% |
| all | 0.25–0.5 | 859 | +0.014 | +0.025 | 16% |
| all | 0.5–0.75 | 1066 | +0.028 | +0.037 | 17% |
| all | ≥ 0.75 | 1586 | +0.018 | +0.033 | 8% |
| good | < 0.25 | 140 | +0.119 | +0.178 | 51% |
| good | 0.5–0.75 | 138 | +0.154 | +0.163 | 57% |
| good | ≥ 0.75 | 189 | +0.090 | +0.133 | 24% |

**Rule** [measured/design]: do not filter on `txi_frac`; *switch the exit* on it. When the create's `txi_frac ≥ 0.75` the fill-slot flow is structurally gone (G ≥ 1 in 8% against 18%), so run the fixed hold and never the no-flow exit. Below 0.5 the quick chunk is worth arming.

### 2.5 The per-creator inputs a bot needs [measured]

Per creator, from its prior launches only:

| input | good | mid | bad | unknown | all |
|---|---|---|---|---|---|
| median side-wallet count (`side_n_p50`) | 3.0 | 2.0 | 0.0 | 0.0 | 0.0 |
| median side-wallet SOL when a run exists | 4.5 (n=386) | — | — | — | 4.283 (n=1404) |
| share of launches with a run | 67.0% | — | — | — | 30.4% |
| creator sells within 30 slots | 76% | 70% | 40% | 30% | 41% |
| rug slot p10 / p50 / p90 | 2 / 6 / 15 | 2 / 6 / 15 | 2 / 8 / 20 | 2 / 8 / 22 | 2 / 8 / 20 |
| median dev buy | 3.0 | 3.0 | 0.594 | 0.494 | 0.988 |

`lane_C.class_features`, `lane_C.position_layout`, and the rug figures recomputed from `rows_v3.jsonl.gz`. **The rug slot is the hard deadline**: on a `good` creator the median first creator sell is 6 slots after the create and 76% sell inside 30, so the exit's hard deadline is `rug_slot_p50 − 1` and a *pending* creator sell of ≥ 0.5 SOL overrides everything (`LIVE_SYSTEM_DESIGN.md` section 7, precedence 1). The median side-wallet count and SOL are what the entry needs to project V′ and to know which position it is bidding for; expose both in `bot_hints`.

**What a per-creator table cannot give you** [measured]: 35 of the 190 creators with ≥ 5 launches clear +0.05 at position 1, against a label-permutation null of 33.3 [26–41]; 62 of 346 at ≥ 3 launches against 62.5 [52–72]. Creator-level persistence is **indistinguishable from random label assignment** at this sample size, and under each creator's own best exit only 92 of 190 are positive against a null of 143.5 [134–153] — creator identity concentrates the *losing* books (the dev-buy factories), not the winning ones. Trade the class, never a hand-picked wallet list.

---

## 3. Lane W: rules for tracked-wallet buys

### 3.1 Age and context are scored dimensions, not filters bolted on afterwards [measured]

- **Age 0 is not lane W.** A buy inside the mint's own create slot is one of lane C's side wallets: at ≥ 2 SOL it returns +0.025 / 47% on the flip (n = 1,729) and it belongs to the creation lane's population. Score it there or not at all.
- **Age 1–300 is the lane's core** (quiet ≥ 2 SOL +0.089, n = 367; active × hot +0.119, n = 385). Age > 300 and unknown-age mints are worth roughly a third of that at the all-wallet cut.
- **Context** = `pre_uniq_same + pre_uniq_prev`, the distinct non-creator wallets that traded the mint in the trigger slot before the trigger or in the previous slot. `quiet` = 0. Active sub-buckets at ≥ 2 SOL, position 1, age ≥ 1: 1–2 wallets +0.049 / 41% (n = 1,439), 3–5 +0.064 / 44% (n = 1,001), 6+ +0.060 / 48% (n = 848) — **more wallets raise the win rate more than the mean.** Stricter quiet definitions raise the mean on ever fewer rows (`pre_uniq_20 == 0` +0.084, n = 339; `last_trade_gap ≥ 100` +0.102, n = 144) and are not worth a separate lane.

### 3.2 Size thresholds and the hot flag [measured]

- **Trigger size ≥ 2 SOL** to score, **≥ 3 SOL to size up**: the 3–5 SOL bucket returns +0.129 (active, n = 1,034) and +0.097 (quiet, n = 285) against +0.020 and +0.018 for 1–2 SOL. Above 5 SOL the edge collapses (+0.022, n = 161).
- **The hot flag is the selector** (≥ 2 prior triggers of the 0.5 SOL pool with `slot + 5 < s`, median F5 ≥ 1, `px5 ≥ 1.10` in at least 50%). Hot against cold at ≥ 2 SOL, age ≥ 1, position 1: quiet +0.1620 (n = 120) against +0.0227 (n = 1,142); active +0.1143 (n = 494) against +0.0460 (n = 2,794). At ≥ 3 SOL: active × hot +0.1705 (n = 189) against +0.1036 cold (n = 1,006).
- **Copy size**: 1 to 3 SOL, per-SOL decay −0.004 per extra SOL (active × hot ≥ 2 SOL: +0.1143 / +0.1104 / +0.1060); 3 SOL maximises total SOL on the hot cells, 1 SOL elsewhere.
- Curve cap: the study population is ≤ 60 SOL real before the trade. The earlier study's ≤ 20 SOL band is the profitable core and nothing here contradicts it.

### 3.3 The same-slot requirement [measured]

G is what separates active from quiet, and it exists only in the trigger slot: at ≥ 2 SOL, age ≥ 1, position 0, G ≥ 1 SOL in **36% of active rows (n = 3,288, p90 5.33 SOL)** against **24% of quiet rows (n = 1,262, p90 3.22 SOL)**; at position 2 it is 22% / 11%; at `late` it is 0% by construction. So: **land in the trigger slot behind the trigger, or do not trade** — a fill at the end of the slot is −0.012 (active ≥ 2 SOL) to −0.018 (active × hot) and the only lane W cell that is not negative at `late` is quiet × hot (+0.003, n = 120).

### 3.4 When the trigger lands late in the block [measured/design]

`txi_frac ≥ 0.75` at ≥ 2 SOL, age ≥ 1, position 1: active all +0.067 (n = 1,122), active × hot +0.117 (n = 156), quiet all +0.035 (n = 375) — the lane is **not** hurt by a late trigger the way the exit's G is. What changes is that there is no room left in the slot behind you: treat a late trigger as a **hold**, not a flow trade — arm the fixed horizon of section 4 and disable the quick chunk and the no-flow exit.

---

## 4. The v3 exit engine

### 4.1 The default is a fixed horizon, gated on the class and the hot flag [measured]

```
policy(class, hot, lane) =
  lane C, class good        -> hold 6 slots, lead-sell exit armed      (+0.1453, n=576)
  lane C, class unknown     -> hold 6 slots, lead-sell exit armed      (+0.0420, n=2164)
  lane C, class mid         -> flip or flow, NEVER a hold              (flip +0.0321 / flow +0.0383
                               against hold_6_lead +0.0165, n=195; argmax trail +0.0429 sits in a
                               29-policy tie set, so do not narrow it)
  lane C, class bad         -> no position
  lane W, hot, trigger >=3  -> hold 4 slots                            (+0.2197, n=189)
  lane W, hot, trigger 2-3  -> hold 7 slots (quiet: 8)                 (+0.1242, n=494 / +0.1811, n=120)
  lane W, cold, trigger 2-3 -> flow  (sell on the first non-positive slot, 0.90x peak, s+10)
                                                                       (+0.0477, n=2794 pooled >=2)
  lane W, cold, trigger >=3 -> tied: leave it on the flow until the recorder separates it
                               (hold_8 +0.1112 vs flip +0.1036 vs flow +0.1021, n=1006, 8 within 1 SE)
  anything unscored         -> flip  (sell at the end of s+1)
```

Every one of those leaders is inside a tied set (1 to 29 of 45 policies within one standard error; `mid` is the widest at 29), so **the parameter that matters is the family, not the exact k**: 5, 6 and 7 slots are indistinguishable in lane C (`hold_5` +0.142, `hold_6` +0.142, `hold_7` +0.136 on class good) and 4 to 8 in hot lane W. Pick one k per lane and leave it alone until the recorder has weeks of rows. **Do not run a fixed hold on a cold lane W trigger of 2–3 SOL**: the pooled ≥ 2 SOL curve peaks at k = 2 (+0.048) and never beats the flip (+0.051, n = 4,550). The rule does **not** extend to ≥ 3 SOL, where the cold cell's own argmax is `hold_8` (+0.1112 against the flip's +0.1036, n = 1,006) inside an 8-policy tie set — that cell is tied, not lost, and the flow stays the default there only because nothing separates it.

### 4.2 Where the flow signal still earns its place [measured]

1. **The fill-slot quick chunk, but only where G is actually observed.** Sell 40% of the original tokens at the end of the fill slot when `G_lam ≥ max(0.5·S, 1 SOL)`. That gate is true on 14% of lane C rows and 43% of good-class rows; where it is true the position is worth +0.234 (flip) to +0.260 (hold5) per SOL (lane C good, G ≥ 1, n = 249), so the chunk locks in a real gain rather than guessing. Do **not** pair it with flowx's second rule.
2. **Never the "no flow → sell at s+1" rule as a default.** It is what costs the hold family −0.019 per SOL on lane C good and −0.003 on lane W hot × active; on the G < 0.5 rows it sells at +0.017 what a 5-slot hold takes to +0.047 (n = 279).
3. **The lead-sell exit.** Selling everything on the first slot in which the lead (the creator in lane C, the trigger wallet in lane W) sells ≥ 0.5 SOL is worth +0.001 to +0.003 per SOL over the bare hold in lane C (`hold_6_lead` +0.0356 against `hold_6` +0.0348 all-classes, +0.1453 against +0.1422 on good) and is the exit that `LIVE_SYSTEM_DESIGN.md` section 7 already puts at precedence 1. Keep it: it costs nothing and it is the only rule that reacts to the dump.
4. **The rug deadline.** `hard_deadline_slots = rug_slot_p50 − 1` of the creator (good: 6 → 5; all: 8 → 7), and sell unconditionally one slot before it. 76% of good-class creators sell inside 30 slots.
5. **The 0.85 × peak stop** is neutral (`hold_5_stop` +0.1448 against `hold_5` +0.1418 on good, +0.0350 against +0.0343 all-classes) — keep it as risk control, not as an edge.

### 4.3 What a tier-1-only engine loses [measured]

Running every exit decision one slot late (`flowx_t1`) costs **±0.004 per SOL and is positive as often as negative** (section 1.5). What tier 0 buys is the **entry**: the fill at position 1 instead of `late` is worth +0.038 (lane C all) to +0.159 (lane W quiet × hot) per SOL, and the quick chunk of 4.2.1 needs the fill slot's frames to exist at all. **Budget tier 0 as an entry cost, not an exit cost.**

### 4.4 The exact per-slot inputs the engine needs from the two streams

For each open position, for `k = 0 … H` (H = 20 slots) [design, matching the study's row]:

| input | source | use |
|---|---|---|
| `net_lam_k` — net lamports of non-affiliated other wallets in slot k (lead, creator and every flagged side wallet excluded, **per wallet**, for the whole horizon) | tier 1 confirmed trades; tier 0 frames for the fill slot | the flow exits, the harvest sizing |
| `G_lam` — the same, but only what landed behind our own index inside the fill slot | tier 0 frames after our own frame | the quick chunk gate |
| `lead_sell_lam_k` | tier 0 pending, confirmed by tier 1 | the lead-sell exit (≥ 500,000,000 lamports) |
| `creator_sell_lam_k` | as above | the rug exit |
| `vs_end_k`, `vt_end_k` (curve reserves at the end of slot k) | tier 1 account stream on the BondingCurve | the live price and peak: `K = vs_end_k × vt_end_k`, `vs_live = vs_end_k + s_net − out_gross`, `vt_live = K // vs_live` |
| `price_end_k` | derived | the 0.90 / 0.85 × peak stops |
| slot clock, `slots_since_last_buy` | tier 1 | the stagnation and the hard deadline |

All flow tests read **integer lamports**, never floats: that is what makes a recorded row re-simulate bit-for-bit (`exit_variants.json:reproduction_check`, max deviation 5e-6 = the row's own rounding, 0 after rounding).

---

## 5. Changes to `pump_scorer`

### 5.1 (a) A live study recorder that writes rows in the fixed `rows_v3` schema

**Why**: everything above rests on six hours. The recorder turns the scorer into the study's data source so `study_v3.py` re-runs unchanged on days of live stream data.

- New flags [design] — **`docs/study_v3/SCORER_V3_PLAN.md` section 1.7 is the canonical CLI surface and this table restates it; earlier `--record-rows` / `--rows-*` names are superseded**: `--record-triggers <DIR>` (none = off), `--record-lanes c,w`, `--record-sizes 1,2,3`, `--record-sim <off|writer>` (default `writer`), `--record-rotate 1h` (a new `triggers_<YYYYmmddTHH>.jsonl` per interval, gzipped on roll), `--record-gzip <cmd|none>` (default `gzip`), `--record-keep 48` (2 days at 1 h), `--record-queue 4096`, `--pre-window-slots 40`. The schema version is written in the `meta` line at the head of every file (`schema_version = 3`).
- **What it writes**: one row per trigger, in the schema of section 5.6, emitted only when the row's H window has closed (`s + max(H, RUG) ≤ last_finalised_slot`) so nothing is written on partial data, and never for a mayhem mint, a decoder-broken mint (`vs == 0`, or `q == 0` while `t > 0`), or a create with no trade in the window.
- **Flags carried on the row**: `quiet`, `hot`, `age_bucket`, `creator_class`, `dev_bucket`, `txi_bucket`, `size_bucket`, plus the fill-time detector's `rules` / `verdicts` and the hindsight `side_n_hind` / `last_aff_hind` kept **separately** so no live decision can read them.
- **Credit-neutral by construction**: the recorder consumes the streams the scorer already subscribes to and adds **no** subscription, no RPC call and no credit; its whole cost is CPU for the simulation and disk. Budget from the study: 31,531 rows in six hours = 350,097,387 raw bytes compressing to 30.6 MB, i.e. **11.1 KB per row raw, 0.97 KB gzipped**; live, at a 0.5 SOL trigger floor, expect **5–15k rows/h ≈ 5–15 MB/h gzipped**. `--record-keep 48` bounds that at 2 days ≈ 240–720 MB; 14 days would be `--record-keep 336` ≈ 1.7–5 GB.
- **`realized.jsonl` stays separate** (`LIVE_SYSTEM_DESIGN.md` section 3): the recorder measures the *market*, the ledger measures *us*.

### 5.2 (b) Reproducing the study tables from recorded rows

Ship `docs/study_v3/study_v3.py` and `exit_variants.py` with the bot and run them over the recorded rows:

```
python3 study_v3.py <out_dir> --tables-only     # rebuilds study_v3.json + STUDY_V3_RESULTS.md from rows
python3 exit_variants.py <rows_dir>             # the 45-policy sweep, hold curves, per-creator, headline
```

`--tables-only` already reads nothing but the rows, so the live rows and the historical rows are the same input. Two invariants make the comparison meaningful and must be asserted by a test in the scorer's own suite: (1) a recorded row re-simulates its stored `sim` bit-for-bit under `study_v3.simulate` (the study's check: max deviation 5e-6 before rounding, exactly 0 after); (2) the row's flow vectors are integer lamports, and `net_lam_k == buys_lam_k − sells_lam_k`.

### 5.3 (c) Scoring changes

1. **Creator triggers without a dev-buy gate.** Score every `create_v2` with at least one trade, whatever the dev buy, and carry `dev_bucket` (`0` / `dust < 0.001` / `< 0.5` / `0.5–2` / `2–10` / `≥ 10`) as a *feature*, with `dust` a hard veto. The current `--min-dev-buy-sol 0.3` discards the best bucket in the study (+0.1290 at position 1, n = 326).
2. **The age and context split in lane W.** New per-trigger fields `age`, `age_bucket`, `pre_uniq_same`, `pre_uniq_prev`, `pre_uniq_5/20/100`, `pre_sol_5/20`, `last_trade_gap`, `quiet`, `activity`; the wallet's edge is reported **per age bucket**, and an age-0 trigger never enters the wallet's edge (it is a creation-lane row).
3. **Size-aware edges at 1, 2 and 3 SOL.** Replace the single `IMPACT_CAP_SOL = 1.0` simulation with a `sizes = [1, 2, 3]` sweep; `edge`, `edge_reach` and `exit_means` become per-size, and `bot_hints.size_hint_sol` is chosen from the entry's own table (good creators 3.0, hot wallets ≥ 3 SOL trigger 3.0, everything else 1.0) instead of a constant.
4. **New exit policies and a new default advice.** Add `hold4`, `hold6`, `hold7`, `hold8`, `hold_k_lead` (lead sells ≥ 0.5 SOL → sell all) and `hold_k_stop` (price ≤ 0.85 × peak → sell all) to `ExitPolicy`; make the **class default** of section 4.1 the advice and let `best_exit` override it only when it beats that default by `--exit-margin` on at least `--exit-min-rows` rows. Report the tie set (`n_within_1se`) beside `best_exit`, so a bot never acts on an unseparated argmax.
5. **Side-wallet expectations in `bot_hints`.** Add `side_wallets_p50` (median flagged buys behind the lead), `side_sol_p50` (their median SOL), `run_share` (share of the entry's launches with a contiguous run), `first_gap_p50` (median `txi_delta` of the first buy behind the lead). Keep `affiliated_buys_p50` and `expected_g_sol_p50`. These are what the entry needs to project V′ and to price the bundle bid.
6. **`--exclude-wallet <pubkey>` (repeatable).** Our own fills must never count as follower flow, as G, as F5 or as a trigger; without it every wallet we copy scores better because we copied it. Apply it in the same place the study applies its per-wallet exclusion: once excluded, that wallet's trades are out of `buys_k` / `sells_k` / `net_lam_k` / `G` / `F5` for the whole horizon.
7. **The fill-time-only detector for the reachable position.** Move the sells-with-the-lead rule out of `classify` into a hindsight-only field: it reads up to 30 slots after the fill, so it cannot place a fill or build the exclusion set. Over the study's rows it adds +0.095 affiliated buys per lane C launch and moves the last affiliated index on 6.7% of launches (lane W: +0.179 and 11.2%) — those are fills the engine could never have reached. Also stop extending the contiguous-run flag past the 8 candidates the detector actually sees.

### 5.4 (d) Which defaults change, and to what

| flag / constant | now | v3 | reason (with n) |
|---|---|---|---|
| `--min-dev-buy-sol` | 0.3 | **0.0** | the no-dev-buy bucket is the best bucket: +0.1290 / 43% at position 1, n = 326 |
| *(new)* `--veto-dust-dev-buy` | — | **0.001** | dev buys under 0.001 SOL are −0.0234 / 3% at position 1 and negative at every position ≥ 1 and every exit, n = 549; positive at position 0 (+0.0255 / 4%), where the veto is a win-rate risk call |
| `--min-trigger-sol` (lane W scoring pool) | 0.5 | 0.5 (unchanged) | the hot flag is computed on the 0.5 SOL pool; changing it changes the flag |
| *(new)* `--wallet-trigger-min-sol` (what may fire the bot) | — | **2.0** | 1–2 SOL triggers are +0.020 / +0.018, inside a fee; 3–5 SOL is +0.129, n = 1,034 |
| *(new)* `--wallet-min-age-slots` | — | **1** | age-0 triggers are lane C side wallets: +0.025 / 47%, n = 1,729 |
| `--exit-margin` | 0.005 | 0.005 (unchanged) | the margin was never the problem; the row count was |
| *(new)* `--exit-min-rows` | 3 (hard-coded) | **30** | every reading below 30 rows in the study is tagged provisional and dropped from every ranking |
| `IMPACT_CAP_SOL` / size | 1.0 | **{1, 2, 3}** | per-SOL decay is only −0.005 per extra SOL: +0.1117 / +0.1065 / +0.1011, n = 576 |
| *(new)* `--sizes` | — | `1,2,3` | as above |
| exit advice default | `flip` | **class default of section 4.1** | lane C good hold_6_lead +0.1453 against flip +0.1117, n = 576 |
| `--horizon` | 20 | 20 (unchanged) | H = 20 is the study's horizon; the hold family tops out at k = 8 |
| *(new)* `--record-triggers`, `--record-lanes`, `--record-sizes`, `--record-sim`, `--record-rotate`, `--record-gzip`, `--record-keep`, `--record-queue`, `--pre-window-slots` | — | off / `c,w` / `1,2,3` / `writer` / `1h` / `gzip` / `48` / `4096` / `40` | section 5.1; names per `SCORER_V3_PLAN.md` section 1.7, which is canonical |
| *(new)* `--exclude-wallet` | — | none | our own fills must not feed the scores |
| detector: sells-with-lead rule | in `classify` | **hindsight field only** | it reads 30 slots of the future; it moves 6.7% of lane C fills |

### 5.5 (e) What must NOT change, and why

- **The curve arithmetic and the fee constants** (`buy_tokens`, `sell_sol`, 1.25% per side, `unit = R // 100` chunking). They are exact on the target's data (5,068 of 5,068 non-final sells **[proven]**) and every figure in this document is netted with them.
- **The walk-forward discipline**: every prior feature uses only trades with `slot + 5 < s`, and no fill or flow figure reads anything after the fill slot. Break it and the class gates become unfalsifiable.
- **Mayhem exclusion and the decoder-hygiene rules.** Dropping 608 broken mints and 392 trade-less creates moved lane C's headline by 2–4×; keeping them silently re-introduces a fake +0.15.
- **The horizon and the rug window** (H = 20, RUG = 30) and the rule that a row is only valid when both fit inside the data.
- **The per-wallet exclusion semantics**: one flagged slot-0 buy removes that wallet's trades from *every* slot of the horizon, not just the fill slot.
- **`--dev-bundle-floor 1` as a floor on top of the detection, never instead of it.** 63% of the launches that have any buy behind the lead have it at the very next index, so the floor is the honest fallback where the detector flags nothing; it makes the reported edge conservative (study position 2 rather than 1) and that is the right direction to be wrong in.
- **`min_samples`, the confirmed/provisional split, and the reduced size multiplier for provisional entries** (`LIVE_SYSTEM_DESIGN.md` section 3). This study's per-creator table is exactly the failure mode those guards exist for.
- **The flip as the fallback advice** whenever a class default has no rows behind it.

---

## 6. Caveats

1. **Six hours.** Every number here comes from six one-hour windows of 2026-09-01/02: 4,614 launches and 26,917 wallet triggers. Several headline cells rest on 120 to 500 rows (lane W quiet × hot ≥ 2 SOL: n = 120; active × hot: n = 494; ≥ 3 SOL hot: n = 189), and cells below 30 rows are marked provisional in the study and are not results. Sampling error at n = 120 is ±0.03 to ±0.04 per SOL — larger than most of the differences between the policies being ranked.
2. **The target is inside the sample.** These six hours are drawn from the 48 hours in which the target wallet was trading 3,930 launches. Its fills, its side wallets and the wallets that copied it are part of the flow this study measures as "others". An engine that replaces it will not see the same book, and the creation lane in particular is an auction whose price this study measured *with* the incumbent bidding.
3. **No walk-forward split on the exits.** The class gates and the hot flag are walk-forward; the exit comparison is not. Every "winner" is the largest of 45 correlated sample means, none is separated from its runner-up at one standard error, and the per-creator argmax is *below* its permutation null. Treat section 4.1 as a family choice with a tie set, and re-run the sweep on recorded rows before narrowing k.
4. **What the recorder must confirm over days before any threshold is trusted**: that the class gates hold out of sample (the good class's +0.1117 at position 1 and the bad class's −0.0161); that the hot flag still separates hot from cold by ~+0.07 to +0.12; that the 3–5 SOL bucket stays the paying bucket; that the hold family still beats the flow family in lane C and still loses in cold lane W; that the run exists on ~30% of launches with a median of 3 wallets and 4.28 SOL; and that the realised position distribution matches the position the edge was quoted at — the ledger's `expected position / got position` column is the one that decides whether any of this is money.
5. **Failure modes the offline detector cannot measure.** It cannot see the transactions that failed (the dataset is successful transactions only), so it cannot measure the landing rate, the cost of losing the bundle auction, or the competitor that would have taken position 1 from us. It cannot model our own market impact on *other participants'* behaviour — the 3 SOL figures assume the followers behind us behave as they did without us, which is an upward bias that grows with size. It cannot see the wallets' identities or funding clusters, so the affiliation detector's rules (fee payer, contiguous run, pre-balance twin, route-and-size twin) are proxies, and its history rules are not measurable offline at all. And it cannot price the slot we do not get: the whole difference between +0.576 and +0.008 at position 0 is an auction we have not yet entered.
