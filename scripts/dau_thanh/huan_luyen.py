# huấn luyện: hoc.py <dữ liệu.npz> <kiểm.npz> <ra.npz> <số bước> [khởi từ]
import sys,time,numpy as np,jax,jax.numpy as jnp,optax
from jax import lax
C=[(1,16),(16,32),(32,64),(64,96)]
def khoi(k):
    p={}
    for i,(a,b) in enumerate(C):
        k,s=jax.random.split(k); p[f'w{i}']=jax.random.normal(s,(3,3,a,b))*np.sqrt(2/(a*9)); p[f'g{i}']=jnp.ones((b,)); p[f'b{i}']=jnp.zeros((b,))
    k,s=jax.random.split(k); p['f']=jax.random.normal(s,(192,64))*np.sqrt(2/192); p['fb']=jnp.zeros(64)
    k,s=jax.random.split(k); p['h']=jax.random.normal(s,(64,6))*.05; p['hb']=jnp.zeros(6); return p
def con(p,x): return lax.conv_general_dilated(x,p,(1,1),'SAME',dimension_numbers=('NHWC','HWIO','NHWC'))
def mang(p,x,st,hoc):
    ns={}
    for i in range(4):
        x=con(p[f'w{i}'],x)
        if hoc:
            m,v=x.mean((0,1,2)),x.var((0,1,2)); ns[f'm{i}'],ns[f'v{i}']=m,v
        else: m,v=st[f'm{i}'],st[f'v{i}']
        x=(x-m)/jnp.sqrt(v+1e-5)*p[f'g{i}']+p[f'b{i}']
        x=jax.nn.relu(x)
        if i<3: x=lax.reduce_window(x,-jnp.inf,lax.max,(1,2,2,1),(1,2,2,1),'SAME')
    # theo hàng trên/dưới gộp toàn bộ: cực đại và trung bình
    x=jnp.concatenate([x.max((1,2)),x.mean((1,2))],1)
    x=jax.nn.relu(x@p['f']+p['fb']); return x@p['h']+p['hb'],ns
def sua(x): return (1-x.astype(jnp.float32)/255)[...,None]
if __name__=='__main__':
    d=np.load(sys.argv[1]); X,Y=d['x'],d['y']; e=np.load(sys.argv[2]); N=int(sys.argv[4]); BS=128
    if len(sys.argv)>5:
        z=np.load(sys.argv[5]); p={k[2:]:jnp.array(z[k]) for k in z if k[:2]=='p_'}; st={k[2:]:jnp.array(z[k]) for k in z if k[:2]=='s_'}
    else: p=khoi(jax.random.PRNGKey(0)); st={f'{a}{i}':jnp.full((C[i][1],),float(a=='v')) for i in range(4) for a in 'mv'}
    lr=optax.warmup_cosine_decay_schedule(1e-4,3e-3,200,N,3e-5); o=optax.adamw(lr,weight_decay=1e-3); s=o.init(p)
    @jax.jit
    def buoc(p,s,st,x,y):
        def f(p):
            l,ns=mang(p,sua(x),st,True); return optax.softmax_cross_entropy(l,optax.smooth_labels(jax.nn.one_hot(y,6),.02)).mean(),ns
        (l,ns),g=jax.value_and_grad(f,has_aux=True)(p); u,s=o.update(g,s,p); return optax.apply_updates(p,u),s,jax.tree.map(lambda a,b:.98*a+.02*b,st,ns),l
    du=jax.jit(lambda p,st,x:mang(p,sua(x),st,False)[0])
    r=np.random.default_rng(1); t=time.time(); tb=0
    for n in range(1,N+1):
        i=np.sort(r.integers(0,len(X),BS)); p,s,st,l=buoc(p,s,st,X[i],Y[i]); tb=.98*tb+.02*float(l)
        if n%300==0 or n==N:
            q=np.concatenate([np.asarray(du(p,st,e['x'][k:k+500])) for k in range(0,len(e['x']),500)]).argmax(1)
            print(n,f'{time.time()-t:.0f}s loss {tb:.3f} sai {np.mean(q!=e["y"])*100:.2f}%',flush=True)
            np.savez(sys.argv[3],**{'p_'+k:np.asarray(v) for k,v in p.items()},**{'s_'+k:np.asarray(v) for k,v in st.items()})
