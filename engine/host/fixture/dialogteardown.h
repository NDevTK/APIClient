/* The dialog-teardown document: requestClose() on a modal dialog whose `cancel` listener never returns, so the
   flow is parked inside HTML §4.11.4's request to close the dialog, between step 4's latch and step 8's clear,
   when the session ends and tears it down.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DIALOGTEARDOWN_H
#define ENGINE_HOST_FIXTURE_DIALOGTEARDOWN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DIALOGTEARDOWN[] =
    "<!doctype html><html><body>"
    "<dialog id='dtDialog'>dtBody</dialog>"
    "<script>"
    "var dtDialog = document.getElementById('dtDialog');"
    "dtDialog.addEventListener('cancel', function dtOnCancel() {"
    "  fetch('/api/dt-cancel');"
    "  for (var dtI = 0; ; dtI++) {}"
    "});"
    "dtDialog.showModal();"
    "dtDialog.requestClose();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
