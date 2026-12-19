/* The ToBoolean-ask document: every sequence that needs a Boolean in C asks it of an unknown, and each must fork
   (ECMAScript §7.1.2 ToBoolean ( arg ) over unknown input, asked through the realm's asker). Each unknown is a
   global this session does not have, read through `window` so the read answers undefined (§10.1.8.1 OrdinaryGet
   step 2.b) and solver/absent.c mints it. One iterator per sequence returns that unknown as its first `done`: a
   spread, for-of, for-await over a sync iterator and Promise.all each count the values they took, so each forks
   §7.4.7 IteratorComplete. A `has` trap and a `set` trap return one, so §10.5.7 [[HasProperty]] ( propertyKey )
   step 7 and §10.5.9 [[Set]] ( propertyKey, value, receiver ) step 7 fork the same way, and so does
   §6.2.6.5 ToPropertyDescriptor ( obj ) step 4.a over a descriptor's unknown `enumerable`, read by
   Object.defineProperty and by a `getOwnPropertyDescriptor` trap's result (§10.5.5 step 12). A descriptor whose
   prototype is unknown makes §6.2.6.5 step 3's HasProperty answer unknown, so step 4 forks over it (its own
   script, since the worlds that find `get` or `set` throw). A `with` over an unknown object forks HasBinding's
   HasProperty answer and its @@unscopables test, so the name resolves on the object in one world (`inner`) and
   falls through in another (`outer`). One of test_forced.c's
   exploring documents (TF_DOCS); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TOBOOLASK_H
#define ENGINE_HOST_FIXTURE_TOBOOLASK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TOBOOLASK[] =
    "<!doctype html><html><body>"
    "<script>"
    "function dnIt(d) { var n = 0; return { [Symbol.iterator]() { return this; },"
    " next() { return n++ ? { done: true } : { done: d, value: 1 }; } }; }"
    "fetch('/api/dnspread?c=' + [...dnIt(window.__tfDnSpread)].length);"
    "var dnC = 0; for (var dnX of dnIt(window.__tfDnFor)) dnC++; fetch('/api/dnfor?c=' + dnC);"
    "(async function () { var c = 0; for await (var x of dnIt(window.__tfDnAwait)) c++;"
    " fetch('/api/dnawait?c=' + c); })();"
    "Promise.all(dnIt(window.__tfDnAll)).then(function (v) { fetch('/api/dnall?c=' + v.length); });"
    "fetch('/api/dnhas?c=' + ('k' in new Proxy({}, { has: function () { return window.__tfDnHas; } })));"
    "fetch('/api/dnset?c=' + Reflect.set(new Proxy({}, { set: function () { return window.__tfDnSet; } }), 'k', 1));"
    "fetch('/api/dndesc?c=' + Object.keys(Object.defineProperty({}, 'k',"
    " { value: 1, enumerable: window.__tfDnDesc })).length);"
    "fetch('/api/dngopd?c=' + Object.getOwnPropertyDescriptor(new Proxy({ k: 1 }, { getOwnPropertyDescriptor:"
    " function () { return { value: 1, writable: true, configurable: true, enumerable: window.__tfDnGopd }; } }),"
    " 'k').enumerable);"
    "</script><script>"
    "fetch('/api/dnhasdesc?c=' + Object.keys(Object.defineProperty({}, 'k',"
    " { __proto__: window.__tfDnHasDesc, value: 1, writable: true, configurable: true })).length);"
    "</script><script>"
    "var dnWithK = 'outer', dnWithR;"
    "with (window.__tfDnWith) { dnWithR = dnWithK; }"
    "fetch('/api/dnwith?c=' + (dnWithR === 'outer' ? 'outer' : 'inner'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
