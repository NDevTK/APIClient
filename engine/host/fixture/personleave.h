/* THE PERSON-LEAVE DOCUMENT: `pagehide` and `visibilitychange` listeners beacon the visibility state. The exploring
   session is told it re-executes the person's presented world (solver/act_replay.h), and the person's navigation
   away is relayed to it; HTML §7.5.9's unload fires `pagehide` while the state is still "visible" and then runs
   §6.2's update the visibility state to "hidden", whose `visibilitychange` reads "hidden". The question is whether
   the two reads are two values of the state, each under its own identity. One of test_forced.c's exploring
   documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONLEAVE_H
#define ENGINE_HOST_FIXTURE_PERSONLEAVE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PERSONLEAVE[] =
    "<!doctype html><html><body>"
    "<script>"
    "addEventListener('pagehide', function plvOnHide() {"
    "  navigator.sendBeacon('/api/plv-hide?v=' + document.visibilityState);"
    "});"
    "document.addEventListener('visibilitychange', function plvOnChange() {"
    "  navigator.sendBeacon('/api/plv-change?v=' + document.visibilityState + '&h=' + document.hidden);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's navigation away as the person's world states it (`person.act`'s fields): after the document
   completed, due on no reply. */
#define TF_PERSONLEAVE_ACT "leave\t\twindow\t{\"closed\":false}\tnone\tcomplete"

#endif
