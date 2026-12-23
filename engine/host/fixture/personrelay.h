/* THE PERSON-RELAY DOCUMENT: a button whose click listener fetches with the click's clientX. The exploring session
   is told it re-executes the person's presented world (solver/act_replay.h), and the person's click on the button
   at a recorded point is relayed to it as that world stated it; the question is whether the forking session
   performs the person's act, so its request reads as the page's own (undriven) and carries the recorded point,
   where the tool's listener act clicks at point 0 and reads driven. At the person's point the listener writes the fragment
   into markup, so its proof takes the person's click, which it has to state.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONRELAY_H
#define ENGINE_HOST_FIXTURE_PERSONRELAY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif
#include "fixture/person_click.h"

/* The button is the parse's fourth element (html, head, body, button), so the relayed act names it `parse#4`. */
static const char HTML_PERSONRELAY[] =
    "<!doctype html><html><body>"
    "<button id='prButton'>prBody</button><div id='prOut'></div>"
    "<script>"
    "document.getElementById('prButton').addEventListener('click', function prOnClick(e) {"
    "  fetch('/api/pr-clicked?x=' + e.clientX);"
    "  if (e.clientX === 7) document.getElementById('prOut').innerHTML = decodeURIComponent(location.hash.slice(1));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's click on the button as the person's world states it (`person.act`'s fields): after the document
   completed, due on no reply. */
#define TF_PERSONRELAY_ACTS TF_PERSON_CLICK("parse#4", "7", "9", "7", "9", "1", "2")

#endif
