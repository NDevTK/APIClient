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
def chain(again,end):
    ends=[i for i,r in enumerate(runs) if r['again']==again and r['a']<=end<=r['b']]
    print('again' if again else 'first','candidates',[(i,runs[i]['q'],runs[i]['a'],runs[i]['b'],runs[i]['rest']) for i in ends][:6])
    if not ends: return []
    i=ends[-1] if again else ends[0]; out=[runs[i]]; at=runs[i]['a']; j=i-1
    while j>=0:
        if runs[j]['b']==at and runs[j]['a']<at: out.append(runs[j]); at=runs[j]['a']
        j-=1
    return out[::-1]
A,B=chain(False,target),chain(True,replay)
for n,c in (('A',A),('B',B)): print(n,len(c),'runs from',c[0]['a'] if c else None,[ (r['a'],r['b'],r['rest'],r['q']) for r in c][:4])
skip=re.compile(r'interpret\.rs|renderer/compile|renderer/regexp')
def all_of(c): return [w for r in c for w in r['w'] if not skip.search(w[2]) and w[1]>0]
import collections
a,b=all_of(A),all_of(B)
lo=max(A[0]['a'],B[0]['a']); 
ca,cb=collections.Counter(w for w in a if w[0]>=lo),collections.Counter(w for w in b if w[0]>=lo)
oa,ob=sorted((ca-cb).elements()),sorted((cb-ca).elements())
print(len(a),len(b),'only in A',len(oa),'only in B',len(ob))
for n,l in (('A',oa),('B',ob)):
    print(n,'by place',collections.Counter(w[2] for w in l).most_common(12))
    for w in l[:25]: print(n,*w)
first=min([l[0][0] for l in (oa,ob) if l] or [0])
print('around',first)
for n,c in (('A',A),('B',B)):
    for r in c:
        if r['a']<=first+200 and r['b']>=first-200:
            print(n,r['a'],r['b'],r['rest']); 
            for w in r['w']:
                if first-60<=w[0]<=first+80: print(n,' ',*w)
