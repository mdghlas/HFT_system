#!/usr/bin/env python3
"""Holder-rewards fee: additive to the creator fee, or a redirect of it?

Streams a .jsonl of full `getTransaction` results (one JSON object per line, `result` =
the RPC result with `meta.pre/postBalances` and `meta.innerInstructions`), finds every
landed pump.fun trade whose `TradeEvent` tail carries `holder_rewards > 0`, and checks the
exact-lamport identity declared in bot/out/analysis/holder_rewards_fee.md §0.

Machine rule (program/svm-tests/memguard_procs.sh kills >900 MB RSS): the file is streamed
line by line; nothing but per-trade rows and counters is held.

Trap encoded here (bot/scripts/analysis/README.md): an inner instruction's `data` is
**base58** in the JSON-RPC `json` encoding, never base64.

Usage: holder_rewards_scan.py <bodies.jsonl> <out.json> [max_rows]
"""
import json, sys, hashlib

PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
EVENT_CPI = bytes.fromhex("e445a52e51cb9a1d")
TRADE_DISC = bytes.fromhex("bddb7fd34ee661ee")

B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
B58I = {c: i for i, c in enumerate(B58)}


def b58dec(s):
    n = 0
    for c in s:
        v = B58I.get(c)
        if v is None:
            return None
        n = n * 58 + v
    b = n.to_bytes((n.bit_length() + 7) // 8, "big") if n else b""
    pad = 0
    for c in s:
        if c == "1":
            pad += 1
        else:
            break
    return b"\x00" * pad + b


def b58enc(b):
    n = int.from_bytes(b, "big")
    out = ""
    while n:
        n, r = divmod(n, 58)
        out = B58[r] + out
    pad = 0
    for c in b:
        if c == 0:
            pad += 1
        else:
            break
    return "1" * pad + out


# ---- pure-python find_program_address (ed25519 on-curve check), as program/facts used ----
P = 2**255 - 19
D = (-121665 * pow(121666, P - 2, P)) % P


def on_curve(bs):
    y = int.from_bytes(bs, "little") & ((1 << 255) - 1)
    if y >= P:
        return False
    sign = bs[31] >> 7
    u = (y * y - 1) % P
    v = (D * y * y + 1) % P
    x = (u * pow(v, 3, P) * pow(u * pow(v, 7, P), (P - 5) // 8, P)) % P
    if (v * x * x - u) % P == 0:
        pass
    elif (v * x * x + u) % P == 0:
        x = x * pow(2, (P - 1) // 4, P) % P
    else:
        return False
    if x == 0 and sign:
        return False
    if x % 2 != sign:
        x = P - x
    return True


def find_pda(seeds, prog):
    pb = b58dec(prog)
    for bump in range(255, -1, -1):
        h = hashlib.sha256()
        for s in seeds:
            h.update(s)
        h.update(bytes([bump]))
        h.update(pb)
        h.update(b"ProgramDerivedAddress")
        d = h.digest()
        if not on_curve(d):
            return b58enc(d), bump
    return None, None


# ---------------------------- TradeEvent decoding ----------------------------
def u64(b, o):
    return int.from_bytes(b[o:o + 8], "little")


def decode_trade(body):
    """Forward-parse the SDK-2.0.0 TradeEvent; returns dict or None.

    Field order: program/facts/pump_idl_sdk_2.0.0.json `TradeEvent` (34 fields).
    The fixed prefix is 250 bytes (mint..last_update_timestamp), then ix_name (borsh
    string), mayhem_mode, cashback_*, buyback_*, shareholders (vec<Shareholder{pubkey,u16}>),
    quote_mint, quote_amount, virtual/real_quote_reserves, holder_rewards_bps, holder_rewards.
    """
    if len(body) < 250:
        return None
    t = {
        "mint": b58enc(body[0:32]),
        "sol_amount": u64(body, 32),
        "token_amount": u64(body, 40),
        "is_buy": body[48] == 1,
        "user": b58enc(body[49:81]),
        "fee_recipient": b58enc(body[121:153]),
        "fee_bps": u64(body, 153),
        "fee": u64(body, 161),
        "creator": b58enc(body[169:201]),
        "creator_fee_bps": u64(body, 201),
        "creator_fee": u64(body, 209),
    }
    o = 250
    n = int.from_bytes(body[o:o + 4], "little"); o += 4
    if o + n > len(body):
        return None
    t["ix_name"] = body[o:o + n].decode("utf8", "replace"); o += n
    if o + 1 + 32 > len(body):
        return None
    t["mayhem"] = body[o] == 1; o += 1
    t["cashback_bps"] = u64(body, o); o += 8
    t["cashback"] = u64(body, o); o += 8
    t["buyback_bps"] = u64(body, o); o += 8
    t["buyback_fee"] = u64(body, o); o += 8
    ns = int.from_bytes(body[o:o + 4], "little"); o += 4
    t["n_shareholders"] = ns
    o += ns * 34
    if o + 32 + 8 * 5 > len(body):
        return None
    t["quote_mint"] = b58enc(body[o:o + 32]); o += 32
    t["quote_amount"] = u64(body, o); o += 8
    t["vqr"] = u64(body, o); o += 8
    t["rqr"] = u64(body, o); o += 8
    t["holder_rewards_bps"] = u64(body, o); o += 8
    t["holder_rewards"] = u64(body, o); o += 8
    t["forward_end_ok"] = (o == len(body))
    # Independent back-parse: the last 16 bytes are the two holder fields (pump_wire.md:151).
    t["hr_bps_back"] = u64(body, len(body) - 16)
    t["hr_back"] = u64(body, len(body) - 8)
    return t


# ---------------------------- per-transaction analysis ----------------------------
def analyse(res, sig):
    meta = res.get("meta") or {}
    if meta.get("err") is not None:
        return None
    msg = (res.get("transaction") or {}).get("message") or {}
    keys = list(msg.get("accountKeys") or [])
    la = meta.get("loadedAddresses") or {}
    keys = keys + list(la.get("writable") or []) + list(la.get("readonly") or [])
    pre = meta.get("preBalances") or []
    post = meta.get("postBalances") or []
    if len(pre) != len(keys) or len(post) != len(keys):
        return None
    out = []
    for grp in meta.get("innerInstructions") or []:
        for ins in grp.get("instructions") or []:
            pid = ins.get("programId")
            if pid is None:
                pi = ins.get("programIdIndex")
                pid = keys[pi] if pi is not None and pi < len(keys) else None
            if pid != PUMP:
                continue
            d = ins.get("data")
            if not d:
                continue
            raw = b58dec(d)
            if raw is None or len(raw) < 16:
                continue
            if raw[:8] != EVENT_CPI or raw[8:16] != TRADE_DISC:
                continue
            ev = decode_trade(raw[16:])
            if ev is None or ev.get("holder_rewards", 0) == 0:
                continue
            delta = {}
            for i, k in enumerate(keys):
                dd = post[i] - pre[i]
                if dd:
                    delta.setdefault(k, 0)
                    delta[k] += dd
            ev["sig"] = sig
            ev["slot"] = res.get("slot")
            ev["tx_fee"] = meta.get("fee")
            ev["deltas"] = delta
            out.append(ev)
    return out or None


def main():
    src, dst = sys.argv[1], sys.argv[2]
    cap = int(sys.argv[3]) if len(sys.argv) > 3 else 10**9
    rows, seen, landed, trades = [], 0, 0, 0
    with open(src) as f:
        for line in f:
            seen += 1
            if len(rows) >= cap:
                break
            if '"holder' not in line and "holderRewards" not in line:
                pass  # tail is binary-in-base58; cannot prefilter on text
            try:
                o = json.loads(line)
            except Exception:
                continue
            res = o.get("result")
            if not res:
                continue
            meta = res.get("meta") or {}
            if meta.get("err") is not None:
                continue
            landed += 1
            r = analyse(res, o.get("signature"))
            if r:
                trades += len(r)
                rows.extend(r)
    json.dump({"scanned": seen, "landed": landed, "hr_trades": trades, "rows": rows},
              open(dst, "w"))
    print(f"scanned={seen} landed={landed} holder_reward_trades={trades}", file=sys.stderr)


if __name__ == "__main__":
    main()
