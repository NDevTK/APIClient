/* The emitting-frontier fragment document: the decoded fragment is read, about four million units of work run
   before it is written to markup, and on a short fragment the page then requests a new address on every task for
   as long as it runs, so the family exploring it emits without end. A candidate's payload is longer, so its own
   session stops at the write and only its rank decides whether it gets there: a candidate forked off the
   snapshot taken before the fragment's read needs many quanta of service between that read and the sink, and
   gets them only while it ranks as an arm of the family the snapshot belongs to, whose reward grows with every
   task.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CANDSTARVE_H
#define ENGINE_HOST_FIXTURE_CANDSTARVE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CANDSTARVE[] =
    "<!doctype html><html><body>"
    "<div id='fstOut'></div>"
    "<script>"
    "var fstH = decodeURIComponent(location.hash.slice(1));"
    "var fstAcc = 0;"
    "for (var fstI = 0; fstI < 400000; fstI++) fstAcc = (fstAcc + fstI) % 1000003;"
    "document.getElementById('fstOut').innerHTML = fstH;"
    "var fstN = 0;"
    "function fstTick() { fstN++; fetch('/api/fst' + fstN); setTimeout(fstTick, 0); }"
    "if (fstH.length < 4) fstTick();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
