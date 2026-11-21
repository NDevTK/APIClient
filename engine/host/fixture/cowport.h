/* THE PORT-REGISTRY DOCUMENT: a srcless <iframe> whose realm is materialized before a fork on an attacker-chosen
   fragment. Arm `a` constructs a MessageChannel from the frame's realm and holds it; arm `b` waits two tasks and
   removes the frame, whose Document's destruction counts the live ports of the frame's realm. Arm `a` makes its
   port in its first task, so in either order of the two arms a destruction that counts a sibling's port runs
   after one exists, and a port count that is not the asking timeline's answers arm `a`'s port in arm `b`.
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
    "var cpFrame = document.getElementById('cpf'), cpWin = cpFrame.contentWindow, cpHeld = null;"
    "cpFrame.contentDocument.body;"
    "if (location.hash === '#a') {"
    "  cpHeld = new cpWin.MessageChannel();"
    "  fetch('/api/cowport?v=a-' + (cpHeld.port1 instanceof cpWin.MessagePort));"
    "} else {"
    "  setTimeout(function () {"
    "    setTimeout(function () {"
    "      cpFrame.remove();"
    "      setTimeout(function () { fetch('/api/cowport?v=b-' + (cpFrame.contentWindow === null)); }, 0);"
    "    }, 0);"
    "  }, 0);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
