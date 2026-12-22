/* The key export document: Web Cryptography §29.4.5 Export Key for AES-GCM, by generateKey() and exportKey() in three
   formats. Each record's value is a constant of the algorithm, and no record holds key material.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CRYPTOEXPORT_H
#define ENGINE_HOST_FIXTURE_CRYPTOEXPORT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CRYPTOEXPORT[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "(async function(){ var _xk;"
    " try { _xk = await crypto.subtle.generateKey({name:'AES-GCM',length:256}, true, ['encrypt','decrypt']); }"
    " catch (_e) { fetch('/api/xkreach?d=no&n=' + _e.name); return; }"
    " fetch('/api/xkreach?d=ok');"
    " try { var _r = await crypto.subtle.exportKey('raw', _xk);"
    "       fetch('/api/xkraw?d=' + (_r.byteLength === 32 ? 'ok' : 'wrong')); }"
    " catch (_e) { fetch('/api/xkraw?d=' + _e.name); }"
    " try { var _j = await crypto.subtle.exportKey('jwk', _xk);"
    "       fetch('/api/xkjwk?kty=' + _j.kty + '&alg=' + _j.alg + '&ext=' + _j.ext"
    "             + '&ops=' + _j.key_ops.join('.')); }"
    " catch (_e) { fetch('/api/xkjwk?kty=' + _e.name); }"
    " try { await crypto.subtle.exportKey('spki', _xk); fetch('/api/xkspki?d=resolved'); }"
    " catch (_e) { fetch('/api/xkspki?d=' + _e.name); }"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
