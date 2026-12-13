/* THE RXLEGACY DOCUMENT: RegExp's legacy statics (proposal-regexp-legacy-features) as Chrome for Testing
   155.0.8059.84 answers them, which is where Chrome and the proposal differ on what a page observes: "" before
   any match where the proposal throws, a subclass's match read back where the proposal invalidates, no receiver
   check on any getter or on `input`'s setter, and a setter that ignores its value on every other static. The last
   row is per-world isolation: each arm of a fork matches its own regexp, waits on a reply, and reads RegExp.$1,
   which must be its own match in every world, since the statics are the realm's and every flow writes them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_RXLEGACY_H
#define ENGINE_HOST_FIXTURE_RXLEGACY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_RXLEGACY[] =
    "<!doctype html><html><body>"
    "<script>"
    "fetch('/api/rx-initial?v=e' + RegExp.$1 + '.' + RegExp.lastMatch + '.' + RegExp.input);"
    "/a(b)/.exec('xab');"
    "fetch('/api/rx-exec?v=' + RegExp.$1 + '-' + RegExp.lastMatch + '-' + RegExp.input);"
    "RegExp.input = 'set';"
    "fetch('/api/rx-input?v=' + RegExp.input + '-' + RegExp.$_);"
    "class RxSub extends RegExp {}"
    "new RxSub('c(d)').exec('cd');"
    "var rxS; try { rxS = RegExp.$1; } catch (e) { rxS = 'throws-' + e.name; }"
    "fetch('/api/rx-subclass?v=' + rxS);"
    "/x(a)(b)y/.exec('-xaby-');"
    "var rxD = Object.getOwnPropertyDescriptor(RegExp, '$1');"
    "var rxW = (function () { 'use strict'; RegExp.$1 = 'Z'; RegExp.lastMatch = 'Z'; return RegExp.$1 + RegExp.lastMatch; })();"
    "fetch('/api/rx-setter?v=' + typeof rxD.set + '-' + rxD.set.name.replace(' ', '_') + '-' + rxD.set.length + '-' + rxW);"
    "var rxI = Object.getOwnPropertyDescriptor(RegExp, 'input');"
    "var rxR = rxD.get.call({}) + rxD.get.call(RxSub) + rxD.get.call(1);"
    "rxI.set.call({}, 'O'); rxR += RegExp.input; rxI.set.call(RxSub, 7); rxR += RegExp.$_;"
    "fetch('/api/rx-recv?v=' + rxR);"
    "(async function () {"
    "  var m = location.hash === '#rxq' ? /q(r)/.exec('qr') : /s(t)/.exec('st');"
    "  await fetch('/api/rx-wait');"
    "  fetch('/api/rx-iso?v=' + RegExp.$1 + '-' + m[1]);"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
