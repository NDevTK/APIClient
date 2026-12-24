/* A page that builds programs around a part of its fragment, one program a part: the breakout follows from what stands open
   around the hole. `splBoth` escapes the quote and the backslash, so nothing leaves its literal, in Chrome either.
   Two of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_CALLSPELL_H
#define ENGINE_HOST_FIXTURE_CALLSPELL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define CALLSPELL_HEAD                                                                                                       \
    "<!doctype html><html><body><script>\n"                                                                                 \
    "var splQ = new URLSearchParams(location.hash.slice(1));\n"                                                              \
    "function splF() { return 0; }\n"                                                                                         \
    "function splRun(name, before, after, change) {\n"                                                                       \
    "  var v = splQ.get(name); if (v === null) return;\n"                                                                    \
    "  try { (0, eval)(before + (change ? change(v) : v) + after); } catch (e) {}\n"                                         \
    "}\n"

/* The literal is an operand of an expression, or a property's name. */
static const char HTML_CALLSPELL[] =
    CALLSPELL_HEAD
    "splRun('splCall', \"splF('\", \"')\");\n"
    "splRun('splNested', 'splF(splF(1, splF(\"', '\")), 2)');\n"
    "splRun('splList', \"splF([1, {a: [2, '\", \"']}])\");\n"
    "splRun('splTest', \"if ('\", \"' == splF()) { splF(1) } else { splF(2) }\");\n"
    "splRun('splKey', \"splF({a: 1, '\", \"': 1, b: 2})\");\n"
    "splRun('splTemplate', 'splF(`a', 'b`)');\n"
    "splRun('splThrows', \"splF('\", \"'); splNone()\");\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

/* The hole's own code does not run, the rest of the program is no program, or the page escapes the quote. */
static const char HTML_CALLLEAVE[] =
    CALLSPELL_HEAD
    "splRun('splIdle', \"function splN(){ if (1) { splF('\", \"', 2) } else { splF() } return 1 }\\nsplF()\");\n"
    "splRun('splArm', \"splF() && splF({a: 1, b: ['\", \"']}, function () { return 1 })\");\n"
    "splRun('splBroken', \"splF('\", \"')) \");\n"
    "splRun('splQuote', \"splF('\", \"')\", function (v) { return v.replace(/'/g, \"\\\\'\"); });\n"
    "splRun('splBoth', \"splF('\", \"')\", function (v) { return v.replace(/[\\\\\\\\']/g, '\\\\$&'); });\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
