/* The unknown-argument document: Web IDL conversions (§3.2) over members of a reply, whose value no run
   determines. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_IDLUNK_H
#define ENGINE_HOST_FIXTURE_IDLUNK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IDLUNK[] =
    "<!doctype html><html><body>"
    /* §3.2.25 over (BufferSource or JsonWebKey): the dictionary world reads twenty members before importKey
       answers, and a primitive is the union's TypeError. Later than the other statements, whose paths its forks
       would else be on. */
    "<script>"
    "setTimeout(function () {"
    "  fetch('/api/idlunk').then(function (r) { return r.json(); }).then(function (rec) {"
    "    return crypto.subtle.importKey('jwk', rec.jwk, {name: 'HMAC', hash: 'SHA-256'}, false, ['sign']);"
    "  }).then(function (k) { fetch('/api/iu-jwk?r=' + k.type); },"
    "          function (e) { fetch('/api/iu-jwk?r=' + e.name); });"
    "}, 1000);"
    "</script>"
    /* §3.2.21 over an Array the page wrote with an unknown element: each element keeps its source, and the
       member's own algorithm runs over the list. */
    "<script>"
    "fetch('/api/idlunk').then(function (r) { return r.json(); }).then(function (rec) {"
    "  new WebSocket('wss://x.test/iu-ws', [rec.proto]);"
    "  new Blob([rec.text]).text().then(function (t) { fetch('/api/iu-blob?t=' + t); });"
    "  fetch('/api/iu-post', {method: 'POST', body: new Blob([JSON.stringify({t: rec.text})],"
    "                                                        {type: 'application/json'})});"
    "  new MutationObserver(function (l) { fetch('/api/iu-mo?n=' + l[0].attributeName); })"
    "      .observe(document.body, {attributeFilter: [rec.attr]});"
    "  document.body.lang = 'x'; document.body.title = 'y';"
    "});"
    "</script>"
    /* §3.2.3 at DOM §2.2's returnValue setter: both truth values of an unknown string. */
    "<script>"
    "fetch('/api/idlunk').then(function (r) { return r.json(); }).then(function (rec) {"
    "  var e = new Event('x', {cancelable: true}); e.returnValue = rec.text;"
    "  fetch('/api/iu-ret?d=' + e.defaultPrevented);"
    "});"
    "</script>"
    /* ECMA-262 §7.4.6 IteratorComplete over an unknown `done`: the sequence ends, or holds the pair. */
    "<script>"
    "fetch('/api/idlunk').then(function (r) { return r.json(); }).then(function (rec) {"
    "  var n = 0, it = {next: function () { return {done: n++ ? true : rec.text, value: ['a', 'b']}; }};"
    "  it[Symbol.iterator] = function () { return it; };"
    "  fetch('/api/iu-done?n=' + new URLSearchParams(it).size);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
