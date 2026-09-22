#!/usr/bin/env python3
"""
Streaming, resumable getTransaction fetcher for the target wallet's live signatures.

Hard rules honoured:
  - streams one body at a time, never holds the corpus in memory
  - aborts if MemAvailable < 400 MB
  - <= 5 requests in flight
  - hard credit cap (default 150,000), persisted across restarts
  - resumable: signatures already in bodies.jsonl are never refetched
  - never prints the API key or the URL

Usage:
  python3 fetch_bodies.py --max 200
"""
import argparse
import json
import os
import sys
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor

D = os.path.dirname(os.path.abspath(__file__))
SIGS = os.path.join(D, "sigs_frozen.jsonl")
BODIES = os.path.join(D, "bodies.jsonl")
SELECTED = os.path.join(D, "selected.json")
PROGRESS = os.path.join(D, "progress.json")
HEADERS_SAMPLE = os.path.join(D, "headers_sample.json")
ENV = "/home/mdghlas/pump_scorer/.env"

MEM_FLOOR_KB = 400 * 1024
CREDIT_CAP = 150_000
# Helius bills standard Solana JSON-RPC calls per method call. Cross-checked
# empirically against response headers at run time (see headers_sample.json).
CREDITS_PER_CALL_ASSUMED = 10

# ---------------------------------------------------------------- selection
# 12 evenly spaced windows of 17 consecutive records. Contiguous windows are
# used on purpose: multicast copies of one intent and consecutive ladder chunks
# sit close together in slot order, so contiguous sampling preserves the intent
# structure that scattered random sampling destroys, while 12 windows spread
# across the full 24 h keep it time-representative. The landed/failed mix is
# therefore the wallet's natural mix, not a forced 50/50.
N_WINDOWS = 12
PER_WINDOW = 17


def mem_available_kb():
    with open("/proc/meminfo") as fh:
        for line in fh:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1])
    return 0


def check_mem(where):
    kb = mem_available_kb()
    if kb < MEM_FLOOR_KB:
        sys.stderr.write(
            "ABORT: MemAvailable %d kB < floor %d kB at %s\n" % (kb, MEM_FLOOR_KB, where)
        )
        sys.exit(3)
    return kb


def load_url():
    key = None
    with open(ENV) as fh:
        for line in fh:
            line = line.strip()
            if line.startswith("HELIUS_API_KEY"):
                key = line.split("=", 1)[1].strip().strip('"').strip("'")
                break
    if not key:
        sys.stderr.write("ABORT: HELIUS_API_KEY not found\n")
        sys.exit(2)
    return "https://mainnet.helius-rpc.com/?api-key=" + key


def build_selection(limit):
    """Deterministic selection. Streams the sig file, keeps only the chosen records."""
    total = 0
    with open(SIGS) as fh:
        for _ in fh:
            total += 1
    span = max(total - PER_WINDOW, 1)
    starts = sorted({int(round(w * span / max(N_WINDOWS - 1, 1))) for w in range(N_WINDOWS)})
    wanted = set()
    for s in starts:
        for i in range(s, min(s + PER_WINDOW, total)):
            wanted.add(i)
    picked = []
    with open(SIGS) as fh:
        for idx, line in enumerate(fh):
            if idx not in wanted:
                continue
            line = line.strip()
            if not line:
                continue
            try:
                r = json.loads(line)
            except ValueError:
                continue
            picked.append(
                {
                    "i": idx,
                    "signature": r["signature"],
                    "slot": r.get("slot"),
                    "blockTime": r.get("blockTime"),
                    "transactionIndex": r.get("transactionIndex"),
                    "err_listed": r.get("err") is not None,
                }
            )
    picked = picked[:limit]
    with open(SELECTED, "w") as fh:
        json.dump(
            {"total_records": total, "window_starts": starts, "per_window": PER_WINDOW,
             "n_selected": len(picked), "selected": picked},
            fh,
        )
    return picked


def already_fetched():
    """Streaming scan of bodies.jsonl; holds only the signature set."""
    done = set()
    if not os.path.exists(BODIES):
        return done
    with open(BODIES) as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                done.add(json.loads(line)["signature"])
            except Exception:
                continue
    return done


def load_progress():
    if os.path.exists(PROGRESS):
        try:
            with open(PROGRESS) as fh:
                return json.load(fh)
        except Exception:
            pass
    return {"billable_calls": 0, "credits_spent_assumed": 0, "runs": 0}


def save_progress(p):
    tmp = PROGRESS + ".tmp"
    with open(tmp, "w") as fh:
        json.dump(p, fh)
    os.replace(tmp, PROGRESS)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--max", type=int, default=200)
    ap.add_argument("--credit-cap", type=int, default=CREDIT_CAP)
    args = ap.parse_args()

    check_mem("startup")
    url = load_url()
    picked = build_selection(args.max)
    done = already_fetched()
    todo = [p for p in picked if p["signature"] not in done]

    prog = load_progress()
    prog["runs"] += 1
    sys.stderr.write(
        "selected=%d already=%d todo=%d credits_spent_so_far=%d cap=%d\n"
        % (len(picked), len(done), len(todo), prog["credits_spent_assumed"], args.credit_cap)
    )

    lock = threading.Lock()
    state = {"ok": 0, "null": 0, "err": 0, "calls": 0, "stop": False, "hdr_saved": False}
    out = open(BODIES, "a")

    def fetch(rec):
        if state["stop"]:
            return
        body = json.dumps(
            {
                "jsonrpc": "2.0",
                "id": 1,
                "method": "getTransaction",
                "params": [
                    rec["signature"],
                    {"encoding": "json", "maxSupportedTransactionVersion": 0},
                ],
            }
        ).encode()
        req = urllib.request.Request(
            url, data=body, headers={"Content-Type": "application/json"}
        )
        backoff = 0.5
        for attempt in range(5):
            if state["stop"]:
                return
            try:
                with urllib.request.urlopen(req, timeout=30) as resp:
                    raw = resp.read()
                    hdrs = dict(resp.headers.items())
                break
            except urllib.error.HTTPError as e:
                if e.code in (429, 500, 502, 503, 504):
                    time.sleep(backoff)
                    backoff *= 2
                    continue
                with lock:
                    state["err"] += 1
                return
            except Exception:
                time.sleep(backoff)
                backoff *= 2
                continue
        else:
            with lock:
                state["err"] += 1
            return

        try:
            payload = json.loads(raw)
        except ValueError:
            with lock:
                state["err"] += 1
            return

        with lock:
            state["calls"] += 1
            prog["billable_calls"] += 1
            if not state["hdr_saved"]:
                state["hdr_saved"] = True
                # headers only; the key lives in the URL, never in headers
                with open(HEADERS_SAMPLE, "w") as hf:
                    json.dump({"response_headers": hdrs, "body_bytes": len(raw)}, hf, indent=1)
            res = payload.get("result")
            rowtype = "ok" if res else "null"
            state[rowtype] += 1
            out.write(
                json.dumps(
                    {
                        "signature": rec["signature"],
                        "i": rec["i"],
                        "slot_listed": rec["slot"],
                        "err_listed": rec["err_listed"],
                        "bytes": len(raw),
                        "result": res,
                    },
                    separators=(",", ":"),
                )
                + "\n"
            )
            out.flush()
            n = state["calls"]
            if n % 20 == 0:
                kb = mem_available_kb()
                sys.stderr.write("  %d fetched, MemAvailable %d MB\n" % (n, kb // 1024))
                if kb < MEM_FLOOR_KB:
                    state["stop"] = True
            spent = prog["billable_calls"] * CREDITS_PER_CALL_ASSUMED
            prog["credits_spent_assumed"] = spent
            if spent >= args.credit_cap:
                sys.stderr.write("CREDIT CAP reached (%d), stopping cleanly\n" % spent)
                state["stop"] = True

    t0 = time.time()
    with ThreadPoolExecutor(max_workers=5) as ex:
        list(ex.map(fetch, todo))
    out.close()
    dt = time.time() - t0
    save_progress(prog)

    print(json.dumps({
        "fetched_ok": state["ok"],
        "fetched_null": state["null"],
        "errors": state["err"],
        "billable_calls_this_run": state["calls"],
        "billable_calls_total": prog["billable_calls"],
        "credits_assumed_per_call": CREDITS_PER_CALL_ASSUMED,
        "credits_spent_assumed_total": prog["credits_spent_assumed"],
        "credit_cap": args.credit_cap,
        "seconds": round(dt, 1),
        "mem_available_mb": mem_available_kb() // 1024,
    }, indent=1))


if __name__ == "__main__":
    main()
