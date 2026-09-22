from hx import *
import base64, struct
for pk,label in [('DZ5U98trJiEVeKBqDr3GFYVr8JGBkxwZtiMQuWRihZd3','PoolState'),
                 ('FpKUW9vDSRPTByNu4MerR2SU4YPkJU9pLWQTnChGAW3h','PlatformConfig'),
                 ('8gj14w8vkNZjJTPak6e96Uf1sY438WKheH4s5dHyxiRw','GlobalConfig?')]:
    r=getacc(pk)
    d=base64.b64decode(r['value']['data'][0])
    print(label,pk,'len',len(d),'disc',d[:8].hex(),'owner',r['value']['owner'])
    if label=='PoolState':
        print('  status@17',d[17],'base_dec@18',d[18],'quote_dec@19',d[19])
        for off,n in [(21,'migrate_type?'),(29,'total_base_sell'),(37,'virtual_base'),(45,'virtual_quote'),(53,'real_base'),(61,'real_quote'),(69,'total_quote_fund_raising'),(77,'quote_protocol_fee'),(85,'platform_fee')]:
            print('   @%d %s'%(off,n), struct.unpack_from('<Q',d,off)[0])
    if label=='PlatformConfig':
        print('  fee_rate@104',struct.unpack_from('<Q',d,104)[0])
        print('  creator_fee_rate@720',struct.unpack_from('<Q',d,720)[0] if len(d)>728 else 'n/a', 'len',len(d))
    if label=='GlobalConfig?':
        print('  trade_fee_rate@27',struct.unpack_from('<Q',d,27)[0] if len(d)>35 else 'n/a')
        print('  migrate_fee@19',struct.unpack_from('<Q',d,19)[0] if len(d)>27 else 'n/a')
        print('  max_share_fee_rate@35',struct.unpack_from('<Q',d,35)[0] if len(d)>43 else 'n/a')
