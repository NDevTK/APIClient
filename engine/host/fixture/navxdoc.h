/* The cross-document navigate event document: HTML §7.4.2.2 fires a navigate event, with isSameDocument false,
   for a navigation of this document's own navigable to another document of a fetch scheme, before it fetches
   anything; a listener that cancels it keeps the document. Three navigations, each canceled: `location.href`,
   a script `click()` on a link, and `requestSubmit()` on a GET form. Chrome for Testing 155.0.8059.84, headless:
   sourceElement null, the link, and the form; userInitiated false for all three; destination.sameDocument false
   and cancelable true; and the page stays where it was. One of test_forced.c's exploring documents (its TF_DOCS
   table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_NAVXDOC_H
#define ENGINE_HOST_FIXTURE_NAVXDOC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NAVXDOC[] =
    "<!doctype html><html><body>"
    "<a id='nxdLink' href='/nxd/link'>link</a>"
    "<form id='nxdForm' action='/nxd/form' method='get'><input name='q' value='1'></form>"
    "<script>"
    "var nxdPath = location.pathname;"
    "navigation.addEventListener('navigate', function (e) {"
    "  var p = new URL(e.destination.url).pathname, s = e.sourceElement;"
    "  fetch('/api/nxd-' + p.slice(5) + '?src=' + (s ? s.id : 'null') + '&ui=' + e.userInitiated +"
    "        '&sd=' + e.destination.sameDocument + '&c=' + e.cancelable);"
    "  e.preventDefault();"
    "});"
    "location.href = '/nxd/loc';"
    "document.getElementById('nxdLink').click();"
    "document.getElementById('nxdForm').requestSubmit();"
    "setTimeout(function () { fetch('/api/nxd-done?same=' + (location.pathname === nxdPath)); }, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
