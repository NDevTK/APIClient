// What an error's `stack` says. `stack.txt` is what Chrome 159.0.8154.112 prints of it as an inline script that a script added.
{
function t(name, f){ try { var r = f(); print('== '+name+'\n'+(r && r.stack || r)); } catch(e){ print('== '+name+' threw\n'+e.stack); } }
class A { constructor(){ this.e = new Error('ctor'); } m(){ return new Error('m'); } static s(){ return new Error('s'); } get g(){ return new Error('g'); } #p(){ return new Error('p'); } q(){ return this.#p(); } ['x'+'y'](){return new Error('xy');} f = () => new Error('field'); }
class B extends A { constructor(){ super(); } m(){ return super.m(); } }
t('ctor', ()=>new A().e); t('ctorB', ()=>new B().e); t('m', ()=>new A().m()); t('Bm', ()=>new B().m()); t('static', ()=>A.s()); t('getter', ()=>new A().g); t('private', ()=>new A().q()); t('computed', ()=>new A().xy()); t('field', ()=>new A().f());
var o = { a(){ return new Error('a'); }, b: function(){ return new Error('b'); }, c: ()=>new Error('c'), ['d e'](){ return new Error('d'); }, 3(){ return new Error('3'); }, get h(){ return new Error('h'); } };
t('o.a', ()=>o.a()); t('o.b', ()=>o.b()); t('o.c', ()=>o.c()); t('o.d', ()=>o['d e']()); t('o.3', ()=>o[3]()); t('o.h', ()=>o.h);
var al = { z: o.a }; t('alias', ()=>al.z()); t('call undefined', ()=>o.a.call(undefined)); t('call 5', ()=>o.a.call(5)); t('call str', ()=>o.a.call('s'));  t('call null proto', ()=>o.a.call(Object.create(null)));t('call arr', ()=>o.a.call([])); t('call fn', ()=>o.a.call(function zz(){}));
t('map', ()=>[1].map(function cb(){ return new Error('map'); })[0]);
t('forEach arrow', ()=>{ var r; [1].forEach(()=>{ r = new Error('fe'); }); return r; });
t('sort', ()=>{ var r; [1,2].sort(()=>{ r = new Error('so'); }); return r; });
t('JSON', ()=>JSON.parse('{'));
t('null read', ()=>null.x); t('undef call', ()=>undefinedFn()); t('native throw', ()=>[].reduce(()=>0)); t('ctor native', ()=>new Array(-1)); t('sym', ()=>Symbol()+'');
t('eval', ()=>eval('new Error("ev")')); t('eval fn', ()=>eval('(function ef(){ return new Error("ev2") })')()); t('Function', ()=>new Function('return new Error("fn")')());
t('sourceURL', ()=>eval('new Error("su")\n//# sourceURL=my.js'));
t('new f', ()=>{ function F(){ this.e=new Error('F'); } return new F().e; });
t('Reflect.construct', ()=>{ function F(){ this.e=new Error('F'); } return Reflect.construct(F,[],Array).e; });
t('bound', ()=>{ function F(){ return new Error('F'); } return F.bind(null)(); });
t('proxy', ()=>{ return new Proxy({}, {get(){ return new Error('trap'); }}).x; });
t('toString', ()=>{ var r; ''+{toString(){ r=new Error('ts'); return ''; }}; return r; });
t('valueOf', ()=>{ var r; +{valueOf(){ r=new Error('vo'); return 1; }}; return r; });
t('named expr', ()=>(function nm(){ return new Error('nm'); })());
t('name changed', ()=>{ function a1(){ return new Error('x'); } Object.defineProperty(a1,'name',{value:'other'}); return a1(); });
t('name var', ()=>{ var vv = function(){ return new Error('vv'); }; return vv(); });
t('assign member', ()=>{ var q={}; q.r = {}; q.r.s = function(){ return new Error('s'); }; return q.r.s(); });
t('proto member', ()=>{ function K(){} K.prototype.w = function(){ return new Error('w'); }; return new K().w(); });
}
{
class A { *[Symbol.iterator](){ yield new Error('i'); } 'a-b'(){ return new Error; } $x(){ return new Error; } 'é'(){ return new Error; } set z(v){ this.e = new Error; } static #q(){ return new Error; } static r(){ return A.#q(); } static { this.sb = new Error; } fld = new Error; static sf = new Error; }
const u = (name, f) => { const r = f(); print(name, String(r.stack).split('\n')[1]); };
u('iter', ()=>new A()[Symbol.iterator]().next().value); u('a-b', ()=>new A()['a-b']()); u('$x', ()=>new A().$x()); u('é', ()=>new A().é()); u('set', ()=>{ var a=new A(); a.z=1; return a.e; }); u('sq', ()=>A.r()); u('sb', ()=>A.sb); u('fld', ()=>new A().fld); u('sf', ()=>A.sf);
}
{
Error.prepareStackTrace = function(e, s){ return [e === er || 'other', Array.isArray(s), s.length, arguments.length, this === Error, s[0].constructor && s[0].constructor.name, Object.prototype.toString.call(s[0])].join(); };
var er; er = new Error('x'); print(er.stack); print(er.stack === er.stack);
Error.prepareStackTrace = (e, s) => s; 
class A4 { m(){ return new Error('m'); } } var S = new A4().m().stack; var c = S[0];
for (var k of Object.getOwnPropertyNames(Object.getPrototypeOf(c))) { if (k==='constructor' || k==='getScriptHash') continue; for (var f of S) try { var v = f[k](); print(k, typeof v, typeof v === 'function' || typeof v==='object' && v ? Object.prototype.toString.call(v) : v); } catch(x){ print(k, 'threw', x); } }
print(String(c)); var N = [1].map(()=>new Error('n').stack)[0]; print(N.map(String).join('\n')); print(N[1].isNative(), N[1].getFileName(), N[1].getLineNumber(), N[1].getColumnNumber(), N[1].getFunctionName(), N[1].getMethodName(), N[1].getTypeName(), N[1].isToplevel());
var n = 0; Error.prepareStackTrace = ()=>{ n++; return n; }; var q = new Error('z'); print(n); q.stack; print(n); q.stack; print(n, q.stack);
var o={}; Error.captureStackTrace(o); print(n, o.stack, n);
Error.prepareStackTrace = ()=>{ throw new Error('inside'); }; try { print(new Error('t').stack); } catch(x) { print('threw'); Error.prepareStackTrace = undefined; print(x.message); }
Error.prepareStackTrace = 5; print(new Error('five').stack.split('\n')[0]); Error.prepareStackTrace = undefined;
print('prepareStackTrace' in Error); var w = new Error('later'); Error.prepareStackTrace = ()=>'L'; print(w.stack); Error.prepareStackTrace = undefined; print(new Error('u').stack.split('\n')[0]);
print(eval("Error.prepareStackTrace=(e,s)=>s; new Error('u').stack")[0].getEvalOrigin()); var E0 = eval("new Error('u').stack")[0]; print(E0.isEval(), E0.getFileName(), E0.getScriptNameOrSourceURL(), E0.getFunctionName(), E0.getLineNumber(), E0.getColumnNumber());
}
{
var h = e => String(e.stack).split('\n    at')[0];
var e=new Error('a'); e.message='b'; print(1, h(e)); e.message='c'; print(1, h(e)); e.name='Z'; print(1,h(e));
e=new Error('a'); e.name='N'; print(2,h(e)); e.name='N2'; print(2,h(e));
e=new Error('a'); delete e.message; print(3,h(e)); e=new Error(); e.message='late'; print(4,h(e)); e=new Error(); print(5,h(e)); e.message='later'; print(5,h(e));
Error.prototype.message='pm'; e=new Error(); print(6,h(e)); Error.prototype.message='';
var n=0; Object.defineProperty(Error.prototype,'name',{get(){ n++; return 'G'+n; }, configurable:true}); e=new Error('x'); print(7,n); h(e); print(7,n,h(e),h(e)); Object.defineProperty(Error.prototype,'name',{value:'Error',writable:true,configurable:true});
e=new Error('x'); e.name={toString(){ return 'obj'; }}; print(8,h(e)); e=new Error('x'); e.name=Symbol('q'); try { print(9,h(e)); } catch(x) { print(9,'threw',x); }
e=new Error('x'); e.name=''; print(10,h(e)); e=new Error(''); e.name=''; print(11,JSON.stringify(h(e)));
e=new Error('x'); e.toString=()=>'own'; print(12,h(e)); e=new TypeError('x'); Object.setPrototypeOf(e,null); print(13,h({stack:Object.getOwnPropertyDescriptor(e,'stack').get.call(e)}));
var o={name:'O',message:'M'}; Error.captureStackTrace(o); o.name='P'; o.message='Q'; print(14,h(o)); o={}; Error.captureStackTrace(o); print(15,JSON.stringify(h(o))); o=[1,2]; Error.captureStackTrace(o); print(16,h(o)); o=function ff(){}; Error.captureStackTrace(o); print(17,h(o)); 
o=Object.create(null); Error.captureStackTrace(o); print(18,h(o));
var ch = Object.create(new Error('up')); print(19, ch.stack, Object.hasOwn(ch,'stack')); ch.stack = 'x'; print(19, ch.stack, Object.getOwnPropertyDescriptor(ch,'stack')&&JSON.stringify(Object.getOwnPropertyDescriptor(ch,'stack')));
function cap(){ var o = {}; Error.captureStackTrace(o, cap); return o; } print(20, cap().stack); function cap2(){ var o = {name:'N', message:'M'}; Error.captureStackTrace(o); return o; } print(20, cap2().stack);
try { Error.captureStackTrace(5) } catch(x){ print(21, x) } try { Error.captureStackTrace(Object.freeze({})) } catch(x){ print(22, x) } print(Error.captureStackTrace({}));  var o={toString(){return 'TS'}}; Error.captureStackTrace(o, function(){}); print(23, JSON.stringify(o.stack));
var e5 = new Error('re'); var before = e5.stack; Error.captureStackTrace(e5); print(24, h(e5), e5.stack===before, Object.getOwnPropertyNames(e5));
var a = new Error('c', {cause: 1}); print(25, Object.getOwnPropertyNames(a)); print(Object.getOwnPropertyNames(new AggregateError([], 'm'))); print(26, new AggregateError([new Error('1')], 'm').stack);
}
