/* The session-history-value document: HTML §7.4.1.1's entry URL holds the address value a page computed. The page
   pushes a route read out of a reply, goes back and forward again (§7.4.6.1's activate history entry installs
   the entry's URL), and then branches on location.pathname, which forks over the reply's value as it does
   without the round trip. Chrome for Testing 155.0.8059.84, headless, with the route `/a`: `same`.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SHVALUE_H
#define ENGINE_HOST_FIXTURE_SHVALUE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SHVALUE[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/shvalrec')).json();"
    "  history.pushState(null, '', u.route);"
    "  history.back();"
    "  await new Promise(function (r) { addEventListener('popstate', r, {once: true}); });"
    "  history.forward();"
    "  await new Promise(function (r) { addEventListener('popstate', r, {once: true}); });"
    "  fetch(location.pathname === '/a' ? '/api/shvalsame' : '/api/shvalother');"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
