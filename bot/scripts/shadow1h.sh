#!/usr/bin/env bash
# bot/scripts/shadow1h.sh — the Phase-2 one-hour shadow run (bot/SPEC.md §12 step 3).
#
# The whole pipeline, live: Enhanced WebSocket (pump.fun ONLY — docs/DECISIONS.md 44) → detector →
# decision engine → landing (built, signed with the throw-away key, RECORDED, never sent) →
# position book → exit loops → metrics socket + status line.  It sends nothing: the default build
# has no relay client at all (SPEC §0).
#
# Cost: ~35,000–45,000 credits for the hour on the pump-only subscription (the pump + PumpSwap
# pair measured 47,875 per TEN minutes, DECISIONS 44).  Routine, no approval needed.
#
# Usage:  bot/scripts/shadow1h.sh [SECONDS] [OUT_DIR]
# Detached: nohup nice -n 10 bot/scripts/shadow1h.sh 3600 > bot/logs/shadow1h.log 2>&1 &
set -euo pipefail

ROOT=/home/mdghlas/HFT_system
DURATION="${1:-3600}"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
OUT="${2:-$ROOT/bot/out/shadow1h_$STAMP}"
LOG="$ROOT/bot/logs/shadow1h_$STAMP.log"

cd "$ROOT"
mkdir -p "$OUT" "$ROOT/bot/logs"

# The key: loaded into the environment WITHOUT ever being echoed (CLAUDE.md §7).  `set -a` exports
# it, the process substitution greps the one line out of the scorer's .env, and `set +x` guarantees
# no shell trace can print it.
set +x
set -a
. <(grep "^HELIUS_API_KEY=" /home/mdghlas/pump_scorer/.env)
set +a
if [ -z "${HELIUS_API_KEY:-}" ]; then
  echo "FATAL: HELIUS_API_KEY not found" >&2
  exit 2
fi

echo "shadow run: ${DURATION}s → $OUT (log $LOG)"
# `set -e` would abort here on a non-zero exit and never reach the key grep below, so the run is
# explicitly allowed to fail: the artefacts must be scanned whatever the exit code.
status=0
/usr/bin/time -v nice -n 10 "$ROOT/bot/target/debug/hft-bot" \
  --config "$ROOT/bot/config.json" \
  run --duration-s "$DURATION" --out "$OUT" \
  > "$LOG" 2>&1 || status=$?

# Nothing is shown until the artefacts have been grepped for the key (CLAUDE.md §7).  Every tree
# the run writes to is scanned, not only `$OUT`'s top level: the frames, the per-day log files and
# `config_effective.json` all live elsewhere.
# The key is handed to grep on STDIN (`-f -`), never as an argument: an argument is
# visible to every local process in `ps` (CLAUDE.md §7 "never print the key").
if printf '%s\n' "$HELIUS_API_KEY" | grep -rqF -f - "$LOG" "$OUT" "$ROOT/bot/logs" "$ROOT/bot/config_effective.json" 2>/dev/null; then
  echo "FATAL: the API key appears in a run artefact — not printing anything" >&2
  exit 3
fi
unset HELIUS_API_KEY
echo "run finished (exit $status); artefacts under $OUT"
tail -n 25 "$LOG"
exit $status
