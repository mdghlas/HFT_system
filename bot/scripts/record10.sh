#!/usr/bin/env bash
# bot/scripts/record10.sh — a live Enhanced-WebSocket recording (bot/SPEC.md §12 step 2, default 10 minutes):
# `hft-bot record` subscribes transactionSubscribe(PUMP, PAMM, v1), records every frame to
# <out>/frames/ws_<stamp>Z.hftf(.gz), runs the detector on bot/data/follow_list.json and writes
# triggers_<stamp>.jsonl + counters.json + run_summary.json + meter.json.  About 6,000 Helius
# credits per 10 minutes (2 credits / 0.1 MB, ~1.6 GB/h).
#
# The Helius key is loaded from scorer/.env into the environment without echoing it; every
# output goes to <out>/record.log, which is grepped for the key before anything is shown.
# Usage: record10.sh [duration_s] [out_root]     (defaults 600, bot/out)
set -euo pipefail
ROOT=/home/mdghlas/HFT_system
DUR=${1:-600}
STAMP=$(date -u +%Y%m%dT%H%M%SZ)
OUT=${2:-$ROOT/bot/out}/rec10_$STAMP
mkdir -p "$OUT"
BIN=$ROOT/bot/target/debug/hft-bot
[ -x "$BIN" ] || { echo "build first: nice -n 10 cargo build --jobs 1" >&2; exit 2; }

# the key: environment only, never printed
set -a; . <(grep "^HELIUS_API_KEY=" /home/mdghlas/pump_scorer/.env); set +a
[ -n "${HELIUS_API_KEY:-}" ] || { echo "no HELIUS_API_KEY in scorer/.env" >&2; exit 2; }

cd "$ROOT"
echo "recording $DUR s → $OUT (log: $OUT/record.log)"
set +e
/usr/bin/time -v nice -n 10 "$BIN" record --duration-s "$DUR" --out "$OUT" --list bot/data/follow_list.json >"$OUT/record.log" 2>&1
RC=$?
set -e

# leak check: the key must appear in no output file (the pattern comes from a pipe, not argv)
LEAKS=$( { grep -rc -f <(printf '%s\n' "$HELIUS_API_KEY") "$OUT" 2>/dev/null || true; } | awk -F: '{s+=$NF} END {print s+0}')
echo "exit $RC; key-leak matches in $OUT: $LEAKS (must be 0)"
[ "$LEAKS" = "0" ] || { echo "KEY LEAKED — inspect $OUT before sharing anything" >&2; exit 3; }
grep -E "^done:|Maximum resident|Elapsed|FATAL" "$OUT/record.log" || true
exit $RC
