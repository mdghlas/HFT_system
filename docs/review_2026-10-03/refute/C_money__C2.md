# C2 refute: a failed getBalance is booked as 0. Verdict: partly, severity low

- The start-up read cannot fail open. bot/src/main.rs:380-385 calls each of startup_reads() and returns
  Err("start-up chain read getBalance failed") on any RpcError (Transport, Http 429, Rpc, Shape "no result").
  The records are fed to the pipeline only after all four reads succeed (main.rs:387-390), so no failed
  getBalance pair ever reaches on_rpc_record as the first reply. hot_lamports_start always comes from a good read.
- Triggers are not decided before that read. start_run_mode (main.rs:775) runs before the consumer loop,
  so hot_lamports is Some(good) before the first live decision. The claim "until the first reply arrives,
  decisions skip the floor and the loss stop" does not hold in the shipped binary.
- The reviewer's test calls on_rpc_record directly on a fixture that skips main's start-up, so the failing
  test exercises a path the binary never takes.
- What remains: a failed mid-run read (the 60 s sweep, live.rs:1242, or the closed_externally re-read,
  live.rs:396) sets hot_lamports = Some(0) at runtime/mod.rs:618-630. The start stays correct, so this
  FAILS CLOSED: the balance floor (decide.rs:271-275) and the loss stop (realised = start - (0+open+in_flight))
  refuse every buy until the next good read, up to about 60 s. veto is per decision, not latched. Cost: missed
  buys for one sweep interval per failed read, plus a wrong "realised loss" figure in that window.
- Patch 01a (treat a reply without result.value as a failed read) is still correct hygiene. Patch 01b is moot
  for the binary, since live never decides with hot_lamports = None.
