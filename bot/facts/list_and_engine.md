# Fact sheet — the two inputs the decision engine reads

Written 2026-09-19 for Phase 2 (W-A). Read-only survey; nothing here is a decision. Every claim is tagged
**[measured]** (from code or data in this tree, path:lines given), **[doc]** (from a document in this tree),
**[design]** (a stated design choice, source named), or **[open]** (not established; no number is guessed).
Paths are relative to `/home/mdghlas/HFT_system/`. `scorer/` is the `pump_scorer` crate; `results/` means
`research/docs/study_final/results/`.

The engine reads exactly two files:

| input | producer | cadence | acting or advisory |
|---|---|---|---|
| `scorer/out/follow_list.json` | the scorer, every report round (`--report-interval`, default **15 m**: `scorer/src/config.rs:300-302`) | rewritten atomically (`scorer/src/registry.rs:2247-2263`) | tells the bot **whom** to watch; nothing in it moves money on its own (§3.4) |
| `results/FINAL_MATH_ENGINE.json` | the study session (`results/make_engine.py`; generated 2026-09-17T12:00:33Z) | static until the engine owner rewrites it | tells the bot **whether, how much, at which fill, how to exit** — the only source of money-moving numbers (`CLAUDE.md` §3.3) [design] |

---

## 1. `follow_list.json` — file level

**Where it is produced** [measured]: `scorer/src/report.rs:331-332` builds it every round
(`registry::follow_list(eng.registry.iter(), p, eng.excluded())`); `scorer/src/report.rs:811-815` writes
`follow_list.json` and `follow_list.csv` into the out dir; the writer and the file struct are
`scorer/src/registry.rs:2231-2263` (`FollowFile`, `write_follow_list`); the ranking/filter/row builder is
`scorer/src/registry.rs:2015-2100` (`follow_list`).

**The top-level dict has 11 keys** [measured: `registry.rs:2232-2244`; verified on the archived copy
`study_archive/state/follow_list.json`, which has exactly these 11]:

| key | type | meaning |
|---|---|---|
| `generated_at` | string, UTC | when the round wrote it (archive: `2026-09-16T17:52:15Z`) |
| `slot` | u64 | the round's slot (archive: 447,583,931) |
| `ranking` | string | `FOLLOW_RANKING`, the order rule in words (`registry.rs:129`) |
| `filters` | string | `FOLLOW_FILTERS`, what was excluded (`registry.rs:130`) |
| `bot_hints_definition` | string | `BOT_HINTS_DEF` (`registry.rs:139`) |
| `exit_definition` | string | `score::EXIT_DEF` — the 12 policies + oracle in words (`scorer/src/score.rs:127`) |
| `follow_score_definition` | string | `score::FOLLOW_SCORE_DEF` (`score.rs:2507`) |
| `wallet_gates_definition` | string | `score::WALLET_GATES_DEF` (`score.rs:95`) |
| `units` | string | units of every numeric row field (`registry.rs:2258`): edges are **SOL of profit per 1 SOL of position** |
| `counts` | object | `FollowCounts` (`registry.rs:1980-2005`): `total, stable, confirmed, provisional, leader, leader_provisional, unseparated, excluded_dormant, excluded_negative_class, excluded_by_flags, excluded_wallet, excluded_by_gates, gate_verdicts{}, written, cut_by_top` |
| `entries` | array | the rows (§2), at most `--follow-top` |

**Cap and ordering** [measured]:
- `--follow-top` default **500** (`config.rs:623-626`); `counts.written = min(kept, follow_top)`, `cut_by_top` = the rest
  (`registry.rs:2058-2059`). Archive: `total 1732, written 500, cut_by_top 1232`. The cap equals the pre-confirmation
  address limit (`CLAUDE.md` §3.1, §3.2) [design].
- Filters, in order (`registry.rs:2018-2035`): our own keys (`--exclude-wallet`) → wallets a gate rejected or not yet
  judged by a live book (with `--wallet-gates` on) → `status == dormant` → `class` cold or bad (`score.rs:2621-2623`)
  → `--confirmed-only` / `--min-followers`. Archive: 46 excluded by gates (`same_entity 32, buys_tops 8, crowd_rider 4,
  dev_side 2`), 34 dormant, 33 negative class.
- Sort (`registry.rs:2039-2046`): by `Group::tier()` (`registry.rs:1795-1803`: stable & leader = 0, confirmed = 1,
  leader_provisional = 2, provisional = 3, unseparated = 4) → **creators before wallets inside a tier** (with the gates
  on) → descending `rank_key()` (`registry.rs:689-694`: a leader/unseparated wallet by `gate.excess_lb`, everything else
  by `follow_score`) → address. `rank` is 1-based file order.
- Archive composition of the 500: 291 wallets (all `group leader`: 150 neutral, 95 strict, 46 hot) and 209 creators
  (159 stable + 50 confirmed: 181 good, 28 strong); 467 confirmed / 33 provisional; 402 active / 98 idle.

---

## 2. `follow_list.json` — the row schema (`FollowEntry`, `registry.rs:1937-1977`, filled at `registry.rs:2064-2097`)

| field | type | meaning (source) |
|---|---|---|
| `rank` | usize | 1-based position after the sort of §1 |
| `address` | base58 string | the wallet or creator key |
| `role` | `"wallet"` \| `"creator"` | `Role` (`registry.rs:141-154`) |
| `group` | `stable` \| `confirmed` \| `provisional` \| `leader` \| `leader_provisional` \| `unseparated` | `Group::of` (`registry.rs:1762-1779`): a wallet with gate verdict leader → `leader` if its excess rests on ≥ 30 coins (`GATE_MEASURED_MINTS`, `score.rs:84`) else `leader_provisional`; verdict unseparated → `unseparated`; otherwise (creators, or gates off) `stable` if `stable`, else `confirmed` if `conf == confirmed`, else `provisional` |
| `class` | string | wallets: `strict` \| `hot` \| `neutral` \| `cold`; creators: `strong` \| `good` \| `neutral` \| `bad` (§2.1) |
| `conf` | `"confirmed"` \| `"provisional"` | `score::confidence` (`score.rs:2470-2475`): n ≥ 5 (`CONF_MIN_N`), t_stat ≥ 2 (`CONF_MIN_T`), median `f5_reach` ≥ 1 SOL, median `followers_reach` ≥ 2 (`score.rs:97-100`), all at the reachable fill |
| `stable` | bool | `STABLE_DEF` (`score.rs:2505`): confirmed AND `days_active ≥ 2` AND `days_positive ≥ 2` AND `t_all ≥ 2.5` |
| `motion` | bool | `MOTION_DEF` (`score.rs:2506`): median `g_reach ≥ 0.5 SOL` AND median `followers_reach ≥ 2` AND `p_f5_reach_ge1 ≥ 0.5` over the last 50 outcomes |
| `follow_score` | f64 0..1 | `FOLLOW_SCORE_DEF` (`score.rs:2507`): sharpe, share of g_reach ≥ 1, motion, days-active ramp, 48 h half-life decay |
| `edge` | f64 SOL/SOL | the one-slot flip at `bot_hints.land_at_position` (`edge_at_landing`, `registry.rs:779-787`) — recency-weighted, age ≥ 1 rows only (`score.rs:3943-3954`) |
| `edge_pos1` | f64 | the flip at position 1, whole ring, for comparison |
| `best_exit` | policy name | the best of 12 policies per `EXIT_DEF` (`score.rs:127`); one of `flip flow ladder trail hold4 hold5 hold6 hold7 hold8 hold10 hold_k_lead hold_k_stop` |
| `exit_edge`, `exit_win`, `capture` | f64 | `best_exit`'s mean, win rate, share of the oracle ceiling — **all at `--sizes[0]` = 1 SOL** |
| `exit_n_valid`, `exit_n_gen2` | u32 | rows with live exits; of those, rows carrying the full 12-policy set |
| `exit_means` | object | `PolicyFigures` (`score.rs:3180-3194`): the 12 policies + `oracle`, each a mean in SOL/SOL |
| `sharpe_all`, `t_all` | f64 | over every outcome ever (`HISTORY_DEF`, `registry.rs:127`) |
| `n_total`, `days_active`, `days_positive`, `triggers_per_active_day` | u32/f64 | all-time counts (30-day ring for days) |
| `hours_since_seen` | f64 | slot distance at 2.5 slots/s while live |
| `status` | `active` \| `idle` \| `dormant` \| `rejected` | `STATUS_DEF` (`registry.rs:126`): active ≤ 24 h (`ACTIVE_HOURS`, `registry.rs:111`), idle to `--registry-dormant-hours` (168 h default), dormant beyond; `rejected` = failed a wallet gate (`registry.rs:159-166`). Dormant and rejected never appear in the list (§1) |
| `last_seen_utc` | string or null | last trigger |
| `bot_hints` | object | §3 |
| `gate` | object, **wallets only** (absent on creators) | `WalletGate` (`score.rs:3548-3572`): `verdict, creation_buys, dev_side_mints, dev_side_share, excess_mints, excess_edge, excess_se, excess_lb (= excess − 1.96·SE), own20, own20_se, own_mints, busy_share, same_entity_as` |

### 2.1 What `class` means — computed at the report round over the wallet's retained outcome ring [measured]

Wallets (`score.rs:3961-3970`; the ring drops age-0 rows when the gates are on, `score.rs:3934-3939`; `hit` is the
recency-weighted share of outcomes with `px5 ≥ HIT_PX = 1.10`, `score.rs:78,3960`):

| class | rule |
|---|---|
| `strict` | n ≥ 3 AND distinct mints ≥ 2 AND median F5 ≥ 1.5 SOL AND hit ≥ 0.6 |
| `hot` | n ≥ 2 AND mints ≥ 2 AND median F5 ≥ 1.0 SOL AND hit ≥ 0.5 |
| `cold` | n ≥ 2 AND median F5 < 0.5 SOL — **never listed** (`class_is_negative`, `score.rs:2621`) |
| `neutral` | everything else |

`WalletClass::is_hot()` is **strict OR hot** (`score.rs:2559-2561`); strict satisfies every hot threshold, so a strict
wallet is a hot wallet with a stronger record. Creators (`score.rs:4124-4135`): `good` = launches ≥ 1 AND median F5 ≥ 1.0;
`strong` = good AND launches ≥ 2 AND share(G ≥ 1) ≥ 0.8 AND rug rate ≤ 0.4; `bad` = median F5 < 0.5 (never listed);
`neutral` otherwise. The recorder's per-row creator class (`recorder.rs:353-358`, what the study calls good/mid/bad/unknown)
uses the same F5 thresholds with `mid` for [0.5, 1.0) and `unknown` for no prior launch.

F5 and px5 (`scorer/src/curve.rs:656-671, 1493-1500`; `recorder.rs:1305-1306`): **F5** = cumulative net SOL
(buys − sells, every wallet, the trigger wallet's own later trades included) landing behind the trigger from its slot
through slot **s + 5**; **px5** = end-of-slot price at s + 5 divided by the price at the trigger (`p0`). **G** = the same
net flow inside the trigger's own slot.

---

## 3. `bot_hints` (`BotHints`, `registry.rs:1897-1934`; built by `bot_hints()`, `registry.rs:884-922`)

| field | type | what it is (source) |
|---|---|---|
| `trigger` | string | wallets: `"buy >= {size_median:.2} SOL by {addr} on a curve with <= {curve_p90:.1} SOL real"`; creators: `"create_v2 by {addr} with dev buy about {dev_buy_median:.2} SOL"` (`registry.rs:886-905`). **Prose, not a rule**: the wallet's own median trigger size and curve p90 |
| `guard` | string | prose describing the target's guard (wallets: "lamports(addr) < its balance before the pending buy (the target's 0x1c guard)"; creators: `clock.slot <= create_slot + 1`). Our program's guard is `guard { deadline_slot, tracked_min }` (`program/SPEC.md:150-198`), not this text |
| `land_at_position` | usize ≥ 1 | median reachable position `reach_pos` (`REACH_DEF`, `score.rs:124`: **1 = right behind the trigger**, counting buys behind it incl. affiliated ones, never below bundle floor + 1; `registry.rs:766-774`). Archive: 289 rows at 1, 83 at 2, up to 9. **Different scale from the engine's fill position** (§5.2) |
| `affiliated_buys_p50` | f64 | median side-wallet buys between the trigger and that fill, over all rows (bundle floor applied) |
| `expected_g_sol_p50` | f64 SOL | median non-affiliated inflow behind the reachable fill in the trigger slot (`g_reach`) |
| `side_wallets_p50`, `side_sol_p50`, `run_share` | f64 | median side wallets / their SOL over rows that had a contiguous run behind the lead; share of rows with such a run |
| `first_gap_p50` | f64 or null | median transaction-index distance from the trigger to the first non-affiliated buy in its slot |
| `edge_by_size` | [f64; 3] | the **flip** at the reachable fill at 1 / 2 / 3 SOL (`registry.rs:823-825`); 2 and 3 SOL cells read 0.0 until a version-8 row exists |
| `deadline_slots` | u64 | constant **1** (`DEADLINE_SLOTS`, `registry.rs:113`): "the copy must land within one slot of the trigger". Not the program's `deadline_offset_slots` (§5.4) |
| `size_hint_sol` | f64 | `registry.rs:856-880`: 3 SOL (`SIZE_HINT_BIG`, `registry.rs:118`) for a good/strong creator or a hot/strict wallet with median trigger ≥ 3 SOL **only when `best_exit == flip` and the 2/3 SOL cells are measured**, else 1 SOL (`IMPACT_CAP_SOL`, `config.rs:124`); wallets clamped to their median trigger and to 10 SOL (`MAX_SIZE_SOL`, `config.rs:176`). Archive: 233 rows at 1.0, 151 at 3.0, 116 clamped below 1 |
| `rug_rate` | f64, creators only | share of launches on which the creator sold (recency-weighted) |
| `exit` | object (`ExitHints`, `registry.rs:1869-1892`) | `policy` (= `best_exit`), `expected_edge` (1 SOL figure), `default_policy` (the class default: `score.rs:2994-2995` hot/strict → hold4 if median trigger ≥ 3 SOL else hold7; other wallets → flow; good/strong creators → hold_k_lead), `overrode_default`, `n_within_1se` (tie-set size), `quick_chunk_rule` / `checkpoints` / `stops` (that policy's schedule in words, `schedule_of`, `registry.rs:1842-1865`), `hard_deadline_slots` (creators: median slot of the creator's first sell, `registry.rs:813-816`) |

### 3.1 Which hints the bot may use

- **None of them moves money** [design: `CLAUDE.md` §3.3 "every rule that moves money comes from the study's results
  file"; `program/SPEC.md:779-791`]. The engine file overrides the list on every acting number, and the two disagree
  on real rows [measured, archive]: the rank-207 hot wallet carries `exit.policy = flow` and `size_hint_sol = 1.0`
  while the engine says `flip` at 1 SOL; 151 rows carry `size_hint_sol = 3.0` against the engine's 1.0; `land_at_position`
  is on a different scale from `max_fill_position` (§5.2). Only 191 of 500 rows have `best_exit == flip`.
- What the bot **does** read from a row [design, `CLAUDE.md` §3.3 item 2]: `address`, `role`, `class`, `group`, `status`
  — to map a trigger onto an engine class (§6.5).
- Advisory uses, allowed because they change no money-moving number: `side_wallets_p50` / `side_sol_p50` / `run_share` /
  `first_gap_p50` to label shadow fills; `trigger` / `guard` for the TUI. `hard_deadline_slots` as a `protect.deadline_k`
  input is **[open]** — the engine's `protect` block does not carry it (§5.1), the scorer's `Protect` struct does
  (`scorer/src/exit_engine.rs:308-311`).
- `program/SPEC.md:520-535` prices the buy from the curve reserves and the last TradeEvent's fee bps, never from a hint.

---

## 4. "Hot" — two definitions that share a name [measured]

| where | rule | population | when evaluated |
|---|---|---|---|
| **follow-list `class == "hot"`** (`score.rs:3961-3970`) | n ≥ 2, mints ≥ 2, median F5 ≥ 1.0 SOL, recency-weighted share(px5 ≥ 1.10) ≥ 0.5 | the wallet's retained outcome ring, age-0 rows dropped (ring bounded by a global byte budget, `config.rs:104-106`) | at the report round (≤ 15 min stale) |
| **recorder row flag `hot`** (`recorder.rs:363-391`; definition string `recorder.rs:1096`) | n ≥ 2 prior outcomes whose window closed (`o.slot + 5 < s`), median F5 ≥ 1.0 SOL, unweighted share(px5 ≥ 1.10) ≥ 0.5; no mints test, no age filter | the same ring, walk-forward | **at the trigger**, from that wallet's history only |

**The study's "hot" is the row flag, not the list's class.** Every hot figure in the engine reads `r["hot"] == "1"` from
the recorded rows: `results/11_edge_by_position/edge.py:95` (`"hot" if r["hot"] == "1" else "cold"` feeds
`by_class_p1_flip`, which `results/make_engine.py:51-55` turns into the `classes[]` rows `hot` and `cold`);
`results/15_hot_by_size_and_fill/hot_size.py:16`; `results/18_wallet_luck/gated_hot_by_fill.py:28`. The engine `.md`
line 70 calls this "class (follow-list `class`)", which is loose wording: the list's class is the same rule with two extra
conditions (mints ≥ 2, recency weights) taken 0–15 minutes earlier. How far the two disagree on live triggers is
**[open]** (not measured); the C.6 act-now tier is defined on the row flag ("HOT at the moment of the buy",
`results/13_recommendations/RECOMMENDATIONS.md:142`).

Row selection behind the hot figures (`gated_hot_by_fill.py:20-28`): lane W, `in_scope` (pump.fun curve, SOL quote, not a
holder-reward coin, creator known — `results/00_data_layer/build_rows.py:91`), trigger size `q ≥ 0.5 SOL`, coin age
**≥ 1 and known** (`age is None → skipped`), position-1 flip priced, slot ≠ median. The "gated" set (`gated_hot_by_fill.py:29-34`)
= consistency on the first half only (§6.4). Result table: `results/18_wallet_luck/RESULT_by_fill.md`.

---

## 5. `FINAL_MATH_ENGINE.json` — what the bot reads [measured on the file dated 2026-09-17T12:00:33Z, 4,130 lines]

Top-level keys (14): `generated_at, study_window, verdict, verdict_reasons, bar, c2_criteria, list, classes, exit_engine,
exploratory_addendum, target, landing, risk, session3_exploratory`. `verdict` = "GO (conditional on criterion 3, the
same-slot landing test)"; `bar.target_net_per_sol` = 0.081; `study_window.median_slot` = 447,073,190.

### 5.1 `classes[]` — six rows; fields and meaning

| field | type | meaning |
|---|---|---|
| `lane` | `"W"` \| `"C"` | wallet copy / creator launch |
| `class` | string | the follow-list `class` to match — with the caveats of §4 and §6.5. Values: `hot`, `cold`, `neutral\|strict, consistent` (lane W); `good`, `mid`, `bad` (lane C) |
| `group` | string | prose: the population the row was measured on |
| `act` | bool | whether the bot may open a position on this class |
| `size_sol` | f64 | **1.0 on every row** |
| `max_fill_position` | int | **1 on every row**: the bot skips a trigger it cannot reach at position ≤ 1 (§5.2) |
| `coin_age_slots` | [min, max] | lane W `[1, 300]`, lane C `[0, 0]` (§6.1) |
| `busy_max_other_wallets` | **null on every row** | no busy-ness cut (§6.7) |
| `edge_per_sol` | object | `mean, se, n, clusters/n_unit, tie_set[], universe`; lane C rows add `flip_p1`; the consistent row adds `not_consistent` |
| `exit.base` | `"flip"` \| `"hold5"` | flip = sell everything at the end of slot s + 1; hold5 = at the end of s + 5 (`.md` lines 85-86) |
| `exit.overlay_enabled` | bool | **false on every row** |
| `exit.overlay` | `{price_ratio: 1.1, max_deferrals: 1}` | the skip overlay's parameters, carried for the paper arm only |
| `exit.protect` | `{lead_sell: true, creator_sell: true, timeout_slots: 90}` | sell everything when the lead or the creator sells ≥ 0.5 SOL in a slot (`RECOMMENDATIONS.md:90-92`; 0.5 SOL = `FLOWX_LEAD_SELL_LAMPORTS` 500,000,000, `curve.rs:139`); `timeout_slots` 90 is read as an interrupt that sells (`program/SPEC.md:805-809`) |
| `exit.why` | string | prose |
| `tracked_min` | — | **absent** (§5.4) |

The six rows: W/hot act **true** (+0.1245 ± 0.0031, n 10,212, tie set flip/hold5/hold6/hold7); W/cold act false
(+0.0281); W/"neutral|strict, consistent" act **true** (+0.0670 ± 0.0022 over 1,443 wallets, held-out half; requires the
consistency gate in the scorer, §6.4); C/good act **true** (hold5 +0.1003 ± 0.0142, n 1,678; tie set hold5/hold6);
C/mid and C/bad act false. Shape note: this `exit` block is **not** the scorer's `ExitSpec` JSON shape
(`scorer/src/exit_engine.rs:138-164, 248-262, 300-318`: `base: {kind, k}`, `overlay: {enabled, price_ratio, flow_arm,
flow_window, max_deferrals, step_slots}`, `protect: {lead_sell_lam, creator_sell_lam, deadline_k, timeout_k, clamp_k}`,
`deny_unknown_fields`); the bot has to map one onto the other — mapping owner **[open]**.

### 5.2 Fill positions (`session3_exploratory.fill_positions_defined`; `.md` lines 80-84)

`"0"` = directly behind the trigger's buy; `"1"` = behind the trigger **and its own side wallets**, nobody else ahead;
`"2"` = one other buyer also ahead; `"late"` = the end of the trigger's slot. **All four are inside the trigger's slot.**
The recorder keys them as `positions[k]` = the reserves after the last affiliated buy (bundle floor applied) and k − 1
further non-affiliated buys (`recorder.rs:1106`), and `positions["1"]` is "the fill this engine really took". The
study's scripts read `s1p{0,1,2,L}_{flip,hold5}` (`gated_hot_by_fill.py:11`). Price of speed (hot gated wallets,
held-out, `RESULT_by_fill.md`): p0 +0.1586, **p1 +0.1367**, p2 +0.0826, late −0.0037 per SOL. The list's
`land_at_position` counts buys behind the trigger including affiliated ones (1 = right behind it, §3), so **it is not
the same number** as `max_fill_position`; the bot must not compare them.

### 5.3 `landing.*`, `risk.*`, and the shadow candidates

- `landing`: `relays ["helius_sender_fra", "jito_fra"]`; `tips_lamports {buy 1,100,000, sell 1,000,000, jito_sell 110,000}`
  (the target's constants, `.md` lines 87-88); `priority_fee_lamports {buy 0, sell 0}`; `failed_copy_budget_sol_per_hour 0.0`;
  `same_slot_share null`; `index_gap_p50 null`; `status "PENDING landing test (Phase 3)"`.
- `risk`: `max_open_positions 0`, `max_sol_per_position 0.0`, `max_sol_per_hour 0.0`, `credits_per_day 0`, note
  "filled by the user, never by the study". **All zero today** — a bot that reads them as caps opens nothing.
- `session3_exploratory.lane_W_hot_exit_shadow_candidates`: `acting "flip"`, `leading_candidate "flow"`, definition =
  the scorer's `ExitPolicy::Flow` (hold from s + 1; sell on the first slot with net flow ≤ 0 or price ≤ 0.90 × peak;
  at the latest s + 10); `flow_minus_flip_per_sol` first half [+0.0055, 0.0015], second [+0.0044, 0.0014], clean
  [+0.0040, 0.0012], pre_v1 [+0.0053, 0.0014]; `flow_minus_hold5_per_sol` [+0.0109, 0.0027] / [+0.0053, 0.0021];
  `adoption_rule` = decision 37: paired flow − flip ≥ +2 clustered SE on ≥ 2,000 shadow triggers, positive in both
  halves. Shadow-mode arms only (`status`: "carried for the shadow bot to measure, not as acting rules").
- Other `session3_exploratory` keys (context, not acting): `wallet_persistence` (Spearman +0.71, 3,739 wallets),
  `landing_cost_scenarios` (§6.6), `target_deferral_value_on_his_positions`, `congestion_entry_from_post_execution_stream` (rejected), `b4_fetch`.

### 5.4 Keys `program/SPEC.md` §4.5 (lines 779-803) requires — which exist today [measured: grep of the JSON]

| key | in the file today | SPEC value / who sets it |
|---|---|---|
| `landing.deadline_offset_slots` | **absent** | 8 — engine owner (his 0x1c deadline = landing slot + 7/8 in 5,278 of 5,505) |
| `classes[].tracked_min` | **absent** | 1 for lane W, 0 for lane C — engine owner |
| `landing.buy_slippage_bps` | **absent** | from the shadow distribution of `1 − fill / t_quote`, quantile declared first |
| `landing.sell_slippage_bps` | **absent** | from shadow; constraint 0 < v < 10,000 |
| `landing.sell_slippage_widen_bps` | **absent** | from shadow; > 0 |
| `landing.sell_slippage_cap_bps` | **absent** | engine owner; `sell_slippage_bps ≤ cap < 10,000` |
| `landing.sell_retry_max_attempts` | **absent** | engine owner; ≥ 2 |
| `landing.sell_retry_slow_interval_slots` | **absent** | engine owner; ≥ 1 |
| `landing.cu_limit_buy` / `cu_limit_sell` / `cu_limit_amm_sell` | **absent** | 100,000 / 100,000 / 150,000 provisional, then 1.33 × harness measurement |

A grep for `slippage`, `allowance`, `deadline`, `tracked`, `cu_limit`, `sell_retry` over the JSON returns nothing.
**Fail-closed rule** (`program/SPEC.md:787-791`) [design]: the bot checks the **complete** key set, buy side and sell side,
before it opens any position, and refuses to build a real-SOL BUY while any key is missing or fails its constraint; keys
are read at load and **pinned to each open position for its lifetime**; a reload that removes or breaks a key stops new
buys only. Shadow mode needs no allowance keys — it is the measurement that fills them. Keys that exist today
(`size_sol 1.0`, `max_fill_position 1`, `exit.base`, `protect.timeout_slots 90`, tips, relays, priority fees 0) are read
as they are (`SPEC.md:805-806`).

---

## 6. Definitions the bot must implement exactly as the study did

### 6.1 Coin age (slots) [measured]
`age = trigger_slot − create_slot` where `create_slot` is the slot of the mint's pump.fun **`CreateEvent`** as the
scorer saw it (`scorer/src/engine.rs:1989`, `curve.rs:1019`); `None` / `u16::MAX` when the create was not seen
(`score.rs:416-420`). Every hot / consistency figure **dropped unknown-age rows** (`gated_hot_by_fill.py:26`,
`results/05_consistency_gate/consistency.py:32`, `edge.py:90`), so an unknown age is not "0" and not "in range".
The engine's upper bound 300 comes from the design template (`docs/archive/STUDY_TO_ENGINE.md:66` → `make_engine.py:55,62`);
the study's own row filters used **age ≥ 1 with no upper bound** — whether ages > 300 were in the measured cells is
**[open]** (the window is what the file says; the bot applies the file). Slot pace in the recording: 317 ms per slot on
average, not 350 (`RECOMMENDATIONS.md:129-130`) — deadlines in slots, never milliseconds.

### 6.2 Lane W trigger [measured]
The scorer's wallet trigger (`engine.rs:7-9`): any **buy** of at least `--min-trigger-sol` (**0.5 SOL**, `config.rs:360-365`)
by a **non-creator** wallet on a pump.fun **SOL** curve holding at most `--max-curve-sol` (**60 SOL**, `config.rs:437-439`)
real SOL before the trade; mayhem-mode and non-SOL curves skipped. The study kept `q ≥ 0.5` and age ≥ 1 on top
(`gated_hot_by_fill.py:26`). For the bot: a **listed wallet's buy** on the curve, coin age in `coin_age_slots` = [1, 300]
per the engine; the trigger's size floor for acting (0.5 SOL as recorded, or the row's `bot_hints.trigger` median) is
**[open]** — the engine file carries no `min_trigger_sol` key. Detection is tier 1 (listed signer + pump program +
curve account) then tier 2 for side and size (`CLAUDE.md` §3.3).

### 6.3 Lane C trigger [measured]
The creation lane's trigger is the creator's first buy in the creation slot (the dev buy), or — with
`--dev-trigger-no-buy`, which the recording ran with from 2026-09-10 08:48 UTC (`study_archive/logs/run_forever.log`)
— the `create_v2` itself when there is no dev buy (`engine.rs:7-19`); a dust dev buy in (0, 0.001) SOL vetoes the launch
(`config.rs:388-395`). Age is 0 by construction (`coin_age_slots [0, 0]`). The bot detects the pump.fun `create`
instruction (CreateEvent discriminator `1b72a94ddeeb6376`, `CLAUDE.md` §3.3) by a **listed creator**.

### 6.4 The consistency gate [measured: `consistency.py:1-11, 43-54`; `gated_hot_by_fill.py:29-34`]
Entity = the trigger wallet (lane W, age ≥ 1, q ≥ 0.5 SOL) or the creator (lane C). Take its rows **before** the cut
(the study: the in-scope median slot; live: its own prior history), in slot order, split at the count midpoint
`h = (n + 1) // 2`; edge = the 1 SOL flip at position 1, **per-coin means first**; consistent ⇔ both halves' mean > 0;
depth floor **≥ 5 distinct pre-cut coins**. Held-out result: lane W +0.0670 ± 0.0022 (1,443) vs −0.0095 ± 0.0009 (3,314);
lane C +0.0617 vs −0.0164 (`c2_criteria.2_consistency`). Thresholds are declared in `RECOMMENDATIONS.md:18-21`
("min 5 prior coins with context-bearing triggers; each half net positive at the 1 SOL flip at position 1; re-evaluated
every round with admission and demotion hysteresis declared before the next recording"). The scorer does **not** compute it
today (Phase 2 W-D, `bot/PHASE2_PLAN.md` item 4).

### 6.5 The C.6 tiers and the tier the bot acts on [doc: `RECOMMENDATIONS.md:134-151`]

| tier | rule (from the wallet's past only) | held-out |
|---|---|---|
| seen | < 5 coins with context-bearing buys | never listed |
| probation | ≥ 5 coins AND consistent, passes the deployed gates | 84% positive after; all buys +0.053 ± 0.001 |
| listed | probation AND ≥ 10 coins AND lower bound (edge − 2·SE over its coins) > 0 | 92% positive; +0.066 ± 0.002; 493 wallets fit the 500 cap |
| **act now** | a listed (or probation) wallet that is **HOT at the moment of the buy** (the row-flag rule of §4) | **+0.137 ± 0.004** next-slot sale, +0.132 ± 0.005 hold 5; 3 SOL +0.126; 2,780–4,260 triggers/day |
| demoted | lower bound over the 48 h-half-life ring ≤ 0, or consistency fails on the latest two halves | design proposal, not measured |

The bot **acts on "act now"** (decision 32, `docs/DECISIONS.md:122-129`: "the shadow bot acts on HOT buys of GATED
wallets"), which in the engine file is the class row `hot` (act true) and, once the gate ships, the row
`neutral|strict, consistent`. "Hot" here is the walk-forward row flag; the bot never computes it (`CLAUDE.md` §3.3),
so it needs the scorer to expose it (§7). Note `RECOMMENDATIONS.md:149-151`: hot "measures a following, not trading
skill; the edge exists only directly behind the wallet, ahead of that following".

### 6.6 Size — two statements, both carried, not decided here
- Engine: `size_sol 1.0` on every class; "1 SOL until the landing test; 3 SOL costs 0.004–0.005 per SOL more (price
  impact only), so 2–3 SOL is open where the class edge exceeds +0.06 — the user's spend gates decide" (`.md` lines 78-79;
  `RECOMMENDATIONS.md:97-98`). Spend gates: `CLAUDE.md` §3.5 (≤ 0.75 SOL per position until the sizing rule is confirmed).
- Step 19 (`results/19_exits_after_costs/RESULT.md:9-22`; JSON `session3_exploratory.landing_cost_scenarios`): at the
  target's **average** all-in landing cost (0.1225 SOL per position: priority fee 0.048 + tip 0.045 + failed copies 0.028
  on the buy, 0.0008 on the sell; 4.5% of his 2.74 SOL mean entry) only hot buys of gated wallets at **≥ 3 SOL** clear
  the +0.081 bar (+0.086 next-slot, +0.081 hold 5; +0.26 SOL a trade); **1 SOL cannot carry his average cost (+0.016)**;
  at his **median** cost (0.0064 SOL) every class keeps its engine figure. The landing test decides which world applies.
  Decision 32: paper-size at 3 SOL in shadow and price every paper trade under the three scenarios.

### 6.7 `busy_max_other_wallets`
`null` on every class [measured]. `RECOMMENDATIONS.md:28-29`: busy-share does not separate (−0.0077 ± 0.0033);
"Do not add a busy-ness threshold". The template's `2` (`docs/archive/STUDY_TO_ENGINE.md:66`) was not adopted.

---

## 7. How the scorer will expose tiers to the bot — **[open]**, Phase 2 W-D proposal

Nothing below exists in `follow_list.json` today. What exists that is adjacent [measured]: `gate.excess_lb` =
crowd-adjusted excess − 1.96·SE (`score.rs:3556-3562`) — a lower bound, but of a **different** quantity from C.6's
"edge − 2·SE over its coins" (own flip, per coin); `group leader` / `leader_provisional` (≥ 30 coins or not); `class`
(report-round hot, §4); `n_total`, `days_active`. Proposed row fields (names are a proposal, `bot/PHASE2_PLAN.md` item 4;
thresholds are C.6's, not re-tuned):

| field | type | meaning | status |
|---|---|---|---|
| `tier` | `seen` \| `probation` \| `listed` \| `demoted` | C.6 tier from the wallet's own history | [open] |
| `consistent` | bool | §6.4 on the wallet's own prior history, 5-coin floor | [open] |
| `lower_bound` | f64 | own position-1 flip edge − 2·SE over its coins (C.6 ranking key) | [open] |
| `hot_now` | bool | the recorder's row-flag rule (§4) at the report round — the closest the list can get to "hot at the moment of the buy" without the bot scoring | [open]: staleness ≤ one report round; whether that is acceptable, or the round must shorten, is unmeasured |

Until these ship, the only acting class the list can serve is `class == "hot"` (report-round definition, §4) on a
`group leader` wallet, and `class good` on a creator.

---

## 8. Open questions (for the spec, not answered here)

1. Class mapping: engine `hot` ← list `class ∈ {hot, strict}` (is_hot) or `hot` only? `strict` is a superset (§2.1);
   the study's flag would be true on both. **[open]**
2. Report-round `class` vs at-trigger flag: disagreement rate on live triggers is unmeasured. **[open]**
3. Unknown coin age: the study dropped it; the bot should treat it as "not in range" (fail-closed) — to be written into
   the spec. **[open]**
4. The engine `exit` block → scorer `ExitSpec` mapping (lamport thresholds 500,000,000; `clamp_k`; `deadline_k`). **[open]**
5. `risk.*` all zero: who fills it and when, before shadow counters mean anything. **[open]**
6. A trigger-size floor for acting (0.5 SOL recorded pool vs the row's median): no engine key. **[open]**
7. `coin_age_slots` upper bound 300: design carry-over, not a measured cut. **[open]**
