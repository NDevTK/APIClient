/* THE BIRTHS-PAID DOCUMENT: many members, each growing its own live set, over one heap they all share. The boot
   keeps 50000 objects and forks on the URL's fragment, an attacker source, into nine members; each then keeps
   100000 objects more, 20000 a task, and reports its live set. Nothing becomes garbage and nothing is sold, so
   the collector's input at each whole-heap collection is the shared heap, and what the births owe it is bounded
   by the births themselves: the `gcpaid` rows read the census's gcInput against gcBirths.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GCPAID_H
#define ENGINE_HOST_FIXTURE_GCPAID_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GCPAID[] =
    "<!doctype html><html><body>"
    "<script>"
    "var gpKeep = [];"
    "for (var i = 0; i < 50000; i++) gpKeep.push({ i: i });"
    "var gpArm = 8;"
    "for (var k = 0; k < 8; k++) if (location.hash === '#' + k) { gpArm = k; break; }"
    "function gpBear(n) {"
    "  for (var i = 0; i < 20000; i++) gpKeep.push({ m: gpArm });"
    "  if (n > 1) setTimeout(function () { gpBear(n - 1); }, 0);"
    "  else fetch('/api/gcpaid?arm=' + gpArm + '&kept=' + gpKeep.length);"
    "}"
    "setTimeout(function () { gpBear(5); }, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
