/* What a Location member's URL is parsed against, and how it is pushed (HTML §7.2.4). The page's base URL is its
   address and the srcdoc frame's is `/locent/`. The frame navigates the page's `lea` by its Location, `leb` through a
   function of the page, and `led` by the page's `window.open`: the entry settings object is the frame's, so each goes
   under `/locent/`; and `lec` through a listener of the page that its event calls, which is an entry of its own. Before
   the page is loaded a fragment navigation replaces, or pushes where the person had just acted, and after it pushes.
   `/locenc/` is a windows-1252 Document: a query is encoded in it by `href` and by a link, and as UTF-8 by
   `search`. Chrome 159.0.8154.112 agrees with every value.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOCENTRY_H
#define ENGINE_HOST_FIXTURE_LOCENTRY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The Document every address under /locenc/ answers. */
static const char LOCENC_CHILD[] =
    "<!doctype html><meta charset=windows-1252><body><iframe name=lef></iframe><a id=lel href='/l'></a><script>"
    "if (!location.search) { lel.href = '/l?\\u00df'; fetch('/api/locenc?link=' + lel.href.slice(-4));"
    "  frames.lef.location.href = '/ifrunk/enc.html?q=\\u00df\\u4e2d'; location.search = 'h=\\u00df'; }"
    "</script>";

static const char HTML_LOCENTRY[] =
    "<!doctype html><html><body>"
    "<script>var les = 'before';"
    "navigation.addEventListener('navigate', function (e) {"
    "  if (e.hashChange) fetch('/api/loctype-' + les + '?t=' + e.navigationType); });"
    "location.hash = 'one';"
    "function leGo(u) { frames.leb.location.href = u; }"
    "addEventListener('legone', function () { frames.lec.location.href = 'ifrunk/c.html'; });"
    "addEventListener('load', function () { setTimeout(function () { les = 'after'; location.hash = 'two'; }, 0); });"
    "</script>"
    "<iframe name=lea></iframe><iframe name=leb></iframe><iframe name=lec></iframe><iframe name=led></iframe>"
    "<iframe src='/locenc/'></iframe>"
    "<iframe srcdoc=\"<base href='/locent/'><script>parent.frames.lea.location.href = 'ifrunk/a.html';"
    "parent.leGo('ifrunk/b.html'); parent.dispatchEvent(new parent.Event('legone'));"
    "parent.open('ifrunk/d.html', 'led');</script>\"></iframe>"
    TF_CANVAS_INK
    "</body></html>";

#endif
