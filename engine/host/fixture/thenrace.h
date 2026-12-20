/* The then race document. One of test_forced.c's exploring documents (its TF_DOCS table). A fetch() with no
   reaction is in flight beside the first rendering opportunity, whose frame runs none of the page's code, so the
   race between the frame and the arrival places a fork only where the arrival's delivery runs page code. Here it
   does: the page defines `then` on Object.prototype, and resolving the fetch() promise with the Response reads it
   (ECMAScript §27.5.1.3 CreateResolvingFunctions ( toResolve ) step 2.f). The getter reads the default document
   timeline's current time, which the frame's update animations step gives a value and which is null before it
   (Web Animations §4.3.1 Document timelines), and reports which came first. It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_THENRACE_H
#define ENGINE_HOST_FIXTURE_THENRACE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_THENRACE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var trSeen = null;"
    "Object.defineProperty(Object.prototype, 'then', { configurable: true, get: function () {"
    " if (trSeen === null && this instanceof Response) {"
    "  trSeen = document.timeline.currentTime === null ? 'reply-frame' : 'frame-reply';"
    "  delete Object.prototype.then;"
    "  fetch('/api/trorder?v=' + trSeen);"
    " }"
    " return undefined; } });"
    "fetch('/api/tra');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
