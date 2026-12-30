"""Writes src/clothing-owners.bin: what every outfit of every person holds.

    python tools/index-clothing.py <OpenVI work/index> <packs.rpf>

Reads only IDs from the game's wardrobe files, as tools/index-openvi.mjs does (wardrobe layout from
SixNG, GPL-3.0), but for every person, named or not. An item that only its wardrobe holds, and no
outfit, gets an outfit of that wardrobe: the whole wardrobe comes in with any of them.
"""
import collections, json, pathlib, struct, sys, zlib

def j(s,fold=True):
  h=0
  for b in (s.lower() if fold else s).encode():
    h=(h+b)&0xffffffff; h=(h+(h<<10))&0xffffffff; h^=h>>6
  h=(h+(h<<3))&0xffffffff; h^=h>>11; return (h+(h<<15))&0xffffffff
IT,VT,ST,AT,LT=0xf795e8ba,0xa9d57751,0x37e52277,0x147fdab5,0x67e54cb2
ID,STATE,DEF=0x65121749,0x3eaddcd7,0x44e21c90
CAT=j('Category',False)
class Meta:
  def __init__(s,d):
    s.d=d; assert d[0x10:0x15]==b'0DRPz',d[:32].hex()
    U=lambda o:struct.unpack_from('<I',d,o)[0]; H=lambda o:struct.unpack_from('<H',d,o)[0]
    sy=lambda o:U(o)-0x50000000
    s.st={}; t=sy(0x28)
    for i in range(H(0x48)):
      r=t+32*i; m=sy(r+16); f={}
      for k in range(H(r+30)): f[U(m+16*k)]=U(m+16*k+4)
      s.st[U(r)]=(U(r+24),f)
    ins=sy(0x38); s.bl=[(U(ins+16*i),U(ins+16*i+4),sy(ins+16*i+8)) for i in range(H(0x4c))]
  def off(s,t,f): return s.st.get(t,(0,{}))[1].get(f)
  def u32(s,t,r,f):
    o=s.off(t,f); return 0 if o is None else struct.unpack_from('<I',s.d,r+o)[0]
  def u64(s,t,r,f):
    o=s.off(t,f); return 0 if o is None else struct.unpack_from('<Q',s.d,r+o)[0]
  def pool(s,p,n,step,ty=None):
    b=(p&0xfff)-1; dl=p>>20
    if b<0 or b>=len(s.bl): return []
    bt,bs,bo=s.bl[b]
    if (ty is not None and bt!=ty) or n*step+dl>bs or bo<0 or bo+bs>len(s.d): return []
    return [bo+dl+i*step for i in range(n)]
  def recs(s,t):
    step=s.st.get(t,(0,))[0]
    return [bo+i*step for bt,bs,bo in s.bl if bt==t and bo>=0 and bo+bs<=len(s.d) for i in range(bs//step)] if step else []
  def arr(s,t,r,f,e):
    o=s.off(t,f); step=s.st.get(e,(0,))[0]
    if o is None or not step: return []
    n,=struct.unpack_from('<I',s.d,r+o); p,=struct.unpack_from('<Q',s.d,r+o+8); return s.pool(p,n,step,e)
  def tags(s,t,r):
    o=s.off(t,0x12f85293)
    if o is None: return {}
    p,=struct.unpack_from('<Q',s.d,r+o+8); n,=struct.unpack_from('<H',s.d,r+o+16)
    b=(p&0xfff)-1
    if b<0 or b>=len(s.bl) or s.st.get(s.bl[b][0],(0,))[0]!=24: return {}
    out={}
    for e in s.pool(p,n,24):
      k,=struct.unpack_from('<I',s.d,e); c,=struct.unpack_from('<I',s.d,e+8); q,=struct.unpack_from('<Q',s.d,e+16)
      out[k]=[struct.unpack_from('<I',s.d,x)[0] for x in s.pool(q,c,4)]
    return out
def ward(d):
  m=Meta(d); items={}
  for r in m.recs(IT):
    i=m.u32(IT,r,ID); sts={}
    for q in m.arr(IT,r,0xebacf18c,ST):
      a=q+m.off(ST,0xe7cb9e1b); sts[m.u32(ST,q,STATE)]=(m.u64(AT,a,0x41acf8eb),m.u64(AT,a,0xead733fc),m.u64(AT,a,0xd689b17f))
    items[i]=dict(parent=m.u32(IT,r,0x080eec39),slot=m.u32(IT,r,CAT),preset=m.u32(IT,r,0xe13ebaf8),states=sts,tags=m.tags(IT,r))
  var={}
  for r in m.recs(VT):
    var[m.u32(VT,r,ID)]=[(m.u32(LT,l,ID),m.u32(LT,l,STATE) or DEF) for l in m.arr(VT,r,0xfb5bb20d,LT)]
  return items,var
def flat(v,var,items):
  seen=set(); out={}
  def go(i):
    if i in seen: return
    seen.add(i)
    for it,s in var.get(i,[]):
      if it in items: out.setdefault(it,s)
      else: go(it)
  go(v); return out
def load(index, packs):
  bm=json.load(open(index/'ped_models.json'))['by_model']; p=json.load(open(index/'packs.json')); e={x['off']:x for x in p['entries']}
  f=open(packs,'rb')
  if f.seek(0,2)!=p['size']: sys.exit('the archive differs from the index')
  R={}
  for r in sorted({x['resource'] for x in bm.values()}):
    b=b''
    for o,c,u in e[r]['streams']:
      f.seek(o); b+=inflate(f.read(c),u)
    R[r]=ward(b)
  return bm,R
def inflate(z,size):
  for w in (15,-15):
    try: d=zlib.decompress(z,w)
    except zlib.error: continue
    if len(d)==size: return d
  sys.exit('a wardrobe file could not be read')
def owners(bm,R):
  looks={}; extra=collections.defaultdict(list)
  for h,m in bm.items():
    items,var=R[m['resource']]; mine=set()
    outfits=[o for o in m['outfits'] if o[0] in var]
    for o in outfits:
      worn=set(flat(o[0],var,items)); looks[(int(h),o[1])]=worn; mine|=worn
    if outfits:
      for i in items:
        if i and i not in mine: extra[i].append((int(h),outfits[0][1]))
  return looks,extra
def table(looks,extra,path):
  """u32 items, outfits, extras; the item hashes by hash; an outfit's (person, outfit, first item)
  and one more first item; the items' places, u16 each; (item, outfit) u16 pairs for the rest."""
  hashes=sorted({i for its in looks.values() for i in its}|set(extra)); at={h:n for n,h in enumerate(hashes)}
  order=sorted(looks); assert len(hashes)<0xFFFF and len(order)<0xFFFF
  place={o:n for n,o in enumerate(order)}
  rows=b''; refs=[]
  for o in order: rows+=struct.pack('<III',*o,len(refs)); refs+=sorted(at[i] for i in looks[o])
  rows+=struct.pack('<I',len(refs))
  seen={i for its in looks.values() for i in its}
  rest=sorted((at[i],place[min(os,key=lambda o:(len(looks[o]),o))]) for i,os in extra.items() if i not in seen)
  data=struct.pack('<III',len(hashes),len(order),len(rest))+struct.pack('<%dI'%len(hashes),*hashes)+rows
  data+=struct.pack('<%dH'%len(refs),*refs)+b''.join(struct.pack('<HH',*r) for r in rest)
  open(path,'wb').write(data)
  return len(order),len(hashes),len(rest),len(data)
if __name__=='__main__':
  if len(sys.argv)!=3: sys.exit(__doc__)
  bm,R=load(pathlib.Path(sys.argv[1]),sys.argv[2])
  out=pathlib.Path(__file__).resolve().parent.parent/'src'/'clothing-owners.bin'
  print('%d outfits, %d items, %d of them only in a wardrobe, %d bytes'%table(*owners(bm,R),out))
