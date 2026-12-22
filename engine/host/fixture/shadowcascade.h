/* The shadow cascade document (core/css/element_rule_collector.h, css_cascade.h): what the sheets of a shadow tree give the
   element that hosts it and the elements its slots are assigned, and the order of the trees' declarations. The values are
   `z-index`, each Chrome 159.0.8154.112's for this page's own bytes.
   - `host`: `:host`, `:host()` and `:host-context()`, alone, in compounds, under combinators, nested and in lists.
   - `slotted`: `::slotted()` by its argument, its slot's selector and its specificity, and through a slot of a slot.
   - `context`: normal and important declarations of two and three trees, beside a style attribute, a layer and an id.
   - `pseudo`: the ::before and ::after of a host and of a slotted element.
   - `text`: the selectors' serialization, and the same selectors through the query methods.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SHADOWCASCADE_H
#define ENGINE_HOST_FIXTURE_SHADOWCASCADE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SHADOWCASCADE[] =
    "<!doctype html><html><style>:host,:host(*),:host-context(*),::slotted(*){z-index:99}.o{z-index:3}.oi{z-index:4!important}"
    "@layer l{.ol{z-index:5}.oli{z-index:6!important}}</style><body class=ctx>"
    "<div id=a><p></p><p></p><p></p><p class=a></p><p class='a b'></p><p class=c></p><p class=d></p><p class=e></p><p class=f></p>"
    "<p class=g></p><p class=h></p><p class='h i'></p><p class=j></p><p class=k></p><p class='l m'></p></div>"
    "<div id=b><q></q><q class=a></q><q class='a b' id=q1></q><q slot=n></q><q slot=n class=c></q><q class=d><q class=a></q></q>"
    "<b class=a></b><q slot=none class=a></q></div>"
    "<div id=c><p class=o></p><p class=oi></p><p class=ol></p><p class=oli></p><p style='z-index:7'></p>"
    "<p style='z-index:7!important'></p><p class=o></p><p class=oi></p></div><div id=d>"
    "<span class=o></span><span class=oi></span><span></span><span style='z-index:7'></span></div><script>"
    "function Z(e,p){return getComputedStyle(e,p).zIndex}function $(i){return document.getElementById(i)}"
    "function S(e,h){var r=e.attachShadow({mode:'open'});r.innerHTML=h;return r}"
    "function A(l,p){return [].map.call(l,function(e){return Z(e,p)}).join('.')}var a=$('a').children,b=$('b'),c=$('c').children,"
    "d=$('d'),t=[];"
    "['<style>:host{z-index:10}</style>','<style>*{z-index:11}:root{z-index:11}p:host{z-index:11}div :host{z-index:11}</style>',"
    "'<style>p{z-index:12}:host p{z-index:13}:host>i{z-index:14}:host+i{z-index:15}</style><p></p><i></i><i></i>',"
    "'<style>:host(.a){z-index:16}:host(.b){z-index:17}</style>','<style>:host(.a.b){z-index:18}:host(.a){z-index:19}:host{z-index:20}"
    "</style>','<style>:host(:not(.c)){z-index:21}:host(.c,.d){z-index:22}</style>',"
    "'<style>:host-context(.ctx){z-index:23}:host-context(.no){z-index:24}</style>',"
    "'<style>:host-context(.ctx) i{z-index:25}:host-context(body.ctx)>u{z-index:26}</style><i></i><s><u></u></s><u></u>',"
    "'<style>:host{& i{z-index:27}u{z-index:28}z-index:29}:host(.f){u{z-index:30}}</style><i></i><u></u>',"
    "'<style>:is(:host){z-index:31}:where(:host(.g)) i{z-index:32}:not(:host){z-index:33}</style><i></i><u></u>',"
    "'<style>:host.h{z-index:34}:host:not(.i){z-index:35}</style>','<style>:host:not(.i){z-index:36}:host(:not(.i)){z-index:37}</style>',"
    "'<style>:host(.no),i,:host(.j){z-index:38}@media all{:host{z-index:39}}</style><i></i>',"
    "'<style>:host(.no .k),i{z-index:40}:host(){z-index:41}:host( .k ){z-index:42}</style><i></i>',"
    "'<style>:host(.l) :host(.m){z-index:43}:host(.l) .n i{z-index:44}:host([class~=m]) .n>:first-child{z-index:45}</style>"
    "<b class=n><u></u><i></i></b>'].forEach(function(h,i){var r=S(a[i],h);t.push(Z(a[i])+'_'+A(r.querySelectorAll('i,u,p')))});"
    "fetch('/api/shcas/host?v='+t.join('-'));"
    "var r=S(b,'<style>::slotted(q){z-index:50}::slotted(.a){z-index:51}::slotted(#q1){z-index:52}::slotted(.b){z-index:53}"
    "slot[name=n]::slotted(q){z-index:54}.w ::slotted(.c){z-index:55}::slotted(.d .a){z-index:56}::slotted(b),i{z-index:57}"
    "slot{z-index:58}::slotted(i){z-index:59}:host ::slotted(b.a){z-index:60}b::slotted(q){z-index:61}</style><slot></slot>"
    "<p class=w><slot name=n><i class=a></i></slot></p><slot name=e><i></i></slot>');"
    "fetch('/api/shcas/slotted?v='+A(b.querySelectorAll('*'))+'_'+A(r.querySelectorAll('i,slot')));"
    "['{z-index:70}','{z-index:71!important}','{z-index:72}','{z-index:73!important}','{z-index:74}','{z-index:75!important}',"
    "'(#x,.o){z-index:76}','(.oi){z-index:77}'].forEach(function(h,i){S(c[i],'<style>:host'+h+'</style>')});"
    "r=S(d,'<style>::slotted(*){z-index:80}::slotted(.oi){z-index:81!important}.v{z-index:82}::slotted([style]){z-index:83!important}"
    "x-i::slotted(span){z-index:1}</style><div class=v><slot></slot><u></u></div>');"
    "var e=S(r.querySelector('div'),'<style>:host{z-index:84}::slotted(*){z-index:85}::slotted(.oi){z-index:86!important}"
    "::slotted(u){z-index:87}::slotted(slot){z-index:88}</style><slot></slot>');"
    "var g=S(d.children[2],'<style>:host{z-index:89}</style>');"
    "fetch('/api/shcas/context?v='+A(c)+'_'+A(d.children)+'_'+A(r.querySelectorAll('div,slot,u')));"
    "r=S(document.body.appendChild(document.createElement('div')),'<style>:host::before{content:\"a\";z-index:90}:host(.p)::after{"
    "content:\"b\";z-index:91}::slotted(q)::before{content:\"c\";z-index:92}::slotted(.r)::after{content:\"d\";z-index:93}"
    ":host( div )::before{z-index:94}</style><slot></slot>');var h=r.host;h.innerHTML='<q></q><q class=r></q>';"
    "t=[Z(h,'::before'),Z(h,'::after')];h.className='p';t.push(Z(h,'::after'),A(h.children,'::before'),A(h.children,'::after'),Z(h));"
    "h.firstChild.className='r';h.lastChild.slot='x';t.push(A(h.children,'::before'),A(h.children,'::after'));"
    "fetch('/api/shcas/pseudo?v='+t.join('.'));"
    "r.innerHTML='<style>:host( .a , b ){}:HOST{}::slotted( .b){}:host-context(.c)>i{}::slotted(q)::before{}::slotted(q):hover{}"
    "::slotted(a b){}::slotted(a,b){}:host(a b){}::slotted{}</style><i></i>';t=[].map.call(r.querySelector('style').sheet.cssRules,"
    "function(x){return x.selectorText});[[document,':host'],[r,':host'],[r,':host i'],[r,':host>i'],[document,'::slotted(q)']]"
    ".forEach(function(x){try{t.push(x[0].querySelectorAll(x[1]).length)}catch(y){t.push(y.name)}});"
    "try{t.push(h.matches(':host'))}catch(y){t.push(y.name)}t.push(r.querySelector('i').matches(':host i'),"
    "CSS.supports('selector(:host(.a))'),CSS.supports('selector(::slotted(.a))'),CSS.supports('selector(:host-context(.a))'),"
    "CSS.supports('selector(::slotted(.a .b))'));"
    "fetch('/api/shcas/text?v='+encodeURIComponent(t.join('|')));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
