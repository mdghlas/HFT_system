# pump_sniper: the live system design (2026-09-09)

This document is the bridge between three things you already have and the one you want to build:

| Have | What it gives the live system |
|---|---|
| `ANALYSIS_REPORT.md`, `math_engine_blueprint.json`, `docs/verified/target_system.json` | The target's mechanics: router opcodes and guards, nonce multicast, seeded token accounts, chunk arithmetic, fee identities, what it overpaid for |
| `SIGNAL_STUDY_AND_EXECUTION.md`, `math_engine_v2.json` | What actually pays: identity + block position + the flow behind the fill (G); the exit policies; the position decay |
| `~/pump_scorer` (running 24/7) | The living wallet list with per-wallet trigger, landing position, size, expected inflow, exit policy and rug deadline (`follow_list.json`, `bot_hints`) |

The live system is one new repository, `pump_sniper`, with an off-chain Rust bot, a small on-chain pinocchio router, and a replay simulator. The scorer stays a separate process and feeds the bot through one file. Nothing about wallets ever goes on chain.

Tags as before: **[proven]** target's 48 h dataset or disassembly, **[measured]** signal study or the live scorer, **[docs]** Helius documentation checked today, **[design]** my proposal.

---

## 1. Direct answers to your questions

**Can I build it, program included?** Yes. The on-chain part is seven stateless handlers over two CPIs, fully specified byte by byte in `docs/verified/target_system.json`; ours needs three. The off-chain part is a stream consumer, a state machine and a transaction builder, the same shape as the scorer, which I built and which is running. What I cannot verify from your laptop is latency and landing: those need the VPS, the Professional plan and real SOL at tiny size. The plan below puts a measurable gate in front of every step that spends money.

**How does the scorer work with the trading system?** Side by side, never inside each other. The scorer keeps writing `follow_list.json` every hour; the bot re-reads it whenever it changes and swaps its in-memory map atomically. Each entry already carries what the bot needs at trigger time (section 5). Two small additions to the scorer: exclude our own wallet from every metric, and read the bot's realized ledger to compare expected against realized per wallet (section 3).

**What to combine, what to enhance, what to keep.** Section 10 is the table. In one line: keep the target's landing and execution mechanics, replace its static list with the scorer's list, replace its blind schedule with the flow-driven exits that the scorer scores per wallet, and stop paying priority fees for block position that fees do not buy.

**Same session or new directory?** New directory, new private repo (`~/pump_sniper`, `mdghlas/pump_sniper`). The scorer must stay stable and running; the bot will change daily and pulls heavy dependencies (Solana SDK, gRPC, pinocchio toolchain) that would slow the scorer's builds. The session does not matter: this document plus the repo's `CLAUDE.md` (section 12) carry the context. One warning: auto-memory is per directory, so the `--jobs 2` rule and the deliver-early rule must be in the new `CLAUDE.md`. They are.

**Off-chain and on-chain, and keeping them in sync.** One Cargo workspace with a `router-abi` crate that both the program and the bot import: the instruction layouts, account orders and error codes exist in exactly one place, with round-trip tests. Integration tests run the compiled program inside LiteSVM against the real pump.fun program dumped from mainnet, so the buy and sell math is checked against pump's own code before any SOL is spent. At startup the bot hashes the deployed program and refuses to trade if it does not match the binary it was built with.

**Wallets into the program: dynamic or manual?** Neither goes on chain. The program is stateless. A wallet's identity enters the chain only as an argument of one transaction: the tracked wallet's pubkey and pre-balance travel in the buy instruction for the on-chain ordering guard (the target's 0x1c). The list lives in the bot's memory, loaded from the scorer's file, refreshed automatically. No redeploy, no manual step, and nobody can read your list from chain.

**Pinocchio or pure Rust?** Pinocchio is pure Rust (`no_std`, no allocator, zero-copy accounts). The alternatives are `solana-program` (std entrypoint, a few thousand compute units more per call for deserialization) and Anchor (macros, larger binary, more CU). CU is time in the leader's scheduler and the target chose pinocchio for that reason; the program is small enough that pinocchio's verbosity costs nothing. Pinocchio.

**Preconfirmations plus gRPC?** Yes, as tiers with distinct jobs (section 4): Preconfirmations for entries and for watching the flow behind our fill while the slot is open; LaserStream gRPC at processed commitment for ground truth, our own confirmations, balances and the slot clock; `preprocessedSubscribe` as the gap filler for exits when a slot's leader does not forward to Helius.

**Filter tracked wallets by decoded terminal data or by balance decline?** Both, in different roles. Detection is decoding: we need the mint, the side and the size before we can build a buy, and a balance drop tells us none of that. The account-key match is the constant-time prefilter (Helius does it server-side with `accountInclude`). The balance decline is the on-chain ordering guard: it makes our copy abort for 5,000 lamports if it executes before the tracked wallet's buy. The scorer's `route` column tells the bot which decoder each wallet needs; a wallet whose trades we cannot decode is not a live trigger until its decoder exists.

**Use the slot numbers?** They are the clock of the whole engine. The frame's slot sets the deadline written into the transaction, picks the leader and therefore the lanes, and its transaction index orders the shadow state; our own confirmed index minus the trigger's index is the position we actually bought, logged per lane and leader so the bids learn.

**How does the list work per wallet?** Section 5 walks one creator trigger and one wallet trigger from frame to realized outcome.

---

## 2. Architecture

```
                 Helius Professional key                          VPS (Frankfurt/Amsterdam/Newark, decided by RTT)
 ┌──────────────────────────────────────────────┐   ┌───────────────────────────────────────────────────────────┐
 │ preconfSubscribe  wss://beta.helius-rpc.com  │   │  pump_scorer (as today)   ──follow_list.json──▶ pump_sniper │
 │   sub A: accountInclude = tracked wallets    │──▶│                             registry.json      ▲   │        │
 │   sub B: accountInclude = curve of open pos. │   │                           ◀─realized.jsonl─────┘   │        │
 │ preprocessedSubscribe (Enhanced WS)          │──▶│                                                      │        │
 │ LaserStream gRPC (processed)                 │──▶│  tiers ─▶ decode ─▶ shadow state ─▶ signal ─▶ entry ─▶ landing │
 │   curves(owner=pump), our txs, slots,        │   │    ▲                        │            exit ◀─┘    │        │
 │   tracked-wallet lamports                    │   │  recorder (every frame to disk) ─▶ sim (replay/paper)│        │
 └──────────────────────────────────────────────┘   └──────────────────────────────────────────────────────┼────────┘
                                                                      Sender (regional) + Jito bundles ◀───┘
                                                                      on-chain: router program (pinocchio)
```

Processes on the VPS: `pump_scorer` (unchanged, under systemd instead of tmux) and `pump_sniper` (the bot). Both read one `.env`. The sim is a mode of the bot binary (`--paper`) and an offline command (`sim replay <recording>`).

Bot modules, mirroring the scorer's shape so the code style and the ops surface (status line, log rotation, checkpoint, never-silent watchdog) carry over:

| Module | Job |
|---|---|
| `ingest::preconf`, `ingest::preprocessed`, `ingest::laserstream` | Connect, reconnect, decode frames, stamp local receive time, dedupe by signature |
| `decode` | Reused from `pump_scorer` (make the scorer a lib+bin crate): pump instructions and events, Axiom/Padre/DFlow/pump-mobile layouts, fee-payer prefix parse |
| `state` | Per-slot object (covered or not, leader), per-mint shadow state, tracked-wallet balances, our positions |
| `signal` | Follow-list loader (hot reload), trigger matcher per role and route, overrides file |
| `entry` | Gates, EV, size, slippage from the projected state, deadline |
| `landing` | Templates, nonce pool, seeded token account, lanes (Sender, Jito bundle, RPC fallback), bid policy, confirmation tracking |
| `exit` | Per-position state machine: G rule, per-wallet policy, creator pending sell, hard deadline, chunk arithmetic |
| `ledger` | `realized.jsonl` (one row per position with every input and every outcome), `landing.jsonl` (one row per copy sent) |
| `risk` | Exposure caps, loss stop, lane kill switch, wallet demotion |
| `ops` | Status line, watchdog, checkpoint, `run_forever.sh` or systemd unit |

---

## 3. The scorer-to-bot contract

**Direction scorer → bot.** `follow_list.json` (already versioned and self-describing) is the only input. The bot polls its mtime every 30 s, parses it into a new map, validates the schema version, then swaps the map under a lock. Rules:

- An address stays tracked while the bot has an open position on one of its mints even if it drops out of the list.
- A `status` of idle or dormant, or `class` bad or cold, is never a live trigger, whatever the score.
- Entries with `conf: provisional` may trigger only at a reduced size multiplier (default 0.25) until they are confirmed.
- An `overrides.json` next to the bot (hand-edited, optional) can blacklist an address, force a size multiplier, or pin an exit policy; it is merged on top of the file.

**Direction bot → scorer.** Two things:

1. `--exclude-wallet <pubkey>` (new scorer flag): our own trades must never count as follower flow or as a trigger, otherwise every wallet we copy gets a better score because we copied it, and the loop feeds itself.
2. `realized.jsonl`: one row per closed position with the trigger address, the expected edge and position from `bot_hints` at the time, the position we actually got, G as observed, the exit policy used and the realized SOL per SOL. A `calibrate` subcommand (in the sim crate, run hourly by cron) computes realized ÷ expected per address and per class and writes `calibration.json`; the bot multiplies size by it (clamped to 0.25–1.0). This is the feedback loop the target did not have.

**Code shared, not copied.** The scorer becomes `pump_scorer` lib + bin; the bot and the sim depend on it for the decoders, the curve math, `fill_at_position` and the exit simulators. The scorer's expected numbers and the sim's paper numbers then come from one implementation, so a disagreement between them is information, not a bug hunt.

---

## 4. Streams, cost and coverage

| Tier | Feed | Plan | Cost | Job |
|---|---|---|---|---|
| 0 | `preconfSubscribe`, `wss://beta.helius-rpc.com`, filters `accountInclude` / `accountExclude` / `accountRequired` / `regionInclude` / `failed` **[docs]** | Professional ($999/mo, 200M credits) | 10 credits per message **[docs]** | Entries; watching pending flow behind our fill; pending creator sells |
| 0b | `preprocessedSubscribe` (Enhanced WS, decoded pre-execution transactions, public beta on paid plans) **[docs]** | any paid | per-MB like the Enhanced WS | Exit reactions in slots tier 0 does not cover |
| 1 | LaserStream gRPC, `PROCESSED` **[docs]** | Business+ (included in Professional) | 2 credits per 0.1 MB **[docs]** | Curve accounts (reserves, `complete`), our own transactions and their index, slots, tracked-wallet lamports |
| send | Sender regional `http://{fra,ams,ewr,...}-sender.helius-rpc.com/fast`, dual routing to validators and Jito, tip ≥ 0.0002 SOL, `skipPreflight: true`, `maxRetries: 0`, 50 TPS **[docs]** | any | 0 credits **[docs]** | Landing lane 1 |

**Two tier-0 subscriptions instead of the firehose [design].** The pump program schedules about 125 transactions per slot including failures, 2.7 million messages a day, 27 million credits a day: the firehose is unaffordable. Instead:

- **Sub A, triggers**: `accountInclude` = every address in the follow list (creators sign `create_v2`; wallets sign their buys; both are in the account keys). Re-subscribe when the list changes. Order of magnitude: 100k messages a day, 1M credits a day.
- **Sub B, positions**: at the moment we decide to enter a mint, subscribe with `accountInclude` = that mint's bonding-curve account (every trade on the mint carries it); unsubscribe at close. This gives G while the fill slot is still open, pending sells by the creator, and buys ahead of a re-entry. Order of magnitude: 500 positions × 200 frames, 1M credits a day.

That is roughly 60M credits a month for the bot, plus about 20M for the scorer if it moves to the same key, inside the 200M. The one number nobody can tell you in advance is the **address cap of `accountInclude` on `preconfSubscribe`**; day-0 task: subscribe with the full list and see whether the server accepts it, else split across connections.

**Coverage is the feasibility number.** "During slots whose leader doesn't forward to Helius, you'll receive no preconfirmation messages for that slot" **[docs]**. A creation snipe that lands one slot late is a losing trade on every class (`v2_late` −0.014 to −0.024 **[measured]**), so creations are attempted only in covered slots; hot-wallet cut-ins are attempted in covered slots at full size and at learning size otherwise. Day-0 task: 24 h of coverage measurement, per leader, from a 100-line script. If coverage is 30% of slots, you get 30% of the opportunities at the full edge; if it is 5%, the creation lane is not worth building first.

**Per-slot object.** First frame of a new slot marks it covered and starts the local clock. No frame within 100 ms of the slot start (slot boundary from the LaserStream slot stream) marks it uncovered. A rolling table of coverage per leader lets the bot arm the creation lane one slot ahead.

**Per-mint shadow state.** Pending frames with status not Failed are applied to a copy of the last confirmed reserves in `(slot, transaction_index)` order. Confirmed curve updates from tier 1 replace the copy each slot. Everything already received for a slot is ahead of us; that gives `buys_ahead`, the projected fill state V′ and therefore a slippage bound that does not fail, `pending_sells` for the veto, and, once our own frame returns with its index, G.

**Dedupe and the 400 ms window.** One ring buffer per mint keyed by local receive time; events carry `{signature, tier, slot, txi or none, wallet, side, sol, decoded_from}`; a trade can arrive from tier 0, 0b and 1 and counts once. The window is a time window over this buffer, never a slot box (46% of the target's cut-in pre-entry trades sat in the previous slot **[proven]**).

---

## 5. One trigger, end to end

### 5.1 Creator (role `creator`)

1. **Frame.** Tier 0 delivers a frame whose fee payer is `2GBkFf…` (rank 2 in today's list). Decoder finds `create_v2` and, in the same transaction or in the contiguous frames that follow, the dev buy. Mint, dev-buy SOL, `is_mayhem_mode` come from the instruction data.
2. **Lookup.** The follow-list entry says: `trigger` "create_v2 with dev buy about 2.86 SOL", `guard` "clock.slot ≤ create_slot + 1", `land_at_position` 2, `affiliated_buys_p50` 1, `expected_g_sol_p50` 7.2, `size_hint_sol` 1.0, `rug_rate` 1.0, `exit.policy` flip, `hard_deadline_slots` 13.
3. **Gates.** Slot covered by tier 0; entry active and not provisional (or provisional at 0.25×); dev buy inside the band the score was earned on (2–10 SOL); mayhem off; no pending sell in the frames already seen; exposure and concurrency caps; calibration multiplier ≥ 0.25.
4. **Size and price.** Size = `size_hint_sol` × calibration × the impact cap on a fresh curve after the dev buy and the affiliated buys (V′ includes them). Tokens out from V′; `min_tokens_out` at 4% tolerance; reserve guard `max_real_sol_reserves` = V′'s real SOL plus one median follower; deadline = frame slot + 1.
5. **Landing.** Two copies of one intent under one nonce: a Jito bundle `[create_tx_bytes, our_buy]` to the block engine in our region (the only lane that lands deterministically at the create's index + 1; the target won it 29 of 31 times at a 0.035 SOL tip **[proven]**), and a Sender copy of the router buy whose tip is the bid. Bid = 0.30 × EV, capped at 6% of size. Losing copies abort on the nonce for nothing; a copy that executes after the deadline or above the reserve guard aborts for 5,000 lamports before the pump CPI.
6. **Fill slot.** Sub B on the curve opens the moment the intent is sent. Our own frame comes back with its index: position = our index − create index, logged. Frames after ours are G. By the end of the slot: G < 0.5 SOL or any pending sell → sell everything at T+1 (three router sell copies, `balance − keep`, keep 0). Otherwise the per-wallet policy runs (flip here: sell at the end of T+1), with the creator's pending sell of ≥ 0.5 SOL and `hard_deadline_slots` 13 as overriding exits.
7. **Ledger.** `realized.jsonl` gets the row: expected position 2, got 3; expected G 7.2, saw 4.1; policy flip; realized +0.19 per SOL. The hourly calibration compares it with the expectation for that address.

### 5.2 Tracked wallet (role `wallet`)

1. **Frame.** Tier 0 delivers a transaction signed by `BeEN5i…` (rank 1). The `route` column says Axiom, so the Axiom layout decodes mint, side and SOL; the tier-1 curve state says the mint holds 9 SOL real.
2. **Lookup.** `trigger` "buy ≥ 1.20 SOL on a curve with ≤ 20.9 SOL real", `guard` "lamports(wallet) < its balance before the pending buy", `land_at_position` 1, `expected_g_sol_p50` 6.8, `size_hint_sol` 1.0, `exit.policy` flip.
3. **Gates.** Size and curve inside the trigger's band; no pending sells; the wallet has not sold this mint before; caps.
4. **Guard input.** The wallet's lamports before this buy come from the tier-1 account subscription on the follow-list addresses; the buy instruction carries the wallet's pubkey and that snapshot. If our copy executes before the wallet's buy, it aborts for 5,000 lamports (the target's error 2801, 558 times in 48 h **[proven]**); the bundle lane makes that rare because it carries the trigger's bytes.
5. **Landing, fill slot, ledger.** As above, deadline frame slot + 1, and the T+3 cap on the in-between G case.

### 5.3 What the bot does not do

No anonymous-impulse lane at launch (second-tier: +0.35 at 58% win but flow behind you only 45% of the time **[measured]**); it is a paper-only lane until its own ledger says otherwise. No curves above 40 SOL real, no mayhem coins, no pump-mobile or Jupiter/DFlow triggers, no USDC curves, no AMM entries; each loses in the data.

---

## 6. Landing engine

Kept from the target **[proven]**: one durable nonce per intent with `AdvanceNonceAccount` first in every copy; the seeded token account (`CreateAccountWithSeed` + `InitializeAccount3`, 12 random hex chars per intent) as the second dedup layer and the cheapest account creation; fixed CU limits per template; the fee identity `5000 × signers + ceil(cu_price × cu_limit / 1e6)`; tips instead of priority fees wherever the tip reverts on failure.

Changed:

- **Lanes at launch**: Sender (regional, dual routing, zero credits) and Jito bundles. [**Corrected 2026-09-14:** node1 is **not** private — anyone can register at node1.me, which sells both landing and receive products. Separately, it is **not established** that the target used node1.me at all: the four `node1*` tip accounts it paid are absent from node1.me's published list and from the independent `sol-trade-sdk`, so the link rests on a vanity prefix alone.] After the landing table has a week of data, evaluate paid relays (bloXroute, Nozomi, Astralane, 0slot) per leader; add one only if the table shows leaders that neither Sender nor Jito reaches.
- **Bid policy**: budget `clamp(0.30 × EV, 0.0002 SOL, 6% / 4% / 2% of size by class)`, carried as the tip; a token 0.0005 SOL priority fee only where Sender requires one; no escalation inside an intent (the target's 1.01× lane never landed better **[proven]**); never the target's 16–21× competitor-p90 fee ladder (block position tracked arrival order, not fee, r = −0.01 **[proven]**).
- **Every copy goes through the router**, including the fee-paying one: a failed direct `buy_exact_sol_in` still pays its priority fee; a failed router copy aborts before the CPI for 5,000 lamports. The target burned 155.6 SOL in 48 h on failed direct copies **[proven]**.
- **Reserve guard** in the router (the target used Lighthouse only for the deadline): abort when more flow than projected landed ahead.
- **Deadline from the frame**: `frame.slot + 1` on tier 0, `frame.slot + 2` for a tier-0b cut-in; never a creation snipe on 0b.
- **Nonce pool**: 6 buy nonces and 2 sell nonces at launch, one use per nonce per slot, at most 3 intents in flight per slot.
- **Landing table**: per lane × leader × slot-phase, the share of copies that landed and the index they got. It is the input to the bid and to the "arm the creation lane" decision.

---

## 7. Exit engine

Position state machine, slot-clocked: `SENT → FILLED → (QUICK_DONE) → HOLD → (MOONBAG) → CLOSED`, with inputs: G from sub B, confirmed reserves and price from tier 1, pending sells by the creator or the trigger wallet from sub B, slots since the last buy, the per-wallet policy from `bot_hints.exit`, `hard_deadline_slots`.

Order of precedence:

1. Creator or trigger wallet pending sell ≥ 0.5 SOL → sell all now (fired on 1,214 of 2,802 creations at +0.32 per SOL in the replay **[measured]**).
2. End of fill slot with G < 0.5 SOL → sell all at T+1 (fees only; replaces the target's T+5/6 dump that cost it 46 SOL on 590 positions **[proven]**).
3. Hard deadline (the creator's median rug slot) → sell all one slot before it.
4. Otherwise the wallet's policy: flip, flow, ladder, trail, hold5 or hold10, exactly as scored by the scorer (same code through the shared library). The ladder keeps the target's chunk arithmetic `unit = R // 100` **[proven on 5,068 of 5,068]** and its quick 40% chunk when G ≥ max(0.5 × size, 1 SOL).
5. Hard timeout 90 slots (creation) / 150 (cut-in).

Sells: three router copies (`balance − keep`) to Sender and Jito, `CloseAccount` inside the program when keep = 0. Partial exits only when one slot's liquidity cannot absorb the position.

---

## 8. The on-chain program

`programs/router`, pinocchio `no_std`, no allocator, no PDAs, no state. Three opcodes (the target's seven collapse because we do not trade USDC curves or the AMM at launch):

| Opcode | Data | Accounts (order fixed in `router-abi`) | Guards, in order | Errors |
|---|---|---|---|---|
| `0x01 Buy` | `deadline_slot u64, sol_in u64, min_tokens_out u64, max_real_sol_reserves u64, flags u8, [trigger_pre_lamports u64]` | payer, mint, curve, curve ATA, fee recipient, our token account, creator vault, global, fee config, event authority, volume accumulators, pump, token program, system, [trigger wallet] | `clock.slot ≤ deadline` (101); `curve.real_sol_reserves ≤ max` (482); if flagged `trigger.lamports < pre` (2801); mint initialized; tokens = `min(vt − floor(vs·vt/(vs+sol_in)) − 1, real_token_reserves)`; `tokens ≥ min` before the CPI (481); CPI `pump.buy(tokens, max_sol_cost = sol_in + sol_in/50)`; re-check after | as listed |
| `0x02 Sell` | `keep u64, min_sol_out u64` | payer, mint, curve, curve ATA, fee recipient, our token account, creator vault, global, event authority, pump, token program, system | balance from `token_account.data[64..72]`; `keep ≥ balance` → 170; CPI `pump.sell(balance − keep, min_sol_out)`; if keep = 0 CPI `CloseAccount` | 170 |
| `0x03 SellAmm` | `keep u64, min_quote_out u64` | PumpSwap pool accounts | same as Sell on the pool, for positions that graduate mid-hold | phase 5 |

Everything else the target's program does (the "token not initialized" silent Ok, `max_sol_cost = 1.02 × sol_in`, the post-CPI slippage check) is kept because the dataset shows exactly why each exists. Fee recipient rotation, the creator vault and the volume accumulators come from the pump IDL in `docs/idls`; the bot resolves them off-chain per mint and passes them in.

**Testing before deployment.** `solana program dump` of the pump program, `solana account` of Global, fee config and one live curve, loaded into LiteSVM; tests assert that a buy through our router produces the same TradeEvent numbers as the direct instruction, that each guard aborts with its code, that duplicate sells abort with 170, and that CU stays under the template limits. **Deployment**: mainnet, upgradeable, authority on a cold key, roughly 0.5 SOL of rent; the first live test is one 0.01 SOL round trip through Sender.

---

## 9. Repository, toolchain, build rules

```
~/pump_sniper/
  Cargo.toml                 workspace
  crates/router-abi/         no_std: opcodes, layouts, account orders, errors; round-trip tests
  programs/router/           pinocchio program; cargo build-sbf; LiteSVM tests
  crates/sniper/             the bot binary (modules of section 2)
  crates/sim/                record/replay harness, paper mode, calibrate subcommand
  docs/                      copies of target_system.json, IDLs, signal_study, this design
  ops/                       systemd units for scorer and sniper, deploy.sh, coverage_probe.py
  CLAUDE.md, README.md, .env.example, .gitignore
```

Dependencies: `pump_scorer` (path or git, as a library), `solana-sdk` family, `yellowstone-grpc-client`/`-proto` (LaserStream), `tokio-tungstenite` (Preconfirmations, Enhanced WS), `reqwest` (Sender, Jito), `pinocchio`, `litesvm` (dev).

Build rules on this laptop (3.7 GB RAM, 6 cores): every cargo command that compiles takes `--jobs 2`, one at a time. The Solana crates are heavy; the release binary and the SBF program are built on the VPS by `ops/deploy.sh` (`git pull && cargo build --release`), the laptop runs `cargo check --jobs 2` and unit tests. Pinocchio programs need the Solana platform tools (`cargo build-sbf`, about 1 GB); install them on the VPS, not here.

---

## 10. Same as the target, enhanced, dropped

| Area | Same | Enhanced | Dropped |
|---|---|---|---|
| Signal | wallet following; creators for creation snipes, whales for cut-ins | the list is the scorer's, refreshed hourly, with per-wallet position, size, inflow, exit and rug deadline; realized-outcome calibration | the static list, the 0x1c spray at 6% fill |
| Streams | pre-landing view of tracked transactions | Preconfirmations by wallet set plus per-position curve subscription; preprocessed fallback; LaserStream ground truth | [corrected 2026-09-14: no pre-execution tap is established; pre-confirmation-class sight explains the evidence — see docs/final_system/VISIBILITY_LATENCY.md §4] |
| Entry | exact-in from live reserves, deadline, slippage on chain | reserve guard; slippage from the projected state V′ (his stale-state failures were 29–93% **[proven]**); impact cap; EV gate | direct `buy_exact_sol_in` copies that pay fees on failure |
| Landing | nonce multicast, seeded token account, CU tables, fee identity, backrun bundles at trigger index + 1 | bid = share of EV as a tip; landing table per lane and leader; no fee ladder | 16–21× fee overpayment, bundle-mode carriers, the 1.01× lane |
| Exit | chunk arithmetic, quick 40% chunk on same-slot flow, sells as `balance − keep`, T+5 and T+10 checkpoints inside the ladder policy | G rule at the end of the fill slot; flow policy; per-wallet policy; creator pending-sell exit; hard rug deadline; drawdown and stagnation stops | the 5-slot wait before dumping, TWAP as the default |
| Ops | 24/7 process | never-silent status, checkpoint and resume, recorder and replay, paper mode, kill switches | |

---

## 11. Honest expectations and risks

- **Edge per trade.** The study's +0.34 per SOL for good creators is at position +1 with nobody between you and the dev; the scorer's pass-2 measurement at the *reachable* fill after the launcher's own wallets is +0.006 (flip) to +0.017 (hold5) for creators and +0.037 to +0.048 for hot wallets, with a ceiling of +0.15 to +0.22 for a perfect exit **[measured]**. Plan on a few cents per SOL per trade; the money is in volume and in exits that read the flow, which only the live system can do.
- **Volume.** The study saw about 140 good-creator launches and 140 hot-wallet triggers per hour. With coverage c and landing rate l, trades per day ≈ 6,700 × c × l. At c 0.3 and l 0.5 that is on the order of 1,000 positions a day at 1 SOL; a few cents each is tens of SOL a day gross of tips. Competition and crowding will cut that; the paper mode measures by how much before you risk it.
- **Coverage** is the unknown that decides the creation lane (section 4). Measure it on day 0.
- **The +1 auction.** Position +1 behind a create is a bundle auction; the prize decays 0.06–0.09 SOL per SOL per position **[measured]**. Bid a share of EV, never more; losing a bundle is free.
- **Detectability.** The target's fixed nonce accounts and seeds made it trivially copyable (three copy-traders followed it). Rotate seeds, close accounts, and expect copiers anyway.
- **What I can prove from here** is the code, the math and the program against pump's own binary. What I cannot prove from here is latency and landing rate; the gates in section 12 exist so that neither is assumed.

---

## 12. Roadmap with gates

**Phase 0, this week, while the scorer keeps scoring.** Decisions and infrastructure: Helius Professional key; VPS (4–8 cores, 16 GB, NVMe; Frankfurt, Amsterdam or Newark, chosen by measured RTT to the Sender, LaserStream and Gatekeeper endpoints and the Jito block engine); a bot wallet and 8 nonce accounts funded; the bankroll number (the caps below assume 100 SOL; tell me yours). Measurements: 24 h Preconfirmation coverage per leader; the `accountInclude` address cap; tier-0 → tier-1 lead time. Deliverable: the repo skeleton, `CLAUDE.md`, `coverage_probe` results. **Gate:** coverage known, plan and VPS live.

**Phase 1, the program.** `router-abi`, the pinocchio program, LiteSVM tests against the dumped pump program, mainnet deployment, one 0.01 SOL round trip through Sender. **Gate:** every guard tested, the round trip's TradeEvent matches the local math, CU within limits.

**Phase 2, ingestion and paper.** Tiers 0/0b/1, the decoders (via the scorer library), the per-slot and per-mint state, the follow-list loader and trigger matcher, the recorder, paper mode with fills simulated at `land_at_position` and at one position worse. Run 24–48 h. **Gate:** paper profit per SOL ≥ +0.10 at one position worse than the scorer's `land_at_position` over 500 positions, and agreement with the scorer's expected edge per class within a band; otherwise the scorer, not the bot, is what to fix.

**Phase 3, live landing at learning size.** Nonce pool, templates, Sender and Jito lanes, bid policy, confirmation tracking, the landing table, `realized.jsonl`; size 0.05–0.10 SOL. **Gate:** same-slot landing ≥ 80% in covered slots, position ≤ `land_at_position` + 1 in ≥ 50%, tips and fees ≤ 10% of gross.

**Phase 4, exits and size.** The state machine of section 7, risk caps (8 open positions, 30% of bankroll open, 5% per position, 5% hourly loss stop with a 30-minute pause, lane kill switch at < 25% landed of the last 50, wallet demotion after 3 losers), ramp to `size_hint_sol`. **Gate:** realized per SOL ≥ 60% of paper over 300 positions.

**Phase 5, the loop.** Calibration into the scorer, coverage-aware lane arming, paid relays if the landing table justifies one, AMM sells for graduates, alerts. Ongoing.

Each phase is built the way the scorer was: a workflow with an adversarial review pass, my own verification on real data, a commit and a push, and a written report with the measured numbers.

---

## 13. What I need from you, and what I fetch myself

From you: the Professional plan (or the decision to start with Business and no creation lane), the VPS and its region choice after the RTT test, the bankroll and per-position cap, whether the scorer moves to the VPS (recommended: same box, systemd, its checkpoint copied once), and the repository name if not `pump_sniper`.

Fetched by me at the start of phase 1 (they change, so I read them fresh rather than from memory): the pinned `pinocchio` version's API and CPI helpers; the current `solana-sdk` crate split; the `yellowstone-grpc` version LaserStream serves; the `preconfSubscribe` reference page (filters, address cap, region codes); Jito's bundle API and tip accounts; the Sender tip-account list; the pump.fun `create_v2`, `buy`, `sell` account lists from the IDLs already in `docs/idls`.

---

## 14. Proposed `CLAUDE.md` for `~/pump_sniper`

```
# pump_sniper

Live pump.fun sniper built from the reverse-engineered target 2CQgjcdN… (docs/target_system.json,
docs/math_engine_blueprint.json) and the signal study (docs/SIGNAL_STUDY_AND_EXECUTION.md).
Design: docs/LIVE_SYSTEM_DESIGN.md. Wallet list: produced by ~/pump_scorer (follow_list.json); never on chain.

Workspace: crates/router-abi (no_std layouts), programs/router (pinocchio), crates/sniper (bot),
crates/sim (record/replay/paper/calibrate). pump_scorer is a library dependency for decoding, curve
math and exit simulation; do not duplicate that code here.

Rules
- Every cargo command that compiles takes --jobs 2 on the laptop, one at a time; release builds and
  cargo build-sbf run on the VPS through ops/deploy.sh.
- Write deliverables (reports, measurements, ledgers) to disk early and update them; never hold results
  for a final write.
- Only the API key, the bot keypair path and the program id are configuration; everything else has a
  measured default with its provenance in a comment.
- Money gates: no phase spends more than learning size until its gate in the design is met and reported.
- Never log keys; .env and keys/ are gitignored; the repo is private.
- Report numbers as measured, per class, with n; never quote the study's +1 numbers as expectations.
```
