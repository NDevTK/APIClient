/* THE REGEXP-GATE DOCUMENT: three ECMAScript §22.2.6.16 RegExp.prototype.test gates over the decoded fragment —
   an anchored class with a length bound, an anchored prefix, and an unanchored literal — each guarding a request
   that carries the fragment. Each true arm runs in a world where the test answered true, so its request's record
   states that test; a String.prototype.startsWith gate over the same value is the control whose record states
   its predicate. A global regexp tested twice under the first test's true arm asks a second question, since its
   match starts where the first ended. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REGEXFACET_H
#define ENGINE_HOST_FIXTURE_REGEXFACET_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REGEXFACET[] =
    "<!doctype html><html><body>"
    "<script>"
    "var rxU = decodeURIComponent(location.hash.slice(1));"
    "if (/^[0-9]{3,}$/.test(rxU)) fetch('/api/rx-digits?u=' + rxU); else fetch('/api/rx-nondigits');"
    "if (/^user-/.test(rxU)) fetch('/api/rx-prefix?u=' + rxU);"
    "if (/admin/.test(rxU)) fetch('/api/rx-contains?u=' + rxU);"
    "if (rxU.startsWith('user-')) fetch('/api/rx-startswith?u=' + rxU);"
    /* A global regexp tested twice: the second test starts where the first match ended (§22.2.7.2 step 2's
       lastIndex), so it is its own question and both of its arms run under the first's true arm. */
    "var rxG = /tok/g;"
    "if (rxG.test(rxU)) { if (rxG.test(rxU)) fetch('/api/rx-global-again'); else fetch('/api/rx-global-once'); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
