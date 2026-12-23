/* XMLHttpRequests to an address an attacker source supplies, one asynchronous and one synchronous: each leaves for the
   attacker's host, a request-class finding as a fetch()'s is. */
#ifndef ENGINE_HOST_FIXTURE_XHRSINK_H
#define ENGINE_HOST_FIXTURE_XHRSINK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_XHRSINK[] =
    "<!doctype html><html><body><script>"
    "var xkQ = new URLSearchParams(location.search), xkA = xkQ.get('a'), xkS = xkQ.get('s');"
    "function xkSend(u, async) {"
    "  var x = new XMLHttpRequest(); x.open('GET', u, async); try { x.send(); } catch (e) {}"
    "}"
    "if (xkA !== null) xkSend(xkA, true);"
    "if (xkS !== null) xkSend(xkS, false);"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
