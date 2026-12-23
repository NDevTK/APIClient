/* Ready tasks beside an animation frame loop (core/rendering/rendering.c's RENDERING_STARVED_MS): from inside a frame's
   callback the page queues five window messages at once, and five zero-delay timers once those have run, each busy for
   30 ms. Each task notes how many frames ran since the first of its five, and the notes are sent as `m` and `t`: the
   fifth is the first task past 100 ms after the frame, so one frame runs before it. Chrome 158.0.8127.88: `0.0.0.0.1`
   for both. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRAMESTARVE_H
#define ENGINE_HOST_FIXTURE_FRAMESTARVE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMESTARVE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var fsFrames = 0, fsAt = [], fsPhase = 0, fsSent = {};"
    "function fsRun() { fsAt.push(fsFrames);"
    " var t = performance.now(); while (performance.now() - t < 30) ;"
    " if (fsAt.length < 5) return;"
    " fsSent[fsPhase] = fsAt.map(function (n) { return n - fsAt[0]; }).join('.'); fsAt = []; fsPhase++;"
    " if (fsPhase === 4) fetch('/api/fstarve?m=' + fsSent[1] + '&t=' + fsSent[3]); }"
    "onmessage = fsRun;"
    "requestAnimationFrame(function fsTick() { fsFrames++;"
    " if (fsPhase < 4) requestAnimationFrame(fsTick);"
    " if (fsPhase === 0) { fsPhase = 1; for (var i = 0; i < 5; i++) postMessage(i, '*'); }"
    " else if (fsPhase === 2) { fsPhase = 3; for (var j = 0; j < 5; j++) setTimeout(fsRun, 0); } });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
