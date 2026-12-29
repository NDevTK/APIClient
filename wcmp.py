import sys,re
runs=[]
for l in open(sys.argv[1],errors='replace'):
    if l.startswith('WRUN '):
        m=re.match(r'WRUN again (\w+) of (\d+) q (\d+) (\d+) to (\d+) (.*)',l)
        runs.append(dict(again=m[1]=='true',q=int(m[3]),a=int(m[4]),b=int(m[5]),rest=m[6][:60],w=[]))
    elif l.startswith('W ') and runs:
        _,c,u,at=l.split(); runs[-1]['w'].append((int(c),int(u),at))
target=int(sys.argv[2]); replay=int(sys.argv[3])
print(len(runs),'runs')
where=sys.argv[4] if len(sys.argv)>4 else ''
def chain(again,end):
    ends=[i for i,r in enumerate(runs) if r['again']==again and r['a']<=end<=r['b'] and (not where or where in r['rest'] and r['b']==end)]
    print('again' if again else 'first','candidates',[(i,runs[i]['q'],runs[i]['a'],runs[i]['b'],runs[i]['rest']) for i in ends][:6])
    if not ends: return []
    i=ends[-1] if again else ends[0]; out=[runs[i]]; at=runs[i]['a']; j=i-1
    while j>=0:
        if runs[j]['b']==at and runs[j]['a']<at: out.append(runs[j]); at=runs[j]['a']
        j-=1
    return out[::-1]
A,B=chain(False,target),chain(True,replay)
for n,c in (('A',A),('B',B)): print(n,len(c),'runs from',c[0]['a'] if c else None,[ (r['a'],r['b'],r['rest'],r['q']) for r in c][:4])
skip=re.compile(r'renderer/js/src/interpret\.rs|renderer/compile|regexp/src/(syntax|emit|program|parse|class)|css/src/(tokenizer|selector_parser)|string_domain|renderer/solver')
def all_of(c): return [w for r in c for w in r['w'] if not skip.search(w[2]) and w[1]>0]
a,b=all_of(A),all_of(B)
lo=max(A[0]['a'],B[0]['a']); a=[w for w in a if w[0]>=lo]; b=[w for w in b if w[0]>=lo]
i=j=0; d=0; n=0
import itertools
while i<len(a) and j<len(b) and n<40:
    x,y=a[i],b[j]
    if x[1:]==y[1:]:
        if x[0]-y[0]!=d:
            print('shift',d,'->',x[0]-y[0],'at A',x,'B',y,'| before',a[i-3:i]); d=x[0]-y[0]; n+=1
        i+=1;j+=1; continue
    k=next((k for k in range(1,3000) if a[i+k:i+k+4] and [w[1:] for w in a[i+k:i+k+4]]==[w[1:] for w in b[j:j+4]]),None)
    m=next((k for k in range(1,3000) if b[j+k:j+k+4] and [w[1:] for w in b[j+k:j+k+4]]==[w[1:] for w in a[i:i+4]]),None)
    n+=1
    own=lambda c:[w for w in c if not re.search('css/src|layout/src',w[2])][:40]
    if k: print('A has more',k,a[i:i+min(k,4)],'| before',a[i-3:i],'| own',own(a[i:i+k])); i+=k
    elif m: print('B has more',m,b[j:j+min(m,4)],'| before',b[j-3:j],'| own',own(b[j:j+m])); j+=m
    else: print('lost',x,y); break
print('A then',a[max(0,i-12):i+70]); print('B then',b[max(0,j-12):j+70])
print('ends',i,len(a),j,len(b),'d',d)
