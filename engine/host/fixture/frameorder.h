/* The framed-script-order document: an `<iframe srcdoc>` whose Document runs its markup's scripts where the parser
   stands (HTML §13.2.6.4.8 'The "text" insertion mode'), so its first script sees neither the element nor the
   nested `<iframe>` written after it, and its last script sees both. Each script fetches what it saw. The root
   document runs a script too: a root with none starts no flow to adopt the frame's navigation.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRAMEORDER_H
#define ENGINE_HOST_FIXTURE_FRAMEORDER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMEORDER[] =
    "<!doctype html><html><body>"
    "<iframe srcdoc=\""
    "<script>function foEarly() {"
    "  fetch('/api/fo-early-later-' + !!document.getElementById('foLater'));"
    "  fetch('/api/fo-early-fr-' + document.getElementsByTagName('iframe').length);"
    "} foEarly();</script>"
    "<div id=foLater></div><iframe></iframe>"
    "<script>fetch('/api/fo-late-later-' + !!document.getElementById('foLater'));"
    "fetch('/api/fo-late-fr-' + document.getElementsByTagName('iframe').length);</script>"
    "\"></iframe>"
    "<script>fetch('/api/fo-root');</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
