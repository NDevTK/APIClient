/* The Location hash-setter document: HTML §7.2.4's hash setter given a value the page read out of a reply, and
   given a literal. A setter's write makes the fragment the page's: a read after it answers the written value,
   derived where the value is unknown and concrete where it is a literal, so `location.hash === '#n'` after
   `location.hash = 'n'` has one arm. Chrome for Testing 155.0.8059.84, headless, with the reply {"hash":"x y"}:
   h=x%20y, then lit. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOCHASHSET_H
#define ENGINE_HOST_FIXTURE_LOCHASHSET_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LOCHASHSET[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/lochashrec')).json();"
    "  location.hash = u.hash;"
    "  fetch('/api/lochashset?h=' + location.hash.slice(1));"
    "  location.hash = 'n';"
    "  fetch(location.hash === '#n' ? '/api/lochashlit' : '/api/lochashother');"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
