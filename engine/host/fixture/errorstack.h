/* THE ERROR-STACK DOCUMENT: V8's stack-trace API as a page reaches it, with Chrome for Testing 155.0.8059.84's
   answers as the rows. Error.stackTraceLimit is an ordinary data property of %Error% and prepareStackTrace is
   absent until assigned; the limit is read as a data property along %Error%'s chain when an error is built, and
   no Number there captures no stack; the hook is read with [[Get]] at the first `stack` read. A thrown
   non-Error has no stack.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ERRORSTACK_H
#define ENGINE_HOST_FIXTURE_ERRORSTACK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ERRORSTACK[] =
    "<!doctype html><html><body>"
    "<script>"
    "function esLines(s) { if (typeof s !== 'string') return 'u'; var n = 0, ls = s.split('\\n');"
    "  for (var i = 0; i < ls.length; i++) if (/^\\s+at /.test(ls[i])) n++; return String(n); }"
    "function esZ() { return esLines(new Error('z').stack); }"
    "var esL = Object.getOwnPropertyDescriptor(Error, 'stackTraceLimit');"
    "var esP = Object.getOwnPropertyDescriptor(Error, 'prepareStackTrace');"
    "fetch('/api/es-desc?v=' + ('value' in esL ? esL.value : 'acc') + '-' + esL.writable + '-' + esL.enumerable +"
    "  '-' + esL.configurable + '-' + (esP === undefined ? 'absent' : 'present'));"
    "var esE1 = new Error('late'); Error.prepareStackTrace = function () { return 'LATE'; }; var esH1 = esE1.stack;"
    "Error.prepareStackTrace = function () { return 'A'; }; var esE2 = new Error('ab');"
    "Error.prepareStackTrace = function () { return 'B'; };"
    "fetch('/api/es-hook?v=' + esH1 + '-' + esE2.stack);"
    "delete Error.prepareStackTrace;"
    "var esG = 0;"
    "Object.defineProperty(Error, 'prepareStackTrace', { get: function () { esG++; }, configurable: true });"
    "var esE3 = new Error('g'); var esG0 = esG; esE3.stack; var esG1 = esG; esE3.stack;"
    "fetch('/api/es-getter?v=' + esG0 + '-' + esG1 + '-' + esG);"
    "delete Error.prepareStackTrace;"
    "var esSaved = Error.stackTraceLimit, esOut = [];"
    "delete Error.stackTraceLimit; esOut.push(esZ());"
    "Function.prototype.stackTraceLimit = 1; esOut.push(esZ()); delete Function.prototype.stackTraceLimit;"
    "var esC = 0;"
    "Object.defineProperty(Error, 'stackTraceLimit', { get: function () { esC++; return 1; }, configurable: true });"
    "esOut.push(esZ() + esC);"
    "Object.defineProperty(Error, 'stackTraceLimit',"
    "  { value: esSaved, writable: true, enumerable: true, configurable: true });"
    "Error.stackTraceLimit = 'x'; esOut.push(esZ());"
    "Error.stackTraceLimit = NaN; esOut.push(esZ());"
    "Error.stackTraceLimit = 0; esOut.push(esZ());"
    "Error.stackTraceLimit = -1; esOut.push(esZ());"
    "Error.stackTraceLimit = 1.7; esOut.push(esZ());"
    "Error.stackTraceLimit = esSaved;"
    "fetch('/api/es-limit?v=' + esOut.join('.'));"
    "var esT = 'none'; try { throw 'str'; } catch (e) { esT = typeof e.stack; }"
    "var esO = 'none'; try { throw { a: 1 }; } catch (e) { esO = String('stack' in e); }"
    "fetch('/api/es-prim?v=' + esT + '-' + esO);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
