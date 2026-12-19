/* THE CELL-REFERENCE DOCUMENT: a closure cell created before any fork is the shared baseline, and one arm of a fork
   on location.search writes a new closure into it through a destructuring assignment, whose target compiles to a
   reference object (OP_make_var_ref_ref, then OP_put_ref_value's [[Set]] on the object's binding property), so the
   write reaches the cell through that property and not through OP_put_var_ref. The sibling arm reads the cell from
   a later timer task. Per-flow isolation means the sibling reads its own `base`; a write the writer left in the
   baseline would answer it the writer's closure. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CELLREF_H
#define ENGINE_HOST_FIXTURE_CELLREF_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CELLREF[] =
    "<!doctype html><html><body>"
    "<script>"
    "(function () {"
    "  var cell = 'base';"
    "  window.crRead = function () { return typeof cell === 'function' ? 'fn' : cell; };"
    "  window.crWrite = function () { [cell] = [function () { return 1; }]; };"
    "})();"
    "(function () {"
    "  var q = location.search;"
    "  if (q.indexOf('w') >= 0) {"
    "    crWrite();"
    "    fetch('/api/cr-wrote?v=' + crRead());"
    "  } else {"
    "    setTimeout(function () { fetch('/api/cr-read?v=' + crRead()); }, 10);"
    "  }"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
