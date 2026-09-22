# agent-a4702eace378918ac

## Task prompt (first 1500 chars)

You are a Solana HFT reverse-engineering specialist working on a real dataset. Work ONLY from the files described in /tmp/claude-1000/-home-mdghlas-hft-system-decoded/0e27853c-b56a-47cc-b01e-882ea4088b9d/scratchpad/DATA_README.md (read it first, fully). Use /tmp/claude-1000/-home-mdghlas-hft-system-decoded/0e27853c-b56a-47cc-b01e-882ea4088b9d/scratchpad/venv/bin/python for analysis. Machine has only ~3 GB RAM: never load /tmp/claude-1000/-home-mdghlas-hft-system-decoded/0e27853c-b56a-47cc-b01e-882ea4088b9d/scratchpad/norm.jsonl or txs_window.jsonl fully into memory - stream them line by line, and prefer norm_slim.jsonl (61 MB, has fee_payer/top/custom/direct/trade_event/tips/etc). Restrict every statistic to fee_payer == 2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG unless the question is about the other wallets. RPC calls (key in .helius_key) are allowed but keep them rare (<200) and sequential; a background job is using the RPC. Every claim you return must carry evidence: counts, percentages, example signatures, asm line numbers or file paths. Distinguish clearly between what the data proves and what is inference. Write any helper scripts and intermediate JSON you produce into /tmp/claude-1000/-home-mdghlas-hft-system-decoded/0e27853c-b56a-47cc-b01e-882ea4088b9d/scratchpad/agent_out/<your-dimension>/ so later stages can re-check them. Your final output is a StructuredOutput: be exhaustive and precise; numbers in the 'data' object must be reproducible.

DIMENSION: entry logic

## Assistant prose before the agent died (rate limit)

