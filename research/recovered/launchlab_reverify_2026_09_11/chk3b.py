from hx import *
import struct, math
b=bytes.fromhex('ba83e183d3af2b02bfeef7f88be8eaca53e1adcb0100bbf79a238d10a22fb3ba0078c5fb51d102007e25433ee9cf0300918f1a0200000000000000000000000000000000000000000078c5fb51d10200ffe0f50500000000b20e1106000000000078c5fb51d10200f5e1030000000000d4870f0000000000eac30700000000000000000000000000000101')
print('len',len(b))
names=['total_base_sell','virtual_base','virtual_quote','real_base_before','real_quote_before','real_base_after','real_quote_after','amount_in','amount_out','protocol_fee','platform_fee','creator_fee','share_fee']
E={'pool':b58(b[0:32])}
for i,n in enumerate(names):
    E[n]=struct.unpack_from('<Q',b,32+8*i)[0]
E['trade_direction']=b[32+8*13]; E['pool_status']=b[32+8*13+1]
if len(b)>32+8*13+2: E['exact_in']=b[32+8*13+2]
for k,v in E.items(): print(' ',k,v)
# now the naive curve
tbs=E['total_base_sell']; vb=E['virtual_base']; vq=E['virtual_quote']
rb=E['real_base_before']; rq=E['real_quote_before']
base_res=vb-rb; quote_res=vq+rq
ain=E['amount_in']
tfr=2500+10000+5000  # protocol 2500? verifier said fee_rate 10000, creator_fee_rate 5000, total 17500
tot_fee=-(-ain*tfr//1000000)
net=ain-tot_fee
naive=net*base_res//(quote_res+net)
print('\nNAIVE §2.6: total_fee',tot_fee,'net_in',net,'amount_out',naive,'chain',E['amount_out'],'delta',naive-E['amount_out'])
# clamp path
rem = tbs - rb
print('remainder total_base_sell-real_base =',rem)
net2 = -(-(quote_res*rem)//(base_res-rem))
ain2 = -(-(net2*1000000)//(1000000-tfr))
fee2 = ain2-net2
plat = fee2*10000//tfr; share=0; creat=fee2*5000//tfr; proto=fee2-plat-share-creat
print('CLAMP: net_in',net2,'amount_in',ain2,'(chain',E['amount_in'],')','total_fee',fee2)
print('  platform',plat,'chain',E['platform_fee'],' creator',creat,'chain',E['creator_fee'],' protocol',proto,'chain',E['protocol_fee'])
print('  amount_out',rem,'chain',E['amount_out'])
print('  real_base_after',rb+rem,'chain',E['real_base_after'],' real_quote_after',rq+net2,'chain',E['real_quote_after'])
