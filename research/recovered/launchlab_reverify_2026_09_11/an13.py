import json, collections, struct
legs=[json.loads(l) for l in open('census_legs.jsonl')]
names=['total_base_sell','virtual_base','virtual_quote','real_base_before','real_quote_before','real_base_after','real_quote_after','amount_in','amount_out','protocol_fee','platform_fee','creator_fee','share_fee']
def ev(h):
    b=bytes.fromhex(h); E={}
    for i,n in enumerate(names): E[n]=struct.unpack_from('<Q',b,32+8*i)[0]
    E['dir']=b[136]; E['status']=b[137]; E['exact_in']=b[138] if len(b)>138 else None
    E['len']=len(b); return E
res=collections.Counter(); clamped=[]; mism=[]
for l in legs:
    if not l.get('ev'): res['no_event']+=1; continue
    E=ev(l['ev'])
    if E['len']!=139: res['legacy_len_%d'%E['len']]+=1; continue
    br=E['virtual_base']-E['real_base_before']; qr=E['virtual_quote']+E['real_quote_before']
    fee=E['protocol_fee']+E['platform_fee']+E['creator_fee']+E['share_fee']
    d=l['disc']
    if d=='faea0d7bd59c13ec':
        net=E['amount_in']-fee
        out=net*br//(qr+net)
        rem=E['total_base_sell']-E['real_base_before']
        if out==E['amount_out']: res['buy_in_ok']+=1
        elif E['amount_out']==rem:
            res['buy_in_CLAMPED']+=1; clamped.append((l['sig'],out-E['amount_out'],E['status']))
        else: res['buy_in_MISMATCH']+=1; mism.append((l['sig'],d,out,E['amount_out']))
    elif d=='9527de9bd37c981a':
        gross=E['amount_in']*qr//(br+E['amount_in'])
        if gross-fee==E['amount_out']: res['sell_in_ok']+=1
        else: res['sell_in_MISMATCH']+=1; mism.append((l['sig'],d,gross-fee,E['amount_out']))
    elif d=='18d3742869039938':
        net=-(-(qr*E['amount_out'])//(br-E['amount_out']))
        if net+fee==E['amount_in']: res['buy_out_ok']+=1
        else: res['buy_out_MISMATCH']+=1; mism.append((l['sig'],d,net+fee,E['amount_in']))
    # arg vs event amount mismatch (token-2022 fee)
    arg=l['args'][0]
    key='argeq' if arg==(E['amount_out'] if d=='18d3742869039938' else E['amount_in']) else 'arg_NE_event'
    res[key]+=1
    res['status_after_%d'%E['status']]+=1
print(dict(res))
print('\nCLAMPED buys:',clamped)
print('\nMISMATCH:',mism[:10])
