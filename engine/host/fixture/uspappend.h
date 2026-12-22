/* The query append document: a known URLSearchParams given an unknown half, on a URL's searchParams or sent as a body,
   serializes to an unknown. With an example for every half its bytes are the examples' serialization, and with none it
   has no bytes. A list built with no init is concrete, and its serialization is the page's own bytes.
   Witness fetches carry constants, except the iteration counts, which are concrete in each world.
   `uspa-lit` is the literal address the address class of `uspa-ex` is read beside.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_USPAPPEND_H
#define ENGINE_HOST_FIXTURE_USPAPPEND_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_USPAPPEND[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var uspE = new URLSearchParams();"
    "uspE.append('k', 'v');"
    "fetch('/api/uspe?' + uspE.toString());"
    "</script>"
    "<script>"
    "var uspU = new URL('/api/uspa-url', location.origin);"
    "var uspUn = 0;"
    "for (var uspT of new URLSearchParams(location.search)) {"
    "  uspU.searchParams.append(uspT[0], uspT[1]);"
    "  uspUn++;"
    "  break;"
    "}"
    "fetch(uspU);"
    "fetch('/api/uspa-done?n=' + uspUn);"
    "var uspV = new URL('/api/uspa-ex', location.origin);"
    "uspV.searchParams.append('lang', navigator.language);"
    "fetch(uspV);"
    "var uspH = new URL('/api/uspa-hash', location.origin);"
    "uspH.searchParams.append('q', location.hash);"
    "fetch(uspH);"
    "var uspW = new URLSearchParams();"
    "uspW.append('h', location.hash);"
    "fetch('/api/uspa-body', { method: 'POST', body: uspW });"
    "fetch('/api/uspa-lit');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
