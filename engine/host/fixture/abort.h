/* THE ABORT DOCUMENT: DOM §3.2's AbortSignal, its timeout and any(), and Fetch §5.4's dependent signal.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ABORT_H
#define ENGINE_HOST_FIXTURE_ABORT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ABORT[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var ac0c = new AbortController(); var ac0 = ac0c.signal;"
    "ac0.addEventListener({ toString: function(){ var n = 0; for (var i = 0; i < 500; i++) { n += i; } return 'abort'; } }, function(){ fetch('/api/idlcoerce?v=coerced'); });"   /* addEventListener's `type` is a Web IDL DOMString: the toString is the PAGE's code and has a loop in it, so the machine parks on step_tostring_run and resumes at the exact stage — and the listener is registered under the string that call RETURNED, which the abort below proves by firing it */
    "ac0c.abort();"
    "var ac = new AbortController(); ac.signal.addEventListener('abort', function(e){ fetch('/api/aborted?v=' + (e.isTrusted && e.type === 'abort' && e.target === ac.signal ? 'fired' : 'wrong')); }); ac.abort();"   /* the controller's signal is the REAL state machine: abort() reads [[Signal]] as an internal slot and fires `abort`, whose listener runs as its own task on this flow */
    "var tsig = AbortSignal.timeout({ valueOf: function(){ var n = 0; for (var i = 0; i < 2000; i++) { n += i; } return n; } });"   /* [EnforceRange] unsigned long long is ToNumber on the PAGE's object: the loop inside valueOf preempts, so the timeout machine must suspend and resume at the exact stage it parked on */
    "if (tsig.aborted) { fetch('/api/deadline?v=expired'); } else { fetch('/api/deadline?v=live'); }"   /* DOM §3.2: the timeout aborts in a task step 3 queues, so the task that built the signal reads it live */   /* THE responsive gate: a bundle routes, hosts assets and often bases its API on this, so both arms must be reached */   /* the desktop-vs-touch gate, the same shape over a numeric member */
    /* AbortSignal.any over a page iterator whose `next` loops, so the machine parks inside Web IDL §3.2.21.1
       step 3 and resumes; `tsig` is live in this task, so the dependent signal is too. `Symbol.iterator` is
       assigned rather than written as a computed key. */
    "var anyit = {}; anyit[Symbol.iterator] = function(){ var _k = 0;"
    "   return { next: function(){ var n = 0; for (var i = 0; i < 500; i++) { n += i; }"
    "     return _k++ === 0 ? { done: false, value: tsig } : { done: true, value: undefined }; } }; };"
    "var anyc = AbortSignal.any(anyit);"
    "if (anyc.aborted) { fetch('/api/anyiter?v=iterhot'); } else { fetch('/api/anyiter?v=itercold'); }"
    "</script>"
    /* Fetch §5.4 "Request class" step 30, "Set this's signal to the result of creating a dependent abort
       signal from signals, using AbortSignal and this's relevant realm", from the constructor over the live
       `tsig` declared in the first script. */
    "<script>"
    "var reqsig = new Request('/api/reqsig', { signal: tsig });"
    "if (reqsig.signal.aborted) { fetch('/api/reqsigfork?v=reqhot'); } else { fetch('/api/reqsigfork?v=reqcold'); }"
    "</script>"
    /* A timeout signal the page outlives. DOM §3.2 AbortSignal.timeout step 3's task signals abort with a new
       "TimeoutError" DOMException: the dependent signal takes the reason before the `abort` listener runs, the
       listener sees a trusted event at the signal, and the 50 ms timer, queued after the 5 ms one on the same
       timer task source, reads the signal aborted. Before that task the signal is live with an undefined
       reason. `tsfetch` passes a timeout to fetch() from a timer task. The fetch-message task's loop below
       carries the clock past both its 50 ms deadline and the reply's due point, and the timer task is raced
       against the landed reply's arrival (core/timing/event_loop.h's event_loop_race_arrival), so one arm
       answers and the other rejects with the signal's reason. */
    "<script>"
    "(function () {"
    " var ts = AbortSignal.timeout(5), ev = [];"
    " var dep = AbortSignal.any([new AbortController().signal, ts]);"
    " ts.addEventListener('abort', function (e) {"
    "  ev.push(e.type + '.' + e.isTrusted + '.' + (e.target === ts) + '.' + dep.aborted); });"
    " var before = (ts.aborted ? 'hot' : 'cold') + '.' + typeof ts.reason;"
    " setTimeout(function () {"
    "  var r = ts.reason, th;"
    "  try { ts.throwIfAborted(); th = 'none'; } catch (x) { th = x === r ? 'reason' : 'other'; }"
    "  fetch('/api/tsout?before=' + before + '&ab=' + ts.aborted"
    "   + '&rn=' + (r instanceof DOMException ? r.name : typeof r) + '&ev=' + (ev.join('-') || 'none')"
    "   + '&th=' + th + '&dep=' + (dep.reason === r));"
    " }, 50);"
    " setTimeout(function () {"
    "  fetch('/api/tsfetch', { signal: AbortSignal.timeout(50) }).then("
    "   function () { fetch('/api/tsfetched?v=reply'); }, function (x) { fetch('/api/tsfetched?v=' + x.name); });"
    " }, 0);"
    "})();"
    "</script>"
    /* A request whose signal the page aborts after its response arrived, as Apollo does once it has read its
       own copy. Fetch §5.6 "Fetch methods"' abort steps error the response's body only while it is readable,
       so a body the page finished reading stays read and one it had not started rejects with the signal's
       reason; Chrome 155 answers the same. The request is the page's either way, so both stay recorded. Each
       read is reported by whether it settled: the reply's bytes are unknown external input, so a test of their
       length would fork. `clone` is a clone taken at the answer, read after the abort. Fetch §2.2.4 "Bodies"'
       clone a body tees the stream and keeps out1 for the response; §5.6's abort errors only the response's
       own body, and Streams §4.9.1's ReadableByteStreamTee forwards to both branches only the source's
       error, so the clone reads every byte. Chrome 155 rejects it with an AbortError instead; the row follows
       the spec. */
    "<script>"
    "(async function () {"
    " var c = new AbortController();"
    " var r = await fetch('/api/apread', { method: 'POST', body: 'x', signal: c.signal });"
    " var k = r.clone(), own; try { await r.text(); own = 'read'; } catch (e) { own = e.name; } c.abort();"
    " var kv; try { await k.text(); kv = 'read'; } catch (e) { kv = e.name; }"
    " var c2 = new AbortController();"
    " var r2 = await fetch('/api/apunread', { method: 'POST', body: 'x', signal: c2.signal });"
    " c2.abort(); var late; try { await r2.text(); late = 'read'; } catch (e) { late = e.name; }"
    " fetch('/api/apabort?own=' + own + '&late=' + late + '&clone=' + kv);"
    "})();"
    "</script>"
    /* The same tee with the response unread at the abort: out1 is readable, so the abort errors it and the
       response's read rejects with the reason, while the clone's branch is untouched and reads. */
    "<script>"
    "(async function () {"
    " var c4 = new AbortController();"
    " var r4 = await fetch('/api/apteed', { method: 'POST', body: 'x', signal: c4.signal });"
    " var k4 = r4.clone(); c4.abort();"
    " var o4; try { await r4.text(); o4 = 'read'; } catch (e) { o4 = e.name; }"
    " var q4; try { await k4.text(); q4 = 'read'; } catch (e) { q4 = e.name; }"
    " fetch('/api/apteedab?own=' + o4 + '&clone=' + q4);"
    "})();"
    "</script>"
    /* XHR §3.5.6's timeout, on HTML §8.7's timer source. The zone declines a POST to /api/decl (the fixture's
       HTML_DECLINES rule), so the 1 ms send has a failure arm, `error` then `loadend`, and a waiting arm that
       nothing answers, where the task's loop moves the work clock past the timeout and it fires at the idle
       rung: `timeout` then `loadend`. The clock never jumps to a deadline while a reply is in flight
       (event_loop_may_advance): a 60 s timeout is raced against the answer's unknown arrival
       (event_loop_deadline_first), so the answer can win, `load` then `loadend`, and the timeout arm,
       `timeout` then `loadend`, is admitted.
       The 1 ms send's task queues the fetch-message task below last, so that task's long loop runs after
       this timeout has fired. */
    "<script>"
    "(function () {"
    " function watch(x, seen, path) {"
    "  ['timeout', 'load', 'error', 'abort'].forEach(function (t) {"
    "   x.addEventListener(t, function () { seen.push(t); }); });"
    "  x.addEventListener('loadend', function () { seen.push('loadend'); fetch(path + '?v=' + seen.join('-')); });"
    " }"
    " setTimeout(function () {"
    "  var t1 = new XMLHttpRequest(), e1 = []; t1.open('POST', '/api/decl/xatimeout'); t1.timeout = 1;"
    "  watch(t1, e1, '/api/xatimedout'); t1.send('t');"
    "  for (var i = 0; i < 60000; i++) {}"
    "  setTimeout(function () { window.xfmsgTask(); }, 0);"
    " }, 0);"
    " var t2 = new XMLHttpRequest(), e2 = []; t2.open('GET', '/api/xabeaten'); t2.timeout = 60000;"
    " watch(t2, e2, '/api/xabeat'); t2.send();"
    "})();"
    "</script>"
    /* Fetch §4.1 "Main fetch" queues processResponse when the response arrives, so a zero-delay timer queued
       after fetch() runs before the response settles the promise. */
    "<script>"
    "(function () {"
    " var seen = [];"
    " fetch('/api/xffetch').then(function () { seen.push('reply'); fetch('/api/xforder?v=' + seen.join('-')); });"
    " setTimeout(function () { seen.push('timer'); }, 0);"
    "})();"
    "</script>"
    /* XHR §3.5.6's asynchronous send() fetches in parallel, so its flow runs on: a zero-delay timer queued
       after send() runs before the send's `load`. §3.5.7 abort() and §3.5.1 open() reach the fetch controller
       the send set, on the line after it: abort() answers with its request error steps, open() ends the send
       with no event, and neither reply is delivered. */
    "<script>"
    "(function () {"
    " var x = new XMLHttpRequest(), seen = []; x.open('GET', '/api/xatimer');"
    " x.onload = function () { seen.push('load'); fetch('/api/xaorder?v=' + seen.join('-')); };"
    " x.send(); setTimeout(function () { seen.push('timer'); }, 0);"
    " var y = new XMLHttpRequest(), ev = []; y.open('GET', '/api/xaabort');"
    " ['abort', 'load', 'error', 'loadend'].forEach(function (t) {"
    "  y.addEventListener(t, function () { ev.push(t); }); });"
    " y.send(); y.abort();"
    " var z = new XMLHttpRequest(), zv = []; z.open('GET', '/api/xaopen');"
    " ['abort', 'load', 'error', 'loadend'].forEach(function (t) {"
    "  z.addEventListener(t, function () { zv.push(t); }); });"
    " z.send(); z.open('GET', '/api/xaopen2');"
    " setTimeout(function () {"
    "  fetch('/api/xaaborted?v=' + ev.join('-') + '&rs=' + y.readyState);"
    "  fetch('/api/xareopened?v=' + (zv.join('-') || 'none') + '&rs=' + z.readyState);"
    " }, 0);"
    "})();"
    "</script>"
    /* A fetch() reply is a networking task from its arrival, so a port message posted before the reply
       arrives runs first. The task (queued by the 1 ms timeout's task above) loops across slices so the host
       answers the fetch while it runs: `message-reply`, or `reply` in a timeline where a slice ended between
       fetch() and postMessage() and the answer arrived there. */
    "<script>"
    "window.xfmsgTask = function () {"
    " var mc = new MessageChannel(), order = [];"
    " mc.port1.onmessage = function () { order.push('message'); };"
    " fetch('/api/xfmsg').then(function () { order.push('reply'); fetch('/api/xfmorder?v=' + order.join('-')); });"
    " mc.port2.postMessage(0);"
    " for (var i = 0; i < 3000000; i++) {}"
    "};"
    "</script>"
    /* A request aborted while its reply is still owed: the abort runs on the line after the call, before the
       host can answer; the request was handed to the zone at the call, and the page sees an AbortError. */
    "<script>"
    "(async function () {"
    " var c3 = new AbortController(), p3 = fetch('/api/apcancel', { signal: c3.signal }); c3.abort();"
    " var v; try { await p3; v = 'resolved'; } catch (e) { v = e.name; }"
    " fetch('/api/apcancelled?v=' + v);"
    "})();"
    "</script>"
    /* An inserted script with `async` false is in the list of scripts that will execute in order as soon as
       possible (HTML §4.12.1.1), so it holds a row. Its fetch starts at its prepare (step 33) and its response
       is a networking task from its arrival (Fetch §4.1 "Main fetch"), so the 200 message tasks queued before the
       insertion all run before the script: `n` is 200. They outlast a slice, so the response lands while they
       are queued and the flow stands on the row with an answered reply behind older tasks. */
    "<script>"
    "(function () {"
    " var ch = new MessageChannel(), n = 0;"
    " ch.port1.onmessage = function () { for (var i = 0, s = 0; i < 300; i++) s += i; window.__xsn = ++n; };"
    " for (var k = 0; k < 200; k++) ch.port2.postMessage(k);"
    " var el = document.createElement('script'); el.async = false; el.src = '/chunk/xsrow.js';"
    " document.head.appendChild(el);"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
