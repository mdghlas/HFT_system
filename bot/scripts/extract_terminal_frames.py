#!/usr/bin/env python3
"""Extract one terminal's transactions from an .hftf.gz recording — one streaming pass, bounded memory.

Written 2026-09-19 after three agent scripts in a row were killed by memguard_procs.sh for slurping
the 2.4 GB recording.  This reads it as a stream (~30 MB resident) and writes a small JSONL that any
later analysis can load whole.  Reusable for the next terminal that changes its layout.

Record layout (bot/src/frame.rs:79-87): `u32 LE len | u8 kind | u64 recv_unix_ns | u64 recv_mono_ns |
u64 slot_hint | payload[len-25]`; the record occupies 4+len bytes.  Kind 1 = a WS text frame (the
Helius `transactionSubscribe` notification JSON, encoding base64: `result.transaction.transaction[0]`
is the wire, there is NO parsed message, so this parses the wire itself).

Resolution: static keys come from the wire; ALT-loaded keys come from `meta.loadedAddresses`
(writable then readonly — the runtime's own order, program/facts/runtime_rules.md:507-514).  That
metadata is what the JSON feed and LaserStream give and what the pre-confirmation lane does NOT
(DECISIONS 46): it is ground truth here, never something the bot may rely on live.

Usage:
  python3 extract_terminal_frames.py <recording.hftf.gz> <program_id|ALL> <out.jsonl> [--limit N]
"""
import base64
import gzip
import json
import struct
import sys

PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
PAMM = "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"
EVENT_CPI_TAG = bytes.fromhex("e445a52e51cb9a1d")
TRADE_EVENT_DISC = bytes.fromhex("bddb7fd34ee661ee")
_B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def b58encode(b: bytes) -> str:
    n = int.from_bytes(b, "big")
    out = ""
    while n:
        n, r = divmod(n, 58)
        out = _B58[r] + out
    return "1" * (len(b) - len(b.lstrip(b"\0"))) + (out or "1")


def b58decode(s: str) -> bytes:
    n = 0
    for ch in s:
        n = n * 58 + _B58.index(ch)
    body = n.to_bytes((n.bit_length() + 7) // 8, "big")
    return b"\0" * (len(s) - len(s.lstrip("1"))) + body


def ix_data_bytes(d: str) -> bytes:
    """An inner instruction's `data` is **base58** in the JSON-RPC's default `json` encoding, even when
    the transaction itself was requested as base64 (measured 2026-09-19: base64 decoding silently
    yields no TradeEvent on any frame).  Try base58 first, fall back to base64."""
    try:
        return b58decode(d)
    except Exception:  # noqa: BLE001
        try:
            return base64.b64decode(d)
        except Exception:  # noqa: BLE001
            return b""


def shortvec(buf: bytes, off: int):
    """compact-u16: 7 bits per byte, little-endian, high bit = continue."""
    val = 0
    shift = 0
    while True:
        b = buf[off]
        off += 1
        val |= (b & 0x7F) << shift
        if not b & 0x80:
            return val, off
        shift += 7


def parse_wire(wire: bytes):
    """Legacy / v0 transaction wire → dict.  v1 (first byte 0x81, message-first) is flagged, not parsed
    (no Padre frame is v1; bot/facts/lookup_tables.md §2)."""
    if wire and wire[0] == 0x81:
        return {"version": 1, "unparsed": True}
    off = 0
    n_sigs, off = shortvec(wire, off)
    off += 64 * n_sigs
    version = None
    if wire[off] & 0x80:
        version = wire[off] & 0x7F
        off += 1
    header = (wire[off], wire[off + 1], wire[off + 2])
    off += 3
    n_keys, off = shortvec(wire, off)
    static = [b58encode(wire[off + 32 * i: off + 32 * i + 32]) for i in range(n_keys)]
    off += 32 * n_keys
    off += 32  # recent blockhash / nonce
    n_ix, off = shortvec(wire, off)
    ixs = []
    for _ in range(n_ix):
        pidx = wire[off]
        off += 1
        n_acc, off = shortvec(wire, off)
        accounts = list(wire[off: off + n_acc])
        off += n_acc
        n_data, off = shortvec(wire, off)
        data = wire[off: off + n_data]
        off += n_data
        ixs.append({"program_index": pidx, "accounts": accounts, "data_hex": data.hex(), "data_len": n_data})
    lookups = []
    if version == 0:
        n_lut, off = shortvec(wire, off)
        for _ in range(n_lut):
            key = b58encode(wire[off: off + 32])
            off += 32
            n_w, off = shortvec(wire, off)
            w = list(wire[off: off + n_w])
            off += n_w
            n_r, off = shortvec(wire, off)
            r = list(wire[off: off + n_r])
            off += n_r
            lookups.append({"table": key, "writable_indexes": w, "readonly_indexes": r})
    return {"version": version, "n_sigs": n_sigs, "header": header, "static": static,
            "instructions": ixs, "lookups": lookups, "unparsed": False}


def decode_trade_event(data: bytes):
    """pump.fun TradeEvent inside an event self-CPI payload (scorer/src/decode.rs:1754)."""
    if len(data) < 16 or data[:8] != EVENT_CPI_TAG or data[8:16] != TRADE_EVENT_DISC:
        return None
    b = data[16:]
    if len(b) < 89:
        return None
    u64 = lambda o: int.from_bytes(b[o:o + 8], "little")  # noqa: E731
    return {"mint": b58encode(b[0:32]), "sol_amount": u64(32), "token_amount": u64(40),
            "is_buy": bool(b[48]), "user": b58encode(b[49:81]), "timestamp": u64(81)}


def records(path):
    """Handles both a closed `.hftf.gz` and a live, still-open plain `.hftf` (a short read ends it)."""
    opener = gzip.open if str(path).endswith(".gz") else open
    with opener(path, "rb") as fh:
        head = fh.read(7)
        if head[:4] != b"HFTF":
            raise SystemExit(f"not an .hftf file: {head[:4]!r}")
        while True:
            raw = fh.read(4)
            if len(raw) < 4:
                return
            (ln,) = struct.unpack("<I", raw)
            body = fh.read(ln)
            if len(body) < ln:
                return
            yield body[0], body[25:]


def main():
    src, program, out_path = sys.argv[1], sys.argv[2], sys.argv[3]
    limit = None
    if "--limit" in sys.argv:
        limit = int(sys.argv[sys.argv.index("--limit") + 1])
    want_all = program == "ALL"
    n_frames = n_hit = n_v1 = 0
    with open(out_path, "w") as out:
        for kind, payload in records(src):
            if kind != 1:
                continue
            n_frames += 1
            try:
                res = json.loads(payload)["params"]["result"]
            except Exception:  # noqa: BLE001
                continue
            tx = res.get("transaction") or {}
            meta = tx.get("meta") or {}
            enc = tx.get("transaction")
            if not isinstance(enc, list) or not enc:
                continue
            try:
                w = parse_wire(base64.b64decode(enc[0]))
            except Exception:  # noqa: BLE001
                continue
            if w.get("unparsed"):
                n_v1 += 1
                continue
            loaded = meta.get("loadedAddresses") or {}
            keys = list(w["static"]) + list(loaded.get("writable") or []) + list(loaded.get("readonly") or [])
            hits, programs = [], []
            for i, ix in enumerate(w["instructions"]):
                pidx = ix["program_index"]
                pid = keys[pidx] if pidx < len(keys) else None
                programs.append(pid)
                if want_all or pid == program:
                    ix2 = dict(ix)
                    ix2["ix_index"] = i
                    ix2["program"] = pid
                    ix2["program_alt_loaded"] = pidx >= len(w["static"])
                    ix2["account_keys"] = [keys[a] if a < len(keys) else None for a in ix["accounts"]]
                    ix2["accounts_alt_loaded"] = [a >= len(w["static"]) for a in ix["accounts"]]
                    hits.append(ix2)
            if not hits:
                continue
            events = []
            for grp in meta.get("innerInstructions") or []:
                for ix in grp.get("instructions") or []:
                    d = ix.get("data")
                    if not d:
                        continue
                    ev = decode_trade_event(ix_data_bytes(d))
                    if ev:
                        ev["parent_ix"] = grp.get("index")
                        events.append(ev)
            n_hit += 1
            n_signers = w["header"][0]
            out.write(json.dumps({
                "signature": res.get("signature"), "slot": res.get("slot"),
                "tx_index": res.get("transactionIndex"), "err": meta.get("err") is not None,
                "version": w["version"], "n_static": len(w["static"]),
                "n_loaded_w": len(loaded.get("writable") or []), "n_loaded_r": len(loaded.get("readonly") or []),
                "signers": w["static"][:n_signers], "fee_payer": w["static"][0] if w["static"] else None,
                "lookups": w["lookups"], "keys": keys, "top_programs": programs,
                "instructions": hits, "trade_events": events,
                "pump_static": PUMP in w["static"], "pump_in_keys": PUMP in keys,
                "pamm_static": PAMM in w["static"], "pamm_in_keys": PAMM in keys,
                "logs": (meta.get("logMessages") or [])[:0],  # kept out: large; re-read if needed
            }) + "\n")
            if limit and n_hit >= limit:
                break
    print(f"frames {n_frames}, v1 skipped {n_v1}, matched {n_hit} -> {out_path}")


if __name__ == "__main__":
    main()
