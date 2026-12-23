/* The frame viewport document (`frameviewport`): HTML §15.3.2 The page sizes a child navigable's viewport to its
   container's content box, and to zero where the container is not being rendered. Five same-origin srcdoc frames
   report their `innerWidth` and `innerHeight` through the embedder once a rendering opportunity has painted them:
   400 by 300 (`a`); 200 by 100 inside a border and padding (`b`); `display: none`, which reports at once (`c`); no
   author size, CSS 2.1 §10.3.2's 300 by 150 (`d`); and 50% by 20vh of the modelled 1280 by 720 display, 633 by 144
   (`e`). Chrome 159.0.8154.112 reads the same five sizes for the same styles (1280 by 720, with a scroll bar). Once `a`
   has reported, the embedder widens it to 500px, and `a`'s `resize` reports the new width (CSSOM View §13.1).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRAMEVIEWPORT_H
#define ENGINE_HOST_FIXTURE_FRAMEVIEWPORT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMEVIEWPORT[] =
    "<!doctype html><html><head><style>"
    "body { margin: 0 } iframe { display: block }"
    "</style></head><body>"
    "<script>"
    "function fvKid(w, k) {"
    "  function fvReport() {"
    "    fetch('/api/fv-' + k + '?w=' + w.innerWidth + '&h=' + w.innerHeight);"
    "    if (k == 'a') document.getElementById('fva').style.width = '500px';"
    "  }"
    "  if (k == 'c') w.setTimeout(fvReport, 0);"
    "  else w.requestAnimationFrame(function () { w.setTimeout(fvReport, 0); });"
    "  if (k == 'a') w.addEventListener('resize', function fvResized() {"
    "    fetch('/api/fv-a-resized?w=' + w.innerWidth + '&h=' + w.innerHeight);"
    "  });"
    "}"
    "</script>"
    "<iframe id=fva style=\"width: 400px; height: 300px; border: 0\""
    " srcdoc=\"<script>parent.fvKid(window, 'a')</script>\"></iframe>"
    "<iframe id=fvb style=\"width: 200px; height: 100px; border: 5px solid; padding: 7px\""
    " srcdoc=\"<script>parent.fvKid(window, 'b')</script>\"></iframe>"
    "<iframe id=fvc style=\"display: none\" srcdoc=\"<script>parent.fvKid(window, 'c')</script>\"></iframe>"
    "<iframe id=fvd srcdoc=\"<script>parent.fvKid(window, 'd')</script>\"></iframe>"
    "<iframe id=fve style=\"width: 50%; height: 20vh; border: 0\""
    " srcdoc=\"<script>parent.fvKid(window, 'e')</script>\"></iframe>"
    TF_CANVAS_INK
    "</body></html>";

#endif
