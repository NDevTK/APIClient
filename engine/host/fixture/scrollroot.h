/* The `scrollroot` document: CSSOM View §5's scrollingElement in a quirks mode page, whose body is the answer until it
   is potentially scrollable itself, and in the documents scripts make. Every answer is Chrome 159.0.8154.112's. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLROOT_H
#define ENGINE_HOST_FIXTURE_SCROLLROOT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLROOT[] =
    "<html><body><p>x</p>"
    "<script>"
    "addEventListener('load', function () {"
    "  var root = document.documentElement, body = document.body, out = [];"
    "  function name(d) { return d.scrollingElement ? d.scrollingElement.localName : 'null'; }"
    "  function under(a, b) { root.style.cssText = a; body.style.cssText = b; out.push(name(document)); }"
    "  under('', ''); under('', 'overflow:hidden'); under('overflow:hidden', 'overflow:hidden');"
    "  under('overflow:clip', 'overflow:hidden'); under('overflow:hidden', 'overflow:clip');"
    "  under('overflow:hidden', 'overflow:hidden;display:none'); under('', '');"
    "  body.remove(); out.push(name(document)); root.append(document.createElement('frameset'));"
    "  out.push(name(document)); root.lastChild.remove(); root.append(body);"
    "  out.push(name(document.implementation.createHTMLDocument('')));"
    "  out.push(name(new DOMParser().parseFromString('<p>', 'text/html')));"
    "  fetch('/api/scrollroot?v=' + out.join('.'));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
