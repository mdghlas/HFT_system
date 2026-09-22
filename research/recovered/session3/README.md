# Session 3 (2026-09-07): unbiased signal study on all pump.fun bonding-curve trades

data/w_<start_slot>.jsonl.gz  compact records of EVERY successful pump bonding-curve tx in six 1-hour windows
                              (slots start..start+8999): k=t trade (from TradeEvent: mint m, user u, side b, sol q, tokens t,
                              reserves vs/vt/rs/rt, creator c, fee bps fb/cb, router inv, mayhem mh, payer p, payer pre-balance pb,
                              cu price cp, cu limit cl, fee f, transfers tr) and k=c create (mint m, creator cr, payer p).
scripts/fetch_pump.py         Helius getTransactionsForAddress(pump program, status=succeeded) -> compact records (needs .helius_key, base58, decode.py from session2)
scripts/replay_signals.py     per-trigger features, follow-through, simulated 1 SOL copy under exit policies, position/size sweeps -> signals2.json + rows
scripts/slice_rows.py         threshold grids, walk-forward creator score, G buckets -> slices.json
scripts/bundle_check.py       tx-index contiguity after creates -> bundle_check.json
scripts/curve_tables.py       bonding-curve round-trip / break-even / impact tables
results/signal_rows.jsonl.gz  110,277 trigger rows with all features, outcomes and policy PnLs (fields documented in replay_signals.py)
Rebuild: gunzip data/*.gz into pump/, then `python replay_signals.py signals2.json pump/w_*.jsonl` and `python slice_rows.py signals2_rows.jsonl slices.json`.
