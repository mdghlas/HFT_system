#!/usr/bin/env bash
# The unattended guard (rewritten by the 2026-10-03 review, HI-1; the 2026-09-22 version watched the swept trial key).
# Runs every minute from cron as `hft`; spends no Helius credits (the balance comes from the public RPC). What it does
# that the bot cannot do for itself:
#   1. hot-key balance below MIN_BALANCE_SOL                 -> KILL in every guarded LIVE out_dir (+ notify)
#   2. Helius credits since arming above MAX_CREDITS         -> KILL in every guarded LIVE out_dir (+ notify);
#      the scorer is stopped only when it shares the bot's key (SCORER_SAME_KEY=1) and STOP_SCORER=1
#   3. a level-4 alarm in the bot's journal                  -> notify
#   4. the bot unit not running while a guarded book holds a live position (Open / Selling / Paused) -> notify every
#      10 minutes until it is resolved (Restart=no by design: nothing sells it until someone starts the bot again)
#
# What changed against the 2026-09-22 guard:
#   - the hot key and the out dirs come from the CONFIGS being guarded (GUARD_CONFIGS), not from constants: the old
#     guard watched the swept trial key SWATm6p… and wrote KILL only into bot/out_live and bot/out_probe, so it could
#     never stop a run of config.burst.json (bot/out_burst) or config.live_tiers.json (bot/out_live_tiers);
#   - the bot's credits are summed over the guarded configs' meters (the old list missed out_burst / out_tiers);
#   - the credit line is counted from a baseline written when the guard is ARMED (first run with no baseline), so an
#     unset SCORER_BASE no longer trips it on the scorer's lifetime meter; re-arm with `guard.sh --arm`;
#   - the scorer's credits count only when it uses the same Helius key (the trial plan keeps it on the Developer key);
#   - it refuses to run (and notifies once) when a setting is missing instead of guarding nothing.
#
# Settings: ~/HFT_system/bot/.guard.env (never committed), e.g.
#   GUARD_CONFIGS="bot/config.live_tiers.json"      # space-separated; shadow configs are read for credits only
#   MIN_BALANCE_SOL=0.4                              # 0 = balance check off
#   MAX_CREDITS=3000000                              # the plan's cap for the Pro window, counted from the arming
#   SCORER_SAME_KEY=0                                # 1 when scorer/.env carries the same HELIUS_API_KEY as .env
#   STOP_SCORER=0                                    # 1 = also stop hft-scorer/hft-prices on a credit breach (needs sudoers:
#                                                    #   hft ALL=(root) NOPASSWD: /usr/bin/systemctl stop hft-scorer hft-prices)
#   NTFY_TOPIC=<long random topic>                   # phone pushes via ntfy.sh; empty = guard.log only
#   PUBLIC_RPC=https://api.mainnet-beta.solana.com
# State: bot/.guard.state (what was notified), bot/.guard.baseline (credits at arming).
# The cron user must read the system journal: `sudo usermod -aG systemd-journal hft` (else checks 3-4 see nothing).
set -u
cd "$HOME/HFT_system" || exit 0
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
ENV=bot/.guard.env; STATE=bot/.guard.state; BASE=bot/.guard.baseline; LOG=bot/guard.log
[ -f "$ENV" ] && . "$ENV"
GUARD_CONFIGS="${GUARD_CONFIGS:-}"; MIN_BALANCE_SOL="${MIN_BALANCE_SOL:-0}"; MAX_CREDITS="${MAX_CREDITS:-0}"
SCORER_SAME_KEY="${SCORER_SAME_KEY:-0}"; STOP_SCORER="${STOP_SCORER:-0}"; NTFY_TOPIC="${NTFY_TOPIC:-}"
PUBLIC_RPC="${PUBLIC_RPC:-https://api.mainnet-beta.solana.com}"
touch "$STATE"
notify() { echo "$(date -u +%FT%TZ) $1" >> "$LOG"; [ -n "$NTFY_TOPIC" ] && curl -s -m 8 -d "$1" "https://ntfy.sh/$NTFY_TOPIC" >/dev/null 2>&1; return 0; }
once() { grep -qxF "$1" "$STATE" || { echo "$1" >> "$STATE"; return 0; }; return 1; }

if [ -z "$GUARD_CONFIGS" ]; then
  once "no_configs" && notify "HFT GUARD NOT ARMED: GUARD_CONFIGS is empty in $ENV — nothing is guarded."
  exit 0
fi

# Read every guarded config once: "<shadow 0|1> <out_dir> <hot_keypair_path>" per line. No secret is read here.
cfg_lines=$(python3 - $GUARD_CONFIGS <<'PY'
import json, sys
for p in sys.argv[1:]:
    try:
        c = json.load(open(p))
        print(int(bool(c["mode"]["shadow"])), c["paths"]["out_dir"], c["keys"].get("hot_keypair_path", "") or "-")
    except Exception as e:
        print("ERR", p, type(e).__name__)
PY
)
if echo "$cfg_lines" | grep -q '^ERR'; then
  once "cfg_err:$(echo "$cfg_lines" | grep '^ERR' | md5sum | cut -c1-12)" && notify "HFT GUARD: cannot read a guarded config: $(echo "$cfg_lines" | grep '^ERR' | head -1)"
fi
live_dirs=$(echo "$cfg_lines" | awk '$1=="0"{print $2}')
all_dirs=$(echo "$cfg_lines" | awk '$1=="0"||$1=="1"{print $2}')
hot_paths=$(echo "$cfg_lines" | awk '$1=="0" && $3!="-"{print $3}' | sort -u)

kill_all() {  # $1 = reason; never overwrites an existing KILL (its first reason is the one to read)
  for d in $live_dirs; do
    [ -d "$d" ] || mkdir -p "$d"
    [ -f "$d/KILL" ] || printf 'guard: %s\n' "$1" > "$d/KILL"
  done
}

# 1. balance — the pubkey is derived from the config's keypair path (solana-keygen prints only the public key)
bal_report=""
if [ "$MIN_BALANCE_SOL" != "0" ]; then
  for kp in $hot_paths; do
    pk=$(solana-keygen pubkey "$kp" 2>/dev/null) || { once "nokey:$kp" && notify "HFT GUARD: cannot read the hot key's pubkey from $kp"; continue; }
    bal=$(timeout 15 solana balance "$pk" --url "$PUBLIC_RPC" 2>/dev/null | awk '{print $1}')
    bal_report="$bal_report $pk=${bal:-?}"
    if [ -n "$bal" ] && awk -v b="$bal" -v m="$MIN_BALANCE_SOL" 'BEGIN{exit !(b<m)}'; then
      kill_all "balance $bal < $MIN_BALANCE_SOL ($pk)"
      once "balance_kill:$pk" && notify "HFT KILL: hot key $pk at $bal SOL (< $MIN_BALANCE_SOL). No new buys; sells continue."
    fi
  done
fi

# 2. credits — bot meters (lifetime, per guarded out_dir) + the scorer's status line when it shares the key
bot_credits=0
for d in $all_dirs; do
  m="$d/meter.json"
  [ -f "$m" ] || continue
  v=$(python3 -c "import json; d=json.load(open('$m')); print(int(sum(d.get('lifetime_micro',[0]))/1e6))" 2>/dev/null)
  bot_credits=$((bot_credits + ${v:-0}))
done
scorer_credits=0
if [ "$SCORER_SAME_KEY" = "1" ]; then
  s=$(grep "status" scorer/logs_v1/scorer.stdout.log 2>/dev/null | tail -n 1 | grep -o "credits [0-9,]*" | head -1 | tr -d 'credits ,')
  scorer_credits=${s:-0}
fi
now_total=$((bot_credits + scorer_credits))
if [ "${1:-}" = "--arm" ] || [ ! -f "$BASE" ]; then
  echo "$now_total" > "$BASE"
  notify "HFT GUARD ARMED: baseline $now_total credits (bot $bot_credits, scorer $scorer_credits); cap $MAX_CREDITS; live dirs: $(echo $live_dirs)"
fi
base=$(cat "$BASE" 2>/dev/null || echo 0)
spent=$((now_total - base))
if [ "$MAX_CREDITS" != "0" ] && [ "$spent" -gt "$MAX_CREDITS" ]; then
  kill_all "credits $spent > $MAX_CREDITS since arming"
  if [ "$SCORER_SAME_KEY" = "1" ] && [ "$STOP_SCORER" = "1" ] && systemctl is-active --quiet hft-scorer; then
    sudo -n systemctl stop hft-scorer hft-prices || notify "HFT GUARD: could not stop the scorer (sudoers rule missing?)"
  fi
  once "credit_kill:$base" && notify "HFT KILL: credits $spent > $MAX_CREDITS since arming. No new buys."
fi

# 3. level-4 alarms of the bot
if journalctl -u hft-bot --since "-70s" --no-pager -o cat 2>/dev/null | grep -q "ALARM 4"; then
  line=$(journalctl -u hft-bot --since "-70s" --no-pager -o cat 2>/dev/null | grep "ALARM 4" | tail -n 1 | cut -c1-200)
  once "alarm:$(echo "$line" | md5sum | cut -c1-12)" && notify "HFT ALARM: $line"
fi

# 4. the unit down while a live position is still held
open=0
for d in $live_dirs; do
  b="$d/book.json"
  [ -f "$b" ] || continue
  n=$(python3 -c "
import json
b=json.load(open('$b'))
print(sum(1 for p in b.get('positions',[]) if not p.get('paper') and not (isinstance(p.get('state'),dict) and 'closed' in p['state'])))" 2>/dev/null)
  open=$((open + ${n:-0}))
done
if [ "$open" -gt 0 ] && ! systemctl is-active --quiet hft-bot; then
  once "down_open:$(date -u +%Y%m%d%H)$(( $(date -u +%M) / 10 ))" && notify "HFT: hft-bot is NOT running and the book holds $open live position(s). Start the bot (it re-arms the sells at start) or sell by hand."
fi

echo "$(date -u +%FT%TZ) bal=${bal_report:- off} credits_since_arm=$spent open=$open" >> bot/guard.heartbeat
tail -n 200 bot/guard.heartbeat > bot/guard.heartbeat.tmp && mv bot/guard.heartbeat.tmp bot/guard.heartbeat
