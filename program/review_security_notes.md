# Security / failure-mode review of program/SPEC.md — working notes (reviewer, 2026-09-17)

Written incrementally. Findings are refined in the final structured output; this file is the crash-proof log.

## Read so far
- SPEC.md (776 lines, whole), facts/token_layout.md (whole), facts/spec_evidence.md (whole), facts/pump_wire.md (whole),
  facts/his_semantics.md (whole), facts/pinocchio.md §0–§6, facts/runtime_rules.md §1–§4, §7–§8, README.md, BUILD_LOG.md.

## Candidate findings (to verify)
1. No program-free exit path in the spec: every exit goes through `sell_keep`; a program-side failure class
   (pump arg change, S3/S4/S6 refusal from a template bug, any code bug) strands every open position.
   The bot knows the exact amount after LaserStream confirms the buy, so a top-level `pump.sell` with an explicit
   amount needs no program. SPEC §4.3 has this only for the PumpSwap case.
2. `deadline_slot = u64::MAX` "for no deadline" (§2.1) is a footgun on the nonce lane (no blockhash expiry):
   a buy with no deadline could land arbitrarily late. Should be a bot-side prohibition.
3. G5 conflates "account absent" (lamports 0) with "exists but not a token account" (lamports>0, data_len<165),
   both → 212 TrackedNotHolding; a wrong-index bot bug (e.g. following his_semantics.md §3.1 order
   [token acct, mint, wallet] instead of SPEC order [mint, wallet, token acct]) shows up as a silent 212 stream
   that the bot classifies as "their buy did not land". Suggest lamports>0 && not-token → 213.
4. §4.1 "identical bytes multicast to every relay" vs §4.4 "each relay accepts only its own tip accounts":
   copies differ per relay → not identical → nonce dedup (not status-cache dedup) is what protects. Consistent
   with §5 row but the header wording is wrong.
5. Stack frame: sell_keep frame holds [CpiAccount; 24] (~56 B each = 1,344 B) + [InstructionAccount; 24] (384 B)
   inside an inline(always) invoke_with_bounds; SBF frame limit 4 KiB; spec has no stack-size test item.
6. min_sol_out == 0 accepted by the program (his behaviour). Bot rule says never 0; program does not enforce.

## Verified (2026-09-17, later in the session)
- docs.rs pinocchio 0.11.2 `entrypoint/mod.rs` deserialize: accounts beyond MAX_ACCOUNTS are skipped with the input
  pointer advanced (dup-aware), so `program_entrypoint!(…, 32)` + S3 (>24 → 204) is sound.
- pump IDL (facts/pump_idl_sdk_2.0.0.json): 6072 "Cashback trade is missing the required remaining accounts";
  sell/buy account flags match SPEC §2.2/§4.1; `mint` read-only in both.
- SPEC §4.1 / §4.2 byte sizes recomputed: 1,164 and 790 — correct.
- Blocking findings settled on: (1) no program-free exit path + no loop-breaker for persistent sell failures;
  (2) 213/212 conflate benign race with persistent template/index bug (frozen, wrong program, wrong index) so the
  documented action "reconcile → re-issue" can loop; (3) `deadline_slot = u64::MAX` endorsed in §2.1 line 115 —
  on the nonce lane (no expiry, R §8) this opens positions at stale prices.
- Non-blocking: blockhash-lane 211 ≠ "not opened"; v1 message shifts instruction indices (§2.4 says 3 / 2-or-3);
  §4.1 "identical bytes" vs per-relay tips; stack-frame check missing from test plan; min_sol_out==0 accepted;
  re-issue after ix4 CloseAccount failure should drop CloseAccount; duplicate blockhash-lane sell copies pay the
  priority fee on the 100k limit each.
