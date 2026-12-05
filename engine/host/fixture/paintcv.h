/* The paint document (`paintcv`): SVG 2 §13.2's <paint> read back through getComputedStyle's `fill` and `stroke`
   against Chrome 155's own strings (paint5-chrome/paint-chrome155.txt in the lane scratchpad, measured with
   paint5-chrome/paintcs.cjs). The body's `color` is #123456 for the currentcolor rows. A relative URL made absolute
   is the named residual at fill's computed value and has no row. The document fetches /api/paintcv with `n`, the
   values compared, and `bad`, the indices whose value differs, as `i:value`, or `none`. One of test_forced.c's
   exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_PAINTCV_H
#define ENGINE_HOST_FIXTURE_PAINTCV_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PAINTCV[] =
    "<!doctype html><html><head><style>div{display:none}</style></head><body style=\"color:#123456\">"
    "<div data-fill=\"rgb(255, 0, 0)\" data-stroke=\"rgb(255, 0, 0)\" style=\"fill:red;stroke:red\"></div>"
    "<div data-fill=\"rgba(0, 0, 255, 0.533)\" data-stroke=\"rgba(0, 0, 255, 0.5)\" style=\"fill:#00f8;stroke:rgb(0 0 255 / 50%)\"></div>"
    "<div data-fill=\"rgb(18, 52, 86)\" data-stroke=\"rgb(18, 52, 86)\" style=\"fill:currentcolor;stroke:currentColor\"></div>"
    "<div data-fill=\"none\" data-stroke=\"none\" style=\"fill:none;stroke:none\"></div>"
    "<div data-fill='url(\"#g\")' data-stroke='url(\"#g\") rgb(255, 0, 0)' style=\"fill:url(#g);stroke:url(#g) red\"></div>"
    "<div data-fill='url(\"#g\") none' data-stroke='url(\"#g\") rgb(18, 52, 86)' style=\"fill:url(#g) none;stroke:url(#g) currentcolor\"></div>"
    "<div data-fill=\"context-fill\" data-stroke=\"context-stroke\" style=\"fill:context-fill;stroke:context-stroke\"></div>"
    "<div data-fill=\"rgba(0, 0, 0, 0)\" data-stroke=\"rgb(64, 191, 64)\" style=\"fill:transparent;stroke:hsl(120 50% 50%)\"></div>"
    "<div data-fill=\"color(display-p3 1 0 0)\" data-stroke=\"oklch(0.5 0.1 200)\" style=\"fill:color(display-p3 1 0 0);stroke:oklch(0.5 0.1 200)\"></div>"
    "<div data-fill=\"color(srgb 0.5 0 0.5)\" data-stroke=\"lab(50 20 30 / 0.5)\" style=\"fill:color-mix(in srgb, red, blue);stroke:lab(50 20 30 / .5)\"></div>"
    "<div data-fill=\"rgb(0, 0, 0)\" data-stroke=\"none\"></div>"
    "<script>"
    "var bad = [], n = 0, ds = document.querySelectorAll('div');"
    "for (var i = 0; i < ds.length; i++) {"
    "  var cs = getComputedStyle(ds[i]), f = cs.fill, s = cs.stroke;"
    "  n += 2;"
    "  if (f !== ds[i].getAttribute('data-fill')) bad.push(i + 'f:' + f.replace(/ /g, '_'));"
    "  if (s !== ds[i].getAttribute('data-stroke')) bad.push(i + 's:' + s.replace(/ /g, '_'));"
    "}"
    "fetch('/api/paintcv?n=' + n + '&bad=' + encodeURIComponent(bad.length ? bad.join('~') : 'none'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
