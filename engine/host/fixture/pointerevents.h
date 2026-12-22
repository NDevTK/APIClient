/* The pointer-events document: under a box of `pointer-events: none`, a box of each value css-ui-4 §6.2 and SVG 2 §15.6 give the
   property is the hit of elementFromPoint but for `none`, and the value reads back in lowercase, as Chrome for Testing
   159.0.8154.112 answers them. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_POINTEREVENTS_H
#define ENGINE_HOST_FIXTURE_POINTEREVENTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_POINTEREVENTS[] =
    "<!doctype html><html><body style='margin:0'><div style='pointer-events:none'><p id=d style='margin:0;height:50px'></p></div>"
    "<script>var d=document.getElementById('d');function v(l){return l.map(function(p){d.style.pointerEvents='';"
    "d.style.pointerEvents=p;return getComputedStyle(d).pointerEvents+':'+document.elementFromPoint(9,9).tagName}).join()}"
    "fetch('/api/pev/box?v='+v(['auto','all','visible','fill','stroke','painted','bounding-box','none','x']));"
    "fetch('/api/pev/case?v='+v(['visiblePainted','visibleFill','VISIBLESTROKE']));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
