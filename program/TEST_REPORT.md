# TEST_REPORT — the test plan of SPEC_CORE §9

**2026-09-17.** Harness `program/svm-tests`: **Mollusk 0.15.1** (feature `inner-instructions`) for
one instruction at a time, **LiteSVM 0.16.0** (cargo feature `e2e`) for whole transactions. Every
case runs the **real mainnet binaries** (`pump.so`, `pamm.so`, `pfee.so`, `token.so` = p-token,
`token2022.so`, `ata.so`) against the **real dumped accounts** in `program/fixtures/`. Nothing here
moves real SOL; no deploy, no key, no network call.

```
cd program/svm-tests && CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
  nice -n 10 cargo test --jobs 1 --features e2e -- --test-threads=1
```

| binary | harness | tests | passed | failed |
|---|---|---|---|---|
| `tests/guard.rs` | Mollusk | 14 | 14 | 0 |
| `tests/sell_keep.rs` | Mollusk | 16 | 16 | 0 |
| `tests/sell_keep_amm.rs` | Mollusk | 17 | 17 | 0 |
| `tests/smoke.rs` (pre-existing) | Mollusk | 3 | 3 | 0 |
| `tests/e2e.rs` (§10 below) | **LiteSVM** | 9 | 9 | 0 |
| **total** | | **59** | **59** | **0** |

Across all 59 tests, **no case returned `ProgramFailedToComplete`** and none returned
`ComputationalBudgetExceeded` (`assert_no_panic` / `assert_code` check both on every case, and
`assert_code` is called on every failing case). **No program bug was found**; the program was not
modified and `program/src/` was not touched.

**One defect was found, and it is in the SPEC, not in the program**: pump rejects a
`min_tokens_out` of **0** on `buy_exact_sol_in` with `6020 BuyZeroAmount`, so §7.1 needs the builder
assert that §7.2 already has for `min_sol_out` — see §10.3.

## 0. Fixtures and slots

| fixture | what | slot |
|---|---|---|
| `curve_DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump.json` | open bonding curve, **Token-2022** mint (418 B, MetadataPointer + TokenMetadata, no transfer fee), vs/vt = 83,573,467,413 / 385,170,099,858,500, `bonding_curve_v2` absent, not cashback | 447,836,528 |
| `curve_26qm8f8znEwnr4ShayDj4JrXnT4H4BngwedJAWNdmYXJ.json` | open bonding curve, **legacy Token** mint, vs/vt = 52,410,933,889 / 614,184,831,223,386 | 447,836,528 |
| `curve_completed.json` | `ExY678iD…pump`, `complete = true`, reserves 0 | 447,836,528 |
| `amm_hb7QGttC8sXSQVAymn7aRdtbN3kdDwbQyihtHiipump.json` | migrated PumpSwap pool `8PLwf3wSu6uyxbZYxAA378MTGxSanMdCSjyLMFF4do6d`, 301-byte pool, base = the coin (Token-2022), quote = WSOL, reserves 170,545,117,929,552 / 97,423,976,442, not cashback | 447,836,530 |
| `misc.json` | the USDC and WSOL mints | 447,836,530 |

Test keys: `hot` = `[0xA0; 32]` (`Bp2HuBWd…`), `seeded` = `[0xB0; 32]`, `hot`'s WSOL account =
`[0xC0; 32]`. `seeded` is built exactly as §7.1 ix4/ix5 leave it — 182 bytes owned by TOKEN22
(`data[165] = 2`) or 165 bytes owned by TOKEN, rent-exempt at the live rate — and funded with a
balance the curve can actually pay for (5 × 10¹² base units against 22–53 SOL of real reserves).
The completed-curve list borrows the coin-independent accounts from the Token-2022 fixture and
derives the two per-coin PDAs (`creator_vault` = `G76wkDSj…` bump 254, `bonding_curve_v2` =
`Cm6ayB8V…`).

## 1. Compute units (Mollusk, exact; pinned in the tests)

| instruction | case | CU | pinned in |
|---|---|---|---|
| `guard` | `tracked_min = 0`, **no accounts** (the BUY hot path) | **175** | `guard.rs` `CU_MIN_ZERO_NO_ACCOUNTS` |
| `guard` | real Token-2022 token account, `min = amount` | **311** | `CU_REAL_TOKEN_ACCOUNT_T22` |
| `guard` | real legacy Token account, `min = amount` | **306** | `CU_REAL_TOKEN_ACCOUNT_LEGACY` |
| `sell_keep` | keep 0, Token-2022 coin, 16 accounts | **58,921** | `sell_keep.rs` `CU_SELL_KEEP_T22` |
| `sell_keep` | keep 0, legacy Token coin, 16 accounts | **54,803** | `CU_SELL_KEEP_LEGACY` |
| `sell_keep` | keep 0 with 28 accounts forwarded | 60,841 | recorded |
| `sell_keep` | completed curve (fails at pump's 6005) | 27,667 | recorded |
| `sell_keep_amm` | keep 0, 24 accounts | **79,788** | `sell_keep_amm.rs` `CU_SELL_KEEP_AMM` |
| `sell_keep_amm` | keep 0 with 28 accounts forwarded | 80,429 | recorded |

Against SPEC_CORE §6's expectations: `guard` predicted "< 1,000", measured **175 / 311** —
comfortably inside. `sell_keep` predicted 53,500–54,600 from his 0x07; measured **54,803** on a
legacy coin (+203 over the band) and **58,921** on Token-2022 (Token-2022's `TransferChecked` is the
difference). `sell_keep_amm` predicted "his 0x09's 84,907 ± our wrapper"; measured **79,788**, i.e.
5,119 **below** his p50 — his 0x09 carries the 26-account cashback shape and an unpriced floor, ours
is the 24-account list. **§6's CU-limit advice stands**: sell 100,000, migrated sell 150,000 are both
comfortable (1.33 × 79,788 = 106,118).

Raw rows: `svm-tests/results/cu.md`.

## 2. `guard` (0x01) — 14 tests, every case of §9 bullet 1

| case | expected | actual |
|---|---|---|
| empty data | 201 | 201 |
| 16 bytes, 18 bytes | 201 | 201 |
| opcode 0x00, 0x04 (17 bytes) | 202 | 202 |
| slot = D (deadline = current slot) | success | success |
| slot = D+1, D+1000 | 211 | 211 |
| deadline 0 (no "0 disables") | 211 | 211 |
| deadline S+1, S+64 | success | success |
| deadline S+65, `u64::MAX` | 216 | 216 |
| the same deadline S+64 evaluated at slot S−1 / S+65 | 216 / 211 | 216 / 211 |
| `tracked_min = 0`, **no accounts** | success, no CPI | success, `inner_instructions` empty, 175 CU |
| `tracked_min = 0` with junk accounts passed | success (ignored) | success |
| 0, 1, 2 accounts with `min = 1` | 203 | 203 |
| 3 accounts with `min = 1` | success | success |
| index 2 `Account::default()` | 212 | 212 |
| index 2 closed (lamports 0, data 0, owner System) | 212 | 212 |
| real token account, `min = amount`, `min = 1` | success | success (311 / 306 CU) |
| real token account, `min = amount + 1`, `min = u64::MAX` | 212 | 212 |
| valid account holding 0, `min = 1` | 212 | 212 |
| deadline passed **and** wallet not holding | 211 (deadline first) | 211 |
| index 2 system-owned 165- and 182-byte lookalike | 213 | 213 |
| index 2 pump-owned lookalike | 213 | 213 |
| index 2 = a plain wallet (the superseded H §3.1 order) | 213, never 212 | 213 |
| index 2 lamports 0 with 165 bytes of system-owned data | 213 | 213 |
| wrong mint in the data / wrong owner in the data / mint ↔ owner swapped | 213 | 213 |
| `data[108]` = 0, = 3 | 213 | 213 |
| 164 bytes; 355 bytes; Token-2022 182 B with `data[165] = 1`; legacy at 182 B | 213 | 213 |
| wrong mint at index 0; wrong wallet at index 1 | 213 | 213 |
| `data[108] = 2` (also with `min` above the balance) | 215 | 215 |
| Token-2022 at 165, 166, 170, 182 bytes | success | success |
| legacy Token at exactly 165 bytes | success | success |
| balance read at `data[64..72]`: 1, 2, `u64::MAX/2`, `u64::MAX` vs `min` and `min+1` | success / 212 | success / 212 |
| every account byte-identical after a success | unchanged | unchanged (lamports, data, owner) |

## 3. `sell_keep` (0x02) — 16 tests, both coins

Run against the real pump.fun ELF, the real 16-account live list (`sell_keep_metas`), our seeded
account at index 5 and `hot` at index 6.

| case | expected | actual |
|---|---|---|
| empty / 16 / 18 bytes / 1 byte | 201 | 201 |
| opcode 0x04 | 202 | 202 |
| 0, 5, 11, 12, 13 accounts | 203 | 203 |
| 14 accounts (pump's IDL minimum) | not 203; pump decides | **pump 6074 `InvalidBondingCurveV2`** (47,111 CU) |
| 15 accounts (buyback dropped) | pump's verdict recorded | **pump 6062 `BuybackFeeRecipientMissing`** (49,627 CU) |
| **28 accounts** (`MAX_FWD`) | the CPI runs, no stack fault | **success**, 60,841 CU |
| 29 and 32 accounts | 204 | 204 |
| index 11 = `PFEE` / `PAMM` / System | 221 | 221 |
| index 6 not a signer | 222 | 222 |
| 221 vs 222 vs 214 all triggerable at once | 221 first, then 222 | as ordered |
| index 5 absent / closed | 214 | 214 |
| index 5 a system account with lamports and no data | 213 | 213 |
| index 5 a system- or pump-owned lookalike | 213 | 213 |
| index 5 wrong mint / wrong owner / state 0 / state 3 | 213 | 213 |
| index 5 at 164 B, 355 B, 182 B with `AccountType = 1` | 213 | 213 |
| index 5 owned by the **other** token program than index 9 | 213 | 213 |
| index 9 = the other token program, or System, with a good account at 5 | 213 | 213 |
| `data[108] = 2` (also with keep above the balance) | 215 | 215 |
| keep = A, A+1, `u64::MAX`; balance 0 with keep 0 | 223, no CPI | 223, `inner_instructions` empty |
| keep = A − 1 | sells exactly 1 | TradeEvent `token_amount = 1` |
| **keep 0, min 0** | success | success; see §3.1 |
| keep = 1, 1,000, A/2, A−1 | post balance exactly `keep` | exact on both coins |
| `min = net(A)` | success | success |
| `min = net(A) + 1` | pump 6003 | **6003** |
| `min = gross` | (T-S8c) | **6003** — pump compares the **net** |
| `min = 0` | success | success (the program enforces no floor, by design) |
| completed curve | pump 6005 | **6005** (27,667 CU) |
| every account byte-identical after a 223 | unchanged | seeded, `hot` and the curve unchanged |

### 3.1 The keep-0 sale, to the unit

Asserted on **both** coins (values below are the Token-2022 coin at A = 5 × 10¹²):

- the CPI payload is exactly `33e685a4017f83ad ‖ sell_amount u64 LE ‖ min_sol_out u64 LE`
  (24 bytes) — found byte-for-byte among the inner instructions;
- pump's three inner CPIs all present: the fee program (`9aed8a5ca202a2bb`, 57 B),
  `TransferChecked` (`0c…`, 10 B), the event self-CPI (`e445a52e51cb9a1d bddb7fd34ee661ee`, 383 B);
- TradeEvent: `token_amount == A` **exactly**, `mint`, `user == hot`, `is_buy == false`;
- **gross = `floor(vs · t / (vt + t))` to the unit** = 1,070,987,595;
- `fee = ceil(gross · 95 bps)` = 10,174,383 and `creator_fee = ceil(gross · 30 bps)` = 3,212,963,
  both to the unit;
- post balance 0; owner and data length unchanged (no close inside the program);
- `hot` receives **exactly** `gross − fee − creator_fee` = 1,057,600,249;
- lamports conserved: the curve's outflow equals the sum of everyone else's inflow;
- the event's `fee` is **split evenly** between the normal fee recipient (index 1) and the buyback
  recipient (index 15): 5,087,192 + 5,087,191. Neither the split nor the buyback leg appears in the
  TradeEvent; the bot must not reconstruct the payout from the recipients.

**Tolerance on the study's formula.** `studylib.sell_sol(vs, vt, t) = vs − (vs·vt)/(vt+t)` returns
**1,070,987,596**, one lamport **above** pump's 1,070,987,595 (the same +1 on the legacy coin:
423,225,274 vs 423,225,273). The two differ by 0 or 1 by construction — studylib floors the product,
pump floors the difference. The test asserts pump's form exactly and `studylib − pump ≤ 1`.
**The bot must price `min_sol_out` with `floor(vs·t/(vt+t))`, not with studylib's form**, or one
copy in two is a lamport short before the allowance is even applied.

**T-S8c is settled**: `min_sol_output` is compared against the **net** payout (after both fees).
`min = net` passes, `min = net + 1` and `min = gross` both return 6003, on both coins.

## 4. `sell_keep_amm` (0x03) — 17 tests, T-M2

Run against the real PumpSwap ELF and the real migrated pool, 24-account live list.

| case | expected | actual |
|---|---|---|
| the fixture itself | base = the coin, quote = WSOL, 24 metas, pool ≥ 300 B, not cashback | all hold |
| empty / 16 / 18 bytes | 201 | 201 |
| opcode 0x04 | 202 | 202 |
| 0, 16, 17, 20 accounts | 203 | 203 |
| 21 accounts (the AMM IDL minimum) | not 203; the AMM decides | **AMM 6062 `InvalidPoolV2`** (59,690 CU) |
| **28 accounts** (`MAX_FWD`) | the CPI runs, no stack fault | **success**, 80,429 CU |
| 29 and 32 accounts | 204 | 204 |
| the **26-account cashback shape** `[…, uva_ata, uva, pool_v2, buyback, buyback_ata]` | forwards; the AMM's verdict recorded | forwarded (no 204, no panic); **AMM 6062** — the pool is not a cashback pool, so the AMM reads `uva_ata` where it wants `pool_v2` |
| index 16 = `PUMP` / `PFEE` / System | **224** | 224 |
| index 1 not a signer | 222 | 222 |
| **index 3 = WSOL** | **225**, before anything is read | 225, `inner_instructions` empty |
| index 3 = WSOL with 5/6 swapped and a funded 9 SOL WSOL account at 5 | **225** | 225 — the whole WSOL balance is never reachable |
| **index 4 = USDC**, our coin at 3, our coin's account at 5 | **226** | 226, no CPI |
| index 4 = the base mint itself / the system program | 226 | 226 |
| 224 vs 222 vs 225 vs 214 all triggerable at once | 224 → 222 → 225 | as ordered |
| index 5 absent / closed | 214 | 214 |
| index 5 system account, lookalike, wrong mint, wrong owner, state 0, state 3, 164 B, 355 B | 213 | 213 |
| index 5 owned by the other token program than index 11 | 213 | 213 |
| index 11 = the other token program or System | 213 | 213 |
| `data[108] = 2` (also with keep above the balance) | 215 | 215 |
| keep = B, B+1, `u64::MAX`; balance 0 | 223, no CPI | 223 |
| **keep 0, min 0** | success | success; see §4.1 |
| keep = 1, 1,000, B/2 | post balance exactly `keep`, pool takes B − keep | exact |
| `min_quote_out` = the observed net | success | success |
| `min_quote_out` = net + 1, `u64::MAX` | **6004** | 6004 |
| every account byte-identical after a 223 | unchanged | seeded, WSOL, pool, `hot` unchanged |

### 4.1 The keep-0 migrated sale

- the 24-byte payload is present verbatim; the AMM's own inner instructions follow (fee program
  `9aed8a5ca202a2bb`, five `TransferChecked`, the event self-CPI `e445a52e51cb9a1d`, 441 B);
- our base account is emptied (post balance 0) and keeps its owner;
- the pool's base reserve rises by exactly `B − keep`;
- the payout lands in `hot`'s **native** WSOL account: token balance **3,236,443,770** and lamports
  = `rent_exempt(165) + 3,236,443,770`, which is what §7.3's ix5 `CloseAccount` hands to `hot`.

Decoded from the five `TransferChecked` legs: base in 5,000,000,000,000; quote out **gross
3,269,201,299**, split 3,236,443,770 to us + 31,119,652 (95.19 bps) + 818,939 + 818,938
(2.505 bps each).

**A gap the bot must close before it prices a migrated sell** (Phase 2, SPEC.md §4.3): the
constant-product form with **zero** virtual quote reserves predicts 2,774,898,487 against the
observed gross of 3,269,201,299 — 15% low. The observed number implies `quote_reserve +
virtual_quote ≈ 114,778,465,513`, i.e. ~17.35 SOL of virtual quote the fixture dump does not decode
(`pool_state` in `amm_*.json` stops at `is_cashback_coin`). **`min_quote_out` cannot be priced from
the dumped fields as they stand.** Nothing in the program depends on this — `0x03` forwards the
floor verbatim — but the exit engine does.

## 5. A harness-fidelity fault found and fixed (not a program bug)

Mollusk's default `Rent` sysvar carries the **protocol default** (6,960 lamports per byte); live
mainnet on 2026-09-17 charges **5,080 per byte** (SPEC_CORE §10, confirmed by the fixtures: the
Token-2022 coin's curve holds its reserves plus exactly `(128 + 151) · 5,080 = 1,417,320`, the older
legacy coin's holds `(128 + 151) · 6,960 = 1,941,840`).

pump's `sell` tops the bonding curve back up to `Rent::minimum_balance(151)` **out of the seller's
lamports**. With Mollusk's default rate, every sale of a curve funded at today's rate inserted an
extra `System.Transfer(hot → bonding_curve)` of **524,520 lamports** (= 1,941,840 − 1,417,320),
constant across sale sizes from 1 GLP to 20 × 10¹² units, costing 1,945 CU and making `hot` receive
524,520 less than the TradeEvent's net. Measured, then removed by setting the live rate in
`mollusk_env::set_live_rent`; afterwards `hot` receives exactly the event's net at every size on both
coins (`sell_keep/*/payout_by_size` in `results/cu.md`, all `hot_to_curve_topup = 0`).

Two consequences worth carrying forward:

1. **Any SVM harness for this program must set the live rent rate**, or its payout numbers and its
   CU are wrong. The same applies to the LiteSVM stage.
2. It is real mainnet behaviour that a curve whose lamport cushion is below
   `Rent::minimum_balance(151)` charges the **seller** the shortfall. Today no such curve exists
   (the rate went down, not up); if the rate ever rises, every sell silently costs the difference.

## 6. Callee codes observed at our instruction index

| code | who | when |
|---|---|---|
| 6003 `TooLittleSolReceived` | pump | `min_sol_out` above the **net** payout |
| 6005 `BondingCurveComplete` | pump | a curve sell on a completed curve — the bot's trigger for §7.3 |
| 6062 `BuybackFeeRecipientMissing` | pump | the 15-account list (buyback dropped) |
| 6074 `InvalidBondingCurveV2` | pump | the 14-account IDL-minimum list |
| 6004 `ExceededSlippage` | PumpSwap | `min_quote_out` above the payout |
| 6062 `InvalidPoolV2` | PumpSwap | the 21-account IDL-minimum list, and the cashback shape on a non-cashback pool |
| 6053 `BuybackFeeRecipientNotAuthorized` | PumpSwap | **a dust sale** — see below |

**`6053` is not what its name suggests.** A one-unit and a 1,000-unit AMM sale were rejected with
6053 for **all eight** buyback recipients in the pool's own config; from 1,000,000 units upward all
eight are accepted. The recipient is not the variable — the sale size is (the buyback leg rounds to
zero). Recorded in `results/cu.md` as `sell_keep_amm/buyback_recipient_selection`. **For the bot:
a dust migrated sell fails with 6053, which the classifier must read as "amount too small", not as
"stop the lane"** — and `0x03` cannot prevent it, because the program has no fee schedule by design.

## 7. What could not be tested here, and why

- **A cashback coin, on either venue.** Both curve fixtures and the pool have
  `is_cashback_coin = 0`, so §9's "cashback fixture with / without our UVA → success / 6072" and the
  17-account curve list could not be run. What *was* proven is that the 26-account cashback **shape**
  forwards through `MAX_FWD` without a stack fault; the AMM then rejects it with 6062 because the
  pool is not a cashback pool. **A cashback fixture must be dumped before the bot sends a cashback
  coin down either lane.**
- **An inverted (`base_mint = WSOL`) pool and a USDC-quoted pool, as real fixtures.** 225 and 226 are
  proven by substituting the real WSOL and USDC mint accounts into the real pool's list, which is
  exactly where the program reads them — but no *real* inverted pool was dumped, so "what the AMM
  would do without our check" is argued, not executed. Dumping one is cheap and would close it.
- **A legacy-Token migrated pool.** Only a Token-2022-based pool was dumped, so `sell_keep_amm` has
  no legacy-coin CU number.
- ~~**Everything at transaction level**~~ — **done in §10** (LiteSVM, feature `e2e`): signatures,
  the durable-nonce lane, the compute-budget instructions and the fee identity, the v1 envelope, the
  top-level `CloseAccount`, `ATA.CreateIdempotent`, the tip transfer, T-B1 / T-S1 / T-M1 / T-M1b /
  T-M2. Mollusk models none of it (`svm_harness.md` §2). **`PAMM.extend_account` remains untested**:
  the only migrated-pool fixture is already 301 bytes.
- **`guard` off chain**: `Clock::get()` answers `UnsupportedSysvar` on the host, so every
  slot-dependent branch is Mollusk-only — already pinned by the program's own host test.
- **The pool's virtual quote reserves** (§4.1) — a fixture-dump gap, not a test gap.

## 8. Notes on the spec, not defects

1. **`classify` on "lamports 0 with 165 bytes"**: §9's host-test list says this is `Bad`. It is
   `Bad` when the owner is the **System** program (the case the tests run, → 213). The same bytes
   owned by a **token** program would classify `Ok`, because §2's table makes `Absent` require
   `lamports == 0 && data_len == 0` and nothing else rejects a zero-lamport account. That state is
   unreachable on chain — an account with 0 lamports is deleted at the end of its transaction — so
   this is a wording gap in §9, not a hole in the program.
2. **§6's `sell_keep` band (53,500–54,600)** was derived from his 0x07 on a legacy coin. It holds to
   within 203 CU there and is 4,300 low for Token-2022. Worth restating per token program.
3. **The live 16-account curve list is confirmed from the other side**: 14 accounts → 6074, 15 → 6062,
   16 → success. pump wants both remaining accounts.

## 9. Files

- `svm-tests/tests/guard.rs`, `tests/sell_keep.rs`, `tests/sell_keep_amm.rs` — the cases.
- `svm-tests/src/mollusk_env.rs` — `mollusk()` / `mollusk_guard()` (live rent set here), `CurveEnv`,
  `CompletedCurve`, `AmmEnv`, the assertion helpers (`assert_code`, `assert_no_panic`, `pin_cu`),
  the account builders and `inner_detail`.
- `svm-tests/src/lib.rs` — fixtures, the 16- and 24-account lists, `curve_sell_gross`, `curve_net`,
  the TradeEvent decoder, `record`.
- `svm-tests/results/cu.md` — every measurement, written as it was produced.

---

# 10. LiteSVM end-to-end — the §7 transaction contracts

**2026-09-17, `svm-tests/tests/e2e.rs` (cargo feature `e2e`), 9 tests, 9 passed, 0 failed.** Run log
`svm-tests/results/e2e.log`; every measurement appended to `svm-tests/results/cu.md` as it was
produced (rows prefixed `e2e/`). Each case is a **whole signed transaction** executed by LiteSVM
0.16.0 against the same real mainnet ELFs and dumped accounts as the Mollusk suite, with
`with_default_programs()` deliberately **not** used so that Token, Token-2022 and the ATA program are
our own mainnet dumps rather than LiteSVM's bundled copies.

Two harness facts had to be set before anything was believable:

- **The live rent**, exactly as `mollusk_env::set_live_rent` does it: mainnet charges **5,080
  lamports per byte**, both harnesses ship 6,960, and pump's `sell` tops the bonding curve back up to
  `Rent::minimum_balance(151)` *out of the seller*. `e2e.rs::set_live_rent` sets it and asserts
  `minimum_balance(0/165/182) = 650,240 / 1,488,440 / 1,574,800` before any case runs. LiteSVM's
  mainnet feature snapshot may still carry the pre-SIMD-0194 representation (threshold 2.0, half the
  per-byte rate), so the function writes whichever of the two forms yields the same minimum balance.
- **A deterministic throw-away hot key** (`[0xA0; 32]`) instead of `Keypair::new()`. With a random
  key the ATA program's bump search moved the migrated sell by ~1,500 CU between runs. With the fixed
  key the suite was run twice and **all 30 recorded rows were byte-identical**.

## 10.1 Case by case

| case | what it proves | result |
|---|---|---|
| **T-B1 BUY** (`t_b1_buy_then_t_s1_sell`) | §7.1 verbatim on the nonce lane, Token-2022 coin, `tracked_min = 0` (guard with no accounts), `min_tokens_out` = pump's exact fill | **pass** |
| **T-S1 SELL** (same test, on the position T-B1 opened) | §7.2 verbatim, keep 0 + top-level `CloseAccount`, `min_sol_out` = pump's net | **pass** |
| **T-B1 guard** (`t_b1_guard_aborts_the_whole_transaction`) | 211 (deadline passed, and deadline 0 is not a disable), 216 (slot + 65), 212 (`tracked_min` = A+1), 213 (the superseded account order), then the same template with a satisfied guard landing | **pass** |
| **T-B1 fill** (`t_b1_min_tokens_out_above_the_fill`) | `min_tokens_out` = quote + 1 → pump's `6042` at the buy's index, no account created | **pass** |
| **T-S1 twins** (`t_s1_twins`) | `min = net+1` → `6003`; `CloseAccount` with keep K → the sell reverts with it; keep K without the close → exactly K; a second copy after the winner → `214` | **pass** |
| **v1 envelope** (`t_b1_v1_envelope`) | the same BUY as a **v1** message: config-carried CU limit / priority fee / loaded-accounts limit, the index shift, and an unset loaded-accounts limit | **pass** |
| **T-M1** (`t_m1_migrated_sell`) | §7.3 through `0x03` with the WSOL ATA **absent**, both accounts closed, payout unwrapped; `6004` at our index; `214` for a late copy | **pass** |
| **T-M1 twin** (`t_m1_existing_wsol_ata_and_keep_k`) | the same template with the WSOL ATA **already present** (`CreateIdempotent` a no-op) and with keep K | **pass** |
| **T-M1b** (`t_m1b_program_free_twin`) | the same trade as a top-level `PumpSwap.sell` with an explicit amount, our program **absent** — same payout to the lamport | **pass** |
| **T-M2** (`t_m2_error_cases_at_transaction_level`) | `224` / `222` / `225` / `226` at transaction level, each at the instruction index the bot's error map expects; nothing survives a failing case | **pass** |

## 10.2 The instruction-index map, measured

This is what the bot's error classifier keys on. Every code below was observed at exactly this index.

| template | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|---|
| **BUY, legacy** (§7.1) | AdvanceNonce | SetCULimit | SetCUPrice | **guard** | CreateAccountWithSeed | InitializeAccount3 | **buy_exact_sol_in** | tip |
| **BUY, v1** | AdvanceNonce | **guard** | CreateAccountWithSeed | InitializeAccount3 | **buy_exact_sol_in** | tip | — | — |
| **SELL, curve** (§7.2) | SetCULimit | SetCUPrice | **sell_keep** | CloseAccount (keep 0) | tip | — | — | — |
| **MIGRATED SELL** (§7.3, pool ≥ 300 B) | SetCULimit | SetCUPrice | ATA.CreateIdempotent | **sell_keep_amm** | CloseAccount WSOL | CloseAccount seeded (keep 0) | tip | — |

Observed: `211` / `216` / `212` / `213` at BUY index 3 (index **1** in the v1 envelope); `6020` and
`6042` at BUY index 6; `6003` and `214` at SELL index 2; Token's `11 NonNativeHasBalance` at SELL
index 3; `224` / `222` / `225` / `226` / `6004` / `214` at MIGRATED-SELL index 3.

## 10.3 The one correction owed to the spec — `min_tokens_out` may never be 0

`buy_exact_sol_in` with `min_tokens_out = 0` fails with pump's **`6020 BuyZeroAmount`**
(`AnchorError … programs/pump/src/buy.rs:57 … Left: 0, Right: 0`), *before* the fee-program CPI, with
the `user_volume_accumulator` already created inside the same instruction and then rolled back. It is
not a size or a reserve problem: the identical transaction with `min_tokens_out = 1` lands.

SPEC_CORE §7.2 already carries "`min_sol_out` … is **never 0** (a builder assert)". §7.1 carries no
such assert for `min_tokens_out`, and the study's engine allowance could legitimately floor at 0 on a
tiny position. **§7.1 needs the same builder assert: `min_tokens_out ≥ 1`.** Asserted here as
`e2e/T-B1/min_tokens_out_zero → index=6 code=6020`. (pump is asymmetric: a sell with `min_sol_out = 0`
is accepted, as the Mollusk suite already recorded.)

## 10.4 Sizes — every template inside the 1,232-byte limit

| transaction | keys | instructions | **bytes** | §7's estimate |
|---|---|---|---|---|
| BUY, legacy, nonce lane, guard with no accounts | 23 | 8 | **1,097** | ≈ 1,100 ✓ |
| BUY, legacy, nonce lane, **3 guard accounts** | 26 | 8 | **1,164** | 1,164 ✓ (exact) |
| BUY, **v1** envelope (no ComputeBudget instructions) | 23 | 6 | **1,072** | — |
| SELL, curve, keep 0 + `CloseAccount` + tip | 19 | 5 | **790** | ≈ 790 ✓ |
| MIGRATED SELL through `0x03` (no `extend_account`) | 27 | 7 | **1,071** | ≈ 1,090 ✓ |
| MIGRATED SELL, program-free twin (top-level `PAMM.sell`) | 26 | 7 | **1,046** | — |

Nothing is near the limit; the 26-account cashback list (two more keys, ≈ +64 bytes) would still fit.

## 10.5 Compute units per whole transaction

Measured against the §6 limits actually requested (BUY / SELL 100,000, MIGRATED SELL 150,000).
Reproducible exactly (two runs, identical).

| transaction | CU consumed | limit requested | headroom |
|---|---|---|---|
| BUY, legacy, guard with no accounts | **78,206** | 100,000 | 22% |
| BUY, legacy, guard with 3 accounts | **78,342** | 100,000 | 22% |
| BUY, **v1** | **77,906** | 100,000 (in the config) | 22% |
| BUY that fails at the guard (211) | **624** | 100,000 | — |
| SELL, curve, keep 0 + `CloseAccount` | **60,774** | 100,000 | 39% |
| SELL, curve, keep K, no close | **59,371** | 100,000 | 41% |
| MIGRATED SELL `0x03`, keep 0, **WSOL ATA absent** | **95,173** | 150,000 | 37% |
| MIGRATED SELL `0x03`, keep 0, **WSOL ATA present** | **86,099** | 150,000 | 43% |
| MIGRATED SELL `0x03`, keep K | **84,697** | 150,000 | 44% |
| MIGRATED SELL, program-free twin | **91,165** | 150,000 | 39% |

Readings for §6:

- The v1 envelope costs **300 CU less** than legacy — exactly the two ComputeBudget instructions at
  150 each, as §6 says.
- Creating the WSOL ATA costs **9,074 CU**, not the 20–27k §6 guessed; §6's migrated-sell band
  (90,000–115,000) holds, at its lower edge.
- The whole BUY is 78,206 against §6's expected 71,000–76,500 — 1,700 over the top of the band,
  because §6 did not price the `user_volume_accumulator` creation of a fresh hot key. The 100,000
  starting limit is still right; **1.33 × measured rounds to 105,000 for the buy, 81,000 for the curve
  sell and 127,000 for the migrated sell**, and the migrated sell's limit must be set from the
  ATA-absent figure, never from the cheaper ATA-present one.

## 10.6 The fee identity, and what a failure costs

`meta.fee == 5,000 × signers + ceil(cu_price × cu_limit / 1e6)` held on **every** transaction, landed
and failed: with `cu_price = 33,333` and limit 100,000 the fee is 8,334, with limit 150,000 it is
10,000. The BUY that failed at the guard consumed **624 CU and still paid 8,334** — the priority fee
is charged on the *limit*, never on consumption (DECISIONS #34, confirmed).

In the **v1** envelope the priority fee is an absolute lamport total, not a price × limit: a config
with `priority_fee = 3,334` produced `meta.fee = 5,000 + 3,334 = 8,334`.

## 10.7 Economics, to the unit

- **BUY.** pump's published IDL quote formula reproduces pump's own fill **exactly**: 0.5 SOL in at
  95 / 30 bps → `net_sol = 493,827,159`, fee 4,691,359, creator fee 1,481,482, **2,262,561,876,534
  tokens**, equal to the `TradeEvent`'s `token_amount` and to the seeded account's balance afterwards.
- **`hot`'s lamport delta on a buy** = `fee + sol_in + tip + rent(182) + rent(user_volume_accumulator)`
  = 8,334 + 500,000,000 + 1,100,000 + 1,574,800 + **1,346,200** = 504,029,334, asserted as an equality.
  The last term is a cost §7.1 does not mention: the **first** buy from a fresh hot key creates
  `PDA(pump, ["user_volume_accumulator", hot])`, 137 bytes = **1,346,200 lamports at the live rate**,
  paid by `hot` inside pump's instruction. It is a one-off per hot key, but the funding script must
  carry it.
- **SELL.** `hot` receives `net + rent(182) − fee − tip` exactly: 487,654,317 + 1,574,800 − 8,334 −
  1,000,000 = 488,220,783. The seeded account is **closed**, and the three pump CPIs are all present
  under our instruction (`9aed8a5ca202a2bb` fee program, `0c` TransferChecked, the TradeEvent
  self-CPI).
- **MIGRATED SELL.** Net quote on 5 × 10¹² base units = **3,236,443,770**; `hot`'s delta =
  `net + rent(182) − fee − tip` = 3,237,008,570, asserted. Both accounts closed. PumpSwap's own inner
  instructions present: the fee-program CPI, **four** `TransferChecked` legs and the event self-CPI.
- **T-M1b pays exactly the same**: `through_0x03 = 3,236,443,770 = program_free`. The exit of last
  resort costs nothing in payout, 25 bytes less, and 4,008 CU less.

## 10.8 The nonce lane — supported, with two facts to carry

LiteSVM **does** support durable nonce accounts; they are created here with the real System program
(`create_nonce_account`) and the durable nonce is read back from bytes 40..72 of the 80-byte account.

1. **A freshly initialised nonce cannot be used in the same "block".** `InitializeNonceAccount` stores
   `DurableNonce::from_blockhash(latest_blockhash)`, which is exactly the value the runtime computes
   as "the next durable nonce", and the nonce-advanceable check refuses it. The blockhash must move on
   first (`expire_blockhash` here; a new slot on mainnet). This is the same rule as mainnet's "two
   different transactions on one nonce cannot land in the same block" (`runtime_rules.md` §8) — the
   builder must never create a nonce and spend it in the same slot.
2. **Replay is free.** Re-sending the byte-identical landed BUY returns **`BlockhashNotFound`** (the
   blockhash/nonce check runs before the status cache) and `hot`'s balance is unchanged — the property
   §7.1 relies on for multicast: every copy after the winner is dropped at validation for nothing.

**Harness divergence from mainnet, stated as such:** after a nonce transaction whose *execution*
failed (the 211 guard case) the nonce was **not** advanced in LiteSVM (`advanced=false`), while
mainnet commits the advanced nonce and the fee (`runtime_rules.md` §8; SPEC_CORE §8). The fee charge
was reproduced here; the nonce advance was not. So SPEC_CORE §8's "the nonce advanced ⇒ every other
copy of the intent is dead. No re-issue" still rests on the runtime documentation, **not** on this
harness. Do not treat it as tested. (Each guard case in `t_b1_guard_aborts_the_whole_transaction`
therefore gets its own fresh nonce, so no case depends on that behaviour.)

## 10.9 The v1 envelope — executed, not simulated

`enable_tx_v1` is activated at its real mainnet slot (447,054,464; feature account
`txv1aq4pp281K9um3tnPgkfX8UqtFT6wcVW3hNezGLL`), the message is built with
`v1::Message::try_compile_with_config` and wrapped in `VersionedMessage::V1`, and LiteSVM executes it
end to end: the same BUY fills identically, 1,072 bytes, 77,906 CU.

- The two ComputeBudget instructions are gone, so **the guard moves from index 3 to index 1** and the
  buy from 6 to 4 — asserted by re-running the 211 case in the v1 envelope.
- **An unset `loaded_accounts_data_size_limit` is zero, not "unlimited"**: the same transaction with
  `TransactionConfig::empty().with_compute_unit_limit(…).with_priority_fee(…)` and no loaded-accounts
  limit fails with **`MaxLoadedAccountsDataSizeExceeded`**. SPEC_CORE §7's warning is confirmed; the
  v1 builder must always set it (64 MiB here).

## 10.10 What the end-to-end stage could NOT test

- **`PAMM.extend_account`** (§7.3 ix2). The only migrated-pool fixture (`8PLwf3wS…`) is already 301
  bytes, at or above `POOL_ACCOUNT_NEW_SIZE`, so neither the instruction nor the index shift it
  causes was exercised. **A pool under 300 bytes must be dumped before the bot builds that form.**
- **A legacy-Token curve coin at transaction level.** Only the Token-2022 coin was run end to end
  (the Mollusk suite covers both at instruction level), so there is no whole-transaction CU or byte
  figure for a 165-byte seeded account. The size would be identical; the CU would be ~4,100 lower on
  the sell, by the Mollusk delta.
- **A cashback coin, a real inverted pool, a real USDC-quoted pool, a legacy-Token migrated pool** —
  the same four fixture gaps §7 already lists.
- **Mainnet's nonce-advance-on-execution-failure** — §10.8.
- **The same-slot landing test** (C2 criterion 3). It needs real SOL and the user's approval and no
  local SVM can answer it.
- **`min_tokens_out` / `min_sol_out` pricing from projected reserves** (SPEC.md §4.1, §4.2) is Phase 2;
  here the exact fill was read from pump itself with `simulate_transaction`, which is not what the bot
  will be able to do in the trigger's own slot.
