/* THE OPERATION-DUE DOCUMENT: a peer's cross-agent read of `length` is due a latency after its asking moment, and
   this document grows a child navigable on a timer before that point. Two peers ask once the page has armed its
   timer: one due at 0, which every timeline's clock has passed, and one due ahead of every timeline's clock and of
   the timer's deadline. A timeline takes each question when its reply clock reaches the due point, so the first
   answers the count before the timer ran and the second the count after it, as a performer behind the asker's
   moment does when it runs up to that moment before answering. Once the timer has run, a third peer asks with
   its due point at the clock the first two were asked at, behind every timeline that ran the timer: the state that
   receives it is the timeline's own before the timer, so it answers the count before the timer ran.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_OPDUE_H
#define ENGINE_HOST_FIXTURE_OPDUE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The timer's delay is 100 ms, so its deadline lies 10,000,000 units of work past the moment it was armed
   (core/timing/event_loop.h's EVENT_LOOP_WORK_PER_MS), well inside the late question's lead (TF_OPDUE_LEAD_WORK). */
static const char HTML_OPDUE[] =
    "<!doctype html><html><body>"
    "<script>"
    "setTimeout(function odGrow() {"
    "  document.body.appendChild(document.createElement('iframe'));"
    "  fetch('/api/od-grown');"
    "}, 100);"
    "fetch('/api/od-ready');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* How far past the furthest timeline's reply clock the late question is due: five times the timer's delay. */
#define TF_OPDUE_LEAD_WORK 50000000LL

#endif
