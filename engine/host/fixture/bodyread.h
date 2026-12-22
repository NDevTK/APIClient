/* Request bodies a page composes out of an unknown: a JSON text JSON.stringify wrote and one a concatenation did, a form
   text around an encodeURIComponent, a plain text, and a JSON type over a text that is none. One of test_forced.c's
   exploring documents. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_BODYREAD_H
#define ENGINE_HOST_FIXTURE_BODYREAD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BODYREAD[] =
    "<!doctype html><html><body><script>"
    "function post(at, type, body) { fetch(at, { method: 'POST', headers: type ? { 'Content-Type': type } : {}, body: body }); }"
    "var q = new URLSearchParams(location.search).get('role');"
    "if (q !== null) {"
    "  post('/api/br/json', 'application/json', JSON.stringify({ role: q, page: 1, deep: { tags: ['a\\n', q], on: true, none: null } }));"
    "  post('/api/br/cat', '', '{\"id\": \"u-' + q + '\", \"n\": 2}');"
    "  post('/api/br/form', 'application/x-www-form-urlencoded', 'a=b+c%21&who=' + encodeURIComponent(q));"
    "  post('/api/br/text', '', 'hi ' + q);"
    "}"
    "post('/api/br/width', '', JSON.stringify({ w: screen.width }));"
    "post('/api/br/broken', 'application/json', '{\"a\":');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
