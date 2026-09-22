#!/usr/bin/env python3
"""One streaming pass: raw txs_window.jsonl (getTransactionsForAddress full records, incl. transactionIndex)
-> norm.jsonl (full decoded, incl. top/inner/account lists) and norm_slim.jsonl (stats-friendly subset).
Usage: normalize_all.py txs_window.jsonl norm.jsonl norm_slim.jsonl"""
import json, sys, collections, re, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import decode as D
D.load_idl_discs("/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl", "/home/mdghlas/hft_system_decoded/docs/idls/pumpfunammprogram_idl")

AMM_BUY_EVENT = "67f4521f2cf57777"
AMM_SELL_EVENT = "3e2f370aa503dc2a"
LOG_RE = re.compile(r"^Program log: (.*)$")
LIGHTHOUSE = "L2TExMFKdjpN9kozasaurPirfHy9P8sbXoAN1qA3S95"
GSAJ3 = "GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU"
F7HM = "F7hMV94qDyUXuv5HirXYJhU59AjuPfJMFaZFbwzLD62r"

def amm_event(data_hex):
    b = bytes.fromhex(data_hex)
    ev = b[8:16].hex()
    body = b[16:]
    try:
        f = [int.from_bytes(body[i:i+8], "little") for i in range(0, 14*8, 8)]
        if ev == AMM_BUY_EVENT:
            return {"event": "BuyEvent", "timestamp": f[0], "base_amount_out": f[1], "max_quote_amount_in": f[2], "pool_base_reserves": f[5], "pool_quote_reserves": f[6], "quote_amount_in": f[7], "lp_fee": f[9], "protocol_fee": f[11], "user_quote_amount_in": f[13], "pool": D.base58.b58encode(body[112:144]).decode(), "user": D.base58.b58encode(body[144:176]).decode()}
        if ev == AMM_SELL_EVENT:
            return {"event": "SellEvent", "timestamp": f[0], "base_amount_in": f[1], "min_quote_amount_out": f[2], "pool_base_reserves": f[5], "pool_quote_reserves": f[6], "quote_amount_out": f[7], "lp_fee": f[9], "protocol_fee": f[11], "user_quote_amount_out": f[13], "pool": D.base58.b58encode(body[112:144]).decode(), "user": D.base58.b58encode(body[144:176]).decode()}
    except Exception as e:
        return {"event": ev, "_err": str(e)}
    return {"event": ev}

def shape_of(t):
    p = t["program"]
    if p == D.CB: return "CB"
    if p == D.SYS: return "SYS:" + str(t.get("kind"))
    if p in (D.TOKEN, D.TOKEN22): return "TOK:" + str(t.get("kind"))
    if p == D.PUMP: return "PUMP:" + str(t.get("ix"))
    if p == D.AMM: return "AMM:" + str(t.get("ix"))
    if p == D.CUSTOM: return "CUSTOM:" + (f"{t.get('opcode'):#04x}" if t.get('opcode') is not None else "?")
    if p == GSAJ3: return "GSAJ3:" + (f"{t['data_hex'][:2]}" if t.get('data_hex') else "?")
    if p == LIGHTHOUSE: return "LH"
    if p == F7HM: return "F7HM"
    if p == D.ATA_PROG: return "ATA"
    if p == D.FEES: return "FEES"
    return "OTHER"

def classify(rec):
    top = rec["top"]
    out = {
        "shape": "|".join(shape_of(t) for t in top),
        "cu_limit": None, "cu_price": None, "cb_tail_hex": None, "heap": None,
        "nonce": None, "tips": [], "seeded": None, "custom": None, "direct": None,
        "side": None, "venue": None, "mint": None, "route": None, "lighthouse": None,
        "custom_logs": [], "close_account": None, "custom_prog": None,
    }
    for t in top:
        p = t["program"]
        if p == D.CB:
            if t.get("kind") == "SetComputeUnitLimit":
                out["cu_limit"] = t["units"]
                if t["data_len"] > 5: out["cb_tail_hex"] = t["data_hex"][10:]
            elif t.get("kind") == "SetComputeUnitPrice":
                out["cu_price"] = t["micro_lamports"]
                if t["data_len"] > 9: out["cb_tail_hex"] = t["data_hex"][18:]
            elif t.get("kind") == "RequestHeapFrame":
                out["heap"] = t["bytes"]
        elif p == D.SYS:
            if t.get("kind") == "AdvanceNonceAccount":
                out["nonce"] = t["nonce"]
            elif t.get("kind") == "Transfer" and t.get("from") == rec["fee_payer"]:
                out["tips"].append({"to": t["to"], "lamports": t["lamports"], "index": t["index"]})
            elif t.get("kind") == "CreateAccountWithSeed":
                out["seeded"] = {"new": t["new"], "seed": t["seed"], "lamports": t["lamports"], "space": t["space"], "owner": t["owner"], "base": t["base"]}
        elif p in (D.CUSTOM, GSAJ3):
            out["custom"] = {"opcode": t["data_hex"][:2] and int(t["data_hex"][:2], 16), "data_hex": t["data_hex"], "data_len": t["data_len"], "accounts": t.get("accounts") or [D.base58.b58encode(b'').decode()], "index": t["index"], "prog": "CUSTOM" if p == D.CUSTOM else "GSAJ3"}
            out["custom_prog"] = out["custom"]["prog"]
        elif p in (D.PUMP, D.AMM):
            if t.get("ix") in ("buy", "buy_exact_sol_in", "buy_v2", "buy_exact_quote_in_v2", "buy_exact_quote_in", "sell", "sell_v2"):
                out["direct"] = {k: v for k, v in t.items()}
        elif p == LIGHTHOUSE and t["data_len"] >= 12:
            out["lighthouse"] = D.u64(bytes.fromhex(t["data_hex"]), 3)
        elif p in (D.TOKEN, D.TOKEN22) and t.get("kind") == "CloseAccount":
            out["close_account"] = {"account": t.get("account"), "index": t["index"], "token_prog": t.get("token_prog")}
    inner_trades = []
    if out["custom"] is not None:
        for ix in rec["inner"].get(str(out["custom"]["index"]), []):
            if ix["program"] in (D.PUMP, D.AMM) and ix.get("ix") not in ("anchor_event", None):
                inner_trades.append(ix)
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
    if out["direct"] is not None:
        for ix in rec["inner"].get(str(out["direct"]["index"]), []):
            if ix.get("ix") == "anchor_event":
                if ix.get("event") == "TradeEvent":
                    out["trade_event"] = ix["trade"]
                elif ix["program"] == D.AMM:
                    out["amm_event"] = amm_event(ix["data_hex"])
    tr = out["direct"] or (inner_trades[0] if inner_trades else None)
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
    # failed custom txs: mint from custom account #2 (opcodes 7/9/0x1f) - recorded separately
    if out["custom"] and len(out["custom"]["accounts"]) > 2:
        out["custom"]["mint_acct2"] = out["custom"]["accounts"][2]
    out["route"] = "DIRECT" if out["direct"] else ("CUSTOM" if out["custom"] else "NONE")
    for l in rec["logs"]:
        m = LOG_RE.match(l)
        if m:
            s = m.group(1)
            if s.startswith("Instruction:"):
                continue
            out["custom_logs"].append(s[:80])
    deltas = {}
    for t in rec["pre_tok"]:
        if t["owner"] == rec["fee_payer"]:
            deltas[t["mint"]] = deltas.get(t["mint"], 0) - t["amt"]
    for t in rec["post_tok"]:
        if t["owner"] == rec["fee_payer"]:
            deltas[t["mint"]] = deltas.get(t["mint"], 0) + t["amt"]
    out["tok_delta"] = {k: v for k, v in deltas.items() if v != 0}
    out["sol_delta"] = (rec["post_sol"] - rec["pre_sol"]) if rec["pre_sol"] is not None else None
    return out

SLIM_TOP_KEYS = ("program", "kind", "ix", "data_len", "lamports", "units", "micro_lamports", "to", "from", "index", "prog", "n_accts", "seed", "space", "owner", "account", "token_prog", "nonce")

def slim(rec):
    s = {k: rec.get(k) for k in ("sig", "slot", "txi", "blockTime", "err", "fee", "cu", "fee_payer", "n_signers", "n_keys", "has_alt", "shape", "cu_limit", "cu_price", "cb_tail_hex", "heap", "nonce", "tips", "seeded", "side", "venue", "mint", "bonding_curve", "pool", "quote_mint", "route", "pump_ix", "lighthouse", "close_account", "custom_prog", "custom_logs", "trade_event", "amm_event", "tok_delta", "sol_delta", "custom_inner_token", "custom_inner_sys", "pre_sol", "post_sol")}
    s["top"] = [{k: t.get(k) for k in SLIM_TOP_KEYS if t.get(k) is not None} for t in rec["top"]]
    if rec.get("custom"):
        c = rec["custom"]
        s["custom"] = {"opcode": c["opcode"], "data_hex": c["data_hex"], "data_len": c["data_len"], "index": c["index"], "prog": c["prog"], "n_accts": len(c["accounts"]), "mint_acct2": c.get("mint_acct2"), "acct0": c["accounts"][0] if c["accounts"] else None}
    else:
        s["custom"] = None
    if rec.get("direct"):
        d = rec["direct"]
        s["direct"] = {k: v for k, v in d.items() if k not in ("accounts", "data_hex")}
        s["direct"]["n_accts"] = len(d.get("accounts") or [])
    else:
        s["direct"] = None
    s["inner_trades"] = [{k: v for k, v in t.items() if k not in ("accounts", "data_hex", "args_hex")} | {"acct2": (t.get("accounts") or [None, None, None])[2] if len(t.get("accounts") or []) > 2 else None} for t in rec.get("inner_trades", [])]
    s["inner_kinds"] = {k: [(x.get("program")[:6], x.get("kind") or x.get("ix") or x.get("event")) for x in v] for k, v in rec["inner"].items()}
    return s

def main():
    src, dst, dst_slim = sys.argv[1], sys.argv[2], sys.argv[3]
    n = 0
    shapes = collections.Counter()
    with open(dst, "w") as f, open(dst_slim, "w") as g:
        for line in open(src):
            raw = json.loads(line)
            if raw.get("missing") or not raw.get("transaction"):
                continue
            rec = D.decode_tx(raw)
            rec["txi"] = raw.get("transactionIndex")
            cls = classify(rec)
            rec.update(cls)
            rec.pop("logs", None)
            g.write(json.dumps(slim(rec)) + "\n")
            rec.pop("keys", None)
            f.write(json.dumps(rec) + "\n")
            n += 1
            shapes[(cls["shape"], "OK" if rec["err"] is None else json.dumps(rec["err"]))] += 1
            if n % 5000 == 0:
                print("...", n, file=sys.stderr, flush=True)
    print("records", n, file=sys.stderr)
    for k, v in shapes.most_common(80):
        print(v, k)

main()
