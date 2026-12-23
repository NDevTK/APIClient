/* One sink a condition, each behind a check this visit does not pick: a fire states every condition it rests on, exactly.
   The first rests on none. The check of an unknown nothing read stands last, since either arm of it is a condition of
   all that follows. */
#ifndef ENGINE_HOST_FIXTURE_FIRECOND_H
#define ENGINE_HOST_FIXTURE_FIRECOND_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FIRECOND[] =
    "<!doctype html><html><body><script>"
    "var fcQ = new URLSearchParams(location.search);"
    "function fcRun(name) { var v = fcQ.get(name); if (v !== null) eval(v); }"
    "fcRun('plain');"
    "if (window.FC_STAFF) fcRun('absent');"
    "if (screen.width > 9000) fcRun('screen');"
    "if (location.hash.length > 3) fcRun('input');"
    "cookieStore.get('rootc').then(function fcHeld(c) { if (c && /^9/.test(c.value)) fcRun('held'); });"
    "if (fcQ.get('failed') !== null) fetch('/api/decl-failed', { method: 'PUT' }).catch(function () { fcRun('failed'); });"
    "if (fcQ.get('sent') !== null) fetch('/api/decl-sent', { method: 'PUT' }).then(function () { fcRun('sent'); });"
    "if (fcQ.get('unread') !== null && state.fcMode) fcRun('unread');"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
