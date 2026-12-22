/* The unknown-key document: crypto.subtle.importKey over a member of a reply (Web IDL §3.2.25 Union types). It is its
   own document because the dictionary arm asks the presence of twenty members, each a fork. One of test_forced.c's
   exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before including
   it. */
#ifndef ENGINE_HOST_FIXTURE_IDLJWK_H
#define ENGINE_HOST_FIXTURE_IDLJWK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IDLJWK[] =
    "<!doctype html><html><body>"
    /* The dictionary world reads its members before importKey answers, and a primitive is the union's TypeError. */
    "<script>"
    "fetch('/api/idlunk').then(function (r) { return r.json(); }).then(function (rec) {"
    "  return crypto.subtle.importKey('jwk', rec.jwk, {name: 'HMAC', hash: 'SHA-256'}, false, ['sign']);"
    "}).then(function (k) { fetch('/api/iu-jwk?r=' + k.type); },"
    "        function (e) { fetch('/api/iu-jwk?r=' + e.name); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
