/* The replaced float band document (`floatreplaced`): CSS 2.2 §9.5's block-level replaced elements, which must
   not overlap a preceding float, here `<canvas>` elements beside a 100x50 float in a 400px block. A 50px canvas
   fits beside the float, one with both horizontal margins `auto` is centred in the band, a 350px canvas does not
   fit and goes below the float, and so does one whose `max-width: 100%` resolves against the 400px containing
   block rather than the band. Below a 350x20 float that goes under the first, a canvas whose height reaches it
   fits beside both or goes below both, and one that ends above it stays beside the first. The last block's height is
   its two canvases' automatic heights and their margins, which collapse between them. One of test_forced.c's
   exploring documents (its TF_DOCS table). Each row reports a box's border box and its offset in the viewport,
   WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value expected, none of which reads a font metric. It ends
   with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLOATREPLACED_H
#define ENGINE_HOST_FIXTURE_FLOATREPLACED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLOATREPLACED[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>floatreplaced</title><style>"
    "body { margin: 0; }"
    ".case { width: 400px; height: 100px; display: flow-root; }"
    ".fl { float: left; width: 100px; height: 50px; }"
    ".fl2 { float: left; width: 350px; height: 20px; }"
    "canvas { display: block; }"
    "</style></head><body>"
    "<div class=\"case\"><div class=\"fl\"></div><canvas id=\"d\" width=\"50\" height=\"20\"></canvas></div>"
    "<div class=\"case\"><div class=\"fl\"></div><canvas id=\"x\" width=\"50\" height=\"20\" style=\"margin: 0 auto\"></canvas></div>"
    "<div class=\"case\"><div class=\"fl\"></div><canvas id=\"v\" width=\"350\" height=\"20\"></canvas></div>"
    "<div class=\"case\"><div class=\"fl\"></div><canvas id=\"w\" width=\"350\" height=\"20\" style=\"max-width: 100%\"></canvas></div>"
    "<div class=\"case\"><div class=\"fl\"></div><div class=\"fl2\"></div><canvas id=\"p\" width=\"50\" height=\"60\"></canvas></div>"
    "<div class=\"case\"><div class=\"fl\"></div><div class=\"fl2\"></div><canvas id=\"q\" width=\"50\" height=\"40\"></canvas></div>"
    "<div class=\"case\"><div class=\"fl\"></div><div class=\"fl2\"></div><canvas id=\"r\" width=\"100\" height=\"60\"></canvas></div>"
    "<div id=\"s\" style=\"display:flow-root;width:400px\"><canvas id=\"t\" width=\"50\" height=\"20\" "
    "style=\"margin:10px 0\"></canvas><canvas id=\"u\" width=\"50\" height=\"20\" style=\"width:80px;padding:5px;"
    "margin:15px 0\"></canvas></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "fetch('/api/floatreplaced?d='+R('d')+'&x='+R('x')+'&v='+R('v')+'&w='+R('w')+'&p='+R('p')+'&q='+R('q')+'&r='+R('r')"
    "+'&s='+R('s')+'&t='+R('t')+'&u='+R('u'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
