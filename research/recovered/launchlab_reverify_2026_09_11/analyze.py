import json,glob,base64,struct,sys,os
sys.path.insert(0,'.')
from sol import b58e,b58d
from txparse import parse
PID='LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj'
TRADE={'faea0d7bd59c13ec':'buy_exact_in','9527de9bd37c981a':'sell_exact_in',
       '18d3742869039938':'buy_exact_out','5fc8472208090ba6':'sell_exact_out'}
def fullkeys(m,meta):
    ks=list(m['static_keys'])
    la=meta.get('loadedAddresses') or {}
    return ks+la.get('writable',[])+la.get('readonly',[])
def iter_txs():
    for f in sorted(glob.glob('tx/b*.json')):
        try: arr=json.load(open(f))
        except Exception: continue
        if not isinstance(arr,list): continue
        for e in arr:
            r=e.get('result')
            if not r: continue
            yield r
