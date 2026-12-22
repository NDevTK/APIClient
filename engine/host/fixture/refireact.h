/* THE RE-FIRE-OF-RECORDED-ACTS DOCUMENT: the decoded fragment reaches its markup write only in the button's click
   listener, only for a click at the person's recorded point (the tool's listener act clicks at 0), and only where the
   page read sticky activation true at its load. The exploring session re-executes the person's presented world and the
   person's click is relayed to it, so the fired path's recipe holds, among its `A` entries, the tool's activation at
   the sticky question and after it the person's click, and no `Q` entry, since the activation entails the question's
   answer. Once its search fires, the host asks one re-fire under a session marker, and a fresh instance re-fires the
   recipe (`--refire-recipe`); each member performs the recipe's acts from the recipe (the activation as HTML §6.4.2's
   notification at the page's read, the click by solver/engine.c's engine_replayed_act) and fires on its path, its
   sticky question forking nothing. A chain of timers keeps the frontier from
   draining in the step that fires, since the host asks between steps. One of test_forced.c's exploring documents (its
   TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFIREACT_H
#define ENGINE_HOST_FIXTURE_REFIREACT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The button is the parse's fourth element (html, head, body, button), so the relayed act names it `parse#4`. */
static const char HTML_REFIREACT[] =
    "<!doctype html><html><body>"
    "<button id='rfaButton'>rfaBody</button><div id='rfaOut'></div>"
    "<script>"
    "var rfaFrag = decodeURIComponent(location.hash.slice(1));"
    "var rfaActive = navigator.userActivation.hasBeenActive;"
    "document.getElementById('rfaButton').addEventListener('click', function rfaOnClick(e) {"
    " if (rfaActive && e.clientX === 7) document.getElementById('rfaOut').innerHTML = rfaFrag; });"
    "var rfaTicks = 0;"
    "(function rfaTick() { if (++rfaTicks < 2000) setTimeout(rfaTick, 0); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's click on the button as the person's world states it (`person.act`'s fields): after the document
   completed, due on no reply. */
#define TF_REFIREACT_ACT \
    "click\t\tparse#4\t{\"clientX\":7,\"clientY\":9,\"screenX\":7,\"screenY\":9}\tnone\tcomplete"

#endif
