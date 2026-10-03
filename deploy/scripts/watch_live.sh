#!/usr/bin/env bash
# Live watch for the probes / the 1-SOL phase: prints every landing, sale, failed copy, alarm and relay rejection as it
# happens, plus a status line every minute.  Usage: watch_live.sh <out_dir>   (e.g. bot/out_probe)
cd "$HOME/HFT_system" || exit 1
d="$1"; last_live=0; last_relay=0
while true; do
  L=$(ls -t "$d"/*/live_*.jsonl 2>/dev/null | head -1); R=$(ls -t "$d"/*/relay_log_*.jsonl 2>/dev/null | head -1)
  if [ -n "$L" ]; then n=$(wc -l < "$L"); if [ "$n" -gt "$last_live" ]; then tail -n $((n-last_live)) "$L" | cut -c1-400; last_live=$n; fi; fi
  if [ -n "$R" ]; then n=$(wc -l < "$R"); if [ "$n" -gt "$last_relay" ]; then tail -n $((n-last_relay)) "$R" | grep '"accepted":false' | cut -c1-300; last_relay=$n; fi; fi
  journalctl -u hft-bot --since "-65s" --no-pager -o cat 2>/dev/null | grep -E "ALARM|FATAL|status " | tail -n 2 | cut -c1-420
  sleep 60
done
