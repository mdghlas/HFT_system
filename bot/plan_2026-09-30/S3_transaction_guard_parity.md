# S3 — the transaction (3B), the per-lead guard (3E), program parity (3F) — change list, 2026-09-30

Read-only survey for the implementer. Sources: `docs/NEXT_SESSION.md` step 3, `docs/PLACEMENT_LEVERS.md` §2/§4/§5,
decision 72, the code cited by file:line (today's tree). Tags: [measured] from a file in the tree, [doc] vendor/Agave
source, [design] a choice with its reason, [pending] not yet known. 3A/3C/3D are not covered. Nothing here spends SOL.

## 0. Order of work

1. Script (§1.4). 2. Harness tests (§1.5) on the box (`--jobs 1 --features e2e`, one cargo at a time). 3. The engine
owner writes the keys (§1.2, §1.3) with the derivation in `keys_written`. 4. Template change (§1.1 route A) + tests +
re-dumped vectors. 5. Fee rule and poller (§1.3). 6. 3E behind the OFF flag (§2) + the scorer request. 7. Parity
document (§3). Log each step in `research/docs/study_final/results/SESSION_LOG.md` and `bot/BUILD_LOG.md` as it lands.

## 1. 3B — the transaction

### 1.1 The loaded-accounts-data limit on the LIVE buy

**Today.** `bot/src/runtime/build.rs:141` `envelope: EnvelopeKind::Legacy,` and `:157` `v1: V1Config {
loaded_accounts_data_size_limit: None },` — the live buy is legacy with no loaded-data limit, so Agave's cost model
charges the 64 MiB default (`docs/PLACEMENT_LEVERS.md:104`). `templates/mod.rs:326-341` (`finish`) sets the limit only
on the v1 branch (`.with_loaded_accounts_data_size_limit(limit)`, `None` refused as `V1LoadedDataLimitUnset`, `:335`);
v1 is built only as a second record for every Nth intent (`build.rs:234-265`, "recorded, never sent") with
`Some(PUMP_PROGRAMDATA_BYTES + V1_LOADED_DATA_MARGIN)` (`:254`; `runtime/mod.rs:49-51` = 10,485,715 + 10,240) — a guess
that omits every other account, Token-2022's programdata, the fee program and our own program (`bot/facts/templates.md:
39-45`: "loaded account + programdata sizes + 10,240"). `V1Config` `mod.rs:161-167`; `Budget` `:122-138` (`cu_limit`,
`priority_fee_lamports`, `cu_price_micro_lamports()` = ceil(fee × 1e6 / cu_limit)); `EnvelopeKind` `types.rs:99-103`
(`V0` refused, `mod.rs:321`). `BuyParams` `buy.rs:150-174` carries `envelope`, `budget`, `v1`; `build_buy` `:187-279`
builds ix0..ix7 (`:242-276`) and calls `finish(..., Some(p.budget), Some(p.v1), ixs)` (`:278`).

**After — route A (do first): legacy envelope + a third ComputeBudget instruction.** `ComputeBudgetInstruction::
set_loaded_accounts_data_size_limit(u32)` (`04 ‖ u32 LE`, `solana-compute-budget-interface 3.0.0`, `Cargo.toml:69`)
as `Role::LoadedDataLimit` right after `CuPrice`. Costs [measured/doc]: +150 CU (SPEC_CORE §6: each ComputeBudget ix
150), +8 wire bytes (1,097 → 1,105; 1,164 → 1,172, under 1,232). Indices shift by +1 after ix2 (Guard 3→4, CreateSeed
4→5, Init3 5→6, Buy 6→7, Tip 7→8). The classifier keys on `map.role_at(index)` (`classify.rs:177`), so verdicts are
unaffected; the pinned tests are not (§1.5). Plumbing: fold `V1Config` into `Budget` as
`loaded_accounts_data_size_limit: Option<u32>`; `finish` loses its `v1` argument; a BUY refuses `None` on EVERY envelope
(`Refusal::LoadedDataLimitUnset`, renamed); the v1 branch filters `CuLimit | CuPrice | LoadedDataLimit` (`mod.rs:328`)
and reads the same value into `TransactionConfig`. One number, two envelopes. The value comes from the engine key of
§1.2, never from `runtime/mod.rs:49-51` (delete both constants; the v1 second record reads the key too).

**Route B (after a relay check): live buys as v1.** Drops the three ComputeBudget ixs (−450 CU, 1,072 bytes, `cu.md`
`e2e/T-B1/v1`). The target sends v1 (4,509 of 46,985 rows, `docs/TARGET_WALLET.md:169`), so his relays accept it;
nothing in the tree records OUR relays accepting one [pending]. Gate: step 2's timing probe sent as v1 through each
relay (user's approval); then a config key `landing.buy_envelope: "legacy" | "v1"` (default legacy) at `build.rs:141`.

**What the limit buys [doc, from memory — the implementer verifies the constants against agave `cost-model/src/
cost_model.rs` at the pinned version].** Scheduler priority = fee ÷ cost; cost = requested CU + ceil(loaded-data limit /
32 KiB) × 8 + 720 per signature + 300 per writable account (+ a small data-bytes term). Today ≈ 140,000 + 16,384 + 720 +
3,000 (10 write locks) ≈ 160k. After (CU 105,000, limit ≈ 13 MiB → 3,328) ≈ 112k → the same lamports buy about
+43% priority (+53% at the target's 97,290). Ties among equal bids go to the earliest arrival, so this wins queued
contests, not time (`PLACEMENT_LEVERS.md:117-120`).

**How the size is counted [doc, verify against SIMD-0186 and agave `account_loader.rs`]:** every account key of the
message counts `data_len + 64`; every executable account owned by `BPFLoaderUpgradeab1e11111111111111111111111` adds its
programdata account's `data_len + 64`; accounts created in the transaction count 0; unset = 64 MiB (legacy) / 0 (v1).
The harness (§1.5) is the arbiter; the script (§1.4) is the chain-side cross-check. Note the LiteSVM fixture of OUR
program is installed by `svm_at(slot, executor)` (`sync.rs:74`) and may carry no programdata account, so the harness
under-counts our programdata by its mainnet length — take that one number from the script.

### 1.2 The CU limit

**Today.** `bot/engine/FINAL_MATH_ENGINE_L1_guard.json:3129-3131` `"cu_limit_buy": 140000, "cu_limit_sell": 108000,
"cu_limit_amm_sell": 169000`; read at `engine_json.rs:424-426`, checked `> 0` at `:477-479`, pinned at `:538-540`,
used at `build.rs:128` `Budget { cu_limit: plan.keys.cu_limit_buy, priority_fee_lamports: plan.keys.priority_fee.0 }`
and `:586` for sells. Measured whole transactions (`program/SPEC_CORE.md:204-208`, `svm-tests/results/cu.md`): BUY
78,206 (guarded 78,342, v1 77,906, guard-fail 624), SELL 60,774, MIGRATED SELL 95,173 (ATA absent). The spec's rule
(`SPEC_CORE.md:226-231`): 1.33 × measured, rounded up to the next 1,000, never below the measured p99 → 105,000 /
81,000 / 127,000 — exactly the bot's provisional constants (`engine_json.rs:45-47`). The target requests 97,290 /
89,790 (`SPEC_CORE.md:228`).

**After.** The engine owner rewrites the three keys from the harness's per-token-program measurement (§1.5) by the
spec's rule, +150 for route A's extra instruction: expected 105,000 / 81,000 / 127,000. Add
`"landing.loaded_data_limit_bytes": {"token": N1, "token22": N2}` (Token-2022's programdata loads only on a Token-2022
coin; `token_program_of` decides, `buy.rs:22`); the sells' keys (`…_sell`, `…_amm_sell`, PAMM's programdata) in a
second pass. Rounding [design]: `ceil((measured_sum + 10,240) / 262,144) × 262,144` — one 256 KiB step costs 64 CU and
absorbs a `Global`/`FeeConfig` extension without a redeploy. The keys join `key::ALL` (`engine_json.rs:55-75`, 14 → 17)
with `PROV_LOADED_DATA_LIMIT = 64 MiB` (shadow builds; live refuses as provisional, SPEC §6.3). New classifier arm
[design]: a transaction-level `MaxLoadedAccountsDataSizeExceeded` on any landed copy → `Alarm { level: 4 }` and stop
new buys — the persistent "key too small" bug, never a race. An engine-drift test (§1.5) fails on a limit outside
1.2–1.5 × measured.

### 1.3 The priority fee

**Today.** `L1_guard.json:3114-3117` `"priority_fee_lamports": {"buy": 1800000, "sell": 500000}` (flat rung L1,
`:3137`), read `engine_json.rs:411`, pinned `:543`, converted at `mod.rs:131-138`: 1.8M on 140,000 = 12,857,143
µlamports/CU — the "12.86M vs the crowd's 1.33M" of the Helius letter. The same lamports on 105,000 already give
17.1M/CU. The target's landed bid grows with the slot's rivals: p50 1.3M → 10.4M → 21.9M → 47.4M µlamports/CU
(decision 72(a), `RESULT_target_copies.md`). No fee estimate is fetched anywhere (`grep getPriorityFeeEstimate bot/src`: none).

**After [design].** `priority_fee_lamports.buy` becomes the floor; a new engine block, values written by the engine
owner from the target's fee-by-rivals curve (the illustrative numbers below are NOT values):
```
"priority_fee_rule": { "source": "helius_estimate" | "flat", "estimate_level": "high",
  "estimate_max_age_ms": 3000, "floor_lamports": {"buy": …, "sell": …}, "cap_lamports": {"buy": …, "sell": …},
  "contention_premium": {"low": 1.0, "mid": …, "high": …}, "unknown_tercile": "low" }
```
`fee_lamports = clamp(floor, estimate_µ_per_cu × cu_limit / 1e6 × premium[tercile], cap)`; `source = "flat"` or a
stale/absent estimate → the floor (today's behaviour, byte-identical). The estimate is `getPriorityFeeEstimate`
[doc, verify in the Helius docs before wiring]: `params: [{"accountKeys": ["6EF8rr…"], "options":
{"includeAllPriorityFeeLevels": true, "lookbackSlots": 150}}]` → per-level µlamports/CU. It is polled by a side task
every `landing.fee_estimate_poll_ms` (config, operational) into an `AtomicU64` pair (value, stamp) the decision thread
reads — no RPC on the hot path, no allocation. Program-level keys, not the coin's curve: a lane-C coin is 0–1 slots
old and has no fee history, and a per-trigger fetch (100+ ms) would miss the slot. Replay: the poll is recorded as a
kind-5 record like `getMultipleAccounts` (SPEC.md:234), so replay reads the same value; the meter gains an `RpcMethod`
variant (`streams/rpc.rs:70-135`) at its credit price [pending: `heliusKnowledge.getHeliusCreditsInfo`]. The intent
line (`runtime/lines.rs:71-104`) gains `fee_source`, `estimate_micro_per_cu`, `estimate_age_ms`,
`contention_tercile`, all `Option` with `skip_serializing_if`, so old lines still diff clean. `Budget` is produced per
copy so 3A's fee-diverse burst can vary it per relay target (`relay_targets`, `build.rs:129`) without another refactor.
Bidding less than today is not the goal: the study says the bid must rise with the crowd, and the CU/data cut is what
makes the same lamports rank higher.

### 1.4 Script: `bot/scripts/analysis/loaded_data_size.py`

Inputs: landed buy signatures (ours `3p5CcULoWQa9fskunuvdgQXPxAAktYw8aSyamEGWY4w9czVRyTPNbZN83jndruTYBy6kZrnB7UqVvQSa1qvCBu2V`,
plus one fresh pump buy on a Token-2022 coin and one on a legacy-Token coin). Key: `HELIUS_API_KEY` from `scorer/.env`
by regex, never printed (as `chain_examples.py:30`). Steps: `getTransaction(sig, maxSupportedTransactionVersion: 1)` →
static keys + `loadedAddresses`; `getMultipleAccounts(keys, base64, dataSlice {offset 0, length 0})` (one call) →
`owner`, `executable`, `space`; for every executable account owned by the upgradeable loader derive `programdata =
find_program_address([program_id], loader)` and fetch its `space`. Print the per-account table sorted by size, then
per token program: `plain = Σ bytes`, `simd186 = Σ (bytes + 64) + Σ (programdata + 64)`, `recommended = ceil((simd186
+ 10,240) / 262,144) × 262,144` and its cost `ceil(value / 32,768) × 8` CU; the other token program's total by swapping
`Tokenkeg…` ↔ `TokenzQd…` and the seeded 165/182. Also print OUR programdata length (the harness gap, §1.1). Caches
under `bot/out/analysis/loaded_data/` (never `research/`); 3–6 RPC calls per signature; writes `.json` + `.md`, which
the engine's `keys_written` cites with the harness lines.

### 1.5 Tests (names and what they assert)

- `templates/buy.rs`: `legacy_buy_carries_loaded_data_limit` — roles `[AdvanceNonce, CuLimit, CuPrice, LoadedDataLimit,
  Guard, CreateSeed, Init3, Buy, Tip]`, `index_of(Buy) == Some(7)`, `data_by_role[3] == [0x04] ‖ u32 LE`, wire 1,105 /
  1,172; update `legacy_buy_shape` (`:449-461`, pins `Some(6)` and `1_097`) and the 1,164 assert (`:557`);
  `v1_drops_all_three_budget_ixs` (roles `[AdvanceNonce, Guard, CreateSeed, Init3, Buy, Tip]`, Guard at 1);
  `buy_refuses_without_loaded_data_limit_on_both_envelopes` (replaces `v1_sets_loaded_data_limit`, `:464-474`).
- `templates/mod.rs`: `fee_rule_flat_equals_floor`, `fee_rule_clamps_to_floor_and_cap`, `fee_rule_ignores_a_stale_estimate`,
  `fee_rule_premium_by_tercile_and_unknown_is_low`; keep `budget_cu_price` (`:678-681`).
- `engine_json.rs`: extend `complete_json()` (`:633-656`) with the new keys; `loaded_data_limit_missing_marks_provisional`;
  `cu_limits_are_1_33_of_the_harness_measurement` (constants quoted from `cu.md`, allowed band 1.2–1.5×);
  `loads_the_real_file` (`:582`) must pass on the rewritten engine file.
- `classify.rs`: `guard_error_maps_by_role_after_the_index_shift` — a built buy's index 4 → `Role::Guard` → 211/212 arms.
- `runtime/tests.rs`: `buy_budget_comes_from_the_fee_rule` (inject an estimate, assert the copy's CuPrice data);
  `replay_reads_the_fee_estimate_from_the_record`; `intent_line_carries_fee_source_and_limit`.
- `bot/tests/templates_golden.rs` + `template_vectors.json`: re-dump with `dump_template_vectors` (SPEC §10.5) after
  the harness's own `build_buy` (`e2e.rs:1175`) emits the same instruction, else `sync.rs` diverges on every intent.
- `program/svm-tests/tests/e2e.rs`: `t_b1_loaded_data_limit_floor` — binary-search the smallest limit that lands, for
  legacy (route A) and v1, both token programs, guard accounts on/off; writes `e2e/T-B1/loaded_data_floor
  env=… token=… guard=… bytes=…` to `cu.md`; `t_b1_cu_by_token_program` writes `e2e/T-B1/cu token=… guard=… cu=…`.
  Both feed §1.2; the engine test above reads their numbers.

### 1.6 Risks

Shadow contract: unchanged (the deterministic key signs; nothing on chain). Replay: intents_* bytes and signatures
change for every run after this; the replay-clean test (SPEC.md:740) compares a run with its own replay and stays green,
but the 24 h archive's intents can no longer be diffed against the new binary — one BUILD_LOG line. Hot path: +1
`Instruction` (a 5-byte `Vec`) per copy and two atomic reads; the poller is a side task. The 900-line rule
(`bot/BUILD_LOG.md:67`): `buy.rs` 563, `mod.rs` 770, `engine_json.rs` 759 have room; `config.rs` 1,047, `decide.rs`
1,077, `runtime/mod.rs` 1,133, `runtime/live.rs` 1,435 are already over — new `src/fee_rule.rs` and
`src/streams/fee_estimate.rs`, nothing added to the four. Money rule: every value in the engine file; the bot keeps only
`PROV_*` substitutes that mark the build provisional. Helius Sender requires a tip and a priority fee on every
transaction (`relay.rs:21-23`); the floor must stay ≥ its minimum [pending: re-read before any live run].

## 2. 3E — the per-lead guard (the price floor; the on-chain `guard` 0x01 is unchanged)

**Today.** `templates/mod.rs:437-459` `price_buy_with_side(r0, trigger, side_sol_in, spendable, fees, bps)`: projects
the trigger, then `side_sol_in` on R1, then prices ours with `min_tokens_out` = quote − 300 bps, so "a fill behind the
trigger AND its side wallets — the study's position 1 — passes and only a larger crowd reverts". `side_sol_in` comes
from `runtime/mod.rs:881`: `if self.cfg.side_volume_from_registry { list.side_sol_lamports[lead].min(cap) } else { 0 }`,
loaded from `registry.csv` beside the list (`list.rs:159-171`), NOT from `bot_hints` (`list.rs:8-9`); the switch is a
CONFIG flag `landing.side_volume_from_registry` (`config.rs:456`, default `false`) with `side_volume_cap_sol` 5 — a
money rule in config, against CLAUDE.md §3.3. `IntentPlan` (`decide.rs:161-179`, built `:500-514`) has no contention field. What `bot_hints` carries
(`bot/data/follow_list.json` `bot_hints_definition`, `scorer/src/registry.rs:1008-1045`): `trigger`, `guard`,
`land_at_position`, `affiliated_buys_p50`, `expected_g_sol_p50` (non-affiliated SOL behind the reachable fill),
`side_wallets_p50`, `side_sol_p50`, `run_share`, `first_gap_p50` (index distance to the first non-affiliated buy),
`edge_by_size`, `deadline_slots`, `size_hint_sol`, `rug_rate`, `exit{…}`. **No contention measure exists** (`grep
rivals scorer/src`: none). The study's tercile is "share of the lead's hot triggers with ≥ 2 non-affiliated rivals in
the trigger slot, target removed" (`heldout_arrival_sight.py:155`), first-half ranges low 0–0.62, mid 0.62–0.80, high
0.80–1.00 (`RESULT_heldout_arrival_sight.md:11-13`); P2 = "admit one stranger" = fill position ≤ 2
(`arrival_by_tercile.py:59-63`).

**After [design].** Engine block, OFF by default:
```
"guard_rule": { "enabled": false, "side_reference": "registry" | "hints", "side_cap_sol": 5.0,
  "admit_strangers": {"low": 0, "mid": 0, "high": 1}, "stranger_sol_source": "expected_g_sol_p50", "stranger_cap_sol": …,
  "tercile_bounds": {"mid_min": 0.62, "high_min": 0.80} }
```
Rule: `side_sol` as today; then, when the lead's tercile allows `n` strangers, project `n × min(stranger_sol, cap)` on
R1s before the quote (one more `project_exact_sol_in` step, as a `strangers_sol_in: u64` argument on
`price_buy_with_side`; `0` is byte-identical to today). `enabled: false` → today's floor; the config flag migrates into
the engine (`side_volume_from_registry`, `side_volume_cap_sol` deleted from `config.rs:452-459`, `runtime/mod.rs:110-112`,
`main.rs:279,1294`). Contention hint: the scorer must emit
`bot_hints.contention_share` (the 21e measure) and `contention_tercile` recomputed over its list each round, with
`tercile_bounds` as the engine's fallback when only the share is present — a `scorer/` change in `registry.rs
bot_hints()` (its own repo, pushed only when the user asks; NOT in this implementer's scope, a named dependency). Bot
side: `RawEntry` (`list.rs:48-66`) gains `#[serde(default)] bot_hints: Option<RawHints>` with the two fields;
`FollowEntry` (`:34-45`) gains `contention_share: Option<f64>`, `contention_tercile: Option<Tercile>`; `IntentPlan`
gains `contention: Option<Tercile>` (also read by §1.3's premium); absent → `unknown_tercile`, never a proxy from
`first_gap_p50`. The intent line records `side_sol_lamports` (exists), `strangers_sol_lamports`, `contention_tercile`.

**Gate — the archive replay, before the flag ever turns on.** Copy the needed archive slices to the box (CLAUDE §7),
run the bot's decision replay (`hft-replay-join`, SPEC §10.4) with `enabled: true` and compare, per tercile and gap X,
fill share and EV per send with `RESULT_arrival_by_tercile.md` P2 rows (high: 0.94 / +0.1379 at X=5, 0.59 / +0.0505
at X=64) within one SE, and no change on low/mid where `admit_strangers = 0`. Pass → the engine owner sets `enabled`
and logs decision 75; fail → the stranger-size source is wrong (the study used the actual second buyer's size), and
the rule stays off.

**Tests.** `mod.rs`: `one_stranger_is_admitted_only_where_the_rule_says` (high: a fill behind side + one stranger of
`stranger_sol` clears the floor, behind two reverts; low: today's floor), `strangers_zero_is_price_buy_with_side`
(byte-equal), keep `price_buy_with_side_admits_the_side_wallets_and_not_a_larger_crowd` (`:725-741`). `list.rs`:
`bot_hints_contention_parsed_and_absent_is_none`, `list_without_bot_hints_still_loads` (the archive's list).
`decide.rs`: `intent_plan_carries_the_lead_tercile`. `runtime/tests.rs`: `guard_rule_off_builds_todays_bytes`
(same `unsigned_hash` with the block absent, `enabled: false`, and the old config flag), `guard_rule_on_widens_only_high`.

**Risks.** Shadow: fine, paper arms unchanged. Replay: decision lines gain `Option` fields (skip when `None`); the
archive's list has no `bot_hints.contention_*`, so replay of old recordings runs at `unknown_tercile`. Hot path: two
u64 projections, no allocation. Files: `mod.rs` +≈40 fine; `decide.rs` is over 900 — parse in `list.rs` (432), rule in
`src/guard_rule.rs`. Money: thresholds and counts only in the engine; hints are inputs.

## 3. 3F — program parity: what the comparison must cover (a document, no program change; the cold key is the user's)

Write `program/PARITY_2026-09-30.md`, one row per item, verdict `same / differs / out of scope`, with the evidence line:
1. **Opcode set and lengths.** His 19 accepted, 7 used (`target_system.json:294-378`): `0x0e BuyCurveSolExactIn` 25 B,
   `0x1c BuyCurveSolAfterTriggerWallet` ≥ 35 B, `0x07 SellCurveSol` 17 B, `0x09 SellAmm` 9 B, `0x1e`/`0x1f` USDC v2,
   `0x22` AMM guarded buy (broken, 0 successes, `:705`); exact-length rule on 07/09/0e, trailers on 1c/1e/1f/22 (`:380`).
   Ours: `0x01 guard`, `0x02 sell_keep`, `0x03 sell_keep_amm`, all exactly 17 B (`SPEC_CORE.md` §1–§2). Out of scope by
   CLAUDE §4/§7 and SPEC_CORE §1: USDC/other quotes, 0x22, the 12 unused.
2. **The buy path.** His buy is a CPI inside his program (deadline + sol_in + min_tokens_out; 0x1c adds the wallet
   guard); ours is pump's top-level `buy_exact_sol_in` with `guard` before it (SPEC_CORE §1, §7.1). Compare CU (his 0x0e
   p50 72,624, limits 97,290/89,790 vs our 78,206, `SPEC_CORE.md:216,228`), instruction count, bytes, account count and
   WRITE LOCKS (300 cost each [doc]; ours 10: fee_recipient, bonding_curve, associated_bonding_curve, seeded, hot,
   creator_vault, uva, buyback_fee_recipient, nonce, tip; `buy.rs:312-332`). A difference here is a template lever.
3. **Guard semantics.** His 0x1c: `accounts[19].lamports < X` (the trigger wallet's balance dropped = its buy landed)
   else `Custom(2801)` (`target_system.json:598-611`); ours: tracked token balance ≥ `tracked_min` (G6/G9) + deadline
   (G2/G3), `Absent → 212`. His reads lamports and works before the token account exists; ours needs the account. His
   ~5% pre-execution presence shows as 2801 (decision 72(c)) — a note, no change.
4. **Deadline.** His 0 disables, `deadline = landing slot + 7/8`; ours never disables (`SPEC_CORE.md:85`), `trigger_slot
   + deadline_offset_slots` with the engine at **1** (`L1_guard.json:3122`, `decide.rs:507`) while `SPEC_CORE.md:249`
   says `+ 8` — a discrepancy the note resolves in words (the study measured the trigger slot; +8 is his), not a change.
5. **Sell paths.** 0x07 (17 B, "sell all but keep") vs our 0x02 (17 B); 0x09 (9 B) vs our 0x03 (17 B); CU his 58,345 /
   84,907 p50 vs ours 54,803–58,921 / 79,788 (`SPEC_CORE.md:204-205,215-216`); he panics on a closed account (5,089×),
   we return 214 (`SPEC_CORE.md:56`).
6. **ComputeBudget tail tag.** His 7-byte tail (signal id, lane, attempt, class; `docs/TARGET_WALLET.md:17-18`) is NOT
   copied — no plaintext signal tags (CLAUDE §3.4); our intent id lives in the record. Verdict: differs by design.
7. **Seeded token account and the nonce.** `AdvanceNonceAccount` → `CreateAccountWithSeed` → `InitializeAccount3` →
   buy → tip: byte-exact on his landed buy `3oQb8b6U…` (`SPEC_CORE.md:237`, `bot/facts/templates.md`). Same. (This
   answers the user's first question: the buy already uses his three instructions.)
8. **Envelope.** His 41,200 v0 / 4,509 v1 / 26 legacy (`TARGET_WALLET.md:169`); ours legacy, v0 refused (`mod.rs:321`).
   Whether his buys use a lookup table is [pending]; if so, a v0 buy with an ALT (`alt.rs` parses them) is a size lever to list.
9. **Error codes; invariants.** His 101 / 2801 / 3201 / 170 / 481 / 999 (`target_system.json:53,1162-1181`) vs our
   201–226 (`SPEC_CORE.md:60-78`), every arm in `classify.rs:177-202` on ours. Both programs: no state, no PDAs, no
   signer seeds (`target_system.json:293`; `SPEC_CORE.md:11`).
It ends with "changes that need the cold key": expected none — his speed is the transaction and the send path
(`NEXT_SESSION.md` 3F); items 2 and 8 are template-side.
