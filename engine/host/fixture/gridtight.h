/* Track lists whose functions and line names stand against each other with no space, as minifiers write them (css-syntax-3 §5.5.8
   "Consume a component value"). Chrome 159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDTIGHT_H
#define ENGINE_HOST_FIXTURE_GRIDTIGHT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDTIGHT[] =
    "<!doctype html><html><head><style>:root{--a\\/b:minmax(0,3fr)minmax(0,2fr)}.g{display:grid;width:300px;gap:0}</style><"
    "/head><body>"
    "<script>"
    "['minmax(0,3fr)minmax(0,2fr)','var(--a\\\\/b)','repeat(2,minmax(0,1fr))60px','[a]100px[b c]1fr[d]','[a][b]1fr','fit-co"
    "ntent(50px)calc(20px + 10px)1fr','repeat(2,[x]10px[y]20px)'].forEach(function(v,i){var e=document.createElement('div')"
    ";e.className='g';e.style.gridTemplateColumns=v;document.body.appendChild(e);var k=getComputedStyle(e);fetch('/api/gti/"
    "'+i+'?v='+encodeURIComponent(e.style.gridTemplateColumns+'|'+k.gridTemplateColumns))});['minmax(0,3fr)minmax(0,2fr)/50"
    "px 50px','\"a b\"minmax(10px,20px)\"c d\"30px/40px[z]'].forEach(function(v,i){var e=document.createElement('div');e.cl"
    "assName='g';e.style.gridTemplate=v;document.body.appendChild(e);var k=getComputedStyle(e);fetch('/api/gti/t'+i+'?v='+e"
    "ncodeURIComponent(k.gridTemplateRows+'|'+k.gridTemplateColumns+'|'+k.gridTemplateAreas))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
