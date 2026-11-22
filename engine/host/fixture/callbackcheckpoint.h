/* The callback checkpoint document. Web IDL §3.12 "Invoking callback functions"' return step cleans up after
   running script, and HTML §8.1.4.4's clean up step 3 performs a microtask checkpoint when the execution context
   stack is empty, which it is under a task's steps. So inside one task, a microtask the first of two callbacks
   queues runs before the second callback: for two animation frame callbacks (HTML §8.12 "run the animation frame
   callbacks"), two ResizeObservers (Resize Observer §3.4.5), two IntersectionObservers (Intersection Observer
   §3.2.5) and two PerformanceObservers (Performance Timeline §5.3) on one target. Each second callback reports
   its kind's log (`a`, the microtask `m`, then `b`) at its own address.
   Chrome 153.0.8010.12 (Playwright) logs a.m.b for all four.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CALLBACKCHECKPOINT_H
#define ENGINE_HOST_FIXTURE_CALLBACKCHECKPOINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CALLBACKCHECKPOINT[] =
    "<!doctype html><html><body><div id=ckpttarget style=\"width:10px;height:10px\"></div>"
    "<script>"
    "var ckptLog = { raf: [], ro: [], io: [], po: [] }, ckptTarget = document.getElementById('ckpttarget');"
    "function ckptFirst(k) { Promise.resolve().then(function () { ckptLog[k].push('m'); }); ckptLog[k].push('a'); }"
    "function ckptSecond(k) { ckptLog[k].push('b'); fetch('/api/cbckpt-' + k + '?log=' + ckptLog[k].join('.')); }"
    "requestAnimationFrame(function () { ckptFirst('raf'); });"
    "requestAnimationFrame(function () { ckptSecond('raf'); });"
    "new ResizeObserver(function () { ckptFirst('ro'); }).observe(ckptTarget);"
    "new ResizeObserver(function () { ckptSecond('ro'); }).observe(ckptTarget);"
    "new IntersectionObserver(function () { ckptFirst('io'); }).observe(ckptTarget);"
    "new IntersectionObserver(function () { ckptSecond('io'); }).observe(ckptTarget);"
    "new PerformanceObserver(function () { ckptFirst('po'); }).observe({ type: 'mark' });"
    "new PerformanceObserver(function () { ckptSecond('po'); }).observe({ type: 'mark' });"
    "performance.mark('cb');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
