# From the study to the engine

The bot contains no hand-typed trading number. Every rule that moves money is read from
`research/docs/study_final/results/FINAL_MATH_ENGINE.json`, which the study writes. This file says what
that file must contain, what is already known, and what the study decides.

## 1. What is known before the study [measured]

| fact | value | source |
|---|---|---|
| the bar | target net ≈ +8.1% per SOL (≈ +14% gross) | `research/docs/target_live/CENSUS_RESULT.md`; memory `study-success-bar-is-the-reversed-target` |
| deployed list, scored on the rows that selected it | +0.079 to +0.099 SOL per SOL | `research/docs/study_final/interim_exit_replay/RESULT.md` |
| honest list (registered before the median slot) | +0.014 to +0.027 | same — the deployed figure is ~5× circular |
| reachable-fill edges | creators +0.006 to +0.017; hot wallets +0.037 to +0.048 | `research/LIVE_SYSTEM_DESIGN.md` line 232 |
| round-trip cost | ~2.5–2.7% of position | same |
| consistency gate (4.5 days) | lane W ≥5 coins: consistent +0.0701 ± 0.0029 vs not −0.0074 ± 0.0009; lane C ≥5 launches +0.0722 ± 0.0062 vs −0.0103 | `research/docs/study_final/strict_list_design/measurements.json` |
| depth as a lever | peaks +0.0218 at 10 coins, +0.0001 at 100; negative past 200 triggers | same, `depth_study/` |
| skip overlay on rows | 5 of 639 cells positive vs 122 negative; nothing repeats out of sample | `interim_exit_replay/` |
| oracle ceiling, lane C position 1 | best real policy hold_6_lead +0.0356 vs oracle +0.1253 (28% captured) | `research/math_engine_v3.json`, `RESUME_STATE.md` |
| one slot late | negative in every entry class on the rows | `DAY5_EXECUTION_PLAN.md` §C2 |
| study cost model | 1.25% pump fee per side, 0.0011 SOL buy tip, 0.001005 SOL per sell, own fill impact carried | `research/MATH_ENGINE_V3.md` |

## 2. What the study decides [pending: study], in the order of `DAY5_EXECUTION_PLAN.md` §B

1. Whether the skip rule's mechanism (price ≥ 1.10× previous chunk; buying still positive) predicts
   forward return — the primary question, on pump-curve SOL rows only.
2. Whether deferring a chunk on that signal beats not deferring (the policy).
3. The three v3 confirmations: the G-rule conditional, the creator class gate, the hot-flag separation.
4. The wallet-list confirmations: does registration carry forward excess (if not, **no list, no
   system**); do busy-share, own-entry quality and creation-slot history predict less excess (each
   decides whether a gate stays).
5. Exploratory, reported separately: the tails (his exit schedules replayed on our triggers; the
   price-only skip arm), the target exit-trigger questions, non-pump venues, other sizes and positions.

Plus, from §E: the consistency gate derived on the first half and confirmed on the second; the strict
list spec rebuilt with thresholds declared before looking.

Five traps that already fired on real data and must be handled (`DAY5_EXECUTION_PLAN.md` §C): count
distinct **mints** for lane C, not clusters; compute the median split on **in-scope** rows; embed the
follow-list **snapshot** used; define "buying fades" by a **decline**, not a sign; say **which list** every
figure is on. And the data-quality rules of `DATA_QUALITY_FOR_ANALYSIS.md`: the hourly coverage series as
a covariate, the split checked against the 2026-09-14 degradation, headline results rerun on the clean
period, and "not enough clean data to decide" as its own verdict.

## 3. GO / NO-GO (`DAY5_EXECUTION_PLAN.md` §C2, written before the data)

Stop if any holds: registration carries no forward excess; the consistency separation fails to replicate
at 2 clustered SEs on the held-out half; the same-slot landing test fails. Stop if two hold: the honest
edge stays ~+0.02 with no path to 2–3 SOL sizing; no exit policy separates from its runner-up; landing
cost exceeds the honest edge at the size we can run. **Proceed only if a consistency-gated list clears
landing costs at a size we can run, on data that did not select it** — and, per the bar, only if the
projected net per SOL is in the neighbourhood of +8%, or the plan says how it gets there.

The landing test needs real SOL and the user's approval: the study names it pending and never runs it.

## 4. `FINAL_MATH_ENGINE.json` — what the bot reads [design; the study session may extend it, never drop a field]

```json
{
  "generated_at": "…", "study_window": {"from": "…", "to": "…", "clean_until": "2026-09-14T16:00Z"},
  "verdict": "GO | NO-GO | INSUFFICIENT", "verdict_reasons": ["…"],
  "bar": {"target_net_per_sol": 0.081, "our_projected_net_per_sol": null, "se": null},
  "list": {"source": "scorer follow_list.json", "gate_set": "deployed | consistency", "consistency": {"min_coins": 5, "rule": "…"}},
  "classes": [
    {"lane": "W", "class": "…", "group": "…", "act": true,
     "size_sol": 1.0, "max_fill_position": 1, "coin_age_slots": [1, 300], "busy_max_other_wallets": 2,
     "edge_per_sol": {"mean": 0.0, "se": 0.0, "n": 0, "discordant": 0, "tie_set": ["…"]},
     "exit": {"base": "hold_k_lead | flip | ladder_30_17x4 | …", "overlay_enabled": false,
              "overlay": {"price_ratio": 1.10, "max_deferrals": 1},
              "protect": {"lead_sell": true, "creator_sell": true, "timeout_slots": 90}}}
  ],
  "landing": {"relays": ["helius_sender_fra", "jito_fra"], "tips_lamports": {"buy": 1100000, "sell": 1000000, "jito_sell": 110000},
              "priority_fee_lamports": {"buy": 0, "sell": 0}, "failed_copy_budget_sol_per_hour": 0.0},
  "risk": {"max_open_positions": 0, "max_sol_per_position": 0.0, "max_sol_per_hour": 0.0, "credits_per_day": 0}
}
```

Rules for the file: every number carries n and SE where it is a measurement; every `act: true` class
names the tie set it was chosen from; the `landing` block starts from the target's constants and is
overwritten by the landing test; the `risk` block is filled by the user, never by the study.

## 5. What changes in the scorer after the verdict

- Implement the consistency gate as a real gate with declared thresholds (not `strict_list_design/DESIGN.md`).
- Emit `exit` per entry in `bot_hints` from the confirmed table, so the list carries the rule.
- Keep `--follow-top 500` (the pre-confirmation cap); if node1 is used, add a `--follow-top-fast 200`
  view of the same list.
- Only then: widen venues (PumpSwap scoring first, since exits already need it).
