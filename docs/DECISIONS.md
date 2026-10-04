# Decisions, with the alternative each one rejected

Dated. A decision changes only with a new dated entry that names what changed the evidence.

1. **2026-09-16 — Entries come from a pre-confirmation-class feed; gRPC is the backbone, not the
   trigger.** Rejected: "a post-execution stream is enough". Reason: the target lands 89.5% of creation
   snipes in the creation slot and 52% of copies in the tracked wallet's slot; post-execution delivers
   100–400 ms late (`research/docs/target_live/ENTRY_LATENCY.md`). This reverses the assistant's
   conversational position of 09-14, which the user challenged.
2. **2026-09-16 — The bot decodes terminal instruction data itself, in two tiers.** Rejected: waiting
   for parsed events. Reason: pre-confirmation feeds carry no logs or inner instructions; a
   layout-free tier keeps 24/7 detection alive through terminal updates.
3. **2026-09-16 — No follow-list logic on-chain; the program is a thin executor.** Rejected: an on-chain
   allow-list. Reason: the list changes every scoring round; on-chain state costs SOL and time; the
   target's program is also a thin executor with a per-transaction guard.
4. **2026-09-16 — No plaintext signal tags in our transactions.** Rejected: copying the target's
   compute-budget tail. Reason: that tail is what let us decode him; a copy-trader would do the same
   to us.
5. **2026-09-16 — Narrow first: pump.fun curve + PumpSwap, SOL-quoted.** Rejected: copying his full
   breadth (13 opcodes, Meteora, CPMM, 42 quote mints, quote inventory). Reason: none of it is measured
   on our side; the study covers pump.fun; widen after proof.
6. **2026-09-16 — Program before bot.** Rejected: bot first. Reason: smaller, stable interface, one
   deployment, and the landing test (a stop criterion) needs it.
7. **2026-09-16 — The TUI is a separate process over a lossy Unix socket.** Rejected: in-process
   rendering. Reason: a render loop or blocking write on the hot thread costs exactly the milliseconds
   the design is built to save.
8. **2026-09-16 — The scorer stays the only producer of the list; the bot never scores.** Reason: one
   implementation of the gates and one of the exit engine, shared with the study, so a confirmed rule
   cannot drift.
9. **2026-09-16 — Every trading number comes from `FINAL_MATH_ENGINE.json`.** Rejected: constants in
   code. Reason: the study, not the builder, decides; and the pinned rule against best-of-N applies to
   the builder too.
10. **2026-09-16 — The bar is +8.1% net per SOL.** Rejected: "any positive edge". Reason: the user's
    stated purpose; a small edge that loses to the wallet we copy is not a result.
11. **2026-09-16 — Frankfurt, with Amsterdam failover.** Rejected: US-East. Reason: ~35% of leader
    slots in Frankfurt, ~52% with Amsterdam (provisional; re-measure).
12. **2026-09-16 (revised the same day by the user) — Helius only; node1 is not trialled.** Reason: the
    user chose one vendor to avoid a stream comparison; node1's upstream is unstated and whether the
    target uses it is not established. Revisit only if the same-slot landing test fails on Helius alone.
13. **2026-09-16 — The laptop never trades.** Reason: 3.7 GB; it starved the scorer twice.
14. **2026-09-14 — Follow-list strictness is a consistency test, not a depth floor.** Rejected: "more
    history". Reason: depth decays to zero past ~10 coins; consistency separates +0.070 from −0.007.
15. **2026-09-14 — `strict_list_design/DESIGN.md` is not implemented.** Reason: 17 red-team findings,
    including thresholds chosen after looking and an unfalsifiable promotion rule.
16. **2026-09-13 — Study discipline: tie sets, split-half, few hypotheses, agents refute.** Reason: the
    pinned rule that wide search finds confident noise.
17. **2026-09-12 — Keep everything under `research/`.** Reason: scorer code and engine constants cite
    those files; disk is not constrained.

18. **2026-09-16 — Transaction version 1 is supported everywhere, from day one.** Rejected: staying on
    v0 until it matters. Reason: it already matters — mainnet carried v1 from ~09-15, a version-0
    subscriber gets empty frames, and the target moved 80% of his traffic to v1 within a day
    (`research/docs/study_final/TX_VERSION_1_BLINDNESS.md`). The scorer is upgraded before it runs again.

19. **2026-09-16 — Only two measurements gate the build: 24 h of shadow mode (free) and the same-slot
    landing test (~0.01 SOL, C2 criterion 3).** Rejected: the five-test programme. Reason: the user
    wants the build driven by the study, not by tests; the pre-confirmation hit rate is read from the
    bot's own counters during shadow, and credits from its own meter.
20. **2026-09-16 — The session decides routine matters itself and logs them here.** It asks the user
    only about spending SOL, mainnet deploys, keys, creating or pushing repositories, deleting under
    research/, and the go at each phase boundary.

Open, with the evidence that would close them: Helius pre-confirmation hit rate on our list (read during shadow); which relays add coverage; whether durable nonces beat blockhash refresh; whether a
second Newark box earns its keep against ~18–20% US leader stake.

21. **2026-09-16 (study session) — The confirmatory row set is the pre-declared five days, 09-11 17:52
    → 09-16 17:52 UTC.** Rejected: the whole archive from 09-10 01:32. Reason: `PRE_REGISTRATION.md` §8
    registers "five days from 2026-09-11 17:52 UTC" as the test set and `DAY5_EXECUTION_PLAN.md` §D forbids
    moving the window; the earlier 40 hours come from the v3-era recorder (65 keys, pump only) and serve
    as prior history only. The whole-archive figures are reported as a sensitivity.
22. **2026-09-16 (study session) — The crowd baseline for W0–W3 is the second-half in-scope lane-W rows,
    leave-own-wallet-out.** Rejected: the all-rows baseline of `crowd_forward_check.py`. Reason: the
    triggers being judged and their crowd should come from the same period so a regime shift between
    halves does not masquerade as wallet skill; the all-rows version is reported beside it.
23. **2026-09-16 (study session) — Part B's RPC fetch of uncovered target positions runs under a credit
    ledger capped at 300,000 credits, declared before the count is known.** Reason: the brief authorises
    routine RPC calls for it; the cap keeps "routine" bounded and measurable, and the count of uncovered
    positions is measured before any call. If the cap would be exceeded the remainder is reported as not
    fetched and the user decides.
24. **2026-09-16 (study session) — Pure-stdlib Python, streaming, with compact on-disk extracts.** Reason:
    no numpy or pandas on this box, 3.7 GB of RAM; one pass over the rows and one over the tails write
    compact per-row records that every later step reads, so no step re-reads the 1.7 GB archive.

25. **2026-09-16 21:31 UTC (study session 2) — One analysis job at a time, under ~1 GB of RSS, every log
    flushed.** Reason: session 1's conversation was lost when VS Code closed at 21:28 UTC while two
    study scripts (1.5 GB and 0.3 GB resident, both partly swapped) ran beside the editor on the 3.7 GB
    box. The two jobs survived (nice'd, detached) and were left to finish; nothing else heavy starts
    until one ends. Progress is written to `research/docs/study_final/results/SESSION_LOG.md` after
    every step so a crash costs nothing but the conversation.
26. **2026-09-16 21:38 UTC (study session 2) — A landed sell that closes the token account with `keep = 0` is a
    full dump (share 1.0).** Reason: 3,329 of his landed sells have no post-balance because the account was
    closed in the same transaction; every one of them carries keep 0 and close_account, and none has a
    missing post-balance for any other reason. Without this rule 711 single-dump positions were untyped.
27. **2026-09-16 21:45 UTC (study session 2) — On our tails his exit types are replayed one by one, plus a mix
    weighted by his lane's type shares; his signal-id assignment (Q2) is not applied.** Reason: our triggers
    carry no signal id, and his Q2 rule only reaches 33.5% accuracy on his own confirm half anyway.
28. **2026-09-16 21:45 UTC (study session 2) — The B.4 fetch of the 260 uncovered positions (11,156 slots) runs
    only after every step that works on the covered 84% has finished, under the 300,000-credit ledger of
    decision 23, and is reported as pending if the session runs out before it.** Reason: the covered set
    (1,778 positions in scope) answers B.5 and B.6; the remainder refines the long-hold tail and must not
    block the verdict. The brief's own estimate was ~84% coverage.
29. **2026-09-16 22:40 UTC (study session 2) — Age-0 lane-W triggers replayed as a post-hoc, exploratory cell,
    carried in FINAL_MATH_ENGINE.json as `exploratory_addendum`, not as an acting class.** Reason: the user asked
    why the target's main lane was left unpriced; the plan's age ≥ 1 filter had dropped 53,707 tails-era rows
    (age 0 and unknown age) that all carry position-1 fills. The cell was not declared before looking, so it
    cannot adopt; it is second-half checked and becomes a declared cell in the next recording's plan.
30. **2026-09-17 (study session 3) — The user's congestion-entry idea (unique wallets + net SOL in a tight window,
    entered from a post-execution stream) was tested as ONE exploratory step with its plan written before looking
    (`results/14_congestion_entry/PLAN.md`): fixed bands, one primary metric (land one slot after the signal, hold 5),
    derive on the first half, confirm on the second. Result: rejected on the derive half (no positive cell of 30 at
    any fill). No further signals, bands or exits are tried on this recording.** Reason: the user asked for a
    better strategy "if the current one is not worth it"; a wide search on the same five days would manufacture a
    winner (standing rule), so the idea got one honest, declared test instead. Also logged: the report's wording
    "position 2 = one slot late" was wrong and is corrected everywhere it appeared (position 2 = one other buyer
    ahead of us in the trigger's own slot; late = the end of that slot).
31. **2026-09-17 (study session 3) — The B.4 fetch ran on the user's go, frugally: signatures between his own entry
    and last curve sell, then one `getTransaction` per slot (the last successful signature), with a second pass of
    up to 15 signatures for slots whose newest transactions were other bots' no-ops. Ledger: 10 credits per HTTP
    attempt (the census's conservative rate), 117,120 of the 300,000 cap used; validated on 3 recorded coins first.**
    Reason: the price and net-flow path per slot is what the exit questions need; fetching every trade would have
    cost 5–15× more for one candidate (largest single buy) that stays measured on the covered set.
32. **2026-09-17 (study session 3) — Steps 17 (his deferrals valued on his own positions), 18 (skilled or lucky) and
    19 (exits after his landing costs) are descriptive / held-out measurements with plans written before running;
    they are carried in `FINAL_MATH_ENGINE.json` under `session3_exploratory` and change no acting class.** What
    they do change, as recommendations for Phase 2: the shadow bot acts on HOT buys of GATED wallets, prices every
    paper trade under the three landing-cost scenarios of step 19, sizes at 3 SOL on paper, and runs the plain hold
    and the one-green-deferral hold side by side on the same triggers, the comparison declared now (mean difference
    per SOL with coin-clustered SE, decided only after ≥ 2,000 paired triggers).
33. **2026-09-17 (session 3, pre-Phase-1 design; `docs/PROGRAM_AND_BOT_DESIGN.md`) — Five build decisions from the
    target's verified surface, each with its measured reason:** (a) pump's curve buy is a **CPI inside `buy_guarded`**,
    never a top-level `buy_exact_sol_in`: his top-level direct lane burned 58.1 SOL of failed-copy fees in 75 h
    (losers reach the CPI and fail on slippage `6042` with the priority fee committed) against 0.24 SOL on his guarded
    router lane (losers abort at the guard, pre-CPI); (b) the token account is a **seeded account**
    (`CreateAccountWithSeed` + `InitializeAccount3`, both as CPIs inside `buy_guarded`), never an ATA — ~5k CU vs
    ~25k, and the deterministic per-intent address makes duplicate multicast copies collide and fail cheaply;
    (c) buys run on the **durable-nonce lane** (a pool of 2–4 System nonce accounts) so one signed transaction
    multicasts across relays and slots; `deadline_slot` in the instruction is the expiry; (d) an **AMM `sell` exists
    only as the migration fallback** (curve `6005 BondingCurveComplete` → re-issue on PumpSwap), never as an entry;
    (e) **LaserStream subscribes to the whole pump.fun program once**, not per mint — no subscribe/unsubscribe per
    position, zero subscribe latency on a new coin, ~5–14 GB/day at the recorded 36–113 msg/s; pre-confirmation
    carries only the ≤500-address list, re-subscribed each scorer round (900 s), since it has no in-place update.
    The late-sell overlay is NOT in the exit engine; it runs as a paper arm in shadow (decision 32).
34. **2026-09-17 (session 3, later) — Decision 33(a) is withdrawn: the priority fee is charged on the compute-unit
    LIMIT whenever a transaction lands, success or failure (verified: 5,802 of 5,802 of his failed curve buys paid
    exactly 5,000 × signers + cu_limit × cu_price while consuming a median 44,712 of 150,000 CU). Aborting early
    inside a program saves no fee, and a CPI adds no latency either way. Revised: pump.fun's buy and sell are
    top-level instructions built by the bot; the program is a single `guard` instruction (deadline + tracked-wallet
    token balance) placed before the buy; the copy lane's fee-safe channel is a direct Jito bundle (a failed bundle
    is never included and costs nothing), with Sender and node1 as the speed channels.** Reason: the user asked for
    certainty on the fee claim; the data refuted it.
35. **2026-09-17 (session 3, final design answer) — No custom on-chain program (proposed to the user at the phase
    boundary; supersedes 33/34 and CLAUDE.md §3.4's `buy_guarded`/`sell_keep`).** Reason, all measured: his router's
    original job (exact-SOL-in computed at execution) is now pump.fun's native `buy_exact_sol_in`; his guarded buy is a
    pre-execution spraying tool that a pre-confirmation feed makes pointless and that he has all but abandoned
    (739 copies → 4 landings); his keep-semantics sells exist to make sprayed sell copies idempotent, which explicit-
    amount top-level sells also are (a duplicate fails for 5,000 lamports); the tracked-wallet hold-check would abort
    0.5% of hot triggers that average +0.082 per SOL (value ≈ 0); the deadline is Lighthouse `AssertSysvarClock`, an
    immutable program (upgrade authority NONE, verified on chain) that he uses himself. Latency and fees are identical
    to a program (fee on the CU limit; same bytes). Phase 1 = transaction templates + local-SVM tests; the guard program
    stays as the fallback.
36. **2026-09-17 (session 3, final program decision) — Supersedes 35: a two-instruction pinocchio program after all,
    `guard` (deadline + optional tracked-wallet hold check, no CPI, before a top-level `buy_exact_sol_in`) and
    `sell_keep` (reads our balance at execution, CPI `pump.sell(balance − keep)`, accounts forwarded verbatim).**
    Reason: (1) the next-slot sale must be sent before our fill is confirmed (processed stream 100–400 ms on 317 ms
    slots), which only an on-chain balance read allows; (2) the user excludes a third-party guard program, so the
    deadline lives in our own; (3) the census shows programs buy execution-time conditions and idempotency, never
    speed — 88% of successful pump trades are direct — so the buy stays top-level. Decision 35's "no program" was
    right about fees/latency and wrong about the blind sell. Also corrected: he still runs the Lighthouse lane
    (112–224 buys a day through 09-16).
37. **2026-09-17 (session 3) — Lane W hot exit: the acting rule stays the flip; the scorer's `flow` policy (hold while
    net flow > 0, sell on the first slot with flow ≤ 0 or price ≤ 0.90× peak, at the latest s+10) is the leading
    shadow candidate, measured +0.0055 ± 0.0015 (first half) and +0.0044 ± 0.0014 (second half) over the flip on hot
    buys, +0.004 to +0.011 over hold5, with our own impact priced. Adoption: paired flow-minus-flip ≥ +2 coin-clustered
    SE on ≥ 2,000 shadow triggers, positive in both halves of the shadow period, then it becomes the class's exit in
    FINAL_MATH_ENGINE.json. Chunked exits and unconditional longer holds are not candidates (measured worse).**
    Reason: the candidate was chosen after the user's question, so it does not adopt on the recording alone; it is the
    one dynamic exit the data supports.
38. **2026-09-17 (Phase 1) — The program ships with three instructions (`guard`, `sell_keep`, `sell_keep_amm`), the buy as a
    top-level pump instruction, and one guard beyond SPEC_CORE's first cut: `sell_keep_amm` also verifies the WSOL payout
    account (index 6) is ours (final review, item 1; +75 CU).** Measured limits for the bot: BUY 105,000 CU, curve SELL 81,000,
    migrated SELL 127,000; `min_tokens_out ≥ 1` on every buy (pump 6020 otherwise). Reason: every check is either free or
    cheaper than one wrong sale, and a redeploy later costs the cold-key ceremony.
39. **2026-09-19 — Sides to fix at the START of Phase 2, kept here so they are not lost (user's instruction):** (1) the
    Helius plan — shadow runs on the existing Enhanced WebSocket; pre-confirmation + LaserStream (Professional) are needed to
    measure the hit rate and for the landing test; (2) order the Frankfurt box early so shadow's second half runs there;
    (3) the scorer's v1 parsing + consistency gate before any list is fed to the bot; (4) dump the four missing fixtures
    (cashback coin, real inverted pool, USDC-quoted pool, <300-byte pool); (5) the bot's error classifier is built from the
    measured (template, index, code) table in SPEC_CORE §6/§8, never from codes alone; (6) sizing vs spend gates — early
    gates lose small amounts by design; (7) write the Phase-2 exit criterion before shadow runs (replay-clean transactions,
    measured pre-confirmation hit rate, paired exit arms with adoption margins); (8) the program keypair is generated
    deliberately at deploy time, not the build artifact; (9) terminal-layout drift and GMGN coverage (see 40).
40. **2026-09-19 — Terminal instruction layouts are a two-tier dependency, by design (CLAUDE.md §3.3).** Tier 1 needs no
    layout: a top-level instruction whose account list holds the pump.fun program, a bonding curve and a listed wallet as
    signer is a pump trade by that wallet on that coin, whatever router it went through — a changed discriminator or byte
    order cannot break it. Tier 2 (side and size from the verified layouts of Axiom, Padre, pump mobile, the IDLs) can go
    stale mid-flight; when it fails the bot falls back to tier 1 + the LaserStream trade event one slot later, or enters at
    a conservative default size, and alarms when the unknown-layout share rises above the recorded "other" share. GMGN's
    two program ids are known and labelled in the scorer (`GMgnVFR8…`, `GMGNreQc…`) but its layout is not decoded; it
    carried 1.8% of the follow list's pump.fun trades in the recording (Axiom 69%, Padre 16%, Jupiter 4.4%). Decode it in
    Phase 2 only if its share on the live list justifies it; until then GMGN trades are tier-1 triggers.
41. **2026-09-19 — Detector policy corrected (supersedes the fallbacks in 40 and CLAUDE.md §3.3 item 1):** a trigger whose
    terminal layout cannot be decoded is DISCARDED, never entered late and never entered at a default size — the one-slot-late
    fill is the end-of-slot fill, −0.4% on hot buys. The LaserStream trade event one slot later is used only to attribute the
    discard to its terminal; discards per terminal per hour above the recorded baseline = the layout changed → alarm and
    redecode, that terminal untraded meanwhile. Unlabelled routers (0.3–0.9% of hot buys each, 35–65 coins, one negative)
    are not acted on. Decode GMGN before Phase 2 (3.3% of hot buys, +11.5%); not Jupiter (0.5%, an aggregator). Measured on
    hot buys, coin age ≥ 1 (session 4): Axiom 59.7% +10.9%, direct 15.3% +4.5%, Padre 11.9% +16.2%, GMGN 3.3% +11.5%,
    pump mobile 2.4% +13.1%.
42. **2026-09-19 — GMGN decoded (`research/docs/verified/gmgn_verified.json`).** The scorer's one `gmgn` label covers two
    products: `GMgnVFR8…` (crate `gmgn-pump-fun`, a thin pump.fun curve proxy, SOL only) carries 93.8% of the follow list's
    gmgn pump-curve trades (272/290); `GMGNreQc…` (`gmgn-solana-dex-swap`) is a multi-venue aggregator, 65.6% of whose traffic
    never touches pump.fun. Tier-2 rule for GMgnVFR8: 24 data bytes, 18 accounts in pump's own IDL order (mint 2, curve 3,
    user ATA 5, user 6 = fee payer, 707/707); buy disc `66063d1201daebea` with u64@8 = SOL in fee-inclusive (max_sol_cost =
    @8+1, 513/513), u64@16 = min tokens out; sell disc `33e685a4017f83ad` with u64@8 = exact token amount (194/194) and @16 =
    min SOL out. TRAP: the buy discriminator equals pump.fun's own but the argument meaning is reversed — route by program id
    first. Layout-free in pre-confirmation frames: 721/722 use no lookup tables. Failure rate 2.0%; no multicast; emits v1.
    GMGNreQc swap is NOT decoded for size (u64@8 is not even an upper bound on buys) → its triggers are discarded and counted.
    Scorer fixes for Phase 2: split the two ids in `route.rs`; add a `preconf.rs` row for GMgnVFR8 (none exists; the existing
    GMGNreQc row's `DeclaredSellAt(8)` is a sell-side upper bound only).
43. **2026-09-19 (Phase 2, W-B) — Template-bug codes at our sell instruction stop the position, never re-route it.** Our codes
    201/202/203/204/213/221/222 (and 224/225/226 on the AMM) landing at `sell_keep`/`sell_keep_amm` mean the transaction we built is
    wrong; the program-free fallback carries the same account list, so it cannot succeed and only pays a fee per attempt.
    The bot therefore moves the position to `Paused{TemplateBug}` with alarm 4 and sends nothing more until the operator repairs the
    template (the position stays in the book and in the orphan sweep). `program/SPEC_CORE.md` §8 already said so; `program/SPEC.md`
    §5.2 (older) routed them to the fallback — superseded. The fallback remains for non-inclusion and for a non-`Custom` error at our
    index (CU limit, `ProgramFailedToComplete`), where a program-free twin genuinely avoids the failure. Also from W-B step 1a
    (measured on the real binaries): a cashback coin's sell floor is compared net of the cashback bps as well (bot/SPEC.md §6.2);
    AMM `6053` is `BuybackFeeRecipientNotAuthorized`, dust only when the remainder ≤ 1,000 base units; `pool_v2` is consumed only
    when `Pool.coin_creator` is set (every canonical graduated pool).
44. **2026-09-19 (Phase 2, W-B step 2) — On the Enhanced WebSocket the shadow bot subscribes to the pump.fun program only.**
    Measured on the 10-minute recording (`bot/out/rec10_20260919T084649Z`): pump.fun + PumpSwap at processed = 341 frames/s,
    3.99 MB/s, **47,875 credits per 10 minutes (≈ 6.9M/day)** — PumpSwap carries ~5× pump.fun's transactions on this feed and the
    feed is billed per 0.1 MB; the scorer's pump.fun-only feed cost ~37k/h. Nothing the shadow measures needs PumpSwap on the
    trigger feed (the acting classes are curve trades at coin age 0–300 slots; a migrated paper position reads its pool by RPC on
    demand, 1 credit, and is otherwise marked unpriced). The program list becomes a config key (`streams.ws.programs`, default
    pump.fun). The design's "one LaserStream subscription to both programs" stands for the Professional plan, where LaserStream is
    billed by data tier, not per message. The 24-hour shadow run on this feed is therefore ≈ 0.9–1.1M credits, not ≈ 7M.
45. **2026-09-19 (Phase 2, W-B step 2) — The verified terminal layouts went stale in two weeks; the two-tier design held, and
    Padre is now untraded until it is re-decoded.** Measured on the 10-minute live recording (`bot/out/rec10_20260919T084649Z`,
    204,640 frames): **Axiom renumbered its hop ids** since the 2026-09-05 verification (curve buy `21`→`2c`, curve sell `1a`→`2b`,
    AMM `1f 00`→`2a 00`; byte layout and curve account positions unchanged, the AMM block moved from index 9 to 10, the account
    list from 44/45 to 43, every envelope v1). The new ids were re-derived and checked against the recording's own TradeEvents —
    83 buys where declared SOL in − (sol + fee + creator fee) ∈ {0, −1}, 491 of 491 sells where the declared bound ≥ the event's
    token amount — and added as provisional routes, so Axiom (59.7% of hot buys) keeps trading. **Padre now routes through a
    `Route` instruction (`e517cb97…`, 60/86 data bytes, accounts in a lookup table)**, never the verified `a0bb`/`9ae7` forms:
    67 of 67 Padre transactions by listed wallets in the window. Per decision 41 its triggers are **discarded and counted**
    (11.9% of hot buys at +16.2% — the cost of the outage is real and measured, not hidden). Consequences adopted: the discard
    counter per terminal is the alarm that caught this in ten minutes; re-decoding Padre's `Route` (it needs the lookup tables
    resolved, so an ALT cache) is a Phase-2 task ahead of the 24-hour run; every "verified" layout carries its verification date
    and is re-checked against live TradeEvents before a shadow run, never trusted by age.
46. **2026-09-19 (Phase 2) — Address lookup tables: a cache is SAFE and is now required; tier 1 is layout-free but not
    resolution-free (corrects decision 40).** Evidence: `bot/facts/lookup_tables.md`, measured on the 10-minute recording
    (204,640 frames) plus the runtime docs. (a) **The decisive property**: an ALT's address list is append-only — no
    instruction overwrites or removes an index, and a closed table's address can never be re-created — so a cached
    `(table, index) → address` pair can go MISSING, never WRONG. A local cache is therefore safe **provided a miss discards
    instead of guessing**. (b) **Exposure is a v0 phenomenon**: 68,687 of 204,640 frames (33.6%) carry a table and **all of
    them are v0** — 0 of 18,970 v1 and 0 of 59,459 legacy. Axiom's move to v1 removed its exposure without any work by us.
    (c) **What it costs today**: 78 of 82 discards are "venue-blind" — in 74 of 81 cases the pump.fun/PumpSwap program our
    tier-1 rule looks for is reachable only through the table, so the trade is not even recognised as a pump trade. That is
    67 lost buy triggers per 600 s (402/hour), 37.6% of the buy-side events in the window, and about 22.8% of the
    share-weighted hot-buy edge (Padre + pump mobile). (d) **Therefore decision 45's Padre re-decode is not sufficient on
    its own**: with the venue program in the table, tier 1 cannot fire at all — the cache is a prerequisite, not a
    substitute. (e) **The safety rule that makes the cache un-dangerous**: resolve **infrastructure addresses only**;
    discard, with its own counter, whenever a real-SOL buy's **mint** or **curve/pool** index is ALT-resolved. It costs
    nothing today (0 of the 83 addresses ever ALT-loaded in the window was a coin mint; Padre keeps the mint in the static
    keys 67 of 67) and it means a cached resolution can never name the wrong coin. (f) **Cost of the fix**: a
    `HashMap<Pubkey, Vec<Pubkey>>` below both tiers in `envelope.rs`; one hash lookup on the hot path, never a network call;
    ten tables cover every listed-wallet frame in the window; a 30 s refresh by `getMultipleAccounts` is 2,880 credits/day
    (0.3% of the shadow budget) and ≤ 528 KB of memory. Two counters: `alt_unknown_table` (benign, self-healing) and
    `alt_index_oob` (the table was extended); thresholds set from the 24-hour run, not now. (g) **Our own transactions never
    use an ALT**: every template fits the 1,232-byte cap, v1 gives 4,096 bytes if one ever outgrows it, and an ALT adds a
    flat 8,248 bytes to the loaded-accounts data size we must budget in v1. The ALT question is a decoding problem for us,
    never a landing-cost one. Work owed before the 24-hour shadow run: the cache, the refusal rule and its counters, then
    Padre's `Route` layout (whether its 60/86-byte payload yields side and size is still open).
    **46 (refinement, same day)** — only the **pre-confirmation** lane is ALT-blind. The Enhanced WebSocket and LaserStream
    both hand us the resolution in `meta.loadedAddresses` / `loaded_*_addresses`, which the scorer already uses
    (`scorer/src/decode.rs:1196-1220`). Three consequences. (i) **Padre's `Route` layout can be decoded now**, from the
    recording's own metadata, without waiting for the cache — the cache is needed to ACT on Padre live, not to study it.
    (ii) The bot must keep resolving from the cache alone, never from the metadata, or shadow would overstate what the live
    pre-confirmation lane can see; the metadata is used **only** as ground truth. (iii) That gives a free, exact
    measurement the 24-hour run should report: cache hit rate per terminal against `meta.loadedAddresses`, i.e. precisely
    which triggers a live bot would have missed. Also recorded from the runtime sources: a **frozen** table (authority
    `None`) can never be extended, deactivated or closed — a permanently immutable, ideal cache entry; and addresses
    appended in slot X are not usable until X+1, so a cache read can only ever be one slot AHEAD of the runtime, never
    behind-and-wrong.
47. **2026-09-19 (Phase 2) — Padre's `Route` is decoded, verified out of sample, and may be traded ONLY behind intent
    dedup. Two corrections to decisions 45 and 46 follow.** Sheet: `bot/facts/padre_route.md`; independent second
    derivation `bot/out/analysis/padre_route_independent.md`; script `bot/scripts/analysis/padre_size_rule.py`.
    **The rule** (`e517cb977ae3ad2a` = `sha256("global:route")`): the payload is a leg grammar —
    `disc | u32 n_pre | pre-block | u32 n_legs | legs of (venue u8, op u8, has_amount u8, u64 amount if has_amount) |
    u64 quoted_out at len-13 | 5 trailing bytes` — which parses 358 of 358 with exactly one candidate offset per row.
    **Side** is the pump leg's op byte: `0x18` buy (209/209), `0x17` sell (142/142); venue `0x05` = the pump curve.
    **Size**: buy = the `u64` at offset 14 (60-byte form), **fee-inclusive lamports and EXACT** — it equals the executed
    `quote_amount + fee + creator_fee` on 177/177; sell = the `u64` at offset 30, **exact tokens**, 121/121. Out of
    sample on a fresh, non-overlapping RPC window (780 transactions fetched, 365 testable, 801 credits): **side 365/365,
    size 365/365 exact, zero bound-only, zero violations.** Two independent derivations (an agent's and the
    orchestrator's) agree on every offset.
    **Correction to decision 46**: its corollary "re-decoding Padre's `Route` alone recovers nothing, the ALT cache is a
    prerequisite" is **WRONG for the two forms that matter**. The mint, the bonding curve and the user are all in the
    STATIC keys (the curve confirmed by deriving `PDA(["bonding-curve", mint])` and finding it at the curve index,
    298/298); only the pump program itself is ALT-loaded, and the leg's venue byte names the venue without it. So a
    decoded `Route` is a complete trigger with **no ALT resolution**, and `lookup_tables.md` §6 item 7 (is the curve in
    the table?) is closed: it is static. The ALT cache remains worth building for pump mobile and for the general case,
    but it is no longer on Padre's critical path.
    **Correction to decision 45's damage estimate**: of the 67 discarded listed-wallet Padre transactions in the
    10-minute window, only **40 are SOL-denominated pump.fun trades** (35 buys, 5 sells) — the rest are quoted in the
    PUMP token or `CARDS…` and must be discarded whatever we decode — and the 67 come from **3 wallets**, with all 35
    listed buys being the same 0.005 SOL clip from one of them. "402 lost buys/hour" and "23% of the hot-buy edge" are
    therefore NOT what that window shows; decision 41's five-day share (11.9% at +16.2%) stands as the reason to decode
    Padre, but this window is not evidence of recovering it. **Do not size on it.**
    **The condition of shipping — intent dedup, from the refuters**: Padre multicasts. Measured, 91 SOL-form `Route`
    copies over 187 slots collapse to **36 intents** by `(fee payer, u16 nonce at ValidateNonce data[8..10])` — fan-out
    3 on 22 of them — and 59.6% of Padre signatures fail (1,191 of 2,000). On a pre-confirmation feed the bot meets each
    intent 2–3 times, so **without dedup before sizing our position would be about 2.5× the wallet's**, which is exactly
    the error the study's edge is not measured at. Dedup by that key is mandatory before any Padre trigger sizes a trade.
    Related: **4 of 36 intents (11%) landed no copy at all** — a pre-confirmation trigger for a trade that never
    happened; our on-chain `guard` (`tracked_min = 1`) is what refuses those, which is the case it was built for.
    **Still open** (each a discard, never a guess): whether the buy amount can ever be a CEILING rather than exact — it
    was exact on 177/177 but every one of those buys was fully absorbed, and pump's own legacy `buy` declares a
    `max_sol_cost` above the executed gross on 23.9% of rows, so an exact-out op almost certainly exists and simply did
    not occur; unmapped venue/op pairs (`0x00:0x07`, `0x01:0x10`, and ops `0x12`/`0x14`); the multi-leg forms
    (63/64/71/73/77/86 bytes), whose pump leg carries no amount; and a length-71 form seen only in the out-of-sample
    window. Every one of them is discarded and counted — recall lost, never a wrong size.

48. **2026-09-19 (Phase 2, W-B step 3) — The whole decision path is fed by the subscription the run already pays
    for; the only RPC in a shadow run is four credits at start-up.** The decision engine needs, per trigger: the
    coin's `create_slot` (for the age gate), its reserves before the trigger's own buy, its creator, its mayhem /
    cashback flags and its live fee basis points. Every one of those is in the pump.fun events the Enhanced
    WebSocket already delivers — `CreateEvent` seeds the mint (and is the **only** source of `create_slot`, so a coin
    whose creation we did not see is `AgeUnknown` and is never bought, exactly as the study dropped unknown-age rows),
    every `TradeEvent` updates the reserves and the tier, `CompleteEvent` completes it. So `book::CurveCache` is built
    from the feed, bounded at 50,000 mints with counted evictions, and **no per-trigger RPC read exists**. The four
    reads a run does make are once, at start-up, and are RECORDED as kind-5 records so a replay of the frames is
    self-contained: pump `Global` (the fee recipients and the lane-C initial reserves), the rent sysvar (the seeded
    account's rent-exempt minimum — never a constant, SPEC §6.1), pump `FeeConfig` (the tier a lane-C seed reads at the
    coin's market cap — never a constant), and `getBalance` on the throw-away key (SPEC §6.5: non-zero raises alarm 4
    and is **not** fatal). Consequence for the credit budget: a shadow hour costs what the subscription costs
    (~24,000 credits/h measured pump-only) plus four credits, not one credit per trigger.
    Two `SkipReason`s were added beyond SPEC §2's list because conflating them would misreport the §11 join:
    `CurveUnknown` ("the cache has no entry for this mint" — distinct from `AgeUnknown`, "the entry has no create
    slot") and `ListStale` (the `list.max_age_s` fail-closed stop of §9.6, which would otherwise have been reported
    as `EngineKeysMissing`).
49. **2026-09-19 (Phase 2) — The discard rule (41) is reaffirmed against a default-size fallback, for a reason we did
    not have in September; and the alarm gains an automatic decode kit.** The user asked whether a per-class default
    size could keep a terminal trading while its decoding is repaired, and whether that means entering one slot late.
    **It does, and worse.** Measured (`results/18_wallet_luck/gated_hot_by_fill.json`, 7,965 hot buys of gated wallets,
    2,001 coins, 1 SOL, net of fees and study tips): directly behind the wallet **+0.1586 ± 0.0038** (win 0.84), at the
    engine's fill **+0.1367 ± 0.0035** (0.80), one other buyer ahead **+0.0826 ± 0.0031** (0.67), **end of the trigger's
    slot −0.0037 ± 0.0017 (win 0.30)** — and that last row is still INSIDE the trigger's slot. An undecodable trigger
    lands later than that, because **what is missing is the side, not the size**: tier 1 identifies a pump trade by a
    listed wallet on a coin but cannot tell a buy from a sell, and side without the layout only arrives with the trade
    event after the slot closes. A default-size entry would therefore buy blind into the wallet's exit about half the
    time, at a fill whose measured edge is already negative before landing costs. Two further reasons: the edge is
    measured at the tracked wallet's OWN size and their size is part of the signal (copy rate 1.8% on 0.5–1 SOL buys,
    20% on 3–5 SOL — design doc §9); and **terminals multicast** (decision 47: Padre sends 2–3 copies per intent), while
    the dedup key sits in an instruction the broken layout hides — so a default-size entry on a dark terminal could fire
    three times. **Adopted instead, both halves of the user's idea:** (a) when a terminal's discard rate crosses its
    baseline the bot writes a **decode kit** automatically — the undecodable transactions' signatures and raw bytes,
    their resolved account lists, and the matching `TradeEvent`s the backbone delivers one slot later — which is exactly
    the input a re-decode needs and is what had to be assembled by hand for Padre and Axiom today; (b) the default-size
    late entry runs as a **paper arm** on precisely the discarded triggers, valued net of landing costs, so it is
    adopted or dropped by numbers rather than by argument. Neither moves money.
50. **2026-09-19 (Phase 2) — Axiom never changed its format; what changed is WHAT it routes. The derived rule was
    partly refuted and is NOT implemented as written.** Sheet: `bot/facts/axiom_v3.md`. (a) **No drift.** The envelope is
    unchanged on 1,058 of 1,058 well-formed instructions: `0x00 | u64 p1@1 | u64 p2@9 | u8 is_sell@17 | u8 n@18 |
    route[n]@19 | 2 config bytes`, `len == 21+n`. My BUILD_LOG reading ("amount, min-out, hop ids at the tail") was
    wrong — the bytes I saw were `data[1..]` with the leading `0x00` dropped, and the "tail hops" were the route slice
    at offset 19. Side is `data[17]`, unchanged, agreeing with the executed trade on 692/692, 45/45 and 47/47 in three
    windows; `scorer/src/preconf.rs` `SideRule::AxiomByte` needs no change. (b) **What actually changed**: Axiom began
    routing pump.fun's **non-SOL-quoted** curves through two new hop ids, `2d` (sell) and `2e` (buy), whose pump account
    block is 30/31 wide instead of 14. `TradeEvent.sol_amount == 0` on 487/487 and the quote mint is never WSOL
    (0 of 544). **None is a tradable trigger**; they are correctly discarded, and decision 41's Axiom edge share, measured
    on SOL-quoted curve trades, is untouched. The value of decoding them is naming: ~94% of Axiom's `unknown` discards
    become `non_sol_quote` rows, so the drift alarm watches a ~6% residual instead of a 53% baseline. (c) **What the
    refuters broke, and why nothing ships as derived**: a SOL-quoted curve BUY exists whose pump hop is **not**
    `route[0]`, where `p1` over-states the pump leg by **8.85×** (the "publish a size only at route[0]" guard is therefore
    load-bearing, not cosmetic); `p1 > token_amount` on sells is **not** a rounding clamp but **percentage sells**,
    over-stating by 33–300% (2 of 362 on `2b`, 15 of 96 on `2d`) — which matters for the protect rule, since a lead's
    sell read 3× too large would fire a spurious exit; the anchor `ta[5] == PUMP` is **false** on the new block (the
    lowest PUMP index is 15/27/34/35/37/39 on gap-31 instructions), and the old-block trader rule `ta[14]` returned the
    **Axiom program itself** on a counterexample; hop `1a` is **live** (3 of 550) against a claim of "never observed";
    and a curve trade exists with **no allow-listed hop id at all**, so `len != 21+n` is not a safe discard. (d) **The
    safe subset, for whoever implements it**: keep the existing `2c`/`2b` SOL-quoted decoding; anchor on the LOWEST
    index of the pump program and verify the coin by `PDA(["bonding-curve", mint])` — never on a fixed `ta[5]`/`ta[14]`,
    because a wrong offset there yields a real but wrong pubkey and only the PDA comparison fails safe; publish a size
    only when the pump hop is `route[0]`; classify `2d`/`2e` as `non_sol_quote` rather than `unknown`. (e) **Alarm
    calibration [measured]**: the new block was 22% of Axiom's pump-curve instructions in one window and **70%** an hour
    later. A discard-RATE alarm calibrated on a morning baseline will cry wolf; calibrate on the named `non_sol_quote`
    counter and on `unknown` alone. (f) Axiom multicasts too: the measured buy inflation of **1.018×** is a floor, since
    RPC cannot see copies that never landed — only the pre-confirmation feed can measure it (shadow, Phase 3).
51. **2026-09-19 (Phase 2) — stonk.fun / Raydium LaunchLab: the target trades it heavily, the study never measured it,
    no alarm exists, and the venue is structurally hostile to our size. It stays out, and the reason is now written
    down.** Sheet: `bot/facts/other_venues.md`. (a) **What it is**: stonk.fun is not a program but two `PlatformConfig`
    PDAs inside Raydium LaunchLab `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj` (29,336 pools); LaunchLab traffic is
    **99.2% stonk.fun** (262 of 264 trade instructions in a 48 h census). (b) **Correction to our own dossier**: what
    `CLAUDE.md` §4, `docs/TARGET_WALLET.md` and `research/docs/target_live/CENSUS_RESULT.md` call **"Meteora" is this
    venue** — the constant is literally named `METEORA` in `decode_v3.py:67` while holding the LaunchLab program id. Our
    files therefore read his stonk.fun lane as an exotic tail. CLAUDE.md §4 is corrected; the research files are left as
    they are (read-only evidence) with the correction recorded here. (c) **He trades it heavily**: **12.9% of all 46,985
    transactions** he sent in 75 h (6,055 attempts, 2,804 landed), and his LaunchLab buys are lane 16 — his
    **wallet-copy** lane, not a creation lane. (d) **The study never measured an edge there, ours or his**: the scope
    line `results/00_data_layer/build_rows.py:91` admits only `venue == "pump_curve"` and SOL-quoted, so all **223,871**
    recorded LaunchLab rows were excluded from every figure; `PRE_REGISTRATION.md:231-235` states the rule "was never
    measured on LaunchLab"; `FINAL_MATH_ENGINE` names it zero times; and his own LaunchLab positions were never
    reconstructed (`by_entry_venue` = pump_curve 2,688, pump_amm 124, **LaunchLab 0**) because the decoder carries no
    mint on those rows. **So there is no edge figure, and the honest answer is "unmeasured", not "zero".** (e) **No
    alarm exists and volume is not the blocker**: the only mention of LaunchLab in `bot/src/` exists to filter it out;
    `bot/SPEC.md` names it zero times; every alarm in the spec is operational drift, not venue adoption. Had a volume
    trigger existed it would already have fired — **22.9% of our own follow list's wallet triggers (7,883 of 34,548 in
    five days) are on this venue**, and it is 16.3% of all recorded rows. (f) **Why it stays out, on economics rather
    than dogma**: 97.3% of its trades are non-SOL-quoted, so acting needs standing quote inventory in 182 assets (the
    target holds ~140 SOL across 11, bought by his treasury in one 53-minute window and never converted at trade time);
    82.7% of base mints are Token-2022 carrying a **100 or 300 bps transfer fee on every transfer in both directions**
    (0/200/600 bps round trip) on top of 250 bps of quote fees; and **the median bonded pool absorbs only 1.13 SOL at 5%
    slippage**, while our own costing (decision from `results/19`) says only entries of **≥ 3 SOL** clear the target's
    bar at his average landing cost. A venue whose median pool cannot absorb our minimum viable size is not a
    near-term expansion whatever its volume. (g) **What would change this**: re-decode his LaunchLab rows to recover
    `mint`, `size` and `quote_mint` (the decoder populates none of them today), reconstruct his positions on that lane,
    and measure whether it earns or subsidises his +8.1%. That is a study task, not a bot task, and it is the only
    honest route to an edge figure.
52. **2026-09-19 (Phase 2) — Holder-reward launches: the refusal is an unverified derivation, not an edge judgement; and
    the reason lane C would die on the production feed is a PARSING GAP, not missing information.** Sheet:
    `bot/facts/trigger_funnel.md`. (a) **Why they are refused**: on a holder-reward coin the curve's creator becomes
    `PDA(PUMP, ["holder-rewards", mint])`, so an unknown flag derives the wrong `creator_vault`
    (`bot/src/decide.rs:347-352`; `program/SPEC.md:598`, "refused in Phase 2 until T-B9h pins it"). Nothing anywhere
    claims these coins lose money. Mechanically the flag only changes **who receives the 30 bps creator fee** — a
    fee-routing variant, not a different market. **The on-chain program needs nothing**: it derives no PDAs and passes
    `creator_vault` through verbatim. (b) **The bot already trades them on lane W**, safely and by construction: the
    creator is refreshed from every `TradeEvent`, which carries the on-chain curve creator, so only a coin known solely
    from its `CreateEvent` can carry the wrong value — which is exactly the lane-C case the gate refuses. (c) **The
    study never measured them, and the exclusion was a RECORDER BUG, not economics**: `build_rows.py:91` admits only
    `hr is False`, dropping **197,977 of 792,264** pump.fun SOL rows (25%) because the scorer mis-attributed the launch.
    The scorer was fixed on 2026-09-12 and v5 rows carry `is_holder_reward` and `creator_raw`, so **an exploratory edge
    estimate on ~197k archived rows is runnable today** — the cheap way to learn whether these are worth trading before
    any template work. (d) **CORRECTION to the funnel agent's conclusion** [verified by me against the sources]: it
    reported that the flag "has no pre-confirmation source", and therefore that all 53 lane-C launches die on the
    production entry lane. The cause is wrong. `program/SPEC.md:1033` lists the `create_v2` argument order — the three
    Borsh strings, `creator`, `is_mayhem_mode`, **`is_holder_reward`** — so the flag is IN the instruction data that a
    pre-confirmation frame carries in full. `bot/src/detector/tier2.rs:471` simply **hard-codes `is_holder_reward: None`**
    while parsing `is_mayhem` from the same argument list. It is a few lines of parsing, not an information gap. (Its
    companion finding stands and explains why the shortcut fails: deriving the PDA and matching it to the `creator`
    ARGUMENT matches 0 of 53, because the argument is the launcher while the stored curve creator is the PDA — the flag
    must be read, not inferred.) (e) **Order of work**: parse the flag (small); run the exploratory study arm on the
    recoverable rows (decides whether to act at all); then T-B9h to pin `creator_vault = PDA(["creator-vault",
    PDA(["holder-rewards", mint])])`; and settle whether the 30 bps holder-rewards fee is ADDITIVE to the creator fee —
    `bot/src/wire/quote.rs` has no holder-rewards term today, so if it is additive our `min_tokens_out` is ~30 bps
    optimistic on the lane-W holder-reward buys the bot **already makes**.
53. **2026-09-19 (Phase 2, user's instruction) — node1 is adopted as a SUBMISSION RELAY (not a stream), and every tip
    constant is re-verified at wiring time because ours are stale.** (a) **Scope**: decision on `docs/STREAMS_AND_LATENCY.md`
    / CLAUDE.md §3.2 rejected node1's *Tx Stream* (data in). This is the opposite direction — node1 as a *relay* for
    transactions out, which is how the target used it most: **1,431 copies, 36% landed, the largest single relay by count**
    (`docs/PROGRAM_AND_BOT_DESIGN.md` §9), where he bids with the priority fee and pays a flat tip. Frankfurt endpoint
    `https://fra.node1.me` [doc: node1.me/docs.html, fetched 2026-09-19]; an API key is required; tiers 5/20/50 TPS.
    (b) **Tip accounts — the published list is INCOMPLETE, verified on chain**: the docs publish six
    (`node1PqAa…`, `node1Uzz…`, `node1Qm1…`, `node1PUber…`, `node1AyMb…`, `node1YtWC…`) and **none of them appears in the
    target's 75 h of transactions**; he used four others (`node1CVxt…` 7,663 transfers, `node1L7Xat…` 6,126,
    `node1EoLoj…` 5,920, `node1VwH1…` 5,860). **All ten were receiving transfers within the same minute** when checked
    on 2026-09-19 (slots ~448,432,5xx), so node1 runs at least ten and documents six. Use the published six (they are what
    the operator sanctions) and keep the other four as a recorded observation, never as a hard-coded destination.
    (c) **THE TIP CONSTANTS IN OUR ENGINE ARE STALE** — the finding that matters. `landing.tips_lamports` carries
    **1,100,000 buy / 1,000,000 sell**, taken from his 13–16 September transactions (1,000,000 on 23,420 of his node1
    transfers). node1's docs today state a minimum of **0.002 SOL = 2,000,000 lamports**, i.e. **double** what we would
    send. Transfers below that do still land (0.0005 SOL observed arriving at `node1PqAa…` on 2026-09-19), so the floor is
    not enforced at the account — which is the trap: **a tip under the service's threshold buys the transfer, not the
    acceleration.** Paying 0.001 where 0.002 is required is paying for nothing. (d) **Standing rule [design]**: relay tip
    minimums and tip-account lists are **provider state, not study results** — they are re-read from each provider's live
    documentation and cross-checked on chain **at the time the relay is wired**, and they live in
    `FINAL_MATH_ENGINE.json` `landing` and the bot config, never in code, so a change needs no rebuild. The same
    re-verification is owed for Jito and Helius Sender before the landing test. Our September figures are evidence of what
    he paid, not of what works today.

54. **2026-09-20 (Phase 2, W-D) — The scorer's v1 blindness is closed, and the two GMGN ids are two labels.**
    (a) **`maxSupportedTransactionVersion: 1`** on both `transactionSubscribe` requests (`scorer/src/ws.rs`), with the
    v1 envelope parsed by the scorer's own hand parser (`decode.rs`: `0x81` first, then header, config mask, blockhash,
    fixed-width counts, inline addresses, config values, one run of instruction headers, one run of payloads, signatures
    at the tail). The layout was checked field by field against `solana-message 4.4.1 versions/v1/{config,message}.rs`,
    not only against the doc table; unknown mask bits and a half-set priority-fee bit pair are refused, exactly as the
    runtime refuses them.
    (b) **An empty frame is now its own answer** (`Parsed::NoBody`, `Metrics::frames_no_body`, a warning on the first
    one, three counters on the status line: `envelopes v1 N (prefix fail N, NO BODY N)`). This is the declared
    regression test for the whole class: with (a) in place `NO BODY` must stay 0, and any value means the subscription
    fell back to v0 or a newer envelope arrived. The previous silence — `Ignored` plus a debug line — is what let the
    scorer go partially blind for its last recorded days with every decode counter reading zero.
    **Amended 2026-09-20 (W-D review, finding 1)**: "empty" is now decided on **both** halves of the `transaction`
    object, never on `meta` alone. As first written the variant was returned whenever `meta` was absent, and the body
    field was never looked at, so the counter could neither confirm that a body was missing nor tell the two faults
    apart — a frame with `meta` and no base64 body was counted by nothing at all (`count_prefix`'s `(None, _)` arm fell
    through) and lost its fee payer, its key list and its route in exactly the old silence. The status line now carries
    all four ways a frame can arrive unusable: `envelopes v1 N (prefix fail N, NO BODY N, no meta N, no tx N, no payer
    N)` — `NO BODY` = neither half, `no meta` = a body with no `meta` (`Parsed::MetaMissing`), `no tx` = `meta` with no
    body (`DecodeCounts::body_missing`), `no payer` = the engine's own `payer_unparsed`, which was accumulated and
    printed nowhere. All four must stay 0. The warnings repeat at 1, 2, 4, 8 … occurrences instead of firing once per
    process, so a fault that starts mid-run reaches the log rather than only a counter.
    (c) **`route.rs`**: `GMgnVFR8…` keeps bucket 8 `gmgn` (93.8% of what that bucket ever held), `GMGNreQc…` becomes
    bucket 12 `gmgn-swap`, **appended after "unknown"** so no recorded position moves, and `UNKNOWN_BUCKET` is a fixed
    11. The checkpoint row grew 12 → 13 wide; the reader takes a 12-wide row as the first twelve buckets (verified
    against the archived `state.json`: 2,517 of 2,517 sampled rows are 12 wide) and **refuses** a row wider than this
    build knows rather than truncating it.
    (d) **`preconf.rs` carries the pump.fun contract as well as the LaunchLab one**, split by a `Venue` on every row so
    that no rule is ever read for the venue it was not measured on. `GMgnVFR8` gets two rows (buy `66063d1201daebea`,
    sell `33e685a4017f83ad`), pump's IDL order at absolute positions (mint 2, curve 3), and an **exact** size from
    `u64 @8` on both sides. Decision 42's trap is handled by construction: routing is by program id first, so the same
    24 bytes under the pump.fun program id match no row at all and are refused. `GMGNreQc…` is in the table as
    explicitly undecoded on pump.fun and is refused by name.
    (e) **What the audit compares, declared before it runs** [design]: on a live GMGN-proxy trade the scorer re-reads the
    transaction from its bytes alone and compares **the side and the base mint**, both exactly, against the executed
    event (`gmgn_preconf_legs / refused / side_wrong / mint_wrong / no_message`, printed once the first such trade is
    seen). Those two are precisely what 42's rules claim, and either counter rising means the verified layout has moved
    and the bot's tier-2 decoder for this terminal would read a trade backwards. **The size is deliberately not
    compared**: a buy's `u64 @8` is fee-inclusive lamports and the event's `sol_amount` is not, so a comparison needs a
    rule that has not been declared — it stays [open] rather than being fitted after looking. Cost: one whole-message
    parse per GMGN-proxy frame (3.3% of hot buys), lazily, never on the rest of the pump hot path.
    (f) **Not done here, and deliberately**: the pump.fun study rows do **not** gain `preconf_*` columns. `RowAudit` is
    documented as the block a row of a venue *other* than the pump.fun SOL curve carries, and a pump SOL row's key set is
    exactly the 95/96 keys of schema version 5; adding keys to it would change the recorded schema under the study
    tooling. The measurement is taken as counters instead, which needs no schema change. Revisit only if a per-row audit
    is actually wanted, and then as a declared schema version.

54b. **2026-09-20 (Phase 2, W-D) — The consistency gate, the lower-bound tiers, and a demotion rule declared before
    it runs.** `scorer_changes.md` items 7–9. Every threshold below was declared in
    `research/docs/study_final/results/13_recommendations/RECOMMENDATIONS.md` C.1 and C.6 and in
    `FINAL_MATH_ENGINE.json` `list.consistency` **before** this code existed; none was re-tuned here
    (CLAUDE.md §7). The rejected `strict_list_design/DESIGN.md` spec is **not** implemented (CLAUDE.md §3.1).
    (a) **The consistency gate** [measured] is a new verdict `inconsistent` in `score.rs` `wallet_gate`, placed
    **behind** `crowd_rider` and **in front of** `leader / unseparated`: every deployed gate still decides first. It
    reads the same rows the `thin` gate counts (the ring's context-bearing triggers, `crowd_cell(o).is_some()`), at
    the **position-1 one-slot flip at 1 SOL** (`WalletOutcome::t1`) — the study's own column, never a reach or a
    best exit, which would be a policy chosen after the fact. Sorted by slot, split by **trigger** count at
    `(n + 1) / 2` so the first half takes the odd one; each half is averaged per coin and then over coins; consistent
    ⇔ both halves > 0 **and** at least 5 distinct coins. Held out: +0.0670 ± 0.0022 (1,443 wallets) against
    −0.0095 ± 0.0009 (3,314).
    (b) **Lane C gets the same gate** [measured]: a creator is `listed` only when both halves of its own launches pay,
    over at least 5 launches (`CreatorOutcome::t1[0]`). Held out +0.0617 ± 0.0048 (82) against −0.0164 ± 0.0014 (219).
    `--no-wallet-gates` turns this off with every other gate.
    (c) **The tiers** [measured, C.6] replace the `leader / leader_provisional / unseparated` follow-list groups, which
    said how a wallet passed rather than how deep its record is; the verdict itself is unchanged and still on every
    row's `gate.verdict`. `listed` = every gate passed **and** at least 10 coins **and** `edge − 2·SE > 0`;
    `probation` = every gate passed on fewer coins or without the bound; `act_now` = a listed or probation entry that
    is hot at this report round (class `hot | strict`), carried both as `tier = "act_now"` and as the separate
    `hot_now` flag so the durable tier stays readable in `group`. The SE is the **population** SD over per-coin means
    ÷ √coins, because that is what `results/18_wallet_luck/luck.py` computed; the `crowd_rider / leader` gate keeps
    its own 1.96 × sample SE, which is a different and separately confirmed test.
    **Amended 2026-09-20 (W-D review, finding 4)**: the `listed` rung is **lane W only**. Its two thresholds come from
    `results/18_wallet_luck`, whose loader keeps lane W rows (`luck.py:34`), and C.1 measured lane C for the consistency
    gate alone (+0.0617 ± 0.0048 on 82 creators). As first written `durable_tier` read the same ladder for both roles
    and emitted `listed` — and `demoted` — on creator rows from a rule nothing measured for creators. A creator that
    passes the gate now stops at `probation`; its `lower_bound` is still reported on the row for whoever measures lane C
    next. Nothing about the order changes: `Group::of` never put a creator on the wallet ladder, and `hot_now` is `None`
    for a creator, so no creator ever read `act_now` either.
    (d) **Ranking is by the lower bound, not the mean** [measured, C.6 :145-146]: `rank_key` for a gated wallet is
    `gate.cons.edge_lb2`. `gate.excess_lb` is still computed, still reported and still what the `crowd_rider / leader`
    gate decides on; it no longer sets the order. Creators keep `follow_score`. `--follow-top` stays 500.
    **Second clause, declared 2026-09-20 (W-D review, finding 2) — an entry the new bound was never measured on keeps
    the old key, and stays off the ladder.** A `registry.json` written before this gate carries a verdict and an
    `excess_lb` and **no `cons` block at all**: 1,399 of the archived file's wallet entries read `leader` or
    `unseparated`, 0 carry a consistency block. As first written, `rank_key` was `cons.edge_lb2.unwrap_or(f64::MIN)` and
    `Group::of` split on `lower_bound_clears()`, so every one of those entries ranked at minus infinity and dropped to
    `probation` (tier 2) — below every confirmed creator, then ordered by address — on the 2026-09-20 restart, silently
    re-cutting the top 500 the pre-confirmation subscription is built from. **Not measured is unknown, never failed**,
    the same convention `consistent: null` states on the row (55(f)): such an entry ranks by `gate.excess_lb`, exactly
    as it did before this ladder existed, and keeps the pre-ladder `stable / confirmed / provisional` groups until its
    first live round judges it. No threshold moves; this says only what an absent measurement means.
    (e) **Demotion — declared here, measured nowhere** [design proposal]. C.6 says in as many words that this rung is
    a proposal, so the rule is fixed in writing before it runs and labelled as a proposal in the code, in
    `FOLLOW_TIERS_DEF` and on the row: an entry whose stored tier is `listed` and whose new observation does not clear
    the listing rule becomes `demoted`, which ranks and filters **exactly** as `probation` and only carries the label;
    it leaves that state by clearing the listing rule again, which means passing every gate again first. The state is
    two defaulted fields on `RegistryEntry` (`tier`, `tier_since_slot`), so an older `registry.json` loads as `seen` at
    slot 0 and is re-tiered on its first live round. **Two deliberate deviations from `scorer_changes.md` §9**: the
    bound the demotion reads is the same unweighted per-coin bound the listing reads (§8 left the choice open; a
    second, recency-weighted statistic is measured nowhere and would be a new rule invented at implementation time),
    and there is **no two-round hysteresis** — the ring's own 50-outcome window already damps a single bad round, and
    a hysteresis constant would be a second unmeasured number. Revisit both after the first long run measures the
    churn; the follow-list fingerprint now includes the tier, so every move is visible.
    **Amended 2026-09-20 (W-D review, finding 3)**: "filters **exactly** as probation" now includes the `act_now` rung.
    As first written, `list_tier` mapped only `listed | probation` to `act_now`, so a demoted entry that was hot lost
    the one rung on this ladder that **was** measured (+0.137 ± 0.004 held out, the rung the bot sizes up on) because of
    a band measured nowhere — an unmeasured proposal silently overriding a measured result, which is exactly backwards.
    A demoted entry that is hot now reads `act_now`. The label is not lost: `counts.demoted` is taken from the stored
    durable tier, so such an entry counts in both, and the row carries `hot_now` and `group` beside `tier`.
    (f) **What the bot reads** [design]: every follow row gains `tier`, `consistent`, `lower_bound`, `hot_now`,
    `cons_coins`, `cons_triggers`, `cons_half1`, `cons_half2` — the first three names are exactly what
    `bot/src/list.rs` `FollowEntry` already reserves. `consistent` is `null`, never `false`, on an entry no live round
    has judged: the bot must read that as "unknown", which is what its `ClassUnmapped` skip already does.
55. **2026-09-20 — The target's own fill position measured ON THE COIN: he is the very next buyer behind the wallet he
    copies 86.5% of the time. Position 1 is demonstrably reachable, and his modest net edge is NOT a speed problem.**
    Prompted by the user correcting me: I had cited his block-index p50 of +362 (`ENTRY_LATENCY.md:39`) as evidence
    that "same slot" does not mean "immediately behind". That was the wrong measure — a block is overwhelmingly other
    coins' transactions — and it is why the existing `by_lane_and_same_slot_gap` buckets behave non-monotonically
    (+0.0411 / +0.0043 / +0.0509 net for 0-10 / 11-50 / 200+, `11_edge_by_position/RESULT.md:24-30`). **Measured**
    (`bot/scripts/analysis/target_fill_position.py`, `bot/out/analysis/target_fill_position.md`): using the recorder's
    own per-slot buy list (`after_buys0`) and the study's own fill-position definition verbatim
    (`study_v3.py:649-687`), on his landed copy-lane buys — **630 of 728 (86.5% ± 1.3pp CR1, 572 coins) had ZERO
    non-affiliated buyers between him and the trigger**; one between in 11.3%; two or more in 2.2%. The unambiguous
    single-trigger subset gives the same figure, and 6.7% of his fills land ahead of the lead's own side wallets —
    better than our `a₁` arm simulates. In the criterion's keys: **f₁ ≈ 0.865, f₂ ≈ 0.113, worse ≈ 0.022**.
    **Consequence for the landing test**: at that fill mix our own arms give **+12.2% per SOL** (hold5, 1 SOL, rung L0),
    against break-even 0%, the +8.1% benchmark, and his own measured copy-lane net of +3.2%
    (`11_edge_by_position/RESULT.md`). **So his shortfall is not speed.** He lands superbly and still nets 3.2%,
    which locates his gap in *who* he copies (176 ungated wallets) and *how* he exits (chunked ladders, measured worse
    than a flip) and his ~66.5 SOL/day of costs — precisely the three things our design already does differently.
    **Caveats, all recorded in the sheet**: it is HIS infrastructure (multicast over four relays, 57.6% of his
    transactions failing), only **58.7%** of his copies could be placed at all because his real follow list is larger
    than his transactions reveal, the multi-trigger slots make it an upper bound by construction (the deliberately
    absurd pessimistic bracket is 41.6%, which the unambiguous subset argues against), and it shows the position is
    reachable **by someone** — not that we can reach it, which remains exactly what the landing test must show.
    **Bug found in the study's own code, propagated here**: `08_target_entries_sizing/entries.py:45-50`'s
    inferred-tracked rule **enrols the target as one of his own tracked wallets**, because the recorder writes a lane-W
    trigger row for his own buy in 1,048 of his 1,241 copy slots; 323 buys were mis-classified before he was excluded.
    Anyone reusing that script inherits it. Not fixed here — `research/` is read-only evidence.
56. **2026-09-20 (user's design call) — The entry deadline is guarded in THREE layers, and the millisecond budget lives
    off-chain because the chain cannot express it.** The user's requirement: "we guard our fill within a 350 ms window
    of the trigger's buy, in milliseconds, not by slot numbers" — and slots are expected to fall to ~200 ms.
    **The criterion is right and the slot is a bad proxy for it**: if the trigger fills at the start of a slot,
    "same slot" grants us ~350 ms; if it fills at the end, ~5 ms. That variance is why the study's `p0/p1/p2/pL`
    buckets are a data artifact of the recorder's per-slot buy list, not an economic boundary (decision 55).
    **But an on-chain millisecond guard is impossible.** `Clock` carries five fields — slot, epoch,
    `epoch_start_timestamp`, `leader_schedule_epoch`, `unix_timestamp` (`program/facts/runtime_rules.md:291-330`) —
    and `unix_timestamp` is **per block at second granularity**, derived from validator votes. Nothing on chain knows
    the wall-clock instant the trigger landed, so no program can abort on "more than 350 ms have passed". Our guard
    reads `Clock::get()?.slot` and that is the only time primitive available to it (`program/src/guard.rs:47`).
    **Adopted design — guard the harm, not a proxy for it:**
    (a) **Off-chain millisecond budget, before sending** — the bot refuses to send when the trigger is older than
        `landing.max_trigger_age_ms`. Precise because the clock is local, and the one number we retune when slots
        shorten to 200 ms, with no redeploy. **This does not exist today**: the bot stamps `Trigger.recv_mono_ns`
        but nothing gates on it (`bot/src/decide.rs`; `list.max_age_s` guards only the follow-list snapshot). New work.
    (b) **`min_tokens_out` on chain — the real guard.** Time only matters because price moves; the token floor refuses
        the fill precisely when the price moved past our allowance, which is what "too late" means economically.
        Being 400 ms behind with nobody in between costs nothing and should fill; being 20 ms behind a 10 SOL buy
        should abort. A time guard is wrong in both cases; the price guard is right in both.
    (c) **The slot deadline demoted to a coarse anti-staleness backstop**, so a transaction stranded at a relay cannot
        land minutes later. Whether it is `trigger_slot` or `trigger_slot + 1` is what the next-slot fill measurement
        (`bot/out/analysis/next_slot_fill.md`) decides — a backstop setting, no longer the main control.
    **Free measurement owed from the RUNNING shadow**: the distribution of trigger age at decision time
    (`recv_mono_ns` → decision), which says what budget is achievable before one is chosen. Set the key from that
    distribution, never by assertion.

57. **2026-09-20 — The quiet trigger slot is a CLOCK effect, not disinterest — the user's reading is confirmed. But
    the finding is not directly executable, and the executable form of it is a NEW measurement.**
    *(Report: `bot/out/analysis/tail_landing.md` + `.json`; script `bot/scripts/analysis/tail_landing.py`.
    **Status: an independent refutation agent was still re-running the script when this was written — treat the
    numbers as provisional until the verification entry below is filled in.**)*
    **The question.** `next_slot_fill.md` found that on `S_pure` — the 10.1% of held-out triggers with nobody at all
    buying behind the tracked wallet inside his own slot — a first-in-the-next-slot fill is +0.0477 ± 0.0054 per SOL
    and statistically tied with a position-1 fill, while position 1 *on that subset* is worth only +0.0347 ± 0.0050
    against +0.1367 ± 0.0035 pooled. Two readings fit, with opposite deadlines: **adverse selection** (the triggers
    where a good position is free are the ones nobody wants — deadline stays at `trigger_slot`) or the user's
    **timing artifact** (a slot is a 350 ms clock; if the lead fills in its last milliseconds nobody can react
    *inside* it, so the race starts in S+1 — deadline relaxes to `trigger_slot + 1`).
    **The discriminator and the result.** Split by `txi_frac`, where in the slot's pump traffic the lead landed.
    The strong test compares `S_pure` rows against their own band-mates, so both groups are equally late by the only
    clock the archive has. In the tail band (`txi_frac ≥ 0.90`, 14.7% of triggers) `S_pure` rows draw **the same S+1
    flow that ordinary triggers draw inside their own slot — ratio 1.00**, and 88% of them see some S+1 buy against
    48% in the earliest band. The crowd is not absent; it is one slot late. Band-by-band, the next-slot fill goes
    −0.0203 → −0.0145 → −0.0097 → +0.0130 → **+0.0568 ± 0.0069** (t +8.2), replicated at +0.0523 ± 0.0074 on the
    mirror half. On `S_pure` ∩ tail band it is **+0.0828 ± 0.0083**. All three pre-declared pass conditions met.
    **ADOPTED: relax `deadline_slot` to `trigger_slot + 1`, keeping a tight `min_tokens_out` floor.** Rule D1 passed
    all three pre-declared conditions and was not re-tuned to reach them.
    **Why the pooled null does not block this — the argument that settles it.** `next_slot_fill.md`'s pooled
    −0.0008 ± 0.0022 asks what a next-slot fill is worth on a **random** trigger. That is the wrong population. *A
    relaxed deadline only ever fires when we could not make slot S* — and with roughly constant bot latency, whether
    we make slot S is decided by how much of the 350 ms remained when the trigger landed, which is exactly what
    `txi_frac` measures. **The relaxation self-selects into the tail band.** So the band figure, not the pooled one,
    is the relevant expectation, and `txi_frac`'s unknowability at send time stops being an objection: we never have
    to *identify* the band, because missing slot S already selects it for us.
    **Three conditions carried with the adoption, from the adversarial pass (report §4b).**
    (1) **It is worth +0.057 only if we are FIRST in S+1** — last in S+1 is **−0.0237 ± 0.0030**, and the crowd this
    decision just proved arrives in S+1 is exactly who we are racing. The multicast and the tip must be treated as
    buying the front of S+1, not as a formality. The probability of winning that race is a live quantity the archive
    cannot supply (`build_rows.py:125-129` keeps only aggregates for k ≥ 1); **the landing test settles it, not more
    analysis.**
    (2) **The price floor stays tight and remains the only executable selector.** It is what converts the bracket
    into a decision without predicting which end we are on: near the front the shortfall is inside the allowance and
    we fill; behind the crowd it is not and we abort for a fee. See decision 58.
    (3) **This adds HIT RATE, not edge per SOL — do not raise the expected edge in any engine document on it.**
    +0.057 is below the +8.1% bar, and it applies to triggers we would otherwise have missed entirely. In the tail
    band a fill merely *last inside his own slot* already pays +0.0541 ± 0.0065, within one SE of first-in-S+1, so
    the extension itself buys only the exit-anchor shift (+0.0027); the band is valuable because the curve barely
    moves after him there, not because S+1 is special.
    **And adverse selection is not eliminated, only outweighed.** At the *same* `txi_frac`, `S_pure` triggers are
    worth **0.0846 ± 0.0133 less at position 1** than their band-mates (t −6.3; replication −0.0896 ± 0.0145), and it
    survives inside the wallet. Both mechanisms are real; the user's is confirmed and is the larger one in the tail,
    but the original "adverse selection" reading is not refuted outright.
    **What IS executable, and it is the user's own 350 ms instinct arriving from the other direction.** The live
    proxy for `txi_frac` is **the trigger's arrival phase inside its own slot**, measured on our local clock
    (`recv_mono_ns` against the feed's slot boundary). A trigger that reaches us late in its 350 ms window is a
    trigger whose own slot is nearly spent — exactly the tail band. So decision 56(a)'s off-chain millisecond gate
    **inverts** for this case: late arrival is not a reason to abort, it is the one condition under which a
    next-slot fill is still worth +5.7% per SOL. **This resolves decision 56(c)**: the slot deadline is NOT tightened
    to `trigger_slot`. `landing.deadline_offset_slots` stays at its SPEC value of **8** (`program/SPEC.md:795`) as the
    coarse anti-staleness backstop it was demoted to, and `min_tokens_out` adjudicates everything inside it.
    **Owed from the shadow run to put a weight on this**: log `txi_frac` on every trigger together with whether our
    own decision timestamp fell inside the trigger's slot. The relaxation's value is the tail-band figure weighted by
    how often our lateness actually lands there, and that weight does not exist yet. Until it does, the relaxation is
    adopted on the selection argument above, not on a measured expectation.
    **Rejected:** "the pooled next-slot number is a null, therefore the next slot is worthless" — the null is a
    14.7% band at +0.057 averaged against 28% at −0.020. And rejected: conditioning on `txi_frac` itself, which no
    entry rule can read. **Also rejected, after the adversarial pass:** the first draft of this decision, which read
    +0.0568 as the value of extending the deadline. It is the value of being *first* in S+1 in the tail band, an
    outcome we do not control; §4b above prices the other end of that bracket at −0.0237.
    **Confounds checked and cleared:** `S_pure` triggers are not colder wallets — on the 295 wallets contributing
    both kinds of row the gap survives inside the wallet (+0.0360 ± 0.0052 against +0.1403 ± 0.0034). The pipeline
    reproduces `s1p1_flip`, `s1pL_flip` and all three `S_pure` arms to ≤ 3e-7.

58. **2026-09-20 — `landing.buy_slippage_bps`: the recorded-data prior is 25 bps, tie set {1, 25}, hard ceiling 300 —
    and it does NOT set the key, which still comes from shadow mode.**
    *(Reports: `bot/out/analysis/slippage_position.md` + `.json` — what a buyer ahead costs; `slippage_choice.json` —
    which allowance maximises edge net of aborted sends. Scripts in `bot/scripts/analysis/`.)*
    **What one buyer ahead costs**, in bps of our own quote, held-out fold, 1 SOL, CR1-clustered on the coin:
    mean **525.6 ± 8.3** (p25 245, p50 432, p75 654, p90 1,059); two ahead 928.3 ± 12.9; the whole slot ahead
    1,349.2 ± 21.7. The derive fold matches every median within 5%.
    **The cross-check that makes this trustworthy.** The study's realised fill-position decay, computed from
    different columns by different code, is `s1p1_flip − s1p2_flip` = 541.2 bps against the 525.6 bps of pure curve
    arithmetic here, and `s1p1_flip − s1pL_flip` = 1,403.3 against 1,349.2 — agreement to 3–4%. **The fill-position
    penalty is curve slippage and essentially nothing else**; no "we picked worse coins when we were slow" term is
    needed to explain it. The fee tier cancels (the shortfall is a ratio of two quotes at the same `net`): at
    200 + 0 bps instead of 95 + 30 every median moves ≤ 0.1 bps.
    **How often anyone is ahead** (held-out, 7,963 triggers / 2,001 coins): 0 buyers 13.6%, 1 buyer 13.4%,
    2 buyers 15.0%, 3+ **58.1%**. On ~1 trigger in 7 nothing contests the coin at all; on the majority the race is
    crowded.
    **Why tight wins, and it is not close.** Tightening one grid step (1 → 25 bps) costs 0.384 extra aborted sends
    per fill ≈ **0.00008 SOL**, and shifts 3.9 points of the admitted mix from the `a₂` arm back to `a₁`, worth
    0.039 × (0.13373 − 0.08013) = **0.00209 SOL**. The good fill is worth **27×** what the abort costs, so the
    optimum sits on the tight boundary of any grid, in all four race scenarios, both folds, both cost rungs.
    **The argmax is 1 bps and is deliberately not adopted** (`CLAUDE.md` §7: tie sets, never argmaxes). A 1 bps
    allowance refuses a fill short by a single token unit, and nothing in the archive measures the bot's own
    rounding and staleness error — `R0` is the last *processed* LaserStream snapshot and can be a slot stale, so
    the corner is the argmax of a model with no rounding in it. **25 bps** is inside the systematic tie set in both
    folds, costs ≤ 0.0035 SOL per SOL against the corner in the worse fold, and leaves headroom the data cannot
    price. Above **300 bps** the `WORST` scenario stops clearing the +8.1% bar.
    **It remains a PRIOR, not the key.** `program/SPEC.md:797` requires the value to come from the live shadow
    distribution of `1 − fill / t_quote` at position 1, with the quantile declared before looking. The live
    shortfall is the sum of three terms and this file measures only one: our own `R1` projection error (the
    trigger's side wallets are invisible pre-confirmation, `program/SPEC.md:527-529`) is in the live number and not
    in this one. What this decision fixes is the *instruction*: **declare a low quantile.** Declaring too low is
    bounded by the abort fee (2.05 bps of a 1 SOL position); declaring too high costs the 536 bps fill-position
    penalty. The one thing that would overturn it is a node1-class tip: the crossover is `c_abort` ≈ 0.0066 SOL,
    about 32× the current placeholder. The bot stays fail-closed until the key exists (`engine_json.rs:451`).
    **What this cannot say:** the position shares are what happened to *other* buyers, not what we will achieve —
    only the landing test settles that (`docs/LANDING_TEST_CRITERION.md` §4). The recommendation was built to be
    invariant to it: it is the tightest setting at every value of the unknown race parameter below 1.0.

59. **2026-09-20 (user's correction + node1's current documentation) — node1's landing service needs NO paid plan, and
    the protocol choice for our multicast is QUIC. Corrects decision 53(a) and (c), and the criterion's L2 line.**
    *(Source: `https://node1.gitbook.io/node1-docs/solana/fast-landing` and its `endpoints`, `http-api`, `quic-api`,
    `udp-api` pages, fetched 2026-09-20. The 2026-09-19 reading in decision 53 came from the older
    `node1.me/docs.html`.)*
    (a) **ACCESS — the user's correction.** The user, who holds the account: *"the node1.me doesnt require a paid plan,
    you just choose your endpoint and put the account uuid after you sigend in as the api key for auth."* Confirmed:
    registration alone enables the landing service at a **2 TPS** default quota; a higher quota is requested through
    support/Discord and is also free to ask for. **Decision 53(a)'s "tiers 5/20/50 TPS" and the criterion's "needs a
    paid tier" (`LANDING_TEST_CRITERION.md:130`) are withdrawn.** The wrong belief came from node1's public pricing
    page, which prices the *Tx Stream* and *Shredstream* **receive** products (150–1500 USDC/mo) — a different product
    from outbound submission on the same dashboard. That conflation had reached the criterion and helped keep node1
    out of the pre-registered rungs, so it was a design consequence, not a stale note.
    (b) **THREE SUBMISSION PROTOCOLS, and they are not equivalent on our hot path.**
    · **HTTP JSON-RPC** — `POST https://fra.node1.me`, header `api-key: <UUID>`, method `sendTransaction`, the
      transaction **base64-encoded**. Rejected for the hot path: base64 inflates the payload ~33% and costs an encode
      per copy, for nothing.
    · **HTTP /v2 raw binary** — `POST http(s)://fra.node1.me/v2`, same header, body = raw `bincode::serialize(&vtx)`.
      Acceptable fallback. **Never over plaintext `http://`**: the `api-key` header would put the account UUID on the
      wire in clear on every send.
    · **QUIC** — `fra.node1.me:16666`. Authenticate **once per connection** (`open_bi()`, then the raw 16-byte UUID;
      the server answers one byte, 0 = ok; a 5-second timeout on both starting and finishing auth). Then **one bidi
      stream per transaction**, body = raw bincode `VersionedTransaction` with **no length prefix**, terminated by
      `finish()`. Response = 6-byte header (u16 status BE, u32 length BE) + UTF-8 body; 200 carries the signature.
      The docs are explicit that the connection must be **reused**, not re-established per transaction.
    · **UDP** — `fra.node1.me:16888`, fire-and-forget. Packet = magic `[43, 6, 58, 10]` ‖ method `0` ‖ 16-byte UUID ‖
      `u16` LE tx length ‖ transaction; `tx_len ≤ 1232`; one transaction per packet; **no response of any kind**.
    (c) **ADOPTED: QUIC as node1's channel.** Reasons, in order of weight: a warm connection means **no handshake on
    the hot path** (a per-send `open_bi()` is a stream id, not a round trip); the body is raw bincode, so the hot path
    does **no encoding** — which matters because our templates are pre-built and byte-exact already; a real status
    response makes a **rate-limit rejection distinguishable from losing the race**, which UDP cannot do; independent
    streams mean one stalled submission cannot block the next, unlike TCP head-of-line blocking; and the credential is
    sent **once, encrypted**, rather than in a header on every request.
    (d) **UDP is NOT rejected, but it is not the accounted channel.** Its silent-drop rule — *"packets over your
    API-key rate limit are dropped silently"* — means an over-quota send is indistinguishable from a lost race, which
    would corrupt the criterion's required **per-relay** `Ĉ` and `fₖ` attribution. It is admissible only as an
    **additional** duplicate copy alongside QUIC, which the durable-nonce lane makes free on chain (first inclusion
    advances the nonce, every other copy is dropped without cost). **But it is not free against the TPS quota**: two
    channels = two transactions counted. Do not add it until the quota is raised.
    (e) **THE 2 TPS QUOTA IS A REAL CONSTRAINT ON MULTICAST.** Our design sends several copies per intent. The armed
    act rate is ~18/h, so the *average* is far under 2 TPS — but a multicast is a **burst**, and the quota is
    per-second. **Ask support for a higher quota before the landing test**; it costs nothing.
    (f) **THE TIP MINIMUM DISAGREES BETWEEN NODE1'S OWN TWO DOC SURFACES.** `node1.me/docs.html` (2026-09-19) said
    **0.002 SOL**; the gitbook `endpoints` page (2026-09-20) says **at least 0.001 SOL** = 1,000,000 lamports. This
    matters because the engine's `landing.tips_lamports` is **1,100,000 buy / 1,000,000 sell**: under the old figure
    it under-tips by half, under the new one it clears. **Until one source is confirmed, tip the HIGHER value
    (0.002 SOL)** — decision 53(c)'s trap is that a tip below the threshold buys the transfer and not the
    acceleration, and that failure is silent. The user can settle it from the dashboard they are signed into. This is
    decision 53(d) demonstrating itself twice in two days: tip minimums are live provider state.
    (g) **The published tip-account list is unchanged** — the same six as decision 53(b). Keep using the published
    six; the target's four `node1CVxt…`/`node1L7Xat…`/`node1EoLoj…`/`node1VwH1…` remain an observation, never a
    hard-coded destination (the node1.me link rests on a five-character vanity prefix, `NODE1_PROBE.md` §2).
    (h) **The region list has grown since our probe** — now nine: `ny`, `ams`, `fra`, `lon`, `tk`, `sgp`, **`fra2`**,
    `tor`, `dub`. `NODE1_PROBE.md` measured only four. **Probe `fra` AND `fra2` from the Frankfurt box and choose by
    measured RTT**, not by name; the 66 ms figures in that file are from the laptop and say nothing about the box.

    **59(f) RESOLVED, 2026-09-20 — the user checked their signed-in node1 dashboard: the minimum tip is
    0.001 SOL (1,000,000 lamports).** The 0.002 SOL figure in `node1.me/docs.html` is stale; the gitbook
    `endpoints` page is current. **Consequence: our engine's existing `landing.tips_lamports` of 1,100,000 buy /
    1,000,000 sell already CLEAR the minimum** — no node1 re-tip is owed, and decision 53(c)'s "we would under-tip by
    half" is withdrawn. `LANDING_TEST_CRITERION.md` §2 and precondition 6 corrected. The standing rule 53(d) is
    unaffected and was just vindicated twice: tip minimums are live provider state, and the authoritative reading came
    from the account holder, not from a scraped page.

60. **2026-09-20 (user supplied) — The cold upgrade authority is `tnt9zzuWTGSUKgEhUvWuh8GFTQLYHLsrfnE795m8YPt`, and
    a proof-of-control step is added to the deploy checklist before it is used.**
    (a) **The key, and why it is safe to record here**: this is a PUBLIC key. It is 43 base58 characters and decodes
    to exactly 32 bytes (hex `0d44800c6ae43d6608095c9332b53104d673baa09900cf8e95ebaab5945958e3`). A *private* key
    would have been ~88 base58 characters or a 64-element JSON array — the user sent the right half, and the standing
    rule (`CLAUDE.md` §7, "hot keys never leave the VPS", secrets never printed or committed) is not engaged by a
    pubkey, which is published on chain by every transaction it signs.
    (b) **Validated on the curve, which is not a formality.** The point decompresses: `y < p` and `x²` recovers a
    valid root, so the key is a genuine ed25519 public key and **can sign**. A 32-byte value that is off the curve is
    a perfectly good base58 string and a perfectly useless authority — `set-upgrade-authority` would accept it and
    the program could then never be upgraded or closed. Checked, passes.
    (c) **OPEN RISK, and it is the reason for a new checklist item.** `getAccountInfo` on mainnet returns `null`: the
    account **has never existed on chain**. Nothing has ever demonstrated that the user holds the corresponding
    private key — a pubkey can be typed, derived from the wrong path, or copied from the wrong wallet, and all three
    look identical to this validation. If the private half is not in hand at upgrade time, the program is
    **permanently un-upgradeable** and the ~0.121 SOL of program-data rent is unrecoverable by anyone.
    (d) **RESOLVED the same day — the user confirmed they hold the private key, so (c) is closed and the signature
    check is DOWNGRADED from a gate to an optional one-liner.** `tnt9zzuWTGSUKgEhUvWuh8GFTQLYHLsrfnE795m8YPt` is
    **the deploy / upgrade authority**, full stop; it is what `--upgrade-authority` and `set-upgrade-authority` use.
    The residual risk the signature would still catch is **transcription, not possession**: a single-character slip
    in 43 base58 characters yields a different 32-byte value that is on the curve about half the time, so it would
    pass every check above and belong to nobody. `solana sign-offchain-message` costs no SOL, sends no transaction
    and keeps the key cold, so it remains available as a free confirmation at deploy time — the user's call, not a
    blocker. `set-upgrade-authority` still runs **in the same session as the deploy** so the authority never rests on
    the laptop. Rejected as an alternative proof: funding the account with dust and sending it back — it costs SOL,
    puts the key on chain earlier than necessary, and proves nothing the offline signature does not.
    (e) **What this unblocks and what it does not.** The deploy is no longer waiting on the user for this input.
    It is still gated by the reason in the critical-path review: the criterion (`LANDING_TEST_CRITERION.md:33`)
    requires the 16 golden vectors and the sync test re-run under the REAL program id, and the id is a compile-time
    constant (`program/svm-tests/src/lib.rs:29`), so that re-run is a cargo compile — forbidden while the shadow run,
    scorer and sidecar are recording (`CLAUDE.md` §7). The deploy remains a post-run, one-session job.

61. **2026-09-20 (the USER was right; three independent defects found) — "He does not react to creations or creators
    as such" is WITHDRAWN for lanes 1/0. On 55.5% of his landed entries the target selects on the CREATOR, not on a
    tracked wallet. And the lane-C exit is NOT an open question, so lane C joins the criterion as a REPORTED row,
    not an adoption row.**
    *(Reports: `bot/out/analysis/target_follows_creators.md` and `..._REFUTATION.md`, `lane_c_paired_arms.md`.
    Two agents, the second tasked to refute the first; it upheld the verdict and killed two of the first's exhibits.)*
    **THE USER'S OBJECTION**: *"the target wallet doesnt follow any wallets which buy in slot 0-1 he follow the dev
    himself to buy after his buying, thats whats the creator follow list meant to be doing."* Correct, on the lanes
    he named. His logical point was the key that opened it: **the dev IS a wallet**, so "copies tracked wallets at
    age 0–1" and "follows the dev" are the same sentence unless someone compared the two addresses. Nobody had.
    (a) **DEFECT 1 — the comparison was never made.** `results/08_target_entries_sizing/entries.py:57-62` tests the
    wallet class first; the creator class is unreachable whenever it fires, and `lead_u` is never compared to
    `creator` anywhere in the file. The published "the creation = 0.00" is a **residual**, not a competing hypothesis
    that lost.
    (b) **DEFECT 2 — the test could not have succeeded.** The archive assigns **lane C when `trade.user == creator`
    and lane W only otherwise** (`scorer/src/engine.rs:1314-1328`). So "is the copied wallet the creator?" asked of
    lane W returns 0% by construction — verified, **0 of 1,283,723** lane-W rows, and 0 of 134,561 at age ≤ 1.
    (c) **DEFECT 3 — the statistics were self-matching.** `entries.py:49-51` builds the inferred tracked list from
    lane-W rows in his own slot on his own mint, and **his own buy emits such a row**, so the target is in his own
    tracked list. He is 8.7% of triggers but **51.9% of all "copies"** in the B.2 table. With his address removed,
    only **5.7–8.1%** of his age-0/1 entries follow a genuine other tracked wallet; **92–94% matched only himself.**
    The famous "same size, ratio p50 1.01" is **his own size divided by his own size** (99.5% within 2% of 1.0).
    (d) **WHAT REPLACES IT — creator SELECTION, measured forward-looking.** A creator he has bought behind before is
    **~8×** more likely (25× on the narrower definition) to have their next launch bought: 1.07% → 26.5% on pump.fun
    SOL, n 44,012 vs 2,538, 472 distinct creators. ~70% of his age-0/1 entries are on a creator he had already bought
    behind. **Decisive independent evidence**: all **2,065** of his on-chain `tracked_wallet` guards are on lane 16;
    **zero** on lanes 1/0 — his own program declares which lane uses wallet-tracking.
    (e) **WHAT WAS REFUTED IN THE FIRST PASS, and must not be repeated.** "He lands behind the dev 100% of the time"
    is a **population constant** — 99.78% of all 57,587 age-0/1 buyers are behind the dev, because you cannot buy
    before the coin exists. The 96.4% dev co-occurrence is near-tautological at age 0–1.
    **(e2) CORRECTION, same day — the "+102 vs +3, therefore he is slow at age 0–1" reading is WITHDRAWN too, and it
    was MY error as much as the refutation's.** That gap is a **transaction index within the BLOCK**
    (`target_follows_creators_REFUTATION.md:154-157`), so it counts every unrelated transaction between the two —
    and **decision 55 already settled that block index is the wrong measure**, because on the coin's own buyers the
    target is the very next buyer **86.5%** of the time. The user made exactly this correction earlier and I repeated
    the error. **Do not cite +102 for anything.**
    (f) **TWO CLAIMS, ONLY ONE REFUTED.** "He does not react to *creations*" ≠ "he does not react to *creators*".
    Only the **creators** half is refuted. The creations half is now **untested in either direction** — the evidence
    I had offered against it was the withdrawn +102. **The open question, and it is cheap to run**: among buyers *of
    that coin*, how many land between the dev's create-slot buy and his? That is the lane-C analogue of decision 55
    and it decides whether lane C needs to win a speed race at all.
    (g) **NOT ESTABLISHED: that following creators PAYS.** The lift proves he does it, not that it earns. The bar is
    +8.1% per SOL and **no edge number exists for a creator arm.** Nothing in the engine may be changed on (d) alone.
    (h) **LANE C AND THE PAIRED ARMS — the user's measurement request is already satisfied, and the rule should NOT
    be extended.** Lane C is **35% of everything the bot acts on** and is already producing paper positions with the
    full arm set at lane W's rate (238 usable vs 279). The criterion's own command **throws them away at read time**
    — `EXIT_CRITERION.md:64` passes `--lane W` to a lane-agnostic tool. **Dropping that one flag prints them; no code
    change, no recompile.** But the adoption rule stays lane W, because **lane C has no open exit decision**: hold5
    is separated from flip at **4.5 SE on 2,237** creator triggers, while lane W's flip sits in a tie set nothing
    separates — the asymmetry is the reason, not an oversight. Both arms this run carries have already failed on
    lane C (`flow` loses to hold5 by ~0.027/SOL; `green1` was lane C's own primary confirmatory cell and did not
    adopt on either half). Letting ~477 shadow positions overturn 2,237 pre-registered ones is the best-of-N failure
    `CLAUDE.md` §7 forbids. **Adopted: lane C is a REPORTED row.**
    (i) **AMBIGUITY TO SETTLE BEFORE THE RUN ENDS, not after**: every trigger writes **two** paper lines (1 SOL and
    3 SOL) and the paired table's cells are per size, so "≥ 2,000 positions" reads as either ~2,000 or ~4,000 lines.
    Fix the wording now; choosing afterwards the reading that happens to clear is post-hoc.
    (j) **Propagated**: `CLAUDE.md` §8's 2026-09-16 entry struck with the replacement; append-only correction markers
    placed beside `FINAL_MATH_ENGINE.md:95` and `13_recommendations/RECOMMENDATIONS.md:105` (original wording left
    intact — `research/` is never rewritten). `RECOMMENDATIONS.md:107-111`'s "size ladder = the tracked wallet's
    size" does not follow for lanes 1/0; at age 0–1 he sizes from his own ladder (1.2 / 1.8 / 3.0 / 4.2).

62. **2026-09-20 (engine owner's two calls, made before any send) — the landing test binds the STRICT error band, and
    runs at `deadline_slot = trigger_slot + 1`.**
    (a) **ERROR BAND: strict.** `SE_sample = 0.2122/√M` binds — the study's own CR1 sd per coin — giving 0.012251 at
    M = 300 and a pass line of **σ = 0.211** (L0), 0.239 (L1), 0.329 (L2). The document had carried two incompatible
    definitions and the pass line moved between 0.129 and 0.211 depending on which sentence one read; a
    pre-registration whose threshold can be doubled after the fact is not one. **The narrower multinomial band
    (0.00392, pass line 12.9%) was offered and DECLINED.** It is the arithmetically exact variance of
    `Ê = Σ fₖaₖ − Ĉ` when the `aₖ` are fixed constants — but the `aₖ` are a *proxy* for what our trades will earn,
    and the wide band is what declines to assume the proxy is exact. The call was made in the direction that demands
    **more** evidence before real money moves, and it was made before any data existed.
    (b) **DEADLINE: `trigger_slot + 1`, matching DECISIONS 57's live setting.** Precondition 9 had pre-registered
    offset 0 (`deadline_slot = trigger_slot`) to make a later-slot fill impossible, which contradicted 57 and would
    have required editing three code sites plus a test — a compile blocked while the recorders run — **and would
    have measured a configuration the project has decided not to deploy.** Offset 1 is already valid
    (`engine_json.rs:450` validates 1..=64), so the precondition is now satisfied with **no code change**.
    (c) **The cost of (b), paid honestly**: a next-slot fill can now occur, so §4 credits it at **`a_N = −0.0008`
    per SOL** — the pooled held-out value from `next_slot_fill.md` (±0.0022, statistically zero). **Deliberately the
    POOLED figure, not the +0.0568 of 57's tail band**, because the tail band is identified by `txi_frac`, which is
    unknowable at send time and therefore cannot be used to choose a credit. Two or more slots later still aborts at
    211 and is not credited. §2's "the later-slot fill is not measured anywhere" paragraph is struck accordingly —
    it was written before `next_slot_fill.md` existed.
    (d) **Note on the interaction**: `a_N ≈ a_L ≈ 0`, so admitting the next-slot category moves the 21.1% pass line
    only marginally. The two calls are close to independent.

63. **2026-09-20 — DECISION 62(a) REVISED the same day, after the choice was put in plain language: the landing test
    binds the NARROW (multinomial) error band AND tightens the realised-P&L gate from 2× to 1×. The two are one
    decision and must not be separated.**
    (a) **Why 62(a) is revised rather than defended.** The engine owner picked "strict" from options framed in
    formulas, then said plainly: *"what this call mean i dont get it at all."* A binding pre-registration choice that
    the person signing cannot restate is not a decision. Re-explained in terms of outcomes and re-taken. **Process
    note recorded so it is not repeated: lead with what an option means and what it costs if wrong, not with its
    formula.**
    (b) **BINDING: `SE_sample(σ) = (a₁ − a_L)·√(σ(1−σ)/M)`** — the multinomial band. `Ê = Σ fₖaₖ − Ĉ` is a weighted
    sum of fixed archive constants, so run-to-run variation comes only from which fill positions we land in. 0.0032
    at σ = 0.20, M = 300. The rejected `0.2122/√M` = 0.01225 is the sd of realised per-coin P&L — a different
    quantity. **Pass lines, solved as the fixed point of `Ê(σ) = 1.645·√(SE_sample(σ)² + SE_syst²)`: L0 12.0%,
    L1 15.1%, L2 24.4%** (were 21.1 / 23.9 / 32.9).
    (c) **PAIRED AND INSEPARABLE: the §4 realised-P&L consistency gate goes from 2× to 1× the combined SE.** The
    narrow band is exact **only if** the archive's `aₖ` describe our trades — an assumption, and this gate is its
    only test anywhere in the document. At 2× it was slack enough to pass nearly anything, so the wide band had been
    standing in for it: **a fudge factor substituting for a check.** Adopted: make the arithmetic honest and make the
    assumption testable. Anyone later relaxing (c) while keeping (b) reopens exactly the hole this closes.
    (d) **Worth noting for calibration**: at these thresholds `SE_syst` (0.005, the arm-value uncertainty) DOMINATES
    the sampling term. The band still carries most of the doubt the wide reading was invoked for — it simply carries
    it in the term that actually represents it.
    (e) **What the change costs in the other direction, stated before any data**: a run at σ = 0.15 now PASSES where
    it would have failed. That is the intended effect — such a run earns about +1.3% per SOL, which is real money —
    and it is why (c) exists as the counterweight.

64. **2026-09-20 — Do NOT stop and recompile to fix the decode bugs mid-run: the data needed to repair them
    retroactively is already being recorded. And the creator-lane question is a SCORER measurement, not an engine
    gate.**
    (a) **The ALT bug is repairable by REPLAY, proved three ways.** `bot/src/alt.rs:447` reads the lookup-table
    reply at `response["value"]` when `streams/rpc.rs:381` records the whole JSON-RPC envelope, so the accounts sit
    at `response["result"]["value"]` — the cache has never installed a table in any run (`counters.json`:
    `tables_wanted 145, tables_fetched 0, tables_cached 0, fetch_failures 0, alt_unknown_table 63,657`). **But the
    replies ARE on disk**: `rpc.rs:370` records every reply unconditionally *before* error handling;
    `ingest/mod.rs:719-727` reads those recorded payloads looking for `method == getMultipleAccounts`; `main.rs:815`
    states in terms that replay takes ALT data from "OWN recorded `getMultipleAccounts` records (kind 5), never from
    a fetch of its own". **Empirically confirmed**: a streaming scan of one hour of frames found **14
    `getMultipleAccounts` records**. So `tables_fetched: 0` counts successfully *parsed* tables, not HTTP fetches —
    the fetches happen, the replies are recorded, only the parse fails. **Fixing the one line and replaying recovers
    every pump-mobile trigger retroactively.**
    (b) **Therefore: no mid-run compile.** Stopping to fix now would cost a second data seam, another ~20 minutes of
    curve-cache re-warm (leg 2's `age_unknown` ran at 29% and settled to 1.7%), and a `cargo` build on a 3.7 GB box
    with ~1.5 GB free while the scorer holds 787 MB — the exact risk `CLAUDE.md` §7 forbids. It would buy only a
    more accurate live status line. **Order of work confirmed: run to completion → fix → compile → test → replay
    both legs.**
    (c) **THE CREATOR-LANE QUESTION — there is no engine problem to fix.** 1,425 of 1,427 `not_listed` rejections
    are addresses listed as **creators** trading on lane W, and the engine asks for the wallet role
    (`decide.rs:293-296`). **The machinery already supports both**: an address may hold a wallet entry AND a creator
    entry, and 2 of the 498 addresses in the live list already do. Nothing needs relaxing.
    (d) **What is actually missing is a measurement, and it has never been taken.** The scorer grades a creator on
    their **launches** — does a coin they create go up? It has never asked "when this person buys **someone else's**
    coin, does it go up?" So we do not know whether creator trading carries an edge, and acting on it would be
    trading an unscored signal. **The fix is to let the scorer score creators as wallets too**; any that pass the
    same `WALLET_GATES_DEF` every other wallet passes get a wallet entry, and the existing lane-W path picks them up
    with **no engine change at all.**
    (e) **And the caution is concrete, not theoretical.** One creator produced **1,116 of the 1,427** rejections —
    1,116 buys across 51 coins in 8 hours, ~140/hour, all through Padre. That is precisely the profile the
    **`crowd_rider`** gate exists to catch (crowd-adjusted excess not positive). It may be genuine alpha; it may be
    a bot chasing flow that would fail the gate on its first evaluation. **Measure before following.** Cheap to do:
    1,502 such triggers in 8 h of shadow, and months of them in the archive. Queued for W-D.
    (f) **Related defect, fix when compiling**: the counter is named `not_listed` for addresses that ARE listed.
    Rename to `role_mismatch` and split out the 2 genuinely-absent leads. The misnomer is what led me to tell the
    engine owner the bot "sees all pump.fun traffic and filters locally" — false; `detector/mod.rs:271-280` requires
    a listed signer before a trigger row exists (`counters.json` `not_listed: 1,148,603` frame-level rejections
    against 5,185 triggers).

65. **2026-09-21 — The 14 engine keys are WRITTEN (`bot/engine/FINAL_MATH_ENGINE_v2.json`, forked; `research/` copy
    untouched; `bot/config.json` now points at the fork; `check-config` exit 0). Three come from the 24 h run, eleven
    are the engine owner's. Two defects the join surfaced are recorded with them.**
    *(Sources: `bot/out/analysis/run24h/{paired_table.txt, join.txt, engine_keys_distributions.txt}`.)*
    (a) **`buy_slippage_bps = 25`** — DECISIONS 58's prior, declared "low" BEFORE looking. What the run added: at
    position 0 the simulated fill equals the quote on **93.2%** of W-hot 1-SOL rows and is BETTER on the rest
    (100% ≤ 0; n 994). So **our `R1` projection carries no optimistic bias** — the only term the allowance must
    cover is the fill-position term the archive already priced (one buyer ahead: p10 91–114 bps). 25 bps sits below
    that p10, i.e. it refuses essentially any fill with someone ahead, which is the 27:1 abort-vs-fill logic.
    **Honest limit**: the shadow simulator fills at the projected reserves, so it cannot see the side-wallet /
    staleness term at all — "93.2% exact" is partly construction. The live number comes from the box.
    (b) **`sell_slippage_bps = 50`, `sell_slippage_widen_bps = 700`, `sell_slippage_cap_bps = 1800`.** From
    `1 − sol_live_first / sol_replay` on 2,802 W-flip sales (what the FIRST send would have realised against the
    projection): p50 **17** bps, p75 457, p90 1,128, p95 1,571; and the slot-to-slot net-payout DROP on falling
    slots (10,428 steps over 3,120 positions): p50 318, **p75 707**, p95 1,764. First send tolerates the median
    (50 with margin); each `6003` widens by the p75 drop; the cap is the p95 of both. **Process note, stated rather
    than hidden**: no quantile was declared for the SELL keys before looking — DECISIONS 58 declared one only for
    the buy. These are execution tolerances, not edge selectors, so the best-of-N risk is small, but the omission is
    recorded and the values are **v1, to be re-declared and re-read on the box with real fills** before any size-up.
    (c) **`deadline_offset_slots = 1`** (DECISIONS 62(b)), replacing the SPEC placeholder 8. **`sell_retry_max_attempts
    = 2`, `sell_retry_slow_interval_slots = 10`** (the `PROV_` constants, SPEC §5.2). **CU limits 140,000 / 108,000 /
    169,000** = 1.33 × the harness measurements 105k / 81k / 127k. **`tracked_min` 1 (W) / 0 (C)**;
    **`min_trigger_lamports` 500,000,000** for W (the 0.5 SOL floor the run already applied as `size_below_floor`).
    **`protect.lead_sell_lamports` 500,000,000; `protect.creator_sell_lamports` 1,000,000,000.**
    (d) **DEFECT 1 — the bot never records a creator sell.** `join.txt`: 865 of 865 `creator_sell_lam_k` differences
    have the bot at **0** where the scorer's row has a value; `lead_sell_lam_k` never differs. So the protect
    overlay's `creator_sell` condition **cannot fire** regardless of threshold — which, with the thresholds absent,
    is why `protect` ≡ base to the last digit on all 1,341 W-hot rows. The book's curve-state accumulator drops
    creator sells (or attributes them elsewhere). Detector/book fix, queued with the ALT line. Until it lands the
    key in (c) protects on lead sells only.
    (e) **DEFECT 2 — the join's denominator, and a measurement I got wrong.** Recognition printed **25.75%**
    (100% required) and engine-class mismatches **985** (0 required), 723 of them "bot classed where the row does
    not". I passed `--list` the follow list **as it is now**, but the bot reloaded it 32+ times during the run and
    the scorer's rows carry class-at-row-time. A single snapshot cannot be the denominator for a 24 h window over a
    list that turns over — every wallet that joined or left mid-run reads as a miss or a mismatch. On top of that
    sit the 2h40m sleep hole and the 32.7% no-side decode gap, both real. **These two rows are UNMEASURED, not
    FAILED, until the join is re-run against per-slot list snapshots** (the recorder writes kind-6 list records;
    the join needs to consume them). Owed.
    (f) **Also from the join**: `buys_all_k` differs on 319 rows (the bot missing buys the scorer saw — the decode
    gap, mostly mobile); `vs_end_k`/`vt_end_k` differ by 1–30,000 units on 164 rows (rounding, inside the ±1 lamport
    tolerance the criterion allows on Axiom; the larger ones are worth a look). **Position-1 re-valuation** on the
    scorer's own reserves: W hot flip **+0.149/SOL** (n 1,191 / 781 coins; +0.145 after scenario B), every other arm
    within 1 SE. Study's held-out p1 was +0.137. The run agrees with the study.
    (g) **Odd, recorded**: section 1's position-0 flip (+0.129) is LOWER than section 2's position-1 (+0.149). They
    are different row sets (1,341 vs 1,191 joined) valued on different reserves (bot's cache vs scorer's row), so
    not directly comparable — but position 0 should not read below position 1 on the same coins. Unexplained.

66. **2026-09-21 — The live path is unblocked in code: five fixes compiled and tested on the VPS (288/288), and
    three design calls made while doing it.**
    (a) **The ALT parse** (`alt.rs`): reads `result.value`; the cache installs tables for the first time in any run.
    Regression test feeds the recorder's exact envelope. Recoverable retroactively by replay (DECISIONS 64(a)).
    (b) **The creator-sell definition** (`CurveState.launcher`): the scorer's rule — `user` on a holder-reward
    coin, else `creator` — now drives protect's creator-sell and the lane-W self-buy check; the stored `creator`
    stays for the vault. The 865/865 join differences were all holder-reward coins.
    (c) **The mint check**: a witnessed `CreateEvent` marks the mint checked (SPEC §4.4's own rule). **DESIGN CALL —
    the RPC backstop for older coins is NOT wired**: every buyable coin has a witnessed creation (else `AgeUnknown`,
    DECISIONS 48), so the backstop would spend a credit per new mint, thousands an hour, on coins we cannot buy.
    Revisit only if the age window is ever opened to pre-run coins.
    (d) **`RoleMismatch`** split out of `NotListed` (64(f)).
    (e) **The millisecond gate (56(a)) exists**: `landing.max_trigger_age_ms`, optional, measured on every act into
    a counters histogram (never onto a diffed line — replay stays byte-clean) and enforced live only, at the send
    boundary, before the book. **DESIGN CALL — the budget is not yet SET**: the key is `None` until the histogram
    from the next run on the box says what is achievable, exactly as 56(a) requires ("from that distribution,
    never by assertion"). The laptop's histogram would measure the WebSocket feed's lateness, not the
    pre-confirmation path's.
    (f) **DESIGN CALL — the live position cap CLAMPS the size instead of refusing the trade.** The criterion's
    §3 "a fixed 0.01 SOL buy … overrides the engine's own size output" was unimplementable under the old veto: a
    1 SOL class against a 0.01 cap was `Skip(RiskCap(MaxSolPerPosition))` on every live trade. Now live size =
    `min(class size, cap)`; a cap of 0 still closes the dimension; shadow keeps the engine size so the paper arms
    stay at the study's 1 / 3 SOL; the override is recorded on the intent line (`size_clamped_from`, absent when
    nothing clamped). **This is what makes "0.01 SOL positions" a config setting rather than a code change.**
    (g) **Risk caps set to the criterion's pre-registered L0 values** (§3 precondition 10): 4 / 0.01 / 0.40, plus
    0.05 SOL/h of failed-copy fees — in `landing.failed_copy_budget_sol_per_hour`, which is where the parser reads
    the fifth cap (the risk-block key of the same name is ignored). Both the engine fork and `bot/config.json`, since
    the effective cap is `min(engine, config)` and a zero on either side silently vetoes everything.
    (h) **LaserStream wired into run mode** (was compile-only): its own recorder, merged by arrival time, and
    `on_laser` feeding the same `detect_and_log` as the WebSocket, with events and ALT truth read off the meta.

67. **2026-09-21 — Live mode books from the chain, never from the send (`bot/src/runtime/live.rs`), and six design
    calls made while building it.** Until today the runtime was a paper machine end to end: `build_buy` opened a
    position the moment copies were "sent" and every sale settled on the slot's end reserves — correct for the shadow
    study, a fiction live. Now, when `mode.shadow = false`: a BUY waits as a `SentIntent`; the LaserStream `own`
    filter (our transactions, failed included) delivers the verdict; a landed copy's own TradeEvent books the REAL fill
    (slot, index, tokens, the reserves it left); a sell closes only on its own event with the realised net; a deadline
    with nothing seen runs SPEC §5.1b through the already-tested `exit_loop::CloseOut`; the sweep of §5.1c runs for
    real. The calls:
    (a) **Blockhash source = LaserStream `blocks_meta`**, one small message per slot, with `getLatestBlockhash` (a
    read, added to the closed RPC set) as the start-up value. Alternative rejected: polling the RPC every slot — a
    credit per slot and 100–400 ms stale.
    (b) **Real nonce accounts are plain keypair-created accounts** (`solana create-nonce-account`, authority = hot),
    their pubkeys listed in `keys.nonce_pool`, not the seed-derived `create_with_seed(hot, "nonce{i}")` the harness
    uses for shadow. The bot reads their values at start-up and takes every later value from the chain (`nonces`
    accounts filter, or a read). **A live nonce is never freed on its spent value**: a re-lease against a spent N
    would sign copies the validators drop and a RECLAIM that proves nothing. Found by the lifecycle test, fixed.
    (c) **Tipless service sends go through a plain `sendTransaction` RPC lane** (`landing.service_relay` =
    `relays.helius_rpc`, the one relay allowed outside the engine's list). SPEC §6.1 says a RECLAIM carries no tip,
    and no tip relay forwards a tipless transaction. **Deviation stated**: SPEC §5.1c says "SWEEP tips like a sell";
    the sweep goes tipless through the same lane — it recovers rent, it is not latency-sensitive, and a tip would cost
    more than the rent it recovers.
    (d) **A failed sell returns the position to `Open` and the boundary re-sends, one send per slot, up to
    `sell_retry_max_attempts`, then PAUSES for the operator** — the SPEC's Fast/Slow cadence is not yet implemented
    (the engine's exits are single dumps; the slow phase matters for a ladder that keeps missing). A landed 6003/6004
    widens the allowance through the existing `n6003`.
    (e) **The orphan sweep books an unknown balance with a `Tick(0)` exit and no protect** — sell at the next boundary,
    whatever the price: the book lost it, there is no entry price to defend, and the alternative (holding an unknown
    position) is what §5.1c exists to prevent.
    (f) **The hot key's own balance delta (`post − pre` of the fee payer) is recorded on every landed transaction of
    ours** beside the event amounts — the landing test's realised-P&L gate (criterion §6) reads the chain's number,
    not the bot's arithmetic.
    **Not done, stated**: no live send has happened (the hot key holds 0 SOL, the program is not deployed); the
    `getTransaction` fallback fill has no block index; `isolcpus` and the core pin are still pending.

68. **2026-09-21/22 — The pre-flight audit before the Professional trial: what it found, what was fixed, what stays.**
    Six read-only reviewers over the live path (buy path, verdict path, money safety, streams/ops, program & chain,
    test plan) produced 77 findings; every critical/high one was handed to two independent refuters. The confirmed
    ones are fixed and tested on the box (`bot/BUILD_LOG.md` 2026-09-21 23:12Z lists all twenty). The three that would
    have cost real money on the first hour: (a) the LaserStream path never fed the curve cache or the book — with the
    WebSocket off, no exit could have been priced; (b) one trigger seen on two feeds was two buys; (c) no balance
    floor, no loss stop, buys in flight not counted, the failed-fee cap dead — the amendment's guards existed only on
    paper. Design calls made while fixing: **every run end drains** (KILL file → exits finish → streams close) rather
    than cutting a position; **a live position carried across a restart is re-armed to sell at the next boundary**,
    not paused; **the SPEC's slow sell phase is restored** (one send per 10 slots after the fast attempts, bounded at
    100) — a paused position with tokens is worse than a slow one; **`k` is counted against every other buyer** because
    the follow list carries no same-entity groups — a conservative σ, stated in the report; **the WebSocket is off in
    run mode when LaserStream is on** (the same firehose twice cost 47k credits/h); **shadow listens to all preconf
    regions, live to fra+ams** (the user's decision, with the coverage measured first).
    **Left for after the trial, stated**: the PumpSwap exit (a completed curve pauses the position — sell by hand);
    the SPEC's `GapUnknown` re-read; a preconf frame ahead of LaserStream opens a boundary on partial observations
    (the flip is unaffected; protect can be a slot late); an alarm channel to the user's phone.

69. **2026-09-21 23:51Z — The user signed the trial amendment (criterion §9 A–J) and authorised SOL spending by the
    assistant within it.** Verbatim: "i approve for all whats including spending sol by claude". Recorded in
    `docs/LANDING_TEST_CRITERION.md` §9's approval block before any send. The hot key `SWATm6pT…` held **2.7 SOL** at
    that moment (the user funded 2.7, above the 2.5 the plan asked). What this covers: the deploy with the cold key as
    upgrade authority, the four nonce accounts, the 25 probes at 0.01 SOL, the 1-SOL phase under §9 G (one open
    position, size follows the float, 0.5 SOL loss stop), the 5M-credit trial budget under §9 H with the 4.5M guard
    line. What it does not cover: any size above 1 SOL, any rung beyond L2, any spend past the hot key's balance — those
    need a new approval. Still pending from the user: the Professional key and the node1 UUID in `~/HFT_system/.env`.

70. **2026-09-22 00:45Z — The pre-confirmation feed is OFF for the trial: measured in the shadow window, it delivers
    the trigger 7–8 ms before LaserStream at ~650k credits/h.** The window (`bot/out_shadow/window_1*`, four
    settings, 00:24–00:44Z) measured what the design had assumed:
    - **Lead over the processed backbone**: for triggers seen on both feeds, the pre-confirmation frame arrived
      **p50 7–8 ms, p90 14–22 ms** before the LaserStream copy — sometimes after it. Not the 100–400 ms the design
      (`docs/STREAMS_AND_LATENCY.md`, CLAUDE.md §3.2) assumed. From Frankfurt, "pre-confirmation" is post-execution
      like the backbone, minus a few milliseconds.
    - **Coverage** (distinct listed-wallet triggers delivered FIRST by pre-confirmation): **10.6%** without BAM
      (Helius-forwarding leaders only, all regions); **44–69%** with BAM. Precondition 2 (≥ 0.50) fails without BAM.
    - **Cost**: 10 credits per message; 500 addresses with BAM = 13 msg/s; the 61 hot wallets ALONE = 14–17 msg/s
      (they are the most active traders); **55–72% of billed messages are duplicates** of the same signature; **~98% are
      transactions that merely reference a listed address** (not their pump buys). ≈ 650k credits/h for one usable
      trigger a minute — at the plan's price ~$3/h, which a paid month carries, but 8 ms of lead buys nothing.
    - Therefore: `streams.preconf.enabled = false` in every trial config; LaserStream (pump only, ~37k/h) is the
      trigger feed AND the backbone; whether we still land in the trigger's own slot is answered by the probes and the
      1-SOL phase (`slots_behind` on every `buy_landed` line), not assumed either way. §9 E's region clause is moot for
      the trial; the knobs (`regions`, `include_bam`, `wallets_only`, `classes`) stay for a paid month.
    - Credits: at ~83k/h combined (scorer 46k + backbone 37k) the 5M budget carries ~55 h — the whole trial with margin.
      The window itself cost 98k (mostly the BAM minutes). What the design must revisit after the trial: the entry-trigger
      section of CLAUDE.md §3.2 and `docs/STREAMS_AND_LATENCY.md` rest on a latency the feed does not deliver; Helius
      Shred Delivery (UDP shreds, every leader) is the untested alternative, node1's Tx Stream the one the user declined.
    **Addendum 01:35Z, after the user's challenge and a re-read of the API reference.** Helius's own words: a Helius
    preconfirmation is "emitted the instant the leader executes the transaction and carrying its execution status";
    a BAM one "when the validator commits to executing it". So the Helius source is at-execution (post-execution by
    the leader), BAM is pre-execution; both are "ahead of shreds and processed commitment" — by 7–38 ms at our box,
    measured on 60+ same-signature pairs (raw pairs listed in the log). The feed CAN be tamed with the filters the
    docs provide and the user asked for: `accountRequired: [pump.fun]` (the transaction must reference pump — ~93% of
    the listed wallets' transactions do not: token-2022, system, ATA, other routers), `regionInclude: [fra, ams]` (the
    3× duplicates were one copy per Helius region), wallets only. Window 3 (01:27Z): **1.5 msg/s, duplicates 6%,
    ≈ 50k credits/h — but coverage 12% again** (fra+ams sees only near leaders; all regions gave 44–69% at 3× the
    messages). The 17 tx/s were the hot wallets' own bot activity across every venue — 61 automated wallets at ~4
    transactions a minute each, plus duplicates. Verdict unchanged: OFF for the trial; the knobs (`require_programs`,
    `regions`, `classes`, `wallets_only`, `include_bam`) are built and measured for a paid month, where 8–38 ms of lead
    at ~50–150k credits/h can be weighed against the probes' landing data.

71. **2026-09-22 02:43Z — Two live rules from the first probes (runs 2–3), both routine and both in the bot now.**
    (a) **A sell copy no relay took never holds the verdict.** Every intent carries one signature per configured lane;
    the node1 lane refuses every send at the TLS handshake ("UnknownIssuer"), so "every copy failed" was unreachable and
    the status poll then read two FAILED statuses as "no status yet" and re-armed the position — 50 landed-and-failed
    curve sells on a completed coin (position 73), 0.025 SOL. Now: the relay client records the signatures it could not
    place (`relay::Refused`, `Sender::is_refused`), the stream verdict counts live copies only, and the poll applies the
    same code-aware verdict (`sell_failed_verdict`: all 214 = closed externally; 6003/6004 widen; 6005 pause; 2006 re-read
    the curve; else re-arm) when every live copy has a failed status. Why a rule and not a node1 fix: any lane can be
    down for a while, and a verdict must never depend on a copy that was never sent.
    (b) **The bonding-curve ACCOUNT, not the events, is the truth for a held coin's creator and completion.** pump's
    fee-sharing program (`pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ`: `CreateFeeSharingConfig` +
    `MigrateBondingCurveCreator`) moved position 60's curve creator from the human to a config PDA two slots after our
    lane-C buy; the cache learns the creator from TradeEvents alone, none landed in the window, and every sell failed
    2006 (`creator_vault` ConstraintSeeds) until one did. Now LaserStream carries a `curves` accounts filter (owner =
    pump, datasize 151, the BondingCurve discriminator — every curve update, ≈ 50/s, ≈ 1.5k credits/h) and
    `Runtime::on_curve_account` applies the account's `creator` and `complete` to HELD coins only (a completion pauses
    the position before a curve sell can burn a 6005); a 2006 verdict also re-reads the curve before the next send.
    Why the account filter rather than decoding the fee program: the account is what pump checks; any future creator
    change, by any program, is covered. Lane C is where this bites — the migration follows the launch by a few slots.
    Tests: `live_refused_sell_copies_never_hold_the_verdict`, `live_poll_reads_codes_and_a_moved_creator_is_re_read`,
    `live_curve_account_completion_pauses_the_position`.

72. **2026-09-27 — The landability-scored list is withdrawn before it was built; the user's objection ("a contested lead IS
    the inflow the strategy needs") is confirmed on the archive; the placement question is re-framed from "faster feed or
    higher fee" to "arrival, bid and beatable rivals", on the target's own transactions.** Session outputs:
    `research/docs/study_final/results/21_placement_levers/` (scripts, JSON, `RESULT_*.md`); log `results/SESSION_LOG.md`.
    **(a) Measured this session.**
    - *Edge by rivals* (`RESULT_crowd_timing.md` §1, 525,642 rows, CR1 by coin, both halves separately): hot lane-W position-1
      flip edge +0.011 ± 0.001 with no rival in the trigger's slot, +0.032 with one, +0.078 with 2–3, +0.155 with 4–7,
      +0.308 with 8+; lane C hold5: −0.010 / +0.030 / +0.077 / +0.135 / +0.304. The edge lives where the crowd comes. The
      end-of-slot fill is negative in every contested bucket, so the crowd must be beaten, not joined.
    - *The target's own triggers* (`RESULT_target_contention.md`, decision 55's 728 placed fills): 81% had ≥ 1 rival behind the
      lead in the lead's slot, 61% ≥ 2, 34% ≥ 4; he was FIRST on 82% of contested slots (84% with 4+ rivals); block-index gap
      behind the lead p10/p50/p90 = 3/64/363 (the +362 in `ENTRY_LATENCY.md` was a different matching; decision 55 supersedes).
      He beats crowds; he does not avoid them. The unambiguous single-trigger subset gives the same figures.
    - *How he wins them* (`RESULT_target_copies.md`, his 46,985 decoded transactions): the INCLUDED copy's attempt byte is
      p50 ≈ 2 (attempt 0 only 10%), so the copy that lands is usually a later re-send round; included copies per intent p50 = 1
      because a losing nonce-lane copy is never included; his landed priority fee scales with the slot's contention (p50 1.3M
      µlamports/CU with no rival → 10.4M → 21.9M → 47.4M with 4+) while his node1 tip stays 1,100,000 lamports; by the relay
      whose copy was included: node1 178 (priority p50 44M + tip 1.1M), NO TIP 165 (a pure priority-fee lane, p50 564M/CU ≈
      0.055 SOL), Jito 114 (tip p50 0.103 SOL), Helius Sender 78 (tip p50 0.031 SOL), then Nozomi/bloom/LandXXx/J4cL8c22/
      ste11/Sp1x/DiTm at 1.1M + modest priority. About half of his placed fills were bought with a 0.03–0.10 SOL bid.
    - *The crowd's speed* (`RESULT_crowd_timing.md` §2–3): on our hot list the fastest rival sits at index gap p50 35 behind
      the lead (59% inside his p50 of 64; 77% inside our trial p50 of 175); on HIS triggers the fastest other buyer sits at
      p50 113 and he leads it by p50 +14 (earlier than every other buyer 83% of the time; the fastest other within 10 of him
      29%). He wins by a hair, on leads whose rivals are slower than ours.
    **(b) Corrections.** The trial report's "private node1 lane" inference is withdrawn (node1: 20 tip accounts, any usable —
    the user, 2026-09-27; `docs/TRIAL_REPORT_2026-09-22.md` §6). My first recommendation of this session (score the list for
    low contention) is withdrawn on (a): it would have removed the edge. Reason it was wrong: it treated "nobody behind the
    lead" as a free position 1, without asking what position 1 is worth when nobody comes — nothing.
    **(c) What replaces it (after the seven-lens review and three held-out checks; full text `docs/PLACEMENT_LEVERS.md`).**
    - *The corrected (b) figure.* The "his leads' fastest rival at gap 113 vs 35 on our list" comparison in my 02:46Z log line
      and the first version of the trial report's §6 was invalid (the 113 excluded him, the 35 counted him). Withdrawn.
    - *Held out, target removed as a rival* (`RESULT_heldout_arrival_sight.md` §A): leads split into thirds by first-half
      contention earn, on the second half, +0.038 / +0.117 / +0.166 at position 1 (high − low +0.128 ± 0.006, z 22.9) and
      +0.021 / +0.062 / +0.117 at position 2; contention persists (Spearman 0.55, 363 leads). Crowd speed persists (0.75) but
      the slowest-crowd third pays only +0.057; a slow-crowd filter is rejected with the landability list.
    - *Arrival is the lever* (`RESULT_arrival_by_tercile.md`, second half, the trial's guard and costs): on the most-contested
      third, net per SOL deployed is +0.073 at our gap of 175, +0.081 (the bar) at 113, +0.090 at his 64, +0.100 at 35; the
      least-contested third never clears the bar at any gap. At our gap the guard wins mostly uncontested triggers (the fills
      still won at 175 average +0.030 against +0.089 at gap 0), which is why the trial's clean fills earned ~+0.8% gross.
    - *He has pre-execution presence on ~5% of copies* (`RESULT_heldout_arrival_sight.md` §C): 31 of his 639 guarded copies
      that share a slot with the lead's recorded buy executed BEFORE it in the same block, confirmed by his own guard's
      Custom(2801). His measured wins do not depend on it; its mechanism is unknown.
    - *Adopted for the design (no SOL, routine):* (1) contention is a positive list criterion — the scorer should weight toward
      contested leads and may drop the least-contested third; this reverses the 09-22 report's "landability" lever; (2) the
      guard becomes per lead (side-wallet-inclusive reference; one stranger admitted on the most-contested third) — a rule for
      the engine file, to be replayed on the archive before use; (3) the send side gets the target's structure, all testable
      without SOL first: a fee-diverse burst under one nonce, a Jito bundle lane, a tipless staked buy lane, warm connections,
      and a CU/loaded-data limit measured in the SVM harness. **Not adopted:** buying a faster feed; an own validator; a flat
      fee rise. **Needs the user:** the live runs of `docs/PLACEMENT_LEVERS.md` §6 step 3 (SOL), any size above 1 SOL.
    - *First step when the VPS answers:* split the trial's ~74 ms from send to execution by relay and by the slot leader's
      location (the ~40–50 ms deficit against the crowd is the one term nothing in the tree measures).

73. **2026-09-27 — The user's decision: the bot is optimized for Helius infrastructure only; node1 is dropped.** **(Corrected the same day by the user: Helius-only applies to the streams, not to sending. See 73a.)** Verbatim:
    "i want you to optimize it only for helius infrastructure, not node1". Supersedes the node1 relay adoption of 53 and
    59, the node1 lane of the trial amendment and the node1 Tx Stream experiment (`bot/BUILD_LOG.md` 2487–2517). Feeds:
    LaserStream and pre-confirmations. Sending: Helius Sender and Helius RPC. Implementation is deferred to the next
    modification session (the user: "not now"); the VPS is stopped until then and its disk holds the only copy of the
    trial's run files. What Sender offers, read 2026-09-27 from helius.dev/docs/sending-transactions/sender: seven
    regional HTTP endpoints (slc, ewr, lon, fra, ams, sg, tyo); Sender Max (0.001 SOL minimum tip, all pathways including
    Jito, the priority tip buffer) and SWQoS-only (0.000005 SOL); a mandatory priority fee; `sendBundle` with up to 4
    signed transactions, all-or-nothing, so the no-cost-miss bid of `docs/PLACEMENT_LEVERS.md` §5 item 7 stays available
    inside Helius; `/ping` warming "when your application has gaps longer than 5 seconds between transactions" (the
    trial's sends were 30–80 s apart and never pinged); 50 TPS default, more on request on Professional. Caution given to
    the user once, with the evidence: node1 was the target's most frequent winning lane (178 of 728 placed fills, 24%,
    against Sender's 78, 11%) and won 2 of run 4's 4 fills, so Sender must be measured against that bar.

73a. **2026-09-27, same day — The user's correction: Helius-only applies to the STREAMS, not to sending.** Verbatim: "i meant
    helius only for the streams not the relays, we definitly can still use node1 and jito and other relays for our txs
    sending, we need even to optimize this sending lane like the tragest wallet so we close any gap related to the sending
    lane ... and our program like his". Withdrawn from 73: "node1 is dropped" and "Sending: Helius Sender and Helius RPC".
    The rule now: **streams** = Helius only (LaserStream, pre-confirmations; no node1 Tx Stream); **sending** = any relay
    that closes the gap (node1, Jito, Helius Sender and the other relays the target pays), built to match the target's
    sending lane; **the on-chain program** brought to parity with his. 73's Sender facts (regions, tiers, sendBundle, the
    5-second ping rule) stay valid. The work is queued for the next session: `docs/NEXT_SESSION.md`.

74. **2026-09-29 — The reply to Helius support: what it says, what it leaves out, and how the examples were rebuilt.**
    Routine decisions, taken without the user (rule §7): (a) the trial's per-copy server timestamps are gone, so the
    matched examples Helius asked for were rebuilt from the chain by `bot/scripts/analysis/chain_examples.py`
    (getSignaturesForAddress on the hot key, getTransaction, getBlock one block at a time; the trigger read from our own
    guard instruction's tracked wallet where present, else the earliest listed buyer of the mint; priority fee =
    `meta.fee − 5,000 × signatures`, valid for legacy, v0 and v1 envelopes; per-CU = that over the requested limit; tips
    excluded and listed separately). The letter says plainly that the stamps were lost and promises fresh stamped pairs
    from the new server. (b) The letter names our hot key, program id, old server IP and the 20 signatures (public, needed
    for log lookups) and never names the target wallet; it does not offer the analysis script (it hard-codes the target's
    address), only the method and the example file. (c) The target's ~5% pre-execution presence (decision 72) is left out
    of the letter: it asks Helius nothing and invites a vendor to speculate about another party; it stays in
    `docs/PLACEMENT_LEVERS.md` §1.7. (d) For the two examples that landed through Jito and node1, the sibling copy sent to
    Sender had a different signature that is lost; the letter asks Helius to search by fee payer and source IP. (e) The
    scheduling answer is stated as following from the documented emission points, not from our measurements, with the
    three leader kinds (Agave banking stage, BAM node, Firedancer pack tile) and the jito-solana bundle-stage exception;
    "cannot pass at any price" is scoped to batches already handed to a worker. Evidence: `docs/helius_support/`.

75. **2026-09-30 — Step 3C (feeds) built: no merge hold, first copy decides, node1's Tx Stream removed (`docs/NEXT_SESSION.md`
    step 3C; plan `bot/plan_2026-09-30/S1_feeds_and_decision_thread.md` C1–C3). Routine choices, logged here:**
    (a) `streams.node1_txstream` is **removed from the config, not accepted-and-ignored**: `deny_unknown_fields` refuses a config
    that carries it, naming the key. No `bot/config*.json` or `deploy/` file carries it (measured 2026-09-30, `grep -l`); the one
    file that does, `bot/archive/config.node1_ab.json`, is history and its README says so. Reason: a feed the operator believes is on
    must never be silently absent. (b) An old `node1_*.hftf` file (stream byte 5, header `"stream":"Node1"`) is **skipped with a
    warning and counted** (`ReplaySource::files_skipped`) rather than failing the run, and byte 5 / record kind 9 are reserved,
    never reused (`types::RETIRED_STREAM_BYTES`, `frame::kind::RETIRED_NODE1`); kind-9 records inside the WS files of that hour
    (the recorder had routed them there) are counted under `records_by_kind` and skipped. (c) The second feed's copy of a decided
    trigger is now its own row, `ev: "duplicate_feed"`, carrying `first_seen` (the feed acted on) and `feed_lead_ns`; `"trigger"`
    therefore means the sighting that was decided. `counters.feed_lead` bins the leads per feed pair — the per-trigger number
    Helius asked for (step 2.4). The two Python readers that keyed on `ev == "trigger"` (`preconf_ab.py`, `node1_ab.py`) accept
    the new row. (d) The merge's idle policy: **spin, then yield, never sleep** on the pinned core (`IdleWait::Spin`, chosen only
    when `pin_this_thread` succeeded); yield, then a 100 µs sleep without one (the laptop). The 500 µs `MERGE_SETTLE` is deleted,
    not set to 0. (e) The replay-clean tolerance this opens (`first_seen` on a reordered row, bounded by `counters.merge_reordered`)
    is **written into `bot/EXIT_CRITERION.md`, not yet into `hft-replay-join --diff`**, which stays a line-for-line comparison; the
    rows are checked by hand against the counter until the join learns the field. (f) The dedup itself was already right
    (`seen_triggers` decides once per signature, on the copy consumed first); what changed is that nothing delays that copy
    any more, and that the later copy is measured instead of only counted.

76. **2026-09-30 — Step 3D (decision thread) built: the journal, cached coin addresses, the paper thread and the logs off the
    decision thread (`docs/NEXT_SESSION.md` step 3D; plan `bot/plan_2026-09-30/S1_feeds_and_decision_thread.md` D1–D3).
    Routine choices, logged here:** (a) The pre-send record is **one journal line, keyed by intent id**, not a sequence number:
    ids are monotonic and never reused (`landing.rs`), so "not below the snapshot's `next_intent_id`" is exact and needs no
    `journal_seq_applied` field in `book.json`; the line's `seq` is for the eye. A torn last line is tolerated and counted, a torn
    earlier line refuses the start (the same rule as a `book.json` that does not parse). (b) The fold does **not** put the nonce
    slot back `InFlight`: the pool is rebuilt at start (synthetic in shadow, read from the chain live) and the chain's value of the
    account decides whether the sent copy can still land; the line carries the slot as the pool held it, for the record. This is
    what the code did before too — `nonces.json` was written and never read back — stated now rather than implied. (c) **Money
    state is never dropped, logs are**: the writer's one FIFO carries snapshots, journal appends and the four logs; a full queue
    makes a state job wait for a slot (counted, `writer_waits`) and drops a log line (counted, `log_lines_dropped` /
    `trigger_log_dropped`); a run with a dropped line is not replay-comparable (`bot/EXIT_CRITERION.md`). The queue holds 8,192
    jobs against a few lines a second, so a drop means a stalled disk, reported, not expected. (d) The paper book moves to its
    own thread with a 65,536-message queue; a dropped message applies the **stream-gap verdict** to every open paper window
    (broken, censored, never priced) at the next message, because an accumulator with a missing trade is not a window the
    study measured. (e) `CoinAddrs` are derived **once per coin at first sight** in the curve cache and re-derived only when the
    stored creator moves or the token program is learnt; the BUY builder refuses a set that does not match its ctx
    (`Refusal::CoinAddrsStale`) rather than sign against the wrong vault. A lane-C launch, whose `CreateEvent` is applied after the
    decision, derives its set once per intent (four loops), never per copy. (f) One shared instruction list per intent, one
    compile + sign per copy (`build_buy_many`): the compiled message is not patched per copy — the account order of a legacy
    message depends on the tip account's position and a patch is a silent way to change signed bytes; `tests/templates_golden.rs`
    stays the byte gate. (g) `paper.open_trigger` moves **after** the send; it reads only the trigger, the curve and the plan, so
    the position is identical. (h) A pre-existing gap fixed on the way: `BookIntent.copy_sigs` in the pre-send record was always
    empty (read from `intent.copies`, which `send_copies` fills after the send); the signatures now come from the signed copies.
    (i) The pinning (`ops.hot_core`) is left as it is; the plan's isolated-core check and complement masks are not built here.

77. **2026-09-30 — Step 3A part 1 (dispatch) built: one hand-off, one task per copy, wire and reply stamps, node1
    reconnect-and-retry inside the copy's own task (`docs/NEXT_SESSION.md` step 3A "dispatch all copies of an intent at once";
    plan `bot/plan_2026-09-30/S2_send_path.md` C3 and the retry of C2). Routine choices, logged here:** (a) The lane's queue is
    the tokio channel itself and the hot path calls its `try_send`: the std `sync_channel` and the `relay-<name>-q` forwarder thread
    are gone (two hand-offs → one). (b) A copy beyond the lane's in-flight bound (`LaneCfg::in_flight`, 8) is **dropped and
    counted** (`in_flight_full`), never queued: eight copies stuck behind a relay that stopped answering mean a dead relay, and a
    copy queued behind them is stale by the time it goes — the same rule the rate bucket applies. (c) The relay runs on **its own
    thread and `current_thread` runtime** (`relay-rt`), not on the two-worker runtime LaserStream decodes on; it drains in-flight
    copies for up to 2 s at shutdown. (d) The three moments per copy (`queued`, `wire`, `reply`) are logged **on both clocks**: the
    process's monotonic clock (the triggers' base, so receive → hand-off → queued → wire → reply is a chain of subtractions) and
    unix ns (the UTC pairs the Helius letter promised). On HTTP the wire stamp is the hand-off to reqwest, taken immediately before
    the POST — reqwest gives no hook at the socket write — so a cold connection's handshake sits inside `rtt_us`; that is the cost
    plan C1 (warm lanes) removes and the before/after comparison the stamp exists for. On QUIC it is the moment before `write_all`.
    `latency_ms` (queue wait + round trip in one number) is replaced by `queue_wait_us` and `rtt_us`; `sent_unix_ns` is renamed
    `queued_unix_ns`; no reader of the relay log existed besides `deploy/scripts/watch_live.sh`, which greps `"accepted"` and is
    unchanged (the trial's relay logs went with the old disk). (e) `CopyRecord.sent_mono_ns` is now the hot path's hand-off stamp
    (the live clock, read immediately before `send_copies`) and the trigger's receive stamp moved to a new `trigger_recv_mono_ns`
    (`#[serde(default)]`); the stamp is taken by the caller and passed in (`landing::SendStamps`), so `landing` still reads no
    clock. Neither field is in the intents line, so replay-clean is untouched. (f) node1: the connection is shared by the lane's
    tasks under an async lock (one connect at a time; a copy waiting on the lock finds the fresh connection); a copy that finds it
    closed — `open_bi` fails, or `write`/`read` report `ConnectionLost` — discards it, reconnects and re-sends **once**, inside the
    same task (`retries`); a reply timeout or a stopped stream is not retried (the relay may well have received the copy) but the
    connection is forgotten as before. A failed connect fails the copy at once and shuts a gate for 1 s, doubling to 30 s, reset by a
    success; a later copy reads the gate and fails at once — **no task sleeps**, where the 2026-09-21 worker slept its backoff inside
    the lane's loop. The 5 s handshake / auth / reply timeouts are the 2026-09-21 values, kept until the box measures node1's round
    trip (plan C2 tightens them; connect-at-start and keep-alive are C2 too). (g) The copies keep the engine's `landing.relays` order;
    fastest-first ordering by path belongs to C4, where the paths exist. (h) The retry rule is a function over three actions
    (`send_with_one_retry`) so it is tested on fakes without a network; the dispatch is tested against a local HTTP stub on
    127.0.0.1 — no relay hostname, no live endpoint, nothing sent. (i) `relay.rs` (768 lines) split into `relay/{mod,http,quic,tests}.rs`
    for the ~900-line rule; `hft-quic-pin` keeps its imports through re-exports.
78. **2026-09-30 — Step 3A part 2 (warm connections) built: Helius Sender pinged at start and after 5 s idle, pooled HTTP
    connections kept, node1 kept alive and connected in the background, Jito left without an application ping.**
    (`docs/NEXT_SESSION.md` step 3A first bullet; plan `bot/plan_2026-09-30/S2_send_path.md` C1 and the connect-at-start /
    keep-alive half of C2; code `bot/src/relay/warm.rs` (new), `http.rs`, `quic.rs`, `mod.rs`; keys on `config.relays.<name>`.)
    (a) **Why.** The trial's sends were 30–80 s apart; reqwest dropped an idle pooled connection after 90 s and nothing pinged,
    so a send could find a cold connection and pay a TCP (+TLS) handshake — one to two round trips of 3.6–3.9 ms — inside the
    send (`docs/NEXT_SESSION.md` "expected effect": 3–8 ms on such sends); node1 connected lazily inside the first send and the
    trial lost every other node1 copy. (b) **The Sender rule is the vendor's.** Helius: "Use connection warming when your
    application has gaps longer than 5 seconds between transactions", with an example that fetches `${endpoint}/ping` every
    5,000 ms and the seven regional `/ping` hosts (`docs/helius_support/VENDOR_FACTS_2026-09-29.md` 4.7; the page re-read
    2026-09-30). Built as: `GET <endpoint host>/ping` once at start (the connection is open before the first intent) and
    whenever the lane has been idle for `warm_after_ms` (default 5,000; a send restarts the idle clock, so a busy lane never
    pings), on the lane's worker as its own task — never awaited in the loop (a job arriving mid-ping is dispatched at once; the
    `select!` is biased to the queue), at most one in flight (a ping due while the previous is still out is skipped and counted),
    never on the hot thread. A ping takes no token from the lane's rate bucket: Sender's 50 TPS is stated for transactions and
    the vendor's own example pings unconditionally. (c) **The pool.** `pool_idle_timeout(None)` — never drop an idle connection
    from our side; one the relay closed is noticed by the pool and replaced at the next request, which pays the handshake inside
    its `rtt_us` — `SO_KEEPALIVE` every `tcp_keepalive_s` (default 15, plan C1), HTTP/1.1 only, so pings and sends reuse one
    connection (the test asserts one accepted connection across four pings and a copy). (d) **Jito: no application ping, by
    decision.** Jito documents 1 request per second per IP per region and nothing cheap on the block-engine host: the only
    documented paths are the JSON-RPC methods (`/api/v1/transactions`; `/api/v1/bundles` with `getTipAccounts` and the rest),
    all under that limit, and its tip-floor GET is on `bundles.jito.wtf`, another host, so it warms nothing. A ping every 5 s
    would spend a fifth of the budget, and a copy inside the second after one would be refused with 429 — a LOST copy, against
    the 3–8 ms a cold handshake costs. Whether a HEAD or a GET on an undocumented path is counted is unknown; the keys exist
    (`ping_path`, `ping_method: "HEAD"`) for the day a probe on the box shows it is not (three HEADs inside one second, then a
    send). The Jito lane still gets (c). The service lane (Helius RPC) likewise has no ping: nothing is documented there and its
    sends are not the entry. (e) **node1.** quinn `keep_alive_interval` = `quic_keep_alive_ms` (default 2,000) under
    `max_idle_timeout` = `quic_idle_timeout_ms` (default 30,000), both the plan's values (C2), not node1's — the effective idle
    timeout is the smaller of the two peers' and node1's is unknown [pending]; the config refuses a keep-alive at or above half
    the idle timeout. The warm action of a QUIC lane is a background connect: at start, and at every idle gap while the lane has
    no live connection (a copy's failed send, the peer's close, an idle timeout), under the same `ConnGate` the copies read (1 s
    doubling to 30 s), holding the connection lock so a copy arriving mid-connect waits for it and finds the fresh connection.
    The reconnect-and-retry inside the send stays the one implementation of 77(f). The 5 s handshake / auth / reply timeouts are
    still the 2026-09-21 values. (f) **On record.** Every warm action that touched the network is a `kind: "ping"` line in
    `relay_log_<stamp>.jsonl` (`intent_id` 0, empty `sig`, `rtt_us` = the ping's round trip, or the connect + auth time on QUIC;
    a lane's first ping carries the cold handshake, the rest are the path's round trip — the before/after that step 2 measures
    on the box; lines from before this date have no `kind` and read as copies) and is counted per lane (`pings`, `ping_failures`,
    `ping_skipped`, `mean_ping_rtt_us`, `last_ping_rtt_us`). One Sender lane at 5 s writes about 17,000 lines (4 MB) a day.
    (g) **Keys, not constants.** `relays.<name>.ping_path`, `ping_method` (GET | HEAD), `warm_after_ms` (floor 1,000),
    `tcp_keepalive_s` (0 = off), `quic_keep_alive_ms` (0 = off), `quic_idle_timeout_ms` (floor 1,000), each defaulting to the value
    above (`config.rs` constants carrying their citations) and set explicitly in every config file that carries the endpoints.
    Nothing that moves money changed: no tip, fee, limit or guard reference is touched. (h) Tested without a network: the local
    HTTP stub counts pings and accepted connections and can hold a ping for 200 ms (the never-delays rule), and a QUIC lane
    with no UUID exercises the warm connect and its gate.

79. **2026-09-30 — Step 3A part 3 (the buy burst) built: four to six paths per BUY under one nonce, each with its own relay,
    variant, tip and priority from an engine table; the Sender region chosen per slot from a leader → region map.**
    (`docs/NEXT_SESSION.md` step 3A bullets 3–4; plan `bot/plan_2026-09-30/S2_send_path.md` C4 + C5, simplified; code
    `bot/src/burst.rs` (new), `bot/src/leader_map.rs` (new), `bot/src/relay/wire.rs` (new), `landing.rs`, `templates/buy.rs`,
    `runtime/{mod,build,lines}.rs`, `relay/{mod,http}.rs`, `config.rs`, `engine_json.rs`, `frame.rs`, `ingest/mod.rs`,
    `streams/rpc.rs`, `main.rs`; the table in every `bot/engine/FINAL_MATH_ENGINE_*.json`; `bot/scripts/ops/leader_regions.py`;
    `deploy/systemd/hft-leader-regions.{service,timer}`; `bot/config.burst.json`.)
    (a) **Why.** Until now a BUY was one copy per engine relay, all identical but the tip account, and `check_copy` refused a
    differing priority by design — three lanes, one bid. The target's placed wins came through node1 24%, a tipless
    high-priority lane 23%, Jito bundles 16%, Sender 11% (`RESULT_target_copies.md`; CLAUDE.md §4): no relay wins more than a
    quarter, so the lever is several independent paths per intent, each carrying the fee its relay expects, all under the
    intent's one durable nonce so at most one lands and the intent's cost is the largest single path's bid, never the sum.
    (b) **The path is the unit.** The engine's new `landing.burst.buy` table names each path's relay, variant (`sender_max`,
    `sender_swqos`, `quic`, `jito_bundle`, `plain`), region (a Sender code or `leader`), `tip_lamports`, `priority_multiplier`
    against the file's rung (`landing.priority_fee_lamports.buy`) and `priority_floor_lamports`; `max_bid_lamports` bounds the
    largest single path's tip + priority; `derivation` is required and states the source. `burst::BurstTable::parse` checks the
    shape (unique paths, known variants and regions, `leader` only on Sender Max, a plain path with tip 0 and a tipped one with
    a tip, the first path tipped because its record is the intent's), `BurstPlan::resolve` the money rules against the config
    (each relay present and on the variant's protocol; live: endpoints, `bundle_endpoint` for a bundle, tips at or above
    `min_tip_lamports` / `min_tip_swqos_lamports`, Sender priorities at or above `min_priority_fee_lamports`, tip accounts on
    every tipped relay) and the bar. A malformed table is a fatal engine error; `landing.burst_buys` with no table is refused at
    start; the shipped configs keep `burst_buys` off, so nothing they send changed.
    (c) **The numbers, and what is NOT scaled.** From his 728 placed copy-lane fills: node1 178 wins at cu_price p50 43.96M
    µlamports/CU + a flat 1.1M tip; tipless 165 at 564M/CU; Jito 114 at 0 priority + tip p50 103M; Sender 78 at 0 priority
    (p90 9.3M) + tip p50 31.24M. Multipliers 1.0 on node1, both Sender Max copies, SWQoS and the plain copy (the rung already
    is his all-relay p50 at L1 and his node1 p50 at L2), 0.0 on the bundle (his Jito wins bid no priority; the auction ranks by
    tip). Tips: 1.1M — his flat tip and the engine's `tips.buy` — on every tipped relay; 5,000 on SWQoS-only (Sender's stated
    minimum for that tier, VENDOR_FACTS 4.3); 0 on the plain path. Floors 10,000 on the Sender variants (Helius's recommended
    minimum, 4.6) so the copies stay valid at v2's rung of 0. His Sender and Jito tips sit on 2.74 SOL mean positions and are
    not divided by that mean (the plan's per-SOL join is pending); his tipless cu_price (12.8× his node1 winners) is
    unaffordable under the bar at any rung, so the plain path carries the rung and is expected to win uncontested slots only.
    Bar 0.01 SOL (`PLACEMENT_LEVERS.md` §5 row 10): L2's costliest path is 9.0M lamports (node1: 1.1M + 7.9M), L1's 2.9M.
    The contention ladder (about 1 / 8 / 17 / 36 by rivals at a flat tip) and per-SOL scaling wait for step 3B's fee rule.
    (d) **Lanes.** A lane is now keyed by lane name: the relay's own (`helius_sender_fra`, `jito_fra`, `node1_fra`,
    `helius_rpc`) or a variant beside it — `<relay>/swqos` (the endpoint with `?swqos_only=true`; a Sender key joins with `&`),
    `<relay>/bundle` (`relays.jito_fra.bundle_endpoint`, JSON-RPC `sendBundle`, `params [[tx_b64], {"encoding": "base64"}]`,
    the copy's own Jito tip transfer is the bundle's tip, `result` = the bundle id) — and the regional `helius_sender_<region>`
    relays the config declares. `relay::wire::lanes_from_config` builds them (moved out of `main.rs`): the engine relays
    (sells, and buys without the burst), the burst's, the service lane. The plain path rides the service lane
    (`helius_rpc`, `sendTransaction`, `skipPreflight`, the Helius key): a priority fee and no tip instruction at all, so
    `templates::build_buy_copies` takes per-copy `CopyFees { priority, tip: Option }` — a copy without a tip has no `Role::Tip`,
    and `landing::check_copy` accepts a map that is the intent's without its Tip role only for a `tipless` target; every
    copy's `SetComputeUnitPrice` must equal `ceil(target priority × 1e6 / its CU limit)` (`PriorityMismatch` otherwise), the
    tip check is unchanged. Sells are untouched: one copy per `landing.relays` entry at the sell rung.
    (e) **The region per slot.** `bot/scripts/ops/leader_regions.py` (daily timer): `getClusterNodes` TPU IPs → a local
    geolocation cache (an IP, or another of its /24) → ipinfo.io for the rest (`IPINFO_TOKEN` from `scorer/.env`, never
    printed) → the nearest of the seven Sender cities by great-circle distance → `leader_regions.json` (identity → code, with
    `generated_at`, counts and a debug CSV; unknown stays unknown). `main` reads it (`landing.leader_map_path`) at start and
    on every mtime change and pushes it into the stream as a kind-4 `Control::LeaderRegions` record — the record installs it,
    live and on replay, so the region a copy went to is reproducible from the frames. The runtime asks `getSlotLeaders`
    (new in the closed RPC set; 1 credit) every `landing.slot_leaders_refresh_s` (30) for `slot_leaders_limit` (200) slots
    ahead, on the record clock from the ops tick, shadow included when a path follows the leader (the chain reader is
    spawned for it); the reply is a kind-5 record; `SlotRegions` joins window and map into one `Vec<Option<Region>>`, and
    the hot path's read is `region_for(trigger slot + leader_slot_offset)` — a subtraction, a bounds check, an index. The
    leader path goes to `helius_sender_<region>` when the config has that lane, else falls back to its own relay (fra), and
    is dropped when it resolves to the lane the fixed fra copy already uses (two copies with one lane, tip account and
    priority would be one signature); all three counted (`leader_region_used`, `_fallback`, `_dropped`). Whether Sender
    already routes by leader stays 4.12/6.5 [unknown]: the fixed `sender_max_fra` copy stays in the burst so the live run
    compares the two inside one intent.
    (f) **On record.** `CopyRecord`, `ShadowSendRecord` and the intents line's `CopyLine` gain `path`, `region`,
    `priority_fee_lamports` (appended; old lines parse with them empty / 0). `RelayTarget` carries them plus `tipless`;
    `relay_targets` takes the priority as a parameter (sells: the sell rung). `fixed_cost_lamports` uses the plan's max bid.
    (g) **Keys, not constants.** Config: `relays.<name>.bundle_endpoint`, `min_tip_swqos_lamports`, `min_priority_fee_lamports`
    (set on every config that carries endpoints, with `_source`); `landing.burst_buys` (default false), `leader_map_path`,
    `leader_slot_offset` (1, ≤ 64), `slot_leaders_refresh_s` (30, ≥ 5), `slot_leaders_limit` (200, 1..=5000); the burst's
    relay names are allowed beside the engine's list (`validate_relays_with`). Every fee, floor and bar is in the engine table.
    `bot/config.burst.json` is the live burst config (L1, the seven regional Sender lanes, the map path) — it runs only with
    the `live` feature, on the user's approval, after the box's shadow run and the SVM harness.
    (h) **Left for the box.** Jito's 1 req/s/IP is shared by the sells' `jito_fra` lane and the `jito_fra/bundle` lane
    (two buckets: a sell and a buy inside one second can 429 one of them, as a buy and a sell on one lane could before);
    node1's raised quota is the user's ask (config `rate_limit_tps`); the shadow baseline is no longer byte-identical to the
    archived one (six copy lines per buy, three new fields) — a new baseline is the box's first shadow run; the plan's
    per-SOL join of his fills is pending; nothing measured on a box yet.

80. **2026-09-30 — Step 3B (the transaction) built: buys and curve sells can go out as the v1 envelope (buys do by
    default), the compute-unit limits are 1.33 × the measured use, the v1 loaded-data limit is measured and written per
    token program, and the priority-fee rule is plumbed in OFF.** (`docs/NEXT_SESSION.md` step 3B; plan
    `bot/plan_2026-09-30/S3_transaction_guard_parity.md` §1, route B taken directly; code `bot/src/fee_rule.rs` (new),
    `bot/scripts/analysis/loaded_data_size.py` (new), `templates/{mod,sell,buy}.rs`, `landing.rs`, `burst.rs`,
    `runtime/{mod,build,lines}.rs`, `engine_json.rs`, `config.rs`, `list.rs`, `decide.rs`, `streams/rpc.rs`,
    `ingest/mod.rs`, `main.rs`; the six `bot/engine/FINAL_MATH_ENGINE_*.json`.)
    (a) **Envelope.** Config `landing.envelope = "v1" | "legacy"` (default `v1`) for every BUY copy and
    `landing.sell_envelope` (default `legacy`) for the curve SELL; `v0` cannot be named. The v1 form drops the two
    ComputeBudget instructions into the message's `TransactionConfig` (CU limit, the absolute priority fee, the
    loaded-data limit): the buy is 1,071 B instead of 1,097 (1,138 vs 1,164 guarded). Why v1 by default: the target
    sends ~80% v1 since 2026-09-16 15:00 UTC (`docs/TARGET_WALLET.md:169`; 4,509 v1 rows in the complete decode), the
    message is smaller, and only v1 carries the loaded-data limit that cuts the cost-model term (below). [pending]:
    nothing in the tree records OUR relays accepting a v1 transaction — the box's first probe checks each lane, and
    `legacy` is one config key away. The AMM sell stays legacy (no landed AMM sell of ours to measure). The every-50th
    v1 second record is kept only when the sent form is legacy; its limit is the engine's key or, absent, the harness's
    64 MiB (a record that is never sent); the old `PUMP_PROGRAMDATA_BYTES + 10,240` guess is gone. A sent v1 copy
    always takes the engine's key: a config that selects v1 on an engine without it is refused at start by name
    (`EngineConfig::check_envelopes`, run and `check-config`), and the builder refuses the copy
    (`Refusal::V1LoadedDataLimitUnset`, kept). The copy check reads a v1 copy's fee from its config
    (`PriorityMismatch` otherwise) and refuses unset limits (`CopyMismatch::V1LimitsUnset`).
    (b) **CU limits.** `cu_limit_buy` 140,000 → **105,000**, `cu_limit_sell` 108,000 → **81,000**, `cu_limit_amm_sell`
    169,000 → **127,000** in every engine file (`cu_limit_note` beside them). Rule: `program/SPEC_CORE.md` §6 — 1.33 ×
    the harness's measured whole transaction (BUY 78,342 guarded, SELL 60,774, MIGRATED SELL 95,173), rounded up to the
    next 1,000, never below the measured p99. Cross-checked on our landed trial transactions rebuilt from the chain
    (`docs/helius_support/chain_examples_txcache.json`): 77 landed buys p50 73,831, p99 85,824 (×1.22 under the limit);
    76 landed sells max 71,247 (×1.14); the one migrated sell 89,172 (×1.42). A 15% margin on the harness figure
    (90,093) would clear the trial's max buy by 1% — too tight; the target's own margin is 34% (97,290 on a 72,624
    p50). The priority fee is charged on the limit, so the same lamports buy 33% more priority per CU on the buy.
    (c) **Loaded-data limit** (`landing.loaded_data_limit_buy` / `_sell`, `{token, token22, derivation}`).
    `bot/scripts/analysis/loaded_data_size.py` (SIMD-0186 reading: Σ (data + 64) over the message's distinct keys +
    (programdata + 64) per upgradeable program; absent account = 64) on our landed trial transactions, 35 RPC calls,
    results `bot/plan_2026-09-30/loaded_data_size.{json,md}`: Token-2022 buy **12,856,326 B** measured on 20 buys
    (pump programdata 10,485,760; Token-2022 programdata 1,382,061; pump fee program 948,989; ours 24,621) → +64 KiB
    margin, up to the next 32 KiB = **12,943,360** (cost-model term 3,160 CU against 16,384 at the legacy 64 MiB
    default); legacy Token **11,665,408** by the swap estimate (0 of 252 trial buys were on a legacy-Token coin:
    Token-2022's program + programdata out, Tokenkeg's 36 B + 108,645 B programdata in, ATA 182 → 165) — verify on the
    first landed legacy-Token buy. Sells: the measured Token-2022 sell_keep loads 12,849,206 → the same 12,943,360;
    token 11,665,408 by the swap. With CU 105,000 the buy's cost-model total falls from ≈ 160k (140,000 + 16,384 + …) to
    ≈ 112k: about +43% priority for the same lamports (plan S3 §1.1).
    (d) **Priority-fee rule** (`landing.priority_fee_rule`, `bot/src/fee_rule.rs`), **OFF in every shipped file** — the
    bid is the flat rung exactly, byte-identical lines. ON: `fee = clamp(rung, base × premium[tercile], cap)`, base =
    Helius `getPriorityFeeEstimate` (accountKeys = the pump program — a lane-C coin has no fee history and a per-trigger
    fetch would miss the slot; level `high` = the 75th percentile over 150 slots; polled every
    `landing.fee_estimate_poll_ms` (2 s) from the ops tick as a kind-5 record, so a replay reads the same value; ignored
    past `estimate_max_age_ms` 3,000) × the buy's CU limit, else the rung; premium by the lead's contention tercile
    (`bot_hints.contention_tercile`, parsed when present — the scorer does not emit it yet, its own repo; absent =
    `unknown_tercile` low): low 1.0 / mid 1.2 / high 2.5 from his landed bid by rivals (decision 72(a): 1.30M / 10.38M /
    21.92M / 47.36M µlamports per CU at 0 / 1 / 2–3 / 4+ others = 0.13M / 1.01M / 2.13M / 4.61M lamports on his limit,
    against the L1 rung 1.8M), PROVISIONAL until the per-tercile join of his fills; cap 8,800,000 = the burst bar less
    the 1.1M tip, checked against `landing.burst` at load; the burst's paths are re-priced at the rule's fee by their
    own multipliers and floors. The intent line gains `fee_source`, `estimate_micro_per_cu`, `estimate_age_ms`,
    `contention_tercile`, written only while the rule is on. Sells stay on the flat sell rung. The new
    `RpcMethod::GetPriorityFeeEstimate` is the tenth read of the closed set; its credit price is assumed 1 like the
    other reads [open: Helius's pricing page could not be fetched on 2026-09-30].
    (e) **Left open.** Relay acceptance of v1 per lane [pending, the first box probe]; the legacy-Token loaded-data
    figure is an estimate; the fee rule's premiums are provisional and the rule is off; the scorer's
    `contention_tercile` hint; the 1,071-vs-1,072 v1 byte (SPEC.md:889, the box's sync test); the classifier has no
    arm for a transaction-level `MaxLoadedAccountsDataSizeExceeded` (a landed v1 copy that fails so would surface as
    a failed copy with that name in `error_code`, not as the level-4 alarm the plan sketched).
81. **2026-09-30 — Step 3E (the per-lead guard) plumbed in, OFF: the buy's reference price can count the lead's own side
    wallets and, on the most-contested third of leads, one stranger ahead; every number is an engine block
    (`landing.guard_rule`), the switch is a config key (`landing.guard_rule = "tight" | "per_lead"`, `tight` in every
    shipped config = today's floor to the byte), and `per_lead` is not to be set on a run that spends SOL before the
    archive replay matches the study's P2 rows.** (`docs/NEXT_SESSION.md` step 3E bullet 2; plan
    `bot/plan_2026-09-30/S3_transaction_guard_parity.md` §2; code `bot/src/guard_rule.rs` (new), `templates/mod.rs`
    (`price_buy_with_reference`), `engine_json.rs`, `config.rs`, `list.rs`, `decide.rs`, `runtime/{mod,build,lines,live}.rs`,
    `main.rs`; the six `bot/engine/FINAL_MATH_ENGINE_*.json`; workflow step I7-guard-plumbing.)
    (a) **The rule.** The slippage floor (`buy_slippage_bps` under the quote) is the position guard: a copy behind a
    real buyer reverts (`6042`) instead of filling. Under `per_lead` the quote and the floor are set behind (i) the
    lead's side wallets — the registry's `side_sol_p50`, capped at `side_cap_sol` 5.0 (the 2026-09-22 config default;
    the lane-wide side run is 3 wallets / 4.28 SOL p50, 4.5 on the good class, `BOT_HINTS_DEF`) — and then (ii)
    `admit_strangers[tercile]` strangers, each at the lead's `expected_g_sol_p50` capped at `stranger_cap_sol` 5.0 (=
    the side cap: a stranger can never open the floor wider than the lead's own run); `admit_strangers` is low 0 / mid
    0 / high 1. Both projections are one `project_exact_sol_in` step each on the reserves; 0 and 0 is `price_buy`
    exactly (`templates::tests::strangers_zero_is_price_buy_with_side`, `runtime::tests::guard_rule_tight_builds_todays_bytes`:
    the same `unsigned_hash` whether the lead carries every hint or none, and under `per_lead` on a bare block).
    (b) **Why high only.** `RESULT_arrival_by_tercile.md` (hot lane W, 1 SOL, flip, second half by the lead's first-half
    contention tercile): on high, P2 (one stranger admitted) fills 0.94 of sends for +0.1379 ± 0.0044 per send at index
    gap 5 against P1's 0.74 / +0.1063 ± 0.0037 (net per SOL filled +0.146 vs +0.143), and 0.59 / +0.0505 against 0.38
    / +0.0337 at gap 64; `RESULT_heldout_arrival_sight.md`: the high tercile's held-out position-2 flip is +0.1168 ±
    0.0046 per SOL (n 3,136), above the +0.081 bar, while mid's +0.0620 and low's +0.0210 are under it.
    (c) **The contention measure is the scorer's, not a proxy.** `bot_hints.contention_tercile` (preferred) or
    `contention_share` through the engine's `tercile_bounds` (mid ≥ 0.62, high ≥ 0.80, the study's first-half ranges);
    both are required scorer exports it does not emit yet (`bot/facts/scorer_changes.md` §14, its own repo). A lead
    with neither is `unknown` and never widened; `first_gap_p50` is deliberately not used as a stand-in. One tercile per
    lead feeds both the fee rule's premium and the guard (`IntentPlan.contention`, `guard_rule::resolve_tercile`).
    (d) **The stranger's size is a proxy, and that is the gate's point.** The study's P2 priced the actual second buyer;
    the bot can only know the lead's median non-affiliated inflow (`expected_g_sol_p50`). Whether that reproduces the
    P2 rows is exactly what the archive replay decides; until it does, the rule stays off.
    (e) **What moved out of the config.** `landing.side_volume_from_registry` / `side_volume_cap_sol` (2026-09-22) were
    a money rule in the config (CLAUDE.md §3.3); they are deleted and a config that still carries them is refused by
    name (`deny_unknown_fields`). `config.live_preconf.json`'s side-only projection at a 2 SOL cap is reproduced by
    neither mode (per_lead's cap is the engine's 5 SOL and it admits a stranger on high); that file is history and now
    says `tight`. `per_lead` on an engine without the block is refused at start by name (`check_guard_mode`: run,
    replay, `check-config`). The on-chain `guard` (0x01) is unchanged. The decision line gains
    `strangers_sol_lamports`, `strangers_admitted`, `guard_tercile` only under `per_lead`; the live `buy_landed` line
    gains `strangers_sol_lamports` only when it is non-zero — `tight` runs write the same lines as before.
    (f) **The gate, in words.** Copy the needed archive slices to the box, run the decision replay with
    `landing.guard_rule = "per_lead"` on the study's list with the scorer's terciles, and compare fill share and EV per
    send per tercile and gap with the P2 rows within one SE, with no change on low and mid. Pass → the user sets
    `per_lead` and this list logs it; fail → the stranger-size source is wrong and the rule stays off.

82. **2026-09-30 — The review of step 3 (fourteen findings, all applied; the routine decisions taken while fixing them).** The
    review's must-fix and should-fix items are in `bot/BUILD_LOG.md` (this date, "Review fixes"); every decision below is
    routine under CLAUDE.md §7 (no SOL, no deploy, no key, nothing under `research/`) and is logged here so it is not lost.
    The workflow that ran the fixes asked for this list as "decision 75"; 75 is step 3C's entry, so this is 82. The routine
    decisions of the day the workflow also named — the envelope default, the CU and loaded-data derivations, the burst
    table's derivation, the guard rule off by default, node1's stream removed — are 75–81; only the envelope default changes
    here (d).
    (a) **The journal is emptied only behind a snapshot that landed** (`bot/src/writer.rs` `snapshot_ok`, `runtime/mod.rs`
    `checkpoint`). Reason: SPEC §7.6's crash rule says an intent is on the disk before its first copy is sent; with an
    unconditional truncation a full disk or a read-only `out_dir` failed the 200 KB snapshot while `set_len(0)` on the open
    journal still succeeded, and the intents whose only durable copy was the journal were gone. Now the writer skips the
    truncation when the last `book.json` write failed (counted, `journal_truncate_skipped`) and the checkpoint queues none when
    the book could not be serialised or queued (`journal_truncate_not_queued`); the next good snapshot's truncation empties the
    file. Before step 3D a failed whole-book write destroyed nothing; this restores that property.
    (b) **The leader copy always signs its own bytes** (`bot/src/burst.rs` `burst_targets`), and **two copies of one
    signature are refused before the send** (`bot/src/landing.rs` `CopyMismatch::DuplicateSignature`). Reason: the shipped
    `config.burst.json` gives every regional Sender relay the same ten tip accounts, both Sender Max paths rotate by the same
    intent id at the same tip and multiplier, and ed25519 is deterministic — with the leader outside fra the two copies were one
    transaction under two lanes: the landing report could not say which lane landed it, and a refusal of either lane marked
    both refused (`live_copies`). The leader copy now takes the next account of its lane's list (the same Helius tip amount;
    a one-entry list drops the copy, counted `leader_dropped`). Two shadow placeholder copies are exempt from the refusal (one
    placeholder account makes every tipped copy of a relay-per-copy intent the same bytes by construction, and none is ever
    sent). **Found on the way:** a refused batch left its nonce lease in flight and its journaled intent `built`, so four
    refusals emptied the pool; `build.rs` now returns the lease, closes the intent as dead and journals that
    (`a_refused_batch_returns_the_nonce_and_closes_the_intent`).
    (c) **One rate bucket per config relay, shared by its lanes** (`bot/src/relay/mod.rs`). Reason: Jito documents 1 request/s
    per IP, and the sells' `jito_fra` lane and the burst's `jito_fra/bundle` lane are one IP to the block engine — two buckets
    let a buy burst and a sell inside one second put two requests there and lose the sell to a 429; the nine Sender lanes
    likewise share Sender's one limit. The lock is held for the token arithmetic only.
    (d) **`landing.envelope` defaults to `legacy`, the shipped configs select it, and v1 is gated per relay** (`bot/src/config.rs`
    `Envelope`, `RelayCfg.accepts_v1` / `accepts_v1_source`; `bot/src/relay/wire.rs` `lanes_from_config`; `config.json`,
    `config.live.json`, `config.burst.json`). Reason: no relay's acceptance of a version-1 transaction is recorded anywhere
    (BUILD_LOG 3B, left open); Helius Sender's mandatory priority fee sits in a v1 message's config, not in the
    `SetComputeUnitPrice` instruction a relay may look for; a default of v1 risked the trial's own Sender lane refusing every
    copy of the first live run, visible only in `relay_log`. A live run that selects v1 through a lane whose relay lacks
    `accepts_v1: true` is refused at start by relay name. The per-lane probe on the box (a stale-nonce copy, no SOL) fills the
    keys with their source; then the configs flip. Decision 80's v1 measurements stand; only the default moves.
    (e) **The closed nonce accounts are out of every config** (`config.burst.json`, `config.live.json`, `config.live_preconf.json`,
    `config.probe.json`, `config.probe_L2.json`, `config.probe_preconf.json`: `keys.nonce_pool = []` with a `keys._comment`, a
    new free-text field). Reason: the four accounts were closed on 2026-09-22 (STATUS_LOG) and the configs said they existed;
    a live run refuses an empty pool (`LiveKeysIncomplete`), so nothing starts by accident. Runbook §12 gains step (0):
    `deploy/scripts/create_nonces.sh 4 --yes` on the new server with the new hot key, then the pubkeys from
    `~/.config/hft/keys/nonces/pool.json`. The shipped-config test now globs every `config*.json` (eleven) and asserts legacy
    envelopes and empty pools.
    (f) **`chain_examples.py` logs only an exception's class name**, and the three Helius-support caches are in `.gitignore`.
    Reason: requests' transport errors carry the request URL, which holds the Helius key, and the log sits in the folder
    prepared for Helius; `loaded_data_size.py` already did this. The existing log holds no key (checked).
    (g) **The runtime-level leader-region path has a test** (`the_leader_copy_follows_the_slot_leader_window_joined_with_the_map`:
    the kind-5 ask, the `LeaderRegions` control record, the reply, the leader copy's lane and its own signature, the fallback and
    dropped counters) and `recorder_roundtrip_all_kinds` pins the record's serde shape; SPEC §3.2 / §3.5 / §9.5 / §9.6 / §10 now
    agree with the code (ten RPC methods, the three-set relay rule, the start-time refusals, the binding test names per step);
    NEXT_SESSION marks every step-3 bullet; STATUS_LOG and CLAUDE.md say step 3 is built on the laptop and unrun.
    (h) One pre-existing clippy lint (`manual_contains`, `bot/src/list.rs:266`) was fixed mechanically so `-D warnings` passes.

83. **2026-10-01 — The all-regions burst for the measurement phase, and node1's rotated certificate.** The user asked for
    copies to every Helius Sender region, node1 region and Jito region, with the cost and the expected gain stated first.
    (a) *Cost:* an extra copy costs nothing on chain unless it wins (one nonce per intent; losers fail validation unpaid), and
    the relays charge no credits at our quotas, so the intent's cost stays the single winner's tip and priority; what a copy
    spends is quota (Sender 50 TPS, node1 5 TPS shared by its regions, Jito 1/s per IP per region). (b) *Gain:* none on
    Frankfurt-led slots (42% of the trial's), a few ms on Amsterdam/London (34%), up to low tens on far leaders (23%); the
    purpose is the measurement — which region's copy wins per leader — then pruning. (c) *Built, config and engine only:*
    `bot/config.burst.json` gains `jito_ams`, `jito_lon`, `jito_ny` (Jito's regional block engines, each its own bucket) and
    `node1_ams` (ams.node1.me:16666, pinned today); every regional relay's tip list is a rotation of the shared list so the
    copies of one intent differ in bytes (`burst_targets` takes `list[intent_id % n]`, and identical bytes would be refused
    as a duplicate signature). The engine table `landing.burst.buy` in all six engine files becomes 15 paths in send order:
    node1 fra, Sender Max fra, Sender SWQoS, Jito bundle fra, Sender Max ams/lon/ewr/slc/sg/tyo, node1 ams, Jito bundles
    ams/lon/ny, plain tipless; the leader-region path is removed (every region is now a fixed copy, so it would be dropped as
    a duplicate lane on every intent); bids unchanged (1.1M tip, 1.0× rung), `max_bid_lamports` unchanged. The live and probe
    configs keep their three-lane shape; only `config.burst.json` carries the burst. (d) *Found on the way:* node1 rotated its
    Frankfurt certificate since 2026-09-22 — the pin in every config (`70ca09e1…`) no longer matched (`hft-quic-pin` today:
    `1c674d98…`); every node1 copy would have failed the handshake. All nine configs carry the new pin (four had none);
    the Amsterdam, London and New York pins were taken today and recorded in `config.burst.json`'s `node1_ams._source`.
    Rule: re-probe node1's pins before every run. (e) *Open:* whether node1's 5 TPS is per account or per region (asked of
    the user to ask node1); whether a Jito HEAD counts against its 1/s (a box probe); the path count is 15 — about 0.75 ms of
    signing per intent on the hot thread, to be pruned after the first measured round.

84. **2026-10-01 — Maximum copies per relay for the measurement phase: the leader path as a second Sender copy, node1 to all
    five hosts, Jito bundles in all seven regions (the user's design).** (a) *The leader path stays, as a second copy.* The user:
    the Helius leader-region copy should exist beside the seven fixed regional copies, so the leader's region gets two Sender
    copies and the faster executes. Built as a per-path table key `on_shared_lane`: `"drop"` (the 2026-09-30 rule, the default:
    a leader copy on a lane a fixed copy already uses is not sent — right for a relay with a per-region quota) or
    `"second_copy"` (sent on the next tip account no fixed copy signs with; dropped only when no distinct account remains;
    valid on a `leader` path only). The shipped table sets `second_copy` on `sender_max_leader` (Sender's 50 TPS carries it).
    (b) *node1:* all five hosts (fra, ams, lon, ny, fra2 — the second Frankfurt host on another network) at **1 TPS each**,
    because the bot buckets per config relay and the account quota is 5 TPS: one copy per host per second, a second intent in
    the same second loses its node1 copies after Frankfurt's. Raise per relay only if node1 confirms a per-region quota (the
    user asks). Pins taken today for all five with `hft-quic-pin`; node1 had rotated Frankfurt's since 2026-09-22 (DECISIONS 83).
    (c) *Jito: bundles only, one per region, all seven regions* (amsterdam, frankfurt, london, ny, slc, singapore, tokyo as
    `jito_<code>` relays, each its own 1/s bucket). A plain send and a bundle to one region in one second is a 429 for one of
    them, and the bundle is the path whose misses cost nothing; the plain Jito send stays for sells (`landing.relays`).
    (d) *What the Helius leader path does not do:* Sender routes a copy over Helius's own pathways (its staked connections,
    Jito, Harmonic, Rakurai, …) and pays those pathways' tips itself from our Sender tip (VENDOR_FACTS 4.2, 4.9); it never
    reaches node1, Nozomi or bloXroute, so each of those needs its own lane and tip in its own copy — free under the nonce.
    (e) *Nozomi and bloXroute:* to be added when the user provides the API key / auth header, endpoints and tip accounts
    (Nozomi fits the JSON-RPC lane; bloXroute's submit API needs a small wire addition). (f) *Shape:* 22 paths per intent in
    send order (table derivation), about 1.1 ms of signing on the hot thread; the leader map's `getSlotLeaders` asks stay on;
    prune after the first measured round. Tests: `a_second_copy_leader_path_doubles_the_leaders_region`; the shipped-table test
    pins the 22 paths and 20 relays. Config: `bot/config.burst.json` (20 relays). Nothing spent, nothing committed.

85. **2026-10-02 — Nozomi (Temporal) built as a buy relay in all nine regions, from its own documentation and the user's
    account facts.** The user handed the API key (5 requests/s per region, 0.001 SOL minimum tip, 9 regions, 17 tip accounts)
    and asked for the relay to be built from `dashboard.nozomi.temporal.xyz/docs`; the docs live at `use.temporal.xyz/nozomi/*`
    and were read 2026-10-02 (`docs/RELAY_FACTS.md`, every fact with its page). (a) *Key:* `NOZOMI_API_KEY` in the ignored env
    file the bot already reads for node1's UUID (`scorer/.env`, outside this repository); sent as `?c=<key>`; never in a config
    or a log (the lane's redaction replaces the key's value). (b) *Wire:* Nozomi's API v2 — `POST <host>/api/sendTransaction2`
    with the base64 transaction as `text/plain`, `200` empty on success, no signature returned (we have ours) — their lowest
    overhead form; a new `RpcWire::NozomiV2` in `bot/src/relay/`, lane kind `Nozomi` on any `nozomi_*` relay. (c) *Variant:*
    `nozomi` in the burst table: tipped (≥ 0.001 SOL to one of the 17 accounts, rotated per region), priority at the rung
    (Nozomi: put the bid in the tip; a priority fee is "evaluated per compute unit", which our sized CU limit respects).
    (d) *Config:* nine `nozomi_<region>` relays on the DIRECT hosts (`fra2`, `ams1`, `lon1`, `ewr1`, `pit1`, `ash1`, `lax1`,
    `tyo1`, `sgp1` `.nozomi.temporal.xyz`; the Cloudflare-fronted hosts add a proxy hop), 5 TPS each (= the per-region quota),
    `GET /ping` after 30 s idle (their idle timeout is 65 s). (e) *Table:* 31 paths; Nozomi Frankfurt sixth (his Nozomi copies
    carried 8% of his wins, after node1, tipless, Jito and Sender), Nozomi ams/lon/ewr after the Sender regionals, the five
    American and Asian hosts after node1's. (f) *Open:* Nozomi's troubleshooting page lists "durable nonce usage (may reduce
    landing on some paths)" — whether our nonce copies land through Nozomi as well as blockhash copies is a box measurement;
    Nozomi says it cross-forwards between regions and that endpoint choice by leader is unnecessary, so after the measurement
    the nine may prune to two or three; Nozomi bundles (`/api/sendBundle`, atomic, block-builder paths) and its QUIC client are
    not built. Tests: `a_nozomi_lane_posts_api_v2_with_its_key_param`; the shipped-table test pins 31 paths and 29 relays.

86. **2026-10-02 — bloXroute's Solana Trader API built as a buy relay, one region in the table until the account's credit tier is
    known.** From `docs.bloxroute.com/solana/trader-api/*` read today (`docs/RELAY_FACTS.md`). (a) *Wire:* the plain-text submit —
    `POST <host>/api/v2/submit-plain-text?skipPreFlight=true&frontRunningProtection=false&useStakedRPCs=true&submitProtection=low`
    with the base64 transaction as `text/plain`, `{"signature": …}` back — the options their "best performance" page names as
    the fastest; `RpcWire::BloxrouteText`, lane kind `Bloxroute` on any `bloxroute_*` relay. (b) *Authorization:* the account's
    string in the `Authorization` header from `BLOXROUTE_AUTH_HEADER` in the ignored env file; never in a URL or a config; the
    lane's redaction replaces its value. HTTPS kept although bloXroute suggests plain HTTP for speed: a billing credential must
    not cross the internet in clear, and with the warm connection TLS costs microseconds per send. (c) *The portal's "Setup
    Instructions"* (certificate and secret hash under `external_gateway/registration_only`) are the mTLS credentials for their
    QUIC path and for running a BDN gateway; the Cloud API over HTTP needs only the header, so they are not used today — the
    QUIC path (raw bytes, datagrams) is a later candidate and would need the two `.pem` files on the box. (d) *Tip:* 17 wallets
    rotated per region, 1.1M lamports (≥ the 0.001 SOL minimum that `useStakedRPCs` requires). (e) *Quota:* credits per ACCOUNT
    per minute (Introductory 60, Enterprise 660, Enterprise-Elite 3,060; 1 per submit), not per region, so the number of
    bloXroute copies per intent is the tier's decision: one path (`bloxroute_germany`, after Nozomi Frankfurt, his bloom
    share being 5.5%) until the user says the tier; six relays are configured (germany, global, amsterdam, uk, ny, tokyo) at a
    placeholder 1 TPS each. (f) *Keep-alive:* they ask for warm connections every 30 s and document no ping path; `HEAD /` after
    30 s idle, with the header. (g) *Not built:* bundles (`submit-batch`, atomic ≤ 4), the QUIC SDK. Tests:
    `a_bloxroute_lane_posts_plain_text_with_the_authorization_header`; the shipped-table test pins 32 paths and 30 relays.

87. **2026-10-02 — bloXroute's budget measured and modelled: one shared bucket of 60 copies per calendar minute, three paths.**
    The user handed the authorization string (stored in `scorer/.env` only) and asked for the free account's credits to be checked
    and the lane sized to them. (a) *Measured:* `GET /api/v2/rate-limit` on uk and ny with the header → `limit 60`, interval
    60 seconds, `tier ""` (the free Introductory tier), `count 0`; the docs: a fixed clock-minute window, 1 credit per submit,
    per account across all regions. (b) *Model:* two relay keys — `rate_limit_group` (relays sharing one provider budget share
    one bucket) and `rate_limit_per_minute` (a fixed clock-minute counter, reset at the minute boundary, replacing the
    per-second bucket) — `Bucket::Window` beside `Bucket::Rate` in `relay/mod.rs`; the bucket map is keyed by the group when a
    relay names one. All six bloXroute relays: group `bloxroute`, 60 per minute, no per-second limit. (c) *Table:* three bloXroute
    paths per intent (germany after Nozomi Frankfurt; global and amsterdam after the Nozomi regionals) = 20 intents a minute
    inside the budget; past it the minute's later copies are dropped (germany's go first), never queued. Jito's 1/s per region,
    node1's per-host share and Nozomi's 5/s per region stay per-second buckets. (d) *Why not six paths:* at ten intents a minute
    the sixth copy would already cost the whole budget; three keeps headroom for clusters of launches, and a higher tier is one
    key (`rate_limit_per_minute`) plus more paths. (e) *Open:* whether `HEAD /` counts as a credit (the rate-limit reply's
    `count` will show it in the shadow run); the header on the box's env file. Tests:
    `window_bucket_counts_per_calendar_minute_and_resets_at_the_boundary`, `a_rate_limit_group_shares_one_bucket_across_relays`;
    the shipped-table test pins 34 paths and 32 relays. 34 signatures per intent ≈ 1.7 ms on the hot thread.

88. **2026-10-02 — The relay loop: warm connections per lane, relay threads, the two-batch hand-off, Jito Dublin, a 2 s
    request timeout, bloXroute's two spellings.** The user asked for "an optimized loop of fixing and optimizing the relay
    code … the warm connection, the copies, the multiple endpoints for each relay, a deep web search of how something like
    this should work … the lowest latency". Three passes on the laptop, each ending green (`bot/logs/relay_loop_*.log`);
    nothing has run on a box. (a) *Warm connections per lane.* One HTTP/1.1 connection carries one request at a time, and
    hyper's pool hands its idle connection to the first request that asks: the second copy a lane sent while its first was
    still out — the leader second copy on the fra Sender lane under a Frankfurt leader, or two intents inside one relay round
    trip — opened a NEW connection, a TCP + TLS handshake inside that copy's `rtt_us` (two round trips: 2–4 ms to Frankfurt,
    hundreds to Tokyo). One ping a tick refreshed only one connection (the pool is last-in-first-out) and the relay closed
    the rest as idle. New key `relays.<name>.warm_connections` (default 2, 1..=8, `relay/warm.rs`, `relay/mod.rs`): each
    tick spawns that many pings at once, one per connection, so the pool is left with that many idle, warm connections;
    `helius_sender_fra` carries 3; the bloXroute relays 1 until the box shows whether `HEAD /` costs a credit. A QUIC lane
    has one connection (its streams multiplex) and ignores the key. (b) *Relay threads.* `landing.relay_threads` (default 1
    = the 2026-09-30 one-thread runtime; `config.burst.json` 2; `LiveSender::spawn_dedicated_threads`): the relay runtime
    becomes a multi-thread runtime, so the burst's copies go on the wire from several cores at once instead of one after
    another on one thread (per copy: base64, the body, TLS, the socket write ≈ tens of µs; 35 copies ≈ 1 ms on one thread).
    (c) *The two-batch hand-off.* `landing.burst_first_batch` (default 0 = one batch, the 2026-09-30 form; `config.burst.json`
    7): the shared part of an intent's copies is built once (`templates::BuyCopyBuilder::new` — the asserts, the addresses,
    ix0–ix6), the table's first N paths are signed and handed to the sender, THEN the rest are signed (`BuyCopyBuilder::build`
    twice, `runtime/build.rs`). Each batch is journaled with its signatures before its own send, so SPEC §7.6 holds per batch;
    `landing::send_copies` checks a later batch against the copies already sent (a repeated signature refuses that batch by
    lane and sends nothing of it; the first batch stands); a refusal of the second batch is counted, never undone. The first
    seven copies (node1 fra, Sender leader, Sender fra, SWQoS, Jito fra, Nozomi fra, bloXroute germany) leave ≈ 0.8 ms earlier
    than when all 35 were signed before the first left; the rest leave as before. (d) *Timeout.* The HTTP request timeout
    5 s → 2 s (`relay/http.rs`): a reply after five slots decides nothing, and a hung request holds one warm connection and
    one in-flight permit for as long as it lasts. (e) *Bodies.* The JSON-RPC envelope is formatted into one string — no
    `serde_json::Value` tree, no second serialisation on the send path. (f) *Jito Dublin.* The eighth mainnet region on
    `docs.jito.wtf/lowlatencytxnsend` (re-read today): relay `jito_dub` (its own 1 req/s bucket, the 8 tip accounts rotated
    by 7), path `jito_bundle_dub` after `jito_bundle_tyo` → 35 paths and 33 relays in all six engine tables, 36 relays in
    `config.burst.json`. (g) *bloXroute's spellings.* Their parameter table spells `skipPreFlight` / `useStakedRPCs`, their
    curl sample `skipPreflight` / `useStakedRpcs`; both spellings are sent (`relay/wire.rs`) — a server keyed on either reads
    its own, one that refuses unknown keys answers 400 on the box's first stale-nonce probe (loud), where the wrong spelling
    alone would be a silent fall to the unstaked path. (h) *What the research settled* (`docs/RELAY_FACTS.md`, the vendors
    re-read today): Sender's 50 TPS is "per region" (its FAQ), so one bucket per regional relay stands; "only one warming
    thread is required per region" on Helius's optimisation page is about its regional caches, not sockets; Nozomi asks that
    one key send each transaction once per region and fan the same transaction out to several regions, and says it
    cross-forwards between regions; bloXroute asks for the closest region AND the global edge, "all regions simultaneously",
    keep-alive every 30 s, and a resolver with EDNS client subnet for its global edge; `node1.me/docs.html` lists the ny / ams /
    fra HTTP hosts, `/ping` every 60 s, and "Minimum tip 0.002" on the entry tier — the user confirmed 0.001 on 2026-09-20;
    **re-confirm before the live run**, because the 1.1M-lamport tip sits under a 0.002 floor. Practice outside the vendors
    (RPC Fast's low-latency playbook, Helius's sending guides): broadcast one signed transaction to three to five endpoints of
    different providers and let the fastest path win; have the submission path connected before the transaction is ready;
    `skipPreflight`, `maxRetries: 0`. (i) *Not done, on purpose:* HTTP/2 (one multiplexed connection would do, but every
    vendor example and limit is HTTP/1.1 and the pools are now measured as such); DNS pre-resolution (with warm pools DNS is a
    reconnect cost only; the box's resolver is a runbook item); a Jito ping (every documented call counts against the 1 req/s;
    the probe measures Jito's cold cost after idle gaps first); identical bytes to one provider's regions instead of rotated
    tip accounts (the target's copies differ by tip account; the landing report is per lane); the sells' lanes are the same
    lanes and gain the warm connections without a change. Tests: `a_lane_warms_two_connections_and_concurrent_copies_find_them`,
    `a_two_thread_relay_runtime_keeps_the_contract`, `a_second_batch_of_the_same_intent_is_checked_against_the_first`,
    `the_first_batch_is_signed_and_handed_off_before_the_rest`; the keys bounded in `relay_warm_keys_parse_default_and_are_bounded`;
    the shipped-table test pins 35 paths and 33 relays. Final tree: `cargo test --features laserstream,live --lib --jobs 2`
    325 passed / 0 failed; `cargo test --features laserstream --lib --jobs 2` 300 / 0; clippy (live, `-D warnings`) clean.

89. **2026-10-02 — node1's 5 TPS is per region (the user, from node1): one bucket of 5/s per regional node1 relay.** The
    user, mid-session: "node1 5 tps is per region … optimize node1 upon it". Before, `config.burst.json` modelled the quota
    as per account — 1 TPS per host across the five hosts, so a second intent inside one second lost every node1 copy. Now
    `node1_ams`, `node1_lon`, `node1_ny` carry `rate_limit_tps: 5` each, and `node1_fra` + `node1_fra2` — two hosts of the
    one Frankfurt region — share one bucket of 5/s (`rate_limit_group: node1_fra`; conservative if node1 counts per host).
    Effect: up to five intents a second per region go out whole on node1; nothing else changes — one copy per host per
    intent stays (a second copy through the same host is the same path to the leader, not a faster one). The other configs
    carry `node1_fra` alone at 5 TPS already. The open question in `docs/NEXT_SESSION.md` (per account or per region) is
    closed; the node1 memory updated.

90. **2026-10-02 — The project map, and five fixes it surfaced.** The user asked how many lines the bot and program
    have, what each component is and why it exists, what is useless for live, how to run the bot by hand on the VPS,
    whether the TUI is accounted for, and what the folders are. Answer: `docs/PROJECT_MAP.md`, from a workflow of seven
    readers whose "not live" and "dead" claims were each re-checked by a skeptic, and whose run guide was checked command
    by command (`wf_21ec78d4-8a0`). Sizes: the `hft-bot` binary 20,368 code lines, operator binaries 769, the program 388,
    the scorer 18,848; about 2,400 lines of the binary do nothing for a live trade (≈ 740 dead, ≈ 880 paper arms that run
    live unread, ≈ 700 shadow/replay-only, 368 switched-off levers). Fixed, all cheap and on the live path: (a) **every
    bonding-curve update of any cached coin serialised the whole book and nonces and queued two fsync'd writes on the
    pinned thread** (`runtime/live.rs` `on_curve_account`, live only — the `curves` filter is off in shadow); the curve
    cache is not in `book.json`, so the write now happens only when a held position changes state; test extended
    (`live_curve_account_completion_pauses_the_position`). (b) **A LaserStream-only run dropped its chain reads (kind 5),
    list snapshots (kind 6), start-state and leader-map records without a count** — `Pipeline::record` fell back only to
    the WebSocket recorder, which no live config starts — so the run could not be replayed (SPEC §11); `recorder_for` now
    falls back to the WebSocket, LaserStream or pre-confirmation recorder, whichever the run has; the replay handles a
    record by its kind, not its file (`ingest/mod.rs`, test `a_record_without_its_own_recorder_goes_to_the_first_one_the_run_has`).
    (c) `deploy/systemd/hft-bot.service`: `TimeoutStopSec=200` carried an inline comment, which systemd rejects, so the
    stop timeout was the 90 s default against a 120 s drain — a `systemctl stop` could SIGKILL the bot with a position
    open; the comment is on its own line. (d) `deploy/scripts/watch_live.sh` filtered relay lines with `grep -v
    '"accepted"'`, which hid every line; it now shows `"accepted":false`. (e) `--duration-s 0` stopped a run after one
    second although the help says "until SIGINT / SIGTERM"; the watchdog now honours 0. Found and NOT fixed (listed in
    `docs/PROJECT_MAP.md` §5 and `docs/NEXT_SESSION.md`): **no stale-nonce probe tool exists** (the plan's first box task
    has no code); the follow list goes stale 2 h into any run unless the scorer runs; `config.burst.json` allows 1 SOL per
    position; `guard.sh` is wired to the swept key and old folders; every config carries the placeholder `shadow_seed`;
    the runbook's keys file lacks the Nozomi and bloXroute names; node1's tip floor (0.001 vs 0.002); the end-of-trial
    sweep order; and the design questions (the side-wallet allowance lost with `tight`, the unwired error map
    `classify.rs`, measurement work before the decision on the trading thread, crash safety of in-flight intents, HALT
    freezing deadlines). Tests: live suite 326 passed / 0 failed, standard 301 / 0, the replay and detector integration
    tests 37 / 0, clippy clean (`bot/logs/projmap_*.log`).

91. **2026-10-03 — The shred tier: a second trigger feed for the leaders the pre-confirmation feed does not cover
    (the user's instruction; reverses the 2026-09-22 choice not to build a shred client).** The user, from Helius:
    pre-confirmations do not cover every leader and the uncovered slots are to be filled from Shred Delivery, decoded by
    us or by Helius; "the primary stream is the preconfirmations then the shred for the uncovered slots, and the final
    gRPC stream for the bonding curve updates and any confirmations"; the streams must work together without duplicate
    transactions and without blocking each other, filtered for the follow list and the programs we listen to. Design,
    evidence and limits: `docs/SHRED_FEED.md`; vendor pages as fetched: `bot/facts/helius_docs_2026-10-03/`. Built on
    the laptop, uncommitted, never run on a box; the raw half has never received a Helius datagram.
    (a) **Both variants are built, behind config, default off.** Raw Shred Delivery over UDP with our own deshredder
    (`streams.shreds`, `bot/src/streams/shred/`) and Helius-decoded shreds over a WebSocket (`streams.preprocessed`,
    `preprocessedSubscribe`). The decoded feed needs no purchase and runs on the current plan (0.1 credit a message);
    **the raw seat ($1,000 a month per IP, $800 on Professional) is the user's spend and is not bought.** Order on the
    box: decoded first, measure, then decide the seat (`deploy/VPS_RUNBOOK.md` §13).
    (b) **"Backfill" is a race, not a switch.** Tiers 1 and 2 run together, a signature is decided once (the rule of
    decision 75) and every other copy is a row with its lead. Helius publishes coverage by stake and region, not per
    leader or slot, so there is nothing to switch on; the seat costs the same either way; and on covered slots the
    shred copy measures the pre-confirmation's lead.
    (c) **Feed roles** (`StreamId::is_trigger_only` — pre-confirmation, shred, decoded shred; `is_backbone` —
    LaserStream, WebSocket), and three defects of treating them alike, fixed: a trigger feed's frame could move the
    slot boundary (exits evaluated on a partial slot — the "one slot late" note of the runbook's §10) — now only the
    backbone moves it; a trigger feed's gap voided every open position's observation window — now counted
    (`trigger_feed_gaps`), only a backbone gap voids; the stall watchdog took any feed's frames as life — now backbone
    feeds only.
    (d) **A shred carries no outcome** — see (m), the rule that follows from it.
    (e) **Filters.** Raw shreds: a listed signer (or a listed creator named in a launch), the program in the static
    keys or a lookup table present, the listed signer's signature verified. Decoded shreds: `accountInclude` = the
    list, `accountRequired` = pump (the method has no signer filter). Pre-confirmations: new key
    `streams.preconf.match_signer` sends the list as `signerInclude` (a filter Helius added after the trial) instead of
    `accountInclude`; default `false` = the request every earlier run sent. With it creators can be on the feed
    (`wallets_only: false` in `config.tiers.json`): the reason they were kept off — a creator is named in every trade
    of its coins, at 10 credits a message — is gone. To be measured on the box against the trial's 13–19 messages/s.
    (f) **Authenticity of UDP.** An erasure set is used only when its Merkle root carries the slot leader's signature
    (`getSlotLeaders`, 5,000 slots, refreshed every 120 s, 2 credits) and every shred hashes into that root; a rebuilt
    set must reproduce the signed root; `allowed_sources` narrows the senders once Helius names them. `verify: "off"`
    exists for capture files and is never to be used on an open port.
    (g) **Recovery delay** `recover_after_us` default 1,000: a set that can be rebuilt waits 1 ms for its own data
    shreds first; to be set from the probe's `set_fill` on the box.
    (h) **No blocking.** One runtime thread per WebSocket trigger feed, an OS thread for the UDP receiver (its core
    must not be `ops.hot_core` — refused by the config check), bounded queues with `try_send`.
    (i) **Plumbing.** Stream bytes in recorder files: shred 6, decoded 7 (5 stays retired); record kinds 10–12; the
    credit meter counts the decoded feed at 0.1 a message and still loads old meter files; new RPC reads `getSlot`,
    `getSlotLeaders`, `getBlock` (signatures); tools `hft-bot shred-probe` and `hft-bot feed-lead`.
    (j) **Measured** (laptop, Developer key, about 31,400 credits; `bot/facts/feed_lead_2026-10-03/RESULTS.md`).
    `getPreConfCoverage`: 49.55% of stake. The deshredder on a real mainnet capture: 100 of 100 erasure sets verified
    against the leaders' signatures, slot 440,711,995 whole, 1,609 of 1,609 signatures equal to `getBlock`. The decoded
    feed against the processed WebSocket, eleven connection pairs: it showed every transaction the WebSocket showed
    (12,496 of 12,496 unfiltered; 97 of 97 listed trades in four shadow runs); **its median lead ranged from 1.4 ms
    behind to 9.7 ms ahead** — +9.7 and +9.6 on the two unfiltered pairs, −1.1 to +9.1 on five pairs with the list
    filter, −1.4 to +3.2 inside the bot — because a connection's delay is its own: two connections to the decoded feed
    opened seconds apart differed by a steady 4.5 ms on the same 461 signatures. **No latency gain is established**;
    against LaserStream at the box it is the first measurement of `deploy/VPS_RUNBOOK.md` §13. My first reading of the
    two unfiltered pairs ("about 9.6 ms ahead") was written into these documents and is withdrawn.
    (k) **What it does not change.** A shred cannot precede the leader's own batching (up to 50 ms in Agave), so it
    does not beat a pre-confirmation on a covered leader; and about 40 ms of the ≈ 50 ms gap to the crowd is after our
    send (`docs/PLACEMENT_LEVERS.md` §4). The tier gives a sighting on every leader; in milliseconds it is worth a few
    on half the slots at best, and is not the lever that reaches position 1. The send-path work of
    `docs/NEXT_SESSION.md` stays first.
    (l) **Corrected in passing:** two loopback tests waited 20 ms where the receiver publishes once a second (one
    failed under load); two unused-variable warnings in the non-live builds. Test counts: (m)
    (`bot/logs/shred_*_20261003.log`).
    (m) **The outcome rule — a shred copy is measured, and the first copy whose outcome is known decides; found by
    running the bot, and a correction of the request as first built.** The first build let a shred copy decide like any
    first copy. Shadow runs of the whole bot on live feeds (`bot/out_tiers_smoke`, counters kept in
    `bot/facts/feed_lead_2026-10-03/`) showed what that means: 62–68% of the pump transactions in shreds are not
    successful ones; with the list filter 94–99% of the decoded feed was one listed bot's failing transactions; and in
    one 110-second run a listed wallet (`7ovu7sqY…`) sent **3,209 direct 4-SOL buys of one coin, none of which reached
    the backbone** — 3,209 lane-W buy triggers, skipped in that run only because the coin's age was unknown to a bot
    started seconds before. The bot already had the invariant for pre-confirmations ("acted on only as a success":
    status failed and unknown are dropped, `preconf_status_not_1_dropped`); the study's lane-W edge is measured on lead
    buys that landed; and the guard's `tracked_min = 1` does not cover a lead that already holds the coin. So:
    `streams.act_without_outcome`, default `false`: a shred copy (raw or decoded) is a `sighting` row — decoded,
    timed, never decided; the first copy with an outcome (pre-confirmation "success", or the backbone) decides and its
    row carries the sighting's feed and lead; a sighting the backbone has not shown 16 slots later is an `unconfirmed`
    row. With the default the bot's decisions are exactly what they were before the tier existed, and the run reports
    how often the tier was first, by how much, and how many sightings were false. `true` lets the shred copy decide,
    with one unconfirmed trigger per lead at a time and a lead held back `unconfirmed_suspend_slots` (2,250 ≈ 10
    minutes) after a trigger the backbone never confirmed — and **`live_rules` refuses it on a config that sends**:
    acting on a transaction that may have failed is outside the study's triggers and is the user's decision, on the
    shadow numbers. Counters `sightings_held` (+ by reason), `sightings_first_shred` / `_preproc`,
    `sightings_decided_later`, `sightings_unconfirmed`, `acted_without_outcome`, `leads_suspended`. Tests
    `bot/tests/shred_tier.rs` (5). Run with the rule (shadow, 180 s): 27 of 29 listed trades sighted first on the
    decoded feed, 0 decided on a shred copy, 0 false; the replay of the run's frames gives the same 58 rows in order.
    Also found there: the decoded feed with the list filter runs at 65–165 messages a second, nearly all one listed
    bot's failing transactions through an unknown router (`DhpyNWkd…`) — 0.5–1.4 M credits a day; a wallet for the
    scorer's gates to drop. `feed-lead` gained `--with-list` and `--dump`. Final tree: live 368 unit + 79 integration
    / 0 failed, standard 343 + 80 / 0, default 338 + 80 / 0, clippy clean on the three builds.
    (n) **The trigger feeds carry only what the bot acts on (the user, 2026-10-03: "not only the buys … but any
    irrelevant TXs for our use case excluded").** The bot acts on a listed wallet's pump buy and a listed creator's
    launch; exits are by time, so sells are irrelevant on a trigger feed. Helius ANDs every set filter; it cannot read
    instructions but can require accounts, and pump has a buy-only account (`global_volume_accumulator`) and a
    launch-only one (`mint_authority`) — config names `pump_buy`, `pump_create` (`config::programs_of`, PDA re-derived
    in `wire::tests`). Pre-confirmation: `signerInclude` = the list, `accountRequired` = pump, new
    `streams.preconf.require_any` → `accountInclude` = [pump_buy, pump_create] (only with `match_signer`; the config
    refuses it otherwise), new `exclude` → `accountExclude`, `failed: false`. Decoded shreds: new `exclude`. Measured
    (`bot/facts/feed_lead_2026-10-03/RESULTS.md` §5, `bot/scripts/analysis/filter_markers_check.py`): the markers keep
    99.7–99.8% of buys (every buy that carries the marker, in the transaction or a lookup table) and 100% of launches,
    13–15% of sells; five programs that the detector can never act on were measured and excluded — four that send
    conditional no-op transactions carrying all of pump's buy accounts (`DhpyNWkd…`, `4WLG3K2p…`, `5k3Kt6rP…`,
    `BYdq7NJX…`) and one whose buys name listed wallets (`fbA4qhy6…`); with them the network-wide filtered volume fell
    81%. Replayed over 805 s of recorded traffic the new pre-confirmation filter passes 112 transactions where the
    trial's passed 5,140 (−98%), keeping 90 of 91 listed buys and 9 of 9 launches. Missed by design: pump's
    `BuyExactQuoteInV3` (no marker; 8 of 4,981 buys, all pump-mobile via Jupiter, all discarded by the detector).
    Also fixed: the pre-confirmation `require_programs` reader in `main.rs` dropped an unknown name silently (widening
    the feed); it now goes through `programs_of` and is refused. `feed-lead --with-list` sends the config's filters.
    Not fixable on the decoded feed: it has no signer filter, so other bots' transactions that name listed wallets
    match until their program is excluded by name (`Exw9h2Dt…` in the last run). The pre-confirmation feed matches on
    the signer and is not exposed to it.
    (o) **The mute.** Failed transactions are billed wherever no status filters them (BAM pre-confirmations; the
    decoded feed). `7ovu7sqY…` (wallet, strict, rank 427) sent 3,209 and 6,854 never-landed 4-SOL buys in two-minute
    runs, its transactions naming six or more other listed wallets — a copy bot on our list. New
    `streams.mute_after_unconfirmed` (default 20; 0 = never): a listed address with that many trigger-feed sightings
    in a row that the backbone never showed is left out of both trigger subscriptions for `unconfirmed_suspend_slots`
    (2,250 ≈ 10 minutes) and, on the decoded feed, added to `accountExclude` (its transactions match through the
    wallets they name); a landed transaction resets the count; it stays on the backbone. `merge::DynamicInclude`
    holds the mutes (a list reload keeps them; the last address is never muted — an empty `signerInclude` is every
    signer); rows `muted` / `unmuted` from records alone, so a replay writes them too. Live (run 8): muted at 31.9 s,
    the decoded feed's 10-second counts fell from 115–182 to 3–13. **For the user / the scorer** (not changed here):
    `7ovu7sqY…` and `2KP9miex…` (13,229 transactions through `DhpyNWkd…` in 11 minutes, no decodable trade) are on the
    list and are not leaders; a scorer gate on a wallet's failed or undecodable share would drop both. Tests:
    `tests/shred_tier.rs` (6), `merge::tests` (the mute), `ws::tests` (the requests), `config_tests` (the keys).
    Final tree: live 450 / 0, standard 426 / 0, default 421 / 0, clippy clean on the three builds.
    (p) **Pre-confirmations from every region (the user's question, 2026-10-03: would all regions lower the latency?).**
    `bot/config.tiers.json` had inherited `regions: ["fra", "ams"]` from the 2026-09-21 feed-test config; it is now empty
    (no `regionInclude`: every region). The region filter changes no message's path or speed — the bot reads one
    connection from its box either way. It decides which leaders' slots are seen early: the region is where Helius took
    the transaction in, or the BAM endpoint that emitted it, and "when `regionInclude` is set, transactions that don't
    carry region information are dropped". `getPreConfCoverage` at 14:29Z: 49.53% of network stake covered, fra 25% and
    ams 24% of it — so fra + ams kept at most 24% of network stake, before the region-less drops
    (`bot/facts/feed_lead_2026-10-03/preconf_coverage_20261003T142937Z.json`). The trial measured the effect: 12% of
    listed buys sighted first with fra + ams (DECISIONS 70, window 3) against 25–44% with every region in the guarded
    runs (`docs/TRIAL_REPORT_2026-09-22.md`), 9 ms p50 ahead of LaserStream. So on the slots the filter dropped, every
    region gives the trigger about 9 ms earlier at the median instead of waiting for the shred tier or the backbone.
    Far leaders are not lost causes: in the trial the position-1-class fill rate was 23% on US leaders (5 of 22)
    against 8% on European ones (10 of 132). Cost: the same signature can arrive once per region (the trial billed
    55–72% duplicates with every region); with the filters of (n) the replayed traffic gives about 0.07 unique listed
    buys and launches a second on covered leaders, so roughly 0.15–0.25 billed messages a second, ≈ 5–9k credits an hour,
    against 17k an hour in the trial with the old filter — the bot's meter gives the real figure on the box. Also
    corrected: the `regions` doc comment in `config.rs` said the region arrives on each message; it does not (a
    subscription filter, not a payload field), so per-region lateness cannot be read from frames — only by comparing
    runs with different region sets. Every later copy of a signature is a `duplicate_feed` row (`feed_lead`
    `preconf>preconf`), which shows how far apart the regional copies arrive.
    (q) **BAM pre-confirmations are sightings, not discards — a defect since the trial, found while answering the
    user.** [The claim below about the TRIAL is WITHDRAWN by (t): the trial's frames all carried status 1.] BAM frames carry status 2 ("unknown"; "BAM never reports" 0 or 1), and with `failed: false` in the request
    Helius's own unknown-status frames are not sent, so every status-2 frame is BAM. `on_preconf` dropped every frame
    whose status was not 1 ("always 1 under §3.2's request", trial commit `e8fe513`). So in the trial's five
    pre-confirmation runs every BAM frame was billed at 10 credits and never acted on: on BAM-covered slots the bot
    decided on the LaserStream copy. The trial report's "sighted first on 25–44% of listed buys" came from
    `preconf_ab.py`, which reads the recorded frames of every status — not from what the bot acted on — and its
    "pre-confirmations did not change the fill rate measurably" therefore never tested acting on a BAM
    pre-confirmation (correction appended to `docs/TRIAL_REPORT_2026-09-22.md` §6). Now a status-2 frame takes the
    shred copies' path: a `sighting` with no outcome, timed and decided by the first copy with an outcome — or at once
    with `streams.act_without_outcome` (shadow only), which on a BAM leader is the earliest sight there is, before
    execution. Status 0 is still dropped. New counter `sightings_first_preconf`; tests
    `preconf_status_failed_dropped_and_unknown_is_a_sighting` (replaces `preconf_status_not_1_dropped`),
    `a_bam_pre_confirmation_is_a_sighting_and_with_the_switch_it_decides`.
    (r) **The raw-shred feed drops excluded programs and muted leads in its receive thread** (the user: "how to exclude
    the programs we shouldn't listen to in the raw shreds?"). Raw Shred Delivery is every shred of every block with no
    filter at Helius and no per-message price, so excluding saves the decision thread's work, not credits. New
    `streams.shreds.exclude` (same names as the other feeds; `config.tiers.json` carries the same five programs): a
    transaction whose static keys name one is dropped (`Verdict::Excluded`) — exact on a raw shred, since a program
    called at the top level is always a static key. The decision thread's mutes reach the raw filter through its own
    `DynamicInclude` (`Verdict::Muted`; refreshed on a version change, one atomic load per batch otherwise). The buy
    and launch markers are NOT required on raw shreds: 40% of buys carry the buy marker only through a lookup table,
    which the receive thread does not resolve; the detector tells a buy from a sell exactly, and costs nothing per
    message here. Counters `shred.excluded`, `shred.muted`. Test
    `excluded_programs_and_muted_leads_are_dropped_in_the_receive_thread`. Final tree: live 452 / 0, standard 428 / 0,
    default 423 / 0, clippy clean on the three builds; the loopback self-test passes.
    (s) **The mute is a RATE, not a run of failures (amends (o)).** The list audit of decision 92 found that the
    listed wallets failing 90% or more of their transactions are the list's strongest leaders (+0.234 per SOL in the
    scorer; +0.179 ± 0.046 twelve days later), so "20 never-landed sightings in a row" would have muted the best
    wallets again and again and cost them their early sightings. Now a lead is muted when `mute_after_unconfirmed`
    (default 100) of its trigger-feed sightings never land within `mute_window_slots` (default 225 ≈ one minute) —
    the spam case it exists for (`7ovu7sqY…`: ~3,400 a minute) — and a landed transaction no longer resets anything.
    Test `a_lead_that_spams_failing_transactions_is_muted_and_one_that_fails_slowly_is_not`.

92. **2026-10-03 — The scorer lists only wallets with their own real inflow behind them, and only what the bot can
    copy (the user: "exclude the wallets which are not human trades, or have many failed TXs, and the ones with no
    inflow"). Bot-like and high-failure wallets are NOT excluded: the evidence says they are the best leaders.**
    `pump_scorer` (`src/score.rs` `listing_requirements`, `src/route.rs` `decodable_share`, three flags in
    `src/config.rs`; uncommitted, the scorer not restarted). After every existing gate, a wallet those gates would list
    is still not listed when: (1) **`undecodable`** — under `--min-decodable-share` (0.5) of its recorded triggers went
    through a route the bot decodes (direct, axiom, padre, pump-mobile, gmgn; `BOT_DECODED_BUCKETS`, mirroring the
    detector's `terminal_of`); unattributed routes are left out of the count; (2) **`no_motion`** — the scorer's own
    declared `motion` is false (median net SOL of others behind the reachable fill < 0.5, or < 2 followers, or 1 SOL
    within five slots on fewer than half its triggers); (3) **`not_leader`** — `unseparated`: crowd-adjusted edge
    positive but within 1.96 SE of zero. `--min-decodable-share 0`, `--no-motion-gate`, `--allow-unseparated` restore
    the old rules. Evidence (`bot/facts/list_audit_2026-10-03/`): on the 2026-09-21 list (399 wallets) the scorer's
    own figures put the unseparated at +0.073 against +0.138 for leaders; twelve days later, on 184 buys by 61 listed
    wallets recorded today, the price moved from the buy to the end of the next slot +0.136 ± 0.018 for leaders with
    motion (49 wallets), +0.043 ± 0.011 without motion (8), +0.038 ± 0.026 for the unseparated (4, median inflow 0,
    36% positive) — per-wallet means, gross. The dry run on the saved state (`scorer_dry_run.log`): of the 399 listed
    wallets 292 stay (edge +0.150, inflow p50 2.21 SOL), 48 `no_motion`, 26 `undecodable` (`2KP9miex…`: 222 of 222
    through `DhpyNWkd…`), 19 `not_leader` (`7ovu7sqY…`), 14 folded as one trader's second wallet; across the whole
    registry 824 wallets pass everything, enough to refill the slots (the dry run itself publishes nothing: the
    12-day-old state is dormant against today's clock). **Not built, and why:** the user asked to exclude non-human and
    high-failure wallets. `getSignaturesForAddress` on all 498 listed addresses (498 credits): 42 wallets fail ≥ 90% of
    their transactions and 96 hit > 100 transactions in one minute — and those groups carry the HIGHEST edge (≥ 90%
    failed: +0.234 in-sample, inflow p50 4.8 SOL; +0.179 ± 0.046 twelve days later, 83% of buys followed by inflow);
    the target wallet itself fails 57.6%. Excluding them would cut the strongest leaders. Their failures cost credits
    and noise on the trigger feeds, which the bot handles (filters, the outcome rule, the rate mute of 91(s)); the two
    harmful bots found today are caught by (2)–(3) and by (1). The scorer sees successful transactions only, so a
    failure gate would need an RPC audit per round; offered, not built. **Creators:** the scorer scores holder-reward
    ("rewards") launches, credited to the human launcher since its v5 rows (`engine.rs` 1520–1531), and the bot trades
    them on lane C (decision 52); Mayhem-mode coins are skipped by both. The box's scorer unit already runs
    `--dev-trigger-no-buy`, so creators are scored on launches without a dev buy too — the target does the same: its
    creation snipes trigger on the create (100% in the create's slot, 27 / 93 / 379 transactions behind it), 9% of its
    landed snipes had no dev buy and 302 attempts targeted zero-dev-buy launches (`research/ANALYSIS_REPORT.md` §4.2);
    study v3 put no-dev-buy launches at position 1 at +0.129 per SOL flip, +0.239 hold5 (326 launches). Tests: scorer
    363 / 0, clippy clean; bot 452 / 428 / 423, clippy clean.
    (t) **Withdrawn: "in the trial every BAM frame was billed and never acted on" ((q), the trial report §6, CLAUDE.md).**
    The trial's own A/B window measured "(A) the preconf copy leads the LaserStream copy by p50 9 ms, p90 27 ms (all
    frames status 1)" with BAM on (`bot/BUILD_LOG.md`, 2026-09-22 10:54Z), and BAM added coverage (10.6% first without
    it, 25–69% with it, decision 70). So the frames the trial received reported success and the trial's bot acted on
    them; its "no fill-rate effect" did test acting on pre-confirmations. (q)'s claim read today's Helius page ("BAM
    never reports" 0 or 1) back onto 2026-09-22 without checking the trial's measurement. What stands: the code change
    of (q) — if BAM frames carry status 2 today, as the page says, the trial-era code would drop every one of them now,
    and with the outcome rule's default a BAM-covered trigger would be decided on the LaserStream copy, about 9 ms
    (p50; p90 27 ms) later than in the trial. Which status BAM frames carry today is [pending]: the box's
    `preconf_status_success / _unknown` counters answer it in the first minutes.

93. **2026-10-03 — The operator console (TUI): one command, three screens, used for live only after the live test
    passes (the user's specification).** `docs/TUI_SPEC.md`; CLAUDE.md §3.7 and the new §8 (the system from A to Z).
    `hft` opens it in tmux; Before (questions answered by choices from checked presets — never typed money numbers —
    including which shadow arms run beside the live run; then the pre-live checks that used to be typed on the VPS, with
    GO LIVE disabled until all pass and a typed confirmation), Live (the monitor fed only by the bot's lossy metrics
    socket, with KILL / HALT / drain), After (drain or stop, report, copy the run off the box, profits and nonce
    closing with typed confirmations). Closing the console never stops the bot or the scorer. It reads the bot's own
    event types, never a re-typed copy; it shows no secret key; it adds no new way to trade; research tools, program
    deployment and building code are out of scope. Order: the whole-system review first
    (`docs/REVIEW_PROMPT_2026-10-03.md`), then the console in the code repository (after the repository split, on the
    user's go), tested on recorded runs and a shadow window on the box; until the live test has passed, Claude runs the
    same steps on the box from the command line. Needs from the bot: a landing event on the socket, switches for the
    two paper-arm families (always on today), the stale-nonce probe, acting before a result per lane. Also found while
    writing it: `deploy/scripts/guard.sh` is still wired to the swept trial key and folders, and no live config yet
    combines the 35-path send with the new feeds.

94. **2026-10-03/04 — The whole-system review: 69 findings from nine reviewers, the fifteen rated high sent to a
    refuter, the fixes in six batches, and the routine decisions taken while fixing them.** The user's prompt:
    `docs/REVIEW_PROMPT_2026-10-03.md` ("attack the system, not admire it … prove each finding, fix what is routine, and
    hand me the decisions that are mine"). Report: `docs/REVIEW_2026-10-03.md`; every intermediate result, the triage and
    the batch logs: `docs/review_2026-10-03/`. No box was reachable (`hft-fra` is not set up): everything ran on the laptop
    under its limits — one compile at a time, no relay opened, no SOL, no key read, nothing committed.
    (a) **Method.** One reviewer per attack surface (streams; the hot path; the decision and money rules; the program; the
    relays; the book and recovery; the scorer and the list; the server, configs and operations; the console's
    specification), each given the code and the measured data and told that a finding counts only when reproduced; every
    high or critical finding to an independent refuter (2 confirmed as high, 13 stood at a lower severity, 0 refuted); the
    reviewers' cross-surface notes checked by the lead; each fix behind a test seen to fail first. Tests: bot 452 / 428 /
    423 before, 566 / 520 / 510 after (live / laserstream / default); scorer 363 → 364; clippy `-D warnings` clean on the three
    builds and the scorer.
    (b) **Padre's fee form** (`docs/review_2026-10-03/padre_drift/REPORT.md`; `bot/facts/padre_route.md` "The fee form").
    Between 2026-09-21 16:35Z and 2026-10-03 12:26Z Padre began charging a 1% platform fee: the `Route` instruction's u16
    at `len-5` reads 100 and three accounts are appended (39 on a buy, 36 on a sell). The decoder pinned 36 / 33 and
    discarded every Padre trade as `layout_drift`: 1,922 Padre triggers in the 2026-09-20 shadow day, 0 in the eight runs
    of 2026-10-03 (48 discards; 2,293 of 2,293 fee-form Routes in the frames) — 17.9% of the list's curve trades, in every
    config. Decided: fee 0 → the old count; fee 100 → the old count + 3 with the block's shape checked; **any other rate
    is `unknown`** (the size rule is verified at 100 only); the buy's size is `declared − ⌊declared·bps/10⁴⌋` (exact on
    1,226 of 1,226 landed buys; the old rule on 0); the fee wallet is not pinned (no rule reads it, and a pin would cause
    the next outage). Rejected: relaxing the count alone (the size would be 1% high on every buy). Replayed on runs 1–8:
    48 Padre intents, 46 decided once with sizes equal to the chain's trade events (46 of 46), 2 never shown by the
    backbone and not decided. The Padre nonce ring now answers "duplicate" only for another transaction of an intent
    already DECIDED (the reviewer's patch failed its own second test; `Detector::mark_decided`). **The drift alarm gets an
    absolute floor** (`decode_floor`: at least 10 `layout_drift` / `unknown` discards and a decode share under 50%, level
    3, once per terminal per hour): the hourly alarm needs 50 decoded instructions in a closed hour and never fired in
    runs of 3–20 minutes. Left open: a payer repeating a nonce value inside the ring loses that trigger (never a doubled
    position); a slot bound would close it.
    (c) **The book and recovery** (`fixes/batch1_book.md`). A landed BUY's fill is fetched again once a slot and, after
    four failed fetches, booked from the seeded account's balance (`fill_source: seeded_balance`, outside the landing
    statistic) — before, one failed `getTransaction` left the buy unbooked, unsold and holding the only position slot for
    the run. The orphan sweep books an account only when it is ours (the seeded account of one of our BUY intents) or its
    mint has a live pump curve; anything else is recorded once and never counted — before, any token account created for
    the hot key ended all buying, in that run and every later one. Also: `leave_halt` re-opens a `Selling` position that
    has no sell intent left; nonce observations are ordered by slot, a read's reply steps only the intent that asked, the
    lease takes the nonce freed longest ago; a BUY that resolves drops its RECLAIM; each own-transaction signature is
    applied once; the first sweep runs at start; a position booked without a fill takes its reserves from the cache or a
    curve read (it could not be sold before); three "absent" curve answers pause a position `NoCurve`; one holder keeping
    `max_open_positions` for more than 150 slots while triggers are refused raises `cap_held` (level 4).
    (d) **Money and safety rules** (`fixes/batch2_money.md`). The hourly cap is charged the size plus the costliest single
    copy, not every copy's tip (one nonce: one copy can pay) — 0.0485 → 0.0111 SOL a burst intent. `risk.credits_per_day`
    reads the credit meter (it compared against a constant 0). **The list's age counts from the file's `generated_at`**,
    not from the bot's load: a bot started with the scorer down traded a list of any age for two hours. A LIVE run refuses
    to start while `<paths.out_dir>/KILL` or `HALT` exists and prints its reason (every drain leaves a KILL; the next run
    passed every check and bought nothing). Live skips `TriggerStale` at `now ≥ trigger slot + deadline_offset_slots`, the
    slot the build refuses. The shadow's would-be veto uses the clamped size (44 of 44 shadow acts had read as vetoed).
    **The error classifier is wired** (`runtime/verdicts.rs`): a guard template-bug code on a buy writes KILL with a
    level-4 alarm; a sell's verdict is the most severe across its copies; 215 pauses `Frozen215`; our 201–204 / 213 / 221 /
    222 / 224–226 and the CURVE's 6004 (`MintDoesNotMatchBondingCurve`, not slippage) pause `TemplateBug` — before, they
    were re-sent up to 102 times a position; `Custom(0)` at `InitializeAccount3` is no longer read as `seeded_in_use`.
    (e) **Streams** (`fixes/batch3a_streams.md`). LaserStream's reconnect delay resets after a healthy session (it ratcheted
    to 30 s for the life of the process). A record or gap marker lost to a full channel owes a gap. After a backbone
    reconnect the gap carries the server's current slot (one `getSlot`, counted) and every trigger up to it is void — a
    replayed trigger is never bought; a failed read voids one slot per 300 ms of outage plus 25. The include list's
    version moves only when the address set changes (every scorer rewrite reconnected both trigger feeds, ~96 a day).
    **An empty list is never subscribed** (Helius reads an empty include as "everything"): the last non-empty set is
    kept, a feed with no address waits unsubscribed, alarm `follow_list_empty` — chosen over refusing the run, because the
    scorer writes an empty list right after a restart on old state and fills it at its next round. The stall watchdog
    writes its KILL with its own first line and lifts only that one, after 30 s of unbroken backbone frames, and not
    after the third in a run. LaserStream's receive stamp is taken before the re-encode.
    (f) **Acting before the outcome, per source and lane** (`fixes/batch3b_padre_outcome.md`; design
    `docs/review_2026-10-03/A_streams/design_act_without_outcome.md`). `streams.act_without_outcome` is a bool (as
    before) or four cells — `bam_preconf` / `shreds` × lane `C` / `W`; a config that sends refuses any cell that is on
    (91(m) stands: the user's decision). Judged per copy: a later copy in a cell that is on can decide a sighting an
    earlier copy in an off cell only held. Counters per cell: sighted first, the lead in ms on confirmed signatures, false
    sightings, and — apart — the sightings whose window overlapped a backbone gap, so a gap cannot inflate the false rate.
    Not built: the design's blind-entry paper arm (what acting early would have earned per SOL on the same triggers).
    (g) **Send path and operations** (`fixes/batch4_send_ops.md`). Every send kind is checked against each relay's
    published minimum at start and in `check-config` (FATAL for a config that sends, a warning for a shadow one): Sender
    refuses a transaction without a priority fee, and an engine with a zero sell rung would have sent every sell that
    way. A leader map older than 48 h is treated as absent. A per-core lock (`/dev/shm/hft-bot-core-<n>.lock`) stops two
    bots pinning one core; a LIVE run with `require_pinning` refuses a hot core that `/sys/devices/system/cpu/isolated`
    does not list. `--version` carries the commit and the features (`-dirty` judged on the binary's own sources). Two
    50 µs histograms, trigger received → first and last copy handed off, in every run's counters. A creator whose list
    entry says `consistent: false` does not act (lane C ignored the flag).
    (h) **The stale-nonce probe** (`fixes/batch5_probe.md`; `deploy/VPS_RUNBOOK.md` C). `hft-bot probe-lanes` builds, with
    the live builders and lanes, a BUY copy per lane and envelope whose nonce value is a hash made for the probe — a value
    no nonce account can hold and no blockhash can equal — so the leader drops it before any fee; behind that, a guard
    deadline 1,000 slots in the past and an impossible `min_tokens_out`. Before the first socket write: a live config a
    live start would accept; no bot on the folder (the run's own lock, held for the round); the nonce account in the pool,
    System-owned, initialised, under the hot key, with one value at processed, confirmed and finalized; every probe value
    different from it and from the latest blockhash; every built copy re-read from its bytes. After the round the nonce is
    read again; a moved value is exit 4. One copy at a time with a quiet time per lane (1.1 s Jito and bloXroute). A
    refusal counts as "after parse" only when it names the blockhash or the nonce (never on 401 / 403 / 404 / 405 / 429).
    `accepts_v1` is suggested per relay only when every lane took both copies in both envelopes; the probe never edits a
    config. Tested offline only (23 tests and a loopback round of the real binary); **its first contact with a relay is
    the box, and no live run before every lane has passed it.** It cannot see a silent drop (node1's tip floor).
    (i) **Configs and engines.** `bot/config.live_tiers.json` — the live config that was missing: the 35-path send plus
    the three feeds, acting on a known outcome only — and `bot/config.shadow_live_tiers.json`, its twin (a test pins that
    they differ in mode, keys and folders only; it shares the live `ops.hot_core`, so it runs before the live bot, not
    beside it). `config.burst.json` no longer carries three bloXroute relays that are in no burst path (`check-config`
    and a run refused the file) and no longer sizes a copy at 1 SOL. **The risk block in both is a proposal for the
    user**: 1 open position, 0.05 SOL a position (the top of the approved 0.01–0.05: below about 0.03–0.04 SOL a landed
    position's fixed cost exceeds its best-case edge), 0.5 SOL an hour, 0.05 SOL of failed-copy fees an hour, 0.25 SOL
    loss stop, 2M credits a day, 3M per run folder. Every config but the 2026-09-20/21 replay names the deployed program
    `3yNH6T…` (shadow configs named the SVM-harness id). **`protect.creator_sell_lamports` 1 SOL → 0.5 SOL in the six
    engine files**: the study's rule is "lead or creator sells ≥ 0.5 SOL" (`FINAL_MATH_ENGINE.md:72`); 65(c) wrote 1 SOL
    without a source; no effect today (on lane C the lead is the creator and the lead rule fires first at 0.5).
    (j) **Deploy.** `guard.sh` rewritten (the hot key and folders from the guarded configs — it watched the swept trial
    key and could not KILL any planned run; credits from an arming baseline; an alert while the unit is down with a live
    position held). `hft-bot.service` has no `[Install]` (a reboot can never start a run) and `Wants=hft-scorer.service`;
    `hft-scorer.service` passes `--exclude-wallet-file` (our fills must never count as a leader's inflow).
    `close_out.sh` (status / nonces / sweep, dry run by default, never run on a box). The runbook is rewritten for the new
    box; the trial's steps are under History.
    (k) **The scorer** (`pump_scorer`, uncommitted): a creator whose consistency block is measured and not consistent is
    refused at listing (`creator_inconsistent`; held out −0.016 per SOL against +0.062). Dry run on the saved 2026-09-21
    state: 0 entries written — 1,176 dormant (the state is 288 h old against the 168 h rule), 747 refused by the gates
    (no_motion 358, not_leader 227, undecodable 125, same_entity 27, creator_inconsistent 10).
    (l) **Measured on the laptop** (`docs/review_2026-10-03/measure/hotpath_laptop.log`): one BUY copy costs 45 µs to build and sign, of which
    the signature is 20 µs; the first batch of 7 leaves 0.31 ms after the decision and the last of the 35 copies about
    1.6 ms; a whole record that acts, replayed from run_8's frames with the 35-path table, takes 2.0 ms at the median (18
    buys, worst 4.4 ms); 21 of 25,545 records held the decision thread for more than 1 ms, four of them 9–10 ms (the 2 MB
    list record 9.0 ms; the book checkpoint). Under half a millisecond is recoverable on the first copy (hand each copy off
    as it is signed; compile the message once per intent) — small against the ~40 ms after the send. The box's figures
    are owed; the two histograms `in_box_first_us_hist` / `in_box_last_us_hist` are in every run's counters.
    (m) **Corrections to earlier entries and documents.** 92: "across the whole registry 824 wallets pass everything,
    enough to refill the slots" — 824 is the leader count over every scored wallet; in the registry 778 pass every gate
    and all are dormant; each returns only on its own next trigger, so the list is EMPTY at the first round after a
    restart and refills over about a day [estimate]. 92 and CLAUDE.md: the scorer's listing requirements were committed
    on 2026-10-03 (`ed2a103`), not "uncommitted". The trial's "1.0 ms in-box path" (TRIAL_REPORT §3, NEXT_SESSION,
    PLACEMENT_LEVERS) was measured with a 1 ms idle sleep and a 0.5 ms merge hold, since removed, and before the 35-copy
    burst: it is not today's figure. `program/PARITY_2026-09-30.md` §2.2: the two guards do not ask the same question
    (ours passes on any re-buy of a held coin — 29 of 377 acted copies; his passes on a failed buy). `SPEC_CORE` §8: the
    212 re-issue row is unreachable at offset 1; the curve's 6004 is not slippage. `bot/SPEC.md` §7.6: the journal line
    is queued before the send and written after it. NEXT_SESSION "Found 2026-10-02" item 4: the old guard could not KILL
    `bot/out_burst` at all. E-01 as first reported ("we overpay 13× on uncontested slots") was wrong: with the tip-paid
    winners removed from his price-per-CU, **we bid less than the target on every contention band** (2.9M lamports
    against his landed p50 4.9M / 9.4M / 23.0M / 39.1M at 0 / 1 / 2–3 / 4+ rivals). `docs/RELAY_FACTS.md`: the
    2026-10-03 re-read (node1's page: 0.002 SOL minimum tip; bloXroute: plain-text submit on regional endpoints only;
    Nozomi: durable-nonce transactions may be deprioritised; Sender's 50 TPS without a stated scope).
    (n) **Not done, and why.** Signing the second batch off the pinned core, the book's 10-second serialisation and the
    bookkeeping before the decision (B1, B4, B6): measured first, to be decided on the box's numbers. Relaxing SPEC §7.6
    so each copy leaves as it is signed (B5): the user's. The scorer's contention-band export and a bot filter on it (the
    "most-contested third" of step 5): the user's decision on how the test selects it. The console's bot-side events.
    The blind-entry paper arm. Recovered positions' P&L (F10), the paper P&L without priority fees (C7), a bounded
    direct buy counted decodable (G8), `accepts_v1` per lane in the config (E-07). No program change: nothing found is
    worth a redeploy.
    (o) **For the user** (`docs/REVIEW_2026-10-03.md` §5): the size inside 0.01–0.05; how the live test selects the
    most-contested third; the bids; node1's tip floor; whether neutral wallets (+0.067 per SOL, under the bar) act; the
    Helius plan and the credit caps; the spend gates; the scorer's restart; acting before the outcome; the guard on a
    re-buy; retiring the trial's configs and engines; commit and push.

95. **2026-10-04 — The user's answers to the review's decision list: 0.05 SOL a position stays; node1's minimum tip is
    0.001 SOL; act only on triggers with edge.** After the hand-over of decision 94 the user wrote: "node1 minimum tip is
    0.001, keep the 0.05 position size" and "we need to act on trigger which have edge … only".
    (a) **Position size 0.05 SOL** (`risk.max_sol_per_position` in `bot/config.live_tiers.json`, its shadow twin and
    `config.burst.json`) — confirmed by the user; the review's decision 1 is closed.
    (b) **node1's minimum tip is 0.001 SOL** [user, 2026-10-04 — the account holder's word, which overrides the public
    page's "Minimum tip 0.002" read on 2026-10-03]. The engine's node1 tips (1,100,000 lamports on buys, 1,000,000 on
    sells) clear it; `relays.node1_*.min_tip_lamports` stays 1,000,000; the review's decision 4 and finding E-04 are
    closed. Still true: the stale-nonce probe cannot see a silently dropped tip, so node1's landing share in the first
    live window is the proof.
    (c) **Only the rows the study puts above the +0.081 bar act in a run that sends.** In the five engine files a config
    that sends reads (`FINAL_MATH_ENGINE_L1`, `_L1_guard`, `_L1_probe`, `_L2`, `_L2_probe`) the row `neutral|strict,
    consistent` (+0.067 ± 0.002 per SOL at position 1, held out — under the bar before any landing cost; 143 of the 500
    entries of the 2026-09-21 list) is `act: false`; wallets `hot` / `strict` (+0.1245) and creators `good` / `strong`
    (+0.100, hold5) act. The shadow engine `FINAL_MATH_ENGINE_v2` keeps the study's flag, so the class is still valued
    on paper (the option "paper only"); the scorer still lists those wallets, the bot skips them as `class_no_act`.
    Test `only_rows_above_the_bar_act_in_the_engines_that_send`. My reading of the user's sentence, stated to the user;
    reversible by one flag. Rejected: leaving the study's `act: true` for a run judged against the bar — a perfect
    fill on that class still loses to the target.
    (d) **The second half of "only triggers with edge" is not built**: the least-contested third of leads never clears
    the bar at any arrival (decision 72), and nothing selects the contested leads today (the review's HI-3). It needs
    the scorer to export each lead's contention band and a bot filter on it; offered to the user as the next build.
    (e) **The hourly cap is unchanged (0.5 SOL an hour) pending the user's number.** Explained to the user: it adds up
    the size of every buy SENT in the last hour, landed or not, so at 0.05 SOL it admits about 9 sends an hour and then
    skips every further trigger of the hour — the first nine, not the best nine; the money actually at risk is bounded by
    one open position (0.05 SOL) and the run's loss stop (0.25 SOL), not by this cap. Recommended to the user: 3 SOL an
    hour and 0.15 SOL an hour of failed-copy fees (the trial's approved value), so neither throttles the 50-send test.

96. **2026-10-04 — The user's second set of answers: select per lead on money after fees, not by class; test other exits
    on the least-contested leads; export the lead's side wallets; rank for our use; more than one position; a faster
    hourly pace; keep the target's exit arms in the live test. A declared study (22) decides what follows from them —
    and corrects itself and decision 72's figures on the way.** The user: "i dont mean to remove the wallets below the
    bar, but at the same time, we dont need anything which make us lose to fees or breakeven at the end of the trade";
    "for the least contested wallets test them against another strategies like hold for some slots … if they dont get us
    money, ignore them"; "let the scorer get us the side wallets of the wallet we follow and see if landing behind the
    follow wallet and his side wallets can get us money"; "give me the optimal ranking for these follow wallets for our
    use case"; "we can have more than 1 position live, and increase the hourly cap for number you see get us the
    efficient results in the least amount of time"; "we dont need our live lands to be behind uncongested wallets and
    counted as position 1 … check this case and tell me if i'm correct"; "keep the shadow arms of the target wallet all
    type of exits strategies for the live test".
    (a) **95(c) is reverted: I had misread the user.** The consistent-neutral wallet row acts again in every engine file,
    as the study has it (test `every_shipped_engine_keeps_the_studys_three_acting_rows`). What acts is selected per
    LEAD by the scorer, not by switching a class off.
    (b) **Said to the user, because the rule cannot hold as stated at the test's size:** fees are fixed per transaction
    (about 0.0044 SOL per landed round trip, 0.0018 per miss), so at 0.05 SOL a position EVERY trade loses to fees;
    "nothing that loses to fees" is judged per SOL at the study's 1 SOL scale, and the 0.05 SOL test measures landing.
    **[CORRECTION 2026-10-04, decision 97(c): "every trade loses to fees" is wrong. A position-1 fill clears its own
    fees from about 0.02–0.045 SOL up (+8.1% per SOL at 0.05 SOL on the leads the gate keeps, with no delay); it is the
    reverted copies that sink the 0.05 SOL test — break-even 0.08–0.105 SOL at the bar's arrival.]**
    (c) **Study 22** (`research/docs/study_final/results/22_edge_only_selection/`: `DECLARATION.md` written before any
    figure, `RESULT.md`, tables of four runs). **It corrected itself, and 21e / 21f with it:** the first two runs used
    every hot lane-W row in scope — `21_placement_levers`' population — a quarter of which are creation-slot triggers
    (age 0) the bot never acts on (found by the scorer batch's cross-check: 72% of age-0 hot triggers carry a side buy
    against 18% at age ≥ 1). Runs 3–4 use the bot's population (coin age 1–300 slots, curve ≤ 60 SOL; 143 leads, 3,636
    held-out triggers); three run-2 conclusions did not survive and are withdrawn (the five-slot hold on the
    least-contested third; the side-inclusive price floor; the size of the ranking's gain). On the bot's population,
    held out, 1 SOL, a refused send 0.0018 and a fill 0.0023 beyond the study's tips:
    - *The user's claim holds in substance.* A position-1 flip behind the least-contested third of leads nets +0.024 per
      SOL filled at the bar's arrival (113) and +0.013 at the trial's (175), against +0.094 / +0.089 behind the
      most-contested third, and those fills are 41–44% of all position-1 fills. Not literally "no edge" (+0.092 at
      position 1 with no delay; +0.029 on a trigger with no stranger in its slot) — but a pass line counted over every
      lead is met largely by fills that earn little.
    - *No other exit rescues them.* Flip, hold5, hold10, trail, the target's ladder, flow, flowx, harvest: the arm chosen
      on the first half (`flow`) is ahead of the flip by about 0.01 per SOL and not separated; hold5 is not ahead on the
      confirm half (+0.009 ± 0.007 on our fills). **The engine's flip stands for every lead.**
    - *Side wallets.* 19–21% of the bot's hot triggers carry a side buy; only 6 of 143 leads have them on most triggers.
      A fill right after the side wallets earns about half to two thirds of a fill behind a lead that has none (+0.087
      against +0.154 on the middle third, +0.146 against +0.211 on the most contested) — it pays, less. A price floor
      moved by the lead's own median side volume gains nothing (−0.0001 ± 0.0001 per send, paired): **`landing.guard_rule`
      stays `tight`.**
    - *The ranking.* Of four scores computed on one half and judged on the other — the lead's edge, its contention, their
      product, and **its own EV per send at our arrival (its position-1 flip when no stranger is ahead at 113 indexes ×
      how often none is, minus the misses)** — the last is the best: its top third earns +0.030 ± 0.004 per send (net
      +0.082 per SOL filled; +0.070 at arrival 175) against +0.023 by edge and +0.016 for the list taken whole (+0.056 /
      +0.046). It is not "the most contested leads": the top third holds 22 least-contested, 13 middle, 12 most-contested.
    - *The gate "score ≤ 0 → not listed"* fails the test declared for it: the 40 leads it refuses still earn +0.0045 ±
      0.0019 per send at arrival 113 (net +0.019 per SOL filled) and +0.0023 ± 0.0018 at 175 (+0.012). They are leads at
      about break-even. **Kept ON by the user's rule ("nothing that loses to fees or breaks even"), stated as such**;
      `--no-arrival-gate` re-admits them, and they come back by themselves if our arrival improves.
    - *Limits.* An archive replay with the study's ideal guard; with today's floor at arrival 175 it fills 12–17% of sends
      on the upper thirds — the trial's 7–13% — but values the fills far above what the trial's nine guarded fills earned.
    (d) **Decision 72's figures are superseded on the bot's population** (its direction holds: the edge rises with
    contention, arrival is the lever): position-1 edge by third +0.092 / +0.140 / +0.194 (there +0.038 / +0.117 / +0.166);
    the most-contested third nets +0.094 per SOL filled at the bar's arrival and +0.089 at the trial's (there +0.081 /
    +0.073); the thirds' bounds are 0.70 / 0.88 (there 0.62 / 0.80 — the engine's `guard_rule` and fee-rule blocks still
    carry those; both rules are OFF and must be re-derived on the bot's population before either is switched on).
    Rule added to CLAUDE.md §7: an archive analysis uses the population the bot acts on.
    (e) **The scorer** (`pump_scorer`, uncommitted; `docs/review_2026-10-03/fixes/batch7_scorer.md`): per wallet, over its
    triggers the bot would act on (≥ 0.5 SOL, coin age 1–300 known, curve ≤ 60 SOL), `ev_arrival`, `fill_share_arrival`,
    `contention_share` / `contention_tercile` (bounds 0.70 / 0.88), `side_share`, `side_sol_p50_all` and the side
    wallets' IDENTITIES (a bounded per-lead store; at most 8, each seen on ≥ 2 triggers) in `bot_hints`; the follow
    list's wallets ordered by `ev_arrival` inside each tier; the gate `no_edge_at_arrival` (≥ 10 measured triggers and a
    score ≤ 0). Flags `--arrival-gap` (113 — the bar's arrival, to be replaced by the bot's own measured landing gap),
    `--arrival-miss-cost`, `--arrival-fill-cost`, `--arrival-min-triggers`, `--arrival-trigger-min-sol`,
    `--arrival-max-age-slots`, `--no-arrival-gate`, `--contention-mid-min`, `--contention-high-min`. One optional element
    added to the stored outcome (the count of strangers in the trigger's slot), read back as unknown from older files;
    **a checkpoint written by this build is not readable by the previous one — copy `state.json` aside before its first
    start.** Our own excluded keys no longer count as strangers behind a lead (a copy of ours landing first would have
    delisted the leads we copy best). Tests 363 → 384, clippy clean. Dry run on the saved 2026-09-21 state (everything
    dormant, so nothing is written): 759 registered wallets pass every gate, 79 carry an `ev_arrival` (only 40 hours of
    rows could back-fill the stranger count), 31 are refused by the arrival gate. **The selection needs fresh data: a
    wallet is ordered and gated by it only after 10 measured triggers; until then it is listed by the old rules.**
    (f) **Spend gates, delegated by the user** (`risk` in `bot/config.live_tiers.json`, its shadow twin, `config.burst.json`;
    the L1 engine's own ceiling raised with them): `max_open_positions` 3 (at most 0.15 SOL in positions at once);
    `max_sol_per_hour` 8.0 (turnover: it never binds below about 150 sends an hour); `failed_copy_fees_sol_per_hour` 0.15
    (the trial's approved value: about 83 misses an hour — the real pace limit); the loss stop stays 0.25 SOL a run and
    is what bounds the money. At the trial's miss rate that is about 95 sends an hour, the 50-send read in about half an
    hour, and the loss stop ends a run that fills nothing after roughly 130 sends. More than one live position at a time
    has never run live (the trial ran with one): the shadow twin runs it first.
    (g) **The landing test is read on contested leads.** Nothing selected "the most-contested third" (the review's HI-3):
    the landing report now prints first the position-1/2 figures over the middle and most-contested thirds — the
    population the pass line (≥ 24%) and the stop line (< 13% after 50) are read on — then the least-contested third
    apart; and a fill behind the lead's own side wallets only counts as position 1 (`k_strangers`), as in the study,
    now that the list carries their identities (batch 8).
    (h) **The target's exit arms stay on as shadow arms in the live test** (`docs/review_2026-10-03/fixes/batch9_arms.md`).
    Seventeen paper arms beside the ten: his schedules L40, L35, L30, each plain, with his one conditional hold (`+cond`: a
    scheduled chunk is skipped while the price is at least 1.10 × the price at his previous chunk) and with one deferral
    at most (`+cond_cap1`); `hold6+cond`; and the ladder families late60, 40late, quick35_t1, twap, 20x5, 17x5_15,
    35_30_30. His schedule D was already there as `hold6`, and `green1` is `hold6+cond_cap1`. Each is verified bit for bit
    against the study's own replay (`06_tails_exit_replay/tails_replay.py`, imported unchanged) on eight recorded rows with
    their tails: 272 runs. In a live run the same arm set is also opened on OUR OWN fill (rows `paper_live_fill`, with the
    position's id), so each arm can be set beside what our exit realised on the same position. Switches
    `paper.arms.study`, `paper.arms.target`, `paper.late_default`, all on by default. `bot/scripts/analysis/arms_report.py`
    prints, per arm, the mean per SOL with a coin-clustered SE, the paired difference against the engine's own exit, the
    split by lane and by the lead's third, and TIE SETS, never a bare winner. Said to the user: at 0.05 SOL each sale's
    fixed cost is about 2% of the position, so his chunked schedules start behind at this size — read them in the report's
    "before landing costs" column; and with 27 arms the best one on a small run is noise until its paired difference
    clears two standard errors.
    (i) Withdrawn from 95: (c) (the class switch), (d) and (e) as written (the hourly cap is 8.0; the contested-third
    selection is the report's split and the scorer's order, not a bot filter).
    (j) **What more than one position needed in the bot** (`docs/review_2026-10-03/fixes/batch8b_multi_position.md`; every
    live run so far had one). The balance a new buy is sized against now subtracts what the buys in flight have committed
    (three buys could be approved against the same lamports; three 0.05 SOL buys at once need 0.1727 SOL on the key). The
    loss stop no longer adds back buys that have not debited the balance — with three in flight it read up to 0.15 SOL low
    against the 0.25 stop. **At most one position per coin** (`risk.max_positions_per_mint` 1, skip `mint_held`, shadow
    too): what every run so far had by construction; the study valued each trigger alone, and two of our positions in one
    coin move each other's price at larger sizes; cost, measured on two recorded windows: 3 of 25 acted triggers were a
    second lead on a coin already held. A live config needs at least as many nonce accounts as positions. The stuck-holder
    alarm fires per holder, not only when every slot is taken.

97. **2026-10-04 — The user's third set of questions: which coin ages the bot trades, landing between a lead and its
    side wallets, and the least position size that does not lose to fees.** Evidence:
    `research/docs/study_final/results/22_edge_only_selection/RESULT_addenda_F_to_I.md` (declared before each run;
    descriptive or exploratory — no money rule changes here).
    (a) **Coin age.** The bot buys in a coin's creation slot on lane C only (a listed creator's launch, engine row
    `coin_age_slots [0,0]`) — the same selection the target uses on his age 0–1 lanes (decision 61). On lane W it copies
    a listed wallet's buy only on a coin 1 to 300 slots old (`[1,300]`). Outside that window, [measured] on the archive:
    *creation slot* — 26% of hot wallet triggers, but 94% of them from wallets that mostly buy in creation slots, which
    the scorer's `creation_buyer` gate keeps off the list; 72% are followed by a bundle of side wallets, a fill after it
    earns +0.061 (flip) / +0.090 (hold5) and half of that one stranger later. **No change**: opening it needs a list of
    creation buyers, a floor that allows the bundle and a declared confirmation — not before the main lane lands.
    *Older coins* — age 301–3000 and unknown age are 15,347 hot triggers against 23,541 inside the window; at our
    arrival a send there earns what a send inside earns (+0.0157 / +0.0145 against +0.0123 per send at arrival 113, both
    halves positive). **Decided (routine, paper only): a paper family in the bot on lane-W triggers skipped for age
    only** (`paper.age_out`, default on), so the shadow window and the live test confirm or refuse it on new data; the
    engine's window stays `[1,300]` and widening it is the user's decision after those rows.
    **Built 2026-10-04** (`docs/review_2026-10-03/fixes/batch10_age_out.md`): `decide` split into one admission
    function with an age rule (enforce | ignore), so a paper copy passes the very gates a buy does except the age and
    our own state (caps, nonces, list age, KILL stops it too); `decide` proven unchanged against a verbatim copy of the
    old function on 600,000 seeded inputs; rows `ev = "paper_age_out"` with `age_slots` and `skip`; replay of two
    2026-10-03 recordings byte-identical with the switch off, and only added rows with it on (13 copies from 34 age
    skips; the rest under the 0.5 SOL floor). Bot tests 613 / 567 / 557, clippy clean. To know before widening: on a
    coin whose creation the bot never saw, its launcher and mint are unchecked (the self-buy check and the mint check
    would need wiring); a cold-started run puts most copies in the unknown-age bucket; about 21 KB a row, two rows a
    copy — watch the disk on a long shadow window.
    (b) **Landing between the lead and its side wallets** (the user: "we can land in between … the target did it
    before, since the side wallets don't execute atomically"). Correct, and measured: on the bot's population 18.5% of
    triggers carry a side buy; on 77% of those it is the very next transaction (no room), on 23% there is room; someone
    landed in between on 14%, the target on 6 of the 63 he was present on. Such a fill earns +0.118 ± 0.004 per SOL
    more than a fill after the side wallets. At our arrival it is rare: +0.0005 per send at arrival 113, +0.0015 at 20,
    +0.0038 at 5 — arrival decides it, not the bid: the side wallets that sit at the next index were sent with the
    lead. The bot already takes such a fill (the floor is set right behind the lead); the scorer's score values it at
    position 1, conservative by that much. No change.
    (c) **The least size.** With every send filled at position 1: 0.021–0.045 SOL by the lead's third (0.026 on the
    leads the gate keeps, 0.038 over every hot trigger). With the misses at the bar's arrival: 0.080 SOL (top third by
    the arrival score), 0.105 (the leads the gate keeps), 0.133 (every lead); at the trial's arrival 0.10 / 0.14 / 0.18.
    At 0.05 SOL the test costs about 0.10–0.16 SOL per 100 sends. This corrects 96(b). **The size stays 0.05 SOL (the
    user's, decision 95) for the landing test**; put to the user: once the test shows the position-1 fill share on the
    kept leads, the first size meant to earn is 0.15–0.25 SOL when that share is at least 0.30 (net +0.025 to +0.063
    per SOL filled in the replay), and no size when it is under about 0.13.

98. **2026-10-04 — Act on the first sight of every trigger (the user).** The user: "we need to act as fast as possible
    for all our triggers"; approved on the condition that the triggers are "only buy or create which can fail or
    succeed, not a sell or other instructions which we act on with buy without the lead really trying to buy".
    (a) **The condition holds** [code, `bot/src/detector/mod.rs` `detect`]: a trigger is only a launch, or a trade
    decoded by tier 2 from an instruction whose program is pump / PumpSwap itself or one of the four verified terminals
    (Axiom, Padre, Pump mobile, GMGN), signed by a listed address (or a launch naming a listed creator); any other
    program touching pump is discarded as a router, a pump instruction that is not a trade is ignored, a transaction
    that buys and sells the same coin is discarded, and a sell is a trigger that never opens anything (`decide`:
    `listed_but_sell`). The five bot programs excluded from the trigger feeds are none of the four terminals.
    (b) **Changed:** `Config::live_rules` no longer refuses `streams.act_without_outcome` (91(m) lifted);
    `bot/config.live_tiers.json` and its shadow twin set all four cells (`bam_preconf` and `shreds` × `C` and `W`);
    the config tests now pin the cells on in both files and accept every cell on a config that sends. Tests 613 / 567 /
    557, clippy clean; check-config OK on both files with placeholders filled
    (`docs/review_2026-10-03/configs/check_config_d98_*`). `config.tiers.json` (the measurement config) keeps `false`.
    (c) **What a false sighting costs** [design + measured]: lane C — our buy finds no curve and fails (≈0.0018 SOL);
    lane W — the guard's tracked-wallet check (`tracked_min` 1 on every live wallet row) reverts our buy when the lead
    does not hold the coin (≈0.0018 SOL); if the lead already held it from an earlier buy our buy lands without its
    lead's inflow. Bounded by: one unconfirmed trigger per lead at a time, the lead held back `unconfirmed_suspend_slots`
    (2,250 ≈ 10 min) after one the backbone never confirmed, the mute of leads whose transactions keep failing, one
    position per coin, and the failed-copy fee meter (0.15 SOL an hour). On the laptop's sample shred launches were
    false 0 of 11, shred wallet buys 10 of 57 (review §5 item 9); the shadow twin's per-cell counters measure it on the
    box. Whether it is faster: whichever feed shows a trigger first decides — nothing earlier exists; how much the shred
    tier leads at the box is still [pending] (`docs/SHRED_FEED.md`).

**From 99 on, the decision log continues in `~/SYSTEM_LIVE/docs/DECISIONS.md`** (99: the running system moved there on
2026-10-04 with its history; this copy is frozen at `fe50f6d`).
