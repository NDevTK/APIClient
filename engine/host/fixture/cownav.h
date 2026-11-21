/* THE NAVIGABLE-REGISTRY DOCUMENT: after a fork on an attacker-chosen fragment each arm creates a srcless <iframe>
   at the same point of its history, so the two frames' Documents carry one name, and marks its frame's body with
   its own arm. Two tasks later each reads `frames[0]`'s body back, the lookup of a navigable by its document, and
   asks for a second frame no arm made. Each arm marks before it asks, so in any order of the two arms one asks
   after the other marked, and a navigable table that is not filtered by the asking timeline answers the other
   arm's mark there.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COWNAV_H
#define ENGINE_HOST_FIXTURE_COWNAV_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COWNAV[] =
    "<!doctype html><html><body>"
    "<script>"
    "var cnArm = location.hash === '#a' ? 'a' : 'b';"
    "var cnFrame = document.body.appendChild(document.createElement('iframe'));"
    "cnFrame.contentDocument.body.id = 'cn' + cnArm;"
    "setTimeout(function () {"
    "  setTimeout(function () {"
    "    fetch('/api/cownav?v=' + cnArm + '-' + frames[0].document.body.id + '-' + (frames[1] === undefined));"
    "  }, 0);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
