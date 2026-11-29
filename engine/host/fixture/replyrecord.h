/* The reply-record documents. `replyrec`: a page that asks for one reply and reports its length in a second
   request, so the store records two answered sends and the page's flow trails the first before it reads it.
   `replynone`: a page that asks for nothing, the control. `replyreferrer`: a parsing-blocking script in the head,
   then a `<meta name=referrer>` (HTML §4.2.5.1) that changes the policy container's referrer policy, then
   `salefloor`'s fork; at the bill listing /api/rr-rp-owed test_forced.c's provider sells every member but the one
   switched in with the allocator at its floor, so the owing member is rebuilt by replay from the baseline and
   re-makes the script's park at its slot under the policy its path had there. `replycsp`: the same shape with a
   `<meta http-equiv=Content-Security-Policy>` (HTML §4.2.5.3) whose `script-src 'unsafe-inline'` would block the
   head script had it been delivered first, so a rebuild that saw the boot flow's meta policy at the script's
   fetch loses the script. Four of test_forced.c's exploring documents (TF_DOCS); each ends with TF_CANVAS_INK,
   which test_forced.c defines before including this file. */
#ifndef ENGINE_HOST_FIXTURE_REPLYRECORD_H
#define ENGINE_HOST_FIXTURE_REPLYRECORD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REPLYREC[] =
    "<!doctype html><html><body>"
    "<script>"
    "var rrTrail = 1;"
    "fetch('/api/rr-owed').then(function (r) { return r.text(); })"
    "  .then(function (t) { fetch('/api/rr-done?b=' + t.length); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_REPLYREFERRER[] =
    "<!doctype html><html><head>"
    "<script src=\"/chunk/rrinit.js\"></script>"
    "<meta name=\"referrer\" content=\"origin\">"
    "</head><body>"
    "<script>"
    "var rrReferrer = location.hash === '#owe';"
    "if (rrReferrer) {"
    "  fetch('/api/rr-rp-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/rr-rp-done?b=' + t.length + '&i=' + rrInit); });"
    "} else {"
    "  var rrN = 0; for (var rrI = 0; rrI < 200000; rrI++) rrN += rrI & 1;"
    "  fetch('/api/rr-rp-busy?n=' + rrN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_REPLYCSP[] =
    "<!doctype html><html><head>"
    "<script src=\"/chunk/rcinit.js\"></script>"
    "<meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'unsafe-inline'\">"
    "</head><body>"
    "<script>"
    "var rrCsp = location.hash === '#owe';"
    "if (rrCsp) {"
    "  fetch('/api/rr-csp-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) {"
    "      fetch('/api/rr-csp-done?b=' + t.length + '&i=' + (typeof rcInit === 'undefined' ? 'none' : rcInit));"
    "    });"
    "} else {"
    "  var rcN = 0; for (var rcI = 0; rcI < 200000; rcI++) rcN += rcI & 1;"
    "  fetch('/api/rr-csp-busy?n=' + rcN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* `replytimer`: the owing arm asks /api/rr-tm-owed and arms a timer 60 ms on, past the reply's modelled due point
   (50 ms), so the deadline race at its idle forks an arm whose clock jumps to the timer's moment, past the due
   point. test_forced.c's provider owes the reply until no member can run without it, then sells every member but
   the one switched in with the allocator at its floor and answers it, so each owing member is sold unwritten with
   the reply in flight, answered while cold and rebuilt by replay. Each owing member reports which came first. */
static const char HTML_REPLYTIMER[] =
    "<!doctype html><html><body>"
    "<script>"
    "var rrTimer = location.hash === '#owe', rrTmFired = 0;"
    "if (rrTimer) {"
    "  fetch('/api/rr-tm-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/rr-tm-done?b=' + t.length + '&f=' + rrTmFired); });"
    "  setTimeout(function () {"
    "    rrTmFired = 1;"
    "  }, 60);"
    "} else {"
    "  var rtB = 0; for (var rtJ = 0; rtJ < 200000; rtJ++) rtB += rtJ & 1;"
    "  fetch('/api/rr-tm-busy?n=' + rtB);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_REPLYNONE[] =
    "<!doctype html><html><body>"
    "<script>var rrNone = 1;</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
