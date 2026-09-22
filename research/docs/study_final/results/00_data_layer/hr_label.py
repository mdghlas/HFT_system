#!/usr/bin/env python3
"""Holder-reward labels from chain (PRE_REGISTRATION.md section 4.2): for every pump.fun SOL coin whose row
carries no is_holder_reward label, read byte 124 of its BondingCurve account (PDA ["bonding-curve", mint]
under 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P) with getMultipleAccounts, 100 per call, under a credit
ledger. Validates first on coins the rows already label (both the PDA and the byte). Never prints the key."""
import gzip, csv, json, os, sys, hashlib, time, urllib.request, collections, random
D = os.path.dirname(os.path.abspath(__file__))
csv.field_size_limit(1 << 26)
MARKS = json.load(open(os.path.join(D, "slot_marks.json")))
WFROM = MARKS["window_from"]["slot"]; HR_START = MARKS["hr_start"]["slot"]; HR_FIX = MARKS["hr_fix"]["slot"]
ZERO = "11111111111111111111111111111111"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
IDX = {c: i for i, c in enumerate(B58)}
P = 2 ** 255 - 19
DCONST = (-121665 * pow(121666, P - 2, P)) % P
I_SQRT = pow(2, (P - 1) // 4, P)

def b58d(s):
    n = 0
    for c in s: n = n * 58 + IDX[c]
    b = n.to_bytes(32, "big") if n else b""
    pad = len(s) - len(s.lstrip("1"))
    return b"\x00" * pad + b.lstrip(b"\x00") if len(b"\x00" * pad + b.lstrip(b"\x00")) == 32 else (b"\x00" * pad + b.lstrip(b"\x00")).rjust(32, b"\x00")

def b58e(b):
    n = int.from_bytes(b, "big"); s = ""
    while n: n, r = divmod(n, 58); s = B58[r] + s
    return "1" * (len(b) - len(b.lstrip(b"\x00"))) + s

def on_curve(b):
    y = int.from_bytes(b, "little") & ((1 << 255) - 1)
    if y >= P: return False
    u = (y * y - 1) % P; v = (DCONST * y * y + 1) % P
    x2 = (u * pow(v, P - 2, P)) % P
    x = pow(x2, (P + 3) // 8, P)
    if (x * x - x2) % P != 0:
        x = (x * I_SQRT) % P
        if (x * x - x2) % P != 0: return False
    return True

def pda(mint):
    prog = b58d(PUMP); ms = b58d(mint)
    for bump in range(255, -1, -1):
        h = hashlib.sha256(b"bonding-curve" + ms + bytes([bump]) + prog + b"ProgramDerivedAddress").digest()
        if not on_curve(h): return b58e(h)
    return None

def rpc(key, method, params):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    req = urllib.request.Request("https://mainnet.helius-rpc.com/?api-key=" + key, data=body, headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode())

def main():
    key = None
    for line in open("/home/mdghlas/pump_scorer/.env"):
        if line.startswith("HELIUS_API_KEY="): key = line.strip().split("=", 1)[1].strip().strip('"')
    assert key, "no key"
    need = set(); known = {}; pool_of = {}; cnt = collections.Counter()
    with gzip.open(os.path.join(D, "rows_slim.tsv.gz"), "rt") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            s = int(r["s"])
            if s < WFROM or r["venue"] != "pump_curve" or r["sol"] != "1" or r["creator"] == ZERO: continue
            if r["hr"] == "1": known[r["m"]] = True
            elif r["hr"] == "0": known[r["m"]] = False
            else:
                if r["era"] == "v4" and s < HR_START: cnt["v4_pre_hr_rows"] += 1; continue
                need.add(r["m"]); cnt["rows_needing_label"] += 1
    need -= set(known)
    print("mints needing a chain label:", len(need), "known-labelled mints:", len(known), dict(cnt))
    # validation sample: 40 known true, 40 known false
    rng = random.Random(7)
    kt = [m for m, v in known.items() if v]; kf = [m for m, v in known.items() if not v]
    sample = rng.sample(kt, min(40, len(kt))) + rng.sample(kf, min(40, len(kf)))
    todo = sample + sorted(need)
    curves = {m: pda(m) for m in todo}
    print("PDAs derived:", sum(1 for v in curves.values() if v))
    ledger = {"calls": 0, "accounts": 0, "errors": 0}
    labels = {}; sizes = collections.Counter(); byte124 = collections.Counter()
    t0 = time.time()
    for i in range(0, len(todo), 100):
        batch = todo[i:i + 100]
        keys = [curves[m] for m in batch]
        for attempt in range(4):
            try:
                res = rpc(key, "getMultipleAccounts", [keys, {"encoding": "base64"}]); ledger["calls"] += 1; break
            except Exception as e:
                ledger["errors"] += 1; time.sleep(2 + 2 * attempt); res = None
        if res is None or "result" not in res:
            for m in batch: labels[m] = None
            continue
        import base64
        for m, acc in zip(batch, res["result"]["value"]):
            ledger["accounts"] += 1
            if acc is None: labels[m] = None; sizes["missing"] += 1; continue
            data = base64.b64decode(acc["data"][0]); sizes[len(data)] += 1
            if len(data) > 124: labels[m] = bool(data[124]); byte124[data[124]] += 1
            else: labels[m] = None
        time.sleep(0.15)
    # validation report
    ok_t = sum(1 for m in sample if known[m] is True and labels.get(m) is True); n_t = sum(1 for m in sample if known[m] is True)
    ok_f = sum(1 for m in sample if known[m] is False and labels.get(m) is False); n_f = sum(1 for m in sample if known[m] is False)
    print(f"validation: known true {ok_t}/{n_t}, known false {ok_f}/{n_f}; account sizes {dict(sizes)}; byte124 values {dict(byte124)}")
    out = {"validation": {"known_true_ok": ok_t, "known_true_n": n_t, "known_false_ok": ok_f, "known_false_n": n_f, "account_sizes": {str(k): v for k, v in sizes.items()}},
           "ledger": ledger, "seconds": time.time() - t0, "n_needed": len(need),
           "labels": {m: labels.get(m) for m in need}, "sample_labels": {m: [known[m], labels.get(m)] for m in sample}}
    json.dump(out, open(os.path.join(D, "hr_labels.json"), "w"))
    lab = collections.Counter(str(v) for v in out["labels"].values())
    print("labels for needed mints:", dict(lab), "ledger", ledger, f"{time.time()-t0:.0f}s")

if __name__ == "__main__":
    main()
