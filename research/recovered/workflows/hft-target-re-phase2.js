export const meta = {
  name: 'hft-target-re-phase2',
  description: 'Phase 2: entry triggers, exit engine and competitor fee benchmarks from the full per-token global replay (token_ctx + ctx_features.json), with adversarial verification',
  phases: [
    { title: 'Analyze', detail: 'entry triggers, exit dynamics, fee benchmark, PnL buckets' },
    { title: 'Verify', detail: 'two refuters per dimension' },
    { title: 'Critic', detail: 'completeness critic' },
  ],
}

const SCRATCH = '/tmp/claude-1000/-home-mdghlas-hft-system-decoded/0e27853c-b56a-47cc-b01e-882ea4088b9d/scratchpad'
const COMMON = `You are a Solana HFT reverse-engineering specialist working on a real dataset. Read ${SCRATCH}/DATA_README.md first (fully), then ${SCRATCH}/PHASE1_FINDINGS.md (verified conclusions from phase 1 - do not re-derive them, build on them). Use ${SCRATCH}/venv/bin/python. Machine has ~3 GB RAM: stream large files (norm.jsonl, txs_window.jsonl); token_ctx/<mint>.json files are small individually (load one at a time). The main inputs for this phase are ${SCRATCH}/ctx_features.json ({covered, rows[]}: one row per position with creation/slot-0 status, pre-entry sweep features, competitor fee percentiles in the entry slot, and per-chunk hold-window features incl. R_hold, price ratios, completion %, sell pressure; see ${SCRATCH}/analyze_ctx.py for exact definitions) and the raw token_ctx/<mint>.json replays (every global tx on the token in [entry-3, exit+2] slots with tx index, TradeEvents with virtual/real reserves, cu_price, tips, signer). Restrict to the target wallet 2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG. RPC (key in .helius_key) allowed but rare (<100 calls). Every claim must carry evidence (counts, percentiles, fit quality, example mints/signatures). Distinguish proven vs inferred. Write helper scripts/intermediate JSON to ${SCRATCH}/agent_out/<dimension>/. Final output = StructuredOutput; numbers in 'data' must be reproducible; make 'data' blueprint-ready (thresholds, formulas, tables).`

const RESULT_SCHEMA = {
  type: 'object',
  properties: {
    summary: { type: 'string' },
    findings: { type: 'array', items: { type: 'object', properties: { id: { type: 'string' }, claim: { type: 'string' }, evidence: { type: 'string' }, confidence: { type: 'string', enum: ['proven', 'strong', 'plausible', 'speculative'] } }, required: ['id', 'claim', 'evidence', 'confidence'] } },
    data: { type: 'object' },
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
  { key: 'entry_triggers', effort: 'xhigh', prompt: `${COMMON}

DIMENSION: entry triggers and sizing from the global replay.
1. Buckets: SLOT_0_CREATION_SNIPE = entry in the same slot as the create tx (row.slot0); CUT_IN = later. Give counts, PnL (wallet), win rate, median hold per bucket, and for slot-0: the distribution of tx-index distance after the create (row.txi_after_create) and how many competitor txs on the token landed between the create and the target (comp_ok_before_target), the dev buy size (pre_dev_buy_sol) and pre-entry SOL from others.
2. Trigger thresholds: for each bucket derive the apparent conditions on the pre-entry sweep (previous slot + same slot before the target): pre_buy_sol, pre_largest_buy, pre_unique_buyers (test the '1-2 key buyers' hypothesis), pre_dev_buy_sol, pre_rsol_before_entry (curve real SOL before entry), n_events_before_entry. Fit decision rules (minimums/maximums) that separate entries from... note we only observe entries, so instead characterize the distributions (p05/p10/p50/p90/p95) and find hard floors/ceilings (e.g. min largest buy, max curve SOL) and the fraction of entries satisfying candidate rules. Compare with the CLAUDE.md hypotheses (<=0.05 SOL pre-entry for slot-0; >=1.0 SOL within 400ms for cut-ins) and state clearly whether they hold.
3. Cross-slot windowing: how much of the pre-entry volume sits in slot N-1 vs slot N; latency estimate = target's tx index minus the trigger trade's tx index / slot distance; does the target land in the same slot as the trigger (requires pre-execution data: shreds/preconfirmations) or the next slot (processed stream suffices)? Quantify.
4. Size rule: buy size (entry_sol) vs pre_rsol_before_entry, pre_buy_sol, pre_dev_buy_sol, bucket, virtual price - fit a rule (e.g. size tiers by curve SOL) and report exceptions; also min_tokens_out slippage tolerance per bucket (from positions.json direct_args / custom data vs the executed token amount).
5. Route selection vs bucket (direct nonce / direct lighthouse / 0x0e / 0x1c / AMM / USDC) and how it correlates with the trigger type.
6. Tokens skipped: using token_ctx you only see traded tokens; but within a token, check whether the target ever enters late after a big buy it did NOT react to (i.e. what it did not chase) - e.g. positions with slots_after_create > 0: what was the trigger trade (largest buy in the 400ms window) and its size.
Return the entry model in data: {buckets, thresholds, size_tiers, slippage, latency}.` },
  { key: 'exit_dynamics', effort: 'xhigh', prompt: `${COMMON}

DIMENSION: exit engine from the global replay (rows[].chunks[] and token_ctx).
1. For each chunk k: distributions of slot_rel, price_ratio_before_chunk / at_chunk, max_price_ratio_so_far, R_hold, cum_sell_sol, seg_sell_sol, largest_seg_sell, slots_since_last_global_buy, completion_pct, seg_unique_sellers - split by ladder type (from phase 1: e.g. 100 / 35-65 / 40-60 / 30-17x4-2 ...), by bucket (slot0 vs cut-in) and by winner vs loser.
2. Test the trigger hypotheses quantitatively: (a) sell-pressure trigger: chunk fires when seg_sell_sol or largest_seg_sell exceeds a SOL threshold (find the threshold that maximizes separation between chunk-preceding segments and non-chunk segments of the same length); (b) completion-milestone trigger: chunk fires at curve completion % / real SOL milestones; (c) take-profit: chunk fires at price_ratio >= X (per k); (d) time-based: chunk fires N slots after entry / after the previous chunk regardless of flow; (e) stagnation: no global buy for N slots; (f) R_hold decay: chunk fires when R_hold(t) drops below a level. For each hypothesis report the fraction of chunks consistent with it and the best threshold(s). Build the decision rule that explains the most chunks (a small decision tree is fine) and report its accuracy.
3. Stop-loss / full dump ([1.0] ladders): what precedes them (price ratio, drawdown from max, sell pressure, slots since entry, stagnation). Threshold(s).
4. Timeout: max hold before forced exit; is there a hard slot cap.
5. Latency: for chunks that follow a large global sell, the slot distance and tx-index distance between that sell and the target's chunk (same slot => the bot reacts to pre-execution data; next slot => processed/account stream). Quantify the distribution; this decides which stream the copycat needs.
6. After-exit: how often price continued up after the last chunk (money left on table) and how often the target sold right before a dump (quality of exits) - simple stats.
7. Chunk sizing: do keep_fields (tokens to keep) correspond to fixed fractions of the original, to fixed SOL-out targets (e.g. recover principal), or to remaining-balance fractions; confirm with sol_out per chunk vs entry cost.
Return the exit model in data: {ladders, triggers (with thresholds and accuracy), stop_loss, timeout, latency}.` },
  { key: 'fee_benchmark', effort: 'high', prompt: `${COMMON}

DIMENSION: competitor fee benchmarking and dynamic-fee tests (Step 3 of CLAUDE.md).
1. For each entry: competitor priority-fee percentiles in the entry slot on the same token (row.comp_prio_p50/p75/p90/p99, comp_tip_*), the target's priority fee (entry_fee - 5000) and tip (entry_tips). Compute the Tip Multiplier = target tip / competitor p90 tip and the Priority Multiplier = target prio fee / competitor p90 prio fee; distributions overall, per bucket (slot0 vs cut-in), per route, per buy size; also for the empty 'bundle mode' fee txs (find them in norm_slim.jsonl: shape CB|CB in the same slot as a tip-less buy) treat the empty tx's fee as the effective tip.
2. Dynamic scaling tests: does the target's priority fee / tip / bundle fee scale with (a) the pre-entry spike size (pre_buy_sol, pre_largest_buy, pre_dev_buy_sol), (b) the number of competitors in the slot (comp_n_same_slot, comp_ok_before_target), (c) competitor fee level (comp_prio_p90), (d) bucket, (e) buy size, (f) time of day / global congestion (use the fee level of all txs in the token_ctx slot as a congestion proxy)? Report correlations / rank correlations and simple fits; say which variables actually matter and which do not.
3. Fee efficiency score: fraction of entries that landed in the same slot as the trigger/create ('won same-slot inclusion'), fraction where the target paid > 3x the competitor p90 (overpaid), fraction where a cheaper competitor landed ahead of it in the same block, and the total SOL spent on priority fees + tips + bundle fees for winners vs losers vs failed copies (from norm_slim). Provide the score definition and value.
4. Per-relay effectiveness with context: for entries won by each relay (tip destination of the landed copy), the competitor level faced.
Return in data: {multipliers, scaling_tests, efficiency_score, per_relay}.` },
  { key: 'pnl_buckets', effort: 'high', prompt: `${COMMON}

DIMENSION: PnL accounting for the report (Step 'Deliverables').
Using positions_analysis.json (wallet-delta PnL per position: sol_out_wallet - sol_in_wallet, which includes fees/tips/rent), ctx_features.json (bucket = slot0 vs cut-in, hold), norm_slim.jsonl (all costs: base fees, priority fees, tips, rent of seeded accounts created vs closed, failed-copy costs, treasury sweeps to 9BhkaAyb.../GBXnrHXZ.../3UEJbm...), compute for the 48h window: total trades (buys/sells landed, attempts), win rate (positions with wallet PnL > 0), total wallet PnL, gross PnL, total costs by category, PnL split SLOT_0_CREATION_SNIPES vs VOLUME_IMPULSE_CUT_INS (and AMM/USDC), PnL by hour, drawdown / worst positions, best positions, PnL by buy size, by ladder, by route. Cross-check the total wallet delta against the wallet's SOL balance change over the window (first pre-balance vs last post-balance from norm.jsonl streaming - account for the sweeps to treasury addresses). Report everything in SOL with lamport precision available in data.` },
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

You are an adversarial verifier (RECOUNT lens). Dimension: ${d.key}. Findings to check:
${claims}
Data object: ${JSON.stringify(res.data).slice(0, 12000)}
Helper files may be under ${SCRATCH}/agent_out/${d.key}/. Independently recompute the key numbers behind the top 10 findings from ctx_features.json / token_ctx / positions_analysis.json / norm_slim.jsonl. Refute what you cannot reproduce; default refuted=true if uncertain; give corrected claims.` },
      { lens: 'logic', prompt: `${COMMON}

You are an adversarial verifier (ALTERNATIVE-EXPLANATION lens). Dimension: ${d.key}. Findings to check:
${claims}
For each finding look for an alternative explanation fitting the same data (time-based vs price-based triggers, survivorship, small n, definitional artifacts such as 'same slot' due to block position). Test at least 3 alternatives with real computations on the files. Refute findings where the alternative fits equally well or better; mark unverifiable where untestable; add findings you discover.` },
    ]
    return parallel(lenses.map(l => () => agent(l.prompt, { label: `verify:${d.key}:${l.lens}`, phase: 'Verify', schema: VERDICT_SCHEMA, effort: 'high' })))
      .then(vs => ({ key: d.key, result: res, verdicts: vs.filter(Boolean) }))
  }
)
const done = results.filter(Boolean)
log(`phase2 analysis+verify complete for ${done.length}/${DIMS.length}`)

phase('Critic')
const critic = await agent(`${COMMON}

You are the completeness critic for phase 2. Mission spec: /home/mdghlas/hft_system_decoded/CLAUDE.md (read it). Results:
${JSON.stringify(done.map(r => ({ key: r.key, summary: r.result.summary, findings: r.result.findings, verdicts: r.verdicts })), null, 1).slice(0, 180000)}
List: (1) mission questions still unanswered with evidence, (2) contradictions between dimensions/verdicts, (3) claims a copycat builder must not rely on (overfit / small n / survivorship), (4) the minimal set of constants a Rust engine needs that are still missing. Small spot checks only.`, { label: 'critic', phase: 'Critic', schema: { type: 'object', properties: { unanswered: { type: 'array', items: { type: 'string' } }, contradictions: { type: 'array', items: { type: 'string' } }, overfitting_risks: { type: 'array', items: { type: 'string' } }, missing_constants: { type: 'array', items: { type: 'string' } } }, required: ['unanswered', 'contradictions', 'overfitting_risks', 'missing_constants'] }, effort: 'high' })

return { dimensions: done, critic }
