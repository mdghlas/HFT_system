#!/usr/bin/env bash
# The end of a trial, before an hourly box is released (its disk and the hot key on it are deleted with it):
#   close_out.sh status                      what is left: the bot unit, live positions in every book, nonces, balance
#   close_out.sh nonces [--yes]              close every nonce account of the pool into the hot key (returns its rent)
#   close_out.sh sweep --to <PUBKEY> [--yes] move everything on the hot key to <PUBKEY> (the user's address)
# Order: status (no live position, the bot stopped) -> nonces -> sweep. Without --yes each command only prints what it
# would send. Written by the 2026-10-03 review (J11); NOT YET RUN on any box — read the dry run before the first --yes.
# The destination is never a constant here: the user types it, and it is echoed back before anything is sent.
source "$(dirname "$0")/lib.sh"
cd "$HOME/HFT_system"
CMD="${1:-status}"; shift || true
YES=""; TO=""
while [ $# -gt 0 ]; do
  case "$1" in
    --yes) YES=1 ;;
    --to) TO="${2:-}"; shift ;;
    *) echo "unknown argument $1" >&2; exit 2 ;;
  esac
  shift
done
need "$HOT"
HOTPK=$(hot_pubkey)
POOL_FILE="$K/nonces/pool.json"

live_positions() {  # live (not paper), not closed, over every book under bot/out*
  python3 - <<'PY'
import glob, json
n = 0
for b in glob.glob("bot/out*/book.json"):
    try:
        for p in json.load(open(b)).get("positions", []):
            if not p.get("paper") and not (isinstance(p.get("state"), dict) and "closed" in p["state"]):
                n += 1
                print(f"  {b}: position {p.get('id')} mint {p.get('mint')} state {json.dumps(p.get('state'))[:60]}")
    except Exception as e:
        print(f"  {b}: unreadable ({type(e).__name__})")
print(f"live positions: {n}")
PY
}

refuse_if_busy() {
  if systemctl is-active --quiet hft-bot 2>/dev/null; then echo "hft-bot is running: stop it first (systemctl stop hft-bot drains)" >&2; exit 3; fi
  if live_positions | grep -q "^live positions: [1-9]"; then
    live_positions
    echo "a live position is still held: start the bot (it re-arms the sells) or sell by hand (hft-amm-sell) first" >&2; exit 3
  fi
}

case "$CMD" in
  status)
    echo "hot key $HOTPK: $(sol balance "$HOTPK" 2>/dev/null || echo '?')"
    systemctl is-active --quiet hft-bot 2>/dev/null && echo "hft-bot: RUNNING" || echo "hft-bot: not running"
    live_positions
    if [ -f "$POOL_FILE" ]; then
      for pk in $(python3 -c "import json;print(' '.join(json.load(open('$POOL_FILE'))))"); do
        echo "nonce $pk: $(sol balance "$pk" 2>/dev/null || echo 'absent')"
      done
    else
      echo "no $POOL_FILE"
    fi
    ;;
  nonces)
    refuse_if_busy
    need "$POOL_FILE"
    for pk in $(python3 -c "import json;print(' '.join(json.load(open('$POOL_FILE'))))"); do
      bal=$(sol balance "$pk" 2>/dev/null | awk '{print $1}')
      if [ -z "$bal" ] || [ "$bal" = "0" ]; then echo "nonce $pk: nothing to close"; continue; fi
      if [ -n "$YES" ]; then
        sol withdraw-from-nonce-account "$pk" "$HOTPK" "$bal" --nonce-authority "$HOT" --keypair "$HOT" --commitment confirmed >/dev/null
        echo "nonce $pk closed: $bal SOL back to the hot key"
      else
        echo "would run: solana withdraw-from-nonce-account $pk $HOTPK $bal --nonce-authority <hot> --keypair <hot>"
      fi
    done
    [ -n "$YES" ] || echo "(dry run: add --yes to send; then empty keys.nonce_pool in the configs)"
    ;;
  sweep)
    refuse_if_busy
    [ -n "$TO" ] || { echo "sweep needs --to <PUBKEY> (the address the SOL goes to)" >&2; exit 2; }
    python3 - "$TO" <<'PY' || { echo "--to is not a base58 public key" >&2; exit 2; }
import sys
A = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
s = sys.argv[1]; n = 0
for ch in s:
    n = n * 58 + A.index(ch)
pad = len(s) - len(s.lstrip("1"))
raise SystemExit(0 if len(n.to_bytes((n.bit_length() + 7) // 8, "big")) + pad == 32 else 1)
PY
    bal=$(sol balance "$HOTPK" | awk '{print $1}')
    echo "hot key $HOTPK holds $bal SOL; destination $TO"
    if [ -n "$YES" ]; then
      sol transfer "$TO" ALL --from "$HOT" --fee-payer "$HOT" --allow-unfunded-recipient --commitment confirmed
      echo "after: $(sol balance "$HOTPK")"
    else
      echo "would run: solana transfer $TO ALL --from <hot> --fee-payer <hot> --allow-unfunded-recipient"
      echo "(dry run: add --yes to send — check the destination above character by character first)"
    fi
    ;;
  *) echo "usage: close_out.sh status | nonces [--yes] | sweep --to <PUBKEY> [--yes]" >&2; exit 2 ;;
esac
