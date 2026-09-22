#!/usr/bin/env python3
"""16 - B.4 fetch (PLAN.md here). End-of-slot curve reserves for the target's uncovered positions. Never prints the key."""
import json, os, sys, time, gzip, glob, hashlib, struct, threading, urllib.request, urllib.error, collections
from concurrent.futures import ThreadPoolExecutor

D = os.path.dirname(os.path.abspath(__file__)); R = os.path.dirname(D)
ENV = "/home/mdghlas/pump_scorer/.env"
DECODED = "/home/mdghlas/HFT_system/target_wallet/target_bodies/decoded3.jsonl"
ROWS = "/home/mdghlas/HFT_system/study_archive/rows"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
EVENT_CPI = bytes.fromhex("e445a52e51cb9a1d"); TRADE = bytes.fromhex("bddb7fd34ee661ee")
CAP = 300_000; PER_CALL = 10; WORKERS = 4; MEM_FLOOR_MB = 400
B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"; IDX = {c: i for i, c in enumerate(B58)}
P = 2 ** 255 - 19; DCONST = (-121665 * pow(121666, P - 2, P)) % P; I_SQRT = pow(2, (P - 1) // 4, P)
lock = threading.Lock(); ledger = {"calls": 0, "credits_conservative": 0, "errors": 0, "retries": 0}


def log(msg):
    print(time.strftime("%H:%M:%S"), msg, flush=True)


def b58dec(s):
    n = 0
    for c in s: n = n * 58 + IDX[c]
    b = n.to_bytes((n.bit_length() + 7) // 8, "big") if n else b""
    return b"\x00" * (len(s) - len(s.lstrip("1"))) + b


def b58enc(b):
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
    prog = b58dec(PUMP).rjust(32, b"\x00"); ms = b58dec(mint).rjust(32, b"\x00")
    for bump in range(255, -1, -1):
        h = hashlib.sha256(b"bonding-curve" + ms + bytes([bump]) + prog + b"ProgramDerivedAddress").digest()
        if not on_curve(h): return b58enc(h)
    return None


def mem_mb():
    with open("/proc/meminfo") as fh:
        for line in fh:
            if line.startswith("MemAvailable:"): return int(line.split()[1]) // 1024
    return 0


def load_url():
    key = None
    for line in open(ENV):
        if line.startswith("HELIUS_API_KEY="): key = line.strip().split("=", 1)[1].strip().strip('"')
    assert key, "no key"
    return "https://mainnet.helius-rpc.com/?api-key=" + key


URL = None


class CapReached(Exception):
    pass


def rpc(method, params):
    backoff = 0.5
    for attempt in range(7):
        with lock:
            if ledger["credits_conservative"] + PER_CALL > CAP: raise CapReached()
            ledger["calls"] += 1; ledger["credits_conservative"] += PER_CALL
            if attempt: ledger["retries"] += 1
        try:
            body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
            req = urllib.request.Request(URL, data=body, headers={"Content-Type": "application/json"})
            with urllib.request.urlopen(req, timeout=40) as resp:
                out = json.loads(resp.read().decode())
            if "error" in out:
                code = (out["error"] or {}).get("code")
                if code in (-32005, -32429, 429) or "rate" in str(out["error"]).lower():
                    time.sleep(backoff); backoff = min(backoff * 2, 20); continue
                with lock: ledger["errors"] += 1
                return {"error": {"code": code, "message": str((out["error"] or {}).get("message"))[:200]}}
            return out
        except urllib.error.HTTPError as e:
            if e.code in (429, 500, 502, 503, 504): time.sleep(backoff); backoff = min(backoff * 2, 20); continue
            with lock: ledger["errors"] += 1
            return {"error": {"code": e.code, "message": "http"}}
        except Exception as e:
            time.sleep(backoff); backoff = min(backoff * 2, 20)
    with lock: ledger["errors"] += 1
    return {"error": {"code": -1, "message": "gave up after retries"}}


def trade_events(tx, mint_b):
    """All pump.fun TradeEvents of this coin in a getTransaction(json) result, in instruction order."""
    evs = []
    meta = (tx or {}).get("meta") or {}
    for g in meta.get("innerInstructions") or []:
        for ix in g.get("instructions") or []:
            d = ix.get("data")
            if not d or len(d) < 150: continue
            try: b = b58dec(d)
            except Exception: continue
            if len(b) < 16 + 121 or b[:8] != EVENT_CPI or b[8:16] != TRADE: continue
            if b[16:48] != mint_b: continue
            sol, tok = struct.unpack_from("<QQ", b, 48); is_buy = b[64] == 1
            vs, vt, rs, rt = struct.unpack_from("<QQQQ", b, 105)
            evs.append({"sol": sol, "tok": tok, "is_buy": is_buy, "vs": vs, "vt": vt, "rs": rs, "rt": rt})
    return evs


def get_tx(sig):
    out = rpc("getTransaction", [sig, {"encoding": "json", "maxSupportedTransactionVersion": 1, "commitment": "finalized"}])
    return out.get("result")


def list_sigs(curve, before=None, until=None, stop_below_slot=None, max_pages=80):
    out = []; pages = 0
    while pages < max_pages:
        opt = {"limit": 1000, "commitment": "finalized"}
        if before: opt["before"] = before
        if until: opt["until"] = until
        res = rpc("getSignaturesForAddress", [curve, opt])
        if "error" in res: return out, res["error"]
        page = res.get("result") or []; pages += 1
        out += page
        if len(page) < 1000: break
        before = page[-1]["signature"]
        if stop_below_slot is not None and page[-1]["slot"] < stop_below_slot: break
    return out, None


def end_of_slot(mint, sigs, slot_from, slot_to, ex, depth=3, only_slots=None, skip_first=0):
    """sigs newest-first. Per slot: counts, and the reserves after the last trade of the coin in that slot."""
    mint_b = b58dec(mint).rjust(32, b"\x00")
    by = collections.OrderedDict()
    for s in sigs:
        sl = s["slot"]
        if sl < slot_from or sl > slot_to: continue
        e = by.setdefault(sl, {"ok": [], "err": 0})
        if s.get("err") is None: e["ok"].append(s["signature"])
        else: e["err"] += 1
    res = {}

    def work(sl):
        cand = by[sl]["ok"]
        for sig in cand[skip_first:depth]:
            tx = get_tx(sig)
            evs = trade_events(tx, mint_b)
            if evs:
                last = evs[-1]; return sl, {"vs": last["vs"], "vt": last["vt"], "rs": last["rs"], "is_buy": last["is_buy"], "sol": last["sol"], "tries": cand.index(sig) + 1}
        return sl, None
    todo = [sl for sl in by if by[sl]["ok"] and (only_slots is None or sl in only_slots)]
    for sl, r in ex.map(work, todo): res[sl] = r
    slots = sorted(by)
    return {"slots": slots, "n_ok": [len(by[s]["ok"]) for s in slots], "n_err": [by[s]["err"] for s in slots],
            "vs": [(res.get(s) or {}).get("vs") for s in slots], "vt": [(res.get(s) or {}).get("vt") for s in slots],
            "rs": [(res.get(s) or {}).get("rs") for s in slots], "last_is_buy": [(res.get(s) or {}).get("is_buy") for s in slots],
            "last_sol": [(res.get(s) or {}).get("sol") for s in slots]}


def validate(ex):
    """Reproduce the recorder's own end-of-slot reserves on 3 recorded coins."""
    files = sorted(glob.glob(ROWS + "/triggers_*.jsonl.gz")); picks = []
    with gzip.open(files[-3], "rt") as fh:
        seen = set()
        for line in fh:
            r = json.loads(line)
            if r.get("lane") != "W" or r.get("venue") not in (None, "pump_curve") or r.get("quote_mint") is not None: continue
            n = r.get("n_trades_20") or 0
            if not (15 <= n <= 60) or r["m"] in seen or not r.get("vs_end_k"): continue
            seen.add(r["m"]); picks.append(r)
            if len(picks) == 3: break
    allok = True
    for r in picks:
        curve = pda(r["m"]); s = r["s"]
        sigs, err = list_sigs(curve, stop_below_slot=s, max_pages=6)
        if err: log(f"validate {r['m'][:8]} listing error {err}"); allok = False; continue
        got = end_of_slot(r["m"], sigs, s, s + 20, ex)
        m = dict(zip(got["slots"], zip(got["vs"], got["vt"])))
        match = 0; cmp = 0; last = None; detail = []
        for k in range(21):
            v = m.get(s + k)
            if v and v[0]: last = v
            if last is None: continue
            cmp += 1; ok = (last[0] == r["vs_end_k"][k] and last[1] == r["vt_end_k"][k]); match += ok
            if not ok: detail.append((k, last[0], r["vs_end_k"][k]))
        log(f"validate coin {r['m'][:8]}… slot {s}: {len(sigs)} sigs listed, slots compared {cmp}, exact matches {match}; mismatches {detail[:4]}")
        if cmp == 0 or match < cmp * 0.9: allok = False
    return allok


def fill_pass(ex):
    """Second pass: slots that had successful signatures but no trade event among the first 3 candidates (other bots'
    no-op transactions touch the curve too) - try candidates 4..15, newest first."""
    outp = os.path.join(D, "fetched_positions.jsonl"); recs = [json.loads(l) for l in open(outp)]
    t0 = time.time(); filled = 0; tried = 0
    try:
        for i, rec in enumerate(recs):
            if "skipped" in rec or rec.get("filled"): continue
            if os.path.exists(os.path.join(D, "STOP")): log("STOP file, leaving"); break
            bad = {s for s, v, o in zip(rec["slots"], rec["vs"], rec["n_ok"]) if not v and o > 3}
            rec["filled"] = True
            if bad:
                sigs, err = list_sigs(rec["curve"], stop_below_slot=rec["entry_slot"], max_pages=80) if False else (None, None)
            if bad:
                # same anchors as the first pass are not stored; list from the newest page that reaches the exit slot backwards
                sigs, err = list_between(rec)
                if err or sigs is None: rec["fill_error"] = str(err)[:100]
                else:
                    got = end_of_slot(rec["mint"], sigs, rec["slots"][0], rec["slots"][-1], ex, depth=15, only_slots=bad, skip_first=3)
                    m = {s: k for k, s in enumerate(got["slots"])}
                    for j, s in enumerate(rec["slots"]):
                        if s in bad and s in m and got["vs"][m[s]]:
                            for key in ("vs", "vt", "rs", "last_is_buy", "last_sol"): rec[key][j] = got[key][m[s]]
                            filled += 1
                    tried += len(bad)
            if i % 10 == 0:
                log(f"fill {i + 1}/{len(recs)}: slots retried {tried:,}, filled {filled:,}, calls {ledger['calls']:,}, ledger {ledger['credits_conservative']:,}/{CAP:,}, {time.time() - t0:.0f}s")
                json.dump(ledger, open(os.path.join(D, "ledger.json"), "w"))
    except CapReached:
        log("CREDIT CAP REACHED during the fill pass")
    with open(outp + ".tmp", "w") as fo:
        for rec in recs: fo.write(json.dumps(rec) + "\n")
    os.replace(outp + ".tmp", outp)
    json.dump(ledger, open(os.path.join(D, "ledger.json"), "w"))
    log(f"FILL DONE slots retried {tried:,} filled {filled:,}; calls {ledger['calls']:,} conservative credits {ledger['credits_conservative']:,} errors {ledger['errors']}")


ANCHORS = {}


def list_between(rec):
    a = ANCHORS.get(rec["id"])
    if not a: return None, "no anchors"
    sigs, err = list_sigs(rec["curve"], before=a[1], until=a[0])
    if err: return None, err
    return [{"signature": a[1], "slot": rec["slots"][-1], "err": None}] + sigs + [{"signature": a[0], "slot": rec["entry_slot"], "err": None}], None


def main():
    global URL
    URL = load_url()
    ex = ThreadPoolExecutor(max_workers=WORKERS)
    if "--validate" in sys.argv:
        ok = validate(ex); log(f"VALIDATION {'PASS' if ok else 'FAIL'}; ledger {ledger}"); return
    unc = json.load(open(os.path.join(R, "07_target_positions", "uncovered_positions.json")))
    ids = {u["id"] for u in unc}; pos = {}
    with open(os.path.join(R, "07_target_positions", "positions.jsonl")) as fh:
        for line in fh:
            p = json.loads(line)
            if p["id"] in ids: pos[p["id"]] = p
    # full signatures of his landed transactions: (mint, slot, txi) -> signature
    want = set()
    for p in pos.values():
        want.add((p["mint"], p["entry_slot"], p["entry_txi"]))
        for c in p["chunks"]:
            if c.get("venue") == "pump_curve": want.add((p["mint"], c["slot"], c["txi"]))
    full = {}
    with open(DECODED) as fh:
        for line in fh:
            d = json.loads(line)
            try: k = (d.get("mint"), int(d.get("slot")), int(d.get("txi")))
            except Exception: continue
            if k in want and str(d.get("landed")) == "True": full[k] = d["signature"]
    log(f"positions {len(pos)}, anchors wanted {len(want)}, found {len(full)}")
    for pid, p in pos.items():
        cc = [c for c in p["chunks"] if c.get("venue") == "pump_curve"]
        a_in = full.get((p["mint"], p["entry_slot"], p["entry_txi"])); a_out = full.get((p["mint"], cc[-1]["slot"], cc[-1]["txi"])) if cc else None
        if a_in and a_out: ANCHORS[pid] = (a_in, a_out)
    if "--fill" in sys.argv:
        lp = os.path.join(D, "ledger.json")
        if os.path.exists(lp): ledger.update(json.load(open(lp)))
        fill_pass(ex); return
    outp = os.path.join(D, "fetched_positions.jsonl"); done = set()
    if os.path.exists(outp):
        for line in open(outp):
            try: done.add(json.loads(line)["id"])
            except Exception: pass
    fo = open(outp, "a"); t0 = time.time(); nslots = 0
    try:
        for i, pid in enumerate(sorted(pos)):
            if pid in done: continue
            if os.path.exists(os.path.join(D, "STOP")): log("STOP file, leaving"); break
            while mem_mb() < MEM_FLOOR_MB: log("memory under the floor, waiting 30 s"); time.sleep(30)
            p = pos[pid]; curve_chunks = [c for c in p["chunks"] if c.get("venue") == "pump_curve"]
            rec = {"id": pid, "mint": p["mint"], "entry_slot": p["entry_slot"], "exit_slot": p.get("exit_slot")}
            a_in = full.get((p["mint"], p["entry_slot"], p["entry_txi"]))
            a_out = full.get((p["mint"], curve_chunks[-1]["slot"], curve_chunks[-1]["txi"])) if curve_chunks else None
            if not a_in or not a_out:
                rec["skipped"] = "no anchor signature (entry or last curve sell)"; fo.write(json.dumps(rec) + "\n"); fo.flush(); continue
            curve = pda(p["mint"]); rec["curve"] = curve
            sigs, err = list_sigs(curve, before=a_out, until=a_in)
            if err: rec["skipped"] = f"listing error {err}"; fo.write(json.dumps(rec) + "\n"); fo.flush(); continue
            # the two anchors themselves (exclusive bounds) carry his own trades' reserves
            sigs = [{"signature": a_out, "slot": curve_chunks[-1]["slot"], "err": None}] + sigs + [{"signature": a_in, "slot": p["entry_slot"], "err": None}]
            got = end_of_slot(p["mint"], sigs, p["entry_slot"], curve_chunks[-1]["slot"], ex)
            rec.update(got); rec["n_sigs"] = len(sigs); nslots += len(got["slots"])
            fo.write(json.dumps(rec) + "\n"); fo.flush()
            if i % 10 == 0:
                log(f"{i + 1}/{len(pos)} positions, slots priced {nslots:,}, calls {ledger['calls']:,}, ledger {ledger['credits_conservative']:,}/{CAP:,}, errors {ledger['errors']}, {time.time() - t0:.0f}s")
                json.dump(ledger, open(os.path.join(D, "ledger.json"), "w"))
    except CapReached:
        log("CREDIT CAP REACHED — stopping; the remainder is not fetched")
    json.dump(ledger, open(os.path.join(D, "ledger.json"), "w"))
    log(f"DONE calls {ledger['calls']:,} conservative credits {ledger['credits_conservative']:,} errors {ledger['errors']} retries {ledger['retries']}")


if __name__ == "__main__":
    main()
