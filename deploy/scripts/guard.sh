#!/usr/bin/env bash
# The unattended guard (2026-09-22, pre-flight audit): runs every minute from cron as `hft`, needs no Helius credits
# (the balance comes from the public RPC), and does three things the bot cannot do for itself:
#   1. hot-key balance below MIN_BALANCE_SOL       → KILL file in every live out dir (+ notify)
#   2. scorer + bot credits above MAX_CREDITS      → KILL files + stop the scorer (+ notify)
#   3. a level-4 alarm, or the bot unit dying      → notify
# Notifications go to ntfy.sh/<NTFY_TOPIC> when NTFY_TOPIC is set in bot/.guard.env (a phone push, no account).
# Settings: ~/HFT_system/bot/.guard.env — MIN_BALANCE_SOL, MAX_CREDITS, SCORER_BASE (the scorer's meter at the key
# switch), NTFY_TOPIC. State: ~/HFT_system/bot/.guard.state (what was already notified).
set -u
cd "$HOME/HFT_system" || exit 0
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
ENV=bot/.guard.env; STATE=bot/.guard.state
[ -f "$ENV" ] && . "$ENV"
MIN_BALANCE_SOL="${MIN_BALANCE_SOL:-0}"; MAX_CREDITS="${MAX_CREDITS:-4500000}"; SCORER_BASE="${SCORER_BASE:-0}"; NTFY_TOPIC="${NTFY_TOPIC:-}"
HOT="SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG"
touch "$STATE"
notify() { echo "$(date -u +%FT%TZ) $1" >> bot/guard.log; [ -n "$NTFY_TOPIC" ] && curl -s -m 8 -d "$1" "https://ntfy.sh/$NTFY_TOPIC" >/dev/null 2>&1; }
once() { grep -qxF "$1" "$STATE" || { echo "$1" >> "$STATE"; return 0; }; return 1; }
kill_all() { for d in bot/out_live bot/out_probe; do [ -d "$d" ] && [ ! -f "$d/KILL" ] && printf 'guard: %s\n' "$1" > "$d/KILL"; done; }

# 1. balance (public RPC, 0 credits)
bal=$(timeout 15 solana balance "$HOT" --url https://api.mainnet-beta.solana.com 2>/dev/null | awk '{print $1}')
if [ -n "$bal" ] && [ "$MIN_BALANCE_SOL" != "0" ] && awk -v b="$bal" -v m="$MIN_BALANCE_SOL" 'BEGIN{exit !(b<m)}'; then
  kill_all "balance $bal < $MIN_BALANCE_SOL"
  once "balance_kill" && notify "HFT KILL: hot key at $bal SOL (< $MIN_BALANCE_SOL). No new buys."
fi

# 2. credits: the scorer's own meter (its status line) minus its value at the key switch, plus every bot meter
scorer=$(grep "INFO status" scorer/logs_v1/scorer.stdout.log 2>/dev/null | tail -n 1 | grep -o "credits [0-9,]*" | tr -d 'credits ,')
bots=0; for m in bot/out_live/meter.json bot/out_probe/meter.json bot/out_shadow/meter.json; do
  [ -f "$m" ] && v=$(python3 -c "import json,sys; d=json.load(open('$m')); print(int(sum(d.get('lifetime_micro',[0]))/1e6) if isinstance(d.get('lifetime_micro'),list) else int(d.get('lifetime_total',0)))" 2>/dev/null) && bots=$((bots + ${v:-0}))
done
total=$(( ${scorer:-0} - SCORER_BASE + bots ))
if [ "$total" -gt "$MAX_CREDITS" ]; then
  kill_all "credits $total > $MAX_CREDITS"
  systemctl is-active --quiet hft-scorer && sudo systemctl stop hft-scorer hft-prices
  once "credit_kill" && notify "HFT KILL: credits $total > $MAX_CREDITS. Scorer stopped, no new buys."
fi

# 3. alarms and the unit
if journalctl -u hft-bot --since "-70s" --no-pager 2>/dev/null | grep -q "ALARM 4"; then
  line=$(journalctl -u hft-bot --since "-70s" --no-pager 2>/dev/null | grep "ALARM 4" | tail -n 1 | cut -c1-200)
  once "alarm:$(echo "$line" | md5sum | cut -c1-12)" && notify "HFT ALARM: $line"
fi
if [ -f bot/.run.env ] && ! systemctl is-active --quiet hft-bot; then
  if journalctl -u hft-bot --since "-70s" --no-pager 2>/dev/null | grep -qi "deactivated\|failed\|done:"; then
    once "unit_down:$(date -u +%Y%m%d%H)" && notify "HFT: hft-bot is not running (it ended or died in the last minute). Check journalctl -u hft-bot."
  fi
fi
echo "$(date -u +%FT%TZ) bal=${bal:-?} credits=$total" >> bot/guard.heartbeat
tail -n 200 bot/guard.heartbeat > bot/guard.heartbeat.tmp && mv bot/guard.heartbeat.tmp bot/guard.heartbeat
