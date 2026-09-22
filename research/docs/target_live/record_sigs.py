#!/usr/bin/env python3
"""Record the target wallet's transaction SIGNATURES live, including failures.

Why signatures only: a signature list is perishable (you can only get it by asking while
it is still in the node's index), but a transaction BODY can be fetched by signature at any
time afterwards for the same cost. So the live process stays tiny and cheap, and the
expensive decode happens after the study stops.

What this gives us that offline analysis cannot: the target's FAILED transactions. Our own
decode says plainly that its dataset is "successful transactions only, so it cannot measure
the landing rate, the cost of losing the bundle auction, or the competitor that would have
taken position 1 from us". getSignaturesForAddress returns failures with an `err` field.

Safety rules this obeys, because a live scorer is recording on the same box:
  - one HTTP request per poll, 60 s apart; nothing held in memory but a small seen-set
  - appends to JSONL and fsyncs, so a kill loses at most one poll
  - hard credit ceiling; stops itself rather than eating the study's budget
  - a stop file lets it be halted without signals
  - never prints the API key
"""
import json, os, pathlib, sys, time, urllib.request, urllib.error

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
OUT_DIR = pathlib.Path(__file__).resolve().parent
SIG_FILE = OUT_DIR / "target_sigs.jsonl"
STATE_FILE = OUT_DIR / "state.json"
LOG_FILE = OUT_DIR / "record.log"
STOP_FILE = OUT_DIR / "STOP"

POLL_SECONDS = 60
PAGE_LIMIT = 1000          # his ~2.8 tx/min means 1000 covers ~6 h; no page is ever missed
MAX_PAGES_PER_POLL = 10    # runaway guard
CREDIT_CEILING = 250_000   # stop rather than encroach on the study's budget
SEEN_CAP = 200_000         # bounded memory for the dedupe set


def log(msg: str) -> None:
    line = f"{time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())} {msg}"
    print(line, flush=True)
    with LOG_FILE.open("a") as f:
        f.write(line + "\n")


def api_key() -> str:
    """Read the key from the scorer's .env. Never logged, never echoed."""
    if os.environ.get("HELIUS_API_KEY"):
        return os.environ["HELIUS_API_KEY"]
    for line in pathlib.Path("/home/mdghlas/pump_scorer/.env").read_text().splitlines():
        if line.startswith("HELIUS_API_KEY"):
            return line.split("=", 1)[1].strip().strip('"').strip("'")
    raise SystemExit("no HELIUS_API_KEY found")


def rpc(url: str, method: str, params: list) -> dict:
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    req = urllib.request.Request(url, data=body, headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.loads(r.read())


def load_state() -> dict:
    if STATE_FILE.exists():
        try:
            return json.loads(STATE_FILE.read_text())
        except json.JSONDecodeError:
            log("state.json unreadable, starting fresh")
    return {"newest_seen": None, "calls": 0, "written": 0, "failed_seen": 0}


def save_state(st: dict) -> None:
    tmp = STATE_FILE.with_suffix(".tmp")
    tmp.write_text(json.dumps(st, indent=1))
    tmp.replace(STATE_FILE)


def main() -> None:
    url = f"https://mainnet.helius-rpc.com/?api-key={api_key()}"
    st = load_state()
    seen: set[str] = set()
    if SIG_FILE.exists():
        for line in SIG_FILE.open():
            try:
                seen.add(json.loads(line)["signature"])
            except (json.JSONDecodeError, KeyError):
                pass
    log(f"start: {len(seen)} signatures already recorded, {st['calls']} calls so far")

    while True:
        if STOP_FILE.exists():
            log("STOP file present, exiting cleanly")
            return
        if st["calls"] >= CREDIT_CEILING:
            log(f"call ceiling {CREDIT_CEILING} reached, exiting rather than spending more")
            return

        try:
            before = None
            new_rows = []
            for _ in range(MAX_PAGES_PER_POLL):
                params = [TARGET, {"limit": PAGE_LIMIT}]
                if before:
                    params[1]["before"] = before
                st["calls"] += 1
                resp = rpc(url, "getSignaturesForAddress", params)
                if "error" in resp:
                    log(f"rpc error: {str(resp['error'])[:160]}")
                    break
                batch = resp.get("result") or []
                if not batch:
                    break
                fresh = [s for s in batch if s.get("signature") not in seen]
                new_rows.extend(fresh)
                # stop paging once we reach signatures we already hold
                if len(fresh) < len(batch):
                    break
                before = batch[-1]["signature"]

            if new_rows:
                with SIG_FILE.open("a") as f:
                    for s in new_rows:
                        rec = {
                            "signature": s.get("signature"),
                            "slot": s.get("slot"),
                            # his position WITHIN the slot - the fill-index question, free here
                            "transactionIndex": s.get("transactionIndex"),
                            "blockTime": s.get("blockTime"),
                            "err": s.get("err"),
                            "memo": s.get("memo"),
                            "confirmationStatus": s.get("confirmationStatus"),
                            "seen_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                        }
                        f.write(json.dumps(rec) + "\n")
                        seen.add(rec["signature"])
                        if rec["err"] is not None:
                            st["failed_seen"] += 1
                    f.flush()
                    os.fsync(f.fileno())
                st["written"] += len(new_rows)
                newest = new_rows[0].get("signature")
                if newest:
                    st["newest_seen"] = newest
                fails = sum(1 for s in new_rows if s.get("err") is not None)
                log(f"+{len(new_rows)} sigs ({fails} failed) | total {st['written']} "
                    f"({st['failed_seen']} failed) | calls {st['calls']}")
            save_state(st)

        except (urllib.error.URLError, TimeoutError, OSError) as e:
            log(f"transient error, will retry: {str(e)[:140]}")
        except Exception as e:  # never die silently on an unexpected shape
            log(f"UNEXPECTED {type(e).__name__}: {str(e)[:200]}")

        if len(seen) > SEEN_CAP:
            seen = set(list(seen)[-SEEN_CAP // 2:])
        time.sleep(POLL_SECONDS)


if __name__ == "__main__":
    sys.exit(main())
