/* The document of the live ranges' and iterators' sets (core/dom/live_set.h): after a fork on an attacker-chosen fragment each arm creates a Range whose
   start is offset 2 in a container both arms share, then parks on a reply, removes the container's first child
   (DOM §5.6 "Interface Range"'s live range pre-remove steps move its own range to 1), parks again and reports its
   range's start offset. Both arms create before either removes, since each parks between the two, so a live-range table that
   is not filtered by the asking timeline moves an arm's range by its sibling's removal too and it reports 0. Each arm
   makes a NodeIterator resting on a second container's child the same way, and only arm `a` removes that child, so arm
   `b`'s iterator still rests on it (DOM §6.1 "Interface NodeIterator"'s pre-remove steps).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COWRANGE_H
#define ENGINE_HOST_FIXTURE_COWRANGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COWRANGE[] =
    "<!doctype html><html><body>"
    "<div id=crBox><i></i><i></i><i></i></div><div id=crWalk><b></b></div>"
    "<script>"
    "var crArm = location.hash === '#a' ? 'a' : 'b';"
    "(async function () {"
    "  var box = document.getElementById('crBox'), r = document.createRange();"
    "  var walk = document.getElementById('crWalk'), w = document.createNodeIterator(walk);"
    "  r.setStart(box, 2); w.nextNode(); w.nextNode();"
    "  await fetch('/api/cowrange/made?arm=' + crArm);"
    "  box.removeChild(box.firstChild); if (crArm === 'a') walk.firstChild.remove();"
    "  await fetch('/api/cowrange/removed?arm=' + crArm);"
    "  fetch('/api/cowrange?v=' + crArm + '-' + r.startOffset + '-' + box.childNodes.length +"
    "        '&w=' + crArm + '-' + w.referenceNode.nodeName);"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
