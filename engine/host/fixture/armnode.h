/* The arm-node document: a page that forks on `location.hash`, whose arm against the example forks again on
   `window.name`. The first fork's arm stands under the boot flow's family root, so it is a top-level arm minted
   its fork-tree node with the flow; the second fork's arm stands under a non-root node and holds none until its
   first dispatch (solver/flow.c's flow_acct_own). Each arm reports which world it ran in.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ARMNODE_H
#define ENGINE_HOST_FIXTURE_ARMNODE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ARMNODE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var anTop = location.hash === '#deep';"
    "if (anTop) {"
    "  if (window.name === 'below') fetch('/api/an-arm?w=below');"
    "  else fetch('/api/an-arm?w=top');"
    "} else {"
    "  fetch('/api/an-arm?w=boot');"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
