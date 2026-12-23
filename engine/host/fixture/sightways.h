/* The sight-ways document: one request two ways reach, each needing less of one thing. A click on the second button
   sends it where the page's injected state has three members set; a click on the first and then the second, where it has
   one. The first button's click alone sends nothing, and each button is heard once.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SIGHTWAYS_H
#define ENGINE_HOST_FIXTURE_SIGHTWAYS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SIGHTWAYS[] =
    "<!doctype html><html><body>"
    "<button id='swArm'>arm</button><button id='swGo'>go</button>"
    "<script>"
    "var sw = window.swFlags || {}, swArmed = false;"
    "document.getElementById('swArm').addEventListener('click', function swArmClick() { swArmed = true; }, { once: true });"
    "document.getElementById('swGo').addEventListener('click', function swGoClick() {"
    "  if (sw.on && (swArmed || (sw.p && sw.q))) fetch('/api/sw-go');"
    "}, { once: true });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
