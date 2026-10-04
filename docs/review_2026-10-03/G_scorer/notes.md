# G — scorer and list contract: working notes (2026-10-03)

## Declared hypotheses (before deep reading)
H1. The dry run's empty list is all-dormant by wall clock (saved 2026-09-21, 168 h rule); after restart entries come
    back only on their own next trigger; meanwhile the bot's 2 h age stop counts from the BOT's load time, not the
    file's generated_at, so a stale on-disk list is tradable.
H2. scorer route.rs decodable_share does not mirror bot detector terminal_of (route counted decodable that the bot
    discards, or the reverse).
H3. Caps: the scorer's 500 cut and the bot's 500 cut disagree / creators and wallets compete; decoded feed cap 5000.
H4. bot_hints.contention_tercile / contention_share are read by the bot but never emitted by the scorer.
H5. A class or flag the scorer emits is misread by decide.rs (consistent ignored on lane C; tier ignored).
H6. The list does not select what the study says pays (neutral|strict consistent row below the bar, etc.).
H7. Successful-only view: failed-buy spam wallets look clean; no failure-rate gate.

## H1 (checked)
- registry.rs:172 Status::of: active <=24 h, idle <=168 h (DEFAULT_DORMANT_HOURS config.rs:139), dormant beyond.
- registry.rs:865 refresh(): hours = slot distance at 2.5 slot/s when now.streaming, else wall clock from last_seen_utc.
- registry.rs:2207-2227 follow_list(): wallet Rejected/Ungated -> excluded_by_gates FIRST; then Dormant -> excluded_dormant.
- saved 2026-09-21T15:28Z; dry run 2026-10-03 = ~12 days = ~288 h > 168 h => every non-gated entry dormant => 0.
- an entry returns only when apply() sees a new trigger (last_seen_slot = max(...)), registry.rs:836.
- BOT: list.rs age_s / ingest/mod.rs:1122 / runtime/mod.rs:1015 use snap.loaded_unix_ns (the bot's load time),
  never the file's generated_at; main.rs:515 loads at startup with unix0. => a 12-day-old file is traded for 2 h
  after every bot start, and is refreshed whenever the file's mtime moves (main.rs:1416-1440).
- hft-bot.service: After=hft-scorer.service, no Requires/BindsTo: bot starts with the scorer down.
- registry.json on disk: 1514 entries, 1070 active / 444 idle (as of 09-21).
- Refill after restart: (1) first report round (<=15 min, --report-interval 900 s) refresh() turns every loaded
  active/idle entry dormant -> change_seq bumps -> follow_dirty -> an EMPTY follow_list.json is written
  (report.rs:828). (2) the first registry write (<=1 h, --registry-interval 3600) archives every dormant entry
  (registry.rs module doc). (3) an archived entry returns only via observe() with `qualifies` = listed &&
  conf confirmed (registry.rs:1065); conf uses t = recency-weighted sharpe (half-life 24 h, config.rs:74) x sqrt(raw
  n) (score.rs:4157-4158): after 12 days each old outcome weighs 0.5^12 = 1/4096, so the FIRST fresh trigger decides
  confirmed/not (positive -> t ~ 30; negative -> provisional). Delay, coin-flip on one trade, and t inflated.
- Refill proxy [measured: bot/facts/list_audit_2026-10-03/list_activity_rows.json]: of the 399 wallets of the 09-21
  list, last tx within 1/6/24 h = 208/256/325 (52/64/81%); creators 49/67/84 of 99. Poisson on success rate gives
  346/387/393 (upper bound). Tx != scorer trigger, so these are upper bounds on returns.
- Dry-run gates file (scratchpad e803cb3c.../scorer_dryrun/gates.dry_run.jsonl): 1515 wallets: 778 leader/dormant,
  358 no_motion, 227 not_leader, 125 undecodable, 27 same_entity. Pool for refill: 778 wallets + ~408 creators.
H1 HELD.

## H2 (checked) decodable_share vs terminal_of
- scorer route.rs BOT_DECODED_BUCKETS [0 direct 6EF8, 1 axiom FLASHX8, 2 padre term9, 4 pump-mobile 6Vo3, 8 gmgn GMgnVFR8]
- bot tier2.rs:188 terminal_of: PUMP|PAMM->Direct, AXIOM, PADRE, PUMP_MOBILE, GMGN_PUMP (same ids); else Router -> discard.
- Program-id level: exact mirror. Residual gaps (low): direct pump `buy` (max_sol_cost) decodes size_exact=false
  (tier2.rs:458-462) and decide.rs:405-407 skips SizeIsBound; scorer counts it decodable. Shadow counters
  (bot/facts/feed_lead_2026-10-03/*_counters.json): bound_sizes minus axiom sells ~= 0-4 per run -> rare.
  Axiom v3 hops (2d/2e) are non-SOL quotes, not SOL triggers; consistent. decodable_share None when nothing
  attributed -> not judged (route.rs) OK. Order: listing_requirements inside score_wallet, before apply_same_entity
  (report.rs:216) -> representative chosen among requirement-passing wallets. OK.
H2 DID NOT HOLD (beyond the small direct-`buy` gap).

## H3 caps
- scorer --follow-top 500 (config.rs:1021), creators before wallets inside a tier; bot MAX_ENTRIES 500 top-by-file-order.
  Consistent. Preprocessed cap 5000 (ws.rs take(5000)); preconf take(500).
- At the empty list: main.rs:609 refuses empty include+required only at startup; reloader (main.rs:1440-1450)
  pushes an empty set; ws.rs:120 preprocessed request with accountInclude [] + accountRequired [pump] = all pump.
  DynamicInclude::mute refuses to mute the last address (merge.rs:71) — the author knew empty is dangerous; set() does not.
- config.burst/live/probe preconf classes ["hot"] exact match (list.rs:266) drops "strict" (202 of 256 hot-or-strict
  on the 09-21 list) — preconf disabled in burst, so latent.

## H4 contention hints
- scorer never emits contention_tercile / contention_share (grep -rn contention pump_scorer/src: none). On-disk
  bot_hints keys: trigger, guard, land_at_position, affiliated_buys_p50, expected_g_sol_p50, side_wallets_p50,
  side_sol_p50, run_share, first_gap_p50, edge_by_size, deadline_slots, size_hint_sol, exit, rug_rate.
- bot: fee rule disabled in engine; guard_rule "tight" in burst -> no cost today; per_lead admit_strangers high=1
  can never fire (no tercile). HELD as contract gap, cost 0 today.

## H5 classes / flags
- lane C engine_class_of ignores `consistent`; scorer lists creators regardless of consistency (rejected() is
  wallet-only, registry.rs:701; creator `listed` requires consistency only at registration score.rs:4368).
  registry.json: 3 creators consistent=false with class good/neutral (83wnFWXn good active) — cut by top today, but
  listable in a refill. HELD (medium).
- tier / hot_now / group / status read but unused by decide: probation wallets act like listed. [design] noted.
- strict -> hot row OK; neutral + consistent -> 'neutral|strict, consistent' row (act true, +0.067).

## H6 study vs list
- FINAL_MATH_ENGINE.md:26-28: only hot wallets (+0.1245) and good creators (+0.100 hold5) clear +0.081; the
  consistency-gated list as a whole (+0.067) does NOT. Engine row 'neutral|strict, consistent' act=true +0.067.
  On-disk list: 143 of 500 entries are neutral wallets -> acted on below the bar. HELD (user decision).
- --exclude-wallet absent from hft-scorer.service: our live fills enter G_r/F5/followers/motion of the leaders we
  copy (curve.rs:1346 only excludes --exclude-wallet keys). MOTION_MIN_G_OTHERS 0.5 SOL < our 1 SOL copy. HELD.

## H7 successful-only
- The bot acts only on outcome-known, non-failed lead buys (act_without_outcome=false; trigger feeds failed:false),
  the same population the scorer sees. Failure-heavy leaders are the best (DECISIONS 92). DID NOT HOLD as a cost.
- --dev-trigger-no-buy: bot lane C allows dev_buy 0 (decide.rs dust check only >0) -> consistent.
- holder-reward: scorer launcher = c.user (engine.rs:1531); bot matches user first then creator arg -> consistent.
- Mayhem: both skip (engine.rs:1567,1650; decide.rs MayhemCoin).

## Dry-run re-run command (compiles; lead runs it)
S=/tmp/claude-1000/-home-mdghlas-HFT-system/<session>/scratchpad/scorer_dryrun; mkdir -p $S;
cp ~/pump_scorer/out_v1/state.json ~/pump_scorer/out_v1/registry.json ~/pump_scorer/out_v1/registry_archive.jsonl $S/;
cd ~/pump_scorer && PUMP_STATE_PROBE=$S/state.json PUMP_ROWS_PROBE=out_v1/rows nice -n 10 cargo test --release --jobs 2 -- --ignored --nocapture a_real_checkpoint_dry_runs_the_wallet_gates
(the test's Cli is --venue pump,launchlab --credit-budget 9000000, not the unit's --venue pump ... --dev-trigger-no-buy)
