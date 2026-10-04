# F2 refute: partly (high -> medium)
Mechanism holds by reading: boundary.rs:128-131 returns before live_boundary while HALT; ingest/mod.rs:831 still calls on_own_tx;
live.rs:579-584 removes the intent once all live copies fail; sell_failed_verdict's filter (live.rs:406) misses Paused(Operator), so the
state is untouched; leave_halt (boundary.rs:60-64) restores Selling; boundary.rs:173-174 skips Selling; live_boundary iterates live.sent
only, and the creator_refresh timeout (live.rs:664-669) covers 2006 only. No watchdog for a Selling position without an intent.
Narrowing: HALT is operator-only (guard.sh writes KILL, never HALT); needs every copy to land-and-fail (6003/6004/other) inside the HALT
window (lost copies keep the intent, so the post-HALT poll handles them; a landed copy closes via close_live; 2006 self-heals by the
refresh timeout). Recovery: a restart re-arms carried live positions to Open (runtime/mod.rs:423-444). "HALT is usually pulled while a
flip sell is in flight" is unsupported. Patch is correct for the case.
