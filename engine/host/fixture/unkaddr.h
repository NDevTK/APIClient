/* The unknown-address document: a reply member whose example a branch contradicts reaches HTML §7.2.5's
   pushState and replaceState and HTML §7.2.4's pathname and search setters holding no example, alone or
   concatenated after a page literal, so each arrival asks the member's string domain for the address's bytes
   (core/dom/document.h's document_address_propose). The
   observed run takes every `observed` arm; each forced arm runs its sink and goes on to its `forced` request.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UNKADDR_H
#define ENGINE_HOST_FIXTURE_UNKADDR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UNKADDR[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/unkaddrrec')).json();"
    "  if (u.p !== '/a') { history.pushState(null, '', u.p); fetch('/api/uapushforced'); }"
    "  else fetch('/api/uapushobserved');"
    "  if (u.r !== '/a') { history.replaceState(null, '', u.r); fetch('/api/uareplaceforced'); }"
    "  else fetch('/api/uareplaceobserved');"
    "  if (u.s !== '?a') { location.search = u.s; fetch('/api/uasearchforced'); }"
    "  else fetch('/api/uasearchobserved');"
    "  if (u.n !== '/a') { location.pathname = u.n; fetch('/api/uapathforced'); }"
    "  else fetch('/api/uapathobserved');"
    "  if (u.c !== '/a') { history.pushState(null, '', '/p/' + u.c); fetch('/api/uapushcatforced'); }"
    "  else fetch('/api/uapushcatobserved');"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
