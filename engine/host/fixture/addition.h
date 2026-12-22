/* The addition document: ECMAScript §13.15.3 ApplyStringOrNumericBinaryOperator over an unknown number: the sum stays
   unknown, and its example is added or concatenated as the operands' types say.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ADDITION_H
#define ENGINE_HOST_FIXTURE_ADDITION_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ADDITION[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var addn = num + 1000000;"
    "if (addn > 0) { fetch('/api/addfork?v=addpos'); } else { fetch('/api/addfork?v=addneg'); }"
    "fetch('/api/addnum/v' + (addn - num));"
    "fetch('/api/addstr/r' + num);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
