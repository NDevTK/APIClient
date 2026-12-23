/* The computed value of clip-path's basic shapes: css-shapes-1 §3.2 "Computed Values of Basic Shapes" as §3.3 writes it. Chrome
   159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SHAPEVALUE_H
#define ENGINE_HOST_FIXTURE_SHAPEVALUE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SHAPEVALUE[] =
    "<!doctype html><html><body style=\"font-size:10px\">"
    "<script>"
    "var T=['inset(0)','inset(1px 2px 1px 2px)','inset(1em round 0)','inset(0 round 1em / 2px 3px)','inset(5% 1px 5%)','cir"
    "cle()','circle(at left top)','circle(20px at center)','circle(closest-side at right 10px bottom 5%)','circle(5px at 10"
    "% 0)','ellipse()','ellipse(1em 50% at top)','ellipse(farthest-side closest-side at 20px)','polygon(0 0,1em 0,calc(50% "
    "+ 1em) 10px)','polygon(evenodd,0 0,1px 0,2px 2px)','polygon(nonzero, 0 0, 1px 0 , 2px 2px)','rect(0 1em auto 10%)','re"
    "ct(1px 2px 3px 4px round 5px)','xywh(0 1em 10px 20% round 0)','inset(0) padding-box','border-box circle(1px)','inset(0"
    ") border-box','content-box','inset(calc(1px + 1px))','circle(at 10px)','circle(at bottom 10px right 5px)','circle(at c"
    "alc(1px + 2%) 0)','inset(0px round 5px 5px 5px 5px / 5px)','none'];T.forEach(function(v,i){var e=document.createElemen"
    "t('p');e.style.clipPath=v;document.body.appendChild(e);fetch('/api/shv/'+i+'?v='+encodeURIComponent(getComputedStyle(e"
    ").clipPath))})"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
