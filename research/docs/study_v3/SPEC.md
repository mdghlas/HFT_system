# Study v3 specification (2026-09-09, amended 2026-09-09 after the first run)

**Amendments.** The first run exposed contract-level defects; each is marked `[A<n>]` where it changes
the text below, and the reason is given here.

- `[A1]` **Data hygiene.** (a) A mint whose records carry `vs == 0`, or `q == 0` while `t > 0`, is
  decoder-broken (example `DbrcAN6dbpN4HMWJzV7HWzUPhDu7SUVE34x1qEsHpump` in `w_443480000`, whose whole
  book decodes with zero reserves); such a mint is dropped from **both** lanes, because a zero-reserve
  fill is not a price. (b) A create with no trade inside the window is dropped: the mayhem flag lives on
  the trades, so its mayhem status is unknowable and it cannot be certified non-mayhem. (c) The valid
  range ends at `lo + 8999 - max(H, RUG)`, so the 30-slot rug window is never truncated by the window's
  end (the old `lo + 8999 - H` measured the last ten slots' rugs on partial data).
- `[A2]` **Lane W carries an age dimension** (0 = the mint's create slot, 1-300, >300, unknown). An
  age-0 buy is one of the create slot's side wallets, i.e. lane C's population seen from the other side;
  mixing it into the lane W headline was worth about 0.08 per SOL on the hot >= 2 SOL cut. The lane's
  headline and the W.1 / W.2 readings are at age >= 1; age 0 is reported separately.
- `[A3]` **The detector must not look ahead.** The engine's sells-with-lead rule reads up to 30 slots
  after the fill, so it cannot place a fill or build a flow-exclusion set; it is kept only as a hindsight
  report (`side_n_hind`, `last_aff_hind`). The contiguous-run flag applies only inside the 8 candidates
  the detector sees, and the exclusion is per wallet.
- `[A4]` **The simulator prices our own impact on the constant product.** With `K = vs_end_k x vt_end_k`,
  `vs_live = vs_end_k + s_net - out_gross` and `vt_live = K // vs_live`; the old
  `vt = vt_end_k - t_us + tok_sold` broke the invariant whenever the market traded between our fill and
  our sell, which inflated size 3. Also: `flowx_t1` lags **every** decision by a slot; `costfirst_a50`
  has no net-flow exit once the cost is covered; the harvest family is split into `flowx_harvest_aX`
  (flowx's fill rules first) and a pure `harvest_aX`; `flowx_rel` is added; every flow figure is carried
  in integer lamports and every flow test in the simulator reads the integer; `dev_bucket` separates
  "no dev buy" from a dust buy; `prior_rug_rate` only counts a prior launch whose rug window has closed;
  a **position 0** (the fill directly behind the lead, ahead of the side wallets - the old study's "+1")
  is added so the decomposition against `SIGNAL_STUDY_AND_EXECUTION.md` is visible in one table.
- `[A5]` **Every reading in `STUDY_V3_RESULTS.md` is generated from the table it sits under**, after
  three hand-written readings were found to contradict their own tables.

Purpose: measure, on the six-hour dataset, three entry lanes with the fill placed **immediately behind
the trigger and its affiliated wallets on that mint**, at copy sizes of 1, 2 and 3 SOL, under exits that
read the SOL flow of the fill slot and the following slots. The results become `MATH_ENGINE_V3.md` and
`math_engine_v3.json`, and the row format becomes the schema of a live recorder in `pump_scorer`, so the
same study script runs on days of recorded stream data later.

## 0. Ground rules

- Dataset: `recovered/session3/data/w_*.jsonl.gz` (six one-hour windows of every successful pump.fun
  bonding-curve transaction; record formats in `recovered/session3/README.md`). Process one window at a
  time, in slot order, as `~/pump_scorer/reference/exit_measure.py` does (3.7 GB of RAM on this machine).
- Reuse, not reinvent: `load_window`, the trade tuple, `buy_tokens`, `sell_sol`, `price`, `outcomes`,
  `balance_twin`, `size_twin`, `classify`, `reach_figures`, `fill_at` and `simulate` from
  `exit_measure.py` are the engine's definitions; copy them and extend. Any deviation must be named in
  the output's `definitions`.
- No look-ahead: every "prior" feature (creator class, hot flag, wallet history) uses only trades whose
  slot + 5 < the trigger slot, from the windows processed so far. Trigger rows are valid only when the
  trigger slot is at least `lo + 100` (100 slots of history in the window for the quiet features) and at
  most `lo + 8999 - max(H, RUG)` `[A1c]`. **No fill and no flow figure uses information after the fill
  slot** `[A3]`: the detector that places the fill and builds the exclusion set runs on fill-time rules
  only (same transaction, same fee payer or the buyer is the lead, inside the contiguous run of the 8
  candidates, pre-balance twin, route-and-size twin, points 2), and the sells-with-lead rule is reported
  as hindsight only.
- Mayhem-mode mints are excluded everywhere, and so are decoder-broken mints and creates with no trade
  in the window `[A1a, A1b]`. The creator's own later trades and the affiliated wallets' later trades are
  excluded from every flow figure; the trigger wallet's own later trades too. The exclusion is **per
  wallet**: one flagged slot-0 buy removes that wallet's trades from every slot inside H `[A3]`.
- Money units: SOL of profit per 1 SOL of position, net of 1.25% pump fee per side, 0.0011 SOL of buy
  tip and 0.001005 SOL per sell (the study's constants), plus one sensitivity table with the buy tip at
  1% of size (win rate recomputed under the shift; no `costfirst` column, whose switch reads the tip)
  `[A4]`. Our own fill's impact is carried through every later price **on the constant product**: with
  `K = vs_end_k x vt_end_k`, `vs_live = vs_end_k + s_net - out_gross`, `vt_live = K // vs_live`, and
  every price the policy reads (px, the running peak) and every sell prices against that state `[A4]`.
- Flow units: every flow figure (`buys_lam_k`, `sells_lam_k`, `net_lam_k`, `lead_sell_lam_k`,
  `creator_sell_lam_k`, `G_lam`, `F5_lam`) is an integer number of lamports on the row, and every flow
  test in the simulator reads the integer, so a row re-simulates exactly `[A4]`.
- H = 20 slots of forward data; rug window 30 slots for the sells-with-lead rule.

## 1. Lane C: creation, behind the launcher and its side wallets

Trigger: every `create` / `create_v2` record (creator W) in the valid range. The **lead** is W's first buy
in the create slot when it exists (any size, including tiny); otherwise the create itself (W, the
create's payer, the create's transaction index). `dev_buy_sol` is 0 when there is no dev buy.

Affiliated run: the engine's detector (`classify`, rules payer / run / balance / route / sell, points 2,
history rules not measurable offline and reported as such) on the first 8 buys behind the lead in the
create slot. Record `side_n` (affiliated buys), `side_sol`, `side_same_tx` (in the lead's transaction),
`side_contiguous` (in the contiguous run), the per-rule counts, and the transaction-index layout of the
first 8 buys (`txi - lead_txi` and `intra` for each, with its affiliated flag and SOL).

Fill positions: **position 0** = the reserves directly after the lead, ahead of its side wallets (the
old study's "+1"; `[A4k]`); position k (1..6) = the reserves after the last affiliated buy and after
k - 1 further **non-affiliated** buys of the create slot (end of slot when there are fewer; the lead's
own post-state when k = 1 and no affiliated buys, which is then the same fill as position 0). `late` =
the reserves at the end of the create slot (a copy that missed the slot's first part). The number of
non-affiliated buys of the slot that sit ahead of each position is recorded as `others_ahead_k`.

Sizes: S in {1, 2, 3} SOL at every position and at `late`.

Walk-forward creator class (prior launches only): `good` = at least one prior launch and the median of
their F5 (net non-affiliated other-wallet inflow through s + 5) >= 1 SOL; `bad` = at least one prior
launch and that median < 0.5 SOL; `mid` = between; `unknown` = no prior launch in the data. Also record
`prior_launches`, `prior_f5_median`, `prior_rug_rate` (share of prior launches with a creator sell
inside 30 slots, counted only over launches with `s_prior + 30 < s` so the window has closed, with
`prior_rug_n` the number counted; `[A4h]`), `prior_side_n_median`, `prior_dev_buy_median`.

Timing: `txi_frac` = lead transaction index / the highest transaction index seen in that slot across
all mints in the dataset (a lower bound of the block size). Buckets < 0.25, 0.25-0.5, 0.5-0.75, >= 0.75.

Also record: `rug_slot` (slots from the create to W's first sell within 30 slots, or null), `rug_sol`,
`creator_sold_5` (W sold within 5 slots), `complete_20` (curve completed within H).

## 2. Lane W: tracked-wallet buys, quiet and active mints

Trigger: every buy of at least 1 SOL by a wallet U that is not the mint's creator, on a curve holding
at most 60 SOL real before the trade, non-mayhem, in the valid range. Size buckets [1, 2), [2, 3),
[3, 5), >= 5 SOL; the lane's main threshold is >= 2 SOL and every table is also cut at >= 1 and >= 3.

Pre-trigger activity (non-creator wallets other than U, on this mint):
`pre_uniq_same` = distinct wallets that traded in slot s before the trigger's (txi, intra);
`pre_uniq_prev` = distinct wallets in slot s - 1; `pre_uniq_5`, `pre_uniq_20`, `pre_uniq_100` = distinct
wallets in [s - N, s) plus the same-slot ones; `pre_sol_5` / `pre_sol_20` = their net SOL;
`last_trade_gap` = slots since the previous trade on the mint (null when none in the mint's history);
`age` = s - create slot (null when created before the window), bucketed 0 / 1-300 / >300 / unknown and
carried as a dimension of the lane's main, active-sub, alternative-quiet, timing and exits-comparison
tables; the lane's headline and the W.1 / W.2 readings are read at age >= 1, which means every bucket
except 0 (a mint created before the window has an unknown but certainly positive age) `[A2]`.

Quiet (main definition, the user's): `pre_uniq_same + pre_uniq_prev == 0`. Also report quiet under
`pre_uniq_5 == 0`, `pre_uniq_20 == 0`, `last_trade_gap >= 20`, `last_trade_gap >= 100`. Active = not
quiet under the main definition, sub-buckets by `pre_uniq_same + pre_uniq_prev`: 1-2, 3-5, 6+.

Affiliated run behind the trigger: the detector with the wallet rules, floor 0 (Axiom multi-wallet buys
land with gaps). Position 0, positions k (1..4) and `late` as in lane C. Sizes 1, 2, 3 SOL.

Walk-forward hot flag exactly as in `exit_measure.py` (at least 2 prior triggers of the 0.5 SOL pool with
slot + 5 < s, median F5 >= 1, hit px5 >= 1.10 in at least 50%). Also `prior_triggers`, `prior_f5_median`.

Timing: `txi_frac` as in lane C. Record `trigger_route` (the router prefix), `u_share` (trigger SOL over
the buyer's pre-balance when known), `trigger_sold_k` (slot of U's first sell within H, or null).

## 3. Exits (every policy at every size and position)

- `flip`: sell all at the end of s + 1.
- `flow`: the engine's: from s + 1 sell all on the first slot whose net non-affiliated flow <= 0 or whose
  end price <= 0.90 x the peak since entry, else at s + 10.
- `flowx` (the v3 proposal): at the end of the fill slot let G = net non-affiliated SOL that landed behind
  our fill in that slot. If G >= max(0.5 x S, 1 SOL): sell 40% at the end of the fill slot (the quick
  chunk). If G < 0.5 SOL: sell all at the end of s + 1. Otherwise hold. From s + 1: sell all on the first
  slot k where net flow <= 0, or end price <= 0.90 x peak, or the lead (creator for lane C, U for lane W)
  sells >= 0.5 SOL in slot k, or k = s + 10.
- `flowx_t1`: the same signals read one slot late - **every** decision made at the end of slot k executes
  at the end of k + 1, the quick chunk at s + 1 and the no-flow exit at s + 2 `[A4b]`: what a
  tier-1-only engine gets.
- `flowx_rel`: flowx with size-relative thresholds - quick chunk at G >= 0.5 x S, sell all at s + 1 at
  G < 0.25 x S `[A4e]`.
- `flowx_harvest_a25 / a50 / a75`: flowx's fill-slot rules first, then on each slot k >= 1 with net flow
  F > 0 sell tokens worth alpha x F, whole percents of the original amount, floor 5%, with flowx's hard
  exits `[A4d]`.
- `harvest_a25 / a50 / a75` (pure): in the fill slot sell alpha x G as a percentage of the original
  tokens (floor 5% when alpha x G is positive but smaller, nothing when G <= 0); no no-flow exit; then
  alpha x net on each positive slot, hard exits net <= 0, price <= 0.90 x peak, lead sell >= 0.5 SOL,
  k = 10 `[A4d]`.
- `costfirst_a50`: `flowx_harvest_a50` until the cost is covered; once covered the remaining bag exits
  only on price <= 0.85 x peak, a lead sell >= 0.5 SOL, or k = 15 - no net-flow exit `[A4c]`.
- `ladder`: the target's schedule as implemented in `exit_measure.py` (policy v2).
- `trail`, `hold5`, `hold10`, `oracle` as in `exit_measure.py`.

For each policy: mean, win rate, p10 / p50 / p90, n, capture = mean / mean(oracle) when the latter > 0.
`G_fill` distribution (p10 / p50 / p90 and the share >= 1 SOL) per class, size and position.

## 4. Outputs

`docs/study_v3/rows_v3.jsonl.gz`: one row per trigger, lane C and lane W, with every feature above and
the per-slot vectors for k = 0..H: `buys_k`, `sells_k` (non-affiliated others, SOL) with their integer
`buys_lam_k` / `sells_lam_k` / `net_lam_k`, `lead_sell_k` / `lead_sell_lam_k` (sold by the lead),
`creator_sell_k` / `creator_sell_lam_k`, `price_end_k`, `vs_end_k`, `vt_end_k`, plus `after_buys0` = the
list of buys behind the lead in the fill slot in order as `[txi_delta, intra, sol, affiliated, vs_post,
vt_post]`, and `sim` = {size: {position: {policy: pnl_per_sol}}} for sizes 1/2/3, positions 0..6 (C) /
0..4 (W) and `late`. Rows must be self-sufficient: any new exit rule can be re-simulated from a row
alone, and with the integer flows the re-simulation is exact `[A4f]`.

`docs/study_v3/study_v3.json`: every table of sections 1-3 (lane C by class x size x position x policy;
lane C per creator with >= 3 launches; lane C by dev-buy bucket 0 (no dev buy) / dust (< 0.001) / < 0.5 /
0.5-2 / 2-10 / >= 10 `[A4g]` for the record; lane C timing (with `n` on every group `[A4i]`) and late;
the lane C position decomposition against the old study's "+1" `[A4k]`; lane W quiet vs active x size
bucket x hot x **age** x position x policy `[A2]`; active sub-buckets; the alternative quiet definitions;
lane W timing; the exits comparison per lane; the tip sensitivity), with a `definitions` block naming
every fix and an `n` on every cell. `docs/study_v3/STUDY_V3_RESULTS.md`:
the tables in readable form with a short reading of each, **generated from the table it sits under**
`[A5]`, plus a `Fixes applied` and a `Deviations from SPEC.md` section.

Script: `docs/study_v3/study_v3.py`, Python 3 standard library only, `python3 study_v3.py <out_dir>
w_*.jsonl.gz` (or `<out_dir> --tables-only` to rebuild the tables and readings from the rows), one window
in memory at a time, rows appended as they are produced, progress on stderr. `run_meta.json` carries the
per-window counts (including `mints_broken`, `creates_no_reserves`, `creates_no_trades`), the sanity
block and the `fixes_applied` list `[A1]`..`[A5]`.

### 4.1 Rows schema versions 4 and 5 (the scorer's recorder, 2026-09-11 and 2026-09-12)

The scorer's study recorder (`pump-scorer --record-triggers`) writes the rows above with 29 more
top-level keys (version 4; `SCORER_V4_PLAN.md` section 5, `V4_WORK_ORDER.md` section 4) and, since
version 5 (`RECORD_SCHEMA_VERSION = 5`, 2026-09-12), 2 more (`creator_raw`, `is_holder_reward`; see
the end of this section). Keys are **added, never renamed**: every rows_v3 key keeps its name and
its meaning, so a lane-C row carries 64 + 29 + 2 = 95 keys and a lane-W row 65 + 29 + 2 = 96. Each
position in `positions` gains `G_q` and `F5_q`. The recorder's `recorder_meta.json` repeats every
definition below in its `definitions` block.

`study_v3.py` reads a version-4 row exactly as it reads a version-3 row, after one filter:
`compact_rows` skips every row whose `venue` is not the selected one (`--venue`, default
`pump_curve`; a row without the key is `pump_curve`, which every row written before version 4 is).
Without the filter a LaunchLab row would either stop the run on its null `sim` or average a second
population into the pump tables, the failure `[A5]` exists to prevent.

| key | type | on a pump.fun SOL row | meaning, in plain words |
|---|---|---|---|
| `venue` | string | `"pump_curve"` | which market the trigger traded on: `pump_curve` (a pump.fun bonding curve priced in SOL), `pump_curve_custom_quote` (a pump.fun curve priced in another asset) or `launchlab` (a Raydium LaunchLab curve) |
| `pool` | base58 or null | the bonding curve of the mint's `CreateEvent`; null when the run did not see the create | the market account the trigger traded against; for LaunchLab its `PoolState`. Once a mint can have several pools, `m` alone no longer names the market |
| `quote_mint` | base58 or null | null | the asset the curve is priced in; null means SOL |
| `quote_decimals` | integer | 9 | decimal places of the quote asset: one raw unit is 10^-decimals of a whole token. **Open-ended — read it, never assume it.** Known to occur: 5, 6, 8, 9, 11 and 12. Of those, 6, 8, 9 and 12 are measured over the 95 pump.fun quote assets (XMR is the single 12), and the documented LaunchLab allowlist already records 5, 6, 8, 9 and 11 (LAUNCHLAB_STONKFUN.md section 2.8 step 9; SCORER_V4_PLAN.md line 218) — the 2026-09-11 live sighting of the `oreoU2P8…` quote asset *confirmed* 11 rather than discovering it. A new quote asset can carry a value none of these sources names, so a reader that assumes 9 — or assumes this list is complete — mis-scales every raw-unit figure on the row |
| `quote_is_sol` | bool | true | true when the curve is priced in SOL, the same as `quote_mint` being null |
| `quote_price_num`, `quote_price_den` | decimal string or null | `"1"`, `"1"` | how many lamports one raw unit of the quote asset cost, as the exact fraction num / den, read by the price sidecar; strings because the integers can exceed what a JSON number holds exactly; null when no reading was taken within `--quote-price-max-age-slots` (default 25) slots before the trigger |
| `quote_price_pool` | base58 or null | null | the pool the price was read from |
| `quote_price_slot` | integer or null | null | the slot the price was read at, at or before the trigger slot, never after it |
| `quote_price_age_slots` | integer or null | null | the trigger slot minus `quote_price_slot` |
| `quote_price_conf_bp` | integer or null | null | how far apart, in basis points, the two deepest pools priced the asset in the same read (null when only one could be read): a measured spread |
| `quote_price_status` | string | `"identity"` | why the price is what it is: `identity` (SOL, nothing to read), `snapshot` (a fresh reading), `stale` (priced, but not inside the window), `missing` (never priced), `no_file` (no price file read, or `--quote-prices none`). Only `identity` and `snapshot` rows carry a price; the others carry nulls, never a stand-in |
| `fee_rate_ppm` | integer or null | (`fee_basis_points` + `creator_fee_basis_points` + `cashback_fee_basis_points`) x 100 of the trigger's `TradeEvent` | the fee rate the trigger paid, in millionths (12500 = 1.25%); null when no event carried one (a trigger hung on the create itself). `buyback_fee_basis_points` is left out: it is the share of the protocol fee sent to buybacks, not a charge on the amount. The study's `FEE = 0.0125` is unchanged; this is what applied |
| `curve_quote_total` | integer | the trigger's `vs` | how much quote the curve held right after the trigger, in raw units (pump.fun: the virtual SOL reserves, which include the real ones; LaunchLab: `virtual_quote + real_quote_after`). A flow divided by it is a share of the curve and needs no price |
| `buys_q_k`, `sells_q_k`, `net_q_k`, `lead_sell_q_k`, `creator_sell_q_k` | integer arrays | identical to the `*_lam_k` arrays | the same per-slot flows in the quote asset's own raw units |
| `positions[k].G_q`, `positions[k].F5_q`, `side_sol_q` | integers | identical to `G_lam`, `F5_lam` and the lamports of `side_sol` | the same figures in the quote asset's own raw units |
| `ts`, `ts_source` | integer, string | the trigger's `TradeEvent.timestamp`, `"chain_event"` | the trigger's time in unix seconds and where it came from; LaunchLab rows say `slot_estimate` (their events carry no time) |
| `base_token_program`, `quote_token_program` | base58 or null | the create's `token_program` (null when the create was not seen), null | the token programs of the traded token and of the quote asset; native SOL has none |
| `base_transfer_fee_ppm`, `quote_transfer_fee_ppm` | integer or null | null, null | the Token-2022 transfer fee on each side, in millionths: the base side as observed on the trade legs, the quote side from the price sidecar's reading of the quote mint |
| `scaled_ui_multiplier`, `scaled_ui_effective_ts` | number or null, integer or null | null, null | the display multiplier of a scaled tokenised quote asset and when it took effect; for comparing a row with an outside quote only, never applied |
| `trigger_ix_stack_height` | integer or null | the depth of the pump.fun instruction that emitted the trigger's event | 1 = the transaction called pump.fun (or LaunchLab) directly, 2 = a router such as Axiom or Jupiter called it, 3 = something a router called called it; null when the notification did not say |
| `creator_raw` (v5) | base58 or null | the `creator` field of the mint's `CreateEvent`, exactly as emitted; null when the run did not see the create | on an ordinary coin the launcher, equal to `creator`; on a holder-reward coin a stand-in address pump.fun makes for each coin, which never trades and is not the launcher. Null on LaunchLab rows |
| `is_holder_reward` (v5) | bool or null | the `CreateEvent`'s `is_holder_reward` byte; null when the run did not see the create or the create predates the byte | true when the coin was launched as a pump.fun holder-rewards coin (`create_v2` with `is_holder_reward` set, possible since 2026-09-12), whose creator fee goes to its holders; false on an ordinary coin. Null on LaunchLab rows |

**Version 5 and the meaning of `creator` (2026-09-12).** Since about 15:24 UTC on 2026-09-12
pump.fun can launch *holder-rewards coins* (pump-public-docs `HOLDER_REWARDS_README.md`). On such a
coin the `CreateEvent`'s `creator` field is a per-coin stand-in address and the launcher — the
wallet that signed the create and made the dev buy — is the event's `user`. `creator` (a rows_v3
key) keeps its meaning, *the launcher*: on a holder-reward coin it is now the event's `user`, and
the dev buy, `has_dev_buy`, `dev_buy_sol`, `dev_bucket`, `creator_sell_k`, `rug_slot`,
`creator_class`, the `prior_*` keys and the exclusion set `{lead, creator}` are all measured on
that wallet. On every other coin `creator == creator_raw` and nothing changed. A schema-4 row on a
holder-reward coin (written between 15:24 UTC on 2026-09-12 and the first version-5 build) names the
stand-in as `creator`, records `dev_bucket = "0"` although the launcher bought, and — with
`--dev-trigger-no-buy` off — carries the launcher's dev buy as a lane-W row instead of a lane-C one;
such rows cannot be recognised from the row alone and should be excluded by time window.

On a pump.fun SOL row every `*_q_*` integer is byte-identical to its `*_lam_*` twin and `net_q_k ==
buys_q_k - sells_q_k` exactly: the flows are in the curve's quote raw units, and SOL's raw unit is
the lamport. `[A4f]` (an exact integer re-simulation) therefore holds in any quote asset: the unit is
that asset's own raw integer, and the conversion to SOL is the exact rational
`quote_price_num / quote_price_den` carried on the same row.

### 4.2 The audit keys of the rows-only venues (scorer plan step P3b)

A row whose `venue` is **not** `pump_curve` carries nine keys more. They are deliberately absent from
a pump.fun SOL row, which keeps exactly the 93 / 94 keys of section 4.1, so nothing the study already
reads can move. `study_v3.py` ignores keys it does not know, and it keeps one venue per run
(`--venue`), so these never reach a pump table.

| key | type | meaning, in plain words |
|---|---|---|
| `sim_status` | string | whether the row's `sim` block could be simulated at all. `ok`: it was. `no_price`: the curve is priced in another asset and no price reading was taken within `--quote-price-max-age-slots` before the trigger, so a SOL copy size cannot be converted into the curve's own units. The `sim` is then **null** rather than a guessed conversion, and the integer flow vectors are still written, so the row can be re-simulated offline once a price is supplied |
| `arith_ok` | bool | whether the trigger reproduced exactly under the venue's documented curve arithmetic (LaunchLab: the fee rate solved from the event's own four fee fields, then the fill re-derived with the terminal clamp). A `false` row is still written, from the event's own figures, and is never silently corrected |
| `venue_ix` | string or null | which venue instruction produced the trigger (`buy_exact_in`, `sell_exact_in`, `buy_exact_out`, `sell_exact_out`); null where the event names no instruction |
| `admission_rule` | string | how the trigger was admitted: `curve_frac`, its size as a share of the curve's quote depth against `--rows-min-trigger-frac`. `--min-trigger-sol` is a SOL number and cannot be applied to another asset's raw units; a ratio needs no price |
| `admission_frac` | number | the share of the curve's total quote depth the trigger moved, so the threshold can be re-cut offline |
| `preconf_side` | string | what a decoder reading only the raw bytes, before execution, would have said the side was: `buy`, `sell` or `unknown`. An audit of the pre-confirmation contract (`LAUNCHLAB_STONKFUN.md` section 4), never something the scorer acted on. `unknown` is a refusal, not a failure |
| `preconf_size_status` | string | the same for the size. `exact`: the bytes carried it (a top-level venue instruction, or a router-declared size collapsed to a point by the signer's own pre-trade balance). `bracket`: a router declared an upper bound and no balance was cached. `unavailable`: not readable, or readable only as the zero sentinel a router patches at run time — a decoded `0` is never a size |
| `preconf_size` | integer or null | the number behind that status: the size when `exact`, the upper bound when `bracket`, null when `unavailable` |
| `preconf_rule` | string | which rule produced the pre-confirmation identity: the account offsets of the router recognised, the vault-authority fallback, or `refused` when neither applied |

On these rows `q`, `curve_sol`, `side_sol`, `dev_buy_sol` and every other SOL-named figure is in the
quote asset's own units (the raw integer divided by 10^9, the scale the lamport fields use), because
the flows they mirror are. The integer `*_q_*` vectors, `curve_quote_total` and `admission_frac` are
the figures to cut on; `quote_price_num / quote_price_den` converts any of them to SOL exactly.
