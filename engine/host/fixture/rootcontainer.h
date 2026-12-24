/* The root container document (`rootcontainer`): frames whose root or body is contained, some of them query containers whose size
   the body's style waits for. css-contain-2 §2 "Strong Containment: the contain property" keeps the body's `overflow` from the
   window there, so the window's bar is found with no style of the body (core/layout/containment.h). A frame states its root's
   client box and scroll height, its body's client width, `overflow-y` and `padding-top`. The answers are Chrome
   159.0.8154.112's. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ROOTCONTAINER_H
#define ENGINE_HOST_FIXTURE_ROOTCONTAINER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ROOTCONTAINER[] =
    "<!doctype html><html><body><script>"
    "const C={'plain':'body{overflow:hidden}',"
    "'inline':'html{container-type:inline-size}@container (min-width:10px){body{overflow:hidden}}',"
    "'both':'html{container-type:size}@container (min-height:10px){body{overflow:hidden;writing-mode:vertical-rl}}',"
    "'gone':'html{container-type:inline-size}@container (min-width:10px){body{display:none}}',"
    "'width':'html{container-type:inline-size}@container (width:285px){body{padding-top:7px}}@container (width:300px){body{padding-top:9px}}',"
    "'unit':'html{container-type:inline-size}body{width:50cqw}',"
    "'body':'body{container-type:inline-size;overflow:hidden}',"
    "'layout':'html{contain:layout}body{overflow:hidden}'};let left=0;const out={};\n"
    "for(const k in C){left++;const f=document.createElement('iframe');f.style.cssText='width:300px;height:200px;border:0';\n"
    "f.srcdoc='<!doctype html><style>body{margin:0}div{height:1000px}'+C[k]+'</style><body><div></div>';\n"
    "f.onload=()=>requestAnimationFrame(()=>requestAnimationFrame(()=>{const d=f.contentDocument,e=d.documentElement,b=d.body,s=getComputedStyle(b);\n"
    "out[k]=[e.clientWidth,e.clientHeight,e.scrollHeight,b.clientWidth,s.overflowY,s.paddingTop].join('.');\n"
    "if(!--left)fetch('/api/rootcontainer?'+Object.keys(C).map(k=>k+'='+out[k]).join('&'))}));document.body.append(f)}\n"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
