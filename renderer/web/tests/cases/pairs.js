const h = new Headers({b:'2',a:'1'}); const it = h.entries();
print(Object.prototype.toString.call(it), JSON.stringify(it.next()));
h.append('0','z'); h.append('c','3'); print(JSON.stringify(it.next()), JSON.stringify([...it]));
print(Object.getOwnPropertyNames(Headers.prototype).sort().join(' '));
const p=Object.getPrototypeOf(it); print(Reflect.ownKeys(p).map(String).join(' '), Object.getPrototypeOf(p)===Object.getPrototypeOf(Object.getPrototypeOf([].values())));
print(h[Symbol.iterator]===h.entries, [...h.keys()].join(), [...h.values()].join());
h.forEach(function(v,k,o){print(v,k,o===h,this.x)},{x:1});
for (const f of [()=>h.forEach(),()=>h.forEach(1),()=>h.entries.call({}),()=>p.next.call({}),()=>p.next.call(new URLSearchParams('a').keys())]) try{f();print('no')}catch(e){print(e.message)}
