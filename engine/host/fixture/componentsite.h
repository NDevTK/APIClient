/* The component site document: what a page built on a component library's custom elements reads. Each value is Chrome
   159.0.8154.112's for this page's own bytes.
   - `parts`: the `z-index` ::part() rules give a part (css-shadow-parts-1): by one name and by several, with a pseudo-class and a
     pseudo-element after it, through `exportparts` renamed and not, against the tree's own rule, its `!important` one and the
     style attribute, and after the names change.
   - `selector`: the text ::part() selectors read back as, or none.
   - `import`: whether a custom element is upgraded and connected in a copy importNode() or cloneNode() makes of a template's
     content, defined before the copy and after it, in the document and in a shadow tree.
   - `order`: the places of grid items given `order`, and of a replaced flex item whose `overflow` lets it shrink.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COMPONENTSITE_H
#define ENGINE_HOST_FIXTURE_COMPONENTSITE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COMPONENTSITE[] =
    "<!doctype html><html><head><style>#h::part(a){z-index:1}#h::part(b c){z-index:2}.on::part(d):not(:hover){z-index:3}::part(e){z-index:4}#h::part(e){z-index:5}"
    "#h::part(f):hover{z-index:6}#h::part(g)::before{content:'';z-index:7}#h ::part(a){z-index:8}#h::part(out){z-index:9}"
    "#h::part(same){z-index:10}#h::part(two){z-index:11}#h::part(i){z-index:12}#h::part(j){z-index:13!important}"
    "p::part(a){z-index:14}#h::part(k){z-index:15}"
    ".g{display:grid;grid-template-columns:100px 200px 50px;width:400px;margin:0}.g>*{height:10px;margin:0}"
    ".h{display:grid;grid-auto-flow:column;grid-template:20px 20px/50px;grid-auto-columns:60px;width:200px}.h>*{margin:0;height:9px}"
    ".f{display:flex;width:96px}</style></head><body><div id=h class=on></div><div class=g><p id=e style='order:3'></p><p id=f style='order:1'></p><p id=g></p><p id=i style='order:1'></p>"
    "<p id=j style='order:-1;grid-column:2'></p></div><div class=h><p id=k style='order:3'></p><p id=l style='order:-1'></p><p id=m></p></div>"
    "<div class=f><svg id=n width=138 height=26></svg></div><div class=f><canvas id=o width=138 height=26></canvas></div><script>"
    "var D=document,h=D.getElementById('h'),r=h.attachShadow({mode:'open'}),t=[];r.innerHTML='<style>*{z-index:90}.i{z-index:91!important}"
    ".j{z-index:92!important}</style><b part=a></b><b part=\"b c\"></b><b part=b></b><b part=d></b><b part=e></b><b part=f></b><b part=g></b><b></b>"
    "<b part=i class=i></b><b part=j class=j></b><b part=k style=\"z-index:93\"></b><section exportparts=\"in: out, same , in:two,:x,y:\"></section>';"
    "r.querySelector('section').attachShadow({mode:'open'}).innerHTML='<style>*{z-index:80}</style><b part=in></b><b part=same></b><b part=a></b>"
    "<b part=\"y x\"></b>';function Z(e,p){return getComputedStyle(e,p).zIndex}function A(){var o=[];r.querySelectorAll('b').forEach(function(e){"
    "o.push(Z(e))});r.querySelector('section').shadowRoot.querySelectorAll('b').forEach(function(e){o.push(Z(e))});return o.join('.')}"
    "t.push(A(),Z(r.querySelector('[part=g]'),'::before'));h.className='';r.querySelector('b').part.add('e');"
    "r.querySelector('section').setAttribute('exportparts','a:e');t.push(A());fetch('/api/csite/parts?v='+t.join('_'));"
    "fetch('/api/csite/selector?v='+encodeURIComponent(['::part(a)','::part( a  b )','::part()','::part(a,b)','::part(1)','a ::part(a)',"
    "'::part(a) b','::part(a)::part(b)',':is(::part(a))',':not(::part(a))',':host::part(a)','::PART(A)','::part(a):hover::before',"
    "'::part(a):first-child','::part(a):checked','::part(a):not(:focus)','::part(a).b','::slotted(a)::part(b)'].map(function(s){"
    "var y=new CSSStyleSheet();y.replaceSync(s+'{}');return y.cssRules.length?y.cssRules[0].selectorText:'-'}).join('|')));"
    "t=[];function C(n){customElements.define(n,class extends HTMLElement{constructor(){super();this.u=1}connectedCallback(){this.c=1}})}"
    "function T(k,f){var a='x-'+k+'a',b='x-'+k+'b',p=D.createElement('template'),q=D.createElement('template'),e,g;p.innerHTML='<i><'+a+'></'+a+"
    "'></i>';q.innerHTML='<i><'+b+'></'+b+'></i>';C(b);e=f(p).querySelector(a);g=f(q).querySelector(b);C(a);t.push([e.u,e.c,g.u,g.c].map("
    "function(v){return v||0}).join(''))}var s=D.createElement('div');D.body.append(s);var w=s.attachShadow({mode:'open'});"
    "T('l',function(p){D.body.append(D.importNode(p.content,true));return D});T('s',function(p){w.append(D.importNode(p.content,true));return w});"
    "T('c',function(p){w.append(p.content.cloneNode(true));return w});T('o',function(p){return D.importNode(p.content,true)});"
    "T('n',function(p){return p.content.cloneNode(true)});fetch('/api/csite/import?v='+t.join('.'));"
    "fetch('/api/csite/order?v='+['e','f','g','i','j','k','l','m','n','o'].map(function(k){"
    "var e=D.getElementById(k),q=e.getBoundingClientRect(),z=e.parentNode.getBoundingClientRect();return [q.x-z.x,q.y-z.y,q.width].map(Math.round)"
    ".join('_')}).join('.'))</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
