/* A property value's var()s replaced by nothing or by a value of another grammar, as Tailwind writes its composable
   utilities: the computed value is the property's own parse of what is left (css-values-5 "Invalid Substitution"), whatever
   white space stands between its parts. Chrome 159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_VARSPACE_H
#define ENGINE_HOST_FIXTURE_VARSPACE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_VARSPACE[] =
    "<!doctype html><html><head><style>:root{--e: ;--bad:foo}#d{--n:tabular-nums}</style></head><body><div id=d></div>"
    "<script>"
    "[['font-variant-numeric','var(--e,) var(--x,) tabular-nums var(--y,)'],['font-variant-numeric','var(--x,) var(--n) sla"
    "shed-zero ordinal'],['font-variant-numeric','var(--bad)'],['font-variant-numeric','var(--x,)'],['font-variant-ligature"
    "s','var(--x,)  no-common-ligatures'],['font-variant-east-asian','ruby var(--x,)  jis78'],['font-variant-alternates','v"
    "ar(--bad)'],['display','var(--x,) block var(--x,)'],['width','var(--x,) 10px var(--e)'],['color','var(--x,)  red '],['"
    "font-weight','var(--x,) bold'],['z-index','var(--x,) 3'],['z-index','var(--bad)'],['opacity','var(--x,)  .5'],['line-h"
    "eight','var(--x,)  1.5 '],['quotes','var(--x,)  \"a\"   \"b\"'],['list-style-type','var(--x,) disc'],['font-family','v"
    "ar(--x,)  Foo   Bar , serif'],['will-change','var(--x,)  transform '],['transform','var(--x,) var(--y,)  translateX(1p"
    "x)  var(--z,) scale(2)'],['filter','var(--x,) var(--y,) blur(1px) var(--z,)'],['box-shadow','var(--x,0 0 #0000), var(-"
    "-y,0 0 #0000),  0 1px red'],['font-style','var(--bad)'],['text-overflow','var(--x,) ellipsis'],['touch-action','var(--"
    "x,) var(--y,) pan-y'],['align-items','var(--x,) safe   center'],['content','var(--x,) \"a\"  \"b\"'],['counter-reset',"
    "'var(--x,) a  2   b'],['transition-property','var(--x,) opacity ,  color'],['appearance','var(--bad)'],['text-decorati"
    "on-line','var(--x,) underline   overline'],['contain','var(--x,) var(--y,) paint  var(--z,)'],['font-feature-settings'"
    ",'var(--x,) \"abcd\"  1'],['grid-template-columns','var(--x,)  1px   2px'],['aspect-ratio','var(--x,) 1  /  2'],['-web"
    "kit-line-clamp','var(--x,) 3'],['order','var(--x,) 2'],['stroke-dasharray','var(--x,) 1  2'],['tab-size','var(--x,) 3'"
    "],['font-weight','var(--e)']].forEach(function(r,i){d.style.cssText='position:absolute';d.style.setProperty(r[0],r[1])"
    ";fetch('/api/vsp/'+i+'?v='+encodeURIComponent(getComputedStyle(d).getPropertyValue(r[0])))});var P=[].slice.call(getCo"
    "mputedStyle(d)).filter(function(p){return p.slice(0,2)!='--'}),V=['foo','1px 2px 3px 4px 5px','calc(1px + 1s)','\"s\"'"
    ",'-1','1e99','rgb(1 2)','url(x) foo','foo(1)','var(--none)','#12','10%  foo',',','a / b','1.5','-1px','auto','none','n"
    "ormal',' '];V.forEach(function(v,i){var o=[];d.style.cssText='';d.style.setProperty('--v',v);P.forEach(function(p){if("
    "i!=9&&CSS.supports(p,v))return;d.style.setProperty(p,'var(--v)');var a=getComputedStyle(d).getPropertyValue(p);d.style"
    ".setProperty(p,'unset');var b=getComputedStyle(d).getPropertyValue(p);d.style.removeProperty(p);if(a!==b)o.push(p+':'+"
    "a+'|'+b)});fetch('/api/vsp/bad'+i+'?v='+encodeURIComponent(o.join(' ')||P.length>99&&'unset'))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
