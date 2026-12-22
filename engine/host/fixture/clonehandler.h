/* Handlers that content attributes give a cloned element, and the submission of a form with no `action`. The values are
   Chrome 159.0.8154.112's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CLONEHANDLER_H
#define ENGINE_HOST_FIXTURE_CLONEHANDLER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CLONEHANDLER[] =
    "<!doctype html><html><body>"
    "<template id='chT'><div><button onclick=\"chSay('row' + this.value)\" value='1'>r</button></div></template>"
    "<b id='chB' onclick=\"chSay('kept')\">b</b>"
    "<form id='chF' target='chFrame'><input name='q' value='v'></form><iframe name='chFrame'></iframe>"
    "<script>"
    "var chLog = []; function chSay(s) { chLog.push(s); }"
    "var chRow = chT.content.cloneNode(true).firstChild.firstChild, chCopy = document.importNode(chT.content, true);"
    /* A template's contents have no scripting. The clone's handler waits for the document, and is lost where it was
       asked for before. */
    "var chLost = chT.content.cloneNode(true).firstChild.firstChild; chLost.click();"
    "document.body.append(chRow, chLost); chLost.click();"
    "chRow.value = 2; chRow.click(); chCopy.querySelector('button').click();"
    "fetch('/api/ch/clone?l=' + chLog.join('_') + '_' + typeof chRow.onclick); chLog = [];"
    /* One world changes the original's attribute; the clone made before keeps its own. */
    "var chOld = chB.cloneNode(true);"
    "if (location.hash.length > 3) chB.setAttribute('onclick', \"chSay('changed')\");"
    "setTimeout(function () { chOld.click(); chB.click(); fetch('/api/ch/world?l=' + chLog.join('_')); chF.requestSubmit(); }, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
