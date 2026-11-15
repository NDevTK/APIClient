/* The css-escape-unknown document: CSSOM §8.1 The CSS.escape() Method over unknown external input. The DOMString
   conversion places a URL fragment's unknown unconverted, so escape()'s serialization is derived over it, and a
   gate on the result forks (ce-escape); CSS Conditional 3 §7.5 supports() over the same unknown answers a
   derived boolean at either overload, so a gate on each forks (cs-supports-value, cs-supports-text).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSSESCUNK_H
#define ENGINE_HOST_FIXTURE_CSSESCUNK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSSESCUNK[] =
    "<!doctype html><html><body>"
    "<script>"
    "var ceE = CSS.escape(location.hash.slice(1));"
    "if (ceE === 'a\\\\#b') fetch('/api/ce-escape/hit'); else fetch('/api/ce-escape/miss');"
    "if (CSS.supports('display', location.hash.slice(1))) fetch('/api/cs-supports-value/hit');"
    "else fetch('/api/cs-supports-value/miss');"
    "if (CSS.supports(location.hash.slice(1))) fetch('/api/cs-supports-text/hit');"
    "else fetch('/api/cs-supports-text/miss');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
