/* Media queries in frames whose viewport has no width, no height or neither: a hidden one, and one `width: 0`,
   `height: 0` or both. `r` lists each frame's answers in Q's order, every value Chrome 159.0.8154.112's.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ZEROVIEW_H
#define ENGINE_HOST_FIXTURE_ZEROVIEW_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ZEROVIEW[] =
    "<!doctype html><html><body><style>iframe{border:0}</style>"
    "<iframe style='width:0;height:0'></iframe><iframe style='display:none'></iframe>"
    "<iframe style='width:0;height:50px'></iframe><iframe style='width:50px;height:0'></iframe><script>"
    "var zvQ = ['(width:0)', '(max-width:0px)', '(orientation:portrait)', '(aspect-ratio:1/1)', '(aspect-ratio:0/0)',"
    "  '(aspect-ratio:0/1)', '(min-aspect-ratio:1/1)', '(aspect-ratio > 1/1)', '(aspect-ratio)', '(width)', '(height)'];"
    "function zvRun() { fetch('/api/zv?r=' + [0, 1, 2, 3].map(function (i) {"
    "  return zvQ.map(function (q) { return +frames[i].matchMedia(q).matches; }).join(''); }).join('.')); }"
    /* After an update the rendering, which gives each frame its size. */
    "addEventListener('load', function () { requestAnimationFrame(function () { setTimeout(zvRun, 0); }); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
