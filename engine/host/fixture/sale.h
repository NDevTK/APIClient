/* The sale documents: a page that forks on `location.hash`, where one arm asks for a reply and reports the
   reply's length once it has it, and the other arm holds the thread for many quanta before it reports. At the
   payment whose bill first lists the owed request, test_forced.c's provider sells every member but the one
   switched in (tf_sale_act), so the member owing the request is relocated before its reply is written. The
   member's report is reached only if it returns within the session.
   `sale`: the arm against the example owes the request and the page's own run is busy. `saleown`: the page's own
   run owes it and the arm against the example is busy. `salectl`: `sale`'s shape with no act, the control.
   `salefloor`: `sale`'s shape, sold with the allocator placed at its floor (tf_floor_place), so the sale's own
   allocations are refused unless the sale funds them. `saleasync`: `sale`'s shape where the owing arm first
   settles a promise made before the fork, so its delta holds that promise's settlement and its resolving
   function's latch when it is sold, and its report reads the settled value. The other documents here are
   described at their constants. Each is one of test_forced.c's documents (TF_DOCS) and ends with the
   TF_CANVAS_INK it defines. */
#ifndef ENGINE_HOST_FIXTURE_SALE_H
#define ENGINE_HOST_FIXTURE_SALE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The busy arm's loop: enough work that the arm is switched in at several consecutive payments. */
#define TF_SALE_BUSY "var slN = 0; for (var slI = 0; slI < 200000; slI++) slN += slI & 1;"
/* A document whose act sells the page's own run opens with this: a world beside it that is busy too, so the thread is
   on that one at some payment, and the own run, which half of the thread keeps going, is there switched out in its
   loop (sale.c's TF_SALE_OWN). */
#define TF_SALE_OTHER                                                                                                  \
    "<script>if (location.hash === '#other') (function () { var n = 0; for (var i = 0; i < 400000; i++) n += i & 1; })();" \
    "</script>"

static const char HTML_SALE[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slForced = location.hash === '#owe';"
    "if (slForced) {"
    "  fetch('/api/sl-forced-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-forced-done?b=' + t.length); });"
    "} else {"
    TF_SALE_BUSY
    "  fetch('/api/sl-forced-busy?n=' + slN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_SALEFLOOR[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slFloor = location.hash === '#owe';"
    "if (slFloor) {"
    "  fetch('/api/sl-floor-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-floor-done?b=' + t.length); });"
    "} else {"
    TF_SALE_BUSY
    "  fetch('/api/sl-floor-busy?n=' + slN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_SALEOWN[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slOwn = location.hash === '#busy';"
    "if (slOwn) {"
    TF_SALE_BUSY
    "  fetch('/api/sl-own-busy?n=' + slN);"
    "} else {"
    "  fetch('/api/sl-own-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-own-done?b=' + t.length); });"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_SALEASYNC[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slaRes, slaP = new Promise(function (r) { slaRes = r; });"
    "var slAsync = location.hash === '#owe';"
    "if (slAsync) {"
    "  slaRes(7);"
    "  fetch('/api/sl-async-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { slaP.then(function (v) { fetch('/api/sl-async-done?b=' + t.length + '&v=' + v); }); });"
    "} else {"
    TF_SALE_BUSY
    "  fetch('/api/sl-async-busy?n=' + slN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where, at the act, a holder outside the sold member (test_forced.c's g_tf_keep) names the
   member's owed record, so its restore gives that record back rather than a copy of it. The owing member stays
   in its program past the act, so no fork shares the record before the sale, and its loop's names are a
   function's own, so the sale never lands inside a global name's lookup. */
static const char HTML_SALEKEEP[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slKeep = location.hash === '#owe';"
    "if (slKeep) {"
    "  fetch('/api/sl-keep-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-keep-done?b=' + t.length); });"
    "}"
    "var slBusy = (function () {" TF_SALE_BUSY " return slN; })();"
    "if (!slKeep) fetch('/api/sl-keep-busy?n=' + slBusy);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs in a constructor's body, so the member sold beside the owing
   one is parked in a heap frame whose continuation is the construct's record (CONT_CONSTRUCT). */
static const char HTML_SALECTOR[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "function SlCtor() {" TF_SALE_BUSY " this.n = slN; }"
    "var slCtorOwe = location.hash === '#owe';"
    "if (slCtorOwe) {"
    "  fetch('/api/sl-ctor-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-ctor-done?b=' + t.length); });"
    "} else {"
    "  var slC = new SlCtor();"
    "  fetch('/api/sl-ctor-busy?n=' + slC.n);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs inside a `try` in a function over its own locals, so the member
   sold beside the owing one holds the catch offset OP_catch pushed (JS_TAG_CATCH_OFFSET) among its frame's live
   values, and no global lookup the loop makes parks it on a property machine instead. */
static const char HTML_SALECATCH[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slCatchOwe = location.hash === '#owe';"
    "if (slCatchOwe) {"
    "  fetch('/api/sl-catch-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-catch-done?b=' + t.length); });"
    "} else {"
    "  (function () { var n = 0;"
    "    try { for (var i = 0; i < 200000; i++) n += i & 1; } catch (e) { n = -1; }"
    "    fetch('/api/sl-catch-busy?n=' + n); })();"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs in a promise executor reached through two Reflect.construct calls,
   the spelling of a transpiled class extending Promise (Babel's _wrapNativeSuper wrapper). The member sold beside
   the owing one stands in the executor's frame (CONT_PROMISE_EXEC, requested by the inner Reflect.construct
   machine) above the wrapper's body (CONT_CONSTRUCT, requested by the outer one). The wrapper builds its list
   rather than passing `arguments`, whose class has no writer and is not in grafana's shape. */
static const char HTML_SALEPEXEC[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "function SlWrap(ex) { return Reflect.construct(Promise, [ex], new.target); }"
    "SlWrap.prototype = Object.create(Promise.prototype);"
    "var slPexecOwe = location.hash === '#owe';"
    "if (slPexecOwe) {"
    "  fetch('/api/sl-pexec-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-pexec-done?b=' + t.length); });"
    "} else {"
    "  var slP = Reflect.construct(SlWrap, [function (res) { var n = 0;"
    "    for (var i = 0; i < 200000; i++) n += i & 1; res(n); }], SlWrap);"
    "  slP.then(function (n) { fetch('/api/sl-pexec-busy?n=' + n); });"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs in an async function's body before its first await, so the member
   sold beside the owing one stands in an async heap frame (TrampFrame.async_data) its script called. */
static const char HTML_SALEASYNCFN[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slAfOwe = location.hash === '#owe';"
    "if (slAfOwe) {"
    "  fetch('/api/sl-asyncfn-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-asyncfn-done?b=' + t.length); });"
    "} else {"
    "  (async function () { var n = 0;"
    "    for (var i = 0; i < 200000; i++) n += i & 1;"
    "    fetch('/api/sl-asyncfn-busy?n=' + n); })();"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm rests in JSON.parse, a step machine a promise reaction calls directly, so the
   member sold beside the owing one stands on a call-root base whose chain is the machine's anchor. */
static const char HTML_SALEROOT[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slRtOwe = location.hash === '#owe';"
    "if (slRtOwe) {"
    "  fetch('/api/sl-root-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-root-done?b=' + t.length); });"
    "} else {"
    "  var slRtT = '[' + '1,'.repeat(600000) + '1]', slRtN = 0;"
    "  Promise.resolve(slRtT).then(JSON.parse).then(function again(a) {"
    "    if (++slRtN < 10) return Promise.resolve(slRtT).then(JSON.parse).then(again);"
    "    fetch('/api/sl-root-busy?n=' + a.length); });"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs in a function of no parameters that Function.prototype.apply
   called with an empty list, so the member sold beside the owing one stands in a frame the apply pushed. */
static const char HTML_SALEAPPLY[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slApOwe = location.hash === '#owe';"
    "if (slApOwe) {"
    "  fetch('/api/sl-apply-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-apply-done?b=' + t.length); });"
    "} else {"
    "  (function () { var n = 0;"
    "    for (var i = 0; i < 200000; i++) n += i & 1;"
    "    fetch('/api/sl-apply-busy?n=' + n); }).apply(null, []);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs in an async body after its first await, so the member sold beside
   the owing one stands in the frame an await continuation pushed (do_async_resume_tramp) on the reaction's call
   root, whose callee is the continuation's resolving function. */
static const char HTML_SALEASYNCRES[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slArOwe = location.hash === '#owe';"
    "if (slArOwe) {"
    "  fetch('/api/sl-asyncres-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-asyncres-done?b=' + t.length); });"
    "} else {"
    "  (async function () { var n = 0; await null;"
    "    for (var i = 0; i < 200000; i++) n += i & 1;"
    "    fetch('/api/sl-asyncres-busy?n=' + n); })();"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs in an Array.prototype.find predicate that an
   Array.prototype.some callback called, so the member sold beside the owing one stands in a frame each of the
   two step machines waits on. */
static const char HTML_SALEFIND[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slFdOwe = location.hash === '#owe';"
    "if (slFdOwe) {"
    "  fetch('/api/sl-find-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-find-done?b=' + t.length); });"
    "} else {"
    "  [0].some(function () { return [0].find(function () { var n = 0;"
    "    for (var i = 0; i < 200000; i++) n += i & 1;"
    "    fetch('/api/sl-find-busy?n=' + n); return true; }) === 0; });"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm first writes a closure cell made before the fork, so the member sold beside
   the owing one holds that cell's entry in its delta head; its report reads the cell back. */
static const char HTML_SALECELL[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slClBump = (function () { var c = 0; return function () { return ++c; }; })();"
    "var slClOwe = location.hash === '#owe';"
    "if (slClOwe) {"
    "  fetch('/api/sl-cell-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-cell-done?b=' + t.length); });"
    "} else {"
    "  slClBump();"
    TF_SALE_BUSY
    "  fetch('/api/sl-cell-busy?n=' + slN + '&c=' + slClBump());"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm first resumes an async body suspended before the fork at an await, which it
   completes, so the member sold beside the owing one holds that await continuation's activation swap in its delta
   head (cow_capture_async_fork), its clone completed; its busy loop runs in a second script, and its report reads
   the body's write. */
static const char HTML_SALESWAP[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slSwGo, slSwGate = new Promise(function (r) { slSwGo = r; }), slSwS = 0;"
    "(async function () { await slSwGate; slSwS = 1; })();"
    "var slSwOwe = location.hash === '#owe';"
    "if (slSwOwe) {"
    "  fetch('/api/sl-swap-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-swap-done?b=' + t.length); });"
    "} else {"
    "  slSwGo();"
    "}"
    "</script>"
    "<script>"
    "if (!slSwOwe) {"
    TF_SALE_BUSY
    "  fetch('/api/sl-swap-busy?n=' + slN + '&s=' + slSwS);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs in an event listener dispatchEvent called, so the member sold
   beside the owing one stands in a frame the DOM §2.9 dispatch machine waits on. */
static const char HTML_SALEDISPATCH[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slDpOwe = location.hash === '#owe';"
    "if (slDpOwe) {"
    "  fetch('/api/sl-dispatch-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-dispatch-done?b=' + t.length); });"
    "} else {"
    "  var slDpT = new EventTarget();"
    "  slDpT.addEventListener('sl', function () { var n = 0;"
    "    for (var i = 0; i < 200000; i++) n += i & 1;"
    "    fetch('/api/sl-dispatch-busy?n=' + n); });"
    "  slDpT.dispatchEvent(new Event('sl'));"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* Eleven forks on `location.hash`, so up to 2048 arms, each owing one request and reporting once it has the reply.
   Its act (test_forced.c's tf_sale_many_act) sells every resident member but the one switched in at every payment
   that bills the owed request, so the pick ranges over thousands of written stubs. */
static const char HTML_SALEMANY[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slManyB = 0;"
    "for (var slManyI = 1; slManyI <= 11; slManyI++) if (location.hash.charCodeAt(slManyI) === 97) slManyB++;"
    "fetch('/api/sl-many-owed?b=' + slManyB).then(function (r) { return r.text(); })"
    "  .then(function (t) { fetch('/api/sl-many-done?b=' + slManyB + '&t=' + t.length); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `salemany`'s shape over six forks, where one wide string of TF_SALE_BIG_UNITS units is made before the forks
   and held by a global, and every arm then writes it to a second global and closes its continuation over it: each
   member sold holds, in its delta's head and in its chain, a string every other member shares. Its act
   (test_forced.c's tf_sale_big_act) sells every resident member but the one switched in at every payment that
   bills the owed request; each member reports the string's length. */
#define TF_SALE_BIG_UNITS 1048576
#define TF_SALE_BIG_TEXT(n) #n
#define TF_SALE_BIG_DIGITS(n) TF_SALE_BIG_TEXT(n)
static const char HTML_SALEBIG[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slBgS = '\\u4e00'.repeat(" TF_SALE_BIG_DIGITS(TF_SALE_BIG_UNITS) ");"
    "function slBgHold(s) { return function (t) { fetch('/api/sl-big-done?b=' + slBgB + '&n=' + s.length); }; }"
    "var slBgB = 0, slBgK;"
    "for (var slBgI = 1; slBgI <= 6; slBgI++) if (location.hash.charCodeAt(slBgI) === 97) slBgB++;"
    "slBgK = slBgS;"
    "fetch('/api/sl-big-owed?b=' + slBgB).then(function (r) { return r.text(); }).then(slBgHold(slBgS));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `salemany`'s shape over six forks, each arm owing /api/sl-rest-owed. Its act (test_forced.c's tf_sale_rest_act)
   sells every resident member but the one switched in at the first payment that bills the owed request, then
   composes the result document between steps with the allocator at its floor, as a host's first partial emission
   composes it at the RAM floor, and once more with the floor lifted. */
static const char HTML_SALEREST[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slRestB = 0;"
    "for (var slRestI = 1; slRestI <= 6; slRestI++) if (location.hash.charCodeAt(slRestI) === 97) slRestB++;"
    "fetch('/api/sl-rest-owed?b=' + slRestB).then(function (r) { return r.text(); })"
    "  .then(function (t) { fetch('/api/sl-rest-done?b=' + slRestB + '&t=' + t.length); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* One fork on `location.hash`, after which the arm taking it writes TF_SALE_HEAD_SLOTS distinct properties of an
   object made before the fork, so its delta's head holds an entry per property, far more than a page of them; a
   second fork then freezes that head into a segment both arms stand on. Each arm owes /api/sl-head-owed and, with
   the reply, reports how many of the properties it reads back. Its act (test_forced.c's tf_sale_head_act) reads the
   largest block any member's delta holds, then sells every member but the one switched in and moves their bytes
   and the segments only they stand on to the disk tier. */
#define TF_SALE_HEAD_SLOTS 20000
static const char HTML_SALEHEAD[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slHdO = {};"
    "if (location.hash.charCodeAt(1) === 97) {"
    "  for (var slHdI = 0; slHdI < " TF_SALE_BIG_DIGITS(TF_SALE_HEAD_SLOTS) "; slHdI++) slHdO['k' + slHdI] = slHdI;"
    "  var slHdB = location.hash.charCodeAt(2) === 97 ? 1 : 0;"
    "  fetch('/api/sl-head-owed?b=' + slHdB).then(function (r) { return r.text(); }).then(function (t) {"
    "    var n = 0;"
    "    for (var k in slHdO) n++;"
    "    fetch('/api/sl-head-done?b=' + slHdB + '&n=' + n);"
    "  });"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `salerest`'s shape over ten forks, so the frontier holds members past a page of pointers while every arm owes
   /api/cb-owed, beside a srcdoc iframe, the child realm the realm-holder census counts holders of. Its act
   (test_forced.c's tf_census_block_act) takes the order's census and the realm-holder census at each payment that
   bills the owed request and reads the largest single block each asked of the allocator. */
static const char HTML_CENSUSBLOCK[] =
    "<!doctype html><html><body>"
    "<iframe srcdoc='<p>cb</p>'></iframe>"
    "<script>"
    "var cbB = 0;"
    "for (var cbI = 1; cbI <= 10; cbI++) if (location.hash.charCodeAt(cbI) === 97) cbB++;"
    "fetch('/api/cb-owed?b=' + cbB).then(function (r) { return r.text(); })"
    "  .then(function (t) { fetch('/api/cb-done?b=' + cbB + '&t=' + t.length); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm first asks URLSearchParams.get(name) of a list parsed from the URL's query,
   made before the fork, whose answer is a fork (URL §6.2's name chain over an unknown string), so a member sold
   beside the owing one can rest at that ask in the IDL member's machine, at the top of its chain, its body
   state holding the name chain's supplied key; the busy loop follows the ask. */
static const char HTML_SALEUSP[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slUsP = new URLSearchParams(location.search);"
    "var slUsOwe = location.hash === '#owe';"
    "if (slUsOwe) {"
    "  fetch('/api/sl-usp-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-usp-done?b=' + t.length); });"
    "} else {"
    "  var slUsG = slUsP.get('q') === null ? 0 : 1;"
    TF_SALE_BUSY
    "  fetch('/api/sl-usp-busy?n=' + slN + '&g=' + slUsG);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs in the getOwnPropertyDescriptor trap of a Proxy, made before the
   fork, that an object spread reads (ECMA-262's CopyDataProperties), so the member sold beside the owing
   one stands in a frame the spread's machine waits on while it holds the source's key snapshot. */
static const char HTML_SALESPREAD[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slSpN = 0, slSpOwe = location.hash === '#owe';"
    "var slSpSrc = new Proxy({ a: 5 }, { getOwnPropertyDescriptor: function (t, k) {"
    "  for (var i = 0; i < 200000; i++) slSpN += i & 1;"
    "  return Reflect.getOwnPropertyDescriptor(t, k); } });"
    "if (slSpOwe) {"
    "  fetch('/api/sl-spread-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-spread-done?b=' + t.length); });"
    "} else {"
    "  var slSpO = { ...slSpSrc };"
    "  fetch('/api/sl-spread-busy?n=' + slSpN + '&a=' + slSpO.a);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's work is one object spread (ECMA-262's CopyDataProperties) of a source with
   many own data properties, made before the fork, so the member sold beside the owing one rests in a keyed read
   the spread's machine requested (the read's anchor at the top of its chain, the machine its requester), the
   machine's header holding that read's sub-sequence in flight. */
static const char HTML_SALECDP[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slCdS = {};"
    "for (var slCdI = 0; slCdI < 100000; slCdI++) slCdS['k' + slCdI] = slCdI & 1;"
    "var slCdOwe = location.hash === '#owe';"
    "if (slCdOwe) {"
    "  fetch('/api/sl-cdp-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-cdp-done?b=' + t.length); });"
    "} else {"
    "  var slCdO = { ...slCdS };"
    "  fetch('/api/sl-cdp-busy?a=' + slCdO.k99999 + '&b=' + slCdO.k99998);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm resolves a promise made before the fork (ECMA-262's CreateResolvingFunctions)
   with an object whose `then` getter holds the thread, so the member sold beside the owing one rests in the
   resolving function's machine at its step 2.f Get(resolution, "then"), the getter's frame above it. `then` reads
   undefined, so step 2.i fulfils with the object, which the report's reaction compares. */
static const char HTML_SALERF[] =
    "<!doctype html><html><body>"
    TF_SALE_OTHER
    "<script>"
    "var slRfR, slRfP = new Promise(function (r) { slRfR = r; });"
    "var slRfOwe = location.hash === '#owe';"
    "if (slRfOwe) {"
    "  fetch('/api/sl-rf-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-rf-done?b=' + t.length); });"
    "} else {"
    "  var slRfT = { get then() {" TF_SALE_BUSY " this.n = slN; return undefined; } };"
    "  slRfR(slRfT);"
    "  slRfP.then(function (v) { fetch('/api/sl-rf-busy?v=' + (v === slRfT) + '&n=' + v.n); });"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm first reads `localStorage` (HTML's Storage interface), so the member's Storage
   object is born in its own flow, stores an item in it, and reports the item after the busy loop. */
static const char HTML_SALESTORE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slStOwe = location.hash === '#owe';"
    "if (slStOwe) {"
    "  fetch('/api/sl-store-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-store-done?b=' + t.length); });"
    "} else {"
    "  var slStS = localStorage;"
    "  slStS.setItem('slk', 'slv');"
    TF_SALE_BUSY
    "  fetch('/api/sl-store-busy?n=' + slN + '&v=' + slStS.getItem('slk') + '&c=' + slStS.length);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's work runs inside the limit's valueOf that Iterator.prototype.take's ToNumber
   calls, over an iterator made before the fork whose `return` counts its closes, so the member sold beside the
   owing one rests in a machine whose argument coercion is in flight (ECMA-262's IfAbruptCloseIterator is owed if
   that coercion throws). The owing arm throws and catches once after its reply and reports the count its own
   world holds. */
static const char HTML_SALETAKE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slTkC = 0;"
    "var slTkIt = { next: function () { return { done: false, value: 7 }; },"
    "               return: function () { slTkC++; return {}; } };"
    "var slTkOwe = location.hash === '#owe';"
    "if (slTkOwe) {"
    "  fetch('/api/sl-take-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { try { null.x; } catch (e) {}"
    "                         fetch('/api/sl-take-done?b=' + t.length + '&c=' + slTkC); });"
    "} else {"
    "  var slTkH = Iterator.prototype.take.call(slTkIt, { valueOf: function () {"
    TF_SALE_BUSY
    "    return slN; } });"
    "  fetch('/api/sl-take-busy?v=' + slTkH.next().value + '&c=' + slTkC);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm first calls an async function that awaits a promise it made, still pending,
   and then holds the thread, so the member sold beside the owing one holds an activation suspended at its await
   (ECMA-262 §27.10.5.3 Await) that only the await continuation's two closures name, through the promise's
   reactions. Its loop ends by resolving the promise, which resumes the activation. */
static const char HTML_SALEAWAIT[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slAwOwe = location.hash === '#owe';"
    "if (slAwOwe) {"
    "  fetch('/api/sl-await-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-await-done?b=' + t.length); });"
    "} else {"
    "  var slAwR = null;"
    "  var slAwP = new Promise(function (r) { slAwR = r; });"
    "  (async function (k) { var v = await slAwP;"
    "    fetch('/api/sl-await-busy?v=' + (v + k) + '&n=' + slN); })(2);"
    TF_SALE_BUSY
    "  slAwR(5);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm's loop runs in the index-0 getter of an array the arm builds, which
   Array.prototype.indexOf reads, so the member sold beside the owing one stands in a frame the search's
   machine waits on. The getter closes over nothing of the frame that builds the array. */
static const char HTML_SALEINDEXOF[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slIxN = 0;"
    "var slIxOwe = location.hash === '#owe';"
    "if (slIxOwe) {"
    "  fetch('/api/sl-indexof-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-indexof-done?b=' + t.length); });"
    "} else {"
    "  (function () {"
    "    var a = [0, 5, 6];"
    "    Object.defineProperty(a, 0, { get: function () {"
    TF_SALE_BUSY
    "      slIxN = slN; return 4; } });"
    "    var r = a.indexOf(5);"
    "    fetch('/api/sl-indexof-busy?r=' + r + '&n=' + slIxN);"
    "  })();"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `saleusp`'s shape where the busy arm asks a URLSearchParams parsed from the query for its first key through
   Web IDL's pair iterator (§3.7.9.2's nextSteps), so the member sold beside the owing one may rest at that
   iterator's ask over unknown pairs. */
static const char HTML_SALEPAIRS[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slPrP = new URLSearchParams(location.search);"
    "var slPrOwe = location.hash === '#owe';"
    "if (slPrOwe) {"
    "  fetch('/api/sl-pairs-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-pairs-done?b=' + t.length); });"
    "} else {"
    "  var slPrG = slPrP.keys().next().done ? 0 : 1;"
    TF_SALE_BUSY
    "  fetch('/api/sl-pairs-busy?n=' + slN + '&g=' + slPrG);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `salepairs`' shape where the iterator's next is called by a for-of loop that destructures each pair, so the
   member sold beside the owing one may rest at the iterator's ask with the loop's [value, done] delivery as the
   machine's requester. */
static const char HTML_SALEPAIRSOF[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slPoP = new URLSearchParams(location.search);"
    "var slPoOwe = location.hash === '#owe';"
    "if (slPoOwe) {"
    "  fetch('/api/sl-pairsof-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-pairsof-done?b=' + t.length); });"
    "} else {"
    "  var slPoG = 0;"
    "  for (let [slPoK, slPoV] of slPoP.entries()) { slPoG = 1; break; }"
    TF_SALE_BUSY
    "  fetch('/api/sl-pairsof-busy?n=' + slN + '&g=' + slPoG);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape whose owed reply is delivered with the allocator at its floor (test_forced.c's tf_body_floor),
   built from the trusted zone's two halves as qjs_provide builds it, its body large enough to need memory the
   floor holds none of; the owing arm reports the length it read. */
static const char HTML_SALEBODY[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slBdOwe = location.hash === '#owe';"
    "if (slBdOwe) {"
    "  fetch('/api/sl-body-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-body-done?b=' + t.length); });"
    "} else {"
    TF_SALE_BUSY
    "  fetch('/api/sl-body-busy?n=' + slN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `salefloor`'s act over a member whose graph is wider than the sale's first block: the owing arm builds an array
   of distinct records after its fork, so its sale at the floor must write more than the block it gave back. */
static const char HTML_SALEWIDE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slWdOwe = location.hash === '#owe';"
    "if (slWdOwe) {"
    "  var slWd = [];"
    "  for (var slJ = 0; slJ < 150000; slJ++) slWd.push({ k: slJ, s: 'w' + slJ });"
    "  fetch('/api/sl-wide-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-wide-done?b=' + t.length + '&n=' + slWd.length); });"
    "} else {"
    TF_SALE_BUSY
    "  fetch('/api/sl-wide-busy?n=' + slN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `salefloor`'s act where every free chunk is taken (tf_floor_soak) before the sale of a member owing no reply, so
   that sale runs without its block, and a member owing one is sold with the floor lifted. Two arms create elements with
   attributes after their fork and then hold the thread, so an unfunded sale's release destroys created nodes and
   their attributes; one arm owes the request the act waits for after twice the busy loop, and the building arms
   run it three times after building, so the act finds the elements built and their arms owing nothing. The `#c`
   arm inserts a module script of SALE_UNF_STMTS statements, a row whose compile spans many quanta, so the act
   finds its compile parked and the member's sale drops it unfinished (dyn_body_unref). */
#define SALE_UNF_STMTS "1200000"
static const char HTML_SALEUNFUNDED[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slUnf = location.hash;"
    "if (slUnf === '#c') {"
    "  var slUnfM = document.createElement('script');"
    "  slUnfM.type = 'module';"
    "  slUnfM.textContent = 'var slQ = 0;' + 'slQ += 1;'.repeat(" SALE_UNF_STMTS ") +"
    "    \"fetch('/api/sl-unfunded-mod?q=' + slQ);\";"
    "  document.body.appendChild(slUnfM);"
    "} else if (slUnf === '#owe') {"
    TF_SALE_BUSY
    TF_SALE_BUSY
    "  fetch('/api/sl-unfunded-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-unfunded-done?b=' + t.length); });"
    "} else if (slUnf === '#a' || slUnf === '#b') {"
    "  var slUnfBox = document.createElement('div');"
    "  for (var slK = 0; slK < 3000; slK++) {"
    "    var slE = document.createElement('span');"
    "    slE.setAttribute('data-k', 'v' + slK);"
    "    slE.setAttribute('title', slUnf + slK);"
    "    slUnfBox.appendChild(slE);"
    "  }"
    "  document.body.appendChild(slUnfBox);"
    TF_SALE_BUSY
    TF_SALE_BUSY
    TF_SALE_BUSY
    "  fetch('/api/sl-unfunded-built?n=' + slUnfBox.childNodes.length + '&s=' + slN);"
    "} else {"
    TF_SALE_BUSY
    "  fetch('/api/sl-unfunded-busy?n=' + slN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm writes the document before its loop, appending an element it creates and
   setting an attribute on the body, so the member sold beside the owing one holds a DOM head (dom_cow.c) of a
   created node's link and a baseline element's attribute; its report reads both back. */
static const char HTML_SALEDOM[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slDmOwe = location.hash === '#owe';"
    "if (slDmOwe) {"
    "  fetch('/api/sl-dom-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-dom-done?b=' + t.length); });"
    "} else {"
    "  var slDmE = document.createElement('i');"
    "  document.body.appendChild(slDmE);"
    "  document.body.setAttribute('data-sl', 'dv');"
    TF_SALE_BUSY
    "  fetch('/api/sl-dom-busy?n=' + slN + '&a=' + document.body.getAttribute('data-sl') +"
    "        '&c=' + (slDmE.parentNode === document.body ? 1 : 0));"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `saledom`'s shape where the busy arm's write is a token added through the body's classList, so the member sold
   beside the owing one holds the DOMTokenList its own read built (an indexed-property object, idl_indexed.c) and
   the class attribute's entry in its DOM head; its report reads the list back by index and by identity. */
static const char HTML_SALETOKENS[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slTlOwe = location.hash === '#owe';"
    "if (slTlOwe) {"
    "  fetch('/api/sl-tokens-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-tokens-done?b=' + t.length); });"
    "} else {"
    "  var slTlL = document.body.classList;"
    "  slTlL.add('slt');"
    TF_SALE_BUSY
    "  fetch('/api/sl-tokens-busy?n=' + slN + '&l=' + slTlL.length + '&v=' + slTlL[0] +"
    "        '&s=' + (slTlL === document.body.classList ? 1 : 0));"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm mints a PerformanceMark before its loop (User Timing §2.1.1), so the member
   sold beside the owing one holds an entry of PERFORMANCE TIMELINE §3's record family born in its own flow; its
   report reads the entry's name, its detail and its brand back, and its navigation id against a mark minted
   after the restore (one Window, one current navigation id, in §2's range) and §3's default toJSON keys. The two
   worlds' performance entry buffers differ: User Timing §3.1 finds `slpm` in the restored member's (a measure
   from it starts where the mark does) and throws a SyntaxError in the owing world, forked before the mark. */
static const char HTML_SALEMARK[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slPmOwe = location.hash === '#owe';"
    "if (slPmOwe) {"
    "  fetch('/api/sl-mark-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { var h;"
    "      try { performance.measure('slpo', 'slpm'); h = 'found'; } catch (x) { h = x.name; }"
    "      fetch('/api/sl-mark-done?b=' + t.length + '&h=' + h); });"
    "} else {"
    "  var slPmE = performance.mark('slpm', { detail: 3 });"
    TF_SALE_BUSY
    "  var slPmI = slPmE.navigationId;"
    "  fetch('/api/sl-mark-busy?n=' + slN + '&m=' + slPmE.name + '&d=' + slPmE.detail +"
    "        '&k=' + (slPmE instanceof PerformanceMark ? 1 : 0) +"
    "        '&i=' + (slPmI === performance.mark('slpm2').navigationId && slPmI >= 100 && slPmI <= 10000 ? 1 : 0) +"
    "        '&j=' + Object.keys(slPmE.toJSON()).join('.') +"
    "        '&q=' + (performance.measure('slpq', 'slpm').startTime === slPmE.startTime ? 1 : 0));"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape where the busy arm opens a named popup before its loop (HTML §7.2.2.1 window open steps), so the
   member sold beside the owing one holds a WindowProxy born in its own flow, its navigable's record unmaterialized;
   its report reads the popup's `closed`, `name` and `opener` back, and asks the rules for choosing a navigable for
   the same name again, which answers the navigable the member held. */
static const char HTML_SALEWPROXY[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slWpOwe = location.hash === '#owe';"
    "if (slWpOwe) {"
    "  fetch('/api/sl-wproxy-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-wproxy-done?b=' + t.length); });"
    "} else {"
    "  var slWpW = open('', 'slwp');"
    TF_SALE_BUSY
    "  fetch('/api/sl-wproxy-busy?n=' + slN + '&c=' + (slWpW.closed ? 1 : 0) + '&m=' + slWpW.name +"
    "        '&o=' + (slWpW.opener === window ? 1 : 0) + '&s=' + (open('', 'slwp') === slWpW ? 1 : 0));"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `saleawait`'s shape where the promise the activation awaits is rejected before the busy loop, so the member
   sold beside the owing one holds the rejection's queued reaction job, whose handler is the await continuation's
   reject function alone, with the activation still suspended at its await; its report reads the caught reason. */
static const char HTML_SALEAWAITREJ[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slAjOwe = location.hash === '#owe';"
    "if (slAjOwe) {"
    "  fetch('/api/sl-awaitrej-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-awaitrej-done?b=' + t.length); });"
    "} else {"
    "  var slAjR = null;"
    "  var slAjP = new Promise(function (res, rej) { slAjR = rej; });"
    "  (async function (k) { try { await slAjP; } catch (e) {"
    "    fetch('/api/sl-awaitrej-busy?v=' + (e + k) + '&n=' + slN); } })(2);"
    "  slAjR(5);"
    TF_SALE_BUSY
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_SALECTL[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slCtl = location.hash === '#owe';"
    "if (slCtl) {"
    "  fetch('/api/sl-ctl-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/sl-ctl-done?b=' + t.length); });"
    "} else {"
    TF_SALE_BUSY
    "  fetch('/api/sl-ctl-busy?n=' + slN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `sale`'s shape inside a function the page never calls, so both arms are drives and the act sells the owing one:
   it is written like any member, and its report is reached only if its pick restores it, its call frame and its
   drive's claim state with it, within the session. */
static const char HTML_SALEDRIVE[] =
    "<!doctype html><html><body>"
    "<script>"
    "function slDrive(role) {"
    "  if (role === 'owe') {"
    "    fetch('/api/sl-drive-owed').then(function (r) { return r.text(); })"
    "      .then(function (t) { fetch('/api/sl-drive-done?b=' + t.length); });"
    "  } else {"
    TF_SALE_BUSY
    "    fetch('/api/sl-drive-busy?n=' + slN);"
    "  }"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* A sale run inside a flow's step, as the allocator's refusal edge runs one: the `#sell` arm calls the fixture's
   `sellInStep()` from its own code after one busy loop, which asks the edge until every other resident member is
   sold, while the other arm is still in its four busy loops; then each arm reports. */
static const char HTML_SALESTEP[] =
    "<!doctype html><html><body>"
    "<script>"
    "var slStp = location.hash === '#sell';"
    "if (slStp) {"
    TF_SALE_BUSY
    "  var slStpSold = sellInStep();"
    "  fetch('/api/sl-step-sold?n=' + slN + '&s=' + (slStpSold > 0 ? 1 : 0));"
    "} else {"
    TF_SALE_BUSY
    TF_SALE_BUSY
    TF_SALE_BUSY
    TF_SALE_BUSY
    "  fetch('/api/sl-step-other?n=' + slN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
