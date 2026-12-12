/* THE PORT-DESTRUCTION DOCUMENT: a srcless <iframe> receives one end of its parent's MessageChannel by transfer,
   and the parent keeps the port that arrived. After a fork on an attacker-chosen fragment, arm `a` removes the
   frame and arm `b` keeps it; each then posts through the frame's port twice, before and after the removal
   point, and the parent's port reports each message it receives as `v=<arm>-<data>`, and each post after the
   removal point as `v=<arm>-posted`. Chrome for Testing 155.0.8059.84, headless, at https://x.test/: a-before,
   a-posted, b-before, b-posted, b-after, and no a-after, because the destruction of the frame's Document
   disentangles its ports. The channel and the transfer precede the fork, so arm `a`'s disentangle is a write to
   records both arms share, and arm `b` still receiving `after` is the row that it stayed arm `a`'s.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COWPORT_H
#define ENGINE_HOST_FIXTURE_COWPORT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COWPORT[] =
    "<!doctype html><html><body>"
    "<iframe id='cpf'></iframe>"
    "<script>"
    "var cpFrame = document.getElementById('cpf'), cpWin = cpFrame.contentWindow, cpRecv = null, cpArm = '';"
    "var cpChan = new MessageChannel();"
    "cpFrame.contentDocument.body;"
    "cpChan.port1.onmessage = function (m) { fetch('/api/cowport?v=' + cpArm + '-' + m.data); };"
    "cpWin.addEventListener('message', function (e) { cpRecv = e.ports[0]; });"
    "cpWin.postMessage('t', '*', [cpChan.port2]);"
    "setTimeout(function () {"
    "  cpArm = location.hash === '#a' ? 'a' : 'b';"
    "  cpRecv.postMessage('before');"
    "  setTimeout(function () {"
    "    if (cpArm === 'a') cpFrame.remove();"
    "    setTimeout(function () {"
    "      setTimeout(function () {"
    "        setTimeout(function () {"
    "          cpRecv.postMessage('after');"
    "          fetch('/api/cowport?v=' + cpArm + '-posted');"
    "        }, 0);"
    "      }, 0);"
    "    }, 0);"
    "  }, 0);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
