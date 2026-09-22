# Part C — recommendations for the system

Each item is marked **confirmed rule** (derived on one half, held on the other, with n and clustered SE in the
named step) or **recommendation** (supported by the data but not confirmed out of sample, or a design
judgement). Sources are the step folders under `results/`. Every edge below is P&L per SOL at our own fill,
net of 1.25% fees each side and the study's tips, unless stated.

## C.1 — the scorer stream and the gates that produce wallets worth following

**Confirmed rule — keep registration, add the consistency gate (steps 04, 05).**
- Registration carries forward: wallets registered before the median slot, judged only on triggers after it,
  earn +0.0550 ± 0.0012 per SOL over the same-cell crowd (1,508 wallets, 76% positive). The 221 still on the
  stop's list earn +0.1008 ± 0.0019 (98% positive). W0 passes (C2 criterion 1).
- The consistency gate — profitable in both halves of its own prior history, ≥ 5 prior coins — separates on the
  held-out half: lane W +0.0670 ± 0.0022 (1,443 wallets, 84% positive) against −0.0095 ± 0.0009 for the rest
  (3,314); lane C +0.0617 ± 0.0048 (82 creators) against −0.0164 ± 0.0014 (219). Pre-v1 held-out: +0.0573 vs
  −0.0097. Criterion 2 passes. Depth past 10 coins adds nothing (≥ 10 coins: +0.0623 vs −0.0121).
- Implement it as the strictness lever in `score.rs`, after the deployed gates, with the thresholds fixed here:
  min 5 prior coins with context-bearing triggers; each half of the wallet's own history (by its own trigger
  count) must be net positive at the 1 SOL flip at position 1; re-evaluated every round but with admission and
  demotion hysteresis declared before the next recording (not the DESIGN.md spec, which failed review).

**Confirmed rule — the deployed gates that separate (step 04).**
- Own profit history separates hard: wallets whose own entries were in profit before the median earn +0.0681
  vs +0.0174 for those under water (−0.0507 ± 0.0021). Keep `buys_tops`.
- Wallets with creation-slot (age-0) triggers in their history earn +0.0183 vs +0.0588 for those without
  (−0.0405 ± 0.0024). Keep `creation_buyer`, but see C.5 on the target's lane 1.
- Busy-share (W1) does not separate (−0.0077 ± 0.0033 between the extreme bands): the `crowd_rider` gate's
  cell-adjustment is what matters, not a busy-ness cut. Do not add a busy-ness threshold.

**Recommendation — the stream.** Run the scorer as deployed (`--follow-top 500`), at transaction version 1
(`TX_VERSION_1_BLINDNESS.md`), pump.fun SOL first; keep the LaunchLab subscription for scoring only. The v1
blind window cost the second half 36 of 45 hours of complete sight; nothing in the headline results flipped on
the pre-v1 rerun, but every wallet figure after 09-15 06:00 rests on ~99% of trades, not 100%.

## C.2 — what the rows should store that they do not store now

**Recommendation** (each item names the question it would have answered):
1. **The trigger's transaction version and the terminal's instruction layout id** — so the detector's tier-2
   coverage can be measured per wallet before the bot exists (C.3 could only use `trigger_route`).
2. **Per-slot trade counts in the rows (`n_trades_k`) for slots 0–20**, not only in the tails — the volume
   candidate of the late-sell study had to read SOL volume instead (09).
3. **The tracked wallet's token balance after its buy, and the bonding curve's `real_token_reserves` at the
   trigger** — the on-chain guard's snapshot (`tracked_balance_min`) and the graduation distance, per row.
4. **Age-0 lane-W triggers as their own pre-registered cell.** 42,249 in-scope rows at age 0 carry position-1
   fills but were dropped from the tails replay by the plan's age ≥ 1 filter (which also dropped unknown-age rows).
   The post-hoc rerun (FINDINGS_SO_FAR addendum) gives hold6 +0.095 ± 0.012 on 4,426 of them — the target's
   lane 1. The next plan should declare that cell, and the rows should record the creator's dev buy size and
   the number of buyers in the creation slot before the trigger (his copy filter reads them).
5. **The wallet's own sell slots on the coin (lead sells are recorded; the tracked wallet's re-buys are not)**
   — needed to price "sell when the lead sells" against "sell when the lead re-buys".
6. **The first seller's identity and size per slot** (creator / lead / other), not only the creator's and lead's
   SOL — the dump trigger (creator sold in the last 3 slots, CONFIRMED on his positions) could then be tested as
   a protect rule with the right actor set.
7. **The row's own wall-clock (`ts`) on every era** and the slot clock offset — one slot number = 317 ms of wall
   time on average in this recording, not 350; hold-time arithmetic in the bot should use the measured slot pace.
8. **The full quote block for non-SOL quotes with pool depth** (`prefer-depth-floor` rule) — 501 of his 2,812
   positions were quoted in a non-SOL asset and could not be priced.

## C.3 — where the follow-list wallets route their trades

From `TERMINAL_ROUTES.md` (the rows' `trigger_route`, five-day window). **Confirmed measurement.**
- Deployed-list wallets on pump.fun SOL curves (n 19,451): the shares are in the table there; direct pump.fun
  calls and Axiom lead, then Padre, Jupiter, GMGN, and the two unlabelled routers `LanMV9sA…` and `J7pourVw…`.
- Lane C launches carry no router (the create instruction is direct, stack height 1 for 96%).
- Detector order for the bot: tier 1 (layout-free, by account list) first; tier 2 layouts in the order
  direct pump.fun → Axiom → Padre → Jupiter → GMGN → `LanMV9sA…` → `J7pourVw…` → DFlow → Bloom; alarm when the
  unknown-layout share of listed-wallet trades exceeds the recorded share of "other".

## C.4 — the exit engine for the bot

**Confirmed rule — fixed exits, no overlay (steps 01, 02, 06, 10, 11).**

| lane | class | base exit | tie set (honest universe, 1 SOL, position 1) | edge per SOL |
|---|---|---|---|---|
| C | good creators | **hold5** | {hold5, hold6} (his dump-at-6 ties) | +0.0857 ± 0.0118 (n 2,205); hold5 − flip +0.0343 ± 0.0041 |
| W | hot wallets | **flip** | {flip, hold5, hold6, hold7} | flip +0.1245 ± 0.0031 (n 10,212) |
| W | consistent wallets | **flip** | as above | +0.0670 ± 0.0022 (1,443 wallets) |
| W | cold / not consistent | do not act | — | +0.028 / −0.0095 |

- The skip overlay (price ≥ 1.10× or positive flow → defer one tick) does not adopt anywhere: H1's premise fails
  (forward return is lower when buying is still positive: −0.014 ± 0.003 on good creators), H2 adds +0.001 ±
  0.001 on the primary cell, and on the tails the price-only and flow overlays cost −0.009 to −0.013 on the
  leaders (06). `overlay_enabled: false` in every class.
- **His late-sell condition does not earn its place.** On his own ladders it is real (price ≥ 1.10× the previous
  chunk → he holds 69% of ticks vs 33%, +0.36 ± 0.03, CONFIRMED on his confirm half). On our tails it costs
  −0.008 ± 0.002 (his dump) to −0.021 ± 0.006 (his L35) per SOL on creators and −0.001 to −0.010 on wallets, on
  both halves (10). His ladders themselves lose to hold5 on creators by 0.016–0.043 and to flip on wallets by
  0.003–0.019 (his mix −0.020 ± 0.005).
- **Protect rule** (sell everything when the lead or the creator sells ≥ 0.5 SOL): +0.0006 to +0.0033 on hold5
  and −0.0002 to +0.0031 on hold6 — tied with zero on the honest universe (06). Keep it as a risk rule, not an
  edge rule; on twap-style ladders it adds +0.010 to +0.024, which is why it stays on for any multi-chunk exit.
- **Driving exits from LaserStream:** hold5 and flip need only the slot counter and the curve reserves at the
  sell; no per-slot flow accounting on the hot path. The exit tick = entry slot + 5 (or + 1), sent at the start
  of that slot with `sell_keep { tokens_to_keep: 0, min_sol_out }` priced from the last seen reserves at the
  study's 1.25% fee, with the protect rule as the only interrupt.
- **Size:** 3 SOL costs 0.004–0.005 per SOL against 1 SOL on the honest universes (price impact), so the
  study's sizing rule is "1 SOL until the landing test, then 2–3 SOL where the class edge exceeds 0.06".

## C.5 — what else the data shows (clearly separated from what was pre-registered)

Exploratory, from Part B; none of it changes the engine on its own.

1. **The target copies wallets in every lane.** 85–98% of his landed entries follow a tracked wallet's buy in
   the same slot or the slot before; his "creation snipes" are copies of ~177 wallets that buy at age 0–1 on
   **[CORRECTION 2026-09-20 — WITHDRAWN for lanes 1/0. The "~177 wallets" finding is contaminated by the target's
   own address and by a class-priority artifact; only 5.7-8.1% of his age-0/1 entries involve a genuine other
   tracked wallet, and all 2,065 of his on-chain tracked_wallet guards are on lane 16. He selects on the CREATOR
   there. Any size rule derived from "the tracked wallet's size" does not follow for lanes 1/0. See
   `docs/DECISIONS.md` 61. Original text left intact above.]**
   thin, quiet curves (08). CLAUDE.md §4 and TARGET_WALLET.md should say so. Consequences: (a) the scorer's
   `creation_buyer` gate rejects exactly the wallets his lane 1 copies. Per wallet, W3 says wallets with age-0
   history earn less at the flip (+0.018 vs +0.059); per trigger, the age-0 rows of our registered wallets earn
   +0.095 ± 0.012 with a 6-slot hold (addendum, exploratory, n 4,426). The gate needs re-deciding with a
   pre-registered cell, not by this study. (b) He mirrors the tracked wallet's size (ratio p50 1.01)
   and lands 94% of copies in its slot at index gap 0: the guard route with `tracked_balance_min` is the right
   copy primitive, and the size ladder should be the tracked wallet's size capped by the class rule.
2. **His copy rule is a filter on their trade, not a score:** copy rate rises with their size (5% at 0.5–1 SOL,
   31% at 3–5 SOL), age 0 (77%) and age 1 (43%) against 0–1% at ages 2–5, curve < 5 SOL (30%), first buy on the
   coin (17% vs 7%), quiet coins (31% vs 12%). A `bot_hints` field carrying these cuts per wallet is cheap.
3. **What triggers his single dump** (CONFIRMED on his positions): the creator selling in the last 3 slots
   (+0.27 ± 0.08 to the dump rate) and price ≤ 0.90× entry (+0.23 ± 0.08). Time since entry ≥ 30 slots makes
   holding less likely (−0.31 ± 0.02). Worth testing as a protect rule on the next recording with C.2 item 6.
4. **His costs** (12): on the curve 2.8% of entry per position (1.4% fees, 1.4% tips; failed copies add 0.03%);
   PumpSwap positions cost 62% of entry and should not be copied. Per day: 53 SOL fees, 47 SOL tips, 26 SOL on
   failed transactions. The direct `buy_exact_sol_in` route lands 35% of intents at 0.042 SOL of failed fees per
   landed intent; the router 0x0e lands 100% (it is his post-trigger path).
5. **Speed is worth more than selection or exits** (11, honest universe): position 1 minus position 2 = +0.028
   ± 0.001 (W) and +0.034 ± 0.004 (C); position 1 minus the end-of-slot fill = +0.064 / +0.055; selection (list
   vs every trigger) = +0.043 / +0.040; the best exit vs flip = +0.003 (W) / +0.035 (C). One other buyer ahead of
   us in the trigger's slot (position 2) halves the wallet edge and the end of that slot is negative (−0.011 W).
   (Corrected 09-17: position 2 is not "one slot late"; every priced fill is inside the trigger's own slot.) The landing test is therefore the whole
   question, as C2 criterion 3 said.
6. **Slot pace:** 317 ms per slot on average in this recording (00), not 350; the bot's deadlines should be in
   slots, never in milliseconds.

## C.6 — session 3 additions (2026-09-17; sources: steps 14–19; exploratory unless marked)

**The list, as tiers (names proposed; the first three thresholds are measured on the held-out half in step 18, the
demotion band is a design proposal to be declared before the next recording):**

| tier | rule (computed only from the wallet's past) | what the held-out half showed |
|---|---|---|
| seen | < 5 coins with context-bearing buys | never listed: a 5-coin record is 72% signal, fewer is mostly noise |
| probation | ≥ 5 coins AND consistent (both halves of its own history positive), passes the deployed gates (not dev-side, not same-entity, own entries not under water) | 84% of wallets positive after; all their buys +0.053 ± 0.001 |
| listed | probation AND ≥ 10 coins AND lower bound (edge − 2·SE over its coins) > 0 | 92% positive after; all their buys +0.066 ± 0.002; 493 wallets without dev-side — fits the 500-address pre-confirmation cap |
| act now | a listed (or probation) wallet that is HOT at the moment of the buy (≥ 2 earlier buys in its recent ring, median net buying of the next 5 slots ≥ 1 SOL, price ≥ 1.10× after 5 slots on ≥ half) | +0.137 ± 0.004 next-slot sale, +0.132 ± 0.005 hold 5; 3 SOL +0.126; 2,780–4,260 triggers a day |
| demoted | lower bound over the recency-weighted ring (the scorer's 48 h half-life) ≤ 0, or consistency fails on the latest two halves; back to probation, returns only by passing every gate again | design proposal — not measured |

- **Rank by the lower bound, not the mean**: persistence before ↔ after is +0.71 and the top quintile keeps
  +0.101 of its +0.132, so records are mostly real, but the mean flatters short records; edge − 2·SE does not.
- **Dev-side wallets** earn +0.030 ± 0.003 (56% positive): not worthless, far below the list; keep the gate. Removing
  them from an already gated list changes its edge by < 0.001, so the gate is cheap insurance, not the lever.
- **What "hot" is, honestly:** a wallet whose recent buys were followed by other people's buying. It repeats
  (so it is not luck), but it measures a following, not trading skill; the edge exists only directly behind the
  wallet, ahead of that following.

**Exits after landing costs (step 19).** One buy + one sell per position. At the target's AVERAGE all-in landing cost
(0.1225 SOL per position: priority fee 0.048 + tip 0.045 + failed copies 0.028 on the buy, 0.0008 on the sell), only
hot buys of gated wallets at ≥ 3 SOL still clear the bar (+0.086 next-slot sale, +0.081 hold 5; +0.26 SOL a trade);
good creators +0.055 and age-0 copies +0.046 at 3 SOL stay positive below the bar; "all buys of gated wallets"
(+0.008) is dropped. At his typical (median) cost, 0.0064 SOL, every class keeps its engine figure. The landing test
decides which of the two worlds we live in; 1 SOL entries cannot carry his average cost at all (+0.016).

**Chunking.** None at ≤ 3 SOL: a single sale at the fixed slot. On age-0 triggers at 3 SOL his ladders earn +0.068 /
+0.070 against +0.086 for the plain 6-slot hold; every class shows the same order. Chunk only above 3 SOL (not
simulated), and then by our share of the pool, decided on shadow data.

**His "hold while green", for the shadow bot.** On his own laddered positions deferring a due chunk when price ≥ 1.10×
the previous chunk is worth +4.9% ± 0.9 of that chunk on average (median ~0; 61% of his real green deferrals sold
lower), nothing after 30 slots, and his choice of ticks adds nothing over deferring at random (step 17). On our
triggers it lost on both halves except one capped deferral on age-0 triggers (+0.4 points, not confirmed). Phase 2
runs both paper exits on the same live triggers — plain hold vs hold with ONE green deferral — comparison declared
in decision 32.

**The congestion entry from a post-execution stream is rejected** (step 14): no positive cell of 30, even at zero
delay; more unique wallets and more net SOL in the last 5 slots make the late entry worse (−0.028 to −0.037).
