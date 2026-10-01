#!/usr/bin/env python3
"""loaded_data_size.py — how many bytes of account data one of OUR landed pump.fun transactions loads.

Written 2026-09-30 for step 3B (bot/plan_2026-09-30/S3_transaction_guard_parity.md section 1.4): the v1 envelope
carries `loaded_accounts_data_size_limit` in its TransactionConfig and Agave charges the cost model
`ceil(limit / 32 KiB) x 8` CU for it (64 MiB when a legacy transaction sets nothing = 16,384 CU of "cost"
that lowers the transaction's priority per lamport).  The engine key `landing.loaded_data_limit_buy` is set
from this script's `recommended` value; the derivation is written next to the key.

How the size is counted [doc: SIMD-0186, agave account_loader.rs — the implementer's reading, the harness is the
arbiter]: every distinct account key of the message counts `data_len + 64`; every executable account owned by the
upgradeable loader adds its programdata account's `data_len + 64`; an account that does not exist (the seeded token
account before the transaction creates it, an empty tip account) counts 0 + 64.  Programdata of a program that is
only referenced and never invoked may or may not be charged — this script charges it, which can only over-count,
and the limit only has to be at or above the truth.

Steps per signature (3 RPC calls, cached under bot/out/analysis/loaded_data/):
  1. getTransaction(sig, json, maxSupportedTransactionVersion 1) -> the static keys + meta.loadedAddresses
  2. getMultipleAccounts(keys, base64, dataSlice {0, 0})       -> owner, executable, space per key (no data moved)
  3. getMultipleAccounts(programdata PDAs of every upgradeable program among them) -> their space

Output: bot/plan_2026-09-30/loaded_data_size.{json,md} — per signature: the per-account table sorted by size,
`plain` (sum of data), `simd186` (the rule above), `recommended` = ceil((simd186 + MARGIN) / 32 KiB) x 32 KiB and its
cost in CU; per token program the largest `simd186` seen; the other program's total by swapping the token program
(Tokenkeg <-> TokenzQd, seeded account 165 <-> 182) when only one program was measured; OUR programdata length.

Secrets: HELIUS_API_KEY is parsed from scorer/.env and never printed (errors print their type only, never the URL).
stdlib + requests only.  Usage:
  python3 loaded_data_size.py                      # the trial buys of docs/helius_support/examples_2026-09-29.json,
                                                   # until one Token-2022 buy and one legacy-Token buy are measured,
                                                   # plus one landed sell of ours from the tx cache
  python3 loaded_data_size.py --sig <sig> [--sig ...]   # explicit signatures
  python3 loaded_data_size.py --all                 # every example buy (20 x 3 calls)
"""
import argparse
import hashlib
import json
import math
import os
import re
import sys
import time

import requests

ROOT = "/home/mdghlas/HFT_system"
ENV = os.path.join(ROOT, "scorer", ".env")
EXAMPLES = os.path.join(ROOT, "docs", "helius_support", "examples_2026-09-29.json")
TXCACHE = os.path.join(ROOT, "docs", "helius_support", "chain_examples_txcache.json")
CACHE_DIR = os.path.join(ROOT, "bot", "out", "analysis", "loaded_data")
OUT_JSON = os.path.join(ROOT, "bot", "plan_2026-09-30", "loaded_data_size.json")
OUT_MD = os.path.join(ROOT, "bot", "plan_2026-09-30", "loaded_data_size.md")

HOT = "SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG"
OUR_PROGRAM = "3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
TOKEN = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
TOKEN22 = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb"
UPGRADEABLE_LOADER = "BPFLoaderUpgradeab1e11111111111111111111111"
SYSTEM = "11111111111111111111111111111111"

BASE_SIZE = 64  # SIMD-0186 TRANSACTION_ACCOUNT_BASE_SIZE, per loaded account and per programdata
STEP = 32 * 1024  # the cost model's granule: ceil(limit / 32 KiB) x 8 CU
COST_PER_STEP = 8
MARGIN = 64 * 1024  # two cost steps (16 CU) above the measured sum: absorbs a Global / FeeConfig extension
SEEDED = {TOKEN: 165, TOKEN22: 182}  # the seeded token account's size per program (wire::seeded_space)

# ---------------------------------------------------------------- secrets


def load_key():
    key = None
    try:
        with open(ENV) as f:
            for line in f:
                m = re.match(r'\s*(?:export\s+)?HELIUS_API_KEY\s*=\s*["\']?([^"\'\s]+)', line)
                if m:
                    key = m.group(1)
    except OSError as e:
        sys.exit(f"cannot read scorer/.env: {type(e).__name__}")
    if not key:
        sys.exit("HELIUS_API_KEY not found in scorer/.env")
    return key


# ---------------------------------------------------------------- base58 + PDA (stdlib)

B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
B58_INDEX = {c: i for i, c in enumerate(B58)}


def b58decode(s):
    n = 0
    for c in s:
        n = n * 58 + B58_INDEX[c]
    raw = n.to_bytes((n.bit_length() + 7) // 8, "big") if n else b""
    pad = len(s) - len(s.lstrip("1"))
    return b"\x00" * pad + raw


def b58encode(b):
    n = int.from_bytes(b, "big")
    out = ""
    while n:
        n, r = divmod(n, 58)
        out = B58[r] + out
    pad = len(b) - len(b.lstrip(b"\x00"))
    return "1" * pad + out


# ed25519 curve check for find_program_address (a PDA must be OFF the curve)
_P = 2**255 - 19
_D = (-121665 * pow(121666, _P - 2, _P)) % _P


def _on_curve(pk32):
    y = int.from_bytes(pk32, "little") & ((1 << 255) - 1)
    if y >= _P:
        return False
    y2 = y * y % _P
    u = (y2 - 1) % _P
    v = (_D * y2 + 1) % _P
    x2 = u * pow(v, _P - 2, _P) % _P
    x = pow(x2, (_P + 3) // 8, _P)
    if (x * x - x2) % _P != 0:
        x = x * pow(2, (_P - 1) // 4, _P) % _P
    return (x * x - x2) % _P == 0


def find_program_address(seeds, program_id):
    pid = b58decode(program_id)
    for bump in range(255, -1, -1):
        h = hashlib.sha256(b"".join(seeds) + bytes([bump]) + pid + b"ProgramDerivedAddress").digest()
        if not _on_curve(h):
            return b58encode(h)
    raise RuntimeError("no bump")


def programdata_address(program_id):
    return find_program_address([b58decode(program_id)], UPGRADEABLE_LOADER)


# ---------------------------------------------------------------- RPC with a disk cache


class Rpc:
    def __init__(self, key):
        self.url = f"https://mainnet.helius-rpc.com/?api-key={key}"
        self.calls = 0
        os.makedirs(CACHE_DIR, exist_ok=True)

    def call(self, method, params, cache_name):
        path = os.path.join(CACHE_DIR, cache_name + ".json")
        if os.path.exists(path):
            with open(path) as f:
                return json.load(f)
        body = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}
        for attempt in range(4):
            try:
                r = requests.post(self.url, json=body, timeout=30)
                self.calls += 1
                if r.status_code == 429:
                    time.sleep(2.0 * (attempt + 1))
                    continue
                j = r.json()
            except Exception as e:  # never print the exception text: requests includes the URL
                print(f"  rpc {method}: {type(e).__name__} (attempt {attempt + 1})", file=sys.stderr)
                time.sleep(1.5)
                continue
            if "error" in j:
                err = j["error"]
                sys.exit(f"rpc {method} error {err.get('code')}: {str(err.get('message'))[:120]}")
            res = j.get("result")
            with open(path, "w") as f:
                json.dump(res, f)
            return res
        sys.exit(f"rpc {method}: gave up after 4 attempts")

    def transaction(self, sig):
        return self.call("getTransaction", [sig, {"encoding": "json", "maxSupportedTransactionVersion": 1, "commitment": "confirmed"}], f"tx_{sig}")

    def accounts_space(self, keys):
        """{key: (owner, executable, space) | None} — dataSlice 0 moves no bytes; `space` is the data length."""
        out = {}
        for i in range(0, len(keys), 100):
            chunk = keys[i:i + 100]
            name = "acc_" + hashlib.sha256(",".join(chunk).encode()).hexdigest()[:24]
            res = self.call("getMultipleAccounts", [chunk, {"encoding": "base64", "dataSlice": {"offset": 0, "length": 0}, "commitment": "confirmed"}], name)
            vals = (res or {}).get("value") or []
            for k, v in zip(chunk, vals):
                if v is None:
                    out[k] = None
                else:
                    space = v.get("space")
                    if space is None:
                        sys.exit(f"getMultipleAccounts returned no `space` for {k}: an older RPC; re-run without dataSlice")
                    out[k] = (v.get("owner"), bool(v.get("executable")), int(space))
        return out


# ---------------------------------------------------------------- the measurement


def measure(rpc, sig):
    tx = rpc.transaction(sig)
    if not tx:
        return {"signature": sig, "error": "transaction not found"}
    msg = tx["transaction"]["message"]
    keys = list(msg["accountKeys"])
    loaded = (tx.get("meta") or {}).get("loadedAddresses") or {}
    keys += list(loaded.get("writable") or []) + list(loaded.get("readonly") or [])
    distinct = list(dict.fromkeys(keys))
    spaces = rpc.accounts_space(distinct)
    programs = [k for k, v in spaces.items() if v and v[1] and v[0] == UPGRADEABLE_LOADER]
    pdata = {p: programdata_address(p) for p in programs}
    pdata_spaces = rpc.accounts_space(list(pdata.values())) if pdata else {}
    rows = []
    plain = 0
    simd = 0
    token_program = None
    mint = None
    for k in distinct:
        v = spaces[k]
        owner, executable, space = (v if v else ("<absent>", False, 0))
        note = ""
        if k in (TOKEN, TOKEN22):
            token_program = k
        if k == PUMP:
            note = "pump.fun program"
        elif k == OUR_PROGRAM:
            note = "our executor program"
        elif v is None:
            note = "absent at read time (created in the transaction, or empty)"
        rows.append({"key": k, "owner": owner, "executable": executable, "bytes": space, "counted": space + BASE_SIZE, "note": note})
        plain += space
        simd += space + BASE_SIZE
    for p, addr in pdata.items():
        v = pdata_spaces.get(addr)
        space = v[2] if v else 0
        rows.append({"key": addr, "owner": UPGRADEABLE_LOADER, "executable": False, "bytes": space, "counted": space + BASE_SIZE, "note": f"programdata of {p}"})
        plain += space
        simd += space + BASE_SIZE
    rows.sort(key=lambda r: -r["bytes"])
    # the mint: the account the buy instruction names at index 2 of its 16/18 keys is not decoded here; the
    # examples file carries the mint, and the token program is the message's own (Tokenkeg / TokenzQd)
    recommended = math.ceil((simd + MARGIN) / STEP) * STEP
    our_programdata = next((r["bytes"] for r in rows if r["note"] == f"programdata of {OUR_PROGRAM}"), None)
    meta = tx.get("meta") or {}
    return {
        "signature": sig,
        "slot": tx.get("slot"),
        "version": tx.get("version"),
        "err": meta.get("err"),
        "cu_consumed": meta.get("computeUnitsConsumed"),
        "token_program": token_program,
        "distinct_keys": len(distinct),
        "upgradeable_programs": programs,
        "plain_bytes": plain,
        "simd186_bytes": simd,
        "recommended_limit": recommended,
        "recommended_cost_cu": math.ceil(recommended / STEP) * COST_PER_STEP,
        "legacy_default_cost_cu": math.ceil(64 * 1024 * 1024 / STEP) * COST_PER_STEP,
        "our_programdata_bytes": our_programdata,
        "accounts": rows,
    }


def swap_program(rpc, m, to_program):
    """The other token program's total: the source program and its programdata leave the sum, the destination
    program's account (and its programdata when it is upgradeable) enter it, and the ATA changes 165 <-> 182.
    The mint is kept as measured (pump's Token-2022 mints carry extensions; a legacy mint is 82 B): swapping
    FROM Token-2022 over-counts a legacy coin by that extension, which is the safe side."""
    from_program = m["token_program"]
    if from_program is None or from_program == to_program:
        return None
    by_key = {r["key"]: r for r in m["accounts"]}
    simd = m["simd186_bytes"]
    # the program account itself
    simd -= by_key[from_program]["counted"]
    # its programdata, when it has one (Token-2022 is upgradeable; Tokenkeg is a BPF Loader 2 program)
    for r in m["accounts"]:
        if r["note"] == f"programdata of {from_program}":
            simd -= r["counted"]
    # the seeded account (created in the transaction: 0 at load) — no change; but the associated bonding
    # curve token account and the mint differ in size between the programs: 165 vs 182 for the ATA, the mint
    # 82 vs 82 + extensions (pump's Token-2022 mints carry metadata; kept as measured — an under-count for
    # Token-2022 when swapping FROM legacy, which the margin must cover)
    delta_ata = SEEDED[to_program] - SEEDED[from_program]
    simd += delta_ata
    # the destination program's own account, and its programdata when the upgradeable loader owns it
    dest = rpc.accounts_space([to_program]).get(to_program)
    dest_bytes = dest[2] if dest else 0
    simd += dest_bytes + BASE_SIZE
    dest_pdata = 0
    if dest and dest[0] == UPGRADEABLE_LOADER:
        addr = programdata_address(to_program)
        v = rpc.accounts_space([addr]).get(addr)
        dest_pdata = v[2] if v else 0
        simd += dest_pdata + BASE_SIZE
    return {"from": from_program, "to": to_program, "simd186_bytes_estimate": simd, "dest_program_bytes": dest_bytes, "dest_programdata_bytes": dest_pdata, "ata_delta": delta_ata,
            "note": "estimate, no landed transaction of ours on this program exists (0 of 252 trial buys): source program + programdata out, destination program (+ programdata) in, ATA 165<->182, mint kept as measured"}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--sig", action="append", default=[])
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--no-sell", action="store_true")
    args = ap.parse_args()
    rpc = Rpc(load_key())

    buys = []
    if args.sig:
        buys = args.sig
    else:
        with open(EXAMPLES) as f:
            ex = json.load(f)
        buys = list(dict.fromkeys(e["our_signature"] for e in ex["examples"] if e.get("our_result") == "success"))
    sells = []
    if not args.sig and not args.no_sell and os.path.exists(TXCACHE):
        with open(TXCACHE) as f:
            txc = json.load(f)
        for sig, t in txc.items():
            if t.get("fee_payer") == HOT and t.get("err") is None and t.get("kind") == "our-program-other":
                op = (t.get("our_program_ix") or {}).get("opcode")
                if op == 2:
                    sells.append(sig)
        sells = sells[:1]

    results = {"buys": [], "sells": []}
    seen = {}
    for sig in buys:
        if not args.all and len(seen) == 2:
            break
        m = measure(rpc, sig)
        if "error" in m:
            print(f"{sig[:12]}: {m['error']}")
            continue
        tp = m["token_program"]
        print(f"buy {sig[:12]} slot {m['slot']} {m['version']} token_program {('Token-2022' if tp == TOKEN22 else 'Token' if tp == TOKEN else tp)} "
              f"keys {m['distinct_keys']} plain {m['plain_bytes']:,} simd186 {m['simd186_bytes']:,} recommended {m['recommended_limit']:,} "
              f"({m['recommended_cost_cu']} CU of cost vs {m['legacy_default_cost_cu']} at 64 MiB)")
        if not args.all and tp in seen:
            continue  # only the first of each program is kept unless --all
        seen[tp] = m
        results["buys"].append(m)
    for sig in sells:
        m = measure(rpc, sig)
        if "error" in m:
            continue
        print(f"sell {sig[:12]} slot {m['slot']} token_program {m['token_program']} keys {m['distinct_keys']} simd186 {m['simd186_bytes']:,} recommended {m['recommended_limit']:,}")
        results["sells"].append(m)

    # per token program: the largest simd186 seen among the buys, and the swap estimate for the other
    per_program = {}
    for m in results["buys"]:
        tp = m["token_program"]
        if tp and (tp not in per_program or m["simd186_bytes"] > per_program[tp]["simd186_bytes"]):
            per_program[tp] = {"simd186_bytes": m["simd186_bytes"], "recommended_limit": m["recommended_limit"], "recommended_cost_cu": m["recommended_cost_cu"], "signature": m["signature"], "measured": True}
    for want in (TOKEN, TOKEN22):
        if want not in per_program and results["buys"]:
            src = max(results["buys"], key=lambda m: m["simd186_bytes"])
            sw = swap_program(rpc, src, want)
            if sw:
                lim = math.ceil((sw["simd186_bytes_estimate"] + MARGIN) / STEP) * STEP
                per_program[want] = {"simd186_bytes": sw["simd186_bytes_estimate"], "recommended_limit": lim, "recommended_cost_cu": math.ceil(lim / STEP) * COST_PER_STEP, "measured": False, "swap": sw}
    sells_per_program = {}
    for m in results["sells"]:
        tp = m["token_program"]
        if tp:
            sells_per_program[tp] = {"simd186_bytes": m["simd186_bytes"], "recommended_limit": m["recommended_limit"], "recommended_cost_cu": m["recommended_cost_cu"], "signature": m["signature"], "measured": True}
    for want in (TOKEN, TOKEN22):
        if want not in sells_per_program and results["sells"]:
            src = max(results["sells"], key=lambda m: m["simd186_bytes"])
            sw = swap_program(rpc, src, want)
            if sw:
                sells_per_program[want] = {"simd186_bytes": sw["simd186_bytes_estimate"], "recommended_limit": math.ceil((sw["simd186_bytes_estimate"] + MARGIN) / STEP) * STEP, "recommended_cost_cu": math.ceil(math.ceil((sw["simd186_bytes_estimate"] + MARGIN) / STEP) * STEP / STEP) * COST_PER_STEP, "measured": False, "swap": sw}

    out = {
        "written": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "method": "SIMD-0186 reading: sum over distinct keys of (data_len + 64) + sum over upgradeable-loader programs of (programdata_len + 64); absent account = 64; recommended = ceil((sum + 65536) / 32768) x 32768; cost = ceil(limit / 32768) x 8 CU",
        "margin_bytes": MARGIN,
        "step_bytes": STEP,
        "rpc_calls": rpc.calls,
        "buy_per_token_program": {("Token-2022" if k == TOKEN22 else "Token" if k == TOKEN else k): v for k, v in per_program.items()},
        "sell_per_token_program": {("Token-2022" if k == TOKEN22 else "Token" if k == TOKEN else k): v for k, v in sells_per_program.items()},
        "our_programdata_bytes": next((m["our_programdata_bytes"] for m in results["buys"] + results["sells"] if m.get("our_programdata_bytes")), None),
        "buys": results["buys"],
        "sells": results["sells"],
    }
    os.makedirs(os.path.dirname(OUT_JSON), exist_ok=True)
    with open(OUT_JSON, "w") as f:
        json.dump(out, f, indent=1)
    with open(OUT_MD, "w") as f:
        f.write("# loaded_accounts_data_size — measured on our landed trial transactions (2026-09-30)\n\n")
        f.write(f"Method: {out['method']}.  RPC calls this run: {rpc.calls} (the rest from the cache).\n\n")
        f.write("| kind | signature | slot | token program | keys | plain bytes | SIMD-186 bytes | recommended limit | cost CU |\n|---|---|---|---|---|---|---|---|---|\n")
        for kind, lst in (("buy", results["buys"]), ("sell", results["sells"])):
            for m in lst:
                tp = "Token-2022" if m["token_program"] == TOKEN22 else "Token" if m["token_program"] == TOKEN else str(m["token_program"])
                f.write(f"| {kind} | `{m['signature'][:16]}…` | {m['slot']} | {tp} | {m['distinct_keys']} | {m['plain_bytes']:,} | {m['simd186_bytes']:,} | {m['recommended_limit']:,} | {m['recommended_cost_cu']} |\n")
        f.write("\nPer token program (buys): " + json.dumps(out["buy_per_token_program"], indent=1) + "\n\n")
        f.write("Per token program (sells): " + json.dumps(out["sell_per_token_program"], indent=1) + "\n\n")
        f.write(f"Our programdata: {out['our_programdata_bytes']} bytes (the harness's LiteSVM fixture carries none — plan S3 section 1.1).\n\n")
        for kind, lst in (("buy", results["buys"]), ("sell", results["sells"])):
            for m in lst:
                f.write(f"\n## {kind} `{m['signature']}`\n\n| account | owner | exec | bytes | counted | note |\n|---|---|---|---|---|---|\n")
                for r in m["accounts"]:
                    f.write(f"| `{r['key']}` | `{r['owner'][:12]}…` | {'y' if r['executable'] else ''} | {r['bytes']:,} | {r['counted']:,} | {r['note']} |\n")
    print(f"wrote {OUT_JSON} and {OUT_MD} ({rpc.calls} RPC calls)")


if __name__ == "__main__":
    main()
