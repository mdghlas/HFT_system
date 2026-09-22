# Dataset for the target-wallet reverse engineering (scratchpad)

All paths are under `/tmp/claude-1000/-home-mdghlas-hft-system-decoded/0e27853c-b56a-47cc-b01e-882ea4088b9d/scratchpad/`.
Python: use `./venv/bin/python` (has base58, solders, construct, requests). `decode.py` is the decoder library
(import it from this dir: `sys.path.insert(0, '<scratchpad>')`). Helius RPC key is in `.helius_key`
(`https://mainnet.helius-rpc.com/?api-key=<key>`). Be gentle with RPC (429s appear above ~40 req/s).

TARGET wallet: `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`
Window: 2026-09-01 00:00:00 UTC .. 2026-09-02 23:59:59 UTC = unix 1788220800..1788393600 = slots 443282098..443828401.

## Programs
- `3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA` = the target's custom router ("CUSTOM"). pinocchio-style no_std program
  (exports: entrypoint, custom_panic; syscalls sol_log_, sol_invoke_signed_c, sol_get_clock_sysvar, sol_memcpy_, sol_memset_, abort).
  Binary: `custom_program.so`; disassembly (llvm-objdump, SBF): `custom_program.asm` (30k lines). Strings in .rodata:
  `src/lib.rs`, `src/logger.rs`, `too fast`(0x3dc24), `a: -`(0x3dc2c), `token not initialized`(0x3dc30), `unknown action`(0x3dc45), `** PANICKED **`.
  Upgrade authority FiRQmgoTPT4Zct1WRNjKfBW2xW4DCzswT1XnLcsPXC2W, programData 7vCCtuX6XDXPFpn8CqYWZNDJJBPfdPq8TKEKHJ3DXaXZ.
- `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` = second deployment of the same codebase (same strings/exports), used for opcode 0x1f (USDC sells, 111 txs).
  Binary `prog_GsaJ3CwK....so`. Authority 3v9wF6tfdJLnuu5mnQr4LPb3rvyv676f8z4q2ftS6BJ8, deployed slot 438824546.
- `F7hMV94qDyUXuv5HirXYJhU59AjuPfJMFaZFbwzLD62r` = a DIFFERENT wallet's engine (fee payer 3ct4z3q2XHEGTb4Noe3Wh5iySA8e5UZawUXkWAnkfh5J, 7149 txs, 27 ok).
  It references the target's token accounts => a copy-trader of the target. Binary `prog_F7hMV94q....so` (solana_program style; guard logs `G:xx`).
- `L2TExMFKdjpN9kozasaurPirfHy9P8sbXoAN1qA3S95` = Lighthouse assertion program. Used by the target as ix0 in 2477 direct buys:
  data `0f | log_level=00 | SysvarClockAssertion::Slot=00 | u64 value | IntegerOperator=05 (LessThanOrEqual)` => assert clock.slot <= deadline.
- Pump programs: `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` (bonding curve), `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` (PumpSwap AMM), `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` (fees).
  IDLs: `/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl`, `.../pumpfunammprogram_idl`, `.../pumfunfees_idl`.
- Other fee payers referencing the target: FtHGnZUudsah5N4DwNztuwBSTgTN9RXeFXFTe7LB1xYk (51), DEV1sHFpZuSiXwGSkqSsUGqjqd9jhz6zoqdsqp15UpcA (6): copy-traders
  (they put the target's pubkey + a `jitodont...` account as no-op accounts of a ComputeBudget ix).

## Files
- `sigs_window.json`: all 45,631 signatures of the target in the window (`sigs[]` with signature, slot, err, blockTime, transactionIndex).
- `txs_window.jsonl`: raw getTransaction(json, v0) result per line for all 45,631 (300 MB+). Contains logs, inner instructions, balances.
- `norm.jsonl` (300 MB): one decoded record per tx (see `normalize.py` / `decode.py`). Fields: sig, slot, blockTime, err, fee, cu, fee_payer, n_signers,
  top[] (decoded top-level ixs: program, data_hex, kind/ix, accounts for CUSTOM/PUMP/AMM, units/micro_lamports, lamports, seed...),
  inner{ix_index: [...]}, pre_tok/post_tok, pre_sol/post_sol, shape (e.g. `SYS:AdvanceNonceAccount|CB|CB|SYS:CreateAccountWithSeed|TOK:InitializeAccount3|PUMP:buy_exact_sol_in|SYS:Transfer`),
  cu_limit, cu_price, cb_tail_hex (extra bytes appended to the ComputeBudget ix = per-copy tag), nonce (nonce account used), tips[] (SOL transfers from target),
  seeded{new, seed, lamports, space, owner}, custom{opcode, data_hex, data_len, accounts}, direct{...pump args}, inner_trades[], trade_event (pump TradeEvent decoded),
  amm_event, side (BUY/SELL), venue (PUMP/AMM), mint, bonding_curve, pool, quote_mint, route (DIRECT/CUSTOM), pump_ix, custom_logs (Program log lines), tok_delta, sol_delta.
  NOTE: `mint` is derived from the CPI/direct pump ix accounts; for FAILED custom txs that abort before the CPI, mint is null (use custom.accounts[2] for opcodes 7/9/0x1f;
  see re_samples.json for the account layout of other opcodes).
- `norm_slim.jsonl` (61 MB): same minus account lists / logs (fields listed in the extraction script). Use this for statistics.
- `positions.json`: per mint -> buys[], sells[] (successful, target-paid), failed attempt counts, bonding_curve, pool, quote_mint.
  Each trade: sig, slot, route, pump_ix, opcode, data_hex, direct_args, inner_args, event (TradeEvent/AMM event), tok_delta, sol_delta (wallet lamport delta incl. fees/tips/rent),
  fee, cu, cu_limit, cu_price, tips, nonce, lighthouse (deadline slot), seeded, shape.
- `positions_analysis.json`: {summary, positions[]}: per position PnL (wallet & gross), hold slots, chunk_fracs (fraction of the then-remaining balance sold per chunk), keep_fields
  (the u64 in sell opcodes = tokens to KEEP after the sell; 0 = sell everything), entry curve state, fees, etc.
- `fees.json`: multicast/relay/tip/priority-fee/CU/deadline/nonce statistics (see analyze_fees.py).
- `re_samples.json`: up to 3 full decoded records per (opcode, ok?, error) for the custom program incl. full account lists, inner CPIs, events, logs.
- `f7_gsaj3_samples.json`: raw-decoded samples (with `raw_instructions` account lists and `inner_raw`) for the F7hM copy-trader program and the GsaJ3 program.
- `misc_samples.json`: 27 F7hM successes, GsaJ3 samples, 'CB|CB' empty-transaction samples.
- `tip_accounts.json`: for each tip destination: owner, balance, payers, sweeps (who withdraws), oldest sig seen.
- `slot_leaders.json` (when ready): slot leader distribution for slots where each relay landed the target's txs, incl. "bundle_mode" slots.
- `token_ctx/<mint>.json` (being fetched): all global txs on the token in [entry-3, exit+2] slots, compact-decoded: sig, slot, txi (tx index in block), bt, err, fee, cu,
  signer, cu_limit, cu_price, tips[], top_progs[], trades[] (pump/amm ixs with args), events[] (TradeEvents: sol_amount, token_amount, is_buy, user, virtual/real reserves), create flag.

## Established facts (verified on data)
- Direct buy tx template: [AdvanceNonce | CB SetComputeUnitLimit | CB SetComputeUnitPrice | CreateAccountWithSeed(base=target, 12-hex-char random seed, space 182 for Token-2022 mints / 165 for legacy, owner = token program) | InitializeAccount3 | pump.buy_exact_sol_in | System Transfer tip].
  Variant without nonce uses Lighthouse `assert slot <= deadline` as ix0 (deadline = landing+7/8). Copies of the same intent share the same nonce and same seed.
- Routed buy (opcode 0x0e, 25 bytes): `0e | u64 deadline_slot (landing+0/1) | u64 sol_in_lamports | u64 min_tokens_out`. Program computes the token amount from live curve reserves
  and CPIs pump.buy(amount, max_sol_cost = sol_in*1.02). Tx template: [AdvanceNonce | CB limit 100990 | CreateAccountWithSeed | CUSTOM 0x0e | tip]; InitializeAccount3 happens inside the program.
- Routed buy opcode 0x1c (35 bytes): `1c | u64 deadline (landing+7/8) | u64 sol_in | u64 | u64 | u8` ; opcode 0x22 (42 bytes) similar with more fields. These mostly FAIL:
  Custom(481)="too fast" (bonding curve account not yet owned by pump = buy landed before the create), Custom(0) at CreateAccountWithSeed = duplicate copy, 2801/3201/102/101 = other guards.
- Sell opcode 0x07 (17 bytes): `07 | u64 tokens_to_keep (0 = sell all) | u64 min_sol_out (always 0)` -> CPI pump.sell(balance - keep, 0). 17 accounts (pump sell accounts + 3 extra).
  Sell opcode 0x09 (9 bytes): `09 | u64 tokens_to_keep` -> AMM sell. Opcode 0x1f (17 bytes) via GsaJ3 program: USDC-quoted sell (sell_v2).
  Custom(170) = nothing to sell (balance 0, e.g. duplicate copy after the winner); `ProgramFailedToComplete` = panic when the token account was already closed by the winning copy.
- Tx fee: sells and routed buys pay NO priority fee (fee 5000); direct buys pay large priority fees (p50 0.0117 SOL, p90 0.105 SOL, max 6.9 SOL). Tips: flat 0.001 SOL (sometimes 0.0011) per relay copy;
  Jito tip accounts get 0.00011 SOL. "Bundle mode": a trade tx with no tip immediately followed (tx index +1) by an empty tx [CB price, CB limit 304] whose priority fee is 0.02-9.4 SOL (363 cases).
- Copies: all copies of an intent share one durable nonce (4 main nonce accounts) so losers are rejected before execution (free); non-nonce copies are deduped by CreateAccountWithSeed (buys) or by the program's balance check (sells).
