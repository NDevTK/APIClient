/* The driven-function document: two functions the page never calls, one named and one a method of a pattern parameter,
   whose requests carry an argument, so the result states whose argument it is (solver/driven_function.h), and a
   third that sends nothing, which no record names. One of test_forced.c's exploring documents (its TF_DOCS table). It
   ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DRIVENNAME_H
#define ENGINE_HOST_FIXTURE_DRIVENNAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DRIVENNAME[] =
    "<!doctype html><html><body><script>\n"
    "function saveOrder(order, options) { fetch('/api/dn/save?id=' + order.id); }\n"
    "var dnBox = [function ({ kind }, second) { fetch('/api/dn/pair?s=' + second); }];\n"
    "function dnSilent(quiet) { return quiet + 1; }\n"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
