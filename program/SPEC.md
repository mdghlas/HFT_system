# SPEC — the on-chain executor program and the transaction contracts around it

Status: **round 3, 2026-09-17** (spec author). Round 2 of the same day was reviewed; its five blocking findings are fixed in
place and tagged where each is resolved — **[C1]** the exit loop: `protect.timeout_slots` is a SELL trigger, never a retry
budget; retries have their own engine keys, the floor widens per `6003` up to an engine-declared cap, and no position ever leaves the
automatic exit loop while it holds tokens (§4.5, §5.2, §6.4 T-X1; resolves review findings 1 and 5, which are one defect); **[C2]**
the blockhash lane is **forbidden for BUYs**: the nonce lane is mandatory, one nonce per intent is a builder invariant, and the
seeded-account collision is no longer called a dedup line because a closed address is free again (§4.0, §4.1, §5.1, §5.3, §6.4
T-B2d/T-B2e); **[C3]** an intent is closed out from the **nonce account**, never from stream silence: the reclaim advance is itself a
durable-nonce transaction on the intent's nonce, a rejected reclaim means a copy was included and must be fetched, a stream gap
forces a signature-status backfill, and a periodic orphan sweep of `hot`'s token accounts alarms on anything the book does not know
(§4.0, §5.1b, §5.1c, §5.3, §6.4 T-N1..T-N3); **[C4]** the lane C (age-0, create-trigger) BUY contract is specified from the
`create`/`create_v2` instruction, `Global`'s initial reserves and the live fee schedule (§4.1b, §6.4 T-B9/T-B9m/T-C1), and lane C is
**shadow-only** until those tests pass. Round-2 tags **[B1]–[B9]** are kept where they were.

This file **supersedes `CLAUDE.md` §3.4** (`buy_guarded { deadline_slot, sol_in, min_tokens_out, tracked_wallet,
tracked_balance_min }` with the buy as a CPI), `docs/ARCHITECTURE.md` §4 lines 72–77 and the interface paragraph of
`program/README.md`. It implements `docs/DECISIONS.md` #36 (two-instruction pinocchio program: `guard` without CPI before
a top-level `pump.buy_exact_sol_in`; `sell_keep` with one CPI to `pump.sell`, accounts forwarded verbatim) and #37 (the
exit rule is the bot's; the program never knows why it sells), and `docs/PROGRAM_AND_BOT_DESIGN.md` §5, §13, §14.

Every number and layout cites its source. Tags: **[measured]** = read from a data file or the chain, file named;
**[source]** = read from program source or official docs, as recorded in the fact file named; **[design]** = a choice
made here, with its reason; **[test]** = decided by a test the Test phase runs. Facts live in `program/facts/`:
`pump_wire.md` (W), `his_semantics.md` (H), `token_layout.md` (T), `pinocchio.md` (P), `svm_harness.md` (S),
`runtime_rules.md` (R), `pump_docs_*.md` (D: `BREAKING_FEE_RECIPIENT`, `FEE_RECIPIENTS`, `SELL_V2`, `BUY_V2`),
`pump_idl_sdk_2.0.0.json` (IDL), `pump_amm_idl_sdk_1.20.0.json` (AMM-IDL), `pumpswap_sdk_1.20.0_*.ts` (SWAP-SDK),
`ata_interface_instruction.rs` (ATA-SRC), and `spec_evidence.md` (E: the spec author's own byte-exact decodes of his real
transactions, live chain readings, the SDK evidence E11–E13 of round 2, and — round 3 — the live `Global`/`FeeConfig` decode
E14, the SDK's fee-tier and new-curve logic E15, the `create`/`create_v2` wire facts E16 and the nonce-state / RPC facts E17).
When two sources disagree the spec says which it follows and why (§8).

Name conventions: `hot` = the bot's hot trading key (fee payer, signer, owner of every token account we create);
`seeded` = the token account created per intent with `CreateAccountWithSeed`; `PUMP` =
`6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`; `PAMM` = `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`; `TOKEN` =
`TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA`; `TOKEN22` = `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb`; `PFEE` =
`pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ`; `ATA` = `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL`; `WSOL` =
`So11111111111111111111111111111111111111112`; `ENGINE` = `research/docs/study_final/results/FINAL_MATH_ENGINE.json`;
`intent` = one decision to buy one coin once (one seed, one nonce, N relay copies).

---

## 1. Purpose and non-goals

**Purpose.** A thin executor with exactly two instructions, each answering one question that only on-chain code can
answer at execution time [design, DECISIONS #36; design doc §13 table]:

1. `guard` — "is it still slot ≤ deadline, and (optionally) does the tracked wallet still hold ≥ N of this coin?" —
   placed **before** a top-level `pump.buy_exact_sol_in` that the bot builds. If it fails, the whole transaction
   reverts (buy, tip and all), and only the base fee plus the priority fee on the CU **limit** is lost
   (R §7; DECISIONS #34: 5,802 of 5,802 of his failed buys paid `5,000 × signers + cu_limit × cu_price`).
2. `sell_keep` — "sell everything I hold except `tokens_to_keep`, whatever that is right now" — so the next-slot sale
   can be built and sent **blind**, before our own fill has been confirmed by the processed stream (100–400 ms on
   ~350 ms slots, design doc §13). The amount is read from our token account at execution and passed to `pump.sell`
   by CPI.

**The program is a latency optimisation for the blind first tick, never the sole exit [B2, design].** One slot after
the buy the bot knows the exact amount (the TradeEvent's `token_amount` equals the seeded account's post balance, W §6),
so every later exit can be a top-level `pump.sell(amount, min_sol_out)` with no program at all (§4.2b). §5.2 gives
the exit loop that switches a position to that template after two `sell_keep` sends, so no persistent `sell_keep` failure — a
pump argument change, a template bug, a frozen account — can strand a position while the program waits for a redeploy
through the user's cold key. **The exit loop never stops by itself [C1]**: it slows down and alarms, but it keeps sending
while the seeded account holds tokens (§5.2).

**Buys land on the nonce lane only [C2].** One landing per intent is guaranteed by the durable nonce (R §8), not by the
seeded-account collision: after the flip sells and closes the account the address is free again (T §5) and
`CreateAccountWithSeed` would succeed a second time (R §9b), so a blockhash-lane copy of the same intent could fill twice.
There is no blockhash lane for buys (§4.0, §4.1); if durable nonces are ever deprecated (R §8 caveat) buying stops until a
new one-landing mechanism is designed and tested.

**Non-goals — the program never does any of these** [design; H §3.0, §6; design doc §13 "Not in the program"]:

- **No state, no PDAs, no signer seeds, no config accounts, no follow-list logic** (the list changes every scoring
  round; on-chain state costs SOL and time — `CLAUDE.md` §3.4 rule kept). Every CPI is `invoke` with an empty signer
  list, exactly like his program (all 15 CPI sites pass `signers_len = 0`, H §1).
- **No buy CPI.** The buy is a top-level `pump.buy_exact_sol_in` built by the bot (DECISIONS #36 reason 3: 88% of
  successful pump trades are direct; a CPI adds coupling and saves nothing).
- **No pump.fun account list hard-coded beyond what `sell_keep` structurally needs.** The only pump-related constants in
  the binary are the program id `PUMP` (the CPI target) and the 8-byte `sell` discriminator. `global`, `fee_config`,
  `event_authority`, fee recipients, buyback recipients and every per-coin account arrive from the bot in the
  instruction's account list and are forwarded untouched, so pump.fun adding or reordering *accounts* never forces a
  redeploy; only a change of `sell`'s *arguments* or discriminator would — and even then the fallback template of §4.2b
  keeps every position sellable while the redeploy waits for the cold key.
- **No AMM (PumpSwap) instruction, no USDC or other quote mints, no `sell_v2`/`buy_v2`.** A migrated position is sold
  by a top-level `PumpSwap.sell` built by the bot (§4.3 — specified there, tested in §6.4 T-M1; not in the program).
- **No plaintext tags** in any instruction data or compute-budget instruction (his 7-/5-byte tail is what let us decode
  him — design doc §5(e); `CLAUDE.md` §3.4).
- **No silent success.** His `Ok_without_trade` path (returns success, tip paid, when the mint has 0 lamports — H §1.3)
  is not copied: every abort is an error so that the tip reverts (R §7).
- **No post-CPI checks, no `CloseAccount` inside** (§2.2, §2.3).
- **Never panics.** No `unwrap`, no unchecked indexing, no unchecked arithmetic; every read is preceded by an explicit
  length check and returns a custom error. His program panics (`ProgramFailedToComplete`) when a sell copy finds the
  token account already closed — 5,089 times on 0x07 alone (H §1.3, T §2). Ours returns `TokenAccountAbsent`.
- **No logging on the success path** (every `sol_log_` is ≥ 100 CU, P §8). A single static log per failure branch may
  exist behind a cargo feature `logging` that is **off** in the deployed build.

What the program deliberately does *not* copy from him is listed in H §6; what it copies is the shape of 0x07
(17-byte data, keep at byte 1, min-out at byte 9, verbatim account forwarding, no post check) and the deadline idea of
0x1c, with a token-balance floor instead of his lamport snapshot (design doc §4; H §1.2).

---

## 2. Program interface

### 2.0 Common rules

- **Crate**: `#![no_std]`, pinocchio **0.11.2** (`default-features = false, features = ["cpi"]`), entrypoint
  `program_entrypoint!(process_instruction, 32)`, `no_allocator!()`, `nostd_panic_handler!()`; the handler
  `#[inline(never)] pub fn process_instruction(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult`
  (P §2.1 — the combination derived from the crate docs; `entrypoint!` needs the `alloc` feature and is not used).
  32 = the maximum number of accounts the entrypoint deserialises; extras are skipped with the input pointer advanced,
  duplicate-aware (P §2 lines 122–126; verified in the crate's `entrypoint/mod.rs` by the round-1 reviewer,
  `review_security_notes.md`). Design doc §13 names `lazy_program_entrypoint!`; the standard `program_entrypoint!` is
  chosen because `sell_keep` needs every account as one `&[AccountView]` slice for the verbatim forward (P §4.1) and
  the lazy form's one-by-one iteration buys nothing there [design]. Version choice and its reasons: §7.
- **Dispatch**: `data[0]` is the opcode. Empty data → `BadDataLength`. Unknown opcode → `UnknownOpcode` (his: `999`,
  H §1.3). Both instructions take **exactly 17 bytes**; shorter or longer → `BadDataLength` (his 0x07/0x0e exact-length
  rule, H §1; no trailers, no flags, H R0.3).
- **Field encoding**: all integers little-endian, read with `u64::from_le_bytes` on an 8-byte array copied from the
  length-checked slice (never an unchecked index).
- **Constants embedded in the binary** (`Address::new_from_array([...])`, P §7 option (b); the base58 → bytes mapping
  is pinned by a host unit test, §6.1; byte arrays from E §E4 and the round-1 table, recomputed by the round-2 reviewer):
  `PUMP = [1,86,224,246,147,102,90,207,68,219,21,104,191,23,91,170,81,137,203,151,245,210,255,59,101,93,43,182,253,109,24,176]`,
  `TOKEN = [6,221,246,225,215,101,161,147,217,203,225,70,206,235,121,172,28,180,133,237,95,91,55,145,58,140,245,133,126,255,0,169]`,
  `TOKEN22 = [6,221,246,225,238,117,143,222,24,66,93,188,228,108,205,218,182,26,252,77,131,185,13,39,254,189,249,40,216,161,139,252]`,
  `SELL_DISCRIMINATOR = [51,230,133,164,1,127,131,173]` (= `33e685a4017f83ad` = sha256("global:sell")[..8], W §1–2),
  `MAX_DEADLINE_HORIZON: u64 = 64` (slots, §2.1 G2b), `MAX_FWD: usize = 24` (§2.2 S3). No other program id, PDA or fee
  address is embedded.
- **Token-account classifier** (shared by both instructions; T §2, §3, §5, §8 Q5) **[B3]**. For a view `a` and the
  expected `(M = mint, O = owner)`, `classify(a, M, O)` returns exactly one of:

  | result | condition (evaluated in this order; the first that matches wins) |
  |---|---|
  | `Absent` | `a.lamports() == 0 && a.data_len() == 0` — never created, or closed: both token programs leave a closed account with lamports 0, data_len 0, owner System, and a never-created address loads the same way (T §5; R §4a) |
  | `Bad` | `!(a.owned_by(&TOKEN) \|\| a.owned_by(&TOKEN22))`; or `a.data_len() < 165`; or `a.owned_by(&TOKEN) && a.data_len() != 165` (legacy `Account::unpack` requires exactly 165, T §2); or `a.owned_by(&TOKEN22) && (a.data_len() == 355 \|\| (a.data_len() > 165 && data[165] != 2))` (Multisig / `AccountType::Account`, T §3) |
  | `Bad` | `data[0..32] != M` or `data[32..64] != O` |
  | `Bad` | `data[108] == 0` (uninitialized) or `data[108] > 2` |
  | `Frozen` | `data[108] == 2` (`AccountState::Frozen`, T §2 — persistent, never a race) |
  | `Ok(amount)` | `data[108] == 1`; `amount = u64::from_le_bytes(data[64..72])` |

  `Absent` is the only benign outcome besides `Ok`; `Bad` always means a template or index bug on the bot's side (the
  wrong account at that index, the wrong mint or owner, a system account with lamports where a token account was
  expected); `Frozen` means the coin's authority froze the account. Each instruction maps these to its own codes (§2.1,
  §2.2) so the bot never has to guess between "race" and "bug" from one number (round-1 finding 3).
- **Borrows**: every `Ref` from `try_borrow()` is dropped before a CPI (checked `invoke_with_bounds` calls
  `check_borrow_mut()` on each writable account, P §3, §4).
- **Return**: `Ok(())` → runtime `SUCCESS`; `Err(ProgramError::Custom(n))` → `InstructionError::Custom(n)` in
  `meta.err` as `{"InstructionError": [top_level_index, {"Custom": n}]}` (P §6).

### 2.1 Instruction `0x01` — `guard`

**Data — exactly 17 bytes** [design; layout copied from his 0x07's shape, H §3.1]:

| offset | len | type | field | meaning |
|---|---|---|---|---|
| 0 | 1 | u8 | opcode | `0x01` |
| 1 | 8 | u64 LE | `deadline_slot` | abort if the current slot is **greater** than this (G2), or if it lies more than `MAX_DEADLINE_HORIZON` = 64 slots ahead (G2b). **No "0 disables" convention** (his 0x0e/0x1c treat 0 as disabled, H §1.3): a zero makes every landing fail, the fail-safe reading of a bot bug. **There is no disable value at all [B4]**: the bot always sends a finite deadline = trigger slot + `landing.deadline_offset_slots` (§4.1, §4.5); a template that omits or maximises the deadline is a bug, and G2b makes `u64::MAX` (or any value > slot + 64) fail on chain |
| 9 | 8 | u64 LE | `tracked_min` | 0 = skip the hold check (design doc §13 item 1); > 0 = the tracked wallet's token account for this mint must exist, be initialized, and hold ≥ this many raw token units |

**Accounts** — required **only when `tracked_min > 0`**; with `tracked_min == 0` the bot may pass none and any passed
are ignored:

| # | account | signer | writable | what it is for |
|---|---|---|---|---|
| 0 | `mint` | no | no | the expected value of the token account's `data[0..32]` (already in the transaction for the buy: costs one index byte) |
| 1 | `tracked_wallet` | no | no | the expected value of `data[32..64]` (32 bytes + 1 index if not otherwise in the transaction) |
| 2 | `tracked_token_account` | no | no | the tracked wallet's token account for this mint: their `associated_user` (index 5 of their own `buy`/`buy_exact_sol_in`/`sell`, W §1, H §3.1). **May not exist**: it then loads as the default account (R §4a) |

This order — `[mint, tracked_wallet, tracked_token_account]` — is the contract; H §3.1 proposed
`[token account, mint, wallet]` and is superseded. A bot that follows H's order passes the wallet (a system account with
lamports, data_len 0) at index 2 and gets **`BadTokenAccount` (213), never a silent 212** [B3].

The **Clock sysvar account is not passed**: the slot comes from `Clock::get()`, the `sol_get_sysvar` syscall, which
"does not require the sysvar account to be passed" (P §5) and whose feature gate `get_sysvar_syscall_enabled` is active
on mainnet since slot 321,840,000 (E §E6). This supersedes the design doc §13 wording "accounts: Clock sysvar" — it
saves 33 bytes of transaction and one account lock [design].

**Checks, in this order** (the first failure returns; nothing is written, no CPI is made):

| # | check | error |
|---|---|---|
| G1 | `data.len() == 17` | `BadDataLength` (201) |
| G2 | `slot = Clock::get()?.slot`; `slot > deadline_slot` → abort | `DeadlinePassed` (211) |
| G2b | `deadline_slot > slot.saturating_add(MAX_DEADLINE_HORIZON)` → abort [B4, design: the nonce lane has no blockhash expiry (R §8), so the deadline is the only bound on a queued copy; a healthy bot's deadline is `trigger + 8` (§4.1), eight times inside 64, so this catches only a template bug — the "no deadline" footgun the round-1 review found] | `DeadlineTooFar` (216) |
| G3 | `tracked_min == 0` → **return `Ok(())`** (nothing else is read) | — |
| G4 | `accounts.len() < 3` | `NotEnoughAccounts` (203) |
| G5 | `classify(accounts[2], accounts[0].address(), accounts[1].address())` = `Absent` (their buy did not land, or they closed: benign) | `TrackedNotHolding` (212) |
| G6 | … = `Bad` (wrong account at index 2, wrong mint at 0, wrong wallet at 1, uninitialized: **template/index bug**) | `BadTokenAccount` (213) |
| G7 | … = `Frozen` | `TokenAccountFrozen` (215) |
| G8 | … = `Ok(amount)` and `amount < tracked_min` → abort (they sold or hold less than the floor: benign) | `TrackedNotHolding` (212) |
| G9 | otherwise `Ok(())` | — |

`Clock::get()` itself can only fail with `ProgramError::UnsupportedSysvar` (P §5); with the gate active that path is
unreachable and would surface as a non-`Custom` error at the guard's index (§2.4).

**Semantics** [design doc §4, §13]: with `tracked_min = 1` the guard means "their buy landed and they have not dumped or
closed in the same slot". Its measured value on hot triggers is ≈ 0 (same-slot lead sells on 0.5% of triggers, still
+0.082 per SOL), so the deadline is the guard's main job and the hold check is per class (§4.5: `classes[].tracked_min`).
Accounts 0–1 exist only to make the wrong-mint / wrong-owner checks possible: they protect against a bot-side address
mix-up, not an adversary (H §3.1). The guard does **not** read the bonding curve: pump's own `BondingCurveComplete`
(6005) rejects a trade on a completed curve (IDL; observed on sells, H §1.3), so the design doc §3 layer 1
("buy_guarded reads `complete`") is superseded by DECISIONS #36's "no CPI, no curve read" [design].

### 2.2 Instruction `0x02` — `sell_keep`

**Data — exactly 17 bytes** — identical to his 0x07 (H §1.1, re-confirmed on 09-14 transactions, E §E2):

| offset | len | type | field | meaning |
|---|---|---|---|---|
| 0 | 1 | u8 | opcode | `0x02` |
| 1 | 8 | u64 LE | `tokens_to_keep` | sell `amount − tokens_to_keep`; 0 = sell everything (the study's exits are "sell all", design doc §14 step 4) |
| 9 | 8 | u64 LE | `min_sol_out` | forwarded **verbatim** as pump's `min_sol_output` (his 6,974 of 6,974, H §1.1); pump enforces it (6003) against the **net** payout (§4.2, E §E11). The program does not enforce a non-zero value (his behaviour); a zero is a bot invariant violation caught in the bot (§4.2) and documented by T-S8g |

**Accounts** — **exactly pump's `sell` account list, in pump's order, with pump's flags, nothing of ours in front**
(H §3.2; DECISIONS #36 "accounts forwarded verbatim"). Indices 0–13 are the IDL list (IDL; W §1); 14+ are pump's
"remaining accounts", which pump.fun requires since its April-28 upgrade (D `BREAKING_FEE_RECIPIENT`: "Sell
instruction should have 16 accounts for non cashback coins / 17 accounts for cashback coins"):

| # | IDL name | writable | signer | what the bot passes | read by our program? |
|---|---|---|---|---|---|
| 0 | `global` | no | no | PDA(PUMP, ["global"]) = `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` (W §5.3) | no |
| 1 | `fee_recipient` | **yes** | no | one of the 8 normal fee recipients (reserved list for mayhem coins) — D `FEE_RECIPIENTS`, live in `Global` (E §E14); copy the trigger's | no |
| 2 | `mint` | no | no | the coin | yes (expected mint of index 5) |
| 3 | `bonding_curve` | **yes** | no | PDA(PUMP, ["bonding-curve", mint]) | no |
| 4 | `associated_bonding_curve` | **yes** | no | ATA(bonding_curve, token_program, mint) | no |
| 5 | `associated_user` | **yes** | no | **our seeded token account** for this intent (§4.1) | **yes**: balance at `data[64..72]` |
| 6 | `user` | **yes** | **yes** | **`hot`** | yes: expected owner of index 5; must be a signer |
| 7 | `system_program` | no | no | `11111111111111111111111111111111` | no |
| 8 | `creator_vault` | **yes** | no | PDA(PUMP, ["creator-vault", bonding_curve.creator]) | no |
| 9 | `token_program` | no | no | **the mint's owner program**: `TOKEN22` or `TOKEN` (6,629 of 6,629 landed sells pass the mint's owner, W §5.2) | yes: must equal index 5's owner |
| 10 | `event_authority` | no | no | PDA(PUMP, ["__event_authority"]) = `Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1` | no |
| 11 | `program` | no | no | `PUMP` | **yes**: must equal the constant `PUMP` (the CPI target must be in our instruction's account list, R §2a) |
| 12 | `fee_config` | no | no | PDA(PFEE, ["fee_config", PUMP]) = `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt` | no |
| 13 | `fee_program` | no | no | `PFEE` | no |
| 14 | *(cashback coins only)* `user_volume_accumulator` | yes | no | PDA(PUMP, ["user_volume_accumulator", hot]) — **ours**, never the tracked wallet's; only when `BondingCurve.is_cashback_coin` (byte 82, E §E9) is set (IDL `sell` docs; W §8: 20 landed sells with 17 accounts; SDK 2.0.0 prepends it, E §E11). New coins cannot be cashback coins any more (`create_v2`: "`is_cashback_enabled` is deprecated and must be false", E §E16) | no |
| 14 / 15 | `bonding_curve_v2` | no | no | PDA(PUMP, ["bonding-curve-v2", mint]); passed even when it does not exist on chain (W §5.3: the PDA was absent and the sell landed) | no |
| 15 / 16 | `buyback_fee_recipient` | **yes** | no | one of the 8 buyback fee recipients (D; live in `Global.buyback_fee_recipients`, E §E14); pump errors 6062 `BuybackFeeRecipientMissing` / 6057 `BuybackFeeRecipientNotAuthorized` exist for its absence or a wrong key (E §E9) | no |

Non-cashback coin: **16 accounts** (0–13, bcv2, buyback). Cashback coin: **17** (0–13, uva, bcv2, buyback). The
program does not count beyond its own structural needs (S2, S3 below); pump enforces the rest (6027/6062/6072/6074).

**Flags are whatever the transaction gave**: `InstructionAccount::from(&AccountView)` copies `address()`,
`is_writable()`, `is_signer()` (P §4), and the runtime forbids only escalation (R §1). Because the flags are forwarded
1:1, an account the bot marks read-only that pump needs writable fails inside pump (`ReadonlyLamportChange` /
Anchor constraint), not in our code. His sells over-mark the mint and the event authority as writable (E §E2); ours
mark exactly the IDL's (§4.2).

**Checks, in this order:**

| # | check | error |
|---|---|---|
| S1 | `data.len() == 17` | `BadDataLength` (201) |
| S2 | `accounts.len() < 14` (the IDL minimum; we read up to index 11) | `NotEnoughAccounts` (203) |
| S3 | `accounts.len() > MAX_FWD` (= **24** [design]: pump needs 16–17 today; his largest sell route sends 26 for the AMM, which is out of scope; the bound is the size of the stack-allocated CPI account array, P §4.1 — see the stack estimate in §2.5 item 3). Because the entrypoint keeps at most 32 accounts, `accounts.len()` is never above 32 and any transaction with more than 24 accounts fails here, none is silently dropped from the forward | `TooManyAccounts` (204) |
| S4 | `accounts[11].address() != PUMP` (compared with `address_eq`, P §7) | `WrongPumpProgram` (221) |
| S5 | `!accounts[6].is_signer()` | `MissingSignature` (222) |
| S6 | `classify(accounts[5], accounts[2].address(), accounts[6].address())` = `Absent` — the seeded account is **closed by an earlier landed keep-0 copy, or the buy has not landed yet** (both benign; §5.2 says how the bot tells them apart) | `TokenAccountAbsent` (214) |
| S6b | … = `Bad`, **or** `accounts[5].owner() != accounts[9].address()` (the token program forwarded to pump must be the account's owner, W §5.2) — a template or index bug, persistent | `BadTokenAccount` (213) |
| S6c | … = `Frozen` — persistent | `TokenAccountFrozen` (215) |
| S7 | `amount` from `Ok(amount)`; `tokens_to_keep >= amount` → abort (his `170`, 8,903 times: duplicate copy, nothing to sell — H §1.3) | `NothingToSell` (223) |
| S8 | `sell_amount = amount.checked_sub(tokens_to_keep)` (cannot fail after S7; `checked_sub` regardless, H R0.1). Build `data24 = SELL_DISCRIMINATOR ‖ sell_amount LE ‖ min_sol_out LE` (24 bytes: W §5.1 shows exactly this layout on his landed sell). Build `metas[i] = InstructionAccount::from(&accounts[i])` for every `i < accounts.len()` into a `[MaybeUninit<InstructionAccount>; MAX_FWD]` (P §4.1 pattern). `ix = InstructionView { program_id: &PUMP, accounts: metas, data: &data24 }`. Drop every `Ref`. `invoke_with_bounds::<MAX_FWD, AccountView>(&ix, accounts)?` — **all** accounts forwarded, signers empty | a CPI failure aborts our instruction with **pump's** error (P §4: the caller cannot catch it; R §7) |
| S9 | `Ok(())`. **No post check, no `CloseAccount`, no return data** | — |

**Why no post-check** [design; H §4]: pump's `sell` enforces `min_sol_output` itself (IDL error 6003
`TooLittleSolReceived`) and a CPI error aborts the whole transaction, so any check of ours after the CPI could only run
in a state pump already accepted — redundant by construction, and a second place where our arithmetic could disagree
with pump's fee schedule (the fee program returns the bps at execution: (0, 95, 30) on every decoded trade, W §9;
`FeeConfig` holds market-cap `fee_tiers` — one flat tier today, E §E14 — so a hard-coded 125 bps would be wrong the day a
tier is added). His program does the same: forwards `min_sol_out` verbatim, returns immediately after the CPI, no post check
(H §1.1 "return Ok immediately"); the difference is that he sends 0 and we send a priced floor (§4.2). The seller's
protection lives in the argument.

**CPI target identification**: the callee is the constant `PUMP`; index 11 is compared against it (S4) so that a
wrong list fails with our code rather than the runtime's `MissingAccount` (R §2a: the callee program must be among the
calling instruction's accounts).

### 2.3 What `sell_keep` does NOT do, and who does it

- `CloseAccount` is a **top-level** instruction the bot appends **only when `tokens_to_keep == 0`** (design doc §13
  item 2; his rule: 2,300 of 2,309 nonce-lane closes, 0 of 4,680 with keep > 0, H §1.1, §3.3). Requirements (T §6):
  accounts `[seeded (writable), hot (writable), hot (signer)]`, data `[9]`, sent to **the token program that owns the
  account**, amount must be 0 (`NonNativeHasBalance` otherwise — guaranteed after a keep-0 sell). Token-2022's extra
  close rules (`TransferFeeAmount.withheld_amount == 0`, `CpiGuard`, confidential extensions) do not bite on pump mints
  (only `MetadataPointer` + `TokenMetadata`, T §4 `why_182`), which is why the detector must refuse mints carrying
  `TransferFeeConfig` / `TransferHook` / `CpiGuard` / `NonTransferable` / `DefaultAccountState(Frozen)` /
  `PermanentDelegate` (T §6, §8 Q4) — **a bot requirement, recorded in §4.1**.
- A migrated position (curve `complete`): `sell_keep` propagates pump's 6005; the bot issues the top-level
  `PumpSwap.sell` template of §4.3 with an explicit amount.
- Deduplication of sprayed sell copies is on-chain and cheap: after a keep-0 copy landed and closed the account, a later
  copy fails at S6 (`TokenAccountAbsent`); after a keep-N copy, at S7 (`NothingToSell`). Each such landing costs base fee +
  priority fee on the limit; the tip reverts (§5). A closed seeded address is **never re-created** by a later sell copy
  (sells create nothing), which is why the dedup that is unsafe for buys (§1, [C2]) is safe for sells.

### 2.4 Error codes and what the bot sees

Codes are `u32`, non-zero (`Custom(0)` has the special wire value `1 << 32`, P §6), deliberately **not** his numbers
(101 / 170 / 481 / 999 / 27xx / 28xx / 3xxx / 110 — H R0.5) and in a range where no code that can reach the bot from
another program has been seen or listed: pump's own errors are 6000–6093 (E §E9), PumpSwap's 6000–6065 (AMM-IDL), the
Anchor framework errors seen on his transactions are 2xxx (`2006 ConstraintSeeds`, H §1.3), System's `AccountAlreadyInUse`
is `Custom(0)` (T §4, R §9b) and the other `SystemError` variants are single digits (R §9b lists the enum), and SPL Token
errors are the small indices of `TokenError` (`NonNativeHasBalance`, `AccountHasWithheldTransferFees`, … — T §6). Nothing
in the facts lands in 200–299; the classifier in the bot must still key on **(template, instruction index, code)**, never
on the code alone (§4.0).

| code | name | instruction | condition | class for the bot (§5) |
|---|---|---|---|---|
| 201 | `BadDataLength` | both | data empty, or length ≠ 17 for the opcode | template bug |
| 202 | `UnknownOpcode` | dispatch | `data[0]` ∉ {0x01, 0x02} | template bug |
| 203 | `NotEnoughAccounts` | both | guard: `tracked_min > 0` and fewer than 3 accounts; sell_keep: fewer than 14 | template bug |
| 204 | `TooManyAccounts` | sell_keep | more than `MAX_FWD` = 24 accounts | template bug (or pump grew past 24: redeploy with a larger bound; the §4.2b fallback needs no program) |
| 211 | `DeadlinePassed` | guard | `clock.slot > deadline_slot` | benign, terminal for this copy |
| 212 | `TrackedNotHolding` | guard | tracked token account **absent** (lamports 0, data_len 0), or `amount < tracked_min` | benign, terminal for this copy |
| 213 | `BadTokenAccount` | both | the account at the token-account index exists but is not a valid initialized token account for the expected (mint, owner) / owner program (§2.0 `Bad`; sell_keep also owner ≠ index 9) | **template/index bug — persistent**: stop the template, alarm |
| 214 | `TokenAccountAbsent` | sell_keep | index 5 has lamports 0 and data_len 0: closed by a winning keep-0 copy, or the buy has not landed | benign: reconcile (§5.2) |
| 215 | `TokenAccountFrozen` | both | `data[108] == 2` | persistent: alarm; sell_keep → fallback template (§5.2) |
| 216 | `DeadlineTooFar` | guard | `deadline_slot > clock.slot + 64` | template bug |
| 221 | `WrongPumpProgram` | sell_keep | `accounts[11] != PUMP` | template bug |
| 222 | `MissingSignature` | sell_keep | `accounts[6]` is not a transaction signer | template bug |
| 223 | `NothingToSell` | sell_keep | `tokens_to_keep >= amount` | benign: reconcile (§5.2) |

Implementation: `#[repr(u32)] enum ExecError { BadDataLength = 201, … }` with
`impl From<ExecError> for ProgramError { fn from(e: ExecError) -> Self { ProgramError::Custom(e as u32) } }` (P §6).

**Exact form on the wire**: `meta.err = {"InstructionError": [i, {"Custom": n}]}` where `i` is the **top-level**
instruction index of our instruction in the transaction — **it depends on the template, lane and envelope; §4.0 gives
the full index map** [B8] (the buy's `guard` is index 3 on the legacy nonce lane and 1 in the v1 form; the sell's
`sell_keep` is index 2 on the default legacy blockhash lane, 3 on the legacy nonce lane, 0 in the v1 blockhash form).
Non-`Custom` instruction errors arrive as strings, e.g. `{"InstructionError": [i, "ComputationalBudgetExceeded"]}`;
transaction-level rejections (`AlreadyProcessed`, `BlockhashNotFound`, nonce validation) are `TransactionError` strings
with no index and are never in a block (§5). Errors that arrive at our index but are **not ours** (the CPI's,
attributed to the top-level instruction: his 0x07 shows `6005` and `2006` this way, H §1.3):

| seen at `sell_keep`'s index | source | meaning |
|---|---|---|
| `Custom(6003)` | pump | `TooLittleSolReceived`: `min_sol_out` not met — the price moved between pricing and execution (re-price and widen, §5.2) |
| `Custom(6005)` | pump | `BondingCurveComplete`: migrated → the §4.3 template |
| `Custom(6062)` / `Custom(6074)` / `Custom(6057)` | pump | remaining accounts missing/invalid — a bot template bug |
| `Custom(6072)` / `Custom(6073)` | pump | cashback coin without / with a wrong `user_volume_accumulator` — template bug |
| `Custom(6022)` / `Custom(6023)` | pump | `SellZeroAmount` / `NotEnoughTokensToSell` — unreachable through `sell_keep` (S7 guarantees `0 < sell_amount ≤ amount`); reachable from the §4.2b fallback with a stale amount |
| `Custom(2006)` | Anchor (pump) | `ConstraintSeeds`, e.g. wrong `creator_vault` (40 × on his 0x07) — template bug |
| `Custom(n < 50)` | SPL Token (inside pump's `TransferChecked`) | e.g. 17 `AccountFrozen` — unreachable after S6c |
| any non-`Custom` `InstructionError` (`UnsupportedSysvar`, `InvalidArgument`, `NotEnoughAccountKeys`, `AccountBorrowFailed`, `ProgramFailedToComplete`, `ComputationalBudgetExceeded`) | runtime / our code | **program bug or CU limit too low** — alarm, and the §4.2b template for the exit; none of these is reachable by design (the CPI bound is pre-checked in S3, no `Ref` is alive at the CPI, arithmetic is checked) |

Errors at **other** indices of the same transaction (not ours, listed so the bot's classifier is complete):
`Custom(0)` at `CreateAccountWithSeed` = System `AccountAlreadyInUse` (**on our nonce lane this is a bug signal, never
routine [C2]**: either two copies of one intent were signed against different nonces, or a seed was reused while the old
account still exists — his 2,820 × on 0x1c were his blockhash-lane duplicates, H §1.2; ours must alarm and stop the lane,
§5.1); `IncorrectProgramId` at `CloseAccount` (account already closed: owner is System, 365 ×, H §1.3);
`Custom(6042)` at the buy = `BuySlippageBelowMinTokensOut`; `Custom(6040)` / `(6041)` at the buy = not enough SOL for
rent / fees (E §E9).

### 2.5 Invariants the implementation must keep (checked by the tests of §6)

1. No code path can panic: every slice index is preceded by a length check in the same function; no `unwrap`/`expect`;
   `overflow-checks = true` in the release profile **and** `checked_sub` on the only subtraction (P §10 lists cargo's
   release default `overflow-checks = false`).
2. No account is written, no lamports moved, by our own code (the only mutation is inside pump's CPI).
3. No heap: `no_allocator!()`; the forwarding buffers are fixed stack arrays (P §2, §4.1). Stack estimate for the
   `sell_keep` frame, from the `#[repr(C)]` layouts in P §3–§4: `[CpiAccount; 24]` = 24 × 56 B = 1,344 B (address,
   lamports, data_len, data, owner, rent_epoch pointers/u64 + 3 flags + padding), `[InstructionAccount; 24]` = 24 × 16 B =
   384 B, the entrypoint's `[MaybeUninit<AccountView>; 32]` = 256 B (a raw pointer each), data buffers 24 + 17 B —
   ≈ 2.1 KB, inside the 4 KiB SBF frame. `invoke_with_bounds` is `#[inline(always)]` (P §4), so its array lives in the
   `#[inline(never)]` handler's frame. The build stage records that `cargo build-sbf` emits **no** "Stack offset … exceeded
   max offset of 4096" warning (§7), and T-S3 exercises the 24-account bound against the real runtime.
4. The success path executes no syscall other than `sol_get_sysvar` (guard) and `sol_invoke_signed_c` (sell_keep).
5. Every `Err` is `ProgramError::Custom(code)` from the table in §2.4, except the theoretically unreachable
   `UnsupportedSysvar`.

---

## 3. Compute budget

All CU below are **measured on his transactions** unless marked; ours must be measured in the harness (§6.5) before
any limit is fixed, and the measured figures replace these (they are copied into the engine JSON keys of §4.5).

| item | CU | source |
|---|---|---|
| `guard` | **not measured**; design says "a few hundred" (design doc §13). Components: entrypoint deserialisation of ≤ 3 accounts (pointer setup, no copies), one `sol_get_sysvar` (Agave `sysvar_base_cost` 100 + a size term; the dedicated clock syscall costs 140 — R §6; P §8), ≤ 5 32-byte compares, three u64 compares (G2, G2b, G8). Expected **< 1,000**, to be pinned by Mollusk | R §6, P §8 [test] |
| `sell_keep` | pump `sell` **51,433** (fee CPI 3,360 + `TransferChecked` 2,532 + event self-CPI 2,143 inside it) + our wrapper and CPI overhead. His 0x07 wrapper measured **3,063** over the CPI (54,496 − 51,433) on the same coin; his 0x07 `cu_consumed_p50` over 6,974 landings = **58,345**. Expected for ours ≈ 53,500–54,600 on a Token-2022 coin (invoke cost 1,000 or 946 with SIMD-0339, R §3; + 1 CU per 250 bytes of serialised account data, R §3; + the balance read) | E §E2, W §9, H §1.1, R §3 [test] |
| his direct `buy_exact_sol_in` | **67,682** on `3oQb8b6U…`; `cu_consumed_p50` **72,624** over his direct route | E §E1, H §3.4 |
| Token-2022 `InitializeAccount3` | **2,149** | E §E1 |
| Token-2022 `CloseAccount` | **1,404** | E §E2 |
| p-token (`TOKEN`, legacy coins) instructions | 37–229 (loaded in live buy logs) | S §2 |
| System (`AdvanceNonceAccount`, `CreateAccountWithSeed`, `Transfer`) and each ComputeBudget instruction | **150** each | E §E1 (2,749 preamble = 5 × 150 + 2,149), R §5 |
| his AMM sell (0x09, with the `PumpSwap.sell` CPI) | `cu_consumed_p50` **84,907** | H §1.1 |

**Transaction totals and the limits the bot requests** (legacy/v0: `SetComputeUnitLimit`; v1: the message config;
the priority fee is charged on the **limit**, DECISIONS #34, R §5, and the limit also enters the scheduler's cost, so a
tight fixed limit per template is a fee lever — design doc §9):

| transaction | expected consumption (Token-2022 coin) | limit to start with | rule after measurement |
|---|---|---|---|
| BUY (§4.1 / §4.1b): nonce 150 + 2 × CB 150 + guard (< 1,000) + create 150 + init 2,149 + buy 67,682–72,624 + tip 150 | ≈ 71,000–76,500 | **100,000** (his direct-lane limit is 97,290 for ≤ 3 SOL, 89,790 for ≥ 4.2 SOL: H §3.4) | 1.33 × measured, rounded up to the next 1,000; **never below the measured p99 of the buy alone**; written to `landing.cu_limit_buy` (§4.5) |
| SELL (§4.2): 2 × CB 150 + sell_keep (≈ 54,000) + close 1,404 + tip 150 | ≈ 56,000 (his whole 0x07 sell transaction consumed **56,200**: E §E2) | **100,000** (his nonce-lane sell limit; his multicast copies use 160,000: H §1.1) | 1.33 × measured, rounded up; never below 58,345 (his p50) for the sell alone; `landing.cu_limit_sell` |
| FALLBACK SELL (§4.2b): 2 × CB + `pump.sell` 51,433 + close 1,404 + tip 150 | ≈ 53,300 | **100,000** | same rule; `landing.cu_limit_sell` |
| MIGRATED SELL (§4.3): 2 × CB + [ATA create ≈ 20–27k, design doc §5(a)] + `PumpSwap.sell` (his 0x09 p50 84,907 includes his wrapper) + 2 × close + tip | ≈ 90,000–115,000 | **150,000** [design: his 0x09 p50 + an ATA create + two closes, rounded up to the next 10,000; replaced by T-M1's measurement] | 1.33 × measured; `landing.cu_limit_amm_sell` |
| RECLAIM (§5.1b): one `AdvanceNonceAccount` | 150 | the default (no ComputeBudget instruction: a builtin-only transaction defaults to 3,000 CU, R §5) and `cu_price` 0 — it costs exactly 5,000 lamports | — |
| SWEEP (§5.1c, his `standalone_cleanup`): CB limit + `CloseAccount` + tip | ≈ 1,700 | **50,000** (his figure, H §3.3) | 1.33 × measured |
| guard-only failure (deadline) | ≈ 1,500 (nonce + CB + guard) — but the fee is on the limit, so a loser costs the same priority fee as a winner (DECISIONS #34) | — | — |

The first buy from a **fresh hot key** also creates `user_volume_accumulator` inside pump (IDL `buy_exact_sol_in` docs:
"user_volume_accumulator: rent.minimum_balance(UserVolumeAccumulator::LEN)"; D `BUY_V2` row 21: "Initialized if
needed, paid by `user`. Rent for 137-byte account if missing: 0.0018444 SOL"), which adds a System `CreateAccount` CPI
and its rent — measured once in the harness with a fresh key (§6.4 T-B4); the bot's SOL budget must cover it (pump error
6040 otherwise). Likewise the first buy of a coin whose creator has **no `creator_vault` yet** pays that vault's
`rent.minimum_balance(0)` = 650,240 lamports today (IDL docs, E §E5) — possible on lane C only when a registered creator's
vault does not exist, which the bot checks from its account cache before building (§4.1b).

---

## 4. Transaction contracts (bot side, Phase 2; the Phase-1 tests execute them)

All templates are given in the **legacy/v0** form (compute-budget instructions) and, where they differ, the **v1**
form. Instruction data is bincode for System (u32 LE enum index), single-byte tags for Token, ATA and ComputeBudget, and
Anchor discriminators for pump and PumpSwap. Byte layouts are copied from his landed transactions (E §E1, §E2), the IDLs
(W §1; AMM-IDL) and the SDK sources (E §E11, §E12, §E15). Sending defaults to the **legacy** envelope in Phase 2 (every
template fits 1,232 bytes); the v1 form is a tested option (T-B6), not the default [design].

### 4.0 Instruction-index map — one row per (template, envelope, lane) [B8]

The bot's error classifier keys on **(template id, top-level index, code)**. The template builder records the index of
every instruction it emitted **at build time**, next to the intent, and the classifier reads that record — it never
hard-codes "3" [design]. The map below is what those records contain for each template; §5 and §6.4 name indices from
this table.

| template | envelope | lane | ix0 | ix1 | ix2 | ix3 | ix4 | ix5 | ix6 | ix7 |
|---|---|---|---|---|---|---|---|---|---|---|
| BUY (§4.1, §4.1b) — **default** | legacy/v0 | nonce | AdvanceNonce | CB limit | CB price | **guard** | CreateWithSeed | Init3 | buy | tip |
| BUY | v1 | nonce | AdvanceNonce | **guard** | CreateWithSeed | Init3 | buy | tip | | |
| BUY | any | blockhash | **FORBIDDEN [C2]** — the builder refuses to sign a BUY whose `recent_blockhash` is not a durable nonce (§4.1 ix0). The round-2 rows "blockhash (fallback if nonces are deprecated)" are withdrawn: without a nonce a delayed copy can re-create the seeded account after the flip closed it and fill twice (§1) | | | | | | | |
| SELL (§4.2) — **default** | legacy/v0 | blockhash | CB limit | CB price | **sell_keep** | [Close] | tip | | | |
| SELL | legacy/v0 | nonce | AdvanceNonce | CB limit | CB price | **sell_keep** | [Close] | tip | | |
| SELL | v1 | blockhash | **sell_keep** | [Close] | tip | | | | | |
| SELL | v1 | nonce | AdvanceNonce | **sell_keep** | [Close] | tip | | | | |
| FALLBACK SELL (§4.2b) | legacy/v0 | blockhash | CB limit | CB price | pump.sell | [Close] | tip | | | |
| MIGRATED SELL (§4.3) | legacy/v0 | blockhash | CB limit | CB price | [extend_account] | [ATA create] | PumpSwap.sell | Close WSOL | [Close seeded] | tip |
| RECLAIM (§5.1b) [C3] | legacy | nonce | AdvanceNonce | | | | | | | |
| SWEEP (§5.1c; his `standalone_cleanup`, H §3.3) | legacy/v0 | blockhash | CB limit | CloseAccount | tip | | | | | |

`[Close]` is present only when `tokens_to_keep == 0` (§2.3); `[extend_account]` / `[ATA create]` only when needed (§4.3);
in Jito bundle mode the tip instruction is omitted (the tip rides in a separate transaction of the bundle, design doc
§9) — every optional instruction shifts the ones after it, which is why the classifier reads the build-time record.
Whether a code is "benign" or "bug" is a property of the (instruction, code) pair (§2.4, §5), not of the index.

### 4.1 BUY transaction — one per intent, one nonce per intent, one copy per relay

```
ix0  System.AdvanceNonceAccount     [nonce (w), SysvarRecentB1ockHashes11111111111111111111 (r), hot (s)]   data 04000000
ix1  ComputeBudget.SetComputeUnitLimit                                                                data 02 ‖ u32 LE limit          (5 bytes, no tail)
ix2  ComputeBudget.SetComputeUnitPrice                                                                data 03 ‖ u64 LE µlamports/CU   (9 bytes, no tail)
ix3  OUR.guard                        [mint (r), tracked_wallet (r), tracked_token_account (r)] or []  data 01 ‖ deadline_slot ‖ tracked_min   (17 bytes)
ix4  System.CreateAccountWithSeed     [hot (s,w), seeded (w)]                                         data 03000000 ‖ hot[32] ‖ 0c00000000000000 ‖ seed[12] ‖ u64 LE lamports ‖ u64 LE space ‖ token_program[32]   (104 bytes)
ix5  <token_program>.InitializeAccount3 [seeded (w), mint (r)]                                        data 12 ‖ hot[32]   (33 bytes)
ix6  PUMP.buy_exact_sol_in            18 accounts (below)                                              data 38fc74089edfcd5f ‖ u64 LE spendable_sol_in ‖ u64 LE min_tokens_out   (24 bytes)
ix7  System.Transfer (relay tip)      [hot (s,w), tip_account (w)]                                    data 02000000 ‖ u64 LE lamports   (12 bytes)
```

- **Copies are not byte-identical**: each relay accepts only a transfer to one of its own tip accounts (§4.4), so the
  per-relay copies of one intent differ in `ix7` and are distinct transactions. What makes exactly one of them land is
  the **nonce** (below), and nothing else: the seeded-account collision (`Custom(0)` at ix4, R §9b item 3) protects only
  while the account exists — after the flip's keep-0 sell and `CloseAccount` the address is back to lamports 0 / data 0 /
  owner System (T §5) and `create_account` accepts it again (R §9b: it rejects only lamports > 0, non-empty data or a
  non-System owner). A copy that reached the leader between the close and the deadline would therefore buy a second time
  — so the collision is **not** a dedup line for buys and the blockhash lane is forbidden **[C2]** (§4.0). He re-created
  15 seeded accounts after closing them with the same scheme (T §4), which is the same mechanism seen from his side.
- **ix0, durable nonce — mandatory [C2]** [design doc §5(c), DECISIONS #33/#36]: `AdvanceNonceAccount` = `SystemInstruction`
  index 4 (E §E1 byte-exact). It **must** be instruction 0, the nonce account its first account and writable, the authority
  (`hot`) a signer, and the message's `recent_blockhash` field (v1: the lifetime specifier) = the nonce value stored in the
  account's bytes 40..72 (R §8; E §E17). The nonce is consumed by the **first landing, success or failed execution** (R §8:
  "advanced + fee charged when execution fails"), so every other copy of the intent is dropped at validation at zero
  cost — never two landed copies per intent (5,908 of his 5,946 intents share one nonce: design doc §9), and two
  different transactions on one nonce cannot land in the same block (R §8). **Builder invariants** (Phase-2 unit tests,
  §6.1): an intent object holds exactly one nonce value and one seed; every copy is signed against that value; signing an
  intent against a second nonce is a hard error; a seed is **never reused, even after the account was closed** (a stale
  sell copy for the old intent would otherwise reference the new position's account — §2.3). Nonce accounts (2–8,
  System-owned, 80-byte state — E §E17; rent (128 + 80) × 5,080 = 1,056,640 lamports ≈ 0.00106 SOL each at today's rate,
  E §E5) are created once, off the hot path; they are the only standing on-chain state we hold and they are not this
  program's (design doc §5(c)). **Closing an intent out and reclaiming its nonce is §5.1b [C3]** — decided from the
  nonce account, never from stream silence. Caveat recorded: R §8 notes durable nonces "may be deprecated" (SIMD discussion
  415); if that happens **buying stops** until a one-landing mechanism with the same guarantee is designed and tested —
  there is no fallback lane (§1).
- **ix1–ix2** [design doc §5(e)]: **no tail bytes** (his 7-byte tag is what decoded him). In a **v1** message these two
  instructions are omitted: `compute_unit_limit` (u32) and the **priority fee as an absolute lamport total** go into the
  message's `TransactionConfig`, **and `loaded_accounts_data_size_limit` must be set too** — unset v1 limits default to
  **zero** and a zero data-size limit fails on the first account loaded (R §10b). The bot sets it to the sum of the
  data lengths of every account and programdata the transaction loads (it holds those sizes in its account cache:
  pump's programdata alone is 10,485,715 bytes, S §5) plus 10,240 bytes of headroom; T-B6 pins that formula against
  the runtime. ComputeBudget instructions in a v1 transaction are no-ops that still cost 150 CU and an instruction
  slot (R §10b).
- **ix3, guard** [B4, B7]: `deadline_slot = trigger_slot + landing.deadline_offset_slots` where the value the engine
  JSON carries is **8** (§4.5; his 0x1c deadline is landing slot + 7/8 in 5,278 of 5,505, H §1.2 — 8 is the upper of
  the two, chosen so a copy that reaches the leader one slot late still executes) and `trigger_slot` is the slot the
  pre-confirmation stream attributes to the trigger transaction. The template builder **asserts** `deadline_slot >
  bot_slot` and `deadline_slot − bot_slot ≤ 64` before signing and refuses to build otherwise (G2b is the on-chain
  twin). `tracked_min = classes[].tracked_min` (§4.5: 1 for lane W, 0 for lane C until §8 Q-H5 is settled). With
  `tracked_min == 0` pass no accounts (saves up to 65 bytes).
- **ix4, seeded account** [design doc §5(a); T §4; R §9]: address = `sha256(hot ‖ seed ‖ token_program)` (R §9a; reproduced
  on his account, E §E4). `seed` = 12 random ASCII hex characters per intent, the **same in every copy** of the intent,
  a **new seed on every intent** (never reused, above). `space` / `owner`:
  **Token-2022 mint → 182 / `TOKEN22`; legacy mint → 165 / `TOKEN`** — the mint's owner program decides both (W §5.2:
  1,489 of 1,489 landed buys and 6,629 of 6,629 sells pass the mint's owner). 182 is his one-size-fits-all
  (165 + 1 `AccountType` + 4 `ImmutableOwner` TLV + 12 `TransferFeeAmount` TLV, T §4), proven on 1,488 landed buys;
  166 is the true minimum for a pump mint (T §4) and would save 81,280 lamports of refundable float per position at
  today's rent — **182 is chosen because it is proven on chain; 166 is a harness measurement for later** [design].
  `lamports` = the **live** rent-exempt minimum for that `space`, from `getMinimumBalanceForRentExemption` or the
  `Rent` sysvar, **never a constant**: on 2026-09-17 it is 1,574,800 (182) / 1,488,440 (165) at 5,080 lamports per
  byte-year, threshold 1.0; his 09-14 transactions paid 2,157,600 / 2,039,290 at the old 6,960 rate and Token-2022
  accepts over-funding (T §4; E §E5). Two accounts suffice when `base == hot` (the SDK builder adds `base` only when it
  differs from `from`, R §9b; `Address::is_signer` checks the base against the instruction's signers, and `hot` at
  index 0 is one); his transactions carry `hot` a second time as a third account, which the System program also
  accepts (E §E1). `Custom(0)` = `AccountAlreadyInUse` here is a **bug alarm** on our lane (§2.4, §5.1).
- **ix5**: `InitializeAccount3 { owner: hot }` = byte 18 + 32 bytes, same numbering in both token programs (T §4);
  sent to the mint's owner program. Token-2022 checks rent-exemption against the live sysvar (T §4).
- **ix6, the buy** [W §6 byte-exact; IDL]: 24 bytes — **no `track_volume` byte** (1,488 of 1,488 of his landed direct
  buys; the trailing `OptionBool` decodes as false when absent, W §7). `spendable_sol_in = classes[].size_sol` in
  lamports (1.0 SOL for every acting class, ENGINE; E §E13) — the fee-inclusive SOL budget.
  **`min_tokens_out` [B5]** is priced by the bot in three steps, all integer arithmetic (a create trigger changes the inputs
  of steps 1–2: §4.1b):
  1. **Reserves**: `R0 = (vs0, vt0)` = the last LaserStream (processed) `virtual_sol_reserves`, `virtual_token_reserves`
     of the curve. The trigger arrives pre-confirmation as a raw transaction (`CLAUDE.md` §3.2: no events), so `R0`
     does **not** include the trigger's own buy. Project it: for a `buy_exact_sol_in` trigger apply the IDL forward
     quote to its `spendable_sol_in` (`net_sol = floor(s·10000/(10000+fee_bps))`, the fee correction, `tokens =
     floor((net_sol−1)·vt0/(vs0+net_sol−1))`, W §1 docs; exact on 3 of 3 of his buys, E §E3) → `R1 = (vs0 + net_sol,
     vt0 − tokens)`; for a legacy `buy(amount, max_sol_cost)` trigger use the IDL reverse quote (`net_sol =
     ceil(amount·vs0/(vt0−amount)) + 1`, W §1) → `R1 = (vs0 + net_sol, vt0 − amount)`. The trigger's side wallets
     (part of position 1 in the study: ENGINE `fill_positions_defined["1"]`, E §E13) are not visible pre-confirmation
     and are **not** projected; their impact is what the allowance below absorbs.
  2. **Quote**: our own tokens on `R1` with the same IDL forward formula and our `spendable_sol_in`, using the
     **fee bps from the last TradeEvent** on this curve (`fee_basis_points + creator_fee_basis_points`, W §4), never a
     constant (Q-W3) → `t_quote`; also `R2 = (vs1 + net_sol_ours, vt1 − t_quote)` for the blind sell (§4.2). Pump caps a
     fill at the curve's `real_token_reserves` (E §E15); at 1 SOL that cap is three orders of magnitude away (E §E14), so
     the builder only asserts `t_quote < real_token_reserves` and refuses otherwise.
  3. **Floor**: `min_tokens_out = floor(t_quote × (10,000 − landing.buy_slippage_bps) / 10,000)`. The allowance key
     is defined in §4.5; **while it is absent from the engine JSON the bot may not send a real-SOL buy** (fail-closed;
     `CLAUDE.md` §3.3: every rule that moves money comes from the study's file, never a hand-typed constant). Shadow
     mode needs no allowance: it records `t_quote` and the fill our copy would have received at position 1 and reports
     the distribution of `1 − fill/t_quote`, from which the engine owner sets the key. Harness tests use allowance 0
     with the exact quote (success) and quote + 1 (`6042`), §6.4 T-B1/T-B8.
  A landing behind an unprojected buyer fails at ix6 with `Custom(6042)` — that is the study's "position ≤ 1" rule
  enforced on chain, and the bot does **not** chase it with a re-quote (§5.1).
  Accounts, in order, flags per the IDL and the official doc (E §E1 confirms every flag on a landed buy):

  | # | account | flags | value |
  |---|---|---|---|
  | 0 | global | r | `4wTV1Ymi…` |
  | 1 | fee_recipient | **w** | copy the trigger's (one of the 8 normal recipients; reserved list for mayhem coins, D `FEE_RECIPIENTS`; both lists live in `Global`, E §E14) |
  | 2 | mint | r | the coin |
  | 3 | bonding_curve | **w** | PDA(PUMP, ["bonding-curve", mint]) |
  | 4 | associated_bonding_curve | **w** | ATA(bonding_curve, token_program, mint) |
  | 5 | associated_user | **w** | **`seeded` (ours — substituted)** |
  | 6 | user | **s, w** | **`hot` (ours — substituted)** |
  | 7 | system_program | r | `1111…` |
  | 8 | token_program | r | the mint's owner (`TOKEN22` / `TOKEN`) |
  | 9 | creator_vault | **w** | PDA(PUMP, ["creator-vault", bonding_curve.creator]) |
  | 10 | event_authority | r | `Ce6TQqeH…` |
  | 11 | program | r | `PUMP` |
  | 12 | global_volume_accumulator | r | `Hq2wp8uJ9jCPsYgNHex8RtqdvMPfVGoYwjvF1ATiwn2Y` |
  | 13 | user_volume_accumulator | **w** | **PDA(PUMP, ["user_volume_accumulator", hot]) — ours, substituted** (the PDA is seeded with the user, W §5.3; copying the trigger's would hand pump the tracked wallet's accumulator) |
  | 14 | fee_config | r | `8Wf5TiAh…` |
  | 15 | fee_program | r | `PFEE` |
  | 16 | bonding_curve_v2 | r | PDA(PUMP, ["bonding-curve-v2", mint]) — may not exist; pass it anyway |
  | 17 | buyback_fee_recipient | **w** | one of the 8 buyback recipients (D `FEE_RECIPIENTS`; `Global.buyback_fee_recipients`, E §E14) |

  Design doc §5 says "ours substituted at 5 and 6"; **index 13 must be substituted as well** (correction, §9).
  Note `buy` puts `token_program` at 8 and `creator_vault` at 9; `sell` reverses them (W §1 note).
- **ix7, tip**: `Transfer` = index 2 + u64 LE (E §E1: 1,100,000 on his buys; 1,000,000 on node1 sells; 110,000 Jito
  sells — H §5.3; ENGINE `landing.tips_lamports`). Omitted in Jito bundle mode (the tip rides in a separate
  transaction of the bundle: design doc §9). Placed last; reverts with the transaction on any failure (R §7).
- **Rules the detector/bot must enforce before building this transaction** (from the token-layout facts): refuse mints
  whose extensions would break `CloseAccount` or the transfer (`TransferFeeConfig`, `TransferHook`, `NonTransferable`,
  `DefaultAccountState(Frozen)`, `PermanentDelegate`, `CpiGuard` — T §6, §8 Q4); choose the token program from the
  mint's owner; read `is_mayhem_mode` (byte 81) and `is_cashback_coin` (byte 82) of the `BondingCurve` (E §E9) to pick
  the fee recipient list and the sell's remaining accounts.
- **Size** (legacy message, 25 distinct accounts with the three guard accounts, 8 instructions): 65 (signature) + 3
  (header) + 1 + 25 × 32 (keys) + 32 (blockhash) + 263 (instructions) = **1,164 bytes ≤ 1,232** (R §3b; re-added by the
  round-1 reviewer); 1,100 without the guard accounts; his 22-key direct buy is 1,046. v1 allows 4,096 (R §10).

### 4.1b BUY on a create trigger (lane C, `coin_age_slots [0, 0]`) — the same transaction, different inputs [C4]

The engine's lane C `good` class acts (`act: true, size_sol 1.0, max_fill_position 1, coin_age_slots [0, 0], exit.base
hold5`, ENGINE `classes[3]`), so the bot must build the §4.1 transaction for a coin whose `BondingCurve` does not exist yet
when the trigger is seen. Every §4.1 input that reads "the curve's last state" is replaced as follows; everything not
listed is unchanged (ix0–ix5, ix7, sizes, the classifier, the sell of §4.2 at s+5).

**Trigger** [E §E16]: a **top-level** instruction to `PUMP` in a pre-confirmation transaction whose data begins with
`181ec828051c0777` (`create`, sha256("global:create")[..8]) or `d6904cec5f8b31b4` (`create_v2`); the listed creator is
the `creator` argument (not necessarily the signing `user`: the IDL separates them, `CreateEvent` carries both). A create
that is only reachable as an inner instruction (a launchpad's CPI) is invisible pre-confirmation (raw transaction, no
inner instructions — `CLAUDE.md` §3.2) and is not a trigger. The same transaction may contain the creator's own buy
(`buy` or `buy_exact_sol_in` to `PUMP` with the new mint at index 2); the detector decodes it with the §4.1 tier-2 rules.

| §4.1 input | `create` (legacy) | `create_v2` | source |
|---|---|---|---|
| `mint` | account 0 (signer) | account 0 (signer) | IDL |
| `bonding_curve` | account 2; the builder re-derives PDA(PUMP, ["bonding-curve", mint]) and refuses on mismatch | account 2 | IDL; W §5.3 |
| `associated_bonding_curve` | account 3 | account 3 | IDL |
| `token_program` → seeded `space`/`owner` | **`TOKEN`** (fixed at account 9) → 165 / `TOKEN` | **`TOKEN22`** (fixed at account 7) → 182 / `TOKEN22` | IDL fixed addresses (E §E16) |
| `creator` (for `creator_vault`) | the `creator` argument (after the three Borsh strings `name`, `symbol`, `uri`: each u32 LE length + bytes) | the `creator` argument; **if `is_holder_reward` decodes as `Some(true)`**, the curve's creator becomes PDA(PUMP, ["holder-rewards", mint]) (IDL doc; seed from `distribute_fee_to_holders`) — **refused in Phase 2 until T-B9h pins it** [**T-B9h PASSES, 2026-09-19** (`svm-tests/tests/holder_reward.rs`, fixture `curve_holder_45frLahF…`): `BondingCurve.creator` IS this PDA and a SELL with `creator_vault = PDA(["creator-vault", it])` succeeds on the real binary, any other vault failing `ConstraintSeeds` 2006 — so these creates are TRADED, per DECISIONS 52; only an undecodable `is_holder_reward` is refused] | IDL; E §E16 |
| `creator_vault` (buy index 9, sell index 8) | PDA(PUMP, ["creator-vault", creator]) | same | IDL seeds (E §E16) |
| `is_mayhem_mode` | false | the `is_mayhem_mode` argument (byte after `creator`) — **true is refused in Phase 2 until T-B9m passes** (the sell needs a reserved fee recipient, the SDK prices its market cap from the real mint supply, and the mayhem accounts are undecoded) | IDL; E §E15 |
| `is_cashback_coin` | false | false ("deprecated and must be false", E §E16) → 16-account sell, no accumulator | IDL doc |
| quote | SOL | **any remaining account → refused** (a non-SOL quote: "Remaining accounts select the quote mint (none = SOL)") | IDL doc |
| `fee_recipient` (buy 1 / sell 1) | `Global.fee_recipient` or any of `Global.fee_recipients[7]` (the doc's eight normal recipients, E §E14) | the same, or the reserved list when mayhem (refused above) | E §E14; D |
| `buyback_fee_recipient` | any of `Global.buyback_fee_recipients[8]` | same | E §E14; D |
| `R0 = (vs0, vt0)` | **`(Global.initial_virtual_sol_reserves, Global.initial_virtual_token_reserves)`** — read from the live `Global` account (bytes 81..89 and 73..81, E §E14), cached and refreshed whenever LaserStream shows the account changed; **never constants** (live: 30,000,000,000 / 1,073,000,000,000,000; `initial_real_token_reserves` 793,100,000,000,000; supply 1,000,000,000,000,000). This is exactly how the SDK seeds a not-yet-created curve (`newBondingCurve`, E §E15) | same | E §E14, §E15 |
| `R1` | `R0` projected through the creator's own buy when it is in the same transaction (§4.1 step 1 with `R0` above), else `R1 = R0` | same | §4.1 |
| fee bps (step 2) | **decoded from the live `FeeConfig`** (`8Wf5TiAh…`, layout E §E14) with the SDK's tier rule (E §E15): market cap = `vs × Global.token_total_supply / vt` at `R1`; tier = the last `fee_tiers` entry whose threshold ≤ market cap (the first tier when below all thresholds); `total = protocol_fee_bps + creator_fee_bps` — the creator fee applies from the first trade (`getFee` with `isNewBondingCurve`, E §E15; SOL coins store `creator_fee_bps` 0 so the schedule's value applies, E §E16). Today the config holds **one tier, threshold 0 → 95 + 30** (E §E14), so the result equals the (0, 95, 30) every decoded trade shows (W §9); `Global.creator_fee_basis_points` (= 5) is **not** used (the SDK reads it only when no fee config exists, E §E15). T-C1 pins the decode against a fresh-curve TradeEvent | same | E §E14, §E15 |
| `min_tokens_out` (step 3) | as §4.1 on `R1` with the bps above; the builder also asserts `t_quote < Global.initial_real_token_reserves − tokens_projected` | same | §4.1; E §E15 cap |
| `tracked_min` | 0 (`classes[].tracked_min` for lane C, §4.5; Q-H5) → `guard` with no accounts | same | §4.5 |
| `deadline_slot` | `trigger_slot + landing.deadline_offset_slots` (the creation slot + 8) | same | §4.1 |
| `creator_vault` rent | if the vault does not exist in the account cache, the buy pays `rent.minimum_balance(0)` = 650,240 lamports into it (IDL docs; E §E5) — budgeted, not refused (a registered creator with ≥ 5 launches normally has one) | same | §3 |

`Global` and `FeeConfig` are on the bot's LaserStream include list so a change (pump.fun editing initial reserves,
adding a fee tier, rotating recipients) reaches the cache before the next trigger; a trigger seen while either account's
cache entry is stale (older than the last change event) is recorded in shadow and not acted on [design].

**Sell for lane C**: `hold5` = the §4.2 transaction at s+5 with the 16-account list (non-cashback); by then the buy is
confirmed and `sell_keep`'s blind form is not needed, but the loop of §5.2 is the same. The `fee_recipient` is the one
the buy used.

**Gate [C4]**: lane C is **shadow-only** (the bot records the template it would have sent and its projected fill, and
sends nothing) until §6.4 T-B9 (fresh-curve buy exact to the unit) and T-C1 (fee decode) pass, and until the engine
owner has confirmed that the `good` class's edge holds on the subset the bot can act on — SOL-quoted, non-mayhem,
non-holder-reward, top-level creates (§9 item 8). Nothing in the engine JSON is changed by this gate; it only delays the
class's activation.

### 4.2 SELL transaction (program lane) — one per exit decision, sent blind at the start of the tick slot

```
ix0  ComputeBudget.SetComputeUnitLimit                                   data 02 ‖ u32 LE limit
ix1  ComputeBudget.SetComputeUnitPrice                                   data 03 ‖ u64 LE µlamports/CU
ix2  OUR.sell_keep                     16 or 17 accounts = pump's sell list (§2.2), data 02 ‖ u64 LE tokens_to_keep ‖ u64 LE min_sol_out   (17 bytes)
ix3  <token_program>.CloseAccount      [seeded (w), hot (w), hot (s)]   data 09        — ONLY when tokens_to_keep == 0
ix4  System.Transfer (relay tip)       [hot (s,w), tip_account (w)]      data 02000000 ‖ u64 LE lamports
```
(the nonce-lane form prepends `AdvanceNonceAccount` and shifts every index by one; the v1 forms drop ix0–ix1: §4.0.)

- **Account list, built from the buy's list**: sell[0..8] = buy[0..8] with **ours at 5 and 6**; sell[8] = buy[9]
  (creator_vault); sell[9] = buy[8] (token_program); sell[10] = buy[10]; sell[11] = buy[11]; sell[12] = buy[14]
  (fee_config); sell[13] = buy[15] (fee_program); then, for a cashback coin only, our `user_volume_accumulator` =
  buy[13]; then `bonding_curve_v2` = buy[16] (r); then `buyback_fee_recipient` = buy[17] (**w**). Flags exactly as the
  §2.2 table: writable = {1, 3, 4, 5, 6, 8, uva, buyback}; signer = {6}; everything else read-only (the mint and the
  event authority are read-only — his marking them writable is unnecessary, E §E2).
- `tokens_to_keep = 0` for the study's exits (flip / hold5: "sell all", design doc §14 step 4; ENGINE `exit.base`).
- **`min_sol_out` [B1, B6]** — pump compares `min_sol_output` against the **net** payout, "the minimum quote amount
  the seller is willing to receive **after protocol and creator fees**" (D `SELL_V2` instruction-data table; the SDK
  2.0.0 client floors on `solCost − getFee(...)`, E §E11); T-S8c pins the on-chain comparison. Flooring on net is safe
  under either reading (if pump compared the gross output a net floor would only be looser). The bot computes:
  1. **Token amount `t`**: if the buy is already confirmed (LaserStream TradeEvent seen), `t` = the confirmed
     `token_amount`; if the sell is blind, `t = min_tokens_out` of the buy — the conservative lower bound, because the
     payout is monotone in the amount sold, so a floor priced for `min_tokens_out` holds for any larger fill.
  2. **Reserves**: if the buy is confirmed, the last LaserStream reserves (which include our fill); if blind, `R2` from
     §4.1 step 2 (the reserves projected through the trigger's buy and our own expected fill).
  3. **Gross and net**: `gross = floor(t · vs / (vt + t))` (pump's exact sell arithmetic, E §E3: exact on 3 of 3);
     `net = gross − ceil(gross · fee_bps / 10,000) − ceil(gross · creator_fee_bps / 10,000)` with the bps from the last
     TradeEvent (W §4; E §E3 fee arithmetic exact on 3 of 3; the SDK's `fee()` is the same `ceilDiv`, E §E11).
  4. **Floor**: `min_sol_out = floor(net × (10,000 − a) / 10,000)` where `a` is the allowance of the current attempt:
     `landing.sell_slippage_bps` on the first send, widened per landed `6003` up to `landing.sell_slippage_cap_bps` (§5.2
     [C1]); **never 0** (his choice, H §4; a zero floor is a template-builder assertion failure in the bot — the program
     forwards whatever it receives, T-S8g), and `a < 10,000` is asserted by the builder. The keys are defined in §4.5 and
     are fail-closed like the buy's; shadow mode records the blind projection against the realised net at the tick and
     reports the distribution from which they are set.
  A floor that fails on chain is `Custom(6003)` at `sell_keep`'s index: the position is intact, the bot re-prices from
  the freshest reserves with the next allowance and re-issues (§5.2 — the loop never stops while tokens remain).
- **ix3** only with keep 0 (§2.3). Sent to the account's owner program (`IncorrectProgramId` otherwise, T §6).
- **Lane** [design]: sells go on the **blockhash lane by default, no nonce**. Reasons: (a) a sell must not stay valid
  indefinitely — the position book re-issues an exit that has not landed, and a copy landing 100 slots late would sell
  at an unintended price; the 150-slot blockhash expiry is the bound (R §3b); (b) duplicates are already caught on
  chain (`TokenAccountAbsent` after a keep-0 winner, `NothingToSell` after a keep-N winner, §2.3) for base + priority
  fee on the limit each (5,000 lamports each while `landing.priority_fee_lamports.sell` is 0, E §E13), and his sells
  go out as only 1–3 copies (`CLAUDE.md` §4); (c) a nonce pool would bound the number of exits in flight; (d) unlike a
  buy, a sell copy can never create a position — a stale copy finds the old address closed (214) or, on a re-entry with
  a new seed, a different address (§2.3), so the double-fill hazard of §1 does not exist on the sell side. The nonce
  form stays available per template if the landing test shows duplicate sell landings cost more than the nonce
  contention does; the program does not care which lane is used.
- **Size**: 19 accounts (21 with the nonce lane, 20 with a cashback accumulator), 5 instructions:
  65 + 3 + 1 + 19 × 32 + 32 + 81 = **790 bytes** (re-added by the round-1 reviewer).
- **Timing**: sent at the start of slot s+1 for the flip (design doc §13) — **no earlier than the first stream message
  of the tick slot** [design]: a transaction handed to the leader during slot s+1 cannot be included in slot s, so the
  sell can never execute in the buy's own slot; a wall-clock-timed send that beat the stream could. If the buy has not
  landed yet the sell lands first and fails at S6 (`TokenAccountAbsent`) for base + priority fee; the bot re-issues
  once the buy is confirmed (§5.2). A `not_before_slot` argument in `sell_keep` was considered and rejected: it would
  change the proven 17-byte shape for a condition the send rule already guarantees [design].

### 4.2b FALLBACK SELL — no program, explicit amount [B2]

```
ix0  ComputeBudget.SetComputeUnitLimit                                   data 02 ‖ u32 LE limit
ix1  ComputeBudget.SetComputeUnitPrice                                   data 03 ‖ u64 LE µlamports/CU
ix2  PUMP.sell                         the same 16 or 17 accounts as §4.2, same flags, data 33e685a4017f83ad ‖ u64 LE amount ‖ u64 LE min_sol_output   (24 bytes, W §5.1)
ix3  <token_program>.CloseAccount      [seeded (w), hot (w), hot (s)]   data 09        — ONLY when amount == the whole confirmed balance
ix4  System.Transfer (relay tip)
```

- `amount` = the position book's confirmed balance of the seeded account: the buy's TradeEvent `token_amount` (equal to
  the seeded post balance, W §6) minus any amount already sold by a landed keep-N copy; if the book is in doubt the
  bot reads the account (`getAccountInfo`, `data[64..72]`) before building. A stale amount fails inside pump with
  `6023 NotEnoughTokensToSell` (E §E9) or leaves dust that a later standalone `CloseAccount` sweep cannot close
  (`NonNativeHasBalance`, T §6) — so the bot builds from a confirmed number, never a projection.
- `min_sol_output` = the §4.2 floor with `t = amount`, the freshest reserves and the current allowance (§5.2).
- This template needs nothing from our program and survives every failure class of §5.2 that is not pump's own; it is
  the exit of last resort and the exit for every non-blind tick a bot may choose to run without the program. Size:
  18 keys, 5 instructions → 65 + 3 + 1 + 18 × 32 + 32 + 88 = **765 bytes**.

### 4.3 MIGRATED SELL — top-level `PumpSwap.sell`, out of this program's scope, specified here [B9]

Trigger: `Custom(6005)` at `sell_keep`/`pump.sell`, or the position book seeing `BondingCurve.complete` (byte 48,
E §E9) flip. The curve's liquidity moves to the canonical PumpSwap pool; a curve sell can never succeed again
(H §1.3: 30 × `6005` on his 0x07). Source of the contract: the SDK pump.fun ships, `@pump-fun/pump-swap-sdk@1.20.0`
(E §E12; SWAP-SDK files in `program/facts/`), consistent with the official doc's account counts (D
`BREAKING_FEE_RECIPIENT`: 24 non-cashback / 26 cashback) and with his own 0x09 route (26 accounts, `target_system.json`).

```
ix0  ComputeBudget.SetComputeUnitLimit                                   data 02 ‖ u32 LE limit
ix1  ComputeBudget.SetComputeUnitPrice                                   data 03 ‖ u64 LE µlamports/CU
ix2  [PAMM.extend_account]             [pool (w), hot (s,w), system_program (r), amm_event_authority (r), PAMM (r)]   data ea66c2cb96483ee5   — ONLY if pool.data_len < 300 (SWAP-SDK withFixPoolInstructions, POOL_ACCOUNT_NEW_SIZE = 300)
ix3  [ATA.CreateIdempotent]            [hot (s,w), wsol_ata (w), hot (r), WSOL (r), system_program (r), TOKEN (r)]      data 01              — ONLY if hot's WSOL ATA does not exist (ATA-SRC: enum index 1, six accounts)
ix4  PAMM.sell                         24 or 26 accounts (below)          data 33e685a4017f83ad ‖ u64 LE base_amount_in ‖ u64 LE min_quote_amount_out   (24 bytes)
ix5  TOKEN.CloseAccount                [wsol_ata (w), hot (w), hot (s)]   data 09   — unwrap: the SDK closes the WSOL ATA when quote == WSOL (E §E12)
ix6  [<base_token_program>.CloseAccount] [seeded (w), hot (w), hot (s)]  data 09   — when base_amount_in == the whole confirmed balance
ix7  System.Transfer (relay tip)
```

`PAMM.sell` accounts (AMM-IDL `sell`, 21 named accounts, then the SDK's remaining accounts; flags per the IDL):

| # | name | flags | value |
|---|---|---|---|
| 0 | pool | w | `PDA(PAMM, ["pool", u16 LE 0, PDA(PUMP, ["pool-authority", mint]), mint, WSOL])` — the canonical pump pool (SWAP-SDK `canonicalPumpPoolPda`; a SOL curve's `quote_mint` is the zero key and the pool is quoted in WSOL) |
| 1 | user | s, w | `hot` |
| 2 | global_config | r | `PDA(PAMM, ["global_config"])` = `ADyA8hdefvWN2dbGGWFotbzWxrAvLW83WG6QCVXvJKqw` (live: owner PAMM, 949 bytes, E §E12) |
| 3 | base_mint | r | the coin |
| 4 | quote_mint | r | `WSOL` |
| 5 | user_base_token_account | w | **`seeded`** (the SDK reads the user's base account from state; nothing constrains it to an ATA) |
| 6 | user_quote_token_account | w | `ATA(WSOL, hot, TOKEN)` — created by ix3 when missing, closed by ix5 |
| 7 | pool_base_token_account | w | `Pool.pool_base_token_account` (byte 139 of the pool account, E §E12) |
| 8 | pool_quote_token_account | w | `Pool.pool_quote_token_account` (byte 171) |
| 9 | protocol_fee_recipient | r | one of `GlobalConfig.protocol_fee_recipients` (byte 57, 8 keys; the reserved list at byte 418 when `Pool.is_mayhem_mode`) — **read from the AMM's global config, not from the curve doc's list: the live AMM list differs by one key** (E §E12 addendum) |
| 10 | protocol_fee_recipient_token_account | w | `ATA(WSOL, protocol_fee_recipient, TOKEN)` |
| 11 | base_token_program | r | the coin's owner program (`TOKEN22` / `TOKEN`) |
| 12 | quote_token_program | r | `TOKEN` |
| 13 | system_program | r | `1111…` |
| 14 | associated_token_program | r | `ATA` |
| 15 | event_authority | r | `PDA(PAMM, ["__event_authority"])` = `GS4CU59F31iL7aR2Q8zVS8DRrcRnXX1yjQ66TqNVQnaR` |
| 16 | program | r | `PAMM` |
| 17 | coin_creator_vault_ata | w | `ATA(WSOL, coin_creator_vault_authority, TOKEN)` |
| 18 | coin_creator_vault_authority | r | `PDA(PAMM, ["creator_vault", Pool.coin_creator])` (`Pool.coin_creator` at byte 211) |
| 19 | fee_config | r | `PDA(PFEE, ["fee_config", PAMM])` = `5PHirr8joyTMp9JMm6nW7hNDVyEYdkzDqazxPD7RaTjx` (live: owner PFEE, 4,097 bytes) |
| 20 | fee_program | r | `PFEE` |
| 21–22 | *(cashback pools only, `Pool.is_cashback_coin` byte 244)* | w, w | `ATA(WSOL, PDA(PAMM, ["user_volume_accumulator", hot]), TOKEN)` then `PDA(PAMM, ["user_volume_accumulator", hot])` — **ours** |
| 21 / 23 | pool_v2 | r | `PDA(PAMM, ["pool-v2", mint])` (the SDK adds it whenever `Pool.coin_creator ≠ default`, always true for a graduated pump pool) |
| 22 / 24 | buyback_fee_recipient | r | one of `GlobalConfig.buyback_fee_recipients` (byte 643; the same eight as D `FEE_RECIPIENTS`) |
| 23 / 25 | buyback_fee_recipient_token_account | w | `ATA(WSOL, buyback_fee_recipient, TOKEN)` |

- `base_amount_in` = the confirmed balance (§4.2b rule); `min_quote_amount_out` = the SDK's `sellBaseInput` floor
  (E §E12): `quote_out = floor((quote_reserve + Pool.virtual_quote_reserves) · base / (base_reserve + base))` with the
  reserves = the two pool token accounts' balances, minus `ceil(quote_out · lp_bps / 10,000)`, the protocol and the
  coin-creator fee (each `ceil`; live `GlobalConfig`: lp 20, protocol 5, creator 5 bps — but the AMM's fee program holds
  market-cap tiers too, so the bot takes the bps from the pool's last `TradeEvent`/fee CPI, never a constant), times
  `(10,000 − a) / 10,000` with the same allowance ladder as §4.2 (§5.2); the AMM rejects a miss with `6004 ExceededSlippage`
  (AMM-IDL). The floor is NET of fees, like the curve's.
- Everything the template needs is read from three accounts (`Pool`, AMM `GlobalConfig`, the mint's owner) plus the
  hot key; no state of ours. The seeded account is closed by ix6 only when the whole balance is sold; ix5 always closes
  the WSOL ATA so the SOL is unwrapped back to `hot` in the same transaction.
- Size: 26 keys (28 cashback), 8 instructions → ≈ 1,046 (≈ 1,110) bytes, computed — T-M1 records the exact figure.
- Until T-M1 (§6.4) has passed against the real PumpSwap binary and a real completed-curve pool, a migrated position
  is exited by the operator by hand and the bot raises an alarm on every `6005`; that gate is recorded for
  `docs/DECISIONS.md` in §9 (outside this task's write scope). Once T-M1 has passed, the §5.2 loop drives this template
  exactly as it drives the curve templates (a `6004` is the AMM's `6003`).

### 4.4 Numbers carried from him into the templates [measured, H §5.3; design doc §9]

Tip constants: 1,000,000 lamports (node1 sell), 1,100,000 (buy), 110,000 (Jito sell), 1,500,000, 100,000 — each
relay accepts only transfers to one of its own published tip accounts, chosen at random per copy; the engine JSON
carries `landing.tips_lamports { buy 1,100,000, sell 1,000,000, jito_sell 110,000 }` and `landing.relays
[helius_sender_fra, jito_fra]` (E §E13). Fee identity: `fee = 5,000 × signers + ceil(cu_price × cu_limit / 1e6)`
(11,277 of 11,277; E §E1 reproduces it). Bids are a budgeted share of the class edge, never an open auction (design doc
§9).

### 4.5 The engine-JSON keys these templates read — and who adds them [B5, B6, B7, C1]

`CLAUDE.md` §3.3: "every rule that moves money comes from the study's results file, not from a hand-typed constant".
`FINAL_MATH_ENGINE.json` (dated 2026-09-17 15:00) carries `classes[].size_sol`, `max_fill_position`, `exit`,
`exit.protect.timeout_slots`, `landing.relays`, `tips_lamports`, `priority_fee_lamports` — and **none** of the keys below
(E §E13: the grep for slippage / allowance / tracked / deadline returns nothing). They must be added to the file by the
engine owner (the study/engine session that owns `research/docs/study_final/results/`) before Phase 2 reads it.

**Fail-closed rule, stated precisely [C1]**: the bot checks the **complete** key set — buy-side and sell-side — **before it
opens any position**, and refuses to build a real-SOL BUY while any key is missing or fails its constraint; a position can
therefore never exist without a complete sell policy. Keys are read at load time and pinned to each open position for its
lifetime; a later reload that removes or breaks a key stops **new buys only** — the exit loop of every open position keeps
the values it was opened with. Shadow mode needs no allowance keys: it is the measurement that fills them.

| key | used by | value / who sets it | source of the value / constraint |
|---|---|---|---|
| `landing.deadline_offset_slots` | §4.1 ix3, §4.1b | **8** — written now by the engine owner | his 0x1c deadline = landing slot + 7/8 in 5,278 of 5,505 (H §1.2); the upper value chosen [design] |
| `classes[].tracked_min` | §4.1 ix3 | **1** for lane W classes, **0** for lane C classes — written now | design doc §4 ("the bot sets `tracked_token_min = 1`"); lane C at 0 until §8 Q-H5 is settled in shadow |
| `landing.buy_slippage_bps` | §4.1 ix6 step 3, §4.1b | set from the shadow-mode distribution of `1 − fill / t_quote` on the acting classes at position 1 (the engine owner declares the quantile before looking, per `CLAUDE.md` §7 study discipline); **absent until then** | the allowance covers the trigger's side wallets and rounding (§4.1); his own gaps on the three decoded buys were 1.3%, 12.6% and 17.5% (E §E3, W §6) — a range, not a rule |
| `landing.sell_slippage_bps` | §4.2 step 4 (first send), §4.2b, §4.3 | set from the shadow distribution of `1 − realised_net / projected_net` at the tick; **absent until then**; constraint `0 < value < 10,000` | same discipline |
| `landing.sell_slippage_widen_bps` **[C1]** | §5.2 (added to the allowance after each landed `6003`) | set from the shadow distribution of the slot-to-slot drop of the net payout on positions whose first tick fails (declared quantile); **absent until then**; constraint `> 0` | the floor must be able to follow a falling price faster than one re-price per slot can |
| `landing.sell_slippage_cap_bps` **[C1]** | §5.2 (the allowance never exceeds it) | engine owner; constraint `sell_slippage_bps ≤ cap < 10,000` (the builder rejects a floor of 0) | bounds what a sandwich can take from a forced exit; the study's exits are unconditional sells, so the cap must be the widest floor the engine owner is willing to accept, not a stop |
| `landing.sell_retry_max_attempts` **[C1]** | §5.2 (fast → slow phase) | engine owner; constraint `≥ 2` | the fast phase's cost is one landed failure per slot at `5,000 + priority` lamports; the slow phase caps that spend while never stopping |
| `landing.sell_retry_slow_interval_slots` **[C1]** | §5.2 (slow-phase cadence) | engine owner; constraint `≥ 1` | — |
| `landing.cu_limit_buy`, `landing.cu_limit_sell`, `landing.cu_limit_amm_sell` | §3 | **100,000 / 100,000 / 150,000** provisional, replaced by 1.33 × the harness measurements of §6.5 (written from `program/tests/results/cu.md`) | §3 table; his limits (H §1.1, §3.4) |

The values that exist today (`size_sol` 1.0, `max_fill_position` 1, `exit.base` flip/hold5, `exit.protect.timeout_slots`
90, `protect.lead_sell` / `creator_sell` true, tips, relays, `priority_fee_lamports` 0/0) are read as they are (E §E13),
**with `timeout_slots` read as what the engine file says it is: an interrupt that sells** (ENGINE `.md` §3: "the protect rule
is the only interrupt"; design doc §14 step 1: "slot ≥ entry + 90 → SELL now") — §5.2. Operational cadences that move no
money (the orphan-sweep interval of §5.1c, stream-gap thresholds) live in the bot's own config, not in the engine file.

---

## 5. Failure semantics — what each failure costs, and the position state after it

Runtime rules [R §5, §7, §8]: the base fee (5,000 per signature) and the priority fee on the CU **limit** are charged
whenever a transaction is **included** in a block, success or failure; all other state changes revert on failure,
including a tip transfer anywhere in the transaction and the `CreateAccountWithSeed`; a nonce is advanced on any
included landing; a transaction that never lands (dropped) costs nothing. Indices below are those of the **default**
rows of §4.0 (BUY legacy nonce lane, SELL legacy blockhash lane); the classifier maps them through the build-time
record for every other row.

### 5.1 BUY (nonce lane) — every failure is "not opened", and the nonce decides what the bot may do next

| what happened | charged | tip | nonce | position |
|---|---|---|---|---|
| landed, `meta.err == null` | base + priority | paid | advanced | **opened**: tokens in `seeded`, amount = TradeEvent `token_amount` |
| never included: nonce already advanced by the winning copy, or a relay dropped it | nothing | — | unchanged (or advanced by the winner) | not opened by this copy — but "never included" is a verdict only §5.1b may pronounce, from the nonce account |
| dropped at nonce validation (nonce used, authority not signed, account missing) | nothing (R §8 "dropped, no fees") | — | — | not opened |
| `FeesOnly`: fee payer valid but account loading failed (`ProgramAccountNotFound`, v1 `MaxLoadedAccountsDataSizeExceeded`) | base + priority | — | advanced | not opened — **intent dead** |
| guard `211 DeadlinePassed` at ix3 | base + priority on the **limit** (DECISIONS #34) | reverted | advanced → **every other copy of this intent is dead** | not opened; the intent is over (no re-issue: the deadline is the study's landing window) |
| guard `212 TrackedNotHolding` at ix3 | base + priority | reverted | advanced | not opened. Their buy has not landed yet, or they sold. **Re-issue at most once** as a **new intent** (new nonce, new seed), only after LaserStream confirms their buy landed and while `slot ≤ deadline − 2`; otherwise drop the intent |
| guard `213 BadTokenAccount` / `216 DeadlineTooFar` / `203` / `201` / `202` at ix3 | base + priority | reverted | advanced | not opened — **template bug: stop the lane, alarm** (a 213 stream would otherwise masquerade as "their buy did not land") |
| guard `215 TokenAccountFrozen` at ix3 | base + priority | reverted | advanced | not opened; the coin's tracked account is frozen — drop the intent, alarm (pump mints do not freeze; T §6) |
| `Custom(0)` at ix4 (`AccountAlreadyInUse`) **[C2]** | base + priority | reverted | (that copy's nonce advanced) | not opened by **this** copy — and on our lane this is **not routine**: it can only happen if two copies of one intent were signed against different nonces (a builder bug: the second copy is then a live second-fill risk once the first position's flip closes the account, §1) or a seed was reused while its old account still exists. **Stop the buy lane, alarm, audit the intent's copies with `getSignatureStatuses` (§5.1b step 4) before any nonce of that intent is reused** |
| ix5 `InitializeAccount3` error (`NotRentExempt`, `InvalidAccountData` on an extension-carrying mint) | base + priority | reverted | advanced | not opened — template bug (rent read stale, or the detector's mint filter failed): alarm |
| ix6 pump `6042` slippage | base + priority | reverted | advanced | not opened. Someone filled ahead of the projected position: **no re-quote, no chase** — the study's edge is at position ≤ 1 (ENGINE `max_fill_position`); the intent is over |
| ix6 pump `6040`/`6041` (not enough SOL), `6005` (complete), Anchor 2xxx/3xxx, `6062`/`6074`/`6057`, lane C `6019`/`6030` (creator), `6020`/`6021` | base + priority | reverted | advanced | not opened — budget / venue / template bug: alarm; `6005` marks the coin migrated in the book |
| `ComputationalBudgetExceeded` (limit too low) | base + priority | reverted | advanced | not opened — raise `landing.cu_limit_buy` from the measurement (§6.5); alarm |

### 5.1b Closing an intent out — the nonce account is the ground truth [C3]

Definitions: `N` = the durable-nonce value the intent's copies were signed against (their `recent_blockhash`);
`nonce_now` = the value currently stored in the nonce account, bytes 40..72 of its 80-byte state (E §E17), read from
LaserStream (our nonce accounts are on the include list; every change arrives with the signature of the transaction that
made it) or from `getAccountInfo(nonce)`. Facts the procedure rests on: a nonce transaction is valid iff `nonce_now ==` its
`recent_blockhash` (`verify_recent_blockhash`, E §E17; R §8 validation flow item 3); **every** included transaction on the
nonce rewrites `nonce_now`, whether its execution succeeded or failed (R §8: "the nonce is still advanced and fees are
still collected"); two transactions on one nonce cannot land in the same block (R §8 item 1); a transaction dropped at
validation changes nothing (R §8). The builder invariant of §4.1 makes the intent's copies the **only** transactions ever
signed against `N`.

**Round 2's rule** ("when the deadline slot has passed, confirmed on LaserStream, without any copy landing, the bot advances
the nonce itself and reuses it") is withdrawn: a stream gap over the eight-slot window hides an included copy, and a
recent-blockhash advance succeeds whether or not the intent landed, so the bot could return the nonce to the pool and close
the intent while the tokens sit in `seeded` with no book entry. The replacement:

1. **Trigger**: the bot's slot clock passes `deadline_slot` for an intent with no landing recorded (or the bot wants to
   cancel an intent early — same procedure).
2. **Read the nonce**: if `nonce_now ≠ N` → a copy of this intent was included → step 5.
3. **Reclaim**: send `RECLAIM` (§4.0) = one `AdvanceNonceAccount(nonce, authority = hot)`, fee payer `hot`,
   **`recent_blockhash = N`** — a durable-nonce transaction on the intent's own nonce. This is what makes it a proof and not
   a guess: it validates only while `nonce_now == N`, i.e. only if no copy has been included; and it cannot share a block
   with a copy. Cost 5,000 lamports, 150 CU (§3).
4. **Wait for the nonce account to change** (LaserStream; or `getAccountInfo(nonce)` every slot if the stream is degraded).
   The signature that changed it is `RECLAIM`'s → **no copy was ever included**: intent dead, not opened, the nonce goes
   back to the pool with its new value, and any copy still queued at a relay is now dropped free at validation. The
   signature is one of the intent's copies → step 5. Nothing changes for `bot.reclaim_wait_slots` (config) → re-send the
   same `RECLAIM` bytes (idempotent: a second landing on `N` is impossible; a duplicate is `AlreadyProcessed`). While
   `nonce_now == N` the intent is **neither dead nor opened** — the nonce is not reused and the book is not touched.
5. **A copy was included**: `getSignatureStatuses([every copy signature of the intent], searchTransactionHistory: true)`
   (≤ 256 signatures per call, E §E17; the bot signed every copy, so it holds every signature). Exactly one has a status
   (the nonce admits one landing). `err == null` → **opened**: read the fill (`getTransaction` with
   `maxSupportedTransactionVersion: 1` for the TradeEvent `token_amount`, or `getAccountInfo(seeded)` `data[64..72]`),
   book the position with entry slot = that status's `slot`, and start the exit loop of §5.2 at once if its tick has
   passed. `err ≠ null` → not opened (one of the §5.1 rows) → dead. Either way the nonce already holds its advanced value
   and returns to the pool.
6. **Stream-gap rule**: whenever LaserStream reports a gap or a reconnect (monitored per `CLAUDE.md` §3.6) that overlaps
   `[trigger_slot, deadline_slot + 1]` of an intent, "no landing seen" is not evidence: steps 2 and 5 run before any
   decision, and the position book is not updated from the stream for that window. The nonce account decides in every
   case; LaserStream is only the fast path to the same answer.

A nonce in steps 3–4 is "in reclaim" and not available; the pool (2–8 accounts, §4.1) is sized with that in mind (he keeps
4, design doc §5(c)). The cost of the deadline-to-reclaim window is unchanged from round 2: a copy that lands inside it
fails 211 and pays the priority fee on the limit — and it advances the nonce, which is exactly what step 5 detects.

### 5.1c The orphan sweep — the safety net behind §5.1b and §5.3 [C3]

At start-up and every `bot.orphan_sweep_interval_s` (config, default 60 s — an operational cadence, not an engine rule; his
own standalone close sweeps run 25–33 slots after a sell, H §1.1): `getTokenAccountsByOwner(hot, {programId: TOKEN22})`
and `getTokenAccountsByOwner(hot, {programId: TOKEN})` with `jsonParsed` (E §E17) list every token account `hot` owns.
For each account returned: known to the book → its `tokenAmount.amount` must equal the book's balance (a mismatch is an
alarm and a reconciliation read); **unknown to the book → alarm**, then: `amount > 0` → an orphaned position: book it
retroactively (mint and owner from the parsed data; entry slot = the earliest entry of `getSignaturesForAddress(seeded)`,
the address being unique to its intent) and start the exit loop immediately with the fallback template (§4.2b, `amount` =
the balance read); `amount == 0` → a SWEEP (§4.0: `[CB limit 50,000, CloseAccount, tip]`, his `standalone_cleanup`,
H §3.3) to recover the rent. The reverse check runs in the same pass: `getMultipleAccounts` of every book position's
seeded account; one that is absent on chain while no sell of ours landed is the §5.2 214 (c) case (alarm — only the owner
can close a token account, T §6, so a missing account means the book missed our own landed sell). The sweep exists so
that no failure of the primary paths — a restart mid-intent, a corrupted book, a bug in §5.1b — can leave tokens in an
account no code is looking at; it is not a substitute for them.

### 5.2 SELL — every outcome, the position state, and the exit loop [B2, B3, C1]

Per attempt on the default lane the cost of a failure is `5,000 + ceil(cu_price × cu_limit / 1e6)` — 5,000 lamports
while `landing.priority_fee_lamports.sell` is 0 (E §E13) — and duplicate blockhash-lane copies each pay it.

| what happened (at `sell_keep`, ix2) | charged | tip | position | bot action |
|---|---|---|---|---|
| landed, `meta.err == null` | base + priority | paid | **closed** (keep 0, account closed by ix3) or reduced to `keep` | done — the loop ends |
| never included (expired, dropped, `AlreadyProcessed`) | nothing | — | still open | the loop's next send (below); the allowance does not widen (nothing on chain said the price moved) |
| `Custom(6003)` (pump: `min_sol_out` not met) | base + priority | reverted | still open, tokens intact | **re-price from the freshest reserves with the next allowance** (`n6003 += 1`, below) and keep sending; **never a stop** |
| `214 TokenAccountAbsent` | base + priority | reverted | **either** closed by an earlier landed copy of ours **or** the buy has not landed | **reconcile from the position book, never from the code**: (a) a keep-0 sell of ours is confirmed landed → the position is closed, this was the loser: done; (b) the buy is not yet confirmed → the intent's existence is decided by §5.1b (nonce account + signature statuses), not by this code: if it lands, keep sending; if the intent is dead, there is nothing to sell; (c) the buy is confirmed landed and no sell of ours landed → the book and the chain disagree: read the account (`getAccountInfo`); balance > 0 → fallback template (§4.2b) with that balance, alarm; absent → mark closed, alarm (only the owner can close it: the book missed our own sell) |
| `223 NothingToSell` | base + priority | reverted | balance ≤ keep | reconcile as for 214: with keep 0 this means the account exists with balance 0 (a keep-N copy landed earlier, or a sweep is owed): SWEEP it (§5.1c), alarm if the book did not predict it |
| `213 BadTokenAccount` / `215 TokenAccountFrozen` / `203` / `204` / `221` / `222` / `201` / `202` | base + priority | reverted | still open | **persistent — every further send of this position uses the fallback template (§4.2b), alarm**; 215 will fail the fallback too (the tokens are frozen): the loop degrades to the slow phase and keeps alarming until the operator pauses it |
| `Custom(6005)` (pump: curve complete) | base + priority | reverted | still open on the **AMM** | the loop continues with the §4.3 template once T-M1 has passed; before that the loop only alarms on its slow cadence and the operator sells by hand (§4.3) |
| `Custom(6062)` / `6074` / `6057` / `6072` / `6073` / `2006` (pump / Anchor: account list wrong) | base + priority | reverted | still open | template bug: fix the list, alarm; the fallback uses the same list, so an operator check precedes it — the loop keeps sending on the slow cadence meanwhile |
| any non-`Custom` `InstructionError` at ix2 | base + priority | reverted | still open | program bug or CU: alarm; **fallback template from the next send** (it needs no program) |
| ix3 `CloseAccount` error after a successful `sell_keep` (`IncorrectProgramId`: wrong token program in the template; `NonNativeHasBalance`: impossible with keep 0 on a refused-extension-free mint) | base + priority | reverted | **the sell reverted with it** — tokens still held | next send **without** the `CloseAccount` (fix the template), alarm; SWEEP the empty account later |

**The exit loop [C1]** — one loop per open position; it replaces round 2's "loop-breaker", which read
`exit.protect.timeout_slots` as a retry cutoff and would have stopped selling at the very slot the engine says to sell.

- **Triggers** — any one starts the loop; later ones only raise the alarm level: (i) the base tick (`flip`: the first
  stream message of slot s+1; `hold5`: slot s+5 — ENGINE `classes[].exit.base`; design doc §14 step 3); (ii) a protect
  interrupt: the lead wallet or the creator sold ≥ 0.5 SOL in the last completed slot (ENGINE `exit.protect.lead_sell` /
  `creator_sell`; design doc §14 step 1); (iii) **the timeout interrupt: `slot ≥ entry + exit.protect.timeout_slots`
  (90)** — a SELL trigger like the other two (design doc §14 step 1: "slot ≥ entry + 90 → SELL now"; ENGINE `.md` §3: "the
  protect rule is the only interrupt"), with the **full retry policy from that slot on**; a position whose loop is already
  running when it crosses entry + 90 gets alarm level 3 ("past its protect timeout, still open") and nothing else changes.
  The migration signal (`BondingCurve.complete`, or 6005) switches the venue (§4.3) inside the same loop.
- **State per position**: `n6003` (landed `6003`/`6004` count, starts at 0), `sends` (copies sent so far), `phase ∈ {fast,
  slow}`, `template ∈ {sell_keep, fallback, amm}`.
- **Pricing of every send**: allowance `a = min(landing.sell_slippage_bps + n6003 × landing.sell_slippage_widen_bps,
  landing.sell_slippage_cap_bps)`; floor = §4.2 step 4 with `a`, on the freshest reserves the bot has (the blind projection
  `R2` is used only for the first send, before the fill is confirmed); `a < 10,000` and floor > 0 are builder asserts. The
  allowance widens only when the chain says the price moved (`6003` on the curve, `6004` on the AMM) — never on
  non-inclusion, which is a relay-health problem and raises its own alarm in the landing engine.
- **Template of every send**: sends 1 and 2 use `sell_keep` (§4.2) — the blind tick and its immediate re-issue, the only
  sends that may precede the confirmed fill; from send 3 on, the fallback (§4.2b) whenever the amount is confirmed (the
  book's TradeEvent `token_amount`, else a `getAccountInfo(seeded)` read — never a projection), and `sell_keep` again
  while it is not; any persistent code at `sell_keep`'s index (table above) moves the position to the fallback from the
  next send regardless; `6005` moves it to the AMM template (§4.3) once T-M1 has passed.
- **Cadence**: **fast phase** — one send at every slot boundary while no sell of ours has landed (a fresh blockhash-lane
  copy, re-priced each time; earlier copies still in flight are harmless: the first to land wins and the rest fail 214 for
  5,000 lamports each, §2.3); when `sends ≥ landing.sell_retry_max_attempts` → **slow phase** — one send every
  `landing.sell_retry_slow_interval_slots` slots, same pricing rule, alarm level 2 at the transition and repeated on every
  slow send. **The slow phase has no end.** Cost bound for the engine owner's choice of the interval `M`: at ≈ 9,000–10,300
  slots per hour (400–350 ms slots, `CLAUDE.md` §3.2) and 5,000 lamports per landed failure, a stranded position spends at
  most ≈ `51,500,000 / M` lamports per hour in the slow phase (≈ 0.005 SOL/h at `M = 10`) — small against the value it
  protects.
- **The loop ends only when** (i) a sell of ours lands leaving `balance ≤ tokens_to_keep` — with keep 0 the account is
  closed by ix3 (or by a SWEEP if the close had to be dropped from the template) — confirmed from LaserStream or from
  `getSignatureStatuses` / `getAccountInfo`; (ii) the position is found not to exist: §5.1b says no copy of the buy landed,
  or the 214 (c) reconciliation finds the account absent; (iii) the operator pauses it through the kill switch
  (`CLAUDE.md` §3.3 item 6), which the TUI shows as a paused position. **Nothing else ends it** — not the timeout, not a
  retry count, not `213`/`215`/`6005` (they change the template and the cadence). No position leaves the automatic exit
  loop while `getAccountInfo(seeded).amount > 0` except by the operator's hand.
- **Alarm levels** (all are metrics events, `CLAUDE.md` §3.3 item 7): 1 — two consecutive `6003`; 2 — the slow phase;
  3 — the timeout interrupt on a running loop; 4 — `215` / `213` / a template code; 5 — `6005` before T-M1 has passed.
- **Phase-1 proof**: T-X1 (§6.4) drives a `6003` loop across the timeout and asserts that a widened send lands after
  entry + 90; the loop's control logic itself is Phase-2 bot code with its own unit tests (§6.1), fed by these
  transactions.

### 5.3 Rule for the position book [design, C2, C3]

**A position is opened iff a copy of its BUY is in a block with `meta.err == null`** — learnt from LaserStream (the fast
path), from `getSignatureStatuses` on the intent's copy signatures (§5.1b step 5), or from the orphan sweep (§5.1c) — and
its size is the TradeEvent's `token_amount` = our seeded account's post balance (W §6: equal on his landed buys). No
error code opens or closes a position by itself; codes only explain cost and choose the next action. **An intent is dead
iff the nonce account proves it** (§5.1b: the reclaim advance landed on the intent's nonce, or the one included copy has
`err ≠ null`); stream silence proves nothing. Every BUY is on the nonce lane, so a landed guard abort (211/212/213/215/216)
advances the nonce and kills every other copy of the intent — there is no lane on which "this copy only" fails while
others may still land (round 2's blockhash-lane sentence is withdrawn with the lane, [C2]). A position is closed iff a sell
of ours landed leaving `balance ≤ keep` (confirmed the same three ways), or the account is found absent with the
reconciliation of §5.2 214 (c).

---

## 6. Test plan (the Test phase implements it; nothing here moves real SOL)

Harness choice [S §0, §5]: **Mollusk 0.15.1** for instruction-level tests with pinned CU (`Check::compute_units`,
`Check::account(..).data_slice(offset, bytes)`, `Check::account(..).closed()` — builder names verified in E §E7);
**LiteSVM 0.16.0** for end-to-end transactions (signatures, durable nonce, compute-budget instructions, the v1
envelope, fee payer, inner instructions with the TradeEvent). If the 3.7 GB box cannot compile LiteSVM's tree (387
crates incl. zk), keep Mollusk-only here and run the transaction tests on the Frankfurt box (S §9 Q3). Compile the
tests crate **alone**, `cargo test --jobs 2 -p <tests-crate>`, one compile at a time, peak RSS recorded in
`BUILD_LOG.md`.

**Correction to the task statement** [E §E3]: the buy-side reference is the **IDL quote formula**, which matches pump's
`token_amount` exactly on 3 of 3 decoded buys; `studylib.buy_tokens` (`vt − (vs·vt)//(vs + s_net) − 1`) is a study
approximation **thousands of raw units above** the fill (8,408 / 27,433 / 4,644), so "== studylib within 1 unit" would
fail on every buy and is not asserted; the tests record the studylib gap instead. On sells, `studylib.sell_sol`
(`vs − (vs·vt)//(vt + t)`) is exactly +1 lamport over pump's `floor(t·vs/(vt+t))` on 3 of 3, so "== studylib − 1" is
asserted to the unit.

### 6.1 Host unit tests (`cargo test --jobs 2`, no SVM)

Program crate:
- Constants: decode `6EF8rr…`, `Tokenkeg…`, `TokenzQd…` from base58 in the test and assert equality with the embedded
  byte arrays; assert `SELL_DISCRIMINATOR == sha256("global:sell")[..8]` (W §2).
- Dispatch: empty data → 201; `[0x03]` → 202; `[0x01; 16]` and `[0x01; 18]` → 201; same for `0x02`.
- Field parsing: a 17-byte `guard` with `deadline = 0x1122334455667788`, `tracked_min = 0x8877665544332211` decodes
  each field at its offset; same for `sell_keep` (`keep`, `min_sol_out`).
- Classifier (§2.0), on synthetic byte arrays: exactly-165 legacy account → `Ok`; 166/182 Token-2022 with
  `data[165] == 2` → `Ok`; 182 with `data[165] == 1` → `Bad`; 355 → `Bad`; 164 → `Bad`; wrong mint / wrong owner →
  `Bad`; state 0 → `Bad`; state 2 → `Frozen`; state 3 → `Bad`; legacy with 182 bytes → `Bad`; lamports 0 + data_len 0
  → `Absent`; lamports 0 + data_len 165 → `Bad`; lamports > 0 + data_len 0 → `Bad`; amount at 64..72 read correctly.
- `sell_keep` S7: `keep == amount` → 223, `keep > amount` → 223, `keep == amount − 1` → sell_amount 1.
- `guard` with `tracked_min == 0` and zero accounts returns `Ok` **on the host** because `Clock::get()` yields slot 0
  there (P §5) — so the host can only prove the `tracked_min == 0` short-circuit and the pure functions; **the deadline
  and the CPI cannot be unit-tested on the host** (P §5, §4: `invoke_*` is a no-op off-chain). They are §6.3–6.4.
- Sell data construction: `data24 == 33e685a4017f83ad ‖ amount ‖ min` for a known pair (W §5.1's bytes:
  `618e84b3d4010000` for 2,013,056,503,393 and eight zero bytes).

Bot crate (Phase 2; listed here because they pin contracts this spec defines) [C1, C2, C3, C4]:
- Intent builder: an intent holds exactly one nonce value and one seed; signing a second copy against a different nonce is
  a hard error; a BUY whose `recent_blockhash` is not a durable nonce from the pool is refused; a seed present in the
  persisted used-seed set is refused, including after its account was closed (§4.1).
- Deadline asserts: `deadline_slot > bot_slot` and `≤ bot_slot + 64`; `deadline_slot = trigger_slot + 8`.
- Sell floor asserts: floor > 0; allowance `a < 10,000`; `a = min(s0 + n6003 × w, cap)` for `n6003 = 0..cap` (§5.2); the
  fallback refuses a projected amount (only a confirmed one).
- Engine keys (§4.5): with any key missing or violating its constraint the buy builder refuses; an open position keeps
  the values it was opened with across a reload that removes a key.
- Exit loop (§5.2), on a scripted chain stub: the timeout at entry + 90 **starts** a sell (a position opened with no
  tick — e.g. after a migration hand-off — sends at slot entry + 90); a loop already running at entry + 90 keeps sending
  and raises alarm level 3; `K` fast sends then one every `M` slots forever (10,000 stub slots, no termination); only a
  landed sell, a §5.1b "dead" verdict, a 214 (c) absent account or the kill switch ends it; `6003` widens, non-inclusion
  does not.
- §5.1b on a scripted stub: `nonce_now ≠ N` → no reclaim, statuses fetched; `nonce_now == N` → RECLAIM built with
  `recent_blockhash = N`; the nonce is not returned to the pool until the account changed and the changing signature is
  known; a stream gap over `[trigger, deadline + 1]` forces the read + status fetch.
- Lane C decode (§4.1b): from the raw `create` / `create_v2` bytes of E §E16 shapes: mint, curve, ATA, token program,
  creator (three Borsh strings then 32 bytes), `is_mayhem_mode`, `is_holder_reward`, quote-mint remaining accounts →
  refusals as tabled; `R0` from a `Global` byte image (E §E14 offsets); the fee tier from a `FeeConfig` byte image
  (E §E14 layout, E §E15 rule) — including a synthetic two-tier config to prove the "last tier with threshold ≤ market
  cap" rule.

### 6.2 Fixtures — dumped read-only from mainnet, never committed, re-dumped by a script (S §7)

Programs (`solana program dump <id> tests/fixtures/<name>.so -u m`, loader v3 for all five): `pump.so` (10,485,715
bytes padded; load untrimmed, S §5), `pfee.so` (948,944), `token2022.so`, `token.so` (p-token under loader v3 —
`TOKEN` on mainnet is now p-token: S §2, E §E6 `replace_spl_token_with_p_token` active), `pamm.so` (PumpSwap, for
T-M1). ATA (`ATokenGP…`, a raw loader-v2 ELF, `solana account … -o ata.so`, S §7) for T-M1's `CreateIdempotent`. Our
own `target/deploy/*.so`. LiteSVM bundles Token / Token-2022 / ATA ELFs of its own (`with_default_programs`, S §3);
use the mainnet dumps for CU fidelity.

Accounts — **one `getMultipleAccounts` call per coin at one slot** (S §7) with `encoding: base64`, via the public RPC
or Helius with the key read from `scorer/.env` **and never printed, logged or written** (redact it from every output):

| coin set | accounts to dump |
|---|---|
| a **Token-2022** pump coin with an open curve (e.g. the one of E §E1/E2 if still open, else any current one) | mint, `bonding_curve`, `associated_bonding_curve`, `creator_vault`, `bonding_curve_v2` (expect null), plus the coin-independent `global` (`4wTV1Ymi…`, 1,087 bytes), `fee_config` (`8Wf5TiAh…`, 4,097 bytes), `event_authority` (`Ce6TQqeH…`), `global_volume_accumulator` (`Hq2wp8uJ…`), one normal fee recipient (e.g. `G5UZAVbA…`), one buyback recipient (e.g. `5cjcW9wE…`, a `BuybackVault`, 208 bytes), and the Clock slot of the snapshot for `warp_to_slot` |
| a **legacy Token** pump coin (13 of his landed buys were legacy, W §5.2) | the same per-coin set |
| a **cashback** coin, if one is still open (`is_cashback_coin` byte 82 set; W §8 sells with 17 accounts) | the same, plus nothing else (our UVA is created in-test) |
| a **completed** curve (`complete == true`) | mint + bonding_curve (+ ATA) for the 6005 tests |
| a **completed curve with its PumpSwap pool** (the same coin if it graduated, else any graduated pump coin) | the canonical `pool` (disc `f19a6d0411b16dbc`), `pool_base_token_account`, `pool_quote_token_account`, `pool_v2`, `coin_creator_vault_authority` + its WSOL ATA, AMM `global_config` (`ADyA8hde…`), AMM `fee_config` (`5PHirr8j…`), one protocol fee recipient from the config and its WSOL ATA, one buyback recipient and its WSOL ATA, the AMM event authority (`GS4CU59F…`), the `WSOL` mint, and a holder's base token account (for the test's seeded account bytes) — E §E12 |
| a tracked wallet's token account holding the coin (any holder's token account from `getTokenLargestAccounts`) | for guard T-G5..G9 |
| **a fresh curve** [C4]: a coin whose `create`/`create_v2` landed seconds before the snapshot (found from a pump `create` instruction in the latest `getBlock` with `maxSupportedTransactionVersion: 1`, or from any live stream the bot phase already runs) | mint, `bonding_curve`, `associated_bonding_curve`, `creator_vault` (may be null); the test **asserts** `virtual_token_reserves == Global.initial_virtual_token_reserves` (no trade yet) and retries with another creation otherwise; also the create transaction itself (for the §6.1 decode test). **Fallback fixture** if no clean snapshot is obtained: a synthetic curve built from the dumped `Global` (E §E14: vt 1,073,000,000,000,000; vs 30,000,000,000; real_token 793,100,000,000,000; real_sol 0; supply 1e15; complete 0; creator = a test key; the remaining fields 0; 151 bytes with disc `17b7f83760d8ac60`), a dumped non-mayhem pump mint (392 bytes, W §5.2; its supply equals `token_total_supply` = 1e15, W §5.3 curve state and E §E14 `Global`) and the curve's ATA holding `token_total_supply` — T-B9 records which fixture it ran on |
| **a holder-reward coin** [C4] (a coin whose TradeEvent carries `holder_rewards_bps > 0`, e.g. the mint of W §9's `NL8xRZMt…`) | mint + `bonding_curve` (+ ATA, creator_vault): for T-B9h — **dumped 2026-09-19** as `fixtures/curve_holder_45frLahFpZEvtiJuBYfgPi9FDPe7sjvR4jZvfMngajgU.json` by `dump_fixtures_extra.py holder` (open, SOL-quoted, byte 124 = 1, slot 448,464,325) |
| **a mayhem-mode coin** [C4] (`is_mayhem_mode` byte 81 set) | the same per-coin set + the mayhem accounts the live sell references: for T-B9m |

The fixture loader parses `{pubkey, account: {lamports, data: [base64, "base64"], owner, executable, rentEpoch}}` into
`solana_account::Account` (S §7). Non-existent accounts are represented by not seeding them (LiteSVM) or by
`Account::default()` (Mollusk, S §8.1).

### 6.3 Mollusk instruction tests — every check, every code, with the slot set on the Clock

Setup: `Mollusk::default()` + `add_program_with_loader_and_elf` for ours, pump, pfee, token2022/token (S §2);
`mollusk.warp_to_slot(S)` (rewrites Clock + SlotHashes, S §2); `mollusk.logger = Some(LogCollector::new_ref())` for
debugging (logs off by default, S §2); feature `inner-instructions` to read the TradeEvent.

`guard` (accounts `[mint, tracked_wallet, tracked_token_account]`):

| id | state | data | expect |
|---|---|---|---|
| T-G1 | slot S | len 16 / 18 | `Custom(201)` |
| T-G2 | slot S = D + 1 | deadline D, min 0 | `Custom(211)` |
| T-G2b | slot S = D | deadline D, min 0 | success (equality passes) |
| T-G2c | slot S | deadline 0, min 0 | `Custom(211)` (no "0 disables") |
| T-G2d | slot S | deadline `u64::MAX`, min 0 | `Custom(216)` — the on-chain twin of the builder assert [B4] |
| T-G2e | slot S | deadline S + 64 → success; deadline S + 65 → `Custom(216)` | pins the horizon |
| T-G3 | slot S ≤ D, no accounts at all | min 0 | success, **CU pinned** (this is the hot-path cost) |
| T-G4 | slot ≤ D, 2 accounts | min 1 | `Custom(203)` |
| T-G5 | account [2] absent (`Account::default()`) | min 1 | `Custom(212)`, **not** `ProgramFailedToComplete` |
| T-G5b | account [2] = a closed account (owner System, 0 data, 0 lamports) | min 1 | `Custom(212)` |
| T-G6 | account [2] owned by System with 165 bytes of token-shaped data | min 1 | `Custom(213)` |
| T-G6b | account [2] = the tracked **wallet** itself (a system account with lamports, 0 data — the H §3.1 index order) | min 1 | `Custom(213)`, never 212 [B3] |
| T-G7 | real holder account, but [0] = another mint / [1] = another wallet | min 1 | `Custom(213)` |
| T-G8 | real account bytes with `data[108]` patched to 0 | min 1 | `Custom(213)` |
| T-G8b | real account bytes with `data[108]` patched to 2 | min 1 | `Custom(215)` |
| T-G9 | real account with amount A | min A + 1 | `Custom(212)`; min A → success; min 1 → success; **CU pinned** for the success case |
| T-G10 | 182-byte Token-2022 account with `data[165] == 2` (his shape) and a 166-byte one | min 1 | success |

`sell_keep` (the real 16-account list of the Token-2022 coin, our seeded account seeded in-test as a 182-byte
Token-2022 account owned by `user` with amount A; `user` a system account with lamports; the four programs as
loader-v3 program accounts in the account list — S §2, §8.1). `net(A)` below = `gross − ceil(gross·95/10,000) −
ceil(gross·30/10,000)` with `gross = floor(A·vs/(vt+A))` from the fixture curve's reserves and the fee bps the fixture's
fee config yields (E §E3, §E11, §E14):

| id | change | expect |
|---|---|---|
| T-S1 | data len 16 / 18 | `Custom(201)` |
| T-S2 | 13 accounts | `Custom(203)` |
| T-S3 | 25 accounts (pad with read-only extras) → `Custom(204)`; **24 accounts** (the real 16 + 8 read-only extras) → runs the CPI without any stack fault or `InvalidArgument` and returns pump's verdict on the extras (recorded, not asserted: pump may accept or reject unknown trailing accounts) | pins the bound against the real runtime (§2.5 item 3) |
| T-S4 | index 11 = `PFEE` | `Custom(221)` |
| T-S5 | index 6 not marked signer | `Custom(222)` |
| T-S6a | index 5 absent (`Account::default()`) | `Custom(214)`, not a panic |
| T-S6b | index 5 = a system account with lamports (e.g. `user` passed twice) | `Custom(213)` |
| T-S6c | index 5 owned by the other token program than index 9 | `Custom(213)` |
| T-S6d | index 5 with mint ≠ index 2 / owner ≠ index 6 / state 0 | `Custom(213)` |
| T-S6e | index 5 with `data[108] == 2` | `Custom(215)` |
| T-S7 | keep = A, keep = A + 1 | `Custom(223)` |
| T-S8 | keep = 0, min 0 | success; our account's `data_slice(64, 0u64)`; inner instructions contain pfee (`9aed8a5ca202a2bb`), `TransferChecked` (`0c` + A + decimals), and the self-CPI whose data starts `e445a52e51cb9a1dbddb7fd34ee661ee`; TradeEvent `token_amount == A`, `is_buy == 0`, `sol_amount == gross` **to the unit**, and `== studylib.sell_sol(vs, vt, A) − 1` (E §E3); `fee == ceil(gross·fee_bps/10000)`; the curve's post reserves in the event match `vs − gross`, `vt + A`; `user` lamports rose by exactly `net(A)`; **CU pinned** |
| T-S8b | keep = K (0 < K < A) | success; post balance == K exactly; TradeEvent `token_amount == A − K` |
| T-S8c | **[B1]** three cases on the same fixture: `min_sol_out = net(A)`, `net(A) + 1`, `gross` | `net(A)` → success; `net(A) + 1` → `Custom(6003)` at our index; `gross` → recorded (expected `Custom(6003)`, since gross > net) — the result settles which quantity pump compares and is written to E as the source of §4.2's rule |
| T-S8d | completed-curve fixture | `Custom(6005)` |
| T-S8e | 15 accounts (buyback recipient dropped) | pump's error for the missing remaining account (expected `Custom(6062)` or `Custom(6074)`, E §E9) — records whether the buyback account is mandatory (§8 Q-W1) |
| T-S8f | cashback fixture with / without our UVA | success / `Custom(6072)` |
| T-S8g | keep 0, `min_sol_out = 0` | success — documents that the program does **not** enforce a floor (the bot's builder must) |
| T-S9 | the same on the **legacy Token** coin (p-token ELF) | success, TradeEvent to the unit, **CU pinned** separately |

CU bench: `MolluskComputeUnitBencher` writes the table (S §5) for T-G3, T-G9-success, T-S8, T-S9; the build stage
also runs the unchecked-CPI variant (`invoke_signed_unchecked` after a manual `is_borrowed()` check, P §9 Q4) once
to record the difference; the checked path stays unless the gap is material (> 500 CU) [design].

### 6.4 LiteSVM end-to-end transactions — exactly the §4 templates

Setup (S §8.2): mainnet feature set + `f.activate(&agave_feature_set::enable_tx_v1::ID, 447_054_464)` (compile check
is itself a test item), `with_log_bytes_limit(None)`, our / pump / pfee / pamm ELFs under `bpf_loader_upgradeable`,
fixture accounts via `set_account`, `warp_to_slot`, a fresh `hot` keypair airdropped, nonce account seeded
(`solana_nonce::state::{State, Data}`, S §8.3; the stored value is bytes 40..72, E §E17). Indices in the expectations are
the §4.0 defaults; every test that names an index also runs the **nonce-lane twin** (+1) and the **v1 twin** (§4.0 rows)
and asserts the shifted index, so the classifier's build-time record is exercised on every row [B8].

| id | transaction | expect |
|---|---|---|
| T-B1 | BUY (§4.1, legacy message, nonce lane, `tracked_min = 0`, Token-2022 coin, 182-byte seeded account funded with the live `getMinimumBalanceForRentExemption(182)` from the SVM's Rent sysvar, `min_tokens_out` = the exact IDL quote on the fixture reserves, allowance 0) | success; seeded account exists, owner `TOKEN22`, `data[165] == 2`, amount == TradeEvent `token_amount` == the IDL quote **exactly** (E §E3: 3 of 3), and the gap to `studylib.buy_tokens` recorded (thousands of raw units, E §E3); `hot` lamports fell by exactly `fee + spendable_sol_in + tip + rent(182)` **plus the `user_volume_accumulator` rent if the fresh key's accumulator did not exist before this buy** (T-B4 isolates that term; pre-seed the accumulator to remove it); nonce advanced (bytes 40..72 changed); whole-tx CU recorded |
| T-B1b | the same with the 3-account `CreateAccountWithSeed` form (`hot` repeated as `base`, his shape E §E1) | success — both forms accepted (R §9b) |
| T-B2 | the same signed bytes sent again | `AlreadyProcessed` (or, after `expire_blockhash()`, `BlockhashNotFound`) — never a second fill (S §8.3) |
| T-B2b | a second copy with a **different tip account** on the same nonce, sent after T-B1 | rejected at nonce validation (dropped, no fee) — the per-relay-copy dedup of §4.1 |
| T-B2c | with `with_transaction_history(0)` and a **fresh nonce** (the builder-bug path), a copy sent after the winner **while the seeded account still exists** | `Custom(0)` at ix4 (`AccountAlreadyInUse`); no second fill; seeded account unchanged — the collision holds only in this window |
| T-B2d **[C2]** | BUY copy A lands at slot s (nonce `N`); the §4.2 SELL keep-0 + `CloseAccount` lands at s+1 (T-S1 below); copy B of the **same intent** (same `N`, a different tip account) sent at s+2 with `deadline = s + 8` | rejected at nonce validation (LiteSVM `check_transaction_for_nonce`, S §3); the seeded address stays absent (`get_account == None`); `hot`'s balance unchanged; no position — the nonce lane prevents the post-close double fill |
| T-B2e **[C2]** | the same sequence, copy B signed against a **fresh nonce `N'`** (what a builder bug would produce) | **lands and fills a second time**: the seeded account is re-created with a full-size buy at s+2 — recorded as the measured hazard behind the one-nonce-per-intent invariant (§4.1, §6.1); the test asserts the second fill is observed (the hazard is real, not theoretical) |
| T-B3 | BUY with `tracked_min = 1` and the holder's real token account | success; with `tracked_min = A + 1` → `Custom(212)` at ix3; with a non-existent tracked account → `Custom(212)`; with the tracked **wallet** at index 2 → `Custom(213)`; after `warp_to_slot(deadline + 1)` (fresh nonce) → `Custom(211)` at ix3 and the seeded account **does not exist** afterwards (revert); with `deadline = u64::MAX` → `Custom(216)` at ix3 |
| T-B4 | BUY from a **fresh** hot key whose `user_volume_accumulator` does not exist | success; the UVA now exists (owner `PUMP`, disc `56ff700e66359afa`); rent paid recorded; CU recorded (the "first buy" cost) |
| T-B5 | BUY on the **legacy Token** coin (165-byte account, `TOKEN`) | success; TradeEvent exact; CU recorded |
| T-B6 | BUY as a **v1** message: `TransactionConfig { compute_unit_limit, priority_fee (lamports), loaded_accounts_data_size_limit }`, no ComputeBudget instructions, nonce as the lifetime specifier; guard at ix1 | success; `meta.fee == 5000 + priority_fee`; a CU limit below consumption fails with the budget error (proves the config is honoured, S §9 Q4); a v1 message **without** `loaded_accounts_data_size_limit` fails (documents the pitfall, R §10b); the §4.1 data-size formula (Σ loaded account and programdata lengths + 10,240) passes and the same value minus 10,241 fails with `MaxLoadedAccountsDataSizeExceeded` (pins the formula) |
| T-B7 | BUY with `space = 166` on the Token-2022 coin | records whether `InitializeAccount3` accepts it (T §4 says yes) — measurement only, not adopted (§4.1) |
| T-B8 | BUY with `min_tokens_out` = quote + 1 | `Custom(6042)` at ix6; seeded account absent afterwards; fee charged; nonce advanced |
| T-B9 **[C4]** | BUY on the **fresh-curve fixture** (§6.2) at the creation slot, inputs derived exactly as §4.1b: `R0` from the fixture `Global`'s initial reserves, fee bps from the fixture `FeeConfig` via the E §E15 tier rule, `min_tokens_out` = the exact quote, `tracked_min = 0`, `creator_vault` = PDA(PUMP, ["creator-vault", creator]) and absent on chain | success; TradeEvent `token_amount` == the IDL quote on `(Global.initial_virtual_sol_reserves, Global.initial_virtual_token_reserves)` **exactly**; the event's `fee_basis_points` / `creator_fee_basis_points` equal the decoded tier; `hot` paid `rent.minimum_balance(0)` into the creator vault (650,240 at mainnet's live rate, E §E5; the SVM's own Rent sysvar decides the figure in the test) and the vault now exists; **second run** with the creator's dev buy (a `buy_exact_sol_in` for the creator's key, seeded in-test) landing in the slot before ours: our fill == the quote on `R1` exactly (§4.1b projection); then the §4.2 SELL at s+5 succeeds with the 16-account list |
| T-B9h **[C4]** | on the holder-reward fixture: assert `BondingCurve.creator == PDA(PUMP, ["holder-rewards", mint])` (E §E16 seed) and that a SELL with `creator_vault = PDA(PUMP, ["creator-vault", that PDA])` succeeds | pins the `is_holder_reward` derivation of §4.1b; until it passes, holder-reward creates are refused |
| T-B9m **[C4]** | on the mayhem-mode fixture: BUY + SELL with a **reserved** fee recipient (E §E14 `Global.reserved_fee_recipients`) | success or the recorded pump error — gates mayhem creates (§4.1b refusal) |
| T-C1 **[C4]** | decode the fixture `FeeConfig` with the E §E14 layout and select the tier for the fresh curve's market cap (`vs × supply / vt`, E §E15) | equals the `fee_basis_points` / `creator_fee_basis_points` of T-B9's TradeEvent; a synthetic two-tier config (threshold above and below the market cap) selects the expected tier |
| T-N1 **[C3]** | BUY copy A lands (nonce `N` → `N1`) but the test's book ignores it; `RECLAIM` (§4.0) with `recent_blockhash = N` is sent | rejected at nonce validation (no fee); nonce bytes 40..72 ≠ `N`; the harness's transaction history (LiteSVM keeps one, S §3) shows copy A landed with success → the orphan is found: `get_account(seeded).amount == token_amount`; a FALLBACK SELL with that amount + `CloseAccount` succeeds — the §5.1b/§5.1c recovery end to end |
| T-N2 **[C3]** | no copy of the intent is sent; `RECLAIM` with `recent_blockhash = N` | lands; nonce advanced (`N2`); `hot` paid exactly 5,000; afterwards copy A (`recent_blockhash = N`) is rejected at validation and the seeded address is absent → intent dead with no fee for the copies; a second `RECLAIM` with the same bytes → `AlreadyProcessed` / rejected, never a second charge |
| T-N3 **[C3]** | copy A lands with `Custom(211)` (warp past the deadline first), then `RECLAIM` with `N` | rejected (the failed landing advanced the nonce, R §8); the status of A shows `err ≠ null` → not opened; seeded absent; the nonce is reusable |
| T-X1 **[C1]** | fixture: a curve near the top of its range (`virtual_sol_reserves` ≈ 100 × 10⁹, dumped from a coin close to completion — a curve's price is bounded between its initial state and completion, E §E14, so a long monotone crash cannot be faked) and a **whale** holder account seeded with 5% of the supply; test values `s0 = 50`, `w = 25`, `cap = 300` bps, `K = 5`, `M = 10`. After our BUY at slot s, the loop's schedule is replayed: attempt slots `{s+1 … s+5}` (fast phase) then `{s+15, s+25, …, s+95}` (slow phase). In each attempt slot the test first lands a whale SELL sized to drop the net payout by 5% (> `cap`), then our attempt (§4.2 for the first two, §4.2b after) priced on the **pre-drop** reserves with `a_k = min(s0 + n6003 × w, cap)` → `Custom(6003)`. At s+105 no whale sell precedes the attempt | all 14 attempts (5 fast + 9 slow) land `6003`, each costing 5,000 lamports, tokens intact; attempts continue **past entry + 90** (s+95 is sent and fails like the others); the s+105 attempt at allowance `cap` **lands**, the account is closed and `hot` receives `net`; the floors sent follow the ladder exactly (`a_k` recorded per attempt); a builder call with `a = 10,000` is refused. The loop's own control logic (cadence, phase change, "never ends") is the §6.1 bot test; this case proves the chain side: repeated `6003` landings leave the position sellable and nothing on chain prevents a sale long after the timeout |
| T-S1 | SELL (§4.2 default lane: `sell_keep` at ix2, `CloseAccount` at ix3, keep 0, `min_sol_out = net(A)`) after T-B1 | success; seeded account **closed** (`get_account == None`), `hot` received `net(A) + rent` − tx fee − tip; TradeEvent to the unit; whole-tx CU recorded; `meta.inner_instructions[2]` holds the three CPIs |
| T-S1b | the same with `min_sol_out = net(A) + 1` | `Custom(6003)` at ix2; balance unchanged (twin of T-S8c at transaction level) |
| T-S2 | SELL keep K > 0 without `CloseAccount` (`tip` moves to ix3) | success; balance K; the classifier record maps ix3 → tip |
| T-S3 | SELL copy sent after T-S1 (different tip account so it is a distinct transaction) | `Custom(214)` at ix2 (account closed) — the dedup path; fee charged, tip reverted |
| T-S4 | SELL with `CloseAccount` present and keep K > 0 (a template bug) | Token error `NonNativeHasBalance` at ix3; the sell reverted with it (balance unchanged) |
| T-S5 | SELL before any BUY (the blind-sell race) | `Custom(214)` at ix2 |
| T-S6 | SELL on the nonce lane (`AdvanceNonceAccount` at ix0, `sell_keep` at ix3) | success; nonce advanced; the same copy again → dropped at nonce validation |
| T-S7 | SELL on the completed-curve fixture | `Custom(6005)` at ix2 |
| T-S8 | SELL as a v1 message (`sell_keep` at ix0) | success; fee = 5,000 + the configured lamport total |
| T-F1 | **FALLBACK SELL** (§4.2b) after a BUY: top-level `pump.sell(amount = the TradeEvent token_amount, min = net(amount))` + `CloseAccount`, **our program absent from the transaction** | success; account closed; `hot` received `net + rent` − fee − tip; TradeEvent to the unit; CU recorded [B2] |
| T-F2 | FALLBACK SELL with `amount` = balance + 1 | pump `Custom(6023)` at ix2 (`NotEnoughTokensToSell`) — documents the stale-amount failure of §4.2b |
| T-W1 | **SWEEP** (§4.0) on an empty seeded account left by a keep-0 sell whose `CloseAccount` was dropped from the template | success; account closed; rent back to `hot`; on an already-closed address → `IncorrectProgramId` at the close (H §1.3), fee only |
| T-M1 | **MIGRATED SELL** (§4.3) on the completed-curve + pool fixture: our seeded account holding B tokens of the graduated coin, hot's WSOL ATA absent, pool ≥ 300 bytes (else with the `extend_account` row) | success; `hot` lamports rose by the SDK `sellBaseInput` net quote for B on the fixture reserves (E §E12) minus fee and tip, with both WSOL ATA and seeded account closed afterwards; PumpSwap's inner instructions present; with `min_quote_amount_out` = net + 1 → `Custom(6004)` at the sell's index; exact size and CU recorded [B9] |

Every failing case also asserts: **no `ProgramFailedToComplete`**, the tip account's balance unchanged, the seeded
account untouched, and `meta.fee` equal to the identity of §4.4.

### 6.5 Measurements to record (in `BUILD_LOG.md` and `tests/results/cu.md`)

CU: `guard` (no accounts; with 3 accounts and a real read), `sell_keep` (Token-2022 coin; legacy coin), whole BUY,
SELL, FALLBACK SELL, MIGRATED SELL, RECLAIM and SWEEP transactions in both message forms, first-buy-with-UVA-creation,
the fresh-curve buy with the creator-vault rent; the checked vs unchecked CPI delta. Sizes: the `.so` length
(`target/deploy/*.so`), the programdata rent at the live rate for `max_len = 2 × ELF` (§7), the seeded account rent for
165 / 166 / 182 from the SVM's Rent sysvar and from the RPC (E §E5), the exact byte size of every template. The build
stage's `cargo build-sbf` output is checked for the absence of a stack-size warning (§2.5 item 3). These numbers replace
the provisional limits of §3 and are copied into the `landing.cu_limit_*` keys of §4.5 by the engine owner.

### 6.6 Pass criteria for Phase 1

All §6.1 program tests green; all §6.3 and §6.4 cases return exactly the listed code at the listed index (and at the
shifted index in their lane/envelope twins); TradeEvent amounts match the formulas of E §E3 to the unit on every
successful trade; T-S8c has settled the `min_sol_output` base and E records it; T-B2d/T-B2e, T-N1..T-N3 and T-X1 have
proven the three round-3 rules on the real runtime; no test observes a panic; CU pinned; sizes and rent recorded. Only
then does the user decide on the deploy (§7) and the 0.01 SOL landing test. T-M1 additionally gates real-SOL trading on
coins that can migrate (§4.3 last bullet); T-B9 + T-C1 (and the engine owner's confirmation, §9 item 8) gate lane C
(§4.1b); T-B9m gates mayhem creates; T-B9h gates holder-reward creates.

---

## 7. Build and deploy notes

- **Toolchain** [P §10]: `cargo build-sbf --jobs 2` (the flag is forwarded to cargo; `--jobs 2` is the machine rule).
  pinocchio 0.11.2 needs rustc 1.89 = platform-tools **v1.52**, installed at `~/.cache/solana/v1.52/platform-tools`;
  cargo-build-sbf 3.0.15 defaults to v1.51, so the crate selects it with
  `[package.metadata.solana] tools-version = "v1.52"`. Default `--arch v0` (target `sbpf-solana-solana`).
  **Why 0.11.2 and not 0.9.3** [design, to be logged in `docs/DECISIONS.md` by the build stage]: it is the current,
  documented line whose exact API is recorded in P §2–§7 (every name in this spec — `AccountView`, `Address`,
  `InstructionView`, `InstructionAccount`, `invoke_with_bounds`, `Clock::get`, `program_entrypoint!`, `no_allocator!`,
  `nostd_panic_handler!`, `address_eq`, `owned_by`, `try_borrow` — is 0.11.2's), the toolchain it needs is installed,
  and 0.9.3 is a back-port line kept for p-token. Both `Clock::get()` paths use the same `sol_get_sysvar` syscall,
  which is active on mainnet (E §E6).
- **Cargo.toml**: `crate-type = ["cdylib"]` (one cdylib target, no `rlib`: P §10); `pinocchio = { version = "0.11.2",
  default-features = false, features = ["cpi"] }` (add `"copy"` only if the build needs `Copy` on `Address` — not
  expected); no `solana-program`, no `std` dependency; optional feature `logging = []` off by default; dev-dependencies
  only for host tests (a base58 decoder for the constants test).
  `[profile.release]`: `overflow-checks = true` is **mandatory** (§2.5; cargo's release default is `false`, P §10).
  `lto = "fat"` and `codegen-units = 1` are optional size/CU tweaks the build stage A/Bs in the harness (P §10:
  cargo-build-sbf leaves LTO off by default "as one may get mixed results with it"); `opt-level = "s"`
  (`--optimize-size`) only if the harness shows equal CU (P §10: it "may … increase CU consumption"). Nothing else is
  overridden. The build log records that `cargo build-sbf` printed no stack-offset warning (§2.5 item 3).
- **ELF size target**: **≤ 32 KB**, expected 10–20 KB (design doc §13; p-token-class pinocchio programs). Record the
  exact size.
- **Rent** [T §4; E §E5] — **correction to the task statement's "6,960 lamports/byte × allocated size"**: the formula
  is `minimum_balance(n) = (128 + n) × lamports_per_byte_year × exemption_threshold`, and **live mainnet on
  2026-09-17 is 5,080 per byte-year, threshold 1.0, i.e. 5,080 lamports per byte** (165 → 1,488,440; 182 →
  1,574,800; 0 → 650,240). 6,960 (3,480 × 2 years) is the historical rate his 09-13/14 transactions paid (2,157,600
  for 182 bytes) and the one the design doc §11 assumed; **the program never computes rent and the bot and the deploy
  script always read the live value** (`Rent` sysvar or `getMinimumBalanceForRentExemption`). Program rent:
  programdata = 45 bytes of `UpgradeableLoaderState::ProgramData` metadata + `max_len`; with `--max-len` set to
  2 × the ELF (the CLI's default is **exactly** the ELF length, E §E10 — the design doc's "2× headroom" is not the
  default), a 20 KB ELF costs (128 + 45 + 40,960) × 5,080 ≈ **0.209 SOL** at today's rate (≈ 0.286 SOL at 6,960), plus
  the 36-byte program account ((128 + 36) × 5,080 = 833,120 lamports) and deploy fees; reclaimable with
  `solana program close` (design doc §11).
- **Deploy is user-approved only**; nothing in Phase 1 deploys. The path, when approved: generate the program keypair
  (its pubkey becomes the program id; the program does not embed it), `solana program deploy target/deploy/<name>.so
  --program-id <keypair> --max-len <2 × ELF> -u m` with the default keypair (a deployer key on the laptop) as the
  initial upgrade authority — the deploy verifies the ELF's syscalls against mainnet's active feature set unless
  `--skip-feature-verify` is passed (never pass it, E §E10); then
  `solana program set-upgrade-authority <program id> --new-upgrade-authority <COLD_PUBKEY>
  --skip-new-upgrade-authority-signer-check` so the **user's cold key, by pubkey, holds the upgrade authority and never
  touches the laptop** (design doc §11; E §E10 flag names from solana-cli 3.0.15). Verify with `solana program show`.
  No devnet step: the program is proven against the real pump.fun binary and real curve accounts in the local SVM (§6).
  A redeploy needs that cold key, which is exactly why every exit has a program-free twin (§4.2b, §4.3) [B2].
- **Never** compile while anything is recording; never two compiles at once; `--jobs 2` on every cargo invocation
  (build, test, clippy) — `CLAUDE.md` §7 and the machine rule.
- **Secrets**: the Helius key in `scorer/.env` is read only by the fixture-dump script for RPC calls and is redacted from
  every log and file. Hot keys never exist on the laptop; the harness uses throw-away keypairs.

---

## 8. The fact-finders' open questions — resolved here, or turned into a named test

| id | question | resolution |
|---|---|---|
| Q-W1 | Is the buyback-recipient remaining account mandatory? | **Required.** The official doc says so (D `BREAKING_FEE_RECIPIENT`), all 8,117 landed buys/sells in the scan carry it (1,488 + 6,609 + 20, W §8), the SDK 2.0.0 always appends it (E §E11), and the IDL has dedicated errors `6062 BuybackFeeRecipientMissing` / `6057 …NotAuthorized` / `6074 InvalidBondingCurveV2` (E §E9). Harness test T-S8e records the exact error without it; the 0.01 SOL landing test is the final confirmation. |
| Q-W2 | Does `buy_exact_sol_in` need `user_volume_accumulator` to exist, or does it initialise it? | The IDL docs for the instruction list its rent among what the payer must cover, and D `BUY_V2` row 21 says "Initialized if needed, paid by `user`" — pump initialises it. The account is passed **writable** (index 13) and must be **our** PDA (§4.1). **T-B4** proves it with a fresh key and records rent + CU. |
| Q-W3 | Fee tiers: hard-code 125 bps? | **No.** The program has no fee arithmetic at all (§2.2 "why no post-check"); the bot prices `min_tokens_out` / `min_sol_out` from the last TradeEvent's `fee_basis_points + creator_fee_basis_points` (W §4) — and, on a create trigger where no event exists yet, from the live `FeeConfig` tiers with the SDK's selection rule (§4.1b; E §E14: one flat tier today, 95 + 30; E §E15). The tests compare against the event's own fee fields. |
| Q-W4 | The 25-byte `track_volume = true` form of `buy_exact_sol_in`? | Not used: 24 bytes, track_volume absent = false (1,488 of 1,488, W §7). If ever wanted, test the single-`01` form in LiteSVM first. |
| Q-W5 | Discriminator `623691610246ad2b`? | `distribute_fee_to_holders` (E §E8) — unrelated. |
| Q-W6 | Which IDL is the reference? | `program/facts/pump_idl_sdk_2.0.0.json` for the curve (identical to the local one for `sell` / `buy` / `buy_exact_sol_in`; TradeEvent has the two extra trailing fields, W §10; it also carries `create`/`create_v2`, `Global` and the fee `FeeConfig` types used by §4.1b, E §E14/§E16) and `program/facts/pump_amm_idl_sdk_1.20.0.json` for PumpSwap (identical to the local 09-05 AMM IDL for `sell`, E §E12). Test decoders read the fixed-offset TradeEvent fields (through `real_token_reserves`, T §7) and must tolerate the trailing 16 bytes. Account **lists** come from live transactions and the SDK builders (E §E11, §E12), as §2.2/§4.1/§4.3 do. |
| Q-P1 | pinocchio 0.11.2 or 0.9.3? | **0.11.2** (§7), logged by the build stage. |
| Q-P2 | Checked `invoke_with_bounds` vs unchecked? | Checked by default; the delta is measured (§6.3) and only a material gap (> 500 CU) changes it. |
| Q-P3 | Mainnet CU constants (`sysvar_base_cost`, `invoke_units`)? | Not summed from constants: measured per instruction and per transaction in the harness (§6.5). |
| Q-P4 | `Clock::get()` returns slot 0 on the host; CPI is a no-op | Acknowledged in §6.1: those paths are Mollusk/LiteSVM tests only. |
| Q-P5 | Does the tx signer flag on `user` survive the forward? | Expected yes (R §1: signer in caller ⇒ allowed in callee; `InstructionAccount::from` copies the flags, P §4); **proven by T-S8 against the real pump binary**, and T-S5 shows the negative. |
| Q-P6 | `copy` feature? | Off unless the build needs it (§7). |
| Q-T1 | 2,039,290 vs 2,039,280 for the legacy account? | Irrelevant to the build (rent is read live; both exceed today's 1,488,440). The research file's figure should be re-checked against a legacy landed buy by whoever owns it (§9). |
| Q-T2 | Live rent 5,080 vs his 6,960 | Confirmed live at slot 447,801,351 (E §E5): 5,080 per byte-year, threshold 1.0; he over-funded at the old rate. The bot reads the live value (§4.1, §7). |
| Q-T3 | 166 or 182? | **182** for Token-2022 (proven), 165 legacy; 166 measured in T-B7 for a later float optimisation (§4.1). |
| Q-T4 | Which extensions do pump mints carry? | Not measured here. The detector's refusal list is a bot requirement (§4.1); T §4 says pump mints carry only `MetadataPointer` + `TokenMetadata`. A one-off archive scan of mint extensions belongs to the bot phase. |
| Q-T5 | Legacy accounts with `data_len > 165`? | Rejected (§2.0 classifier mirrors `Account::unpack`). |
| Q-S1 | Live IDL vs local: sell 16 accounts, buy 18 | Named in §2.2 / §4.1 from the official doc and the SDK 2.0.0: sell 14 + [uva if cashback] + bcv2 + buyback; buy 16 + bcv2 + buyback. The fee CPI discriminator `9aed8a5ca202a2bb` = `get_fees_with_quote_mint` (W §5.1). PumpSwap: 21 + [uva_ata, uva] + pool_v2 + buyback + buyback_ata (§4.3, E §E12). |
| Q-S2 | Token program coverage | Both: Token-2022 and legacy fixtures (§6.2), T-S9 / T-B5. |
| Q-S3 | Compile budget | Tests crate alone, `--jobs 2`, peak RSS in `BUILD_LOG.md`, Mollusk-only fallback (§6). |
| Q-S4 | v1 fidelity in LiteSVM | T-B6 / T-S8, including the `agave-feature-set 4.2.2` activation line compiling. |
| Q-S5 | `Check::account` builder | `data_slice(offset, &[u8])` and `closed()` exist (E §E7). |
| Q-S6 | Padded vs trimmed ELF | Load the padded dump (what mainnet holds); trimming is an optional follow-up measured for CU equality (S §5). |
| Q-S7 | Mollusk logs | Install `LogCollector::new_ref()`; the TradeEvent is read from inner instructions, not logs, so a truncated log never breaks a test (S §2). |
| Q-H1 | `Custom(110)` on his 0x07 after 09-06 | About **his** program only; our codes are ours. His 0x07's 17-byte layout and keep semantics are re-confirmed on 09-14 transactions (E §E2), so nothing this spec copies has changed. |
| Q-H2 | CU of `guard` / `sell_keep` + `CloseAccount` | Measured in §6.3–6.5 before the limits of §3 are fixed. |
| Q-H3 | Clock: syscall or sysvar account? | **Syscall**, no account (§2.1). |
| Q-H4 | Drop the wrong-mint / wrong-owner checks to save two accounts? | **Kept** (mint costs one index byte; the wallet 33 bytes; the transaction fits at 1,164 bytes, §4.1). They catch a bot-side mix-up before SOL moves, and with the round-2 codes a mix-up is a loud 213, not a silent 212. |
| Q-H5 | Lane C: does the creator's token account exist in the creation slot? | Still **unverified** on chain (the create instruction itself creates no user token account; only a dev buy in the same transaction does, and only then would their `associated_user` exist in the creation slot). Lane C uses `classes[].tracked_min = 0` (§4.1b, §4.5); shadow mode measures how often a dev buy accompanies the create before anyone proposes a non-zero value [design]. |
| Q-H6 | Sell multicast lane | **Blockhash lane, no nonce, `TokenAccountAbsent` / `NothingToSell` as the on-chain dedup** (§4.2, with the reason it is safe for sells and not for buys, [C2]); nonce form kept as a template option and tested (T-S6). |
| Q-H7 | `CLAUDE.md` §3.4 and `ARCHITECTURE.md` stale | Listed in §9. |
| Q-H8 | Extension-carrying mints break `CloseAccount` | Bot requirement stated in §4.1. |
| Q-R1 | Jito bundle atomicity / tip semantics | Relay properties, outside the runtime and outside this program; the landing engine needs Jito's docs before relying on bundle-level behaviour. The program's guarantees (§5) hold per transaction, and so does the nonce rule of §5.1b (a bundled copy is still one transaction on the intent's nonce). |
| Q-R2 | Which SIMD gates are live | Per LiteSVM's 2026-08-24 snapshot (E §E6): `get_sysvar_syscall_enabled` and `increase_cpi_account_info_limit` active; `raise_cpi_nesting_limit_to_8`, `increase_tx_account_lock_limit`, `stricter_abi_and_runtime_constraints`, `account_data_direct_mapping` not active; `enable_tx_v1` active since 09-15 (S §3). The program needs only depth 2 and ≤ 24 accounts, far inside every value. |
| Q-R3 | Crate versions to send v1 | A bot build-stage question; the program is envelope-agnostic. LiteSVM's stack (solana-message 4.4.1, S §3) builds v1 messages for the tests. |
| Q-R4 | `CreateAccountWithSeed` byte offsets | **Confirmed byte-exact on his landed buy** (E §E1): `03000000 ‖ base[32] ‖ u64 LE seed_len ‖ seed ‖ u64 LE lamports ‖ u64 LE space ‖ owner[32]`, 104 bytes for a 12-char seed; also `AdvanceNonceAccount = 04000000`, `Transfer = 02000000 ‖ u64`. |
| Q-R5 | Rent minimum for the seeded account | Live, never hard-coded (§4.1, §7; E §E5). |
| Q-R6 | The "read any account" rule | Established from the serialisation format and the absence of a read check (R §4a); the guard and sell_keep only read; T-G9 / T-S8 exercise it against the real runtime. |
| Q-A1 (round 2) | Are the AMM's fee recipients the curve's? | **Not all**: the live AMM `GlobalConfig.protocol_fee_recipients` has `JCRGumoE…` where the curve doc has `CebN5WGQ…` (E §E12 addendum). §4.3 reads the AMM config; T-M1 uses a key from it. |
| Q-A2 (round 2) | Does a freshly graduated pool need `extend_account` before a sell? | The SDK prepends it when the pool is shorter than 300 bytes (E §E12); §4.3 makes it conditional on the pool's `data_len`; T-M1 runs both forms if the fixture pool is short. |
| Q-A3 (round 2) | Is the AMM's fee schedule the flat 20/5/5 bps the config shows? | The SDK's `computeFeesBps` reads market-cap tiers from the fee program (SWAP-SDK `sell.ts`), so §4.3 takes the bps from the pool's last trade event / fee CPI, never the config constants; T-M1 asserts the realised payout against the SDK formula with the bps the harness observes. |
| Q-N1 (round 3) | What if durable nonces are deprecated (R §8 caveat)? | **Buying stops** (§1, §4.0): the blockhash lane cannot guarantee one landing per intent once the seeded account has been closed (T-B2e measures the double fill). A replacement must give the same guarantee and pass T-B2d before any buy resumes; sells are unaffected. |
| Q-N2 (round 3) | Can the reclaim advance itself strand anything? | No: it is valid only while the intent's nonce is unused (E §E17), cannot share a block with a copy (R §8), and a copy that lands first leaves its signature for §5.1b step 5 (T-N1..T-N3). The only cost is a 211 landing in the deadline-to-reclaim window, as before. |
| Q-C1 (round 3) | Mayhem-mode creates on lane C? | Refused until T-B9m passes (§4.1b): the fee recipient must come from the reserved list, the SDK prices the market cap from the real supply, and the mayhem accounts are undecoded. Whether the class edge holds without them is the engine owner's question (§9 item 8). |
| Q-C2 (round 3) | Holder-reward creates (`is_holder_reward = Some(true)`)? | Refused until T-B9h pins `creator = PDA(PUMP, ["holder-rewards", mint])` (E §E16) — then acted on with `creator_vault` derived from that PDA. **T-B9h passes (2026-09-19); acted on.** |
| Q-C3 (round 3) | Does the creator fee apply on the very first trade of a fresh curve? | Yes: the SDK charges it whenever `isNewBondingCurve` (E §E15), the create sets a non-zero creator (6030 `CreatorShouldNotBeZero`, E §E16), and today's single tier is 95 + 30 for every market cap (E §E14). T-B9 pins it on the real binary. |

---

## 9. Corrections owed to other files (outside this task's write scope; propagate per the project rule)

1. `CLAUDE.md` §3.4: describes his 0x1c guard as a token-balance test — it is a **lamport** test (`accounts[19].lamports <
   snapshot`, H §1.2); the interface there (`buy_guarded` with the buy as a CPI) is replaced by this spec. Its §0 rule
   says the source file wins. Its §3.3 item 1 names the `CreateEvent` discriminator for creator launches; the
   pre-confirmation detector needs the **instruction** discriminators `181ec828051c0777` (`create`) and
   `d6904cec5f8b31b4` (`create_v2`) as well (E §E16), since no event exists before execution.
2. `docs/ARCHITECTURE.md` lines 72–77 and `program/README.md`: same stale `buy_guarded` interface.
3. `docs/PROGRAM_AND_BOT_DESIGN.md` §5(a)/(b): the buy account list needs **index 13 (`user_volume_accumulator`)
   substituted with our PDA**, not only 5 and 6 (§4.1); §5(a)'s "duplicate copies collide and fail cheaply at
   `CreateAccountWithSeed` … That collision *is* his multicast dedup. We copy it exactly" is **not** a dedup we can rely
   on: the collision lapses when the flip closes the account (§1, [C2]) — the nonce is the dedup; §5(b)'s "our program does
   `CreateAccountWithSeed` + `InitializeAccount3` inside" is superseded by §13 / DECISIONS #36 (both are top-level, §4.1);
   §11's "loader's default 2× headroom" is not the CLI default (`--max-len` defaults to the ELF length, E §E10) and its
   6,960-per-byte rent is the historical rate (E §E5); §13's "accounts: Clock sysvar" for `guard` is replaced by the
   syscall (§2.1); §3's "the AMM sell-only fallback in the same phase" is now specified (§4.3) and gated by T-M1.
4. `research/docs/verified/target_system.json`: "forwards ALL instruction accounts verbatim" for 0x07 is not what the
   09-14 transactions show (the outer 17 accounts became an inner 16: his index 14 is not forwarded, E §E2); the
   `165 / 2039290` legacy rent figure is 10 lamports above the formula (Q-T1). Both are about him; neither changes our
   design, which forwards **everything** it receives.
5. `research/docs/study_final/results/studylib.py` `buy_tokens` / `sell_sol` are study approximations: the sell form is
   +1 lamport and the buy form thousands of raw units above pump's exact rounding (E §E3). The study's economics are
   unaffected (2e-7 relative), but no on-chain test should use them as the exact reference (§6, correction to the task).
6. `research/docs/study_final/results/FINAL_MATH_ENGINE.json` — **owed by the engine owner before Phase 2**: the keys of
   §4.5 (`landing.deadline_offset_slots = 8`, `classes[].tracked_min = 1 / 0`, `landing.buy_slippage_bps`,
   `landing.sell_slippage_bps`, **`landing.sell_slippage_widen_bps`, `landing.sell_slippage_cap_bps`,
   `landing.sell_retry_max_attempts`, `landing.sell_retry_slow_interval_slots`** [C1] from the shadow distributions and
   the owner's declared quantiles, `landing.cu_limit_buy / cu_limit_sell / cu_limit_amm_sell` from the Phase-1
   measurements). The bot is fail-closed without them (§4.5).
7. `docs/DECISIONS.md` — entries to log (by the build stage, which owns that file in Phase 1): (a) pinocchio 0.11.2 over
   0.9.3 (§7); (b) **buys on the nonce lane only — no blockhash lane for buys, buying stops if nonces are deprecated**
   (§1, §4.0, [C2]); sells on the blockhash lane (§4.2); (c) `MAX_DEADLINE_HORIZON = 64` on chain and the builder assert
   (§2.1 G2b) — the program refuses any deadline more than 64 slots ahead; (d) **the exit loop** (§5.2): the protect
   timeout is a sell trigger, the retry policy has its own engine keys, the floor widens per `6003` up to a cap, the loop
   degrades to a slow cadence and never ends while tokens remain except by the operator's hand [C1]; (e) the
   migrated-position gate: until T-M1 passes against the real PumpSwap binary, a `6005` position is exited by the operator
   and the bot alarms (§4.3); (f) the engine-JSON keys of §4.5 and the fail-closed rule (no hand-typed allowance ever moves
   SOL; the complete key set is checked before any position is opened); (g) the task statement's rent figure (6,960/byte)
   and buy-formula reference (studylib) corrected per §6 and §7; (h) **intent close-out from the nonce account** (§5.1b)
   and the orphan sweep (§5.1c) [C3]; (i) **lane C shadow-only** until T-B9/T-C1 pass and the engine owner confirms the
   actionable subset (§4.1b) [C4].
8. **Owed by the engine owner (lane C)** [C4]: confirm that the `good` class's edge (ENGINE `classes[3]`, +0.1003 ± 0.0142
   on n 1,678) holds on the subset the bot can act on — SOL-quoted, non-mayhem, non-holder-reward, **top-level** creates —
   by re-running the class's own step on the archive with those filters, before the class is activated; if the subset
   is not separated from zero at the study's standard, lane C stays in shadow. The spec does not change the engine; it
   only names the subset the transaction contract covers.
