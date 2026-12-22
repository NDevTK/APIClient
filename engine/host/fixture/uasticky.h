/* The sticky-activation document: HTML §6.4.1 Data model's has sticky activation after an activation this engine
   performed. A save picker's settlement performs §6.4.2's activation notification steps (File System Access §3.4
   The showSaveFilePicker() method), and a timer whose timeout is the URL fragment's length then makes the event
   loop's clock unknown before the page reads `navigator.userActivation`. `hasBeenActive` answers true in every world that
   reached the read, and `isActive` forks over whether the transient activation duration has passed.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UASTICKY_H
#define ENGINE_HOST_FIXTURE_UASTICKY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UASTICKY[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  try { await showSaveFilePicker({ suggestedName: 'a.txt' }); }"
    "  catch (ex) { fetch('/api/uas-refused?e=' + ex.name); return; }"
    "  setTimeout(function () {"
    "    fetch('/api/uas-read?sticky=' + navigator.userActivation.hasBeenActive);"
    "    fetch('/api/uas-now?active=' + navigator.userActivation.isActive);"
    "  }, location.hash.length);"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
