/* THE DECODE-CHARGE DOCUMENT: Fetch §5.3 "Body mixin"'s text() over a body of 1,000,000 bytes, which runs
   Encoding §6's UTF-8 decode, so the decode's bytes are charged and counted as decode work (`twDecodeBytes`).
   The answer is the decoded text's length, reported once the promise has settled. Under one quantum of decode
   work, so the row reads the charge and not where the decode rests.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DECODECHARGE_H
#define ENGINE_HOST_FIXTURE_DECODECHARGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DECODECHARGE[] =
    "<!doctype html><html><body>"
    "<script>"
    "new Response('d'.repeat(1000000)).text().then(function (t) { fetch('/api/dec-charge?n=' + t.length); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
