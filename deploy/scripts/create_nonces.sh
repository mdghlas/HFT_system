#!/usr/bin/env bash
# Creates the bot's durable-nonce pool (SPEC §6.7 / §5.1b): N nonce accounts, authority = the hot key.
# Usage: create_nonces.sh [N=4] [--yes]     — without --yes it only prints what it would do.
# Each account: 80 bytes, rent-exempt 0.00105664 SOL (5,080 lamports/byte × 208) + 5,000 fee.
# The nonce keypairs are throw-away after creation (the AUTHORITY is what matters); they stay mode 600 anyway.
source "$(dirname "$0")/lib.sh"
N="${1:-4}"; YES="${2:-}"
need "$HOT"
HOTPK=$(hot_pubkey)
mkdir -p "$K/nonces"; chmod 700 "$K/nonces"
echo "nonce pool: $N accounts, authority (hot) $HOTPK, fee payer hot"
bal=$(sol balance "$HOTPK" | awk '{print $1}')
echo "hot balance: $bal SOL (needs ≥ $(python3 -c "print(round($N*0.00105664+$N*0.000005+0.001,5))"))"
POOL=()
for i in $(seq 0 $((N-1))); do
  f="$K/nonces/nonce$i.json"
  if [ ! -f "$f" ]; then solana-keygen new --no-bip39-passphrase --silent -o "$f"; chmod 600 "$f"; fi
  pk=$(solana-keygen pubkey "$f"); POOL+=("$pk")
  if [ "$YES" = "--yes" ]; then
    if sol nonce-account "$pk" >/dev/null 2>&1; then echo "nonce$i $pk already exists"; continue; fi
    sol create-nonce-account "$f" 0.00105664 --nonce-authority "$HOTPK" --keypair "$HOT" --commitment confirmed >/dev/null
    echo "nonce$i $pk created"
  else
    echo "would create nonce$i $pk"
  fi
done
printf '%s\n' "${POOL[@]}" | python3 -c 'import json,sys; print(json.dumps([l.strip() for l in sys.stdin if l.strip()]))' > "$K/nonces/pool.json"
echo "pool pubkeys written to $K/nonces/pool.json — paste into bot config keys.nonce_pool"
[ "$YES" = "--yes" ] || echo "(dry run: pass --yes as the second argument to send)"
