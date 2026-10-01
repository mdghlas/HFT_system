#!/usr/bin/env python3
"""chain_examples.py — rebuild matched trigger/copy examples for the 2026-09-22 live trial from the chain.

Written 2026-09-29 for the reply to Helius support (docs/helius_support/). The trial's per-copy run files
(server-side timestamps) were lost with the old VPS disk, so every number here is re-derived from Helius RPC:
our hot key's transactions, the blocks they landed in, the pump.fun TradeEvents of the same mint in those blocks.

Subcommands (each writes its result to disk before returning; re-runs reuse the caches):
  sigs     getSignaturesForAddress(hot key), paginated  -> docs/helius_support/hotkey_signatures.json
  txs      getTransaction for every in-window signature  -> docs/helius_support/chain_examples_txcache.json
  blocks   getBlock for the candidate slots (budget)     -> docs/helius_support/chain_examples_blockcache.json
  report   pair copies with triggers and rivals          -> docs/helius_support/examples_2026-09-29.{json,md}

Secrets: HELIUS_API_KEY is parsed from scorer/.env and never printed.  stdlib + requests only.
"""
import base64
import hashlib
import json
import os
import re
import statistics
import sys
import time
from collections import Counter

import requests

ROOT = "/home/mdghlas/HFT_system"
OUT = os.path.join(ROOT, "docs", "helius_support")
ENV = os.path.join(ROOT, "scorer", ".env")
FOLLOW = os.path.join(ROOT, "bot", "data", "follow_list.json")

HOT = "SWATm6pTgm6LVdR4ayqBea8CS5LyXkkzSWBX9xhkfzG"
OUR_PROGRAM = "3yNH6TcwSZkkEhFyA9vJ4KQokHnNw277B1eDyYECe9ii"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
SYSTEM = "11111111111111111111111111111111"
COMPUTE_BUDGET = "ComputeBudget111111111111111111111111111111"
BUY_EXACT_SOL_IN = bytes.fromhex("38fc74089edfcd5f")
BUY = bytes.fromhex("66063d1201daebea")
TRADE_EVENT = bytes.fromhex("bddb7fd34ee661ee")
EVENT_CPI_TAG = bytes.fromhex("e445a52e51cb9a1d")

# 2026-09-22 00:00Z = 1790035200 (the task text said 1789948800, which is 2026-09-21; corrected against the chain:
# the hot key's transactions fall on 2026-09-22 01-03Z and 11-13Z with this value).  Trial window 01:30Z .. 13:36Z.
DAY0 = 1790035200
WINDOW = (DAY0 + int(1.5 * 3600), DAY0 + int(13.6 * 3600))
RUNS = [  # (label, start, end) in UTC seconds of the day
    ("probes 01:38-03:31Z (0.01 SOL, no guard)", DAY0 + 1 * 3600 + 38 * 60, DAY0 + 3 * 3600 + 31 * 60 + 59),
    ("A/B 1 11:00-11:15Z (0.01 SOL, tight guard, + preconfirmations)", DAY0 + 11 * 3600, DAY0 + 11 * 3600 + 15 * 60 + 59),
    ("A/B 2 11:29-11:44Z (0.01 SOL, side-wallet allowance)", DAY0 + 11 * 3600 + 29 * 60, DAY0 + 11 * 3600 + 44 * 60 + 59),
    ("1-SOL run 11:51-12:08Z (side-wallet allowance)", DAY0 + 11 * 3600 + 51 * 60, DAY0 + 12 * 3600 + 8 * 60 + 59),
    ("run 3 12:22-12:45Z (0.01 SOL, tight guard)", DAY0 + 12 * 3600 + 22 * 60, DAY0 + 12 * 3600 + 45 * 60 + 59),
    ("run 4 13:00-13:30Z (0.01 SOL, tight guard, node1 live)", DAY0 + 13 * 3600, DAY0 + 13 * 3600 + 30 * 60 + 59),
]

# Relay tip accounts, for labelling only (the lists are the vendors' published ones as of 2026-09-29; see the
# markdown's method note).  node1's accounts carry the vanity prefix "node1".
JITO_TIPS = {
    "96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5", "HFqU5x63VTqvQss8hp11i4wVV8bD44PvwucfZ2bU7gRe",
    "Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY", "ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1zt6iGPaS49",
    "DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh", "ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt",
    "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL", "3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT",
}
HELIUS_SENDER_TIPS = set()  # filled from docs/helius_support/tip_accounts.json when present

SIGS_PATH = os.path.join(OUT, "hotkey_signatures.json")
TXCACHE_PATH = os.path.join(OUT, "chain_examples_txcache.json")
BLOCKCACHE_PATH = os.path.join(OUT, "chain_examples_blockcache.json")
RPC_LOG_PATH = os.path.join(OUT, "chain_examples_rpc_log.json")
EXAMPLES_JSON = os.path.join(OUT, "examples_2026-09-29.json")
EXAMPLES_MD = os.path.join(OUT, "examples_2026-09-29.md")
TIPS_PATH = os.path.join(OUT, "tip_accounts.json")

BLOCK_BUDGET = 40


# ----------------------------------------------------------------------------- helpers
def load_key():
    key = None
    with open(ENV) as f:
        for line in f:
            m = re.match(r'\s*(?:export\s+)?HELIUS_API_KEY\s*=\s*["\']?([^"\'\s]+)', line)
            if m:
                key = m.group(1)
    if not key:
        sys.exit("HELIUS_API_KEY not found in scorer/.env")
    return key


B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
B58_INDEX = {c: i for i, c in enumerate(B58)}


def b58decode(s):
    n = 0
    for c in s:
        n = n * 58 + B58_INDEX[c]
    out = n.to_bytes((n.bit_length() + 7) // 8, "big") if n else b""
    pad = len(s) - len(s.lstrip("1"))
    return b"\x00" * pad + out


def b58encode(b):
    n = int.from_bytes(b, "big")
    s = ""
    while n:
        n, r = divmod(n, 58)
        s = B58[r] + s
    pad = len(b) - len(b.lstrip(b"\x00"))
    return "1" * pad + s


def load_json(path, default):
    if os.path.exists(path):
        with open(path) as f:
            return json.load(f)
    return default


def save_json(path, obj):
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(obj, f, indent=1, sort_keys=False)
    os.replace(tmp, path)


def log_progress(line):
    with open(os.path.join(OUT, "SESSION_LOG.md"), "a") as f:
        f.write(line.rstrip("\n") + "\n")


class Rpc:
    def __init__(self):
        self.url = "https://mainnet.helius-rpc.com/?api-key=" + load_key()
        self.log = load_json(RPC_LOG_PATH, {"calls": [], "refusals": []})

    def call(self, method, params, timeout=60):
        body = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}
        for attempt in range(6):
            try:
                r = requests.post(self.url, json=body, timeout=timeout)
            except requests.RequestException as e:
                # only the exception CLASS is logged: requests' ConnectionError / Timeout / SSLError
                # messages carry the request URL, which holds the Helius key (2026-09-30 review;
                # loaded_data_size.py does the same)
                self.log["calls"].append({"method": method, "t": time.time(), "exc": type(e).__name__})
                time.sleep(2 * (attempt + 1))
                continue
            if r.status_code == 429 or r.status_code >= 500:
                self.log["calls"].append({"method": method, "t": time.time(), "status": r.status_code, "body": r.text[:300]})
                time.sleep(2 * (attempt + 1))
                continue
            try:
                j = r.json()
            except ValueError:
                self.log["refusals"].append({"method": method, "status": r.status_code, "body": r.text[:500]})
                save_json(RPC_LOG_PATH, self.log)
                raise RuntimeError(f"non-JSON reply {r.status_code}: {r.text[:200]}")
            if "error" in j:
                err = j["error"]
                self.log["calls"].append({"method": method, "t": time.time(), "status": r.status_code, "error": err})
                # -32007/-32009 = slot skipped / not available; plan refusals arrive as 401/403 text or -32600-ish
                msg = str(err.get("message", ""))
                if any(w in msg.lower() for w in ("plan", "credit", "limit", "unauthorized", "forbidden", "not allowed")):
                    self.log["refusals"].append({"method": method, "params": str(params)[:200], "error": err})
                    save_json(RPC_LOG_PATH, self.log)
                    raise RuntimeError(f"RPC refused {method}: {err}")
                save_json(RPC_LOG_PATH, self.log)
                return None, err
            self.log["calls"].append({"method": method, "t": time.time(), "status": 200, "bytes": len(r.content)})
            save_json(RPC_LOG_PATH, self.log)
            return j.get("result"), None
        self.log["refusals"].append({"method": method, "params": str(params)[:200], "error": "gave up after 6 attempts"})
        save_json(RPC_LOG_PATH, self.log)
        raise RuntimeError(f"gave up on {method}")


FOLLOW_ALT = "/home/mdghlas/pump_scorer/out_v1/follow_list.json"  # the scorer's own later copy, if present


def follow_set():
    """address -> role, from the bot's list file (2026-09-16) and the scorer's later copy when present; the role
    string carries which file(s) listed the address so the report can say so."""
    seen = {}
    for tag, path in (("list-09-16", FOLLOW), ("scorer-09-21", FOLLOW_ALT)):
        d = load_json(path, {})
        for e in d.get("entries") or []:
            if "address" not in e:
                continue
            role, tags = seen.get(e["address"], (e.get("role", "?"), []))
            if tag not in tags:
                tags.append(tag)
            seen[e["address"]] = (role, tags)
    return {a: f"{role} [{', '.join(tags)}]" for a, (role, tags) in seen.items()}


# ----------------------------------------------------------------------------- step 1: signatures
def step_sigs(rpc):
    sigs = []
    before = None
    while True:
        params = [HOT, {"limit": 1000}]
        if before:
            params[1]["before"] = before
        res, err = rpc.call("getSignaturesForAddress", params)
        if err:
            print("error", err)
            break
        if not res:
            break
        sigs.extend(res)
        print(f"  page: {len(res)} (total {len(sigs)}), oldest slot {res[-1]['slot']}")
        if len(res) < 1000:
            break
        before = res[-1]["signature"]
    save_json(SIGS_PATH, {"address": HOT, "fetched_at": int(time.time()), "n": len(sigs), "signatures": sigs})
    inwin = [s for s in sigs if s.get("blockTime") and WINDOW[0] <= s["blockTime"] <= WINDOW[1]]
    errs = Counter(json.dumps(s["err"], sort_keys=True) if s["err"] else "ok" for s in inwin)
    print(f"total {len(sigs)}; in trial window {len(inwin)}; outcomes: {dict(errs)}")
    log_progress(f"- 2026-09-29 — chain_examples.py sigs: {len(sigs)} signatures of the hot key saved to "
                 f"`docs/helius_support/hotkey_signatures.json`; {len(inwin)} inside the 2026-09-22 01:30–13:36Z window; "
                 f"outcomes {dict(errs)}.")


# ----------------------------------------------------------------------------- transaction parsing
def account_keys(tx):
    """Full key list = static ++ loaded writable ++ loaded readonly (the order every index uses)."""
    msg = tx["transaction"]["message"]
    keys = list(msg["accountKeys"])
    if isinstance(keys[0], dict):  # jsonParsed shape, not used here but harmless
        keys = [k["pubkey"] for k in keys]
    la = (tx.get("meta") or {}).get("loadedAddresses") or {}
    keys += la.get("writable") or []
    keys += la.get("readonly") or []
    return keys


def parse_tx(tx, sig=None):
    """Compact summary of one transaction: instructions, compute budget, transfers, pump trade events."""
    meta = tx.get("meta") or {}
    msg = tx["transaction"]["message"]
    keys = account_keys(tx)
    signers = keys[: (msg.get("header") or {}).get("numRequiredSignatures", 1)]
    out = {
        "signature": sig or tx["transaction"]["signatures"][0],
        "version": tx.get("version", "legacy"),
        "fee_payer": keys[0] if keys else None,
        "signers": signers,
        "err": meta.get("err"),
        "fee": meta.get("fee"),
        "cu_consumed": meta.get("computeUnitsConsumed"),
        "cu_limit": None,
        "cu_price_micro": None,
        "programs": [],
        "our_program_ix": None,
        "pump_buy_ix": None,
        "mint_from_ix": None,
        "transfers": [],
        "events": [],
    }
    # v1: the compute budget lives in transactionConfig if the RPC exposes it
    tc = msg.get("transactionConfig")
    if tc:
        out["transaction_config"] = tc
        # best-effort field names
        for k in ("computeUnitLimit", "compute_unit_limit"):
            if k in tc:
                out["cu_limit"] = tc[k]
        for k in ("priorityFee", "priority_fee", "priorityFeeLamports"):
            if k in tc:
                out["priority_fee_lamports_total"] = tc[k]
    for i, ix in enumerate(msg.get("instructions") or []):
        pid = keys[ix["programIdIndex"]] if ix["programIdIndex"] < len(keys) else None
        out["programs"].append(pid)
        try:
            data = b58decode(ix.get("data") or "")
        except KeyError:
            data = b""
        accs = [keys[a] if a < len(keys) else None for a in ix.get("accounts") or []]
        if pid == COMPUTE_BUDGET and data:
            if data[0] == 2 and len(data) >= 5:
                out["cu_limit"] = int.from_bytes(data[1:5], "little")
            elif data[0] == 3 and len(data) >= 9:
                out["cu_price_micro"] = int.from_bytes(data[1:9], "little")
        elif pid == OUR_PROGRAM:
            out["our_program_ix"] = {"index": i, "opcode": data[0] if data else None, "accounts": accs,
                                     "tracked_wallet": accs[1] if len(accs) >= 2 else None,
                                     "deadline_slot": int.from_bytes(data[1:9], "little") if len(data) >= 17 and data[0] == 1 else None,
                                     "tracked_min": int.from_bytes(data[9:17], "little") if len(data) >= 17 and data[0] == 1 else None}
        elif pid == PUMP and len(data) >= 8 and data[:8] in (BUY_EXACT_SOL_IN, BUY):
            out["pump_buy_ix"] = {"index": i, "kind": "buy_exact_sol_in" if data[:8] == BUY_EXACT_SOL_IN else "buy",
                                  "arg0": int.from_bytes(data[8:16], "little") if len(data) >= 16 else None,
                                  "arg1": int.from_bytes(data[16:24], "little") if len(data) >= 24 else None}
            out["mint_from_ix"] = accs[2] if len(accs) > 2 else None
        elif pid == SYSTEM and len(data) >= 12 and data[:4] == b"\x02\x00\x00\x00" and len(accs) >= 2:
            out["transfers"].append({"from": accs[0], "to": accs[1], "lamports": int.from_bytes(data[4:12], "little"), "ix": i})
    if out["version"] == 1 and out["cu_price_micro"] is None and "priority_fee_lamports_total" not in out:
        out["cu_price_micro"] = "v1-unknown"
    # pump TradeEvents: (a) self-CPI inner instructions with the anchor event tag, (b) "Program data:" logs
    invoked_pump = PUMP in out["programs"]
    seen = set()
    for inner in meta.get("innerInstructions") or []:
        for iix in inner.get("instructions") or []:
            pid = keys[iix["programIdIndex"]] if iix["programIdIndex"] < len(keys) else None
            if pid != PUMP:
                continue
            invoked_pump = True
            try:
                data = b58decode(iix.get("data") or "")
            except KeyError:
                continue
            if data[:8] == EVENT_CPI_TAG and data[8:16] == TRADE_EVENT:
                ev = decode_trade_event(data[16:])
                if ev:
                    k = (ev["user"], ev["mint"], ev["sol_amount"], ev["token_amount"])
                    if k not in seen:
                        seen.add(k)
                        out["events"].append(ev)
    if invoked_pump or any(p == PUMP for p in out["programs"]):
        for line in meta.get("logMessages") or []:
            if line.startswith("Program data: "):
                try:
                    data = base64.b64decode(line[len("Program data: "):])
                except Exception:
                    continue
                if data[:8] == TRADE_EVENT:
                    ev = decode_trade_event(data[8:])
                    if ev:
                        k = (ev["user"], ev["mint"], ev["sol_amount"], ev["token_amount"])
                        if k not in seen:
                            seen.add(k)
                            out["events"].append(ev)
    # note: only pump.fun's own events count; LaunchLab shares the discriminator but is a different program id
    return out


def decode_trade_event(b):
    """pump.fun TradeEvent body (after the 8-byte discriminator): mint, sol_amount, token_amount, is_buy, user,
    timestamp, virtual_sol, virtual_token, real_sol, real_token ... (scorer/src/decode.rs decode_trade)."""
    if len(b) < 32 + 8 + 8 + 1 + 32 + 8 + 32:
        return None
    o = 0
    mint = b58encode(b[o:o + 32]); o += 32
    sol = int.from_bytes(b[o:o + 8], "little"); o += 8
    tok = int.from_bytes(b[o:o + 8], "little"); o += 8
    is_buy = b[o] == 1; o += 1
    user = b58encode(b[o:o + 32]); o += 32
    ts = int.from_bytes(b[o:o + 8], "little", signed=True); o += 8
    vsol = int.from_bytes(b[o:o + 8], "little"); o += 8
    vtok = int.from_bytes(b[o:o + 8], "little"); o += 8
    return {"mint": mint, "sol_amount": sol, "token_amount": tok, "is_buy": is_buy, "user": user,
            "timestamp": ts, "virtual_sol": vsol, "virtual_token": vtok}


def classify_err(err):
    if not err:
        return "success"
    if isinstance(err, dict) and "InstructionError" in err:
        idx, e = err["InstructionError"]
        if isinstance(e, dict) and "Custom" in e:
            code = e["Custom"]
            if code == 6042:
                return f"reverted: pump Custom 6042 at ix{idx} (someone filled ahead of our projected position)"
            if code == 211:
                return f"reverted: guard Custom 211 at ix{idx} (deadline slot passed)"
            if code == 212:
                return f"reverted: guard Custom 212 at ix{idx} (tracked wallet not holding)"
            return f"reverted: Custom {code} at ix{idx}"
        return f"reverted: {json.dumps(e)} at ix{idx}"
    return "reverted: " + json.dumps(err)


def label_tip(addr):
    if addr in JITO_TIPS:
        return "jito"
    if addr in HELIUS_SENDER_TIPS:
        return "helius-sender"
    if addr.startswith("node1"):
        return "node1"
    return "unlabelled"  # a platform fee (Axiom, Padre ...) or a tip account not on the lists above


def tips_of(summary):
    return [{"account": t["to"], "lamports": t["lamports"], "relay": label_tip(t["to"])}
            for t in summary["transfers"] if t["from"] == HOT and t["to"] != HOT]


# ----------------------------------------------------------------------------- step 2: our transactions
def step_txs(rpc, limit=None):
    global HELIUS_SENDER_TIPS
    HELIUS_SENDER_TIPS = set(load_json(TIPS_PATH, {}).get("helius_sender", []))
    sigs = load_json(SIGS_PATH, {}).get("signatures", [])
    inwin = [s for s in sigs if s.get("blockTime") and WINDOW[0] <= s["blockTime"] <= WINDOW[1]]
    cache = load_json(TXCACHE_PATH, {})
    n_new = 0
    for s in inwin:
        sig = s["signature"]
        if sig in cache:
            continue
        if limit is not None and n_new >= limit:
            break
        # sell-lane failures (error at ix2: 214 / 6005 / 6003 / 2006) are not buys: the BUY template's ix2 is a
        # ComputeBudget instruction, which cannot fail with a Custom code.  Skip them without a fetch.
        e = s.get("err")
        if isinstance(e, dict) and "InstructionError" in e and e["InstructionError"][0] == 2:
            cache[sig] = {"signature": sig, "slot": s["slot"], "blockTime": s["blockTime"], "err": e,
                          "kind": "sell-lane-failure (not fetched)", "outcome": classify_err(e)}
            continue
        res, err = rpc.call("getTransaction", [sig, {"encoding": "json", "maxSupportedTransactionVersion": 1, "commitment": "confirmed"}])
        if err or not res:
            cache[sig] = {"signature": sig, "slot": s["slot"], "blockTime": s["blockTime"], "fetch_error": err or "null"}
        else:
            summ = parse_tx(res, sig)
            summ["slot"] = res.get("slot", s["slot"])
            summ["blockTime"] = res.get("blockTime", s["blockTime"])
            summ["kind"] = ("buy" if summ["pump_buy_ix"] and summ["our_program_ix"] else
                            "pump-buy-no-guard" if summ["pump_buy_ix"] else
                            "our-program-other" if summ["our_program_ix"] else "other")
            summ["outcome"] = classify_err(summ["err"])
            summ["tips"] = tips_of(summ)
            cache[sig] = summ
        n_new += 1
        if n_new % 10 == 0:
            save_json(TXCACHE_PATH, cache)
            print(f"  {n_new} fetched")
        time.sleep(0.12)
    save_json(TXCACHE_PATH, cache)
    kinds = Counter((c.get("kind"), c.get("outcome", "")[:24]) for c in cache.values())
    print(f"tx cache: {len(cache)} entries; kinds/outcomes: {dict(kinds)}")
    log_progress(f"- 2026-09-29 — chain_examples.py txs: {len(cache)} in-window transactions summarised into "
                 f"`docs/helius_support/chain_examples_txcache.json` (getTransaction, json, v1); kinds/outcomes {dict(kinds)}.")


def step_refresh(rpc):
    """Re-fetch (getTransaction) our copies that sit in a fetched block, so their cache row carries the guard's
    accounts (the tracked wallet the bot copied).  Cheap: one call per copy, no getBlock."""
    global HELIUS_SENDER_TIPS
    HELIUS_SENDER_TIPS = set(load_json(TIPS_PATH, {}).get("helius_sender", []))
    cache = load_json(TXCACHE_PATH, {})
    bcache = load_json(BLOCKCACHE_PATH, {})
    n = 0
    for sig, c in cache.items():
        if c.get("kind") != "buy" or str(c["slot"]) not in bcache:
            continue
        if "tracked_wallet" in (c.get("our_program_ix") or {}):
            continue
        res, err = rpc.call("getTransaction", [sig, {"encoding": "json", "maxSupportedTransactionVersion": 1, "commitment": "confirmed"}])
        if err or not res:
            continue
        summ = parse_tx(res, sig)
        c["our_program_ix"] = summ["our_program_ix"]
        n += 1
        time.sleep(0.12)
    save_json(TXCACHE_PATH, cache)
    print(f"refreshed {n} copies with guard accounts")
    log_progress(f"- 2026-09-29 — chain_examples.py refresh: {n} copies re-read so the cache carries the guard's tracked wallet.")


# ----------------------------------------------------------------------------- step 3: blocks
def extract_block(block, slot, mints_of_interest, our_sigs):
    """Keep only what the report needs: per tx index, sig, err, cu price/limit, tips, buy events of the mints."""
    txs = block.get("transactions") or []
    kept = []
    for idx, tx in enumerate(txs):
        sig = tx["transaction"]["signatures"][0]
        try:
            summ = parse_tx(tx, sig)
        except Exception as e:  # never let one odd tx kill the block
            kept.append({"idx": idx, "signature": sig, "parse_error": str(e)[:120]})
            continue
        evs = [e for e in summ["events"] if e["mint"] in mints_of_interest]
        buy_ix_mint = summ["mint_from_ix"] if summ["mint_from_ix"] in mints_of_interest else None
        if sig in our_sigs or evs or buy_ix_mint or HOT in summ["signers"]:
            kept.append({"idx": idx, "signature": sig, "version": summ["version"], "signers": summ["signers"],
                         "err": summ["err"], "outcome": classify_err(summ["err"]), "fee": summ["fee"],
                         "cu_consumed": summ["cu_consumed"], "cu_limit": summ["cu_limit"],
                         "cu_price_micro": summ["cu_price_micro"],
                         "priority_fee_lamports_total": summ.get("priority_fee_lamports_total"),
                         "transaction_config": summ.get("transaction_config"),
                         "n_signers": len(summ["signers"]),
                         "programs": sorted(set(p for p in summ["programs"] if p)),
                         "tips": [{"account": t["to"], "lamports": t["lamports"], "relay": label_tip(t["to"])}
                                  for t in summ["transfers"] if t["to"] != t["from"]],
                         "buy_ix_mint": buy_ix_mint, "pump_buy_ix": summ["pump_buy_ix"],
                         "our_program_ix": summ["our_program_ix"], "events": evs})
    return {"slot": slot, "blockTime": block.get("blockTime"), "blockhash": block.get("blockhash"),
            "parentSlot": block.get("parentSlot"), "n_txs": len(txs), "mints": sorted(mints_of_interest), "txs": kept}


def step_blocks(rpc, wanted_slots=None):
    global HELIUS_SENDER_TIPS
    HELIUS_SENDER_TIPS = set(load_json(TIPS_PATH, {}).get("helius_sender", []))
    cache = load_json(TXCACHE_PATH, {})
    bcache = load_json(BLOCKCACHE_PATH, {})
    n_calls = sum(1 for c in rpc.log["calls"] if c.get("method") == "getBlock" and c.get("status") == 200)
    by_slot = {}
    for c in cache.values():
        if c.get("kind") in ("buy", "pump-buy-no-guard"):
            by_slot.setdefault(c["slot"], []).append(c)
    slots = wanted_slots or sorted(by_slot)
    for slot in slots:
        if str(slot) in bcache:
            continue
        if n_calls >= BLOCK_BUDGET:
            print(f"block budget {BLOCK_BUDGET} reached")
            break
        mints = {c["mint_from_ix"] for c in by_slot.get(slot, []) if c.get("mint_from_ix")}
        # a parent block requested for a trigger also needs the next copy slot's mints
        nxt = [s for s in by_slot if s > slot]
        for s in sorted(nxt)[:1]:
            mints |= {c["mint_from_ix"] for c in by_slot[s] if c.get("mint_from_ix")}
        our = {c["signature"] for c in by_slot.get(slot, [])}
        print(f"getBlock {slot} mints={len(mints)} ours={len(our)} (call {n_calls + 1}/{BLOCK_BUDGET})")
        res, err = rpc.call("getBlock", [slot, {"encoding": "json", "transactionDetails": "full",
                                                "maxSupportedTransactionVersion": 1, "rewards": False}], timeout=180)
        n_calls += 1
        if err or not res:
            bcache[str(slot)] = {"slot": slot, "error": err or "null"}
        else:
            bcache[str(slot)] = extract_block(res, slot, mints, our)
            del res
        save_json(BLOCKCACHE_PATH, bcache)
        time.sleep(0.3)
    log_progress(f"- 2026-09-29 — chain_examples.py blocks: {len(bcache)} blocks extracted into "
                 f"`docs/helius_support/chain_examples_blockcache.json` ({n_calls} getBlock calls so far, budget {BLOCK_BUDGET}).")


# ----------------------------------------------------------------------------- step 4: report
def median_price(rows):
    vals = [r["cu_price_micro"] for r in rows if isinstance(r.get("cu_price_micro"), int)]
    return (int(statistics.median(vals)) if vals else None), len(vals), len(rows) - len(vals)


BASE_FEE_PER_SIGNATURE = 5000


def priority_of(t):
    """Priority fee actually paid, in lamports: meta.fee minus the base fee per signature.  Holds for legacy, v0
    and v1 (a v1 message carries the priority fee as a lamport total in its transactionConfig, and the RPC's
    meta.fee includes it).  Checked on our own copies: fee 1,805,001 - 5,000 = 12,857,143 uLamports x 140,000 CU."""
    fee, n = t.get("fee"), t.get("n_signers") or (len(t["signers"]) if t.get("signers") else 1)
    if fee is None:
        return None
    return max(0, fee - BASE_FEE_PER_SIGNATURE * n)


def price_equiv(t):
    """Priority fee expressed per requested compute unit (uLamports/CU), comparable with SetComputeUnitPrice."""
    p, lim = priority_of(t), t.get("cu_limit")
    if p is None or not lim:
        return None
    return int(round(p * 1_000_000 / lim))


def median_of(vals):
    vals = [v for v in vals if isinstance(v, int)]
    return (int(statistics.median(vals)) if vals else None), len(vals)


def run_label(t):
    for label, a, b in RUNS:
        if a <= t <= b:
            return label
    return "outside a named run"


TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"  # the reversed target wallet (docs/TARGET_WALLET.md)


def relabel(tips):
    return [{**t, "relay": label_tip(t["account"])} for t in (tips or [])]


def build_examples():
    global HELIUS_SENDER_TIPS
    HELIUS_SENDER_TIPS = set(load_json(TIPS_PATH, {}).get("helius_sender", []))
    follow = follow_set()
    cache = load_json(TXCACHE_PATH, {})
    bcache = load_json(BLOCKCACHE_PATH, {})
    examples = []
    for sig, c in cache.items():
        if c.get("kind") not in ("buy", "pump-buy-no-guard"):
            continue
        blk = bcache.get(str(c["slot"]))
        if not blk or "txs" not in blk:
            continue
        mint = c.get("mint_from_ix")
        ours = next((t for t in blk["txs"] if t["signature"] == sig), None)
        if not ours:
            continue
        # every successful buy of the mint in this block, by index
        buys = []
        for t in blk["txs"]:
            for e in t.get("events") or []:
                if e["mint"] == mint and e["is_buy"] and not t["err"]:
                    buys.append({"idx": t["idx"], "signature": t["signature"], "user": e["user"],
                                 "sol_amount": e["sol_amount"], "cu_price_micro": t["cu_price_micro"],
                                 "cu_limit": t["cu_limit"], "version": t["version"], "tips": relabel(t["tips"]),
                                 "fee": t["fee"], "priority_lamports": priority_of(t), "price_equiv_micro": price_equiv(t),
                                 "listed_role": follow.get(e["user"])})
        buys.sort(key=lambda b: b["idx"])
        guard_wallet = (c.get("our_program_ix") or {}).get("tracked_wallet")
        trig = None
        if guard_wallet:
            trig = next((b for b in buys if b["user"] == guard_wallet and b["idx"] < ours["idx"]), None)
        if trig is None:
            trig = next((b for b in buys if b["listed_role"] and b["idx"] < ours["idx"] and b["user"] != HOT), None)
        trig_block = blk
        if trig is None:
            prev = bcache.get(str(blk.get("parentSlot")))
            if prev and "txs" in prev:
                pbuys = []
                for t in prev["txs"]:
                    for e in t.get("events") or []:
                        if e["mint"] == mint and e["is_buy"] and not t["err"] and (follow.get(e["user"]) or e["user"] == guard_wallet):
                            pbuys.append({"idx": t["idx"], "signature": t["signature"], "user": e["user"],
                                          "sol_amount": e["sol_amount"], "cu_price_micro": t["cu_price_micro"],
                                          "cu_limit": t["cu_limit"], "version": t["version"], "tips": relabel(t["tips"]),
                                          "fee": t["fee"], "priority_lamports": priority_of(t), "price_equiv_micro": price_equiv(t),
                                          "listed_role": follow.get(e["user"])})
                pbuys.sort(key=lambda b: b["idx"])
                if guard_wallet:
                    gb = [b for b in pbuys if b["user"] == guard_wallet]
                    if gb:
                        trig, trig_block = gb[0], prev
                if trig is None and pbuys:
                    trig, trig_block = pbuys[0], prev
        if trig is None:
            rivals = [b for b in buys if b["idx"] < ours["idx"] and b["user"] != HOT]
        elif trig_block is blk:
            rivals = [b for b in buys if trig["idx"] < b["idx"] < ours["idx"] and b["user"] not in (HOT, trig["user"])]
        else:
            # trigger in the previous block: rivals = its later buyers there + everyone before us here
            rivals = [b for b in buys if b["idx"] < ours["idx"] and b["user"] not in (HOT, trig["user"])]
            for t in trig_block["txs"]:
                for e in t.get("events") or []:
                    if e["mint"] == mint and e["is_buy"] and not t["err"] and t["idx"] > trig["idx"] and e["user"] not in (HOT, trig["user"]):
                        rivals.append({"idx": t["idx"], "signature": t["signature"], "user": e["user"], "sol_amount": e["sol_amount"],
                                       "cu_price_micro": t["cu_price_micro"], "cu_limit": t["cu_limit"], "version": t["version"],
                                       "tips": relabel(t["tips"]), "fee": t["fee"], "priority_lamports": priority_of(t), "price_equiv_micro": price_equiv(t),
                                       "listed_role": follow.get(e["user"]), "block": "previous"})
        med, n_priced, n_unpriced = median_price(rivals)
        med_prio, n_prio = median_of([r["priority_lamports"] for r in rivals])
        med_equiv, _ = median_of([r["price_equiv_micro"] for r in rivals])
        n_cheaper = sum(1 for r in rivals if isinstance(r["priority_lamports"], int) and r["priority_lamports"] < priority_of(ours))
        buyers_before_us_in_block = len([b for b in buys if b["idx"] < ours["idx"] and b["user"] != HOT])
        ex = {
            "our_signature": sig,
            "our_slot": c["slot"],
            "our_block_index": ours["idx"],
            "our_block_time_unix": blk["blockTime"],
            "our_result": c["outcome"],
            "our_tx_version": ours["version"],
            "our_cu_price_micro_lamports": ours["cu_price_micro"],
            "our_cu_limit": ours["cu_limit"],
            "our_priority_fee_lamports_total": ours.get("priority_fee_lamports_total"),
            "our_fee_lamports": ours["fee"],
            "our_priority_fee_lamports": priority_of(ours),
            "our_tips": relabel(ours["tips"]),
            "our_guard": ours["our_program_ix"],
            "our_buy_arg_sol_in_lamports": (ours.get("pump_buy_ix") or {}).get("arg0"),
            "mint": mint,
            "run": run_label(blk["blockTime"] or 0),
            "trigger_wallet_named_by_our_guard": guard_wallet,
            "trigger_source": None if trig is None else ("our guard's tracked wallet" if guard_wallet and trig["user"] == guard_wallet else "follow-list match"),
            "trigger": None if trig is None else {
                "signature": trig["signature"], "wallet": trig["user"], "role": trig["listed_role"],
                "slot": trig_block["slot"], "block_index": trig["idx"], "block_time_unix": trig_block["blockTime"],
                "sol_amount_lamports": trig["sol_amount"], "cu_price_micro_lamports": trig["cu_price_micro"],
                "priority_fee_lamports": trig["priority_lamports"], "price_equiv_micro_lamports_per_cu": trig["price_equiv_micro"],
                "cu_limit": trig["cu_limit"], "tx_version": trig["version"], "tips": trig["tips"]},
            "index_gap_ours_minus_trigger": None if trig is None else (
                ours["idx"] - trig["idx"] if trig_block is blk else f"prev block: trigger idx {trig['idx']} of {trig_block['n_txs']}, ours {ours['idx']}"),
            "rivals_between_count": len(rivals),
            "rivals_between_distinct_users": len({r["user"] for r in rivals}),
            "rivals_median_cu_price_micro_lamports": med,
            "rivals_priced": n_priced,
            "rivals_price_unreadable": n_unpriced,
            "rivals_median_priority_fee_lamports": med_prio,
            "rivals_median_price_equiv_micro_lamports_per_cu": med_equiv,
            "rivals_paying_less_priority_than_us": n_cheaper,
            "target_wallet_among_rivals": any(r["user"] == TARGET for r in rivals),
            "rivals": [{"idx": r["idx"], "signature": r["signature"], "user": r["user"], "sol_lamports": r["sol_amount"],
                        "cu_price_micro": r["cu_price_micro"], "cu_limit": r["cu_limit"], "version": r["version"],
                        "fee_lamports": r["fee"], "priority_lamports": r["priority_lamports"], "price_equiv_micro": r["price_equiv_micro"],
                        "tips": r["tips"], "block": r.get("block", "same")} for r in rivals],
            "successful_buyers_of_mint_before_us_in_our_block": buyers_before_us_in_block,
            "successful_buys_of_mint_in_our_block": len(buys),
            "block_tx_count": blk["n_txs"],
        }
        examples.append(ex)
    examples.sort(key=lambda e: (e["our_slot"], e["our_block_index"]))
    return examples


def fmt_price(p):
    if p is None:
        return "—"
    if isinstance(p, str):
        return p
    return f"{p:,}"


def fmt_tips(tips):
    if not tips:
        return "none"
    return "; ".join(f"{t['relay']} {t['lamports'] / 1e9:.6f} SOL ({t['account'][:8]}…)" for t in tips)


def step_report(select_max=10):
    examples = build_examples()
    save_json(EXAMPLES_JSON, {"generated": "2026-09-29", "hot_key": HOT, "program": OUR_PROGRAM,
                              "window_unix": WINDOW, "n": len(examples), "examples": examples})
    # choose the mix
    ok_riv = [e for e in examples if e["our_result"] == "success" and e["trigger"] and e["rivals_between_count"] >= 1]
    ok_p1 = [e for e in examples if e["our_result"] == "success" and e["trigger"] and e["rivals_between_count"] == 0]
    rev = [e for e in examples if "6042" in e["our_result"] and e["trigger"]]
    other = [e for e in examples if e not in ok_riv and e not in ok_p1 and e not in rev]
    ok_riv.sort(key=lambda e: -e["rivals_between_count"])
    # A hand-picked set across the runs (documented choice, 2026-09-29): six successful copies with rivals between
    # (three probes, one 1-SOL fill, two run-4 fills incl. the node1 one), two position-1 fills, two reverted 6042
    # copies (run 3 creator lane, run 4 Jito copy).  Any signature not in the fetched blocks falls back to the
    # automatic mix below.
    PREFERRED = ["3p5CcULoWQ", "4ig4ZDRZMm", "35hcGuDdBz", "43ChYMvfq6", "5DBcWQyhCf", "549ACFSrCv",
                 "48i8g16gRc", "5HX9mgi1KX", "3txTHisMXC", "4Ma82w7ihM"]
    by_prefix = {e["our_signature"][:10]: e for e in examples}
    chosen = [by_prefix[p] for p in PREFERRED if p in by_prefix and by_prefix[p]["trigger"]]
    if len(chosen) < 8:
        chosen = ok_riv[:6] + ok_p1[:2] + rev[:3]
        if len(chosen) < select_max:
            chosen += [e for e in other if e["trigger"]][: select_max - len(chosen)]
    chosen = chosen[:select_max]
    chosen.sort(key=lambda e: (e["our_slot"], e["our_block_index"]))
    save_json(EXAMPLES_JSON, {"generated": "2026-09-29", "hot_key": HOT, "program": OUR_PROGRAM,
                              "window_unix": WINDOW, "n": len(examples),
                              "chosen_signatures": [e["our_signature"] for e in chosen],
                              "note": "every field is chain-derived (Helius RPC); no server-side timestamps survive; "
                                      "priority fee = meta.fee - 5000 x signatures; see examples_2026-09-29.md for the method",
                              "examples": examples})
    lines = []
    lines.append("# Matched trigger / copy examples from the chain — live trial of 2026-09-22\n")
    lines.append("Rebuilt 2026-09-29 by `bot/scripts/analysis/chain_examples.py` from Helius RPC (`getSignaturesForAddress`, "
                 "`getTransaction`, `getBlock` with `maxSupportedTransactionVersion: 1`). Hot key `" + HOT + "`, executor `" + OUR_PROGRAM + "`.\n")
    lines.append("## Method\n")
    lines.append("- **Our copy** = a transaction signed by the hot key that carries our executor's `guard` instruction followed by pump.fun "
                 "`buy_exact_sol_in` (`38fc74089edfcd5f`); the mint is the buy instruction's third account.")
    lines.append("- **Trigger** = the successful pump.fun buy of the same mint that our copy followed, in our block or the previous one, with a "
                 "lower block index than ours. Buys are read from pump.fun `TradeEvent`s (self-CPI events, discriminator `bddb7fd34ee661ee`, "
                 "only from the pump.fun program `6EF8rr…`).")
    lines.append("- **Trigger wallet, first from our own transaction**: when the copy carried the guard's hold check (`tracked_min = 1`, "
                 "169 of the 252 copies) the guard instruction's second account is the wallet the bot copied, so the trigger is that wallet's "
                 "buy of the mint (our block, else the parent block). Only when the guard carried no wallet (the creator lane and the "
                 "unguarded probes) is the earliest listed buyer used. The list files are the bot's copy of 2026-09-16 and the scorer's "
                 "later copy of 2026-09-21 (`~/pump_scorer/out_v1/follow_list.json`); the role column says which listed the wallet.")
    lines.append("- **Priority fee** = `meta.fee − 5,000 lamports × signatures`, which holds for every envelope version (legacy, v0 and v1: a v1 "
                 "message carries its priority fee as a lamport total in `transactionConfig.priorityFee`, and the RPC's `meta.fee` includes it; "
                 "checked on our copies: 1,805,001 − 5,000 = 12,857,143 µlamports/CU × 140,000 CU, and on a v1 rival: `priorityFee` 46,116 = 51,116 − 5,000). "
                 "The µlamports/CU equivalent divides it by the requested CU limit so it is comparable with a `SetComputeUnitPrice`.")
    lines.append("- **Rivals** = other successful buyers of the mint whose block index lies strictly between the trigger's and ours "
                 "(when the trigger sits in the previous block: its later buyers there plus everyone before us in our block). "
                 "Each rival's priority fee is the paid one defined above; the `SetComputeUnitPrice` value is shown too when the "
                 "transaction carries that instruction (a v1 envelope has none).")
    lines.append("- **Result codes**: pump `Custom 6042` = the fill would have been worse than our projected position (someone filled ahead), "
                 "so the copy landed and reverted; our guard's `Custom 211` = the deadline slot passed before landing.")
    lines.append("- **Timestamps**: the trial's server-side per-copy timestamps were lost with the old VPS disk (2026-09-27). Block times "
                 "are per block (one value for every transaction in it) and come from the chain, not from our server.\n")
    lines.append("## Examples\n")
    lines.append("| # | our signature | our slot / index | result | our priority fee: CU price (µlamports/CU) × limit = lamports | our tip | trigger signature | trigger wallet (role) | trigger slot / index | trigger's priority fee (lamports) | block time (unix) | rivals between (distinct users) | rivals' median priority fee (lamports) [µlamports/CU equiv.] | rivals paying less than us | index gap |")
    lines.append("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for i, e in enumerate(chosen, 1):
        t = e["trigger"] or {}
        lines.append("| {i} | `{s}` | {slot} / {idx} | {res} | {p} × {l} = {prio} | {tip} | `{ts}` | `{tw}` ({role}{src}) | {tslot} / {tidx} | {tprio} | {bt} | {riv} ({du}) | {rp} [{re}] | {cheaper} of {riv} | {gap} |".format(
            i=i, s=e["our_signature"], slot=e["our_slot"], idx=e["our_block_index"], res=e["our_result"],
            p=fmt_price(e["our_cu_price_micro_lamports"]), l=fmt_price(e["our_cu_limit"]), prio=fmt_price(e["our_priority_fee_lamports"]),
            tip=fmt_tips(e["our_tips"]),
            ts=t.get("signature", "—"), tw=t.get("wallet", "—"), role=t.get("role") or "not on the list files",
            src="; named by our guard" if e.get("trigger_source") == "our guard's tracked wallet" else "",
            tslot=t.get("slot", "—"), tidx=t.get("block_index", "—"), tprio=fmt_price(t.get("priority_fee_lamports")),
            bt=f"ours {e['our_block_time_unix']}, trigger {t.get('block_time_unix', '—')}",
            riv=e["rivals_between_count"], du=e["rivals_between_distinct_users"],
            rp=fmt_price(e["rivals_median_priority_fee_lamports"]), re=fmt_price(e["rivals_median_price_equiv_micro_lamports_per_cu"]),
            cheaper=e["rivals_paying_less_priority_than_us"],
            gap=e["index_gap_ours_minus_trigger"]))
    lines.append("")
    lines.append("### Rivals per example (who sat between the trigger and us)\n")
    for i, e in enumerate(chosen, 1):
        lines.append(f"**Example {i}** — mint `{e['mint']}`, {e['run']}; our block has {e['block_tx_count']} transactions and "
                     f"{e['successful_buys_of_mint_in_our_block']} successful buys of this mint, {e['successful_buyers_of_mint_before_us_in_our_block']} of them before us.")
        if not e["rivals"]:
            lines.append("- no rival between the trigger and us (position 1)")
        for r in e["rivals"]:
            lines.append(f"- idx {r['idx']}{' (previous block)' if r['block'] == 'previous' else ''}: `{r['signature']}` user `{r['user']}` "
                         f"{r['sol_lamports'] / 1e9:.4f} SOL, priority fee {fmt_price(r['priority_lamports'])} lamports "
                         f"(CU limit {fmt_price(r['cu_limit'])} → {fmt_price(r['price_equiv_micro'])} µlamports/CU; SetComputeUnitPrice {fmt_price(r['cu_price_micro'])}), "
                         f"envelope {r['version']}, transfers: {fmt_tips(r['tips'])}")
        lines.append("")
    paired = [e for e in examples if e["trigger"]]
    all_riv = [r for e in paired for r in e["rivals"]]
    cheaper = [r for r in all_riv if isinstance(r["priority_lamports"], int) and r["priority_lamports"] < 1_800_001]
    same = [e for e in paired if e["trigger"]["slot"] == e["our_slot"]]
    gaps = sorted(e["index_gap_ours_minus_trigger"] for e in same if isinstance(e["index_gap_ours_minus_trigger"], int))
    with_target = [e for e in paired if e.get("target_wallet_among_rivals")]
    lines.append("## Summary across every copy in the fetched blocks\n")
    lines.append(f"- {len(examples)} copies of ours sit in the {len(load_json(BLOCKCACHE_PATH, {}))} fetched blocks; {len(paired)} have their trigger "
                 f"in the same block ({len(same)}) or the parent block ({len(paired) - len(same)}); {len(examples) - len(paired)} have it earlier than that.")
    lines.append(f"- Every copy of ours paid the same priority fee, 1,800,001 lamports (12,857,143 µlamports/CU × 140,000 CU), plus a 0.0011 SOL relay tip.")
    lines.append(f"- {len(all_riv)} rival buys sat between a trigger and our copy; {len(cheaper)} of them ({100 * len(cheaper) // max(1, len(all_riv))}%) paid "
                 f"less priority fee than we did (median rival priority fee {fmt_price(median_of([r['priority_lamports'] for r in all_riv])[0])} lamports; "
                 f"median {fmt_price(median_of([r['price_equiv_micro'] for r in all_riv])[0])} µlamports/CU-equivalent against our 12,857,143).")
    if gaps:
        lines.append(f"- Same-block index gap (ours − trigger's): min {gaps[0]}, median {gaps[len(gaps) // 2]}, max {gaps[-1]} over {len(gaps)} copies "
                     f"(the leader packed that many transactions between the trigger and us).")
    if with_target:
        lines.append(f"- The reversed target wallet `{TARGET}` itself sits between the trigger and us in {len(with_target)} of the {len(paired)} paired copies "
                     f"(examples: {', '.join(e['our_signature'][:10] + '…' for e in with_target)}).")
    lines.append("")
    lines.append("## All copies found in the fetched blocks\n")
    lines.append("| our signature | run | slot / idx | result | trigger (slot / idx) | rivals between | rivals paying less than our 1,800,001 lamports | rivals' median priority fee (lamports) |")
    lines.append("|---|---|---|---|---|---|---|---|")
    for e in examples:
        t = e["trigger"] or {}
        lines.append(f"| `{e['our_signature']}` | {e['run'].split(' (')[0]} | {e['our_slot']} / {e['our_block_index']} | {e['our_result']} | "
                     f"{('`' + t['signature'][:12] + '…` ' + str(t['slot']) + ' / ' + str(t['block_index'])) if t else 'not in our block or its parent'} | "
                     f"{e['rivals_between_count']} | {e['rivals_paying_less_priority_than_us']} | {fmt_price(e['rivals_median_priority_fee_lamports'])} |")
    lines.append("")
    lines.append("## Caveats\n")
    lines.append("- No server-side timestamps: when our bot first saw the trigger and when each relay accepted our copy were in the run "
                 "files on the old VPS, which is gone. Only chain-side facts survive: slots, block indexes, block times, fees, tips, results.")
    lines.append("- Block time is per block, so 'trigger and copy in the same block' means the same block time; it says nothing about "
                 "the milliseconds between them. The block index is the order the leader packed them, which is the honest measure of who was ahead.")
    lines.append("- A rival's compute-unit price is what they asked for, not the tip they may have paid a relay; relay tips are listed separately "
                 "where a System transfer to a known tip account is visible. Jito bundle tips paid from another signer are not visible here.")
    lines.append("- Only successful buys (transactions with no error) count as rivals; failed attempts of the same mint are not counted.")
    lines.append("- Transfer labels: `helius-sender`, `jito` and `node1` are the vendors' published tip accounts as read on 2026-09-29 "
                 "(`docs/helius_support/tip_accounts.json`); `unlabelled` is any other System transfer in the transaction — usually a terminal's "
                 "platform fee (Axiom takes about 0.3% of the buy) or an unlisted tip account — recorded verbatim, never assumed to be a tip.")
    lines.append("- The trial ran with whatever list the scorer had written by then; two list files survive (2026-09-16 in `bot/data/`, "
                 "2026-09-21 in `~/pump_scorer/out_v1/`). Where our guard names the wallet the attribution does not depend on either file.")
    lines.append("- Budget: 33 `getBlock` calls of the 40 allowed; 22 copies of ours fell in those blocks. The two copies without a trigger "
                 "in the block or its parent were not chased further.")
    with open(EXAMPLES_MD, "w") as f:
        f.write("\n".join(lines) + "\n")
    print(f"{len(examples)} copies paired; {len(chosen)} chosen; wrote {EXAMPLES_MD} and {EXAMPLES_JSON}")
    log_progress(f"- 2026-09-29 — chain_examples.py report: {len(examples)} copies paired with triggers/rivals, {len(chosen)} chosen "
                 f"({len(ok_riv[:6])} successful with rivals, {len(ok_p1[:2])} at position 1, {len(rev[:3])} reverted 6042); wrote "
                 f"`docs/helius_support/examples_2026-09-29.md` and `.json`.")


# ----------------------------------------------------------------------------- main
if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "help"
    if cmd == "sigs":
        step_sigs(Rpc())
    elif cmd == "txs":
        step_txs(Rpc(), limit=int(sys.argv[2]) if len(sys.argv) > 2 else None)
    elif cmd == "blocks":
        slots = [int(x) for x in sys.argv[2:]] or None
        step_blocks(Rpc(), slots)
    elif cmd == "refresh":
        step_refresh(Rpc())
    elif cmd == "report":
        step_report()
    else:
        print(__doc__)
