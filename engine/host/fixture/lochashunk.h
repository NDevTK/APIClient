/* The Location hash-unknown document: HTML §7.2.4's hash setter given values computed from the attacker's
   fragment, so both operands of step 8's equality can be unknown. `location.hash = location.hash` computes the
   fragment already there and bails out; a member parsed out of the fragment computes another and navigates.
   The `navigate` event, which HTML §7.4.2.3.3 Fragment navigations fires synchronously inside the setter, tells
   the arms apart. Chrome for Testing 155.0.8059.84, headless, at https://x.test/#{"h":"x"}: luhsame, then
   luhchange.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOCHASHUNK_H
#define ENGINE_HOST_FIXTURE_LOCHASHUNK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LOCHASHUNK[] =
    "<!doctype html><html><body>"
    "<script>"
    "var moved = false;"
    "navigation.addEventListener('navigate', function () { moved = true; });"
    "location.hash = location.hash;"
    "fetch(moved ? '/api/luhmove' : '/api/luhsame');"
    "moved = false;"
    "location.hash = JSON.parse(decodeURIComponent(location.hash.slice(1))).h;"
    "fetch(moved ? '/api/luhchange' : '/api/luhkeep');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
