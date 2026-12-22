/* One presence, asked two ways: whether the global object holds a name is asked as a property (`globalThis.opA ?`) and
   as an identifier (ECMA-262 6.2.5.5 GetValue step 2 throws where nothing binds it), in both orders. A path that
   decided one has decided the other, so no world sees the property present and the identifier unbound. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_ONEPRESENCE_H
#define ENGINE_HOST_FIXTURE_ONEPRESENCE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ONEPRESENCE[] =
    "<!doctype html><html><body><script>"
    "var opa, opb;"
    "try { opa = globalThis.opFirst ? (opFirst, 'here') : 'none'; } catch (e) { opa = 'threw'; }"
    "fetch('/api/onepresence/first?v=' + opa);"
    "</script><script>"
    "try { opSecond; opb = 'bound'; } catch (e) { opb = 'unbound'; }"
    "opb += globalThis.opSecond ? '-truthy' : '-falsy';"
    "fetch('/api/onepresence/second?v=' + opb);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
