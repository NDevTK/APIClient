{
const t=(f)=>{try{const v=f();return typeof v==='function'?'fn':String(v)}catch(e){return e.name+': '+e.message}};
print(t(()=>((x=x)=>x)()),t(()=>((x=x)=>x)(3)),t(()=>(function(x=x){return x})()),t(()=>(({a}=a)=>a)()),t(()=>(({a}=a)=>a)({a:4})),t(()=>((x=()=>x)=>x)()()===undefined),t(()=>((a,b=a,c=b)=>[a,b,c])(1)),t(()=>((a=b,b)=>a)(undefined,1)),t(()=>(({a=a})=>a)({})),t(()=>(({a,b=a})=>b)({a:7})),t(()=>((a=eval('a'))=>a)()),t(()=>((a=1,{b}={b:a},...[c=b])=>[a,b,c])()),t(()=>((a=(()=>a)())=>a)()),t(()=>((x=typeof x)=>x)()),t(()=>((x,y=(x=2,x))=>[x,y])(1)));
class C{m(x=x){return x} *g(x=x){} static async a(x=x){} set s(v=v){}} print(t(()=>new C().m()),t(()=>new C().g()),t(()=>{new C().s=undefined}));C.a().catch((e)=>print(e.message));
}
{
const t=(f)=>{try{const v=f();return typeof v==='function'?'fn':typeof v==='symbol'?String(v):Object.is(v,-0)?'-0':String(v)}catch(e){return e&&e.name?e.name+': '+e.message:'threw '+String(e&&e.x||e)}};
const a=[1];for(const c of [null,1,'x',Symbol(),{[Symbol.species]:null},{[Symbol.species]:1},{}]){a.constructor=c;print(t(()=>a.map((x)=>x)),'|',t(()=>a.concat()),'|',t(()=>a.flat()))}
print(t(()=>{const x=Object.assign([1],{join:1});return Array.prototype.toString.call(x)}),t(()=>Array.prototype.toString.call({join:1,[Symbol.toStringTag]:'T'})),t(()=>Array.prototype.toString.call(Object.assign(()=>1,{join:null}))),t(()=>Array.prototype.toString.call(5)));
print(new Date(NaN).getTimezoneOffset());
class N{};const nt=function(){}.bind();Object.defineProperty(nt,'prototype',{get(){throw new Error('p')}});for(const C of [FinalizationRegistry,WeakRef])print(t(()=>Reflect.construct(C,C===WeakRef?[{}]:[()=>1],nt)),t(()=>Reflect.construct(C,[],nt)),t(()=>Reflect.construct(C,[1],nt)));
{const p=Proxy.revocable(function(){},{});print(t(()=>{const n=p.proxy;return Reflect.construct(function(){},[],new Proxy(function(){},{get(_,k){p.revoke();return undefined}}))}));const q=Proxy.revocable(class{},{get(t,k){if(k==='prototype'){q.revoke();return undefined}return t[k]}});print(t(()=>Reflect.construct(function(){},[],q.proxy)),t(()=>Reflect.construct(Array,[],q.proxy)))}
{const h={get(){ph.revoke()}},ph=Proxy.revocable([],h);print(t(()=>Object.prototype.toString.call(ph.proxy)))}
const th={toString(){throw 7}};print(t(()=>''.replaceAll({get flags(){throw 7},[Symbol.match]:true},'')),t(()=>''.replaceAll({flags:undefined,[Symbol.match]:true},'')),t(()=>''.replaceAll({flags:th,[Symbol.match]:true},'')),t(()=>''.replaceAll({get [Symbol.match](){throw 7}},'')),t(()=>'a'.replaceAll({flags:'',[Symbol.match]:true},'')),t(()=>'a'.replaceAll({flags:Symbol(),[Symbol.match]:true},'')));
print(t(()=>{const o={valueOf(){},toString:void 0};return new String(o)}),t(()=>`${{valueOf:()=>1,toString:void 0}}`));
print((-0).toExponential(4),(-0).toExponential(),(-0.5).toExponential(0),(-0).toFixed(2),(-0).toPrecision(3)); print(RegExp.escape('\n\u2028 \t-a'));
print(t(()=>{const s=new Set([1,2,3]);return [...s.difference({size:3,has(x){return s.delete(3),x===1},keys(){return [][Symbol.iterator]()}})]}));
for(const x of ['use','for await ( a ;;) ;','for await (let a;;);','for await(a of b, c);'])print(x,t(()=>new Function(`async function f(){${x}}`)&&'ok'));
print(t(()=>({0x10n:1,0b11n:2,1_0n:3}).constructor&&Object.keys({0x10n:1,0b11n:2,1_0n:3})));
print(t(()=>{const c=1;c||=2;return c}),t(()=>{const c=1;c&&=2;return c}),t(()=>{const c=1;c??=2;return c}),t(()=>{const c=null;c??=2;return c}));
}
{
const t=(f)=>{try{return String(f())}catch(e){return e&&e.name?e.name+': '+e.message:'threw '+e}};
print(t(()=>'a'.replaceAll(/a/,'')),t(()=>'a'.matchAll(/a/)),t(()=>'a'.matchAll({flags:null,[Symbol.match]:1})),t(()=>'a'.matchAll({flags:'',[Symbol.match]:1})),t(()=>{const r=/a/g;r[Symbol.match]=0;Object.defineProperty(r,'flags',{value:''});return 'a'.replaceAll(r,'b')}),t(()=>{const r=/a/g;Object.defineProperty(r,'flags',{value:undefined});return 'a'.replaceAll(r,'b')}),t(()=>{const r=/a/g;Object.defineProperty(r,'flags',{value:undefined});return 'a'.matchAll(r,'b')}));
}
{
const t=(f)=>{try{const v=f();return typeof v==='function'?'fn '+v.name:Array.isArray(v)?JSON.stringify(v):String(v)}catch(e){return (e.name+': '+e.message).slice(0,60)}};
const G=Object.getOwnPropertyDescriptor(Function.prototype,'caller'),A=Object.getOwnPropertyDescriptor(Function.prototype,'arguments');
for(const r of [{},undefined,1,Object.create(function(){}),class{}])print(t(()=>G.get.call(r)),t(()=>A.get.call(r)),t(()=>G.set.call(r,1)));
print(t(()=>G.get.length+G.get.name+G.set.length+G.set.name+(G.get===A.get)));
function g(){return h()} function h(){return h.caller} print(t(g),t(()=>eval('g()')),t(()=>[1].map(h)[0]),t(function top(){return eval('h()')}),t(function srt(){return [3,1].sort(function c(){top2=c.caller;return 0})&&top2}));var top2;
function rec(n){arguments;return n?rec(n-1):[rec.caller===rec,rec.arguments[0],rec.arguments.length]} print(t(()=>rec(2)));
function s(){'use strict';return h()} print(t(s)); const ar=()=>h();print(t(ar));const o={m(){return h()},get p(){return h()}};print(t(()=>o.m()),t(()=>o.p));class K{constructor(){this.v=h()}}print(t(()=>new K().v));function *gen(){yield h()}print(t(()=>gen().next().value));function N(){this.c=h()}print(t(()=>new N().c));
print(t(()=>{f.caller=3;const d=Object.getOwnPropertyDescriptor(f,'caller');return JSON.stringify(d)}),t(()=>{f.arguments=3;return JSON.stringify(Object.getOwnPropertyDescriptor(f,'arguments'))}));
const own=(f)=>Object.getOwnPropertyNames(f).join(),fp=Object.getOwnPropertyDescriptor(function(){'use strict';return arguments}(),'callee').get;
print(own(Function.prototype),own(fp),Object.isFrozen(fp),t(()=>function(){'use strict'}.caller),t(()=>(()=>1).arguments),t(()=>Math.max.caller),JSON.stringify(Object.getOwnPropertyDescriptor(fp,'name')),t(()=>function(){return arguments.callee.caller}()));
}
{
const t=(f)=>{try{const v=f();return typeof v==='function'?'fn '+v.name:typeof v==='string'?JSON.stringify(v):String(v)}catch(e){return e.name+': '+e.message}};
print(t(()=>RegExp("\\\n").source),t(()=>RegExp("\n").source),t(()=>RegExp("[\n]").source),t(()=>RegExp("\\\u2028").source),t(()=>String(RegExp("\\\r"))),t(()=>RegExp("\\\\\n").source));
print(t(()=>null??undefined),t(()=>undefined??null??3),t(()=>eval('0||(1??2)')),t(()=>eval('1??2||3')),t(()=>eval('null??2&&3')),t(()=>eval('(null??1)|2')),t(()=>{var a=null;a??=4;return a}),t(()=>{var a={get b(){return null},set b(v){this.c=v}};a.b??=4;return a.c}),t(()=>{const f=()=>{};f.x=undefined;return f.x??undefined}));
print(t(()=>eval("do{try{'try';throw 1}catch(e){'catch';continue}}while(false)")),t(()=>eval("do{try{'try';throw 1}catch(e){continue}}while(false)")),t(()=>eval("1;do{try{2}finally{3;break}}while(0)")),t(()=>eval("try{1}finally{2}")),t(()=>eval("1;try{throw 1}catch{}")),t(()=>eval("5;while(1){try{throw 1}catch(e){break}}")),t(()=>eval("5;do{6;try{7;throw 1}catch(e){break}}while(0)")));
{const o={valueOf(){},toString:void 0};print(t(()=>new String(o).slice(undefined,o)),t(()=>'abc'.slice(0,o)),t(()=>'abc'.slice(o)),t(()=>new String(o).length),t(()=>String(o)))}
print(t(()=>{var x='outer';function f({[eval("var x='inner'")]:ignored}){return x}return f({})}),t(()=>{var x='outer';function f({[eval("var x='inner';1")]:ig}, z=x){return x+z}return f({})}));
{let log='';const S=(a)=>({get size(){log+='s';return a.length},has(x){log+='h'+x;return a.includes(x)},keys(){log+='k';return a[Symbol.iterator]()}});const s=new Set([1,2,3,4]);print([...s.difference({size:10,has(x){if(x===1){s.clear();s.add(11);s.add(22)}return true},keys(){}})],[...s]);const u=new Set([1,2,3]);print([...u.difference({size:1,has(){},keys(){u.clear();u.add(9);return [1][Symbol.iterator]()}})],[...u]);const w=new Set([1,2,3]);print([...w.difference({size:5,has(x){w.delete(x+1);return false},keys(){}})])}
print(t(()=>new Function('return typeof anonymous')()),t(()=>new Function('return arguments.callee.name')()));
{let log='';const a={get length(){log+='l';return 2},get 0(){log+='0';return 1},get 1(){log+='1';return 1}};class C extends Uint8Array{constructor(...x){log+='C';super(...x)}};C.from(a);print(log);log='';C.from(a,(v)=>(log+='m',v));print(log)}
{function g(a){Object.defineProperty(arguments,'0',{writable:false});a=2;return [arguments[0],a]}print(g(1));function k(a){Object.freeze(arguments);a=2;return [arguments[0]]}print(k(1));function l(a){Object.defineProperty(arguments,'0',{get(){return 8}});a=2;return arguments[0]}print(l(1));}
{const fs=[];for(let i=0,p=fs.push(()=>i);i<2;fs.push(()=>i),i++)fs.push(()=>i);print(fs.map((f)=>f()))}
}
{
const t=(f)=>{try{const v=f();return typeof v==='string'?JSON.stringify(v):String(v)}catch(e){return e.name+': '+e.message}};
print(t(()=>{function f({[eval("1")]:i}){return i}return f({1:5})}),t(()=>{function f({[eval("'a'")]:i}){return i}return f({a:5})}),t(()=>{var {[eval("'a'")]:i}={a:6};return i}),t(()=>{function f({[eval("var x=1;'a'")]:i}){return i+x}return f({a:5})}),t(()=>{function f(a=eval("var x='q'")){return a}return f()}),t(()=>{function f({[eval("var x='inner'")]:i}){return i}return f({undefined:5})}),t(()=>{function f({[(0,eval)("undefined")]:i}){return i}return f({undefined:5})}),t(()=>{const o={[eval("var y=1")]:4};return Object.keys(o)}),t(()=>{var o;({[eval("var y=1")]:o}={undefined:7});return o}),t(()=>String(eval("var y=1"))));
}
{
const t=(f)=>{try{const v=f();return typeof v+(typeof v==='object'?Object.keys(v||{}):String(v))}catch(e){return e.name+': '+e.message}};
print(t(()=>eval("var y=1")),t(()=>eval("var y")),t(()=>eval("let y=1")),t(()=>eval("function q(){}")),t(()=>eval("")),t(()=>eval("if(0);")),t(()=>(0,eval)("var y=1")),t(()=>(0,eval)("var y1=1;")),t(()=>eval("var y=1;var z=2")),t(()=>eval("'use strict';var y=1")),t(()=>{'use strict';return eval("var y=1")}));
print(eval("var y=1")===undefined, typeof eval("var y2"));
}
{
function who(){const c=who.caller;return c===null?'null':c.name}
function h(){return who()}
const o={get g(){return who()},valueOf(){return who()},toString(){return who()},[Symbol.toPrimitive]:undefined};
function run(){
 print(who(),who.call(null),who.apply(null,[]),Reflect.apply(who,null,[]),who.bind(null)());
 print([1].map(who)[0],[1].map(h)[0],(()=>{let r;[1,2].sort(()=>{r=who();return 0});return r})(),(()=>{let r;[1,2].sort(function(){r=who.caller;return 0});return r})());
 print(o.g,o+'',`${o}`,'a'.replace('a',who),'a'.replace(/a/,who));
 print(new Proxy({},{get:who}).x,String(Reflect.get(o,'g')),[...{[Symbol.iterator]:function(){print('it',who(),who.caller);return [][Symbol.iterator]()}}].length,new Set([1]).forEach(()=>print(who())));
 print((()=>{let r;Array.from([1],function(){r=who();});return r})(),(()=>{let r;Array.from([1],()=>{r=who.caller});return r})(),(()=>{class A{constructor(){this.r=who()}};return new A().r})(),(()=>{function B(){this.r=who()};return new B().r})(),Reflect.construct(function(){this.r=who()},[]).r);
}
run();
(function(){'use strict';print(who())})();
(()=>{print([1].map(who)[0],new Proxy({},{get:who}).x,o.g,+{valueOf:who},Object.defineProperty({},'x',{get:who}).x,'a'.replace('a',who))})();
Promise.resolve().then(who).then(print);
}
(()=>{
var u,n=null,o={a:null},F=(v)=>v;
const t=(f)=>{try{f()}catch(e){print(e.message.slice(0,60),e.stack.split('\n')[1].match(/\d+:(\d+)/)[1])}};
t(()=>{const {x}=u});
t(()=>{const  {  x}  =  o.a});
t(()=>{const  {  x:  y}  =  o.a});
t(()=>{let x;({  x}  =  u)});
t(()=>{let x;({  x}  =  o.a)});
t(()=>{const  {a:  {x}}  =  o});
t(()=>{const  {  }  =  u});
t(()=>{const  {  [1]:x}  =  u});
t(()=>{(function(  {  x}  ){})()});
t(()=>{(function(  {  x}  =  n  ){})()});
t(()=>{for(const  {  x}  of  [n]);});
t(()=>{const  {  x = 1}  =  u});
t(()=>{const  [  x]  =  u});
t(()=>{const  [  x]  =  o.a});
t(()=>{const  [  x]  =  F(1)});
t(()=>{const  [  [ x]]  =  [1]});
t(()=>{let x;  [  x]  =  u});
t(()=>{for(const  x  of  u);});
t(()=>{for(const  x  of  o.a);});
t(()=>{  [  ...  u]});
t(()=>{  F(  ...  u)});
t(()=>{  F(  1,...  o.a)});
})();
