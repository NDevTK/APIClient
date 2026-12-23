/* The variable shorthand document: a shorthand with a var() in it beside a longhand of its own (css-variables-1 §3's
   pending-substitution value, css-cascade-5 §6 and css-logical-1 §4). Each value is Chrome 159.0.8154.112's for this page's own
   bytes. The rows run twenty-one pairs, physical and logical both ways round, through seven orders of the two declarations and
   their `!important`:
   - `computed`, `beside`: what a rule's two declarations compute to, and longhands beside them.
   - `text`, `values`: how the rule reads back, its longhands without a value left out.
   - `attr`, `set`: the same from a style attribute and from setProperty() and removeProperty().
   - `nested`: a shorthand over a shorthand. - `modes`: directions and writing modes. - `custom`: custom properties computed.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_VARSHORTHAND_H
#define ENGINE_HOST_FIXTURE_VARSHORTHAND_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_VARSHORTHAND[] =
    "<!doctype html><html><head><style>"
    ":root{--e:4px;--f:italic 700 20px/2 Arial;--b:3px dashed red;--c:url(#a) red;--t:color 2s 1s;--g:row;--n:2 3 7px;--l:square in"
    "side;--d:underline dotted red;--o:hidden scroll;--x:9px;--y:var(--x);--z:var(--no)}body{font-size:10px;color:#111}"
    "</style></head><body><script>"
    "var D=document,P=[['padding','--e','padding-left','1px'],['padding','--e','padding-inline-start','1px'],['padding-inline','--e"
    "','padding-left','1px'],['margin-inline','--e','margin-right','1px'],['margin','--e','margin-inline-end','var(--x)'],['inset',"
    "'--e','inset-inline-start','1px'],['border','--b','border-left-color','blue'],['border','--b','border-width','1px'],['border-t"
    "op','--b','border-left','1px solid blue'],['border-left','--b','border-left-style','solid'],['border-radius','--e','border-top"
    "-left-radius','1px'],['font','--f','font-size','2em'],['font','--f','font-variant','small-caps'],['font','--f','font-variation"
    "-settings','normal'],['background','--c','background-color','blue'],['flex','--n','flex-basis','1px'],['list-style','--l','lis"
    "t-style-type','disc'],['text-decoration','--d','text-decoration-color','blue'],['overflow','--o','overflow-x','clip'],['transi"
    "tion','--t','transition-duration','3s'],['gap','--e','column-gap','1px']],F=function(o){return[o[0]+':var('+o[1]+')',o[2]+':'+"
    "o[3]]},O=[function(a,b){return a+';'+b},function(a,b){return b+';'+a},function(a,b){return a+';'+b+'!important'},function(a,b)"
    "{return b+'!important;'+a},function(a,b){return a+'!important;'+b},function(a,b){return b+';'+a+'!important'},function(a,b){re"
    "turn a+'!important;'+b+'!important'}],s=D.createElement('style'),t='',A=[],i;P.forEach(function(p){O.forEach(function(o){var d"
    "=o.apply(null,F(p));A.push([p,d]);t+='.k'+(A.length-1)+'{'+d+'}'})});s.textContent=t;D.head.appendChild(s);var G=function(k,v)"
    "{fetch('/api/vsh/'+k+'?v='+encodeURIComponent(v))},E=function(c,a){var e=D.createElement('p');e.className=c;if(a)e.style.cssTe"
    "xt=a;D.body.appendChild(e);return e},C=function(t){return t.replace(/[\\w-]+: ;( |$)/g,'').trim()},Q={};P.forEach(function(p){Q"
    "[p[2]]=p[2]=='border-width'?'border-top-width':p[2]=='border-left'?'border-left-color':p[2]=='font-variant'?'font-variant-caps"
    "':p[2]});G('computed',A.map(function(a,n){var c=getComputedStyle(E('k'+n));return c.getPropertyValue(Q[a[0][2]])}).join('|'));"
    "G('beside',A.map(function(a,n){if(n%7>1)return'';var c=getComputedStyle(D.querySelector('.k'+n));return[c.paddingTop,c.padding"
    "Right,c.fontWeight,c.borderTopStyle,c.borderRightWidth].join(' ')}).join('|'));G('text',A.map(function(a,n){return n%7==0||n%7"
    "==1||n%7==4?C(s.sheet.cssRules[n].style.cssText):''}).join('|'));G('values',A.map(function(a,n){if(n%7>1)return'';var r=s.shee"
    "t.cssRules[n].style;return r.getPropertyValue(a[0][0])+'/'+r.getPropertyValue(a[0][2])}).join('|'));G('attr',P.map(function(p)"
    "{return[0,1].map(function(k){var e=E('',O[k].apply(null,F(p)));return C(e.style.cssText)+'='+getComputedStyle(e).getPropertyVa"
    "lue(Q[p[2]])})}).join('|'));G('set',P.map(function(p){var e=E(''),q;e.style.setProperty(p[0],'var('+p[1]+')');e.style.setPrope"
    "rty(p[2],p[3]);q=C(e.style.cssText)+'='+getComputedStyle(e).getPropertyValue(Q[p[2]]);e.style.removeProperty(p[2]);return q+'="
    "'+C(e.style.cssText)}).join('|'));G('nested',['border:var(--b);border-width:var(--x)','border-width:var(--x);border:var(--b)',"
    "'border:var(--b);border-color:var(--no)','font:var(--f);font-family:var(--no,Times)','font:var(--f);font:12px Arial','font:12p"
    "x Arial;font:var(--f)','padding:1px;padding-inline:var(--e)','padding-inline:var(--e);padding:1px','padding-inline:var(--e);pa"
    "dding:var(--x)','padding:var(--x);padding-inline:var(--e)','padding:var(--e);padding:var(--x)','padding:var(--no);padding-left"
    ":1px','font:var(--no);font-size:7px'].map(function(d){var e=E('',d),c=getComputedStyle(e),z=e.style;return C(z.cssText)+'='+[c"
    ".borderTopWidth,c.borderLeftWidth,c.borderLeftStyle,c.fontFamily,c.fontSize,c.paddingLeft,c.paddingTop,z.font,z.fontVariant,z."
    "border,z.borderWidth,z.padding].join('/')}).join('|'));G('modes',['direction:rtl','writing-mode:vertical-rl','writing-mode:ver"
    "tical-lr;direction:rtl'].map(function(m){return['padding-inline:var(--e)','padding-inline-start:var(--e);padding-left:1px;padd"
    "ing-top:2px','padding-left:1px;padding-inline:var(--e) var(--x)','margin-block:var(--e) var(--x)'].map(function(d){var c=getCo"
    "mputedStyle(E('',m+';'+d));return[c.padding,c.margin,c.borderWidth,c.paddingInlineStart,c.marginBlockEnd].join('/')})}).join('"
    "|'));var R=getComputedStyle(D.documentElement);G('custom',['--e','--y','--z','--f','--q'].map(function(n){return R.getProperty"
    "Value(n)}).join('|'))"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
