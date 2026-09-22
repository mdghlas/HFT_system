#!/usr/bin/env bash
# Deploys the executor ONCE and hands the upgrade authority to the cold key in the same run.
# Usage: deploy_program.sh [--yes]      — without --yes it verifies and prints the plan only.
# Costs (5,080 lamports/byte): programdata 45 + 24,576 (--max-len = 2× the ELF, room for one larger upgrade;
# `solana program extend` can add more later) → 0.1257 SOL; program account 36 B → 0.00083 SOL; ~15 write
# transactions × 5,000 lamports. The deploy buffer is consumed into programdata (no separate rent kept).
source "$(dirname "$0")/lib.sh"
YES="${1:-}"
need "$HOT"; need "$PROGRAM_KP"; need "$ELF"
sha=$(sha256sum "$ELF" | cut -c1-24)
[ "$sha" = "$ELF_SHA" ] || { echo "ELF sha256 $sha… ≠ tested $ELF_SHA… — refusing" >&2; exit 2; }
PROG=$(solana-keygen pubkey "$PROGRAM_KP"); HOTPK=$(hot_pubkey)
echo "ELF      $ELF ($(stat -c %s "$ELF") bytes, sha256 $sha… = tested build)"
echo "program  $PROG"
echo "payer    $HOTPK (balance $(sol balance "$HOTPK" | awk '{print $1}') SOL)"
echo "authority after deploy: $COLD_PUBKEY (cold, held by the user)"
if sol program show "$PROG" --keypair "$HOT" >/dev/null 2>&1; then echo "program $PROG ALREADY DEPLOYED:"; sol program show "$PROG" --keypair "$HOT"; exit 0; fi
[ "$YES" = "--yes" ] || { echo "(dry run: pass --yes to deploy)"; exit 0; }
sol program deploy "$ELF" --program-id "$PROGRAM_KP" --keypair "$HOT" --upgrade-authority "$HOT" --max-len 24576 --commitment confirmed
# the hand-over is retried until it lands: a program left with the HOT key as authority is the one
# state this script must never exit in (2026-09-22 audit)
for attempt in 1 2 3 4 5; do
  if sol program set-upgrade-authority "$PROG" --upgrade-authority "$HOT" --keypair "$HOT" --new-upgrade-authority "$COLD_PUBKEY" --skip-new-upgrade-authority-signer-check --commitment confirmed; then break; fi
  echo "set-upgrade-authority attempt $attempt failed; retrying in 10 s" >&2; sleep 10
done
echo "--- after"
sol program show "$PROG" --keypair "$HOT"
auth=$(sol program show "$PROG" --keypair "$HOT" | awk '/Authority/{print $2}')
[ "$auth" = "$COLD_PUBKEY" ] && echo "UPGRADE AUTHORITY = COLD KEY ✔" || { echo "AUTHORITY IS $auth, NOT THE COLD KEY — fix before anything else" >&2; exit 3; }
