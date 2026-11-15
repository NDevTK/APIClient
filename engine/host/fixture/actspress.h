/* THE ACTS-PRESS DOCUMENT: a person's click on a button is preceded by the press of the same pointer on it, so
   Pointer Events' handle native mouse down has fired `pointerdown` and `mousedown` at the button, and run the
   focusing steps on it, before handle native mouse click fires the click. `apBtn`'s click listener therefore
   always reads `apPressed` and `apFocused` true and reaches `/api/ap/click?p=true&f=true`; a click that no press
   preceded reaches `p=false` or `f=false`, which no person's click does.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ACTSPRESS_H
#define ENGINE_HOST_FIXTURE_ACTSPRESS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ACTSPRESS[] =
    "<!doctype html><html><body>"
    "<button id='apBtn'>go</button>"
    "<script>"
    "var apPressed = false, apFocused = false, apBtn = document.getElementById('apBtn');"
    "apBtn.addEventListener('pointerdown', function apDown() { apPressed = true; });"
    "apBtn.addEventListener('focus', function apFocus() { apFocused = true; });"
    "apBtn.addEventListener('click', function apClick() {"
    "  fetch('/api/ap/click?p=' + apPressed + '&f=' + apFocused);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
