export const meta = {
  name: 'hft-target-re-phase1',
  description: 'Reverse-engineer the target wallet router program, fee/relay model, entry and exit logic from the decoded 48h dataset, with adversarial verification',
  phases: [
    { title: 'Analyze', detail: 'independent deep-dives: router RE, copy-trader RE, fees/relays, entries, exits' },
    { title: 'Verify', detail: 'two refuters per dimension (recount lens, logic lens)' },
    { title: 'Critic', detail: 'completeness critic over all results' },
  ],
}

const SCRATCH = '/tmp/claude-1000/-home-mdghlas-hft-system-decoded/0e27853c-b56a-47cc-b01e-882ea4088b9d/scratchpad'
const COMMON = `You are a Solana HFT reverse-engineering specialist working on a real dataset. Work ONLY from the files described in ${SCRATCH}/DATA_README.md (read it first, fully). Use ${SCRATCH}/venv/bin/python for analysis. Machine has only ~3 GB RAM: never load ${SCRATCH}/norm.jsonl or txs_window.jsonl fully into memory - stream them line by line, and prefer norm_slim.jsonl (61 MB, has fee_payer/top/custom/direct/trade_event/tips/etc). Restrict every statistic to fee_payer == 2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG unless the question is about the other wallets. RPC calls (key in .helius_key) are allowed but keep them rare (<200) and sequential; a background job is using the RPC. Every claim you return must carry evidence: counts, percentages, example signatures, asm line numbers or file paths. Distinguish clearly between what the data proves and what is inference. Write any helper scripts and intermediate JSON you produce into ${SCRATCH}/agent_out/<your-dimension>/ so later stages can re-check them. Your final output is a StructuredOutput: be exhaustive and precise; numbers in the 'data' object must be reproducible.`

const RESULT_SCHEMA = {
  type: 'object',
  properties: {
    summary: { type: 'string', description: 'Dense narrative of what was established (can be long)' },
    findings: { type: 'array', items: { type: 'object', properties: {
      id: { type: 'string' }, claim: { type: 'string' }, evidence: { type: 'string' }, confidence: { type: 'string', enum: ['proven', 'strong', 'plausible', 'speculative'] }
    }, required: ['id', 'claim', 'evidence', 'confidence'] } },
    data: { type: 'object', description: 'Machine-readable constants/tables/formulas derived (free-form JSON)' },
    open_questions: { type: 'array', items: { type: 'string' } },
    files_written: { type: 'array', items: { type: 'string' } },
  },
  required: ['summary', 'findings', 'data', 'open_questions', 'files_written'],
}

const VERDICT_SCHEMA = {
  type: 'object',
  properties: {
    refuted: { type: 'array', items: { type: 'object', properties: { id: { type: 'string' }, why: { type: 'string' }, corrected_claim: { type: 'string' } }, required: ['id', 'why'] } },
    confirmed: { type: 'array', items: { type: 'string' } },
    unverifiable: { type: 'array', items: { type: 'string' } },
    additional_findings: { type: 'array', items: { type: 'object', properties: { claim: { type: 'string' }, evidence: { type: 'string' } }, required: ['claim', 'evidence'] } },
    notes: { type: 'string' },
  },
  required: ['refuted', 'confirmed', 'unverifiable', 'additional_findings', 'notes'],
}

const DIMS = [
  { key: 'router_re', effort: 'xhigh', prompt: `${COMMON}

DIMENSION: reverse-engineer the target's custom router program 3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA (and its sibling deployment GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU).
Inputs: ${SCRATCH}/custom_program.asm (SBF disassembly, entrypoint at line ~24979, dispatcher compares the opcode byte in the region around lines 1300-1530), custom_program.so, prog_GsaJ3...so, re_samples.json (full decoded sample txs per opcode incl. account lists, inner CPIs, events, logs), f7_gsaj3_samples.json, norm_slim.jsonl (all txs; custom.opcode/data_hex/data_len, custom_logs, err, inner_trades, trade_event), the pump IDLs.
pinocchio AccountInfo raw layout (pointer to runtime Account): +0 borrow_state u8, +1 is_signer, +2 is_writable, +3 executable, +4 resize_delta u32, +8 key[32], +0x28 owner[32], +0x48 lamports u64, +0x50 data_len u64, +0x58 data. The accounts slice is an array of 8-byte pointers to these (index i at slice+8*i). Instruction data pointer r2 / length r3 in the dispatcher region.
Deliver, with evidence:
1. The complete opcode dispatch table: every opcode value accepted (0x07,0x08,0x09,0x0b,0x0c,0x0e,0x0f,0x10,0x11,0x12,0x13,0x14,0x1b,0x1c,0x1e,0x1f,0x20,0x22, ... whatever the asm shows), the minimum data length check for each, which were actually used in the window (counts by opcode and outcome), and the field layout (offset, size, meaning) of every USED opcode (0x07, 0x09, 0x0e, 0x1c, 0x1e, 0x1f, 0x22) - correlate the data fields with the inner CPI args and TradeEvents across MANY txs (not just samples) to prove the semantics: e.g. prove 0x07 field1 = tokens-to-keep (sell amount = balance - field), 0x0e = [deadline_slot, sol_in, min_tokens_out] and how the on-chain token amount is computed (reproduce the pump bonding-curve math incl. fee bps from the inner buy args and the TradeEvent reserves), max_sol_cost multiplier, etc.
2. The account layout of each used opcode (index -> role), and how it maps onto the pump/AMM CPI accounts; what the 3 extra accounts in 0x07 are (check owners via RPC if needed).
3. Every guard/abort path: 'too fast' (two code sites: lines ~13204-13229 and ~15001-15020 compare an account's owner with another account's key - determine exactly which accounts for which opcode and what condition -> error code 481 vs the shared error path), 'token not initialized', 'unknown action', the panic (ProgramFailedToComplete) conditions, and the meaning of Custom error codes 170, 481, 2801, 3201, 102, 101, 6005, 2006 observed at the custom ix index (use custom_logs and the asm; map codes to conditions). Check whether the program compares clock.slot with the deadline field (sol_get_clock_sysvar call sites) and what happens when the deadline passed.
4. What the program does around the CPI: for 0x0e does it CreateAccount/InitializeAccount3 itself (inner sys/token ixs), does it ever close the token account (inner CloseAccount) or is CloseAccount always a separate top-level ix; does it read/verify the bonding-curve state before the CPI (which offsets of the curve account), does it forward min_sol_out; does it use invoke_signed with PDAs (any PDA seeds?).
5. The purpose of the program as a system-design answer: why sells (100%) and some buys go through it (cheap atomic abort so multicast duplicates cost only the base fee and revert the tip; on-chain exact-in computation from live reserves; deadline; pre-create guard), and what it does NOT do.
6. A corrected machine-readable 'target_system.json' content (same spirit as /home/mdghlas/hft_system_decoded/docs/decoding/targetsystem.json but correct): program ids (note the 'ff' typo in the user's file), routes per opcode with layouts, account mappings (index of mint etc.), direct-mode routes (pump buy_exact_sol_in / AMM buy_exact_quote_in / buy_exact_quote_in_v2), error code table, tx templates. Put it in data.target_system and list all discrepancies vs the user's file in data.discrepancies.` },
  { key: 'copytraders', effort: 'high', prompt: `${COMMON}

DIMENSION: characterize the OTHER wallets that appear in the target's history and decide whether they are the same operator or third-party copy-traders.
Wallets: 3ct4z3q2XHEGTb4Noe3Wh5iySA8e5UZawUXkWAnkfh5J (program F7hMV94qDyUXuv5HirXYJhU59AjuPfJMFaZFbwzLD62r, 7149 txs, 27 ok), FtHGnZUudsah5N4DwNztuwBSTgTN9RXeFXFTe7LB1xYk (51), DEV1sHFpZuSiXwGSkqSsUGqjqd9jhz6zoqdsqp15UpcA (6).
Inputs: f7_gsaj3_samples.json and misc_samples.json (raw-decoded samples with account lists), prog_F7hMV94q....so (+ run llvm-objdump from /home/mdghlas/.cache/solana/v1.52/platform-tools/llvm/bin/llvm-objdump if useful; strings show guard ids G:10..G:47, 'creator-vault', sha256, rent sysvar), norm_slim.jsonl (filter fee_payer), txs_window.jsonl (grep by signature for raw txs), positions.json (the target's positions and slots).
Deliver: (1) the F7hM opcode-4 data layout as far as it can be decoded (slot fields, 1 SOL amounts, the 32-byte key, the repeated (u64,u64,slot) tuples - test the hypothesis that they are observed trades used for on-chain verification); (2) timing of 3ct4z txs relative to the target's buys/sells on the same mint (same slot? tx index before/after the target? which mints); (3) where the tip at ix0 goes and how much; (4) why 99.6% fail (guard ids -> plausible conditions, e.g. the target's token account state); (5) for FtHGnZ/DEV1sH: what the extra ComputeBudget accounts (jitodont..., target pubkey) mean, which relays they tip, buy sizes, and timing vs the target; (6) verdict: same operator vs copy-traders, with evidence; (7) any implication for the target's design (e.g. does the target do anything to defend against copiers; do copiers ever front-run its exits).` },
  { key: 'fees_relays', effort: 'xhigh', prompt: `${COMMON}

DIMENSION: the transaction-landing model: relays, tips, priority fees, compute budgets, deadlines, nonces, dedup tags.
Inputs: norm_slim.jsonl (fields: fee, cu, cu_limit, cu_price, cb_tail_hex, nonce, tips[], seeded, shape, top[], custom, direct, side, route, pump_ix, err, trade_event, mint, custom.mint_acct2 for failed sells), fees.json (first-pass stats; note failed custom txs have mint=null there - use custom.mint_acct2 or the mint from other copies), tip_accounts.json, slot_leaders.json, sigs_window.json (transactionIndex per signature -> block position).
Deliver, all with evidence and reproducible numbers:
1. Intent reconstruction: group copies of the same trade properly (same mint + side + payload ignoring the per-copy ComputeBudget tail and tip destination; for sells use custom.mint_acct2), then: copies per intent by route (direct-nonce, direct-lighthouse, 0x0e, 0x1c, sells), how many land on-chain, which relay's copy won (tip destination of the successful copy) -> relay win-rate table (wins / copies sent per relay), and the per-slot retry behaviour (does the bot re-send the same intent in the next slot with a new deadline? how many slots until it gives up? give-up rule).
2. Tip schedule: exact tip amounts per relay/route/side (node1 x4 accounts, Helius Sender accounts, Nozomi TEMPa/noz*, Jito 8 accounts, LandXXx, J4cL8c22, b1oom*/B1ooM*, ste11*, astra*/Astr*, BNA*, DiTm*, Sp1x, Gq21dP), when 1.1M vs 1.0M vs 0.1M vs 11M lamports are used, and whether tips scale with anything (buy size, curve state, competition, time). Jito tips: 110k default but up to 2.3 SOL - when are big Jito tips used?
3. Priority fee model for DIRECT buys (buy_exact_sol_in / buy_exact_quote_in): derive the formula. Test dependence on: buy size (spendable_sol_in), pre-entry curve state (real_sol_reserves - sol_amount from the TradeEvent of the successful copy), whether the target was the first buyer (pre-entry real sol == 0), the attempt index (re-sends of the same mint), route (nonce vs lighthouse), block position (transactionIndex), hour of day, and the intent's slot. Report p50/p75/p90/p99 and the max, in lamports, for OK vs FAIL copies. Check whether fee = cu_price * cu_limit exactly and whether the bot picks cu_price so that (fee) hits round SOL targets. Identify the empty 'bundle mode' txs (shape CB|CB, 304 CU, giant priority fee, landing at tx index +1 right after a tip-less trade): when is bundle mode used vs relay tips, how is the fee chosen (vs buy size / curve state), total spent, and which leaders (slot_leaders.json bundle_mode) - hypothesize which block-engine/validator client accepts fee-paid bundles. Compute total 48h spend: base fees, priority fees, tips, rent (seeded accounts: created vs closed), and the share lost to failed copies.
4. Compute budget rule: per template the CU limit (e.g. 97290, 89790, 100990, 94490, 160000, 100000, 138500, 304) vs consumed CU: is the limit derived from a simulation (limit/consumed ratio ~1.3? fixed?), does it change over time, and what fraction of failures are CU-exhaustion. Report the exact limits per template.
5. Dedup & ordering primitives: nonce accounts (4) - assignment policy (round-robin? per relay group? concurrency limit), whether sells use nonces and when; Lighthouse deadline offset relative to the first landing slot and to the 0x0e/0x1c deadline fields (decision slot + N); the ComputeBudget tail bytes (5 or 7 bytes: u32 + u8 [+u16]?) - decode them as (intent id, copy index) and prove it (same intent -> same u32, different copy index; count copies per intent from the tag); seed generation (random 12-hex per intent; same across copies).
6. Relay identification: use tip_accounts.json (owners, payers, sweeps) and slot_leaders.json to say what each relay is (known: Helius Sender, Jito, Nozomi/Temporal, Astralane 'astra*', bloXroute; unknown: node1*, LandXXx, J4cL8c22, ste11*, b1oom*, BNA*, DiTm*, Sp1x) and how important each is (landed share). Also identify the treasury/sweep destinations (9BhkaAyb..., GBXnrHXZ..., 3UEJbm...) and the funding pattern.
Return the fee model as formulas/tables in data (blueprint-ready).` },
  { key: 'entries', effort: 'xhigh', prompt: `${COMMON}

DIMENSION: entry logic - what the target buys, when, how much, through which route.
Inputs: positions.json, positions_analysis.json (positions[] rows: entry curve state, buy size, route, fees), norm_slim.jsonl (all buy attempts incl. failed: direct{spendable_sol_in,min_tokens_out}, custom data, err, trade_event, slot), token_ctx/<mint>.json files (being fetched in the background; each has create_slot, and the global txs in [entry-3, exit+2] with TradeEvents; use whatever exists when you run and say how many you used).
Deliver with evidence:
1. Strategy buckets: for each position classify SLOT0_CREATION_SNIPE (target's buy in the same slot as the token's create, or as first buyer; use token_ctx create_slot when available, else pre-entry real_sol_reserves == 0 as proxy) vs VOLUME_IMPULSE_CUT_IN (existing curve), plus AMM entries and USDC-quoted entries. Counts, PnL and win-rate per bucket (from positions_analysis rows).
2. Buy size rule: the discrete set of sizes (0.1, 1.2, 1.8, 2.0, 2.5, 3.0, 3.5, 4.0, 4.2, 6.0 SOL ...) and what determines the size: pre-entry real SOL in the curve, virtual reserves / price, bucket, hour, recent PnL streak, wallet balance. Fit simple rules (e.g. size = f(real_sol_reserves_before)) and report the fit quality / exceptions.
3. Route choice: when direct buy_exact_sol_in (nonce vs lighthouse variants) vs 0x0e (routed, exact-in computed on-chain) vs 0x1c/0x22 (routed with more fields, mostly failing with 'too fast') vs AMM buy_exact_quote_in vs buy_exact_quote_in_v2 (USDC). Correlate with bucket, curve state, token program (Token vs Token-2022 / seeded space 182 vs 165), time.
4. Slippage policy: min_tokens_out relative to the expected tokens (compute expected from the curve state at the time of the successful copy; for failed copies the pump log 'Left/Right' gives actual vs min) -> tolerance in % per route; how often buys fail with 6042 (front-run) and what the bot does next (retry with same size? next slot? give up?).
5. Pre-entry trigger (as far as the data allows now): for positions with token_ctx available, list the trades in the 2 slots before the entry (count, SOL volume, unique signers, largest single buy, whether a dev/creator buy happened, curve real SOL) and derive the apparent trigger thresholds (min pre-entry volume, min largest buy, max curve SOL); for slot-0 snipes, the position of the target's tx relative to the create tx in the same block (transactionIndex difference) and how many other snipers landed in between.
6. Re-entries: positions with >1 buy - why (add-on after a dip? after a partial sell?).
7. Throughput: positions per hour over the 48h, and hours with no activity.
Return rules as formulas/tables in data (blueprint-ready) and flag which need the full token_ctx to be confirmed.` },
  { key: 'exits', effort: 'xhigh', prompt: `${COMMON}

DIMENSION: exit engine - chunking, triggers, stop-loss, timeouts.
Inputs: positions_analysis.json (positions[]: chunk_fracs = fraction of the then-remaining balance sold per chunk, keep_fields = the u64 tokens-to-keep field per sell, sell_slots_rel, hold_slots, pnl, entry curve state), positions.json (each sell: event TradeEvent with sol_amount/token_amount/virtual reserves after the sell, slot, opcode, shape (CloseAccount appended or not), nonce, tips, fee), norm_slim.jsonl (failed sell attempts: err 170 / panic, custom_logs, slots -> how many copies/retries per sell), token_ctx/<mint>.json (global trades between entry and exit, when available - use what exists and report coverage).
Deliver with evidence:
1. Chunk ladders expressed as fractions of the ORIGINAL position (convert chunk_fracs), the finite set of ladders used (e.g. 30/17/17/17/17/2, 35/65, 40/60, 35/60/5, 40/30/30, 35/30/30/5, 40/20/20/20, 20x5, 17x5+15, 100), their frequencies, and what selects the ladder: buy size, entry route/bucket, pre-entry curve SOL, entry price, hour. Is the ladder fixed at entry or adapted?
2. Chunk timing: slots between entry and chunk 1, between chunks; are chunks sent in consecutive slots regardless of price (time-based) or price-triggered? Use the TradeEvent reserves at each sell to compute the price ratio (sell price / entry price) and the SOL received; find take-profit multiples per chunk (e.g. chunk k sells when price >= X * entry) and whether the keep_field targets correspond to fixed SOL-out amounts (e.g. recover the principal first).
3. Stop-loss / dump: the 590 single full sells ([1.0]) that lose money - what triggers them: hold time (fixed timeout in slots?), price drop %, curve stagnation (no buys for N slots), sell pressure (global sells since entry; needs token_ctx), or migration. Give the threshold(s).
4. Emergency exits: same-slot exits (5), exits within 1-3 slots; what preceded them.
5. Timeout: maximum hold before forced exit; distribution of hold time for winners vs losers.
6. Close-account policy: when the top-level CloseAccount is appended (last chunk only? when the keep field is 0?) and the Token vs Token-2022 program choice (IncorrectProgramId failures on standalone closes).
7. Sell tx mechanics: copies per sell (170 / panic errors), relays used for sells (node1 + jito), nonce usage on sells (when), priority fee on sells, the 'bundle mode' on sells.
8. Using token_ctx where available: compute for each covered position the running buy/sell volume ratio R(t) between entry and each chunk, cumulative global sell volume before each chunk, and curve completion %, and test whether chunk exits align with sell-pressure thresholds or completion milestones (report correlations and thresholds).
Return exit rules as formulas/tables in data (blueprint-ready) and flag which need full token_ctx.` },
]

phase('Analyze')
const results = await pipeline(
  DIMS,
  d => agent(d.prompt, { label: `analyze:${d.key}`, phase: 'Analyze', schema: RESULT_SCHEMA, effort: d.effort }),
  (res, d) => {
    if (!res) return null
    const claims = JSON.stringify(res.findings, null, 1)
    const lenses = [
      { lens: 'recount', prompt: `${COMMON}

You are an adversarial verifier (RECOUNT lens). Dimension: ${d.key}. Another agent produced these findings:
${claims}

Its data object: ${JSON.stringify(res.data).slice(0, 12000)}
Its helper files are under ${SCRATCH}/agent_out/${d.key}/ (may be absent). Independently RECOMPUTE from the primary files (norm_slim.jsonl, positions.json, positions_analysis.json, re_samples.json, asm, token_ctx) the key numbers behind each finding (at least the top 10 by importance). Refute any finding whose numbers you cannot reproduce within reasonable tolerance or whose evidence is missing; default to refuted=true if uncertain. Provide corrected claims where you can.` },
      { lens: 'logic', prompt: `${COMMON}

You are an adversarial verifier (ALTERNATIVE-EXPLANATION lens). Dimension: ${d.key}. Another agent produced these findings:
${claims}

For each finding, look for an alternative explanation that fits the same data (e.g. a field interpreted as a deadline could be a decision slot; a 'trigger' could be an artifact of the sampling; a 'rule' could be coincidence with small n). Test at least 3 alternative explanations against the data files with actual computations (not just reasoning). Refute findings whose alternative fits equally well or better; mark as unverifiable those that cannot be tested with the available data. Add any additional findings you discover.` },
    ]
    return parallel(lenses.map(l => () => agent(l.prompt, { label: `verify:${d.key}:${l.lens}`, phase: 'Verify', schema: VERDICT_SCHEMA, effort: 'high' })))
      .then(vs => ({ key: d.key, result: res, verdicts: vs.filter(Boolean) }))
  }
)

const done = results.filter(Boolean)
log(`analysis+verify complete for ${done.length}/${DIMS.length} dimensions`)

phase('Critic')
const critic = await agent(`${COMMON}

You are the completeness critic. Here are the results and verdicts of five analysis dimensions (router_re, copytraders, fees_relays, entries, exits) for the target wallet reverse-engineering mission described in /home/mdghlas/hft_system_decoded/CLAUDE.md (read it). Results:
${JSON.stringify(done.map(r => ({ key: r.key, summary: r.result.summary, findings: r.result.findings, verdicts: r.verdicts })), null, 1).slice(0, 180000)}

Tasks: (1) list every question in CLAUDE.md that is NOT yet answered with evidence (be specific: which numbers/rules are missing), (2) list contradictions between dimensions or between a finding and its verdicts, (3) list the top 12 concrete follow-up computations (with the exact files/fields to use) that would close the gaps once token_ctx/ is fully fetched, (4) point out any claim that looks like over-fitting or that a copycat builder must not rely on. Do NOT re-run big analyses; you may do small spot checks.`, { label: 'critic', phase: 'Critic', schema: { type: 'object', properties: { unanswered: { type: 'array', items: { type: 'string' } }, contradictions: { type: 'array', items: { type: 'string' } }, followups: { type: 'array', items: { type: 'string' } }, overfitting_risks: { type: 'array', items: { type: 'string' } } }, required: ['unanswered', 'contradictions', 'followups', 'overfitting_risks'] }, effort: 'high' })

return { dimensions: done, critic }