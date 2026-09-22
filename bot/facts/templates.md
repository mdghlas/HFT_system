# bot/facts/templates.md — the transaction templates and the error classifier, as code facts

Written 2026-09-19 for Phase 2 (`bot/PHASE2_PLAN.md`). Every claim carries its source and a tag: **[measured]** = code or
data in this tree (test results, fixtures, decoded accounts), **[doc]** = a document in this tree, **[open]** = not
established. The binding program spec is `program/SPEC_CORE.md`; where `program/SPEC.md` differs on the program, SPEC_CORE wins
(`program/SPEC_CORE.md:3`). The harness that already builds and lands every template is `program/svm-tests/tests/e2e.rs`
(9 whole-transaction tests, all green: `program/svm-tests/results/full_suite_summary.log:4-6`).

Names: `hot` = the bot's fee-payer / signer key; `seeded` = the per-intent token account from `CreateAccountWithSeed`;
`OUR` = the executor program (`program/SPEC_CORE.md:7`).

## 1. Constants the builder embeds

| name | value | source |
|---|---|---|
| `PUMP` | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | `program/svm-tests/src/lib.rs:18` [measured] |
| `PAMM` (PumpSwap) | `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` | `lib.rs:19` |
| `PFEE` (fee program) | `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | `lib.rs:20` |
| `TOKEN` / `TOKEN22` / `ATA_PROGRAM` / `WSOL` / `SYSTEM` | `Tokenkeg…` / `TokenzQd…` / `ATokenGP…` / `So1111…112` / `1111…` | `lib.rs:21-25` |
| opcodes | `0x01 guard`, `0x02 sell_keep`, `0x03 sell_keep_amm`; **every one takes exactly 17 bytes** `op ‖ u64 LE ‖ u64 LE` | `lib.rs:66-68,95-101`; `program/SPEC_CORE.md:27` |
| `SELL_DISC` (curve `sell` **and** AMM `sell`) | `33e685a4017f83ad` | `e2e.rs:63`; `program/SPEC_CORE.md:42` |
| `BUY_EXACT_SOL_IN_DISC` | `38fc74089edfcd5f` | `e2e.rs:64`; `program/facts/pump_wire.md:40` |
| `extend_account` (PAMM) | `ea66c2cb96483ee5` | `program/SPEC_CORE.md:237`; AMM IDL `[234,102,194,203,150,72,62,229]` |
| event self-CPI tag / `TradeEvent` disc | `e445a52e51cb9a1d` / `bddb7fd34ee661ee` | `lib.rs:364-365` |
| pump `global` / `event_authority` / `global_volume_accumulator` / `fee_config` | `4wTV1Ymi…` / `Ce6TQqeH…` / `Hq2wp8uJ…` / `8Wf5TiAh…` | `program/facts/pump_wire.md:162-166` [measured, PDA re-derived] |
| AMM `global_config` / `event_authority` / `fee_config` | `ADyA8hde…` / `GS4CU59F…` / `5PHirr8j…` | `program/SPEC_CORE.md:147,160,164` |
| MTU | 1,232 bytes per signed transaction | `e2e.rs:67` |
| rent | 5,080 lamports/byte at threshold 1.0: `(128 + space) × 5,080` → 165 B = 1,488,440; 182 B = 1,574,800; 0 B = 650,240; nonce 80 B = 1,056,640 — **read live, never a constant** | `lib.rs:281-286`; `program/SPEC_CORE.md:253,351` |
| fee identity | `meta.fee = 5,000 × signers + ceil(cu_price × cu_limit / 1e6)` | `e2e.rs:216-218` (11,277/11,277 of his) |
| CU limits to request | BUY **105,000**, curve SELL **81,000**, MIGRATED SELL **127,000** (= 1.33 × measured) | `program/SPEC_CORE.md:207-208` |
| tips | buy 1,100,000; sell 1,000,000; Jito sell 110,000 lamports (engine `landing.tips_lamports`) | `e2e.rs:45-46`; `program/SPEC.md:772-775` |

## 2. Envelopes and lanes

- **Legacy/v0 form** (Phase-2 default, `program/SPEC.md:416-417`): `LegacyMessage::new_with_blockhash(ixs, Some(&payer), &hash)` →
  `VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[payer])` (`e2e.rs:220-227`). The compute budget is two
  instructions: `SetComputeUnitLimit` = `02 ‖ u32 LE`, `SetComputeUnitPrice` = `03 ‖ u64 LE`, **no tail bytes** (`e2e.rs:307-313`;
  `program/SPEC.md:482`).
- **v1 form**: the two ComputeBudget instructions are dropped; `v1::TransactionConfig::empty().with_compute_unit_limit(u32)
  .with_priority_fee(absolute lamports).with_loaded_accounts_data_size_limit(bytes)` goes into
  `v1::Message::try_compile_with_config(&payer, ixs, hash, config)` (`e2e.rs:229-238,1092-1095`). Every index after the
  dropped pair shifts by two (`e2e.rs:1083-1086`). **Unset `loaded_accounts_data_size_limit` = 0 → `MaxLoadedAccountsDataSizeExceeded`**
  (`program/svm-tests/results/cu.md:115`). The harness used 64 MiB; the spec's rule is the sum of loaded account + programdata
  sizes + 10,240 headroom (`program/SPEC.md:485-488`) — pump's programdata alone is 10,485,715 B (`program/fixtures/MANIFEST.json:8`).
  v1 fee = 5,000 + the absolute priority fee (`e2e.rs:1119`; `cu.md:114`).
- **Nonce lane** (BUY only, mandatory): `recent_blockhash` = the durable nonce at bytes 40..72 of the 80-byte nonce account
  (`e2e.rs:491-497`); ix0 = `AdvanceNonceAccount` `[nonce (w), SysvarRecentB1ockHashes… (r), hot (s)]` data `04000000`
  (`e2e.rs:499-501`; `program/SPEC_CORE.md:242`). A second copy on the same nonce is dropped at **zero cost** with
  `BlockhashNotFound` (`cu.md:105`; `e2e.rs:769-781`). A freshly created nonce cannot be used until the blockhash moves on
  (`e2e.rs:481-484`): create nonces ahead of time (`program/SPEC_CORE.md:214-215`). A BUY on a blockhash is **forbidden** by the
  builder (`program/SPEC.md:430`).
- **Blockhash lane** (every sell, sweep): `svm.latest_blockhash()` (`e2e.rs:637`); expires in 150 slots by design (`program/SPEC.md:666-675`).
- Harness fidelity: LiteSVM did **not** advance the nonce on a failed execution (`cu.md:110` `advanced=false`), mainnet does
  (`program/SPEC_CORE.md:292`). A sync test cannot check that rule in LiteSVM [measured].

## 3. The templates

Each row of the "build-time index record" is what the classifier (§7) reads; the builder writes it per intent and never
hard-codes an index (`program/SPEC.md:421-424`).

### 3.1 BUY — one per intent, one nonce per intent, one copy per relay

| ix (legacy) | ix (v1) | program.instruction | accounts (flags) | data | source |
|---|---|---|---|---|---|
| 0 | 0 | System.AdvanceNonceAccount | `[nonce (w), SysvarRecentB1ockHashes (r), hot (s)]` | `04000000` | `e2e.rs:530` |
| 1 | — | ComputeBudget.SetComputeUnitLimit | `[]` | `02 ‖ u32 LE` | `e2e.rs:532` |
| 2 | — | ComputeBudget.SetComputeUnitPrice | `[]` | `03 ‖ u64 LE` | `e2e.rs:533` |
| 3 | 1 | OUR.guard | `[]` when `tracked_min == 0`; else `[mint (r), tracked_wallet (r), tracked_token_account (r)]` | `01 ‖ deadline_slot ‖ tracked_min` | `e2e.rs:316-322,535`; `program/SPEC_CORE.md:87` |
| 4 | 2 | System.CreateAccountWithSeed | `[hot (s,w), seeded (w)]` (two suffice when base == hot) | `03000000 ‖ hot[32] ‖ u64 LE 12 ‖ seed[12] ‖ u64 LE rent(space) ‖ u64 LE space ‖ token_program[32]` = 104 B | `e2e.rs:536-546`; `program/SPEC.md:452,508-511` |
| 5 | 3 | `<token_program>`.InitializeAccount3 | `[seeded (w), mint (r)]` | `12 ‖ hot[32]` (33 B) | `e2e.rs:325-342` |
| 6 | 4 | PUMP.buy_exact_sol_in | 18 accounts (table below) | `38fc74089edfcd5f ‖ u64 LE spendable_sol_in ‖ u64 LE min_tokens_out` = 24 B, **no `track_volume` byte** | `e2e.rs:416-426`; `program/facts/pump_wire.md:177-181,220` |
| 7 | 5 | System.Transfer (tip) | `[hot (s,w), tip_account (w)]` | `02000000 ‖ u64 LE` | `e2e.rs:558-562` |

`seeded` = `Pubkey::create_with_seed(&hot, seed, &token_program)` = `sha256(hot ‖ seed ‖ token_program)` (`e2e.rs:525`;
`program/SPEC.md:497`); seed = 12 ASCII chars, new per intent, identical in every copy of the intent, **never reused even after
the account is closed** (`program/SPEC.md:498-499,474-475`). `space`/`owner` = **182 / TOKEN22** for a Token-2022 mint, **165 / TOKEN**
for a legacy mint — the mint account's owner decides (`lib.rs:271-279`; `program/facts/pump_wire.md:156`).
`deadline_slot = trigger_slot + 8` (`e2e.rs:649`; `program/SPEC.md:490-492`); `tracked_min` = 1 for lane W, 0 for lane C
(`program/SPEC.md:796`); `tracked_token_account` = the tracked wallet's own `associated_user` (index 5 of its buy) (`program/SPEC.md:167`).

`buy_exact_sol_in` accounts, the live 18 (`e2e.rs:387-414`; flags confirmed on his landed buy `program/facts/spec_evidence.md:27-29`):

| # | account | flags | value / where it comes from |
|---|---|---|---|
| 0 | global | r | `4wTV1Ymi…` |
| 1 | fee_recipient | **w** | one of the 8 normal recipients — copy the trigger's; `Global.fee_recipient` @41 or `fee_recipients[7]` @162 (`program/facts/spec_evidence.md:231,235`); the harness uses #7 `G5UZAVbA…` (`e2e.rs:37`) |
| 2 | mint | r | the coin |
| 3 | bonding_curve | **w** | `PDA(PUMP, ["bonding-curve", mint])` |
| 4 | associated_bonding_curve | **w** | `ATA(bonding_curve, token_program, mint)` |
| 5 | associated_user | **w** | **`seeded` (ours)** |
| 6 | user | **s, w** | **`hot` (ours)** |
| 7 | system_program | r | `1111…` |
| 8 | token_program | r | the mint's owner (`TOKEN22`/`TOKEN`) |
| 9 | creator_vault | **w** | `PDA(PUMP, ["creator-vault", BondingCurve.creator])` (creator at curve bytes 49..81) |
| 10 | event_authority | r | `Ce6TQqeH…` |
| 11 | program | r | `PUMP` |
| 12 | global_volume_accumulator | r | `Hq2wp8uJ…` |
| 13 | user_volume_accumulator | **w** | **`PDA(PUMP, ["user_volume_accumulator", hot])` (ours — never the trigger's)** (`e2e.rs:526-527`; `program/SPEC.md:558`) |
| 14 | fee_config | r | `8Wf5TiAh…` = `PDA(PFEE, ["fee_config", PUMP])` |
| 15 | fee_program | r | `PFEE` |
| 16 | bonding_curve_v2 | r | `PDA(PUMP, ["bonding-curve-v2", mint])` — passed even when absent on chain (`program/facts/pump_wire.md:172`) |
| 17 | buyback_fee_recipient | **w** | one of the 8 buyback recipients (`Global.buyback_fee_recipients[8]` @741); harness uses #4 `5cjcW9w…` (`e2e.rs:38`) |

**Measured** (`cu.md:101-104,111-114`): size **1,097 B / 23 keys / 8 ix** without guard accounts, **1,164 B** with the three,
**1,072 B** v1; CU **78,206** (78,342 guarded; 77,906 v1; a guard abort consumes 624); `hot` pays exactly
`fee + sol_in + tip + rent(182) + user_volume_accumulator rent 1,346,200` on a fresh hot key (the UVA is created inside pump's
instruction — a one-off). The fill equals the IDL quote to the unit (`cu.md:100`).

### 3.2 SELL (curve) — one per exit decision, blockhash lane, sent blind

| ix | program.instruction | accounts | data | condition | source |
|---|---|---|---|---|---|
| 0 | ComputeBudget.SetComputeUnitLimit | `[]` | `02 ‖ u32` | always | `e2e.rs:621` |
| 1 | ComputeBudget.SetComputeUnitPrice | `[]` | `03 ‖ u64` | always | `e2e.rs:622` |
| 2 | OUR.sell_keep | 16 (17 cashback) = pump's `sell` list, nothing of ours in front | `02 ‖ tokens_to_keep ‖ min_sol_out` | always | `e2e.rs:623-627`; `lib.rs:407-440` |
| 3 | `<token_program>`.CloseAccount | `[seeded (w), hot (w), hot (s)]` | `09` | **only when `keep == 0`** | `e2e.rs:629-631,345-360` |
| 3/4 | System.Transfer (tip) | `[hot (s,w), tip (w)]` | `02000000 ‖ u64` | always | `e2e.rs:632-636` |

Nonce-lane form prepends `AdvanceNonce` (+1 on every index); v1 drops ix0–1 (−2) (`program/SPEC.md:431-434`).
Account list = `sell_keep_metas(global, fee_recipient, mint, bonding_curve, abc, seeded, hot, creator_vault, token_program,
event_authority, fee_config, bonding_curve_v2, buyback)` (`lib.rs:407-440`): built from the buy's list with **sell[8] = buy[9]
(creator_vault, w) and sell[9] = buy[8] (token_program)**, sell[12] = buy[14], sell[13] = buy[15], then `bonding_curve_v2` (r)
and `buyback_fee_recipient` (**w**); for a cashback coin (`BondingCurve` byte 82 = 1) insert **our** UVA (w) at 14 and shift bcv2 /
buyback to 15 / 16 (`program/SPEC_CORE.md:110-113,266`). Writable = {1, 3, 4, 5, 6, 8, uva, buyback}, signer = {6}
(`program/SPEC_CORE.md:115`). Index 9 must equal the mint's owner (`program/SPEC_CORE.md:125`).
`keep = 0` for flip / hold5 (`program/SPEC.md:644`); `min_sol_out` is NET of fees and **never 0** (`program/SPEC_CORE.md:106,267`).

**Measured** (`cu.md:106-109,128,127`): **790 B / 19 keys / 5 ix**; CU **60,774** (keep 0 + close), 59,371 keep K without close;
`hot` receives `net + rent(182) − fee − tip`; keep K **with** the close appended reverts the whole sell with
`InstructionError(3, Custom(11))` = `NonNativeHasBalance`. Mollusk: `sell_keep` alone 58,921 (T22) / 54,803 (legacy) (`cu.md:13,21`).

### 3.3 FALLBACK SELL (curve, program-free) — explicit amount

Same as §3.2 with ix2 = **top-level `PUMP.sell`**, same 16/17 accounts and flags, data `33e685a4017f83ad ‖ u64 LE amount ‖ u64 LE
min_sol_output` (24 B, `program/facts/pump_wire.md:119-122`); `[Close]` only when `amount == the whole confirmed balance`
(`program/SPEC.md:687-693`). `amount` = the book's **confirmed** balance (TradeEvent `token_amount` minus landed keep-N sales), else a
`getAccountInfo` read of `data[64..72]` — never a projection (a stale amount → pump `6023`, or dust that blocks the close)
(`program/SPEC.md:695-699`). Size 765 B computed, 18 keys (`program/SPEC.md:703`). **Not exercised by any harness test** — only the
AMM twin was (`e2e.rs:1487-1521`) [open].

### 3.4 MIGRATED SELL — through `0x03`, WSOL unwrapped in the same transaction

| ix (pool ≥ 300 B, as tested) | ix (pool < 300 B) | program.instruction | accounts | data | condition | source |
|---|---|---|---|---|---|---|
| 0 | 0 | CB limit | `[]` | `02 ‖ u32` | always | `e2e.rs:1276` |
| 1 | 1 | CB price | `[]` | `03 ‖ u64` | always | `e2e.rs:1277` |
| — | 2 | PAMM.extend_account | `[pool (w), hot (s,w), system (r), amm_event_authority (r), PAMM (r)]` | `ea66c2cb96483ee5` | **only if `pool.data_len < 300`** (re-read per build) | `program/SPEC_CORE.md:276-277` — **untested: no pool fixture < 300 B** (`program/SPEC_CORE.md:216-217`) |
| 2 | 3 | ATA.CreateIdempotent | `[hot (s,w), wsol_ata (w), hot (r), WSOL (r), system (r), TOKEN (r)]` | `01` | **always** (unconditional) | `e2e.rs:364-383,1278`; `program/SPEC_CORE.md:287` |
| 3 | 4 | OUR.sell_keep_amm | 24 (26 cashback) = PumpSwap's `sell` list | `03 ‖ tokens_to_keep ‖ min_quote_out` | always | `e2e.rs:1279-1283`; `lib.rs:468-497` |
| 4 | 5 | TOKEN.CloseAccount | `[wsol_ata (w), hot (w), hot (s)]` | `09` | always (unwrap) | `e2e.rs:1284` |
| 5 | 6 | `<base_token_program>`.CloseAccount | `[seeded (w), hot (w), hot (s)]` | `09` | **only when `keep == 0`** | `e2e.rs:1286-1288` |
| 5/6 | 6/7 | System.Transfer (tip) | | | always | `e2e.rs:1289-1293` |

`AmmAccounts::metas()` — the 24 (`lib.rs:468-497`; values `program/SPEC_CORE.md:143-174`): 0 pool (w) = canonical pool; 1 `hot` (w,s);
2 global_config; 3 base_mint = our coin; 4 quote_mint = WSOL; 5 user_base = **`seeded`** (w); 6 user_quote = `ATA(WSOL, hot, TOKEN)` (w);
7 `Pool.pool_base_token_account` (byte 139, w); 8 `Pool.pool_quote_token_account` (byte 171, w); 9 protocol_fee_recipient = one of
AMM `GlobalConfig.protocol_fee_recipients` @57 (**the live AMM list differs from the curve list by one key**, `program/facts/spec_evidence.md:219-224`);
10 its WSOL ATA (w); 11 base_token_program = the coin's owner; 12 TOKEN; 13 system; 14 ATA_PROGRAM; 15 amm event_authority; 16 `PAMM`;
17 coin_creator_vault_ata (w) = `ATA(WSOL, 18, TOKEN)`; 18 `PDA(PAMM, ["creator_vault", Pool.coin_creator])` (byte 211); 19 amm fee_config;
20 `PFEE`; then remaining: [cashback only: `ATA(WSOL, uva_amm, TOKEN)` (w), `uva_amm = PDA(PAMM, ["user_volume_accumulator", hot])` (w)],
`pool_v2 = PDA(PAMM, ["pool-v2", mint])` (r), buyback_fee_recipient (r), its WSOL ATA (**w**). The harness used protocol recipient #0 and
buyback #3 from the fixture (`e2e.rs:1250-1260`). **A sale of ≤ 1,000 base units fails `6053` with every buyback recipient; ≥ 1,000,000
units every recipient is accepted** (`cu.md:39-45`) [measured].

**Measured** (`cu.md:116-125`): **1,071 B / 27 keys / 7 ix**; CU **95,173** with the WSOL ATA absent, 86,099 present (same bytes, same
indices — `CreateIdempotent` is a no-op), 84,697 keep K; `hot` receives `net + rent(182) − fee − tip` (+ the ATA's rent when it
pre-existed). Program-free twin (top-level `PAMM.sell(B, min)`): 1,046 B, CU 91,165, **identical payout** 3,236,443,770.
A failed migrated sell rolls the idempotent ATA back (`e2e.rs:1425-1429`). `0x03` alone: 79,788 CU (`cu.md:48`).

### 3.5 RECLAIM and SWEEP (specified, not harness-tested [open])

- **RECLAIM** = one `AdvanceNonceAccount(nonce, authority = hot)`, fee payer `hot`, **`recent_blockhash = N`** (the intent's own nonce
  value); legacy envelope; 5,000 lamports, 150 CU (`program/SPEC.md:437,860-863`). It validates only while no copy of the intent has
  been included — that is what makes it a proof (§8).
- **SWEEP** = `[CB limit 50,000, <token_program>.CloseAccount [seeded (w), hot (w), hot (s)], tip]`, blockhash lane, for an empty
  token account the book did not close (`program/SPEC.md:438,895`; his `standalone_cleanup`).

## 4. Pricing — integer arithmetic, and the functions that already implement it

All in `u128`; `ceil_bps(a, bps) = (a × bps).div_ceil(10_000)` (`lib.rs:324-326`).

**`min_tokens_out` (BUY), three steps** (`program/SPEC.md:517-538`):
1. Reserves `R0 = (vs0, vt0)` = the curve's last processed `virtual_sol_reserves`, `virtual_token_reserves` (curve bytes 16 / 8).
   Project the trigger's own buy (pre-confirmation carries no event): for `buy_exact_sol_in(s)`: `tokens = buy_quote(s, vs0, vt0, 95, 30)`,
   `net = floor(s·10000/(10000+125))` → `R1 = (vs0 + net, vt0 − tokens)`; for legacy `buy(amount, max_sol_cost)`:
   `net = ceil(amount·vs0/(vt0−amount)) + 1` → `R1 = (vs0 + net, vt0 − amount)`.
2. Quote ours on `R1`: `buy_quote(spendable, vsr, vtr, protocol_bps, creator_bps)` (`e2e.rs:449-457`) = `net = spendable·10000/(10000+total)`;
   `fees = ceil_bps(net, p) + ceil_bps(net, c)`; if `net + fees > spendable` then `net −= (net + fees − spendable)`;
   `tokens = (net − 1)·vtr / (vsr + net − 1)` — **equals pump's fill to the unit** (`cu.md:100`: 2,262,561,876,534 both ways; 3/3 of his,
   `program/facts/spec_evidence.md:62-64`). Also `R2 = (vs1 + net_ours, vt1 − t_quote)` for the blind sell. Assert `t_quote < real_token_reserves`.
3. `min_tokens_out = floor(t_quote × (10,000 − landing.buy_slippage_bps) / 10,000)` — key absent from the engine JSON → **no real-SOL buy**
   (`program/SPEC.md:533-538,797`). **`min_tokens_out ≥ 1`**: 0 is pump `6020 BuyZeroAmount` (`cu.md:99`); quote + 1 is `6042` (`cu.md:113`).
   bps come from the last TradeEvent (`fee_basis_points` @169, `creator_fee_basis_points` @217, `lib.rs:389,391`) or, for a fresh
   curve, the `FeeConfig` tier — today one tier, 0 → (0, 95, 30) [measured on the fixture, `program/fixtures/curve_DVL2…json` `fee_config`].

**`min_sol_out` (curve SELL), four steps** (`program/SPEC.md:645-664`):
1. `t` = confirmed `token_amount` if the buy is confirmed, else `min_tokens_out` of the buy (payout is monotone in `t`).
2. Reserves: last processed reserves if confirmed, else `R2`.
3. `gross = curve_sell_gross(vs, vt, t) = vs·t / (vt + t)` (`lib.rs:318-320`; exact 3/3 and on every harness sale, `cu.md:23-32`);
   `net = curve_net(gross, fee_bps, creator_bps) = gross − ceil_bps(gross, 95) − ceil_bps(gross, 30)` (`lib.rs:329-331`).
   `studylib.sell_sol` is `+1` on inexact divisions — do not use it for a floor (`lib.rs:312-317`).
   **Cashback coin (`BondingCurve` @82 == 1): `net` also subtracts `ceil_bps(gross, cashback_bps)` (30 bps today, from the live config, never a
   constant)** — measured 2026-09-19 (W-B step 1a, `template_vectors.json` `sell_keep0_close_cashback`): pump compares `min_sol_output`
   against gross − fee − creator − cashback; 27,817,306 lands, 27,817,307 fails 6003. The cashback accrues in our `user_volume_accumulator`
   (84,509 lamports on that sale), it is not paid to `hot`; a fresh key also pays the UVA rent 1,346,200 inside the sale.
4. `min_sol_out = floor(net × (10,000 − a) / 10,000)`, `a = min(sell_slippage_bps + n6003 × widen_bps, cap_bps)` (`program/SPEC.md:933-935`);
   assert `0 < min_sol_out` and `a < 10,000`. pump compares against **net**: `min = net → ok`, `net + 1 → 6003`, `gross → 6003` (`cu.md:33-34`).

**AMM quote (MIGRATED SELL)** — `amm_quote_out(quote_reserve, virtual_quote_reserves, base_reserve, base_in)` =
`(quote_reserve + virtual_quote_reserves) × base_in / (base_reserve + base_in)` (`lib.rs:334-341`), reserves = the two pool token
accounts' `amount` @64. **`virtual_quote_reserves` is `Pool` bytes 245..261 as i128 LE** (AMM IDL `types[Pool]`,
`program/facts/spec_evidence.md:191-193`); the dump script stops at byte 244 (`program/fixtures/dump_fixtures.py:295-312`), which is why
`TEST_REPORT.md:221-226` could not price it. Decoded from the fixture pool in this session [measured, `program/fixtures/amm_hb7Q…json`]:
`virtual_quote_reserves = 17,584,506,061`, `Pool.creator_fee_bps` @261 = 0; then `quote_out = 3,275,752,805`; fees each `ceil_bps` on
`quote_out`: lp 20 + protocol 5 + creator 95 = **120 bps** → `3,275,752,805 − 6,551,506 − 31,119,652 − 1,637,877 = 3,236,443,770`
= the observed net **to the unit** (`cu.md:118`). The bps are the AMM `FeeConfig` (`5PHirr8j…`) tier for the pool's market cap
`(quote_reserve + virtual) × mint_supply / base_reserve` (= 663 SOL here): 25 tiers, `0 → (2, 93, 30)`, `420 SOL → (20, 5, 95)`,
`1,470 → (20, 5, 90)`, … `98,240 SOL → (20, 5, 5)`, field order (lp, protocol, creator) [measured, same fixture]. The protocol 5 bps is split
50/50 with the buyback recipient (`GlobalConfig.buyback_basis_points` @899 = 5,000): the observed legs 818,939 + 818,938 (`cu.md:46`).
Floor: `min_quote_out = floor(net × (10,000 − a) / 10,000)`; miss = `6004` at our index (`cu.md:126`; `e2e.rs:1419-1424`).
**Never hard-code the tier** — take the bps from the pool's last trade event / fee CPI (`program/SPEC.md:757-758`) or re-decode the
config; the tier changes with market cap.

## 5. Derived addresses

| what | seeds / rule | program | source |
|---|---|---|---|
| bonding_curve | `["bonding-curve", mint]` | PUMP | `program/facts/pump_wire.md:167` |
| associated_bonding_curve | `ATA` = `[bonding_curve, token_program, mint]` | ATA_PROGRAM | `pump_wire.md:168`; `dump_fixtures.py:143-146` |
| creator_vault | `["creator-vault", BondingCurve.creator (bytes 49..81)]` | PUMP | `pump_wire.md:169` |
| user_volume_accumulator (pump) | `["user_volume_accumulator", hot]` | PUMP | `e2e.rs:526-527` |
| bonding_curve_v2 | `["bonding-curve-v2", mint]` | PUMP | `pump_wire.md:170` |
| global / event_authority / global_volume_accumulator | `["global"]` / `["__event_authority"]` / `["global_volume_accumulator"]` | PUMP | `pump_wire.md:162-164` |
| fee_config (pump) / (AMM) | `["fee_config", PUMP]` / `["fee_config", PAMM]` | PFEE | `pump_wire.md:166`; `dump_fixtures.py:557` |
| canonical pool | `["pool", u16 LE 0, PDA(PUMP, ["pool-authority", mint]), mint, WSOL]` | PAMM | `dump_fixtures.py:489-499` |
| pool_v2 | `["pool-v2", mint]` | PAMM | `dump_fixtures.py:558` |
| AMM creator vault authority | `["creator_vault", Pool.coin_creator (bytes 211..243)]`; its ATA = `ATA(WSOL, it, TOKEN)` | PAMM | `dump_fixtures.py:545-547,560` |
| AMM global_config / event_authority / uva | `["global_config"]` / `["__event_authority"]` / `["user_volume_accumulator", hot]` | PAMM | `spec_evidence.md:178-185` |
| WSOL ATA of hot | `[hot, TOKEN, WSOL]` | ATA_PROGRAM | `e2e.rs:1184-1191` |
| seeded | `sha256(hot ‖ seed ‖ token_program)` (not a PDA) | — | `e2e.rs:525` |

## 6. Account layouts the builder reads

| account | bytes | source |
|---|---|---|
| `BondingCurve` (151 B, disc `17b7f83760d8ac60`) | `virtual_token_reserves` u64 @8, `virtual_sol_reserves` @16, `real_token_reserves` @24, `real_sol_reserves` @32, `token_total_supply` @40, **`complete` bool @48**, `creator` @49..81, **`is_mayhem_mode` @81, `is_cashback_coin` @82**, `quote_mint` @83..115 (zero key = SOL), `creator_fee_bps` @115, `is_holder_reward` @124 | `dump_fixtures.py:277-292`; `spec_evidence.md:118-121` |
| token account (165 legacy / 182 ours T22) | `mint` @0..32, `owner` @32..64, **`amount` u64 @64..72**, `delegate` COption @72..108, **`state` @108** (1 init, 2 frozen), `is_native` COption<u64> @109..121, T22 `AccountType` = 2 @165 | `program/facts/token_layout.md:34-43,108-111`; `lib.rs:259-269` |
| absent / closed account | lamports 0, data_len 0, owner System (both programs leave the same) | `token_layout.md:149-157` |
| pump `Global` (1,087 B) | `fee_recipient` @41; `initial_virtual_token_reserves` @73 = 1,073,000,000,000,000; `initial_virtual_sol_reserves` @81 = 30,000,000,000; `initial_real_token_reserves` @89 = 793,100,000,000,000; `token_total_supply` @97 = 1e15; `fee_recipients[7]` @162; `reserved_fee_recipient` @483 + `[7]` @516 (mayhem); `is_cashback_enabled` @740; `buyback_fee_recipients[8]` @741; `buyback_basis_points` @997 | `spec_evidence.md:230-242` [measured]; same values on `curve_DVL2…json` `global` |
| pump `FeeConfig` (4,097 B, disc `8f3492bbdb7b4c9b`) | `flat_fees` @41 (3 × u64 lp/protocol/creator); `fee_tiers` = u32 count @65 then each `u128 threshold ‖ 3 × u64`; then `stable_fee_tiers`, `exotic_flat_fees`. Today: one tier 0 → (0, 95, 30) | `spec_evidence.md:245-250` [measured on the fixture] |
| AMM `Pool` (301 B live, disc `f19a6d0411b16dbc`) | `base_mint` @43, `quote_mint` @75, `pool_base_token_account` @139, `pool_quote_token_account` @171, `coin_creator` @211, `is_mayhem_mode` @243, `is_cashback_coin` @244, **`virtual_quote_reserves` i128 @245**, `creator_fee_bps` @261 | `dump_fixtures.py:295-312`; `spec_evidence.md:191-193` |
| AMM `GlobalConfig` (949 B) | `lp_fee_basis_points` @40, `protocol_fee_basis_points` @48, `protocol_fee_recipients[8]` @57, `coin_creator_fee_basis_points` @313, `reserved_fee_recipients[7]` @418, `buyback_fee_recipients[8]` @643, `buyback_basis_points` @899 | `spec_evidence.md:214-224` |
| nonce account (80 B) | `01000000 ‖ 01000000 ‖ authority[32] ‖ durable_nonce @40..72 ‖ u64` | `e2e.rs:466-468,491-497`; `spec_evidence.md:307-309` |
| `TradeEvent` (inner self-CPI data) | `mint` @16, `sol_amount` @48, `token_amount` @56, `is_buy` @64, `user` @65, `virtual_sol_reserves` @105, `virtual_token_reserves` @113, `real_sol` @121, `real_token` @129, `fee_basis_points` @169, `fee` @177, `creator_fee_basis_points` @217, `creator_fee` @225; `net() = sol_amount − fee − creator_fee` | `lib.rs:367-399` |

Mints to refuse before building any BUY (extensions that break the close or the transfer): `TransferFeeConfig`, `TransferHook`,
`NonTransferable`, `DefaultAccountState(Frozen)`, `PermanentDelegate`, `CpiGuard` (`program/SPEC.md:569-573`).

## 7. The classifier — keyed on (template, instruction role, code), never on the code alone

The role → index map is the build-time record of §3 (e.g. BUY legacy nonce lane: guard 3, create 4, buy 6; v1: guard 1, buy 4;
MIGRATED SELL without `extend_account`: `sell_keep_amm` 3 — `e2e.rs:849-850,1015-1016,1122-1128,1264-1267`). Codes 201–226 are ours
(`program/src/error.rs:15-58`); pump's are 6000–6093, the AMM's 6000–6073 (`program/SPEC_CORE.md:58`). A CPI failure surfaces at
**our** index with the callee's code (`program/SPEC_CORE.md:79`). Sources: `program/SPEC_CORE.md:60-77,294-313`; `program/SPEC.md:824-838,907-918`.

| template · role | code | meaning | bot action |
|---|---|---|---|
| BUY · any | `err == null` | landed | **opened**; size = TradeEvent `token_amount` = seeded `data[64..72]` |
| BUY · (pre-execution) | `BlockhashNotFound` / dropped | nonce already used | not opened by this copy; the verdict belongs to the nonce account (§8) — cost 0 |
| BUY · guard | 211 | deadline passed | not opened; nonce advanced → **every copy of the intent is dead; no re-issue** |
| BUY · guard | 212 | tracked wallet not holding ≥ min | not opened; re-issue **at most once as a new intent** (new nonce, new seed) after their buy is confirmed and while `slot ≤ deadline − 2` |
| BUY · guard | 213 / 215 / 216 / 203 / 201 / 202 | template bug (215: frozen — drop) | not opened; **stop the buy lane, alarm** |
| BUY · create | `Custom(0)` `AccountAlreadyInUse` | two copies on different nonces, or a reused seed | **stop the buy lane, alarm, audit the intent's signatures** before reusing its nonce |
| BUY · init3 | `NotRentExempt` / `InvalidAccountData` | stale rent or an unfiltered mint | not opened; alarm |
| BUY · buy | 6042 | filled ahead of the projection | not opened; **no re-quote, no chase** |
| BUY · buy | 6020 / 6021 / 6040 / 6041 / 6005 / 6062 / 6074 / 6057 / 2006 / Anchor 2xxx-3xxx | budget / venue / list bug (6005: mark the coin migrated) | not opened; alarm |
| BUY · any | `ComputationalBudgetExceeded` | limit too low | raise `landing.cu_limit_buy` from measurement; alarm |
| SELL/FALLBACK/MIGRATED · any | `err == null` | landed | **closed** (keep 0) or reduced to keep; loop ends |
| SELL · (not included) | expired / `AlreadyProcessed` | — | next send of the loop; allowance does **not** widen |
| SELL · sell_keep | 6003 | floor above net | still open; **re-price with the next allowance, keep sending — never a stop** |
| MIGRATED · sell_keep_amm | 6004 | the AMM's 6003 | same |
| MIGRATED · sell_keep_amm (and the twin) | 6053 `BuybackFeeRecipientNotAuthorized` (AMM IDL `pump_amm_idl_sdk_1.20.0.json:5912-5914`) | ambiguous on its own: a sale of ≤ 1,000 base units returns it with EVERY recipient (`cu.md:39-45`, §3.4), and so does a buyback recipient the on-chain `GlobalConfig` no longer lists (the builder checks the cached list) | remainder (balance − keep) ≤ 1,000 → `Paused{Dust6053}`, written off; otherwise still open: refresh the AMM `GlobalConfig` from chain, re-pick the recipient, operator check (alarm 4) before the next send — never a write-off of a real position (`classify.rs` `AmmBuybackRejected` + `resolve_amm_buyback_rejected`; step-1b review) |
| SELL/MIGRATED · sell_keep(_amm) | 214 | our account absent | reconcile from the book: (a) a keep-0 sell of ours landed → closed, done; (b) buy not confirmed → §8 decides; (c) buy confirmed, no sell landed → read the account: balance > 0 → FALLBACK with that balance + alarm; absent → closed + alarm |
| SELL/MIGRATED · sell_keep(_amm) | 223 | balance ≤ keep | keep 0: the account is empty → SWEEP; alarm if the book did not predict it |
| SELL · sell_keep | 213 / 215 / 203 / 204 / 221 / 222 / 201 / 202 | persistent | still open; **every further send uses FALLBACK**, alarm level 4 (215 fails the fallback too: slow phase, keep alarming) |
| MIGRATED · sell_keep_amm | 204 / 213 / 221 / 222 / 224 | template bug | still open; stop the lane, alarm, no further send of any kind |
| MIGRATED · sell_keep_amm | **225 / 226** | inverted or non-WSOL-quoted pool | **stop the lane, alarm, NEVER re-send in any form** — the program-free twin has no pool check and would buy the token with our WSOL (`program/SPEC_CORE.md:308`) |
| SELL · sell_keep | 6005 | curve complete | still open on the AMM → switch to MIGRATED SELL |
| SELL · sell_keep | 6062 / 6074 / 6057 / 6072 / 6073 / 2006 | account list wrong | template bug; alarm; operator check before the fallback (same list); slow cadence meanwhile |
| SELL/MIGRATED · our ix | non-`Custom` `InstructionError` | program bug or CU | alarm; FALLBACK from the next send — for the AMM twin **only after** the bot's own canonical-pool assertion passed on a fresh pool read |
| SELL/MIGRATED · close | `IncorrectProgramId` / `NonNativeHasBalance` (`Custom(11)`) | wrong token program / non-empty | **the sell reverted with it**; next send without the close, alarm; SWEEP later |

**Fallback conditions** (`program/SPEC.md:938-942`): sends 1 and 2 use `sell_keep` (blind); from send 3 the FALLBACK whenever the amount is
confirmed, `sell_keep` while it is not; any persistent code moves the position to the FALLBACK regardless; 6005 moves it to the AMM template.
Cadence: one send per slot while nothing landed (fast); after `landing.sell_retry_max_attempts` one send per
`sell_retry_slow_interval_slots` (slow, no end) (`program/SPEC.md:943-950`). The loop ends only on a landed sell leaving `balance ≤ keep`,
a proven non-existent position, or the kill switch (`program/SPEC.md:951-957`).

Bot-side assertion before any MIGRATED SELL is built: derive the canonical pool from our mint, compare with the pool passed at index 0, and
assert `Pool.base_mint (byte 43) == our coin` and `Pool.quote_mint (byte 75) == WSOL` from the decoded pool; 55% of successful AMM trades
in the census were on inverted pools (`program/SPEC_CORE.md:195-198`).

## 8. Nonce close-out (RECLAIM) and the orphan sweep

`N` = the nonce value the intent's copies were signed against; `nonce_now` = bytes 40..72 of the nonce account (`program/SPEC.md:842-845`).
1. Trigger: the bot's slot clock passes `deadline_slot` with no landing recorded, or an early cancel (`program/SPEC.md:857-858`).
2. Read the nonce: `nonce_now ≠ N` → a copy was included → step 5 (`:859`).
3. Send RECLAIM (§3.5) with `recent_blockhash = N`: valid only while no copy was included, and it cannot share a block with a copy (`:860-863`).
4. Wait for the nonce account to change (LaserStream, or `getAccountInfo` per slot). Changed by RECLAIM → **no copy was ever included**:
   intent dead, nonce back to the pool, queued copies drop free. Changed by a copy → step 5. Nothing after `bot.reclaim_wait_slots` →
   re-send the same bytes (idempotent). While `nonce_now == N` the intent is neither dead nor opened (`:864-869`).
5. `getSignatureStatuses([all copy signatures], searchTransactionHistory: true)` (≤ 256 per call): exactly one has a status. `err == null` →
   opened: fill from `getTransaction(maxSupportedTransactionVersion: 1)` TradeEvent or `getAccountInfo(seeded).data[64..72]`, entry slot =
   the status's slot, start the exit loop; `err ≠ null` → dead. The nonce is already advanced and returns to the pool (`:870-876`).
6. A LaserStream gap or reconnect overlapping `[trigger_slot, deadline_slot + 1]` makes stream silence worthless: steps 2 and 5 run first (`:877-880`).

Position-book rule: opened **iff** a BUY copy is in a block with `err == null`; dead **iff** the nonce account proves it (`program/SPEC.md:966-975`).

Orphan sweep, at start-up and every `bot.orphan_sweep_interval_s` (default 60 s, bot config): `getTokenAccountsByOwner(hot, {programId})` for
both token programs, `jsonParsed`; known account → amount must equal the book; unknown with amount > 0 → book it retroactively (entry slot =
earliest `getSignaturesForAddress(seeded)`) and exit with the FALLBACK; unknown with amount 0 → SWEEP; reverse check: every book position's
seeded account must exist on chain (`program/SPEC.md:888-900`).

## 9. Builder asserts (refuse to sign, never a warning)

| assert | why | source |
|---|---|---|
| `min_tokens_out ≥ 1` on every BUY | 0 → pump 6020 at the buy | `cu.md:99`; `program/SPEC_CORE.md:211-212` |
| `min_sol_out > 0` and `min_quote_out > 0`; `a < 10,000` | the program forwards any floor; 0 is unpriced | `program/SPEC.md:657-660,935` |
| `deadline_slot > bot_slot` and `deadline_slot − bot_slot ≤ 64`; `deadline_slot = trigger_slot + 8` | on-chain twins 211 / 216; deadline 0 is not "disabled" | `program/SPEC.md:493-494`; `e2e.rs:887-901` |
| one nonce value and one seed per intent; every copy signed against that nonce; a seed never reused | a second nonce = a live double-fill; a reused seed collides with the closed address | `program/SPEC.md:472-475` |
| BUY `recent_blockhash` is a durable nonce (no blockhash lane) | a late copy can re-create the closed account and fill twice | `program/SPEC.md:430` |
| `t_quote < real_token_reserves` (fresh curve: `< initial_real_token_reserves − projected`) | pump caps the fill | `program/SPEC.md:531-532,608` |
| v1: `loaded_accounts_data_size_limit` set | unset = 0 → `MaxLoadedAccountsDataSizeExceeded` | `cu.md:115` |
| `space`/`owner`/`token_program` from the mint's owner; rent from the live sysvar | 1,489/1,489 and 6,629/6,629 of his | `program/facts/pump_wire.md:156`; `lib.rs:281-286` |
| MIGRATED: canonical pool == index 0, `Pool.base_mint == coin`, `Pool.quote_mint == WSOL`, `pool.data_len` re-read for `extend_account` | 225/226 exist as a backstop, not a plan | `program/SPEC_CORE.md:197,287` |
| FALLBACK amount = a confirmed balance, never a projection | 6023 or unclosable dust | `program/SPEC.md:695-699` |
| the complete engine key set present before any BUY (`buy_slippage_bps`, `sell_slippage_bps`, `_widen_bps`, `_cap_bps`, `sell_retry_*`, `deadline_offset_slots`, `tracked_min`, `cu_limit_*`) — keys pinned per position for its lifetime | fail-closed | `program/SPEC.md:787-803` |
| every transaction ≤ 1,232 B (legacy) | wire limit | `e2e.rs:67,708` |

## 10. Reusing the harness for the sync test, and what a fixture needs

**Run**: `cd program/svm-tests && CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 nice -n 10 cargo test --jobs 1 --features e2e -- --test-threads=1`
(`e2e.rs:12-13`); LiteSVM is behind the `e2e` feature (`program/svm-tests/Cargo.toml:21,38`); one compile at a time on this box.

**What exists to load, run and read** (all in `program/svm-tests`):
- `Fixture::load(file)` / `load_by_prefix("amm_")` → `{slot, json, roles: name → Pubkey, accounts: Pubkey → Account}`; `key(role)`,
  `account(role)` (absent → `Account::default()`), `str_field("token_program")`, `u64_at(&["curve_state","virtual_sol_reserves"])`
  (`src/lib.rs:145-218`). `decode_account` reads `{pubkey, owner, lamports, data_base64, executable, rent_epoch, absent}` (`src/lib.rs:228-248`).
- `svm_at(slot)`: LiteSVM with the **real** mainnet ELFs from `fixtures/elf/` (`pump.so`, `pamm.so`, `pfee.so`, `token.so`, `token2022.so`
  under the upgradeable loader, `ata.so` under BPFLoader2), `enable_tx_v1` active at slot 447,054,464, `warp_to_slot(slot)`, live rent set
  (`tests/e2e.rs:80-110`); `set_live_rent` (`:121-140`; Mollusk twin `src/mollusk_env.rs:75-79`); `seed_fixture(&mut svm, &f)` writes every
  non-absent account verbatim (`:144-151`). `curve_world()` / `amm_world(with_wsol_ata)` do all of this plus a funded deterministic `hot`
  (`[0xA0; 32]`) and a rent-funded tip account (`:577-604,1166-1235`).
- Builders: `build_buy(f, token_program, hot, nonce, deadline, tracked_min, guard_accounts, min_tokens_out, tip, with_compute_budget) → BuyTemplate{ixs, seeded, uva}`
  (`:512-565`), `sell_tx(svm, f, token_program, hot, seeded, tip, keep, min_sol_out, close)` (`:609-638`), `AmmWorld::migrated_sell(keep, min, metas)`,
  `migrated_probe(keep)`, `program_free_sell(amount, min)` (`:1268-1337`), `create_nonce` / `nonce_hash` (`:469-497`), `legacy_tx` / `v1_tx` (`:220-238`).
- Results: `svm.send_transaction(tx)` → `TransactionMetadata{compute_units_consumed, fee, inner_instructions}` or `FailedTransactionMetadata{err, meta}`;
  `svm.simulate_transaction(tx)` → `.meta` + `.post_accounts` (a quote without committing: `:664-672,1352-1357`); `trade_event(&meta)` (`:275-280`),
  `custom_at(&err) → (index, code)` (`:241-249`), `assert_no_panic` (`:262-273`), `token_balance_of` / `sim_token_balance` / `is_closed` / `balance`
  (`:173-205`), `tx_bytes` (`:208-212`), `expected_fee` (`:216-218`); `record(section, row)` appends to `results/cu.md` as it goes (`src/lib.rs:511-520`).
- **Caveat**: every helper in `e2e.rs` is a private `fn` inside a `#![cfg(feature = "e2e")]` test file; a sync test either lives in that file or the
  builders move into `src/lib.rs` first [measured].

**Fixture format** (`program/fixtures/dump_fixtures.py:17-20,425-435,577-590`): `{kind, slot, mint, token_program | base_token_program +
quote_token_program, curve_state | pool_state + pool_base_reserve + pool_quote_reserve, roles: {name: pubkey}, accounts: {name: record}}`; role
names are what `buy_metas` / `sell_metas` / `amm_keys` look up (`e2e.rs:395-412,1241-1260`): curve fixtures need `mint, bonding_curve,
associated_bonding_curve, bonding_curve_v2, creator_vault, global, event_authority, global_volume_accumulator, fee_config, fee_recipient_0..7,
buyback_fee_recipient_0..7`; AMM fixtures `pool, global_config, base_mint, quote_mint, pool_base/quote_token_account, amm_event_authority,
amm_fee_config, pool_v2, coin_creator_vault_authority/_ata, protocol_fee_recipient_i (+ _token_account_i), buyback_fee_recipient_i (+ _token_account_i)`;
`misc.json` carries the WSOL and USDC mints (`:608-619`). Existing fixtures: two open curves (T22 `DVL2…`, legacy `26qm…`) at slot 447,836,528,
a completed curve, one 301-byte WSOL pool at 447,836,530 (`MANIFEST.json:58-82,153-163`).

**What a fixture for an arbitrary slot needs** [measured]: the dump script fetches with `getMultipleAccounts(base64, confirmed)` and records
the **current** `context.slot` — it cannot fetch a past slot (`dump_fixtures.py:189-203`). A sync test that replays a shadow decision at slot S
therefore needs the account bytes **as of S** from the bot's own account cache / LaserStream frames (the recorder of `bot/PHASE2_PLAN.md`), written
in this same JSON shape: for a BUY the mint, curve, ABC, creator_vault, bcv2 (absent allowed), the coin-independent pump accounts, one fee and one
buyback recipient, and — for `tracked_min > 0` — the tracked wallet's token account; for a SELL the same plus our `seeded` (seeded via
`token_account(mint, hot, amount, token_program)`, `lib.rs:288-302`); for a MIGRATED SELL the pool and its two reserve accounts at S, the AMM config,
one protocol recipient + ATA from that config, creator vault authority + ATA, `pool_v2`, one buyback recipient + ATA, plus the WSOL mint. Expected
fill = the IDL quote on the cached reserves (`buy_quote`) and the sale's payout = `curve_net(curve_sell_gross(...))` / the AMM formula of §4,
compared to the unit against the harness TradeEvent. Rent must be set to the live rate of that day (`set_live_rent`).

## 11. Open items

- RECLAIM, SWEEP and the curve FALLBACK SELL are specified but have no harness test (§3.3, §3.5) [open].
- `PAMM.extend_account` (pool < 300 B) untested — dump such a pool before the bot builds that form (`program/SPEC_CORE.md:216-217`) [open].
- Cashback forms (17-account curve sell with our UVA; 26-account AMM sell): Mollusk saw the 26-account shape return `6062` on the non-cashback
  pool (`cu.md:38`); no cashback fixture exists [open].
- The engine keys of §9 (`landing.buy_slippage_bps` etc.) are absent from `FINAL_MATH_ENGINE.json` (`program/facts/spec_evidence.md:206-213`) [measured].
- Relay tip-account lists per relay (Helius Sender, Jito FRA) are not in this tree's code; the engine carries only the amounts (`program/SPEC.md:772-775`) [open].
