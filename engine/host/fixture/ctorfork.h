/* The construct fork document: a branch over an unknown inside the `prototype` get trap a construct is parked on
   (ECMAScript §10.1.13 OrdinaryCreateFromConstructor step 2). `super(a, b)` borrows its arguments from the derived
   constructor's operand stack, and Reflect.construct owns them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CTORFORK_H
#define ENGINE_HOST_FIXTURE_CTORFORK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CTORFORK[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var cpW = 'none', cpK = 'k';"
    "var cpTrap = { get: function (t, k) { if (k === 'prototype') { if (cpK === 'k') cpW = state.cpk ? 'A' : 'B';"
    " else cpW = state.cpk2 ? 'C' : 'D'; } return t[k]; } };"
    "class CpB { constructor(a, b) { this.v = a + b; } }"
    "class CpD extends CpB { constructor(a, b) { super(a, b); } }"
    "var cpSup = Reflect.construct(CpD, ['x', 'y'], new Proxy(function () {}, cpTrap));"
    "fetch('/api/ctorsuper?w=' + cpW + '&v=' + cpSup.v);"
    "cpK = 'k2';"
    "var cpRef = Reflect.construct(CpB, ['x', 'y'], new Proxy(function () {}, cpTrap));"
    "fetch('/api/ctorrefl?w=' + cpW + '&v=' + cpRef.v);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
