/* The Location hash-bailout document: HTML §7.2.4's hash setter step 8 returns without navigating when the
   fragment it computed equals this's url's, and the value assigned here is read out of a reply, so whether it
   navigates is a question over the reply. The `navigate` event, which HTML §7.4.2.3.3 Fragment navigations fires
   synchronously inside the setter, tells the two arms apart without reading the fragment or depending on
   whether the load has completed. Chrome for Testing 155.0.8059.84, headless, at https://x.test/: lhbmoved with
   the reply {"hash":"h"}, lhbbail with {"hash":""}.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOCHASHBAIL_H
#define ENGINE_HOST_FIXTURE_LOCHASHBAIL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LOCHASHBAIL[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/lhbrec')).json();"
    "  var moved = false;"
    "  navigation.addEventListener('navigate', function () { moved = true; });"
    "  location.hash = u.hash;"
    "  fetch(moved ? '/api/lhbmoved' : '/api/lhbbail');"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
