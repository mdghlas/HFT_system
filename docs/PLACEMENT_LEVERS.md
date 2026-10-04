# Placement levers — landing first behind contested wallets (2026-09-27)

> **Correction, 2026-10-04 (DECISIONS 96, `research/docs/study_final/results/22_edge_only_selection/RESULT.md`).** The
> tercile figures on this page (21e, 21f) were computed on every hot lane-W row in scope, a quarter of which are
> creation-slot triggers (coin age 0) the bot never acts on. The direction holds — the edge rises with contention and
> arrival is the lever — but on the bot's own population (coin age 1–300 slots, curve ≤ 60 SOL) the numbers are: 
> position-1 edge by third +0.092 / +0.140 / +0.194 (here +0.038 / +0.117 / +0.166); the most-contested third nets
> +0.094 per SOL filled at the bar's arrival and +0.089 at the trial's (here +0.081 / +0.073); the least-contested
> +0.024 / +0.013 (here +0.005 / −0.001); the thirds' bounds 0.70 / 0.88 (here 0.62 / 0.80). The per-lead guard and the
> contention fee premium of §5 must be re-derived on that population before either is switched on.


Written for the user and for a future session resuming the build. Every figure is tagged **[measured]** (computed in this
tree, file named), **[doc]** (vendor or Agave source, URL in the lens reports), **[inferred]** (a reading of measured
numbers) or **[untested]**. Scripts, JSON and results: `research/docs/study_final/results/21_placement_levers/` (the
`RESULT_*.md` files; the seven lens reports and 16 refutations of the review are in `lever_review/`). Session log:
`research/docs/study_final/results/SESSION_LOG.md`. Decision: `docs/DECISIONS.md` 72.

All archive figures are at 1 SOL, net of pump.fun fees and the study's tips, with the clustered standard error by coin.
"Position 1" = behind the lead and its own side wallets with no other buyer ahead; "position 2" = one other buyer ahead.
"Index gap" = how many transactions of the block sit between the lead's buy and ours (about 4 per millisecond of block
time in the recording, `research/docs/target_live/ENTRY_LATENCY.md`; a loose scale).

## 1. The answers

1. **Keep the contested wallets. The user is right, and the held-out data says it more strongly than the argument did.**
   Leads were split into thirds by how often their triggers drew two or more rival buyers in the first half of the
   recording, with the target removed as a rival; their edge was then measured on the second half only
   [measured, `RESULT_heldout_arrival_sight.md` §A]:

   | lead third (first-half contention) | position 1, second half | position 2, second half |
   |---|---|---|
   | least contested | +0.038 ± 0.002 | +0.021 ± 0.003 |
   | middle | +0.117 ± 0.004 | +0.062 ± 0.004 |
   | most contested | +0.166 ± 0.005 | +0.117 ± 0.005 |

   The difference is +0.128 ± 0.006 per SOL. Contention persists from one half to the other (rank correlation 0.55 over
   363 leads). The least-contested third never clears the +0.081 bar at any speed, even directly behind the lead
   [measured, `RESULT_arrival_by_tercile.md`]. A list scored for landability would have kept exactly that third.

2. **Speed of arrival at the leader is the lever, and on contested leads the bar is within reach.** Net per SOL deployed
   on the most-contested third, with the trial's position-1-only guard and the trial's costs (0.0018 per refused send,
   0.0044 per round trip) [measured, second half, `RESULT_arrival_by_tercile.md`]:

   | our index gap behind the lead | first by arrival | net per SOL deployed |
   |---|---|---|
   | 175 (our trial) | 24% | +0.073 |
   | 113 | 30% | +0.081 (the bar) |
   | 64 (the target's median) | 38% | +0.090 |
   | 35 (the fastest rival's median) | 45% | +0.100 |
   | 5 | 74% | +0.143 |

   Closing 175 → 113 is about 15 ms of block time; 175 → 64 about 30 ms [inferred scale]. On the whole list the same
   speed is worth much less on the three thirds together (+0.049 at 64), because a slow copy is only ever first on the uncontested triggers, which pay
   nothing: at gap 175 the fills we still win average +0.030 against +0.089 at gap 0 [measured,
   `RESULT_heldout_arrival_sight.md` §B]. That is why the trial's nine clean fills earned about +0.8% gross.

3. **A faster data feed is not the lever.** Every feed we can buy is within about 10 ms of LaserStream: pre-confirmations
   lead by 7–9 ms at the median (p90 14–38), node1's Tx Stream leads Helius's WebSocket by 4.6 ms (max 17)
   [measured, decision 70, `bot/BUILD_LOG.md` 2503–2513]; run 4 showed no fill-rate change from the feed. The gap to
   the crowd is about 50 ms and it sits after our send (§4).

4. **A higher priority fee is not the lever on its own.** On Agave the leader orders its queue by fee per cost unit, but
   only among transactions queued at the same moment; with spare block space a transaction is scheduled on arrival
   [doc, verified twice against the Agave source: `transaction_priority.rs`, `scheduler_controller.rs`,
   `greedy_scheduler.rs`]. The rivals ahead of us in the trial paid 0.9M µlamports/CU against our 12.9M and were still
   ahead, so they had already executed [measured, trial §3]. A flat fee rise on every copy multiplies the miss cost, because
   every included-but-reverted copy pays its priority fee (decision 34).

5. **More copies and more relays: yes, as different paths and different bids under one nonce; no, as retries.** Copies
   that lose on a durable-nonce lane are rejected before execution and cost nothing [doc, Agave `check_nonce_semantics`;
   `program/SPEC_CORE.md:252`]. That makes a burst of several distinct copies free except for the one that lands. Tip
   accounts do not matter: node1's twenty accounts are one service, open to anyone (the user, from node1, 2026-09-27).

6. **Jito: rare by count, not by value, and on his wins it is a bundle lane.** Of his 728 copy fills placed against a
   recorded trigger, the included copy went through [measured, `RESULT_target_copies.md`]:

   | lane | fills | what the winning copy carried |
   |---|---|---|
   | node1 | 178 | priority 44M µlamports/CU + 0.0011 SOL tip |
   | no relay tip at all | 165 | priority 564M µlamports/CU ≈ 0.055 SOL |
   | Jito | 114 | bundle tip 0.103 SOL, no priority fee |
   | Helius Sender | 78 | tip 0.031 SOL |
   | Nozomi, bloom and five unidentified relays | 193 | 0.0011 SOL tip + modest priority |

   About half of his contested wins were bought with a 0.03–0.10 SOL bid. When he beat us in the trial he paid 50M/CU
   twice, used a Jito bundle twice and 0.38M/CU once [measured, n = 5].

7. **His data feed is mostly the same class as ours.** 95% of his copies sit behind the lead, 64 positions back at the
   median, ahead of the fastest other buyer by only 14 [measured, `RESULT_crowd_timing.md` §3]. **But about 5% of his
   copies execute before the lead's buy in the same block:** 31 of his 639 guarded copies that share a slot with the
   lead's recorded buy, confirmed by his own on-chain guard failing with "the wallet has not bought yet"; and 56 of his
   1,241 landed copy buys sit ahead of every tracked trigger of their slot [measured, `RESULT_heldout_arrival_sight.md`
   §C; decision 55]. No post-execution feed can produce that. On a few wallets, some of the time, he knows the lead's
   buy before it executes. The mechanism is unknown, and his measured wins (the 728 placed fills) do not depend on it.

8. **How many copies he sends per intent is not observable on his main route.** On his old guarded route, where losing
   copies are visible, it was 10–20 per intent and 150 on one signal [measured, `research/docs/target_live/CENSUS_RESULT.md`].
   On his durable-nonce route only the winner reaches the chain. What the winners show is that each intent carries several
   different copies: the "attempt" byte of the winning copy is an index into a table of relay-and-bid configurations, not
   a retry count. Values 8 and 9 never win, value 10 carries no priority fee (the Jito tip-only configuration), 0–2 carry
   33–41M/CU and 6 carries 88M/CU [measured, `RESULT_target_copies.md`; the table reading is inferred]. The "104 copies per intent" figure from
   the review was refuted; it multiplied two maxima that do not belong to one intent.

## 2. What the trial's bot did not do that he does

| he does | we did | kind of change |
|---|---|---|
| several copies per intent with different bids and paths, one nonce, so the cheap copy wins when it is enough and the expensive one when rivals queue [inferred mechanism] | one copy per lane, same bid on every copy; the fastest identical copy always won, so Jito never landed a buy | code: burst builder |
| a real Jito bundle lane: a losing bundle is never included and costs nothing | Jito's plain sendTransaction proxy, not sendBundle | code: bundle lane |
| a tipless high-priority copy through a staked path (23% of his wins) | no tipless buy lane (the tipless helius_rpc lane carries only reclaims and sweeps) | code: tipless buy lane; confirm with Helius that its sendTransaction rides staked connections |
| a bid that grows with the slot's contention (1.3M → 47M µlamports/CU) | a flat 12.9M/CU | engine rule from the scorer's per-lead hints |
| ten relay lanes | three, one of them broken until run 4 and dropping every other copy | config + node1 keep-alive and quota raise |
| CU limit about 97k | 140k for about 78k used, and no loaded-accounts-data limit (the cost model then charges the 64 MiB default) | template change after an SVM measurement; about +40–75% priority per lamport at the same miss cost |
| (not observable) | HTTP pool that goes cold after 90 s idle, no Sender warming ping; node1 QUIC with no keep-alive | small code |
| sizes 1.2–5 SOL (mean 2.74) where a 0.03–0.10 SOL bid is affordable | 0.01–1 SOL | spend gate, the user's call |

## 3. How he wins a contested slot

**Measured.** He copies the hottest leads: his 83 leads draw two or more rivals (himself counted among them) on a
median 0.81 of their triggers against 0.67 for our hot list, and pay 2.2× as much at position 1 [`RESULT_lead_rivals.md` §3]. Of his copy intents that reached the
chain, 36% bought; of those fills, 82% were first on contested slots [`RESULT_target_copies.md`,
`RESULT_target_contention.md`]. His winning copy's fee rises with the slot's contention while his node1 tip stays flat.
Losing copies of an intent that did reach the chain carry priority fees from 63k (p10) to 2.04B (max) µlamports/CU.
He sends cheap and expensive copies together.

**Mechanism [doc].** An Agave leader releases block space linearly over 350 ms of the slot. Each scheduling pass pops
its queue in order of priority, which is fee ÷ cost. The cost counts the *requested* compute-unit limit and the
*requested* loaded-data limit. Ties go to the oldest arrival. So a copy that arrives while rivals are still queued is
ordered by its bid; a copy that arrives after they were scheduled cannot pass them at any price. On BAM leaders, about a
third of stake, a periodic auction orders each interval by bid instead. There, arriving inside the rivals' interval and
bidding more buys position [doc, lens reports; the BAM interval length is not published].

**Inferred.** His burst puts copies on several paths, so one of them is usually the fastest to that slot's leader; no
single relay wins more than about a quarter of his fills. Under one nonce the scheduler then takes the highest bid it holds. He pays
the high bid only when rivals were queued with him, and nothing for the copies that lose.

**A correction to my own earlier statement.** I wrote that his leads' fastest rival sits at index gap 113 against 35 on
our hot list, reading that as "his crowds are slower". The 113 excludes him and the 35 counts him as a rival, so the
comparison is invalid. With him removed on both sides, crowd speed per lead persists (rank correlation 0.75) and the
slowest-crowd third of leads pays only +0.057 at position 1 against +0.135 for the middle third [measured,
`RESULT_heldout_arrival_sight.md` §A]. A slow-crowd filter is not the answer either.

## 4. Where our copy loses its time

| stage | time | status |
|---|---|---|
| trigger seen → copy queued for sending | 1.0 ms median | measured (trial §3); the moment the bytes leave the box is not stamped |
| box → relay edge in Frankfurt | 3.6–3.9 ms round trip | measured, one spot check (`bot/BUILD_LOG.md` 2169–2173) |
| cold connection when a lane idled over 90 s | +3–8 ms on a share of sends | inferred from `bot/src/relay.rs:448-453` (the trial's client; since 2026-09-30 `bot/src/relay/http.rs`, same 90 s idle timeout until plan C1) and the 30–80 s send cadence |
| node1 lane | every other copy lost on a closed connection | measured (run 4) |
| better sight from any feed | at most 7–10 ms | measured (decision 70, node1 hour) |
| our copy executes after we send it | about 66 ms (seen back 74 ms, less the ~8 ms feed lag) | measured / inferred |
| the crowd executes after we first see the lead | about 25 ms at the median | measured on 33 contested triggers |
| **unexplained gap between our send and execution, against the crowd** | **about 40–50 ms** | **untested: relay → leader distance, the leader's region, or the leader's queue** |

Everything we control inside the box is small. The big term sits between the relay and the leader, and nothing in the
tree splits it yet. The trial's recordings on the VPS can split it by relay and by the slot leader's location without
spending SOL (§6 step 1). That split decides between two roads. If the gap is geography (leaders outside Frankfurt), the
fixes are regional endpoints, a second box, or sending only on nearby leaders. If it is the relays' path or the leader's
queue, the fixes are the burst, the bundle lane and the tipless lane.

## 5. The levers, ranked by evidence and cost

| # | lever | evidence | cost | how it is tested |
|---|---|---|---|---|
| 1 | Keep contested leads; weight the list toward them; drop the least-contested third | held-out, z 22.9 (§1.1) | scorer rule from existing hints, no SOL | already measured on the archive |
| 2 | Per-lead guard: count the lead's own side wallets in the reference price; admit one stranger ahead only on the most-contested third (position 2 pays +0.117 there, +0.021 on the least-contested third; at gap 64 it lifts profit per send from +0.034 to +0.051 and stays above the bar at +0.085 per SOL deployed) | held-out (§1.1, `RESULT_arrival_by_tercile.md`); the trial's σ rose from ~0.10 to ~0.3 when side wallets were not counted | engine rule + template, no SOL | archive replay, then the live run |
| 3 | Split the ~50 ms by relay and by leader location from the trial's recordings | the one unmeasured term that decides 6–9 | half a day on the VPS, a few thousand credits for block leaders, no SOL | a script over `relay_log`, `buy_landed` and the recorded frames |
| 4 | Priority per lamport: CU limit 140k → measured need, set the loaded-data limit | Agave cost model [doc]; our buy uses ~78k CU | SVM measurement on the VPS, no SOL | tightest pair with zero compute or data-size failures |
| 5 | Warm paths: Sender warming ping, HTTP pre-warm, node1 QUIC keep-alive with reconnect-and-retry, node1 quota raise | code audit [measured] | small code, no SOL | stale-nonce copies cost nothing and measure relay accept latency before and after |
| 6 | Fee-diverse burst under one nonce: cheap copy, node1 copy at his contested bid, tipless staked copy | his winners [measured]; the mechanism [doc] | code | live, same-nonce race: which configuration wins, at what gap |
| 7 | Jito bundle buy lane: the only way to bid high without paying for misses | Jito docs [doc]; never tested | code | live, bundle-only run |
| 8 | Regional endpoints (Amsterdam, New York) or a second box, if step 3 shows geography | depends on step 3 | config, or a second VPS | step 3, then a regional A/B |
| 9 | Bid by the lead's expected contention, and bid on BAM leaders differently | his fee curve [measured]; BAM share of our slots unmeasured | engine rule + leader map | after 6 and 7 |
| 10 | Size 2–3 SOL on the most-contested leads, where a winning bid is affordable per SOL | at gap 64 on the most-contested third, a winning bid up to about 0.01 SOL per 1 SOL fill keeps the bar when misses cost nothing [inferred from §1.2's numbers]; about 0.03 SOL at 3 SOL | spend gate | the user's call after the live runs |

**Not levers:** buying Helius Shred Delivery ($800 a month), DoubleZero Edge or node1's Tx Stream for speed; running our
own validator (stake-weighted admission needs delegated stake); a flat fee rise on every copy; a landability-scored list.

## 6. The test plan

Each step's pass line is declared here, before it runs.

1. **No SOL, on the VPS when it is reachable.**
   - Split our 74 ms by relay and by the slot leader's location, with fresh timing probes on the new server (the trial's
     recordings were lost with the old server's disk on 2026-09-27) and each slot's leader from the block data. Pass: the
     split explains at least half of the ~50 ms. Report either way.
   - Rival speed by leader location in the archive. Pass: the fastest-rival gap differs by region by more than 2 SE.
   - Tightest CU limit and loaded-data limit for the buy, on both token programs, in the SVM harness.
   - Warm-path fix measured with stale-nonce copies. Pass: node1 transport errors fall to zero and the accept band narrows.
2. **Code, in shadow, no SOL.** The burst builder (distinct signatures, one nonce), the Jito bundle lane, the tipless buy
   lane, and the per-lead guard reference and bid table read from the scorer's hints.
3. **Live, with the user's approval and within the spend gates.** Run 3's five-position protocol at 0.01–0.05 SOL,
   restricted to the most-contested third of leads.
   - Run A is the fee-diverse same-nonce race.
   - Run B is bundle-only buys.
   - Pass: position-1-or-2 fills on at least 24% of sends (the signed pass line), with the included copy's index gap p50
     at 113 or less. Stop: under 13% after 50 sends.
   - Expected cost: about 0.3–0.5 SOL in fees and refused copies, plus the principal at risk in each position.

## 7. What was not measured, and cannot be claimed

- Where the ~50 ms between our send and execution goes (§4). Nothing splits it yet.
- Whether a bid can buy back arrival: how deep the leader's queue is at a pump.fun trigger has never been measured.
- The index-gap-to-milliseconds scale is loose (about 4 transactions per ms; the lenses used 4–10).
- The archive figures are simulations. They assume the rivals still buy after our 1 SOL fill, and they fix our arrival at
  one gap, whereas real sends spread around their median.
- How many copies he sends per intent on his main route, which path carries his tipless wins, and how he knows about 5%
  of leads' buys before they execute.
- The share of our trigger slots that fall on BAM leaders.
- The review's refuters for the selection, relay-product and pipeline lenses did not run (the Fable usage limit).
  The selection claims were then re-tested here on held-out data. The relay-product and pipeline claims rest on their
  lens reports alone.

---

**Status note, 2026-10-01** (appended; no cited line moves). §4's "relay → leader distance, the leader's region" candidate for
the ~50 ms is now partly measured, from the chain, for all 252 trial buy copies (`bot/scripts/analysis/trial_slot_leaders.py`,
`docs/helius_support/trial_slot_leaders.md`): the slot leaders sat in Frankfurt 42%, Amsterdam 23%, London 11% (Europe 77%),
the US 14%, Asia 9%. In the guarded runs the position-1-class fill rate was **8% on European leaders (10 of 132) against 23% on
US leaders (5 of 22)** and 13% in Asia (2 of 15); the unguarded probes filled alike everywhere (75% / 77% / 50%). So the leader's
distance is not what costs us the ~50 ms: we lose most on the leaders nearest to us, where our own path is 2 ms of network.
What remains as the term: the relays' path and handling between their Frankfurt edge and a nearby leader, or the crowd's
earlier sight of the trigger. Both are what the step-2 probes and Helius's receipt-to-forward times split; a US box is not
indicated (77% of our triggers' leaders are in Europe), regional copies cover the rest. Small n on the far regions: the
US figure is 5 of 22.
**Addendum, same day [inferred, from the numbers above].** The feed side can explain at most a few to about ten milliseconds of
the ~50 ms: our pre-confirmation frames were Helius execution frames (status 1), emitted when the leader executes the trigger,
and no rival can see the trigger before it executes (bar the target's ~5% pre-execution copies), so a rival's sight can lead
ours by no more than our frame's transit from the leader. The crowd's copies executed about 17 ms after our sighting and ours
about 67 ms after it, so most of the gap (about 40 ms) is on the send side: between our hand-off and execution at the leader.
Helius Shred Delivery is not faster than the pre-confirmation on a covered leader; its only use would be the leaders the
pre-confirmation feed does not cover (the user's decision of 2026-09-22 not to buy it stands).
