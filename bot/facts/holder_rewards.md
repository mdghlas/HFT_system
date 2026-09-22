# Holder-reward coins: what they are, what they pay, and what to build

2026-09-19, the adversarial check on two runs (`bot/out/analysis/holder_rewards_edge.md` + `.json`,
`holder_rewards_fee.md`). Every cell in §2 and every identity in §3 was **recomputed independently**
here from the same primaries (one streaming pass, 38 MB peak RSS).

## 1. What a holder-reward coin is

- A pump.fun `create` argument, `is_holder_reward: OptionBool`, last of the EOF-tolerant trailing args
  (`… creator, is_mayhem_mode, is_cashback_enabled, creator_fee_bps, is_holder_reward`); also byte 124
  of the 151-byte `BondingCurve` and a `CreateEvent` field [doc, `spec_evidence.md:288-293`]. Its only
  mechanical effect: the curve's `creator` becomes `PDA(PUMP, ["holder-rewards", mint])`, so the 30 bps
  creator fee goes to holders instead of the launcher [doc; confirmed arithmetically in §3]. Curve
  layout, quote maths, buy/sell instructions and the on-chain executor are unchanged.
- **A quarter of the market:** 197,989 of 995,300 pump.fun SOL-quoted archive rows carry the flag
  (19.9%); the study's scope file counts 197,977 of 792,264 in-window rows (25.0%). The study excluded
  all of them (`build_rows.py:91`) for a **recorder bug** (mis-attributed launcher), never for
  economics [measured; PRE_REGISTRATION §4.2].

## 2. Do they carry a different edge? No — and the split is what proves it

Arms, population, split and three thresholds were declared as a literal at the top of
`bot/scripts/analysis/holder_rewards_edge.py` and applied by generic code. My audit [measured, read
line by line]: the population **is** post-fix and admissible (`venue=pump_curve`, `sol=1`,
`creator != ZERO`, `era=v5`, `s >= 446,499,938` — the recorder fix, from `scope_and_split.json` —
`hrsrc=row`, in-window), the same seven conditions on **both** groups; the baseline is the **same
window, same conditions**, `hr=0`, so the only difference is the flag; the SE is **coin-clustered**,
algebra identical to `studylib.cr1_mean`; the declaration reads **pre-hoc** (generic threshold code,
all four cells fail one of them, post-hoc caveats labelled); no argmax — the four declared cells only.

Recomputed by me, per SOL at scenario A (= the study's own sim value), coin-clustered SE:

| lane / exit, 1 SOL | half | holder-reward (n / coins) | ordinary baseline (n / coins) | difference |
|---|---|---|---|---|
| W flip | derive | +0.0106 ± 0.0009 (61,422 / 2,473) | +0.0015 ± 0.0007 (130,033 / 7,151) | **+0.0091 ± 0.0012** (7.9 SE) |
| W flip | confirm | +0.0113 ± 0.0007 (110,557 / 3,693) | +0.0116 ± 0.0006 (218,150 / 10,961) | −0.0003 ± 0.0010 (tied) |
| C hold5 | derive | +0.0151 ± 0.0029 (3,702 / 3,702) | +0.0138 ± 0.0014 (12,569 / 12,568) | +0.0013 ± 0.0033 (tied) |
| C hold5 | confirm | +0.0426 ± 0.0029 (4,555 / 4,554) | +0.0301 ± 0.0014 (17,090 / 17,090) | **+0.0125 ± 0.0032** (3.9 SE) |

3 SOL is the same one notch lower (W confirm −0.0002 ± 0.0009; C confirm +0.0115 ± 0.0030). **Neither
separation replicates, and they fall in opposite halves** — either half alone would have produced a
confident wrong claim. Sim coverage 100%: no cell thinned. Costed, holder-reward confirm half, per SOL
(gross / after 1.25% each side / A / B / C): lane W 1 SOL +0.0391 / +0.0134 / +0.0113 / +0.0070 /
−0.1090; lane C 1 SOL +0.0712 / +0.0447 / +0.0426 / +0.0383 / −0.0777; lane C 3 SOL +0.0650 / +0.0387 /
+0.0380 / +0.0365 / −0.0022 — the reconstruction reproduces `FINAL_MATH_ENGINE.json`'s own rows to 8
decimals [measured here]. **Every cell fails the +0.081 bar at scenario B**, the best by a factor 2.1.

**Two corrections to the edge report's framing** (its numbers are right; the wording is not):
(1) criterion 3 ("clears +0.081 at B") is **uninformative here** — the ordinary baseline fails it too
(best baseline cell +0.0258 at B); these are **ungated** universes, while the bar applies to the
engine's gated classes (+0.1367 at A for gated hot buys), so the finding that matters is criterion 2.
(2) "the difference flips sign" overstates it: in all four half-cells the holder-reward mean is equal
to or above the baseline and the one negative is −0.0003, i.e. zero. The defensible reading is **never
measurably worse, sometimes apparently better, nothing that survives the split.**

[open] Both groups are restricted to launches the recorder witnessed under v5 (symmetric rule, but it
drops 81,717 baseline rows against 248 holder-reward ones): witnessed-ordinary vs witnessed-holder-
reward, not the whole market. [open] The sims never credit the holder reward earned while holding
(conservative, unquantified; both arms sell within 1–5 slots).

## 3. The fee identity: REDIRECT, not additive — `quote.rs` needs no change

Verified by me from that run's per-trade dump (6,316 landed holder-reward trades, 1,249 coins, from
`~/target_wallet_live/target_bodies/bodies.jsonl`, 0 RPC credits) [measured]:
- `creator_fee == holder_rewards` on **6,316 / 6,316**; `creator_fee_bps == holder_rewards_bps` on
  6,316 / 6,316; `TradeEvent.creator == PDA(PUMP, ["holder-rewards", mint])` on 6,316 / 6,316.
- On the 3,656 SOL-quote trades the creator-vault delta equals `creator_fee` 3,656 / 3,656, and **no
  other account is ever credited those lamports** (the pre-declared arm-killer never fired). The charge
  is exactly `net + ceil(net·95bps) + ceil(net·creator_bps)` — re-checked on all 3,656 rows, and that
  is what `wire/quote.rs:32-47` already computes.
- Every SOL-quote holder-reward trade charges **30 bps** (3,656 / 3,656, 764 coins); the 100–300 bps
  rates occur only on token-quote coins, which `decide.rs` already refuses.

**Adding a `holder_rewards_bps` term to `quote.rs` would be an active error** — double-charging 30 bps,
making `min_tokens_out` ~30 bps pessimistic and losing fills we should take.

## 4. RECOMMENDATION

**(1) Do we trade them? Yes — as breadth, not as a new edge, at the sizes and exits already decided.**
Same fee, same curve, same maths, no return difference that survives the split.
- **Lane W: already trading them; keep doing so.** `book.rs` refreshes the creator from every
  `TradeEvent`, so the real on-chain creator (the PDA) is used. 95.4% of the lost rows (171,979 of
  180,236) are lane W. **Lane C: unblock once the derivation is pinned (below), same class rules, same
  sizes** — no premium, no separate class; the +0.0125 confirm gap did not replicate, do not spend it.
- **Keep excluding zero-key-creator rows** (17,420, 8.8% of flagged): the recorder never saw the launch,
  the launcher's sells read as outside flow, lane C's creator features are blank.
- **Universe:** readmit the 180,236 admissible rows (+49.4% lane W, +27.8% lane C on this window) by
  amending `build_rows.py:91` and its inheritors. The **live scorer needs no change** — it has no
  holder-reward refusal and has recorded these launchers correctly since v5.

**(2) What to build, in order**
1. **Parse the flag — `detector/tier2.rs:471` and `:688`, where `is_holder_reward: None` is hard-coded.**
   Needed *regardless of holder rewards*: `decide.rs:351` fails closed on `None`, so today **every**
   lane-C launch off the pre-confirmation feed is refused. Walk the EOF-tolerant trailing args
   (`is_cashback_enabled` OptionBool, `creator_fee_bps` OptionU64, `is_holder_reward` OptionBool) and
   map exhausted bytes to `Some(false)`, never `None`.
2. **Validate that parse before it gates money:** compare it against `CreateEvent.is_holder_reward` on
   confirmed LaserStream frames in shadow mode — a mismatch counter at zero over a day of launches
   catches an arg-layout error before a wrong `creator_vault` does.
3. **Creator derivation:** flag true ⇒ `creator = PDA(PUMP, ["holder-rewards", mint])` and
   `creator_vault = PDA(PUMP, ["creator-vault", that PDA])` (`SPEC.md:598`, Q-C2 `:1296`).
4. **T-B9h in the SVM harness** (`SPEC.md:1151`): on a holder-reward fixture assert the curve creator is
   that PDA and that a SELL with the doubly-derived `creator_vault` succeeds. Specified, never built
   (`grep -r holder program/src program/svm-tests` is empty). **It is the gate** — the program needs no
   change; it passes `creator_vault` through and derives no PDA.
5. **Quote term: none.** Add instead a regression test asserting `creator_fee == holder_rewards` on a
   holder-reward `TradeEvent`, and one comment at `wire/quote.rs:32` recording why no holder term
   exists.

**(3) What stays open**
- Whether the consistency gate lifts holder-reward wallets like ordinary ones — untested, needs its own
  pre-registration, and it decides whether readmission changes the engine's number. Nothing here
  changes the engine's rules or its +8.1% problem.
- [**CONFIRMED and FIXED 2026-09-20**, `bot/BUILD_LOG.md` "detector debt review"] the BUY path took
  `curve.fee_bps` / `curve.creator_fee_bps` raw while the SELL path fell back to the cached `FeeConfig`
  tier, and `book.rs:99-101` seeds a `create`-discovered coin with both at 0. It **is** reachable: the
  case is not only lane C — any coin whose first ever buyer is a listed wallet (a launch with no dev
  buy, or one whose dev-buy `TradeEvent` we never saw) keeps 0/0 until its first trade, and `decide()`
  has no "must have traded" gate. Measured on the fix's own regression test
  (`runtime/tests.rs::a_first_ever_buy_is_priced_at_the_fee_config_tier_not_at_zero`): the zero-fee
  floor sat **~102 bps** above the tier's — not the full 125, because the trigger's own buy was
  projected at zero fees too and gave part of it back. At the provisional allowance (0 bps) that is a
  guaranteed on-chain revert. The fix fills the tier ONCE, in `Runtime::with_fee_tier`, where the cache
  entry enters the decision — so `decide::project_r1`, the decision row's `r1` and the builder's price
  are the same projection (SPEC §5 item 6), instead of patching the builder alone.
- Token-quote holder-reward coins (100–300 bps) are unverified arithmetic; refused today. Everything in
  §2 is simulated fills at position 1; the same-slot landing test still gates the engine.
