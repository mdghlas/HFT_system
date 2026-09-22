#!/usr/bin/env bash
# Second memory guard for the 3.7 GB laptop: kills runaway ANALYSIS scripts, not compiles.
#
# memguard.sh watches rustc/cargo.  This one watches everything else that can eat the box:
# an agent's python/node analysis script that slurps a multi-hundred-MB file into RAM
# (2026-09-19: two scripts reading the 498 MB frame recording took 1.5 GB + 1.0 GB and drove
# MemAvailable to 117 MB — the same shape as the crash of 2026-09-17).
#
# Never touches: the two target-wallet pollers (record_sigs.py, batch_fetch.sh), VS Code /
# the Claude binary, rustc/cargo (memguard.sh owns those), or anything under 900 MB RSS.
#
# Usage: ./memguard_procs.sh [max_rss_mb] &     (default 900)
MAX=${1:-900}
LOG=/home/mdghlas/HFT_system/program/svm-tests/memguard.log
while true; do
  while read -r pid rss args; do
    [ -z "$pid" ] && continue
    case "$args" in
      *record_sigs.py*|*batch_fetch.sh*|*vscode-server*|*native-binary/claude*|*memguard*) continue ;;
    esac
    case "$args" in
      python3*|*/python3*|node*|*/node\ *|*hft-bot*|*zcat*|*gunzip*)
        if [ "$rss" -gt $((MAX * 1024)) ]; then
          echo "$(date -u +%H:%M:%S) memguard_procs: killing pid $pid rss $((rss / 1024))MB > ${MAX}MB: $(echo "$args" | cut -c1-90)" | tee -a "$LOG"
          kill -9 "$pid" 2>/dev/null
        fi
        ;;
    esac
  done < <(ps -eo pid=,rss=,args= --sort=-rss | head -20)
  sleep 5
done
