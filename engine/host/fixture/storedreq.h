/* The stored request document: a load carrying `?ref=` saves it, and a later load sends it in a request's address.
   A stored value is attacker input only where this page itself stored it
   from an attacker source, so the request is security-relevant through the page's own write, and its record states the
   chain: the write's delivery and the attacker opening the address again. `srNever` is a key the page never writes, sent in an
   address: a precondition, so a plain API record.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_STOREDREQ_H
#define ENGINE_HOST_FIXTURE_STOREDREQ_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_STOREDREQ[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var srRef = localStorage.getItem('srRef');"
    "if (srRef !== null) {"
    "  fetch('/api/sr-track?r=' + encodeURIComponent(srRef));"
    "} else {"
    "  var srAsk = new URLSearchParams(location.search).get('ref');"
    "  if (srAsk !== null) {"
    "    localStorage.setItem('srRef', srAsk);"
    "    fetch('/api/sr-ref-saved');"
    "  }"
    "}"
    "</script>"
    "<script>"
    "var srNever = localStorage.getItem('srNever');"
    "if (srNever !== null) fetch('/api/sr-never?k=' + encodeURIComponent(srNever));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
