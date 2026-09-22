#!/usr/bin/env python3
"""Decoder library for the target wallet's transactions.
Works on raw getTransaction(json, v0) results. No external deps except base58."""
import base58, struct, json, base64

PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
AMM = "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"
FEES = "pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ"
CUSTOM = "3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA"
SYS = "11111111111111111111111111111111"
CB = "ComputeBudget111111111111111111111111111111"
TOKEN = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
TOKEN22 = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb"
ATA_PROG = "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL"
WSOL = "So11111111111111111111111111111111111111112"
USDC = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
TARGET = "2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG"

def b58d(s):
    return base58.b58decode(s)

def u64(b, o=0):
    return struct.unpack_from("<Q", b, o)[0]

def u32(b, o=0):
    return struct.unpack_from("<I", b, o)[0]

def u16(b, o=0):
    return struct.unpack_from("<H", b, o)[0]

# ---- pump / amm discriminators (from IDLs) ----
PUMP_DISC = {
    "66063d1201daebea": "buy",
    "33e685a4017f83ad": "sell",
    "b817ee6167c5d33d": "buy_v2",
    "5df6823ce7e940b2": "sell_v2",
    "38fc74089edfcd5f": "buy_exact_sol_in",
    "c2ab1c46684d5b2f": "buy_exact_quote_in_v2",
    "ea66c2cb96483ee5": "extend_account",
    "181ec828051c0777": "create",
    "e4a2c6f5b1d0a9b3": "create_v2?",
    "e445a52e51cb9a1d": "anchor_event",
}
AMM_DISC = {
    "66063d1201daebea": "buy",
    "33e685a4017f83ad": "sell",
    "c62e1552b4d9e870": "buy_exact_quote_in",
    "e445a52e51cb9a1d": "anchor_event",
}
CB_KIND = {0: "RequestUnitsDeprecated", 1: "RequestHeapFrame", 2: "SetComputeUnitLimit", 3: "SetComputeUnitPrice", 4: "SetLoadedAccountsDataSizeLimit"}

TRADE_EVENT_DISC = bytes([189, 219, 127, 211, 78, 230, 97, 238])  # TradeEvent (pump)

def load_idl_discs(path_bc, path_amm):
    out = {}
    for path, tbl in ((path_bc, PUMP_DISC), (path_amm, AMM_DISC)):
        try:
            idl = json.load(open(path))
            for ix in idl.get("instructions", []):
                tbl[bytes(ix["discriminator"]).hex()] = ix["name"]
            for ev in idl.get("events", []):
                out[(path, ev["name"])] = bytes(ev["discriminator"]).hex()
        except Exception as e:
            pass
    return out

def decode_trade_event(b):
    """pump TradeEvent (post-2025 layout). Returns dict or None."""
    # layout per pump IDL: mint(32) sol_amount u64 token_amount u64 is_buy bool user(32) timestamp i64
    # virtual_sol_reserves u64 virtual_token_reserves u64 real_sol_reserves u64 real_token_reserves u64
    # fee_recipient(32) fee_basis_points u64 fee u64 creator(32) creator_fee_basis_points u64 creator_fee u64
    # track_volume bool total_unclaimed_tokens u64 total_claimed_tokens u64 current_sol_volume u64 last_update_timestamp i64
    # (newer) ix_name string, mayhem_mode bool, cashback_fee_basis_points u64, cashback u64, quote_mint(32) ... etc
    try:
        o = 0
        d = {}
        d["mint"] = base58.b58encode(b[o:o+32]).decode(); o += 32
        d["sol_amount"] = u64(b, o); o += 8
        d["token_amount"] = u64(b, o); o += 8
        d["is_buy"] = bool(b[o]); o += 1
        d["user"] = base58.b58encode(b[o:o+32]).decode(); o += 32
        d["timestamp"] = struct.unpack_from("<q", b, o)[0]; o += 8
        d["virtual_sol_reserves"] = u64(b, o); o += 8
        d["virtual_token_reserves"] = u64(b, o); o += 8
        d["real_sol_reserves"] = u64(b, o); o += 8
        d["real_token_reserves"] = u64(b, o); o += 8
        d["fee_recipient"] = base58.b58encode(b[o:o+32]).decode(); o += 32
        d["fee_basis_points"] = u64(b, o); o += 8
        d["fee"] = u64(b, o); o += 8
        d["creator"] = base58.b58encode(b[o:o+32]).decode(); o += 32
        d["creator_fee_basis_points"] = u64(b, o); o += 8
        d["creator_fee"] = u64(b, o); o += 8
        d["track_volume"] = bool(b[o]); o += 1
        d["total_unclaimed_tokens"] = u64(b, o); o += 8
        d["total_claimed_tokens"] = u64(b, o); o += 8
        d["current_sol_volume"] = u64(b, o); o += 8
        d["last_update_timestamp"] = struct.unpack_from("<q", b, o)[0]; o += 8
        d["_rest_len"] = len(b) - o
        d["_rest_hex"] = b[o:].hex()
        return d
    except Exception as e:
        return {"_err": str(e)}

def all_keys(tx):
    msg = tx["transaction"]["message"]
    keys = list(msg["accountKeys"])
    la = tx["meta"].get("loadedAddresses") or {}
    keys += la.get("writable", []) + la.get("readonly", [])
    return keys

def decode_cb(data):
    k = data[0]
    if k == 2:
        return {"kind": "SetComputeUnitLimit", "units": u32(data, 1)}
    if k == 3:
        return {"kind": "SetComputeUnitPrice", "micro_lamports": u64(data, 1)}
    if k == 4:
        return {"kind": "SetLoadedAccountsDataSizeLimit", "bytes": u32(data, 1)}
    if k == 1:
        return {"kind": "RequestHeapFrame", "bytes": u32(data, 1)}
    return {"kind": CB_KIND.get(k, f"unknown_{k}"), "raw": data.hex()}

def decode_system(data, accts, keys):
    k = u32(data, 0)
    if k == 2:
        return {"kind": "Transfer", "from": keys[accts[0]], "to": keys[accts[1]], "lamports": u64(data, 4)}
    if k == 4:
        return {"kind": "AdvanceNonceAccount", "nonce": keys[accts[0]], "authority": keys[accts[2]] if len(accts) > 2 else None}
    if k == 3:
        # CreateAccountWithSeed: base(32) seed(string: u64 len + bytes) lamports u64 space u64 owner(32)
        o = 4
        base = base58.b58encode(data[o:o+32]).decode(); o += 32
        sl = u64(data, o); o += 8
        seed = data[o:o+sl].decode(errors="replace"); o += sl
        lam = u64(data, o); o += 8
        space = u64(data, o); o += 8
        owner = base58.b58encode(data[o:o+32]).decode(); o += 32
        return {"kind": "CreateAccountWithSeed", "from": keys[accts[0]], "new": keys[accts[1]], "base": base, "seed": seed, "lamports": lam, "space": space, "owner": owner}
    if k == 0:
        return {"kind": "CreateAccount", "from": keys[accts[0]], "new": keys[accts[1]], "lamports": u64(data, 4), "space": u64(data, 12), "owner": base58.b58encode(data[20:52]).decode()}
    if k == 1:
        return {"kind": "Assign", "owner": base58.b58encode(data[4:36]).decode()}
    if k == 8:
        return {"kind": "Allocate", "space": u64(data, 4)}
    if k == 6:
        return {"kind": "InitializeNonceAccount"}
    if k == 5:
        return {"kind": "WithdrawNonceAccount", "lamports": u64(data, 4)}
    if k == 7:
        return {"kind": "AuthorizeNonceAccount"}
    if k == 9:
        return {"kind": "AllocateWithSeed"}
    if k == 10:
        return {"kind": "AssignWithSeed"}
    if k == 11:
        return {"kind": "TransferWithSeed", "lamports": u64(data, 4)}
    return {"kind": f"system_{k}", "raw": data.hex()}

def decode_token(data, accts, keys):
    k = data[0]
    names = {0: "InitializeMint", 1: "InitializeAccount", 2: "InitializeMultisig", 3: "Transfer", 4: "Approve", 5: "Revoke", 6: "SetAuthority", 7: "MintTo", 8: "Burn", 9: "CloseAccount", 10: "FreezeAccount", 11: "ThawAccount", 12: "TransferChecked", 13: "ApproveChecked", 14: "MintToChecked", 15: "BurnChecked", 16: "InitializeAccount2", 17: "SyncNative", 18: "InitializeAccount3", 19: "InitializeMultisig2", 20: "InitializeMint2", 21: "GetAccountDataSize", 22: "InitializeImmutableOwner", 23: "AmountToUiAmount", 24: "UiAmountToAmount"}
    d = {"kind": names.get(k, f"token_{k}")}
    if k in (3, 12):
        d["amount"] = u64(data, 1)
        d["src"] = keys[accts[0]]
        d["dst"] = keys[accts[1 if k == 3 else 2]]
    if k == 9:
        d["account"] = keys[accts[0]]; d["dest"] = keys[accts[1]]; d["owner"] = keys[accts[2]]
    if k in (1, 16, 18):
        d["account"] = keys[accts[0]]; d["mint"] = keys[accts[1]]
        if k == 1:
            d["owner"] = keys[accts[2]]
        else:
            d["owner"] = base58.b58encode(data[1:33]).decode()
    return d

def decode_pump(data, accts, keys, prog):
    disc = data[:8].hex()
    tbl = PUMP_DISC if prog == PUMP else AMM_DISC
    name = tbl.get(disc, f"unk_{disc}")
    d = {"prog": "PUMP" if prog == PUMP else "AMM", "ix": name, "n_accts": len(accts)}
    args = data[8:]
    if name in ("buy", "buy_v2"):
        d["amount"] = u64(args, 0); d["max_sol_cost"] = u64(args, 8)
        if len(args) >= 17: d["track_volume"] = args[16]
    elif name in ("sell", "sell_v2"):
        d["amount"] = u64(args, 0); d["min_sol_output"] = u64(args, 8)
    elif name in ("buy_exact_sol_in", "buy_exact_quote_in_v2"):
        d["spendable_sol_in"] = u64(args, 0); d["min_tokens_out"] = u64(args, 8)
        if len(args) >= 17: d["track_volume"] = args[16]
    elif name == "buy_exact_quote_in":
        d["spendable_quote_in"] = u64(args, 0); d["min_base_amount_out"] = u64(args, 8)
        if len(args) >= 17: d["track_volume"] = args[16]
    elif name == "anchor_event":
        ev = data[8:16]
        if ev == TRADE_EVENT_DISC:
            d["event"] = "TradeEvent"
            d["trade"] = decode_trade_event(data[16:])
        else:
            d["event"] = ev.hex()
            d["event_len"] = len(data) - 16
    d["args_hex"] = args.hex()
    d["accounts"] = [keys[a] for a in accts]
    return d

def decode_ix(ix, keys):
    prog = keys[ix["programIdIndex"]]
    data = b58d(ix["data"]) if ix.get("data") else b""
    accts = ix.get("accounts", [])
    out = {"program": prog, "data_hex": data.hex(), "data_len": len(data), "n_accts": len(accts)}
    try:
        if prog == CB:
            out.update(decode_cb(data))
        elif prog == SYS:
            out.update(decode_system(data, accts, keys))
        elif prog in (TOKEN, TOKEN22):
            out.update(decode_token(data, accts, keys))
            out["token_prog"] = "T22" if prog == TOKEN22 else "T"
        elif prog in (PUMP, AMM):
            out.update(decode_pump(data, accts, keys, prog))
        elif prog == CUSTOM:
            out["kind"] = "CUSTOM"
            out["opcode"] = data[0] if data else None
            out["accounts"] = [keys[a] for a in accts]
        elif prog == FEES:
            out["kind"] = "FEES"
        elif prog == ATA_PROG:
            out["kind"] = "ATA_" + ("create" if len(data) == 0 or data[0] == 0 else f"op{data[0]}")
        else:
            out["kind"] = "other"
    except Exception as e:
        out["decode_err"] = str(e)
    return out

def decode_tx(tx):
    """Returns a flat normalized record for one raw getTransaction json result."""
    if tx is None:
        return None
    keys = all_keys(tx)
    msg = tx["transaction"]["message"]
    meta = tx["meta"]
    rec = {
        "sig": tx["transaction"]["signatures"][0],
        "slot": tx["slot"],
        "blockTime": tx.get("blockTime"),
        "err": meta.get("err"),
        "fee": meta.get("fee"),
        "cu": meta.get("computeUnitsConsumed"),
        "fee_payer": keys[0],
        "n_signers": msg["header"]["numRequiredSignatures"],
        "n_keys": len(keys),
        "has_alt": bool(msg.get("addressTableLookups")),
        "recent_blockhash": msg.get("recentBlockhash"),
        "top": [],
        "inner": {},
        "logs": meta.get("logMessages") or [],
    }
    for i, ix in enumerate(msg["instructions"]):
        d = decode_ix(ix, keys)
        d["index"] = i
        rec["top"].append(d)
    for grp in meta.get("innerInstructions") or []:
        lst = []
        for ix in grp["instructions"]:
            d = decode_ix(ix, keys)
            d["stack"] = ix.get("stackHeight")
            lst.append(d)
        rec["inner"][str(grp["index"])] = lst
    # balances
    rec["pre_sol"] = meta.get("preBalances", [None])[0]
    rec["post_sol"] = meta.get("postBalances", [None])[0]
    rec["pre_tok"] = [{"acct": keys[t["accountIndex"]], "mint": t["mint"], "owner": t.get("owner"), "amt": int(t["uiTokenAmount"]["amount"]), "dec": t["uiTokenAmount"]["decimals"], "prog": t.get("programId")} for t in meta.get("preTokenBalances") or []]
    rec["post_tok"] = [{"acct": keys[t["accountIndex"]], "mint": t["mint"], "owner": t.get("owner"), "amt": int(t["uiTokenAmount"]["amount"]), "dec": t["uiTokenAmount"]["decimals"], "prog": t.get("programId")} for t in meta.get("postTokenBalances") or []]
    rec["keys"] = keys
    return rec

if __name__ == "__main__":
    import sys
    load_idl_discs("/home/mdghlas/hft_system_decoded/docs/idls/pumpfunbondingcurve_idl", "/home/mdghlas/hft_system_decoded/docs/idls/pumpfunammprogram_idl")
    for f in sys.argv[1:]:
        tx = json.load(open(f))["result"]
        rec = decode_tx(tx)
        rec.pop("logs", None)
        print(json.dumps(rec, indent=1))
