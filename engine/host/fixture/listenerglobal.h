/* The listener-global document: DOM §2.9 "Dispatching events"' inner invoke step 2.8, "If targetGlobal or
   listenerGlobal is a Window object whose associated Document is not fully active, then continue". A function
   minted in a child navigable's realm runs as a listener while its iframe is attached (`lg`), and is skipped
   once the iframe is removed (`lg2`), beside a listener of this realm that runs; a listener of this realm on a
   node of the removed child's Document is skipped by targetGlobal (`lg3`). One of test_forced.c's exploring
   documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LISTENERGLOBAL_H
#define ENGINE_HOST_FIXTURE_LISTENERGLOBAL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LISTENERGLOBAL[] =
    "<!doctype html><html>"
    "<body>"
    "<script>var log = [];"
    "var I = document.createElement('iframe'); document.body.appendChild(I);"
    "var W = I.contentWindow;"
    "var mk = W.Function('h', 'return function (e) { h.push(e.type); };');"
    "var n = W.document.createElement('div');"
    "document.body.addEventListener('lg', mk(log));"
    "document.body.dispatchEvent(new Event('lg'));"
    "document.body.removeChild(I);"
    "document.body.addEventListener('lg2', mk(log));"
    "document.body.addEventListener('lg2', function () { log.push('main'); });"
    "document.body.dispatchEvent(new Event('lg2'));"
    "n.addEventListener('lg3', function () { log.push('lg3'); });"
    "n.dispatchEvent(new Event('lg3'));"
    "fetch('/api/lglobal?v=' + log.join('.'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
