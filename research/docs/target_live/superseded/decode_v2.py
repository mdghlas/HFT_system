#!/usr/bin/env python3
"""
Corrected streaming decoder (v2). Fixes three defects found in v1:

 1. TIP ATTRIBUTION. v1 counted every SystemProgram transfer as a target tip.
    Some sampled txs are third-party dust batches that merely *reference* the
    wallet (target SOL delta +1, target is not the fee payer). v2 counts a
    transfer only when the fee payer IS the target, and never counts transfers
    whose destination is the target.
 2. NEW ROUTER OPCODES. 0x0c and 0x12 are marked used:false in
    docs/verified/target_system.json but are live here. Decoded empirically as
    `op | u64 tokens_to_keep` (same 9-byte shape as 0x09) against Meteora
    LanMV9... and Raydium CPMM CPMMoo8L...  -- NEWLY DERIVED, not from spec.
 3. HIDDEN DIRECT TRADES. Top-level Meteora / CPMM trades and tip-less bundle
    fee carriers were falling into other/no_trade_ix.

Seeded-account resolution for the new opcodes is done empirically: the
target-owned token account with the largest decrease. That avoids inventing an
account layout for an opcode the spec does not document.
"""
import json
import math
import os
from collections import Counter, defaultdict

D = os.path.dirname(os.path.abspath(__file__))
BODIES = os.path.join(D, "bodies.jsonl")
OUT = os.path.join(D, "decoded2.jsonl")
AGG = os.path.join(D, "aggregates2.json")

TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"
CUSTOM = "3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA"
SIBLING = "GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
PUMP_AMM = "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"
METEORA = "LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj"
CPMM = "CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C"
SYS = "11111111111111111111111111111111"
CB = "ComputeBudget111111111111111111111111111111"
TOKEN = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
TOKEN22 = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb"
LIGHTHOUSE = "L2TExMFKdjpN9kozasaurPirfHy9P8sbXoAN1qA3S95"
USDC = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"

NONCES = {
    "B6hb9TFcRkM873EueXBVmKRu5nDuBvaMkLY5q5PQfMoi": "engineA_direct",
    "59YRdATerESghxAzt1sj13mwkknrkC9X6UQUfWCZqyoC": "engineB_direct_0x0e",
    "C6LciTeT8gGcw4jByfwPM89Rfpa5jaKzvgqjBgw39ykY": "engineB_direct_0x0e",
    "BqA2ayyTY2VkjiSM6urtYETn6vtjRRnZiRJp3bMfyPfs": "sells",
}
RELAY_PREFIX = [
    ("node1", "node1"), ("noz", "nozomi"), ("TEMPaMeCRFAS", "nozomi"),
    ("b1oom", "bloom"), ("b1ooM", "bloom"), ("B1ooM", "bloom"), ("B1oom", "bloom"),
    ("LandXXx", "LandXXx"), ("J4cL8c22", "J4cL8c22"), ("Sp1x", "Sp1x"),
    ("ste11", "ste11"), ("DiTm", "DiTm"), ("BNA", "BNA"), ("Bna", "BNA"),
    ("astra", "astralane"), ("Astra", "astralane"), ("HEL1US", "helius_sender"),
    ("DttWaMuV", "jito"), ("4ACfpUFo", "helius_sender"), ("ste111J5", "ste11"),
]
# Jito tip accounts; these addresses also appear in the repo's own
# docs/verified/pump_invoker_census.json
JITO = {"96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5",
        "Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY",
        "DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh",
        "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL",
        "ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1zt6iGPaS49",
        "ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt",
        "3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT",
        "HFqU5x63VTqvQss8hp11i4wVV8bD44PvwucfZ2bU7gRe"}
HELIUS_TIP_PREFIX = ["2q5pghRs", "D2L6yPZ2", "4vieeGHP", "2nyhqdwK", "4TQLFNWK",
                     "5VY91ws6", "wyvPkWjV", "3KCKozbA", "9bnz4RSh"]

B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
B58IDX = {c: i for i, c in enumerate(B58)}


def b58decode(s):
    n = 0
    for ch in s:
        n = n * 58 + B58IDX[ch]
    full = n.to_bytes((n.bit_length() + 7) // 8, "big") if n else b""
    return b"\x00" * (len(s) - len(s.lstrip("1"))) + full


def u32(b, o):
    return int.from_bytes(b[o:o + 4], "little")


def u64(b, o):
    return int.from_bytes(b[o:o + 8], "little")


def relay_label(a):
    if a in JITO:
        return "jito"
    for pre, name in RELAY_PREFIX:
        if a.startswith(pre):
            return name
    for pre in HELIUS_TIP_PREFIX:
        if a.startswith(pre):
            return "helius_sender"
    return None


def decode_tx(row):
    res = row["result"]
    meta = res["meta"]
    msg = res["transaction"]["message"]
    keys = list(msg["accountKeys"])
    la = meta.get("loadedAddresses") or {}
    keys += list(la.get("writable") or []) + list(la.get("readonly") or [])
    payer = keys[0] if keys else None
    is_ours = (payer == TARGET)
    logs = meta.get("logMessages") or []
    ixnames = [L.split("Instruction: ", 1)[1].strip()
               for L in logs if "Instruction: " in L]

    o = {"signature": row["signature"], "slot": res["slot"],
         "txi": res.get("transactionIndex"), "blockTime": res.get("blockTime"),
         "landed": meta["err"] is None,
         "err": json.dumps(meta["err"]) if meta["err"] else None,
         "fee": meta["fee"], "cu_consumed": meta.get("computeUnitsConsumed"),
         "n_signers": msg["header"]["numRequiredSignatures"],
         "fee_payer": payer, "ours": is_ours,
         "cu_limit": None, "cu_price": None, "signal_id": None, "lane": None,
         "attempt": None, "sender_class": None, "tail_len": None,
         "route": None, "kind": None, "opcode": None, "venue": None,
         "mint": None, "size": None, "quote": None, "deadline": None,
         "min_out": None, "keep": None, "trigger_wallet": None,
         "trigger_snapshot": None, "tips": [], "tip_total": 0,
         "nonce": None, "lighthouse": False, "close_account": False,
         "tok_pre": None, "tok_post": None, "tok_acct": None,
         "n_ix": len(msg["instructions"]), "ix_names": ixnames[:6]}

    for ix in msg["instructions"]:
        pid = keys[ix["programIdIndex"]]
        data = b58decode(ix["data"]) if ix["data"] else b""
        acc = ix.get("accounts") or []

        if pid == CB and data:
            if data[0] == 2 and len(data) >= 5:
                o["cu_limit"] = u32(data, 1); tail = data[5:]
            elif data[0] == 3 and len(data) >= 9:
                o["cu_price"] = u64(data, 1); tail = data[9:]
            else:
                tail = b""
            if tail:
                o["tail_len"] = len(tail)
                if len(tail) >= 4: o["signal_id"] = u32(tail, 0)
                if len(tail) >= 5: o["lane"] = tail[4]
                if len(tail) >= 7:
                    o["attempt"] = tail[5]; o["sender_class"] = tail[6]

        elif pid == SYS and data:
            idx = u32(data, 0)
            if idx == 2 and len(data) >= 12 and len(acc) > 1:
                dest = keys[acc[1]]
                lam = u64(data, 4)
                # FIX 1: only our own outbound transfers count as tips
                if is_ours and dest != TARGET:
                    o["tips"].append({"dest": dest, "label": relay_label(dest),
                                      "lamports": lam})
                    o["tip_total"] += lam
            elif idx == 4 and acc:
                o["nonce"] = keys[acc[0]]

        elif pid == LIGHTHOUSE:
            o["lighthouse"] = True
        elif pid in (TOKEN, TOKEN22) and data and data[0] == 9:
            o["close_account"] = True

        elif pid in (CUSTOM, SIBLING) and data:
            op = data[0]; o["opcode"] = "0x%02x" % op
            if op == 0x0E and len(data) >= 25:
                o.update(route="router_0x0e_buy_curve_sol", kind="buy", venue="pump_curve",
                         deadline=u64(data, 1), size=u64(data, 9), quote="SOL",
                         min_out=u64(data, 17))
                if len(acc) > 5: o["mint"] = keys[acc[2]]; o["tok_acct"] = keys[acc[5]]
            elif op == 0x1C and len(data) >= 35:
                o.update(route="router_0x1c_buy_after_trigger", kind="buy", venue="pump_curve",
                         deadline=u64(data, 1), size=u64(data, 9), quote="SOL",
                         min_out=u64(data, 17), trigger_snapshot=u64(data, 26))
                if len(acc) > 19:
                    o["mint"] = keys[acc[2]]; o["tok_acct"] = keys[acc[5]]
                    o["trigger_wallet"] = keys[acc[19]]
            elif op == 0x1E and len(data) >= 25:
                o.update(route="router_0x1e_buy_curve_usdc", kind="buy", venue="pump_curve",
                         deadline=u64(data, 1), size=u64(data, 9), quote="USDC",
                         min_out=u64(data, 17))
                if len(acc) > 14: o["mint"] = keys[acc[1]]; o["tok_acct"] = keys[acc[14]]
            elif op == 0x22 and len(data) >= 42:
                o.update(route="router_0x22_buy_amm_after_trigger", kind="buy", venue="pump_amm",
                         deadline=u64(data, 1), size=u64(data, 9), quote="SOL",
                         min_out=u64(data, 17), trigger_snapshot=u64(data, 26))
                if len(acc) > 27:
                    o["mint"] = keys[acc[3]]; o["tok_acct"] = keys[acc[5]]
                    o["trigger_wallet"] = keys[acc[27]]
            elif op == 0x07 and len(data) >= 17:
                o.update(route="router_0x07_sell_curve_sol", kind="sell", venue="pump_curve",
                         keep=u64(data, 1), min_out=u64(data, 9))
                if len(acc) > 5: o["mint"] = keys[acc[2]]; o["tok_acct"] = keys[acc[5]]
            elif op == 0x09 and len(data) >= 9:
                o.update(route="router_0x09_sell_amm", kind="sell", venue="pump_amm",
                         keep=u64(data, 1))
                if len(acc) > 5: o["mint"] = keys[acc[3]]; o["tok_acct"] = keys[acc[5]]
            elif op == 0x1F and len(data) >= 17:
                o.update(route="router_0x1f_sell_curve_usdc", kind="sell", venue="pump_curve",
                         keep=u64(data, 1), min_out=u64(data, 9))
                if len(acc) > 14: o["mint"] = keys[acc[1]]; o["tok_acct"] = keys[acc[14]]
            # FIX 2: newly-live opcodes, empirically decoded
            elif op == 0x0C and len(data) >= 9:
                o.update(route="router_0x0c_sell_meteora", kind="sell",
                         venue="meteora_LanMV9", keep=u64(data, 1))
            elif op == 0x12 and len(data) >= 9:
                o.update(route="router_0x12_sell_cpmm", kind="sell",
                         venue="raydium_cpmm", keep=u64(data, 1))
            else:
                o["route"] = "router_unknown_%s" % o["opcode"]

        elif pid == PUMP and len(data) >= 16:
            d8 = list(data[:8])
            if d8 == [56, 252, 116, 8, 158, 223, 205, 95]:
                o.update(route="direct_pump_buy_exact_sol_in", kind="buy", venue="pump_curve",
                         size=u64(data, 8), quote="SOL", min_out=u64(data, 16))
                if len(acc) > 5: o["mint"] = keys[acc[2]]; o["tok_acct"] = keys[acc[5]]
            elif d8 == [194, 171, 28, 70, 104, 77, 91, 47]:
                o.update(route="direct_pump_buy_exact_quote_in_v2", kind="buy",
                         venue="pump_curve", size=u64(data, 8), quote="USDC",
                         min_out=u64(data, 16))
                if len(acc) > 14: o["mint"] = keys[acc[1]]; o["tok_acct"] = keys[acc[14]]
            else:
                o["route"] = "direct_pump_other"
        elif pid == PUMP_AMM and len(data) >= 16:
            if list(data[:8]) == [198, 46, 21, 82, 180, 217, 232, 112]:
                o.update(route="direct_amm_buy_exact_quote_in", kind="buy", venue="pump_amm",
                         size=u64(data, 8), quote="SOL", min_out=u64(data, 16))
                if len(acc) > 5: o["mint"] = keys[acc[3]]; o["tok_acct"] = keys[acc[5]]
            else:
                o["route"] = "direct_amm_other"
        # FIX 3: top-level trades on the new venues
        elif pid == METEORA:
            nm = "BuyExactIn" if "BuyExactIn" in ixnames else (
                 "SellExactIn" if "SellExactIn" in ixnames else "?")
            o.update(route="direct_meteora_" + nm, venue="meteora_LanMV9",
                     kind="buy" if nm == "BuyExactIn" else
                          ("sell" if nm == "SellExactIn" else None))
        elif pid == CPMM:
            o.update(route="direct_cpmm_SwapBaseInput", venue="raydium_cpmm")

    # tip-less / trade-less fee carrier (bundle mode)
    if o["route"] is None:
        if o["n_ix"] <= 2 and o["cu_limit"] is not None and o["fee"] > 100000:
            o["route"] = "bundle_fee_carrier"
        elif not is_ours:
            o["route"] = "third_party_references_wallet"
        else:
            o["route"] = "other/no_trade_ix"

    # token balances; empirical fallback for opcodes with no documented layout
    tb_pre = {t["accountIndex"]: t for t in (meta.get("preTokenBalances") or [])}
    tb_post = {t["accountIndex"]: t for t in (meta.get("postTokenBalances") or [])}
    if o["tok_acct"]:
        try:
            ti = keys.index(o["tok_acct"])
            if ti in tb_pre: o["tok_pre"] = int(tb_pre[ti]["uiTokenAmount"]["amount"])
            if ti in tb_post: o["tok_post"] = int(tb_post[ti]["uiTokenAmount"]["amount"])
        except ValueError:
            pass
    elif o["kind"] == "sell" and o["landed"]:
        best = None
        for i in set(tb_pre) | set(tb_post):
            owner = (tb_pre.get(i) or tb_post.get(i)).get("owner")
            if owner != TARGET:
                continue
            pre = int(tb_pre[i]["uiTokenAmount"]["amount"]) if i in tb_pre else 0
            post = int(tb_post[i]["uiTokenAmount"]["amount"]) if i in tb_post else 0
            if pre - post > 0 and (best is None or pre - post > best[0]):
                best = (pre - post, i, pre, post)
        if best:
            _, i, pre, post = best
            o["tok_pre"], o["tok_post"] = pre, post
            o["tok_acct"] = keys[i]
            o["mint"] = (tb_pre.get(i) or tb_post.get(i)).get("mint")

    prio = 0
    if o["cu_price"] is not None and o["cu_limit"] is not None:
        prio = math.ceil(o["cu_price"] * o["cu_limit"] / 1_000_000)
    o["prio_fee"] = prio
    o["fee_expected"] = 5000 * o["n_signers"] + prio
    o["fee_ok"] = (o["fee_expected"] == o["fee"])
    o["fee_testable"] = not (o["cu_price"] is not None and o["cu_limit"] is None)
    return o


def main():
    A = {"n": 0, "ours": 0, "foreign": 0, "landed": 0, "failed": 0,
         "routes": Counter(), "routes_landed": Counter(), "routes_failed": Counter(),
         "venues": Counter(), "fee_ok": 0, "fee_bad": 0, "fee_untestable": 0,
         "fee_ok_landed": 0, "fee_ok_failed": 0, "mismatch": [],
         "tips_n": Counter(), "tips_lamports": Counter(), "tip_values": Counter(),
         "unlabeled": Counter(), "sizes": Counter(), "signal_ids": Counter(),
         "triggers": Counter(), "sig2trig": defaultdict(set),
         "cost": defaultdict(lambda: {"n": 0, "fee": 0, "prio": 0, "tip": 0}),
         "nonce_use": Counter(), "tail_len": Counter(), "cu_limits": Counter()}
    fo = open(OUT, "w")
    with open(BODIES) as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            if not row.get("result"):
                continue
            d = decode_tx(row)
            fo.write(json.dumps(d, separators=(",", ":")) + "\n")
            del row
            A["n"] += 1
            if not d["ours"]:
                A["foreign"] += 1
                A["routes"][d["route"]] += 1
                continue
            A["ours"] += 1
            L = d["landed"]
            A["landed" if L else "failed"] += 1
            A["routes"][d["route"]] += 1
            A["routes_landed" if L else "routes_failed"][d["route"]] += 1
            if d["venue"]:
                A["venues"][(d["venue"], d["kind"] or "?")] += 1
            if d["fee_testable"]:
                if d["fee_ok"]:
                    A["fee_ok"] += 1
                    A["fee_ok_landed" if L else "fee_ok_failed"] += 1
                else:
                    A["fee_bad"] += 1
                    if len(A["mismatch"]) < 20:
                        A["mismatch"].append({k: d[k] for k in
                            ("signature", "route", "fee", "fee_expected",
                             "cu_price", "cu_limit", "n_signers", "landed")})
            else:
                A["fee_untestable"] += 1
            c = A["cost"][(d["route"], "landed" if L else "failed")]
            c["n"] += 1; c["fee"] += d["fee"]; c["prio"] += d["prio_fee"]
            c["tip"] += d["tip_total"]
            for t in d["tips"]:
                lbl = t["label"] or "UNLABELED"
                A["tips_n"][lbl] += 1
                if L:
                    A["tips_lamports"][lbl] += t["lamports"]
                A["tip_values"][t["lamports"]] += 1
                if not t["label"]:
                    A["unlabeled"][t["dest"]] += 1
            if d["cu_limit"] is not None: A["cu_limits"][d["cu_limit"]] += 1
            if d["tail_len"]: A["tail_len"][d["tail_len"]] += 1
            if d["signal_id"] is not None: A["signal_ids"][d["signal_id"]] += 1
            if d["trigger_wallet"]:
                A["triggers"][d["trigger_wallet"]] += 1
                if d["signal_id"] is not None:
                    A["sig2trig"][d["signal_id"]].add(d["trigger_wallet"])
            if d["nonce"]: A["nonce_use"][NONCES.get(d["nonce"], d["nonce"][:8])] += 1
            if d["kind"] == "buy" and d["size"]:
                div = 1e6 if d["quote"] == "USDC" else 1e9
                A["sizes"][(d["route"], d["quote"], round(d["size"] / div, 4))] += 1
    fo.close()
    out = {k: (dict(v.most_common()) if isinstance(v, Counter) else v)
           for k, v in A.items() if k not in ("cost", "sig2trig", "venues", "sizes")}
    out["venues"] = {"%s|%s" % k: v for k, v in A["venues"].most_common()}
    out["sizes"] = {"%s|%s|%s" % k: v for k, v in A["sizes"].most_common()}
    out["sig2trig"] = {str(k): sorted(v) for k, v in A["sig2trig"].items()}
    out["cost"] = {"%s|%s" % k: v for k, v in A["cost"].items()}
    out["unlabeled"] = dict(A["unlabeled"].most_common())
    with open(AGG, "w") as fh:
        json.dump(out, fh, indent=1, default=str)
    print(json.dumps({"n": A["n"], "ours": A["ours"], "foreign": A["foreign"],
                      "landed": A["landed"], "failed": A["failed"],
                      "fee_identity": {"ok": A["fee_ok"], "bad": A["fee_bad"],
                                       "untestable": A["fee_untestable"]},
                      "routes": dict(A["routes"].most_common()),
                      "venues": out["venues"],
                      "tips_n": dict(A["tips_n"].most_common())}, indent=1))


if __name__ == "__main__":
    main()
