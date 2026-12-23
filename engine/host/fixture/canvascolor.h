/* THE CANVAS'S COLOUR: what a window shows beside a frame (core/paint/document_paint.h's document_paint_canvas_color).
   CSS 2.1 §14.2 takes it from `body` where the root's own background is transparent, over the canvas surface that
   css-color-adjust-1 §2.4 gives a root of a dark colour scheme (rgb(18, 18, 18)), and the background's image is no part
   of it. The first frame has a translucent colour beneath a gradient, the second no background at all.
   The root states its transparent background inline, over TF_CANVAS_INK's rule for it, which a frame may be painted
   before or after.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CANVASCOLOR_H
#define ENGINE_HOST_FIXTURE_CANVASCOLOR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CANVASCOLOR[] =
    "<!doctype html><html style='color-scheme: dark; background: transparent'><body"
    " style='background: linear-gradient(red, red) rgba(0, 0, 255, .4)'>"
    "<script>"
    "function painted(next) { requestAnimationFrame(function () { setTimeout(next, 0); }); }"
    "painted(function () {"
    "  var over = paintedFrameCanvas();"
    "  document.body.style.background = 'none';"
    "  painted(function () { fetch('/api/canvascolor?over=' + over + '&bare=' + paintedFrameCanvas()); });"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
