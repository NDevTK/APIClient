/* The framed paint document (`framepaint`): a same-origin child navigable that navigates after its embedder's last
   paint. The iframe loads /framepaint-a (a red document), which navigates itself to /framepaint-b (a blue one)
   once a rendering opportunity has painted it and its embedder; nothing in the embedder changes afterwards, so
   its last frame was painted while the child presented another document. Once /framepaint-b has painted, it asks
   the embedder to sample its own last frame (`paintedFramePixel`, which rasterizes it with the composite's
   surface source) inside the iframe and outside it, and the embedder fetches /api/framepaint with `c`, the
   pixel inside, and `o`, the one outside. HTML §15.4.1 "Embedded content" renders the child navigable's active
   document in the iframe, so `c` is the blue document's #0000ff and `o` the embedder's own ink. One of
   test_forced.c's exploring documents (its TF_DOCS table); the fixture's network serves the two children. It ends
   with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRAMEPAINT_H
#define ENGINE_HOST_FIXTURE_FRAMEPAINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMEPAINT[] =
    "<!doctype html><html><head><style>"
    "body { margin: 0 } iframe { display: block; border: 0; width: 100px; height: 60px }"
    "</style></head><body>"
    "<iframe src=\"/framepaint-a\"></iframe>"
    "<script>"
    "function fpSample() {"
    "  fetch('/api/framepaint?c=' + paintedFramePixel(50, 30) + '&o=' + paintedFramePixel(150, 30));"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The child's first document: painted once, then it navigates its own navigable. */
static const char FRAMEPAINT_A[] =
    "<!doctype html><html style=\"background: #ff0000\"><body><script>"
    "requestAnimationFrame(function () { setTimeout(function () { location.href = '/framepaint-b'; }, 0); });"
    "</script></body></html>";

/* The document it navigates to: once painted, it has the embedder sample the embedder's last frame. */
static const char FRAMEPAINT_B[] =
    "<!doctype html><html style=\"background: #0000ff\"><body><script>"
    "requestAnimationFrame(function () { setTimeout(function () { parent.fpSample(); }, 0); });"
    "</script></body></html>";

#endif
