# F — position book, exits, recovery: reviewer notes (2026-10-03)

Declared hypotheses (before deep reading):
- H1  A BUY whose status says "landed" but whose fill fetch (getTransaction) fails / returns null is stuck for ever:
      never booked, never sold, nonce InFlight for ever, orphan sweep blind to it (in_flight), drain never ends.
- H2  HALT during an in-flight SELL: a verdict arriving during HALT is applied to a Paused position (ignored), the
      intent is consumed, and leave_halt restores `Selling` with no intent behind it -> never sold again.
- H3  A getAccountInfo(nonce) reply is applied to whichever BUY holds the nonce *now* (not the asker), and
      `NoncePool::observe` has no slot ordering -> RECLAIM against a fresh in-flight BUY / pool value rolled back
      to a spent N.
- H4  A sell that lands after the bot dropped its intent (expiry, restart) is unmatched -> proceeds never booked;
      the next sell 214 -> closed_externally with sol_out 0: P&L / loss stop read wrong.
- H5  The RECLAIM SentIntent leaks when the BUY resolves by another path (statuses/seeded): re-sent for ever.
- H6  Restart: live.sent is not persisted; folded journal intents are never resolved; first orphan sweep only at +60 s.
- H7  Pool of 4 (config.burst) vs burst rate and the deadline+RECLAIM time: the pool empties in a busy minute.
- H8  Double close-out step on one nonce read (on_nonce_account + the handler both step) -> two status polls.

## Outcomes (tests: tests/review_f_tests.rs, append to bot/src/runtime/tests.rs; patches: patches/)

H1 HELD (F1). Trace: live_boundary Buy overdue -> CloseOut ReadNonce (live.rs:708-713) -> getAccountInfo reply, value != N
  -> ChangedUnknown -> PollStatuses (live.rs:1067-1073) -> statuses reply landed -> landed_sig set, CloseStep::Opened ->
  GetTransaction (live.rs:770-778) -> reply error: returns at live.rs:1035-1039 with read_in_flight still true; or reply
  null (getTransaction is `confirmed`, rpc.rs:127, statuses are processed): fills_unreadable, read_in_flight=false
  (live.rs:1196-1199). Then: timeout branch re-asks only when landed_sig.is_none() (live.rs:684); Buy arm
  close.on_slot() returns Wait while reclaim_sent=false (exit_loop.rs:576-579). For ever. Orphan sweep skips the
  seeded account because a Buy intent holds it (live.rs:1262-1266). Exposure counts it (drain always times out);
  decide counts in_flight_buys against max_open_positions = 1 (decide.rs:263, config.burst.json risk) -> no buy for
  the rest of the run. Same dead end: on_seeded(Some(0)) -> Alarm, then Wait for ever (exit_loop.rs:611).
  Related: on_seeded(Some(b>0)) -> Opened -> PollStatuses (live.rs:1104-1106) -> empty -> ReadSeeded -> ... an
  unbounded loop at RPC round-trip pace (each reply asks the next at once).
  Path into it: an own-tx frame lost. laser.rs:377 drops on a full channel without a gap record (cross-surface A).
H2 HELD (F2). boundary.rs:128-131 returns before live_boundary while HALT; ingest still calls on_own_tx; both copies
  failing -> sell_failed_verdict filter Selling|SellingAmm fails on Paused (live.rs:398) -> no change, intent removed;
  leave_halt restores `Selling` (boundary.rs:60-66); boundary skips Selling (boundary.rs:180-182); nothing re-arms.
H3 HELD (F3), as a race. (a) NoncePool::observe has no slot (landing.rs:313-322): a processed read older than the
  stream rolls the value back to the spent N and raises nonce_foreign_advance (live.rs:470-474). (b) the reply handler
  steps whichever BUY holds the account now (live.rs:1067) — a fresh BUY gets SendReclaim before its deadline.
  Frequency [pending]: needs own-tx before account-update ordering (or a stream-missed path) + a new BUY leasing
  the first free nonce (landing.rs:329, first Free) within one RPC round trip. With max_open_positions=1 only after
  a FAILED buy (a landed one blocks new buys).
H4 DID NOT HOLD as stated: SELL_INTENT_MAX_AGE_SLOTS 200 > blockhash validity (<=60 old at sign + ~150 blocks), so a
  sell cannot land after its intent is dropped. Residual (low): a sell in flight across a restart that lands after the
  restart is unmatched; the re-armed sell then fails 214 -> closed_externally with sol_out 0, proceeds unbooked in
  pnl_live (the loss stop reads the chain balance, so it is unaffected).
H5 HELD (F4). The RECLAIM SentIntent is removed only by settle_reclaim; a BUY resolved by its own late copy
  (on_own_failed), by statuses or by the seeded read leaves it listed; resend_reclaim re-sends for ever (slow after
  40, live.rs:875-897); and with own-tx-first ordering the RECLAIM is the `holds` match for the old value so the slot
  stays `Reclaiming` for the run (live.rs:463-467): one nonce lost per occurrence.
H6 PARTLY HELD. live.sent is not persisted (LiveState::default(), mod.rs:476); journal-folded intents stay `Built`
  for ever (nothing resolves them; harmless for money: run_id is in the seed, landing.rs:211). Start-up orphan
  sweep does not exist: first sweep at +60 s (ingest/status.rs:35-38) though SPEC §7.5 says "at start-up" (F7).
H7 DID NOT HOLD for the live config: risk.max_open_positions = 1 and in-flight buys count (decide.rs:263), so at most
  one BUY holds a nonce at a time; the pool (4 planned) empties only through leaks (F4, F1).
H8 HELD (F8, low). on_nonce_account steps the close-out (live.rs:493-498) and the reply handler steps it again
  (live.rs:1068-1073): two getSignatureStatuses per nonce read; the second ask also clears read_in_flight.

Extra found on the way:
F6 orphan sweep books ANY token account of the hot key (on_sweep_reply, live.rs:1250-1290) incl. airdropped spam
  (anyone can create an account for the hot key); book_orphan -> Open; build_sell returns None at
  `cache.get(&p.mint).cloned()?` (build.rs) silently every slot; the curve read is asked once (rearm_reads taken,
  live.rs:653-660) and a null/ failed reply is never retried -> Open for ever, holds max_open_positions=1, re-armed
  at every restart.
F9 deploy/systemd/hft-bot.service comment: "touch bot/out/KILL" — the bot polls <paths.out_dir>/KILL
  (metrics.rs:400-423, main.rs:299); config.burst.json paths.out_dir = bot/out_burst. A KILL where the unit says
  stops nothing.
F10 (doc) journal "on the disk before the first copy leaves": it is QUEUED to the writer thread before the send
  and fsynced after; a process death in between loses the line. Money impact small (seeds carry run_id; the sweep
  finds the tokens).
