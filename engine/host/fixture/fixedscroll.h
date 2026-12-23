/* A fixed box's place after its viewport scrolled, in one task and with nothing else written: its rectangle, its child's
   and its hit stay where they were in the window (css-position-3 §2.1 Containing Blocks of Positioned Boxes), a rotated
   one's rectangle with them, and a box of the page moves. Its offsetTop holds no scroll, and one placed past the
   document's end adds nothing to scroll to. The values are Chrome 159.0.8154.112's. The second list scrolls the page 40
   times and reads each time, over one layout.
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
    "<div id=fsV style='position:fixed;top:300px;left:300px;width:100px;height:50px;transform:rotate(90deg)'></div>"
    "<div style='position:fixed;bottom:-5000px;left:0;width:10px;height:10px'></div>"
    "<p id=fsP style='position:absolute;left:20px;top:760px;width:100px;height:20px;margin:0'></p>"
    "<script>var fsL=[];function fsAt(n){var e=document.elementFromPoint(30,30),r=fsF.getBoundingClientRect(),"
    "i=fsI.getBoundingClientRect(),p=fsP.getBoundingClientRect();"
    "fsL.push([n,scrollY,r.top,Math.round(i.top),p.top,e&&e.id].join('_'))}"
    "function fsMore(n){fsL.push([n,fsF.offsetTop,fsV.getBoundingClientRect().top,"
    "document.documentElement.scrollHeight].join('_'))}"
    "fsAt('start');scrollTo(0,700);fsAt('down');fsMore('more');scrollBy(0,30);fsAt('further');fsF.style.position='absolute';"
    "fsAt('absolute');fsF.style.position='fixed';scrollTo(0,0);fsAt('top');"
    "var fsD=document.createElement('div');fsD.innerHTML='<p style=margin:0>a <b>b</b> c</p>'.repeat(60);"
    "document.body.appendChild(fsD);var fsT=0;for(var fsK=1;fsK<=40;fsK++){scrollTo(0,fsK*10);"
    "fsT+=fsF.getBoundingClientRect().top+fsD.lastChild.getBoundingClientRect().height*0}"
    "fetch('/api/fixedscroll?v='+fsL.join('~')+'~'+fsT+'_'+scrollY)</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
