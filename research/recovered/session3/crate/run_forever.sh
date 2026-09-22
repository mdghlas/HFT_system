#!/usr/bin/env bash
# Keeps pump-scorer running around the clock.
#
#   ./run_forever.sh [pump-scorer flags...]
#
# Starts target/release/pump-scorer with your flags and restarts it 5 s after any exit
# other than 0 (a deliberate stop: Ctrl-C, SIGTERM, the credit budget) or 2 (a configuration
# error: bad key, bad flags, an unreadable checkpoint; the loop stops and says why). Every
# restart is appended to logs/run_forever.log. SIGINT / SIGTERM sent to this script are
# forwarded to the child so it writes its final reports, then the loop exits with the
# child's code. Thanks to auto-resume every restart continues the same analysis and the
# same credit meter (out/state.json); the daily log file keeps appending.
#
# `--fresh` and `--fresh-registry` are honoured by the first launch only. They move aside
# the checkpoint (state.json.bak) or the registry (registry.json.bak) that launch finds; a
# crash restart must resume what the run has been writing since, not discard that too, so
# both flags are dropped from the arguments after the first launch and the log says so.
# Every other flag, `--import-checkpoint PATH` included, is passed through unchanged on every
# launch: the import is idempotent (the binary records each merged file's identity in
# state.json and skips it afterwards), so repeating it on a restart is harmless.
#
# Run it detached with:  nohup ./run_forever.sh > /dev/null 2>&1 &     (or inside tmux)

set -u
cd "$(dirname "$0")" || exit 2
BIN="${PUMP_SCORER_BIN:-target/release/pump-scorer}"
LOG_DIR="${PUMP_SCORER_LOG_DIR:-logs}"
LOG="$LOG_DIR/run_forever.log"
RESTART_DELAY="${PUMP_SCORER_RESTART_DELAY:-5}"
mkdir -p "$LOG_DIR"

note() {
    printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*" >> "$LOG"
}

if [ ! -x "$BIN" ]; then
    echo "run_forever: $BIN is missing or not executable; build it with: cargo build --release --jobs 2" >&2
    note "cannot start: $BIN missing (build with cargo build --release --jobs 2)"
    exit 2
fi

# The child's flags. `${args[@]+"${args[@]}"}` expands to nothing when the array is empty
# (plain "${args[@]}" would trip `set -u` on older bash).
args=("$@")

# Removes every `--fresh` and `--fresh-registry` from `args` (nothing else: `--import-checkpoint`
# stays); returns 0 when at least one was removed.
drop_fresh() {
    local a found=0
    local kept=()
    for a in ${args[@]+"${args[@]}"}; do
        if [ "$a" = "--fresh" ] || [ "$a" = "--fresh-registry" ]; then
            found=1
        else
            kept+=("$a")
        fi
    done
    args=(${kept[@]+"${kept[@]}"})
    [ "$found" -eq 1 ]
}

child=0
stopping=0
on_signal() {
    stopping=1
    if [ "$child" -gt 0 ]; then
        kill -INT "$child" 2>/dev/null
    fi
}
trap on_signal INT TERM

# Waits for the child; `wait` returns early (code > 128) when a trapped signal arrives,
# so keep waiting until the child is really gone.
wait_child() {
    local code
    wait "$child"
    code=$?
    while [ "$code" -gt 128 ] && kill -0 "$child" 2>/dev/null; do
        wait "$child"
        code=$?
    done
    return "$code"
}

restarts=0
note "run_forever started (pid $$): $BIN $*"
while :; do
    "$BIN" ${args[@]+"${args[@]}"} &
    child=$!
    if [ "$restarts" -eq 0 ] && drop_fresh; then
        note "--fresh / --fresh-registry apply to this first launch only; a restart resumes the checkpoint and registry this run writes (args from now on: ${args[*]-})"
    fi
    wait_child
    code=$?
    child=0
    if [ "$stopping" -eq 1 ]; then
        note "stopped by signal; pump-scorer exited $code after $restarts restart(s)"
        exit "$code"
    fi
    case "$code" in
        0)
            note "pump-scorer exited 0 (deliberate stop: signal or credit budget); not restarting"
            exit 0
            ;;
        2)
            note "pump-scorer exited 2 (configuration error); not restarting: fix the cause (see $LOG_DIR/scorer.log.<date>, or start the loop again with --fresh if it refused a checkpoint too old to migrate) and run again"
            echo "run_forever: pump-scorer exited 2 (configuration error); see $LOG" >&2
            exit 2
            ;;
        *)
            restarts=$((restarts + 1))
            note "pump-scorer exited $code (crash or kill); restart #$restarts in ${RESTART_DELAY}s"
            sleep "$RESTART_DELAY" &
            wait $!
            if [ "$stopping" -eq 1 ]; then
                note "stopped by signal during the restart delay after $restarts restart(s)"
                exit 0
            fi
            ;;
    esac
done
