/* The SVG image painting document: an SVG file drawn by an `img`, a background, a mask and a list marker (core/svg/svg_image.h).
   `marks` is pixels of the page's own last frame (`paintedFramePixel`) as Chrome 159.0.8154.112 paints this page's bytes: scaling
   with and without a viewBox, object-fit, a background's lone and repeated tiles, and a style sheet, a gradient, a symbol and the
   root's own background and opacity inside the image. Four bits of each component, 0f0 the page's canvas.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SVGIMAGEPAINT_H
#define ENGINE_HOST_FIXTURE_SVGIMAGEPAINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SVGIMAGEPAINT[] =
    "<!doctype html><html><head><style>"
    "html{background:#0f0}body{margin:0;font:20px/20px Arial}.r{position:absolute;width:200px;height:44px;overflow:clip}img{dis"
    "play:block}.m{width:40px;height:40px}:root{--a:url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='20"
    "' height='10'%3E%3Crect width='10' height='10' fill='red'/%3E%3Crect x='10' width='10' height='10' fill='blue'/%3E%3C/svg%"
    "3E\");--b:url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 10'%3E%3Crect width='10' height"
    "='10' fill='red'/%3E%3Crect x='10' width='10' height='10' fill='blue'/%3E%3C/svg%3E\");--k:url(\"data:image/svg+xml,%3Csvg x"
    "mlns='http://www.w3.org/2000/svg' width='40' height='40' viewBox='0 0 4 4'%3E%3Cstyle%3E.a{fill:blue}i,rect{width:1px}%3C/"
    "style%3E%3Csymbol id='s' viewBox='0 0 2 2'%3E%3Crect width='2' height='2' style='width:2px'/%3E%3C/symbol%3E%3ClinearGradi"
    "ent id='g'%3E%3Cstop stop-color='red'/%3E%3Cstop offset='1' stop-color='red'/%3E%3C/linearGradient%3E%3Crect class='a' hei"
    "ght='1'/%3E%3Crect x='1' height='1' fill='url(%23g)'/%3E%3Cuse href='%23s' x='2' width='1' height='1' fill='red'/%3E%3Cg t"
    "ransform='translate(0 2)' fill='blue'%3E%3Cpath d='M0 0h2v2h-1z'/%3E%3C/g%3E%3C/svg%3E\")}li{margin-left:60px}"
    "</style></head><body>"
    "<div class=r style=\"left:0px;top:0px\"><u></u></div><div class=r style=\"left:200px;top:0px\"><u></u></div><div class=r style"
    "=\"left:400px;top:0px\"><div class=m style=\"background:var(--a) center no-repeat\"></div></div><div class=r style=\"left:600px"
    ";top:0px\"><div class=m style=\"background:var(--a)\"></div></div><div class=r style=\"left:800px;top:0px\"><div class=m style="
    "\"background:var(--a) 0 0/100% 100%\"></div></div><div class=r style=\"left:1000px;top:0px\"><div class=m style=\"background:va"
    "r(--b)\"></div></div><div class=r style=\"left:0px;top:48px\"><div class=m style=\"background:var(--b) 0 0/20px\"></div></div><"
    "div class=r style=\"left:200px;top:48px\"><div class=m style=\"background:var(--b) center/contain no-repeat\"></div></div><div"
    " class=r style=\"left:400px;top:48px\"><div class=m style=\"background:var(--b) center/40px 40px no-repeat\"></div></div><div "
    "class=r style=\"left:600px;top:48px\"><div class=m style=\"background:var(--k)\"></div></div><div class=r style=\"left:800px;to"
    "p:48px\"><u></u></div><div class=r style=\"left:1000px;top:48px\"><div class=m style=\"background:blue;mask:var(--a) no-repeat"
    "\"></div></div><div class=r style=\"left:0px;top:96px\"><li style=\"list-style-image:var(--a)\">x</div><div class=r style=\"left"
    ":200px;top:96px\"><li style=\"list-style-image:var(--b)\">x</div>"
    "<script>"
    "var P=[[[5,20],[13,20],[27,20]],[[201,1],[208,12],[232,28]],[[413,20],[427,20],[405,20],[420,5]],[[605,5],[615,5],[625,35]"
    ",[635,35]],[[810,35],[830,5]],[[1010,5],[1030,25]],[[5,53],[15,53],[25,83],[35,83]],[[210,53],[210,68],[230,68]],[[410,53]"
    ",[410,68],[430,68]],[[605,53],[615,53],[625,53],[635,53],[605,73],[615,83],[605,83]],[[810,58],[830,78]],[[1005,53],[1015,"
    "53],[1030,53]],[[25,106],[38,106]],[[220,110],[250,110],[254,110]]],Q=[\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org"
    "/2000/svg' width='20' height='10'%3E%3Crect width='10' height='10' fill='red'/%3E%3Crect x='10' width='10' height='10' fil"
    "l='blue'/%3E%3C/svg%3E\", \"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 10'%3E%3Crect width"
    "='10' height='10' fill='red'/%3E%3Crect x='10' width='10' height='10' fill='blue'/%3E%3C/svg%3E\", \"data:image/svg+xml,%3Cs"
    "vg xmlns='http://www.w3.org/2000/svg' width='40' height='40' opacity='.2' style='background:blue'%3E%3Crect width='20' hei"
    "ght='20' fill='red'/%3E%3C/svg%3E\"],i,j,k,G=[],Y=['object-fit:none','object-fit:cover;border-radius:20px',''];for(i=0;i<3;"
    "i++){k=new Image();k.src=Q[i];k.style.cssText='width:40px;height:40px;'+Y[i];G.push(k)}onload=function(){k=document.getEle"
    "mentsByTagName('u');for(i=0;i<3;i++)k[i].appendChild(G[i]);requestAnimationFrame(function(){setTimeout(function(){var o=[]"
    ",r;for(i=0;i<P.length;i++){r=[];for(j=0;j<P[i].length;j++){k=paintedFramePixel(P[i][j][0],P[i][j][1]);r.push(k[0]+k[2]+k[4"
    "])}o.push(r.join(' '))}fetch('/api/sgp/marks?v='+encodeURIComponent(o.join('|')))},0)})}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
