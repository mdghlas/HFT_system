# Phase-1 findings (verified by the lead on the full dataset; agents' verified additions appended at the end)

Target wallet 2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG, window 2026-09-01..02 (slots 443282098..443828401).
Dataset: 45,631 signatures referencing the target; 38,128 are the target's own (fee payer); 7,149 are from copy-trader 3ct4z3q2... (program F7hM...),
51 from FtHGnZ..., 6 from DEV1sH... (both copy-traders tagging the target's pubkey in a ComputeBudget ix).

## Programs
- 3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA: the target's private pinocchio router (no_std; panics print 'src/lib.rs' + '** PANICKED **').
  Sibling deployment GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU (same strings), used for opcode 0x1f (USDC-quoted sell_v2), 111 txs.
- Lighthouse L2TExMFKdjpN9kozasaurPirfHy9P8sbXoAN1qA3S95 as ix0 of 2,477 direct buys: data 0f|00|00|u64 deadline|05 = AssertSysvarClock Slot <= deadline.
  PROVEN: the 8 copies that landed at deadline+1 failed at ix0 with Custom(6001) (Lighthouse AssertionFailed); all on-time copies passed ix0.

## Transaction templates (target-paid)
1. Direct bonding-curve buy (1,393 positions opened this way):
   [AdvanceNonceAccount | SetComputeUnitLimit | SetComputeUnitPrice | CreateAccountWithSeed(base=target, 12-hex random seed, space 182 (Token-2022 mint) or 165, owner=token program) | InitializeAccount3 | pump.buy_exact_sol_in(spendable_sol_in, min_tokens_out) | SystemTransfer tip]
   Variant B (no nonce): [Lighthouse assert slot<=deadline | CU limit | CU price | CreateAccountWithSeed | InitializeAccount3 | buy_exact_sol_in | tip]. Deadline = first landing slot + 7..8.
   Variant C ('bundle mode', 285 landed buys): trade tx WITHOUT tip and WITHOUT priority fee, immediately followed at block index +1 by an empty tx [SetComputeUnitPrice | SetComputeUnitLimit 304] paying 0.02..9.4 SOL priority fee (363 such empty txs, 71.1 SOL total in 48h).
2. Routed buy opcode 0x0e (717 positions): [AdvanceNonce | CU limit 100990 | CreateAccountWithSeed | CUSTOM 0x0e | tip]. Data 25 bytes: 0e | u64 deadline_slot (landing slot +0/+1) | u64 sol_in lamports | u64 min_tokens_out.
   The program reads the live curve reserves, computes the token amount for exactly sol_in and CPIs pump.buy(amount, max_sol_cost = sol_in * 1.02); InitializeAccount3 is done by the program (inner ix). TradeEvent.sol_amount == sol_in exactly.
3. Routed buys 0x1c (35 bytes: 1c | u64 deadline (landing+7/8) | u64 sol_in | u64 | u64 | u8) and 0x22 (42 bytes): 17 and 0 successes; failures = Custom(481) 'too fast' (the bonding-curve account is not yet owned by pump => buy landed before the create), Custom(0) at CreateAccountWithSeed (duplicate copy), 2801/3201/102/101 (program guards).
4. Sells (100% via the router): [CU limit 160000 (or 100000) | CUSTOM 0x07 (curve) or 0x09 (AMM) | optional Token CloseAccount | tip]. Some sells add AdvanceNonce first (997) or use bundle mode (70).
   0x07 data 17 bytes: 07 | u64 tokens_to_KEEP (0 = sell everything) | u64 min_sol_out (always 0). The program sells balance - keep via pump.sell(amount, 0). 0x09: 09 | u64 tokens_to_keep (AMM sell).
   Errors: Custom(170) = nothing to sell (balance 0: a duplicate copy landing after the winner when the winner did not close the account) [8,903+1,201 txs]; ProgramFailedToComplete = panic reading a closed (zero-length) token account [5,020+249].
5. Empty CB|CB txs (363) = bundle-mode fee carriers (see above). CB|SYS:Transfer|SYS:Transfer (113) = treasury sweeps (to 9BhkaAyb... ~11.5 SOL each, GBXnrHXZ..., 3UEJbm...), not tips.
6. OKX DEX router txs (283) = USDC<->SOL conversions; standalone CloseAccount txs (114 ok / 365 IncorrectProgramId = wrong token program guessed).

## Multicast / dedup
- All copies of one intent share ONE durable nonce (4 nonce accounts: B6hb9T..., 59YRdA..., C6LciT..., BqA2ay...), so losing copies are rejected before execution and never appear on-chain (free). Nonce is used on 4,725 direct buys, 722 routed 0x0e buys, 997 sells.
- Non-nonce copies (Lighthouse variant, most sells) are deduped on-chain: CreateAccountWithSeed AccountAlreadyInUse (Custom 0 at ix 2/3: 2,011 txs) for buys; balance==0 (170) / panic for sells. A failed copy costs 5,000 lamports and its tip transfer reverts.
- Each copy differs by the ComputeBudget tail bytes (5 or 7 extra bytes after SetComputeUnitLimit/Price: u32 intent id + u8 copy index [+u16]) and by the tip destination.
- Seeds: 12 hex chars, random per intent (same across copies; different on re-entry).

## Relays and tips (target-paid, trade txs only)
- Flat tips: 1,000,000 lamports (0.001 SOL) per copy to: node1 x4 (node1CVxt..., node1VwH..., node1L7X..., node1EoL... - private relay, 7,181 tips, 5,301 landed = dominant), Helius Sender 10 accounts (1,567 tips / 755 landed), Nozomi TEMPa.../noz* (846), LandXXx (932), J4cL8c22 (844), b1oom* (239+74), ste11* (~180), astra*/Astr* (Astralane ~100), DiTmWE (145), Sp1x (162), BNA*. Sometimes 1,100,000 or 100,000 / 110,000; rarely 11,000,000 / 15,000,000.
- Jito tip accounts: 110,000 lamports default (2,677 of 3,369) but up to 2.325 SOL; 3,182 landed (2,704 sells).
- Priority fee: routed buys and sells pay none (fee 5,000). Direct buys pay large priority fees: OK copies p50 11.7M lamports, p75 52M, p90 105M, p99 765M, max 6.94 SOL; FAIL copies p50 3.1M, p90 68.5M.
- CU limits: direct buys 97,290 (consumed ~72.6k, ratio 1.28), 89,790, 150k/300k/500k on some; routed 0x0e 100,990 (consumed ~76.6k); sells 160,000 or 100,000 (consumed ~58k); AMM buys 138,500; empty fee tx 304 (consumed 300).
- Slot leaders: node1 and Helius copies land on many different leaders (83/120 and 60/120 distinct) => SWQoS relays; bundle-mode lands on a 40-leader subset (CAo1dCGY..., JUPiTERr..., BtsmiEEv..., FBKFWadX..., 5ZqveVff..., 9UM8wQ8F...).

## Positions (target-paid)
- 2,200 positions (2,198 closed). Wallet PnL +515.16 SOL; gross (event) PnL +1,143.5 SOL; so ~628 SOL went to fees/tips/rent/failed copies. Win rate 47.3%. Hold p10/p50/p90 = 5/16/74 slots.
- Buy sizes (SOL, fee-exclusive event amounts): 2.963 (=3.0 in), 1.778 (1.8), 1.185 (1.2), 1.975 (2.0), 3.457 (3.5), 4.148 (4.2), 2.469 (2.5), 3.951 (4.0), 0.0988 (0.1), 5.926 (6.0).
- Sells per position: 1 (590, losing: PnL -46.5 SOL, win 18.8% = stop-loss dumps), 2 (524), 3 (280), 4 (182), 5 (121), 6 (311), 7-30 (rest). All multi-chunk buckets are net positive.
- Chunk ladders as fractions of the ORIGINAL position: 100 | 35/65 | 40/60 | 30/17/17/17/17/2 | 35/60/5 | 40/30/30 | 35/30/30/5 | 40/20/20/20 | 20x5 | 17x5+15 | 60/40 | 50/30/20 ...
- Early phase-2 sample (142 tokens): 62% of entries are in the create slot, but the target is first buyer in only 3%: it lands 30+ tx indices after the create, behind the dev buy (+1-2 snipers, ~6.5 SOL pre-entry). Its priority fee is ~16x the competitor p90 in that slot; its tip is below the competitor p90 tip.

## Copy-traders
- 3ct4z3q2... (program F7hM..., guards G:10..G:47, 7,149 txs, 27 ok): every failed tx touches a token the target traded and includes the target's seeded token account; a copy-trader keyed on the target.
- FtHGnZ..., DEV1sH...: 0.1 SOL buys with [AdvanceNonce | tip | CU price | CU limit(+accounts jitodont..., target) | CreateAccountWithSeed | InitializeAccount3 | buy_exact_sol_in]; tag the target pubkey; tips to bloXroute/Helius.
