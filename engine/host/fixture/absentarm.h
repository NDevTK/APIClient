/* The absent-arm document: one branch over a global this session does not have. A property read that misses the
   global object answers undefined here (ECMAScript §10.1.8.1 OrdinaryGet step 2.b) and the engine mints an
   unknown for it (solver/absent.c), so the branch forks: the falsy arm is the session's, the truthy arm the
   engine's choice. Each arm makes one request and throws the same uncaught error with its own tag, so the rows
   read which arm's records are graded forced and which arm's page error is filed as this engine's exploration.
   A first script writes under an unknown `k` as `k + ""` and reads back under `k`, `String(k)` and `${k}`, one
   name by §7.1.21 ToPropertyKey, while `k + "5"` names another slot. It sends `0 + s` and `"0" + s` over an
   unknown `s` holding `undefined`, so the address carries §13.15.3's computed bytes; and over two more such
   unknowns `m?.deep` short-circuits and `Object.prototype.toString.call(t)` answers (§20.1.3.6) on the
   session's own arm. A last script reads identifiers no binding resolves, whose unknowns hold no example (the
   session's read throws, §6.2.5.5 GetValue step 2, so the world reading on is the engine's): a promise is
   resolved with one, so §27.5.1.3 resolveSteps forks over whether it is a thenable, and `s`'s two sums are sent
   again beside another, so that address spells shapes. One of test_forced.c's exploring documents (TF_DOCS); it
   ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ABSENTARM_H
#define ENGINE_HOST_FIXTURE_ABSENTARM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ABSENTARM[] =
    "<!doctype html><html><body>"
    "<script>"
    "var absKo = {}; var absK = window.__tfAbsentKey; absKo[absK + ''] = 'str';"
    "fetch('/api/abskey?same=' + (absKo[absK] === 'str') + '&str=' + (absKo[String(absK)] === 'str') +"
    " '&tpl=' + (absKo[`${absK}`] === 'str') + '&other=' + (absKo[absK + '5'] === undefined));"
    "var absS = window.__tfAbsSum; fetch('/api/abssum?n=' + (0 + absS) + '&t=' + ('0' + absS));"
    "var absM = window.__tfMaybe; fetch('/api/absopt?w=' + (absM?.deep === undefined ? 'aoSHORT' : 'aoDEEP'));"
    "Object.prototype.toString.call(window.__tfAbsTag); fetch('/api/abstag?w=atRAN');"
    /* text() over a body built from one more unknown is a String in every world: no thenable arm. */
    "new Response(window.__tfBodyText).text().then(function (t) { fetch('/api/abstext?w=' + typeof t); });"
    "</script>"
    "<script>"
    "function absBoom(tag) { throw new Error('absBOOM' + tag); }"
    "if (window.__tfAbsentGate) { fetch('/api/abschosen'); absBoom('ARM'); }"
    " else { fetch('/api/absobserved'); absBoom('OBS'); }"
    "</script>"
    "<script>"
    "var trM = 'trNOW'; new Promise(function (r) { r(tfThenSrc); }).then("
    "function () { fetch('/api/tnrej?w=trFUL'); }, function () { fetch('/api/tnrej?w=' + trM); });"
    "Promise.resolve().then(function () { trM = 'trJOB'; });"
    "fetch('/api/abssumx?n=' + (0 + absS) + '&t=' + ('0' + absS) + '&k=' + tfSumHole);"
    "</script>"
    /* One iterator per sequence whose first `done` is an unknown: a spread, for-of, for-await and Promise.all
       each count the values they took, so each forks §7.4.7 IteratorComplete's ToBoolean; a `has` and a `set`
       trap returning an unknown fork §10.5.7 [[HasProperty]] ( propertyKey ) step 7 and §10.5.9 [[Set]]
       ( propertyKey, value, receiver ) step 7 the same way. */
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
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
