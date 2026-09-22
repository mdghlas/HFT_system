#!/usr/bin/env python3
"""
decode_v3.py -- streaming decoder + the full analysis, in one re-runnable script.

Fixes applied vs decode_v2.py (each verified against code and data first):

  D1 (critical) FAILED SELLS LOST THEIR MINT. v2 resolved the seeded token
      account only for `kind=="sell" and landed`, selecting by `pre - post > 0`.
      On a failed transaction state reverts, so pre == post and the test can
      never fire: measured 43/43 failed 0x0c/0x12 decoded with mint=None.
      FIX: the sold account is the target-owned token account that appears
      EARLIEST in the instruction's own account list. Scored against landed
      ground truth (the account whose post balance == the keep field) this rule
      is 54/54 correct with 0 wrong, beating slot-5 (43/54) and largest-pre
      (49/54); unlike a hardcoded slot it survives the account-shift variant
      seen on 2 ProgramFailedToComplete transactions. Applied to landed AND
      failed, so failed sells now carry mint, token account and pre-balance.
  D2 (major) TIPS VS TREASURY SWEEPS. v2 counted every outbound SystemProgram
      transfer as a tip, including the balance-restoring treasury sweeps the
      blueprint documents (math_engine_blueprint.json:46-50, 113 sweeps/48h,
      ~11.6 SOL each). FIX: only transfers to a labelled relay count as tips;
      sweep destinations are booked separately; anything else is UNLABELED and
      reported, never silently added to the tip total.
  D3 (major) HARDCODED USDC / 1e6. v2 wrote quote="USDC" as a literal on 0x1e
      and buy_exact_quote_in_v2 and then scaled by 1e6. Measured: the quote mint
      sits at instruction account 2 on 0x1f (34/34) and quote_in_v2 (8/8), and at
      account 4 on 0x09 (9/9), and is never USDC. FIX: read the quote mint from
      the account list and take its decimals from the transaction's own token
      balances; never assume a scale.
  D4 (major) UNSAVED ANALYSIS. The report's headline numbers came from scripts
      that were never saved. FIX: chunk arithmetic, ladder grouping, tick gaps,
      skip-rule windows, failure-cost projection and the error census are all
      computed here and written to analysis.json.
  D5 (major) DEGENERATE FEE IDENTITY. "197/197" collapsed to 5000==5000 on the
      151 rows with no priority fee. FIX: the identity is reported stratified --
      rows that actually exercise the priority term, rows that are trivial, and
      whether the signer multiplier was exercised at all.
  D6 (minor) PROGRAM ID UNRECORDED. The invoked program id is now written to
      every row, so the GsaJ3-vs-3hGf claim is checkable from the output.
  D7 (minor) LOG-SCAN DIRECTION. Top-level Meteora/CPMM direction came from a
      whole-transaction log scan that includes inner CPI logs. FIX: dispatch on
      the instruction's own 8-byte discriminator; unknown ones are labelled
      unknown rather than assumed, and kind is set explicitly.
  D8 (minor) CARRIER HEURISTIC. Bundle carrier was fee>100000 and n_ix<=2. FIX:
      identify it by the documented cu_limit==304 template.
  D9 (major) TORN LINE CRASH. v2 called json.loads with no guard. FIX: tolerated
      and counted.
"""
import json
import math
import os
import sys
from collections import Counter, defaultdict

D = os.path.dirname(os.path.abspath(__file__))
BODIES = os.path.join(D, "bodies.jsonl")
SIGS = os.path.join(D, "sigs_frozen2.jsonl")
OUT = os.path.join(D, "decoded3.jsonl")
AGG = os.path.join(D, "aggregates3.json")
ANALYSIS = os.path.join(D, "analysis.json")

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

# math_engine_blueprint.json:46-50 -- internal treasury movement, NOT tips (D2)
SWEEP_DESTS = {
    "9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns": "treasury_main",
    "GBXnrHXZENJZrpCHjSX177XR78e9Pmjmawp2ZukiJcv6": "treasury_2",
    "3UEJbmddD8zWDKUKZQieGQwTEXrHhyy3MXbsNk6pZFnq": "treasury_3",
}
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

# D7: top-level venue instructions dispatched by their own discriminator
VENUE_DISC = {
    "faea0d7bd59c13ec": ("meteora_BuyExactIn", "buy", "meteora_LanMV9"),
    "8fbe5adac41e33de": ("cpmm_SwapBaseInput", None, "raydium_cpmm"),
}
SELL_OPS = {0x07, 0x09, 0x0c, 0x12, 0x1f}
QUOTE_SLOT = {0x1f: 2, 0x09: 4}   # D3, measured 34/34 and 9/9
BASE_SLOT = {0x07: 2, 0x09: 3, 0x0e: 2, 0x1c: 2, 0x1f: 1, 0x1e: 1, 0x22: 3}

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
    # v1 transactions (mainnet since ~2026-09-15) carry the compute budget in the message itself
    tc = msg.get("transactionConfig") or {}
    keys = list(msg["accountKeys"])
    la = meta.get("loadedAddresses") or {}
    keys += list(la.get("writable") or []) + list(la.get("readonly") or [])
    payer = keys[0] if keys else None
    is_ours = (payer == TARGET)

    tb_pre = {t["accountIndex"]: t for t in (meta.get("preTokenBalances") or [])}
    tb_post = {t["accountIndex"]: t for t in (meta.get("postTokenBalances") or [])}
    owned = {i for i in set(tb_pre) | set(tb_post)
             if (tb_pre.get(i) or tb_post.get(i)).get("owner") == TARGET}
    dec_of = {}
    for t in list(tb_pre.values()) + list(tb_post.values()):
        dec_of[t["mint"]] = t["uiTokenAmount"].get("decimals")

    o = {"signature": row["signature"], "slot": res["slot"],
         "txi": res.get("transactionIndex"), "blockTime": res.get("blockTime"),
         "landed": meta["err"] is None,
         "err": json.dumps(meta["err"]) if meta["err"] else None,
         "fee": meta["fee"], "cu_consumed": meta.get("computeUnitsConsumed"),
         "n_signers": msg["header"]["numRequiredSignatures"],
         "fee_payer": payer, "ours": is_ours,
         "cu_limit": None, "cu_price": None, "signal_id": None, "lane": None,
         "attempt": None, "sender_class": None, "tail_len": None,
         "route": None, "kind": None, "opcode": None, "pid": None, "venue": None,
         "mint": None, "size": None, "quote_mint": None, "quote_dec": None,
         "size_scaled": None, "deadline": None,
         "min_out": None, "keep": None, "trigger_wallet": None,
         "trigger_snapshot": None, "tips": [], "tip_total": 0,
         "sweeps": [], "sweep_total": 0, "unlabeled_out": [],
         "nonce": None, "lighthouse": False, "close_account": False,
         "tok_pre": None, "tok_post": None, "tok_acct": None,
         "acct_rule": None,
         "n_ix": len(msg["instructions"])}
    o["tx_version"] = res.get("version")
    o["v1_priority_fee"] = tc.get("priorityFee") if tc else None
    o["cost_units"] = meta.get("costUnits")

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
                if is_ours and dest != TARGET:
                    lbl = relay_label(dest)
                    if lbl:                       # D2: only labelled relays are tips
                        o["tips"].append({"dest": dest, "label": lbl, "lamports": lam})
                        o["tip_total"] += lam
                    elif dest in SWEEP_DESTS:
                        o["sweeps"].append({"dest": dest, "label": SWEEP_DESTS[dest],
                                            "lamports": lam})
                        o["sweep_total"] += lam
                    else:
                        o["unlabeled_out"].append({"dest": dest, "lamports": lam})
            elif idx == 4 and acc:
                o["nonce"] = keys[acc[0]]

        elif pid == LIGHTHOUSE:
            o["lighthouse"] = True
        elif pid in (TOKEN, TOKEN22) and data and data[0] == 9:
            o["close_account"] = True

        elif pid in (CUSTOM, SIBLING) and data:
            op = data[0]
            o["opcode"] = "0x%02x" % op
            o["pid"] = pid                                   # D6
            if op == 0x0E and len(data) >= 25:
                o.update(route="router_0x0e_buy_curve_sol", kind="buy", venue="pump_curve",
                         deadline=u64(data, 1), size=u64(data, 9), min_out=u64(data, 17))
                o["quote_mint"] = "SOL"
                if len(acc) > 5: o["mint"] = keys[acc[2]]; o["tok_acct"] = keys[acc[5]]
            elif op == 0x1C and len(data) >= 35:
                o.update(route="router_0x1c_buy_after_trigger", kind="buy", venue="pump_curve",
                         deadline=u64(data, 1), size=u64(data, 9),
                         min_out=u64(data, 17), trigger_snapshot=u64(data, 26))
                o["quote_mint"] = "SOL"
                if len(acc) > 19:
                    o["mint"] = keys[acc[2]]; o["tok_acct"] = keys[acc[5]]
                    o["trigger_wallet"] = keys[acc[19]]
            elif op == 0x1E and len(data) >= 25:
                o.update(route="router_0x1e_buy_curve_quoted", kind="buy", venue="pump_curve",
                         deadline=u64(data, 1), size=u64(data, 9), min_out=u64(data, 17))
                if len(acc) > 14: o["mint"] = keys[acc[1]]; o["tok_acct"] = keys[acc[14]]
                if len(acc) > 2: o["quote_mint"] = keys[acc[2]]      # D3
            elif op == 0x22 and len(data) >= 42:
                o.update(route="router_0x22_buy_amm_after_trigger", kind="buy", venue="pump_amm",
                         deadline=u64(data, 1), size=u64(data, 9),
                         min_out=u64(data, 17), trigger_snapshot=u64(data, 26))
                o["quote_mint"] = "SOL"
                if len(acc) > 27:
                    o["mint"] = keys[acc[3]]; o["tok_acct"] = keys[acc[5]]
                    o["trigger_wallet"] = keys[acc[27]]
            elif op == 0x07 and len(data) >= 17:
                o.update(route="router_0x07_sell_curve_sol", kind="sell", venue="pump_curve",
                         keep=u64(data, 1), min_out=u64(data, 9))
                o["quote_mint"] = "SOL"
            elif op == 0x09 and len(data) >= 9:
                o.update(route="router_0x09_sell_amm", kind="sell", venue="pump_amm",
                         keep=u64(data, 1))
                if len(acc) > 4: o["quote_mint"] = keys[acc[4]]      # D3
            elif op == 0x1F and len(data) >= 17:
                o.update(route="router_0x1f_sell_curve_quoted", kind="sell", venue="pump_curve",
                         keep=u64(data, 1), min_out=u64(data, 9))
                if len(acc) > 2: o["quote_mint"] = keys[acc[2]]      # D3
            elif op == 0x0C and len(data) >= 9:
                o.update(route="router_0x0c_sell_meteora", kind="sell",
                         venue="meteora_LanMV9", keep=u64(data, 1))
            elif op == 0x12 and len(data) >= 9:
                o.update(route="router_0x12_sell_cpmm", kind="sell",
                         venue="raydium_cpmm", keep=u64(data, 1))
            else:
                o["route"] = "router_unknown_%s" % o["opcode"]

            # D1: resolve the sold account from the instruction's own accounts.
            if o["kind"] == "sell":
                cands = [i for i in dict.fromkeys(acc) if i in owned]
                if cands:
                    i = cands[0]          # earliest-referenced; 54/54 on landed truth
                    rec = tb_pre.get(i) or tb_post.get(i)
                    o["tok_acct"] = keys[i]
                    o["mint"] = rec.get("mint")
                    o["tok_pre"] = int(tb_pre[i]["uiTokenAmount"]["amount"]) if i in tb_pre else None
                    o["tok_post"] = int(tb_post[i]["uiTokenAmount"]["amount"]) if i in tb_post else None
                    o["acct_rule"] = "earliest_owned_in_ix"
                else:
                    o["acct_rule"] = "no_owned_token_acct"
                    bs = BASE_SLOT.get(op)
                    if bs is not None and len(acc) > bs:
                        o["mint"] = keys[acc[bs]]

        elif pid == PUMP and len(data) >= 16:
            d8 = list(data[:8])
            o["pid"] = pid
            if d8 == [56, 252, 116, 8, 158, 223, 205, 95]:
                o.update(route="direct_pump_buy_exact_sol_in", kind="buy", venue="pump_curve",
                         size=u64(data, 8), min_out=u64(data, 16))
                o["quote_mint"] = "SOL"
                if len(acc) > 5: o["mint"] = keys[acc[2]]; o["tok_acct"] = keys[acc[5]]
            elif d8 == [194, 171, 28, 70, 104, 77, 91, 47]:
                o.update(route="direct_pump_buy_exact_quote_in_v2", kind="buy",
                         venue="pump_curve", size=u64(data, 8), min_out=u64(data, 16))
                if len(acc) > 14: o["mint"] = keys[acc[1]]; o["tok_acct"] = keys[acc[14]]
                if len(acc) > 2: o["quote_mint"] = keys[acc[2]]      # D3
            else:
                o["route"] = "direct_pump_other"
        elif pid == PUMP_AMM and len(data) >= 16:
            o["pid"] = pid
            if list(data[:8]) == [198, 46, 21, 82, 180, 217, 232, 112]:
                o.update(route="direct_amm_buy_exact_quote_in", kind="buy", venue="pump_amm",
                         size=u64(data, 8), min_out=u64(data, 16))
                o["quote_mint"] = "SOL"
                if len(acc) > 5: o["mint"] = keys[acc[3]]; o["tok_acct"] = keys[acc[5]]
            else:
                o["route"] = "direct_amm_other"
        elif pid in (METEORA, CPMM) and data:
            o["pid"] = pid
            h = bytes(data[:8]).hex()
            nm, kind, venue = VENUE_DISC.get(
                h, ("unknown_disc_" + h, None,
                    "meteora_LanMV9" if pid == METEORA else "raydium_cpmm"))
            o.update(route="direct_" + nm, venue=venue, kind=kind)   # D7

    if o["route"] is None:
        if o["cu_limit"] == 304 and o["n_ix"] <= 2:                  # D8
            o["route"] = "bundle_fee_carrier"
        elif not is_ours:
            o["route"] = "third_party_references_wallet"
        else:
            o["route"] = "other/no_trade_ix"

    if o["tok_acct"] and o["tok_pre"] is None and o["tok_post"] is None:
        try:
            ti = keys.index(o["tok_acct"])
            if ti in tb_pre: o["tok_pre"] = int(tb_pre[ti]["uiTokenAmount"]["amount"])
            if ti in tb_post: o["tok_post"] = int(tb_post[ti]["uiTokenAmount"]["amount"])
        except ValueError:
            pass

    if o["quote_mint"] and o["quote_mint"] != "SOL":
        o["quote_dec"] = dec_of.get(o["quote_mint"])
    elif o["quote_mint"] == "SOL":
        o["quote_dec"] = 9
    if o["size"] is not None and o["quote_dec"] is not None:
        o["size_scaled"] = o["size"] / (10 ** o["quote_dec"])        # D3

    if tc and o["cu_limit"] is None and tc.get("computeUnitLimit") is not None:
        o["cu_limit"] = tc["computeUnitLimit"]
    prio = 0
    if o["cu_price"] is not None and o["cu_limit"] is not None:
        prio = math.ceil(o["cu_price"] * o["cu_limit"] / 1_000_000)
    o["prio_fee"] = prio
    o["fee_expected"] = 5000 * o["n_signers"] + prio
    o["fee_ok"] = (o["fee_expected"] == o["fee"])
    o["fee_testable"] = not (o["cu_price"] is not None and o["cu_limit"] is None)
    if tc and tc.get("priorityFee") is not None:
        o["fee_testable"] = False  # v1 priorityFee unit not yet verified against the paid fee
    o["fee_nontrivial"] = prio > 0                                   # D5
    return o


def pct_seq(R, keeps):
    """Recover P_k from the keep ladder: keep_k = R - (R//100)*cumP_k."""
    unit = R // 100
    if unit <= 0:
        return None
    out, prev = [], 0
    for k in keeps:
        cum = (R - k) / unit
        out.append(round(cum - prev, 1))
        prev = cum
    return out


def main():
    A = {"n": 0, "torn_lines": 0, "null_result": 0, "ours": 0, "foreign": 0,
         "landed": 0, "failed": 0,
         "routes": Counter(), "routes_landed": Counter(), "routes_failed": Counter(),
         "venues": Counter(), "opcode_pid": Counter(),
         "fee_ok": 0, "fee_bad": 0, "fee_untestable": 0,
         "fee_ok_nontrivial": 0, "fee_bad_nontrivial": 0, "fee_trivial": 0,
         "signers": Counter(), "mismatch": [],
         "tips_n": Counter(), "tips_lamports_landed": Counter(),
         "tip_values": Counter(), "unlabeled_out": Counter(),
         "sweeps_n": Counter(), "sweeps_lamports": Counter(),
         "sizes": Counter(), "signal_ids": Counter(),
         "triggers": Counter(), "sig2trig": defaultdict(set), "trig2sig": defaultdict(set),
         "cost": defaultdict(lambda: {"n": 0, "fee": 0, "prio": 0, "tip": 0}),
         "err_codes_sample": Counter(), "err_by_opcode": Counter(),
         "err_fee": defaultdict(lambda: {"n": 0, "fee": 0}),
         "nonce_use": Counter(), "tail_len": Counter(), "cu_limits": Counter(),
         "quote_mints": Counter(), "sell_mint_resolved": Counter()}
    sells = []
    fo = open(OUT, "w")
    with open(BODIES) as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                row = json.loads(line)          # D9
            except ValueError:
                A["torn_lines"] += 1
                continue
            if not row.get("result"):
                A["null_result"] += 1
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
            if d["opcode"] and d["pid"]:
                A["opcode_pid"][(d["opcode"], d["pid"][:5])] += 1
            A["signers"][d["n_signers"]] += 1
            if d["fee_testable"]:
                if d["fee_ok"]:
                    A["fee_ok"] += 1
                    if d["fee_nontrivial"]: A["fee_ok_nontrivial"] += 1
                    else: A["fee_trivial"] += 1
                else:
                    A["fee_bad"] += 1
                    if d["fee_nontrivial"]: A["fee_bad_nontrivial"] += 1
                    if len(A["mismatch"]) < 20:
                        A["mismatch"].append({k: d[k] for k in
                            ("signature", "route", "fee", "fee_expected",
                             "cu_price", "cu_limit", "n_signers", "landed")})
            else:
                A["fee_untestable"] += 1
            c = A["cost"][(d["route"], "landed" if L else "failed")]
            c["n"] += 1; c["fee"] += d["fee"]; c["prio"] += d["prio_fee"]
            c["tip"] += d["tip_total"]
            if not L and d["err"]:
                A["err_codes_sample"][d["err"]] += 1
                A["err_by_opcode"][(d["err"], d["opcode"] or d["route"])] += 1
                e = A["err_fee"][d["err"]]
                e["n"] += 1; e["fee"] += d["fee"]
            for t in d["tips"]:
                A["tips_n"][t["label"]] += 1
                if L: A["tips_lamports_landed"][t["label"]] += t["lamports"]
                A["tip_values"][t["lamports"]] += 1
            for s in d["sweeps"]:
                A["sweeps_n"][s["label"]] += 1
                if L: A["sweeps_lamports"][s["label"]] += s["lamports"]
            for u in d["unlabeled_out"]:
                A["unlabeled_out"][u["dest"]] += 1
            if d["cu_limit"] is not None: A["cu_limits"][d["cu_limit"]] += 1
            if d["tail_len"]: A["tail_len"][d["tail_len"]] += 1
            if d["signal_id"] is not None: A["signal_ids"][d["signal_id"]] += 1
            if d["trigger_wallet"]:
                A["triggers"][d["trigger_wallet"]] += 1
                if d["signal_id"] is not None:
                    A["sig2trig"][d["signal_id"]].add(d["trigger_wallet"])
                    A["trig2sig"][d["trigger_wallet"]].add(d["signal_id"])
            if d["nonce"]: A["nonce_use"][NONCES.get(d["nonce"], d["nonce"][:8])] += 1
            if d["quote_mint"]: A["quote_mints"][(d["quote_mint"], d["quote_dec"])] += 1
            if d["kind"] == "buy" and d["size"]:
                A["sizes"][(d["route"], (d["quote_mint"] or "?")[:12],
                            round(d["size_scaled"], 4) if d["size_scaled"] is not None
                            else d["size"])] += 1
            if d["kind"] == "sell":
                A["sell_mint_resolved"][("landed" if L else "failed",
                                         "mint" if d["mint"] else "NO_MINT")] += 1
                sells.append((d["mint"], d["tok_acct"], d["slot"], d["keep"],
                              d["tok_pre"], d["tok_post"], L, d["opcode"],
                              d["signature"], d["venue"]))
    fo.close()

    # ---------------------------------------------------------------- D4
    an = {}
    # chunk arithmetic + ladder groups
    groups = defaultdict(list)
    for m, ta, slot, keep, pre, post, L, op, sig, ven in sells:
        if m and ta:
            groups[(m, ta)].append((slot, keep, pre, post, L, op, sig, ven))
    keep_eq_post = [0, 0]
    grid = [0, 0]
    ladders = []
    gaps = Counter()
    for (m, ta), rows in groups.items():
        rows.sort(key=lambda r: tuple(-1 if x is None else x for x in r[:2]))
        for slot, keep, pre, post, L, op, sig, ven in rows:
            if L and keep and post is not None:
                keep_eq_post[0 if post == keep else 1] += 1
        landed_rows = [r for r in rows if r[4] and r[1]]
        if len(landed_rows) >= 2:
            for a, b in zip(landed_rows, landed_rows[1:]):
                gaps[b[0] - a[0]] += 1
        Rs = [r[2] for r in landed_rows if r[2] is not None]
        if Rs and landed_rows:
            R = max(Rs)
            keeps = [r[1] for r in landed_rows]
            unit = R // 100
            if unit > 0:
                okk = sum(1 for k in keeps
                          if any(k == R - unit * c for c in range(1, 101)))
                grid[0] += okk
                grid[1] += len(keeps) - okk
                P = pct_seq(R, keeps)
                if P:
                    ladders.append({"mint": m[:10], "venue": landed_rows[0][7],
                                    "R": R, "n_chunks": len(keeps), "P": P})
    an["chunk_arithmetic"] = {
        "post_balance_equals_keep": {"match": keep_eq_post[0], "mismatch": keep_eq_post[1]},
        "grid_keep_k_eq_R_minus_unit_cumP": {"match": grid[0], "mismatch": grid[1],
            "note": "only defined where the ladder start R is inside the fetched window"},
        "ladder_groups": len(groups),
        "recovered_P_sequences": ladders[:60],
    }
    an["inter_chunk_slot_gaps"] = dict(sorted(gaps.items()))

    # skip-rule windows, against the COMPLETE signature list
    allsigs = []
    if os.path.exists(SIGS):
        with open(SIGS) as fh:
            for line in fh:
                line = line.strip()
                if not line:
                    continue
                try:
                    r = json.loads(line)
                except ValueError:
                    continue
                allsigs.append((r.get("slot"), r["signature"]))
    allsigs.sort()
    slots_sorted = [s for s, _ in allsigs]
    import bisect
    skip = []
    for (m, ta), rows in groups.items():
        rows.sort(key=lambda r: tuple(-1 if x is None else x for x in r[:2]))
        lr = [r for r in rows if r[4] and r[1]]
        for a, b in zip(lr, lr[1:]):
            g = b[0] - a[0]
            if g >= 14:
                lo = bisect.bisect_right(slots_sorted, a[0])
                hi = bisect.bisect_left(slots_sorted, b[0])
                skip.append({"mint": m[:10], "gap_slots": g,
                             "slot_from": a[0], "slot_to": b[0],
                             "wallet_txs_inside_window": hi - lo})
    an["skip_rule_windows"] = {
        "n_windows": len(skip), "windows": skip[:80],
        "caveat": "a doubled interval with no transaction is the SYMPTOM of the "
                  "momentum-hold skip, not its predicate. The blueprint defines the "
                  "rule on price_at_tick >= 1.1x previous chunk price or net buy "
                  "flow > 0; neither was fetched, so a dropped send or relay outage "
                  "produces an identical signature. Consistent with, not confirmation of.",
    }

    # corpus error census + failure-cost projection
    corpus_err = Counter()
    corpus_landed = corpus_failed = 0
    for line in open(SIGS):
        line = line.strip()
        if not line:
            continue
        try:
            r = json.loads(line)
        except ValueError:
            continue
        if r.get("err") is None:
            corpus_landed += 1
        else:
            corpus_failed += 1
            corpus_err[json.dumps(r["err"])] += 1
    means = {k: (v["fee"] / v["n"]) for k, v in A["err_fee"].items() if v["n"] > 0}
    overall = (sum(v["fee"] for v in A["err_fee"].values()) /
               max(sum(v["n"] for v in A["err_fee"].values()), 1))
    proj = covered = 0
    for code, n in corpus_err.items():
        if code in means:
            proj += n * means[code]; covered += n
        else:
            proj += n * overall
    an["corpus"] = {"records": corpus_landed + corpus_failed,
                    "landed": corpus_landed, "failed": corpus_failed,
                    "top_error_codes": dict(corpus_err.most_common(15))}
    an["failure_cost_projection"] = {
        "projected_lamports": round(proj),
        "projected_sol": round(proj / 1e9, 4),
        "corpus_failures": corpus_failed,
        "share_covered_by_a_sampled_code": round(covered / max(corpus_failed, 1), 3),
        "per_code_mean_fee_lamports": {k: round(v) for k, v in
                                       sorted(means.items(), key=lambda x: -x[1])[:15]},
        "per_code_n": {k: v["n"] for k, v in A["err_fee"].items()},
    }
    an["fee_identity"] = {
        "formula": "fee = 5000*signers + ceil(cu_price*cu_limit/1e6)",
        "rows_tested": A["fee_ok"] + A["fee_bad"],
        "match": A["fee_ok"], "mismatch": A["fee_bad"], "untestable": A["fee_untestable"],
        "rows_exercising_priority_term": A["fee_ok_nontrivial"] + A["fee_bad_nontrivial"],
        "match_on_priority_bearing_rows": A["fee_ok_nontrivial"],
        "trivial_rows_fee_eq_5000_only": A["fee_trivial"],
        "signer_counts_seen": dict(A["signers"]),
        "note": "rows with no priority fee reduce the identity to 5000==5000; the "
                "signer multiplier is only exercised if a count other than 1 appears.",
    }
    with open(ANALYSIS, "w") as fh:
        json.dump(an, fh, indent=1, default=str)

    out = {k: (dict(v.most_common()) if isinstance(v, Counter) else v)
           for k, v in A.items() if k not in
           ("cost", "sig2trig", "trig2sig", "venues", "sizes", "opcode_pid",
            "err_by_opcode", "err_fee", "quote_mints", "sell_mint_resolved")}
    out["venues"] = {"%s|%s" % k: v for k, v in A["venues"].most_common()}
    out["sizes"] = {"%s|%s|%s" % k: v for k, v in A["sizes"].most_common()}
    out["opcode_pid"] = {"%s|%s" % k: v for k, v in A["opcode_pid"].most_common()}
    out["quote_mints"] = {"%s|dec=%s" % k: v for k, v in A["quote_mints"].most_common()}
    out["sell_mint_resolved"] = {"%s|%s" % k: v for k, v in A["sell_mint_resolved"].most_common()}
    out["err_by_opcode"] = {"%s|%s" % k: v for k, v in A["err_by_opcode"].most_common(40)}
    out["sig2trig"] = {str(k): sorted(v) for k, v in A["sig2trig"].items()}
    out["trig2sig"] = {k: sorted(v) for k, v in A["trig2sig"].items()}
    out["cost"] = {"%s|%s" % k: v for k, v in A["cost"].items()}
    with open(AGG, "w") as fh:
        json.dump(out, fh, indent=1, default=str)

    print(json.dumps({"rows": A["n"], "torn_lines": A["torn_lines"],
                      "null_result": A["null_result"],
                      "ours": A["ours"], "foreign": A["foreign"],
                      "landed": A["landed"], "failed": A["failed"],
                      "fee_identity": an["fee_identity"],
                      "sell_mint_resolved": out["sell_mint_resolved"],
                      "routes": dict(A["routes"].most_common(20)),
                      "followed_wallets": len(A["triggers"]),
                      "tips_n": dict(A["tips_n"].most_common()),
                      "sweeps_n": dict(A["sweeps_n"]),
                      "unlabeled_outbound": len(A["unlabeled_out"])}, indent=1))


if __name__ == "__main__":
    main()
