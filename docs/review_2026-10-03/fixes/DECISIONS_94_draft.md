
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
