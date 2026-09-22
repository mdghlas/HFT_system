# program — the on-chain executor

**Binding spec: [`SPEC_CORE.md`](SPEC_CORE.md).** `SPEC.md` is the long reference and holds the Phase-2
(bot) material; where the two disagree about the program, `SPEC_CORE.md` wins. Progress and every
measurement: [`BUILD_LOG.md`](BUILD_LOG.md).

Crate `pump_copy_executor`, pinocchio 0.11.2, `#![no_std]`, no framework. **No state, no PDAs, no signer
seeds, no config accounts, never panics.** Three instructions, 17 bytes of data each:

| opcode | name | what it does |
|---|---|---|
| `0x01` | `guard { deadline_slot, tracked_min }` | is it still slot ≤ deadline, and does the tracked wallet still hold ≥ N? **No CPI.** Accounts only when `tracked_min > 0`: `[mint, tracked_wallet, tracked_token_account]`. The slot comes from `Clock::get()`, so no Clock account is passed. |
| `0x02` | `sell_keep { tokens_to_keep, min_sol_out }` | sells all but `tokens_to_keep` on the bonding curve: reads our balance at execution and CPIs `pump.sell(balance − keep, min_sol_out)`, forwarding pump's whole account list verbatim. |
| `0x03` | `sell_keep_amm { tokens_to_keep, min_quote_out }` | the same keep semantics on PumpSwap, for a position whose curve migrated. Refuses an inverted pool (`base_mint == WSOL`) and a non-SOL-quoted pool (`quote_mint != WSOL`). |

Reading the balance on chain is the point: the next sale can be built and sent **blind**, before our own
fill is confirmed by the processed stream.

**There is no buy instruction.** The BUY is a top-level `pump.buy_exact_sol_in` the bot builds, with
`0x01` in front of it — `buy_guarded` (an older design, with the buy inside the program) is superseded by
`SPEC_CORE.md` §1 and §7.1. Errors are `Custom(201…226)`, table in §2; the bot keys on
(template, instruction index, code), never on the code alone.

Build: `cargo build-sbf --jobs 2` **in this crate only**, never while anything is recording and never two
compiles at once. Host tests: `cargo test --jobs 2 --lib`. The SVM tests (Mollusk, LiteSVM) of §9 are not
written yet. Rule: no follow-list logic, no config accounts, no plaintext tags, no logging on the success
path. Deploy is user-approved only; the upgrade authority goes to the user's cold key, by pubkey.
