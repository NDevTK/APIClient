/* The paced message document: a peer posts to a page whose only timer is 30 s away, in an instance whose clock the host
   paces, while its frontier rests for the timer. The message is here once it is posted, so its task runs while real
   time still stands before the timer; the second message is due past the timer's deadline, so it waits for real time to
   reach the timer. The first message's listener forks, and each world tells the second message what it took.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PACEDMESSAGE_H
#define ENGINE_HOST_FIXTURE_PACEDMESSAGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The dues of the two messages past the furthest reply clock when they are posted: 1 ms and 40 s of the event loop's
   clock (core/timing/event_loop.h's EVENT_LOOP_WORK_PER_MS). */
#define TF_PACEDMESSAGE_NEAR_WORK 100000LL
#define TF_PACEDMESSAGE_FAR_WORK 4000000000LL

static const char HTML_PACEDMESSAGE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var pmSeen = 0, pmArm = '';"
    "addEventListener('message', function () {"
    "  if (++pmSeen === 1) { pmArm = location.hash.length > 2 ? 'long' : 'short'; fetch('/api/pm-near?arm=' + pmArm); }"
    "  else fetch('/api/pm-far?arm=' + pmArm);"
    "});"
    "setTimeout(function () { fetch('/api/pm-timer?seen=' + pmSeen); }, 30000);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
