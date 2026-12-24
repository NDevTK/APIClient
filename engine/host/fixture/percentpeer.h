/* The percentage peers document (`percentpeer`): flex items whose own item is a percentage of their height, after a sibling that
   has to be looked into first (css-flexbox-1 §9.8 "Definite and Indefinite Sizes", core/layout/percentage_height.h). The heights are
   Chrome 159.0.8154.112's. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERCENTPEER_H
#define ENGINE_HOST_FIXTURE_PERCENTPEER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PERCENTPEER[] =
    "<!doctype html><html><head><style>body{margin:0}.f{display:flex}.c{flex-direction:column}</style></head><body>"
    "<div class=f><div class=f id=a><div><p style=\"margin:0;height:30px\">a</p></div><div id=b style=\"height:50%;width:9px\"></div></div><div style=\"height:80px\"></div></div>"
    "<div class=\"f c\"><div class=f id=c><div><p style=\"margin:0;height:30px\">a</p></div><div id=d style=\"height:50%;width:9px\"></div></div></div>"
    "<div class=f style=\"height:60px\"><div class=\"f c\" id=e><div><p style=\"margin:0;height:20px\">a</p></div><div class=f><div><div style=\"height:7px\"></div></div><div id=g style=\"height:100%;width:5px\"></div></div></div></div>"
    "<script>onload=()=>{const h=(i)=>document.getElementById(i).offsetHeight;const s='abcdeg'.split('').map(i=>i+'='+h(i)).join('&');fetch('/api/percentpeer?'+s)}</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
