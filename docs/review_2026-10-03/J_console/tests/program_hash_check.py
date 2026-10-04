#!/usr/bin/env python3
"""Review J, pre-live check 2: "sha256sum of pump_copy_executor.so against the on-chain program data".

The program was deployed with `--max-len 24576` (deploy/scripts/deploy_program.sh:21).  The program-data account
holds the ELF followed by zero padding up to max-len, and `solana program dump` writes that whole data region
[doc: solana CLI]. This script builds that padded image from the local ELF (no network) and shows which
comparisons pass. Run: python3 docs/review_2026-10-03/J_console/tests/program_hash_check.py
"""
import hashlib
import os
import sys

ELF = os.path.join(os.path.dirname(__file__), "../../../../program/target/deploy/pump_copy_executor.so")
MAX_LEN = 24576

elf = open(ELF, "rb").read()
dump = elf + b"\0" * (MAX_LEN - len(elf))  # what the program-data region holds after the header
h = lambda b: hashlib.sha256(b).hexdigest()

print(f"ELF {len(elf)} bytes, sha256 {h(elf)[:24]}… (lib.sh ELF_SHA = 06e7cd8712c64cfcf8c7aef0)")
tail_zeros = len(elf) - len(elf.rstrip(bytes(1)))
print(f"ELF ends in {tail_zeros} zero bytes of its own")
naive = h(dump) == h(elf)
stripped = h(dump.rstrip(b"\0")) == h(elf)
truncated = h(dump[: len(elf)]) == h(elf)
print(f"sha256(dump) == sha256(ELF)                 : {naive}   <- the spec's check as written")
print(f"sha256(dump without trailing zeros) == ELF  : {stripped}   <- solana-verify style; fails, the ELF ends in zeros")
print(f"sha256(first len(ELF) bytes of dump) == ELF : {truncated}   <- the comparison that works")
sys.exit(0 if (not naive and not stripped and truncated) else 1)
