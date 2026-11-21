/* THE WRAPPER-REALM DOCUMENT: a srcless <iframe> whose realm is materialized before a fork on an attacker-chosen
   fragment, and two parsed <div>s each holding a <span> no script has wrapped. Each arm moves its own <div> into
   the frame's document and wraps its <span> there, and two tasks later wraps the other arm's <span>, which in this
   arm never left the top document. A node's wrapper takes the realm of the document it was created in, so both
   spans answer the top realm in both arms, while the frame's own body answers the frame's realm (the control that
   the two realms are told apart). Each arm wraps before it asks, so in any order of the two arms one asks after
   the other wrapped, and a wrapper table whose realm one flow's move decided answers the frame's realm there.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COWWRAP_H
#define ENGINE_HOST_FIXTURE_COWWRAP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COWWRAP[] =
    "<!doctype html><html><body>"
    "<iframe id='cwf'></iframe>"
    "<div id='cwpa'><span id='cwca'></span></div><div id='cwpb'><span id='cwcb'></span></div>"
    "<script>"
    "var cwFrame = document.getElementById('cwf'), cwDoc = cwFrame.contentDocument, cwWin = cwFrame.contentWindow;"
    "var cwArm = location.hash === '#a' ? 'a' : 'b', cwOther = cwArm === 'a' ? 'b' : 'a';"
    "cwDoc.body.appendChild(document.getElementById('cwp' + cwArm));"
    "var cwMineTop = cwDoc.body.lastChild.firstChild instanceof HTMLElement;"
    "setTimeout(function () {"
    "  setTimeout(function () {"
    "    var theirs = document.getElementById('cwc' + cwOther);"
    "    fetch('/api/cowwrap?v=' + cwArm + '-' + cwMineTop + '-' + (theirs instanceof HTMLElement) + '-' +"
    "          (cwDoc.body instanceof cwWin.HTMLElement) + '-' + (document.getElementById('cwcz') === null));"
    "  }, 0);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
