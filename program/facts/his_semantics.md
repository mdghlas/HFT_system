# His program's sell path and guard path, and what OUR program must do — facts (fact-finder HIS_SEMANTICS)

Written 2026-09-17. Every claim cites the file (with the JSON key or line range) or URL it was read from.
Tags: **[measured]** = read from a verified data file; **[decided]** = read from a design/decision document;
**[proposed]** = this note's own recommendation for the SPEC, marked so it is never mistaken for a fact.

Sources read (slices only):
- S1 `/home/mdghlas/HFT_system/research/docs/verified/target_system.json` (`_meta`, `program_ids`, `anchor_discriminators`,
  `custom_program_dispatch`, `custom_program_routes[0x07, 0x1c, 0x0e, 0x09, 0x1f]`, `direct_routes[0]`, `error_codes`,
  `compute_budget_tail`, `seeded_token_account`). Verified 2026-09-06 from SBF disassembly of `3hGf…` correlated
  against 29,881 router transactions (window 2026-09-01/02).
- S2 `/home/mdghlas/HFT_system/research/docs/target_live/CENSUS_RESULT.md` lines 10–35, 110–125, 190–260, 265–300, 318–415
  (11,277 transactions, 09-13 16:08 → 09-14 17:04 UTC).
- S3 `/home/mdghlas/HFT_system/docs/PROGRAM_AND_BOT_DESIGN.md` §2 (lines 41–87), §3 (88–110), §4 (111–147), §5 (148–217),
  §6 (218–248), §9 (325–390), §13 (479–532), §14 (533–end).
- S4 `/home/mdghlas/HFT_system/docs/DECISIONS.md` decisions 34–37 (lines 143–175).
- S5 `/home/mdghlas/HFT_system/program/facts/pump_wire.md` (`sell` IDL, discriminators, errors), S6 `program/facts/token_layout.md`
  §2, §5, §6, S7 `program/facts/pinocchio.md` §2.1, §4.1, §5, §6 (sibling fact files, cited where this note depends on them).
- S8 `https://solana.com/docs/core/transactions` and `https://solana.com/docs/core/transactions/transaction-structure`
  (account_keys array, index references, 1,232-byte limit).

---

## 1. His program: dispatch and the two paths we copy [measured, S1]

**Dispatch** (`custom_program_dispatch`): pinocchio-style entrypoint; `opcode = data[0]`; no state, no PDAs, no signer
seeds (all 15 `sol_invoke_signed_c` sites pass `signers_len = 0`). Unknown opcode → log `"unknown action"` then
`Custom(999)`. Length rule: 0x07/0x09/0x0e require the **exact** length (bincode: shorter ⇒ error, longer ⇒ "Not all
bytes read"); 0x1c/0x1e/0x1f/0x22 require a **minimum** and parse/ignore a trailer.

### 1.1 Sell path — opcode 0x07 `SellCurveSol` (`custom_program_routes[0x07]`)

Data, **exactly 17 bytes**:

| offset | len | type | field | proven meaning |
|---|---|---|---|---|
| 0 | 1 | u8 | opcode | `0x07` |
| 1 | 8 | u64 LE | `tokens_to_keep` | sell amount = `token_account.amount − tokens_to_keep`; 0 = sell everything. CPI amount == pre_balance − field in **6,974/6,974**; post balance == field in **4,792/4,792** non-closing cases |
| 9 | 8 | u64 LE | `min_sol_out` | forwarded **verbatim** as `pump.sell.min_sol_output` (6,974/6,974); **always 0** in the window; **NOT re-checked** by the program |

On-chain logic, in order (`onchain_logic`):
1. read `accounts[5].data` — **panics (`ProgramFailedToComplete`) if `data_len < 72`**, i.e. the account was closed by an earlier copy;
2. `if tokens_to_keep >= amount` → `Custom(170)` (nothing to sell / duplicate copy);
3. CPI `pump.sell(amount − keep, min_sol_out)` forwarding **ALL instruction accounts verbatim** (variable count);
4. return `Ok` immediately — **no post check, no CloseAccount inside**.

Account list as he sends it (`account_mappings`, `n_accounts` 17): 0 global, 1 fee_recipient, 2 mint, 3 bonding_curve,
4 associated_bonding_curve, **5 user_token_account**, **6 user**, 7 system_program, 8 creator_vault, 9 token_program,
10 event_authority, 11 pump_program, 12 fee_config, 13 fee_program, 14 user_volume_accumulator, 15 per_token_extra,
16 second_fee_recipient (`5cjcW9…`). Indices 0–13 are exactly pump's `sell` IDL account order (S5 `sell` table:
8 creator_vault, 9 token_program — the reverse of `buy`); 14–15 match the IDL doc "remaining_accounts:
[0] user_volume_accumulator, [1] bonding_curve_v2" (S5). The program reads only index 5.

Observed (`observed`): ok 6,974, fail 14,062 — `170` 8,903, `ProgramFailedToComplete` 5,089, `2006` (anchor
ConstraintSeeds on creator_vault) 40, `6005` (BondingCurveComplete) 30. **`cu_consumed_p50` = 58,345** (this includes
the pump.sell CPI). His CU limits on sells: **160,000** on multicast copies ("2.7× consumption"), **100,000** on the
nonce lane (`_meta.verifier_corrections[4]`; `tx_templates.sell`). Census (S2 lines 335–342) confirms 160,000 ×2,490
and 100,000 ×628 still in use on 09-13/14.

Sell transaction template (`_meta.tx_templates.sell`, `routes[0x07].tx_template`):
```
[AdvanceNonceAccount]                       ← optional (nonce lane)
SetComputeUnitLimit(160000 | 100000) + 5-byte tail (u32 trigger_id | u8 lane)
CUSTOM 0x07 / 0x09 / 0x1f
Token(-2022).CloseAccount(user_token_account → user)   ← ONLY when tokens_to_keep == 0 AND the position was opened on a
                                                          nonce-lane copy (2,300/2,309; 0/4,680 when keep > 0); other
                                                          entries get a standalone [SetComputeUnitLimit(50000) | CloseAccount | tip]
                                                          sweep 25–33 slots later (`_meta.tx_templates.standalone_cleanup`)
SystemTransfer tip
```
Sibling sell routes for comparison: 0x09 `SellAmm` (9 bytes: opcode + keep; CPI `AMM.sell(amount − keep, 0)`,
26 accounts, `cu_consumed_p50` 84,907); 0x1f `SellCurveUsdc` (17 bytes: opcode, keep, min_quote_out; checks
`accounts[14].data_len >= 165 else Custom(3102)` **before** reading — the only sell route where he length-checks;
CPI `pump.sell_v2`).

### 1.2 Guard path — opcode 0x1c `BuyCurveSolAfterTriggerWallet` (`custom_program_routes[0x1c]`)

Data, **≥ 35 bytes** (35 as sent):

| offset | len | type | field | proven meaning |
|---|---|---|---|---|
| 0 | 1 | u8 | opcode | `0x1c` |
| 1 | 8 | u64 LE | `deadline_slot` | landing slot +7/+8 in 5,278/5,505; expired ⇒ `Custom(101)` |
| 9 | 8 | u64 LE | `sol_in_lamports` | fee-exclusive SOL |
| 17 | 8 | u64 LE | `min_tokens_out` | **pre-CPI**: computed amount ≥ this else `Custom(481)` (2,098 cases) |
| 25 | 1 | u8 | `flag_a` | always 0; meaning unknown |
| 26 | 8 | u64 LE | `trigger_wallet_lamports_snapshot` (X) | exact **lamport** balance of `accounts[19]` observed by the bot; proceeds only if `accounts[19].lamports < X` else `Custom(2801)`; X == pre-balance exactly in 681/685 failures |
| 34 | 1 | u8 | `flag_b` | always 1 = no trailer; 0 ⇒ trailer parsed, parse failure ⇒ `Custom(2800)` |

On-chain logic, in order: deadline check (clock) → `mint.lamports != 0` else silent `Ok` (log "token not initialized",
tip still paid) → `accounts[19].lamports < X` else `Custom(2801)` → parse curve (`data[8..83]`, 75 bytes);
`amount = min(vtok − floor(vsol·vtok/(vsol+sol_in)) − 1, real_token_reserves)`; `amount ≥ min_tokens_out` else
`Custom(481)` → `max_sol_cost = sol_in + sol_in/50` → CPI `pump.buy` (accounts 0..17) → post balance check.
Accounts: 0..18 same as 0x0e (5 = seeded user token account, 6 = user, 11 = pump program, 18 = rent sysvar);
**19 = trigger wallet W** (`n_accounts` 20). Observed: ok **20**, fail 5,485 (`Custom(0)@CreateAccountWithSeed`
duplicate copy 2,820; `481` 2,098; `2801` 558; `101` 9). No `cu_consumed` figure is recorded for 0x1c; the
reference buy route 0x0e records `cu_consumed_p50` 75,876 (with the buy CPI and an InitializeAccount3 CPI inside).
His 0x1c CU limits: 150,000 / 300,000 / 159,580 / 400,000 / 500,000 (`routes[0x1c].tx_template`).

**His guard is a LAMPORT test on the tracked wallet, not a token-balance test** (S1 layout byte 26 + `error_codes.2801`
"accounts[19].lamports >= snapshot X (trigger buy not landed yet)"). S3 §4 (lines 113–120) states this correctly
("his lamport test") and derives our token-balance version from it. **`CLAUDE.md` §3.4 describes his 0x1c as
"aborts … if the tracked wallet's token balance is below the snapshot" — that wording is wrong about HIM; the source
file wins** (CLAUDE.md §0's own rule). Reported as a discrepancy in §8 below.

### 1.3 Error codes his program emits (`error_codes.custom_program`) [measured, S1]

| code | meaning | routes / count |
|---|---|---|
| 999 | unknown opcode (log "unknown action") | dispatch |
| 101 | deadline passed: `clock.slot > deadline_slot` (log `a: <deadline>-<slot>`); deadline 0 disables the check (`routes[0x0e].layout[1]`) | 0x0e/0x1c/0x22 |
| 170 | nothing to sell: `tokens_to_keep >= token balance` | 0x07 8,903 / 0x09 1,226 / 0x1f 24 |
| 481 | slippage: computed or received tokens < `min_tokens_out` | 0x1c 2,098 (pre-CPI), 0x0e 5 (post-CPI) |
| 2801 | 0x1c trigger-wallet guard: `accounts[19].lamports >= X` | 558 |
| 2800 | 0x1c trailer parse failure | — |
| 2701 | 0x1c data shorter than 26 bytes | — |
| 3102 | 0x1f: token account `data_len < 165` (already closed) | 23 |
| 3101 / 3001 / 3401 | data too short on 0x1f / 0x1e / 0x22 | — |
| `ProgramFailedToComplete` | **Rust panic** reading a token account with `data_len < 72` (closed by the winning copy) | 0x07 5,089 / 0x09 273 |
| `Ok_without_trade` | log "token not initialized" (mint has 0 lamports): returns SUCCESS, tip is paid | 16 × 0x0e |

Propagated from the CPI (`error_codes.propagated_from_cpi`): `6005` pump BondingCurveComplete (sell after migration,
30 × 0x07); `2006` anchor ConstraintSeeds on creator_vault (40 × 0x07); `IncorrectProgramId@CloseAccount` — losing
copies of the standalone close sweep after the winner closed the account (owner = System) [365].
Census addition (S2 lines 411–413): **`Custom(110)`** appears 812 times (0x07 545, 0x12 219, 0x09 31) and is
**not in the error table** — see open questions.

### 1.4 Keep semantics on the live census [measured, S2 lines 225–232, 389]

`post_balance == tokens_to_keep`: **2,647 / 2,647 exact**, including on the Meteora/CPMM venues. Sells are 69.3% of his
transactions (7,818 of 11,277); 0x07: 2,634 sent, 1,229 landed, 1,405 failed (line 197). Failed sell copies cost
~5,000 lamports each (line 300: `0x1f/0x07/0x0c` sell copies, n 3,621, mean fee ~5,000). Fee identity
`fee = 5000 × signers + ceil(cu_price × cu_limit / 1e6)` holds 11,277/11,277 (line 271–273).

---

## 2. Our final decision, as recorded [decided]

Decision 36 (S4 lines 161–169): **a two-instruction pinocchio program**: `guard` (deadline + optional tracked-wallet
hold check, **no CPI**, placed before a **top-level** `pump.buy_exact_sol_in` the bot builds) and `sell_keep` (reads our
balance at execution, CPI `pump.sell(balance − keep)`, accounts forwarded verbatim). Reasons: the next-slot sale must be
sent blind before our fill is confirmed (processed stream 100–400 ms on 317 ms slots); the user excludes a third-party
guard program (Lighthouse); 88% of successful pump trades are direct, so the buy stays top-level. Decision 34 (lines
143–149): the priority fee is charged on the CU **limit** whenever the transaction lands (5,802/5,802 failed buys), so
aborting early saves no fee. S3 §13 (lines 512–521) fixes the shape: pinocchio, `no_std`, `no_allocator!`, two
instructions, `CloseAccount` **top-level** after `sell_keep` when `keep == 0`; NOT in the program: the buy CPI, AMM
sells, USDC, tags, state. S3 §3 (lines 101–110): a migrated position is sold by a **top-level `PumpSwap.sell`** built
by the bot after `6005`.

This supersedes `docs/ARCHITECTURE.md` lines 72–77 (`buy_guarded { deadline_slot, sol_in, min_tokens_out,
tracked_balance_min }`) and `CLAUDE.md` §3.4's `buy_guarded` — both older; Decision 36 is the current one.

---

## 3. Requirements for OUR program (the SPEC's contract) [decided where cited; proposed where marked]

### 3.0 Global rules
- R0.1 **Never panic.** His panic on `data_len < 72` produced 5,089 `ProgramFailedToComplete` on 0x07 alone [S1]. Every
  slice/index is length-checked first and returns a `ProgramError::Custom(code)`; `nostd_panic_handler!()` stays as the
  last resort only (S7 §2.1). No `unwrap`, no unchecked indexing, no arithmetic that can overflow (`checked_sub` for
  `amount − keep`).
- R0.2 Opcode = `data[0]`; empty data → `BadDataLength`; unknown opcode → `UnknownOpcode` (his: 999 [S1 dispatch]).
- R0.3 **Exact** data lengths (his 0x07/0x0e rule [S1 `length_rule_note`]); no trailers, no flags, no tag bytes
  (`CLAUDE.md` §3.4 "no plaintext signal tags"; S3 §5(e)).
- R0.4 No state, no PDAs, no signer seeds — same as his (`signers_len = 0` at all 15 CPI sites [S1 dispatch]); the only
  CPI is `pump.sell` in `sell_keep`.
- R0.5 Custom error codes are non-zero `u32` (S7 §6: `Custom(0)` has the special wire value `1 << 32`). Codes below are
  **[proposed]** and must be fixed by the SPEC before the build; they are deliberately NOT his numbers (170/101/…) so
  that our metrics can never be confused with a decode of him.

### 3.1 `guard` — opcode `0x01` [proposed opcode], data **exactly 17 bytes**

| offset | len | type | field |
|---|---|---|---|
| 0 | 1 | u8 | opcode |
| 1 | 8 | u64 LE | `deadline_slot` (0 = disabled, his 0x0e convention [S1 `routes[0x0e].layout[1]`]) |
| 9 | 8 | u64 LE | `tracked_min` (0 = skip the hold check [S3 §13 line 514]) |

Accounts [S3 §13 lines 513–515: "Clock sysvar, tracked wallet's token account (read-only, may not exist yet)"]:

| # | account | signer | writable | ours / forwarded | note |
|---|---|---|---|---|---|
| 0 | tracked wallet's token account for this mint | no | no | ours | may not exist (lamports 0, data_len 0, owner System — S6 §5) |
| 1 | mint | no | no | ours | address only; already in the tx's `account_keys` because the buy references it, so it costs 1 index byte, not 32 (S8: one shared `account_keys` array, instructions reference by index) |
| 2 | tracked wallet | no | no | ours | address only; costs 32 bytes + 1 index if not otherwise in the tx |

The Clock sysvar account is **not** required: `Clock::get()` is a syscall that "does not require the sysvar account to be
passed" (S7 §5). [proposed] use the syscall and omit the account (saves 33 bytes on the wire); the SPEC may still allow
the account as an alternative. Accounts 1–2 exist only to make the "wrong mint / wrong owner" checks possible; the
bot takes account 0's address from the tracked wallet's own pump instruction (their `associated_user`, index 5 in
`buy_exact_sol_in`/`buy` [S1 `direct_routes[0].account_mappings`, S5]), so these checks guard against a bot-side
address mix-up, not against an adversary. [proposed] keep them: they cost ~33 bytes and a few CU.

Checks, in order, each with its error [proposed codes]:

| # | check | error | his analogue |
|---|---|---|---|
| G1 | `data.len() == 17` | `BadDataLength` (2) | bincode length error / 2701 |
| G2 | `deadline_slot != 0 && Clock::get()?.slot > deadline_slot` → abort | `DeadlinePassed` (10) | 101 (`clock.slot > deadline`) |
| G3 | if `tracked_min == 0`: done, return Ok | — | — |
| G4 | account 0: `data_len < 165` (never created, or closed: data_len 0 [S6 §5]) | `TrackedAccountMissing` (11) | 3102 (`data_len < 165`) |
| G5 | account 0 owner ∉ {Token, Token-2022} | `TrackedAccountBadOwner` (12) | none (he does not check) |
| G6 | account 0 `data[0..32] != mint.address` | `TrackedWrongMint` (13) | none |
| G7 | account 0 `data[32..64] != tracked_wallet.address` | `TrackedWrongOwner` (14) | none |
| G8 | account 0 `data[108] != 1` (state Initialized; 0 = uninitialized, 2 = frozen [S6 §2]) | `TrackedAccountMissing` (11) | none |
| G9 | `u64::from_le_bytes(data[64..72]) < tracked_min` → abort | `TrackedBelowMin` (15) | 2801 (lamports ≥ snapshot) |

Semantics of G9 [S3 §4 lines 122–133]: the bot sets `tracked_min = 1` (or their observed post-buy balance) so the
guard means "they still hold what their buy gave them"; it passes only if their buy landed and they have not dumped
in the same slot. Value of the check is near zero on hot triggers (0.5% same-slot lead sells, still +0.082 per SOL —
S3 §13 table), so it is optional (`tracked_min = 0`) and the deadline is the guard's main job.
No CPI, no writes, ~a few hundred CU [S3 §13 line 515; not measured — see open questions].

### 3.2 `sell_keep` — opcode `0x02` [proposed opcode], data **exactly 17 bytes**

| offset | len | type | field |
|---|---|---|---|
| 0 | 1 | u8 | opcode |
| 1 | 8 | u64 LE | `tokens_to_keep` (0 = sell all) — identical to his byte 1 [S1 `routes[0x07].layout[1]`] |
| 9 | 8 | u64 LE | `min_sol_out` — forwarded verbatim as pump's `min_sol_output` [S1 `layout[2]`] |

Accounts: **exactly pump's `sell` account list, in pump's order, forwarded verbatim; nothing of ours in front.**
Our program reads index 5 (`associated_user`, our seeded token account) and index 6 (`user`, our hot key, signer +
writable), and uses index 11 (`program` = pump) only as the CPI target's presence in the list. This is his layout
(reads `accounts[5]`, forwards ALL accounts [S1 `routes[0x07]`]) and it is what Decision 36 means by "accounts
forwarded verbatim (so pump.fun adding accounts never forces a redeploy)" [S3 §13 line 518].

| # (pump `sell`) | account | signer | writable | source |
|---|---|---|---|---|
| 0 global | | no | no | copied from the trigger frame / pump constants (S1 `program_ids`) |
| 1 fee_recipient | | no | yes | " |
| 2 mint | | no | no | " |
| 3 bonding_curve | | no | yes | " |
| 4 associated_bonding_curve | | no | yes | " |
| **5 associated_user** | our seeded token account | no | yes | ours (seed per intent, S3 §5(a)) |
| **6 user** | our hot key | **yes** | yes | ours |
| 7 system_program | | no | no | constant |
| 8 creator_vault | | no | yes | copied |
| 9 token_program | Token or Token-2022 per mint | no | no | copied |
| 10 event_authority | | no | no | constant |
| 11 program | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | no | no | constant |
| 12 fee_config | | no | no | constant |
| 13 fee_program | `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | no | no | constant |
| 14.. | remaining: `user_volume_accumulator`, `bonding_curve_v2`, … | as pump requires | | copied; forwarded untouched |

(Writable/signer flags per the IDL table in S5; `InstructionAccount::from(&AccountView)` preserves the transaction's
flags, which is what "verbatim" means — S7 §4.1.) Cap on forwarded accounts: his 0x07 sends 17, 0x1f/0x09 26;
[proposed] `MAX_FWD = 24` as in S7 §4.1 or 32 to leave room; more → `TooManyAccounts`.

Checks, in order [proposed codes]:

| # | check | error | his analogue |
|---|---|---|---|
| S1 | `data.len() == 17` | `BadDataLength` (2) | bincode length error |
| S2 | `accounts.len() >= 14` (pump's minimum) | `NotEnoughAccounts` (3) | none |
| S3 | `accounts[11].address == PUMP_PROGRAM` | `WrongPumpProgram` (4) | none (he hard-codes the CPI target) |
| S4 | `accounts[5].data_len < 165` (closed by an earlier landed copy → data_len 0, owner System [S6 §5]) | `BadTokenAccount` (20) | **panic** on `< 72` (5,089 ×) / 3102 on 0x1f |
| S5 | `accounts[5].owner ∉ {Token, Token-2022}` | `BadTokenAccount` (20) | none |
| S6 | [optional] `accounts[5].data[32..64] != accounts[6].address` or `data[0..32] != accounts[2].address` | `BadTokenAccount` (20) | none (pump's Anchor constraints reject these anyway: `2006`-class errors) |
| S7 | `amount = u64 LE at data[64..72]`; `tokens_to_keep >= amount` → abort | `NothingToSell` (21) | **170** (8,903 ×) |
| S8 | CPI `pump.sell(amount − tokens_to_keep, min_sol_out)`: data = `33e685a4017f83ad` ‖ u64 LE amount ‖ u64 LE min_sol_output (S5 §1 `sell`, §2 recomputed) with **all** accounts forwarded; `signers = []` | CPI error propagates (`6003` TooLittleSolReceived, `6005` BondingCurveComplete, `2006` …) | same |
| S9 | return Ok. **No post check** (see §4). No CloseAccount inside. | — | same ("return Ok immediately") |

Order note: S7 before S8 guarantees the CPI amount is > 0 (`keep < amount`) so `checked_sub` cannot fail.

### 3.3 `CloseAccount` — top-level, by the bot, not by the program [decided]
S3 §13 line 519, §14 step 4: "`CloseAccount` is a top-level instruction after it when `keep == 0`". Requirements from
S6 §6: accounts `[source = our token account (writable), destination = our hot key (writable), owner = our hot key
(signer)]`; the instruction goes to the **same token program that owns the account** (Token-2022 for pump mints, else
`IncorrectProgramId`); amount must be 0 after the sell (`NonNativeHasBalance` otherwise) — guaranteed by
`keep == 0`. When `keep > 0` the bot must NOT append it (his rule: 0/4,680 with keep > 0 [S1 `routes[0x07].tx_template`]).
His limit for a standalone `[SetComputeUnitLimit | CloseAccount | tip]` is 50,000 CU [S1 `_meta.tx_templates.standalone_cleanup`].

### 3.4 Compute-unit budget for the sell transaction
- Measured: his 0x07 (balance read + `pump.sell` CPI) `cu_consumed_p50` **58,345** [S1]; he sets the limit to **160,000**
  ("2.7× consumption") on multicast copies and **100,000** on the nonce lane [S1 `verifier_corrections[4]`]; his 0x09 AMM
  sell consumes p50 84,907. The fee is `cu_price × cu_limit` whether or not the CU are used [S2 line 271, S4 decision 34],
  so a tight fixed limit is a fee lever (S3 §9 "fixed tight CU limits per instruction (measured in tests)").
- [proposed] Start the sell transaction (ComputeBudget ×2 + `sell_keep` + `CloseAccount` + tip) at **100,000**, his
  nonce-lane value; measure `sell_keep` + `CloseAccount` in the SVM harness and set the final limit ≈ 1.33× measured
  (his ratio on buys, S3 §9). Do not go below his measured 58,345 p50 for the sell alone.
- Buy transaction: his direct `buy_exact_sol_in` consumes p50 72,624 with limits 97,290 (≤ 3 SOL) / 89,790 (≥ 4.2 SOL)
  [S1 `direct_routes[0].observed`, `verifier_corrections[4]`]; our `guard` adds a few hundred CU on top [S3 §13] — to be
  measured, not assumed.

---

## 4. `min_sol_out`: pass through verbatim and do NOT re-check — argued from evidence

- His program forwards `min_sol_out` verbatim and does not re-check it (6,974/6,974) [S1 `routes[0x07].layout[2]`], and
  he sends **0** every time — he takes no slippage protection on sells at all.
- pump's `sell` enforces `min_sol_output` itself: IDL error `6003 TooLittleSolReceived` "slippage: Too little SOL
  received to sell the given amount of tokens" [S5 §3]. A CPI error aborts the whole transaction, so a check inside
  our program after the CPI could only ever fire in a state pump has already accepted — it is redundant by construction.
- A post-check would need `user.lamports` before and after the CPI (two reads, cheap), but it would duplicate a check
  that the callee performs atomically and would add a second failure mode (our code disagreeing with pump's fee
  arithmetic — e.g. the fee split changed twice in the window, `pump_fee_on_top_bps` creator/cashback 0/30 [S1 `_meta.math`]).
- Conclusion [proposed]: **verbatim pass-through, no re-check** — his behaviour, with pump as the single enforcer. The bot,
  unlike him, prices `min_sol_out` from the last curve reserves at the study's fee (S3 §6 line 234, §14 step 4) instead
  of 0, so the protection exists; it lives in the argument, not in our code.

---

## 5. What the bot-side transaction templates must contain [decided, S3 §5, §9, §13, §14; measured, S1 `_meta.tx_templates`]

### 5.1 Buy transaction (one per intent, identical bytes multicast to every relay)
```
1. AdvanceNonceAccount(nonce, authority = hot key)      ← nonce lane (S3 §5(c): 4 nonce accounts on his side
                                                           [S1 durable_nonce_accounts]; ours 2–8, System-owned, created once
                                                           off-chain, ~0.00145 SOL rent each [S3 §9])
2. SetComputeUnitLimit(fixed per route/size, NO tail bytes)   ← S3 §5(e): we carry no tag; his 7-byte tail is what decoded him
3. SetComputeUnitPrice(priority fee, NO tail)          ← the bid on node1/forwarders; ≈0 on Jito/Sender (S3 §9)
4. CreateAccountWithSeed(from = hot key, base = hot key, seed = 12 random hex per intent, space/lamports per the mint's
   token program: Token-2022 182 / 2,157,600; legacy 165 / 2,039,290, owner = that token program)   [S1 seeded_token_account]
5. Token(-2022).InitializeAccount3(seeded account, mint, owner = hot key)   ← top-level (his direct lane [S1 direct_routes[0].tx_template])
6. OUR guard { deadline_slot, tracked_min }             ← accounts §3.1; deadline = signal slot + 7/8 (his 0x1c) [S1 verifier_corrections[2]]
7. pump.buy_exact_sol_in(spendable_sol_in, min_tokens_out)  ← 24 bytes (track_volume omitted: 7,047/7,047) [S1 direct_routes[0]];
   account list copied from the trigger's own instruction with ours substituted at 5 (seeded account) and 6 (user) [S3 §2]
8. SystemTransfer(tip → a relay tip account chosen at random from that relay's list)   ← omitted in Jito bundle mode;
   reverts with the transaction on failure (S3 §5(d), S2 lines 283–286)
```
Dedup: every copy names the same seeded account and the same nonce; the first landed copy advances the nonce (all
other copies are dropped unincluded, no fee — S3 §9 "5,908 of 5,946 intents share one nonce") and the seeded-account
collision aborts any copy that still lands (`Custom(0)@CreateAccountWithSeed`, 2,820 × on his 0x1c [S1 `propagated_from_cpi`]).
Size: legacy/v0 message ≤ 1,232 bytes; v1 raises it to 4,096 [S8]. Every fetch/subscription asks for
`maxSupportedTransactionVersion: 1` (`CLAUDE.md` §3.2).

### 5.2 Sell transaction (one per exit decision; sent blind at the start of the tick slot)
```
1. [AdvanceNonceAccount]                              ← if the sell is multicast; his sells are 1–3 copies (CLAUDE.md §4)
2. SetComputeUnitLimit(100,000 to start; measured later; NO tail)
3. SetComputeUnitPrice(priority fee; NO tail)
4. OUR sell_keep { tokens_to_keep, min_sol_out }     ← accounts = pump sell list verbatim, §3.2;
                                                        tokens_to_keep = 0 for the study's exits (flip / hold5: "sell all"
                                                        [S3 §6, §14 step 4]); min_sol_out priced from the last seen reserves
5. Token(-2022).CloseAccount(seeded account → hot key, owner = hot key)   ← iff tokens_to_keep == 0 (§3.3)
6. SystemTransfer(tip)
```
After `6005 BondingCurveComplete` the bot re-issues a **top-level `PumpSwap.sell`** with an explicit amount (S3 §3);
`sell_keep` is curve-only.

### 5.3 Numbers the templates carry from him [measured]
Tip constants: 1,000,000 lamports (node1 sell, ×8,440), 1,100,000 (buy, ×1,343), 110,000 (Jito sell, ×484),
1,500,000 (×247), 100,000 (×98) [S2 lines 322–325]. Fee identity `5000 × signers + ceil(cu_price × cu_limit / 1e6)`
[S2 line 271]. Our bid is a budgeted share of the class edge, never an open auction (S3 §9 last bullet).

---

## 6. His behaviour we deliberately do NOT copy [decided]
- The 7-/5-byte ComputeBudget tail (trigger id, lane, attempt, class) [S1 `compute_budget_tail`] — none on ours (S3 §5(e)).
- Panic on closed token account → we return `BadTokenAccount`.
- The lamport-snapshot guard (byte 26 of 0x1c) → ours is a token-balance floor (S3 §4).
- `Ok_without_trade` (return SUCCESS with the tip paid when the mint has 0 lamports [S1 `error_codes`]) — our `guard` has
  no such silent path; every abort is an error so the tip reverts.
- The buy CPI inside the program (his 0x0e/0x1c) — our buy is top-level (Decision 36).
- 0x09/0x1f/0x0c/0x12 venues, USDC quotes, `flag_a`/`flag_b`/trailers, the 12 unused opcodes.

## 7. Discrepancies found while reading (propagate, per the project's correction rule)
- D1 `CLAUDE.md` §3.4 says his `buy_guarded` "aborts … if the tracked wallet's token balance is below the snapshot".
  S1 `routes[0x1c].layout[5]` and `error_codes.2801` say it is the tracked wallet's **lamport** balance
  (`accounts[19].lamports < X`). S3 §4 has it right. CLAUDE.md should be corrected (its own §0 rule: the source file wins).
- D2 `docs/ARCHITECTURE.md` lines 72–77 still define `buy_guarded { deadline_slot, sol_in, min_tokens_out, tracked_balance_min }`
  with the buy as a CPI; Decision 36 replaced it with `guard` + top-level buy. ARCHITECTURE.md is stale on this point.
- D3 S2 lines 194–199 vs S1: `0x07` fail breakdown by code is not tabulated in the census; the census records
  `Custom(110)` ×545 on 0x07 that S1's asm-derived table (09-06) does not contain — his program may have been redeployed
  between 09-06 and 09-13, or 110 is a code the disassembly pass missed.

## 8. Open questions (for the SPEC author / build stage)
1. **`Custom(110)` on 0x07 (545 in the census, S2 line 411)** is not in S1's error table. If his program changed after
   09-06, the 0x07 semantics above (17 bytes, keep at 1, min at 9, verbatim forward) should be re-confirmed on a 09-13+
   transaction before they are cited as current; the census's 2,647/2,647 keep check suggests the keep semantics did not change.
2. **CU of `guard` and of `sell_keep` + `CloseAccount`**: no measurement exists for either (S3 §13 says "~a few hundred CU"
   for the guard; the `sol_get_sysvar` cost is an open question in S7). The SVM harness must measure both before the
   limits in §3.4 are fixed.
3. **Whether to read the Clock via syscall or via the sysvar account** (§3.1): the syscall needs no account; the SPEC
   should choose one and the harness should confirm the syscall works under the runtime version the tests use.
4. **Guard accounts 1–2 (mint, tracked wallet)**: needed only for the wrong-mint/wrong-owner checks the task asked for.
   If the SPEC drops those checks, `guard` needs a single account.
5. **`tracked_min` for lane C (creator launches)**: S3 §4 says the guarded account is "the creator's own token account
   from the create"; whether the creator's buy lands in the create instruction's own token account (and therefore exists
   in the creation slot) is not verified in the files read here.
6. **Sell multicast count**: his sells go out 1–3 copies (CLAUDE.md §4). With a nonce per exit, a duplicate cannot land;
   without one, `NothingToSell` (his 170) is the dedup. The SPEC should say which.
7. **Token-2022 mints with `TransferFeeConfig` / `TransferHook` / `CpiGuard`** would break `CloseAccount` (S6 §6);
   the detector's refusal rule is noted there but not yet a bot requirement.
