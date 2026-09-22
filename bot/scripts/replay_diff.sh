#!/usr/bin/env bash
# bot/scripts/replay_diff.sh — the replay-clean check of bot/SPEC.md §11, run after every shadow run.
#
# Replays the run's own frames with `--pace fast` into a second directory and diffs
# `decisions_*.jsonl` and `intents_*.jsonl` against the live logs.  They must be IDENTICAL,
# signatures included: the shadow key is derived from `keys.shadow_seed`, the synthetic nonce
# values from the run id in the frame header, and every clock a decision reads comes from the
# record — so a divergence is a determinism bug, not noise.
#
# Usage: bot/scripts/replay_diff.sh <RUN_DIR> [PACE]
set -euo pipefail

ROOT=/home/mdghlas/HFT_system
RUN="${1:?usage: replay_diff.sh <RUN_DIR> [pace]}"
PACE="${2:-fast}"
OUT="$RUN/replay_$PACE"

cd "$ROOT"
rm -rf "$OUT"
"$ROOT/bot/target/debug/hft-bot" --config "$ROOT/bot/config.json" \
  replay --pace "$PACE" --out "$OUT" "$RUN"/frames/*.hftf* > "$RUN/replay_$PACE.log" 2>&1

rc=0
for kind in decisions intents; do
  # no pipeline here: `set -o pipefail` plus `head` closing the pipe would kill the script
  live=""
  for f in "$RUN"/${kind}_*.jsonl; do
    case "$(basename "$f")" in *replay*) continue;; esac   # the RUN DIRECTORY may itself be named …replay…
    live="$f"
    break
  done
  if [ -z "$live" ]; then echo "$kind: no live log under $RUN"; rc=1; continue; fi
  back="$OUT/${kind}_replay_${PACE}.jsonl"
  if diff -q "$live" "$back" >/dev/null; then
    echo "$kind: IDENTICAL ($(wc -l < "$live") lines)"
  else
    echo "$kind: DIFFERS — first divergence:"
    diff "$live" "$back" | head -20
    rc=1
  fi
done
exit $rc
