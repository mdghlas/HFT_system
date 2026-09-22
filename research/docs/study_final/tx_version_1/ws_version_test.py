#!/usr/bin/env python3
"""ws_version_test.py [json|base64] -- what a version-0 subscriber receives for version-1 transactions.
Opens two transactionSubscribe subscriptions on one Helius Enhanced WebSocket connection (pump.fun
program, successful transactions): maxSupportedTransactionVersion 0 and 1. Counts notifications by the
transaction's version and reports what differs. Needs the `websockets` package (a venv is fine).
Run 2026-09-16: json -> the v1 notifications reach the version-0 subscriber with the version field
absent; base64 -> they reach it as `transaction: {}` (no body, no meta), which is what the scorer saw."""
import asyncio, json, pathlib, collections, time, base64, sys
import websockets
ENC = sys.argv[1] if len(sys.argv) > 1 else "base64"
key = next(l.split('=', 1)[1].strip().strip('"\'') for l in pathlib.Path('/home/mdghlas/pump_scorer/.env').read_text().splitlines() if l.startswith('HELIUS_API_KEY'))
URL = f"wss://mainnet.helius-rpc.com/?api-key={key}"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"

def shape(tx):
    enc = tx.get("transaction")
    if ENC == "json":
        return str(tx.get("version", "absent"))
    if not (isinstance(enc, list) and enc and isinstance(enc[0], str)):
        return "no-body"
    raw = base64.b64decode(enc[0])
    return f"first-byte-0x{raw[0]:02x}"

async def main():
    counts = {0: collections.Counter(), 1: collections.Counter()}; subs = {}
    async with websockets.connect(URL, max_size=2 ** 25) as ws:
        for i, mv in ((1, 0), (2, 1)):
            await ws.send(json.dumps({"jsonrpc": "2.0", "id": i, "method": "transactionSubscribe", "params": [
                {"accountInclude": [PUMP], "failed": False},
                {"commitment": "processed", "encoding": ENC, "transactionDetails": "full", "showRewards": False,
                 "maxSupportedTransactionVersion": mv}]}))
        t0 = time.time()
        while time.time() - t0 < 150:
            try: m = json.loads(await asyncio.wait_for(ws.recv(), timeout=20))
            except asyncio.TimeoutError: continue
            if "id" in m: subs[m.get("result")] = {1: 0, 2: 1}.get(m["id"]); continue
            p = m.get("params", {}); mv = subs.get(p.get("subscription"))
            if mv is None: continue
            counts[mv][shape(p.get("result", {}).get("transaction", {}))] += 1
    for mv in (0, 1):
        print(f"maxSupportedTransactionVersion={mv} ({ENC}): {dict(counts[mv])}")
asyncio.run(main())
