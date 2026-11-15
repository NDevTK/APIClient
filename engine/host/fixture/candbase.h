/* The emitting-frontier application-state document: absent application state is read, about four million units of
   work run before it is written to markup, and the page then requests a new address on every task for as long as
   it runs, so the family exploring it emits without end. The search takes no source cut, so its candidate is rebuilt
   from the baseline on the frozen path and needs many quanta of service before it reaches the sink again; it gets
   them only while it ranks in the account of the flow that froze the path, since that family's reward grows with
   every task.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CANDBASE_H
#define ENGINE_HOST_FIXTURE_CANDBASE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CANDBASE[] =
    "<!doctype html><html><body>"
    "<div id='cbaseOut'></div>"
    "<script>"
    "var cbaseH = state.cbhtml;"
    "var cbaseAcc = 0;"
    "for (var cbaseI = 0; cbaseI < 400000; cbaseI++) cbaseAcc = (cbaseAcc + cbaseI) % 1000003;"
    "document.getElementById('cbaseOut').innerHTML = cbaseH;"
    "var cbaseN = 0;"
    "function cbaseTick() { cbaseN++; fetch('/api/cbase' + cbaseN); setTimeout(cbaseTick, 0); }"
    "cbaseTick();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
