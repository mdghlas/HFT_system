#!/usr/bin/env python3
"""
fetch_bodies_v3.py -- streaming, resumable, credit-capped getTransaction fetcher.

Fixes applied vs fetch_bodies.py (each was verified against the code first):

  C1 (critical) SELECTION CAP. v2 hard-capped selection at N_WINDOWS*PER_WINDOW
      = 204 signatures and `--max` could only truncate, so the full-corpus run
      the report recommends was impossible. v3 selects the whole signature file
      in recorded order; --max only limits, never silently shrinks, and the run
      prints requested vs available vs selected so a shortfall is never silent.
  C2 (critical) CTRL-C. v2 submitted every signature to ThreadPoolExecutor.map
      up front; shutdown(wait=True, cancel_futures=False) drained the queue, so
      Ctrl-C neither stopped the run nor saved the ledger (save_progress was
      after the with-block). v3 installs SIGINT/SIGTERM handlers that set the
      stop flag, submits in bounded chunks, checks the flag before every HTTP
      attempt, and saves the ledger in a finally block and at every chunk edge.
  C3 (major) SPEND-THEN-NOTICE. v2 tested the cap only after a request was
      billed, and never before the run. v3 refuses to start if the persisted
      ledger is already at the cap, and re-checks before each attempt.
  C4 (major) UNCOUNTED SPEND. v2 counted one billable call per fetch() after
      the retry loop, so retries and 200-responses that failed json.loads were
      billed by Helius and not by the ledger. v3 counts EVERY HTTP attempt.
  C5 (major) TORN LINE. A kill mid-write left a torn final line. v3 repairs the
      bodies file at startup by truncating to the last complete record.
  C6 (minor) PRIORITY. v3 calls os.nice(19) itself so the guarantee is
      intrinsic, not dependent on the caller's prefix.
  C7 (minor) AUTH DIAGNOSIS. 401/403 are now reported as auth failures by code
      only. The exception object carries the key-bearing URL in e.url/e.filename
      and is NEVER logged -- only e.code.
  C8 (minor) COOKIE. v2 persisted the whole response header block, including the
      Cloudflare __cf_bm session cookie. v3 stores only whether any credit-ish
      header exists, and drops set-cookie entirely.

The API key is read from the env file and never printed.
"""
import argparse
import json
import os
import signal
import sys
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor

D = os.path.dirname(os.path.abspath(__file__))
BODIES = os.path.join(D, "bodies.jsonl")
PROGRESS = os.path.join(D, "progress.json")
CREDIT_NOTE = os.path.join(D, "credit_measurement.json")
ENV = "/home/mdghlas/pump_scorer/.env"

MEM_FLOOR_KB = 400 * 1024
CREDIT_CAP = 150_000
# docs/launchlab/PRICING.md:206 and docs/launchlab/price_coverage/volume_ranking.json:21
# record Helius published rates: standard JSON-RPC = 1 credit/call.
CREDITS_PER_CALL_DOCUMENTED = 1
# The ledger bills itself 10x that, deliberately, so the cap binds early rather
# than late if the published rate is ever wrong.
CREDITS_PER_CALL_LEDGER = 10
CHUNK = 400
MEASURE_AT = 50


def mem_available_kb():
    with open("/proc/meminfo") as fh:
        for line in fh:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1])
    return 0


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


def repair_torn_tail(path):
    """C5: truncate a torn final line so the decoder never meets one."""
    if not os.path.exists(path) or os.path.getsize(path) == 0:
        return 0
    with open(path, "rb+") as fh:
        fh.seek(0, os.SEEK_END)
        size = fh.tell()
        if size == 0:
            return 0
        fh.seek(size - 1)
        if fh.read(1) == b"\n":
            return 0
        back = min(size, 4 * 1024 * 1024)
        fh.seek(size - back)
        tail = fh.read(back)
        nl = tail.rfind(b"\n")
        if nl < 0:
            return 0
        newsize = size - back + nl + 1
        fh.truncate(newsize)
        return size - newsize


def already_fetched(path):
    done = set()
    if not os.path.exists(path):
        return done
    with open(path) as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                rec = json.loads(line)
            except Exception:
                continue
            # A null result means Helius had not indexed the transaction yet when it was fetched;
            # it must be fetched again, so it does not count as done.
            if rec.get("result") is None:
                continue
            done.add(rec["signature"])
    return done


def load_progress():
    if os.path.exists(PROGRESS):
        try:
            with open(PROGRESS) as fh:
                p = json.load(fh)
            p.setdefault("billable_calls", 0)
            p.setdefault("runs", 0)
            return p
        except Exception:
            pass
    return {"billable_calls": 0, "runs": 0}


def save_progress(p):
    tmp = PROGRESS + ".tmp"
    with open(tmp, "w") as fh:
        json.dump(p, fh, indent=1)
    os.replace(tmp, PROGRESS)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--sigs", default=os.path.join(D, "sigs_frozen2.jsonl"))
    ap.add_argument("--max", type=int, default=0, help="0 = every signature")
    ap.add_argument("--credit-cap", type=int, default=CREDIT_CAP)
    args = ap.parse_args()

    try:
        os.nice(19)  # C6
    except Exception:
        pass

    kb = mem_available_kb()
    if kb < MEM_FLOOR_KB:
        sys.stderr.write("ABORT: MemAvailable %d kB < floor %d kB at startup\n"
                         % (kb, MEM_FLOOR_KB))
        sys.exit(3)

    prog = load_progress()
    spent_ledger = prog["billable_calls"] * CREDITS_PER_CALL_LEDGER
    if spent_ledger >= args.credit_cap:  # C3 pre-flight
        sys.stderr.write("ABORT before any request: ledger %d >= cap %d\n"
                         % (spent_ledger, args.credit_cap))
        sys.exit(4)

    trimmed = repair_torn_tail(BODIES)  # C5
    if trimmed:
        sys.stderr.write("repaired torn tail: dropped %d bytes\n" % trimmed)

    url = load_url()

    # C1: whole file, in order. --max limits only, and the shortfall is printed.
    sigs = []
    with open(args.sigs) as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                r = json.loads(line)
            except ValueError:
                continue
            sigs.append((r["signature"], r.get("slot"), r.get("err") is not None))
    available = len(sigs)
    if args.max and args.max < available:
        sigs = sigs[:args.max]
    done = already_fetched(BODIES)
    todo = [s for s in sigs if s[0] not in done]

    budget_left = (args.credit_cap - spent_ledger) // CREDITS_PER_CALL_LEDGER
    sys.stderr.write(
        "available=%d requested=%s selected=%d already_fetched=%d todo=%d\n"
        "ledger_spent=%d cap=%d -> room for %d more calls\n"
        % (available, args.max or "ALL", len(sigs), len(done), len(todo),
           spent_ledger, args.credit_cap, budget_left))
    if len(todo) > budget_left:
        sys.stderr.write("NOTE: todo %d exceeds remaining budget %d; the run will "
                         "stop cleanly at the cap and is resumable.\n"
                         % (len(todo), budget_left))

    lock = threading.Lock()
    st = {"ok": 0, "null": 0, "err": 0, "auth_err": 0, "attempts": 0,
          "stop": False, "stop_reason": None, "credit_hdr": None, "t_measure": None}
    out = open(BODIES, "a")

    def stop(reason):
        if not st["stop"]:
            st["stop"] = True
            st["stop_reason"] = reason
            sys.stderr.write("STOPPING: %s\n" % reason)

    def on_signal(signum, _frame):
        stop("signal %d (Ctrl-C); ledger will be saved" % signum)
    signal.signal(signal.SIGINT, on_signal)   # C2
    signal.signal(signal.SIGTERM, on_signal)

    t0 = time.time()

    def fetch(rec):
        sig = rec[0]
        if st["stop"]:
            return
        body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "getTransaction",
                           "params": [sig, {"encoding": "json",
                                            "maxSupportedTransactionVersion": 1}]}).encode()
        backoff = 0.5
        raw = None
        for _attempt in range(5):
            if st["stop"]:
                return
            with lock:  # C3/C4: bill the attempt, and check the cap, before issuing
                if prog["billable_calls"] * CREDITS_PER_CALL_LEDGER >= args.credit_cap:
                    stop("credit cap %d reached" % args.credit_cap)
                    return
                prog["billable_calls"] += 1
                st["attempts"] += 1
                n_att = st["attempts"]
            if n_att == MEASURE_AT:
                st["t_measure"] = time.time() - t0
            req = urllib.request.Request(url, data=body,
                                         headers={"Content-Type": "application/json"})
            try:
                with urllib.request.urlopen(req, timeout=30) as resp:
                    raw = resp.read()
                    if st["credit_hdr"] is None:
                        hits = {k: v for k, v in resp.headers.items()
                                if "credit" in k.lower() or "quota" in k.lower()
                                or "ratelimit" in k.lower()}
                        st["credit_hdr"] = hits  # C8: no cookies, no raw header block
                break
            except urllib.error.HTTPError as e:
                # C7: log the code only. e.url / e.filename carry the API key.
                if e.code in (401, 403):
                    with lock:
                        st["auth_err"] += 1
                    stop("HTTP %d from Helius: API key rejected (key rotated or "
                         "expired). Not a transport error." % e.code)
                    return
                if e.code in (429, 500, 502, 503, 504):
                    time.sleep(backoff)
                    backoff *= 2
                    continue
                with lock:
                    st["err"] += 1
                return
            except Exception:
                time.sleep(backoff)
                backoff *= 2
                continue
        else:
            with lock:
                st["err"] += 1
            return

        try:
            payload = json.loads(raw)
        except ValueError:
            with lock:
                st["err"] += 1
            return

        if "error" in payload:
            with lock:
                st["err"] += 1
                out.write(json.dumps({"signature": sig, "slot_listed": rec[1], "err_listed": rec[2],
                                      "bytes": len(raw), "error": payload["error"]},
                                     separators=(",", ":")) + "\n")
                out.flush()
            return
        res = payload.get("result")
        with lock:
            st["ok" if res else "null"] += 1
            out.write(json.dumps({"signature": sig, "slot_listed": rec[1],
                                  "err_listed": rec[2], "bytes": len(raw),
                                  "result": res}, separators=(",", ":")) + "\n")
            out.flush()
            n = st["ok"] + st["null"]
            if n % 500 == 0:
                mkb = mem_available_kb()
                sys.stderr.write("  %d fetched, MemAvailable %d MB, attempts %d\n"
                                 % (n, mkb // 1024, st["attempts"]))
                if mkb < MEM_FLOOR_KB:
                    stop("MemAvailable %d kB below floor %d kB" % (mkb, MEM_FLOOR_KB))

    try:
        with ThreadPoolExecutor(max_workers=5) as ex:  # <= 5 in flight
            for i in range(0, len(todo), CHUNK):
                if st["stop"]:
                    break
                list(ex.map(fetch, todo[i:i + CHUNK]))
                save_progress(prog)  # C2: ledger survives a kill
                if st["attempts"] >= MEASURE_AT and not os.path.exists(CREDIT_NOTE):
                    with open(CREDIT_NOTE, "w") as cf:
                        json.dump({
                            "measured_after_calls": MEASURE_AT,
                            "credit_headers_present": st["credit_hdr"],
                            "documented_rate_credits_per_call": CREDITS_PER_CALL_DOCUMENTED,
                            "documented_rate_source":
                                "docs/launchlab/PRICING.md:206 (standard RPC 1 credit/call)",
                            "cost_of_first_%d_calls_documented" % MEASURE_AT:
                                MEASURE_AT * CREDITS_PER_CALL_DOCUMENTED,
                            "cost_of_first_%d_calls_ledger" % MEASURE_AT:
                                MEASURE_AT * CREDITS_PER_CALL_LEDGER,
                            "seconds_for_first_%d" % MEASURE_AT: round(st["t_measure"] or 0, 2),
                        }, cf, indent=1)
    finally:
        out.close()
        prog["runs"] += 1
        prog["credits_spent_documented"] = prog["billable_calls"] * CREDITS_PER_CALL_DOCUMENTED
        prog["credits_spent_ledger"] = prog["billable_calls"] * CREDITS_PER_CALL_LEDGER
        prog["credits_per_call_documented"] = CREDITS_PER_CALL_DOCUMENTED
        prog["credits_per_call_ledger"] = CREDITS_PER_CALL_LEDGER
        prog["last_stop_reason"] = st["stop_reason"]
        prog["note"] = ("billable_calls counts EVERY HTTP attempt including retries "
                        "and unparseable 200s, so the ledger never undercounts spend.")
        save_progress(prog)

    print(json.dumps({
        "fetched_ok": st["ok"], "fetched_null": st["null"],
        "errors": st["err"], "auth_errors": st["auth_err"],
        "http_attempts_this_run": st["attempts"],
        "billable_calls_total": prog["billable_calls"],
        "credits_documented_total": prog["credits_spent_documented"],
        "credits_ledger_total": prog["credits_spent_ledger"],
        "credit_cap": args.credit_cap,
        "credit_headers_present": st["credit_hdr"],
        "stopped_early": st["stop"], "stop_reason": st["stop_reason"],
        "seconds": round(time.time() - t0, 1),
        "mem_available_mb": mem_available_kb() // 1024,
    }, indent=1))


if __name__ == "__main__":
    main()
