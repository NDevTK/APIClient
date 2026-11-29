/* The arrival-exit document. One of test_forced.c's exploring documents (its TF_DOCS table). An animation frame
   chain stands ahead of the clock while an XHR is in flight, so each frame is raced against the XHR's arrival
   (core/timing/event_loop.h's event_loop_deadline_first) until a frame lies after the arrival's example and the
   arrival goes first. An idle callback then aborts the XHR, which leaves the register without arriving (XHR
   §3.5.7 The abort() method step 1, engine_host_withdraw), and issues a fetch() whose arrival lies after that frame: the
   frame's next race is about the fetch's arrival, a different value from the one the decided race was about.
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ARRIVALEXIT_H
#define ENGINE_HOST_FIXTURE_ARRIVALEXIT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ARRIVALEXIT[] =
    "<!doctype html><html><body>"
    "<script>"
    "var axFrames = 0;"
    "function axFrame() { if (++axFrames < 8) requestAnimationFrame(axFrame); }"
    "requestAnimationFrame(axFrame);"
    /* Sent off the first frame's grid, so its arrival's example falls between two frames. */
    "setTimeout(function () {"
    "  var x = new XMLHttpRequest();"
    "  x.open('GET', '/data/axfirst.txt');"
    "  x.send();"
    "  requestIdleCallback(function () {"
    "    x.abort();"
    "    fetch('/api/axsecond').then(function () { fetch('/api/axend?v=axDone'); });"
    "  });"
    "}, 8);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
