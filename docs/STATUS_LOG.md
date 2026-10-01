# Status log

The dated status history of the project, moved verbatim from `CLAUDE.md` §8 on 2026-09-27. New entries are
appended here, newest last. The full previous `CLAUDE.md` is `docs/archive/CLAUDE_until_2026-09-27.md`.


- 2026-09-16 17:52 UTC — five-day recording stopped cleanly; archive verified (1,370,337 rows,
  789,235 tails, 100% join, eviction 0/0). Report: `study_archive/STOP_REPORT.md`.
- 2026-09-16 — entry latency measured against the recordings; pre-confirmation-class sight
  confirmed and quantified (`research/docs/target_live/ENTRY_LATENCY.md`).
- 2026-09-16 — this directory created; research moved in; target-wallet polling relocated to
  `~/target_wallet_live`; his complete transaction set fetched and decoded (46,985 rows).
- 2026-09-16 — **transaction version 1** found: live on mainnet since ~09-15 06:00 UTC, invisible to the
  version-0 scorer (~1% of successful pump.fun trades, a third of the target's sells after 09-16 04:33);
  every stream and parser in this system must support v1 (`research/docs/study_final/TX_VERSION_1_BLINDNESS.md`).
- 2026-09-16 22:10 UTC — **Phase 0 study delivered**: `research/docs/study_final/results/FINAL_MATH_ENGINE.md` + `.json`.
  Verdict **GO, conditional on the same-slot landing test** (C2 criterion 3, needs SOL). W0 passes
  (+0.055 ± 0.001), the consistency gate replicates (+0.067 vs −0.010 held-out), fixed exits (lane C hold5, lane W
  flip), no skip overlay, his late-sell rule rejected on our tails. Session log: `results/SESSION_LOG.md`.
- 2026-09-16 — ~~**correction to §4 [measured, `results/08_target_entries_sizing`]**: his lane 1/0 "creation snipes"
  are copies of ~177 tracked wallets that buy at age 0–1 (85–98% of his entries in every lane follow a tracked
  wallet's buy, same slot, same size); he does not react to creations or creators as such.~~
  **WITHDRAWN 2026-09-20 — this correction was itself wrong on lanes 1/0, which are 55.5% of his landed entries.
  See `docs/DECISIONS.md` 61.** Three independent defects: (i) `results/08_target_entries_sizing/entries.py:57-62`
  **never compared the copied wallet's address against the creator's** — the wallet class is tested first and makes
  the creator class unreachable, so "creators explain ~0%" is a class-priority residual, not a measured alternative;
  (ii) the archive's lane W **excludes creators by construction** (`scorer/src/engine.rs:1314-1328` assigns lane C
  when `trade.user == creator` and lane W only otherwise), so asking "was the copied wallet the creator?" on lane W
  returns 0% whatever the truth — verified, 0 of 1,283,723 lane-W rows; (iii) **the target's own address is inside
  his own inferred tracked-wallet list**, so 92–94% of his age-0/1 entries "copied" only himself, and the celebrated
  "same size, ratio p50 1.01" is his own size divided by his own size (99.5% within 2% of 1.0).
  **What replaces it**: on lanes 1/0 at coin age 0–1 he **selects on the CREATOR** — strictly forward-looking, a
  creator he has bought behind before is **~8× more likely** (25× on a narrower definition) to have their next launch
  bought, and ~70% of his age-0/1 entries are on a creator he had already bought behind. Decisive independent
  evidence: **all 2,065 of his on-chain `tracked_wallet` guards sit on lane 16; zero on lanes 1/0** — his own program
  says which lane uses wallet-tracking. The wallet-copy story survives **only on lane 16** (44.5% of entries), where
  it is correct.
  **Two things NOT established, and they must not be over-read**: (a) "he does not react to *creations*" and "he does
  not react to *creators*" are different claims — **only the second is refuted**; the creations half is **untested in
  either direction**. "He lands behind the dev 100% of the time" is a population constant (99.78% of all 57,587
  age-0/1 buyers are, since you cannot buy before the coin exists) and is **not** a personal signature.
  **(a2) CORRECTION, same day — the "+102 vs +3 index gap, so he is slow at age 0–1" inference is WITHDRAWN, mine and
  the refutation's alike.** That gap is a **transaction index within the BLOCK**, which counts every unrelated
  transaction in between, and **decision 55 already established that block index is the wrong measure** — on the
  coin's own buyers the target is the next buyer behind his trigger **86.5%** of the time. Whether he is fast or slow
  at age 0–1 is therefore **unmeasured**: the question that would settle it is how many buyers *of that coin* land
  between the dev's buy and his, and nobody has run it. Do not cite +102 for anything.
  (b) **Nobody has measured whether following creators is PROFITABLE.** The lift establishes that he does
  it, not that it pays, and the bar is +8.1% per SOL. No edge number exists for a creator arm.
- 2026-09-17 — **session 3 [measured, `results/14`–`19`]**: fill positions are all inside the trigger's slot (report
  wording corrected); a post-execution "congestion" entry is rejected (no positive cell); wallet records repeat
  (before ↔ after +0.71; hot buys of gated wallets +0.137 ± 0.004 held-out); the target's all-in landing cost is 4.5% of
  entry (0.1225 SOL per position), at which only gated-hot entries of ≥ 3 SOL clear the bar (+0.086); his green-candle
  deferral is worth +1.8% per chunk to him and did not transfer to our triggers; B.4 fetch done (254/260, 117k of 300k
  ledger credits).
- 2026-09-17 — **Phase 1 program built and tested** [measured, `program/BUILD_LOG.md`, `program/TEST_REPORT.md`]: pinocchio,
  three instructions (`guard`, `sell_keep`, `sell_keep_amm`; the buy is a top-level pump `buy_exact_sol_in` — supersedes
  §3.4's `buy_guarded`; binding spec `program/SPEC_CORE.md`), 11,736-byte ELF, 30 host + 60 SVM tests against the real
  pump.fun / fee / PumpSwap binaries and real accounts (Mollusk + LiteSVM, whole transactions incl. nonce lane and v1).
  Measured CU limits 105k/81k/127k; `min_tokens_out ≥ 1`. Not deployed (user's approval + cold key).
- 2026-09-21/22 — **Phase 2–3 on the Nuremberg VPS under the two-day Professional trial** (criterion §9, signed 23:51Z):
  scorer + sidecar on the box (pump only); program `3yNH6Tcw…` deployed with the cold key as authority (slot 449,216,440);
  the user's hot key `SWATm6pT…` funded 2.7 SOL; the live lifecycle built and audited (`bot/src/runtime/live.rs`); shadow
  windows measured the pre-confirmation feed (OFF, decision 70); **first real round trips 01:38Z**; probes at 0.01 SOL
  through 04:xxZ (decisions 71: refused-copy verdicts, the bonding-curve account filter, `hft-amm-sell`); interim σ ≈ 0.13
  pre-registered (≈ 0.3 with the lead's side wallets excluded, rule S1), Ê ≈ +0.02 per SOL — far from the +8.1% bar; the
  arrival-time finding above. Results: `bot/out_probe/probes_1/landing_report.json`, `bot/BUILD_LOG.md`.
- 2026-09-22 13:30Z — **Trial ended; report `docs/TRIAL_REPORT_2026-09-22.md`.** 254 sends, 77 fills; trade P&L −0.163
  (all in the six 1-SOL fills), landing fees 0.339, reverted copies 0.361. Position 1 reached on 7–13% of guarded sends;
  a clean position-1 fill pays (+13% on run 3's five at 1 SOL) but the misses cost more than the fills earn. The target
  is not faster: he is placed in front — ~~a private node1 lane (his four undocumented tip accounts are paid almost only
  by him)~~ **(withdrawn 2026-09-27: node1 runs 20 tip accounts open to any customer, including his four — the user, from
  node1)** and Jito bundles on the fills that matter. Verdict: not an edge to run for money as it stands; the levers are
  placement (a dedicated relay lane, a bundle lane) ~~and a list scored for landability~~ **(withdrawn 2026-09-27: held out,
  contested leads pay 4× more; see the 09-27 entry)**. 14:21Z: hot key swept to the
  user (1.7028 SOL), nonces closed, scorer stopped; the executor stays deployed under the cold key.
- Next (if resumed): node1's dedicated tier and a Jito bundle lane, tested with the same 5-position run; the scorer's
  side-wallet export; the design rewrite of §3.2 / `docs/STREAMS_AND_LATENCY.md` on the measured facts.
- 2026-09-27 — **Placement review, `docs/PLACEMENT_LEVERS.md` + `docs/DECISIONS.md` 72** [measured, `research/docs/study_final/
  results/21_placement_levers/`]. Contested leads are the edge, held out: the most-contested third of hot leads earns +0.166
  per SOL at position 1 on the second half against +0.038 for the least-contested third (z 22.9), which never clears the bar
  at any speed. Arrival at the leader is the lever: with the trial's guard and costs the most-contested third makes +0.073 per
  SOL deployed at our index gap of 175, +0.081 at 113 and +0.090 at the target's 64 (~15–30 ms of block time). Feeds are
  within ~10 ms of each other and are not the lever; the ~40–50 ms deficit sits between our send and execution and is not yet
  split (first job when the VPS answers, no SOL). The target wins contested slots with a fee-diverse burst under one nonce
  (node1 24% of his wins, a tipless high-priority lane 23%, Jito bundles 16% at a 0.103 SOL tip, Sender 11%); ~5% of his
  copies execute before the lead's buy (pre-execution presence, mechanism unknown). Next: the no-SOL steps of §6, then the
  code (burst, bundle lane, tipless lane, per-lead guard), then live runs on the user's approval.
- 2026-09-27 — **Tree cleanup, with the user's go.** Snapshot commit `80c2592` first. `CLAUDE.md` cut from 392 to 163
  lines (current state, map, rules); its full previous text is `docs/archive/CLAUDE_until_2026-09-27.md` and its §8 is
  this file. Eight superseded documents moved unchanged to `docs/archive/` (index there); backups and the node1 Tx Stream
  files moved to `bot/archive/`; links updated in current files only; end-of-file status notes on the three partly
  stale design docs. Nothing deleted; `research/` unchanged. The user plans a new server; the old VPS disk holds the only
  copy of the trial's run files.
- 2026-09-27 — **The old VPS was replaced; per the user its disk is gone.** Lost: the trial's per-copy run files, the
  recorded frames and relay logs, the scorer's state on the box, the box's filled-in configs. Not lost: all code (laptop
  and git), the deployed program, the study archive and research on the laptop, every trial number in the report, the
  build log and the decisions; no funds (the hot key was swept and the nonces closed on 2026-09-22). The send-path split
  is now a fresh probe measurement on the new server (`docs/NEXT_SESSION.md`).
- 2026-09-29 — **Reply to Helius support drafted and verified** (`docs/helius_support/REPLY_TO_HELIUS_2026-09-29.md`).
  Helius asked for 5–10 matched trigger/copy examples with our server timestamps and said the 50–70 ms starts after the
  leader has scheduled the followed transaction. The trial's server stamps are gone with the old disk, so the examples
  were rebuilt from the chain (`bot/scripts/analysis/chain_examples.py`; 22 copies paired, 10 chosen:
  `docs/helius_support/examples_2026-09-29.md/.json`): across 20 pairs, 57 buyers sat between the trigger and us, 39 of
  them paying less priority per CU (median 1.33M µlamports/CU against our 12.86M). Vendor and Agave facts pinned with
  URLs (`VENDOR_FACTS_2026-09-29.md`), three refuters on the pipeline answer (`REFUTATIONS_2026-09-29.md`), six lenses on
  the letter (`VERIFICATION_2026-09-29.md`). Helius's statement is confirmed: every feed sold (BAM commit, Helius
  execution, decoded shreds, processed) is emitted after a scheduler has taken the transaction. Fresh stamped pairs are
  promised from the new server (`docs/NEXT_SESSION.md` step 2).
- 2026-09-30 — **Step 3D (decision thread) built** (`bot/BUILD_LOG.md`, DECISIONS 76): journal instead of the whole-book write per send, coin addresses cached once per coin (0 PDA loops on the acted trigger path, measured by a unit test), paper arms and the four logs on side threads. 255/255 tests on the §6 command; the golden templates byte-identical. Not yet measured on a server (step 4).
- 2026-09-30 — **Step 3 of `docs/NEXT_SESSION.md` built on the laptop, reviewed, and the review's fixes applied — all
  uncommitted, nothing run on a box.** Built: 3C feeds (DECISIONS 75: first copy acts, no merge hold, node1 Tx Stream
  removed), 3D decision thread (76: the journal, cached coin addresses, paper arms and logs on side threads; the isolated-core
  check not built), 3A part 1 dispatch (77), part 2 warm connections (78), part 3 the buy burst and the Sender region per slot
  (79), 3B the transaction (80: v1 envelope, CU limits, loaded-data limits, the fee rule plumbed OFF), 3E the per-lead guard
  plumbed OFF (81), 3F program parity as a document (`program/PARITY_2026-09-30.md`: no program change). Review fixes (82):
  the journal is truncated only behind a snapshot that landed; the leader copy never shares a signature with the fra copy and
  a duplicate-signature batch is refused; a refused batch returns its nonce; one rate bucket per relay; the envelope default is
  legacy and v1 is gated per relay on `accepts_v1`; the closed nonce accounts are out of every config; the Helius support
  script logs no exception text. Tests (laptop, `--jobs 2`): `cargo test --features laserstream,live --lib` **315 passed / 1
  failed** (the by-construction `shadow_sender_records_and_opens_no_socket` under the live feature); `cargo test --lib` (the
  shadow build) **292 passed / 0 failed**; `cargo clippy --features laserstream,live -- -D warnings` clean. Needs the server:
  every measurement, the shadow run with the burst, the per-lane v1 probe, the nonce accounts. Needs the user: node1's quota,
  the scorer's tercile export, the go at each phase.
- 2026-10-01 — **Trial copies split by the slot leader's region** (`docs/helius_support/trial_slot_leaders.md`, script `bot/scripts/analysis/trial_slot_leaders.py`): Europe holds 77% of our 252 buy copies' leaders (Frankfurt 42%, Amsterdam 23%, London 11%), the US 14%, Asia 9%; in the guarded runs the position-1-class fill rate was 8% on European leaders (10 of 132) against 23% on US leaders (5 of 22). The geography hypothesis for the ~50 ms is not supported by our own fills; the term sits on nearby leaders (the relays' path and handling, or the crowd's earlier sight). Status note appended to `docs/PLACEMENT_LEVERS.md`.
