
# Target wallet `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG` — execution-logic reverse engineering (2026-09-01/02)

Companion files: `math_engine_blueprint.json` (machine-readable constants), `docs/verified/target_system.json` (router opcode layouts, account maps, error codes, tx templates), `recovered/session2/` (scripts and intermediate results for reproduction).

## 1. Executive summary

The target is not a volume-impulse detector. It is a **wallet-following sniper** with three parts:

1. **Signal layer.** A curated list of wallets. Token *creators* with repeat launches trigger creation-slot snipes (203 creators were sniped two or more times; the top creator launched 70 tokens in 48 hours; 1,391 of the 2,200 positions are on repeat creators). *Whale* wallets trigger cut-ins on existing curves (82 whale wallets are named explicitly inside the router's 0x1c instruction). The signal id travels in the ComputeBudget instruction tail of every buy and sell.
2. **Landing layer.** Durable-nonce multicast across a private relay (`node1*`, 4 tip accounts, 97% leader coverage), Jito, Helius Sender, and eight smaller relays, with per-size priority-fee ladders, flat tips, a Lighthouse slot deadline for non-nonce copies, and a "bundle mode" (tip-less trade plus an empty 304-CU carrier paying the fee) on a 54-leader subset.
3. **Execution layer.** A stateless pinocchio router (`3hGfVcg8…`) that makes every copy self-deciding on-chain: sells compute `balance - keep`, buys compute the exact-in token amount from live reserves, and duplicate or stale copies abort for 5,000 lamports with the tip reverted.

Exits are a **slot schedule**, not price targets: a quick 35–40% chunk in the entry slot when post-entry flow confirms, a T+5/6 dump-or-hold checkpoint, a T+10/11 checkpoint, and 8-slot TWAP ladders for cut-ins. There is no stop-loss and no sell-pressure trigger.

48-hour result: **+503.8 SOL net** (499.2 SOL swept to treasury plus 4.6 SOL balance change) on 1,144 SOL gross trade PnL, after 473 SOL of priority fees and tips, of which **155 SOL was burned on failed buy copies**.

## 2. Dataset and method

| Item | Value |
|---|---|
| Transactions referencing the wallet | 45,631 (38,128 wallet-paid; 7,503 from three copy-trader wallets) |
| Positions (mints with a landed buy) | 2,200 (2,199 closed) |
| Buy attempts / landed | 13,828 / 2,449 |
| Sell attempts / landed | 23,322 / 7,714 |
| Per-token global replays | 2,200 (every tx on the mint from 3 slots before entry to 12 slots after exit, block index included) |
| Creation transactions fetched | 3,930 (every mint the wallet attempted, incl. never-bought) |
| Slot leaders | 546,304 (full window) |
| Router program | dumped and disassembled (30,644 SBF lines) |

Every claim below was computed on the full dataset by five analysis agents and re-checked by adversarial verifiers; numbers are reproducible from the scripts in `recovered/session2/scripts`.

## 3. Results

### 3.1 Totals and PnL breakdown

| Bucket | Positions | Wallet PnL (SOL) | Gross event PnL (SOL) | Win rate | Hold p50 (slots) | Typical size (SOL) |
|---|---|---|---|---|---|---|
| SLOT_0_CREATION_SNIPES (entry in the create slot) | 1,328 | +340.8 | +699.9 | 45.3% | 10 | 1.8 / 1.2 / 3.0 |
| WALLET_FOLLOW_CUT_INS (existing curve) | 800 | +182.7 | +412.8 | 54.9% | 49 | 3.0 / 2.0 |
| AMM (PumpSwap) | 72 | −8.4 (cash flows via WSOL, see note) | +31.7 | — | 57 | 3.0 |
| All | 2,200 | +515.2 | +1,144.4 | 47.3% | 16 | |

"Wallet PnL" is the lamport delta of the landed trade transactions (includes priority fees, tips, rent and pump fees inside those transactions). AMM proceeds flow through the wallet's WSOL account, so the AMM bucket's wallet delta understates it.

Gross-to-wallet ledger (from the TradeEvents of all landed trades):

| Item | Bonding curve (SOL) | PumpSwap AMM (SOL) |
|---|---|---|
| Gross event PnL (sell proceeds − buy inflow) | +920.6 | +223.8 |
| Pump protocol + creator fees (events) | −138.6 | −8.4 |
| Priority + base fees on landed trade txs | −96.9 | −3.3 |
| Tips on landed trade txs | −132.9 | −12.7 |
| Rent paid on seeded accounts / refunded on close | −5.2 / +5.0 | — |
| Residual (no-trade router calls, USDC-quoted legs, timing) | −21 | — |
| Wallet delta of landed trade txs | +531.2 | −16.0 (SOL legs settle in WSOL: +216.0 via unwraps) |

The two buckets add to the +515.2 SOL position total; adding the 155.5 SOL burned on failed buy copies, the 71.1 SOL of bundle carriers and the WSOL flows gives the +503.8 SOL net result.

Wallet-level reconciliation (all 38,128 wallet-paid transactions, lamport-exact):

| Category | Count | SOL delta |
|---|---|---|
| Landed buys | 2,449 | −6,231.6 |
| Landed sells | 7,714 | +6,746.1 |
| Failed buy copies (priority fees burned) | 11,379 | −155.5 |
| Failed sell copies | 15,608 | −0.1 |
| Bundle-mode fee carriers | 363 | −71.1 |
| WSOL wrap/unwrap and account closes | 502 | +216.0 |
| Treasury sweeps | 113 | −499.2 |
| Net balance change (88.50 → 93.06 SOL) | | +4.6 |

### 3.2 Cost structure (48 h)

| Cost | SOL |
|---|---|
| Priority fees, total | 326.7 |
| of which on failed transactions | 155.6 (47.6%) |
| of which bundle-mode carriers | 71.1 |
| Tips on landed transactions | 146.3 (Helius 73.4, Jito 64.2, node1 6.6) |
| Base fees | 0.19 |
| Rent (net, after closes) | ≈0.04 |

### 3.3 Fee efficiency score

| Metric | Value |
|---|---|
| Same-slot inclusion after the trigger | 100% of slot-0 entries; 71% of cut-ins; 80% of router buys land in the decision slot (94.5% on the bundle lane) |
| Priority fee vs competitors in the entry slot (p50 multiple of competitor p90) | 20.9× (slot-0), 16.4× (cut-in) |
| Entries paying > 3× the competitor p90 priority fee | 80% (slot-0), 76% (cut-in) |
| Tip vs competitor p90 tip (p50) | 0.73× (slot-0), 0.48× (cut-in): tips are *below* competitors |
| Entries with a cheaper competitor landed ahead in the same block | 53% (slot-0), 39% (cut-in) |
| Priority fees burned on failed copies | 47.6% of all priority fees |
| Intent-level fill rates (what a copycat should expect) | creation intents 67%; direct-nonce buys 34%; router 0x0e 97% of landed copies trade (16 of 733 were "token not initialized" no-ops; losing nonce copies are invisible); 0x1c 6.4%; 0x22 0% |
| Net result per SOL of landing cost | 1.06 |
| Composite score (definition in blueprint) | 0.56 / 1.0 |

Note on buckets: the cut-in bucket above (800) includes 195 entries that landed exactly one slot after the create; the entry-logic agent treats those as creation snipes that lost the same-slot race (no prior attempt in 195 of 195) and reports 603 true cut-ins (+145.8 SOL, win 56%).

Interpretation: the bot buys inclusion with priority fees on direct copies and with flat tips on relay copies; it lands early but pays far more than the local competition and loses almost half of its fee budget to copies that fail on slippage (error 6042) after the trigger wallet moved the price.

## 4. Entry engine

### 4.1 The signal is a wallet list, not a volume spike

Two independent analyses agree on the mechanism for creation snipes and partly disagree on the framing for cut-ins, so both sides are stated.

Evidence for wallet-following:

- The u32 tag in the ComputeBudget tail is a signal id: 470 ids over 2,200 positions, shared by the buy and every sell of a token, reused across 1–8 tokens.
- For the router's 0x1c/0x22 buys the id maps one-to-one to the whale wallet passed as account 19 (82 of 82).
- Among ids used for several tokens, 50% have one and the same creator on every token, and 60% share one pre-entry buyer across all tokens.
- 203 creators were sniped two or more times (1,391 positions, +223.6 SOL). Examples: `6FGsiDL3…` 70 tokens (56 in the create slot), `29yFzeBZ…` 63, `bwamJzzt…` 53, `D9gQ6RhK…` 52, `6gAgy3F1…` 44.
- 364 of 425 direct-buy positions that share an id with a 0x1c whale show that whale as a pre-entry buyer.
- The creator is a pre-entry buyer in 63% of all positions; in slot-0 entries the creator's own buy precedes the target's in 1,192 of 1,192 covered cases.

Independent confirmation (entry-logic verifier, 603 cut-ins aged ≥ 2 slots): one of the 82 whale wallets exposed by the router buys inside the 400 ms trigger window in 63.7% of cut-ins; the whale mapped to the entry's own signal id buys in the window in 61.4% (81% where the id-to-wallet map is known); the largest trigger buyer is a listed whale in 40.5%. For creation entries the creator is the largest pre-buyer in 80% and the top-50 creators cover 49.6% of entries. Re-entries on a mint are a *different* signal wallet firing (94% carry a different id than the first buy), not price momentum.

Counter-evidence (entry-logic agent): the pre-entry buyers are diverse (2,184 distinct wallets over 2,126 positions; the single most frequent wallet precedes only 3.2% of entries, and the largest pre-buyer belongs to a top-10 recurring wallet in only 11.2%). Reconciliation: the followed set is *large* (470 signal ids, 203 repeat creators, at least 82 whales), so "copy a handful of whales" is wrong, but "enter on any anonymous 1 SOL spike" is also wrong: 35% of cut-ins have no listed wallet within ±1 slot and could be either an unlisted tracked wallet or a flow trigger. Treat the creator list as proven, the whale list as proven for the 0x1c route, and a residual flow-based trigger for cut-ins as possible. Copiers of this wallet (section 7.5) show the same pattern one level down: they follow the target.

The lists (dev wallets, whale wallets, most frequent prior buyers) are in the blueprint under `entry_engine.signal_model.tracked_wallets`.

### 4.2 Slot-0 creation snipes (1,328 positions)

- Trigger: `create_v2` by a tracked creator, normally with the creator's own buy in the same transaction (dev buy present in 91%; dev buy p25/p50/p90 = 0.99 / 2.96 / 5.0 SOL). The dev buy is a feature of these launches, not a gate: launches the bot attempted but never entered have the same dev-buy distribution (p50 3.0 SOL, 15.7% with none), 302 attempts targeted launches with zero dev buy, and the entered share *falls* with dev-buy size (competition, not selection). Router buys on creation snipes carry `deadline = create_slot + 1` (92%) or `create_slot + 8` on the Helius lane.
- Landing: same slot as the create in 100% of cases, 27 / 93 / 379 tx indices (p10/p50/p90) after the create and 19 / 88 / 369 after the creator's buy, with 1–5 other successful buys ahead (p50 3).
- Pre-entry state (previous slot plus same slot before the target): buy volume p10/p50/p90 = 0.07 / 6.05 / 11.9 SOL, largest single buy 0.07 / 2.96 / 5.9 SOL, unique buyers 1 / 3 / 5, curve real SOL before entry 0.07 / 6.05 / 11.9 SOL.
- **CLAUDE.md hypothesis "pre-entry volume ≤ 0.05 SOL": rejected.** Only 9.4% of slot-0 entries had that little volume, and the target was the first buyer in 7.8%. It enters *behind* the dev buy and a few snipers.
- PnL by largest pre-entry buy: < 0.5 SOL → +131 SOL on 173 positions (win 60%); 0.5–2 SOL → +21 SOL on 259 (win 30%); 3–5 SOL → +101 SOL on 376 (win 52%). PnL by curve SOL before entry: 0–1 SOL → +135; 20–40 SOL → −14 (n=28). Entries above 30 SOL of curve liquidity lose.
- Size: a per-signal parameter (1.2 / 1.8 / 3.0 SOL dominate; 4.2, 6, 7, 9.2 for large-dev-buy launches). Spearman(size, curve SOL) = 0.17, so no continuous sizing rule exists. The creation ladder {1.2, 1.5, 1.7, 1.8, 3.0, 4.2, 6, 7, 9.2, 13.5, 15} and the cut-in ladder {2.0, 2.5, 3.0, 3.5, 4.0, 4.3, 4.5, 5.0} are disjoint except 3.0 (25 of 2,126 entries cross ladders), so the size alone identifies the engine. Within the creation ladder, 67% of repeat-creator positions use that creator's modal size (e.g. `6FGsiDL3…` 1.2 SOL in 70% of 70 launches, `dtrzJPj7…` 1.8 SOL in 92% of 38): size is a per-creator setting. Launches with no dev buy get the largest sizes (3.0 × 50, 7.0 × 16). PnL by size: 1.2 SOL +13 (win 31%), 1.8 SOL +57 (47%), 3.0 SOL +177 (56%), 7.0 SOL +35 (68%).

### 4.3 Wallet-follow cut-ins (800 positions)

- Trigger: a buy by a tracked wallet on an existing curve. The trigger sits in the entry slot in 71% of cases (target lands 2 / 57 / 284 tx indices later, p10/p50/p90) and in the previous slot in 29% (the continuous 400 ms window crosses the slot boundary; 46% of pre-entry trades are in slot N−1).
- Pre-entry window: buy volume p10/p50/p90 = 1.08 / 4.43 / 8.76 SOL, largest single buy 0.99 / 2.42 / 4.44 SOL (≥ 1 SOL in 88%, ≥ 0.5 SOL in 95%), unique buyers 1 / 3 / 6 (≤ 2 in 46%, ≤ 3 in 64%), curve real SOL 2.5 / 13.6 / 36.9, token age p25/p50/p75 = 3 / 46 / 216 slots.
- **CLAUDE.md hypothesis "≥ 1 SOL within 400 ms, 1–2 key buyers": consistent as a description (88% satisfy it) but it is not the gate.** The volume is one tracked wallet's buy; anonymous spikes on untracked wallets are ignored. Signal coverage with the explicit whale list: 47% of cut-ins have a listed whale trading within ±1 slot, 22% have the creator trading, 35% have no identified wallet (tracked wallets that never appeared in a 0x1c instruction).
- The target never front-runs the whale: it lands before the whale's buy in 1.8% of same-slot cases.
- PnL by largest pre-entry buy: 1–2 SOL → +83.8 SOL on 266 (win 58%); ≥ 5 SOL → +5.7 on 49 (47%). PnL by curve SOL: 20–40 SOL → +52 (win 61%); 40–85 SOL → −5.0 (45%).
- Sizes: 3.0 SOL (265), 2.0 (176), 2.5, 3.5, 4.0, 4.4; mildly larger on deeper curves.

### 4.4 The 0x1c whale back-run route

Data: `1c | u64 deadline | u64 sol_in | u64 min_tokens_out | u8 0 | u64 X | u8 1`, 20 accounts, account 19 = whale wallet W. The router executes only if `lamports(W) < X` (error 2801 otherwise); X equals W's balance *before* its pending buy in 681 of 685 cases. The bot therefore sprays 4–30 copies over four relays the moment it sees W's buy, before knowing whether it landed. Outcome in the window: 311 intents, 20 landed, 2,098 copies failed on slippage (481) because W's buy moved the price past `min_tokens_out`, 558 executed before W's buy (2801), 2,820 duplicates. It is a low-yield route but it is the clearest proof of pre-landing visibility (section 8).

### 4.5 Routes, slippage, throughput

- Engine B (nonces `59YRdA…`/`C6LciT…`, slot-0): one direct `buy_exact_sol_in` copy with a priority fee **and** one router 0x0e copy on the Jito/Helius/bundle lane for the same intent; whichever lands first wins, the other fails on `CreateAccountWithSeed` (same seed). Landed split 748 direct / 580 router.
- Engine A (nonce `B6hb9T…`, cut-ins): direct copies with per-transaction simulated CU limits and zero or low priority fee plus Jito outbid tips; 0x1c sprays; some 0x0e. Landed split 645 / 17 / 137.
- Slippage: `min_tokens_out` is not a fixed percentage of the landed state. For creation entries it is a **per-signal constant** applied to a deterministic reference: `min_out = tokens_out(reference_state, size) × (1 − s[id])`, with `s` spread only ~0.02 within one signal id versus 0.22 across ids (some ids use an absolute token floor of ~8.1e12); against the state that actually landed the tolerance is p10/p50/p90 = 4% / 11% / 40%. For cut-ins `min_out` sits ~10% below `tokens_out(state at end of previous slot + own size)` with wide dispersion (IQR 5–14%). Like-for-like on direct copies, the 6042 failure rate is 37% for creation sizes, 62% at 3.0 SOL and 76% for cut-in sizes (1.2 SOL 29%, 2.0 42%, 3.0 62%, 4.0 86%, 4.5 93%).
- Failure handling: after a 6042 the bot abandons the mint in 55% of cases (1,540 mints attempted and never entered); retries are fresh triggers p50 75 slots later with a recomputed size (89%) and a lower `min_out` (0.76×); a failed creation snipe is never retried as a creation snipe.
- "Plain" direct buys (no nonce, no Lighthouse; 67 of 67 landed) are backrun placements: 29 of 31 slot-0 cases land at dev-buy-transaction index +1 (26 at `create_txi + 1`), 34 of 35 cut-ins at `trigger_txi + 1`. They pay ~0.48 M lamports of priority fee and a 35 M lamport tip to Helius Sender (40) or bloXroute (16), so this is a tipped backrun-bundle lane, not the tip-less bundle mode of section 5.3; either way it requires the trigger transaction's bytes before it lands.
- Route choice between direct and router for creation snipes correlates with the upcoming leader (bimodal per leader) because of relay connectivity, but 21 of 59 frequent leaders are mixed and winners alternate inside them: the data cannot distinguish a leader lookup table from a two-lane race under one nonce, and the race fits better. A copycat should multicast both lanes under one nonce rather than pick by leader.
- Re-entries: 179–195 re-buys after a full exit (p50 329–413 slots later, at 1.46–1.49× the first entry price) and ~30 add-ons after partial sells; they are fresh triggers from a different followed wallet on the same mint (94% carry a different signal id); multi-buy positions +99 SOL, win 61%.
- Throughput: 19–86 entries per hour with no idle hour, entry gap p50 167 slots, at most 12 concurrent open positions, max open exposure 56 SOL on a 73–110 SOL working balance; at most 3 nonces in flight per slot.

## 5. Landing engine and transaction construction

### 5.1 Templates (answers to the construction questions)

Direct buy: `[AdvanceNonceAccount | SetComputeUnitLimit+tail | SetComputeUnitPrice+tail | CreateAccountWithSeed | InitializeAccount3 | pump.buy_exact_sol_in (24 bytes) | SystemTransfer tip]`. Non-nonce variant replaces ix0 by Lighthouse `assert clock.slot <= deadline` (deadline = landing + 7 or 8).

Router buy 0x0e: `[AdvanceNonceAccount | SetComputeUnitLimit 100,990 | CreateAccountWithSeed | CUSTOM 0x0e | tip]` (tip omitted in bundle mode).

Sell: `[SetComputeUnitLimit 160,000+tail | CUSTOM 0x07/0x09/0x1f | Token.CloseAccount iff keep == 0 | tip]`, three copies to three node1 accounts, 27% with an extra Jito copy. Quick first chunk: `[AdvanceNonceAccount | CU limit 100,000 | CU price | CUSTOM 0x07 | tip]`, one copy.

- **Why AdvanceNonce first.** All multicast copies of one intent share a durable nonce, so only one copy can ever execute; the losers are rejected by validators before execution at zero cost. It also removes blockhash expiry. Four nonces with engine affinity (A: `B6hb9T`; B: `59YRdA`, `C6LciT`; sells: `BqA2ay`), never two uses in one slot, reuse as early as the next slot.
- **Why CreateAccountWithSeed + InitializeAccount3 instead of an ATA.** Cheaper (≈150 CU + 4–6k CU versus 20–27k CU and six accounts for the ATA program, which the wallet never uses), the address is deterministic per intent so every copy targets the same account and the second copy fails at `CreateAccountWithSeed` (`AccountAlreadyInUse`, a second dedup layer), and a fresh 12-hex seed per intent gives every re-entry a new account. Space 182 / 2,157,600 lamports for Token-2022 mints (165 + AccountType + ImmutableOwner + TransferFeeAmount TLV, a one-size-fits-all allocation) and 165 / 2,039,290 for legacy mints.
- **Why InitializeAccount3 is inside the program for 0x0e.** The router issues it itself right before `pump.buy`, so the deadline, "token not initialized" and slippage checks abort before the account is touched, and the transaction saves a top-level instruction; rent was already paid by the top-level `CreateAccountWithSeed` and reverts if the transaction fails.
- **How the account is closed after a full sell.** The router never closes accounts. The bot appends a top-level `Token.CloseAccount` at custom_ix+1 when `tokens_to_keep == 0` **and** the position was opened on a nonce-lane copy (2,300 of 2,309, never on keep > 0), using the token program that owns the seeded account (0 mismatches). Positions opened on a Lighthouse, plain or 0x1c copy get no close in the final sell (111 of 114 no-close finals) and are swept 25–33 slots later by a 4–5-copy standalone close; the 365 `IncorrectProgramId` failures are the losing copies of that sweep, executing after the winner already closed the account (owner is then the System program). Duplicate sell copies fail with 170 (nothing to sell) or panic (account closed).
- **ComputeBudget tail.** 7 bytes on buys = `u32 signal_id | u8 lane | u8 attempt | u8 class`; 5 bytes on sells = `u32 signal_id | u8 lane`. Proven: the id groups every copy and route of one signal and is reused across 1–6 mints; each whale wallet maps to one id (75/75) but an id can cover up to 5 whales; the attempt byte counts re-send rounds. The lane and class bytes are labels without a verified meaning (lane 16 also appears on nonce-lane buys); a copycat only needs distinct bytes per copy.

### 5.2 Priority fees

`fee = 5000 × signers + ceil(cu_price × cu_limit / 1e6)` in 14,062 of 14,062 transactions; `cu_price = floor(F × 1e6 / cu_limit)` for a round lamport target F (or +111 micro-lamports on node1 copies).

Engine B ladder (direct slot-0 buys): 1.2 SOL → 10,500,000 lamports; 1.8 → 36,000,000; 3.0 → 68,500,000; 4.2 → 127,500,000 (or 115 M / 105 M); ≥ 3 SOL also use a flat 115,000,000 lane, and 6–13.5 SOL buys go to 0.66–2.4 SOL (max 6.94 SOL), so 115 M is a lane, not a cap. Each ladder value has a second lane at ×1.01 chosen ~50/50 per intent at first send (not an escalation: no same-mint retries within 12 slots, lane constant within an intent) and the ×1.01 lane does not land better. Engine A: fee 0 with a Jito/bundle tip, or a low lane 2.28–3.8 M, or 23–115 M. Failed copies pay the full priority fee (155.6 SOL in 48 h).

**Dynamic scaling verdict.** Priority fees do not scale with pre-entry volume (Spearman 0.04), competitor fees (0.14–0.19), congestion (0.03–0.16) or dev-buy size; they are a per-size ladder (operator config that was retuned inside the window: the router bid base moved from 15.75 M / 54.0 M / 102.75 M on day 1 to 14.91 M / 51.12 M / 97.27 M on day 2, ×0.947). Tips do not scale except the router "bid" and one fee-tier step: the node1 buy tip is 11,000,000 instead of 1,100,000 when the copy's priority fee is ≥ ~0.2 SOL (100% at ≥ 200 M lamports, 0% below 100 M, independent of size).

### 5.3 Tips and relays

Flat constants: node1 1,000,000 (sells, 98.5%) / 1,100,000 (buys); Jito 110,000 (sells, 98.6%); Helius Sender 200,000 (dual-mode minimum, 70% of its sells) or 1,500,000 (24%) / 1,100,000 (buys); multicast copies 1,000,000 each to LandXXx, J4cL8c22, Helius, Nozomi. Large Engine-A tips ending in …001 (31,050,001 × 8, 32,000,001 × 6, 60,001,201 × 4) are constant ladder values with a "+1" marker, not outbids of an observed competitor (0 of 92 cases have any competitor within 3 lamports). The only priced value is the 0x0e "bid", delivered as a Jito tip, a Helius tip or the bundle carrier's priority fee: one value per intent from a per-size ladder with two coexisting lanes (X and 1.01X), ≈1.3% of size at 1.2 SOL, 3% at 1.8 SOL, 4–6% at 3 SOL, 17–25% of size for 6–9.2 SOL buys on curves holding 8–16 SOL, max 18 SOL (Helius) / 9.4 SOL (carrier).

Relay outcomes: node1 wins 59.6% of landed direct buys and 62% of sells; it is a shared, multi-customer landing service (6–7 distinct payers per tip account), and the target sends every direct buy to a single account (`node1CVxt…`) and sells to three of the four. The Jito copy of a sell beats the node1 copies because it is scheduled earlier in the block (tx index gap p50 160; Jito sells sit mid-block at txi p50 548, not at the top). Helius Sender lands on a 162-leader set (HEL1USMZ, Fd7btgy, E1r4Psq = 48%). Bundle mode (tip-less, fee-less trade + 304-CU carrier paying the bid as priority fee; 363 carriers, 71.1 SOL) is accepted only by a 54-leader subset (22% of slots, 52 also Jito leaders); the pair is contiguous in 94% of cases but the carrier's fee does not buy block position (r = −0.01), so these leaders are not running a fee-priced atomic bundle stage; their software is unverifiable from chain data. Leader awareness exists only at the route level (router/bundle/Jito preferred on those leaders); node1/Helius copies still land there (130 / 101 direct-nonce landings).

### 5.4 Compute budgets

Fixed constants per route, unchanged across the window and across token programs: direct buys 97,290 for sizes ≤ 3.0 SOL and 89,790 for ≥ 4.2 SOL (no mint carries both; consumed p50 72.6k, ratio 1.34), router 0x0e 100,990 / 94,490 by the same size split (ratio 1.33), sells 160,000 multicast (2.7× the 58k consumed) / 100,000 nonce, 0x1c 150,000 / 300,000, AMM buys 138,500 (1.53×), carriers 304, standalone close 50,000. Engine A uses per-transaction simulated limits (limit − consumed p50 ~6,000 CU). Two of 38,128 transactions failed on CU exhaustion. The user's hypothesis (fixed budgets from pre-simulated transactions) is confirmed for engine B, the router and sells; the "1.3×" headroom holds for buys only.

## 6. The custom program

Purpose, proven from the disassembly and 29,881 router transactions:

- Stateless, no PDAs, no fee, no CloseAccount, no `complete` check; 19 accepted opcodes, 7 used (0x07, 0x09, 0x0e, 0x1c, 0x1e, 0x1f, 0x22).
- **Sells (100% via the router).** `07 | keep | min_sol_out`: the program reads the token account balance and sells `balance − keep` via `pump.sell`. Copies need no balance knowledge, so three relay copies can be sprayed; the duplicate that arrives second aborts with 170 (keep ≥ balance) for 5,000 lamports and its tip transfer reverts. 0x09 does the same on PumpSwap, 0x1f on USDC-quoted curves with `sell_v2`. `GsaJ3…` is the *same compiled binary* (byte-identical in every ELF section) deployed a second time under another program id and upgrade authority; it carried the 0x1f and USDC-quoted 0x09 sells. One program is enough for a copycat.
- **Buys via the router (0x0e, 739 intents, 99% landed).** `0e | deadline | sol_in | min_tokens_out`: checks `clock.slot ≤ deadline` (101), returns Ok silently if the mint does not exist yet ("token not initialized"), parses the curve, computes `amount = min(vtok − floor(vsol·vtok/(vsol+sol_in)) − 1, real_token_reserves)` (exact in 717/717), sets `max_sol_cost = 1.02 × sol_in`, issues `InitializeAccount3` and `pump.buy`, and enforces `min_tokens_out` before and after the CPI (481). This is chosen when the intent goes through the Jito / Helius / bundle lane where the tip carries the bid and no priority fee is paid.
- **Why most buys are direct `buy_exact_sol_in`.** Pump implements exact-in natively, the direct copy needs fewer CUs and bytes, and it is the copy that carries the priority fee on the validator/relay lanes. The same intent is sent both ways.
- Error 481 "too fast" in the earlier memo is corrected: the string "too fast" is logged only when an account owner mismatches (never in the window); 481 is the slippage guard, and 0x1c copies with 481 executed 12–6,457 slots *after* the create.
- Re-implementation: yes. Every byte layout, guard order, formula, account order and error code is in `docs/verified/target_system.json`; the used surface is seven stateless handlers over pinocchio with two CPIs. The 0x22 AMM buy is broken against the current AMM (32-byte payload rejected, 0 successes) and should be fixed rather than copied.

## 7. Exit engine

- **Chunk arithmetic (proven on 5,068 of 5,068 non-final sells).** `unit = R // 100`, `chunk_k = unit × P_k`, `keep_k = R − unit × cumP_k`, final chunk `keep = 0`; R is the raw balance of the seeded account at ladder start; `min_sol_out` is always 0.
- **Ladders (percent of original).** 100 (590 positions, −46 SOL); 30/17/17/17/17/rest (242); 35/rest (223); 40/rest (212, +53 SOL); 35/60/rest (105, +53, win 88%); 40/30/rest (93); 60/rest (80); 35/30/30/rest (63, +41); 40/20/20/rest (58); 20×5; 17×5+15; and 300 rarer variants. The family is set by the first chunk; the continuation adapts at checkpoints.
- **Timing is a tick schedule chained from the previous landed chunk.** Quick class (766 positions, +294 SOL, win 62%): 35% (59%) or 40% (37%) sold at T+0 (483) / T+1 (217) / T+2 (66) through the nonce path, landing in the buy's own block 26–1,095 tx indices later (p50 167), at price 1.00 / 1.13 / 1.37× (p10/p50/p90). Dump class (590, −46 SOL): 100% at T+5/6 (434) or T+3 (95) at price p50 1.01× — a follow-through timeout, not a price stop. TWAP class (261, existing curves entered p50 333 slots after creation): 30% at T+10 then 17% every +8 slots measured from the previous landed chunk (consecutive gaps uncorrelated, no catch-up), rest at T+58. Late60 (87, +31.5): 60% at T+11, 40% five slots later. 40/20/20/20 at T+7,+6,+5,+5.
- **Momentum-hold skip rule (verified).** A scheduled tick is skipped (no transaction sent) when the price at the tick is ≥ ~1.1× the previous chunk's price or net buy flow since the previous chunk is positive; the chunk is re-evaluated one tick later (15.4% of TWAP intervals are 15–18 slots with zero attempts in between; skip rate 58% when price ≥ 1.1×, 0% when < 0.9×). The only conditional element is a hold, never an early sell.
- **Checkpoint rules.** Robust under time-split cross-validation: at T+5/6 without a quick chunk, sell 100% if price < ~1.13–1.15× entry or net flow since entry < ~1.9–2.6 SOL (accuracy 0.75–0.78 vs base 0.63); at T+10/11 after a quick chunk, sell the remainder if price < ~1.07–1.16×, otherwise sell 60% and keep a 5% moonbag sold one tick later. Not robust (do not copy as stated): the exact T+0 quick trigger (post-entry same-slot buy flow ≥ ~2.5 SOL or price ≥ ~1.09×, accuracy 0.73 vs base 0.65, threshold moves between 1.6 and 4.4 SOL across halves) and the "hold everything at T+10 when price ≥ 1.5×" rule (below base rate out of sample).
- **Profiles.** The 35% vs 40% first chunk is a per-profile constant configured together with the quick sell's priority-fee tier and tip (e.g. cu_price 202,500 → 40% in 66/66; 4.8 M → 35% in 55/55; multicast quick chunks → 40% in 48/48); the buy's nonce account partitions the sell tiers, so several strategy profiles run concurrently on the wallet.
- **No R_hold, sell-pressure or completion trigger.** Only 2.6% of chunks fire off-schedule, and those had less preceding sell volume (1.27 vs 2.81 SOL). Final chunks land at 2–42% curve completion. Global replay features at the dump: cumulative global sell volume since entry p50 0 SOL, p90 4.3 SOL; price 0.93× p50.
- **No stop-loss and no hold timeout**: per-ladder hold p10/p50/p90/max = 5 / 17 / 61 / 461 slots; the schedule ends itself.
- **Exit quality.** Within 12 slots after the last chunk the price reached at most 1.04× (p50) / 1.46× (p90) of the exit price on slot-0 tokens; little is left on the table.
- Sell mechanics: 3 copies to three node1 accounts at 1,000,000 lamports (+1 Jito copy at 110,000 in 36–40% of multicast sells), no priority fee, CU 160,000, winner is the first on-chain copy (7,699 of 7,714), all copies land within one slot in 94–95% of sells. The nonce-path quick chunk pays a priority-fee tier (1.7 M micro-lamports in 62%, else 4.5 M / 4.8 M / 11 M / 12 M / 202.5 k) and a tip of 1,500,000 (29%), 110,000 (29%) or 200,000 (27%) lamports to a rotating relay set (node1, Jito, Astralane, bloom, Helius accounts). Final sells of positions bought without a nonce (Lighthouse or bundle-mode buys) omit the CloseAccount (111 of 120) and rely on the standalone close sweep.

### 7.5 Copy-traders on this wallet

Three third-party wallets copy the target and confirm how visible it is: `3ct4z3q2…` runs an on-chain state machine (program `F7hM…`) that passes the target's wallet, the token creator and 1–3 create-slot buyers as observation tuples (balance snapshots refreshed every send), starts 1–10 slots after the target's buy and spams ~10 transactions per slot until a client-configured expiry of 59 slots (99.6% fail because the action condition is unmet). Its 19 fills are 1.0 SOL local-pullback buys placed 1–2 slots after a tracked wallet sold ≥ 3 SOL, always after the target's first chunk, exited 3–30 slots later before the target's next chunk. `FtHGnZ…` and `DEV1sH…` use the CopyX product (`jitodontfront…WithCopyXTrader` marker plus the target's pubkey in a ComputeBudget account list), buy 0.1 SOL and land 33–697 tx indices after the target in the same slot; their fills absorb only 3–22% of the target's first chunk. None of them front-runs the target. The target's four public nonce accounts and seeded accounts make it trivially detectable; random seeds and account closing slow copiers by a few slots at most.

## 8. Stream architecture (your question)

**You are right about the holding phase and partly right about entries.**

- *Entries need a pre-landing view of the tracked wallets' transactions (strong inference, not proof).* [**2026-09-14 — this inference is now assessed as NOT SUPPORTED; see `docs/final_system/VISIBILITY_LATENCY.md` section 4. The 558 are failed copies that bought nothing; error 481 (2,098) is the slippage guard, so the route also fired *after* the whale's buy; and the balance snapshot needs only an account subscription. A bot reacting to a pre-confirmation and firing into the next slot reproduces the same signature, because a pre-confirmed transaction can still fail to land.**] The 0x1c guard snapshots the whale's balance *before* its buy and 558 copies executed before that buy landed, which is only possible if the bot saw the whale's transaction before the leader executed it. Backrun-lane buys land at exactly `trigger_txi + 1` (34 of 35 cut-ins, 29 of 31 creation snipes behind the dev buy), i.e. the target places its buy directly behind the trigger transaction, which needs the trigger's raw bytes before inclusion. Excluding that lane, cut-ins land 3 / 6 / 65 block positions (p05/p10/p50) after the signal wallet's buy in the same slot and slot-0 buys 17 / 28 / 93 positions after the create; block position tracks arrival order (the target's high-fee buys rank first by price yet sit mid-block), so same-slot reaction to a same-slot signal implies pre-confirmation observation. Router buys carry `deadline = signal slot + 1` and 80% land in that slot. A processed-commitment gRPC stream would land one slot later, and the creation-snipe economics (+340 SOL at 45% win) would not transfer to it. Helius Preconfirmations (`preconfSubscribe`: scheduled-transaction frames, 18-byte header plus the full transaction bytes, 5–50 ms ahead of shreds) fits the creation snipes; for the whale back-runs, the fraction of copies that executed before the whale's transaction points to an even earlier, mempool-style source (a validator/relay pending-transaction tap such as the private `node1` relay it already uses). On-chain data cannot tell those two apart; both are "before the block".
- *The holding phase does not need transaction decoding.* Chunk exits follow a schedule with checkpoints at T+5 and T+10 and 8-slot gaps; only the T+0 quick chunk uses same-slot flow. A LaserStream account subscription on the BondingCurve account (reserves at offsets 8/16/24/32 after the 8-byte discriminator) gives global buy/sell pressure and price without decoding Axiom/Padre/DFlow payloads, exactly as you described. Preconfirmation frames would require decoding every router's instruction bytes to see sells, so they are the wrong tool for holds; your decoded `docs/verified/*.json` files are useful for the copycat only if you want sub-slot exit reactions, which the target itself does not do.

## 9. Corrections to the premises

| Premise | Finding |
|---|---|
| Cut-ins are triggered by anonymous sub-400 ms volume spikes ≥ 1 SOL | The trigger is a tracked wallet's buy; volume ≥ 1 SOL is a by-product (88%) |
| Slot-0 snipes enter at ≤ 0.05 SOL pre-entry volume | Rejected (9.4%); the bot enters behind the dev buy (p50 3 SOL) and 1–5 snipers |
| Tips scale with spike size / congestion / slot-0 status | Tips are flat; only the router bid scales with size and curve depth |
| Exits chunk on R_hold decay, sell pressure or completion milestones | Exits are a slot schedule with price/flow checkpoints; no such triggers |
| A price stop-loss exists | It does not; single dumps are T+5/6 timeouts |
| The router's 481 "too fast" means the buy landed before the create | 481 is the slippage guard; "too fast" never fired |
| `docs/decoding/targetsystem.json` | Ten substantive errors corrected in `docs/verified/target_system.json` (wrong pump program id, router id typo, missing deadline field in 0x0e, keep-vs-amount semantics, wrong mint indices for 0x09/0x1f, missing 0x1c/0x1e/0x22 routes and error table) |

## 10. Confidence and open questions

Proven: router layouts, guards, error codes and math; chunk arithmetic; tip constants; fee identity and ladders; CU budgets; nonce policy; close policy; slot-0 landing statistics; signal-id ↔ wallet mapping for 0x1c.

Strong: wallet-following as the general entry model (creator repeats, common pre-buyers, id reuse); exit schedule classes; leader-aware bundle routing; relay identities for node1/Helius/Jito/Nozomi/Astralane.

Inferred (accuracies given in the blueprint): the T+0/T+5/T+10 checkpoint thresholds; the 35% vs 40% first-chunk choice (unexplained); the engine-A low/high fee lane choice.

Do not rely on: buy size as a function of curve state; the tail-byte semantics beyond "one id per signal, distinct bytes per copy"; the identity of the 54 bundle-mode leaders' software (a fee-priced bundle stage was tested and does not fit); any "outbid" logic (none exists); the T+0 quick-chunk threshold and the T+10 hold rule; every numeric ladder as a *formula* (they are operator configuration and were retuned inside the window).

Verification record: five analysis agents, ten adversarial verifiers and a completeness critic; 21 findings were refuted or corrected and the deliverables were regenerated after the last verdict. The critic's remaining gaps: no slot-congestion regression (only hour-of-day and competitor-fee tests were run), no continuous cross-slot competitor p50/p75/p99 table (entry-slot medians only), no reserve-shift table per bucket, USDC-curve rules unanswerable at n = 1 mint, the origin of the follow list unknown, and the pre-landing feed vendor unidentifiable from chain data.

Open: which wallets are on the list beyond the 82 whales and 203 repeat creators observed (35% of cut-ins had no identifiable listed wallet in ±1 slot); the exact pre-landing feed vendor; the generating function of the router bid base values.

## 11. Copycat feasibility

Yes on both counts. The router can be re-implemented from `docs/verified/target_system.json` (stateless pinocchio program, two CPIs, seven handlers). The trading system can be rebuilt in Rust from `math_engine_blueprint.json`: a wallet-list signal layer fed by a pre-landing transaction stream (Preconfirmations or a relay tap) for entries, LaserStream account subscriptions on bonding curves for holds, durable-nonce multicast with the fee/tip tables for landing, and the chunk schedule for exits. Improvements the data suggests: cap curve liquidity at entry (≥ 30 SOL loses), drop the 0x1c spray (6% hit rate, 5.5 SOL of tips burned), re-price rather than burn 155 SOL on slippage failures (send fewer direct copies or use the router's on-chain exact-in for all lanes), and skip the 1.01× fee lane, which never landed better.
