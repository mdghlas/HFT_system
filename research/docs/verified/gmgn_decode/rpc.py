"""Tiny read-only Helius RPC helper.  The API key is read from
/home/mdghlas/pump_scorer/.env and is never printed or written anywhere.
"""
import json, os, time, urllib.request, urllib.error

def _key():
    with open("/home/mdghlas/pump_scorer/.env") as fh:
        for line in fh:
            line = line.strip()
            if line.startswith("HELIUS_API_KEY="):
                return line.split("=", 1)[1].strip().strip('"').strip("'")
    raise SystemExit("no HELIUS_API_KEY in /home/mdghlas/pump_scorer/.env")

_URL = "https://mainnet.helius-rpc.com/?api-key=" + _key()

def rpc(method, params, tries=5):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    last = None
    for a in range(tries):
        try:
            req = urllib.request.Request(_URL, data=body,
                                         headers={"Content-Type": "application/json"})
            with urllib.request.urlopen(req, timeout=60) as r:
                out = json.loads(r.read())
            if "error" in out:
                last = out["error"]
                msg = str(last)
                # transient: rate limit / node behind
                if "429" in msg or "-32005" in msg or "-32004" in msg:
                    time.sleep(0.7 * (a + 1)); continue
                return {"__error__": last}
            return out.get("result")
        except urllib.error.HTTPError as e:
            last = "HTTP %s" % e.code
            time.sleep(0.8 * (a + 1))
        except Exception as e:                      # noqa: BLE001
            last = repr(e)[:120]
            time.sleep(0.8 * (a + 1))
    return {"__error__": last}

def get_tx(sig):
    return rpc("getTransaction", [sig, {"encoding": "json",
                                        "maxSupportedTransactionVersion": 1,
                                        "commitment": "confirmed"}])

def get_block_sigs(slot):
    return rpc("getBlock", [slot, {"encoding": "json", "transactionDetails": "signatures",
                                   "rewards": False, "maxSupportedTransactionVersion": 1,
                                   "commitment": "confirmed"}])

def get_sigs_for_address(addr, limit=1000, before=None, until=None):
    cfg = {"limit": limit, "commitment": "confirmed"}
    if before: cfg["before"] = before
    if until: cfg["until"] = until
    return rpc("getSignaturesForAddress", [addr, cfg])
