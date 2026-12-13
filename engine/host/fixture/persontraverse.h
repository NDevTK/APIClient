/* THE PERSON-TRAVERSE DOCUMENT: the page pushes a second session history entry and fetches from its popstate
   listener with the entry's state. The exploring session is told it re-executes the person's presented world
   (solver/act_replay.h), and the person's back button is relayed to it as that world stated it; the question is
   whether the forking session performs the person's traversal, so the popstate its traversal fires leads to a
   request that reads as the page's own (undriven), where the tool's listener act calls the listener with no event
   state and reads driven.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONTRAVERSE_H
#define ENGINE_HOST_FIXTURE_PERSONTRAVERSE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PERSONTRAVERSE[] =
    "<!doctype html><html><body>"
    "<script>"
    "history.replaceState({ptAt: 'first'}, '');"
    "history.pushState({ptAt: 'second'}, '', '#ptSecond');"
    "addEventListener('popstate', function ptOnPop(e) {"
    "  fetch('/api/pt-popped?at=' + (e.state && e.state.ptAt));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's back button as the person's world states it (`person.act`'s fields): a traversal by -1 of the
   window, after the document completed, due on no reply. */
#define TF_PERSONTRAVERSE_ACT "traverse\t\twindow\t{\"delta\":-1}\tnone\tcomplete"

#endif
