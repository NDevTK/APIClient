/* The Intersection Observer threshold document (`iothreshold`): §3.2.10's isIntersecting as Chrome reports it,
 * gated on step 2.2.13's threshold index. Three 100px squares on a 1280x720 viewport, one observer each with
 * the implicit root: `a` is edge-adjacent to the viewport's bottom under the smallest positive float32
 * threshold, `b` shows 20px of 100 under threshold 0.5, and `c` is edge-adjacent under threshold 0. Each reports
 * its first entry as T|F (isIntersecting) and the ratio in thousandths. Chrome for Testing 155.0.8059.84 gives
 * a=F0, b=F200 and c=T0. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
 * TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_IOTHRESHOLD_H
#define ENGINE_HOST_FIXTURE_IOTHRESHOLD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IOTHRESHOLD[] =
    "<!doctype html><html><body style=\"margin:0;height:5000px\">"
    "<div id=\"a\" style=\"position:absolute;top:720px;left:0;width:100px;height:100px\"></div>"
    "<div id=\"b\" style=\"position:absolute;top:700px;left:200px;width:100px;height:100px\"></div>"
    "<div id=\"c\" style=\"position:absolute;top:720px;left:400px;width:100px;height:100px\"></div>"
    "<script>"
    "var O = {}, P = 3;"
    "function cb(es, io) {"
    "  var e = es[0];"
    "  O[e.target.id] = (e.isIntersecting ? 'T' : 'F') + Math.round(e.intersectionRatio * 1000);"
    "  io.disconnect();"
    "  if (--P === 0) fetch('/api/iothreshold?a=' + O.a + '&b=' + O.b + '&c=' + O.c);"
    "}"
    "new IntersectionObserver(cb, { threshold: [1.1754943508222875e-38] }).observe(document.getElementById('a'));"
    "new IntersectionObserver(cb, { threshold: [0.5] }).observe(document.getElementById('b'));"
    "new IntersectionObserver(cb, { threshold: [0] }).observe(document.getElementById('c'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
