#!/usr/bin/env python3
"""Normalize raw txs (txs_window.jsonl) into flat per-tx records (norm.jsonl) + summary.
Usage: normalize.py txs_window.jsonl norm.jsonl"""
import json, sys, collections, re
sys.path.insert(0, '.')
import decode as D
D.load_idl_discs("/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl", "/home/mdghlas/hft_system_decoded/docs/idls/pumpfunammprogram_idl")

AMM_BUY_EVENT = "67f4521f2cf57777"
AMM_SELL_EVENT = "3e2f370aa503dc2a"
LOG_RE = re.compile(r"^Program log: (.*)$")

def amm_event(data_hex):
    """Decode AMM BuyEvent/SellEvent (partial: first fields)."""
    b = bytes.fromhex(data_hex)
    ev = b[8:16].hex()
    body = b[16:]
    try:
        if ev == AMM_BUY_EVENT:
            # timestamp i64, base_amount_out u64, max_quote_amount_in u64, user_base_token_reserves u64, user_quote_token_reserves u64,
            # pool_base_token_reserves u64, pool_quote_token_reserves u64, quote_amount_in u64, lp_fee_basis_points u64, lp_fee u64,
            # protocol_fee_basis_points u64, protocol_fee u64, quote_amount_in_with_lp_fee u64, user_quote_amount_in u64, pool pk, user pk, ...
            f = [int.from_bytes(body[i:i+8], "little") for i in range(0, 14*8, 8)]
            return {"event": "BuyEvent", "timestamp": f[0], "base_amount_out": f[1], "max_quote_amount_in": f[2], "pool_base_reserves": f[5], "pool_quote_reserves": f[6], "quote_amount_in": f[7], "user_quote_amount_in": f[13], "pool": D.base58.b58encode(body[112:144]).decode(), "user": D.base58.b58encode(body[144:176]).decode()}
        if ev == AMM_SELL_EVENT:
            # timestamp i64, base_amount_in u64, min_quote_amount_out u64, user_base_token_reserves u64, user_quote_token_reserves u64,
            # pool_base_token_reserves u64, pool_quote_token_reserves u64, quote_amount_out u64, lp_fee_basis_points u64, lp_fee u64,
            # protocol_fee_basis_points u64, protocol_fee u64, quote_amount_out_without_lp_fee u64, user_quote_amount_out u64, pool, user
            f = [int.from_bytes(body[i:i+8], "little") for i in range(0, 14*8, 8)]
            return {"event": "SellEvent", "timestamp": f[0], "base_amount_in": f[1], "min_quote_amount_out": f[2], "pool_base_reserves": f[5], "pool_quote_reserves": f[6], "quote_amount_out": f[7], "user_quote_amount_out": f[13], "pool": D.base58.b58encode(body[112:144]).decode(), "user": D.base58.b58encode(body[144:176]).decode()}
    except Exception as e:
        return {"event": ev, "_err": str(e)}
    return {"event": ev}

def classify(rec):
    """Add classification fields to a decoded record."""
    top = rec["top"]
    kinds = [t.get("kind") or t.get("ix") for t in top]
    progs = [t["program"] for t in top]
    out = {
        "shape": "|".join(("CB" if p == D.CB else "SYS:" + str(t.get("kind")) if p == D.SYS else "TOK:" + str(t.get("kind")) if p in (D.TOKEN, D.TOKEN22) else "PUMP:" + str(t.get("ix")) if p == D.PUMP else "AMM:" + str(t.get("ix")) if p == D.AMM else "CUSTOM:" + f"{t.get('opcode'):#04x}" if p == D.CUSTOM and t.get('opcode') is not None else "ATA" if p == D.ATA_PROG else "OTHER") for t, p in zip(top, progs)),
        "cu_limit": None, "cu_price": None, "cb_tail_hex": None, "heap": None,
        "nonce": None, "tips": [], "seeded": None, "custom": None, "direct": None,
        "side": None, "venue": None, "mint": None, "route": None,
        "custom_logs": [], "pump_logs": [],
    }
    for t in top:
        if t["program"] == D.CB:
            if t.get("kind") == "SetComputeUnitLimit":
                out["cu_limit"] = t["units"]
                if t["data_len"] > 5:
                    out["cb_tail_hex"] = t["data_hex"][10:]
            elif t.get("kind") == "SetComputeUnitPrice":
                out["cu_price"] = t["micro_lamports"]
                if t["data_len"] > 9:
                    out["cb_tail_hex"] = t["data_hex"][18:]
            elif t.get("kind") == "RequestHeapFrame":
                out["heap"] = t["bytes"]
        elif t["program"] == D.SYS:
            if t.get("kind") == "AdvanceNonceAccount":
                out["nonce"] = t["nonce"]
            elif t.get("kind") == "Transfer" and t["from"] == D.TARGET:
                out["tips"].append({"to": t["to"], "lamports": t["lamports"], "index": t["index"]})
            elif t.get("kind") == "CreateAccountWithSeed":
                out["seeded"] = {"new": t["new"], "seed": t["seed"], "lamports": t["lamports"], "space": t["space"], "owner": t["owner"], "base": t["base"]}
        elif t["program"] == D.CUSTOM:
            out["custom"] = {"opcode": t["opcode"], "data_hex": t["data_hex"], "data_len": t["data_len"], "accounts": t["accounts"], "index": t["index"]}
        elif t["program"] in (D.PUMP, D.AMM):
            if t.get("ix") in ("buy", "buy_exact_sol_in", "buy_v2", "buy_exact_quote_in_v2", "buy_exact_quote_in", "sell", "sell_v2"):
                out["direct"] = {k: v for k, v in t.items() if k not in ("accounts",)}
                out["direct"]["accounts"] = t["accounts"]
    # inner CPIs of the custom ix
    inner_trades = []
    if out["custom"] is not None:
        for ix in rec["inner"].get(str(out["custom"]["index"]), []):
            if ix["program"] in (D.PUMP, D.AMM) and ix.get("ix") not in ("anchor_event", None):
                inner_trades.append({k: v for k, v in ix.items() if k != "accounts"} | {"accounts": ix["accounts"]})
            elif ix["program"] in (D.PUMP, D.AMM) and ix.get("ix") == "anchor_event":
                if ix.get("event") == "TradeEvent":
                    out["trade_event"] = ix["trade"]
                elif ix["program"] == D.AMM:
                    out["amm_event"] = amm_event(ix["data_hex"])
            elif ix["program"] in (D.TOKEN, D.TOKEN22):
                out.setdefault("custom_inner_token", []).append(ix.get("kind"))
            elif ix["program"] == D.SYS:
                out.setdefault("custom_inner_sys", []).append(ix.get("kind"))
    out["inner_trades"] = inner_trades
    # events for direct trades
    if out["direct"] is not None:
        for ix in rec["inner"].get(str(out["direct"]["index"]), []):
            if ix.get("ix") == "anchor_event":
                if ix.get("event") == "TradeEvent":
                    out["trade_event"] = ix["trade"]
                elif ix["program"] == D.AMM:
                    out["amm_event"] = amm_event(ix["data_hex"])
    # side/venue/mint
    tr = None
    if out["direct"]:
        tr = out["direct"]
    elif inner_trades:
        tr = inner_trades[0]
    if tr:
        out["venue"] = tr.get("prog")
        nm = tr.get("ix")
        out["side"] = "BUY" if nm and nm.startswith("buy") else "SELL" if nm and nm.startswith("sell") else None
        out["pump_ix"] = nm
        accs = tr.get("accounts") or []
        if tr.get("prog") == "PUMP":
            out["mint"] = accs[2] if len(accs) > 2 else None
            out["bonding_curve"] = accs[3] if len(accs) > 3 else None
        elif tr.get("prog") == "AMM":
            out["pool"] = accs[0] if accs else None
            out["mint"] = accs[3] if len(accs) > 3 else None
            out["quote_mint"] = accs[4] if len(accs) > 4 else None
    out["route"] = "DIRECT" if out["direct"] else ("CUSTOM" if out["custom"] else "NONE")
    # logs
    for l in rec["logs"]:
        m = LOG_RE.match(l)
        if m:
            s = m.group(1)
            if s.startswith("Instruction:"):
                continue
            out["custom_logs"].append(s[:80])
    # token balance deltas for target
    deltas = {}
    for t in rec["pre_tok"]:
        if t["owner"] == D.TARGET:
            deltas[t["mint"]] = deltas.get(t["mint"], 0) - t["amt"]
    for t in rec["post_tok"]:
        if t["owner"] == D.TARGET:
            deltas[t["mint"]] = deltas.get(t["mint"], 0) + t["amt"]
    out["tok_delta"] = {k: v for k, v in deltas.items() if v != 0}
    out["sol_delta"] = (rec["post_sol"] - rec["pre_sol"]) if rec["pre_sol"] is not None else None
    return out

def main():
    src, dst = sys.argv[1], sys.argv[2]
    n = 0
    shapes = collections.Counter()
    with open(dst, "w") as f:
        for line in open(src):
            raw = json.loads(line)
            if raw.get("missing"):
                continue
            rec = D.decode_tx(raw)
            cls = classify(rec)
            rec.update(cls)
            rec.pop("logs", None)
            rec.pop("keys", None)
            f.write(json.dumps(rec) + "\n")
            n += 1
            shapes[(cls["shape"], "OK" if rec["err"] is None else json.dumps(rec["err"]))] += 1
    print("records", n, file=sys.stderr)
    for k, v in shapes.most_common(60):
        print(v, k)

main()
