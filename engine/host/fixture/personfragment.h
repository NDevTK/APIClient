/* THE PERSON-FRAGMENT DOCUMENT: the page moves its session history entry on a timer and fetches from its hashchange
   listener. The exploring session is told it re-executes the person's presented world (solver/act_replay.h), and an
   address the person entered, a fragment of the entry the timer makes, is relayed to it as that world stated it. The act
   waits on each path for that entry, and the hashchange it fires leads to a request that reads as the page's own
   (undriven).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONFRAGMENT_H
#define ENGINE_HOST_FIXTURE_PERSONFRAGMENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PERSONFRAGMENT[] =
    "<!doctype html><html><body>"
    "<script>"
    "addEventListener('hashchange', function pfOnHash(e) {"
    "  fetch('/api/pf-hash?to=' + location.hash.slice(1) + '&from=' + (e.oldURL ? new URL(e.oldURL).pathname : 'none'));"
    "});"
    "setTimeout(function () { history.pushState(null, '', '/pf-moved'); }, 5);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The address the person entered as the person's world states it (`person.act`'s fields), after the document completed,
   due on no reply. */
#define TF_PERSONFRAGMENT_ACT "fragment\t\twindow\t{\"url\":\"https://x.test/pf-moved#person\"}\tnone\tcomplete"

#endif
