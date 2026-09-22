# Live System Feasibility — Answers Grounded in the Research Reports

Scope note: these answers use only the four research reports supplied (each claim there carries a file+line citation). I ran no tools, compiled nothing, and made no network calls, per the read-only / memory-pressure rules. Throughout I separate **"can be built"** (well-supported) from **"will make money"** (not established). I never promise profit.

Terms are defined on first use: a **relay** is a paid service that forwards your signed transaction straight to the current block producer (the "leader") instead of through public gossip; a **tip** is a plain SOL transfer to the relay's account inside your transaction, paid only if the transaction executes; a **bundle** is an ordered group of transactions a Jito-style engine runs all-or-nothing; a **shred** is a fragment of a block the leader streams out while still building it; a **durable nonce** is a stored one-time value used instead of a recent blockhash, so only one of several copies sharing it can ever execute and the losers are rejected before execution at no cost; a **priority fee** is compute-unit price × compute-unit limit, charged on any transaction that executes even if it then fails; **compute units (CU)** are the metered execution budget; an **ALT (address lookup table)** is an on-chain list of keys a transaction references by 1-byte index to fit the 1,232-byte size limit; **colocation** is renting a server network-close to the endpoints so each round trip is a few milliseconds.

---

## Q1. Can Claude build the final system (own pinocchio program + off-chain driver + pump_scorer feed)?

**Yes — building it is well-supported. Making it profitable is a separate, unproven question.**

- The scorer side already exists and runs: 40,516 lines of Rust, 30,418 non-blank/non-comment, 349 `#[test]` functions (Report 4, measured). It already emits `out/follow_list.json` (up to 500 ranked entries) atomically each report round (Report 3).
- The bot side does **not** exist yet: `~/pump_sniper` is absent, and `pump_scorer` is a binary-only crate with no `src/lib.rs`, so the planned library split has not happened (Report 3, established).
- The full design is specified in `LIVE_SYSTEM_DESIGN.md`. Estimated new work: on-chain pinocchio router ~4–7k lines (8–9 handlers) compiling to ~80–150 KB; off-chain ~12.5–23k new lines reusing ~12.6k scorer lines as a library (Report 4, inferred). That is the same order as the scorer itself — a bounded, precedented build.
- The target's mechanism is decoded to **established** confidence: router opcodes, guards, nonce lanes, tip/fee tables, landing behaviour (Report 1). There is enough to clone from.

Bottom line: **can be built — high confidence.** Whether it earns is governed by Q8/Q10 and is not established.

---

## Q2. Pre-confirmation stream on followed wallets, or subscribe to terminals + both pump programs + LaunchLab and filter by keys?

**Use two listeners with separate jobs; do not build the wallet-filtered processed subscription for entries.** (Report 2, the whole report's recommendation.)

1. **Entries — pre-confirmation feed.** A `preconfSubscribe` stream whose filter is the 500 follow-list addresses (309 wallets + 191 creators), **not** the programs and **not** the routers. Pre-confirmation = the leader has scheduled but not executed the transaction; reported ~5–50 ms ahead of shreds.
2. **Scoring / ground-truth / exits — the program-level stream at processed commitment** (pump.fun + LaunchLab on one socket, filtered by account keys on our side). "Processed" = executed in the block but not yet voted. This is what the scorer already runs, for no extra credits.

**Why not the wallet-filtered processed subscription (your "option b") for entries:** a processed frame is post-execution; landing one slot late is negative on *every* entry class (−0.014 to −0.024 SOL per SOL, Report 2 / SIGNAL_STUDY §5). For pump.fun it is also redundant with the program stream. Exits, by contrast, cost only ±0.004 per SOL when a slot late — so pre-confirmation is an *entry* cost, not an exit cost.

**Why not routers as the filter:** creators launch direct on 99.9% of launches and wallets trade direct on 10.6% of triggers — a router filter would miss those. Routers pick the decoder, not the subscription (Report 2, established).

**The gating caveat (honest):** pre-confirmation coverage (share of slots), the `accountInclude` address cap, and the real lead time over processed are all **not established** — this is the Phase-0 gate. If coverage turns out small, there is no viable entry-listening path, and falling back to processed commitment is not one.

---

## Q3. How does the system shift tracked wallets when a new wallet outperforms the old ones long after the initial list?

**The scorer already re-ranks continuously; the bot-side consumer that acts on it is not built yet.**

- The scorer rebuilds the ranked list every report round (default **15 min**, not hourly as `LIVE_SYSTEM_DESIGN` states) and writes it when the registry changed (Report 3, established). A new wallet enters the first round it is *listed + confirmed + passes every gate* (n ≥ 5, t ≥ 2, ≥ 5 coins, crowd-adjusted edge > 0, not a dev/side/same-entity wallet). An old one leaves the same round a gate rejects it, when it goes dormant (168 h with no trigger), when its class turns cold/bad, or when it drops below rank 500. Archived wallets re-enter immediately on re-qualifying, keeping their history.
- **No hysteresis exists today** — verdicts are recomputed from scratch each round (Report 3, established).
- **Proposed bot behaviour (designed, not built):** hot-reload the file (validate, keep last good on error, diff against the "armed" set, swap atomically); **promote** only after ~K consecutive versions (≈1 h) plus new triggers since first listing — a live split-half; **demote** asymmetrically — immediate for identity/safety facts, two rounds for statistical verdict changes; a **rank band** (arm top N, keep until it drops below ~1.25N); **churn caps** (per-hour promotion cap; freeze promotions if one reload would change >20% of the armed set).
- Measured churn: verdict flips 0.04–0.18% per entry per round; top-50 wallets lose 0.57 members/round (max 4). The rank-500 tail is ordered by noise (last excess_lb 0.017 < median standard error 0.027). The largest churn event on record was a rule change (3,068 wallets in one round), not the market (Report 3).
- **Whether the list is trusted at all** is decided by the W0–W3 checks at the end of the 5-day run (~2026-09-16); if W0 fails, the list is not used.

---

## Q4. Is "Claude Fable 5.1 with ultracode" (multi-agent orchestration) capable of building it given a good CLAUDE.md?

**Not established by the reports** — nothing on disk speaks to the capability of a specific named model or orchestration product, and I will not vouch for a model's abilities from memory. What the reports *do* support:

- The build is **specified and bounded** (`LIVE_SYSTEM_DESIGN.md`), with a working 40k-line, 349-test precedent (the scorer). A well-scoped, well-tested target is a good candidate for agent-driven construction, and the design already calls for a CLAUDE.md rule (Report 4).
- Two hard constraints any agent build must encode in that CLAUDE.md: **compile Rust with `cargo … --jobs 2`** and never more than one compile at once (the WSL box is 3.7 GB / 6 cores and parallel builds have dropped the connection); and run `cargo build-sbf` (the ~1 GB Solana toolchain) **on the VPS, not the laptop** (Report 4 places platform tools on the VPS).
- Use agents for **adversarial verification** (independent attempts to refute a finding), not breadth of search — the standing rule is that many agents on a limited dataset produce confident false edges.

So: the *work* is a plausible agent build. The bottleneck is not orchestration horsepower but (a) the unmeasured Phase-0 gates (Q2), (b) the compile/memory constraints, and (c) verification discipline. No orchestration setup changes whether the system is profitable.

---

## Q5. How many lines of code — pinocchio program and off-chain?

All figures are **inferred estimates** (Report 4); the target has no source to compare, only a binary.

- **Pinocchio program:** ~1,700–2,800 lines of program code + 400–700 lines of shared layouts (router-abi) + 2,000–3,500 lines of LiteSVM tests ≈ **4,000–7,000 lines total**, for the wide 8–9-handler scope (pump buy incl. trigger-guarded, pump sell, buy_v2/sell_v2 for non-SOL quotes, PumpSwap buy/sell, LaunchLab buy/sell, optional CPMM sell). Compiled ELF ~80–150 KB (central ~100 KB). The design's own narrower launch scope is only 3 opcodes (~72 KB). For reference the target's actual router is 292,912 B / 30,837 disassembly lines / 19 opcodes.
- **Off-chain:** ~9,500–17,100 new non-test lines + 3,000–6,000 test lines ≈ **12.5k–23k new lines**, reusing ~12.6k scorer lines (decoders, curve math, exit simulators, preconf/ws ingest) as a library. Same order as the scorer (40,516 lines).

---

## Q6. Best VPS specs and location.

- **Specs:** 4–8 cores, 16 GB RAM, NVMe SSD (Report 4 / `LIVE_SYSTEM_DESIGN` §12). The same box runs the scorer under systemd and does the `build-sbf` compiles.
- **Location:** **Frankfurt, Amsterdam, or Newark**, chosen by a **measured round-trip time (RTT)** to the Helius Sender / LaserStream / Gatekeeper endpoints and the Jito block engine — a day-0 test, not yet settled. **There is no validator-geography argument anywhere in the docs**, so region-by-leader-location is not established.
- Only measured latency figure: **229 ms median RTT from the WSL laptop**; the "15–40 ms next to the Helius edge" is a claim in the doc, not a measurement.
- **VPS monthly price: not established** on disk.

---

## Q7. How many tip / landing endpoints, and what else is needed?

**At launch: 2 lanes.** Helius Sender (regional fra/ams/ewr URL, 0 credits, 50 TPS, dual-routes to validators and Jito) and Jito bundles, with a plain RPC fallback (Report 4). **After a week of landing data, evaluate 4 paid relays:** bloXroute, Nozomi, Astralane, 0slot. So **2 now, up to ~6 to test.**

- The target's private **node1** relay (97% leader coverage) is **not available to us.** NextBlock is not named anywhere; Temporal is only the operator of the Nozomi tip account.
- Target benchmark for scale: it tipped node1 (4 accounts), Jito (8), Helius Sender (10), plus 8 smaller relays — 60 tip destinations used 3+ times; 48 h tips totalled 146.3 SOL (Helius 73.4, Jito 64.2, node1 6.6).

**What else is needed:** 8 funded durable-nonce accounts (6 buy, 2 sell; rent ~0.0116 SOL) plus fresh seeded token accounts as a second dedupe layer; fixed CU templates and a stable fee identity (`5000×signers + ceil(cu_price×cu_limit/1e6)`); the Helius Professional plan ($999/mo, 200M credits; design estimate ~60M bot + ~20M scorer); a startup check that hashes the deployed program and refuses to trade on a mismatch; a per-lane×leader landing table and kill switches. Note one unresolved conflict: Sender's minimum tip is listed as **0.0002 SOL** in one doc and **0.001 SOL** in another — read the live Sender docs before relying on it.

---

## Q8. Can tips and fees be handled as efficiently as, or better than, the target?

**Plausibly better — mostly on cost — but only in the model. Not proven live.**

The target was inefficient: 48 h fees+tips of **473.2 SOL** against **+503.8 SOL** net; **155.5 SOL (47.6% of all priority fees) burned by 11,379 failed direct-buy copies** that pay full priority fee even when they fail; priority fees at **16–21× the competitor p90** while block position did **not** follow fee; landing was **41% of gross**; per position it spent **0.182 SOL** (6–10% of size) on its SOL book (Report 1, established).

How to beat that (Report 1 §"beat", Report 4):

- Route every buy through a **guarded router**, so a failed copy costs the 5,000-lamport base fee instead of a full priority fee — and a durable nonce makes losing copies get rejected before execution at zero cost.
- Carry the "bid" as a **tip** (reverts on failure) rather than as a priority fee.
- Drop the 16–21× overpay, the ×1.01 fee twin lane (lands no better), and the 0x1c spray (6.4% fill).
- Design tip budget: `clamp(0.30 × EV, 0.0002 SOL, 6/4/2% of size by class)`.

Benchmark for cheap landing without competition: the target's own custom-pair book cost **~204,654 lamports** priority+base per landed trade vs **~10 M** on the SOL book, at comparable fill.

**Honest limit:** what winning **position 1** will actually cost *us* is unmeasured until Phase 3. Position 1 behind a wallet realistically needs a Jito backrun bundle carrying the trigger's bytes (the target hit +1 on 29/31 snipes at a ~0.035 SOL tip), and whether we can bundle from a pre-confirmation frame is **not established** — the target's earlier private feed (a node1 pending-transaction tap) is not available to us. The study assumes ~0.0021 SOL/round-trip; the target paid 0.182. Cheaper-in-the-model ≠ we will land as well.

---

## Q9. Does Claude need a prefunded Solana wallet locally, and how much?

**Yes — and the hard rule is a dedicated hot wallet with limited funds, never your main wallet.** The key lives where the bot runs (the VPS), and Claude-on-the-VPS does the deploy and testing, not you.

Amounts (Report 4, at 6,960 lamports/byte):

- **Program deploy (~100 KB ELF):** ~0.70 SOL locked permanently in ProgramData (0.56 at 80 KB, 1.05 at 150 KB), plus a temporary deploy buffer ~0.70 SOL (refunded on completion), plus ~0.0005 SOL write fees → **peak ~1.4 SOL.** (Target's two ProgramData accounts lock 2.11 + 2.31 SOL.)
- **Nonce accounts:** 8 × 80 B ≈ 0.0116 SOL. **Seeded token accounts:** ~0.00216 SOL each.
- **Practical figure for build + deploy + infra: ~1.5–2 SOL** in the dedicated hot wallet.
- **Trading capital is separate** and is an open decision (see Q11 and "what I need"). The staged path risks funds only gradually: shadow first (nothing sent), then live landing tests at **0.05–0.10 SOL/position**, then **≤0.75 SOL** (5% of a 15 SOL bankroll), scaling to 1–3 SOL only as the bankroll grows to 20–60 SOL. The target ran on 73–110 SOL working balance, up to 56 SOL open, ~9.9 SOL/h in fees — **not reproducible at 15 SOL** (Report 3). No risk-of-ruin figure is computed anywhere in the docs.

---

## Q10. How sure is Claude of building a copycat — or a better version — if the user only hands over a Helius Professional key and compiles on the VPS, without testing anything themselves?

Split into two claims, because they have very different confidence.

**Building the software (a working copy): high confidence.** The mechanism is decoded to "established" (opcodes, guards, nonce lanes, fee/tip tables, landing). Claude on the VPS — given the API key, a funded hot wallet, and deploy authority — can build, compile (`build-sbf` on the VPS, `cargo --jobs 2`), deploy, and run it. You not testing yourself is fine and expected.

**Building a *profitable* copy, or a *better* one: not established — much lower confidence.** Reasons, all from the reports:

1. Only narrow edges survive in-sample (+0.11/SOL good creators at position 1; +0.11–0.17 for hot wallets buying ≥2 SOL at position 1); the one independent live check (13.4 h, 2026-09-10) saw good-creator fall to **+0.04** and cold cells to ~0 — only hot-wallet cells held.
2. **No exit policy is separated from its runner-up anywhere** (0 of 10 live cells separated at 2 clustered standard errors).
3. Landing cost at position 1 is unmeasured; 6–10% of size would cancel most of the +0.11 edge.
4. Position 1 needs a backrun bundle carrying the trigger bytes; whether that is possible from a pre-confirmation frame is not established, and the earlier private feed is unavailable to us.
5. The three Phase-0 unknowns (pre-conf coverage per leader, `accountInclude` cap, lead time) gate everything.
6. Risk of ruin: not computed.

**On "without testing anything themselves":** the *user* need not test, but the staged validation is not optional — **shadow mode that decides trades but sends nothing → 0.05–0.10 SOL live → ≤0.75 SOL → scale**, all run by Claude on the VPS with a dedicated hot wallet (never the main wallet). Those phases *are* the testing.

**Bottom line I can honestly give:** highly confident I can build, deploy, and shadow-run a faithful copy; **not** confident it will be profitable, and I will not promise it. "Better than the target" on cost efficiency is plausible in the model and unproven live. Before any real capital: the 5-day study must confirm its primary hypothesis H1, and the Phase-0 coverage gate must pass.

---

## Q11. Start with capital in SOL or in stock tokens?

**Start in SOL only.** (Report 3, `TARGET_CUSTOM_PAIRS` §7 — "do not build custom-quote now".)

- The tokenised-stock / custom-quote book (USDC, SPYx, NVDAx, TSLAx) is explicitly deferred. Its pump-curve half returned only **+0.035/SOL with a confidence interval including zero** (P(mean ≤ 0) = 0.09, median −2.37%, −0.75 SOL once the top-3 positions are removed).
- Most of the target's custom-pair profit came from **Raydium LaunchLab** (+31.70 of +38.03 SOL) — a venue our sniper design does not trade.
- It requires **14.3–31.7 SOL-equivalent of unhedged stock inventory** — most or all of a 15 SOL bankroll — so it cannot run alongside a SOL lane, and it is off entirely if you will not hold stocks unhedged. The program even rejects SOL-in on a non-SOL curve (error 6063); the stock inventory is mandatory, and that P&L was never marked to market.

So hold **SOL inventory only**, and trade the SOL lanes where the established edge sits (lane C good/unknown launches, hot-wallet lane W ≥ 2 SOL, position 1). Custom-quote and LaunchLab arms are exploratory-only in the 5-day study.

---

## What I need from you

1. **A dedicated hot wallet** (fresh keypair), funded ~1.5–2 SOL for build/deploy/infrastructure, with your intended trading bankroll kept separate — **never the main wallet.**
2. **Your trading bankroll number.** The docs' caps collide at 15 SOL (5%/position = 0.75 SOL vs a 1–3 SOL size rule that needs 20–60 SOL); pick a figure and accept starting at learning size.
3. **The Helius Professional API key** ($999/mo, 200M credits).
4. **A VPS** (4–8 cores, 16 GB, NVMe) in FRA/AMS/EWR with deploy access for Claude, so `build-sbf` and the region RTT probe run there, not the 3.7 GB laptop.
5. **Sign-off model for the staged gates:** either delegate go/no-go to the gates or approve each step (shadow → 0.05–0.10 SOL → ≤0.75 SOL → scale).
6. **A decision on tokenised stocks** — confirm you will not hold them (keeps the custom-pair lane off), or flag it for later exploration.
7. **Patience for the study:** wait for the 5-day run to close (~2026-09-16 17:52 UTC) and its H1 + W0–W3 verdicts, plus a Phase-0 coverage probe, before any capital.

---

## Overall confidence

- **Can the system be built? High.** The mechanism is decoded to "established" confidence, the design is specified, and a 40k-line/349-test scorer is a working precedent. LOC and cost estimates are moderate and bounded.
- **Will it be profitable? Not established — I do not promise profit.** The supported edges are narrow (+0.04 to +0.17/SOL, position-1 only), no exit policy is statistically separated, one independent live window already halved the good-creator edge, and landing cost at position 1 is unmeasured (the target paid 0.182 SOL/position while the study assumes 0.0021).
- **Biggest unknowns before any capital:** pre-confirmation coverage / address cap / lead time (the Phase-0 gate — if coverage is small there is no entry path); the true cost of winning position 1; and the 5-day study's H1 and W0–W3 verdicts. Risk of ruin is computed nowhere.
- **Reason for the gap:** the reports establish the *machine* far better than the *edge*. Everything about how the target lands, guards, tips and routes is verified from chain data; almost everything about whether we can reproduce its returns depends on measurements that only exist once the bot runs in shadow on the VPS.