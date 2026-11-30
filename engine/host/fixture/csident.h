/* The cookie-identity document: Cookie Store API §7.1's getAll over two stored cookies, whose values are two
   values of application state, so a branch over one decides nothing of the other. RFC 6265bis-22 §5.7 step 23
   names a stored cookie by (name, domain, host-only-flag, path). Chrome for Testing 155.0.8059.84, headless:
   a=csone&b=cstwo, two items.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSIDENT_H
#define ENGINE_HOST_FIXTURE_CSIDENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSIDENT[] =
    "<!doctype html><html><body>"
    "<script>"
    "document.cookie = 'csa=1'; document.cookie = 'csb=2';"
    "cookieStore.getAll().then(function (l) {"
    "  var v = {};"
    "  l.forEach(function (c) { v[c.name] = c.value; });"
    "  fetch('/api/csident?a=' + (v.csa === '1' ? 'csone' : 'csother') + '&b=' +"
    "        (v.csb === '2' ? 'cstwo' : 'csother'));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
