# G1 refutation: list age counted from the bot's load time

Verdict: partly. The code path is real. Severity drops from high to medium.

## What stands (checked)
- main.rs:515 `ListSnapshot::load(&list_path, unix0)`: loaded_unix_ns is the bot's start time.
- ingest/mod.rs:1122 list_age_s = recv_unix_ns - loaded_unix_ns -> runtime/mod.rs:1015 list_stale -> decide.rs:479 Skip(ListStale).
- list.rs:194 stores file_slot and generated_at, but nothing reads them for age. status.rs:160 has the same load-time measure.
- Nothing else checks the file's age: tools.rs:304 (check-config) loads with 0 and has no age check; VPS_RUNBOOK has no list-age check;
  the TUI pre-live check 5 (TUI_SPEC.md:51) does have one, but the TUI is not built.
- hft-bot.service: `After=... hft-scorer.service` only. There is no Requires= or BindsTo=.
- scorer/out_v1/follow_list.json: generated_at 2026-09-21T15:28:15Z, slot 449095528.
- So a bot started on that file treats it as fresh for 7,200 s.

## What weakens it
- It is already known and has a planned mitigation. NEXT_SESSION.md:68-69 item 2 says: "The scorer runs through every bot run:
  the bot counts the list's age from its own load and stops new buys after list.max_age_s = 7,200 s; the laptop's list is
  from 2026-09-21." CLAUDE.md §8 A says the same rule. The finding's claim that the docs are wrong applies only to the
  short sentence in §8 A.
- Reaching the bad state takes an operator error. Every live run needs the user's go, a shadow window first and the pre-live
  checks. When the scorer is running, it rewrites at report rounds whenever registry change_seq moves. Any entry whose
  fingerprint changes or whose status changes bumps change_seq (pump_scorer registry.rs:1474, 1484, 1513, 1583), so on a live
  feed the list gets rewritten nearly every round. A scorer restart replaces an old file within one round.
- Funds are learning size (0.01-0.05 SOL a position, NEXT_SESSION item 3), and the stop does fire 2 h after start.
- The cost line (107/399 failing DECISIONS 92) measures the new requirements. It is not a loss caused by the list's age.
  The real cost is "up to 2 h of buys on a list the scorer has not re-judged".

## The fix
The file_slot rule is sound. Because the scorer rewrites on every registry change, a quiet-but-alive scorer would not
trip it in practice. Use Requires=, or better BindsTo=/PartOf=, for the unit ordering.
