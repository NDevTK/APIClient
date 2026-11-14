/* THE ORPHAN-REST DOCUMENT: the boot program builds ORPHANREST_N closures of one body nobody calls, so every orphan
   take a flow of this document asks reads that many index entries of the boot timeline's list (quickjs.c's
   JS_OrphanWalkStep), and a walk over them is more than a work quantum of orphan-walk work. `orphRestDrive`, created first
   and spelling `fetch`, is the walk's preferred take; the closures' body is taken next, and every later walk reads
   the whole list and finds nothing, so the walk must offer a suspend point inside the list for no turn to hold the
   thread for a quantum.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ORPHANREST_H
#define ENGINE_HOST_FIXTURE_ORPHANREST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define ORPHANREST_N 500000
#define ORPHANREST_STR_(x) #x
#define ORPHANREST_STR(x) ORPHANREST_STR_(x)

static const char HTML_ORPHANREST[] =
    "<!doctype html><html><body>"
    "<script>"
    "var orphRestBox = [];"
    "function orphRestDrive() { fetch('/api/orphrest/drive?n=' + orphRestBox.length); }"
    "for (var i = 0; i < " ORPHANREST_STR(ORPHANREST_N) "; i++) orphRestBox.push(function () { return i; });"
    "fetch('/api/orphrest/end?n=' + orphRestBox.length);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
