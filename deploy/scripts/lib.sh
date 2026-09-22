# Shared by the deploy scripts. Runs ON THE VPS as user hft. Never prints a key.
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
K="$HOME/.config/hft/keys"
HOT="$K/hot.json"
PROGRAM_KP="$K/program.json"
COLD_PUBKEY="tnt9zzuWTGSUKgEhUvWuh8GFTQLYHLsrfnE795m8YPt"   # the user's cold key = upgrade authority (DECISIONS: deploy auth)
ELF="$HOME/HFT_system/program/target/deploy/pump_copy_executor.so"
ELF_SHA="06e7cd8712c64cfcf8c7aef0"                              # first 24 hex of the tested build's sha256
ENV_FILE="$HOME/HFT_system/scorer/.env"
# the RPC URL carries the key: build it here, never echo it
rpc_url() {
  local key
  key=$(grep -E '^HELIUS_API_KEY=' "$ENV_FILE" | head -1 | cut -d= -f2- | tr -d '[:space:]')
  [ -n "$key" ] || { echo "no HELIUS_API_KEY in $ENV_FILE" >&2; exit 2; }
  echo "https://mainnet.helius-rpc.com/?api-key=$key"
}
# run a solana command with the URL kept out of the visible argv (stderr may echo args on error: redact)
sol() { solana --url "$(rpc_url)" "$@" 2> >(sed -E 's/api-key=[A-Za-z0-9-]+/api-key=<redacted>/g' >&2); }
hot_pubkey() { solana-keygen pubkey "$HOT"; }
need() { [ -f "$1" ] || { echo "missing $1" >&2; exit 2; }; }
