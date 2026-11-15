/* THE EMITTING-FRONTIER FRAGMENT DOCUMENT: the decoded fragment is read, about four million units of work run
   before it is written to markup, and the page then requests a new address on every task for as long as it runs,
   so the family exploring it emits without end. A candidate forked off the snapshot taken before the fragment's
   read needs many quanta of service between that read and the sink, and gets them only while it ranks as an arm
   of the family the snapshot belongs to, since that family's reward grows with every task.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CANDSTARVE_H
#define ENGINE_HOST_FIXTURE_CANDSTARVE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CANDSTARVE[] =
    "<!doctype html><html><body>"
    "<div id='csOut'></div>"
    "<script>"
    "var csH = decodeURIComponent(location.hash.slice(1));"
    "var csAcc = 0;"
    "for (var csI = 0; csI < 400000; csI++) csAcc = (csAcc + csI) % 1000003;"
    "document.getElementById('csOut').innerHTML = csH;"
    "var csN = 0;"
    "function csTick() { csN++; fetch('/api/cs' + csN); setTimeout(csTick, 0); }"
    "csTick();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
