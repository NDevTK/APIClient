/* The cookie-identity document: which stored cookie values are sources. A value the page's own script stored through a
   non-HTTP API is its act and reads as itself; a value an HTTP API stored (RFC 6265bis-22 §5.7 Storage Model) is the
   observed world's application state, one source however the page reads it, named by the cookie's step 23 identity
   (name, domain, host-only-flag, path), so an app gate over it forks. The document's response stores csh=3. Chrome for
   Testing 155.0.8059.84, headless: /api/csident?a=csone&b=cstwo&h=cshthree and /api/csdoc?d=docthree.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSIDENT_H
#define ENGINE_HOST_FIXTURE_CSIDENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define TF_CSIDENT_COOKIE "csh=3; Path=/"
static const char HTML_CSIDENT[] =
    "<!doctype html><html><body>"
    "<script>"
    "document.cookie = 'csa=1'; document.cookie = 'csb=2';"
    "cookieStore.getAll().then(function (l) {"
    "  var v = {};"
    "  l.forEach(function (c) { v[c.name] = c.value; });"
    "  fetch('/api/csident?a=' + (v.csa === '1' ? 'csone' : 'csother') + '&b=' +"
    "        (v.csb === '2' ? 'cstwo' : 'csother') + '&h=' + (v.csh === '3' ? 'cshthree' : 'cshother'));"
    "});"
    "fetch('/api/csdoc?d=' + (document.cookie.split('csh=')[1].split(';')[0] === '3' ? 'docthree' : 'docother'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
