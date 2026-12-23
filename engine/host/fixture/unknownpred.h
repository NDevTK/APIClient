/* The unknown-predicates document: the built-ins that ask a yes-or-no question of a value, over unknowns whose
   examples decide it (the fixture display's innerWidth, 1280 CSS px, and the address's path, `/p`) and over one whose
   type does (the fragment, a String). The page's own run is answered as Chrome is; a check a library throws at
   (`uuid`) passes in it, and the world on its other arm throws.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UNKNOWNPRED_H
#define ENGINE_HOST_FIXTURE_UNKNOWNPRED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UNKNOWNPRED[] =
    "<!doctype html><html><body>"
    "<script>"
    "fetch('/api/up/number?i=' + Number.isInteger(innerWidth) + '&s=' + Number.isSafeInteger(innerWidth) +"
    "  '&f=' + Number.isFinite(innerWidth) + '&n=' + Number.isNaN(innerWidth));"
    "fetch('/api/up/type?i=' + Number.isInteger(location.hash) + '&v=' + ArrayBuffer.isView(innerWidth) +"
    "  '&a=' + Array.isArray(location.hash));"
    "fetch('/api/up/same?w=' + Object.is(innerWidth, 1280) + '&z=' + Object.is(innerWidth, 0) +"
    "  '&o=' + Object.is(innerWidth, innerWidth));"
    "fetch('/api/up/escape?p=' + encodeURIComponent(RegExp.escape(location.pathname)));"
    "try { if (!Number.isInteger(innerWidth)) throw new RangeError('invalid field value');"
    "  fetch('/api/up/uuid?ok=1'); } catch (e) { fetch('/api/up/uuid?ok=' + e.name); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
