# The landing test — pre-registration of the pass criterion

Status: **§9 SIGNED by the user 2026-09-21 23:51Z (in chat, recorded verbatim); §§1–8 apply as amended by §9.** Nothing here may change after the first send. Destined for `docs/DECISIONS.md` as entry **59** (58 is the last as of 2026-09-20; the "entry 56" this line originally named was taken by the three-layer entry guard), per `PHASE_AUDIT.md:94` item 12. Written 2026-09-20, before any SOL is spent, because choosing a threshold after seeing the result is the best-of-N failure this project forbids (`CLAUDE.md` §7).

## 1. The question

Can our bot, sitting behind a pre-confirmation sighting of a consistency-gated wallet's hot buy, land its own buy **early enough inside that wallet's own slot** to earn more than the reversed target's **+0.081 SOL per SOL** after everything we pay to land? This is C2 criterion 3 and `docs/DECISIONS.md` #19; a fail retires the project's only passing entry class.

## 2. Measured inputs (every number traceable)

| input | value | source |
|---|---|---|
| edge by fill position, gated-hot lane-W, held-out half, n 7,965 on **2,001 coins** | flip p1 +0.136677 ±0.003543 · p2 +0.082554 ±0.003057 · pL −0.003654 ±0.001668; **hold5** p1 +0.131624 ±0.004744 · p2 +0.078016 ±0.004339 · pL −0.007123 ±0.003284 | `results/18_wallet_luck/gated_hot_by_fill.json` |
| the study's own per-position cost already inside those figures | `STUDY` = 0.0011+0.001+2×0.000005 = **0.00211** SOL, applied as `net + STUDY/S` | `results/19_exits_after_costs/costs.py:8`, `:34` |
| base fee / CU limits | 5,000 lamports per signature; **BUY 105,000 · curve SELL 81,000** | `program/SPEC_CORE.md:207-208` |
| buy lane | durable nonce — the first inclusion advances it, **every other buy copy is dropped at validation for free** | `SPEC_CORE.md:252` |
| sell lane | **blockhash, no nonce** — duplicates and retries each pay base + priority; `PROV_SELL_RETRY_MAX_ATTEMPTS = 2` | `SPEC_CORE.md:267`; `bot/src/engine_json.rs:49` |
| fee semantics | base + priority **on the CU limit** charged on any inclusion; **the tip reverts** on failure; a never-included send costs nothing | `SPEC_CORE.md:292` |
| relay tip minimums, re-read 2026-09-20 (rule 53(d)) | node1 `fra.node1.me` **0.001 SOL = 1,000,000 lamports — CONFIRMED BY THE USER from their signed-in node1 dashboard, 2026-09-20 (decision 59(f) resolved). The 0.002 SOL in `node1.me/docs.html` is stale.**; Helius Sender Max **0.001 SOL + a mandatory priority fee** (SWQOS tier 0.000005); Jito **1,000 lamports, but on Jito the tip _is_ the bid** | `docs/DECISIONS.md:453,:462-465`, `59(f)` |
| his landed-buy priority fee | all-relay p50 **0.0018**; node1 p50 **0.0079**, p90 0.0685 | `docs/PROGRAM_AND_BOT_DESIGN.md:348,:365-366` |
| live W/hot act rate | **12 acts in 0.443 h = 27.1/h** (n=12, Poisson 95% CI ≈ 14–47/h) in the running 24 h shadow; the audit's independent figure is ~6 lane-W/h → ~2.4 W-hot/h | `bot/out/shadow24h_20260920T084331Z/decisions_*.jsonl`; `PHASE_AUDIT.md:69` |
| the bar | **+0.081** per SOL | `CLAUDE.md` §1 |

**The bar is contested by our own data, and §4's rule resolves it BEFORE the result, not after.** `results/11_edge_by_position/RESULT.md:13-14` reconstructs 1,817 of his positions at market prices and gets **+0.0317 ± 0.0102** on the copy lane and **−0.0055 ± 0.0063** on the snipe lane — nowhere near +8.1%. Because the two figures measure different things (his public all-time record against our reconstruction of one window of one lane), §4 **gates on profitability and reports +0.081 as a benchmark**, with the shortfall against the target's own measured fill quality treated as a named engineering task (§4 item 3). This paragraph previously read "we are not moving it"; that sentence was written before decision 55 measured his fill position, and it is superseded here — the choice is still made now, before any send, and it will not be revisited after the result.

**The later-slot fill IS measured now, and the category is restored** *(2026-09-20; this paragraph previously read "what is not measured anywhere" and deleted the category)*. `results/00_data_layer/rows_slim.tsv.gz` carries only `s1p0/s1p1/s1p2/s1pL`, all inside the trigger's slot — but `bot/out/analysis/next_slot_fill.md` computed the missing arm directly on the same held-out population: **a first-in-the-next-slot fill is −0.0008 ± 0.0022 per SOL pooled**, i.e. statistically zero, rising to +0.0568 ± 0.0069 on the 14.7% tail band where the lead landed late in its own slot (DECISIONS 57). §3 now admits the category with that measured credit rather than deleting it. `14_congestion_entry`'s −0.020 remains **rejected as a substitute**: its own heading is "Every unit, no signal", a 365k-row population that is not "one slot behind a gated wallet's hot buy", and borrowing it would make a FAIL cheaper on a number that does not describe us.

## 3. Procedure

**Preconditions. The test is VOID if any is skipped** — each is a real blocker today:
1. **Pre-confirmation feed live.** `bot/config.json` today has `streams.preconf.enabled: false` and the running shadow logs every trigger `first_seen: "Ws"` — the Enhanced WebSocket, which arrives 100–400 ms after execution on 350 ms slots (`CLAUDE.md` §3.2). Run on that feed, every trigger is already ≥1 slot old, f₁ = 0 by construction, and §7 would retire the class on a measurement of the subscription plan. Requires Helius Professional (`PHASE_AUDIT.md:63` item 9) **and** a shadow window of ≥24 h on the box reporting preconf coverage on our own list.
2. **Coverage floor ≥ 0.50** of listed-wallet buy triggers sighted on preconf before their slot ends. *Not derivable* — it is a feasibility floor: coverage `c` multiplies §5's wall clock by `1/c`, and below 0.50 the run cannot finish inside the hour cap. The test measures the true value; the floor only decides whether we start.
3. Program **deployed**, with the 16 golden vectors and the sync test re-run under the real program id (`PHASE_AUDIT.md:31`).
4. The `live` feature **implemented** — `bot/Cargo.toml:40` is literally `live = []` today.
5. All **14 `keys_missing`** engine keys filled, so acts stop being `provisional: true` (every intent in the running shadow carries `provisional: true`; `engine_json.rs:478` refuses a live buy otherwise).
6. Engine JSON **forked** and every tip re-derived against §2's minimums with fetch timestamp and URL — `FINAL_MATH_ENGINE.json` `landing.tips_lamports` is 1,100,000/1,000,000 and `priority_fee_lamports` 0/0 — **both CLEAR node1's confirmed 0.001 SOL (1,000,000 lamport) minimum** (decision 59(f), user-confirmed 2026-09-20). No node1 re-tip is owed; the Jito and Helius Sender minimums are still to be re-read at wiring time (rule 53(d)).
7. **Frankfurt box**, not this laptop (`CLAUDE.md` §6). A result obtained here measures the wrong machine and §7.4 would demand a re-test anyway.
8. Phase 1's own exit criterion met and reported: **one** 0.01 SOL round trip decoded back from chain (`PHASE_AUDIT.md:13`).
9. ~~`deadline_offset_slots = 0` admitted — three code sites plus a test~~ **REPLACED 2026-09-20 by the engine owner's decision: the test runs `deadline_offset_slots = 1`, i.e. `deadline_slot = trigger_slot + 1`, matching DECISIONS 57's live setting.** This precondition is now **satisfied with no code change at all** — `engine_json.rs:450` already validates `(1..=64)`, and `SPEC_CORE.md:252`'s `deadline_slot > bot_slot` assert holds. The reason for the change is that offset 0 would have required editing three code sites plus a test (a compile we cannot do while the recorders run) **and** would have measured a configuration the project has decided not to deploy. The cost is that a next-slot fill can now occur, so §4 credits it at a measured value instead of declaring it impossible.
10. Risk caps set explicitly — all of `max_open_positions`, `max_sol_per_position`, `max_sol_per_hour` are **0** in `bot/config.json` today, and `min(engine, config)` makes that a silent no-op. Pre-registered for the run: 4 / 0.01 / 0.40.
11. **Two free archive computations done first** (they stream `rows_slim.tsv.gz`, cost no SOL, must wait until the recorders stop) and their answers written into this file before the first send: **(a)** the per-cell a_k table of §4; **(b)** the distribution of `pre_uniq_same` (column 17) on gated-hot lane-W rows — the share of triggers with no other buyer in the slot at all is the ceiling on how often a good fill is free.

**What is sent.** One send per admitted trigger, a fixed **0.01 SOL** buy through our program on the nonce lane with **`deadline_slot = trigger_slot + 1`** (DECISIONS 57's live setting; a fill two or more slots later still aborts at 211), followed by the engine's sell. Sending a fixed 0.01 SOL **overrides the engine's own size output** (the running shadow's acts carry 1.0–3.0 SOL).

**Selection, frozen so it cannot flatter the result.** Before the first send we record the forked engine JSON's sha256 and the follow-list snapshot's sha256. **One class is armed: lane W `hot` under the consistency gate.** Lane C `good` and W `neutral|strict, consistent` are **disarmed by name** — together they are 27 of the 39 acts in the running shadow, they are not described by §2's a_k, and lane C's +0.1003 ± 0.0142 is quoted on a universe wider than the bot can trade with its restricted re-run DEFERRED-WITH-NO-OWNER (`PHASE_AUDIT.md:101`). We send on **every** admitted trigger while capacity allows; every skip is logged with a reason code and the send rate is reported per cell. Nothing is added to or removed from the admission rule during the run. Caps by construction: **≤1 send per mint per 20 slots, ≤3 per mint per run, no tracked wallet >10% of fills, no single hour >15%.**

**Recorded per send, before it leaves:** intent id, trigger slot and signature, the wallet's `same_entity` group from the recorded snapshot (this **is** the side-wallet set — frozen at send time, no post-hoc membership change, any address not in it counts as an outside buyer), the cell labels of §4, the stream-gap counter value, the relay set and exact tip and priority fee. **After:** inclusion slot, error code or fill, the **full ordered list of same-mint buyer indices in our block** so a third party can recompute the mapping, which relay landed it, the sell's inclusion slot, and realized net SOL.

## 4. The pass rule

**Fill categories.** Let `k` = the number of buyers of that mint with a lower index than us in our block, excluding the trigger and its frozen side-wallet set. Mapping, which rounds **down** at every step:

`k = 0 → credit a₁` · `k = 1 → a₂` · `k ≥ 2 → a_L`, **and the "last buyer of that mint in the slot" clause applies only when `k ≥ 1`**. The p0 arm is never used.

**A fill in the trigger's NEXT slot → credit `a_N = −0.0008` per SOL** *(added 2026-09-20 with the deadline change; `k` is counted the same way, among that mint's buyers in OUR slot)*. That is the pooled held-out value from `bot/out/analysis/next_slot_fill.md` (±0.0022, statistically zero) — deliberately the **pooled** figure and not the +0.0568 of DECISIONS 57's tail band, because the tail band is identified by `txi_frac`, which is unknowable at send time and so cannot be used to select a credit. Two or more slots later still aborts on chain at 211 and cannot be credited.

> **CORRECTION 2026-09-20, before signature — this mapping was biased toward FAILURE and the bias was knowable in advance.** It previously read `k ≥ 2, **or we are the last buyer of that mint in the slot** → a_L`, and because it "rounds down at every step" that clause silently swallowed the `k = 0` case: a fill with **nobody behind the trigger at all** is simultaneously `k = 0` *and* the last buyer of that mint, so the uncontested race — the best outcome the test can produce — was being credited **a_L = −0.00501**.
> Our own measurement of exactly that population (`bot/out/analysis/next_slot_fill.md`, the `S_pure` subset, n 808 on 626 coins, 10.1% of held-out triggers) is **+0.0413 ± 0.0069 hold5**, i.e. **+0.0434 with `STUDY` added back**. The mis-credit was **−0.048 per such fill**, with its sign known before any data, and `S_pure` is *over-represented* among our fills precisely because it is the race nobody contests. At 25% of fills that is −0.012 per SOL — **55% of the whole 0.0218 decision band, all of it against a pass** — after which §7 retires lane W hot permanently.
> **Fixed as above: `k = 0 → a₁` unconditionally.** A later-slot arrival is no longer described as impossible either; see the note below.

**Values.** Primary arms are **hold5**, at 1 SOL, with `STUDY` added back so our own cost is charged once: **a₁ = +0.13373 · a₂ = +0.08013 · a_L = −0.00501.** The flip arms (+0.13879 / +0.08466 / −0.00154) are reported alongside and may be substituted **only** if the run shows the sell landing in the buy's next slot on ≥80% of positions — a pre-declared floor, not a judgement.

**Post-stratification, which closes the selection hole.** Crediting a self-selected send set with the pooled population mean is the one way this test could be gamed: a bot that only sends where it can win buys a high f₁ at no cost in the credited a_k, and the same arm's cells differ by up to 0.065 (`15_hot_by_size_and_fill/RESULT.md`: p1 is +0.0721 on age-0 rows, +0.1032 on age≥1). So the cells are **declared now** — age 0 vs ≥1 · `pre_uniq_same` quartile · trigger-size bucket · hour-of-day tertile — the a_k table is computed per cell in precondition 11(a), each fill is credited at **its own cell's** a_k, and the realized send mix is reweighted to the archive's gated-hot mix.

**The statistic.** With f₁, f₂, f_L the observed shares of fills (summing to 1), Ĉ the observed all-in cost per landed position, and S = 1:

**Ê = Σ fₖ·aₖ(cell-weighted) − Ĉ**

**THE PASS RULE — decided 2026-09-20, the user delegating the choice; reasoning in §4a and decision 55.**

Let `LB = Ê − 1.645·√(SE_sample² + SE_syst²)` (the one-sided 95% lower bound).

1. **GATE — deploy or not: `LB > 0`.** The test passes when the strategy is profitable net of everything it costs to
   land. **The share of good fills this requires is 12.0% at L0** (15.1% at L1, 24.4% at L2) — see §5's third column.
   *(Corrected 2026-09-20: this rule previously said "break-even needs only 5.4% of fills". 5.4% is where the POINT
   ESTIMATE reaches zero; the gate is the lower BOUND, which must also clear the 0.0218 error band. The payoff
   asymmetry is still what makes 21.1% reachable where the +8.1% benchmark needs 63.7%, but 5.4% is not the pass
   line and must not be quoted as one.)*
2. **BENCHMARK — reported, not gating: is `LB ≥ 0.081`?** The target's headline figure is his *public all-time record*
   over a lane mix we do not run; our own reconstruction of him over the recorded window nets **+3.2% on the
   comparable copy lane and −0.55% on his snipes** (`results/11_edge_by_position/RESULT.md`). Measuring ourselves
   against a number we cannot reproduce from our own data would discard a profitable system on a story. It is
   reported every rung, and `CLAUDE.md` §1's "a positive edge that still loses to him is not a success" is superseded
   for this test only, on that evidence.
3. **THE ENGINEERING LINE — a named gap, never a shrug.** If `LB > 0` but the observed good-fill share `f₁` is
   materially below the **86.5%** the target himself achieves (decision 55), the shortfall is *infrastructure*, not
   strategy: it is written up as a specific piece of work (colocation, relay set, multicast breadth, bid level) with
   the SOL/day it is worth, and re-tested. A profitable-but-slow result is a to-do, not a verdict.

**What decision 55 does to the power problem.** §5's "resolvable only at σ ≥ 0.794" was computed without a prior.
The target's measured mix is **f₁ 0.865 / f₂ 0.113 / worse 0.022**, which at our arms is **+12.2% per SOL**. If we
land anywhere near him, M = 300 resolves the benchmark question too, and the "can't tell" band is confined to the
middle ground between his 86.5% and the 63.7% threshold.

### 4a. Two thresholds, not one — and which is the pass rule is the USER's decision

Added 2026-09-20 after the user challenged the wording: I had called 0.637 "break-even", and it is not. The payoff
is lopsided — a good fill earns `a₁ = +0.13373` while a bad one costs only `a_L = −0.00501`, about 27 to 1 — so the
system is profitable at a very low hit rate and only needs a high one to beat the benchmark we chose:

| share of fills landing directly behind the wallet | edge per SOL (rung L0, `Ĉ = 0.00243`) | reading |
|---|---|---|
| **5.4%** | 0.00% | **true break-even** — below this we lose money |
| 30% | +3.42% | profitable, below the target |
| 50% | +6.19% | profitable, below the target |
| 52% (the target's own same-slot share) | +6.47% | profitable, below the target |
| 60% | +7.58% | profitable, below the target |
| **63.7%** | +8.09% | **matches the target's +8.1%** — the threshold in §4 |
| 79% | +10.22% | beats him, and is resolvable at M = 300 |

Both thresholds are reported when the test lands. Which one is the PASS rule is a decision for the user, because
`CLAUDE.md` §1 sets the bar at the target's +8.1% and says plainly that "a positive edge that still loses to him is
not a success" — so as written, a system earning +6.2% per SOL would be **discarded by rule while making money**.
That is a deliberate choice about ambition, not an arithmetic fact, and it is recorded here so it is made knowingly.

**The test's power depends on which question is asked, and the difference is large.** Against "is it profitable?"
M = 300 is ample: an observed 60% carries a band of roughly 53–67%, entirely above 5.4%, so profitability would be
**settled**. Against "does it beat +8.1%?" that same band straddles 63.7% and the honest verdict is **unresolved**.
The "can't tell" region is a property of the benchmark, not of the sample size.

**A caution on reading the target's 52% as support.** His figure is *same slot as the tracked wallet*
(`research/docs/target_live/ENTRY_LATENCY.md`), and his median position in the block is **+362** — being in the slot
is not the same as being immediately behind the wallet, which is what `a₁` pays for. His 52% is evidence the SLOT is
reachable; it is not evidence that position 1 is.

**SE_sample — ONE formula, named 2026-09-20 by the engine owner (revised the same day, after the choice was
explained in plain terms rather than in formulas).** The document had given two incompatible definitions and the
pass line moved between them; a pre-registration whose threshold can be chosen afterwards is not one.
**BINDING: the multinomial band.** `Ê = Σ fₖaₖ − Ĉ` is a weighted sum of **fixed archive constants**, so the only
thing that varies from run to run is which fill positions we land in. Its sampling standard error is therefore
`SE_sample(σ) = (a₁ − a_L)·√(σ(1−σ)/M)` — **0.0032 at σ = 0.20, M = 300**, against the 0.01225 of the rejected
`0.2122/√M`, which is the standard deviation of realised per-coin P&L and describes a different quantity. Pass line
**12.0%** at L0.
**This is NOT a loosening, because it is paired with the §4 realised-P&L gate tightened from 2× to 1×.** The wide
band had been acting as a proxy for the risk that the archive's `aₖ` do not describe our trades; that risk is now
tested directly, against actual SOL, where it belongs. Note also that at these thresholds `SE_syst` (0.005, the
arm-value uncertainty) **dominates** the sampling term — so the band is mostly carrying exactly the doubt the wide
reading was invoked for, and carrying it in the right place.
`SE_syst` is the cell-level uncertainty of the a_k table, weighted by the realized mix, with a declared floor of **0.005** (≥ the largest arm SE used). The fills-per-wallet HHI is reported beside the result.

**Ĉ, measured in the run, not imported:** `Ĉ = tip_buy + P_buy + 0.000005 + r_buy·(P_buy + 0.000005) + m_sell·(tip_sell + P_sell + 0.000005)`. `r_buy` = included-but-unfilled buys per filled position; under `deadline = trigger_slot` it is **strictly higher** than any figure imported from the target, whose builder invariant is `trigger_slot + 8` (`SPEC_CORE.md:252`), so his value is a lower bound only. `m_sell` counts sell copies and retries, which the blockhash lane pays for individually. Ĉ and fₖ are also reported **per landing relay**.

**Realized-P&L consistency gate — TIGHTENED to 1× on 2026-09-20, and it is now load-bearing.** Report actual net SOL per SOL over every round trip. If it differs from `Σ fₖ·aₖ − Ĉ` by more than **1× the combined SE** *(was 2×)*, the verdict is **UNRESOLVED**, never PASS.
**Why it was tightened, and why the two changes are one decision.** The narrow `SE_sample` adopted in §5 is the exact variance of `Ê = Σ fₖaₖ − Ĉ` **only if the archive's `aₖ` really describe our trades.** That is an assumption, not a measurement, and this gate is the only test of it anywhere in the document. Under the old 2× tolerance the gate was slack enough to pass almost anything, so the wide error band had been doing the work instead — i.e. a fudge factor was standing in for a check. **Adopted: make the arithmetic honest and make the assumption testable, rather than hiding the assumption inside a wider band.** If the chain disagrees with the archive at 1 SE, we do not get a PASS on either reading. At 0.01 SOL positions Ĉ/S ≈ 0.8 per SOL, so realized P&L will be large and negative in absolute terms; it is read only as a *shape* check against the predicted per-fill values.

**Adverse-selection check.** Compare the cell-predicted edge of filled triggers against sent-but-unfilled triggers. We win the race partly when no other copier bothered, which correlates with a worse trigger. If filled triggers are systematically worse beyond 1 SE, the filled set's own cell-weighted prediction is what counts — never the pooled figure.

**Exclusions, mechanical and decided in advance.** A send is excluded only if (a) the bot's own reconnect/silence counter incremented in the trigger's slot, recorded in the intent record **before** the send, or (b) the mint graduated between trigger and landing, observable on chain. No human reading logs afterwards. The excluded signatures and their count are published beside the result. **Ê is a mean over fills**; never-included sends cost nothing, are not in the numerator, and are reported as P(fill) — which, with preconf coverage and end-to-end capture, is a **reported primary with a floor**, so that a bot filling 3% of triggers cannot pass as easily as one filling 60%.

**`landing.buy_slippage_bps` is PRE-REGISTERED HERE, because it is a direct dial on the result** *(added 2026-09-20;
its absence was a hole)*. `DECISIONS.md` 58 states in terms that tightening this key "shifts 3.9 points of the
admitted mix from the `a₂` arm back to `a₁`" — i.e. whoever sets it after seeing the fills can move `f₁` and buy a
pass. **Declared now, before any send: the value used for a rung is fixed before its first send, is recorded in the
rung tuple below with its justification, and is NOT changed during a rung.** If it is changed, the rung ends and a
new one begins with its own M. The prior from recorded data is `25 bps`, tie set {1, 25}, hard ceiling 300
(`DECISIONS.md` 58); the live value comes from the shadow distribution of `1 − fill/t_quote` at a quantile declared
before it is looked at (`program/SPEC.md:797`).

**`P(fill)`'s floor is named too** *(added 2026-09-20)*: §4 calls P(fill) "a reported primary with a floor" and never
gives the floor. **Declared: P(fill) ≥ 0.20.** Below that the run is UNRESOLVED regardless of Ê, because a bot that
fills 3% of its triggers has selected its way to a good-looking mix rather than earned one.

**Rungs.** Each is a named tuple `(relay set, buy tip, buy priority fee, sell tip, sell priority fee, buy_slippage_bps)` with fetch timestamp and source URL. Two are pre-registered:
- **L0** — {Helius Sender Max, `fra-sender.helius-rpc.com/fast`}; buy tip **0.001**, buy priority from Helius's live priority-fee API at send time (planning placeholder 0.0002, **not derived**); sell SWQOS 0.000005 + 0.0005. Jito is absent: a 1,000-lamport Jito tip is a guaranteed lost auction and a dead arm.
- **L1** — {Sender Max, Jito FRA}; buy tip 0.0018 (Jito bid) / Sender tip 0.001 + priority 0.0018 — his all-relay landed p50.
- **L2 (node1, buy priority 0.0079)** is **not** pre-registered: node1 is absent from `landing.relays` and `bot/config.json`, and owes `PHASE_AUDIT.md:91` item 13. ~~needs a paid tier~~ — **struck 2026-09-20 (decision 59, the user's correction): node1's landing service needs NO paid plan.** Registration alone enables it at a **2 TPS** default quota, authenticated by the account UUID; a higher quota is free to request. The "paid tier" belief came from node1's pricing page, which prices the *Tx Stream* / *Shredstream* **receive** products, not outbound submission. Cost is therefore no longer a reason L2 sits outside the pre-registration — the remaining reasons are that it is unwired and that the **2 TPS quota is a burst constraint on multicast** (decision 59(e)). Its arithmetic appears below only so the escalation check has inputs; running it needs separate approval and its own entry.

**Escalation — a pure feasibility check, not a forecast.** Run rung L(i+1) only if **some σ ≤ 0.85** (the maximum credible good-fill share, declared now) makes `Ê(σ, Ĉ_L(i+1)) ≥ 0.081` under the conservative allocation. The observed fₖ of the cheaper rung are *not* projected onto the dearer one; that framing blocks every escalation arithmetically and then gets argued around at the moment of decision.

## 5. Sample size and wall clock

`n` is pre-registered as a **distinct-mint count**, because the mint is what drives the SE; the fill count floats under the ≤3-per-mint cap. Writing σ = f₁ + f₂'s good share conservatively (good fills at a₁, everything else at a_L), with SE_sample = 0.2122/√M (the study's own CR1 sd per coin, 0.004744 × √2001):

| Ĉ (r = 1) | σ where Ê = 0 (point estimate) | **σ that PASSES the §4 gate (`LB > 0`)** | σ matching the +8.1% benchmark |
|---|---|---|---|
| L0, 0.00243 | 0.054 | **0.120** | 0.637 |
| L1, 0.00643 | 0.082 | **0.151** | 0.666 |
| (L2, 0.01883) | 0.172 | **0.244** | 0.756 |

*(Solved numerically, `bot/BUILD_LOG.md` 2026-09-20. The band depends on σ, so the threshold is the
fixed point of `Ê(σ) = 1.645·√(SE_sample(σ)² + SE_syst²)`, not a one-shot substitution.)*

> **CORRECTION 2026-09-20, before signature.** §4 gates on `LB = Ê − 1.645·√(SE_sample² + SE_syst²) > 0`, **not** on
> `Ê > 0`. The 5.4% figure in column 2 is where the **point estimate** reaches zero; the gate must also clear the
> error band, so the pass line is column 3. I had quoted 5.4% to the engine owner as the pass line twice, and it is
> not one.

**Correction 2026-09-20, propagated from §4a**: the middle column was previously the only one here and was labelled
"break-even σ". It is not break-even — it is the benchmark-matching share. True break-even is the first column, and
it is far lower because the payoff is ~27:1.

**Pre-registered: M = 300 distinct mints per rung** (≈600 fills, ≈1,200 sends at a fill rate of 0.5 — an *assumption*, replaced by the first 50 sends' observed rate).

**Declared now, and aligned with the §4 pass rule:**
- **The GATE question ("is it profitable?") is amply powered at M = 300.** An observed σ of 0.60 bands roughly
  0.53–0.67, entirely above the 0.054 break-even, so `LB > 0` resolves. A gate verdict is UNRESOLVED only if the
  realised-P&L consistency check in §4 fails or the run aborts short of M.
- **The BENCHMARK question ("does it beat +8.1%?") is reported, and is allowed to come back UNRESOLVED** whenever the
  observed σ falls below the resolvable column above. That is a property of the benchmark, not a failure of the run,
  and **it does not by itself produce a NO-GO** — see §7.
- No interim look at Ê; the design-effect check is computed and recorded before Ê is unblinded.

**Wall clock, from the live rate with its n:** at 27.1 W/hot acts/h (n=12) and fill 0.5, ≈**45 h per rung**; at the audit's ~2.4 W-hot/h, ≈**500 h**. Divide the feed's coverage into both. The honest reading is that L0 alone is 2–21 days, and the ladder may be infeasible on wall clock before it is infeasible on SOL. **Hard abort per rung at whichever comes first: 300 mints, the SOL cap of §6, or 200 hours** — recorded as UNRESOLVED → NO-GO, so exhaustion has a declared consequence instead of becoming the state in which a marginal result gets argued.

## 6. What it costs

At 0.01 SOL positions, M = 300 mints (≈600 fills, ≈1,200 sends, r = 1 so ≈600 included aborts):

| rung | Ĉ per landed position | SOL consumed |
|---|---|---|
| **L0** | 0.00243 | **≈ 1.5 SOL** |
| **L1** | 0.00643 | **≈ 3.9 SOL** |
| (L2, if separately approved) | 0.01883 | ≈ 11.3 SOL |

Plus reclaimable float: nonce accounts 0.00145 × 4–8; the seeded token account 0.00148–0.00157 per open position, returned on close (**15× the position itself — one stranded account after a failed sell dwarfs the trade**, so the orphan sweep is a precondition of the run, not a cleanup afterwards); the one-off `user_volume_accumulator` PDA 0.0013462; program-data rent 0.15–0.30, returned by `solana program close`. Position principal churns and returns.

**This is an explicit lift of spend gate 2.** `CLAUDE.md` §3.5 authorises **one** 0.01 SOL round trip; this asks for **up to 600 round trips at 0.01 SOL, total at most 2.5 SOL consumed, as rung L0**. L1 (up to 5 SOL) and L2 each need separate approval. Fund the hot key with **≈3 SOL for L0 alone**, ≈8 SOL if L0+L1 are authorised together.

## 7. The failure rule, declared now

**Corrected 2026-09-20 to match the §4 pass rule the user delegated.** This section previously failed a rung at
`LB < 0.081` — the benchmark — which contradicted §4's decision to gate on profitability and merely *report* the
benchmark. The failure threshold below is now the gate. The old text would have retired a money-making class by rule.

A rung **fails** when `LB = Ê − 1.645·√(SE_sample² + SE_syst²) < 0` at 1 SOL — the §4 GATE. `LB > 0` but below the
+8.1% benchmark is **not a failure**: it is a PASS with a reported shortfall and, per §4 rule 3, a named
infrastructure task. On the last authorised rung failing the gate:

1. **Lane W hot under the consistency gate dies as a live class** — not "is revisited at a different size". 3 SOL is outside the approved spend gate, and the corrected arithmetic (below) puts the 1-vs-3 crossover at Ĉ > 0.0176, above every pre-registered rung, so a bigger position is *worse* here, not better.
2. **No fill position remains viable.** If `LB < 0` at a fill mix credited mostly to a₁, then a mix credited to a₂ (+0.080 before landing cost) cannot rescue it, because failing the gate means the *observed* mix already priced below cost. Lane C is not a fallback: it is excluded from this test by name and has no a_k-by-fill table to be judged on.
3. **The verdict is written down and the phase stops.** Observed f₁/f₂/f_L, P(fill), preconf coverage, r, Ĉ, Ê and the realized-P&L check go into `FINAL_MATH_ENGINE.json` `landing` (`same_slot_share`, `index_gap_p50` and the fill histogram are all `null` today — verified). **C2 criterion 3 turns PENDING → FAILED and the conditional GO becomes a final NO-GO.** Phase 3 spending stops; the Frankfurt box and Helius Professional are not renewed.
4. **A re-test needs a declared change of mechanism** — a different region or box, an added relay, a different feed — never a changed threshold, and never by pooling the new run with the old. This criterion, unchanged, judges it.

**The prior, stated plainly before you sign.** *(Corrected 2026-09-20: this paragraph was written under the old rule
and called 0.64–0.67 "break-even". It is not — it is the benchmark-matching share. True break-even is σ ≈ 0.054 at
L0. The paragraph below is the honest prior for the **benchmark** question, which is now reported rather than
gating; the **gate** question is far easier to pass and that is the change the correction makes.)*
The benchmark-matching share is σ ≈ 0.64–0.67, and M = 300 only resolves σ ≥ 0.79. The only same-slot evidence we hold is the target's: his same-slot copies sit at index gap **p50 +362**, while the tracked wallets themselves land at index ~200 (`ENTRY_LATENCY.md:36-38`) — the system we are trying to beat is typically hundreds of transactions deep in its own slot, far closer to our a_L than to our a₁. Nothing in the archive counts how many other copy bots buy between the trigger and the first outside buyer, so σ cannot be predicted, only measured. **A plain reading of what we do know says this test is more likely to fail than to pass**, and signing it means pre-authorising the retirement of the project's only passing class on that basis.

## 8. What this test does NOT answer

Whether the edge survives at a live size (fₖ is **assumed** size-invariant from 0.01 SOL; `r` and the `min_tokens_out` slippage-abort rate are **not**, and are re-measured at the live size before any scale-up, as a separately approved step). Whether the exit policy is right — it prices one buy and one flip/hold5 sell and nothing beyond. Whether lane C, W/neutral, LaunchLab or PumpSwap pay. What a later-slot fill is worth — the category is deleted, not valued. Whether the target's +8.1% is the right bar (§2 names the disagreement). Whether the system survives unattended: `PHASE_AUDIT.md:77` records that operations do not exist.
**Rejected fixes.** A minority arm at 0.75 SOL to test size-invariance in-run (20 fills × 0.75 = 15 SOL — it blows the spend gate this entry is trying to lift honestly; deferred to a separate approved step). Keeping a 3-SOL arm in the criterion (unactionable under the 0.75 cap; carried only as the correction below). Crediting later-slot fills at −0.020 from `14_congestion_entry` (wrong population). The Bernoulli cross-check on σ (it sizes a share, is blind to within-arm variance, and its agreement with the fill route was a coincidence presented as a confirmation). Pre-registering `n` as a fill count (the SE lives in mints).
**Corrections carried forward.** (a) The 3-SOL add-back is `flip3 + STUDY/3` = **+0.127062**, not `flip3 − STUDY/3`; δ = **0.011725 over the 1→3 SOL step**; 3 SOL beats 1 SOL only when Ĉ > **0.0176**, not 0.0197. (b) `CLAUDE.md` §8's "only gated-hot entries of ≥3 SOL clear the bar" holds **only under scenario C** (his *average* all-in 0.1225, which is his spray cost: 2.43 failed copies per landed buy). Our nonce lane makes failed **buy** copies free by construction — but not failed sells, which the blockhash lane pays for. At the costs actually reachable here, **1 SOL is the better size.**

**Approval.** I have read §5's wall clock, §6's SOL, §7's failure rule and the prior stated above, and I authorise rung **L0** at up to 600 round trips of 0.01 SOL, at most 2.5 SOL consumed, under this criterion unchanged.

User: ____________________  Date: ____________

## 9. Amendment of 2026-09-21/22 — the two-day Professional trial (SIGNED 2026-09-21 23:51Z, see the foot of this section)

Written before the first send, after the user's review of the budget on 2026-09-21 and three independent refutations
of the first draft (`bot/BUILD_LOG.md` 17:05Z and 17:30Z). Where this section and §§3–7 disagree, this section wins
for the trial; everything it does not mention stands. Every number here is fixed before the first send.

**A. The rung.** The trial runs **L1** — tip 1,100,000 lamports + buy priority fee 1,800,000 lamports (the target's
all-relay landed-buy p50, `docs/PROGRAM_AND_BOT_DESIGN.md:348`), three lanes (Helius Sender, Jito, node1), one copy
each, one nonce per intent; engine file `bot/engine/FINAL_MATH_ENGINE_L1.json` (sha256 `a69697bd…`). Ĉ(L1) ≈ 0.0064 SOL
per landed position at r_buy = 1. **L2** (priority 7,900,000, his node1 p50; `_L2.json`, `c0807fdb…`) is pre-declared
as the escalation if the L1 look shows our copies included but out-prioritised. L0 (tip only) is the cheaper
follow-up on a paid month, not part of the trial.

**B. The pass rule for the trial is the profitability GATE** (§4: LB > 0 at 1 SOL). The benchmark (+8.1%) is reported,
not gated; it is resolvable only at observed σ ≈ 0.71–0.74 at M = 300 (§5/§7's "0.79" predates the multinomial band).

**C. Sequential looks, replacing §5's "no interim look".** Looks at M = 50 / 100 / 200 / 300 distinct mints, z = 2.241
(one-sided 0.05 over four looks) at every look. Pass lines at L1: **12 of 50** (σ ≥ 0.24), 0.204 at 100, 0.177 at 300.
STOP-FAIL when the upper 2.241 bound of f₁ (binomial on M mints) is below the final pass line — at M = 50 that is
≤ 1 good mint of 50 (§5's Ê-based futility was unreachable by construction and is struck). An estimate reported from an
early stop carries the note "conditional on stopping; biased upward by ≈ +0.01 in σ at true 0.30, ≈ +0.05 at 0.20".
The cell-weighted Ê (§4) is binding from M = 100; at M = 50 the unweighted Ê is reported beside it.

**D. The realised-P&L consistency gate, rewritten so it can resolve at 0.01 SOL and at 1 SOL.** Compare the realised
GROSS return per SOL over the landed round trips (sale proceeds vs entry, pump fees inside, BEFORE tips / priority /
base fees) with Σ fₖ·aₖ, one-sided at 1.645 × the SE of the difference, where that SE includes the realised per-coin
term 0.2122/√M. Ĉ is measured separately in absolute SOL from the relay log and the chain (§4a's formula) and applied
at 1 SOL. The tolerance of "1× the combined SE of Ê" is struck (it was the prediction's SE, not the difference's).

**E. Preconditions for the trial.** The shadow window is **≥ 4 hours** on the real feeds (was ≥ 24 h): the coverage
go/no-go (≥ 0.50 of listed-wallet buy triggers sighted before their slot ends) is made ONCE at its end and not
revisited; `buy_slippage_bps` for the rung = the **90th percentile** of `1 − fill / t_quote` at position 1 over all
lane-W triggers of the window, **capped at 300**; the send gate (`landing.max_trigger_age_ms`) from the same window's
histogram; the hour-of-day range the window covered is recorded beside the result; coverage keeps being counted in
the live run. Nonces and the deploy happen during the window. Preconf regions: **fra + ams** in the live phase (the
user's decision, 2026-09-22: the box is in Nuremberg; a far leader's preconfirmation lands in S+1, worth a_N ≈ 0).

> **Note of 2026-09-22 00:50Z, before the first send (E amended by measurement).** (1) The pre-confirmation feed
> is OFF for the trial — DECISIONS 70: it leads LaserStream by 7–8 ms at ~650k credits/h; the region clause is moot.
> (2) The slippage quantile cannot be measured in shadow as E says: with nothing sent, the paper fill IS the quote, so
> `1 − fill / t_quote` is zero by construction there. **Declared now**: the 25 probes run at the pre-registered prior
> **25 bps** (§4a); the 1-SOL phase's value = the **90th percentile of `shortfall_bps` over the probes' landed buys at
> position 1** (the `buy_landed` lines), capped at 300, and it is written into the L1/L2 engine files before the first
> 1-SOL send. (3) `landing.max_trigger_age_ms` = the 90th percentile of the act-age histogram of window 2
> (LaserStream-only), rounded up to the next 5 ms, written the same way.

**F. The machine check: 25 probes at 0.01 SOL** on every lane-W class (fills land, sells land, aborts read right,
close-outs run), before any 1 SOL position. Probe rows are excluded from the 1-SOL phase's figures and reported on
their own line; their fill positions count toward σ for lane W hot.

**G. The live phase at study size — "first live run at 1 SOL".** Every class the engine acts on; **one open position;
size = min(1 SOL, balance − fee reserve)**; hourly SOL cap OFF; failed-copy fee budget 0.15 SOL/h; **pause new buys
when the hot key has lost 0.5 SOL since the phase began** (positions still exit; the pre-declared review: resume if
the losses are market with fills where they should be, stop if machine; after a resume the hard stop is a further
0.25 SOL). Every fill counts toward σ (a landing does not depend on size); realised P&L is reported per class. This
is the user's explicit lift of `CLAUDE.md` §3.5's ≤ 0.75 SOL gate to 1 SOL, on the study's own sizing result (§7).

**H. The trial's credit budget: 5,000,000 on the Professional key, scorer and bot together.** Scorer 46k/h (pump only,
ceiling = its meter at the key switch + 2.2M), sidecar ~1.5k/h, bot: LaserStream ≈ 47k/h + preconfirmations 10
credits/message (measured in the first hour), WebSocket OFF. The bot's lifetime budget is set so that the total cannot
pass 5M; when the first hour's preconf rate shortens the run, the run is shortened, the budget is not raised. A
budget stop ends the run like HALT: no new buys, open positions exit, then stop.

**I. Funding.** 2.5 SOL on the hot key `SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG`: ≈ 0.3 for deploy, nonces, the
volume-accumulator PDA and the 25 probes; 1.5 for the 1-SOL phase with its 0.5 SOL loss stop; the rest margin.

**J. `≤ 3 per mint`** (§3 says sends, §5 says fills): it is **fills**.

**Approval of the amendment.** I have read §9 A–J and authorise: the deploy with the cold key as upgrade authority;
the 25 probes; the 1-SOL phase under G; the credit budget under H.

User: **mdghlas (the engine owner), in chat: "i approve for all whats including spending sol by claude"**
Date: **2026-09-21 23:51Z** (recorded verbatim by the assistant before any send; the hot key held 2.7 SOL at that moment).
Scope as the user stated it: everything in §9 A–J, including the assistant spending SOL from the hot key within §9's
limits (deploy + nonces + probes ≈ 0.3 SOL; the 1-SOL phase with its 0.5 SOL loss stop; 4.5M credits combined).
The two moment-of-action go's (the deploy, the first live send) are covered by this approval; the assistant still
announces each before doing it.
