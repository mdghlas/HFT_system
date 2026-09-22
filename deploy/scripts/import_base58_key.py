#!/usr/bin/env python3
"""Import a base58 private key (the form Phantom / Solflare export) as the bot's hot keypair file.

Run ON THE VPS, from the terminal:   python3 deploy/scripts/import_base58_key.py
- the key is typed at a hidden prompt (getpass): never echoed, never in the shell history, never in a file but the
  keypair file itself, which is written 0600 under ~/.config/hft/keys/;
- stdlib only (no pip); the 64-byte form (secret seed ‖ public key, 87–88 base58 characters) is accepted;
  a 32-byte seed is refused with a pointer to `solana-keygen recover` (use the seed PHRASE for that form);
- prints ONLY the public address, which is the one thing that leaves this machine.
"""
import getpass
import json
import os
import subprocess
import sys

ALPHABET = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
DEST = os.path.expanduser("~/.config/hft/keys/hot.json")


def b58decode(s: str) -> bytes:
    s = s.strip().encode()
    n = 0
    for ch in s:
        idx = ALPHABET.find(bytes([ch]))
        if idx < 0:
            raise ValueError("not a base58 string (bad character)")
        n = n * 58 + idx
    out = n.to_bytes((n.bit_length() + 7) // 8, "big") if n else b""
    pad = len(s) - len(s.lstrip(b"1"))
    return b"\x00" * pad + out


def main() -> int:
    if os.path.exists(DEST):
        ans = input(f"{DEST} exists. Overwrite it? [type YES] ").strip()
        if ans != "YES":
            print("kept the existing file; nothing changed")
            return 1
    try:
        raw = getpass.getpass("paste the base58 private key (hidden), then Enter: ")
    except (EOFError, KeyboardInterrupt):
        print("\naborted; nothing written")
        return 1
    try:
        key = b58decode(raw)
    except ValueError as e:
        print(f"refused: {e}; nothing written")
        return 2
    if len(key) == 32:
        print("refused: this is a 32-byte SEED, not a 64-byte keypair. Use the seed PHRASE instead:\n"
              "  solana-keygen recover 'prompt://?full-path=m/44/501/0/0' -o ~/.config/hft/keys/hot.json --force")
        return 2
    if len(key) != 64:
        print(f"refused: decoded {len(key)} bytes, a keypair is 64; nothing written")
        return 2
    os.makedirs(os.path.dirname(DEST), mode=0o700, exist_ok=True)
    os.chmod(os.path.dirname(DEST), 0o700)
    fd = os.open(DEST, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        json.dump(list(key), f)
    os.chmod(DEST, 0o600)
    del raw, key
    # the public address, from the Solana CLI, so the file is proven readable by the same tool the deploy uses
    cli = os.path.expanduser("~/.local/share/solana/install/active_release/bin/solana-keygen")
    try:
        pub = subprocess.run([cli, "pubkey", DEST], capture_output=True, text=True, check=True).stdout.strip()
    except Exception as e:  # noqa: BLE001
        print(f"written to {DEST} (0600), but solana-keygen could not read it back: {e}")
        return 3
    print(f"hot key installed at {DEST} (mode 0600)\npublic address: {pub}\n(tell the assistant this address and nothing else)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
