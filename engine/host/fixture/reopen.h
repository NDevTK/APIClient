/* THE REOPENED DOCUMENT: a page its person opened, did nothing in and closed, parked and opened again. It holds an
   inline handler, whose drives leave and enter a drive row at moves that retire no work, and a message listener that
   evaluates what it is sent, whose proof searches replay. The person's world states its one act, the close, once the
   exploring session is under way, as the zone relays it when the window goes; so every path parked after it holds an act
   it has not taken, and engine/replaygate.mjs resumes them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REOPEN_H
#define ENGINE_HOST_FIXTURE_REOPEN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REOPEN[] =
    "<!doctype html><html><body>"
    "<p onclick=\"fetch('/api/ro-clicked')\">b</p>"
    "<script>addEventListener('message', function (e) { eval(e.data); });</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The scheduler events the exploring session has run when the person closes the page. */
#define TF_REOPEN_CLOSE_AT 60
#define TF_REOPEN_ACT "leave\t\twindow\t{\"closed\":true}\tnone\tcomplete"

#endif
