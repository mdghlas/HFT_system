#!/bin/bash
cd /tmp/claude-1000/-home-mdghlas-hft-system-decoded/992f29e2-f37a-4984-8404-114232b4f099/scratchpad
for i in $(seq 1 120); do
  n=$(grep -l "^DONE" pump/w_*.log 2>/dev/null | wc -l)
  [ "$n" -ge 6 ] && break
  sleep 5
done
echo "fetch done count $n at $(date)"; ls -la pump/*.jsonl | awk '{s+=$5} END {print "bytes", s}'
./venv/bin/python replay_signals.py signals.json pump/w_*.jsonl > replay.log 2>&1
echo "replay exit $? at $(date)"; tail -n 5 replay.log
