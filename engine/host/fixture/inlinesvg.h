/* An `svg` element in a page as it is painted: its text once, in SVG's own paint and not as a block container's lines too, where the
 * element is positioned, a block, a flex item or on a line; and its content trimmed to its content edge's curve (css-backgrounds-3
 * §4.3 "Corner Clipping") where its `overflow` clips. Pixels of the page's last frame, Chrome 159.0.8154.112's.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_INLINESVG_H
#define ENGINE_HOST_FIXTURE_INLINESVG_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INLINESVG[] =
    "<!doctype html><html><head><style>html{background:#0f0}body{margin:0;font:20px/20px \"DejaVu Sans Mono\";color:#f00}sv"
    "g{position:absolute;width:100px;height:60px}rect{fill:#00f}text{fill:#fff;font-size:40px}</style></head><body><svg sty"
    "le=\"left:0;top:0;display:block\"><rect width=\"100%\" height=\"100%\"/><text x=\"20\" y=\"40\">&#9608;</text></svg><d"
    "iv style=\"position:absolute;left:120px;top:0\"><svg style=\"position:static;display:block\"><rect width=\"100%\" heig"
    "ht=\"100%\"/><text x=\"20\" y=\"40\">&#9608;</text></svg></div><div style=\"position:absolute;left:240px;top:0;display"
    ":flex\"><svg style=\"position:static\"><rect width=\"100%\" height=\"100%\"/><g><text x=\"20\" y=\"40\">&#9608;<tspan "
    "fill=\"#0ff\">&#9608;</tspan></text></g></svg></div><div style=\"position:absolute;left:360px;top:0;white-space:nowrap"
    "\"><svg style=\"position:static\"><rect width=\"100%\" height=\"100%\"/><text x=\"20\" y=\"40\">&#9608;</text></svg></"
    "div><svg style=\"left:0;top:80px;border-radius:24px\"><rect width=\"100%\" height=\"100%\"/></svg><svg style=\"left:12"
    "0px;top:80px;border-radius:24px;overflow:visible\"><rect width=\"100%\" height=\"100%\"/></svg><svg style=\"left:240px"
    ";top:80px;border:10px solid #fff;border-radius:30px 0\"><rect width=\"100%\" height=\"100%\"/></svg><svg style=\"left:"
    "380px;top:80px;border-radius:24px\"><rect x=\"-10\" y=\"-10\" width=\"200\" height=\"200\"/></svg><div style=\"positio"
    "n:absolute;left:0;top:180px\"><svg style=\"position:static;display:block\"><text x=\"20\" y=\"40\" display=\"none\">&#"
    "9608;</text><title>&#9608;</title><desc>&#9608;</desc></svg></div>"
    "<script>"
    "var N=function(f){requestAnimationFrame(function(){setTimeout(f,0)})},P={once:[[30,25],[10,50],[25,5]],block:[[150,25]"
    ",[130,50],[125,5]],flex:[[270,25],[292,25],[250,50]],line:[[390,25],[370,50]],round:[[2,82],[97,137],[50,110]],visible"
    ":[[122,82],[217,137]],border:[[252,92],[300,120],[357,157]],over:[[382,82],[477,137],[430,110]],none:[[30,205],[5,185]"
    "]};onload=function(){N(function(){for(var k in P)fetch('/api/isvg/'+k+'?v='+encodeURIComponent(P[k].map(function(p){re"
    "turn paintedFramePixel(p[0],p[1])}).join(' ')))})};"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
