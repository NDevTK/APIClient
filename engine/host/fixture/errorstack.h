/* THE ERROR-STACK DOCUMENT: V8's stack-trace API as a page reaches it, with Chrome for Testing 155.0.8059.84's
   answers as the rows. Error.stackTraceLimit is an ordinary data property of %Error% and prepareStackTrace is
   absent until assigned; the limit is read as a data property along %Error%'s chain when an error is built, and
   no Number there captures no stack; the hook is read with [[Get]] at the first `stack` read. A thrown
   non-Error has no stack. The default text opens with V8's header line, whose name is read at the first
   `stack` read and whose message is the one the constructor made.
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
    "function esH(s) { return typeof s === 'string' ? s.split('\\n')[0].replace(/[^A-Za-z0-9]/g, '_') : 'u'; }"
    "var esHd = [esH(new Error('m').stack), esH(new Error().stack)];"
    "var esA = new Error('a'); esA.message = 'b'; esHd.push(esH(esA.stack));"
    "var esB = new Error('a'); esB.name = 'N'; esHd.push(esH(esB.stack));"
    "var esC2 = new Error('c'); delete esC2.message; esHd.push(esH(esC2.stack));"
    "var esD = new Error(); esD.message = 'late'; esHd.push(esH(esD.stack));"
    "class EsSub extends Error { constructor(m) { super(m); this.name = 'Sub'; } }"
    "esHd.push(esH(new EsSub('s').stack), esH(new TypeError('t').stack));"
    "var esE = new Error('e'); esE.name = ''; esHd.push(esH(esE.stack));"
    "fetch('/api/es-head?v=' + esHd.join('.'));"
    "var esN = 0, esF = new Error('g');"
    "Object.defineProperty(esF, 'name', { get: function () { esN++; return 'GN'; } });"
    "var esN0 = esN, esFs = esH(esF.stack), esN1 = esN; esF.stack;"
    "var esX = new Error('j');"
    "Object.defineProperty(esX, 'name', { get: function () { throw new Error('boom'); } });"
    "var esY = new Error('k'); Object.defineProperty(esY, 'name', { get: function () { throw 1; } });"
    "fetch('/api/es-head-read?v=' + esN0 + '-' + esN1 + '-' + esN + '-' + esFs + '-' + esH(esX.stack) + '-' + esH(esY.stack));"
    "var esL0 = Error.stackTraceLimit; Error.stackTraceLimit = 0; var esZ0 = new Error('z').stack;"
    "Error.stackTraceLimit = esL0;"
    "function esLn() { return new Error('f').stack.split('\\n'); }"
    "var esLs = esLn(), esAt = esLs.filter(function (l) { return /^\\s+at /.test(l); });"
    "fetch('/api/es-head-lines?v=' + esZ0.replace(/[^A-Za-z0-9]/g, '_') + '-' + (esLs.length - esAt.length));"
    "function esTok(s) { return s.split('\\n').filter(function (l) { return /^\\s+at /.test(l); })"
    "  .map(function (l) { var t = l.trim().split(' ')[1];"
    "  return /^https?:/.test(t) ? 'U' : t.replace(/[^A-Za-z0-9]/g, '_'); }).join('.'); }"
    "fetch('/api/es-frames?v=' + esTok(esLs.join('\\n')));"
    "var esM = [1].map(function cb() { return new Error('m').stack; })[0];"
    "var esMl = esM.split('\\n').filter(function (l) { return /Array\\.map/.test(l); })[0] || 'none';"
    "fetch('/api/es-frames-map?v=' + esTok(esM) + '-' + esMl.trim().replace(/[^A-Za-z0-9]/g, '_')"
    "  + '-' + esTok((function () { return new Error('a').stack; })()));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
