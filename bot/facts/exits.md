# Fact sheet — the exit engine and its paper arms

Written 2026-09-19 for Phase 2 (W-A). Read-only survey; nothing here is a decision. Every claim is tagged
**[measured]** (from code or data in this tree, path:lines given), **[doc]** (from a document in this tree),
**[design]** (a stated design choice, source named), or **[open]** (not established; no number is guessed).
Paths are relative to `/home/mdghlas/HFT_system/`; `results/` means `research/docs/study_final/results/`;
`design §n` means `docs/PROGRAM_AND_BOT_DESIGN.md` section n. Units: `k` = slots since our fill slot (slot 0 =
the trigger's slot, where the study fills at position 1); "per SOL" = SOL of profit per 1 SOL of position.

## 0. What is acting, what is paper

| item | status | source |
|---|---|---|
| lane W (hot; consistent neutral/strict): **flip** = sell everything at the end of s+1 | acting | `results/FINAL_MATH_ENGINE.md:70-73` [doc]; JSON `classes[].exit.base` `FINAL_MATH_ENGINE.json:150-162` [measured] |
| lane C good: **hold5** = sell everything at the end of s+5 | acting | same, `.md:75`; JSON `:280-292` |
| protect: lead or creator sells ≥ 0.5 SOL in a slot → sell all | acting, always on | `.md:70-75`; `RECOMMENDATIONS.md:90-92` |
| timeout 90 slots → sell all | acting, always on | JSON `protect.timeout_slots` `:157-160`; `program/SPEC.md:926-929` |
| curve complete → sell on PumpSwap once the pool exists | acting, always on | design §14 `docs/PROGRAM_AND_BOT_DESIGN.md:548,557` [design] |
| skip overlay (price ≥ 1.10× or flow > 0 → defer) | **rejected**, `overlay_enabled: false` everywhere | `.md:48-52`; JSON `exit_engine.overlay_verdict` `:383-425` |
| `flow` (hold while net flow > 0, cap s+10, stop 0.90× peak) | **paper arm**, leading candidate for lane W hot | `docs/DECISIONS.md:170-177` (37); JSON `:4095-4128` |
| one-green-deferral (defer the tick once when price ≥ 1.10×) | **paper arm** | `docs/DECISIONS.md:122-128` (32); design §10 `:391-398` |
| his ladders (chunked) | **paper reference only**; "not candidates (measured worse)" | `DECISIONS.md:175`; `RECOMMENDATIONS.md:160-162` |
| the shared code `scorer/src/exit_engine.rs` (`ExitSpec` → `PositionState::on_slot_end`) | exists, tested on synthetic outcomes only | `exit_engine.rs:85-95` [measured] |

Every number that moves money is read from `FINAL_MATH_ENGINE.json`, never typed (`CLAUDE.md` §3.3). The JSON's
`exit` block is **not** the `ExitSpec` JSON shape; the mapping is the bot's (`bot/facts/list_and_engine.md` §5.1).

---

## 1. (a) The layered loop of design §14 as a state machine

**Source** [design]: `docs/PROGRAM_AND_BOT_DESIGN.md:533-578`. The spec per class (`:541-549`):
`base: Flip | Hold(k)`; `overlays: [Flow {window_slots 1, cap_slot 10, stop_ratio 0.90}, OneGreenDeferral {price_ratio 1.10,
max_deferrals 1, max_slot 30}]`, each `enabled: false` until its shadow comparison passes; `protect {lead_sell_sol ≥ 0.5,
creator_sell_sol ≥ 0.5}`, `timeout 90`, `migration: sell on PumpSwap once the pool exists` — the last three always on.
Two invariants (`:551-553`): an overlay can only **extend** a position past its tick; nothing but an interrupt sells
before the tick. A disabled overlay is skipped, so the base fires at its tick — the fallback needs no code path.

### 1.1 Inputs (events the loop consumes)

| input | where it comes from | what it carries |
|---|---|---|
| **slot boundary** (slot `s+k` closed) | the backbone stream: the first message of a higher slot, as the scorer's clock does it (`scorer/src/engine.rs:1407-1415` `apply` → `on_new_slot` `:1496`) [measured]; LaserStream slot updates are the alternative [open: which the bot uses] | one `SlotObs` for the closed slot (§4) |
| **trade events** on our coin (processed commitment) | LaserStream program subscription (pump.fun + PumpSwap), `docs/archive/PHASE2_START_HERE.md:30-33` [design] | per trade: `is_buy`, `user`, `sol_amount` (excludes fees, `scorer/src/decode.rs:246-250`), reserves after the trade, `(txi, intra)` order |
| **protect event** | a trade event whose `user` is the lead or the creator, `is_buy = false`, and the slot's running sum ≥ 500,000,000 lamports (`curve.rs:139` `FLOWX_LEAD_SELL_LAMPORTS`) | evaluated "immediately on a protect event" (`design:555`), not only at the boundary |
| **curve complete** | pump.fun `CompleteEvent` `5f72619cd42e9808` (`CLAUDE.md` §3.3) or `BondingCurve.complete` byte 48 (`program/SPEC.md:707-708`), or `Custom(6005)` on our sell (`SPEC.md:915`) | switch venue |
| **migration pool exists** | the canonical PumpSwap pool PDA is readable (`SPEC.md:723-724`) | the migrated SELL may be built (`SPEC.md:705-770`) |
| **timeout** | `k ≥ protect.timeout_slots` (90) | SELL, as an interrupt (`SPEC.md:926-929`) |
| **the landed sale** (our own sell confirmed) | LaserStream / `getSignatureStatuses` (`SPEC.md:951-953`) | closes the loop |

### 1.2 States and transitions

```
OPEN(k < tick)  --slot boundary, no interrupt-->  OPEN(k+1)                     output: STAY
OPEN(any k)     --interrupt (lead/creator ≥ 0.5 SOL | complete | k ≥ 90)-->  SELLING   output: SELL {reason}
OPEN(k ≥ tick)  --slot boundary, an enabled overlay says stay-->  OPEN(k+1)   output: STAY {overlay, reason}
OPEN(k ≥ tick)  --slot boundary, no enabled overlay says stay-->  SELLING     output: SELL {scheduled | deferred}
SELLING         --curve complete seen-->  SELLING_AMM (wait for pool; then the migrated template)
SELLING*        --our sell lands (balance ≤ keep)-->  CLOSED                    (SPEC.md:951-957: nothing else closes it)
```

Precedence inside one evaluation, in this order [design `:555-564`, and the same order in the shared code
`exit_engine.rs:22-33, 612-662`]: **1. interrupts** — lead sold ≥ 0.5 SOL in the last completed slot; creator sold
≥ 0.5 SOL; curve complete; `k ≥ 90` — any one → SELL now. **2. `k < tick`** → STAY, nothing to decide. **3. `k ≥ tick`** —
walk the enabled overlays in order: `Flow`: STAY if the last completed slot's net flow > 0 **and** `k < cap (10)` **and**
price > 0.90 × peak since entry; `OneGreenDeferral`: STAY once if price ≥ 1.10 × reference and `k ≤ 30` and unused;
no overlay says STAY → SELL. STAY = re-run step 3 at the next boundary. **4. SELL** = one `sell_keep {tokens_to_keep: 0,
min_sol_out}` (curve) or `sell_keep_amm` (PumpSwap), plus a top-level `CloseAccount`, multicast (`:563-564`;
`program/SPEC_CORE.md:104-131`). The program never learns the reason.

The shared code's own protective order is slightly longer (`exit_engine.rs:641-662`): lead sell (base's or protect's
threshold) → creator sell → creator deadline (`deadline_k`, lane C only, `null` in the engine JSON) → `HoldStop` peak stop
from k ≥ 2 → timeout. `Reason` enumerates `Scheduled, Deferred, LeadSell, CreatorSell, Deadline, PeakStop, Timeout, Clamp`
(`:470-483`); `Action` is `Hold | SellChunk {pct_of_original} | SellAll` (`:494-500`). A call whose `k` is not above the
last accepted one is ignored — a reconnect cannot count a slot twice (`:74-76, 593-596`). Once `SellAll` is returned the
state is closed and every later call holds (`:571-573`).

**What the sell loop does after SELL** is `program/SPEC.md:902-962`: fast phase one send per slot boundary, re-priced each
time; `6003` widens the allowance; `6005` switches to the AMM template; the loop ends only when a sell lands, the
position is proven not to exist, or the operator pauses it. The timeout is a SELL trigger, not a retry cutoff (`:920-929`).

---

## 2. (b) The paper arms, exactly as the study ran them

### 2.1 The shared pricing convention (every arm, every paper valuation)

All [measured]; the Rust and the Python agree bit for bit (`tails_replay.py:4-6` "validated 18,000 comparisons / 0
mismatches"; `exit_engine.rs:85-90` parity tests).

| step | formula | source |
|---|---|---|
| fill (position 1, inside the trigger's slot, on the reserves after the trigger and its side wallets) | `s_lam = size × 1e9`; `s_net = int(s_lam / 1.0125)`; `t_us = vt − vs·vt/(vs + s_net) − 1`; `p_entry = (vs + s_net)/(vt − t_us)` | `curve.rs:343-350, 268-275, 1612-1633`; `tails_replay.py:65-70` |
| live reserves at the end of slot k **with our position in the pool** | `K = vs_end_k · vt_end_k`; `vs_live = vs_end_k + s_net − out_gross`; `vt_live = K / vs_live` (integer) | `curve.rs:1644-1653`; `tails_replay.py:78-82` |
| a sale of `amt` tokens at slot k | `gross = vs_live − vs_live·vt_live/(vt_live + amt)`; `proceeds_SOL = gross × (1 − 0.0125) / 1e9`; `out_gross += gross` | `curve.rs:278-285, 1656-1680` |
| fee per side | **1.25 %** (`FEE = 0.0125`, `curve.rs:85`); live pump charges 95 + 30 bps = 125 bps on every decoded trade (`program/facts/pump_wire.md:236`), as two `ceil`s (`SPEC.md:654-656`) — same rate, integer rounding differs by lamports | |
| P&L per position | `sold_sol − (size + 0.0011 + 0.000005 + n_sells × (0.001 + 0.000005))` — buy tip 0.0011, sell tip 0.001, base fee 5e-6 | `curve.rs:113-117, 1692-1695`; `tails_replay.py:126` |
| per SOL | `pnl / size` | `exit_engine.rs:778-779` |
| chunk of a ladder | `unit = t_us // 100`; chunk = `unit × pct`; the last chunk sells whatever is left | `tails_replay.py:74, 122-123`; `curve.rs:1688-1690` (`sell_frac` = `int(t_us × frac)`) |
| **sale slot** | the sale is priced on the **end-of-slot reserves of the slot the rule fired in** (the chunk "lands in the slot it fires") | `exit_engine.rs:77-79`; `tails_replay.py:83-89, 121-122` |
| completed curve | the frozen reserves price every later sale (the tail holds the final state; no trade after completion is counted) | `tails_replay.py:11`; `tail.rs:134-137, 165-168` |
| horizon | rows k = 0..20 + tails k = 21..90; a sale due past 90 is censored and priced at 90 | `tails_replay.py:100`; `tail.rs:53-57` |
| unpriceable pool | when `vs_live ≤ 0` or `vt_live = 0` the sale books nothing (no fee, no tip) | `curve.rs:1661-1663, 1733-1737`; `tails_replay.py:86-87` |
| landing costs (per position, one buy + one sell), each scenario **REPLACING** the 0.00211 of tips + base fees the P&L row above already books — never added on top of it | A study minimum 0.00211 SOL (= exactly what the P&L books for a single-sale arm: 0.0011 + 0.001 + 2 × 5e-6); **B his median 0.006426 SOL**; C his average all-in 0.12248 SOL. So `after_scenario = per_SOL + (A − scenario) / size` | JSON `:3636-3642`; `RECOMMENDATIONS.md:153-158`; the study's own code `research/docs/study_final/results/19_exits_after_costs/costs.py:34-35` (`after_pump = net + STUDY / S`; `vals = after_pump − v / S`) and `RESULT.md:10`, where the raw held-out +0.13668 prints unchanged under "A study minimum" |

The "own impact" is inside every figure: the sale is on `vs_live/vt_live`, which carry our own fill through the
constant product (`curve.rs:1635-1643`; `FINDINGS_SO_FAR.md:216-217`). The peak and the stop of `flow` / `trail` /
`hold_k_stop` read the **live** price series (`curve.rs:1713-1722`); the overlay's price ratio reads the **market**
price `price_end_k = vs_end_k / vt_end_k` with our trades excluded (`exit_engine.rs:36-40, 429-435`).

### 2.2 The arms

| arm | exact rule (k = slots since fill) | tick | stop / interrupt | cap | source |
|---|---|---|---|---|---|
| **flip** (`Hold{k:1}`) | sell everything at the end of slot 1 | 1 | none inside the sim | — | `curve.rs:1728-1738`; `exit_engine.rs:152-153` |
| **hold5** (`Hold{k:5}`) | sell everything at the end of slot 5 | 5 | none inside the sim | — | `curve.rs:1872-1877` |
| **flow** (scorer `ExitPolicy::Flow`) | from k = 1, at the end of each slot: sell everything if `net_lam[k] ≤ 0` **or** `px_live(k) ≤ 0.90 × peak_live` **or** `k == 10`; `peak_live` seeded at `p_entry` and updated through slot k **before** the test | first slot that fails the stay condition (1 at the earliest — then it *is* the flip) | 0.90 × peak, on the live series | s+10 | `curve.rs:122-124, 1749-1766`; `score.rs:127` (`EXIT_DEF`); JSON `:4098` |
| **one-green-deferral, measured form** (`his_D+cond_cap1`) | base hold6 (`[(6, 100)]`); at k = 6, if `price_end_6 ≥ 1.10 × price_end_5` (the slot before the first evaluation) defer **once** by the base's tick = **1 slot**, sell everything at the end of slot 7; else sell at 6 | 6 (→ 7) | none | 1 deferral | `tails_replay.py:29-39` (`ticks` = 1 for a single chunk), `:91-97, 111-119`; `10_his_rule_on_our_tails/RESULT.md:7`; `exit_engine.rs:47-56, 197-207, 665-680` |
| **one-green-deferral, design form** (design §10) | at the scheduled tick, if the live price ≥ 1.10 × **entry** defer once by **6 slots**, never twice, never after **30 slots** since entry; protect and timeout unchanged | base tick (→ +6) | — | 1, `k ≤ 30` | `docs/PROGRAM_AND_BOT_DESIGN.md:391-398, 545, 561` [design]; **not measured in this form** [open, §8] |
| **layered spec, each overlay on** | base flip/hold5 + `Flow` on, or + `OneGreenDeferral` on, + protect + timeout (§1) | — | as §1 | — | design §14 `:576-578` [design] |
| **his ladders** (reference) | see §2.3 — three different objects carry that name | | | | [open, §8] |
| **protect** (on every arm as a variant) | from k = 1: lead **or** creator sold ≥ 500,000,000 lamports in slot k → sell everything at the end of slot k | — | — | — | `tails_replay.py:56-58, 102`; `curve.rs:1889-1901` (`hold_k_lead`) |
| **timeout** | sell everything at k = 90 | 90 | — | — | JSON `:160`; `exit_engine.rs:311-314, 658-660` |

Live-price note: `px_live(k) = vs_live/vt_live` in lamports per raw token unit, comparable with `p_entry`
(`curve.rs:1704-1711`). The flow test is an **integer** test on `net_lam[k]` (`curve.rs:1744-1748, 761-763`).

### 2.3 What the recorded figures were measured with — the comparability conditions

- **flow − flip = +0.0055 ± 0.0015 (first half, n 13,639) / +0.0044 ± 0.0014 (second half, n 17,200); clean +0.0040 ±
  0.0012; pre-v1 +0.0053 ± 0.0014; flow − hold5 +0.0109 ± 0.0027 / +0.0053 ± 0.0021** [measured: `FINDINGS_SO_FAR.md:212-231`;
  JSON `:4095-4128`]. Population: hot buys (walk-forward class), coin age ≥ 1, position 1, 1 SOL, **the recorder's stored
  sims** — i.e. `simulate_flow` against `simulate_t1`, **neither with the protect rule** (no lead-sell test exists in
  `curve.rs:1728-1766`). The flow test read `net_lam` = the **non-affiliated** wallets' net flow (the lead, the creator,
  the fill-time side wallets and our own keys excluded, `curve.rs:742-763`), **not** all-wallet buys − sells as design
  §14 `:559-560` words it. The shared code offers both (`FlowArm::AllWallet` = `buys_all − sells_all` on the 1e-6 SOL
  grid, `FlowArm::NonAffiliated` = `net_lam`, `exit_engine.rs:227-232, 449-465`).
- **hold5 vs flip on the honest universe**: lane W flip +0.0525, hold5 +0.0504, hold6 +0.0495, hold7 +0.0487 (tie set);
  lane C hold5 +0.0857, hold6 +0.0846, flip +0.0513 (JSON `:426-483`). Every listed ladder family is below the leader
  in both lanes (`:436-452, 466-480`).
- **The deferral on our triggers** [measured]: deployed lane C, base hold6, `cap1 − base = +0.0023 ± 0.0014` (`10_…/RESULT.md:57`);
  age-0 lane W addendum `+0.0036 ± 0.0014` all, `+0.0031 ± 0.0019` first half (`RESULT_age0.md:57, 98`; JSON `:2500-2504`;
  `.md:64-65` rounds it to +0.004 ± 0.001, second half +0.004 ± 0.004, "not confirmed"). Uncapped it loses everywhere
  (`cond − base` −0.0088 to −0.0314). On his own ladders (`17_his_deferral_value`): a real green deferral +0.0243 ± 0.0143,
  "always defer when green" one spacing +0.0490 ± 0.0090 (n 582), nothing at ticks ≥ 30 slots after entry (+0.0221 ±
  0.0134, n 172; `RESULT_with_fetched.md:8-20, 89-102`); when he holds, the sale comes p50 7 / p90 16 slots later (`:5`).
- **His ladders, three definitions in the tree** — (i) the scorer's `ladder` = `simulate_ladder` (`curve.rs:1777-1848`):
  40 % / 25 % quick chunk **in the fill slot** if the reach flow `G ≥ max(0.5·S, 1 SOL)` / `≥ 0.25·S`, creator-sell rug
  stop from k = 1, 0.85 × peak stop while ≤ 1.0×, six-slot stagnation, T+5 checkpoint (< 1.13× or `F5 < 2 SOL`), T+10
  (< 1.10× dump, else 60 % and a moonbag at 15) — the "his ladder +0.0986" of the session-3 table; it cannot be written
  as `BaseExit::Ladder` (a fill-slot chunk needs `k ≥ 1`, `exit_engine.rs:80-83, 385-390`); (ii) the step-10 time
  ladders derived from his positions: `D [(6,100)]`, `L40 [(1,40),(7,rest)]`, `L35 [(1,35),(9,rest)]`,
  `L30 [(10,30),(18,18),(26,16),(34,17),(42,18),(50,rest)]`, gap modes 8/6/8/8 (`10_…/RESULT.md:8-11`; catalogue
  `09_target_exits/RESULT.md:7-12`: D 28 %, L35 27 %, L40 23 %, L30 14 % of his in-scope positions; tick gap modes L40 6,
  L35 9, L30 8) — expressible as `BaseExit::Ladder`; (iii) the 18 study families of `tails_replay.py:27-32`
  (`quick35_t0`, `35_60`, `40_30`, `20x5`, `17x5_15`, `late60`, `35_30_30`, …). `CLAUDE.md` §4's "[30,17,17,17,17]"
  families are the raw catalogue of the 25-hour census, superseded by (ii) for replay purposes [doc].

---

## 3. (c) The adoption rules, with their numbers

| candidate | comparison (paired, same fills, same slots) | threshold | source |
|---|---|---|---|
| **flow** (lane W hot only) | shadow `flow − flip` per SOL, **coin-clustered SE**, both arms priced with our own impact | **≥ +2 SE on ≥ 2,000 shadow triggers, positive in both halves of the shadow period** → becomes the class's exit in `FINAL_MATH_ENGINE.json` | `docs/DECISIONS.md:170-177`; JSON `:4127` |
| **one-green-deferral** | plain hold vs hold-with-one-green-deferral on the same triggers: mean difference per SOL with coin-clustered SE, **decided only after ≥ 2,000 paired triggers** | decision 32 sets the sample; design §10 adds: **≥ +2 coin-clustered SE, positive in both halves, and still ≥ 0 after landing costs at his median level** (scenario B, 0.006426 SOL per position) | `docs/DECISIONS.md:122-128`; `PROGRAM_AND_BOT_DESIGN.md:395-398`; JSON `:3636-3642` |
| chunked exits, unconditional longer holds | — | **not candidates** (measured worse); chunk only above 3 SOL, by our share of the pool, on shadow data | `DECISIONS.md:175`; `RECOMMENDATIONS.md:160-162` |
| any overlay | "the loser is dropped by numbers, not by argument" | every overlay `enabled: false` until its comparison passes | design §14 `:551-553, 576-578` |

Also from decision 32 for the shadow bot [doc `:125-128`]: act on HOT buys of GATED wallets; price every paper trade under
the three landing-cost scenarios of step 19 (A/B/C above); size 3 SOL on paper. The bar every strategy is judged against
is his +0.081 net per SOL (`CLAUDE.md` §1; JSON `bar` `:19-24`). "Both halves" = the shadow period split in two by time,
each half positive on its own [design; the study's own halves were split at the median slot, `FINAL_MATH_ENGINE.json:3-10`].

The replay's `flow − flip` is an **upper bound**: live, the rule reads a slot's flow only after the slot closes, so the
sale lands one slot later than the replay prices it (design §14 `:566-571`; §5 below).

---

## 4. (d) Building `SlotObs` from a processed-commitment trade stream

`SlotObs` (`exit_engine.rs:422-447`) per closed slot k, "with our own trades already excluded from every flow":

| field | definition | live construction from trade events (the tail's own arithmetic, `tail.rs:165-203, 217-241`) |
|---|---|---|
| `k` | slots since our fill slot | `slot − fill_slot`; drive every slot from k = 0 in increasing order (`:425-427`) |
| `price_end` | market end-of-slot price `vs/vt`, our trades excluded (the row's `price_end_k`) | reserves after the slot's **last trade by `(txi, intra)` order**, forward-filled through empty slots, frozen after completion (`tail.rs:197-202, 227-235`); `price = vs/vt` (`curve.rs:259-265`). **In shadow mode nothing of ours is on chain, so the observed reserves are exactly `vs_end_k / vt_end_k`**; with real positions the bot backs its own fill out (`vs_mkt = vs_obs − s_net + out_gross`, `vt_mkt = K/vs_mkt`) [design, the inverse of `curve.rs:1644-1653`] |
| `price_live` | the pool's price with our position in it, units of `p_entry` | shadow: `curve::Position::live` projection onto the observed reserves (`curve.rs:1644-1653`); real position: the observed reserves as they are |
| `buys_all_lam`, `sells_all_lam` | lamports every wallet but ours bought / sold in the slot | Σ `sol_amount` of buys / sells with `user ≠ our keys` (`tail.rs:176-183`); `flow_all_lam()` nets them on the 1e-6 SOL grid (`exit_engine.rs:454-465`, `recorder.rs:1156-1158`) |
| `flow_others_lam` | `net_lam[k]` = buys − sells of the **non-affiliated** wallets | needs the row's exclusion set: lead, creator, side wallets flagged by the fill-time detector in the trigger slot, our keys (`tail.rs:14-20, 121-122`; `curve.rs:742-763`). The detector is `curve::Outcome::build` (affiliation rules, `curve.rs:1332-1346`) — **heavy; not in the bot today** [open, §8] |
| `lead_sold_lam` | lamports the lead (tracked wallet on a copy, creator on a launch) sold in the slot; **at k = 0 only after our fill** | Σ `sol_amount` of sells with `user == lead` (`tail.rs:184-189`); at k = 0 count only trades with `(txi, intra)` after our fill's (`exit_engine.rs:69-73, 786-798`) — shadow: after the paper fill position [open: which txi the paper fill takes] |
| `creator_sold_lam` | the same for the creator | `user == creator` (`tail.rs:190-192`) |
| peak since entry | not a field: `PositionState.peak`, seeded with `p_entry`, raised by `price_live` **before** the decision of the same slot | `exit_engine.rs:536, 597-602`; `curve.rs:1751-1753` |
| protect test | `lead_sold_lam ≥ 500,000,000` or `creator_sold_lam ≥ 500,000,000` in the last completed slot | `exit_engine.rs:645-651`; threshold `curve.rs:139` |

Slot boundary [measured, scorer]: a slot is closed when the first transaction of a higher slot arrives on the
program-wide stream (`engine.rs:1412-1415`); the tails' `n_trades_k = 0` marks a carried-forward slot (`tail.rs:329`).
Hygiene the tail applies and the bot must copy (`tail.rs:172-176`): a trade with `vs == 0 || vt == 0`, or moving tokens
for no SOL, marks the window broken — a study row would not exist for it, so a paper valuation should be flagged, not
priced. `sol_amount` is the curve-side amount, fees excluded (`decode.rs:246`), on every vector.

**What a tail records, for comparability** [measured `tail.rs:1-44, 306-327`]: for every written row, the same per-slot
vectors for k = 21..=90 (`k0 = 21`, `k1 = 90`, 70 entries: `TAIL_K0/TAIL_K1/TAIL_LEN` `:53-57`): `buys_lam_k / sells_lam_k /
net_lam_k` (non-affiliated, integer lamports), `buys_all_k / sells_all_k` (every wallet, SOL rounded to 1e-6),
`lead_sell_lam_k`, `creator_sell_lam_k`, `price_end_k`, `vs_end_k`, `vt_end_k`, `n_trades_k`, `complete_slot`. The row
carries k = 0..20 (`--horizon` 20); appended they give k = 0..90. The bot's live book and these vectors must be identical
on the same coin (`docs/ARCHITECTURE.md:106-110`), and the Phase-2 exit criterion checks it (`bot/PHASE2_PLAN.md:26-28`).

---

## 5. (e) Live timing versus the replay, and what the shadow records

Replay convention [measured `exit_engine.rs:77-79`]: "A chunk is taken to land in the slot it fires (the sale prices on
that slot's end-of-slot reserves). A live bot whose sale lands a slot later would need a re-anchor hook; none exists yet."

| rule | what the replay prices | what happens live | consequence |
|---|---|---|---|
| flip / hold5 (time ticks) | end-of-slot reserves of slot 1 / 5 | the sell is sent **no earlier than the first stream message of the tick slot** and executes somewhere inside it (`SPEC.md:678-683`); a sell handed to the leader during s+1 cannot land in s | the live sale sees reserves between end-of-slot(k−1) and end-of-slot(k); the replay's end-of-slot(k) is neither a bound nor the expectation |
| flow (reads slot k's net flow) | end of slot k, the slot whose flow fired | slot k's flow is known only when k closes; the sale goes out at the start of k+1 and lands inside k+1 (design §14 `:568-571`) | best case = end-of-slot(k) reserves (landing first in k+1); worst case inside k+1 = end-of-slot(k+1) |
| deferral (reads `price_end_k`) | sale at k when not deferred | same one-slot lag as flow | same |
| protect (lead/creator sold in slot k) | end of slot k, after the dump | the sell event is seen at processed commitment inside slot k; the sale can be sent at once and land in k or k+1 | live may be earlier than the boundary-timed replay; design §14 `:572-574` names the sub-slot reaction as the second thing shadow measures, "a candidate, not a rule" |
| completed curve | frozen curve reserves | a curve sell fails `6005`; the AMM sale waits for the pool (`SPEC.md:915, 705-708`) | the replay overstates a post-completion exit; the shadow must value it on the pool or flag it |

Because nothing is sent in shadow, the live-timed value cannot be observed; it must be **bracketed** [design proposal,
from the two facts above]: for every paper sale record the decision slot `k_d`, `value_replay` = the sale on
end-of-slot(`k_d`) reserves (the study's convention, comparable with every figure in §2.3) and `value_live` = the same
sale on end-of-slot(`k_d + 1`) reserves (the sale sent at the start of `k_d + 1` and landing last in it). For the
time ticks record end-of-slot(`k − 1`) as well (a sale landing first in the tick slot). The adoption test of §3 is run on
`value_live` (design §14 `:570-571`: "the shadow bot runs the live-timed version"); `value_replay` is reported beside it
so the shadow's flip and hold5 can be checked against the study's own numbers on the same coins. When the bot sends real
sells, the realised fill replaces the bracket and the bracket's error is measured (`SPEC.md:661-662` asks for exactly
that distribution on `min_sol_out`).

---

## 6. (f) Minimal data model for a paper position and its arms

Facts it must hold, each with the source that needs it:

```
PaperPosition
  coin, lead, creator, venue(curve|amm), fill_slot s, fill_txi/intra        // SlotObs k; lead/creator sells; k=0 after-fill rule
  size_sol, s_net, t_us, p_entry, k_prod_at_fill                            // curve.rs:1612-1633
  class (lane, class, act, exit.base, protect, timeout)                      // FINAL_MATH_ENGINE.json classes[]
  slots: Vec<SlotObs> from k = 0                                             // exit_engine.rs:422-447, one per closed slot, in order
  complete_slot: Option<u64>, pool_exists_slot: Option<u64>                  // tail.rs:206-208; SPEC.md:705-724
  broken: bool                                                               // tail.rs:172-176
  arms: [PaperArm]                                                           // one per arm of §2.2, same fills, same slots
  landing_cost_scenario: {A, B, C} SOL per position                          // JSON :3636-3642 (decision 32)

PaperArm
  name (flip | hold5 | flow | green1_measured | green1_design | ladder_<id> | layered_<overlay>), protect: bool
  spec: ExitSpec  (base, overlay, protect)  — or the curve.rs simulator for flow/ladder (not expressible as ExitSpec)
  state: PositionState (chunk, due, used, anchored, reference, last_k, prev_price_end, window_flow, peak, closed, deferrals)
                                                                             // exit_engine.rs:516-539
  book: Position (s_net, t_us, p_entry, remaining, sold_sol, n_sells, out_gross, tok_sold)   // curve.rs:1586-1601
  sales: Vec<Sale {k_decided, k_priced_replay = k_decided, k_priced_live = k_decided+1, pct_of_original, sol_replay, sol_live, reason}>
                                                                             // exit_engine.rs:723-731 + §5 bracket
  pnl_replay, pnl_live per scenario; sol_per_sol                              // curve.rs:1692-1695; exit_engine.rs:778-779
  censored: bool (past k = 90), unpriced: u32                                 // tails_replay.py:100, 87
```

Pairing key for the adoption statistics: `(coin, fill_slot, lead)` — one row per trigger, every arm valued on it; SE
clustered by coin (decision 37) or two-way coin × wallet/creator (`10_…/RESULT.md:14`) [doc]. Halves: by time.

---

## 7. Where the shared code and the design differ — for the spec writer

| point | `exit_engine.rs` (built, tested) | design §14 / §10 | measured form |
|---|---|---|---|
| deferral trigger | price **or** flow, always both evaluated (`:623-636, 665-680`); no price-only mode | `OneGreenDeferral` is price-only (`:545, 561`) | step 10 replayed price-only (`tails_replay.py:43, 91-96`) |
| deferral reference | `price_end_{k−1}` at the first evaluation, held while deferred (`:47-56, 669-673`) | "≥ 1.10 × the entry" (`:393, 561`) | `price_end_{k−1}` (`tails_replay.py:112`) |
| deferral step | the base's tick: **1 slot** for a single sale (`:197-207, 287-289`) unless `step_slots` | **6 slots** (`:394`) | 1 slot |
| deferral horizon | `clamp_k` (study 20, `:111`) | `max_slot 30` (`:394, 545`) | tails to 90, clamp none |
| flow as an overlay | not in `ExitSpec`: `flow` "stays in `curve.rs`" (`:11-12`; `EXIT_ENGINE_SKIP_OVERLAY.md:53-56`) | `Flow {window 1, cap 10, stop 0.90}` overlay on a flip base (`:544, 559-560`) | `simulate_flow` (`curve.rs:1749-1766`) |
| flow's wallet set | `FlowArm` choice (`:227-232`) | "buys − sells in lamports" (`:559-560`) | `net_lam`, non-affiliated |
| protect at k = 0 | counted after our fill (`:69-73`) | "last completed slot" (`:556`) | from k = 1 (`tails_replay.py:56-58`) |
| landing slot | the firing slot (`:77-79`) | one slot later for flow (`:568-571`) | firing slot |

---

## 8. Open questions (no number guessed)

1. **Which flow the live `flow` arm reads.** The measured +0.0055 / +0.0044 used `net_lam` (non-affiliated), which needs
   the fill-time affiliation detector (`curve.rs:1332-1346`) the bot does not have; `buys_all − sells_all` (our keys out)
   is what the bot can compute at once. The two arms were both carried in the study's overlay tests (`arm_all_wallet`,
   `arm_net_lam`, JSON `:400-422`) but the session-3 flow figure exists for `net_lam` only. Running both as paper arms
   keeps the comparison honest; which one adoption is judged on is the spec's call [open].
2. **Which one-green-deferral the paper arm is** — the measured 1-slot / previous-slot form (+0.0036 ± 0.0014, age-0) or
   design §10's 6-slot / entry-price / ≤ 30 form (unmeasured on our triggers). Running the design form only would test a
   rule with no recorded baseline [open]. `SkipOverlay` needs a price-only mode for either (§7).
3. **Which "his ladder"** the reference arm is (§2.3: `simulate_ladder`, the step-10 time ladders, or the 18 families).
4. **The paper fill's transaction position** for the k = 0 after-fill rule and for the "position 1" reserves, since
   nothing of ours lands in shadow: the recorder's `positions["1"]` needs the side-wallet verdicts (`bot/facts/list_and_engine.md`
   §5.2) [open].
5. **Slot-boundary source** (first message of a higher slot on the program subscription, or LaserStream slot updates) and
   the boundary's lag against the leader's clock — it sets how early the live-timed sale can go out [open].
6. **Post-completion valuation** of a paper position (frozen curve reserves vs the PumpSwap pool) and how long the pool
   takes to exist after `complete` [open; not in the tree].
7. **The engine JSON carries no `ExitSpec`**; the `protect.deadline_k` (lane C hard deadline) and `clamp_k` have no key
   (`list_and_engine.md` §5.1) — the mapping owner is [open].
