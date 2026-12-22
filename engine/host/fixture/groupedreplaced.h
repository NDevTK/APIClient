/* The replaced boxes of a painting group document: an svg on the line of an inline-block that is its own layer, by its opacity
   or by its position (CSS 2.1 Appendix E §E.2 step 8). It is painted once, inside that layer: a black one under half opacity
   and a half-transparent one are both the middle grey they are in Chrome 159.0.8154.112, within a rounding of each other.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GROUPEDREPLACED_H
#define ENGINE_HOST_FIXTURE_GROUPEDREPLACED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GROUPEDREPLACED[] =
    "<!doctype html><html><style>body{margin:0;font:16px/20px Arial}p{margin:0;height:40px}span{display:inline-block}"
    "svg{width:40px;height:20px;vertical-align:top}</style><body>"
    "<p><span style='opacity:.5'><svg><rect width=40 height=20 /></svg></span></p>"
    "<p><span style='position:relative'><svg><rect width=40 height=20 fill-opacity=.5 /></svg></span></p>"
    "<p><span style='position:relative;z-index:1'><b><svg><rect width=40 height=20 fill-opacity=.5 /></svg></b></span></p>"
    "<p style='opacity:.5'><svg><rect width=40 height=20 /></svg></p>"
    "<script>requestAnimationFrame(function(){setTimeout(function(){fetch('/api/groupedreplaced?v='+[10,50,90,130].map(function(y){"
    "var v=parseInt(paintedFramePixel(20,y).slice(2,4),16);return v>124&&v<130?'grey':v}).join('_'))},0)})</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
