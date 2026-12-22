/* The `thinring` document: the focus ring (css-ui-4 §3.3's `outline-style: auto`) of a link with no width, which Chrome
   159.0.8154.112 does not draw, and of one a pixel wide, whose ring is narrower than its own curves. One of
   test_forced.c's exploring documents (its TF_DOCS table). Its pixels are the painted frame's, so it is drawn without
   TF_CANVAS_INK. */
#ifndef ENGINE_HOST_FIXTURE_THINRING_H
#define ENGINE_HOST_FIXTURE_THINRING_H

static const char HTML_THINRING[] =
    "<!doctype html><html><head><style>body{margin:0}a{position:absolute;top:20px;height:19px}</style></head><body>"
    "<a id=trNone href='#n' style='left:20px;width:0'></a><a id=trThin href='#t' style='left:60px;width:1px'></a>"
    "<script>"
    "function trAfter(f) { requestAnimationFrame(function () { setTimeout(f, 0); }); }"
    "trNone.focus();"
    "trAfter(function () { var none = (paintedFramePixel(19, 28) === '00ff00' ? 'canvas' : 'ring') + '.' +"
    "    (paintedFramePixel(21, 28) === '00ff00' ? 'canvas' : 'ring'); trThin.focus();"
    "  trAfter(function () { fetch('/api/thinring?none=' + none + '&thin=' +"
    "    (paintedFramePixel(59, 28) === '00ff00' ? 'canvas' : 'ring') + '.' +"
    "    (paintedFramePixel(61, 28) === '00ff00' ? 'canvas' : 'ring')); }); });"
    "</script>"
    "</body></html>";

#endif
