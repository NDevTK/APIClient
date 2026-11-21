/* THE ATTRIBUTE-GENERATION DOCUMENT: a live getElementsByClassName collection whose length is read before a fork
   on an attacker-chosen fragment, so its index cache is filled at one attribute generation. Each arm gives its
   own <p> the class, reads the length (advancing the generation and refilling the cache), and two tasks later
   reads the collection's length and first member. Each arm writes before it asks, so in any order of the two arms
   one asks after the other advanced the generation, and a cache or a generation that is not the asking flow's
   answers the other arm's member there.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COWATTRGEN_H
#define ENGINE_HOST_FIXTURE_COWATTRGEN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COWATTRGEN[] =
    "<!doctype html><html><body>"
    "<p id='gka'></p><p id='gkb'></p>"
    "<script>"
    "var gkColl = document.getElementsByClassName('gk'), gkBefore = gkColl.length;"
    "var gkArm = location.hash === '#a' ? 'a' : 'b';"
    "document.getElementById('gk' + gkArm).className = 'gk';"
    "var gkOwn = gkColl.length;"
    "setTimeout(function () {"
    "  setTimeout(function () {"
    "    fetch('/api/cowattrgen?v=' + gkArm + '-' + gkBefore + gkOwn + gkColl.length + '-' + (gkColl[0] ? gkColl[0].id : 'none'));"
    "  }, 0);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
