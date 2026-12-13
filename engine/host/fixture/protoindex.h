/* THE PROTOTYPE-INDEX DOCUMENT: an array append (Array.prototype.push and `a[a.length] = v`) when an index key on
   %Array.prototype% or %Object.prototype% is an accessor or read-only, or %Array.prototype%'s prototype changed,
   including another same-origin realm's prototypes written from this one. ECMA-262 §10.1.9.2 OrdinarySetWithOwn
   Descriptor finds the inherited slot, so the setter runs, or the write is refused, and no own element is made.
   The rows are Chrome for Testing 155.0.8059.84's answers.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PROTOINDEX_H
#define ENGINE_HOST_FIXTURE_PROTOINDEX_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PROTOINDEX[] =
    "<!doctype html><html><body>"
    "<script>"
    "var piLog = '';"
    "Object.defineProperty(Object.prototype, '0', { set: function (v) { piLog += 'S' + v; }, configurable: true });"
    "var a1 = []; a1.push(7); var a2 = []; a2[a2.length] = 8;"
    "var piObjSet = piLog + '-' + a1.length + '-' + a1.hasOwnProperty(0) + '-' + a2.hasOwnProperty(0);"
    "delete Object.prototype[0];"
    "Object.defineProperty(Object.prototype, '0', { value: 1, writable: false, configurable: true });"
    "var piR; try { [].push(5); piR = 'none'; } catch (e) { piR = e.constructor.name; }"
    "var a3 = []; a3[0] = 5;"
    "var piObjRo = piR + '-' + a3.length + '-' + a3.hasOwnProperty(0);"
    "delete Object.prototype[0];"
    "var piA = '';"
    "Object.defineProperty(Array.prototype, '0', { set: function (v) { piA += 'A' + v; }, configurable: true });"
    "var a4 = []; a4.push(9);"
    "var piArrSet = piA + '-' + a4.length + '-' + a4.hasOwnProperty(0);"
    "delete Array.prototype[0];"
    "var piP = ''; var piProto = { set 0(v) { piP += 'P' + v; } };"
    "Object.setPrototypeOf(Array.prototype, piProto);"
    "var a5 = []; a5.push(4);"
    "var piArrProto = piP + '-' + a5.length + '-' + a5.hasOwnProperty(0);"
    "Object.setPrototypeOf(Array.prototype, Object.prototype);"
    "fetch('/api/pi-objset?v=' + piObjSet);"
    "fetch('/api/pi-objro?v=' + piObjRo);"
    "fetch('/api/pi-arrset?v=' + piArrSet);"
    "fetch('/api/pi-arrproto?v=' + piArrProto);"
    "var piF = document.createElement('iframe'); document.body.appendChild(piF);"
    "var piW = piF.contentWindow, piX = '';"
    "Object.defineProperty(piW.Object.prototype, '0', { set: function (v) { piX += 'X' + v; }, configurable: true });"
    "var a6 = new piW.Array(); piW.Array.prototype.push.call(a6, 3);"
    "var a7 = piW.eval('var q = []; q.push(2); q');"
    "var piXrealm = piX + '-' + a6.length + '-' + a6.hasOwnProperty(0) + '-' + a7.length + '-' + a7.hasOwnProperty(0);"
    "delete piW.Object.prototype[0];"
    "fetch('/api/pi-xrealm?v=' + piXrealm);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
