/* What a request is worth (docs/spec/tool-output.md): a new endpoint, a new parameter or header name on one, and nothing
   for one more value of a segment of an identifier's form, for an asset, or for a script whose text or address is known. */
#ifndef ENGINE_HOST_FIXTURE_GROUPPAY_H
#define ENGINE_HOST_FIXTURE_GROUPPAY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GROUPPAY[] =
    "<!doctype html><html><head></head><body><img src='/gpay/a.png'><img src='/gpay/b.png'><script src='/gpay/s.js'></script><script src='/gpay/s.js?v=2'></script><script src='/gpay/same.js'></script><script>\n"
    "['1', '22', '149e9513-01fa-4fb0-aad4-566afd725d1b', '0123456789abcdef'].forEach(function (k) { fetch('/gpay/' + k + '/of'); });\n"
    "fetch('/gpay/3/of?gpq=1'); fetch('/gpay/4/of?gpq=2');\n"
    "fetch('/gpay/5/of', { headers: { 'x-gpay': '1' } }); fetch('/gpay/6/of', { headers: { 'x-gpay': '2' } });\n"
    "fetch('/gpay/word/of');\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
