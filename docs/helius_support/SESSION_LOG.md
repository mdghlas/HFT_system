# Helius support reply — session log (2026-09-29)

Crash-proof progress log for the reply to Helius support. A new session resumes from this file alone.

- 2026-09-29 — Started. The user asked for a reply to Helius support: they want 5–10 matched examples (trigger signature,
  our copy's signature, our server's timestamps), the explanation of why our copies land behind lower-fee rivals, where
  the 50–70 ms goes, whether their "the 50–70 ms starts after the leader has scheduled the followed transaction" is true,
  and product issues (pre-confirmations vs processed vs preprocessed). Evidence read: `docs/PLACEMENT_LEVERS.md`,
  `docs/TRIAL_REPORT_2026-09-22.md`, `docs/STREAMS_AND_LATENCY.md`, `docs/DECISIONS.md` 70–73a, `bot/BUILD_LOG.md`
  2330–2517, `bot/facts/streams.md`. State found: the trial's per-copy run files (server timestamps) are gone with the old
  VPS disk; the VPS at 159.195.66.100 does not answer; only two full signatures survive in the docs. Plan: (1) rebuild
  matched examples from the chain (our hot key's buys + the lead's buy in the same block, block indexes, rivals' CU
  prices) with a script; (2) vendor facts with URLs; (3) draft the reply; (4) adversarial verification; (5) deliver at
  `docs/helius_support/REPLY_TO_HELIUS_2026-09-29.md`.
- 2026-09-29 — Draft 1 of the reply written to docs/helius_support/REPLY_TO_HELIUS_2026-09-29.md (examples table pending); evidence workflow wf_0b2e9925-173 running (chain examples + vendor facts + refuters).
- 2026-09-29 — chain_examples.py sigs: 494 signatures of the hot key saved to `docs/helius_support/hotkey_signatures.json`; 0 inside the 2026-09-22 01:30–13:36Z window; outcomes {}.
- 2026-09-29 — chain_examples.py sigs: 494 signatures of the hot key saved to `docs/helius_support/hotkey_signatures.json`; 469 inside the 2026-09-22 01:30–13:36Z window; outcomes {'{"InstructionError": [6, {"Custom": 6042}]}': 160, '{"InstructionError": [3, {"Custom": 211}]}': 5, '{"InstructionError": [6, {"Custom": 2006}]}': 10, '{"InstructionError": [2, {"Custom": 214}]}': 74, 'ok': 156, '{"InstructionError": [2, {"Custom": 6003}]}': 10, '{"InstructionError": [2, {"Custom": 6005}]}': 52, '{"InstructionError": [2, {"Custom": 2006}]}': 2}.
- 2026-09-29 — chain_examples.py txs: 469 in-window transactions summarised into `docs/helius_support/chain_examples_txcache.json` (getTransaction, json, v1); kinds/outcomes {('buy', 'reverted: pump Custom 60'): 160, ('buy', 'reverted: guard Custom 2'): 5, ('buy', 'reverted: Custom 2006 at'): 10, ('sell-lane-failure (not fetched)', 'reverted: Custom 214 at '): 74, ('our-program-other', 'success'): 77, ('buy', 'success'): 77, ('sell-lane-failure (not fetched)', 'reverted: Custom 6003 at'): 10, ('other', 'success'): 2, ('sell-lane-failure (not fetched)', 'reverted: Custom 6005 at'): 52, ('sell-lane-failure (not fetched)', 'reverted: Custom 2006 at'): 2}.
- 2026-09-29 — chain_examples.py blocks: 21 blocks extracted into `docs/helius_support/chain_examples_blockcache.json` (21 getBlock calls so far, budget 40).
- 2026-09-29 — chain_examples.py report: 21 copies paired with triggers/rivals, 9 chosen (6 successful with rivals, 0 at position 1, 3 reverted 6042); wrote `docs/helius_support/examples_2026-09-29.md` and `.json`.
- 2026-09-29 — chain_examples.py blocks: 33 blocks extracted into `docs/helius_support/chain_examples_blockcache.json` (33 getBlock calls so far, budget 40).
- 2026-09-29 — Vendor facts pinned: `docs/helius_support/VENDOR_FACTS_2026-09-29.md` (67 rows across pre-confirmations,
  preprocessed, shred delivery, Sender / RPC sendTransaction, the Agave leader pipeline with file names, leader-schedule
  lookups; each row quoted with URL and tagged doc / source / inferred / unknown; then the pipeline answer and 12
  questions for Helius). Verdict: "the 50–70 ms starts after the leader has scheduled the followed transaction" is
  true — BAM pre-confs fire at commit-to-execute (post-scheduling, pre-run), Helius pre-confs at execution (pre-PoH),
  preprocessed = decoded shreds, `processed` = after Helius's node replays; no pre-scheduling signal exists (no mempool,
  Jito's shut 2024-03-09). Unknowns to ask Helius: Sender leader targeting / latency / tip-buffer hold, which endpoints
  served gRPC `SubscribePreprocessed`, the pre-conf hop budget and why we saw only 7–9 ms over processed. Sources
  fetched from helius.dev docs + blog, bam.dev, solana.com, anza-xyz/agave master. The heliusKnowledge MCP tool's doc
  fetches all 404'd today (its llms.txt paths moved); WebFetch on the docs worked. Next: fold the facts into
  `REPLY_TO_HELIUS_2026-09-29.md` (not modified by this pass).
- 2026-09-29 — chain_examples.py report: 22 copies paired with triggers/rivals, 9 chosen (6 successful with rivals, 0 at position 1, 3 reverted 6042); wrote `docs/helius_support/examples_2026-09-29.md` and `.json`.
- 2026-09-29 — chain_examples.py refresh: 22 copies re-read so the cache carries the guard's tracked wallet.
- 2026-09-29 — chain_examples.py report: 22 copies paired with triggers/rivals, 10 chosen (6 successful with rivals, 2 at position 1, 3 reverted 6042); wrote `docs/helius_support/examples_2026-09-29.md` and `.json`.
- 2026-09-29 — chain_examples.py report: 22 copies paired with triggers/rivals, 10 chosen (6 successful with rivals, 2 at position 1, 3 reverted 6042); wrote `docs/helius_support/examples_2026-09-29.md` and `.json`.
- 2026-09-29 — chain_examples.py report: 22 copies paired with triggers/rivals, 10 chosen (6 successful with rivals, 2 at position 1, 3 reverted 6042); wrote `docs/helius_support/examples_2026-09-29.md` and `.json`.
- 2026-09-29 — chain_examples.py report: 22 copies paired with triggers/rivals, 10 chosen (6 successful with rivals, 2 at position 1, 3 reverted 6042); wrote `docs/helius_support/examples_2026-09-29.md` and `.json`.
- 2026-09-29 — chain examples DONE. Deliverables: `docs/helius_support/examples_2026-09-29.md` (10 chosen of 22 paired copies, method,
  summary, caveats), `examples_2026-09-29.json` (all 22 with rivals; `chosen_signatures`), `hotkey_signatures.json` (494 sigs),
  caches `chain_examples_txcache.json` / `chain_examples_blockcache.json` / `chain_examples_rpc_log.json`, `tip_accounts.json`,
  `v1_transaction_config_sample.json`; script `bot/scripts/analysis/chain_examples.py` (sigs | txs | refresh | blocks | report).
  Corrections made on the way: 2026-09-22 00:00Z is unix 1790035200 (the task said 1789948800 = 09-21); the list key is `entries`
  not `ranking`; rivals' fee is read as meta.fee − 5000×signatures because most rivals are v1 envelopes with no ComputeBudget
  instruction (the RPC exposes `transactionConfig.priorityFee`, consistent); the trigger wallet is read from our guard's second
  account (169/252 copies), so it does not depend on the list file. Findings: 57 rivals between trigger and copy over 20 paired
  copies, 70% paid less priority than our 1,800,001 lamports (median 150,000); same-block index gap median 323 (65–1165);
  the target wallet sits between trigger and us in 2 copies (0 priority + 0.051 SOL Jito tip). 33/40 getBlock calls used; no RPC refusal.
- 2026-09-29 — Evidence workflow wf_0b2e9925-173 done: 10 chain-rebuilt examples (examples_2026-09-29.md/.json, script bot/scripts/analysis/chain_examples.py), 58 vendor/Agave facts with URLs (VENDOR_FACTS_2026-09-29.md), 3 refuters (REFUTATIONS_2026-09-29.md): conclusion stands, wording corrections on the scheduler (paced budget, priority = reward per CU, BAM leaders order by auction), the pre-conf ladder (our 7–9 ms lead over processed ≈ the decoded-shred claim, not the pre-conf claim), and no 'ties by arrival' claim. Next: draft 2 of the reply, then a verification workflow on the letter itself.
- 2026-09-29 — Draft 2 written (examples table in, scheduler and pre-conf wording corrected per the refuters, 10 asks). Next: verification workflow on the letter (numbers vs sources, technical, recipient read, secrets).
- 2026-09-29 — Draft 3 written and checked (no key, no target address, placeholders: project name, [N] days, name/role/company). Records: STATUS_LOG entry, DECISIONS 74, NEXT_SESSION step 2 item 4. Final regression workflow wf_992f9f47-b62 running.
- 2026-09-29 — Final pass (2 lenses) applied: subscription-off wording for rows 1–3, 9 ms below the 13 ms the docs imply, created_at question moved to item 1, status-2 puzzle stated, plan requirement stated without a spend promise, attachment copy examples_2026-09-29_for_helius.md (no 'target' wording). Letter final.
