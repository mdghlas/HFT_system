# Program + bot + streams — the Phase 1/2 design, from the target's verified surface

Written 2026-09-17 (study session 3), answering the user's deep design questions before Phase 1 code.
Every "[measured]" fact cites a file in this tree; "[design]" is a decision with its reason; "[helius]"
is from the live Helius docs read on 2026-09-17 (LaserStream, Sender, preconfSubscribe pages). The source
for his execution surface is `research/docs/verified/target_system.json` (SBF disassembly of his router
`3hGfVcg8…`, correlated on 29,881 router + 7,269 direct transactions) and the pump.fun IDL in
`research/docs/idls/`.

## 1. His full instruction set, and why we copy two

His system is **one custom router program** (`3hGfVcg8…`, and a byte-identical twin `GsaJ3Cw…`) whose
first data byte is an opcode, plus **direct calls** to pump.fun and PumpSwap. The router is a thin
dispatcher: no state, no PDAs, every CPI signed with `signers_len=0` [measured: `custom_program_dispatch`].

**His opcodes** [measured: `custom_program_routes`, `accepted_opcodes`]:

| op | name | what it does | used? | why we do / don't copy it |
|---|---|---|---|---|
| `0x0e` | BuyCurveSolExactIn | curve buy, SOL in, computes token amount, `InitializeAccount3` **inside**, CPI `pump.buy` | 698 landed / 3 failed — his best route | **this is our `buy_guarded`** minus the trigger guard when we don't need it |
| `0x1c` | BuyCurveSolAfterTriggerWallet | `0x0e` + a **trigger-wallet lamport guard** before the CPI | 20 landed / 5,485 failed | **this is our `buy_guarded` with the guard** — the copy primitive |
| `0x1e` | BuyCurveUsdcExactIn (buy_v2) | same, USDC-quoted | 2 txs | no: SOL only [design] |
| `0x22` | BuyAmmAfterTriggerWallet | guarded **PumpSwap AMM** buy | 0 landed — **broken in his own code** (payload the AMM rejects) | no: AMM entries cost 62%/SOL [measured: step 12] and his is broken |
| `0x07` | SellCurveSol | curve sell of `balance − tokens_to_keep` | 6,974 | **this is our `sell_keep`** |
| `0x09` | SellAmm | PumpSwap sell of `balance − keep` | 718 | only as the **migration exit** (§3), not a normal path |
| `0x1f` | SellCurveUsdc (sell_v2) | USDC-quoted curve sell | 22 | no |
| `0x01,08,0b,0c,10,12,13,14,1b,20` | accepted, unused | dispatch stubs | 0 | no |

Plus **direct** (no router) `buy_exact_sol_in` (curve), `buy_exact_quote_in` (AMM),
`buy_exact_quote_in_v2` (USDC) [measured: `direct_routes`].

**Why two instructions for us.** His thirteen live opcodes are four venues (curve SOL, curve USDC, AMM
SOL, AMM USDC) × {guarded, unguarded} × {buy, sell}, plus dead stubs. Our study says copy **curve, SOL,
at position 1** and nothing else pays after cost. So the whole matrix collapses to **one guarded curve buy
and one curve sell** [design; the pinned "don't copy his full breadth before the narrow version is proven"
rule]. Everything else — USDC quoting, AMM entries, the unused opcodes — is breadth we add only if a later
study of it clears the bar. Our `buy_guarded` is his `0x1c`; our `sell_keep` is his `0x07`. We fold his
unguarded `0x0e` into `buy_guarded` by allowing `tracked_balance_min = 0` (guard disabled), so it is still
one instruction.

## 2. buy_exact_sol_in: top-level direct call, or a CPI inside our program?

**His two ways of buying, measured** [measured: decoded3 route×lane breakdown, session 3]:

| route | lane | landed | failed | failed fees burned | note |
|---|---|---|---|---|---|
| `router_0x0e` (CPI inside his program) | nonce | 698 | 3 (0%) | 0.000 SOL | his **winning** route |
| `router_0x1c` (guarded CPI inside) | plain | 12 | 1,979 (99%) | 0.244 SOL | the guard aborts the losers cheaply |
| direct `buy_exact_sol_in` (top-level) | nonce | 1,350 | 2,533 (65%) | **58.1 SOL** | most of his entries, most of his burn |

The direct top-level `buy_exact_sol_in` is where he **wastes almost all his failed-copy SOL** — 58 SOL in
75 h — because a losing copy still runs `pump.buy_exact_sol_in`, hits slippage `6042`, and pays the
priority fee at `[5, Custom(6042)]` (error at instruction index 5, i.e. after the compute-budget +
create-account + init preamble). His routed `0x0e`/`0x1c` copies abort at the **guard**, at instruction
index 2–4, before the expensive CPI, so a loser costs 5,000–120,000 lamports, not 12.7M.

**CORRECTION (session 3, same day, after checking his failed transactions): the paragraph above drew the wrong
conclusion.** On Solana the priority fee is `compute_unit_price × compute_unit_LIMIT`, charged in full whenever a
transaction is included in a block, success or failure, whatever it actually consumed. Verified on his own data:
**5,802 of 5,802 failed curve buys paid exactly `5,000 × signers + cu_limit × cu_price`** while consuming a median
44,712 CU against a median limit of 150,000. So aborting early inside a program saves **no** priority fee. The
58-vs-0.24 SOL gap between his lanes is the size of the bid on those lanes (the direct nonce lane is where he bids
hard; the `0x1c` spray carries tiny fees), not where the abort happens.

What follows, stated plainly:
- **Fees and latency are identical** whether pump's buy is a top-level `buy_exact_sol_in` or a CPI inside our
  program: same bytes on the wire (±32), same arrival time at the leader, same fee rule, ~3k CU of execution
  difference (microseconds, after the ordering is already decided). Neither makes us late; neither saves a
  lamport on a failed landing.
- The only thing a program adds is **on-chain logic of our own**: the tracked-wallet guard and the deadline. The
  keep-semantics of `sell_keep` mattered for him because his spray lane could land duplicate sells; with one nonce
  per intent a duplicate cannot land, so a top-level `pump.sell(amount, min_sol_out)` with the amount the bot
  already knows is enough.
- Therefore **[design, revised]: the pump.fun buy and sell are top-level instructions built by the bot** (the
  account list copied from the trigger's own pump instruction in the pre-confirmation frame, with our accounts
  substituted), and **our program shrinks to ONE instruction, `guard { deadline_slot, tracked_balance_min }`**,
  placed before the buy: it reads the clock and the tracked wallet's token account and aborts the transaction if
  either check fails. ~5 KB, no CPI, no pump.fun account list inside it (so pump.fun upgrades never force a
  redeploy), custom error codes for metrics. The AMM sell for a migrated position is likewise a top-level
  PumpSwap instruction. (His direct lane does the same job with a Lighthouse assertion instead of an own program;
  that is the fallback if we ever want zero deploy.)
- **The only structural way to make a failed landing cost nothing is a Jito bundle**: a bundle whose transaction
  fails is dropped, never included, no fee, no tip. His bundle-mode landings (742 + 544 in-tx Jito tips = 47% of
  his winners) had invisible, free failures; his direct-lane failures paid 58 SOL. So the copy lane's fee-safe
  channel is a direct bundle to Jito's Frankfurt block engine; Sender and node1 are the speed channels whose
  failures pay the priority fee.

## 3. Migration to PumpSwap AMM — did we account for it?

Yes, and it is a small tail for us [measured, session 3]. A curve "completes" at ~85 SOL of real reserves
and liquidity migrates to PumpSwap; after that a curve `sell` returns `6005 BondingCurveComplete`. But:
- hot triggers sit at **curve p50 10.5 SOL, p90 38.8, p99 57.4** — far below 85;
- only **2.5%** of hot triggers show completion within 20 slots, and our holds are **1–6 slots**, so
  migration *inside a position* is rare.

Still handled, three layers [design]:
1. **Entry:** `buy_guarded` reads the curve's `complete` bool (byte offset 8+... in the 75-byte account)
   and aborts if already complete — we never open on a graduating curve.
2. **Normal exit:** `sell_keep` on the curve. If the curve completed during our 1–6 slot hold, it returns
   `6005`; the bot catches that and re-issues the sell on **PumpSwap** (his `0x09` path: `AMM.sell(amount,
   0)`). This is the *only* reason we implement an AMM sell — to get out of a position that migrated under
   us, never to enter on the AMM. It can be a **third program instruction `sell_keep_amm`** or, simpler, a
   direct top-level `PumpSwap.sell` from the bot (a sell has no guard to protect, so a top-level direct
   call is fine — the fee-waste argument in §2 is about *buys*, where the guard matters).
3. **Detector:** the position book watches the curve account; a `complete` flip flips the position's exit
   venue before the tick fires.

**Decision [design]:** build curve buy + curve sell first; add the AMM *sell-only* fallback in the same
phase because a stuck position is unsellable without it, but keep AMM *buys* out entirely.

## 4. The tracked-wallet balance guard — exactly how it runs before our trade

His `0x1c` guard, proven [measured: `custom_program_routes[0x1c]`, `error_codes`]: the instruction carries
`trigger_wallet_lamports_snapshot` (u64 at byte 26) — the lamport balance of the tracked wallet **that the
bot observed when it built the copy** — and account 19 is the tracked wallet. On-chain, before the CPI:

```
if accounts[19].lamports >= snapshot:  abort Custom(2801)   // they have NOT spent yet → their buy hasn't landed
else: proceed                                                 // balance fell → their buy landed → copy is valid
```

His snapshot equalled the pre-balance exactly in 681/685 failures — it is a **strict "has their balance
dropped since I saw it" test**. It answers one question atomically at execution time: *did the wallet I am
copying actually buy in this slot, or am I racing a ghost?* If their buy didn't land (or they sold first),
our copy aborts for 5,000 lamports instead of buying a coin nobody bought.

**Our version [design].** `docs/ARCHITECTURE.md` §4 already writes the guard on the tracked wallet's
**token** balance (`tracked_balance_min`: abort if their token balance for this mint is below it). That is
the right primitive and it is *stricter* than his lamport test, so we keep it. The difference from him,
stated plainly: he checks "did their SOL balance drop" (any spend satisfies it); we check "do they hold this
coin now" (only this coin's buy satisfies it):

- `buy_guarded { deadline_slot, sol_in, min_tokens_out, tracked_token_min }`, tracked wallet's token
  account passed read-only;
- on-chain: `tracked_token_account.amount ≥ tracked_token_min` else abort. The bot sets
  `tracked_token_min = 1` (or their observed post-buy balance) so the guard means **"they still hold what
  their buy gave them"** — true only if their buy landed and they haven't dumped in the same slot.

This is stronger than his lamport test (their lamports move for gas, tips, any trade; their token balance
for *this mint* moves only for *this* coin) and it is the same primitive: a read of one account's balance,
compared to a snapshot in the instruction data, before the CPI. For a **creator launch** (lane C) the
"tracked wallet" is the creator and the guarded account is the creator's own token account from the create
— same instruction, no special case.

The guard cannot be a config or a PDA; it is two numbers in the instruction data and one read-only account,
recomputed by the bot for every copy. That is why it lives in the program, not the list.

## 5. The transaction around our buy: nonce, CreateAccountWithSeed, InitializeAccount3, multicast

His buy transaction is [measured: `tx_templates`, `seeded_token_account`]:

```
[AdvanceNonceAccount | Lighthouse assert]     ← durable nonce OR a slot assert
SetComputeUnitLimit(fixed per route/size) + 7-byte tag
SetComputeUnitPrice(priority fee) + 7-byte tag
CreateAccountWithSeed(base=him, seed=12 hex, space/rent for the mint's token program)
Token.InitializeAccount3(that account, mint, owner=him)   ← TOP-LEVEL for direct; INSIDE the program for 0x0e/0x1c
<the buy: direct pump.buy_exact_sol_in, OR his router 0x0e/0x1c>
SystemTransfer tip (omitted in bundle mode)
```

Five design choices worth copying, and how we do each [design]:

**(a) The seeded token account, not an ATA.** He never uses the ATA program (0 txs). He does
`CreateAccountWithSeed(base = his wallet, seed = 12 random hex)` + `InitializeAccount3`. Reasons, measured:
- **cost**: CreateAccountWithSeed (≈150 CU) + InitializeAccount3 (≈4–6k CU) vs the ATA program's ≈20–27k CU
  and 6 accounts;
- **determinism**: the address is `create_with_seed(base, seed, token_program)` — a pure function of
  (our wallet, seed). Every multicast copy of one intent names the **same** token account, so duplicate
  copies collide and **fail cheaply at CreateAccountWithSeed with `Custom(0)` (account already exists)**
  instead of buying twice. That collision *is* his multicast dedup. We copy it exactly.

**(b) InitializeAccount3 — top-level or inside?** Two cases, and both are his:
- **Direct buy**: `InitializeAccount3` is a **top-level** instruction before the buy. We do **not** use
  this route (§2).
- **Routed buy (our program)**: the program does `InitializeAccount3` **inside**, as a CPI, right before
  `pump.buy` — his `0x0e` asm does exactly this: `CPI Token.InitializeAccount3(seeded acct, mint,
  owner=user)` then `CPI pump.buy`. **Decision: our program's `buy_guarded` does `CreateAccountWithSeed` +
  `InitializeAccount3` for the seeded account itself, as CPIs, then the guarded buy** — so one instruction
  from the bot's view, and a losing copy that finds the account already created aborts inside at the create
  step. (Alternative: keep `CreateAccountWithSeed` top-level and only `InitializeAccount3` inside; his
  direct lane does the create top-level. We fold both inside so the whole open is atomic and the dedup
  collision happens in our program where we control the error code.)

**(c) Durable nonce vs Lighthouse slot-assert.** He runs two lanes:
- **nonce lane** (`AdvanceNonceAccount` first): the transaction is signed against a durable nonce, not a
  recent blockhash, so a copy stays valid indefinitely and he can spray it across relays and slots without
  blockhash expiry. He keeps **4 nonce accounts** [measured: `durable_nonce_accounts`].
- **Lighthouse lane** (`Lighthouse assert clock.slot ≤ deadline`): a recent-blockhash transaction with an
  on-chain slot assertion instead of a nonce.

The nonce lane is what lets him **multicast the identical signed transaction to many relays** — every copy
shares the nonce, the seeded account and the tag, and only the first to land wins; the rest abort on the
guard or the account-exists collision. **Decision [design]:** we run the **nonce lane** for buys. A small
pool of durable nonce accounts (start with 2–4) on the hot key; each open picks a free nonce, builds one
transaction, and multicasts it. The `deadline_slot` guard inside `buy_guarded` is our expiry (his `0x1c`
deadline = signal slot + 7/8), so we don't rely on blockhash age. **We create and manage the nonce accounts
off-chain, once** (a `SystemProgram.CreateNonceAccount` per nonce, ~0.0015 SOL rent each, one-time) — this
is the only standing on-chain state we hold, and it is not our program's state, it is System nonce accounts.

**(d) Multicast without wasting fees.** His measured waste is **all in the ungated direct lane** (58 SOL)
and **near-zero in the gated router lane** (0.24 SOL) — §2. So our fee discipline is three rules:
1. every buy goes through `buy_guarded` (guard aborts losers pre-CPI);
2. the seeded-account collision aborts duplicates at the create step;
3. **the tip is a separate `SystemTransfer`, and on a losing copy the whole transaction aborts, so the tip
   never transfers** — his tips on failed transactions revert [measured: CENSUS costs]. Only the priority
   fee (compute-budget) is charged on a failure, and because we abort at instruction index ≤ 4 the CU
   consumed is a few hundred, so the priority-fee cost of a loser is `price × ~500 CU`, tiny.
   The number of relays per intent is then a **latency vs. fee** dial, not a correctness one: start at
   2 relays (Helius Sender + one more) and let the shadow/landing test raise it, exactly as his ~1.5
   copies/direct-intent suggests he tuned it down over time.

**(e) The compute-budget tag.** His 7-byte tail on buys (signal id, lane, attempt, class) is what let us
decode him [measured: `ANALYSIS_REPORT`]. **We carry no such tag** — our intent↔signature map stays
off-chain [design, `CLAUDE.md` §3.4]. That costs us nothing and denies the same decode to anyone watching
us.

## 6. The exit engine in the bot, and how it drives the program

The study's exits are **fixed and simple** [measured: FINAL_MATH_ENGINE.json]: lane W = sell everything at
the end of the next slot (flip); lane C good creators = hold 5 slots; protect rule = sell all if the
tracked wallet or creator sells ≥ 0.5 SOL; 90-slot timeout. No ladder, no skip overlay. So the "multiple
exit strategies" are really **one timed sale per position with two interrupts**, which maps to the program
cleanly:

- The **position book** (bot, off-chain) holds each open position: entry slot, tokens held, the exit tick
  (entry + 1 or + 5), and the protect condition.
- The **exit engine** is a per-position timer + a LaserStream watcher. It fires the sale when *the first
  of* these happens: the tick slot arrives; the tracked wallet/creator sells ≥ 0.5 SOL (protect); the
  curve completes (migration, §3); or the 90-slot timeout.
- Firing = build **one `sell_keep { tokens_to_keep: 0, min_sol_out }`** (curve, or AMM on `6005`),
  multicast it. The program sells `balance − 0 = all`, closes the token account if `keep == 0`, done.
  `min_sol_out` is priced from the last curve reserves LaserStream gave us, at the study's fee.

The exit needs no shred speed — his ticks are 5–60 slots apart and ours are 1–5 [measured] — so exits ride
the LaserStream backbone, not the pre-confirmation lane. The **program stays a dumb executor**: it never
knows "flip" from "hold5"; the bot decides *when*, the program does *sell all except keep*. That is the
whole point of keeping exit policy out of the program (§3.4): the policy is in the `.json` the bot reads,
and changing it never touches deployed code.

**His late-sell (hold-while-green) rule** [measured: steps 09, 17]: real for him (+4.9% per green-tick
deferral on his ladders) but it **did not transfer to our triggers** (lost on both halves, step 10) except
one capped deferral on age-0 copies (+0.4 pts, not confirmed). **Decision [design]: it is NOT in the
Phase-1/2 exit engine.** It is coded as an *optional overlay* the shadow bot runs *in parallel on paper*
(plain hold vs hold-with-one-green-deferral on the same triggers, decision 32) so we measure it live before
it ever moves money. Condition, if it ever arms: at a would-be tick, defer once if the live price ≥ 1.10×
the entry (or previous chunk) — the only condition that held on his confirm half.

## 7. Streams: pre-confirmation list cadence, backfill, and dynamic per-mint gRPC

Three streams, three jobs [design; `docs/STREAMS_AND_LATENCY.md`, and [helius] 2026-09-17]:

**(a) Pre-confirmation (`preconfSubscribe`) — the entry trigger.** [helius] endpoint
`wss://beta.helius-rpc.com`, `accountInclude`/`accountExclude`/`accountRequired`, **500 entries per list**,
Professional plan, **10 credits per message**, binary frame = `version | slot | txi | status | raw tx wire
bytes` (**no logs, no inner instructions** — the bot decodes the top-level instruction itself, §detector),
and **coverage is not continuous** ("scales with the share of stake forwarding to Helius").

- **What it subscribes to:** the follow list — up to 500 tracked wallets + creators — in `accountInclude`.
  A pre-confirmation frame that references a listed wallet *and* the pump.fun program is a candidate buy.
- **When the list updates, and on what:** the **scorer** owns the list and rewrites `out/follow_list.json`
  every **report round (900 s default)** [measured: `config.rs` `report_interval`]. The bot reloads the
  file when it changes and **re-subscribes** the pre-confirmation filter to the new ≤500 set. [helius]
  There is **no in-place filter update** for `preconfSubscribe`, so a list change = `preconfUnsubscribe` +
  a fresh `preconfSubscribe`; the message-loss window is one round trip (tens of ms), which is why the
  list changes on a 15-minute cadence and not per trigger. The 500 slots and the pre-confirmation cap are
  the same number, so the list can never exceed one subscription [measured: STREAM_LIMITS].
  - *On what basis a wallet enters the 500:* the tier rules of `RECOMMENDATIONS.md` C.6 — consistency gate,
    ≥10 coins, lower bound > 0, ranked by the lower bound, hot flag as the act-now trigger. The scorer
    computes this continuously (48 h recency half-life) and only the top ≤500 by follow_score reach the
    subscribed list.

**(b) Backfill (`getSignaturesForAddress` + `getTransaction`, v1) — gap repair, not a live path.** Its job
is to reconcile after any gap: a pre-confirmation slot with no coverage, a LaserStream reconnect, or a
position whose fills we didn't see. It answers "what actually happened on this account/coin between slot X
and Y" — exactly what step 16's B.4 fetch did on the target. It is **never** on the hot path; it runs
behind the position book to true up entry price, fills, and exit outcomes, and to re-price a position if
the live stream dropped. [helius] LaserStream also offers **24 h / ~216k-slot replay via `fromSlot`**, so a
reconnect within a day can replay the missed slots instead of RPC backfill — cheaper and in-order.

**(c) LaserStream gRPC — the backbone and the position/exit feed.** [helius] Business/Professional for
mainnet (100 gRPC connections on Pro), **10M account-includes per stream**, commitment
`processed|confirmed|finalized`, `fra`/`ams` endpoints, billed by data (LaserStream Plus TB tiers, overage
2 credits/0.1 MB). Our pump.fun firehose is **~36 msg/s median, 113/s p99, ≈5–14 GB/day** [measured,
session 3] — trivially within a small Plus tier.

**How to watch many bonding curves without per-mint churn — the key question.** Two ways, and the docs
decide it:

- **Naive way (rejected):** subscribe per mint — add the bonding-curve account when we buy, remove it when
  we sell. [helius] LaserStream uses Yellowstone semantics: a new `SubscribeRequest` **replaces the whole
  subscription**, and the FAQ does not promise a lossless in-place add/remove. So churning one entry per
  open/close means re-sending the full request on every trade, with a small gap each time — latency and
  loss exactly where we can't afford them.

- **Optimal way [design]:** **one standing subscription to the pump.fun program itself** (transaction
  filter `account_include = [pump.fun program]`, or the program-owned account filter), at `processed`.
  That single stream carries **every trade on every bonding curve**, so:
  - we **never subscribe or unsubscribe per mint** — the coins we hold are a subset of a stream we already
    have, and the position book just filters the firehose for our open mints locally;
  - a brand-new coin we enter is already in the stream the instant its curve trades — **zero subscribe
    latency**, which is the "on the fly without latency" the question asks for;
  - the cost is bandwidth (5–14 GB/day), which the volume numbers say is cheap.
  - The 10M-account include filter is the *alternative* for when you want only specific curves; we don't —
    the whole pump.fun program is one filter and simplest. We keep the follow list (≤500) only on the
    **pre-confirmation** lane, where the cap forces selectivity; the backbone watches everything.
  - **Dynamic per-mint is therefore unnecessary**: the "subscribe to the new curve, unsubscribe the sold
    one" problem dissolves because we subscribe to the *program*, once, and select mints in memory. If we
    ever must reduce bandwidth, LaserStream's in-place filter update (Yellowstone `SubscribeRequest` on the
    open channel) is the fallback, but at our volume it isn't needed.

So: **pre-confirmation = the ≤500 list, re-subscribed every scorer round; LaserStream = the whole pump.fun
program, subscribed once; backfill/replay = gap repair only.** Nothing subscribes per position.

## 8. Open items that need a live check (not blockers for Phase 1 code)
- pre-confirmation hit rate on *our* list, and whether one connection holds several subscriptions to shard
  past 500 later [helius: unspecified] — measured in shadow.
- LaserStream in-place filter update losslessness [helius: unspecified] — only matters if we ever leave the
  whole-program subscription.
- Durable-nonce support through Helius Sender [helius: unstated] — Sender requires a tip **and a priority
  fee**, 50 TPS, no credits; verify a nonce-lane transaction is accepted before relying on the nonce lane
  for multicast. Fallback is the Lighthouse slot-assert lane (recent blockhash + on-chain assert), which he
  also runs.

## 9. Tips, priority fees, compute budgets, nonces, copies — measured on his 75 h (session 3)

Curve buys only, his own transactions (`target_wallet/target_bodies/decoded3.jsonl`).

**Intents, not transactions.** Grouping copies by (signal id, mint, 4-slot bucket): **5,946 buy intents**. On
chain there is almost always **one** copy per intent (p50 1, p90 1), because **5,908 of 5,946 intents share one
durable-nonce account across all their copies**: the first copy to land advances the nonce and every other copy
becomes invalid and is dropped by the network **at zero cost** (never in a block, no fee). Never two landed copies
for one intent. He runs **4 nonce accounts** (`B6hb…` 4,676 uses, `BqA2…` 1,347, `C6Lc…` 1,293, `59YR…` 1,273), so at
most 4 intents are in flight at once. The only non-nonce lane is the `0x1c` spray (up to 65 copies on chain).

**Where the money goes.** 2,742 intents landed (46%); **3,204 intents (54%) never got a position and still paid
a mean 0.019 SOL each — 61.4 SOL in 75 h.** That is the "fee without benefit": the one copy that got through executed
after the price had moved, failed pump's slippage check (`6042`), and the priority fee was already committed. By lane:
lane 16 (copies on older coins) 3,497 intents, **33% landed**; lane 1 (age-0 copies) 2,208, 64%; lane 0 241, 74%.

**Relays and their tip accounts.** Each relay accepts a transaction only with a transfer to one of *its own* tip
accounts, and publishes several so that tipping transactions don't all write-lock one account (Jito 8, Helius Sender
10, …); that is why 63 distinct tip accounts appear. What each relay costs him on curve buys (copies on chain, landed
share, tip, and the priority fee on the landed ones):

| relay (tip label) | copies | landed | tip p50 / p90 / max (SOL) | priority fee on landed p50 / p90 |
|---|---|---|---|---|
| node1 | 1,431 | 36% | 0.0011 / 0.0011 / 0.181 | 0.0079 / 0.0685 |
| helius_sender | 1,262 | 22% | 0.0010 / 0.035 / 2.325 | ~0 / 0.0010 |
| nozomi (Temporal) | 1,200 | 19% | 0.0010 / 0.0011 / 0.294 | 0.0004 / 0.0133 |
| J4cL8c22 (unlabelled) | 1,030 | 7% | 0.0010 / 0.0011 / 0.011 | 0.0105 / 0.0692 |
| LandXXx (unlabelled) | 1,027 | 9% | 0.0010 / 0.0011 / 0.011 | 0.0037 / 0.0692 |
| jito (in-tx tip) | 544 | 100%* | **0.0516 / 0.236 / 15.8** | 0 |
| bloom, ste11, DiTm, Sp1x | 280–470 each | 12–28% | 0.0011 fixed | 0.001–0.004 / 0.036–0.125 |

\*a Jito tip appears on chain only when the bundle landed; 742 landed buys carry **no tip instruction** — bundle mode,
where the tip travels in a separate tiny "fee-carrier" transaction of the bundle.

So "dynamic" means two different auctions depending on the relay: on **Jito and Helius Sender he bids with the tip**
(priority fee ≈ 0); on **node1 and the stake-weighted forwarders he pays a fixed 0.0011 tip and bids with the
priority fee** (`SetComputeUnitPrice`). Compute-unit **limits are fixed per route and size class**, ≈1.33× measured
consumption: direct 97,290 (≤ 3 SOL) / 89,790 (≥ 4.2), router `0x0e` 100,990 / 94,490, sells 160,000 / 100,000 —
since the priority fee is `price × limit`, a fixed tight limit keeps the fee proportional to the price he chose.

**How big the bids are.** Landed buys: tip p50 0.0011, p75 0.015, p90 0.097, p99 0.366, mean 0.037 SOL; priority fee
p50 0.0018, p75 0.036, p90 0.097, p99 0.52, mean 0.039. The medians are tiny and the means are large: most buys are
cheap and a minority are bid hard. The bid **scales with position size** — cost/size averages 2.4% (1.5–2.5 SOL),
2.8% (2.5–3.5), 2.7% (3.5–5.5), 3.3% (> 5.5) — and with **lane**: lane 0 (creation-slot snipes) mean tip 0.153 +
priority 0.125 on 1.7 SOL positions, lane 1 0.025 + 0.028 on 1.8 SOL, lane 16 0.034 + 0.040 on 3.0 SOL. The `attempt`
byte runs 0–12: he re-sends an intent in rounds with re-priced fees, but there is no clean escalation ladder in the
numbers (attempt 0 priority p50 0.0078, attempts 1–5 0.0001–0.0038, attempts 6–7 and 11–12 0.005–0.0085).

**Sizing** [measured: step 08]. His size is **the tracked wallet's buy size × 1.0125** (the pump fee on top) for half
of his copies (ratio p10 1.00, p50 1.0125), and up to **3.5× the wallet's size** at the 90th percentile. The variant is
per wallet, not per trade: 80% of entries are at their signal id's modal size, signal id explains 86% of size
variance (tracked wallet's size band 50%, lane 20%). The ladder: lane 16 → 3.0 / 2.0 / 5.0 / 4.0 / 3.5 / 2.5 / 4.5 /
6.0; lane 1 → 1.8 / 3.0 / 1.2 / 4.2; lane 0 → 1.7 / 1.5 / 1.2 / 2.0 / 6.0 / 7.0. And the copy *filter* is on their
size: copy rate 1.8% for 0.5–1 SOL buys, 12.7% for 1–2, 17.5% for 2–3, 20% for 3–5, 11.9% for 5+.

**What we copy from this, and what we don't [design]:**
- copy: one nonce per intent shared by all copies (a pool of 4–8 nonce accounts on our key: 0.00145 SOL rent each,
  withdrawable); fixed tight CU limits per instruction (measured in tests); tip accounts chosen at random from each
  relay's published list; the tip as a separate transfer that reverts when the trade aborts; size = the tracked
  wallet's size capped by the class rule (the guard route mirrors the wallet, 1.25% on top);
- do not copy: bidding 0.1–0.5 SOL on a 2 SOL position (his p90–p99), and the lanes whose intents mostly pay
  for nothing (lane 16 lands 33%). A late copy that lands pays its full priority fee whatever we do (see the
  correction in §2), so the levers are: send fewer hopeless intents, bid within a budget, and route the copy lane
  through Jito bundles where a failure is free. Our bid is a **budgeted share of the class edge** (declared per class
  in the engine JSON, spent as priority fee on forwarders and as tip on Jito/Sender), never an open auction.

## 10. The late-sell overlay: the rule, and the bar it must clear before it exists in the live system
Same condition as his (the only one confirmed on his own confirm half): at the scheduled exit slot, if the live price
is ≥ 1.10 × the entry (for a single-chunk exit; his reference was the previous chunk), **defer the sale once** by one
spacing (6 slots), never twice (repeated deferral lost on our age-0 triggers), never after 30 slots since entry (his
own holding stops paying there), protect rule and timeout unchanged. Shadow runs it **paired** with the plain exit on
the same triggers. It enters the engine JSON only if: deferral minus plain ≥ +2 coin-clustered SE on ≥ 2,000 paired
triggers, positive in both halves of the shadow period, and still ≥ 0 after landing costs at his median level.
Otherwise it stays a paper arm. (Decision 32.)

## 11. The landing test: needs pre-confirmation; the SOL it costs; the deploy on this laptop
- **Pre-confirmation is required for the real test.** The test is "land directly behind the trigger in the trigger's
  own slot". A processed-commitment feed delivers the trigger 100–400 ms after the leader executed it — after the
  slot — so without pre-confirmation there is nothing to attempt; the study already priced that fill (end of slot ≈ 0
  or negative). Two things can be measured **before** paying for Professional: (a) relay latency from Frankfurt with
  tiny self-transfers (send → landed slot, per relay; ~0.001–0.002 SOL each, Sender's minimum tip is 0.001 and it
  requires a priority fee too), and (b) how late LaserStream's processed feed is against the slot clock (free, in
  shadow). Neither answers criterion 3; only the pre-confirmation run does.
- **SOL budget for the real test** (0.01 SOL positions, 200 attempts): per landed attempt ≈ tip 0.001 (one relay
  lands; other copies' tips revert) + priority fee 0.0005–0.005 + pump fees 0.00025 + P&L noise ±0.002 on a 0.01
  position; per aborted attempt ≈ 0.0002. Expect **0.6–1.2 SOL spent** for 200 attempts, plus reclaimable float:
  token-account rent 0.00204 per open position (closed on the final sell), nonce accounts 0.00145 × 4–8, program
  rent (below). Fund the hot key with **~2 SOL**; ~1 SOL is consumed, the rest comes back. Pre-confirmation credits:
  10 per message on the ≤500 list — measure the message rate in the first hour and cap the run.
- **Deploying from this laptop:** yes. Building is `cargo build-sbf` on a no_std pinocchio crate (platform-tools is a
  one-time ~200 MB download; the crate itself compiles in seconds with two jobs); deploying is ~40 small RPC writes.
  **Rent:** rent-exempt is 6,960 lamports per byte (2 years × 3,480); a 10–20 KB program with the loader's default
  2× headroom → **≈ 0.15–0.30 SOL** in the program-data account (+ ~0.005 SOL of deploy fees). **Reclaimable:** yes —
  `solana program close` returns the program-data rent to the authority (the program id is then dead; a redeploy
  needs a new id). The upgrade authority goes to the user's cold key by pubkey with the CLI's
  new-authority signer check skipped, so the cold key never touches the laptop. No devnet step is needed: the
  program is tested against the real pump.fun binary and real curve accounts dumped read-only from mainnet in a
  local SVM.

## 12. FINAL (session 3, after the user's challenge): what his program is for, and why we need none

**Verified on chain today (getAccountInfo, read-only):** Lighthouse `L2TEx…` is **immutable** (upgrade authority
NONE; 424 KB; deployed at slot 294,179,293). His router `3hGf…` is **313,456 bytes** of program data, redeployed at
slot 446,347,534 (≈ 2026-09-12, inside our recording), authority `FiRQ…`, 1.593 SOL of rent. pump.fun is 10.5 MB,
redeployed at slot 447,228,373 (≈ 2026-09-15 10:30 UTC, also inside our recording).

**What his program does for him, and the reason each part exists** [measured: `target_system.json`, decoded3]:
1. **`0x0e` exact-SOL-in buy, computed on-chain.** pump.fun's classic `buy` takes a *token* amount + `max_sol_cost`;
   to spend an exact SOL amount at a price you cannot know when you sign, the amount must be computed at execution
   time from the live reserves. His router does that (`amount = min(vtok − floor(vsol·vtok/(vsol+sol_in)) − 1, rtok)`,
   `max_sol_cost = 1.02×`). pump.fun later shipped the same thing natively as `buy_exact_sol_in(spendable_sol_in,
   min_tokens_out)`, and his buys moved there: in the last window 3,898 direct intents vs 847 routed. The router's
   original purpose is obsolete.
2. **`0x1c` guarded buy** = `0x0e` + "abort unless the tracked wallet's lamports dropped below my snapshot", i.e.
   "only if their buy has already landed". That is a **pre-execution** tool: it lets him spray copies *before* he
   knows the trigger landed. It failed 5,485 of 5,505 times and is essentially abandoned by mid-September (739 copies
   → 4 landings). Its purpose disappears entirely with a pre-confirmation feed that reports the trigger's slot,
   index and status: by the time we see the frame, the trigger has executed at the leader.
3. **`0x07/0x09/0x1f` keep-semantics sells** ("sell down to X") make **sprayed sell copies idempotent**: he multicasts
   sells without a nonce (sells carry ~0 priority fee, so a duplicate costs 5,000 lamports: 8,903 `170` duplicates =
   0.045 SOL total), and "sell down to X" means any number of landed copies yields the same end state. With
   top-level `pump.sell(amount, min_sol_out)` a duplicate fails on insufficient balance for the same 5,000 lamports —
   same outcome, no program.
4. **Venue variants** (USDC curves, AMM) forwarded verbatim — breadth we don't copy; `0x22` is broken and he still
   sent it 313 times.
5. **Seeded token account + `InitializeAccount3` inside**: CU/bytes and the cheap duplicate collision — done with two
   top-level system/token instructions just as his direct lane does.

**The two guards, and what they are worth to us** [measured, session 3, hot buys at coin age ≥ 1, 30,839 rows]:
- *Deadline* (don't take a late fill): needed because a durable-nonce copy never expires. He does it with **Lighthouse
  `AssertSysvarClock(slot ≤ deadline)`** on his direct lane (2,477 txs in the 2-day window) and inside the router on
  the routed lane. Lighthouse is immutable, so the dependency cannot change under us.
- *Tracked wallet still holds*: the tracked wallet sells in the **same slot** as its buy on **0.5%** of hot triggers
  (161) and those copies still earn **+0.082 per SOL**; next-slot sells 1.4% at +0.024. A hold-check would abort
  0.5% of trades that are profitable on average: **its measured value is ≈ 0 for our lane**. Keep it available as a
  Lighthouse `AssertTokenAccount(amount ≥ min)`, off by default, counted in shadow.
- *Price* (`min_tokens_out`) and *idempotency* (nonce, seeded collision) never needed a program.

**Therefore [design, FINAL]: no custom program.** Every transaction is built by the bot from immutable or native
pieces: `AdvanceNonceAccount` → `SetComputeUnitLimit/Price` → `Lighthouse.AssertSysvarClock(slot ≤ deadline)` →
`CreateAccountWithSeed` → `Token.InitializeAccount3` → `pump.buy_exact_sol_in(size, min_tokens_out, track_volume=0)`
→ `SystemTransfer(tip)`; sells: `pump.sell(amount, min_sol_out)` + `CloseAccount`, PumpSwap `sell` on a migrated
position. Same bytes, same latency, same fees as his best lane, and: nothing to deploy, no rent, no cold-key
ceremony, no redeploy when pump.fun upgrades (it did on 09-15), no audit surface of our own. Phase 1 becomes
**the transaction templates + their tests against the real pump.fun and Lighthouse binaries in a local SVM**.
The one-instruction guard program of §2 stays on the shelf as the fallback if a Lighthouse test fails.

**What in his architecture is irrelevant or a defect** (so we don't copy it): the broken `0x22` still being sent;
"token not initialized / too fast" silent-Ok paths that succeed and pay the tip for nothing; the 7-byte
compute-budget tag that let us decode him; lane-0 bidding (0.28 SOL mean cost on 1.7 SOL positions, net negative);
only 4 nonce accounts, which forces overflow intents onto a non-nonce lane (we run 16–32); the `0x1c` spray;
a 313 KB router that costs ~3k CU more than the native instruction for no remaining benefit; standalone close
sweeps with 365 wrong-program failures.

## 13. FINAL, corrected again after the user's second challenge: a two-instruction program, for these exact reasons

Two facts I got wrong in §12, with the data that corrects them:
- **He still uses Lighthouse**: buys on the Lighthouse lane per day, 09-13 188, 09-14 224, 09-15 112, 09-16 120
  (against 700–2,500 nonce-lane buys a day). A minority lane, not abandoned. We will nevertheless not depend on a
  third-party program: the guard below replaces it.
- **The next-slot sale needs the balance read on chain.** `pump.sell(amount, min_sol_output)` takes an explicit
  amount; the tokens our buy received depend on the price at execution, which we learn only from the processed
  stream 100–400 ms after the fill — on 317 ms slots that is after the next slot has begun. A `sell_keep` that reads
  our balance at execution lets the sell be built and sent **blind**, at the start of slot s+1, before we have seen
  our own fill. Without it, the "sell at the end of the next slot" exit becomes "end of s+2 or s+3". The flip is
  tied with hold5–7 in the study, so this is not fatal, but it is a real latency reason for a program that §12
  missed. It also makes chunked exits idempotent under sprayed copies (his reason), if ladders ever return.

**What custom programs are for, in the pump.fun population** [measured: `research/docs/verified/pump_invoker_census.json`,
193 blocks over 48 h, 2026-09-05]: **88% of successful SOL-paired pump trades are DIRECT top-level instructions**
(15,086 of 17,184; 18,755 of 21,881 txs). The 12% through programs are: terminals (Axiom 501, Padre, GMGN — fee
routing and one interface over several venues), pump.fun's own Mayhem agent (458), aggregators (Jupiter 311, DFlow
159, OKX 33), and a tail of single-signer bots with 4–20 trades each; plus a class of programs **failing ≥ 90%**
(ZEPHYR… 194/196, Bgo4… 184/186, …) whose logs show `GetFees` + `BuyExactQuoteIn` + `Sell` + "OnChainArbMultiPath
WithGuard": on-chain guarded, pre-execution spraying. So a program buys three things and none of them is speed:
(1) conditions evaluated **at execution time** on state you could not know when you signed; (2) atomic multi-step
sequences (arb, fee routing); (3) idempotent semantics under multicast. The fastest, largest population trades
direct.

**What only on-chain code can do for us, and what each is worth:**

| need | off-chain? | on-chain value for our lane |
|---|---|---|
| sell everything I hold, without knowing the fill | no — the amount is unknown until confirmation | **the next-slot sale is sent blind, one slot earlier** |
| refuse a late fill of a nonce copy (deadline) | partly — a nonce-advance "cancel" leaves a 1–2 slot window | closes the window; costs nothing extra |
| "the tracked wallet still holds this coin" at execution | no | ≈ 0: same-slot lead sells on 0.5% of hot triggers, still +0.082 per SOL |
| price bound | yes — pump's `min_tokens_out` | native |
| one landing per intent | yes — nonce; seeded-account collision | native |
| exact SOL in at the live price | yes — pump's `buy_exact_sol_in` | native |

**The program [design, FINAL]:** pinocchio, `no_std`, `no_allocator!`, `lazy_program_entrypoint!`, two instructions:
1. `guard { deadline_slot: u64, tracked_min: u64 }` — accounts: Clock sysvar, tracked wallet's token account
   (read-only, may not exist yet). Aborts if `slot > deadline_slot`; if `tracked_min > 0`, aborts if the token
   account is missing or its amount < `tracked_min`. No CPI. Placed **before** a top-level `pump.buy_exact_sol_in`
   the bot builds (account list copied from the trigger's own instruction). ~a few hundred CU.
2. `sell_keep { tokens_to_keep: u64, min_sol_out: u64 }` — reads our token account's amount at byte 64, aborts if
   `keep ≥ amount` (his `170`: duplicate copy, nothing to sell), CPIs `pump.sell(amount − keep, min_sol_out)` with
   **every remaining account forwarded verbatim** (so pump.fun adding accounts never forces a redeploy; only an
   argument change would). `CloseAccount` is a top-level instruction after it when `keep == 0`.
Not in the program: the buy CPI (no benefit, one more coupling), AMM sells (a migrated position is sold top-level
with an explicit amount once confirmed — rare, not latency-critical), USDC, tags, state. Size ~10–20 KB, rent
≈ 0.15–0.30 SOL, reclaimable on close.

**Certainty, stated honestly:** certain — the fee rule, the census, his lanes, that a blind sell needs an on-chain
balance read, and that pinocchio is the right tool (no_std, zero-copy, no allocation; Anza's p-token rewrite of the
token program cut a transfer from ~4.6k CU to under 200, as reported). Not certain until shadow — whether the
next-slot sale beats the 5-slot hold live; if hold5 wins, `sell_keep` keeps only its idempotency value.

## 14. The exit engine: one decision per slot, layered, with the base exit as the fallback [design]

The user's requirement: exits work together after the entry — when a confirmed overlay's condition holds at the
slot, stay; when it does not, do what the base exit says (flip or fixed hold); interrupts always win. The recorded
`flow` policy already has this shape (it is "the flip, plus a stay-condition re-evaluated every slot, capped at
s+10, with a 10% stop"), so the engine below is that shape made general and readable from the JSON.

**Per class, from `FINAL_MATH_ENGINE.json`:**
```
ExitSpec {
  base:      Flip | Hold(k)                       // the scheduled tick: end of s+1, or s+k
  overlays:  [ Flow { window_slots: 1, cap_slot: 10, stop_ratio: 0.90 },      // on only if confirmed in shadow (decision 37)
               OneGreenDeferral { price_ratio: 1.10, max_deferrals: 1, max_slot: 30 } ]   // paper arm (decision 32)
  protect:   { lead_sell_sol >= 0.5, creator_sell_sol >= 0.5 }   // always on
  timeout:   90 slots                                             // always on
  migration: sell on PumpSwap once the pool exists               // always on
}
```
An overlay can only **extend** a position past its tick; nothing but an interrupt can sell before the tick. Every
overlay is `enabled: false` until its shadow comparison passes; a disabled overlay is simply skipped, so the base
exit fires at its tick — that is the fallback, and it needs no special code path.

**The loop, evaluated at every slot boundary the backbone reports (and immediately on a protect event):**
1. **Interrupts** (in this order, any one → SELL now): lead or creator sold ≥ 0.5 SOL in the last completed slot;
   curve `complete` seen → switch venue, sell when the pool exists; slot ≥ entry + 90.
2. **Before the tick** (`slot < tick`): nothing to decide; keep watching.
3. **At or after the tick:** walk the enabled overlays in order. For `Flow`: STAY if the last completed slot's net
   flow (buys − sells in lamports) was > 0 **and** slot < cap **and** price > stop_ratio × peak since entry;
   otherwise fall through. For `OneGreenDeferral`: STAY once if price ≥ 1.10 × entry and slot ≤ 30 and unused.
   If no enabled overlay says STAY → **SELL**. STAY means "re-run this step at the next slot boundary".
4. **SELL** = `sell_keep { tokens_to_keep: 0, min_sol_out }` priced from the last seen reserves at the study's fee,
   plus a top-level `CloseAccount`, multicast. The program never knows why; the policy lives entirely in this loop.

**What is measured and what is still open [measured / to measure]:** with `base = Flip` and only the `Flow`
overlay this is the recorded `flow` policy: +10.7% / +10.8% on the two halves for hot buys against +10.2% / +10.3%
for the plain flip (§ findings, session 3 part 3). The recording prices each sale at the end-of-slot reserves of the
slot in which the rule fired; live, the rule can only read a slot's flow once the slot has closed, so the sale lands
one slot later than the replay assumes. The replay's +0.5 point is therefore an upper bound; the shadow bot runs
the live-timed version paired against the plain flip and the fixed hold on the same triggers, and decision 37's
rule decides adoption. LaserStream at `processed` delivers trades as they execute inside the slot, so a sub-slot
reading of flow (react to a large sell the moment it lands, not at the boundary) is the second thing shadow
measures — a candidate, not a rule.

**Shadow runs all of these on paper for every position at once:** plain flip, hold5, flow(cap 10), the layered spec
with each overlay on, and his ladder — same fills, same slots — so the comparison is paired and the loser is dropped
by numbers, not by argument.

---

**Status note, 2026-09-27** (appended at the end so no cited line number moves). The program described here (`buy_guarded` with the buy inside the program) was superseded before Phase 1 by `program/SPEC_CORE.md`: a `guard` instruction placed before pump's own top-level `buy_exact_sol_in`, plus `sell_keep` and `sell_keep_amm` (decision 35 and the Phase 1 build). Its measured facts about the target stand; the send-lane and program parity work is queued in `docs/NEXT_SESSION.md`.
