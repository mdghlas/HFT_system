# getTransaction for an explicit signature list (the documented worked examples of
# bot/facts/axiom_v3.md §10.5/§11.3 and the shadow run's own discard rows).
import os, json, urllib.request, time, struct, sys
K = os.environ['HELIUS_API_KEY']
URL = f"https://mainnet.helius-rpc.com/?api-key={K}"
AX = "FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"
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
sigs = json.load(open(sys.argv[1]))
out = sys.argv[2]
calls = 0
with open(out, "w") as fo:
    for i in range(0, len(sigs), 10):
        chunk = sigs[i:i + 10]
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
            axixs = [{"i": ixi, "data_hex": b58dec(ix["data"]).hex(), "account_keys": ix["accounts"]}
                     for ixi, ix in enumerate(msg["instructions"]) if ix.get("programId") == AX]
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
                                    "is_buy": bool(b[48]), "user_hex": b[49:81].hex()})
            fo.write(json.dumps({"signature": tx["transaction"]["signatures"][0], "slot": tx["slot"],
                                 "version": tx.get("version"), "err": meta.get("err") is not None,
                                 "fee_payer": keys[0], "signers": signers,
                                 "n_loaded": len(la.get("writable", [])) + len(la.get("readonly", [])),
                                 "keys": keys, "axiom_ixs": axixs, "trade_events": evs}) + "\n")
print("calls", calls)

# Used 2026-09-19 to build `bot/tests/fixtures/axiom_v3_frames.jsonl` from the worked examples of
# `bot/facts/axiom_v3.md` §10.5 / §11.3 and from the 1-hour shadow run's own axiom/unknown rows.
# `fetch_window_keys.py` does the same over a fresh signature page.  Both keep the FULL resolved
# account list per Axiom instruction, which `fetch4.py` drops.  Key from `HELIUS_API_KEY`.
