/* THE STRING-DOMAIN DOCUMENT: a router's ECMAScript §22.2.6.16 RegExp.prototype.test and §22.2.6.2
   RegExp.prototype.exec gates over the fragment and the query, each true arm sending a request that carries the
   value it tested. The fragment's gates are one `else if` chain, so each later arm also stands on every earlier
   pattern rejecting the value: an anchored class with a quantifier, an alternation, a capture group the arm reads,
   an unanchored literal, and a test over a derivation of the read. The query is gated by an anchored bounded
   class and, as the control, a String.prototype.startsWith prefix. One of test_forced.c's exploring documents
   (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_STRDOM_H
#define ENGINE_HOST_FIXTURE_STRDOM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_STRDOM[] =
    "<!doctype html><html><body>"
    "<script>"
    "var sdH = location.hash, sdQ = location.search, sdM;"
    "if (/^#\\/user\\/[0-9]+$/.test(sdH)) fetch('/api/sd-user?h=' + encodeURIComponent(sdH));"
    "else if (/^#(inbox|settings)$/.test(sdH)) fetch('/api/sd-alt?h=' + encodeURIComponent(sdH));"
    "else if ((sdM = /^#\\/item\\/(\\w+)$/.exec(sdH))) fetch('/api/sd-item?i=' + encodeURIComponent(sdM[1]));"
    "else if (/admin/.test(sdH)) fetch('/api/sd-admin?h=' + encodeURIComponent(sdH));"
    "else if (/^[0-9]{3,}$/.test(sdH.slice(1))) fetch('/api/sd-slice?h=' + encodeURIComponent(sdH));"
    "else fetch('/api/sd-none');"
    "if (/^\\?id=[a-f0-9]{8}$/.test(sdQ)) fetch('/api/sd-id?q=' + encodeURIComponent(sdQ));"
    "if (sdQ.startsWith('?q=')) fetch('/api/sd-q?q=' + encodeURIComponent(sdQ));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
