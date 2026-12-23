/* A fixed box's place after its viewport scrolled, in one task and with nothing else written: its rectangle, its child's
   and its hit stay where they were in the window (css-position-3 §2.1 Containing Blocks of Positioned Boxes), and a box
   of the page moves. The values are Chrome 159.0.8154.112's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FIXEDSCROLL_H
#define ENGINE_HOST_FIXTURE_FIXEDSCROLL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FIXEDSCROLL[] =
    "<!doctype html><html><body style='margin:0;height:3000px'>"
    "<div id=fsF style='position:fixed;left:20px;top:20px;width:200px;height:60px'><b id=fsI>in</b></div>"
    "<p id=fsP style='position:absolute;left:20px;top:760px;width:100px;height:20px;margin:0'></p>"
    "<script>var fsL=[];function fsAt(n){var e=document.elementFromPoint(30,30),r=fsF.getBoundingClientRect(),"
    "i=fsI.getBoundingClientRect(),p=fsP.getBoundingClientRect();"
    "fsL.push([n,scrollY,r.top,Math.round(i.top),p.top,e&&e.id].join('_'))}"
    "fsAt('start');scrollTo(0,700);fsAt('down');scrollBy(0,30);fsAt('further');fsF.style.position='absolute';"
    "fsAt('absolute');fsF.style.position='fixed';scrollTo(0,0);fsAt('top');"
    "fetch('/api/fixedscroll?v='+fsL.join('~'))</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
