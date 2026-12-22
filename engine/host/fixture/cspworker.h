/* CSP §5.5 Report a violation for a worker: a worker made from a blob URL holds its owner's policies, whose
   `connect-src 'self'` refuses its fetch, and the event is fired at the worker's global with the worker's url as
   documentURI (`blob` for a blob URL) and a status of 0. Values read in Chrome 159.0.8154.112.
   One of test_forced.c's exploring documents (its TF_DOCS table), ending with TF_CANVAS_INK, which test_forced.c
   defines before including this file. */
#ifndef ENGINE_HOST_FIXTURE_CSPWORKER_H
#define ENGINE_HOST_FIXTURE_CSPWORKER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSPWORKER[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv='Content-Security-Policy' content=\"connect-src 'self'; worker-src blob:\">\n"
    "</head><body>\n"
    "<script>\n"
    "var cwSrc = \"self.addEventListener('securitypolicyviolation', function (e) {\"\n"
    "  + \"  postMessage(e.violatedDirective + '|' + e.blockedURI + '|' + e.documentURI + '|' + e.statusCode + '|'\"\n"
    "  + \"              + (e.target === self) + '|' + e.disposition);\"\n"
    "  + \"});\"\n"
    "  + \"fetch('https://other.test/cw').catch(function (e) { postMessage('fetch|' + e.name); });\";\n"
    "var cwLog = [];\n"
    "var cwW = new Worker(URL.createObjectURL(new Blob([cwSrc], { type: 'text/javascript' })));\n"
    "cwW.onmessage = function (e) {\n"
    "  cwLog.push(e.data);\n"
    "  if (cwLog.length === 2) fetch('/api/cw-done?v=' + cwLog.sort().join(','));\n"
    "};\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
