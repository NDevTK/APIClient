/* Callbacks the event loop invokes that throw: a microtask's, a timer's (a function, a string, one long enough to
   rest, one made in a frame's realm), an interval's and an idle callback's. Web IDL's "invoke a callback function"
   with "report" fires `error` at the global of the callback's realm before the next microtask runs, with the message
   Chrome 159 gives. The log is that Chrome's.
   A function the page never calls sets a timer that throws, which is an error of the exploration and not the page's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UNCAUGHT_H
#define ENGINE_HOST_FIXTURE_UNCAUGHT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UNCAUGHT[] =
    "<!doctype html><html><body><script>"
    "var ueL = [];"
    "function ueOn(p) { return function (m, f, l, c, e) { ueL.push(p + e.message + (m === 'Uncaught ' + e.name + ': ' + e.message ? 1 : 0) + (l > 0 ? 1 : 0)); if (e.message === 'every') clearInterval(ueI); }; }"
    "window.onerror = ueOn('E');"
    "var ueF = document.createElement('iframe'); document.body.appendChild(ueF); ueF.contentWindow.onerror = ueOn('F');"
    "queueMicrotask(function () { throw new Error('micro'); }); queueMicrotask(function () { ueL.push('after'); });"
    "setTimeout(function () { queueMicrotask(function () { ueL.push('then'); }); throw new Error('timer'); }, 0);"
    "setTimeout('throw new Error(\"text\")', 5);"
    "setTimeout(function () { for (var i = 0; i < 60000; i++); throw new Error('long'); }, 10);"
    "setTimeout(function () { throw new DOMException('gone', 'AbortError'); }, 12);"
    "setTimeout(ueF.contentWindow.Function('throw new Error(\"frame\")'), 15);"
    "var ueI = setInterval(function () { setTimeout(ueIdle, 0); throw new Error('every'); }, 20);"
    "function ueIdle() { requestIdleCallback(function () { setTimeout(function () { fetch('/api/uncaught?log=' + ueL.join('.')); }, 50); throw new Error('idle'); }); }"
    "function ueNever() { setTimeout(function () { throw new Error('uninvited'); }, 0); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
