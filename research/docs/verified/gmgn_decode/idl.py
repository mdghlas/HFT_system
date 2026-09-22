"""IDL-driven Borsh decode for the pump.fun bonding curve and PumpSwap AMM,
plus the anchor self-CPI event decode (TradeEvent / BuyEvent / SellEvent).
Only the primitive arg types that these two programs use are handled.
"""
import json, struct, hashlib, base64, os

IDL_DIR = "/home/mdghlas/HFT_system/research/docs/idls"
PUMP = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
AMM = "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"

_IDL = {
    PUMP: json.load(open(os.path.join(IDL_DIR, "pumpfunbondingcurve_idl"))),
    AMM: json.load(open(os.path.join(IDL_DIR, "pumpfunammprogram_idl"))),
}

def _h(disc):
    return bytes(disc).hex()

IX = {}      # program -> disc_hex -> {name, args, accounts}
EVENTS = {}  # disc_hex -> {name, fields, program}
for prog, idl in _IDL.items():
    IX[prog] = {}
    for ins in idl["instructions"]:
        IX[prog][_h(ins["discriminator"])] = {
            "name": ins["name"],
            "args": ins.get("args", []),
            "accounts": [a["name"] for a in ins.get("accounts", [])],
        }
    tmap = {t["name"]: t for t in idl.get("types", [])}
    for ev in idl.get("events", []):
        t = tmap.get(ev["name"], {})
        EVENTS[_h(ev["discriminator"])] = {
            "name": ev["name"], "program": prog,
            "fields": t.get("type", {}).get("fields", []),
        }

_SZ = {"u8": 1, "i8": 1, "bool": 1, "u16": 2, "i16": 2, "u32": 4, "i32": 4,
       "u64": 8, "i64": 8, "u128": 16, "i128": 16, "pubkey": 32}

def _read(buf, off, ty):
    if isinstance(ty, dict):
        if "option" in ty:
            flag = buf[off]; off += 1
            if flag == 0:
                return None, off
            return _read(buf, off, ty["option"])
        if "defined" in ty or "vec" in ty or "array" in ty:
            return ("<%s>" % json.dumps(ty)), len(buf)
        return ("<?>", len(buf))
    n = _SZ.get(ty)
    if n is None:
        return ("<%s>" % ty), len(buf)
    if off + n > len(buf):
        raise ValueError("short")
    raw = buf[off:off + n]
    if ty == "pubkey":
        return b58(raw), off + n
    if ty == "bool":
        return bool(raw[0]), off + n
    signed = ty[0] == "i"
    return int.from_bytes(raw, "little", signed=signed), off + n

def decode_args(fields, data):
    out, off = {}, 0
    for f in fields:
        try:
            v, off = _read(data, off, f["type"])
        except Exception:
            out[f["name"]] = None
            break
        out[f["name"]] = v
    return out

def decode_ix(program, data_bytes):
    if len(data_bytes) < 8:
        return None
    d = data_bytes[:8].hex()
    spec = IX.get(program, {}).get(d)
    if not spec:
        return {"disc": d, "name": None, "args": {}}
    return {"disc": d, "name": spec["name"],
            "args": decode_args(spec["args"], data_bytes[8:]),
            "account_names": spec["accounts"]}

EVENT_CPI_TAG = bytes([0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d])

def decode_event(data_bytes):
    """Anchor self-CPI event: 8-byte EVENT_IX tag then 8-byte event disc then body."""
    if len(data_bytes) < 16 or data_bytes[:8] != EVENT_CPI_TAG:
        return None
    d = data_bytes[8:16].hex()
    spec = EVENTS.get(d)
    if not spec:
        return {"disc": d, "name": None, "fields": {}}
    return {"disc": d, "name": spec["name"],
            "fields": decode_args(spec["fields"], data_bytes[16:])}

_B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
def b58(b):
    n = int.from_bytes(b, "big")
    s = ""
    while n:
        n, r = divmod(n, 58)
        s = _B58[r] + s
    return "1" * (len(b) - len(b.lstrip(b"\0"))) + s

def b58decode(s):
    n = 0
    for c in s:
        n = n * 58 + _B58.index(c)
    full = n.to_bytes((n.bit_length() + 7) // 8, "big")
    pad = len(s) - len(s.lstrip("1"))
    return b"\0" * pad + full
