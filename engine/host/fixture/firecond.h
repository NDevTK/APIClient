/* One sink a condition, each behind a check this visit does not pick: a fire states every condition it rests on, exactly.
   The first rests on none. One parameter picks the sink, so that no path meets two of the conditions. */
#ifndef ENGINE_HOST_FIXTURE_FIRECOND_H
#define ENGINE_HOST_FIXTURE_FIRECOND_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FIRECOND[] =
    "<!doctype html><html><body><script>"
    "var fcQ = new URLSearchParams(location.search);"
    "function fcRun(name) { var v = fcQ.get(name); if (v !== null) eval(v); }"
    "if (fcQ.has('plain')) fcRun('plain');"
    "else if (fcQ.has('absent')) { if (window.FC_STAFF) fcRun('absent'); }"
    "else if (fcQ.has('screen')) { if (screen.width > 9000) fcRun('screen'); }"
    "else if (fcQ.has('input')) { if (btoa(location.hash.slice(1)) === 'YWJj') fcRun('input'); }"
    "else if (fcQ.has('held'))"
    "  cookieStore.get('rootc').then(function fcHeld(c) { if (c && /^9/.test(c.value)) fcRun('held'); });"
    "else if (fcQ.has('failed')) fetch('/api/decl-failed', { method: 'PUT' }).catch(function () { fcRun('failed'); });"
    "else if (fcQ.has('sent')) fetch('/api/decl-sent', { method: 'PUT' }).then(function () { fcRun('sent'); });"
    "else if (fcQ.has('unread')) { if (state.fcMode) fcRun('unread'); }"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
