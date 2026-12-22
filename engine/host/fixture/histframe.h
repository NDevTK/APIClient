/* The joint session history of a page and its frame (HTML §7.4.1), every value Chrome 159.0.8154.112's. The page and
   the frame push in turn, so each sees four steps while its own Navigation lists its own entries. Then a branch on an
   unknown: one arm goes back two steps from the page and the other three from the frame, and each traversal updates
   the page before the frame. A push from the frame afterwards clears what was ahead for both.
   In `histsandbox` the frame is sandboxed, with `allow-top-navigation` in one arm: a traversal of the frame's own entry
   is allowed in both, and one that would move the page is applied only there (§7.4.6.1 step 3).
   Two of test_forced.c's exploring documents (its TF_DOCS table); each ends with TF_CANVAS_INK, which test_forced.c
   defines before including them, and the frames load IFRUNK_CHILD (fixture/ifrunk.h). */
#ifndef ENGINE_HOST_FIXTURE_HISTFRAME_H
#define ENGINE_HOST_FIXTURE_HISTFRAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HISTFRAME[] =
    "<!doctype html><html><body><iframe src='/ifrunk/h.html?h'></iframe><script>"
    "addEventListener('load', function () { var F = frames[0], b = history.length - 1, o = '';"
    "  function n() { return (history.length - b) + '.' + (F.history.length - b); }"
    "  function s() { return history.state + '.' + F.history.state + '.' + F.location.search.slice(1); }"
    "  history.pushState('a', '', '?t1'); F.history.pushState('b', '', '?k1'); history.pushState('c', '', '?t2');"
    "  fetch('/api/hf-pushed?n=' + n() + '&s=' + s() + '&e=' + navigation.entries().length + '.' +"
    "        F.navigation.entries().length + '.' + F.navigation.currentEntry.index);"
    "  addEventListener('popstate', function () { o += 't'; });"
    "  F.addEventListener('popstate', function () { o += 'f'; setTimeout(function () {"
    "    fetch('/api/hf-back?s=' + s() + '.' + o); F.history.pushState('d', '', '?k9');"
    "    fetch('/api/hf-after?n=' + n() + '.' + s()); }, 0); });"
    "  if (navigator.language === 'de') F.history.go(-3); else history.go(-2);"
    "});</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_HISTSANDBOX[] =
    "<!doctype html><html><body><script>"
    "var hs = navigator.language === 'de' ? 'top' : 'none', hf = document.createElement('iframe');"
    "hf.setAttribute('sandbox', 'allow-scripts allow-same-origin' + (hs === 'top' ? ' allow-top-navigation' : ''));"
    "hf.src = '/ifrunk/h.html?h'; document.body.appendChild(hf);"
    "addEventListener('load', function () { var F = frames[0];"
    "  function s() { return history.state + '.' + F.history.state; }"
    "  F.addEventListener('popstate', function () { var one = s();"
    "    function z() { fetch('/api/hs-' + hs + '?s=' + one + '.' + s()); }"
    "    if (hs === 'top') addEventListener('popstate', z); else setTimeout(z, 50);"
    "    F.history.back(); });"
    "  history.pushState('a', ''); F.history.pushState('b', ''); F.history.back();"
    "});</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
