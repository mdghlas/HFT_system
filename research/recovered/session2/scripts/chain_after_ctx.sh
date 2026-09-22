#!/bin/bash
# wait for the token_ctx fetch to finish, then build ctx_features and fetch the block sample
cd /tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad
until grep -q "^DONE" fetch_ctx.log; do sleep 15; done
./venv/bin/python analyze_ctx.py positions.json sigs_index.json token_ctx ctx_features.json > analyze_ctx.out 2>&1
./venv/bin/python fetch_blocks_sample.py positions.json blocks_sample 160 > blocks_sample.log 2>&1
echo CHAIN_DONE >> analyze_ctx.out
