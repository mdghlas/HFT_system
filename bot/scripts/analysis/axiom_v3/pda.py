import hashlib
P=2**255-19
D=(-121665*pow(121666,P-2,P))%P
def on_curve(b):
    y=int.from_bytes(b,'little'); sign=(y>>255)&1; y&=(1<<255)-1
    if y>=P: return False
    u=(y*y-1)%P; v=(D*y*y+1)%P
    x=(u*pow(v,3,P)*pow(u*pow(v,7,P),(P-5)//8,P))%P
    if (v*x*x-u)%P==0: pass
    elif (v*x*x+u)%P==0: x=x*pow(2,(P-1)//4,P)%P
    else: return False
    if x==0 and sign==1: return False
    return True
B58='123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
IDX={c:i for i,c in enumerate(B58)}
def b58d(s):
    n=0
    for c in s: n=n*58+IDX[c]
    b=n.to_bytes((n.bit_length()+7)//8,'big')
    return b'\0'*(len(s)-len(s.lstrip('1')))+b
def b58e(b):
    n=int.from_bytes(b,'big');s=''
    while n: n,r=divmod(n,58); s=B58[r]+s
    return '1'*(len(b)-len(b.lstrip(b'\0')))+s
def fpa(seeds,prog):
    pb=b58d(prog)
    for bump in range(255,-1,-1):
        h=hashlib.sha256(b''.join(seeds)+bytes([bump])+pb+b"ProgramDerivedAddress").digest()
        if not on_curve(h): return b58e(h),bump
    return None,None
