/* The repost document: a page waits for a cross-site frame's own document, posts to it, takes a branch, posts again in each world and goes on
   working. A member the pager sold and rebuilt re-executes both posts, and its peer has them already.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REPOST_H
#define ENGINE_HOST_FIXTURE_REPOST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REPOST[] =
    "<!doctype html><html><body>"
    "<iframe id='rpFrame' src='https://other.test/repost'></iframe>"
    "<script>"
    "var rpFrame = document.getElementById('rpFrame'), rpTurn = 0, rpArm;"
    "function rpWork() {"
    "  for (var i = 0, s = 0; i < 20000; i++) s += i;"
    "  if (rpTurn++ < 20) setTimeout(rpWork, 0);"
    "  else fetch('/api/rp-done?arm=' + rpArm);"
    "}"
    "(function rpWait() {"
    "  if (rpFrame.contentDocument !== null) { setTimeout(rpWait, 50); return; }"
    "  rpFrame.contentWindow.postMessage('rp-before', '*');"
    "  rpArm = location.hash.length > 1 ? 'long' : 'short';"
    "  rpFrame.contentWindow.postMessage('rp-after-' + rpArm, '*');"
    "  rpWork();"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
