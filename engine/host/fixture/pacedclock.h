/* The paced clock document: timers set out of order, an interval cleared at its third firing, and a timer whose
   listener forks and sets another. The host paces the exploring session's clock (solver/engine.h's engine_pace_clock)
   and says real time has reached a moment only once the frontier rests for it. The questions are whether a timer's
   request is ever made before the host said its moment was reached, whether the timers still run in the order of
   their deadlines, and whether each world of the fork waits for its own next timer.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PACEDCLOCK_H
#define ENGINE_HOST_FIXTURE_PACEDCLOCK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* A request's `at` is the delay after which its timer was due, from the first script. */
static const char HTML_PACEDCLOCK[] =
    "<!doctype html><html><body>"
    "<script>"
    "var pcSeen='';"
    "function pcAt(ms){pcSeen+=ms+'.';fetch('/api/pc-at?at='+ms);}"
    "setTimeout(function pcC(){pcAt(3000);fetch('/api/pc-order?seen='+pcSeen);},3000);"
    "setTimeout(function pcA(){pcAt(1000);},1000);"
    "setTimeout(function pcB(){"
    "  var far=location.hash.length>2;"
    "  setTimeout(function pcD(){fetch('/api/pc-fork?at='+(far?9000:7000));},far?7000:5000);"
    "},2000);"
    "var pcN=0,pcI=setInterval(function pcTick(){"
    "  if(++pcN==3)clearInterval(pcI);"
    "  fetch('/api/pc-tick?at='+(pcN*400));"
    "},400);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
