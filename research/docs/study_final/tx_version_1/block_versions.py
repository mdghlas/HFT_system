#!/usr/bin/env python3
"""block_versions.py -- share of transaction versions in sampled blocks, overall and for pump.fun,
including failed and successful-only. Slots are anchored on the target wallet's own signatures at each
requested hour (~/target_wallet_live/target_watch/target_sigs.jsonl) so the times are real. One
getBlock (full, maxSupportedTransactionVersion 1) per hour; a few MB each."""
import json, pathlib, urllib.request, collections, time, sys
key = next(l.split('=', 1)[1].strip().strip('"\'') for l in pathlib.Path('/home/mdghlas/pump_scorer/.env').read_text().splitlines() if l.startswith('HELIUS_API_KEY'))
URL = f"https://mainnet.helius-rpc.com/?api-key={key}"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
HOURS = sys.argv[1:] or ["2026-09-15 06:00", "2026-09-15 10:00", "2026-09-15 14:00", "2026-09-15 18:00", "2026-09-15 22:00",
                         "2026-09-16 02:00", "2026-09-16 06:00", "2026-09-16 10:00", "2026-09-16 14:00", "2026-09-16 17:00"]
def rpc(m, p):
    req = urllib.request.Request(URL, data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": m, "params": p}).encode(), headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=90) as r: return json.loads(r.read())
want = [time.mktime(time.strptime(h + " UTC", "%Y-%m-%d %H:%M %Z")) for h in HOURS]; anchor = {}
for l in open("/home/mdghlas/target_wallet_live/target_watch/target_sigs.jsonl"):
    r = json.loads(l); bt = r.get("blockTime")
    if not bt: continue
    for h, t in zip(HOURS, want):
        if bt >= t and (h not in anchor or bt < anchor[h][0]): anchor[h] = (bt, r["slot"])
tot = collections.Counter()
print("hour (UTC)         all  v1all   pump  v1pump   pump_ok  v1_ok")
for h in HOURS:
    if h not in anchor: continue
    blk = None
    for d in range(6):
        r = rpc("getBlock", [anchor[h][1] + d, {"encoding": "json", "transactionDetails": "full", "rewards": False, "maxSupportedTransactionVersion": 1}])
        if r.get("result"): blk = r["result"]; break
    if not blk: continue
    c = collections.Counter()
    for t in blk["transactions"]:
        v1 = str(t.get("version")) == "1"; ok = t["meta"].get("err") is None
        la = t["meta"].get("loadedAddresses") or {}
        pump = PUMP in list(t["transaction"]["message"]["accountKeys"]) + list(la.get("writable", [])) + list(la.get("readonly", []))
        c["all"] += 1; c["v1all"] += v1
        if pump: c["pump"] += 1; c["v1pump"] += v1; c["pump_ok"] += ok; c["v1_ok"] += (v1 and ok)
    tot.update(c)
    print(f"  {h}  {c['all']:5d}  {c['v1all']:5d}  {c['pump']:5d}  {c['v1pump']:6d}  {c['pump_ok']:7d}  {c['v1_ok']:5d}")
    time.sleep(0.4)
print("pooled:", dict(tot))
