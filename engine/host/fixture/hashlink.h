/* The hash-link document: a person's click on `<a href='#user/42'>` follows the hyperlink (HTML §4.6.5), and
   HTML §7.4.2.2's navigate step 16 sends a destination that differs from the active entry's URL only in its
   fragment to §7.4.2.3.3 Fragment navigations, which fires the `navigate` event synchronously and queues
   `hashchange`. The event's sourceElement is the link and its userInitiated is true (§7.2.6.10.4 inner steps
   16 and 21, over the click's user navigation involvement). Chrome for Testing 155.0.8059.84, headless, a
   puppeteer click on the link at https://x.test/p: /api/hl/click, then
   /api/hl/nav?same=true&type=push&src=hlLink&ui=true, then /api/hl/hash?h=%23user%2F42.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_HASHLINK_H
#define ENGINE_HOST_FIXTURE_HASHLINK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HASHLINK[] =
    "<!doctype html><html><body>"
    "<a id='hlLink' href='#user/42'>user</a>"
    "<script>"
    "var hlLink = document.getElementById('hlLink');"
    "hlLink.addEventListener('click', function hlClick() { fetch('/api/hl/click'); });"
    "navigation.addEventListener('navigate', function hlNav(e) {"
    "  fetch('/api/hl/nav?same=' + e.hashChange + '&type=' + e.navigationType +"
    "        '&src=' + (e.sourceElement ? e.sourceElement.id : 'null') + '&ui=' + e.userInitiated);"
    "});"
    "addEventListener('hashchange', function hlHash() {"
    "  fetch('/api/hl/hash?h=' + encodeURIComponent(location.hash));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
