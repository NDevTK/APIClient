/* The injected script document: HTML §4.12.1.1 Processing model over a script element whose `src` is set before it is
   inserted. Its force async stays true, so it takes the as-soon-as-possible destination, and the `src` read back says
   the attribute was there before the insertion.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INJECTEDSCRIPT_H
#define ENGINE_HOST_FIXTURE_INJECTEDSCRIPT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INJECTEDSCRIPT[] =
    "<!doctype html><html>"
    "<body>"
    "<script id=injhost>"
    "(function(){ var s = document.createElement('script');"
    " s.setAttribute('id', 'injel');"
    " s.src = '/chunk/injsrc.js';"
    " fetch('/api/injmade?d=' + (s.getAttribute('src') === '/chunk/injsrc.js' ? 'ok' : 'wrong'));"
    " document.body.appendChild(s); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
