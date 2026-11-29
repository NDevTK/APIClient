/* The token-set document. One of test_forced.c's exploring documents (its TF_DOCS table). One unknown token
   (a prefix of Date.now()'s decimal digits, an environment unknown in an exploring session) is asked of two
   classLists holding different sets. DOM §7.1 Interface DOMTokenList's contains(token) answers from this's token
   set, so the two answers are two values: the first set holds the token's example and the second does not, and
   the observed run reports `Ab`. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TOKENSET_H
#define ENGINE_HOST_FIXTURE_TOKENSET_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TOKENSET[] =
    "<!doctype html><html><body>"
    "<script>"
    "(function () {"
    "  var t = String(Date.now()).slice(0, 1);"
    "  var a = document.createElement('i'), b = document.createElement('i');"
    /* Date.now()'s first digit is 1 from 2001 until 2286. */
    "  a.className = '1';"
    "  b.className = 'z';"
    "  fetch('/api/tokenset?v=' + (a.classList.contains(t) ? 'A' : 'a') + (b.classList.contains(t) ? 'B' : 'b'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
