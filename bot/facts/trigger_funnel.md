# The trigger funnel: 216 seen, 14 acted — what each refusal is, and what it costs

Source run: `bot/out/shadow1h_20260919T114452Z/` (3,602.06 s, 127,895 frames, 0 gaps, 0 drops, 25,932 kB RSS).
Figures recomputed from that run's logs, `bot/data/follow_list.json`, the target census and the study
results. **[measured]** computed here, **[doc]** read from a file, **[open]** not established.

## 1. The funnel, exactly

127,895 frames → 126,931 discarded `not_listed` at the detector → **216 decisions**, of which **95 are
SELLS** by listed addresses and **121 are BUY triggers** — the honest denominator. **14 acted = 11.6 % of
buys** (C/good 8, C/strong 1, W/hot 3, W/strict 2) [measured]. `bot/BUILD_LOG.md:296` says "8 lane-C
launches" among the 14; the log says **9** — correct that line.

Skips (`run_summary.json runtime.by_reason`): listed_but_sell 95, class_unmapped 47, holder_reward_launch
24, non_sol_quote 20, age_out_of_range 7, not_listed 7, age_unknown 2.

## 2. Each refusal: economic rule, unverified template, or neither

**Refused by a measured economic rule — correct, keep refusing (54 of 121 buys).**
- `class_unmapped` 47 — all lane W, list class `neutral`, 14 distinct wallets. `engine_class_of`
  (`decide.rs:240-255`) maps W `neutral` only when `consistent == Some(true)`, and the `consistent` key is
  present on **0 of 500** follow-list entries. Wallets that are **not** consistent measure
  **−0.0083 ± 0.0005** flip on 78,061 held-out triggers (41,720/day) [measured, `18_wallet_luck/
  luck_result.json` "NOT consistent"]. The gate that lets the good ones through is scorer work W-D
  (`bot/facts/scorer_changes.md:233-238`) / RECOMMENDATIONS C.6.
- `age_out_of_range` 7 — ages 394…2,529 slots against the engine row's `coin_age_slots` [1,300] [measured].

**Refused because a field or a template is not yet verified — nothing says they lose money (46 of 121).**
`holder_reward_launch` 24 (22 C/good + 2 C/strong, 24 distinct mints, all lane C) — §3. `non_sol_quote` 20
(12 C/strong + 8 C/good) — the narrow-first scope (CLAUDE.md §4), decided by the heuristic
`ix.accounts.len() > 16` (`bot/src/detector/tier2.rs:459-473`). `age_unknown` 2 — both in the first minutes
before the curve cache held the create; it ended the hour at 2,760 mints, 0 evictions [all measured].

**Not entries at all.** `listed_but_sell` 95 — `decide.rs:282` refuses a listed address's SELL before the
list lookup; these are the exit engine's `protect.lead_sell` / `creator_sell` inputs, and the interrupt fired
twice this hour (`sales_by_reason.lead_sell = 2`). `not_listed` 7 — all 7 leads are in the list as **creator
only**, making ordinary lane-W buys, so `get_role(lead, Wallet)` misses by design; the scorer never gated
their wallet record [measured, decisions joined to `follow_list.json`]. **Correct forever: 95 + 7 + 7 = 109
of 202 (54 %), plus most of the 47 (see §4).**

## 3. Holder-reward launches: an unverified derivation, not an edge judgement

- The refusal, in code: `decide.rs:347-352`, lane C only —
  `if l.is_holder_reward != Some(false) { return Skip(HolderRewardLaunch) }`, fail-closed on `Some(true)`
  **and** `None`. The comment names the reason: the curve's creator is `PDA(PUMP, ["holder-rewards", mint])`,
  so `creator_vault` would derive wrong [measured]. The binding spec says it twice and says these coins are
  to be traded once pinned: `program/SPEC.md:598` and `:1296` Q-C2 ("Refused until T-B9h pins … — **then
  acted on**") [doc].
- **T-B9h is specified and not built.** `SPEC.md:1151` defines it, `BUILD_LOG.md:42` lists it under that
  round's "New tests"; the delivered suite is 59 tests and `grep -r holder program/src program/svm-tests`
  returns **zero** matches [measured]. The fixture at `SPEC.md:1059` was never dumped.
- **The study never priced these coins, in either direction.** Row scope is
  `in_scope = (venue == "pump_curve" and sol is True and hr is False and cr != ZERO)` [measured,
  `study_final/results/00_data_layer/build_rows.py:91`], pre-registered in PRE_REGISTRATION §4.2 for a
  **recorder bug** (mis-attributed creator), not for economics. Excluded: 197,656 labelled from the row +
  321 from chain = **197,977 of 792,264** pump.fun SOL rows = **25.0 %**; 592,411 kept (W 554,117 /
  C 38,294) [measured, `00_data_layer/scope_and_split.json`]. So lane C `good` (+0.100 ± 0.014) was measured
  on non-holder-reward coins only, and no figure exists to set against +8.1 % in either direction.
- The only mechanical difference is who owns the 30 bps creator fee; the curve layout is identical, the flag
  is byte 124 of the 151-byte `BondingCurve` [doc, `program/facts/spec_evidence.md:121,288-293`], and the
  on-chain program needs **nothing** — it passes `creator_vault` through and derives no PDA
  (`SPEC_CORE.md:115`). Lane **W already trades these coins** ungated: `book.rs:117` refreshes the creator
  from every `TradeEvent`, which carries the real on-chain value [measured].
- [open] Whether the 24 were `Some(true)` or `None` was **not read directly** — the triggers log carries no
  `is_holder_reward` field. It is inferred from 9 other lane-C launches passing the same gate in the same
  hour. A raw base64 `getAccountInfo` on byte 124 of the 24 curves would close it.
- [open] Is `holder_rewards_bps` additive to the 95 + 30 bps or does it replace the creator fee? One decoded
  sample only (the target's 1.8 SOL router-0x0e buy, `program/facts/pump_wire.md:234`: bps 30, 5,400,000
  lamports = 30 bps of gross), which does not record that event's `creator_fee_bps`. `wire/quote.rs:32-47`
  prices `protocol_bps + creator_bps` only — if additive, `min_tokens_out` is ~30 bps optimistic on the
  lane-W holder-reward buys we **already** make. Decide it alongside T-B9h.

## 4. `class_unmapped` is not 47 trades of lost money

The gates in the decision log leave **19** of the 47 (11 wallets, 0.66–3.0 SOL): 27 fail the 0.5 SOL
curve-side floor (`PROV_MIN_TRIGGER_LAMPORTS`, `engine_json.rs:41`), 1 is a declared bound not a size; none
are mayhem, self-buy or past the 60 SOL depth cap [measured]. The age window [1,300] cannot be
applied from this file — `class_unmapped` fires **before** the age gate (`decide.rs:293` vs `:313`), so
those rows carry no `age_slots`. A parallel pass that reconstructed age put survivors at **9** (4 wallets),
but its floor count (19) disagrees with the log's 27, so treat **9 as provisional, 19 as the log-verifiable
ceiling** [measured/open]. Either way only 30.3 % of ≥5-coin wallets passed the consistency gate on the
held-out half (1,443 of 4,757) [measured, `FINAL_MATH_ENGINE.json list.consistency`], and 9–19 rows from
4–11 wallets is far too lumpy for that rate.

## 5. Would a live system have made these 14 trades? No — two separate reasons

1. **The risk caps.** `bot/config.json` has `max_open_positions: 0`, `max_sol_per_position: 0.0`,
   `max_sol_per_hour: 0.0`, and all **14** acted decisions carry `risk_veto: max_open_positions` [measured,
   `run_summary.json risk_vetoes`]. In shadow the veto is recorded and the paper position still opens;
   live, `decide.rs:400-404` returns `Skip(RiskCap)` — **14 → 0** until the user sets caps.
2. **The holder-reward flag has no pre-confirmation source.** `tier2.rs:471` always sets
   `is_holder_reward: None` from the `create` bytes; `ingest.rs:586-599` fills it only from the
   `CreateEvent` tail, which exists on the post-execution WS feed and not on a pre-confirmation frame
   [measured]. With `None`, `decide.rs:351` refuses — so on the production entry feed **all 53 lane-C
   launches die and the 9 lane-C trades become 0**, leaving 5 of 216 (2.3 %). A parallel pass tested the
   obvious substitute (derive the holder-rewards PDA and match the `create` `creator` argument): **0 of 53
   match**. Largest live-vs-shadow gap in the run, recorded nowhere else. [measured/open]

So the 14 are a paper measurement of a 66-h-stale list plus a static class map at zero risk caps.

## 6. Rate, against the target

From `research/docs/target_live/census_decoded.jsonl` (11,663 rows, 24.935 h), intents grouped as
`(signal_id, mint, slot//4)` [all measured here]:

| target | value |
|---|---|
| own buy transactions | 3,009 = **120.7/h** |
| buy **intents** / **landed** buys | 1,891 = **75.8/h** / 972 = **39.0/h** (51.4 % land) |
| distinct coins attempted / filled | 1,201 = 48.2/h / 743 = **29.8/h** |
| lane 16 (≈ our lane W) | 1,153 intents = 46.2/h, 458 landed = 18.4/h (39.7 %) |
| lane 1 (age-0 copies) | 674 intents = 27.0/h, 471 landed = 18.9/h (69.9 %) |

Cross-checks agree: 79.1 intents/h, 36.5 landed/h over 75.2 h [doc, `PROGRAM_AND_BOT_DESIGN.md:329-339`];
~780 positions/day = 32.5/h [doc, `TARGET_WALLET.md:119`]. Ratios: 14/h vs his 75.8 intents/h = **5.4× fewer**; vs 39.0 landed/h = 2.8×; wallet lane 5/h vs 46.2 = 9.2×;
distinct coins 13/h vs 29.8 = **2.3×** (he sprays 2.5 copies per coin, we would send one). Not comparable:
his 177 self-chosen tracked wallets [doc, `08_target_entries_sizing/RESULT.md:3`] against our 500-entry list
of 2026-09-16T17:52:15Z, **66 h stale**, of which only **47 entries (9.4 %) fired at all**; his 39/h are
landed, our 14 are paper; and 54 % of his intents pay a fee and get no position (61.4 SOL in 75 h).

**The ingest is not the constraint.** The list's own declared rate is Σ`triggers_per_active_day` =
5,733/day = **239/h**; we saw **216/h** [measured]. The whole gap between 216 and 14 is the decision engine.

**Right expectation for the finished system:** C.6's act-now tier is 5,201 hot rows over the 44.9 h held-out
half = **115.8/h** (540 gated wallets, 267 trading; the looser G1 gate gives 7,965 = 177.4/h) [measured,
`18_wallet_luck/luck_result.json` G3/G1 "hot rows only"]. There "hot" is a per-trigger runtime condition; in
our list it is a static label on 46 wallets, which is why we saw 9 hot buy triggers an hour. So **116–178
acted triggers/h** once the v1 scorer emits the tier and the bot evaluates hot at runtime — 8–13× today,
1.5–2.3× the target's own intent rate. [open] That tier was measured on 540 wallets (493 after dev-side
removal) and fits the 500-address cap only if the list carries no creators; ours spends 209 of 500 slots on
creators, and nobody has made that budget decision.

## 7. What is owed, in order

1. Count the accounts in the 53 recorded `create_v2` frames and read the quote mint — `non_sol_quote` fires
   on 37 of 53 launches (**70 %**), not credible for listed-creator pump launches. Cheapest high-value
   check; if the heuristic is wrong we refuse up to 20 lane-C triggers an hour for nothing. [open]
2. Find a pre-confirmation source for `is_holder_reward`, or lane C is unavailable on the production feed
   (§5.2). [open]
3. Run the **exploratory** holder-reward arm on the ~197k recoverable v5 rows (admissible under
   PRE_REGISTRATION §6.1; only the 19,215 pre-fix quarantined rows are unusable) — position 1, coin-clustered
   SE, net of the 0.1225 SOL landing cost — **before** the template work. [open]
4. Then T-B9h + the PDA helper + the `CurveCtx::for_launch` creator choice + the quote fee term (~1 day, ELF
   untouched); if `CreateEvent.creator` already emits the PDA, `book.rs:91` is already right. [open]
5. Scorer v1 (W-D consistency field) — worth 9–19 of the 47, not 47. Then the 24-hour run: one hour sampled
   9.4 % of the list and carries no error bar, so nothing here should be planned against until it runs.

## 8. Phases (asked directly)

- **Pro Helius key — end of Phase 2**, before the 24 h run: that exit criterion requires "pre-confirmation
  hit rate measured" (`bot/PHASE2_PLAN.md:27`) and `preconfSubscribe` is Professional-only (500 addresses,
  10 credits/message, CLAUDE.md §3.2). The client is already written behind config.
- **Program deploy — Phase 1 exit / Phase 3 start**, user approval + cold upgrade authority; exit criterion
  one **0.01 SOL** round trip on mainnet (`docs/archive/BUILD_PLAN.md:15-17`).
- **VPS same-slot landing test — Phase 3**, budgeted at **~0.01–0.10 SOL** (`docs/archive/BUILD_PLAN.md:27`), gates
  0.01 → 0.05–0.10 → ≤0.75 per position (CLAUDE.md §3.5). 2 SOL is a hot-key float, not a test size: at the
  target's average all-in landing cost (0.1225 SOL/position) a 1 SOL entry returns +0.016 and only ≥3 SOL
  hot gated buys clear the +8.1 % bar (+0.086) [doc, RECOMMENDATIONS C.6 step 19]. 2 SOL buys the landing
  measurement, not a verdict on the edge.
