/* HTML §4.6.8.20 Link type "preload"'s two events over what the server answered, every value Chrome
   159.0.8154.112's: a 404 is `error` for a script and `load` for a fetch, and an image is `load` where it decodes,
   whatever its status. A branch on an unknown then sets `as`, so each arm's one address is judged by its own
   destination. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PRELOADED_H
#define ENGINE_HOST_FIXTURE_PRELOADED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PRELOADED[] =
    "<!doctype html><html><head><script>"
    "function plAsk(k, as, u) { var l = document.createElement('link'); l.rel = 'preload'; l.as = as; l.href = u;"
    "  l.onload = l.onerror = function (e) { fetch('/api/preloaded-' + k + '?e=' + e.type); };"
    "  document.head.appendChild(l); }"
    "plAsk('script', 'script', '/pl/missing.js'); plAsk('style', 'style', '/pl/missing.css');"
    "plAsk('fetch', 'fetch', '/pl/missing.json');"
    "plAsk('image', 'image', '/pl/missing.png'); plAsk('text', 'image', '/pl/text.png');"
    "plAsk('fork', location.hash === '#s' ? 'script' : 'fetch', '/pl/fork');"
    "</script></head><body>"
    TF_CANVAS_INK
    "</body></html>";

#endif
