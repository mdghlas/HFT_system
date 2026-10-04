# F6 refutation attempt: confirmed, high

Path, read by hand (the test was not run because builds are not allowed):
- ingest/status.rs:47 runs live_orphan_sweep every ops.orphan_sweep_interval_s (60 s in config.burst.json:938, shadow=false at :4).
- live.rs:1238 asks getTokenAccountsByOwner(hot, programId TOKEN / TOKEN22). This lists every account the hot key owns, ATAs included, with no filter on mint or account kind.
- live.rs:1261-1284: an account that is not one of the book's seeded accounts and not in flight, with amount > 0, is passed to book_orphan. book.rs:686-716 books it as Open, lane W, Tick(0).
- live.rs:652-660: one getAccountInfo(bonding_curve(mint)), sent once (rearm_reads is taken with mem::take). For a mint that is not a pump mint the reply value is null. live.rs:1081-1088 then does nothing, so the cache never learns the coin and the read is never sent again.
- build.rs:659 `self.cache.get(&p.mint).cloned()?` returns None with no counter and no alarm, every slot, forever.
- book.rs:557 open_positions counts the position. mod.rs:998 passes it to decide.rs:263, and config.burst.json:50 has max_open_positions = 1, so every buy is refused.
- On the next sweep the account counts as `known` (live.rs:1261), so it stays booked. mod.rs:425-436 re-arms it as Open on restart, and the one curve read returns null again.
- Also: publish_exposure (live.rs:641) counts it, so a drain that waits on exposure never finishes.
Nothing else stops it: there is no mint-owner or curve-existence check, no limit on attempts, and no step that gives up on an unsellable position (the only paused state is 215 Frozen, which needs a send).
Cost to an attacker: one ATA (about 0.002 SOL of rent) plus any token. Unsolicited spam airdrops to active wallets are common.
