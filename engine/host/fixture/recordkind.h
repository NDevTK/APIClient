/* What a record is (solver/endpoint.h's ENDPOINT_KINDS): a fact of who asked for the address and of the reply's bytes,
   and never of how the address looks. */
#ifndef ENGINE_HOST_FIXTURE_RECORDKIND_H
#define ENGINE_HOST_FIXTURE_RECORDKIND_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_RECORDKIND[] =
    "<!doctype html><html><head><link rel=preload as=image href='/rk/both.png'></head><body>\n"
    "<img src='/rk/api'><iframe name=rkF src='/rk/frame'></iframe>\n"
    "<form id=rkG target=rkF action='/rk/search'><input name=q value=a></form>\n"
    "<form id=rkP target=rkF action='/rk/login' method=post><input name=u value=b></form>\n"
    "<script>function rkTake(v) { fetch('/rk/took/' + v.n); } var rkIn = { go: function (v) { } };\n"
    "function rkReady(v) { fetch('/rk/ready/' + v); }</script>\n"
    "<script src='/rk/rows?of=7&cb=rkTake'></script><script src='/rk/more?cb=rkIn.go'></script>\n"
    "<script src='/rk/lib?onload=rkReady'></script><script src='/rk/plain?v=rkMissing'></script>\n"
    "<script>\n"
    "fetch('/rk/data.js?v=1');\n"
    "['pixel', 'style', 'code'].forEach(function (k) { fetch('/rk/' + k); });\n"
    "fetch('/rk/both.png');\n"
    "function rkWhole(u) { return fetch(u + '?rkw=1'); }\n"
    "function rkPart(u) { return fetch('/rk/user/' + u + '?rkp=1'); }\n"
    "fetch('/rk/two'); document.body.appendChild(document.createElement('iframe')).contentWindow.fetch('/rk/two');\n"
    "history.pushState(null, '', '/rk/route/7'); history.replaceState(1, '');\n"
    "document.getElementById('rkG').requestSubmit();\n"
    "setTimeout(function () { document.getElementById('rkP').requestSubmit(); }, 0);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
