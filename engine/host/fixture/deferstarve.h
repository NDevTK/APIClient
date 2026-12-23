/* Ready deferred scripts beside an animation frame loop: which task HTML §8.1.7.3 Processing model step 2.1 takes when
   a script and a due frame are both runnable is the user agent's, and Blink puts a frame ahead of the script only
   when its last frame ended RENDERING_STARVED_MS ago (core/rendering/rendering.c). Each of the four `defer` scripts
   notes the frames run so far and is busy for 30 ms, more than a frame interval; DOMContentLoaded reports whether at
   most one frame ran between the first and the last. The scripts are `data:` ones, so all are ready at the parse's
   end. Chrome 158.0.8127.88: `few`. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DEFERSTARVE_H
#define ENGINE_HOST_FIXTURE_DEFERSTARVE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define DS_SCRIPT "<script defer src=\"data:text/javascript,dsRun()\"></script>"
static const char HTML_DEFERSTARVE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var dsFrames = 0, dsAt = [], dsEnd = 0;"
    "(function dsTick() { dsFrames++; if (!dsEnd && dsFrames < 12) requestAnimationFrame(dsTick); })();"
    "function dsRun() { dsAt.push(dsFrames);"
    " var t = performance.now(); while (performance.now() - t < 30) ; }"
    "document.addEventListener('DOMContentLoaded', function () { dsEnd = 1;"
    " fetch('/api/dstarve?f=' + (dsAt.length !== 4 ? 'lost' : dsAt[3] - dsAt[0] <= 1 ? 'few' : 'each')); });"
    "</script>"
    DS_SCRIPT DS_SCRIPT DS_SCRIPT DS_SCRIPT
    TF_CANVAS_INK
    "</body></html>";

#endif
