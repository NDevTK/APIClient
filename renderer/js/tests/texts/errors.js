(()=>{
const t=(f)=>{try{return String(f())}catch(e){return e.message}};
var o={},x='y',s=Symbol('q'),a=1,b=[],c={d:{}};
function F(){}
print(t(()=>o[x]()),t(()=>o['y z']()),t(()=>o.y()),t(()=>o['yz']()),t(()=>o[s]()),t(()=>o[1]()),t(()=>o[x].z()),t(()=>o[1.50]()),t(()=>o[x+1]()));
print(t(()=>(0,o.y)()),t(()=>(0,o.y,1)()),t(()=>(a,o.y)()),t(()=>(o.y||1)()),t(()=>(o.y||0||1)()),t(()=>(o.y&&o.z||1)()),t(()=>(a??1)()),t(()=>(a?1:2)()));
print(t(()=>a()()),t(()=>F()()),t(()=>F(1,2).x),t(()=>F.call(1)()),t(()=>new F()()),t(()=>new F().x()),t(()=>(new F).x()),t(()=>new F.x()),t(()=>new (F())),t(()=>new (F().x)),t(()=>new o.y),t(()=>new o[x](1)),t(()=>new a),t(()=>new(0,o.y)));
print(t(()=>(function(){})()()),t(()=>(()=>1)()()),t(()=>(()=>{}).x()),t(()=>(function q(){}).x()),t(()=>(class{}).x()),t(()=>(class{})()),t(()=>(class A{})()),t(()=>({}).x()),t(()=>({a:1,b:{c:x}}).x()),t(()=>({a})()),t(()=>({f(){},get g(){return 1},...o,[x]:1}).x()),t(()=>[]()),t(()=>[1,a,,'s',...b].x()));
print(t(()=>'abc'()),t(()=>'a"b'.x()),t(()=>1()),t(()=>1.5.x()),t(()=>(-1)()),t(()=>(!0)()),t(()=>(!a)()),t(()=>(void 0)()),t(()=>undefined()),t(()=>null()),t(()=>true()),t(()=>10n()),t(()=>/a\/b/gi()),t(()=>/a/.x()),t(()=>this()),t(()=>this.zz()),t(()=>`t`()),t(()=>`t${a}u${x}`()),t(()=>`t${a}`.zz()));
print(t(()=>(typeof a)()),t(()=>(delete o.q)()),t(()=>(void a)()),t(()=>(-a)()),t(()=>(+a)()),t(()=>(~a)()),t(()=>(a++)()),t(()=>(++a)()),t(()=>(a--).x()),t(()=>(--a).x()));
print(t(()=>(a+1)()),t(()=>(a+1+x)()),t(()=>(a*(2+a))()),t(()=>(a<b)()),t(()=>(a===b)()),t(()=>(a!=b).x()),t(()=>('a'in o)()),t(()=>(a instanceof F)()),t(()=>(a**2)()),t(()=>(a-1-2-a)()),t(()=>(a>>>1).x()),t(()=>(a+1).x()));
print(t(()=>(a=1)()),t(()=>(o.k=1)()),t(()=>(a+=1)()),t(()=>(a||=1)()),t(()=>(o.k={}).x()),t(()=>o?.y()),t(()=>o?.y.z()),t(()=>o.y?.z()),t(()=>o.d?.()),t(()=>c?.d.e()),t(()=>c?.d?.e()),t(()=>c?.[x]()),t(()=>c.d?.[x]()),t(()=>a?.()),t(()=>(c?.d).e()));
print(t(()=>{class A extends F{m(){super.x()}};new A().m()}),t(()=>{class A extends F{m(){super[x]()}};new A().m()}),t(()=>{class A{#p=1;m(){this.#p()}};new A().m()}),t(()=>{class A{#p={};m(){this.#p.q()}};new A().m()}),t(()=>{class A{constructor(){new.target.x()}};new A}),t(()=>{class A{constructor(){new.target()}};new A}));
print(t(()=>x`a`),t(()=>o.y`a`),t(()=>F`a`()),t(()=>F()`x`),t(()=>o[x]`x`),t(()=>x`a${1}`));
print(t(()=>o.y(...b)),t(()=>new o.y(...b)),t(()=>eval('1')()),t(()=>eval('o.y()')),t(()=>o.y(o.z())),t(()=>o.y(a.b.c)),t(()=>Math.max(o.z(1))),t(()=>(a,b)()),t(()=>(o.y)()),t(()=>((o.y))()),t(()=>(o).y()));
print(t(()=>{(yes=>yes.no())(1)}),t(()=>[...o]),t(()=>{for(const q of o.y);}),t(()=>{for(const q of a);}),t(()=>{const [q]=a}),t(()=>{const [q]=o.y}),t(()=>{const [q]=o}),t(()=>F(...a)),t(()=>F(...o.y)),t(()=>new Map(a)),t(()=>new Map([1])),t(()=>{var [q]=F()}),t(()=>{[a]=o[x]}),t(()=>{const [[q]]=[1]}),t(()=>{(([q])=>1)(1)}),t(()=>{(([q])=>1)()}));
{const g=function*(){yield* a};print(t(()=>g().next()),t(()=>{function*h(){(yield 1)()};const i=h();i.next();i.next()}));}
(async()=>{try{(await 1)()}catch(e){print(e.message)}try{for await(const q of a);}catch(e){print(e.message)}try{import('x')()}catch(e){print(e.message)}try{for await(const q of o.y);}catch(e){print(e.message)}})();

})();
(()=>{
const t=(f)=>{try{return String(f())}catch(e){return e.message}};
var u,n=null,o={a:null},F=(v)=>v,k='kk';
print(t(()=>{const {x}=F()}),t(()=>{const {x}=F(null).y}),t(()=>{const {x}=o.a||n}),t(()=>{const {x}=undefined}),t(()=>{const {x}=null}),t(()=>{const {x}=o['a']}),t(()=>{const {x}=o[k]}),t(()=>{const {x:y}=u}),t(()=>{const {x:y=1}=u}),t(()=>{const {x:[y]}=u}),t(()=>{const {x:{y}}=u}),t(()=>{const {'x':y}=u}),t(()=>{const {1:y}=u}),t(()=>{const {[k]:y,x}=u}),t(()=>{const {x,[k]:y}=u}),t(()=>{const {x,...r}=u}),t(()=>{const {x,y,z}=u,q=1}));
print(t(()=>{(function({x}){})()}),t(()=>{(function(a,{x}){})(1)}),t(()=>{(function({x:y}){})(null)}),t(()=>{(function({x}=n){})()}),t(()=>{(function({x=1}){})()}),t(()=>{(function({}){})()}),t(()=>{(function({...r}){})(null)}),t(()=>{F(({x})=>1)()}),t(()=>{[u].map(({x})=>x)}),t(()=>{({x:{y}})=>1}),t(()=>{(({x:{y}})=>1)({x:null})}),t(()=>{(([{x}])=>1)([])}),t(()=>{const [{x}]=[null]}),t(()=>{const {a:{x}}=o}),t(()=>{const {a:{x},b}=o}));
print(t(()=>{let x;({x}=u)}),t(()=>{let x;({x:o.z}=n)}),t(()=>{let x;({x:x}=F(u))}),t(()=>{let x;({[k]:x}=n)}),t(()=>{for(const {x} of [n]);}),t(()=>{for(var {x} of [u]);}),t(()=>{try{throw null}catch({x}){}}),t(()=>{try{throw undefined}catch({message}){}}),t(()=>{for(const {x} in {a:1})print(x)}));

})();
(()=>{
const t=(f)=>{try{return String(f())}catch(e){return e.message}};
print(t(()=>{class A extends null{constructor(){super()}}new A}),t(()=>{class A extends null{}new A}),t(()=>new (class extends null{})),t(()=>{class A extends Object{constructor(){super()}}Object.setPrototypeOf(A,Math.max);new A}),t(()=>{class A extends Object{constructor(){super()}}Object.setPrototypeOf(A,{});new A}),t(()=>{class A extends Object{constructor(){super(...[1])}}Object.setPrototypeOf(A,Math.max);new A}));
print(t(()=>{class A extends 1{}}),t(()=>{class A extends undefined{}}),t(()=>{var o={};class A extends o.x{}}),t(()=>{class A extends(()=>1){}}),t(()=>{function f(){}f.prototype=1;class A extends f{}}),t(()=>{class A extends Object{constructor(){}}new A}),t(()=>{class A extends Object{constructor(){super();super()}}new A}),t(()=>{class A extends Object{constructor(){return 1}}new A}));
print(t(()=>{1 in 1}),t(()=>{'a' in 'b'}),t(()=>{Symbol('x') in 1}),t(()=>{({}) in undefined}),t(()=>{1 instanceof 1}),t(()=>{1 instanceof {}}),t(()=>{1 instanceof (()=>1)}),t(()=>{var x={};1 instanceof x.y}),t(()=>{class A{#x;static h(o){return #x in o}}A.h(1)}),t(()=>{class A{#x=1;static h(o){return o.#x}}A.h({})}),t(()=>{class A{#x=1;static h(o){o.#x=2}}A.h({})}),t(()=>{class A{get #x(){return 1}h(){this.#x=1}}new A().h()}),t(()=>{class A{set #x(v){}h(){return this.#x}}new A().h()}),t(()=>{class A{#x(){}h(){this.#x=1}}new A().h()}),t(()=>{class A{static #s=1;static g(){return this.#s}}class B extends A{}B.g()}));
var u,n=null,o={a:null};
print(t(()=>u.x),t(()=>n.x),t(()=>o.a.b),t(()=>o.a.b.c),t(()=>u[1]),t(()=>u[o]),t(()=>u[Symbol.iterator]),t(()=>{u.x=1}),t(()=>{o.a[1]=2}),t(()=>{n[{toString(){return 'k'}}]=1}),t(()=>delete u.x),t(()=>delete o.a[1]),t(()=>u.x()),t(()=>o.a.b()),t(()=>{u.x++}),t(()=>{u.x+=1}),t(()=>{const {x}=u}),t(()=>{const {x}=o.a}),t(()=>{const {}=u}),t(()=>{const {...r}=n}),t(()=>{const {x:{y}}={}}),t(()=>{const {x:{y}}=o}),t(()=>{(({x})=>1)()}),t(()=>{(({x})=>1)(null)}),t(()=>{(({a:{b}})=>1)({})}),t(()=>{for(const {x} of [u]);}),t(()=>{const {[1]:x}=u}),t(()=>{const {['a'+1]:x}=u}),t(()=>{let x;({x}=u)}),t(()=>{let x;({x}=o.a)}),t(()=>{const {x=1}=u}),t(()=>{(function({x},y){})(u)}),t(()=>{const {'a-b':x}=n}));
print(t(()=>Object.defineProperty(1,'a',{})),t(()=>Object.defineProperty({},'a',1)),t(()=>Object.defineProperty({},'a',{get:1})),t(()=>Object.defineProperty({},'a',{set:'x'})),t(()=>Object.defineProperty({},'a',{get(){},value:1})),t(()=>Object.create(1)),t(()=>Object.create()),t(()=>Object.setPrototypeOf({},1)),t(()=>Object.setPrototypeOf()),t(()=>Object.assign()),t(()=>Object.keys()),t(()=>Object.entries(null)),t(()=>{const a={};a.__proto__={__proto__:a}}),t(()=>{const a={};const b=Object.create(a);Object.setPrototypeOf(a,b)}),t(()=>Object.setPrototypeOf(Object.freeze({}),{})),t(()=>{'use strict';Object.freeze({a:1}).a=2}),t(()=>{'use strict';Object.freeze([1]).push(2)}),t(()=>{'use strict';Object.freeze([1])[0]=2}),t(()=>{'use strict';Object.freeze({}).b=2}),t(()=>{'use strict';({get a(){return 1}}).a=2}),t(()=>{'use strict';delete Object.freeze({a:1}).a}),t(()=>{'use strict';delete [].length}),t(()=>{'use strict';(1).x=1}),t(()=>{'use strict';'abc'[0]='x'}),t(()=>{'use strict';'abc'.length=1}),t(()=>{'use strict';undefinedVar=1}),t(()=>{const c=1;c=2}),t(()=>{Object.defineProperty(Object.freeze({}),'x',{value:1})}),t(()=>{Object.defineProperty(Object.freeze({x:1}),'x',{value:2})}));

})();
(()=>{
const t=(f)=>{try{return String(f())}catch(e){return e.message}};
var u,n=null,k=1,o={k:1,n:null,b:true,s:Symbol('z'),big:1n,f(){},m:{x:'long text'}};const F=(v)=>v;
const forms={
 'const [q]=ID':(E)=>`const [q]=${E}`, 'let [q]=..;[]':(E)=>`let q;[q]=${E}`, 
 'nested':(E)=>`const [[q]]=[${E}]`, 'default':(E)=>`const [q=1,...r]=${E}`, 'param':(E)=>`(([q])=>1)(${E})`, 'method':(E)=>`F.z=function([q]){};F.z(${E})`,
 'for':(E)=>`for(const q of ${E});`, 'spread':(E)=>`[...${E}]`, 'spread2':(E)=>`[1,...${E},2]`, 'call':(E)=>`F(...${E})`, 'new':(E)=>`new Set(...${E})`, 'Set':(E)=>`new Set(${E})`,'Map':(E)=>`new Map(${E})`, 'WeakSet':(E)=>`new WeakSet(${E})`, 'from':(E)=>`Array.from(${E})`, 'fromE':(E)=>`Object.fromEntries(${E})`, 'groupBy':(E)=>`Object.groupBy(${E},F)`, 'u8':(E)=>`new Uint8Array(${E})`,'It':(E)=>`Iterator.from(${E})`,
 'es':(E)=>`[1].concat(...${E})`,
};
for(const [name,f] of Object.entries(forms)){const l=[];for(const E of ['u','n','k','o','o.zz','o.n','o.k','o.b','o.s','o.big','o.f','o.m','F(u)','F(n)','F(k)','undefined','null','1','(u,n)','o[k]','{}'])l.push(t(()=>eval(E==='{}'&&name==='Set'?'new Set({})':f(E))));print(name+': '+l.join(' | '))}
print(t(()=>{Promise.all(1).catch((e)=>print('all',e.message))}),t(()=>{Promise.all().catch((e)=>print('all',e.message))}),t(()=>{Promise.race({}).catch((e)=>print('race',e.message))}));
const bad=(v)=>({[Symbol.iterator]:v});
print(t(()=>{const [q]=bad(1)}),t(()=>{const [q]=bad(()=>1)}),t(()=>{for(const q of bad(()=>({})));}),t(()=>[...bad(null)]),t(()=>[...bad(()=>({next(){return 1}}))]),t(()=>F(...bad({}))),t(()=>new Set(bad(1))));
(async()=>{for(const E of ['u','n','k','o','o.zz','F(u)','F(k)','null'])try{await eval(`(async()=>{for await(const q of ${E});})()`)}catch(e){print(E,e.message)}})();

})();
(()=>{
const t=(f)=>{try{return String(f())}catch(e){return e.message}};

})();
(()=>{
const t=(f)=>{try{return String(f())}catch(e){return e.name+': '+e.message}};
const fix=(o,k,d)=>Object.defineProperty(o,k,d),no=Object.preventExtensions;
const P=(target,handler)=>new Proxy(target,handler),D=Object.getOwnPropertyDescriptor;
const S=Symbol('sy');
print(t(()=>P(fix({},'a',{value:1}),{get:()=>2}).a));
print(t(()=>P(fix({},'a',{value:{}}),{get:()=>'text'}).a));
print(t(()=>P(fix({},'a',{value:'x'}),{get:()=>({})}).a),t(()=>P(fix({},'a',{value:[1,2]}),{get:()=>Symbol('q')}).a),t(()=>P(fix({},'a',{value:()=>1}),{get:()=>[3]}).a));
print(t(()=>P(fix({},'a',{set(){}}),{get:()=>2}).a),t(()=>P(fix({},'a',{set(){}}),{get:()=>undefined}).a));
print(t(()=>{P(fix({},'a',{value:1}),{set:()=>true}).a=3}));
print(t(()=>{P(fix({},'a',{get(){}}),{set:()=>true}).a=3}));
print(t(()=>{'use strict';P(fix({},S,{value:1}),{set:()=>true})[S]=3}),t(()=>{'use strict';P({},{set:()=>false})[S]=3}),t(()=>{'use strict';P({},{set:()=>false}).q=3}),t(()=>{'use strict';P({},{set:()=>false})[1]=3}));
print(t(()=>'a' in P(fix({},'a',{value:1}),{has:()=>false})));
print(t(()=>'a' in P(no({a:1}),{has:()=>false})));
print(t(()=>delete P(fix({},'a',{value:1}),{deleteProperty:()=>true}).a));
print(t(()=>delete P(no({a:1}),{deleteProperty:()=>true}).a),t(()=>{'use strict';delete P({a:1},{deleteProperty:()=>false}).a}));
const G=(o,r)=>t(()=>JSON.stringify(D(P(o,{getOwnPropertyDescriptor:()=>r}),'a')));
print(G({},1));print(G({},null));
print(G(fix({},'a',{value:1}),undefined));print(G(no({a:1}),undefined));
print(G(no({}),{value:1,configurable:true}));print(G(fix({},'a',{value:1}),{value:2}));
print(G({},{value:1}));print(G({a:1},{value:1,configurable:false}));
print(G(fix({},'a',{value:1,writable:true}),{value:1,writable:false,configurable:false}));
const W=(o,d)=>t(()=>typeof Object.defineProperty(P(o,{defineProperty:()=>true}),'a',d));
print(W(no({}),{value:1}));print(W({},{value:1,configurable:false}));print(W({a:1},{value:1,configurable:false}));
print(W(fix({},'a',{value:1}),{value:2}));print(W(fix({},'a',{value:1,writable:true}),{value:1,writable:false,configurable:false}));
print(t(()=>Object.defineProperty(P({},{defineProperty:()=>false}),'a',{})),t(()=>Object.defineProperty(P({},{defineProperty:()=>false}),S,{})));
print(t(()=>Object.keys(P({},{ownKeys:()=>['a','a']}))));print(t(()=>Object.keys(P({},{ownKeys:()=>[1]}))));print(t(()=>Object.keys(P({},{ownKeys:()=>1}))));
print(t(()=>Object.keys(P(no({}),{ownKeys:()=>['a']}))));print(t(()=>Object.keys(P(no({a:1}),{ownKeys:()=>[]}))));print(t(()=>Object.keys(P(fix({},S,{value:1}),{ownKeys:()=>[]}))));
print(t(()=>Object.getPrototypeOf(P({},{getPrototypeOf:()=>1}))));print(t(()=>Object.getPrototypeOf(P(no({}),{getPrototypeOf:()=>null}))));
print(t(()=>Object.setPrototypeOf(P(no({}),{setPrototypeOf:()=>true}),null)));print(t(()=>Object.setPrototypeOf(P({},{setPrototypeOf:()=>false}),null)));print(t(()=>{P({},{setPrototypeOf:()=>false}).__proto__=null}));
print(t(()=>Object.isExtensible(P({},{isExtensible:()=>false}))));print(t(()=>Object.preventExtensions(P({},{preventExtensions:()=>true}))));print(t(()=>Object.preventExtensions(P({},{preventExtensions:()=>false}))));
print(t(()=>new (P(function(){},{construct:()=>1}))));print(t(()=>P({},{get:1}).a),t(()=>P({},{has:{}})in{}),t(()=>'b' in P({},{has:'x'})),t(()=>P({},{})()),t(()=>new (P({},{}))),t(()=>new (P(()=>1,{}))));
print(t(()=>P(1,{})),t(()=>P({},1)),t(()=>Proxy({},{})));
{const r=Proxy.revocable(function(){},{});r.revoke();const p=r.proxy;print(t(()=>p.a),t(()=>{p.a=1}),t(()=>'a' in p),t(()=>delete p.a),t(()=>p()),t(()=>new p),t(()=>Object.keys(p)),t(()=>D(p,'a')),t(()=>Object.getPrototypeOf(p)),t(()=>Object.isExtensible(p)),t(()=>Array.isArray(p)),t(()=>typeof p),t(()=>P(p,{})===p),t(()=>Object.defineProperty(p,'a',{})),t(()=>Object.setPrototypeOf(p,null)),t(()=>Object.preventExtensions(p)),t(()=>String(p)),t(()=>Object.prototype.toString.call(p)),t(()=>Reflect.construct(function(){},[],p)))}

})();
