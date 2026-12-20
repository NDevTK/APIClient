/* The encoded-hole document (`encodehole`): ECMA-262 §19.2.6.4 encodeURIComponent over a string whose page bytes
   lead an unknown for longer than a value's kept display (solver/concolic.c's CONCOLIC_SHAPE_SPELL_MAX), sent as a
   request's query. The unknown is a bordered box's clientTop, a line width snapped over the device pixel ratio. The
   request is recorded with its query carrying the derived unknown.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ENCODEHOLE_H
#define ENGINE_HOST_FIXTURE_ENCODEHOLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ENCODEHOLE[] =
    "<!doctype html><html><head></head><body><div id=eb style=\"border:1px solid;width:10px\"></div>"
    "<script>var es = new Array(1201).join('x') + document.getElementById('eb').clientTop;"
    "fetch('/api/encodehole?v=' + encodeURIComponent(es));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
