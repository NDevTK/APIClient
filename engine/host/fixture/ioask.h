/* The Intersection Observer unknown-option document (`ioask`): §3.2.10 "Run the Update Intersection Observations
 * Steps" step 2.2.2 (the throttle, "time - lastUpdateTime < delay") and step 2.2.13 (the first threshold greater
 * than intersectionRatio) over an option the attacker chooses. Observer A's `delay` is the fragment as a Number,
 * over a fully visible target; observer B's single `threshold` is `window.name` as a Number, over a target its
 * root clips to half (ratio 0.5) until the second frame's rAF scrolls the root so the ratio is 1. On the third
 * frame the page reports how many entries each observer saw: A ran (one entry) where delay does not exceed the
 * frames' moments and was skipped (none) where it does; B crossed (two entries) where the threshold is above 0.5,
 * since the ratio's move to 1 changes the threshold index, and held (one entry) where it is not. A constructor
 * RangeError (a threshold outside [0, 1]) reports `other`. One of test_forced.c's exploring documents (its
 * TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_IOASK_H
#define ENGINE_HOST_FIXTURE_IOASK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IOASK[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>ioask</title>"
    "<style>"
    "body { margin: 0; }"
    ".r { width: 100px; height: 100px; overflow: hidden; }"
    ".t { width: 50px; height: 100px; }"
    "</style></head><body>"
    "<div class=\"r\" id=\"ra\"><div class=\"t\" id=\"a\"></div></div>"
    "<div class=\"r\" id=\"rb\"><div style=\"height:50px\"></div><div class=\"t\" id=\"b\"></div></div>"
    "<script>"
    "var ioA = 0, ioB = 0, ra = document.getElementById('ra'), rb = document.getElementById('rb');"
    "new IntersectionObserver(function (es) { ioA += es.length; }, { root: ra, delay: +location.hash.slice(1) })"
    "  .observe(document.getElementById('a'));"
    "try {"
    "  new IntersectionObserver(function (es) { ioB += es.length; }, { root: rb, threshold: +window.name })"
    "    .observe(document.getElementById('b'));"
    "} catch (e) { ioB = -1; }"
    "requestAnimationFrame(function () {"
    "  requestAnimationFrame(function () {"
    "    rb.scrollTop = 50;"
    "    requestAnimationFrame(function () {"
    "      fetch(ioA === 1 ? '/api/ioask-delay-ran' : ioA === 0 ? '/api/ioask-delay-skipped'"
    "                      : '/api/ioask-delay-other');"
    "      fetch(ioB === 2 ? '/api/ioask-threshold-crossed' : ioB === 1 ? '/api/ioask-threshold-held'"
    "                      : '/api/ioask-threshold-other');"
    "    });"
    "  });"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
