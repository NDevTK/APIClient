/* The unknown-open document: a reply member whose example a branch contradicts is HTML §7.2.2.1's window open
   steps' url, so step 3 has no bytes to parse and the call goes on to create the new navigable, asking §6.4.1's
   sticky activation on the way. The observed run takes the `observed` arm; the forced arm opens and goes on to its
   `forced` request.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UNKOPEN_H
#define ENGINE_HOST_FIXTURE_UNKOPEN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UNKOPEN[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/unkopenrec')).json();"
    "  if (u.o !== '/a') { window.open(u.o); fetch('/api/uaopenforced'); }"
    "  else fetch('/api/uaopenobserved');"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
