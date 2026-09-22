# Fetch a small, bounded Axiom sample and keep the FULL resolved account list of every
# top-level Axiom instruction, so the bot's fixtures are real on-chain bytes (decision 50).
import os, json, urllib.request, time, struct, sys
K = os.environ['HELIUS_API_KEY']
URL = f"https://mainnet.helius-rpc.com/?api-key={K}"
AX = "FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
EV = "e445a52e51cb9a1d"; TRADE = "bddb7fd34ee661ee"
B58 = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
IDX = {c: i for i, c in enumerate(B58)}
def b58dec(s):
    n = 0
    for c in s: n = n * 58 + IDX[c]
    b = n.to_bytes((n.bit_length() + 7) // 8, 'big')
    return b'\0' * (len(s) - len(s.lstrip('1'))) + b
def post(body):
    req = urllib.request.Request(URL, data=json.dumps(body).encode(), headers={"Content-Type": "application/json"})
    for a in range(4):
        try: return json.load(urllib.request.urlopen(req, timeout=90))
        except Exception:
            if a == 3: raise
            time.sleep(1.5 * (a + 1))
D = sys.argv[1]
calls = 0
res = post({"jsonrpc": "2.0", "id": 1, "method": "getSignaturesForAddress", "params": [AX, {"limit": 1000}]})["result"]; calls += 1
ok = [s["signature"] for s in res if s.get("err") is None]
print("sigs", len(res), "ok", len(ok))
sel = ok[:int(sys.argv[2])]
with open(D + "/axiom_raw.jsonl", "w") as fo:
    for i in range(0, len(sel), 10):
        chunk = sel[i:i + 10]
        reqs = [{"jsonrpc": "2.0", "id": j, "method": "getTransaction",
                 "params": [s, {"encoding": "jsonParsed", "maxSupportedTransactionVersion": 1, "commitment": "confirmed"}]}
                for j, s in enumerate(chunk)]
        resp = post(reqs); calls += len(chunk)
        for r in resp:
            tx = r.get("result")
            if not tx: continue
            msg = tx["transaction"]["message"]; meta = tx["meta"]
            la = meta.get("loadedAddresses") or {}
            keys = [k["pubkey"] for k in msg["accountKeys"]]
            signers = [k["pubkey"] for k in msg["accountKeys"] if k.get("signer")]
            axixs = []
            for ixi, ix in enumerate(msg["instructions"]):
                if ix.get("programId") != AX: continue
                axixs.append({"i": ixi, "data_hex": b58dec(ix["data"]).hex(), "account_keys": ix["accounts"]})
            if not axixs: continue
            evs = []
            for g in meta.get("innerInstructions", []):
                for ii in g["instructions"]:
                    if "data" not in ii: continue
                    try: dat = b58dec(ii["data"])
                    except Exception: continue
                    if len(dat) >= 130 and dat[:8].hex() == EV and dat[8:16].hex() == TRADE:
                        b = dat[16:]
                        evs.append({"group": g["index"], "mint_hex": b[0:32].hex(),
                                    "sol_amount": struct.unpack_from('<Q', b, 32)[0],
                                    "token_amount": struct.unpack_from('<Q', b, 40)[0],
                                    "is_buy": bool(b[48]), "user_hex": b[49:81].hex(),
                                    "fee": struct.unpack_from('<Q', b, 161)[0] if len(b) >= 169 else None,
                                    "creator_fee": struct.unpack_from('<Q', b, 209)[0] if len(b) >= 217 else None})
            fo.write(json.dumps({"signature": tx["transaction"]["signatures"][0], "slot": tx["slot"],
                                 "version": tx.get("version"), "fee_payer": keys[0], "signers": signers,
                                 "n_loaded": len(la.get("writable", [])) + len(la.get("readonly", [])),
                                 "keys": keys, "axiom_ixs": axixs, "trade_events": evs}) + "\n")
print("calls", calls)
