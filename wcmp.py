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
skip=re.compile(r'interpret\.rs')
a=[w for r in A for w in r['w'] if not skip.search(w[2])]; b=[w for r in B for w in r['w'] if not skip.search(w[2])]
lo=max(A[0]['a'] if A else 0,B[0]['a'] if B else 0)
a=[w for w in a if w[0]>=lo]; b=[w for w in b if w[0]>=lo]
i=0
d=0
for i,(x,y) in enumerate(zip(a,b)):
    if x[1:]!=y[1:] or x[0]-y[0]!=d:
        print('differ at',i); 
        for n,l in (('A',a),('B',b)):
            for w in l[max(0,i-6):i+10]: print(n,*w)
        break
else: print('no difference in',len(a),len(b)); print(a[-3:],b[-3:])
