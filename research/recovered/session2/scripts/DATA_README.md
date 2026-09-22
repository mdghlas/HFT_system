# Dataset for the target-wallet reverse engineering (session scratchpad)

All paths are under `/tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad/` (call it SCRATCH).
Python: use `SCRATCH/venv/bin/python` (has base58, solders, construct, requests). `decode.py` is the decoder library
(import it from SCRATCH: `sys.path.insert(0, SCRATCH)`). Helius RPC key is in `SCRATCH/.helius_key`
(`https://mainnet.helius-rpc.com/?api-key=<key>`). Keep RPC use modest (a background fetch job is running); Helius `getTransactionsForAddress`
(slot-filtered, ascending, full txs, 1000/page) is the fastest way to get any address's txs.
Machine: 6 CPUs, 3.7 GB RAM. NEVER load norm.jsonl (307 MB) or txs_window.jsonl (262 MB) fully into memory: stream line by line.
norm_slim.jsonl (118 MB) can be streamed cheaply; keep only the fields you need if you accumulate.

TARGET wallet: `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`
Window: 2026-09-01 00:00:00 UTC .. 2026-09-02 23:59:59 UTC = unix 1788220800..1788393600 = slots 443282098..443828401.
Restrict statistics to fee_payer == TARGET unless the question is about the other wallets (3ct4z3q2..., FtHGnZ..., DEV1sH... are copy-traders).

## Programs
- `3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA` = the target's custom router ("CUSTOM"). pinocchio-style no_std program
  (exports: entrypoint, custom_panic; syscalls sol_log_, sol_invoke_signed_c, sol_get_clock_sysvar, sol_memcpy_, sol_memset_, abort).
  Binary: `prog_3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA.so`; SBF disassembly: `custom_program.asm` (30,644 lines; `<entrypoint>` at line 24979);
  .rodata hexdump: `custom_rodata.txt`. Strings: `src/lib.rs`, `src/logger.rs`, `too fast`, `a: -`, `token not initialized`, `unknown action`, `** PANICKED **`.
  Upgrade authority FiRQmgoTPT4Zct1WRNjKfBW2xW4DCzswT1XnLcsPXC2W, programData 7vCCtuX6XDXPFpn8CqYWZNDJJBPfdPq8TKEKHJ3DXaXZ, last deployed slot 438824649.
- `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` = second deployment of the same codebase ("GSAJ3"), used for opcode 0x1f (USDC-quoted sell_v2) and some 0x09.
  Binary `prog_GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU.so`, asm `prog_GsaJ3.asm`. Authority 3v9wF6tfdJLnuu5mnQr4LPb3rvyv676f8z4q2ftS6BJ8, deployed slot 438824546.
- `F7hMV94qDyUXuv5HirXYJhU59AjuPfJMFaZFbwzLD62r` = a DIFFERENT wallet's engine (fee payer 3ct4z3q2XHEGTb4Noe3Wh5iySA8e5UZawUXkWAnkfh5J, 7149 txs, 27 ok):
  a copy-trader of the target. Binary `prog_F7hMV94qDyUXuv5HirXYJhU59AjuPfJMFaZFbwzLD62r.so`, asm `prog_F7hM.asm`.
- `L2TExMFKdjpN9kozasaurPirfHy9P8sbXoAN1qA3S95` = Lighthouse assertion program ("LH" in shapes). Used by the target as ix0 in ~2,480 direct buys:
  data `0f | log_level=00 | SysvarClockAssertion::Slot=00 | u64 value | IntegerOperator=05 (LessThanOrEqual)` => assert clock.slot <= deadline.
- Pump programs: `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` (bonding curve, "PUMP"), `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` (PumpSwap AMM, "AMM"),
  `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` (fees). IDLs: `/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl`, `.../pumpfunammprogram_idl`, `.../pumfunfees_idl` (JSON).
- Other fee payers referencing the target: FtHGnZUudsah5N4DwNztuwBSTgTN9RXeFXFTe7LB1xYk (51), DEV1sHFpZuSiXwGSkqSsUGqjqd9jhz6zoqdsqp15UpcA (6): copy-traders.

## Files
- `txs_window.jsonl`: raw Helius getTransactionsForAddress(full) records for ALL 45,631 txs referencing the target in the window
  (getTransaction json/v0 format + `transactionIndex` = position in block). 38,128 are target-paid.
- `norm.jsonl` (307 MB): one decoded record per tx (see `normalize_all.py` / `decode.py`). Fields: sig, slot, txi (tx index in block), blockTime, err, fee, cu,
  fee_payer, n_signers, n_keys, has_alt, recent_blockhash, top[] (decoded top-level ixs with full account lists: program, data_hex, kind/ix, accounts, units/micro_lamports, lamports, seed...),
  inner{ix_index: [decoded inner ixs with stack height]}, pre_tok/post_tok, pre_sol/post_sol, shape, cu_limit, cu_price, cb_tail_hex, heap, nonce, tips[], seeded{new,seed,lamports,space,owner,base},
  custom{prog CUSTOM|GSAJ3, opcode, data_hex, data_len, accounts, index, mint_acct2}, direct{full pump/amm ix incl. accounts}, inner_trades[] (pump/amm CPIs under the custom ix, with accounts),
  trade_event (pump TradeEvent decoded), amm_event (AMM BuyEvent/SellEvent partial), side (BUY/SELL), venue (PUMP/AMM), mint, bonding_curve, pool, quote_mint, route (DIRECT/CUSTOM/NONE),
  pump_ix, lighthouse (deadline slot or null), close_account{account,index,token_prog}, custom_logs (Program log lines, 80 chars), custom_inner_token[], custom_inner_sys[], tok_delta{mint: delta}, sol_delta.
  NOTE: for FAILED custom txs that abort before the CPI, `mint` is null: use custom.mint_acct2 (= account #2 of the custom ix; valid for opcodes 7/9/0x1f; check re_samples.json for other opcodes).
  Shapes use tokens: CB, SYS:<kind>, TOK:<kind>, PUMP:<ix>, AMM:<ix>, CUSTOM:0x<op>, GSAJ3:<op>, LH, F7HM, ATA, OTHER.
- `norm_slim.jsonl` (118 MB): same minus account lists / logs / inner details. Has: top[] (program, kind/ix, data_len, lamports/units/micro_lamports, to/from, index, seed/space/owner, account),
  custom{opcode,data_hex,data_len,index,prog,n_accts,mint_acct2,acct0}, direct{ix,prog,args (spendable_sol_in, min_tokens_out, amount, max_sol_cost, ...),args_hex? no, n_accts},
  inner_trades[] (ix, prog, args, acct2), inner_kinds{ix_index: [(prog6, kind)]}, and all scalar fields above. USE THIS for statistics.
- `positions.json`: mint -> {buys[], sells[] (successful, target-paid, sorted by slot/txi), failed_buy_attempts, failed_sell_attempts, failed_*_errs, buy/sell_attempt_slots, bonding_curve, pool, quote_mint, venues}.
  Each trade: sig, slot, txi, route, pump_ix, opcode, data_hex, custom_prog, direct_args, inner_args, event (TradeEvent / AMM event), tok_delta, sol_delta (wallet lamport delta incl. fee/tips/rent),
  fee, cu, cu_limit, cu_price, tips, nonce, lighthouse, seeded, shape, cb_tail_hex, close_account, custom_inner_token, n_top.
- `positions_analysis.json`: {summary, positions[]}: per position PnL (wallet & gross), hold slots, chunk_fracs (fraction of the then-remaining balance sold per chunk),
  keep_fields (u64 in sell opcodes = tokens to KEEP after the sell; 0 = sell everything), entry curve state (entry_vsol, entry_rsol, pre_entry_real_sol), fees, etc.
- `fees.json`: first-pass multicast/relay/tip/priority-fee/CU/deadline/nonce statistics (analyze_fees2.py).
- `re_samples.json`: {counts, samples}: up to 3 FULL norm records per (prog|opcode|len|outcome|shape) for the custom programs (incl. account lists, inner CPIs, events, logs).
- `direct_samples.json`: same for the target's direct pump/AMM txs. `f7_gsaj3_samples.json`: other fee payers. `misc_samples.json`: CB|CB empty txs, treasury sweeps, OKX, standalone CloseAccount.
- `tip_accounts.json` (when identify_tip_accounts.py finishes): per tip destination: owner, balance, payers, sweeps, oldest sig. `tip_addrs.json`: the 60 destinations (>=3 uses).
- `slot_leaders.json` (when ready): {"start": 443282098, "leaders": [...]} leader pubkey per slot for the whole window (index = slot - start).
- `token_ctx/<mint>.json` (being fetched, ~2,200 files): the global replay for one position: every tx touching the mint in [entry-3, exit+12] slots (entry+400 if never exited),
  plus `first_tx`/`create_slot`/`create_txi` (the token's first-ever tx = creation). Each tx compact-decoded: sig, slot, txi, bt, err, fee, cu, signer, signers, cu_limit, cu_price,
  tips[] (transfers to known relay/tip prefixes), top_progs[], trades[] (pump/amm ixs at any depth with args hex + first 8 accounts + parent program), events[] (pump TradeEvents:
  mint, sol_amount, token_amount, is_buy, user, timestamp, virtual/real reserves, fee, creator_fee; AMM events raw), create flag. `n_sigs`, `capped` (>8 pages) per file.
- `ctx_features.json` (after token_ctx is complete; see analyze_ctx.py): per position: slot-0 status, pre-entry sweep features (prev slot + same slot before target's tx index),
  competitor fee percentiles in the entry slot, per-chunk hold-window features (R_hold, price ratios, completion %, sell pressure, stagnation).

## Established facts (verified on this dataset; see also /home/mdghlas/hft_system_decoded/recovered/scratchpad/PHASE1_FINDINGS.md for the previous session's verified findings)
- 2,200 positions (2,199 closed), wallet PnL +515.156 SOL, gross (event) PnL +1,144.37 SOL, win rate 47.3%, hold p10/p50/p90 = 5/16/74 slots.
- Direct buy tx template: [AdvanceNonce | CB SetComputeUnitLimit | CB SetComputeUnitPrice | CreateAccountWithSeed(base=target, 12-hex random seed, space 182 for Token-2022 mints / 165 for legacy, owner = token program) | InitializeAccount3 | pump.buy_exact_sol_in | System Transfer tip].
  Variant without nonce uses Lighthouse `assert slot <= deadline` as ix0. Copies of the same intent share the same nonce and same seed.
- Routed buy (opcode 0x0e, 25 bytes): `0e | u64 deadline_slot | u64 sol_in_lamports | u64 min_tokens_out`; program computes the token amount from live curve reserves and CPIs pump.buy; InitializeAccount3 happens inside the program.
  Opcode 0x1c (35 bytes) / 0x22 (42 bytes): mostly FAIL with Custom(481)="too fast" / Custom(0) at CreateAccountWithSeed (duplicate copy) / 2801 / 3201 / 102 / 101.
- Sell opcode 0x07 (17 bytes): `07 | u64 tokens_to_keep (0 = sell all) | u64 min_sol_out` -> CPI pump.sell(balance - keep, 0). 0x09 (9 bytes): AMM sell. 0x1f (17 bytes, GSAJ3): USDC-quoted sell_v2.
  Custom(170) = nothing to sell (balance 0: duplicate copy after the winner); `ProgramFailedToComplete` = panic when the token account was already closed by the winning copy.
- Sells and routed buys pay no priority fee (fee 5000); direct buys pay large priority fees. Tips ~0.001 SOL per relay copy; Jito tip accounts 0.00011 SOL default.
  "Bundle mode": a trade tx with no tip immediately followed (tx index +1) by an empty tx [CB price, CB limit 304] paying a large priority fee (363 cases).
- Copy-traders: 3ct4z3q2 (program F7hM), FtHGnZ, DEV1sH.
