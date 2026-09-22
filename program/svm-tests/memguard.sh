#!/usr/bin/env bash
# Memory guard for compiles on the 3.7 GB laptop: kills rustc/cargo before the kernel freezes the VM.
# Usage: ./memguard.sh <min_free_MB> &   (default 250)
MIN=${1:-250}
while true; do
  avail=$(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo)
  swapfree=$(awk '/SwapFree/{print int($2/1024)}' /proc/meminfo)
  if [ $((avail + swapfree)) -lt "$MIN" ]; then
    echo "$(date -u +%H:%M:%S) memguard: avail ${avail}MB + swap ${swapfree}MB < ${MIN}MB -> killing rustc/cargo" | tee -a /home/mdghlas/HFT_system/program/svm-tests/memguard.log
    pkill -f "rustc" ; pkill -f "cargo test" ; pkill -f "cargo build"
  fi
  sleep 2
done
