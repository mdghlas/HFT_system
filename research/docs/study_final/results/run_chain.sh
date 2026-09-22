#!/bin/bash
# runs the target-behaviour steps one at a time; stops at the first failure; every step writes its own log
cd "$(dirname "$0")"
for step in "08_target_entries_sizing entries.py" "09_target_exits exits.py" "11_edge_by_position edge.py" "12_fees_failures fees.py"; do
  set -- $step; dir=$1; py=$2
  echo "START $dir $(date -u +%T)"
  ( cd "$dir" && nice -n 10 python3 -u "$py" > "${py%.py}.log" 2>&1 ); rc=$?
  echo "END $dir rc=$rc $(date -u +%T) mem=$(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo)MB"
  [ $rc -ne 0 ] && { echo "CHAIN STOPPED at $dir"; exit $rc; }
done
echo "CHAIN DONE $(date -u +%T)"
