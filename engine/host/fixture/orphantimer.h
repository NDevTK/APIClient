/* THE ORPHAN-TIMER DOCUMENT: a page that keeps an interval timer for as long as it lives (HTML §8.7 Timers'
   setInterval, re-armed by its own task) and ships a function nothing calls. The timer is the page's own clock-
   driven work and never ends, so a flow of this document always has an active timer; the uncalled function's
   address is learned only if the orphan drive is offered while the clock still has work. The interval's third
   task reports itself, so the run states that the clock kept running beside whatever was driven.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ORPHANTIMER_H
#define ENGINE_HOST_FIXTURE_ORPHANTIMER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ORPHANTIMER[] =
    "<!doctype html><html><body>"
    "<script>"
    "var otTicks = 0;"
    "setInterval(function () { otTicks++; if (otTicks === 3) fetch('/api/ot/tick?n=' + otTicks); }, 1000);"
    "function otNeverCalled() { fetch('/api/ot/drive'); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
