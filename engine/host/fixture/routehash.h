/* A markup write of the fragment behind a setup that two values the page's state lacks let it leave out: the write is reached
   first on a path that takes one of them as present, and last on the visit's own, which alone rests on nothing. The fires on
   the first two are forced, and the search has to be won on the third.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_ROUTEHASH_H
#define ENGINE_HOST_FIXTURE_ROUTEHASH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ROUTEHASH[] =
    "<!doctype html><html><body><div id='rhOut'></div>"
    "<script>"
    "var rhN = 0;"
    "if (!window.__rhFast && !localStorage.getItem('rhSoon')) for (var rhI = 0; rhI < 60000; rhI++) rhN = (rhN + rhI) % 1000003;"
    "document.getElementById('rhOut').innerHTML = decodeURIComponent(location.hash.slice(1));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
