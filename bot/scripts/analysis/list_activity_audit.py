"""Every follow-list address's last <= 1,000 transactions (getSignaturesForAddress: status and time; 1 credit each).
Reads the key from scorer/.env and never prints it.  2026-10-03, DECISIONS 92."""
import json, urllib.request, concurrent.futures, time, sys, os
S='/home/mdghlas/HFT_system/bot/facts/list_audit_2026-10-03'
key=None
for line in open('/home/mdghlas/HFT_system/scorer/.env'):
    if line.startswith('HELIUS_API_KEY='):
        key=line.split('=',1)[1].strip().strip('"').strip("'")
assert key
URL='https://mainnet.helius-rpc.com/?api-key='+key
lst=json.load(open('/home/mdghlas/HFT_system/scorer/out_v1/follow_list.json'))
addrs=[(e['address'],e['role']) for e in lst['entries']]
def fetch(a):
    body=json.dumps({"jsonrpc":"2.0","id":1,"method":"getSignaturesForAddress","params":[a,{"limit":1000}]}).encode()
    for attempt in range(4):
        try:
            req=urllib.request.Request(URL,data=body,headers={'Content-Type':'application/json'})
            with urllib.request.urlopen(req,timeout=30) as r:
                j=json.loads(r.read())
            if 'result' in j:
                return [(x['slot'], x.get('blockTime'), x.get('err') is not None) for x in j['result']]
            time.sleep(1+attempt)
        except Exception as e:
            time.sleep(1+attempt)
    return None
out={}
with concurrent.futures.ThreadPoolExecutor(8) as ex:
    for (a,role),res in zip(addrs, ex.map(lambda ar: fetch(ar[0]), addrs)):
        out[a]={'role':role,'sigs':res}
json.dump(out, open(S+'/list_sigs.json','w'))  # raw signatures: large, kept out of git by the caller
ok=sum(1 for v in out.values() if v['sigs'] is not None)
print('fetched', ok, 'of', len(out))
