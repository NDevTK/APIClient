/* CSP §2.4.1's source file, line number and column number of a violation that running script causes: the innermost
   script's, a builtin's caller's, and for code made from a string its position without an address. The values are Chrome
   159.0.8154.112's on the same page. */
#ifndef ENGINE_HOST_FIXTURE_CSPWHERE_H
#define ENGINE_HOST_FIXTURE_CSPWHERE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSPWHERE[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv=\"Content-Security-Policy\" content=\"connect-src https://x.test/api/; script-src-attr 'none'\">\n"
    "</head><body data-done=\"/api/cwh-done\">\n"
    "<script src=\"/chunk/cspwhere.js?q#f\"></script>\n"
    "<script src=\"data:text/javascript,fetch('/cw/data').catch(function(){})\"></script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
