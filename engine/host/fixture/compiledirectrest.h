/* THE COMPILE-DIRECT-REST DOCUMENT: two direct evals inside functions, one plain (OP_eval) and one over a spread
   argument list (OP_apply_eval), of a program of 100,000 increments of a variable the eval declares. Its tokens
   are many work quanta at the script tokenizer's rate, so each eval's parse rests, and its frame resumes inside the
   eval opcode past the dispatch that counted it. The answer is each eval's final count, reported once both ran.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COMPILEDIRECTREST_H
#define ENGINE_HOST_FIXTURE_COMPILEDIRECTREST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COMPILEDIRECTREST[] =
    "<!doctype html><html><body>"
    "<script>"
    "var cdSrc = 'var cdK = 0;' + 'cdK++;'.repeat(100000) + 'cdK';"
    "function cdPlain(src) { return eval(src); }"
    "function cdSpread(src) { return eval(...[src]); }"
    "fetch('/api/cmp-direct?n=' + cdPlain(cdSrc) + '-' + cdSpread(cdSrc));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
