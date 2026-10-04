#!/usr/bin/env bash
# Baseline at HEAD (bb6e7cb / scorer ed2a103): the three bot test builds, clippy on each, the scorer's tests and clippy.
# Strictly serial, nice, --jobs 2 (laptop rule). Each step logs to its own file; a summary line per step goes to summary.txt.
set -u
OUT=/home/mdghlas/HFT_system/docs/review_2026-10-03/baseline
cd /home/mdghlas/HFT_system/bot
step() {  # name, command...
  local name=$1; shift
  local t0=$(date +%s)
  echo "== $(date -u +%FT%TZ) start $name: $*" >> $OUT/summary.txt
  nice -n 10 "$@" > $OUT/$name.log 2>&1
  local rc=$?
  local passed=$(grep -E '^test result:' $OUT/$name.log | awk '{p+=$4; f+=$6} END {print p+0 " passed, " f+0 " failed"}')
  echo "   $(date -u +%FT%TZ) end $name rc=$rc $(( $(date +%s) - t0 ))s  [$passed]" >> $OUT/summary.txt
}
step test_live      cargo test --features laserstream,live --jobs 2
step test_laser     cargo test --features laserstream --jobs 2
step test_default   cargo test --jobs 2
step clippy_live    cargo clippy --all-targets --features laserstream,live --jobs 2 -- -D warnings
step clippy_laser   cargo clippy --all-targets --features laserstream --jobs 2 -- -D warnings
step clippy_default cargo clippy --all-targets --jobs 2 -- -D warnings
cd /home/mdghlas/pump_scorer
step scorer_test    cargo test --jobs 2
step scorer_clippy  cargo clippy --all-targets --jobs 2 -- -D warnings
echo "== $(date -u +%FT%TZ) baseline done" >> $OUT/summary.txt
