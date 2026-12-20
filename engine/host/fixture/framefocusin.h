/* THE FIRST-CLICK-ON-AN-INPUT FRAME DOCUMENT: rooted as a cross-origin child (its parent another instance's), whose
   exploring session re-executes a person's world whose one click lands on an input while focus is outside the
   frame. HTML §6.6.4's new focus chain then holds two entries this agent fires at, the input and the Document where
   the chain leaves the agent, and the focus update steps run step 4.1 (designate) and the `focus` event, then UI
   Events' `focusin`, for each entry in reverse order: the frame's Window gets `focus`, then the input is the
   focused area when its own `focus` runs.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRAMEFOCUSIN_H
#define ENGINE_HOST_FIXTURE_FRAMEFOCUSIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The input: the parse's fourth element (html, head, body first). */
static const char HTML_FRAMEFOCUSIN[] =
    "<!doctype html><html><body>"
    "<input id='ffiIn'>"
    "<script>"
    "function ffiState() {"
    "  var a = document.activeElement;"
    "  return 'ae=' + (a ? (a.id || a.tagName) : 'null') + '&hf=' + document.hasFocus();"
    "}"
    "document.getElementById('ffiIn').addEventListener('focus', function ffiFocus() {"
    "  fetch('/api/ffi-focus?' + ffiState());"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's click on the input as the person's world states it (`person.act`'s fields), after the document
   completed and due on no reply. */
#define TF_FRAMEFOCUSIN_IN \
    "click\t\tparse#4\t{\"clientX\":20,\"clientY\":10,\"screenX\":220,\"screenY\":110}\tnone\tcomplete"

#endif
