import socket, ssl, os, base64, json, struct, hashlib, sys, time, collections
sys.path.insert(0,'.')
from hx import K, parse_msg
LL='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
HOST='atlas-mainnet.helius-rpc.com'; PATH='/?api-key='+K
key=base64.b64encode(os.urandom(16)).decode()
s=socket.create_connection((HOST,443),timeout=20)
s=ssl.create_default_context().wrap_socket(s,server_hostname=HOST)
req=("GET %s HTTP/1.1\r\nHost: %s\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
     "Sec-WebSocket-Key: %s\r\nSec-WebSocket-Version: 13\r\n\r\n")%(PATH,HOST,key)
s.sendall(req.encode())
buf=b''
while b'\r\n\r\n' not in buf: buf+=s.recv(4096)
hdr,rest=buf.split(b'\r\n\r\n',1)
assert b'101' in hdr.split(b'\r\n')[0], hdr[:200]
def send(msg):
    p=msg.encode(); m=os.urandom(4)
    n=len(p)
    if n<126: h=struct.pack('!BB',0x81,0x80|n)
    elif n<65536: h=struct.pack('!BBH',0x81,0x80|126,n)
    else: h=struct.pack('!BBQ',0x81,0x80|127,n)
    s.sendall(h+m+bytes(b^m[i%4] for i,b in enumerate(p)))
send(json.dumps({"jsonrpc":"2.0","id":1,"method":"transactionSubscribe","params":[
  {"accountInclude":[LL],"failed":False,"vote":False},
  {"commitment":"processed","encoding":"base64","transactionDetails":"full","maxSupportedTransactionVersion":0}]}))
def recvn(n):
    global rest
    while len(rest)<n:
        d=s.recv(65536)
        if not d: raise EOFError
        rest+=d
    r,rest=rest[:n],rest[n:]; return r
t0=time.time(); frames=0; altonly=0; trade=0; notrade=0; bytes_in=0
DISCS={'faea0d7bd59c13ec','9527de9bd37c981a','18d3742869039938','5fc8472208090ba6'}
while time.time()-t0<45:
    s.settimeout(max(1,45-(time.time()-t0)))
    try:
        b0=recvn(1)[0]
        b1=recvn(1)[0]
        ln=b1&0x7f
        if ln==126: ln=struct.unpack('!H',recvn(2))[0]
        elif ln==127: ln=struct.unpack('!Q',recvn(8))[0]
        pay=recvn(ln)
    except Exception: break
    bytes_in+=ln
    if (b0&0x0f)!=1: continue
    try: msg=json.loads(pay)
    except Exception: continue
    if not isinstance(msg,dict) or 'params' not in msg: print('ctl',str(msg)[:160]); continue
    r=msg['params']['result']
    tx=r['transaction']
    frames+=1
    raw=base64.b64decode(tx['transaction'][0])
    m=parse_msg(raw)
    if LL not in m['static']: altonly+=1
    meta=tx['meta'] or {}
    la=meta.get('loadedAddresses') or {}
    ks=list(m['static'])+la.get('writable',[])+la.get('readonly',[])
    found=False
    for ix in m['ins']:
        if ks[ix['pi']]==LL and ix['data'][:8].hex() in DISCS: found=True
    for g in meta.get('innerInstructions',[]):
        for ix in g['instructions']:
            if ks[ix['programIdIndex']]==LL:
                import sys as _s
                from hx import d58
                if d58(ix['data'])[:8].hex() in DISCS: found=True
    if found: trade+=1
    else: notrade+=1
print('frames',frames,'program id ALT-only (absent from message.accountKeys)',altonly,'= %.1f%%'%(100*altonly/max(1,frames)))
print('frames carrying a LaunchLab trade instruction',trade,'not',notrade)
print('bytes',bytes_in)
