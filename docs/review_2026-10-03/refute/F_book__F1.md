# F1 refutation attempt — confirmed (high)

Trace (bot/src/runtime/live.rs, exit_loop.rs):
- Close-out: overdue Buy -> on_deadline -> ReadNonce (706-713); nonce reply value != N -> ChangedUnknown (1066-1072, on_nonce exit_loop.rs:571) -> PollStatuses -> status Landed -> landed_sig set (1148-1149) -> Opened -> GetTransaction (776-783).
- getTransaction error reply: early return at 1035-1039, read_in_flight stays set. After READ_TIMEOUT_SLOTS=25 (live.rs:111) the flag is cleared (679-686) but the re-ask is gated on landed_sig.is_none() (684) -> no re-ask.
- getTransaction null/unreadable (confirmed commitment, rpc.rs:127, vs statuses with no commitment = processed): flag cleared at 1205, alarm at 1218-1221, no re-ask.
- Every later boundary: overdue && !read_in_flight -> close Some -> on_slot (exit_loop.rs:576-579) returns Wait because reclaim_sent is false on the ChangedUnknown path. Forever.
- Orphan sweep skips the seeded account while a Buy intent names it (1261-1266). No live gap handler re-drives CloseOut::on_gap (only paper uses on_gap).
- in_flight_buys counts every Buy in live.sent (runtime/mod.rs:985) -> veto MaxOpenPositions (decide.rs:263) with max_open_positions=1 (config.burst.json:50). publish_exposure counts it too -> drain waits.

What limits it (frequency, not severity):
- Needs the stream to have missed our own landed tx (LaserStream replays gaps via from_slot on reconnect, laser.rs:21/93, and a replayed own tx would still match by sigs in on_own_tx:508) AND one failed/null getTransaction.
- The on_own_tx "no TradeEvent" path (541-549) also enters it after a second failed fetch.
Consequence when it fires: up to 1.0 SOL unsold for the rest of the run, no further buys, error branch raises no alarm (only reads_failed counter).
