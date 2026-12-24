import subprocess,collections,json
from fontTools.ttLib import TTFont,TTCollection
L=subprocess.run(['fc-list','--format','%{file}|%{family[0]}|%{style[0]}|%{index}\n'],capture_output=True,text=True).stdout.split('\n')
g=collections.defaultdict(list); can=[ord(c) for c in 'ẩễợỬđăãỷẰỐq,']
seen=set()
for l in L:
    if l.count('|')<3: continue
    f,fam,sty,ix=l.split('|')[:4]
    if f in seen or not f.lower().endswith(('ttf','otf')): continue
    seen.add(f)
    if any(k in sty for k in('Thin','ExtraLight','Hairline')) : continue
    try: c=TTFont(f,lazy=True).getBestCmap()
    except Exception: continue
    if c and all(x in c for x in can): g[fam].append(f)
print(len(g),sum(map(len,g.values()))); print(sorted((k,len(v)) for k,v in g.items()))
json.dump(g,open('font.json','w'))
