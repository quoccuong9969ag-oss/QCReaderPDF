# sinh ảnh một từ + dấu thanh. gen.py <ra.npz> <số mẫu> <hạt giống> <bỏ họ phông (regex)>
import random,json,re,sys,unicodedata,io
import numpy as np
from multiprocessing import Pool
from PIL import Image,ImageDraw,ImageFont,ImageFilter,features
H,W=40,160
THANH={0x301:1,0x300:2,0x309:3,0x303:4,0x323:5}; CH={v:chr(k) for k,v in THANH.items()}
G={k:v for k,v in json.load(open('font.json')).items() if not re.search('Math|Unifont|Mono Caps|Chorus|Symbola',k)}
GIONG=re.compile('Liberation (Serif|Sans)|Arimo|Tinos|Carlito|Termes|Heros|FreeSerif|FreeSans|Noto S|Roboto|Open Sans|DejaVu')
AD='b c ch d đ g gh gi h k kh l m n ng ngh nh p ph qu r s t th tr v x'.split()+['']
VAN='a ă â e ê i o ô ơ u ư y ai ao au ay âu ây eo êu ia iu iê uô ươ oa oe oi ôi ơi oă ua uâ uê ui uy ưa ưi ưu iêu yêu oai oay uôi ươi ươu uyê'.split()
CU=['']*3+'c ch m n ng nh p t n ng m n'.split()
TREN='ăâêôơư'
def am(r):
    a=r.choice(AD)
    q=r.random(); v=r.choice([x for x in VAN if any(c in TREN for c in x)]) if q<.42 else r.choice(['i','i','i','y','u','ư','ia','oi','ai','ui','uy']) if q<.72 else r.choice(VAN)
    c=r.choice(CU) if len(v)<3 or v in('uyê',) else ''
    t=r.choices(range(6),[3.5,3,2.5,3,2,3])[0]
    k=[i for i,x in enumerate(v) if x in TREN]
    i=k[-1] if k else (len(v)-1 if c or len(v)==1 else (len(v)-2 if len(v)>1 else 0))
    if a=='qu' and v[0]=='u': a='q'
    if v[i]=='i' and r.random()<.3 and len(v)>1: i=(i+1)%len(v)
    s=a+v[:i+1]+(CH[t] if t else '')+v[i+1:]+c
    return unicodedata.normalize('NFC',s),t
LAT='working month number days if in is limit this first light single the and of batch test limit pharma product total acid starch water content result NMT max min mg ml kg lot No page date white powder company code'.split()
def tu(r):
    if r.random()<.12:
        s=r.choice(LAT) if r.random()<.5 else ''.join(r.choice('abcdefghiklmnoprstuvxyfjwz') for _ in range(r.randint(2,7))); t=0
    else: s,t=am(r)
    q=r.random()
    if q<.12: s=s.upper()
    elif q<.35: s=s[0].upper()+s[1:]
    q=r.random()
    if q<.2: s+=r.choice(['.',',',':',';',')','.','"','...','?','!'])
    elif q<.25: s=r.choice(['(','"','-'])+s
    return s,t
_F={}
def ve(r,ho):
    s,t=tu(r)
    co=round(r.triangular(20,62,46))
    fp=r.choice(G[ho]); k=(fp,co)
    f=_F.get(k)
    if f is None:
        if len(_F)>400: _F.clear()
        f=_F[k]=ImageFont.truetype(fp,co,layout_engine=ImageFont.Layout.BASIC)
    b=f.getbbox(s); w,h=b[2]-b[0]+24,b[3]-b[1]+24
    if w<20 or h<20 or w>900: return ve(r,ho)
    im=Image.new('L',(w,h),255); d=ImageDraw.Draw(im)
    if r.random()<.25: d.fontmode='1'
    d.text((12-b[0]+r.random(),12-b[1]+r.random()),s,font=f,fill=r.choice([0,0,20,60,90]))
    q=r.random()
    if q<.25: # quét thô hơn
        k=r.uniform(.45,.85); im=im.resize((max(8,int(w*k)),max(8,int(h*k))),r.choice([Image.LANCZOS,Image.BILINEAR,Image.BOX])); 
        if r.random()<.5: im=im.resize((w,h),Image.BICUBIC)
    if r.random()<.25: im=im.rotate(r.uniform(-1.5,1.5),Image.BICUBIC,fillcolor=255)
    q=r.random()
    if q<.08: im=im.filter(ImageFilter.MinFilter(3))
    elif q<.13 and co>40: im=im.filter(ImageFilter.MaxFilter(3))
    if r.random()<.5: im=im.filter(ImageFilter.GaussianBlur(r.uniform(.3,1.5)*im.height/70))
    if r.random()<.35: # bản quét, bản chụp lại: nét tròn góc, đậm nhạt khác nhau
        im=im.filter(ImageFilter.GaussianBlur(r.uniform(.6,1.9)*im.height/70)); a=np.asarray(im,np.float32)
        a=a+np.random.default_rng(r.getrandbits(32)).normal(0,r.uniform(3,14),a.shape); k=r.uniform(.03,.15); a=255/(1+np.exp(-k*(a-r.uniform(110,205))))
        im=Image.fromarray(a.astype(np.uint8)).filter(ImageFilter.GaussianBlur(r.uniform(.2,.8)))
    if r.random()<.22: # bụi giấy: nhỏ hơn dấu nặng, nằm bất kỳ đâu trừ sát thân chữ
        d=ImageDraw.Draw(im)
        for _ in range(r.randint(1,3)):
            k=max(1,round(im.height*r.uniform(.012,.045))); x=r.randrange(im.width); y=r.choice([r.randrange(max(1,im.height//5)),im.height-1-r.randrange(max(1,im.height//6))])
            d.ellipse([x,y,x+k,y+k*r.uniform(.6,1.5)],fill=r.randint(0,140))
    a=np.asarray(im,np.float32)
    if r.random()<.5: a=a+np.random.default_rng(r.getrandbits(32)).normal(0,r.uniform(2,16),a.shape)
    if r.random()<.12: a=np.where(a<r.uniform(90,190),0,255.)
    im=Image.fromarray(np.clip(a,0,255).astype(np.uint8))
    if r.random()<.2: o=io.BytesIO(); im.save(o,'JPEG',quality=r.randint(30,85)); im=Image.open(o)
    a=np.asarray(im,np.float32)
    v=np.sort(a.ravel()); den,tr=v[len(v)//50],v[len(v)*7//10]
    if tr-den<25: return ve(r,ho)
    m=a<(den+tr)/2; ys=np.where(m.any(1))[0]; xs=np.where(m.any(0))[0]
    if len(ys)<5: return ve(r,ho)
    l=lambda:r.randint(2,9)
    y0,y1=max(0,ys[0]-5),min(a.shape[0],ys[-1]+6); x0,x1=max(0,xs[0]-l()),min(a.shape[1],xs[-1]+l())
    a=np.clip((a[y0:y1,x0:x1]-den)/(tr-12-den),0,1)*255
    return chuan(Image.fromarray(a.astype(np.uint8))),t,s
def chuan(im):
    w=max(8,min(W,round(im.width*H/im.height))); im=im.resize((w,H),Image.BILINEAR)
    o=np.full((H,W),255,np.uint8); o[:,:w]=np.asarray(im); return o
def lam(a):
    sd,n,bo=a; r=random.Random(sd)
    hs=[h for h in G if not(bo and re.search(bo,h))]; g=[h for h in hs if GIONG.search(h)]
    X=np.empty((n,H,W),np.uint8); Y=np.empty(n,np.uint8); S=[]
    for i in range(n):
        X[i],Y[i],s=ve(r,r.choice(g if r.random()<.5 else hs)); S.append(s)
    return X,Y,S
if __name__=='__main__':
    ra,n,sd,bo=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),sys.argv[4]
    with Pool(4) as p: R=p.map(lam,[(sd*1000+i,2000,bo) for i in range(n//2000)],1)
    np.savez(ra,x=np.concatenate([a[0] for a in R]),y=np.concatenate([a[1] for a in R]),s=np.array(sum([a[2] for a in R],[])))
