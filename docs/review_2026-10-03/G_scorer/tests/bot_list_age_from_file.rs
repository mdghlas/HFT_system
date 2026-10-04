// G_scorer review test 1 — belongs in bot/src/list.rs `mod tests` (uses its `file()` helper).
// Claim: `list.max_age_s` counts from the BOT's load time (`loaded_unix_ns`), never from the
// scorer's `generated_at` / `slot`, so a follow list the scorer wrote 12 days ago is "fresh" for
// two hours after every bot start (main.rs:515 loads with unix0; runtime/mod.rs:1015 and
// ingest/mod.rs:1122 compare `recv_unix_ns - loaded_unix_ns`).
// EXPECTED TODAY: this test FAILS on the last assertion (age_s == 0 for a 12-day-old file).
// After the fix (age from max(generated_at, loaded) or a refusal at load), it passes.

    #[test]
    fn a_twelve_day_old_list_is_stale_at_load() {
        // file() writes generated_at 2026-09-16T17:52:15Z; the bot starts 12 days later
        let start_2026_09_28_unix_ns: u64 = 1_790_553_600 * 1_000_000_000; // 2026-09-28T00:00:00Z
        let snap = ListSnapshot::parse(file(3), Path::new("x.json"), start_2026_09_28_unix_ns).expect("parse");
        let h = ListHandle::new(snap);
        let one_minute_later = start_2026_09_28_unix_ns + 60 * 1_000_000_000;
        // 2026-09-16T17:52:15Z = 1789581135 s; the file is ~11.3 days old one minute after start
        let file_age_s = one_minute_later / 1_000_000_000 - 1_789_581_135;
        assert!(file_age_s > 7_200, "the fixture is older than list.max_age_s");
        assert!(h.age_s(one_minute_later) > 7_200, "age_s = {} s: the 2-hour stop counts from the load, not from generated_at", h.age_s(one_minute_later));
    }
