/* THE CODE-POINT DOCUMENT: ECMAScript §22.1.2.2 String.fromCodePoint ( ...codePoints ) over unknown input runs
   its steps 2.b-2.c as forks, so a call over `navigator.hardwareConcurrency` (an environment unknown with an
   example) and over `window.__tfCpUnk` (an absent global, unknown with no example on the session's arm) each
   reach a RangeError arm and a String arm; the String derived over the example carries the code point it
   encodes. A stated out-of-range argument throws before a later argument's valueOf runs. Each witness fetch
   carries a constant.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CODEPOINT_H
#define ENGINE_HOST_FIXTURE_CODEPOINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CODEPOINT[] =
    "<!doctype html><html><body>"
    "<script>"
    "var cpE = 'cpNONE';"
    "try { cpE = typeof String.fromCodePoint(navigator.hardwareConcurrency) === 'string' ? 'cpSTRING' : 'cpNOTSTR'; }"
    " catch (e) { cpE = e instanceof RangeError ? 'cpRANGE' : 'cpOTHER'; }"
    "fetch('/api/cp-env?w=' + cpE);"
    "var cpA = 'cpNONE';"
    "try { String.fromCodePoint(window.__tfCpUnk); cpA = 'cpSTRING'; }"
    " catch (e) { cpA = e instanceof RangeError ? 'cpRANGE' : 'cpOTHER'; }"
    "fetch('/api/cp-abs?w=' + cpA);"
    "try { fetch('/api/cp-val?c=' + String.fromCodePoint(navigator.hardwareConcurrency + 64)); } catch (e) {}"
    "var cpO = 'cpNONE';"
    "try { String.fromCodePoint(-1, { valueOf: function () { cpO = 'cpLATE'; return 65; } }); }"
    " catch (e) { if (cpO === 'cpNONE') cpO = e instanceof RangeError ? 'cpRANGE' : 'cpOTHER'; }"
    "fetch('/api/cp-order?w=' + cpO);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
