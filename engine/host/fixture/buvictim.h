/* The unload prompt in a solving world: a document whose `beforeunload` listener cancels and whose `pagehide` beacons.
   The person's quit and close are relayed to the exploring session (solver/act_replay.h): the quit runs §7.4.2.4's
   check and the close §7.3.1.6's definitely close step 3. Sticky activation is unknown, so the world where the victim has interacted reaches the
   prompt, which the tool answers for the victim on two arms: Leave unloads the document, Cancel keeps it. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_BUVICTIM_H
#define ENGINE_HOST_FIXTURE_BUVICTIM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BUVICTIM[] =
    "<!doctype html><html><body>"
    "<script>"
    "addEventListener('beforeunload', function buvOnBefore(e) {"
    "  navigator.sendBeacon('/api/buv-before');"
    "  e.preventDefault();"
    "});"
    "addEventListener('pagehide', function buvOnHide(e) {"
    "  navigator.sendBeacon('/api/buv-hide?t=' + e.type + '&a=' + navigator.userActivation.hasBeenActive);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's request to close the browser and the close that follows its check, as the person's world states them
   (`person.act`'s fields): after the document completed, so HTML §7.5.9's page showing is true and its unload fires
   pagehide; due on no reply. */
#define TF_BUVICTIM_QUIT "quit\t\twindow\t{}\tnone\tcomplete"
#define TF_BUVICTIM_ACT  "leave\t\twindow\t{\"closed\":true}\tnone\tcomplete"

#endif
