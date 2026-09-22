from hx import *
import base64,struct
vb=1073025605732175; vq=752716817; rb=415795927677864; rq=476213324
base_res=vb-rb; quote_res=vq+rq
print('base_reserve',base_res,'quote_reserve',quote_res)
tfr=2500+10000+0
def exact_out(out):
    net=-(-(quote_res*out)//(base_res-out))
    ain=-(-(net*1000000)//(1000000-tfr))
    fee=ain-net
    plat=fee*10000//tfr; proto=fee-plat
    return net,ain,fee,plat,proto
print('EVENT amount_out 1531665133 ->',exact_out(1531665133),' chain amount_in 2902 protocol 8 platform 29')
n,a,f,p,pr=exact_out(1531665133)
print('  real_base_after',rb+1531665133,'chain 415797459342997  real_quote_after',rq+n,'chain 476216189')
print('ARG amount_out 1485715179 ->',exact_out(1485715179))
# transfer fee check
g=1531665133; fee=-(-(g*300)//10000)
print('300bps: gross',g,'fee',fee,'net',g-fee,'arg',1485715179, 'MATCH', g-fee==1485715179)
# mint extension
r=getacc('EwP9Eq6sbcBg366udgF1w6JoHw3yiBt38pKxdoQLJ2dQ')
d=base64.b64decode(r['value']['data'][0]); print('mint len',len(d),'owner',r['value']['owner'])
i=165
if len(d)>165:
    print(' acct_type',d[165]); i=166
    while i+4<=len(d):
        et=struct.unpack_from('<H',d,i)[0]; el=struct.unpack_from('<H',d,i+2)[0]; body=d[i+4:i+4+el]
        print('  ext type',et,'len',el)
        if et==1:
            # TransferFeeConfig: authority32, withdraw_authority32, withheld u64, older(TransferFee: epoch u64, max u64, bps u16), newer
            off=0
            ta=b58(body[0:32]); wa=b58(body[32:64]); wh=struct.unpack_from('<Q',body,64)[0]
            oe,om,ob=struct.unpack_from('<QQH',body,72)
            ne,nm,nb=struct.unpack_from('<QQH',body,72+18)
            print('   transfer_fee_config withdraw_auth',wa,'withheld',wh,'older bps',ob,'newer bps',nb,'max',nm)
        i+=4+el
