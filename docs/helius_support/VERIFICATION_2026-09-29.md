# Verification of draft 2 of the reply to Helius (2026-09-29)

Six lenses, run in parallel on `REPLY_TO_HELIUS_2026-09-29.md` draft 2. Findings are applied in draft 3.


## Lens: Every number and factual claim about our system and our trial in the letter, checked against its source in the tree (trial report, PLACEMENT_LEVERS §1/§4, decisions 70–73a, BUILD_LOG 2160–2175 and 2330–2480, SPEC_CORE §6–7.1, config.live.json, VPS_RUNBOOK line 3, examples_2026-09-29.md/.json recomputed, hotkey_signatures.json)

Problems found: 14

Overall: The letter's core numbers hold against the tree: 1.0 ms, 175, 64, 74 ms, 66 ms, p10 5 / p50 25 / p90 68, 9 of 18 vs 9 of 14, 3 of 43 vs 1 of 17, p50 7–9 ms, 10.6% / 44–69%, 98%, 55–72%, 17k/h, 254/77, 78,000 CU, 1,160 bytes, 12,857,143 / 1,800,001 / 140,000, 0.0011 SOL, 3.6–3.9 ms, 30–80 s, 5%, 'all frames status 1', 'median 9 ms (p90 27 ms)', the windows and dates, the 2026-09-27 disk loss, and every row of the ten-pair table (slots, indexes, UTC block times, relays, rivals, cheaper-per-CU counts, medians, gaps) reproduce from examples_2026-09-29.json; the 57 / 39 / 1.33M vs 12.86M figures recompute exactly over the 20 paired copies. One must-fix: the §4 sentence says 8 of 10 triggers are guard-named wallets when the JSON shows 7 (three are creator launches, two guard-named wallets are off the surviving lists). Should-fix items are scope and attribution errors rather than wrong arithmetic: '20 copies in the examples below' when only 10 are shown; '177 reverted on our slippage floor' when the chain shows 160 × 6042 + 10 × 2006 + 5 × 211 + 2 unlanded; 'p90 14–38' when 38 is a single raw pair and the p90s are 14–27; the fastest rival's 35 comes from the archive, not the trial's triggers; the guard also checks the copied wallet's holding; the node1 lane was down until run 4; the 12% coverage was BAM-on on 384 wallets; and the 17k/h and 6%-duplicates figures come from different windows with the duplicate fall due to the region filter. The rest are rounding nits (86% vs 86.5%, 'a quarter' vs 23%), one measured/inferred label, and an unsourced burst size.


### [must-fix] Ten pairs from the trial, read back from the chain. "Trigger" is the listed wallet's buy we copied (for 8 of the 10 it is the wallet named in our own guard inst

**Problem:** The count is wrong (7, not 8) and the description does not fit half the rows: three triggers are a listed creator's own launch buy, and two of the guard-named wallets are not on the surviving list files.

**Evidence:** Recomputed from /home/mdghlas/HFT_system/docs/helius_support/examples_2026-09-29.json: of the 10 `chosen_signatures`, `trigger_source` = "our guard's tracked wallet" on 7 (rows 1, 3, 5, 7, 8, 9, 10); rows 2, 4, 6 are `follow-list match` with role `creator`. examples_2026-09-29.md rows 5 and 9 say "(not on the list files; named by our guard)". Row 2/4/6 guards carry `tracked_min: 0` (no wallet).

**Replacement:** Ten pairs from the trial, read back from the chain. "Trigger" is the buy we copied: for 7 of the 10 it is the buy of the wallet named in our own guard instruction (two of those wallets are no longer on the list files that survive), and for 3 (rows 2, 4 and 6) it is the listed creator's own buy on the coin they launched.


### [should-fix] Across the 20 copies in the examples below, 57 other buyers of the same coin sat between the trigger and us; 39 of them paid less per compute unit than we did. 

**Problem:** The figures are right for all 20 paired copies, but only 10 are shown "below"; the ten in §4 hold 32 rivals, 23 cheaper per CU, median 2.46M, so a reader who adds up the table will not reproduce 57 / 39 / 1.33M.

**Evidence:** Recomputed from examples_2026-09-29.json: 20 of 22 copies have a trigger in the same or parent block; their rivals total 57, 39 with `price_equiv_micro` < 12,857,143, median 1,333,333 (the .md's "40" counts lamports, not per CU). The 10 chosen rows: 32 rivals, 23 cheaper per CU, median 2,456,140.

**Replacement:** Across the 20 copies of ours that we could pair with their trigger on the chain (the ten in §4 are a selection of them), 57 other buyers of the same coin sat between the trigger and us; 39 of them paid less per compute unit than we did. Their median bid was 1.33M micro-lamports per CU against our 12.86M.


### [should-fix] 254 buy sends; 77 executed; 177 landed but reverted on our slippage floor because someone had already moved the price.

**Problem:** 177 is simply 254 − 77; it includes copies that reverted on a creator change (2006), on our guard's deadline (211) and two that never landed, so "177 landed but reverted on our slippage floor" overstates the 6042 count.

**Evidence:** /home/mdghlas/HFT_system/docs/helius_support/hotkey_signatures.json, trial window: 252 buy copies on chain = 77 ok + 160 Custom 6042 + 10 Custom 2006 + 5 guard Custom 211; 254 − 252 = 2 unlanded. BUILD_LOG 11:17Z (2 × 2006, 1 unlanded) and 13:32Z (2 × 211, 1 × 2006) agree. Trial report §1 says only "landed and reverted (177 of 254)".

**Replacement:** 254 buy sends; 77 executed; 177 did not fill — 160 landed and reverted on our slippage floor because someone had already moved the price, 10 reverted on a creator change, 5 on our guard's deadline, and 2 never landed.


### [should-fix] unknown in absolute terms; the pre-confirmation copy arrives 7–9 ms before the LaserStream copy (p50), p90 14–38 ms, sometimes after it

**Problem:** No window measured a p90 of 38 ms; 38 is the largest single pair in a 9-pair raw listing. The measured p90s are 14–22 ms (shadow window) and 27 ms (A/B window).

**Evidence:** DECISIONS.md 70: "p50 7–8 ms, p90 14–22 ms"; addendum "by 7–38 ms at our box, measured on 60+ same-signature pairs" (a range, not a p90). BUILD_LOG 01:35Z: "preconf leads LaserStream by 8–38 ms (window_1_bam_on_all_0035, 9 pairs printed)". BUILD_LOG 10:54Z: "p50 9 ms, p90 27 ms".

**Replacement:** unknown in absolute terms; the pre-confirmation copy arrives 7–9 ms before the LaserStream copy (p50), p90 14–27 ms, single pairs up to 38 ms, sometimes after it


### [should-fix] The fastest rival on the same triggers sits about 35 behind.

**Problem:** The 35 was measured on the five-day recording's hot-list leads (with the target counted as a rival), not on the trial's triggers; "on the same triggers" claims a comparison that was never made.

**Evidence:** DECISIONS.md 72(a): "on our hot list the fastest rival sits at index gap p50 35 behind the lead" (RESULT_crowd_timing.md §2–3, the archive); PLACEMENT_LEVERS §1.2 table "35 (the fastest rival's median)"; trial report §6: "the 35 counted him".

**Replacement:** On the five-day recording of the same list's leads, the fastest rival sits a median 35 behind the lead.


### [should-fix] a tiny on-chain guard (our program `3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii`, "abort if the slot is past the deadline")

**Problem:** The guard also checks that the copied wallet holds the coin (three accounts, `tracked_min`); §4 of the letter itself relies on "the wallet named in our own guard instruction", which this description does not explain.

**Evidence:** CLAUDE.md §3.4: "guard (deadline + tracked-wallet check, 175–311 CU)"; SPEC_CORE §7.1 ix3: `OUR.guard [mint, tracked_wallet, tracked_token_account] … deadline ‖ tracked_min`; examples_2026-09-29.md: the hold check (`tracked_min = 1`) on 169 of the 252 copies.

**Replacement:** a tiny on-chain guard (our program `3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii`: "abort if the slot is past the deadline, or, when we copy a wallet, if that wallet does not hold the coin yet")


### [should-fix] Helius Sender `fra-sender.helius-rpc.com/fast` (0.0011 SOL tip), Jito Frankfurt block engine, node1 Frankfurt — one copy per relay, same nonce

**Problem:** Presented as the whole trial's setup, but the node1 lane accepted nothing until the last run; every earlier fill went through Sender, which matters for anyone tracing the copy signatures.

**Evidence:** BUILD_LOG ≈01:53Z: node1 "refused the TLS handshake (UnknownIssuer)"; 12:46Z run 3: login "times out every time: 0 copies accepted"; 13:32Z run 4: "node1 accepted 51 of 65". Trial report §3: "Every fill so far landed through Helius Sender (26 of 26 buys)", "Jito never landed a buy copy all day".

**Replacement:** Helius Sender `fra-sender.helius-rpc.com/fast` (0.0011 SOL tip), Jito Frankfurt block engine, node1 Frankfurt — one copy per relay, same nonce (the node1 lane only accepted copies in the last run, 13:00–13:30 UTC; every earlier fill went through Sender)


### [should-fix] 12% with `regionInclude: [fra, ams]`

**Problem:** Listed after "includeBam: false … 10.6%" and "44–69% with BAM", the 12% reads as a BAM-off figure; it was measured with BAM on and on 384 wallets, not the whole list.

**Evidence:** BUILD_LOG 01:35Z: "Window 3 (01:27Z, `accountRequired: [pump]`, fra+ams, BAM on, 384 wallets): 1.5 msg/s, duplicates 6%, coverage 12%"; DECISIONS.md 70 addendum: "coverage 12% again (fra+ams sees only near leaders; all regions gave 44–69%)".

**Replacement:** 12% with `regionInclude: [fra, ams]` (BAM on, 384 wallets)


### [should-fix] With the filter the feed cost about 17k credits an hour and duplicates fell to about 6%.

**Problem:** Two different windows are merged and both effects are credited to `accountRequired`: the 17k/h was the all-regions A/B window (no duplicate figure reported), the 6% duplicates came from the fra+ams window at ~50k/h, and the source attributes the duplicate fall to the region filter.

**Evidence:** BUILD_LOG 10:54Z: A/B window all regions + BAM + pump required, "0.6 msg/s … ≈ 17k/h", no duplicate share. BUILD_LOG 01:35Z / DECISIONS.md 70 addendum: window 3 with `regionInclude: [fra, ams]`: "1.5 msg/s, duplicates 6%, ≈ 50k credits/h — but coverage 12%"; "the 3× duplicates were one copy per Helius region".

**Replacement:** With the filter, all regions and BAM on, the feed cost about 17k credits an hour for the whole list (0.6 msg/s). Adding `regionInclude: [fra, ams]` cut duplicates to about 6%, but coverage fell to 12% because those regions see only nearby leaders.


### [nit] So their copies executed about 25 ms after we saw the lead; ours about 66 ms after we sent, and we send 1 ms after we see.

**Problem:** The 25 ms is when the rivals' copies were first seen on LaserStream, not when they executed; the letter subtracts the ~8 ms feed lag from our 74 ms but not from theirs.

**Evidence:** BUILD_LOG 10:54Z: "the contenders' first sighting sits p10 5 / p50 25 / p90 68 ms after ours" (LaserStream TradeEvents). The letter's own §2 derives 66 = 74 − 8 for our copy.

**Replacement:** So their copies executed roughly 17–25 ms after we saw the lead (first seen at 25 ms, less up to the same 8 ms of feed lag); ours about 66 ms after we sent, and we send 1 ms after we see.


### [nit] is the very next buyer behind the lead on 86% of his fills

**Problem:** The source figure is 86.5% (630 of 728); 86% is a truncation.

**Evidence:** DECISIONS.md 55 (lines 586, 593): "630 of 728 (86.5% ± 1.3pp CR1)"; CLAUDE.md §4: "86.5% of the time".

**Replacement:** is the very next buyer behind the lead on 86.5% of his fills (630 of 728)


### [nit] About a quarter of the competitor's winning copies carry a very high priority fee and no relay tip at all

**Problem:** 165 of 728 is 22.7%; "about a quarter" rounds it up.

**Evidence:** DECISIONS.md 72(a) / PLACEMENT_LEVERS §1.6: "no relay tip at all | 165" of 728 placed fills; CLAUDE.md §4: "a no-tip high-priority lane 23%".

**Replacement:** About 23% of the competitor's winning copies (165 of 728) carry a very high priority fee and no relay tip at all


### [nit] | execution → seen back on LaserStream | about 8 ms | measured on same-signature pairs |

**Problem:** What was measured is the pre-confirmation frame's lead over the LaserStream copy; calling it execution→LaserStream relies on Helius's own statement that the frame is emitted at execution, so the status is inferred, not measured.

**Evidence:** DECISIONS.md 70 addendum: the Helius pre-confirmation is "emitted the instant the leader executes the transaction"; the pairs measure preconf vs LaserStream p50 7–9 ms. PLACEMENT_LEVERS §4 tags the derived 66 ms "measured / inferred".

**Replacement:** | execution → seen back on LaserStream | about 8 ms | inferred: the pre-confirmation frame (emitted at execution, per your docs) leads the LaserStream copy by p50 7–9 ms on same-signature pairs |


### [nit] together with a burst of 4–6 distinct copies per intent

**Problem:** No document in the tree fixes the burst at 4–6 copies (the same figure recurs in §5 item 6); the plan says "several", and the Sender bundle cap is 4.

**Evidence:** PLACEMENT_LEVERS §1.5 and §5 item 6: "a burst of several distinct copies", "Fee-diverse burst under one nonce"; DECISIONS.md 73: "`sendBundle` with up to 4 signed transactions"; NEXT_SESSION.md gives no count.

**Replacement:** together with a burst of several distinct copies per intent under one nonce (we are sizing it now)


## Lens: Own-system facts and the examples table, checked from the sources outward (examples_2026-09-29.md/.json, chain_examples_txcache.json, TRIAL_REPORT_2026-09-22.md, PLACEMENT_LEVERS.md §1 and §4, DECISIONS.md 70 and 72(a), 55, BUILD_LOG.md 2255–2280 and 2335–2480, program/SPEC_CORE.md)

Problems found: 10

Overall: The examples table is sound: all 20 signatures are present in examples_2026-09-29.md, and every cell of the 10 rows (block time, slot / index, result, relay, buyers between, cheaper-per-CU, median µlamports/CU, index gap) was recomputed this pass from the per-rival detail and the JSON and matches. Row 4's "2 of 3" is right on the letter's per-CU definition even though the source table's lamport-based column says "3 of 3" (one rival paid 14.0M/CU on 1,330,000 lamports). The §2 aggregate (57 rivals, 39 cheaper per CU, median 1.33M vs 12.86M) is correct for the 20 paired copies, but the letter says "the examples below", which show 10 rows summing to 32 rivals — hence the must-fix. The other must-fix is the guard-named count: 7 of 10, not 8 (rows 2, 4, 6 are creators matched from the list). The should-fixes are precision points a Helius engineer would catch: the revert breakdown (160 slippage / 10 creator-moved / 5 deadline, 2 unlanded, from the chain cache), "stamped on every send" (the moment bytes leave the box is not stamped), the "35 behind" being from the five-day recording rather than the trial's triggers, the 6% duplicate figure belonging to the fra+ams window and not to the account filter, the guard's tracked-wallet check omitted from §1, and the 8 ms "measured" label on an inferred quantity. Verified and left alone: 175 (trial §3), 64 and 86% (decisions 72(a) and 55, CLAUDE.md §4), 5% = 31 of 639 (PLACEMENT_LEVERS §1.7), 74 ms, p10/p50/p90 5/25/68 and the 9/18 vs 9/14 and 3/43 vs 1/17 splits, 10.6% / 44–69% / 12% coverage, 9 ms p90 27 with status 1, tx_index 0, ~98% and 55–72% duplicates, 30–80 s cadence and no /ping, ~78k CU, ~1,160 bytes (1,164 B measured), 3.6–3.9 ms RTT, Nuremberg / 159.195.66.100, Professional plan, the Preprocessed refusal on fra and ewr, node1 Frankfurt, the /fast path, "about a quarter" tipless wins (165 of 728). Aside for the maintainers, not the letter: row 8's copy carried a tip to Jito's account and landed (reverted 6042), which contradicts the trial report's "Jito never landed a buy copy all day" — the chain wins, and the report line should be corrected.


### [must-fix] "Trigger" is the listed wallet's buy we copied (for 8 of the 10 it is the wallet named in our own guard instruction).

**Problem:** The count is 7, not 8. Rows 1, 3, 5, 7, 8, 9 and 10 carry 'named by our guard'; rows 2, 4 and 6 are creators matched from the follow list (the guard carried no wallet). Three of the ten triggers are also a listed creator's own buy on their launch, not a 'listed wallet's buy'.

**Evidence:** docs/helius_support/examples_2026-09-29.md rows 1–10, column 'trigger wallet (role)': 'named by our guard' on rows 1, 3, 5, 7, 8, 9, 10; rows 2, 4, 6 read 'creator [list-…]'. examples_2026-09-29.json: trigger_source = "our guard's tracked wallet" on 7 chosen rows, "follow-list match" on 3 (recomputed from the JSON this pass).

**Replacement:** "Trigger" is the listed wallet's or creator's buy we copied (for 7 of the 10 it is the wallet named in our own guard instruction; rows 2, 4 and 6 are listed creators' buys on their own launches, matched from our follow list).


### [must-fix] Across the 20 copies in the examples below, 57 other buyers of the same coin sat between the trigger and us; 39 of them paid less per compute unit than we did.

**Problem:** The table below has 10 rows, and their 'buyers between' column sums to 32, not 57. The 57 / 39 / 1.33M figures are correct, but for all 20 copies the chain read-back paired (10 shown, 10 not); as written the reader will count 10 rows and 32 rivals and conclude the numbers are wrong.

**Evidence:** docs/helius_support/examples_2026-09-29.md 'Summary across every copy in the fetched blocks': 22 copies, 20 paired, 57 rival buys, median 1,333,333 µlamports/CU-equivalent. Recomputed from examples_2026-09-29.json this pass: 57 rivals over the 20 paired copies, 39 below 12,857,143 µlamports/CU (40 below 1,800,001 lamports; the one difference is example 4's rival at 14.0M/CU on 1,330,000 lamports). The 10 table rows sum to 2+6+5+3+0+6+0+6+2+2 = 32 rivals.

**Replacement:** Across the 20 copies we could pair with their trigger from the chain (the 10 in §4 and 10 more from the same runs), 57 other buyers of the same coin sat between the trigger and us; 39 of them paid less per compute unit than we did.


### [should-fix] 254 buy sends; 77 executed; 177 landed but reverted on our slippage floor because someone had already moved the price.

**Problem:** Not all 177 reverted on the slippage floor, and not all 177 landed. The chain shows 160 buy copies reverted on pump's 6042 (slippage), 10 on 2006 (the coin's creator account changed in our slot) and 5 on our own guard's 211 (deadline passed); 77 + 160 + 10 + 5 = 252 landed, so 2 of the 254 sends never landed.

**Evidence:** docs/helius_support/chain_examples_txcache.json outcomes for kind 'buy' (counted this pass): success 77; 'reverted: pump Custom 6042 at ix6' 160; 'reverted: Custom 2006 at ix6' 10; 'reverted: guard Custom 211 at ix3' 5. docs/TRIAL_REPORT_2026-09-22.md §1: 'copies that landed and reverted (177 of 254 sends)'; examples_2026-09-29.md 'Result codes' line defines 6042 and 211; bot/BUILD_LOG.md 2426–2428 (2 reverted 2006, 1 unlanded in the first A/B run).

**Replacement:** 254 buy sends; 77 executed; 175 landed and reverted (160 on our slippage floor because someone had already moved the price, 10 because the coin's creator account changed in our own slot, 5 on our guard's deadline); 2 never landed.


### [should-fix] Trigger seen on your stream → copy handed to the relay client: 1.0 ms median, stamped on every send.

**Problem:** 'Stamped on every send' over-claims what the stamp covers. The 1.0 ms is trigger-seen → copy queued for the relay client; the moment the bytes leave the box was not stamped (the letter's own §3 table row says 'copy handed to the relay client').

**Evidence:** docs/PLACEMENT_LEVERS.md §4, line 138: 'trigger seen → copy queued for sending | 1.0 ms median | measured (trial §3); the moment the bytes leave the box is not stamped'. docs/TRIAL_REPORT_2026-09-22.md §3: 'Trigger seen → copy sent: 1.0 ms median.'

**Replacement:** Trigger seen on your stream → copy handed to the relay client: 1.0 ms median over the trial's sends (that hand-off is the stamp we have; the moment the bytes leave the box was not stamped).


### [should-fix] The fastest rival on the same triggers sits about 35 behind. A competitor whose on-chain record we studied sits at 64 and is the very next buyer behind the lead

**Problem:** The 35 is not from the trial's triggers: it is the fastest rival's median index gap behind the lead on our hot list's triggers in the five-day recording studied before the trial (and it counted the competitor as a rival). The 64 is the competitor's median gap on his own 728 placed copy fills, a different set of triggers again. 'On the same triggers' is the one phrase not in any source.

**Evidence:** docs/DECISIONS.md 72(a) 'The crowd's speed' (RESULT_crowd_timing.md §2–3): 'on our hot list the fastest rival sits at index gap p50 35 behind the lead … on HIS triggers … block-index gap behind the lead p10/p50/p90 = 3/64/363'. docs/PLACEMENT_LEVERS.md §1.2 table: '64 (the target's median)', '35 (the fastest rival's median)'. docs/TRIAL_REPORT_2026-09-22.md §6: 'the 35 counted him'. 86%: docs/DECISIONS.md 55 (630 of 728, 86.5%), CLAUDE.md §4.

**Replacement:** On our list's triggers in the five-day recording we studied before the trial, the fastest rival sits a median 35 behind the lead. A competitor whose on-chain record we studied sits a median 64 behind the lead on his own fills and is the very next buyer behind the lead on 86% of them.


### [should-fix] With the filter the feed cost about 17k credits an hour and duplicates fell to about 6%.

**Problem:** Two windows are merged into one. The 17k credits/h was measured with accountRequired and ALL regions (BAM on, the whole list) and no duplicate share is stated for it; the 6% duplicates came from a window that also set regionInclude: [fra, ams], and the duplicates fell because they were one copy per region — at 1.5 msg/s (≈ 50k credits/h) and 12% coverage. Crediting the 6% to the account filter is wrong, and the recipient (Helius) will know it.

**Evidence:** bot/BUILD_LOG.md 2273–2274 (01:35Z): 'Window 3 (01:27Z, accountRequired: [pump], fra+ams, BAM on, 384 wallets): 1.5 msg/s, duplicates 6%, coverage 12%'. docs/DECISIONS.md 70 addendum: 'regionInclude: [fra, ams] (the 3× duplicates were one copy per Helius region) … Window 3: 1.5 msg/s, duplicates 6%, ≈ 50k credits/h — but coverage 12% again'. bot/BUILD_LOG.md 2413–2414 (10:54Z): the A/B window, all regions + BAM + pump required, '0.6 msg/s … ≈ 17k/h'.

**Replacement:** With `accountRequired: [pump.fun]` and all regions the feed cost about 17k credits an hour. The duplicates only fell, to about 6%, when we also set `regionInclude: [fra, ams]` — they were one copy per region — and that cut coverage to 12%.


### [should-fix] "abort if the slot is past the deadline"

**Problem:** The guard is described as a deadline check only, but it also checks that the copied wallet holds the coin (the tracked-wallet hold check), which is why §4 can say 'the wallet named in our own guard instruction'. As written §1 and §4 contradict each other.

**Evidence:** program/SPEC_CORE.md lines 85–94: data carries deadline_slot and tracked_min ('0 skips the hold check'); accounts 'required only when tracked_min > 0': mint, tracked_wallet, tracked_token_account; error 212 TrackedNotHolding. CLAUDE.md §3.4: 'guard (deadline + tracked-wallet check)'. examples_2026-09-29.md Method: 'when the copy carried the guard's hold check (tracked_min = 1, 169 of the 252 copies) the guard instruction's second account is the wallet the bot copied'.

**Replacement:** "abort if the slot is past the deadline or the copied wallet does not yet hold the coin"


### [should-fix] | execution → seen back on LaserStream | about 8 ms | measured on same-signature pairs |

**Problem:** What was measured on same-signature pairs is the pre-confirmation frame's arrival ahead of the LaserStream copy (7–9 ms p50), not execution → LaserStream. The frame's own transit from the leader to our box is not in that number, so 8 ms is a lower bound and the row is inferred, not measured; the source labels the derived 66 ms 'measured / inferred'.

**Evidence:** docs/PLACEMENT_LEVERS.md §4, line 143: 'our copy executes after we send it | about 66 ms (seen back 74 ms, less the ~8 ms feed lag) | measured / inferred'. docs/DECISIONS.md 70 addendum: pre-confirmation 'emitted the instant the leader executes the transaction' and 'ahead of shreds and processed commitment — by 7–38 ms at our box, measured on 60+ same-signature pairs'. bot/BUILD_LOG.md 2414–2415: preconf leads LaserStream p50 9 ms, p90 27 ms.

**Replacement:** | execution → seen back on LaserStream | at least about 8 ms (your pre-confirmation frame, emitted at execution, reaches us 7–9 ms before the LaserStream copy of the same signature; the frame's own transit is not in that number) | inferred from same-signature pairs |


### [nit] Taking about 8 ms off for the feed's own lag, our copy executes roughly 66 ms after it leaves us.

**Problem:** Same point as the §3 table row: the 8 ms is a lower bound on the feed lag, so 66 ms is an upper bound on send → execution.

**Evidence:** docs/PLACEMENT_LEVERS.md §4 line 143 ('measured / inferred'); docs/DECISIONS.md 70 addendum (7–38 ms lead measured as pre-confirmation frame vs LaserStream copy).

**Replacement:** Taking at least about 8 ms off for the feed's own lag (the pre-confirmation frame's lead over the LaserStream copy of the same signature), our copy executes within roughly 66 ms of leaving us.


### [nit] In the probe runs as a whole, only 18% of the buyers ahead of us out-bid us.

**Problem:** The 18% was computed at 02:57Z on 130 buyer transactions from the recorded frames of probe runs 2–4 (02:09Z–02:57Z), not on the whole 01:38–03:31Z probe window; the trial report restates it under the 60 unguarded fills without recomputing. 'As a whole' is slightly stronger than the measurement.

**Evidence:** bot/BUILD_LOG.md 2335–2346 (02:57Z): 'Interim reading of the probes (runs 2–4, 02:09Z–now …) … buyers_ahead_fees.py, the recorded LaserStream frames, 130 of 130 transactions found: the buyers ahead of us pay a MEDIAN 0.9M µlamports/CU against our 12.9M …; only 18% out-bid us'. docs/TRIAL_REPORT_2026-09-22.md §3 repeats 0.9M vs 12.9M and 18% under 'Without a guard, 60 fills'.

**Replacement:** In the probe runs (130 buyers ahead of us, read from the recorded frames), only 18% out-bid us; their median bid was 0.9M micro-lamports per CU.


## Lens: Vendor and protocol accuracy: every claim about Solana, Agave, BAM, Jito and Helius products checked against the Helius docs/blog, Jito's BAM docs, the Agave source on master, VENDOR_FACTS_2026-09-29.md, REFUTATIONS_2026-09-29.md and the letter's own local sources (decision 70, bot/BUILD_LOG.md 2253-2276 and 2400-2426, bot/src/streams/laser.rs).

Problems found: 18

Overall: The letter's central line survives every check: the Helius-source frame is emitted at execution, the BAM frame at commit-to-execute (Jito: after the validator has received a scheduled batch), decoded shreds and processed come later, Agave's default scheduler is greedy with linear cost pacing so a copy arriving after the rivals were taken cannot pass them at any price, on BAM leaders the BAM node sets the order, and a second durable-nonce copy fails the pre-execution nonce check (`BlockhashNotFound`) without executing or paying a fee. The SWQoS-blog paraphrase in question 5 is accurate. What must change before sending: question 6 misreads two different `sendBundle` products as one page disagreeing with another and asks a pathway question the Sender Max page already answers (must-fix). The should-fixes are a p90 that is not a p90 (14–38), the 5–50 ms figure attributed to the docs instead of the blog, \"earliest signal that exists\" contradicting the letter's own 5% observation, Firedancer's pack tile missing from the list of schedulers, a \"Frankfurt edge\" and a 3.6–3.9 ms RTT claimed for the global Gatekeeper and RPC hosts, the 8 ms feed lag treated as an estimate when it is a lower bound (which turns 66 ms and 60 ms into upper bounds and 25 ms into about 17 ms), the duplicate drop attributed to `accountRequired` when it came from `regionInclude`, the `tx_index` note not saying those were status-1 frames, and \"transaction version 1\" on a gRPC subscription that has no such parameter. The nits are wording precision (350 ms pacing, per-IP not per-key, \"will be deprecated\", coverage by stake, \"dispatched\"). Files: /home/mdghlas/HFT_system/docs/helius_support/REPLY_TO_HELIUS_2026-09-29.md (not modified).


### [must-fix] On `sendBundle` through Sender: 4 or 5 transactions (the two pages differ), and does a bundle go through every pathway or Jito only?

**Problem:** The two pages do not differ about one product. The Sender page and the Sender Max page both say up to 4 transactions; the page that says 5 is the RPC-proxied `sendBundle` on `mainnet.helius-rpc.com`, a different method that goes to Jito's Block Engine only, 5 requests per second per project. And the second half of the question is already answered on the Sender Max page: a bundle is routed across every high-speed pathway. As written, it tells the engineer we misread two products as one and did not read the page.

**Evidence:** https://www.helius.dev/docs/sending-transactions/sender: "Submit up to 4 fully-signed transactions for atomic, all-or-nothing execution." https://www.helius.dev/docs/sending-transactions/sender-max: "Submit up to 4 fully-signed transactions and they execute atomically (all-or-nothing) in order"; "Sender Max routes your bundle across every high-speed pathway and adds any pathway tips on your behalf". https://www.helius.dev/docs/api-reference/sender/sendbundle: endpoint `POST https://mainnet.helius-rpc.com/?api-key=`, "up to 5 fully-signed transactions", via Jito's Block Engine, "rate limited to 5 requests per second per project". VENDOR_FACTS rows 4.9-4.11 already note this.

**Replacement:** On `sendBundle` through Sender (up to 4 transactions per your Sender and Sender Max pages; we take the 5-transaction `sendBundle` on `mainnet.helius-rpc.com` to be the separate Jito-proxied method): your Sender Max page says a bundle is routed across every high-speed pathway. How is a bundle kept atomic on a pathway that has no bundle auction, such as the staked connection, or is it forwarded only to the pathways that can execute it atomically?


### [should-fix] p90 14–38 ms, sometimes after it

**Problem:** 14–38 is not a measured p90. The p90s recorded are 14–22 ms (window 1, decision 70) and 27 ms (the A/B window, which the letter's own question 8 quotes); 38 ms is the largest raw same-signature pair. Two different p90 figures for the same quantity in one letter will be noticed.

**Evidence:** docs/DECISIONS.md:1132 "p50 7–8 ms, p90 14–22 ms"; bot/BUILD_LOG.md:2416 "leads the LaserStream copy by p50 9 ms, p90 27 ms"; bot/BUILD_LOG.md:2274 "Raw same-signature pairs: preconf leads LaserStream by 8–38 ms"; docs/DECISIONS.md:1152 "by 7–38 ms at our box". All three refuters flagged it (REFUTATIONS F, item 6, correction 5).

**Replacement:** p90 14–27 ms across our windows, raw pairs up to 38 ms, sometimes after it


### [should-fix] Your docs put pre-confirmations 5–50 ms ahead of shreds and decoded shreds about 8 ms ahead of processed, so we expected more.

**Problem:** The 5–50 ms figure is from the Helius blog, not the docs; the docs page gives no millisecond figure, only "strictly lower latency than shred-based delivery". Also, the two figures are against different reference points (shreds versus processed); the sentence should say what lead over the processed copy they add up to, so the engineer cannot answer "different baseline".

**Evidence:** https://www.helius.dev/blog/solana-preconfirmations: "preconfirmations are approximately 5 to 50 milliseconds faster than shreds"; "The step from processed streams down to shreds saves single-digit milliseconds". https://www.helius.dev/docs/pre-confirmations/overview: no ms figure (VENDOR_FACTS 1.11 vs 1.12). https://www.helius.dev/docs/shred-delivery/preprocessed-transactions: "roughly 8 ms ahead of the processed commitment level on average". Refuter 3 item 5.

**Replacement:** Your blog puts pre-confirmations 5–50 ms ahead of shreds and your docs put decoded shreds about 8 ms ahead of processed, so against the processed copy of the same signature we expected at least about 13 ms.


### [should-fix] nothing Helius offers exposes a transaction before a scheduler has taken it, and the BAM commit frame is the earliest signal that exists.

**Problem:** "The earliest signal that exists" contradicts the letter's own §3 last paragraph (about 5% of the competitor's copies execute before the lead's buy, which no post-scheduling feed can produce). It is the earliest signal any vendor sells.

**Evidence:** The letter, §3: "about 5% of the competitor's copies executed before the lead's buy in the same block, which no post-execution feed can produce"; docs/DECISIONS.md decision 72 (31 of 639 guarded copies). https://bam.dev/docs/bam/preconfirmations/: "Preconfirmations are live, distributed through Helius and Triton." REFUTATIONS refuter 1 item E and correction 3.

**Replacement:** nothing Helius offers exposes a transaction before a scheduler has taken it, and the BAM commit frame is the earliest signal any vendor sells.


### [should-fix] Every stream we can subscribe to reports the followed transaction after a scheduler has taken it: the banking stage on an Agave leader, the BAM node on a BAM le

**Problem:** Firedancer and Frankendancer leaders are neither; their scheduling is the pack tile, which Helius's own pre-confirmation blog names. Listing two of the three leader kinds to a Helius engineer reads as an oversight.

**Evidence:** https://www.helius.dev/blog/solana-preconfirmations: "Firedancer runs isolated tiles connected via shared-memory queues, with its scheduling logic residing in the pack tile." REFUTATIONS refuter 1 item A, refuter 2 item 3(b) (third-party stake share in the teens to twenties percent), refuter 3 item 2.

**Replacement:** Every stream we can subscribe to reports the followed transaction after a scheduler has taken it: the banking stage on an Agave leader, the BAM node on a BAM leader, the pack tile on a Firedancer leader.


### [should-fix] when your pre-confirmation frame (if any) and your LaserStream processed message for that signature left your Frankfurt edge, and which source and region the pr

**Problem:** The pre-confirmation frames were not served from a Frankfurt edge. They came over the single Gatekeeper host `beta.helius-rpc.com`, for which no regional endpoint is documented and whose serving point of presence the letter itself asks about in question 8. Only the LaserStream copy came from a Frankfurt host.

**Evidence:** https://www.helius.dev/docs/pre-confirmations/overview: "Preconfirmations are served from the Helius Gatekeeper endpoint, `wss://beta.helius-rpc.com`"; VENDOR_FACTS 1.20 (regional pre-conf host: unknown); REFUTATIONS refuter 2 item 6 (anycast host, origin unknown). The letter's own §1 table and question 8 ("which region served us?").

**Replacement:** when your pre-confirmation frame (if any) left the Gatekeeper edge that served us on `beta.helius-rpc.com`, when your LaserStream processed message for that signature left `laserstream-mainnet-fra`, and which source and region the pre-confirmation came from.


### [should-fix] 3.6–3.9 ms round trip to each Frankfurt endpoint below

**Problem:** Two of the endpoints in the table below are not Frankfurt hosts: `beta.helius-rpc.com` is the global Gatekeeper host and `mainnet.helius-rpc.com` the global RPC host; the letter does not know which point of presence served either (question 8 asks). A 3.6–3.9 ms RTT claimed for them is not defensible.

**Evidence:** https://www.helius.dev/docs/pre-confirmations/overview (single Gatekeeper endpoint `wss://beta.helius-rpc.com`); VENDOR_FACTS 1.20; REFUTATIONS refuter 2 item 6 (`beta.helius-rpc.com` resolves to an anycast address registered in Pittsburgh; Gatekeeper page says only "Edge nodes across multiple continents").

**Replacement:** 3.6–3.9 ms round trip to the Frankfurt hosts below (`laserstream-mainnet-fra`, `fra-sender`, the Jito and node1 Frankfurt endpoints); `beta.helius-rpc.com` and `mainnet.helius-rpc.com` are your global hosts, and which point of presence served us is question 8


### [should-fix] | execution → seen back on LaserStream | about 8 ms | measured on same-signature pairs |

**Problem:** The 8 ms is the pre-confirmation frame's lead over the processed copy of the same signature, not the time from execution to the processed copy. The pre-confirmation frame itself travels leader → Helius ingest → Gatekeeper → our box after execution, so execution → LaserStream is 8 ms plus that transit: the row is a lower bound, and the "about 60 ms by subtraction" row above it is correspondingly an upper bound. A Helius engineer will see that the frame's transit was dropped.

**Evidence:** docs/DECISIONS.md:1132 (the 7–8 ms is "before the LaserStream copy" of the same signature); https://www.helius.dev/docs/pre-confirmations/for-validators: the validator "forwards each one to Helius" after executing it (VENDOR_FACTS 1.2), i.e. the frame has its own path from the leader. The letter's §3 table itself calls the leader → socket time "unknown in absolute terms".

**Replacement:** | execution → seen back on LaserStream | at least about 8 ms: the pre-confirmation frame's lead over the processed copy of the same signature; the frame's own transit from the leader comes on top | lower bound, measured on same-signature pairs |


### [should-fix] Taking about 8 ms off for the feed's own lag, our copy executes roughly 66 ms after it leaves us.

**Problem:** Same defect as the table row: 8 ms is a lower bound on the feed's lag from execution, so 66 ms is an upper bound on send → execution, not an estimate.

**Evidence:** As in the previous finding: the 8 ms is the pre-confirmation-versus-processed gap on the same signature (docs/DECISIONS.md:1132, bot/BUILD_LOG.md:2416), and the pre-confirmation frame has its own leader → Helius → client transit (https://www.helius.dev/docs/pre-confirmations/for-validators).

**Replacement:** Taking at least about 8 ms off for the feed's own lag (the pre-confirmation frame's lead over the processed copy; the frame's transit from the leader comes on top), our copy executes at most roughly 66 ms after it leaves us.


### [should-fix] So their copies executed about 25 ms after we saw the lead; ours about 66 ms after we sent, and we send 1 ms after we see.

**Problem:** The 25 ms is when the rivals' copies were first seen on LaserStream, which lags execution by the same feed lag the letter subtracts for our own copy (74 → 66). Subtracting it for us and not for them overstates their execution time and understates the gap; the build log's own reading of the same number is "sent ≈ 5–15 ms after the trigger executed".

**Evidence:** bot/BUILD_LOG.md:2418-2420: "the contenders' first sighting sits p10 5 / p50 25 / p90 68 ms after ours ... (a contender seen at +25 ms was sent ≈ 5–15 ms after the trigger executed ...)". The letter's §2 "Round trip" bullet applies the 8 ms only to our copy.

**Replacement:** So their copies executed roughly 17 ms after we saw the lead (25 ms less the same 8 ms feed lag); ours about 66 ms after we sent, and we send 1 ms after we see.


### [should-fix] With the filter the feed cost about 17k credits an hour and duplicates fell to about 6%.

**Problem:** The 6% duplicate figure came from window 3, which added `regionInclude: [fra, ams]` on top of `accountRequired`; the all-regions window with `accountRequired` alone (the A/B window) is the one that cost about 17k credits an hour, and no duplicate share is recorded for it. Attributing the duplicate drop to `accountRequired` tells Helius the wrong filter did it; the duplicates were one copy per ingest region, which is also worth saying because the docs attribute duplicates to the two sources only.

**Evidence:** bot/BUILD_LOG.md:2273-2274: "Window 3 (01:27Z, `accountRequired: [pump]`, fra+ams, BAM on, 384 wallets): 1.5 msg/s, duplicates 6%"; docs/DECISIONS.md:1156-1157: "`regionInclude: [fra, ams]` (the 3× duplicates were one copy per Helius region)"; bot/BUILD_LOG.md:2414-2415: A/B window (all regions, pump required) "≈ 17k/h for the preconf feed at these filters". https://www.helius.dev/docs/pre-confirmations/preconf-subscribe: "A small share of transactions reach Helius through both, so you can receive the same signature twice".

**Replacement:** With the filter the feed cost about 17k credits an hour (all regions). Duplicates fell to about 6% only when we also set `regionInclude: [fra, ams]`: they looked like one copy per ingest region, which your docs, which attribute duplicates to the two sources, do not mention.


### [should-fix] The pre-confirmation frame's `tx_index` was 0 on most frames we received, so we take the block index from LaserStream.

**Problem:** Your docs say `tx_index` is 0 only for BAM frames and carries the index within the slot otherwise; the letter's question 8 says every frame in that window carried status 1, i.e. a Helius frame. Stated without that link, the engineer reads the note as expected BAM behaviour and moves on; stated with it, it is a discrepancy for them to check.

**Evidence:** https://www.helius.dev/docs/pre-confirmations/preconf-subscribe: `tx_index` "Index of the transaction within the slot. Always `0` for BAM preconfirmations"; status 0 or 1 "is a Helius preconfirmation ... BAM never reports these values" (VENDOR_FACTS 1.16-1.17). bot/BUILD_LOG.md:2416 and 2424 (same A/B window): "(all frames status 1)" and "the preconf frame's tx_index is 0 on most frames".

**Replacement:** The pre-confirmation frame's `tx_index` was 0 on most frames we received in the A/B window, although every frame there carried status 1, where your docs say `tx_index` is the index within the slot and is 0 only for BAM frames; so we take the block index from LaserStream.


### [should-fix] LaserStream gRPC, `laserstream-mainnet-fra`, processed commitment, transaction version 1, pump.fun program filter

**Problem:** A LaserStream (Yellowstone) gRPC subscription has no transaction-version parameter; `maxSupportedTransactionVersion: 1` is the WebSocket/RPC parameter the bot uses elsewhere. The bot's own gRPC request carries only `vote`, `failed`, `signature`, `account_include`, `account_exclude`, `account_required`. A Helius engineer knows the request shape.

**Evidence:** bot/src/streams/laser.rs:113-121 (`SubscribeRequestFilterTransactions { vote: Some(false), failed: Some(false), signature: None, account_include: ..., account_exclude: Vec::new(), account_required: Vec::new(), ..Default::default() }`); the version parameter appears only in bot/src/streams/ws.rs:82 and rpc.rs:40 (`maxSupportedTransactionVersion: 1`).

**Replacement:** LaserStream gRPC, `laserstream-mainnet-fra`, processed commitment, `transactions` filter on the pump.fun program (`vote: false`, `failed: false`)


### [nit] Is the 50 TPS default per connection or per key, and can it be raised on our plan?

**Problem:** Sender needs no API key by default; a dedicated Sender key is issued only after a higher-TPS approval. So the 50 TPS default cannot be "per key" for a client like ours; the sensible alternatives are per source IP or per connection.

**Evidence:** https://www.helius.dev/docs/sending-transactions/sender: "Default Rate Limit: 50 transactions per second"; "If you have been approved for higher TPS limits, you will receive a dedicated API key for Sender." (`?api-key=YOUR_SENDER_API_KEY`); "Professional plan users can request significant rate limit increases". bot/src/relay.rs:445 uses the key form only as the "higher-tier form".

**Replacement:** Is the 50 TPS default per source IP or per connection (we send without a Sender key), and can it be raised on our plan?


### [nit] (we see the gRPC form is being deprecated)

**Problem:** The page says it will be deprecated, not that it is being deprecated now; quote the tense the docs use.

**Evidence:** https://www.helius.dev/docs/shred-delivery/preprocessed-transactions: "Preprocessed transactions over gRPC will be deprecated. Switch to the `preprocessedSubscribe` WebSocket method" (VENDOR_FACTS 2.7).

**Replacement:** (your gRPC page says it "will be deprecated")


### [nit] releases block space at a paced rate through the slot

**Problem:** Correct but vaguer than the source: by default the block's cost budget is released linearly over the first 350 ms of the 400 ms slot, which is the number an Agave-literate engineer will expect to see.

**Evidence:** https://raw.githubusercontent.com/anza-xyz/agave/master/core/src/banking_stage/transaction_scheduler/scheduler_controller.rs: `SchedulerConfig::default()` = `SchedulerPacing::FillTimeMillis(DEFAULT_SCHEDULER_PACING_FILL_TIME_MILLIS)` with `DEFAULT_SCHEDULER_PACING_FILL_TIME_MILLIS = DEFAULT_MS_PER_SLOT - 50`; `CostPacer::scheduling_budget`: "on millisecond granularity, pace the cost linearly"; the budget is passed to `self.scheduler.schedule(&mut self.container, bank.slot(), scheduling_budget)`. REFUTATIONS refuter 2 item 2, refuter 3 item 1.

**Replacement:** releases block space at a paced rate (by default linearly over the first 350 ms of the slot)


### [nit] so they were already dispatched when our copy arrived

**Problem:** The inference holds for the Agave priority container, but a rival sent as a Jito bundle on a Jito-Agave leader enters through the bundle stage and never sits in that container, and on a BAM leader the order is the BAM node's; "dispatched" over-specifies the mechanism for a third of slots.

**Evidence:** https://raw.githubusercontent.com/jito-foundation/jito-solana/master/core/src/bundle_stage.rs: "The `bundle_stage` processes bundles, which are list of transactions to be executed sequentially and atomically" (REFUTATIONS refuter 2 item 3(c)); https://bam.dev/docs/bam/bam-overview/: the validator must "Execute all received transactions in that exact order". The letter itself says 16% of the competitor's winning copies were Jito bundles.

**Replacement:** so they had already been taken by whichever scheduler served that slot, or executed as a Jito bundle, which on a Jito-Agave leader bypasses the priority container, when our copy arrived


### [nit] Is that the expected share of forwarding stake today, and is there a way to know per slot whether the leader is covered?

**Problem:** The letter's 10.6% / 44–69% / 12% are shares of our triggers seen first, and the docs say coverage is measured by stake, not by transactions delivered; asking whether a transaction share is "the expected share of stake" invites that answer instead of the one we want.

**Evidence:** https://www.helius.dev/docs/api-reference/pre-confirmations/getpreconfcoverage: "Coverage is measured by stake, not by the percentage of transactions delivered"; `networkSharePercent` "Percentage of total network stake covered by Helius and BAM" (VENDOR_FACTS 1.9).

**Replacement:** Is that consistent with the stake share your forwarding validators cover today (we understand coverage is by stake, not by transactions delivered), and is there a way to know per slot whether the leader is covered?


## Lens: Independent technical refuter (no access to the facts file): Helius pre-confirmation / preconfSubscribe / Sender / Sender Max docs, bam.dev preconfirmations doc, Helius preconfirmations blog, Helius Preprocessed Transactions doc, Helius optimizing-transactions doc, Agave master greedy_scheduler.rs / transaction_priority.rs / scheduler_controller.rs, and jito-solana bundle_account_locker.rs

Problems found: 15

Overall: The letter's answer to Helius's question is right: the 50–70 ms the letter measures does start after the leader has scheduled (and, for Helius frames, executed) the followed transaction, because that is where every feed the letter uses is emitted (Helius at execution, BAM at commit-to-scheduled-batch, shreds and processed later). Two things overreach: attributing that conclusion to 'our measurements' (no client-side measurement can see scheduling; only the documented emission points support it), and 'entirely downstream' without scoping it to our own path when the letter itself argues the rivals' race may start earlier. The one must-fix is the mechanism paragraph in §3: 'cannot pass them at any price' is false on jito-solana leaders, where the bundle stage pre-locks accounts and the banking stage yields to it, and 'so they were already dispatched' does not follow from a per-CU comparison that ignores tips, which are the ordering signal on Jito/BAM lanes. The §3 table also presents the 8 ms feed lag as measured when it is a lower bound (a difference between two post-execution feeds), so the '~60 ms' send-path term is an upper bound; the 40–50 ms gap to the crowd survives because both sides are read off the same feed. In §5, item 6's '(the two pages differ)' is wrong today (both Helius pages say 4; five is Jito's limit), item 8's 'every frame status 1' cannot coexist with 'BAM on' and 44–69% BAM coverage unless the window ran with includeBam:false, and item 10 asks Helius to confirm a claim about 'the earliest signal that exists' that only holds within Helius's catalogue. Everything else in §1, §3 and §5 checked out against the docs and source: emission points, credit cost, the 500-address cap, Sender regions and /ping guidance, the 0.001 SOL Sender Max minimum, the priority buffer's existence, the staked-connection rule for paid plans at the recommended fee, the Preprocessed gRPC deprecation and its ~8 ms lead over processed, and Agave's priority ordering with paced release of block space.


### [must-fix] A copy that reaches the leader after the rivals were dispatched cannot pass them at any price. On BAM leaders the order inside each auction interval is set by t

**Problem:** Two overreaches in the letter's core mechanism claim. (1) 'cannot pass them at any price' is false on jito-solana leaders (the majority of stake): the bundle stage pre-locks a bundle's accounts and the banking stage is told not to lock anything the BundleAccountLocker holds, so a later-arriving bundle with a higher tip can take the bonding curve ahead of a banking-stage batch that has already been dispatched but has not yet built its TransactionBatch. (2) 'so they were already dispatched' does not follow from the per-CU comparison alone: on a jito-solana or BAM leader the ordering signal for a bundle is the tip, not the compute-unit price, so a rival that looks cheap per CU may have out-bid us on the lane that mattered. (3) 'auction interval' is not BAM's vocabulary; bam.dev speaks of scheduled batches / a scheduled sequence set by the BAM Node's rules and plugins.

**Evidence:** jito-solana core/src/bundle_stage/bundle_account_locker.rs: 'Handles pre-locking bundle accounts so that accounts bundles touch can be reserved ahead of time for execution ... used in BankingStage during TransactionBatch construction to ensure that BankingStage doesn't lock anything currently locked in the BundleAccountLocker'. Agave greedy_scheduler.rs: once batches are sent via send_batches() they are not reordered; unschedulable ones are pushed back. bam.dev docs: the BAM Node 'shall sequence transactions according to programmatic, stable rules' and the validator executes 'all received transactions in that exact order'; the preconfirmations page says a preconf is emitted after the validator 'has received a scheduled batch and committed to executing it'. The letter's own §4 context: the target's winning copies went through Jito bundles 16% and node1 24%.

**Replacement:** On an Agave leader, once a batch has been handed to a worker thread nothing that arrives later passes it, whatever it pays. The one exception we know of is a jito-solana leader, where the bundle stage pre-locks a bundle's accounts and the banking stage skips anything that conflicts, so a later bundle with a higher tip can still take the curve first. On BAM leaders the order inside each scheduled batch is set by the BAM node and its plugins, not by compute-unit price. Our bid was about ten times the rivals' median per compute unit and we still landed behind them; so either they were already dispatched when our copy arrived, or they came through a lane (a Jito bundle, BAM, a staked path) where the ordering signal is the tip rather than the price per compute unit. Our per-CU comparison cannot tell those two apart, which is why we ask about pathways in §5.


### [should-fix] You are right, and our measurements say the same. Every stream we can subscribe to reports the followed transaction after a scheduler has taken it

**Problem:** The 'yes' is correct, but the support is misattributed. Nothing the letter measured can observe scheduling; the only measurement is that the pre-confirmation copy leads the LaserStream copy by ~8 ms, which says nothing about where either sits relative to the scheduler. The statement holds because of where each feed is documented to be emitted (Helius: at execution; BAM: after the validator has committed to a scheduled batch; shreds and processed: later). 'Every stream we can subscribe to' is also broader than what the letter can vouch for; 'every stream we subscribe to' is what is true.

**Evidence:** Helius pre-confirmations overview: 'Helius preconfirmations are emitted from the execution stage — the instant the leader executes the transaction and its status is known, but before the result is recorded into an entry and turned into shreds.' bam.dev preconfirmations: 'A preconfirmation is emitted only after your validator has received a scheduled batch and committed to executing it.' The letter's own §3 table row 1 says the absolute leader-to-socket time is 'unknown in absolute terms'.

**Replacement:** You are right; it follows from where each feed is emitted, not from anything we can measure. Every stream we subscribe to reports the followed transaction after a scheduler has taken it


### [should-fix] The 50–70 ms is entirely downstream of that point.

**Problem:** Correct for the interval the letter measures on its own path (sighting after execution → our execution), but stated without scope. The letter itself argues two paragraphs later that for some copiers the race starts before the pre-confirmation is emitted, i.e. that part of the gap to the crowd may be upstream of that point. As written, the sentence and that paragraph contradict each other.

**Evidence:** Letter §2: 'Either they see the lead earlier than we do, or their path from send to execution is 40–50 ms shorter, or both. Nothing on our side splits those two.' Letter §3 last paragraph: 'for some copiers the race starts before your pre-confirmation is emitted.'

**Replacement:** The 50–70 ms we measure on our own path is entirely downstream of that point; whether the rivals' clock starts there too is what we cannot see from our side (see the note on the 5% below).


### [should-fix] | execution → seen back on LaserStream | about 8 ms | measured on same-signature pairs |

**Problem:** The same-signature pairs measure the arrival of the pre-confirmation copy against the arrival of the LaserStream copy, not execution against LaserStream. The pre-confirmation's own transit (leader → Helius → our socket), which row 1 of the same table calls 'unknown in absolute terms', sits on top of the 8 ms. So 8 ms is a lower bound on the feed lag, the '~66 ms after it leaves us' in §2 is an upper bound, and the 'about 60 ms by subtraction' row is an upper bound too. The 40–50 ms gap to the crowd is unaffected, since both sides are read off the same feed. The table should say so, or Helius will read 8 ms as an absolute and the 60 ms as a hard number.

**Evidence:** preconfSubscribe frame layout carries no emission timestamp (version, slot, tx_index, status, transaction bytes), so no client-side measurement can place execution in absolute time; only the difference between two feeds is observable. Letter §3 row 1: 'unknown in absolute terms'.

**Replacement:** | execution → seen back on LaserStream | at least about 8 ms: that is only the lead of the pre-confirmation copy over the LaserStream copy for the same signature; the pre-confirmation's own transit (row 1) sits on top of it | lower bound, measured on same-signature pairs |

(and in the row above: 'at most about 60 ms by subtraction' instead of 'about 60 ms by subtraction'; in §2: 'our copy executes at most roughly 66 ms after it leaves us')


### [should-fix] It could be the path from the relay to a leader outside Frankfurt, the leader's queue at that moment, or cold connections on our side

**Problem:** The list of candidate causes omits the one the letter's own arithmetic introduces: if the feed lag is larger than the 8 ms subtracted, part of the '~60 ms' is not on the send path at all. Leaving it out invites Helius to hunt for 60 ms on the Sender side when some of it may be LaserStream's lag.

**Evidence:** Same as the previous finding: the 8 ms is a difference between two post-execution feeds, not an absolute; Helius's own docs quote pre-confirmations '5 to 50 milliseconds faster than shreds' (blog) and decoded shreds 'roughly 8 ms ahead of the processed commitment level on average' (Preprocessed Transactions doc), which together imply an execution → processed lag well above 8 ms.

**Replacement:** It could be the path from the relay to a leader outside Frankfurt, the leader's queue at that moment, a feed lag larger than the 8 ms we subtract (the 40–50 ms gap to the crowd does not depend on that lag, since both sides are read off the same feed), or cold connections on our side


### [should-fix] One more data point, for what it is worth: about 5% of the competitor's copies executed *before* the lead's buy in the same block, which no post-execution feed 

**Problem:** 'which no post-execution feed can produce' and 'it shows that' assume those 5% were reactions to the lead's buy. A copy that sits before the lead in the block may instead be a reaction to an earlier signal (the coin's creation, an earlier buy on the same curve) or a transaction sent down the same path as the lead by the same operator; in either case no early feed is needed. The letter cannot distinguish these from the chain alone, so the inference should be conditional.

**Evidence:** Block index order between two writers of the same bonding-curve account equals execution order, so 'executed before' is sound; but nothing on the chain says the earlier transaction was triggered by the later one. The letter's §4 itself classifies triggers by heuristics ('for 8 of the 10 it is the wallet named in our own guard instruction').

**Replacement:** One more data point, for what it is worth: about 5% of the competitor's copies sit *before* the lead's buy in the same block. If those were reactions to the lead, no feed emitted after the lead's execution can produce them; they may instead be reactions to an earlier signal (the coin's creation, an earlier buy) or copies sent down the same path as the lead. We do not know which, and we are not asking you to explain it; it leaves open that for some copiers the race starts before your pre-confirmation is emitted.


### [should-fix] nothing Helius offers exposes a transaction before a scheduler has taken it, and the BAM commit frame is the earliest signal that exists.

**Problem:** The first clause is scoped to Helius; the second is a claim about the world and is not something Helius can confirm or the letter can support. Signals earlier than a BAM commit do exist outside Helius (a relay or block engine sees a transaction at ingress before any scheduler; an operator sees its own outgoing transaction). Asking Helius to confirm 'the earliest signal that exists' overreaches; asking them to confirm it is the earliest they distribute is answerable.

**Evidence:** bam.dev: the preconfirmation is emitted 'only after your validator has received a scheduled batch and committed to executing it' — i.e. after the BAM Node has already received and sequenced the orderflow. Helius overview: pre-confirmations are 'the lowest-latency transaction signal Helius offers' — a claim about Helius's catalogue, not about all signals.

**Replacement:** nothing Helius offers exposes a transaction before a scheduler has taken it, and the BAM commit frame is the earliest signal Helius distributes.


### [should-fix] On `sendBundle` through Sender: 4 or 5 transactions (the two pages differ), and does a bundle go through every pathway or Jito only?

**Problem:** As of today both Helius pages say four: the Sender page reads 'Submit up to 4 fully-signed transactions for atomic, all-or-nothing execution' and the Sender Max page 'Submit up to 4 fully-signed transactions and they execute atomically (all-or-nothing) in order'. The five is Jito's own bundle limit. Telling Helius their two pages differ when they do not looks careless; the real question is why Sender caps at 4 where Jito allows 5.

**Evidence:** https://www.helius.dev/docs/sending-transactions/sender and https://www.helius.dev/docs/sending-transactions/sender-max, fetched 2026-09-29, both quote 'up to 4'.

**Replacement:** On `sendBundle` through Sender: your pages say up to 4 transactions where Jito's own limit is 5 — is 4 the Sender limit, and does a bundle go through every pathway or Jito only?


### [should-fix] In our A/B window every frame we received carried status 1 (a Helius execution frame),

**Problem:** Internally inconsistent with the rest of the letter unless the window's `includeBam` setting is stated. §1 says the subscription ran with 'BAM on' and §5 item 7 reports 44–69% coverage with BAM; BAM frames carry status 2, so a window with BAM on and non-trivial BAM coverage cannot consist only of status-1 frames. Either the A/B window ran with `includeBam: false` (then say so, and the 9 ms lead is a Helius-only figure) or the status reading needs re-checking. Also, with `failed` unset, reverted transactions would arrive as status 0; 'every frame status 1' implies either a `failed: false` filter or that none of the sighted transactions failed, which is worth one word.

**Evidence:** preconfSubscribe doc: status '0 = failed ... 1 = success: the message is a Helius preconfirmation and the transaction has executed; 2 = unknown: either a BAM preconfirmation, or a Helius preconfirmation whose execution status was unavailable'; 'A transaction delivered by both Helius and BAM counts twice.'

**Replacement:** In our A/B window (run with `includeBam: false`, so no status-2 BAM frame could appear) every frame we received carried status 1 (a Helius execution frame),

— use this only if that was the setting; if the window ran with BAM on, the status-1-only claim needs re-checking against the frames before it is sent.


### [should-fix] - The pre-confirmation frame's `tx_index` was 0 on most frames we received, so we take the block index from LaserStream.

**Problem:** Per the docs `tx_index` is 0 only on BAM frames; Helius execution frames carry the slot index. If most received frames had `tx_index` 0, either most were BAM frames (which contradicts 'every frame carried status 1' in §5 item 8) or Helius frames arrived with `tx_index` 0, which is a bug Helius would want reported as such, not as an aside. The note should say which.

**Evidence:** preconfSubscribe doc: 'tx_index ... Always 0 for BAM preconfirmations'; overview: for Helius preconfirmations the field 'represents slot index', and BAM and Helius frames 'differ in the tx_index field (always 0 for BAM)'.

**Replacement:** - The pre-confirmation frame's `tx_index` was 0 on most frames we received, including status-1 Helius frames, where your docs say it carries the slot index; so we take the block index from LaserStream. If that is not expected on your side it may be worth a look.


### [should-fix] Fees are what each transaction paid, expressed per requested compute unit.

**Problem:** Ambiguous on the one thing that decides whether the 'buyers ahead of us pay less' argument holds: whether transfers to Jito, BAM or relay tip accounts are counted. If they are not, a rival that paid its way with a 0.01 SOL tip on a bundle shows as 'cheaper per CU' while having out-bid us on the lane that ordered the block; if they are, the letter should say so, since a tip is not a scheduler input on a plain Agave leader. Either way the definition must be explicit for Helius to reproduce the column.

**Evidence:** Agave transaction_priority.rs orders by reward/(1+cost) where reward is the transaction fee (base + priority); a SystemProgram transfer to a tip account is not part of it. jito-solana's bundle stage orders bundles by tip. The letter's §2 quotes 'our 12.86M' per CU, which excludes our own 0.0011 SOL Sender tip, so the comparison is fee-only on our side at least.

**Replacement:** Fees are the base plus priority fee each transaction paid, expressed per requested compute unit; transfers to Jito, BAM or relay tip accounts are not included, so a rival that paid its way with a tip shows as cheap here.

— if tips were in fact included, replace with: 'Fees are the base plus priority fee plus any transfer to a Jito, BAM or relay tip account, expressed per requested compute unit.'


### [nit] On an Agave leader the scheduler orders what is queued by fee per compute unit and releases block space at a paced rate through the slot; each pass dispatches t

**Problem:** Two small precision points for a reader who knows the code. The priority is reward divided by cost-model cost (signatures, write locks, data size and the requested CU limit), which for a ~140k-CU-limit transaction is dominated by the requested limit, so 'fee per compute unit' is a fair shorthand but not the rule. The cost pacer's fill time is an Option and operator-configurable (default: slot length minus a non-fill margin), so 'releases at a paced rate' holds in the default configuration, not unconditionally.

**Evidence:** transaction_priority.rs: 'P = R / (1 + C) where P is the priority, R is the reward, and C is the cost towards block-limits'; cost from CostModel::calculate_cost_for_executed_transaction(...).sum(). scheduler_controller.rs: 'struct CostPacer { block_limit, shared_block_cost, detection_time, fill_time: Option<Duration> }'; DEFAULT_SCHEDULER_PACING_FILL_TIME_MILLIS = DEFAULT_MS_PER_SLOT - DEFAULT_SCHEDULER_PACING_NON_FILL_TIME_MILLIS; scheduling_budget() returns block_limit when fill_time is None. Main loop calls process_transactions then receive_and_buffer_packets, so each pass sees what was queued at that moment.

**Replacement:** On an Agave leader the scheduler orders what is queued by fee per unit of cost-model cost (for a transaction like ours, in effect fee per requested compute unit) and, in the default configuration, releases block space at a paced rate through the slot; each pass dispatches the best-paying transactions queued at that moment.


### [nit] That is also why our fee does not help.

**Problem:** Too absolute. Under the pacer a higher fee does pass rivals that are still queued and not yet dispatched (the scheduler pops by priority each pass); what the fee cannot do is pass rivals already handed to a worker. The letter's own next sentences make exactly that distinction.

**Evidence:** greedy_scheduler.rs pops from the priority-ordered container each pass with a per-pass budget; scheduler_controller.rs inserts new packets between passes.

**Replacement:** That is also why a higher fee did not help here.


### [nit] | fee on every copy | 1,800,001 lamports priority on a 140,000 CU limit = 12,857,143 micro-lamports per CU |

**Problem:** The equality runs the wrong way. 1,800,001 lamports / 140,000 CU = 12,857,150 µlamports per CU; the figure 12,857,143 is the compute-unit price that was set, and 12,857,143 × 140,000 / 10^6 = 1,800,000.02 lamports, which the runtime rounds up to 1,800,001. State the price as the input and the fee as the result so the arithmetic checks.

**Evidence:** Arithmetic; the prioritization fee is ceil(cu_price × cu_limit / 10^6) lamports.

**Replacement:** | fee on every copy | compute unit price 12,857,143 micro-lamports per CU on a 140,000 CU limit = 1,800,001 lamports priority fee (1,800,000.02 rounded up) |


### [nit] | optional trigger feed | `preconfSubscribe` on `beta.helius-rpc.com`, our 500 addresses, `accountRequired: [pump.fun]`, all regions, BAM on |

**Problem:** Helius will try to reproduce the subscription; the row does not say which filter held the 500 addresses (must be `accountInclude`, since `accountRequired` means 'all of these') and names the pump.fun program by nickname rather than its id.

**Evidence:** preconfSubscribe doc: accountInclude 'must reference at least one of these accounts' (500 max); accountRequired 'must reference all of these accounts'; regionInclude 'if non-empty, the transaction must originate from one of these regions'; includeBam defaults to true.

**Replacement:** | optional trigger feed | `preconfSubscribe` on `beta.helius-rpc.com`, `accountInclude` = our 500 addresses, `accountRequired: [6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P]` (the pump.fun program), no `regionInclude`, `includeBam: true` |


## Lens: Helius support / solutions engineer who asked for 5–10 matched examples with both signatures and the customer's server timestamps

Problems found: 25

Overall: Read as the Helius engineer who asked for matched examples with server timestamps, the letter is well organised, measured in tone, and honest — the admissions (no /ping, sends 30–80 s apart, 140k CU limit for 78k used, timestamps lost) build credibility rather than costing it, and it does not blame Helius anywhere. The must-fix items are the ones that would make the recipient's lookup fail or make them distrust the numbers: rows 8 and 10 carry the Jito/node1 signature, not the one Sender received; '20 copies in the examples below' against a 10-row table whose buyers-between sum to 32 not 57; no identification of which key/project to look up and a plan that no longer matches the account; and the '[name]' placeholder. The should-fix items are (a) jargon defined too late or not at all ('trigger' used before §4, 'lead' as a synonym that collides with 'slot leader', 'fills', 'probes/shadow A/B/guarded runs', 'the crowd', the guard's second function), (b) three internal inconsistencies an engineer will recompute (175 median vs 65–1,165 gaps in the table; 8 ms subtracted for our copy but not the rivals'; A/B ratios from two samples shown as one), (c) the '177 reverted on slippage' over-claim, (d) missing request details (Sender call shape, pre-confirmation on/off per window, creator rows 2/4/6, which rows had the feed), and (e) an ETA and clock discipline for the promised fresh pairs. Length: about a quarter can go — the Agave/BAM scheduler paragraph in §3, the '5% before the lead' paragraph, and the merges in §5 — without losing anything the recipient needs. Tone: only two lines read as complaint or speculation about others ('so we expected more'; the competitor's tipless path), both given replacements. What Helius can plausibly answer: from policy/knowledge — asks 3 (leader targeting), 4 (tip-buffer hold), 5 first half (SWQoS on paid-plan sendTransaction), 6 (TPS scope, bundle sizes, bundle pathways), 7 (coverage share), 8 (expected lead), 9 (preprocessed endpoint/plan/PoP), 10 (nothing earlier than BAM commit). From logs, if retained a week on — ask 2 for the eight Sender-received signatures (receipt → forward time, pathways forwarded on, leader targeted) and rows 8/10 by fee payer + IP; ask 8's 'which region served us' by IP; possibly ask 1 for pre-confirmation frames (source and region per signature). Probably cannot: ask 1 for LaserStream per-client per-message emission times (offer the SubscribeUpdate created_at fallback); ask 2's 'which pathway landed it' and the leader's execution time per transaction (not observable to Helius); ask 5's inference about another party's path; ask 7's per-slot leader coverage (likely not exposed); and, on the 09-22 data, any split of the cold-connection cost, since the customer's own send stamps are gone — which is why ask 2 should be reframed to Sender's internal handling only and the fresh pairs made the main path.


### [must-fix] the signatures above should let you look up on your side when your stream emitted each trigger and when Sender

**Problem:** For rows 8 and 10 the signature in the table is the copy that landed through Jito / node1. The copy sent to fra-sender was a sibling transaction (same nonce, different tip instruction, so a different signature) and that signature is gone with the disk. As written, ask 2 cannot be answered for those two rows by signature, and the recipient will search Sender logs for a signature Sender never saw. The column header 'relay tip' also does not say that it means 'the relay whose tip account the landed copy paid'.

**Evidence:** §1: 'one copy per relay, same nonce' and 'only one can ever execute'; §4 rows 8 and 10 show 'jito' and 'node1' in the relay column; bot/src/relay.rs:21-22 and docs/helius_support/examples_2026-09-29.md (tip account per landed copy). Helius Sender /fast takes no API key, so the only handles Helius has are the signature, the fee payer and the source IP.

**Replacement:** the trigger signatures above should let you look up when your stream emitted each trigger. For the copies: rows 1–7 and 9 landed through `fra-sender`, so the signature shown is the one Sender received. Rows 8 and 10 landed through Jito and node1; the copy we sent to `fra-sender` in the same millisecond was a sibling transaction (same nonce, different tip instruction, hence a different signature) that we no longer have — for those two, please search by fee payer `SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG` and source IP 159.195.66.100 in the second before the block time shown. (Also rename the column header `relay tip` to `landed via (tip account paid)`.)


### [must-fix] Across the 20 copies in the examples below, 57 other buyers of the same

**Problem:** The table below has 10 rows, not 20, and its 'buyers between' column sums to 32, not 57. The recipient will count and stop trusting the numbers.

**Evidence:** §4 table: buyers between = 2+6+5+3+0+6+0+6+2+2 = 32. docs/helius_support/SESSION_LOG.md: '57 rivals between trigger and copy over 20 paired copies' (22 paired, 2 without a trigger not chased) — a different, larger set than the ten shown.

**Replacement:** Across the 20 copies we could pair with their trigger from the chain (the ten in §4 are a subset chosen to show both outcomes; the full set is in the attached `examples_2026-09-29.md`), 57 other buyers of the same


### [must-fix] Setup during the 2026-09-22 trial (Professional plan; server 159.195.66.100 in Nuremberg, 3.6–3.9 ms round trip to each

**Problem:** The recipient cannot tell which account/key/project to look up (accounts hold several keys; LaserStream and pre-confirmation logs are per key), and the plan stated is not the current one — the account has been on Developer since the trial, so a lookup will show a different plan than the letter claims and ask 6 ('on our plan') is ambiguous. 'Each Frankfurt endpoint below' is also wrong: only laserstream-mainnet-fra and fra-sender are Frankfurt; beta.helius-rpc.com and mainnet.helius-rpc.com are not region-pinned. Do not include the key itself — name the project as the dashboard shows it. The LaserStream row should carry the full hostname (`laserstream-mainnet-fra.helius-rpc.com`).

**Evidence:** CLAUDE.md §0: 'Helius is on the Developer plan since the trial ended.' docs/TRIAL_REPORT_2026-09-22.md title: 'The two-day Professional trial'. VENDOR_FACTS 4.1 lists the regional Sender hosts; beta/mainnet hosts are global.

**Replacement:** Setup during the 2026-09-22 trial. Account: the one this ticket is filed under; API key / project `<project name as shown in the Helius dashboard>` (the key itself is not in this letter). It was on the Professional plan for the trial and has been on Developer since 2026-09-22; we will size the plan for the next run once we have your answers. Server 159.195.66.100 in Nuremberg, 3.6–3.9 ms round trip to `laserstream-mainnet-fra.helius-rpc.com` and `fra-sender.helius-rpc.com`:


### [must-fix] [name]

**Problem:** Placeholder signature; the letter cannot be sent as is, and the recipient wants a named person and role to reply to.

**Evidence:** Last line of the letter.

**Replacement:** <your name>, <role>
<company / project name> — replying on the account this ticket is filed under


### [should-fix] Thanks for offering to dig into this. Below: what we run, the numbers we measured, our answer to your point about

**Problem:** The one thing the recipient asked for (server timestamps) is missing, and the letter only admits it after the table in §4. Lead with it, so the engineer knows from the first paragraph what they will and will not get.

**Evidence:** §4 last paragraph: 'Our per-send server timestamps for these ... were lost with the old server's disk'.

**Replacement:** Thanks for offering to dig into this. One thing first: the server-side timestamps you asked for were lost with the trial server's disk on 2026-09-27, so the ten matched pairs in §4 carry chain data (both signatures, slot, block index, block time) rather than our stamps; fresh pairs with stamps will follow from the new server. Below: what we run, the numbers we measured, our answer to your point about


### [should-fix] Windows: 2026-09-22 01:38–03:31 UTC (probes) and 10:21–13:30 UTC

**Problem:** 'probes', 'shadow A/B', 'guarded runs', '1-SOL run' are internal names a Helius engineer does not share. More important for their lookup: the first window had no pre-confirmation subscription at all, so ask 1 ('your pre-confirmation frame, if any') is moot for rows 1–3 and they need to know that. Replace the whole sentence through '(a shadow A/B, then guarded runs and a 1-SOL run).'

**Evidence:** docs/TRIAL_REPORT_2026-09-22.md §2 run table: probes 01:38–03:31Z feed = 'LaserStream'; every later run '+ preconfirmations'; 83 + 35 + 20 + 18 + 38 + 60 = 254 sends, 171 after 10:21.

**Replacement:** Windows, all UTC on 2026-09-22: 01:38–03:31, 83 small test sends of 0.01 SOL on LaserStream only (no pre-confirmation subscription yet); 10:21–13:30, 171 sends with the pre-confirmation subscription on (an A/B of the two feeds, then sends with a stricter on-chain guard, and one run at 1 SOL a copy).


### [should-fix] 254 buy sends; 77 executed; 177 landed but reverted on our slippage

**Problem:** '177 landed but reverted on our slippage floor' claims every send landed and every revert was slippage. The chain record shows three revert causes (including 5 on the customer's own deadline guard) and 252 buy transactions, not 254. An engineer who pulls the hot key's history will see Custom 211 and Custom 2006 among the 'slippage' reverts and a 100%-landing claim that the data does not support. Delete the continuation 'floor because someone had already moved the price.' on the next line.

**Evidence:** docs/helius_support/SESSION_LOG.md (chain_examples.py txs): buy outcomes ok 77, Custom 6042 160, guard Custom 211 5, Custom 2006 10 = 252; examples_2026-09-29.md Method: 'our guard's Custom 211 = the deadline slot passed before landing'.

**Replacement:** 254 buy sends; 77 executed; of the rest, the chain shows 160 that landed and reverted on pump.fun's slippage check (someone had already moved the price), 5 that reverted on our own deadline guard and 10 on other errors; 2 sends we could not find on chain.


### [should-fix] | sending | Helius Sender `fra-sender.helius-rpc.com/fast` (0.0011 SOL tip), Jito Frankfurt block engine, node1 Frankfurt — one copy per relay, same nonce |

**Problem:** To reproduce or find the requests, the engineer needs the exact Sender call shape: transport (plain http), method, encoding, skipPreflight / maxRetries, tier (Sender Max default vs swqos_only), mev-protect. Ask 4 only makes sense once they know you were on the default tier.

**Evidence:** bot/src/relay.rs:21-22 and :464: `POST http://fra-sender.helius-rpc.com/fast`, JSON-RPC sendTransaction, base64, skipPreflight: true, maxRetries: 0; no swqos_only or mev-protect anywhere in bot/src.

**Replacement:** | sending | Helius Sender: `POST http://fra-sender.helius-rpc.com/fast`, JSON-RPC `sendTransaction`, base64, `skipPreflight: true`, `maxRetries: 0`, default tier (no `swqos_only`, no `mev-protect`), 0.0011 SOL tip to a Helius tip account; Jito Frankfurt block engine; node1 Frankfurt — one copy per relay, each a distinct transaction on the same nonce |


### [should-fix] `3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii`, "abort if the slot is past the deadline"), then pump.fun's own

**Problem:** The guard is described as a deadline check only, but §4 then says the trigger is 'the wallet named in our own guard instruction'. The recipient has no way to connect the two; they need to know the guard carries the copied wallet as an account and checks it.

**Evidence:** CLAUDE.md §3.4: 'guard (deadline + tracked-wallet check)'; examples_2026-09-29.md Method: 'the guard's hold check (tracked_min = 1) ... the guard instruction's second account is the wallet the bot copied'.

**Replacement:** `3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii`: abort if the slot is past a deadline, or if the wallet we are copying does not yet hold the coin — that wallet is an account of the instruction, which is how the trigger in §4 is read back from the chain), then pump.fun's own


### [should-fix] curve is seen, we send one buy of the same coin within about a millisecond.

**Problem:** 'trigger' is used from the §1 table onward but only defined in §4; 'the lead' / 'the lead's buy' (§2, §3, the §3 table) is used as a second name for the same thing and never defined; 'fill' / 'same-slot fills' is never defined. A Helius engineer will read 'lead' as the slot leader, which is exactly the other party in this letter. Define once here and use 'trigger' everywhere: replace 'the lead' at 'the very next buyer behind the lead on 86% of his fills', 'after we saw the lead', 'they see the lead earlier', 'the lead's buy' (§3, twice, and the §3 table's first row), and 'before the lead's buy' (§3 last paragraph).

**Evidence:** grep of the letter: 'lead' as the followed buy at lines 44, 53–54, 64, 77, 88; 'trigger' first defined at line 93; 'fills' at lines 42, 44, 57.

**Replacement:** curve is seen (that buy is the *trigger* below; a *fill* is a copy of ours that executed rather than reverted), we send one buy of the same coin within about a millisecond.


### [should-fix] In same-slot fills our copy sits a median 175 transactions behind the trigger in the block.

**Problem:** The table in §4 shows same-slot gaps of 65–1,165 with a median around 600; the recipient will see '175' and the table side by side and ask which is right. The 175 comes from the trial's own per-send log over all same-slot fills; the ten examples were picked to show buyers between us and the trigger, so their gaps are larger. Say so.

**Evidence:** docs/TRIAL_REPORT_2026-09-22.md §3: 'block-index gap behind the trigger in same-slot fills: p50 175'; SESSION_LOG: examples chosen '6 successful with rivals, 2 at position 1, 3 reverted 6042', same-block gap median 323 over the 20 paired copies; §4 table gaps 65, 232, 323, 386, 822, 827, 1067, 1165.

**Replacement:** In the trial's own per-send log, when our copy executed in the trigger's slot it sat a median 175 transactions behind the trigger in the block (the ten examples in §4 were picked to show buyers between us and the trigger, so their gaps run larger: 65–1,165).


### [should-fix] - **The crowd is about 40–50 ms ahead.** On triggers we saw first on pre-confirmations, the other buyers' copies of

**Problem:** The arithmetic is inconsistent: the letter subtracts 8 ms of LaserStream lag for our own copy (74 → 66 ms) but not for the rivals' copies (25 ms seen on LaserStream is read as 25 ms executed). An engineer will redo the subtraction. 'The crowd' is also undefined. Replace the whole bullet.

**Evidence:** §2 'Round trip' bullet: 'Taking about 8 ms off for the feed's own lag, our copy executes roughly 66 ms'; same bullet set then says 'their copies executed about 25 ms after we saw the lead' from a LaserStream sighting at p50 25 ms.

**Replacement:** - **The other copiers of the same wallets ("the crowd" below) execute about 50 ms before us.** On triggers we saw first on pre-confirmations, the crowd's copies of the same coin were first seen on LaserStream p10 5 / p50 25 / p90 68 ms after our sighting, i.e. (taking the same 8 ms of feed lag off) they executed roughly 17 ms after we saw the trigger. Ours executed about 67 ms after we saw it (1 ms to send, about 66 ms from send to execution). Either they see the trigger earlier than we do, or their path from send to execution is about 50 ms shorter, or both. Nothing on our side splits those two.


### [should-fix] - **Pre-confirmations did not change the outcome.** With the feed on, same-slot landings were 9 of 18 for

**Problem:** Two ratios from two different samples are placed side by side with no explanation of why the denominators differ (18/14 vs 43/17); the reader will assume an error. Name the samples. Replace the whole bullet.

**Evidence:** bot/BUILD_LOG.md:2432-2436: 'preconf-sighted sends (18 landed) ... LaserStream-sighted (15)'; 'Same-slot landings 9/18 (preconf) vs 9/14 (laser)'; docs/TRIAL_REPORT_2026-09-22.md:54: 'sends sighted first on preconf filled 3 of 43 in run 4 against 1 of 17'.

**Replacement:** - **Pre-confirmations did not change the outcome.** Among copies that landed in the guarded A/B runs, same-slot landings were 9 of 18 for pre-confirmation-sighted sends against 9 of 14 for LaserStream-sighted. In the last run (13:00–13:30 UTC), pre-confirmation-sighted sends executed 3 of 43 times against 1 of 17 for LaserStream-sighted (small numbers).


### [should-fix] That is also why our fee does not help. On an Agave leader the scheduler orders what is queued by fee per compute unit

**Problem:** This paragraph explains the Agave banking-stage scheduler and BAM auction ordering to a Helius engineer, who knows it better than the customer. It adds length and a faint lecturing tone without adding a fact they need. Keep the conclusion and the one measurement. Replace the whole paragraph.

**Evidence:** §3 second paragraph (six sentences); the only customer-specific content is the last sentence ('Our bid was about ten times ...').

**Replacement:** That is also why our fee does not help: a copy that reaches the leader after the rivals have already been dispatched cannot pass them at any price, on an Agave leader or a BAM one. Our bid was about ten times the rivals' median per CU and we still landed behind them, so they were already dispatched when our copy arrived.


### [should-fix] One more data point, for what it is worth: about 5% of the competitor's copies executed *before* the lead's buy in the

**Problem:** This paragraph asks nothing, Helius cannot act on it, and to a vendor it reads as an invitation to speculate about how another party (possibly another Helius customer) gets ahead of a transaction — which a support engineer will not do and may find uncomfortable. It also weakens the letter's otherwise clean 'we accept your scheduling point'. Delete the paragraph.

**Evidence:** §3 last paragraph, ending 'the race starts before your pre-confirmation is emitted.'

**Replacement:** (delete the paragraph)


### [should-fix] **only your emission timestamps split this**

**Problem:** Helius almost certainly does not log per-client, per-message emission times for LaserStream, so this row will get 'we cannot'. The customer can measure it themselves on the new server: every LaserStream SubscribeUpdate carries a `created_at` timestamp. Offer that as the fallback and ask the one thing only Helius knows — where that stamp is taken.

**Evidence:** bot/facts/streams.md:230: the SubscribeUpdate layout ends with `created_at: Timestamp`. VENDOR_FACTS 1.21 records the customer's own 7–9 ms measurement, so the client-side path is already built.

**Replacement:** **only a stamp at your edge splits this** — your logs for the signatures in §4 if you keep them, or, on the new server, the `created_at` stamp on each LaserStream `SubscribeUpdate` against our receive time, if you can tell us whether that stamp is set at the geyser plugin or at the edge that serves us


### [should-fix] "Trigger" is the listed wallet's buy we copied (for 8 of the 10 it

**Problem:** The count is wrong (7 of 10 rows have the guard-named wallet) and the recipient cannot tell which rows are which, nor that rows 2, 4 and 6 are creator launches where the 'trigger' is the creator's own first buy rather than a followed wallet's buy. They also need to know that rows 1–3 predate the pre-confirmation subscription (see the windows finding). Replace through the end of the sentence '... in our own guard instruction).'

**Evidence:** docs/helius_support/examples_2026-09-29.md rows: 'named by our guard' on rows 1, 3, 5, 7, 8, 9, 10; rows 2, 4, 6 are '(creator [...])'. Trial run table: probes (01:38–03:31Z) ran on LaserStream only.

**Replacement:** "Trigger" is the buy we copied. In rows 1, 3, 5, 7, 8, 9 and 10 the trigger wallet is the one named as an account in our own guard instruction; rows 2, 4 and 6 are creator launches, where the trigger is the listed creator's own first buy of the coin. Rows 1–3 fall in the window before we subscribed to pre-confirmations; rows 4–10 had the subscription on.


### [should-fix] (Frankfurt planned) and will send you ten fresh pairs with nanosecond receive and send stamps as soon as it runs.

**Problem:** 'As soon as it runs' gives the engineer nothing to plan against, and 'nanosecond stamps' are meaningless to them without knowing the clock source and its offset from UTC. Say when, exactly which stamps, and how the clock is disciplined.

**Evidence:** CLAUDE.md §0: 'A new server is to be set up (docs/NEXT_SESSION.md step 1)' with no date; the letter states no clock source.

**Replacement:** (Frankfurt planned, expected within <N> days) and will then send you ten fresh pairs carrying, for each: the trigger's receive time on LaserStream and on pre-confirmations (with the message's own `created_at`), the send time of every copy, and each relay's HTTP reply time — all in UTC from an NTP-disciplined clock whose measured offset we will state.


### [should-fix] 2. **Sender ingress and forwarding.** For our copy signatures: when `fra-sender` received the copy, when it forwarded

**Problem:** As phrased the ask promises to 'split the ~60 ms row', but without the customer's own send stamps (lost) Helius's ingress time cannot be compared to anything, and Helius does not observe which pathway actually landed a transaction or the leader's execution time. What they can give is their internal handling (receipt → forward), the pathways forwarded on and the leader targeted. Ask for that, and say plainly that the cold-connection split waits for the fresh pairs. Replace the whole item.

**Evidence:** §3: send stamps lost; §3 table's '~60 ms by subtraction'; VENDOR_FACTS 4.12 (leader targeting not documented) and 4.11 (pathway that lands is not observable from the docs). Sender takes no API key, so lookups are by signature / fee payer / IP.

**Replacement:** 2. **Sender handling.** For the copies that went through `fra-sender` (rows 1–7 and 9 by signature; rows 8 and 10 by fee payer and source IP as noted under the table): the time between Sender's receipt and its forward, which pathways it was forwarded on, and which leader (identity or slot) it was targeted at. Our own send stamps for these are gone, so we are not asking you to split the cold-connection cost on this data — that comes with the fresh pairs.


### [should-fix] Is that still so, with no tip? About a quarter of the competitor's winning copies

**Problem:** The second half of this ask invites Helius to infer how a specific other party sends, which a support engineer will not comment on; it also reads as the letter's second reference to studying a competitor. Keep the question about the customer's own options and drop the rest of the item's last sentence ('carry a very high priority fee ... tipless path.').

**Evidence:** §5 item 5 lines 2–3; §2 already introduced 'A competitor whose on-chain record we studied'.

**Replacement:** Is that still so today, with no tip, and does a tipless, high-priority-fee `sendTransaction` on a paid plan reach the leader by a materially different route or time than a Sender submission? (We see tipless, high-fee buys from other wallets landing ahead of ours on-chain, which is why we ask.)


### [should-fix] On `sendBundle` through Sender: 4 or 5

**Problem:** The 'two pages differ' because they describe two different products (Sender's sendBundle, up to 4; the RPC-proxied Jito sendBundle, up to 5), which the customer's own vendor-facts file already records. Asking it this way makes the engineer think the docs were not read carefully. Ask it as a confirmation and keep the pathway question. Replace through '... every pathway or Jito only?'

**Evidence:** docs/helius_support/VENDOR_FACTS_2026-09-29.md rows 4.9 ('Submit up to 4 fully-signed transactions' via Sender) and 4.10 ('up to 5 signed transactions via Jito's Block Engine. Proxied through your Helius RPC endpoint').

**Replacement:** On bundles: we read Sender's `sendBundle` as up to 4 transactions across all pathways, and the RPC-proxied Jito `sendBundle` as up to 5, Jito only — is that right?


### [should-fix] pre-confirmations 5–50 ms ahead of shreds and decoded shreds about 8 ms ahead of processed, so we expected more.

**Problem:** 'So we expected more' is the one line in the letter that reads as a complaint, and the pre-confirmation lead is stated three different ways across the letter (7–9 ms p50 / p90 14–38 in §2 and §3; median 9 / p90 27 here) without saying they are different windows. State the numbers once with their scope and ask neutrally.

**Evidence:** §2 'Round trip' bullet and §3 table row 1: 'p50 7–9 ms, p90 14–38'; §5 item 8: 'median 9 ms (p90 27 ms)'; VENDOR_FACTS 1.21 and DECISIONS 70 (whole-trial figures).

**Replacement:** pre-confirmations 5–50 ms ahead of shreds and decoded shreds about 8 ms ahead of processed; our 9 ms sits at the bottom of that range (over the whole trial: p50 7–9 ms, p90 14–38 ms), and we would like to understand where the rest of the lead goes.


### [should-fix] ## 5. What we would like you to check

**Problem:** Ten asks in one flat list mix two kinds of work that go to different people at Helius: per-signature log lookups (1, 2, and 'which region served us' in 8) versus product questions answerable from knowledge (3–7, 9, 10). Items overlap: 2 and 3 both ask about leader targeting; 1, 7 and 8 all ask about pre-confirmation timing/region; 10 belongs with the pre-confirmation group. Nothing says what happens if the 09-22 logs are no longer retained (a week old). Split into two groups, merge 7+8, move 10 after them, and add the retention line.

**Evidence:** §5 items 1–10 as written; log-retention windows for Sender / pre-confirmation traffic are not stated anywhere in VENDOR_FACTS.

**Replacement:** ## 5. What we would like you to check

**A. Look-ups in your logs, for the signatures in §4.** If Sender or pre-confirmation logs from 2026-09-22 are no longer retained, say so and we will rely on the fresh pairs from the new server. (Items 1–2 here, plus 'which region served us' from item 8.)

**B. Product questions you can likely answer without logs.** Sender: items 3, 4, 6, then 5. Pre-confirmations: items 7 and 8 merged into one, then 10. Preprocessed Transactions: item 9.


### [nit] | landed, reverted 6042 (someone filled ahead) |

**Problem:** '6042' is pump.fun's error code, not a Solana or Helius one; 'filled' is trading jargon. Say whose error it is (applies to rows 6 and 8).

**Evidence:** examples_2026-09-29.md Method: 'pump Custom 6042 = the fill would have been worse than our projected position (someone filled ahead)'.

**Replacement:** | landed, reverted with pump.fun error 6042 (slippage: someone bought ahead of us) |


### [nit] The filter works; the docs could lead with it.

**Problem:** Reads slightly as an instruction to the vendor; the same feedback lands better as an offer.

**Evidence:** §6 first bullet, last sentence.

**Replacement:** It works well; it would help other users if the docs led with it.


## Lens: safety and scope

Problems found: 6

Overall: The letter is clean on secrets: no `api-key=` value, no `HELIUS_API_KEY`, no UUID, no long hex, no e-mail or login name; every long base58 string is one of the 20 transaction signatures, and all 20 are present in `docs/helius_support/examples_2026-09-29.json`. The competitor's address does not appear (`grep '2CQgjc'` empty); the three 'competitor' references carry no identifier. Naming the hot key (swept and its nonces closed 2026-09-22, `docs/STATUS_LOG.md` 75), the program id (deployed, public), the old server IP (decommissioned netcup box, what Helius saw as the client address) and the trigger/copy signatures is appropriate — all are on chain or needed for Helius' log lookups, and Helius already holds the 500-address subscription the triggers come from. Relays are disclosed factually (Sender, Jito, node1 in the trial; `docs/TRIAL_REPORT_2026-09-22.md` 58–61 confirms node1 live in run 4) and the letter nowhere states a Helius-only sending rule, so it does not misstate decision 73a (streams Helius-only, sending any relay). Nothing commits the user to spending or a plan upgrade; every plan/credit mention is a historical fact or a question. The one item that could lead to the prohibited disclosure is the offer to share the analysis script, which hard-codes the competitor's address (`bot/scripts/analysis/chain_examples.py:564`) — fixed by offering the method instead. Two tense overstatements ('we are fixing', 'are bringing up') and the stale plan name are the other real issues. Outside this lens, for the numbers reviewer: the §2 aggregate (20 copies / 57 buyers / 39 cheaper) is scoped to a table that shows only ten pairs summing to 32 / 23, and table row 8 shows a Jito-tipped copy that landed while the trial report (line 60) says Jito never landed a buy copy all day.


### [must-fix] Thanks again. We can share the analysis script and, once the new server runs, the raw frames.

**Problem:** The letter offers to hand Helius the analysis script, but that script hard-codes the reversed competitor's wallet address, which the letter itself carefully never names. Sending the script as offered would disclose the address the user has decided to keep out of this exchange.

**Evidence:** /home/mdghlas/HFT_system/bot/scripts/analysis/chain_examples.py line 564: `TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"  # the reversed target wallet`, and its output carries a `target_wallet_among_rivals` field (examples_2026-09-29.json). The letter itself is clean: `grep -n '2CQgjc' REPLY_TO_HELIUS_2026-09-29.md` returns nothing, and the three 'competitor' mentions (lines 43, 89, 131) carry no address. The script also builds its RPC URL from `HELIUS_API_KEY` in `scorer/.env` (line 134) — not printed, but one more reason not to ship the file as is.

**Replacement:** Thanks again. We can describe the analysis method in detail and, once the new server runs, share the raw frames.


### [should-fix] apart and we never called Sender's `/ping`; we are fixing that, together with a burst of 4–6 distinct copies per
intent, a CU limit sized to the ~78k we use, an

**Problem:** "we are fixing that" overstates what is done: none of the four items is in progress. They are queued for the next session, after a server that does not yet exist, so the letter should not imply active work.

**Evidence:** /home/mdghlas/HFT_system/docs/NEXT_SESSION.md lines 53–65 list `/ping` warming, dispatching all copies at once, four-to-six paths per intent, the Sender region per slot and the CU limit as Step 3 work after Step 1 (the new server) and Step 2 (measure first). /home/mdghlas/HFT_system/CLAUDE.md §0: "changes queued in `docs/NEXT_SESSION.md`"; "A new server is to be set up".

**Replacement:** apart and we never called Sender's `/ping`; we will fix that on the new server, together with a burst of 4–6 distinct copies per
intent, a CU limit sized to the ~78k we use, and a Sender region chosen from the leader schedule).


### [should-fix] Across the 20 copies in the examples below, 57 other buyers of the same
  coin sat between the trigger and us; 39 of them paid less per compute unit than we did

**Problem:** The claim points at "the examples below", but the table in §4 has ten pairs, not twenty, and its own columns sum to 32 buyers between (23 cheaper per CU), not 57 / 39. A reader who adds up the table will find the sentence wrong and doubt the rest. The 20 / 57 figures are from the full paired set in the chain rebuild, of which the ten shown are a subset.

**Evidence:** Letter table rows 1–10, column 'buyers between': 2+6+5+3+0+6+0+6+2+2 = 32; column 'of them cheaper per CU': 1+6+5+2+0+4+0+1+2+2 = 23. /home/mdghlas/HFT_system/docs/helius_support/examples_2026-09-29.json: 22 examples, 20 paired with a trigger, `rivals_between_count` summed over the 20 = 57, 10 `chosen_signatures` (sum 32). examples_2026-09-29.md line 92 also speaks of 'the 20 paired copies'. Whether 39 or 40 is the right 'paid less' count (the JSON's priority-lamports count over the 20 is 40) is for the numbers lens; this finding only fixes the scope of the sentence.

**Replacement:** Across the 20 copies we could pair with their trigger from the chain (the ten in §4 are half of them), 57 other buyers of the same
  coin sat between the trigger and us; 39 of them paid less per compute unit than we did.


### [should-fix] Setup during the 2026-09-22 trial (Professional plan; server 159.195.66.100 in Nuremberg, 3.6–3.9 ms round trip to each
Frankfurt endpoint below):

**Problem:** The only plan the letter names is Professional, but the account has been on Developer since the trial ended, and two later questions lean on it ("can it be raised on our plan?", "our Professional key"). Helius will see a Developer key; the letter should state the current plan plainly so the answers apply to it — without promising an upgrade, which the letter must not do.

**Evidence:** /home/mdghlas/HFT_system/CLAUDE.md line 31: "Helius is on the Developer plan since the trial ended." Letter line 134: "can it be raised on our plan?"; line 144: "for our Professional key" (true on 2026-09-22). No sentence in the letter commits to spending or to a plan change (grep for plan/upgrade/credits/pay: only historical facts and questions). The IP in the same sentence is the decommissioned netcup box (/home/mdghlas/HFT_system/deploy/VPS_RUNBOOK.md line 3; helius_support/SESSION_LOG.md line 11 'does not answer') and is appropriate to name: it is what Sender and LaserStream saw as the client address and is needed for their log lookups.

**Replacement:** Setup during the 2026-09-22 trial (Professional plan at the time; the account has been on Developer since the trial ended; server 159.195.66.100 in Nuremberg, 3.6–3.9 ms round trip to each
Frankfurt endpoint below):


### [nit] Written for Helius support and solutions engineers. Everything below is measured on our side or read from the chain;
the internal sources are listed in `SESSION

**Problem:** The header block reads like a preface to the letter; only its last sentence says it is not to be sent. Someone pasting the file into a support portal could include it (it names an internal file), and nothing reminds them that `[name]` at the end is still a placeholder.

**Evidence:** Letter lines 3–4 (above the `---` on line 6) and line 162 `[name]`. The Markdown `---` separator alone does not say which side is the message.

**Replacement:** _Internal note, not part of the message: written for Helius support and solutions engineers. Everything below is measured on our side or read from the chain; the internal sources are listed in `SESSION_LOG.md`, not in the letter. Send from "Hi," down, and replace `[name]` at the end before sending._


### [nit] We are bringing up a new server
(Frankfurt planned) and will send you ten fresh pairs with nanosecond receive and send stamps as soon as it runs.

**Problem:** "are bringing up" implies the server is being provisioned now; per the project state it is still to be set up. The promise to send ten fresh pairs is fine (it commits effort, not money), but the tense overstates progress.

**Evidence:** /home/mdghlas/HFT_system/CLAUDE.md line 29–31: "A new server is to be set up (`docs/NEXT_SESSION.md` step 1)"; /home/mdghlas/HFT_system/docs/NEXT_SESSION.md lines 31–36 (Step 1 — the new server) describe work not yet started.

**Replacement:** We will set up a new server
(Frankfurt planned) and will send you ten fresh pairs with nanosecond receive and send stamps as soon as it runs.
