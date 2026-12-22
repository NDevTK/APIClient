/* The Web IDL document: what a page observes of an interface's members and of a conversion over values it wrote
   itself. Each statement sends one string, and each string is Chrome 159.0.8154.112's. One of test_forced.c's
   exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_IDLCONV_H
#define ENGINE_HOST_FIXTURE_IDLCONV_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IDLCONV[] =
    "<!doctype html><html><body>"
    "<script>"
    "function icT(f) { try { f(); return 'ok'; } catch (e) { return e.name; } }"
    "function icS(u, v) { fetch(u + '?v=' + encodeURIComponent(v)); }"
    /* §3.2.19 Callback function types at a required position. */
    "icS('/api/ic-callback', [function () { requestAnimationFrame(undefined); },"
    "  function () { new MutationObserver(undefined); }, function () { new ResizeObserver(); },"
    "  function () { requestIdleCallback(undefined); }, function () { new IntersectionObserver(null); }"
    " ].map(icT).join());"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
