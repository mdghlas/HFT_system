import gzip, struct, json, sys, collections
P="/home/mdghlas/HFT_system/bot/out/rec10_20260919T084649Z/frames/ws_20260919T080000Z.hftf.gz"
TRIG="/home/mdghlas/HFT_system/bot/out/rec10_20260919T084649Z/replay_fast/triggers_replay_fast.jsonl"

# signatures of every listed-wallet frame the detector saw, with its terminal+verdict
want={}
for line in open(TRIG):
    r=json.loads(line)
    want[r["sig"]]={"ev":r["ev"],"terminal":r.get("terminal"),"discard":r.get("discard"),
                    "envelope":r.get("envelope"),"side":r.get("side"),"role":r.get("role"),
                    "slot":r.get("slot")}
wantb={k.encode():k for k in want}

TERMS=[("axiom",b"FLASHX8DrLbgeR8FcfNV1F5krxYcYMUdBkrP1EPBtxB9"),
       ("padre",b"term9YPb9mzAsABaqN71A4xdbxHmpBNZavpBiQKZzN3"),
       ("pump-mobile",b"6Vo3245eszAb5wuqEMw8mGdbfRUdKbHhDHP5LcaGuTAB"),
       ("gmgn-pump",b"GMgnVFR8Jb39LoXsEVzb3DvBy3ywCmdmJquHUy1Lrkqb"),
       ("gmgn-dex",b"GMGNreQcJFufBiCTLDBgKhYEfEe9B454UjpDr5CaSLA1"),
       ("jupiter",b"JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4"),
       ("bloom",b"b1oomGGqPKGD6errbyfbVMBuzSC8WtAAYo8MwNafWW1"),
       ("photon",b"BSfD6SHZigAfDWSjzD5Q41jw8LmKwtmjskPH9XW1mrRW"),
       ("okx",b"proVF4pMXVaYqmy4NjniPh4pqKNfMmsihgd4wdkCX3u"),
       ("bbrouter",b"BBRouter1cVunVXvkcqeKkZQcBK7ruan37PPm3xzWaXD"),
       ("dflow",b"DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH"),
      ]
PUMP=b"6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"
PAMM=b"pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"
EMPTY=b'"loadedAddresses":{"writable":[],"readonly":[]}'
LAKEY=b'"loadedAddresses":'

tot=0; alt=0
by_ver=collections.Counter(); alt_by_ver=collections.Counter()
term_tot=collections.Counter(); term_alt=collections.Counter()
pump_in_alt=0; pamm_in_alt=0; loaded_n=collections.Counter()
kept=[]
f=gzip.open(P,'rb'); f.read(7)
while True:
    h=f.read(4)
    if len(h)<4: break
    ln=struct.unpack('<I',h)[0]
    b=f.read(ln)
    if b[0]!=1: continue
    p=b[25:]
    tot+=1
    # version
    vi=p.rfind(b'"version":')
    v=p[vi+10:vi+20]
    if v.startswith(b'"legacy"'): ver="legacy"
    elif v.startswith(b'0'): ver="v0"
    elif v.startswith(b'1'): ver="v1"
    else: ver="?"+v[:6].decode('latin1')
    by_ver[ver]+=1
    li=p.find(LAKEY)
    if li<0:
        has=None
    else:
        has = not p.startswith(EMPTY, li)
    if has:
        alt+=1; alt_by_ver[ver]+=1
        end=p.find(b'}',p.find(b'"readonly":',li))
        blob=p[li:end+1]
        n=blob.count(b'","')+ (0 if blob.count(b'"')<=8 else 1)
        loaded_n[min(n,40)]+=1
        if PUMP in blob: pump_in_alt+=1
        if PAMM in blob: pamm_in_alt+=1
    elif has is None:
        by_ver["NO_LA_FIELD"]+=1
    for name,idb in TERMS:
        if idb in p:
            term_tot[name]+=1
            if has: term_alt[name]+=1
    # keep listed-wallet frames
    si=p.find(b'"signature":"')
    sig=p[si+13:si+13+90]
    sig=sig[:sig.find(b'"')]
    if sig in wantb:
        kept.append(p)
f.close()
out=open("listed_frames.jsonl","wb")
for p in kept: out.write(p+b"\n")
out.close()
res={"total_ws_frames":tot,"alt_frames":alt,"by_version":dict(by_ver),"alt_by_version":dict(alt_by_ver),
     "terminal_frames":dict(term_tot),"terminal_frames_with_alt":dict(term_alt),
     "pump_program_in_alt":pump_in_alt,"pamm_program_in_alt":pamm_in_alt,
     "loaded_count_hist":dict(loaded_n),"kept_listed_frames":len(kept)}
json.dump(res,open("scan_result.json","w"),indent=1)
print(json.dumps(res,indent=1))
