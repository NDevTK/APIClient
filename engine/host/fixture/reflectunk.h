/* The `reflectunk` document: §28.1.8 "Reflect.has ( target, key )" and the `in` operator over an unknown object, the
   argument of a function the page never calls, whose answer is unknown, so both arms of a branch on it run. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFLECTUNK_H
#define ENGINE_HOST_FIXTURE_REFLECTUNK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REFLECTUNK[] =
    "<!doctype html><html><body><script>"
    "window.ruHandlers = {"
    "  has: function (o, k) { fetch('/api/ru/has?v=' + (Reflect.has(o, k) ? 'yes' : 'no')); },"
    "  within: function (o, k) { fetch('/api/ru/in?v=' + (k in o ? 'yes' : 'no')); }"
    "};"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
