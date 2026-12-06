/* The port-transfer document: what a channel's other end receives across a MessagePort's transfer, in five
   cases, each reporting the data its receiving port got, in order, as `v=<case>-<data joined by '.'>`.
   `kept`: the kept end posts before, during and after the transfer. `both`: both ends are transferred
   (wpt/webmessaging/Channel_postMessage_with_transfer_entangled.any.js). `first`: both ends are transferred and
   the first receiver posts before the second lands. `close`: close() on the transferred object in flight.
   `out`: wpt/webmessaging/Channel_postMessage_with_transfer_outgoing_messages.any.js.
   Chrome for Testing 155.0.8059.84, headless, at https://x.test/: kept-before.transit.after, both-1.2.3,
   first-fromNew1, close-afterClose.later, out-First.Second.Third.Fourth.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PORTMOVE_H
#define ENGINE_HOST_FIXTURE_PORTMOVE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PORTMOVE[] =
    "<!doctype html><html><body>"
    "<script>"
    "function pmvReport(c, got) { fetch('/api/portmove?v=' + c + '-' + got.join('.')); }"
    "(function () {"
    "  var c1 = new MessageChannel(), c2 = new MessageChannel(), got = [];"
    "  c2.port2.onmessage = function (e) {"
    "    e.ports[0].onmessage = function (m) { got.push(m.data); if (got.length === 3) pmvReport('kept', got); };"
    "    c1.port2.postMessage('after');"
    "  };"
    "  c1.port2.postMessage('before');"
    "  c2.port1.postMessage('x', [c1.port1]);"
    "  c1.port2.postMessage('transit');"
    "})();"
    "(function () {"
    "  var c1 = new MessageChannel(), c2 = new MessageChannel(), got = [], sender, k = 0;"
    "  c1.port1.postMessage(1);"
    "  c2.port1.postMessage('t', [c1.port1]);"
    "  c2.port1.postMessage('t', [c1.port2]);"
    "  c2.port2.onmessage = function (e) {"
    "    if (k++ === 0) { sender = e.ports[0]; return; }"
    "    sender.postMessage(2);"
    "    e.ports[0].onmessage = function (m) { got.push(m.data); if (got.length === 3) pmvReport('both', got); };"
    "    sender.postMessage(3);"
    "  };"
    "})();"
    "(function () {"
    "  var c1 = new MessageChannel(), c2 = new MessageChannel(), c3 = new MessageChannel(), got = [];"
    "  c2.port2.onmessage = function (e) {"
    "    e.ports[0].postMessage('fromNew1');"
    "    c3.port1.postMessage('t', [c1.port2]);"
    "  };"
    "  c3.port2.onmessage = function (e) {"
    "    e.ports[0].onmessage = function (m) { got.push(m.data); pmvReport('first', got); };"
    "  };"
    "  c2.port1.postMessage('t', [c1.port1]);"
    "})();"
    "(function () {"
    "  var c1 = new MessageChannel(), c2 = new MessageChannel(), got = [];"
    "  c2.port2.onmessage = function (e) {"
    "    e.ports[0].onmessage = function (m) { got.push(m.data); if (got.length === 2) pmvReport('close', got); };"
    "    c1.port2.postMessage('later');"
    "  };"
    "  c2.port1.postMessage('x', [c1.port1]);"
    "  c1.port1.close();"
    "  c1.port2.postMessage('afterClose');"
    "})();"
    "(function () {"
    "  var c1 = new MessageChannel(), c2 = new MessageChannel(), c3 = new MessageChannel(), got = [];"
    "  c2.port2.onmessage = function (e) {"
    "    e.ports[0].postMessage('Second');"
    "    e.ports[0].postMessage('Third');"
    "    c3.port1.onmessage = function (e) { e.ports[0].postMessage('Fourth'); };"
    "    c3.port2.postMessage('2', e.ports);"
    "  };"
    "  c1.port1.postMessage('First');"
    "  c2.port1.postMessage('1', [c1.port1]);"
    "  c1.port2.onmessage = function (m) { got.push(m.data); if (got.length === 4) pmvReport('out', got); };"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
