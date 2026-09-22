#!/usr/bin/env bash
# bot/scripts/shadow24h.sh — the Phase-2 TWENTY-FOUR-HOUR shadow run (bot/SPEC.md §12 step 4, §11).
#
# Identical in shape to shadow1h.sh — same binary, same config, same key handling, same key grep over
# every artefact — with three differences: 86,400 s instead of 3,600, an hourly rotation of the run
# log, and a start banner that names the criterion file the run is judged by (bot/EXIT_CRITERION.md).
#
# IT SENDS NOTHING.  The default build has no relay client at all (SPEC §0); `mode.shadow = false`
# without the `live` cargo feature is a fatal config error.
#
# COST: pump.fun-ONLY WebSocket subscription (docs/DECISIONS.md 44).  Measured on the 10-minute proof
# run: 461 kB/s of frames, 33–45 k credits/h at 2 credits per 0.1 MB → **≈ 0.8–1.1 M credits for the
# day**.  The run's own meter stops it at `risk.credits_per_day` (engine JSON).  Disk: the frame
# recorder wrote 68.5 MB gzipped per 10 minutes → **≈ 10 GB for the day**; check free space first.
#
# PRECONDITIONS (bot/EXIT_CRITERION.md §0) — the user's go for each:
#   * the scorer runs beside this, v1-capable, with --record-triggers, for the same hours
#     (without it the §11 "decisions vs study replay" and "curve state vs rows" rows are UNMEASURED);
#   * the follow list is fresh; the engine JSON is the one to pin;
#   * nothing else compiles on this box while it records (CLAUDE.md §7).
#
# Usage:  bot/scripts/shadow24h.sh [SECONDS] [OUT_DIR]
# Detached (the only sane way for a day):
#   nohup nice -n 10 bot/scripts/shadow24h.sh > bot/logs/shadow24h_driver.log 2>&1 &
# Stop it early, cleanly:  kill -TERM <pid>   (orderly shutdown: book, nonces, meter, summary)
# Emergency:               touch <OUT_DIR>/KILL   (no new intents)  or  <OUT_DIR>/HALT (also no sells)
set -euo pipefail

ROOT=/home/mdghlas/HFT_system
DURATION="${1:-86400}"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
OUT="${2:-$ROOT/bot/out/shadow24h_$STAMP}"
LOG="$ROOT/bot/logs/shadow24h_$STAMP.log"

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

echo "shadow 24 h run: ${DURATION}s → $OUT"
echo "criterion: $ROOT/bot/EXIT_CRITERION.md (fill in the run stamp there: $STAMP)"
echo "log: $LOG (rotated hourly to $LOG.<N>)"
df -h "$OUT" | tail -1

# Hourly rotation of the run log, so a day of status lines never becomes one unreadable file and a
# crash leaves the finished hours intact.  The rotator dies with the run (it watches the pid).
#
# It COPIES OUT the hour's new bytes and never truncates `$LOG`: the bot holds that file open
# through a `>` redirect, so a truncation does not move its write offset — the next line would be
# written at the old offset and everything before it would read back as NUL bytes.  `$LOG` itself
# is status lines only and stays small over a day.
( n=0; off=0
  while sleep 3600; do
    pgrep -f "hft-bot --config .* run --duration-s $DURATION" >/dev/null || break
    [ -f "$LOG" ] || continue
    size=$(stat -c%s "$LOG")
    [ "$size" -gt "$off" ] || continue
    n=$((n+1))
    dd if="$LOG" of="$LOG.$n" bs=64K iflag=skip_bytes,count_bytes skip="$off" count=$((size-off)) 2>/dev/null
    off=$size
  done ) &
ROTATOR=$!

# `set -e` would abort here on a non-zero exit and never reach the key grep below, so the run is
# explicitly allowed to fail: the artefacts must be scanned whatever the exit code.
status=0
/usr/bin/time -v nice -n 10 "$ROOT/bot/target/debug/hft-bot" \
  --config "$ROOT/bot/config.json" \
  run --duration-s "$DURATION" --out "$OUT" \
  > "$LOG" 2>&1 || status=$?

kill "$ROTATOR" 2>/dev/null || true

# Nothing is shown until the artefacts have been grepped for the key (CLAUDE.md §7).  Every tree
# the run writes to is scanned, not only `$OUT`'s top level: the frames, the per-day log files and
# `config_effective.json` all live elsewhere.
# The key is handed to grep on STDIN (`-f -`), never as an argument: an argument is
# visible to every local process in `ps` (CLAUDE.md §7 "never print the key").
if printf '%s\n' "$HELIUS_API_KEY" | grep -rqF -f - "$LOG" "$LOG".* "$OUT" "$ROOT/bot/logs" "$ROOT/bot/config_effective.json" 2>/dev/null; then
  echo "FATAL: the API key appears in a run artefact — not printing anything" >&2
  exit 3
fi
unset HELIUS_API_KEY
echo "run finished (exit $status); artefacts under $OUT"
echo "next, in this order (bot/EXIT_CRITERION.md §2):"
echo "  bot/scripts/replay_diff.sh $OUT fast && bot/scripts/replay_diff.sh $OUT slot"
echo "  bot/target/debug/hft-replay-join --paired $OUT/paper_positions_*.jsonl --lane W"
echo "  bot/target/debug/hft-replay-join --decisions $OUT/decisions_*.jsonl --paper $OUT/paper_positions_*.jsonl --rows … --tails …"
tail -n 25 "$LOG"
exit $status
