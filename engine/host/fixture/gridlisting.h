/* css-grid-1 §7.2.6 "Resolved Value of a Track Listing": getComputedStyle's `grid-template-columns` and
 * `grid-template-rows` as the laid out grid's tracks. Each row is a statement of the page's, read in Chrome 159.0.8154.112:
 * implicit and collapsed tracks, line names, a grid without tracks, one under `display: none` or without `display: grid`
 * (the computed list), and one as wide as the viewport, whose sizes keep the viewport's fact. */
#ifndef ENGINE_HOST_FIXTURE_GRIDLISTING_H
#define ENGINE_HOST_FIXTURE_GRIDLISTING_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDLISTING[] =
    "<!doctype html><html><head><style>body{margin:0}.g{display:grid;gap:0;width:300px}.g div{height:10px}</style></head><b"
    "ody><div id=a class=g style=\"grid-template-columns:repeat(auto-fit,50px);grid-auto-rows:20px\"><div></div><div></div>"
    "<div style=\"grid-column:1/3\"></div></div><div id=b class=g style=\"grid-template-columns:[a]100px[b];grid-template-r"
    "ows:10px\"><div style=\"grid-column:3\"></div><div style=\"grid-row:3\"></div></div><div id=c class=g><div></div></div"
    "><div id=d class=g></div><div style=\"display:none\"><div id=e class=g style=\"grid-template-columns:1fr 2fr;margin-le"
    "ft:5%\"></div></div><div id=f style=\"grid-template-columns:1fr minmax(0,2em)\"></div><div id=h class=g style=\"width:"
    "auto;grid-template-columns:repeat(2,1fr)\"><div></div></div><div id=i class=g style=\"display:inline-grid;width:auto;g"
    "rid-template-columns:repeat(3,auto)\"><div style=\"width:33px\"></div></div><div id=j class=g style=\"grid-template-ar"
    "eas:'x y y';grid-template-columns:40px\"><div style=\"grid-area:y\"></div></div><div id=k class=g style=\"grid-templat"
    "e-columns:repeat(auto-fill,100px)[z];height:55px\"><div></div></div><div id=l class=g style=\"grid-template-columns:no"
    "ne;grid-template-rows:subgrid\"></div><div id=m class=g style=\"grid-template-columns:[p q] 10px [p] 20px [q p]\"></di"
    "v><div id=n class=g style=\"width:100%;border-spacing:1vw 2px;transform-origin:50% 0\"></div><div id=o style=\"grid-te"
    "mplate-columns:repeat(2,[a]calc(1em + 2px))fit-content(10%)[b];grid-auto-rows:minmax(1em,2em)5px\"></div>"
    "<script>"
    "'abcdefhijklm'.split('').forEach(function(n){var k=getComputedStyle(document.getElementById(n));fetch('/api/gls/'+n+'?"
    "v='+encodeURIComponent(k.gridTemplateColumns+'|'+k.gridTemplateRows))});var k=getComputedStyle(document.getElementById"
    "('h'));fetch('/api/gls/n?v='+encodeURIComponent(k.gridTemplateColumns.split(' ').length+'|'+getComputedStyle(document."
    "getElementById('e')).marginLeft+'|'+getComputedStyle(document.getElementById('e')).width));k=getComputedStyle(document"
    ".getElementById('o'));fetch('/api/gls/o?v='+encodeURIComponent(k.gridTemplateColumns+'|'+k.gridAutoRows));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
