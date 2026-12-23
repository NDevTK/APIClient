/* Math functions of type `<number>` and `<integer>` (css-values-4 §10.9 "Type Checking") where a property takes one: a
   line-height a descendant inherits as a number, and the specified and computed values of the other numeric properties.
   Chrome 159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MATHNUMBER_H
#define ENGINE_HOST_FIXTURE_MATHNUMBER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MATHNUMBER[] =
    "<!doctype html><html><head><style>:root{--l:calc(1.25 / .875);--z:2}#d{font-size:20px}#d b{font-size:10px;display:bloc"
    "k}</style></head><body><div id=d><b id=b>x</b></div>"
    "<script>"
    "['calc(2 * 1.5)','var(--l)','calc(1.25 / .875)','calc(-1)','calc(1 - 1)','max(1, 1.5)','calc(1em / 10px)','calc(2em)',"
    "'calc(50% + 10px)','calc(1.2) ','calc(1 + 1px)','sign(1em - 1px)','calc(var(--z) * 1)','1.5','calc(1.5 * 1em)'].forEac"
    "h(function(v,i){d.style.lineHeight='';d.style.lineHeight=v;fetch('/api/mnb/l'+i+'?v='+encodeURIComponent(d.style.lineH"
    "eight+'|'+getComputedStyle(d).lineHeight+'|'+getComputedStyle(b).lineHeight+'|'+b.offsetHeight))});d.style.lineHeight="
    "'';[['z-index','calc(1 + 2)'],['z-index','calc(var(--z) * -1)'],['z-index','calc(1.5)'],['z-index','calc(2.4 + .1)'],["
    "'order','calc(3 - 5)'],['flex-grow','calc(1 / 2)'],['flex-grow','calc(-1)'],['flex-shrink','calc(var(--z) / 4)'],['opa"
    "city','calc(1 - .25)'],['opacity','calc(50% / 2)'],['tab-size','calc(2 * 2)'],['tab-size','calc(2 * 2px)'],['font-weig"
    "ht','calc(400 + 300)'],['column-count','calc(1 + 1)'],['flex','calc(1 + 1) 1 0px'],['animation-iteration-count','calc("
    "1 + 1)'],['-webkit-line-clamp','calc(1 + 1)'],['fill-opacity','calc(1 / 2)'],['aspect-ratio','calc(16 / 9)'],['aspect-"
    "ratio','calc(16) / calc(9)'],['font-size','calc(1em * var(--l))'],['grid-row-start','calc(1 + 1)'],['grid-column','spa"
    "n calc(1 + 1) / 4'],['letter-spacing','calc(1em / 10)'],['scale','calc(1 / 2)'],['font-stretch','calc(50% + 25%)'],['t"
    "ransition-duration','calc(1s / 2)']].forEach(function(r,i){d.style.cssText='';d.style.setProperty(r[0],r[1]);fetch('/a"
    "pi/mnb/p'+i+'?v='+encodeURIComponent(d.style.cssText+'|'+getComputedStyle(d).getPropertyValue(r[0])))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
