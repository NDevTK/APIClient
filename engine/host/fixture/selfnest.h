/* A page that puts itself in a frame, by the frame's `src` in one arm and by its Location in the other: the frame
   loads it, the frame inside that one is refused it and keeps its about:blank, and the documents around it load
   (Chrome 159.0.8154.112). Each level that runs says how deep it is.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SELFNEST_H
#define ENGINE_HOST_FIXTURE_SELFNEST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SELFNEST[] =
    "<!doctype html><html><body><iframe id=snF></iframe><script>"
    "var snD = 0, snBy = navigator.language === 'de' ? 'src' : 'loc', snW;"
    "for (snW = window; snW !== top; snW = snW.parent) snD++;"
    "fetch('/api/sn-' + snBy + '?d=' + snD);"
    "if (snBy === 'src') snF.src = location.origin + location.pathname + '#x';"
    "else frames[0].location.replace(location.origin + location.pathname);"
    "if (snD === 0) addEventListener('load', function () { var w = frames[0], at = [];"
    "  for (; w; w = w.frames[0]) at.push(w.location.protocol + (w.length ? w.document.readyState : ''));"
    "  fetch('/api/sn-end?w=' + at.join('.')); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
