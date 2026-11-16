/* THE IDENTITY-JOIN DOCUMENTS: one unknown checked at two places that spell it differently, then sent. Each
   document's fetch is reached only on the arm where every check's comparison failed, so the param's `excludes`
   (or `predicates`) must hold every token the path compared it against; a token missing is a domain the second
   check filed somewhere the emission does not look.
   `ijclosure` checks the fragment in one function, stores it in a closure variable, and a second function checks
   the variable. `ijparam` passes it through two functions' parameters. `ijprop` copies it through an object
   property and an array element. `ijstr` checks `String(h)` and `'' + h`, which ECMAScript §7.1.17 ToString (
   argument ) step 1 and §13.15.3 ApplyStringOrNumericBinaryOperator make the same String as `h`. `ijoverride`
   checks through a page wrapper over String.prototype.startsWith, with the native method on the query as its
   control. `ijwrapped` sends through a page wrapper over fetch. `ijcollide` reads two members of an absent global
   whose display shapes are both `.a.b` (`o['a.b']` and `o.a.b`): a check on one is no fact about the other, and
   the control member `o.c.d` shows the check is filed at all.
   Seven of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which
   test_forced.c defines before including this. */
#ifndef ENGINE_HOST_FIXTURE_IDENTJOIN_H
#define ENGINE_HOST_FIXTURE_IDENTJOIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IJCLOSURE[] =
    "<!doctype html><html><body><script>"
    "var ijcSaved = '', ijcOk = false;"
    "function ijcFirst(v) { if (v !== '#a') { ijcSaved = v; ijcOk = true; } }"
    "function ijcSecond() { if (ijcOk && ijcSaved !== '#b') fetch('/api/ijclosure?v=' + ijcSaved); }"
    "ijcFirst(location.hash); ijcSecond();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_IJPARAM[] =
    "<!doctype html><html><body><script>"
    "function ijpSend(b) { if (b !== '#d') fetch('/api/ijparam?v=' + b); }"
    "function ijpCheck(a) { if (a !== '#c') ijpSend(a); }"
    "ijpCheck(location.hash);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_IJPROP[] =
    "<!doctype html><html><body><script>"
    "var ijrO = { k: location.hash }, ijrA = [];"
    "if (ijrO.k !== '#e') { ijrA[0] = ijrO.k; if (ijrA[0] !== '#f') fetch('/api/ijprop?v=' + ijrO.k); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_IJSTR[] =
    "<!doctype html><html><body><script>"
    "var ijsH = location.hash;"
    "if (String(ijsH) !== '#g') { if (('' + ijsH) !== '#h') fetch('/api/ijstr?v=' + ijsH); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_IJOVERRIDE[] =
    "<!doctype html><html><body><script>"
    "var ijoS = location.search;"
    "if (ijoS.startsWith('?n')) fetch('/api/ijnative?v=' + ijoS);"
    "var ijoOrig = String.prototype.startsWith;"
    "String.prototype.startsWith = function (p) { return ijoOrig.call(this, p); };"
    "var ijoH = location.hash;"
    "if (ijoH.startsWith('#!')) fetch('/api/ijoverride?v=' + ijoH);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_IJWRAPPED[] =
    "<!doctype html><html><body><script>"
    "var ijwFetch = window.fetch;"
    "window.fetch = function (u, o) { return ijwFetch.call(window, u, o); };"
    "var ijwH = location.hash;"
    "if (ijwH !== '#w') fetch('/api/ijwrapped?v=' + ijwH);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_IJCOLLIDE[] =
    "<!doctype html><html><body><script>"
    "if (ijSt.c.d !== 'yy') fetch('/api/ijcollidecontrol?v=' + ijSt.c.d);"
    "if (ijSt['a.b'] !== 'zz') fetch('/api/ijcollide?v=' + ijSt.a.b);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
