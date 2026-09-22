#!/usr/bin/env python3
"""What the pre-confirmation feed is delivering: per recorded preconf frame the slot, status, the signature and
whether the transaction's static keys reference pump.fun.  Streams an .hftf file (format 1).
Usage: preconf_frames.py <preconf_*.hftf> [max_records]
Frame payload (bot/facts/streams.md §2.2): version u8 | slot u64 LE | tx_index u64 LE | status u8 | wire tx.
"""
import sys, struct, collections
ALPHABET = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
def b58(b):
    n = int.from_bytes(b, 'big'); out = b''
    while n: n, r = divmod(n, 58); out = bytes([ALPHABET[r]]) + out
    return (b'1' * (len(b) - len(b.lstrip(b'\0'))) + out).decode()
def b58decode(s):
    n = 0
    for ch in s.encode(): n = n * 58 + ALPHABET.index(ch)
    return n.to_bytes(32, 'big')
PUMP = b58decode('6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P')
def cu(b, i):
    v = 0; sh = 0
    while True:
        x = b[i]; i += 1; v |= (x & 0x7f) << sh
        if x < 0x80: return v, i
        sh += 7
path = sys.argv[1]; limit = int(sys.argv[2]) if len(sys.argv) > 2 else 10**9
f = open(path, 'rb'); f.read(7)
n = 0; sigs = collections.Counter(); status = collections.Counter(); pump = 0; slots = collections.Counter(); first_t = None; last_t = None
while n < limit:
    h = f.read(4)
    if len(h) < 4: break
    ln = struct.unpack('<I', h)[0]
    rec = f.read(ln)
    if len(rec) < ln: break
    kind = rec[0]; unix = struct.unpack('<Q', rec[1:9])[0]
    payload = rec[25:]
    if kind != 2 or len(payload) < 18: continue  # kind 2 = preconf (see frame.rs kind::PRECONF); adjust if not
    n += 1
    first_t = first_t or unix; last_t = unix
    slot = struct.unpack('<Q', payload[1:9])[0]; st = payload[17]
    status[st] += 1; slots[slot] += 1
    tx = payload[18:]
    try:
        nsig, i = cu(tx, 0)
        sig = tx[i:i+64]; sigs[sig] += 1
        i += 64 * nsig
        # message: v0/v1 prefix byte
        if tx[i] & 0x80: i += 1
        i += 3  # header
        nk, i = cu(tx, i)
        keys = [tx[i + 32*k: i + 32*(k+1)] for k in range(nk)]
        if PUMP in keys: pump += 1
    except Exception:
        pass
dur = (last_t - first_t) / 1e9 if first_t and last_t and last_t > first_t else 0
dups = sum(v - 1 for v in sigs.values())
print(f"frames {n} over {dur:.0f} s = {n/dur if dur else 0:.1f}/s; distinct signatures {len(sigs)} (duplicates {dups}); status {dict(status)}; touching pump.fun statically {pump} ({pump/max(n,1)*100:.0f}%); distinct slots {len(slots)}")
