/* The bracket-lookahead document: a parenthesized function whose body holds `for (...) /re/`, the shape the
   google-maps bundle ships. The parser's bracket lookahead (js_parse_skip_step) reads tokens to the matching
   close under a goal symbol it guesses; after the close of a statement head a `/` begins a regular
   expression (ECMA-262 §12), and a scan that reads it as division fails to lex `9a` inside the class. The page
   then parks on a timer and reports. Chrome for Testing 155.0.8059.84, headless, the same script: ok=1. One of
   test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LEXSKIP_H
#define ENGINE_HOST_FIXTURE_LEXSKIP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LEXSKIP[] =
    "<!doctype html><html><body>"
    "<script>"
    "(function (a) {"
    "  for (var c = 0; c < a.length; c++) /^sy[0-9a-z]{0,4}$/.test(a[c]) || (window.lxKept = a[c]);"
    "})(['x']);"
    "(async function () {"
    "  await new Promise(function (r) { setTimeout(r, 0); });"
    "  fetch('/api/lexskip?ok=' + (window.lxKept === 'x' ? '1' : '0'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
