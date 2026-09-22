# Math engine v2: a copycat-or-better pump.fun engine

Companion: `math_engine_v2.json` (every constant and rule below in machine-readable form, tagged with its provenance), `math_engine_blueprint.json` (what the target actually did), `docs/verified/target_system.json` (router layouts and transaction templates), `docs/verified/*_verified.json` (terminal router decodings).

Every number in this document is tagged: **[proven]** = exact on the target's 48 h dataset or its disassembly; **[strong]** = consistent across that dataset; **[math]** = follows from the bonding-curve formula with the observed fees and was checked numerically; **[design]** = my proposal, to be validated by replay before production.

---

## 1. Answers to your questions

### 1.1 Is he really tracking those wallets, or reacting to the same trigger they react to?

He is keying on the identity of the wallet inside a *pending* transaction. That much is proven; how the identity list is maintained is not observable and does not matter for your build.

- The router's 0x1c instruction carries the whale's public key as account 19 and a lamport guard equal to that whale's balance **before** its pending buy in 681 of 685 cases **[proven]**. A system reacting to a volume pattern cannot write a specific wallet's identity and pre-balance into its own transaction bytes.
- 558 of those copies executed before the whale's buy landed and aborted on the guard **[RETRACTED 2026-09-14 — was tagged [proven], which was an overstatement of a source that said "strong inference, not proof"]**. The 558 are *failed* copies that bought nothing, and error 481 (2,098 cases) is the **slippage** guard, meaning those copies arrived *after* the whale's buy — so the route fired on both sides of the boundary, the signature of a spray, not of early sight. The guard input (the whale's pre-buy balance) needs only an account subscription. See `docs/final_system/VISIBILITY_LATENCY.md` section 4.
- The signal id in the ComputeBudget tail is reused across 1 to 8 mints, and when reused the same creator (50%) or the same pre-entry buyer (60%) is present on every mint of that id **[proven]**.
- Creation snipes land behind the creator's own buy in 1,192 of 1,192 covered cases **[proven]**. He attempted 3,930 launches against roughly 31,000 in the window, so he is selective, and dev-buy size is not the filter: launches he attempted but never entered have the same dev-buy distribution **[strong]**.

The only alternative that fits all four facts is an on-the-fly score of the wallet named in the pending transaction (age, funding cluster, prior launches). That is observationally identical to a list, and for you it reduces to the same component: a wallet scorer fed by the stream. The 35% of cut-ins with no identified wallet in the window could be unlisted tracked wallets or a secondary flow trigger; the engine below treats anonymous flow as confirmation only.

Should you copy his wallets? Seed with them, never depend on them. His top creator launched 70 tokens in 48 hours; serial launchers rotate wallets. Section 3 defines the scorer that keeps the list alive.

### 1.2 Should you copy the system?

Copy the mechanics, replace the policies.

Copy as-is **[proven]**: the stateless router (sell "balance minus keep", exact-in buy with on-chain slippage and deadline guards), durable-nonce multicast (one nonce per intent, losers cost nothing), the seeded token account per intent, fixed CU budgets per template, the chunk arithmetic, the same-slot quick first chunk, the T+5/6 and T+10/11 checkpoints, the 8-slot TWAP with the momentum-hold skip, and tips instead of priority fees wherever the tip reverts on failure.

Do not copy: priority fees at 16 to 21 times the competitor p90 (block position tracked arrival order, not fee, and 47.6% of his priority fees were burned on failed copies) **[proven]**; slippage computed from the previous slot's state (62 to 93% failure on 3 to 4.5 SOL direct copies) **[proven]**; the 0x1c whale spray (6.4% fill) **[proven]**; a static list; no stop and no reaction to the creator selling (the single-dump class lost 46 SOL on 590 positions) **[proven]**; the broken 0x22 AMM buy.

The benchmark to beat, from his 48 hours: net +0.26 SOL per creation snipe and +0.23 SOL per cut-in at 2.4 and 2.8 SOL average size, 47% win rate, with landing costs eating 41% of gross and failed copies alone 14% of gross.

### 1.3 Preconfirmations, a 400 ms window, and your decoded terminals

Yes to all three, layered as follows.

**Tier 0, Preconfirmations** (WebSocket `preconfSubscribe` on `wss://beta.helius-rpc.com`; frame = `version u8 | slot u64 | transaction_index u64 | status u8 | bincode(VersionedTransaction)`; status 0 Failed, 1 Success, 2 Unknown; Professional plan; 10 credits per message). This is the earliest public signal: the leader has scheduled the transaction but it has not executed. Two caveats from the docs: the transaction can still fail or be dropped, and coverage exists only for slots whose leader forwards to Helius, so the stream is not continuous. Your engine must know per slot whether tier 0 is live.

**Tier 0b, preprocessed transactions** (`preprocessedSubscribe`, shred stage, about 8 ms ahead of processed, best effort, no execution metadata). It fills the slots tier 0 does not cover.

**Tier 1, LaserStream account stream at processed commitment** on every BondingCurve account (owner = pump program, discriminator `17b7f83760d8ac60`, reserves at offsets 8/16/24/32). This is ground truth for 100% of trades regardless of which router produced them, one slot late. It drives the hold-phase state machine and reconciles the tier-0 shadow state.

Your decoded terminals are what make tier 0 and 0b readable. Direct pump instructions are 30% of bonding-curve trades by count; with Axiom, pump mobile, Padre and DFlow you read 92% (Mayhem, pump's own autotrader on mayhem coins, is another 28% of that total and is trivially decodable; GMGN at 3% is the next one to add). Undecodable pending transactions on a watched curve are still useful: count them as "unknown pending" for the competition count, and let the tier-1 update resolve them a slot later.

The 400 ms window is a per-mint ring buffer keyed by local receive time, never boxed by slot (46% of his cut-in pre-entry trades sat in the previous slot **[proven]**), deduplicated by signature across tiers.

### 1.4 The earliest signal with the highest extraction ratio

The bonding curve is a constant-product pool, so a round trip is a bet on which side of your fill the next few SOL land. With V the virtual SOL at your fill, s your size and F the net SOL others buy after you and before you sell, the gross multiple is **[math]**

    m(V, s, F) = (V + s + F)^2 / ((V + s)^2 + s*F)

and the net multiple is 0.975 × m at the observed 1.25% per-side fee. On a fresh curve a 1.8 SOL fill returns ×1.16 net if 3 SOL land behind it, ×0.975 if nothing does, and ×0.86 if 2 SOL are sold into it. With 0.04 SOL of landing cost the break-even follow-through is 0.8 SOL on a fresh curve and 1.5 SOL at 30 SOL real. Every SOL that lands *ahead* of you instead raises the bar.

That is why anonymous impulse metrics (unique buyers, buy/sell ratio in a tight window) fire after the crowd by construction: the flow they measure has already landed ahead of you. The only way to have the flow land behind you is to predict it, and identity is the predictor. Ranked by time of information and by his realized results:

1. **A pending `create_v2` from a graded creator, seen at tier 0.** Nothing else exists yet. His best sub-buckets are exactly "almost nobody ahead": largest pre-entry buy under 0.5 SOL gave +131 SOL on 173 positions at a 60% win rate, curve under 1 SOL real at fill gave +135 SOL on 257 **[proven]**. Overall creation snipes netted +341 SOL on 1,328.
2. **A pending buy of 0.75 SOL or more by a graded whale on a curve with 2 to 40 SOL real, seen at tier 0.** Trigger buys of 1 to 2 SOL gave +84 SOL on 266 (58% win); curves at 20 to 40 SOL real gave +52 SOL on 244 (61% win); curves above 40 SOL lose **[proven]**.
3. **Anonymous impulse** (two or more unique buyers, 1.5 SOL or more, zero sells, token age 30 slots or less, and at least one buyer with a known grade). Disabled for sizing by default; allowed as a 0.5 to 1.0 SOL learning trigger until its follow-through distribution is measured.

Preconfirmations also give you two things he inferred blindly: the **competition count** (pending buys ahead of you on the mint, which sets your projected fill state and therefore a slippage bound that does not fail) and the **pending flow behind your fill**, which makes the same-slot quick chunk a deterministic decision instead of a threshold guess.

---

## 2. Curve model

Read `initial_virtual_*` from the pump Global account and the live fee schedule from the fee config account at startup; the constants below are what applied in the window.

| Item | Value | Tag |
|---|---|---|
| Genesis reserves | vtok 1.073e15, vsol 30e9, rtok 793.1e12 | proven |
| Buy exact-in | `t = vtok − floor(vsol·vtok/(vsol+s_net)) − 1`, capped at real_token_reserves | proven |
| Sell exact-in | `out = vsol − floor(vsol·vtok/(vtok+t))` | proven |
| Fees | 95 bps protocol + 0/30 bps creator, per side; router buys pay `1.0125 × sol_in` on top | proven |
| Impact of a buy | marginal price × `((vsol+s)/vsol)^2` | math |
| Size for a given impact | `s_cap(I) = vsol·(√(1+I) − 1)`: 1.46 / 2.86 / 4.21 SOL on a fresh curve at 10 / 20 / 30% | math |
| Graduation | `complete` at real_token_reserves 0 (about 85 SOL); never enter above the real-SOL cap | proven |

Shadow state: apply every pending tier-0 event with status not Failed to a per-mint copy of the confirmed reserves in (slot, txi) order; the tier-1 update replaces the copy each slot and drops what did not land.

---

## 3. Signal layer

**Wallet scorer** **[design]**, computed from tier 1 and refreshed continuously, half-life 24 h:

- `F_after`: median net SOL inflow into the curve during the 5 slots after this wallet's buy, excluding itself.
- `copier_count`: distinct wallets that bought within 2 slots after it in at least 30% of its last 20 buys.
- `hit_rate`: share of its last 20 buys where price 10 slots later was at least 1.10×.
- Creators only: `launch_reach` (median real SOL by slot +10 on its launches), `launch_competition` (successful buys landing before txi +100 in the create slot), `rug_rate` (share of the last 5 launches where the creator or its funding cluster sold half its tokens within 30 slots).

Grades: **A** creators with launch_reach ≥ 6 SOL and rug_rate ≤ 0.2 on 3+ scored launches, whales with F_after ≥ 3 SOL, 3+ copiers, hit_rate ≥ 0.5; **B** at half those bars; **C** known but weaker (confirmation only); **blacklist** at rug_rate > 0.4. Seed the 60 dev wallets, 82 whales and 30 frequent pre-buyers from the blueprint as grade B and let the data promote or demote them within a day. Discovery: every curve that reaches 8 SOL real within 10 slots of creation contributes its creator and first three buyers as candidates; every buy of 1 SOL or more followed by 2 SOL of inflow within 3 slots contributes its buyer.

---

## 4. Entry engine

**Gates** (all must pass) **[strong where a number is given]**: SOL-quoted, not complete, real SOL ≤ 20 (creation) / 40 (cut-in), zero pending sells in the window, creator has not sold and is not blacklisted, pending buys ahead ≤ 6 (creation) / 4 (cut-in), mayhem mode off by default, concurrency and exposure caps, and for creation snipes tier 0 or 0b must cover the current slot (a one-slot-late creation snipe is a different, losing trade).

**Projected state**: V′ = confirmed V plus every pending buy ahead of you. All slippage and sizing use V′.

**Expected value** **[design]**:

    EV(s) = p·s·(φ·m(V′,s,F_up) − 1) + (1−p)·s·(φ·m(V′,s,F_down) − 1) − C_land(s)

with grade parameters A: p 0.60, F_up max(3, F_after), F_down −1; B: p 0.50, F_up max(2, F_after); C: p 0.45, F_up 1.5. Enter if EV ≥ max(0.02·s, 0.03 SOL). These reproduce his realized net of about +0.05 SOL per 1.8 SOL position at grade B and must be recalibrated from replay.

**Sizing** **[design]**: `s = ladder(min(s_cap_impact, s_cap_bankroll, s_cap_grade, s_cap_follow))` with impact caps I_max = 20 / 12 / 8% by grade (2.9 / 1.7 / 1.2 SOL on a fresh curve, which is his creation ladder), half-Kelly bankroll cap never above 5% of bankroll, grade caps 4.0 / 2.5 / 1.0 SOL, and s ≤ 0.6·F_up so the first 40% chunk is absorbable. A deterministic EV is monotonic in size, so the caps are the policy; tune those, not the formula.

**Slippage** **[design on proven failure data]**: `min_tokens_out = tokens_out(V′, s)·(1 − τ)` with τ 4% when tier 0 covers the slot, 6% on tier 0b, 10% on tier 1 only; router `max_sol_cost = 1.02·s`. His router copies used 0.60 / 0.89 / 0.96 of received tokens (p10/p50/p90); his direct copies failed 29% at 1.2 SOL up to 93% at 4.5 SOL because the reference state was stale.

**Deadline**: decision slot + 1 for creation snipes, + 2 for cut-ins, enforced by the router's deadline field or Lighthouse on non-nonce copies. **Failure policy**: never retry a creation snipe as a creation snipe (he never did); one same-slot re-price for a cut-in if a tier-0 frame explains the miss, else abandon.

---

## 5. Landing engine

**Lanes**: L1 Helius Sender Max (regional `*-sender.helius-rpc.com/fast` nearest the VPS, `skipPreflight true`, `maxRetries 0`, tip ≥ 0.001 SOL to one of the ten Sender tip accounts, a priority fee is required, 50 TPS default); L2 node1 relay (four `node1*` tip accounts, 1.1 M lamports on buys and 1.0 M on sells, 97% leader coverage, won 60% of his landed buys); L3 Jito backrun bundle `[trigger_tx_bytes, our_buy]`, the only lane that lands deterministically at trigger txi + 1 (his plain lane did so in 34 of 35 cut-ins and 29 of 31 creation snipes) and is dropped for free if either transaction fails; L4 optional direct TPU from the VPS for sells.

**Multicast under one nonce**: copies differ only in tail bytes and tip destination; the first to execute advances the nonce and the rest are rejected before execution at zero cost. Nonce pool 6 for buys and 2 for sells, one use per nonce per slot, at most 3 intents in flight per slot. Creation buys go L1 + L2 (+ L3 when the create is pending); cut-ins go L3 + L1 + L2. Quick chunks are one nonce copy with a priority tier; scheduled chunks are three no-nonce copies at zero priority fee whose duplicates abort with error 170 for 5,000 lamports.

**Bid policy** **[design]**: budget `B = clamp(0.30·EV, 0.0011 SOL, B_max)` with B_max 6 / 4 / 2% of size by grade. Tip lanes carry the whole budget as the tip (it reverts on failure). Fee lanes carry `priority_fee = max(0.001 SOL, 1.5 × competitor p75 over the last 4 slots of the same leader)`, never above a quarter of the budget. No escalation inside an intent (his 1.01× lane never landed better). Compute unit price is `floor(F_target·1e6 / cu_limit)` so the fee lands on a round target, matching his fee identity `5000·signers + ceil(cu_price·cu_limit/1e6)` **[proven on 14,062 of 14,062]**.

**CU limits** **[proven]**: direct buy 97,290 (≤ 3 SOL) / 89,790 (≥ 4 SOL), router buy 100,990 / 94,490, multicast sell 160,000, nonce sell 100,000, AMM buy 138,500, standalone close 50,000. Simulate each template per token program at startup and keep 1.3× consumed for buys.

**Templates** **[proven]**: direct buy `[AdvanceNonce | CU limit+tail | CU price+tail | CreateAccountWithSeed (12 random hex chars; 182 bytes / 2,157,600 lamports for Token-2022, 165 / 2,039,290 legacy) | InitializeAccount3 | buy_exact_sol_in | tip]`; router buy `[AdvanceNonce | CU limit+tail | CreateAccountWithSeed | ROUTER 0x0e | tip]`; sell chunk `[CU limit 160,000+tail | ROUTER 0x07 (keep, 0) | CloseAccount iff keep == 0 | tip]`. The seeded account costs 150 + 4 to 6 k CU against 20 to 27 k for the ATA program, is deterministic per intent so every copy targets it, and gives each re-entry a fresh account.

---

## 6. Exit engine

Chunk arithmetic **[proven on 5,068 of 5,068]**: `unit = R // 100`, `chunk_k = unit·P_k`, `keep_k = R − unit·cumP_k`, final keep = 0 with CloseAccount, `min_sol_out = 0`.

State machine per position: FILLED → QUICK_DONE → HOLD → MOONBAG → CLOSED, driven by pending-behind flow (tier 0), price ratio and running maximum, net flow since entry and since the last chunk, slots since the last buy, and any pending sell by the creator or the trigger wallet.

- **T+0 quick chunk** **[design, deterministic version of his proven flow-conditional chunk]**: with G = pending buys behind your fill in the fill slot, sell 40% if G ≥ max(0.5·s, 1 SOL), 25% if G ≥ 0.25·s, else nothing; nonce quick lane so it lands in the fill slot or the next. His quick class made +294 SOL on 766 positions (62% win) at 1.00 / 1.13 / 1.37× (p10/p50/p90) **[proven]**. On the *ladder family* level the `40/rest` family returned +53 SOL at a 65% win rate against +0.06 SOL at 38% for `35/rest`, while `35/60/rest` returned +53 SOL at 88% **[proven]** — but that is a statement about ladder families, **not** about the 40%-first and 35%-first populations, and it does not support a first-chunk-level preference: the blueprint records the 35-vs-40 choice as an unexplained per-profile constant tied to the quick sell's fee tier. Selling 40% after 2 to 3 SOL landed behind a 1.8 SOL fill recovers 45 to 48% of cost **[math]**.
- **T+5/6** **[strong, accuracy 0.75 to 0.78 vs base 0.63]**: without a quick chunk, sell 100% if price < 1.13× or net flow since entry < 2 SOL; after a quick chunk, sell the rest if price < 0.955×.
- **T+10/11** **[strong, accuracy 0.69 vs 0.61]**: after a quick chunk, sell the rest if price < 1.10×; otherwise sell 60% of the rest, keep 5% of the original as a moonbag and sell it 5 slots later regardless of price. The "hold everything at ≥ 1.5×" rule failed out of sample; do not implement it.
- **TWAP for older curves** **[proven schedule]**: 30% at T+10 then 17% every 8 slots from the previous landed chunk; skip a tick when price ≥ 1.10× the previous chunk's price or net flow since it is positive **[strong]**, at most two consecutive skips **[design]**. This was his weakest class (+6.8 SOL on 261); prefer the 40/30/rest or 35/60/rest families (+39 SOL at 61% and +53 SOL at 88% win).
- **New** **[design]**: (a) a pending sell by the creator or trigger wallet of 30% or more of its balance → sell 100% on all lanes at once, landing in the same slot behind theirs; (b) drawdown stop at T ≥ 2 when price ≤ 0.85 × its maximum and ≤ 1.0× entry; (c) stagnation: 6 slots without a buy and price < 1.05× → sell 100% (this formalises his T+5/6 dump, where slots since the last buy was 4 to 6); (d) hard timeout 90 slots (creation) / 150 (cut-in), his p99 hold was 88.

---

## 7. Risk, capital, validation

Max 8 open positions, 30% of bankroll open, 5% per position, 5% hourly loss stop with a 30-minute pause, fee-lane kill switch when fewer than 25% of the last 50 fee-lane intents landed, wallet demotion after 3 consecutive losers. He ran up to 12 positions and 56 SOL open on a 73 to 110 SOL working balance and swept 499 SOL in 48 hours.

Before live: backfill 24 hours from LaserStream, rebuild per-mint event streams, measure the follow-through distribution after every graded-wallet event at 1 / 3 / 5 / 10 slots, calibrate p, F_up, F_down and τ per grade, then paper-trade with simulated fills at txi + 20 / + 100 / + 400 to bound latency sensitivity (his fills sat at +27 / +93 / +379 after the create). Go live when paper net per 1.8 SOL position is at least +0.15 SOL over 500 positions, fee burn is at most 10% of gross, and same-slot landing on creation snipes is at least 80% when tier 0 covers the slot.

---

## 8. What I still need

From pump.fun, to be read from chain rather than assumed: the live fee schedule and tier boundaries; the `create_v2` layout and dev-buy bundling; fee-recipient rotation and the creator-vault and cashback accounts required by the trade instructions (the IDLs in `docs/idls` cover this); the Token-2022 extension set on new mints; mayhem-mode semantics; USDC-quoted curves if you want them; the PumpSwap pool derivation for positions that graduate mid-hold.

From infrastructure: a Helius Professional plan, the LaserStream and Sender regions nearest the VPS, a 24-hour measurement of Preconfirmation slot coverage, node1 relay access, Jito bundle access, and eight funded nonce accounts.

From you: the starting bankroll and the per-position cap (the Kelly caps assume 100 SOL); whether to trade mayhem-mode and USDC curves at all; and whether you can source a validator-side or relay-side pending-transaction tap. Without one, Preconfirmations is the earliest feed available to you, which is enough for the creation and whale-follow lanes but not for his mempool-style whale back-run.
